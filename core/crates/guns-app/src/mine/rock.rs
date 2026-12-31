//! One great rock in open space, and the tunnel bored into it: a single function from a place to how far that place is from
//! the surface, inside or out, and to which way is out. Whatever hits it, shoots into it or draws it asks this function, so
//! what is hit is what is seen.
//!
//! The rock is a long rounded mass with noise at six sizes piled on it, a ridge across it, seven great craters and smaller
//! ones and loose stones scattered on a lattice: at most one thing to a corner of the lattice, found again by its corner. A
//! tunnel is taken out of it from a crater's floor, bending to a cavern. It is all sums of whole numbers and products in
//! double precision, so it is the same on every machine.
//!
//! [`Rock::field`] takes the size of what is asking: a coarse mesh asks with the size of its cells and gets only what it
//! could draw, so that nothing is a spike between two of its samples. A collision asks for everything.

use crate::mine::ship::{Place, Ship};
use crate::mine::table::space as n;
use guns_core::math::{TAU, cos};
use guns_core::{Rng, V3, v3};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// The least of the rock's three half-axes. The ellipsoid's figure is multiplied by it, which leaves it a little short of
/// the truth near the ends of the long axis: the safe side to be short on.
const SHORTEST: f64 = 1_000.0;
/// About the furthest any part of the rock is from its middle. Near the ends of its long axis the rock reaches a little past
/// it, so it is no wall: only a measure of the rock.
#[cfg(test)]
const FURTHEST: f64 = 2_050.0;
/// The most that noise and a crater's lip together add to the smooth mass.
const ROUGH: f64 = 330.0;
/// The most the surface can rise or fall in a metre, counting every lip of every crater that could lie on one place. A pod's
/// way is swept in steps of its distance over this, so nothing is stepped over.
const STEEP: f64 = 10.0;
/// The same for a ray that only asks how far it is to something ahead: it may miss what is thin, and so may be brisker.
const LOOSE: f64 = 3.0;
/// The floor round the mouth of the tunnel is levelled out to this radius, and slopes back into the crater from there.
const APRON: (f64, f64) = (207.0, 105.0);
/// How loose the surface is for a coarse asking: nothing smaller than this many cells is drawn.
const DRAWN: f64 = 3.5;

/// Noise at six sizes: a corner of its lattice every so many metres, and how many metres it moves the surface.
const SIZES: [(f64, f64); 6] = [(1_250.0, 165.0), (560.0, 58.0), (215.0, 20.0), (83.0, 7.5), (31.0, 2.6), (11.5, 0.8)];
/// A ridge: where a coarser noise crosses nothing there is a crest this many metres high, every so many metres.
const RIDGE: (f64, f64) = (700.0, 45.0);
/// The way to the crater the tunnel starts in, from the rock's middle.
const MOUTH_WAY: V3 = v3(0.42, -0.12, 0.9);
/// The twenty-six ways out of a cube's middle: along its edges, over its faces and through its corners.
const WAYS: [V3; 26] = [
    v3(1.0, 0.0, 0.0), v3(-1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, -1.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0),
    v3(1.0, 1.0, 0.0), v3(-1.0, 1.0, 0.0), v3(1.0, -1.0, 0.0), v3(-1.0, -1.0, 0.0), v3(1.0, 0.0, 1.0), v3(-1.0, 0.0, 1.0), v3(1.0, 0.0, -1.0), v3(-1.0, 0.0, -1.0),
    v3(0.0, 1.0, 1.0), v3(0.0, -1.0, 1.0), v3(0.0, 1.0, -1.0), v3(0.0, -1.0, -1.0),
    v3(1.0, 1.0, 1.0), v3(-1.0, 1.0, 1.0), v3(1.0, -1.0, 1.0), v3(-1.0, -1.0, 1.0), v3(1.0, 1.0, -1.0), v3(-1.0, 1.0, -1.0), v3(1.0, -1.0, -1.0), v3(-1.0, -1.0, -1.0),
];

/// A corner of a lattice's own number, -1..1. Whole numbers only go in, so it is the same everywhere.
fn corner(x: i64, y: i64, z: i64, salt: u64) -> f64 {
    ((bits(x, y, z, salt) >> 11) as f64) * (2.0 / (1u64 << 53) as f64) - 1.0
}

/// The same as whole bits, for choosing.
fn bits(x: i64, y: i64, z: i64, salt: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ (z as u64).wrapping_mul(0x1656_67b1_9e37_79f9) ^ salt;
    h = (h ^ (h >> 31)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    h = (h ^ (h >> 27)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^ (h >> 32)
}

/// Smooth noise, -1..1, over a lattice whose corners are one apart. The place is given over the lattice's spacing.
fn noise(x: f64, y: f64, z: f64, salt: u64) -> f64 {
    let (fx, fy, fz) = (x.floor(), y.floor(), z.floor());
    let (tx, ty, tz) = (fade(x - fx), fade(y - fy), fade(z - fz));
    let (cx, cy, cz) = (fx as i64, fy as i64, fz as i64);
    let (c000, c100, c010, c110) = (corner(cx, cy, cz, salt), corner(cx + 1, cy, cz, salt), corner(cx, cy + 1, cz, salt), corner(cx + 1, cy + 1, cz, salt));
    let (c001, c101, c011, c111) = (corner(cx, cy, cz + 1, salt), corner(cx + 1, cy, cz + 1, salt), corner(cx, cy + 1, cz + 1, salt), corner(cx + 1, cy + 1, cz + 1, salt));
    let (x00, x10, x01, x11) = (c000 + tx * (c100 - c000), c010 + tx * (c110 - c010), c001 + tx * (c101 - c001), c011 + tx * (c111 - c011));
    let (y0, y1) = (x00 + ty * (x10 - x00), x01 + ty * (x11 - x01));
    y0 + tz * (y1 - y0)
}

/// A share of the way between two corners that rises from nothing to all, flat at both ends.
fn fade(t: f64) -> f64 {
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// One thing on the surface: a crater, or a loose stone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    /// Its middle.
    at: [f32; 3],
    /// A crater: from its middle to its rim. A stone: its radius.
    wide: f32,
    /// A crater: how deep. A stone: how much of its width it has along `way`.
    deep: f32,
    /// A crater: how high its lip stands.
    lip: f32,
    /// A stone: which way is off the surface it lies on.
    way: [f32; 3],
}

const NOTHING: Spot = Spot { at: [0.0; 3], wide: 0.0, deep: 0.0, lip: 0.0, way: [0.0; 3] };

impl Spot {
    fn place(&self) -> V3 {
        v3(f64::from(self.at[0]), f64::from(self.at[1]), f64::from(self.at[2]))
    }
}

/// What a crater does to the surface at `p`: less in its bowl and more on its lip, nothing past a little beyond the rim.
fn bowl(c: &Spot, p: V3) -> f64 {
    let x = (p - c.place()).length() / f64::from(c.wide);
    if x > 1.3 {
        return 0.0;
    }
    let sunk = if x < 1.0 { (1.0 - x * x) * (1.0 - x * x) } else { 0.0 };
    let s = (x - 1.0) / 0.28;
    let rim = if s.abs() < 1.0 { (1.0 - s * s) * (1.0 - s * s) } else { 0.0 };
    f64::from(c.lip) * rim - f64::from(c.deep) * sunk
}

/// How deep in the bowl of a crater `p` is: all at its middle, nothing at its rim.
fn sunk(c: &Spot, p: V3) -> f64 {
    let x = (p - c.place()).length() / f64::from(c.wide);
    if x < 1.0 { (1.0 - x * x) * (1.0 - x * x) } else { 0.0 }
}

/// What a stone does: a squashed ball, and how far `p` is from being outside it.
fn stone(s: &Spot, p: V3) -> f64 {
    let way = v3(f64::from(s.way[0]), f64::from(s.way[1]), f64::from(s.way[2]));
    let q = p - s.place();
    (q - way * (q.dot(way) * f64::from(s.deep))).length() - f64::from(s.wide)
}

/// Things scattered on a lattice, each filed under the corner nearest to where it is. Nothing reaches further from where
/// it is than half a lattice step, so the eight corners round a place are every one that could matter to it.
struct Lattice {
    step: f64,
    keys: Vec<u64>,
    spots: Vec<Spot>,
    mask: usize,
}

impl Lattice {
    fn empty(step: f64) -> Lattice {
        Lattice { step, keys: vec![0; 4], spots: vec![NOTHING; 4], mask: 3 }
    }

    /// The corner's name in the table. Nothing at all is 0.
    fn key(x: i64, y: i64, z: i64) -> u64 {
        (((x + 512) as u64) << 20 | ((y + 512) as u64) << 10 | (z + 512) as u64) + 1
    }

    fn slot(&self, key: u64) -> usize {
        let mut at = ((key.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 20) as usize) & self.mask;
        while self.keys[at] != 0 && self.keys[at] != key {
            at = (at + 1) & self.mask;
        }
        at
    }

    /// A table from what was kept, each under the corner nearest it, with room for twice as much again.
    fn filled(step: f64, kept: Vec<Spot>) -> Lattice {
        let mut room = 4;
        while room < kept.len() * 2 {
            room *= 2;
        }
        let mut lattice = Lattice { step, keys: vec![0; room], spots: vec![NOTHING; room], mask: room - 1 };
        for spot in kept {
            let node = spot.place() * (1.0 / step);
            let key = Lattice::key(node.x.round() as i64, node.y.round() as i64, node.z.round() as i64);
            let at = lattice.slot(key);
            (lattice.keys[at], lattice.spots[at]) = (key, spot);
        }
        lattice
    }

    /// Everything whose corner is one of the eight round `p`.
    fn near<'a>(&'a self, p: V3) -> impl Iterator<Item = &'a Spot> + 'a {
        // The two corners either side of `p` on each axis. Where `p` is exactly on a corner the one before it is taken for
        // the first, so that there are always two and never the same one twice.
        let side = |v: f64| ((v - 1.0).ceil() as i64, (v - 1.0).ceil() as i64 + 1);
        let (xs, ys, zs) = (side(p.x / self.step), side(p.y / self.step), side(p.z / self.step));
        (0..8).into_iter().filter_map(move |k| {
            let pick = |pair: (i64, i64), bit: u32| if k >> bit & 1 == 0 { pair.0 } else { pair.1 };
            let key = Lattice::key(pick(xs, 0), pick(ys, 1), pick(zs, 2));
            let at = self.slot(key);
            (self.keys[at] == key).then_some(&self.spots[at])
        })
    }
}

/// One length of the tunnel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bore {
    /// Where it begins.
    pub at: V3,
    /// The way it runs, and how long it is.
    pub along: V3,
    pub length: f64,
    /// A way across it, square to `along`.
    pub across: V3,
    /// How far along the tunnel it begins, from the mouth.
    pub far: f64,
    /// How wide it is where it begins and where it ends.
    pub wide: f64,
    pub wide_to: f64,
}

/// One length of the tunnel as it is nearest to a place: how far along it that is, and where the place is across it.
#[derive(Clone, Copy)]
struct Cut {
    far: f64,
    wide: f64,
    across: V3,
}

/// A smooth spherical cavity carved into the asteroid by a mining beam or blasting charge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carve {
    pub pos: V3,
    pub radius: f64,
}

/// A pod's meeting with the rock: how hard, in m/s, where, and which way the rock faced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    pub hard: f64,
    pub at: V3,
    pub out: V3,
}

/// The less of two, with the corner between them rounded off over `round` metres.
fn soft_least(a: f64, b: f64, round: f64) -> f64 {
    let h = (0.5 + 0.5 * (b - a) / round).clamp(0.0, 1.0);
    b + (a - b) * h - round * h * (1.0 - h)
}

type Cuts = (Vec<(u8, u8)>, V3, [usize; 3]);

#[derive(Clone)]
struct RockTemplate {
    seed: u64,
    salt: u64,
    great: Vec<Spot>,
    broad: Arc<Lattice>,
    middling: Arc<Lattice>,
    small: Arc<Lattice>,
    fine: Arc<Lattice>,
    bores: Vec<Bore>,
    cuts: Arc<Cuts>,
    mouth: V3,
    mouth_out: V3,
    far_mouth: (V3, V3),
    cavern: V3,
    cavern_wide: f64,
    caverns: [(V3, f64); 3],
    hollow_box: (V3, V3),
    belt: [(V3, f64); 4],
}

impl RockTemplate {
    fn instantiate(&self) -> Rock {
        Rock {
            seed: self.seed,
            salt: self.salt,
            great: self.great.clone(),
            broad: Arc::clone(&self.broad),
            middling: Arc::clone(&self.middling),
            small: Arc::clone(&self.small),
            fine: Arc::clone(&self.fine),
            bores: self.bores.clone(),
            cuts: Arc::clone(&self.cuts),
            mouth: self.mouth,
            mouth_out: self.mouth_out,
            far_mouth: self.far_mouth,
            cavern: self.cavern,
            cavern_wide: self.cavern_wide,
            caverns: self.caverns,
            hollow_box: self.hollow_box,
            belt: self.belt,
            has_carves: AtomicBool::new(false),
            has_dirty: AtomicBool::new(false),
            carves: RwLock::new(Vec::new()),
            carve_box: RwLock::new(None),
            dirty_boxes: Mutex::new(Vec::new()),
        }
    }
}

pub struct Rock {
    seed: u64,
    /// What tells this rock from another with another seed: every draw of noise and of what lies on the surface is salted
    /// with it.
    salt: u64,
    great: Vec<Spot>,
    /// Craters in three sizes, on lattices 384, 192 and 48 metres apart, and then stones and the smallest craters on one
    /// 12 metres apart.
    broad: Arc<Lattice>,
    middling: Arc<Lattice>,
    small: Arc<Lattice>,
    fine: Arc<Lattice>,
    /// The tunnel from its mouth, piece by piece.
    pub bores: Vec<Bore>,
    /// Which pieces of the tunnel can be nearest to each cell of a coarse grid over it.
    cuts: Arc<Cuts>,
    /// Where the mouth is, and the way out of it.
    pub mouth: V3,
    pub mouth_out: V3,
    /// Where the far exit of the through-shaft opens on the opposite side, and the way out of it.
    pub far_mouth: (V3, V3),
    /// The middle of the primary cavern and its mean radius.
    pub cavern: V3,
    pub cavern_wide: f64,
    /// All three caverns along the through-shaft: `(centre, mean_radius)`.
    pub caverns: [(V3, f64); 3],
    /// Conservative axis-aligned box around every bore and cavern so exterior queries skip the interior in O(1).
    hollow_box: (V3, V3),
    belt: [(V3, f64); 4],
    /// Live smooth player-carved cavities (zero lock overhead while `has_carves` is false).
    has_carves: AtomicBool,
    has_dirty: AtomicBool,
    carves: RwLock<Vec<Carve>>,
    carve_box: RwLock<Option<(V3, V3)>>,
    dirty_boxes: Mutex<Vec<(V3, V3)>>,
}

impl Rock {
    /// Which rock this is.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Carve a smooth rounded cavity into the rock and mark overlapping octree chunks dirty for background re-meshing.
    pub fn carve(&self, pos: V3, radius: f64) -> bool {
        let r = radius.clamp(3.0, 18.0);
        let mut carves = self.carves.write().unwrap();
        if carves.len() >= 512 {
            return false;
        }
        if carves.iter().any(|c| (c.pos - pos).length_sq() < (r * 0.35) * (r * 0.35) && c.radius >= r * 0.9) {
            return false;
        }
        carves.push(Carve { pos, radius: r });
        let pad = r + 12.0;
        let bmin = v3(pos.x - pad, pos.y - pad, pos.z - pad);
        let bmax = v3(pos.x + pad, pos.y + pad, pos.z + pad);
        let mut cb = self.carve_box.write().unwrap();
        *cb = Some(match *cb {
            None => (bmin, bmax),
            Some((lo, hi)) => (
                v3(lo.x.min(bmin.x), lo.y.min(bmin.y), lo.z.min(bmin.z)),
                v3(hi.x.max(bmax.x), hi.y.max(bmax.y), hi.z.max(bmax.z)),
            ),
        });
        drop(cb);
        drop(carves);
        self.has_carves.store(true, Ordering::Release);
        self.dirty_boxes.lock().unwrap().push((bmin, bmax));
        self.has_dirty.store(true, Ordering::Release);
        true
    }

    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn cuts(&self) -> Vec<Carve> { self.carves.read().unwrap().clone() }

    pub fn carve_count(&self) -> usize {
        if !self.has_carves.load(Ordering::Relaxed) {
            return 0;
        }
        self.carves.read().unwrap().len()
    }

    /// 0..1 sheen indicating freshly mined rock near a player-carved cavity.
    pub fn carved_sheen(&self, p: V3) -> f32 {
        if !self.has_carves.load(Ordering::Acquire) {
            return 0.0;
        }
        let Some((lo, hi)) = *self.carve_box.read().unwrap() else { return 0.0 };
        if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y || p.z < lo.z || p.z > hi.z {
            return 0.0;
        }
        let carves = self.carves.read().unwrap();
        let mut best = 0.0_f64;
        for c in carves.iter() {
            let d = (p - c.pos).length();
            if d < c.radius + 7.5 {
                let s = ((c.radius + 7.5 - d) / 7.5).clamp(0.0, 1.0);
                best = best.max(s);
            }
        }
        best as f32
    }

    fn carve_sdf(&self, p: V3) -> f64 {
        if !self.has_carves.load(Ordering::Acquire) {
            return f64::MAX;
        }
        let Some((lo, hi)) = *self.carve_box.read().unwrap() else { return f64::MAX };
        if p.x < lo.x || p.x > hi.x || p.y < lo.y || p.y > hi.y || p.z < lo.z || p.z > hi.z {
            return f64::MAX;
        }
        let carves = self.carves.read().unwrap();
        let mut best = f64::MAX;
        for c in carves.iter() {
            let cd = (p - c.pos).length() - c.radius;
            if best == f64::MAX {
                best = cd;
            } else {
                best = soft_least(best, cd, 1.8);
            }
        }
        best
    }

    /// West hoist, ice gallery, east vent and the crosscut back to the main shaft.
    pub fn works(&self) -> [V3; 8] {
        let n = self.mouth_out;
        let f = -self.bores[0].across.reject(n).unit();
        let r = n.cross(f);
        let at = |x, y, z| self.mouth + r * x + f * y + n * z;
        [at(-102., 95., 45.), at(-102., 95., -42.), at(-115., 148., -108.),
         at(0., 172., -137.), at(106., 144., -92.), at(112., 90., -34.),
         at(112., 90., 45.), at(0., 0., -208.)]
    }

    pub fn new(seed: u64) -> Rock {
        // The Apple warm-up and a pilot entering immediately may request the launch rock together.
        static LAUNCH: Mutex<()> = Mutex::new(());
        let _launch = (seed == 1).then(|| LAUNCH.lock().unwrap());
        static CACHE: OnceLock<Mutex<Vec<RockTemplate>>> = OnceLock::new();
        let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
        if let Some(hit) = cache.lock().unwrap().iter().find(|t| t.seed == seed) {
            return hit.instantiate();
        }
        let rock = Rock::build_fresh(seed);
        let tmpl = RockTemplate {
            seed: rock.seed,
            salt: rock.salt,
            great: rock.great.clone(),
            broad: Arc::clone(&rock.broad),
            middling: Arc::clone(&rock.middling),
            small: Arc::clone(&rock.small),
            fine: Arc::clone(&rock.fine),
            bores: rock.bores.clone(),
            cuts: Arc::clone(&rock.cuts),
            mouth: rock.mouth,
            mouth_out: rock.mouth_out,
            far_mouth: rock.far_mouth,
            cavern: rock.cavern,
            cavern_wide: rock.cavern_wide,
            caverns: rock.caverns,
            hollow_box: rock.hollow_box,
            belt: rock.belt,
        };
        let mut list = cache.lock().unwrap();
        if !list.iter().any(|t| t.seed == seed) {
            if list.len() >= 4 {
                list.remove(0);
            }
            list.push(tmpl);
        }
        rock
    }

    fn build_fresh(seed: u64) -> Rock {
        let mut rng = Rng::stream(seed, "rock", 0);
        let mut rock = Rock {
            seed,
            salt: seed ^ 0x600d_5eed_600d_5eed,
            great: Vec::new(),
            broad: Arc::new(Lattice::empty(384.0)),
            middling: Arc::new(Lattice::empty(192.0)),
            small: Arc::new(Lattice::empty(48.0)),
            fine: Arc::new(Lattice::empty(12.0)),
            bores: Vec::new(),
            cuts: Arc::new((Vec::new(), V3::ZERO, [0; 3])),
            mouth: V3::ZERO,
            mouth_out: V3::ZERO,
            far_mouth: (V3::ZERO, -V3::UP),
            cavern: V3::ZERO,
            cavern_wide: 0.5 * n::CAVERN_ACROSS,
            caverns: [(V3::ZERO, 0.5 * n::CAVERN_ACROSS); 3],
            hollow_box: (V3::ZERO, V3::ZERO),
            belt: [(V3::ZERO,0.);4],
            has_carves: AtomicBool::new(false),
            has_dirty: AtomicBool::new(false),
            carves: RwLock::new(Vec::new()),
            carve_box: RwLock::new(None),
            dirty_boxes: Mutex::new(Vec::new()),
        };
        // The crater the tunnel is in comes first. The rest are spread by the seed, none near another.
        let mut ways = vec![MOUTH_WAY.unit()];
        for _ in 0..6 {
            let mut way = MOUTH_WAY;
            for _ in 0..40 {
                way = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(V3::UP);
                if ways.iter().all(|w| w.angle_to(way) > 0.6) {
                    break;
                }
            }
            ways.push(way);
        }
        for way in &ways {
            let wide = if rock.great.is_empty() { 430.0 } else { rng.range(240.0, 520.0) };
            rock.great.push(Spot { at: (*way * rock.radius(*way)).to_f32(), wide: wide as f32, deep: (wide * if rock.great.is_empty() { 0.22 } else { rng.range(0.17, 0.25) }) as f32, lip: (wide * 0.035) as f32, way: [0.0; 3] });
        }
        // The mouth is in the middle of that crater's floor. The haulage shaft runs in from it, bends to the main 600 m
        // cavern, then continues right through the asteroid via two more deep caverns to an exit on the far side.
        let out = ways[0];
        let mouth = out * (rock.surface(out) - 2.0);
        let along = (V3::RIGHT - out * out.x).unit();
        let side = out.cross(along).unit();
        let cavern = mouth - out * 760.0 + along * 520.0;
        let cavern_1 = -out * 140.0 - along * 200.0 - side * 120.0;
        let cavern_2 = -out * 520.0 - along * 460.0 + side * 180.0;
        let far_out = (-out - along * 0.55 + side * 0.14).unit();
        let far_mouth = far_out * (rock.surface(far_out) - 2.0);
        let caverns = [(cavern, 0.5 * n::CAVERN_ACROSS), (cavern_1, 220.0), (cavern_2, 190.0)];

        let mut push_leg = |points: &[V3], every: usize, widen_end: f64, far: &mut f64, across: &mut V3| {
            let line = spline(points, every);
            let count = (line.len() - 1) as f64;
            for k in 0..line.len() - 1 {
                let run = line[k + 1] - line[k];
                let length = run.length();
                let run = run.unit_or(-out);
                *across = if rock.bores.is_empty() {
                    (V3::UP - run * run.y).unit_or(V3::RIGHT)
                } else {
                    (*across - run * across.dot(run)).unit_or(V3::UP)
                };
                rock.bores.push(Bore {
                    at: line[k],
                    along: run,
                    length,
                    across: *across,
                    far: *far,
                    wide: 0.5 * n::TUNNEL * (1.0 + widen_end * k as f64 / count),
                    wide_to: 0.5 * n::TUNNEL * (1.0 + widen_end * (k + 1) as f64 / count),
                });
                *far += length;
            }
        };
        let (mut far, mut across) = (0.0, V3::UP);
        // Leg 1: crater mouth to primary 600 m cavern (unchanged geometry).
        push_leg(
            &[mouth + out * 60.0, mouth - out * 240.0, mouth - out * 520.0 + along * 110.0, mouth - out * 700.0 + along * 300.0, cavern],
            12,
            0.05,
            &mut far,
            &mut across,
        );
        // Leg 2: primary cavern through a bending haulage bore to the deep core cavern (440 m).
        let c01_dir = (cavern_1 - cavern).unit();
        let c01_mid = (cavern + cavern_1) * 0.5 + side * 150.0 - out * 95.0;
        let c01_far = cavern_1 - c01_dir * 210.0 - side * 55.0 + out * 45.0;
        push_leg(&[cavern + c01_dir * 250.0 + side * 40.0, c01_mid, c01_far, cavern_1], 7, 0.0, &mut far, &mut across);
        // Leg 3: core cavern to far-side cavern (380 m).
        let c12_mid = (cavern_1 + cavern_2) * 0.5 - out * 85.0 + along * 50.0;
        push_leg(&[cavern_1, c12_mid, cavern_2], 10, 0.0, &mut far, &mut across);
        // Leg 4: far-side cavern out through the opposite wall into open space.
        let c2f_mid = (cavern_2 + far_mouth) * 0.5 + side * 75.0;
        push_leg(&[cavern_2, c2f_mid, far_mouth - far_out * 170.0, far_mouth + far_out * 60.0], 8, 0.04, &mut far, &mut across);

        (rock.mouth, rock.mouth_out, rock.far_mouth, rock.cavern, rock.caverns) = (mouth, out, (far_mouth, far_out), cavern, caverns);
        let (mut lo, mut hi) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
        let mut grow = |p: V3, pad: f64| {
            lo = v3(lo.x.min(p.x - pad), lo.y.min(p.y - pad), lo.z.min(p.z - pad));
            hi = v3(hi.x.max(p.x + pad), hi.y.max(p.y + pad), hi.z.max(p.z + pad));
        };
        for b in &rock.bores {
            let pad = 0.5 * n::TUNNEL + 36.0;
            grow(b.at, pad);
            grow(b.at + b.along * b.length, pad);
        }
        for &(c, r) in &rock.caverns {
            grow(c, r * 1.35 + 36.0);
        }
        for p in rock.works() { grow(p, 90.0); }
        rock.hollow_box = (lo, hi);
        let f = -rock.bores[0].across.reject(out).unit();
        let right = out.cross(f);
        rock.belt = [(-242.,290.,115.,61.), (-145.,346.,91.,25.), (191.,355.,124.,48.), (257.,285.,94.,28.)]
            .map(|(x,y,z,r)| (mouth + right*x + f*y + out*z, r));
        rock.cuts = Arc::new(rock.grid());
        // Craters in three sizes and then stones and the smallest craters, each where a corner of a lattice is near the
        // surface and each small enough to reach no further than half way to the next corner.
        let shell = rock.shell();
        let crater = |rock: &Rock, x: i64, y: i64, z: i64, step: f64, rim: f64| {
            let at = rock.placed(x, y, z, step);
            Spot { at: at.to_f32(), wide: rim as f32, deep: (0.2 * rim * (0.8 + 0.4 * rock.draw(x, y, z, 2))) as f32, lip: (0.035 * rim) as f32, way: [0.0; 3] }
        };
        let kept = shell.iter().filter(|(x, y, z, near)| x % 8 == 0 && y % 8 == 0 && z % 8 == 0 && near.abs() < 120.0 && rock.wanted(*x, *y, *z, 0.7, 220.0, 0)).map(|(x, y, z, _)| crater(&rock, *x, *y, *z, 384.0, 74.0 + 71.0 * rock.draw(*x, *y, *z, 1))).collect();
        rock.broad = Arc::new(Lattice::filled(384.0, kept));
        let kept = shell.iter().filter(|(x, y, z, near)| x % 4 == 0 && y % 4 == 0 && z % 4 == 0 && near.abs() < 70.0 && rock.wanted(*x, *y, *z, 0.7, 170.0, 1)).map(|(x, y, z, _)| crater(&rock, *x, *y, *z, 192.0, 36.0 + 36.0 * rock.draw(*x, *y, *z, 1))).collect();
        rock.middling = Arc::new(Lattice::filled(192.0, kept));
        let kept = shell.iter().filter(|(_, _, _, near)| near.abs() < 30.0).filter(|(x, y, z, _)| rock.wanted(*x, *y, *z, 0.5, 110.0, 2)).map(|(x, y, z, _)| crater(&rock, *x, *y, *z, 48.0, 6.0 + 11.0 * rock.draw(*x, *y, *z, 1))).collect();
        rock.small = Arc::new(Lattice::filled(48.0, kept));
        let fine_slice = |rock: &Rock, slice: &[(i64, i64, i64, f64)]| {
            let mut local = Vec::new();
            for (x, y, z, near) in slice {
                if near.abs() >= 70.0 {
                    continue;
                }
                for ix in 0..4 {
                    for iy in 0..4 {
                        for iz in 0..4 {
                            let (a, b, c) = (x * 4 + ix, y * 4 + iy, z * 4 + iz);
                            let stone = rock.wanted(a, b, c, 0.08, 80.0, 3);
                            let little = rock.wanted(a, b, c, 0.22, 80.0, 4);
                            if !stone && !little {
                                continue;
                            }
                            let node = v3(a as f64, b as f64, c as f64) * 12.0;
                            // Only a corner near the surface itself has anything on it.
                            if rock.base(node, 16.0).abs() >= 30.0 {
                                continue;
                            }
                            let place = node.unit() * rock.surface_by(node, 16.0);
                            local.push(if stone {
                                let pick = rock.draw(a, b, c, 5);
                                Spot { at: place.to_f32(), wide: (0.6 + 3.4 * pick * pick) as f32, deep: (0.45 + 0.5 * rock.draw(a, b, c, 6)) as f32, lip: 0.0, way: place.unit().to_f32() }
                            } else {
                                let rim = 1.2 + 3.2 * rock.draw(a, b, c, 5);
                                Spot { at: place.to_f32(), wide: rim as f32, deep: (0.2 * rim * (0.8 + 0.4 * rock.draw(a, b, c, 6))) as f32, lip: (0.035 * rim) as f32, way: [0.0; 3] }
                            });
                        }
                    }
                }
            }
            local
        };
        #[cfg(not(target_arch = "wasm32"))]
        let kept = {
            let n_threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
            let chunk = shell.len().div_ceil(n_threads).max(1);
            let rock_ref = &rock;
            let parts: Vec<Vec<Spot>> = std::thread::scope(|s| {
                let handles: Vec<_> = shell.chunks(chunk).map(|sl| s.spawn(move || fine_slice(rock_ref, sl))).collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            parts.into_iter().flatten().collect()
        };
        #[cfg(target_arch = "wasm32")]
        let kept = fine_slice(&rock, &shell);
        rock.fine = Arc::new(Lattice::filled(12.0, kept));
        rock
    }

    /// Every corner of a lattice 48 metres apart that is within reach of the surface, and how far it is from it.
    fn shell(&self) -> Vec<(i64, i64, i64, f64)> {
        let shell_x = |x_start: i64, x_end: i64| {
            let mut local = Vec::new();
            for x in x_start..x_end {
                for y in -30..30 {
                    for z in -35..35 {
                        let at = v3(x as f64, y as f64, z as f64) * 48.0;
                        if self.smooth(at).abs() > ROUGH + 50.0 {
                            continue;
                        }
                        local.push((x, y, z, self.base(at, 0.0)));
                    }
                }
            }
            local
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let n_threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
            let total = 92_i64;
            let step = ((total + n_threads as i64 - 1) / n_threads as i64).max(1);
            let parts: Vec<Vec<(i64, i64, i64, f64)>> = std::thread::scope(|s| {
                let mut handles = Vec::new();
                let mut x = -46_i64;
                while x < 46 {
                    let end = (x + step).min(46);
                    handles.push(s.spawn(move || shell_x(x, end)));
                    x = end;
                }
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            parts.into_iter().flatten().collect()
        }
        #[cfg(target_arch = "wasm32")]
        {
            shell_x(-46, 46)
        }
    }

    /// Whether the corner `x, y, z` of a 48 metre lattice has something of kind `which` on it: one in `share` of them
    /// have, and none within `clear` of either shaft mouth.
    fn wanted(&self, x: i64, y: i64, z: i64, share: f64, clear: f64, which: u64) -> bool {
        if ((bits(x, y, z, self.salt ^ (0x5eed + which)) >> 11) as f64) * (1.0 / (1u64 << 53) as f64) >= share {
            return false;
        }
        let at = v3(x as f64, y as f64, z as f64) * 48.0;
        let c2 = clear * clear;
        (at - self.mouth).length_sq() >= c2 && (at - self.far_mouth.0).length_sq() >= c2
    }

    /// A draw, 0..1, that belongs to the corner.
    fn draw(&self, x: i64, y: i64, z: i64, which: u64) -> f64 {
        ((bits(x, y, z, self.salt ^ (0x5eee + which)) >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }

    /// Where a line from the middle through the corner of a lattice meets the surface.
    fn placed(&self, x: i64, y: i64, z: i64, step: f64) -> V3 {
        let at = v3(x as f64, y as f64, z as f64) * step;
        at.unit() * self.surface_by(at, 16.0)
    }

    /// Where the smooth mass is along a line from its middle: how far it is to it.
    fn radius(&self, way: V3) -> f64 {
        let (x, y, z) = (way.x / n::AXES[0], way.y / n::AXES[1], way.z / n::AXES[2]);
        1.0 / (x * x + y * y + z * z).sqrt()
    }

    /// How far `p` is from the smooth mass, outside it or in: radial distance from the ellipsoid, so moving a metre outward
    /// increases it by a metre along every axis.
    fn smooth(&self, p: V3) -> f64 {
        let r = p.length();
        if r < 1e-9 {
            return -SHORTEST;
        }
        let (x, y, z) = (p.x / n::AXES[0], p.y / n::AXES[1], p.z / n::AXES[2]);
        r - r / (x * x + y * y + z * z).sqrt()
    }

    /// How far it is from the middle to the surface along a line through `at`, great craters and all. Four steps toward it,
    /// each by how far off it is over how fast the rock grows that way.
    pub fn surface(&self, at: V3) -> f64 {
        self.surface_by(at, 0.0)
    }

    fn surface_by(&self, at: V3, cell: f64) -> f64 {
        let way = at.unit();
        let slope = 2.0;
        let mut r = self.radius(way);
        for _ in 0..7 {
            let off = self.base(way * r, cell);
            if off.abs() < 0.02 {
                return r;
            }
            r -= off / slope;
        }
        // Where that would not come right, the two sides of it are closed in on instead.
        let (mut low, mut high) = (r - 60.0, r + 60.0);
        for _ in 0..22 {
            let mid = 0.5 * (low + high);
            if self.base(way * mid, cell) < 0.0 { low = mid } else { high = mid }
        }
        0.5 * (low + high)
    }

    /// A grid of 64 m cells over the tunnel, each saying which pieces of it can be nearest anywhere in that cell.
    fn grid(&self) -> (Vec<(u8, u8)>, V3, [usize; 3]) {
        const CELL: f64 = 64.0;
        let (low, high) = self.bores.iter().fold((v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN)), |(a, b), bore| {
            let end = bore.at + bore.along * bore.length;
            (
                v3(a.x.min(bore.at.x).min(end.x), a.y.min(bore.at.y).min(end.y), a.z.min(bore.at.z).min(end.z)),
                v3(b.x.max(bore.at.x).max(end.x), b.y.max(bore.at.y).max(end.y), b.z.max(bore.at.z).max(end.z)),
            )
        });
        let low = low - v3(CELL, CELL, CELL);
        let span = |a: f64, b: f64| ((b - a) / CELL).ceil() as usize + 2;
        let size = [span(low.x, high.x), span(low.y, high.y), span(low.z, high.z)];
        let mut cells = vec![(0u8, 0u8); size[0] * size[1] * size[2]];
        // A place anywhere in a cell is up to half a cell's diagonal from its middle.
        let reach = 0.5 * n::TUNNEL + 6.0 + CELL * 1.8;
        for x in 0..size[0] {
            for y in 0..size[1] {
                for z in 0..size[2] {
                    let mid = low + v3(x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5) * CELL;
                    let (mut first, mut last) = (u8::MAX, 0u8);
                    for (k, b) in self.bores.iter().enumerate() {
                        let q = mid - b.at;
                        let u = (q.dot(b.along) / b.length).clamp(0.0, 1.0);
                        if (q - b.along * (u * b.length)).length() < reach + CELL {
                            first = first.min(k as u8);
                            last = last.max(k as u8);
                        }
                    }
                    cells[(x * size[1] + y) * size[2] + z] = (first, last);
                }
            }
        }
        (cells, low, size)
    }

    /// How far `p` is from the surface of the rock, outside it or in it, as whatever asks can see it. `cell` is the size of
    /// what asks: a mesh asks with the size of its cells and gets only what it could draw. A collision asks for nothing.
    pub fn field(&self, p: V3, cell: f64) -> f64 {
        // Nowhere does it step: a pod sweeps its way in steps of its own distance from the surface, and a field that jumped would
        // have it strike thin air. Outside [`ROUGH`] of the smooth mass all that is left off it is the smallest craters and
        // stones, so it runs on from at least [`ROUGH`] short of them.
        let s = self.smooth(p);
        self.dressed(p, s, self.base_with_smooth(p, s, cell), cell)
    }

    /// The smooth mass with its noise, its ridge and its great craters. A great crater's floor is smoother than the rock,
    /// and the ground round the mouth of the tunnel is level. Far outside the rock the noise fades away cleanly so the field
    /// matches true distance without a step.
    fn base(&self, p: V3, cell: f64) -> f64 {
        self.base_with_smooth(p, self.smooth(p), cell)
    }

    fn base_with_smooth(&self, p: V3, s: f64, cell: f64) -> f64 {
        if s >= 2.0 * ROUGH {
            return s;
        }
        let fade_out = if s > ROUGH {
            let t = ((s - ROUGH) / ROUGH).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        } else {
            1.0
        };
        let mut d = s + self.lumps(p, cell) * fade_out;
        let mut deep = 0.0_f64;
        for c in &self.great {
            d += bowl(c, p);
            deep = deep.max(sunk(c, p));
        }
        if deep > 0.0 {
            d -= deep * 0.7 * self.lumps(p, cell.max(150.0)) * fade_out;
        }
        // Where the mine is worked the floor is a flat apron square to the way out of the mouth.
        let level = self.apron(p);
        if level > 0.0 {
            let q = p-self.mouth;
            let mut flat = q.dot(self.mouth_out);
            if !self.bores.is_empty() && flat.abs() < 150. && q.length_sq() > 60.*60. {
                // Benches left by the stripping crew. Keep the mouth, rail beds and landing sites clear.
                let f = -self.bores[0].across.reject(self.mouth_out).unit();
                let x = q.dot(self.mouth_out.cross(f));
                let y = q.dot(f);
                let lane = (x.abs() - (63.+(y+103.)*0.28)).abs();
                let shoulder = fade(((x.abs()-98.)/60.).clamp(0.,1.));
                let ridge = fade(((y-85.)/84.).clamp(0.,1.)) * fade((x.abs()/78.).clamp(0.,1.));
                let cut = fade(((lane-8.)/25.).clamp(0.,1.))
                    * fade(((v3(x.abs()-108.,y-92.,0.).length()-50.)/20.).clamp(0.,1.))
                    * fade(((v3(x,y,0.).length()-61.)/28.).clamp(0.,1.));
                let strength = (0.065+0.94*shoulder.max(ridge))*cut;
                if strength > 0. {
                    let broad = noise(x/37.,y/42.,4.,self.salt^114);
                    let fault = noise(x/15.,y/12.,7.,self.salt^118).abs();
                    let rubble = noise(x/6.,y/6.,17.,self.salt^127);
                    let rise = (24. + 30.*broad - 18.*fault + 5.*rubble).max(0.);
                    flat -= strength*rise*fade(((150.-flat.abs())/64.).clamp(0.,1.));
                }
            }
            d += (flat - d) * level;
        }
        d
    }

    /// How much of the levelled ground round the mouth `p` is over: all of it near, fading out to [`APRON`]'s second.
    fn apron(&self, p: V3) -> f64 {
        let q = p - self.mouth;
        let out = q.dot(self.mouth_out);
        let across = (q - self.mouth_out * out).length();
        let t = ((across - APRON.0) / APRON.1).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    /// Noise at every size `cell` could draw, and the ridge.
    fn lumps(&self, p: V3, cell: f64) -> f64 {
        let mut h = 0.0;
        for (k, (every, high)) in SIZES.iter().enumerate() {
            if *every >= DRAWN * cell {
                h += high * noise(p.x / every, p.y / every, p.z / every, self.salt ^ (0x1000 + k as u64));
            }
        }
        if RIDGE.0 >= DRAWN * cell {
            let ridge = noise(p.x / RIDGE.0, p.y / RIDGE.0, p.z / RIDGE.0, self.salt ^ 0x2000);
            h += RIDGE.1 * (1.0 - ridge * ridge) * (1.0 - ridge * ridge);
        }
        h
    }

    /// The smaller craters and the stones, and then the tunnel: what is nearest wins. Each is asked for wherever it could
    /// reach and nowhere else, so the surface never steps from one place to the next.
    fn dressed(&self, p: V3, s: f64, d: f64, cell: f64) -> f64 {
        let mut d = d;
        // Everything on the surface lies within [`ROUGH`] of the smooth mass, and nothing small lies on the levelled ground.
        if s.abs() < ROUGH {
            for c in self.broad.near(p) {
                d += bowl(c, p);
            }
            if cell <= 18.0 {
                let rough = 1.0 - self.apron(p);
                for c in self.middling.near(p) {
                    d += rough * bowl(c, p);
                }
                if cell <= 8.0 {
                    for c in self.small.near(p).filter(|c| f64::from(c.wide) >= 2.0 * cell) {
                        d += rough * bowl(c, p);
                    }
                }
                if cell <= 4.0 {
                    for s in self.fine.near(p) {
                        if f64::from(s.lip) > 0.0 {
                            if f64::from(s.wide) >= 2.0 * cell {
                                d += rough * bowl(s, p);
                            }
                        } else if f64::from(s.wide) >= cell {
                            d = d.min(stone(s, p));
                        }
                    }
                }
            }
        }
        self.bored(p, d, cell)
    }

    pub fn belt(&self) -> &[(V3, f64); 4] { &self.belt }

    /// Four detached fragments share the terrain, collision and excavation field with the parent.
    fn fragments(&self, p: V3, cell: f64, mut d: f64) -> f64 {
        for &(centre,r) in &self.belt {
            let q = p-centre;
            let length = q.length();
            let bound = length-r*1.45;
            if bound >= d { continue; }
            if bound > 90. { d = bound; continue; }
            let v = q * (1. / length.max(0.001));
            let lobes = 0.21*noise(v.x*1.7,v.y*1.7,v.z*1.7,self.salt ^ 89)
                + 0.12*noise(v.x*4.,v.y*4.,v.z*4.,self.salt ^ 91);
            let grit = if cell < 10. { noise(p.x*0.11,p.y*0.11,p.z*0.11,self.salt ^ 92)*1.6 } else { 0. };
            // Broken slabs intersect the original mass. Rotate the joint sets
            // between fragments without introducing any per-frame randomness.
            let (a,b,c) = if r > 55. { (q.x,q.y,q.z) } else if r > 40. { (-q.z,q.x,q.y) }
                else if r > 26. { (q.y,-q.z,q.x) } else { (q.z,q.y,-q.x) };
            let slab = (0.81*a+0.53*b-0.24*c+0.11*r).abs()-0.79*r;
            let split = (0.39*a-0.72*b+0.57*c-0.08*r).abs()-0.86*r;
            let end = (0.31*a-0.17*b-0.93*c).abs()-0.91*r;
            let edge = (0.72*a-0.68*b-0.13*c).abs()-0.93*r;
            let joints = slab.max(split).max(end).max(edge)-r*lobes*0.24;
            let mass = (length-r*(1.04+lobes)).max(joints);
            let scarp = (0.53*a+0.63*b+0.56*c-0.17*r).abs();
            let notch = (0.073*r-scarp).max(0.)*1.25;
            d = d.min(mass-grit+notch);
        }
        d
    }

    /// Remnant of the crater wall between the two faces and the shaft heads.
    /// Its two ramps follow the loaded return lines to the dock. The broken
    /// saddle between them keeps the vertical approach to the shaft clear.
    fn headwall(&self, p:V3, cell:f64, d:f64) -> f64 {
        let q = p-self.mouth;
        // A lower bound keeps flight sweeps conservative outside the local field.
        if q.length()-233. >= d { return d; }
        let up = self.mouth_out;
        let forward = -self.bores[0].across.reject(up).unit();
        let side = up.cross(forward);
        let x = q.dot(side);
        let y = q.dot(forward);
        let z = q.dot(up);
        let bound = v3(x.abs()-176.,(y-46.).abs()-48.,(z-40.).abs()-77.);
        let outside = v3(bound.x.max(0.),bound.y.max(0.),bound.z.max(0.)).length()
            + bound.x.max(bound.y).max(bound.z).min(0.);
        if outside >= d { return d; }
        if outside >= 48. { return outside; }
        let west = x < 0.;
        let u = x.abs();
        let lean = if west { 0.14 } else { -0.10 };
        let along = y - 46. + lean*(z-40.) + 0.08*(u-85.);
        let coarse = noise(x*0.034,y*0.03,z*0.042,self.salt^0x5711);
        let grit = ((18.-cell)/10.).clamp(0.,1.)*noise(x*0.115,y*0.09,z*0.13,self.salt^0x5712);
        let skin = coarse*4.6+grit*1.7;
        // Two inclined joint sets and a sheared cap. Leave one high spur and
        // a much lower eastern lip. Neither gable mirrors the other.
        let spine = if west { 49. } else { 121. };
        let crest = if west { 106. } else { 92. };
        let top = crest - 0.39*(u-spine).abs() - 0.28*along.abs();
        let edge = (24.-u+z*0.12).max(u-157.+z*0.26);
        let fault = (u+0.34*z-90.).abs();
        let cleft = (1.-fault/8.).clamp(0.,1.)*13.;
        let block = (along.abs()-18.+0.062*z).max(edge)
            .max(z-top+cleft).max(-z-23.) + skin;
        // Chamfered roof and sloping outer wall. The low slot keeps the
        // original tram rails continuous under the raised flight paths.
        let lane = if west { 102.*(y+115.)/210. } else { 112.*(y+115.)/205. };
        let lateral = (u-lane)*0.88;
        let width = if west { 25. } else { 18. };
        let roof = if west { 63. } else { 57. };
        let passage = (lateral.abs()-width).max(z-roof)
            .max(0.69*lateral.abs()+0.72*(z-roof)-0.4*width);
        let rail = (u-if west { 100. } else { 110. }).abs()-12.;
        let bore = passage.min(rail.max(z-15.)) - 0.35*skin;
        let rock = block.max(-bore);
        d.min(rock.max(outside).min(48.))
    }

    /// The through-shaft, three caverns, and any smooth player-carved cavities taken out of the rock.
    fn bored(&self, p: V3, d: f64, cell: f64) -> f64 {
        let d = self.headwall(p,cell,self.fragments(p, cell, d));
        let (lo, hi) = self.hollow_box;
        let q = v3((lo.x - p.x).max(0.0).max(p.x - hi.x), (lo.y - p.y).max(0.0).max(p.y - hi.y), (lo.z - p.z).max(0.0).max(p.z - hi.z));
        let to_box = q.length();
        let mut hollow = if to_box > 0.0 && to_box >= 8.0 - d {
            f64::MAX
        } else {
            self.hollow(p, cell)
        };
        let carved = self.carve_sdf(p);
        if carved < f64::MAX {
            hollow = if hollow == f64::MAX { carved } else { soft_least(hollow, carved, 2.2) };
        }
        if hollow == f64::MAX { d } else { d.max(-hollow) }
    }

    /// The piece of the tunnel nearest to `p`, if any is near.
    fn cut(&self, p: V3) -> Option<Cut> {
        const CELL: f64 = 64.0;
        let (cells, low, size) = &*self.cuts;
        let q = p - *low;
        let c = [q.x / CELL, q.y / CELL, q.z / CELL];
        if c.iter().any(|v| !(0.0..64.0).contains(v)) {
            return None;
        }
        let (x, y, z) = (c[0] as usize, c[1] as usize, c[2] as usize);
        if x >= size[0] || y >= size[1] || z >= size[2] {
            return None;
        }
        let (first, last) = cells[(x * size[1] + y) * size[2] + z];
        if first > last {
            return None;
        }
        let mut best: Option<(f64, Cut)> = None;
        for b in self.bores[first as usize..=last as usize].iter() {
            let q = p - b.at;
            let u = (q.dot(b.along) / b.length).clamp(0.0, 1.0);
            let across = q - b.along * (u * b.length);
            let wide = b.wide + (b.wide_to - b.wide) * u;
            let gap = across.length() - wide;
            if best.is_none_or(|(gap0, _)| gap < gap0) {
                best = Some((gap, Cut { far: b.far + u * b.length, wide, across }));
            }
        }
        best.map(|(_, cut)| cut)
    }

    /// How far `p` is from the air of the tunnel and the cavern, negative inside their walls: the negative of it is taken
    /// out of the rock.
    fn hollow(&self, p: V3, cell: f64) -> f64 {
        let tunnel = match self.cut(p) {
            None => f64::MAX,
            Some(cut) => {
                let mut gap = cut.across.length() - cut.wide;
                // Bored clean where the drill went, and broken rough since. Smoothly faded by `cell` for LOD meshes;
                // `cell == 0.0` (collisions) always gets the full weight 1.0.
                let w7 = ((9.0 - cell) / 4.0).clamp(0.0, 1.0);
                if w7 > 0.0 {
                    gap -= 1.4 * w7 * noise(p.x / 21.0, p.y / 21.0, p.z / 21.0, self.salt ^ 0x3000);
                }
                let w2 = ((3.0 - cell) / 1.5).clamp(0.0, 1.0);
                if w2 > 0.0 {
                    gap -= 0.35 * w2 * noise(p.x / 6.5, p.y / 6.5, p.z / 6.5, self.salt ^ 0x3001);
                }
                if cell <= 1.5 {
                    // The rings the head leaves behind it, one every four metres.
                    gap += 0.16 * cos(TAU * cut.far / 4.0);
                }
                gap
            }
        };
        let mut hollow = tunnel;
        if (p - self.mouth).length_sq() < 370.0 * 370.0 {
            let nodes = self.works();
            // The hoist takes bulky haulers. The vent turns sharply into a narrow high-grade spur.
            for (i, j, radius) in [(0,1,34.), (1,2,30.), (2,3,27.), (3,4,19.), (4,5,17.), (5,6,24.), (3,7,23.)] {
                let q = p - nodes[i];
                let axis = nodes[j] - nodes[i];
                let gap = (q - axis * (q.dot(axis) / axis.length_sq()).clamp(0., 1.)).length() - radius;
                hollow = soft_least(hollow, gap, 8.);
            }
            hollow = soft_least(hollow, (p - nodes[3]).length() - 57., 16.);
        }
        for (i, &(center, wide_base)) in self.caverns.iter().enumerate() {
            let q = p - center;
            let r = q.length();
            if r - wide_base * 1.35 > hollow + 35.0 {
                continue;
            }
            let way = q * (1.0 / r.max(1e-9));
            let s0 = self.salt ^ (0x4000 + (i as u64) * 16);
            let wide = wide_base
                * (1.0
                    + 0.17 * noise(way.x * 2.1 + 3.0, way.y * 2.1 + 3.0, way.z * 2.1 + 3.0, s0)
                    + 0.055 * noise(way.x * 5.7 + 7.0, way.y * 5.7 + 7.0, way.z * 5.7 + 7.0, s0 + 1));
            let mut cavern = r - wide;
            let cw7 = ((9.0 - cell) / 4.0).clamp(0.0, 1.0);
            if cw7 > 0.0 && cavern > -40.0 {
                cavern -= 1.2 * cw7 * noise(p.x / 23.0, p.y / 23.0, p.z / 23.0, self.salt ^ 0x5000);
            }
            let cw2 = ((3.0 - cell) / 1.5).clamp(0.0, 1.0);
            if cw2 > 0.0 && cavern > -12.0 {
                cavern -= 0.3 * cw2 * noise(p.x / 6.5, p.y / 6.5, p.z / 6.5, self.salt ^ 0x5001);
            }
            hollow = soft_least(hollow, cavern, 30.0);
        }
        hollow
    }

    /// Which way is out of the rock at `p`: a unit vector.
    pub fn out(&self, p: V3) -> V3 {
        // Four asks, at the corners of a tetrahedron. Further from the surface the corners are further apart.
        let h = (0.02 + 0.004 * self.field(p, 0.0).abs()).min(0.5);
        let e = v3(h, -h, -h);
        let (a, b, c, d) = (self.field(p + e, 0.0), self.field(p + v3(-h, -h, h), 0.0), self.field(p + v3(-h, h, -h), 0.0), self.field(p + v3(h, h, h), 0.0));
        (e * a + v3(-h, -h, h) * b + v3(-h, h, -h) * c + v3(h, h, h) * d).unit_or(-p.unit_or(V3::UP))
    }

    /// How far it is from `from` along `way` to the surface of the rock, counting from nothing there; `most` if it is
    /// further than that. The way is stepped along by its own distance over how steep the rock can be: this one is only
    /// for asking what is ahead, and it may step over what is thin.
    pub fn reach(&self, from: V3, way: V3, most: f64) -> f64 {
        let mut t = 0.0;
        loop {
            let d = self.field(from + way * t, 0.0);
            if d <= 0.0 || t >= most {
                return t.min(most);
            }
            t += (d / LOOSE).max(0.05);
        }
    }

    /// How far it is to the first rock along `way`, from the skin of a pod whose middle is at `from`.
    pub fn ahead(&self, from: V3, way: V3) -> Option<f64> {
        let most = n::OPEN_CLEAR * 4.0;
        let t = self.reach(from, way, most);
        (t < most).then_some(t)
    }

    /// How open the place is: of twenty-six ways out, the third widest, metres, and no more than the open sky.
    pub fn room(&self, p: V3) -> f64 {
        let mut seen = [0.0; 3];
        for way in WAYS {
            let t = self.roomy(p, way.unit());
            if t > seen[0] {
                seen = [t, seen[0], seen[1]];
            } else if t > seen[1] {
                seen = [seen[0], t, seen[1]];
            } else if t > seen[2] {
                seen[2] = t;
            }
        }
        seen[2].min(n::OPEN_CLEAR)
    }

    /// The same as [`Rock::reach`] for how open a place is: only the great shapes of the rock are asked, and once well
    /// clear of the surface the steps lengthen, for nothing small matters here.
    fn roomy(&self, p: V3, way: V3) -> f64 {
        let mut t = 0.0;
        loop {
            let d = self.field(p + way * t, 96.0);
            if d <= 0.0 || t >= n::OPEN_CLEAR {
                return t.min(n::OPEN_CLEAR);
            }
            t += (d / 3.5).max(0.05 + 0.3 * t);
        }
    }

    /// Where a pod is, as its computer needs it. `room` is how open the place is, from [`Rooms`].
    pub fn place(&self, ship: &Ship, room: f64) -> Place {
        let speed = ship.vel.length();
        Place { top: Place::top(room), clear: if speed > 1.0 { self.ahead(ship.pos, ship.vel * (1.0 / speed)) } else { None }, pull: pull(ship.pos) }
    }

    /// The pod's way from `was` to wherever it has got to this tick, met by the rock. It is swept in steps of the distance
    /// to the surface, so that at any speed nothing passes through. What it meets costs it the speed it had into the rock:
    /// a slow touch slides, a hard one bounces. Back comes how hard the knock was, in m/s, and nothing if there was none.
    pub fn bump(&self, ship: &mut Ship, was: V3) -> Option<Knock> {
        let (skin, round) = (crate::mine::table::ship::ROUND - n::SKIN, crate::mine::table::ship::ROUND);
        let run = ship.pos - was;
        let (mut at, mut left) = (was, run);

        let mut hardest: Option<Knock> = None;
        for _ in 0..4 {
            let far = left.length();
            if far < 1e-12 {
                break;
            }
            let to = at + left;
            // Nothing along the way can be nearer than its ends are, less what the steepest rock could do in half of it.
            if self.field(at, 0.0).min(self.field(to, 0.0)) - STEEP * far * 0.5 > skin {
                ship.pos = to;
                break;
            }
            let Some(hit) = self.sweep(at, left, skin) else {
                ship.pos = to;
                break;
            };
            let out = self.out(hit);
            let into = ship.vel.dot(out);
            if into < -n::GENTLE {
                ship.vel -= out * ((1.0 + n::BOUNCE_SHARE) * into);
                hardest = Some(Knock { hard: -into, at: hit, out });
            } else if into < 0.0 {
                ship.vel -= out * into;
            }
            // A wall costs speed: what is left going ahead is what is kept.
            ship.struck();
            // Set back on the surface, a skin's depth proud of it, and the rest of the tick's way taken along the wall.
            let mut rest = (to - hit) * (1.0 - (hit - at).length() / far);
            rest -= out * rest.dot(out);
            (at, left) = (self.lift(hit, round), rest);
            ship.pos = at;
        }
        ship.pos = self.lift(ship.pos, round);
        hardest
    }

    /// The first place along `from` + `left` that is within `skin` of the rock.
    fn sweep(&self, from: V3, left: V3, skin: f64) -> Option<V3> {
        let length = left.length();
        let way = left * (1.0 / length);
        let (mut t, mut before) = (0.0, 0.0);
        loop {
            let d = self.field(from + way * t, 0.0);
            if d < skin {
                // Between the last place outside and this one: halved until it is close enough.
                let (mut low, mut high) = (before, t);
                for _ in 0..24 {
                    let mid = 0.5 * (low + high);
                    if self.field(from + way * mid, 0.0) < skin { high = mid } else { low = mid }
                }
                return Some(from + way * high);
            }
            if t >= length {
                return None;
            }
            before = t;
            t = (t + ((d - skin) / STEEP).max(0.02)).min(length);
            if t == before {
                return None;
            }
        }
    }

    /// `p` set back outside the rock if it has sunk in, by the way out. The surface is not everywhere as steep as a metre a
    /// metre, so each step is as long again as the last one fell short.
    fn lift(&self, mut p: V3, round: f64) -> V3 {
        let mut gain = 1.0;
        for _ in 0..8 {
            let d = self.field(p, 0.0);
            if d >= round - 1e-6 {
                break;
            }
            let step = self.out(p) * ((round - d) * gain);
            let rose = self.field(p + step, 0.0) - d;
            if rose < 0.5 * (round - d) * gain {
                gain = (gain * 2.0).min(6.0);
            }
            p += step;
        }
        p
    }

    /// How deep `p` sits inside any crater bowl, 0..1: used for dust settled in hollows.
    pub fn crater_bowl(&self, p: V3) -> f32 {
        let mut deep = 0.0_f64;
        for c in &self.great {
            deep = deep.max(sunk(c, p));
        }
        if self.smooth(p).abs() < ROUGH {
            for c in self.broad.near(p) {
                deep = deep.max(sunk(c, p) * 0.85);
            }
            for c in self.middling.near(p) {
                deep = deep.max(sunk(c, p) * 0.7);
            }
        }
        deep.clamp(0.0, 1.0) as f32
    }

    /// Work lamp positions and inward normals strung along the tunnel wall every [`n::LAMPS_EVERY`] metres.
    pub fn work_lamps(&self) -> Vec<(V3, V3)> {
        let mut out = Vec::new();
        let total = self.bores.last().map_or(0.0, |b| b.far + b.length);
        let mut far = 55.0;
        let mut side = 1.0_f64;
        while far < total - 40.0 {
            if let Some(b) = self.bores.iter().rev().find(|b| b.far <= far) {
                let u = ((far - b.far) / b.length).clamp(0.0, 1.0);
                let center = b.at + b.along * (u * b.length);
                let wide = b.wide + (b.wide_to - b.wide) * u;
                let dir = (b.across * side + b.along.cross(b.across) * 0.45).unit();
                let pos = center + dir * (wide - 2.2);
                if !self.caverns.iter().any(|&(c, r)| (pos - c).length() < r * 0.96) {
                    out.push((pos, -dir));
                }
                side = -side;
            }
            far += n::LAMPS_EVERY;
        }
        out
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl guns_render::space::Field for Rock {
    fn seed(&self) -> u64 {
        self.seed
    }
    fn field(&self, p: V3, cell: f64) -> f64 {
        Rock::field(self, p, cell)
    }
    fn out(&self, p: V3) -> V3 {
        Rock::out(self, p)
    }
    fn orbital_sites(&self) -> Option<[(V3, f64); 4]> { Some(self.belt) }
    fn works(&self) -> Option<[V3; 8]> { Some(Rock::works(self)) }
    fn mouth(&self) -> (V3, V3) {
        (self.mouth, self.mouth_out)
    }
    fn cavern(&self) -> (V3, f64) {
        (self.cavern, self.cavern_wide)
    }
    fn caverns(&self) -> Vec<(V3, f64)> {
        self.caverns.to_vec()
    }
    fn tunnel(&self, p: V3) -> Option<(f64, f64, V3)> {
        let cut = self.cut(p)?;
        let len = cut.across.length();
        let gap = (len - cut.wide).abs();
        Some((cut.far, gap, cut.across * (1.0 / len.max(1e-6))))
    }
    fn bowl(&self, p: V3) -> f32 {
        self.crater_bowl(p)
    }
    fn lamps(&self) -> Vec<(V3, V3)> {
        self.work_lamps()
    }
    fn drain_dirty_boxes(&self) -> Vec<(V3, V3)> {
        if !self.has_dirty.swap(false, Ordering::AcqRel) {
            return Vec::new();
        }
        std::mem::take(&mut *self.dirty_boxes.lock().unwrap())
    }
    fn carved(&self, p: V3) -> f32 {
        self.carved_sheen(p)
    }
}

/// A smooth line through points: each length of it is the curve four of the points make.
fn spline(points: &[V3], every: usize) -> Vec<V3> {
    let mut out = Vec::new();
    for k in 0..points.len() - 1 {
        let (p0, p1, p2, p3) = (points[k.saturating_sub(1)], points[k], points[k + 1], points[(k + 2).min(points.len() - 1)]);
        for i in 0..every {
            let t = i as f64 / every as f64;
            out.push(0.5 * (2.0 * p1 + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// What the rock alone gives whatever is near it, m/s2: toward its middle, less by the square of the distance outside and
/// in proportion to it inside.
pub fn pull(at: V3) -> V3 {
    let r = at.length();
    if r < 1e-6 {
        return V3::ZERO;
    }
    let strong = if r < n::BALL { n::PULL * r / n::BALL } else { n::PULL * (n::BALL / r) * (n::BALL / r) };
    at * (-strong / r)
}

/// How open the place round a pod is. It is asked of the rock once in four ticks and remembered between, for it changes
/// slowly and costs twenty-six rays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rooms {
    pub open: f64,
    ticks: u32,
}

impl Rooms {
    pub const START: Rooms = Rooms { open: n::OPEN_CLEAR, ticks: 0 };

    /// Once a tick.
    pub fn ask(&mut self, rock: &Rock, at: V3) -> f64 {
        if self.ticks.is_multiple_of(4) {

            self.open = rock.room(at);
        }
        self.ticks += 1;
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headwall_frames_both_return_lanes_and_can_be_breached() {
        for seed in [1,2,3] {
            let rock = Rock::new(seed);
            let up = rock.mouth_out;
            let f = -rock.bores[0].across.reject(up).unit();
            let x = up.cross(f);
            let at = |u,v,h| rock.mouth+x*u+f*v+up*h;
            let dock = at(0.,-115.,44.);
            for end in [rock.works()[0],rock.works()[6]] {
                for k in 0..=100 {
                    let p = dock+(end-dock)*(k as f64/100.);
                    for cell in [0.,4.,8.] {
                        let gap = rock.field(p,cell);
                        assert!(gap>6.,"seed {seed} at {k}% on {cell} m mesh, clearance {gap}");
                    }
                }
            }
            // Each lane has a solid roof. The split between them remains open.
            for u in [-78.,88.] {
                let range = rock.reach(at(u,46.,44.),up,88.);
                assert!((8.0..28.0).contains(&range),"{u} {range}");
            }
            assert_eq!(rock.reach(at(0.,46.,44.),up,88.),88.);
            let pier = at(-46.,46.,36.);
            assert!(rock.field(pier,0.) < -2.);
            assert!(rock.carve(pier,12.));
            assert!(rock.field(pier,0.)>11.);
            assert!(Rock::new(seed).field(pier,0.) < -2.);
        }
    }

    #[test]
    fn the_same_seed_is_the_same_rock() {
        let (one, two, other) = (Rock::new(3), Rock::new(3), Rock::new(4));
        let mut rng = Rng::stream(5, "rock-same", 0);
        let (mut differ, mut same) = (false, 0);
        for _ in 0..300 {
            let way = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(V3::UP);
            let p = way * (one.surface(way * 1_000.0) + 1.5 + 9.0 * rng.unit());
            assert_eq!(one.field(p, 0.0).to_bits(), two.field(p, 0.0).to_bits());
            assert_eq!(one.out(p).to_f32(), two.out(p).to_f32());
            differ |= one.field(p, 0.0).to_bits() != other.field(p, 0.0).to_bits();
            same += usize::from(one.field(p, 0.0) == other.field(p, 0.0));
        }
        println!("{same} of 300 places near the surface read the same from two seeds");
        assert!(differ && same < 60, "{same}");
    }

    #[test]
    fn the_rock_is_about_three_kilometres_long_and_longer_than_wide() {
        let rock = Rock::new(1);
        let across = |way: V3| {
            let (a, b) = (rock.reach(way * 4_000.0, -way, 4_000.0), rock.reach(-way * 4_000.0, way, 4_000.0));
            8_000.0 - a - b
        };
        let (long, high, deep) = (across(V3::RIGHT), across(V3::UP), across(V3::FORWARD));
        println!("across the long axis {long:.0} m, the short ones {high:.0} and {deep:.0}");
        assert!((2_600.0..3_600.0).contains(&long) && high < long - 500.0 && deep < long - 300.0, "{long} {high} {deep}");
        // The field runs on outside the rock without a step. Near the ends of its long axis the rock reaches a little past
        // [`FURTHEST`], so that number is no wall: what a pod reads of its distance there runs on, and it strikes nothing.
        let mut rng = Rng::stream(2, "rock-far", 0);
        let (mut least, mut short) = (f64::MAX, 0.0_f64);
        for _ in 0..2_000 {
            let way = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(V3::UP);
            let (a, b) = (rock.field(way * 2_000.0, 0.0), rock.field(way * 2_100.0, 0.0));
            // A hundred metres further out is a hundred metres further from the rock, give or take what is left of its slopes.
            least = least.min(b - a);
            short = short.max((b - a - 100.0).abs());
            assert!(b > 0.0 && (40.0..=160.0).contains(&(b - a)), "{a} then {b} along {way:?}");
        }
        println!("a hundred metres further out than {short:.0} m short of that");
        assert!(short < 60.0 && least > 40.0, "{least}");
        let way = rock.mouth_out;
        assert!(rock.field(way * 2_000.0, 0.0) > 100.0);
        let mut ship = Ship::new(way * 2_000.0, guns_core::Quat::look(way, V3::UP));
        (ship.vel, ship.hold) = (way * 60.0, 60.0);
        for tick in 0..360 {
            let was = ship.pos;
            ship.step(&crate::mine::ship::Input::default(), &Place::OPEN);
            assert!(rock.bump(&mut ship, was).is_none(), "tick {tick}: a knock in open sky");
            assert!((ship.vel - way * 60.0).length() < 1e-9, "{:?}", ship.vel);
        }
        assert!(ship.pos.length() > FURTHEST + 100.0, "it was held in: {}", ship.pos.length());
    }

    #[test]
    fn each_orbital_claim_has_a_solid_face_and_clear_survey_orbit() {
        let rock = Rock::new(1);
        let f = -rock.bores[0].across.reject(rock.mouth_out).unit();
        let side = rock.mouth_out.cross(f);
        for (i,&(centre,r)) in rock.belt().iter().enumerate() {
            let approach = (rock.mouth+rock.mouth_out*55.-centre).unit();
            let start = centre+approach*(1.6*r);
            assert!(rock.field(centre,0.) < -0.45*r);
            let d = rock.reach(start,-approach,r*1.6);
            assert!(d>0. && d<1.3*r);
            assert!(rock.field(start-approach*d,0.).abs()<1.);
            if i%2 == 0 {
                let flank = if i==0 { side } else { -side };
                let out = (flank*0.97-f*0.54+rock.mouth_out*0.39).unit();
                assert!(rock.field(centre+out*(1.42*r+32.),0.)>12.);
            }
        }
    }

    #[test]
    fn fly_the_two_surface_routes_and_the_crosscut() {
        let rock = Rock::new(1);
        let a = rock.works();
        for (i,j) in [(0,1),(1,2),(2,3),(3,4),(4,5),(5,6),(3,7)] {
            for k in 0..=100 {
                let p = a[i] + (a[j]-a[i]) * (k as f64 / 100.);
                assert!(rock.field(p, 0.) > 13., "pinch at {i} to {j}, {k}%");
            }
        }
        assert!(rock.field((a[1]+a[5])*0.5,0.) < -10.);
    }

    #[test]
    fn the_tunnel_runs_from_its_mouth_to_the_cavern_through_solid_rock() {
        let rock = Rock::new(1);
        // The mouth is open to the sky above it and shut into rock on every side of it, on level ground.
        let mouth = rock.mouth;
        let (out, side) = (rock.mouth_out, rock.bores[0].across);
        println!("at the mouth {:.1} m to the rock, above it {:.1}, ten metres down beside it {:.1}, and the ground there {:.2}", rock.field(mouth, 0.0), rock.field(mouth + out * 40.0, 0.0), rock.field(mouth + side * 40.0 - out * 10.0, 0.0), rock.field(mouth + side * 40.0, 0.0));
        assert!(rock.field(mouth, 0.0) > 20.0 && rock.field(mouth + out * 40.0, 0.0) > 20.0, "{mouth:?}");
        for way in [side, -side, side.cross(out), -side.cross(out)] {
            assert!(rock.field(mouth + way * 40.0 - out * 10.0, 0.0) < -6.0, "rock ten metres down beside the mouth");
            assert!(rock.field(mouth + way * 40.0, 0.0).abs() < 1.5, "level ground beside the mouth");
        }
        for far in [80.0, 150.0, 300.0, 450.0, 600.0, 750.0] {
            let b = rock.bores.iter().rev().find(|b| b.far <= far).expect("a piece");
            let at = b.at + b.along * (far - b.far);
            let gap = rock.field(at, 0.0);
            println!("{far:4.0} m in: {gap:5.1} m to the wall");
            assert!(gap > 19.0 && gap < 27.0, "{far}: {gap}");
        }
        // Above the new crosscut the original shaft must still have solid walls.
        let b = rock.bores[6];
        let mid = b.at + b.along * 0.5 * b.length;
        for way in [b.across, -b.across, b.along.cross(b.across), -b.along.cross(b.across)] {
            let t = rock.reach(mid, way.unit(), 200.0);
            assert!((20.0..30.0).contains(&t), "{:?}", way);
            assert!(rock.field(mid + way.unit() * (t + 40.0), 0.0) < -20.0, "solid rock past the wall");

        }
        // The cavern is about six hundred metres across and full of air at its middle.
        let middle = rock.field(rock.cavern, 0.0);
        println!("cavern: {middle:.0} m from its middle to the nearest wall");
        assert!(middle > 215.0);
        let widths: Vec<f64> = WAYS.iter().map(|w| rock.reach(rock.cavern, w.unit(), 1_000.0) * 2.0).collect();
        let (least, most) = widths.iter().fold((f64::MAX, 0.0_f64), |(a, b), w| (a.min(*w), b.max(*w)));
        println!("cavern: {least:.0} to {most:.0} m across");
        assert!(least > 440.0 && most < 800.0, "{least} {most}");
        // The tunnel runs into it and no other way out of the rock there is.
        assert!((rock.cavern - rock.mouth).length() > 900.0);
    }

    #[test]
    fn each_place_has_its_own_top_speed() {
        let rock = Rock::new(1);
        let b = rock.bores[rock.bores.len() / 2];
        let at = b.at + b.along * 0.5 * b.length;
        let tunnel = Place::top(rock.room(at));
        let cavern = Place::top(rock.room(rock.cavern));
        let low = at.unit() * (rock.surface(at) + 12.0);
        let open = Place::top(rock.room(low));
        println!("top speed {tunnel:.0} m/s in the tunnel, {cavern:.0} in the cavern, {open:.0} just off the surface, {} up high", Place::top(rock.room(v3(4_000.0, 0.0, 0.0))));
        for (was, wants, what) in [(tunnel, n::HAULAGE, "tunnel"), (cavern, n::CAVERN, "cavern"), (open, n::OPEN, "open"), (Place::top(rock.room(v3(4_000.0, 0.0, 0.0))), n::OPEN, "far out")] {
            assert!((was - wants).abs() <= 0.03 * wants, "{what}: {was}");
        }
        for (clear, wants) in [(n::PASSAGE_CLEAR, n::PASSAGE), (n::HAULAGE_CLEAR, n::HAULAGE), (n::CAVERN_CLEAR, n::CAVERN), (n::OPEN_CLEAR, n::OPEN)] {
            assert!((Place::top(clear) - wants).abs() < 1e-9, "{clear}: {}", Place::top(clear));
        }
    }

    #[test]
    fn the_pull_of_the_rock_is_as_it_is_for_a_ball() {
        for (r, share) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (2.0, 0.25)] {
            let at = v3(r * n::BALL, 0.0, 0.0);
            assert!((pull(at).length() - n::PULL * share).abs() < 1e-15 && (at.x == 0.0 || pull(at).x < 0.0), "{}", pull(at).length());
        }
        println!("at the surface {} m/s2, a {} of Earth's", n::PULL, (9.80665 / n::PULL) as u32);
    }

    #[test]
    fn a_pod_that_slides_along_a_wall_keeps_going() {
        let rock = Rock::new(1);
        // Resting against the wall of the tunnel and drifting along it, with nothing asked of the thrusters.
        let b = rock.bores[rock.bores.len() / 2];
        let down = b.along.cross(b.across).unit();
        let from = b.at + b.along * 0.5 * b.length - down * 24.9;
        let (mut ship, mut went) = (Ship::new(from, guns_core::Quat::look(b.along, down)), 0.0_f64);
        (ship.hold, ship.vel) = (3.0, b.along * 3.0);
        for _ in 0..120 {
            let was = ship.pos;
            ship.step(&crate::mine::ship::Input::default(), &Place { top: n::HAULAGE, clear: None, pull: V3::ZERO });
            let knock = rock.bump(&mut ship, was);
            went += (ship.pos - was).dot(b.along).max(0.0);
            assert!(knock.is_none(), "a slide is not a knock: {knock:?}");
            assert!(rock.field(ship.pos, 0.0) > crate::mine::table::ship::ROUND - n::SKIN - 1e-6, "{}", rock.field(ship.pos, 0.0));
        }
        println!("a second drifting along the wall, touching: {went:.2} m");
        assert!(went > 2.4 && went < 3.2, "{went}");
        // A hard one bounces: the wall gives back three tenths of the way into it, at the cost of the rest.
        let ship = &mut Ship::new(b.at + b.along * 0.5 * b.length - down * 20.0, guns_core::Quat::look(-down, b.along));
        (ship.vel, ship.hold) = (-down * 30.0, 0.0);
        let (mut knock, mut ticks) = (None, 0);
        while knock.is_none() && ticks < 240 {
            let was = ship.pos;
            ship.step(&crate::mine::ship::Input::default(), &Place { top: n::HAULAGE, clear: None, pull: V3::ZERO });
            knock = rock.bump(ship, was);
            ticks += 1;
        }
        let back = ship.vel.dot(down);
        println!("30 m/s into the wall, after {ticks} ticks: a knock of {knock:?}, and {back:.1} m/s back");
        println!("and {:.2} m/s still into the wall", -ship.vel.dot(down));
        assert!(knock.is_some_and(|k| k.hard > 15.0) && back > 2.5 && ship.vel.dot(down) > -1.0, "{knock:?} {:?}", ship.vel);
    }

    #[test]
    fn nothing_passes_through_at_a_thousand_metres_a_second() {
        const ROUND: f64 = crate::mine::table::ship::ROUND;
        let rock = Rock::new(1);
        let mut rng = Rng::stream(7, "rock-sweep", 0);
        let (mut hardest, mut bounces) = (0.0_f64, 0);
        for shot in 0..240 {
            // From out in the open, at a place on the rock, at the mouth, and along the tunnel from inside the cavern.
            let (from, to) = match shot % 3 {
                0 => (v3(rng.signed(), rng.signed(), rng.signed()) * 2_500.0, v3(rng.signed(), rng.signed(), rng.signed()).unit() * 900.0),
                1 => (rock.mouth + rock.mouth_out * 700.0 + v3(rng.signed(), rng.signed(), rng.signed()) * 60.0, rock.mouth + v3(rng.signed(), rng.signed(), rng.signed()) * 8.0),
                _ => (rock.cavern, rock.cavern + v3(rng.signed(), rng.signed(), rng.signed()).unit() * 120.0),
            };
            if rock.field(from, 0.0) < ROUND + 1.0 {
                continue;
            }
            let way = (to - from).unit();
            let mut ship = Ship::new(from, guns_core::Quat::look(way, V3::UP));
            (ship.vel, ship.hold) = (way * 1_000.0, 1_000.0);
            let mut knocked = false;
            // Ticks of the same flight until it has lost most of its way, each one checked along its whole length.
            for _ in 0..60 {
                let was = ship.pos;
                ship.step(&crate::mine::ship::Input::default(), &Place { top: 1_000.0, clear: None, pull: V3::ZERO });
                let knock = rock.bump(&mut ship, was);
                // Its way, in two legs if it bounced: up to where it struck, and on along the wall from there. Between two
                // of the sweep's samples it may sink a hair into the skin, and never past it into the rock.
                let legs: [(V3, V3); 2] = knock.map_or([(was, ship.pos), (ship.pos, ship.pos)], |k| [(was, k.at), (k.at, ship.pos)]);
                for (leg, end) in legs {
                    for k in 0..=60 {
                        let d = rock.field(leg + (end - leg) * (k as f64 / 60.0), 0.0);
                        assert!(d > ROUND - 2.0 * n::SKIN, "shot {shot} at {k}/60 of a leg, {leg:?} toward {end:?}: {d}");
                    }
                }
                assert!(rock.field(ship.pos, 0.0) > ROUND - n::SKIN - 1e-6, "shot {shot} left sunk in: {}", rock.field(ship.pos, 0.0));

                if let Some(knock) = knock {
                    (knocked, hardest, bounces) = (true, hardest.max(knock.hard), bounces + 1);
                }
                assert!(ship.vel.dot(way) >= -1.0 || knocked, "it went back the way it came without a knock: shot {shot}, {:?} to {:?}, knock {knock:?}", from, to);
                if ship.vel.length() < 20.0 {

                    break;
                }
            }
        }
        println!("{bounces} knocks harder than a touch, the hardest at {hardest:.0} m/s");
        assert!(hardest > 500.0, "nothing was ever hit hard: the sweep never met the rock");
    }

    #[test]
    fn ten_minutes_of_full_stick_never_ends_inside_the_rock() {
        const ROUND: f64 = crate::mine::table::ship::ROUND;
        for seed in [1u64, 2, 3, 4, 5, 6] {
            let rock = Rock::new(seed);
            let mut rng = Rng::stream(seed, "rock-flight", 0);
            // Seeds from the open sky dive at the rock; the others set out from the tunnel and the cavern.
            let way = v3(seed as f64 * 0.37, seed as f64 * 0.11, 1.0).unit();
            let b = rock.bores[rock.bores.len() / 3];
            let (start, look) = if seed % 2 == 1 { (way * 3_400.0, -way) } else if seed == 2 { (b.at + b.along * 0.5 * b.length, b.along) } else { (rock.cavern, -b.along) };
            let mut ship = Ship::new(start, guns_core::Quat::look(look, V3::UP));
            let (mut fastest, mut knocks, mut least) = (0.0_f64, 0u32, f64::MAX);
            let mut rooms = Rooms::START;
            for tick in 0..72_000 {
                if tick % 480 == 0 {
                    // From the open it is turned back toward the rock whenever it has flown far out, so that its ten minutes
                    // are spent where the rock is.
                    let mut look = v3(rng.signed(), rng.signed(), rng.signed());
                    if ship.pos.length() > 2_700.0 {
                        look -= ship.pos.unit() * 1.5;
                    }
                    ship.att = guns_core::Quat::look(look, v3(rng.signed(), rng.signed(), rng.signed()));
                }
                let input = crate::mine::ship::Input { thrust: if rng.chance(0.97) { 1.0 } else { 0.0 }, brake: if rng.chance(0.03) { 1.0 } else { 0.0 }, ..Default::default() };
                let was = ship.pos;
                ship.step(&input, &rock.place(&ship, rooms.ask(&rock, was)));
                if rock.bump(&mut ship, was).is_some() {
                    knocks += 1;
                }
                let d = rock.field(ship.pos, 0.0);
                least = least.min(d);
                assert!(d > ROUND - n::SKIN - 1e-6, "seed {seed}, tick {tick}: {} from the surface at {:?}", d, ship.pos);
                fastest = fastest.max(ship.vel.length());
            }
            println!("seed {seed}: ten minutes at full stick, fastest {fastest:.0} m/s, {knocks} knocks, never nearer than {least:.3} m");
            assert!(least < 150.0, "it never came near the rock: {least:.0} m");
            if seed % 2 == 1 {
                assert!(fastest > 250.0, "it never got going: {fastest}");
            }

        }
    }

    #[test]
    fn a_coarse_mesh_sees_only_what_it_could_draw() {
        let rock = Rock::new(1);
        // Near the surface the fine field is rougher than the coarse one, and both change sides at the same great shapes.
        let mut rng = Rng::stream(9, "rock-lod", 0);
        let (mut rough, mut plain) = (0.0_f64, 0.0_f64);
        for _ in 0..3_000 {
            let way = v3(rng.signed(), rng.signed(), rng.signed()).unit_or(V3::UP);
            let at = way * (rock.surface(way * 1_000.0) + 5.0);
            let (fine, coarse) = (rock.field(at, 0.0), rock.field(at, 16.0));
            rough = rough.max((fine - coarse).abs());
            plain = plain.max(coarse.abs());
        }
        println!("the fine field is up to {rough:.1} m from the coarse one near the surface, which is within {plain:.1} m of nothing");
        assert!(rough > 1.0 && rough < 60.0, "{rough}");
    }

    #[test]
    fn the_shaft_runs_right_through_with_three_caverns() {
        let rock = Rock::new(1);
        // Three distinct caverns, each wide open inside and well buried in rock.
        for (i, &(center, wide)) in rock.caverns.iter().enumerate() {
            let clear = rock.field(center, 0.0);
            println!("cavern {i}: {clear:.0} m clear from middle (nominal radius {wide:.0} m)");
            assert!(clear > wide * 0.68, "cavern {i} too narrow: {clear}");
        }
        // Far mouth opens cleanly on the opposite hemisphere of the asteroid.
        let (far_mouth, far_out) = rock.far_mouth;
        assert!(far_out.dot(rock.mouth_out) < -0.5, "far mouth should be on the far side");
        assert!(rock.field(far_mouth, 0.0) > 15.0 && rock.field(far_mouth + far_out * 60.0, 0.0) > 40.0);
        // Every bore along the entire through-shaft stays open air all the way from entrance to far exit.
        let mut least = f64::MAX;
        for (k, b) in rock.bores.iter().enumerate() {
            let mid = b.at + b.along * (0.5 * b.length);
            let gap = rock.field(mid, 0.0);
            least = least.min(gap);
            assert!(gap > 16.0, "bore {k} pinched at {mid:?}: {gap:.1} m");
        }
        println!("through-shaft: {} bores, least clearance {least:.1} m", rock.bores.len());
    }
}
