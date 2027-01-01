//! The first mission teaches by being played. One thing at a time is asked for, large, with the player's own key or
//! button drawn; doing it ticks it, and the next comes at once. Anything done before it was asked for is ticked as
//! well. Nobody is stopped, shown or told off: whoever flies away has the same thing waiting, small, in the corner.
//!
//! The same is there the first time in any other aircraft or seat. A new one needs a list of [`Deed`]s, a name in
//! [`Seat`], and somebody to call [`Play::step`] with what the hands and the aircraft [`Did`].

use super::{Move, Seen};
use guns_core::math::{sq, wrap_pi};
use guns_core::units::{FT, KT, deg};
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
    /// Lean out and look along a wing.
    Look,
    /// Backwards.
    Reverse,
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
    /// Driving a C-17 backwards, and talking from its ramp.
    Back,
    Ramp,
    Wheels,
    /// At the wing of a jet that is towed.
    Wing,
}
pub const SEATS: [(&str, Seat); 11] = [("jet", Seat::Jet), ("trainer", Seat::Trainer), ("helicopter", Seat::Helicopter), ("pilot", Seat::Pilot), ("hoist", Seat::Hoist), ("lead", Seat::Lead), ("two", Seat::Two), ("back", Seat::Back), ("ramp", Seat::Ramp), ("wheels", Seat::Wheels), ("wing", Seat::Wing)];

/// Under this a pull only drops the nose.
const NOTHING_TO_PULL: f64 = 200.0 * KT;

pub const JET: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake, Deed::Round, Deed::Low, Deed::Over];
/// With easy flying, or a remote.
pub const EASY: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake, Deed::Round, Deed::Low, Deed::Up];
pub const TRAINER: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Faster, Deed::Brake];
/// Most flights in it begin on the ground.
pub const HELICOPTER: &[Deed] = &[Deed::Lift, Deed::Go, Deed::Stop, Deed::Turn];
/// With its own controls, on a controller or on keys: nothing stops it, so letting go is nothing to try.
pub const HELICOPTER_OWN: &[Deed] = &[Deed::Lift, Deed::Go, Deed::Turn];
/// One thumb, which turns it by going that way.
pub const HELICOPTER_BY_THUMB: &[Deed] = &[Deed::Lift, Deed::Go, Deed::Stop];

/// What the hands are doing, each -1..1, and how the aircraft goes.
#[derive(Clone, Copy, Debug)]
pub struct Did<'a> {
    pub right: f64,
    pub pull: f64,
    /// The lever, or up and down.
    pub push: f64,
    pub turn: f64,
    pub jet: &'a JetFrame,
    /// Whoever is in front.
    pub lead: Option<&'a JetFrame>,
}

/// Seconds a tick stays before the next thing is asked for.
const TICK: f64 = 0.45;
/// And after a pull, to go on round for a moment.
const ENJOYS: f64 = 1.4;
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
    /// Seconds before the next thing is asked for.
    pause: f64,
    quiet: f64,
}

impl Play {
    pub fn new(seat: Seat, deeds: &'static [Deed]) -> Play {
        Play { seat, deeds, done: vec![false; deeds.len()], so_far: vec![0.0; deeds.len()], tick: None, news: false, pause: 0.0, quiet: 0.0 }
    }

    /// Other hands want another list. What has been done stays done.
    /// The helicopter by its own controls, where letting go stops nothing: see [`HELICOPTER_OWN`].
    pub fn own(&self) -> bool {
        self.seat == Seat::Helicopter && !self.deeds.contains(&Deed::Stop)
    }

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
    /// Time since this seat was taken or its last action completed.
    pub(crate) fn fresh(&self) -> bool { self.quiet < 6.0 }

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
        self.pause -= if self.tick.is_none() { dt } else { 0.0 };
    }

    /// Once for each picture that is flown.
    pub fn step(&mut self, did: &Did, dt: f64) {
        self.pass(dt);
        let now = self.now();
        for (i, deed) in self.deeds.iter().enumerate() {
            // Going behind somebody only means anything once he goes somewhere.
            let begun = *deed != Deed::Round || now == Some(Deed::Round);
            if !self.done[i] && begun && done(*deed, did, &mut self.so_far[i], dt) {
                self.done[i] = true;
                (self.tick, self.quiet, self.news) = (Some((i, 0.0)), 0.0, true);
                self.pause = if *deed == Deed::Pull { ENJOYS } else { 0.0 };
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
        let deed = self.now().filter(|_| self.pause <= 0.0)?;
        let jet = seen.jet;
        let (_, _, bank) = jet.att.heading_pitch_bank();
        let climb = jet.vel.elevation();
        // Nobody has to fly on with the brake out.
        let slow = if easy { jet.cas < 320.0 * KT } else { jet.cas < 320.0 * KT && jet.throttle < 0.6 || jet.throttle < 0.25 };
        let side = seen.lead.map_or(0.0, |l| wrap_pi((l.pos - jet.pos).heading() - jet.vel.heading()));
        // The next movement of each, and no finer than it has to be: it is for fun.
        let level = || Move::Fly([-bank.signum() as f32, 0.0]);
        let control = match deed {
            Deed::Roll | Deed::Go => Some(Move::Fly([1.0, 0.0])),
            // Whoever has taken all the power off has nothing to pull with.
            Deed::Pull if jet.cas < NOTHING_TO_PULL && jet.throttle < 0.6 => Some(Move::Power(1.0)),
            Deed::Pull | Deed::Up => Some(Move::Fly([0.0, 1.0])),
            Deed::Faster | Deed::Lift => Some(Move::Power(1.0)),
            Deed::Brake => Some(Move::Power(-1.0)),
            Deed::Stop => Some(Move::LetGo),
            Deed::Turn => Some(Move::Turn(1.0)),
            Deed::Round | Deed::Low if slow && jet.agl > LOW => Some(Move::Power(1.0)),
            // Lit is lit until it is taken off, for somebody with a remote.
            Deed::Round | Deed::Low if easy && jet.throttle > 1.5 && jet.cas > 450.0 * KT => Some(Move::Power(-1.0)),
            Deed::Round | Deed::Low if easy => Some(if deed == Deed::Low && jet.agl > LOW { Move::Fly([0.0, -1.0]) } else { ahead(seen) }),
            // Speed first: all of the power.
            Deed::Over if climb.abs() < deg(35.0) && jet.throttle < 0.95 => Some(Move::Power(1.0)),
            // Too slow for it: down a little, if there is room, and otherwise wait for the engines.
            Deed::Over if climb.abs() < deg(14.0) && jet.att.rotate(V3::UP).y > 0.3 && jet.cas < 320.0 * KT => Some(steer(jet, 0.0, if jet.agl > 2_000.0 * FT { -deg(12.0) } else { 0.0 })),
            Deed::Round => Some(steer(jet, side, seen.lead.map_or(0.0, |l| (l.pos - jet.pos).elevation().clamp(-deg(10.0), deg(10.0))))),
            // Down after him, and level again well above the trees.
            Deed::Low => Some(steer(jet, side, ((0.6 * LOW - jet.agl) / 500.0).clamp(-deg(15.0), deg(6.0)))),
            // With the wings level, or it is only a turn.
            Deed::Over if climb.abs() < deg(35.0) && (deg(20.0)..deg(120.0)).contains(&bank.abs()) => Some(level()),
            Deed::Over => Some(Move::Fly([0.0, 1.0])),
            Deed::Say | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed | Deed::Watch | Deed::Look | Deed::Reverse => None,
        };
        control.map(|m| (m, deed.word(easy)))
    }
}

/// The next movement of somebody chasing: over and pull until he is ahead, then level, then up or down. No finer than it
/// has to be, because it is for fun.
fn steer(jet: &JetFrame, side: f64, climb: f64) -> Move {
    let bank = jet.att.heading_pitch_bank().2;
    let short = climb - jet.vel.elevation();
    if side.abs() > deg(12.0) {
        let over = bank * side.signum();
        // Further over when the nose is too high already, and the pull brings it round and down.
        let (least, most) = if short < -deg(4.0) { (deg(80.0), deg(130.0)) } else { (deg(42.0), deg(85.0)) };
        let more = if over < least { 1.0 } else if over > most { -1.0 } else { 0.0 };
        return if more == 0.0 { Move::Fly([0.0, 1.0]) } else { Move::Fly([(more * side.signum()) as f32, 0.0]) };
    }
    if bank.abs() > deg(16.0) {
        return Move::Fly([-bank.signum() as f32, 0.0]);
    }
    if short.abs() > deg(3.5) { Move::Fly([0.0, short.signum() as f32]) } else { Move::LetGo }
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
fn done(deed: Deed, did: &Did, so_far: &mut f64, dt: f64) -> bool {
    let jet = did.jet;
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
        // Long enough to feel what it does.
        Deed::Pull => {
            *so_far += if did.pull > 0.12 && (jet.g > 1.7 || jet.vel.elevation() > deg(6.0)) { dt } else { 0.0 };
            *so_far > 1.3
        }
        Deed::Faster => hold(did.push > 0.1 && jet.throttle > 0.9, 0.05),
        Deed::Brake => hold(did.push < -0.1 && (jet.throttle <= 0.0 || jet.surfaces.brake > 0.3), 0.15),
        // Some seconds behind him with him in sight, while he goes round.
        Deed::Round => {
            let Some(lead) = did.lead else { return false };
            let to = lead.pos - jet.pos;
            let behind = to.length() < 1_500.0 && to.angle_to(jet.vel) < deg(16.0) && to.angle_to(lead.vel) < deg(65.0);
            // And he has to be going round.
            let turns = lead.att.heading_pitch_bank().2.abs() > deg(25.0);
            *so_far += if behind && turns { dt } else { 0.0 };
            *so_far > 5.0
        }
        Deed::Low => hold(jet.agl < LOW && !jet.on_ground, 5.0),
        // Upside down at the top, and down the other side of it.
        Deed::Over => {
            let top = up < -0.6 && jet.vel.elevation().abs() < deg(40.0) && jet.g > 0.3;
            *so_far = if top { 1.0 } else { *so_far };
            *so_far > 0.5 && jet.vel.elevation() < -deg(28.0)
        }
        Deed::Up => hold(did.pull > 0.12 && jet.vel.elevation() > deg(9.0), 0.8),
        Deed::Go => hold(sq(did.right) + sq(did.pull) > sq(0.25) && jet.vel.flat().length() > 4.0, 0.6),
        // Only for somebody who was going.
        Deed::Stop => {
            let speed = jet.vel.flat().length();
            *so_far = if speed > 4.0 { 1.0 } else { *so_far };
            *so_far > 0.5 && speed < 3.0 && sq(did.right) + sq(did.pull) < sq(0.05)
        }
        // Off its wheels and going up or down at a metre a second. Not "while the lever is pushed": by its own controls the
        // lever is left where it was put before the aircraft is going as fast as that.
        Deed::Lift => hold(!jet.on_ground && jet.vel.y.abs() > 1.0, 0.5),
        Deed::Turn => {
            let nose = jet.rates.z;
            *so_far += if did.turn.abs() > 0.2 { nose.abs() * dt } else { 0.0 };
            *so_far > deg(20.0)
        }
        Deed::Say | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed | Deed::Watch | Deed::Look | Deed::Reverse => false,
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
            Deed::Look => "LOOK AT A WING",
            Deed::Reverse => "BACKWARDS",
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
    /// The same for a helicopter by its own controls, where nothing holds it.
    pub fn note_own(self) -> &'static str {
        match self {
            Deed::Lift => "THE LEVER STAYS WHERE YOU PUT IT",
            Deed::Go => "LEAN THE OTHER WAY TO STOP",
            Deed::Turn => "LET GO: BACK TO THE MIDDLE",
            _ => "",
        }
    }
    /// Either way will do, so both are drawn.
    pub fn both_ways(self) -> bool {
        matches!(self, Deed::Roll | Deed::Go | Deed::Turn | Deed::Tell | Deed::Cable | Deed::Steady | Deed::Speed | Deed::Look)
    }
}
