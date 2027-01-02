//! Smoke from chimneys and bonfires, and what a low jet tears up behind it.

use crate::chance::{many, wander};
use crate::country::Country;
use crate::picture::{PUFFS, Puff, Sight};
use guns_core::math::{exp, smoothstep};
use guns_core::{V3, v3};

pub struct Smoke {
    pub at: V3,
    pub seed: u32,
    /// 1 is a chimney, 3 a bonfire.
    pub size: f64,
    pub color: [f32; 3],
}

const EVERY: f64 = 0.8;
const LASTS: f64 = 18.0;
/// The most puffs from one fire.
pub const COST: usize = (LASTS / EVERY) as usize + 2;

impl Smoke {
    pub fn chimney(at: V3, seed: u32) -> Smoke {
        Smoke { at, seed, size: 1.0, color: [0.58, 0.60, 0.63] }
    }
    pub fn flue(at: V3, seed: u32) -> Smoke {
        Smoke { at, seed, size: 0.42, color: [0.66, 0.68, 0.72] }
    }
    pub fn bonfire(at: V3, seed: u32) -> Smoke {
        Smoke { at, seed, size: 2.6, color: [0.46, 0.45, 0.44] }
    }

    /// Thin, slow woodsmoke curling from a house stove flue on cold days, using the existing puff pass.
    pub fn raise_flue(&self, time: f64, wind: V3, sight: &Sight, out: &mut Vec<Puff>) {
        const FLUE_EVERY: f64 = 1.35;
        const FLUE_LASTS: f64 = 13.5;
        let drift = if wind.flat().length_sq() < 0.25 { v3(0.55, 0.0, 0.25) } else { wind * 0.45 };
        let newest = (time / FLUE_EVERY).floor() as i64;
        let lies = drift.heading() as f32;
        for n in (0..(FLUE_LASTS / FLUE_EVERY) as i64).rev().map(|k| newest - k) {
            let age = time - n as f64 * FLUE_EVERY;
            let bits = many(n as u64 ^ (self.seed as u64) << 32);
            let pick = |what: u32| (bits >> (8 * what) & 0xff) as f64 * (1.0 / 255.0);
            let blown = age - 1.8 * (1.0 - exp(-age / 1.8));
            let rise = 3.2 * (1.0 - exp(-age / 4.5)) + 0.42 * age;
            let radius = self.size * (0.34 + 0.26 * age * (0.8 + 0.4 * pick(0)));
            let sway = wander(n as f64 * 0.19, self.seed) * 0.22 * blown;
            let at = self.at + drift * blown + v3(drift.z, 0.0, -drift.x) * sway + V3::UP * rise;
            let thick = 0.26 * smoothstep(age, 0.0, 0.6) * (1.0 - smoothstep(age, FLUE_LASTS * 0.4, FLUE_LASTS)) / (1.0 + age / 6.0);
            if thick < 0.01 || out.len() == PUFFS || !sight.holds(at, radius * 2.0) {
                continue;
            }
            out.push(Puff { at, radius: radius as f32, thick: thick as f32, color: self.color, above: (rise + 5.0) as f32, seed: pick(1) as f32, age: age as f32, lies });
        }
    }

    pub fn raise(&self, time: f64, wind: V3, sight: &Sight, out: &mut Vec<Puff>) {
        let newest = (time / EVERY).floor() as i64;
        let lies = wind.heading() as f32;
        // The oldest are the highest and the farthest downwind.
        for n in (0..(LASTS / EVERY) as i64).rev().map(|k| newest - k) {
            let age = time - n as f64 * EVERY;
            let bits = many(n as u64 ^ (self.seed as u64) << 32);
            let pick = |what: u32| (bits >> (8 * what) & 0xff) as f64 * (1.0 / 255.0);
            let blown = age - 1.6 * (1.0 - exp(-age / 1.6));
            let rise = (1.6 + 0.5 * self.size) * 5.0 * (1.0 - exp(-age / 5.0)) + 0.35 * age;
            let radius = self.size * (0.28 + 0.24 * age * (0.75 + 0.5 * pick(0)));
            let sway = wander(n as f64 * 0.23, self.seed) * 0.16 * blown;
            let at = self.at + wind * blown + v3(wind.z, 0.0, -wind.x) * sway + V3::UP * rise;
            let thick = 0.55 * smoothstep(age, 0.0, 0.5) * (1.0 - smoothstep(age, LASTS * 0.35, LASTS)) / (1.0 + age / 7.0);
            if thick < 0.01 || out.len() == PUFFS || !sight.holds(at, radius * 2.0) {
                continue;
            }
            out.push(Puff { at, radius: radius as f32, thick: thick as f32, color: self.color, above: (rise + 6.0) as f32, seed: pick(1) as f32, age: age as f32, lies });
        }
    }
}

/// The air behind a jet that has gone over very low and fast.
#[derive(Clone, Copy, Debug)]
pub struct Gust {
    pub time: f64,
    /// On the ground under it.
    pub at: V3,
    pub way: V3,
    /// 0..1.
    pub strength: f64,
    /// What it tears up.
    pub color: [f32; 3],
    pub wet: bool,
}

/// Above this a jet leaves the ground alone, metres.
pub const LOW: f64 = 38.0;
pub const GUST_LASTS: f64 = 5.0;

impl Gust {
    pub fn under(time: f64, jet: V3, vel: V3, land: &dyn Country) -> Option<Gust> {
        let ground = land.height(jet.x, jet.z);
        let strength = (1.0 - (jet.y - ground) / LOW).clamp(0.0, 1.0).sqrt() * smoothstep(vel.length(), 90.0, 230.0);
        if strength < 0.05 {
            return None;
        }
        let c = land.cover(jet.x, jet.z);
        let (wet, wooded) = (c.water > 0.5, c.forest > 0.4);
        let color = if wet {
            [0.86, 0.90, 0.93]
        } else if wooded {
            [0.40, 0.27, 0.10]
        } else {
            [0.56, 0.46, 0.31]
        };
        Some(Gust { time, at: v3(jet.x, ground, jet.z), way: vel.flat().unit_or(V3::FORWARD), strength: strength * if wooded { 0.55 } else { 1.0 }, color, wet })
    }

    /// Two curling walls, one to each side.
    pub fn raise(&self, time: f64, wind: V3, sight: &Sight, out: &mut Vec<Puff>) {
        let age = time - self.time - 0.12;
        let lasts = if self.wet { 3.2 } else { GUST_LASTS };
        if age <= 0.0 || age > lasts {
            return;
        }
        let right = v3(self.way.z, 0.0, -self.way.x);
        // Between this moment of the pass and the next.
        for (k, hand) in (0..6).map(|k| (k, if k % 2 == 0 { -1.0 } else { 1.0 })) {
            let bits = many((self.time * 1000.0) as u64 * 8 + k);
            let pick = |what: u32| (bits >> (8 * what) & 0xff) as f64 * (1.0 / 255.0);
            let out_by = 3.0 + 9.0 * (1.0 - exp(-age / 0.7)) * (0.6 + 0.8 * pick(0));
            // Spray falls back. Dust hangs.
            let up = if self.wet { (9.0 * age - 3.6 * age * age).max(0.0) * (0.5 + pick(1)) } else { 4.5 * (1.0 - exp(-age / 1.2)) * (0.4 + pick(1)) };
            let radius = (0.5 + 2.3 * (1.0 - exp(-age / 1.0)) + 0.45 * age) * (0.55 + 0.8 * pick(2));
            let at = self.at + right * (hand * out_by) + self.way * (13.0 * (pick(3) - 0.5) + 5.0 * (1.0 - exp(-age))) + wind * (age * 0.7) + V3::UP * (up + 0.4 * radius);
            let thick = 0.42 * self.strength * smoothstep(age, 0.0, 0.2) * (1.0 - smoothstep(age, lasts * 0.35, lasts));
            if thick > 0.01 && out.len() < PUFFS && sight.holds(at, radius * 2.0) {
                out.push(Puff { at, radius: radius as f32, thick: thick as f32, color: self.color, above: (up + 0.4 * radius) as f32, seed: pick(4) as f32, age: age as f32, lies: self.way.heading() as f32 });
            }
        }
    }
}
