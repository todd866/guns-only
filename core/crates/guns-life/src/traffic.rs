//! Cars, lorries, tractors and buses on the roads, all by the timetable of the road they are on.

use crate::chance::{between, chance, hash, pick, wander};
use crate::country::Country;
use crate::dust::{self, Plume};
use crate::fields::{self, Cell, Field};
use crate::picture::{Body, Moment, Picture, Shape, TrafficMotion, Wake};
use crate::route::{Manner, Route, Spot, Surface, evenly, length};
use crate::trips::Train;
use guns_core::{Quat, V3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub shape: Shape,
    pub tint: [f32; 3],
    /// Seconds ahead of the road's own clock.
    pub ahead: f64,
    pub seed: u32,
    pub tows: Option<Shape>,
    /// How fast it goes against its timetable, because somebody is in the way, and for how long it has stood.
    pub pace: f64,
    pub stood: f64,
    /// The driver is slowing or holding the car behind an obstruction.
    pub braking: bool,
    /// Smoothed suspension nose-dip under braking, radians (`+` nose down).
    pub dip: f32,
    /// How far pulled over onto the right shoulder for an emergency siren (0..1).
    pub pulled_over: f64,
}

/// Somebody in the way of others: how long he has stood, and places along him from front to back.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub seed: u32,
    pub stood: f64,
    pub body: [V3; 4],
}

pub struct Road {
    pub route: Arc<Route>,
    pub vehicles: Vec<Vehicle>,
    pub train: Option<Train>,
}

/// Metres between the axles, and how much dust it raises.
fn build(shape: Shape) -> (f64, f64) {
    match shape {
        Shape::Car => (2.7, 0.85),
        Shape::Pickup => (3.6, 1.0),
        Shape::Lorry => (4.9, 1.35),
        Shape::Bus => (6.0, 1.3),
        Shape::Tractor => (2.5, 0.8),
        Shape::Trailer => (3.4, 0.9),
        Shape::Boat => (3.0, 0.0),
        Shape::FloatPlane => (1.5, 0.0),
        _ => (2.5, 0.0),
    }
}
/// How far the front bumper is ahead of the front axle, which is the place that a vehicle is said to be at, and its whole
/// length, metres.
pub fn size(shape: Shape) -> (f64, f64) {
    match shape {
        Shape::Pickup => (0.9, 5.7),
        Shape::Lorry | Shape::FuelTruck => (1.3, 8.0),
        Shape::Bus => (2.2, 10.8),
        Shape::Tractor => (0.6, 4.0),
        _ => (0.8, 4.4),
    }
}
/// From the back axle of a tractor to that of its trailer.
const HITCH: f64 = 4.6;

const PAINTS: [[f32; 3]; 9] = [
    [0.62, 0.62, 0.60],
    [0.72, 0.71, 0.68],
    [0.30, 0.31, 0.32],
    [0.035, 0.037, 0.042],
    [0.34, 0.025, 0.020],
    [0.035, 0.085, 0.21],
    [0.10, 0.17, 0.10],
    [0.30, 0.235, 0.15],
    [0.42, 0.43, 0.45],
];
const TRACTORS: [[f32; 3]; 3] = [[0.035, 0.19, 0.04], [0.42, 0.03, 0.02], [0.04, 0.12, 0.33]];

impl Vehicle {
    pub fn new(shape: Shape, ahead: f64, seed: u32) -> Vehicle {
        let one = |of: &[[f32; 3]]| of[(pick(seed, 0, 1) * of.len() as f64) as usize % of.len()];
        let tint = match shape {
            Shape::Bus => [0.68, 0.33, 0.012],
            Shape::Tractor => one(&TRACTORS),
            Shape::Trailer => [0.22, 0.075, 0.045],
            Shape::Boat => one(&[[0.68, 0.68, 0.66], [0.40, 0.42, 0.43], [0.05, 0.12, 0.20]]),
            Shape::FloatPlane => one(&[[0.70, 0.16, 0.02], [0.70, 0.69, 0.64], [0.55, 0.40, 0.03]]),
            _ => one(&PAINTS),
        };
        Vehicle { shape, tint, ahead, seed, pace: 1.0, stood: 0.0, braking: false, dip: 0.0, pulled_over: 0.0, tows: (shape == Shape::Tractor && pick(seed, 0, 2) < 0.6).then_some(Shape::Trailer) }
    }
}

/// Lay something on wheels along the way it goes, with its front axle here.
fn on_wheels(route: &Route, front: &Spot, base: f64, near: bool, land: &dyn Country, seed: u32) -> (V3, Quat, Spot) {
    if !near {
        let way = front.vel.unit_or(V3::FORWARD);
        return (front.at - way * base, Quat::look(way, V3::UP), *front);
    }
    let back = route.at_distance(front.along - base);
    let way = (front.at - back.at).unit_or(V3::FORWARD);
    let right = V3 { x: way.z, y: 0.0, z: -way.x };
    let lean = (land.height(back.at.x + right.x, back.at.z + right.z) - land.height(back.at.x - right.x, back.at.z - right.z)) * 0.5;
    // Rough ground shakes it.
    let rough = if route.surface == Surface::Paved { 0.0 } else { 0.02 * (front.vel.length() * 0.1).min(1.0) };
    let shake = |k: u32| wander(front.along / 1.9, seed ^ k) * rough;
    let up = (V3::UP - right * (lean + shake(1))).unit();
    (back.at + V3::UP * (shake(2) * 1.5), Quat::look((way + V3::UP * shake(3)).unit(), up), back)
}

/// A vehicle whose dust is in view.
#[derive(Clone, Copy, Debug)]
pub struct Trail {
    pub road: u32,
    pub vehicle: u32,
    pub away: f64,
}

/// Metres from the front of one railway wagon to the next.
const WAGON: f64 = 17.5;
const CAR_SIGHT: f64 = 4_500.0;
/// Beyond this a plume is a smudge.
const DUST_SIGHT: f64 = 7_000.0;

/// Seconds that somebody stands behind a car before he hoots, between one hoot and the next, and for how long.
const PATIENCE: f64 = 2.2;
const AGAIN: f64 = 5.0;
const HOOT: f64 = 0.45;

pub(crate) struct Approach {
    section: (usize,usize),
    distance: f64,
    passing: bool,
}

impl Road {
    pub(crate) fn approaches(&self, time: f64, out: &mut Vec<Approach>) {
        if self.route.narrow.is_empty() { return; }
        for v in &self.vehicles {
            let at = self.route.at_time(time+v.ahead).along;
            for p in &self.route.narrow {
                if at>p.start-75. && at<p.end+size(v.shape).1 {
                    out.push(Approach { section: p.section, distance: p.start-at, passing: p.passing });
                }
            }
        }
    }

    /// Whoever comes up behind somebody who drives about brakes, waits, and hoots. The one behind him waits too. Returns the
    /// nearest that is hooting now, metres. `held` are those who stand or go slowly already, on any road.
    pub fn give_way(&mut self, to: &[V3], held: &[Held], time: f64, dt: f64) -> Option<f64> {
        self.yield_to(to, &[], held, &[], time, dt)
    }

    /// Same as [`Road::give_way`], with emergency siren positions that pull traffic onto the shoulder from 180 m.
    pub fn give_way_siren(&mut self, to: &[V3], sirens: &[V3], held: &[Held], time: f64, dt: f64) -> Option<f64> {
        self.yield_to(to, sirens, held, &[], time, dt)
    }

    pub(crate) fn yield_to(&mut self, to: &[V3], sirens: &[V3], held: &[Held], traffic: &[Approach], time: f64, dt: f64) -> Option<f64> {
        const SEES: f64 = 90.0;
        const SIREN_SEES: f64 = 180.0;
        let mut loudest: Option<f64> = None;
        let any_pulled = self.vehicles.iter().any(|v| v.pulled_over > 0.0);
        if self.train.is_some()
            || self.route.narrow.is_empty()
                && to.iter().all(|to| (self.route.centre - *to).length() > self.route.reach + SEES)
                && sirens.iter().all(|s| (self.route.centre - *s).length() > self.route.reach + SIREN_SEES)
                && self.vehicles.iter().all(|v| v.pace == 1.0)
                && !any_pulled
        {
            return None;
        }
        let spots: Vec<Spot> = self.vehicles.iter().map(|v| self.route.at_time(time + v.ahead)).collect();
        for k in 0..self.vehicles.len() {
            let here = &spots[k];
            let speed = here.vel.length();
            let way = here.vel.unit_or(V3::FORWARD);
            // Metres of free road, from bumper to bumper.
            let mut free = f64::MAX;
            let front = size(self.vehicles[k].shape).0;
            // Once inside, finish passing. Before entry the nearer approach has priority.
            // At equal distances the driver already on the unobstructed side goes first.
            for p in &self.route.narrow {
                let d = p.start-here.along;
                if (0.0..75.).contains(&d) && traffic.iter().any(|other|
                    other.section==p.section && other.passing!=p.passing &&
                    (other.distance<d || other.distance==d && p.passing)) {
                    free = free.min(d-front);
                }
            }
            let mut near = f64::MAX;
            let mut yielding_siren = false;
            for s in sirens {
                let d = *s - here.at;
                let dist = d.flat().length();
                let aside = d.reject(way).flat().length();
                // Traffic pulls over and stops much further ahead (180 m) when a siren approaches on its road.
                if dist < SIREN_SEES && aside < 14.0 {
                    yielding_siren = true;
                    free = free.min(0.0);
                }
            }
            for to in to {
                let d = *to - here.at;
                let (ahead, aside) = (d.dot(way), d.reject(way).flat().length());
                near = near.min(d.length());
                // He may stand lengthwise, and so far is half of him.
                if ahead > 0.0 && aside < 2.3 {
                    free = free.min(ahead - front - 3.3);
                }
            }
            // Whoever has stood for longer goes first, or two would wait for each other for ever.
            for other in held.iter().filter(|h| h.seed != self.vehicles[k].seed && h.stood > self.vehicles[k].stood) {
                for p in other.body {
                    let d = p - here.at;
                    let (ahead, aside) = (d.dot(way), d.reject(way).flat().length());
                    if ahead > 0.0 && aside < 1.9 {
                        free = free.min(ahead - front - 0.6);
                    }
                }
            }
            let v = &mut self.vehicles[k];
            let now = speed * v.pace;
            // As fast as it could still stop from.
            let may = (2.0 * 3.5 * (free - 1.5).max(0.0)).sqrt();
            let want = if yielding_siren { 0.0 } else { (may / speed.max(0.5)).min(1.0) };
            let change = if want < v.pace { 7.0 } else { 1.8 } * dt / speed.max(2.0);
            let slowing = want < v.pace;
            v.braking = slowing || (want == 0.0 && speed > 1.0) || yielding_siren;
            let target_dip = if slowing && now > 0.4 { 0.032_f32 } else { 0.0_f32 };
            let alpha = (dt * 6.5).min(1.0) as f32;
            v.dip += (target_dip - v.dip) * alpha;
            v.pace = if slowing { (v.pace - change).max(want) } else { (v.pace + change).min(want) };
            let target_pull = if yielding_siren { 1.0 } else { 0.0 };
            let pull_rate = if yielding_siren { 0.75 } else { 0.45 } * dt;
            v.pulled_over = if target_pull > v.pulled_over {
                (v.pulled_over + pull_rate).min(target_pull)
            } else {
                (v.pulled_over - pull_rate).max(target_pull)
            };
            v.ahead -= (1.0 - v.pace) * dt;
            v.stood = if now < 0.5 && speed > 1.0 { v.stood + dt } else if v.pace > 0.5 { 0.0 } else { v.stood };
            let own = 1.5 * pick(v.seed, 0, 21);
            let waited = v.stood - PATIENCE - own;
            if !yielding_siren && waited > 0.0 && waited % AGAIN < HOOT && free < 12.0 {
                loudest = Some(loudest.map_or(near, |l: f64| l.min(near)));
            }
        }
        loudest
    }

    /// Those who stand or go slowly because of somebody.
    pub fn held(&self, time: f64) -> impl Iterator<Item = Held> + '_ {
        self.vehicles.iter().filter(|v| v.pace < 0.95).map(move |v| {
            let here = self.route.at_time(time + v.ahead);
            let way = here.vel.unit_or(V3::FORWARD);
            let (nose, long) = size(v.shape);
            Held { seed: v.seed, stood: v.stood, body: [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0].map(|t| here.at + way * (nose - long * t)) }
        })
    }

    /// Put the vehicles in view into the picture and note whose dust is.
    pub fn show(&self, number: u32, now: &Moment<'_>, out: &mut Picture, trails: &mut Vec<Trail>) {
        let Moment { time, sight, land, lamps } = *now;
        if !sight.holds(self.route.centre, self.route.reach + 250.0) {
            return;
        }
        if let Some(train) = &self.train {
            self.show_train(train, now, out);
            return;
        }
        let dusty = matches!(self.route.surface, Surface::Dirt | Surface::Gravel);
        // A car on tarmac is too small to see long before its dust would be.
        if !dusty && (self.route.centre - sight.eye).length() > self.route.reach + CAR_SIGHT {
            return;
        }
        for (k, v) in self.vehicles.iter().enumerate() {
            let here = self.route.at_time(time + v.ahead);
            let away = (here.at - sight.eye).length();
            if dusty && away < DUST_SIGHT && trails.len() < trails.capacity() {
                let since = if self.route.through { (time + v.ahead).rem_euclid(self.route.period()).min(25.0) } else { 25.0 };
                let tail = self.route.at_time(time + v.ahead - since).at;
                if sight.holds((here.at + tail) * 0.5, 350.0) {
                    trails.push(Trail { road: number, vehicle: k as u32, away });
                }
            }
            let visible = sight.shows(here.at, 4.0);
            // Allow for the gap from the chase camera to the driver and
            // the offset from the route point to the middle of the car.
            if !visible && (away > 46.0 || !matches!(v.shape, Shape::Car | Shape::Pickup)) {
                continue;
            }
            let near = away < 700.0;
            let scale = self.route.presence(here.along) as f32;
            let (base, _) = build(v.shape);
            let (mut at, turn, back) = on_wheels(&self.route, &here, base, near, land, v.seed);
            if v.pulled_over > 0.0 {
                at += turn.right() * (2.35 * v.pulled_over);
            }
            // Not everyone has put their lamps on yet.
            let lit = if v.shape.has_lamps() && pick(v.seed, 0, 3) as f32 <= lamps { 1.0 } else { 0.0 };
            let flies = v.shape == Shape::FloatPlane && here.at.y - land.height(here.at.x, here.at.z) > 0.6;
            let road_vehicle = matches!(v.shape, Shape::Car | Shape::Pickup | Shape::Lorry | Shape::Bus);
            let tyre_r = match v.shape {
                Shape::Car => 0.33,
                Shape::Pickup => 0.385,
                Shape::Lorry => 0.365,
                Shape::Bus => 0.50,
                _ => 0.33,
            };
            // Distance along the route keeps spokes in phase through speed
            // changes and when another camera starts watching the car.
            let roll = if road_vehicle { (here.along / tyre_r).rem_euclid(std::f64::consts::TAU) as f32 } else { 0.0 };
            let driver = f32::from(u8::from(road_vehicle));
            let stop = if flies { 1.0 } else if v.braking && road_vehicle { -1.0 } else { 0.0 };
            let body = Body { shape: v.shape, at, turn, scale, tint: v.tint, pose: [roll, driver, stop, lit], vel: here.vel * v.pace };
            if !visible {
                out.reflected.push(body);
                continue;
            }
            if road_vehicle && near {
                let wrap_pi = |mut a: f64| {
                    a %= core::f64::consts::TAU;
                    if a > core::f64::consts::PI { a -= core::f64::consts::TAU; }
                    if a < -core::f64::consts::PI { a += core::f64::consts::TAU; }
                    a
                };
                let h_now = here.vel.heading();
                let h_fwd = self.route.at_distance(here.along + 2.8).vel.heading();
                let h_back = self.route.at_distance(here.along - 2.8).vel.heading();
                let curv = wrap_pi(h_fwd - h_back) / 5.6;
                let steer = guns_core::math::atan2(base * curv, 1.0).clamp(-0.52, 0.52) as f32;
                let ahead_near = self.route.at_distance(here.along + 16.0);
                let ahead_far = self.route.at_distance(here.along + 38.0);
                let d_near = wrap_pi(ahead_near.vel.heading() - h_now);
                let d_far = wrap_pi(ahead_far.vel.heading() - h_now);
                let turn_ahead = if d_near.abs() > d_far.abs() { d_near } else { d_far };
                let indicator = if turn_ahead.abs() > 0.36 { turn_ahead.signum() as f32 } else { 0.0 };
                let speed_now = (here.vel * v.pace).length();
                let speed_ahead = self.route.at_distance(here.along + 6.5).vel.length();
                let corner_brake = speed_now > 3.5 && speed_ahead < speed_now - 1.4;
                let pitch_dip = v.dip.max(if corner_brake { 0.020 } else { 0.0 });
                let body_index = out.bodies.len();
                out.traffic_motion.push(TrafficMotion {
                    body_index,
                    seed: v.seed,
                    along: here.along,
                    steer,
                    pitch_dip,
                    indicator,
                    braking: v.braking || corner_brake,
                });
            }
            out.add(body);
            if self.route.surface == Surface::Water {
                let speed = here.vel.length();
                // A plane in the air leaves none.
                let afloat = v.shape == Shape::Boat || (here.at.y - land.height(here.at.x, here.at.z)).abs() < 0.6;
                if afloat && speed > 0.6 && out.wakes.len() < out.wakes.capacity() {
                    out.wakes.push(Wake { at: at + V3::UP * 0.05, heading: here.vel.heading() as f32, long: (14.0 + 6.0 * speed) as f32, strength: (speed / 7.0).min(1.0) as f32 });
                }
            }
            if let Some(shape) = v.tows {
                let front = self.route.at_distance(back.along - HITCH + build(shape).0);
                let (at, turn, _) = on_wheels(&self.route, &front, build(shape).0, near, land, v.seed ^ 9);
                out.add(Body { shape, at, turn, scale, tint: Vehicle::new(shape, 0.0, v.seed).tint, pose: [0.0; 4], vel: here.vel });
            }
        }
    }

    fn show_train(&self, train: &Train, now: &Moment<'_>, out: &mut Picture) {
        let head = self.route.at_time(now.time + train.ahead);
        for k in 0..train.wagons + 2 {
            let front = head.along - k as f64 * WAGON;
            if front < WAGON || front > self.route.round_trip() - 1.0 {
                continue;
            }
            let here = self.route.at_distance(front);
            if !now.sight.shows(here.at, WAGON) {
                continue;
            }
            let (at, turn, _) = on_wheels(&self.route, &here, WAGON - 4.0, true, now.land, 0);
            let own = |what: i32| pick(train.seed, k / 7, what);
            let (shape, tint) = if k < 2 {
                (Shape::Engine, [0.02, 0.055, 0.22])
            } else {
                // Wagons of a kind go together.
                match own(1) {
                    p if p < 0.45 => (Shape::Hopper, [0.20, 0.17, 0.14]),
                    p if p < 0.7 => (Shape::Tanker, [0.045, 0.045, 0.05]),
                    _ => (Shape::Boxcar, [[0.32, 0.055, 0.03], [0.03, 0.09, 0.24], [0.40, 0.36, 0.28]][(pick(train.seed, k, 2) * 3.0) as usize % 3]),
                }
            };
            out.add(Body { shape, at: at + V3::UP * 0.35, turn, scale: self.route.presence(front) as f32, tint, pose: [0.0, 0.0, 0.0, if k == 0 { 1.0 } else { 0.0 }], vel: here.vel.unit_or(V3::ZERO) * head.vel.length() });
        }
    }

    pub fn plume(&self, vehicle: u32, time: f64) -> Plume<'_> {
        let v = &self.vehicles[vehicle as usize];
        let (base, strength) = build(v.shape);
        Plume {
            route: &self.route,
            time: time + v.ahead,
            seed: v.seed,
            behind: base + if v.tows.is_some() { HITCH } else { 0.4 },
            strength: strength * if v.tows.is_some() { 1.3 } else { 1.0 },
            color: dust::color(self.route.surface),
        }
    }
}

/// The part of a line that can be driven: open, dry and not too steep.
fn drivable(line: &[[f64; 2]], land: &dyn Country) -> Vec<[f64; 2]> {
    let line = evenly(line, 20.0);
    let good = |p: &[f64; 2]| {
        let c = land.cover(p[0], p[1]);
        c.forest < 0.35 && c.water < 0.15 && land.steepness(p[0], p[1]) < 0.28
    };
    let longest = line.split(|p| !good(p)).max_by_key(|run| run.len()).unwrap_or(&[]);
    longest.to_vec()
}

/// The lanes that belong to one field, with whoever is out on them.
pub fn lanes_of(cell: Cell, seed: u32, land: &dyn Country, out: &mut Vec<Road>) {
    let field = Field::new(cell);
    for other in field.across[..field.sides].iter().filter(|o| cell < **o) {
        let own = hash(cell[0] * 3 + other[0], cell[1] * 3 + other[1], seed ^ 0x51);
        if pick(own, 0, 10) > 0.75 {
            continue;
        }
        let Some(line) = fields::lane(cell, *other) else { continue };
        let line = drivable(&line, land);
        let long = length(&line);
        if long < 380.0 {
            continue;
        }
        // Nobody gets past a tractor on a lane.
        let slow = pick(own, 0, 15) < 0.16;
        let route = Route::there_and_back(&line, &Manner { top: if slow { between(own, 0, 11, 7.0, 10.0) } else { between(own, 0, 11, 14.0, 22.0) }, ..Manner::road(Surface::Dirt, 18.0) }, land);
        let count = 1 + (long > 900.0 && pick(own, 0, 12) < 0.6) as i32 + (long > 1_600.0) as i32;
        let gap = route.period() / count as f64;
        let vehicles = (0..count)
            .map(|k| {
                let shape = match pick(own, k, 13) {
                    _ if slow => Shape::Tractor,
                    p if p < 0.50 => Shape::Pickup,
                    p if p < 0.72 => Shape::Car,
                    p if p < 0.94 => Shape::Lorry,
                    _ => Shape::Bus,
                };
                Vehicle::new(shape, gap * (k as f64 + 0.5 * pick(own, k, 14)), hash(k, own as i32, 77))
            })
            .collect();
        out.push(Road { route: Arc::new(route), vehicles, train: None });
    }
}

/// A tractor going up and down a field, as the furrows lie.
pub fn ploughing(cell: Cell, seed: u32, land: &dyn Country) -> Option<Road> {
    let field = Field::new(cell);
    let corners: Vec<[f64; 2]> = field.corners().iter().map(|q| fields::place(*q)).collect();
    let middle = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / corners.len() as f64);
    let good = |p: [f64; 2]| {
        let c = land.cover(p[0], p[1]);
        c.field > 0.7 && c.forest < 0.15 && c.water < 0.1 && land.steepness(p[0], p[1]) < 0.14
    };
    if !good(middle) {
        return None;
    }
    let across = guns_core::math::sin_cos(chance(fields::number(cell)) * core::f64::consts::PI);
    let (n, along) = ([across.1, across.0], [-across.0, across.1]);
    const ROWS: i32 = 14;
    const APART: f64 = 7.0;
    let row = |k: i32| {
        let off = (k - ROWS / 2) as f64 * APART;
        let start = [middle[0] + n[0] * off, middle[1] + n[1] * off];
        // How far the row runs each way before it comes to a border.
        let (mut back, mut on) = (-400.0f64, 400.0f64);
        for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            let edge = [b[1] - a[1], a[0] - b[0]];
            let long = (edge[0] * edge[0] + edge[1] * edge[1]).sqrt().max(1e-6);
            let out = ((start[0] - a[0]) * edge[0] + (start[1] - a[1]) * edge[1]) / long + 22.0;
            let rate = (along[0] * edge[0] + along[1] * edge[1]) / long;
            if rate > 1e-6 {
                on = on.min(-out / rate);
            } else if rate < -1e-6 {
                back = back.max(-out / rate);
            }
        }
        [back, on].map(|t| [start[0] + along[0] * t, start[1] + along[1] * t])
    };
    // Up every other row and home by those between.
    let order = (0..ROWS).step_by(2).chain((0..ROWS).rev().filter(|k| k % 2 == 1));
    let mut ring = Vec::new();
    for (i, k) in order.enumerate() {
        let [a, b] = row(k);
        if length(&[a, b]) < 90.0 || !good(a) || !good(b) {
            return None;
        }
        ring.extend(if i % 2 == 0 { [a, b] } else { [b, a] });
    }
    let route = Route::round(&ring, 5.0, &Manner { top: 3.4, ..Manner::road(Surface::Dirt, 3.4) }, land);
    let mut tractor = Vehicle::new(Shape::Tractor, pick(seed, 0, 1) * route.period(), seed);
    tractor.tows = Some(Shape::Trailer);
    Some(Road { route: Arc::new(route), vehicles: vec![tractor], train: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{country::Prairie, picture::Sight};

    #[test]
    fn a_car_behind_the_eye_can_reflect_without_a_visible_slot() {
        let route = Route::there_and_back(&[[0.,0.],[0.,900.]], &Manner::road(Surface::Paved,16.), &Prairie);
        let road = Road { route:Arc::new(route), vehicles:vec![Vehicle::new(Shape::Car,0.,17)], train:None };
        let time = 15.;
        let at = road.route.at_time(time).at;
        for (distance, expected) in [(15.,1),(65.,0)] {
            let mut out = Picture::default();
            let sight = Sight::new(at+V3::FORWARD*distance,Quat::IDENTITY,1.,1.78);
            road.show(0,&Moment { time,sight:&sight,land:&Prairie,lamps:1. },&mut out,&mut Vec::new());
            assert!(out.bodies.is_empty());
            assert_eq!(out.reflected.len(),expected);
            if expected==1 { assert_eq!(out.reflected[0].pose[3],1.); }
        }
    }

    #[test]
    fn saloon_wheels_follow_distance_and_brake_lamps_release_with_the_queue() {
        let route=Route::there_and_back(&[[0.,0.],[0.,900.]], &Manner::road(Surface::Paved,16.), &Prairie);
        let mut road=Road { route:Arc::new(route), vehicles:vec![Vehicle::new(Shape::Car,0.,17)], train:None };
        let picture=|road:&Road,time:f64| {
            let mut out=Picture::roomy();
            let sight=Sight::all_round(road.route.at_time(time).at);
            road.show(0,&Moment { time,sight:&sight,land:&Prairie,lamps:0. },&mut out,&mut Vec::new());
            assert_eq!(out.bodies.len(),1);
            out.bodies[0]
        };
        let mut time=15.;
        let first=picture(&road,time);
        let second=picture(&road,time+0.01);
        let radians=f64::from(second.pose[0]-first.pose[0]).rem_euclid(std::f64::consts::TAU);
        assert!((radians*0.33-(second.at-first.at).length()).abs()<0.001);
        assert_eq!(&first.pose[1..],&[1.,0.,0.]);
        let obstacle=road.route.at_time(time+1.8).at;
        let dt=1./120.;
        for _ in 0..480 {
            road.give_way(&[obstacle],&[],time,dt);
            time+=dt;
        }
        let waiting=picture(&road,time);
        assert_eq!(waiting.pose[2],-1.);
        assert!(waiting.vel.length()<0.01);
        for _ in 0..30 {
            road.give_way(&[obstacle],&[],time,dt);
            time+=dt;
        }
        assert!((picture(&road,time).pose[0]-waiting.pose[0]).abs()<1e-4);
        road.give_way(&[],&[],time,dt);
        let moving=picture(&road,time+dt);
        assert_eq!(moving.pose[2],0.);
        assert!(moving.vel.length()>0.);
    }

    #[test]
    fn traffic_motion_steers_signals_turns_and_dips_under_braking() {
        // L-shaped route with a sharp 90-degree right turn at z = 250 m.
        let route = Route::there_and_back(&[[0.0, 0.0], [0.0, 250.0], [250.0, 250.0]], &Manner::road(Surface::Paved, 14.0), &Prairie);
        let mut road = Road { route: Arc::new(route), vehicles: vec![Vehicle::new(Shape::Pickup, 0.0, 42)], train: None };
        let capture = |road: &Road, time: f64| {
            let mut out = Picture::roomy();
            let at = road.route.at_time(time).at;
            let sight = Sight::all_round(at);
            road.show(0, &Moment { time, sight: &sight, land: &Prairie, lamps: 0.0 }, &mut out, &mut Vec::new());
            assert_eq!(out.traffic_motion.len(), 1);
            out.traffic_motion[0]
        };
        // Approaching the 90-degree right turn (~25 m before corner): right indicator lights up!
        let mut saw_indicator = false;
        let mut saw_steer = false;
        for step in 0..400 {
            let t = 12.0 + f64::from(step) * 0.1;
            let m = capture(&road, t);
            if m.indicator > 0.5 { saw_indicator = true; }
            if m.steer > 0.08 { saw_steer = true; }
        }
        assert!(saw_indicator, "expected right turn indicator before 90-deg corner");
        assert!(saw_steer, "expected front wheel steering through 90-deg corner");

        // Braking behind an obstacle produces positive nose dip and braking flag.
        let mut time = 5.0;
        let obstacle = road.route.at_time(time + 1.8).at;
        let dt = 1.0 / 120.0;
        let mut max_dip = 0.0_f32;
        for _ in 0..240 {
            road.give_way(&[obstacle], &[], time, dt);
            time += dt;
            let m = capture(&road, time);
            if m.braking { max_dip = max_dip.max(m.pitch_dip); }
        }
        assert!(max_dip > 0.015, "expected braking nose dip > 0.015 rad, got {max_dip}");
    }
}
