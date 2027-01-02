//! A fire that spreads, and the water that stops it.
//!
//! Everything that can burn is cut into patches: pieces of wall and roof a stride across, squares of
//! hillside a dozen metres across. A burning patch warms the ones near it, those above it most; water
//! has to boil away before a patch can catch, and coals that were only splashed come back. The engine's
//! hose, the drones and the aircraft all fight this one fire, so what one of them does the others see.
//!
//! It is part of the simulation: no clock, no order that matters, the same for everybody who plays.
//! Everything in `look` only reads.
mod look;
mod site;
#[cfg(test)]
mod tests;
mod water;

use crate::chance::{between, pick};
use guns_core::{DT, V3, math, v3};

pub use look::{Flame, Glow, Patch};
pub use site::{House, Yard};
pub use water::{Jet, Parcel, Splash, Spray, Stream};

/// Ticks between two looks at how it spreads.
const EVERY: u64 = 12;
const STEP: f64 = EVERY as f64 * DT;
/// Puffs of smoke and steam kept at once.
const SMOKE: usize = 240;

/// What a patch is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fuel {
    Timber,
    Roof,
    Grass,
    Brush,
    Spruce,
}

impl Fuel {
    /// Out on the land, where slope and wind decide.
    pub fn is_wild(self) -> bool {
        matches!(self, Fuel::Grass | Fuel::Brush | Fuel::Spruce)
    }
    /// Seconds it lasts in full flame.
    fn lasts(self) -> f64 {
        match self {
            Fuel::Timber => 210.0,
            Fuel::Roof => 170.0,
            Fuel::Grass => 45.0,
            Fuel::Brush => 110.0,
            Fuel::Spruce => 160.0,
        }
    }
    /// Seconds from the first flame to full flame.
    fn grows(self) -> f64 {
        match self {
            Fuel::Timber => 16.0,
            Fuel::Roof => 12.0,
            Fuel::Grass => 5.0,
            Fuel::Brush => 9.0,
            Fuel::Spruce => 7.0,
        }
    }
    /// Litres on a square metre that put full flame out.
    fn needs(self) -> f64 {
        match self {
            Fuel::Timber => 4.0,
            Fuel::Roof => 3.2,
            Fuel::Grass => 0.8,
            Fuel::Brush => 1.6,
            Fuel::Spruce => 2.6,
        }
    }
    /// Litres a square metre holds before the rest runs off.
    fn holds(self) -> f64 {
        match self {
            Fuel::Timber => 1.6,
            Fuel::Roof => 1.2,
            Fuel::Grass => 2.0,
            Fuel::Brush => 3.0,
            Fuel::Spruce => 4.0,
        }
    }
    /// Kilowatts from a square metre in full flame.
    fn power(self) -> f64 {
        match self {
            Fuel::Timber => 180.0,
            Fuel::Roof => 220.0,
            Fuel::Grass => 90.0,
            Fuel::Brush => 160.0,
            Fuel::Spruce => 380.0,
        }
    }
    /// Metres of flame above it.
    fn reaches(self) -> f64 {
        match self {
            Fuel::Timber => 2.6,
            Fuel::Roof => 3.4,
            Fuel::Grass => 2.2,
            Fuel::Brush => 4.5,
            Fuel::Spruce => 13.0,
        }
    }
}

/// The day it burns on.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    /// Which way the air goes, metres a second.
    pub wind: V3,
    /// Degrees Celsius.
    pub cold: f64,
    /// 0 after rain, 1 after weeks without.
    pub drought: f64,
}

/// How fierce it is and how well water works: one set for everybody, or an easier one for a small child.
#[derive(Clone, Copy, Debug)]
pub struct Tuning {
    /// Times as quickly from patch to patch.
    pub spread: f64,
    /// Times as much water needed.
    pub need: f64,
    /// Times as eagerly splashed coals come back.
    pub relight: f64,
    /// Times as quickly water turns to ice.
    pub freeze: f64,
    /// Times as often embers fly ahead.
    pub embers: f64,
}

impl Default for Tuning {
    fn default() -> Tuning {
        Tuning { spread: 1.0, need: 1.0, relight: 1.0, freeze: 1.0, embers: 1.0 }
    }
}

/// One piece of wall, roof or hillside.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub at: V3,
    /// Out of it.
    pub face: V3,
    /// Half its side, metres.
    pub half: f64,
    /// Square metres.
    pub area: f64,
    pub fuel: Fuel,
    /// What is left to burn, 1 to 0.
    pub left: f64,
    /// 0 cold, 1 as hot as it must be to catch.
    pub heat: f64,
    /// 0 none, 1 full.
    pub flame: f64,
    /// Glowing under the surface: what comes back.
    pub coals: f64,
    /// Litres on a square metre.
    pub wet: f64,
    /// Frozen litres on a square metre.
    pub ice: f64,
}

/// From one patch to one that it warms.
#[derive(Clone, Copy, Debug)]
struct Link {
    to: u32,
    /// How much of its warmth gets there, without wind.
    share: f64,
    /// Which way it lies, level.
    way: V3,
    wild: bool,
}

/// An ember on its way to somewhere that does not burn yet.
#[derive(Clone, Copy, Debug)]
pub struct Ember {
    pub from: V3,
    pub to: V3,
    /// Ticks of the fire's own count.
    pub left: u64,
    pub lands: u64,
    cell: u32,
}

/// Burning patches near each other, taken together.
#[derive(Clone, Copy, Debug)]
pub struct Hearth {
    pub at: V3,
    /// Kilowatts.
    pub power: f64,
    /// Litres of water it turns to steam in a second.
    pub steam: f64,
    /// Metres across.
    pub wide: f64,
    key: (i32, i32, bool),
}

#[derive(Clone, Copy, Debug)]
struct Smoke {
    at: V3,
    rise: f64,
    radius: f64,
    grows: f64,
    age: f64,
    lasts: f64,
    thick: f64,
    shade: f64,
    seed: f64,
}

#[derive(Clone, Debug)]
pub struct Fire {
    pub air: Air,
    pub tuning: Tuning,
    /// Patches that have caught since it began. It only grows: a caller that remembers the last count knows when to sound it.
    pub caught: u32,
    /// Patches of roof and wall that have burnt through.
    pub fallen: u32,
    seed: u32,
    tick: u64,
    cells: Vec<Cell>,
    links: Vec<Vec<Link>>,
    below: Vec<Option<u32>>,
    houses: Vec<House>,
    yard: Option<Yard>,
    embers: Vec<Ember>,
    hearths: Vec<Hearth>,
    smoke: Vec<Smoke>,
    puffed: i32,
    warmth: Vec<f64>,
    runs: Vec<f64>,
    boiled: Vec<f64>,
    quiet: f64,
}

impl Fire {
    /// Nothing that could burn yet: add a house or a hillside, then set light to it.
    pub fn new(seed: u32, air: Air, tuning: Tuning) -> Fire {
        Fire {
            air, tuning, caught: 0, fallen: 0, seed, tick: 0, cells: Vec::new(), links: Vec::new(), below: Vec::new(),
            houses: Vec::new(), yard: None, embers: Vec::new(), hearths: Vec::new(), smoke: Vec::new(), puffed: 0,
            warmth: Vec::new(), runs: Vec::new(), boiled: Vec::new(), quiet: 0.0,
        }
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    pub fn hearths(&self) -> &[Hearth] {
        &self.hearths
    }
    pub fn embers(&self) -> &[Ember] {
        &self.embers
    }
    pub fn houses(&self) -> &[House] {
        &self.houses
    }
    pub fn yard(&self) -> Option<&Yard> {
        self.yard.as_ref()
    }
    /// Ticks since it was made.
    pub fn age(&self) -> u64 {
        self.tick
    }
    pub fn burning(&self) -> usize {
        self.cells.iter().filter(|c| c.flame > 0.0).count()
    }
    /// Kilowatts altogether.
    pub fn power(&self) -> f64 {
        self.hearths.iter().fold(0.0, |sum, h| sum + h.power)
    }
    /// Share of everything that is gone for good, 0..1.
    pub fn lost(&self) -> f64 {
        let (gone, all) = self.cells.iter().fold((0.0, 0.0), |(g, a), c| (g + (1.0 - c.left) * c.area, a + c.area));
        if all > 0.0 { gone / all } else { 0.0 }
    }
    /// Share of its houses that is gone, which is what the people who live there ask.
    pub fn homes_lost(&self) -> f64 {
        let (gone, all) = self.cells.iter().filter(|c| !c.fuel.is_wild())
            .fold((0.0, 0.0), |(g, a), c| (g + (1.0 - c.left) * c.area, a + c.area));
        if all > 0.0 { gone / all } else { 0.0 }
    }
    /// Seconds without a flame, an ember in the air or coals that could come back. Zero while there are any.
    pub fn quiet(&self) -> f64 {
        self.quiet
    }

    /// Everything within `radius` of a place begins to burn. How many patches did.
    pub fn ignite(&mut self, at: V3, radius: f64) -> usize {
        let mut lit = 0;
        for c in self.cells.iter_mut().filter(|c| (c.at - at).length() < radius + c.half * 0.5 && c.left > 0.05) {
            (c.flame, c.heat) = (c.flame.max(0.35), 1.2);
            lit += 1;
        }
        self.caught += lit as u32;
        lit
    }

    /// One tick of 1/120 s.
    pub fn step(&mut self) {
        if self.links.len() != self.cells.len() {
            self.join();
        }
        self.tick += 1;
        self.drift();
        if self.tick.is_multiple_of(EVERY) {
            self.land_embers();
            self.spread();
            self.gather();
            self.puff();
            if let Some(yard) = &mut self.yard {
                yard.step(self.air.cold, self.tuning.freeze, STEP);
            }
            let alight = self.cells.iter().any(|c| c.flame > 0.0 || c.left > 0.05 && c.coals > site::COMES_BACK);
            self.quiet = if alight || !self.embers.is_empty() { 0.0 } else { self.quiet + STEP };
        }
    }

    fn spread(&mut self) {
        let n = self.cells.len();
        for list in [&mut self.warmth, &mut self.runs] {
            list.fill(0.0);
        }
        // What everybody gives is added up from how things stood, and only then does anything change.
        for (i, c) in self.cells.iter().enumerate() {
            if c.flame > 0.0 {
                for l in &self.links[i] {
                    let along = l.way.dot(self.air.wind);
                    let blown = if l.wild { math::exp(0.15 * along).clamp(0.2, 6.0) } else { (1.0 + 0.05 * along).clamp(0.5, 1.8) };
                    self.warmth[l.to as usize] += c.flame * l.share * blown;
                }
            }
            let over = c.wet - c.fuel.holds();
            if over > 0.0 {
                match self.below[i] {
                    Some(b) => self.runs[b as usize] += over * c.area,
                    None => if let Some(yard) = &mut self.yard { yard.pour(c.at + c.face.flat() * 0.8, over * c.area) },
                }
            }
        }
        let (dry, cold) = (0.55 + 0.9 * self.air.drought.clamp(0.0, 1.0), self.air.cold);
        for i in 0..n {
            let c = &mut self.cells[i];
            c.wet = c.wet.min(c.fuel.holds());
            let mut warm = self.warmth[i] * self.tuning.spread * if c.fuel.is_wild() { dry } else { 1.0 };
            if c.wet > 0.0 || c.ice > 0.0 {
                // Wet wood stays cool until the water is gone.
                let boil = ((warm * 0.20 + c.flame * 0.10 + c.coals * 0.035 + 0.0006 * dry) * STEP).min(c.wet);
                c.wet -= boil;
                self.boiled[i] += if warm + c.flame > 0.01 { boil * c.area } else { 0.0 };
                warm *= 0.12;
            }
            c.heat = (c.heat + (warm - c.heat / 45.0) * STEP).clamp(0.0, 1.6);
            if c.flame > 0.0 {
                let full = (c.left * 3.0).min(1.0) * (1.0 - 0.7 * (c.wet / c.fuel.holds()).min(1.0));
                let grows = STEP / c.fuel.grows();
                c.flame = math::approach(c.flame, full, grows);
                c.heat = c.heat.max(1.0);
                c.coals = math::approach(c.coals, 1.0, STEP / 20.0);
                let before = c.left;
                c.left = (c.left - c.flame * STEP / c.fuel.lasts()).max(0.0);
                if before > 0.12 && c.left <= 0.12 {
                    self.fallen += 1;
                }
                if c.left <= 0.0 {
                    (c.flame, c.coals) = (0.0, c.coals * 0.3);
                }
            } else {
                if c.wet <= 0.02 && c.ice <= 0.0 && c.coals > site::COMES_BACK && c.left > 0.05 {
                    c.heat += c.coals * 0.09 * self.tuning.relight * STEP;
                }
                c.coals *= 1.0 - STEP / 160.0;
                if c.heat >= 1.0 && c.wet <= 0.02 && c.ice <= 0.0 && c.left > 0.05 {
                    c.flame = 0.06;
                    self.caught += 1;
                }
                if cold < 0.0 && c.heat < 0.25 && c.wet > 0.0 {
                    let set = (-cold * 0.004 * self.tuning.freeze * STEP).min(c.wet);
                    c.wet -= set;
                    c.ice = (c.ice + set).min(40.0);
                }
            }
            if c.ice > 0.0 && (c.heat > 0.3 || cold > 0.0) {
                let thaw = ((c.heat * 0.4 + cold.max(0.0) * 0.001) * STEP).min(c.ice);
                c.ice -= thaw;
                c.wet += thaw;
            }
        }
        for i in 0..n {
            if self.runs[i] > 0.0 {
                let depth = self.runs[i] / self.cells[i].area;
                self.douse(i, depth * 0.8);
            }
        }
        self.throw_embers();
    }

    /// Litres on a square metre of one patch.
    fn douse(&mut self, i: usize, depth: f64) {
        let c = &mut self.cells[i];
        let share = depth / (c.fuel.needs() * self.tuning.need).max(0.01);
        self.boiled[i] += depth * 0.5 * c.heat.min(1.0) * c.area;
        c.wet += depth * (1.0 - 0.5 * c.heat.min(1.0));
        c.flame = if c.flame - share < 0.04 { 0.0 } else { c.flame - share };
        c.heat = (c.heat - 0.8 * share).max(0.0);
        c.coals = (c.coals - 0.26 * share).max(0.0);
    }

    /// Water arrives: on a house if `solid`, on the land if not. Whatever finds nothing to wet lies on the yard.
    pub fn strike(&mut self, at: V3, radius: f64, litres: f64, solid: bool) {
        if self.links.len() != self.cells.len() {
            self.join();
        }
        let close = |c: &Cell| {
            let reach = radius + c.half;
            let d = (c.at - at).length_sq() / (reach * reach);
            if c.fuel.is_wild() == solid || d >= 1.0 { 0.0 } else { 1.0 - d }
        };
        let whole: f64 = self.cells.iter().map(|c| close(c) * c.area).sum();
        if whole > 0.0 {
            for i in 0..self.cells.len() {
                let w = close(&self.cells[i]);
                if w > 0.0 {
                    self.douse(i, litres * w / whole);
                }
            }
        } else if let Some(yard) = &mut self.yard {
            yard.pour(at, litres);
        }
    }

    /// Inside one of its houses.
    pub fn is_solid(&self, at: V3) -> bool {
        self.houses.iter().any(|h| h.holds(at))
    }

    /// How slippery the ground is from water that froze, 0..1.
    pub fn slip(&self, at: V3) -> f64 {
        self.yard.as_ref().map_or(0.0, |y| y.slip(at))
    }

    /// The hot air going up, metres a second: McCaffrey's plume over each hearth, the strongest of them, and uneasy.
    pub fn updraught(&self, at: V3) -> V3 {
        let mut up: f64 = 0.0;
        for h in &self.hearths {
            let above = at.y - h.at.y;
            if above > 0.0 && h.power > 20.0 {
                let d = at - h.at - self.air.wind * (above / 9.0);
                let wide = 0.5 * h.wide + 0.14 * above + 1.0;
                let off = d.flat().length_sq() / (wide * wide);
                if off < 6.0 {
                    up = up.max((1.1 * math::pow(h.power / above.max(3.0), 1.0 / 3.0)).min(16.0) * math::exp(-off));
                }
            }
        }
        if up < 0.05 {
            return V3::ZERO;
        }
        let t = self.tick as f64 * DT;
        let shake = |rate: f64, of: f64| math::sin(t * rate + of) * math::sin(t * rate * 0.37 + of * 2.3);
        v3(0.35 * up * shake(5.3, at.z * 0.2), up * (0.8 + 0.35 * shake(4.1, at.x * 0.2)), 0.35 * up * shake(6.1, at.x * 0.23))
    }

    /// Kilowatts on a square metre that faces the fire. About 2 is as much as bare skin stands for long, 12 and wood chars.
    pub fn heat_at(&self, at: V3) -> f64 {
        self.hearths.iter().map(|h| 0.25 * h.power / (4.0 * math::PI * ((at - h.at).length_sq() + 0.25 * h.wide * h.wide).max(1.0))).sum()
    }

    fn land_embers(&mut self) {
        let now = self.tick;
        for e in self.embers.iter().filter(|e| e.lands <= now) {
            let c = &mut self.cells[e.cell as usize];
            if c.wet < 0.1 && c.ice <= 0.0 && c.flame <= 0.0 && c.left > 0.3 {
                (c.flame, c.heat) = (0.08, 1.0);
                self.caught += 1;
            }
        }
        self.embers.retain(|e| e.lands > now);
    }

    /// Once a second a tall fire in a wind may send an ember over whatever holds it.
    fn throw_embers(&mut self) {
        let speed = self.air.wind.flat().length();
        if !self.tick.is_multiple_of(120) || speed < 5.0 {
            return;
        }
        let second = (self.tick / 120) as i32;
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.flame < 0.6 || !matches!(c.fuel, Fuel::Spruce | Fuel::Brush) || self.embers.len() >= 6 {
                continue;
            }
            let often = 0.0007 * (speed - 4.0) * self.air.drought.max(0.2) * self.tuning.embers;
            if pick(self.seed ^ 0xE3B, i as i32, second) < often {
                let far = between(self.seed ^ 0xE3C, i as i32, second, 2.5, 8.0) * speed;
                let aside = between(self.seed ^ 0xE3D, i as i32, second, -0.3, 0.3) * far;
                let way = self.air.wind.flat().unit();
                let to = c.at + way * far + v3(way.z, 0.0, -way.x) * aside;
                let near = (0..self.cells.len()).filter(|&j| self.cells[j].fuel.is_wild() && self.cells[j].flame <= 0.0)
                    .find(|&j| { let d = self.cells[j].at - to; d.x.abs() < self.cells[j].half && d.z.abs() < self.cells[j].half });
                if let Some(j) = near {
                    let takes = (far / (0.8 * speed) * 120.0) as u64;
                    self.embers.push(Ember { from: c.at, to: self.cells[j].at, left: self.tick, lands: self.tick + takes, cell: j as u32 });
                }
            }
        }
    }

    fn gather(&mut self) {
        self.hearths.clear();
        for (i, c) in self.cells.iter().enumerate() {
            let (power, steam) = (c.flame * c.area * c.fuel.power(), self.boiled[i] / STEP);
            if power < 1.0 && steam < 0.02 {
                continue;
            }
            let wild = c.fuel.is_wild();
            let size = if wild { 36.0 } else { 5.0 };
            let key = ((c.at.x / size).floor() as i32, (c.at.z / size).floor() as i32, wild);
            let weight = power + 40.0 * steam;
            match self.hearths.iter_mut().find(|h| h.key == key) {
                Some(h) => {
                    let old = h.power + 40.0 * h.steam;
                    h.at = h.at.lerp(c.at, weight / (old + weight));
                    h.power += power;
                    h.steam += steam;
                }
                None => self.hearths.push(Hearth { at: c.at, power, steam, wide: size, key }),
            }
        }
        self.boiled.fill(0.0);
    }

    /// Ten times a second one puff of smoke, and one of steam if there is any, from wherever there is most.
    fn puff(&mut self) {
        for white in [false, true] {
            let of = |h: &Hearth| if white { h.steam } else { h.power };
            let whole: f64 = self.hearths.iter().map(of).sum();
            if whole < if white { 0.3 } else { 25.0 } {
                continue;
            }
            self.puffed = self.puffed.wrapping_add(1);
            let dice = |what: i32, low: f64, high: f64| between(self.seed ^ 0x50F, self.puffed, what, low, high);
            let mut at = dice(0, 0.0, whole);
            let Some(h) = self.hearths.iter().find(|h| { at -= of(h); at <= 0.0 }).or(self.hearths.last()).copied() else { continue };
            let wild = h.key.2;
            let big = if white { math::pow(whole, 0.25) } else { math::pow(whole / 1000.0, 0.25).max(0.45) };
            let spot = h.at + v3(dice(1, -0.4, 0.4) * h.wide, 0.6, dice(2, -0.4, 0.4) * h.wide);
            let puff = if white {
                Smoke { at: spot, rise: 3.2, radius: 0.8 * big, grows: 0.9 * big, age: 0.0, lasts: 5.5, thick: 0.34, shade: 0.86, seed: dice(3, 0.0, 1.0) }
            } else {
                let rise = (1.1 * math::pow(h.power.max(30.0) / 6.0, 1.0 / 3.0)).min(11.0);
                let shade = if wild { dice(4, 0.34, 0.46) } else { dice(4, 0.10, 0.20) };
                Smoke {
                    at: spot + V3::UP * (1.5 * big), rise, radius: if wild { 3.4 } else { 1.2 } * big, grows: 0.75 * big, age: 0.0,
                    lasts: dice(5, 14.0, 20.0), thick: 0.62, shade, seed: dice(3, 0.0, 1.0),
                }
            };
            if self.smoke.len() >= SMOKE {
                self.smoke.remove(0);
            }
            self.smoke.push(puff);
        }
    }

    fn drift(&mut self) {
        for s in &mut self.smoke {
            s.age += DT;
            s.rise *= 1.0 - DT / 11.0;
            s.radius += s.grows * DT;
            s.at += (self.air.wind * (0.35 + 0.65 * (s.age / 4.0).min(1.0)) + V3::UP * s.rise) * DT;
        }
        self.smoke.retain(|s| s.age < s.lasts);
    }
}
