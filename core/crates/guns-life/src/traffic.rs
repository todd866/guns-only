//! Cars, lorries, tractors and buses on the roads, all by the timetable of the road they are on.

use crate::chance::{between, hash, pick, wander};
use crate::country::Country;
use crate::dust::{self, Plume};
use crate::fields::{self, Cell, Field};
use crate::picture::{Body, Moment, Picture, Shape};
use crate::route::{Manner, Route, Spot, Surface, evenly, length};
use guns_core::{Quat, V3};

#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub shape: Shape,
    pub tint: [f32; 3],
    /// Seconds ahead of the road's own clock.
    pub ahead: f64,
    pub seed: u32,
    pub tows: Option<Shape>,
}

pub struct Road {
    pub route: Route,
    pub vehicles: Vec<Vehicle>,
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
        _ => (2.5, 0.0),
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
            _ => one(&PAINTS),
        };
        Vehicle { shape, tint, ahead, seed, tows: (shape == Shape::Tractor && pick(seed, 0, 2) < 0.6).then_some(Shape::Trailer) }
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

/// Beyond this a plume is a smudge.
const DUST_SIGHT: f64 = 7_000.0;

impl Road {
    /// Put the vehicles in view into the picture and note whose dust is.
    pub fn show(&self, number: u32, now: &Moment<'_>, out: &mut Picture, trails: &mut Vec<Trail>) {
        let Moment { time, sight, land, lamps } = *now;
        if !sight.holds(self.route.centre, self.route.reach + 250.0) {
            return;
        }
        let dusty = dust::dusty(self.route.surface) > 0.0;
        for (k, v) in self.vehicles.iter().enumerate() {
            let here = self.route.at_time(time + v.ahead);
            let away = (here.at - sight.eye).length();
            if dusty && away < DUST_SIGHT && trails.len() < trails.capacity() {
                let tail = self.route.at_time(time + v.ahead - 25.0).at;
                if sight.holds((here.at + tail) * 0.5, 350.0) {
                    trails.push(Trail { road: number, vehicle: k as u32, away });
                }
            }
            if !sight.shows(here.at, 4.0) {
                continue;
            }
            let near = away < 700.0;
            let (base, _) = build(v.shape);
            let (at, turn, back) = on_wheels(&self.route, &here, base, near, land, v.seed);
            // Not everyone has put their lamps on yet.
            let lit = if pick(v.seed, 0, 3) as f32 <= lamps { 1.0 } else { 0.0 };
            out.add(Body { shape: v.shape, at, turn, scale: 1.0, tint: v.tint, pose: [0.0, 0.0, 0.0, lit], vel: here.vel });
            if let Some(shape) = v.tows {
                let front = self.route.at_distance(back.along - HITCH + build(shape).0);
                let (at, turn, _) = on_wheels(&self.route, &front, build(shape).0, near, land, v.seed ^ 9);
                out.add(Body { shape, at, turn, scale: 1.0, tint: Vehicle::new(shape, 0.0, v.seed).tint, pose: [0.0; 4], vel: here.vel });
            }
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
            strength: strength * dust::dusty(self.route.surface) * if v.tows.is_some() { 1.3 } else { 1.0 },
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
        out.push(Road { route, vehicles });
    }
}
