//! One stick or two keys steer. One lever goes: forward is more, back is the brake, and held back from standing still it
//! goes backwards.

use guns_core::math::approach;
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::car::Pedals;

const STANDS: f64 = 0.6;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    /// Where the wheel is asked to be. Keys are all or nothing, so they take a moment to get there.
    steer: f64,
    wants: f64,
    lever: f64,
    handbrake: bool,
    keys: bool,
    /// Backwards, until it is asked to go forwards.
    pub back: bool,
    /// Seconds that it has stood with the brake on.
    stood: f64,
    landed: Option<[f32; 2]>,
    pub look: [f64; 2],
    /// There is something heavy behind, so the lever is moved with care, whatever it is made of.
    pub gentle: bool,
    foot: f64,
}

impl Hands {
    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput) {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.10).max(0.0) / 0.90);
        self.keys = false;
        (self.wants, self.lever, self.handbrake) = match Device::from_u32(input.device) {
            Device::Pad => {
                let x = dead(input.left[0]);
                self.look = [dead(input.right[0]), dead(input.right[1])];
                (x * (0.35 + 0.65 * x.abs()), f64::from(input.triggers[1] - input.triggers[0]), input.buttons & (button::A | button::RB) != 0)
            }
            Device::Remote => {
                let slide = if input.touching != 0 {
                    let from = *self.landed.get_or_insert(input.touch);
                    [0, 1].map(|i| dead(((input.touch[i] - from[i]) / 0.75).clamp(-1.0, 1.0)))
                } else {
                    self.landed = None;
                    [0.0; 2]
                };
                (slide[0], slide[1].signum() * (1.6 * slide[1].abs()).min(1.0), input.buttons & button::CLICK != 0)
            }
            Device::Touch => (dead(input.left[0]), f64::from(input.triggers[1] - input.triggers[0]), false),
            _ => {
                self.keys = true;
                self.look = [pair(key::L, key::J), pair(key::I, key::K)];
                (pair(key::RIGHT | key::D, key::LEFT | key::A), pair(key::UP | key::W, key::DOWN | key::S), input.keys & key::SPACE != 0)
            }
        };
    }

    /// Somebody wants to go, one way or the other.
    pub fn goes(&self) -> bool {
        self.lever > 0.05 || self.back && self.lever < -0.05
    }

    pub fn rest(&mut self) {
        (self.wants, self.lever, self.handbrake) = (0.0, 0.0, false);
    }

    /// Once for each tick. `speed` is along its nose.
    pub fn pedals(&mut self, speed: f64) -> Pedals {
        self.steer = if self.keys { approach(self.steer, self.wants, DT / if self.wants == 0.0 { 0.12 } else { 0.28 }) } else { self.wants };
        self.foot = if self.gentle && self.lever > self.foot.max(0.0) { approach(self.foot.max(0.0), self.lever, DT / 3.0) } else { self.lever };
        let still = speed.abs() < 0.25;
        // A press from standing still is meant. One that has just stopped it may be, and takes a moment longer.
        // With something behind it has to be let go first: whoever is told to stop holds the brake.
        self.stood = if !still { 0.0 } else if self.lever > -0.1 { STANDS } else if self.gentle { self.stood } else { self.stood + DT };
        if self.lever > 0.1 && speed > -0.5 {
            self.back = false;
        } else if self.lever < -0.1 && still && self.stood >= STANDS {
            self.back = true;
        }
        // Backwards the lever has changed ends: back is more, and forward is the brake.
        let go = if self.back { -self.lever } else { self.foot };
        Pedals { steer: self.steer, go, reverse: self.back, handbrake: self.handbrake }
    }
}
