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

/// Eight points round `at`, square to the axis `along` (0 across, 1 up).
fn round(at: [f32; 3], r: f32, along: usize) -> [[f32; 3]; 8] {
    std::array::from_fn(|i| {
        let a = i as f64 * std::f64::consts::TAU / 8.0;
        let (u, v) = (r * guns_core::math::cos(a) as f32, r * guns_core::math::sin(a) as f32);
        if along == 0 { [at[0], at[1] + u, at[2] + v] } else { [at[0] + u, at[1], at[2] - v] }
    })
}

/// A bottle or a pipe, closed at both ends, from left to right or from below to above.
fn pipe(s: &mut Solid, from: [f32; 3], to: [f32; 3], r: f32, ink: &super::shape::Ink) {
    let along = if (to[0] - from[0]).abs() > (to[1] - from[1]).abs() { 0 } else { 1 };
    let (a, b) = (round(from, r, along), round(to, r, along));
    s.band(&a, &b, ink);
    let middle = [0, 1, 2].map(|i| (from[i] + to[i]) * 0.5);
    s.face(&a, middle, ink);
    s.face(&b, middle, ink);
}

/// What he sits on for a second and a half, seen from behind and above: a bucket between two long pipes, the rocket
/// across under it, the parachute's box behind his head, and the striped handles.
pub(super) fn seat() -> Made {
    let far = {
        let mut s = Solid::at([0.0, -0.36, 0.0]);
        let grey = ink([0.10, 0.105, 0.11], Stuff::Paint);
        s.block([-0.33, 0.30, -0.32], [0.33, 0.56, 0.28], &grey);
        s.block([-0.27, 0.56, -0.38], [0.27, 1.55, -0.22], &grey);
        s.block([-0.20, 1.55, -0.42], [0.20, 1.86, -0.16], &ink([0.05, 0.052, 0.055], Stuff::Paint));
        s
    };
    let mut s = Solid::at([0.0, -0.36, 0.0]);
    let frame = ink([0.13, 0.135, 0.14], Stuff::Paint);
    let black = ink([0.03, 0.031, 0.033], Stuff::Paint);
    let metal = ink([0.38, 0.39, 0.40], Stuff::Enamel);
    let cushion = ink([0.065, 0.068, 0.036], Stuff::Dull);
    let strap = ink([0.30, 0.26, 0.17], Stuff::Dull);
    let (yellow, red, white) = (ink([0.82, 0.50, 0.015], Stuff::Paint), ink([0.55, 0.025, 0.015], Stuff::Paint), ink([0.70; 3], Stuff::Paint));
    // The bucket: a floor, two cheeks that are higher at the back, and the cushion in it.
    s.block([-0.30, 0.34, -0.30], [0.30, 0.40, 0.29], &frame);
    for side in [-1.0_f32, 1.0] {
        let [inner, outer] = [0.30 * side, 0.335 * side];
        let cheek = [[0.30, 0.30], [0.30, 0.52], [0.10, 0.60], [-0.16, 0.66], [-0.30, 0.70], [-0.30, 0.30]];
        for x in [inner, outer] {
            s.face(&cheek.map(|[z, y]| [x, y, z]), [0.5 * (inner + outer), 0.45, 0.0], &frame);
        }
        for pair in cheek.windows(2) {
            let [[z, y], [z2, y2]] = [pair[0], pair[1]];
            s.face(&[[inner, y, z], [outer, y, z], [outer, y2, z2], [inner, y2, z2]], [0.5 * (inner + outer), 0.45, 0.0], &frame);
        }
        // The pipes the seat rides up the cockpit on, with their feet and their caps.
        pipe(&mut s, [0.215 * side, 0.20, -0.365], [0.215 * side, 1.70, -0.365], 0.036, &metal);
        pipe(&mut s, [0.215 * side, 0.16, -0.365], [0.215 * side, 0.24, -0.365], 0.046, &black);
        pipe(&mut s, [0.215 * side, 1.66, -0.365], [0.215 * side, 1.73, -0.365], 0.045, &black);
        // The belts over the shoulders, from the box behind the head down to the hips.
        s.limb([0.10 * side, 1.56, -0.17], [0.13 * side, 1.18, -0.165], [0.022, 0.022], &strap);
        s.limb([0.13 * side, 1.18, -0.165], [0.24 * side, 0.60, -0.14], [0.022, 0.022], &strap);
    }
    s.block([-0.27, 0.40, -0.17], [0.27, 0.51, 0.27], &cushion);
    // The back, its ribs between the pipes, and two pads.
    s.block([-0.255, 0.52, -0.31], [0.255, 1.56, -0.265], &frame);
    for y in [0.62, 0.98, 1.34] { s.block([-0.20, y, -0.375], [0.20, y + 0.07, -0.31], &black); }
    s.block([-0.23, 0.56, -0.265], [0.23, 0.98, -0.19], &cushion);
    s.block([-0.21, 1.02, -0.265], [0.21, 1.50, -0.20], &cushion);
    // The box of the parachute behind his head: bevelled, with a pad at the front and a label at the back.
    s.slab(&[[-0.15, 1.55, 0.17], [-0.15, 1.80, 0.165], [-0.22, 1.89, 0.15], [-0.37, 1.90, 0.16], [-0.43, 1.82, 0.19], [-0.44, 1.60, 0.20], [-0.40, 1.53, 0.19]], &black, &black);
    s.block([-0.12, 1.60, -0.155], [0.12, 1.78, -0.105], &cushion);
    s.block([-0.11, 1.66, -0.4455], [0.11, 1.77, -0.434], &red);
    s.block([-0.09, 1.70, -0.449], [0.09, 1.73, -0.445], &white);
    // The small parachute that steadies it, in its gun on the right, and his oxygen on the left.
    pipe(&mut s, [0.30, 0.98, -0.345], [0.30, 1.58, -0.345], 0.043, &white);
    pipe(&mut s, [0.30, 1.56, -0.345], [0.30, 1.64, -0.345], 0.049, &red);
    pipe(&mut s, [-0.295, 0.78, -0.345], [-0.295, 1.12, -0.345], 0.046, &ink([0.035, 0.20, 0.075], Stuff::Enamel));
    pipe(&mut s, [-0.295, 1.12, -0.345], [-0.295, 1.17, -0.345], 0.02, &metal);
    // The rocket.
    pipe(&mut s, [-0.31, 0.255, -0.06], [0.31, 0.255, -0.06], 0.045, &black);
    pipe(&mut s, [-0.27, 0.255, -0.06], [0.27, 0.255, -0.06], 0.07, &metal);
    // The handle between the knees and the one at each hip, striped.
    let loop_ = [[-0.07, 0.52, 0.285], [-0.075, 0.62, 0.30], [-0.035, 0.67, 0.305], [0.035, 0.67, 0.305], [0.075, 0.62, 0.30], [0.07, 0.52, 0.285]];
    for (i, pair) in loop_.windows(2).enumerate() {
        s.limb(pair[0], pair[1], [0.014, 0.014], if i % 2 == 0 { &yellow } else { &black });
    }
    for side in [-1.0_f32, 1.0] {
        for i in 0..4 {
            let z = -0.12 + 0.07 * i as f32;
            s.limb([0.32 * side, 0.69 - 0.02 * i as f32, z], [0.32 * side, 0.67 - 0.02 * i as f32, z + 0.07], [0.016, 0.016], if i % 2 == 0 { &yellow } else { &black });
        }
    }
    (s, far, [[0.0; 6]; 2])
}
