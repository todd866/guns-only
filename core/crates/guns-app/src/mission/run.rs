//! One mission going on: passes flown, pictures taken, and what was made of them.

use crate::career::{Career, Kept, Person};
use crate::land::Land;
use crate::mission::camera_work::{Photographer, Snap};
use crate::mission::judge::{self, FAIR, GOOD, Sight};
use crate::mission::list::{Ask, Mission, Spotter, Task};
use crate::mission::speech::Speech;
use crate::mission::words::Line;
use guns_core::math::lerp;
use guns_core::{Frame, JetFrame, V3, v3};
use guns_render::Light;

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Fly,
    /// The pass again, through the photographer's lens.
    Film,
    Print,
    /// All the passes are flown.
    Done,
}

/// One photograph and what was made of it.
#[derive(Clone, Debug)]
pub struct Photo {
    pub snap: Snap,
    pub sight: Sight,
    pub score: f64,
    pub facts: Vec<&'static str>,
    pub caption: Line,
    /// It has what was asked for.
    pub asked: bool,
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
    pub crashes: u32,
    /// Lowest the jet flew, metres above the treetops.
    pub lowest: f64,
    /// Nearest it came to whoever was watching, metres.
    pub nearest: f64,
    /// Things worth mentioning, as single words: `printed`, `belly`, `sheep`, `gear`.
    pub notes: Vec<&'static str>,
}

/// Seconds of a pass shown again before the picture.
const FILM: f64 = 2.2;
/// A pass that has not come by this time is not coming.
const PATIENCE: f64 = 80.0;
const LOST: f64 = 8_500.0;
/// Seconds before she needs the picture that she says so.
const CALL: f64 = 2.7;
/// Extra weight, when choosing a picture, for one that shows what she asked for.
const WISH: f64 = 14.0;
/// How long a title stands over the first pass.
pub const TITLE: f64 = 3.2;

pub struct Run {
    pub mission: &'static Mission,
    spotter: Spotter,
    pub stage: Stage,
    pub pass: usize,
    /// Seconds in this stage.
    pub age: f64,
    person: Photographer,
    /// Best of each pass so far.
    pub photos: Vec<Photo>,
    /// Pictures of the latest pass, in order, and the one being looked at.
    burst: Vec<Snap>,
    shown: usize,
    pub speech: Speech,
    /// Flown with the remote throughout.
    pub remote: bool,
    pub record: Record,
    /// Toward it.
    sun: V3,
    told: Told,
    clicks: usize,
    /// Seconds since the last of them.
    clicked: f64,
    /// Nothing has gone wrong yet, and this is not a second try.
    first_go: bool,
    cues: Vec<Cue>,
}

/// What has been said this pass, so that it is said once.
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    ask: bool,
    low: bool,
    call: bool,
    lost: bool,
    startled: bool,
}

impl Run {
    pub fn new(mission: &'static Mission, land: &dyn Land, light: Light, career: &mut Career) -> Run {
        let Task::Photographs(spotter) = mission.task;
        let up = |[east, north]: [f64; 2], above: f64| v3(east, land.height(east, north) + above, north);
        let mut run = Run {
            mission,
            spotter,
            stage: Stage::Fly,
            pass: 0,
            age: 0.0,
            person: Photographer::new(up(spotter.at, spotter.eye), up(spotter.other, 0.75)),
            photos: Vec::new(),
            burst: Vec::new(),
            shown: 0,
            speech: Speech::default(),
            remote: true,
            record: blank(mission),
            sun: light.sun,
            told: Told::default(),
            clicks: 0,
            clicked: 1.0,
            first_go: true,
            cues: Vec::new(),
        };
        run.begin_pass();
        run.speech.say(career.words.say("brief", &[]));
        run
    }

    pub fn eye(&self) -> V3 {
        self.person.eye
    }

    /// What she asked for this time.
    pub fn ask(&self) -> Ask {
        self.spotter.asks[self.pass.min(self.spotter.asks.len() - 1)]
    }
    pub fn passes(&self) -> usize {
        self.spotter.asks.len()
    }

    fn begin_pass(&mut self) {
        self.person.begin();
        (self.stage, self.age, self.told, self.clicks) = (Stage::Fly, 0.0, Told::default(), 0);
        self.burst.clear();
        self.cues.push(Cue::Pass(self.pass));
    }

    /// Fly this pass again.
    pub fn again(&mut self) {
        self.photos.truncate(self.pass);
        self.first_go = false;
        self.speech.hush();
        self.begin_pass();
        // They have heard it all; only what to do is worth saying again.
        self.told.ask = true;
    }

    /// The next pass, or the end of it.
    pub fn next(&mut self, career: &mut Career) {
        self.speech.hush();
        if self.pass + 1 < self.passes() {
            self.pass += 1;
            self.begin_pass();
        } else {
            self.finish(career);
        }
    }

    /// The whole mission again.
    pub fn restart(&mut self) {
        self.photos.clear();
        self.pass = 0;
        self.remote = true;
        self.record = blank(self.mission);
        self.speech.hush();
        self.begin_pass();
    }

    pub fn crashed(&mut self, career: &mut Career) {
        self.record.crashes += 1;
        career.mistake("crashed");
        self.speech.cut_in(career.words.say("crash", &[]));
        self.cues.push(Cue::Crashed);
    }

    /// Back to the start of the pass after a crash, with the crash still being talked about.
    pub fn retry(&mut self) {
        let talking = std::mem::take(&mut self.speech);
        self.again();
        self.speech = talking;
    }

    /// One tick of flying.
    pub fn step(&mut self, frame: &Frame, land: &dyn Land) {
        if self.stage != Stage::Fly || !frame.player.alive {
            return;
        }
        let jet = &frame.player;
        self.record.lowest = self.record.lowest.min(jet.agl);
        self.person.step(jet, frame.time, land);
        self.record.nearest = self.record.nearest.min(self.person.nearest);
        if !self.told.startled && self.person.nearest < 420.0 && self.away(jet) > self.person.nearest + 20.0 {
            self.told.startled = true;
            self.cues.push(Cue::SheepStartled);
        }
        if frame.time > PATIENCE || self.away(jet) > LOST || self.person.has_been() {
            self.develop(jet, frame.time, land);
        }
    }

    fn away(&self, jet: &JetFrame) -> f64 {
        (jet.pos - self.person.eye).length()
    }

    /// Seconds until the jet passes her, if it goes on as it is, and how near.
    pub fn meeting(&self, jet: &JetFrame) -> (f64, f64) {
        let to = self.person.eye - jet.pos;
        let t = to.dot(jet.vel) / jet.vel.length_sq().max(1.0);
        (t, (to - jet.vel * t).length())
    }

    pub fn is_first_go(&self) -> bool {
        self.first_go
    }
    /// She is saying what to do this moment.
    pub fn calling(&self) -> Option<Ask> {
        (self.stage == Stage::Fly && self.told.call).then(|| self.ask())
    }
    /// Pictures taken so far in the film, and how much the mirror hides now, 0..1.
    pub fn clicked(&self) -> usize {
        self.clicks
    }
    pub fn blink(&self) -> f32 {
        (1.0 - self.clicked / 0.035).clamp(0.0, 1.0) as f32
    }

    /// Once a picture: talk, and move the film on.
    pub fn pass_time(&mut self, dt: f64, frame: &Frame, career: &mut Career) {
        self.age += dt;
        self.clicked += dt;
        self.speech.pass_time(dt);
        for line in self.speech.take_begun() {
            self.cues.push(Cue::Said(line));
        }
        match self.stage {
            Stage::Fly if frame.player.alive => self.guide(&frame.player, career),
            Stage::Film => {
                let (from, to) = (self.film_time(0.0), self.film_time(self.age));
                let gone = self.burst.iter().filter(|s| s.time > from && s.time <= to).count();
                if gone > self.clicks {
                    (self.clicks, self.clicked) = (gone, 0.0);
                    self.cues.push(Cue::Shutter);
                }
                if self.age >= FILM {
                    self.to(Stage::Print);
                }
            }
            _ => {}
        }
    }

    /// One thing at a time, from somebody with a voice.
    fn guide(&mut self, jet: &JetFrame, career: &mut Career) {
        let (soon, _) = self.meeting(jet);
        let word = self.ask().word();
        if !self.told.ask && self.age > 0.4 {
            self.told.ask = true;
            if self.pass == 0 {
                self.speech.say(career.words.say("arrive", &[]));
            }
            self.speech.say(career.words.say(&format!("ask.{word}"), &[]));
        }
        if !self.told.call && (0.0..CALL).contains(&soon) && self.away(jet) < 1_300.0 {
            self.told.call = true;
            self.speech.cut_in(career.words.say(&format!("do.{word}"), &[]));
        }
        let above = jet.pos.y > self.person.eye.y + 60.0;
        if !self.told.low && (CALL + 1.5..9.0).contains(&soon) && (above || self.pass == 0 && self.speech.is_quiet()) {
            self.told.low = true;
            self.speech.cut_in(career.words.say(if above { "do.higher" } else { "do.low" }, &[]));
        }
        if !self.told.lost && self.age > 12.0 && self.person.nearest > 2_500.0 && soon < 0.0 {
            self.told.lost = true;
            self.speech.cut_in(career.words.say("do.back", &[]));
        }
    }

    /// Look through what was taken and choose.
    fn develop(&mut self, jet: &JetFrame, time: f64, land: &dyn Land) {
        self.burst = self.person.tape.iter().filter(|s| s.taken).copied().collect();
        let ask = self.ask();
        let judged = |s: &Snap| judge::look_at(s, self.person.eye, self.sun, land);
        let worth = |s: &Snap| {
            let sight = judged(s);
            sight.score() + if has(ask, &sight) && sight.whole > 0.9 { WISH } else { 0.0 }
        };
        let best = (0..self.burst.len()).map(|i| (i, worth(&self.burst[i]))).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|b| b.1 > 0.0);
        match best {
            Some((i, _)) => self.shown = i,
            None => (self.burst, self.shown) = (vec![self.person.instead(jet, time)], 0),
        }
        let snap = self.burst[self.shown];
        let sight = judged(&snap);
        let score = sight.score();
        self.photos.truncate(self.pass);
        self.photos.push(Photo { snap, sight, score, facts: sight.facts(score), caption: Line { who: "DOT", text: "" }, asked: has(ask, &sight) });
        self.speech.hush();
        self.to(if best.is_some() { Stage::Film } else { Stage::Print });
        self.cues.push(Cue::Photo(score));
    }

    fn to(&mut self, stage: Stage) {
        (self.stage, self.age) = (stage, 0.0);
    }

    /// Skip the film.
    pub fn skip(&mut self) {
        if self.stage == Stage::Film {
            self.to(Stage::Print);
        }
    }

    /// Write something under the new photograph and put it away. Does nothing the second time.
    pub fn caption(&mut self, career: &mut Career) {
        let again = self.pass > 0 && self.photos.get(self.pass - 1).is_some_and(|p| p.score < FAIR);
        let word = self.ask().word();
        let Some(photo) = self.photos.get_mut(self.pass).filter(|p| p.caption.text.is_empty()) else { return };
        for (fact, is) in [("again", again), ("asked", photo.asked), ("pending", !career.is_named())] {
            if is {
                photo.facts.push(fact);
            }
        }
        // A fair picture of the wrong thing gets the remark. A bad one has worse to answer for.
        let missed = !photo.asked && (FAIR..GOOD).contains(&photo.score);
        let moment = if missed { format!("missed.{word}") } else { "photo".into() };
        let Some(line) = career.words.say(&moment, &photo.facts) else { return };
        photo.caption = line;
        let notes = [("printed", line.text == "Printed it."), ("belly", photo.facts.contains(&"belly")), ("sheep", photo.facts.contains(&"none")), ("gear", photo.sight.gear)];
        for (note, is) in notes {
            if is && !self.record.notes.contains(&note) {
                self.record.notes.push(note);
            }
        }
        if photo.sight.gear {
            career.mistake("gear");
        }
        if photo.score >= FAIR {
            career.keep(Kept { mission: self.mission.id.into(), score: photo.score, mark: career.words.mark_of(line), snap: photo.snap });
        }
    }

    fn finish(&mut self, career: &mut Career) {
        let r = &mut self.record;
        r.photos = self.photos.iter().map(|p| p.score).collect();
        r.score = r.photos.iter().sum::<f64>() / self.spotter.asks.len() as f64;
        let hands = usize::from(self.remote);
        r.medal = self.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(self.mission.id, hands, r.score);
        career.think(Person::Dot, r.medal as i32 - 1);
        self.speech.say(career.words.say("done", &[["", "bronze", "silver", "gold", "top"][r.medal]]));
        self.cues.push(Cue::Medal(r.medal));
        if r.new_best {
            self.cues.push(Cue::NewBest);
        }
        self.to(Stage::Done);
    }

    /// The photograph of this pass, or at the end the best of all.
    pub fn photo(&self) -> Option<&Photo> {
        match self.stage {
            Stage::Fly => None,
            Stage::Done => self.photos.iter().max_by(|a, b| a.score.total_cmp(&b.score)),
            _ => self.photos.get(self.pass),
        }
    }

    /// Somebody wants this one, whatever she thought of it.
    pub fn treasure(&self, career: &mut Career) {
        if let (Some(photo), Some(snap)) = (self.photo(), self.snap()) {
            career.keep(Kept { mission: self.mission.id.into(), score: photo.score, mark: career.words.mark_of(photo.caption), snap });
        }
    }

    /// Look at another picture of the same burst. The one chosen first keeps its words.
    pub fn leaf(&mut self, by: i32) {
        if self.stage == Stage::Print {
            self.shown = self.shown.saturating_add_signed(by as isize).min(self.burst.len().saturating_sub(1));
        }
    }

    /// What to look at now, instead of the jet from behind it.
    pub fn snap(&self) -> Option<Snap> {
        match self.stage {
            Stage::Fly => None,
            Stage::Film => self.film(self.film_time(self.age)),
            Stage::Print => self.burst.get(self.shown).copied(),
            Stage::Done => self.photo().map(|p| p.snap),
        }
    }
    /// Which picture of the burst is shown, from 1, and how many there are.
    pub fn leafed(&self) -> (usize, usize) {
        (self.shown + 1, self.burst.len())
    }

    fn film_time(&self, age: f64) -> f64 {
        self.photo().map_or(0.0, |p| p.snap.time) - FILM + age.min(FILM)
    }

    fn film(&self, time: f64) -> Option<Snap> {
        let tape = &self.person.tape;
        let after = tape.partition_point(|s| s.time < time).clamp(1, tape.len().max(2) - 1);
        let (a, b) = (tape.get(after - 1)?, tape.get(after)?);
        let t = ((time - a.time) / (b.time - a.time).max(1e-6)).clamp(0.0, 1.0);
        let jet = JetFrame { pos: a.jet.pos.lerp(b.jet.pos, t), vel: a.jet.vel.lerp(b.jet.vel, t), att: a.jet.att.nlerp(b.jet.att, t), ..b.jet };
        Some(Snap { jet, time, aim: a.aim.lerp(b.aim, t).unit(), fov: lerp(a.fov, b.fov, t), ..*b })
    }

    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }
}

fn blank(mission: &'static Mission) -> Record {
    Record { mission: mission.id, lowest: f64::MAX, nearest: f64::MAX, ..Default::default() }
}

fn has(ask: Ask, s: &Sight) -> bool {
    match ask {
        Ask::Top => s.top >= 0.40,
        Ask::Burner => s.burner,
        Ask::Look => s.look,
    }
}
