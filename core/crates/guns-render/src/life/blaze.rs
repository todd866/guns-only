//! A fire and the water on it, as [`guns_life::fire`] has them. For now a stand-in made of puffs: flames are
//! bright ones, water is pale ones. Whoever draws it properly changes this file and nobody who calls it.
use super::Life;
use guns_core::V3;
use guns_life::Puff;
use guns_life::fire::{Fire, Spray, Stream};

/// Puffs of smoke, tongues of flame and parcels of water at most.
const SMOKE: usize = 160;
const FLAMES: usize = 120;
const WATER: usize = 260;

impl Life {
    /// Everything there is to see of one fire. `ground` is a height, `eye` whoever looks.
    pub fn show_fire(&mut self, fire: &Fire, spray: &Spray, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        let mut all = Vec::with_capacity(SMOKE + FLAMES * 3 + WATER);
        fire.puffs(SMOKE, ground, &mut all);
        let age = fire.age() as f32 / 120.0;
        for f in fire.flames(FLAMES) {
            for k in 0..3 {
                let up = (k as f32 * 0.33 + age * 1.3 + f.seed) % 1.0;
                let color = [2.6, 1.5 - 1.1 * up, 0.28 * (1.0 - up)];
                all.push(Puff {
                    at: f.at + f.up * (0.15 + 0.7 * up as f64), radius: f.wide * (0.75 - 0.5 * up), thick: 0.75 * f.strength.max(0.2),
                    color, above: 1.0, seed: (f.seed + k as f32 * 0.37) % 1.0, age, lies: 0.0,
                });
            }
        }
        for p in spray.parcels().iter().rev().take(WATER) {
            let wide = match p.stream {
                Stream::Hose => 0.10 + 0.25 * p.age as f32,
                Stream::Cannon => 0.16 + 0.35 * p.age as f32,
                Stream::Bag => 0.35 + 0.5 * p.age as f32,
                Stream::Bucket | Stream::Tank => 1.2 + 1.3 * p.age as f32,
            };
            all.push(Puff { at: p.at, radius: wide, thick: 0.45, color: [0.80, 0.87, 0.92], above: 1.0, seed: 0.5, age: p.age as f32, lies: 0.0 });
        }
        all.sort_by(|a, b| (b.at - eye).length_sq().total_cmp(&(a.at - eye).length_sq()));
        self.show_also([], all);
    }
}
