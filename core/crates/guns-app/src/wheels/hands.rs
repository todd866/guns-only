//! One stick or two keys steer. One lever goes: forward is more, back is the brake, and held back from standing still it
//! goes backwards.

use crate::remote;
use guns_core::math::{approach, smoothstep};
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
    /// A remote has no lever, so it goes by itself: see [`Rolls`].
    rolls: Option<Rolls>,
    pub look: [f64; 2],
    /// There is something heavy behind, so the lever is moved with care, whatever it is made of.
    pub gentle: bool,
    foot: f64,
}

/// How fast it goes by itself, m/s: along a street and along a highway. With something heavy behind it is a walk and a brisk one.
const LIKES: [f64; 3] = [11.0, 20.0, 29.0];
const TOWING: [f64; 2] = [1.1, 1.9];
/// Seconds before it sets off, for whoever has only just sat down.
const SITS: f64 = 1.0;

/// Somebody with a ring and two buttons: the middle is faster, and Play/Pause the brake.
#[derive(Clone, Copy, Debug, Default)]
struct Rolls {
    /// Standing because it was stopped, until the middle is pressed.
    stands: bool,
    brakes: bool,
    faster: bool,
    likes: Option<f64>,
    sat: f64,
    /// Nobody has the wheel.
    idle: bool,
}

impl Rolls {
    /// Where the lever would be.
    fn lever(&mut self, speed: f64, back: bool, steers: f64, gentle: bool) -> f64 {
        let all: &[f64] = if gentle { &TOWING } else { &LIKES };
        if self.idle {
            return 0.0;
        }
        self.sat += DT;
        // With something on the hook it waits to be told to go.
        self.stands |= gentle && self.likes.is_none();
        let likes = *self.likes.get_or_insert(all[0]);
        if std::mem::take(&mut self.faster) {
            if self.stands || back {
                (self.stands, self.likes) = (false, Some(all[0]));
            } else {
                self.likes = Some(all.iter().copied().find(|v| *v > likes + 0.5).unwrap_or(all[all.len() - 1]));
            }
            self.sat = SITS;
            return 0.2;
        }
        if self.brakes {
            self.stands |= speed.abs() < 0.3;
            // Let go, it keeps what is left.
            self.likes = Some(speed.max(all[0]));
            return if back { -0.5 } else { -1.0 };
        }
        if back && speed < -0.3 {
            // It has been let go going backwards: stop there.
            return 0.6;
        }
        if self.stands || self.sat < SITS {
            return 0.0;
        }
        let round = if gentle { 0.3 } else { (0.6 * smoothstep(speed, 6.0, 16.0)).max(0.2) };
        ((likes * (1.0 - round * steers.abs()) - speed) * if gentle { 0.8 } else { 0.4 }).clamp(-0.3, 1.0)
    }
}

impl Hands {
    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput) {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.10).max(0.0) / 0.90);
        self.keys = false;
        if Device::from_u32(input.device) != Device::Remote {
            self.rolls = None;
        }
        (self.wants, self.lever, self.handbrake) = match Device::from_u32(input.device) {
            Device::Pad => {
                let x = dead(input.left[0]);
                self.look = [dead(input.right[0]), dead(input.right[1])];
                (x * (0.35 + 0.65 * x.abs()), f64::from(input.triggers[1] - input.triggers[0]), input.buttons & (button::A | button::RB) != 0)
            }
            Device::Remote => {
                let rolls = self.rolls.get_or_insert_default();
                (rolls.brakes, rolls.idle) = (remote::slows(input), false);
                rolls.faster |= input.pressed & button::CLICK != 0;
                let x = f64::from(input.left[0]);
                (x * (0.35 + 0.65 * x.abs()), self.lever, false)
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
        if let Some(rolls) = &mut self.rolls {
            (rolls.brakes, rolls.idle) = (false, true);
        }
        (self.wants, self.lever, self.handbrake) = (0.0, 0.0, false);
    }

    /// Once for each tick. `speed` is along its nose.
    pub fn pedals(&mut self, speed: f64) -> Pedals {
        self.steer = if self.keys { approach(self.steer, self.wants, DT / if self.wants == 0.0 { 0.12 } else { 0.28 }) } else { self.wants };
        if let Some(rolls) = &mut self.rolls {
            self.lever = rolls.lever(speed, self.back, self.wants, self.gentle);
        }
        self.foot = if self.gentle && self.lever > self.foot.max(0.0) { approach(self.foot.max(0.0), self.lever, DT / 3.0) } else { self.lever };
        let still = speed.abs() < 0.25;
        // A press from standing still is meant. One that has just stopped it may be, and takes a moment longer.
        // With something behind it has to be let go first: whoever is told to stop holds the brake.
        let backs = if self.rolls.is_some() && self.gentle { false } else { self.lever < -0.1 };
        self.stood = if !still { 0.0 } else if self.lever > -0.1 { STANDS } else if self.gentle { self.stood } else { self.stood + DT };
        if self.lever > 0.1 && speed > -0.5 {
            self.back = false;
        } else if backs && still && self.stood >= STANDS {
            self.back = true;
        }
        // Backwards the lever has changed ends: back is more, and forward is the brake.
        let go = if self.back { -self.lever } else { self.foot };
        Pedals { steer: self.steer, go, reverse: self.back, handbrake: self.handbrake }
    }
}
