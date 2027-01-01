//! Coming down without the engines. The lever goes down and the air turns the rotor; near the ground the nose comes up, the
//! rotor winds up, and what is in it is spent in one pull. A go takes twenty seconds.
//!
//! In practice the engines never stop: with the lever down they have nothing to do, and they catch the rotor when it is
//! pulled. At 150 feet four things have to be right, or the power goes back on, which is no fault but the rule. The last
//! round has no engines, and is called what it is, a simulator, because crews do not practise that in the aircraft.
//!
//! The rotor's note is what to go by: see `guns_audio`. It climbs in the flare, and when it is half way back it is time.

use super::voice::Voice;
use super::{Outcome, Push};
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::land::Land;
use crate::when::Conditions;
use guns_core::math::{approach, lerp, smoothstep, wrap_pi};
use guns_core::units::{FT, KT, deg};
use guns_core::{DT, V3, v3};
use guns_flight::helo::{self, Help, STANDS};
use guns_render::guns_world::Map;
use guns_render::land::Visitor;

/// Grass beside the home runway, and the way it is come to.
pub const PLACE: [f64; 2] = [32_330.0, 31_060.0];
pub const COURSE: f64 = 340.0;

/// One thing to do, over and over until it is done.
pub struct Round {
    /// Feet above the grass, and where it begins: metres short of the place and to the right of the line.
    pub height: f64,
    pub short: f64,
    pub right: f64,
    /// How far round it has to go before the last part, degrees.
    pub turn: f64,
    /// Whether anybody says how far from the mark it stopped.
    pub marked: bool,
    /// None: a simulator.
    pub engines: bool,
    word: &'static str,
}
pub const ROUNDS: [Round; 5] = [
    Round { height: 600.0, short: 883.0, right: 0.0, turn: 0.0, marked: false, engines: true, word: "first" },
    Round { height: 600.0, short: 883.0, right: 0.0, turn: 0.0, marked: true, engines: true, word: "spot" },
    Round { height: 1_150.0, short: 287.0, right: 535.0, turn: 180.0, marked: true, engines: true, word: "behind" },
    Round { height: 100.0, short: 398.0, right: 0.0, turn: 0.0, marked: true, engines: true, word: "low" },
    Round { height: 800.0, short: 1_115.0, right: 0.0, turn: 0.0, marked: true, engines: false, word: "real" },
];

/// The rule at 150 feet: wings level, 80 knots or more, the rotor right, and pointing at the place.
const GATE: f64 = 150.0;
const FASTEST: f64 = 112.0 * KT;
/// What the fall is flown at with nobody touching the stick, and the rotor's speed it is kept at, a little over what the
/// engines would keep, so that they have nothing to do.
const FALLS_AT: f64 = 84.0 * KT;
const FREE: f64 = 1.02;
/// Green on the gauge. The type's own limits are not published in anything we have.
pub const GREEN: [f64; 2] = [0.95, 1.05];
/// The nose in the flare, and level.
const FLARED: f64 = 23.0;
const LEVEL: f64 = 5.0;
/// An end by the rule: no lower than 15 feet and no faster than 30 knots, each with 4 to spare for a needle that swings; and what is higher than anybody wants.
const LOWEST: f64 = 15.0;
const SLOW: f64 = 30.0;
const HIGHEST: f64 = 55.0;
/// As hard as the legs take: 540 feet a minute is the book's, and this is where it would break.
const SOFT: f64 = 540.0 * FT / 60.0;
const BREAKS: f64 = 3.1;
/// Below this the rotor has not got what brings it in on its wheels: a pull that is made in time never lets it below 0.96.
const SPENT: f64 = 0.94;
/// The fastest it may run on over level ground: 60 knots.
const RUNS: f64 = 60.0 * KT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Three, two, one.
    Ready,
    Fall,
    Flare,
    /// The lever is coming up.
    Pull,
    /// It is over, and somebody says how it went.
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Inside the rule, or down and in one piece.
    Good,
    /// One of the four was not right at 150 feet.
    Speed,
    Wings,
    Rotor,
    Spot,
    High,
    Low,
    Fast,
    /// Only without engines.
    Hard,
}

impl End {
    fn word(self) -> &'static str {
        match self {
            End::Good => "good",
            End::Speed => "speed",
            End::Wings => "wings",
            End::Rotor => "rotor",
            End::Spot => "spot",
            End::High => "high",
            End::Low => "low",
            End::Fast => "fast",
            End::Hard => "hard",
        }
    }
}

/// How one go came out, for the glass: feet, knots, and feet from the mark.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stopped {
    pub height: f64,
    pub knots: f64,
    pub away: f64,
}

pub struct Auto {
    pub voice: Voice,
    pub outcome: Option<Outcome>,
    pub part: Part,
    pub round: usize,
    pub veil: f64,
    pub end: Option<End>,
    pub stopped: Option<Stopped>,
    /// Goes at this round, and altogether.
    pub tries: u32,
    pub all: u32,
    /// The instructor flies this one, to show it.
    pub shown: bool,
    /// Height of the wheels over the grass, feet, and the rotor's speed, for the glass.
    pub height: f64,
    pub rotor: f64,
    pub to_go: V3,
    pub(super) t: f64,
    said: u32,
    lever: f64,
    trim: f64,
    /// What leaves the speed where it is.
    held: f64,
    heading: f64,
    begun: bool,
    peak: f64,
    /// Lowest since the pull, feet; a finger has let go of the lever since the last go.
    lowest: f64,
    /// It was pulled before the note had come back.
    early: bool,
    ready: bool,
    pressed: f64,
    /// How fast it was sinking when it touched, m/s; and the feet under its lowest wheel, which is the tail's in a flare.
    touched: Option<f64>,
    /// And how fast it was going, m/s.
    ran: f64,
    low: f64,
}

fn place() -> V3 {
    v3(PLACE[0], 0.0, PLACE[1])
}
fn course() -> V3 {
    V3::from_heading(deg(COURSE), 0.0)
}

fn sortie(round: &Round) -> Sortie {
    let from = place() - course() * round.short + V3::UP.cross(course()) * round.right;
    Sortie { from: (from.x, from.z), height: round.height * FT, heading: deg(COURSE - round.turn), speed: FALLS_AT, cargo: 900.0, job: Job::None, calm: true, ..Sortie::home() }
}
pub fn first() -> Sortie {
    sortie(&ROUNDS[0])
}

pub fn company() -> Vec<Visitor> {
    vec![Visitor { name: "landing mark", at: PLACE, heading: deg(COURSE), room: 60.0 }]
}

impl Auto {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Auto {
        Auto {
            voice: Voice::default(), outcome: None, part: Part::Ready, round: 0, veil: 0.0, end: None, stopped: None, tries: 1, all: 1, shown: false, height: ROUNDS[0].height, rotor: 1.0,
            to_go: V3::ZERO, t: 0.0, said: 0, lever: 0.5, trim: 0.05, held: 0.0, heading: deg(COURSE), begun: false, peak: 0.0, lowest: 999.0, early: false, ready: true, pressed: 0.0, touched: None, ran: 0.0, low: 999.0,
        }
    }

    pub fn conditions(&self, map: &Map) -> Conditions {
        Conditions::valley(map)
    }
    pub fn is_real(&self) -> bool {
        !ROUNDS[self.round].engines
    }
    /// Whether it is time: the rotor has been wound up and is half way back.
    pub fn is_time(&self) -> bool {
        self.part == Part::Flare && self.peak > FREE + 0.05 && self.peak - self.rotor > 0.45 * (self.peak - FREE)
    }

    fn once(&mut self, bit: u32, moment: &str, facts: &[&str]) {
        if self.said & (1 << bit) == 0 {
            self.said |= 1 << bit;
            self.voice.say(moment, facts);
        }
    }

    /// From the top, behind the white.
    fn begin(&mut self, flight: &mut HeloFlight, land: &dyn Land) {
        let round = &ROUNDS[self.round];
        *flight = HeloFlight::new(sortie(round), land);
        let (voice, outcome) = (std::mem::take(&mut self.voice), self.outcome);
        *self = Auto { voice, outcome, round: self.round, veil: 1.0, tries: self.tries, all: self.all, shown: self.tries > 2, heading: deg(COURSE - round.turn), ready: false, ..Auto::new() };
        self.voice.hush();
    }

    pub fn step(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) {
        self.t += DT;
        let h = &flight.helo;
        self.height = (h.pos.y - STANDS - land.height(PLACE[0], PLACE[1])) / FT;
        self.rotor = h.rotor_speed();
        self.low = h.height / FT;
        self.to_go = (place() - h.pos).flat();
        // One press is one pull: whoever still holds it from the last go has not pulled yet.
        self.ready |= push.climb.abs() < 0.2;
        self.pressed = if self.ready && push.climb > 0.4 { self.pressed + DT } else { 0.0 };
        let push = if self.shown { self.well() } else { *push };
        self.direct(&push, flight, land);
        if self.outcome.is_some() || self.end != Some(End::Hard) {
            let ask = self.fly(&push, flight);
            flight.step(&Ask::Sticks(ask, -1.0), land);
        }
        self.voice.step(DT);
    }

    /// What somebody who does it every day does with the same controls.
    pub fn well(&self) -> Push {
        let mut out = Push::default();
        match self.part {
            Part::Ready => out.climb = if self.t > 1.9 { -1.0 } else { 0.0 },
            Part::Fall => {
                // Round to the line, and along it to the place.
                let line = wrap_pi(self.to_go.heading() - self.heading);
                out.right = if ROUNDS[self.round].turn != 0.0 && self.height > 200.0 && wrap_pi(deg(COURSE) - self.heading).abs() > deg(12.0) { self.round_to() } else { (4.0 * line).clamp(-0.7, 0.7) };
                if self.height < if self.round == 3 { 92.0 } else { 112.0 } {
                    out.ahead = -1.0;
                }
            }
            Part::Flare => {
                out.ahead = -1.0;
                out.climb = f64::from(u8::from(self.is_time() || self.height < 11.0));
            }
            Part::Pull => out.climb = 1.0,
            Part::Done => {}
        }
        out
    }

    fn round_to(&self) -> f64 {
        let left = wrap_pi(deg(COURSE) - self.heading);
        // The long way is the way the place is on.
        let left = if left.abs() > deg(170.0) { left.abs() * self.to_go.dot(V3::UP.cross(V3::from_heading(self.heading, 0.0))).signum() } else { left };
        (2.0 * left).clamp(-1.0, 1.0)
    }

    fn direct(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) {
        let h = &flight.helo;
        let round = &ROUNDS[self.round];
        let (sink, speed) = (-h.vel.y, h.vel.flat().length());
        let changing = self.part == Part::Done && self.outcome.is_none() && (self.t > 1.0 && self.voice.is_quiet() || self.t > 9.0 || self.t > 0.8 && self.pressed > 0.0);
        self.veil = approach(self.veil, f64::from(u8::from(changing)), DT / 0.35);
        match self.part {
            Part::Ready => {
                if self.all == 1 {
                    self.once(0, "auto.round", &[round.word]);
                }
                self.once(1, "auto.three", &[]);
                let down = push.climb.abs() > 0.4 && (self.ready || self.shown);
                if !round.engines && self.t > 2.4 {
                    // They stop, whether anybody is ready or not.
                    flight.helo.engines = [false; 2];
                }
                if down && self.t > 1.2 {
                    (self.part, self.t, self.said) = (Part::Fall, 0.0, 0);
                    self.ready = false;
                    if !round.engines {
                        flight.helo.engines = [false; 2];
                    }
                    self.voice.cut_in("auto.down");
                } else if self.t > 5.0 {
                    self.once(2, "auto.lever", &[]);
                    // Nobody is there, or nobody knows which button: he does this one himself.
                    if self.t > 9.0 {
                        (self.tries, self.all) = (3, self.all + 1);
                        return self.begin(flight, land);
                    }
                }
                if self.rotor < 0.80 {
                    self.finish(End::Rotor, flight);
                }
            }
            Part::Fall => {
                if self.height > 320.0 && self.t > 3.0 {
                    self.once(0, "auto.good", &[]);
                }
                if self.height < GATE && !self.begun {
                    self.begun = true;
                    if round.height > GATE {
                        let (_, _, bank) = h.att.heading_pitch_bank();
                        let aim = wrap_pi(self.to_go.heading() - h.vel.heading()).abs();
                        let wrong = if bank.abs() > deg(9.0) {
                            Some(End::Wings)
                        } else if h.tas() < 79.0 * KT {
                            Some(End::Speed)
                        } else if !(GREEN[0]..=GREEN[1]).contains(&self.rotor) {
                            Some(End::Rotor)
                        } else {
                            (round.marked && aim > deg(14.0)).then_some(End::Spot)
                        };
                        match wrong {
                            Some(end) if round.engines => return self.finish(end, flight),
                            _ => self.voice.cut_in("auto.continue"),
                        }
                    }
                }
                if self.height < 200.0 && push.ahead < -0.35 {
                    self.part = Part::Flare;
                    self.t = 0.0;
                } else {
                    self.watch_the_ground(sink, push, flight);
                }
            }
            Part::Flare => {
                self.peak = self.peak.max(self.rotor);
                self.watch_the_ground(sink, push, flight);
            }
            Part::Pull => {
                self.lowest = self.lowest.min(self.height);
                if round.engines {
                    if self.t > 3.0 {
                        let fast = speed / KT > SLOW + 4.0;
                        let end = if self.lowest > HIGHEST || fast && self.early { End::High } else if self.lowest < LOWEST - 4.0 { End::Low } else if fast { End::Fast } else { End::Good };
                        self.finish(end, flight);
                    }
                    return;
                }
                // To the ground, and it is the ground that says how it went.
                if let Some(t) = flight.helo.touched {
                    if self.touched.is_none() {
                        self.ran = speed;
                    }
                    self.touched = Some(self.touched.map_or(t.sink, |s| s.max(t.sink)));
                }
                let falls = self.low < 3.5 && sink > BREAKS || self.rotor < 0.55 && self.height > 12.0;
                if falls && self.touched.is_none() {
                    return self.finish(End::Hard, flight);
                }
                // The rotor has been spent while there is still a way to come: pulled much too early. From here nothing arrives
                // on its wheels, and with the blades slow a pull on the lever rolls it over as it touches, so this is the end.
                if self.rotor < SPENT && self.height > 20.0 {
                    return self.finish(End::Rotor, flight);
                }
                if self.touched.is_some() && (speed < 3.0 || flight.helo.standing() && self.t > 4.0) {
                    let end = if self.touched.is_some_and(|s| s > SOFT + 0.4) { End::Hard } else if self.ran > RUNS { End::Fast } else { End::Good };
                    self.finish(end, flight);
                }
            }
            Part::Done => {
                if self.veil >= 1.0 {
                    let on = self.end == Some(End::Good) || self.shown;
                    if on && self.round + 1 == ROUNDS.len() {
                        self.outcome = Some(Outcome { inside: 0.0, tries: self.all, minutes: 0.0 });
                        self.voice.say("auto.last", &[]);
                        return;
                    }
                    (self.round, self.tries, self.all) = if on { (self.round + 1, 1, self.all + 1) } else { (self.round, self.tries + 1, self.all + 1) };
                    self.begin(flight, land);
                }
            }
        }
    }

    /// Somebody pulls, or the instructor does because nobody has.
    fn watch_the_ground(&mut self, sink: f64, push: &Push, flight: &mut HeloFlight) {
        let engines = ROUNDS[self.round].engines;
        let pulls = push.climb > 0.4 && (self.shown || self.pressed > 0.04) && self.height < 260.0;
        // What it takes to stop with the engines coming in: a moment for them to come, and then a good part of a G.
        let needs = (1.4 + 0.40 * sink.max(0.0) + sink.max(0.0) * sink.max(0.0) / 8.0) / FT;
        // A nose that is coming up stops a good part of it by itself.
        let needs = needs * if self.part == Part::Flare { 0.65 } else { 0.8 };
        if pulls || self.height < if engines { needs } else { 4.0 } {
            if !pulls && engines {
                self.voice.cut_in("auto.recover");
            }
            self.early = self.peak - self.rotor < 0.25 * (self.peak - FREE).max(0.03);
            (self.part, self.t, self.lowest) = (Part::Pull, 0.0, self.height);
        }
        if !engines && self.low < 3.5 && sink > BREAKS {
            self.finish(End::Hard, flight);
        }
    }

    fn finish(&mut self, end: End, flight: &HeloFlight) {
        let round = &ROUNDS[self.round];
        let gate = matches!(end, End::Speed | End::Wings | End::Rotor | End::Spot);
        if gate {
            self.voice.cut_in(if round.engines { "auto.recover" } else { "auto.lost" });
        } else {
            let speed = flight.helo.vel.flat().length() / KT;
            self.stopped = Some(Stopped { height: if round.engines { self.lowest.max(0.0) } else { 0.0 }, knots: speed, away: self.to_go.length() / FT });
        }
        (self.part, self.t, self.end) = (Part::Done, 0.0, Some(end));
        self.voice.say("auto.end", &[end.word(), if round.engines { "practice" } else { "real" }]);
        // What is next is said now, so that it can begin at once.
        if end == End::Good || self.shown {
            if let Some(next) = ROUNDS.get(self.round + 1) {
                self.voice.say("auto.round", &[next.word]);
            }
        } else if self.tries == 2 {
            self.voice.say("auto.show", &[]);
        }
    }

    /// The sticks that all this comes to.
    fn fly(&mut self, push: &Push, flight: &HeloFlight) -> helo::Ask {
        let h = &flight.helo;
        let along = h.vel.dot(V3::from_heading(h.att.heading_pitch_bank().0, 0.0));
        let sink = -h.vel.y;
        let falling = matches!(self.part, Part::Fall | Part::Flare);
        // The stick has the speed on the way down, and the nose near the ground.
        let wanted = FALLS_AT + push.ahead * if push.ahead > 0.0 { FASTEST - FALLS_AT } else { 24.0 * KT };
        let fast = along - wanted;
        let by_speed = (self.held + 0.018 * fast).clamp(-0.15, 0.24);
        let mut nose = by_speed;
        let mut climb = None;
        match self.part {
            Part::Ready => climb = Some(0.0),
            // In a turn the nose is where the turn has it, and says nothing about the speed.
            Part::Fall if h.att.heading_pitch_bank().2.abs() < deg(10.0) => self.held = (self.held + 0.006 * fast * DT).clamp(-0.10, 0.12),
            Part::Fall => {}
            Part::Flare => {
                let back = (-push.ahead / 0.8).clamp(0.0, 1.0);
                nose = deg(lerp(8.0, FLARED, back)).min(lerp(deg(LEVEL), deg(FLARED), smoothstep(along, 20.0 * KT, 32.0 * KT)));
            }
            // Still slowing; but at speed the lever lifts the nose by itself, and more than anybody wants.
            Part::Pull => nose = deg(LEVEL + 9.0 * smoothstep(along, 14.0 * KT, 34.0 * KT) - 11.0 * smoothstep(along, 46.0 * KT, 70.0 * KT)),
            // Away, or standing.
            Part::Done => {
                let engines = h.engines[0];
                climb = engines.then_some(if self.height < 60.0 { 2.0 } else { 5.0 });
                nose = if self.stopped.is_some() { deg(LEVEL) } else { 0.0 };
            }
        }
        self.lever = match (climb, self.part) {
            (Some(climb), _) => {
                let miss = (climb - h.vel.y).clamp(-4.0, 4.0);
                self.trim = (self.trim.max(0.3) + 0.045 * miss * DT).clamp(0.0, 0.8);
                approach(self.lever, (self.trim + 0.085 * miss).clamp(0.0, 0.85), 1.2 * DT)
            }
            _ if falling => {
                // Down, and then as little as keeps the rotor where it should be. In the flare it is left alone, and winds up.
                if self.part == Part::Fall {
                    if self.t < DT * 1.5 {
                        self.trim = 0.05;
                    }
                    self.trim = (self.trim + 0.05 * (self.rotor - FREE) * DT).clamp(0.0, 0.3);
                    approach(self.lever, (self.trim + if h.engines[0] { 2.6 } else { 1.6 } * (self.rotor - FREE)).clamp(0.0, 0.5), 1.5 * DT)
                } else {
                    approach(self.lever, self.trim.min(0.06), 0.5 * DT)
                }
            }
            (_, Part::Pull) if h.engines[0] => {
                // The engines are there again: stop it, and hold it.
                let miss = (0.35 + sink).clamp(-4.0, 6.0);
                self.trim = (self.trim.max(0.42) + 0.05 * miss * DT).clamp(0.0, 0.8);
                // No more than the engines can turn the rotor for.
                let most = 0.88 - 2.5 * (0.955 - self.rotor).max(0.0) - 0.30 * smoothstep(along, 45.0 * KT, 75.0 * KT);
                approach(self.lever, (self.trim + 0.09 * miss).clamp(0.0, most), 1.1 * DT)
            }
            _ => {
                // What the rotor has stored, spent so that it arrives gently, for as long as there is any.
                if h.on_ground() {
                    approach(self.lever, 0.0, 0.25 * DT)
                } else {
                    let gentle = 0.5 + 0.35 * self.height.max(0.0) * FT;
                    let miss = sink - gentle;
                    // The slower it turns, the more blade it takes for the same.
                    self.trim = (self.trim + (0.16 * miss + 0.55 * (1.0 - self.rotor).max(0.0)).clamp(-0.1, 0.8) * DT).clamp(0.0, 1.0);
                    approach(self.lever, (self.trim + 0.13 * miss).clamp(0.0, 1.0), 1.4 * DT)
                }
            }
        };
        // Round at a bank, and straight without one. At the bottom the pedals keep it straight.
        let line = wrap_pi(self.to_go.heading() - h.vel.heading());
        let bank = match self.part {
            // Let go, and more or less toward the mark, it goes there: that is not what this is about.
            Part::Fall if push.right.abs() < 0.1 && line.abs() < deg(25.0) => (1.6 * line).clamp(-deg(9.0), deg(9.0)) * smoothstep(self.height, 150.0, 240.0),
            Part::Fall => push.right * deg(38.0),
            _ => push.right * deg(10.0),
        };
        self.heading = h.att.heading_pitch_bank().0;
        helo::Ask { help: Help::Steady, attitude: Some((nose, bank)), lever: self.lever, ..Default::default() }
    }
}
