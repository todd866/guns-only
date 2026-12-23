//! Teaches somebody to fly while they are flying. One thing at a time: a person says what is wanted, the
//! control is drawn under it, and what it was called comes after they have done it. Somebody who can do it
//! already hears nothing. Somebody who is stuck is shown, by the jet, and nobody is ever held up.
//!
//! For a mission it is one call when a skill is needed:
//!
//! ```text
//! teacher.want(Want::new(Skill::Low));
//! if teacher.busy() { /* keep your own line for later */ }
//! ```
//!
//! and `hush` while somebody else is speaking. The plan behind it is spec/teaching.md.

pub mod caption;
pub(crate) mod by_hand;
mod known;
pub(crate) mod grip;
pub mod landing;
pub mod leader;
pub mod play;
pub mod school;
pub mod sofa;
pub mod tuesday;
mod words;

pub use grip::Grip;
pub use known::{Help, Item, Known, Skill};
pub use words::Line;

use crate::flight::Intent;
use crate::help::Ring;
use guns_core::math::{approach, wrap_pi};
use guns_core::units::{FT, KT, deg, to_deg, to_ft};
use guns_core::{JetFrame, V3};
use std::collections::VecDeque;

/// Where a skill is to be used, when that matters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Toward {
    #[default]
    Nothing,
    /// Whoever is in front.
    Lead,
    /// Metres above the sea.
    Height(f64),
    /// Metres above the ground.
    Ground(f64),
    Place(V3),
    /// Compass heading, radians.
    Heading(f64),
}

/// A skill somebody needs now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Want {
    pub skill: Skill,
    pub toward: Toward,
    /// Say it even to those who can: it is part of the story.
    pub aloud: bool,
}

impl Want {
    pub fn new(skill: Skill) -> Want {
        Want { skill, toward: Toward::Nothing, aloud: false }
    }
    pub fn toward(self, toward: Toward) -> Want {
        Want { toward, ..self }
    }
    pub fn aloud(self) -> Want {
        Want { aloud: true, ..self }
    }
}

/// What can be seen of a player and their jet at one picture.
#[derive(Clone, Copy, Debug)]
pub struct Seen<'a> {
    pub jet: &'a JetFrame,
    pub lead: Option<&'a JetFrame>,
    /// What the hands ask for: right, pull and power, -1..1.
    pub lean: f64,
    pub pull: f64,
    pub power: f64,
    /// The hands ask for nothing.
    pub free: bool,
    /// How far the head is turned, radians, to the right.
    pub look: f64,
    /// Where a thumb has put the ring, when it steers by one: that is what moves, and the jet follows.
    pub ring: Option<V3>,
    /// The jet is saving itself from the ground.
    pub caught: bool,
    /// Somebody has touched a control since the game began.
    pub present: bool,
}

/// A movement of the hands, to be drawn for whatever they are holding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Right and up, -1..1, as a person would think of it: up is climb.
    Fly([f32; 2]),
    Power(f32),
    Look(f32),
    LetGo,
    Wheels,
    /// The nose round, with the pedals or whatever does for them.
    Turn(f32),
    /// The button that means yes: A, a click, Enter.
    Press,
    /// Buttons or keys by what is printed on them. Any one of them will do.
    Named(&'static [&'static str]),
    /// Clicks on the ring of a remote, each right and up, -1..1.
    Clicks(&'static [[f32; 2]]),
}

/// What a lesson with a clock of its own wants said and drawn: see landing.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prompt {
    moment: &'static str,
    control: Option<(Move, &'static str)>,
    with: Vec<(&'static str, String)>,
}

impl Prompt {
    /// "" says nothing more.
    pub fn show(&mut self, moment: &'static str, control: Option<(Move, &'static str)>) {
        (self.moment, self.control) = (moment, control);
    }
    pub fn is_empty(&self) -> bool {
        self.moment.is_empty()
    }
    pub fn fill(&mut self, name: &'static str, value: String) {
        self.with.retain(|(n, _)| *n != name);
        self.with.push((name, value));
    }
}

/// What to put on the screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Caption {
    pub line: Option<Line>,
    pub control: Option<Move>,
    /// What to call it, when it is not the usual word.
    pub label: &'static str,
    /// 0 quiet .. 1 insisting.
    pub urge: f32,
    /// The jet is doing it itself.
    pub showing: bool,
}

/// After this long with nothing done, the same again more plainly. Then the jet shows it.
const PLAINER: f64 = 8.0;
const SHOWN: f64 = 14.0;
/// The same for somebody who is trying.
const TRYING: f64 = 1.5;
/// How long the jet shows something.
const SHOW: f64 = 5.0;
/// Turns at showing before moving on.
const SHOWS: u32 = 2;
/// However hard they are trying, this long on one thing is no fun.
const ENOUGH: f64 = 65.0;
/// Somebody who has done it before is left alone this long.
const TRUST: f64 = 10.0;
/// A light that says "this one".
const LIT: f64 = 7.0;
/// Two showings of a skill this close together are one.
const APART: f64 = 60.0;
/// Changes of direction inside this many seconds that make sawing.
const SAWING: (usize, f64) = (5, 4.0);
const GENTLE: f64 = 0.5;
const GENTLE_FOR: f64 = 30.0;

#[derive(Clone, Copy, Debug)]
struct Asked {
    want: Want,
    /// Seconds since it was asked, and since anything was done about it.
    time: f64,
    idle: f64,
    /// Seconds since it was asked or last shown.
    wait: f64,
    /// Seconds since it was asked, all told.
    all: f64,
    /// Seconds into showing it.
    show: Option<f64>,
    shows: u32,
    /// What counts so far: seconds held, or radians turned.
    so_far: f64,
    /// Heading at the last look, and speed at the start.
    way: f64,
    speed: f64,
    help: Help,
    plainer: bool,
    /// They have moved the right thing at least once.
    tried: bool,
}

#[derive(Debug, Default)]
pub struct Teacher {
    pub known: Known,
    /// The player has easy flying, or a remote. Otherwise it is the jet's own stick.
    pub easy: bool,
    asking_for: by_hand::Asking,
    wants: VecDeque<Want>,
    asked: Option<Asked>,
    /// What the asking line says, and seconds it has left.
    asking: Option<(Line, f64)>,
    /// Anything said besides.
    aside: VecDeque<(Line, f64)>,
    done: VecDeque<(Skill, bool)>,
    lit: Vec<(Item, f64)>,
    /// On the display for the first time, and saying what it is.
    fresh: Vec<Item>,
    hushed: bool,
    unsaved: bool,
    clock: f64,
    /// When each skill was last seen being used.
    seen: Vec<(Skill, f64)>,
    held: Held,
    saws: VecDeque<f64>,
    sawing: i8,
    gentle: f64,
    halves: usize,
    caught: bool,
    told: u32,
    /// From a lesson with a clock of its own: what it wants, and what is still to be read of it.
    prompt: Option<(Prompt, Option<(Line, f64)>)>,
}

/// How long some things have gone on, whoever asked.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    climb: f64,
    free: f64,
    low: f64,
    look: f64,
    turn: f64,
    way: f64,
}

fn reading(line: &Line) -> f64 {
    1.6 + 0.062 * line.text.len() as f64
}

/// 3,048 as "3,000", for a person to say.
fn spoken(feet: f64) -> String {
    let n = (feet / 100.0).round() as i64 * 100;
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}

impl Teacher {
    pub fn read(bytes: &[u8]) -> Teacher {
        Teacher { known: Known::read(bytes), ..Default::default() }
    }

    /// True once after anything worth keeping has changed.
    pub fn unsaved(&mut self) -> bool {
        std::mem::take(&mut self.unsaved)
    }

    /// Somebody needs this skill now. Nothing is said to a player who has it, unless it goes wrong.
    pub fn want(&mut self, want: Want) {
        self.wants.push_back(want);
    }

    /// A line of its own, from words.txt.
    pub fn say(&mut self, moment: &str) {
        if let Some(line) = words::line(moment, 0, &[]) {
            let long = reading(&line);
            self.aside.push_back((line, long));
        }
    }

    /// Something is being asked or said.
    pub fn busy(&self) -> bool {
        self.asked.is_some_and(|a| a.help != Help::None || a.want.aloud) || !self.wants.is_empty() || !self.aside.is_empty()
    }
    /// Whether there is anything to say again.
    pub fn asking_something(&self) -> bool {
        self.asked.is_some()
    }
    /// Whether it is a matter of keeping up with somebody.
    pub fn follows(&self) -> bool {
        self.asked.is_some_and(|a| matches!(a.want.skill, Skill::Lean | Skill::Roll | Skill::Turn | Skill::Climb | Skill::Power | Skill::Follow | Skill::Low))
    }
    pub fn skill(&self) -> Option<Skill> {
        self.asked.map(|a| a.want.skill)
    }
    /// Somebody else is speaking: show nothing, and wait.
    pub fn hush(&mut self, on: bool) {
        self.hushed = on;
    }
    /// The last skill to be finished with, once, and whether it was done or left for another day.
    pub fn take_done(&mut self) -> Option<(Skill, bool)> {
        self.done.pop_front()
    }
    /// Forget what was being asked.
    pub fn clear(&mut self) {
        *self = Teacher { easy: self.easy, known: std::mem::take(&mut self.known), unsaved: self.unsaved, clock: self.clock, seen: std::mem::take(&mut self.seen), ..Default::default() };
    }

    /// Whether this may be on the display.
    pub fn shows(&self, item: Item) -> bool {
        self.known.met(item)
    }
    /// Say and draw this until something else is given. The words go when they have been read; the control stays.
    pub fn prompt(&mut self, prompt: Option<&Prompt>, dt: f64) {
        let Some(p) = prompt else {
            self.prompt = None;
            return;
        };
        match &mut self.prompt {
            Some((now, line)) if now.moment == p.moment => {
                now.control = p.control;
                *line = line.take().map(|(l, left)| (l, left - dt)).filter(|(_, left)| *left > 0.0);
            }
            other => {
                let line = words::line(p.moment, 0, &p.with).map(|l| {
                    let long = reading(&l) + 1.5;
                    (l, long)
                });
                *other = Some((p.clone(), line));
            }
        }
    }

    /// How long ago this was pointed at, 0 just now .. 1 no longer.
    pub fn lit(&self, item: Item) -> Option<f32> {
        self.lit.iter().find(|(i, _)| *i == item).map(|(_, t)| (t / LIT) as f32)
    }
    /// Whether it should say what it is, which it does once.
    pub fn explains(&self, item: Item) -> bool {
        self.fresh.contains(&item)
    }
    /// How much of the player's movement to pass on.
    pub fn gentle(&self) -> f64 {
        if self.gentle > 0.0 { GENTLE } else { 1.0 }
    }

    /// What they are being asked to reach, for a mark on the display.
    pub fn toward(&self) -> Toward {
        self.asked.map_or(Toward::Nothing, |a| a.want.toward)
    }

    /// Put this on the display, if it is not there yet, without a word about it.
    pub fn show(&mut self, item: Item) {
        if self.known.meet(item) {
            self.unsaved = true;
            self.lit.push((item, 0.0));
        }
    }

    fn meet(&mut self, item: Item) {
        if self.known.meet(item) {
            self.unsaved = true;
            self.lit.push((item, 0.0));
            self.fresh.push(item);
        } else if let Some(l) = self.lit.iter_mut().find(|(i, _)| *i == item) {
            l.1 = 0.0;
        } else {
            self.lit.push((item, 0.0));
        }
    }

    /// The player asks: say it again. Asked twice, the jet shows it.
    pub fn again(&mut self, seen: &Seen) {
        let Some(mut a) = self.asked else { return };
        let up = self.asking.is_some() && a.time > 1.0;
        a.help = Help::Full;
        if up && a.show.is_none() && Self::can_show(&a) {
            self.begin_show(&mut a);
        } else {
            self.speak(&a.want, "again", 0);
        }
        a.want.skill.items().iter().for_each(|i| self.meet(*i));
        a.idle = 0.0;
        a.speed = seen.jet.cas.min(a.speed);
        self.asked = Some(a);
    }

    fn speak(&mut self, want: &Want, part: &str, turn: usize) -> bool {
        let mut with = Vec::new();
        match want.toward {
            Toward::Height(h) => with.push(("height", spoken(to_ft(h)))),
            Toward::Ground(h) => with.push(("ground", spoken(to_ft(h)))),
            Toward::Heading(h) => with.push(("heading", format!("{:03}", to_deg(h).rem_euclid(360.0).round() as i32 % 360))),
            _ => {}
        }
        // A lever that stays is taught in a turn, where it is wanted.
        let name = if want.skill == Skill::Power && !self.easy { "lever" } else { want.skill.name() };
        let line = words::line(&format!("{name}.{part}"), turn, &with);
        let found = line.is_some();
        self.asking = line.map(|l| {
            let long = reading(&l) + 2.5;
            (l, long)
        });
        found
    }

    fn can_show(a: &Asked) -> bool {
        !matches!(a.want.skill, Skill::LetGo | Skill::Hold | Skill::Look)
    }

    fn begin_show(&mut self, a: &mut Asked) {
        a.show = Some(0.0);
        a.shows += 1;
        self.speak(&a.want, "show", 0);
        self.known.struggled(a.want.skill);
        self.unsaved = true;
    }

    /// Once for each picture that is flown.
    pub fn watch(&mut self, seen: &Seen, dt: f64) {
        self.clock += dt;
        self.gentle = (self.gentle - dt).max(0.0);
        self.lit.iter_mut().for_each(|(_, t)| *t += dt);
        self.lit.retain(|(_, t)| *t < LIT);
        let lit = &self.lit;
        self.fresh.retain(|f| lit.iter().any(|(i, _)| i == f));
        self.notice(seen, dt);
        if self.hushed {
            return;
        }
        // What something was called is read to the end before anybody else speaks.
        let after = self.asked.is_none() && self.asking.is_some();
        if let Some((_, left)) = self.aside.front_mut().filter(|_| !after) {
            *left -= dt;
            if *left <= 0.0 {
                self.aside.pop_front();
            }
            // Whatever is being asked goes on meanwhile, but nothing new begins.
            if self.asked.is_none() {
                return;
            }
        } else if let Some((_, left)) = &mut self.asking {
            *left -= dt;
            if *left <= 0.0 {
                self.asking = None;
            }
        }
        match self.asked.take() {
            Some(a) => self.asked = self.pursue(a, seen, dt),
            // What it was called stays up until it has been read.
            None if self.asking.is_none() => {
                if let Some(want) = self.wants.pop_front() {
                    self.asked = Some(self.ask(want, seen));
                }
            }
            None => {}
        }
    }

    fn ask(&mut self, want: Want, seen: &Seen) -> Asked {
        let help = self.known.help(want.skill);
        if help != Help::None || want.aloud {
            want.skill.items().iter().for_each(|i| self.meet(*i));
        }
        if help == Help::Full || want.aloud {
            self.speak(&want, "ask", 0);
        }
        Asked { want, time: 0.0, idle: 0.0, wait: 0.0, all: 0.0, show: None, shows: 0, so_far: 0.0, way: seen.jet.vel.heading(), speed: seen.jet.cas, help, plainer: false, tried: false }
    }

    fn pursue(&mut self, mut a: Asked, seen: &Seen, dt: f64) -> Option<Asked> {
        a.all += dt;
        if let Some(t) = &mut a.show {
            *t += dt;
            // Taking hold again ends it.
            let took = *t > 1.2 && (seen.lean.abs() > 0.4 || seen.pull.abs() > 0.4 || seen.power.abs() > 0.4);
            if *t > SHOW || took {
                a.show = None;
                (a.idle, a.so_far) = (0.0, 0.0);
                a.speed = seen.jet.cas.min(a.speed);
                self.speak(&a.want, "again", 0);
            }
            return Some(a);
        }
        a.time += dt;
        a.wait += dt;
        a.idle = if busy_with(a.want.skill, seen) { 0.0 } else { a.idle + dt };
        a.tried |= a.idle == 0.0;
        if done(&mut a, seen, &self.held, dt) && a.time > 1.0 {
            // The jet may have done it for them.
            if a.tried {
                self.did(a.want.skill);
            }
            let easy = a.help == Help::None || a.time < 3.0 && self.known.times(a.want.skill) > 1;
            if easy || !self.speak(&a.want, "got", 0) {
                self.asking = None;
            }
            self.done.push_back((a.want.skill, true));
            return None;
        }
        // Somebody who has done this before gets time to remember, and then what a beginner gets.
        let late = match a.help {
            Help::Full => 0.0,
            Help::Drawing => 4.0,
            Help::None => TRUST,
        };
        let waited = (a.time - late).max(0.0);
        let stuck = |limit: f64| waited > limit && a.wait > limit && (a.idle > limit * 0.5 || a.wait > limit * TRYING);
        if self.known.pilot {
            // They said that they need none of this.
            return if waited > 60.0 { self.leave(&a) } else { Some(a) };
        }
        if a.all > ENOUGH && seen.present {
            return self.leave(&a);
        }
        if waited > 0.0 && a.help == Help::None {
            a.help = Help::Drawing;
            a.want.skill.items().iter().for_each(|i| self.meet(*i));
        }
        if !a.plainer && stuck(PLAINER) {
            a.plainer = true;
            a.help = Help::Full;
            self.speak(&a.want, "again", 0);
            a.want.skill.items().iter().for_each(|i| self.meet(*i));
        } else if stuck(SHOWN) {
            // With nobody there it can go on showing for ever.
            if Self::can_show(&a) && (a.shows < SHOWS || !seen.present) {
                self.begin_show(&mut a);
                a.wait = 0.0;
            } else if seen.present {
                return self.leave(&a);
            }
        }
        Some(a)
    }

    fn leave(&mut self, a: &Asked) -> Option<Asked> {
        if !self.known.pilot {
            self.speak(&a.want, "later", 0);
        }
        self.done.push_back((a.want.skill, false));
        None
    }

    fn did(&mut self, skill: Skill) {
        if self.seen.iter().any(|(s, t)| *s == skill && self.clock - t < APART) {
            return;
        }
        self.seen.retain(|(s, _)| *s != skill);
        self.seen.push((skill, self.clock));
        self.known.did(skill);
        self.unsaved = true;
    }

    /// What is worth knowing about the flying, whether or not anything was asked.
    fn notice(&mut self, seen: &Seen, dt: f64) {
        let (jet, h) = (seen.jet, &mut self.held);
        let bank = jet.att.heading_pitch_bank().2;
        let way = jet.vel.heading();
        let turned = wrap_pi(way - h.way);
        h.way = way;
        let count = |held: &mut f64, on: bool| *held = if on { *held + dt } else { 0.0 };
        count(&mut h.climb, (seen.pull > 0.12 || !self.easy && bank.abs() < deg(20.0)) && jet.vel.elevation() > deg(4.0));
        count(&mut h.free, seen.free && bank.abs() < deg(8.0));
        count(&mut h.low, jet.agl < 1_000.0 * FT && !seen.caught);
        count(&mut h.look, seen.look.abs() > deg(40.0));
        let turns = if self.easy { seen.lean.abs() > 0.12 } else { bank.abs() > deg(20.0) };
        h.turn = if turns && turned.abs() < 0.2 { h.turn + turned } else { 0.0 };
        if self.showing() {
            self.held = Held { way, ..Default::default() };
            self.sawing = 0;
            return;
        }
        let shown = [
            (if self.easy { Skill::Lean } else { Skill::Turn }, self.held.turn.abs() > deg(35.0)),
            (Skill::Climb, self.held.climb > 1.0),
            (Skill::Look, self.held.look > 0.6),
            (Skill::Low, self.held.low > 15.0),
        ];
        shown.into_iter().filter(|(_, yes)| *yes).for_each(|(skill, _)| self.did(skill));

        // Sawing at the stick is what everybody does when they are behind the jet.
        let side = if seen.lean > 0.5 { 1 } else if seen.lean < -0.5 { -1 } else { self.sawing };
        if side != self.sawing && self.sawing != 0 {
            self.saws.push_back(self.clock);
        }
        self.sawing = side;
        while self.saws.front().is_some_and(|t| self.clock - t > SAWING.1) {
            self.saws.pop_front();
        }
        if self.saws.len() >= SAWING.0 && self.gentle == 0.0 && !self.known.pilot && self.asked.is_some() && !self.busy_aside() {
            self.saws.clear();
            self.gentle = GENTLE_FOR;
            if let Some(line) = words::line("half", self.halves, &[]) {
                self.halves += 1;
                self.aside.push_back((line, 2.2));
            }
        }
        if jet.g > 4.0 && self.asked.is_some() && self.known.met(Item::Speed) && !self.known.met(Item::Load) && !self.busy_aside() {
            self.meet(Item::Load);
            self.say("load");
        }
        if self.caught && !seen.caught && self.asked.is_some() && !self.busy_aside() && self.told < 2 {
            self.told += 1;
            self.say("caught");
        }
        self.caught = seen.caught;
    }

    fn busy_aside(&self) -> bool {
        !self.aside.is_empty()
    }
    pub fn showing(&self) -> bool {
        self.asked.is_some_and(|a| a.show.is_some())
    }

    /// The hands of the jet itself, while it shows how.
    pub fn hands(&self, seen: &Seen, speed: f64) -> Option<Intent> {
        let a = self.asked?;
        let t = a.show?;
        let jet = seen.jet;
        if !self.easy {
            return Some(Intent::Hands(by_hand::shows(&a.want, seen, t)));
        }
        let mut ring = Ring { heading: jet.vel.heading(), climb: 0.0, power: 0.0, speed };
        let to_height = |h: f64| ((h - jet.pos.y) / 500.0).clamp(-deg(14.0), deg(14.0));
        let at = |p: V3| (p - jet.pos).unit_or(V3::FORWARD);
        match a.want.skill {
            Skill::Lean => ring.heading = seen.lead.map_or(ring.heading + deg(20.0), |l| at(l.pos).heading()),
            Skill::Follow | Skill::Low => ring.heading = seen.lead.map_or(ring.heading, |l| at(l.pos).heading()),
            Skill::Climb => ring.climb = if t < 3.0 { deg(9.0) } else { 0.0 },
            Skill::Power => (ring.power, ring.climb) = (if t < 3.5 { 1.0 } else { 0.0 }, 0.0),
            _ => {}
        }
        match a.want.toward {
            Toward::Height(h) => ring.climb = to_height(h),
            Toward::Ground(h) => ring.climb = to_height(jet.pos.y - jet.agl + h),
            Toward::Place(p) => (ring.heading, ring.climb) = (at(p).heading(), at(p).elevation()),
            Toward::Heading(h) => ring.heading = h,
            Toward::Nothing | Toward::Lead => {}
        }
        Some(Intent::Ring(ring))
    }

    /// For somebody who is still learning: let go close to what was asked for, and that is what the jet
    /// settles on. `way` and `climb` are where it would settle by itself.
    pub fn settle(&self, jet: &JetFrame, way: f64, climb: f64) -> (f64, f64) {
        let Some(a) = self.asked.filter(|a| a.help != Help::None && self.easy) else { return (way, climb) };
        let to_height = |h: f64| ((h - jet.pos.y) / 400.0).clamp(-deg(10.0), deg(10.0));
        match a.want.toward {
            Toward::Height(h) if (h - jet.pos.y).abs() < 600.0 * FT => (way, to_height(h)),
            Toward::Ground(h) if jet.agl < 1_200.0 * FT => (way, to_height(jet.pos.y - jet.agl + h)),
            Toward::Heading(h) if wrap_pi(h - way).abs() < deg(15.0) => (h, climb),
            Toward::Place(p) if (p - jet.pos).angle_to(V3::from_heading(way, climb)) < deg(8.0) => {
                ((p - jet.pos).heading(), (p - jet.pos).elevation())
            }
            _ => (way, climb),
        }
    }

    /// What goes on the screen now.
    pub fn caption(&self, seen: &Seen) -> Caption {
        if self.hushed {
            return Caption::default();
        }
        if let Some((p, line)) = &self.prompt {
            let line = line.as_ref().map(|(l, _)| l.clone());
            let (control, label) = p.control.map_or((None, ""), |(m, l)| (Some(m), l));
            return Caption { line, control, label, ..Default::default() };
        }
        let after = self.asked.is_none() && self.asking.is_some();
        let line = self.aside.front().filter(|_| !after).or(self.asking.as_ref()).map(|(l, _)| l.clone());
        let Some(a) = self.asked.filter(|a| a.help != Help::None) else { return Caption { line, ..Default::default() } };
        let (control, label) = if self.easy { (movement(&a, seen), "") } else { by_hand::next(&self.asking_for, &a.want, seen).map_or((None, ""), |(m, l)| (Some(m), l)) };
        let pulse = approach(0.0, 1.0, (a.idle - 4.0).max(0.0) / 4.0);
        Caption { line, control, label, urge: if a.show.is_some() { 0.0 } else { pulse as f32 }, showing: a.show.is_some() }
    }
}

/// Whether the hands are doing something about it.
fn busy_with(skill: Skill, seen: &Seen) -> bool {
    match skill {
        Skill::Power => seen.power.abs() > 0.1,
        Skill::Look => seen.look.abs() > 0.1,
        Skill::LetGo | Skill::Hold => seen.free,
        _ => seen.lean.abs() > 0.12 || seen.pull.abs() > 0.12,
    }
}

fn done(a: &mut Asked, seen: &Seen, held: &Held, dt: f64) -> bool {
    let jet = seen.jet;
    let mut hold = |on: bool, seconds: f64| {
        a.so_far = if on { a.so_far + dt } else { 0.0 };
        a.so_far >= seconds
    };
    let level = jet.vel.elevation().abs() < deg(4.0);
    match (a.want.skill, a.want.toward) {
        (Skill::Lean, Toward::Lead) => {
            // Any honest turn toward whoever is being followed.
            let turned = wrap_pi(jet.vel.heading() - a.way);
            a.way = jet.vel.heading();
            let side = seen.lead.map_or(0.0, |l| wrap_pi((l.pos - jet.pos).heading() - jet.vel.heading()));
            if seen.lean * turned > 0.0 && (turned * side > 0.0 || side.abs() < deg(6.0)) {
                a.so_far += turned.abs();
            }
            a.so_far > deg(14.0)
        }
        (Skill::Lean, _) => held.turn.abs() > deg(15.0),
        (Skill::Roll, _) => bank(jet).abs() > deg(42.0),
        (Skill::Hold, _) => hold(seen.free && jet.rates.x.abs() < deg(8.0), 1.6),
        (Skill::Turn, _) => held.turn.abs() > deg(30.0),
        (Skill::Level, _) => hold(seen.free && bank(jet).abs() < deg(9.0), 0.8),
        (Skill::LetGo, _) => held.free > 1.5,
        (Skill::Climb, _) => held.climb > 1.0,
        (Skill::Height, Toward::Height(h)) => hold((jet.pos.y - h).abs() < 200.0 * FT && level, 2.5),
        (Skill::Height, _) => hold(level && seen.free, 6.0),
        (Skill::Look, _) => held.look > 0.4,
        // With a lever that stays it is part of a turn: power on, and round.
        (Skill::Power, Toward::Lead) => jet.throttle > 0.93 && held.turn.abs() > deg(25.0),
        (Skill::Power, _) => jet.cas > a.speed + 40.0 * KT && seen.power >= 0.0,
        (Skill::Point, Toward::Place(p)) => hold(jet.vel.angle_to(p - jet.pos) < deg(3.0), 2.0),
        (Skill::Point, _) => hold(seen.lead.is_none_or(|l| jet.vel.angle_to(l.pos - jet.pos) < deg(4.0)), 2.0),
        (Skill::Follow, _) => hold(seen.lead.is_none_or(|l| wrap_pi((l.pos - jet.pos).heading() - jet.vel.heading()).abs() < deg(8.0)), 1.5),
        (Skill::Low, _) => held.low > 12.0,
        (Skill::Compass, Toward::Heading(h)) => hold(wrap_pi(jet.vel.heading() - h).abs() < deg(10.0), 2.0),
        (Skill::Compass, _) => true,
    }
}

/// Radians, right positive.
fn bank(jet: &JetFrame) -> f64 {
    jet.att.heading_pitch_bank().2
}

/// Which way the hands should go, with easy flying.
fn movement(a: &Asked, seen: &Seen) -> Option<Move> {
    let jet = seen.jet;
    let going = seen.ring.unwrap_or(jet.vel);
    let across = |heading: f64| {
        let off = wrap_pi(heading - going.heading());
        if off.abs() < deg(3.0) { 0.0 } else { (off / deg(25.0)).clamp(-1.0, 1.0) as f32 }
    };
    let up = |h: f64| {
        let off = h - jet.pos.y;
        let climb = going.elevation();
        // Never against the arrow beside the number: while it is on its way there is nothing to do.
        if off.abs() > 60.0 {
            let sign = off.signum();
            if climb * sign > deg(4.0) { 0.0 } else { sign as f32 }
        } else if climb.abs() > deg(1.5) {
            -climb.signum() as f32
        } else {
            0.0
        }
    };
    let fly = |x: f32, y: f32| if x.abs() < 0.15 && y.abs() < 0.15 { None } else { Some(Move::Fly([x, y])) };
    match (a.want.skill, a.want.toward) {
        (Skill::Lean, _) => fly(seen.lead.map_or(1.0, |l| across((l.pos - jet.pos).heading())), 0.0),
        (Skill::LetGo, _) => Some(Move::LetGo),
        (Skill::Climb, _) => fly(0.0, 1.0),
        (_, Toward::Height(h)) => fly(0.0, up(h)),
        (Skill::Follow, _) => fly(seen.lead.map_or(0.0, |l| across((l.pos - jet.pos).heading())), 0.0),
        (_, Toward::Ground(h)) => fly(seen.lead.map_or(0.0, |l| across((l.pos - jet.pos).heading())), up(jet.pos.y - jet.agl + h)),
        (Skill::Look, _) => Some(Move::Look(1.0)),
        (Skill::Power, _) => Some(Move::Power(1.0)),
        (_, Toward::Place(p)) => {
            let to = p - jet.pos;
            let short = to.elevation() - going.elevation();
            fly(across(to.heading()), if short.abs() < deg(2.0) { 0.0 } else { (short / deg(8.0)).clamp(-1.0, 1.0) as f32 })
        }
        (_, Toward::Heading(h)) => fly(across(h), 0.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    fn jet() -> JetFrame {
        JetFrame { pos: v3(0.0, 900.0, 0.0), vel: v3(0.0, 0.0, 200.0), cas: 200.0, agl: 900.0, ..Default::default() }
    }
    fn seen(jet: &JetFrame) -> Seen<'_> {
        Seen { jet, lead: None, lean: 0.0, pull: 0.0, power: 0.0, free: true, look: 0.0, ring: None, caught: false, present: true }
    }
    fn wait(t: &mut Teacher, s: &Seen, seconds: f64) {
        (0..(seconds * 60.0) as u32).for_each(|_| t.watch(s, 1.0 / 60.0));
    }

    #[test]
    fn somebody_who_freezes_is_told_again_then_shown_then_left_in_peace() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.want(Want::new(Skill::Climb));
        wait(&mut t, &seen(&jet), 1.0);
        let first = t.caption(&seen(&jet));
        assert!(first.line.is_some() && first.control == Some(Move::Fly([0.0, 1.0])));
        wait(&mut t, &seen(&jet), PLAINER);
        assert_ne!(t.caption(&seen(&jet)).line, first.line);
        wait(&mut t, &seen(&jet), SHOWN - PLAINER + 1.0);
        assert!(t.showing() && matches!(t.hands(&seen(&jet), 200.0), Some(Intent::Ring(r)) if r.climb > 0.1));
        wait(&mut t, &seen(&jet), 80.0);
        assert_eq!(t.take_done(), Some((Skill::Climb, false)));
        assert!(!t.busy(), "nobody is held up");
    }

    #[test]
    fn with_nobody_there_it_goes_on_showing() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.want(Want::new(Skill::Climb));
        wait(&mut t, &Seen { present: false, ..seen(&jet) }, 300.0);
        assert!(t.busy() && t.take_done().is_none());
    }

    #[test]
    fn a_skill_shown_twice_is_not_asked_for_again() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.known.did(Skill::Climb);
        t.known.did(Skill::Climb);
        t.want(Want::new(Skill::Climb));
        wait(&mut t, &seen(&jet), 5.0);
        assert_eq!(t.caption(&seen(&jet)), Caption::default());
        assert!(!t.busy(), "a mission may speak");
        // Until it does not happen.
        wait(&mut t, &seen(&jet), 7.0);
        assert!(t.caption(&seen(&jet)).control.is_some());
    }

    #[test]
    fn a_pilot_hears_nothing_and_sees_everything() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.known.pilot = true;
        t.want(Want::new(Skill::Height).toward(Toward::Height(2_000.0)));
        for _ in 0..75 {
            wait(&mut t, &seen(&jet), 1.0);
            assert_eq!(t.caption(&seen(&jet)), Caption::default());
        }
        assert!(t.shows(Item::Ladder) && t.take_done().is_some());
    }

    #[test]
    fn an_instrument_shows_from_when_it_is_needed() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        assert!(!t.shows(Item::Height));
        t.want(Want::new(Skill::Height).toward(Toward::Height(1_219.2)));
        wait(&mut t, &seen(&jet), 0.1);
        assert!(t.shows(Item::Height) && !t.shows(Item::Speed) && t.lit(Item::Height).is_some());
        assert!(t.caption(&seen(&jet)).line.unwrap().text.contains("4,000"));
        wait(&mut t, &seen(&jet), 1.0);
        assert!(t.unsaved());
    }

    #[test]
    fn sawing_makes_the_stick_gentler_for_a_while() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.want(Want::new(Skill::Climb));
        for i in 0..200 {
            t.watch(&Seen { lean: if i / 20 % 2 == 0 { 1.0 } else { -1.0 }, ..seen(&jet) }, 1.0 / 60.0);
        }
        assert_eq!(t.gentle(), GENTLE);
        assert!(t.caption(&seen(&jet)).line.unwrap().text.to_lowercase().contains("half"));
        wait(&mut t, &seen(&jet), GENTLE_FOR + 1.0);
        assert_eq!(t.gentle(), 1.0);
    }

    #[test]
    fn nothing_is_said_over_somebody_else() {
        let (mut t, jet) = (Teacher { easy: true, ..Default::default() }, jet());
        t.want(Want::new(Skill::Climb));
        t.hush(true);
        wait(&mut t, &seen(&jet), 3.0);
        assert_eq!(t.caption(&seen(&jet)), Caption::default());
        t.hush(false);
        wait(&mut t, &seen(&jet), 0.5);
        assert!(t.caption(&seen(&jet)).line.is_some());
    }
}
