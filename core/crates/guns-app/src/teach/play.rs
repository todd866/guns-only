//! The first mission teaches by being played. One thing at a time is asked for, large, with the player's own key or
//! button drawn; doing it ticks it, and the next comes at once. Anything done before it was asked for is ticked as
//! well. Nobody is stopped, shown or told off: whoever flies away has the same thing waiting, small, in the corner.
//!
//! The same is there the first time in any other aircraft or seat. A new one needs a list of [`Deed`]s, a name in
//! [`Seat`], and somebody to call [`Play::step`] with what the hands and the aircraft [`Did`].

use super::{Move, Seen};
use guns_core::math::{sq, wrap_pi};
use guns_core::units::{FT, KT, deg, to_deg};
use guns_core::{JetFrame, V3};

/// Something to do with the hands, or with the aircraft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Roll,
    Pull,
    Faster,
    /// All the way back with the lever, which is the brake.
    Brake,
    /// Together, behind somebody: round a turn, down low, and over the top.
    Round,
    Low,
    Over,
    /// For those whose controls do not loop: up steeply.
    Up,
    // The helicopter.
    Go,
    Stop,
    Lift,
    Turn,
    // Two people and two jobs: see sofa.rs, which knows when each of these is done.
    /// Make the next call.
    Say,
    /// Tell the pilot which way.
    Tell,
    Cable,
    /// A hand on the cable.
    Steady,
    Speed,
    /// Look at the other one.
    Watch,
}

/// Where somebody sits for the first time. Kept with what they know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Jet,
    Trainer,
    Helicopter,
    /// The two seats of the hoist for two, and the two jets of a rejoin for two.
    Pilot,
    Hoist,
    Lead,
    Two,
    Back,
}
pub const SEATS: [(&str, Seat); 8] = [("jet", Seat::Jet), ("trainer", Seat::Trainer), ("helicopter", Seat::Helicopter), ("pilot", Seat::Pilot), ("hoist", Seat::Hoist), ("lead", Seat::Lead), ("two", Seat::Two), ("back", Seat::Back)];

pub const JET: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake, Deed::Round, Deed::Low, Deed::Over];
/// With easy flying, or a remote.
pub const EASY: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake, Deed::Round, Deed::Low, Deed::Up];
pub const TRAINER: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake];
/// Most flights in it begin on the ground.
pub const HELICOPTER: &[Deed] = &[Deed::Lift, Deed::Go, Deed::Stop, Deed::Turn];
/// One thumb and a circle.
pub const HELICOPTER_BY_THUMB: &[Deed] = &[Deed::Go, Deed::Stop];

/// What the hands are doing, each -1..1, and how the aircraft goes.
#[derive(Clone, Copy, Debug)]
pub struct Did<'a> {
    pub right: f64,
    pub pull: f64,
    /// The lever, or up and down.
    pub push: f64,
    pub turn: f64,
    pub jet: &'a JetFrame,
}

/// Seconds a tick stays before the next thing is asked for.
const TICK: f64 = 0.45;
/// Seconds with nothing ticked before it goes into the corner to wait.
const WAITS: f64 = 14.0;
/// How low is low.
const LOW: f64 = 700.0 * FT;

#[derive(Clone, Debug)]
pub struct Play {
    pub seat: Seat,
    deeds: &'static [Deed],
    done: Vec<bool>,
    /// How much of each there has been so far.
    so_far: Vec<f64>,
    /// Which was ticked last, and how long ago.
    tick: Option<(usize, f64)>,
    news: bool,
    quiet: f64,
    way: f64,
}

impl Play {
    pub fn new(seat: Seat, deeds: &'static [Deed]) -> Play {
        Play { seat, deeds, done: vec![false; deeds.len()], so_far: vec![0.0; deeds.len()], tick: None, news: false, quiet: 0.0, way: 0.0 }
    }

    /// Other hands want another list. What has been done stays done.
    pub fn with(&mut self, deeds: &'static [Deed]) {
        if !std::ptr::eq(self.deeds, deeds) {
            let was = std::mem::replace(self, Play::new(self.seat, deeds));
            for (i, d) in deeds.iter().enumerate() {
                self.done[i] = was.deeds.iter().zip(&was.done).any(|(w, done)| w == d && *done);
            }
        }
    }

    /// What is asked for: the first thing that has not been done.
    pub fn now(&self) -> Option<Deed> {
        self.done.iter().position(|d| !d).map(|i| self.deeds[i])
    }
    /// Everything is ticked, and the last tick has been seen.
    pub fn over(&self) -> bool {
        self.now().is_none() && self.tick.is_none()
    }
    pub fn is_done(&self, deed: Deed) -> bool {
        self.deeds.iter().zip(&self.done).any(|(d, done)| *d == deed && *done)
    }
    /// The last thing ticked and how far its tick has got, 0..1, and what is done of all there is.
    pub fn ticked(&self) -> Option<(Deed, f32)> {
        self.tick.map(|(i, t)| (self.deeds[i], (t / TICK) as f32))
    }
    pub fn marks(&self) -> &[bool] {
        &self.done
    }
    /// Nobody is doing anything about it, so it waits in the corner.
    pub fn waits(&self) -> bool {
        self.quiet > WAITS && self.tick.is_none()
    }
    /// True once after each tick.
    pub fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }

    /// Time goes by. For whoever calls [`Play::also`]; [`Play::step`] does it as well.
    pub fn pass(&mut self, dt: f64) {
        self.tick = self.tick.map(|(i, t)| (i, t + dt)).filter(|(_, t)| *t < TICK);
        self.quiet += dt;
    }

    /// Once for each picture that is flown.
    pub fn step(&mut self, did: &Did, dt: f64) {
        self.pass(dt);
        let turned = wrap_pi(did.jet.vel.heading() - std::mem::replace(&mut self.way, did.jet.vel.heading()));
        for (i, deed) in self.deeds.iter().enumerate() {
            if !self.done[i] && done(*deed, did, turned, &mut self.so_far[i], dt) {
                self.done[i] = true;
                (self.tick, self.quiet, self.news) = (Some((i, 0.0)), 0.0, true);
            }
        }
    }

    /// Somebody else knows whether this is being done now, and it is done after so many seconds of it.
    pub fn also(&mut self, deed: Deed, on: bool, seconds: f64, dt: f64) {
        let Some(i) = self.deeds.iter().position(|d| *d == deed).filter(|i| !self.done[*i]) else { return };
        self.so_far[i] += if on { dt } else { 0.0 };
        if self.so_far[i] > seconds {
            self.done[i] = true;
            (self.tick, self.quiet, self.news) = (Some((i, 0.0)), 0.0, true);
        }
    }

    /// The control to draw for what is asked, and what to call it.
    pub fn control(&self, seen: &Seen, easy: bool) -> Option<(Move, &'static str)> {
        let deed = self.now()?;
        let jet = seen.jet;
        let (_, _, bank) = jet.att.heading_pitch_bank();
        let climb = jet.vel.elevation();
        // Nobody has to fly on with the brake out.
        let slow = jet.cas < 320.0 * KT && jet.throttle < 0.6 || jet.throttle < 0.25;
        let side = seen.lead.map_or(0.0, |l| wrap_pi((l.pos - jet.pos).heading() - jet.vel.heading()));
        // Round toward him: over, and pull.
        let round = || {
            let side = if bank.abs() > deg(25.0) { bank } else if side.abs() > deg(2.0) { side } else { 1.0 };
            match to_deg(bank.abs()) {
                b if b < 38.0 => Move::Fly([side.signum() as f32, 0.0]),
                b if b > 95.0 => Move::Fly([-bank.signum() as f32, 0.0]),
                _ => Move::Fly([0.0, 1.0]),
            }
        };
        // The next movement of each, and no finer than it has to be: it is for fun.
        let level = || Move::Fly([-bank.signum() as f32, 0.0]);
        let control = match deed {
            Deed::Roll | Deed::Go => Some(Move::Fly([1.0, 0.0])),
            Deed::Pull | Deed::Up => Some(Move::Fly([0.0, 1.0])),
            Deed::Faster | Deed::Lift => Some(Move::Power(1.0)),
            Deed::Brake => Some(Move::Power(-1.0)),
            Deed::Stop => Some(Move::LetGo),
            Deed::Turn => Some(Move::Turn(1.0)),
            Deed::Round | Deed::Low if easy => Some(if deed == Deed::Low { Move::Fly([0.0, -1.0]) } else { ahead(seen) }),
            Deed::Round | Deed::Low if slow && jet.agl > LOW => Some(Move::Power(1.0)),
            // Speed first: all of the power, and the burners for whoever has little of it.
            Deed::Over if climb.abs() < deg(35.0) && (jet.throttle < 0.95 || jet.cas < 340.0 * KT && jet.throttle < 1.6) => Some(Move::Power(1.0)),
            Deed::Round => Some(round()),
            // The valley is where he is.
            Deed::Low if (deg(25.0)..deg(150.0)).contains(&side.abs()) && climb < -deg(5.0) && jet.agl > 1.6 * LOW && (bank * side > 0.0 || bank.abs() < deg(25.0)) => Some(round()),
            Deed::Low if bank.abs() > deg(30.0) => Some(level()),
            Deed::Low => Some(if climb > -deg(14.0) { Move::Fly([0.0, -1.0]) } else { Move::LetGo }),
            // With the wings level, or it is only a turn.
            Deed::Over if climb.abs() < deg(35.0) && (deg(20.0)..deg(120.0)).contains(&bank.abs()) => Some(level()),
            Deed::Over => Some(Move::Fly([0.0, 1.0])),
            Deed::Say | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed | Deed::Watch => None,
        };
        control.map(|m| (m, deed.word(easy)))
    }
}

/// Toward whoever is in front, for hands that only lean.
fn ahead(seen: &Seen) -> Move {
    let Some(lead) = seen.lead else { return Move::Fly([0.0, 1.0]) };
    let to = lead.pos - seen.jet.pos;
    let going = seen.ring.unwrap_or(seen.jet.vel);
    let off = |x: f64, full: f64| if x.abs() < deg(3.0) { 0.0 } else { (x / deg(full)).clamp(-1.0, 1.0) as f32 };
    Move::Fly([off(wrap_pi(to.heading() - going.heading()), 20.0), off(to.elevation() - going.elevation(), 10.0)])
}

/// `so_far` is this deed's own.
fn done(deed: Deed, did: &Did, turned: f64, so_far: &mut f64, dt: f64) -> bool {
    let jet = did.jet;
    let (_, _, bank) = jet.att.heading_pitch_bank();
    let up = jet.att.rotate(V3::UP).y;
    let mut hold = |on: bool, seconds: f64| {
        *so_far = if on { *so_far + dt } else { 0.0 };
        *so_far >= seconds
    };
    match deed {
        Deed::Roll => {
            *so_far += if did.right.abs() > 0.12 { jet.rates.x.abs() * dt } else { 0.0 };
            *so_far > deg(35.0)
        }
        Deed::Pull => hold(did.pull > 0.12 && (jet.g > 1.7 || jet.vel.elevation() > deg(6.0)), 0.30),
        Deed::Faster => hold(did.push > 0.1 && jet.throttle > 0.9, 0.05),
        Deed::Brake => hold(did.push < -0.1 && (jet.throttle <= 0.0 || jet.surfaces.brake > 0.3), 0.15),
        Deed::Round => {
            let leans = bank.abs() > deg(22.0) && turned.abs() < 0.2;
            *so_far = if leans { *so_far + turned } else { 0.0 };
            so_far.abs() > deg(38.0)
        }
        Deed::Low => hold(jet.agl < LOW && !jet.on_ground, 1.5),
        // Upside down at the top.
        Deed::Over => hold(up < -0.6 && jet.vel.elevation().abs() < deg(40.0) && jet.g > 0.8, 0.1),
        Deed::Up => hold(did.pull > 0.12 && jet.vel.elevation() > deg(9.0), 0.8),
        Deed::Go => hold(sq(did.right) + sq(did.pull) > sq(0.25) && jet.vel.flat().length() > 4.0, 0.6),
        Deed::Stop => hold(sq(did.right) + sq(did.pull) < sq(0.05) && jet.vel.flat().length() < 3.0, 0.8),
        Deed::Lift => hold(did.push.abs() > 0.2 && jet.vel.y.abs() > 1.0, 0.5),
        Deed::Turn => {
            let nose = jet.rates.z;
            *so_far += if did.turn.abs() > 0.2 { nose.abs() * dt } else { 0.0 };
            *so_far > deg(20.0)
        }
        Deed::Say | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed | Deed::Watch => false,
    }
}

impl Deed {
    pub fn word(self, easy: bool) -> &'static str {
        match self {
            Deed::Roll if easy => "LEAN",
            Deed::Roll => "ROLL",
            Deed::Pull if easy => "CLIMB",
            Deed::Pull => "PULL",
            Deed::Faster => "POWER UP",
            Deed::Brake => "BRAKE",
            Deed::Round => "FOLLOW HALO",
            Deed::Low => "DOWN LOW",
            Deed::Over => "OVER THE TOP",
            Deed::Up => "UP",
            Deed::Go => "GO",
            Deed::Stop => "LET GO",
            Deed::Lift => "UP",
            Deed::Turn => "TURN",
            Deed::Say => "CALL IT",
            Deed::Tell => "TELL THE PILOT",
            Deed::Cable => "HOOK DOWN OR UP",
            Deed::Steady => "PUSH THE CABLE",
            Deed::Speed => "FASTER OR SLOWER",
            Deed::Watch => "LOOK",
        }
    }
    /// What is worth knowing about it, small and under the word.
    pub fn note(self, easy: bool) -> &'static str {
        match self {
            Deed::Roll if easy => "LET GO AND IT LEVELS",
            Deed::Roll => "LET GO AND IT STAYS THERE",
            Deed::Pull if easy => "",
            Deed::Pull => "ROLLED OVER, THIS IS THE TURN",
            Deed::Faster if easy => "",
            Deed::Faster => "THE LEVER STAYS WHERE YOU PUT IT",
            Deed::Brake => "POWER ALL THE WAY BACK",
            Deed::Over => "KEEP PULLING",
            Deed::Stop => "IT STOPS BY ITSELF",
            _ => "",
        }
    }
    /// Either way will do, so both are drawn.
    pub fn both_ways(self) -> bool {
        matches!(self, Deed::Roll | Deed::Go | Deed::Turn | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed)
    }
}
