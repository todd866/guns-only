use super::shape::{Solid, Stuff, ink};
use super::aircraft::Made;

pub(super) fn canopy() -> Made {
    let make = |sides: u32| {
        let mut s = Solid::at([0.0, -1.4, 0.0]);
        let cord = ink([0.72; 3], Stuff::Dull);
        for i in 0..sides {
            let rim = |j: u32, radius: f32, height: f32| {
                let a = f64::from(j) * std::f64::consts::TAU / f64::from(sides);
                [radius * guns_core::math::cos(a) as f32, height, radius * guns_core::math::sin(a) as f32]
            };
            let cloth = ink(if i % 4 < 2 { [0.85, 0.13, 0.025] } else { [0.86; 3] }, Stuff::Dull);
            let bottom = rim(i, 2.8, 4.0);
            if i % 2 == 0 {
                s.limb([bottom[0].signum() * 0.22, 1.4, 0.0], bottom, [0.013; 2], &cord);
            }
            // The air bellies each gore out between its two seams, and lifts the hem in the middle of it.
            let across = if sides > 8 { 2 } else { 1 };
            let seam = |r: f32, y: f32, k: u32| {
                let t = k as f32 / across as f32;
                let belly = 4.0 * t * (1.0 - t);
                let (a, b) = (rim(i, r, y), rim(i + 1, r, y));
                let out = 1.0 + 0.055 * belly * (r / 2.8).min(1.0);
                [(a[0] + (b[0] - a[0]) * t) * out, y + if y < 4.1 { 0.16 * belly } else { 0.03 * belly }, (a[2] + (b[2] - a[2]) * t) * out]
            };
            let rows = [(2.8, 4.0), (2.92, 4.45), (2.78, 5.0), (2.36, 5.52), (1.62, 5.93), (0.85, 6.12), (0.22, 6.18)];
            for pair in rows.windows(2) {
                for k in 0..across {
                    let [(r, y), (r2, y2)] = [pair[0], pair[1]];
                    s.sheet(&[seam(r, y, k), seam(r, y, k + 1), seam(r2, y2, k + 1), seam(r2, y2, k)], &cloth);
                }
            }
        }
        s
    };
    (make(24), make(8), [[0.0; 6]; 2])
}

pub(super) fn seat() -> Made {
    let make = || {
        let mut s = Solid::at([0.0, -0.36, 0.0]);
        let dark = ink([0.035; 3], Stuff::Dull);
        s.block([-0.33, 0.36, -0.32], [0.33, 0.56, 0.28], &dark);
        s.block([-0.33, 0.56, -0.35], [0.33, 1.6, -0.22], &dark);
        s.block([-0.23, 1.6, -0.35], [0.23, 1.8, -0.2], &dark);
        s
    };
    (make(), make(), [[0.0; 6]; 2])
}
