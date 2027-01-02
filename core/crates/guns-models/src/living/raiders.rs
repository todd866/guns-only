//! The red arctic machines: heavy weather-beaten industrial robots with nobody inside.
//! All five machines, their hit states, wrecks, and flying debris parts are built in code
//! with near, middle, and far forms within their triangle budgets.

use super::raider_parts::{
    BRUSHED, CHAR, CHROME, EYE_RED, GLASS, ICE, IRON, KNEE_CORE, KNEE_GLOW, KNEE_HIT, Lod, MUD, P,
    RED, RED_DARK, RED_TOP, RUBBER, SNOW, STEEL, WORK_LAMP, beam, box_all, chamfer_z, cyl,
    duct_ring, eye_visor, gun_pod, hose, hydraulic, lantern_orb, lattice_girder, layered_box,
    louvre_x, part, rivet_row, sc, stencil_pair, taper_z,
};
use super::shape::{Joint, Solid};

// Machine IDs for `Joint::Raider` (offset by +40 in `pose.wgsl`).
pub const M_WALKER: u8 = 0;
pub const M_HULL: u8 = 1;
pub const M_DRONE: u8 = 2;
pub const M_TOWER: u8 = 3;
pub const M_CRANE: u8 = 4;

// ---- Walker kinematic rest constants (mirrored in `pose.wgsl` kind == 40u) ----
const W_HIP_X: f32 = 1.30;
const W_HIP_Y: f32 = 3.45;
const W_HIP_Z: f32 = 0.10;
const W_KNEE_Y: f32 = 2.08;
const W_KNEE_Z: f32 = -0.82;
const W_ANKLE_Y: f32 = 0.52;
const W_ANKLE_Z: f32 = 0.15;
const W_HEAD_PIVOT: P = [0.0, 5.32, 0.95];
const W_GUN_X: f32 = 1.68;
const W_GUN_Y: f32 = 3.92;
const W_GUN_Z: f32 = 0.18;

/// Local-space spark origin when `Shape::RaiderWalker` is hit (`|pose[3]| >= 0.05`, right engine plate off).
pub const WALKER_SPARK_AT: P = [1.24, 4.48, 0.35];
/// Local-space spark origin when `Shape::RaiderHull` is hit (`pose[3] >= 0.5`, starboard armour plate off).
pub const HULL_SPARK_AT: P = [2.85, 1.88, 0.40];
/// Local-space spark origin when `Shape::RaiderDrone` is hit (`pose[3] >= 0.5`, starboard thorax plate off).
pub const DRONE_SPARK_AT: P = [0.34, 0.62, 0.12];
/// Local-space spark origin when `Shape::RaiderTower` is hit (`pose[3] >= 0.5`, front base shroud off).
pub const TOWER_SPARK_AT: P = [0.0, 3.15, 0.85];
/// Local-space spark origin on `Shape::RaiderCrane` deck when damaged, plus the 4 knee joint positions (FL, FR, RL, RR).
pub const CRANE_SPARK_AT: P = [4.25, 20.1, 1.5];
pub const CRANE_KNEES_AT: [P; 4] = [
    [-8.6, 9.4, 8.4],
    [8.6, 9.4, 8.4],
    [-8.6, 9.4, -8.4],
    [8.6, 9.4, -8.4],
];

/// Pack four crane knee states (`0` whole, `1` hit, `2` broken) for `FL, FR, RL, RR` into `pose[1]`.
pub const fn crane_knees(fl: u8, fr: u8, rl: u8, rr: u8) -> f32 {
    const fn clamp2(v: u8) -> u8 { if v > 2 { 2 } else { v } }
    (clamp2(fl) + 3 * clamp2(fr) + 9 * clamp2(rl) + 27 * clamp2(rr)) as f32
}

// ---- Crane kinematic rest constants (mirrored in `pose.wgsl` kind == 44u) ----
const C_HIP_X: f32 = 4.6;
const C_HIP_Y: f32 = 17.0;
const C_HIP_Z: f32 = 5.2;
const C_KNEE_X: f32 = 8.6;
const C_KNEE_Y: f32 = 9.4;
const C_KNEE_Z: f32 = 8.4;
const C_FOOT_X: f32 = 7.8;
const C_FOOT_Y: f32 = 0.65;
const C_FOOT_Z: f32 = 7.8;
const C_BOOM_TIP: P = [0.0, 30.0, 24.4];
/// Six local-space scupper / chine points on `Shape::RaiderHull` where seawater runs off as it climbs ashore.
pub const HULL_RUNOFF: [P; 6] = [
    [-2.45, 1.25, 4.10],
    [2.45, 1.25, 4.10],
    [-2.95, 1.38, 0.50],
    [2.95, 1.38, 0.50],
    [-2.60, 1.30, -4.60],
    [2.60, 1.30, -4.60],
];

// ---- Hull kinematic rest constants (mirrored in `pose.wgsl` kind == 41u) ----
const H_RAMP_PIVOT: P = [0.0, 0.62, 4.92];
const H_TURRET_PIVOT: P = [0.0, 3.48, -3.55];

// ---- Drone kinematic rest constants (mirrored in `pose.wgsl` kind == 42u) ----
const D_ROTORS: [P; 3] = [[-1.00, 1.12, 0.62], [1.00, 1.12, 0.62], [0.0, 1.18, -1.04]];
const D_EYE_PIVOT: P = [0.0, 0.44, 0.58];

// ---- Tower kinematic rest constants (mirrored in `pose.wgsl` kind == 43u) ----
const T_HEAD_PIVOT: P = [0.0, 5.75, 0.0];
const T_GUN_PIVOT: P = [0.0, 6.04, 0.34];

// ============================================================================
// 1. THE WALKER (6.0 m tall)
// ============================================================================

/// Build the 6.0 m arctic industrial walker at the requested LOD.
/// Standing feet rest at `y = 0.0`; top of the armoured sensor head reaches `y = 6.00 m`.
pub fn walker(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        return walker_far();
    }
    let mid = lod == Lod::Mid;

    // ---- Pelvis & Engine-house Torso (part 0) ----
    part(&mut s, M_WALKER, 0, [0.0, W_HIP_Y, W_HIP_Z]);

    // Heavy cast-steel hip axle and lower chassis belly pan
    cyl(&mut s, [-1.42, W_HIP_Y, W_HIP_Z], [1.42, W_HIP_Y, W_HIP_Z], 0.34, 0.34, if mid { 6 } else { 10 }, &STEEL, true);
    if mid {
        box_all(&mut s, [-1.05, 3.08, -0.78], [1.05, 3.74, 0.84], &IRON);
    } else {
        chamfer_z(&mut s, [-1.05, 3.08, -0.78], [1.05, 3.74, 0.84], 0.16, &STEEL, &IRON, &IRON);
    }

    // Main engine-house body: sloped industrial prow in front, tall generator house behind
    chamfer_z(&mut s, [-1.32, 3.66, -1.55], [1.32, 5.36, 0.92], 0.22, &RED_TOP, &RED, &RED_DARK);
    // Forward sloped glacis / radiator nose
    taper_z(
        &mut s,
        0.88, 3.70, 5.26, -1.24, 1.24,
        1.52, 3.84, 4.92, -0.96, 0.96,
        &RED_TOP, &RED, &RED_DARK,
    );
    // Rear heavy counterweight & radiator hood
    taper_z(
        &mut s,
        -1.92, 3.85, 5.10, -1.04, 1.04,
        -1.50, 3.68, 5.32, -1.26, 1.26,
        &STEEL, &RED_DARK, &IRON,
    );

    // Twin vertical diesel exhaust stacks rising behind the engine house
    let stack_sides = if mid { 5 } else { 8 };
    for sx in [-0.74_f32, 0.74] {
        cyl(&mut s, [sx, 5.25, -1.32], [sx, 5.95, -1.38], 0.13, 0.12, stack_sides, &IRON, true);
        if !mid {
            cyl(&mut s, [sx, 5.32, -1.32], [sx, 5.72, -1.35], 0.165, 0.165, stack_sides, &STEEL, true);
            box_all(&mut s, [sx - 0.15, 5.95, -1.52], [sx + 0.15, 6.00, -1.24], &IRON);
        }
    }

    // Packed winter snow & rime ice on top deck ledges (visible from helicopter at 40 m)
    layered_box(&mut s, [-1.06, 5.35, -1.28], [1.06, 5.44, 0.62], &SNOW, &SNOW, &RED_TOP);
    // Dark internal engine bay beneath the removable right-side hit plate
    box_all(&mut s, [0.76, 3.92, -0.35], [1.26, 5.05, 0.85], &IRON);
    // Sculpted industrial front radiator grille + heavy steel bull-bar bumper so chest is never a blank box
    box_all(&mut s, [-0.78, 3.94, 1.44], [0.78, 4.78, 1.56], &IRON);
    box_all(&mut s, [-0.84, 3.84, 1.48], [0.84, 3.96, 1.62], &STEEL);
    box_all(&mut s, [-0.84, 4.74, 1.42], [0.84, 4.86, 1.56], &STEEL);
    if !mid {
        // Horizontal radiator grille slats & heavy vertical steel bull-bar guards on front chest
        for k in 0..4 {
            let gy = 4.06 + k as f32 * 0.18;
            box_all(&mut s, [-0.74, gy, 1.50], [0.74, gy + 0.038, 1.58], &STEEL);
        }
        for bx in [-0.72_f32, 0.72] {
            cyl(&mut s, [bx, 3.74, 1.56], [bx, 4.92, 1.52], 0.052, 0.052, 6, &STEEL, true);
        }
        // Dark steel weld-seam belly skirt & front tow shackles
        box_all(&mut s, [-1.26, 3.64, -1.56], [1.26, 3.78, 0.94], &RED_DARK);
        box_all(&mut s, [-0.94, 4.90, 1.36], [0.94, 4.98, 1.52], &ICE);
        cyl(&mut s, [0.96, 4.48, -0.28], [0.96, 4.48, 0.78], 0.24, 0.24, 6, &STEEL, true);
        cyl(&mut s, [1.14, 4.18, -0.20], [1.14, 4.82, 0.65], 0.06, 0.06, 5, &CHROME, true);
        // Shoulder gun mounting sponsons
        for side in [-1.0_f32, 1.0] {
            let x0 = side * 1.24;
            let x1 = side * 1.66;
            let (xa, xb) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
            box_all(&mut s, [xa, 3.84, -0.18], [xb, 4.28, 0.44], &STEEL);
            cyl(&mut s, [side * 1.28, W_GUN_Y, W_GUN_Z], [side * 1.68, W_GUN_Y, W_GUN_Z], 0.16, 0.16, 6, &BRUSHED, true);
        }
        // Cooling louvre banks on left flank and rear radiator grille
        louvre_x(&mut s, -1.32, [4.12, 4.96], [-1.18, -0.05], -1.0, 6, lod);
        box_all(&mut s, [-0.82, 4.02, -1.96], [0.82, 4.94, -1.90], &IRON);
        for k in 0..4 {
            let y = 4.14 + k as f32 * 0.22;
            box_all(&mut s, [-0.80, y, -1.98], [0.80, y + 0.04, -1.91], &STEEL);
        }
        // Pale factory stencil numerals "04" on left side and roof (readable left-to-right from outside!)
        stencil_pair(&mut s, [0, 4], [-1.33, 4.52, 0.45], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.56);
        stencil_pair(&mut s, [0, 4], [0.0, 5.45, -0.35], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.72);
    } else {
        // Mid LOD keeps crisp roof stencil & shoulder brackets
        for side in [-1.0_f32, 1.0] {
            let x0 = side * 1.24;
            let x1 = side * 1.66;
            let (xa, xb) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
            box_all(&mut s, [xa, 3.84, -0.18], [xb, 4.28, 0.44], &STEEL);
        }
        stencil_pair(&mut s, [0, 4], [0.0, 5.45, -0.35], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.72);
    }

    if lod == Lod::Near {
        // Armoured roof inspection hatch, lifting rings, grab rails and rear access ladder
        box_all(&mut s, [-0.62, 5.42, -0.82], [0.62, 5.52, 0.14], &STEEL);
        for sx in [-1.12_f32, 1.12] {
            cyl(&mut s, [sx, 5.56, -1.30], [sx, 5.56, 0.65], 0.028, 0.028, 5, &STEEL, true);
            for z in [-1.25_f32, -0.30, 0.60] {
                cyl(&mut s, [sx, 5.36, z], [sx, 5.56, z], 0.024, 0.024, 4, &STEEL, true);
            }
            cyl(&mut s, [sx * 0.96, W_HIP_Y, W_HIP_Z], [sx * 1.18, W_HIP_Y, W_HIP_Z], 0.38, 0.36, 8, &RUBBER, true);
        }
        rivet_row(&mut s, [-1.33, 5.18, -1.35], [-1.33, 5.18, 0.78], [-1.0, 0.0, 0.0], 7, 0.028);
        rivet_row(&mut s, [-1.33, 3.82, -1.35], [-1.33, 3.82, 0.78], [-1.0, 0.0, 0.0], 7, 0.028);
        for sx in [-0.55_f32, 0.55] {
            hose(&mut s, [sx, 3.22, -0.35], [sx * 1.35, 2.78, -0.05], [sx * 1.80, 3.28, 0.05], 0.045, 5, 5);
        }
        // Rear service ladder rungs & twin horizontal diesel fuel drums strapped behind counterweight
        for sx in [-0.34_f32, 0.34] {
            cyl(&mut s, [sx, 3.60, -1.96], [sx, 5.20, -1.86], 0.024, 0.024, 4, &STEEL, true);
        }
        for k in 0..5 {
            let t = k as f32 / 4.0;
            let y = 3.74 + t * 1.32;
            let z = -1.96 + t * 0.09;
            cyl(&mut s, [-0.34, y, z], [0.34, y, z], 0.018, 0.018, 4, &STEEL, true);
        }
        for sy in [3.96_f32, 4.42] {
            cyl(&mut s, [-0.88, sy, -2.04], [0.88, sy, -2.04], 0.16, 0.16, 8, &RED_DARK, true);
            for sx in [-0.56_f32, 0.56] {
                cyl(&mut s, [sx - 0.04, sy, -2.04], [sx + 0.04, sy, -2.04], 0.178, 0.178, 8, &STEEL, true);
            }
        }
        // Sloped armoured hip mudguards overhanging both hip joints
        for side in [-1.0_f32, 1.0] {
            let (xa, xb) = if side < 0.0 { (-1.68, -1.04) } else { (1.04, 1.68) };
            taper_z(&mut s, -0.58, 3.78, 3.92, xa, xb, 0.68, 3.78, 3.92, xa, xb, &RED_TOP, &RED_DARK, &IRON);
        }
    }

    // ---- Removable Hit Plate (part 1: disappears when |pose[3]| >= 0.05) ----
    part(&mut s, M_WALKER, 1, [1.34, 4.48, 0.25]);
    if mid {
        layered_box(&mut s, [1.26, 3.88, -0.45], [1.44, 5.10, 0.90], &RED_TOP, &RED, &RED_DARK);
    } else {
        chamfer_z(&mut s, [1.26, 3.88, -0.45], [1.44, 5.10, 0.90], 0.05, &RED_TOP, &RED, &RED_DARK);
        stencil_pair(&mut s, [0, 4], [1.45, 4.52, 0.25], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.54);
        rivet_row(&mut s, [1.45, 4.98, -0.35], [1.45, 4.98, 0.80], [1.0, 0.0, 0.0], 5, 0.026);
        rivet_row(&mut s, [1.45, 3.98, -0.35], [1.45, 3.98, 0.80], [1.0, 0.0, 0.0], 5, 0.026);
    }

    // ---- Turning Sensor Head on Short Neck (part 2) ----
    part(&mut s, M_WALKER, 2, W_HEAD_PIVOT);
    cyl(&mut s, [0.0, 5.02, 0.95], [0.0, 5.38, 0.95], 0.42, 0.36, if mid { 6 } else { 10 }, &RUBBER, true);
    if !mid {
        cyl(&mut s, [0.0, 5.14, 0.95], [0.0, 5.26, 0.95], 0.46, 0.46, 8, &STEEL, true);
    }
    if mid {
        layered_box(&mut s, [-0.62, 5.36, 0.52], [0.62, 5.96, 1.48], &RED_TOP, &RED, &RED_DARK);
    } else {
        chamfer_z(&mut s, [-0.62, 5.36, 0.52], [0.62, 5.96, 1.48], 0.12, &RED_TOP, &RED, &RED_DARK);
    }
    box_all(&mut s, [-0.46, 5.94, 0.66], [0.46, 6.00, 1.32], &SNOW);
    eye_visor(&mut s, [0.0, 5.64, 1.49], 0.86, 0.13, 0.10, lod);
    if !mid {
        cyl(&mut s, [0.58, 5.66, 0.92], [0.76, 5.66, 0.92], 0.15, 0.13, 6, &STEEL, true);
        cyl(&mut s, [-0.42, 5.92, 0.68], [-0.46, 6.45, 0.56], 0.022, 0.010, 4, &IRON, true);
    }

    // ---- Twin Under-Shoulder Guns (part 3 left, part 4 right) ----
    for (id, side) in [(3_u8, -1.0_f32), (4_u8, 1.0_f32)] {
        let gp = [side * W_GUN_X, W_GUN_Y, W_GUN_Z];
        part(&mut s, M_WALKER, id, gp);
        gun_pod(&mut s, gp, 1.95, 0.088, lod);
    }

    // ---- Left & Right Reverse-Knee Arctic Legs ----
    for (is_right, side) in [(false, -1.0_f32), (true, 1.0_f32)] {
        let x = side * W_HIP_X;
        let hip = [x, W_HIP_Y, W_HIP_Z];
        let knee = [x, W_KNEE_Y, W_KNEE_Z];
        let ankle = [x, W_ANKLE_Y, W_ANKLE_Z];
        let base_part = if is_right { 8_u8 } else { 5_u8 };
        let drum_sides = if mid { 6 } else { 10 };

        // --- Thigh (hip -> backward knee): part 5 (L) / 8 (R) ---
        part(&mut s, M_WALKER, base_part, hip);
        cyl(&mut s, [x - 0.32, W_HIP_Y, W_HIP_Z], [x + 0.32, W_HIP_Y, W_HIP_Z], 0.40, 0.40, drum_sides, &STEEL, true);
        if !mid {
            cyl(&mut s, [x + side * 0.24, W_HIP_Y, W_HIP_Z], [x + side * 0.38, W_HIP_Y, W_HIP_Z], 0.28, 0.25, drum_sides, &RED, true);
        }
        beam(&mut s, hip, knee, 0.22, 0.26, &STEEL);
        beam(&mut s, [x + side * 0.08, W_HIP_Y - 0.14, W_HIP_Z + 0.22], [x + side * 0.08, W_KNEE_Y + 0.18, W_KNEE_Z + 0.26], 0.25, 0.18, &RED);
        hydraulic(
            &mut s,
            [x + side * 0.26, W_HIP_Y - 0.18, W_HIP_Z + 0.28],
            [x + side * 0.26, W_KNEE_Y + 0.12, W_KNEE_Z + 0.28],
            0.105,
            0.058,
            lod,
        );
        if !mid {
            beam(&mut s, [x - side * 0.18, W_HIP_Y - 0.10, W_HIP_Z - 0.16], [x - side * 0.18, W_KNEE_Y + 0.10, W_KNEE_Z - 0.14], 0.09, 0.10, &IRON);
            beam(&mut s, [x + side * 0.14, W_HIP_Y + 0.04, W_HIP_Z + 0.24], [x + side * 0.14, W_KNEE_Y + 0.38, W_KNEE_Z + 0.26], 0.08, 0.05, &SNOW);
        }
        cyl(&mut s, [x - 0.34, W_KNEE_Y, W_KNEE_Z], [x + 0.34, W_KNEE_Y, W_KNEE_Z], 0.36, 0.36, drum_sides, &STEEL, true);
        if !mid {
            cyl(&mut s, [x + side * 0.28, W_KNEE_Y, W_KNEE_Z], [x + side * 0.40, W_KNEE_Y, W_KNEE_Z], 0.24, 0.22, drum_sides, &BRUSHED, true);
            // Bolted outer knee armour guard plate
            taper_z(
                &mut s,
                W_KNEE_Z - 0.42, W_KNEE_Y - 0.28, W_KNEE_Y + 0.32, x + side * 0.34, x + side * 0.44,
                W_KNEE_Z + 0.20, W_KNEE_Y - 0.16, W_KNEE_Y + 0.18, x + side * 0.34, x + side * 0.44,
                &RED_TOP, &RED, &RED_DARK,
            );
        }

        // --- Shin (backward knee -> ankle): part 6 (L) / 9 (R) ---
        part(&mut s, M_WALKER, base_part + 1, knee);
        beam(&mut s, knee, ankle, 0.18, 0.22, &STEEL);
        beam(&mut s, [x, W_KNEE_Y - 0.18, W_KNEE_Z + 0.24], [x, W_ANKLE_Y + 0.24, W_ANKLE_Z + 0.22], 0.23, 0.12, &RED);
        if !mid {
            hydraulic(
                &mut s,
                [x, W_KNEE_Y - 0.26, W_KNEE_Z - 0.24],
                [x, W_ANKLE_Y + 0.14, W_ANKLE_Z - 0.28],
                0.095,
                0.054,
                lod,
            );
            beam(&mut s, [x, 1.05, -0.18], [x, W_ANKLE_Y + 0.08, W_ANKLE_Z + 0.14], 0.21, 0.15, &MUD);
            beam(&mut s, [x + side * 0.21, 1.45, -0.34], [x + side * 0.21, 0.72, 0.12], 0.035, 0.05, &ICE);
            hose(
                &mut s,
                [x - side * 0.24, W_KNEE_Y + 0.10, W_KNEE_Z - 0.26],
                [x - side * 0.30, W_KNEE_Y - 0.52, W_KNEE_Z - 0.42],
                [x - side * 0.20, W_ANKLE_Y + 0.36, W_ANKLE_Z - 0.22],
                0.042,
                5,
                5,
            );
            for t in [0.28_f32, 0.64] {
                let p0 = [x, W_KNEE_Y + (W_ANKLE_Y - W_KNEE_Y) * t, W_KNEE_Z + (W_ANKLE_Z - W_KNEE_Z) * t];
                cyl(&mut s, [p0[0] - 0.26, p0[1], p0[2]], [p0[0] + 0.26, p0[1], p0[2]], 0.16, 0.16, 6, &IRON, true);
            }
        }

        // --- Broad Clawed Ice Foot (rests solidly at y = 0.0): part 7 (L) / 10 (R) ---
        part(&mut s, M_WALKER, base_part + 2, ankle);
        if !mid {
            cyl(&mut s, [x - 0.28, W_ANKLE_Y, W_ANKLE_Z], [x + 0.28, W_ANKLE_Y, W_ANKLE_Z], 0.26, 0.26, drum_sides, &STEEL, true);
            chamfer_z(&mut s, [x - 0.44, 0.10, W_ANKLE_Z - 0.38], [x + 0.44, 0.48, W_ANKLE_Z + 0.42], 0.08, &RED_TOP, &RED, &MUD);
        } else {
            layered_box(&mut s, [x - 0.44, 0.10, W_ANKLE_Z - 0.38], [x + 0.44, 0.48, W_ANKLE_Z + 0.42], &RED_TOP, &RED, &MUD);
        }
        box_all(&mut s, [x - 0.48, 0.0, W_ANKLE_Z - 0.44], [x + 0.48, 0.13, W_ANKLE_Z + 0.48], &MUD);
        for claw_s in [-1.0_f32, 1.0] {
            let root = [x + claw_s * 0.26, 0.22, W_ANKLE_Z + 0.38];
            let mid_c = [x + claw_s * 0.46, 0.14, W_ANKLE_Z + 0.80];
            let tip = [x + claw_s * 0.54, 0.06, W_ANKLE_Z + 1.06];
            if mid {
                beam(&mut s, root, tip, 0.13, 0.09, &STEEL);
            } else {
                beam(&mut s, root, mid_c, 0.14, 0.11, &STEEL);
                beam(&mut s, mid_c, tip, 0.11, 0.06, &IRON);
                box_all(&mut s, [mid_c[0] - 0.14, 0.0, mid_c[2] - 0.16], [mid_c[0] + 0.14, 0.10, mid_c[2] + 0.20], &MUD);
                box_all(&mut s, [root[0] - 0.12, 0.26, root[2] - 0.08], [root[0] + 0.12, 0.33, root[2] + 0.18], &SNOW);
            }
        }
        beam(&mut s, [x, 0.24, W_ANKLE_Z - 0.34], [x, 0.11, W_ANKLE_Z - 0.86], 0.18, 0.11, &STEEL);
        if !mid {
            box_all(&mut s, [x - 0.24, 0.0, W_ANKLE_Z - 0.94], [x + 0.24, 0.12, W_ANKLE_Z - 0.62], &MUD);
            box_all(&mut s, [x - 0.34, 0.46, W_ANKLE_Z - 0.22], [x + 0.34, 0.53, W_ANKLE_Z + 0.28], &SNOW);
            box_all(&mut s, [x + side * 0.44, 0.08, W_ANKLE_Z - 0.34], [x + side * 0.51, 0.17, W_ANKLE_Z + 0.38], &ICE);
        }
    }

    s.moves(Joint::Fixed);
    s
}

/// Lean, bold-silhouette far LOD for the Walker (<= 300 triangles) that reads sharply at 300–800 m
/// against snow, mud, and autumn woods, while keeping full leg/head/fall articulation.
fn walker_far() -> Solid {
    let mut s = Solid::default();
    // Torso (part 0)
    part(&mut s, M_WALKER, 0, [0.0, W_HIP_Y, W_HIP_Z]);
    layered_box(&mut s, [-1.32, 3.66, -1.60], [1.32, 5.36, 1.38], &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [-1.15, 3.15, -0.70], [1.15, 3.68, 0.72], &IRON);
    // Twin exhaust stacks
    for sx in [-0.74_f32, 0.74] {
        box_all(&mut s, [sx - 0.13, 5.34, -1.48], [sx + 0.13, 5.98, -1.24], &IRON);
    }
    // Hit plate (part 1)
    part(&mut s, M_WALKER, 1, [1.34, 4.48, 0.25]);
    box_all(&mut s, [1.30, 3.90, -0.45], [1.44, 5.08, 0.90], &RED);
    // Turning head + unmistakable pale-red glowing slit (part 2)
    part(&mut s, M_WALKER, 2, W_HEAD_PIVOT);
    layered_box(&mut s, [-0.62, 5.36, 0.54], [0.62, 5.98, 1.48], &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [-0.46, 5.56, 1.46], [0.46, 5.74, 1.56], &super::raider_parts::EYE_RED);
    // Twin shoulder gun pods + long barrels (parts 3 & 4)
    for (id, side) in [(3_u8, -1.0_f32), (4_u8, 1.0_f32)] {
        let gx = side * W_GUN_X;
        part(&mut s, M_WALKER, id, [gx, W_GUN_Y, W_GUN_Z]);
        box_all(&mut s, [gx - 0.24, W_GUN_Y - 0.22, -0.35], [gx + 0.24, W_GUN_Y + 0.24, 0.72], &RED);
        box_all(&mut s, [gx - 0.10, W_GUN_Y - 0.10, 0.72], [gx + 0.10, W_GUN_Y + 0.10, 2.55], &IRON);
    }
    // Reverse-knee legs (parts 5..10)
    for (is_right, side) in [(false, -1.0_f32), (true, 1.0_f32)] {
        let x = side * W_HIP_X;
        let base = if is_right { 8_u8 } else { 5_u8 };
        part(&mut s, M_WALKER, base, [x, W_HIP_Y, W_HIP_Z]);
        beam(&mut s, [x, W_HIP_Y, W_HIP_Z], [x, W_KNEE_Y, W_KNEE_Z], 0.28, 0.30, &RED);
        part(&mut s, M_WALKER, base + 1, [x, W_KNEE_Y, W_KNEE_Z]);
        beam(&mut s, [x, W_KNEE_Y, W_KNEE_Z], [x, W_ANKLE_Y, W_ANKLE_Z], 0.24, 0.24, &STEEL);
        part(&mut s, M_WALKER, base + 2, [x, W_ANKLE_Y, W_ANKLE_Z]);
        layered_box(&mut s, [x - 0.56, 0.0, W_ANKLE_Z - 0.80], [x + 0.56, 0.46, W_ANKLE_Z + 0.96], &RED, &STEEL, &MUD);
    }
    s.moves(Joint::Fixed);
    s
}

// ============================================================================
// 2. THE HULL (12.0 m long amphibious tracked landing carrier)
// ============================================================================

/// Build the 12.0 m amphibious tracked landing hull at the requested LOD.
/// Tracks sit squarely on `y = 0.0`; well deck fits two 6 m walkers; bow ramp folds down via `pose[1]`.
pub fn hull(lod: Lod) -> Solid {
    if lod == Lod::Far {
        return hull_far();
    }
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;

    // ---- Main Hull, Well Deck & Track Frames (part 0) ----
    part(&mut s, M_HULL, 0, [0.0, 1.5, 0.0]);

    // Lower waterproof boat bilge / keel between the tracks (dark oxide red)
    taper_z(
        &mut s,
        -5.65, 0.42, 0.85, -1.85, 1.85,
        4.95, 0.36, 0.85, -1.82, 1.82,
        &IRON, &RED_DARK, &IRON,
    );
    // Recessed heavy-duty steel well-deck floor (3.6 m wide x 6.7 m long: room for 2 walkers)
    layered_box(&mut s, [-1.82, 0.56, -1.85], [1.82, 0.72, 4.92], &STEEL, &IRON, &IRON);

    // Starboard & port gunwale walls enclosing the well deck, sweeping into a chined icebreaker boat bow
    for side in [-1.0_f32, 1.0] {
        let (in_x, out_x) = if side < 0.0 { (-2.95, -1.80) } else { (1.80, 2.95) };
        // Lower chined side sponsons (over tracks) with dark oxide steel lower skirt
        layered_box(&mut s, [in_x, 1.38, -5.55], [out_x, 2.28, 3.55], &RED_TOP, &RED, &RED_DARK);
        // Swept flared chined boat bow (two-stage naval sheer with angled prow cap & waterline boot-topping)
        let (b0_lo, b0_hi) = if side < 0.0 { (-2.95, -1.78) } else { (1.78, 2.95) };
        let (b1_lo, b1_hi) = if side < 0.0 { (-2.52, -1.72) } else { (1.72, 2.52) };
        let (b2_lo, b2_hi) = if side < 0.0 { (-1.86, -1.66) } else { (1.66, 1.86) };
        taper_z(&mut s, 3.50, 1.08, 2.28, b0_lo, b0_hi, 5.05, 0.88, 2.52, b1_lo, b1_hi, &RED_TOP, &RED, &RED_DARK);
        taper_z(&mut s, 5.00, 0.88, 2.52, b1_lo, b1_hi, 6.20, 1.48, 2.66, b2_lo, b2_hi, &STEEL, &RED_DARK, &IRON);
        // Steel hull chine rub-strake & waterline dark iron trim along bow
        if !mid {
            beam(&mut s, [side * 2.94, 1.56, 3.55], [side * 1.84, 1.66, 6.18], 0.09, 0.09, &RUBBER);
            beam(&mut s, [side * 2.38, 2.30, 3.55], [side * 1.78, 2.68, 6.16], 0.10, 0.07, &STEEL);
        }
        // Heavy black rubber rub-rail fender along outer hull waterline
        let rx0 = side * 2.94;
        let rx1 = side * 3.10;
        let (rxa, rxb) = if rx0 < rx1 { (rx0, rx1) } else { (rx1, rx0) };
        box_all(&mut s, [rxa, 1.44, -5.45], [rxb, 1.66, 3.60], &RUBBER);
        // Packed winter snow ridge along upper gunwale top & ice rim on bow flare
        box_all(&mut s, [in_x + 0.14, 2.27, -5.20], [out_x - 0.14, 2.35, 3.45], &SNOW);
        if !mid {
            let ix0 = side * 1.92;
            let ix1 = side * 2.08;
            let (ixa, ixb) = if ix0 < ix1 { (ix0, ix1) } else { (ix1, ix0) };
            box_all(&mut s, [ixa, 1.44, 5.10], [ixb, 1.62, 6.14], &ICE);
            // Scupper water-runoff slots recessed along the outer skirt
            for sz in [-4.60_f32, 0.50, 4.10] {
                let sx0 = side * 2.86;
                let sx1 = side * 3.00;
                let (sxa, sxb) = if sx0 < sx1 { (sx0, sx1) } else { (sx1, sx0) };
                box_all(&mut s, [sxa, 1.24, sz - 0.24], [sxb, 1.40, sz + 0.24], &IRON);
            }
            // Marine mooring bollards on fore and aft gunwales
            for bz in [-5.10_f32, 3.35] {
                let bx = side * 2.42;
                cyl(&mut s, [bx, 2.28, bz], [bx, 2.66, bz], 0.11, 0.11, 6, &STEEL, true);
                cyl(&mut s, [bx, 2.58, bz], [bx, 2.68, bz], 0.16, 0.16, 6, &IRON, true);
            }
        }
        // Track side-beam carriage (keep mud behind wheels so road wheels stay crisp and unclipped!)
        let tx = side * 2.38;
        box_all(&mut s, [tx - 0.44, 0.44, -4.65], [tx + 0.44, 1.18, 3.85], &IRON);
        box_all(&mut s, [tx - 0.42, 0.26, -4.45], [tx + 0.42, 0.52, 3.65], &MUD);
        // Road wheels, drive sprocket (front), idler (rear)
        let wheel_sides = if mid { 6 } else { 10 };
        let w_in = tx - 0.54;
        let w_out = tx + 0.54;
        for wz in [-3.80_f32, -2.50, -1.20, 0.10, 1.40, 2.70] {
            cyl(&mut s, [w_in, 0.52, wz], [w_out, 0.52, wz], 0.44, 0.44, wheel_sides, &STEEL, true);
            if !mid {
                cyl(&mut s, [tx + side * 0.48, 0.52, wz], [tx + side * 0.60, 0.52, wz], 0.22, 0.22, 6, &RED_DARK, true);
            }
        }
        // Raised front sprocket & rear idler drum
        cyl(&mut s, [w_in, 0.86, 4.10], [w_out, 0.86, 4.10], 0.52, 0.52, wheel_sides, &BRUSHED, true);
        cyl(&mut s, [w_in, 0.80, -4.95], [w_out, 0.80, -4.95], 0.48, 0.48, wheel_sides, &BRUSHED, true);
        // Continuous base rubber track belt (always grounded at y = 0.0 beneath the animated cleats)
        box_all(&mut s, [tx - 0.56, 0.0, -4.55], [tx + 0.56, 0.12, 3.65], &RUBBER);
        box_all(&mut s, [tx - 0.56, 1.24, -4.95], [tx + 0.56, 1.38, 4.10], &RUBBER);
    }

    // Dark recessed interior cavity behind starboard removable hit plate
    box_all(&mut s, [2.42, 1.56, -1.25], [2.90, 2.22, 1.85], &IRON);
    if !mid {
        cyl(&mut s, [2.66, 1.90, -1.10], [2.66, 1.90, 1.75], 0.16, 0.16, 6, &STEEL, true);
        cyl(&mut s, [2.80, 1.72, -0.90], [2.80, 2.08, 1.50], 0.06, 0.06, 5, &CHROME, true);
    }

    // Aft bridge / machinery deckhouse behind the well deck (z = -5.75..-1.85, y = 2.25..3.48)
    chamfer_z(&mut s, [-2.72, 2.20, -5.75], [2.72, 3.48, -1.85], 0.24, &RED_TOP, &RED, &RED_DARK);
    // Stern transom slope + amphibious stern propulsion shrouds & towing bollards
    taper_z(
        &mut s,
        -6.05, 0.65, 2.25, -2.55, 2.55,
        -5.55, 0.42, 2.30, -2.85, 2.85,
        &RED_TOP, &RED_DARK, &IRON,
    );
    if !mid {
        // Twin recessed amphibious water-jet thruster shrouds & stern towing bollards
        for sx in [-1.45_f32, 1.45] {
            cyl(&mut s, [sx, 1.18, -6.14], [sx, 1.18, -5.78], 0.42, 0.48, 8, &STEEL, true);
            cyl(&mut s, [sx, 1.18, -6.16], [sx, 1.18, -5.90], 0.28, 0.28, 6, &IRON, true);
            cyl(&mut s, [sx * 1.45, 2.22, -5.74], [sx * 1.45, 2.56, -5.74], 0.11, 0.11, 6, &STEEL, true);
        }
        // Stern bulkhead stencil "12" (-Z face uses right = +X)
        stencil_pair(&mut s, [1, 2], [0.0, 2.84, -5.76], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 0.56);
    }
    // Circular steel turret ring collar on top of aft deckhouse
    cyl(&mut s, [0.0, 3.40, -3.55], [0.0, 3.64, -3.55], 1.38, 1.32, if mid { 8 } else { 14 }, &STEEL, true);
    // Twin heavy marine exhaust stacks on the aft corners
    for sx in [-2.15_f32, 2.15] {
        cyl(&mut s, [sx, 3.35, -5.25], [sx, 4.35, -5.35], 0.22, 0.20, if mid { 5 } else { 8 }, &IRON, true);
        if !mid {
            cyl(&mut s, [sx, 3.55, -5.27], [sx, 4.05, -5.32], 0.26, 0.26, 6, &STEEL, true);
        }
    }
    // Snow on aft deckhouse corners
    box_all(&mut s, [-2.45, 3.47, -5.45], [-1.45, 3.54, -2.15], &SNOW);
    box_all(&mut s, [1.45, 3.47, -5.45], [2.45, 3.54, -2.15], &SNOW);

    // Pale factory stencil numerals "12" on port flank and well-deck bulkhead (+Z face uses right = -X!)
    stencil_pair(&mut s, [1, 2], [-2.96, 1.92, 0.45], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.56);
    if !mid {
        stencil_pair(&mut s, [1, 2], [0.0, 2.85, -1.84], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.68);
        // Deck tie-down cross ribs & guide rails for the two walkers
        for rz in [-0.90_f32, 0.55, 2.00, 3.45] {
            box_all(&mut s, [-1.72, 0.71, rz - 0.07], [1.72, 0.78, rz + 0.07], &IRON);
        }
        // Cooling louvres along aft machinery house flanks & aft bridge handrail
        for side in [-1.0_f32, 1.0] {
            louvre_x(&mut s, side * 2.72, [2.46, 3.24], [-5.05, -2.55], side, 6, lod);
            cyl(&mut s, [side * 2.64, 3.82, -5.50], [side * 2.64, 3.82, -2.05], 0.032, 0.032, 4, &STEEL, true);
            for rz in [-5.45_f32, -3.75, -2.10] {
                cyl(&mut s, [side * 2.64, 3.46, rz], [side * 2.64, 3.82, rz], 0.026, 0.026, 4, &STEEL, true);
            }
        }
        // Recessed armoured observation/sensor slit on the front of the aft deckhouse
        box_all(&mut s, [-1.45, 3.16, -1.92], [-0.55, 3.36, -1.80], &IRON);
        box_all(&mut s, [0.55, 3.16, -1.92], [1.45, 3.36, -1.80], &IRON);
        // Twin hydraulic ramp winch towers at front of well deck
        for sx in [-1.96_f32, 1.96] {
            beam(&mut s, [sx, 2.24, 4.15], [sx, 3.08, 4.85], 0.14, 0.14, &STEEL);
            hydraulic(&mut s, [sx, 2.38, 3.35], [sx, 2.95, 4.72], 0.11, 0.06, lod);
        }
        rivet_row(&mut s, [-2.96, 2.18, -5.20], [-2.96, 2.18, 3.60], [-1.0, 0.0, 0.0], 10, 0.032);
    }

    // ---- Starboard Removable Hit Plate (part 1: hidden when pose[3] >= 0.5) ----
    part(&mut s, M_HULL, 1, [2.98, 1.90, 0.30]);
    layered_box(&mut s, [2.90, 1.50, -1.35], [3.08, 2.28, 1.95], &RED_TOP, &RED, &RED_DARK);
    if !mid {
        stencil_pair(&mut s, [1, 2], [3.09, 1.90, 0.30], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.56);
    }

    // ---- Folding Front Bow Ramp (part 2: pivots around H_RAMP_PIVOT via pose[1]) ----
    part(&mut s, M_HULL, 2, H_RAMP_PIVOT);
    // Built in upright (closed) position sloping forward slightly into the boat bow
    taper_z(
        &mut s,
        4.84, 0.60, 2.86, -1.68, 1.68,
        5.58, 0.60, 2.86, -1.58, 1.58,
        &STEEL, &RED, &IRON,
    );
    // Heavy outer armour face with pale stencil "12" & beaching wedge lip
    box_all(&mut s, [-1.52, 2.74, 5.10], [1.52, 2.98, 5.66], &STEEL);
    if !mid {
        // Horizontal steel traction ribs on inner ramp face (what walkers walk down!)
        for k in 0..6 {
            let y = 0.86 + k as f32 * 0.34;
            box_all(&mut s, [-1.58, y, 4.78], [1.58, y + 0.07, 4.88], &IRON);
        }
        // Ice & mud on outer lower bow ramp (+Z face uses right = -X so "12" reads left-to-right!)
        box_all(&mut s, [-1.56, 0.62, 5.52], [1.56, 1.12, 5.64], &MUD);
        box_all(&mut s, [-1.50, 2.86, 5.42], [1.50, 2.96, 5.68], &ICE);
        stencil_pair(&mut s, [1, 2], [0.0, 1.98, 5.60], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.62);
    }

    // ---- Top Gun on Turret Ring (part 3: yaws around H_TURRET_PIVOT via pose[2]) ----
    part(&mut s, M_HULL, 3, H_TURRET_PIVOT);
    // Turret base ring & sloped armoured housing
    chamfer_z(&mut s, [-1.08, 3.60, -4.65], [1.08, 4.46, -2.55], 0.18, &RED_TOP, &RED, &RED_DARK);
    // Narrow pale-red glowing face light on front of turret housing
    eye_visor(&mut s, [0.0, 4.12, -2.53], 0.92, 0.14, 0.10, lod);
    // Heavy main turret gun extending forward (+Z) over the well deck
    gun_pod(&mut s, [0.0, 4.02, -2.52], 3.35, 0.125, lod);
    if !mid {
        // Rear ammunition bustle & radar/comms whip aerial
        box_all(&mut s, [-0.84, 3.74, -5.20], [0.84, 4.34, -4.60], &STEEL);
        box_all(&mut s, [-0.86, 4.44, -4.40], [0.86, 4.52, -2.80], &SNOW);
        cyl(&mut s, [-0.88, 4.44, -4.42], [-0.94, 5.45, -4.52], 0.025, 0.012, 4, &IRON, true);
    }

    // ---- Animated Track Grouser Cleats (part 4: travel along track loop via pose[0]) ----
    let cleats = if mid { 12_u32 } else { 24_u32 };
    for side in [-1.0_f32, 1.0] {
        let tx = side * 2.38;
        for i in 0..cleats {
            let phase = i as f32 / cleats as f32;
            // Pivot carries [track_x, loop_phase_0_to_1, 0.0]; cleat mesh is centred at local (tx, 0, 0).
            part(&mut s, M_HULL, 4, [tx, phase, 0.0]);
            box_all(&mut s, [tx - 0.58, -0.045, -0.11], [tx + 0.58, 0.045, 0.11], if i.is_multiple_of(3) { &STEEL } else { &IRON });
        }
    }

    s.moves(Joint::Fixed);
    s
}

/// Lean far LOD for the 12 m Hull (<= 300 triangles): chined red boat bow, twin dark wide tracks,
/// recessed dark well deck, folding bow ramp, and turning red-lit top turret gun.
fn hull_far() -> Solid {
    let mut s = Solid::default();
    part(&mut s, M_HULL, 0, [0.0, 1.5, 0.0]);
    // Lower hull + recessed well deck
    layered_box(&mut s, [-1.82, 0.45, -5.60], [1.82, 0.80, 4.90], &STEEL, &RED_DARK, &IRON);
    // Left & right gunwales + chined bow
    for side in [-1.0_f32, 1.0] {
        let (x0, x1) = if side < 0.0 { (-2.95, -1.80) } else { (1.80, 2.95) };
        layered_box(&mut s, [x0, 1.38, -5.60], [x1, 2.32, 4.20], &RED_TOP, &RED, &RED_DARK);
        let (b0, b1) = if side < 0.0 { (-2.20, -1.66) } else { (1.66, 2.20) };
        taper_z(&mut s, 4.10, 0.90, 2.32, x0, x1, 6.12, 1.48, 2.74, b0, b1, &RED_TOP, &RED, &RED_DARK);
        let tx = side * 2.38;
        box_all(&mut s, [tx - 0.58, 0.0, -4.95], [tx + 0.58, 1.38, 4.15], &RUBBER);
    }
    // Aft bridge house
    layered_box(&mut s, [-2.72, 2.20, -5.75], [2.72, 3.48, -1.85], &RED_TOP, &RED, &RED_DARK);
    // Hit plate (part 1)
    part(&mut s, M_HULL, 1, [2.98, 1.90, 0.30]);
    box_all(&mut s, [2.92, 1.50, -1.35], [3.08, 2.28, 1.95], &RED);
    // Folding bow ramp (part 2)
    part(&mut s, M_HULL, 2, H_RAMP_PIVOT);
    layered_box(&mut s, [-1.64, 0.60, 4.86], [1.64, 2.86, 5.56], &STEEL, &RED, &IRON);
    // Turning turret + long gun + pale red light (part 3)
    part(&mut s, M_HULL, 3, H_TURRET_PIVOT);
    layered_box(&mut s, [-1.08, 3.55, -4.65], [1.08, 4.46, -2.55], &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [-0.48, 4.04, -2.55], [0.48, 4.22, -2.44], &EYE_RED);
    box_all(&mut s, [-0.14, 3.90, -2.52], [0.14, 4.16, 1.35], &IRON);
    s.moves(Joint::Fixed);
    s
}

// ============================================================================
// 3. THE DRONE (3.0 m across, tri-rotor ducted gun drone)
// ============================================================================

/// Build the 3.0 m tri-rotor arctic drone at the requested LOD.
/// Skids touch `y = 0.0` when landed; leans into flight via `pose[0]` (pitch) & `pose[1]` (roll).
pub fn drone(lod: Lod) -> Solid {
    if lod == Lod::Far {
        return drone_far();
    }
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    let ring_sides = if mid { 10_u32 } else { 20_u32 };

    // ---- Main Tri-Boom Frame, Ducted Rings & Slung Wasp Body (part 0) ----
    part(&mut s, M_DRONE, 0, [0.0, 1.06, 0.0]);

    // Central upper Y-hub housing
    chamfer_z(&mut s, [-0.36, 0.96, -0.34], [0.36, 1.30, 0.44], 0.09, &RED_TOP, &RED, &RED_DARK);
    // Snow cap on central rotor hub
    box_all(&mut s, [-0.26, 1.29, -0.22], [0.26, 1.35, 0.30], &SNOW);
    // Pale stencil "07" on upper hub (readable from above)
    stencil_pair(&mut s, [0, 7], [0.0, 1.36, 0.04], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 0.34);

    // Three heavy shrouded rotor rings + Y-boom outrigger arms + stator struts
    for &[rx, ry, rz] in &D_ROTORS {
        duct_ring(&mut s, [rx, ry, rz], 0.55, 0.42, 0.28, ring_sides, &RED, &RED_TOP, &IRON);
        // Connecting box-girder boom arm from central hub to duct outer wall
        let dir_x = rx;
        let dir_z = rz;
        let len = (dir_x * dir_x + dir_z * dir_z).sqrt().max(0.01);
        let attach = [rx - dir_x / len * 0.48, ry, rz - dir_z / len * 0.48];
        beam(&mut s, [0.0, 1.12, 0.04], attach, 0.095, 0.085, &STEEL);
        // Central motor hub + stator vanes spanning the duct
        cyl(&mut s, [rx, ry - 0.14, rz], [rx, ry + 0.12, rz], 0.11, 0.10, if mid { 6 } else { 10 }, &STEEL, true);
        let vanes = if mid { 2_u32 } else { 3_u32 };
        for v in 0..vanes {
            let (sn, cs) = sc(v as f32 * core::f32::consts::TAU / vanes as f32);
            beam(&mut s, [rx, ry - 0.08, rz], [rx + cs * 0.42, ry - 0.08, rz + sn * 0.42], 0.024, 0.024, &IRON);
        }
        if !mid {
            // Clean dark steel intake lip collar + subtle snow/ice rim matching 20-sided ring (no clipping teeth!)
            duct_ring(&mut s, [rx, ry + 0.145, rz], 0.555, 0.44, 0.028, ring_sides, &STEEL, &ICE, &IRON);
            // Diagonal lower strut bracing boom cleanly into upper thorax shoulder (avoids pinched waist)
            beam(&mut s, [attach[0] * 0.72, ry - 0.06, attach[2] * 0.72], [rx * 0.18, 0.74, rz * 0.14 + 0.14], 0.036, 0.036, &IRON);
        }
    }

    // Narrow wasp-waist pylon suspending the hanging fuselage pod below the rotor plane
    taper_z(
        &mut s,
        -0.24, 0.74, 1.00, -0.18, 0.18,
        0.26, 0.74, 1.00, -0.18, 0.18,
        &STEEL, &IRON, &IRON,
    );

    // Slung Wasp Body: armoured forward thorax, smooth tapered wasp-petiole collar, heavy tapered rear abdomen
    chamfer_z(&mut s, [-0.34, 0.34, -0.08], [0.34, 0.80, 0.64], 0.09, &RED_TOP, &RED, &RED_DARK);
    // Smooth tapered industrial wasp-petiole waist bridging thorax to rear abdomen cleanly
    taper_z(
        &mut s,
        -0.36, 0.44, 0.68, -0.19, 0.19,
        -0.06, 0.42, 0.72, -0.26, 0.26,
        &STEEL, &IRON, &IRON,
    );
    // Tapered segmented rear wasp abdomen hanging back & slightly downward
    taper_z(
        &mut s,
        -1.12, 0.24, 0.58, -0.24, 0.24,
        -0.32, 0.38, 0.72, -0.28, 0.28,
        &RED_TOP, &RED, &RED_DARK,
    );
    // Tail stinger exhaust / heat sink & twin small rear stabilizing winglets
    cyl(&mut s, [0.0, 0.40, -1.08], [0.0, 0.32, -1.40], 0.13, 0.070, if mid { 5 } else { 8 }, &IRON, true);
    if !mid {
        for side in [-1.0_f32, 1.0] {
            beam(&mut s, [side * 0.20, 0.48, -0.82], [side * 0.50, 0.38, -1.04], 0.028, 0.10, &RED_DARK);
        }
        // Dorsal spine ridge tying wasp waist cleanly into abdomen
        box_all(&mut s, [-0.05, 0.56, -0.96], [0.05, 0.74, -0.06], &STEEL);
    }

    // Dark recessed interior behind starboard hit cowling
    box_all(&mut s, [0.16, 0.42, -0.10], [0.33, 0.74, 0.52], &IRON);
    if !mid {
        cyl(&mut s, [0.26, 0.58, -0.05], [0.26, 0.58, 0.46], 0.09, 0.09, 6, &CHROME, true);
        // Port stencil "07" and looped power hoses from hub down into thorax
        stencil_pair(&mut s, [0, 7], [-0.35, 0.58, 0.24], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.26);
        for sx in [-0.24_f32, 0.24] {
            hose(&mut s, [sx, 0.96, -0.10], [sx * 1.65, 0.82, -0.18], [sx * 1.15, 0.66, -0.08], 0.028, 4, 4);
        }
    }

    // Light tubular arctic landing skids (contact ground cleanly at y = 0.0)
    for side in [-1.0_f32, 1.0] {
        let sx = side * 0.46;
        cyl(&mut s, [sx, 0.04, -0.72], [sx, 0.04, 0.68], 0.036, 0.036, 5, &STEEL, true);
        beam(&mut s, [sx, 0.05, -0.45], [side * 0.22, 0.36, -0.35], 0.028, 0.028, &IRON);
        beam(&mut s, [sx, 0.05, 0.42], [side * 0.24, 0.38, 0.36], 0.028, 0.028, &IRON);
        if !mid {
            // Mud dust on skid runners
            box_all(&mut s, [sx - 0.045, 0.0, -0.58], [sx + 0.045, 0.05, 0.58], &MUD);
        }
    }

    // ---- Removable Starboard Thorax Cowling (part 1: hidden when pose[3] >= 0.5) ----
    part(&mut s, M_DRONE, 1, [0.35, 0.58, 0.22]);
    layered_box(&mut s, [0.32, 0.38, -0.14], [0.40, 0.78, 0.58], &RED_TOP, &RED, &RED_DARK);
    if !mid {
        stencil_pair(&mut s, [0, 7], [0.41, 0.58, 0.22], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.26);
    }

    // ---- Turning Sensor Face + Underslung Chin Gun (part 2: yaws around D_EYE_PIVOT via pose[2]) ----
    part(&mut s, M_DRONE, 2, D_EYE_PIVOT);
    // Armoured front face cowling & narrow pale-red light slit
    chamfer_z(&mut s, [-0.30, 0.38, 0.50], [0.30, 0.74, 0.84], 0.07, &RED_TOP, &RED, &RED_DARK);
    eye_visor(&mut s, [0.0, 0.58, 0.85], 0.52, 0.10, 0.08, lod);
    // Single underslung chin autocannon
    cyl(&mut s, [0.0, 0.24, 0.34], [0.0, 0.24, 0.84], 0.10, 0.09, if mid { 5 } else { 8 }, &STEEL, true);
    cyl(&mut s, [0.0, 0.24, 0.80], [0.0, 0.24, 1.72], 0.055, 0.048, if mid { 5 } else { 8 }, &IRON, true);
    cyl(&mut s, [0.0, 0.24, 1.62], [0.0, 0.24, 1.80], 0.078, 0.072, if mid { 5 } else { 8 }, &STEEL, true);

    // ---- Three Spinning Ducted Rotors (part 3: spin continuously around each ring pivot) ----
    for &[rx, ry, rz] in &D_ROTORS {
        part(&mut s, M_DRONE, 3, [rx, ry, rz]);
        let blades = 3_u32;
        for b in 0..blades {
            let (sn, cs) = sc(b as f32 * core::f32::consts::TAU / blades as f32);
            let p0 = [rx + cs * 0.09, ry + 0.01, rz + sn * 0.09];
            let p1 = [rx + cs * 0.39, ry + 0.01, rz + sn * 0.39];
            beam(&mut s, p0, p1, 0.052, 0.012, &RUBBER);
        }
    }

    s.moves(Joint::Fixed);
    s
}

/// Lean far LOD for the 3.0 m Drone (<= 300 triangles): bold triangular 3-ring silhouette,
/// hanging red wasp pod, chin barrel, and bright pale-red face light.
fn drone_far() -> Solid {
    let mut s = Solid::default();
    part(&mut s, M_DRONE, 0, [0.0, 1.06, 0.0]);
    // 3 bold hexagonal rotor shrouds + connecting Y arms (brighter RED_TOP so 3 m silhouette pops at 800 m)
    for &[rx, ry, rz] in &D_ROTORS {
        duct_ring(&mut s, [rx, ry, rz], 0.60, 0.36, 0.34, 6, &RED_TOP, &RED_TOP, &IRON);
        beam(&mut s, [0.0, 1.12, 0.04], [rx * 0.65, ry, rz * 0.65], 0.11, 0.09, &STEEL);
    }
    // Slung wasp fuselage
    layered_box(&mut s, [-0.36, 0.30, -1.04], [0.36, 0.84, 0.72], &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [-0.46, 0.0, -0.60], [0.46, 0.12, 0.60], &IRON);
    // Hit plate (part 1)
    part(&mut s, M_DRONE, 1, [0.36, 0.58, 0.22]);
    box_all(&mut s, [0.34, 0.38, -0.14], [0.42, 0.78, 0.58], &RED);
    // Red face light + chin barrel (part 2)
    part(&mut s, M_DRONE, 2, D_EYE_PIVOT);
    box_all(&mut s, [-0.30, 0.50, 0.72], [0.30, 0.66, 0.86], &EYE_RED);
    box_all(&mut s, [-0.07, 0.18, 0.45], [0.07, 0.30, 1.78], &IRON);
    s.moves(Joint::Fixed);
    s
}

// ============================================================================
// 4. THE TOWER (14.0 m tall telescoping four-legged AA/sensor tower)
// ============================================================================

/// Build the 14.0 m telescoping defence tower at the requested LOD.
/// Built stowed (~6.2 m); `pose[0]` (`0..=1`) raises all three telescoping stages smoothly up to 14.4 m.
pub fn tower(lod: Lod) -> Solid {
    if lod == Lod::Far {
        return tower_far();
    }
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;

    // ---- Base Mast Housing, 4 Screw-Auger Legs, Power Cable & Generator Box (part 0) ----
    part(&mut s, M_TOWER, 0, [0.0, 2.5, 0.0]);

    // Lower armoured base collar (Stage 1 fixed sleeve, y = 0.85..5.20)
    chamfer_z(&mut s, [-0.82, 0.90, -0.82], [0.82, 5.18, 0.82], 0.16, &RED_TOP, &RED, &RED_DARK);
    // Heavy grey top guide flange where Stage 2 emerges
    box_all(&mut s, [-0.94, 4.98, -0.94], [0.94, 5.26, 0.94], &STEEL);
    box_all(&mut s, [-0.86, 5.25, -0.86], [0.86, 5.31, 0.86], &SNOW);

    // Dark recessed hydraulic bay behind front removable hit plate
    box_all(&mut s, [-0.60, 2.25, 0.45], [0.60, 4.15, 0.81], &IRON);
    if !mid {
        cyl(&mut s, [0.0, 2.35, 0.68], [0.0, 4.05, 0.68], 0.14, 0.14, 6, &CHROME, true);
        stencil_pair(&mut s, [0, 2], [-0.83, 3.20, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.54);
        stencil_pair(&mut s, [0, 2], [0.83, 3.20, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.54);
    }

    // Four heavy outrigger legs that screw into the mud at 45° diagonals
    let auger_sides = if mid { 6 } else { 10 };
    for &(sx, sz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let hip = [sx * 0.82, 3.55, sz * 0.82];
        let elbow = [sx * 2.15, 1.75, sz * 2.15];
        let foot = [sx * 2.38, 0.0, sz * 2.38];
        // Upper angled red/steel leg boom
        beam(&mut s, hip, elbow, 0.22, 0.22, &RED);
        // Lower brace strut from base sump to leg knee
        beam(&mut s, [sx * 0.72, 1.25, sz * 0.72], elbow, 0.14, 0.14, &STEEL);
        if !mid {
            // Hydraulic levelling jack beside each leg
            hydraulic(&mut s, [sx * 0.88, 4.25, sz * 0.88], [sx * 1.95, 1.98, sz * 1.95], 0.10, 0.055, lod);
        }
        // Vertical screw-auger drive housing & helical mud screw driven into the earth (y = 0.0)
        cyl(&mut s, [foot[0], 1.15, foot[2]], [foot[0], 1.92, foot[2]], 0.30, 0.26, auger_sides, &STEEL, true);
        cyl(&mut s, [foot[0], 0.0, foot[2]], [foot[0], 1.18, foot[2]], 0.18, 0.22, auger_sides, &IRON, true);
        // Mud-caked helical screw flights & ground mound collar
        for k in 0..if mid { 1 } else { 4 } {
            let y = 0.12 + k as f32 * 0.26;
            cyl(&mut s, [foot[0], y, foot[2]], [foot[0], y + 0.09, foot[2]], 0.44 - k as f32 * 0.03, 0.36 - k as f32 * 0.03, auger_sides, &MUD, true);
        }
        box_all(&mut s, [foot[0] - 0.52, 0.0, foot[2] - 0.52], [foot[0] + 0.52, 0.14, foot[2] + 0.52], &MUD);
        if !mid {
            // Snow crust on leg knee & ice collar around auger head
            box_all(&mut s, [elbow[0] - 0.26, 1.92, elbow[2] - 0.26], [elbow[0] + 0.26, 2.00, elbow[2] + 0.26], &SNOW);
            cyl(&mut s, [foot[0], 1.12, foot[2]], [foot[0], 1.24, foot[2]], 0.33, 0.33, 8, &ICE, true);
        }
    }

    // Industrial generator/junction box beside the tower (+X = 3.75 m) & heavy armoured power cable
    chamfer_z(&mut s, [3.15, 0.06, -1.05], [4.35, 1.38, 0.65], 0.10, &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [3.08, 0.0, -1.12], [4.42, 0.14, 0.72], &MUD);
    box_all(&mut s, [3.26, 1.37, -0.92], [4.24, 1.44, 0.52], &SNOW);
    if !mid {
        louvre_x(&mut s, 4.35, [0.36, 1.10], [-0.82, 0.40], 1.0, 4, lod);
        cyl(&mut s, [3.95, 1.36, -0.76], [3.95, 1.88, -0.76], 0.075, 0.070, 6, &IRON, true);
        stencil_pair(&mut s, [0, 2], [3.75, 0.76, 0.66], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.34);
    }
    // Thick sagging black armoured power cable from tower base to generator box
    hose(&mut s, [0.84, 1.48, -0.15], [1.95, 0.14, -0.18], [3.15, 0.78, -0.20], 0.075, if mid { 5 } else { 9 }, if mid { 4 } else { 6 });

    // ---- Removable Front Base Shroud Plate (part 1: hidden when pose[3] >= 0.5) ----
    part(&mut s, M_TOWER, 1, [0.0, 3.20, 0.86]);
    layered_box(&mut s, [-0.68, 2.20, 0.80], [0.68, 4.20, 0.94], &RED_TOP, &RED, &RED_DARK);
    if !mid {
        stencil_pair(&mut s, [0, 2], [0.0, 3.20, 0.95], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], 0.56);
    }

    // ---- Stage 2 Telescoping Mast (part 2: slides up +3.60 * pose[0], overlaps Stage 1 by 0.40 m) ----
    part(&mut s, M_TOWER, 2, [0.0, 3.20, 0.0]);
    lattice_girder(&mut s, [0.0, 1.10, 0.0], [0.0, 5.25, 0.0], 0.54, 0.54, 4, lod, &RED, &STEEL);
    box_all(&mut s, [-0.64, 5.05, -0.64], [0.64, 5.30, 0.64], &STEEL);

    // ---- Stage 3 Upper Telescoping Mast (part 3: slides up +7.20 * pose[0], overlaps Stage 2 by 0.45 m!) ----
    part(&mut s, M_TOWER, 3, [0.0, 3.50, 0.0]);
    lattice_girder(&mut s, [0.0, 1.15, 0.0], [0.0, 5.65, 0.0], 0.36, 0.36, 4, lod, &STEEL, &IRON);
    // Heavy slew-ring collar at the mast crown
    cyl(&mut s, [0.0, 5.48, 0.0], [0.0, 5.78, 0.0], 0.56, 0.56, if mid { 6 } else { 10 }, &STEEL, true);

    // ---- Turning Turret Head, Slotted Dish & Pale-Red Eye Light (part 4: +7.20*pose[0], yaws by pose[1]) ----
    part(&mut s, M_TOWER, 4, T_HEAD_PIVOT);
    chamfer_z(&mut s, [-0.74, 5.74, -1.05], [0.74, 6.56, 0.85], 0.14, &RED_TOP, &RED, &RED_DARK);
    // Packed snow on top of turret head
    box_all(&mut s, [-0.56, 6.55, -0.82], [0.56, 6.62, 0.62], &SNOW);
    // Unmistakable narrow pale red face light across front brow
    eye_visor(&mut s, [0.0, 6.26, 0.86], 0.98, 0.14, 0.10, lod);
    // Offset industrial radar/sensor dish mounted on right side of turret head (distinctive silhouette!)
    beam(&mut s, [0.70, 6.18, -0.35], [1.46, 6.38, -0.25], 0.11, 0.11, &STEEL);
    let dish_c = [1.52, 6.52, -0.05];
    // Faceted concave/angled industrial dish reflector (diameter ~1.80 m) + rear structural ribs
    cyl(&mut s, [dish_c[0], dish_c[1], dish_c[2] - 0.14], [dish_c[0], dish_c[1], dish_c[2] + 0.04], 0.52, 0.92, if mid { 8 } else { 12 }, &BRUSHED, true);
    cyl(&mut s, [dish_c[0], dish_c[1], dish_c[2] - 0.24], [dish_c[0], dish_c[1], dish_c[2] - 0.12], 0.36, 0.50, 8, &RED, true);
    if !mid {
        for a in [0.0_f32, 1.047, 2.094] {
            let (sn, cs) = sc(a);
            beam(
                &mut s,
                [dish_c[0] - cs * 0.80, dish_c[1] - sn * 0.80, dish_c[2] - 0.16],
                [dish_c[0] + cs * 0.80, dish_c[1] + sn * 0.80, dish_c[2] - 0.16],
                0.045,
                0.045,
                &RED_DARK,
            );
        }
    }
    // Feed horn projecting forward from centre of dish
    cyl(&mut s, [dish_c[0], dish_c[1], dish_c[2]], [dish_c[0], dish_c[1], dish_c[2] + 0.68], 0.045, 0.035, 5, &IRON, true);
    cyl(&mut s, [dish_c[0], dish_c[1], dish_c[2] + 0.62], [dish_c[0], dish_c[1], dish_c[2] + 0.78], 0.11, 0.09, 6, &RED_TOP, true);
    if !mid {
        // Rear counterweight / sensor box & twin side trunnion cheeks
        box_all(&mut s, [-0.58, 5.86, -1.48], [0.58, 6.44, -1.02], &STEEL);
        for sx in [-0.78_f32, 0.78] {
            cyl(&mut s, [sx - 0.08, T_GUN_PIVOT[1], T_GUN_PIVOT[2]], [sx + 0.08, T_GUN_PIVOT[1], T_GUN_PIVOT[2]], 0.22, 0.22, 8, &BRUSHED, true);
        }
    }

    // ---- Two Long Barrels (part 5: pitch by pose[2] around T_GUN_PIVOT, then yaw by pose[1], then +8.20*pose[0]) ----
    part(&mut s, M_TOWER, 5, T_GUN_PIVOT);
    // Central elevation trunnion bar linking both guns
    cyl(&mut s, [-0.66, T_GUN_PIVOT[1], T_GUN_PIVOT[2]], [0.66, T_GUN_PIVOT[1], T_GUN_PIVOT[2]], 0.14, 0.14, 6, &STEEL, true);
    for side in [-1.0_f32, 1.0] {
        gun_pod(&mut s, [side * 0.52, T_GUN_PIVOT[1], T_GUN_PIVOT[2]], 3.35, 0.095, lod);
    }

    s.moves(Joint::Fixed);
    s
}

/// Lean far LOD for the 14 m Tower (<= 300 triangles): splayed 4 legs + generator box,
/// 3-stage telescoping red/steel mast, turning head with pale red eye, radar dish, and two long barrels.
fn tower_far() -> Solid {
    let mut s = Solid::default();
    part(&mut s, M_TOWER, 0, [0.0, 2.5, 0.0]);
    layered_box(&mut s, [-0.84, 0.90, -0.84], [0.84, 5.20, 0.84], &RED_TOP, &RED, &RED_DARK);
    for &(sx, sz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        beam(&mut s, [sx * 0.82, 3.50, sz * 0.82], [sx * 2.38, 0.05, sz * 2.38], 0.24, 0.24, &RED_DARK);
        box_all(&mut s, [sx * 2.38 - 0.42, 0.0, sz * 2.38 - 0.42], [sx * 2.38 + 0.42, 0.30, sz * 2.38 + 0.42], &MUD);
    }
    // Generator box beside it + cable
    layered_box(&mut s, [3.15, 0.0, -1.05], [4.35, 1.38, 0.65], &RED_TOP, &RED, &MUD);
    beam(&mut s, [0.84, 1.20, -0.18], [3.15, 0.65, -0.18], 0.09, 0.09, &RUBBER);
    // Hit plate (part 1)
    part(&mut s, M_TOWER, 1, [0.0, 3.20, 0.86]);
    box_all(&mut s, [-0.68, 2.20, 0.82], [0.68, 4.20, 0.94], &RED);
    // Stage 2 (part 2)
    part(&mut s, M_TOWER, 2, [0.0, 3.20, 0.0]);
    box_all(&mut s, [-0.56, 1.10, -0.56], [0.56, 5.25, 0.56], &RED);
    // Stage 3 (part 3)
    part(&mut s, M_TOWER, 3, [0.0, 3.50, 0.0]);
    box_all(&mut s, [-0.38, 1.15, -0.38], [0.38, 5.70, 0.38], &STEEL);
    // Turning head + dish + red light (part 4)
    part(&mut s, M_TOWER, 4, T_HEAD_PIVOT);
    layered_box(&mut s, [-0.74, 5.74, -1.05], [0.74, 6.56, 0.85], &RED_TOP, &RED, &RED_DARK);
    box_all(&mut s, [-0.52, 6.16, 0.82], [0.52, 6.36, 0.94], &EYE_RED);
    box_all(&mut s, [0.74, 5.70, -0.25], [2.35, 7.35, 0.08], &BRUSHED);
    // Two long barrels (part 5)
    part(&mut s, M_TOWER, 5, T_GUN_PIVOT);
    for side in [-1.0_f32, 1.0] {
        let bx = side * 0.52;
        box_all(&mut s, [bx - 0.14, T_GUN_PIVOT[1] - 0.14, 0.20], [bx + 0.14, T_GUN_PIVOT[1] + 0.14, 4.10], &IRON);
    }
    s.moves(Joint::Fixed);
    s
}

// ============================================================================
// 5. THE CRANE (32.0 m tall ten-storey four-legged dockside walker crane)
// ============================================================================

/// Build the 32.0 m ten-storey four-legged dockside walker crane at the requested LOD.
/// Four long splayed legs straddle a road and railway (`15.6 m` span), each with a large glowing knee
/// target (`pose[1]` base-3: whole / hit / broken). Walks one leg at a time (`pose[0]`), kneels at 2
/// broken knees, and collapses with its boom across the road at 4 broken knees.
pub fn crane(lod: Lod) -> Solid {
    if lod == Lod::Far {
        return crane_far();
    }
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;

    // ---- Lower Portal Frame (part 1: moves vertically with leg hips, does not slew) ----
    part(&mut s, M_CRANE, 1, [0.0, C_HIP_Y, 0.0]);
    // Open steel gantry bridge portal straddling the railway & road underneath (clear underside y = 14.8 m)
    for sx in [-C_HIP_X, C_HIP_X] {
        beam(&mut s, [sx, 16.6, -C_HIP_Z], [sx, 16.6, C_HIP_Z], 0.95, 0.95, &RED);
    }
    for sz in [-C_HIP_Z, C_HIP_Z] {
        beam(&mut s, [-C_HIP_X, 16.6, sz], [C_HIP_X, 16.6, sz], 0.95, 0.95, &STEEL);
    }
    // Diagonal X-bracing & central turntable plinth
    beam(&mut s, [-C_HIP_X, 16.8, -C_HIP_Z], [C_HIP_X, 16.8, C_HIP_Z], 0.65, 0.65, &IRON);
    beam(&mut s, [C_HIP_X, 16.8, -C_HIP_Z], [-C_HIP_X, 16.8, C_HIP_Z], 0.65, 0.65, &IRON);
    cyl(&mut s, [0.0, 15.6, 0.0], [0.0, 18.4, 0.0], 3.4, 3.1, if mid { 8 } else { 14 }, &STEEL, true);
    cyl(&mut s, [0.0, 18.0, 0.0], [0.0, 18.6, 0.0], 3.3, 3.3, if mid { 8 } else { 14 }, &BRUSHED, true);

    // ---- Slewing Dockside Crane Deck, Wheelhouse, A-Frame & Front Boom (part 2) ----
    part(&mut s, M_CRANE, 2, [0.0, 18.4, 0.0]);
    // Cantilevered dockside machinery house (y = 18.4..21.8, width 8.4 m, length 14.8 m)
    chamfer_z(&mut s, [-4.15, 18.4, -9.2], [4.15, 21.8, 5.4], 0.45, &RED_TOP, &RED, &RED_DARK);
    // Heavy rear counterweight slab balancing the 22 m front boom
    layered_box(&mut s, [-4.45, 18.3, -12.2], [4.45, 22.8, -8.8], &STEEL, &IRON, &IRON);
    // Dark machinery interior exposed behind removable starboard deck plate (part 4)
    box_all(&mut s, [3.10, 18.9, -1.8], [4.10, 21.3, 4.2], &IRON);
    // Packed snow on machinery house roof & counterweight
    box_all(&mut s, [-3.6, 21.78, -8.6], [3.6, 21.95, 4.8], &SNOW);
    box_all(&mut s, [-4.1, 22.78, -11.9], [4.1, 22.95, -9.1], &SNOW);

    // Forward cantilevered dockside Wheelhouse slung cleanly UNDER the boom root (y = 18.2..21.8, z = 4.8..9.2)
    chamfer_z(&mut s, [-2.45, 18.3, 4.6], [2.45, 21.8, 8.8], 0.28, &RED_TOP, &RED, &RED_DARK);
    // Raked dark armoured bridge glazing band around the front & sides of the wheelhouse
    taper_z(
        &mut s,
        8.60, 18.9, 21.0, -2.35, 2.35,
        9.28, 19.2, 20.8, -2.02, 2.02,
        &RED_TOP, &GLASS, &STEEL,
    );
    // Wide narrow pale-red face light glowing across the wheelhouse brow (unobstructed!)
    eye_visor(&mut s, [0.0, 21.35, 8.86], 3.10, 0.30, 0.18, lod);
    box_all(&mut s, [-2.10, 21.78, 5.0], [2.10, 21.94, 8.4], &SNOW);

    // Towering 32.0 m A-Frame Crane Gantry Mast (twin heavy legs converging at sheave crown y = 32.0 m)
    for side in [-1.0_f32, 1.0] {
        beam(&mut s, [side * 3.4, 21.4, -4.6], [side * 1.1, 31.8, -0.6], 0.56, 0.56, &RED);
        beam(&mut s, [side * 3.2, 21.4, 2.8], [side * 1.1, 31.8, -0.6], 0.44, 0.44, &STEEL);
        // Backstay tension cables from 32 m A-frame crown down to counterweight
        cyl(&mut s, [side * 1.1, 31.6, -0.6], [side * 3.4, 22.6, -11.4], 0.11, 0.11, 5, &RUBBER, false);
        // Forestay luffing cables from 32 m A-frame crown out to the front boom tip
        cyl(&mut s, [side * 1.1, 31.6, -0.6], [side * 1.05, C_BOOM_TIP[1], C_BOOM_TIP[2]], 0.11, 0.11, 5, &RUBBER, false);
    }
    // Crown sheave beam at y = 32.0 m with red beacon bar
    layered_box(&mut s, [-1.9, 31.2, -1.6], [1.9, 32.15, 0.5], &RED_TOP, &STEEL, &IRON);
    box_all(&mut s, [-0.55, 32.15, -0.85], [0.55, 32.50, -0.25], &EYE_RED);

    // Massive 22 m Front Crane Boom rising cleanly ABOVE the cantilevered wheelhouse (root y = 22.8, tip y = 30.0)
    // Heavy steel boom heel pedestal on top of the machinery deck
    layered_box(&mut s, [-2.2, 21.6, 2.0], [2.2, 23.2, 5.2], &STEEL, &RED_DARK, &IRON);
    lattice_girder(
        &mut s,
        [0.0, 22.8, 4.4],
        C_BOOM_TIP,
        1.55,
        1.10,
        if mid { 4 } else { 7 },
        lod,
        &RED,
        &STEEL,
    );
    // Boom-tip pulley head & work floodlights along underside of boom
    box_all(&mut s, [-1.35, C_BOOM_TIP[1] - 0.8, C_BOOM_TIP[2] - 0.8], [1.35, C_BOOM_TIP[1] + 0.8, C_BOOM_TIP[2] + 0.8], &STEEL);
    for t in [0.35_f32, 0.65, 0.92] {
        let ly = 22.8 + (C_BOOM_TIP[1] - 22.8) * t - 1.35;
        let lz = 4.4 + (C_BOOM_TIP[2] - 4.4) * t;
        box_all(&mut s, [-1.10, ly - 0.22, lz - 0.28], [1.10, ly + 0.18, lz + 0.28], &WORK_LAMP);
    }

    // Giant pale factory stencil "01" on port flank, roof & counterweight (readable from 300 m)
    stencil_pair(&mut s, [0, 1], [-4.18, 20.1, -1.8], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], 2.10);
    stencil_pair(&mut s, [0, 1], [0.0, 21.98, -2.5], [-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], 2.40);

    if !mid {
        // Twin massive dockside diesel funnels behind the A-frame
        for sx in [-2.6_f32, 2.6] {
            cyl(&mut s, [sx, 21.6, -7.2], [sx, 25.4, -7.5], 0.48, 0.44, 8, &IRON, true);
            cyl(&mut s, [sx, 22.4, -7.25], [sx, 24.4, -7.40], 0.56, 0.56, 8, &STEEL, true);
        }
        // Cooling louvre banks & catwalk walkways along both sides of machinery deck
        louvre_x(&mut s, -4.15, [19.1, 21.1], [-7.8, -4.2], -1.0, 6, lod);
        for side in [-1.0_f32, 1.0] {
            let cx = side * 4.75;
            box_all(&mut s, [cx - 0.55, 18.4, -8.8], [cx + 0.55, 18.62, 4.8], &STEEL);
            // Catwalk handrail
            cyl(&mut s, [cx + side * 0.48, 19.75, -8.6], [cx + side * 0.48, 19.75, 4.6], 0.055, 0.055, 4, &STEEL, true);
            for k in 0..6 {
                let rz = -8.4 + k as f32 * 2.55;
                cyl(&mut s, [cx + side * 0.48, 18.6, rz], [cx + side * 0.48, 19.75, rz], 0.045, 0.045, 4, &STEEL, true);
            }
        }
        // Twin boom luffing hydraulic cylinders
        for sx in [-1.85_f32, 1.85] {
            hydraulic(&mut s, [sx, 22.0, 3.0], [sx, 24.6, 10.2], 0.36, 0.22, lod);
        }
        // A-frame cross-beams & counterweight stencil (-Z face uses right = +X so "01" reads left-to-right!)
        beam(&mut s, [-2.4, 26.2, -2.8], [2.4, 26.2, -2.8], 0.32, 0.32, &STEEL);
        stencil_pair(&mut s, [0, 1], [0.0, 20.6, -12.22], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0], 2.20);
        // Heavy internal engine drums behind removable starboard plate
        cyl(&mut s, [3.55, 20.1, -1.4], [3.55, 20.1, 3.8], 0.65, 0.65, 8, &STEEL, true);
        cyl(&mut s, [3.90, 19.5, -1.0], [3.90, 20.7, 3.4], 0.16, 0.16, 6, &CHROME, true);
        rivet_row(&mut s, [-4.18, 21.45, -8.5], [-4.18, 21.45, 4.6], [-1.0, 0.0, 0.0], 10, 0.065);
    }

    // ---- Removable Starboard Deck Hit Plate (part 4: hidden when any knee is hit/broken) ----
    part(&mut s, M_CRANE, 4, [4.20, 20.1, 1.2]);
    layered_box(&mut s, [4.10, 18.8, -2.0], [4.34, 21.4, 4.4], &RED_TOP, &RED, &RED_DARK);
    if !mid {
        stencil_pair(&mut s, [0, 1], [4.36, 20.1, 1.2], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 1.90);
    }

    // ---- Swinging Hoist Cables & Heavy 4-Jaw Industrial Grab (part 3: swings from C_BOOM_TIP) ----
    part(&mut s, M_CRANE, 3, C_BOOM_TIP);
    let grab_y = 14.8_f32;
    let tip_z = C_BOOM_TIP[2];
    for sx in [-0.72_f32, 0.72] {
        cyl(&mut s, [sx, C_BOOM_TIP[1] - 0.5, tip_z], [sx * 0.65, grab_y + 1.8, tip_z], 0.095, 0.095, 5, &RUBBER, false);
    }
    // Heavy pulley headblock & 4-jaw industrial claw grab
    chamfer_z(&mut s, [-1.05, grab_y + 0.6, tip_z - 1.05], [1.05, grab_y + 2.0, tip_z + 1.05], 0.18, &RED_TOP, &RED, &STEEL);
    for &(jx, jz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p0 = [jx * 0.85, grab_y + 0.75, tip_z + jz * 0.85];
        let p1 = [jx * 1.55, grab_y - 0.35, tip_z + jz * 1.55];
        let p2 = [jx * 0.65, grab_y - 1.55, tip_z + jz * 0.65];
        beam(&mut s, p0, p1, 0.24, 0.24, &STEEL);
        beam(&mut s, p1, p2, 0.20, 0.14, &IRON);
    }

    // ---- Four Massive Articulated Legs with Independently Glowing Knee Targets ----
    // Leg order: 0 = FL (-x,+z), 1 = FR (+x,+z), 2 = RL (-x,-z), 3 = RR (+x,-z)
    let legs: [(u8, f32, f32); 4] = [(0, -1.0, 1.0), (1, 1.0, 1.0), (2, -1.0, -1.0), (3, 1.0, -1.0)];
    let drum_sides = if mid { 5 } else { 10 };
    for (idx, sx, sz) in legs {
        let hip = [sx * C_HIP_X, C_HIP_Y, sz * C_HIP_Z];
        let knee = [sx * C_KNEE_X, C_KNEE_Y, sz * C_KNEE_Z];
        let ankle = [sx * C_FOOT_X, C_FOOT_Y, sz * C_FOOT_Z];
        // Tangent axis perpendicular to the leg's diagonal plane (for knee hinge drums!)
        let tx = -sz * core::f32::consts::FRAC_1_SQRT_2;
        let tz = sx * core::f32::consts::FRAC_1_SQRT_2;

        // --- Upper leg (hip -> knee): part 10 + idx ---
        part(&mut s, M_CRANE, 10 + idx, hip);
        // Heavy steel hip yoke
        cyl(
            &mut s,
            [hip[0] - tx * 1.15, hip[1], hip[2] - tz * 1.15],
            [hip[0] + tx * 1.15, hip[1], hip[2] + tz * 1.15],
            0.95,
            0.95,
            drum_sides,
            &STEEL,
            true,
        );
        // Twin heavy upper leg girders (red armoured outer girder + inner steel chord)
        beam(&mut s, hip, knee, 0.68, 0.78, &RED);
        if !mid {
            let offset_a = [hip[0] + sx * 0.65, hip[1] - 0.65, hip[2] + sz * 0.65];
            let offset_b = [knee[0] + sx * 0.65, knee[1] + 0.65, knee[2] + sz * 0.65];
            hydraulic(&mut s, offset_a, offset_b, 0.34, 0.20, lod);
            // Snow crust along upper face of thigh boom
            beam(
                &mut s,
                [hip[0] + sx * 0.35, hip[1] + 0.55, hip[2] + sz * 0.35],
                [knee[0] + sx * 0.35, knee[1] + 0.85, knee[2] + sz * 0.35],
                0.36,
                0.10,
                &SNOW,
            );
            // Heavy machined steel knee-yoke cage framing the 360° glowing core without ever hiding it!
            for end in [-1.0_f32, 1.0] {
                let c0 = [knee[0] + tx * end * 1.48, knee[1] - 0.95, knee[2] + tz * end * 1.48];
                let c1 = [knee[0] + tx * end * 1.48, knee[1] + 0.95, knee[2] + tz * end * 1.48];
                beam(&mut s, c0, c1, 0.22, 0.22, &IRON);
            }
            // Top & bottom dark steel guard hoops around the glowing knee lantern
            for dy in [-1.22_f32, 1.22] {
                duct_ring(&mut s, [knee[0], knee[1] + dy, knee[2]], 1.42, 1.12, 0.22, 8, &IRON, &STEEL, &IRON);
            }
        }

        // --- Lower leg & colossal clawed pad foot (knee -> ankle -> y = 0.0): part 14 + idx ---
        part(&mut s, M_CRANE, 14 + idx, knee);
        beam(&mut s, knee, ankle, 0.58, 0.68, &STEEL);
        beam(
            &mut s,
            [knee[0] + sx * 0.38, knee[1] - 0.5, knee[2] + sz * 0.38],
            [ankle[0] + sx * 0.38, ankle[1] + 1.2, ankle[2] + sz * 0.38],
            0.52,
            0.22,
            &RED,
        );
        // Massive mud-caked arctic elephant footpad (3.6 m wide, grounded at y = 0.0)
        box_all(&mut s, [ankle[0] - 1.75, 0.0, ankle[2] - 1.75], [ankle[0] + 1.75, 0.48, ankle[2] + 1.75], &MUD);
        layered_box(&mut s, [ankle[0] - 1.45, 0.45, ankle[2] - 1.45], [ankle[0] + 1.45, 1.18, ankle[2] + 1.45], &RED_TOP, &RED, &MUD);
        if !mid {
            hydraulic(
                &mut s,
                [knee[0] - sx * 0.72, knee[1] - 0.85, knee[2] - sz * 0.72],
                [ankle[0] - sx * 0.72, ankle[1] + 0.85, ankle[2] - sz * 0.72],
                0.30,
                0.18,
                lod,
            );
            // Ice edge & snow cap on the footpad + four heavy toe-anchors
            box_all(&mut s, [ankle[0] - 1.25, 1.16, ankle[2] - 1.25], [ankle[0] + 1.25, 1.32, ankle[2] + 1.25], &SNOW);
            for &(cx, cz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                beam(
                    &mut s,
                    [ankle[0] + cx * 1.15, 0.65, ankle[2] + cz * 1.15],
                    [ankle[0] + cx * 2.15, 0.14, ankle[2] + cz * 2.15],
                    0.34,
                    0.14,
                    &IRON,
                );
            }
            box_all(&mut s, [ankle[0] + sx * 1.42, 0.36, ankle[2] - 1.35], [ankle[0] + sx * 1.56, 0.62, ankle[2] + 1.35], &ICE);
        }

        // --- Knee Core: WHOLE (part 18 + idx) — massive 360° glowing furnace-red orb & actuator drum, unmistakable from 300 m! ---
        part(&mut s, M_CRANE, 18 + idx, knee);
        let k_a = [knee[0] - tx * 1.34, knee[1], knee[2] - tz * 1.34];
        let k_b = [knee[0] + tx * 1.34, knee[1], knee[2] + tz * 1.34];
        cyl(&mut s, k_a, k_b, 1.10, 1.10, drum_sides, &KNEE_GLOW, true);
        if !mid {
            lantern_orb(&mut s, knee, 1.32, 8, &KNEE_CORE);
        } else {
            box_all(&mut s, [knee[0] - 1.28, knee[1] - 1.28, knee[2] - 1.28], [knee[0] + 1.28, knee[1] + 1.28, knee[2] + 1.28], &KNEE_CORE);
        }

        // --- Knee Core: HIT (part 22 + idx) — dimmer damaged crimson core ---
        part(&mut s, M_CRANE, 22 + idx, knee);
        if mid {
            box_all(&mut s, [knee[0] - 1.00, knee[1] - 1.00, knee[2] - 1.00], [knee[0] + 1.00, knee[1] + 1.00, knee[2] + 1.00], &KNEE_HIT);
        } else {
            cyl(&mut s, k_a, k_b, 0.98, 0.98, 6, &KNEE_HIT, true);
            box_all(&mut s, [knee[0] - 0.85, knee[1] - 0.85, knee[2] - 0.85], [knee[0] + 0.85, knee[1] + 0.85, knee[2] + 0.85], &CHAR);
        }

        // --- Knee Core: BROKEN (part 26 + idx) — dead charred empty socket ---
        part(&mut s, M_CRANE, 26 + idx, knee);
        if mid {
            box_all(&mut s, [knee[0] - 0.85, knee[1] - 0.85, knee[2] - 0.85], [knee[0] + 0.85, knee[1] + 0.85, knee[2] + 0.85], &CHAR);
        } else {
            cyl(&mut s, k_a, k_b, 0.88, 0.88, 6, &CHAR, true);
        }
    }

    s.moves(Joint::Fixed);
    s
}

/// Lean far LOD for the 32 m Crane (<= 300 triangles): towering red ten-storey dockside gantry silhouette,
/// 4 splayed legs, ALL FOUR state-switched glowing/hit/broken knees (crystal clear from 300–800 m!),
/// wheelhouse red face light, 32 m A-frame, front boom with work lights, and swinging grab.
fn crane_far() -> Solid {
    let mut s = Solid::default();
    // Portal (part 1)
    part(&mut s, M_CRANE, 1, [0.0, C_HIP_Y, 0.0]);
    s.block([-5.0, 15.8, -5.6], [5.0, 18.0, 5.6], &STEEL);
    // Slewing deck, cantilevered wheelhouse, A-frame, front boom & lights (part 2)
    part(&mut s, M_CRANE, 2, [0.0, 18.4, 0.0]);
    s.block([-4.2, 18.3, -11.8], [4.2, 22.0, 5.6], &RED);
    s.block([-2.4, 18.4, 4.6], [2.4, 21.8, 9.0], &RED_TOP);
    s.block([-1.7, 21.0, 8.8], [1.7, 21.7, 9.3], &EYE_RED);
    // 32 m A-frame silhouette
    beam(&mut s, [-3.4, 21.6, -3.5], [0.0, 32.0, -0.6], 0.65, 0.65, &RED);
    beam(&mut s, [3.4, 21.6, -3.5], [0.0, 32.0, -0.6], 0.65, 0.65, &RED);
    // Long front boom + work lights
    beam(&mut s, [0.0, 22.8, 4.4], C_BOOM_TIP, 1.35, 1.20, &RED);
    s.block([-1.2, 25.5, 16.0], [1.2, 26.4, 17.5], &WORK_LAMP);
    // Swinging grab (part 3)
    part(&mut s, M_CRANE, 3, C_BOOM_TIP);
    s.block([-1.4, 13.5, C_BOOM_TIP[2] - 1.4], [1.4, 16.2, C_BOOM_TIP[2] + 1.4], &IRON);
    // Four legs + state-switched glowing/hit/broken knee beacons (crystal clear from 300-800 m!)
    for (idx, sx, sz) in [(0_u8, -1.0_f32, 1.0_f32), (1, 1.0, 1.0), (2, -1.0, -1.0), (3, 1.0, -1.0)] {
        let hip = [sx * C_HIP_X, C_HIP_Y, sz * C_HIP_Z];
        let knee = [sx * C_KNEE_X, C_KNEE_Y, sz * C_KNEE_Z];
        let ankle = [sx * C_FOOT_X, C_FOOT_Y, sz * C_FOOT_Z];
        part(&mut s, M_CRANE, 10 + idx, hip);
        beam(&mut s, hip, knee, 0.78, 0.78, &RED);
        part(&mut s, M_CRANE, 14 + idx, knee);
        beam(&mut s, knee, [ankle[0], 0.0, ankle[2]], 0.72, 0.72, &STEEL);
        // State-switched knee targets (whole = bright glow, hit = dim crimson, broken = hidden so dark leg joint shows!)
        part(&mut s, M_CRANE, 18 + idx, knee);
        s.block([knee[0] - 1.35, knee[1] - 1.35, knee[2] - 1.35], [knee[0] + 1.35, knee[1] + 1.35, knee[2] + 1.35], &KNEE_GLOW);
        part(&mut s, M_CRANE, 22 + idx, knee);
        s.block([knee[0] - 1.05, knee[1] - 1.05, knee[2] - 1.05], [knee[0] + 1.05, knee[1] + 1.05, knee[2] + 1.05], &KNEE_HIT);
    }
    s.moves(Joint::Fixed);
    s
}

// ============================================================================
// 6. WRECKS THAT LIE THERE (all 5 machines, scorched & broken on y = 0.0)
// ============================================================================

/// Collapsed scorched wreck of the 6 m Walker lying sprawled on its side on the ground.
pub fn walker_wreck(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    if lod == Lod::Far {
        layered_box(&mut s, [-1.55, 0.0, -1.65], [1.65, 1.95, 1.45], &RED_DARK, &CHAR, &MUD);
        beam(&mut s, [0.5, 0.65, -0.3], [3.3, 0.25, -0.7], 0.28, 0.28, &STEEL);
        beam(&mut s, [-0.4, 0.55, 0.2], [-2.7, 0.20, 1.3], 0.26, 0.26, &CHAR);
        return s;
    }
    // Scorched engine house canted on the ground (y = 0.0..2.15)
    box_all(&mut s, [-1.65, 0.0, -1.75], [1.65, 0.24, 1.55], &MUD);
    chamfer_z(&mut s, [-1.45, 0.16, -1.55], [1.35, 1.98, 1.10], 0.20, &RED_DARK, &RED, &CHAR);
    // Torn-open scorched engine bay cavity & broken inner cylinder
    box_all(&mut s, [-0.85, 0.85, -0.60], [1.40, 2.04, 0.90], &CHAR);
    cyl(&mut s, [-0.40, 1.45, -0.50], [1.20, 1.55, 0.65], 0.28, 0.24, if mid { 5 } else { 8 }, &STEEL, true);
    // Dead black sensor head slumped forward (light OUT)
    layered_box(&mut s, [-0.55, 0.35, 1.05], [0.55, 1.05, 1.95], &RED_DARK, &CHAR, &IRON);
    box_all(&mut s, [-0.40, 0.62, 1.90], [0.40, 0.76, 1.99], &CHAR);
    // Bent exhaust stacks & one surviving broken shoulder barrel
    cyl(&mut s, [-0.70, 1.85, -1.35], [-1.05, 2.45, -1.65], 0.13, 0.11, 5, &CHAR, true);
    beam(&mut s, [-1.35, 1.05, 0.25], [-1.75, 0.52, 2.65], 0.12, 0.12, &IRON);
    // Sprawled reverse-knee legs: right leg snapped outward, left leg crumpled beneath
    beam(&mut s, [1.15, 0.82, -0.15], [2.45, 1.15, -0.95], 0.24, 0.26, &RED_DARK);
    beam(&mut s, [2.45, 1.15, -0.95], [3.55, 0.24, 0.15], 0.20, 0.22, &STEEL);
    layered_box(&mut s, [3.15, 0.0, -0.35], [4.15, 0.42, 0.85], &RED_DARK, &STEEL, &MUD);
    beam(&mut s, [-1.15, 0.58, 0.15], [-2.55, 0.35, -0.75], 0.24, 0.24, &CHAR);
    beam(&mut s, [-2.55, 0.35, -0.75], [-2.35, 0.20, 1.15], 0.20, 0.20, &IRON);
    if !mid {
        box_all(&mut s, [-1.20, 1.96, -1.30], [0.20, 2.04, -0.25], &SNOW);
        hose(&mut s, [0.85, 1.25, 0.45], [1.65, 0.45, 1.05], [2.10, 0.08, 1.40], 0.05, 5, 4);
    }
    s
}

/// Listing, scorched wreck of the 12 m amphibious Hull with broken track, twisted ramp & blown turret.
pub fn hull_wreck(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    if lod == Lod::Far {
        layered_box(&mut s, [-3.0, 0.0, -5.8], [3.0, 2.35, 5.4], &RED_DARK, &CHAR, &MUD);
        layered_box(&mut s, [-2.4, 2.2, -5.6], [2.4, 3.45, -1.8], &CHAR, &RED_DARK, &IRON);
        box_all(&mut s, [-1.6, 0.0, 5.2], [1.8, 0.45, 7.6], &STEEL);
        return s;
    }
    // Lower hull settled deep in mud/char
    box_all(&mut s, [-3.10, 0.0, -5.60], [3.10, 0.32, 4.40], &MUD);
    layered_box(&mut s, [-1.85, 0.35, -1.90], [1.85, 0.72, 4.90], &CHAR, &IRON, &MUD);
    for side in [-1.0_f32, 1.0] {
        let (x0, x1) = if side < 0.0 { (-2.95, -1.80) } else { (1.80, 2.95) };
        layered_box(&mut s, [x0, 1.15, -5.55], [x1, 2.15, 3.85], &RED_DARK, if side > 0.0 { &CHAR } else { &RED }, &CHAR);
        let (b0, b1) = if side < 0.0 { (-2.20, -1.66) } else { (1.66, 2.20) };
        taper_z(&mut s, 3.80, 0.80, 2.15, x0, x1, 6.00, 1.25, 2.52, b0, b1, &RED_DARK, &RED_DARK, &CHAR);
        let tx = side * 2.40;
        box_all(&mut s, [tx - 0.56, 0.0, -4.80], [tx + 0.56, 1.15, 3.95], &RUBBER);
    }
    // Peeled broken starboard track strip lying out beside the hull
    beam(&mut s, [2.95, 0.14, 1.20], [4.35, 0.08, 3.95], 0.52, 0.08, &RUBBER);
    // Twisted bow ramp fallen crooked onto the ground ahead
    taper_z(&mut s, 4.85, 0.06, 0.58, -1.55, 1.75, 7.35, 0.0, 0.24, -1.25, 1.95, &CHAR, &STEEL, &MUD);
    // Scorched aft deckhouse & blown-askew turret with dead visor & bent gun barrel
    chamfer_z(&mut s, [-2.70, 2.05, -5.75], [2.70, 3.30, -1.85], 0.22, &CHAR, &RED_DARK, &IRON);
    layered_box(&mut s, [-0.85, 3.15, -4.45], [1.25, 3.98, -2.35], &CHAR, &RED_DARK, &IRON);
    // Bent turret barrel pointing down into the empty well deck
    beam(&mut s, [0.25, 3.55, -2.35], [0.55, 1.35, 0.95], 0.14, 0.14, &IRON);
    if !mid {
        cyl(&mut s, [-2.15, 3.20, -5.25], [-2.55, 3.95, -5.55], 0.22, 0.18, 6, &CHAR, true);
        box_all(&mut s, [-2.65, 2.14, -4.80], [-1.95, 2.22, 2.60], &SNOW);
        // Exposed broken hull ribs inside breached starboard wall
        for k in 0..4 {
            let rz = -1.10 + k as f32 * 0.85;
            box_all(&mut s, [2.20, 1.20, rz - 0.08], [2.98, 2.08, rz + 0.08], &STEEL);
        }
    }
    s
}

/// Crashed scorched wreck of the 3 m tri-rotor Drone lying crooked on the ground.
pub fn drone_wreck(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        layered_box(&mut s, [-1.45, 0.0, -1.25], [1.35, 0.88, 1.05], &RED_DARK, &CHAR, &MUD);
        return s;
    }
    let sides = if lod == Lod::Near { 10 } else { 6 };
    // Cracked wasp body lying flat/canted on the mud (y = 0.0..0.72)
    box_all(&mut s, [-0.55, 0.0, -0.95], [0.55, 0.14, 0.75], &MUD);
    chamfer_z(&mut s, [-0.36, 0.10, -0.95], [0.36, 0.66, 0.68], 0.08, &RED_DARK, &CHAR, &IRON);
    // Dead black face visor & bent chin gun
    box_all(&mut s, [-0.26, 0.26, 0.66], [0.26, 0.42, 0.74], &CHAR);
    beam(&mut s, [0.0, 0.16, 0.55], [0.35, 0.10, 1.62], 0.06, 0.06, &IRON);
    // Two remaining crumpled rotor rings + one snapped boom stub
    duct_ring(&mut s, [-0.98, 0.28, 0.52], 0.54, 0.42, 0.26, sides, &RED_DARK, &CHAR, &IRON);
    beam(&mut s, [-0.25, 0.48, 0.15], [-0.62, 0.30, 0.35], 0.09, 0.08, &STEEL);
    duct_ring(&mut s, [0.12, 0.22, -1.04], 0.54, 0.42, 0.26, sides, &CHAR, &RED_DARK, &IRON);
    beam(&mut s, [0.0, 0.48, -0.25], [0.08, 0.26, -0.62], 0.09, 0.08, &STEEL);
    // Snapped right outrigger boom where the third ring broke away
    beam(&mut s, [0.25, 0.52, 0.15], [0.78, 0.64, 0.42], 0.09, 0.08, &CHAR);
    if lod == Lod::Near {
        hose(&mut s, [0.28, 0.44, 0.10], [0.68, 0.12, 0.35], [0.95, 0.04, 0.15], 0.032, 4, 4);
    }
    s
}

/// Toppled wreck of the 14 m Tower: 4 mud-screw legs still anchored, buckled mast & shattered dish lying along the ground.
pub fn tower_wreck(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    if lod == Lod::Far {
        layered_box(&mut s, [-2.4, 0.0, -2.4], [2.4, 2.8, 2.4], &RED_DARK, &CHAR, &MUD);
        beam(&mut s, [0.0, 2.4, 0.2], [0.4, 0.55, 10.6], 0.55, 0.55, &RED_DARK);
        layered_box(&mut s, [-0.5, 0.0, 9.8], [1.6, 1.5, 11.6], &CHAR, &STEEL, &MUD);
        return s;
    }
    // Scorched base housing & 4 screw-auger legs still sunk into the mud
    layered_box(&mut s, [-0.84, 0.85, -0.84], [0.84, 3.10, 0.84], &CHAR, &RED_DARK, &IRON);
    for &(sx, sz) in &[(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        beam(&mut s, [sx * 0.80, 2.55, sz * 0.80], [sx * 2.20, 1.45, sz * 2.20], 0.22, 0.22, &RED_DARK);
        cyl(&mut s, [sx * 2.38, 0.0, sz * 2.38], [sx * 2.38, 1.65, sz * 2.38], 0.22, 0.26, 6, &IRON, true);
        box_all(&mut s, [sx * 2.38 - 0.52, 0.0, sz * 2.38 - 0.52], [sx * 2.38 + 0.52, 0.16, sz * 2.38 + 0.52], &MUD);
    }
    // Scorched generator box beside it + snapped cable
    layered_box(&mut s, [3.15, 0.0, -1.05], [4.35, 1.28, 0.65], &CHAR, &RED_DARK, &MUD);
    hose(&mut s, [0.82, 1.15, -0.15], [1.55, 0.10, 0.15], [2.20, 0.06, 0.35], 0.075, 4, 4);
    // Buckled 3-stage telescoping mast fallen forward across the ground out to z = +10.8 m
    lattice_girder(&mut s, [0.0, 2.65, 0.45], [0.35, 1.05, 6.20], 0.52, 0.46, if mid { 2 } else { 4 }, lod, &RED_DARK, &CHAR);
    lattice_girder(&mut s, [0.35, 1.05, 6.20], [0.65, 0.52, 10.40], 0.38, 0.34, if mid { 2 } else { 3 }, lod, &STEEL, &IRON);
    // Smashed head lying in the mud (visor dead), cracked radar dish & bent twin barrels
    layered_box(&mut s, [-0.15, 0.06, 10.20], [1.45, 1.22, 11.65], &CHAR, &RED_DARK, &MUD);
    box_all(&mut s, [-0.10, 0.55, 11.60], [1.10, 0.72, 11.72], &CHAR);
    cyl(&mut s, [1.55, 0.45, 10.65], [1.85, 1.15, 10.80], 0.35, 0.82, if mid { 6 } else { 10 }, &STEEL, true);
    beam(&mut s, [0.15, 0.62, 11.50], [-0.45, 0.22, 14.40], 0.11, 0.11, &IRON);
    beam(&mut s, [0.95, 0.62, 11.50], [1.35, 0.18, 13.85], 0.11, 0.11, &CHAR);
    s
}

/// Collapsed wreck of the 32 m ten-storey Crane lying crushed with dark shattered knees and the long red boom broken across the road.
pub fn crane_wreck(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    if lod == Lod::Far {
        layered_box(&mut s, [-5.5, 0.0, -10.5], [5.5, 5.2, 6.2], &RED_DARK, &CHAR, &MUD);
        beam(&mut s, [0.0, 3.6, 5.5], [1.2, 1.4, 25.5], 1.45, 1.15, &RED_DARK);
        for &(sx, sz) in &[(-1.0_f32, 1.0_f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
            beam(&mut s, [sx * 4.5, 3.2, sz * 4.5], [sx * 11.5, 0.4, sz * 10.5], 0.78, 0.78, &CHAR);
        }
        return s;
    }
    // Crushed portal & scorched machinery deck settled low on the ground (y = 0.0..5.6 m)
    box_all(&mut s, [-6.5, 0.0, -11.5], [6.5, 0.45, 7.5], &MUD);
    chamfer_z(&mut s, [-4.3, 1.4, -9.8], [4.3, 5.2, 5.4], 0.45, &RED_DARK, &CHAR, &IRON);
    layered_box(&mut s, [-4.5, 1.2, -12.6], [4.5, 5.6, -9.4], &STEEL, &CHAR, &MUD);
    // Crushed wheelhouse slumped forward with dead dark visor
    layered_box(&mut s, [-2.4, 3.2, 3.2], [2.4, 6.4, 7.8], &CHAR, &RED_DARK, &IRON);
    box_all(&mut s, [-1.5, 5.2, 7.7], [1.5, 5.6, 7.95], &CHAR);
    // Broken A-frame mast snapped sideways
    beam(&mut s, [-3.4, 4.8, -4.0], [-4.8, 10.8, -1.2], 0.56, 0.56, &RED_DARK);
    beam(&mut s, [3.4, 4.8, -4.0], [-2.2, 10.2, -0.8], 0.56, 0.56, &CHAR);
    // Four buckled splayed legs with DARK charred shattered knee sockets (no glow!)
    for &(sx, sz) in &[(-1.0_f32, 1.0_f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        let hip = [sx * 4.4, 3.6, sz * 4.8];
        let knee = [sx * 9.8, 3.2, sz * 9.4];
        let foot = [sx * 11.4, 0.35, sz * 10.8];
        beam(&mut s, hip, knee, 0.68, 0.72, &RED_DARK);
        beam(&mut s, knee, foot, 0.58, 0.62, &STEEL);
        box_all(&mut s, [knee[0] - 1.15, knee[1] - 1.05, knee[2] - 1.15], [knee[0] + 1.15, knee[1] + 1.05, knee[2] + 1.15], &CHAR);
        box_all(&mut s, [foot[0] - 1.7, 0.0, foot[2] - 1.7], [foot[0] + 1.7, 0.65, foot[2] + 1.7], &MUD);
    }
    // Massive 22 m red crane boom broken flat across the road ahead (y = 0.4..3.2 m, z = 5..26 m!)
    lattice_girder(&mut s, [0.0, 3.6, 5.2], [0.8, 1.65, 16.5], 1.50, 1.30, if mid { 2 } else { 4 }, lod, &RED_DARK, &STEEL);
    lattice_girder(&mut s, [0.8, 1.65, 16.5], [2.4, 1.15, 25.8], 1.25, 1.02, if mid { 2 } else { 4 }, lod, &RED, &CHAR);
    // Spilled heavy 4-jaw industrial grab lying in the road beside the boom tip
    layered_box(&mut s, [1.2, 0.0, 24.4], [3.8, 1.6, 27.0], &CHAR, &STEEL, &MUD);
    if !mid {
        hose(&mut s, [2.2, 1.5, 25.6], [3.4, 0.25, 23.8], [1.6, 0.12, 22.0], 0.11, 5, 4);
        box_all(&mut s, [-3.4, 5.18, -8.8], [3.4, 5.34, 4.4], &SNOW);
    }
    s
}

#[cfg(test)]
mod tests {
    use crate::living::model;
    use guns_life::Shape;

    #[test]
    fn walker_meets_budgets_height_and_ground_contact() {
        let m = model(Shape::RaiderWalker);
        let near_tris = m.near.indices.len() / 3;
        let mid_tris = m.mid.as_ref().expect("walker mid LOD").indices.len() / 3;
        let far_tris = m.far.indices.len() / 3;
        println!("RaiderWalker tris: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
        assert!(near_tris <= 9_000, "walker near {near_tris} > 9000");
        assert!(mid_tris <= 1_500, "walker mid {mid_tris} > 1500");
        assert!(far_tris <= 300, "walker far {far_tris} > 300");
        assert!(near_tris >= 800, "walker near too sparse: {near_tris}");
        let min_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
        let max_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
        assert!(min_y.abs() < 0.02, "walker foot min_y={min_y}");
        assert!((5.8..=6.6).contains(&max_y), "walker height max_y={max_y}");
        // Verify all vertex normals are unit length and indices valid
        for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
            assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
            for c in &solid.corners {
                let n2: i32 = c.normal[..3].iter().map(|&v| i32::from(v) * i32::from(v)).sum();
                assert!((15_400..=16_250).contains(&n2), "non-unit normal {:?}", c.normal);
            }
        }
    }

    #[test]
    fn hull_meets_budgets_dimensions_and_ground_contact() {
        let m = model(Shape::RaiderHull);
        let near_tris = m.near.indices.len() / 3;
        let mid_tris = m.mid.as_ref().expect("hull mid LOD").indices.len() / 3;
        let far_tris = m.far.indices.len() / 3;
        println!("RaiderHull tris: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
        assert!(near_tris <= 9_000, "hull near {near_tris} > 9000");
        assert!(mid_tris <= 1_500, "hull mid {mid_tris} > 1500");
        assert!(far_tris <= 300, "hull far {far_tris} > 300");
        let min_y = m.near.corners.iter().filter(|c| c.joint[2] != 4).map(|c| c.at[1]).fold(f32::MAX, f32::min);
        let min_z = m.near.corners.iter().map(|c| c.at[2]).fold(f32::MAX, f32::min);
        let max_z = m.near.corners.iter().map(|c| c.at[2]).fold(f32::MIN, f32::max);
        assert!(min_y.abs() < 0.05, "hull track min_y={min_y}");
        assert!((11.5..=12.6).contains(&(max_z - min_z)), "hull length={}", max_z - min_z);
        for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
            assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
        }
    }

    #[test]
    fn drone_meets_budgets_span_and_ground_contact() {
        let m = model(Shape::RaiderDrone);
        let near_tris = m.near.indices.len() / 3;
        let mid_tris = m.mid.as_ref().expect("drone mid LOD").indices.len() / 3;
        let far_tris = m.far.indices.len() / 3;
        println!("RaiderDrone tris: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
        assert!(near_tris <= 9_000, "drone near {near_tris} > 9000");
        assert!(mid_tris <= 1_500, "drone mid {mid_tris} > 1500");
        assert!(far_tris <= 300, "drone far {far_tris} > 300");
        let min_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
        let max_x = m.near.corners.iter().map(|c| c.at[0].abs()).fold(0.0_f32, f32::max);
        assert!(min_y.abs() < 0.05, "drone skid min_y={min_y}");
        assert!((1.45..=1.65).contains(&max_x), "drone half-span={max_x}");
        for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
            assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
        }
    }

    #[test]
    fn tower_meets_budgets_and_ground_contact() {
        let m = model(Shape::RaiderTower);
        let near_tris = m.near.indices.len() / 3;
        let mid_tris = m.mid.as_ref().expect("tower mid LOD").indices.len() / 3;
        let far_tris = m.far.indices.len() / 3;
        println!("RaiderTower tris: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
        assert!(near_tris <= 9_000, "tower near {near_tris} > 9000");
        assert!(mid_tris <= 1_500, "tower mid {mid_tris} > 1500");
        assert!(far_tris <= 300, "tower far {far_tris} > 300");
        let min_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
        let max_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
        assert!(min_y.abs() < 0.05, "tower auger min_y={min_y}");
        // Stowed height ~6.5..7.5 m (dish top); extends +7.2 m in pose.wgsl to ~14.6 m
        assert!((6.0..=7.6).contains(&max_y), "tower stowed max_y={max_y}");
        for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
            assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
        }
    }

    #[test]
    fn crane_meets_budgets_height_straddle_and_knee_encoding() {
        let m = model(Shape::RaiderCrane);
        let near_tris = m.near.indices.len() / 3;
        let mid_tris = m.mid.as_ref().expect("crane mid LOD").indices.len() / 3;
        let far_tris = m.far.indices.len() / 3;
        println!("RaiderCrane tris: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
        assert!(near_tris <= 16_000, "crane near {near_tris} > 16000");
        assert!(mid_tris <= 1_500, "crane mid {mid_tris} > 1500");
        assert!(far_tris <= 300, "crane far {far_tris} > 300");
        let min_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
        let max_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
        assert!(min_y.abs() < 0.05, "crane foot min_y={min_y}");
        assert!((31.5..=33.2).contains(&max_y), "crane height max_y={max_y}");
        assert_eq!(super::crane_knees(0, 0, 0, 0), 0.0);
        assert_eq!(super::crane_knees(2, 0, 2, 0), 20.0);
        assert_eq!(super::crane_knees(2, 2, 2, 2), 80.0);
        for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
            assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
        }
    }

    #[test]
    fn wrecks_and_loose_parts_meet_budgets_and_lit_head_keeps_glow() {
        use super::super::shape::Stuff;
        let wrecks = [
            Shape::RaiderWalkerWreck,
            Shape::RaiderHullWreck,
            Shape::RaiderDroneWreck,
            Shape::RaiderTowerWreck,
            Shape::RaiderCraneWreck,
        ];
        let parts = [
            Shape::RaiderPartFoot,
            Shape::RaiderPartPlate,
            Shape::RaiderPartBarrel,
            Shape::RaiderPartRing,
            Shape::RaiderPartHead,
        ];
        for shape in wrecks.into_iter().chain(parts) {
            let m = model(shape);
            let near_tris = m.near.indices.len() / 3;
            let mid_tris = m.mid.as_ref().expect("mid LOD").indices.len() / 3;
            let far_tris = m.far.indices.len() / 3;
            println!("{shape:?}: near={near_tris}, mid={mid_tris}, far={far_tris}, reach={:.2}", m.reach);
            assert!(near_tris <= 9_000, "{shape:?} near {near_tris} > 9000");
            assert!(mid_tris <= 1_500, "{shape:?} mid {mid_tris} > 1500");
            assert!(far_tris <= 300, "{shape:?} far {far_tris} > 300");
            let min_y = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
            assert!(min_y.abs() < 0.08, "{shape:?} min_y={min_y}");
            for solid in [&m.near, m.mid.as_ref().unwrap(), &m.far] {
                assert!(solid.indices.iter().all(|&i| (i as usize) < solid.corners.len()));
            }
        }
        // Verify detached head still has its glowing pale red light on (`Stuff::Tube`) at all LODs!
        let head = model(Shape::RaiderPartHead);
        for solid in [&head.near, head.mid.as_ref().unwrap(), &head.far] {
            assert!(solid.corners.iter().any(|c| c.normal[3] == Stuff::Tube as i8), "detached head lost its red light");
        }
    }
}
