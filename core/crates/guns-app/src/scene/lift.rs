//! Holding a hover over a place that cannot be seen, on the numbers of somebody who can.
//!
//! The player moves the aircraft over the ground and nothing else: the height is looked after, as a second pilot would.
//! What they are told is measured from where the hook hangs to where it has to be. It can be tried again and never be
//! failed. A try costs daylight; after the third the other pilot's hand is on the controls as well.

use super::patter::{Call, Gap, Patter};
use super::voice::Voice;
use super::{Outcome, Push};
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::land::Land;
use crate::when::Conditions;
use guns_core::math::{TAU, approach, lerp, sin, smoothstep, wrap_pi};
use guns_core::units::{FT, deg};
use guns_core::{DT, Livery, V3, v3};
use guns_flight::helo::winch::{BOOM, HOME};
use guns_flight::helo::{self, Help, STANDS, hands};
use guns_render::guns_world::Map;
use guns_render::land::Visitor;

/// A level shelf on the ice. The wall is a hundred metres to the south of it.
pub const PLACE: [f64; 2] = [43_578.0, 4_000.0];
/// Something red that stands up out of the snow, ahead and a little to the right.
const MARKER: [f64; 2] = [43_612.0, 3_992.5];
/// Which way the aircraft points: the wall is on its right.
const EAST: f64 = 90.0;
/// Where it begins, short of the place and to the left of it.
const SHORT: [f64; 2] = [-34.0, 9.0];
const HIGH: f64 = 60.0;
/// Height of the wheels to work at. The rotor has to stay above the ice that stands round about.
const WORK: f64 = 13.0;

/// How far short of the place it comes down.
const SHY: f64 = 6.0;

/// Farther than this from the place, for this long, and she breaks it off.
const TOO_FAR: f64 = 8.5;
const TOO_LONG: f64 = 3.5;
/// Nobody is let go farther than this to the right: that is where the wall is.
const WALL: f64 = 30.0;
/// Minutes of light that another try costs.
const COST: f64 = 4.0;

pub fn sortie() -> Sortie {
    let from = [PLACE[0] + SHORT[0], PLACE[1] + SHORT[1]];
    Sortie { livery: Livery::Army, from: (from[0], from[1]), height: HIGH, heading: deg(EAST), speed: 0.0, cargo: 500.0, job: Job::None, snow: true, ..Sortie::home() }
}

pub fn company() -> Vec<Visitor> {
    let there = |name, at: [f64; 2], heading| Visitor { name, at, heading, room: 26.0 };
    vec![there("red marker", MARKER, 0.5), there("lying", PLACE, 1.2), there("waving", [PLACE[0] + 2.4, PLACE[1] - 0.8], 4.4)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Coming in and down.
    In,
    /// Over it, and staying there.
    Over,
    /// Somebody goes down.
    Down,
    /// They work. There is nothing to do but stay.
    Wait,
    /// And comes up with the other.
    Up,
    Inside,
    /// Off, and round for another try.
    Around,
}

pub struct Lift {
    pub dusk: bool,
    pub part: Part,
    pub patter: Patter,
    pub voice: Voice,
    pub outcome: Option<Outcome>,
    pub veil: f64,
    /// Where the hook is from the place, ahead and right, as it was last told.
    pub gap: Gap,
    /// Seconds of this part, and of the whole.
    t: f64,
    clock: f64,
    tries: u32,
    minutes: f64,
    /// What has been said once in this part, a bit each.
    said: u32,
    /// Seconds too far off, holding steady, and with nothing done.
    lost: f64,
    steady: f64,
    idle: f64,
    /// How much the other pilot helps, 0..1.
    hand: f64,
    least: f64,
    /// Corrections called since it was last steady: many mean that some help is wanted.
    called: u32,
    /// Clumsy hands while the load swings.
    fuss: f64,
    white: f64,
    hidden: f64,
    /// The other pilot has said that there is a hand on.
    nudged: bool,
    /// Down in its own snow. Until then it is brought in a few metres short, so that the last of it is flown blind.
    blind: bool,
}

impl Lift {
    pub fn new(dusk: bool, before: Option<Outcome>, minutes: f64) -> Lift {
        let unsteady = before.is_some_and(|b| b.inside < 25.0);
        Lift {
            dusk,
            part: Part::In,
            patter: Patter::new(if unsteady { 15 } else { 60 }),
            voice: Voice::default(),
            outcome: None,
            veil: 0.0,
            gap: Gap::default(),
            t: 0.0,
            clock: 0.0,
            tries: 1,
            minutes,
            said: 0,
            lost: 0.0,
            steady: 0.0,
            idle: 0.0,
            hand: 0.0,
            least: if unsteady { 0.12 } else { 0.0 },
            called: 0,
            fuss: 0.0,
            white: if dusk { 0.010 } else { 0.0012 },
            hidden: 0.0,
            nudged: false,
            blind: false,
        }
    }

    pub fn conditions(&self, map: &Map) -> Conditions {
        // The clocks there; the map keeps summer time, an hour on.
        let begun = if self.dusk { 15.62 } else { 15.13 };
        let mut out = Conditions::december(map, begun + 1.0 + (self.minutes / 60.0).min(0.5));
        out.white = self.white + 0.05 * self.hidden;
        out.frost = 0.45;
        out
    }

    pub fn exposure(&self) -> f32 {
        if self.dusk { 0.80 } else { 1.45 }
    }

    /// Tied to the marker in the last of the light.
    pub fn torch(&self) -> Option<(V3, [f32; 3])> {
        self.dusk.then(|| (v3(MARKER[0], 3.4, MARKER[1]), [0.10, 1.0, 0.35]))
    }

    /// Say it if it has not been said in this part. True the first time.
    fn once(&mut self, bit: u32, moment: &str) -> bool {
        let new = self.said & (1 << bit) == 0;
        self.said |= 1 << bit;
        if new {
            self.voice.say(moment, &[]);
        }
        new
    }

    fn go(&mut self, part: Part) {
        (self.part, self.t, self.said, self.steady, self.fuss) = (part, 0.0, 0, 0.0, 0.0);
    }

    pub fn step(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) {
        self.t += DT;
        self.clock += DT;
        let ground = land.height(PLACE[0], PLACE[1]);
        let place = v3(PLACE[0], ground, PLACE[1]);
        self.measure(flight, place);
        let run = self.direct(push, flight, land);
        let ask = self.fly(push, flight, ground);
        self.voice.step(DT);
        flight.step(&Ask::Sticks(ask, run), land);
        // The hook has nobody on it, or somebody.
        flight.winch.load = match self.part {
            Part::Down => 95.0,
            Part::Up => if self.dusk { 165.0 } else { 105.0 },
            _ => 0.0,
        };
        self.weather();
    }

    fn measure(&mut self, flight: &HeloFlight, place: V3) {
        let h = &flight.helo;
        let nose = V3::from_heading(h.att.heading_pitch_bank().0, 0.0);
        let right = V3::UP.cross(nose);
        if !self.blind && h.height < WORK + 3.5 {
            // Now for the rest of it.
            (self.blind, self.steady) = (true, 0.0);
        }
        let short = if self.blind { V3::ZERO } else { nose * SHY };
        let off = (place - short - (h.pos + h.att.rotate(BOOM))).flat();
        self.gap = Gap { ahead: off.dot(nose), right: off.dot(right), closing_ahead: h.vel.dot(nose), closing_right: h.vel.dot(right) };
    }

    /// The controls that all this comes to.
    fn fly(&mut self, push: &Push, flight: &HeloFlight, ground: f64) -> helo::Ask {
        let h = &flight.helo;
        let away = self.gap.away();
        // Quick while it is far, and small when it is near: a key is all or nothing, and a thumb is heavy.
        let most = lerp(1.0, 7.0, smoothstep(away, 2.5, 30.0));
        let quick = |x: f64| x * x.abs().sqrt() * most;
        let (mut ahead, mut right) = (quick(push.ahead), quick(push.right));
        let around = self.part == Part::Around;
        if around {
            // The other way from the wall, and up.
            (ahead, right) = (1.0, -3.0);
        } else {
            // The other pilot takes it toward the place, never faster than a walk, and less while the player is busy.
            let pull = |gap: f64| (0.35 * gap).clamp(-1.3, 1.3) * self.hand;
            let theirs = 1.0 - 0.9 * self.hand;
            (ahead, right) = (ahead * theirs + pull(self.gap.ahead), right * theirs + pull(self.gap.right));
            // Nobody may be flown into the wall, however hard they push.
            let room = WALL + self.gap.right;
            right = right.min(if room > 0.0 { (1.2 * room).sqrt() } else { -1.0 });
        }
        if !around {
            let gust = self.air(flight);
            (ahead, right) = (ahead + gust[0], right + gust[1]);
        }
        let away = if self.blind { 0.0 } else { away };
        let high = if around { HIGH } else { lerp(WORK, HIGH, smoothstep(away, 7.0, 32.0)) };
        let up = ground + STANDS + high - h.pos.y;
        let turn = wrap_pi(deg(EAST) - h.att.heading_pitch_bank().0);
        helo::Ask {
            help: Help::Easy,
            pitch: -ahead / if ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 },
            roll: right / 11.0,
            yaw: (1.5 * turn).clamp(-1.0, 1.0),
            climb: (0.10 * up).clamp(-0.5, 0.7) * f64::from(u8::from(up.abs() > 0.4)),
            ..Default::default()
        }
    }

    /// The air never quite lets it stand. It comes round the wall in slow shoves of a metre or two, more of them toward it
    /// than away, and always with time to answer one before the next.
    fn air(&self, flight: &HeloFlight) -> [f64; 2] {
        if flight.helo.height > 24.0 {
            return [0.0; 2];
        }
        let t = self.clock;
        let shove = |every: f64, at: f64| smoothstep(sin(TAU * t / every + at), 0.72, 1.0);
        let strength = (if self.dusk { 0.62 } else { 0.55 }) * (1.0 - 0.9 * self.hand);
        // Ahead and right. They come at the same times whenever the scene is flown, and never two at once for long.
        [0.8 * shove(31.0, 4.0) - 0.7 * shove(43.0, 1.0), shove(37.0, 2.4) - 0.6 * shove(53.0, 5.2)].map(|v| v * strength)
    }

    fn weather(&mut self) {
        // It closes in while they wait.
        let thick = if self.dusk { 0.022 } else { 0.0012 + 0.010 * smoothstep(self.clock, 60.0, 170.0) };
        self.white = approach(self.white, thick, 0.0003 * DT);
        // In the dark one the marker goes altogether for some seconds, once the load is coming up.
        let gone = self.dusk && self.part == Part::Up && (6.0..18.0).contains(&self.t);
        self.hidden = approach(self.hidden, f64::from(u8::from(gone)), DT / 2.5);
        self.veil = approach(self.veil, f64::from(u8::from(self.part == Part::Around && self.t > 4.5)), DT / 1.2);
    }

    /// What happens next, and what is said of it. Returns what the winch does: -1 up, 1 down.
    fn direct(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) -> f64 {
        let busy = push.length() > 0.12;
        let away = self.gap.away();
        self.idle = if busy || away < 1.8 { 0.0 } else { self.idle + DT };
        // Somebody who does nothing, or has tried and tried, is flown there gently.
        let helped = self.least.max(if self.tries > 3 { 0.8 } else { 0.0 }).max(0.9 * smoothstep(self.idle, 9.0, 16.0)).max(0.5 * smoothstep(f64::from(self.called), 6.0, 12.0));
        // And nobody is out there for ever.
        let helped = helped.max(if self.part == Part::In { smoothstep(self.t, 70.0, 100.0) } else { 0.0 });
        self.hand = approach(self.hand, helped, DT / 3.0);
        if self.hand > 0.5 && !std::mem::replace(&mut self.nudged, true) {
            self.voice.say("lift.nudge", &[]);
        }
        if matches!(self.part, Part::Around | Part::Inside) {
            return self.leave(flight, land);
        }

        // Everything from here needs it to be over the place.
        let working = self.part != Part::In;
        self.lost = if working && away > TOO_FAR { self.lost + DT } else { 0.0 };
        if self.lost > TOO_LONG {
            self.voice.hush();
            self.patter.hush(0.0);
            self.go(Part::Around);
            self.voice.say("around", &[]);
            self.voice.say("around.fine", &[]);
            return -1.0;
        }
        let seen = if self.dusk { "dusk.seen" } else { "lift.seen" };
        if self.part == Part::In {
            self.once(0, if self.tries > 1 { "lift.again" } else { seen });
        }
        // She counts whenever it has to move, and stops what she was saying to do it.
        if (self.patter.is_calling() || !self.voice.has_more())
            && let Some(call) = self.patter.step(&self.gap, DT)
        {
            self.voice.call(call);
            self.called = if self.steady > 1.5 { 0 } else { self.called + u32::from(matches!(call, Call::Go(..))) };
        }
        self.steady = if self.patter.is_holding() && away < 2.4 { self.steady + DT } else { (self.steady - 2.0 * DT).max(0.0) };

        match self.part {
            Part::In => {
                self.snow_comes(flight.snow, flight.front());
                if self.steady > 1.6 && self.blind {
                    self.go(Part::Over);
                }
                -1.0
            }
            Part::Over => {
                self.once(0, if self.dusk { "dusk.wing" } else { "lift.hill" });
                if self.steady > 2.0 && self.t > 4.0 {
                    self.go(Part::Down);
                }
                -1.0
            }
            Part::Down => {
                if !self.dusk {
                    self.once(0, "lift.out");
                }
                let out = flight.winch.out;
                if out > 0.5 * flight.helo.height {
                    self.once(1, "lift.halfway.down");
                }
                if out > flight.helo.height - 10.0 * FT {
                    self.once(2, "lift.low");
                }
                if flight.winch.down {
                    self.go(Part::Wait);
                    self.once(0, "lift.down");
                }
                // It waits, rather than drag anybody about.
                if away > 4.0 { 0.0 } else { 1.0 }
            }
            Part::Wait => {
                let long = if self.dusk { 14.0 } else { 60.0 };
                for (bit, at, moment) in [(1, 4.0, "lift.wait"), (2, 22.0, "lift.cloud"), (3, 32.0, "lift.time"), (4, 43.0, "lift.fuel")] {
                    if !self.dusk && self.t > at {
                        self.once(bit, moment);
                    }
                }
                if self.dusk && self.t > 5.0 {
                    self.once(1, "dusk.hooked");
                }
                if self.t > long && self.steady > 1.0 {
                    self.go(Part::Up);
                    self.voice.say("lift.tension", &[]);
                    self.voice.say("lift.load", &[]);
                    self.voice.say(if self.dusk { "dusk.power" } else { "lift.power" }, &[]);
                }
                // A little slack.
                if flight.winch.down { 0.0 } else { 1.0 }
            }
            Part::Up => self.reel_in(push, flight),
            Part::Inside | Part::Around => -1.0,
        }
    }

    /// From the tail to the nose, by where the front of it is.
    fn snow_comes(&mut self, snow: f64, front: f64) {
        if self.dusk || self.tries > 1 {
            return;
        }
        for (bit, at, moment) in [(1, -11.0, "lift.snow.tail"), (2, -1.0, "lift.snow.door"), (3, 4.0, "lift.snow.nose"), (4, 11.0, "lift.snow.in")] {
            if snow > 0.10 && front > at {
                self.once(bit, moment);
            }
        }
    }

    fn reel_in(&mut self, push: &Push, flight: &mut HeloFlight) -> f64 {
        let high = flight.helo.height;
        // Hands that will not keep still set it swinging, and then the winch waits.
        self.fuss = if push.length() > 0.45 { self.fuss + DT } else { (self.fuss - 0.7 * DT).max(0.0) };
        let swinging = flight.winch.swing(&flight.helo) > deg(9.0) || self.fuss > 1.6;
        if self.t < 3.5 {
            return 0.0;
        }
        self.once(1, "lift.up");
        if flight.winch.out < 0.55 * high {
            self.once(2, "lift.halfway.up");
        }
        if swinging {
            self.once(3, "lift.swing");
        }
        if self.dusk && self.t > 7.0 {
            self.once(4, "dusk.lost");
        }
        if self.dusk && self.t > 14.0 {
            self.once(5, "dusk.still");
        }
        if flight.winch.out <= HOME + 0.3 && self.t > if self.dusk { 20.0 } else { 6.0 } {
            self.go(Part::Inside);
            self.voice.say(if self.dusk { "dusk.in" } else { "lift.door" }, &[]);
            if self.dusk {
                self.voice.say("dusk.home", &[]);
            }
        }
        if self.fuss > 1.6 { -0.25 } else { -1.0 }
    }

    /// Up and away, for good or to come round again.
    fn leave(&mut self, flight: &mut HeloFlight, land: &dyn Land) -> f64 {
        if self.part == Part::Inside {
            self.steady += DT;
            if self.voice.is_quiet() && self.t > 3.0 || self.t > 14.0 {
                self.outcome.get_or_insert(Outcome { inside: 0.0, tries: self.tries, minutes: self.minutes });
            }
            return -1.0;
        }
        if self.veil >= 1.0 {
            // The way round takes minutes, and nobody has to fly them.
            let voice = std::mem::take(&mut self.voice);
            let next = Lift { tries: self.tries + 1, minutes: self.minutes + COST, clock: self.clock, voice, veil: 1.0, white: self.white, patter: Patter::new(self.patter.longest), ..Lift::new(self.dusk, None, self.minutes) };
            *self = Lift { least: self.least, ..next };
            *flight = HeloFlight::settled(sortie(), land);
        }
        -1.0
    }

    pub fn tries(&self) -> u32 {
        self.tries
    }
    /// How far on this part is, for a picture that shows it: seconds.
    pub fn age(&self) -> f64 {
        self.t
    }
}
