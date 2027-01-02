//! Firefighting quadcopters: a 1.1 m industrial airframe with four shrouded rotors, brushed motors,
//! dual optical/thermal chin gimbal, cold-weather battery pack, glowing status lamp ring, a cloth
//! water bag that visibly bulges when full and hangs flat when empty, and a smooth light hose segment.
//!
//! All shapes are centered on the drone's balance point (`y = 0`), with landing skids at `y = -0.34`
//! (clearing the slung 20 L water bag cleanly on a roof) and four motor hubs at `(±0.27, 0.055, ±0.27)`.

use core::f32::consts::TAU;

use super::shape::{Ink, Solid, Stuff, ink, own};

/// Where each motor sits relative to the drone's middle, metres: front-left, front-right, back-left, back-right.
pub const HUBS: [[f32; 3]; 4] = [
    [-0.27, 0.055, 0.27],
    [0.27, 0.055, 0.27],
    [-0.27, 0.055, -0.27],
    [0.27, 0.055, -0.27],
];

const CARBON: Ink = ink([0.030, 0.033, 0.038], Stuff::Dull);
const FRAME: Ink = ink([0.080, 0.085, 0.094], Stuff::Paint);
const SHELL: Ink = own(1.0, Stuff::Paint);
const WHITE: Ink = ink([0.82, 0.82, 0.80], Stuff::Paint);
const METAL: Ink = ink([0.46, 0.48, 0.50], Stuff::Brushed);
const COPPER: Ink = ink([0.56, 0.23, 0.06], Stuff::Brushed);
const YELLOW: Ink = ink([0.82, 0.52, 0.02], Stuff::Dull);
const LENS: Ink = ink([0.014, 0.020, 0.030], Stuff::Glass);
const THERMAL_LENS: Ink = ink([0.12, 0.06, 0.16], Stuff::Glass);
// Rugged waterproof firefighting canvas: deep charcoal-slate cloth with a crisp hi-vis orange strap band.
const CANVAS: Ink = ink([0.055, 0.095, 0.145], Stuff::Dull);
const CANVAS_BAND: Ink = ink([0.86, 0.34, 0.02], Stuff::Dull);
const CANVAS_DARK: Ink = ink([0.032, 0.056, 0.092], Stuff::Dull);
const WEBBING: Ink = ink([0.035, 0.036, 0.040], Stuff::Dull);
const LAMP_RING: Ink = own(1.0, Stuff::Tube);
const HOSE: Ink = own(1.0, Stuff::Dull);

/// The 1.1 m firefighting quadcopter airframe: sculpted body, battery pack, four arms, motors,
/// protective rings, dual-lens thermal/optical gimbal, and tall wide landing skids.
pub fn airframe(near: bool) -> Solid {
    let mut s = Solid::default();
    // Central structural fuselage: dark carbon lower deck + role-tinted upper cowling.
    s.slab(
        &[
            [-0.17, -0.042, 0.11],
            [-0.19, 0.016, 0.14],
            [-0.13, 0.068, 0.12],
            [0.13, 0.068, 0.12],
            [0.19, 0.016, 0.14],
            [0.17, -0.042, 0.11],
        ],
        &SHELL,
        &CARBON,
    );
    // White hi-vis stripe plate on top and protective belly keel underneath.
    s.block([-0.085, 0.065, -0.10], [0.085, 0.080, 0.11], &WHITE);
    s.block([-0.10, -0.064, -0.13], [0.10, -0.040, 0.14], &CARBON);
    // Quick-release belly mount / manifold collar for the water bag or hose nozzle.
    s.block([-0.048, -0.096, -0.048], [0.048, -0.060, 0.048], &METAL);

    // Cold-weather insulated battery pack strapped on top of the canopy.
    s.block([-0.078, 0.078, -0.105], [0.078, 0.150, 0.085], &FRAME);
    s.block([-0.083, 0.077, -0.048], [0.083, 0.155, -0.018], &YELLOW);
    if near {
        s.block([-0.083, 0.077, 0.020], [0.083, 0.155, 0.048], &YELLOW);
    }

    // Dual optical + thermal camera gimbal slung under the nose.
    s.block([-0.052, -0.098, 0.145], [0.052, -0.025, 0.222], &CARBON);
    s.block([-0.038, -0.084, 0.217], [-0.005, -0.042, 0.240], &LENS);
    s.block([0.005, -0.088, 0.217], [0.042, -0.040, 0.245], &THERMAL_LENS);

    // Wide sturdy carbon landing skids at y = -0.34 so the full 20 L bag clears the roof cleanly.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.27;
        s.block([x - 0.015, -0.340, -0.27], [x + 0.015, -0.312, 0.27], &CARBON);
        for z in [-0.14f32, 0.14] {
            s.limb([side * 0.10, -0.046, z * 0.85], [x, -0.322, z], [0.013, 0.012], &CARBON);
        }
    }

    // Four arms, motor cans, copper stators, and circular prop-guard rings.
    let ring_sides: usize = if near { 10 } else { 6 };
    for [mx, _, mz] in HUBS {
        let sx = mx.signum();
        let sz = mz.signum();
        // Main tapered carbon arm from central deck to motor mount.
        s.limb([sx * 0.10, -0.005, sz * 0.10], [mx, 0.018, mz], [0.023, 0.018], &CARBON);
        // Brushed brushless motor can + copper winding band.
        s.limb([mx, -0.006, mz], [mx, 0.045, mz], [0.036, 0.036], &METAL);
        if near {
            s.limb([mx, 0.008, mz], [mx, 0.029, mz], [0.038, 0.038], &COPPER);
        }
        // Shrouded prop-guard ring (outer radius 0.175 m -> 1.11 m total diagonal span).
        let rim = |k: usize, r: f32, y: f32| {
            let (sn, cs) = (k as f32 / ring_sides as f32 * TAU).sin_cos();
            [mx + r * sn, y, mz + r * cs]
        };
        for k in 0..ring_sides {
            let (a, b) = (k, k + 1);
            s.face(
                &[rim(a, 0.175, -0.010), rim(b, 0.175, -0.010), rim(b, 0.175, 0.056), rim(a, 0.175, 0.056)],
                [mx, 0.02, mz],
                &CARBON,
            );
            s.face(
                &[rim(a, 0.156, 0.058), rim(b, 0.156, 0.058), rim(b, 0.176, 0.054), rim(a, 0.176, 0.054)],
                [mx, -1.0, mz],
                &SHELL,
            );
        }
        if near {
            s.limb([mx, 0.004, mz], [mx + sx * 0.122, 0.004, mz + sz * 0.122], [0.009, 0.008], &FRAME);
        }
    }
    s
}

/// One twin-blade carbon propeller for a fire drone. Placed at each hub in [`HUBS`] and spun every tick.
pub fn blades() -> Solid {
    let mut s = Solid::default();
    let blade = ink([0.045, 0.048, 0.054], Stuff::Paint);
    let tip = ink([0.86, 0.56, 0.04], Stuff::Dull);
    s.limb([0.0, -0.008, 0.0], [0.0, 0.016, 0.0], [0.018, 0.012], &METAL);
    for k in 0..2 {
        let (sn, cs) = (k as f32 * core::f32::consts::PI).sin_cos();
        let at = |r: f32, w: f32, y: f32| [r * sn + w * cs, y, r * cs - w * sn];
        s.sheet(
            &[at(0.016, -0.014, 0.004), at(0.016, 0.014, 0.011), at(0.132, 0.012, 0.009), at(0.132, -0.012, 0.002)],
            &blade,
        );
        s.sheet(
            &[at(0.132, -0.012, 0.002), at(0.132, 0.012, 0.009), at(0.156, 0.009, 0.007), at(0.156, -0.009, 0.002)],
            &tip,
        );
    }
    s
}

/// Glowing battery & warning lamp ring around the drone's waist and arm tips.
/// Driven directly by `Body::tint` (`Stuff::Tube`): cool white when full, warm amber when low,
/// fast blinking bright orange-red when overheating.
pub fn lamp_ring() -> Solid {
    let mut s = Solid::default();
    const SIDES: usize = 8;
    let ring = |k: usize, y: f32| {
        let (sn, cs) = (k as f32 / SIDES as f32 * TAU).sin_cos();
        [0.200 * sn, y, 0.200 * cs]
    };
    for k in 0..SIDES {
        let (a, b) = (k, k + 1);
        s.face(&[ring(a, 0.002), ring(b, 0.002), ring(b, 0.038), ring(a, 0.038)], [0.0, 0.02, 0.0], &LAMP_RING);
    }
    // Four outward-facing arm-tip indicator beacons so battery & heat state read clearly from below and afar.
    for [mx, _, mz] in HUBS {
        let (ox, oz) = (mx + mx.signum() * 0.134, mz + mz.signum() * 0.134);
        s.block([ox - 0.028, 0.004, oz - 0.028], [ox + 0.028, 0.048, oz + 0.028], &LAMP_RING);
    }
    s
}

/// A full 20-litre cloth water bladder slung under the drone's belly by four webbing straps.
/// Tucked cleanly inside the `y = -0.34` skids, bulging low and wide like heavy wet canvas.
pub fn bag_full(near: bool) -> Solid {
    let mut s = Solid::default();
    // Four tensioned suspension webbing straps from belly lugs to the bag's upper corners.
    for (sx, sz) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        s.limb([sx * 0.080, -0.056, sz * 0.080], [sx * 0.135, -0.145, sz * 0.135], [0.011, 0.011], &WEBBING);
    }
    // Top fill collar.
    s.block([-0.052, -0.118, -0.052], [0.052, -0.082, 0.052], &METAL);

    // Plump pillow-like heavy cloth water bladder (sits y = -0.105 .. -0.315, above the -0.34 skids).
    const PROFILE: [(f32, f32); 7] = [
        (-0.105, 0.068),
        (-0.135, 0.155),
        (-0.185, 0.212),
        (-0.235, 0.228),
        (-0.278, 0.200),
        (-0.305, 0.125),
        (-0.316, 0.042),
    ];
    let ring = |y: f32, r: f32, bulge: f32| -> [[f32; 3]; 10] {
        core::array::from_fn(|k| {
            let a = k as f32 / 10.0 * TAU;
            // Four-panel sewn cloth bulge between corner webbing seams.
            let seam = 1.0 + bulge * (4.0 * a).cos();
            [r * seam * a.sin(), y, r * seam * a.cos()]
        })
    };
    if near {
        let rings: Vec<[[f32; 3]; 10]> = PROFILE
            .iter()
            .enumerate()
            .map(|(i, &(y, r))| ring(y, r, if (2..=4).contains(&i) { 0.065 } else { 0.020 }))
            .collect();
        for i in 0..rings.len() - 1 {
            // Rugged slate canvas with one crisp hi-vis orange girth strap band around the bulge.
            let cloth = if i == 2 { &CANVAS_BAND } else if i >= 4 { &CANVAS_DARK } else { &CANVAS };
            s.band(&rings[i], &rings[i + 1], cloth);
        }
    } else {
        let ring6 = |y: f32, r: f32| -> [[f32; 3]; 6] {
            core::array::from_fn(|k| {
                let a = k as f32 / 6.0 * TAU;
                [r * a.sin(), y, r * a.cos()]
            })
        };
        let simple = [(-0.11, 0.07), (-0.18, 0.21), (-0.25, 0.22), (-0.30, 0.14), (-0.316, 0.04)];
        for (i, pair) in simple.windows(2).enumerate() {
            let cloth = if i == 1 { &CANVAS_BAND } else { &CANVAS };
            s.band(&ring6(pair[0].0, pair[0].1), &ring6(pair[1].0, pair[1].1), cloth);
        }
    }
    // Bottom dump-valve cuff.
    s.block([-0.040, -0.334, -0.040], [0.040, -0.312, 0.040], &WEBBING);
    s
}

/// The same cloth bag after releasing its water: flat, narrow, creased pouch hanging limply below the belly.
/// Immediately distinguishable from [`bag_full`] at a glance.
pub fn bag_empty(near: bool) -> Solid {
    let mut s = Solid::default();
    for (sx, sz) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        s.limb([sx * 0.080, -0.056, sz * 0.080], [sx * 0.045, -0.140, sz * 0.032], [0.009, 0.009], &WEBBING);
    }
    s.block([-0.050, -0.118, -0.050], [0.050, -0.082, 0.050], &METAL);

    let flat_ring = |y: f32, rx: f32, rz: f32, sway: f32| -> [[f32; 3]; 8] {
        core::array::from_fn(|k| {
            let a = k as f32 / 8.0 * TAU;
            [rx * a.sin() + sway, y, rz * a.cos()]
        })
    };
    let levels: &[(f32, f32, f32, f32)] = if near {
        &[
            (-0.110, 0.045, 0.050, 0.0),
            (-0.165, 0.022, 0.115, 0.008),
            (-0.225, 0.017, 0.125, -0.010),
            (-0.285, 0.015, 0.095, 0.012),
            (-0.325, 0.012, 0.052, -0.006),
        ]
    } else {
        &[
            (-0.110, 0.045, 0.050, 0.0),
            (-0.225, 0.017, 0.120, 0.0),
            (-0.320, 0.012, 0.052, 0.0),
        ]
    };
    for (i, pair) in levels.windows(2).enumerate() {
        let cloth = if i == 1 { &CANVAS_BAND } else { &CANVAS_DARK };
        s.band(
            &flat_ring(pair[0].0, pair[0].1, pair[0].2, pair[0].3),
            &flat_ring(pair[1].0, pair[1].1, pair[1].2, pair[1].3),
            cloth,
        );
    }
    s
}

/// One smooth cylindrical segment of the 40 m light fire hose, from `z = 0` to `z = 1` with slight overlap.
pub fn hose(near: bool) -> Solid {
    let mut s = Solid::default();
    let r = 0.032f32;
    if near {
        let ring = |z: f32, rad: f32| -> [[f32; 3]; 8] {
            core::array::from_fn(|k| {
                let (sn, cs) = (k as f32 / 8.0 * TAU).sin_cos();
                [rad * sn, rad * cs, z]
            })
        };
        let a = ring(-0.03, r * 0.96);
        let b = ring(0.50, r);
        let c = ring(1.03, r * 0.96);
        s.band(&a, &b, &HOSE);
        s.band(&b, &c, &HOSE);
    } else {
        let ring = |z: f32| -> [[f32; 3]; 5] {
            core::array::from_fn(|k| {
                let (sn, cs) = (k as f32 / 5.0 * TAU).sin_cos();
                [r * sn, r * cs, z]
            })
        };
        s.band(&ring(-0.03), &ring(1.03), &HOSE);
    }
    s
}
