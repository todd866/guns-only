//! Automatic ground avoidance: it takes the jet at the last moment that a pull still clears the
//! ground, flies it just clear, and gives it back.
//!
//! Every tick it imagines letting go now: roll upright, pull, climb away. While that escape clears
//! the ground there is no need to act, however low the jet is. When it no longer would, the escape is
//! flown. Over a wood the ground is the tops of the trees, so the margin is height above those.

use crate::land::Land;
use guns_core::math::{G0, atan2, cos, sin};
use guns_core::units::deg;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick, corner_speed};

/// Least height above the ground the escape may pass before it has to be flown, metres. It is taken at
/// the jet's middle: a wing tip hangs nearly seven metres below that in a steep bank.
const MARGIN: f64 = 7.0;
/// It gives the jet back once the escape would clear by this much more.
const RELIEF: f64 = 3.0;
const PULL: f64 = 7.0;
/// Steepness the escape is imagined to settle at. It is flown no steeper than the land asks.
const CLIMB: f64 = 35.0;
/// Least climb it hands the jet back in.
const AWAY: f64 = 1.5;
/// How far ahead the escape is imagined.
const SECONDS: f64 = 12.0;
const STEP: f64 = 0.1;
/// Bank inside which the escape pulls, radians.
const UPRIGHT: f64 = 1.05;
/// How the jet answers, seconds: nothing, then most of the way in one of these.
const DELAY: f64 = 0.22;
const LAG: f64 = 0.4;
const SLOW_LAG: f64 = 0.5;
/// Fastest it rolls, radians a second, at the speed where the ailerons do all they can, m/s; slower, it is less.
/// How long a roll takes to begin or to turn round. And fastest a pull builds, g a second.
const ROLL: f64 = 3.6;
const ROLLS_BEST: f64 = 230.0;
const ROLL_LAG: f64 = 0.12;
const ONSET: f64 = 24.0;
/// How far round a building to keep, metres: half a wing, and what a tenth of a second skips.
const WALL: f64 = 16.0;
/// How far out the imagined escape may be, in seconds of closing with the land.
const DOUBT: f64 = 0.15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Safety {
    /// Seconds it has been flying the jet.
    pub flying: Option<f64>,
    /// The climb that clears the land ahead, radians.
    climb: f64,
    /// Least height the escape clears the land by.
    least: f64,
}

impl Safety {
    /// Decide whether to fly this tick. `held_off` is the pilot insisting.
    pub fn watch(&mut self, jet: &Jet, land: &dyn Land, held_off: bool) {
        if held_off {
            self.flying = None;
            return;
        }
        self.least = clearance(jet, land);
        self.flying = match self.flying {
            None => (self.least < MARGIN).then_some(0.0),
            Some(_) if jet.vel.elevation() > self.climb - deg(1.0) && self.least > MARGIN + RELIEF => None,
            Some(t) => Some(t + DT),
        };
        if self.flying.is_some() {
            self.climb = climb_needed(jet, land);
        }
    }

    /// The escape itself.
    pub fn stick(&self, jet: &Jet) -> Stick {
        let short = self.climb - jet.vel.elevation();
        let pull = if jet.lift_bank().abs() > UPRIGHT {
            // Until the canopy points up, a pull only makes things worse.
            0.7
        } else if self.least < MARGIN {
            PULL
        } else {
            // Out of danger: ease off as the climb comes.
            (1.0 + short / deg(1.0)).clamp(0.7, PULL)
        };
        Stick { roll: roll_to(jet, 0.0), g: Some(pull), power: Power::Speed(corner_speed(jet)), ..Default::default() }
    }
}

/// The least climb that carries the jet over everything in the next few seconds.
fn climb_needed(jet: &Jet, land: &dyn Land) -> f64 {
    let mut steepest = deg(AWAY);
    let speed = jet.vel.flat().length();
    for i in 1..=60 {
        let ahead = jet.vel.flat() * (i as f64 * STEP);
        let (east, north) = (jet.pos.x + ahead.x, jet.pos.z + ahead.z);
        let top = land.height(east, north).max(land.roof(east, north, WALL)) + MARGIN + 2.0 * RELIEF;
        steepest = steepest.max(atan2(top - jet.pos.y, speed * (i as f64 * STEP).max(1.0)));
    }
    steepest.min(deg(CLIMB))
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
    let (mut pos, mut vel, mut up) = (jet.pos, jet.vel, jet.lift_up);
    // The wings and the pull start from what they are doing now, and take a moment to do as they are told.
    let (mut bank, mut pull) = (jet.lift_bank(), jet.lift_g);
    let (mut rate, fastest) = (jet.rates.x, ROLL * (jet.cas() / ROLLS_BEST).min(1.0));
    let lag = if jet.cas() < 130.0 { SLOW_LAG } else { LAG };
    // What a pull gives falls with the square of the speed. Count on most of it.
    let pull_per_speed = 0.85 * jet.pull_available() / (speed * speed).max(1.0);
    let mut before = pos.y - land.height(pos.x, pos.z);
    let mut least = before.min(pos.y - land.roof(pos.x, pos.z, WALL));
    let mut closing = 0.0f64;
    let mut t = 0.0;
    while t < SECONDS {
        // Finely while it takes hold, which decides everything close to the ground.
        let step = if t < 1.5 { 0.5 * STEP } else { STEP };
        let v = vel.length().max(1.0);
        let along = vel * (1.0 / v);
        up = up.reject(along).unit_or(up);
        // Whatever roll there is goes on until the ailerons are over.
        let wish = if t > DELAY { (-bank / lag).clamp(-fastest, fastest) } else { rate };
        rate += (wish - rate) * (step / ROLL_LAG).min(1.0);
        bank += rate * step;
        if t > DELAY {
            let most = (pull_per_speed * v * v).min(PULL);
            let wanted = if bank.abs() > UPRIGHT {
                0.7
            } else if along.y < sin(deg(CLIMB)) {
                most
            } else {
                (1.0 - along.y * along.y).sqrt()
            };
            pull += ((wanted - pull) * step / lag).clamp(-ONSET * step, ONSET * step);
        }
        let lift = (up * cos(bank) + up.cross(along) * sin(bank)) * (G0 * pull);
        // The engines hold the speed in a climb; a dive adds to it.
        let gravity = if along.y > 0.0 { V3::UP.reject(along) } else { V3::UP };
        vel += (lift - gravity * G0) * step;
        pos += vel * step;
        t += step;
        // The faster the land comes up, the more a moment's error costs. Flying level just above it,
        // however low, costs nothing.
        let above = pos.y - land.height(pos.x, pos.z);
        closing = closing.max((before - above) / step);
        before = above;
        // A wall comes up all at once and says nothing about how fast the ground does.
        let over = pos.y - land.roof(pos.x, pos.z, WALL);
        least = least.min(above - DOUBT * closing).min(over);
    }
    least
}
