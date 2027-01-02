//! The six machines of the weekend drone race: home-made modifications over the
//! existing Kodiak pickup, mountain snowmobile, kart, Jackrabbit buggy, RC Odyssey,
//! plus a brand-new quad bike with bull horns.
//!
//! Wheels, glass and driver eyes stay where each vehicle's physics and cameras expect
//! them. Every shape builds Near (Mac, <= 9,000 tris), Middle (TV, <= 700 tris) and
//! Far (<= 300 tris) meshes from the same silhouette.

use super::shape::{Ink, Joint, Solid, Stuff, cross, ink, own, sub, unit};
use core::f32::consts::TAU;

type P = [f32; 3];

/// Three detail levels: Mac close, TV close, and distant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Near,
    Middle,
    Far,
}

impl Lod {
    pub const fn from_detail(detail: u32) -> Lod {
        if detail > 0 { Lod::Near } else { Lod::Middle }
    }
}

/// Visual body lift for the derby Kodiak pickup on its giant mud tyres (metres).
pub const PICKUP_LIFT: f64 = 0.28;
/// Radius of the giant mud tyres fitted to the derby Kodiak (metres).
pub const PICKUP_WHEEL_RADIUS: f64 = 0.54;

/// Quad bike hard points (metres in chassis frame, origin on ground under CoM).
pub const QUAD_FRONT_AXLE: f64 = 0.66;
pub const QUAD_REAR_AXLE: f64 = -0.64;
pub const QUAD_HALF_TRACK: f64 = 0.49;
pub const QUAD_WHEEL_RADIUS: f64 = 0.31;
pub const QUAD_REACH: f64 = 0.24;
pub const QUAD_MOST_TURN: f64 = 0.58;
pub const QUAD_BARS_AT: [f64; 3] = [0.0, 0.98, 0.34];
pub const QUAD_SEAT_AT: [f64; 3] = [0.0, 0.80, -0.18];
pub const QUAD_EYE_AT: [f64; 3] = [0.0, 1.54, -0.20];

// Shared weathered materials.
const CHROME: Ink = ink([0.78, 0.81, 0.84], Stuff::Brushed);
const GALV: Ink = ink([0.48, 0.50, 0.52], Stuff::Brushed);
const IRON: Ink = ink([0.075, 0.072, 0.068], Stuff::Dull);
const RUBBER: Ink = ink([0.024, 0.024, 0.026], Stuff::Dull);
const TREAD: Ink = ink([0.030, 0.028, 0.026], Stuff::Tread);
const RUST: Ink = ink([0.28, 0.105, 0.036], Stuff::Dull);
const TAPE: Ink = ink([0.52, 0.54, 0.55], Stuff::Paint);
const SALT: Ink = ink([0.55, 0.56, 0.58], Stuff::Dull);
const MUD: Ink = ink([0.13, 0.095, 0.062], Stuff::Mud);
const WHITE: Ink = ink([0.84, 0.84, 0.82], Stuff::Paint);
const ENAMEL_WHITE: Ink = ink([0.88, 0.88, 0.86], Stuff::Enamel);
const SNOW: Ink = ink([0.88, 0.92, 0.96], Stuff::Dull);
const YELLOW: Ink = ink([0.82, 0.52, 0.015], Stuff::Paint);
const ORANGE: Ink = ink([0.85, 0.24, 0.012], Stuff::Paint);
const RED: Ink = ink([0.56, 0.032, 0.018], Stuff::Paint);
const PRIMER_RED: Ink = ink([0.36, 0.085, 0.055], Stuff::Dull);
const BLUE: Ink = ink([0.035, 0.16, 0.48], Stuff::Paint);
const TEAL: Ink = ink([0.045, 0.28, 0.26], Stuff::Paint);
const LIME: Ink = ink([0.32, 0.62, 0.05], Stuff::Paint);
const PLYWOOD: Ink = ink([0.48, 0.33, 0.16], Stuff::Dull);
const SOFA: Ink = ink([0.44, 0.13, 0.065], Stuff::Dull);
const SOFA_DARK: Ink = ink([0.28, 0.075, 0.038], Stuff::Dull);
const HORN: Ink = ink([0.74, 0.67, 0.52], Stuff::Paint);
const HORN_TIP: Ink = ink([0.14, 0.11, 0.08], Stuff::Dull);
const BRASS: Ink = ink([0.68, 0.46, 0.11], Stuff::Brushed);
const LAMP: Ink = ink([0.96, 0.97, 1.0], Stuff::Lamp);
const GLOW_WHITE: Ink = ink([0.95, 0.98, 1.0], Stuff::Tube);
const GLOW_AMBER: Ink = ink([1.0, 0.55, 0.04], Stuff::Tube);
const GLOW_GREEN: Ink = ink([0.12, 0.95, 0.22], Stuff::Tube);
const TAIL: Ink = ink([0.58, 0.014, 0.008], Stuff::TailLamp);
const GLASS: Ink = ink([0.025, 0.042, 0.058], Stuff::Glass);

#[allow(clippy::too_many_arguments)]
pub(super) fn cyl(s: &mut Solid, a: P, b: P, r0: f32, r1: f32, sides: u32, ink: &Ink, cap_a: bool, cap_b: bool) {
    let along = unit(sub(b, a));
    let ref_v = if along[1].abs() < 0.85 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(along, ref_v));
    let v = cross(along, u);
    let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]), 0.5 * (a[2] + b[2])];
    let pt = |c: P, r: f32, k: u32| -> P {
        let (sn, cs) = (k as f32 / sides as f32 * TAU).sin_cos();
        core::array::from_fn(|i| c[i] + r * (u[i] * cs + v[i] * sn))
    };
    s.skin([sides, 1], |k, j| if j == 0 { pt(a, r0, k) } else { pt(b, r1, k) }, mid, ink);
    if cap_a {
        let ring: Vec<P> = (0..sides).map(|k| pt(a, r0, k)).collect();
        s.face(&ring, b, ink);
    }
    if cap_b {
        let ring: Vec<P> = (0..sides).map(|k| pt(b, r1, k)).collect();
        s.face(&ring, a, ink);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sphere(s: &mut Solid, centre: P, rx: f32, ry: f32, rz: f32, segs: u32, rings: u32, ink: &Ink) {
    s.skin(
        [segs, rings],
        |i, j| {
            let az = i as f32 / segs as f32 * TAU;
            // Stay 0.06 rad off the poles so tangent cross-products never degenerate.
            let el = -1.51 + 3.02 * (j as f32 / rings as f32);
            let (sa, ca) = az.sin_cos();
            let (se, ce) = el.sin_cos();
            [centre[0] + rx * ce * ca, centre[1] + ry * se, centre[2] + rz * ce * sa]
        },
        centre,
        ink,
    );
}

/// Seven-segment race digits drawn as thin raised bars on a plane. No letters.
/// `origin` is bottom-left of the digit, `right` points right along the panel, `up` points up, `out` points out.
#[allow(clippy::too_many_arguments)]
pub(super) fn digit(s: &mut Solid, d: u8, origin: P, right: P, up: P, out: P, w: f32, h: f32, thick: f32, ink: &Ink) {
    // Segments: 0=top, 1=top-right, 2=bot-right, 3=bot, 4=bot-left, 5=top-left, 6=mid
    let mask: u8 = match d {
        0 => 0b0111111,
        1 => 0b0000110,
        2 => 0b1011011,
        3 => 0b1001111,
        4 => 0b1100110,
        5 => 0b1101101,
        6 => 0b1111101,
        7 => 0b0000111,
        8 => 0b1111111,
        9 => 0b1101111,
        _ => 0,
    };
    let inside = core::array::from_fn(|k| origin[k] - out[k] * 0.2);
    let mut bar = |u0: f32, v0: f32, u1: f32, v1: f32| {
        let p = |u: f32, v: f32| -> P {
            core::array::from_fn(|k| origin[k] + right[k] * (u * w) + up[k] * (v * h) + out[k] * 0.004)
        };
        s.face(&[p(u0, v0), p(u1, v0), p(u1, v1), p(u0, v1)], inside, ink);
    };
    let t = thick;
    let ht = t * 0.5;
    if mask & (1 << 0) != 0 { bar(0.0, 1.0 - t, 1.0, 1.0); }
    if mask & (1 << 1) != 0 { bar(1.0 - t, 0.5 - ht, 1.0, 1.0); }
    if mask & (1 << 2) != 0 { bar(1.0 - t, 0.0, 1.0, 0.5 + ht); }
    if mask & (1 << 3) != 0 { bar(0.0, 0.0, 1.0, t); }
    if mask & (1 << 4) != 0 { bar(0.0, 0.0, t, 0.5 + ht); }
    if mask & (1 << 5) != 0 { bar(0.0, 0.5 - ht, t, 1.0); }
    if mask & (1 << 6) != 0 { bar(0.0, 0.5 - ht, 1.0, 0.5 + ht); }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn race_number(s: &mut Solid, tens: u8, ones: u8, centre: P, right: P, up: P, out: P, h: f32, plate: &Ink, num: &Ink) {
    let dw = h * 0.52;
    let gap = h * 0.16;
    let pw = dw * 2.0 + gap + h * 0.30;
    let ph = h * 1.24;
    let inside = core::array::from_fn(|k| centre[k] - out[k] * 0.25);
    let corner = |du: f32, dv: f32| -> P {
        core::array::from_fn(|k| centre[k] + right[k] * du + up[k] * dv + out[k] * 0.002)
    };
    s.face(&[corner(-0.5 * pw, -0.5 * ph), corner(0.5 * pw, -0.5 * ph), corner(0.5 * pw, 0.5 * ph), corner(-0.5 * pw, 0.5 * ph)], inside, plate);
    let o1: P = core::array::from_fn(|k| centre[k] - right[k] * (dw + 0.5 * gap) - up[k] * (0.5 * h));
    let o2: P = core::array::from_fn(|k| centre[k] + right[k] * (0.5 * gap) - up[k] * (0.5 * h));
    digit(s, tens, o1, right, up, out, dw, h, 0.22, num);
    digit(s, ones, o2, right, up, out, dw, h, 0.22, num);
}

// ---------------------------------------------------------------------------
// A. Lifted Kodiak Pickup Kit + Giant Monster Wheel
// ---------------------------------------------------------------------------

/// Mounted in the Kodiak's chassis frame: under-body lift risers, twin chrome
/// exhaust stacks behind the cab, toothed snow-plough blade out front, a sofa
/// bolted into the bed, worn dirt/salt sills, mismatched red donor door with a
/// dent, duct tape and race number 14.
pub fn pickup_kit(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let pipe_sides = match lod { Lod::Near => 12, Lod::Middle => 6, Lod::Far => 5 };

    // 1. Lift blocks & beefy red suspension risers tucked inboard at the axles (clear of steering).
    if lod != Lod::Far {
        for z in [-1.98_f32, 1.62] {
            for h in [-1.0_f32, 1.0] {
                s.block([h * 0.44 - 0.06, 0.14, z - 0.07], [h * 0.44 + 0.06, 0.36, z + 0.07], &IRON);
                cyl(&mut s, [h * 0.44, 0.15, z], [h * 0.44, 0.42, z], 0.048, 0.048, 6, &RED, false, false);
            }
            s.limb([-0.46, 0.18, z], [0.46, 0.18, z], [0.048, 0.048], &IRON);
        }
    }

    // 2. Two tall chrome exhaust stacks behind the cab (x = +-0.90, z = -0.88).
    for h in [-1.0_f32, 1.0] {
        let x = h * 0.90;
        let z = -0.88;
        if lod == Lod::Far {
            s.limb([x, 0.72, z], [x, 2.50, z], [0.062; 2], &CHROME);
        } else {
            cyl(&mut s, [x, 0.72, z], [x, 2.38, z], 0.062, 0.062, pipe_sides, &CHROME, false, false);
            // Slanted mitre-cut tip with dark soot lip.
            cyl(&mut s, [x, 2.36, z], [x + h * 0.05, 2.52, z - 0.04], 0.062, 0.058, pipe_sides, &RUBBER, false, true);
            // Clamping bracket to cab guard & lower elbow into chassis.
            s.limb([x, 1.64, z], [h * 0.68, 1.64, -0.81], [0.022; 2], &IRON);
            if lod == Lod::Near {
                // Perforated heat shield sleeve along mid-stack.
                cyl(&mut s, [x, 1.06, z], [x, 1.88, z], 0.076, 0.076, 10, &GALV, true, true);
            }
        }
    }

    // 3. Heavy front snow-plough blade with painted monster teeth (z = 2.96..3.32, y = 0.14..0.90).
    // Push frame stays ahead of z = 2.50 so front tyres clear at full lock.
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.44, 0.34, 2.52], [h * 0.68, 0.30, 3.00], [0.042; 2], &IRON);
        if lod != Lod::Far {
            s.limb([h * 0.44, 0.56, 2.58], [h * 0.68, 0.68, 3.02], [0.032; 2], &IRON);
        }
    }
    if lod == Lod::Far {
        s.block([-1.24, 0.14, 3.06], [1.24, 0.90, 3.28], &YELLOW);
        s.face(&[[-1.12, 0.24, 3.29], [1.12, 0.24, 3.29], [1.12, 0.54, 3.29], [-1.12, 0.54, 3.29]], [0.0, 0.40, 2.50], &WHITE);
    } else {
        s.limb([-0.74, 0.32, 2.98], [0.74, 0.32, 2.98], [0.038; 2], &IRON);
        let blade_segs = if lod == Lod::Near { 10 } else { 6 };
        let blade_rows = if lod == Lod::Near { 4 } else { 2 };
        let blade_pt = |i: u32, j: u32, thick: f32| -> P {
            let u = i as f32 / blade_segs as f32 * 2.0 - 1.0;
            let t = j as f32 / blade_rows as f32;
            let x = u * 1.24;
            let y = 0.14 + t * 0.76;
            // Slight V-sweep and concave snow scoop curl, with a dented crease on the right wing.
            let dent = if (0.45..0.80).contains(&u) && (0.25..0.75).contains(&t) { -0.045 } else { 0.0 };
            let z = 3.24 - 0.14 * u * u + 0.13 * (2.0 * t - 1.0) * (2.0 * t - 1.0) + thick + dent;
            [x, y, z]
        };
        s.skin([blade_segs, blade_rows], |i, j| blade_pt(i, j, 0.03), [0.0, 0.50, 2.60], &YELLOW);
        s.skin([blade_segs, blade_rows], |i, j| blade_pt(i, j, -0.025), [0.0, 0.50, 3.80], &RUST);
        // Worn steel cutting edge at bottom.
        s.block([-1.24, 0.11, 3.12], [1.24, 0.17, 3.22], &GALV);
        // Dark mouth band & bold jagged white teeth across the front of the blade.
        let teeth = if lod == Lod::Near { 9 } else { 7 };
        for k in 0..teeth {
            let u0 = -0.88 + 1.76 * k as f32 / teeth as f32;
            let u1 = -0.88 + 1.76 * (k + 1) as f32 / teeth as f32;
            let um = 0.5 * (u0 + u1);
            let z_at = |u: f32, y: f32| {
                let t = (y - 0.14) / 0.76;
                3.285 - 0.14 * u * u + 0.13 * (2.0 * t - 1.0) * (2.0 * t - 1.0)
            };
            // Dark red mouth backing.
            let p0 = [u0 * 1.24, 0.22, z_at(u0, 0.22)];
            let p1 = [u1 * 1.24, 0.22, z_at(u1, 0.22)];
            let p2 = [u1 * 1.24, 0.56, z_at(u1, 0.56)];
            let p3 = [u0 * 1.24, 0.56, z_at(u0, 0.56)];
            s.face(&[p0, p1, p2, p3], [0.0, 0.40, 2.50], &SOFA_DARK);
            // Upper white fang pointing down.
            let f0 = [u0 * 1.22, 0.54, z_at(u0, 0.54) + 0.012];
            let f1 = [u1 * 1.22, 0.54, z_at(u1, 0.54) + 0.012];
            let tip = [um * 1.22, 0.28, z_at(um, 0.28) + 0.016];
            s.face(&[f0, f1, tip], [0.0, 0.40, 2.50], &WHITE);
        }
        // Side marker sticks on outer blade tips (low, well below sightline).
        for h in [-1.0_f32, 1.0] {
            s.limb([h * 1.22, 0.88, 3.22], [h * 1.26, 1.06, 3.22], [0.014; 2], &ORANGE);
        }
    }

    // 4. Old living-room sofa bolted into the pickup bed (x = -0.78..0.78, z = -2.84..-1.68, y = 0.71..1.52).
    if lod == Lod::Far {
        s.block([-0.78, 0.73, -2.84], [0.78, 1.12, -1.72], &SOFA);
        s.block([-0.78, 1.10, -2.84], [0.78, 1.50, -2.48], &SOFA);
    } else {
        s.block([-0.74, 0.73, -2.76], [0.74, 0.89, -1.78], &SOFA_DARK);
        for (x, z) in [(-0.68, -2.70), (0.68, -2.70), (-0.68, -1.84), (0.68, -1.84)] {
            s.block([x - 0.04, 0.70, z - 0.04], [x + 0.04, 0.74, z + 0.04], &GALV);
        }
        for i in -1..=1 {
            let cx = i as f32 * 0.41;
            let shade = if i == 0 { SOFA } else { ink([0.48, 0.15, 0.072], Stuff::Dull) };
            // Rounded plump seat cushion
            s.block([cx - 0.195, 0.89, -2.52], [cx + 0.195, 1.06, -1.73], &shade);
            // Gently reclined sculpted backrest cushion (tapered slab so it never looks like a cube!)
            s.shift = [cx, 0.0, 0.0];
            s.slab(
                &[
                    [-2.78, 1.02, 0.195],
                    [-2.85, 1.38, 0.190],
                    [-2.79, 1.50, 0.180],
                    [-2.62, 1.52, 0.180],
                    [-2.52, 1.38, 0.192],
                    [-2.48, 1.04, 0.195],
                ],
                &shade,
                &SOFA_DARK,
            );
            s.shift = [0.0; 3];
        }
        if lod == Lod::Near {
            // Tufted cushion buttons across backrest.
            for i in -1..=1 {
                let cx = i as f32 * 0.41;
                s.block([cx - 0.022, 1.26, -2.52], [cx + 0.022, 1.30, -2.49], &SOFA_DARK);
            }
        }
        // Rolled armrests on left and right, with flush silver duct tape patching the left arm.
        for h in [-1.0_f32, 1.0] {
            s.block([h * 0.69 - 0.10, 0.84, -2.76], [h * 0.69 + 0.10, 1.18, -1.76], &SOFA_DARK);
            cyl(&mut s, [h * 0.70, 1.18, -2.76], [h * 0.70, 1.18, -1.76], 0.102, 0.102, if lod == Lod::Near { 10 } else { 6 }, &SOFA, true, true);
        }
        cyl(&mut s, [-0.70, 1.18, -2.28], [-0.70, 1.18, -2.06], 0.107, 0.107, if lod == Lod::Near { 10 } else { 6 }, &TAPE, false, false);

        // 4b. Calm passenger sitting on the right-centre sofa cushion, unbothered and reading a newspaper!
        // Boots rest on the pickup bed floor (y = 0.73), thighs on the cushion (y = 1.06), head & paper visible over cab.
        let px = 0.22_f32;
        let coat = TEAL;
        let skin = ink([0.54, 0.34, 0.23], Stuff::Dull);
        let paper = ink([0.86, 0.83, 0.76], Stuff::Dull);
        let print_bar = ink([0.18, 0.18, 0.20], Stuff::Dull);
        // Cosy winter parka torso, warm scarf, head & pom-pom beanie.
        s.block([px - 0.19, 1.08, -2.44], [px + 0.19, 1.56, -2.14], &coat);
        if lod == Lod::Near {
            for h in [-1.0_f32, 1.0] {
                let lx = px + h * 0.10;
                s.limb([lx, 1.12, -2.36], [lx, 1.10, -1.76], [0.068, 0.060], &BLUE);
                s.limb([lx, 1.10, -1.76], [lx, 0.75, -1.68], [0.058, 0.054], &RUBBER);
                s.limb([px + h * 0.20, 1.48, -2.26], [px + h * 0.22, 1.44, -1.92], [0.055, 0.048], &coat);
            }
            s.block([px - 0.13, 1.54, -2.40], [px + 0.13, 1.62, -2.16], &ORANGE);
            sphere(&mut s, [px, 1.72, -2.26], 0.105, 0.115, 0.110, 8, 4, &skin);
            sphere(&mut s, [px, 1.81, -2.28], 0.114, 0.085, 0.116, 8, 3, &RED);
            sphere(&mut s, [px, 1.90, -2.29], 0.036, 0.036, 0.036, 5, 3, &WHITE);
        } else {
            s.block([px - 0.10, 1.60, -2.36], [px + 0.10, 1.79, -2.16], &skin);
            s.block([px - 0.11, 1.77, -2.37], [px + 0.11, 1.88, -2.15], &RED);
        }
        // Open folded cream newspaper (two angled pages + dark horizontal print bars, zero words).
        s.face(
            &[
                [px - 0.24, 1.34, -1.94],
                [px, 1.34, -1.86],
                [px, 1.66, -1.82],
                [px - 0.24, 1.66, -1.90],
            ],
            [px, 1.45, -2.40],
            &paper,
        );
        s.face(
            &[
                [px, 1.34, -1.86],
                [px + 0.24, 1.34, -1.94],
                [px + 0.24, 1.66, -1.90],
                [px, 1.66, -1.82],
            ],
            [px, 1.45, -2.40],
            &paper,
        );
        // Back face of newspaper so it reads clearly from behind the truck too!
        s.face(
            &[
                [px - 0.24, 1.34, -1.95],
                [px + 0.24, 1.34, -1.95],
                [px + 0.24, 1.66, -1.91],
                [px - 0.24, 1.66, -1.91],
            ],
            [px, 1.45, -1.40],
            &paper,
        );
        if lod == Lod::Near {
            for row in 0..3 {
                let y0 = 1.40 + row as f32 * 0.08;
                s.block([px - 0.18, y0, -1.96], [px - 0.04, y0 + 0.025, -1.94], &print_bar);
                s.block([px + 0.04, y0, -1.96], [px + 0.18, y0 + 0.025, -1.94], &print_bar);
            }
        }
    }

    // 5. Worn paint: mismatched primer-red donor right door with a dent, dirt/salt lower sills,
    // duct tape over cracked headlight corner, and race number 14 on both doors.
    if lod != Lod::Far {
        // Right donor door panel in primer red with an indented crease dent.
        let door = |i: u32, j: u32| -> P {
            let z = -0.68 + 1.54 * (i as f32 / 4.0);
            let y = 0.50 + 0.60 * (j as f32 / 3.0);
            let dent = if i == 2 && (j == 1 || j == 2) { -0.028 } else { 0.0 };
            [0.992 + dent, y, z]
        };
        s.skin([4, 3], door, [0.0, 0.80, 0.10], &PRIMER_RED);
        // Dirt & road salt splash bands along lower cab sills and rear quarter panels.
        for h in [-1.0_f32, 1.0] {
            let x = h * 0.996;
            s.face(&[[x, 0.40, -0.68], [x, 0.40, 0.94], [x, 0.54, 0.94], [x, 0.54, -0.68]], [0.0, 0.47, 0.10], &MUD);
            s.face(&[[x, 0.54, -0.68], [x, 0.54, 0.94], [x, 0.62, 0.94], [x, 0.62, -0.68]], [0.0, 0.58, 0.10], &SALT);
            s.face(&[[x, 0.48, -3.02], [x, 0.48, -2.58], [x, 0.62, -2.58], [x, 0.62, -3.02]], [0.0, 0.55, -2.8], &MUD);
        }
        // Silver duct tape X across the left headlamp corner.
        s.face(&[[-0.86, 0.72, 2.66], [-0.56, 0.76, 2.66], [-0.56, 0.82, 2.66], [-0.86, 0.78, 2.66]], [0.0, 0.78, 2.0], &TAPE);
        // Race number 14 on both doors.
        race_number(&mut s, 1, 4, [-0.998, 0.82, 0.14], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.30, &WHITE, &RUBBER);
        race_number(&mut s, 1, 4, [0.998, 0.82, 0.14], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.30, &WHITE, &RUBBER);
    }
    s
}

/// Giant mud-bogger wheel of unit radius (scaled to ~0.54 m on the lifted pickup).
pub fn monster_wheel(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides: u32 = match lod { Lod::Near => 24, Lod::Middle => 12, Lod::Far => 8 };
    let rim = |k: u32, r: f32, x: f32| -> P {
        let (sn, cs) = (k as f32 / sides as f32 * TAU).sin_cos();
        [x, cs * r, sn * r]
    };
    let profile = [(0.90, -0.44), (1.0, -0.34), (1.0, 0.34), (0.90, 0.44), (0.54, 0.40)];
    s.moves(Joint::Tyre);
    s.skin([sides, 4], |i, j| { let (r, x) = profile[j as usize]; rim(i, r, x) }, [0.0; 3], &TREAD);
    // Aggressive mud lugs on the tread shoulder.
    let lugs = match lod { Lod::Near => 18, Lod::Middle => 10, Lod::Far => 0 };
    for k in 0..lugs {
        let a = k as f32 / lugs as f32 * TAU;
        let (sn, cs) = a.sin_cos();
        let (sn2, cs2) = (a + 0.14).sin_cos();
        let side = if k % 2 == 0 { 1.0_f32 } else { -1.0 };
        s.limb([side * 0.36, cs * 0.96, sn * 0.96], [-side * 0.08, cs2 * 1.02, sn2 * 1.02], [0.055, 0.055], &TREAD);
    }
    s.moves(Joint::Fixed);
    // Deep-dish rusty steel rim & bright chrome hub.
    s.skin([sides, 1], |i, j| if j == 0 { rim(i, 0.56, 0.40) } else { rim(i, 0.48, 0.24) }, [2.0, 0.0, 0.0], &RUST);
    s.face(&(0..sides).map(|k| rim(k, 0.48, 0.24)).collect::<Vec<_>>(), [0.0; 3], &GALV);
    s.face(&(0..sides).map(|k| rim(k, 0.90, -0.44)).collect::<Vec<_>>(), [0.0; 3], &IRON);
    s.face(&(0..sides).map(|k| rim(k, 0.19, 0.34)).collect::<Vec<_>>(), [0.0; 3], &CHROME);
    if lod == Lod::Near {
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            let (sn, cs) = a.sin_cos();
            s.block([0.24, cs * 0.33 - 0.03, sn * 0.33 - 0.03], [0.30, cs * 0.33 + 0.03, sn * 0.33 + 0.03], &CHROME);
        }
    }
    s
}

// ---------------------------------------------------------------------------
// B. Snowmobile Kit (shark fin, plywood flames, milk crate)
// ---------------------------------------------------------------------------

/// Mounted in `sled.rs` coordinates: tall bolted plywood shark's fin on the rear,
/// home-made jagged plywood flames flanking the nose, slatted milk crate behind the
/// seat with bungee cords and thermos, mismatched scoop, duct tape, race number 07.
pub fn sled_kit(lod: Lod) -> Solid {
    let mut s = Solid::default();

    // 1. Slatted plastic milk crate strapped behind the seat (z = -1.44..-1.04, y = 0.47..0.82, x = +-0.21).
    let crate_blue = BLUE;
    s.block([-0.21, 0.47, -1.44], [0.21, 0.51, -1.04], &crate_blue);
    // Corner posts and top rim.
    for x in [-0.195_f32, 0.195] {
        for z in [-1.425_f32, -1.055] {
            s.block([x - 0.018, 0.50, z - 0.018], [x + 0.018, 0.82, z + 0.018], &crate_blue);
        }
    }
    s.block([-0.215, 0.78, -1.445], [0.215, 0.82, -1.40], &crate_blue);
    s.block([-0.215, 0.78, -1.08], [0.215, 0.82, -1.035], &crate_blue);
    for h in [-1.0_f32, 1.0] {
        let x = h * 0.20;
        s.block([x - 0.016, 0.78, -1.44], [x + 0.016, 0.82, -1.04], &crate_blue);
        if lod != Lod::Far {
            for r in 0..2 {
                let y = 0.57 + r as f32 * 0.11;
                s.block([x - 0.012, y, -1.42], [x + 0.012, y + 0.03, -1.06], &crate_blue);
            }
            // Red bungee straps tying crate down to tunnel.
            s.limb([h * 0.22, 0.44, -1.24], [h * 0.22, 0.83, -1.24], [0.010; 2], &RED);
        }
    }
    if lod != Lod::Far {
        // Horizontal slats on front & back of crate + thermos peeking out.
        for z in [-1.43_f32, -1.05] {
            s.block([-0.20, 0.62, z - 0.012], [0.20, 0.66, z + 0.012], &crate_blue);
        }
        cyl(&mut s, [0.08, 0.52, -1.22], [0.10, 0.90, -1.16], 0.045, 0.042, if lod == Lod::Near { 10 } else { 6 }, &RED, false, true);
        cyl(&mut s, [0.10, 0.88, -1.16], [0.105, 0.94, -1.15], 0.036, 0.036, 6, &CHROME, false, true);
    }

    // 2. Bold plywood shark's fin bolted along the rear spine (z = -1.58..-0.96, y = 0.82..1.46).
    let fin_profile: [(f32, f32); 6] = [
        (-1.00, 0.81),
        (-1.12, 1.12),
        (-1.34, 1.44),
        (-1.56, 1.48),
        (-1.42, 1.16),
        (-1.48, 0.81),
    ];
    let fin_paint = ink([0.22, 0.29, 0.36], Stuff::Paint);
    let half_t = 0.018_f32;
    for h in [-1.0_f32, 1.0] {
        let pts: Vec<P> = fin_profile.iter().map(|&(z, y)| [h * half_t, y, z]).collect();
        s.face(&pts, [0.0, 1.10, -1.30], &fin_paint);
    }
    // Raw plywood thickness edge around the fin.
    for w in fin_profile.windows(2) {
        let [(z0, y0), (z1, y1)] = [w[0], w[1]];
        s.face(&[[-half_t, y0, z0], [half_t, y0, z0], [half_t, y1, z1], [-half_t, y1, z1]], [0.0, 1.05, -1.30], &PLYWOOD);
    }
    // Steel L-brackets bolting the fin to the crate/tunnel.
    for h in [-1.0_f32, 1.0] {
        s.block([h * 0.02, 0.80, -1.38], [h * 0.08, 0.84, -1.08], &GALV);
    }

    // 3. Jagged home-made plywood flames bolted along both flanks of the nose cowl.
    // Positioned at x = +-0.37..+-0.40, y = 0.42..0.76, z = 0.20..1.16 (clear of ski steering).
    for h in [-1.0_f32, 1.0] {
        let x_in = h * 0.35;
        let x_out = h * 0.382;
        let flame: [(f32, f32); 9] = [
            (1.16, 0.48),
            (0.92, 0.64),
            (0.68, 0.72),
            (0.76, 0.60),
            (0.42, 0.76),
            (0.54, 0.56),
            (0.20, 0.62),
            (0.40, 0.42),
            (0.96, 0.40),
        ];
        // Split flame into bright orange-red outer and bright yellow core.
        let pts_out: Vec<P> = flame.iter().map(|&(z, y)| [x_out, y, z]).collect();
        s.face(&pts_out, [0.0, 0.55, 0.70], &ORANGE);
        if lod != Lod::Far {
            let pts_in: Vec<P> = flame.iter().map(|&(z, y)| [x_in, y, z]).collect();
            s.face(&pts_in, [h * 0.8, 0.55, 0.70], &PLYWOOD);
            // Inner bright yellow tongue.
            let inner: [P; 5] = [
                [x_out + h * 0.005, 0.47, 1.08],
                [x_out + h * 0.005, 0.61, 0.82],
                [x_out + h * 0.005, 0.65, 0.56],
                [x_out + h * 0.005, 0.53, 0.44],
                [x_out + h * 0.005, 0.45, 0.86],
            ];
            s.face(&inner, [0.0, 0.55, 0.70], &YELLOW);
            // Raw plywood top bevel.
            for w in flame.windows(2) {
                let [(z0, y0), (z1, y1)] = [w[0], w[1]];
                s.face(&[[x_in, y0, z0], [x_out, y0, z0], [x_out, y1, z1], [x_in, y1, z1]], [h * 0.36, 0.52, 0.70], &PLYWOOD);
            }
        }
    }

    // 4. Worn paint: mismatched teal left vent scoop, duct tape on nose, salt/mud tunnel edges,
    // and bold race number 07 flush on both sides of the shark fin!
    if lod != Lod::Far {
        s.block([-0.37, 0.52, 0.44], [-0.31, 0.68, 0.74], &TEAL);
        s.block([-0.14, 0.62, 1.04], [0.14, 0.66, 1.13], &TAPE);
        for h in [-1.0_f32, 1.0] {
            let x = h * 0.255;
            s.face(&[[x, 0.38, -1.44], [x, 0.38, -0.30], [x, 0.47, -0.30], [x, 0.47, -1.44]], [0.0, 0.42, -0.9], &SALT);
        }
        race_number(&mut s, 0, 7, [-0.022, 1.08, -1.26], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.20, &WHITE, &RUBBER);
        race_number(&mut s, 0, 7, [0.022, 1.08, -1.26], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.20, &WHITE, &RUBBER);
    }
    s
}

// ---------------------------------------------------------------------------
// C. Quad Bike (brand new real ATV with racks, bull horns, handlebars, fat tyres)
// ---------------------------------------------------------------------------

/// Complete ATV body, fenders, saddle, engine, racks, bull horns, worn paint,
/// mismatched blue rear-right fender, dented bumper, duct tape, race number 23.
pub fn quad(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let tube_sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };

    // 1. Central steel frame, belly skid plate, and exposed finned engine + muffler.
    // Narrowed to +-0.18 between the axles so front tyres clear at full steering lock and travel.
    s.block([-0.18, 0.30, -0.78], [0.18, 0.46, 0.74], &IRON);
    s.block([-0.18, 0.27, -0.32], [0.18, 0.32, 0.28], &GALV);
    // Footwells & grippy pegs where the rider's boots sit astride (between the axles).
    for h in [-1.0_f32, 1.0] {
        let (lo, hi) = ((h * 0.18).min(h * 0.42), (h * 0.18).max(h * 0.42));
        s.block([lo, 0.28, -0.22], [hi, 0.32, 0.22], &RUBBER);
        if lod != Lod::Far {
            s.limb([h * 0.20, 0.30, -0.02], [h * 0.42, 0.31, -0.02], [0.022; 2], &GALV);
        }
    }
    // Engine block, cylinder fins & right-side exhaust pipe.
    s.block([-0.17, 0.42, -0.22], [0.17, 0.68, 0.24], &IRON);
    if lod == Lod::Near {
        for i in 0..3 {
            let y = 0.50 + i as f32 * 0.055;
            s.block([-0.19, y, -0.14], [0.19, y + 0.016, 0.14], &GALV);
        }
    }
    if lod != Lod::Far {
        cyl(&mut s, [0.17, 0.52, -0.12], [0.20, 0.56, -0.88], 0.042, 0.048, tube_sides, &RUST, false, true);
    }

    // 2. Suspension A-arms & red coilover shocks (compact inboard struts, omitted in Far).
    if lod != Lod::Far {
        for z in [QUAD_REAR_AXLE as f32, QUAD_FRONT_AXLE as f32] {
            for h in [-1.0_f32, 1.0] {
                s.limb([h * 0.16, 0.35, z], [h * 0.23, 0.33, z], [0.018; 2], &IRON);
                s.limb([h * 0.16, 0.64, z], [h * 0.21, 0.36, z], [0.022; 2], &RED);
            }
        }
    }

    // 3. Sculpted central fuel tank & straddle saddle (y = 0.72..0.88, z = -0.52..0.42).
    let body_ink = own(1.0, Stuff::Clearcoat);
    s.slab(
        &[
            [-0.56, 0.66, 0.21],
            [-0.52, 0.78, 0.19],
            [-0.08, 0.76, 0.17],
            [0.24, 0.88, 0.18],
            [0.54, 0.88, 0.22],
            [0.92, 0.78, 0.24],
            [0.98, 0.62, 0.22],
            [0.86, 0.48, 0.20],
        ],
        &body_ink,
        &body_ink,
    );
    // Black vinyl straddle saddle + silver duct-tape mend on rear left corner.
    s.slab(
        &[
            [-0.50, 0.77, 0.17],
            [-0.46, 0.85, 0.155],
            [-0.06, 0.82, 0.135],
            [0.14, 0.87, 0.14],
            [0.18, 0.80, 0.15],
        ],
        &RUBBER,
        &RUBBER,
    );
    s.block([-0.175, 0.78, -0.44], [-0.08, 0.865, -0.26], &TAPE);

    // 4. Sculpted angled utility mudguards over all four wheels (high enough for full travel y >= 0.74).
    // Rear-right fender is a mismatched bright-blue donor panel!
    for h in [-1.0_f32, 1.0] {
        let cx = h * 0.38;
        let hw = 0.18;
        // Front sloped mudguard arch
        s.shift = [cx, 0.0, 0.0];
        s.slab(&[[0.26, 0.68, hw], [0.38, 0.80, hw], [0.88, 0.82, hw], [0.98, 0.74, hw], [0.94, 0.70, hw], [0.34, 0.68, hw]], &body_ink, &body_ink);
        // Rear sloped mudguard arch (mismatched BLUE donor on right side!)
        let rear_ink = if h > 0.0 { &BLUE } else { &body_ink };
        s.slab(&[[-0.98, 0.73, hw], [-0.90, 0.81, hw], [-0.36, 0.80, hw], [-0.24, 0.68, hw], [-0.34, 0.68, hw], [-0.94, 0.70, hw]], rear_ink, rear_ink);
        s.shift = [0.0; 3];
        // Dirt & salt splatter along lower fender skirts.
        if lod != Lod::Far {
            let x_out = h * 0.565;
            s.face(&[[x_out, 0.71, -0.92], [x_out, 0.71, -0.34], [x_out, 0.76, -0.34], [x_out, 0.76, -0.92]], [0.0, 0.74, -0.6], &MUD);
            s.face(&[[x_out, 0.72, 0.38], [x_out, 0.72, 0.90], [x_out, 0.77, 0.90], [x_out, 0.77, 0.38]], [0.0, 0.75, 0.6], &SALT);
        }
    }

    // 5. Front & rear welded steel tubular racks + dented front brush bumper + lamps.
    let rack = |s: &mut Solid, z0: f32, z1: f32, y: f32| {
        if lod == Lod::Far {
            s.block([-0.52, y - 0.02, z0], [0.52, y + 0.02, z1], &IRON);
            return;
        }
        s.limb([-0.52, y, z0], [0.52, y, z0], [0.016; 2], &IRON);
        s.limb([-0.52, y, z1], [0.52, y, z1], [0.016; 2], &IRON);
        for x in [-0.52_f32, 0.52] {
            s.limb([x, y, z0], [x, y, z1], [0.016; 2], &IRON);
            if lod == Lod::Near {
                s.limb([x * 0.72, y - 0.08, 0.5 * (z0 + z1)], [x * 0.72, y, 0.5 * (z0 + z1)], [0.014; 2], &IRON);
            }
        }
        if lod == Lod::Near {
            s.limb([-0.20, y, z0], [-0.20, y, z1], [0.012; 2], &IRON);
            s.limb([0.20, y, z0], [0.20, y, z1], [0.012; 2], &IRON);
        }
    };
    rack(&mut s, 0.54, 0.94, 0.89);
    rack(&mut s, -0.96, -0.54, 0.88);
    // Dented front bull-bar bumper (slight bent twist on left side).
    if lod != Lod::Far {
        s.limb([-0.42, 0.56, 1.00], [0.0, 0.58, 1.05], [0.022; 2], &IRON);
        s.limb([0.0, 0.58, 1.05], [0.44, 0.58, 1.03], [0.022; 2], &IRON);
        s.limb([-0.38, 0.72, 0.98], [0.40, 0.74, 1.02], [0.018; 2], &IRON);
    } else {
        s.block([-0.42, 0.54, 0.98], [0.42, 0.62, 1.05], &IRON);
    }
    // Twin round headlamps + tail lamps.
    for h in [-1.0_f32, 1.0] {
        s.block([h * 0.24 - 0.07, 0.67, 0.94], [h * 0.24 + 0.07, 0.78, 0.99], &LAMP);
        s.block([h * 0.26 - 0.07, 0.71, -0.98], [h * 0.26 + 0.07, 0.78, -0.95], &TAIL);
    }

    // 6. Big curved ivory bull horns bolted across the front steel rack!
    // Sits at y = 0.90..1.16, z = 0.86..1.04 — dramatic wide silhouette, below rider's sightline.
    s.block([-0.14, 0.87, 0.86], [0.14, 0.95, 0.96], &RUBBER);
    let horn_segs: usize = match lod { Lod::Near => 6, Lod::Middle => 3, Lod::Far => 2 };
    let horn_pts: [(f32, f32, f32, f32); 7] = [
        (0.06, 0.92, 0.91, 0.044),
        (0.20, 0.91, 0.93, 0.040),
        (0.34, 0.93, 0.96, 0.035),
        (0.47, 0.99, 0.99, 0.029),
        (0.57, 1.07, 0.98, 0.022),
        (0.63, 1.15, 0.94, 0.014),
        (0.65, 1.21, 0.90, 0.006),
    ];
    for h in [-1.0_f32, 1.0] {
        let step = 6 / horn_segs;
        let mut idx = 0usize;
        while idx < 6 {
            let next = (idx + step).min(6);
            let (x0, y0, z0, r0) = horn_pts[idx];
            let (x1, y1, z1, r1) = horn_pts[next];
            let mat = if next >= 5 { &HORN_TIP } else { &HORN };
            if lod == Lod::Far {
                s.limb([h * x0, y0, z0], [h * x1, y1, z1], [r0, r1], mat);
            } else {
                cyl(&mut s, [h * x0, y0, z0], [h * x1, y1, z1], r0, r1, tube_sides, mat, false, next == 6);
            }
            idx = next;
        }
    }

    // 7. Race number 23 on both side fairings (clear of front mudguard lip).
    if lod != Lod::Far {
        race_number(&mut s, 2, 3, [-0.252, 0.61, 0.14], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.16, &WHITE, &RUBBER);
        race_number(&mut s, 2, 3, [0.252, 0.61, 0.14], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.16, &WHITE, &RUBBER);
    }
    s
}

/// Steering stem, handlebars, grips, handguards and small speedo pod for the quad bike.
/// Origin at steering pivot `(0, 0.98, 0.34)`.
pub fn quad_bars(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
    cyl(&mut s, [0.0, -0.22, 0.08], [0.0, 0.04, 0.0], 0.022, 0.020, sides, &IRON, false, true);
    for h in [-1.0_f32, 1.0] {
        cyl(&mut s, [0.0, 0.04, 0.0], [h * 0.24, 0.09, -0.04], 0.016, 0.016, sides, &CHROME, false, false);
        cyl(&mut s, [h * 0.24, 0.09, -0.04], [h * 0.42, 0.085, -0.09], 0.022, 0.022, sides, &RUBBER, true, true);
        if lod != Lod::Far {
            // Bright yellow handguard shields.
            s.block([h * 0.26, 0.05, 0.01], [h * 0.40, 0.14, 0.04], &YELLOW);
            s.limb([h * 0.26, 0.10, -0.04], [h * 0.37, 0.10, 0.00], [0.008; 2], &GALV);
        }
    }
    // Crossbar pad & round speedo pod.
    s.block([-0.10, 0.03, -0.02], [0.10, 0.09, 0.05], &YELLOW);
    if lod != Lod::Far {
        cyl(&mut s, [0.0, 0.08, 0.06], [0.0, 0.11, 0.08], 0.052, 0.052, 8, &RUBBER, true, true);
    }
    s
}

/// Fat balloon ATV tyre of unit radius (scaled to 0.31 m on the quad bike).
pub fn quad_wheel(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides: u32 = match lod { Lod::Near => 20, Lod::Middle => 12, Lod::Far => 8 };
    let rim = |k: u32, r: f32, x: f32| -> P {
        let (sn, cs) = (k as f32 / sides as f32 * TAU).sin_cos();
        [x, cs * r, sn * r]
    };
    let profile = [(0.84, -0.40), (1.0, -0.28), (1.0, 0.28), (0.84, 0.40), (0.48, 0.34)];
    s.moves(Joint::Tyre);
    s.skin([sides, 4], |i, j| { let (r, x) = profile[j as usize]; rim(i, r, x) }, [0.0; 3], &TREAD);
    let lugs = match lod { Lod::Near => 14, Lod::Middle => 8, Lod::Far => 0 };
    for k in 0..lugs {
        let a = k as f32 / lugs as f32 * TAU;
        let (sn, cs) = a.sin_cos();
        let (sn2, cs2) = (a + 0.18).sin_cos();
        let h = if k % 2 == 0 { 1.0_f32 } else { -1.0 };
        s.limb([h * 0.30, cs * 0.96, sn * 0.96], [-h * 0.06, cs2 * 1.03, sn2 * 1.03], [0.055, 0.055], &TREAD);
    }
    s.moves(Joint::Fixed);
    s.face(&(0..sides).map(|k| rim(k, 0.48, 0.30)).collect::<Vec<_>>(), [0.0; 3], &GALV);
    s.face(&(0..sides).map(|k| rim(k, 0.84, -0.40)).collect::<Vec<_>>(), [0.0; 3], &IRON);
    s.face(&(0..sides).map(|k| rim(k, 0.18, 0.34)).collect::<Vec<_>>(), [0.0; 3], &RUBBER);
    s
}

// ---------------------------------------------------------------------------
// D. Kart Kit (plastic garden chair seat + lawnmower engine with pull cord)
// ---------------------------------------------------------------------------

/// Mounted in `driven::kart()` coordinates: white slatted garden chair bolted on
/// as the seat, red push-lawnmower engine behind it with a T-handle pull cord
/// sticking out, mismatched yellow nose patch, dent, duct tape and race number 88.
pub fn kart_kit(lod: Lod) -> Solid {
    let mut s = Solid::default();

    // 1. White moulded-plastic garden chair bolted on as the seat (z = -0.48..0.04, y = 0.21..0.92).
    let chair = ENAMEL_WHITE;
    // Seat pan sitting on top of kart seat base.
    s.block([-0.24, 0.20, -0.42], [0.24, 0.245, 0.03], &chair);
    // High curved backrest frame rising behind the driver's shoulders (clear of driver eye at z = -0.40, y = 0.94).
    for h in [-1.0_f32, 1.0] {
        // Side back uprights leaning gently back from z = -0.41 to z = -0.52.
        s.limb([h * 0.23, 0.23, -0.41], [h * 0.26, 0.90, -0.52], [0.022, 0.020], &chair);
        // Sweeping moulded armrests & front support struts.
        s.limb([h * 0.25, 0.49, -0.45], [h * 0.27, 0.48, -0.02], [0.024, 0.022], &chair);
        s.limb([h * 0.26, 0.23, -0.04], [h * 0.27, 0.48, -0.02], [0.018, 0.018], &chair);
        // Steel U-bolt straps holding chair to kart chassis.
        s.block([h * 0.24 - 0.02, 0.14, -0.34], [h * 0.24 + 0.02, 0.23, -0.26], &GALV);
    }
    // Arched top rail of garden chair backrest.
    s.limb([-0.26, 0.90, -0.52], [0.0, 0.94, -0.53], [0.022; 2], &chair);
    s.limb([0.0, 0.94, -0.53], [0.26, 0.90, -0.52], [0.022; 2], &chair);
    // Vertical fanned backrest slats!
    let slats = match lod { Lod::Near => 5, Lod::Middle => 3, Lod::Far => 2 };
    for i in 0..slats {
        let u = if slats == 1 { 0.0 } else { -1.0 + 2.0 * i as f32 / (slats - 1) as f32 };
        let x0 = u * 0.17;
        let x1 = u * 0.19;
        let arch = 0.03 * (1.0 - u * u);
        s.limb([x0, 0.24, -0.42], [x1, 0.89 + arch, -0.52], [0.018, 0.016], &chair);
    }
    // Duct tape bandage wrapping the left armrest.
    s.block([-0.30, 0.45, -0.26], [-0.23, 0.52, -0.14], &TAPE);

    // 2. Push-lawnmower engine bolted behind the chair (z = -0.84..-0.52, y = 0.24..0.64).
    let cowl_sides = match lod { Lod::Near => 12, Lod::Middle => 8, Lod::Far => 5 };
    s.block([-0.18, 0.24, -0.80], [0.18, 0.40, -0.54], &IRON);
    // Bright red stamped mower top cowl & recoil starter dome.
    cyl(&mut s, [0.0, 0.40, -0.67], [0.0, 0.56, -0.67], 0.185, 0.165, cowl_sides, &RED, true, true);
    cyl(&mut s, [0.0, 0.56, -0.67], [0.0, 0.63, -0.67], 0.105, 0.085, cowl_sides, &RUBBER, false, true);
    // White plastic fuel tank & black cap on left rear of mower engine.
    s.block([-0.22, 0.42, -0.78], [-0.08, 0.54, -0.62], &WHITE);
    if lod != Lod::Far {
        cyl(&mut s, [-0.15, 0.54, -0.70], [-0.15, 0.57, -0.70], 0.026, 0.026, 6, &RUBBER, false, true);
        // Side muffler box & spark-plug boot.
        s.block([0.14, 0.30, -0.74], [0.24, 0.42, -0.60], &RUST);
    }
    // Pull-starter cord sticking out proudly to the right-rear with a big black T-handle!
    s.limb([0.08, 0.59, -0.68], [0.36, 0.74, -0.86], [0.008; 2], &WHITE);
    s.limb([0.32, 0.79, -0.82], [0.42, 0.69, -0.90], [0.020; 2], &RUBBER);

    // 3. Worn paint: mismatched yellow front nose patch, dent in right sidepod, mud/salt, tape, race number 88.
    if lod != Lod::Far {
        s.block([-0.14, 0.34, 0.455], [0.14, 0.515, 0.475], &YELLOW);
        // Duct tape strips holding front nose.
        s.block([-0.26, 0.22, 0.86], [-0.12, 0.26, 0.96], &TAPE);
        // Dirt/salt along lower sidepods and dent crease on right pod.
        for h in [-1.0_f32, 1.0] {
            let x = h * 0.58;
            s.face(&[[x, 0.11, -0.22], [x, 0.11, 0.38], [x, 0.18, 0.38], [x, 0.18, -0.22]], [0.0, 0.14, 0.08], &MUD);
        }
        s.block([0.555, 0.18, 0.04], [0.585, 0.27, 0.20], &RUST);
        race_number(&mut s, 8, 8, [0.0, 0.425, 0.478], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.13, &WHITE, &RUBBER);
    }
    s
}

// ---------------------------------------------------------------------------
// E. Buggy Kit (scaffolding-pipe roll cage + bath tub on roof full of snowballs)
// ---------------------------------------------------------------------------

/// Mounted in `driven::buggy()` coordinates: external galvanised scaffolding-pipe
/// cage with chunky bolted clamps, an old white enamel bath tub strapped on the
/// roof heaped full of snowballs, mismatched orange door panel, dent, tape, race 42.
pub fn buggy_kit(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let pipe_sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };

    // 1. Galvanised scaffolding-pipe roll cage clamped outside the buggy pillars
    // (x = +-0.58..+-0.64 so driver's forward sightline from (-0.36, 1.46, -0.18) stays completely clear).
    let nodes_side = |h: f32| -> [P; 5] {
        [
            [h * 0.64, 1.06, 0.58],
            [h * 0.58, 1.88, 0.10],
            [h * 0.59, 1.90, -0.66],
            [h * 0.56, 1.88, -1.16],
            [h * 0.54, 0.98, -1.60],
        ]
    };
    for h in [-1.0_f32, 1.0] {
        let n = nodes_side(h);
        cyl(&mut s, n[0], n[1], 0.032, 0.032, pipe_sides, &GALV, true, true);
        cyl(&mut s, n[1], n[2], 0.032, 0.032, pipe_sides, &GALV, false, true);
        cyl(&mut s, n[2], n[3], 0.032, 0.032, pipe_sides, &GALV, false, true);
        cyl(&mut s, n[3], n[4], 0.032, 0.032, pipe_sides, &GALV, false, true);
        // Side vertical scaffold upright at B-pillar.
        cyl(&mut s, [h * 0.68, 0.86, -0.68], n[2], 0.032, 0.032, pipe_sides, &GALV, true, false);
        // Chunky dark iron scaffold swivel-coupler clamps at every roof joint!
        if lod != Lod::Far {
            for p in [n[1], n[2], n[3]] {
                s.block([p[0] - 0.055, p[1] - 0.055, p[2] - 0.055], [p[0] + 0.055, p[1] + 0.055, p[2] + 0.055], &IRON);
            }
        }
    }
    // Roof rack scaffold crossbars supporting the bath tub (y = 1.90).
    for z in [0.10_f32, -0.32, -0.74, -1.14] {
        cyl(&mut s, [-0.62, 1.89, z], [0.62, 1.89, z], 0.028, 0.028, pipe_sides, &GALV, true, true);
    }
    // Yellow foam lagging taped onto the front brow scaffold bar.
    s.block([-0.30, 1.855, 0.06], [0.30, 1.93, 0.14], &YELLOW);

    // 2. Old white enamelled bath tub strapped on top of the scaffold cage (y = 1.92..2.44, z = -1.24..0.16).
    let tub_segs: u32 = match lod { Lod::Near => 16, Lod::Middle => 8, Lod::Far => 6 };
    let tub_pt = |i: u32, j: u32| -> P {
        let a = i as f32 / tub_segs as f32 * TAU;
        let (sn, cs) = a.sin_cos();
        let (y, rx, rz) = [
            (1.92, 0.34, 0.56),
            (2.08, 0.40, 0.64),
            (2.36, 0.43, 0.70),
            (2.42, 0.48, 0.74),
            (2.39, 0.39, 0.66),
        ][j as usize];
        [rx * sn, y, -0.54 + rz * cs]
    };
    s.skin([tub_segs, 4], tub_pt, [0.0, 2.18, -0.54], &ENAMEL_WHITE);
    s.face(&(0..tub_segs).map(|i| tub_pt(i, 0)).collect::<Vec<_>>(), [0.0, 2.40, -0.54], &ENAMEL_WHITE);
    if lod != Lod::Far {
        // Flush rust patch painted directly onto the tub flank + brass bath faucet at rear!
        s.face(&[[-0.415, 2.06, -0.22], [-0.415, 2.06, -0.02], [-0.435, 2.28, -0.02], [-0.435, 2.28, -0.22]], [0.0, 2.18, -0.54], &RUST);
        cyl(&mut s, [0.0, 2.40, -1.20], [0.0, 2.60, -1.20], 0.022, 0.020, 6, &BRASS, false, true);
        cyl(&mut s, [0.0, 2.59, -1.20], [0.0, 2.56, -1.06], 0.020, 0.018, 6, &BRASS, false, true);
        for h in [-1.0_f32, 1.0] {
            s.block([h * 0.10 - 0.03, 2.42, -1.23], [h * 0.10 + 0.03, 2.50, -1.17], &CHROME);
            s.limb([h * 0.46, 2.41, -0.18], [h * 0.59, 1.89, -0.18], [0.018; 2], &ORANGE);
            s.limb([h * 0.46, 2.41, -0.88], [h * 0.59, 1.89, -0.88], [0.018; 2], &ORANGE);
        }
    }

    // 3. Mound of round white snowballs heaped high inside the bath tub!
    if lod == Lod::Far {
        s.block([-0.36, 2.34, -0.98], [0.36, 2.62, -0.06], &SNOW);
    } else {
        // Packed snow base inside the tub.
        s.block([-0.36, 2.28, -1.02], [0.36, 2.42, -0.04], &SNOW);
        let balls: &[(P, f32)] = match lod {
            Lod::Near => &[
                ([-0.20, 2.48, -0.22], 0.115),
                ([0.04, 2.50, -0.18], 0.120),
                ([0.23, 2.47, -0.28], 0.105),
                ([-0.22, 2.49, -0.52], 0.120),
                ([0.0, 2.58, -0.48], 0.135),
                ([0.22, 2.49, -0.56], 0.115),
                ([-0.16, 2.48, -0.80], 0.115),
                ([0.08, 2.51, -0.82], 0.120),
                ([-0.04, 2.66, -0.64], 0.110),
                ([0.14, 2.62, -0.38], 0.105),
            ],
            Lod::Middle => &[
                ([-0.18, 2.49, -0.26], 0.13),
                ([0.16, 2.49, -0.26], 0.13),
                ([0.0, 2.61, -0.52], 0.15),
                ([0.0, 2.49, -0.80], 0.135),
            ],
            Lod::Far => &[],
        };
        let (sb_s, sb_r) = if lod == Lod::Near { (8, 5) } else { (5, 3) };
        for &(c, r) in balls {
            sphere(&mut s, c, r, r * 0.94, r, sb_s, sb_r, &SNOW);
        }
    }

    // 4. Worn paint: mismatched bright-orange left flank door panel, dent on right sidepod,
    // mud/salt rockers, silver tape over roof lamp, race number 42.
    if lod != Lod::Far {
        s.block([-0.805, 0.56, -0.64], [-0.77, 0.84, 0.34], &ORANGE);
        s.block([0.77, 0.54, -0.20], [0.80, 0.74, 0.22], &RUST);
        for h in [-1.0_f32, 1.0] {
            let x = h * 0.802;
            s.face(&[[x, 0.42, -0.72], [x, 0.42, 0.54], [x, 0.54, 0.54], [x, 0.54, -0.72]], [0.0, 0.48, -0.10], &MUD);
        }
        s.block([0.24, 1.86, 0.08], [0.38, 1.91, 0.15], &TAPE);
        race_number(&mut s, 4, 2, [-0.808, 0.70, -0.14], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.20, &WHITE, &RUBBER);
        race_number(&mut s, 4, 2, [0.808, 0.70, -0.14], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.20, &WHITE, &RUBBER);
    }
    s
}

// ---------------------------------------------------------------------------
// F. Radio-Controlled Car Kit (whip flag, toy driver figure, over-bright lights)
//    + Handheld RC Transmitter for the owner on the barn roof
// ---------------------------------------------------------------------------

/// Mounted in `odyssey.rs` coordinates (true size ~0.9 m long): tall 1.9 m whip
/// aerial with hi-vis pennant flag, cheerful plastic toy driver holding a tiny
/// wheel, ridiculously bright oversized front LED bar & roof spots, duct tape, race 01.
pub fn rc_kit(lod: Lod) -> Solid {
    let mut s = Solid::default();

    // 1. Long whip aerial with bright hi-vis orange/white pennant flag so the tiny car can be seen!
    // Flexes slightly aft from rear wing deck (z = -0.34, y = 0.34) up to y = 1.92.
    let whip_pts: [P; 5] = [
        [0.03, 0.34, -0.34],
        [0.03, 0.76, -0.36],
        [0.03, 1.20, -0.40],
        [0.03, 1.58, -0.46],
        [0.03, 1.92, -0.54],
    ];
    for w in whip_pts.windows(2) {
        s.limb(w[0], w[1], [0.008, 0.006], &RUBBER);
    }
    // Bright pennant flag at top of whip (two-sided, orange with white race stripe — no country flag!).
    let f_top = [0.03, 1.91, -0.54];
    let f_bot = [0.03, 1.56, -0.46];
    let f_mid = [0.03, 1.72, -0.78];
    let f_tip = [0.03, 1.74, -1.04];
    for side in [-1.0_f32, 1.0] {
        let inside = [0.03 - side * 0.5, 1.73, -0.70];
        let x = 0.03 + side * 0.004;
        s.face(&[[x, f_top[1], f_top[2]], [x, f_bot[1], f_bot[2]], [x, f_mid[1] - 0.08, f_mid[2]], [x, f_mid[1] + 0.09, f_mid[2]]], inside, &ORANGE);
        s.face(&[[x, f_mid[1] + 0.09, f_mid[2]], [x, f_mid[1] - 0.08, f_mid[2]], [x, f_tip[1], f_tip[2]]], inside, &WHITE);
    }

    // 2. Cheerful plastic toy figure popping proudly out of the open top roll-cage holding a tiny wheel!
    // Sits behind z = 0.06 so completely clear of the front roof camera eye at (0, 0.42, 0.18).
    let toy_head = ink([0.92, 0.68, 0.04], Stuff::Enamel);
    s.block([-0.062, 0.28, -0.14], [0.062, 0.41, -0.04], &RED);
    // Tiny blue arms reaching forward to a tiny steering wheel mounted on the top bar.
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.065, 0.39, -0.08], [h * 0.048, 0.38, 0.03], [0.020; 2], &BLUE);
    }
    cyl(&mut s, [0.0, 0.37, 0.038], [0.0, 0.38, 0.056], 0.048, 0.048, if lod == Lod::Near { 10 } else { 6 }, &RUBBER, true, true);
    // Round smiling yellow toy head + bright red crash helmet!
    let (hs, hr) = match lod { Lod::Near => (10, 6), Lod::Middle => (6, 4), Lod::Far => (5, 3) };
    sphere(&mut s, [0.0, 0.465, -0.09], 0.055, 0.055, 0.055, hs, hr, &toy_head);
    if lod != Lod::Far {
        s.block([-0.046, 0.475, -0.042], [0.046, 0.502, -0.030], &GLASS);
        sphere(&mut s, [0.0, 0.495, -0.095], 0.058, 0.042, 0.060, hs, hr.min(4), &RED);
    }

    // 3. Far-too-bright oversized LED light bar on the front bumper + twin huge rally spots!
    // Narrowed to +-0.14 and raised to y >= 0.19 so front wheels clear at full lock and full bump.
    s.block([-0.14, 0.19, 0.36], [0.14, 0.26, 0.43], &IRON);
    s.block([-0.13, 0.202, 0.425], [0.13, 0.248, 0.445], &GLOW_WHITE);
    for h in [-1.0_f32, 1.0] {
        // Giant oversized round rally pods on the nose.
        cyl(&mut s, [h * 0.095, 0.285, 0.34], [h * 0.095, 0.285, 0.40], 0.052, 0.058, if lod == Lod::Near { 10 } else { 6 }, &RUBBER, true, false);
        cyl(&mut s, [h * 0.095, 0.285, 0.398], [h * 0.095, 0.285, 0.412], 0.050, 0.050, if lod == Lod::Near { 10 } else { 6 }, &GLOW_WHITE, false, true);
    }
    // Roof amber strobe bar behind camera eye (z = -0.15).
    s.block([-0.09, 0.36, -0.18], [0.09, 0.40, -0.13], &GLOW_AMBER);

    // 4. Worn paint: mismatched lime front skid bumper (ahead of wheel sweep), silver duct tape strapping spare battery pack, race 01.
    if lod != Lod::Far {
        s.block([-0.12, 0.12, 0.42], [0.12, 0.18, 0.465], &LIME);
        s.block([0.11, 0.19, -0.12], [0.18, 0.26, 0.06], &LIME);
        s.block([0.10, 0.185, -0.06], [0.19, 0.27, 0.00], &TAPE);
        race_number(&mut s, 0, 1, [0.0, 0.376, -0.36], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 0.09, &WHITE, &RUBBER);
    }
    s
}

/// Handheld RC radio transmitter held by the owner standing on the barn roof.
pub fn transmitter(lod: Lod) -> Solid {
    let mut s = Solid::default();
    s.block([-0.11, -0.07, -0.04], [0.11, 0.07, 0.04], &RUBBER);
    s.block([-0.095, -0.055, 0.038], [0.095, 0.055, 0.048], &GALV);
    // Twin gimbal sticks + bright green power LED.
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.052, 0.0, 0.045], [h * 0.052, 0.015, 0.095], [0.008; 2], &CHROME);
    }
    s.block([-0.015, 0.035, 0.045], [0.015, 0.052, 0.055], &GLOW_GREEN);
    // Long shiny telescoping chrome aerial sticking up and forward.
    s.limb([0.0, 0.07, 0.0], [0.0, 0.56, 0.24], [0.008, 0.003], &CHROME);
    if lod == Lod::Near {
        sphere(&mut s, [0.0, 0.56, 0.24], 0.011, 0.011, 0.011, 6, 4, &CHROME);
    }
    s
}

/// Small white race number plate (`99`) mounted on the side of the player's own vehicle during a derby.
/// Lies in the YZ plane facing `+X` (rotate 180° around Y for the left flank).
pub fn number_plate(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        s.face(&[[0.008, -0.14, -0.20], [0.008, -0.14, 0.20], [0.008, 0.14, 0.20], [0.008, 0.14, -0.20]], [-0.2, 0.0, 0.0], &WHITE);
    } else {
        race_number(&mut s, 9, 9, [0.006, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.20, &WHITE, &RUBBER);
    }
    s
}

// ---------------------------------------------------------------------------
// Clearance & budget verification tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::living::{driven, odyssey, sled};

    fn tris(s: &Solid) -> usize {
        assert_eq!(s.indices.len() % 3, 0);
        assert!(s.indices.iter().all(|&i| (i as usize) < s.corners.len()));
        s.indices.len() / 3
    }

    /// Möller–Trumbore ray vs triangle intersection. Returns hit distance t > 0.
    fn ray_tri(orig: P, dir: P, a: P, b: P, c: P) -> Option<f32> {
        let e1 = sub(b, a);
        let e2 = sub(c, a);
        let p = cross(dir, e2);
        let det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2];
        if det.abs() < 1e-7 {
            return None;
        }
        let inv = 1.0 / det;
        let tvec = sub(orig, a);
        let u = (tvec[0] * p[0] + tvec[1] * p[1] + tvec[2] * p[2]) * inv;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = cross(tvec, e1);
        let v = (dir[0] * q[0] + dir[1] * q[1] + dir[2] * q[2]) * inv;
        if v < 0.0 || u + v > 1.0 {
            return None;
        }
        let t = (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) * inv;
        (t > 0.02).then_some(t)
    }

    fn sightline_clear(solid: &Solid, eye: P, label: &str) {
        // Test a fan of forward sightlines from horizon down to the road 25 m ahead,
        // matching docs/game/vehicle-art.md.
        let targets: [P; 9] = [
            [eye[0], eye[1], eye[2] + 25.0],
            [eye[0] - 2.2, eye[1], eye[2] + 25.0],
            [eye[0] + 2.2, eye[1], eye[2] + 25.0],
            [eye[0], 0.0, eye[2] + 25.0],
            [eye[0] - 2.2, 0.0, eye[2] + 25.0],
            [eye[0] + 2.2, 0.0, eye[2] + 25.0],
            [eye[0], eye[1] * 0.5, eye[2] + 25.0],
            [eye[0] - 3.5, eye[1] * 0.6, eye[2] + 25.0],
            [eye[0] + 3.5, eye[1] * 0.6, eye[2] + 25.0],
        ];
        for tgt in targets {
            let dir = unit(sub(tgt, eye));
            for tri in solid.indices.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|i| solid.corners[i as usize].at);
                if let Some(t) = ray_tri(eye, dir, a, b, c) {
                    panic!("{label} blocks driver sightline from {eye:?} toward {tgt:?} at t={t:.2} m (tri {a:?} {b:?} {c:?})");
                }
            }
        }
    }

    /// Check that no vertex of `solid` intrudes into any wheel's swept volume across
    /// full steering lock (`[-most_turn, +most_turn]`) and full bump travel (`[0, reach]`).
    #[allow(clippy::too_many_arguments)]
    fn wheels_clear(solid: &Solid, axles: [(f32, bool); 2], half_track: f32, radius: f32, half_width: f32, reach: f32, most_turn: f32, label: &str) {
        let mut sweep_x = half_width;
        let mut sweep_z = radius;
        // Conservative swept bounding half-extents at full steer angle.
        let (s, c) = guns_core::math::sin_cos(f64::from(most_turn));
        let (sf, cf) = (s as f32, c as f32);
        sweep_x = sweep_x.max(radius * sf + half_width * cf);
        sweep_z = sweep_z.max(radius * cf + half_width * sf);

        for (axle_z, steers) in axles {
            let hx = if steers { sweep_x } else { half_width };
            let hz = if steers { sweep_z } else { radius };
            for hand in [-1.0_f32, 1.0] {
                let cx = hand * half_track;
                // Wheel centre at rest sits at y = radius; under full bump it rises by `reach * 0.65`.
                let y_lo = 0.02_f32;
                let y_hi = radius + reach * 0.65;
                for v in &solid.corners {
                    let [x, y, z] = v.at;
                    if (x - cx).abs() < hx - 0.02 && (z - axle_z).abs() < hz - 0.02 && y > y_lo && y < y_hi {
                        let dy = (y - y_hi.min(y.max(radius))).abs();
                        let dz = (z - axle_z).abs();
                        if dy * dy + dz * dz < (radius - 0.04) * (radius - 0.04) {
                            panic!("{label} vertex {v:?} intrudes into wheel sweep at axle z={axle_z} x={cx} (hx={hx:.2}, hz={hz:.2}, y_hi={y_hi:.2})");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_machine_shape_meets_three_lod_triangle_budgets() {
        type Build = fn(Lod) -> Solid;
        let builders: [(&str, Build); 10] = [
            ("pickup_kit", pickup_kit),
            ("monster_wheel", monster_wheel),
            ("sled_kit", sled_kit),
            ("quad", quad),
            ("quad_bars", quad_bars),
            ("quad_wheel", quad_wheel),
            ("kart_kit", kart_kit),
            ("buggy_kit", buggy_kit),
            ("rc_kit", rc_kit),
            ("transmitter", transmitter),
        ];
        for (name, build) in builders {
            let near = tris(&build(Lod::Near));
            let mid = tris(&build(Lod::Middle));
            let far = tris(&build(Lod::Far));
            assert!(near <= 9_000, "{name} near={near} > 9000");
            assert!(mid <= 700, "{name} middle={mid} > 700");
            assert!(far <= 300, "{name} far={far} > 300");
            assert!(far <= mid && mid <= near, "{name} lod order far={far} mid={mid} near={near}");
        }
    }

    #[test]
    fn no_derby_machine_part_blocks_driver_eyes_or_wheels_at_full_steer_and_travel() {
        // A. Pickup: eye (-0.40, 1.46, -0.22), lifted tyres (effective chassis hub y lowered by PICKUP_LIFT).
        let pk = pickup_kit(Lod::Near);
        sightline_clear(&pk, [-0.40, 1.46, -0.22], "pickup_kit");
        wheels_clear(&pk, [(1.62, true), (-1.98, false)], 0.85, 0.40, 0.16, 0.36, 0.62, "pickup_kit");

        // B. Snowmobile: eye (0.0, 1.51, -0.61), front skis at z=0.94, x=+-0.46.
        let sk = sled_kit(Lod::Near);
        sightline_clear(&sk, [0.0, 1.51, -0.61], "sled_kit");
        wheels_clear(&sk, [(0.94, true), (-0.68, false)], 0.46, 0.16, 0.10, 0.25, 0.57, "sled_kit");
        // Verify base sled hull is still intact alongside it.
        assert!(!sled::hull().indices.is_empty());

        // C. Quad bike: eye (0.0, 1.54, -0.20), axles 0.66 / -0.64, half_track 0.49, radius 0.31.
        let q = quad(Lod::Near);
        sightline_clear(&q, [0.0, 1.54, -0.20], "quad");
        wheels_clear(&q, [(QUAD_FRONT_AXLE as f32, true), (QUAD_REAR_AXLE as f32, false)], QUAD_HALF_TRACK as f32, QUAD_WHEEL_RADIUS as f32, 0.12, QUAD_REACH as f32, QUAD_MOST_TURN as f32, "quad");

        // D. Kart: eye (0.0, 0.94, -0.40), axles 0.61 / -0.46, half_track 0.515, radius 0.15.
        let kk = kart_kit(Lod::Near);
        sightline_clear(&kk, [0.0, 0.94, -0.40], "kart_kit");
        wheels_clear(&kk, [(0.61, true), (-0.46, false)], 0.515, 0.15, 0.08, 0.105, 0.49, "kart_kit");
        assert!(!driven::kart().indices.is_empty());

        // E. Buggy: eye (-0.36, 1.46, -0.18), axles 1.18 / -1.26, half_track 0.87, radius 0.40.
        let bk = buggy_kit(Lod::Near);
        sightline_clear(&bk, [-0.36, 1.46, -0.18], "buggy_kit");
        wheels_clear(&bk, [(1.18, true), (-1.26, false)], 0.87, 0.40, 0.16, 0.42, 0.66, "buggy_kit");
        assert!(!driven::buggy().indices.is_empty());

        // F. RC Odyssey: roof camera eye (0.0, 0.42, 0.18), axles +-0.28, half_track 0.23, radius 0.116.
        let rk = rc_kit(Lod::Near);
        sightline_clear(&rk, [0.0, 0.42, 0.18], "rc_kit");
        wheels_clear(&rk, [(0.28, true), (-0.28, false)], 0.23, 0.116, 0.055, 0.10, 0.50, "rc_kit");
        assert!(!odyssey::buggy(include_bytes!("odyssey-low.mesh"), false).indices.is_empty());
    }
}
