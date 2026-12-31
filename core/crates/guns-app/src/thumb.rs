//! Flying with one thumb on the Siri Remote. The thumb says how far to lean and whether to climb or
//! dive; the jet works out the rest, and levels itself when the thumb lifts.

use crate::safety::roll_to;
use guns_core::DT;
use guns_core::math::{G0, approach, cos};
use guns_core::units::{KT, deg};
use guns_flight::{Jet, Power, Stick};

/// Where the thumb is, from where it landed: -1..1, right and up the pad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thumb {
    pub touching: bool,
    pub x: f64,
    pub y: f64,
    /// Calibrated airspeed to hold, m/s.
    pub speed: f64,
    /// On the runway: take off.
    pub go: bool,
    /// The nose comes up by itself when it is time: somebody with a remote has a thumb for only one thing.
    pub lifts: bool,
    /// Faster than the circuit asks for by this much, m/s.
    pub faster: f64,
}

pub const SPEED_START: f64 = 400.0 * KT;
pub const SPEED_STEP: f64 = 50.0 * KT;
pub const SPEED_RANGE: (f64, f64) = (200.0 * KT, 650.0 * KT);

const LEAN: f64 = 75.0;
const STEEPEST: f64 = 55.0;
/// The jet never pulls harder than this for a thumb.
const GENTLE: f64 = 6.0;

/// Turns a thumb into a stick. It remembers the climb it is holding.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ThumbPilot {
    climb: f64,
}

impl ThumbPilot {
    pub fn new(jet: &Jet) -> ThumbPilot {
        ThumbPilot { climb: jet.vel.elevation().clamp(-deg(STEEPEST), deg(STEEPEST)) }
    }

    pub fn stick(&mut self, thumb: &Thumb, jet: &Jet) -> Stick {
        let (x, y) = if thumb.touching { (thumb.x, thumb.y) } else { (0.0, 0.0) };
        // Sliding down the pad is pulling the stick back, as on a controller.
        let wanted = if thumb.touching { self.climb - y * deg(14.0) * DT } else { approach(self.climb, 0.0, deg(8.0) * DT) };
        // Never far from the climb the jet has, or it would go on turning after the thumb has stopped.
        let climb = jet.vel.elevation();
        self.climb = wanted.clamp(climb - deg(10.0), climb + deg(10.0)).clamp(-deg(STEEPEST), deg(STEEPEST));

        let bank = jet.lift_bank();
        // Hold the climb against gravity, and correct what is left of the error in about a second.
        let correction = 1.2 * jet.tas() / G0 * (self.climb - climb);
        let g = (cos(climb) + correction.clamp(-1.0, 3.0)) / cos(bank).max(0.25);
        Stick {
            g: Some(if cos(bank) > 0.0 { g.min(GENTLE) } else { 1.0 }),
            roll: roll_to(jet, deg(LEAN) * x),
            power: Power::Speed(thumb.speed),
            ..Default::default()
        }
    }
}
