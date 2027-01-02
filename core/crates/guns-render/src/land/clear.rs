//! Where nothing may grow on a map with roads: on them, under buildings, on car parks and airfields.

use std::collections::HashMap;
use std::sync::Arc;

use guns_world::roads::{Kind, Roads};
use guns_world::towns::{Build, Towns};
use guns_core::V3;
use guns_world::Ground;

use super::bake::{chance, hash};
use super::plants::SQUARE;

/// Cells to a side of one planting square, 5 m each.
const CELLS: usize = 48;
const CELL: f64 = SQUARE / CELLS as f64;

/// One planting square, a bit to a cell.
pub struct Clear {
    corner: [f64; 2],
    rows: [u64; CELLS],
}

/// What stands and lies on the map.
pub struct Built {
    pub roads: Arc<Roads>,
    pub towns: Arc<Towns>,
    /// Triangles of paving by the planting squares they reach into: which lot, and which of its triangles.
    paving: HashMap<(i32, i32), Vec<(u32, u32)>>,
}

impl Built {
    pub fn new(roads: Roads, towns: Towns) -> Built {
        let mut paving: HashMap<(i32, i32), Vec<(u32, u32)>> = HashMap::new();
        for (l, lot) in towns.lots.iter().enumerate() {
            for (k, t) in lot.corners.as_chunks::<3>().0.iter().enumerate() {
                let span = |a: usize| {
                    let n = |v: f64| (v / SQUARE).floor() as i32;
                    let (low, high) = t.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[a]), h.max(p[a])));
                    n(low - 3.0)..=n(high + 3.0)
                };
                for j in span(1) {
                    span(0).for_each(|i| paving.entry((i, j)).or_default().push((l as u32, k as u32)));
                }
            }
        }
        Built { roads: roads.into(), towns: towns.into(), paving }
    }

    /// The triangles of paving within `reach` metres of a place, east or west and north or south.
    pub fn paved(&self, at: [f64; 2], reach: f64) -> impl Iterator<Item = &[[f64; 2]; 3]> {
        let span = |k: usize| ((at[k] - reach) / SQUARE).floor() as i32..=((at[k] + reach) / SQUARE).floor() as i32;
        let mut all: Vec<(u32, u32)> = span(1).flat_map(|j| span(0).filter_map(move |i| self.paving.get(&(i, j)))).flatten().copied().collect();
        all.sort_unstable();
        all.dedup();
        all.into_iter().map(|(lot, k)| &self.towns.lots[lot as usize].corners.as_chunks::<3>().0[k as usize])
    }
}

/// Some of the houses, for people to live in. Every house of a city would be more than anyone could look at, so in a
/// crowded place only a few are taken.
pub fn homes(towns: &Towns, ground: &Ground) -> Vec<guns_life::Home> {
    // To a square kilometre, near enough.
    const MOST: usize = 12;
    let mut taken: HashMap<(i32, i32), usize> = HashMap::new();
    let houses = towns.buildings.iter().enumerate().filter(|(i, b)| b.build == Build::House && chance(hash(*i as i32, 0, 720)) < 0.25);
    houses
        .filter(|(_, b)| {
            let count = taken.entry((b.at[0] as i32 / 1000, b.at[1] as i32 / 1000)).or_default();
            *count += 1;
            *count <= MOST
        })
        .map(|(_, b)| {
            let [east, north] = b.at.map(f64::from);
            guns_life::Home { at: V3 { x: east, y: ground.height(east, north), z: north }, heading: f64::from(b.heading), tall: f64::from(b.height) }
        })
        .collect()
}

impl Clear {
    /// Nothing kept clear at all.
    pub fn open(corner: [f64; 2]) -> Clear {
        Clear { corner, rows: [0; CELLS] }
    }

    pub fn new(corner: [f64; 2], built: &Built, ground: &Ground) -> Clear {
        let map=ground.map();
        let mut c = Clear::open(corner);
        let middle = corner.map(|v| v + SQUARE * 0.5);
        for w in built.roads.near(middle, SQUARE * 0.75 + 30.0) {
            let way = &built.roads.ways[w];
            if way.tunnel {
                continue;
            }
            // A big road has a mown verge; branches meet over a track.
            let verge = match way.kind {
                Kind::Motorway | Kind::Trunk | Kind::Rail => 11.0,
                Kind::Primary | Kind::Secondary => 5.0,
                Kind::Taxiway => 35.0,
                Kind::Track | Kind::Service => 1.5,
                Kind::Street => 1.8,
                _ => 2.5,
            };
            // Down the coast the woods stand close to the road: the big trunks rise beside the car.
            let verge = if *map == guns_world::maps::PACIFIC { 5.0 } else { verge };
            for p in built.roads.line(w).windows(2) {
                c.strip(p[0].map(|v| v as f64), p[1].map(|v| v as f64), way.width * 0.5 + verge);
            }
        }
        for b in built.towns.near(middle, SQUARE * 0.5 + 130.0) {
            // 34 m walk plus the offset of the steps and the planting margin.
            if *map==guns_world::maps::ALASKA
                && (0..2).all(|k|(f64::from(b.at[k])-middle[k]).abs() <= SQUARE*0.5+60.)
                && let Some([a,z])=super::neighbourhood::planting_path(b,ground,built)
            {
                // Cover every cell touching the path, even at its far corner.
                c.strip(a,z,2.3+CELL*std::f64::consts::FRAC_1_SQRT_2);
            }
            let pad = if b.build == Build::House { 2.0 } else { 3.0 };
            c.mark(b.at.map(|v| v as f64), (b.length + b.width) as f64 * 0.5 + pad, |p| b.covers(p, pad));
        }
        for s in &built.towns.strips {
            c.strip(s.from, s.to, s.width * 0.5 + 12.0);
        }
        for r in map.runways {
            let [a, b] = [r.point(-300.0, 0.0), r.point(r.length + 300.0, 0.0)].map(|p| [p.x, p.z]);
            // Wide enough to run off the side of, where there is room for large aircraft.
            c.strip(a, b, r.width * 0.5 + if r.lit { 150.0 } else { 40.0 });
        }
        for b in guns_world::bars::BARS.iter().filter(|_| *map == guns_world::maps::ALASKA) {
            c.strip(b.point(-100.0, 0.0), b.point(b.length + 100.0, 0.0), 30.0);
        }
        if *map == guns_world::maps::ALASKA {
            let derby_center = guns_world::derby::SITE.world([4.0, 60.0]);
            if (derby_center[0] - middle[0]).abs() < SQUARE * 0.5 + 170.0
                && (derby_center[1] - middle[1]).abs() < SQUARE * 0.5 + 170.0
            {
                let (samples, _, _) = guns_world::derby::loop_samples(guns_world::derby::SITE);
                let m = samples.len();
                for i in 0..m {
                    c.strip(samples[i].at, samples[(i + 1) % m].at, samples[i].half_width + 0.6);
                }
                let (df, dt, dh) = guns_world::derby::driveway(guns_world::derby::SITE);
                c.strip(df, dt, dh + 0.6);
            }
        }
        for p in map.pads {
            c.mark([p.at.x, p.at.z], p.radius + 12.0, |q| (q[0] - p.at.x).hypot(q[1] - p.at.z) < p.radius + 12.0);
        }
        let square = corner.map(|v| (v / SQUARE).round() as i32);
        for (lot, k) in built.paving.get(&(square[0], square[1])).into_iter().flatten() {
            let t = &built.towns.lots[*lot as usize].corners.as_chunks::<3>().0[*k as usize];
            let (low, high) = ([0, 1].map(|a| t.iter().map(|p| p[a]).fold(f64::MAX, f64::min)), [0, 1].map(|a| t.iter().map(|p| p[a]).fold(f64::MIN, f64::max)));
            c.fill([0, 1].map(|a| (low[a] + high[a]) * 0.5), [0, 1].map(|a| (high[a] - low[a]) * 0.5 + 3.0), |p| inside(p, t, 2.5));
        }
        c
    }

    pub(super) fn strip(&mut self, a: [f64; 2], b: [f64; 2], half: f64) {
        let centre = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let along = [(a[0] - b[0]).abs() * 0.5 + half, (a[1] - b[1]).abs() * 0.5 + half];
        self.fill(centre, along, |p| guns_world::roads::to_line(p, a, b) < half);
    }

    fn mark(&mut self, centre: [f64; 2], reach: f64, covers: impl Fn([f64; 2]) -> bool) {
        self.fill(centre, [reach; 2], covers);
    }

    pub(super) fn fill(&mut self, centre: [f64; 2], reach: [f64; 2], covers: impl Fn([f64; 2]) -> bool) {
        let span = |k: usize| {
            let n = |v: f64| ((v - self.corner[k]) / CELL).clamp(0.0, CELLS as f64) as usize;
            n(centre[k] - reach[k])..n(centre[k] + reach[k] + CELL)
        };
        let columns = span(0);
        for j in span(1) {
            for i in columns.clone() {
                if covers([self.corner[0] + (i as f64 + 0.5) * CELL, self.corner[1] + (j as f64 + 0.5) * CELL]) {
                    self.rows[j] |= 1 << i;
                }
            }
        }
    }

    pub fn is(&self, p: [f64; 2]) -> bool {
        let n = |k: usize| ((p[k] - self.corner[k]) / CELL).clamp(0.0, CELLS as f64 - 1.0) as usize;
        self.rows[n(1)] >> n(0) & 1 == 0
    }
}

/// Whether a place is in a triangle, or within about `margin` metres of it.
fn inside(p: [f64; 2], t: &[[f64; 2]; 3], margin: f64) -> bool {
    let turn = |a: [f64; 2], b: [f64; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
    let sides = [turn(t[0], t[1]), turn(t[1], t[2]), turn(t[2], t[0])];
    sides.iter().all(|s| *s < margin) || sides.iter().all(|s| *s > -margin)
}
