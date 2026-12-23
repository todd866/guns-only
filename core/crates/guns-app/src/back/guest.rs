//! Players by script, with the controls of any device in their hands. A driver knows only the words he hears.

use super::crew::{Caller, Seen};
use super::spots::GOES;
use super::{Ask, Back, Crew, Look, Part, Stage, Word};
use guns_core::{Device, DeviceInput, button, key};

pub struct Guest {
    crew: Crew,
    device: Device,
    /// Turns the wheel the way the tail should go on the picture, which is the wrong way.
    bad: bool,
    heard: Vec<(f64, f64)>,
    caller: Caller,
    go: Option<usize>,
    /// Seconds from hearing a word to doing something about it.
    late: f64,
    waits: f64,
}

impl Guest {
    pub fn new(crew: Crew, device: Device, bad: bool) -> Guest {
        Guest { crew, device, bad, heard: Vec::new(), caller: Caller::default(), go: None, late: 0.5, waits: 0.0 }
    }

    /// What is in the hands for one picture of a sixtieth of a second.
    pub fn input(&mut self, b: &Back) -> DeviceInput {
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if self.go != Some(b.go) || b.stage != Stage::Backing {
            (self.go, self.waits) = (Some(b.go), 1.0);
            self.heard.clear();
            self.caller = Caller::default();
        }
        if b.stage != Stage::Backing {
            return input;
        }
        self.waits -= 1.0 / 60.0;
        if self.crew.drives() {
            self.drive(b, &mut input);
        }
        if self.crew.talks() {
            // Two ticks to a picture.
            let mut ask = self.see(b);
            let second = self.see(b);
            ask.say = ask.say.or(second.say);
            self.talk(b, ask, &mut input);
        }
        input
    }

    fn drive(&mut self, b: &Back, input: &mut DeviceInput) {
        self.heard.push((b.time, b.told));
        let told = self.heard.iter().rev().find(|h| h.0 <= b.time - self.late).map_or(0.0, |h| h.1);
        let steer = (told / 40.0) as f32 * if self.bad { -1.0 } else { 1.0 };
        let press = b.cleared == b.braked && b.silent > self.late && self.waits < 0.0;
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
                if self.device == Device::Remote { (input.touch, input.touching) = ([lean * 0.7, 0.0], u32::from(b.time > 0.0 && steer != 0.0)) } else { input.left = [lean, 0.0] }
                input.pressed |= if press { if self.device == Device::Remote { button::CLICK } else { button::A } } else { 0 };
            }
        }
    }

    fn see(&mut self, b: &Back) -> Ask {
        let room = [Part::Left, Part::Tail, Part::Right].map(|p| b.room(p));
        self.caller.step(&Seen { body: &b.body, off: GOES[b.go].off(&b.body), told: b.told, held: !b.cleared, room, cart: GOES[b.go].cart })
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
            // He has no other way to go on talking.
            Some(_) => (button::Y, key::I),
        };
        if keys {
            input.keys_pressed |= k;
            input.keys |= match ask.look { Look::Left => key::D, Look::Right => key::A, Look::Back => 0 };
        } else {
            input.pressed |= b;
            input.left[0] = match ask.look { Look::Left => 0.9, Look::Right => -0.9, Look::Back => 0.0 };
        }
    }
}
