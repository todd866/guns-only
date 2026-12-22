//! Small models made of a few balls and sticks, for company on the ground: a sheep, a plane spotter with a
//! long lens, a stretch of fence, and cut hay in a row and out of it. They stand in until the scenery file has
//! better.

use super::kit::{Corner, Kit};

/// What the scenery file calls these; see `MATERIALS` in assets/scenery/pack.py.
const WOOL: i8 = 2;
const METAL: i8 = 6;

type Color = [f32; 3];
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

struct Making<'a> {
    kit: &'a mut Kit,
}

impl Making<'_> {
    /// A ball squashed to `half` along each axis, turned nose down by `dip` radians.
    fn ball(&mut self, at: [f32; 3], half: [f32; 3], dip: f32, color: Color, rough: f32, made_of: i8) {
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

    /// A stick from one place to another.
    fn stick(&mut self, a: [f32; 3], b: [f32; 3], thick: [f32; 2], color: Color, made_of: i8) {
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

pub fn add(kit: &mut Kit) {
    let waving = |m: &mut Making<'_>| standing(m, [0.0, 0.0], ORANGE, CREAM, true);
    type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));
    let all: [Maker<'_>; 11] = [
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
    ];
    for (name, make) in all {
        if kit.find(name).is_err() {
            let first = kit.indices.len() as u32;
            make(&mut Making { kit });
            let span = (first, kit.indices.len() as u32 - first);
            kit.file(name, span);
        }
    }
}
