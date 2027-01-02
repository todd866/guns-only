//! Every tree, bush and hedge near the eye. The land is divided into squares that grow their plants
//! from the same numbers each time, so a wood is the same wood whenever you come back to it.

use std::collections::HashMap;
use std::ops::Range;

use guns_core::V3;
use guns_world::{Ground, NEAR_HALF};

use super::LandError;
use super::bake::{chance, hash};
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
pub(super) const DENSE: f32 = 0.3;
const FINAL_SHARE: f32 = 0.2;

/// What the shadows on the ground need to know of a plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    /// Foot relative to the square and exposed height. Sun direction belongs to the paint pass.
    pub from: [f32; 2],
    pub shown: f32,
    pub half_width: f32,
    pub pointed: bool,
    pub bush: bool,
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
pub fn tint_channel(map: &guns_world::Map) -> usize {
    if *map == guns_world::maps::PACIFIC { 3 } else { GREEN }
}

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

    pub(super) fn is_wet(&self, east: f64, north: f64) -> bool {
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
    black_spruce: [u8; 2],
    beech: [u8; 2],
    oak: [u8; 2],
    birch: [u8; 2],
    poplar: [u8; 2],
    willow: [u8; 2],
    bush: [u8; 2],
    dead: [u8; 2],
    /// Birch, poplar and a bush with their leaves off.
    bare: [[u8; 2]; 3],
}

/// Charred hillside patches where fire has passed: standing trees turn into blackened dead trunks.
#[derive(Clone, Debug, PartialEq)]
pub struct Burnt {
    /// Center of the hillside patch, east and north.
    pub middle: [f64; 2],
    /// Heading of the patch's long axis, radians.
    pub heading: f64,
    /// Dimensions along and across, metres.
    pub size: [f64; 2],
    /// Cell side, metres.
    pub square: f64,
    pub cols: usize,
    pub rows: usize,
    /// Charred fraction per cell (`0` untouched .. `255` burnt), `a * rows + b`.
    pub char: Vec<u8>,
}

impl Burnt {
    pub fn at(&self, p: [f64; 2]) -> f32 {
        let along = V3::from_heading(self.heading, 0.0);
        let across = guns_core::v3(along.z, 0.0, -along.x);
        let dx = p[0] - self.middle[0];
        let dz = p[1] - self.middle[1];
        let af = (dx * along.x + dz * along.z) / self.square + self.cols as f64 * 0.5;
        let bf = (dx * across.x + dz * across.z) / self.square + self.rows as f64 * 0.5;
        if af < 0.0 || bf < 0.0 || af >= self.cols as f64 || bf >= self.rows as f64 {
            return 0.0;
        }
        let idx = af as usize * self.rows + bf as usize;
        self.char.get(idx).copied().unwrap_or(0) as f32 / 255.0
    }
}

/// Nothing grows nearer than this to ground that is kept clear, so that no bough reaches over it.
pub const KEPT_OFF: f64 = 2.0;

/// Paving or a yard that nothing may grow through: a middle, a compass heading, and half its length and width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    pub middle: [f64; 2],
    pub heading: f64,
    pub half: [f64; 2],
}

impl Kept {
    /// Whether a place is on it, or within `margin` metres of it.
    pub fn holds(&self, p: [f64; 2], margin: f64) -> bool {
        let (s, c) = guns_core::math::sin_cos(self.heading);
        let (dx, dz) = (p[0] - self.middle[0], p[1] - self.middle[1]);
        let along = dx * s + dz * c;
        let across = dx * c - dz * s;
        along.abs() <= self.half[0] + margin && across.abs() <= self.half[1] + margin
    }
}

pub struct Plants {
    pub(super) clearing: Option<([f64;2],[f64;2])>,
    pub(super) specimens: Vec<(usize, [f64; 2], f32, [f32; 3])>,
    /// Ground that stays clear for good: a middle, a heading, and half its length and width, metres.
    pub(super) kept: Vec<Kept>,
    pub(super) burnt: Option<Burnt>,
    kinds: Kinds,
    coast: Option<[u8; 4]>,
    /// Height, half width, whether it is a conifer, lowest mesh vertex y, and whether it is a low bush.
    sizes: Vec<(f32, f32, bool, f32, bool)>,
    snow_line: f64,
    squares: HashMap<(i32, i32), Square>,
    /// Where the eye was when nothing was left to grow.
    settled: Option<V3>,
    /// The same for the place the camera will jump to.
    ready: Option<V3>,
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
/// Quiet autumn palette: deep June/olive green, dull straw, muted yellow-ochre, dry tan/buff, and rare russet.
/// Strong orange and red are reserved for single trees and short localised stretches.
const LEAVES: [Color; 7] = [
    [0.028, 0.052, 0.025], // deep summer/olive green left in the wood
    [0.052, 0.068, 0.028], // olive turning
    [0.098, 0.096, 0.036], // muted olive-straw
    [0.140, 0.122, 0.044], // dull straw yellow
    [0.156, 0.126, 0.036], // quiet dull yellow-ochre
    [0.114, 0.084, 0.042], // dry buff / earthy oak tan
    [0.092, 0.064, 0.036], // weathered dry oak brown
];

/// Real June summer deciduous greens: darker, greyer, and bluer (brighter only where sun shines through).
const SUMMER_LEAVES: [Color; 4] = [
    [0.020, 0.041, 0.022],
    [0.026, 0.049, 0.025],
    [0.032, 0.057, 0.028],
    [0.039, 0.065, 0.030],
];

/// In the north, birch and cottonwood turn in cohesive stretches of pale straw, dull yellow, and olive-green.
const NORTHERN_LEAVES: [Color; 5] = [
    [0.032, 0.054, 0.025],
    [0.092, 0.094, 0.034],
    [0.154, 0.130, 0.040],
    [0.178, 0.142, 0.036],
    [0.132, 0.094, 0.038],
];

/// Smooth 2D stand field (0..1) so trees of a stand belong together in organic curving groves, never hard grid blocks.
fn stand_field(p: [f64; 2], across: f64, seed: u32) -> f32 {
    let x = p[0] / across;
    let y = p[1] / across;
    let cx = x.floor() as i32;
    let cy = y.floor() as i32;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let u = ease((x - cx as f64) as f32);
    let v = ease((y - cy as f64) as f32);
    let at = |dx: i32, dy: i32| chance(hash(cx + dx, cy + dy, seed));
    (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
}

/// 0 is green and 1 is brown.
fn leaf(turned: f32) -> Color {
    on(&LEAVES, turned)
}

/// Stand-cohesive deciduous colour for one tree: mostly straw and dull yellow with green stands left in it,
/// dry buff/tan on steep slopes, warm pale gold along water, and orange/red only as single trees and short stretches.
fn stand_leaf(p: [f64; 2], s: &Spot, autumn: f32, pick: &dyn Fn(u32) -> f32, species_bias: f32) -> Color {
    let summer = on(&SUMMER_LEAVES, (0.55 * stand_field(p, 160.0, 21) + 0.45 * pick(5)).clamp(0.0, 1.0));
    if autumn <= 0.01 {
        return summer;
    }
    // Broad organic grove colour (195 m stands) + medium patch (90 m) + small localised accent stretch (55 m).
    let grove = stand_field(p, 195.0, 31);
    let patch = stand_field(p, 90.0, 47);
    let stretch = stand_field(p, 55.0, 61);
    let dry_slope = ((s.steep - 0.24) * 1.9 + s.gravel * 1.4).clamp(0.0, 1.0);
    // Warm pale straw-gold strictly along real water banks.
    let by_water = (s.water * 9.0).clamp(0.0, 1.0);

    // Most of the gold wood is straw and dull yellow (~50%) with green/olive stands left in it (~32%),
    // dry tan/buff on dry slopes (~11%), and short stretches of muted orange/russet (~7%).
    let stand_mix = 0.72 * grove + 0.28 * patch;
    let mut base = if by_water > 0.30 {
        // Pale straw and soft yellow along water
        mix([0.138, 0.122, 0.044], [0.172, 0.138, 0.036], (0.4 + 0.6 * patch).clamp(0.0, 1.0))
    } else if stand_mix > 0.84 && stretch > 0.56 {
        // Short localised stretch of muted burnt-orange / russet (never whole hillsides!)
        mix([0.132, 0.070, 0.026], [0.148, 0.062, 0.024], (stretch - 0.56) * 2.2)
    } else if dry_slope > 0.38 && grove > 0.44 {
        // Dry buff, tan, and dull ochre on steep/gravelly slopes (earthy, never neon orange!)
        mix([0.118, 0.094, 0.044], [0.104, 0.072, 0.036], (0.3 + 0.7 * patch).clamp(0.0, 1.0))
    } else if stand_mix < 0.33 {
        // Green and olive-turning stand left in the autumn wood!
        on(&LEAVES, 0.02 + 0.26 * (stand_mix / 0.33) + 0.05 * species_bias.max(0.0))
    } else if stand_mix < 0.78 {
        // Broad stretches of straw, dull yellow, and pale olive-gold
        let u = (stand_mix - 0.33) / 0.45;
        let straw = mix([0.102, 0.098, 0.038], [0.156, 0.128, 0.040], u);
        mix(straw, [0.134, 0.118, 0.046], 0.35 * (1.0 - patch))
    } else {
        // Quiet dry buff / weathered bronze-ochre stand
        let u = ((stand_mix - 0.78) / 0.22).clamp(0.0, 1.0);
        on(&LEAVES, 0.56 + 0.40 * u + 0.05 * species_bias)
    };

    // Subtle per-tree variation within the stand, plus single outlier trees (green, burnt orange, or crimson red).
    let jitter = (pick(5) - 0.5) * 0.16;
    let outlier = pick(14);
    if outlier < 0.08 {
        // Single green tree left inside a turned stand
        base = mix(base, [0.028, 0.050, 0.024], 0.80);
    } else if outlier > 0.975 {
        // Rare single muted red / crimson tree
        base = mix(base, [0.124, 0.034, 0.024], 0.80);
    } else if outlier > 0.938 {
        // Rare single burnt-orange tree
        base = mix(base, [0.152, 0.064, 0.022], 0.76);
    } else if outlier > 0.885 {
        // Single pale straw-yellow tree ahead of a green stand
        base = mix(base, [0.162, 0.132, 0.042], 0.74);
    }
    let toned = [
        (base[0] * (1.0 + jitter)).clamp(0.018, 0.22),
        (base[1] * (1.0 + jitter * 0.88)).clamp(0.020, 0.18),
        (base[2] * (1.0 + jitter * 0.65)).clamp(0.018, 0.075),
    ];
    mix(summer, toned, autumn.clamp(0.0, 1.0))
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

    /// Update burnt hillside patches and evict only the squares overlapping them so charred trees regrow cheaply.
    pub fn set_burnt(&mut self, next: Option<Burnt>) {
        if self.burnt == next {
            return;
        }
        let area = next.as_ref().or(self.burnt.as_ref()).map(|b| (b.middle, 0.6 * b.size[0].max(b.size[1]) + 30.0));
        self.burnt = next;
        if let Some((mid, reach)) = area {
            let spare = &mut self.spare;
            self.squares.retain(|(i, j), sq| {
                let cx = (*i as f64 + 0.5) * SQUARE;
                let cz = (*j as f64 + 0.5) * SQUARE;
                let far = (cx - mid[0]).abs().max((cz - mid[1]).abs());
                let keep = far > reach + SQUARE * 0.75;
                if !keep {
                    spare.push(sq.origin);
                }
                keep
            });
            (self.settled, self.ready) = (None, None);
        }
    }

    pub(super) fn refresh_sizes(&mut self, kit: &Kit) {
        self.sizes = kit.items.iter().map(|i| (i.height(), i.spread(), i.name.starts_with("spruce"), i.low[1], i.name.starts_with("bush"))).collect();
    }

    pub fn new(kit: &Kit, snow_line: f64) -> Result<Plants, LandError> {
        let pair = |name: &str| -> Result<[u8; 2], LandError> { Ok([kit.find(&format!("{name}_a"))? as u8, kit.find(&format!("{name}_b"))? as u8]) };
        Ok(Plants {
            clearing:None,
            specimens: Vec::new(),
            kept: Vec::new(),
            burnt: None,
            coast: if let Ok(id) = kit.find("redwood") {
                Some([id as u8, kit.find("yucca")? as u8, kit.find("palm")? as u8, kit.find("bush_sage")? as u8])
            } else { None },
            kinds: Kinds {
                spruce: pair("spruce_tall")?,
                young_spruce: pair("spruce_young")?,
                black_spruce: pair("spruce_black")?,
                beech: pair("beech")?,
                oak: pair("oak")?,
                birch: pair("birch")?,
                poplar: pair("poplar")?,
                willow: pair("willow")?,
                bush: pair("bush")?,
                dead: pair("dead_tree")?,
                bare: [pair("bare birch")?, pair("bare poplar")?, [kit.find("bare willow")? as u8; 2]],
            },
            sizes: kit.items.iter().map(|i| (i.height(), i.spread(), i.name.starts_with("spruce"), i.low[1], i.name.starts_with("bush"))).collect(),
            snow_line,
            squares: HashMap::new(),
            settled: None,
            ready: None,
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
    pub fn tend(&mut self, eye: V3, next: Option<(V3, usize)>, [autumn, winter]: [f32; 2], sight: f64, bed: &Bed<'_>) {
        let range = sight + SQUARE;
        let bare = winter > 0.5;
        let turned = self.autumn != autumn || self.bare != bare;
        (self.autumn, self.bare) = (autumn, bare);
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
    pub fn grow_one(&mut self, eye: V3, [autumn, winter]: [f32; 2], sight: f64, bed: &Bed<'_>) -> bool {
        (self.autumn, self.bare) = (autumn, winter > 0.5);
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
        // Ordinary driving streams just a few squares. Only a large cut
        // (e.g. from the airfield to the rally start) warrants extra cores.
        #[cfg(not(target_arch = "wasm32"))]
        if wanted.len().min(self.spare.len()) >= 48 {
            return self.grow_cut(wanted, bed);
        }
        self.grow_serial(wanted, bed)
    }

    fn grow_serial(&mut self, wanted: &[(f64, i32, i32)], bed: &Bed<'_>) -> bool {
        for &(_, i, j) in wanted {
            let Some(origin) = self.spare.pop() else { return false };
            let grown = self.grow(i, j, origin, bed);
            self.squares.insert((i, j), grown);
        }
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn grow_cut(&mut self, wanted: &[(f64, i32, i32)], bed: &Bed<'_>) -> bool {
        use std::thread;
        let lanes = thread::available_parallelism().map_or(2, |n| n.get().min(3));
        if lanes == 1 { return self.grow_serial(wanted, bed); }
        let count = wanted.len().min(self.spare.len());
        // Allocate the same origins as successive pops. Each worker only
        // reads the ground. Install squares in distance order after joining
        // so scheduling cannot affect draw order or which cells get a slot.
        let grow = |range: Range<usize>| range.map(|k| {
            let (_,i,j) = wanted[k];
            self.grow(i,j,self.spare[self.spare.len()-1-k],bed)
        }).collect::<Vec<_>>();
        let width = count.div_ceil(lanes);
        let batches = thread::scope(|scope| {
            let workers = (width..count).step_by(width).map(|start| {
                let range = start..(start+width).min(count);
                let task = range.clone();
                (range, thread::Builder::new().spawn_scoped(scope, move || grow(task)))
            }).collect::<Vec<_>>();
            let mut batches = vec![grow(0..width)];
            for (range,worker) in workers {
                batches.push(match worker {
                    Ok(handle) => handle.join().expect("vegetation worker"),
                    Err(_) => grow(range),
                });
            }
            batches
        });
        self.spare.truncate(self.spare.len()-count);
        for (&(_,i,j),square) in wanted.iter().zip(batches.into_iter().flatten()) {
            self.squares.insert((i,j),square);
        }
        count == wanted.len()
    }

    pub fn squares(&self) -> impl Iterator<Item = &Square> {
        self.squares.values()
    }

    /// Triangles of full models that would stand on a square metre round the eye, were every tree there drawn in full.
    /// It changes evenly as the eye moves, and needs no memory of the last picture.
    pub(super) fn thickness(&self, eye: V3, kit: &Kit) -> f32 {
        let (mut sum, mut share) = (0.0, 0.0);
        for square in self.squares() {
            let to = square.corner - eye;
            let away2 = (to.x + SQUARE * 0.5).powi(2) + (to.z + SQUARE * 0.5).powi(2);
            let near = (1.0 - away2 / (1.6 * SQUARE).powi(2)).max(0.0).powi(2);
            if near > 0.0 {
                let full: usize = square.groups.iter().map(|(item, rows)| rows.len() * kit.items[*item].spans[0].1 as usize / 3).sum();
                sum += near * full as f64;
                share += near;
            }
        }
        if share > 0.0 { (sum / share / (SQUARE * SQUARE)) as f32 } else { 0.0 }
    }

    fn grow(&self, i: i32, j: i32, origin: u32, bed: &Bed<'_>) -> Square {
        let corner = [i as f64 * SQUARE, j as f64 * SQUARE];
        let mut plants = Vec::new();
        if corner.iter().all(|v| (-NEAR_HALF + 60.0..NEAR_HALF - SQUARE - 60.0).contains(v)) {
            let map = bed.ground.map();
            let mut clear = bed.built.map_or_else(|| Clear::open(corner), |b| Clear::new(corner, b, bed.ground));
            if *map == guns_world::maps::ALASKA {
                for (bottom, top, half) in super::ski::cuts() {
                    // Allow for the planting cell and overhanging branches.
                    clear.strip(bottom, top, half + 8.0);
                }
                // Keep nothing growing within 14 m of the burning shed, and leave the road side open.
                let shed = [-36_705.0, -25_576.2];
                clear.fill(shed, [14.0, 14.0], |p| {
                    let (dx, dz) = (p[0] - shed[0], p[1] - shed[1]);
                    dx * dx + dz * dz < 14.0 * 14.0
                });
                clear.strip(shed, [-36_670.0, -25_536.0], 12.0);
                clear.strip(shed, [-36_684.0, -25_592.0], 10.0);
            }
            if let Some((centre,half)) = self.clearing {
                clear.fill(centre,half,|_|true);
            }
            for k in &self.kept {
                let reach = k.half[0].max(k.half[1]) + KEPT_OFF;
                clear.fill(k.middle, [reach, reach], |p| k.holds(p, KEPT_OFF));
            }
            let garden = Garden { plants: self, soil: bed.soil, ground: bed.ground, places: bed.places, clear, corner, origin };
            let across = (SQUARE / APART) as i32;
            for (x, y) in (0..across * across).map(|k| (k % across, k / across)) {
                plants.extend(garden.tree(i * across + x, j * across + y));
            }
            if let (Some([_,_,palm,_]), Some(built)) = (self.coast,bed.built) {
                let middle = corner.map(|v| v+SQUARE*0.5);
                for b in built.towns.near(middle,SQUARE) {
                    let p = b.at.map(f64::from);
                    if b.build == guns_world::towns::Build::Pylon &&
                        (0..2).all(|k| (corner[k]..corner[k]+SQUARE).contains(&p[k])) {
                        plants.extend(garden.plant(p,palm,0.8+chance(hash(p[0] as i32,p[1] as i32,80))*0.4,
                            [0.11,0.16,0.06],0.,1.,false));
                    }
                }
            }
            // Along the borders of the old fields, at a finer step.
            let across = if map.northern || *map == guns_world::maps::PACIFIC { 0 } else { (SQUARE / 5.0) as i32 };
            for (x, y) in (0..across * across).map(|k| (k % across, k / across)) {
                // Most ground is nowhere near a border, and one look tells for sixteen steps.
                if x % 4 == 0 && y % 4 == 0 && garden.near_border(i * across + x, j * across + y) {
                    for (dx, dy) in (0..16).map(|k| (k % 4, k / 4)) {
                        plants.extend(garden.row(i * across + x + dx, j * across + y + dy));
                    }
                }
            }
            for &(item, p, scale, color) in &self.specimens {
                if (corner[0]..corner[0] + SQUARE).contains(&p[0]) && (corner[1]..corner[1] + SQUARE).contains(&p[1]) {
                    plants.push(garden.specimen(p, item as u8, scale, color));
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

/// Whether an Alaskan tree (matching `Garden::northern_tree` on the 7.5 m planting grid) stands
/// within `clearance` metres of the segment `from..to`. Never cuts or alters any tree.
pub(super) fn has_alaska_tree_near(
    from: [f64; 2],
    to: [f64; 2],
    clearance: f64,
    soil: &Soil,
    ground: &Ground,
    roads: &guns_world::roads::Roads,
    towns: &guns_world::towns::Towns,
) -> bool {
    let min_x = from[0].min(to[0]) - clearance;
    let max_x = from[0].max(to[0]) + clearance;
    let min_z = from[1].min(to[1]) - clearance;
    let max_z = from[1].max(to[1]) + clearance;
    let gx0 = (min_x / APART).floor() as i32 - 1;
    let gx1 = (max_x / APART).ceil() as i32 + 1;
    let gy0 = (min_z / APART).floor() as i32 - 1;
    let gy1 = (max_z / APART).ceil() as i32 + 1;
    let snow_line = ground.map().snow_line;
    for gy in gy0..=gy1 {
        for gx in gx0..=gx1 {
            let pick = |seed: u32| chance(hash(gx, gy, 900 + seed));
            let p = [(gx as f64 + 0.1 + 0.8 * f64::from(pick(0))) * APART, (gy as f64 + 0.1 + 0.8 * f64::from(pick(1))) * APART];
            if guns_world::roads::to_line(p, from, to) >= clearance {
                continue;
            }
            if soil.is_wet(p[0], p[1]) {
                continue;
            }
            let [forest, field, water, gravel] = soil.cover_at(p[0], p[1]);
            let height = ground.height(p[0], p[1]);
            if water > 0.35 || height > snow_line + 100.0 {
                continue;
            }
            let normal = ground.normal(p[0], p[1]);
            let steep = ((1.0 - normal.y * normal.y).max(0.0).sqrt() / normal.y) as f32;
            let town = soil.kinds_at(p[0], p[1])[2];
            let bog = soil.kinds_at(p[0], p[1])[3];
            let would_grow = if forest + (pick(3) - 0.5) * 0.35 > 0.5 {
                true
            } else if gravel > 0.3 && town < 0.3 || steep > 1.0 || height > 900.0 {
                false
            } else {
                let stand = |across: f64, seed: u32| chance(hash((p[0] / across).floor() as i32, (p[1] / across).floor() as i32, seed));
                let clump = (stand(95.0, 77) - 0.62).max(0.0);
                let high = ((height as f32 - 350.0) / 350.0).clamp(0.0, 1.0);
                let likely = 0.006 + 0.30 * clump + 0.5 * (forest - 0.12).max(0.0) + 0.16 * town + 0.10 * bog * stand(60.0, 78);
                let grown = if field > 0.5 { 0.03 } else { 1.0 };
                pick(2) <= likely * grown * (1.0 - high * 0.8)
            };
            if !would_grow {
                continue;
            }
            // Mirrors Clear::new: trees do not grow on roads or within 2 m of buildings.
            let on_building = towns.over(p, 2.0).next().is_some();
            if on_building {
                continue;
            }
            let on_road = roads.near(p, 18.0).into_iter().any(|w| {
                let way = &roads.ways[w];
                if way.tunnel { return false; }
                let verge = match way.kind {
                    guns_world::roads::Kind::Motorway | guns_world::roads::Kind::Trunk | guns_world::roads::Kind::Rail => 11.0,
                    guns_world::roads::Kind::Primary | guns_world::roads::Kind::Secondary => 5.0,
                    guns_world::roads::Kind::Taxiway => 35.0,
                    guns_world::roads::Kind::Track | guns_world::roads::Kind::Service => 1.5,
                    guns_world::roads::Kind::Street => 1.8,
                    _ => 2.5,
                };
                roads.away(w, p) < way.width * 0.5 + verge
            });
            if !on_road {
                return true;
            }
        }
    }
    false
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
#[derive(Clone, Copy)]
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
        if *self.ground.map() == guns_world::maps::PACIFIC {
            return self.coast_tree(p, &s, &pick);
        }
        if self.ground.map().northern {
            return self.northern_tree(p, &s, &pick, self.plants.bare);
        }
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| pair[(pick(12) < 0.5) as usize];
        let stand = |across: f64, seed: u32| chance(hash((p[0] / across).floor() as i32, (p[1] / across).floor() as i32, seed));
        let autumn = self.plants.autumn;
        if s.forest + (pick(3) - 0.5) * 0.35 > 0.5 {
            let by_height = ((s.height as f32 - 700.0) / 400.0).clamp(0.0, 1.0);
            let conifer = by_height * 0.4 + 0.75 * ((s.green - 0.45) / 0.35).clamp(0.0, 1.0);
            let kind = pick(9);
            let (item, scale, color) = if pick(4) < conifer {
                if kind < 0.85 { (one(kinds.spruce), 0.62 + 0.46 * pick(6), NEEDLES) } else { (one(kinds.young_spruce), 1.0 + 0.6 * pick(6), NEEDLES) }
            } else if kind < 0.02 {
                (one(kinds.dead), 0.9 + 0.3 * pick(6), GREY)
            } else if stand(140.0, 6) < 0.22 {
                (one(kinds.birch), 0.65 + 0.55 * pick(6), stand_leaf(p, &s, autumn, &pick, -0.15))
            } else if kind < 0.65 {
                (one(kinds.beech), 0.52 + 0.42 * pick(6), stand_leaf(p, &s, autumn, &pick, 0.0))
            } else {
                (one(kinds.oak), 0.48 + 0.48 * pick(6), stand_leaf(p, &s, autumn, &pick, 0.25))
            };
            let conical = item == kinds.spruce[0] || item == kinds.spruce[1];
            // The land's heights already include the canopy. Inside a wood the stem starts far below
            // them; at its edge the canopy ramps down to the ground, and so does this. A
            // spruce is narrow at the top, so more of it has to show to close the canopy.
            let inside = ((s.forest - 0.45) / 0.4).clamp(0.0, 1.0);
            let late = ((pick(10) - FINAL_SHARE) / (1.0 - FINAL_SHARE)).max(0.0);
            let reach = 1.0 - (1.0 - DENSE) * late;
            return self.plant(p, item, scale, color, if conical { 0.42 } else { 0.36 } * inside, reach, true);
        }
        // Open ground. Seedlings come in clumps, and thickest where a wood is near.
        let clump = (stand(95.0, 77) - 0.70).max(0.0);
        let likely = 0.020 + 0.36 * clump + 0.5 * (s.forest - 0.15).max(0.0) + if s.field < 0.5 { 0.03 } else { 0.0 } + if self.places.is_garden(p) { 0.20 } else { 0.0 };
        if pick(2) > likely * (1.0 - s.gravel) || s.steep > 1.0 {
            return None;
        }
        let kind = pick(9);
        let (item, scale, color, reach) = match kind {
            _ if s.water > 0.05 && kind < 0.5 => (one(kinds.willow), 0.7 + 0.5 * pick(6), stand_leaf(p, &s, autumn, &pick, -0.25), 1.0),
            k if k < 0.62 => (one(kinds.bush), 0.45 + 1.0 * pick(6) * pick(7), stand_leaf(p, &s, autumn, &pick, 0.15), 0.55 + 0.25 * pick(6)),
            k if k < 0.72 => (kinds.birch[1], 0.42 + 0.32 * pick(6), stand_leaf(p, &s, autumn, &pick, -0.10), 0.85),
            k if k < 0.80 => (one(kinds.young_spruce), 0.45 + 0.6 * pick(6), NEEDLES, 0.75),
            k if k < 0.93 => (one(kinds.birch), 0.35 + 0.65 * pick(6), stand_leaf(p, &s, autumn, &pick, -0.15), 1.0),
            k if k < 0.985 => (one(kinds.oak), 0.40 + 0.65 * pick(6), stand_leaf(p, &s, autumn, &pick, 0.25), 1.0),
            _ => (one(kinds.dead), 0.8 + 0.4 * pick(6), GREY, 0.9),
        };
        self.plant(p, item, scale, color, 0.0, reach, false)
    }

    fn coast_tree(&self, p: [f64; 2], s: &Spot, pick: &dyn Fn(u32) -> f32) -> Option<Plant> {
        let zone = 5.0 * s.green + pick(11) - 0.5;
        let [redwood, yucca, palm, sage] = self.plants.coast?;
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| pair[(pick(12) < 0.5) as usize];
        let size = 0.8 + 0.4 * pick(6);
        if s.town > 0.1 {
            // Yards and squares have a tree here and there, of the kinds people plant in that climate.
            if pick(2) > if zone < 4.5 { 0.17 } else { 0.06 } { return None; }
            let kind = pick(9);
            let (item, scale, color) = if zone < 1.0 {
                (one(kinds.spruce), 0.45 * size, NEEDLES)
            } else if zone < 3.0 {
                if kind < 0.30 { (one(kinds.spruce), 0.55 * size, NEEDLES) } else if kind < 0.65 { (one(kinds.birch), 0.62 * size, [0.070, 0.115, 0.034]) } else { (one(kinds.oak), 0.55 * size, [0.052, 0.098, 0.028]) }
            } else if zone < 4.5 && kind > 0.45 * (zone - 3.5).max(0.0) {
                // Palms begin in the south: none stand among the redwoods.
                (one(kinds.oak), 0.48 * size, [0.060, 0.086, 0.026])
            } else {
                (palm, 0.85 * size, [0.12, 0.17, 0.05])
            };
            return self.plant(p, item, scale, color, 0.0, 1.0, false);
        }
        // Trees hold on to a wall wherever there is a ledge, in lines and clumps.
        let ledge = chance(hash((p[0] / 44.0).floor() as i32, (s.height / 26.0).floor() as i32, 81));
        if s.steep > 0.80 + 0.75 * ledge || s.gravel > 0.4 && s.steep < 0.6 { return None; }
        if zone < 0.5 {
            if pick(2) > 0.19 { return None; }
            return self.plant(p, one(kinds.willow), 0.15 * size, [0.12, 0.10, 0.06], 0.0, 0.6, false);
        }
        // Boughs that sweep the ground stand well back from the road. Only the bare trunks of the redwoods come close.
        let beside_road = || [[5.0, 0.0], [-5.0, 0.0], [0.0, 5.0], [0.0, -5.0]].iter().any(|d| !self.clear.is([p[0] + d[0], p[1] + d[1]]));
        if zone < 2.5 && beside_road() { return None; }
        if zone < 1.5 {
            let winter = self.plants.bare && pick(8) < (2.0 - 5.0 * s.green).clamp(0.0, 1.0);
            let snow = Spot { green: 0.69, ..*s };
            return self.northern_tree(p, &snow, pick, winter);
        }
        if zone < 2.5 && pick(3) < s.forest {
            // The wood thins out with distance, as those of the other maps do.
            let late = ((pick(10) - FINAL_SHARE) / (1.0 - FINAL_SHARE)).max(0.0);
            let reach = 1.0 - (1.0 - DENSE) * late;
            return self.plant(p, one(kinds.spruce), 1.25 * size, NEEDLES, 0.0, reach, true);
        }
        if (2.5..3.5).contains(&zone) && pick(3) < s.forest * 0.24 {
            // The big trees stand apart, with smaller ones of other kinds in their shade.
            if pick(3) < s.forest * 0.13 {
                return self.plant(p, redwood, (52.0 + pick(6) * 32.0) / 70.0, NEEDLES, 0.0, 1.0, false);
            }
            return self.plant(p, one(if pick(4) < 0.6 { kinds.young_spruce } else { kinds.spruce }), 0.75 * size, NEEDLES, 0.0, 0.8, false);
        }
        if (3.5..4.5).contains(&zone) && pick(3) < s.forest * 0.28 {
            return self.plant(p, one(kinds.oak), 0.55 * size, [0.05, 0.077, 0.022], 0.0, 1.0, false);
        }
        if zone >= 4.5 && pick(2) < 0.035 {
            return self.plant(p, yucca, 1.8 * size, [0.14, 0.17, 0.06], 0.0, 0.7, false);
        }
        // Scrub on the dry hills stands where the ground is drawn as scrub.
        if (3.3..4.6).contains(&zone) && s.gravel < 0.4 {
            if pick(2) < 0.03 + 0.62 * ((s.field - 0.25) / 0.5).clamp(0.0, 1.0) {
                let grey = pick(8);
                let color = [0.060 + 0.050 * grey, 0.082 + 0.035 * grey, 0.034 + 0.030 * grey];
                return self.plant(p, one(kinds.bush), (0.40 + 0.75 * pick(4) * pick(7)) * size, color, 0.0, 0.55 + 0.45 * pick(13), false);
            }
            return None;
        }
        // Little grows in the shade of the redwoods but fern.
        if (2.5..3.5).contains(&zone) && s.forest > 0.5 && pick(5) > 0.12 { return None; }
        // Nothing green stands in the snow but the spruces.
        if pick(2) < 0.16 && 5.0 * s.green > 1.5 {
            if zone > 4.5 {
                let dry = pick(8);
                let color = [0.092+0.064*dry, 0.112+0.014*dry, 0.081-0.022*dry];
                return self.plant(p, sage, size*(0.70+0.43*pick(12)), color, 0., 0.7, false);
            }
            let color = if zone > 3.4 { [0.085, 0.092, 0.042] } else { [0.050, 0.100, 0.032] };
            return self.plant(p, one(kinds.bush), 0.42 * size, color, 0.0, 0.7, false);
        }
        None
    }

    /// Spruce and birch, poplar by the rivers, alder and willow thinning out up the slopes.
    fn northern_tree(&self, p: [f64; 2], s: &Spot, pick: &dyn Fn(u32) -> f32, bare: bool) -> Option<Plant> {
        let kinds = &self.plants.kinds;
        let one = |pair: [u8; 2]| {
            let of = [kinds.birch, kinds.poplar, kinds.bush].iter().position(|k| *k == pair);
            let pair = of.filter(|_| bare).map_or(pair, |k| kinds.bare[k]);
            pair[(pick(12) < 0.5) as usize]
        };
        let stand = |across: f64, seed: u32| chance(hash((p[0] / across).floor() as i32, (p[1] / across).floor() as i32, seed));
        // A tree with no colour for its leaves is drawn without them: see scenery.wgsl.
        let gold = |x: f32| if bare { [0.0; 3] } else { on(&NORTHERN_LEAVES, x * self.plants.autumn) };
        let turned = 0.22 + 0.22 * pick(5) + 0.56 * stand_field(p, 165.0, 5);
        let high = ((s.height as f32 - 350.0) / 350.0).clamp(0.0, 1.0);
        let spruce = ((s.green - 0.25) / 0.5).clamp(0.05, 0.97);
        let bog = self.soil.kinds_at(p[0], p[1])[3];
        if s.forest + (pick(3) - 0.5) * 0.35 > 0.5 {
            let (item, scale, color) = if pick(4) < spruce {
                if bog > 0.28 || high > 0.42 || stand(120.0, 19) < 0.26 {
                    (one(kinds.black_spruce), 0.62 + 0.44 * pick(6), NEEDLES)
                } else if pick(9) < 0.8 {
                    (one(kinds.spruce), 0.40 + 0.32 * pick(6), NEEDLES)
                } else {
                    (one(kinds.young_spruce), 1.0 + 0.6 * pick(6), NEEDLES)
                }
            } else if stand(170.0, 6) < 0.16 {
                (one(kinds.poplar), 0.55 + 0.3 * pick(6), gold(turned * 0.9))
            } else {
                (one(kinds.birch), 0.62 + 0.42 * pick(6), gold(turned))
            };
            let conical = item == kinds.spruce[0] || item == kinds.spruce[1] || item == kinds.black_spruce[0] || item == kinds.black_spruce[1];
            // The land's heights include the canopy: see `tree`.
            let inside = if self.plants.coast.is_some() { 0.0 } else { ((s.forest - 0.45) / 0.4).clamp(0.0, 1.0) };
            let late = ((pick(10) - FINAL_SHARE) / (1.0 - FINAL_SHARE)).max(0.0);
            return self.plant(p, item, scale * (1.0 - 0.35 * high), color, if conical { 0.42 } else { 0.36 } * inside, 1.0 - (1.0 - DENSE) * late, true);
        }
        // Bare ground grows nothing, unless it is a town, where every yard has a birch.
        if s.gravel > 0.3 && s.town < 0.3 || s.steep > 1.0 {
            return None;
        }
        let clump = (stand(95.0, 77) - 0.62).max(0.0);
        let likely = 0.006 + 0.30 * clump + 0.5 * (s.forest - 0.12).max(0.0) + 0.16 * s.town + 0.10 * bog * stand(60.0, 78);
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
            // Black spruce in a bog is thin, crooked and crowned with a club top.
            k if bog > 0.4 && k < 0.75 => (one(kinds.black_spruce), 0.36 + 0.40 * pick(6), NEEDLES, 0.7),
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

    fn specimen(&self, p: [f64; 2], item: u8, scale: f32, color: Color) -> Plant {
        let (height, spread, pointed, low_y, bush) = self.plants.sizes[item as usize];
        let tall = height * scale;
        let ground = self.ground.height(p[0], p[1]) as f32;
        let foot_y = ground - low_y.max(0.0) * scale - 0.12;
        let [r, g, b] = color.map(|v| (v.clamp(0.0, 1.0).sqrt() * 255.0) as u8);
        let (east, north) = ((p[0] - self.corner[0]) as f32, (p[1] - self.corner[1]) as f32);
        let shade = Some(Shade { from: [east, north], shown: tall, half_width: spread * scale, pointed, bush });
        let placed = Placed { at: [east, foot_y, north], scale, turn: turned(0.4), tint: [r, g, b, seen_from(1.0, false)], tall, origin: self.origin };
        Plant { placed, item: item as usize, shade }
    }

    #[allow(clippy::too_many_arguments)]
    fn plant(&self, p: [f64; 2], item: u8, scale: f32, color: Color, sunk: f32, reach: f32, in_wood: bool) -> Option<Plant> {
        let charred = self.plants.burnt.as_ref().map_or(0.0, |b| b.at(p));
        let (item, color, sunk) = if charred > 0.60 {
            let dead = self.plants.kinds.dead[(hash(p[0] as i32, p[1] as i32, 912) & 1) as usize];
            // Encodes sqrt(0.0005) ~= 0.022 in tint so scenery.wgsl chars bark black without touching normal dead trees (0.0).
            (dead, [0.0005, 0.00045, 0.0004], 0.0)
        } else if charred > 0.20 {
            let t = ((charred - 0.20) / 0.40).clamp(0.0, 1.0);
            (item, mix(color, [0.042, 0.026, 0.015], t), sunk * (1.0 - 0.5 * t))
        } else {
            (item, color, sunk)
        };
        let (height, spread, pointed, low_y, bush) = self.plants.sizes[item as usize];
        // Keep the original clearance so changing season cannot move trees into buildings.
        if !self.places.free(p, ((height * scale) as f64 * 0.25).min(5.0)) {
            return None;
        }
        // The survey includes part of the canopy. Burying that much of a
        // leafless crown leaves disconnected branch tips poking through snow.
        // Fit the whole tree into the exposed height before measuring its
        // footprint, downhill embed, bounds and contact shadow.
        let bare = &self.plants.kinds.bare;
        let (scale, sunk) = if sunk > 0. && (bare[0].contains(&item) || bare[1].contains(&item)) {
            (scale * (1. - sunk), 0.)
        } else { (scale, sunk) };
        let tall = height * scale;
        let bits = hash(p[0] as i32, p[1] as i32, 960);
        let light = 0.62 + 0.62 * chance(bits);
        let (width, turn) = crown(bits, pointed);
        let spread = spread * width;
        let ground = self.ground.height(p[0], p[1]);
        // Measure how far the hillside drops across the plant's footprint so neither bushes nor wide spruces float.
        let radius = if bush { (spread * scale * 0.65).min(1.8) as f64 } else if pointed { (spread * scale * 0.42).min(1.4) as f64 } else { (spread * scale * 0.22).clamp(0.25, 0.9) as f64 };
        let lowest = [(radius, 0.0), (-radius, 0.0), (0.0, radius), (0.0, -radius)]
            .into_iter()
            .map(|(dx, dz)| self.ground.height(p[0] + dx, p[1] + dz))
            .fold(ground, f64::min);
        let max_drop = if bush { tall * 0.32 } else { tall * 0.14 };
        let slope_sink = (ground - lowest).min(max_drop as f64) as f32;
        // Bushes in scenery.gws start slightly above origin; embed their skirt firmly into the soil.
        let base_embed = if bush { (low_y.max(0.0) + 0.14) * scale + 0.06 } else { low_y.max(0.0) * scale + 0.12 };
        let foot_y = ground as f32 - tall * sunk - slope_sink - base_embed;
        // Mix cool spruce tips with warmer yellow-green crowns. Use the
        // tree's position, so colour survives a tile rebuild or LOD change.
        let color = if color == NEEDLES {
            let warm = chance(bits.rotate_left(17));
            [0.024 + 0.013 * warm, 0.049 + 0.012 * warm, 0.036 - 0.012 * warm]
        } else { color };
        let [r, g, b] = color.map(|v| ((v * light).sqrt() * 255.0) as u8);
        let (east, north) = ((p[0] - self.corner[0]) as f32, (p[1] - self.corner[1]) as f32);
        // Include bushes and wood-edge trees so every visible base gets a grounded contact shadow pool.
        let shown = (tall * (1.0 - sunk) - slope_sink * 0.5).max(0.0);
        let shade = (sunk <= 0.65 && shown > 0.25).then_some(Shade {
            from: [east, north], shown, half_width: spread * scale, pointed, bush,
        });
        let placed = Placed {
            at: [east, foot_y, north],
            scale,
            turn,
            tint: [r, g, b, seen_from(reach, in_wood)],
            tall,
            origin: self.origin,
        };
        Some(Plant { placed, item: item as usize, shade })
    }
}

// Pack horizontal scale into the heading so trunk, branches and distant
// stand-ins keep one silhouette without a larger instance stream.
fn crown(bits: u32, pointed: bool) -> (f32, [i16; 2]) {
    let heading = (chance(bits.rotate_left(9)) * core::f32::consts::TAU) as f64;
    let turn = turned(heading);
    if !pointed { return (1.0, turn); }
    // Keep many full skirts with occasional narrow, spire-like spruces.
    let slender = chance(bits.rotate_left(25));
    let width = 1.0 - 0.34 * slender * slender;
    (width, turn.map(|v| (v as f32 * width).round() as i16))
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    core::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::bake;
    use guns_world::{Pack, maps, roads::Roads, towns::Towns};

    #[test]
    fn packed_spruce_width_matches_the_shadow_without_turning_the_tree() {
        let mut extremes = (1.0_f32, 0.0_f32);
        for i in 0..512 {
            let bits = hash(i, -i, 960);
            let (w, packed) = crown(bits, true);
            let (unit, original) = crown(bits, false);
            assert_eq!(unit, 1.0);
            assert_eq!(original, turned((chance(bits.rotate_left(9)) * core::f32::consts::TAU) as f64));
            let [s, c] = packed.map(|x| x as f32 / 32767.0);
            let [a, b] = original.map(|x| x as f32 / 32767.0);
            assert!((s.hypot(c) - w).abs() < 0.0001);
            assert!((a * c - b * s).abs() < 0.0001 && a * s + b * c > 0.0);
            extremes = (extremes.0.min(w), extremes.1.max(w));
        }
        assert!(extremes.0 < 0.71 && extremes.1 > 0.99);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn check_cut(kit: &Kit, bed: &Bed<'_>, snow_line: f64, sites: &[[f64;2]]) {
        use std::time::Instant;
        for (index,&[x,z]) in sites.iter().enumerate() {
            let mut serial = Plants::new(kit,snow_line).unwrap();
            let mut cut = Plants::new(kit,snow_line).unwrap();
            let wanted = serial.missing(guns_core::v3(x,0.,z),1800.+SQUARE);
            assert!(wanted.len()>=48);
            if index==0 {
                // The last square cannot fit. Keep the same nearest subset.
                serial.spare.truncate(53);
                cut.spare.truncate(53);
            }
            let start=Instant::now();
            let done=serial.grow_serial(&wanted,bed);
            let serial_time=start.elapsed();
            let start=Instant::now();
            assert_eq!(cut.grow_all(&wanted,bed),done);
            eprintln!("vegetation {index} cells {} serial {serial_time:?} cut {:?}",cut.squares.len(),start.elapsed());
            assert_eq!(done,index!=0);
            assert_eq!(cut.spare,serial.spare);
            assert_eq!(cut.squares.len(),serial.squares.len());
            for (key,a) in &serial.squares {
                let b=&cut.squares[key];
                assert_eq!((a.origin,a.corner,a.low,a.high),(b.origin,b.corner,b.low,b.high));
                assert_eq!(a.groups,b.groups);
                assert_eq!(a.shades,b.shades);
                assert_eq!(bytemuck::cast_slice::<_,u8>(&a.placed),bytemuck::cast_slice::<_,u8>(&b.placed));
            }
        }
    }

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
            #[cfg(not(target_arch = "wasm32"))]
            if map.northern {
                let bed = Bed { soil:&half, ground:&ground, places:&places, built:built.as_ref() };
                check_cut(&kit,&bed,map.snow_line,places_flown);
            }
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

    /// Bushes and trees on slopes sink into the downhill side rather than floating above the ground, and every
    /// visible bush receives a ground-contact shade.
    #[test]
    fn bushes_and_trees_stay_grounded_with_shade() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let kit = Kit::read(&read("scenery/scenery.gws"), false).unwrap();
        let world = read(&format!("world/{}", maps::ALASKA.world));
        let pack = Pack::open(&world).unwrap();
        let ground = Ground::read(&pack).unwrap();
        let coarser = bake::coarser_near_heights(&pack).unwrap();
        let land = bake::near_land(&pack, &ground, &coarser[0].1).unwrap();
        let [mut cover, mut kinds] = bake::cover_land(&pack).unwrap();
        let bits: Vec<u8> = wet(&cover[0].1).collect();
        let soil = Soil {
            wet: bits,
            green: land[1].1.iter().map(|t| t[GREEN]).collect(),
            cover: std::mem::take(&mut cover[1].1),
            kinds: kinds.swap_remove(0).1,
        };
        let places = Places::new(&kit, &ground, None, None).unwrap();
        let plants = Plants::new(&kit, maps::ALASKA.snow_line).unwrap();
        let bed = Bed { soil: &soil, ground: &ground, places: &places, built: None };
        let bush_ids = [kit.find("bush_a").unwrap(), kit.find("bush_b").unwrap()];
        let mut bushes_checked = 0usize;
        // Sample sloped open/woodland squares around Palmer Butte and Elmendorf.
        for [east, north] in [[4_800.0, 26_200.0], [-35_400.0, -7_350.0]] {
            let (si, sj) = ((east / SQUARE).floor() as i32, (north / SQUARE).floor() as i32);
            for (di, dj) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
                let sq = plants.grow(si + di, sj + dj, 0, &bed);
                for (item, range) in &sq.groups {
                    let low_y = kit.items[*item].low[1];
                    let is_bush = bush_ids.contains(item);
                    for p in &sq.placed[range.clone()] {
                        let at = [sq.corner.x + p.at[0] as f64, sq.corner.z + p.at[2] as f64];
                        let h = ground.height(at[0], at[1]) as f32;
                        // Lowest vertex of the model in world Y must sit below the terrain surface at its foot.
                        assert!(p.at[1] + low_y * p.scale <= h - 0.05, "item {} floats at {at:?}", kit.items[*item].name);
                        if is_bush {
                            bushes_checked += 1;
                        }
                    }
                }
                if bushes_checked > 0 {
                    assert!(sq.shades.iter().any(|s| s.bush) || sq.groups.iter().all(|(i, _)| !bush_ids.contains(i)));
                }
            }
        }
        assert!(bushes_checked > 10, "expected bushes in sample squares, saw {bushes_checked}");

        // At Hilltop, the first fork of a bare tree should stand above the
        // snow and its roots below, even where the survey includes canopy.
        let mut winter = plants;
        winter.bare = true;
        let mut checked = 0;
        let (x,z) = ((-32_095. / SQUARE).floor() as i32, (-18_728. / SQUARE).floor() as i32);
        for i in x-1..=x+1 {
            for j in z-1..=z+1 {
                let sq = winter.grow(i,j,0,&bed);
                for (item, range) in &sq.groups {
                    if !winter.kinds.bare[..2].iter().any(|pair| pair.contains(&(*item as u8))) { continue; }
                    for tree in &sq.placed[range.clone()] {
                        let [east,y,north] = tree.at;
                        let h = ground.height(sq.corner.x + f64::from(east), sq.corner.z + f64::from(north)) as f32;
                        assert!(y < h && y + 0.20 * tree.tall > h, "bare stem at {east}, {north} buried by {} of {} m", h-y, tree.tall);
                        assert!(sq.shades.iter().any(|s| s.from == [east,north] && s.shown > 0.));
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 10, "only {checked} bare trees at Hilltop");
        eprintln!("Hilltop: {checked} bare trees with rooted stems and contact shade");
    }
}
