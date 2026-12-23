//! An aircraft on the end of a bar.
//!
//! The bar is hinged at both ends. Its far end turns the nose wheel to point along it, so the nose goes where the bar pulls it,
//! and the main wheels roll after the nose without ever sliding. From that alone it follows late, cuts the corner and swings
//! its tail the other way, and backwards it wants to fold up. The bar has a little play in it: take it up with a jerk and it
//! bangs.

use super::Car;
use guns_core::math::{approach, atan2, cos, sin, sin_cos, sq, wrap_pi};
use guns_core::{DT, V3, v3};

/// Sizes of what is towed, metres, and its weight.
#[derive(Debug, PartialEq)]
pub struct Load {
    /// From its middle to the nose wheel and to the main wheels.
    pub nose: f64,
    pub main: f64,
    pub weight: f64,
    pub bar: f64,
    /// The furthest that its nose wheel may be turned.
    pub most: f64,
}

pub static RAPTOR: Load = Load { nose: 5.25, main: -0.86, weight: 20_500.0, bar: 4.4, most: 1.05 };

/// Play in the bar, metres each way, and how stiff it is beyond that.
const PLAY: f64 = 0.03;
const STIFF: f64 = 420_000.0;
const DAMPED: f64 = 46_000.0;
/// Share of its weight that holds it back as it rolls, and what the brakes in its cockpit can do, m/s2.
const ROLLS: f64 = 0.014;
const BRAKES: f64 = 2.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Towed {
    /// Between the main wheels, east and north.
    pub at: [f64; 2],
    pub heading: f64,
    /// Of the nose wheel along its own way, m/s.
    pub speed: f64,
    /// The nose wheel, right of straight, radians.
    pub wheel: f64,
    /// The bar is on. Without it nothing holds it but its own weight and what is under the wheels.
    pub hooked: bool,
    /// Pushed against one end of the play or the other, or neither.
    side: i8,
    /// How hard the bar banged in this tick, m/s.
    pub bang: f64,
    /// Newtons in the bar: pulling is more than nothing.
    pub strain: f64,
}

impl Towed {
    pub fn place(&self, load: &Load, right: f64, ahead: f64) -> [f64; 2] {
        let (s, c) = sin_cos(self.heading);
        let ahead = ahead - load.main;
        [self.at[0] + s * ahead + c * right, self.at[1] + c * ahead - s * right]
    }
    fn nose(&self, load: &Load) -> [f64; 2] {
        self.place(load, 0.0, load.nose)
    }

    /// Straight behind a car, with the bar just tight.
    pub fn behind(car: &Car, load: &Load) -> Towed {
        let heading = car.att.forward().heading();
        let hook = hook(car);
        let (s, c) = sin_cos(heading);
        let back = load.bar + load.nose - load.main;
        Towed { at: [hook.x - s * back, hook.z - c * back], heading, speed: 0.0, wheel: 0.0, hooked: true, side: 0, bang: 0.0, strain: 0.0 }
    }

    /// One tick, before the car's own. `held` is how much of its brakes are on, 0..1, and `slope` what the ground does to it
    /// along its nose, m/s2. Returns what the bar does to the car.
    pub fn step(&mut self, load: &Load, car: &Car, held: f64, slope: f64) -> Option<(V3, V3)> {
        self.bang = 0.0;
        let hook = hook(car);
        let n = self.nose(load);
        let d = [hook.x - n[0], hook.z - n[1]];
        let long = (sq(d[0]) + sq(d[1])).sqrt().max(0.1);
        let bar = atan2(d[0], d[1]);
        let mut pull = 0.0;
        if self.hooked {
            // Pushed from behind, the wheel still points along the bar.
            let mut wheel = wrap_pi(bar - self.heading);
            if wheel.abs() > core::f64::consts::FRAC_PI_2 {
                wheel = wrap_pi(wheel + core::f64::consts::PI);
            }
            self.wheel = wheel.clamp(-load.most * 1.3, load.most * 1.3);
            let arm = hook - car.pos;
            let v = car.vel + car.spin.cross(arm);
            let along = [d[0] / long, d[1] / long];
            let closing = v.x * along[0] + v.z * along[1] - self.speed * cos(bar - self.heading - self.wheel);
            let stretch = long - load.bar;
            let side = if stretch > PLAY { 1 } else if stretch < -PLAY { -1 } else { 0 };
            if side != 0 && side != self.side {
                self.bang = closing.abs();
            }
            if side != 0 {
                self.side = side;
                let over = stretch - PLAY * f64::from(side);
                pull = (STIFF * over + DAMPED * closing).clamp(-140_000.0, 140_000.0);
                if pull * f64::from(side) < 0.0 {
                    pull = 0.0;
                }
            }
        } else {
            self.wheel = approach(self.wheel, 0.0, 0.3 * DT);
        }
        self.strain = pull;
        self.speed += (pull / load.weight * cos(bar - self.heading - self.wheel) + slope) * DT;
        let holds = (ROLLS * guns_core::math::G0 * if self.hooked { 1.0 } else { 0.35 } + held * BRAKES) * DT;
        self.speed = approach(self.speed, 0.0, holds);
        // The nose goes along its wheel, and the main wheels along the nose.
        let back = load.nose - load.main;
        let ahead = self.speed * cos(self.wheel);
        self.heading = wrap_pi(self.heading + self.speed * sin(self.wheel) / back * DT);
        let (s, c) = sin_cos(self.heading);
        self.at = [self.at[0] + s * ahead * DT, self.at[1] + c * ahead * DT];
        // The bar is on a hinge, so it pulls along itself and at the height of the hook.
        self.hooked.then(|| (v3(-d[0] / long, 0.0, -d[1] / long) * pull, hook))
    }
}

/// Where the hook of a car is: at its back.
pub fn hook(car: &Car) -> V3 {
    car.place(0.0, 0.55, -car.make.tail - 0.12)
}
