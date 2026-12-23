//! Somebody who can fly it: asked for a nose, a climb, a bank or a speed, he moves the same stick, pedals and throttle
//! that a player has, and can do no more with them. It helps a player who points with one thumb, and flies the tests.

use super::{Cub, Hands, stands};
use guns_core::DT;
use guns_core::math::{G0, asin, lag, wrap_pi};
use guns_core::units::deg;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    /// Stick, pedal and throttle that have turned out to be needed.
    pull: f64,
    foot: f64,
    power: f64,
    /// Angle to the air lately: what lies between the nose and the path.
    angle: f64,
    begun: bool,
}

impl Arm {
    fn begin(&mut self, c: &Cub, h: &Hands) {
        if !self.begun {
            *self = Arm { pull: h.pull, foot: h.yaw, power: h.throttle, angle: c.alpha(), begun: true };
        }
        self.angle += (c.alpha() - self.angle) * lag(DT, 0.35);
    }

    /// Holds the nose at an angle.
    pub fn nose(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(c, h);
        // The slower it goes, the less the stick does.
        let firm = (26.0 / c.tas().max(12.0)).clamp(0.5, 1.8);
        let short = wanted - c.att.heading_pitch_bank().1;
        self.pull = (self.pull + 1.6 * short * firm * DT).clamp(-1.0, 1.0);
        h.pull = (self.pull + firm * (2.4 * short - 0.75 * c.rates.y)).clamp(-1.0, 1.0);
    }

    /// Flies a rate of climb, m/s, but never so slowly that the wing lets go.
    pub fn climb(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(c, h);
        let speed = c.tas().max(10.0);
        let most = deg(12.5);
        let path = asin(((wanted + 1.5 * (wanted - c.vel.y)) / speed).clamp(-0.5, 0.5));
        let bank = c.att.heading_pitch_bank().2;
        // A turn needs a little more.
        let more = 0.5 * bank * bank * self.angle.max(0.0);
        self.nose(c, h, path + (self.angle + more).min(most));
    }

    pub fn bank(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(c, h);
        let bank = c.att.heading_pitch_bank().2;
        h.roll = (2.2 * (wanted - bank) - 0.7 * c.rates.x).clamp(-1.0, 1.0);
        // Feet: what the turn needs, and the ball back in the middle.
        let turn = G0 * bank.clamp(-1.0, 1.0) / c.tas().max(15.0);
        self.foot = (self.foot + 1.6 * c.beta() * DT).clamp(-0.7, 0.7);
        h.yaw = (self.foot + 1.5 * c.beta() - 1.1 * (c.rates.z - turn) + 0.30 * h.roll).clamp(-1.0, 1.0);
    }

    /// Holds a speed through the air with the throttle.
    pub fn speed(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(c, h);
        let short = wanted - c.tas();
        self.power = (self.power + 0.05 * short * DT).clamp(0.0, 1.0);
        h.throttle = (self.power + 0.14 * short + 0.05 * (c.vel.y.max(-3.0) * 0.3)).clamp(0.0, 1.0);
    }

    /// On its wheels: keeps it pointing at a heading with the pedals, and with one brake if that is not enough. `slow` is
    /// how much of both brakes besides.
    pub fn roll_out(&mut self, c: &Cub, h: &mut Hands, heading: f64, slow: f64) {
        self.begin(c, h);
        let (now, _, bank) = c.att.heading_pitch_bank();
        let off = wrap_pi(heading - now);
        let need = 5.0 * off - 2.2 * c.rates.z;
        h.yaw = need.clamp(-1.0, 1.0);
        h.roll = (-2.0 * bank).clamp(-1.0, 1.0);
        let one = (0.5 * (need.abs() - 0.8)).clamp(0.0, 0.35);
        h.brakes = if need > 0.0 { [slow, (slow + one).min(1.0)] } else { [(slow + one).min(1.0), slow] };
        (self.foot, self.pull) = (0.0, h.pull);
    }

    /// The last few metres: less and less sink with the power off, until it will not fly any more and all three wheels
    /// touch. `high` is how far the wheels are above the ground.
    pub fn hold_off(&mut self, c: &Cub, h: &mut Hands, high: f64) {
        let sink = (-0.50 * (high - 0.45)).clamp(-2.2, 0.20);
        self.climb(c, h, sink);
        if c.att.heading_pitch_bank().1 > stands().1 + deg(0.5) {
            self.nose(c, h, stands().1 + deg(0.5));
        }
    }
}
