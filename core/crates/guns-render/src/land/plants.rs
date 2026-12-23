//! Every tree, bush and hedge near the eye. The land is divided into squares that grow their plants
//! from the same numbers each time, so a wood is the same wood whenever you come back to it.

use std::collections::HashMap;
use std::ops::Range;

use guns_core::V3;
use guns_world::{Ground, NEAR_HALF};

use super::LandError;
use super::bake::{chance, hash};
use super::paint::shadow_end;
use super::crowd::{ORIGINS, Placed, seen_from, turned};
use super::fields::{Border, nearest_border};
use super::clear::{Built, Clear};
use super::kit::Kit;
use super::places::Places;

/// Metres to a side of one square.
pub const SQUARE: f64 = 240.0;
/// Metres between trees in a wood.
const APART: f64 = 7.5;
/// Share of the greatest distance up to which a wood stands at full density. From there on it thins
/// out, down to the second number, while its trees grow wider to close the gaps. Keep in step with
/// scenery.wgsl.
const DENSE: f32 = 0.3;
const FINAL_SHARE: f32 = 0.2;

/// What the shadows on the ground need to know of a plant.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    /// The foot of the plant and the far end of its shadow, from the square's corner.
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub half_width: f32,
    pub pointed: bool,
}

/// One square of the land and all that grows there.
pub struct Square {
    /// South-west corner at sea level. The plants are placed from here.
    pub corner: V3,
    /// Its number among the origins of [`super::crowd`].
    pub origin: u32,
    /// Lowest and highest foot of a plant.
    pub low: f64,
    pub high: f64,
    /// Sorted by kind, and within a kind those seen from farthest come first.
    pub placed: Vec<Placed>,
    pub groups: Vec<(usize, Range<usize>)>,
    pub shades: Vec<Shade>,
}

/// A plant before it is filed under its kind.
struct Plant {
    placed: Placed,
    item: usize,
    shade: Option<Shade>,
}

/// Texels to a side of what the planting reads: every 60 m, half the detail of what is drawn. Whole, they would
/// be 128 MB, which a phone cannot spare.
pub const SIDE: usize = guns_world::NEAR_NODES / 2;
/// Which value of a texel of the land is its greenness.
pub const GREEN: usize = 2;

/// A bit for each texel of the cover: more water than not. Rows are of whole bytes.
pub fn wet(cover: &[[u8; 4]]) -> impl Iterator<Item = u8> {
    cover.as_chunks::<8>().0.iter().map(|eight| eight.iter().enumerate().fold(0, |bits, (k, t)| bits | u8::from(t[2] > 126) << k))
}

/// What the planting reads, south row first.
pub struct Soil {
    /// Greenness.
    pub green: Vec<u8>,
    /// Forest, field, water, bare ground.
    pub cover: Vec<[u8; 4]>,
    /// Water in full detail: see [`wet`]. The banks of a stream are narrower than a texel of the rest.
    pub wet: Vec<u8>,
    /// Ice, tidal mud, town, bog, every 60 m; next to nothing where a map has none.
    pub kinds: Vec<[u8; 4]>,
}

impl Soil {
    /// Shares of forest, field, water and bare ground, 0..1. Beyond the fine map there are none.
    pub fn cover_at(&self, east: f64, north: f64) -> [f32; 4] {
        let side = self.cover.len().isqrt();
        let place = |v: f64| (v + NEAR_HALF) / (2.0 * NEAR_HALF) * side as f64 - 0.5;
        let (u, v) = (place(east), place(north));
        if !(0.0..(side - 1) as f64).contains(&u) || !(0.0..(side - 1) as f64).contains(&v) {
            return [0.0; 4];
        }
        let (i, j) = (u as usize, v as usize);
        let (fu, fv) = (u.fract() as f32, v.fract() as f32);
        core::array::from_fn(|k| {
            let f = |i: usize, j: usize| self.cover[j * side + i][k] as f32 / 252.0;
            (f(i, j) * (1.0 - fu) + f(i + 1, j) * fu) * (1.0 - fv) + (f(i, j + 1) * (1.0 - fu) + f(i + 1, j + 1) * fu) * fv
        })
    }

    /// Shares of ice, tidal mud, town and bog, 0..1.
    pub fn kinds_at(&self, east: f64, north: f64) -> [f32; 4] {
        texel(&self.kinds, east, north).map(|v| v as f32 / 255.0)
    }

    fn is_wet(&self, east: f64, north: f64) -> bool {
        let side = (self.wet.len() * 8).isqrt();
        let at = |v: f64| (((v + NEAR_HALF) / (2.0 * NEAR_HALF) * side as f64) as usize).min(side - 1);
        let k = at(north) * side + at(east);
        self.wet[k / 8] >> (k % 8) & 1 == 1
    }

    fn green_at(&self, east: f64, north: f64) -> f32 {
        texel(&self.green, east, north) as f32 / 255.0
    }
}

fn texel<T: Copy>(map: &[T], east: f64, north: f64) -> T {
    let side = map.len().isqrt();
    let at = |v: f64| (((v + NEAR_HALF) / (2.0 * NEAR_HALF) * side as f64) as usize).min(side - 1);
    map[at(north) * side + at(east)]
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
    /// Height and half width of each model, and whether it is a conifer.
    sizes: Vec<(f32, f32, bool)>,
    snow_line: f64,
    squares: HashMap<(i32, i32), Square>,
    /// Where the eye was when nothing was left to grow.
    settled: Option<V3>,
    /// The same for the place the camera will jump to.
    ready: Option<V3>,
    /// Toward the sun the shadows were worked out for.
    sun: V3,
    /// How far autumn has come, 0..1.
    autumn: f32,
    /// Broadleaved trees have none left.
    bare: bool,
    /// Origins not in use.
    spare: Vec<u32>,
}

/// What the planting reads of a map.
pub struct Bed<'a> {
    pub soil: &'a Soil,
    pub ground: &'a Ground,
    pub places: &'a Places,
    /// Real roads and buildings, where a map has them.
    pub built: Option<&'a Built>,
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

/// And in the north, where birch and poplar all turn gold at once.
const NORTHERN_LEAVES: [Color; 5] = [[0.060, 0.082, 0.026], [0.125, 0.125, 0.030], [0.255, 0.170, 0.026], [0.300, 0.185, 0.022], [0.235, 0.105, 0.024]];

/// 0 is green and 1 is brown.
fn leaf(turned: f32) -> Color {
    on(&LEAVES, turned)
}

fn on(leaves: &[Color], turned: f32) -> Color {
    let t = turned.clamp(0.0, 1.0) * (leaves.len() - 1) as f32;
    let i = (t as usize).min(leaves.len() - 2);
    mix(leaves[i], leaves[i + 1], t - i as f32)
}

impl Plants {
    /// Dig everything up, to be planted afresh where trees may stand now.
    pub fn forget(&mut self) {
        self.spare.extend(self.squares.drain().map(|(_, s)| s.origin));
        (self.settled, self.ready) = (None, None);
    }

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
            sizes: kit.items.iter().map(|i| (i.height(), i.spread(), i.name.starts_with("spruce"))).collect(),
            snow_line,
            squares: HashMap::new(),
            settled: None,
            ready: None,
            sun: V3::UP,
            autumn: 1.0,
            bare: false,
            spare: (super::places::ORIGINS as u32..ORIGINS as u32).collect(),
        })
    }

    /// Keep every square within `sight` metres of the eye grown, and forget the ones well beyond it.
    /// In flight a few come into range each second; they are grown one or two to a frame, nearest
    /// first, starting a square's width before they are needed. After a jump all are grown at once, unless
    /// the jump was foretold: `next` is where the camera will be, and how many squares to grow there
    /// with each frame until then.
    pub fn tend(&mut self, eye: V3, next: Option<(V3, usize)>, sun: V3, [autumn, winter]: [f32; 2], sight: f64, bed: &Bed<'_>) {
        let range = sight + SQUARE;
        let bare = winter > 0.5;
        let turned = self.sun != sun || self.autumn != autumn || self.bare != bare;
        (self.sun, self.autumn, self.bare) = (sun, autumn, bare);
        let still = |at: Option<V3>, now: V3| at.is_some_and(|at| (at - now).flat().length() < SQUARE * 0.25);
        // Squares come into range a second before they are needed, so there is no need to look each time.
        let here = !turned && still(self.settled, eye);
        let there = next.is_none_or(|(at, _)| !turned && still(self.ready, at));
        if here && there {
            return;
        }
        let spare = &mut self.spare;
        self.squares.retain(|(i, j), square| {
            let near = |at: V3| away(at, *i, *j) < range + 2.0 * SQUARE;
            let keep = !turned && (near(eye) || next.is_some_and(|(at, _)| near(at)));
            if !keep {
                spare.push(square.origin);
            }
            keep
        });
        if !here {
            self.settled = None;
            let wanted = self.missing(eye, range);
            let now = if wanted.first().is_some_and(|w| w.0 < sight - SQUARE) { wanted.len() } else { wanted.len().div_ceil(40) };
            if self.grow_all(&wanted[..now], bed) && now == wanted.len() {
                self.settled = Some(eye);
            }
        }
        if let Some((at, most)) = next.filter(|_| !there) {
            self.ready = None;
            let wanted = self.missing(at, range);
            let now = wanted.len().min(most);
            if self.grow_all(&wanted[..now], bed) && now == wanted.len() {
                self.ready = Some(at);
            }
        }
    }

    /// Grow the nearest of what is wanted round here and is not there yet, for land that nobody sees yet. False once
    /// all of it is.
    pub fn grow_one(&mut self, eye: V3, sun: V3, [autumn, winter]: [f32; 2], sight: f64, bed: &Bed<'_>) -> bool {
        (self.sun, self.autumn, self.bare) = (sun, autumn, winter > 0.5);
        // The jet flies on meanwhile, and leaves the first of them behind.
        let spare = &mut self.spare;
        self.squares.retain(|(i, j), square| {
            let keep = away(eye, *i, *j) < sight + 3.0 * SQUARE;
            if !keep {
                spare.push(square.origin);
            }
            keep
        });
        let wanted = self.missing(eye, sight + SQUARE);
        !wanted.is_empty() && self.grow_all(&wanted[..1], bed)
    }

    /// Squares within range that have not been grown, nearest first.
    fn missing(&self, eye: V3, range: f64) -> Vec<(f64, i32, i32)> {
        let near = |v: f64| ((v - range) / SQUARE).floor() as i32..=((v + range) / SQUARE).floor() as i32;
        let mut wanted: Vec<(f64, i32, i32)> = near(eye.z)
            .flat_map(|j| near(eye.x).map(move |i| (away(eye, i, j), i, j)))
            .filter(|(d, i, j)| *d < range && !self.squares.contains_key(&(*i, *j)))
            .collect();
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        wanted
    }

    /// False when there is no room for more.
    fn grow_all(&mut self, wanted: &[(f64, i32, i32)], bed: &Bed<'_>) -> bool {
        for (_, i, j) in wanted {
            let Some(origin) = self.spare.pop() else { return false };
            let grown = self.grow(*i, *j, origin, bed);
            self.squares.insert((*i, *j), grown);
        }
        true
    }

    pub fn squares(&self) -> impl Iterator<Item = &Square> {
        self.squares.values()
    }

    fn grow(&self, i: i32, j: i32, origin: u32, bed: &Bed<'_>) -> Square {
        let corner = [i as f64 * SQUARE, j as f64 * SQUARE];
        let mut plants = Vec::new();
        if corner.iter().all(|v| (-NEAR_HALF + 60.0..NEAR_HALF - SQUARE - 60.0).contains(v)) {
            let map = bed.ground.map();
            let clear = bed.built.map_or_else(|| Clear::open(corner), |b| Clear::new(corner, b, map));
            let garden = Garden { plants: self, soil: bed.soil, ground: bed.ground, places: bed.places, clear, corner, origin };
            let across = (SQUARE / APART) as i32;
            for (x, y) in (0..across * across).map(|k| (k % across, k / across)) {
                plants.extend(garden.tree(i * across + x, j * across + y));
            }
            // Along the borders of the old fields, at a finer step.
            let across = if map.northern { 0 } else { (SQUARE / 5.0) as i32 };
            for (x, y) in (0..across * across).map(|k| (k % across, k / across)) {
                // Most ground is nowhere near a border, and one look tells for sixteen steps.
                if x % 4 == 0 && y % 4 == 0 && garden.near_border(i * across + x, j * across + y) {
                    for (dx, dy) in (0..16).map(|k| (k % 4, k / 4)) {
                        plants.extend(garden.row(i * across + x + dx, j * across + y + dy));
                    }
                }
            }
        }
        let reach = |p: &Plant| p.placed.tint[3] & 127;
        plants.sort_by_key(|p| (p.item, core::cmp::Reverse(reach(p))));
        let mut groups: Vec<(usize, Range<usize>)> = Vec::new();
        for (k, p) in plants.iter().enumerate() {
            match groups.last_mut().filter(|g| g.0 == p.item) {
                Some(group) => group.1.end = k + 1,
                None => groups.push((p.item, k..k + 1)),
            }
        }
        let feet = || plants.iter().map(|p| p.placed.at[1] as f64);
        Square {
            corner: V3 { x: corner[0], y: 0.0, z: corner[1] },
            origin,
            low: feet().fold(f64::MAX, f64::min).min(9000.0),
            high: feet().fold(f64::MIN, f64::max).max(-9000.0),
            shades: plants.iter().filter_map(|p| p.shade).collect(),
            placed: plants.into_iter().map(|p| p.placed).collect(),
            groups,
        }
    }
}

/// Metres from the eye to the nearest part of a square, on the level.
fn away(eye: V3, i: i32, j: i32) -> f64 {
    let gap = |v: f64, n: i32| (n as f64 * SQUARE - v).max(v - (n + 1) as f64 * SQUARE).max(0.0);
    let (x, z) = (gap(eye.x, i), gap(eye.z, j));
    (x * x + z * z).sqrt()
}

struct Garden<'a> {
    plants: &'a Plants,
    soil: &'a Soil,
    ground: &'a Ground,
    places: &'a Places,
    clear: Clear,
    corner: [f64; 2],
    origin: u32,
}

/// What the maps say about one spot.
struct Spot {
    forest: f32,
    field: f32,
    water: f32,
    gravel: f32,
    town: f32,
    green: f32,
    steep: f32,
    height: f64,
}

impl Garden<'_> {
    fn look(&self, p: [f64; 2]) -> Spot {
        let [forest, field, water, gravel] = self.soil.cover_at(p[0], p[1]);
        let normal = self.ground.normal(p[0], p[1]);
        Spot {
            forest,
            field,
            water,
            gravel,
            town: self.soil.kinds_at(p[0], p[1])[2],
            green: self.soil.green_at(p[0], p[1]),
            steep: ((1.0 - normal.y * normal.y).max(0.0).sqrt() / normal.y) as f32,
            height: self.ground.height(p[0], p[1]),
        }
    }

    /// The tree or bush, if any, that belongs to one step of the planting grid.
    fn tree(&self, x: i32, y: i32) -> Option<Plant> {
        let pick = |seed: u32| chance(hash(x, y, 900 + seed));
        let p = [(x as f64 + 0.1 + 0.8 * pick(0) as f64) * APART, (y as f64 + 0.1 + 0.8 * pick(1) as f64) * APART];
        if !self.clear.is(p) {
            return None;
        }
        let s = self.look(p);
        if s.water > 0.35 || self.soil.is_wet(p[0], p[1]) || s.height > self.plants.snow_line + 100.0 {
            return None;
        }
        if self.ground.map().northern {
            return self.northern_tree(p, &s, &pick);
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

    /// Spruce and birch, poplar by the rivers, alder and willow thinning out up the slopes.
    fn northern_tree(&self, p: [f64; 2], s: &Spot, pick: &dyn Fn(u32) -> f32) -> Option<Plant> {
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| pair[(pick(12) < 0.5) as usize];
        let stand = |across: f64, seed: u32| chance(hash((p[0] / across).floor() as i32, (p[1] / across).floor() as i32, seed));
        // A tree with no colour for its leaves is drawn without them: see scenery.wgsl.
        let gold = |x: f32| if self.plants.bare { [0.0; 3] } else { on(&NORTHERN_LEAVES, x * self.plants.autumn) };
        let turned = 0.30 + 0.5 * pick(5) + 0.25 * stand(75.0, 5);
        let high = ((s.height as f32 - 350.0) / 350.0).clamp(0.0, 1.0);
        let spruce = ((s.green - 0.25) / 0.5).clamp(0.05, 0.97);
        if s.forest + (pick(3) - 0.5) * 0.35 > 0.5 {
            let (item, scale, color) = if pick(4) < spruce {
                if pick(9) < 0.8 { (one(kinds.spruce), 0.40 + 0.32 * pick(6), NEEDLES) } else { (one(kinds.young_spruce), 1.0 + 0.6 * pick(6), NEEDLES) }
            } else if stand(170.0, 6) < 0.16 {
                (one(kinds.poplar), 0.55 + 0.3 * pick(6), gold(turned * 0.9))
            } else {
                (one(kinds.birch), 0.62 + 0.42 * pick(6), gold(turned))
            };
            let conical = item == kinds.spruce[0] || item == kinds.spruce[1];
            // The land's heights include the canopy: see `tree`.
            let inside = ((s.forest - 0.45) / 0.4).clamp(0.0, 1.0);
            let late = ((pick(10) - FINAL_SHARE) / (1.0 - FINAL_SHARE)).max(0.0);
            return self.plant(p, item, scale * (1.0 - 0.35 * high), color, if conical { 0.42 } else { 0.68 } * inside, 1.0 - (1.0 - DENSE) * late, true);
        }
        let bog = self.soil.kinds_at(p[0], p[1])[3];
        // Bare ground grows nothing, unless it is a town, where every yard has a birch.
        if s.gravel > 0.3 && s.town < 0.3 || s.steep > 1.0 {
            return None;
        }
        let clump = (stand(95.0, 77) - 0.62).max(0.0);
        let likely = 0.006 + 0.30 * clump + 0.5 * (s.forest - 0.12).max(0.0) + 0.11 * s.town + 0.10 * bog * stand(60.0, 78);
        let grown = if s.field > 0.5 { 0.03 } else { 1.0 };
        if pick(2) > likely * grown * (1.0 - high * 0.8) || s.height > 900.0 {
            return None;
        }
        let kind = pick(9);
        let (item, scale, color, reach) = match kind {
            _ if s.town > 0.3 => match kind {
                k if k < 0.40 => (one(kinds.birch), 0.55 + 0.45 * pick(6), gold(turned), 1.0),
                k if k < 0.72 => (one(kinds.spruce), 0.34 + 0.34 * pick(6), NEEDLES, 1.0),
                _ => (one(kinds.bush), 0.5 + 0.5 * pick(6), gold(turned * pick(8)), 0.6),
            },
            // Black spruce in a bog is thin and never tall.
            k if bog > 0.4 && k < 0.75 => (one(kinds.spruce), 0.16 + 0.18 * pick(6), NEEDLES, 0.7),
            k if k < 0.55 => (one(kinds.bush), 0.45 + 0.9 * pick(6) * pick(7), gold(turned * pick(8) * 1.3), 0.55 + 0.25 * pick(6)),
            k if k < 0.80 => (one(kinds.young_spruce), 0.45 + 0.7 * pick(6), NEEDLES, 0.8),
            _ => (one(kinds.birch), 0.35 + 0.5 * pick(6), gold(turned), 1.0),
        };
        self.plant(p, item, scale, color, 0.0, reach, false)
    }

    /// Whether a border passes near the four by four steps that begin here.
    fn near_border(&self, x: i32, y: i32) -> bool {
        nearest_border((x as f64 + 2.0) * 5.0, (y as f64 + 2.0) * 5.0).away < 20.0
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
        let (height, spread, pointed) = self.plants.sizes[item as usize];
        let tall = height * scale;
        if !self.places.free(p, (tall as f64 * 0.25).min(5.0)) {
            return None;
        }
        let bits = hash(p[0] as i32, p[1] as i32, 960);
        let light = 0.62 + 0.62 * chance(bits);
        let ground = self.ground.height(p[0], p[1]) as f32;
        let [r, g, b] = color.map(|v| ((v * light).sqrt() * 255.0) as u8);
        let (east, north) = ((p[0] - self.corner[0]) as f32, (p[1] - self.corner[1]) as f32);
        // A tree that stands deep in a wood throws its shade on its neighbours, not on the ground.
        let shown = tall * (1.0 - sunk);
        let shade = (sunk <= 0.35 && shown > 0.8).then(|| {
            let [e, n] = shadow_end(self.ground, self.plants.sun, p, shown as f64);
            Shade { from: [east, north], to: [(e - self.corner[0]) as f32, (n - self.corner[1]) as f32], half_width: spread * scale, pointed }
        });
        let placed = Placed {
            at: [east, ground - tall * sunk - 0.05, north],
            scale,
            turn: turned((chance(bits.rotate_left(9)) * core::f32::consts::TAU) as f64),
            tint: [r, g, b, seen_from(reach, in_wood)],
            tall,
            origin: self.origin,
        };
        Some(Plant { placed, item: item as usize, shade })
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::bake;
    use guns_world::{Pack, maps, roads::Roads, towns::Towns};

    /// The planting reads the land at half its detail. It has to keep the woods where they are drawn, and out of the
    /// water; roads, runways and houses are kept clear of by other means. See `clear`.
    #[test]
    fn half_the_detail_grows_nearly_the_same_woods() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let kit = Kit::read(&read("scenery/scenery.gws"), false).unwrap();
        // Where people fly low: the photographs, the canyon and the runway; then the base, the city, the river, Palmer and the glacier.
        let valley = [[-39_428.0, -22_322.0], [-42_300.0, -18_900.0], [14_000.0, 36_000.0], [33_000.0, 29_700.0], [-20_000.0, -22_000.0]];
        let north = [[-35_700.0, -6_400.0], [-39_700.0, -10_600.0], [9_200.0, 22_700.0], [3_300.0, 31_800.0], [31_500.0, 12_500.0], [-22_000.0, 30_000.0]];
        for (map, places_flown) in [(&maps::CANYON, &valley[..]), (&maps::ALASKA, &north[..])] {
            let world = read(&format!("world/{}", map.world));
            let pack = Pack::open(&world).unwrap();
            let ground = Ground::read(&pack).unwrap();
            let coarser = bake::coarser_near_heights(&pack).unwrap();
            let mut land = bake::near_land(&pack, &ground, &coarser[0].1).unwrap();
            let [mut cover, mut kinds] = bake::cover_land(&pack).unwrap();
            let kinds = kinds.swap_remove(0).1;
            let bits: Vec<u8> = wet(&cover[0].1).collect();
            let mut soil = |k: usize| Soil { wet: if k == 0 { vec![0; 8] } else { bits.clone() }, green: land[k].1.iter().map(|t| t[GREEN]).collect(), cover: std::mem::take(&mut cover[k].1), kinds: kinds.clone() };
            let (whole, half) = (soil(0), soil(1));
            land.clear();
            assert_eq!((half.cover.len(), half.green.len()), (SIDE * SIDE, SIDE * SIDE));
            let places = Places::new(&kit, &ground, None, None).unwrap();
            let plants = Plants::new(&kit, map.snow_line).unwrap();
            let built = map.roads.zip(map.towns).map(|(r, t)| Built::new(Roads::read(&read(&format!("world/{r}"))).unwrap(), Towns::read(&read(&format!("world/{t}"))).unwrap()));
            let grown = |soil: &Soil, at: &[f64; 2]| {
                let bed = Bed { soil, ground: &ground, places: &places, built: built.as_ref() };
                let first = at.map(|v| (v / SQUARE).floor() as i32);
                let mut all = std::collections::HashMap::new();
                for (i, j) in (-3..=3).flat_map(|i| (-3..=3).map(move |j| (i, j))) {
                    let square = plants.grow(first[0] + i, first[1] + j, 0, &bed);
                    for (item, range) in &square.groups {
                        for p in &square.placed[range.clone()] {
                            let at = [square.corner.x + p.at[0] as f64, square.corner.z + p.at[2] as f64];
                            all.insert(at.map(|v| (v * 10.0) as i64), (*item, at));
                        }
                    }
                }
                all
            };
            for at in places_flown {
                let (a, b) = (grown(&whole, at), grown(&half, at));
                let same = a.iter().filter(|(k, v)| b.get(*k).is_some_and(|w| w.0 == v.0)).count();
                let gone = a.keys().filter(|k| !b.contains_key(*k)).count();
                let new = b.keys().filter(|k| !a.contains_key(*k)).count();
                let swims = |trees: &std::collections::HashMap<_, (usize, [f64; 2])>| trees.values().filter(|(_, p)| whole.cover_at(p[0], p[1])[2] > 0.6).count();
                println!("{} {at:?}: {} plants, {same} the same, {gone} gone, {new} new, {} others; in water {} before and {} now", map.name, a.len(), a.len() - same - gone, swims(&a), swims(&b));
                assert!(same * 10 > a.len() * 7 && gone.abs_diff(new) * 20 < a.len().max(200), "{at:?}");
                assert_eq!(swims(&b), 0, "{at:?}");
            }
        }
    }
}
