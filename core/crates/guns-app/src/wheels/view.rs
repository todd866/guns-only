//! From the seat, and from behind.

use guns_core::math::{lag, ramp, wrap_pi};
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};
use guns_render::Camera;

#[derive(Clone, Copy, Debug, Default)]
pub struct Follow {
    /// Which way it looks, and how high it looks from.
    heading: Option<f64>,
    height: f64,
    /// The head, pushed about by the car: right, up and ahead, metres.
    head: V3,
    felt: V3,
    round: [f64; 2],
}

pub struct Ride {
    pub floor: V3,
    pub att: Quat,
    pub vel: V3,
    /// Middle of the seat behind the wheel.
    pub eye: V3,
    /// How far behind it stands, and how high.
    pub back: f64,
    pub up: f64,
}

impl Follow {
    /// Once for each picture.
    pub fn follow(&mut self, ride: &Ride, look: [f64; 2], dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let nose = ride.att.forward().heading();
        let speed = ride.vel.flat().length();
        // Where it goes counts as well as where it points, so that a slide is seen as one.
        let ahead = ride.vel.dot(ride.att.forward()) > 0.0;
        let drift = if speed > 3.0 && ahead { wrap_pi(ride.vel.heading() - nose).clamp(-0.9, 0.9) * 0.55 } else { 0.0 };
        let to = nose + drift;
        let from = self.heading.unwrap_or(to);
        self.heading = Some(from + wrap_pi(to - from) * lag(dt, 0.22));
        let high = if self.height == 0.0 { ride.floor.y } else { self.height };
        self.height = high + (ride.floor.y - high) * lag(dt, 0.10);
        // A head goes where it was going when the car does not.
        let pull = ride.att.unrotate((ride.vel - self.felt) * (1.0 / dt));
        self.felt = ride.vel;
        let to = v3(-0.010 * pull.x, -0.006 * pull.y, -0.007 * pull.z).clamp_length(0.09);
        self.head = self.head + (to - self.head) * lag(dt, 0.12);
        for (at, to) in self.round.iter_mut().zip(look) {
            *at += (to - *at) * lag(dt, 0.12);
        }
    }

    pub fn behind(&self, ride: &Ride, ground: &dyn Fn(f64, f64) -> f64) -> Camera {
        let speed = ride.vel.flat().length();
        let way = self.heading.unwrap_or_else(|| ride.att.forward().heading()) + 2.6 * self.round[0];
        let fast = ramp(speed, 4.0, 32.0);
        let middle = v3(ride.floor.x, self.height, ride.floor.z) + V3::UP * (0.5 * ride.up);
        let att = Quat::from_heading_pitch_bank(way, deg(-10.5) + 0.5 * self.round[1], 0.0);
        let mut eye = middle - att.forward() * (ride.back * (1.0 + 0.10 * fast)) + V3::UP * (0.18 * ride.up);
        eye.y = eye.y.max(ground(eye.x, eye.z) + 0.8);
        Camera { eye, att, fov_y: deg(54.0 + 12.0 * fast), near: 0.3 }
    }

    pub fn inside(&self, ride: &Ride) -> Camera {
        let look = Quat::from_axis_angle(V3::UP, 2.2 * self.round[0]) * Quat::from_axis_angle(V3::RIGHT, deg(5.0) - 0.7 * self.round[1]);
        Camera { eye: ride.floor + ride.att.rotate(ride.eye + self.head), att: ride.att * look, fov_y: deg(62.0), near: 0.05 }
    }
}
