//! What the engine does, for the ear and the dials. The car itself is pushed by numbers and has no gears; here it has.

use guns_core::math::{lag, lerp};
use guns_flight::car::Car;

#[derive(Clone, Copy, Debug)]
pub struct Motor {
    gear: usize,
    /// Turns a second.
    pub revs: f64,
    pub work: f64,
    /// Seconds since it changed gear.
    since: f64,
}

/// The fastest in each gear, m/s, and turns a second when idle and at the most.
pub struct Box {
    gears: &'static [f64],
    pub idle: f64,
    pub most: f64,
}
pub static TUGS: Box = Box { gears: &[4.5, 12.0], idle: 11.0, most: 40.0 };
pub static TRUCKS: Box = Box { gears: &[7.0, 12.5, 19.0, 28.0, 46.0], idle: 11.5, most: 78.0 };

impl Motor {
    pub fn new(b: &Box) -> Motor {
        Motor { gear: 0, revs: b.idle, work: 0.0, since: 9.0 }
    }

    /// Once for each picture.
    pub fn follow(&mut self, b: &Box, car: &Car, dt: f64) {
        self.since += dt;
        self.work += (car.push - self.work) * lag(dt, 0.08);
        let share = car.speed().abs() / b.gears[self.gear];
        if self.since > 0.7 {
            // With a heavy foot it holds on to a gear for longer.
            if share > 0.55 + 0.38 * self.work && self.gear + 1 < b.gears.len() {
                (self.gear, self.since) = (self.gear + 1, 0.0);
            } else if share < 0.30 + 0.12 * self.work && self.gear > 0 {
                (self.gear, self.since) = (self.gear - 1, 0.0);
            }
        }
        // Wheels that spin let it run away, and it slips a little as it sets off.
        let spins = car.wheels[2..].iter().map(|w| (w.asked - 1.0).clamp(0.0, 1.0)).fold(0.0, f64::max) * self.work;
        let share = (car.speed().abs() / b.gears[self.gear]).max(0.32 * self.work).max(0.75 * spins).min(1.05);
        self.revs += (lerp(b.idle, b.most, share) - self.revs) * lag(dt, 0.10);
    }
}
