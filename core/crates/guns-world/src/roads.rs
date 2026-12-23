//! Roads and railways as a graph, for drawing and for driving along. The file is made from OpenStreetMap;
//! its layout and the rules for traffic are in assets/world/FORMAT.md.

use core::ops::Range;
use std::io::Read;

use guns_core::math;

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
            roads.ways.push(Way {
                from,
                to,
                kind: kind_of(kind[i])?,
                surface: surface_of(surface[i])?,
                width: width[i] as f64 * 0.25,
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
}

/// Metres from a place to a straight line between two others.
pub fn to_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
    let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
    distance(q, [d[0] * t, d[1] * t])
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
    fn refuses_what_it_cannot_read() {
        assert_eq!(Roads::read(b"nonsense").err(), Some(PackError::Foreign));
        assert_eq!(Roads::read(&[b"GOROADS1".as_slice(), &1u32.to_le_bytes(), &[9; 20], &[7; 9]].concat()).err(), Some(PackError::Damaged));
    }
}
