//! Elmendorf at walking pace: the tower, tall lamps, signs, the small things that stand about aircraft, and the blue
//! lights along the taxiways. Where they go is in guns_world::base; what they are made of is here.

use core::f64::consts::PI;

use guns_core::{JetKind, V3, v3};
use guns_world::base::{HOLDS, MASTS, MIDDLE, PARKED, REACH, TOWER};
use guns_world::roads::Kind;
use guns_world::{Ground, maps};

use super::LandError;
use super::clear::Built;
use super::company::{Color, GLASS, METAL, Making, WOOL};
use super::kit::Kit;
use super::made::holds;
use super::places::{Lamp, Places};

const PALE: Color = [0.52, 0.50, 0.45];
const GREY: Color = [0.30, 0.31, 0.32];
const DARK: Color = [0.035, 0.035, 0.038];
const WHITE: Color = [0.78, 0.78, 0.75];
const RED: Color = [0.46, 0.022, 0.018];
const YELLOW: Color = [0.66, 0.42, 0.03];
const ORANGE: Color = [0.72, 0.17, 0.02];
const TINT: Color = [0.020, 0.040, 0.042];

type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));
pub const MODELS: [Maker<'static>; 7] = [
    ("ramp mast", &mast),
    ("field tower", &tower),
    ("hold sign", &sign),
    ("line kit", &line_kit),
    ("light cart", &light_cart),
    ("heavy gear", &heavy_gear),
    ("liner gear", &liner_gear),
];

impl Making<'_> {
    /// Six sides, from one corner to the other.
    pub(super) fn slab(&mut self, low: [f32; 3], high: [f32; 3], color: Color, made_of: i8) {
        self.frustum([low[0], low[2]], [high[0], high[2]], low[1], [low[0], low[2]], [high[0], high[2]], high[1], color, made_of);
    }

    /// The same with a top of another size.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frustum(&mut self, a: [f32; 2], b: [f32; 2], foot: f32, c: [f32; 2], d: [f32; 2], top: f32, color: Color, made_of: i8) {
        let low = [[a[0], foot, a[1]], [b[0], foot, a[1]], [b[0], foot, b[1]], [a[0], foot, b[1]]];
        let high = [[c[0], top, c[1]], [d[0], top, c[1]], [d[0], top, d[1]], [c[0], top, d[1]]];
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.sheet([low[i], low[j], high[j], high[i]], color, made_of);
        }
        self.sheet(high, color, made_of);
    }
}

fn mast(m: &mut Making<'_>) {
    const TURN: f32 = core::f32::consts::FRAC_PI_3;
    m.stick([0.0, 0.0, 0.0], [0.0, 25.0, 0.0], [0.28, 0.14], GREY, METAL);
    for i in 0..6 {
        let (s, c) = (i as f32 * TURN).sin_cos();
        let (t, d) = ((i + 1) as f32 * TURN).sin_cos();
        m.stick([1.3 * s, 24.6, 1.3 * c], [1.3 * t, 24.6, 1.3 * d], [0.06, 0.06], GREY, METAL);
        m.slab([1.3 * s - 0.35, 24.1, 1.3 * c - 0.35], [1.3 * s + 0.35, 24.6, 1.3 * c + 0.35], WHITE, METAL);
    }
}

/// A shaft of pale concrete with a stair window up it, and a glass room with leaning sides on top.
fn tower(m: &mut Making<'_>) {
    m.slab([-4.6, 0.0, -4.6], [4.6, 31.0, 4.6], PALE, WOOL);
    m.slab([-0.8, 3.0, -4.7], [0.8, 29.0, -4.5], TINT, GLASS);
    m.slab([-0.8, 3.0, 4.5], [0.8, 29.0, 4.7], TINT, GLASS);
    m.frustum([-4.6, -4.6], [4.6, 4.6], 31.0, [-6.4, -6.4], [6.4, 6.4], 32.6, PALE, WOOL);
    m.slab([-6.4, 32.6, -6.4], [6.4, 34.2, 6.4], PALE, WOOL);
    // A gallery and its rail.
    m.slab([-7.2, 34.2, -7.2], [7.2, 34.5, 7.2], GREY, WOOL);
    let ring = [[-7.1, -7.1], [7.1, -7.1], [7.1, 7.1], [-7.1, 7.1f32]];
    for i in 0..4 {
        let (a, b) = (ring[i], ring[(i + 1) % 4]);
        m.stick([a[0], 35.5, a[1]], [b[0], 35.5, b[1]], [0.05, 0.05], WHITE, METAL);
        for k in 0..5 {
            let t = k as f32 / 5.0;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            m.stick([p[0], 34.5, p[1]], [p[0], 35.5, p[1]], [0.04, 0.04], WHITE, METAL);
        }
    }
    m.frustum([-4.9, -4.9], [4.9, 4.9], 34.5, [-6.0, -6.0], [6.0, 6.0], 38.0, TINT, GLASS);
    for i in 0..4 {
        for k in -2..=2 {
            let t = k as f32 * 0.48;
            let turn = |x: f32, y: f32, z: f32| [[x, y, z], [z, y, -x], [-x, y, -z], [-z, y, x]][i];
            m.stick(turn(t * 4.95, 34.5, 4.95), turn(t * 6.05, 38.0, 6.05), [0.09, 0.09], WHITE, WOOL);
        }
    }
    m.slab([-6.6, 38.0, -6.6], [6.6, 38.8, 6.6], WHITE, WOOL);
    for (x, z, tall) in [(-3.0, -2.0, 6.5), (2.5, 3.0, 4.0), (3.2, -3.4, 5.0f32)] {
        m.stick([x, 38.8, z], [x, 38.8 + tall, z], [0.06, 0.03], RED, METAL);
    }
    m.ball([0.0, 39.8, 0.0], [1.1, 1.1, 1.1], 0.0, WHITE, 0.0, WOOL);
}

/// Two runway numbers in white on red, on short legs, read from along z.
fn sign(m: &mut Making<'_>) {
    m.slab([-1.75, 0.35, -0.14], [1.75, 1.40, 0.14], RED, WOOL);
    m.slab([-1.82, 0.28, -0.12], [1.82, 1.47, 0.12], DARK, WOOL);
    for x in [-1.2, 1.2] {
        m.stick([x, 0.0, 0.0], [x, 0.4, 0.0], [0.05, 0.05], GREY, METAL);
    }
    // Rows from the top, three cells to a letter.
    const NOUGHT: [u8; 5] = [7, 5, 5, 5, 7];
    const SIX: [u8; 5] = [7, 4, 7, 5, 7];
    const TWO: [u8; 5] = [7, 1, 7, 4, 7];
    const FOUR: [u8; 5] = [5, 5, 7, 1, 1];
    const LINE: [u8; 5] = [0, 0, 7, 0, 0];
    for face in [1.0f32, -1.0] {
        for (n, letter) in [NOUGHT, SIX, LINE, TWO, FOUR].into_iter().enumerate() {
            for (row, bits) in letter.into_iter().enumerate() {
                for column in (0..3).filter(|c| bits >> (2 - c) & 1 == 1) {
                    let x = -face * (-1.52 + 0.64 * n as f32 + 0.16 * column as f32);
                    let y = 1.27 - 0.16 * row as f32;
                    let z = 0.155 * face;
                    m.sheet([[x - 0.16 * face, y - 0.16, z], [x, y - 0.16, z], [x, y, z], [x - 0.16 * face, y, z]], WHITE, WOOL);
                }
            }
        }
    }
}

/// A fire bottle on wheels, a ladder and three cones: what is left out beside a parked jet.
fn line_kit(m: &mut Making<'_>) {
    m.stick([0.0, 0.55, 0.0], [0.0, 1.25, 0.25], [0.24, 0.20], RED, METAL);
    for x in [-0.32, 0.32f32] {
        m.stick([x - 0.04, 0.32, 0.0], [x + 0.04, 0.32, 0.0], [0.32, 0.32], DARK, WOOL);
    }
    for x in [2.0, 2.5f32] {
        m.stick([x, 0.0, 0.0], [x, 3.0, 1.1], [0.035, 0.035], YELLOW, METAL);
    }
    for k in 1..8 {
        let t = k as f32 / 8.0;
        m.stick([2.0, 3.0 * t, 1.1 * t], [2.5, 3.0 * t, 1.1 * t], [0.03, 0.03], YELLOW, METAL);
    }
    for [x, z] in [[-2.2, 0.6], [-2.9, 3.4], [4.6, -2.5f32]] {
        m.stick([x, 0.0, z], [x, 0.7, z], [0.18, 0.03], ORANGE, WOOL);
        m.slab([x - 0.2, 0.0, z - 0.2], [x + 0.2, 0.04, z + 0.2], ORANGE, WOOL);
    }
}

/// A generator on wheels with four lamps on a pole.
fn light_cart(m: &mut Making<'_>) {
    m.slab([-0.7, 0.5, -1.2], [0.7, 1.5, 1.2], YELLOW, METAL);
    for (x, z) in [(-0.8, -0.7), (0.8, -0.7), (-0.8, 0.7), (0.8, 0.7f32)] {
        m.stick([x - 0.08, 0.35, z], [x + 0.08, 0.35, z], [0.35, 0.35], DARK, WOOL);
    }
    m.stick([0.0, 1.5, 0.9], [0.0, 6.2, 0.9], [0.07, 0.05], GREY, METAL);
    m.slab([-1.0, 5.9, 0.8], [1.0, 6.4, 1.0], WHITE, METAL);
}

fn wheels(m: &mut Making<'_>, x: f32, z: f32, size: f32, from: f32) {
    m.stick([x, size, z], [x, from, z], [0.16, 0.2], WHITE, METAL);
    for side in [-1.0f32, 1.0] {
        m.stick([x + side * 0.16, size, z], [x + side * 0.52, size, z], [size, size], DARK, WOOL);
    }
}

/// Wheels for the big ones, whose models have none, and yellow chocks. Their noses are along z.
fn heavy_gear(m: &mut Making<'_>) {
    wheels(m, 0.0, 19.5, 0.52, 2.2);
    for x in [-3.3, 3.3] {
        for z in [2.0, 0.2, -1.8] {
            wheels(m, x, z, 0.62, 1.9);
        }
        m.slab([x - 0.6, 0.0, 2.75], [x + 0.6, 0.25, 3.0], YELLOW, WOOL);
    }
}
fn liner_gear(m: &mut Making<'_>) {
    wheels(m, 0.0, 17.5, 0.50, 3.2);
    for x in [-3.2, 3.2] {
        for z in [0.6, -0.8] {
            wheels(m, x, z, 0.62, 3.7);
        }
        m.slab([x - 0.6, 0.0, 1.35], [x + 0.6, 0.25, 1.6], YELLOW, WOOL);
    }
}

/// Put it all out. Nothing for a map without a base of its own.
pub fn furnish(p: &mut Places, kit: &Kit, ground: &Ground, built: &Built) -> Result<(), LandError> {
    let map = ground.map();
    if *map != maps::ALASKA {
        return Ok(());
    }
    for at in guns_world::base::strip_masts() {
        p.stand_at(kit,"ramp mast",at,0.3)?;
    }
    for at in MASTS {
        p.stand(kit, ground, "ramp mast", at, 0.3)?;
    }
    p.stand(kit, ground, "field tower", TOWER, map.home().heading())?;
    for (at, ahead, width) in holds(&built.roads, map) {
        // One on each side, a little short of the line.
        for side in [-1.0, 1.0] {
            let across = side * (width * 0.5 + 4.5);
            let place = [at[0] + ahead[1] * across - ahead[0] * 1.5, at[1] - ahead[0] * across - ahead[1] * 1.5];
            p.stand(kit, ground, "hold sign", place, v3(ahead[0], 0.0, ahead[1]).heading())?;
        }
    }
    debug_assert!(HOLDS.len() >= 4);
    for (i, jet) in PARKED.iter().enumerate() {
        let heading = jet.heading_deg.to_radians();
        let ahead = V3::from_heading(heading, 0.0);
        let beside = |right: f64, forward: f64| [jet.at[0] + ahead.z * right + ahead.x * forward, jet.at[1] - ahead.x * right + ahead.z * forward];
        match jet.kind {
            JetKind::F22 => {
                p.stand(kit, ground, "line kit", beside(-2.4, 7.7), heading + PI / 2.0)?;
                if i % 3 == 0 {
                    p.stand(kit, ground, "light cart", beside(7.5, 1.0), heading)?;
                }
            }
            kind => {
                p.stand(kit, ground, if kind == JetKind::Airlifter { "heavy gear" } else { "liner gear" }, jet.at, heading)?;
                p.stand(kit, ground, "line kit", beside(9.0, 21.0), heading + 0.4)?;
                if i % 2 == 0 {
                    p.stand(kit, ground, "light cart", beside(-11.0, 17.0), heading + 1.0)?;
                }
            }
        }
    }
    let home = map.home();
    let to_runway = home.heading();
    for (name, along, across, turn) in [
        ("windsock", 420.0, -95.0, 0.6),
        ("windsock", home.length - 420.0, -95.0, 0.6),
        ("arresting_gear", 380.0, 44.0, -PI / 2.0),
        ("arresting_gear", 380.0, -44.0, PI / 2.0),
        ("arresting_gear", home.length - 380.0, 44.0, -PI / 2.0),
        ("arresting_gear", home.length - 380.0, -44.0, PI / 2.0),
    ] {
        let at = home.point(along, across);
        p.stand(kit, ground, name, [at.x, at.z], to_runway + turn)?;
    }
    for (r, back) in [(*home, PI), (home.other_way(), PI)] {
        for k in 0..4 {
            let at = r.point(399.0, -(r.width * 0.5 + 14.5) - 9.0 * k as f64);
            p.stand(kit, ground, "papi_box", [at.x, at.z], r.heading() + back)?;
        }
        for k in 1..=14 {
            let at = r.point(-60.0 * k as f64, 0.0);
            p.stand(kit, ground, "approach_light_mast", [at.x, at.z], r.heading() + back)?;
        }
    }
    for (name, at, heading) in [
        ("fuel_truck", [-36_505.0, -6_822.0], 1.4),
        ("tug", [-36_468.0, -6_765.0], 0.2),
        ("tug", [-36_552.0, -6_792.0], 2.0),
        ("fuel_truck", [-35_232.0, -6_470.0], 0.1),
        ("fuel_truck", [-35_226.0, -6_470.0], 0.1),
        ("tug", [-35_350.0, -6_446.0], 3.1),
        ("tug", [-34_960.0, -6_448.0], 2.9),
    ] {
        p.stand(kit, ground, name, at, heading)?;
    }
    blue_lights(p, ground, built);
    Ok(())
}

/// Along both edges of the taxiways, where grass begins.
fn blue_lights(p: &mut Places, ground: &Ground, built: &Built) {
    let roads = &*built.roads;
    let aprons: Vec<_> = built.towns.lots.iter().filter(|l| l.apron).collect();
    const BLUE: Color = [0.03, 0.10, 0.85];
    for w in roads.near(MIDDLE, REACH) {
        let way = &roads.ways[w];
        if way.kind != Kind::Taxiway || way.length < 45.0 {
            continue;
        }
        let steps = (way.length / 60.0).round().max(1.0) as i32;
        for k in 0..steps {
            let (at, heading) = roads.along(w, (k as f64 + 0.5) * way.length / steps as f64);
            let ahead = V3::from_heading(heading, 0.0);
            for side in [-1.0, 1.0] {
                let across = side * (way.width * 0.5 + 0.6);
                let e = [at[0] + ahead.z * across, at[1] - ahead.x * across];
                // Not in the middle of a ramp, nor on another taxiway.
                if aprons.iter().any(|a| a.covers(e)) || roads.near(e, 9.0).iter().any(|o| *o != w && roads.ways[*o].kind == Kind::Taxiway) {
                    continue;
                }
                p.lamps.push(Lamp { at: v3(e[0], ground.height(e[0], e[1]) + guns_world::roads::PAVING, e[1]), radius: 0.18, color: BLUE.map(|c| c * 0.14) });
            }
        }
    }
}
