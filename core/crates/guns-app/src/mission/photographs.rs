//! The rules of a photograph mission: so many passes in front of somebody with a camera, and what was made
//! of each.

use crate::career::{Career, Kept, Person};
use crate::land::Land;
use crate::mission::camera_work::{Photographer, Snap};
use crate::mission::judge::{self, FAIR, GOOD, Sight};
use crate::mission::list::{Ask, Spotter};
use crate::mission::run::{Base, Cue, Stage};
use crate::mission::words::Line;
use guns_core::math::lerp;
use guns_core::{Frame, JetFrame, V3, v3};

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

/// Seconds of a pass shown again before the picture.
const FILM: f64 = 2.2;
/// A pass that has not come by this time is not coming.
const PATIENCE: f64 = 80.0;
const LOST: f64 = 8_500.0;
/// Seconds before she needs the picture that she says so.
const CALL: f64 = 2.7;
/// Extra weight, when choosing a picture, for one that shows what she asked for.
const WISH: f64 = 14.0;
pub struct Photographs {
    spotter: Spotter,
    pub pass: usize,
    person: Photographer,
    /// Best of each pass so far.
    pub photos: Vec<Photo>,
    /// Pictures of the latest pass, in order, and the one being looked at.
    burst: Vec<Snap>,
    shown: usize,
    told: Told,
    /// The beginning of the names of its moments in words.txt.
    words: &'static str,
    /// The one thing there is to say of the picture, whatever is in it.
    instead: Option<&'static str>,
    clicks: usize,
    /// Seconds since the last of them.
    clicked: f64,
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

impl Photographs {
    pub fn new(spotter: Spotter, land: &dyn Land) -> Photographs {
        let up = |[east, north]: [f64; 2], above: f64| v3(east, land.height(east, north) + above, north);
        Photographs {
            spotter,
            pass: 0,
            person: Photographer::new(up(spotter.at, spotter.eye), up(spotter.other, 0.75)),
            photos: Vec::new(),
            burst: Vec::new(),
            shown: 0,
            told: Told::default(),
            words: "",
            instead: None,
            clicks: 0,
            clicked: 1.0,
        }
    }

    /// With words of their own, whose moments begin like this.
    pub(super) fn among(self, words: &'static str) -> Photographs {
        Photographs { words, ..self }
    }
    pub(super) fn nearest(&self) -> f64 {
        self.person.nearest
    }
    pub(super) fn has_been(&self) -> bool {
        self.person.has_been()
    }
    /// It is time to do as she would like.
    pub(super) fn call(&mut self) {
        self.told.call = true;
    }
    pub(super) fn finish_pass(&mut self, b: &mut Base, jet: &JetFrame, time: f64, land: &dyn Land, instead: Option<&'static str>) {
        self.instead = instead;
        self.develop(b, jet, time, land);
    }

    /// The ground is not quite where it was: a finer map of it has come.
    pub fn stand(&mut self, land: &dyn Land) {
        let up = |[east, north]: [f64; 2], above: f64| v3(east, land.height(east, north) + above, north);
        self.person.stand(up(self.spotter.at, self.spotter.eye), up(self.spotter.other, 0.75));
    }

    pub fn eye(&self) -> V3 {
        self.person.eye
    }

    /// What she asked for this time.
    pub fn ask(&self) -> Ask {
        self.spotter.asks[self.pass.min(self.spotter.asks.len() - 1)]
    }
    pub fn asks(&self) -> &'static [Ask] {
        self.spotter.asks
    }
    pub fn passes(&self) -> usize {
        self.spotter.asks.len()
    }

    pub fn begin_pass(&mut self, b: &mut Base) {
        self.person.begin();
        (self.told, self.clicks) = (Told::default(), 0);
        self.burst.clear();
        self.instead = None;
        b.to(Stage::Fly);
        b.cues.push(Cue::Pass(self.pass));
    }

    /// Fly this pass again.
    pub fn again(&mut self, b: &mut Base) {
        self.photos.truncate(self.pass);
        self.begin_pass(b);
        // They have heard it all; only what to do is worth saying again.
        self.told.ask = true;
    }

    /// The next pass, or the end of it.
    pub fn next(&mut self, b: &mut Base, career: &mut Career) {
        if self.pass + 1 < self.passes() {
            self.pass += 1;
            self.begin_pass(b);
        } else {
            self.finish(b, career);
        }
    }

    pub fn restart(&mut self, b: &mut Base) {
        self.photos.clear();
        self.pass = 0;
        self.begin_pass(b);
    }

    /// One tick of flying.
    pub fn step(&mut self, b: &mut Base, frame: &Frame, land: &dyn Land) {
        if b.stage != Stage::Fly || !frame.player.alive {
            return;
        }
        self.watch(b, frame, land);
        let jet = &frame.player;
        if frame.time > PATIENCE || self.away(jet) > LOST || self.person.has_been() {
            self.develop(b, jet, frame.time, land);
        }
    }

    /// One tick of being looked at.
    pub(super) fn watch(&mut self, b: &mut Base, frame: &Frame, land: &dyn Land) {
        let jet = &frame.player;
        b.record.lowest = b.record.lowest.min(jet.agl);
        self.person.step(jet, frame.time, land);
        b.record.nearest = b.record.nearest.min(self.person.nearest);
        if !self.told.startled && self.person.nearest < 420.0 && self.away(jet) > self.person.nearest + 20.0 {
            self.told.startled = true;
            b.cues.push(Cue::SheepStartled);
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

    /// Once a picture: talk, and move the film on.
    pub fn pass_time(&mut self, b: &mut Base, dt: f64, frame: &Frame, career: &mut Career) {
        self.clicked += dt;
        match b.stage {
            Stage::Fly if frame.player.alive => self.guide(b, &frame.player, career),
            Stage::Film => {
                let (from, to) = (self.film_time(0.0), self.film_time(b.age));
                let gone = self.burst.iter().filter(|s| s.time > from && s.time <= to).count();
                if gone > self.clicks {
                    (self.clicks, self.clicked) = (gone, 0.0);
                    b.cues.push(Cue::Shutter);
                }
                if b.age >= FILM {
                    b.to(Stage::Print);
                }
            }
            _ => {}
        }
    }

    /// One thing at a time, from somebody with a voice.
    fn guide(&mut self, b: &mut Base, jet: &JetFrame, career: &mut Career) {
        let (soon, _) = self.meeting(jet);
        let word = self.ask().word();
        let light = b.mission.light[1];
        let side = if (self.person.eye - jet.pos).dot(V3::UP.cross(jet.vel)) > 0.0 { "right" } else { "left" };
        if !self.told.ask && b.age > 0.4 {
            self.told.ask = true;
            if self.pass == 0 {
                b.speech.say(career.words.say("arrive", &[light]));
            }
            b.speech.say(career.words.say(&format!("ask.{word}"), &[light, side]));
        }
        if !self.told.call && (0.0..CALL).contains(&soon) && self.away(jet) < 1_300.0 {
            self.told.call = true;
            b.speech.cut_in(career.words.say(&format!("do.{word}"), &[side]));
        }
        let above = jet.pos.y > self.person.eye.y + 60.0;
        if !self.told.low && (CALL + 1.5..9.0).contains(&soon) && (above || self.pass == 0 && b.speech.is_quiet()) {
            self.told.low = true;
            b.speech.cut_in(career.words.say(if above { "do.higher" } else { "do.low" }, &[side, light]));
        }
        if !self.told.lost && b.age > 12.0 && self.person.nearest > 2_500.0 && soon < 0.0 {
            self.told.lost = true;
            b.speech.cut_in(career.words.say("do.back", &[]));
        }
    }

    /// Look through what was taken and choose.
    fn develop(&mut self, b: &mut Base, jet: &JetFrame, time: f64, land: &dyn Land) {
        self.burst = self.person.tape.iter().filter(|s| s.taken).copied().collect();
        let ask = self.ask();
        let (eye, sun) = (self.person.eye, b.sun);
        let judged = |s: &Snap| judge::look_at(s, eye, sun, land);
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
        // Nobody admires a jet that has just saved itself, or one behind the hill.
        let score = if self.instead.is_some() { sight.score().min(20.0) } else { sight.score() };
        self.photos.truncate(self.pass);
        self.photos.push(Photo { snap, sight, score, facts: self.instead.map_or_else(|| sight.facts(score), |fact| vec![fact]), caption: Line { who: "DOT", text: "" }, asked: has(ask, &sight) });
        b.speech.hush();
        b.to(if best.is_some() { Stage::Film } else { Stage::Print });
        b.cues.push(Cue::Photo(score));
    }

    /// Write something under the new photograph and put it away. Does nothing the second time.
    pub fn caption(&mut self, b: &mut Base, career: &mut Career) {
        let again = self.pass > 0 && self.photos.get(self.pass - 1).is_some_and(|p| p.score < FAIR);
        let word = self.ask().word();
        let Some(photo) = self.photos.get_mut(self.pass).filter(|p| p.caption.text.is_empty()) else { return };
        for (fact, is) in [("again", again), ("asked", photo.asked), ("pending", !career.is_named()), (b.mission.light[1], !b.mission.light[1].is_empty())] {
            if is && self.instead.is_none() {
                photo.facts.push(fact);
            }
        }
        // A fair picture of the wrong thing gets the remark. A bad one has worse to answer for.
        let missed = self.words.is_empty() && !photo.asked && (FAIR..GOOD).contains(&photo.score);
        let moment = if missed { format!("missed.{word}") } else { format!("{}photo", self.words) };
        let Some(line) = career.words.say(&moment, &photo.facts) else { return };
        photo.caption = line;
        let notes = [("printed", line.text == "Printed it."), ("belly", photo.facts.contains(&"belly")), ("sheep", photo.facts.contains(&"none")), ("gear", photo.sight.gear)];
        for (note, is) in notes {
            if is && !b.record.notes.contains(&note) {
                b.record.notes.push(note);
            }
        }
        if photo.sight.gear {
            career.mistake("gear");
        }
        if photo.score >= FAIR {
            career.keep(Kept { mission: b.mission.id.into(), score: photo.score, mark: career.words.mark_of(line), snap: photo.snap });
        }
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let r = &mut b.record;
        r.photos = self.photos.iter().map(|p| p.score).collect();
        r.score = r.photos.iter().sum::<f64>() / self.spotter.asks.len() as f64;
        let hands = usize::from(b.remote);
        r.medal = b.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(b.mission.id, hands, r.score);
        career.think(Person::Dot, r.medal as i32 - 1);
        b.speech.say(career.words.say(&format!("{}done", self.words), &[["", "bronze", "silver", "gold", "top"][r.medal]]));
        b.cues.push(Cue::Medal(r.medal));
        if r.new_best {
            b.cues.push(Cue::NewBest);
        }
        b.to(Stage::Done);
    }

    /// The photograph of this pass, or at the end the best of all.
    pub fn photo(&self, stage: Stage) -> Option<&Photo> {
        match stage {
            Stage::Fly => None,
            Stage::Done => self.photos.iter().max_by(|a, b| a.score.total_cmp(&b.score)),
            _ => self.photos.get(self.pass),
        }
    }

    /// Look at another picture of the same burst. The one chosen first keeps its words.
    pub fn leaf(&mut self, by: i32) {
        self.shown = self.shown.saturating_add_signed(by as isize).min(self.burst.len().saturating_sub(1));
    }

    /// What to look at now, instead of the jet from behind it.
    pub fn snap(&self, stage: Stage, age: f64) -> Option<Snap> {
        match stage {
            Stage::Fly => None,
            Stage::Film => self.film(self.film_time(age)),
            Stage::Print => self.burst.get(self.shown).copied(),
            Stage::Done => self.photo(stage).map(|p| p.snap),
        }
    }
    /// Which picture of the burst is shown, from 1, and how many there are.
    pub fn leafed(&self) -> (usize, usize) {
        (self.shown + 1, self.burst.len())
    }

    fn film_time(&self, age: f64) -> f64 {
        self.photos.get(self.pass).map_or(0.0, |p| p.snap.time) - FILM + age.min(FILM)
    }

    fn film(&self, time: f64) -> Option<Snap> {
        let tape = &self.person.tape;
        let after = tape.partition_point(|s| s.time < time).clamp(1, tape.len().max(2) - 1);
        let (a, b) = (tape.get(after - 1)?, tape.get(after)?);
        let t = ((time - a.time) / (b.time - a.time).max(1e-6)).clamp(0.0, 1.0);
        let jet = JetFrame { pos: a.jet.pos.lerp(b.jet.pos, t), vel: a.jet.vel.lerp(b.jet.vel, t), att: a.jet.att.nlerp(b.jet.att, t), ..b.jet };
        Some(Snap { jet, time, aim: a.aim.lerp(b.aim, t).unit(), fov: lerp(a.fov, b.fov, t), ..*b })
    }

    /// She is saying what to do this moment.
    pub fn calling(&self) -> Option<Ask> {
        self.told.call.then(|| self.ask())
    }
    /// Pictures taken so far in the film, and how much the mirror hides now, 0..1.
    pub fn clicked(&self) -> usize {
        self.clicks
    }
    pub fn blink(&self) -> f32 {
        (1.0 - self.clicked / 0.035).clamp(0.0, 1.0) as f32
    }
}

fn has(ask: Ask, s: &Sight) -> bool {
    match ask {
        Ask::Top => s.top >= 0.40,
        Ask::Burner => s.burner,
        Ask::Look => s.look,
    }
}
