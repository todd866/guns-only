//! Roads and railways as a graph, for drawing and for driving along. The file is made from OpenStreetMap;
//! its layout and the rules for traffic are in assets/world/FORMAT.md.

use core::ops::Range;
use std::io::Read;

use guns_core::math::{self, smoothstep};

use crate::{Ground, PackError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    /// Each direction is a way of its own.
    Motorway = 0,
    Trunk = 1,
    Primary = 2,
    Secondary = 3,
    Tertiary = 4,
    Street = 5,
    /// Drives and yards.
    Service = 6,
    /// Of farms and forests.
    Track = 7,
    /// A ramp between big roads.
    Link = 8,
    Rail = 9,
    /// For aircraft on the ground.
    Taxiway = 10,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Surface {
    Asphalt = 0,
    Concrete = 1,
    Gravel = 2,
    Dirt = 3,
    Rails = 4,
}

impl Surface {
    /// Whether wheels raise dust on it.
    pub fn dusty(self) -> bool {
        matches!(self, Surface::Gravel | Surface::Dirt)
    }
}

/// Where ways meet or end.
#[derive(Clone, Debug)]
pub struct Node {
    /// East and north, metres from the middle of the map.
    pub at: [f64; 2],
    /// Which of [`Roads::meetings`] are the ways that touch it.
    pub ways: Range<usize>,
}

/// A stretch between two nodes, the same all along.
#[derive(Clone, Debug)]
pub struct Way {
    pub from: usize,
    pub to: usize,
    pub kind: Kind,
    pub surface: Surface,
    /// Metres, across all lanes.
    pub width: f64,
    /// Both directions together.
    pub lanes: u8,
    /// Usual speed, m/s.
    pub speed: f64,
    /// Only from `from` to `to`.
    pub one_way: bool,
    pub bridge: bool,
    /// Kept so that the graph stays joined. Not drawn.
    pub tunnel: bool,
    pub length: f64,
    points: Range<usize>,
}

impl Way {
    /// Width of a travel lane after allowing for the shoulders.
    /// Keep the paved shoulder and lane spacing in step with made.wgsl.
    pub fn lane_spacing(&self) -> f64 {
        let lanes = f64::from(self.lanes.clamp(1, 7));
        ((self.width - 0.5) / lanes).clamp(0.1, 3.65)
    }

    /// On an undivided single track, leave room for oncoming traffic.
    pub fn right_lane(&self) -> f64 {
        if self.lanes == 1 && !self.one_way { return self.width * 0.2; }
        (f64::from(self.lanes.clamp(1, 7)) - 1.) * 0.5 * self.lane_spacing()
    }

    /// Milled strip beyond the edge stripe, only where there is shoulder to spare.
    pub fn rumble_offset(&self) -> Option<f64> {
        let edge = self.lane_spacing() * f64::from(self.lanes.clamp(1, 7)) * 0.5;
        let paved = matches!(self.surface, Surface::Asphalt | Surface::Concrete);
        let highway = !matches!(self.kind, Kind::Service | Kind::Street | Kind::Track | Kind::Taxiway | Kind::Rail);
        (paved && highway && self.width * 0.5 - edge >= 0.9).then_some(edge + 0.49)
    }
}

pub struct Roads {
    pub nodes: Vec<Node>,
    pub ways: Vec<Way>,
    /// Numbers of ways, grouped by the node they touch.
    pub meetings: Vec<u32>,
    points: Vec<[f32; 2]>,
    /// Metres from the start of its way to each point.
    walked: Vec<f32>,
    /// Numbers of the ways that pass through each square of the map.
    squares: Vec<Vec<u32>>,
}

/// Survey order also indexes the two drivers' shared cuts.
pub const PLOUGH_WAYS:&[usize]=&[2121,2122,2123,2124,2125,2126,2195,2745,2746,2747,1659,1660,1757];

const HEADER: usize = 32;
/// Squares to a side of the map, for finding what is near.
const SQUARES: usize = 128;
const HALF: f64 = crate::NEAR_HALF;

fn square(v: f64) -> usize {
    ((v + HALF) / (2.0 * HALF / SQUARES as f64)).clamp(0.0, SQUARES as f64 - 1.0) as usize
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1])).sqrt()
}

// Sample a quadratic tangent to both surveyed legs. The nearest point
// to the old apex moves by trim*sin(turn/2)/2. Keep each trim below
// half its leg so consecutive corners cannot consume one another.
fn round_gravel(line: &[[f32;2]], half: f64) -> Vec<[f32;2]> {
    let mut result = vec![line[0]];
    for tri in line.windows(3) {
        let [a,b,c] = [tri[0],tri[1],tri[2]].map(|p| p.map(f64::from));
        let (left,right) = (distance(a,b),distance(b,c));
        let axis = |q:[f64;2],d:f64| [(q[0]-b[0])/d.max(1e-8),(q[1]-b[1])/d.max(1e-8)];
        let (u,v) = (axis(a,left),axis(c,right));
        let sin = 0.5*(math::sq(u[0]+v[0])+math::sq(u[1]+v[1])).sqrt();
        let trim = (0.5*left.min(right)-0.125).min(1.10/sin.max(0.1)).min(7.);
        // At the apex the radius is trim*cos²(turn/2)/sin(turn/2).
        // Reject folds which would turn the inner ribbon back on itself.
        if sin<0.15 || trim<1.25 || trim*(1.-sin*sin) < (half+0.18)*sin {
            result.push(tri[1]);
            continue;
        }
        // Keep an actual sample at the apex so a chord never cuts it off.
        let steps = 2 * (sin*5.5).ceil() as usize;
        for i in 0..=steps {
            let t = i as f64/steps as f64;
            result.push(core::array::from_fn(|k| (b[k]+trim*(math::sq(1.-t)*u[k]+t*t*v[k])) as f32));
        }
    }
    result.push(line[line.len()-1]);
    result
}

struct Columns<'a>(&'a [u8]);

impl<'a> Columns<'a> {
    fn take<const N: usize, T>(&mut self, count: usize, read: impl Fn([u8; N]) -> T) -> Result<Vec<T>, PackError> {
        let (mine, rest) = self.0.split_at_checked(count * N).ok_or(PackError::Damaged)?;
        self.0 = rest;
        Ok(mine.as_chunks::<N>().0.iter().map(|b| read(*b)).collect())
    }
}

impl Roads {
    pub fn read(bytes: &[u8]) -> Result<Roads, PackError> {
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        if bytes.len() < HEADER || &bytes[..8] != b"GOROADS1" || word(8) != 1 {
            return Err(PackError::Foreign);
        }
        let (n, w, p) = (word(12) as usize, word(16) as usize, word(20) as usize);
        let mut body = Vec::new();
        let mut packed = &bytes[HEADER..];
        ruzstd::decoding::StreamingDecoder::new(&mut packed).ok().and_then(|mut d| d.read_to_end(&mut body).ok()).ok_or(PackError::Damaged)?;
        let mut c = Columns(&body);
        let quarter = |b: [u8; 4]| i32::from_le_bytes(b) as f64 * 0.25;
        let (east, north) = (c.take(n, quarter)?, c.take(n, quarter)?);
        let (from, to) = (c.take(w, u32::from_le_bytes)?, c.take(w, u32::from_le_bytes)?);
        let count = c.take(w, u16::from_le_bytes)?;
        let byte = |b: [u8; 1]| b[0];
        let (kind, surface, width, lanes, speed, flags) =
            (c.take(w, byte)?, c.take(w, byte)?, c.take(w, byte)?, c.take(w, byte)?, c.take(w, byte)?, c.take(w, byte)?);
        let (step_east, step_north) = (c.take(p, i16::from_le_bytes)?, c.take(p, i16::from_le_bytes)?);

        let mut roads = Roads {
            nodes: east.iter().zip(&north).map(|(e, n)| Node { at: [*e, *n], ways: 0..0 }).collect(),
            ways: Vec::with_capacity(w),
            meetings: Vec::with_capacity(2 * w),
            points: Vec::with_capacity(p + 2 * w),
            walked: Vec::with_capacity(p + 2 * w),
            squares: vec![Vec::new(); SQUARES * SQUARES],
        };
        let mut next = 0;
        for i in 0..w {
            let (from, to) = (from[i] as usize, to[i] as usize);
            if from.max(to) >= n || next + count[i] as usize > p {
                return Err(PackError::Damaged);
            }
            let first = roads.points.len();
            let (mut at, mut length) = (roads.nodes[from].at, 0.0);
            let mut put = |q: [f64; 2], at: &mut [f64; 2]| {
                length += distance(*at, q);
                *at = q;
                roads.points.push(q.map(|v| v as f32));
                roads.walked.push(length as f32);
            };
            put(at, &mut at);
            for k in next..next + count[i] as usize {
                put([at[0] + step_east[k] as f64 * 0.25, at[1] + step_north[k] as f64 * 0.25], &mut at);
            }
            put(roads.nodes[to].at, &mut at);
            next += count[i] as usize;
            let kind = kind_of(kind[i])?;
            let surface = surface_of(surface[i])?;
            let width = width[i] as f64 * 0.25;
            if surface == Surface::Gravel && matches!(kind,Kind::Primary|Kind::Secondary|Kind::Tertiary|Kind::Street)
                && flags[i] & 6 == 0 && count[i] > 0 {
                // Round once, before the spatial index, contact strips and
                // road mesh diverge. Recompute stations on the stored points.
                let curve = round_gravel(&roads.points[first..],width*0.5);
                roads.points.truncate(first);
                roads.walked.truncate(first);
                length = 0.;
                let mut last = roads.nodes[from].at;
                for point in curve {
                    let here = point.map(f64::from);
                    length += distance(last,here);
                    roads.points.push(point);
                    roads.walked.push(length as f32);
                    last = here;
                }
            }
            roads.ways.push(Way {
                from,
                to,
                kind,
                surface,
                width,
                lanes: lanes[i],
                speed: speed[i] as f64,
                one_way: flags[i] & 1 != 0,
                bridge: flags[i] & 2 != 0,
                tunnel: flags[i] & 4 != 0,
                length,
                points: first..roads.points.len(),
            });
        }
        roads.join();
        Ok(roads)
    }

    fn join(&mut self) {
        let mut touching: Vec<Vec<u32>> = vec![Vec::new(); self.nodes.len()];
        for (i, way) in self.ways.iter().enumerate() {
            touching[way.from].push(i as u32);
            if way.to != way.from {
                touching[way.to].push(i as u32);
            }
            for pair in self.points[way.points.clone()].windows(2) {
                let [a, b] = [pair[0], pair[1]].map(|p| p.map(|v| v as f64));
                for row in square(a[1].min(b[1]))..=square(a[1].max(b[1])) {
                    for column in square(a[0].min(b[0]))..=square(a[0].max(b[0])) {
                        let here = &mut self.squares[row * SQUARES + column];
                        if here.last() != Some(&(i as u32)) {
                            here.push(i as u32);
                        }
                    }
                }
            }
        }
        for (node, ways) in self.nodes.iter_mut().zip(touching) {
            let first = self.meetings.len();
            self.meetings.extend(ways);
            node.ways = first..self.meetings.len();
        }
    }

    /// Every point of a way, ends included: east and north.
    pub fn line(&self, way: usize) -> &[[f32; 2]] {
        &self.points[self.ways[way].points.clone()]
    }

    /// Metres from the start of a way to each of its points.
    pub fn walked(&self, way: usize) -> &[f32] {
        &self.walked[self.ways[way].points.clone()]
    }

    /// The ways that touch a node.
    pub fn at(&self, node: usize) -> &[u32] {
        &self.meetings[self.nodes[node].ways.clone()]
    }

    /// The place `metres` from the start of a way, and which way it heads there, radians.
    pub fn along(&self, way: usize, metres: f64) -> ([f64; 2], f64) {
        let (line, walked) = (self.line(way), self.walked(way));
        let k = walked.partition_point(|w| (*w as f64) <= metres).clamp(1, line.len() - 1);
        let [a, b] = [line[k - 1], line[k]].map(|p| p.map(|v| v as f64));
        let (from, to) = (walked[k - 1] as f64, walked[k] as f64);
        let t = if to > from { ((metres - from) / (to - from)).clamp(0.0, 1.0) } else { 0.0 };
        ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], math::atan2(b[0] - a[0], b[1] - a[1]))
    }

    /// Height of the end of a bridge. A long one is several ways, and where they join there is no bank: there it lies
    /// on the line between the banks further on.
    fn bank(&self, node: usize, from: usize, ground: &Ground, hops: u32) -> f64 {
        let here = ground.height(self.nodes[node].at[0], self.nodes[node].at[1]);
        let others = self.at(node).iter().map(|o| *o as usize).filter(|o| *o != from);
        if hops == 0 || !self.at(node).iter().all(|o| self.ways[*o as usize].bridge) {
            return here;
        }
        // The nearer bank counts for more.
        let far = |o: usize| self.ways[o].length.max(1.0);
        let end = |o: usize| if self.ways[o].from == node { self.ways[o].to } else { self.ways[o].from };
        let mine = self.bank(end(from), from, ground, hops - 1);
        let (sum, weight) = others.fold((mine / far(from), 1.0 / far(from)), |(s, w), o| (s + self.bank(end(o), o, ground, hops - 1) / far(o), w + 1.0 / far(o)));
        (sum / weight).max(here)
    }

    /// Height of what a wheel stands on `metres` along a way: the ground, or the deck of a bridge, which runs
    /// straight from one bank to the other and never dips into the ground between.
    pub fn deck(&self, way: usize, metres: f64, ground: &Ground) -> f64 {
        let w = &self.ways[way];
        let ([east, north], _) = self.along(way, metres);
        let here = ground.height(east, north);
        if !w.bridge {
            return here;
        }
        let [a, b] = [w.from, w.to].map(|n| self.bank(n, way, ground, 6));
        let t = (metres / w.length.max(1e-3)).clamp(0.0, 1.0);
        (a + (b - a) * t).max(here)
    }

    /// At an abutment either edge may already be resting on the bank.
    pub fn deck_section(&self, w: usize, c: Cut, ground: &Ground) -> Lie {
        let half = self.ways[w].width*0.5;
        let deck = self.deck(w,c.along,ground);
        let high = [-half,half].map(|x| deck.max(ground.height(c.at[0]+x*c.side[0],c.at[1]+x*c.side[1])));
        Lie { high, cut:0., fill:[None;2] }
    }

    /// Numbers of the ways that pass within `reach` metres of a place.
    pub fn near(&self, at: [f64; 2], reach: f64) -> Vec<usize> {
        let mut found: Vec<u32> = Vec::new();
        for row in square(at[1] - reach)..=square(at[1] + reach) {
            for column in square(at[0] - reach)..=square(at[0] + reach) {
                found.extend(&self.squares[row * SQUARES + column]);
            }
        }
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|w| w as usize).filter(|w| self.away(*w, at) <= reach).collect()
    }

    /// Metres from a place to the middle of a way.
    pub fn away(&self, way: usize, at: [f64; 2]) -> f64 {
        self.line(way).windows(2).map(|p| to_line(at, p[0].map(|v| v as f64), p[1].map(|v| v as f64))).fold(f64::MAX, f64::min)
    }

    /// The junction inserts extra cross sections where the paint stops.
    pub fn paint_limits(&self, w: usize) -> [f64;2] {
        let way = &self.ways[w];
        // Nothing is painted where roads cross.
        let clear = |node: usize| {
            let widest = self.at(node).iter().map(|o| &self.ways[*o as usize]).filter(|o| o.kind != Kind::Rail).map(|o| o.width).fold(0.0, f64::max);
            if self.at(node).len() > 2 { widest * 0.5 + 5.0 } else { 0.0 }
        };
        let (start, end) = (clear(way.from), way.length - clear(way.to));
        [start,end]
    }

    /// A bend shared by two ways needs the same cross-section on both sides of the node.
    /// Intersect the two offset edges. Leave junctions, switchbacks and bridge decks alone.
    pub fn way_cuts(&self, w: usize, between: &[f64]) -> Cuts {
        let line: Vec<_> = self.line(w).iter().map(|p| p.map(f64::from)).collect();
        let mut out = cuts(&line, between);
        let way = &self.ways[w];
        if way.bridge || way.tunnel || matches!(way.kind, Kind::Rail | Kind::Taxiway) { return out; }
        let last = out.places.len() - 1;
        for (node, k) in [(way.from, 0), (way.to, last)] {
            let &[a,b] = self.at(node) else { continue };
            let other = if a as usize == w { b } else { a } as usize;
            let next = &self.ways[other];
            if other == w || next.width != way.width || next.tunnel || next.bridge
                || matches!(next.kind, Kind::Rail | Kind::Taxiway) { continue; }
            let points = self.line(other);
            let n = points.len();
            let (at,adj) = if node == next.from { (0,1) } else { (n-1,n-2) };
            let p = points[at].map(f64::from);
            if p != out.places[k].at { continue; }
            let q = points[adj].map(f64::from);
            let len = distance(p,q);
            if len < 0.01 { continue; }
            let scale = if k == 0 { -1. / len } else { 1. / len };
            let [x,z] = [(q[1]-p[1])*scale, (p[0]-q[0])*scale];
            let [u,v] = out.places[k].side;
            let dot = u*x + v*z;
            if dot > 0.5 {
                out.places[k].side = [(u+x)/(1.+dot), (v+z)/(1.+dot)];
                // Its points as far as its second cut can depend on them, starting from here.
                let away: Vec<_> = if at == 0 { points.iter().take(3).map(|p| p.map(f64::from)).collect() }
                    else { points.iter().rev().take(3).map(|p| p.map(f64::from)).collect() };
                let marks = self.paint_limits(other).map(|m| if at == 0 { m } else { next.length - m });
                let c = cuts(&away, &marks).places[1];
                out.beyond[usize::from(k != 0)] = Some(Cut { side: if k == 0 { c.side.map(|v| -v) } else { c.side }, ..c });
            }
        }
        out
    }

    /// The closest drivable road spot to `at` within `max_reach` metres, aligned to the right-hand lane facing closest to
    /// `preferred_heading` (or the way's own direction on a one-way road). Excludes rails, taxiways and tunnels.
    pub fn nearest_drivable(&self, at: [f64; 2], preferred_heading: f64, max_reach: f64) -> Option<RoadSpot> {
        let mut best: Option<(f64, usize, f64, [f64; 2], f64)> = None;
        for reach in [45.0, 180.0, 700.0, max_reach] {
            let r = reach.min(max_reach);
            for way in self.near(at, r) {
                let w = &self.ways[way];
                if w.tunnel || matches!(w.kind, Kind::Rail | Kind::Taxiway) {
                    continue;
                }
                let (line, walked) = (self.line(way), self.walked(way));
                for (k, pair) in line.windows(2).enumerate() {
                    let [a, b] = [pair[0], pair[1]].map(|p| p.map(|v| v as f64));
                    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
                    let len_sq = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
                    let t = ((q[0] * d[0] + q[1] * d[1]) / len_sq).clamp(0.0, 1.0);
                    let centre = [a[0] + d[0] * t, a[1] + d[1] * t];
                    let dist = distance(at, centre);
                    // Prefer main highway/street over tiny service drives when both are nearly equally close.
                    let rank = dist + match w.kind {
                        Kind::Motorway | Kind::Trunk | Kind::Primary => 0.0,
                        Kind::Secondary | Kind::Tertiary | Kind::Link => 1.5,
                        Kind::Street => 3.0,
                        _ => 6.0,
                    };
                    if best.is_none_or(|b| rank < b.0) {
                        let along = walked[k] as f64 + (walked[k + 1] - walked[k]) as f64 * t;
                        let heading = math::atan2(d[0], d[1]);
                        best = Some((rank, way, along, centre, heading));
                    }
                }
            }
            if best.is_some() || r >= max_reach {
                break;
            }
        }
        let (_, way, along, centre, raw_heading) = best?;
        let w = &self.ways[way];
        let heading = if w.one_way {
            raw_heading
        } else {
            let fwd_diff = math::wrap_pi(raw_heading - preferred_heading).abs();
            let rev = math::wrap_pi(raw_heading + core::f64::consts::PI);
            let rev_diff = math::wrap_pi(rev - preferred_heading).abs();
            if rev_diff < fwd_diff { rev } else { raw_heading }
        };
        let (s, c) = math::sin_cos(heading);
        let lane_offset = w.right_lane();
        let lane_at = [centre[0] + c * lane_offset, centre[1] - s * lane_offset];
        Some(RoadSpot {
            way,
            along,
            at: lane_at,
            centre,
            heading,
            width: w.width,
            surface: w.surface,
            kind: w.kind,
            distance: distance(at, centre),
        })
    }
}

/// A snapped point in the right-hand lane of a drivable road, facing the proper direction of travel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadSpot {
    pub way: usize,
    pub along: f64,
    /// Right-hand lane position, east and north, metres.
    pub at: [f64; 2],
    /// Road centreline position, east and north, metres.
    pub centre: [f64; 2],
    /// Forward travel heading along the road, radians.
    pub heading: f64,
    pub width: f64,
    pub surface: Surface,
    pub kind: Kind,
    /// Distance from the queried point to the road centreline, metres.
    pub distance: f64,
}

/// Metres from a place to a straight line between two others.
pub fn to_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
    let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
    distance(q, [d[0] * t, d[1] * t])
}

/// Metres between the cuts across a way where the ground calls for one.
pub const CUT: f64 = 14.0;
/// An edge of a road never hangs further below its middle than this for each metre of its half-width.
const HANG: f64 = 0.12;
/// The fill under the edge of a road falls this many metres for each metre out. Ours: about as steep as loose earth lies. (judgement)
pub const FILL: f64 = 1.0;
/// How far out the ground is looked for under a fill, and in what steps.
const SO_FAR: f64 = 24.0;
const OUT: f64 = 0.5;

/// One place where a way is cut across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The middle of the way there, east and north.
    pub at: [f64; 2],
    /// Metres from the start of the way.
    pub along: f64,
    /// The way to its right-hand edge: a unit vector, and longer at a corner, so that the edges stay parallel.
    pub side: [f64; 2],
}

/// Everywhere a way is cut across, the same for the picture as for a wheel.
#[derive(Clone, Debug, PartialEq)]
pub struct Cuts {
    /// From the start of the way: at each of its points, and between them every [`CUT`] metres at most. `between` are further
    /// places, as metres from the start, each kept clear of the ends of its piece.
    pub places: Vec<Cut>,
    /// For each of the way's points, which cut is there.
    pub at: Vec<usize>,
    /// Where another way carries this one on, past its start and past its end: the first cut across that one, turned as
    /// these are. What raises the other at the joint has to raise this one too.
    pub beyond: [Option<Cut>; 2],
}

pub fn cuts(line: &[[f64; 2]], between: &[f64]) -> Cuts {
    let unit = |d: [f64; 2]| {
        let long = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
        [d[0] / long, d[1] / long]
    };
    let ways: Vec<[f64; 2]> = line.windows(2).map(|p| unit([p[1][0] - p[0][0], p[1][1] - p[0][1]])).collect();
    let mut out: Vec<Cut> = Vec::new();
    let mut at = vec![0];
    let mut walked = 0.0;
    for (k, p) in line.iter().enumerate() {
        let (before, after) = (ways[k.saturating_sub(1).min(ways.len() - 1)], ways[k.min(ways.len() - 1)]);
        let across = unit([before[1] + after[1], -before[0] - after[0]]);
        // Wider at a corner, so that the edges stay parallel.
        let lean = (across[0] * after[1] - across[1] * after[0]).max(0.55);
        out.push(Cut { at: *p, along: walked, side: across.map(|v| v / lean) });
        if let Some(q) = line.get(k + 1) {
            let long = ((q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1])).sqrt();
            let steps = (long / CUT).ceil() as usize;
            let side = [after[1], -after[0]];
            let mut stops: Vec<f64> = (1..steps).map(|i| i as f64 / steps as f64 * long).collect();
            stops.extend(between.iter().map(|v| v - walked).filter(|v| *v > 0.5 && *v < long - 0.5));
            stops.sort_by(f64::total_cmp);
        stops.dedup_by(|a,b| (*a-*b).abs() < 0.001);
            out.extend(stops.iter().map(|t| Cut { at: [p[0] + after[0] * t, p[1] + after[1] * t], along: walked + t, side }));
            walked += long;
            at.push(out.len());
        }
    }
    Cuts { places: out, at, beyond: [None; 2] }
}

/// Across ground that leans less than this, a road lies as the ground does.
const CAMBER: f64 = 0.06;
/// From there to this it is cut more and more nearly level; beyond it, level.
const CUT_IN: f64 = 0.18;

/// How a way that is not on a bridge lies at one cut across it.
///
/// A road on a hillside is cut into it on one side and built up on the other, and is level across. The ground's cells are 30 m
/// wide, far more than a road, so they cannot show that. So across gentle ground the way lies as the ground does, and where the
/// ground leans it stands in for the cut: nearly level, never under the ground, and the fill under its lower edge falls to the
/// ground. (judgement)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lie {
    /// How high each edge is, the left-hand one first.
    pub high: [f64; 2],
    /// How nearly it has been cut level, from nothing to all.
    pub cut: f64,
    /// Under each edge, its right-hand one first: how far out from the middle of the way the fill meets the ground, and how high
    /// it is there. Nothing where the ground is already at the edge.
    pub fill: [Option<[f64; 2]>; 2],
}

/// The same at `at`, the middle of a way, whose right-hand edge lies `half` metres along `side`: over this ground.
pub fn lie(ground: &dyn Fn(f64, f64) -> f64, at: [f64; 2], side: [f64; 2], half: f64) -> Lie {
    supported(ground, at, side, half, false)
}

fn supported(ground: &dyn Fn(f64,f64)->f64, at: [f64;2], side: [f64;2], half: f64, gravel: bool) -> Lie {
    let place = |hand: f64, out: f64| [at[0] + side[0] * out * hand, at[1] + side[1] * out * hand];
    let low = ground(at[0], at[1]) - HANG * half;
    let edges = [-1.0, 1.0].map(|hand| ground(place(hand, half)[0], place(hand, half)[1]).max(low));
    let slope = (edges[0] - edges[1]).abs() / (2.0 * half);
    // A gravel bend follows the hillside. Levelling the low edge as the
    // survey turns across a slope builds a ramp under the inside wheels.
    // Keep the natural camber up to 6%, then ease towards a 9.5% limit.
    let cut = if gravel && slope > CAMBER {
        let room = 0.095 - CAMBER;
        let kept = CAMBER + room * (1. - math::exp(-(slope - CAMBER) / room));
        (1. - kept / slope).max(0.)
    } else {
        smoothstep(slope, CAMBER, CUT_IN)
    };
    let top = edges[0].max(edges[1]);
    let high = edges.map(|h| h + (top - h) * cut);
    let mut bed = Lie { high, cut, fill: [None;2] };
    bank(&mut bed,ground,Cut {at,side,along:0.},half,gravel);
    bed
}

fn bank(bed: &mut Lie, ground: &dyn Fn(f64,f64)->f64, c: Cut, half: f64, gravel: bool) {
    let place = |hand: f64, out: f64| [c.at[0]+c.side[0]*out*hand,c.at[1]+c.side[1]*out*hand];
    let fill = |hand: f64, high: f64| {
        // Allow a shallow runout on loose roads. Beyond it, resume
        // the rock slope so a tall fill cannot spread across the valley.
        // The mesh and tyres share the chord to this ground intersection.
        let drop = |out: f64| FILL * out - if gravel { 0.86 * out.min(4.0) } else { 0. };
        let (bank, at) = (|out: f64| high - drop(out), |out: f64| ground(place(hand, out)[0], place(hand, out)[1]));
        if at(half) > bank(0.0) - 0.02 {
            return None;
        }
        let mut out = 0.0;
        while out < SO_FAR && at(half + out) < bank(out) {
            out += OUT;
        }
        let (mut low, mut near) = ((out - OUT).max(0.0), out);
        for _ in 0..6 {
            let mid = 0.5 * (low + near);
            if at(half + mid) < bank(mid) { low = mid } else { near = mid }
        }
        Some([half + near, bank(near).max(at(half + near))])
    };
    bed.fill = [fill(1.0, bed.high[1]), fill(-1.0, bed.high[0])];
}

/// Height above bare earth shared by the road sheet and the wheel contact.
pub const PAVING: f64 = 0.12;

/// Sample the same supported cross sections for the mesh and the suspension.
/// When taking a slice include a neighbour to either side. A ridge in one
/// interval can raise both its ends, but the rise never propagates further.
pub fn roadbed(cuts: &[Cut], half: f64, kind: Kind, ground: &dyn Fn(f64,f64)->f64) -> Vec<Lie> {
    bed(cuts, half, kind, ground, false)
}

pub fn way_bed(cuts: &Cuts, part: std::ops::Range<usize>, way: &Way, ground: &dyn Fn(f64,f64)->f64) -> Vec<Lie> {
    let [before,after] = cuts.beyond;
    let (before,after) = (before.filter(|_| part.start == 0), after.filter(|_| part.end == cuts.places.len()));
    let all: Vec<Cut> = before.into_iter().chain(cuts.places[part].iter().copied()).chain(after).collect();
    let mut lies = bed(&all, way.width*0.5, way.kind, ground, way.surface == Surface::Gravel && way.kind != Kind::Track);
    lies.truncate(all.len() - usize::from(after.is_some()));
    lies.drain(..usize::from(before.is_some()));
    lies
}

fn bed(cuts: &[Cut], half: f64, kind: Kind, ground: &dyn Fn(f64,f64)->f64, gravel: bool) -> Vec<Lie> {
    let mut lies: Vec<_> = cuts.iter().map(|c| supported(ground,c.at,c.side,half,gravel)).collect();
    if matches!(kind, Kind::Motorway | Kind::Trunk | Kind::Primary) {
        let mut lift = vec![0.0_f64; cuts.len()];
        for (k, pair) in cuts.windows(2).enumerate() {
            let (a,b) = (lies[k], lies[k + 1]);
            for t in [0.0, 0.5, 1.0] {
                for across in [-0.5, 0.0, 0.5] {
                    let at = |c: &Cut, axis: usize| c.at[axis] + c.side[axis] * half * across;
                    let pos = |axis| at(&pair[0], axis) * (1.0 - t) + at(&pair[1], axis) * t;
                    let height = |l: Lie| 0.5 * (l.high[0] * (1.0 - across) + l.high[1] * (1.0 + across));
                    let gap = ground(pos(0), pos(1)) - (height(a) * (1.0 - t) + height(b) * t);
                    if gap > 0.0 {
                        for d in &mut lift[k..=k + 1] { *d = d.max((gap + 0.04).min(0.45)); }
                    }
                }
            }
        }
        for ((lie, rise),cut) in lies.iter_mut().zip(lift).zip(cuts) {
            if rise > 0. {
                lie.high = lie.high.map(|h| h + rise);
                bank(lie,ground,*cut,half,gravel);
            }
        }
    }
    lies
}

fn kind_of(b: u8) -> Result<Kind, PackError> {
    use Kind::*;
    [Motorway, Trunk, Primary, Secondary, Tertiary, Street, Service, Track, Link, Rail, Taxiway].get(b as usize).copied().ok_or(PackError::Damaged)
}

fn surface_of(b: u8) -> Result<Surface, PackError> {
    use Surface::*;
    [Asphalt, Concrete, Gravel, Dirt, Rails].get(b as usize).copied().ok_or(PackError::Damaged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    static ROADS: LazyLock<Roads> = LazyLock::new(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        Roads::read(&bytes).unwrap()
    });

    #[test]
    fn gravel_hairpin_preserves_tangents_and_both_running_edges() {
        let survey = [[-9407.25,50881.],[-9405.75,50867.],[-9399.75,50859.25],
                      [-9395.25,50859.25],[-9391.5,50862.],[-9388.25,50866.5],[-9377.5,50915.75]];
        let half = 3.375;
        let rounded = round_gravel(&survey,half);
        assert_eq!(rounded.first(),survey.first());
        assert_eq!(rounded.last(),survey.last());
        let line: Vec<_> = rounded.iter().map(|p| p.map(f64::from)).collect();
        for point in survey {
            assert!(line.windows(2).any(|q| to_line(point.map(f64::from),q[0],q[1])<0.56));
        }
        let mut worst = 1.0_f64;
        for q in line.windows(3) {
            let (a,b,c) = (q[0],q[1],q[2]);
            let dot = (b[0]-a[0])*(c[0]-b[0])+(b[1]-a[1])*(c[1]-b[1]);
            worst = worst.min(dot/(distance(a,b)*distance(b,c)));
        }
        println!("largest change {:.2} degrees",math::acos(worst).to_degrees());
        assert!(worst > 0.97);
        for pair in cuts(&line,&[]).places.windows(2) {
            for edge in [-half,half] {
                let advance: f64 = (0..2).map(|k| {
                    let d = pair[1].at[k]-pair[0].at[k];
                    d*(d+edge*(pair[1].side[k]-pair[0].side[k]))
                }).sum();
                assert!(advance>0.);
            }
        }
        let tight = [[0.,0.],[1.,0.],[0.,0.]];
        assert_eq!(round_gravel(&tight,half),tight);
    }

    #[test]
    fn a_way_is_walked_from_end_to_end() {
        let r = &*ROADS;
        assert!(r.ways.len() > 50_000 && r.nodes.len() > 40_000);
        for (i, w) in r.ways.iter().enumerate().step_by(97) {
            let line = r.line(i);
            assert!(line.len() >= 2 && w.width > 1.0 && w.lanes > 0 && w.speed > 0.0);
            assert!(distance(r.along(i, 0.0).0, r.nodes[w.from].at) < 0.05);
            assert!(distance(r.along(i, w.length).0, r.nodes[w.to].at) < 0.05);
            let (middle, _) = r.along(i, w.length * 0.5);
            assert!(r.near(middle, 1.0).contains(&i));
            assert!(r.at(w.from).contains(&(i as u32)));
        }
    }

    /// Bridges made of several ways do not dip to the water where they join, and both ways agree how high that is.
    #[test]
    fn a_long_bridge_runs_level() {
        let r = &*ROADS;
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        let ground = Ground::read(&crate::Pack::open(&bytes).unwrap()).unwrap();
        let mut joints = 0;
        for n in 0..r.nodes.len() {
            let ways: Vec<usize> = r.at(n).iter().map(|w| *w as usize).collect();
            if ways.len() < 2 || !ways.iter().all(|w| r.ways[*w].bridge && !r.ways[*w].tunnel) {
                continue;
            }
            joints += 1;
            let heights: Vec<f64> = ways.iter().map(|w| r.deck(*w, if r.ways[*w].from == n { 0.0 } else { r.ways[*w].length }, &ground)).collect();
            assert!(heights.iter().all(|h| (h - heights[0]).abs() < 0.3), "{n}: {heights:?}");
        }
        assert!(joints > 10, "{joints}");
        // The way down from the city to the port, over the creek.
        let (over, _) = (0..r.nodes.len()).filter(|n| r.at(*n).iter().all(|w| r.ways[*w as usize].bridge)).map(|n| (n, distance(r.nodes[n].at, [-39_487.0, -9_366.0]))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let w = r.at(over)[0] as usize;
        let deck = r.deck(w, if r.ways[w].from == over { 0.0 } else { r.ways[w].length }, &ground);
        assert!(deck - ground.height(r.nodes[over].at[0], r.nodes[over].at[1]) > 4.0, "{deck}");
    }

    /// Someone can drive from the airfield's gate to the farms at Palmer.
    #[test]
    fn the_roads_are_joined_up() {
        let r = &*ROADS;
        let nearest = |at: [f64; 2]| (0..r.nodes.len()).filter(|n| r.at(*n).iter().any(|w| r.ways[*w as usize].kind == Kind::Tertiary)).min_by(|a, b| distance(r.nodes[*a].at, at).total_cmp(&distance(r.nodes[*b].at, at))).unwrap();
        let (start, goal) = (nearest([-36_000.0, -9_000.0]), nearest([2_000.0, 32_000.0]));
        let (mut seen, mut next) = (vec![false; r.nodes.len()], vec![start]);
        while let Some(n) = next.pop() {
            if !core::mem::replace(&mut seen[n], true) {
                next.extend(r.at(n).iter().map(|w| &r.ways[*w as usize]).filter(|w| w.kind != Kind::Rail && (!w.one_way || w.from == n)).map(|w| if w.from == n { w.to } else { w.from }));
            }
        }
        assert!(seen[goal]);
    }

    #[test]
    fn gravel_keeps_a_bounded_bank_as_the_hill_steepens() {
        for sign in [-1., 1.] {
            let mut last = 0.;
            for i in 0..=50 {
                let slope = f64::from(i) / 100.;
                let ground = |x: f64, _: f64| sign * slope * x;
                let bed = supported(&ground, [0.;2], [1.,0.], 3., true);
                let bank = sign * (bed.high[1] - bed.high[0]) / 6.;
                assert!((bed.high[usize::from(sign > 0.)] - slope * 3.).abs() < 1e-9);
                assert!(bank >= last - 1e-9 && bank <= 0.095 + 1e-9);
                if slope <= CAMBER { assert!((bank - slope).abs() < 1e-9); }
                last = bank;
            }
            assert!(last > 0.095 - 0.001);
        }
    }

    #[test]
    fn gravel_runout_meets_the_ground_on_either_side_without_moving_the_road() {
        for sign in [-1., 1.] {
            let ground = |x: f64, _: f64| (x * sign).clamp(-3., 3.) * 0.10;
            let gentle = supported(&ground, [0.; 2], [1., 0.], 3., true);
            let mut steep = gentle;
            bank(&mut steep, &ground, Cut { at:[0.;2], side:[1.,0.], along:0. }, 3., false);
            assert_eq!(steep.high, gentle.high);
            let k = usize::from(sign > 0.);
            let [r, h] = gentle.fill[k].unwrap();
            assert!(r > steep.fill[k].unwrap()[0] && r <= 7.);
            assert!((h - ground(-sign * r, 0.)).abs() < 0.01);
            assert!(((gentle.high[1-k] - h)/(r - 3.) - 0.14).abs() < 0.01);
        }
    }

    /// On flat ground a way lies where the ground is. Across a hillside it is level, on its uphill edge, and the fill under its
    /// lower edge meets the ground.
    #[test]
    fn ridge_support_reaches_both_shoulders_and_is_the_same_in_a_local_slice() {
        let cuts: Vec<_> = (0..6).map(|i| Cut { at:[0.,i as f64*4.], side:[1.,0.], along:i as f64*4. }).collect();
        let ground = |x:f64,z:f64| (0.22 - x.abs() - (z-6.).abs()).max(0.);
        let full = roadbed(&cuts,4.,Kind::Trunk,&ground);
        let local = roadbed(&cuts[1..5],4.,Kind::Trunk,&ground);
        assert_eq!(&full[2..4],&local[1..3]);
        for edge in &full[1..3] {
            assert_eq!(edge.high,[0.26;2]);
            assert!(edge.fill.iter().all(|end| end.is_some_and(|[out,y]| out>4. && y.abs()<0.01)));
        }
        assert_eq!(full[3].high,[0.;2]);
        assert_eq!(roadbed(&cuts,4.,Kind::Street,&ground)[2].high,[0.;2]);
    }

    #[test]
    fn a_way_lies_level_over_a_hillside() {
        let (at, side) = ([100.0, 200.0], [1.0, 0.0]);
        let flat = lie(&|_, _| 50.0, at, side, 3.5);
        assert_eq!(flat, Lie { high: [50.0; 2], cut: 0.0, fill: [None, None] });
        // Across ground that leans a little, it lies as the ground does, and a little under the ground's own edge where it falls away.
        let gentle = lie(&|x, _| 100.0 + 0.04 * (x - 100.0), at, side, 3.5);
        assert_eq!(gentle, Lie { high: [99.86, 100.14], cut: 0.0, fill: [None, None] });
        assert_eq!(lie(&|x, _| 100.0 - 0.6 * (x - 100.0).abs(), at, side, 3.5).high, [100.0 - 0.12 * 3.5; 2], "an edge never hangs further below the middle");
        // One metre up for each two out, to the right: cut level on its uphill edge, and the fill under the lower edge meets the ground.
        let hill = |x: f64, _: f64| 100.0 + 0.5 * (x - 100.0);
        let over = lie(&hill, at, side, 3.5);
        assert_eq!(over.high, [101.75; 2]);
        assert_eq!(over.cut, 1.0);
        assert_eq!(over.fill[0], None, "the uphill edge");
        let Some([out, high]) = over.fill[1] else { panic!("no fill under the lower edge") };
        assert!((out - 10.5).abs() < 0.02 && (high - 94.75).abs() < 0.02 && (high - hill(100.0 - out, 200.0)).abs() < 0.03, "{out} {high}");
        // Each way is cut at its points, every CUT metres or less between them, and wherever else it is asked.
        let all = cuts(&[[0.0, 0.0], [0.0, 45.0], [30.0, 45.0]], &[40.0]);
        assert_eq!(all.at, [0, 5, 8]);
        let all = &all.places;
        assert_eq!(all.iter().map(|c| c.along).collect::<Vec<_>>(), [0.0, 11.25, 22.5, 33.75, 40.0, 45.0, 55.0, 65.0, 75.0]);
        assert_eq!(all[6].side, [0.0, -1.0], "the way to the right-hand edge, going east");
        assert_eq!(all[5].side, [1.0, -1.0], "the corner, wide enough that the edges stay parallel");
        assert_eq!(cuts(&[[0.0, 0.0], [0.0, 20.0]], &[]).places.iter().map(|c| c.side).collect::<Vec<_>>(), [[1.0, 0.0]; 3]);
    }

    #[test]
    fn refuses_what_it_cannot_read() {
        assert_eq!(Roads::read(b"nonsense").err(), Some(PackError::Foreign));
        assert_eq!(Roads::read(&[b"GOROADS1".as_slice(), &1u32.to_le_bytes(), &[9; 20], &[7; 9]].concat()).err(), Some(PackError::Damaged));
    }

    #[test]
    fn divided_highway_joins_and_recovery_use_the_travel_lane() {
        let r = &*ROADS;
        let spot = r.nearest_drivable([-36842.,-24972.], 165_f64.to_radians(), 30.).unwrap();
        let w = &r.ways[spot.way];
        assert!(w.one_way && w.lanes == 2);
        let (s,c) = math::sin_cos(spot.heading);
        let offset = (spot.at[0] - spot.centre[0])*c - (spot.at[1] - spot.centre[1])*s;
        assert!((offset - 1.825).abs() < 1e-6);
        let other = *r.at(w.from).iter().find(|&&i| i as usize != spot.way).unwrap() as usize;
        let a = r.way_cuts(other, &[]).places.pop().unwrap();
        let b = r.way_cuts(spot.way, &[]).places[0];
        assert_eq!(a.at, b.at);
        for i in 0..2 { assert!((a.side[i] - b.side[i]).abs() < 1e-10); }
    }

    /// Snapping to the nearest drivable road along the Seward Highway aligns to the right lane and respects travel direction.
    #[test]
    fn nearest_drivable_snaps_to_seward_highway() {
        let r = &*ROADS;
        // Just off the Seward Highway near Beluga Point (heading east-southeast along Turnagain Arm).
        let off = [-29_120.0, -33_815.0];
        let eastbound = r.nearest_drivable(off, 1.7, 500.0).expect("finds Beluga Point highway");
        let westbound = r.nearest_drivable(off, -1.4, 500.0).expect("finds westbound lane");
        assert_eq!(eastbound.way, westbound.way);
        assert!(eastbound.distance < 60.0 && eastbound.kind == Kind::Trunk);
        let diff = math::wrap_pi(eastbound.heading - westbound.heading).abs();
        assert!((diff - core::f64::consts::PI).abs() < 0.05, "two-way road snaps to opposite directions: {diff}");
        // Right-hand lane offsets sit on opposite sides of the centreline.
        let (es, ec) = math::sin_cos(eastbound.heading);
        let side = (eastbound.at[0] - eastbound.centre[0]) * ec - (eastbound.at[1] - eastbound.centre[1]) * es;
        assert!(side > 1.3 && side < 3.0, "right-hand lane offset {side}");
    }
}
