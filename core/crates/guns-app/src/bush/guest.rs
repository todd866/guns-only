//! Somebody who plays the gravel bar with one device or another, for tests and pictures.

use crate::glass::Glass;
use super::{Bush, LENGTH, Stage};
use guns_core::math::wrap_pi;
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button, key};

pub struct Guest {
    pub device: Device,
    /// How far past the place chosen he aims, metres. Nought is right on it.
    pub aims: f64,
    /// Which line of the card he chooses, and whether he waits until it has stopped before he turns.
    pub leaves: bool,
    pub stops: bool,
    /// He touches nothing on the way down.
    pub rests: bool,
    /// Width of the picture in the overlay's units, and the glass, for fingers.
    pub shape: (f32, Option<Glass>),
    pressed: bool,
    from: Option<[f32; 2]>,
    choosing: u32,
}

impl Guest {
    pub fn new(device: Device) -> Guest {
        Guest { device, aims: 0.0, leaves: false, stops: false, rests: false, shape: (1_920.0, None), pressed: false, from: None, choosing: 0 }
    }

    /// `up` is how high the wheels are.
    pub fn input(&mut self, b: &Bush, up: f64) -> DeviceInput {
        let [past, right] = b.place();
        let long = b.bar().length;
        let speed = b.cub.vel.flat().length();
        let (mut x, mut y, mut go, mut slow, mut press) = (0.0, 0.0, false, false, false);
        match b.stage {
            Stage::High | Stage::Middle => press = b.watch.is_none() && past > 0.0 && past < 20.0 || b.watch.is_some() && past > long,
            Stage::Low => press = b.bar().soft_after < 1.0 && past > b.firm() && b.notes.soft.is_none(),
            Stage::Wheel => {
                y = if past > 10.0 && past < long - 70.0 { -1.0 } else if past > long - 60.0 { 0.8 } else { 0.0 };
                x = if up < 1.2 && past < long - 70.0 { 0.35 } else { 0.0 };
            }
            Stage::Final if self.rests => {}
            Stage::Final => {
                // Where it will come down if nothing is done, and a push one way or the other.
                let left = LENGTH + self.aims - past;
                let carries = 4.0 + 16.0 * up.clamp(0.0, 4.0);
                y = if up > 4.0 { 0.0 } else { ((left - carries) * 0.03).clamp(-1.0, 0.4) };
                if left < 6.0 {
                    y = -1.0;
                }
                x = (-0.05 * right).clamp(-0.4, 0.4);
            }
            Stage::Down => {
                let round = wrap_pi(b.cub.att.heading_pitch_bank().0 - b.heading()).abs();
                // On to where there is room enough behind it, or as far as it is firm.
                let there = past > (super::NEED + 8.0).min(b.firm() - 25.0);
                slow = speed > if past > super::NEED - 45.0 { 7.0 } else { 11.0 } && round < deg(30.0);
                if self.stops {
                    slow = b.notes.room.is_some() && speed > 0.2 && !b.notes.stood;
                }
                if speed < 7.5 && there && !self.stops || b.notes.stood || round > deg(30.0) {
                    x = 1.0;
                    go = speed < 4.0;
                } else {
                    go = speed < 6.5 && !self.stops;
                    x = (0.06 * -right).clamp(-0.5, 0.5);
                }
            }
            Stage::Away => {
                // It finds the middle by itself.
                go = true;
            }
            Stage::Decide | Stage::Over => return self.choose(b),
        }
        self.choosing = 0;
        self.send(x, y, go, slow, press)
    }

    fn choose(&mut self, b: &Bush) -> DeviceInput {
        self.choosing += 1;
        let (down, take) = (self.choosing == 50 && self.leaves && b.stage == Stage::Decide, self.choosing == 90);
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if self.device == Device::Keyboard {
            input.keys_pressed = if down { key::DOWN } else if take { key::ENTER } else { 0 };
        } else {
            input.pressed = if down { button::DOWN } else if take { button::A } else { 0 };
            // A finger goes to the line itself.
            let [l, t, r, b] = super::page::choices(self.shape.0, self.shape.1)[usize::from(self.leaves && b.stage == Stage::Decide)];
            if self.device == Device::Touch {
                input.touch = [(l + r) / self.shape.0 - 1.0, 1.0 - (t + b) / 1_080.0];
            }
        }
        input
    }

    /// `y` is up for up.
    fn send(&mut self, x: f64, y: f64, go: bool, slow: bool, press: bool) -> DeviceInput {
        let first = press && !self.pressed;
        self.pressed = press;
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let stick = [x as f32, -y as f32];
        match self.device {
            Device::Keyboard => {
                let on = |bit: u32, is: bool| if is { bit } else { 0 };
                i.keys = on(key::RIGHT, x > 0.3) | on(key::LEFT, x < -0.3) | on(key::UP, y < -0.3) | on(key::DOWN, y > 0.3) | on(key::W, go) | on(key::S, slow);
                i.keys_pressed = on(key::SPACE, first);
            }
            Device::Remote => {
                let from = *self.from.get_or_insert([0.0, 0.0]);
                (i.touching, i.touch) = (1, [from[0] + 0.7 * stick[0], from[1] + 0.7 * if slow { -1.0 } else { stick[1] }]);
                (i.buttons, i.pressed) = (if go || press { button::CLICK } else { 0 }, if first { button::CLICK } else { 0 });
            }
            _ => {
                (i.left, i.triggers) = (stick, [f32::from(u8::from(slow)), f32::from(u8::from(go))]);
                i.pressed = if first { button::A } else { 0 };
            }
        }
        i
    }
}
