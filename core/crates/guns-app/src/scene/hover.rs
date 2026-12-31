//! The first hover, over a square trodden into the snow.
//!
//! On a controller or on keys this is the practice in `practice.rs`: the real aircraft, one control at a time and then all four.
//! On the Siri Remote and on glass it is what it has always been. A helicopter stands still by itself there, and there would be
//! nothing to learn, so a push sends it off and it keeps going until it is pushed back, which is what a real one does and what
//! everybody gets wrong: too much, too late, and then the same the other way. When it has gone too far to be funny the teacher
//! has a hand on, and it is still.

use super::voice::Voice;
use super::{Outcome, Push};
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::land::Land;
use guns_core::math::{TAU, approach, lag, lerp, sin, smoothstep, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Livery, V3, v3};
use guns_flight::helo::{self, Help, Holding, STANDS, hands};
use guns_render::land::Visitor;

pub use super::practice::Practice;

/// Level ground beside the helicopters' own field.
pub const PLACE: [f64; 2] = [-26_300.0, -4_150.0];
pub const FACING: f64 = 40.0;
/// Half the side of the square, and how high to hover, metres.
pub const HALF: f64 = 4.5;
const HIGH: f64 = 3.2;
/// Seconds that it lasts, and that have to be spent inside.
const LONG: f64 = 120.0;
pub const WANTED: f64 = 60.0;
/// So far out that a hand is put on, and that it is remarked upon.
const FAR: f64 = 15.0;
const GONE: f64 = 24.0;

pub fn sortie() -> Sortie {
    Sortie { livery: Livery::Army, from: (PLACE[0], PLACE[1]), height: 0.0, heading: deg(FACING), cargo: 200.0, job: Job::None, snow: true, ..Sortie::home() }
}

pub fn company() -> Vec<Visitor> {
    let ahead = V3::from_heading(deg(FACING), 0.0);
    let right = V3::UP.cross(ahead);
    let at = |a: f64, r: f64| [PLACE[0] + ahead.x * a + right.x * r, PLACE[1] + ahead.z * a + right.z * r];
    let there = |name, at, heading, room| Visitor { name, at, heading, room };
    vec![
        there("square", at(0.0, 0.0), deg(FACING), 55.0),
        there("watchers", at(24.0, 9.0), deg(FACING + 205.0), 4.0),
        there("tent", at(52.0, 26.0), deg(FACING + 160.0), 8.0),
    ]
}

pub struct Hover {
    pub voice: Voice,
    pub outcome: Option<Outcome>,
    /// The practice, on a controller or on keys; None on the remote and on glass.
    pub practice: Option<Box<Practice>>,
    pub inside: f64,
    /// Seconds since it was high enough to begin.
    pub t: f64,
    begun: bool,
    /// How it is drifting, east and north, and how much of that the teacher takes out, 0..1.
    drift: V3,
    hand: f64,
    held: f64,
    outs: u32,
    was_in: bool,
    said: u32,
    /// Where it is from the middle, ahead and right.
    pub off: [f64; 2],
    waited: f64,
}

impl Hover {
    /// The square, flown by one thumb.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Hover {
        Hover { voice: Voice::default(), outcome: None, practice: None, inside: 0.0, t: 0.0, begun: false, drift: V3::ZERO, hand: 0.0, held: 0.0, outs: 0, was_in: true, said: 0, off: [0.0; 2], waited: 0.0 }
    }

    /// The practice, on a controller or on keys. `lesson` is the one it begins with, as it does again after a crash: see
    /// [`Practice`]. On keys the stabilisation stays on, so there is no lesson without it.
    pub fn practice(lesson: usize, keys: bool) -> Hover {
        Hover { practice: Some(Box::new(Practice::on_keys(lesson, keys))), ..Hover::new() }
    }

    pub fn is_inside(&self) -> bool {
        self.off.iter().all(|v| v.abs() < HALF)
    }

    /// The controls the player has: some of them in the practice, all of them on the square.
    pub fn holding(&self) -> Holding {
        self.practice.as_deref().map_or(Holding::ALL, Practice::holding)
    }

    fn once(&mut self, bit: u32, moment: &str) {
        if self.said & (1 << bit) == 0 {
            self.said |= 1 << bit;
            self.voice.say(moment, &[]);
        }
    }

    /// `player` is where the player has the controls that are theirs in the practice; the square has only `push`.
    pub fn step(&mut self, push: &Push, player: Option<&helo::Ask>, flight: &mut HeloFlight, land: &dyn Land) {
        if let Some(practice) = &mut self.practice {
            practice.step(&player.copied().unwrap_or_default(), flight, land);
            (self.inside, self.off, self.outcome, self.t) = (practice.inside, practice.off, practice.outcome, practice.t);
            return;
        }
        let h = &flight.helo;
        let nose = V3::from_heading(h.att.heading_pitch_bank().0, 0.0);
        let right = V3::UP.cross(nose);
        let off = (h.pos - v3(PLACE[0], 0.0, PLACE[1])).flat();
        self.off = [off.dot(nose), off.dot(right)];
        let far = off.length();
        self.waited += DT;
        self.once(0, "box.clear");
        self.once(1, "box.lift");
        // Any push at all lifts it, and so does waiting: nobody has to find the right button first.
        let lifts = push.climb > 0.1 || push.length() > 0.2 || self.waited > 9.0;
        let up = self.begun || lifts && self.waited > 2.5;
        if up && !self.begun && h.height > HIGH - 0.8 {
            self.begun = true;
            self.once(2, "box.there");
        }
        if self.begun && self.outcome.is_none() {
            self.watch(far);
        }

        self.blow(push, nose, right, off);
        let ground = land.height(h.pos.x, h.pos.z);
        let high = if self.outcome.is_some() { 0.0 } else { HIGH };
        let miss = ground + STANDS + high - h.pos.y;
        let turn = wrap_pi(deg(FACING) - h.att.heading_pitch_bank().0);
        let (v_ahead, v_right) = (self.drift.dot(nose), self.drift.dot(right));
        let ask = helo::Ask {
            help: Help::Easy,
            pitch: -v_ahead / if v_ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 },
            roll: v_right / 11.0,
            yaw: (1.2 * turn + 0.5 * push.turn).clamp(-1.0, 1.0),
            climb: if !up { -1.0 } else if self.outcome.is_some() { -0.5 } else { (0.22 * miss).clamp(-0.4, 0.45) },
            ..Default::default()
        };
        flight.step(&Ask::Sticks(ask, -1.0), land);
        self.voice.step(DT);
    }

    /// It goes the way it is leaned, faster and faster, and stops when it is leaned back.
    fn blow(&mut self, push: &Push, nose: V3, right: V3, off: V3) {
        if !self.begun || self.outcome.is_some() {
            self.drift *= 1.0 - lag(DT, 1.5);
            return;
        }
        // The first half minute it is as slippery as the real one; then a little of the usual help comes in.
        let grip = lerp(0.05, 0.30, smoothstep(self.t, 20.0, 60.0)) + 2.5 * self.hand;
        let soft = |x: f64| x * (0.45 + 0.55 * x.abs());
        let lean = (nose * soft(push.ahead) + right * soft(push.right)) * 1.5 * (1.0 - 0.7 * self.hand);
        // Its own wake and the breeze shove it about, never for long in one direction.
        let t = self.t;
        let wind = v3(sin(TAU * t / 11.0) + 0.6 * sin(TAU * t / 5.3 + 1.0), 0.0, sin(TAU * t / 13.0 + 2.0) + 0.6 * sin(TAU * t / 6.1)) * (0.10 * (1.0 - self.hand)) + V3::from_heading(1.0 + t / 24.0, 0.0) * (0.055 * (1.0 - self.hand));
        let home = off * (-0.30 * self.hand);
        self.drift += (lean + wind + home - self.drift * grip) * DT;
        self.drift = self.drift.clamp_length(5.5);
    }

    fn watch(&mut self, far: f64) {
        self.t += DT;
        let inside = self.is_inside();
        if inside {
            self.inside += DT;
        }
        if self.was_in && !inside && self.hand < 0.2 {
            self.outs += 1;
            if self.outs <= 3 {
                self.once(2 + self.outs, ["box.out.1", "box.out.2", "box.out.3"][self.outs as usize - 1]);
            }
        }
        // Not back in until it is well in.
        self.was_in = if self.was_in { inside } else { self.off.iter().all(|v| v.abs() < HALF * 0.7) };
        if far > GONE {
            self.once(10, "box.far");
        }
        // A hand is on from when it has gone too far until it has been back and still for a while.
        if self.held <= 0.0 && far > FAR {
            self.held = 9.0;
            self.once(11, "box.hand");
        }
        if self.held > 0.0 {
            if far < HALF * 0.6 {
                self.held -= DT;
            }
            if self.held < 5.0 {
                self.once(12, "box.half");
            }
            if self.held <= 0.0 {
                self.once(13, "box.off");
            }
        }
        // It comes off some time before he says so.
        self.hand = approach(self.hand, f64::from(u8::from(self.held > 3.0)), DT / 1.5);
        if self.inside > 30.0 {
            self.once(14, "box.thirty");
        }
        let well = self.inside >= WANTED;
        if well || self.t > LONG {
            self.outcome = Some(Outcome { inside: self.inside, tries: 1, minutes: 0.0 });
            self.voice.say(if well { "box.well" } else { "box.badly" }, &[]);
        }
    }
}
