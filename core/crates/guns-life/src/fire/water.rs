//! Water on its way: from a hose, a roof cannon, a bag under a drone, a bucket under a helicopter or the
//! tank of an aeroplane. It is thrown as parcels that fall, slow down and are blown aside, and whatever they meet gets wet.
use super::Fire;
use crate::chance::between;
use guns_core::{DT, V3, math::G0, v3};

/// Ticks between two parcels of a jet.
const BEAT: u64 = 4;
/// Splashes remembered for the picture.
const SPLASHES: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// Held by hand, or under a drone that is fed from the engine.
    Hose,
    /// On the engine's roof.
    Cannon,
    /// A few dozen litres let go by a drone.
    Bag,
    /// Hung under a helicopter.
    Bucket,
    /// An aeroplane's.
    Tank,
}

impl Stream {
    /// What the air takes from its speed, per metre.
    fn drag(self) -> f64 {
        match self {
            Stream::Hose => 0.026,
            Stream::Cannon => 0.012,
            Stream::Bag | Stream::Bucket => 0.022,
            Stream::Tank => 0.030,
        }
    }
    /// Metres a second at the nozzle, for what has one.
    pub fn leaves(self) -> f64 {
        match self {
            Stream::Cannon => 36.0,
            Stream::Hose => 29.0,
            _ => 0.0,
        }
    }
    /// Metres round where a parcel lands that get wet.
    pub fn splash(self) -> f64 {
        match self {
            Stream::Hose => 1.1,
            Stream::Cannon => 1.9,
            Stream::Bag => 2.2,
            Stream::Bucket => 5.0,
            Stream::Tank => 7.0,
        }
    }
    /// How far it strays from its aim, as a share of its speed.
    fn strays(self) -> f64 {
        match self {
            Stream::Hose => 0.018,
            Stream::Cannon => 0.022,
            Stream::Bag => 0.10,
            Stream::Bucket => 0.14,
            Stream::Tank => 0.09,
        }
    }
}

/// Water that leaves somewhere at this moment.
#[derive(Clone, Copy, Debug)]
pub struct Jet {
    pub at: V3,
    /// Metres a second over the ground: the nozzle's own movement and the water's.
    pub speed: V3,
    /// Litres a second.
    pub litres: f64,
    pub stream: Stream,
}

impl Jet {
    /// A hand line of about 8 litres a second, and a roof cannon of about 32.
    pub fn from_nozzle(at: V3, aim: V3, carried: V3, stream: Stream) -> Jet {
        Jet { at, speed: aim.unit() * stream.leaves() + carried, litres: if stream == Stream::Cannon { 32.0 } else { 8.0 }, stream }
    }
    /// Where a nozzle has to point so that its water comes down on a place, or nothing if it is too far away.
    pub fn aim(from: V3, to: V3, carried: V3, wind: V3, stream: Stream) -> Option<V3> {
        let flat = (to - from).flat().length();
        let mut point = to;
        for _ in 0..8 {
            let (mut at, mut speed, mut missed) = (from, (point - from).unit() * stream.leaves() + carried, None);
            for _ in 0..240 {
                speed = fall(speed, wind, stream, 1.0 / 60.0);
                let next = at + speed * (1.0 / 60.0);
                let (a, b) = ((at - from).flat().length(), (next - from).flat().length());
                if b >= flat {
                    missed = Some(to - at.lerp(next, ((flat - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)));
                    break;
                }
                at = next;
            }
            let missed = missed?;
            if missed.length() < 0.25 {
                return Some((point - from).unit());
            }
            point += missed;
        }
        None
    }
    /// The push on whoever holds it, newtons: a litre is a kilogram.
    pub fn push(&self, carried: V3) -> V3 {
        (self.speed - carried) * -self.litres
    }
}

fn fall(speed: V3, wind: V3, stream: Stream, dt: f64) -> V3 {
    let past = speed - wind;
    speed + (V3::UP * -G0 - past * (stream.drag() * past.length())) * dt
}

#[derive(Clone, Copy, Debug)]
pub struct Parcel {
    pub at: V3,
    pub speed: V3,
    pub litres: f64,
    pub stream: Stream,
    /// Whose it is: a jet is drawn as a band through its own parcels, which follow each other in the list.
    pub hand: u8,
    pub age: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Splash {
    pub at: V3,
    pub radius: f64,
    pub age: f64,
    /// Landed on something that stands up.
    pub solid: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Spray {
    seed: u32,
    tick: u64,
    sent: i32,
    owed: [f64; 8],
    parcels: Vec<Parcel>,
    splashes: Vec<Splash>,
}

impl Spray {
    pub fn new(seed: u32) -> Spray {
        Spray { seed, ..Spray::default() }
    }
    pub fn parcels(&self) -> &[Parcel] {
        &self.parcels
    }
    pub fn splashes(&self) -> &[Splash] {
        &self.splashes
    }

    fn send(&mut self, at: V3, speed: V3, litres: f64, stream: Stream, hand: u8) {
        self.sent = self.sent.wrapping_add(1);
        let off = |what| between(self.seed, self.sent, what, -1.0, 1.0);
        let stray = v3(off(0), off(1) * 0.6, off(2)) * (stream.strays() * speed.length().max(6.0));
        self.parcels.push(Parcel { at, speed: speed + stray, litres, stream, hand, age: 0.0 });
    }

    /// Every tick while it is open. `hand` is 0 to 7 and stays the same for the same nozzle.
    pub fn pour(&mut self, jet: &Jet, hand: u8) {
        let h = hand as usize & 7;
        self.owed[h] += jet.litres * DT;
        if (self.tick + h as u64).is_multiple_of(BEAT) {
            let litres = std::mem::take(&mut self.owed[h]);
            self.send(jet.at, jet.speed, litres, jet.stream, hand);
        }
    }

    /// Everything at once.
    pub fn drop(&mut self, at: V3, speed: V3, litres: f64, stream: Stream, hand: u8) {
        let parts = if stream == Stream::Bag { 6 } else { 18 };
        for _ in 0..parts {
            self.send(at, speed, litres / parts as f64, stream, hand);
        }
    }

    /// One tick. Step it before the fire, and every nozzle before it, always in the same order.
    pub fn step(&mut self, fire: &mut Fire, ground: impl Fn(f64, f64) -> f64) {
        self.tick += 1;
        for s in &mut self.splashes {
            s.age += DT;
        }
        self.splashes.retain(|s| s.age < 0.7);
        let wind = fire.air.wind;
        let splashes = &mut self.splashes;
        self.parcels.retain_mut(|p| {
            p.speed = fall(p.speed, wind, p.stream, DT);
            let next = p.at + p.speed * DT;
            p.age += DT;
            let solid = fire.is_solid(next);
            if !solid && next.y > ground(next.x, next.z) {
                p.at = next;
                return p.age < 14.0;
            }
            fire.strike(p.at, p.stream.splash(), p.litres, solid);
            if splashes.len() >= SPLASHES {
                splashes.remove(0);
            }
            splashes.push(Splash { at: p.at, radius: p.stream.splash(), age: 0.0, solid });
            false
        });
    }
}
