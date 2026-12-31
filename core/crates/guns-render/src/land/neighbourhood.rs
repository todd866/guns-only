//! Anchorage neighbourhoods at driver height, streamed in 240 m spatial chunks so Apple TV holds its frame rate
//! and memory budget while driving across the Inner Anchorage Bowl.
//!
//! All road positions and building footprints come from OpenStreetMap; street lights, traffic signs, street-name
//! blades, fire hydrants with Alaskan winter snow-marker whips, utility poles, mailboxes, transit shelters, and
//! kerbside parked vehicles are ours, with no real shop names or brands.

use core::f64::consts::{FRAC_PI_2, PI};
use std::collections::HashMap;

use guns_core::{V3, v3};
use guns_world::roads::Kind;
use guns_world::towns::Build;
use guns_world::{Ground, maps};

use super::Budget;
use super::bake::{chance, hash};
use super::clear::Built;
use super::company::{Color, GLASS, METAL, Making, WOOL};
use super::crowd::{ALWAYS, Placed, turned};
use super::kit::Kit;
use super::places::{Lamp, Standing};

/// Metres to a side of one streamed street-furniture chunk (matches `plants::SQUARE`).
pub const CHUNK: f64 = 240.0;
/// Maximum street-light lamp glows uploaded per frame on top of airfield lights.
pub const MAX_STREET_LAMPS: usize = 512;
/// Origin index in `places::ORIGINS` (`base::MIDDLE`, within 7.6 km of all of Inner Anchorage, <0.5 mm f32 error).
const ORIGIN_INDEX: u32 = 4;

/// A named area of Anchorage furnished at street level: `[west, east, south, north]`, metres from map middle.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub west: f64,
    pub east: f64,
    pub south: f64,
    pub north: f64,
}

impl Zone {
    pub const fn new(west: f64, east: f64, south: f64, north: f64) -> Zone {
        Zone { west, east, south, north }
    }

    pub fn holds(self, p: [f64; 2]) -> bool {
        p[0] >= self.west && p[0] <= self.east && p[1] >= self.south && p[1] <= self.north
    }
}

/// Step 1: Government Hill, the historic Anchorage neighbourhood immediately outside Elmendorf's gate (centred on
/// E Bluff Drive and the residential grid around `home` at -37888, -8894).
pub const GOVERNMENT_HILL: Zone = Zone::new(-39_250.0, -37_100.0, -9_450.0, -7_700.0);
/// Step 2 widening across the contiguous Inner Anchorage Bowl (22 km2, ~9,170 buildings, ~2,690 urban ways),
/// stopping before Midtown/South Anchorage's big-box strip corridors and the steep Chugach foothill roads.
pub const MOUNTAIN_VIEW: Zone = Zone::new(-37_100.0, -34_000.0, -10_100.0, -8_100.0);
pub const DOWNTOWN: Zone = Zone::new(-41_200.0, -38_200.0, -11_500.0, -9_450.0);
pub const FAIRVIEW: Zone = Zone::new(-38_200.0, -34_800.0, -11_800.0, -10_100.0);
/// Central downtown business district where utilities run underground (no wooden poles or roadside mailboxes).
pub(super) const DOWNTOWN_CORE: Zone = Zone::new(-40_400.0, -38_600.0, -10_750.0, -9_600.0);

/// Neighbourhoods furnished at street level. Widened only where driver-height stills hold up.
pub const ZONES: &[Zone] = &[GOVERNMENT_HILL, MOUNTAIN_VIEW, DOWNTOWN, FAIRVIEW];

/// Whether a place lies in a detailed street-level neighbourhood.
pub fn in_neighbourhood(p: [f64; 2]) -> bool {
    ZONES.iter().any(|z| z.holds(p))
}

fn chunk_of(p: [f64; 2]) -> (i32, i32) {
    ((p[0] / CHUNK).floor() as i32, (p[1] / CHUNK).floor() as i32)
}

/// Horizontal distance from `eye` to the nearest point of chunk `(i, j)`.
fn chunk_away(eye: V3, i: i32, j: i32) -> f64 {
    let gap = |v: f64, n: i32| (n as f64 * CHUNK - v).max(v - (n + 1) as f64 * CHUNK).max(0.0);
    gap(eye.x, i).hypot(gap(eye.z, j))
}

const GALV: Color = [0.46, 0.48, 0.50];
const DARK_METAL: Color = [0.075, 0.080, 0.086];
const CONCRETE: Color = [0.38, 0.37, 0.35];
const WHITE: Color = [0.80, 0.80, 0.78];
const BLACK: Color = [0.025, 0.025, 0.028];
const STOP_RED: Color = [0.58, 0.026, 0.022];
const SIGN_GREEN: Color = [0.018, 0.21, 0.078];
const SIGN_YELLOW: Color = [0.76, 0.52, 0.025];
const SIGN_ORANGE: Color = [0.78, 0.20, 0.020];
const SIGN_BLUE: Color = [0.032, 0.14, 0.36];
const CREOSOTE: Color = [0.115, 0.088, 0.062];
const CEDAR: Color = [0.24, 0.165, 0.100];
const LAMP_LENS: Color = [0.92, 0.88, 0.76];
const TINT: Color = [0.024, 0.036, 0.044];
const TYRE: Color = [0.022, 0.022, 0.024];
const ALLOY: Color = [0.44, 0.45, 0.46];
const HEADLIGHT: Color = [0.86, 0.84, 0.74];
const TAILLIGHT: Color = [0.56, 0.025, 0.018];
const SIGNAL_GREEN: Color = [0.04, 0.55, 0.22];
const SIGNAL_AMBER: Color = [0.74, 0.42, 0.02];

type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));

pub const MODELS: [Maker<'static>; 16] = [
    ("street_light", &street_light),
    ("stop_sign", &stop_sign),
    ("speed_sign_25", &|m| speed_sign(m, [TWO, FIVE])),
    ("speed_sign_35", &|m| speed_sign(m, [THREE, FIVE])),
    ("street_blades", &street_blades),
    ("ped_sign", &ped_sign),
    ("hydrant", &hydrant),
    ("utility_pole", &|m| utility_pole(m, false)),
    ("utility_pole_tx", &|m| utility_pole(m, true)),
    ("mailbox_post", &mailbox_post),
    ("signal_pole", &signal_pole),
    ("bus_shelter", &bus_shelter),
    ("parked_sedan_a", &|m| parked_sedan(m, [0.68, 0.68, 0.65])),
    ("parked_sedan_b", &|m| parked_sedan(m, [0.055, 0.11, 0.22])),
    ("parked_suv", &|m| parked_suv(m, [0.14, 0.15, 0.16])),
    ("parked_pickup", &|m| parked_pickup(m, [0.34, 0.055, 0.045])),
];

// 3x5 pixel glyphs for crisp sign faces, matching base.rs's runway hold signs.
const TWO: [u8; 5] = [7, 1, 7, 4, 7];
const THREE: [u8; 5] = [7, 1, 7, 1, 7];
const FIVE: [u8; 5] = [7, 4, 7, 1, 7];
const LETTER_S: [u8; 5] = [7, 4, 7, 1, 7];
const LETTER_T: [u8; 5] = [7, 2, 2, 2, 2];
const LETTER_O: [u8; 5] = [7, 5, 5, 5, 7];
const LETTER_P: [u8; 5] = [7, 5, 7, 4, 4];

fn draw_glyphs(m: &mut Making<'_>, glyphs: &[[u8; 5]], [cx, cy, z]: [f32; 3], cell: f32, gap: f32, color: Color) {
    let total = glyphs.len() as f32 * (3.0 * cell + gap) - gap;
    let x0 = cx - total * 0.5;
    let y0 = cy + 2.5 * cell;
    for (n, glyph) in glyphs.iter().enumerate() {
        let gx = x0 + n as f32 * (3.0 * cell + gap);
        for (row, bits) in glyph.iter().enumerate() {
            for col in (0..3).filter(|c| bits >> (2 - c) & 1 == 1) {
                let x = gx + col as f32 * cell;
                let y = y0 - row as f32 * cell;
                m.sheet([[x, y - cell, z], [x + cell, y - cell, z], [x + cell, y, z], [x, y, z]], color, WOOL);
            }
        }
    }
}

/// Galvanized cobra-head street light, 8.6 m tall, mast arm reaching along +Z out over the carriageway.
fn street_light(m: &mut Making<'_>) {
    m.frustum([-0.22, -0.22], [0.22, 0.22], -0.15, [-0.17, -0.17], [0.17, 0.17], 0.42, CONCRETE, WOOL);
    m.stick([0.0, 0.40, 0.0], [0.0, 8.50, 0.0], [0.11, 0.065], GALV, METAL);
    m.stick([0.0, 8.20, 0.0], [0.0, 8.68, 1.15], [0.055, 0.045], GALV, METAL);
    m.stick([0.0, 8.68, 1.15], [0.0, 8.84, 2.25], [0.045, 0.038], GALV, METAL);
    m.frustum([-0.15, 2.05], [0.15, 2.72], 8.78, [-0.11, 2.12], [0.11, 2.66], 8.94, GALV, METAL);
    m.slab([-0.12, 8.74, 2.14], [0.12, 8.79, 2.66], LAMP_LENS, GLASS);
}

/// MUTCD R1-1 30-inch red octagonal STOP sign mounted high enough (2.15 m bottom) to clear Anchorage snowbanks.
fn stop_sign(m: &mut Making<'_>) {
    m.stick([0.0, -0.15, 0.0], [0.0, 2.86, 0.0], [0.036, 0.034], GALV, METAL);
    let cy = 2.54;
    let ring = |r: f32, z: f32| -> [[f32; 3]; 8] {
        core::array::from_fn(|k| {
            let a = (k as f32 + 0.5) * core::f32::consts::FRAC_PI_4;
            [r * a.sin(), cy + r * a.cos(), z]
        })
    };
    let fill_oct = |m: &mut Making<'_>, r: f32, z: f32, color: Color| {
        let pts = ring(r, z);
        for k in (1..7).step_by(2) {
            m.sheet([pts[0], pts[k], pts[k + 1], pts[(k + 2).min(7)]], color, WOOL);
        }
    };
    fill_oct(m, 0.41, 0.030, GALV);
    fill_oct(m, 0.41, 0.042, WHITE);
    fill_oct(m, 0.375, 0.048, STOP_RED);
    draw_glyphs(m, &[LETTER_S, LETTER_T, LETTER_O, LETTER_P], [0.0, cy, 0.055], 0.044, 0.032, WHITE);
}

/// MUTCD R2-1 white vertical speed-limit sign (25 or 35 MPH), facing +Z.
fn speed_sign(m: &mut Making<'_>, digits: [[u8; 5]; 2]) {
    m.stick([0.0, -0.15, 0.0], [0.0, 2.85, 0.0], [0.034, 0.032], GALV, METAL);
    m.slab([-0.31, 2.15, 0.025], [0.31, 2.91, 0.045], WHITE, WOOL);
    m.sheet([[-0.28, 2.86, 0.050], [0.28, 2.86, 0.050], [0.28, 2.885, 0.050], [-0.28, 2.885, 0.050]], BLACK, WOOL);
    m.sheet([[-0.28, 2.175, 0.050], [0.28, 2.175, 0.050], [0.28, 2.20, 0.050], [-0.28, 2.20, 0.050]], BLACK, WOOL);
    m.sheet([[-0.28, 2.175, 0.050], [-0.255, 2.175, 0.050], [-0.255, 2.885, 0.050], [-0.28, 2.885, 0.050]], BLACK, WOOL);
    m.sheet([[0.255, 2.175, 0.050], [0.28, 2.175, 0.050], [0.28, 2.885, 0.050], [0.255, 2.885, 0.050]], BLACK, WOOL);
    m.sheet([[-0.20, 2.75, 0.052], [0.20, 2.75, 0.052], [0.20, 2.81, 0.052], [-0.20, 2.81, 0.052]], BLACK, WOOL);
    m.sheet([[-0.18, 2.66, 0.052], [0.18, 2.66, 0.052], [0.18, 2.72, 0.052], [-0.18, 2.72, 0.052]], BLACK, WOOL);
    draw_glyphs(m, &digits, [0.0, 2.42, 0.054], 0.068, 0.055, BLACK);
}

/// Two perpendicular green municipal street-name blades atop a galvanized corner post.
fn street_blades(m: &mut Making<'_>) {
    m.stick([0.0, -0.15, 0.0], [0.0, 3.25, 0.0], [0.036, 0.034], GALV, METAL);
    m.slab([-0.48, 2.92, -0.015], [0.48, 3.12, 0.015], SIGN_GREEN, METAL);
    for z in [-0.019, 0.019f32] {
        m.sheet([[-0.38, 2.99, z], [0.38, 2.99, z], [0.38, 3.05, z], [-0.38, 3.05, z]], WHITE, WOOL);
    }
    m.slab([-0.015, 3.13, -0.46], [0.015, 3.33, 0.46], SIGN_GREEN, METAL);
    for x in [-0.019, 0.019f32] {
        m.sheet([[x, 3.20, -0.36], [x, 3.20, 0.36], [x, 3.26, 0.36], [x, 3.26, -0.36]], WHITE, WOOL);
    }
}

/// MUTCD W11-2 yellow diamond pedestrian/crossing warning sign, facing +Z.
fn ped_sign(m: &mut Making<'_>) {
    m.stick([0.0, -0.15, 0.0], [0.0, 2.95, 0.0], [0.034, 0.032], GALV, METAL);
    let cy = 2.58;
    let diamond = |r: f32, z: f32| [[0.0, cy - r, z], [r, cy, z], [0.0, cy + r, z], [-r, cy, z]];
    m.sheet(diamond(0.46, 0.032), GALV, METAL);
    m.sheet(diamond(0.46, 0.042), SIGN_YELLOW, WOOL);
    m.sheet(diamond(0.42, 0.046), BLACK, WOOL);
    m.sheet(diamond(0.39, 0.050), SIGN_YELLOW, WOOL);
    m.sheet([[-0.035, cy + 0.14, 0.055], [0.035, cy + 0.14, 0.055], [0.035, cy + 0.21, 0.055], [-0.035, cy + 0.21, 0.055]], BLACK, WOOL);
    m.sheet([[-0.045, cy - 0.04, 0.055], [0.045, cy - 0.04, 0.055], [0.055, cy + 0.12, 0.055], [-0.055, cy + 0.12, 0.055]], BLACK, WOOL);
    m.sheet([[-0.09, cy - 0.20, 0.055], [-0.02, cy - 0.20, 0.055], [0.01, cy - 0.03, 0.055], [-0.05, cy - 0.03, 0.055]], BLACK, WOOL);
    m.sheet([[0.03, cy - 0.20, 0.055], [0.10, cy - 0.20, 0.055], [0.05, cy - 0.03, 0.055], [-0.01, cy - 0.03, 0.055]], BLACK, WOOL);
}

/// Anchorage red fire hydrant with tall winter snow-marker whip (reflective orange & white bands).
fn hydrant(m: &mut Making<'_>) {
    m.stick([0.0, -0.05, 0.0], [0.0, 0.08, 0.0], [0.18, 0.16], STOP_RED, METAL);
    m.stick([0.0, 0.08, 0.0], [0.0, 0.68, 0.0], [0.12, 0.115], STOP_RED, METAL);
    m.stick([0.0, 0.68, 0.0], [0.0, 0.80, 0.0], [0.145, 0.055], STOP_RED, METAL);
    m.stick([0.0, 0.80, 0.0], [0.0, 0.86, 0.0], [0.04, 0.04], ALLOY, METAL);
    m.stick([-0.19, 0.50, 0.0], [0.19, 0.50, 0.0], [0.055, 0.055], ALLOY, METAL);
    m.stick([0.0, 0.44, 0.0], [0.0, 0.44, 0.17], [0.068, 0.068], ALLOY, METAL);
    m.stick([0.0, 0.65, -0.10], [0.0, 1.35, -0.10], [0.012, 0.010], WHITE, WOOL);
    m.stick([0.0, 1.35, -0.10], [0.0, 1.62, -0.10], [0.012, 0.012], SIGN_ORANGE, WOOL);
    m.stick([0.0, 1.62, -0.10], [0.0, 1.84, -0.10], [0.012, 0.012], WHITE, WOOL);
    m.stick([0.0, 1.84, -0.10], [0.0, 2.08, -0.10], [0.012, 0.010], SIGN_ORANGE, WOOL);
}

/// Wooden Alaskan utility/power pole (10.5 m) with crossarms, insulators, and optional distribution transformer drum.
fn utility_pole(m: &mut Making<'_>, transformer: bool) {
    m.stick([0.0, -0.25, 0.0], [0.0, 10.5, 0.0], [0.16, 0.105], CREOSOTE, WOOL);
    m.slab([-1.25, 9.65, -0.07], [1.25, 9.80, 0.07], CREOSOTE, WOOL);
    for side in [-1.0f32, 1.0] {
        m.stick([0.0, 9.05, 0.06], [side * 0.68, 9.68, 0.06], [0.018, 0.018], GALV, METAL);
    }
    for x in [-1.05, 0.0, 1.05f32] {
        m.stick([x, 9.80, 0.0], [x, 10.02, 0.0], [0.045, 0.032], WHITE, GLASS);
    }
    m.slab([-0.75, 8.45, -0.06], [0.75, 8.57, 0.06], CREOSOTE, WOOL);
    if transformer {
        m.stick([0.0, 7.20, 0.34], [0.0, 8.15, 0.34], [0.24, 0.24], GALV, METAL);
        m.stick([0.0, 8.15, 0.34], [0.0, 8.42, 0.34], [0.04, 0.025], WHITE, GLASS);
    }
}

/// Residential roadside mailbox on cedar post, facing +Z toward the road.
fn mailbox_post(m: &mut Making<'_>) {
    m.slab([-0.055, -0.10, -0.055], [0.055, 1.08, 0.055], CEDAR, WOOL);
    m.slab([-0.055, 0.96, -0.06], [0.055, 1.04, 0.28], CEDAR, WOOL);
    m.stick([0.0, 0.66, 0.04], [0.0, 0.98, 0.24], [0.03, 0.03], CEDAR, WOOL);
    m.frustum([-0.11, -0.10], [0.11, 0.38], 1.04, [-0.09, -0.09], [0.09, 0.37], 1.26, DARK_METAL, METAL);
    m.slab([0.11, 1.12, 0.14], [0.125, 1.24, 0.20], STOP_RED, METAL);
}

/// Cantilever traffic signal mast-arm pole for arterial intersections; mast arm extends along +Z over the lanes.
fn signal_pole(m: &mut Making<'_>) {
    m.frustum([-0.34, -0.34], [0.34, 0.34], -0.15, [-0.28, -0.28], [0.28, 0.28], 0.45, CONCRETE, WOOL);
    m.stick([0.0, 0.42, 0.0], [0.0, 6.45, 0.0], [0.16, 0.11], GALV, METAL);
    m.stick([0.0, 5.85, 0.0], [0.0, 6.25, 7.20], [0.11, 0.065], GALV, METAL);
    for (z, y) in [(3.2, 5.45f32), (6.0, 5.65)] {
        m.slab([-0.18, y - 0.56, z - 0.18], [0.18, y + 0.56, z + 0.18], DARK_METAL, METAL);
        m.slab([0.14, y - 0.64, z - 0.25], [0.18, y + 0.64, z + 0.25], BLACK, METAL);
        for (dy, color) in [(0.34, STOP_RED), (0.0, SIGNAL_AMBER), (-0.34, SIGNAL_GREEN)] {
            m.sheet([[-0.19, y + dy - 0.11, z - 0.11], [-0.19, y + dy - 0.11, z + 0.11], [-0.19, y + dy + 0.11, z + 0.11], [-0.19, y + dy + 0.11, z - 0.11]], color, GLASS);
        }
    }
    m.slab([-0.24, 2.95, 0.12], [0.12, 3.45, 0.38], DARK_METAL, METAL);
}

/// Plain municipal transit bus shelter: dark steel frame, glass windbreak walls, cedar bench, sloped roof.
fn bus_shelter(m: &mut Making<'_>) {
    for x in [-1.55, 0.0, 1.55f32] {
        m.slab([x - 0.045, -0.10, -0.68], [x + 0.045, 2.28, -0.59], DARK_METAL, METAL);
    }
    for x in [-1.55, 1.55f32] {
        m.slab([x - 0.045, -0.10, 0.54], [x + 0.045, 2.16, 0.63], DARK_METAL, METAL);
        m.sheet([[x, 0.22, -0.60], [x, 0.22, 0.56], [x, 2.10, 0.56], [x, 2.10, -0.60]], TINT, GLASS);
    }
    m.sheet([[-1.52, 0.22, -0.63], [1.52, 0.22, -0.63], [1.52, 2.20, -0.63], [-1.52, 2.20, -0.63]], TINT, GLASS);
    m.frustum([-1.75, -0.82], [1.75, 0.78], 2.22, [-1.72, -0.78], [1.72, 0.74], 2.38, GALV, METAL);
    m.slab([-1.20, 0.44, -0.50], [1.20, 0.50, -0.12], CEDAR, WOOL);
    for x in [-0.95, 0.95f32] {
        m.slab([x - 0.04, 0.0, -0.46], [x + 0.04, 0.44, -0.18], DARK_METAL, METAL);
    }
    m.stick([2.05, -0.10, 0.45], [2.05, 2.35, 0.45], [0.028, 0.028], GALV, METAL);
    m.slab([1.88, 1.92, 0.47], [2.22, 2.36, 0.50], SIGN_BLUE, METAL);
    m.sheet([[1.93, 2.10, 0.51], [2.17, 2.10, 0.51], [2.17, 2.28, 0.51], [1.93, 2.28, 0.51]], WHITE, WOOL);
}

fn car_wheels(m: &mut Making<'_>, half_w: f32, axles: [f32; 2], radius: f32) {
    for z in axles {
        for side in [-1.0f32, 1.0] {
            let x0 = side * (half_w - 0.14);
            let x1 = side * (half_w + 0.04);
            m.stick([x0, radius, z], [x1, radius, z], [radius, radius], TYRE, WOOL);
            m.stick([x1, radius, z], [x1 + side * 0.02, radius, z], [radius * 0.55, radius * 0.55], ALLOY, METAL);
        }
    }
}

fn car_lights(m: &mut Making<'_>, half_w: f32, front: f32, back: f32, y: f32) {
    for side in [-1.0f32, 1.0] {
        let x0 = side * (half_w - 0.44);
        let x1 = side * (half_w - 0.10);
        let (lo, hi) = (x0.min(x1), x0.max(x1));
        m.slab([lo, y, front - 0.02], [hi, y + 0.16, front + 0.03], HEADLIGHT, GLASS);
        m.slab([lo, y + 0.04, back - 0.03], [hi, y + 0.20, back + 0.02], TAILLIGHT, GLASS);
    }
    m.slab([-0.42, y - 0.04, front - 0.02], [0.42, y + 0.14, front + 0.025], DARK_METAL, METAL);
    m.slab([-0.18, y - 0.06, back - 0.025], [0.18, y + 0.08, back + 0.02], WHITE, WOOL);
}

/// Ordinary 4-door saloon, nose along +Z, grounded at y = 0.
fn parked_sedan(m: &mut Making<'_>, coat: Color) {
    car_wheels(m, 0.88, [-1.36, 1.38], 0.34);
    m.slab([-0.90, 0.30, -2.28], [0.90, 0.48, 2.28], DARK_METAL, WOOL);
    m.frustum([-0.91, -2.25], [0.91, 2.25], 0.44, [-0.88, -2.18], [0.88, 2.15], 0.92, coat, METAL);
    m.frustum([-0.82, -1.42], [0.82, 0.92], 0.92, [-0.68, -0.96], [0.68, 0.32], 1.44, TINT, GLASS);
    m.slab([-0.68, 1.42, -0.96], [0.68, 1.48, 0.32], coat, METAL);
    car_lights(m, 0.88, 2.22, -2.24, 0.64);
}

/// Alaskan 4WD station wagon / SUV, nose along +Z.
fn parked_suv(m: &mut Making<'_>, coat: Color) {
    car_wheels(m, 0.92, [-1.42, 1.42], 0.38);
    m.slab([-0.94, 0.34, -2.36], [0.94, 0.54, 2.36], DARK_METAL, WOOL);
    m.frustum([-0.95, -2.32], [0.95, 2.32], 0.50, [-0.91, -2.24], [0.91, 2.20], 1.06, coat, METAL);
    m.frustum([-0.86, -2.08], [0.86, 0.96], 1.06, [-0.74, -1.86], [0.74, 0.42], 1.68, TINT, GLASS);
    m.slab([-0.74, 1.66, -1.86], [0.74, 1.73, 0.42], coat, METAL);
    for side in [-0.62, 0.62f32] {
        m.stick([side, 1.77, -1.72], [side, 1.77, 0.25], [0.025, 0.025], DARK_METAL, METAL);
    }
    car_lights(m, 0.92, 2.28, -2.30, 0.74);
}

/// Ordinary Alaskan pickup truck, nose along +Z.
fn parked_pickup(m: &mut Making<'_>, coat: Color) {
    car_wheels(m, 0.95, [-1.58, 1.56], 0.40);
    m.slab([-0.96, 0.38, -2.62], [0.96, 0.58, 2.58], DARK_METAL, WOOL);
    m.frustum([-0.97, -2.58], [0.97, 2.54], 0.54, [-0.94, -2.52], [0.94, 2.44], 1.14, coat, METAL);
    m.slab([-0.82, 1.06, -2.42], [0.82, 1.16, -0.40], DARK_METAL, WOOL);
    m.frustum([-0.88, -0.32], [0.88, 1.16], 1.14, [-0.78, -0.22], [0.78, 0.66], 1.82, TINT, GLASS);
    m.slab([-0.78, 1.80, -0.22], [0.78, 1.88, 0.66], coat, METAL);
    car_lights(m, 0.95, 2.50, -2.56, 0.80);
}

const PARKED_MODELS: [&str; 4] = ["parked_sedan_a", "parked_sedan_b", "parked_suv", "parked_pickup"];

fn is_urban_road(kind: Kind) -> bool {
    matches!(kind, Kind::Primary | Kind::Secondary | Kind::Tertiary | Kind::Street)
}

fn is_arterial(kind: Kind) -> bool {
    matches!(kind, Kind::Trunk | Kind::Primary | Kind::Secondary)
}

/// Sidewalk + curb offset from road centre to behind the curb, where poles and signs stand.
pub fn pole_offset(kind: Kind, half_width: f64) -> f64 {
    match kind {
        Kind::Street => half_width + 0.25,
        _ => half_width + 1.55,
    }
}

/// Lightweight per-chunk road index built once when Alaska loads (only u32 IDs; ~50 KB for 22 km2).
#[derive(Default)]
struct ChunkSeed {
    houses: Vec<u32>,
    nodes: Vec<u32>,
    ways: Vec<u32>,
}

/// One streamed 240 m × 240 m square of street furniture and street-light glows.
pub struct DistrictChunk {
    pub center: V3,
    pub radius: f64,
    /// Sorted tallest/largest first so instance-budget caps keep signals, lights, and cars over small signs.
    pub standing: Vec<Standing>,
    pub lamps: Vec<Lamp>,
    pub walks: Vec<[[f64;2];2]>,
}

/// Streams street-level neighbourhood furniture in 240 m pieces around the eye, dropping distant chunks so
/// Apple TV holds its frame rate and memory ceiling across the Inner Anchorage Bowl.
pub struct District {
    origin: V3,
    seeds: std::sync::Arc<HashMap<(i32, i32), ChunkSeed>>,
    chunks: HashMap<(i32, i32), DistrictChunk>,
    settled: Option<V3>,
    ready: Option<V3>,
}

pub(super) fn furnished(b: &guns_world::towns::Building) -> bool {
    if b.build!=Build::House || b.height<5.5 || !(5.5..=32.).contains(&b.length) || b.width>24. { return false; }
    let at=b.at.map(f64::from);
    Zone::new(-38_500.,-35_500.,-26_500.,-23_500.).holds(at) || in_neighbourhood(at)
}

struct Entrance {
    pos: V3,
    heading: f64,
    path: Option<[[f64;2];2]>,
}

fn entrance(b: &guns_world::towns::Building, ground: &Ground, built: &Built, base: (f64,f64,bool)) -> Option<Entrance> {
    let roads=&built.roads;
    let towns=&built.towns;
    let [x,z]=b.at.map(f64::from);
    let (floor,_,reverse)=base;
    let heading=f64::from(b.heading)+if reverse {FRAC_PI_2} else {-FRAC_PI_2};
    let (s,c)=heading.sin_cos();
    // The GPU truncates the wall to sixteenths before counting whole bays.
    let length=(b.length*16.).floor()/16.;
    let count=(length/3.2+0.5).floor();
    let along=f64::from(((count*0.5).floor()+0.5)*length/count-0.5*length);
    let front=f64::from((b.width*16.).floor()/32.);
    let point=|u:f64,v:f64| [x+c*(along+u)+s*(front+v),z-s*(along+u)+c*(front+v)];
    let at=point(0.,1.);
    if roads.near(at,12.).into_iter().any(|w| {
        let way=&roads.ways[w];
        !way.tunnel && roads.away(w,at)<=way.width*0.5+1.6
    }) { return None; }
    // Leave driveways, adjoining wings and cut banks clear. The landing
    // can sit above an exposed foundation, but never hang in the air.
    let clear=|u,v| {
        let p=point(u,v);
        let grade=ground.height(p[0],p[1])-floor;
        (-0.55..0.45).contains(&grade) && towns.over(p,0.22).all(|other|std::ptr::eq(other,b))
    };
    if ![-1.,0.,1.].into_iter().all(|u|clear(u,0.28) && clear(u,1.3) && clear(u,1.88)) {return None;}
    let start=point(0.,1.85);
    let path=super::porches::walk(built,ground,start,[s,c]).map(|end|[start,end]);
    Some(Entrance{pos:v3(at[0],floor,at[1]),heading,path})
}

/// Tree squares can stream before the street furniture or across a chunk boundary.
pub(super) fn planting_path(b: &guns_world::towns::Building, ground: &Ground, built: &Built) -> Option<[[f64;2];2]> {
    if !furnished(b) { return None; }
    entrance(b,ground,built,b.house_base(|x,z|ground.height(x,z)))?.path
}

impl District {
    /// Build only the lightweight `(chunk -> node/way IDs)` index. No 3D furniture is generated until the eye
    /// enters low altitude inside a furnished Anchorage neighbourhood.
    pub fn new(ground: &Ground, built: Option<&Built>, origin: V3) -> District {
        let mut seeds: HashMap<(i32, i32), ChunkSeed> = HashMap::new();
        if *ground.map() == maps::ALASKA
            && let Some(built) = built
        {
            // Index by the house centre once, not by iterating the town on each camera cut.
            // Rabbit Creek streams entrances without importing the downtown road furniture.
            for (i,b) in built.towns.buildings.iter().enumerate() {
                if furnished(b) {
                    let at=b.at.map(f64::from);
                    seeds.entry(chunk_of(at)).or_default().houses.push(i as u32);
                }
            }
            let roads = &*built.roads;
            for (n, node) in roads.nodes.iter().enumerate() {
                if !in_neighbourhood(node.at) || roads.at(n).len() < 3 {
                    continue;
                }
                let urban = roads
                    .at(n)
                    .iter()
                    .filter(|w| {
                        let way = &roads.ways[**w as usize];
                        !way.tunnel && !way.bridge && is_urban_road(way.kind)
                    })
                    .count();
                if urban < 2 {
                    continue;
                }
                // Register intersection in its own chunk and immediate neighbours (signs sit ~6-12 m from the node).
                let (ci, cj) = chunk_of(node.at);
                for dj in -1..=1 {
                    for di in -1..=1 {
                        let key = (ci + di, cj + dj);
                        if chunk_overlaps_zones(key) {
                            seeds.entry(key).or_default().nodes.push(n as u32);
                        }
                    }
                }
            }
            for (w, way) in roads.ways.iter().enumerate() {
                if way.tunnel || way.bridge || !is_urban_road(way.kind) || way.length < 24.0 {
                    continue;
                }
                let line = roads.line(w);
                let (mut lo_e, mut hi_e) = (f64::MAX, f64::MIN);
                let (mut lo_n, mut hi_n) = (f64::MAX, f64::MIN);
                for p in line {
                    let (e, n) = (f64::from(p[0]), f64::from(p[1]));
                    lo_e = lo_e.min(e);
                    hi_e = hi_e.max(e);
                    lo_n = lo_n.min(n);
                    hi_n = hi_n.max(n);
                }
                let margin = way.width * 0.5 + 4.0;
                let (i0, j0) = chunk_of([lo_e - margin, lo_n - margin]);
                let (i1, j1) = chunk_of([hi_e + margin, hi_n + margin]);
                for cj in j0..=j1 {
                    for ci in i0..=i1 {
                        let key = (ci, cj);
                        if chunk_overlaps_zones(key) {
                            seeds.entry(key).or_default().ways.push(w as u32);
                        }
                    }
                }
            }
        }
        District { origin, seeds: seeds.into(), chunks: HashMap::new(), settled: None, ready: None }
    }

    /// Both views use the same immutable town index. Only resident streets differ.
    pub(super) fn another(&self) -> Self {
        Self { origin: self.origin, seeds: self.seeds.clone(), chunks: HashMap::new(), settled: None, ready: None }
    }

    /// Stream chunks near `eye` (and pre-warm around `next`), evicting distant chunks and clearing all chunks
    /// when flying high above the street-detail ceiling.
    #[allow(clippy::too_many_arguments)]
    pub fn tend(&mut self, eye: V3, next: Option<(V3, usize)>, above_ground: f64, budget: &Budget, kit: &Kit, ground: &Ground, built: Option<&Built>) {
        let Some(built) = built else { return };
        if self.seeds.is_empty() {
            return;
        }
        let ceiling = budget.street_ceiling as f64;
        if above_ground > ceiling && next.is_none() {
            if !self.chunks.is_empty() {
                self.chunks.clear();
                (self.settled, self.ready) = (None, None);
            }
            return;
        }
        let sight = budget.street_sight as f64;
        let reach = sight + CHUNK * 0.5;
        let still = |at: Option<V3>, now: V3| at.is_some_and(|at| (at - now).flat().length() < CHUNK * 0.25);
        let here = above_ground > ceiling || still(self.settled, eye);
        let there = next.is_none_or(|(at, _)| still(self.ready, at));
        if here && there {
            return;
        }
        // Evict chunks far from both current eye and foretold cut target.
        let keep_reach = reach + CHUNK * 1.5;
        self.chunks.retain(|&(i, j), _| {
            let near_eye = above_ground <= ceiling && chunk_away(eye, i, j) < keep_reach;
            let near_next = next.is_some_and(|(at, _)| chunk_away(at, i, j) < keep_reach);
            near_eye || near_next
        });
        if !here {
            self.settled = None;
            let wanted = self.missing(eye, reach);
            // On a teleport / first frame where the chunk under the eye is missing, fill the immediate view at once;
            // while driving smoothly, stream at most `budget.street_chunks` per frame so frame time stays flat.
            let now = if wanted.first().is_some_and(|w| w.0 < sight - CHUNK) {
                wanted.iter().take_while(|w| w.0 < sight).count().max(1)
            } else {
                wanted.len().min(budget.street_chunks)
            };
            for &(_, i, j) in &wanted[..now] {
                if let Some(chunk) = self.build_chunk((i, j), kit, ground, built) {
                    self.chunks.insert((i, j), chunk);
                }
            }
            if now == wanted.len() {
                self.settled = Some(eye);
            }
        }
        if let Some((at, most)) = next.filter(|_| !there) {
            self.ready = None;
            let wanted = self.missing(at, reach);
            let now = wanted.len().min(most.min(budget.street_chunks).max(1));
            for &(_, i, j) in &wanted[..now] {
                if let Some(chunk) = self.build_chunk((i, j), kit, ground, built) {
                    self.chunks.insert((i, j), chunk);
                }
            }
            if now == wanted.len() {
                self.ready = Some(at);
            }
        }
    }

    fn missing(&self, eye: V3, reach: f64) -> Vec<(f64, i32, i32)> {
        let span = |v: f64| ((v - reach) / CHUNK).floor() as i32..=((v + reach) / CHUNK).floor() as i32;
        let mut wanted: Vec<(f64, i32, i32)> = span(eye.z)
            .flat_map(|j| span(eye.x).map(move |i| (chunk_away(eye, i, j), i, j)))
            .filter(|&(d, i, j)| d < reach && self.seeds.contains_key(&(i, j)) && !self.chunks.contains_key(&(i, j)))
            .collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        wanted
    }

    pub fn chunks(&self) -> impl Iterator<Item = &DistrictChunk> {
        self.chunks.values()
    }

    /// `(loaded_chunks, loaded_items, loaded_lamps)` for diagnostics and tests.
    pub fn stats(&self) -> (usize, usize, usize) {
        let items = self.chunks.values().map(|c| c.standing.len()).sum();
        let lamps = self.chunks.values().map(|c| c.lamps.len()).sum();
        (self.chunks.len(), items, lamps)
    }

    /// Total indexed chunks across all furnished zones.
    #[cfg(test)]
    pub fn indexed_chunks(&self) -> usize {
        self.seeds.len()
    }

    /// Build one 240 m × 240 m chunk deterministically from its indexed nodes and ways.
    /// Entrances belong to the house centre. Freestanding props belong to their own position.
    fn build_chunk(&self, key: (i32, i32), kit: &Kit, ground: &Ground, built: &Built) -> Option<DistrictChunk> {
        let seed = self.seeds.get(&key)?;
        let (roads, towns) = (&*built.roads, &*built.towns);
        let mut standing: Vec<Standing> = Vec::new();
        let mut lamps: Vec<Lamp> = Vec::new();
        let mut walks = Vec::new();
        let mut placed_lights: Vec<[f64; 2]> = Vec::new();
        let mut placed_hydrants: Vec<[f64; 2]> = Vec::new();
        let mut placed_poles: Vec<[f64; 2]> = Vec::new();
        let mut placed_cars: Vec<[f64; 2]> = Vec::new();

        let origin = self.origin;
        let mut add = |name: &str, at: [f64; 2], heading: f64| {
            if chunk_of(at) != key {
                return;
            }
            let Ok(item) = kit.find(name) else { return };
            let r = kit.items[item].spread() as f64 * 0.7;
            let low = [(0.0, 0.0), (r, r), (-r, r), (r, -r), (-r, -r)]
                .iter()
                .map(|(e, n)| ground.height(at[0] + e, at[1] + n))
                .fold(f64::MAX, f64::min);
            let pos = v3(at[0], low, at[1]);
            let placed = Placed {
                at: (pos - origin).to_f32(),
                scale: 1.0,
                turn: turned(heading),
                tint: [103, 109, 66, ALWAYS],
                tall: kit.items[item].height(),
                origin: ORIGIN_INDEX,
            };
            standing.push(Standing { item, at: pos, heading, placed });
        };

        let clear_of_buildings = |at: [f64; 2], margin: f64| towns.over(at, margin).next().is_none();
        let clear_of_roads = |at: [f64; 2], skip_way: Option<usize>, pad: f64| {
            roads.near(at, 12.0).into_iter().all(|w| {
                let way = &roads.ways[w];
                Some(w) == skip_way || way.tunnel || roads.away(w, at) > way.width * 0.5 + pad
            })
        };
        let far_from = |list: &[[f64; 2]], at: [f64; 2], min_d: f64| {
            let m2 = min_d * min_d;
            list.iter().all(|q| (q[0] - at[0]).powi(2) + (q[1] - at[1]).powi(2) > m2)
        };

        // 1. Intersections touching this chunk.
        for &n_u32 in &seed.nodes {
            let n = n_u32 as usize;
            let touching: Vec<usize> = roads
                .at(n)
                .iter()
                .map(|w| *w as usize)
                .filter(|w| {
                    let way = &roads.ways[*w];
                    !way.tunnel && !way.bridge && way.kind != Kind::Rail && way.kind != Kind::Taxiway && way.kind != Kind::Track
                })
                .collect();
            if touching.len() < 3 {
                continue;
            }
            let urban: Vec<usize> = touching.iter().copied().filter(|w| is_urban_road(roads.ways[*w].kind)).collect();
            if urban.len() < 2 {
                continue;
            }
            let widest = urban.iter().map(|w| roads.ways[*w].width).fold(0.0f64, f64::max);
            let has_major = urban.iter().any(|w| matches!(roads.ways[*w].kind, Kind::Primary | Kind::Secondary | Kind::Tertiary));
            let arterials = urban.iter().filter(|w| is_arterial(roads.ways[**w].kind)).count();

            let mut blades_done = false;
            let mut hydrant_done = false;
            let mut signals_done = 0usize;

            for &w in &urban {
                let way = &roads.ways[w];
                if way.length < 18.0 {
                    continue;
                }
                let from_here = way.from == n;
                let sample_d = (widest * 0.5 + 3.2).min(way.length * 0.45);
                let along = if from_here { sample_d } else { way.length - sample_d };
                let (pt, hdg) = roads.along(w, along);
                let away_hdg = if from_here { hdg } else { hdg + PI };
                let (s, c) = away_hdg.sin_cos();
                let right_of_away = [c, -s];
                let left_of_away = [-c, s];
                let off = pole_offset(way.kind, way.width * 0.5);
                let approach_curb = [pt[0] + left_of_away[0] * off, pt[1] + left_of_away[1] * off];

                let approaching = !way.one_way || !from_here;
                let needs_stop = approaching
                    && ((way.kind == Kind::Street && has_major)
                        || (way.kind == Kind::Street && urban.len() >= 4 && !has_major && w.is_multiple_of(2)));
                if needs_stop && clear_of_buildings(approach_curb, 0.9) && clear_of_roads(approach_curb, Some(w), 0.1) {
                    add("stop_sign", approach_curb, away_hdg);
                }

                if approaching && arterials >= 2 && urban.len() >= 3 && is_arterial(way.kind) && signals_done < 2 {
                    let sig_pos = [pt[0] + left_of_away[0] * (off + 0.35), pt[1] + left_of_away[1] * (off + 0.35)];
                    if clear_of_buildings(sig_pos, 1.2) && clear_of_roads(sig_pos, Some(w), 0.2) {
                        add("signal_pole", sig_pos, away_hdg + FRAC_PI_2);
                        signals_done += 1;
                    }
                }

                if !blades_done {
                    let blade_pos = [pt[0] + right_of_away[0] * (off + 0.2), pt[1] + right_of_away[1] * (off + 0.2)];
                    if clear_of_buildings(blade_pos, 0.8) && clear_of_roads(blade_pos, Some(w), 0.1) {
                        add("street_blades", blade_pos, away_hdg);
                        blades_done = true;
                    }
                }

                if !hydrant_done && far_from(&placed_hydrants, pt, 105.0) {
                    let hyd_d = (widest * 0.5 + 6.5).min(way.length * 0.45);
                    let h_along = if from_here { hyd_d } else { way.length - hyd_d };
                    let (hpt, _) = roads.along(w, h_along);
                    let hyd_pos = [hpt[0] + right_of_away[0] * (off + 0.15), hpt[1] + right_of_away[1] * (off + 0.15)];
                    if clear_of_buildings(hyd_pos, 0.8) && clear_of_roads(hyd_pos, Some(w), 0.1) {
                        add("hydrant", hyd_pos, away_hdg - FRAC_PI_2);
                        placed_hydrants.push(hyd_pos);
                        hydrant_done = true;
                    }
                }
            }
        }

        // 2. Roadside furniture along ways passing through this chunk.
        let warm_glow: [f32; 3] = [1.0, 0.88, 0.68];
        for &w_u32 in &seed.ways {
            let w = w_u32 as usize;
            let way = &roads.ways[w];
            let (mid, _) = roads.along(w, way.length * 0.5);
            let half = way.width * 0.5;
            let off = pole_offset(way.kind, half);
            let end_pad = |node: usize| if roads.at(node).len() > 2 { 11.5 } else { 4.0 };
            let start = end_pad(way.from);
            let stop = way.length - end_pad(way.to);
            if stop <= start + 4.0 {
                continue;
            }

            let in_core = DOWNTOWN_CORE.holds(mid);
            let light_step = if in_core { 36.0 } else if way.kind == Kind::Street { 52.0 } else { 44.0 };
            let light_count = ((stop - start) / light_step).floor() as usize + 1;
            for i in 0..light_count {
                let along = start + (i as f64 + 0.5) * (stop - start) / light_count as f64;
                let (pt, hdg) = roads.along(w, along);
                if !in_neighbourhood(pt) || !far_from(&placed_lights, pt, 34.0) {
                    continue;
                }
                let side = if (w + i).is_multiple_of(2) { 1.0 } else { -1.0 };
                let (s, c) = hdg.sin_cos();
                let pos = [pt[0] + c * off * side, pt[1] - s * off * side];
                if chunk_of(pos) != key || !clear_of_buildings(pos, 1.0) || !clear_of_roads(pos, Some(w), 0.05) {
                    continue;
                }
                let face_in = hdg - side * FRAC_PI_2;
                add("street_light", pos, face_in);
                placed_lights.push(pos);
                let (fs, fc) = face_in.sin_cos();
                let tip = [pos[0] + fs * 2.35, pos[1] + fc * 2.35];
                lamps.push(Lamp {
                    at: v3(tip[0], ground.height(pos[0], pos[1]) + 8.65, tip[1]),
                    radius: 0.22,
                    color: warm_glow.map(|v| v * 0.075),
                });
            }

            if !in_core && matches!(way.kind, Kind::Street | Kind::Tertiary) && way.length > 40.0 {
                let pole_side = if w.is_multiple_of(2) { -1.0 } else { 1.0 };
                let pole_count = ((stop - start) / 48.0).floor() as usize + 1;
                for i in 0..pole_count {
                    let along = start + (i as f64 + 0.35) * (stop - start) / pole_count as f64;
                    let (pt, hdg) = roads.along(w, along);
                    if !in_neighbourhood(pt) || !far_from(&placed_poles, pt, 36.0) {
                        continue;
                    }
                    let (s, c) = hdg.sin_cos();
                    let pos = [pt[0] + c * (off + 0.55) * pole_side, pt[1] - s * (off + 0.55) * pole_side];
                    if chunk_of(pos) != key || !far_from(&placed_lights, pos, 10.0) || !clear_of_buildings(pos, 1.1) || !clear_of_roads(pos, Some(w), 0.15) {
                        continue;
                    }
                    let model = if (w + i).is_multiple_of(3) { "utility_pole_tx" } else { "utility_pole" };
                    add(model, pos, hdg + FRAC_PI_2);
                    placed_poles.push(pos);
                }
            }

            if way.length > 65.0 && chance(hash(w as i32, 11, 801)) < 0.55 {
                let along = (start + 14.0).min(stop - 4.0);
                let (pt, hdg) = roads.along(w, along);
                let (s, c) = hdg.sin_cos();
                let pos = [pt[0] + c * off, pt[1] - s * off];
                if chunk_of(pos) == key && clear_of_buildings(pos, 0.8) && clear_of_roads(pos, Some(w), 0.05) {
                    let sign = if way.kind == Kind::Street { "speed_sign_25" } else { "speed_sign_35" };
                    add(sign, pos, hdg + PI);
                }
            }

            if matches!(way.kind, Kind::Tertiary | Kind::Secondary | Kind::Primary) && way.length > 50.0 && roads.at(way.to).len() > 2 && chance(hash(w as i32, 19, 802)) < 0.65 {
                let along = (stop - 4.0).max(start + 4.0);
                let (pt, hdg) = roads.along(w, along);
                let (s, c) = hdg.sin_cos();
                let pos = [pt[0] + c * off, pt[1] - s * off];
                if chunk_of(pos) == key && clear_of_buildings(pos, 0.8) && clear_of_roads(pos, Some(w), 0.05) {
                    add("ped_sign", pos, hdg + PI);
                }
            }

            if matches!(way.kind, Kind::Tertiary | Kind::Primary) && way.length > 120.0 && chance(hash(w as i32, 23, 803)) < 0.35 {
                let (pt, hdg) = roads.along(w, way.length * 0.5);
                let (s, c) = hdg.sin_cos();
                let pos = [pt[0] + c * (off + 1.15), pt[1] - s * (off + 1.15)];
                if chunk_of(pos) == key && clear_of_buildings(pos, 2.2) && clear_of_roads(pos, Some(w), 0.8) {
                    add("bus_shelter", pos, hdg - FRAC_PI_2);
                }
            }

            if !in_core && way.kind == Kind::Street && way.length > 42.0 {
                let park_side = if w.is_multiple_of(2) { 1.0 } else { -1.0 };
                let slots = ((stop - start) / 26.0).floor() as usize;
                for i in 0..slots {
                    let along = start + 8.0 + i as f64 * 26.0;
                    if along > stop - 8.0 {
                        break;
                    }
                    let (pt, hdg) = roads.along(w, along);
                    if !in_neighbourhood(pt) {
                        continue;
                    }
                    let (s, c) = hdg.sin_cos();
                    let pick = |seed: u32| chance(hash(w as i32, i as i32, 810 + seed));

                    for side in [-1.0f64, 1.0] {
                        if pick(if side > 0.0 { 1 } else { 2 }) < 0.42 {
                            let mpos = [pt[0] + c * (half + 0.25) * side, pt[1] - s * (half + 0.25) * side];
                            if chunk_of(mpos) != key {
                                continue;
                            }
                            let yard = [pt[0] + c * 14.0 * side, pt[1] - s * 14.0 * side];
                            let near_house = towns.near(yard, 12.0).any(|b| b.build == Build::House);
                            if near_house && clear_of_buildings(mpos, 0.5) && clear_of_roads(mpos, Some(w), 0.0) {
                                add("mailbox_post", mpos, hdg - side * FRAC_PI_2);
                            }
                        }
                    }

                    if way.width >= 8.5 && pick(3) < 0.36 && far_from(&placed_cars, pt, 16.0) {
                        let car_off = (half - 2.30).max(1.8);
                        let cpos = [pt[0] + c * car_off * park_side, pt[1] - s * car_off * park_side];
                        if chunk_of(cpos) != key {
                            continue;
                        }
                        let clear_side = roads.near(cpos, 10.0).into_iter().all(|o| o == w || roads.away(o, cpos) > roads.ways[o].width * 0.5 + 3.5);
                        if clear_side && clear_of_buildings(cpos, 1.4) {
                            let model = PARKED_MODELS[(pick(4) * 3.999) as usize];
                            let car_hdg = if park_side > 0.0 { hdg } else { hdg + PI };
                            add(model, cpos, car_hdg);
                            placed_cars.push(cpos);
                        }
                    }
                }
            }
        }

        if !seed.houses.is_empty() {
            let models=super::porches::NAMES.map(|name|kit.find(name).ok());
            let stacks=super::porches::STACKS.map(|name|kit.find(name).ok());
            for &index in &seed.houses {
                let b=&towns.buildings[index as usize];
                let base=b.house_base(|x,z|ground.height(x,z));
                let choice=hash(b.at[0] as i32,b.at[1] as i32,745);
                if b.width>=4. && b.length>=7. && choice&3!=0
                    && let Some(item)=stacks[((choice>>3)&1) as usize]
                {
                    // Match the packed half-metre height used by the building shader.
                    let top=base.0+f64::from((b.height*2.).floor().min(255.))*0.5;
                    let heading=f64::from(b.heading);
                    let (s,c)=heading.sin_cos();
                    let along=f64::from(b.length)*(0.19+0.16*f64::from(choice>>16)/65535.)
                        *if choice&4==0 {-1.} else {1.};
                    let at=v3(f64::from(b.at[0])+s*along,top,f64::from(b.at[1])+c*along);
                    let placed=Placed {at:(at-origin).to_f32(),scale:1.,turn:turned(heading),
                        tint:[103,109,66,ALWAYS],tall:kit.items[item].height(),origin:ORIGIN_INDEX};
                    standing.push(Standing{item,at,heading,placed});
                }
                let Some(Entrance{pos,heading,path})=entrance(b,ground,built,base) else {continue};
                let [x,z]=b.at.map(f64::from);
                let value=hash(x as i32,z as i32,511);
                let Some(item)=models[(value&1) as usize] else {continue};
                let placed=Placed {at:(pos-origin).to_f32(),scale:1.,turn:turned(heading),
                    tint:[103,109,66,ALWAYS],tall:kit.items[item].height(),origin:ORIGIN_INDEX};
                standing.push(Standing{item,at:pos,heading,placed});
                if let Some(segment)=path { walks.push(segment); }
                if value & 4 != 0 {
                    let (s,c)=heading.sin_cos();
                    let (e,n,floor)=(pos.x+0.70*c-0.77*s,pos.z-0.70*s-0.77*c,pos.y);
                    lamps.push(Lamp {at:v3(e,floor+2.07,n),radius:0.097,color:[0.067,0.038,0.016]});
                }
            }
        }

        // Largest/tallest items first so tight Apple TV budgets prioritise poles, signals, shelters, and cars.
        standing.sort_by(|a, b| b.placed.tall.total_cmp(&a.placed.tall));
        let cx = (key.0 as f64 + 0.5) * CHUNK;
        let cz = (key.1 as f64 + 0.5) * CHUNK;
        let cy = ground.height(cx, cz) + 4.0;
        let radius = (CHUNK * core::f64::consts::FRAC_1_SQRT_2) + 25.0;
        Some(DistrictChunk { center: v3(cx, cy, cz), radius, standing, lamps, walks })
    }
}

fn chunk_overlaps_zones((i, j): (i32, i32)) -> bool {
    let (x0, x1) = (i as f64 * CHUNK, (i + 1) as f64 * CHUNK);
    let (z0, z1) = (j as f64 * CHUNK, (j + 1) as f64 * CHUNK);
    ZONES.iter().any(|z| x1 >= z.west && x0 <= z.east && z1 >= z.south && z0 <= z.north)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::{MAC, TV};
    use guns_world::{Pack, base, roads::Roads, towns::Towns};

    fn load_alaska() -> (Ground, Kit, Built) {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let world = read("world/alaska.gwp");
        let pack = Pack::open(&world).unwrap();
        let ground = Ground::read(&pack).unwrap();
        let kit = Kit::read(&read("scenery/scenery.gws"), false).unwrap();
        let built = Built::new(
            Roads::read(&read("world/alaska.gwr")).unwrap(),
            Towns::read(&read("world/alaska.gwt")).unwrap(),
        );
        (ground, kit, built)
    }

    #[test]
    fn porch_models_and_rabbit_creek_lots() {
        let (ground,kit,built)=load_alaska();
        let origin=v3(base::MIDDLE[0],0.,base::MIDDLE[1]);
        let district=District::new(&ground,Some(&built),origin);
        let ids=super::super::porches::NAMES.map(|name|kit.find(name).unwrap());
        for id in ids {
            let spans=kit.items[id].spans;
            assert!(spans[0].1<=3000 && spans[1].1<=240 && spans[1]==spans[2]);
        }
        let mut seen=std::collections::HashSet::new();
        let stacks=super::super::porches::STACKS.map(|name|kit.find(name).unwrap());
        let mut counts=[0;2];
        let mut paths=0;
        let mut masks=std::collections::HashMap::new();
        for &key in district.seeds.keys().filter(|k| k.1 < -90) {
            let chunk=district.build_chunk(key,&kit,&ground,&built).unwrap();
            for stack in chunk.standing.iter().filter(|p|stacks.contains(&p.item)) {
                counts[usize::from(stack.item==stacks[1])]+=1;
                let model=&kit.items[stack.item];
                assert!(model.low[1]< -0.5 && model.high[1]>1. && model.spans[1].1<=96);
                assert!(built.towns.near([stack.at.x,stack.at.z],24.).any(|b| {
                    if !furnished(b) {return false;}
                    let (s,c)=f64::from(b.heading).sin_cos();
                    let x=stack.at.x-f64::from(b.at[0]);
                    let z=stack.at.z-f64::from(b.at[1]);
                    let (floor,_,_)=b.house_base(|x,z|ground.height(x,z));
                    (x*c-z*s).abs()<0.001 && (x*s+z*c).abs()+0.45<0.5*f64::from(b.length)
                        && (stack.at.y-floor-0.5*f64::from((b.height*2.).floor())).abs()<0.001
                }),"detached roof stack {:?}",stack.at);
            }
            for [from,to] in chunk.walks {
                use super::super::{clear::Clear, plants::SQUARE};
                for i in 0..=10 {
                    let p=[0,1].map(|k|from[k]+(to[k]-from[k])*i as f64/10.);
                    let corner=p.map(|x|(x/SQUARE).floor()*SQUARE);
                    assert!(!masks.entry(corner.map(|x|x as i32)).or_insert_with(||Clear::new(corner,&built,&ground)).is(p),"tree allowed on walk at {p:?}");
                }
                let aligned=chunk.standing.iter().filter(|p| ids.contains(&p.item)).any(|p|{
                    let (s,c)=p.heading.sin_cos();
                    (from[0]-p.at.x-0.85*s).abs()<0.001 && (from[1]-p.at.z-0.85*c).abs()<0.001
                        && (to[0]-from[0])*s+(to[1]-from[1])*c>0.
                });
                assert!(aligned);
                assert!(built.roads.near(to,15.).into_iter().any(|w| {
                    let way=&built.roads.ways[w];
                    !way.bridge && !way.tunnel && matches!(way.kind,Kind::Street|Kind::Service|Kind::Tertiary)
                        && (built.roads.away(w,to)-way.width*0.5).abs()<0.02
                }), "path misses the verge: {from:?} {to:?}");
                paths+=1;
            }
            for entry in chunk.standing.iter().filter(|p|ids.contains(&p.item)) {
                let p=[entry.at.x,entry.at.z];
                assert!(seen.insert(p.map(f64::to_bits)));
                assert!(built.roads.near(p,12.).into_iter().all(|w|built.roads.ways[w].tunnel ||
                    built.roads.away(w,p)>built.roads.ways[w].width*0.5+1.6));
                assert!((entry.at.y-ground.height(p[0],p[1])).abs()<0.65);
            }
        }
        println!("Rabbit Creek entrances: {}",seen.len());
        println!("Ridge stacks: {counts:?}");
        assert!(counts.iter().all(|n|*n>0));
        println!("Connected paths: {paths}");
        assert!(paths>=3 && paths<=seen.len());
    }

    #[test]
    fn district_streams_in_pieces_and_evicts_far_chunks() {
        let (ground, kit, built) = load_alaska();
        let origin = v3(base::MIDDLE[0], 0.0, base::MIDDLE[1]);
        let mut district = District::new(&ground, Some(&built), origin);
        assert!(district.indexed_chunks() > 300, "Inner Anchorage Bowl has >300 240 m chunks");
        assert_eq!(district.stats(), (0, 0, 0), "nothing built at map load");

        // Start in Government Hill on TV budget: loads only local neighbourhood chunks, not the whole city.
        let home = v3(-37_888.0, ground.height(-37_888.0, -8_894.0) + 1.8, -8_894.0);
        district.tend(home, None, 1.8, &TV, &kit, &ground, Some(&built));
        let (chunks_start, items_start, lamps_start) = district.stats();
        assert!(chunks_start > 4 && chunks_start < 32, "local chunks only: {chunks_start}");
        assert!(items_start > 80 && lamps_start > 15, "Government Hill furnished: {items_start} items, {lamps_start} lamps");

        // Drive smoothly east into Mountain View (150 m steps): TV streams at most 1-2 chunks per step and evicts old ones.
        let mut peak_chunks = chunks_start;
        for step in 1..=20 {
            let x = -37_888.0 + step as f64 * 140.0;
            let z = -9_100.0;
            let eye = v3(x, ground.height(x, z) + 1.8, z);
            district.tend(eye, None, 1.8, &TV, &kit, &ground, Some(&built));
            peak_chunks = peak_chunks.max(district.stats().0);
        }
        assert!(peak_chunks < 45, "Apple TV resident chunks stayed bounded: peak {peak_chunks}");

        // Teleport to Downtown: old Mountain View chunks are evicted immediately.
        let downtown = v3(-39_445.0, ground.height(-39_445.0, -9_970.0) + 1.8, -9_970.0);
        district.tend(downtown, None, 1.8, &TV, &kit, &ground, Some(&built));
        assert!(district.stats().0 < 36, "evicted far chunks after jump: {}", district.stats().0);
        assert!(district.stats().1 > 100, "Downtown populated");
    }

    #[test]
    fn district_is_idle_outside_anchorage_and_at_altitude() {
        let (ground, kit, built) = load_alaska();
        let origin = v3(base::MIDDLE[0], 0.0, base::MIDDLE[1]);
        let mut district = District::new(&ground, Some(&built), origin);

        // Flying high over Anchorage (1,000 m AGL): zero chunks loaded.
        let high = v3(-38_000.0, 1_050.0, -9_000.0);
        district.tend(high, None, 1_000.0, &MAC, &kit, &ground, Some(&built));
        assert_eq!(district.stats(), (0, 0, 0));

        // Low over Palmer (far outside Inner Anchorage Bowl): zero chunks loaded.
        let palmer = v3(3_200.0, 80.0, 31_500.0);
        district.tend(palmer, None, 5.0, &MAC, &kit, &ground, Some(&built));
        assert_eq!(district.stats(), (0, 0, 0));

        // Load low in Government Hill, then climb above ceiling: chunks evict cleanly.
        let low = v3(-37_888.0, 40.0, -8_894.0);
        district.tend(low, None, 2.0, &TV, &kit, &ground, Some(&built));
        assert!(district.stats().0 > 0);
        district.tend(high, None, 1_000.0, &TV, &kit, &ground, Some(&built));
        assert_eq!(district.stats(), (0, 0, 0));
    }

    #[test]
    fn district_chunk_build_is_fast_and_deterministic() {
        let (ground, kit, built) = load_alaska();
        let origin = v3(base::MIDDLE[0], 0.0, base::MIDDLE[1]);
        let t_idx = std::time::Instant::now();
        let mut district = District::new(&ground, Some(&built), origin);
        let idx_ms = t_idx.elapsed().as_secs_f64() * 1e3;
        let key = chunk_of([-37_888.0, -8_894.0]);
        let a = district.build_chunk(key, &kit, &ground, &built).unwrap();
        let b = district.build_chunk(key, &kit, &ground, &built).unwrap();
        assert_eq!(a.standing.len(), b.standing.len());
        assert_eq!(a.lamps.len(), b.lamps.len());
        for (x, y) in a.standing.iter().zip(&b.standing) {
            assert_eq!(x.item, y.item);
            assert_eq!(x.at, y.at);
        }
        // Measure single-chunk build times across all 4 districts (Government Hill, Mountain View, Downtown, Fairview).
        let samples = [
            ("Government Hill", [-37_910.0, -8_822.0]),
            ("Mountain View", [-35_810.0, -9_390.0]),
            ("Downtown", [-39_445.0, -9_970.0]),
            ("Fairview", [-37_045.0, -11_212.0]),
        ];
        let mut worst_chunk_ms = 0.0f64;
        for (label, at) in samples {
            let k = chunk_of(at);
            let t0 = std::time::Instant::now();
            let c = district.build_chunk(k, &kit, &ground, &built).unwrap();
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            worst_chunk_ms = worst_chunk_ms.max(ms);
            println!("chunk {label:16} {k:?}: {:3} items, {:2} lamps in {ms:.2} ms", c.standing.len(), c.lamps.len());
        }
        // Measure TV vs MAC resident footprint at Downtown (densest area).
        for (tag, b) in [("TV ", &TV), ("MAC", &MAC)] {
            district.chunks.clear();
            (district.settled, district.ready) = (None, None);
            let eye = v3(-39_445.0, ground.height(-39_445.0, -9_970.0) + 1.75, -9_970.0);
            let t0 = std::time::Instant::now();
            district.tend(eye, None, 1.75, b, &kit, &ground, Some(&built));
            let tend_ms = t0.elapsed().as_secs_f64() * 1e3;
            let (chunks, items, lamps) = district.stats();
            println!("{tag} at Downtown: {chunks:2} chunks, {items:4} items, {lamps:3} lamps (initial tend {tend_ms:.2} ms; index {idx_ms:.2} ms for {} chunks, worst single chunk {worst_chunk_ms:.2} ms)", district.indexed_chunks());
        }
    }
}
