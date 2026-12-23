//! Somebody who can fly it: asked for a nose, a climb, a bank or a speed, he moves the same stick, pedals and throttle
//! that a player has, and can do no more with them. It helps a player who points with one thumb, and flies the tests.

use super::{Cub, Hands, data, stands};
use guns_core::DT;
use guns_core::math::{G0, asin, wrap_pi};
use guns_core::units::deg;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arm {
    /// Stick, pedal and throttle that have turned out to be needed.
    pull: f64,
    foot: f64,
    power: f64,
    /// How much more angle it has turned out to need than its speed says: power on the wing, the ground near by, a gust.
    more: f64,
    begun: bool,
}

impl Arm {
    fn begin(&mut self, h: &Hands) {
        if !self.begun {
            *self = Arm { pull: h.pull, foot: h.yaw, power: h.throttle, more: 0.0, begun: true };
        }
    }

    /// Holds the nose at an angle.
    pub fn nose(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(h);
        // The slower the air goes over the tail, the less the stick does. Power blows on it.
        let over = 0.55 * c.tas() + 0.45 * (c.tas() * c.tas() + 0.60 * c.thrust.max(0.0)).sqrt();
        let firm = (26.0 / over.max(12.0)).clamp(0.4, 1.8);
        let firm = firm * firm.min(1.0);
        let short = wanted - c.att.heading_pitch_bank().1;
        let asked = self.pull + firm * (2.4 * short - 0.75 * c.rates.y);
        // What the ground holds up does not teach him anything.
        if asked.abs() < 0.9 && !(c.on_ground() && c.tas() < 17.0) {
            self.pull = (self.pull + 1.6 * short * firm * DT).clamp(-1.0, 1.0);
        }
        h.pull = asked.clamp(-1.0, 1.0);
    }

    /// Flies a rate of climb, m/s, but never so slowly that the wing lets go.
    pub fn climb(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(h);
        let speed = c.tas().max(10.0);
        let bank = c.att.heading_pitch_bank().2;
        // What the wing needs at this speed to carry it, and a little more in a turn.
        let press = 0.5 * c.air().density * speed * speed * data::AREA;
        let lift = c.mass * G0 * (1.0 + 0.5 * bank * bank) / press;
        let needs = (lift - 0.5 * data::wing::FLAP_LIFT * c.surfaces.flaps) / data::wing::SLOPE + data::wing::NO_LIFT - data::wing::SET;
        let short = (wanted - c.vel.y).clamp(-3.0, 3.0);
        self.more = (self.more + 0.030 * short * DT).clamp(deg(-6.0), deg(5.0));
        let path = asin((wanted / speed).clamp(-0.5, 0.5)) + 0.8 * short / speed;
        self.nose(c, h, path + (needs + self.more).min(deg(12.5)));
    }

    pub fn bank(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(h);
        let bank = c.att.heading_pitch_bank().2;
        h.roll = (2.2 * (wanted - bank) - 0.7 * c.rates.x).clamp(-1.0, 1.0);
        // Feet: what the turn needs, and the ball back in the middle.
        let turn = G0 * bank.clamp(-1.0, 1.0) / c.tas().max(15.0);
        self.foot = (self.foot + 1.6 * c.beta() * DT).clamp(-0.7, 0.7);
        h.yaw = (self.foot + 1.5 * c.beta() - 1.1 * (c.rates.z - turn) + 0.30 * h.roll).clamp(-1.0, 1.0);
    }

    /// Holds a speed through the air with the throttle.
    pub fn speed(&mut self, c: &Cub, h: &mut Hands, wanted: f64) {
        self.begin(h);
        let short = wanted - c.tas();
        self.power = (self.power + 0.05 * short * DT).clamp(0.0, 1.0);
        h.throttle = (self.power + 0.14 * short + 0.05 * (c.vel.y.max(-3.0) * 0.3)).clamp(0.0, 1.0);
    }

    /// On its wheels: keeps it pointing at a heading with the pedals, and with one brake if that is not enough. `slow` is
    /// how much of both brakes besides.
    pub fn roll_out(&mut self, c: &Cub, h: &mut Hands, heading: f64, slow: f64) {
        self.begin(h);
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
