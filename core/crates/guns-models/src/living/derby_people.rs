//! Six derby drivers and three crowd poses.
//!
//! Every driver uses the same trail-crew rig (`explorer::rig`, joints 12..=15) so
//! they stand, walk, run and sit in machines using the game's existing motion.
//! Bodies, clothes and friendly slightly-exaggerated faces differ at a glance from
//! 20 m while belonging in the same world and lighting as the game's two explorers.

use super::derby_machines::{Lod, cyl, sphere};
use super::explorer::rig;
use super::shape::{Ink, Joint, Solid, Stuff, ink, own};
use core::f32::consts::TAU;

type P = [f32; 3];

// Skin, hair & clothing palette (linear light, matching explorer.rs and mod.rs).
const SKIN_FAIR: Ink = ink([0.56, 0.35, 0.24], Stuff::Dull);
const SKIN_WARM: Ink = ink([0.48, 0.28, 0.18], Stuff::Dull);
const SKIN_TAN: Ink = ink([0.36, 0.20, 0.12], Stuff::Dull);
const SKIN_ROSY: Ink = ink([0.62, 0.30, 0.22], Stuff::Dull);
const LIP: Ink = ink([0.38, 0.15, 0.12], Stuff::Dull);
const EYE: Ink = ink([0.018, 0.016, 0.016], Stuff::Paint);
const EYE_WHITE: Ink = ink([0.78, 0.78, 0.76], Stuff::Dull);

const HAIR_BROWN: Ink = ink([0.085, 0.042, 0.018], Stuff::Dull);
const HAIR_DARK: Ink = ink([0.025, 0.020, 0.018], Stuff::Dull);
const HAIR_GREY: Ink = ink([0.42, 0.43, 0.44], Stuff::Dull);
const HAIR_WHITE: Ink = ink([0.76, 0.75, 0.72], Stuff::Dull);
const BEARD_CHESTNUT: Ink = ink([0.14, 0.062, 0.022], Stuff::Dull);

const BLACK: Ink = ink([0.022, 0.022, 0.025], Stuff::Dull);
const NAVY: Ink = ink([0.020, 0.042, 0.082], Stuff::Dull);
const DENIM: Ink = ink([0.055, 0.105, 0.195], Stuff::Dull);
const WORK_COAT: Ink = ink([0.22, 0.155, 0.088], Stuff::Dull);
const PLAID_RED: Ink = ink([0.52, 0.038, 0.028], Stuff::Dull);
const FLEECE: Ink = ink([0.74, 0.68, 0.56], Stuff::Dull);
const LEATHER: Ink = ink([0.25, 0.115, 0.042], Stuff::Dull);
const LEATHER_DARK: Ink = ink([0.11, 0.052, 0.024], Stuff::Dull);
const TEAL_SHIRT: Ink = ink([0.038, 0.22, 0.24], Stuff::Dull);
const MUSTARD: Ink = ink([0.76, 0.48, 0.035], Stuff::Dull);
const ORANGE_LENS: Ink = ink([0.85, 0.28, 0.018], Stuff::Glass);
const HIVIS: Ink = ink([0.74, 0.88, 0.028], Stuff::Paint);
const STRIPE_SILVER: Ink = ink([0.78, 0.81, 0.83], Stuff::Brushed);
const PINK: Ink = ink([0.84, 0.12, 0.38], Stuff::Shell);
const PINK_DARK: Ink = ink([0.54, 0.055, 0.22], Stuff::Shell);
const FUR_LIGHT: Ink = ink([0.56, 0.46, 0.34], Stuff::Dull);
const FUR_DARK: Ink = ink([0.22, 0.15, 0.095], Stuff::Dull);
const GOWN_PLUM: Ink = ink([0.34, 0.045, 0.085], Stuff::Dull);
const GOWN_CHECK: Ink = ink([0.14, 0.035, 0.095], Stuff::Dull);
const THERMAL_CREAM: Ink = ink([0.74, 0.70, 0.60], Stuff::Dull);
const THERMAL_STRIPE: Ink = ink([0.16, 0.26, 0.42], Stuff::Dull);
const WELLY_GREEN: Ink = ink([0.045, 0.24, 0.085], Stuff::Paint);
const WELLY_SOLE: Ink = ink([0.65, 0.46, 0.04], Stuff::Dull);
const PHONE_SCREEN: Ink = ink([0.45, 0.78, 1.0], Stuff::Tube);
const SCARF_GOLD: Ink = ink([0.84, 0.42, 0.03], Stuff::Dull);

/// Sew elliptical horizontal rings from bottom to top, closing both end caps.
fn sew(s: &mut Solid, sides: u32, rows: &[(f32, f32, f32, f32, f32, Ink)]) {
    let n = sides as usize;
    let rings: Vec<Vec<P>> = rows
        .iter()
        .map(|&(y, x, z, w, d, _)| {
            (0..n)
                .map(|i| {
                    let (a, b) = (TAU * i as f32 / sides as f32).sin_cos();
                    [x + w * a, y, z + d * b]
                })
                .collect()
        })
        .collect();
    for (pair, row) in rings.windows(2).zip(rows) {
        let first = s.corners.len() as u32;
        for ring in [&pair[0], &pair[1]] {
            for i in 0..n {
                let across = super::shape::sub(ring[(i + 1) % n], ring[(i + n - 1) % n]);
                let normal = super::shape::unit(super::shape::cross(across, super::shape::sub(pair[1][i], pair[0][i])));
                s.corner(ring[i], normal, &row.5, Joint::Fixed);
            }
        }
        let nu = sides;
        for i in 0..nu {
            let j = (i + 1) % nu;
            s.indices.extend([i, j, j + nu, i, j + nu, i + nu].map(|k| first + k));
        }
    }
    let mid = rows[rows.len() / 2];
    let inside = [mid.1, mid.0, mid.2];
    s.face(&rings[0], inside, &rows[0].5);
    s.face(&rings[rings.len() - 1], inside, &rows[rows.len() - 1].5);
}

#[derive(Clone, Copy)]
struct FaceSpec {
    y_chin: f32,
    head_w: f32,
    head_d: f32,
    head_h: f32,
    skin: Ink,
    brow: Ink,
    nose_len: f32,
    nose_w: f32,
    brow_thick: f32,
    chin_out: f32,
    rosy: bool,
}

/// Sculpted friendly head & face with exaggerated nose, brows, chin, eyes, ears and smile.
fn head_and_face(s: &mut Solid, f: FaceSpec, lod: Lod) {
    let sides = match lod { Lod::Near => 12, Lod::Middle => 7, Lod::Far => 5 };
    let y0 = f.y_chin;
    let h = f.head_h;
    if lod == Lod::Far {
        // Compact 4-sided head & nose silhouette for distant views (<= 300 tris total).
        sew(
            s,
            4,
            &[
                (y0, 0.0, 0.015, f.head_w * 0.72, f.head_d * 0.75, f.skin),
                (y0 + h * 0.55, 0.0, 0.015, f.head_w, f.head_d, f.skin),
                (y0 + h, 0.0, 0.0, f.head_w * 0.55, f.head_d * 0.55, f.skin),
            ],
        );
        let front_z = 0.015 + f.head_d;
        s.block([-f.nose_w, y0 + h * 0.40, front_z - 0.01], [f.nose_w, y0 + h * 0.50, front_z + f.nose_len], &f.skin);
        return;
    }
    // Neck
    sew(
        s,
        sides.min(8),
        &[
            (y0 - 0.06, 0.0, 0.0, f.head_w * 0.56, f.head_d * 0.54, f.skin),
            (y0 + 0.02, 0.0, 0.01, f.head_w * 0.54, f.head_d * 0.52, f.skin),
        ],
    );
    // Head oval with prominent chin at lower front
    sew(
        s,
        sides,
        &[
            (y0, 0.0, 0.018 + f.chin_out, f.head_w * 0.58, f.head_d * 0.62, f.skin),
            (y0 + h * 0.22, 0.0, 0.020, f.head_w * 0.90, f.head_d * 0.94, f.skin),
            (y0 + h * 0.52, 0.0, 0.015, f.head_w, f.head_d, f.skin),
            (y0 + h * 0.78, 0.0, 0.008, f.head_w * 0.94, f.head_d * 0.96, f.skin),
            (y0 + h, 0.0, 0.0, f.head_w * 0.48, f.head_d * 0.50, f.skin),
        ],
    );
    let front_z = 0.015 + f.head_d;
    let y_eye = y0 + h * 0.54;
    let y_brow = y0 + h * 0.64;
    let y_nose = y0 + h * 0.44;
    let y_mouth = y0 + h * 0.23;

    // Prominent character nose (always present, even in Far silhouette).
    s.limb(
        [0.0, y_nose + 0.024, front_z - 0.012],
        [0.0, y_nose - 0.010, front_z + f.nose_len],
        [f.nose_w * 0.75, f.nose_w],
        &f.skin,
    );

    if lod == Lod::Far {
        // Simple brow bar so faces still read warmly from afar.
        s.block([-f.head_w * 0.58, y_brow - 0.008, front_z - 0.01], [f.head_w * 0.58, y_brow + f.brow_thick, front_z + 0.012], &f.brow);
        return;
    }

    // Friendly expressive brows, eyes with whites, warm smiling mouth, chin bump and ears.
    for side in [-1.0_f32, 1.0] {
        let ex = side * f.head_w * 0.37;
        // Brow ridge
        s.limb(
            [ex - side * 0.022, y_brow - 0.002, front_z - 0.004],
            [ex + side * 0.024, y_brow + 0.006, front_z - 0.012],
            [f.brow_thick; 2],
            &f.brow,
        );
        // Eye (dark pupil over tiny sclera pad)
        let z_eye = front_z - 0.005;
        if lod == Lod::Near {
            s.face(
                &[
                    [ex - 0.015, y_eye - 0.010, z_eye],
                    [ex + 0.015, y_eye - 0.010, z_eye],
                    [ex + 0.015, y_eye + 0.011, z_eye],
                    [ex - 0.015, y_eye + 0.011, z_eye],
                ],
                [0.0, y_eye, 0.0],
                &EYE_WHITE,
            );
        }
        s.face(
            &[
                [ex - 0.009, y_eye - 0.008, z_eye + 0.004],
                [ex + 0.009, y_eye - 0.008, z_eye + 0.004],
                [ex + 0.009, y_eye + 0.009, z_eye + 0.004],
                [ex - 0.009, y_eye + 0.009, z_eye + 0.004],
            ],
            [0.0, y_eye, 0.0],
            &EYE,
        );
        // Ears
        if lod == Lod::Near {
            sphere(s, [side * (f.head_w + 0.008), y_nose + 0.012, 0.004], 0.016, 0.028, 0.020, 6, 4, &f.skin);
            if f.rosy {
                sphere(s, [side * f.head_w * 0.52, y_nose - 0.012, front_z - 0.024], 0.024, 0.018, 0.014, 6, 3, &SKIN_ROSY);
            }
        }
    }
    // Warm friendly curved smile (two upward segments)
    let zm = front_z - 0.006;
    s.limb([-0.030, y_mouth + 0.007, zm - 0.004], [0.0, y_mouth - 0.003, zm + 0.004], [0.006; 2], &LIP);
    s.limb([0.0, y_mouth - 0.003, zm + 0.004], [0.030, y_mouth + 0.007, zm - 0.004], [0.006; 2], &LIP);
    if f.chin_out > 0.010 && lod == Lod::Near {
        sphere(s, [0.0, y0 + 0.018, front_z - 0.010 + f.chin_out], 0.028, 0.022, 0.024, 6, 4, &f.skin);
    }
}

/// Build articulated pair of legs with boots (joint 13 via `explorer::rig`).
#[allow(clippy::too_many_arguments)]
fn legs(s: &mut Solid, lod: Lod, hip_x: f32, leg_r: f32, boot_h: f32, boot: Ink, sole: Ink, trouser: Ink, stripe: Option<Ink>) {
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
    for h in [-1.0_f32, 1.0] {
        let x = h * hip_x;
        s.moves(Joint::Leg { hip: [x, 0.86, 0.0], late: if h > 0.0 { 0.5 } else { 0.0 } });
        if lod == Lod::Far {
            s.limb([x, 0.88, 0.0], [x, boot_h, 0.0], [leg_r * 1.10, leg_r * 0.94], &trouser);
            s.limb([x, boot_h, 0.0], [x, 0.0, 0.03], [leg_r * 0.92, leg_r * 0.95], &boot);
            continue;
        }
        // Boot + foot toe
        sew(
            s,
            sides,
            &[
                (0.0, x, 0.048, leg_r * 0.92, 0.145, sole),
                (0.045, x, 0.048, leg_r * 0.95, 0.150, boot),
                (boot_h * 0.55, x, 0.012, leg_r * 0.88, 0.100, boot),
                (boot_h, x, 0.0, leg_r * 0.92, leg_r * 0.96, boot),
            ],
        );
        // Shin, knee, thigh
        let r_mid = if let Some(st) = stripe { st } else { trouser };
        sew(
            s,
            sides,
            &[
                (boot_h, x, 0.0, leg_r * 0.94, leg_r * 0.98, r_mid),
                (boot_h + 0.07, x, 0.004, leg_r * 0.94, leg_r * 0.98, trouser),
                (0.47, x, 0.012, leg_r * 0.96, leg_r * 1.02, trouser),
                (0.68, x, 0.004, leg_r * 1.12, leg_r * 1.16, trouser),
                (0.88, x, 0.0, leg_r * 1.10, leg_r * 1.14, trouser),
            ],
        );
    }
    s.moves(Joint::Fixed);
}

/// Build articulated pair of arms with mittens/gloves/hands (joints 14/15 via `explorer::rig`).
#[allow(clippy::too_many_arguments)]
fn arms(s: &mut Solid, lod: Lod, sh_x: f32, sh_y: f32, arm_len: f32, arm_r: f32, sleeve: Ink, cuff: Ink, hand: Ink) {
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
    for h in [-1.0_f32, 1.0] {
        let sx = h * sh_x;
        let wx = h * (sh_x + 0.075);
        s.moves(Joint::Arm { from: [sx, sh_y, 0.0], right: h > 0.0 });
        let y_hand = sh_y - arm_len;
        if lod == Lod::Far {
            s.limb([sx, sh_y, 0.0], [wx, y_hand + 0.08, 0.01], [arm_r, arm_r * 0.80], &sleeve);
            s.limb([wx, y_hand + 0.08, 0.01], [wx, y_hand, 0.02], [arm_r * 0.72; 2], &hand);
            continue;
        }
        let y_wrist = y_hand + 0.11;
        let y_elbow = sh_y - arm_len * 0.44;
        sew(
            s,
            sides,
            &[
                (y_hand, wx, 0.020, arm_r * 0.65, arm_r * 0.80, hand),
                (y_wrist, wx, 0.006, arm_r * 0.80, arm_r * 0.84, cuff),
                (y_wrist + 0.06, wx, 0.0, arm_r * 0.92, arm_r * 0.96, sleeve),
                (y_elbow, (sx + wx) * 0.5, -0.020, arm_r * 1.00, arm_r * 1.04, sleeve),
                (sh_y - 0.04, sx + h * 0.02, 0.0, arm_r * 1.12, arm_r * 1.15, sleeve),
                (sh_y + 0.05, sx - h * 0.02, 0.0, arm_r * 0.72, arm_r * 0.78, sleeve),
            ],
        );
    }
    s.moves(Joint::Fixed);
}

// ---------------------------------------------------------------------------
// 1. Driver 1 (Man): Big beard & plaid trapper cap with ear flaps (Pickup driver)
// ---------------------------------------------------------------------------

pub fn driver_beard(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    legs(&mut s, lod, 0.112, 0.095, 0.22, LEATHER, BLACK, DENIM, None);
    arms(&mut s, lod, 0.245, 1.42, 0.62, 0.084, WORK_COAT, PLAID_RED, LEATHER_DARK);
    // Stocky broad chore-coat torso with red flannel collar, leather belt & work pockets
    sew(
        &mut s,
        sides,
        &[
            (0.78, 0.0, 0.0, 0.255, 0.185, WORK_COAT),
            (0.92, 0.0, 0.0, 0.252, 0.182, LEATHER_DARK),
            (0.98, 0.0, 0.0, 0.248, 0.180, WORK_COAT),
            (1.14, 0.0, 0.01, 0.245, 0.178, WORK_COAT),
            (1.36, 0.0, 0.0, 0.270, 0.182, WORK_COAT),
            (1.48, 0.0, 0.0, 0.195, 0.145, PLAID_RED),
        ],
    );
    if lod != Lod::Far {
        // Coat front placket & twin chest pockets
        s.block([-0.022, 0.80, 0.175], [0.022, 1.40, 0.192], &LEATHER_DARK);
        for h in [-1.0_f32, 1.0] {
            s.block([h * 0.12 - 0.055, 1.14, 0.165], [h * 0.12 + 0.055, 1.27, 0.192], &LEATHER);
        }
    }
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.54,
            head_w: 0.122,
            head_d: 0.130,
            head_h: 0.26,
            skin: SKIN_WARM,
            brow: BEARD_CHESTNUT,
            nose_len: 0.044,
            nose_w: 0.022,
            brow_thick: 0.014,
            chin_out: 0.012,
            rosy: true,
        },
        lod,
    );
    // Huge full bushy chestnut beard cascading down over the chest!
    sew(
        &mut s,
        sides.min(8),
        &[
            (1.34, 0.0, 0.105, 0.055, 0.050, BEARD_CHESTNUT),
            (1.44, 0.0, 0.102, 0.108, 0.075, BEARD_CHESTNUT),
            (1.54, 0.0, 0.088, 0.132, 0.088, BEARD_CHESTNUT),
            (1.62, 0.0, 0.068, 0.128, 0.076, BEARD_CHESTNUT),
        ],
    );
    // Wide moustache across the upper lip
    if lod != Lod::Far {
        s.limb([-0.065, 1.608, 0.145], [0.0, 1.625, 0.165], [0.018; 2], &BEARD_CHESTNUT);
        s.limb([0.0, 1.625, 0.165], [0.065, 1.608, 0.145], [0.018; 2], &BEARD_CHESTNUT);
    }
    // Red lumberjack trapper cap with cream fleece brow & big floppy ear flaps!
    sew(
        &mut s,
        sides,
        &[
            (1.70, 0.0, 0.010, 0.132, 0.142, PLAID_RED),
            (1.79, 0.0, 0.004, 0.138, 0.146, PLAID_RED),
            (1.86, 0.0, 0.0, 0.095, 0.105, PLAID_RED),
        ],
    );
    // Turned-up fleece front flap + short cap peak
    s.block([-0.105, 1.71, 0.120], [0.105, 1.79, 0.165], &FLEECE);
    s.face(&[[-0.10, 1.71, 0.14], [0.10, 1.71, 0.14], [0.08, 1.69, 0.24], [-0.08, 1.69, 0.24]], [0.0, 1.60, 0.0], &BLACK);
    // Big floppy fur-lined ear flaps hanging beside the beard!
    for h in [-1.0_f32, 1.0] {
        s.limb([h * 0.128, 1.73, 0.01], [h * 0.158, 1.54, 0.02], [0.036, 0.044], &PLAID_RED);
        if lod != Lod::Far {
            s.limb([h * 0.115, 1.71, 0.015], [h * 0.140, 1.55, 0.025], [0.028, 0.034], &FLEECE);
        }
    }
    rig(s)
}

// ---------------------------------------------------------------------------
// 2. Driver 2 (Woman): Long grey plait & heavy leather welding apron (Buggy driver)
// ---------------------------------------------------------------------------

pub fn driver_welder(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    legs(&mut s, lod, 0.098, 0.084, 0.20, BLACK, IRON_SOLE, DENIM, None);
    arms(&mut s, lod, 0.215, 1.38, 0.58, 0.074, TEAL_SHIRT, LEATHER, LEATHER_DARK);
    // Capable torso in teal flannel work shirt
    sew(
        &mut s,
        sides,
        &[
            (0.80, 0.0, 0.0, 0.215, 0.155, TEAL_SHIRT),
            (1.06, 0.0, 0.0, 0.195, 0.148, TEAL_SHIRT),
            (1.34, 0.0, 0.0, 0.228, 0.158, TEAL_SHIRT),
            (1.44, 0.0, 0.0, 0.145, 0.122, TEAL_SHIRT),
        ],
    );
    // Heavy tan leather welding apron covering chest down to mid-thigh!
    let inside = [0.0, 1.05, 0.0];
    s.skin(
        [if lod == Lod::Near { 6 } else { 4 }, 3],
        |i, j| {
            let u = i as f32 / if lod == Lod::Near { 6.0 } else { 4.0 } * 2.0 - 1.0;
            let (y, w, z) = [(0.62, 0.23, 0.165), (0.86, 0.22, 0.175), (1.16, 0.20, 0.172), (1.36, 0.15, 0.152)][j as usize];
            [u * w, y, z - 0.055 * u * u]
        },
        inside,
        &LEATHER,
    );
    // Apron leather neck loop, waist strap & tool pocket
    if lod != Lod::Far {
        for h in [-1.0_f32, 1.0] {
            s.limb([h * 0.13, 1.35, 0.12], [h * 0.09, 1.46, -0.04], [0.015; 2], &LEATHER_DARK);
        }
        sew(&mut s, sides, &[(0.95, 0.0, 0.0, 0.215, 0.172, LEATHER_DARK), (0.99, 0.0, 0.0, 0.215, 0.172, LEATHER_DARK)]);
        s.block([-0.085, 1.05, 0.165], [0.085, 1.19, 0.190], &LEATHER_DARK);
    }
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.50,
            head_w: 0.106,
            head_d: 0.118,
            head_h: 0.245,
            skin: SKIN_FAIR,
            brow: HAIR_GREY,
            nose_len: 0.036,
            nose_w: 0.015,
            brow_thick: 0.009,
            chin_out: 0.014,
            rosy: true,
        },
        lod,
    );
    // Silver-grey parted hair cap + thick long grey plait hanging over her left shoulder!
    sew(
        &mut s,
        sides,
        &[
            (1.64, 0.0, -0.020, 0.118, 0.126, HAIR_GREY),
            (1.73, 0.0, -0.008, 0.120, 0.128, HAIR_GREY),
            (1.78, 0.0, -0.005, 0.082, 0.092, HAIR_GREY),
        ],
    );
    // Long thick braided plait: curves clearly forward over her left shoulder & chest!
    let plait: [(P, f32); 7] = [
        ([-0.05, 1.62, -0.10], 0.048),
        ([-0.12, 1.52, -0.06], 0.046),
        ([-0.16, 1.42, 0.04], 0.044),
        ([-0.17, 1.32, 0.13], 0.042),
        ([-0.16, 1.22, 0.17], 0.039),
        ([-0.15, 1.12, 0.18], 0.035),
        ([-0.14, 1.03, 0.18], 0.024),
    ];
    if lod == Lod::Far {
        s.limb(plait[0].0, plait[3].0, [0.044, 0.040], &HAIR_GREY);
        s.limb(plait[3].0, plait[6].0, [0.040, 0.024], &HAIR_GREY);
    } else if lod == Lod::Middle {
        for w in plait.windows(2) {
            s.limb(w[0].0, w[1].0, [w[0].1, w[1].1], &HAIR_GREY);
        }
        s.block([-0.17, 1.09, 0.09], [-0.11, 1.15, 0.15], &PLAID_RED);
    } else {
        for (idx, &(c, r)) in plait.iter().enumerate() {
            let mat = if idx == 5 { &PLAID_RED } else { &HAIR_GREY };
            sphere(&mut s, c, r, r * 1.15, r, 6, 3, mat);
        }
    }
    rig(s)
}

const IRON_SOLE: Ink = ink([0.08, 0.078, 0.075], Stuff::Dull);

// ---------------------------------------------------------------------------
// 3. Driver 3 (Woman): Very tall and thin with big ski goggles (Snowmobile rider)
// ---------------------------------------------------------------------------

pub fn driver_goggles(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    // Slender legs & arms; tall elongated upper body reaching ~2.00 m!
    legs(&mut s, lod, 0.086, 0.068, 0.22, NAVY, MUSTARD, NAVY, None);
    arms(&mut s, lod, 0.185, 1.52, 0.68, 0.060, MUSTARD, TEAL_SHIRT, BLACK);
    // Tall slender torso in striped retro knit jumper
    sew(
        &mut s,
        sides,
        &[
            (0.84, 0.0, 0.0, 0.158, 0.118, MUSTARD),
            (1.04, 0.0, 0.0, 0.150, 0.114, TEAL_SHIRT),
            (1.22, 0.0, 0.0, 0.162, 0.120, MUSTARD),
            (1.40, 0.0, 0.0, 0.178, 0.126, PLAID_RED),
            (1.56, 0.0, 0.0, 0.155, 0.114, MUSTARD),
            (1.63, 0.0, 0.0, 0.095, 0.088, TEAL_SHIRT),
        ],
    );
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.66,
            head_w: 0.100,
            head_d: 0.114,
            head_h: 0.25,
            skin: SKIN_TAN,
            brow: HAIR_DARK,
            nose_len: 0.040,
            nose_w: 0.015,
            brow_thick: 0.009,
            chin_out: 0.008,
            rosy: true,
        },
        lod,
    );
    // Dark wavy hair tucked under tall striped knit beanie with pom-pom (crown reaches 2.00 m!)
    sew(
        &mut s,
        sides,
        &[
            (1.81, 0.0, 0.005, 0.110, 0.124, TEAL_SHIRT),
            (1.89, 0.0, 0.0, 0.106, 0.120, MUSTARD),
            (1.95, 0.0, -0.005, 0.068, 0.075, PLAID_RED),
        ],
    );
    if lod != Lod::Far {
        // Soft dark hair framing back of neck beneath beanie
        sew(&mut s, sides, &[(1.65, 0.0, -0.06, 0.095, 0.065, HAIR_DARK), (1.80, 0.0, -0.04, 0.105, 0.082, HAIR_DARK)]);
    }
    if lod == Lod::Far {
        s.block([-0.04, 1.94, -0.05], [0.04, 2.01, 0.03], &FLEECE);
    } else {
        sphere(&mut s, [0.0, 1.985, -0.010], 0.044, 0.044, 0.044, if lod == Lod::Near { 8 } else { 5 }, 3, &FLEECE);
    }
    // Big wrap-around orange-lensed ski goggles + thick strap!
    let gog_steps = match lod { Lod::Near => 12, Lod::Middle => 6, Lod::Far => 4 };
    let y_g = 1.795;
    s.skin(
        [gog_steps, 1],
        |i, j| {
            let a = (2.0 * i as f32 / gog_steps as f32 - 1.0) * 1.18;
            let (sn, cs) = a.sin_cos();
            let y = y_g - 0.042 + 0.084 * j as f32;
            [sn * 0.118, y, 0.015 + cs * 0.132]
        },
        [0.0, y_g, 0.0],
        &BLACK,
    );
    s.skin(
        [gog_steps, 1],
        |i, j| {
            let a = (2.0 * i as f32 / gog_steps as f32 - 1.0) * 1.04;
            let (sn, cs) = a.sin_cos();
            let y = y_g - 0.032 + 0.064 * j as f32;
            [sn * 0.116, y, 0.022 + cs * 0.136]
        },
        [0.0, y_g, 0.0],
        &ORANGE_LENS,
    );
    // Goggle strap wrapping behind the head
    sew(&mut s, sides, &[(y_g - 0.018, 0.0, -0.005, 0.108, 0.124, BLACK), (y_g + 0.018, 0.0, -0.005, 0.108, 0.124, BLACK)]);
    rig(s)
}

// ---------------------------------------------------------------------------
// 4. Driver 4 (Man): Round, in a hi-vis overall, with a big moustache (Kart driver)
// ---------------------------------------------------------------------------

pub fn driver_hivis(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 12, Lod::Middle => 6, Lod::Far => 4 };
    // Sturdy wide-set legs in hi-vis overall with silver reflective ankle cuffs
    legs(&mut s, lod, 0.126, 0.106, 0.19, BLACK, IRON_SOLE, HIVIS, Some(STRIPE_SILVER));
    arms(&mut s, lod, 0.295, 1.38, 0.56, 0.092, HIVIS, STRIPE_SILVER, BLACK);
    // Unmistakably round jolly barrel torso in hi-vis yellow overall with double reflective bands!
    sew(
        &mut s,
        sides,
        &[
            (0.76, 0.0, 0.020, 0.305, 0.250, HIVIS),
            (0.96, 0.0, 0.045, 0.325, 0.278, HIVIS),
            (1.03, 0.0, 0.048, 0.328, 0.280, STRIPE_SILVER),
            (1.10, 0.0, 0.042, 0.320, 0.270, HIVIS),
            (1.24, 0.0, 0.022, 0.305, 0.242, STRIPE_SILVER),
            (1.31, 0.0, 0.016, 0.290, 0.228, HIVIS),
            (1.42, 0.0, 0.005, 0.220, 0.168, HIVIS),
            (1.49, 0.0, 0.0, 0.145, 0.132, NAVY),
        ],
    );
    // Vertical dark overall zip down the proud belly
    if lod != Lod::Far {
        s.limb([0.0, 0.80, 0.282], [0.0, 1.44, 0.182], [0.010; 2], &NAVY);
    }
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.50,
            head_w: 0.130,
            head_d: 0.134,
            head_h: 0.255,
            skin: SKIN_FAIR,
            brow: HAIR_BROWN,
            nose_len: 0.046,
            nose_w: 0.026,
            brow_thick: 0.014,
            chin_out: 0.010,
            rosy: true,
        },
        lod,
    );
    // Big sweeping walrus/handlebar moustache!
    for h in [-1.0_f32, 1.0] {
        s.limb([0.0, 1.592, 0.168], [h * 0.068, 1.584, 0.152], [0.022, 0.018], &HAIR_BROWN);
        s.limb([h * 0.068, 1.584, 0.152], [h * 0.105, 1.564, 0.125], [0.016, 0.010], &HAIR_BROWN);
    }
    // Soft rounded horseshoe hair fringe around the sides & back of a cheerful balding dome
    if lod == Lod::Far {
        s.block([-0.140, 1.61, -0.120], [0.140, 1.67, -0.02], &HAIR_BROWN);
    } else {
        let tufts: &[(f32, f32, f32, f32)] = if lod == Lod::Near {
            &[(-0.118, -0.012, 0.034, 0.056), (0.118, -0.012, 0.034, 0.056), (-0.072, -0.095, 0.048, 0.044), (0.072, -0.095, 0.048, 0.044), (0.0, -0.114, 0.056, 0.042)]
        } else {
            &[(-0.116, -0.020, 0.036, 0.062), (0.116, -0.020, 0.036, 0.062), (0.0, -0.105, 0.088, 0.046)]
        };
        let segs = if lod == Lod::Near { 7 } else { 5 };
        for &(cx, cz, rx, rz) in tufts {
            sphere(&mut s, [cx, 1.645, cz], rx, 0.044, rz, segs, 3, &HAIR_BROWN);
        }
    }
    rig(s)
}

// ---------------------------------------------------------------------------
// 5. Driver 5 (Woman): Young, in a bright pink snowsuit & fluffy fur hat (Quad rider)
// ---------------------------------------------------------------------------

pub fn driver_snowsuit(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    // Compact energetic build in quilted pink snowsuit & white snow boots
    legs(&mut s, lod, 0.095, 0.088, 0.22, FLEECE, BLACK, PINK, Some(PINK_DARK));
    arms(&mut s, lod, 0.212, 1.32, 0.54, 0.080, PINK, FLEECE, PINK_DARK);
    // Puffy baffled magenta-pink one-piece snowsuit torso
    sew(
        &mut s,
        sides,
        &[
            (0.76, 0.0, 0.0, 0.220, 0.168, PINK),
            (0.92, 0.0, 0.0, 0.232, 0.178, PINK_DARK),
            (1.06, 0.0, 0.0, 0.224, 0.172, PINK),
            (1.22, 0.0, 0.0, 0.242, 0.180, PINK),
            (1.33, 0.0, 0.0, 0.222, 0.164, FLEECE),
            (1.40, 0.0, 0.0, 0.140, 0.126, PINK_DARK),
        ],
    );
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.44,
            head_w: 0.104,
            head_d: 0.114,
            head_h: 0.235,
            skin: SKIN_WARM,
            brow: HAIR_DARK,
            nose_len: 0.030,
            nose_w: 0.015,
            brow_thick: 0.008,
            chin_out: 0.006,
            rosy: true,
        },
        lod,
    );
    // Big fluffy round cream-and-brown fur cossack/ushanka hat framing her face!
    sew(
        &mut s,
        sides,
        &[
            (1.59, 0.0, 0.005, 0.145, 0.155, FUR_LIGHT),
            (1.68, 0.0, 0.0, 0.162, 0.170, FUR_LIGHT),
            (1.77, 0.0, 0.0, 0.154, 0.162, FUR_DARK),
            (1.81, 0.0, 0.0, 0.108, 0.115, PINK_DARK),
        ],
    );
    // Soft rounded dark hair bob framing the back & sides beneath the fur hat
    if lod != Lod::Far {
        sew(
            &mut s,
            sides,
            &[
                (1.44, 0.0, -0.045, 0.118, 0.088, HAIR_DARK),
                (1.52, 0.0, -0.035, 0.124, 0.098, HAIR_DARK),
                (1.60, 0.0, -0.020, 0.122, 0.105, HAIR_DARK),
            ],
        );
    }
    rig(s)
}

// ---------------------------------------------------------------------------
// 6. Driver 6 (Old Man): Dressing gown over thermals & rubber boots (RC owner)
// ---------------------------------------------------------------------------

pub fn driver_gown(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 10, Lod::Middle => 6, Lod::Far => 4 };
    // Tall moss-green rubber wellington boots (up to y = 0.38!) + striped cream/blue thermals
    legs(&mut s, lod, 0.100, 0.082, 0.38, WELLY_GREEN, WELLY_SOLE, THERMAL_CREAM, Some(THERMAL_STRIPE));
    arms(&mut s, lod, 0.215, 1.35, 0.56, 0.082, GOWN_PLUM, GOWN_CHECK, SKIN_FAIR);
    // Long belted burgundy/plum plaid wool dressing gown hanging down to mid-thigh (y = 0.62)!
    sew(
        &mut s,
        sides,
        &[
            (0.62, 0.0, 0.0, 0.245, 0.205, GOWN_PLUM),
            (0.76, 0.0, 0.0, 0.238, 0.195, GOWN_CHECK),
            (0.94, 0.0, 0.01, 0.232, 0.190, GOWN_PLUM),
            (1.01, 0.0, 0.01, 0.235, 0.195, THERMAL_CREAM),
            (1.06, 0.0, 0.01, 0.228, 0.188, GOWN_PLUM),
            (1.26, 0.0, 0.0, 0.236, 0.178, GOWN_CHECK),
            (1.38, 0.0, 0.0, 0.220, 0.162, GOWN_PLUM),
            (1.44, 0.0, 0.0, 0.135, 0.125, GOWN_PLUM),
        ],
    );
    // Wide shawl collar & dangling dressing-gown sash ends!
    if lod != Lod::Far {
        for h in [-1.0_f32, 1.0] {
            s.limb([h * 0.09, 1.44, 0.07], [0.0, 1.18, 0.185], [0.032, 0.024], &GOWN_CHECK);
            s.limb([h * 0.04, 0.99, 0.195], [h * 0.07, 0.72, 0.205], [0.018; 2], &THERMAL_CREAM);
        }
    }
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.48,
            head_w: 0.114,
            head_d: 0.124,
            head_h: 0.25,
            skin: SKIN_FAIR,
            brow: HAIR_WHITE,
            nose_len: 0.048,
            nose_w: 0.022,
            brow_thick: 0.015,
            chin_out: 0.018,
            rosy: true,
        },
        lod,
    );
    // Soft curved white hair fringe around the sides & back of a shiny bald crown!
    if lod == Lod::Far {
        s.block([-0.132, 1.59, -0.120], [0.132, 1.65, -0.02], &HAIR_WHITE);
    } else {
        let tufts: &[(f32, f32, f32, f32)] = if lod == Lod::Near {
            &[(-0.110, -0.015, 0.034, 0.052), (0.110, -0.015, 0.034, 0.052), (-0.066, -0.092, 0.044, 0.040), (0.066, -0.092, 0.044, 0.040), (0.0, -0.108, 0.052, 0.038)]
        } else {
            &[(-0.108, -0.020, 0.036, 0.058), (0.108, -0.020, 0.036, 0.058), (0.0, -0.100, 0.082, 0.044)]
        };
        let segs = if lod == Lod::Near { 7 } else { 5 };
        for &(cx, cz, rx, rz) in tufts {
            sphere(&mut s, [cx, 1.625, cz], rx, 0.042, rz, segs, 3, &HAIR_WHITE);
        }
    }
    rig(s)
}

// ---------------------------------------------------------------------------
// Crowd People in Three Poses (cheering, warming hands, holding glowing phone)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CrowdPose {
    Cheer,
    Warm,
    Phone,
}

/// Spectator wearing a winter coat coloured by `Body.tint` (`own(1.0)`), boots, hat,
/// scarf and friendly face, posed to cheer, warm hands over the fire drum, or hold
/// up a telephone whose little screen glows (`Stuff::Tube`).
pub fn crowd(pose: CrowdPose, lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod { Lod::Near => 8, Lod::Middle => 5, Lod::Far => 4 };
    let coat = own(1.0, Stuff::Dull);
    let trim = own(0.55, Stuff::Dull);
    let hat = match pose {
        CrowdPose::Cheer => SCARF_GOLD,
        CrowdPose::Warm => trim,
        CrowdPose::Phone => NAVY,
    };

    // Standing winter boots & trousers
    for h in [-1.0_f32, 1.0] {
        let x = h * 0.105;
        s.block([x - 0.055, 0.0, -0.08], [x + 0.055, 0.10, 0.17], &BLACK);
        cyl(&mut s, [x, 0.09, 0.0], [x, 0.85, 0.0], 0.072, 0.088, sides, &DENIM, false, false);
    }

    // Winter parka torso (slight forward lean for Warming pose)
    let lean_z = if pose == CrowdPose::Warm { 0.08 } else { 0.0 };
    sew(
        &mut s,
        sides,
        &[
            (0.76, 0.0, 0.0, 0.225, 0.165, coat),
            (1.08, 0.0, lean_z * 0.5, 0.220, 0.165, coat),
            (1.38, 0.0, lean_z, 0.240, 0.168, coat),
            (1.48, 0.0, lean_z, 0.155, 0.132, SCARF_GOLD),
        ],
    );

    // Friendly head with nose & brows
    s.shift = [0.0, 0.0, lean_z];
    head_and_face(
        &mut s,
        FaceSpec {
            y_chin: 1.50,
            head_w: 0.108,
            head_d: 0.118,
            head_h: 0.24,
            skin: match pose {
                CrowdPose::Cheer => SKIN_WARM,
                CrowdPose::Warm => SKIN_FAIR,
                CrowdPose::Phone => SKIN_TAN,
            },
            brow: HAIR_DARK,
            nose_len: 0.036,
            nose_w: 0.017,
            brow_thick: 0.010,
            chin_out: 0.008,
            rosy: true,
        },
        lod,
    );
    // Winter beanie / hood / peaked cap
    sew(
        &mut s,
        sides,
        &[
            (1.66, 0.0, 0.004, 0.118, 0.128, hat),
            (1.75, 0.0, 0.0, 0.114, 0.122, hat),
            (1.80, 0.0, 0.0, 0.068, 0.074, hat),
        ],
    );
    if pose == CrowdPose::Cheer && lod != Lod::Far {
        sphere(&mut s, [0.0, 1.83, 0.0], 0.036, 0.036, 0.036, 6, 3, &FLEECE);
    } else if pose == CrowdPose::Phone {
        s.face(&[[-0.09, 1.67, 0.11], [0.09, 1.67, 0.11], [0.07, 1.65, 0.21], [-0.07, 1.65, 0.21]], [0.0, 1.58, 0.0], &NAVY);
    }
    s.shift = [0.0; 3];

    // Arms & held prop according to the three crowd poses!
    match pose {
        CrowdPose::Cheer => {
            // Both arms thrown high in a celebratory V!
            for h in [-1.0_f32, 1.0] {
                let sh = [h * 0.22, 1.38, 0.0];
                let el = [h * 0.36, 1.58, 0.06];
                let ha = [h * 0.44, 1.84, 0.10];
                cyl(&mut s, sh, el, 0.074, 0.064, sides, &coat, true, true);
                cyl(&mut s, el, ha, 0.062, 0.052, sides, &coat, false, false);
                sphere(&mut s, [ha[0], ha[1] + 0.04, ha[2]], 0.052, 0.058, 0.048, sides, 3, &BLACK);
            }
        }
        CrowdPose::Warm => {
            // Leaning forward, both hands stretched out palms-open toward the fire barrel!
            for h in [-1.0_f32, 1.0] {
                let sh = [h * 0.22, 1.36, lean_z];
                let el = [h * 0.24, 1.14, lean_z + 0.18];
                let ha = [h * 0.11, 1.16, lean_z + 0.42];
                cyl(&mut s, sh, el, 0.074, 0.064, sides, &coat, true, true);
                cyl(&mut s, el, ha, 0.062, 0.050, sides, &coat, false, false);
                s.block([ha[0] - 0.045, ha[1] - 0.042, ha[2] - 0.02], [ha[0] + 0.045, ha[1] + 0.052, ha[2] + 0.075], &BLACK);
            }
        }
        CrowdPose::Phone => {
            // Left arm relaxed at hip; right arm raised holding up a telephone with a glowing screen!
            cyl(&mut s, [-0.22, 1.38, 0.0], [-0.28, 1.12, 0.02], 0.070, 0.060, sides, &coat, true, true);
            cyl(&mut s, [-0.28, 1.12, 0.02], [-0.25, 0.88, 0.05], 0.058, 0.048, sides, &coat, false, true);
            let sh = [0.22, 1.38, 0.0];
            let el = [0.26, 1.24, 0.22];
            let ha = [0.16, 1.54, 0.36];
            cyl(&mut s, sh, el, 0.070, 0.060, sides, &coat, true, true);
            cyl(&mut s, el, ha, 0.058, 0.048, sides, &coat, false, true);
            // Dark phone case in hand + bright glowing blue-white screen facing back toward the viewer!
            s.block([ha[0] - 0.052, ha[1] + 0.01, ha[2] - 0.012], [ha[0] + 0.052, ha[1] + 0.165, ha[2] + 0.014], &BLACK);
            s.face(
                &[
                    [ha[0] - 0.044, ha[1] + 0.020, ha[2] - 0.016],
                    [ha[0] + 0.044, ha[1] + 0.020, ha[2] - 0.016],
                    [ha[0] + 0.044, ha[1] + 0.155, ha[2] - 0.016],
                    [ha[0] - 0.044, ha[1] + 0.155, ha[2] - 0.016],
                ],
                [ha[0], ha[1] + 0.08, ha[2] + 0.2],
                &PHONE_SCREEN,
            );
            // Faint screen glow rim visible from front quarter too so you can read the phone from any angle
            s.block([ha[0] - 0.046, ha[1] + 0.022, ha[2] - 0.017], [ha[0] + 0.046, ha[1] + 0.152, ha[2] - 0.013], &PHONE_SCREEN);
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
    fn all_six_drivers_use_the_explorer_rig_and_stand_on_the_ground() {
        type Build = fn(Lod) -> Solid;
        let drivers: [(&str, Build, f32, f32); 6] = [
            ("beard", driver_beard, 1.80, 1.92),
            ("welder", driver_welder, 1.72, 1.84),
            ("goggles", driver_goggles, 1.96, 2.12),
            ("hivis", driver_hivis, 1.70, 1.82),
            ("snowsuit", driver_snowsuit, 1.74, 1.86),
            ("gown", driver_gown, 1.68, 1.80),
        ];
        for (name, build, min_h, max_h) in drivers {
            let near = build(Lod::Near);
            let mid = build(Lod::Middle);
            let far = build(Lod::Far);
            let (tn, tm, tf) = (tris(&near), tris(&mid), tris(&far));
            assert!(tn <= 9_000, "{name} near={tn}");
            assert!(tm <= 700, "{name} mid={tm}");
            assert!(tf <= 300, "{name} far={tf}");
            assert!(tf <= tm && tm <= tn, "{name} order far={tf} mid={tm} near={tn}");
            for mesh in [&near, &mid, &far] {
                assert!(mesh.corners.iter().all(|c| (12..=15).contains(&c.joint[0])), "{name} joints");
                let low = mesh.corners.iter().map(|c| c.at[1]).fold(f32::INFINITY, f32::min);
                let high = mesh.corners.iter().map(|c| c.at[1]).fold(f32::NEG_INFINITY, f32::max);
                assert!(low.abs() < 0.05, "{name} low={low}");
                assert!((min_h..=max_h).contains(&high), "{name} height={high} not in {min_h}..={max_h}");
            }
        }
        // Tall-and-thin driver is noticeably taller than the round hi-vis driver, and hi-vis is wider.
        let goggles = driver_goggles(Lod::Near);
        let hivis = driver_hivis(Lod::Near);
        let h_g = goggles.corners.iter().map(|c| c.at[1]).fold(0.0_f32, f32::max);
        let h_h = hivis.corners.iter().map(|c| c.at[1]).fold(0.0_f32, f32::max);
        assert!(h_g - h_h > 0.22, "goggles {h_g} vs hivis {h_h}");
        let w_g = goggles.corners.iter().filter(|c| c.joint[0] == 12).map(|c| c.at[0].abs()).fold(0.0_f32, f32::max);
        let w_h = hivis.corners.iter().filter(|c| c.joint[0] == 12).map(|c| c.at[0].abs()).fold(0.0_f32, f32::max);
        assert!(w_h - w_g > 0.12, "hivis width {w_h} vs goggles {w_g}");
    }

    #[test]
    fn crowd_poses_fit_budgets_and_phone_screen_glows() {
        for pose in [CrowdPose::Cheer, CrowdPose::Warm, CrowdPose::Phone] {
            let near = crowd(pose, Lod::Near);
            let mid = crowd(pose, Lod::Middle);
            let far = crowd(pose, Lod::Far);
            let (tn, tm, tf) = (tris(&near), tris(&mid), tris(&far));
            assert!(tn <= 9_000 && tm <= 700 && tf <= 300 && tf <= tm && tm <= tn, "crowd {tn}/{tm}/{tf}");
            if pose == CrowdPose::Phone {
                assert!(near.corners.iter().any(|c| c.normal[3] == Stuff::Tube as i8), "phone must glow");
            }
        }
    }
}
