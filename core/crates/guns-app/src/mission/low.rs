//! The rules of a low route: down a river as low as the player dares, round behind a hill, and past
//! somebody on it with a camera. Nobody stops him. What is kept is how low he went.

use crate::career::Career;
use crate::flight::Flight;
use crate::land::Land;
use crate::mission::list::LowRoute;
use crate::mission::photographs::Photographs;
use crate::mission::run::{Base, Stage};
use guns_core::math::{smoothstep, sq};
use guns_core::units::deg;
use guns_core::{DT, Frame, JetFrame, Quat, V3, v3};
use guns_render::Camera;

pub struct Low {
    pub route: LowRoute,
    pub photographs: Photographs,
    /// Which of the places on the way is next.
    next: usize,
    /// Seconds that ground avoidance has flown the jet, and seconds into the flight when that was enough of it
    /// to be a matter for a report.
    held: f64,
    saved: Option<f64>,
    /// When she was passed, and whether that was on the side she cannot see.
    passed: Option<f64>,
    wrong: bool,
    /// Said already.
    told: [bool; 3],
    /// Seconds since the hay went.
    hay: f64,
    /// Seconds under the height his leader gave him.
    pub under: f64,
}

/// Near enough to a place on the way, metres.
const THERE: f64 = 1_000.0;
/// The one beside her has to be rounded and not cut.
const ROUND: f64 = 250.0;
/// A nudge from ground avoidance is not a save.
const SAVE: f64 = 0.2;
/// Seconds: after a save until it is over; after passing her; and altogether.
const HOME: f64 = 10.0;
const ONWARD: f64 = 15.0;
const PATIENCE: f64 = 420.0;
/// Seconds before anybody says anything, and before passing her that he is told how.
const QUIET: f64 = 58.0;
const ROLL: f64 = 5.6;
/// When, after the hay has gone, the view looks back at it.
const MIRROR: (f64, f64) = (1.3, 4.3);

impl Low {
    pub fn new(route: LowRoute, land: &dyn Land) -> Low {
        Low { photographs: Photographs::new(route.spotter, land).among("low."), route, next: 0, held: 0.0, saved: None, passed: None, wrong: false, told: [false; 3], hay: 0.0, under: 0.0 }
    }

    pub fn begin(&mut self, b: &mut Base, _: &mut Flight) {
        let told = self.told;
        *self = Low { route: self.route, photographs: std::mem::replace(&mut self.photographs, Photographs::new(self.route.spotter, &crate::land::Plain)), told: [told[0] && !b.first_go, false, false], next: 0, held: 0.0, saved: None, passed: None, wrong: false, hay: 0.0, under: 0.0 };
        b.record.lowest = f64::MAX;
        b.record.notes.clear();
    }

    /// Where to go now, and what it is called.
    pub fn goal(&self) -> (&'static str, V3) {
        let (name, [east, north]) = self.route.way[self.next.min(self.route.way.len() - 1)];
        (name, v3(east, self.photographs.eye().y * 0.5, north))
    }
    pub fn saved(&self) -> Option<f64> {
        self.saved
    }

    /// For a moment he looks in the mirror at what he has done to a field.
    pub fn is_looking_back(&self) -> bool {
        (MIRROR.0..MIRROR.1).contains(&self.hay) && self.saved.is_none()
    }

    /// From a little higher and looking further down, once there is ground worth looking at: the jet's shadow
    /// runs along just below what the usual view takes in, with the sun as high as it is at noon.
    pub fn camera(&self, jet: &JetFrame, usual: Camera) -> Camera {
        if self.is_looking_back() {
            // Past the jet at the field, wherever it lies by now.
            let field = v3(self.route.hay[0], jet.pos.y - jet.agl, self.route.hay[1]);
            let away = (jet.pos - field).flat().unit_or(V3::FORWARD);
            let eye = jet.pos + away * 30.0 + V3::UP.cross(away) * 4.5 + V3::UP * 6.0;
            return Camera { eye, att: Quat::look((field - eye).unit(), V3::UP), fov_y: deg(40.0), ..usual };
        }
        let near = 1.0 - smoothstep(jet.agl, 220.0, 520.0);
        let level = jet.vel.flat().unit_or(V3::FORWARD);
        let tilt = Quat::from_axis_angle(V3::UP.cross(level), deg(14.0) * near);
        let eye = jet.pos + tilt.rotate(usual.eye - jet.pos) + V3::UP * (1.5 * near);
        Camera { eye, att: (tilt * usual.att).normalized(), fov_y: usual.fov_y + deg(7.0) * near, ..usual }
    }

    pub fn step(&mut self, b: &mut Base, frame: &Frame, land: &dyn Land) {
        let jet = &frame.player;
        if b.stage != Stage::Fly || !jet.alive {
            return;
        }
        let before = self.photographs.nearest();
        self.photographs.watch(b, frame, land);
        let time = frame.time;
        if self.photographs.nearest() < before {
            self.wrong = jet.pos.z < self.photographs.eye().z;
        }
        if jet.agl < self.route.floors[0] {
            self.under += DT;
        }
        let far = |p: [f64; 2], q: [f64; 2]| (sq(p[0] - q[0]) + sq(p[1] - q[1])).sqrt();
        let here = [jet.pos.x, jet.pos.z];
        if let [(_, now), (_, then), ..] = self.route.way[self.next.min(self.route.way.len() - 1)..]
            && (far(here, now) < if self.next == self.route.beside { ROUND } else { THERE } || far(here, then) < far(now, then))
        {
            self.next += 1;
        }
        let (town, round) = self.route.town;
        if far(here, town) < round && jet.agl < 600.0 {
            b.record.note("town");
        }
        self.held += if frame.gcas.flying { DT } else { 0.0 };
        if self.held > SAVE && self.saved.is_none() {
            self.saved = Some(time);
            b.record.note("saved");
        }
        if self.photographs.has_been() && self.passed.is_none() {
            self.passed = Some(time);
        }
        let last = self.route.way[self.route.way.len() - 1].1;
        let since = |t: Option<f64>, long: f64| t.is_some_and(|t| time - t > long);
        if since(self.saved, HOME) || since(self.passed, ONWARD) || far(here, last) < 2_600.0 || time > PATIENCE {
            let lowest = b.record.lowest;
            let height = if self.saved.is_some() || lowest < self.route.floors[0] {
                "low"
            } else if lowest < self.route.floors[1] {
                "as-told"
            } else {
                "right"
            };
            b.record.note(height);
            let instead = if self.saved.is_some() { Some("saved") } else { (self.wrong && self.passed.is_some()).then_some("wrong") };
            self.photographs.finish_pass(b, jet, time, land, instead);
        }
    }

    pub fn pass_time(&mut self, b: &mut Base, dt: f64, frame: &Frame, career: &mut Career) {
        if b.stage != Stage::Fly {
            return self.photographs.pass_time(b, dt, frame, career);
        }
        self.hay += if b.blown { dt } else { 0.0 };
        let jet: &JetFrame = &frame.player;
        let (soon, near) = self.photographs.meeting(jet);
        let told = &mut self.told;
        let mut first = |k: usize, now: bool| now && !std::mem::replace(&mut told[k], true);
        let words = &mut career.words;
        if self.saved.is_some() {
            if first(2, true) {
                b.speech.cut_in(words.say("low.saved", &[]));
            }
        } else if first(1, (0.0..ROLL).contains(&soon) && near < 1_500.0) {
            b.speech.cut_in(words.say("low.roll", &[]));
            self.photographs.call();
        } else if first(0, b.age > QUIET && soon > 20.0) {
            b.speech.cut_in(words.say("low.save", &[]));
            b.speech.say(words.say("low.save-late", &[]));
        }
    }
}
