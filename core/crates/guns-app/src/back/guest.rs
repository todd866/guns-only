//! Players by script, with the controls of any device in their hands. A driver knows only the words he hears.

use super::crew::{Caller, Seen};
use super::spots::GOES;
use crate::glass::Glass;
use guns_render::overlay::HEIGHT;
use super::{Ask, Back, Look, Part, Stage, Word};
use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    Good,
    /// Turns the wheel the way the tail should go on the picture, which is the wrong way.
    WrongWay,
    /// Does what he is told a second and a half after everybody else.
    Lazy,
    /// Drives, and never touches the brake.
    NoBrake,
    /// Says that it is clear to back, and then nothing.
    Silent,
    /// Talks all the time, and never looks at a wing or says stop.
    Useless,
    /// Holds a controller.
    Asleep,
}

pub struct Guest {
    place: usize,
    device: Device,
    manner: Manner,
    /// The picture's width in the overlay's units, and the glass, for whoever has only fingers.
    pub touches: Option<(f32, Glass)>,
    heard: Vec<(f64, f64)>,
    caller: Caller,
    go: Option<usize>,
    /// Seconds from hearing a word to doing something about it.
    late: f64,
    waits: f64,
}

impl Guest {
    pub fn new(place: usize, device: Device, manner: Manner) -> Guest {
        Guest { place, device, manner, touches: None, heard: Vec::new(), caller: Caller::default(), go: None, late: if manner == Manner::Lazy { 2.0 } else { 0.5 }, waits: 0.0 }
    }

    /// What is in the hands for one picture of a sixtieth of a second.
    pub fn input(&mut self, b: &Back) -> DeviceInput {
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if self.go != Some(b.go) || b.stage != Stage::Backing {
            (self.go, self.waits) = (Some(b.go), 1.0);
            self.heard.clear();
            self.caller = Caller::default();
        }
        if b.stage != Stage::Backing || self.manner == Manner::Asleep {
            return input;
        }
        self.waits -= 1.0 / 60.0;
        if b.pilot == Some(self.place) {
            self.drive(b, &mut input);
        }
        if b.master == Some(self.place) {
            // Two ticks to a picture.
            let mut ask = self.see(b);
            if self.manner == Manner::Silent && (b.cleared || b.nobody) {
                return input;
            }
            let second = self.see(b);
            ask.say = ask.say.or(second.say);
            if self.manner == Manner::Useless {
                self.waits = if self.waits < -2.0 { 0.0 } else { self.waits };
                let say = if self.waits == 0.0 { Some(Word::Straight) } else { None };
                ask = Ask { say, ..Ask::default() };
            }
            self.talk(b, ask, &mut input);
        }
        input
    }

    fn drive(&mut self, b: &Back, input: &mut DeviceInput) {
        self.heard.push((b.time, b.told));
        let told = self.heard.iter().rev().find(|h| h.0 <= b.time - self.late).map_or(0.0, |h| h.1);
        let steer = (told / 40.0) as f32 * if self.manner == Manner::WrongWay { -1.0 } else { 1.0 };
        let press = b.cleared == b.braked && b.silent > self.late && self.waits < 0.0 && (b.cleared || self.manner != Manner::NoBrake);
        if press {
            self.waits = 0.3;
        }
        // A key is all or nothing, so it is held for a part of the time.
        let tap = (b.wheel_off(f64::from(steer) * 40.0)) as i32;
        match self.device {
            Device::Keyboard => {
                input.keys |= if tap > 0 { key::RIGHT } else if tap < 0 { key::LEFT } else { 0 };
                input.keys_pressed |= if press { key::SPACE } else { 0 };
            }
            _ => {
                let lean = steer.signum() * (steer.abs().powf(2.0 / 3.0) * 0.88 + if steer == 0.0 { 0.0 } else { 0.12 });
                if self.device == Device::Remote { (input.touch, input.touching) = ([lean * 0.7, 0.0], 1) } else { input.left = [lean, 0.0] }
                input.pressed |= if press { if self.device == Device::Remote { button::CLICK } else { button::A } } else { 0 };
            }
        }
    }

    fn see(&mut self, b: &Back) -> Ask {
        let room = [Part::Left, Part::Tail, Part::Right].map(|p| b.room(p));
        self.caller.step(&Seen { body: &b.body, off: GOES[b.go].off(&b.body), held: !b.cleared, room, cart: GOES[b.go].cart })
    }

    fn talk(&mut self, b: &Back, ask: Ask, input: &mut DeviceInput) {
        let keys = self.device == Device::Keyboard;
        let side = |one: bool| if one { (button::B, key::L) } else { (button::X, key::J) };
        let one = b.told < 0.0;
        let (b, k) = match ask.say {
            None => (0, 0),
            Some(Word::Stop) => (button::A, key::K),
            Some(Word::One) => side(true),
            Some(Word::Four) => side(false),
            Some(Word::More) => side(one),
            Some(Word::Less) => side(!one),
            Some(Word::Straight) => (button::Y, key::I),
            Some(_) => (if self.device == Device::Remote { button::DOWN } else { button::RB }, key::H),
        };
        if let Some((wide, glass)) = self.touches.filter(|_| b != 0) {
            let order = [button::X, button::Y, button::RB, button::A, button::B];
            let at = order.iter().position(|o| *o == b).unwrap_or(0);
            let [l, t, r, f] = super::page::pads(wide, Some(glass))[at];
            input.touch = [(l + r) / wide - 1.0, 1.0 - (t + f) / HEIGHT];
            input.pressed |= button::A;
        } else if keys {
            input.keys_pressed |= k;
            input.keys |= match ask.look { Look::Left => key::D, Look::Right => key::A, Look::Back => 0 };
        } else {
            input.pressed |= b;
        }
        if !keys {
            let lean = match ask.look { Look::Left => 0.9, Look::Right => -0.9, Look::Back => 0.0 };
            if self.device == Device::Remote { (input.touch, input.touching) = ([lean, 0.0], 1) } else { input.left[0] = lean }
        }
    }
}
