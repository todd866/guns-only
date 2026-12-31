//! The rules of leading somebody: go round and round, gently, because he is attached to you.
//!
//! Everything a leader does the one on his wing has to do bigger. He says so, and does not mind.

use crate::career::Career;
use crate::flight::{Flight, Intent, PLAYER};
use crate::land::Land;
use crate::mission::held::Held;
use crate::mission::list::Hold;
use crate::mission::run::{Base, Cue, Stage};
use crate::wing::{Body, Friend, Order, Place, Wing};
use guns_core::math::{approach, ramp};
use guns_core::units::deg;
use guns_core::{DT, Frame, JetFrame, JetId, Quat, V3, v3};
use guns_render::Camera;

const WING: JetId = JetId(2);
const BESIDE: Place = Place { right: 21.0, up: -1.0, ahead: -9.0 };
const SPAN: (f64, f64) = (250.0, 380.0);
/// Metres from his place at which he remarks on it, and at which he is simply not there any more.
const LOOSE: f64 = 16.0;
const LOST: f64 = 160.0;
/// Seconds between one remark and the next.
const REMARK: f64 = 15.0;
/// Seconds of turning in a row that deserve one.
const WELL: f64 = 38.0;

pub struct Lead {
    pub hold: Hold,
    middle: V3,
    held: Held,
    now: f64,
    /// How far he is from where he belongs, metres, smoothed, and which way: right, up and ahead.
    pub off: f64,
    pub way: [f64; 3],
    /// Seconds he has been where he belongs, and seconds in this turn that he has.
    kept: f64,
    turning: f64,
    remarked: f64,
    /// How many of the things that are said in order have been.
    said: usize,
    praised: bool,
    lost: bool,
}

impl Lead {
    pub(crate) fn wingman(&self, frame: &Frame) -> Option<V3> {
        frame.jet(WING).filter(|j| j.alive).map(|j| j.pos)
    }

    pub fn new(hold: Hold, land: &dyn Land) -> Lead {
        let mut l = Lead { hold, middle: V3::ZERO, held: Held::new(300.0, SPAN), now: 0.0, off: 0.0, way: [0.0; 3], kept: 0.0, turning: 0.0, remarked: 0.0, said: 0, praised: false, lost: false };
        l.stand(land);
        l
    }
    pub fn stand(&mut self, land: &dyn Land) {
        let [east, north] = self.hold.over;
        self.middle = v3(east, land.height(east, north), north);
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        let jet = &flight.jet;
        let way = jet.vel.flat().unit_or(V3::FORWARD);
        let pos = jet.pos + V3::UP.cross(way) * BESIDE.right + V3::UP * BESIDE.up + way * BESIDE.ahead;
        let his = Flight::begin(jet.law, pos, jet.vel.unit_or(way), jet.cas());
        flight.wing = Wing::of(vec![Friend::new(WING, Body::Flight(Box::new(his)), vec![Order::With { lead: PLAYER, place: BESIDE }])]);
        self.held = Held::new(b.mission.start.knots, SPAN);
        (self.now, self.off, self.kept, self.turning, self.remarked) = (0.0, 0.0, 0.0, 0.0, 0.0);
        (self.said, self.praised, self.lost) = (0, false, false);
        b.cues.push(Cue::Pass(0));
    }

    pub fn middle(&self) -> V3 {
        self.middle
    }
    pub fn clock(&self) -> f64 {
        self.hold.begins + self.now
    }
    /// Share of the time that he has been where he belongs, 0..1.
    pub fn share(&self) -> f64 {
        self.kept / self.now.max(1.0)
    }

    pub fn step(&mut self, b: &mut Base, flight: &Flight, frame: &Frame) {
        if b.stage != Stage::Fly || !frame.player.alive {
            return;
        }
        self.now += DT;
        b.record.lowest = b.record.lowest.min(frame.player.agl);
        let Some(him) = flight.wing.friend(WING).map(|f| f.spot()) else { return };
        let me = crate::wing::Spot::of(&flight.jet);
        let away = him.pos - BESIDE.at(&me);
        self.way = me.axes().map(|axis| away.dot(axis));
        self.off = approach(self.off, away.length(), 60.0 * DT);
        if self.off < LOOSE {
            self.kept += DT;
        }
        let turning = me.bank.abs() > 0.2;
        self.turning = if turning && self.off < LOOSE { self.turning + DT } else if self.off > LOOSE { 0.0 } else { self.turning };
    }

    pub fn pass_time(&mut self, b: &mut Base, frame: &Frame, career: &mut Career) {
        if b.stage != Stage::Fly {
            return;
        }
        if self.now > self.hold.lasts && b.speech.is_quiet() {
            return self.finish(b, career);
        }
        let words = &mut career.words;
        let who = b.facts.clone();
        if let Some((_, moment)) = self.hold.says.get(self.said).filter(|(at, _)| self.now >= *at) {
            self.said += 1;
            // Whoever is speaking on the radio does not wait for a remark about the glacier.
            b.speech.say(words.say(moment, &who));
        } else if self.now - self.remarked > REMARK && b.speech.is_quiet() {
            let far = (self.middle - frame.player.pos).flat().length();
            let moment = if self.off > LOST {
                b.record.note("lost");
                self.lost = true;
                "hold.lost"
            } else if self.lost && self.off < LOOSE {
                self.lost = false;
                "hold.back"
            } else if self.off > LOOSE {
                "hold.loose"
            } else if far > self.hold.reach {
                "hold.far"
            } else if self.turning > WELL && !self.praised {
                self.praised = true;
                b.record.note("well");
                return;
            } else {
                return;
            };
            self.remarked = self.now;
            b.speech.say(words.say(moment, &who));
        }
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let r = &mut b.record;
        r.score = 100.0 * ramp(self.share(), 0.25, 0.97);
        let hands = usize::from(b.remote);
        r.medal = b.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(b.mission.id, hands, r.score);
        b.cues.push(Cue::Medal(b.record.medal));
        b.to(Stage::Done);
    }

    /// From further back and turned a little toward him, so that both of them are in it.
    pub fn chase(&self, jet: &JetFrame, usual: Camera) -> Camera {
        let level = jet.vel.flat().unit_or(V3::FORWARD);
        let turn = Quat::from_axis_angle(V3::UP, deg(7.0));
        Camera { eye: usual.eye - level * 13.0 + V3::UP * 2.5 - V3::UP.cross(level) * 1.0, att: (turn * usual.att).normalized(), fov_y: usual.fov_y + deg(3.0), ..usual }
    }

    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, height: f64, dt: f64) -> Intent {
        if helped { Intent::Stick(self.held.fly(&intent, &flight.jet, height, dt)) } else { intent }
    }
}
