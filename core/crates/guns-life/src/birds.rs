//! Birds: geese in a V, gulls, crows, an eagle. They keep to a circuit of their own until a jet comes,
//! and then each breaks away on its own line, tumbles, and finds its way back.

use crate::chance::{between, hash, pick, wander};
use crate::country::Country;
use crate::ears::{Ears, Startle};
use crate::route::Route;
use crate::picture::{Body, Moment, Picture, Shape};
use guns_core::math::{TAU, exp, sin, sin_cos, smoothstep};
use guns_core::{Quat, V3, v3};
use std::sync::Arc;

/// A round trip through the air that clears the ground below.
#[derive(Clone, Debug)]
pub struct Circuit {
    centre: [f64; 2],
    /// Half its length each way, and the way it lies.
    half: [f64; 2],
    lie: (f64, f64),
    heights: [f64; Circuit::PARTS],
    /// Radians a second.
    pace: f64,
}

impl Circuit {
    const PARTS: usize = 32;

    pub fn new(centre: [f64; 2], half: [f64; 2], lie: f64, speed: f64, above: f64, land: &dyn Country) -> Circuit {
        let mut c = Circuit { centre, half, lie: sin_cos(lie), heights: [0.0; Circuit::PARTS], pace: speed * 2.0 / (half[0] + half[1]) };
        let ground: [f64; Circuit::PARTS] = core::array::from_fn(|k| {
            let [x, z] = c.level(TAU * k as f64 / Circuit::PARTS as f64);
            land.height(x, z)
        });
        let around = |all: &[f64; Circuit::PARTS], k: usize, d: usize| [all[(k + Circuit::PARTS - d) % Circuit::PARTS], all[k], all[(k + d) % Circuit::PARTS]];
        let mut h: [f64; Circuit::PARTS] = core::array::from_fn(|k| around(&ground, k, 1).into_iter().fold(f64::MIN, f64::max));
        for _ in 0..4 {
            h = core::array::from_fn(|k| {
                let [a, b, c] = around(&h, k, 1);
                (0.25 * a + 0.5 * b + 0.25 * c).max(ground[k])
            });
        }
        c.heights = h.map(|v| v + above);
        c
    }

    fn level(&self, angle: f64) -> [f64; 2] {
        let (s, c) = sin_cos(angle);
        let (x, y) = (c * self.half[0], s * self.half[1]);
        [self.centre[0] + x * self.lie.1 - y * self.lie.0, self.centre[1] + x * self.lie.0 + y * self.lie.1]
    }

    /// Where it has got to and how fast it goes.
    pub fn at(&self, time: f64) -> (V3, V3) {
        let angle = (time * self.pace).rem_euclid(TAU);
        let (s, c) = sin_cos(angle);
        let part = angle / TAU * Circuit::PARTS as f64;
        let k = part as usize % Circuit::PARTS;
        let t = part - part.floor();
        let h = |d: usize| self.heights[(k + d + Circuit::PARTS - 1) % Circuit::PARTS];
        // A curve through the middles of the parts, smooth in its slope.
        let y = 0.5 * ((h(0) + h(1)) * (1.0 - t) * (1.0 - t) + (h(1) + h(2)) * t * t) + 2.0 * h(1) * t * (1.0 - t);
        let climb = ((h(1) - h(0)) * (1.0 - t) + (h(2) - h(1)) * t) * self.pace * Circuit::PARTS as f64 / TAU;
        let (x, z) = (c * self.half[0], s * self.half[1]);
        let (vx, vz) = (-s * self.half[0] * self.pace, c * self.half[1] * self.pace);
        let (ls, lc) = self.lie;
        (v3(self.centre[0] + x * lc - z * ls, y, self.centre[1] + x * ls + z * lc), v3(vx * lc - vz * ls, climb, vx * ls + vz * lc))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Two lines behind a leader, one longer than the other.
    Vee,
    /// A loose cloud this many metres across, each bird circling in it.
    Cloud(f64),
    /// On the ground, spread this many metres across, until something puts them all up at once.
    Field(f64),
}

/// What a flock goes along.
pub enum Path {
    Round(Box<Circuit>),
    /// Over the ground a plough has just turned, behind it.
    Behind { route: Arc<Route>, ahead: f64 },
    /// Down in a field, feeding.
    Resting(V3),
}

impl Path {
    pub fn at(&self, time: f64) -> (V3, V3) {
        match self {
            Path::Round(c) => c.at(time),
            Path::Behind { route, ahead } => {
                let spot = route.at_time(time + ahead - 4.5);
                (spot.at + V3::UP * 5.5, spot.vel)
            }
            Path::Resting(at) => (*at, V3::ZERO),
        }
    }

    /// A circle that holds it: middle and radius.
    fn bounds(&self) -> ([f64; 2], f64) {
        match self {
            Path::Round(c) => (c.centre, c.half[0].max(c.half[1])),
            Path::Behind { route, .. } => ([route.centre.x, route.centre.z], route.reach),
            Path::Resting(at) => ([at.x, at.z], 0.0),
        }
    }
}

pub struct Flock {
    pub shape: Shape,
    pub count: i32,
    pub order: Order,
    pub seed: u32,
    pub path: Path,
    /// Seconds ahead on it.
    pub ahead: f64,
    pub ears: Ears,
    pub tint: [f32; 3],
}

/// Wingbeats a second, how wide, and what share of the time it glides.
fn wings(shape: Shape) -> (f64, f64, f64) {
    match shape {
        Shape::Goose | Shape::SnowGoose => (3.6, 0.62, 0.0),
        Shape::Gull => (2.7, 0.60, 0.45),
        Shape::Crow => (3.4, 0.75, 0.2),
        Shape::Crane => (2.3, 0.50, 0.35),
        _ => (1.6, 0.5, 0.96),
    }
}

/// Seconds for a frightened bird to get clear, how long it stays there, and to come back.
const CLEAR: f64 = 3.0;
const STAY: f64 = 10.0;
const BACK: f64 = 16.0;

/// How far one bird has broken away, 0..1, and how fast that changes.
fn broken(t: f64) -> (f64, f64) {
    if t <= 0.0 {
        (0.0, 0.0)
    } else if t < STAY {
        let left = exp(-t / (CLEAR * 0.45));
        (1.0 - left * (1.0 + t / (CLEAR * 0.45)), left * t / (CLEAR * 0.45 * CLEAR * 0.45))
    } else {
        let u = ((t - STAY) / BACK).min(1.0);
        (1.0 - u * u * (3.0 - 2.0 * u), -6.0 * u * (1.0 - u) / BACK)
    }
}

impl Flock {
    pub fn centre(&self, time: f64) -> V3 {
        self.path.at(time + self.ahead).0
    }

    /// A ball that holds them all, frightened or not.
    pub fn reach(&self) -> f64 {
        140.0 + match self.order {
            Order::Vee => self.count as f64 * 1.6,
            Order::Cloud(across) => across,
            Order::Field(across) => across + 60.0,
        }
    }

    /// Where bird `k` is and how it moves, left alone.
    fn calm(&self, k: i32, time: f64) -> (V3, V3) {
        let own = |what: i32| pick(self.seed, k, what);
        match self.order {
            Order::Vee => {
                // The leader, then left and right in turn, until the short side is full.
                let short = (self.count - 1) * (30 + (pick(self.seed, -1, 4) * 20.0) as i32) / 100;
                let (hand, place) = if k == 0 {
                    (0.0, 0)
                } else if k <= 2 * short {
                    (if k % 2 == 0 { 1.0 } else { -1.0 }, (k + 1) / 2)
                } else {
                    (-1.0, k - short)
                };
                let hand = if self.seed & 64 == 0 { hand } else { -hand };
                let place = place as f64;
                let (sway, _) = sin_cos(time * 0.7 + own(1) * TAU);
                let back = place * 1.75 + 0.35 * sway + 0.5 * (own(2) - 0.5) + 0.9 * wander(time * 0.11 + place * 0.13, self.seed ^ 3);
                let out = place * 1.30 + 0.25 * sin(time * 0.53 + own(3) * TAU) + 0.6 * wander(time * 0.09 + place * 0.21, self.seed ^ 4) * (place * 0.2).min(1.0);
                // Each follows the path the one in front has flown.
                let speed = 16.5;
                let (at, vel) = self.path.at(time + self.ahead - back / speed);
                let way = vel.unit_or(V3::FORWARD);
                let right = v3(way.z, 0.0, -way.x).unit_or(V3::RIGHT);
                (at + right * (hand * out) + V3::UP * (0.35 * sin(time * 0.61 + place * 0.55)), vel)
            }
            Order::Field(across) => {
                let (at, _) = self.path.at(time);
                let r = across * 0.5 * own(1).sqrt();
                let walk = v3(wander(time / 19.0 + own(3) * 70.0, self.seed ^ k as u32), 0.0, wander(time / 21.0 + own(4) * 70.0, self.seed ^ k as u32 ^ 3)) * 1.6;
                (at + V3::from_heading(own(2) * TAU, 0.0) * r + walk, V3::ZERO)
            }
            Order::Cloud(across) => {
                let (at, vel) = self.path.at(time + self.ahead);
                let r = across * 0.5 * (0.25 + 0.75 * own(1));
                let pace = between(self.seed, k, 2, 7.0, 11.0) / r.max(6.0) * if own(3) < 0.72 { 1.0 } else { -1.0 };
                let turn = own(4) * TAU;
                let (s, c) = sin_cos(time * pace + turn);
                let (s2, c2) = sin_cos(time * pace * 1.618 + turn * 3.0);
                let (s3, c3) = sin_cos(time * pace * 0.73 + turn * 5.0);
                let off = v3(r * (c + 0.35 * c2), r * 0.28 * s3 + (own(5) - 0.5) * across * 0.25, r * (s - 0.35 * s2));
                let going = v3(-r * pace * (s + 0.35 * 1.618 * s2), r * 0.28 * 0.73 * pace * c3, r * pace * (c - 0.35 * 1.618 * c2));
                (at + off, vel + going)
            }
        }
    }

    /// A bird of a flock that was feeding, once it has gone up: out to its own side of the jet's line, high
    /// and then round in a wide wheel, and down again where it was.
    fn risen(&self, k: i32, time: f64) -> (V3, V3, f64) {
        let (home, _) = self.calm(k, time);
        let Some((since, s)) = self.ears.since(time) else { return (home, V3::ZERO, 0.0) };
        let own = |what: i32| pick(self.seed, k, what);
        let t = since - 0.05 - 1.1 * own(20) * own(21);
        let whole = STAY * 2.0 + BACK;
        if t <= 0.0 || t >= whole {
            return (home, V3::ZERO, 0.0);
        }
        let line = s.vel.flat().unit_or(V3::FORWARD);
        let right = v3(line.z, 0.0, -line.x);
        let off = (home - s.from).dot(right);
        let hand = if off.abs() > 6.0 { off.signum() } else { (own(22) - 0.5).signum() };
        // Never less than this far from the line the jet flies along, once it is there.
        let aside = (between(self.seed, k, 23, 36.0, 112.0) - off.abs()).max(10.0);
        let place = |t: f64| {
            let up = smoothstep(t, 0.0, 4.5) * (1.0 - smoothstep(t, whole - 13.0, whole));
            let (out, _) = broken(t);
            let gone = if t < STAY { out } else { 1.0 - smoothstep(t, STAY * 1.6, whole - 1.0) };
            let (sin, cos) = sin_cos(t * 0.24 * hand);
            let wheel = (line * sin + right * (hand * (1.0 - cos))) * (46.0 * smoothstep(t, 2.0, 9.0) * (1.0 - smoothstep(t, STAY * 1.4, whole - 1.0)));
            home + right * (hand * aside * gone) + wheel + V3::UP * (up * between(self.seed, k, 24, 5.0, 34.0))
        };
        let at = place(t);
        (at, (place(t + 0.02) - at) * 50.0, t)
    }

    /// The same bird with what the jet has done to it.
    pub fn bird(&self, k: i32, time: f64) -> (V3, V3, f64) {
        if matches!(self.order, Order::Field(_)) {
            return self.risen(k, time);
        }
        let (mut at, mut vel) = self.calm(k, time);
        let Some((since, startle)) = self.ears.since(time) else { return (at, vel, 0.0) };
        let slow = 0.04 + 0.30 * pick(self.seed, k, 20);
        let (gone, going) = broken(since - slow);
        if gone <= 0.0 && going == 0.0 {
            return (at, vel, 0.0);
        }
        let (away, far) = self.escape(k, startle);
        at += away * (far * gone);
        vel += away * (far * going);
        (at, vel, since - slow)
    }

    /// The way bird `k` breaks, and how far it goes. Settled when the sound comes, and then kept.
    fn escape(&self, k: i32, s: &Startle) -> (V3, f64) {
        let (at, _) = self.calm(k, s.time);
        // Away from the line the jet flies along.
        let line = s.vel.unit_or(V3::FORWARD);
        let off = (at - s.from).reject(line);
        let own = |what: i32| pick(self.seed, k, what) * 2.0 - 1.0;
        // Each to its own side of that line, and a little along it.
        let right = v3(line.z, 0.0, -line.x).unit_or(V3::RIGHT);
        let side = if off.length() > 3.0 { off.unit() } else { right * own(21).signum() };
        let way = side + right.cross(line) * (0.35 * own(22)) + line * (0.45 * own(23));
        // Down is quickest, but not into the ground.
        let way = v3(way.x, way.y.max(-0.25) + 0.10, way.z).unit_or(right);
        // One in a swirl may have to cross the line first.
        let swirl = if let Order::Cloud(across) = self.order { across * 0.6 } else { 0.0 };
        (way, between(self.seed, k, 24, 62.0, 98.0) + swirl)
    }

    /// Whether it ever comes within so many metres of a place, on the level.
    pub fn visits(&self, place: [f64; 2], reach: f64) -> bool {
        let (middle, round) = self.path.bounds();
        let (x, z) = (middle[0] - place[0], middle[1] - place[1]);
        (x * x + z * z).sqrt() < reach + round + self.reach()
    }

    /// A little larger than life, or nobody at four hundred knots would see them. A great flock lifting off
    /// is there to be seen, so its birds are larger still.
    fn large(&self) -> f64 {
        if matches!(self.order, Order::Field(_)) { 1.9 } else { 1.35 }
    }

    pub fn show(&self, now: &Moment<'_>, out: &mut Picture) {
        let Moment { time, sight, land, .. } = *now;
        let centre = self.centre(time);
        if !sight.shows(centre, 1.2) && !sight.holds(centre, self.reach()) || (centre - sight.eye).length() > if matches!(self.order, Order::Field(_)) { 3_200.0 } else { 2_600.0 } {
            return;
        }
        let (beat, wide, glide) = wings(self.shape);
        for k in 0..self.count {
            let (mut at, vel, scared) = self.bird(k, time);
            if !sight.shows(at, 0.9) {
                continue;
            }
            let own = |what: i32| pick(self.seed, k, what);
            let down = matches!(self.order, Order::Field(_)) && scared <= 0.0;
            at.y = at.y.max(land.height(at.x, at.z) + if down { 0.42 } else { 1.0 });
            if down {
                // Wings shut, walking about.
                let shade = 0.85 + 0.3 * own(12) as f32;
                let turn = Quat::from_heading_pitch_bank(own(14) * TAU + 1.5 * wander(time / 13.0 + own(15) * 40.0, self.seed ^ k as u32), 0.12, 0.0);
                out.add(Body { shape: self.shape, at, turn, scale: (self.large() * (0.92 + 0.16 * own(13))) as f32, tint: self.tint.map(|v| v * shade), pose: [0.0, 0.0, -1.25, 0.0], vel });
                continue;
            }
            let fright = if scared > 0.0 { exp(-scared / 3.5) } else { 0.0 };
            // Beats come faster for a while after a fright, without a jump in where the wing is.
            let extra = if scared > 0.0 { 2.6 * 3.5 * (1.0 - fright) } else { 0.0 };
            let angle = (time * beat * (0.94 + 0.12 * own(6)) + extra + own(7)) * TAU;
            let resting = if glide > 0.0 { smoothstep(wander(time * 0.45 + own(8) * 50.0, self.seed ^ k as u32) * 0.5 + 0.5, 1.0 - glide - 0.12, 1.0 - glide + 0.12) } else { 0.0 };
            let width = wide * (1.0 - 0.94 * resting * (1.0 - fright)) * (1.0 + 0.4 * fright);
            let (yaw, climb) = (vel.heading(), vel.elevation());
            let tumble = fright * 1.3 * sin(scared * (5.0 + 4.0 * own(9)) + own(10) * TAU);
            let lean = match self.order {
                Order::Vee | Order::Field(_) => 0.0,
                Order::Cloud(_) => 0.45 * sin(time * 0.6 + own(11) * TAU),
            };
            let turn = Quat::from_heading_pitch_bank(yaw, climb * 0.7, lean + tumble);
            let shade = 0.85 + 0.3 * own(12) as f32;
            out.add(Body {
                shape: self.shape,
                at,
                turn,
                scale: (self.large() * (0.92 + 0.16 * own(13))) as f32,
                tint: self.tint.map(|v| v * shade),
                pose: [angle.rem_euclid(TAU) as f32, width as f32, (0.10 + 0.12 * resting) as f32, 0.0],
                vel,
            });
        }
    }
}

/// Geese on their way round, over open country.
pub fn geese(centre: [f64; 2], seed: u32, land: &dyn Country) -> Flock {
    let own = |what: i32, low: f64, high: f64| between(seed, 0, what, low, high);
    let circuit = Circuit::new(centre, [own(1, 700.0, 1_300.0), own(2, 380.0, 700.0)], own(3, 0.0, TAU), 16.5, own(4, 35.0, 85.0), land);
    Flock { shape: Shape::Goose, count: own(5, 9.0, 28.0) as i32, order: Order::Vee, seed: hash(seed as i32, 1, 5), ahead: own(6, 0.0, 400.0), path: Path::Round(Box::new(circuit)), ears: Ears::new(430.0, 30.0).watching(5.0), tint: [0.44, 0.37, 0.285] }
}

/// Cranes on their way south, in a long loose line.
pub fn cranes(centre: [f64; 2], seed: u32, land: &dyn Country) -> Flock {
    let flock = geese(centre, seed ^ 0x77, land);
    Flock { shape: Shape::Crane, count: flock.count + 6, tint: [0.36, 0.335, 0.30], ..flock }
}

/// Crows over a field, going nowhere.
pub fn crows(centre: [f64; 2], seed: u32, land: &dyn Country) -> Flock {
    let own = |what: i32, low: f64, high: f64| between(seed, 0, what, low, high);
    let circuit = Circuit::new(centre, [own(1, 40.0, 110.0), own(2, 30.0, 80.0)], own(3, 0.0, TAU), 3.5, own(4, 9.0, 22.0), land);
    Flock { shape: Shape::Crow, count: own(5, 14.0, 46.0) as i32, order: Order::Cloud(own(7, 38.0, 75.0)), seed: hash(seed as i32, 2, 5), ahead: own(6, 0.0, 400.0), path: Path::Round(Box::new(circuit)), ears: Ears::new(400.0, 30.0).watching(6.5), tint: [0.018, 0.018, 0.021] }
}

/// Gulls behind a tractor.
pub fn gulls(route: Arc<Route>, ahead: f64, seed: u32) -> Flock {
    let count = between(seed, 0, 5, 16.0, 48.0) as i32;
    Flock { shape: Shape::Gull, count, order: Order::Cloud(34.0), seed: hash(seed as i32, 4, 5), ahead: 0.0, path: Path::Behind { route, ahead }, ears: Ears::new(400.0, 30.0).watching(6.5), tint: [0.66, 0.66, 0.65] }
}

/// A great many white geese, or grey cranes, feeding in a stubble field.
pub fn feeding(at: [f64; 2], count: i32, seed: u32, land: &dyn Country) -> Flock {
    let white = pick(seed, 0, 1) < 0.7;
    let across = 26.0 + 5.2 * (count as f64).sqrt();
    let at = v3(at[0], land.height(at[0], at[1]), at[1]);
    let (shape, tint) = if white { (Shape::SnowGoose, [0.78, 0.77, 0.74]) } else { (Shape::Crane, [0.36, 0.335, 0.30]) };
    Flock { shape, count, order: Order::Field(across), seed: hash(seed as i32, 7, 5), ahead: 0.0, path: Path::Resting(at), ears: Ears::new(420.0, STAY * 2.0 + BACK + 4.0).watching(5.0), tint }
}

/// Grey cranes resting on a sandbar.
pub fn resting_cranes(at: [f64; 2], count: i32, seed: u32, land: &dyn Country) -> Flock {
    Flock { shape: Shape::Crane, tint: [0.36, 0.335, 0.30], ..feeding(at, count, seed, land) }
}

/// An eagle by itself, hardly moving a wing.
pub fn eagle(centre: [f64; 2], seed: u32, land: &dyn Country) -> Flock {
    let own = |what: i32, low: f64, high: f64| between(seed, 0, what, low, high);
    let circuit = Circuit::new(centre, [own(1, 90.0, 190.0), own(2, 80.0, 160.0)], own(3, 0.0, TAU), 11.0, own(4, 60.0, 150.0), land);
    Flock { shape: Shape::Eagle, count: 1, order: Order::Vee, seed: hash(seed as i32, 3, 5), ahead: own(6, 0.0, 400.0), path: Path::Round(Box::new(circuit)), ears: Ears::new(350.0, 40.0).watching(5.0), tint: [0.075, 0.048, 0.030] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;
    use crate::ears::Noise;

    /// The jet straight through the middle of where they were, at several speeds.
    #[test]
    fn nothing_is_near_the_jet_when_it_comes_through() {
        for (seed, speed) in (0..40).flat_map(|s| [130.0, 230.0, 400.0].map(|v| (s, v))) {
            for mut flock in [geese([0.0, 0.0], seed, &Prairie), cranes([0.0, 0.0], seed, &Prairie), crows([0.0, 0.0], seed, &Prairie), feeding([0.0, 0.0], 120, seed, &Prairie), eagle([0.0, 0.0], seed, &Prairie)] {
                let meet = 60.0;
                let heading = seed as f64 * 0.7;
                let vel = V3::from_heading(heading, 0.0) * speed;
                let there = flock.centre(meet) + V3::UP * if matches!(flock.order, Order::Field(_)) { 30.0 } else { 0.0 };
                let mut nearest = f64::MAX;
                for k in 0..1000 {
                    let time = meet - 12.0 + k as f64 * 0.02;
                    let jet = there + vel * (time - meet);
                    if k % 3 == 0 {
                        flock.ears.listen(&Noise { time, at: jet, vel, loud: 0.8 }, flock.centre(time));
                    }
                    flock.ears.hear(time);
                    nearest = (0..flock.count).map(|b| (flock.bird(b, time).0 - jet).length()).fold(nearest, f64::min);
                }
                assert!(nearest > 25.0, "a {:?} came within {nearest:.0} m of a jet at {speed} m/s", flock.shape);
            }
        }
    }

    #[test]
    fn a_flock_flies_smoothly_and_no_bird_leaps_when_it_is_scared() {
        let mut flock = geese([0.0, 0.0], 9, &Prairie);
        let near = flock.centre(20.0);
        let noise = Noise { time: 19.0, at: near + v3(-200.0, 20.0, 0.0), vel: v3(230.0, 0.0, 0.0), loud: 1.0 };
        let mut widest: f64 = 0.0;
        let mut before: Vec<V3> = Vec::new();
        for k in 0..60 * 60 {
            let time = 10.0 + k as f64 / 60.0;
            if (time - noise.time).abs() < 1e-6 {
                flock.ears.listen(&noise, flock.centre(time));
            }
            flock.ears.hear(time);
            let now: Vec<V3> = (0..flock.count).map(|b| flock.bird(b, time).0).collect();
            for (a, b) in before.iter().zip(&now) {
                assert!((*b - *a).length() < 1.3, "at {time}: {}", (*b - *a).length() * 60.0);
            }
            let middle = flock.centre(time);
            widest = widest.max(now.iter().map(|p| (*p - middle).length()).fold(0.0, f64::max));
            before = now;
        }
        assert!(flock.ears.startle.is_some() && widest > 45.0 && widest < flock.reach(), "{widest}");
        // And in the end they are back in line.
        let (home, _, _) = flock.bird(3, 70.0);
        assert!((home - flock.calm(3, 70.0).0).length() < 0.5);
    }
}
