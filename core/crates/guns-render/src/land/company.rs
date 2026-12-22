//! Small models made of a few balls and sticks, for company on the ground: a sheep, and a plane spotter
//! with a long lens. They stand in until the scenery file has better.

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

pub fn add(kit: &mut Kit) {
    for (name, make) in [("sheep", sheep as fn(&mut Making<'_>)), ("spotter", spotter)] {
        if kit.find(name).is_err() {
            let first = kit.indices.len() as u32;
            make(&mut Making { kit });
            let span = (first, kit.indices.len() as u32 - first);
            kit.file(name, span);
        }
    }
}
