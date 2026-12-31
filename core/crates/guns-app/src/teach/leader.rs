//! Learning to go somewhere behind somebody: out along the taxiway, a decent time after him down the runway,
//! and then up beside him. The jet already helps with all of it, see flight.rs, so nothing here flies. It says
//! what to do next, in his words, with the control for it.

use super::by_hand::{self, Asking};
use super::{Move, Prompt};
use crate::ground_marks::BETWEEN;
use crate::taxi::ROOM;
use crate::wing::ANSWERED;
use crate::wing::join::too_fast;
use crate::wing::marks::where_he_is;
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::math::{TAU, remainder};
use guns_core::units::deg;
use guns_core::{Device, Frame, V3};

/// Times he is caught up with, and times out from the ramp, before nobody explains.
pub const LESSONS: u32 = 2;
/// In place for this long is flying with him, seconds.
const THERE: f64 = 5.0;
/// And that has been said for long enough after this.
const SAID: f64 = 11.0;
/// Metres off the line at which it helps to let go.
const ASTRAY: f64 = 2.5;

#[derive(Debug, Default)]
pub struct Leader {
    /// Whether there is anything to say on the ground, and in the air.
    ground: bool,
    air: bool,
    /// Seconds standing still with nothing in the way.
    idle: f64,
    /// Pointing away from him, not changing its mind at every degree.
    astray: bool,
    stopping: bool,
    slow: bool,
    /// He has stood in the queue, and has heard how to go.
    queued: bool,
    joined: bool,
    /// What a stick was last asked for.
    asking: Asking,
    /// He has said where he is.
    answered: bool,
    prompt: Prompt,
}

/// What has just been learned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Learned {
    Taxied,
    Joined,
}

impl Leader {
    pub fn new(taxied: u32, joined: u32) -> Option<Leader> {
        let (ground, air) = (taxied < LESSONS, joined < LESSONS);
        (ground || air).then(|| Leader { ground, air, ..Leader::default() })
    }

    pub fn prompt(&self) -> &Prompt {
        &self.prompt
    }
    pub fn is_speaking(&self) -> bool {
        !self.prompt.is_empty()
    }

    /// Once for each picture. `ring` is where a thumb has put its circle, which is where the jet will be going.
    pub fn think(&mut self, frame: &Frame, device: Device, easy: bool, ring: Option<V3>, dt: f64) -> Option<Learned> {
        if frame.player.on_ground {
            let (moment, control) = if self.ground { self.on_the_ground(frame, device, dt) } else { ("", None) };
            self.prompt.show(moment, control);
            return None;
        }
        // The wheels and the climb have advice of their own.
        if frame.player.surfaces.gear > 0.0 || !matches!(frame.approach.leg, Leg::None | Leg::Home) {
            self.prompt.show("", None);
            return None;
        }
        if std::mem::take(&mut self.ground) && self.idle > 0.0 {
            // He got off the ground behind somebody, which is all there is to it.
            return Some(Learned::Taxied);
        }
        let (moment, control) = if self.air { self.in_the_air(frame, easy, device == Device::Remote, ring) } else { ("", None) };
        self.prompt.show(moment, control);
        (self.air && !self.joined && frame.wing.settled > THERE).then(|| {
            self.joined = true;
            Learned::Joined
        })
    }

    /// What two people say when one has lost the other: he owns up at once, and the leader says where he is.
    fn blind(&mut self, frame: &Frame) -> &'static str {
        if frame.wing.blind.is_none_or(|t| t < ANSWERED) {
            return "join.blind";
        }
        // Said once, and not again at every change of the clock.
        if !self.answered {
            self.prompt.fill("where", where_he_is(frame));
        }
        self.answered = true;
        "join.visual"
    }

    fn on_the_ground(&mut self, frame: &Frame, device: Device, dt: f64) -> (&'static str, Option<(Move, &'static str)>) {
        let t = &frame.taxi;
        // Idling engines push, so whoever has nearly stopped goes on at a creep, on and off the brakes.
        self.slow = frame.player.vel.length() < if self.slow { 1.5 } else { 0.5 };
        let slow = self.slow;
        // A thumb is slid up to go. Everything else has something to hold.
        let feet = |way: f32| if device == Device::Touch { Move::Fly([0.0, way]) } else { Move::Power(way) };
        let (go, brake) = (Some((feet(1.0), "GO")), Some((feet(-1.0), "BRAKE")));
        if !t.on {
            if frame.approach.leg != Leg::LineUp || frame.wing.lead.is_none() {
                return ("", None);
            }
            return match frame.wing.since {
                None => ("taxi.runway", None),
                Some(after) if after < BETWEEN => ("taxi.count", None),
                // How to take off is said by the display.
                Some(_) => ("", None),
            };
        }
        if !matches!(frame.start.step, StartStep::None | StartStep::Running) || t.held || t.on_grass {
            return ("", None);
        }
        self.idle += dt;
        let gap = t.gap.unwrap_or(f64::MAX);
        self.stopping = gap < ROOM + if self.stopping { 9.0 } else { 6.0 };
        if self.stopping {
            self.queued |= slow;
            return if slow { ("taxi.wait", None) } else { ("taxi.stop", brake) };
        }
        self.astray = t.off_line.abs() > if self.astray { ASTRAY * 0.5 } else { ASTRAY };
        if self.astray && !slow {
            return ("taxi.line", Some((Move::LetGo, "LET GO: IT STEERS")));
        }
        (if self.queued { "taxi.again" } else { "taxi.go" }, if slow { go } else { None })
    }

    fn in_the_air(&mut self, frame: &Frame, easy: bool, thumb: bool, ring: Option<V3>) -> (&'static str, Option<(Move, &'static str)>) {
        self.answered &= frame.wing.phase == WingPhase::Lost;
        let (w, jet) = (&frame.wing, &frame.player);
        if w.lead.is_none() {
            return ("", None);
        }
        // Toward the circle, which is where to point to come up beside him. A few degrees off it is on it.
        let going = ring.unwrap_or(jet.vel);
        let off = remainder(w.cue.heading() - going.heading(), TAU);
        let up = w.cue.elevation() - going.elevation();
        if !easy {
            return self.by_hand(frame, off);
        }
        // A circle is put exactly where it is to be. Somebody who leans is told when it is worth his while.
        // A thumb on a remote's ring leans by as little as it likes, and has nothing else to look after.
        let near = deg(match (ring.is_some(), thumb, self.astray) {
            (true, _, false) => 2.5,
            (true, _, true) => 0.8,
            (_, true, false) => 5.0,
            (_, true, true) => 2.0,
            (_, _, false) => 14.0,
            (_, _, true) => 7.0,
        });
        // Beside him he is off to one side, and should be.
        self.astray = off.abs().max(up.abs()) > near && (ring.is_some() || w.distance > 200.0);
        let way = |x: f64| if x.abs() > 0.5 * near { (x / deg(12.0)).clamp(-1.0, 1.0).abs().max(0.2).copysign(x) as f32 } else { 0.0 };
        let toward = self.astray.then(|| (Move::Fly([way(off), way(up)]), ""));
        let slower = Some((Move::Power(-1.0), "SLOWER"));
        match w.phase {
            _ if self.joined => (if w.phase == WingPhase::Settled && w.settled < SAID { "join.got" } else { "" }, None),
            WingPhase::Settled => ("join.got", None),
            WingPhase::Overshot => ("join.past", slower),
            WingPhase::Lost => (self.blind(frame), toward),
            _ if off.abs().max(up.abs()) > deg(20.0) => ("join.turn", toward),
            WingPhase::Closing if too_fast(w.distance, w.closing) => ("join.fast", slower),
            WingPhase::Closing if w.distance < 500.0 => ("join.near", toward),
            WingPhase::Apart | WingPhase::Closing => ("join.far", toward),
        }
    }

    /// The same with a stick and a throttle: one thing to do at a time, the stick first.
    fn by_hand(&mut self, frame: &Frame, off: f64) -> (&'static str, Option<(Move, &'static str)>) {
        let (w, jet) = (&frame.wing, &frame.player);
        let says = match w.phase {
            _ if self.joined => return (if w.phase == WingPhase::Settled && w.settled < SAID { "join.got" } else { "" }, None),
            WingPhase::Settled => return ("join.got", None),
            WingPhase::Overshot => "join.past",
            WingPhase::Lost => self.blind(frame),
            WingPhase::Closing if too_fast(w.distance, w.closing) => "join.fast",
            WingPhase::Closing if w.distance < 500.0 => "join.near",
            _ if off.abs() > deg(25.0) => "join.turn",
            WingPhase::Apart | WingPhase::Closing => "join.far",
        };
        let far = off.abs() > deg(12.0);
        let stick = by_hand::go(&self.asking, jet, off, w.cue.elevation(), !far);
        let power = (w.power.abs() > 0.10).then(|| if w.power > 0.0 { (Move::Power(1.0), "MORE POWER") } else { (Move::Power(-1.0), "LESS POWER") });
        (says, if far { stick.or(power) } else { power.or(stick) })
    }
}
