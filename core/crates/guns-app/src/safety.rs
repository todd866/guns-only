//! Automatic ground avoidance: it takes the jet at the last moment that a pull still clears the
//! ground, flies it up, and gives it back.
//!
//! Every tick it imagines letting go now: roll upright, pull, climb away. While that escape clears
//! the ground by a margin there is no need to act. When it no longer would, the escape is flown.

use crate::land::Land;
use guns_core::math::{G0, sin};
use guns_core::units::deg;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick, corner_speed};

/// Least height above the ground the escape may pass before it has to be flown, metres.
const MARGIN: f64 = 45.0;
/// It gives the jet back once the escape would clear by this much more.
const RELIEF: f64 = 60.0;
const PULL: f64 = 7.0;
/// Steepness the escape settles at, degrees.
const CLIMB: f64 = 35.0;
/// How far ahead the escape is imagined.
const SECONDS: f64 = 12.0;
const STEP: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Safety {
    /// Seconds it has been flying the jet.
    pub flying: Option<f64>,
}

impl Safety {
    /// Decide whether to fly this tick. `held_off` is the pilot insisting.
    pub fn watch(&mut self, jet: &Jet, land: &dyn Land, held_off: bool) {
        if held_off {
            self.flying = None;
            return;
        }
        self.flying = match self.flying {
            None => (clearance(jet, land) < MARGIN).then_some(0.0),
            Some(t) if t > 0.5 && jet.vel.y > 0.0 && clearance(jet, land) > MARGIN + RELIEF => None,
            Some(t) => Some(t + DT),
        };
    }

    /// The escape itself.
    pub fn stick(jet: &Jet) -> Stick {
        let upright = jet.lift_bank().abs() < deg(60.0);
        let climbing = jet.vel.unit().y >= sin(deg(CLIMB));
        Stick {
            roll: roll_to(jet, 0.0),
            // Until the canopy points up, a pull only makes things worse.
            g: Some(if upright && !climbing { PULL } else { 0.7 }),
            power: Power::Speed(corner_speed(jet)),
            ..Default::default()
        }
    }
}

/// Aileron that rolls to a bank about the flight path and stops there.
pub fn roll_to(jet: &Jet, bank: f64) -> f64 {
    let error = guns_core::math::wrap_pi(bank - jet.lift_bank());
    (1.5 * error - 0.25 * jet.rates.x).clamp(-1.0, 1.0)
}

/// Least height above the ground along the escape, if it began now.
fn clearance(jet: &Jet, land: &dyn Land) -> f64 {
    let speed = jet.vel.length();
    // Nothing within reach comes near: do not spend time on it. A dive needs a radius to pull out and
    // the time to roll upright first.
    let above = jet.pos.y - land.ceiling(jet.pos.x, jet.pos.z, speed * SECONDS * 1.3);
    if above > speed * speed / (2.0 * G0) + 5.0 * speed {
        return above;
    }
    let roll_rate = deg(if jet.cas() < 130.0 { 80.0 } else { 130.0 });
    let turning = 0.35 + (jet.lift_bank().abs() - deg(30.0)).max(0.0) / roll_rate;
    let (mut pos, mut vel, mut up) = (jet.pos, jet.vel, jet.lift_up);
    // What a pull gives falls with the square of the speed. Count on most of it.
    let pull_per_speed = 0.85 * jet.pull_available() / (speed * speed).max(1.0);
    let mut least = pos.y - land.height(pos.x, pos.z);
    let mut t = 0.0;
    while t < SECONDS {
        let v = vel.length().max(1.0);
        let along = vel * (1.0 / v);
        up = up.reject(along).unit_or(up);
        let lift = if t < turning {
            jet.att.up() * G0
        } else if along.y < sin(deg(CLIMB)) {
            up * (G0 * (pull_per_speed * v * v).min(PULL))
        } else {
            up * (G0 * (1.0 - along.y * along.y).sqrt())
        };
        // The engines hold the speed in a climb; a dive adds to it.
        let gravity = if along.y > 0.0 { V3::UP.reject(along) } else { V3::UP };
        vel += (lift - gravity * G0) * STEP;
        pos += vel * STEP;
        least = least.min(pos.y - land.height(pos.x, pos.z));
        t += STEP;
    }
    least
}
