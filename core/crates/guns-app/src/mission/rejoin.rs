//! The rules of a rejoin in a turn: a leader goes round, somebody cuts the corner and comes up beside him.
//!
//! The numbers are the ones a school teaches for a jet of this kind: US Air Force AETCMAN 11-251, *T-38C Flying
//! Fundamentals*, 10 September 2024, 6.20 and 6.21. The leader holds 300 knots and thirty degrees of bank and does
//! nothing else. The other comes about thirty knots faster, some fifty feet below him, on the inside, on a line about
//! 45 degrees off his tail. If he is too fast he goes past, early, low and behind, slows down out there and comes
//! back in. That is what the book tells him to do, so here it counts as well done.

use crate::career::Career;
use crate::flight::{Flight, Intent};
use crate::help::{Lean, Ring};
use crate::mission::run::{Base, Cue, Stage};
use crate::wing::{Body, FINGERTIP, Friend, Order, Place, ROUTE, Spot, Wing};
use guns_core::frame::WingPhase;
use guns_core::math::{approach, atan2, ramp};
use guns_core::units::{FT, KT, to_deg};
use guns_core::{DT, EventKind, Frame, JetId, V3};

pub const LEADER: JetId = JetId(2);
/// What the leader holds: bank in degrees and airspeed in knots.
pub const BANK: f64 = 30.0;
pub const KNOTS: f64 = 300.0;
/// Seconds before he begins his turn.
const CALLS: f64 = 1.2;
/// How far below him to come, metres, and how far off his tail, degrees.
pub const BELOW: f64 = 50.0 * FT;
pub const LINE: f64 = 45.0;
/// Within this his speed has limits of its own, metres.
const NEAR: f64 = 3_000.0 * FT;
/// By here the speed should be gone, or the jet should be going past, metres. (ours: the book says "early")
const LATE: f64 = 1_000.0 * FT;
/// The jet is this long, metres, and the trainer. Two of them is the least to leave behind his tail when going past.
const LENGTH: f64 = crate::shape::LENGTH;
const TRAINER: f64 = 14.1;
/// Hardest anybody can count on slowing down with the power off, m/s2. Needing more than this he is too fast.
const SLOWS: f64 = 2.0;
/// Seconds settled in the loose place before he is asked in, seconds in the close one before it is over, and how long
/// he is given to get from one to the other: being beside him is enough.
const LOOSE: f64 = 2.5;
const CLOSE: f64 = 2.5;
const PATIENCE: f64 = 40.0;
/// Two people who change about have less of it, and begin nearer: a turn each has to be short enough to hand over.
const SHORT: f64 = 12.0;
const NEARER: f64 = 0.62;
/// This near the loose place, metres, for this long is near enough for them.
const ABOUT: f64 = 18.0;
const THERE: f64 = 2.0;
/// Seconds between one mark of the way he came and the next.
const TRAIL: f64 = 0.5;
/// What the throttle spans for somebody who has no lever, knots, and how fast it moves.
const SPAN: (f64, f64) = (230.0, 450.0);
const QUICKER: f64 = 16.0;

/// Where a go begins, from the leader: which way he will turn (right is 1), how far behind, how far to the inside,
/// how far below, metres, and how much faster, knots.
#[derive(Clone, Copy, Debug)]
struct From {
    turn: f64,
    behind: f64,
    inside: f64,
    below: f64,
    faster: f64,
}
/// Never the same twice running. The first is an ordinary one, and every other after it is too fast.
const GOES: [From; 6] = [
    From { turn: -1.0, behind: 1_150.0, inside: 320.0, below: 12.0, faster: 32.0 },
    From { turn: 1.0, behind: 950.0, inside: 160.0, below: 15.0, faster: 105.0 },
    From { turn: 1.0, behind: 1_000.0, inside: 700.0, below: 25.0, faster: 35.0 },
    From { turn: -1.0, behind: 1_150.0, inside: 60.0, below: 5.0, faster: 120.0 },
    From { turn: -1.0, behind: 1_300.0, inside: -260.0, below: -20.0, faster: 40.0 },
    From { turn: 1.0, behind: 850.0, inside: 280.0, below: 30.0, faster: 95.0 },
];

/// How much faster than the leader the book lets anybody be from here, m/s: from nearly behind him, from the middle, and from well out
/// to the side. `off` is the angle off his tail in degrees.
pub fn most(off: f64) -> f64 {
    let off = off.abs();
    (if off < LINE { 50.0 - 20.0 * ramp(off, 15.0, LINE) } else { 30.0 - 20.0 * ramp(off, LINE, 70.0) }) * KT
}

/// A person who leads and has not turned after this long, seconds, is joined as he goes.
const STRAIGHT: f64 = 12.0;
/// How long most take to begin to, seconds. (ours)
const LOOKS: f64 = 3.0;
/// By here, metres, whoever joins sees for himself that he has to go past, if nobody has told him. (ours)
const SEES: f64 = 1.25 * LATE;
/// How fast the other was coming is kept for the end from each of these, feet.
const MARKS: [f64; 4] = [3_000.0, 2_000.0, 1_000.0, 500.0];

/// How somebody went past.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past {
    /// Metres from the leader's tail to the player's nose, and below him.
    pub behind: f64,
    pub below: f64,
    /// How long the aircraft are.
    pub length: f64,
}
impl Past {
    /// Two lengths behind his tail, and below him.
    pub fn is_well_done(&self) -> bool {
        self.behind >= 2.0 * self.length - 2.0 && self.below > 4.0
    }
}

/// The fastest he was for where he was, against the leader's own speed: that, what the book allows there, m/s, and how far off he was, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Closing {
    pub speed: f64,
    pub most: f64,
    pub from: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Cutting the corner.
    Coming,
    /// Too fast: go past.
    Past,
    /// Out there, and slow enough to come back.
    Back,
    /// Beside him with room, and then close.
    Beside,
    In,
}

/// How it ended, the worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Under,
    InFront,
    /// Too fast, and went for it all the same.
    Saved,
    WentPast,
    Joined,
}

#[derive(Clone, Copy, Debug, Default)]
struct Told {
    call: bool,
    past: bool,
    end: bool,
}

pub struct Rejoin {
    /// Which of [`GOES`] this is.
    go: usize,
    /// Two people take turns at it.
    pub short: bool,
    /// Only the ordinary one. In the trainer a remote has not enough in it to go past somebody and come back.
    ordinary: bool,
    remote: bool,
    pub now: f64,
    /// How long both aircraft are, metres.
    length: f64,
    pub part: Part,
    /// Which side of him the player is on: inside his turn is more than nothing, metres. And along: ahead is more.
    side: f64,
    along: f64,
    pub closing: Closing,
    pub past: Option<Past>,
    /// Sums over the way in: seconds, metres below, degrees off his tail.
    way: [f64; 4],
    /// Has been on the inside of his turn.
    inside: bool,
    under: bool,
    front: bool,
    /// Still far too fast when it was too late to be, and not going past.
    saved: bool,
    /// Seconds about where the loose place is.
    there: f64,
    /// Seconds beside him.
    beside: f64,
    /// Airspeed for somebody with no lever, knots.
    pace: f64,
    told: Told,
    /// Which way he really went, when it is a person who leads.
    turned: Option<f64>,
    /// There when it is a person who leads: how long he has flown straight on, seconds, until he turns and it begins. What he
    /// sees of the other's speed only he is shown, and he says it aloud.
    pub led: Option<f64>,
    begun: bool,
    /// How fast the other was coming when he first came within each of [`MARKS`].
    pub marks: Vec<Closing>,
    /// How long it took, once it is over.
    pub took: Option<f64>,
    /// The way he has come, as metres to the inside of the leader and ahead of him, some times a second.
    pub trail: Vec<[f32; 2]>,
}

impl Default for Rejoin {
    fn default() -> Rejoin {
        Rejoin::new()
    }
}

impl Rejoin {
    pub fn new() -> Rejoin {
        Rejoin {
            go: 0,
            short: false,
            ordinary: false,
            remote: false,
            now: 0.0,
            length: LENGTH,
            part: Part::Coming,
            side: 0.0,
            along: 0.0,
            closing: Closing::default(),
            past: None,
            way: [0.0; 4],
            inside: false,
            under: false,
            front: false,
            saved: false,
            there: 0.0,
            beside: 0.0,
            pace: KNOTS,
            told: Told::default(),
            turned: None,
            led: None,
            begun: false,
            marks: Vec::new(),
            took: None,
            trail: Vec::new(),
        }
    }

    /// The next one, from somewhere else.
    /// `remote` is whether the last was flown with one.
    pub fn another(&mut self, remote: bool) {
        self.go += 1;
        self.remote = remote;
    }
    fn from(&self) -> From {
        if self.ordinary {
            // To one side and then to the other.
            return From { turn: if self.go.is_multiple_of(2) { -1.0 } else { 1.0 }, ..GOES[0] };
        }
        let from = GOES[self.go % GOES.len()];
        // Whoever comes in too fast needs the room to see it, and to be told.
        let nearer = if self.short && from.faster < 60.0 { NEARER } else { 1.0 };
        // A person who leads takes a moment to begin his turn, and the other is coming all that while.
        let meanwhile = if self.short { from.faster * KT * LOOKS } else { 0.0 };
        From { behind: from.behind * nearer + meanwhile, inside: from.inside * nearer, ..from }
    }
    /// Which way he turns: right is 1.
    fn turn(&self) -> f64 {
        self.turned.unwrap_or(self.from().turn)
    }
    /// A leader who turns right has his inside on the right.
    pub fn turns_right(&self) -> bool {
        self.turn() > 0.0
    }
    /// It is a person who leads, and he has gone the other way.
    pub fn he_turns(&mut self, right: bool, flight: &mut Flight) {
        if right != self.turns_right() && matches!(self.part, Part::Coming | Part::Past | Part::Back) {
            self.turned = Some(if right { 1.0 } else { -1.0 });
            self.side = -self.side;
            flight.wing.join(LEADER, self.place(ROUTE));
        }
    }

    /// Whether a person leads, and whether he has begun to turn. That is what begins it: nobody has to say or press anything.
    pub fn led_by_a_person(&mut self, is: bool, turning: bool) {
        self.led = is.then(|| self.led.unwrap_or(0.0));
        self.begun |= !is || turning;
    }
    pub fn has_begun(&self) -> bool {
        self.led.is_none() || self.begun
    }
    fn is_there(&self) -> bool {
        self.there > THERE
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        let school = flight.seat.is_some();
        *self = Rejoin { go: self.go, short: self.short, ordinary: school && self.remote, remote: self.remote, ..Rejoin::new() };
        let from = self.from();
        let way = flight.jet.vel.flat().unit_or(V3::FORWARD);
        let right = V3::UP.cross(way);
        // The mission says where the leader is, and the player comes from behind him.
        self.length = if school { TRAINER } else { LENGTH };
        let his = Flight::begin(flight.jet.law, flight.jet.pos, way, KNOTS * KT);
        let pos = his.jet.pos - way * from.behind + right * (from.turn * from.inside) - V3::UP * from.below;
        let damp = flight.damp;
        self.pace = KNOTS + from.faster;
        *flight = Flight::begin(flight.jet.law, pos, way, self.pace * KT).trimmed(self.pace * KT);
        flight.damp = damp;
        let orders = vec![Order::Wait(CALLS), Order::Turn { bank: from.turn * BANK, knots: KNOTS }];
        flight.wing = Wing::of(vec![Friend::new(LEADER, Body::Flight(Box::new(his)), orders)]);
        flight.wing.join(LEADER, self.place(ROUTE));
        // His power is his own business: help with it would hide the only thing there is to learn.
        flight.wing.own_power = true;
        if school {
            // Both of them.
            let law = flight.jet.law;
            *flight = std::mem::replace(flight, Flight::new(law)).in_the_trainer();
        }
        b.cues.push(Cue::Pass(self.go));
    }

    /// A place beside the leader, on the inside of his turn.
    fn place(&self, of: Place) -> Place {
        if self.turns_right() { of } else { of.left() }
    }

    /// Angle off his tail, degrees, and how far below him, metres.
    pub fn off(&self) -> f64 {
        to_deg(atan2(self.side.abs(), -self.along))
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame) {
        if b.stage != Stage::Fly || !frame.player.alive {
            self.aim(flight);
            return;
        }
        if !self.has_begun() {
            self.led = self.led.map(|t| t + DT);
            self.begun = self.led.is_some_and(|t| t > STRAIGHT);
            self.aim(flight);
            return;
        }
        self.now += DT;
        let Some(him) = flight.wing.friend(LEADER).map(Friend::spot) else { return };
        let me = Spot::of(&flight.jet);
        let [right, _, ahead] = him.axes();
        let to = me.pos - him.pos;
        let was = self.side;
        (self.side, self.along) = (to.dot(right) * self.turn(), to.dot(ahead));
        let (far, below) = (to.length(), him.pos.y - me.pos.y);
        // How much faster than him, which is what the book counts and what takes time to be rid of. The rest of the
        // closing comes from cutting the corner, and goes away by itself as the two of them come to point the same way.
        let faster = me.cas - him.cas;
        if self.trail.len() < (self.now / TRAIL) as usize + 1 && self.took.is_none() {
            self.trail.push([self.side as f32, self.along as f32]);
        } else if let Some(last) = self.trail.last_mut().filter(|_| self.took.is_none()) {
            *last = [self.side as f32, self.along as f32];
        }
        let facts = flight.wing.facts();
        b.record.lowest = b.record.lowest.min(frame.player.agl);

        // What the book has numbers for, on the way in and before he is beside him.
        // Whoever was put outside his turn is not marked for that: the line counts from when he has come inside it.
        self.inside |= self.side > 0.0;
        if matches!(self.part, Part::Coming | Part::Past) && self.past.is_none() && self.now > CALLS && far > 110.0 {
            self.way[0] += DT;
            self.way[1] += below * DT;
            if self.inside {
                self.way[2] += self.off() * DT;
                self.way[3] += DT;
            }
            let most = most(self.off());
            // Whoever begins nearer than a mark was never at it.
            while self.marks.len() < MARKS.len() && far < MARKS[self.marks.len()] * FT {
                let from = MARKS[self.marks.len()] * FT;
                self.marks.push(Closing { speed: faster, most, from: if from - far > 60.0 { 0.0 } else { from } });
            }
            if far < NEAR && (self.closing.most == 0.0 || faster / most > self.closing.speed / self.closing.most) {
                self.closing = Closing { speed: faster, most, from: far };
            }
        }
        // Under him, or across in front of him, is what the whole thing is arranged to avoid.
        // Beside him close in, the trainer's middle is less than nine metres from his.
        self.under |= self.side.abs() < 0.3 * self.length && self.along.abs() < self.length && below.abs() < 40.0 && self.part != Part::In;
        self.front |= self.along > self.length && self.side.abs() < 60.0 && far < 400.0;
        if was > 0.0 && self.side <= 0.0 && self.along < 0.0 && far < 700.0 && self.past.is_none() && (self.part == Part::Past || self.part == Part::Coming && faster > 8.0 * KT) {
            self.past = Some(Past { behind: -self.along - self.length, below, length: self.length });
            self.part = Part::Past;
        }

        let hot = faster > 1.35 * most(self.off()) && faster > 14.0 * KT;
        self.saved |= hot && far < LATE && self.past.is_none() && self.part != Part::In;
        let room = (far - 60.0).max(6.0);
        // Speed that has to go before he gets there, and how hard he would have to slow to be rid of it in time.
        // Out there he goes round a wider circle, and has to be a little faster to stay where he is.
        let forward = (me.vel - him.vel - him.swing().cross(to)).dot(ahead);
        self.there = if self.short && facts.off.length() < ABOUT && facts.closing.abs() < 3.0 { self.there + DT } else { 0.0 };
        let needs = faster.max(0.0) * faster.max(0.0) / (2.0 * room);
        let too_fast = self.part == Part::Coming && self.now > CALLS && far < NEAR && far > 90.0 && self.along < -25.0 && (needs > SLOWS || hot && far < 0.8 * NEAR);
        // With a person ahead of him he is told by that person, or finds out late. When he then does what the book says, power all
        // the way back or a course that passes behind, the circle goes with him.
        let across = (me.vel - him.vel - him.swing().cross(to)).dot(right) * self.turn();
        let passes = self.side + across * (-self.along - self.length) / forward.max(1.0) < -10.0;
        let goes_past = too_fast && (self.led.is_none() || far < SEES || passes || frame.player.throttle < 0.05);
        let settled = facts.phase == WingPhase::Settled && facts.settled > LOOSE || self.is_there();
        self.part = match self.part {
            Part::Coming if goes_past => Part::Past,
            // Once it is decided it is decided. Somebody who has slowed down too much to get across has nothing to go past.
            Part::Past if self.past.is_none() && faster < 2.0 * KT => Part::Coming,
            Part::Past if self.past.is_some() && forward < 2.5 => Part::Back,
            Part::Back if self.side > 14.0 => Part::Coming,
            Part::Coming | Part::Back if settled => {
                flight.wing.join(LEADER, self.place(FINGERTIP).of(flight.wing.build));
                Part::Beside
            }
            Part::Beside if facts.phase == WingPhase::Settled && facts.settled > CLOSE => Part::In,
            part => part,
        };
        if matches!(self.part, Part::Beside | Part::In) {
            self.beside += DT;
        }
        if self.took.is_none() && (self.part == Part::In || self.beside > if self.short { SHORT } else { PATIENCE }) {
            self.took = Some(self.now);
        }
        if frame.events.iter().any(|e| e.kind == EventKind::AvoidOn) {
            b.record.note("turned-away");
        }
        self.aim(flight);
    }

    /// Where the circle leads: up the line inside his turn, or past behind him, and back.
    fn aim(&self, flight: &mut Flight) {
        let Some(him) = flight.wing.friend(LEADER).map(Friend::spot) else { return };
        let me = &flight.jet;
        let [right, _, ahead] = him.axes();
        let inside = right * self.turn();
        let far = (me.pos - him.pos).length();
        let tail = |behind: f64, out: f64| him.pos - ahead * (self.length + behind) - inside * out - V3::UP * BELOW;
        let place = match self.part {
            Part::Past if self.past.is_none() => tail(2.6 * self.length, 45.0),
            Part::Past => tail(3.0 * self.length, 95.0),
            Part::Back => tail(2.6 * self.length, -40.0),
            // Ahead of him already: out to the side he is on, and wait for him to go by.
            Part::Coming if self.along > 25.0 => tail(self.length, 70.0 * if self.side > 0.0 { -1.0 } else { 1.0 }),
            Part::Coming if far > 260.0 && self.now > CALLS => {
                // A little wide of the line, because whoever flies to it is always a little behind.
                him.pos + (inside * 0.79 - ahead * 0.61) * (0.5 * far) - V3::UP * BELOW
            }
            _ => {
                flight.wing.aim = None;
                return;
            }
        };
        flight.wing.aim = Some((place, him.vel + him.swing().cross(place - him.pos)));
    }

    /// Somebody with no lever moves a speed up and down, and it stays where he leaves it.
    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, dt: f64) -> Intent {
        if !helped {
            return intent;
        }
        let power = match &intent {
            Intent::Lean(l) => l.power,
            Intent::Ring(r) => r.power,
            _ => return intent,
        };
        // Beside him the jet looks after it, and hands it back at the speed they have.
        let kept = flight.wing.keeps_the_power();
        self.pace = if kept && power == 0.0 { approach(self.pace, flight.jet.cas() / KT, 40.0 * dt) } else { self.pace + power.clamp(-1.0, 1.0) * QUICKER * dt };
        self.pace = self.pace.clamp(SPAN.0, SPAN.1);
        // All the way back is the brake here as well, and he is left with the speed he has when he lets go.
        let brakes = power < -0.9 && !kept;
        if brakes {
            self.pace = (flight.jet.cas() / KT).clamp(SPAN.0, SPAN.1);
        }
        let power = if brakes { -1.0 } else { 0.0 };
        match intent {
            Intent::Lean(l) => Intent::Lean(Lean { power, speed: self.pace * KT, ..l }),
            Intent::Ring(r) => Intent::Ring(Ring { power, speed: self.pace * KT, ..r }),
            other => other,
        }
    }

    pub fn pass_time(&mut self, b: &mut Base, career: &mut Career) {
        if b.stage != Stage::Fly {
            return;
        }
        let words = &mut career.words;
        let side = if self.turns_right() { "right" } else { "left" };
        let once = |told: &mut bool, is: bool| is && !std::mem::replace(told, true);
        let t = &mut self.told;
        // Two people beside each other say what they like.
        if !self.short && once(&mut t.call, self.now > 0.4) {
            b.speech.say(words.say("rejoin.call", &[side]));
            b.speech.say(words.say("rejoin.two", &[]));
        }
        if !self.short && once(&mut t.past, self.past.is_some()) {
            b.speech.cut_in(words.say("rejoin.past", &[]));
        }
        if self.took.is_some() && once(&mut t.end, true) {
            self.finish(b, career);
        }
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let r = &mut b.record;
        let well = matches!(self.verdict(), Verdict::Joined | Verdict::WentPast);
        r.note(match self.verdict() {
            Verdict::Joined => "joined",
            Verdict::WentPast => "went-past",
            Verdict::Saved => "saved-it",
            Verdict::Under => "under",
            Verdict::InFront => "in-front",
        });
        // Kept as so many seconds under five minutes, because more is better there. Only what is flown well counts.
        r.score = if well { (300.0 - self.took.unwrap_or(300.0)).clamp(0.0, 300.0) } else { 0.0 };
        if well {
            r.new_best = career.better(b.mission.id, usize::from(b.remote), r.score);
        }
        b.to(Stage::Done);
    }

    pub fn verdict(&self) -> Verdict {
        if self.under {
            Verdict::Under
        } else if self.front {
            Verdict::InFront
        } else if self.past.is_some_and(|p| p.is_well_done()) {
            Verdict::WentPast
        } else if self.saved || self.past.is_some() {
            Verdict::Saved
        } else {
            Verdict::Joined
        }
    }

    /// Metres from the leader to the furthest that a picture from above has to show.
    pub fn reach(&self) -> f32 {
        let f = self.from();
        (f.behind * f.behind + f.inside * f.inside).sqrt() as f32 * 1.12
    }

    /// On the way in, on average: metres below him and degrees off his tail.
    pub fn below(&self) -> f64 {
        self.way[1] / self.way[0].max(DT)
    }
    pub fn line(&self) -> f64 {
        self.way[2] / self.way[3].max(DT)
    }

    /// What to do, in a few words, and whether it is urgent.
    pub fn advice(&self, facts: &guns_core::frame::WingFrame) -> Option<(&'static str, bool)> {
        Some(match self.part {
            _ if facts.avoiding => ("TOO CLOSE: THE JET IS TURNING AWAY", true),
            Part::Coming if self.now < CALLS + 1.0 => return None,
            Part::Coming if self.along > 25.0 => ("YOU ARE AHEAD OF HIM. POWER BACK", true),
            Part::Coming if facts.distance > 260.0 => ("CUT THE CORNER, INSIDE HIS TURN", false),
            Part::Coming if facts.distance > 110.0 => ("SLOW DOWN, AND UP BESIDE HIM", false),
            Part::Coming => ("STOP HERE, BESIDE HIM", false),
            Part::Past if self.past.is_none() => ("TOO FAST: GO PAST, LOW AND BEHIND HIM", true),
            Part::Past => ("POWER BACK. STAY OUT HERE", false),
            Part::Back => ("NOW BACK, UNDER AND BEHIND HIM", false),
            Part::Beside => ("SLIDE IN CLOSE", false),
            Part::In => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::deg;

    #[test]
    fn the_book_allows_less_the_further_out_to_the_side() {
        let at = |off: f64| (most(off) / KT).round();
        assert_eq!([at(5.0), at(45.0), at(80.0)], [50.0, 30.0, 10.0]);
        assert!((1..90).all(|i| most(f64::from(i)) >= most(f64::from(i + 1))));
    }

    #[test]
    fn past_is_two_lengths_behind_and_below() {
        assert!(Past { behind: 60.0, below: 15.0, length: LENGTH }.is_well_done());
        assert!(!Past { behind: 12.0, below: 15.0, length: LENGTH }.is_well_done() && !Past { behind: 60.0, below: -5.0, length: LENGTH }.is_well_done());
        assert!(deg(LINE) > 0.7 && BELOW > 15.0);
    }
}
