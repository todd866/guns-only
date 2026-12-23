//! Somebody who flies it round by himself, through the same buttons as anybody, for tests and pictures.

use super::Practice;
use super::room::CHEST;
use guns_core::math::wrap_pi;
use guns_core::{Device, DeviceInput, V3, key, v3};

/// The way round, in the hangar's own metres.
const WAY: [V3; 10] = [
    v3(0.0, 1.7, 17.6),
    v3(0.0, 1.7, 12.6),
    v3(-9.2, 2.8, 7.0),
    v3(-9.0, 2.9, -9.0),
    v3(-3.0, 2.9, -12.2),
    v3(4.0, 2.7, -12.2),
    v3(10.0, 1.6, -5.4),
    v3(17.0, 1.6, -5.4),
    v3(17.5, 2.0, 15.0),
    v3(CHEST.x, 1.9, CHEST.z),
];

pub struct Guest {
    pub device: Device,
    next: usize,
    was: u32,
    touched: bool,
}

impl Guest {
    pub fn new(device: Device) -> Guest {
        Guest { device, next: 0, was: 0, touched: false }
    }

    pub fn input(&mut self, p: &Practice) -> DeviceInput {
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let own = &p.own;
        if own.is_over() {
            return input;
        }
        if own.broke != self.was {
            // Back to where the part that it is on begins.
            self.was = own.broke;
            self.next = [0, 2, 5, 8][own.next];
        }
        let here = p.room.own(own.quad.pos);
        let last = self.next + 1 == WAY.len();
        let to = WAY[self.next] - here;
        let near = to.flat().length();
        if !last && near < if self.next < 2 { 0.5 } else { 1.0 } && (to.y.abs() < 0.8 || own.hands.thumb) {
            self.next += 1;
        }
        let q = &own.quad;
        let off = wrap_pi(p.room.att.rotate(to.flat()).heading() - q.heading());
        let speed = p.room.att.unrotate(q.vel);
        // Brake for what comes next, and not over it.
        let want = to.flat() * (if last { 1.3 } else { 1.0 } / 1.0f64.max(near / if self.next < 3 { 2.6 } else { 5.0 }));
        let (mut right, mut ahead, mut turn, mut climb) = (0.0, 0.0, 0.0, 0.0);
        let thumb = matches!(self.device, Device::Remote | Device::Touch);
        if thumb {
            // Near the end he lifts his thumb.
            if !last || near > 1.0 {
                right = (2.0 * off).clamp(-1.0, 1.0);
                ahead = if off.abs() < 0.5 { (0.30 * want.length() + 0.25 * (want.length() - speed.flat().length())).clamp(0.0, 1.0) } else { 0.0 };
                if last && near < 1.5 {
                    ahead = ahead.min(0.42);
                }
            }
        } else {
            // Keys take a moment to be all the way down, so they are held for more than is wanted.
            let more = if self.device == Device::Keyboard && !(last && near < 1.5) { 1.8 } else { 1.0 };
            let push = p.room.att.rotate(want * 0.17 + (want - speed.flat()) * 0.12) * more;
            let along = V3::from_heading(q.heading(), 0.0);
            (right, ahead) = (push.dot(v3(along.z, 0.0, -along.x)), push.dot(along));
            turn = if near > 1.0 { (1.4 * off).clamp(-1.0, 1.0) } else { 0.0 };
            climb = (1.2 * to.y).clamp(-1.0, 1.0);
            if last && near < 0.30 {
                climb = -0.4;
            }
            if last && own.stands {
                (right, ahead, climb) = (0.0, 0.0, -0.4);
            }
        }
        // The middle of a stick does nothing, and what it does near there is less than it seems.
        let felt = |v: f64| { let v = v.clamp(-1.0, 1.0); if v.abs() < 0.02 { 0.0 } else { (v.signum() * (0.14 + 0.86 * (v.abs() * 1.35).min(1.0))) as f32 } };
        match self.device {
            Device::Pad => {
                input.left = [felt(right), felt(ahead)];
                input.right = [felt(turn), felt(climb)];
            }
            Device::Touch => input.left = [felt(right), felt(ahead)],
            Device::Remote => {
                input.touching = 1;
                // Where the thumb comes down is the middle.
                if std::mem::replace(&mut self.touched, true) {
                    input.touch = [0.6 * felt(right), 0.6 * felt(ahead)];
                }
            }
            _ => {
                for (v, more, less) in [(right, key::RIGHT, key::LEFT), (ahead, key::UP, key::DOWN), (turn, key::D, key::A), (climb, key::W, key::S)] {
                    if v.abs() > if last && near < 1.5 { 0.035 } else { 0.13 } {
                        input.keys |= if v > 0.0 { more } else { less };
                    }
                }
            }
        }
        input
    }
}
