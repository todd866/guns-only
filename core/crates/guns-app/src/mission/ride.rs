//! A ride with an instructor in the back: she says once what is wanted, lets it be flown, takes the aircraft
//! when she has to and gives it back, and afterwards names one thing to put right.
//!
//! Nobody fails. What was flown is on the sheet, and it can be flown again.

use crate::career::Career;
use crate::flight::{Flight, Intent};
use crate::mission::figure::{self, Figure, Flown, Grade, Mark, in_plane};
use crate::circuit::Guide;
use crate::mission::held::toward;
use crate::mission::list::Start;
use crate::mission::run::{Base, Cue, Stage};
use crate::mission::words::Line;
use guns_core::units::{KT, deg};
use guns_core::{DT, Frame};
use guns_flight::{Jet, Power, Stick};

/// Whose hands it is in, and what they are doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Getting the speed.
    Before,
    /// In the manoeuvre.
    In,
    /// She has it, until it is level and at the height and heading it began at.
    Hers,
    After,
}

/// Why she took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Slow,
    Leaning,
    Stopped,
    Low,
}

impl Why {
    pub fn word(self) -> &'static str {
        match self {
            Why::Slow => "slow",
            Why::Leaning => "leaning",
            Why::Stopped => "stopped",
            Why::Low => "low",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Told {
    brief: bool,
    pull: bool,
    fast: bool,
    more: bool,
    less: bool,
    top: bool,
    down: bool,
    wings: bool,
}

pub struct Ride {
    pub figure: Figure,
    start: Start,
    pub part: Part,
    /// Seconds in this part.
    age: f64,
    pub flown: Flown,
    /// The same thing done properly.
    pub model: Flown,
    pub marks: Vec<Mark>,
    /// Which go this is, from 0, and why she took the last one.
    pub go: u32,
    why: Option<Why>,
    told: Told,
    /// She is being asked to say something by a step of flying, which cannot speak.
    says: Vec<&'static str>,
    /// What she wrote at the foot of the sheet.
    pub remark: Option<Line>,
}

/// The most G and the least that the stick can ask for here: gentler hands, and the same aircraft.
const REACH: (f64, f64) = (1.5, -1.0);
/// How far out of its plane, seconds without going on round, and metres below where it began, before she takes it.
const LEANS: f64 = 35.0;
const STOPS: f64 = 4.0;
const DROPS: f64 = 650.0;
/// How far the height may wander while nobody has begun, metres.
const WANDERS: f64 = 450.0;
/// How far round the height is what matters, radians.
const DOWN: f64 = 3.75;
/// Seconds she keeps it once it is level.
const SETTLES: f64 = 2.5;

impl Ride {
    pub fn new(figure: Figure, start: Start) -> Ride {
        Ride {
            figure,
            start,
            part: Part::Before,
            age: 0.0,
            flown: Flown::default(),
            model: Flown::default(),
            marks: Vec::new(),
            go: 0,
            why: None,
            told: Told::default(),
            says: Vec::new(),
            remark: None,
        }
    }

    pub fn begin(&mut self, b: &mut Base, flight: &Flight) {
        if self.model.trace.is_empty() {
            self.model = Flown::properly(&self.figure, flight, self.heading());
        }
        self.to(Part::Before);
        (self.flown, self.marks, self.why) = (Flown::default(), Vec::new(), None);
        self.told = Told { brief: self.go > 0, ..Default::default() };
        b.cues.push(Cue::Pass(0));
    }

    fn to(&mut self, part: Part) {
        (self.part, self.age) = (part, 0.0);
    }

    fn heading(&self) -> f64 {
        deg(self.start.heading)
    }
    /// It is in the player's hands.
    pub fn is_theirs(&self) -> bool {
        matches!(self.part, Part::Before | Part::In)
    }
    /// On the way down, when the height is what matters.
    pub fn is_coming_down(&self) -> bool {
        self.part == Part::In && self.flown.turned > DOWN
    }
    /// The height it is to end at, metres above the sea.
    pub fn height(&self) -> f64 {
        self.start.height
    }
    /// It is fast enough, and she has said to go.
    pub fn is_asked(&self) -> bool {
        self.told.pull
    }
    /// The bottom line of the sheet.
    pub fn overall(&self) -> Grade {
        figure::overall(&self.marks)
    }

    pub fn step(&mut self, b: &mut Base, flight: &Flight, frame: &Frame) {
        if !frame.player.alive || b.stage != Stage::Fly {
            return;
        }
        let jet = &flight.jet;
        self.age += DT;
        b.record.lowest = b.record.lowest.min(frame.player.agl);
        match self.part {
            Part::Before => {
                self.flown.watch(jet);
                if self.flown.is_begun() {
                    self.to(Part::In);
                } else if (jet.pos.y - self.start.height).abs() > WANDERS {
                    self.take(Why::Low);
                }
            }
            Part::In => {
                self.flown.watch(jet);
                if self.flown.is_over() {
                    self.marks = self.flown.marks(&self.figure, &self.model);
                    self.to(Part::After);
                } else if let Some(why) = self.trouble(jet) {
                    self.take(why);
                }
            }
            Part::Hers => {
                let there = jet.vel.elevation().abs() < deg(3.0) && (jet.pos.y - self.start.height).abs() < 120.0 && jet.lift_bank().abs() < deg(8.0) && (jet.cas() / KT - self.start.knots).abs() < 15.0;
                self.age = if there { self.age } else { self.age.min(1.0) };
                if self.age > SETTLES + 1.0 {
                    self.go += 1;
                    self.flown = Flown::default();
                    self.told = Told { brief: true, ..Default::default() };
                    self.says.push("ride.yours");
                    self.to(Part::Before);
                }
            }
            Part::After => {}
        }
    }

    fn trouble(&self, jet: &Jet) -> Option<Why> {
        let slow = jet.cas() / KT < self.figure.slowest && jet.vel.elevation() > deg(15.0);
        let low = jet.pos.y < self.start.height - DROPS;
        if slow {
            Some(Why::Slow)
        } else if self.flown.lean.abs() > deg(LEANS) {
            Some(Why::Leaning)
        } else if low {
            Some(Why::Low)
        } else {
            (self.flown.stuck > STOPS).then_some(Why::Stopped)
        }
    }

    fn take(&mut self, why: Why) {
        self.why = Some(why);
        self.says.push("ride.mine");
        self.to(Part::Hers);
    }

    /// Once a picture: say what there is to say.
    pub fn pass_time(&mut self, b: &mut Base, frame: &Frame, career: &mut Career) {
        let words = &mut career.words;
        for moment in std::mem::take(&mut self.says) {
            b.speech.cut_in(words.say(moment, &[]));
            if moment == "ride.mine" {
                let why = self.why.map_or("", |w| w.word());
                b.speech.say(words.say("ride.why", &[why]));
            }
        }
        let jet = &frame.player;
        let (knots, turned) = (jet.cas / KT, self.flown.turned);
        let (t, f) = (&mut self.told, &self.figure);
        let first = |told: &mut bool, now: bool| now && !std::mem::replace(told, true);
        match self.part {
            Part::Before => {
                if first(&mut t.brief, true) {
                    b.speech.say(words.say("ride.brief", &[f.word]));
                }
                if first(&mut t.pull, knots > f.knots - 4.0) {
                    b.speech.cut_in(words.say("ride.pull", &[f.word]));
                }
                if first(&mut t.fast, knots > f.knots + 40.0) {
                    b.speech.cut_in(words.say("ride.fast", &[f.word]));
                }
            }
            Part::In if turned > deg(20.0) => {
                let early = turned < deg(75.0);
                if first(&mut t.more, early && jet.g < 0.62 * f.g && self.flown.age > 1.8) {
                    b.speech.cut_in(words.say("ride.more", &[f.word]));
                }
                if first(&mut t.less, early && jet.g > 1.35 * f.g) {
                    b.speech.cut_in(words.say("ride.less", &[f.word]));
                }
                if first(&mut t.wings, self.flown.lean.abs() > deg(9.0)) {
                    let side = if self.flown.lean > 0.0 { "right" } else { "left" };
                    b.speech.cut_in(words.say("ride.wings", &[side]));
                }
                if first(&mut t.top, turned > deg(150.0)) {
                    b.speech.cut_in(words.say("ride.top", &[f.word]));
                }
                if first(&mut t.down, turned > DOWN) {
                    b.speech.say(words.say("ride.down", &[f.word]));
                }
            }
            Part::After if b.stage == Stage::Fly => self.finish(b, career),
            _ => {}
        }
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let words = &mut career.words;
        let fault = figure::fault(&self.marks);
        b.speech.hush();
        self.remark = match fault {
            Some(m) => words.say("ride.fix", &[m.item.word(), if m.flown > m.asked { "over" } else { "under" }]),
            None => words.say("ride.fine", &[if self.overall() == Grade::Excellent { "excellent" } else { "good" }]),
        };
        let r = &mut b.record;
        r.score = figure::score(&self.marks);
        let hands = usize::from(b.remote);
        r.medal = b.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(b.mission.id, hands, r.score);
        r.note(match self.overall() {
            Grade::Unsatisfactory => "unsatisfactory",
            Grade::Fair => "fair",
            Grade::Good => "good",
            Grade::Excellent => "excellent",
        });
        self.go += 1;
        b.cues.push(Cue::Medal(r.medal));
        b.to(Stage::Done);
    }

    /// The player's own stick, with the travel of it fitted to this ride, or hers.
    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight) -> Intent {
        let jet = &flight.jet;
        if !self.is_theirs() {
            let bank = toward(jet, self.heading(), 45.0);
            // Back up or down to where it began, without wasting time over it.
            let climb = ((self.start.height - jet.pos.y) / (4.0 * jet.vel.length().max(60.0))).clamp(-deg(15.0), deg(20.0));
            let hers = Guide { bank, climb, speed: self.start.knots * KT }.stick(jet, 0.0, 0.0);
            return Intent::Stick(Stick { roll: crate::safety::roll_to(jet, bank), ..hers });
        }
        let Intent::Hands(c) = intent else { return intent };
        // The trainer's stick is the trainer's. Whoever has asked for help has an arm that feels for the load.
        if flight.seat.is_some() && !helped {
            return intent;
        }
        let g = if c.pitch > 0.0 { 1.0 + (REACH.0 * self.figure.g - 1.0) * c.pitch } else { 1.0 - (1.0 - REACH.1) * -c.pitch };
        let roll = if helped && c.roll.abs() < 0.05 && self.part == Part::In { 0.5 * in_plane(jet, self.heading()) } else { c.roll };
        Intent::Stick(Stick { g: Some(g), roll, yaw: c.yaw, power: Power::Lever(crate::flight::lever(c.throttle)), ..Default::default() })
    }
}
