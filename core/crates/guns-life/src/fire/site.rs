//! What there is to burn: houses cut into patches of wall and roof, hillsides into squares, and the yard that
//! takes the water.
use super::{Cell, Fire, Fuel, Link};
use guns_core::{V3, math, v3};

/// Coals hotter than this come back by themselves once they are dry.
pub(super) const COMES_BACK: f64 = 0.32;
/// A patch of wall, metres across.
const PANEL: f64 = 1.6;

/// A plain house or shed with its ridge along its length.
#[derive(Clone, Copy, Debug)]
pub struct House {
    /// Its middle, on the ground.
    pub at: V3,
    /// Compass heading of its length, radians.
    pub heading: f64,
    pub length: f64,
    pub width: f64,
    /// From the ground to the ridge.
    pub height: f64,
}

impl House {
    pub fn along(&self) -> V3 {
        V3::from_heading(self.heading, 0.0)
    }
    pub fn across(&self) -> V3 {
        let a = self.along();
        v3(a.z, 0.0, -a.x)
    }
    /// The middle of the door's sill, on the long side that faces `across`. Its floor is 0.16 m over `at`.
    pub fn door(&self) -> V3 {
        let along = if self.eaves() >= 4.8 { 0.0 } else {
            -self.length * 0.5 * 0.42 + 0.5 * (self.length * 0.24).clamp(2.2, 2.8)
        };
        self.place(along, self.width * 0.5, 0.16)
    }

    /// The same house stood on what one sees there: as high as its highest corner will let it, but never so high
    /// that its door is more than a step over the snow in front of it. What it stands over is its foundation.
    pub fn stand(self, seen: impl Fn(f64, f64) -> f64) -> House {
        let (hl, hw) = (self.length * 0.5, self.width * 0.5);
        let corner = |a: f64, b: f64| {
            let p = self.place(a, b, 0.0);
            seen(p.x, p.z)
        };
        let highest = [(-hl, -hw), (hl, -hw), (-hl, hw), (hl, hw)].into_iter().map(|(a, b)| corner(a, b)).fold(f64::MIN, f64::max);
        let step = self.door() + self.across() * 1.0;
        let front = seen(step.x, step.z);
        // The sill may stand from 0 to 0.6 m over the snow in front of the door; keep it 0.1 to 0.5.
        let y = highest.min(front + 0.5 - 0.16).max(front + 0.1 - 0.16);
        House { at: v3(self.at.x, y, self.at.z), ..self }
    }

    /// How far the roof rises from the eaves to the ridge.
    pub fn rise(&self) -> f64 {
        (self.width * 0.25).min(self.height * 0.45)
    }
    pub fn eaves(&self) -> f64 {
        self.height - self.rise()
    }
    /// A place on or in it: metres along, across and up.
    pub fn place(&self, along: f64, across: f64, up: f64) -> V3 {
        self.at + self.along() * along + self.across() * across + V3::UP * up
    }
    pub fn holds(&self, p: V3) -> bool {
        let d = p - self.at;
        let (x, z) = (d.dot(self.along()).abs(), d.dot(self.across()).abs());
        let half = self.width * 0.5;
        x < self.length * 0.5 && z < half && d.y > -1.0 && d.y < self.eaves() + self.rise() * (1.0 - z / half)
    }
}

/// The ground round the houses, in squares: water that ran off lies here, and freezes.
#[derive(Clone, Debug)]
pub struct Yard {
    /// Its south-west corner.
    pub from: V3,
    /// Litres on a square metre, and how many of them are ice.
    lies: Vec<[f64; 2]>,
    any: bool,
}

impl Yard {
    pub const SIDE: usize = 44;
    /// Metres.
    pub const SQUARE: f64 = 2.0;

    fn round(at: V3) -> Yard {
        let half = Yard::SIDE as f64 * Yard::SQUARE * 0.5;
        Yard { from: at - v3(half, 0.0, half), lies: vec![[0.0; 2]; Yard::SIDE * Yard::SIDE], any: false }
    }
    fn index(&self, at: V3) -> Option<usize> {
        let d = (at - self.from) * (1.0 / Yard::SQUARE);
        let side = Yard::SIDE as f64;
        (d.x >= 0.0 && d.z >= 0.0 && d.x < side && d.z < side).then(|| d.z as usize * Yard::SIDE + d.x as usize)
    }
    pub(super) fn pour(&mut self, at: V3, litres: f64) {
        if let Some(i) = self.index(at) {
            self.lies[i][0] += litres / (Yard::SQUARE * Yard::SQUARE);
            self.any = true;
        }
    }
    pub(super) fn step(&mut self, cold: f64, freeze: f64, step: f64) {
        if !self.any {
            return;
        }
        // More than a few millimetres runs on to the four squares round it.
        let before = self.lies.clone();
        let n = Yard::SIDE;
        for z in 0..n {
            for x in 0..n {
                let i = z * n + x;
                let over = (before[i][0] - 3.0).max(0.0) * 0.5 * step;
                let mut gets = -over;
                let mut from = |j: usize| gets += (before[j][0] - 3.0).max(0.0) * 0.125 * step;
                if x > 0 { from(i - 1) }
                if x + 1 < n { from(i + 1) }
                if z > 0 { from(i - n) }
                if z + 1 < n { from(i + n) }
                let [water, ice] = &mut self.lies[i];
                *water += gets;
                if cold < 0.0 {
                    let set = (-cold * 0.006 * freeze * step).min(*water);
                    (*water, *ice) = (*water - set, *ice + set);
                } else {
                    let thaw = (cold * 0.0008 * step).min(*ice);
                    (*water, *ice) = ((*water + thaw - 0.004 * step).max(0.0), *ice - thaw);
                }
            }
        }
    }
    pub fn slip(&self, at: V3) -> f64 {
        self.index(at).map_or(0.0, |i| (self.lies[i][1] / 1.5).min(1.0))
    }
    /// Every square with something on it: its middle (at the yard's own height), millimetres of water and of ice.
    pub fn squares(&self) -> impl Iterator<Item = (V3, f64, f64)> + '_ {
        self.lies.iter().enumerate().filter(|(_, l)| l[0] + l[1] > 0.05).map(|(i, l)| {
            let (x, z) = ((i % Yard::SIDE) as f64 + 0.5, (i / Yard::SIDE) as f64 + 0.5);
            (self.from + v3(x * Yard::SQUARE, 0.0, z * Yard::SQUARE), l[0], l[1])
        })
    }
}

impl Fire {
    fn patch(&mut self, at: V3, face: V3, area: f64, fuel: Fuel) {
        self.cells.push(Cell {
            at, face, half: area.sqrt() * 0.5, area, fuel, left: 1.0, heat: 0.0, flame: 0.0, coals: 0.0, wet: 0.0, ice: 0.0,
        });
    }

    /// A house that can burn. The first one also gets the yard.
    pub fn house(&mut self, h: House) {
        if self.yard.is_none() {
            self.yard = Some(Yard::round(h.at));
        }
        let eaves = h.eaves();
        let rows = (eaves / PANEL).round().max(1.0);
        for (long, half, side, out) in [(true, h.length * 0.5, h.width * 0.5, h.across()), (false, h.width * 0.5, h.length * 0.5, h.along())] {
            let columns = (half * 2.0 / PANEL).round().max(1.0);
            let area = half * 2.0 / columns * eaves / rows;
            for turn in [1.0, -1.0] {
                for c in 0..columns as usize {
                    for r in 0..rows as usize {
                        let (s, up) = (((c as f64 + 0.5) / columns * 2.0 - 1.0) * half, (r as f64 + 0.5) / rows * eaves);
                        let at = if long { h.place(s, side * turn, up) } else { h.place(side * turn, s, up) };
                        self.patch(at, out * turn, area, Fuel::Timber);
                    }
                }
            }
        }
        for end in [1.0, -1.0] {
            self.patch(h.place(h.length * 0.5 * end, 0.0, eaves + h.rise() * 0.4), h.along() * end, h.width * h.rise() * 0.5, Fuel::Timber);
        }
        let slope = (h.width * h.width * 0.25 + h.rise() * h.rise()).sqrt();
        let (columns, rows) = ((h.length / PANEL).round().max(1.0), (slope / PANEL).round().max(1.0));
        for turn in [1.0, -1.0] {
            let face = (h.across() * (turn * h.rise()) + V3::UP * (h.width * 0.5)).unit();
            for c in 0..columns as usize {
                for r in 0..rows as usize {
                    let s = ((c as f64 + 0.5) / columns - 0.5) * h.length;
                    let t = (r as f64 + 0.5) / rows;
                    let at = h.place(s, turn * h.width * 0.5 * (1.0 - t), eaves + h.rise() * t);
                    self.patch(at, face, h.length / columns * slope / rows, Fuel::Roof);
                }
            }
        }
        self.houses.push(h);
    }

    /// A piece of country, `square` metres to a patch. `fuel` says what grows at a place east and north, or nothing.
    pub fn hillside(&mut self, middle: [f64; 2], heading: f64, size: [f64; 2], square: f64,
                    ground: impl Fn(f64, f64) -> f64, fuel: impl Fn(f64, f64) -> Option<Fuel>) {
        let along = V3::from_heading(heading, 0.0);
        let across = v3(along.z, 0.0, -along.x);
        let [long, wide] = size.map(|s| (s / square).round().max(1.0));
        for a in 0..long as usize {
            for b in 0..wide as usize {
                let p = v3(middle[0], 0.0, middle[1]) + along * ((a as f64 + 0.5 - long * 0.5) * square)
                    + across * ((b as f64 + 0.5 - wide * 0.5) * square);
                if let Some(fuel) = fuel(p.x, p.z) {
                    self.patch(v3(p.x, ground(p.x, p.z), p.z), V3::UP, square * square, fuel);
                }
            }
        }
    }

    /// Finds out which patch warms which. Once, when the last one has been added.
    pub(super) fn join(&mut self) {
        let n = self.cells.len();
        self.links = vec![Vec::new(); n];
        self.below = vec![None; n];
        self.warmth = vec![0.0; n];
        self.runs = vec![0.0; n];
        self.boiled = vec![0.0; n];
        for i in 0..n {
            let a = self.cells[i];
            let mut lowest = -0.3;
            for j in 0..n {
                let b = self.cells[j];
                let wild = a.fuel.is_wild() && b.fuel.is_wild();
                let d = b.at - a.at;
                let near = d.length() / (a.half + b.half);
                if i == j || near > if wild { 1.6 } else { 2.3 } {
                    continue;
                }
                let way = d.unit();
                let share = if wild {
                    // Twice as fast for every ten degrees uphill, which is McArthur's rule.
                    let slope = math::asin(way.y.clamp(-0.5, 0.5)) * 180.0 / math::PI;
                    0.034 / (near * near) * math::exp(0.0693 * slope)
                } else {
                    0.016 / (near * near).max(0.8) * (1.0 + 3.2 * way.y.max(0.0) + 0.6 * way.y.min(0.0))
                };
                self.links[i].push(Link { to: j as u32, share, way: way.flat(), wild });
                if !a.fuel.is_wild() && !b.fuel.is_wild() && near < 1.6 && way.y < lowest {
                    lowest = way.y;
                    self.below[i] = Some(j as u32);
                }
            }
        }
    }
}
