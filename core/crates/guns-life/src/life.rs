//! Everything alive near the jet. The land is divided into squares; those near the eye are peopled, a
//! few at a time, always with the same people, and those left behind are forgotten.

use crate::birds::{self, Flock};
use crate::chance::{hash, pick};
use crate::country::Country;
use crate::dust::{self, Ageing};
use crate::ears::{EARSHOT, EVERY, Noise};
use crate::fields::{Cell, PARCEL, place};
use crate::picture::{Moment, PUFFS, Picture, Shape, Sight};
use crate::traffic::{Road, Trail, lanes_of};
use guns_core::{JetFrame, V3};
use std::sync::Arc;

/// Fields to a side of one square.
const BLOCK: i32 = 5;
const SQUARE: f64 = PARCEL * BLOCK as f64;
/// Squares nearer than this are peopled, and those farther than the second are forgotten, metres.
const NEAR: f64 = 7_000.0;
const FAR: f64 = 9_500.0;

/// Something that happened to somebody, for missions, sound and the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Happening {
    pub time: f64,
    pub what: What,
    pub at: V3,
    /// 1 is a fast pass at full dry power 100 metres away.
    pub loud: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// Birds broke up and scattered.
    BirdsScattered(Shape),
}

struct Square {
    cell: Cell,
    roads: Vec<Road>,
    flocks: Vec<Flock>,
}

pub struct Life {
    seed: u32,
    land: Arc<dyn Country>,
    /// Near the ground.
    pub wind: V3,
    /// Share of drivers with their lamps on, 0..1.
    pub lamps: f32,
    /// Places with no birds, and how far round: runways, and the ways in and out of them.
    clear: Vec<([f64; 2], f64)>,
    squares: Vec<Square>,
    /// Squares still to be peopled, the nearest last.
    wanted: Vec<Cell>,
    looked_from: Option<V3>,
    time: f64,
    listened: f64,
    happened: Vec<Happening>,
    trails: Vec<Trail>,
    ageing: Ageing,
    picture: Picture,
}

impl Life {
    pub fn new(seed: u64, land: Arc<dyn Country>, wind: V3) -> Life {
        Life {
            seed: hash(seed as i32, (seed >> 32) as i32, 1),
            land,
            wind: wind.flat(),
            lamps: 0.0,
            clear: Vec::new(),
            squares: Vec::new(),
            wanted: Vec::new(),
            looked_from: None,
            time: 0.0,
            listened: f64::MIN,
            happened: Vec::with_capacity(64),
            trails: Vec::with_capacity(96),
            ageing: Ageing::default(),
            picture: Picture::roomy(),
        }
    }

    /// Keep every bird this far from a line on the map, such as a runway with its approaches or the climb
    /// of a heavy aircraft. Call before the flight begins.
    pub fn keep_birds_from(&mut self, from: [f64; 2], to: [f64; 2], reach: f64) {
        let parts = (crate::route::length(&[from, to]) / reach).ceil().max(1.0) as i32;
        self.clear.extend((0..=parts).map(|k| {
            let t = k as f64 / parts as f64;
            ([from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t], reach * 1.12)
        }));
        // Whoever is here already may have to go.
        self.squares.clear();
        self.looked_from = None;
    }

    /// Begin another flight. Everybody has forgotten the last one.
    pub fn restart(&mut self) {
        self.squares.iter_mut().flat_map(|s| &mut s.flocks).for_each(|f| f.ears.forget());
        self.listened = f64::MIN;
        self.happened.clear();
    }

    /// Have everyone round here ready at once, behind a loading screen. In flight they come a few at a time.
    pub fn people_round(&mut self, at: V3) {
        self.squares.clear();
        self.look_round(at);
        while let Some(cell) = self.wanted.pop() {
            self.people(cell);
        }
    }

    /// Move on to `time`, seconds into the flight, with the jet where it is then. Once for each tick.
    pub fn step(&mut self, jet: &JetFrame, time: f64) {
        self.time = time;
        self.happened.clear();
        self.settle(jet.pos);
        let noise = (time - self.listened >= EVERY - 1e-6).then(|| Noise::of(jet, time));
        if noise.is_some() {
            self.listened = time;
        }
        for flock in self.squares.iter_mut().flat_map(|s| &mut s.flocks) {
            if let Some(noise) = &noise {
                let centre = flock.centre(time);
                if (centre - jet.pos).length_sq() < EARSHOT * EARSHOT {
                    flock.ears.listen(noise, centre);
                }
            }
            if let Some(s) = flock.ears.hear(time) {
                let at = flock.centre(time);
                self.happened.push(Happening { time, what: What::BirdsScattered(flock.shape), at, loud: s.loud });
            }
        }
    }

    /// What happened in the last step.
    pub fn happenings(&self) -> &[Happening] {
        &self.happened
    }

    /// People the squares round about, no more than one at a time and the nearest first.
    fn settle(&mut self, eye: V3) {
        match self.looked_from {
            None => self.people_round(eye),
            Some(p) if (p - eye).flat().length() > 250.0 => self.look_round(eye),
            Some(_) => {}
        }
        if let Some(cell) = self.wanted.pop() {
            self.people(cell);
        }
    }

    fn look_round(&mut self, eye: V3) {
        self.looked_from = Some(eye);
        self.squares.retain(|s| away(eye, s.cell) < FAR);
        self.wanted.clear();
        let reach = (NEAR / SQUARE).ceil() as i32 + 1;
        let here = [eye.x, eye.z].map(|v| (v / SQUARE).floor() as i32);
        for (i, j) in (-reach..=reach).flat_map(|j| (-reach..=reach).map(move |i| (i, j))) {
            let cell = [here[0] + i, here[1] + j];
            if away(eye, cell) < NEAR && !self.squares.iter().any(|s| s.cell == cell) {
                self.wanted.push(cell);
            }
        }
        self.wanted.sort_by(|a, b| away(eye, *b).total_cmp(&away(eye, *a)));
    }

    fn people(&mut self, cell: Cell) {
        let land = self.land.as_ref();
        let own = hash(cell[0], cell[1], self.seed);
        let mut square = Square { cell, roads: Vec::new(), flocks: Vec::new() };
        for (i, j) in (0..BLOCK * BLOCK).map(|k| (k % BLOCK, k / BLOCK)) {
            lanes_of([cell[0] * BLOCK + i, cell[1] * BLOCK + j], self.seed, land, &mut square.roads);
        }
        // Birds, each kind where it would be found.
        for k in 0..6 {
            let spot = place([0, 1].map(|a| (cell[a] as f64 + pick(own, k, 1 + a as i32)) * BLOCK as f64));
            let cover = land.cover(spot[0], spot[1]);
            let own = hash(k, 3, own);
            match pick(own, 0, 3) {
                p if k < 2 && p < 0.10 && cover.forest < 0.3 => square.flocks.push(birds::cranes(spot, own, land)),
                p if k < 2 && p < 0.55 && cover.forest < 0.3 => square.flocks.push(birds::geese(spot, own, land)),
                p if k >= 2 && p < 0.40 && cover.field > 0.6 => square.flocks.push(birds::crows(spot, own, land)),
                p if k == 5 && p > 0.6 => square.flocks.push(birds::eagle(spot, own, land)),
                _ => {}
            }
        }
        square.flocks.retain(|f| !self.clear.iter().any(|(at, reach)| f.visits(*at, *reach)));
        self.squares.push(square);
    }

    /// Everything in view at `time`, which may be up to a tick from the last step.
    pub fn picture(&mut self, sight: &Sight, time: f64) -> &Picture {
        let land = self.land.as_ref();
        self.picture.bodies.clear();
        self.picture.puffs.clear();
        self.trails.clear();
        let now = Moment { time, sight, land, lamps: self.lamps };
        let mut number = 0;
        for square in &self.squares {
            for road in &square.roads {
                road.show(number, &now, &mut self.picture, &mut self.trails);
                number += 1;
            }
            for flock in &square.flocks {
                flock.show(&now, &mut self.picture);
            }
        }
        // The nearest have first call on the room there is, and are drawn last.
        self.trails.sort_unstable_by(|a, b| a.away.total_cmp(&b.away));
        let mut room = PUFFS;
        let fit = self.trails.iter().take_while(|t| {
            let cost = dust::cost(t.away);
            let fits = cost <= room;
            room = room.saturating_sub(cost);
            fits
        });
        let fit = fit.count();
        for t in self.trails[..fit].iter().rev() {
            if let Some(road) = nth_road(&self.squares, t.road) {
                dust::raise(&road.plume(t.vehicle, time), sight, self.wind, land, &self.ageing, &mut self.picture.puffs);
            }
        }
        &self.picture
    }

    /// The latest one again.
    pub fn last_picture(&self) -> &Picture {
        &self.picture
    }

    /// Where the traffic is now, for whoever looks for a good place to stand.
    pub fn traffic(&self) -> impl Iterator<Item = (Shape, V3, V3)> {
        self.squares.iter().flat_map(|s| &s.roads).flat_map(|r| {
            r.vehicles.iter().map(|v| {
                let spot = r.route.at_time(self.time + v.ahead);
                (v.shape, spot.at, spot.vel)
            })
        })
    }

    /// And the flocks: the kind, how many, where and how they fly.
    pub fn flocks(&self) -> impl Iterator<Item = (Shape, i32, V3, V3)> {
        self.squares.iter().flat_map(|s| &s.flocks).map(|f| {
            let (at, vel) = f.circuit.at(self.time + f.ahead);
            (f.shape, f.count, at, vel)
        })
    }
}

fn nth_road(squares: &[Square], mut n: u32) -> Option<&Road> {
    for s in squares {
        if (n as usize) < s.roads.len() {
            return s.roads.get(n as usize);
        }
        n -= s.roads.len() as u32;
    }
    None
}

/// Metres to the nearest part of a square, on the level.
fn away(eye: V3, cell: Cell) -> f64 {
    let gap = |v: f64, n: i32| (n as f64 * SQUARE - v).max(v - (n + 1) as f64 * SQUARE).max(0.0);
    let (x, z) = (gap(eye.x, cell[0]), gap(eye.z, cell[1]));
    (x * x + z * z).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;
    use guns_core::{Quat, v3};

    fn jet(time: f64) -> JetFrame {
        let vel = v3(160.0, 0.0, 160.0);
        JetFrame { pos: v3(0.0, 60.0, 0.0) + vel * time, vel, tas: vel.length(), power: 1.0, ..Default::default() }
    }

    fn look(time: f64) -> Sight {
        Sight::new(jet(time).pos + v3(0.0, 5.0, 0.0), Quat::from_heading_pitch_bank(0.78, -0.1, 0.0), 1.05, 1.6)
    }

    /// Two flights along the same path find the same world, whatever pictures were taken on the way.
    #[test]
    fn the_same_flight_meets_the_same_life() {
        let fly = |pictures: bool| {
            let mut life = Life::new(7, Arc::new(Prairie), v3(3.0, 0.0, 1.0));
            let mut happened = Vec::new();
            for k in 0..120 * 30 {
                let time = k as f64 / 120.0;
                life.step(&jet(time), time);
                happened.extend_from_slice(life.happenings());
                if pictures && k % 2 == 0 {
                    life.picture(&look(time), time);
                }
            }
            let p = life.picture(&look(30.0), 30.0);
            (happened, p.bodies.iter().map(|b| b.at).collect::<Vec<_>>(), p.puffs.iter().map(|p| p.at).collect::<Vec<_>>())
        };
        let (a, b) = (fly(true), fly(false));
        assert!(!a.0.is_empty() && a.1.len() > 10 && a.2.len() > 100, "{} {} {}", a.0.len(), a.1.len(), a.2.len());
        assert!(a == b);
    }

    #[test]
    fn no_bird_goes_near_the_runway() {
        let mut life = Life::new(5, Arc::new(Prairie), V3::ZERO);
        life.step(&jet(0.0), 0.0);
        assert!(life.flocks().any(|f| f.2.flat().length() < 3_500.0));
        life.keep_birds_from([-4_000.0, 0.0], [4_000.0, 0.0], 2_000.0);
        for k in 0..60 {
            life.step(&jet(0.0), k as f64 * 9.0);
            for (_, _, at, _) in life.flocks() {
                let to_line = v3((at.x.abs() - 4_000.0).max(0.0), 0.0, at.z).length();
                assert!(to_line > 2_000.0, "{at:?}");
            }
        }
        assert!(life.flocks().count() > 3);
    }

    #[test]
    fn a_picture_needs_no_more_memory() {
        let mut life = Life::new(3, Arc::new(Prairie), v3(3.0, 0.0, 1.0));
        life.step(&jet(0.0), 0.0);
        let room = |l: &Life| (l.picture.bodies.capacity(), l.picture.puffs.capacity(), l.trails.capacity());
        let before = room(&life);
        for k in 0..200 {
            life.picture(&look(k as f64 * 0.1), k as f64 * 0.1);
        }
        assert_eq!(before, room(&life));
    }
}
