//! What there is under a wheel, and what stands in the way, out of everything on the map. The map is large and a car is
//! small, so what is near is found now and then and kept.

use crate::land::Land;
use guns_core::math::sq;
use guns_core::{V3, v3};
use guns_flight::car::Footing;
use guns_render::guns_life::Country;
use guns_render::guns_world::roads::{self, Kind, Roads, Surface};
use guns_render::land::{PARKED_CAR, has_cars, parked_cars};
use guns_render::guns_world::towns::{Build, Towns};
use guns_render::guns_world::{Paving, base, maps};
use std::sync::Arc;

/// What people have made of the land.
#[derive(Clone)]
pub struct Built {
    pub roads: Arc<Roads>,
    pub towns: Arc<Towns>,
}

/// How far round it looks, metres, and how far it goes before it looks again.
const ROUND: f64 = 90.0;
const AGAIN: f64 = 30.0;
/// The road is drawn so much over the ground.
const CROWN: f64 = 0.10;

struct Strip {
    way: usize,
    a: [f64; 2],
    b: [f64; 2],
    half: f64,
    surface: Surface,
    /// Heights of its two ends if it is on a bridge, and whether the bridge itself ends there.
    deck: Option<[f64; 2]>,
    ends: [bool; 2],
}

/// A box on the ground that is not driven through: its middle, the way its long side runs, and half its sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub at: [f64; 2],
    pub heading: f64,
    pub half: [f64; 2],
    /// Height above the sea of its top. A bridge goes over it.
    pub top: f64,
    /// Metres a second, for those that go somewhere.
    pub vel: V3,
    /// Its own number, when it matters whom it is.
    pub who: u32,
}

impl Solid {
    pub fn post(at: [f64; 2], round: f64) -> Solid {
        Solid { at, heading: 0.0, half: [round; 2], top: f64::MAX, vel: V3::ZERO, who: 0 }
    }

    /// How deep a place is inside, and the way out. Nothing if it is not.
    pub fn holds(&self, p: V3) -> Option<(f64, V3)> {
        let (s, c) = guns_core::math::sin_cos(self.heading);
        let (x, z) = (p.x - self.at[0], p.z - self.at[1]);
        // Along the long side, and to the right of it.
        let (along, right) = (x * s + z * c, x * c - z * s);
        let (a, r) = (self.half[1] - along.abs(), self.half[0] - right.abs());
        if a <= 0.0 || r <= 0.0 {
            return None;
        }
        Some(if a < r { (a, v3(s, 0.0, c) * along.signum()) } else { (r, v3(c, 0.0, -s) * right.signum()) })
    }
    /// Its four corners.
    pub fn corners(&self) -> [V3; 4] {
        let (s, c) = guns_core::math::sin_cos(self.heading);
        [[1.0, 1.0], [1.0, -1.0], [-1.0, -1.0], [-1.0, 1.0]].map(|[r, a]| {
            let (r, a) = (r * self.half[0], a * self.half[1]);
            v3(self.at[0] + s * a + c * r, 0.0, self.at[1] + c * a - s * r)
        })
    }
}

#[derive(Default)]
pub struct Near {
    from: Option<[f64; 2]>,
    strips: Vec<Strip>,
    lots: Vec<[[f64; 2]; 3]>,
    pub solids: Vec<Solid>,
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

impl Near {
    /// Look round, if it has gone far enough for that.
    pub fn look(&mut self, at: V3, land: &dyn Land) {
        let here = [at.x, at.z];
        if self.from.is_some_and(|f| apart(f, here) < AGAIN) {
            return;
        }
        self.from = Some(here);
        (self.strips, self.lots, self.solids) = (Vec::new(), Vec::new(), Vec::new());
        if *land.map() == maps::ALASKA && apart(here, base::MIDDLE) < base::REACH + 500.0 {
            self.solids.extend(base::MASTS.iter().filter(|m| apart(**m, here) < ROUND).map(|m| Solid::post(*m, 0.35)));
        }
        let Some(built) = land.built() else { return };
        let (net, towns) = (&built.roads, &built.towns);
        for way in net.near(here, ROUND) {
            let w = &net.ways[way];
            if w.tunnel || w.kind == Kind::Rail {
                continue;
            }
            let walked = net.walked(way);
            for (k, pair) in net.line(way).windows(2).enumerate() {
                let [a, b] = [pair[0], pair[1]].map(|p| p.map(f64::from));
                if roads::to_line(here, a, b) > ROUND {
                    continue;
                }
                let deck = w.bridge.then(|| land.ground()).flatten().map(|g| [k, k + 1].map(|i| net.deck(way, walked[i].into(), g)));
                self.strips.push(Strip { way, a, b, half: 0.5 * w.width, surface: w.surface, deck, ends: [k == 0, k + 2 == walked.len()] });
            }
        }
        for lot in &towns.lots {
            for t in lot.corners.as_chunks::<3>().0 {
                let near = [0, 1].iter().all(|i| t.iter().map(|p| p[*i]).fold(f64::MAX, f64::min) < here[*i] + ROUND && t.iter().map(|p| p[*i]).fold(f64::MIN, f64::max) > here[*i] - ROUND);
                if near {
                    self.lots.push(*t);
                    if has_cars(lot) {
                        parked_cars(t, net, |at| {
                            if apart(at, here) < ROUND {
                                self.solids.push(Solid { at, heading: PARKED_CAR[2], half: [0.5 * PARKED_CAR[0], 0.5 * PARKED_CAR[1]], top: land.height(at[0], at[1]) + 1.5, vel: V3::ZERO, who: 2 });
                            }
                        });
                    }
                }
            }
        }
        for b in towns.near(here, 260.0) {
            let at = b.at.map(f64::from);
            let half = [f64::from(b.width) * 0.5, f64::from(b.length) * 0.5];
            if apart(at, here) > ROUND + half[0].max(half[1]) {
                continue;
            }
            if b.build == Build::Fence {
                // In short lengths, because where a road goes through there is a gate, and it is open.
                let parts = (b.length / 4.0).ceil().max(1.0);
                let long = f64::from(b.length / parts);
                let (s, c) = guns_core::math::sin_cos(b.heading.into());
                for k in 0..parts as i32 {
                    let d = (f64::from(k) + 0.5) * long - half[1];
                    let at = [at[0] + s * d, at[1] + c * d];
                    if !self.strips.iter().any(|s| roads::to_line(at, s.a, s.b) < s.half + 0.5 * long + 0.5) {
                        self.solids.push(Solid { at, heading: b.heading.into(), half: [0.3, 0.5 * long], top: land.height(at[0], at[1]) + 2.5, vel: V3::ZERO, who: 0 });
                    }
                }
                continue;
            }
            // The body of an aircraft that is tied down. Its wings are over a car, or thin enough to stop short of.
            let half = match b.build {
                Build::Pier => continue,
                Build::LightPlane | Build::FloatPlane => [0.6, half[1]],
                Build::Airliner => [2.2, half[1]],
                Build::Freighter => [3.3, half[1]],
                _ => half,
            };
            let half = if b.build == Build::Mast || b.build == Build::Pylon { half.map(|h| h.max(0.3)) } else { half };
            self.solids.push(Solid { at, heading: b.heading.into(), half, top: land.height(at[0], at[1]) + f64::from(b.height), vel: V3::ZERO, who: 0 });
        }
    }

    /// What a wheel finds here. `high` is about where the wheel is, because a road may go over another.
    pub fn footing(&self, [x, z]: [f64; 2], high: f64, land: &dyn Land, country: Option<&dyn Country>) -> Footing {
        let ground = land.height(x, z);
        let normal = || {
            const STEP: f64 = 1.5;
            v3((land.height(x - STEP, z) - land.height(x + STEP, z)) / (2.0 * STEP), 1.0, (land.height(x, z - STEP) - land.height(x, z + STEP)) / (2.0 * STEP)).unit()
        };
        let mut best: Option<Footing> = None;
        for s in &self.strips {
            let (d, q) = ([s.b[0] - s.a[0], s.b[1] - s.a[1]], [x - s.a[0], z - s.a[1]]);
            let long = (sq(d[0]) + sq(d[1])).max(1e-6);
            let along = (q[0] * d[0] + q[1] * d[1]) / long;
            // A deck stops where the bridge does.
            let past = (along.max(1.0) - 1.0).max(-along) * long.sqrt();
            if s.deck.is_some() && past > 0.6 && s.ends[usize::from(along > 0.5)] {
                continue;
            }
            let t = along.clamp(0.0, 1.0);
            let off = (sq(q[0] - d[0] * t) + sq(q[1] - d[1] * t)).sqrt();
            // Its edge is a slope of half a metre and not a kerb.
            let edge = ((s.half + 0.5 - off) / 0.5).clamp(0.0, 1.0);
            if edge <= 0.0 {
                continue;
            }
            let (height, normal) = match s.deck {
                Some([a, b]) => {
                    let height = a + (b - a) * t;
                    if high < height - 1.5 {
                        continue;
                    }
                    let climb = (b - a) / long.sqrt();
                    (height + CROWN, v3(-climb * d[0] / long.sqrt(), 1.0, -climb * d[1] / long.sqrt()).unit())
                }
                None => (ground + CROWN * edge, normal()),
            };
            let (grip, soft, rough) = match s.surface {
                Surface::Asphalt | Surface::Concrete => (1.0, 0.012, 0.0015),
                Surface::Gravel => (0.68, 0.03, 0.010),
                _ => (0.60, 0.05, 0.018),
            };
            if best.is_none_or(|b| height > b.height) {
                best = Some(Footing { height, normal, grip, soft, rough });
            }
        }
        if let Some(best) = best {
            return best;
        }
        if self.is_laid([x, z], land) {
            return Footing { height: ground + 0.05, normal: normal(), grip: 1.0, soft: 0.012, rough: 0.001 };
        }
        let cover = country.map(|c| c.cover(x, z)).unwrap_or_default();
        let (grip, soft, rough) = if cover.water > 0.5 { (0.4, 0.55, 0.01) } else if cover.gravel > 0.5 { (0.62, 0.05, 0.02) } else if cover.forest > 0.5 { (0.55, 0.14, 0.045) } else { (0.60, 0.055, 0.022) };
        Footing { height: ground, normal: normal(), grip, soft, rough }
    }

    /// Runways and the great areas of concrete.
    fn is_laid(&self, p: [f64; 2], land: &dyn Land) -> bool {
        let turn = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let inside = |[a, b, c]: &[[f64; 2]; 3]| {
            let sides = [turn(*a, *b), turn(*b, *c), turn(*c, *a)];
            sides.iter().all(|s| *s <= 0.0) || sides.iter().all(|s| *s >= 0.0)
        };
        self.lots.iter().any(inside)
            || land.map().runways.iter().filter(|r| r.paving == Paving::Paved).any(|r| {
                let d = v3(p[0], 0.0, p[1]) - r.point(0.0, 0.0);
                let way = V3::from_heading(r.heading(), 0.0);
                let (along, right) = (d.dot(way), d.x * way.z - d.z * way.x);
                (-60.0..r.length + 60.0).contains(&along) && right.abs() < 0.5 * r.width + 3.0
            })
    }

    /// The road it is on, if it is on one: which, and how far from its middle.
    pub fn road(&self, p: [f64; 2]) -> Option<usize> {
        self.strips.iter().map(|s| (roads::to_line(p, s.a, s.b) - s.half, s.way)).filter(|(d, _)| *d < 0.5).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, w)| w)
    }
}
