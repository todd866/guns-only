//! Drones, race-yard place props and loose crash parts for the weekend drone race.
//!
//! - Four home-made 0.9 m drones (Chaser, Splatter, Tow, Umbrella) with blurred spinning
//!   rotors and a single 0..1 action parameter in `Body.pose[0]`.
//! - The place: open-ended 5.5 m wide barn with snow roof & interior lamps, start arch
//!   with tractor lamps, tyre & bale walls in snow (snow caps hide when `Body.pose[1] > 0.5`
//!   for summer), oil-drum fire with glowing coals & sparks, lamp strings, camp chair,
//!   sledge, and soup trailer.
//! - Seven loose crash parts: fur hat, cap, hub cap, bumper, door, garden chair, straw bale.

use super::derby_machines::{Lod, cyl, sphere};
use super::shape::{Ink, Joint, Solid, Stuff, ink, own};
use core::f32::consts::TAU;

type P = [f32; 3];

// Palette
const IRON: Ink = ink([0.075, 0.072, 0.070], Stuff::Dull);
const RUBBER: Ink = ink([0.022, 0.022, 0.024], Stuff::Dull);
const CHROME: Ink = ink([0.78, 0.81, 0.84], Stuff::Brushed);
const GALV: Ink = ink([0.46, 0.48, 0.50], Stuff::Brushed);
const RUST: Ink = ink([0.28, 0.11, 0.04], Stuff::Dull);
const TAPE: Ink = ink([0.52, 0.54, 0.56], Stuff::Paint);
const WHITE: Ink = ink([0.85, 0.85, 0.83], Stuff::Paint);
const ENAMEL_WHITE: Ink = ink([0.88, 0.88, 0.86], Stuff::Enamel);
const CREAM: Ink = ink([0.82, 0.78, 0.68], Stuff::Dull);
const SNOW: Ink = ink([0.88, 0.92, 0.97], Stuff::Dull);
const RED: Ink = ink([0.68, 0.028, 0.018], Stuff::Paint);
const RED_DARK: Ink = ink([0.38, 0.018, 0.012], Stuff::Dull);
const ORANGE: Ink = ink([0.88, 0.24, 0.010], Stuff::Paint);
const BLUE: Ink = ink([0.032, 0.18, 0.62], Stuff::Paint);
const GREEN: Ink = ink([0.042, 0.44, 0.11], Stuff::Paint);
const YELLOW: Ink = ink([0.88, 0.56, 0.015], Stuff::Paint);
const BARN_WOOD_A: Ink = ink([0.34, 0.082, 0.052], Stuff::Driftwood);
const BARN_WOOD_B: Ink = ink([0.24, 0.058, 0.038], Stuff::Driftwood);
const TIMBER: Ink = ink([0.26, 0.17, 0.095], Stuff::Driftwood);
const ROOF_GREY: Ink = ink([0.21, 0.22, 0.24], Stuff::Paint);
const STRAW_A: Ink = ink([0.66, 0.50, 0.14], Stuff::Dull);
const STRAW_B: Ink = ink([0.56, 0.41, 0.11], Stuff::Dull);
const DRUM_BLUE: Ink = ink([0.075, 0.14, 0.22], Stuff::Paint);
const FUR_LIGHT: Ink = ink([0.56, 0.46, 0.34], Stuff::Dull);
const FUR_DARK: Ink = ink([0.22, 0.15, 0.095], Stuff::Dull);
const SOUP_ORANGE: Ink = ink([0.82, 0.26, 0.025], Stuff::Enamel);
const TRAILER_RED: Ink = ink([0.46, 0.055, 0.042], Stuff::Paint);
const ROTOR_BLUR: Ink = ink([0.32, 0.35, 0.38], Stuff::Glass);

const GLOW_WARM: Ink = ink([1.0, 0.72, 0.28], Stuff::Tube);
const GLOW_RED: Ink = ink([1.0, 0.14, 0.02], Stuff::Tube);
const GLOW_FIRE: Ink = ink([1.0, 0.38, 0.02], Stuff::Tube);
const GLOW_SPARK: Ink = ink([1.0, 0.84, 0.18], Stuff::Tube);

// ---------------------------------------------------------------------------
// 1. Four Home-Made 0.9 m Drones (Chaser, Splatter, Tow, Umbrella)
// ---------------------------------------------------------------------------

/// Shared home-made quadcopter frame (0.94 m outer tip-to-tip span, high-visibility
/// painted arms, zip-tied battery pack, landing skids, and four fast-blurred rotors).
fn drone_frame(s: &mut Solid, colour: Ink, lod: Lod) {
    let hub_d = 0.31_f32;
    let rotor_r = 0.165_f32;
    // Central home-made plywood/alloy electronics box + strapped battery underneath
    s.block([-0.14, -0.05, -0.14], [0.14, 0.09, 0.14], &colour);
    s.block([-0.11, -0.10, -0.09], [0.11, -0.04, 0.09], &RUBBER);
    if lod != Lod::Far {
        // Silver duct-tape strap holding the battery pack
        s.block([-0.12, -0.105, -0.03], [0.12, -0.035, 0.03], &TAPE);
    }
    // Landing skids underneath (clear of central payload)
    if lod != Lod::Far {
        for h in [-1.0_f32, 1.0] {
            s.limb([h * 0.14, -0.04, -0.10], [h * 0.20, -0.22, -0.10], [0.012; 2], &IRON);
            s.limb([h * 0.14, -0.04, 0.10], [h * 0.20, -0.22, 0.10], [0.012; 2], &IRON);
            s.limb([h * 0.20, -0.22, -0.22], [h * 0.20, -0.22, 0.22], [0.013; 2], &colour);
        }
    }
    // Four diagonal arms, motor cans, coloured hoop guards (readable from below!), and spinning blurred rotors.
    let guard_segs: u32 = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    for (idx, &(sx, sz)) in [(-1.0_f32, 1.0_f32), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].iter().enumerate() {
        let hx = sx * hub_d;
        let hz = sz * hub_d;
        s.limb([0.0, 0.02, 0.0], [hx, 0.05, hz], [0.022, 0.018], &colour);
        if lod != Lod::Far {
            s.block([hx - 0.032, 0.02, hz - 0.032], [hx + 0.032, 0.10, hz + 0.032], &IRON);
        }
        // Bright coloured outer rotor guard ring (makes the drone's colour unmistakable from below & 15 m!)
        for k in 0..guard_segs {
            let a0 = k as f32 / guard_segs as f32 * TAU;
            let a1 = (k + 1) as f32 / guard_segs as f32 * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let r = rotor_r + 0.018;
            s.face(
                &[
                    [hx + r * c0, 0.05, hz + r * s0],
                    [hx + r * c1, 0.05, hz + r * s1],
                    [hx + r * c1, 0.11, hz + r * s1],
                    [hx + r * c0, 0.11, hz + r * s0],
                ],
                [hx, 0.08, hz],
                &colour,
            );
        }
        // Spinning rotor blades + motion-blur wedge disc driven by mode 6!
        s.moves(Joint::DerbyAction { pivot: [hx, 0.105, hz], mode: 6, weight: (idx as u8) * 60 });
        // Two opposite solid fast blades
        s.face(
            &[
                [hx - rotor_r, 0.105, hz - 0.018],
                [hx + rotor_r, 0.105, hz - 0.018],
                [hx + rotor_r, 0.105, hz + 0.018],
                [hx - rotor_r, 0.105, hz + 0.018],
            ],
            [hx, 0.0, hz],
            &RUBBER,
        );
        // Crossed translucent blur disc wedges (visible both from above and from below!)
        let blur_segs: u32 = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
        for k in 0..blur_segs {
            if k % 2 == 1 && lod != Lod::Near {
                continue;
            }
            let a0 = k as f32 / blur_segs as f32 * TAU;
            let a1 = (k as f32 + 0.72) / blur_segs as f32 * TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let p0 = [hx, 0.108, hz];
            let p1 = [hx + rotor_r * c0, 0.108, hz + rotor_r * s0];
            let p2 = [hx + rotor_r * c1, 0.108, hz + rotor_r * s1];
            s.face(&[p0, p1, p2], [hx, 0.0, hz], &ROTOR_BLUR);
            s.face(&[p0, p2, p1], [hx, 0.3, hz], &ROTOR_BLUR);
        }
        s.moves(Joint::Fixed);
    }
}

/// Chaser (RED): boxing glove on a stretching spring (`pose[0]` 0..1) + blinking lamp on top.
pub fn drone_chaser(lod: Lod) -> Solid {
    let mut s = Solid::default();
    drone_frame(&mut s, RED, lod);

    // Blinking lamp dome on top: dark protective cage + blinking red/amber bulb (mode 4).
    s.block([-0.055, 0.09, -0.055], [0.055, 0.13, 0.055], &IRON);
    s.moves(Joint::DerbyAction { pivot: [0.0, 0.14, 0.0], mode: 4, weight: 255 });
    if lod == Lod::Far {
        s.block([-0.048, 0.13, -0.048], [0.048, 0.25, 0.048], &GLOW_RED);
    } else {
        cyl(&mut s, [0.0, 0.13, 0.0], [0.0, 0.26, 0.0], 0.050, 0.044, if lod == Lod::Near { 10 } else { 6 }, &GLOW_RED, false, true);
    }
    s.moves(Joint::Fixed);
    // Small top cap above the blinking lamp so the beacon silhouette always reads even between blinks.
    s.block([-0.052, 0.255, -0.052], [0.052, 0.275, 0.052], &IRON);

    // Coiled metal spring stretching along +Z from z = 0.12 to z = 0.42 (mode 0, ramped weight 0..255).
    let turns = match lod { Lod::Near => 24, Lod::Middle => 12, Lod::Far => 3 };
    let coil_pt = |i: u32| -> (P, u8) {
        let t = i as f32 / turns as f32;
        let a = t * TAU * 4.0;
        let (sn, cs) = a.sin_cos();
        let r = 0.058_f32;
        ([r * cs, 0.02 + r * sn, 0.12 + t * 0.30], (t * 255.0) as u8)
    };
    for i in 0..turns {
        let (p0, w0) = coil_pt(i);
        let (p1, w1) = coil_pt(i + 1);
        let wm = ((u16::from(w0) + u16::from(w1)) / 2) as u8;
        s.moves(Joint::DerbyAction { pivot: [0.0, 0.02, 0.12], mode: 0, weight: wm });
        s.limb(p0, p1, [0.011; 2], &CHROME);
    }

    // Big unmistakable padded RED boxing glove at the end of the spring (weight = 255)!
    s.moves(Joint::DerbyAction { pivot: [0.0, 0.02, 0.12], mode: 0, weight: 255 });
    // White laced wrist cuff
    if lod != Lod::Far {
        cyl(&mut s, [0.0, 0.02, 0.40], [0.0, 0.02, 0.49], 0.078, 0.092, if lod == Lod::Near { 10 } else { 6 }, &WHITE, true, false);
    }
    // Main plump red fist body + tucked thumb
    if lod == Lod::Far {
        s.block([-0.125, -0.10, 0.48], [0.125, 0.14, 0.72], &RED);
        s.block([0.10, -0.05, 0.50], [0.17, 0.08, 0.65], &RED_DARK);
    } else {
        let (segs, rings) = if lod == Lod::Near { (12, 6) } else { (7, 4) };
        sphere(&mut s, [0.0, 0.02, 0.59], 0.135, 0.125, 0.145, segs, rings, &RED);
        sphere(&mut s, [0.12, -0.01, 0.56], 0.062, 0.068, 0.082, segs.min(8), rings.min(4), &RED_DARK);
    }
    s.moves(Joint::Fixed);
    s
}

/// Splatter (ORANGE): tipping paint bucket hanging underneath (`pose[0]` 0..1 tips forward 123 deg).
pub fn drone_splatter(lod: Lod) -> Solid {
    let mut s = Solid::default();
    drone_frame(&mut s, ORANGE, lod);

    // Fixed steel yoke arms descending from chassis to bucket trunnions at y = -0.18
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.15, -0.04, 0.0], [h * 0.21, -0.19, 0.0], [0.014; 2], &IRON);
    }

    // Tipping bucket rotating about X at pivot [0.0, -0.19, 0.0] (mode 1)!
    s.moves(Joint::DerbyAction { pivot: [0.0, -0.19, 0.0], mode: 1, weight: 255 });
    let sides = match lod { Lod::Near => 14, Lod::Middle => 8, Lod::Far => 5 };
    // Tapered galvanised metal bucket body
    cyl(&mut s, [0.0, -0.49, 0.0], [0.0, -0.14, 0.0], 0.135, 0.185, sides, &GALV, true, false);
    // Bold bright-orange paint rim & full paint pool inside (readable from below and behind!)
    cyl(&mut s, [0.0, -0.22, 0.0], [0.0, -0.135, 0.0], 0.180, 0.192, sides, &ORANGE, false, true);
    if lod != Lod::Far {
        // Thick orange paint drips running down the side of the bucket + wire bail handle
        for k in 0..4 {
            let a = k as f32 * core::f32::consts::FRAC_PI_2 + 0.35;
            let (sn, cs) = a.sin_cos();
            s.limb([0.182 * cs, -0.15, 0.182 * sn], [0.155 * cs, -0.37, 0.155 * sn], [0.022, 0.014], &ORANGE);
        }
        s.limb([-0.20, -0.19, 0.0], [0.20, -0.19, 0.0], [0.010; 2], &CHROME);
    }
    s.moves(Joint::Fixed);
    s
}

/// Tow (BLUE): motorized winch drum & big forged tow hook on a cable (`pose[0]` 0..1 drops hook).
pub fn drone_tow(lod: Lod) -> Solid {
    let mut s = Solid::default();
    drone_frame(&mut s, BLUE, lod);

    // Fixed winch drum under the belly
    let drum_sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 5 };
    cyl(&mut s, [-0.11, -0.12, 0.0], [0.11, -0.12, 0.0], 0.068, 0.068, drum_sides, &IRON, true, true);
    cyl(&mut s, [-0.08, -0.12, 0.0], [0.08, -0.12, 0.0], 0.056, 0.056, drum_sides, &GALV, false, false);

    // Stretching steel cable from winch drum (y = -0.12, weight 0) down to hook eye (y = -0.44, weight 255).
    // Build a 4-sided cable column whose top stays fixed and bottom drops with the hook!
    let r = 0.010_f32;
    let ring_top = [[-r, -0.12, -r], [r, -0.12, -r], [r, -0.12, r], [-r, -0.12, r]];
    let ring_bot = [[-r, -0.44, -r], [r, -0.44, -r], [r, -0.44, r], [-r, -0.44, r]];
    let first = s.corners.len() as u32;
    for (ring, weight) in [(&ring_top, 0u8), (&ring_bot, 255u8)] {
        for (i, &pt) in ring.iter().enumerate() {
            let n = [[-0.7, 0.0, -0.7], [0.7, 0.0, -0.7], [0.7, 0.0, 0.7], [-0.7, 0.0, 0.7]][i];
            s.corner(pt, n, &CHROME, Joint::DerbyAction { pivot: [0.0, -0.12, 0.0], mode: 2, weight });
        }
    }
    for i in 0..4u32 {
        let j = (i + 1) % 4;
        s.indices.extend([first + i, first + j, first + j + 4, first + i, first + j + 4, first + i + 4]);
    }

    // Big unmistakable yellow/steel forged tow hook at the bottom of the cable (weight = 255)!
    s.moves(Joint::DerbyAction { pivot: [0.0, -0.12, 0.0], mode: 2, weight: 255 });
    // Heavy counterweight ball + swivel eye
    s.block([-0.06, -0.52, -0.06], [0.06, -0.41, 0.06], &BLUE);
    // Bold J-shaped hook curve readable from 15 m away!
    let hook_pts: [P; 7] = [
        [0.0, -0.50, 0.0],
        [0.0, -0.61, -0.03],
        [0.0, -0.76, -0.11],
        [0.0, -0.88, 0.0],
        [0.0, -0.85, 0.16],
        [0.0, -0.73, 0.22],
        [0.0, -0.63, 0.18],
    ];
    for w in hook_pts.windows(2) {
        s.limb(w[0], w[1], [0.044, 0.036], &YELLOW);
    }
    // Spring safety latch closing the hook throat
    if lod != Lod::Far {
        s.limb([0.0, -0.56, 0.02], [0.0, -0.66, 0.14], [0.010; 2], &CHROME);
    }
    s.moves(Joint::Fixed);
    s
}

/// Umbrella (GREEN): striped green-and-cream garden umbrella on top (`pose[0]` 0=closed, 1=open).
pub fn drone_umbrella(lod: Lod) -> Solid {
    let mut s = Solid::default();
    drone_frame(&mut s, GREEN, lod);

    // Wooden central umbrella shaft rising through the drone
    cyl(&mut s, [0.0, -0.05, 0.0], [0.0, 0.56, 0.0], 0.018, 0.016, if lod == Lod::Near { 8 } else { 5 }, &TIMBER, true, true);

    // Striped garden umbrella canopy (8 alternating green & cream panels, 1.28 m across when open!).
    // Uses mode 3 around crown pivot [0.0, 0.48, 0.0].
    s.moves(Joint::DerbyAction { pivot: [0.0, 0.48, 0.0], mode: 3, weight: 255 });
    let panels: u32 = match lod { Lod::Near => 8, Lod::Middle => 8, Lod::Far => 6 };
    let r_mid = 0.36_f32;
    let r_out = 0.64_f32;
    let y_top = 0.54_f32;
    let y_mid = 0.45_f32;
    let y_edge = 0.31_f32;
    let y_valance = 0.22_f32;
    for k in 0..panels {
        let a0 = k as f32 / panels as f32 * TAU;
        let a1 = (k + 1) as f32 / panels as f32 * TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let paint = if k % 2 == 0 { &GREEN } else { &CREAM };
        let top = [0.0, y_top, 0.0];
        let m0 = [r_mid * c0, y_mid, r_mid * s0];
        let m1 = [r_mid * c1, y_mid, r_mid * s1];
        let e0 = [r_out * c0, y_edge, r_out * s0];
        let e1 = [r_out * c1, y_edge, r_out * s1];
        // Both top surface and underside (so the striped umbrella reads clearly from below!)
        if lod == Lod::Far {
            s.face(&[top, e0, e1], [0.0, 0.0, 0.0], paint);
            s.face(&[top, e1, e0], [0.0, 1.0, 0.0], paint);
        } else {
            s.face(&[top, m0, m1], [0.0, 0.0, 0.0], paint);
            s.face(&[m0, e0, e1, m1], [0.0, 0.0, 0.0], paint);
            s.face(&[top, m1, m0], [0.0, 1.0, 0.0], paint);
            s.face(&[m1, e1, e0, m0], [0.0, 1.0, 0.0], paint);
            // Scalloped hanging valance fringe around outer rim
            let v0 = [r_out * c0, y_valance, r_out * s0];
            let v1 = [r_out * c1, y_valance, r_out * s1];
            s.face(&[e0, e1, v1, v0], [0.0, y_valance, 0.0], paint);
            // Underside wooden ribs in Near
            if lod == Lod::Near {
                s.limb([0.0, y_top - 0.04, 0.0], [e0[0], e0[1] - 0.015, e0[2]], [0.008; 2], &TIMBER);
            }
        }
    }
    s.moves(Joint::Fixed);
    s
}

// ---------------------------------------------------------------------------
// 2. The Place (barn, start arch, tyre/bale walls, fire drum, lamp string,
//    camp chair, sledge, soup trailer)
// ---------------------------------------------------------------------------

/// Open-ended grey board barn, 5.5 m wide inside (`x = +-2.75`), 10.4 m long (`z = -5.2..5.2`),
/// pitched roof with winter snow blanket (`pose[1] > 0.5` hides snow for summer), ridge
/// lookout platform for the RC owner, and three warm glowing interior barn lamps.
pub fn barn(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let inner_x = 2.75_f32;
    let outer_x = 3.02_f32;
    let half_z = 5.20_f32;
    let eave_y = 4.15_f32;
    let peak_y = 5.95_f32;

    // Left & right grey timber side walls (open at both ends z = +-5.2!)
    for h in [-1.0_f32, 1.0] {
        let (x0, x1) = ((h * inner_x).min(h * outer_x), (h * inner_x).max(h * outer_x));
        if lod == Lod::Near {
            // Individual weathered vertical grey boards alternating tone
            let boards = 16;
            let bw = (2.0 * half_z) / boards as f32;
            for i in 0..boards {
                let z0 = -half_z + i as f32 * bw;
                let z1 = z0 + bw - 0.015;
                let wood = if (i * 5 + if h > 0.0 { 1 } else { 0 }) % 3 == 0 { &BARN_WOOD_B } else { &BARN_WOOD_A };
                s.block([x0, -0.15, z0], [x1, eave_y, z1], wood);
            }
        } else {
            s.block([x0, -0.15, -half_z], [x1, eave_y, half_z], &BARN_WOOD_A);
            if lod == Lod::Middle {
                // Vertical battens along exterior wall for crisp board rhythm
                for i in 0..7 {
                    let z = -half_z + 0.3 + i as f32 * 1.62;
                    let bx = h * (outer_x + 0.02);
                    s.block([bx - 0.025, 0.0, z - 0.04], [bx + 0.025, eave_y, z + 0.04], &BARN_WOOD_B);
                }
            }
        }
        // Heavy timber posts & diagonal corner braces framing the open drive-through ends
        for z in [-half_z + 0.14, 0.0, half_z - 0.14] {
            s.block([x0 - 0.04, -0.15, z - 0.12], [x1 + 0.04, eave_y, z + 0.12], &TIMBER);
        }
        if lod != Lod::Far {
            for ez in [-half_z + 0.16, half_z - 0.16] {
                s.limb([h * inner_x, eave_y - 0.95, ez], [h * (inner_x - 0.90), eave_y, ez], [0.065; 2], &TIMBER);
            }
        }
    }

    // Pitched grey gable roof (two slopes + gable end triangles above the 4.15 m opening)
    let over_x = outer_x + 0.48;
    let over_z = half_z + 0.36;
    for h in [-1.0_f32, 1.0] {
        // Roof deck slab (top and underside)
        let eave = [h * over_x, eave_y - 0.24, 0.0];
        let ridge = [0.0, peak_y, 0.0];
        let roof_quad = |dy: f32| {
            [
                [eave[0], eave[1] + dy, -over_z],
                [eave[0], eave[1] + dy, over_z],
                [ridge[0], ridge[1] + dy, over_z],
                [ridge[0], ridge[1] + dy, -over_z],
            ]
        };
        s.face(&roof_quad(0.08), [0.0, 2.0, 0.0], &ROOF_GREY);
        s.face(&roof_quad(-0.04), [0.0, 9.0, 0.0], &BARN_WOOD_B);
        // Thick winter snow blanket over each roof slope (mode 5: hidden in summer when pose[1] > 0.5!)
        s.moves(Joint::DerbyAction { pivot: [0.0, peak_y, 0.0], mode: 5, weight: 255 });
        let snow_top = [
            [h * (over_x + 0.06), eave_y - 0.06, -over_z - 0.05],
            [h * (over_x + 0.06), eave_y - 0.06, over_z + 0.05],
            [0.0, peak_y + 0.24, over_z + 0.05],
            [0.0, peak_y + 0.24, -over_z - 0.05],
        ];
        s.face(&snow_top, [0.0, 2.0, 0.0], &SNOW);
        // Snow eave lip overhang
        s.block(
            [h * (over_x - 0.04) - 0.10, eave_y - 0.20, -over_z - 0.05],
            [h * (over_x - 0.04) + 0.10, eave_y - 0.05, over_z + 0.05],
            &SNOW,
        );
        s.moves(Joint::Fixed);
    }
    // Gable end triangles (above the 4.15 m open drive-through clearance!)
    for end in [-1.0_f32, 1.0] {
        let z = end * half_z;
        let inside = [0.0, eave_y + 0.5, 0.0];
        s.face(&[[-outer_x, eave_y, z], [outer_x, eave_y, z], [0.0, peak_y, z]], inside, &BARN_WOOD_A);
        // Interior gable side
        s.face(&[[-outer_x, eave_y, z - end * 0.08], [outer_x, eave_y, z - end * 0.08], [0.0, peak_y, z - end * 0.08]], [0.0, eave_y + 0.5, z + end * 2.0], &BARN_WOOD_B);
        // Horizontal lintel beam across the open gable
        s.block([-outer_x, eave_y - 0.18, z - 0.12], [outer_x, eave_y + 0.04, z + 0.12], &TIMBER);
    }

    // Small wooden lookout deck on the front roof ridge where the RC owner stands!
    s.block([-0.72, peak_y - 0.10, 2.40], [0.72, peak_y + 0.06, 3.85], &TIMBER);
    if lod != Lod::Far {
        // Low wooden safety rail behind the ridge platform
        s.limb([-0.70, peak_y + 0.06, 2.42], [-0.70, peak_y + 0.78, 2.42], [0.03; 2], &TIMBER);
        s.limb([0.70, peak_y + 0.06, 2.42], [0.70, peak_y + 0.78, 2.42], [0.03; 2], &TIMBER);
        s.limb([-0.70, peak_y + 0.78, 2.42], [0.70, peak_y + 0.78, 2.42], [0.03; 2], &TIMBER);
        // Interior roof tie beams & central ridge purlin
        s.block([-0.10, peak_y - 0.28, -half_z], [0.10, peak_y - 0.10, half_z], &TIMBER);
        for z in [-2.6_f32, 0.0, 2.6] {
            s.limb([-inner_x, eave_y, z], [inner_x, eave_y, z], [0.07; 2], &TIMBER);
        }
    }

    // Three warm glowing barn lamps hanging along the inside centre line (y = 4.35..4.65)
    for z in [-3.0_f32, 0.0, 3.0] {
        s.limb([0.0, peak_y - 0.20, z], [0.0, 4.68, z], [0.015; 2], &IRON);
        cyl(&mut s, [0.0, 4.55, z], [0.0, 4.68, z], 0.28, 0.10, if lod == Lod::Near { 10 } else { 6 }, &IRON, false, true);
        s.block([-0.09, 4.38, z - 0.09], [0.09, 4.56, z + 0.09], &GLOW_WARM);
    }
    s
}

/// Start line at real 1:1 world scale (13.1 m between pole centres, framing the 12 m track):
/// two telegraph-pole posts (not tree trunks), a hand-painted banner stretched between them,
/// glowing festoon bulbs, 5 round tractor start lamps, and a chunky homemade drone on top.
pub fn start_arch(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let half_w = 6.55_f32;
    let top_y = 5.45_f32;
    let banner_bot = 4.25_f32;
    let banner_top = 5.12_f32;
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };

    // Two slender weathered telegraph-pole posts (r = 0.14 -> 0.11 m) with compact timber base collar.
    for h in [-1.0_f32, 1.0] {
        let x = h * half_w;
        cyl(&mut s, [x, -0.25, 0.0], [x, top_y, 0.0], 0.14, 0.11, sides, &TIMBER, false, true);
        if lod == Lod::Near {
            // Simple galvanized steel sleeve & small base cross-stake (no bulky tree-trunk props).
            cyl(&mut s, [x, -0.05, 0.0], [x, 0.55, 0.0], 0.16, 0.155, sides, &IRON, false, true);
            s.limb([x, 0.0, -0.55], [x, 0.72, 0.0], [0.036; 2], &TIMBER);
            s.limb([x, 0.0, 0.55], [x, 0.72, 0.0], [0.036; 2], &TIMBER);
        }
    }
    // Top timber crossbeam and lower banner tension wire.
    s.block([-half_w, banner_top, -0.08], [half_w, banner_top + 0.14, 0.08], &TIMBER);
    s.limb([-half_w, banner_bot, 0.0], [half_w, banner_bot, 0.0], [0.014; 2], &IRON);

    // Hand-painted canvas banner stretched between the two poles (visible from both sides, zero text!).
    let bw = half_w - 0.35;
    s.block([-bw, banner_bot, -0.03], [bw, banner_top, 0.03], &CREAM);
    // Bold hand-painted red top/bottom border stripes + blue end panels + chequered squares!
    s.block([-bw, banner_top - 0.13, -0.042], [bw, banner_top - 0.02, 0.042], &RED);
    s.block([-bw, banner_bot + 0.02, -0.042], [bw, banner_bot + 0.13, 0.042], &BLUE);
    if lod != Lod::Far {
        for side in [-1.0_f32, 1.0] {
            // Chequered ends painted onto the banner (2 cols × 2 rows per side).
            for c in 0..2 {
                for r in 0..2 {
                    let x0 = side * (bw - 0.30 - c as f32 * 0.42);
                    let x1 = x0 - side * 0.38;
                    let (xa, xb) = (x0.min(x1), x0.max(x1));
                    let y0 = banner_bot + 0.16 + r as f32 * 0.28;
                    let sq_ink = if (c + r) % 2 == 0 { &RUBBER } else { &WHITE };
                    s.block([xa, y0, -0.044], [xb, y0 + 0.26, 0.044], sq_ink);
                }
            }
            // Bold hand-painted gold/orange chevron arrows pointing inward toward the centre drone emblem.
            if lod == Lod::Near {
                let cx = side * 2.45;
                s.limb([cx + side * 0.55, banner_bot + 0.22, 0.045], [cx - side * 0.25, banner_bot + 0.44, 0.045], [0.055; 2], &ORANGE);
                s.limb([cx + side * 0.55, banner_top - 0.22, 0.045], [cx - side * 0.25, banner_bot + 0.44, 0.045], [0.055; 2], &ORANGE);
                s.limb([cx + side * 0.55, banner_bot + 0.22, -0.045], [cx - side * 0.25, banner_bot + 0.44, -0.045], [0.055; 2], &ORANGE);
                s.limb([cx + side * 0.55, banner_top - 0.22, -0.045], [cx - side * 0.25, banner_bot + 0.44, -0.045], [0.055; 2], &ORANGE);
            }
        }
    }
    // Painted centre circle + crossed quad emblem on both sides of the banner.
    s.block([-0.75, banner_bot + 0.18, -0.044], [0.75, banner_top - 0.18, 0.044], &YELLOW);
    if lod != Lod::Far {
        s.limb([-0.55, banner_bot + 0.24, 0.048], [0.55, banner_top - 0.24, 0.048], [0.042; 2], &RED);
        s.limb([-0.55, banner_top - 0.24, 0.048], [0.55, banner_bot + 0.24, 0.048], [0.042; 2], &RED);
        s.limb([-0.55, banner_bot + 0.24, -0.048], [0.55, banner_top - 0.24, -0.048], [0.042; 2], &RED);
        s.limb([-0.55, banner_top - 0.24, -0.048], [0.55, banner_bot + 0.24, -0.048], [0.042; 2], &RED);
    }

    // Row of 5 round tractor start lamps hanging just below the banner (facing both directions).
    let lamp_sides = match lod { Lod::Near => 8, Lod::Middle => 4, Lod::Far => 4 };
    if lod == Lod::Far {
        for i in [-2, 0, 2] {
            let x = i as f32 * 0.82;
            let y = banner_bot - 0.22;
            let lens = if i == 2 { &GLOW_WARM } else { &GLOW_RED };
            s.block([x - 0.12, y - 0.12, -0.10], [x + 0.12, y + 0.12, 0.10], lens);
        }
    } else {
        for i in -2..=2 {
            let x = i as f32 * 0.82;
            let y = banner_bot - 0.22;
            s.limb([x, banner_bot, 0.0], [x, y + 0.10, 0.0], [0.022; 2], &IRON);
            cyl(&mut s, [x, y, -0.10], [x, y, 0.10], 0.12, 0.13, lamp_sides, &IRON, true, false);
            let lens = if i == 2 { &GLOW_WARM } else { &GLOW_RED };
            cyl(&mut s, [x, y, 0.095], [x, y, 0.125], 0.105, 0.105, lamp_sides, lens, false, true);
            if lod == Lod::Near {
                cyl(&mut s, [x, y, -0.125], [x, y, -0.095], 0.105, 0.105, lamp_sides, lens, true, false);
            } else {
                // Keep the front-facing (-Z) glowing lens visible at TV Lod::Middle too (4 tris per lamp).
                s.face(
                    &[
                        [x - 0.10, y - 0.10, -0.115],
                        [x + 0.10, y - 0.10, -0.115],
                        [x + 0.10, y + 0.10, -0.115],
                        [x - 0.10, y + 0.10, -0.115],
                    ],
                    [x, y, 0.0],
                    lens,
                );
            }
        }
    }

    // Sagging festoon wire across the full 13 m span with glowing warm bulbs.
    let segs: u32 = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    let wire_pt = |k: u32| -> P {
        let u = k as f32 / segs as f32 * 2.0 - 1.0;
        [u * half_w, banner_bot - 0.06 - 0.28 * (1.0 - u * u), 0.10]
    };
    for k in 0..segs {
        let a = wire_pt(k);
        let b = wire_pt(k + 1);
        if lod != Lod::Far {
            s.limb(a, b, [0.012; 2], &RUBBER);
        }
        if k > 0 {
            s.block([a[0] - 0.065, a[1] - 0.17, a[2] - 0.065], [a[0] + 0.065, a[1] - 0.03, a[2] + 0.065], &GLOW_WARM);
        }
    }

    // Big homemade mascot drone perched proudly on top of the arch right between the two posts!
    let dy = banner_top + 0.14;
    let cy = dy + 0.48;
    s.block([-0.28, cy - 0.10, -0.24], [0.28, cy + 0.14, 0.24], &RED);
    s.block([-0.14, cy + 0.14, -0.14], [0.14, cy + 0.28, 0.14], &GLOW_WARM);
    if lod == Lod::Far {
        s.block([-0.72, cy + 0.04, -0.08], [0.72, cy + 0.14, 0.08], &YELLOW);
        s.block([-0.08, cy + 0.04, -0.60], [0.08, cy + 0.14, 0.60], &YELLOW);
    } else {
        s.limb([-0.32, dy, 0.0], [-0.26, dy + 0.42, 0.0], [0.025; 2], &IRON);
        s.limb([0.32, dy, 0.0], [0.26, dy + 0.42, 0.0], [0.025; 2], &IRON);
        for (idx, &(sx, sz)) in [(-1.0_f32, 1.0_f32), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].iter().enumerate() {
            let hx = sx * 0.68;
            let hz = sz * 0.56;
            s.limb([0.0, cy + 0.04, 0.0], [hx, cy + 0.10, hz], [0.038, 0.030], &YELLOW);
            s.block([hx - 0.06, cy + 0.06, hz - 0.06], [hx + 0.06, cy + 0.18, hz + 0.06], &BLUE);
            // Spinning blurred rotor blade on top of each arm (mode 6).
            s.moves(Joint::DerbyAction { pivot: [hx, cy + 0.19, hz], mode: 6, weight: (idx as u8) * 60 });
            s.face(
                &[
                    [hx - 0.34, cy + 0.19, hz - 0.04],
                    [hx + 0.34, cy + 0.19, hz - 0.04],
                    [hx + 0.34, cy + 0.19, hz + 0.04],
                    [hx - 0.34, cy + 0.19, hz + 0.04],
                ],
                [hx, cy, hz],
                &RUBBER,
            );
            s.face(
                &[
                    [hx - 0.04, cy + 0.19, hz - 0.34],
                    [hx + 0.04, cy + 0.19, hz - 0.34],
                    [hx + 0.04, cy + 0.19, hz + 0.34],
                    [hx - 0.04, cy + 0.19, hz + 0.34],
                ],
                [hx, cy, hz],
                &ROTOR_BLUR,
            );
            s.moves(Joint::Fixed);
        }
    }
    s
}

/// Tall high-visibility outer-bend chevron arrow board (2.45 m tall, yellow board with bold
/// black/red directional chevron pointing right `+X`, readable from 150 m away at speed).
pub fn chevron_board(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 6, Lod::Middle => 4, Lod::Far => 4 };
    // Two timber posts planted cleanly into the ground.
    for x in [-0.52_f32, 0.52] {
        cyl(&mut s, [x, -0.25, -0.05], [x, 2.38, -0.05], 0.055, 0.050, sides, &TIMBER, false, true);
    }
    // Bright yellow signboard (1.85 m wide × 0.96 m tall, bottom at y = 1.44 m well above snowbanks).
    s.block([-0.92, 1.44, -0.03], [0.92, 2.40, 0.03], &YELLOW);
    // Crisp dark rim & bold double chevron pointing right (`+X`) on both front (+Z) and back (-Z).
    for side in [-1.0_f32, 1.0] {
        let z0 = side * 0.032;
        let z1 = side * 0.052;
        let (za, zb) = (z0.min(z1), z0.max(z1));
        let cx_list: &[f32] = if lod == Lod::Far { &[0.12] } else { &[-0.22, 0.36] };
        for (idx, &cx) in cx_list.iter().enumerate() {
            let paint = if idx == 0 { &RUBBER } else { &RED };
            let mid_y = 1.92_f32;
            let zf = if side > 0.0 { zb } else { za };
            let inside = [cx, mid_y, -side * 0.5];
            // Both faces point +X locally: viewing -Z (turn=face(h)) points RIGHT, viewing +Z (turn=face(h+PI)) points LEFT.
            s.face(
                &[
                    [cx - 0.36, mid_y + 0.38, zf],
                    [cx - 0.08, mid_y + 0.38, zf],
                    [cx + 0.36, mid_y, zf],
                    [cx + 0.08, mid_y, zf],
                ],
                inside,
                paint,
            );
            s.face(
                &[
                    [cx + 0.08, mid_y, zf],
                    [cx + 0.36, mid_y, zf],
                    [cx - 0.08, mid_y - 0.38, zf],
                    [cx - 0.36, mid_y - 0.38, zf],
                ],
                inside,
                paint,
            );
        }
    }
    // Snow cap along the top edge in winter (mode 5).
    s.moves(Joint::DerbyAction { pivot: [0.0, 2.40, 0.0], mode: 5, weight: 255 });
    s.block([-0.94, 2.40, -0.06], [0.94, 2.48, 0.06], &SNOW);
    s.moves(Joint::Fixed);
    s
}

/// Tall stack of 4 old tyres painted alternating bright RED and WHITE (1.48 m tall) for sharp bends.
pub fn tyre_stack(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 12, Lod::Middle => 7, Lod::Far => 5 };
    for row in 0..4u32 {
        let y0 = -0.04 + row as f32 * 0.37;
        let dx = if row % 2 == 0 { 0.03 } else { -0.03 };
        let dz = if row == 2 { 0.04 } else { -0.02 };
        let paint = if row % 2 == 0 { &RED } else { &WHITE };
        cyl(&mut s, [dx, y0, dz], [dx, y0 + 0.36, dz], 0.42, 0.42, sides, paint, true, true);
        if lod == Lod::Near && row == 3 {
            cyl(&mut s, [dx, y0 + 0.36, dz], [dx, y0 + 0.375, dz], 0.22, 0.22, 8, &IRON, false, true);
        }
    }
    // Winter snow cap on top of the stack (mode 5: hidden in summer).
    s.moves(Joint::DerbyAction { pivot: [0.0, 1.44, 0.0], mode: 5, weight: 255 });
    cyl(&mut s, [-0.03, 1.44, -0.02], [-0.03, 1.54, -0.02], 0.38, 0.26, sides, &SNOW, false, true);
    s.moves(Joint::Fixed);
    s
}

/// Big outdoor Alaskan log-pile bonfire beside the pond (visible all the way down the straight!).
pub fn bonfire(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    // Ring of dark stones / charred earth pad
    cyl(&mut s, [0.0, -0.05, 0.0], [0.0, 0.14, 0.0], 1.25, 1.15, sides, &RUBBER, false, true);
    // Glowing bed of hot orange embers
    cyl(&mut s, [0.0, 0.12, 0.0], [0.0, 0.30, 0.0], 0.92, 0.78, sides, &GLOW_FIRE, false, true);
    // Teepee of stacked firewood logs leaning inward
    let logs = match lod { Lod::Near => 7, Lod::Middle => 5, Lod::Far => 4 };
    for k in 0..logs {
        let a = k as f32 / logs as f32 * TAU + 0.2;
        let (sn, cs) = a.sin_cos();
        let h = 1.25 + 0.25 * (k % 2) as f32;
        s.limb([0.95 * cs, 0.06, 0.95 * sn], [0.18 * cs, h, 0.18 * sn], [0.095, 0.075], if k % 2 == 0 { &TIMBER } else { &BARN_WOOD_B });
    }
    // Tall leaping orange & golden flames
    s.limb([0.0, 0.22, 0.0], [0.08, 2.35, -0.06], [0.46, 0.04], &GLOW_FIRE);
    s.limb([-0.24, 0.28, 0.18], [-0.36, 1.85, 0.26], [0.28, 0.03], &GLOW_SPARK);
    s.limb([0.26, 0.28, -0.16], [0.34, 1.75, -0.22], [0.26, 0.03], &GLOW_SPARK);
    if lod != Lod::Far {
        for &[x, y, z] in &[[-0.28_f32, 2.45, 0.15], [0.24, 2.75, -0.18], [-0.08, 3.05, 0.06], [0.32, 2.25, 0.22]] {
            s.block([x - 0.04, y - 0.04, z - 0.04], [x + 0.04, y + 0.04, z + 0.04], &GLOW_SPARK);
        }
    }
    s
}

/// Farm flatbed spectator trailer (deck top at y = 0.88 m, 5.0 m long × 2.2 m wide) parked by
/// the pond bend so cheering spectators stand up on the deck watching the race!
pub fn crowd_trailer(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let wheel_sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    // Steel chassis beams, tongue hitch (+Z), and tandem wheels
    s.block([-0.96, 0.56, -2.45], [0.96, 0.74, 2.45], &TRAILER_RED);
    s.limb([-0.68, 0.62, 2.45], [0.0, 0.52, 3.45], [0.045; 2], &IRON);
    s.limb([0.68, 0.62, 2.45], [0.0, 0.52, 3.45], [0.045; 2], &IRON);
    s.limb([0.0, -0.05, 3.25], [0.0, 0.56, 3.25], [0.035; 2], &GALV);
    s.wheels(&[-0.55, 0.45], 0.36, 1.06, 0.20, wheel_sides);
    // Planked timber deck (top surface at y = 0.88 m!)
    s.block([-1.12, 0.74, -2.52], [1.12, 0.88, 2.52], &TIMBER);
    // Low side stake rails at back and front corners + two straw bales as benches on the deck
    for z in [-2.42_f32, 0.0, 2.42] {
        for x in [-1.06_f32, 1.06] {
            s.block([x - 0.04, 0.88, z - 0.04], [x + 0.04, 1.62, z + 0.04], &TIMBER);
        }
    }
    if lod != Lod::Far {
        // Horizontal safety rail along the back (-X) side and end caps
        s.block([-1.08, 1.50, -2.46], [-1.00, 1.58, 2.46], &TIMBER);
        s.block([-1.08, 1.18, -2.46], [-1.00, 1.24, 2.46], &TIMBER);
        // Decorative bright red/white pennant bunting hung along the track-facing (+X) skirt!
        for k in 0..8 {
            let z0 = -2.25 + k as f32 * 0.56;
            let z1 = z0 + 0.48;
            let zm = 0.5 * (z0 + z1);
            let flag = match k % 3 { 0 => &RED, 1 => &YELLOW, _ => &BLUE };
            s.face(&[[1.13, 0.76, z0], [1.13, 0.76, z1], [1.13, 0.42, zm]], [0.0, 0.6, zm], flag);
        }
    }
    s
}

/// Barrier wall of old tyres stacked in snow (3.1 m wide along X; snow hides in summer).
pub fn tyre_wall(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    let cols = if lod == Lod::Far { 4 } else { 5 };
    for c in 0..cols {
        let x = -1.24 + 2.48 * c as f32 / (cols - 1) as f32;
        for row in 0..2 {
            let y0 = 0.02 + row as f32 * 0.38;
            let z_off = if (c + row) % 2 == 0 { 0.05 } else { -0.05 };
            let ink = if row == 1 && c % 2 == 0 { &WHITE } else { &RUBBER };
            cyl(&mut s, [x, y0, z_off], [x, y0 + 0.34, z_off], 0.32, 0.32, sides, ink, true, true);
            if lod == Lod::Near {
                cyl(&mut s, [x, y0 + 0.34, z_off], [x, y0 + 0.355, z_off], 0.18, 0.18, 8, &IRON, false, true);
            }
        }
    }
    // Soft snow drift banking around the tyre bases & pillowy snow caps on individual tyres (mode 5: hidden in summer!)
    s.moves(Joint::DerbyAction { pivot: [0.0, 0.0, 0.0], mode: 5, weight: 255 });
    s.slab(&[[-0.56, -0.05, 1.56], [-0.42, 0.18, 1.52], [0.0, 0.24, 1.50], [0.42, 0.16, 1.52], [0.56, -0.05, 1.56]], &SNOW, &SNOW);
    if lod != Lod::Far {
        for c in 0..cols {
            let x = -1.24 + 2.48 * c as f32 / (cols - 1) as f32;
            let z_off = if (c + 1) % 2 == 0 { 0.05 } else { -0.05 };
            cyl(&mut s, [x, 0.72, z_off], [x, 0.79, z_off], 0.30, 0.22, sides, &SNOW, false, true);
        }
    }
    s.moves(Joint::Fixed);
    s
}

/// Barrier wall of golden straw bales in snow (3.2 m wide along X; snow hides in summer).
pub fn bale_wall(lod: Lod) -> Solid {
    let mut s = Solid::default();
    // Bottom row of 3 bales + top row of 2 offset bales
    let bales: &[(f32, f32, f32)] = &[
        (-1.05, 0.0, 0.0),
        (0.0, 0.0, 0.02),
        (1.05, 0.0, -0.02),
        (-0.54, 0.56, 0.01),
        (0.54, 0.56, -0.01),
    ];
    for (idx, &(cx, y0, cz)) in bales.iter().enumerate() {
        let straw = if idx % 2 == 0 { &STRAW_A } else { &STRAW_B };
        s.block([cx - 0.50, y0, cz - 0.34], [cx + 0.50, y0 + 0.56, cz + 0.34], straw);
        if lod != Lod::Far {
            // Two dark baling twine bands around each bale
            for dx in [-0.26_f32, 0.26] {
                s.block([cx + dx - 0.016, y0 + 0.01, cz - 0.352], [cx + dx + 0.016, y0 + 0.57, cz + 0.352], &IRON);
            }
        }
    }
    // Soft rounded snow pillows over bales & drift around foot (mode 5: hidden in summer!)
    s.moves(Joint::DerbyAction { pivot: [0.0, 0.0, 0.0], mode: 5, weight: 255 });
    s.slab(&[[-0.36, 1.11, 1.04], [-0.24, 1.22, 1.00], [0.24, 1.22, 1.00], [0.36, 1.11, 1.04]], &SNOW, &SNOW);
    for side in [-1.30_f32, 1.30] {
        s.shift = [side, 0.0, 0.0];
        s.slab(&[[-0.35, 0.55, 0.26], [-0.20, 0.65, 0.22], [0.20, 0.65, 0.22], [0.35, 0.55, 0.26]], &SNOW, &SNOW);
    }
    s.shift = [0.0; 3];
    s.slab(&[[-0.54, -0.05, 1.62], [-0.36, 0.18, 1.58], [0.36, 0.18, 1.58], [0.54, -0.05, 1.62]], &SNOW, &SNOW);
    s.moves(Joint::Fixed);
    s
}

/// Fire burning in half an oil drum: rusty drum cut in half, crossed firewood logs,
/// glowing hot coals, leaping flames, and rising glowing sparks!
pub fn fire_drum(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 14, Lod::Middle => 8, Lod::Far => 5 };
    // Three brick/iron feet lifting the drum off the snow
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let (sn, cs) = a.sin_cos();
        s.block([0.24 * cs - 0.05, 0.0, 0.24 * sn - 0.05], [0.24 * cs + 0.05, 0.09, 0.24 * sn + 0.05], &RUST);
    }
    // Half oil drum (y = 0.08..0.66, radius 0.36 m) with rusty rolled rim
    cyl(&mut s, [0.0, 0.08, 0.0], [0.0, 0.64, 0.0], 0.35, 0.36, sides, &DRUM_BLUE, true, false);
    cyl(&mut s, [0.0, 0.56, 0.0], [0.0, 0.65, 0.0], 0.368, 0.368, sides, &RUST, false, true);
    if lod == Lod::Near {
        // Middle drum rib ring
        cyl(&mut s, [0.0, 0.34, 0.0], [0.0, 0.39, 0.0], 0.372, 0.372, sides, &DRUM_BLUE, true, true);
    }
    // Glowing bed of orange-red coals + charred crossed firewood logs
    cyl(&mut s, [0.0, 0.52, 0.0], [0.0, 0.62, 0.0], 0.31, 0.31, sides, &GLOW_FIRE, false, true);
    if lod != Lod::Far {
        s.limb([-0.24, 0.56, -0.18], [0.22, 0.80, 0.16], [0.045; 2], &RUBBER);
        s.limb([0.22, 0.56, -0.16], [-0.20, 0.78, 0.20], [0.045; 2], &RUBBER);
        s.limb([-0.04, 0.56, 0.24], [0.04, 0.82, -0.18], [0.040; 2], &TIMBER);
    }
    // Stylized leaping flames (bright orange outer & golden core)
    s.limb([0.0, 0.60, 0.0], [0.03, 1.18, -0.02], [0.16, 0.02], &GLOW_FIRE);
    s.limb([-0.10, 0.62, 0.06], [-0.14, 1.02, 0.08], [0.10, 0.015], &GLOW_SPARK);
    s.limb([0.11, 0.62, -0.05], [0.15, 0.98, -0.07], [0.10, 0.015], &GLOW_SPARK);
    // Floating glowing spark embers rising above the drum
    let sparks: &[P] = match lod {
        Lod::Near => &[
            [-0.12, 1.28, 0.08],
            [0.14, 1.44, -0.10],
            [-0.05, 1.62, -0.04],
            [0.18, 1.78, 0.12],
            [-0.16, 1.92, -0.08],
            [0.04, 1.36, 0.16],
            [-0.08, 1.50, 0.12],
            [0.09, 1.70, -0.14],
        ],
        Lod::Middle => &[[-0.10, 1.32, 0.08], [0.14, 1.52, -0.10], [-0.04, 1.74, 0.04], [0.10, 1.88, 0.10]],
        Lod::Far => &[[0.0, 1.45, 0.0], [0.12, 1.72, -0.05]],
    };
    for &[x, y, z] in sparks {
        s.block([x - 0.022, y - 0.022, z - 0.022], [x + 0.022, y + 0.022, z + 0.022], &GLOW_SPARK);
    }
    s
}

/// String of warm glowing lamps slung between two timber poles (6.4 m span along X).
pub fn lamp_string(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let half_w = 3.20_f32;
    let top_y = 3.55_f32;
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
    for h in [-1.0_f32, 1.0] {
        let x = h * half_w;
        cyl(&mut s, [x, -0.15, 0.0], [x, top_y, 0.0], 0.065, 0.055, sides, &TIMBER, false, true);
    }
    let segs: u32 = match lod { Lod::Near => 8, Lod::Middle => 6, Lod::Far => 4 };
    let pt = |k: u32| -> P {
        let u = k as f32 / segs as f32 * 2.0 - 1.0;
        [u * half_w, top_y - 0.48 * (1.0 - u * u), 0.0]
    };
    for k in 0..segs {
        let a = pt(k);
        let b = pt(k + 1);
        s.limb(a, b, [0.010; 2], &RUBBER);
        if k > 0 {
            s.block([a[0] - 0.055, a[1] - 0.14, -0.055], [a[0] + 0.055, a[1] - 0.02, 0.055], &GLOW_WARM);
        }
    }
    s
}

/// Folding canvas camp chair with tubular steel X-legs, armrests and cup holder.
pub fn camp_chair(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let fabric = own(1.0, Stuff::Dull);
    // Crossed tubular steel legs on both sides and front/back
    for h in [-1.0_f32, 1.0] {
        let x = h * 0.27;
        s.limb([x, 0.0, -0.24], [x, 0.44, 0.24], [0.012; 2], &IRON);
        s.limb([x, 0.0, 0.24], [x, 0.44, -0.24], [0.012; 2], &IRON);
        // Backrest uprights & front armrest posts
        s.limb([x, 0.44, -0.24], [x, 0.90, -0.32], [0.012; 2], &IRON);
        s.limb([x, 0.44, 0.24], [x, 0.64, 0.24], [0.012; 2], &IRON);
        // Canvas armrest strap
        s.block([x - 0.04, 0.62, -0.27], [x + 0.04, 0.65, 0.26], &fabric);
    }
    // Canvas seat & backrest
    s.block([-0.27, 0.42, -0.24], [0.27, 0.46, 0.24], &fabric);
    s.face(&[[-0.27, 0.45, -0.24], [0.27, 0.45, -0.24], [0.27, 0.89, -0.32], [-0.27, 0.89, -0.32]], [0.0, 0.65, 0.20], &fabric);
    s.face(&[[-0.27, 0.45, -0.25], [0.27, 0.45, -0.25], [0.27, 0.89, -0.33], [-0.27, 0.89, -0.33]], [0.0, 0.65, -0.60], &fabric);
    if lod != Lod::Far {
        // Mesh cup holder on the right armrest
        cyl(&mut s, [0.29, 0.54, 0.22], [0.29, 0.64, 0.22], 0.048, 0.050, 6, &RUBBER, true, false);
    }
    s
}

/// Traditional winter sledge with curved runners, slatted wood deck and pull rope.
pub fn sledge(lod: Lod) -> Solid {
    let mut s = Solid::default();
    for h in [-1.0_f32, 1.0] {
        let x = h * 0.22;
        // Curved runner & front upturn
        s.limb([x, 0.02, -0.56], [x, 0.02, 0.42], [0.018, 0.018], &TIMBER);
        s.limb([x, 0.02, 0.42], [x, 0.16, 0.60], [0.018, 0.016], &TIMBER);
        s.limb([x, 0.16, 0.60], [x, 0.26, 0.52], [0.016; 2], &RED);
        // Steel runner shoe on bottom
        s.block([x - 0.016, 0.0, -0.56], [x + 0.016, 0.012, 0.42], &CHROME);
        // Vertical deck stanchions
        for z in [-0.42_f32, 0.0, 0.36] {
            s.limb([x, 0.03, z], [x, 0.17, z], [0.014; 2], &RED);
        }
    }
    // Front red steering bar
    s.limb([-0.24, 0.25, 0.52], [0.24, 0.25, 0.52], [0.018; 2], &RED);
    // Slatted wood deck planks
    let planks = if lod == Lod::Far { 2 } else { 4 };
    for i in 0..planks {
        let x = -0.20 + 0.40 * i as f32 / (planks - 1) as f32;
        s.block([x - 0.042, 0.165, -0.52], [x + 0.042, 0.195, 0.46], &TIMBER);
    }
    if lod != Lod::Far {
        // Pull rope lying ahead in the snow
        s.limb([0.0, 0.24, 0.52], [0.12, 0.03, 0.96], [0.010; 2], &CREAM);
    }
    s
}

/// Cheerful wheeled soup trailer with open side serving hatch, awning, counter,
/// steaming stainless soup pot with orange soup & ladle, stacked bowls and warm light.
/// No readable words; colourful pennant bunting along the fascia.
pub fn soup_trailer(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let wheel_sides = match lod { Lod::Near => 12, Lod::Middle => 7, Lod::Far => 5 };

    // Chassis frame, hitch tongue (+Z) with jack stand, and two road wheels
    s.block([-0.92, 0.36, -1.55], [0.92, 0.48, 1.55], &IRON);
    s.limb([-0.62, 0.40, 1.55], [0.0, 0.40, 2.38], [0.036; 2], &IRON);
    s.limb([0.62, 0.40, 1.55], [0.0, 0.40, 2.38], [0.036; 2], &IRON);
    s.limb([0.0, 0.0, 2.22], [0.0, 0.42, 2.22], [0.030; 2], &GALV);
    s.wheels(&[-0.10], 0.34, 1.04, 0.18, wheel_sides);

    // Lower burgundy body & upper cream walls, leaving an open serving window on the +X side!
    s.block([-0.94, 0.48, -1.56], [0.94, 1.24, 1.56], &TRAILER_RED);
    // Back (-Z), Front (+Z), and Left (-X) full upper walls
    s.block([-0.94, 1.24, -1.56], [0.94, 2.34, -1.42], &CREAM);
    s.block([-0.94, 1.24, 1.42], [0.94, 2.34, 1.56], &CREAM);
    s.block([-0.94, 1.24, -1.44], [-0.82, 2.34, 1.44], &CREAM);
    // Right (+X) upper corner piers & fascia above the open serving hatch
    s.block([0.82, 1.24, -1.56], [0.94, 2.34, -1.08], &CREAM);
    s.block([0.82, 1.24, 1.08], [0.94, 2.34, 1.56], &CREAM);
    s.block([0.82, 2.08, -1.10], [0.94, 2.34, 1.10], &CREAM);
    // Rounded roof cap
    s.block([-0.98, 2.34, -1.60], [0.98, 2.48, 1.60], &GALV);

    // Serving hatch propped open upward on +X forming an awning!
    s.face(&[[0.94, 2.12, -1.12], [0.94, 2.12, 1.12], [1.72, 2.34, 1.12], [1.72, 2.34, -1.12]], [0.94, 1.50, 0.0], &TRAILER_RED);
    s.face(&[[0.94, 2.10, -1.12], [0.94, 2.10, 1.12], [1.72, 2.32, 1.12], [1.72, 2.32, -1.12]], [0.94, 3.00, 0.0], &CREAM);
    for z in [-1.06_f32, 1.06] {
        s.limb([0.94, 1.32, z], [1.62, 2.30, z], [0.016; 2], &CHROME);
    }

    // Exterior wooden serving shelf + big stainless steel soup pot + bright orange soup + ladle!
    s.block([0.62, 1.20, -1.12], [1.22, 1.27, 1.12], &TIMBER);
    let pot_sides = match lod { Lod::Near => 12, Lod::Middle => 7, Lod::Far => 5 };
    cyl(&mut s, [0.88, 1.27, 0.0], [0.88, 1.64, 0.0], 0.21, 0.21, pot_sides, &CHROME, false, false);
    cyl(&mut s, [0.88, 1.58, 0.0], [0.88, 1.63, 0.0], 0.195, 0.195, pot_sides, &SOUP_ORANGE, false, true);
    s.limb([0.88, 1.58, 0.02], [1.02, 1.86, 0.14], [0.012; 2], &CHROME);
    // Warm glowing counter strip light inside the serving window!
    s.block([0.52, 2.00, -0.96], [0.76, 2.07, 0.96], &GLOW_WARM);

    if lod != Lod::Far {
        // Stacked white paper soup bowls on the counter
        cyl(&mut s, [0.94, 1.27, -0.68], [0.94, 1.52, -0.68], 0.085, 0.095, 7, &WHITE, false, true);
        // Decorative triangular bunting flags along the front of the open awning (no text!)
        for k in 0..6 {
            let z0 = -1.02 + k as f32 * 0.34;
            let z1 = z0 + 0.30;
            let zm = 0.5 * (z0 + z1);
            let flag = match k % 3 { 0 => &YELLOW, 1 => &ORANGE, _ => &TEAL_BUNT };
            s.face(&[[1.72, 2.32, z0], [1.72, 2.32, z1], [1.72, 2.08, zm]], [0.5, 2.2, zm], flag);
        }
    }
    s
}

const TEAL_BUNT: Ink = ink([0.04, 0.36, 0.34], Stuff::Paint);

// ---------------------------------------------------------------------------
// 3. Seven Loose Crash Things (each alone, standing at y = 0)
// ---------------------------------------------------------------------------

/// Loose fur hat (matching the snowsuit driver's fluffy cossack/trapper hat).
pub fn loose_fur_hat(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 12, Lod::Middle => 7, Lod::Far => 5 };
    cyl(&mut s, [0.0, 0.0, 0.0], [0.0, 0.14, 0.0], 0.155, 0.165, sides, &FUR_LIGHT, true, false);
    cyl(&mut s, [0.0, 0.14, 0.0], [0.0, 0.22, 0.0], 0.165, 0.125, sides, &FUR_DARK, false, true);
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.14, 0.08, 0.0], [h * 0.21, 0.02, 0.02], [0.042, 0.036], &FUR_LIGHT);
    }
    s
}

/// Loose peaked trapper/race cap with upturned fleece brow & ear flaps.
pub fn loose_cap(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 5 };
    cyl(&mut s, [0.0, 0.0, 0.0], [0.0, 0.17, 0.0], 0.145, 0.120, sides, &RED, true, true);
    s.face(&[[-0.12, 0.03, 0.11], [0.12, 0.03, 0.11], [0.10, 0.015, 0.27], [-0.10, 0.015, 0.27]], [0.0, -0.2, 0.0], &RUBBER);
    if lod != Lod::Far {
        s.block([-0.11, 0.03, 0.11], [0.11, 0.125, 0.155], &CREAM);
        for h in [-1.0_f32, 1.0] {
            s.limb([h * 0.135, 0.07, 0.0], [h * 0.22, 0.02, 0.02], [0.040; 2], &RED);
        }
    }
    s
}

/// Loose gleaming dished chrome hub cap propped slightly at an angle so it catches the sky.
pub fn loose_hub_cap(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 16, Lod::Middle => 10, Lod::Far => 6 };
    // Tilted 35 deg forward so the gleaming chrome dish reads immediately from any road angle.
    cyl(&mut s, [0.0, 0.13, -0.02], [0.0, 0.18, 0.05], 0.24, 0.20, sides, &CHROME, true, false);
    cyl(&mut s, [0.0, 0.18, 0.05], [0.0, 0.22, 0.10], 0.13, 0.10, sides, &CHROME, false, true);
    if lod != Lod::Far {
        cyl(&mut s, [0.0, 0.215, 0.095], [0.0, 0.232, 0.118], 0.060, 0.052, sides, &RED, false, true);
    }
    s
}

/// Loose bent pickup bumper with rubber overriders and a crash crease.
pub fn loose_bumper(lod: Lod) -> Solid {
    let mut s = Solid::default();
    // Bent V-angle in the middle from a crash!
    s.limb([-0.96, 0.11, -0.14], [0.0, 0.11, 0.06], [0.085, 0.095], &CHROME);
    s.limb([0.0, 0.11, 0.06], [0.96, 0.13, -0.10], [0.095, 0.085], &CHROME);
    for h in [-1.0_f32, 1.0] {
        s.block([h * 0.42 - 0.05, 0.02, -0.02], [h * 0.42 + 0.05, 0.24, 0.12], &RUBBER);
        if lod != Lod::Far {
            // Torn steel mounting bracket sticking out the back
            s.limb([h * 0.42, 0.11, -0.02], [h * 0.42, 0.09, -0.24], [0.026; 2], &RUST);
        }
    }
    s
}

/// Loose battered mismatched pickup door (window frame, handle, duct tape).
pub fn loose_door(lod: Lod) -> Solid {
    let mut s = Solid::default();
    // Main lower steel door skin (standing upright at y = 0..0.64, x = -0.60..0.60)
    s.block([-0.60, 0.0, -0.045], [0.60, 0.64, 0.045], &TRAILER_RED);
    // Open window frame rising above
    s.limb([-0.58, 0.64, 0.0], [-0.46, 1.24, 0.0], [0.032; 2], &TRAILER_RED);
    s.limb([0.58, 0.64, 0.0], [0.54, 1.24, 0.0], [0.032; 2], &TRAILER_RED);
    s.limb([-0.46, 1.24, 0.0], [0.54, 1.24, 0.0], [0.032; 2], &TRAILER_RED);
    if lod != Lod::Far {
        // Chrome door handle, rusted scratch & duct tape strip
        s.block([0.22, 0.48, 0.045], [0.42, 0.54, 0.075], &CHROME);
        s.block([-0.38, 0.24, 0.044], [-0.08, 0.34, 0.054], &TAPE);
        s.block([-0.58, 0.0, -0.05], [0.58, 0.12, 0.05], &RUST);
    }
    s
}

/// Loose white moulded-plastic slatted garden chair (matching the kart's seat!).
pub fn loose_chair(lod: Lod) -> Solid {
    let mut s = Solid::default();
    // Four splayed plastic legs standing on y = 0
    for (sx, sz) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        s.limb([sx * 0.25, 0.0, sz * 0.24], [sx * 0.22, 0.42, sz * 0.20], [0.020, 0.022], &ENAMEL_WHITE);
    }
    // Seat pan
    s.block([-0.24, 0.41, -0.22], [0.24, 0.45, 0.22], &ENAMEL_WHITE);
    // Backrest uprights, armrests & curved top rail
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.23, 0.43, -0.21], [h * 0.25, 1.05, -0.30], [0.022; 2], &ENAMEL_WHITE);
        s.limb([h * 0.24, 0.64, -0.24], [h * 0.25, 0.63, 0.20], [0.022; 2], &ENAMEL_WHITE);
        s.limb([h * 0.24, 0.43, 0.19], [h * 0.25, 0.63, 0.20], [0.018; 2], &ENAMEL_WHITE);
    }
    s.limb([-0.25, 1.05, -0.30], [0.0, 1.09, -0.31], [0.022; 2], &ENAMEL_WHITE);
    s.limb([0.0, 1.09, -0.31], [0.25, 1.05, -0.30], [0.022; 2], &ENAMEL_WHITE);
    let slats = match lod { Lod::Near => 5, Lod::Middle => 3, Lod::Far => 2 };
    for i in 0..slats {
        let u = -1.0 + 2.0 * i as f32 / (slats - 1) as f32;
        s.limb([u * 0.17, 0.44, -0.22], [u * 0.19, 1.04 + 0.03 * (1.0 - u * u), -0.30], [0.017; 2], &ENAMEL_WHITE);
    }
    s
}

/// Loose single tied golden straw bale for crashes.
pub fn loose_bale(lod: Lod) -> Solid {
    let mut s = Solid::default();
    s.block([-0.50, 0.0, -0.34], [0.50, 0.56, 0.34], &STRAW_A);
    for dx in [-0.26_f32, 0.26] {
        s.block([dx - 0.016, 0.0, -0.352], [dx + 0.016, 0.57, 0.352], &IRON);
    }
    if lod == Lod::Near {
        // Protruding straw wisps so it never looks like a sterile cube
        for (x, y, z, dx, dy) in [
            (-0.48, 0.34, 0.20, -0.14, 0.06),
            (0.48, 0.42, -0.12, 0.16, -0.04),
            (-0.12, 0.55, 0.30, 0.08, 0.12),
            (0.22, 0.55, -0.26, -0.06, 0.11),
        ] {
            s.limb([x, y, z], [x + dx, y + dy, z + 0.05], [0.014, 0.006], &STRAW_B);
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tris(s: &Solid) -> usize {
        assert_eq!(s.indices.len() % 3, 0);
        assert!(s.indices.iter().all(|&i| (i as usize) < s.corners.len()));
        s.indices.len() / 3
    }

    #[test]
    fn all_drones_place_and_loose_shapes_meet_lod_budgets_and_contracts() {
        type Build = fn(Lod) -> Solid;
        let shapes: [(&str, Build); 24] = [
            ("drone_chaser", drone_chaser),
            ("drone_splatter", drone_splatter),
            ("drone_tow", drone_tow),
            ("drone_umbrella", drone_umbrella),
            ("barn", barn),
            ("start_arch", start_arch),
            ("tyre_wall", tyre_wall),
            ("bale_wall", bale_wall),
            ("fire_drum", fire_drum),
            ("lamp_string", lamp_string),
            ("camp_chair", camp_chair),
            ("sledge", sledge),
            ("soup_trailer", soup_trailer),
            ("chevron_board", chevron_board),
            ("tyre_stack", tyre_stack),
            ("bonfire", bonfire),
            ("crowd_trailer", crowd_trailer),
            ("loose_fur_hat", loose_fur_hat),
            ("loose_cap", loose_cap),
            ("loose_hub_cap", loose_hub_cap),
            ("loose_bumper", loose_bumper),
            ("loose_door", loose_door),
            ("loose_chair", loose_chair),
            ("loose_bale", loose_bale),
        ];
        for (name, build) in shapes {
            let (near, mid, far) = (build(Lod::Near), build(Lod::Middle), build(Lod::Far));
            let (tn, tm, tf) = (tris(&near), tris(&mid), tris(&far));
            assert!(tn <= 9_000, "{name} near={tn} > 9000");
            assert!(tm <= 700, "{name} mid={tm} > 700");
            assert!(tf <= 300, "{name} far={tf} > 300");
            assert!(tf <= tm && tm <= tn, "{name} lod order far={tf} mid={tm} near={tn}");
        }
    }

    #[test]
    fn drones_are_about_90_cm_across_and_use_single_action_channel() {
        type Build = fn(Lod) -> Solid;
        let drones: [(&str, Build, u8); 4] = [
            ("chaser", drone_chaser, 0),
            ("splatter", drone_splatter, 1),
            ("tow", drone_tow, 2),
            ("umbrella", drone_umbrella, 3),
        ];
        for (name, build, expected_mode) in drones {
            let s = build(Lod::Near);
            let span_x = s.corners.iter().map(|c| c.at[0]).fold(0.0_f32, f32::max)
                - s.corners.iter().map(|c| c.at[0]).fold(0.0_f32, f32::min);
            assert!(span_x >= 0.85, "{name} span_x={span_x:.2} m too small");
            assert!(s.corners.iter().any(|c| c.joint[0] == 26 && c.joint[2] == expected_mode), "{name} missing action mode {expected_mode}");
            assert!(s.corners.iter().any(|c| c.joint[0] == 26 && c.joint[2] == 6), "{name} missing spinning rotors");
        }
        // Chaser also has a blinking lamp (mode 4).
        assert!(drone_chaser(Lod::Near).corners.iter().any(|c| c.joint[0] == 26 && c.joint[2] == 4));
    }

    #[test]
    fn barn_is_open_both_ends_and_5_5m_wide_inside() {
        let b = barn(Lod::Near);
        // No solid vertex inside the central 5.4 m x 3.9 m drive-through corridor (excluding lamps above 4.3 m).
        for c in &b.corners {
            let [x, y, _z] = c.at;
            if y > 0.05 && y < 3.90 {
                assert!(x.abs() >= 2.70, "barn blocks interior corridor at {c:?}");
            }
        }
        assert!(b.corners.iter().any(|c| c.normal[3] == Stuff::Tube as i8), "barn must have interior lamps");
        assert!(b.corners.iter().any(|c| c.joint[0] == 26 && c.joint[2] == 5), "barn must have seasonal snow roof");
    }
}
