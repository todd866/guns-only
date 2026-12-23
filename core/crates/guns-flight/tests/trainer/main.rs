//! The trainer against published figures, and scripted people flying it.
//!
//! `cargo test -p guns-flight --test trainer -- --nocapture figures` prints the table.

mod figures;
mod flying;

use guns_core::math::{G0, lag};
use guns_core::units::{FT, KT, deg, to_deg};
use guns_core::{DT, V3, v3};
use guns_flight::Atmosphere;
use guns_flight::helo::Under;
use guns_flight::trainer::*;

pub fn plain(_: V3) -> Under {
    Under::level(0.0)
}
pub fn far_below(_: V3) -> Under {
    Under::level(-20_000.0)
}
pub fn still(_: V3) -> V3 {
    V3::ZERO
}
pub fn ticks(seconds: f64) -> usize {
    (seconds / DT) as usize
}

pub const NONE: Help = Help { damp: false, trim: false };
pub const ALL: Help = Help { damp: true, trim: true };

/// In level flight at a true airspeed, weighing this much.
pub fn level(pounds: f64, feet: f64, tas: f64, flaps: f64, gear: bool) -> Trainer {
    along(pounds, feet, V3::FORWARD * tas, flaps, gear)
}
pub fn along(pounds: f64, feet: f64, vel: V3, flaps: f64, gear: bool) -> Trainer {
    let start = Start { pos: v3(0.0, feet * FT, 0.0), vel, bank: 0.0, fuel_lb: pounds - 7_750.0, flaps, gear };
    Trainer::new(start, V3::ZERO, Atmosphere::Standard, NONE)
}
/// Standing at the end of a runway.
pub fn standing(pounds: f64) -> Trainer {
    let start = Start { pos: v3(0.0, STANDS - 0.05, 0.0), vel: V3::ZERO, bank: 0.0, fuel_lb: pounds - 7_750.0, flaps: 0.6, gear: true };
    Trainer::new(start, V3::ZERO, Atmosphere::Standard, NONE)
}

/// A pilot with an ordinary arm, who knows how hard he has to pull for a load at this speed, sees what he gets, and puts
/// the rest right slowly.
#[derive(Default)]
pub struct Arm {
    pull: f64,
    felt: f64,
}

impl Arm {
    /// The force for a load, or less where the gauge says that there is no more to be had.
    pub fn load(&mut self, t: &Trainer, g: f64, most: f64) -> f64 {
        self.felt += (t.g - self.felt) * lag(DT, 0.12);
        let press = 0.5 * t.air().density * t.tas() * t.tas() * data::AREA;
        let each = data::feel::WEIGHT + 6.5 * data::feel::SPRING * t.mass() * G0 / press.max(1.0);
        let over = (t.gauge() - most).max(0.0);
        self.pull = (self.pull + ((g - self.felt) * 0.35 * each - 60.0 * over) * DT).clamp(-20.0, 30.0);
        // He follows the nose with his eyes, and eases off as it swings.
        let turning = t.rates.y - G0 * (self.felt - 1.0) / t.vel.length().max(40.0);
        let force = (g - 1.0) * each + self.pull - 9.0 * turning - 30.0 * over;
        (force / if force > 0.0 { data::feel::PULL } else { data::feel::PUSH }).clamp(-1.0, 1.0)
    }
    /// The force for a climb angle.
    pub fn path(&mut self, t: &Trainer, climb: f64) -> f64 {
        let now = t.vel.elevation();
        let g = guns_core::math::cos(now) + (climb - now) * t.vel.length() / G0 * 0.6;
        self.load(t, g.clamp(0.0, 2.5), 0.95)
    }
}
pub fn to_bank(t: &Trainer, bank: f64) -> f64 {
    let (_, _, now) = t.att.heading_pitch_bank();
    (1.1 * guns_core::math::wrap_pi(bank - now) - 0.35 * t.rates.x).clamp(-1.0, 1.0)
}

pub fn knots(v: f64) -> f64 {
    v / KT
}
pub fn rad(d: f64) -> f64 {
    deg(d)
}
