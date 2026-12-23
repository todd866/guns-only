//! What makes a town by the water of a town in Alaska: light aircraft tied down in rows and moored tail to the bank,
//! airliners at the gates, cranes and a ship at the docks, the train at the station, and an old water tower. Where the
//! aircraft and the docks are is in the map (assets/world/FORMAT.md); the rest is placed here.

use core::f64::consts::PI;

use guns_core::{V3, v3};
use guns_world::towns::Build;
use guns_world::{Ground, maps};

use super::LandError;
use super::bake::{chance, hash};
use super::clear::Built;
use super::company::{Color, GLASS, METAL, Making, WOOL};
use super::kit::Kit;
use super::places::Places;
use super::towns::DECK;

const WHITE: Color = [0.72, 0.72, 0.69];
const PALE: Color = [0.52, 0.52, 0.49];
const DARK: Color = [0.030, 0.030, 0.034];
const TINT: Color = [0.020, 0.030, 0.036];
const RED: Color = [0.42, 0.035, 0.022];
const BLUE: Color = [0.030, 0.085, 0.235];
const NAVY: Color = [0.018, 0.034, 0.085];
const YELLOW: Color = [0.70, 0.44, 0.035];
const GREEN: Color = [0.040, 0.130, 0.075];
const SILVER: Color = [0.42, 0.43, 0.44];

type Maker<'a> = (&'a str, &'a dyn Fn(&mut Making<'_>));
const PLANES: [[&str; 2]; 4] = [["plane a", "float a"], ["plane b", "float b"], ["plane c", "float c"], ["plane d", "float d"]];
const COATS: [[Color; 2]; 4] = [[WHITE, RED], [WHITE, BLUE], [YELLOW, DARK], [RED, WHITE]];
const LINERS: [&str; 3] = ["liner a", "liner b", "liner c"];
const TAILS: [Color; 3] = [BLUE, NAVY, GREEN];

pub const MODELS: [Maker<'static>; 19] = [
    (PLANES[0][0], &|m| plane(m, COATS[0], false)),
    (PLANES[1][0], &|m| plane(m, COATS[1], false)),
    (PLANES[2][0], &|m| plane(m, COATS[2], false)),
    (PLANES[3][0], &|m| plane(m, COATS[3], false)),
    (PLANES[0][1], &|m| plane(m, COATS[0], true)),
    (PLANES[1][1], &|m| plane(m, COATS[1], true)),
    (PLANES[2][1], &|m| plane(m, COATS[2], true)),
    (PLANES[3][1], &|m| plane(m, COATS[3], true)),
    (LINERS[0], &|m| liner(m, TAILS[0])),
    (LINERS[1], &|m| liner(m, TAILS[1])),
    (LINERS[2], &|m| liner(m, TAILS[2])),
    ("freighter", &freighter),
    ("dock crane", &|m| crane(m, false)),
    ("dock crane up", &|m| crane(m, true)),
    ("container ship", &ship),
    ("engine", &engine),
    ("coach", &coach),
    ("old water tower", &water_tower),
    ("bench", &bench),
];

impl Making<'_> {
    /// A flat wing or fin: four corners, and how thick it is along `thick`.
    fn blade(&mut self, at: [[f32; 3]; 4], thick: [f32; 3], color: Color) {
        let off = |p: [f32; 3], by: f32| -> [f32; 3] { core::array::from_fn(|k| p[k] + thick[k] * by) };
        let (up, down) = (at.map(|p| off(p, 0.5)), at.map(|p| off(p, -0.5)));
        self.sheet(up, color, METAL);
        self.sheet(down, color, METAL);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.sheet([down[i], down[j], up[j], up[i]], color, METAL);
        }
    }
}

/// A high-winged four-seater, nose along z. On floats, its foot is the water.
fn plane(m: &mut Making<'_>, [coat, trim]: [Color; 2], floats: bool) {
    let up = if floats { 0.95 } else { 0.0 };
    m.stick([0.0, up + 1.45, -4.6], [0.0, up + 1.30, -0.9], [0.10, 0.56], coat, METAL);
    m.stick([0.0, up + 1.30, -0.9], [0.0, up + 1.25, 1.35], [0.56, 0.58], coat, METAL);
    m.stick([0.0, up + 1.25, 1.35], [0.0, up + 1.22, 2.35], [0.56, 0.36], coat, METAL);
    m.stick([0.0, up + 1.22, 2.35], [0.0, up + 1.22, 2.72], [0.17, 0.02], trim, METAL);
    for side in [-1.0f32, 1.0] {
        // The line down its side.
        m.sheet([[side * 0.585, up + 1.22, -0.9], [side * 0.595, up + 1.18, 1.35], [side * 0.595, up + 1.36, 1.35], [side * 0.585, up + 1.40, -0.9]], trim, METAL);
        m.sheet([[side * 0.13, up + 1.40, -4.4], [side * 0.585, up + 1.22, -0.9], [side * 0.585, up + 1.40, -0.9], [side * 0.13, up + 1.50, -4.4]], trim, METAL);
        m.stick([side * 0.5, up + 0.9, 0.35], [side * 2.7, up + 2.06, 0.30], [0.045, 0.045], coat, METAL);
        m.blade([[side * 0.3, up + 2.10, 1.05], [side * 5.4, up + 2.22, 0.95], [side * 5.4, up + 2.22, -0.25], [side * 0.3, up + 2.10, -0.55]], [0.0, 0.16, 0.0], coat);
        m.blade([[side * 4.7, up + 2.215, 0.97], [side * 5.42, up + 2.225, 0.95], [side * 5.42, up + 2.225, -0.26], [side * 4.7, up + 2.215, -0.28]], [0.0, 0.18, 0.0], trim);
        m.blade([[side * 0.05, up + 1.52, -3.75], [side * 1.65, up + 1.52, -4.1], [side * 1.65, up + 1.52, -4.75], [side * 0.05, up + 1.52, -4.75]], [0.0, 0.07, 0.0], coat);
        if floats {
            let x = side * 1.15;
            m.frustum([x - 0.14, -2.3], [x + 0.14, 2.2], -0.25, [x - 0.36, -2.5], [x + 0.36, 2.6], 0.45, PALE, METAL);
            m.frustum([x - 0.36, 2.3], [x + 0.36, 2.6], 0.2, [x - 0.12, 2.9], [x + 0.12, 3.3], 0.5, PALE, METAL);
            for z in [-0.8, 1.1f32] {
                m.stick([x, 0.4, z], [side * 0.45, up + 0.85, z * 0.7 + 0.2], [0.04, 0.04], PALE, METAL);
            }
        } else {
            let x = side * 1.15;
            m.stick([side * 0.4, 0.85, 0.75], [x, 0.36, 0.75], [0.06, 0.05], coat, METAL);
            m.stick([x - 0.1, 0.33, 0.75], [x + 0.1, 0.33, 0.75], [0.33, 0.33], DARK, WOOL);
        }
    }
    m.frustum([-0.54, -1.3], [0.54, 1.25], up + 1.5, [-0.42, -0.75], [0.42, 0.75], up + 2.06, TINT, GLASS);
    m.blade([[0.0, up + 1.5, -3.6], [0.0, up + 2.75, -4.55], [0.0, up + 2.75, -5.0], [0.0, up + 1.5, -4.95]], [0.08, 0.0, 0.0], trim);
    m.blade([[-0.08, up + 0.25, 2.62], [0.08, up + 0.25, 2.62], [0.08, up + 2.2, 2.62], [-0.08, up + 2.2, 2.62]], [0.0, 0.0, 0.03], DARK);
    if !floats {
        m.stick([-0.05, 0.13, -4.7], [0.05, 0.13, -4.7], [0.13, 0.13], DARK, WOOL);
        m.stick([0.0, 0.15, -4.7], [0.0, 1.4, -4.5], [0.03, 0.03], DARK, METAL);
    }
}

/// The same from far enough off that only its cross of wings shows.
fn far_plane(m: &mut Making<'_>, [coat, trim]: [Color; 2], floats: bool) {
    let up = if floats { 0.95 } else { 0.0 };
    m.frustum([-0.5, -4.5], [0.5, 2.4], up + 0.75, [-0.3, -4.7], [0.3, 1.2], up + 1.75, coat, METAL);
    m.sheet([[-5.4, up + 2.2, 0.95], [5.4, up + 2.2, 0.95], [5.4, up + 2.2, -0.4], [-5.4, up + 2.2, -0.4]], coat, METAL);
    m.sheet([[0.0, up + 1.5, -3.6], [0.0, up + 2.75, -4.55], [0.0, up + 2.75, -5.0], [0.0, up + 1.5, -4.95]], trim, METAL);
    m.sheet([[-1.65, up + 1.52, -3.9], [1.65, up + 1.52, -3.9], [1.65, up + 1.52, -4.75], [-1.65, up + 1.52, -4.75]], coat, METAL);
    if floats {
        for x in [-1.15, 1.15f32] {
            m.sheet([[x - 0.36, 0.4, -2.5], [x + 0.36, 0.4, -2.5], [x + 0.36, 0.4, 2.9], [x - 0.36, 0.4, 2.9]], PALE, METAL);
        }
    }
}

/// A jet with an engine under each wing or two, scaled from the length and width of its body.
fn jet(m: &mut Making<'_>, [long, round, span]: [f32; 3], engines: &[f32], [coat, tail]: [Color; 2], windows: bool) {
    let up = round * 1.95;
    let half = long * 0.5;
    m.stick([0.0, up, -half * 0.42], [0.0, up, half * 0.80], [round, round], coat, METAL);
    m.stick([0.0, up, half * 0.80], [0.0, up - round * 0.12, half * 0.94], [round, round * 0.66], coat, METAL);
    m.stick([0.0, up - round * 0.12, half * 0.94], [0.0, up - round * 0.22, half], [round * 0.66, round * 0.08], coat, METAL);
    m.stick([0.0, up + round * 0.55, -half], [0.0, up, -half * 0.42], [round * 0.10, round], coat, METAL);
    m.frustum([-round * 0.5, half * 0.86], [round * 0.5, half * 0.915], up + round * 0.38, [-round * 0.42, half * 0.84], [round * 0.42, half * 0.865], up + round * 0.80, TINT, GLASS);
    let thick = round * 0.22;
    let low = up - round * 0.55;
    for side in [-1.0f32, 1.0] {
        let (root, tip) = (side * round * 0.6, side * span * 0.5);
        m.blade([[root, low, long * 0.14], [tip, low + span * 0.045, -long * 0.13], [tip, low + span * 0.045, -long * 0.17], [root, low, -long * 0.10]], [0.0, thick, 0.0], PALE);
        m.blade([[tip, low + span * 0.045, -long * 0.13], [tip, low + span * 0.10, -long * 0.165], [tip, low + span * 0.10, -long * 0.185], [tip, low + span * 0.045, -long * 0.17]], [0.12, 0.0, 0.0], tail);
        m.blade([[side * round * 0.2, up + round * 0.4, -half * 0.80], [side * span * 0.19, up + round * 0.6, -half * 0.97], [side * span * 0.19, up + round * 0.6, -half * 1.02], [side * round * 0.2, up + round * 0.4, -half * 0.98]], [0.0, thick * 0.6, 0.0], PALE);
        for out in engines {
            let x = side * span * 0.5 * out;
            let z = long * (0.14 - 0.27 * out) + round * 0.8;
            let y = low - round * 0.42 + span * 0.045 * out;
            m.stick([x, y, z - round * 1.6], [x, y, z + round * 0.5], [round * 0.34, round * 0.52], PALE, METAL);
            m.stick([x, y, z + round * 0.5], [x, y, z + round * 0.49], [round * 0.46, 0.0], DARK, METAL);
        }
        if windows {
            let (x, y) = (side * round * 0.985, up + round * 0.22);
            m.sheet([[x, y, -half * 0.40], [x, y, half * 0.76], [x * 0.985, y + round * 0.16, half * 0.76], [x * 0.985, y + round * 0.16, -half * 0.40]], TINT, GLASS);
        }
        for z in [-long * 0.05, -long * 0.05 + round * 0.62] {
            let x = side * round * 1.1;
            m.stick([x - round * 0.2, round * 0.3, z], [x + round * 0.2, round * 0.3, z], [round * 0.3, round * 0.3], DARK, WOOL);
        }
        m.stick([side * round * 1.1, round * 0.3, -long * 0.045], [side * round, low, -long * 0.045], [round * 0.09, round * 0.12], PALE, METAL);
    }
    m.stick([-round * 0.16, round * 0.2, half * 0.76], [round * 0.16, round * 0.2, half * 0.76], [round * 0.2, round * 0.2], DARK, WOOL);
    m.stick([0.0, round * 0.2, half * 0.76], [0.0, up - round * 0.8, half * 0.78], [round * 0.06, round * 0.08], PALE, METAL);
    m.blade([[0.0, up + round * 0.6, -half * 0.66], [0.0, up + round * 4.0, -half * 0.93], [0.0, up + round * 4.0, -half * 1.03], [0.0, up + round * 0.6, -half * 0.95]], [thick * 0.8, 0.0, 0.0], tail);
}

fn liner(m: &mut Making<'_>, tail: Color) {
    jet(m, [39.0, 1.95, 35.0], &[0.32], [WHITE, tail], true);
}

fn freighter(m: &mut Making<'_>) {
    jet(m, [69.0, 3.3, 61.0], &[0.38, 0.68], [WHITE, SILVER], false);
}

/// Legs on rails, and an arm out over the water along z. Its foot is the deck.
fn crane(m: &mut Making<'_>, raised: bool) {
    for x in [-8.0, 8.0f32] {
        for z in [-7.5, 7.5f32] {
            m.slab([x - 2.2, 0.0, z - 0.7], [x + 2.2, 1.6, z + 0.7], DARK, METAL);
            m.slab([x - 0.7, 1.6, z - 0.7], [x + 0.7, 38.0, z + 0.7], WHITE, METAL);
        }
        m.slab([x - 0.6, 11.0, -7.5], [x + 0.6, 12.6, 7.5], WHITE, METAL);
        m.stick([x, 12.0, -7.5], [x, 37.0, 7.5], [0.45, 0.45], WHITE, METAL);
        // The top of the frame, over the water side.
        m.stick([x, 38.0, 7.5], [x * 0.3, 58.0, 5.0], [0.55, 0.45], WHITE, METAL);
        m.stick([x, 38.0, -7.5], [x * 0.3, 58.0, 5.0], [0.45, 0.35], WHITE, METAL);
        m.slab([x * 0.35 - 0.5, 37.0, -26.0], [x * 0.35 + 0.5, 39.2, 8.0], WHITE, METAL);
        m.stick([x * 0.3, 58.0, 5.0], [x * 0.35, 39.0, -25.0], [0.16, 0.16], WHITE, METAL);
        let tip = if raised { [x * 0.35, 78.0, 16.0] } else { [x * 0.35, 38.6, 46.0] };
        m.stick([x * 0.35, 38.2, 8.0], tip, [1.0, 0.8], WHITE, METAL);
        m.stick([x * 0.3, 58.0, 5.0], core::array::from_fn(|k| [x * 0.35, 38.2, 8.0][k] * 0.3 + tip[k] * 0.7), [0.14, 0.14], WHITE, METAL);
    }
    for z in [-7.5, 7.5f32] {
        m.slab([-8.0, 36.4, z - 0.7], [8.0, 38.4, z + 0.7], WHITE, METAL);
    }
    m.slab([-5.0, 39.2, -24.0], [5.0, 44.0, -13.0], PALE, METAL);
    m.slab([-1.6, 33.6, 9.0], [1.6, 36.6, 12.0], TINT, GLASS);
}

/// Sides at the bottom, sides at the top, and a deck. Counted the way the corners of `slab` are.
fn hull(m: &mut Making<'_>, low: &[[f32; 2]], high: &[[f32; 2]], [foot, top]: [f32; 2], color: Color, deck: Color) {
    for i in 0..low.len() {
        let j = (i + 1) % low.len();
        m.sheet([[low[i][0], foot, low[i][1]], [low[j][0], foot, low[j][1]], [high[j][0], top, high[j][1]], [high[i][0], top, high[i][1]]], color, METAL);
    }
    for i in (1..high.len() - 1).step_by(2) {
        let [a, b, c, d] = [0, i, i + 1, (i + 2).min(high.len() - 1)].map(|k| [high[k][0], top, high[k][1]]);
        m.sheet([a, b, c, d], deck, WOOL);
    }
}

/// Containers in bays from the house to the bow, along z. Its foot is the water.
fn ship(m: &mut Making<'_>) {
    let low = [[-9.0f32, -100.0], [9.0, -100.0], [14.0, -70.0], [14.0, 62.0], [6.0, 90.0], [0.6, 100.0], [-0.6, 100.0], [-6.0, 90.0], [-14.0, 62.0], [-14.0, -70.0]];
    let high = [[-14.0f32, -106.0], [14.0, -106.0], [15.2, -70.0], [15.2, 66.0], [9.5, 94.0], [1.0, 108.0], [-1.0, 108.0], [-9.5, 94.0], [-15.2, 66.0], [-15.2, -70.0]];
    hull(m, &low.map(|p| [p[0], p[1] * 0.995]), &low, [-2.0, 1.8], RED, RED);
    hull(m, &low, &high, [1.8, 13.0], NAVY, [0.16, 0.075, 0.045]);
    m.slab([-14.0, 13.0, -78.0], [14.0, 34.0, -64.0], WHITE, METAL);
    m.slab([-15.8, 34.0, -76.0], [15.8, 37.5, -66.0], WHITE, METAL);
    m.slab([-15.9, 35.2, -65.95], [15.9, 36.8, -65.9], TINT, GLASS);
    m.slab([-4.0, 34.0, -88.0], [4.0, 42.0, -80.0], NAVY, METAL);
    m.stick([0.0, 37.5, -71.0], [0.0, 47.0, -71.0], [0.4, 0.2], WHITE, METAL);
    m.stick([0.0, 13.0, 99.0], [0.0, 26.0, 99.0], [0.35, 0.2], WHITE, METAL);
    let paints: [Color; 6] = [BLUE, RED, WHITE, [0.27, 0.10, 0.035], GREEN, SILVER];
    for bay in 0..11 {
        let z = -58.0 + 13.2 * bay as f32;
        for row in 0..6 {
            let pick = |seed: u32| chance(hash(bay, row, 760 + seed));
            let x = -14.6 + 4.9 * row as f32;
            let mut foot = 14.0;
            for level in 0..1 + (pick(0) * 3.99) as u32 {
                m.slab([x, foot, z], [x + 4.8, foot + 2.55, z + 12.2], paints[(pick(3 + level) * 5.99) as usize], METAL);
                foot += 2.6;
            }
        }
    }
}

fn bogies(m: &mut Making<'_>, at: [f32; 2]) {
    for z in at {
        m.slab([-1.2, 0.25, z - 1.9], [1.2, 1.0, z + 1.9], DARK, METAL);
    }
}

/// Blue below and yellow above, as the railway's are.
fn engine(m: &mut Making<'_>) {
    bogies(m, [-6.6, 6.6]);
    m.slab([-1.5, 1.0, -10.5], [1.5, 1.9, 10.5], DARK, METAL);
    m.slab([-1.0, 1.9, -10.2], [1.0, 3.1, 5.6], BLUE, METAL);
    m.slab([-1.0, 3.1, -10.2], [1.0, 4.4, 5.6], YELLOW, METAL);
    m.slab([-1.5, 1.9, 5.6], [1.5, 4.0, 8.2], YELLOW, METAL);
    m.slab([-1.42, 4.0, 5.7], [1.42, 4.7, 8.1], YELLOW, METAL);
    m.slab([-1.52, 3.3, 5.9], [1.52, 4.1, 8.25], TINT, GLASS);
    m.slab([-1.1, 1.9, 8.2], [1.1, 3.2, 10.4], BLUE, METAL);
    m.slab([-0.5, 4.4, -8.6], [0.5, 4.7, -3.0], DARK, METAL);
}

fn coach(m: &mut Making<'_>) {
    bogies(m, [-9.0, 9.0]);
    m.slab([-1.5, 0.95, -12.8], [1.5, 2.15, 12.8], BLUE, METAL);
    m.slab([-1.5, 2.15, -12.8], [1.5, 2.35, 12.8], YELLOW, METAL);
    m.slab([-1.48, 2.35, -12.7], [1.48, 3.25, 12.7], TINT, GLASS);
    m.slab([-1.5, 3.25, -12.8], [1.5, 3.75, 12.8], YELLOW, METAL);
    m.frustum([-1.5, -12.8], [1.5, 12.8], 3.75, [-1.0, -12.6], [1.0, 12.6], 4.25, SILVER, METAL);
}

/// A tank with a pointed roof on six legs, 29 metres in all.
fn water_tower(m: &mut Making<'_>) {
    const LEGS: usize = 6;
    let ring = |r: f32, k: usize| {
        let (s, c) = (k as f32 / LEGS as f32 * core::f32::consts::TAU).sin_cos();
        [r * s, r * c]
    };
    for k in 0..LEGS {
        let at = |r: f32, y: f32, k: usize| [ring(r, k)[0], y, ring(r, k)[1]];
        m.stick(at(4.7, 0.0, k), at(3.5, 20.0, k), [0.17, 0.15], WHITE, METAL);
        for (y, r) in [(6.8, 4.29), (13.4, 3.90f32)] {
            m.stick(at(r, y, k), at(r, y, k + 1), [0.08, 0.08], WHITE, METAL);
        }
        for (low, high) in [((0.0, 4.7), (6.8, 4.29)), ((6.8, 4.29), (13.4, 3.90)), ((13.4, 3.90), (19.5, 3.53f32))] {
            m.stick(at(low.1, low.0, k), at(high.1, high.0, k + 1), [0.03, 0.03], SILVER, METAL);
        }
        m.stick(at(4.5, 20.9, k), at(4.5, 20.9, k + 1), [0.04, 0.04], WHITE, METAL);
    }
    m.stick([0.0, 0.0, 0.0], [0.0, 17.4, 0.0], [0.45, 0.45], WHITE, METAL);
    m.stick([0.0, 17.2, 0.0], [0.0, 19.8, 0.0], [0.6, 3.6], WHITE, METAL);
    m.stick([0.0, 19.8, 0.0], [0.0, 20.0, 0.0], [4.6, 4.6], SILVER, METAL);
    m.stick([0.0, 19.8, 0.0], [0.0, 26.0, 0.0], [3.6, 3.6], WHITE, METAL);
    m.stick([0.0, 26.0, 0.0], [0.0, 28.6, 0.0], [3.9, 0.15], RED, METAL);
    m.ball([0.0, 28.7, 0.0], [0.28, 0.28, 0.28], 0.0, RED, 0.0, METAL);
}

fn bench(m: &mut Making<'_>) {
    const WOOD: Color = [0.20, 0.125, 0.070];
    for z in [-0.17, 0.0, 0.17f32] {
        m.slab([-0.9, 0.43, z - 0.075], [0.9, 0.47, z + 0.075], WOOD, WOOL);
    }
    for x in [-0.7, 0.7f32] {
        m.slab([x - 0.05, 0.0, -0.2], [x + 0.05, 0.43, 0.2], DARK, METAL);
    }
}

/// Simpler models of what there are hundreds of, for when they are far off.
pub fn simplify(kit: &mut Kit) {
    for (names, coats) in PLANES.into_iter().zip(COATS) {
        for (name, floats) in names.into_iter().zip([false, true]) {
            let Ok(item) = kit.find(name) else { continue };
            let first = kit.indices.len() as u32;
            far_plane(&mut Making { kit }, coats, floats);
            let span = (first, kit.indices.len() as u32 - first);
            kit.items[item].spans[2] = span;
        }
    }
}

/// Put it all out. Nothing for a map without it.
pub fn furnish(p: &mut Places, kit: &Kit, ground: &Ground, built: &Built) -> Result<(), LandError> {
    if *ground.map() != maps::ALASKA {
        return Ok(());
    }
    for b in built.towns.buildings.iter().filter(|b| b.build.is_aircraft()) {
        let at = b.at.map(f64::from);
        let pick = chance(hash(at[0] as i32, at[1] as i32, 770)) as f64;
        let name = match b.build {
            Build::LightPlane => PLANES[(pick * pick * 3.99) as usize][0],
            Build::FloatPlane => PLANES[(pick * 3.99) as usize][1],
            Build::Airliner => LINERS[(pick * 2.99) as usize],
            _ => "freighter",
        };
        p.stand_at(kit, name, v3(at[0], ground.height(at[0], at[1]), at[1]), f64::from(b.heading))?;
    }
    docks(p, kit)?;
    station(p, kit, ground)?;
    p.stand(kit, ground, "old water tower", [2_068.0, 32_416.0], 0.3)?;
    // On the way up the Butte, and at the top.
    p.stand(kit, ground, "bench", [4_698.0, 26_257.0], 3.6)?;
    p.stand(kit, ground, "bench", [5_188.0, 26_297.0], 2.6)?;
    for r in ground.map().runways.iter().filter(|r| r.lit && r.threshold != ground.map().home().threshold) {
        let at = r.point(r.length * 0.3, r.width * 0.5 + 45.0);
        p.stand(kit, ground, "windsock", [at.x, at.z], 0.6)?;
    }
    Ok(())
}

/// Cranes along the front of the docks, and a ship under them.
fn docks(p: &mut Places, kit: &Kit) -> Result<(), LandError> {
    let (from, to) = (v3(-39_491.0, 0.0, -7_120.0), v3(-39_765.0, 0.0, -7_841.0));
    let along = (to - from).unit();
    let out = v3(along.z, 0.0, -along.x);
    for (far, name) in [(330.0, "dock crane"), (395.0, "dock crane"), (520.0, "dock crane up")] {
        p.stand_at(kit, name, from + along * far - out * 10.5 + V3::UP * DECK, out.heading())?;
    }
    p.stand_at(kit, "container ship", from + along * 370.0 + out * 17.5, along.heading() + PI)
}

/// A passenger train on the track beside the station, ready to go east.
fn station(p: &mut Places, kit: &Kit, ground: &Ground) -> Result<(), LandError> {
    const TRACK: [[f64; 2]; 6] = [[-39_609.0, -9_601.7], [-39_643.6, -9_602.6], [-39_720.1, -9_602.4], [-39_753.2, -9_601.8], [-39_849.9, -9_600.7], [-39_881.9, -9_597.4]];
    let on_track = |mut far: f64| {
        for leg in TRACK.windows(2) {
            let step = v3(leg[1][0] - leg[0][0], 0.0, leg[1][1] - leg[0][1]);
            if far <= step.length() {
                return v3(leg[0][0], 0.0, leg[0][1]) + step.unit() * far;
            }
            far -= step.length();
        }
        v3(TRACK[5][0], 0.0, TRACK[5][1])
    };
    let mut far = 1.0;
    for k in 0..9 {
        let (name, long) = if k < 2 { ("engine", 21.6) } else { ("coach", 26.2) };
        let (nose, tail) = (on_track(far), on_track(far + long));
        let at = (nose + tail) * 0.5;
        p.stand_at(kit, name, v3(at.x, ground.height(at.x, at.z) + 0.15, at.z), (nose - tail).heading())?;
        far += long;
    }
    Ok(())
}
