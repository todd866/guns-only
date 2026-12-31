//! The homestead: one walk-in Alaskan house, one tackle shop, one wooden fishing dock,
//! a friendly dog, interactive household fixtures, and fishing gear.
//!
//! Walls and counters are built from the same boxes that [`guns_app::home`] collides with, so what
//! is seen matches what stops the player and the dog. Local axes: +X right, +Y up, +Z front (door).

use super::shape::{Ink, Joint, Solid, Stuff, ink, own};

/// Lowest and highest corner of a collision box, metres.
pub type Box = [[f32; 3]; 2];

// ---- House dimensions (9.6 m wide, 7.6 m deep, 3.2 m interior wall height) ----

pub const HOUSE_HALF_X: f32 = 4.8;
pub const HOUSE_BACK_Z: f32 = -3.8;
pub const HOUSE_FRONT_Z: f32 = 3.8;
pub const HOUSE_WALL_H: f32 = 3.1;
pub const HOUSE_THICK: f32 = 0.24;
/// Floor elevation above local ground datum.
pub const HOUSE_FLOOR: f32 = 0.18;
/// Front doorway opening along X (centred at x = 0).
pub const FRONT_DOOR_HALF: f32 = 0.62;
pub const FRONT_DOOR_H: f32 = 2.25;
/// Interior bedroom partition wall at x = -1.4 with a doorway along Z in [-0.2, 1.0].
pub const ROOM_WALL_X: f32 = -1.4;
pub const ROOM_DOOR_Z0: f32 = -0.2;
pub const ROOM_DOOR_Z1: f32 = 1.0;

/// Solid exterior and interior partition walls of the house (excluding movable doors).
pub const HOUSE_WALLS: [Box; 9] = [
    // Back wall (-Z)
    [[-HOUSE_HALF_X - HOUSE_THICK, 0.0, HOUSE_BACK_Z - HOUSE_THICK], [HOUSE_HALF_X + HOUSE_THICK, HOUSE_WALL_H, HOUSE_BACK_Z]],
    // Left wall (-X)
    [[-HOUSE_HALF_X - HOUSE_THICK, 0.0, HOUSE_BACK_Z], [-HOUSE_HALF_X, HOUSE_WALL_H, HOUSE_FRONT_Z]],
    // Right wall (+X)
    [[HOUSE_HALF_X, 0.0, HOUSE_BACK_Z], [HOUSE_HALF_X + HOUSE_THICK, HOUSE_WALL_H, HOUSE_FRONT_Z]],
    // Front wall left of front door
    [[-HOUSE_HALF_X - HOUSE_THICK, 0.0, HOUSE_FRONT_Z], [-FRONT_DOOR_HALF, HOUSE_WALL_H, HOUSE_FRONT_Z + HOUSE_THICK]],
    // Front wall right of front door
    [[FRONT_DOOR_HALF, 0.0, HOUSE_FRONT_Z], [HOUSE_HALF_X + HOUSE_THICK, HOUSE_WALL_H, HOUSE_FRONT_Z + HOUSE_THICK]],
    // Front wall lintel above front door
    [[-FRONT_DOOR_HALF, FRONT_DOOR_H, HOUSE_FRONT_Z], [FRONT_DOOR_HALF, HOUSE_WALL_H, HOUSE_FRONT_Z + HOUSE_THICK]],
    // Bedroom partition wall: back segment
    [[ROOM_WALL_X - 0.10, HOUSE_FLOOR, HOUSE_BACK_Z], [ROOM_WALL_X + 0.10, HOUSE_WALL_H, ROOM_DOOR_Z0]],
    // Bedroom partition wall: front segment
    [[ROOM_WALL_X - 0.10, HOUSE_FLOOR, ROOM_DOOR_Z1], [ROOM_WALL_X + 0.10, HOUSE_WALL_H, HOUSE_FRONT_Z]],
    // Bedroom partition lintel
    [[ROOM_WALL_X - 0.10, FRONT_DOOR_H, ROOM_DOOR_Z0], [ROOM_WALL_X + 0.10, HOUSE_WALL_H, ROOM_DOOR_Z1]],
];

/// Fixed furniture collision boxes inside the house (kitchen counter, TV console, sofa, bedroom chest, bed).
pub const HOUSE_FURNITURE: [Box; 5] = [
    // Kitchen counter along right-back wall (+X = 2.0..4.6, Z = -3.7..-2.85)
    [[1.9, HOUSE_FLOOR, -3.72], [4.65, HOUSE_FLOOR + 0.90, -2.85]],
    // TV stand against right wall (X = 3.9..4.7, Z = 0.0..2.1)
    [[3.92, HOUSE_FLOOR, 0.05], [4.70, HOUSE_FLOOR + 0.62, 2.05]],
    // Cozy sofa facing the TV (X = 1.0..1.95, Z = 0.25..2.05)
    [[1.02, HOUSE_FLOOR, 0.25], [1.95, HOUSE_FLOOR + 0.85, 2.05]],
    // Bedroom chest of drawers against back-left wall (X = -4.5..-2.7, Z = -3.7..-3.0)
    [[-4.55, HOUSE_FLOOR, -3.72], [-2.75, HOUSE_FLOOR + 0.86, -3.02]],
    // Bed in the bedroom alcove (X = -4.65..-2.65, Z = 1.4..3.55)
    [[-4.65, HOUSE_FLOOR, 1.45], [-2.65, HOUSE_FLOOR + 0.62, 3.55]],
];

// ---- Tackle Shop dimensions (8.0 m wide, 6.4 m deep, 3.1 m wall height) ----

pub const SHOP_HALF_X: f32 = 4.0;
pub const SHOP_BACK_Z: f32 = -3.2;
pub const SHOP_FRONT_Z: f32 = 3.2;
pub const SHOP_WALL_H: f32 = 3.1;
pub const SHOP_DOOR_HALF: f32 = 0.72;
pub const SHOP_FLOOR: f32 = 0.16;

pub const SHOP_WALLS: [Box; 6] = [
    [[-SHOP_HALF_X - HOUSE_THICK, 0.0, SHOP_BACK_Z - HOUSE_THICK], [SHOP_HALF_X + HOUSE_THICK, SHOP_WALL_H, SHOP_BACK_Z]],
    [[-SHOP_HALF_X - HOUSE_THICK, 0.0, SHOP_BACK_Z], [-SHOP_HALF_X, SHOP_WALL_H, SHOP_FRONT_Z]],
    [[SHOP_HALF_X, 0.0, SHOP_BACK_Z], [SHOP_HALF_X + HOUSE_THICK, SHOP_WALL_H, SHOP_FRONT_Z]],
    [[-SHOP_HALF_X - HOUSE_THICK, 0.0, SHOP_FRONT_Z], [-SHOP_DOOR_HALF, SHOP_WALL_H, SHOP_FRONT_Z + HOUSE_THICK]],
    [[SHOP_DOOR_HALF, 0.0, SHOP_FRONT_Z], [SHOP_HALF_X + HOUSE_THICK, SHOP_WALL_H, SHOP_FRONT_Z + HOUSE_THICK]],
    [[-SHOP_DOOR_HALF, FRONT_DOOR_H, SHOP_FRONT_Z], [SHOP_DOOR_HALF, SHOP_WALL_H, SHOP_FRONT_Z + HOUSE_THICK]],
];

pub const SHOP_FIXTURES: [Box; 3] = [
    // Sales counter across the back-centre
    [[-1.6, SHOP_FLOOR, -1.95], [1.6, SHOP_FLOOR + 0.96, -1.15]],
    // Rod rack along left wall
    [[-3.90, SHOP_FLOOR, -2.2], [-3.25, SHOP_FLOOR + 1.9, 1.4]],
    // Lure board & shelf along right wall
    [[3.25, SHOP_FLOOR, -2.2], [3.90, SHOP_FLOOR + 1.8, 1.4]],
];

// ---- Wooden Fishing Dock dimensions (extends along +Z from shore z = 0 to z = 14.0) ----

pub const DOCK_HALF_X: f32 = 1.75;
pub const DOCK_START_Z: f32 = -1.0;
pub const DOCK_END_Z: f32 = 14.0;
pub const DOCK_DECK_Y: f32 = 0.58;

// ---- Shared palette ----

const CEDAR: Ink = ink([0.34, 0.16, 0.08], Stuff::Dull);
const SIDING: Ink = ink([0.16, 0.26, 0.34], Stuff::Dull);
const TRIM: Ink = ink([0.74, 0.72, 0.66], Stuff::Dull);
const ROOF_SLATE: Ink = ink([0.10, 0.13, 0.16], Stuff::Dull);
const ROOF_GREEN: Ink = ink([0.07, 0.22, 0.12], Stuff::Dull);
const PORCH_WOOD: Ink = ink([0.28, 0.18, 0.10], Stuff::Dull);
const GLASS: Ink = ink([0.04, 0.07, 0.10], Stuff::Glass);
const BRICK: Ink = ink([0.36, 0.11, 0.08], Stuff::Dull);
const CHROME: Ink = ink([0.62, 0.64, 0.66], Stuff::Paint);
const DARK: Ink = ink([0.03, 0.03, 0.035], Stuff::Dull);
const WOOD_LIGHT: Ink = ink([0.46, 0.31, 0.16], Stuff::Inside);
const WOOD_DARK: Ink = ink([0.22, 0.13, 0.07], Stuff::Inside);
const SHOP_TIMBER: Ink = ink([0.32, 0.20, 0.10], Stuff::Dull);

/// Tinted interior ink: `own` = 1.0 multiplies by `Body.tint` so room lights warm/dim everything inside!
const fn inside_lit(rgb: [f32; 3], open: f32) -> Ink {
    Ink { color: rgb, stuff: Stuff::Inside, own: 1.0, open }
}

/// House exterior shell: painted Alaskan siding, warm trim, windows, porch, chimney, and gabled roof.
pub fn house_outer(near: bool) -> Solid {
    let mut s = Solid::default();
    let (hx, bz, fz, wh, t) = (HOUSE_HALF_X, HOUSE_BACK_Z, HOUSE_FRONT_Z, HOUSE_WALL_H, HOUSE_THICK);
    // Stone foundation skirt down to y = 0
    s.block([-hx - t - 0.05, 0.0, bz - t - 0.05], [hx + t + 0.05, HOUSE_FLOOR + 0.04, fz + t + 0.05], &ink([0.22, 0.22, 0.21], Stuff::Dull));
    // Exterior wall shells (same openings as HOUSE_WALLS)
    for [low, high] in HOUSE_WALLS.iter().take(6) {
        s.block(*low, *high, &SIDING);
    }
    // Gabled roof: two pitched slopes + front/back gable triangles
    let ridge_y = wh + 2.15;
    let over = 0.55;
    let (x0, x1, z0, z1) = (-hx - t - over, hx + t + over, bz - t - over, fz + t + over);
    // Left roof slope (outer top + underside eaves)
    s.face(&[[x0, wh - 0.12, z0], [0.0, ridge_y, z0], [0.0, ridge_y, z1], [x0, wh - 0.12, z1]], [0.0, 1.0, 0.0], &ROOF_SLATE);
    s.face(&[[x0, wh - 0.20, z0], [x0, wh - 0.20, z1], [0.0, ridge_y - 0.12, z1], [0.0, ridge_y - 0.12, z0]], [0.0, 8.0, 0.0], &TRIM);
    // Right roof slope
    s.face(&[[0.0, ridge_y, z0], [x1, wh - 0.12, z0], [x1, wh - 0.12, z1], [0.0, ridge_y, z1]], [0.0, 1.0, 0.0], &ROOF_SLATE);
    s.face(&[[0.0, ridge_y - 0.12, z0], [0.0, ridge_y - 0.12, z1], [x1, wh - 0.20, z1], [x1, wh - 0.20, z0]], [0.0, 8.0, 0.0], &TRIM);
    // Front & back gables
    s.face(&[[-hx - t, wh, fz + t], [hx + t, wh, fz + t], [0.0, ridge_y - 0.05, fz + t]], [0.0, wh, 0.0], &CEDAR);
    s.face(&[[-hx - t, wh, bz - t], [0.0, ridge_y - 0.05, bz - t], [hx + t, wh, bz - t]], [0.0, wh, 0.0], &CEDAR);
    // Brick chimney
    s.block([2.4, wh + 0.5, -2.5], [3.15, ridge_y + 0.9, -1.75], &BRICK);
    // Front porch deck + steps + two porch posts
    s.block([-2.6, 0.0, fz + t], [2.6, HOUSE_FLOOR, fz + t + 1.9], &PORCH_WOOD);
    s.block([-1.1, 0.0, fz + t + 1.9], [1.1, HOUSE_FLOOR * 0.52, fz + t + 2.45], &PORCH_WOOD);
    if near {
        for sx in [-2.35f32, 2.35] {
            s.block([sx - 0.08, HOUSE_FLOOR, fz + t + 1.65], [sx + 0.08, wh - 0.10, fz + t + 1.81], &TRIM);
        }
        // Porch awning roof
        s.face(&[[-2.65, wh - 0.28, fz + t + 1.95], [2.65, wh - 0.28, fz + t + 1.95], [2.65, wh + 0.15, fz + t], [-2.65, wh + 0.15, fz + t]], [0.0, 1.0, fz + 1.0], &ROOF_SLATE);
        // Front windows & trim frames (left and right of door)
        for wx in [-2.75f32, 2.75] {
            s.block([wx - 0.95, 1.05, fz + t], [wx + 0.95, 2.35, fz + t + 0.06], &TRIM);
            s.face(&[[wx - 0.85, 1.15, fz + t + 0.07], [wx + 0.85, 1.15, fz + t + 0.07], [wx + 0.85, 2.25, fz + t + 0.07], [wx - 0.85, 2.25, fz + t + 0.07]], [wx, 1.7, 0.0], &GLASS);
        }
        // Corner trim boards
        for (cx, cz) in [(-hx - t, bz - t), (hx + t, bz - t), (-hx - t, fz + t), (hx + t, fz + t)] {
            s.block([cx - 0.06, HOUSE_FLOOR, cz - 0.06], [cx + 0.06, wh, cz + 0.06], &TRIM);
        }
        // Doorframe trim
        s.block([-FRONT_DOOR_HALF - 0.08, HOUSE_FLOOR, fz + t], [-FRONT_DOOR_HALF, FRONT_DOOR_H + 0.08, fz + t + 0.07], &TRIM);
        s.block([FRONT_DOOR_HALF, HOUSE_FLOOR, fz + t], [FRONT_DOOR_HALF + 0.08, FRONT_DOOR_H + 0.08, fz + t + 0.07], &TRIM);
        s.block([-FRONT_DOOR_HALF - 0.08, FRONT_DOOR_H, fz + t], [FRONT_DOOR_HALF + 0.08, FRONT_DOOR_H + 0.09, fz + t + 0.07], &TRIM);
    }
    s
}

/// House interior: warm timber walls, floor, rug, ceiling beams, kitchen counter, bedroom bed,
/// chest frame, TV stand, and trophy wall rail. Uses `own = 1.0` so light switches brighten/dim the house!
pub fn house_inside(near: bool) -> Solid {
    let mut s = Solid::default();
    let (hx, bz, fz, wh, fl) = (HOUSE_HALF_X - 0.03, HOUSE_BACK_Z + 0.03, HOUSE_FRONT_Z - 0.03, HOUSE_WALL_H - 0.04, HOUSE_FLOOR);
    let wall = inside_lit([0.76, 0.64, 0.46], 0.92);
    let floor = inside_lit([0.44, 0.27, 0.12], 0.88);
    let ceil = inside_lit([0.62, 0.50, 0.34], 0.84);
    let mid = [0.0, 1.6, 0.0];

    // Floor & ceiling
    s.face(&[[-hx, fl, bz], [hx, fl, bz], [hx, fl, fz], [-hx, fl, fz]], [0.0, 0.0, 0.0], &floor);
    s.face(&[[-hx, wh, bz], [-hx, wh, fz], [hx, wh, fz], [hx, wh, bz]], [0.0, 9.0, 0.0], &ceil);
    // Inner faces of perimeter walls
    s.face(&[[-hx, fl, bz], [hx, fl, bz], [hx, wh, bz], [-hx, wh, bz]], mid, &wall);
    s.face(&[[-hx, fl, bz], [-hx, fl, fz], [-hx, wh, fz], [-hx, wh, bz]], mid, &wall);
    s.face(&[[hx, fl, bz], [hx, wh, bz], [hx, wh, fz], [hx, fl, fz]], mid, &wall);
    s.face(&[[-hx, fl, fz], [-FRONT_DOOR_HALF, fl, fz], [-FRONT_DOOR_HALF, wh, fz], [-hx, wh, fz]], mid, &wall);
    s.face(&[[FRONT_DOOR_HALF, fl, fz], [hx, fl, fz], [hx, wh, fz], [FRONT_DOOR_HALF, wh, fz]], mid, &wall);
    s.face(&[[-FRONT_DOOR_HALF, FRONT_DOOR_H, fz], [FRONT_DOOR_HALF, FRONT_DOOR_H, fz], [FRONT_DOOR_HALF, wh, fz], [-FRONT_DOOR_HALF, wh, fz]], mid, &wall);

    // Interior bedroom partition wall
    for [low, high] in &HOUSE_WALLS[6..9] {
        s.block(*low, *high, &inside_lit([0.70, 0.58, 0.42], 0.88));
    }

    // Living room rug (where the dog loves to nap!)
    s.face(&[[0.15, fl + 0.015, -1.65], [3.25, fl + 0.015, -1.65], [3.25, fl + 0.015, 1.55], [0.15, fl + 0.015, 1.55]], [1.7, 0.0, 0.0], &ink([0.46, 0.14, 0.10], Stuff::Inside).open(0.95));

    // Kitchen counter cabinet & countertop
    let cab = inside_lit([0.48, 0.34, 0.20], 0.86);
    let top = inside_lit([0.82, 0.78, 0.70], 0.94);
    s.block([1.92, fl, -3.70], [4.62, fl + 0.84, -2.88], &cab);
    s.block([1.88, fl + 0.84, -3.74], [4.66, fl + 0.90, -2.84], &top);

    // Bedroom chest of drawers frame (drawer slides out from front face)
    s.block([-4.52, fl, -3.70], [-2.78, fl + 0.85, -3.05], &WOOD_DARK.open(0.9));
    // Bedroom cozy bed with blue quilt & pillow
    s.block([-4.62, fl, 1.48], [-2.68, fl + 0.44, 3.52], &WOOD_DARK.open(0.85));
    s.block([-4.55, fl + 0.44, 1.54], [-2.75, fl + 0.62, 3.46], &ink([0.14, 0.28, 0.48], Stuff::Inside).open(0.95));
    s.block([-4.45, fl + 0.62, 2.92], [-2.85, fl + 0.76, 3.40], &ink([0.82, 0.80, 0.75], Stuff::Inside).open(0.95));

    if near {
        // Exposed ceiling timber beams
        for z in [-2.2f32, 0.0, 2.2] {
            s.block([-hx, wh - 0.16, z - 0.08], [hx, wh, z + 0.08], &WOOD_DARK.open(0.85));
        }
        // Wooden trophy wall rail along the back living-room wall (X = -1.1..1.75, Y = 1.4..2.5)
        s.block([-1.15, 1.38, bz + 0.01], [1.75, 2.52, bz + 0.05], &WOOD_LIGHT.open(0.85));
        // Indoor window frames
        for wx in [-2.75f32, 2.75] {
            s.face(&[[wx - 0.82, 1.16, fz - 0.01], [wx + 0.82, 1.16, fz - 0.01], [wx + 0.82, 2.24, fz - 0.01], [wx - 0.82, 2.24, fz - 0.01]], mid, &ink([0.45, 0.60, 0.78], Stuff::Tube));
        }
    }
    s
}

/// A hinged wooden door: hinge edge at X = 0, extending to +X = 1.22 m, height 2.20 m.
pub fn door() -> Solid {
    let mut s = Solid::default();
    let panel = own(0.85, Stuff::Dull);
    let trim = own(0.65, Stuff::Dull);
    s.block([0.0, 0.0, -0.035], [1.20, 2.20, 0.035], &panel);
    // Decorative inset rail + brass doorknob on both sides
    s.block([0.14, 0.22, -0.045], [1.06, 0.96, 0.045], &trim);
    s.block([0.14, 1.18, -0.045], [1.06, 1.98, 0.045], &trim);
    let brass = ink([0.78, 0.58, 0.16], Stuff::Paint);
    s.block([1.02, 0.98, -0.09], [1.10, 1.07, 0.09], &brass);
    s
}

/// A pull-out drawer box with a handle and colorful everyday keepsakes inside (spoon, notebook, mittens).
pub fn drawer() -> Solid {
    let mut s = Solid::default();
    let wood = own(0.82, Stuff::Inside);
    let front = own(0.95, Stuff::Inside);
    // Drawer box sides & bottom
    s.block([-0.34, 0.0, -0.26], [0.34, 0.03, 0.24], &wood);
    s.block([-0.34, 0.03, -0.26], [-0.30, 0.16, 0.24], &wood);
    s.block([0.30, 0.03, -0.26], [0.34, 0.16, 0.24], &wood);
    s.block([-0.30, 0.03, -0.26], [0.30, 0.16, -0.22], &wood);
    // Front face & metal pull handle
    s.block([-0.37, -0.01, 0.22], [0.37, 0.19, 0.27], &front);
    s.block([-0.10, 0.08, 0.27], [0.10, 0.12, 0.31], &CHROME);
    // Everyday keepsakes tucked inside so opening the drawer feels rewarding
    s.block([-0.22, 0.03, -0.14], [-0.04, 0.09, 0.12], &ink([0.72, 0.18, 0.14], Stuff::Inside));
    s.block([0.04, 0.03, -0.16], [0.24, 0.08, 0.06], &ink([0.18, 0.52, 0.72], Stuff::Inside));
    s.block([0.08, 0.03, 0.10], [0.22, 0.10, 0.18], &ink([0.82, 0.66, 0.14], Stuff::Inside));
    s
}

/// Warm ceiling / table lamp fixture: `own = 1.0` `Stuff::Tube` glows warmly when tinted bright, dark when off!
pub fn lamp() -> Solid {
    let mut s = Solid::default();
    let shade = own(1.0, Stuff::Tube);
    let stem = ink([0.18, 0.16, 0.14], Stuff::Inside);
    s.limb([0.0, 0.0, 0.0], [0.0, 0.26, 0.0], [0.025, 0.025], &stem);
    s.tube(&[[0.0, 0.0, 0.24, 0.24], [0.0, 0.0, 0.14, 0.14]], 8, |_, _| shade);
    // Shade dome (vertical block ring)
    s.block([-0.22, 0.20, -0.22], [0.22, 0.40, 0.22], &shade);
    s
}

/// Kitchen sink basin + curved chrome tap faucet. Origin at counter surface.
pub fn sink() -> Solid {
    let mut s = Solid::default();
    let steel = ink([0.48, 0.50, 0.52], Stuff::Paint);
    // Rim & recessed dark basin
    s.block([-0.38, 0.0, -0.26], [0.38, 0.04, 0.26], &steel);
    s.block([-0.32, 0.01, -0.20], [0.32, 0.05, 0.20], &ink([0.14, 0.17, 0.20], Stuff::Inside));
    // Gooseneck faucet
    s.limb([0.0, 0.04, -0.22], [0.0, 0.30, -0.22], [0.024, 0.022], &CHROME);
    s.limb([0.0, 0.30, -0.22], [0.0, 0.32, -0.06], [0.022, 0.020], &CHROME);
    s.limb([0.0, 0.32, -0.06], [0.0, 0.24, -0.04], [0.020, 0.018], &CHROME);
    // Hot & cold tap handles
    s.block([-0.14, 0.04, -0.24], [-0.08, 0.11, -0.18], &ink([0.65, 0.12, 0.10], Stuff::Paint));
    s.block([0.08, 0.04, -0.24], [0.14, 0.11, -0.18], &ink([0.12, 0.32, 0.68], Stuff::Paint));
    s
}

/// Television set on a low wooden media stand. Screen uses `own = 1.0` `Stuff::Tube` so turning it ON
/// and switching channels lights up the screen in distinct colours!
pub fn tv() -> Solid {
    let mut s = Solid::default();
    // Wooden stand
    s.block([-0.82, 0.0, -0.34], [0.82, 0.56, 0.34], &WOOD_DARK.open(0.9));
    // TV bezel
    s.block([-0.68, 0.62, -0.08], [0.68, 1.44, 0.08], &DARK);
    // Pedestal neck
    s.block([-0.16, 0.56, -0.06], [0.16, 0.64, 0.06], &DARK);
    // Glowing front screen (+Z face, tinted by channel color or near-black when off)
    let screen = own(1.0, Stuff::Tube);
    s.face(&[[-0.62, 0.68, 0.09], [0.62, 0.68, 0.09], [0.62, 1.38, 0.09], [-0.62, 1.38, 0.09]], [0.0, 1.0, -1.0], &screen);
    s
}

/// Cozy living room sofa facing +Z.
pub fn sofa() -> Solid {
    let mut s = Solid::default();
    let fabric = own(0.90, Stuff::Inside);
    let cushion = own(1.0, Stuff::Inside);
    // Base & legs
    s.block([-0.88, 0.08, -0.44], [0.88, 0.34, 0.44], &WOOD_DARK.open(0.85));
    // Seat cushions
    s.block([-0.80, 0.34, -0.36], [0.80, 0.50, 0.42], &cushion);
    // Backrest & armrests
    s.block([-0.86, 0.34, -0.44], [0.86, 0.88, -0.22], &fabric);
    s.block([-0.90, 0.28, -0.42], [-0.74, 0.64, 0.42], &fabric);
    s.block([0.74, 0.28, -0.42], [0.90, 0.64, 0.42], &fabric);
    s
}

/// Beveled wooden trophy mount plaque for hanging a caught fish on the house wall.
pub fn plaque() -> Solid {
    let mut s = Solid::default();
    s.block([-0.42, -0.18, 0.0], [0.42, 0.18, 0.035], &WOOD_DARK.open(0.95));
    s.block([-0.37, -0.14, 0.035], [0.37, 0.14, 0.055], &WOOD_LIGHT.open(0.95));
    s
}

/// Friendly Alaskan dog with articulated walking legs (`Joint::Leg`) and happy nodding head (`Joint::Head`).
/// Origin on ground under its middle, facing +Z. Tail is rendered separately via `dog_tail()` for smooth wagging!
pub fn dog(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 8 } else { 5 };
    let coat = |_: f32, up: f32| own(if up < -0.35 { 0.82 } else { 1.0 }, Stuff::Dull).open(0.82 + 0.18 * up.max(0.0));
    // Cozy torso
    s.tube(
        &[
            [-0.38, 0.44, 0.10, 0.09],
            [-0.28, 0.44, 0.15, 0.14],
            [0.02, 0.43, 0.16, 0.15],
            [0.24, 0.46, 0.15, 0.15],
            [0.36, 0.48, 0.10, 0.11],
        ],
        sides,
        coat,
    );
    // Red collar round the neck
    s.tube(&[[0.30, 0.49, 0.115, 0.115], [0.36, 0.51, 0.115, 0.115]], sides, |_, _| ink([0.72, 0.09, 0.06], Stuff::Paint));

    // Four animated legs
    let hip = 0.36;
    for (x, z, late) in [(-1.0f32, 1.0f32, 0.0), (1.0, 1.0, 0.5), (1.0, -1.0, 0.08), (-1.0, -1.0, 0.58)] {
        let top = [x * 0.105, hip, z * 0.25];
        s.moves(Joint::Leg { hip: top, late });
        s.limb([top[0], hip + 0.06, top[2]], [top[0], 0.05, top[2]], [0.048, 0.036], &own(0.88, Stuff::Dull));
        // Cute pale paws
        s.block([top[0] - 0.036, 0.0, top[2] - 0.03], [top[0] + 0.036, 0.055, top[2] + 0.065], &ink([0.78, 0.72, 0.62], Stuff::Dull));
    }

    // Articulated head, snout, friendly dark nose, and floppy/perky ears
    let neck = [0.0, 0.50, 0.30];
    let head = [0.0, 0.65, 0.42];
    s.moves(Joint::Head { from: neck });
    s.limb(neck, head, [0.095, 0.095], &own(1.0, Stuff::Dull));
    // Cranium & snout
    s.block([-0.10, 0.58, 0.34], [0.10, 0.76, 0.53], &own(1.0, Stuff::Dull));
    s.block([-0.065, 0.58, 0.52], [0.065, 0.68, 0.67], &own(0.92, Stuff::Dull));
    // Wet black nose + eyes
    s.block([-0.028, 0.63, 0.66], [0.028, 0.68, 0.70], &DARK);
    if near {
        for side in [-1.0f32, 1.0] {
            s.block([side * 0.058 - 0.015, 0.69, 0.525], [side * 0.058 + 0.015, 0.72, 0.545], &DARK);
            // Warm ears
            s.block([side * 0.10 - 0.028, 0.64, 0.37], [side * 0.10 + 0.028, 0.80, 0.45], &own(0.68, Stuff::Dull));
        }
    }
    s.moves(Joint::Fixed);
    s
}

/// Fluffy wagging dog tail, pivoted at its base (0, 0, 0) extending back (-Z) and slightly up (+Y).
pub fn dog_tail() -> Solid {
    let mut s = Solid::default();
    s.limb([0.0, 0.0, 0.0], [0.0, 0.16, -0.18], [0.042, 0.036], &own(0.92, Stuff::Dull));
    s.limb([0.0, 0.16, -0.18], [0.0, 0.28, -0.28], [0.036, 0.020], &ink([0.82, 0.78, 0.70], Stuff::Dull));
    s
}

/// Rustic Alaskan Tackle Shop exterior: timber cabin, green roof, porch, big glass window, and fish signboard.
pub fn shop_outer(near: bool) -> Solid {
    let mut s = Solid::default();
    let (hx, bz, fz, wh, t) = (SHOP_HALF_X, SHOP_BACK_Z, SHOP_FRONT_Z, SHOP_WALL_H, HOUSE_THICK);
    s.block([-hx - t - 0.05, 0.0, bz - t - 0.05], [hx + t + 0.05, SHOP_FLOOR + 0.04, fz + t + 0.05], &ink([0.22, 0.21, 0.19], Stuff::Dull));
    for [low, high] in SHOP_WALLS {
        s.block(low, high, &SHOP_TIMBER);
    }
    // Gabled green metal roof
    let ridge_y = wh + 1.85;
    let over = 0.55;
    let (x0, x1, z0, z1) = (-hx - t - over, hx + t + over, bz - t - over, fz + t + over);
    s.face(&[[x0, wh - 0.10, z0], [0.0, ridge_y, z0], [0.0, ridge_y, z1], [x0, wh - 0.10, z1]], [0.0, 1.0, 0.0], &ROOF_GREEN);
    s.face(&[[0.0, ridge_y, z0], [x1, wh - 0.10, z0], [x1, wh - 0.10, z1], [0.0, ridge_y, z1]], [0.0, 1.0, 0.0], &ROOF_GREEN);
    s.face(&[[-hx - t, wh, fz + t], [hx + t, wh, fz + t], [0.0, ridge_y - 0.05, fz + t]], [0.0, wh, 0.0], &CEDAR);
    s.face(&[[-hx - t, wh, bz - t], [0.0, ridge_y - 0.05, bz - t], [hx + t, wh, bz - t]], [0.0, wh, 0.0], &CEDAR);
    // Front wooden boardwalk porch
    s.block([-hx, 0.0, fz + t], [hx, SHOP_FLOOR, fz + t + 1.8], &PORCH_WOOD);
    // Wooden fish signboard over the entrance (iconic picture, no text needed!)
    s.block([-1.55, 2.55, fz + t + 0.04], [1.55, 3.30, fz + t + 0.14], &ink([0.10, 0.30, 0.45], Stuff::Paint));
    s.block([-0.85, 2.78, fz + t + 0.14], [0.65, 3.08, fz + t + 0.20], &ink([0.82, 0.56, 0.12], Stuff::Paint));
    s.face(&[[0.65, 2.93, fz + t + 0.17], [1.10, 3.16, fz + t + 0.17], [1.10, 2.70, fz + t + 0.17]], [0.0, 2.9, 0.0], &ink([0.82, 0.56, 0.12], Stuff::Paint));
    if near {
        for sx in [-3.4f32, -1.2, 1.2, 3.4] {
            s.block([sx - 0.07, SHOP_FLOOR, fz + t + 1.55], [sx + 0.07, wh - 0.06, fz + t + 1.69], &TRIM);
        }
        for wx in [-2.35f32, 2.35] {
            s.block([wx - 0.90, 0.95, fz + t], [wx + 0.90, 2.25, fz + t + 0.06], &TRIM);
            s.face(&[[wx - 0.80, 1.05, fz + t + 0.07], [wx + 0.80, 1.05, fz + t + 0.07], [wx + 0.80, 2.15, fz + t + 0.07], [wx - 0.80, 2.15, fz + t + 0.07]], [wx, 1.6, 0.0], &GLASS);
        }
    }
    s
}

/// Tackle Shop interior: warm timber planks, sales counter with brass scale, rod rack, and colorful lure pegboard.
pub fn shop_inside(near: bool) -> Solid {
    let mut s = Solid::default();
    let (hx, bz, fz, wh, fl) = (SHOP_HALF_X - 0.03, SHOP_BACK_Z + 0.03, SHOP_FRONT_Z - 0.03, SHOP_WALL_H - 0.04, SHOP_FLOOR);
    let wall = inside_lit([0.66, 0.52, 0.34], 0.90);
    let floor = inside_lit([0.40, 0.24, 0.11], 0.86);
    let mid = [0.0, 1.5, 0.0];
    s.face(&[[-hx, fl, bz], [hx, fl, bz], [hx, fl, fz], [-hx, fl, fz]], [0.0, 0.0, 0.0], &floor);
    s.face(&[[-hx, wh, bz], [-hx, wh, fz], [hx, wh, fz], [hx, wh, bz]], [0.0, 9.0, 0.0], &inside_lit([0.52, 0.40, 0.26], 0.82));
    s.face(&[[-hx, fl, bz], [hx, fl, bz], [hx, wh, bz], [-hx, wh, bz]], mid, &wall);
    s.face(&[[-hx, fl, bz], [-hx, fl, fz], [-hx, wh, fz], [-hx, wh, bz]], mid, &wall);
    s.face(&[[hx, fl, bz], [hx, wh, bz], [hx, wh, fz], [hx, fl, fz]], mid, &wall);
    // Sales counter + brass fish scale
    s.block([-1.6, fl, -1.95], [1.6, fl + 0.92, -1.15], &WOOD_DARK.open(0.9));
    s.block([-1.68, fl + 0.92, -2.02], [1.68, fl + 0.98, -1.10], &WOOD_LIGHT.open(0.95));
    s.block([-0.24, fl + 0.98, -1.68], [0.24, fl + 1.08, -1.32], &ink([0.75, 0.56, 0.16], Stuff::Paint));
    // Rod rack frame on left wall
    s.block([-3.88, fl, -2.15], [-3.30, fl + 0.18, 1.35], &WOOD_DARK.open(0.9));
    s.block([-3.88, fl + 1.55, -2.15], [-3.40, fl + 1.72, 1.35], &WOOD_DARK.open(0.9));
    // Lure pegboard on right wall
    s.block([3.65, fl + 0.55, -2.15], [3.88, fl + 2.05, 1.35], &ink([0.16, 0.34, 0.42], Stuff::Inside).open(0.95));
    if near {
        // Colourful lures displayed on the right-wall board
        let lures = [[0.85, 0.12, 0.08], [0.85, 0.85, 0.90], [0.88, 0.68, 0.10], [0.16, 0.72, 0.38]];
        for k in 0..8 {
            let z = -1.75 + k as f32 * 0.44;
            let y = fl + 0.95 + (k % 2) as f32 * 0.55;
            s.block([3.52, y, z - 0.07], [3.65, y + 0.18, z + 0.07], &ink(lures[k % 4], Stuff::Paint));
        }
        // Warm overhead shop lamps
        for x in [-1.8f32, 1.8] {
            s.block([x - 0.25, wh - 0.22, -0.3], [x + 0.25, wh - 0.06, 0.3], &ink([1.0, 0.94, 0.76], Stuff::Tube));
        }
    }
    s
}

/// Sturdy timber fishing dock extending out over the lake from shore (`z = -1..14`, deck at `y = 0.58`).
pub fn fishing_dock(near: bool) -> Solid {
    let mut s = Solid::default();
    let (hx, z0, z1, dy) = (DOCK_HALF_X, DOCK_START_Z, DOCK_END_Z, DOCK_DECK_Y);
    let plank = ink([0.36, 0.24, 0.13], Stuff::Dull);
    let post = ink([0.20, 0.13, 0.08], Stuff::Dull);
    // Main timber deck + approach ramp touching y = 0 at shore
    s.block([-hx, dy - 0.12, z0 + 1.4], [hx, dy, z1], &plank);
    // Approach ramp from shore y = 0.0 up to dock deck y = dy
    s.face(&[[-hx, 0.0, z0], [hx, 0.0, z0], [hx, dy, z0 + 1.5], [-hx, dy, z0 + 1.5]], [0.0, -2.0, z0 + 0.5], &plank);
    s.block([-hx, 0.0, z0], [hx, 0.08, z0 + 0.25], &post);
    // Side stringers
    for side in [-1.0f32, 1.0] {
        let x = side * (hx - 0.08);
        s.block([x - 0.08, dy - 0.28, z0 + 1.4], [x + 0.08, dy - 0.12, z1], &post);
    }
    // Pilings going down into the lakebed & rising as mooring bollards
    let count = if near { 5 } else { 3 };
    for k in 0..count {
        let z = 1.6 + k as f32 * ((z1 - 2.0) / (count - 1) as f32);
        for side in [-1.0f32, 1.0] {
            let x = side * (hx - 0.12);
            s.block([x - 0.11, -0.20, z - 0.11], [x + 0.11, dy + 0.45, z + 0.11], &post);
        }
    }
    if near {
        // Wooden tackle bench near the shore end of the dock
        s.block([-hx + 0.12, dy, 2.6], [-hx + 0.62, dy + 0.46, 4.4], &CEDAR);
        // Season signboard post on the right side
        s.block([hx - 0.24, dy, 3.0], [hx - 0.12, dy + 1.35, 3.12], &post);
        s.block([hx - 0.45, dy + 0.90, 2.85], [hx + 0.05, dy + 1.42, 3.25], &ink([0.14, 0.34, 0.24], Stuff::Paint));
    }
    s
}

/// Slender fishing rod: cork handle at origin (y = 0), extending +2.1 m forward (+Z) and slightly up (+Y).
pub fn fishing_rod() -> Solid {
    let mut s = Solid::default();
    let cork = ink([0.52, 0.34, 0.18], Stuff::Dull);
    let blank = own(1.0, Stuff::Paint);
    // Cork grip & spinning reel
    s.limb([0.0, 0.0, 0.0], [0.0, 0.06, 0.32], [0.022, 0.020], &cork);
    s.block([-0.035, -0.05, 0.24], [0.035, 0.04, 0.34], &CHROME);
    // Tapered rod blank
    s.limb([0.0, 0.06, 0.32], [0.0, 0.24, 1.15], [0.015, 0.010], &blank);
    s.limb([0.0, 0.24, 1.15], [0.0, 0.48, 2.05], [0.010, 0.005], &blank);
    s
}

/// Classic red-and-white round fishing float bobber.
pub fn fishing_bobber() -> Solid {
    let mut s = Solid::default();
    let red = ink([0.85, 0.06, 0.04], Stuff::Paint);
    let white = ink([0.92, 0.92, 0.90], Stuff::Paint);
    s.block([-0.065, 0.0, -0.065], [0.065, 0.07, 0.065], &white);
    s.block([-0.072, 0.07, -0.072], [0.072, 0.15, 0.072], &red);
    s.limb([0.0, 0.14, 0.0], [0.0, 0.25, 0.0], [0.010, 0.006], &ink([0.95, 0.82, 0.10], Stuff::Tube));
    s
}

/// Streamlined Alaskan salmonid/grayling fish (1.0 m nominal length, scaled by actual caught length!).
/// Facing +Z, centred at origin; `own = 1.0` tint colors each species distinctively.
pub fn fish(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 8 } else { 5 };
    let scales = |along: f32, up: f32| {
        if up < -0.35 {
            // Silvery pale belly
            ink([0.78, 0.80, 0.82], Stuff::Paint)
        } else if along > 0.78 {
            own(0.72, Stuff::Paint)
        } else {
            own(1.0, Stuff::Paint)
        }
    };
    s.tube(
        &[
            [-0.44, 0.0, 0.018, 0.032],
            [-0.26, 0.0, 0.048, 0.095],
            [0.02, 0.0, 0.072, 0.145],
            [0.24, 0.0, 0.065, 0.130],
            [0.42, 0.0, 0.038, 0.078],
            [0.50, -0.005, 0.012, 0.025],
        ],
        sides,
        scales,
    );
    // Forked caudal (tail) fin
    let fin = own(0.75, Stuff::Paint);
    s.sheet(&[[0.0, 0.02, -0.40], [0.0, 0.14, -0.58], [0.0, 0.0, -0.49], [0.0, -0.14, -0.58], [0.0, -0.02, -0.40]], &fin);
    // Dorsal fin
    s.sheet(&[[0.0, 0.12, 0.08], [0.0, 0.25, -0.04], [0.0, 0.21, -0.20], [0.0, 0.10, -0.18]], &fin);
    // Pectoral fins
    for side in [-1.0f32, 1.0] {
        s.sheet(&[[side * 0.05, -0.06, 0.20], [side * 0.16, -0.12, 0.06], [side * 0.06, -0.09, 0.04]], &fin);
    }
    if near {
        for side in [-1.0f32, 1.0] {
            s.block([side * 0.042 - 0.01, 0.02, 0.34], [side * 0.042 + 0.01, 0.055, 0.375], &DARK);
        }
    }
    s
}

/// Vertical translucent/sparkling water stream (1.0 m tall, slender so segmented fishing line reads crisp).
pub fn water_jet() -> Solid {
    let mut s = Solid::default();
    let stream = own(1.0, Stuff::Tube);
    s.limb([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0055, 0.0045], &stream);
    s
}
