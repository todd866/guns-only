//! Animals on the ground. They graze and drift about until the sound of a jet reaches them. Then their
//! heads come up, they bolt together, and some minutes later they have wandered back. None is ever hurt.

use crate::chance::{between, hash, pick, wander};
use crate::country::Country;
use crate::ears::{Ears, Startle};
use crate::picture::{Body, Moment, Picture, Shape};
use guns_core::math::{TAU, exp, smoothstep};
use guns_core::{Quat, V3, v3};

pub struct Herd {
    pub shape: Shape,
    pub count: i32,
    pub at: V3,
    /// Metres across, more or less.
    pub spread: f64,
    pub seed: u32,
    pub ears: Ears,
    /// Which way they ran last.
    runs: V3,
}

struct Nature {
    /// How near a fast pass has to be, metres.
    minds: f64,
    /// How far it runs, and seconds to get into its stride.
    flees: f64,
    quick: f64,
    /// Metres to a stride.
    stride: f64,
    coats: [[f32; 3]; 3],
    /// How far the head goes down to graze, radians.
    grazes: f64,
}

fn nature(shape: Shape) -> Nature {
    let n = |minds, flees, quick, stride, grazes, coats| Nature { minds, flees, quick, stride, coats, grazes };
    match shape {
        Shape::Horse => n(520.0, 120.0, 3.4, 4.2, 1.15, [[0.10, 0.040, 0.018], [0.030, 0.020, 0.016], [0.33, 0.24, 0.15]]),
        Shape::Sheep => n(560.0, 62.0, 2.5, 1.5, 0.9, [[0.55, 0.51, 0.43], [0.60, 0.57, 0.50], [0.50, 0.46, 0.38]]),
        Shape::Moose => n(420.0, 80.0, 3.6, 3.4, 0.9, [[0.040, 0.026, 0.018], [0.055, 0.034, 0.022], [0.032, 0.022, 0.017]]),
        Shape::Bear => n(380.0, 60.0, 2.8, 2.2, 0.55, [[0.085, 0.045, 0.022], [0.12, 0.070, 0.034], [0.055, 0.032, 0.018]]),
        _ => n(450.0, 48.0, 2.7, 2.6, 1.0, [[0.020, 0.018, 0.017], [0.16, 0.060, 0.028], [0.60, 0.57, 0.52]]),
    }
}

/// When they begin to wander back, and how long that takes, seconds.
const RESTS: f64 = 40.0;
const RETURNS: f64 = 130.0;

impl Herd {
    pub fn new(shape: Shape, count: i32, at: [f64; 2], spread: f64, seed: u32, land: &dyn Country) -> Herd {
        let own = nature(shape);
        Herd { shape, count, at: v3(at[0], land.height(at[0], at[1]), at[1]), spread, seed, ears: Ears::new(own.minds, 25.0), runs: V3::ZERO }
    }

    /// The sound has come: which way is out?
    pub fn bolt(&mut self, s: &Startle, land: &dyn Country) {
        let line = s.vel.flat().unit_or(V3::FORWARD);
        let off = (self.at - s.from).flat();
        let away = (off.reject(line).unit_or(v3(line.z, 0.0, -line.x)) + off.unit_or(line) * 0.6).unit();
        let far = nature(self.shape).flees;
        let open = |way: V3| {
            let p = self.at + way * far;
            let c = land.cover(p.x, p.z);
            c.forest * 1.5 + c.water * 4.0 + (land.steepness(p.x, p.z) - 0.4).max(0.0) * 3.0 - way.dot(away) * 0.8
        };
        let turned = |angle: f64| V3::from_heading(away.heading() + angle, 0.0);
        self.runs = [0.0, 0.7, -0.7, 1.5, -1.5].map(turned).into_iter().min_by(|a, b| open(*a).total_cmp(&open(*b))).unwrap_or(away);
    }

    pub fn show(&self, now: &Moment<'_>, out: &mut Picture) {
        let Moment { time, sight, land, .. } = *now;
        let own = nature(self.shape);
        if (self.at - sight.eye).length_sq() > 2_400.0 * 2_400.0 || !sight.holds(self.at, self.spread + own.flees + 10.0) {
            return;
        }
        let fright = self.ears.since(time);
        for k in 0..self.count {
            let me = |what: i32| pick(self.seed, k, what);
            let (r, turn) = (self.spread * 0.5 * me(1).sqrt(), me(2) * TAU);
            let home = V3::from_heading(turn, 0.0) * r;
            let drift = v3(wander(time / 37.0 + me(3) * 90.0, self.seed ^ k as u32), 0.0, wander(time / 41.0 + me(4) * 90.0, self.seed ^ k as u32 ^ 77)) * (2.0 + self.spread * 0.06);
            let mut at = self.at + home + drift;
            let facing = me(5) * TAU + 0.8 * wander(time / 23.0 + me(6) * 50.0, self.seed ^ k as u32 ^ 5);
            let mut way = V3::from_heading(facing, 0.0);
            let mut vel = V3::ZERO;
            // Heads go down to feed and come up to look round.
            let mut down = own.grazes * smoothstep(wander(time / 9.0 + me(7) * 70.0, self.seed ^ k as u32 ^ 9), -0.5, -0.2);
            let (mut stride, mut wide) = (time * 0.5 + me(8) * TAU, 0.05);
            if let Some((since, s)) = &fright {
                let t = since - 0.15 - 0.55 * me(9);
                let bold = (s.loud / self.ears.bears).min(6.0).sqrt() / 6.0f64.sqrt();
                let far = own.flees * (0.55 + 0.6 * bold) * (0.8 + 0.4 * me(10));
                let way_out = (self.runs + V3::from_heading(me(11) * TAU, 0.0) * 0.28).unit();
                down *= (smoothstep(*since, RESTS * 0.6, RESTS) + 1.0 - smoothstep(*since, 0.0, 0.35)).min(1.0);
                if t > 0.0 {
                    let quick = own.quick * 0.5;
                    let left = exp(-t / quick) * (1.0 + t / quick);
                    let back = smoothstep(t, RESTS + 20.0 * me(12), RESTS + RETURNS);
                    let gone = far * (1.0 - left);
                    let speed = far * exp(-t / quick) * t / (quick * quick);
                    at += way_out * (gone * (1.0 - back));
                    vel = way_out * speed;
                    let running = smoothstep(speed, 0.4, 2.5);
                    let homeward = if back > 0.0 && back < 1.0 { smoothstep(back, 0.0, 0.04) * (1.0 - smoothstep(back, 0.96, 1.0)) } else { 0.0 };
                    let held = smoothstep(t, 0.0, 0.5) * (1.0 - smoothstep(t, RESTS * 0.5, RESTS));
                    way = (way * (1.0 - held.max(homeward)) + way_out * held - way_out * homeward).unit_or(way_out);
                    // The legs go as fast as the ground does.
                    stride += (gone + far * back) / own.stride * TAU;
                    wide = 0.05 + 0.62 * running + 0.25 * homeward;
                    down *= 1.0 - running;
                }
            }
            at.y = land.height(at.x, at.z);
            if !sight.shows(at, 1.4) {
                continue;
            }
            let bound = 0.10 * wide * ((stride * 2.0).rem_euclid(TAU) - core::f64::consts::PI).abs() / core::f64::consts::PI;
            let near = (at - sight.eye).length_sq() < 500.0 * 500.0;
            let climb = if near { (land.height(at.x + way.x, at.z + way.z) - land.height(at.x - way.x, at.z - way.z)) * 0.5 } else { 0.0 };
            let coat = own.coats[(me(13) * me(13) * 3.0) as usize % 3];
            let young = me(14) < 0.12 && self.count > 3;
            out.add(Body {
                shape: self.shape,
                at: at + V3::UP * bound,
                turn: Quat::look((way + V3::UP * climb).unit(), V3::UP),
                scale: (if young { 0.62 } else { 0.92 + 0.18 * me(15) }) as f32,
                tint: coat,
                pose: [stride.rem_euclid(TAU) as f32, wide as f32, down as f32, 0.0],
                vel,
            });
        }
    }
}

/// Animals that would be found at this spot, if any.
pub fn at_spot(p: [f64; 2], seed: u32, land: &dyn Country) -> Option<Herd> {
    let c = land.cover(p[0], p[1]);
    let steep = land.steepness(p[0], p[1]);
    if c.water > 0.2 {
        return None;
    }
    let (chance, kind) = (pick(seed, 0, 40), pick(seed, 0, 41));
    let some = |shape, low, high, spread| Some(Herd::new(shape, between(seed, 0, 42, low, high) as i32, p, spread, hash(seed as i32, 6, 1), land));
    let shore = || [(70.0, 0.0), (-70.0, 0.0), (0.0, 70.0), (0.0, -70.0)].iter().any(|(e, n)| land.cover(p[0] + e, p[1] + n).water > 0.5);
    // Turnagain Arm coastal corridor (south of Anchorage to Portage): Dall sheep on the sheer cliffs
    // above the Seward Highway, moose in Potter Marsh & river flats, bears along coastal creeks.
    let turnagain_arm = p[1] < -26_000.0 && p[1] > -60_000.0 && p[0] > -38_000.0 && p[0] < 18_000.0;
    if turnagain_arm {
        if steep > 0.28 && c.forest < 0.25 && chance < 0.48 {
            return some(Shape::Sheep, 5.0, 14.0, 30.0);
        }
        if c.forest < 0.50 && shore() && chance < 0.45 {
            return if kind < 0.55 { some(Shape::Moose, 1.0, 3.2, 20.0) } else { some(Shape::Bear, 1.0, 2.9, 16.0) };
        }
        if c.forest < 0.50 && steep < 0.18 && chance < 0.28 {
            return some(Shape::Moose, 1.0, 2.9, 24.0);
        }
    }
    if c.field > 0.6 && c.forest < 0.2 && steep < 0.2 {
        match kind {
            _ if chance > 0.42 => None,
            k if k < 0.62 => some(Shape::Cow, 9.0, 30.0, 75.0),
            k if k < 0.80 => some(Shape::Horse, 3.0, 9.0, 45.0),
            _ => some(Shape::Sheep, 22.0, 60.0, 48.0),
        }
    } else if steep > 0.35 && c.forest < 0.1 && chance < 0.22 {
        some(Shape::Sheep, 7.0, 20.0, 34.0)
    } else if c.forest < 0.45 && chance < 0.30 && shore() {
        if kind < 0.5 { some(Shape::Bear, 1.0, 3.9, 16.0) } else { some(Shape::Moose, 1.0, 2.9, 18.0) }
    } else if c.forest > 0.1 && c.forest < 0.45 && chance < 0.14 {
        some(Shape::Moose, 1.0, 2.9, 22.0)
    } else {
        None
    }
}
