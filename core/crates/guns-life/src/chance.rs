//! Numbers that belong to places, so that whatever lives there is the same every time one comes back.

/// The whole-number noise of the land's own shaders. Keep in step with `hash` in guns-render.
pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// 0..1 from a hash.
pub fn chance(h: u32) -> f64 {
    ((h & 0xff_ffff) as f32 / 16_777_215.0) as f64
}

/// Sixty-four unrelated bits.
pub fn many(x: u64) -> u64 {
    let mut z = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 0..1 for one member of something.
pub fn pick(seed: u32, member: i32, what: i32) -> f64 {
    chance(hash(member, what, seed))
}

/// A number from `low` to `high` for one member of something.
pub fn between(seed: u32, member: i32, what: i32, low: f64, high: f64) -> f64 {
    low + (high - low) * pick(seed, member, what)
}

/// A line that wanders smoothly between -1 and 1, one swing to about two steps of `x`.
pub fn wander(x: f64, seed: u32) -> f64 {
    let cell = x.floor();
    let t = x - cell;
    let at = |k: i32| chance(hash(cell as i64 as i32 + k, 71, seed)) * 2.0 - 1.0;
    let ease = t * t * (3.0 - 2.0 * t);
    at(0) + (at(1) - at(0)) * ease
}
