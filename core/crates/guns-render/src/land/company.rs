//! Small models made of a few balls and sticks, for company on the ground: a sheep, a plane spotter with a
//! long lens, a stretch of fence, and cut hay in a row and out of it. They stand in until the scenery file has
//! better.

use super::bake::{chance, hash};
use super::kit::{Corner, Kit};

/// What the scenery file calls these; see `MATERIALS` in assets/scenery/pack.py.
pub(super) const WOOL: i8 = 2;
pub(super) const METAL: i8 = 6;
pub(super) const GLASS: i8 = 7;
/// What moves: canvas and flags, whose openness says how many metres they give instead, and a big wheel.
/// Keep in step with scenery.wgsl.
const CLOTH: i8 = 8;
const FLYING: i8 = 9;
const TURNING: i8 = 10;
/// Height of the middle of the big wheel, metres. Keep in step with scenery.wgsl.
const HUB: f32 = 14.5;

pub(super) type Color = [f32; 3];
const CREAM: Color = [0.62, 0.57, 0.47];
const DARK: Color = [0.035, 0.030, 0.028];
const COAT: Color = [0.045, 0.085, 0.060];
const HAT: Color = [0.50, 0.045, 0.035];
const SKIN: Color = [0.52, 0.33, 0.24];
const LENS: Color = [0.60, 0.60, 0.57];
const STRAW: Color = [0.50, 0.44, 0.19];
const POST: Color = [0.24, 0.20, 0.16];

/// Length of a stretch of fence and of a row of hay, metres. They lie along z, about their middles.
pub const STRETCH: f32 = 48.0;

pub(super) struct Making<'a> {
    pub(super) kit: &'a mut Kit,
}

impl Making<'_> {
    /// A ball squashed to `half` along each axis, turned nose down by `dip` radians.
    pub(super) fn ball(&mut self, at: [f32; 3], half: [f32; 3], dip: f32, color: Color, rough: f32, made_of: i8) {
        const ROUND: u32 = 12;
        const HIGH: u32 = 8;
        let base = self.kit.corners.len() as u32;
        let (sd, cd) = dip.sin_cos();
        for j in 0..=HIGH {
            for i in 0..=ROUND {
                let (sa, ca) = (i as f32 / ROUND as f32 * core::f32::consts::TAU).sin_cos();
                let (sb, cb) = (j as f32 / HIGH as f32 * core::f32::consts::PI).sin_cos();
                let n = [sa * sb, cb, ca * sb];
                let lump = 1.0 + rough * (((i % ROUND) * 7 + j * 5) % 4) as f32 / 3.0;
                let turned = |v: [f32; 3]| [v[0], v[1] * cd - v[2] * sd, v[1] * sd + v[2] * cd];
                let p = turned([n[0] * half[0] * lump, n[1] * half[1] * lump, n[2] * half[2] * lump]);
                let m = turned([n[0] / half[0], n[1] / half[1], n[2] / half[2]]);
                let long = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
                self.kit.corners.push(Corner {
                    at: core::array::from_fn(|k| at[k] + p[k]),
                    normal: [(m[0] / long * 127.0) as i8, (m[1] / long * 127.0) as i8, (m[2] / long * 127.0) as i8, made_of],
                    color: [byte(color[0].sqrt()), byte(color[1].sqrt()), byte(color[2].sqrt()), byte(0.72 + 0.28 * m[1] / long)],
                });
            }
        }
        for j in 0..HIGH {
            for i in 0..ROUND {
                let k = base + j * (ROUND + 1) + i;
                self.kit.indices.extend([k, k + 1, k + ROUND + 1, k + 1, k + ROUND + 2, k + ROUND + 1]);
            }
        }
    }

    /// A tapering stick with few sides and no ends.
    fn spike(&mut self, a: [f32; 3], b: [f32; 3], thick: [f32; 2], sides: u32, color: Color) {
        let base = self.kit.corners.len() as u32;
        let (x, y) = across(a, b);
        for i in 0..sides {
            let (s, c) = (i as f32 / sides as f32 * core::f32::consts::TAU).sin_cos();
            let n: [f32; 3] = core::array::from_fn(|k| x[k] * c + y[k] * s);
            for (end, r) in [(a, thick[0]), (b, thick[1])] {
                self.kit.corners.push(plain_corner(core::array::from_fn(|k| end[k] + n[k] * r), n, color));
            }
        }
        for i in 0..sides {
            let (k, l) = (base + i * 2, base + (i + 1) % sides * 2);
            self.kit.indices.extend([k, l, k + 1, k + 1, l, l + 1]);
        }
    }

    /// A twig: one thin triangle, from a foot so wide to its tip.
    fn sliver(&mut self, a: [f32; 3], b: [f32; 3], wide: f32, color: Color) {
        let base = self.kit.corners.len() as u32;
        let (x, y) = across(a, b);
        // As much light from one side as from the other.
        let n = [y[0] * 0.8, 0.35, y[2] * 0.8];
        for at in [core::array::from_fn(|k| a[k] - x[k] * wide), core::array::from_fn(|k| a[k] + x[k] * wide), b] {
            self.kit.corners.push(plain_corner(at, n, color));
        }
        self.kit.indices.extend([base, base + 1, base + 2]);
    }

    /// A stick from one place to another.
    pub(super) fn stick(&mut self, a: [f32; 3], b: [f32; 3], thick: [f32; 2], color: Color, made_of: i8) {
        const ROUND: u32 = 8;
        let base = self.kit.corners.len() as u32;
        let along: [f32; 3] = core::array::from_fn(|k| b[k] - a[k]);
        let long = along.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let z = along.map(|x| x / long);
        let other = if z[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let x = cross(other, z);
        let wide = x.iter().map(|v| v * v).sum::<f32>().sqrt();
        let x = x.map(|v| v / wide);
        let y = cross(z, x);
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
        for i in 0..=ROUND {
            let (s, c) = (i as f32 / ROUND as f32 * core::f32::consts::TAU).sin_cos();
            let n: [f32; 3] = core::array::from_fn(|k| x[k] * c + y[k] * s);
            for (end, r) in [(a, thick[0]), (b, thick[1])] {
                self.kit.corners.push(Corner {
                    at: core::array::from_fn(|k| end[k] + n[k] * r),
                    normal: [(n[0] * 127.0) as i8, (n[1] * 127.0) as i8, (n[2] * 127.0) as i8, made_of],
                    color: [byte(color[0].sqrt()), byte(color[1].sqrt()), byte(color[2].sqrt()), 210],
                });
            }
        }
        for i in 0..ROUND {
            let k = base + i * 2;
            self.kit.indices.extend([k, k + 2, k + 1, k + 1, k + 2, k + 3]);
        }
    }
}

/// Two directions across the way from one place to another, at right angles.
fn across(a: [f32; 3], b: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let unit = |v: [f32; 3]| { let long = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6); v.map(|x| x / long) };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let z = unit(core::array::from_fn(|k| b[k] - a[k]));
    let x = unit(cross(if z[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, z));
    (x, cross(z, x))
}

fn plain_corner(at: [f32; 3], n: [f32; 3], color: Color) -> Corner {
    let [r, g, b] = color.map(|v| (v.clamp(0.0, 1.0).sqrt() * 255.0) as u8);
    Corner { at, normal: [(n[0] * 127.0) as i8, (n[1] * 127.0) as i8, (n[2] * 127.0) as i8, WOOL], color: [r, g, b, 225] }
}

/// A low ridge along z, uneven, from `from` to `to`: so wide and so high.
fn ridge(m: &mut Making<'_>, [from, to]: [f32; 2], x: f32, wide: f32, high: f32, seed: u32) {
    let steps = ((to - from) / 1.6).ceil().max(2.0) as u32;
    let base = m.kit.corners.len() as u32;
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let pick = |k: u32| ((i.wrapping_mul(2_654_435_761).wrapping_add(seed * 977 + k * 31_337) >> 7) % 256) as f32 / 255.0;
        // Thin at the ends.
        let end = (t.min(1.0 - t) * 8.0).min(1.0);
        let (h, w) = (high * end * (0.7 + 0.6 * pick(1)), wide * 0.5 * (0.4 + 0.6 * end) * (0.8 + 0.4 * pick(2)));
        let middle = x + 0.25 * (pick(3) - 0.5);
        let z = from + (to - from) * t;
        let shade = 0.85 + 0.3 * pick(4);
        for (dx, y, n) in [(-w, -0.15, [-100, 70]), (-w * 0.35, h, [-40, 118]), (w * 0.35, h, [40, 118]), (w, -0.15, [100, 70])] {
            m.kit.corners.push(Corner { at: [middle + dx, y, z], normal: [n[0], n[1], 0, WOOL], color: [byte((STRAW[0] * shade).sqrt()), byte((STRAW[1] * shade).sqrt()), byte((STRAW[2] * shade).sqrt()), 235] });
        }
    }
    for i in 0..steps {
        for j in 0..3 {
            let k = base + i * 4 + j;
            m.kit.indices.extend([k, k + 4, k + 1, k + 1, k + 4, k + 5]);
        }
    }
}

/// Cut on Monday.
fn windrow(m: &mut Making<'_>) {
    ridge(m, [-STRETCH * 0.5 - 0.8, STRETCH * 0.5 + 0.8], 0.0, 1.9, 0.62, 1);
}

/// And on Thursday, after a jet.
fn windrow_blown(m: &mut Making<'_>) {
    let mut z = -STRETCH * 0.5;
    let mut k = 3u32;
    while z < STRETCH * 0.5 {
        let pick = |n: u32| ((k.wrapping_mul(1_103_515_245).wrapping_add(n * 12_345) >> 9) % 256) as f32 / 255.0;
        let long = 2.2 + 4.5 * pick(1);
        ridge(m, [z, z + long], 9.0 * (pick(2) - 0.4), 2.0 + 2.6 * pick(3), 0.14 + 0.28 * pick(4), k);
        z += long * (0.5 + 0.9 * pick(5));
        k += 1;
    }
}

/// Posts and three wires.
fn fence(m: &mut Making<'_>) {
    let half = STRETCH * 0.5;
    for i in 0..12 {
        let z = -half + 2.0 + i as f32 * 4.0;
        let lean = ((i * 7) % 5) as f32 * 0.02 - 0.04;
        m.stick([0.0, -0.3, z], [lean, 1.35, z], [0.075, 0.065], POST, WOOL);
    }
    for y in [0.45, 0.85, 1.2] {
        m.stick([0.02, y, -half], [0.02, y, half], [0.012, 0.012], LENS, METAL);
    }
}

/// Heads up, ears out: it has heard something.
fn sheep(m: &mut Making<'_>) {
    m.ball([0.0, 0.66, 0.0], [0.27, 0.27, 0.48], 0.0, CREAM, 0.13, WOOL);
    m.ball([0.0, 0.86, 0.42], [0.13, 0.22, 0.14], 0.5, CREAM, 0.10, WOOL);
    m.ball([0.0, 1.06, 0.56], [0.085, 0.095, 0.17], 0.35, DARK, 0.0, WOOL);
    m.ball([0.0, 1.14, 0.47], [0.09, 0.05, 0.08], 0.0, CREAM, 0.12, WOOL);
    for side in [-1.0f32, 1.0] {
        m.ball([side * 0.15, 1.10, 0.48], [0.085, 0.025, 0.045], 0.0, DARK, 0.0, WOOL);
        for z in [-0.29, 0.29] {
            m.stick([side * 0.14, 0.46, z], [side * 0.14, 0.0, z], [0.045, 0.032], DARK, WOOL);
        }
    }
}

/// On a stool behind a tripod, facing along z.
fn spotter(m: &mut Making<'_>) {
    m.ball([0.0, 0.82, 0.0], [0.25, 0.36, 0.20], 0.12, COAT, 0.02, WOOL);
    m.ball([0.0, 1.27, 0.06], [0.10, 0.13, 0.11], 0.0, SKIN, 0.0, WOOL);
    m.ball([0.0, 1.35, 0.03], [0.125, 0.10, 0.135], 0.0, HAT, 0.02, WOOL);
    m.ball([0.0, 1.47, 0.02], [0.05, 0.05, 0.05], 0.0, CREAM, 0.2, WOOL);
    for side in [-1.0f32, 1.0] {
        m.stick([side * 0.24, 1.02, 0.02], [side * 0.22, 0.98, 0.32], [0.07, 0.06], COAT, WOOL);
        m.stick([side * 0.22, 0.98, 0.32], [side * 0.05, 1.18, 0.42], [0.06, 0.05], COAT, WOOL);
        m.stick([side * 0.12, 0.50, 0.05], [side * 0.14, 0.48, 0.45], [0.09, 0.07], DARK, WOOL);
        m.stick([side * 0.14, 0.48, 0.45], [side * 0.14, 0.02, 0.50], [0.07, 0.05], DARK, WOOL);
        m.stick([side * 0.16, 0.45, -0.12], [side * 0.18, 0.0, -0.16], [0.018, 0.018], LENS, METAL);
        m.stick([0.0, 1.10, 0.70], [side * 0.42, 0.0, 0.50], [0.02, 0.016], DARK, METAL);
    }
    m.stick([0.0, 1.10, 0.70], [0.0, 0.0, 1.15], [0.02, 0.016], DARK, METAL);
    m.ball([0.0, 1.21, 0.36], [0.085, 0.07, 0.06], 0.0, DARK, 0.0, METAL);
    m.stick([0.0, 1.21, 0.40], [0.0, 1.20, 0.78], [0.05, 0.065], LENS, METAL);
    m.stick([0.0, 1.20, 0.78], [0.0, 1.19, 1.00], [0.085, 0.095], LENS, METAL);
    // The flask, and the spare flask.
    m.stick([0.52, 0.0, 0.1], [0.52, 0.30, 0.1], [0.05, 0.05], HAT, METAL);
    m.stick([0.66, 0.0, 0.2], [0.66, 0.30, 0.2], [0.05, 0.05], COAT, METAL);
}

/// Made to be seen from the air in bad light.
const FLAG: Color = [0.95, 0.050, 0.020];
const BARK: Color = [0.055, 0.040, 0.030];
const RED_WILLOW: Color = [0.16, 0.045, 0.030];
const ORANGE: Color = [0.75, 0.20, 0.03];
const TRODDEN: Color = [0.20, 0.27, 0.36];
const CANVAS: Color = [0.13, 0.135, 0.085];

/// A flat red panel taller than a house door, up on its end and leaning, with a white band and a strut.
fn marker(m: &mut Making<'_>) {
    m.ball([0.0, 2.6, 0.0], [1.05, 4.6, 0.26], 0.24, FLAG, 0.0, WOOL);
    m.ball([0.0, 4.7, 0.52], [1.00, 0.35, 0.28], 0.24, CREAM, 0.0, WOOL);
    m.stick([0.3, 0.0, 1.5], [0.25, 3.6, 0.4], [0.05, 0.05], LENS, METAL);
    m.ball([-0.6, 0.1, -0.6], [2.6, 0.55, 1.7], 0.0, [0.70, 0.80, 0.95], 0.06, WOOL);
}

fn lying(m: &mut Making<'_>) {
    m.ball([0.0, 0.20, 0.0], [0.27, 0.18, 0.60], 0.0, DARK, 0.03, WOOL);
    m.ball([0.0, 0.24, 0.72], [0.12, 0.12, 0.14], 0.0, COAT, 0.0, WOOL);
    m.ball([0.08, 0.40, 0.10], [0.15, 0.12, 0.17], 0.0, DARK, 0.0, METAL);
    for side in [-1.0f32, 1.0] {
        m.stick([side * 0.12, 0.17, -0.45], [side * 0.18, 0.12, -1.10], [0.11, 0.08], DARK, WOOL);
    }
}

/// Somebody standing, with these colours; one arm up or both down.
fn standing(m: &mut Making<'_>, at: [f32; 2], coat: Color, hat: Color, waves: bool) {
    let p = |x: f32, y: f32, z: f32| [at[0] + x, y, at[1] + z];
    m.ball(p(0.0, 1.12, 0.0), [0.25, 0.38, 0.19], 0.0, coat, 0.02, WOOL);
    m.ball(p(0.0, 1.60, 0.03), [0.11, 0.13, 0.12], 0.0, SKIN, 0.0, WOOL);
    m.ball(p(0.0, 1.68, 0.0), [0.15, 0.12, 0.15], 0.0, hat, 0.03, WOOL);
    for side in [-1.0f32, 1.0] {
        m.stick(p(side * 0.11, 0.80, 0.0), p(side * 0.13, 0.0, 0.0), [0.11, 0.08], DARK, WOOL);
        let up = waves && side > 0.0;
        m.stick(p(side * 0.22, 1.36, 0.0), if up { p(0.48, 2.05, 0.05) } else { p(side * 0.32, 0.85, 0.05) }, [0.075, 0.06], coat, WOOL);
    }
}

/// Ten paces a side, trodden into the snow, with a flag at each corner.
fn square(m: &mut Making<'_>) {
    const HALF: f32 = 4.5;
    let corner = |i: usize| [if i % 4 < 2 { HALF } else { -HALF }, if (i + 1) % 4 < 2 { HALF } else { -HALF }];
    for i in 0..4 {
        let (a, b) = (corner(i), corner(i + 1));
        m.stick([a[0], -0.02, a[1]], [b[0], -0.02, b[1]], [0.24, 0.24], TRODDEN, WOOL);
        m.stick([a[0], 0.0, a[1]], [a[0], 1.1, a[1]], [0.025, 0.02], DARK, WOOL);
        m.ball([a[0] + 0.24, 0.98, a[1]], [0.24, 0.14, 0.02], 0.0, ORANGE, 0.0, WOOL);
    }
}

/// Two white cloths pegged out in a cross on the grass, as long as the helicopter and held clear of it, with an orange flag at each end.
fn landing_mark(m: &mut Making<'_>) {
    let cloth = [0.85, 0.85, 0.82];
    m.ball([0.0, 0.42, 0.0], [1.35, 0.06, 10.0], 0.05, cloth, 0.0, WOOL);
    m.ball([0.0, 0.44, 2.5], [7.0, 0.06, 1.35], 0.05, cloth, 0.0, WOOL);
    for [x, z] in [[0.0f32, -10.4], [0.0, 10.4], [-7.4, 2.5], [7.4, 2.5]] {
        m.stick([x, 0.0, z], [x, 1.5, z], [0.03, 0.025], DARK, WOOL);
        m.ball([x + 0.35, 1.30, z], [0.35, 0.22, 0.02], 0.0, ORANGE, 0.0, WOOL);
    }
}

/// A willow that has lost its leaves, by the stump of something larger: dark, and rooted, where all the rest is white.
fn bush(m: &mut Making<'_>) {
    m.stick([0.0, -0.1, 0.0], [0.05, 0.50, 0.02], [0.24, 0.19], BARK, WOOL);
    m.ball([0.05, 0.54, 0.02], [0.22, 0.10, 0.22], 0.0, [0.70, 0.80, 0.95], 0.03, WOOL);
    for i in 0..26 {
        let turn = i as f32 * 2.4;
        let (lean, tall) = (0.30 + 0.040 * i as f32, 1.4 + 0.09 * ((i * 7) % 11) as f32);
        let root = [0.8 + 0.12 * turn.cos(), 0.0, 0.3 + 0.12 * turn.sin()];
        let tip = [root[0] + lean * turn.cos(), tall, root[2] + lean * turn.sin()];
        m.stick(root, tip, [0.022, 0.006], if i % 3 == 0 { RED_WILLOW } else { BARK }, WOOL);
    }
}

/// Three on a sled, one with something hot, and one on their feet.
fn watchers(m: &mut Making<'_>) {
    m.ball([0.0, 0.34, 0.0], [1.15, 0.10, 0.36], 0.0, [0.30, 0.17, 0.07], 0.0, WOOL);
    for side in [-1.0f32, 1.0] {
        m.stick([-1.15, 0.05, side * 0.28], [1.25, 0.05, side * 0.28], [0.04, 0.04], DARK, METAL);
    }
    for (x, coat, hat) in [(-0.62, COAT, DARK), (0.05, CANVAS, HAT), (0.70, COAT, CREAM)] {
        m.ball([x, 0.82, 0.0], [0.24, 0.36, 0.20], 0.10, coat, 0.02, WOOL);
        m.ball([x, 1.27, 0.05], [0.10, 0.12, 0.11], 0.0, SKIN, 0.0, WOOL);
        m.ball([x, 1.36, 0.02], [0.14, 0.11, 0.14], 0.0, hat, 0.03, WOOL);
        for side in [-1.0f32, 1.0] {
            m.stick([x + side * 0.11, 0.46, 0.05], [x + side * 0.12, 0.42, 0.48], [0.10, 0.08], DARK, WOOL);
            m.stick([x + side * 0.12, 0.42, 0.48], [x + side * 0.12, 0.02, 0.52], [0.08, 0.07], CREAM, WOOL);
        }
    }
    m.stick([0.05, 0.80, 0.34], [0.05, 1.00, 0.34], [0.06, 0.06], LENS, METAL);
    standing(m, [1.9, 0.1], CANVAS, DARK, false);
}

/// A ridge tent with a tin chimney.
fn tent(m: &mut Making<'_>) {
    for i in 0..9 {
        let z = -3.2 + 0.8 * i as f32;
        for side in [-1.0f32, 1.0] {
            m.stick([side * 2.6, 0.0, z], [0.0, 2.7, z], [0.42, 0.42], CANVAS, WOOL);
        }
    }
    m.stick([1.2, 1.6, 2.0], [1.2, 3.7, 2.0], [0.10, 0.10], LENS, METAL);
    m.ball([1.2, 3.75, 2.0], [0.20, 0.06, 0.20], 0.0, LENS, 0.0, METAL);
}

impl Making<'_> {
    /// A flat four-cornered sheet, seen from both sides.
    pub(super) fn sheet(&mut self, at: [[f32; 3]; 4], color: Color, made_of: i8) {
        let (u, v): ([f32; 3], [f32; 3]) = (core::array::from_fn(|k| at[1][k] - at[0][k]), core::array::from_fn(|k| at[3][k] - at[0][k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let long = n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
        for side in [1.0, -1.0] {
            let base = self.kit.corners.len() as u32;
            for p in at {
                let normal = n.map(|x| (x / long * 127.0 * side) as i8);
                self.kit.corners.push(Corner { at: p, normal: [normal[0], normal[1], normal[2], made_of], color: [byte(color[0].sqrt()), byte(color[1].sqrt()), byte(color[2].sqrt()), 235] });
            }
            self.kit.indices.extend(if side > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|i| base + i));
        }
    }

    /// A sheet in small pieces, which can move. `gives` is how many metres, by how far along and how far up.
    fn cloth(&mut self, at: [[f32; 3]; 4], [along, up]: [u32; 2], color: Color, made_of: i8, gives: impl Fn(f32, f32) -> f32) {
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t) };
        for j in 0..up {
            for i in 0..along {
                let ends = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(i, j)| (i as f32 / along as f32, j as f32 / up as f32));
                let first = self.kit.corners.len();
                self.sheet(ends.map(|(u, v)| mix(mix(at[0], at[1], u), mix(at[3], at[2], u), v)), color, made_of);
                for (k, c) in self.kit.corners[first..].iter_mut().enumerate() {
                    let (u, v) = ends[k % 4];
                    c.color[3] = (gives(u, v).clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
    }

    /// Walls and a roof with a ridge along z.
    pub(super) fn house(&mut self, half: [f32; 2], eaves: f32, ridge: f32, walls: Color, roof: Color) {
        let [x, z] = half;
        let rz = z + 0.35;
        for s in [-1.0f32, 1.0] {
            self.sheet([[s * x, 0.0, -z], [s * x, 0.0, z], [s * x, eaves, z], [s * x, eaves, -z]], walls, WOOL);
            self.sheet([[-x, 0.0, s * z], [x, 0.0, s * z], [x, eaves, s * z], [-x, eaves, s * z]], walls, WOOL);
            self.sheet([[-x, eaves, s * z], [x, eaves, s * z], [0.1, ridge, s * z], [-0.1, ridge, s * z]], walls, WOOL);
            self.sheet([[s * (x + 0.35), eaves - 0.1, -rz], [s * (x + 0.35), eaves - 0.1, rz], [0.0, ridge, rz], [0.0, ridge, -rz]], roof, WOOL);
        }
    }

    /// Thirteen stripes and a blue corner, on a pole.
    fn flag(&mut self, at: [f32; 2], pole: f32, long: f32, tall: f32) {
        let [x, z] = at;
        self.stick([x, 0.0, z], [x, pole, z], [0.004 * pole + 0.03, 0.003 * pole + 0.02], LENS, METAL);
        const RED: Color = [0.42, 0.02, 0.03];
        const BLUE: Color = [0.02, 0.03, 0.14];
        let bow = |t: f32| 0.05 * long * (t * 7.0).sin() * t;
        for i in 0..13 {
            let (hi, lo) = (pole - 0.2 - tall * i as f32 / 13.0, pole - 0.2 - tall * (i + 1) as f32 / 13.0);
            for k in 0..6 {
                let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                let color = if i < 7 && b < 0.42 { BLUE } else if i % 2 == 0 { RED } else { WHITE };
                let free = (0.045 * long).min(1.0);
                self.cloth([[x + bow(a), lo, z + a * long], [x + bow(b), lo, z + b * long], [x + bow(b), hi, z + b * long], [x + bow(a), hi, z + a * long]], [2, 1], color, FLYING, |u, _| free * (a + (b - a) * u));
            }
        }
    }
}

const WHITE: Color = [0.80, 0.80, 0.77];

/// Ice that has broken off a glacier, afloat: about sixteen metres long and five high. White where the sun has rotted it,
/// blue where it turned over lately and at the waterline.
fn berg(m: &mut Making<'_>, seed: u32) {
    let pick = |k: u32| ((seed.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(40_503)) >> 9) % 1_024) as f32 / 1_023.0;
    const ROUND: usize = 9;
    let ring = |level: usize| -> [[f32; 3]; ROUND] {
        core::array::from_fn(|i| {
            let k = (level * 16 + i) as u32;
            let (s, c) = ((i as f32 + 0.5 * pick(k)) / ROUND as f32 * core::f32::consts::TAU).sin_cos();
            let out = [1.0, 0.86, 0.42][level] * (0.75 + 0.4 * pick(k + 400));
            let up = [-0.6, 1.0 + 1.6 * pick(k + 800), 2.6 + 2.9 * pick(k + 1_200) * pick(k + 1_300)][level];
            [8.0 * out * s, up, 5.0 * out * c]
        })
    };
    let rings = [ring(0), ring(1), ring(2)];
    let top = [1.5 * (pick(7) - 0.5), 2.8 + 1.5 * pick(9), 0.0];
    let mut face = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let (u, v): ([f32; 3], [f32; 3]) = (core::array::from_fn(|k| b[k] - a[k]), core::array::from_fn(|k| c[k] - a[k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        // Outward.
        let hand = if n[0] * a[0] + n[1] * a[1].max(0.1) + n[2] * a[2] < 0.0 { -1.0 } else { 1.0 };
        let n = n.map(|x| x * hand);
        let long = n.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let base = m.kit.corners.len() as u32;
        for p in [a, b, c] {
            let clean = (p[1] / 3.0).clamp(0.0, 1.0) * (0.4 + 0.6 * (n[1] / long).max(0.0));
            let color: Color = core::array::from_fn(|k| [0.17, 0.42, 0.57][k] + ([0.72, 0.80, 0.85][k] - [0.17, 0.42, 0.57][k]) * clean);
            let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
            m.kit.corners.push(Corner {
                at: p,
                normal: [(n[0] / long * 127.0) as i8, (n[1] / long * 127.0) as i8, (n[2] / long * 127.0) as i8, WOOL],
                color: [byte(color[0].sqrt()), byte(color[1].sqrt()), byte(color[2].sqrt()), byte(0.75 + 0.05 * p[1])],
            });
        }
        m.kit.indices.extend([base, base + 1, base + 2]);
    };
    for i in 0..ROUND {
        let j = (i + 1) % ROUND;
        for level in 0..2 {
            let [low, high] = [&rings[level], &rings[level + 1]];
            face(low[i], low[j], high[j]);
            face(low[i], high[j], high[i]);
        }
        face(rings[2][i], rings[2][j], top);
    }
}

/// A big white tent, for whatever is inside it. The flags are what differs.
fn marquee(m: &mut Making<'_>) {
    let [x, z, eaves, ridge] = [11.0f32, 23.0f32, 3.2f32, 9.0f32];
    let pi = core::f32::consts::PI;
    // Held at the poles, and loose between them.
    let bays = |many: f32, most: f32| move |u: f32, v: f32| most * (pi * many * u).sin().abs() * (pi * v).sin();
    for s in [-1.0f32, 1.0] {
        m.cloth([[s * x, 0.0, -z], [s * x, 0.0, z], [s * x, eaves, z], [s * x, eaves, -z]], [24, 2], WHITE, CLOTH, bays(6.0, 0.5));
        m.cloth([[-x, 0.0, s * z], [x, 0.0, s * z], [x, eaves, s * z], [-x, eaves, s * z]], [12, 2], WHITE, CLOTH, bays(3.0, 0.5));
        m.sheet([[-x, eaves, s * z], [x, eaves, s * z], [0.1, ridge, s * z], [-0.1, ridge, s * z]], WHITE, WOOL);
        m.cloth([[s * (x + 0.35), eaves - 0.1, -z - 0.35], [s * (x + 0.35), eaves - 0.1, z + 0.35], [0.0, ridge, z + 0.35], [0.0, ridge, -z - 0.35]], [24, 4], WHITE, CLOTH, bays(6.0, 1.0));
    }
    for z in [-15.0, 0.0, 15.0f32] {
        for x in [-14.5, 14.5f32] {
            m.stick([x * 0.76, 3.2, z], [x, 0.0, z * 1.05], [0.03, 0.03], DARK, WOOL);
        }
    }
}
fn little_flag(m: &mut Making<'_>) {
    marquee(m);
    m.flag([0.0, 24.5], 9.5, 2.6, 1.4);
}
/// Far too big for its tent.
fn great_flag(m: &mut Making<'_>) {
    marquee(m);
    m.flag([-4.0, 25.0], 34.0, 23.8, 11.0);
}

/// A big wheel, standing across x.
fn wheel(m: &mut Making<'_>) {
    const ROUND: usize = 16;
    let (hub, r) = (HUB, 12.0);
    let rim = |k: usize, r: f32, x: f32| {
        let (s, c) = (k as f32 / ROUND as f32 * core::f32::consts::TAU).sin_cos();
        [x, hub + r * c, r * s]
    };
    for x in [-1.1, 1.1f32] {
        for k in 0..ROUND {
            m.stick(rim(k, r, x), rim(k + 1, r, x), [0.12, 0.12], WHITE, TURNING);
            m.stick([x, hub, 0.0], rim(k, r, x), [0.06, 0.06], WHITE, TURNING);
        }
        for z in [-7.0, 7.0] {
            m.stick([x * 2.0, 0.0, z], [x * 1.5, hub, 0.0], [0.24, 0.2], [0.35, 0.03, 0.03], METAL);
        }
    }
    for k in 0..ROUND {
        let [_, y, z] = rim(k, r, 0.0);
        let color = [[0.50, 0.04, 0.03], [0.55, 0.42, 0.03], [0.03, 0.18, 0.42], [0.05, 0.32, 0.10]][k % 4];
        m.ball([0.0, y, z], [0.95, 0.75, 0.75], 0.0, color, 0.0, TURNING);
    }
}

/// Fudge, or quilts, or hot tubs.
fn stall(m: &mut Making<'_>, roof: Color) {
    m.house([2.6, 1.9], 2.4, 3.5, WHITE, roof);
}

/// Six long benches going up, open to the front along z.
fn grandstand(m: &mut Making<'_>) {
    for i in 0..6 {
        let (y, z) = (0.5 + 0.55 * i as f32, -0.85 * i as f32);
        m.sheet([[-15.0, y, z], [15.0, y, z], [15.0, y, z - 0.6], [-15.0, y, z - 0.6]], POST, WOOL);
        for x in [-14.5, -5.0, 5.0, 14.5] {
            m.stick([x, 0.0, z - 0.5], [x, y, z - 0.5], [0.06, 0.06], LENS, METAL);
        }
    }
}

/// Long, high and lime yellow, with a nozzle on its roof and two red lamps. It is only waiting.
fn fire_engine(m: &mut Making<'_>) {
    const LIME: Color = [0.52, 0.62, 0.03];
    const PANE: Color = [0.03, 0.05, 0.07];
    let mut slab = |x: f32, [low, high]: [f32; 2], [back, front]: [f32; 2], color: Color| {
        for s in [-x, x] {
            m.sheet([[s, low, back], [s, low, front], [s, high, front], [s, high, back]], color, METAL);
        }
        for z in [back, front] {
            m.sheet([[-x, low, z], [x, low, z], [x, high, z], [-x, high, z]], color, METAL);
        }
        m.sheet([[-x, high, back], [x, high, back], [x, high, front], [-x, high, front]], color, METAL);
    };
    slab(1.45, [0.75, 3.0], [-5.2, 2.6], LIME);
    slab(1.45, [0.75, 3.35], [2.7, 5.4], LIME);
    slab(1.47, [2.05, 3.05], [3.4, 5.43], PANE);
    slab(1.47, [1.25, 1.50], [-5.22, 2.62], WHITE);
    slab(1.35, [0.45, 0.80], [-5.0, 5.2], DARK);
    slab(0.9, [3.0, 3.25], [-3.0, 1.2], WHITE);
    m.stick([0.0, 3.35, 3.9], [0.0, 3.75, 3.9], [0.16, 0.16], DARK, METAL);
    m.stick([0.0, 3.75, 3.7], [0.0, 3.95, 5.6], [0.11, 0.08], WHITE, METAL);
    for side in [-1.0f32, 1.0] {
        m.ball([side * 1.0, 3.45, 5.0], [0.22, 0.14, 0.16], 0.0, FLAG, 0.0, METAL);
        for z in [-3.8, -2.3, 3.6] {
            m.stick([side * 1.05, 0.62, z], [side * 1.50, 0.62, z], [0.62, 0.62], DARK, WOOL);
            m.stick([side * 1.50, 0.62, z], [side * 1.53, 0.62, z], [0.28, 0.28], LENS, METAL);
        }
    }
}

fn cone(m: &mut Making<'_>) {
    m.ball([0.0, 0.03, 0.0], [0.24, 0.03, 0.24], 0.0, DARK, 0.0, WOOL);
    for (low, high, wide, narrow, color) in [(0.03, 0.42, 0.17, 0.115, ORANGE), (0.42, 0.62, 0.115, 0.08, WHITE), (0.62, 0.92, 0.08, 0.03, ORANGE)] {
        m.stick([0.0, low, 0.0], [0.0, high, 0.0], [wide, narrow], color, WOOL);
    }
}

/// Four lamps on a mast, on two wheels, and a generator to run them. Somebody has left it here.
fn light_cart(m: &mut Making<'_>, leans: f32) {
    // How far over the top of the mast is, metres, from where something ran into it.
    let over = |y: f32| leans * ((y - 1.3) / 6.1).max(0.0);
    const YELLOW: Color = [0.62, 0.40, 0.03];
    m.ball([0.0, 0.95, 0.0], [0.72, 0.55, 1.15], 0.0, YELLOW, 0.0, METAL);
    m.sheet([[-0.66, 0.45, -1.1], [0.66, 0.45, -1.1], [0.66, 1.35, -1.1], [-0.66, 1.35, -1.1]], YELLOW, METAL);
    m.sheet([[-0.66, 0.45, 1.1], [0.66, 0.45, 1.1], [0.66, 1.35, 1.1], [-0.66, 1.35, 1.1]], YELLOW, METAL);
    for side in [-1.0f32, 1.0] {
        m.sheet([[side * 0.66, 0.45, -1.1], [side * 0.66, 0.45, 1.1], [side * 0.66, 1.35, 1.1], [side * 0.66, 1.35, -1.1]], YELLOW, METAL);
        m.stick([side * 0.70, 0.36, 0.0], [side * 0.92, 0.36, 0.0], [0.36, 0.36], DARK, WOOL);
        m.stick([side * 0.6, 0.5, 0.9], [side * 1.5, 0.05, 1.2], [0.05, 0.05], LENS, METAL);
        m.stick([side * 0.6, 0.5, -0.9], [side * 1.5, 0.05, -1.2], [0.05, 0.05], LENS, METAL);
    }
    m.sheet([[-0.66, 1.35, -1.1], [0.66, 1.35, -1.1], [0.66, 1.35, 1.1], [-0.66, 1.35, 1.1]], YELLOW, METAL);
    m.stick([0.0, 0.5, 1.1], [0.0, 0.35, 2.4], [0.06, 0.05], DARK, METAL);
    m.stick([0.0, 1.3, -0.5], [over(7.4), 7.4 - 0.12 * leans, -0.5], [0.11, 0.06], LENS, METAL);
    m.stick([over(7.3) - 1.0, 7.3 + 0.18 * leans, -0.5], [over(7.3) + 1.0, 7.3 - 0.45 * leans, -0.5], [0.05, 0.05], LENS, METAL);
    for (x, y) in [(-0.8, 7.62), (0.8, 7.62), (-0.8, 6.95), (0.8, 6.95)] {
        let (x, y) = (x + over(y), y - (x * 0.31 + 0.13) * leans);
        m.ball([x, y, -0.42], [0.34, 0.25, 0.14], 0.25, WHITE, 0.0, METAL);
        m.ball([x, y, -0.56], [0.36, 0.27, 0.10], 0.25, DARK, 0.0, METAL);
    }
}

/// A tree with its leaves off: how high it is and how wide, and whether it holds its boughs in close to it, as a poplar
/// does. Three models of it, finest first. What is far away is drawn with fewer twigs and each of them thicker, so that
/// none is lost between one pixel and the next.
fn bare_tree(m: &mut Making<'_>, [high, wide]: [f32; 2], upright: bool, seed: i32, version: usize) {
    let trunk: Color = if upright { [0.235, 0.215, 0.180] } else { [0.500, 0.475, 0.435] };
    const BOUGH: Color = [0.120, 0.085, 0.070];
    const TWIG: Color = [0.165, 0.118, 0.105];
    let pick = |i: u32, k: u32| chance(hash(seed, i as i32, 700 + k));
    // Prune the same crown at distance. Keep the surviving tips in place when
    // changing the number of trunk sections or dropping the bend in a limb.
    let boughs: &[u32] = match version {
        0 => &[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18],
        1 => &[0,1,3,4,6,8,9,11,13,14,16,18],
        _ => &[1,3,6,9,11,14,18],
    };
    let twigs: &[u32] = match version { 0 => &[0,1,2,3,4,5], 1 => &[0,2,3,5], _ => &[3] };
    let thick = [0.020, 0.045, 0.170][version];
    // The trunk leans a little one way and comes back.
    let sway = |t: f32| [0.028 * high * (t * 3.1 + seed as f32).sin() * t, t * high * 0.97 - 0.3, 0.024 * high * (t * 2.6 + 1.7 * seed as f32).cos() * t];
    let girth = |t: f32| high * 0.0105 * (1.0 - 0.90 * t) + 0.012;
    let steps = [6, 3, 1][version];
    for i in 0..steps {
        let [a, b] = [i, i + 1].map(|v| v as f32 / steps as f32);
        m.spike(sway(a), sway(b), [girth(a), girth(b)], [5, 4, 3][version], trunk);
    }
    for &i in boughs {
        let up = (i as f32 + pick(i, 0)) / 19.;
        let t = 0.24 + 0.72 * up;
        let anchor = sway(t);
        // Attach to the chord actually drawn, especially on the one-piece trunk.
        let u = t * steps as f32;
        let a = sway(u.floor() / steps as f32);
        let b = sway((u.floor()+1.) / steps as f32);
        let root: [f32; 3] = core::array::from_fn(|k| a[k] + (b[k]-a[k])*u.fract());
        let turn = i as f32 * 2.399 + pick(i, 1);
        // Longest a third of the way up the crown.
        let long = wide * 0.62 * (1.0 - 0.80 * up) * (0.55 + 0.45 * (up * 5.0).min(1.0)) * (0.75 + 0.5 * pick(i, 2));
        let rise = if upright { 1.9 } else { 0.95 + 0.7 * up };
        let end = [anchor[0] + long * turn.cos(), anchor[1] + long * rise, anchor[2] + long * turn.sin()];
        // Boughs climb and then arch over.
        let bend: [f32; 3] = core::array::from_fn(|k| root[k] + (end[k] - root[k]) * 0.52 + if k == 1 { long * 0.17 } else { 0.0 });
        let w = girth(t) * 0.42;
        if version == 0 {
            m.spike(root, bend, [w, w * 0.6], 3, BOUGH);
            m.spike(bend, end, [w * 0.6, 0.006], 3, BOUGH);
        } else if version == 1 {
            m.spike(root, end, [w.max(thick * 0.8), thick * 0.4], 3, BOUGH);
        } else {
            m.sliver(root, end, thick, BOUGH);
        }
        for &j in twigs {
            let along = 0.30 + 0.70 * (j as f32 + pick(i, 10 + j)) / 6.;
            let from: [f32; 3] = core::array::from_fn(|k| {
                if version != 0 { root[k] + (end[k] - root[k]) * along }
                else if along < 0.52 { root[k] + (bend[k] - root[k]) * along / 0.52 }
                else { bend[k] + (end[k] - bend[k]) * (along - 0.52) / 0.48 }
            });
            let spin = turn + (pick(i, 20 + j) - 0.5) * 2.6;
            let reach = wide * 0.17 * (0.6 + 0.8 * pick(i, 30 + j)) * (1.0 - 0.45 * up);
            let drop = if upright { 1.3 } else { 0.75 - 1.1 * pick(i, 40 + j) * (1.0 - up) };
            let tip = [from[0] + reach * spin.cos(), from[1] + reach * drop, from[2] + reach * spin.sin()];
            m.sliver(from, tip, thick, TWIG);
            if version == 0 {
                let half: [f32; 3] = core::array::from_fn(|k| from[k] + (tip[k] - from[k]) * 0.45);
                let turned = spin + if j % 2 == 0 { 0.8 } else { -0.8 };
                m.sliver(half, [half[0] + reach * 0.55 * turned.cos(), half[1] + reach * 0.35 * drop, half[2] + reach * 0.55 * turned.sin()], thick * 0.7, TWIG);
            }
        }
    }
}

/// The trees that lose their leaves, without them, as high and wide as the ones they stand in for.
fn add_bare(kit: &mut Kit) {
    for (name, of, upright, seed) in [("bare birch_a", "birch_a", false, 3), ("bare birch_b", "birch_b", false, 8), ("bare poplar_a", "poplar_a", true, 5), ("bare poplar_b", "poplar_b", true, 12)] {
        let Ok(k) = kit.find(of) else { continue };
        let size = [kit.items[k].height(), kit.items[k].spread() * 2.0];
        let spans = [0, 1, 2].map(|version| {
            let first = kit.indices.len() as u32;
            bare_tree(&mut Making { kit }, size, upright, seed, version);
            (first, kit.indices.len() as u32 - first)
        });
        kit.file(name, spans[0]);
        kit.items.last_mut().expect("just filed").set(spans);
    }
}

type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));

pub fn add(kit: &mut Kit) {
    let red = |m: &mut Making<'_>| stall(m, [0.46, 0.05, 0.04]);
    let blue = |m: &mut Making<'_>| stall(m, [0.04, 0.16, 0.38]);
    let yellow = |m: &mut Making<'_>| stall(m, [0.60, 0.44, 0.05]);
    let bergs = [11u32, 29, 53].map(|seed| move |m: &mut Making<'_>| berg(m, seed));
    let waving = |m: &mut Making<'_>| standing(m, [0.0, 0.0], ORANGE, CREAM, true);
    let all: [Maker<'_>; 27] = [
        ("sheep", &sheep),
        ("spotter", &spotter),
        ("windrow", &windrow),
        ("windrow_blown", &windrow_blown),
        ("fence", &fence),
        ("red marker", &marker),
        ("lying", &lying),
        ("waving", &waving),
        ("square", &square),
        ("watchers", &watchers),
        ("tent", &tent),
        ("landing mark", &landing_mark),
        ("bare willow", &bush),
        ("tent little flag", &little_flag),
        ("tent great flag", &great_flag),
        ("big wheel", &wheel),
        ("red stall", &red),
        ("blue stall", &blue),
        ("yellow stall", &yellow),
        ("grandstand", &grandstand),
        ("light cart", &|m: &mut Making<'_>| light_cart(m, 0.0)),
        ("light cart leaning", &|m: &mut Making<'_>| light_cart(m, 1.9)),
        ("cone", &cone),
        ("berg a", &bergs[0]),
        ("berg b", &bergs[1]),
        ("berg c", &bergs[2]),
        ("fire engine", &fire_engine),
    ];
    add_all(kit, &all);
    add_bare(kit);
    add_all(kit, &super::base::MODELS);
    add_all(kit, &super::city::MODELS);
    add_all(kit, &super::neighbourhood::MODELS);
    add_all(kit, &super::yards::MODELS);
    super::city::simplify(kit);
    super::porches::add(kit);
}

fn add_all(kit: &mut Kit, all: &[Maker<'_>]) {
    for (name, make) in all {
        if kit.find(name).is_err() {
            let first = kit.indices.len() as u32;
            make(&mut Making { kit });
            let span = (first, kit.indices.len() as u32 - first);
            kit.file(name, span);
        }
    }
}

#[test]
fn bare_trees_keep_limb_tips_and_attach_twigs_to_visible_wood() {
    // Read back the actual mesh. A spike has alternate corners on its two
    // rings, while a sliver has a pair at the base and a single tip.
    type Point = [f32; 3];
    let centre = |ring: &[Corner], step: usize| -> Point {
        let n = ring.iter().step_by(step).count() as f32;
        core::array::from_fn(|k| ring.iter().step_by(step).map(|v| v.at[k]).sum::<f32>() / n)
    };
    let close = |a: Point, b: Point| (0..3).all(|k| (a[k]-b[k]).abs() < 0.0001);
    let attached = |p: Point, a: Point, b: Point| {
        let t = (p[1]-a[1]) / (b[1]-a[1]);
        (-0.0001..=1.0001).contains(&t) && close(p,core::array::from_fn(|k| a[k]+t*(b[k]-a[k])))
    };
    for (upright, seed) in [(false,3),(false,8),(true,5),(true,12)] {
        let mut previous = Vec::new();
        for (version,(sides,steps,stride,triangles)) in [(5,6,48,516),(4,3,18,144),(3,1,6,20)].into_iter().enumerate() {
            let mut kit = Kit { items: vec![], corners: vec![], indices: vec![], sheets: crate::land::kit::TreeSheets::fallback() };
            bare_tree(&mut Making { kit: &mut kit }, [13.,6.], upright, seed, version);
            assert_eq!(kit.indices.len(), triangles*3);
            let (trunk, limbs) = kit.corners.split_at(sides*2*steps);
            let mut tips = Vec::new();
            for limb in limbs.chunks_exact(stride) {
                let (root,tip) = match version {
                    0 => (centre(&limb[..6],2),centre(&limb[7..12],2)),
                    1 => (centre(&limb[..6],2),centre(&limb[1..6],2)),
                    _ => (centre(&limb[..2],1),limb[2].at),
                };
                assert!(trunk.chunks_exact(sides*2).any(|part| attached(root,centre(part,2),centre(&part[1..],2))));
                assert!(version == 0 || previous.iter().any(|&p| close(tip,p)));
                tips.push(tip);
                if version == 0 {
                    let bend = centre(&limb[1..6],2);
                    for twig in limb[12..].as_chunks::<6>().0 {
                        let foot = centre(&twig[..2],1);
                        assert!(attached(foot,root,bend) || attached(foot,bend,tip));
                    }
                } else {
                    for twig in limb[if version == 1 {6} else {3}..].as_chunks::<3>().0 {
                        assert!(attached(centre(&twig[..2],1),root,tip));
                    }
                }
            }
            assert_eq!(tips.len(), [19,12,7][version]);
            previous = tips;
        }
    }
}
