//! What the pilot who talks with his hands is made of: small squares of cloth, leather, webbing and plastic in one picture,
//! with their weave and creases as bumps. Made from sums, so there is nothing to fetch.

use super::ModelError;
use super::flat;
use super::textures::Picture;
use guns_core::math::{TAU, sin, smoothstep};
use guns_core::{V3, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    /// The palm of a glove, and its back.
    Leather,
    Glove,
    Suit,
    Vest,
    Shell,
    Rubber,
    Webbing,
    Metal,
    Seam,
    /// The dark mirror over his eyes.
    Visor,
    Mask,
    Face,
    Cushion,
    PatchBlue,
    PatchGold,
    Red,
}

/// Display colour and roughness; how deep its bumps are and how uneven its colour; and its share of metal.
const STUFF: [([u8; 4], [f64; 2], f64); 16] = [
    ([172, 138, 96, 165], [0.35, 0.10], 0.0),
    ([92, 82, 60, 200], [0.55, 0.12], 0.0),
    ([92, 100, 76, 205], [0.60, 0.12], 0.0),
    ([74, 80, 62, 205], [0.60, 0.14], 0.0),
    ([176, 180, 180, 96], [0.05, 0.05], 0.0),
    ([26, 27, 28, 150], [0.20, 0.10], 0.0),
    ([70, 74, 58, 190], [0.80, 0.10], 0.0),
    ([168, 168, 166, 92], [0.10, 0.10], 0.9),
    ([84, 66, 44, 200], [0.30, 0.10], 0.0),
    ([104, 98, 88, 22], [0.0, 0.0], 1.0),
    ([44, 47, 48, 140], [0.12, 0.08], 0.0),
    ([172, 134, 114, 140], [0.20, 0.08], 0.0),
    ([38, 40, 42, 190], [0.45, 0.10], 0.0),
    ([40, 58, 104, 190], [0.70, 0.08], 0.0),
    ([206, 164, 52, 190], [0.70, 0.08], 0.0),
    ([164, 40, 34, 190], [0.70, 0.08], 0.0),
];

const CELL: u32 = 128;
const ACROSS: u32 = 8;
const DOWN: u32 = 2;
/// How much of anything one square shows, metres. Beyond its edge it is laid again the other way round.
const SHOWS: f64 = 0.11;

/// Something between -1 and 1 that changes over about one unit.
pub fn lumps(p: V3) -> f64 {
    let (x, y, z) = (p.x.floor(), p.y.floor(), p.z.floor());
    let at = |i: f64, j: f64, k: f64| {
        let n = [(x + i) as i64, (y + j) as i64, (z + k) as i64].iter().fold(0x9e37_79b9_7f4a_7c15u64, |h, v| (h ^ *v as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9).rotate_left(27));
        ((n ^ (n >> 31)) % 65_536) as f64 / 32_767.5 - 1.0
    };
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (ease(p.x - x), ease(p.y - y), ease(p.z - z));
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let side = |k: f64| mix(mix(at(0.0, 0.0, k), at(1.0, 0.0, k), u), mix(at(0.0, 1.0, k), at(1.0, 1.0, k), u), v);
    mix(side(0.0), side(1.0), w)
}

/// Height of the stuff at a place in its square, 0..1 each way.
fn height(stuff: Stuff, s: f64, t: f64) -> f64 {
    let n = |scale: f64, seed: f64| lumps(v3(s * scale, t * scale, seed + stuff as u32 as f64 * 7.0));
    match stuff {
        // Soft creases that run one way, on a fine weave.
        Stuff::Suit | Stuff::Vest | Stuff::Glove => {
            let line = sin((s * 3.0 + 0.55 * n(2.5, 1.0) + 0.25 * t) * TAU);
            let crease = smoothstep(line, -0.3, 1.0) * smoothstep(n(3.5, 4.0), -0.5, 0.7);
            0.8 * crease + 0.35 * n(7.0, 2.0) + 0.20 * n(24.0, 3.0)
        }
        Stuff::Leather | Stuff::Face => 0.35 * n(34.0, 1.0) + 0.4 * n(12.0, 2.0) + 0.3 * n(5.0, 3.0),
        Stuff::Webbing | Stuff::PatchBlue | Stuff::PatchGold | Stuff::Red => 0.35 * sin(s * 22.0 * TAU) * sin(t * 22.0 * TAU) + 0.2 * n(8.0, 1.0),
        Stuff::Cushion => 0.5 * n(6.0, 1.0) + 0.3 * n(20.0, 2.0),
        _ => 0.5 * n(16.0, 1.0) + 0.3 * n(40.0, 2.0),
    }
}

/// Where a place on something lies in the picture, from how far it is along and across it, metres.
pub fn lies(stuff: Stuff, along: f64, across: f64) -> [f32; 2] {
    let fold = |x: f64| {
        let turn = x / SHOWS * 0.5;
        let part = (turn - turn.floor()) * 2.0;
        // Clear of the next square, whose colour is another.
        0.04 + 0.92 * if part > 1.0 { 2.0 - part } else { part }
    };
    let k = stuff as u32;
    [((f64::from(k % ACROSS) + fold(across)) / f64::from(ACROSS)) as f32, ((f64::from(k / ACROSS) + fold(along)) / f64::from(DOWN)) as f32]
}

const ALL: [Stuff; 16] = [
    Stuff::Leather, Stuff::Glove, Stuff::Suit, Stuff::Vest, Stuff::Shell, Stuff::Rubber, Stuff::Webbing, Stuff::Metal,
    Stuff::Seam, Stuff::Visor, Stuff::Mask, Stuff::Face, Stuff::Cushion, Stuff::PatchBlue, Stuff::PatchGold, Stuff::Red,
];

/// Colour with roughness, and the detail that goes with it, already worked out for the graphics card.
pub fn pictures() -> Result<[Vec<u8>; 2], ModelError> {
    let (width, height_) = (CELL * ACROSS, CELL * DOWN);
    let (mut color, mut detail) = (Vec::with_capacity((width * height_) as usize), Vec::with_capacity((width * height_) as usize));
    let step = 1.0 / f64::from(CELL);
    for y in 0..height_ {
        for x in 0..width {
            let stuff = ALL[(y / CELL * ACROSS + x / CELL) as usize];
            let ([r, g, b, rough], [deep, uneven], metal) = STUFF[stuff as usize];
            let (s, t) = (f64::from(x % CELL) * step, f64::from(y % CELL) * step);
            let h = height(stuff, s, t);
            let slope = |a: f64| (a - h) * deep * 2.2;
            let (dx, dy) = (slope(height(stuff, s + step, t)), slope(height(stuff, s, t + step)));
            let long = (dx * dx + dy * dy + 1.0).sqrt();
            let shade = 1.0 + uneven * (0.7 * h + 0.6 * lumps(v3(s * 4.0, t * 4.0, 50.0 + f64::from(stuff as u32))));
            let tint = |c: u8| (f64::from(c) * shade).clamp(0.0, 255.0) as u8;
            let byte = |v: f64| ((v * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
            color.push([tint(r), tint(g), tint(b), rough]);
            detail.push([byte(-dx / long), byte(-dy / long), (255.0 * (1.0 - 0.25 * deep * (1.0 - h).clamp(0.0, 1.0))) as u8, (255.0 * metal) as u8]);
        }
    }
    flat::flatten(Picture { width, height: height_, texels: color }, Picture { width, height: height_, texels: detail })
}
