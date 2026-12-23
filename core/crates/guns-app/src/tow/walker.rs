//! Whoever walks at a wing tip. He can be at one of them, and to get to the other he has to run round behind.

use super::body::Part;
use crate::land::Land;
use guns_core::math::{approach, sq};
use guns_core::{DT, Device, DeviceInput, Quat, V3, key, v3};
use guns_flight::car::tow::{RAPTOR, Towed};
use guns_render::guns_life::{Body, Shape};

/// Seconds from one tip to the other.
const RUNS: f64 = 3.2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Walker {
    /// Where he wants to be, and where he is: -1 at the left tip, 1 at the right.
    wants: f64,
    at: f64,
    /// Seconds since he put his arms up.
    arms: Option<f64>,
    pub place: V3,
    going: V3,
    stride: f64,
    looks: f64,
    pub has_run: bool,
    pub has_stopped: bool,
}

impl Walker {
    pub fn read(&mut self, input: &DeviceInput) {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let x = match Device::from_u32(input.device) {
            Device::Keyboard | Device::None => pair(key::RIGHT | key::D, key::LEFT | key::A),
            Device::Remote if input.touching != 0 => input.touch[0].into(),
            Device::Remote => 0.0,
            _ => input.left[0].into(),
        };
        if x.abs() > 0.4 {
            self.has_run |= self.wants != x.signum();
            self.wants = x.signum();
        }
    }

    pub fn stops(&mut self) {
        self.arms = Some(0.0);
        self.has_stopped = true;
    }

    /// He is at this wing, and so it may go nearer.
    pub fn is_at(&self, part: Part) -> bool {
        match part {
            Part::Left => self.at < -0.9,
            Part::Right => self.at > 0.9,
            _ => false,
        }
    }

    /// One tick. The game's own goes to whichever wing has less room, and not back again at once.
    pub fn tick(&mut self, person: bool, rooms: &[(f64, &'static str); 4], speed: f64) {
        if self.wants == 0.0 {
            self.wants = -1.0;
            self.at = -1.0;
        }
        self.looks -= DT;
        if !person && self.looks <= 0.0 && speed > 0.05 && (rooms[0].0 - rooms[1].0).abs() > 2.0 {
            let side = if rooms[0].0 < rooms[1].0 { -1.0 } else { 1.0 };
            if side != self.wants {
                (self.wants, self.looks) = (side, 5.0);
            }
        }
        self.at = approach(self.at, self.wants, 2.0 * DT / RUNS);
        self.arms = self.arms.map(|t| t + DT).filter(|t| *t < 2.6);
    }

    /// Once for each picture: beside a tip, or on the way round the tail.
    pub fn follow(&mut self, jet: &Towed, dt: f64) {
        let ahead = -3.0 - 8.0 * (1.0 - sq(self.at));
        let [x, z] = jet.place(&RAPTOR, 8.3 * self.at, ahead);
        let now = v3(x, 0.0, z);
        if dt > 0.0 && self.place != V3::ZERO {
            let v = (now - self.place) * (1.0 / dt);
            self.going = self.going + (v - self.going) * (1.0 - guns_core::math::exp(-dt / 0.15));
            self.stride += self.going.length().min(6.0) * dt * 3.1;
        }
        if self.going.length() < 0.15 {
            // He watches the tip.
            let [tx, tz] = jet.place(&RAPTOR, 0.0, 0.0);
            self.going = (v3(tx, 0.0, tz) - now).unit_or(V3::FORWARD) * 0.02;
        }
        self.place = now;
    }

    pub fn body(&self, land: &dyn Land) -> Option<Body> {
        let speed = self.going.length();
        let up = self.arms.is_some();
        // Arms crossed overhead is stop.
        let arms = if up { 2.75 } else { 0.0 };
        let wide = if speed > 0.1 { (0.25 + 0.13 * speed).min(0.75) } else { 0.0 };
        Some(Body {
            shape: Shape::Person,
            at: v3(self.place.x, land.height(self.place.x, self.place.z) + 0.05, self.place.z),
            turn: Quat::from_heading_pitch_bank(self.going.heading(), 0.0, 0.0),
            scale: 1.0,
            tint: [0.45, 0.55, 0.04],
            pose: [self.stride as f32, wide as f32, arms, arms],
            vel: self.going,
        })
    }
}
