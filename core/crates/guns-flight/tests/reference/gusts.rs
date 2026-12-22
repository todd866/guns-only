//! The browser game's turbulence, needed only to fly one of its recordings again: eight layers of
//! smooth noise, each half the size of the last, whose strength itself varies from place to place.

use guns_core::math::{exp, lerp, pow};
use guns_core::{V3, v3};

const LAYERS: u64 = 8;
const LARGEST: f64 = 130.0;
const SPREAD: f64 = 0.5;
const RMS: f64 = 1.2;
const SEED: u64 = 0xB0A7;
const GOLD: u64 = 0x9e37_79b9_7f4a_7c15;

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
/// 0 up to 1 from the top 53 bits.
fn unit(z: u64) -> f64 {
    (z >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}
fn salt(tag: u64) -> u64 {
    mix(SEED ^ tag.wrapping_mul(GOLD))
}

fn noise(p: V3, salt: u64) -> f64 {
    let cell = [p.x, p.y, p.z].map(f64::floor);
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v, w) = (fade(p.x - cell[0]), fade(p.y - cell[1]), fade(p.z - cell[2]));
    let corner = |i: i64, j: i64, k: i64| {
        let at = [cell[0] as i64 + i, cell[1] as i64 + j, cell[2] as i64 + k];
        unit(at.iter().fold(mix(salt.wrapping_add(GOLD)), |h, i| mix(h.wrapping_add(GOLD.wrapping_mul(*i as u64))))) * 2.0 - 1.0
    };
    let across = |j, k| lerp(corner(0, j, k), corner(1, j, k), u);
    lerp(lerp(across(0, 0), across(1, 0), v), lerp(across(0, 1), across(1, 1), v), w)
}

pub struct Turbulence {
    scale: f64,
}

impl Turbulence {
    /// Measures itself on a cloud of points, then sets its strength.
    pub fn new() -> Turbulence {
        let mut state = salt(0xCA1B);
        let mut next = || {
            state = state.wrapping_add(GOLD);
            unit(mix(state)) * 40.0 * LARGEST
        };
        let sum: f64 = (0..8192).map(|_| raw(v3(next(), next(), next())).length_sq()).sum();
        Turbulence { scale: RMS / (sum / (3.0 * 8192.0)).sqrt() }
    }

    pub fn sample(&self, at: V3) -> V3 {
        raw(at) * self.scale
    }
}

fn raw(at: V3) -> V3 {
    let (mut sum, mut strength, mut p) = (V3::ZERO, 0.0, at * (1.0 / LARGEST));
    for layer in 0..LAYERS {
        let of = |tag: u64| noise(p, salt(tag).wrapping_add(layer));
        strength += SPREAD * of(0xA1) - 0.5 * SPREAD * SPREAD * 0.16;
        let size = pow(2.0, -(layer as f64) / 3.0) * exp(strength);
        sum += v3(of(0xB2), of(0xC3), of(0xD4)) * size;
        p *= 2.0;
    }
    sum
}
