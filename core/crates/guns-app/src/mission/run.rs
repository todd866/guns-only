//! One mission going on: what every kind has in common, and which rules it goes by.

use crate::career::{Career, Kept};
use crate::flight::{Flight, Intent};
use crate::land::Land;
use crate::mission::camera_work::Snap;
use crate::mission::list::{Ask, Mission, Task};
use crate::mission::duel::Duel;
use crate::mission::flypast::Flypast;
use crate::mission::lead::Lead;
use crate::mission::low::Low;
use crate::mission::photographs::Photographs;
use crate::mission::push::Push;
use crate::mission::closed::Closed;
use crate::mission::ride::Ride;
use crate::mission::trail::Trail;
use crate::mission::rejoin::Rejoin;
use crate::mission::speech::Speech;
use crate::mission::words::Line;
use guns_core::{Frame, JetFrame, V3};
use guns_render::land::Visitor;
use guns_render::{Camera, Light, TrailPoint};
use std::ops::{Deref, DerefMut};

/// Something that happened, for sound, rumble and the pages between flights to pick up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A pass has begun: which, from 0.
    Pass(usize),
    Said(Line),
    /// Heard from the hill, not from the jet.
    Shutter,
    SheepStartled,
    Crashed,
    /// A photograph is ready to look at, and its score.
    Photo(f64),
    /// 0 none .. 4 the hard one.
    Medal(usize),
    NewBest,
    /// On the open radio, somebody breathes in.
    Breath,
    /// Everybody goes.
    Everyone,
    /// They are over the crowd, and the view is from there.
    Overhead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Fly,
    /// The pass again, through the photographer's lens.
    Film,
    Print,
    /// It is over.
    Done,
}

/// What happened, plainly.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub mission: &'static str,
    /// Out of a hundred.
    pub score: f64,
    /// 0 none .. 4 the hard one.
    pub medal: usize,
    pub new_best: bool,
    /// Score of the photograph of each pass.
    pub photos: Vec<f64>,
    /// Seconds late at a place where there was a time to be, or early if less than nothing.
    pub late: Option<f64>,
    pub crashes: u32,
    /// Lowest the jet flew, metres above the treetops.
    pub lowest: f64,
    /// Nearest it came to whoever was watching, metres.
    pub nearest: f64,
    /// Things worth mentioning, as single words: `printed`, `belly`, `sheep`, `gear`; `alone`, `told`, `moved`,
    /// `led`; `saved`, `town`, `hay`, and `low`, `as-told` or `right` for the height he kept;
    /// `right-tent`, `wrong-tent` or `missed`, and `letter`; `well` and `lost` for a wing man; `joined`, `went-past`,
    /// `saved-it`, `under` or `in-front` for a rejoin, and `turned-away`.
    pub notes: Vec<&'static str>,
}

impl Record {
    pub fn note(&mut self, what: &'static str) {
        if !self.notes.contains(&what) {
            self.notes.push(what);
        }
    }
}

/// How long a title stands over the beginning.
pub const TITLE: f64 = 3.2;

/// What every mission has.
pub struct Base {
    pub mission: &'static Mission,
    pub stage: Stage,
    /// Seconds in this stage.
    pub age: f64,
    pub speech: Speech,
    /// Flown with the remote throughout.
    pub remote: bool,
    pub record: Record,
    /// Nothing has gone wrong yet, and this is not a second try.
    pub(super) first_go: bool,
    pub(super) cues: Vec<Cue>,
    /// Toward it.
    pub(super) sun: V3,
    /// The hay is not in rows any more.
    pub(super) blown: bool,
    /// What the story has decided by now, as words that lines in words.txt may ask for: `read` or `signed`.
    pub facts: Vec<&'static str>,
}

impl Base {
    pub(super) fn to(&mut self, stage: Stage) {
        (self.stage, self.age) = (stage, 0.0);
    }
}

#[allow(clippy::large_enum_variant)] // there is only ever one
enum Rules {
    Photographs(Photographs),
    Push(Box<Push>),
    Low(Box<Low>),
    Flypast(Box<Flypast>),
    Lead(Box<Lead>),
    Ride(Box<Ride>),
    Trail(Box<Trail>),
    Rejoin(Box<Rejoin>),
    Closed(Box<Closed>),
    Duel(Box<Duel>),
}

pub struct Run {
    base: Base,
    rules: Rules,
}

impl Deref for Run {
    type Target = Base;
    fn deref(&self) -> &Base {
        &self.base
    }
}
impl DerefMut for Run {
    fn deref_mut(&mut self) -> &mut Base {
        &mut self.base
    }
}

impl Run {
    pub fn new(mission: &'static Mission, land: &dyn Land, light: Light, career: &mut Career) -> Run {
        let rules = match mission.task {
            Task::Photographs(spotter) => Rules::Photographs(Photographs::new(spotter, land)),
            Task::Push(meeting) => Rules::Push(Box::new(Push::new(meeting, land))),
            Task::Low(route) => Rules::Low(Box::new(Low::new(route, land))),
            Task::Flypast(show) => Rules::Flypast(Box::new(Flypast::new(show, land))),
            Task::Lead(hold) => Rules::Lead(Box::new(Lead::new(hold, land))),
            Task::Trail(rules) => Rules::Trail(Box::new(Trail::new(rules, mission))),
            Task::Ride(figure) => Rules::Ride(Box::new(Ride::new(figure, mission.start))),
            Task::Rejoin => Rules::Rejoin(Box::default()),
            Task::Closed => Rules::Closed(Box::new(Closed::new(mission))),
            Task::Duel(setup) => Rules::Duel(Box::new(Duel::new(setup, mission, career))),
        };
        let base = Base {
            mission,
            stage: Stage::Fly,
            age: 0.0,
            speech: Speech::default(),
            remote: true,
            record: blank(mission),
            first_go: true,
            cues: Vec::new(),
            sun: light.sun,
            blown: false,
            facts: vec!["signed"],
        };
        let mut run = Run { base, rules };
        if let Rules::Photographs(p) = &mut run.rules {
            p.begin_pass(&mut run.base);
            run.base.speech.say(career.words.say("brief", &[]));
        }
        run
    }

    pub fn photographs(&self) -> Option<&Photographs> {
        match &self.rules {
            Rules::Photographs(p) => Some(p),
            Rules::Low(l) => Some(&l.photographs),
            _ => None,
        }
    }
    pub fn flypast(&self) -> Option<&Flypast> {
        if let Rules::Flypast(f) = &self.rules { Some(f) } else { None }
    }
    pub fn lead(&self) -> Option<&Lead> {
        if let Rules::Lead(l) = &self.rules { Some(l) } else { None }
    }
    pub fn trail(&self) -> Option<&Trail> {
        if let Rules::Trail(t) = &self.rules { Some(t) } else { None }
    }
    /// The player presses to talk.
    pub fn talk(&mut self) {
        match &mut self.rules {
            Rules::Trail(t) => t.talk(),
            Rules::Closed(c) => c.talk(),
            _ => {}
        }
    }
    /// The player has something to say, and a press is how he says it.
    pub fn talks(&self) -> bool {
        self.trail().is_some() || self.closed().is_some_and(|c| c.is_due())
    }
    pub fn closed(&self) -> Option<&Closed> {
        if let Rules::Closed(c) = &self.rules { Some(c) } else { None }
    }
    pub fn duel(&self) -> Option<&Duel> {
        if let Rules::Duel(d) = &self.rules { Some(d) } else { None }
    }
    /// The player gives up this landing.
    pub fn go_around(&mut self) {
        if let Rules::Closed(c) = &mut self.rules {
            c.go_around();
        }
    }
    /// How many times faster than life it goes by just now. The screen says so.
    pub fn hurry(&self) -> u32 {
        self.closed().map_or(1, |c| c.hurry())
    }
    pub fn ride(&self) -> Option<&Ride> {
        if let Rules::Ride(r) = &self.rules { Some(r) } else { None }
    }
    pub fn rejoin(&self) -> Option<&Rejoin> {
        if let Rules::Rejoin(r) = &self.rules { Some(r) } else { None }
    }
    pub fn rejoin_mut(&mut self) -> Option<&mut Rejoin> {
        if let Rules::Rejoin(r) = &mut self.rules { Some(r) } else { None }
    }
    pub fn low(&self) -> Option<&Low> {
        if let Rules::Low(l) = &self.rules { Some(l) } else { None }
    }
    pub fn push(&self) -> Option<&Push> {
        if let Rules::Push(p) = &self.rules { Some(p) } else { None }
    }

    /// The jet has been put where the mission begins: bring everybody else.
    pub fn begin(&mut self, flight: &mut Flight) {
        self.base.blown = false;
        match &mut self.rules {
            Rules::Photographs(_) => {}
            Rules::Push(p) => p.begin(&mut self.base, flight),
            Rules::Low(l) => l.begin(&mut self.base, flight),
            Rules::Flypast(f) => f.begin(&mut self.base, flight),
            Rules::Lead(l) => l.begin(&mut self.base, flight),
            Rules::Ride(r) => r.begin(&mut self.base, flight),
            Rules::Trail(t) => t.begin(&mut self.base, flight),
            Rules::Rejoin(r) => r.begin(&mut self.base, flight),
            Rules::Closed(c) => c.begin(&mut self.base, flight),
            Rules::Duel(d) => d.begin(flight),
        }
    }

    /// The ground is not quite where it was: a finer map of it has come.
    pub fn stand(&mut self, land: &dyn Land) {
        match &mut self.rules {
            Rules::Photographs(p) => p.stand(land),
            Rules::Push(p) => p.stand(land),
            Rules::Low(l) => l.photographs.stand(land),
            Rules::Flypast(f) => f.stand(land),
            Rules::Lead(l) => l.stand(land),
            Rules::Ride(_) | Rules::Trail(_) => {}
            Rules::Rejoin(_) | Rules::Closed(_) | Rules::Duel(_) => {}
        }
    }

    /// Fly this part again.
    pub fn again(&mut self) {
        self.base.first_go = false;
        self.base.speech.hush();
        match &mut self.rules {
            Rules::Photographs(p) => p.again(&mut self.base),
            Rules::Low(l) => l.photographs.again(&mut self.base),
            Rules::Trail(t) => {
                t.again();
                self.base.to(Stage::Fly);
            }
            Rules::Closed(c) => {
                c.again();
                self.base.to(Stage::Fly);
            }
            _ => self.base.to(Stage::Fly),
        }
    }

    /// What comes after this photograph, or the end of it.
    pub fn next(&mut self, career: &mut Career) {
        self.base.speech.hush();
        match &mut self.rules {
            Rules::Photographs(p) => p.next(&mut self.base, career),
            Rules::Low(l) => l.photographs.next(&mut self.base, career),
            _ => {}
        }
    }

    /// The whole mission again.
    pub fn restart(&mut self) {
        let remote = std::mem::replace(&mut self.base.remote, true);
        self.base.record = blank(self.base.mission);
        self.base.speech.hush();
        match &mut self.rules {
            Rules::Photographs(p) => p.restart(&mut self.base),
            Rules::Low(l) => l.photographs.restart(&mut self.base),
            Rules::Flypast(f) => {
                f.another_take();
                self.base.to(Stage::Fly);
            }
            Rules::Rejoin(r) => {
                r.another(remote);
                self.base.to(Stage::Fly);
            }
            _ => self.base.to(Stage::Fly),
        }
    }

    /// A departure in trail again, from the runway or from just before his leader turns.
    pub fn restart_from(&mut self, from: crate::mission::trail::From) {
        self.restart();
        if let Rules::Trail(t) = &mut self.rules {
            t.from = from;
        }
    }

    pub fn crashed(&mut self, career: &mut Career) {
        self.base.record.crashes += 1;
        career.mistake("crashed");
        self.base.speech.cut_in(career.words.say("crash", &[]));
        self.base.cues.push(Cue::Crashed);
    }

    /// Back to the start after a crash, with the crash still being talked about.
    pub fn retry(&mut self) {
        let talking = std::mem::take(&mut self.base.speech);
        self.again();
        self.base.speech = talking;
    }

    /// One tick of flying, after the flight has moved.
    pub fn step(&mut self, flight: &mut Flight, frame: &Frame, land: &dyn Land) {
        match &mut self.rules {
            Rules::Photographs(p) => p.step(&mut self.base, frame, land),
            Rules::Push(p) => p.step(&mut self.base, flight, frame),
            Rules::Low(l) => l.step(&mut self.base, frame, land),
            Rules::Flypast(f) => f.step(&mut self.base, flight, frame),
            Rules::Lead(l) => l.step(&mut self.base, flight, frame),
            Rules::Ride(r) => r.step(&mut self.base, flight, frame),
            Rules::Trail(t) => t.step(&mut self.base, flight, frame),
            Rules::Rejoin(r) => r.step(&mut self.base, flight, frame),
            Rules::Closed(c) => c.step(&mut self.base, flight, frame),
            Rules::Duel(d) => d.step(&mut self.base, flight, frame, land),
        }
    }

    /// Once a picture: talk, and move on whatever does not move with the flight.
    pub fn pass_time(&mut self, dt: f64, frame: &Frame, career: &mut Career) {
        self.base.age += dt;
        self.base.speech.pass_time(dt);
        for line in self.base.speech.take_begun() {
            self.base.cues.push(Cue::Said(line));
        }
        match &mut self.rules {
            Rules::Photographs(p) => p.pass_time(&mut self.base, dt, frame, career),
            Rules::Push(p) => p.pass_time(&mut self.base, dt, frame, career),
            Rules::Low(l) => l.pass_time(&mut self.base, dt, frame, career),
            Rules::Flypast(f) => f.pass_time(&mut self.base, frame, career),
            Rules::Lead(l) => l.pass_time(&mut self.base, frame, career),
            Rules::Ride(r) => r.pass_time(&mut self.base, frame, career),
            Rules::Trail(t) => t.pass_time(&mut self.base, career),
            Rules::Rejoin(r) => r.pass_time(&mut self.base, career),
            Rules::Closed(c) => c.pass_time(&mut self.base, career),
            Rules::Duel(d) => d.pass_time(&mut self.base, frame, career),
        }
    }

    /// What the player's hands mean here, or somebody else's in place of them.
    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, dt: f64) -> Intent {
        match &mut self.rules {
            Rules::Photographs(_) | Rules::Low(_) => intent,
            Rules::Push(p) => p.hands(intent, helped, flight, dt),
            Rules::Flypast(f) => f.hands(intent, helped, flight, self.base.mission.start.height, dt),
            Rules::Lead(l) => l.hands(intent, helped, flight, self.base.mission.start.height, dt),
            Rules::Ride(r) => r.hands(intent, helped, flight),
            Rules::Trail(t) => t.hands(intent, flight),
            Rules::Rejoin(r) => r.hands(intent, helped, flight, dt),
            Rules::Closed(c) => c.hands(intent, helped, flight, dt),
            Rules::Duel(d) => d.hands(intent, helped, flight, dt),
        }
    }

    /// The flight goes on behind the results.
    pub fn is_live(&self) -> bool {
        matches!(self.rules, Rules::Push(_) | Rules::Flypast(_) | Rules::Lead(_) | Rules::Ride(_) | Rules::Trail(_) | Rules::Rejoin(_) | Rules::Closed(_) | Rules::Duel(_))
    }
    /// The player has nothing to do for a moment but look.
    pub fn is_watching(&self) -> bool {
        self.push().is_some_and(|p| p.is_moment()) || self.flypast().is_some_and(|f| f.is_watched())
    }
    /// The jet is somewhere else than it was a moment ago, once.
    pub fn take_jump(&mut self) -> bool {
        if let Rules::Push(p) = &mut self.rules { p.take_jump() } else { false }
    }
    /// Something is about to be moved that nobody should see moving.
    pub fn is_veiled(&self) -> bool {
        self.push().is_some_and(|p| p.is_veiled())
    }
    /// Shaking of the whole aircraft that has nothing to do with how it flies, 0..1.
    pub fn rumble(&self) -> f32 {
        self.push().map_or(0.0, |p| p.rumble()) + self.flypast().map_or(0.0, |f| f.rumble())
    }

    /// There is something to look at straight ahead, and nobody looks into his turns: the photographer, the fair, or a leader.
    pub fn looks_ahead(&self, jet: &JetFrame) -> bool {
        match &self.rules {
            Rules::Photographs(_) | Rules::Lead(_) | Rules::Rejoin(_) => true,
            Rules::Flypast(f) => f.is_near(jet),
            _ => false,
        }
    }

    /// The view from behind the jet, where a mission needs more of the ground in it.
    pub fn chase(&self, jet: &JetFrame, usual: Camera) -> Camera {
        match &self.rules {
            Rules::Low(l) => l.camera(jet, usual),
            Rules::Flypast(f) => f.chase(jet, usual),
            Rules::Lead(l) => l.chase(jet, usual),
            _ => usual,
        }
    }

    /// A picture of a moment that deserves its own.
    pub fn camera(&self, jet: &JetFrame, usual: Camera) -> Camera {
        match &self.rules {
            Rules::Push(p) => p.camera(jet, usual),
            Rules::Flypast(f) => f.camera(jet, usual),
            _ => usual,
        }
    }

    /// Trails of those who fly high enough to leave them.
    pub fn trails(&self) -> impl Iterator<Item = TrailPoint> {
        self.push().into_iter().flat_map(|p| p.trails())
    }

    /// Where a camera on the ground is, if there is one.
    pub fn eye(&self) -> Option<V3> {
        self.photographs().map(|p| p.eye())
    }
    /// The photographer has asked him to look at her, and he is about to go by.
    pub fn wants_a_look(&self, jet: &JetFrame) -> bool {
        self.photographs().is_some_and(|p| p.calling() == Some(Ask::Look) && (-0.5..2.0).contains(&p.meeting(jet).0))
    }
    /// Where the view will be from in a while, on a mission that has no photographer.
    pub fn next_stand(&self) -> Option<V3> {
        self.flypast().map(|f| f.stand_at(crate::mission::flypast::Over::Right, V3::from_heading(guns_core::units::deg(self.base.mission.start.heading), 0.0)))
    }
    /// What to look at now, instead of the jet from behind it.
    pub fn snap(&self) -> Option<Snap> {
        self.photographs().and_then(|p| p.snap(self.base.stage, self.base.age))
    }
    /// Skip the film.
    pub fn skip(&mut self) {
        if self.base.stage == Stage::Film {
            self.base.to(Stage::Print);
        }
    }
    /// Write something under the new photograph and put it away. Does nothing the second time.
    pub fn caption(&mut self, career: &mut Career) {
        match &mut self.rules {
            Rules::Photographs(p) => p.caption(&mut self.base, career),
            Rules::Low(l) => l.photographs.caption(&mut self.base, career),
            _ => {}
        }
    }
    /// Somebody wants this one, whatever she thought of it.
    pub fn treasure(&self, career: &mut Career) {
        if let (Some(photo), Some(snap)) = (self.photographs().and_then(|p| p.photo(self.base.stage)), self.snap()) {
            career.keep(Kept { mission: self.base.mission.id.into(), score: photo.score, mark: career.words.mark_of(photo.caption), snap });
        }
    }
    /// Look at another picture of the same burst.
    pub fn leaf(&mut self, by: i32) {
        match &mut self.rules {
            Rules::Photographs(p) if self.base.stage == Stage::Print => p.leaf(by),
            Rules::Low(l) if self.base.stage == Stage::Print => l.photographs.leaf(by),
            _ => {}
        }
    }

    /// Who and what should stand on the ground now.
    pub fn company(&self) -> &'static [Visitor] {
        if self.base.blown { self.base.mission.after } else { self.base.mission.company }
    }
    /// A jet has been over the hay.
    pub fn blow_hay(&mut self) {
        self.base.blown = !self.base.mission.after.is_empty();
        self.base.record.note("hay");
    }

    pub fn is_first_go(&self) -> bool {
        self.base.first_go
    }
    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.base.cues)
    }
}

fn blank(mission: &'static Mission) -> Record {
    Record { mission: mission.id, lowest: f64::MAX, nearest: f64::MAX, ..Default::default() }
}
