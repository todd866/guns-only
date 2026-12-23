//! The aeroplane against what its maker published, and how it behaves where nothing is published.
//! `cargo test -p guns-flight --test cub -- --nocapture` prints the figures.

use guns_core::math::{G0, sin};
use guns_core::units::{FT, LBF, deg, to_deg};
use guns_core::{DT, V3, v3};
use guns_flight::Atmosphere;
use guns_flight::cub::{Arm, Broken, Cub, Hands, Start, Surface};

mod figures;
mod handling;

pub const MPH: f64 = 0.44704;

pub fn calm(_: V3) -> V3 {
    V3::ZERO
}

/// Short grass: what the maker's runs were most likely made on.
pub fn field(_: V3) -> Surface {
    Surface { stones: 0.0, ..Surface::level(0.0) }
}

pub fn flying(mph: f64, climb: f64, flaps: f64, high: f64) -> Cub {
    Cub::new(Start { pos: v3(0.0, high, 0.0), heading: 0.0, speed: mph * MPH, climb, flaps }, V3::ZERO, Atmosphere::Standard)
}

pub fn standing(flaps: f64) -> Cub {
    Cub::new(Start { pos: V3::ZERO, heading: 0.0, speed: 0.0, climb: 0.0, flaps }, V3::ZERO, Atmosphere::Standard)
}

/// Somebody steady: holds a speed with the nose, the wings level and the ball in the middle.
pub fn steady(c: &Cub, h: &mut Hands, speed: f64) {
    let (_, nose, bank) = c.att.heading_pitch_bank();
    let wanted = (nose + 0.020 * (c.tas() - speed)).clamp(deg(-20.0), deg(24.0));
    h.pull = (h.pull + 0.6 * (wanted - nose) * DT * 4.0 - 0.9 * c.rates.y * DT * 4.0).clamp(-1.0, 1.0);
    level(c, h, bank);
}

pub fn level(c: &Cub, h: &mut Hands, bank: f64) {
    h.roll = (-2.0 * bank - 0.9 * c.rates.x).clamp(-1.0, 1.0);
    h.yaw = (h.yaw + (3.0 * c.beta() - 2.0 * c.rates.z) * DT * 2.0).clamp(-1.0, 1.0);
}

/// Down final at a speed, over the edge, and onto all three wheels. Says how far it ran from where it touched, feet.
/// `brakes` is how much of them he uses, until the last few yards.
pub fn land(c: &mut Cub, h: &mut Hands, brakes: f64, ground: &dyn Fn(V3) -> Surface) -> Option<f64> {
    let (mut arm, mut down) = (Arm::default(), None);
    for _ in 0..90 * 120 {
        let high = c.place(guns_flight::cub::data::LEGS[0].foot).y - ground(c.pos).under.height;
        let speed = c.vel.length();
        if c.on_ground() && speed < 21.5 {
            h.pull = (h.pull + 1.5 * DT).min(1.0);
            h.throttle = 0.0;
            // Without the flap the weight comes onto the wheels.
            h.flaps = 0.0;
            arm.roll_out(c, h, 0.0, if speed > 2.0 { brakes } else { 0.0 });
        } else {
            h.brakes = [0.0; 2];
            arm.bank(c, h, 0.0);
            if down.is_none() && high > 3.2 {
                arm.climb(c, h, -1.5);
                arm.speed(c, h, 56.0 * MPH);
            } else {
                h.throttle = 0.0;
                arm.hold_off(c, h, high);
            }
        }
        c.step(h, calm, ground);
        let (_, nose, bank) = c.att.heading_pitch_bank();
        if c.broken.is_some() {
            println!("{:?} at {:.0} mph, nose {:.0}, bank {:.0}, sink {:.1}", c.broken, c.tas() / MPH, to_deg(nose), to_deg(bank), -c.vel.y);
            return None;
        }
        if down.is_none() && c.on_ground() {
            println!("down at {:.0} mph, nose {:.0}, sink {:.1}", c.tas() / MPH, to_deg(nose), c.touched.map_or(0.0, |t| t.sink));
            down = Some(c.pos);
        }
        if let Some(d) = down && c.vel.length() < 0.3 {
            return Some((c.pos - d).flat().length() / FT);
        }
    }
    None
}
