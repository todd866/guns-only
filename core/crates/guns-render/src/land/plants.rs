//! Every tree, bush and hedge near the eye. The land is divided into squares that grow their plants
//! from the same numbers each time, so a wood is the same wood whenever you come back to it.

use std::collections::HashMap;

use guns_core::V3;
use guns_world::{Ground, NEAR_HALF, NEAR_NODES, NEAR_SPACING};

use super::LandError;
use super::bake::{chance, hash};
use super::fields::{Border, nearest_border};
use super::kit::Kit;
use super::places::Places;

/// Metres to a side of one square.
pub const SQUARE: f64 = 240.0;
/// Metres between trees in a wood.
const APART: f64 = 7.5;
/// Share of the greatest distance up to which a wood stands at full density. From there on it thins
/// out, down to the second number, while its trees grow wider to close the gaps.
const DENSE: f32 = 0.3;
const FINAL_SHARE: f32 = 0.2;

#[derive(Clone, Copy, Debug)]
pub struct Plant {
    /// East and north of the square's corner, and height above the sea. The foot of the stem.
    pub at: [f32; 3],
    pub scale: f32,
    /// Sine and cosine of the way it is turned.
    pub turn: [f32; 2],
    /// Square root of linear light.
    pub tint: [u8; 3],
    pub item: u8,
    /// Share of the greatest distance at which it is still drawn.
    pub reach: f32,
    /// Part of a wood that closes its gaps, rather than a tree on its own.
    pub in_wood: bool,
    /// Height of the visible part, metres, for its shadow. 0 throws none.
    pub stands: f32,
}

/// What the planting reads. Each is the full-size map, south row first.
pub struct Soil {
    /// Climb east, climb north, greenness, brightness.
    pub land: Vec<[u8; 4]>,
    /// Forest, field, water, gravel.
    pub cover: Vec<[u8; 4]>,
}

/// Kinds of plant, as item numbers in the kit.
struct Kinds {
    spruce: [u8; 2],
    young_spruce: [u8; 2],
    beech: [u8; 2],
    oak: [u8; 2],
    birch: [u8; 2],
    poplar: [u8; 2],
    willow: [u8; 2],
    bush: [u8; 2],
    dead: [u8; 2],
}

pub struct Plants {
    kinds: Kinds,
    heights: Vec<f32>,
    snow_line: f64,
    squares: HashMap<(i32, i32), Vec<Plant>>,
}

type Color = [f32; 3];
const NEEDLES: Color = [0.028, 0.050, 0.030];
const GREY: Color = [0.150, 0.130, 0.100];
/// Leaves through the autumn, from the last green to the brown that stays on oaks.
const LEAVES: [Color; 7] = [
    [0.044, 0.068, 0.025],
    [0.068, 0.086, 0.032],
    [0.105, 0.101, 0.036],
    [0.158, 0.114, 0.040],
    [0.160, 0.088, 0.032],
    [0.132, 0.058, 0.029],
    [0.092, 0.060, 0.034],
];

/// 0 is green and 1 is brown.
fn leaf(turned: f32) -> Color {
    let t = turned.clamp(0.0, 1.0) * (LEAVES.len() - 1) as f32;
    let i = (t as usize).min(LEAVES.len() - 2);
    mix(LEAVES[i], LEAVES[i + 1], t - i as f32)
}

impl Plants {
    pub fn new(kit: &Kit, snow_line: f64) -> Result<Plants, LandError> {
        let pair = |name: &str| -> Result<[u8; 2], LandError> { Ok([kit.find(&format!("{name}_a"))? as u8, kit.find(&format!("{name}_b"))? as u8]) };
        Ok(Plants {
            kinds: Kinds {
                spruce: pair("spruce_tall")?,
                young_spruce: pair("spruce_young")?,
                beech: pair("beech")?,
                oak: pair("oak")?,
                birch: pair("birch")?,
                poplar: pair("poplar")?,
                willow: pair("willow")?,
                bush: pair("bush")?,
                dead: pair("dead_tree")?,
            },
            heights: kit.items.iter().map(|i| i.height()).collect(),
            snow_line,
            squares: HashMap::new(),
        })
    }

    /// Grow every square within `sight` metres of the eye and forget the ones well beyond it.
    pub fn tend(&mut self, eye: V3, sight: f64, soil: &Soil, ground: &Ground, places: &Places) {
        let near = |v: f64| (((v - sight) / SQUARE).floor() as i32, ((v + sight) / SQUARE).floor() as i32);
        self.squares.retain(|(i, j), _| away(eye, *i, *j) < sight + 2.0 * SQUARE);
        let ((west, east), (south, north)) = (near(eye.x), near(eye.z));
        for j in south..=north {
            for i in west..=east {
                if away(eye, i, j) < sight && !self.squares.contains_key(&(i, j)) {
                    let grown = self.grow(i, j, soil, ground, places);
                    self.squares.insert((i, j), grown);
                }
            }
        }
    }

    /// Each square's south-west corner and plants, those seen from farthest first.
    pub fn squares(&self) -> impl Iterator<Item = ([f64; 2], &[Plant])> {
        self.squares.iter().map(|((i, j), plants)| ([*i as f64 * SQUARE, *j as f64 * SQUARE], plants.as_slice()))
    }

    fn grow(&self, i: i32, j: i32, soil: &Soil, ground: &Ground, places: &Places) -> Vec<Plant> {
        let corner = [i as f64 * SQUARE, j as f64 * SQUARE];
        let mut out = Vec::new();
        if corner.iter().any(|v| *v < -NEAR_HALF + 60.0 || *v > NEAR_HALF - SQUARE - 60.0) {
            return out;
        }
        let garden = Garden { plants: self, soil, ground, places, corner };
        let across = (SQUARE / APART) as i32;
        for y in 0..across {
            for x in 0..across {
                out.extend(garden.tree(i * across + x, j * across + y));
            }
        }
        // Along the borders, at a finer step.
        let across = (SQUARE / 5.0) as i32;
        for y in 0..across {
            for x in 0..across {
                out.extend(garden.row(i * across + x, j * across + y));
            }
        }
        out.sort_by(|a, b| b.reach.total_cmp(&a.reach));
        out
    }
}

/// Metres from the eye to the nearest part of a square, on the level.
fn away(eye: V3, i: i32, j: i32) -> f64 {
    let gap = |v: f64, n: i32| (n as f64 * SQUARE - v).max(v - (n + 1) as f64 * SQUARE).max(0.0);
    let (x, z) = (gap(eye.x, i), gap(eye.z, j));
    (x * x + z * z).sqrt()
}

/// How much larger than life a tree in a wood is drawn, at a share of the greatest distance.
pub fn swell(share: f32) -> f32 {
    1.0 + 0.95 * ((share - DENSE) / (1.0 - DENSE)).clamp(0.0, 1.0)
}

struct Garden<'a> {
    plants: &'a Plants,
    soil: &'a Soil,
    ground: &'a Ground,
    places: &'a Places,
    corner: [f64; 2],
}

/// What the maps say about one spot.
struct Spot {
    forest: f32,
    field: f32,
    water: f32,
    gravel: f32,
    green: f32,
    steep: f32,
    height: f64,
}

impl Garden<'_> {
    fn look(&self, p: [f64; 2]) -> Spot {
        let place = |v: f64| (v + NEAR_HALF) / NEAR_SPACING - 0.5;
        let (u, v) = (place(p[0]), place(p[1]));
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u.fract() as f32, v.fract() as f32);
        let at = |k: usize| {
            let f = |i: usize, j: usize| self.soil.cover[j * NEAR_NODES + i][k] as f32 / 252.0;
            (f(i, j) * (1.0 - fu) + f(i + 1, j) * fu) * (1.0 - fv) + (f(i, j + 1) * (1.0 - fu) + f(i + 1, j + 1) * fu) * fv
        };
        let normal = self.ground.normal(p[0], p[1]);
        Spot {
            forest: at(0),
            field: at(1),
            water: at(2),
            gravel: at(3),
            green: self.soil.land[j * NEAR_NODES + i][2] as f32 / 255.0,
            steep: ((1.0 - normal.y * normal.y).max(0.0).sqrt() / normal.y) as f32,
            height: self.ground.height(p[0], p[1]),
        }
    }

    /// The tree or bush, if any, that belongs to one step of the planting grid.
    fn tree(&self, x: i32, y: i32) -> Option<Plant> {
        let pick = |seed: u32| chance(hash(x, y, 900 + seed));
        let p = [(x as f64 + 0.1 + 0.8 * pick(0) as f64) * APART, (y as f64 + 0.1 + 0.8 * pick(1) as f64) * APART];
        let s = self.look(p);
        if s.water > 0.35 || s.height > self.plants.snow_line + 100.0 {
            return None;
        }
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| pair[(pick(12) < 0.5) as usize];
        let stand = |across: f64, seed: u32| chance(hash((p[0] / across).floor() as i32, (p[1] / across).floor() as i32, seed));
        // Trees of one stand turn about together, and each a little on its own.
        let turned = 0.62 * pick(5) + 0.38 * stand(75.0, 5);
        if s.forest + (pick(3) - 0.5) * 0.35 > 0.5 {
            let by_height = ((s.height as f32 - 700.0) / 400.0).clamp(0.0, 1.0);
            let conifer = by_height * 0.4 + 0.75 * ((s.green - 0.45) / 0.35).clamp(0.0, 1.0);
            let kind = pick(9);
            let (item, scale, color) = if pick(4) < conifer {
                if kind < 0.85 { (one(kinds.spruce), 0.62 + 0.46 * pick(6), NEEDLES) } else { (one(kinds.young_spruce), 1.0 + 0.6 * pick(6), NEEDLES) }
            } else if kind < 0.02 {
                (one(kinds.dead), 0.9 + 0.3 * pick(6), GREY)
            } else if stand(140.0, 6) < 0.22 {
                (one(kinds.birch), 0.65 + 0.55 * pick(6), leaf(0.10 + 0.48 * turned))
            } else if kind < 0.65 {
                (one(kinds.beech), 0.52 + 0.42 * pick(6), leaf(0.90 * turned))
            } else {
                (one(kinds.oak), 0.48 + 0.48 * pick(6), leaf(0.10 + 0.90 * turned))
            };
            let conical = item == kinds.spruce[0] || item == kinds.spruce[1];
            // The land's heights already include the canopy. Inside a wood the stem starts far below
            // them; at its edge the canopy ramps down to the ground, and so does this. A
            // spruce is narrow at the top, so more of it has to show to close the canopy.
            let inside = ((s.forest - 0.45) / 0.4).clamp(0.0, 1.0);
            let late = ((pick(10) - FINAL_SHARE) / (1.0 - FINAL_SHARE)).max(0.0);
            let reach = 1.0 - (1.0 - DENSE) * late;
            return self.plant(p, item, scale, color, if conical { 0.42 } else { 0.68 } * inside, reach, true);
        }
        // Open ground. Seedlings come in clumps, and thickest where a wood is near.
        let clump = (stand(95.0, 77) - 0.70).max(0.0);
        let likely = 0.020 + 0.36 * clump + 0.5 * (s.forest - 0.15).max(0.0) + if s.field < 0.5 { 0.03 } else { 0.0 } + if self.places.is_garden(p) { 0.20 } else { 0.0 };
        if pick(2) > likely * (1.0 - s.gravel) || s.steep > 1.0 {
            return None;
        }
        let kind = pick(9);
        let (item, scale, color, reach) = match kind {
            _ if s.water > 0.05 && kind < 0.5 => (one(kinds.willow), 0.7 + 0.5 * pick(6), leaf(0.15 + 0.3 * turned), 1.0),
            k if k < 0.70 => (one(kinds.bush), 0.45 + 1.0 * pick(6) * pick(7), leaf(turned * pick(8) * 1.3), 0.55 + 0.25 * pick(6)),
            k if k < 0.80 => (one(kinds.young_spruce), 0.45 + 0.6 * pick(6), NEEDLES, 0.75),
            k if k < 0.93 => (one(kinds.birch), 0.35 + 0.65 * pick(6), leaf(0.10 + 0.50 * turned), 1.0),
            k if k < 0.985 => (one(kinds.oak), 0.40 + 0.65 * pick(6), leaf(0.15 + 0.85 * turned), 1.0),
            _ => (one(kinds.dead), 0.8 + 0.4 * pick(6), GREY, 0.9),
        };
        self.plant(p, item, scale, color, 0.0, reach, false)
    }

    /// Hedges and rows of poplars on the borders of fields.
    fn row(&self, x: i32, y: i32) -> Option<Plant> {
        let pick = |seed: u32| chance(hash(x, y, 940 + seed));
        let mut p = [(x as f64 + 0.5) * 5.0, (y as f64 + 0.5) * 5.0];
        let border: Border = nearest_border(p[0], p[1]);
        let (poplars, hedge) = (border.has_poplars(), border.has_hedge());
        // Half a step, so that each step of the row is planted from one side.
        if border.away > 2.5 || !(poplars || hedge) {
            return None;
        }
        // Beside the lane, if there is one; otherwise on the border itself.
        let shift = if border.has_lane() { border.away - 4.5 } else { border.away };
        let wobble = (pick(1) as f64 - 0.5) * if poplars { 0.5 } else { 2.0 };
        (0..2).for_each(|k| p[k] += border.toward[k] * (shift + wobble));
        let s = self.look(p);
        if s.forest > 0.4 || s.water > 0.1 || s.field < 0.35 || s.steep > 0.35 {
            return None;
        }
        // Gaps where the hedge has died, longer than one bush.
        let gap = chance(hash((p[0] / 26.0).floor() as i32, (p[1] / 26.0).floor() as i32, 31));
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| pair[(pick(2) < 0.5) as usize];
        if poplars {
            return if gap < 0.15 || pick(3) < 0.25 { None } else { self.plant(p, one(kinds.poplar), 0.70 + 0.35 * pick(4), leaf(0.12 + 0.40 * pick(5)), 0.0, 1.0, false) };
        }
        if gap < 0.30 {
            return None;
        }
        let color = leaf(pick(5) * 0.8);
        if pick(6) < 0.07 {
            return self.plant(p, one(kinds.oak), 0.45 + 0.3 * pick(4), color, 0.0, 1.0, false);
        }
        self.plant(p, one(kinds.bush), 0.65 + 0.85 * pick(4), color, 0.0, 0.72, false)
    }

    #[allow(clippy::too_many_arguments)]
    fn plant(&self, p: [f64; 2], item: u8, scale: f32, color: Color, sunk: f32, reach: f32, in_wood: bool) -> Option<Plant> {
        let tall = self.plants.heights[item as usize] * scale;
        if !self.places.free(p, (tall as f64 * 0.25).min(5.0)) {
            return None;
        }
        let bits = hash(p[0] as i32, p[1] as i32, 960);
        let shade = 0.62 + 0.62 * chance(bits);
        let (s, c) = (chance(bits.rotate_left(9)) * core::f32::consts::TAU).sin_cos();
        let ground = self.ground.height(p[0], p[1]) as f32;
        Some(Plant {
            at: [(p[0] - self.corner[0]) as f32, ground - tall * sunk - 0.05, (p[1] - self.corner[1]) as f32],
            scale,
            turn: [s, c],
            tint: color.map(|v| ((v * shade).sqrt() * 255.0) as u8),
            item,
            reach,
            in_wood,
            stands: if sunk > 0.35 { 0.0 } else { tall * (1.0 - sunk) },
        })
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}
