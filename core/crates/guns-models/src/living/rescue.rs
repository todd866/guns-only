use super::shape::{Solid, Stuff, ink};
use super::aircraft::Made;

/// A round canopy over his shoulders: orange and white cloth between twenty-four seams, a hole at the top, and a line from
/// every seam down to one of two straps.
pub(super) fn canopy() -> Made {
    use guns_core::math::{cos, sin};
    let make = |gores: u32, [across, up]: [u32; 2]| {
        let mut s = Solid::at([0.0, -1.4, 0.0]);
        let cord = ink([0.72; 3], Stuff::Dull);
        for i in 0..gores {
            let at = |x: f64, y: f64| {
                // A flat dome, drawn in a little at the hem. The air bellies every gore out between its seams, and between
                // two lines the hem rides up.
                let rise = -0.45 + 1.95 * y;
                let belly = 4.0 * x * (1.0 - x);
                let r = 2.92 * cos(rise).max(0.0) * (1.0 + 0.05 * belly) + 0.04;
                let around = (f64::from(i) + x) * std::f64::consts::TAU / f64::from(gores);
                let hem = 0.17 * belly * (1.0 - 5.0 * y).max(0.0);
                [(r * cos(around)) as f32, (4.66 + 1.5 * sin(rise) + hem) as f32, (r * sin(around)) as f32]
            };
            if across > 1 || i % 2 == 0 {
                // A strip that faces whoever looks from behind, as everybody does, is enough of a line.
                let (strap, seam) = ([at(0.0, 0.0)[0].signum() * 0.22, 1.4, 0.0], at(0.0, 0.0));
                let [x, y] = [seam[1] - strap[1], strap[0] - seam[0]];
                let side = 0.011 / (x * x + y * y).sqrt();
                let edge = |p: [f32; 3], hand: f32| [p[0] + hand * side * x, p[1] + hand * side * y, p[2]];
                s.sheet(&[edge(strap, -1.0), edge(strap, 1.0), edge(seam, 1.0), edge(seam, -1.0)], &cord);
            }
            // Thin cloth: the sun shines through it, and the far side is seen from within.
            let cloth = ink(if i % 4 < 2 { [0.85, 0.13, 0.025] } else { [0.86; 3] }, Stuff::Feather);
            s.skin([across, up], |x, y| at(f64::from(x) / f64::from(across), f64::from(y) / f64::from(up)), [0.0, 4.2, 0.0], &cloth);
        }
        s
    };
    (make(24, [2, 6]), make(8, [1, 5]), [[0.0; 6]; 2])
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
