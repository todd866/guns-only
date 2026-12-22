//! The square map cut into squares of 3.84 km, for what is built on it. Places inside a square are kept in
//! sixteenths of a metre from its middle, and only the middles move with the eye.

use guns_core::V3;
use guns_world::Ground;
use guns_world::NEAR_HALF;
pub use guns_world::towns::{SQUARE, SQUARES};

pub const COUNT: usize = SQUARES * SQUARES;
/// Corner to corner, halved.
pub const REACH: f64 = SQUARE * core::f64::consts::FRAC_1_SQRT_2 + 80.0;

pub fn square_of(p: [f64; 2]) -> usize {
    let n = |v: f64| ((v + NEAR_HALF) / SQUARE).clamp(0.0, SQUARES as f64 - 1.0) as usize;
    n(p[1]) * SQUARES + n(p[0])
}

/// The middle of every square, halfway between its lowest and highest ground.
pub fn middles(ground: &Ground) -> Vec<V3> {
    // A square is two of the ground's blocks each way, and the near map begins this many blocks in.
    let (each, first) = ((SQUARE / 1920.0) as usize, (Ground::BLOCKS - SQUARES * 2) / 2);
    (0..COUNT)
        .map(|k| {
            let (column, row) = (k % SQUARES, k / SQUARES);
            let ranges = (0..each * each).map(|b| ground.block_range(first + column * each + b % each, first + row * each + b / each));
            let (low, high) = ranges.fold((f64::MAX, f64::MIN), |(l, h), r| (l.min(r.0), h.max(r.1)));
            let centre = |v: usize| (v as f64 + 0.5) * SQUARE - NEAR_HALF;
            V3 { x: centre(column), y: (low + high) * 0.5, z: centre(row) }
        })
        .collect()
}

/// A length or a place from the middle, in sixteenths of a metre.
pub fn fine(metres: f64) -> i16 {
    (metres * 16.0).round().clamp(-32767.0, 32767.0) as i16
}
