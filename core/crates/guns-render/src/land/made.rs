//! What is laid on the ground of a map with roads: the roads themselves, railways, taxiways, car parks, aprons
//! and runways.
//!
//! All of it is thin sheets lying on the land. They are worked out once, in squares, and drawn after the
//! ground with no depth of their own: a sheet is pulled a hair toward the eye, so that it wins over the land
//! under it and loses to everything else. What is drawn later lies on top: car parks, then lanes, then big
//! roads, then runways.

use core::ops::Range;

use guns_core::V3;
use guns_world::roads::{self, Kind, Lie, Roads, Surface, Way, to_line};
use guns_world::towns::{Lot, Towns};
use guns_world::{Ground, Map, Paving, Runway};

use super::grid::{COUNT, REACH, fine, square_of};
use super::laid::{Laid, Laying};
use super::patches::View;
use super::Budget;

/// Metres over the ground.
const LIFT: f64 = roads::PAVING;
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
    /// The fill under the edge of a road, down to the ground where it stands over a hillside.
    Bank = 14,
    /// White continental crosswalk stripes and approach stop bar before an urban intersection.
    Crosswalk = 15,
    // Four bits hold a look. Those from here on have fifteen there, and are told apart by the bits a road keeps its lanes in.
    /// Vertical 16 cm concrete kerb face along an urban street, following the exact slope of the road.
    KerbFace = 31,
    /// Raised poured-concrete sidewalk top beside the kerb, with 1.5 m expansion joints.
    Sidewalk = 47,
    /// What the plough throws up beside a road in winter: the side toward the road, then the side away from it.
    Windrow = 63,
    WindrowBack = 79,
    /// Cleared residential driveway: packed snow with two wheel tracks in winter, bare gravel in summer.
    Driveway = 95,
    /// Ploughed drone-race loop: dark packed snow/dirt/ice in winter, bare earth with grass edges in summer.
    DerbyTrack = 111,
    Forecourt = 127,
}

/// Added to a look where nothing is painted, as at a junction.
const PLAIN: u8 = 128;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    /// East, up and north of the middle of the square, on the middle line of a road but at the height of its edge;
    /// then quarter metres along it. Banks use this last field for the falloff across the fill.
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

/// The snow beside the roads: solid, and only there in winter.
const BANKS: usize = 3;
/// Residential driveways (near-only, <= 280 m).
const DRIVES: usize = 4;
/// The middles of paved roads: under their sheets, and drawn before the ground to keep it from being worked out there.
const BEDS: usize = 5;
const LAYERS: usize = 6;
const DRIVES_SEEN: f64 = 280.0;
/// Beyond this a road is a few pixels high.
const BEDS_SEEN: f64 = 500.0;

/// The layers of one square, as ranges of indices: three of sheets, [`BANKS`], [`DRIVES`] and [`BEDS`].
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Square {
    pub first: [u32; LAYERS],
    pub last: [u32; LAYERS],
    /// How far any of it is above or below the middle, metres.
    half_height: f32,
    // Local min and max for consecutive triangle ranges, in whole metres.
    bounds: [[[i16;6];8];LAYERS],
}

impl Square {
    fn chunk(&self, layer:usize) -> u32 {
        ((self.last[layer]-self.first[layer])/3).div_ceil(8)*3
    }

    // Trim only the ends of the index range. Keep the order of every overlapping
    // sheet, the distance test of the parent square and one call per layer.
    fn visible(&self, layer: usize, middle: V3, view: &View, max_dist: Option<f64>) -> Range<u32> {
        let start = self.first[layer];
        let end = self.last[layer];
        if start == end {
            return start..end;
        }
        let step = self.chunk(layer);
        let count = (end - start).div_ceil(step);
        let visible = |i: &u32| {
            let [x, y, z, u, v, w] = self.bounds[layer][*i as usize].map(f64::from);
            let low = guns_core::v3(x, y, z);
            let high = guns_core::v3(u, v, w);
            let d = middle - view.eye + (low + high) * 0.5;
            let r = (high - low) * 0.5;
            let r_len = r.length();
            let d_len = d.length();
            if let Some(limit) = max_dist && d_len - r_len > limit {
                return false;
            }
            let far = d_len + r_len;
            let margin = 3. + far * 0.035 + super::fallen(far);
            view.sides.iter().all(|n| n.dot(d) + n.x.abs() * r.x + n.y.abs() * r.y + n.z.abs() * r.z >= -margin)
        };
        let Some(a) = (0..count).find(visible) else { return start..start };
        let b = (a + 1..count).rfind(visible).unwrap_or(a);
        start + a * step..end.min(start + (b + 1) * step)
    }
}

pub struct Made {
    points: wgpu::Buffer,
    indices: wgpu::Buffer,
    squares: Vec<Square>,
    runways: Vec<Runway>,
    /// What this frame draws: indices, and in which square.
    draws: Vec<(Range<u32>, u32)>,
    banks: Vec<(Range<u32>, u32)>,
    beds: Vec<(Range<u32>, u32)>,
}

/// One layer of one square on its way: where its points are, the points, and the triangles between them.
#[derive(Default)]
struct Layer {
    places: Vec<[f64; 3]>,
    points: Vec<Point>,
    order: Vec<u32>,
}

/// By square, then by layer.
type Sheets = Vec<[Layer; LAYERS]>;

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

/// What a point of a pavement says besides how far along it is.
#[derive(Clone, Copy)]
struct Pavement {
    /// On the side of the yards, away from the road.
    far: bool,
    /// Full height, and not down at the street where it ends.
    up: bool,
    /// Wide enough for two.
    wide: bool,
}

impl Pavement {
    /// Quarter metres along in thirteen bits, then two bits, and negative on the far side. See made.wgsl.
    fn packed(self, along: f64) -> i16 {
        let v = (along * 4.0).clamp(0.0, 8191.0) as i16 | i16::from(self.up) << 13 | i16::from(self.wide) << 14;
        if self.far { -1 - v } else { v }
    }
}

#[test]
fn a_point_of_a_pavement_says_all_of_it() {
    // As made.wgsl reads it.
    for (k, along) in [0.0, 0.25, 3.0, 959.75, 2_047.75].into_iter().enumerate() {
        for bits in 0..8 {
            let [far, up, wide] = [1, 2, 4].map(|b| bits & b != 0);
            let at = Pavement { far, up, wide }.packed(along);
            let said = if at < 0 { -1 - at } else { at };
            assert_eq!((at < 0, said & 8192 != 0, said & 16384 != 0, f64::from(said & 8191) * 0.25), (far, up, wide, along), "{k}");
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
    lanes: u8,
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

pub fn lay(laid: &mut Laid, ground: &Ground, middles: &[V3], roads: &Roads, towns: &Towns, drives: &[super::driveways::Driveway]) {
    let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
    let aprons: Vec<&Lot> = towns.lots.iter().filter(|l| l.apron).collect();
    let mut drive_mouths: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
    for d in drives {
        drive_mouths.entry(d.way).or_default().push((d.road_along, d.road_side));
    }
    let mut kerb_bays: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
    if *ground.map() == guns_world::maps::ALASKA {
        guns_life::streets::kerb_cars(roads, towns, |w, d, offset, _, _| {
            let side = offset.signum();
            let blocks_drive = drive_mouths
                .get(&w)
                .is_some_and(|list| list.iter().any(|&(along, s)| s == side && (along - d).abs() < 5.2));
            if !blocks_drive {
                kerb_bays.entry(w).or_default().push((d, side));
            }
        });
    }
    for (w, way) in roads.ways.iter().enumerate().filter(|(_, w)| !w.tunnel) {
        let mouths = drive_mouths.get(&w).map_or(&[][..], Vec::as_slice);
        let bays = kerb_bays.get(&w).map_or(&[][..], Vec::as_slice);
        lay_way(&mut sheets, ground, roads, towns, w, way, &aprons, mouths);
        if *ground.map() == guns_world::maps::ALASKA && !roads::PLOUGH_WAYS.contains(&w) {
            lay_banks(&mut sheets, ground, roads, towns, w, mouths, bays);
        }
    }
    if *ground.map() == guns_world::maps::ALASKA {
        lay_driveways(&mut sheets, ground, drives);
        lay_shop_walkways(&mut sheets, ground, roads, towns);
        lay_derby(&mut sheets, ground);
    }
    for s in &towns.strips {
        lay_strip(&mut sheets, ground, s.from, s.to, s.width * 0.5, if s.gravel { Look::GravelStrip } else { Look::GrassStrip });
    }
    for r in ground.map().runways.iter().filter(|r| r.paving != Paving::Paved) {
        let [a, b] = [r.threshold, r.point(r.length, 0.0)].map(|p| [p.x, p.z]);
        lay_strip(&mut sheets, ground, a, b, r.width * 0.5, if r.paving == Paving::Gravel { Look::GravelStrip } else { Look::GrassStrip });
    }
    if *ground.map() == guns_world::maps::ALASKA {
        lay_forecourts(&mut sheets,ground);
        for (at, ahead, width) in holds(roads, ground.map()) {
            let side = |d: f64| [at[0] + ahead[1] * d, at[1] - ahead[0] * d];
            // Its right is ahead of whoever comes to it.
            lay_strip_on(&mut sheets, ground, side(width * 0.5 - 0.6), side(-width * 0.5 + 0.6), 0.95, Look::Hold, 2);
        }
        lay_crosswalks(&mut sheets, ground, roads);
    }
    for lot in &towns.lots {
        // The rough drive turnout is swept gravel on the terrain, without painted stalls.
        if *ground.map() == guns_world::maps::ALASKA && !lot.apron && lot.corners.iter().any(|&p| p == [-44009.,-19390.]) {
            continue;
        }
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
            for (bounds,chunk) in square.bounds[l].iter_mut().zip(order.chunks((order.len()/3).div_ceil(8).max(1)*3)) {
                *bounds = [i16::MAX,i16::MAX,i16::MAX,i16::MIN,i16::MIN,i16::MIN];
                for &index in chunk {
                    let p = points[(base+index) as usize].place(V3::ZERO);
                    for (axis,d) in [p.x,p.y,p.z].into_iter().enumerate() {
                        bounds[axis] = bounds[axis].min(d.floor() as i16);
                        bounds[axis+3] = bounds[axis+3].max(d.ceil() as i16);
                    }
                }
            }
        }
        laid.sheets.push(square);
    }
}

impl Point {
    pub fn place(&self, middle: V3) -> V3 {
        let half = self.half_width as f64 * 0.25;
        let [dx, dz] = self.side.map(|v| v as f64 / 63.0 * half);
        middle + V3 { x: self.at[0] as f64 / 16.0 + dx, y: self.at[1] as f64 / 16.0, z: self.at[2] as f64 / 16.0 + dz }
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
            banks: Vec::new(),
            beds: Vec::new(),
        })
    }

    /// Choose the squares in view, by layer and then nearest first. `up` is the eye's height over the ground: from
    /// low down, far roads are seen edge on, which is to say not at all. Snow lies beside them in `winter`.
    pub fn choose(&mut self, view: &View, budget: &Budget, middles: &[V3], up: f64, winter: bool) {
        let lanes = (4_000.0 + 12.0 * up).min(budget.lanes as f64);
        let big_roads = (15_000.0 + 25.0 * up).min(budget.big_roads as f64);
        self.draws.clear();
        self.banks.clear();
        self.beds.clear();
        let mut near: Vec<(f64, usize)> = Vec::new();
        for (k, s) in self.squares.iter().enumerate().filter(|(_, s)| s.first[0] < s.last[LAYERS - 1]) {
            let radius = REACH.hypot(s.half_height as f64);
            let away = ((middles[k] - view.eye).length() - radius).max(0.0);
            if away < big_roads && view.holds(middles[k] - V3::UP * super::fallen(away), radius) {
                near.push((away, k));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (layer, reach) in [lanes, lanes, big_roads].into_iter().enumerate() {
            for (_, k) in near.iter().filter(|(away, _)| *away < reach) {
                let range = self.squares[*k].visible(layer, middles[*k], view, None);
                if !range.is_empty() {
                    self.draws.push((range, *k as u32));
                }
            }
        }
        for (_, k) in near.iter().filter(|(away, _)| *away < DRIVES_SEEN) {
            let range = self.squares[*k].visible(DRIVES, middles[*k], view, Some(DRIVES_SEEN));
            if !range.is_empty() {
                self.draws.push((range, *k as u32));
            }
        }
        for (_, k) in near.iter().filter(|(away, _)| *away < BEDS_SEEN) {
            let range = self.squares[*k].visible(BEDS, middles[*k], view, Some(BEDS_SEEN));
            if !range.is_empty() {
                self.beds.push((range, *k as u32));
            }
        }
        if winter {
            for (_, k) in near.iter().filter(|(away, _)| *away < BANKS_SEEN) {
                let range = self.squares[*k].visible(BANKS, middles[*k], view, None);
                if !range.is_empty() {
                    self.banks.push((range, *k as u32));
                }
            }
        }
    }

    pub(super) fn calls(&self) -> usize { self.draws.len() + self.banks.len() + self.beds.len() }

    pub fn triangles(&self) -> u32 {
        self.draws.iter().chain(&self.banks).chain(&self.beds).map(|d| (d.0.end - d.0.start) / 3).sum()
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
        self.draw_these(&self.draws, pass, origins);
    }

    pub fn has_beds(&self) -> bool {
        !self.beds.is_empty()
    }

    pub fn draw_beds(&self, pass: &mut wgpu::RenderPass<'_>, origins: &wgpu::Buffer) {
        self.draw_these(&self.beds, pass, origins);
    }

    pub fn has_banks(&self) -> bool {
        !self.banks.is_empty()
    }

    pub fn draw_banks(&self, pass: &mut wgpu::RenderPass<'_>, origins: &wgpu::Buffer) {
        self.draw_these(&self.banks, pass, origins);
    }

    fn draw_these(&self, draws: &[(Range<u32>, u32)], pass: &mut wgpu::RenderPass<'_>, origins: &wgpu::Buffer) {
        if draws.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.points.slice(..));
        pass.set_vertex_buffer(1, origins.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (range, square) in draws {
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

/// A cut is left out where doing so moves the sheet by less than this.
const SLACK: f64 = 0.07;
/// Distance along is kept in 16 bits, so it starts again after this far: a whole number of every pattern.
const AGAIN: f64 = 7_200.0;
/// The same for a pavement, whose points have more to say with the same bits.
const AGAIN_ON_FOOT: f64 = 960.0;

#[allow(clippy::too_many_arguments)]
fn lay_way(sheets: &mut Sheets, ground: &Ground, roads: &Roads, towns: &Towns, w: usize, way: &Way, aprons: &[&Lot], mouths: &[(f64, f64)]) {
    let look = look_of(way);
    let half = way.width * 0.5;
    let [start,end] = roads.paint_limits(w);
    // Fine steps through a junction, to tell just where another road opens off this one.
    let steps = |from: f64, to: f64| (1..((to - from) / 2.5).max(1.0) as usize).map(move |k| from + 2.5 * k as f64);
    let marks: Vec<f64> = [start, end].into_iter().chain(steps(0.0, start)).chain(steps(end, way.length)).collect();
    let sections = roads.way_cuts(w, &marks);
    let lies: Vec<Lie> = if way.bridge {
        sections.places.iter().map(|&c| roads.deck_section(w,c,ground)).collect()
    } else {
        roads::way_bed(&sections, 0..sections.places.len(), way, &|x,z| ground.height(x,z))
    };
    let joined = sections.beyond.map(|c| c.is_some());
    let mut cuts = cuts(sections, way.length, start, end, way.lanes);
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
    // Nothing is painted at a junction, so the lane count is free there: 0 says that the way lies open to another road,
    // and the plough leaves no edge to it. See made.wgsl.
    for c in cuts.iter_mut().filter(|c| c.plain && way.kind != Kind::Taxiway) {
        let open = |hand: f64| {
            let p = [c.at[0] + c.side[0] * (half - 0.4) * hand, c.at[1] + c.side[1] * (half - 0.4) * hand];
            roads.near(p, 14.0).into_iter().any(|o| o != w && !roads.ways[o].tunnel && !matches!(roads.ways[o].kind, Kind::Rail | Kind::Taxiway) && roads.away(o, p) < roads.ways[o].width * 0.5)
        };
        c.lanes = u8::from(!open(1.0) && !open(-1.0));
        // Only the narrower sheet fades out over a crossing. Leave the wider
        // carriageway opaque so that the snow under both cannot show through.
        let (node, distance) = if c.along < start { (way.from, c.along) } else { (way.to, way.length - c.along) };
        let crossing = roads.at(node).iter().map(|&o| &roads.ways[o as usize])
            .filter(|other| !other.tunnel && !other.bridge && !matches!(other.kind, Kind::Rail | Kind::Taxiway))
            .map(|other| other.width).fold(way.width, f64::max);
        if crossing > way.width + 0.5 {
            let fade = (1.0 - distance / (crossing * 0.5)).clamp(0.0, 1.0);
            c.lanes |= ((fade * 3.0).round() as u8) << 1;
        }
    }
    let layer = layer_of(way.kind);
    for side in 0..2 {
        if lies.iter().any(|l| l.fill[side].is_some()) {
            fill(sheets, &cuts, &lies, half, side, layer);
        }
    }
    // Two ways that meet at a bend both end square: each goes on under the other, or bare ground shows in the wedge between.
    // Where one road is only cut in two both ends are the same cut to the last bit, and there is no wedge. One laid on under the
    // other there lies some centimetres above or below it on a hill, which puts a step in the paint.
    let (mut lapped, mut which) = (cuts.clone(), (0..cuts.len()).collect::<Vec<_>>());
    if !way.bridge && !way.tunnel && !matches!(way.kind, Kind::Rail | Kind::Taxiway) && cuts.len() >= 2 {
        let last = cuts.len() - 1;
        for (node, k, next) in [(way.to, last, last - 1), (way.from, 0, 1)] {
            let more = if joined[usize::from(k != 0)] { 0.0 } else { lap(roads, w, node) };
            if more > 0.05 {
                let c = cuts[k];
                let out = unit([c.at[0] - cuts[next].at[0], c.at[1] - cuts[next].at[1]]);
                let along = c.along + if k == 0 { -more } else { more };
                let end = Cut { at: [c.at[0] + out[0] * more, c.at[1] + out[1] * more], along, ..c };
                let place = if k == 0 { 0 } else { lapped.len() };
                lapped.insert(place, end);
                which.insert(place, k);
            }
        }
    }
    // These short ribbons have a spare negative range in the signed along field.
    // Mark only the paving, keeping the lane and junction bits intact.
    if *ground.map()==guns_world::maps::ALASKA && roads::PLOUGH_WAYS.contains(&w) {
        for c in &mut lapped { c.lanes |= 128; }
    }
    let coast = *ground.map() == guns_world::maps::PACIFIC;
    // Downtown kerbed streets draw real 3D sidewalks in layer 2; trim the carriageway ribbon to the kerb face
    // so pavement pixels are only shaded once (one layer, no buried 2D sidewalk strip underneath).
    let trimmed_downtown = !coast
        && *ground.map() == guns_world::maps::ALASKA
        && !way.bridge
        && !way.tunnel
        && way.kind == Kind::Street
        && half >= 3.25
        && cuts.len() >= 2
        && super::neighbourhood::DOWNTOWN_CORE.holds(cuts[cuts.len() / 2].at);
    let (road_half, road_look) = if trimmed_downtown {
        let [inner, _, _] = guns_life::streets::pavement(way.kind, half, false, true);
        (inner, Look::Drive)
    } else {
        (half, look)
    };
    ribbon(sheets, &lapped, |k, hand| lies[which[k]].high[usize::from(hand>0.)], road_half, road_look, layer);
    // Sand blows far in over the service roads of the coast, and a bridge has no ground under it.
    let whole = matches!(look, Look::TwoWay | Look::OneWay | Look::Street) || look == Look::Drive && !coast;
    if whole && !way.bridge && !way.tunnel && half >= 2.0 && !(*ground.map() == guns_world::maps::ALASKA && roads::PLOUGH_WAYS.contains(&w)) {
        bed(sheets, &cuts, &lies, road_half);
    }
    if coast && !way.bridge && !way.tunnel && !way.one_way && end-start >= 6.
        && matches!(way.kind, Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street)
        && matches!(way.surface, Surface::Asphalt | Surface::Concrete)
    {
        for (node, limit, reverse) in [(way.from,start,true), (way.to,end,false)] {
            if !roads.at(node).iter().any(|&i| roads.ways[i as usize].kind == Kind::Street) { continue; }
            let clearance = if reverse { limit } else { way.length-limit };
            if clearance < 5. { continue; }
            let stripe = crossing_cuts(&cuts, limit, reverse, inset_kerb(way.kind, half, true));
            if stripe.len() < 2 { continue; }
            let kept: Vec<_> = (0..stripe.len()).collect();
            let path: Vec<_> = stripe.iter().map(|(_,c)| *c).collect();
            rails(sheets, &path, &kept, Look::Crosswalk, 2, |k| {
                let h = lies[stripe[k].0].high;
                [[-half,h[usize::from(reverse)]], [half,h[usize::from(!reverse)]]]
            });
        }
    }
    if !way.bridge
        && (coast || *ground.map() == guns_world::maps::ALASKA)
        && matches!(way.kind, Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street)
        && cuts.len() >= 2
        && (if coast { way.kind == Kind::Street || roads.at(way.from).iter().chain(roads.at(way.to))
            .any(|&id| roads.ways[id as usize].kind == Kind::Street) && way.length < 150. }
            else { super::neighbourhood::in_neighbourhood(cuts[cuts.len() / 2].at) })
    {
        lay_kerbs(sheets, roads, towns, w, way, &cuts, &lies, half, coast, mouths);
    }
}

// Reuse the road bed cuts in the five metres reserved by paint_limits.
// Orient both approaches towards the junction so +x is the incoming side.
// The plain bit distinguishes a recessed street kerb from a full-width road.
fn crossing_cuts(cuts: &[Cut], limit: f64, reverse: bool, street: bool) -> Vec<(usize,Cut)> {
    let mut out = Vec::new();
    for i in 0..cuts.len() {
        let k = if reverse { cuts.len()-1-i } else { i };
        let mut cut = cuts[k];
        let along = if reverse { limit-cut.along } else { cut.along-limit };
        if along < -0.01 { continue; }
        if reverse { cut.side = cut.side.map(|v| -v); }
        cut.along = along.max(0.);
        cut.plain = street;
        out.push((k,cut));
        if along >= 4.75 { break; }
    }
    out
}

#[test]
fn crossings_follow_incoming_traffic_on_both_ends() {
    let cuts: Vec<_> = (0..=20).map(|i| Cut { at:[0.,i as f64], along:i as f64,
        side:[1.,0.], plain:false, on_apron:false, lanes:6 }).collect();
    for (limit,reverse) in [(6.,true),(14.,false)] {
        let path = crossing_cuts(&cuts,limit,reverse,reverse);
        assert_eq!(path.len(),6);
        for (j,(k,c)) in path.iter().enumerate() {
            assert_eq!(c.at,cuts[*k].at);
            assert_eq!(c.plain,reverse);
            assert_eq!(c.along,j as f64);
            assert_eq!(c.side[0],if reverse { -1. } else { 1. });
            assert_eq!(c.at[1],limit+c.along*c.side[0]);
        }
    }
}

/// How much further than this node a way is drawn, so that it meets the one that goes on from it most nearly straight.
/// Nothing where it ends against the side of another, which covers its end already.
fn lap(roads: &Roads, w: usize, node: usize) -> f64 {
    let leaving = |o: usize| {
        let way = &roads.ways[o];
        let (_, heading) = if way.from == node { roads.along(o, 0.0) } else { roads.along(o, way.length) };
        let (s, c) = heading.sin_cos();
        if way.from == node { [s, c] } else { [-s, -c] }
    };
    let own = leaving(w);
    let next = roads.at(node).iter().map(|o| *o as usize)
        .filter(|&o| o != w && !roads.ways[o].tunnel && !roads.ways[o].bridge && !matches!(roads.ways[o].kind, Kind::Rail | Kind::Taxiway))
        .map(|o| (-(own[0] * leaving(o)[0] + own[1] * leaving(o)[1]), roads.ways[o].width))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match next {
        // The tangent of half the bend, from its cosine.
        Some((straight, width)) if straight > 0.4 => {
            let bend = ((1.0 - straight.min(1.0)) / (1.0 + straight)).sqrt();
            roads.ways[w].width.min(width) * 0.5 * bend + 0.1
        }
        _ => 0.0,
    }
}

// A standard Pacific street is surveyed kerb to kerb. Only the wide
// parking streets include the footways in their width. Match made.wgsl
// even on unpainted approaches, where the lane bits describe the join.
use guns_life::streets::inset_kerb;

#[test]
fn footways_do_not_occupy_pacific_travel_lanes() {
    assert!(!inset_kerb(Kind::Street, 3.5, true));
    assert!(inset_kerb(Kind::Street, 9., true));
    assert!(!inset_kerb(Kind::Primary, 9., true));
    assert!(inset_kerb(Kind::Street, 3.5, false));
}

#[test]
#[ignore = "requires the local Pacific coast pack"]
fn pacific_kerbs_clear_both_pickups_and_meet_the_bays() {
    use guns_world::Pack;
    let read = |ext: &str| std::fs::read(format!("{}/../../target/coast/pack/pacific.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let roads = Roads::read(&read("gwr")).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    let mut seen = [false;2];
    for (id,way) in roads.ways.iter().enumerate() {
        if way.kind != Kind::Street || way.lanes != 2 || way.length < 40. { continue; }
        let bay = way.width*0.5-way.lane_spacing() >= 4.7;
        if seen[usize::from(bay)] { continue; }
        let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
        lay_way(&mut sheets, &ground, &roads, &Towns::default(), id, way, &[], &[]);
        let mut hands = [false;2];
        for layer in sheets.iter().flatten() {
            for (i,p) in layer.points.iter().enumerate() {
                if p.look != Look::Sidewalk as u8 { continue; }
                let offset = f64::from(p.half_width)*0.25;
                assert!(offset >= way.right_lane()+1.15);
                let inner = way.width*0.5 - if bay { 1.25 } else { 0. };
                if offset == inner { hands[i%2] = true; }
            }
        }
        if hands == [true,true] { seen[usize::from(bay)] = true; }
        if seen == [true,true] { break; }
    }
    assert_eq!(seen,[true,true]);
}

/// Continuous sloped 3D concrete kerbs and sidewalks along an urban street, following the exact road height
/// at every cut so hills and bends never stair-step.
#[allow(clippy::too_many_arguments)]
fn lay_kerbs(sheets: &mut Sheets, roads: &Roads, towns: &Towns, w: usize, way: &Way, cuts: &[Cut], lies: &[Lie], half: f64, coast: bool, mouths: &[(f64, f64)]) {
    let downtown = !coast && super::neighbourhood::DOWNTOWN_CORE.holds(cuts[cuts.len() / 2].at);
    let (mut cuts, mut highs) = (cuts.to_vec(), lies.iter().map(|l| l.high).collect::<Vec<_>>());
    let on = [way.from, way.to].map(|n| if downtown && way.from != way.to { carries_on(roads, w, n) } else { None });
    if downtown {
        // Finely enough that the pavement ends at the corner and not a house before it.
        let (few, low) = (std::mem::take(&mut cuts), std::mem::take(&mut highs));
        for k in 1..few.len() {
            let (a, b) = (&few[k - 1], &few[k]);
            let steps = ((b.along - a.along) / 3.0).ceil().max(1.0) as usize;
            for i in 0..steps + usize::from(k + 1 == few.len()) {
                let t = i as f64 / steps as f64;
                let pair = |p: [f64; 2], q: [f64; 2]| [0, 1].map(|e| p[e] + (q[e] - p[e]) * t);
                cuts.push(Cut { at: pair(a.at, b.at), along: a.along + (b.along - a.along) * t, side: pair(a.side, b.side), ..*a });
                highs.push(pair(low[k - 1], low[k]));
            }
        }
    } else if !mouths.is_empty() {
        // Insert cuts only at driveway mouths (never subdividing the whole block), then simplify straight runs.
        let mut marks: Vec<f64> = Vec::with_capacity(mouths.len() * 3);
        for &(along, _) in mouths {
            for d in [-2.2, 0.0, 2.2] {
                let m = along + d;
                if m > 0.2 && m < way.length - 0.2 {
                    marks.push(m);
                }
            }
        }
        marks.sort_by(f64::total_cmp);
        for target in marks {
            let i = cuts.partition_point(|c| c.along < target);
            if i == 0 || i >= cuts.len() {
                continue;
            }
            let (a, b) = (cuts[i - 1], cuts[i]);
            if (target - a.along).abs() < 0.1 || (b.along - target).abs() < 0.1 {
                continue;
            }
            let t = (target - a.along) / (b.along - a.along);
            let pair = |p: [f64; 2], q: [f64; 2]| [0, 1].map(|e| p[e] + (q[e] - p[e]) * t);
            cuts.insert(i, Cut { at: pair(a.at, b.at), along: target, side: pair(a.side, b.side), ..a });
            highs.insert(i, pair(highs[i - 1], highs[i]));
        }
    }
    let (cuts, ramped) = (&cuts[..], coast || downtown);
    // Where the street carries on as another way of the same width the pavement stays level.
    let level = on.map(|o| o.is_some_and(|o| {
        let next = &roads.ways[o];
        !next.bridge && (next.width - way.width).abs() < 0.2 && inset_kerb(next.kind, next.width * 0.5, coast) == inset_kerb(way.kind, half, coast)
    }));
    let [inner, outer, kerb_h] = guns_life::streets::pavement(way.kind, half, coast, downtown);
    let kerb_drop = -0.10;
    for side in 0..2 {
        let (hand, edge) = if side == 0 { (1.0, 1) } else { (-1.0, 0) };
        let valid: Vec<bool> = cuts
            .iter()
            .map(|c| {
                if c.plain && !downtown || !coast && !super::neighbourhood::in_neighbourhood(c.at) {
                    return false;
                }
                if mouths.iter().any(|&(along, s)| s == hand && (c.along - along).abs() < 2.2) {
                    return false;
                }
                let p = [c.at[0] + c.side[0] * (inner + 0.6) * hand, c.at[1] + c.side[1] * (inner + 0.6) * hand];
                // Leave clean driveway / side-street cuts where any other way crosses the verge.
                !roads.near(p, 10.0).into_iter().any(|o| o != w && !on.contains(&Some(o)) && !roads.ways[o].tunnel && roads.away(o, p) < roads.ways[o].width * 0.5 + if downtown { 0.6 } else { 1.4 })
            })
            .collect();
        // Emit each contiguous valid run separately so intersections and driveways stay crisp and open.
        let mut run_start = 0;
        while run_start < cuts.len() {
            while run_start < cuts.len() && !valid[run_start] {
                run_start += 1;
            }
            let mut run_end = run_start;
            while run_end < cuts.len() && valid[run_end] {
                run_end += 1;
            }
            if run_end >= run_start + 2 {
                let mut run = cuts[run_start..run_end].to_vec();
                let mut ys: Vec<f64> = (run_start..run_end).map(|k| highs[k][edge]).collect();
                if ramped {
                    let first = run[0].along;
                    let last = run[run.len()-1].along;
                    for target in [first+2.,last-2.] {
                        if target <= first || target >= last { continue; }
                        let i = run.partition_point(|c| c.along < target);
                        let (a,b) = (run[i-1],run[i]);
                        if (b.along-target).abs() < 0.001 { continue; }
                        let t = (target-a.along)/(b.along-a.along);
                        let mix = |x:f64,y:f64| x+t*(y-x);
                        run.insert(i,Cut {along:target,at:std::array::from_fn(|k|mix(a.at[k],b.at[k])),
                            side:std::array::from_fn(|k|mix(a.side[k],b.side[k])),..a});
                        ys.insert(i,mix(ys[i-1],ys[i]));
                    }
                }
                let shop_behind = |c: &Cut| {
                    if coast {
                        return false;
                    }
                    [outer + 1.5, outer + 4.0, outer + 6.5].iter().any(|&d| {
                        let p = [c.at[0] + c.side[0] * d * hand, c.at[1] + c.side[1] * d * hand];
                        towns.over(p, 0.8).any(|b| {
                            matches!(b.build, guns_world::towns::Build::Block | guns_world::towns::Build::Tower)
                                && b.length >= 6.5
                                && b.width >= 4.5
                        })
                    })
                };
                let mut sw_run = run.clone();
                let mut cleared = Vec::with_capacity(sw_run.len());
                for c in &mut sw_run {
                    let is_shop = shop_behind(c);
                    c.plain = is_shop;
                    cleared.push(is_shop);
                }
                let slice = &sw_run;
                let flush = [run_start == 0 && level[0], run_end == cuts.len() && level[1]];
                let rise = |k:usize| {
                    let from = if flush[0] { f64::MAX } else { slice[k].along-slice[0].along };
                    let distance = from.min(if flush[1] { f64::MAX } else { slice[slice.len()-1].along-slice[k].along });
                    if ramped { (distance/2.).clamp(0.,1.) } else { 1. }
                };
                let kept: Vec<usize> = if downtown || !mouths.is_empty() {
                    // Leave out what lies on a straight line between its neighbours, but for the ramps and shop transitions.
                    kept_of(slice, &|last, to| rise(last) == 1. && rise(to) == 1. && (last + 1..to).all(|m| {
                        let t = (slice[m].along - slice[last].along) / (slice[to].along - slice[last].along).max(1e-6);
                        let near = |a: f64, b: f64, c: f64, slack: f64| (a + (b - a) * t - c).abs() < slack;
                        rise(m) == 1. && near(ys[last], ys[to], ys[m], SLACK) && (0..2).all(|e| near(slice[last].at[e], slice[to].at[e], slice[m].at[e], 0.05))
                    }))
                } else {
                    (0..slice.len()).collect()
                };
                // 1. Vertical 16 cm curb face facing the roadway.
                let says = |k: usize, far: bool| Some(Pavement { far, up: rise(k) >= 1., wide: downtown });
                rails_of(sheets, &run, &kept, Look::KerbFace, 2, |k| [[inner * hand, ys[k]], [inner * hand, ys[k] + kerb_h*rise(k)]], |k, _| says(k, false));
                // 2. Raised poured-concrete sidewalk top (plain bit clears snow spill along shopfront runs).
                rails_of(sheets, slice, &kept, Look::Sidewalk, 2, |k| {
                    let a = [inner * hand, ys[k] + kerb_h*rise(k)];
                    let b = [outer * hand, ys[k] + kerb_h*rise(k)];
                    if side == 0 { [a, b] } else { [b, a] }
                }, |k, index| says(k, index != side));
                // 3. Outer curb drop only where yards/snow border the sidewalk (never a snow wall in front of a shop apron).
                let mut o_start = 0;
                while o_start < kept.len() {
                    while o_start < kept.len() && cleared[kept[o_start]] {
                        o_start += 1;
                    }
                    let mut o_end = o_start;
                    while o_end < kept.len() && !cleared[kept[o_end]] {
                        o_end += 1;
                    }
                    if o_end >= o_start + 2 {
                        rails_of(sheets, &run, &kept[o_start..o_end], Look::KerbFace, 2, |k| [[outer * hand, ys[k] + kerb_drop*rise(k)], [outer * hand, ys[k] + kerb_h*rise(k)]], |k, _| says(k, true));
                    }
                    o_start = o_end + 1;
                }
            }
            run_start = run_end + 1;
        }
    }
}

/// How far off the snow beside a road is drawn, metres. (judgement)
const BANKS_SEEN: f64 = 700.0;

/// Whether the plough leaves snow along a way.
fn ploughed(way: &Way) -> bool {
    !way.bridge && !way.tunnel && way.length >= 16.0 && matches!(way.surface, Surface::Asphalt | Surface::Concrete)
        && matches!(way.kind, Kind::Motorway | Kind::Trunk | Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street | Kind::Link)
}

/// Which way a road leaves one of its two ends.
fn leaves(roads: &Roads, w: usize, node: usize) -> [f64; 2] {
    let line = roads.line(w);
    let (a, b) = if roads.ways[w].from == node { (line[0], line[1]) } else { (line[line.len() - 1], line[line.len() - 2]) };
    let d = [f64::from(b[0] - a[0]), f64::from(b[1] - a[1])];
    let long = d[0].hypot(d[1]).max(1e-6);
    d.map(|v| v / long)
}

/// The way that carries a road straight on past one of its ends. The map cuts one road into many ways, and the plough
/// does not stop where one ends. Each of the two is the other's.
fn carries_on(roads: &Roads, w: usize, node: usize) -> Option<usize> {
    let straightest = |w: usize| {
        let here = leaves(roads, w, node);
        let turn = |o: usize| { let there = leaves(roads, o, node); here[0] * there[0] + here[1] * there[1] };
        roads.at(node).iter().map(|o| *o as usize)
            .filter(|o| *o != w && !roads.ways[*o].tunnel && !matches!(roads.ways[*o].kind, Kind::Rail | Kind::Taxiway))
            .map(|o| (turn(o), o)).filter(|(turn, _)| *turn < -0.85).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, o)| o)
    };
    straightest(w).filter(|o| straightest(*o) == Some(w))
}

// Sample the snow supply in world space so a drift continues through a
// map cut, even if the next way runs backwards. Keep the blade line fixed
// and let extra snow build up outwards, away from the driving surface.
fn windrow_profile(at: [f64; 2], outward: [f64; 2], fast: bool) -> [f64; 3] {
    use super::bake::{chance, hash};
    let [x, z] = [0, 1].map(|i| (at[i] + 9.0 * outward[i]) / 24.0);
    let [a, b] = [x, z].map(|v| v.floor() as i32);
    let [u, v] = [x, z].map(|v| {
        let t = v - v.floor();
        t * t * (3.0 - 2.0 * t)
    });
    let row = |j| {
        let load = |i| f64::from(chance(hash(i, j, 4_109)));
        load(a) * (1.0 - u) + load(a + 1) * u
    };
    let drift = row(b) * (1.0 - v) + row(b + 1) * v;
    let [i, j] = [0, 1].map(|k| ((at[k] + outward[k] * 2.0) * 2.0).round() as i32);
    let chips = |seed| f64::from(chance(hash(i, j, seed)));
    let high = (if fast { 0.30 } else { 0.20 }) + 0.60 * drift + 0.15 * chips(4_101);
    let crest = 0.62 + 0.51 * drift + 0.23 * chips(4_103);
    let apron = 0.68 + 0.84 * drift + 0.43 * chips(4_105);
    [high, crest, apron]
}

#[test]
fn windrows_run_in_drifts_and_leave_the_lane_clear() {
    let profile = |x, hand| windrow_profile([x, -35.0], [0.0, hand], true);
    let mut range = (1.1_f64, 0.0_f64);
    let mut local = 0.0;
    let mut distant = 0.0;
    for i in -100..100 {
        let x = i as f64 * 9.0;
        let [h, crest, apron] = profile(x, 1.0);
        assert!((0.30..=1.05).contains(&h));
        assert!(crest > 0.5 && apron > 0.5 && crest + apron < 3.32);
        assert_ne!(profile(x, -1.0), profile(x, 1.0));
        range = (range.0.min(h), range.1.max(h));
        local += (h - profile(x + 9.0, 1.0)[0]).abs();
        distant += (h - profile(x + 54.0, 1.0)[0]).abs();
    }
    assert!(range.1 - range.0 > 0.45 && local < 0.8 * distant);
}

/// The snow that the plough leaves along both edges of a paved road: a low ridge, open where another way, a yard or a
/// building comes to the edge, and unbroken on the far side from a turning. It is only drawn. (judgement: the heights
/// and widths)
fn lay_banks(sheets: &mut Sheets, ground: &Ground, roads: &Roads, towns: &Towns, w: usize, mouths: &[(f64, f64)], kerb_bays: &[(f64, f64)]) {
    let way = &roads.ways[w];
    if !ploughed(way) {
        return;
    }
    let nodes = [way.from, way.to];
    let on = nodes.map(|n| if way.from == way.to { None } else { carries_on(roads, w, n) });
    let fast_kind = |way: &Way| !matches!(way.kind, Kind::Tertiary | Kind::Street);
    // The snow of the next way meets this at its full height, if there is any and it stands as far out.
    let joined = on.map(|o| o.is_some_and(|o| {
        let next = &roads.ways[o];
        ploughed(next) && (next.width - way.width).abs() < 0.6 && fast_kind(next) == fast_kind(way)
    }));
    let half = way.width * 0.5;
    let [start, end] = roads.paint_limits(w);
    let mut marks = vec![start, end];
    for &(along, _) in mouths {
        for d in [-2.3, 2.3] {
            let m = (along + d).clamp(0.0, way.length);
            if m > 0.2 && m < way.length - 0.2 {
                marks.push(m);
            }
        }
    }
    for &(along, _) in kerb_bays {
        for d in [-3.8, 3.8] {
            let m = (along + d).clamp(0.0, way.length);
            if m > 0.2 && m < way.length - 0.2 {
                marks.push(m);
            }
        }
    }
    let sections = roads.way_cuts(w, &marks);
    let lies = roads::way_bed(&sections, 0..sections.places.len(), way, &|x, z| ground.height(x, z));
    let all = cuts(sections, way.length, start, end, 0);
    let fast = fast_kind(way);
    // Every so many metres, and wherever the road bends or the ground does.
    let every = if fast { 9.0 } else { 12.0 };
    let kerbed = way.kind == Kind::Street && super::neighbourhood::in_neighbourhood(all[all.len() / 2].at);
    // A street's kerb stands inside its edge.
    let foot = if kerbed { (half - 1.5).max(1.75) } else { half - 0.25 };
    // A cut, which way is across it, and where the snowbank of either side stands.
    type Station = (Cut, [f64; 2], [Option<[f64; 2]>; 2]);
    let mut stations: Vec<Station> = Vec::new();
    let near_mouth = |along: f64| {
        mouths.iter().any(|&(m, _)| (along - m).abs() < 3.0)
            || kerb_bays.iter().any(|&(m, _)| (along - m).abs() < 4.2)
    };
    for k in 1..all.len() {
        let (a, b) = (&all[k - 1], &all[k]);
        let steps = ((b.along - a.along) / every).ceil().max(1.0) as usize;
        for i in 0..steps + usize::from(k + 1 == all.len()) {
            let t = i as f64 / steps as f64;
            let mix = |p: f64, q: f64| p + (q - p) * t;
            let along = mix(a.along, b.along);
            if !near_mouth(along) && stations.last().is_some_and(|s| along - s.0.along < 3.0) {
                // The very end stays, for the next way to begin at.
                if k + 1 < all.len() || i < steps || stations.len() < 2 { continue; }
                stations.pop();
            }
            let pair = |p: [f64; 2], q: [f64; 2]| [mix(p[0], q[0]), mix(p[1], q[1])];
            let cut = Cut { at: pair(a.at, b.at), along, side: pair(a.side, b.side), plain: a.plain || b.plain, on_apron: false, lanes: 0 };
            let fill = [0, 1].map(|s| lies[k - 1].fill[s].zip(lies[k].fill[s]).map(|(p, q)| pair(p, q)));
            stations.push((cut, pair(lies[k - 1].high, lies[k].high), fill));
        }
    }
    let cuts: Vec<Cut> = stations.iter().map(|s| s.0).collect();
    for side in 0..2 {
        let (hand, edge) = if side == 0 { (1.0, 1) } else { (-1.0, 0) };
        let out_at = |c: &Cut, out: f64| [c.at[0] + c.side[0] * out * hand, c.at[1] + c.side[1] * out * hand];
        let open: Vec<bool> = cuts.iter().map(|c| {
            let p = out_at(c, half + 0.8);
            // Break the road bank wherever a cleared house driveway or kerb-parked car meets this edge.
            mouths.iter().any(|&(along, s)| s == hand && (c.along - along).abs() < 2.4)
            || kerb_bays.iter().any(|&(along, s)| s == hand && (c.along - along).abs() < 3.6)
            // Downtown it is carted away in the night, and the pavements are shovelled.
            || super::neighbourhood::DOWNTOWN_CORE.holds(c.at) || roads.near(p, 14.0).into_iter().any(|o| {
                    let other = &roads.ways[o];
                    if o == w || other.tunnel || on.contains(&Some(o)) || roads.away(o, p) >= other.width * 0.5 + 2.2 { return false; }
                    // One that begins here and leaves on the far side does not come to this edge.
                    !nodes.iter().any(|n| (other.from == *n || other.to == *n) && {
                        let d = leaves(roads, o, *n);
                        let met = roads.nodes[*n].at;
                        (d[0] * c.side[0] + d[1] * c.side[1]) * hand < -0.2 && (c.at[0] - met[0]).hypot(c.at[1] - met[1]) < other.width + 12.0
                    })
                })
                || towns.over(p, 1.0).next().is_some()
                || guns_world::access::FUEL_STOPS.iter().any(|f| { let q = f.local(p); q[0].hypot(q[1]) < 30.0 })
                || guns_world::derby::SITE.near_driveway_mouth(p)
        }).collect();
        // One run of snow after another, each falling away to nothing at its ends.
        let mut from = 0;
        while from < cuts.len() {
            let to = (from..cuts.len()).find(|k| open[*k]).unwrap_or(cuts.len());
            if to >= from + 3 {
                let mut run = cuts[from..to].to_vec();
                let mut feet = Vec::with_capacity(run.len());
                for k in from..to {
                    let c = &cuts[k];
                    let [high, crest, apron] = windrow_profile(c.at, c.side.map(|v| v * hand), fast);
                    let top = foot + crest;
                    let toe = top + apron;
                    let road = stations[k].1[edge];
                    let p = out_at(c, toe);
                    // On an embankment the far side lies on the fill, not on the land under it.
                    let land = ground.height(p[0], p[1]);
                    let lies = match stations[k].2[side] {
                        Some([out, y]) if out > half + 0.1 => land.max(road + (y - road) * ((toe - half) / (out - half)).clamp(0.0, 1.0)),
                        _ => land,
                    };
                    feet.push([[foot, road - 0.04], [top, road + high], [toe, lies.min(road + high) - 0.12]]);
                }
                let mouth_at = |idx: usize| mouths.iter().any(|&(along, s)| s == hand && (cuts[idx].along - along).abs() < 2.6);
                let start_mouth = from > 0 && mouth_at(from - 1);
                let end_mouth = to < cuts.len() && mouth_at(to);
                if start_mouth || from != 0 || !joined[0] {
                    round_end(&mut run, &mut feet, true);
                }
                if end_mouth || to != cuts.len() || !joined[1] {
                    round_end(&mut run, &mut feet, false);
                }
                let kept: Vec<usize> = (0..run.len()).collect();
                let line = |k: usize, i: usize| [feet[k][i][0] * hand, feet[k][i][1]];
                rails(sheets, &run, &kept, Look::Windrow, BANKS, |k| [line(k, 0), line(k, 1)]);
                rails(sheets, &run, &kept, Look::WindrowBack, BANKS, |k| [line(k, 1), line(k, 2)]);
            }
            from = to + 1;
        }
    }
}

// Round the last two metres of a windrow, in height and seen from above, with a
// small shoulder where the plough dropped its last load.
fn round_end(run: &mut Vec<Cut>, feet: &mut Vec<[[f64; 2]; 3]>, start: bool) {
    let last = run.len() - 1;
    let (end, next) = if start { (0, 1) } else { (last, last - 1) };
    let (a, b) = (run[end], run[next]);
    let (front, back) = (feet[end], feet[next]);
    let span = (b.along - a.along).abs();
    let reach = 2.0_f64.min(0.5 * span);
    for (distance, rise) in [(0.0, 0.0), (0.18, 0.55), (0.48, 0.91), (0.75, 1.06), (1.0, 1.0)] {
        let t = distance * reach / span;
        let mix = |x: f64, y: f64| x + t * (y - x);
        let pair = |x: [f64; 2], y: [f64; 2]| [mix(x[0], y[0]), mix(x[1], y[1])];
        let cut = Cut { along: mix(a.along, b.along), at: pair(a.at, b.at), side: pair(a.side, b.side), ..a };
        let mut section = [0, 1, 2].map(|i| pair(front[i], back[i]));
        let (base, high) = (section[0][1], section[1][1] - section[0][1]);
        // Both feet draw in to the middle along a half circle, or the end is a flat tongue.
        let middle = [0, 1].map(|i| 0.5 * (section[0][i] + section[2][i]));
        let wide = (1.0 - (1.0 - distance) * (1.0 - distance)).sqrt();
        for foot in [0, 2] { section[foot] = [0, 1].map(|i| middle[i] + wide * (section[foot][i] - middle[i])); }
        // The crest comes down to the same point: straight above it would stand an upright sliver, lit at random.
        section[1] = [middle[0] + wide * (section[1][0] - middle[0]), middle[1] + wide * (base - middle[1]) + rise * high];
        section[2][1] = section[2][1].min(section[1][1] - 0.12 * wide);
        if distance == 0.0 {
            feet[end] = section;
        } else {
            let index = if start { run.len() - last } else { last };
            run.insert(index, cut);
            feet.insert(index, section);
        }
    }
}

#[test]
fn windrow_ends_round_off_in_both_directions() {
    for start in [true, false] {
        let mut run = [0., 10.].map(|along| Cut {
            at: [along, 0.], along, side: [0., 1.], plain: false, on_apron: false, lanes: 0,
        }).to_vec();
        let mut feet = vec![[[4., 0.], [5., 0.6], [6., -0.1]]; 2];
        round_end(&mut run, &mut feet, start);
        assert!(run.windows(2).all(|p| p[0].along < p[1].along));
        if !start { feet.reverse(); }
        assert!(feet[0][0] == feet[0][1] && feet[0][1] == feet[0][2], "{:?}", feet[0]);
        assert!(feet[1][1][1] > 0.3 && feet[2][1][1] > 0.5);
        assert_eq!(feet[4], [[4., 0.], [5., 0.6], [6., -0.1]]);
        // It closes at the very end and widens all the way in.
        let widths: Vec<f64> = feet.iter().map(|f| f[2][0] - f[0][0]).collect();
        assert_eq!(widths[0], 0.);
        assert!(widths[..5].windows(2).all(|w| w[0] < w[1]), "{widths:?}");
    }
}

fn cuts(cuts: roads::Cuts, length: f64, start: f64, end: f64, lanes: u8) -> Vec<Cut> {
    let mut out: Vec<Cut> = cuts.places.into_iter().map(|c| Cut { at: c.at, along: c.along, side: c.side, plain: false, on_apron: false, lanes }).collect();
    for c in &mut out {
        c.plain = c.along < start - 0.01 || c.along > end + 0.01 && end < length;
    }
    out
}

fn ribbon(sheets: &mut Sheets, cuts: &[Cut], height: impl Fn(usize, f64) -> f64, half: f64, look: Look, layer: usize) {
    let ends: Vec<[f64; 2]> = (0..cuts.len()).map(|k| [-1.0, 1.0].map(|hand| height(k, hand))).collect();
    // Leave out what lies on a straight line between its neighbours.
    let fits = |last: usize, to: usize| {
        (last + 1..to).all(|m| {
            let t = (cuts[m].along - cuts[last].along) / (cuts[to].along - cuts[last].along).max(1e-6);
            let near = |a: f64, b: f64, c: f64, slack: f64| (a + (b - a) * t - c).abs() < slack;
            (cuts[m].plain, cuts[m].on_apron, cuts[m].lanes) == (cuts[to].plain, cuts[to].on_apron, cuts[to].lanes)
                && (0..2).all(|e| near(ends[last][e], ends[to][e], ends[m][e], SLACK) && near(cuts[last].at[e], cuts[to].at[e], cuts[m].at[e], 0.05))
        })
    };
    let kept = kept_of(cuts, &fits);
    rails(sheets, cuts, &kept, look, layer, |k| [[-half, ends[k][0]], [half, ends[k][1]]]);
}

/// What lies under the middle of a road: see [`BEDS`]. Only between junctions, where nothing crosses it and its sheet hides all
/// that is under it. As [`ribbon`], so that one runs along the other.
fn bed(sheets: &mut Sheets, cuts: &[Cut], lies: &[Lie], half: f64) {
    let near = |a: f64, b: f64, t: f64, c: f64, slack: f64| (a + (b - a) * t - c).abs() < slack;
    for open in cuts.iter().zip(lies).collect::<Vec<_>>().split(|(c, _)| c.plain || c.on_apron).filter(|o| o.len() >= 2) {
        let fits = |last: usize, to: usize| {
            let ((a, from), (b, until)) = (open[last], open[to]);
            (last + 1..to).all(|m| {
                let (c, lie) = open[m];
                let t = (c.along - a.along) / (b.along - a.along).max(1e-6);
                (0..2).all(|e| near(from.high[e], until.high[e], t, lie.high[e], SLACK) && near(a.at[e], b.at[e], t, c.at[e], 0.05))
            })
        };
        let along: Vec<Cut> = open.iter().map(|(c, _)| **c).collect();
        for pair in kept_of(&along, &fits).windows(2) {
            let [a, b] = [open[pair[0]], open[pair[1]]];
            let sheet = &mut sheets[square_of([0, 1].map(|e| (a.0.at[e] + b.0.at[e]) * 0.5))][BEDS];
            let first = sheet.points.len() as u32;
            for (cut, lie) in [a, b] {
                for (hand, e) in [(-1.0, 0), (1.0, 1)] {
                    let mut point = Point::new(0.0, cut.side.map(|v| v * hand), half, 0);
                    point.at[3] = ((lie.high[1 - e] - lie.high[e]) / (2.0 * half) * 4096.0).round() as i16;
                    sheet.point([cut.at[0], lie.high[e] + LIFT, cut.at[1]], point);
                }
            }
            sheet.order.extend([first, first + 2, first + 1, first + 1, first + 2, first + 3]);
        }
    }
}

/// Which cuts are drawn: `fits` says whether all the cuts between two of them lie on a straight line from one to the other.
fn kept_of(cuts: &[Cut], fits: &dyn Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut kept = vec![0];
    for k in 1..cuts.len() {
        let last = *kept.last().expect("starts with one");
        if k + 1 == cuts.len() || !fits(last, k + 1) || (cuts[k].plain, cuts[k].on_apron, cuts[k].lanes) != (cuts[last].plain, cuts[last].on_apron, cuts[last].lanes) {
            kept.push(k);
        }
    }
    kept
}

/// The ground thrown up under one edge of a way, from the edge to where it meets the ground: a sheet of its own, under the way.
/// `side` is 0 for its right-hand edge.
fn fill(sheets: &mut Sheets, cuts: &[Cut], lies: &[Lie], half: f64, side: usize, layer: usize) {
    let (hand, edge) = if side == 0 { (1.0, 1) } else { (-1.0, 0) };
    // Each end of the sheet at a cut: from the edge, and where it meets the ground. Both are how far out from the middle, and how high.
    let ends: Vec<[[f64; 2]; 2]> = lies.iter().map(|l| [[half, l.high[edge]], l.fill[side].unwrap_or([half, l.high[edge]])]).collect();
    let fits = |last: usize, to: usize| {
        (last + 1..to).all(|m| {
            let t = (cuts[m].along - cuts[last].along) / (cuts[to].along - cuts[last].along).max(1e-6);
            let near = |a: f64, b: f64, c: f64, slack: f64| (a + (b - a) * t - c).abs() < slack;
            (0..2).all(|e| (0..2).all(|v| near(ends[last][e][v], ends[to][e][v], ends[m][e][v], SLACK)))
                && (0..2).all(|e| near(cuts[last].at[e], cuts[to].at[e], cuts[m].at[e], 0.05))
        })
    };
    let kept = kept_of(cuts, &fits);
    rails(sheets, cuts, &kept, Look::Bank, layer, |k| {
        let [inner, outer] = [ends[k][0], ends[k][1]].map(|[out, high]| [out * hand, high]);
        if side == 0 { [inner, outer] } else { [outer, inner] }
    });
}

/// Positive at the foot, negative at the road so winter can soften both edges.
/// A rock face must stay solid.
/// Set the weight at the cut so the two triangles never disagree about slope.
fn bank_fade(edges: [[f64; 2]; 2], index: usize) -> i16 {
    let [out, h] = edges[index];
    let [inner, top] = edges[1-index];
    let run = out.abs() - inner.abs();
    if run == 0. { return 0; }
    let grade = (top-h).abs()/run.abs();
    (run.signum() * 256. * ((0.75-grade)/0.50).clamp(0.,1.)).round() as i16
}

#[test]
fn shallow_bank_edges_have_opposite_fades() {
    for side in [-1.,1.] {
        let cut = |out, h| [[side*3.,10.], [side*out,h]];
        let edges = cut(6.,9.5);
        assert_eq!(bank_fade(edges,0),-256);
        assert_eq!(bank_fade([edges[1],edges[0]],1),-256);
        assert_eq!(bank_fade(cut(6.,8.5),0),-128);
        assert_eq!(bank_fade(cut(6.,7.),0),0);
        assert_eq!(bank_fade(edges,1),256);
        assert_eq!(bank_fade([edges[1],edges[0]],0),256);
        assert_eq!(bank_fade(cut(6.,8.5),1),128);
        assert_eq!(bank_fade(cut(6.,7.),1),0);
        assert_eq!(bank_fade(cut(3.,10.),1),0);
    }
}

/// A sheet between two rails that run along these cuts: at each, how far to the right of the middle of the way it is, and how high.
fn rails(sheets: &mut Sheets, cuts: &[Cut], kept: &[usize], look: Look, layer: usize, rail: impl Fn(usize) -> [[f64; 2]; 2]) {
    rails_of(sheets, cuts, kept, look, layer, rail, |_, _| None);
}

/// The same for a pavement, which has more to say about each cut and each of its two edges.
fn rails_of(sheets: &mut Sheets, cuts: &[Cut], kept: &[usize], look: Look, layer: usize, rail: impl Fn(usize) -> [[f64; 2]; 2],
    says: impl Fn(usize, usize) -> Option<Pavement>) {
    // The two points of the cut before, if they can be used again: where, and with what look.
    let mut last: Option<(usize, u8, u32)> = None;
    for pair in kept.windows(2) {
        let (a, b) = (&cuts[pair[0]], &cuts[pair[1]]);
        let square = square_of([(a.at[0] + b.at[0]) * 0.5, (a.at[1] + b.at[1]) * 0.5]);
        let again = if matches!(look, Look::KerbFace | Look::Sidewalk) { AGAIN_ON_FOOT } else { AGAIN };
        let turn = (a.along / again).floor() * again;
        let look = if a.on_apron && b.on_apron { Look::Line } else { look };
        // Four low bits for material, three for the lane count and one for unpainted joins. The lane count of a join is
        // that of each cut of it, so that what it says there can change from one to the next.
        let plain = a.plain || b.plain;
        let look = look as u8 | if plain { PLAIN } else { 0 } | if (look as u8) < 15 && !plain { (a.lanes & 127).min(7) << 4 } else { 0 };
        let mut put = |c: &Cut, k: usize| {
            let sheet = &mut sheets[square][layer];
            let first = sheet.points.len() as u32;
            let edges = rail(k);
            for (index, [out, high]) in edges.into_iter().enumerate() {
                let hand = if out < 0.0 { -1.0 } else { 1.0 };
                let own = if look & 15 < 15 && plain {
                    if c.plain { (c.lanes & 7) << 4 } else { 16 }
                } else { 0 };
                let mut point = Point::new(c.along - turn, c.side.map(|v| v * hand), out.abs(), look | own);
                if c.lanes & 128 != 0 { point.at[3] -= 16000; }
                if look & 15 == Look::Bank as u8 {
                    point.at[3] = bank_fade(edges, index);
                }
                // How far up the snow this rail runs: nothing at its foot, 256 along the top. Where a bank draws in to its
                // end the top comes down with it, or all its lumps are squeezed into the point and it frays like a rope.
                if look & 127 == Look::Windrow as u8 || look & 127 == Look::WindrowBack as u8 {
                    let whole = ((edges[1][0] - edges[0][0]).abs() / 0.34).min(1.0);
                    point.at[3] = if (index == 1) == (look & 127 == Look::Windrow as u8) { (256.0 * whole) as i16 } else { 0 };
                }
                if let Some(pavement) = says(k, index) {
                    point.at[3] = pavement.packed(c.along - turn);
                }
                sheet.point([c.at[0], high + LIFT, c.at[1]], point);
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
    let cuts = cuts(roads::cuts(&[from, to], &[]), length, 0.0, length, 0);
    ribbon(sheets, &cuts, |k, hand| ground.height(cuts[k].at[0] + cuts[k].side[0] * half * hand, cuts[k].at[1] + cuts[k].side[1] * half * hand), half, look, layer);
}

/// Continental crosswalk stripes and approach stop bars at urban intersections in detailed neighbourhoods.
fn lay_crosswalks(sheets: &mut Sheets, ground: &Ground, roads: &Roads) {
    for (n, node) in roads.nodes.iter().enumerate() {
        if !super::neighbourhood::in_neighbourhood(node.at) {
            continue;
        }
        let urban: Vec<usize> = roads
            .at(n)
            .iter()
            .map(|w| *w as usize)
            .filter(|w| {
                let way = &roads.ways[*w];
                !way.tunnel && !way.bridge && matches!(way.kind, Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street)
            })
            .collect();
        if urban.len() < 3 {
            continue;
        }
        let widest = urban.iter().map(|w| roads.ways[*w].width).fold(0.0f64, f64::max);
        for w in urban {
            let way = &roads.ways[w];
            if way.length < 22.0 {
                continue;
            }
            let from_here = way.from == n;
            let back = (widest * 0.5 + 2.6).min(way.length * 0.4);
            let along = if from_here { back } else { way.length - back };
            let (at, hdg) = roads.along(w, along);
            // Direction pointing toward the intersection for oncoming traffic.
            let to_node = if from_here { hdg + core::f64::consts::PI } else { hdg };
            let (s, c) = to_node.sin_cos();
            let ahead = [s, c];
            let curb_trim = if way.kind == Kind::Street { 1.45 } else { 0.45 };
            let span = (way.width * 0.5 - curb_trim).max(2.0);
            let side = |d: f64| [at[0] + ahead[1] * d, at[1] - ahead[0] * d];
            // Strip runs from right curb to left curb of approaching traffic, so +x faces the junction and y=0 is right curb.
            lay_strip_on(sheets, ground, side(span), side(-span), 1.85, Look::Crosswalk, 2);
        }
    }
}

// The wheel test and this mesh read the same three patches. Sample each
// metre to follow the terrain and share vertices all along the apron edge.
fn lay_forecourts(sheets: &mut Sheets, ground: &Ground) {
    use guns_world::access::{FUEL_STOPS,PATCHES};
    for f in FUEL_STOPS {
        let sheet=&mut sheets[square_of(f.island())][1];
        for [left,right,low,high,rise] in PATCHES {
            let first=sheet.points.len() as u32;
            let stride=(high-low+1) as u32;
            for r in left..=right {
                for a in low..=high {
                    let (x,z)=(f64::from(r),f64::from(a+rise*r));
                    let [east,north]=f.point(x,z);
                    let y=ground.height(east,north)+LIFT;
                    sheet.point([east,y,north],Point::new(z,[0.;2],x,Look::Forecourt as u8));
                    if r<right && a<high {
                        let i=first+(r-left) as u32*stride+(a-low) as u32;
                        sheet.order.extend([i,i+1,i+stride,i+stride,i+1,i+stride+1]);
                    }
                }
            }
            // The road ribbon after a patch must start at even parity.
            if sheet.points.len()%2==1 {
                sheet.point(*sheet.places.last().unwrap(),*sheet.points.last().unwrap());
            }
        }
    }
}

/// Cleared residential driveways: gravel in summer, packed snow with two darker wheel tracks
/// and a low soft snowbank along each side in winter. Sorted by Morton cell so near-only chunk culling is tight.
fn lay_driveways(sheets: &mut Sheets, ground: &Ground, drives: &[super::driveways::Driveway]) {
    let morton = |p: [f64; 2]| -> u64 {
        let mut x = ((p[0] + 100_000.0) / 240.0).floor().max(0.0) as u64;
        let mut z = ((p[1] + 100_000.0) / 240.0).floor().max(0.0) as u64;
        x = (x | (x << 16)) & 0x0000_FFFF_0000_FFFF;
        x = (x | (x << 8)) & 0x00FF_00FF_00FF_00FF;
        x = (x | (x << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        x = (x | (x << 2)) & 0x3333_3333_3333_3333;
        x = (x | (x << 1)) & 0x5555_5555_5555_5555;
        z = (z | (z << 16)) & 0x0000_FFFF_0000_FFFF;
        z = (z | (z << 8)) & 0x00FF_00FF_00FF_00FF;
        z = (z | (z << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        z = (z | (z << 2)) & 0x3333_3333_3333_3333;
        z = (z | (z << 1)) & 0x5555_5555_5555_5555;
        x | (z << 1)
    };
    let mut order: Vec<usize> = (0..drives.len()).collect();
    order.sort_unstable_by_key(|&i| morton(drives[i].from));
    for i in order {
        let d = &drives[i];
        let [dx, dz] = [d.to[0] - d.from[0], d.to[1] - d.from[1]];
        let long = d.length;
        if long < 2.0 {
            continue;
        }
        let dir = [dx / long, dz / long];
        let side = [dir[1], -dir[0]];
        // Extend 0.35 m into the road edge so no sliver opens between driveway and street.
        let total = long + 0.35;
        let steps = (total / 6.0).ceil().max(1.0) as usize;
        let drive_cuts: Vec<Cut> = (0..=steps)
            .map(|k| {
                let along = total * k as f64 / steps as f64;
                Cut {
                    at: [d.from[0] + dir[0] * along, d.from[1] + dir[1] * along],
                    along,
                    side,
                    plain: false,
                    on_apron: false,
                    lanes: 0,
                }
            })
            .collect();
        ribbon(
            sheets,
            &drive_cuts,
            |k, hand| {
                let c = &drive_cuts[k];
                ground.height(c.at[0] + c.side[0] * d.half_width * hand, c.at[1] + c.side[1] * d.half_width * hand)
            },
            d.half_width,
            Look::Driveway,
            DRIVES,
        );
        // Lean tapered snowbanks along both edges of the drive (winter only, in near-only DRIVE_BANKS layer).
        if long < 4.5 {
            continue;
        }
        let b_start = 0.6;
        let b_end = long - 0.5;
        if b_end - b_start < 2.5 {
            continue;
        }
        let span = b_end - b_start;
        let b_steps = (span / 4.5).ceil().max(2.0) as usize;
        for hand in [-1.0_f64, 1.0] {
            let mut run: Vec<Cut> = (0..=b_steps)
                .map(|k| {
                    let along = b_start + span * (k as f64 / b_steps as f64);
                    Cut {
                        at: [d.from[0] + dir[0] * along, d.from[1] + dir[1] * along],
                        along,
                        side,
                        plain: false,
                        on_apron: false,
                        lanes: 0,
                    }
                })
                .collect();
            let mut feet: Vec<[[f64; 2]; 3]> = run
                .iter()
                .map(|c| {
                    let [h0, cr0, ap0] = windrow_profile(c.at, [side[0] * hand, side[1] * hand], false);
                    let high = (0.16 + 0.24 * h0).min(0.36);
                    let foot = d.half_width - 0.12 + 0.10 * (cr0 - 0.85).clamp(-0.6, 0.6);
                    let top = foot + (0.28 + 0.16 * cr0).clamp(0.24, 0.48);
                    let toe = top + (0.40 + 0.22 * ap0).clamp(0.38, 0.72);
                    let edge_h = ground.height(c.at[0] + side[0] * foot * hand, c.at[1] + side[1] * foot * hand);
                    let toe_h = ground.height(c.at[0] + side[0] * toe * hand, c.at[1] + side[1] * toe * hand);
                    [[foot, edge_h - 0.04], [top, edge_h + high], [toe, toe_h.min(edge_h + high) - 0.10]]
                })
                .collect();
            round_mound_end(&mut run, &mut feet, true);
            round_mound_end(&mut run, &mut feet, false);
            let kept: Vec<usize> = (0..run.len()).collect();
            let line = |k: usize, e: usize| [feet[k][e][0] * hand, feet[k][e][1]];
            rails(sheets, &run, &kept, Look::Windrow, BANKS, |k| [line(k, 0), line(k, 1)]);
            rails(sheets, &run, &kept, Look::WindrowBack, BANKS, |k| [line(k, 1), line(k, 2)]);
        }
    }
}

/// Compact rounded snow-mound nose (2 extra stations) for short kerb ridges and driveway banks:
/// tapers cleanly to a rounded point in plan and elevation with zero straight ends at half the triangles.
fn round_mound_end(run: &mut Vec<Cut>, feet: &mut Vec<[[f64; 2]; 3]>, start: bool) {
    let last = run.len() - 1;
    let (end, next) = if start { (0, 1) } else { (last, last - 1) };
    let (a, b) = (run[end], run[next]);
    let (front, back) = (feet[end], feet[next]);
    let span = (b.along - a.along).abs().max(1e-4);
    let reach = 1.2_f64.min(0.45 * span);
    for (distance, rise) in [(0.0, 0.0), (0.35, 0.78), (1.0, 1.0)] {
        let t = distance * reach / span;
        let mix = |x: f64, y: f64| x + t * (y - x);
        let pair = |x: [f64; 2], y: [f64; 2]| [mix(x[0], y[0]), mix(x[1], y[1])];
        let cut = Cut { along: mix(a.along, b.along), at: pair(a.at, b.at), side: pair(a.side, b.side), ..a };
        let mut section = [0, 1, 2].map(|i| pair(front[i], back[i]));
        let (base, high) = (section[0][1], section[1][1] - section[0][1]);
        let middle = [0, 1].map(|i| 0.5 * (section[0][i] + section[2][i]));
        let wide = (1.0 - (1.0 - distance) * (1.0 - distance)).sqrt();
        for foot in [0, 2] {
            section[foot] = [0, 1].map(|i| middle[i] + wide * (section[foot][i] - middle[i]));
        }
        section[1] = [middle[0] + wide * (section[1][0] - middle[0]), middle[1] + wide * (base - middle[1]) + rise * high];
        section[2][1] = section[2][1].min(section[1][1] - 0.10 * wide);
        if distance == 0.0 {
            feet[end] = section;
        } else {
            let index = if start { run.len() - last } else { last };
            run.insert(index, cut);
            feet.insert(index, section);
        }
    }
}

/// Lay a low, uneven, organically rounded snow ridge along `[seg_a, seg_b]` with no straight edges anywhere.
/// `out_dir` points outward from the shop toward the kerb/lot; `road_side = [-out_dir[0], -out_dir[1]]` so negative offsets move along `out_dir`.
#[allow(clippy::too_many_arguments)]
fn lay_organic_mound(
    sheets: &mut Sheets,
    origin_at: impl Fn(f64) -> [f64; 2],
    seg_a: f64,
    seg_b: f64,
    out_dir: [f64; 2],
    road_side: [f64; 2],
    base_y: impl Fn([f64; 2]) -> f64,
    max_high: f64,
    max_wide: f64,
) {
    let span = seg_b - seg_a;
    if span < 1.8 {
        return;
    }
    let steps = (span / 2.6).ceil().max(2.0) as usize;
    let mut run: Vec<Cut> = (0..=steps)
        .map(|k| {
            let a = seg_a + span * (k as f64 / steps as f64);
            Cut { at: origin_at(a), along: a - seg_a, side: road_side, plain: false, on_apron: false, lanes: 0 }
        })
        .collect();
    let mut feet: Vec<[[f64; 2]; 3]> = run
        .iter()
        .map(|cut| {
            let [h0, cr0, ap0] = windrow_profile(cut.at, out_dir, false);
            let wob = (cr0 - 0.90).clamp(-0.45, 0.45);
            let high = (0.11 + 0.22 * h0).clamp(0.11, max_high);
            let foot_off = 0.08 * wob;
            let crest_w = (max_wide * (0.34 + 0.14 * cr0)).clamp(0.18, max_wide * 0.55);
            let toe_w = (max_wide * (0.68 + 0.28 * ap0)).clamp(crest_w + 0.22, max_wide);
            let p_foot = [cut.at[0] + out_dir[0] * foot_off, cut.at[1] + out_dir[1] * foot_off];
            let p_toe = [cut.at[0] + out_dir[0] * (foot_off + toe_w), cut.at[1] + out_dir[1] * (foot_off + toe_w)];
            let y_foot = base_y(p_foot);
            let y_toe = base_y(p_toe);
            [
                [-foot_off, y_foot - 0.02],
                [-(foot_off + crest_w), y_foot + high],
                [-(foot_off + toe_w), y_toe.min(y_foot + high) - 0.05],
            ]
        })
        .collect();
    round_mound_end(&mut run, &mut feet, true);
    round_mound_end(&mut run, &mut feet, false);
    let kept: Vec<usize> = (0..run.len()).collect();
    rails(sheets, &run, &kept, Look::Windrow, BANKS, |k| [feet[k][0], feet[k][1]]);
    rails(sheets, &run, &kept, Look::WindrowBack, BANKS, |k| [feet[k][1], feet[k][2]]);
}

/// Cleared concrete shopfront aprons from pavement/sidewalk to wall (in BOTH downtown and suburban strips,
/// flush with the pavement and non-overlapping with kerbed sidewalks), plus low uneven kerb-side snow ridges
/// with wide clear openings opposite every shop door.
fn lay_shop_walkways(sheets: &mut Sheets, ground: &Ground, roads: &Roads, towns: &Towns) {
    use guns_world::towns::Build;
    let h_fn = |x: f64, z: f64| ground.height(x, z);
    let morton = |p: [f64; 2]| -> u64 {
        let mut x = ((p[0] + 100_000.0) / 240.0).floor().max(0.0) as u64;
        let mut z = ((p[1] + 100_000.0) / 240.0).floor().max(0.0) as u64;
        x = (x | (x << 16)) & 0x0000_FFFF_0000_FFFF;
        x = (x | (x << 8)) & 0x00FF_00FF_00FF_00FF;
        x = (x | (x << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        x = (x | (x << 2)) & 0x3333_3333_3333_3333;
        x = (x | (x << 1)) & 0x5555_5555_5555_5555;
        z = (z | (z << 16)) & 0x0000_FFFF_0000_FFFF;
        z = (z | (z << 8)) & 0x00FF_00FF_00FF_00FF;
        z = (z | (z << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        z = (z | (z << 2)) & 0x3333_3333_3333_3333;
        z = (z | (z << 1)) & 0x5555_5555_5555_5555;
        x | (z << 1)
    };
    let mut shops: Vec<&guns_world::towns::Building> = towns
        .buildings
        .iter()
        .filter(|b| {
            b.build == Build::Block
                && b.height <= 15.5
                && b.length >= 6.5
                && b.width >= 4.5
                && b.width <= 48.0
        })
        .collect();
    shops.sort_unstable_by_key(|b| morton(b.at.map(f64::from)));

    // Find the sidewalk outer-edge distance beyond road edge for the nearest urban kerbed street, if any.
    let kerbed_sidewalk_out = |p: [f64; 2]| -> Option<(f64, f64)> {
        if !super::neighbourhood::in_neighbourhood(p) {
            return None;
        }
        let downtown = super::neighbourhood::DOWNTOWN_CORE.holds(p);
        roads
            .near(p, 20.0)
            .into_iter()
            .filter_map(|id| {
                let w = &roads.ways[id];
                if w.tunnel || w.bridge || !matches!(w.kind, Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street) {
                    return None;
                }
                let half = w.width * 0.5;
                let clear = roads.away(id, p) - half;
                let [_, outer, _] = guns_life::streets::pavement(w.kind, half, false, downtown);
                Some((clear, (outer - half).max(0.0)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(clear, _)| *clear <= 12.5)
    };

    let lay_apron = |sheets: &mut Sheets, at_uv: &dyn Fn(f64, f64) -> [f64; 2], out_dir: [f64; 2], road_side: [f64; 2], len: f64, in_off: f64, out_off: f64| {
        let width = out_off - in_off;
        if width < 0.25 {
            return;
        }
        let half_len = len * 0.5;
        let steps = (len / 5.5).ceil().max(1.0) as usize;
        let mid_out = 0.5 * (in_off + out_off);
        let half_w = ((width * 0.5) * 4.0).ceil() * 0.25;
        let walk_cuts: Vec<Cut> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64;
                let along = -half_len + t * len;
                Cut { at: at_uv(along, mid_out), along: t * len, side: road_side, plain: true, on_apron: false, lanes: 0 }
            })
            .collect();
        let kept: Vec<usize> = (0..walk_cuts.len()).collect();
        let sq = square_of(at_uv(0.0, mid_out));
        let walk_layer = if !sheets[sq][2].order.is_empty() {
            2
        } else if !sheets[sq][1].order.is_empty() {
            1
        } else {
            0
        };
        rails_of(
            sheets,
            &walk_cuts,
            &kept,
            Look::Sidewalk,
            walk_layer,
            |k| {
                let inner_p = [walk_cuts[k].at[0] - out_dir[0] * half_w, walk_cuts[k].at[1] - out_dir[1] * half_w];
                let outer_p = [walk_cuts[k].at[0] + out_dir[0] * half_w, walk_cuts[k].at[1] + out_dir[1] * half_w];
                [
                    [-half_w, guns_world::towns::pavement_height(outer_p, &h_fn, roads) - LIFT],
                    [half_w, guns_world::towns::pavement_height(inner_p, &h_fn, roads) - LIFT],
                ]
            },
            |_k, idx| Some(Pavement { far: idx == 0, up: true, wide: true }),
        );
    };

    // Precompute every shop's doorway corridor position into a 32 m hash grid so no neighbouring shop's kerb
    // snow ridge ever spills across another shop's doorway.
    let mut shop_plan = Vec::with_capacity(shops.len());
    let mut door_cells: std::collections::HashMap<(i32, i32), Vec<[f64; 2]>> = std::collections::HashMap::new();
    for b in shops {
        let (oriented, doors) = super::towns::shop_doors(ground, roads, b);
        let (s, c) = guns_core::math::sin_cos(f64::from(oriented.heading));
        let [bx, bz] = oriented.at.map(f64::from);
        let front_z = f64::from(oriented.width) * 0.5;
        let out_dir = [-c, s];
        for &d in &doors {
            for step in [0.6_f64, 1.8] {
                let p = [bx + s * d + out_dir[0] * (front_z + step), bz + c * d + out_dir[1] * (front_z + step)];
                let cell = ((p[0] / 32.0).floor() as i32, (p[1] / 32.0).floor() as i32);
                door_cells.entry(cell).or_default().push(p);
            }
        }
        shop_plan.push((b, oriented, doors));
    }
    let blocks_any_door = |p: [f64; 2]| -> bool {
        let cx = (p[0] / 32.0).floor() as i32;
        let cz = (p[1] / 32.0).floor() as i32;
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(list) = door_cells.get(&(cx + dx, cz + dz))
                    && list.iter().any(|q| guns_core::math::sq(p[0] - q[0]) + guns_core::math::sq(p[1] - q[1]) < 2.25)
                {
                    return true;
                }
            }
        }
        false
    };

    for (b, oriented, doors) in shop_plan {
        let (s, c) = guns_core::math::sin_cos(f64::from(oriented.heading));
        let [bx, bz] = oriented.at.map(f64::from);
        let front_z = f64::from(oriented.width) * 0.5;
        let out_dir = [-c, s];
        let along_dir = [s, c];
        let road_side = [c, -s];
        let at_uv = |along: f64, out: f64| [bx + along_dir[0] * along + out_dir[0] * out, bz + along_dir[1] * along + out_dir[1] * out];
        let front_mid = at_uv(0.0, front_z);
        let clear = super::towns::road_clearance(roads, front_mid);
        if clear < 0.45 {
            continue;
        }
        let kerbed = kerbed_sidewalk_out(front_mid);
        let len = f64::from(oriented.length);
        let half_len = len * 0.5;

        // 1. Cleared concrete apron from the shop wall out to the sidewalk outer edge (zero overlap!) or 2.1 m walkway.
        let ridge_out = if let Some((k_clear, sw_out)) = kerbed {
            let gap = (k_clear - sw_out).min(10.0);
            if gap > 0.10 {
                lay_apron(sheets, &at_uv, out_dir, road_side, len, front_z - 0.15, front_z + gap + 0.15);
            }
            // Low kerb-side snow ridge sits right along the street kerb of the sidewalk when clear of traffic.
            if k_clear >= 2.2 {
                Some((front_z + (k_clear - 0.65).max(1.2), 0.28_f64, 0.64_f64))
            } else {
                None
            }
        } else if clear >= 2.0 {
            let walk_w = 2.1_f64.min(clear - 0.5);
            lay_apron(sheets, &at_uv, out_dir, road_side, len, front_z - 0.15, front_z + walk_w);
            if clear >= walk_w + 1.25 {
                Some((front_z + walk_w + 0.05, 0.30_f64, 0.88_f64))
            } else {
                None
            }
        } else {
            None
        };

        // Also clear unobstructed corner side aprons where a shop's end wall faces a cross street.
        if oriented.width >= 9.5 {
            for side_sign in [-1.0_f64, 1.0] {
                let side_x = side_sign * half_len;
                let s_out = [along_dir[0] * side_sign, along_dir[1] * side_sign];
                let s_along = [-out_dir[0] * side_sign, -out_dir[1] * side_sign];
                let s_side = [-s_out[0], -s_out[1]];
                let side_mid = [bx + s_out[0] * half_len, bz + s_out[1] * half_len];
                let side_probe = [side_mid[0] + s_out[0] * 1.4, side_mid[1] + s_out[1] * 1.4];
                let unobstructed = towns.over(side_probe, 0.35).all(|other| (other.at[0] - b.at[0]).abs() + (other.at[1] - b.at[1]).abs() < 0.1);
                if unobstructed && let Some((s_clear, s_sw_out)) = kerbed_sidewalk_out(side_mid) {
                    let s_gap = (s_clear - s_sw_out).min(10.0);
                    if s_gap > 0.10 {
                        let s_at = |a: f64, o: f64| [bx + s_along[0] * a + s_out[0] * o, bz + s_along[1] * a + s_out[1] * o];
                        lay_apron(sheets, &s_at, s_out, s_side, f64::from(oriented.width), side_x.abs() - 0.15, side_x.abs() + s_gap + 0.15);
                    }
                }
            }
        }

        // 2. Low uneven snow ridge by the kerb with a >= 2.9 m clean shoveled gap directly opposite every shop door.
        let Some((r_out, max_h, max_w)) = ridge_out else {
            continue;
        };
        if len < 7.5 {
            continue;
        }
        let mut gaps: Vec<(f64, f64)> = doors.iter().map(|&d| (d - 1.45, d + 1.45)).collect();
        gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut segs: Vec<(f64, f64)> = Vec::new();
        let mut cur = -half_len + 0.45;
        let lim = half_len - 0.45;
        for (g0, g1) in gaps {
            if g0 > cur + 1.9 {
                segs.push((cur, g0.min(lim)));
            }
            cur = cur.max(g1);
        }
        if lim > cur + 1.9 {
            segs.push((cur, lim));
        }
        for (seg_a, seg_b) in segs {
            let mid = at_uv((seg_a + seg_b) * 0.5, r_out + max_w * 0.5);
            if super::towns::road_clearance(roads, mid) < 0.35 || towns.over(mid, 0.35).next().is_some() {
                continue;
            }
            let end_a = at_uv(seg_a, r_out + max_w * 0.5);
            let end_b = at_uv(seg_b, r_out + max_w * 0.5);
            if super::towns::road_clearance(roads, end_a) < 0.25 || super::towns::road_clearance(roads, end_b) < 0.25 {
                continue;
            }
            let samples = ((seg_b - seg_a) / 1.2).ceil().max(2.0) as usize;
            let clear_of_doors = (0..=samples).all(|k| {
                let a = seg_a + (seg_b - seg_a) * (k as f64 / samples as f64);
                !blocks_any_door(at_uv(a, r_out)) && !blocks_any_door(at_uv(a, r_out + max_w))
            });
            if !clear_of_doors {
                continue;
            }
            lay_organic_mound(
                sheets,
                |a| at_uv(a, r_out),
                seg_a,
                seg_b,
                out_dir,
                road_side,
                |p| guns_world::towns::pavement_height(p, &h_fn, roads) - LIFT,
                max_h,
                max_w,
            );
        }
    }
}

/// Ploughed drone-race track loop on the Alaska property: flat across from edge to edge,
/// earthen fill skirts where the graded bed sits above natural ground, low thrown-up snowbanks
/// on both sides in winter, and a cleared driveway apron linking the yard to the highway.
fn lay_derby(sheets: &mut Sheets, ground: &Ground) {
    use guns_world::derby::{SITE, START_ALONG, bed_heights_on, driveway, loop_samples};
    let (samples, grid_s, length) = loop_samples(SITE);
    let m = samples.len();
    if m < 4 {
        return;
    }
    let ys = bed_heights_on(&samples, ground);
    let shift = START_ALONG - grid_s;

    // Close the loop back onto sample 0 with monotonic `along` so there is no seam near the start line.
    let mut loop_cuts: Vec<Cut> = Vec::with_capacity(m + 1);
    let mut loop_ys: Vec<f64> = Vec::with_capacity(m + 1);
    let mut loop_hws: Vec<f64> = Vec::with_capacity(m + 1);
    let mut loop_curv: Vec<f64> = Vec::with_capacity(m + 1);
    let mut loop_d: Vec<f64> = Vec::with_capacity(m + 1);
    for idx in 0..=m {
        let i = idx % m;
        let sp = samples[i];
        let along = if idx == m { length } else { sp.along } + shift;
        let d = (sp.along - grid_s).rem_euclid(length);
        loop_cuts.push(Cut {
            at: sp.at,
            along: along.max(0.0),
            side: sp.side,
            plain: false,
            on_apron: false,
            lanes: 0,
        });
        loop_ys.push(ys[i]);
        loop_hws.push(sp.half_width);
        loop_curv.push(sp.curv);
        loop_d.push(d);
    }
    let all_kept: Vec<usize> = (0..=m).collect();

    // 1. Flat-across ploughed track surface (layer 1, drawn over any Bank skirts on layer 0).
    rails(sheets, &loop_cuts, &all_kept, Look::DerbyTrack, 1, |k| {
        let hw = loop_hws[k];
        let y = loop_ys[k];
        [[-hw, y], [hw, y]]
    });

    // 2. Shallow earthen fill skirts along both edges so the flat track meets natural terrain
    //    without any floating lip in summer.
    for side in 0..2 {
        let hand = if side == 0 { 1.0_f64 } else { -1.0_f64 };
        rails(sheets, &loop_cuts, &all_kept, Look::Bank, 0, |k| {
            let c = &loop_cuts[k];
            let hw = loop_hws[k];
            let y = loop_ys[k];
            let toe_out = hw + 2.6;
            let tp = [c.at[0] + c.side[0] * toe_out * hand, c.at[1] + c.side[1] * toe_out * hand];
            let toe_y = ground.height(tp[0], tp[1]).min(y) - 0.14;
            let inner = [hw * hand, y - 0.02];
            let outer = [toe_out * hand, toe_y];
            if side == 0 { [inner, outer] } else { [outer, inner] }
        });
    }

    // 3. Thrown-up ploughed snowbanks along both edges (winter only, in BANKS layer).
    //    Open cleanly at the road-facing yard apron and at the two inside shortcut mouths.
    for hand in [-1.0_f64, 1.0] {
        let open: Vec<bool> = (0..=m)
            .map(|k| {
                let d = loop_d[k];
                let [u, v] = SITE.local(loop_cuts[k].at);
                // Keep the yard road-facing driveway and shed apron open on the road side (-v / hand < 0).
                let yard_open = hand < 0.0 && (-40.0..=26.0).contains(&u) && v < 8.0;
                // Keep the two inside shortcuts open on the inside (+side / hand > 0).
                let pond_cut = hand > 0.0 && (98.0..=210.0).contains(&d);
                let shed_cut = hand > 0.0 && (384.0..=476.0).contains(&d);
                yard_open || pond_cut || shed_cut
            })
            .collect();
        let mut from = 0;
        while from <= m {
            let to = (from..=m).find(|&k| open[k]).unwrap_or(m + 1);
            if to >= from + 3 {
                let mut run = loop_cuts[from..to].to_vec();
                let mut feet: Vec<[[f64; 2]; 3]> = (from..to)
                    .map(|k| {
                        let c = &loop_cuts[k];
                        let hw = loop_hws[k];
                        let y = loop_ys[k];
                        let outer_bend = (loop_curv[k] * hand < -0.004) as u8 as f64;
                        let [h0, _, _] = windrow_profile(c.at, c.side.map(|v| v * hand), true);
                        let high = (0.48 + 0.30 * h0 + 0.24 * outer_bend).clamp(0.45, 0.95);
                        let foot = hw - 0.14;
                        let top = foot + 0.78 + 0.22 * outer_bend;
                        let toe = top + 1.55;
                        let tp = [c.at[0] + c.side[0] * toe * hand, c.at[1] + c.side[1] * toe * hand];
                        let toe_y = ground.height(tp[0], tp[1]).min(y + high) - 0.16;
                        [[foot, y - 0.04], [top, y + high], [toe, toe_y]]
                    })
                    .collect();
                if from > 0 || open[0] {
                    round_end(&mut run, &mut feet, true);
                }
                if to <= m || open[m] {
                    round_end(&mut run, &mut feet, false);
                }
                let kept: Vec<usize> = (0..run.len()).collect();
                let line = |k: usize, e: usize| [feet[k][e][0] * hand, feet[k][e][1]];
                rails(sheets, &run, &kept, Look::Windrow, BANKS, |k| [line(k, 0), line(k, 1)]);
                rails(sheets, &run, &kept, Look::WindrowBack, BANKS, |k| [line(k, 1), line(k, 2)]);
            }
            from = to + 1;
        }
    }

    // 4. Cleared ploughed driveway linking the highway cleanly into the derby yard.
    let (d_from, d_to, d_half) = driveway(SITE);
    let [dx, dz] = [d_to[0] - d_from[0], d_to[1] - d_from[1]];
    let d_len = (dx * dx + dz * dz).sqrt().max(1.0);
    let dir = [dx / d_len, dz / d_len];
    let side = [dir[1], -dir[0]];
    let steps = (d_len / 4.0).ceil().max(2.0) as usize;
    let drive_cuts: Vec<Cut> = (0..=steps)
        .map(|k| {
            let along = d_len * k as f64 / steps as f64;
            Cut {
                at: [d_from[0] + dir[0] * along, d_from[1] + dir[1] * along],
                along,
                side,
                plain: false,
                on_apron: false,
                lanes: 0,
            }
        })
        .collect();
    ribbon(
        sheets,
        &drive_cuts,
        |k, hand| {
            let c = &drive_cuts[k];
            ground.height(c.at[0] + c.side[0] * d_half * hand, c.at[1] + c.side[1] * d_half * hand)
        },
        d_half,
        Look::Driveway,
        1,
    );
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

#[cfg(test)]
#[test]
fn south_bay_pavement_is_continuous() {
    use guns_world::{Pack, maps};
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let roads = Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap();
    let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
    let spot = roads.nearest_drivable([-36842., -24972.], 165_f64.to_radians(), 4000.).unwrap();
    let (sin,cos) = spot.heading.sin_cos();
    let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
    let middles = super::grid::middles(&ground);
    for w in roads.near(spot.at, 30.) {
        let way = &roads.ways[w];
        if way.tunnel { continue; }
        lay_way(&mut sheets, &ground, &roads, &Towns::default(), w, way, &[], &[]);
    }
    let mut triangles = Vec::new();
    for (layers, mid) in sheets.iter().zip(middles) {
        for layer in layers {
            for tri in layer.order.as_chunks::<3>().0 {
                let xyz: [V3;3] = core::array::from_fn(|i| {
                    let k = tri[i] as usize;
                    let mut p = layer.points[k];
                    let [x,y,z] = layer.places[k];
                    p.at = [fine(x-mid.x), fine(y-mid.y), fine(z-mid.z), 0];
                    p.place(mid)
                });
                triangles.push(xyz);
            }
        }
    }
    let (mut holes, mut buried) = (0,0);
    for i in -120..=120 {
        for j in -40..=40 {
            let (a,b) = (i as f64 * 0.05, j as f64 * 0.1);
            let x = spot.centre[0] + sin*a + cos*b;
            let z = spot.centre[1] + cos*a - sin*b;
            let mut top = f64::NEG_INFINITY;
            for &[p,q,r] in &triangles {
                let (u,v) = (q-p,r-p);
                let d = u.x*v.z-u.z*v.x;
                if d.abs() < 1e-9 { continue; }
                let s = ((x-p.x)*v.z - (z-p.z)*v.x)/d;
                let t = ((z-p.z)*u.x - (x-p.x)*u.z)/d;
                if s.min(t) >= -1e-8 && s+t <= 1.00000001 { top = top.max(p.y+s*u.y+t*v.y); }
            }
            if !top.is_finite() { holes+=1; } else if top < ground.height(x,z) { buried+=1; }
        }
    }
    assert_eq!((holes,buried), (0,0));
}

#[test]
fn the_snow_beside_a_road_does_not_stop_where_the_map_cuts_it_in_two() {
    use guns_world::maps;
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/").to_owned() + maps::ALASKA.roads.unwrap()).unwrap();
    let roads = Roads::read(&bytes).unwrap();
    let mut joints = 0;
    for (n, _) in roads.nodes.iter().enumerate() {
        let here: Vec<usize> = roads.at(n).iter().map(|w| *w as usize).collect();
        for w in &here {
            if let Some(o) = carries_on(&roads, *w, n) {
                assert_eq!(carries_on(&roads, o, n), Some(*w), "each is the other's at {:?}", roads.nodes[n].at);
            }
        }
        let [a, b] = here[..] else { continue };
        let (p, q) = (leaves(&roads, a, n), leaves(&roads, b, n));
        if a != b && ploughed(&roads.ways[a]) && ploughed(&roads.ways[b]) && p[0] * q[0] + p[1] * q[1] < -0.9 {
            assert_eq!(carries_on(&roads, a, n), Some(b), "at {:?}", roads.nodes[n].at);
            joints += 1;
        }
    }
    assert!(joints > 100, "{joints}");
}

#[test]
fn the_bed_of_a_road_runs_exactly_under_its_sheet_and_ends_before_a_junction() {
    let cut = |k: usize| {
        let (along, turn) = (k as f64 * 6.0, k as f64 * 0.05);
        Cut { at: [along, 20.0 * turn.sin()], along, side: [turn.sin(), turn.cos()], plain: !(3..37).contains(&k), on_apron: false, lanes: 2 }
    };
    let cuts: Vec<Cut> = (0..40).map(cut).collect();
    let lies: Vec<Lie> = (0..40).map(|k| {
        let high = 30.0 + 2.0 * (k as f64 * 0.3).sin();
        Lie { high: [high, high + 0.2 * (k as f64 * 0.17).cos()], cut: 0.0, fill: [None, None] }
    }).collect();
    let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
    ribbon(&mut sheets, &cuts, |k, hand| lies[k].high[usize::from(hand > 0.0)], 4.0, Look::TwoWay, 2);
    bed(&mut sheets, &cuts, &lies, 4.0);
    let mut beds = 0;
    for square in &sheets {
        for (place, point) in square[BEDS].places.iter().zip(&square[BEDS].points) {
            assert!(sheets.iter().any(|s| s[2].places.iter().zip(&s[2].points).any(|(p, q)| p == place && (q.side, q.half_width) == (point.side, point.half_width))), "{place:?}");
            assert!((18.0..=216.0).contains(&place[0]), "{place:?}");
            beds += 1;
        }
    }
    assert!(beds > 20, "{beds}");
}

#[test]
fn a_road_cut_in_two_by_the_map_has_no_step_where_its_halves_meet() {
    use guns_world::maps;
    let read = |name: &str| std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/").to_owned() + name).unwrap();
    let roads = Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap();
    let ground = Ground::read(&guns_world::Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
    let towns = Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap();
    // The two corners at one end of a way, as they are drawn: in sixteenths of a metre, and across in 63rds.
    let corners = |w: usize, n: usize| {
        let way = &roads.ways[w];
        let s = roads.way_cuts(w, &roads.paint_limits(w));
        s.beyond[usize::from(way.from != n)]?;
        let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
        lay_way(&mut sheets, &ground, &roads, &towns, w, way, &[], &[]);
        let at = roads.nodes[n].at;
        let layers = || sheets.iter().map(|s| &s[layer_of(way.kind)]);
        let mut found: Vec<_> = layers().flat_map(|l| &l.places).zip(layers().flat_map(|l| &l.points))
            .filter(|(p, q)| [p[0], p[2]] == at && q.look & 15 == look_of(way) as u8)
            .map(|(p, q)| (q.side, fine(p[1]))).collect();
        found.sort_unstable();
        found.dedup();
        Some(found)
    };
    let mut joints = 0;
    for n in (0..roads.nodes.len()).filter(|n| roads.at(*n).len() == 2) {
        let [a, b] = [0, 1].map(|i| roads.at(n)[i] as usize);
        if a == b || !matches!(roads.ways[a].kind, Kind::Motorway | Kind::Trunk | Kind::Primary) { continue }
        let (Some(p), Some(q)) = (corners(a, n), corners(b, n)) else { continue };
        assert_eq!((p.len(), &p), (2, &q), "at {:?}", roads.nodes[n].at);
        joints += 1;
    }
    assert!(joints > 50, "{joints}");
}

#[test]
fn shopfront_doorways_stay_clear_of_snow_banks_and_mounds_round_off() {
    use guns_world::{Pack, maps, towns::Build};
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
    let roads = Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap();
    let towns = Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap();
    let mut sheets: Sheets = (0..COUNT).map(|_| Default::default()).collect();
    lay_shop_walkways(&mut sheets, &ground, &roads, &towns);

    // Check downtown shops: every doorway path has no Windrow vertex within 1.1 m of its door centreline.
    let mut downtown_shops = 0usize;
    let mut apron_tris = 0usize;
    let mut bank_points = Vec::new();
    let dt_sq = square_of([-39_400.0, -9_970.0]);
    for sheet in sheets[dt_sq].iter().take(3) {
        for &idx in &sheet.order {
            if (sheet.points[idx as usize].look & 127) == Look::Sidewalk as u8 {
                apron_tris += 1;
            }
        }
    }
    apron_tris /= 3;
    for (p, pt) in sheets[dt_sq][BANKS].places.iter().zip(&sheets[dt_sq][BANKS].points) {
        let half = f64::from(pt.half_width) * 0.25;
        let dx = f64::from(pt.side[0]) / 63.0 * half;
        let dz = f64::from(pt.side[1]) / 63.0 * half;
        bank_points.push([p[0] + dx, p[2] + dz]);
    }
    assert!(apron_tris > 100, "expected cleared downtown shopfront aprons, got {apron_tris} tris");
    assert!(!bank_points.is_empty(), "expected kerb-side snow mounds in downtown square");

    for b in towns.buildings.iter().filter(|b| {
        b.build == Build::Block
            && b.height <= 15.5
            && b.length >= 6.5
            && b.width >= 4.5
            && b.width <= 48.0
            && square_of(b.at.map(f64::from)) == dt_sq
            && super::neighbourhood::DOWNTOWN_CORE.holds(b.at.map(f64::from))
    }) {
        let (oriented, doors) = super::towns::shop_doors(&ground, &roads, b);
        let (s, c) = guns_core::math::sin_cos(f64::from(oriented.heading));
        let [bx, bz] = oriented.at.map(f64::from);
        let front_z = f64::from(oriented.width) * 0.5;
        let out_dir = [-c, s];
        for door_along in doors {
            let door_p = [bx + s * door_along + out_dir[0] * (front_z + 1.0), bz + c * door_along + out_dir[1] * (front_z + 1.0)];
            // Doorway corridor from the wall out to 2.5 m ahead must never contain a snow mound vertex.
            for bp in &bank_points {
                let dx = bp[0] - door_p[0];
                let dz = bp[1] - door_p[1];
                let along_d = (dx * s + dz * c).abs();
                let out_d = dx * out_dir[0] + dz * out_dir[1];
                assert!(
                    !(along_d < 1.0 && out_d > -0.9 && out_d < 1.4),
                    "snow bank point {bp:?} blocks doorway {door_p:?} of shop {:?}", b.at
                );
            }
        }
        downtown_shops += 1;
    }
    assert!(downtown_shops > 30, "expected >30 downtown shops checked, got {downtown_shops}");
}
