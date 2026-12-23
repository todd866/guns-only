//! What is laid on the ground of a map with roads: the roads themselves, railways, taxiways, car parks, aprons
//! and runways.
//!
//! All of it is thin sheets lying on the land. They are worked out once, in squares, and drawn after the
//! ground with no depth of their own: a sheet is pulled a hair toward the eye, so that it wins over the land
//! under it and loses to everything else. What is drawn later lies on top: car parks, then lanes, then big
//! roads, then runways.

use core::ops::Range;

use guns_core::V3;
use guns_world::roads::{Kind, Roads, Surface, Way, to_line};
use guns_world::towns::{Lot, Towns};
use guns_world::{Ground, Map, Paving, Runway};

use super::grid::{COUNT, REACH, fine, square_of};
use super::laid::{Laid, Laying};
use super::patches::View;
use super::Budget;

/// Metres over the ground.
const LIFT: f64 = 0.12;
/// What a sheet looks like. Keep in step with made.wgsl.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Look {
    TwoWay = 0,
    OneWay = 1,
    Street = 2,
    Taxiway = 3,
    Gravel = 4,
    Track = 5,
    Rail = 6,
    CarPark = 7,
    Apron = 8,
    Drive = 9,
    GravelStrip = 10,
    GrassStrip = 11,
    /// A taxiway where it crosses an apron: only its yellow line.
    Line = 12,
    /// Where a jet waits before the runway: two lines, then two broken ones on the far side.
    Hold = 13,
}

/// Added to a look where nothing is painted, as at a junction.
const PLAIN: u8 = 128;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    /// East, up and north of the middle of the square, on the middle line of a road but at the height of its edge;
    /// then quarter metres along it.
    at: [i16; 4],
    /// Across to the edge, east and north, in 63rds, so that sharp corners fit.
    side: [i8; 2],
    /// Quarter metres.
    half_width: u8,
    look: u8,
}

/// As runway.wgsl reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Strip {
    /// The threshold relative to the eye, and the length.
    at: [f32; 4],
    /// Sine and cosine of the heading, half the width, and 1 if it is closed.
    lie: [f32; 4],
    /// The two names, each as tens, units and a letter, then the parts at each end that may not be landed on.
    names: [u8; 8],
    short: [f32; 2],
}

/// The three layers of one square, as ranges of indices.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Square {
    pub first: [u32; 3],
    pub last: [u32; 3],
    /// How far any of it is above or below the middle, metres.
    half_height: f32,
}

pub struct Made {
    points: wgpu::Buffer,
    indices: wgpu::Buffer,
    squares: Vec<Square>,
    runways: Vec<Runway>,
    /// What this frame draws: indices, and in which square.
    draws: Vec<(Range<u32>, u32)>,
}

/// One layer of one square on its way: where its points are, the points, and the triangles between them.
#[derive(Default)]
struct Layer {
    places: Vec<[f64; 3]>,
    points: Vec<Point>,
    order: Vec<u32>,
}

/// By square, then by layer.
type Sheets = Vec<[Layer; 3]>;

impl Layer {
    fn point(&mut self, place: [f64; 3], point: Point) {
        self.places.push(place);
        self.points.push(point);
    }
}

impl Point {
    /// Its place is filled in when its square's middle is known.
    fn new(along: f64, side: [f64; 2], half_width: f64, look: u8) -> Point {
        Point {
            at: [0, 0, 0, (along * 4.0) as i16],
            side: side.map(|v| (v * 63.0).round().clamp(-127.0, 127.0) as i8),
            half_width: (half_width * 4.0).round().min(255.0) as u8,
            look,
        }
    }
}

/// One cut across a road: where it is, how far along, across to its right edge, and whether it is painted.
#[derive(Clone, Copy)]
struct Cut {
    at: [f64; 2],
    along: f64,
    side: [f64; 2],
    plain: bool,
    /// On an apron.
    on_apron: bool,
}

fn look_of(way: &Way) -> Look {
    match (way.kind, way.surface) {
        (Kind::Rail, _) => Look::Rail,
        (Kind::Track, _) => Look::Track,
        (Kind::Taxiway, Surface::Gravel | Surface::Dirt) | (_, Surface::Gravel) => Look::Gravel,
        (Kind::Taxiway, _) => Look::Taxiway,
        (_, Surface::Dirt) => Look::Track,
        (Kind::Service, _) => Look::Drive,
        (Kind::Street, _) => Look::Street,
        _ if way.one_way => Look::OneWay,
        _ => Look::TwoWay,
    }
}

fn layer_of(kind: Kind) -> usize {
    match kind {
        Kind::Street | Kind::Service | Kind::Track | Kind::Taxiway => 1,
        _ => 2,
    }
}

pub fn lay(laid: &mut Laid, ground: &Ground, middles: &[V3], roads: &Roads, towns: &Towns) {
    let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
    let aprons: Vec<&Lot> = towns.lots.iter().filter(|l| l.apron).collect();
    for (w, way) in roads.ways.iter().enumerate().filter(|(_, w)| !w.tunnel) {
        lay_way(&mut sheets, ground, roads, w, way, &aprons);
    }
    for s in &towns.strips {
        lay_strip(&mut sheets, ground, s.from, s.to, s.width * 0.5, if s.gravel { Look::GravelStrip } else { Look::GrassStrip });
    }
    for r in ground.map().runways.iter().filter(|r| r.paving != Paving::Paved) {
        let [a, b] = [r.threshold, r.point(r.length, 0.0)].map(|p| [p.x, p.z]);
        lay_strip(&mut sheets, ground, a, b, r.width * 0.5, if r.paving == Paving::Gravel { Look::GravelStrip } else { Look::GrassStrip });
    }
    if *ground.map() == guns_world::maps::ALASKA {
        for (at, ahead, width) in holds(roads, ground.map()) {
            let side = |d: f64| [at[0] + ahead[1] * d, at[1] - ahead[0] * d];
            // Its right is ahead of whoever comes to it.
            lay_strip_on(&mut sheets, ground, side(width * 0.5 - 0.6), side(-width * 0.5 + 0.6), 0.95, Look::Hold, 2);
        }
    }
    for lot in &towns.lots {
        lay_lot(&mut sheets, ground, &lot.corners, if lot.apron { Look::Apron } else { Look::CarPark });
    }
    let (points, indices) = (&mut laid.points, &mut laid.indices);
    for (layers, middle) in sheets.into_iter().zip(middles) {
        let far = layers.iter().flat_map(|l| &l.places).map(|p| (p[1] - middle.y).abs()).fold(0.0, f64::max);
        let mut square = Square { half_height: far as f32, ..Default::default() };
        for (l, Layer { places, points: mut part, order }) in layers.into_iter().enumerate() {
            let base = points.len() as u32;
            square.first[l] = indices.len() as u32;
            for (p, q) in places.iter().zip(&mut part) {
                (q.at[0], q.at[1], q.at[2]) = (fine(p[0] - middle.x), fine(p[1] - middle.y), fine(p[2] - middle.z));
            }
            points.extend(part);
            // Which edge a point is on is told by whether its number is even.
            if points.len() % 2 == 1 {
                points.push(bytemuck::Zeroable::zeroed());
            }
            indices.extend(order.iter().map(|i| i + base));
            square.last[l] = indices.len() as u32;
        }
        laid.sheets.push(square);
    }
}

impl Point {
    #[cfg(test)]
    pub fn place(&self, middle: V3) -> V3 {
        middle + V3 { x: self.at[0] as f64, y: self.at[1] as f64, z: self.at[2] as f64 } * (1.0 / 16.0)
    }
}

impl Made {
    /// `None` if some of it has not come.
    pub fn new(laid: &mut Laying, map: &Map) -> Option<Made> {
        Some(Made {
            points: laid.points.take()?,
            indices: laid.indices.take()?,
            squares: std::mem::take(&mut laid.sheets),
            runways: map.runways.iter().filter(|r| r.paving == Paving::Paved).copied().collect(),
            draws: Vec::new(),
        })
    }

    /// Choose the squares in view, by layer and then nearest first. `up` is the eye's height over the ground: from
    /// low down, far roads are seen edge on, which is to say not at all.
    pub fn choose(&mut self, view: &View, budget: &Budget, middles: &[V3], up: f64) {
        let lanes = (4_000.0 + 12.0 * up).min(budget.lanes as f64);
        let big_roads = (15_000.0 + 25.0 * up).min(budget.big_roads as f64);
        self.draws.clear();
        let mut near: Vec<(f64, usize)> = Vec::new();
        for (k, s) in self.squares.iter().enumerate().filter(|(_, s)| s.first[0] < s.last[2]) {
            let radius = REACH.hypot(s.half_height as f64);
            let away = ((middles[k] - view.eye).length() - radius).max(0.0);
            if away < big_roads && view.holds(middles[k] - V3::UP * super::fallen(away), radius) {
                near.push((away, k));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (layer, reach) in [lanes, lanes, big_roads].into_iter().enumerate() {
            for (_, k) in near.iter().filter(|(away, _)| *away < reach) {
                let range = self.squares[*k].first[layer]..self.squares[*k].last[layer];
                if !range.is_empty() {
                    self.draws.push((range, *k as u32));
                }
            }
        }
    }

    pub fn triangles(&self) -> u32 {
        self.draws.iter().map(|d| (d.0.end - d.0.start) / 3).sum()
    }

    pub fn strips(&self, eye: V3) -> Vec<Strip> {
        self.runways
            .iter()
            .map(|r| {
                let [x, y, z] = (r.threshold - eye).to_f32();
                let (s, c) = r.heading().sin_cos();
                let name = |n: &str| {
                    let mut out = [0u8; 4];
                    let digits: Vec<u8> = n.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
                    // American runways have no nought before a single figure, but military ones do.
                    let tens = if digits.len() > 1 { digits[0] } else { 15 };
                    (out[0], out[1]) = (tens, digits.last().copied().unwrap_or(15));
                    out[2] = match n.bytes().last() {
                        Some(b'L') => 10,
                        Some(b'R') => 11,
                        _ => 15,
                    };
                    out
                };
                let (a, b) = (name(r.names[0]), name(r.names[1]));
                Strip {
                    at: [x, y + LIFT as f32, z, r.length as f32],
                    lie: [s as f32, c as f32, (r.width * 0.5) as f32, r.closed as u32 as f32],
                    names: [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]],
                    short: r.short.map(|v| v as f32),
                }
            })
            .collect()
    }

    /// `origins` holds where the middle of each square lies from the eye.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, origins: &wgpu::Buffer) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.points.slice(..));
        pass.set_vertex_buffer(1, origins.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (range, square) in &self.draws {
            pass.draw_indexed(range.clone(), 0, *square..*square + 1);
        }
    }

    pub fn runways(&self) -> u32 {
        self.runways.len() as u32
    }
}

fn unit(d: [f64; 2]) -> [f64; 2] {
    let long = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
    [d[0] / long, d[1] / long]
}

/// Metres between cuts, where the ground calls for one.
const STEP: f64 = 14.0;
/// A cut is left out where doing so moves the sheet by less than this.
const SLACK: f64 = 0.07;
/// Distance along is kept in 16 bits, so it starts again after this far: a whole number of every pattern.
const AGAIN: f64 = 7_200.0;

fn lay_way(sheets: &mut Sheets, ground: &Ground, roads: &Roads, w: usize, way: &Way, aprons: &[&Lot]) {
    let line: Vec<[f64; 2]> = roads.line(w).iter().map(|p| p.map(|v| v as f64)).collect();
    let look = look_of(way);
    let half = way.width * 0.5;
    // Nothing is painted where roads cross.
    let clear = |node: usize| {
        let widest = roads.at(node).iter().map(|o| &roads.ways[*o as usize]).filter(|o| o.kind != Kind::Rail).map(|o| o.width).fold(0.0, f64::max);
        if roads.at(node).len() > 2 { widest * 0.5 + 5.0 } else { 0.0 }
    };
    let (start, end) = (clear(way.from), way.length - clear(way.to));
    let mut cuts = cuts(&line, way.length, start, end);
    if look == Look::Taxiway {
        // No edge is painted, and there is no shoulder, where the paving goes on beyond it.
        for c in &mut cuts {
            c.on_apron = aprons.iter().any(|a| a.covers(c.at));
            let open = |hand: f64| {
                let p = [c.at[0] + c.side[0] * half * 0.92 * hand, c.at[1] + c.side[1] * half * 0.92 * hand];
                aprons.iter().any(|a| a.covers(p)) || roads.near(p, 9.0).iter().any(|o| *o != w && roads.ways[*o].kind == Kind::Taxiway)
            };
            c.plain = open(1.0) || open(-1.0);
        }
    }
    let height = |c: &Cut, hand: f64| {
        let p = [c.at[0] + c.side[0] * half * hand, c.at[1] + c.side[1] * half * hand];
        let here = ground.height(p[0], p[1]).max(ground.height(c.at[0], c.at[1]) - half * 0.12);
        if way.bridge { roads.deck(w, c.along, ground).max(here) } else { here }
    };
    ribbon(sheets, &cuts, height, half, look, layer_of(way.kind));
}

fn cuts(line: &[[f64; 2]], length: f64, start: f64, end: f64) -> Vec<Cut> {
    let ways: Vec<[f64; 2]> = line.windows(2).map(|p| unit([p[1][0] - p[0][0], p[1][1] - p[0][1]])).collect();
    let mut out: Vec<Cut> = Vec::new();
    let mut walked = 0.0;
    for (k, p) in line.iter().enumerate() {
        let (before, after) = (ways[k.saturating_sub(1).min(ways.len() - 1)], ways[k.min(ways.len() - 1)]);
        let across = unit([before[1] + after[1], -before[0] - after[0]]);
        // Wider at a corner, so that the edges stay parallel.
        let lean = (across[0] * after[1] - across[1] * after[0]).max(0.55);
        out.push(Cut { at: *p, along: walked, side: across.map(|v| v / lean), plain: false, on_apron: false });
        if let Some(q) = line.get(k + 1) {
            let long = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
            let steps = (long / STEP).ceil() as usize;
            let side = [after[1], -after[0]];
            let mut stops: Vec<f64> = (1..steps).map(|i| i as f64 / steps as f64 * long).collect();
            stops.extend([start, end].map(|v| v - walked).into_iter().filter(|v| *v > 0.5 && *v < long - 0.5));
            stops.sort_by(f64::total_cmp);
            out.extend(stops.iter().map(|t| Cut { at: [p[0] + after[0] * t, p[1] + after[1] * t], along: walked + t, side, plain: false, on_apron: false }));
            walked += long;
        }
    }
    for c in &mut out {
        c.plain = c.along < start - 0.01 || c.along > end + 0.01 && end < length;
    }
    out
}

fn ribbon(sheets: &mut Sheets, cuts: &[Cut], height: impl Fn(&Cut, f64) -> f64, half: f64, look: Look, layer: usize) {
    let ends: Vec<[f64; 2]> = cuts.iter().map(|c| [height(c, -1.0), height(c, 1.0)]).collect();
    // Leave out what lies on a straight line between its neighbours.
    let mut kept = vec![0];
    for k in 1..cuts.len() {
        let last = *kept.last().expect("starts with one");
        let fits = |to: usize| {
            (last + 1..to).all(|m| {
                let t = (cuts[m].along - cuts[last].along) / (cuts[to].along - cuts[last].along).max(1e-6);
                let near = |a: f64, b: f64, c: f64, slack: f64| (a + (b - a) * t - c).abs() < slack;
                (cuts[m].plain, cuts[m].on_apron) == (cuts[to].plain, cuts[to].on_apron)
                    && (0..2).all(|e| near(ends[last][e], ends[to][e], ends[m][e], SLACK) && near(cuts[last].at[e], cuts[to].at[e], cuts[m].at[e], 0.05))
            })
        };
        if k + 1 == cuts.len() || !fits(k + 1) || (cuts[k].plain, cuts[k].on_apron) != (cuts[last].plain, cuts[last].on_apron) {
            kept.push(k);
        }
    }
    // The two points of the cut before, if they can be used again: where, and with what look.
    let mut last: Option<(usize, u8, u32)> = None;
    for pair in kept.windows(2) {
        let (a, b) = (&cuts[pair[0]], &cuts[pair[1]]);
        let square = square_of([(a.at[0] + b.at[0]) * 0.5, (a.at[1] + b.at[1]) * 0.5]);
        let turn = (a.along / AGAIN).floor() * AGAIN;
        let look = if a.on_apron && b.on_apron { Look::Line } else { look };
        let look = look as u8 | if a.plain || b.plain { PLAIN } else { 0 };
        let mut put = |c: &Cut, k: usize| {
            let sheet = &mut sheets[square][layer];
            let first = sheet.points.len() as u32;
            for (e, hand) in [(0, -1.0), (1, 1.0)] {
                sheet.point([c.at[0], ends[k][e] + LIFT, c.at[1]], Point::new(c.along - turn, c.side.map(|v| v * hand), half, look));
            }
            first
        };
        let again = last.filter(|l| (l.0, l.1) == (square, look) && a.along > turn);
        let first = again.map_or_else(|| put(a, pair[0]), |l| l.2);
        let next = put(b, pair[1]);
        last = Some((square, look, next));
        sheets[square][layer].order.extend([first, next, first + 1, first + 1, next, next + 1]);
    }
}

/// The holding points of the base: where, the way a jet comes to it, and how wide the taxiway is there.
pub fn holds(roads: &Roads, map: &Map) -> Vec<([f64; 2], [f64; 2], f64)> {
    let home = map.home();
    let found = guns_world::base::HOLDS.iter().filter_map(|at| {
        let near = roads.near(*at, 25.0).into_iter().filter(|w| roads.ways[*w].kind == Kind::Taxiway);
        let w = near.min_by(|a, b| roads.away(*a, *at).total_cmp(&roads.away(*b, *at)))?;
        let segment = roads.line(w).windows(2).map(|p| [p[0], p[1]].map(|q| q.map(|v| v as f64))).min_by(|a, b| to_line(*at, a[0], a[1]).total_cmp(&to_line(*at, b[0], b[1])))?;
        let along = unit([segment[1][0] - segment[0][0], segment[1][1] - segment[0][1]]);
        // Toward the runway.
        let start = home.threshold;
        let (s, c) = home.heading().sin_cos();
        let right = (at[0] - start.x) * c - (at[1] - start.z) * s;
        let gains = (along[0] * c - along[1] * s) * right;
        Some((*at, if gains < 0.0 { along } else { along.map(|v| -v) }, roads.ways[w].width))
    });
    found.collect()
}

fn lay_strip(sheets: &mut Sheets, ground: &Ground, from: [f64; 2], to: [f64; 2], half: f64, look: Look) {
    lay_strip_on(sheets, ground, from, to, half, look, 0);
}

fn lay_strip_on(sheets: &mut Sheets, ground: &Ground, from: [f64; 2], to: [f64; 2], half: f64, look: Look, layer: usize) {
    let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
    let cuts = cuts(&[from, to], length, 0.0, length);
    ribbon(sheets, &cuts, |c, hand| ground.height(c.at[0] + c.side[0] * half * hand, c.at[1] + c.side[1] * half * hand), half, look, layer);
}

/// Triangles already cut where the ground bends.
fn lay_lot(sheets: &mut Sheets, ground: &Ground, corners: &[[f64; 2]], look: Look) {
    let point = Point::new(0.0, [0.0; 2], 0.0, look as u8);
    for t in corners.as_chunks::<3>().0 {
        let sheet = &mut sheets[square_of(t[0])][0];
        let first = sheet.points.len() as u32;
        // Points go in pairs, so the first is there twice.
        for p in t.iter().chain([&t[0]]) {
            sheet.point([p[0], ground.height(p[0], p[1]) + LIFT, p[1]], point);
        }
        sheet.order.extend([0, 1, 2].map(|i| first + i));
    }
}
