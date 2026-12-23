//! One small turbojet: a shaft that takes its time, and a burner behind it.

use super::data::{engine::*, table};
use guns_core::math::{approach, lerp, pow, smoothstep};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Engine {
    /// Shaft speed, a share of full.
    pub speed: f64,
    /// How much of the burner is alight, 0..1.
    pub burner: f64,
    /// Seconds the burner has been asked for and not yet lit.
    pub(super) waits: f64,
    pub works: bool,
}

/// At sea level on a standard day.
const DENSE: f64 = 1.225;

impl Engine {
    pub fn idling() -> Engine {
        Engine { speed: IDLE, burner: 0.0, waits: 0.0, works: true }
    }

    /// The shaft speed that a lever asks for. Engine speed goes up evenly with the lever, so most of the push is in the
    /// last third of it.
    fn asked(lever: f64) -> f64 {
        lerp(IDLE, 1.0, lever.clamp(0.0, 1.0))
    }
    pub fn lever(&self) -> f64 {
        (self.speed - IDLE) / (1.0 - IDLE) + self.burner
    }

    /// Set it to give this much, lb, at once.
    pub fn settle(&mut self, thrust: f64, mach: f64, density: f64) {
        (self.burner, self.waits) = (0.0, 0.0);
        let full = Engine { speed: 1.0, ..*self }.thrust(mach, density);
        let share = thrust / full.max(1.0);
        let (mut low, mut high) = (IDLE, 1.0);
        for _ in 0..30 {
            let middle = 0.5 * (low + high);
            if table(&SHARE, middle) < share { low = middle } else { high = middle }
        }
        self.speed = 0.5 * (low + high);
    }

    /// A lever below nothing has shut it down.
    pub fn step(&mut self, lever: f64, dt: f64) {
        if !self.works || lever < 0.0 {
            // The air keeps it turning.
            self.speed = approach(self.speed, 0.18, 0.12 * dt);
            (self.burner, self.waits) = (0.0, 0.0);
            return;
        }
        let (slow, quick) = UP;
        let rate = if Engine::asked(lever) > self.speed { lerp(slow, quick, smoothstep(self.speed, IDLE, 0.80)) } else { DOWN };
        self.speed = approach(self.speed, Engine::asked(lever), rate * dt);
        if lever > 1.02 && self.speed > 0.97 {
            self.waits += dt;
            if self.waits > LIGHTS {
                self.burner = approach(self.burner, (lever - 1.0).clamp(0.25, 1.0), dt / 0.7);
            }
        } else {
            self.waits = 0.0;
            self.burner = approach(self.burner, 0.0, dt / 0.3);
        }
    }

    /// Pounds.
    pub fn thrust(&self, mach: f64, density: f64) -> f64 {
        let thin = |power: f64| pow(density / DENSE, power);
        let dry = 0.5 * table(&DRY, mach) * thin(THIN.0);
        let lit = 0.5 * table(&BURNING, mach) * thin(THIN.1);
        dry * table(&SHARE, self.speed) + self.burner * (lit - dry).max(0.0)
    }

    /// Fuel, pounds an hour.
    pub fn flow(&self, mach: f64, density: f64) -> f64 {
        if !self.works || self.speed < 0.4 {
            return 0.0;
        }
        let thin = density / DENSE;
        let dry = Engine { burner: 0.0, ..*self }.thrust(mach, density);
        0.5 * IDLE_FLOW * thin.max(0.35) + FLOW * dry + self.burner * (0.5 * BURNER_FLOW * (1.0 + 0.55 * mach) * thin - FLOW * dry).max(0.0)
    }
}
