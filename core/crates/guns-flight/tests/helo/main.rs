//! The helicopter against published figures, and scripted people flying it.
//!
//! `cargo test -p guns-flight --test helo -- --nocapture figures` prints the table.

mod by_hand;
mod figures;
mod flying;
mod jobs;
mod law;

use guns_core::units::{KT, LB};
use guns_core::{DT, Rng, V3, v3};
use guns_flight::Atmosphere;
use guns_flight::helo::*;

pub const FUEL: f64 = 2_000.0 * LB;

pub fn start(pounds: f64, height: f64, knots: f64) -> Start {
    let cargo = pounds * LB - data::EMPTY_KG - data::CREW_KG - FUEL;
    Start { pos: v3(0.0, height, 0.0), vel: V3::FORWARD * (knots * KT), heading: 0.0, cargo, fuel: FUEL, parked: false }
}

/// Sits on a level plain with the rotor turning.
pub fn parked() -> Helo {
    Helo::new(Start { parked: true, vel: V3::ZERO, ..start(16_638.0, STANDS, 0.0) }, V3::ZERO, Atmosphere::Standard)
}

pub fn plain(_: V3) -> Under {
    Under::level(0.0)
}

/// A wind from one side with gusts of a few seconds in it.
pub struct Gusts {
    pub steady: V3,
    pub size: f64,
    now: V3,
    toward: V3,
    random: Rng,
    ticks: u32,
}

impl Gusts {
    pub fn new(steady: V3, size: f64) -> Gusts {
        Gusts { steady, size, now: V3::ZERO, toward: V3::ZERO, random: Rng::stream(7, "test gusts", 0), ticks: 0 }
    }
    pub fn blow(&mut self) -> V3 {
        if self.ticks.is_multiple_of(180) {
            let r = &mut self.random;
            self.toward = v3(r.signed(), 0.4 * r.signed(), r.signed()) * self.size;
        }
        self.ticks += 1;
        self.now = self.now.lerp(self.toward, DT / 0.7);
        self.steady + self.now
    }
}

/// Seconds as ticks.
pub fn ticks(seconds: f64) -> u32 {
    (seconds / DT) as u32
}

/// Prints the flight a few times a second when `TRACE` is set, to see why something fails.
pub fn trace(helo: &Helo, time: f64) {
    if std::env::var_os("TRACE").is_none() || !((time * 120.0) as u32).is_multiple_of(60) {
        return;
    }
    let (y, p, b) = helo.att.heading_pitch_bank();
    let d = guns_core::units::to_deg;
    println!(
        "{time:6.1} pos {:6.1} {:5.1} {:6.1} vel {:5.1} {:5.2} {:5.1} h {:5.1} att {:5.0} {:5.1} {:5.1} col {:.2} trq {:.2} n {:.3} stick {:5.2} {:5.2} {:5.2} load {:.0} {:.0} {:.0} ring {:.2}",
        helo.pos.x, helo.pos.y, helo.pos.z, helo.vel.x, helo.vel.y, helo.vel.z, helo.height, d(y), d(p), d(b), helo.servos.collective, helo.torque(), helo.rotor_speed(),
        helo.servos.pitch, helo.servos.roll, helo.servos.yaw, helo.wheels[0].load, helo.wheels[1].load, helo.wheels[2].load, helo.rotor.ring
    );
}
