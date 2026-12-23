//! Flying with two controls: a heading, by leaning or by pointing, and a speed. Height is kept.

use crate::circuit::Guide;
use crate::flight::Intent;
use guns_core::math::{G0, approach, atan2, wrap_pi};
use guns_core::units::{KT, deg};
use guns_flight::{Jet, Stick};

/// Bank of a turn made by somebody with two controls, degrees.
pub const LEAN: f64 = 52.0;
/// How fast a held key moves the speed, knots a second.
const QUICKER: f64 = 14.0;

#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// Calibrated airspeed asked for, and what the throttle spans, knots.
    pub pace: f64,
    pub span: (f64, f64),
    /// The lean that a key has got to, -1..1.
    pub lean: f64,
}

/// Fly level at this bank, height and speed in knots.
pub fn level(jet: &Jet, height: f64, bank: f64, knots: f64) -> Stick {
    let climb = ((height - jet.pos.y) / (7.0 * jet.vel.length().max(50.0))).clamp(-deg(7.0), deg(7.0));
    Stick { roll: crate::safety::roll_to(jet, bank), ..Guide { bank, climb, speed: knots * KT }.stick(jet, 0.0, 0.0) }
}

/// Bank that brings the jet round to a compass heading, and no more than `most` degrees of it.
pub fn toward(jet: &Jet, heading: f64, most: f64) -> f64 {
    let aside = wrap_pi(heading - jet.vel.heading());
    atan2(jet.tas() * 0.9 * aside, G0).clamp(-deg(most), deg(most))
}

impl Held {
    pub fn new(pace: f64, span: (f64, f64)) -> Held {
        Held { pace, span, lean: 0.0 }
    }

    /// What the player's hands come to, one tick at a time.
    pub fn fly(&mut self, intent: &Intent, jet: &Jet, height: f64, dt: f64) -> Stick {
        let (bank, power) = match intent {
            Intent::Lean(l) => {
                self.lean = approach(self.lean, l.right.clamp(-1.0, 1.0), dt / 0.45);
                (deg(LEAN) * self.lean, l.power)
            }
            Intent::Ring(r) => {
                let bank = toward(jet, r.heading, LEAN);
                self.lean = bank / deg(LEAN);
                (bank, r.power * 0.6)
            }
            // Nobody there.
            _ => (0.0, 0.0),
        };
        self.pace = (self.pace + power.clamp(-1.0, 1.0) * QUICKER * dt).clamp(self.span.0, self.span.1);
        level(jet, height, bank, self.pace)
    }
}
