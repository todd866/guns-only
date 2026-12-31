//! Somebody who plays it by themselves, through the same buttons as anybody: for tests and for pictures. The same computer
//! sits behind each of them as fills a seat nobody is in, and what it asks for goes out as a pad with a trigger that is only
//! on or off, a keyboard, or the television remote.

use super::bot::Bot;
use super::rules::Grade;
use super::Shootout;
use guns_core::{Device, DeviceInput, Held, button, key};

pub struct Guest {
    pub device: Device,
    brain: Bot,
}

impl Guest {
    pub fn new(device: Device, grade: Grade, seed: u64) -> Guest {
        Guest { device, brain: Bot::new(grade, seed) }
    }

    /// What he holds for this picture, in his `seat`, while the game is `going`. `join` is a press to sit down with.
    pub fn held(&mut self, id: u32, seat: usize, game: &Shootout, going: bool, join: bool) -> Held {
        let wish = self.brain.wish(seat, &game.fighters, &game.arena, going);
        // A stick's middle does nothing, so what is wanted is pushed past it and comes out the same.
        let past = |x: f64, dead: f64| if x == 0.0 { 0.0 } else { x.signum() * (dead + (1.0 - dead) * x.abs().min(1.0)) };
        let on = u32::from(u8::from(wish.fire));
        let mut input = match self.device {
            Device::Pad => DeviceInput {
                device: self.device as u32,
                left: [past(wish.walk[0], 0.14) as f32, past(wish.walk[1], 0.14) as f32],
                right: [past(wish.look[0], 0.10) as f32, past(wish.look[1], 0.10) as f32],
                triggers: [0.0, on as f32],
                pads: 1,
                ..Default::default()
            },
            // The thumb rests on the pad: across to turn, and ahead or back to walk.
            Device::Remote => DeviceInput {
                device: self.device as u32,
                touch: [past(wish.look[0], 0.22) as f32, past(wish.walk[1], 0.22) as f32],
                touching: crate::remote::TURNED,
                buttons: if wish.fire { button::CLICK } else { 0 },
                pads: 1,
                ..Default::default()
            },
            Device::Keyboard => {
                let mut keys = 0;
                for (pushed, more, less) in [(wish.walk[0], key::D, key::A), (wish.walk[1], key::W | key::UP, key::S | key::DOWN), (wish.look[0], key::L, key::J), (wish.look[1], key::I, key::K)] {
                    keys |= if pushed > 0.0 { more } else if pushed < 0.0 { less } else { 0 };
                }
                DeviceInput { device: self.device as u32, keys: keys | if wish.fire { key::SPACE } else { 0 }, pads: 1, ..Default::default() }
            }
            _ => DeviceInput { device: self.device as u32, pads: 1, ..Default::default() },
        };
        if join {
            match self.device {
                Device::Keyboard => (input.keys, input.keys_pressed) = (key::ENTER, key::ENTER),
                _ => (input.buttons, input.pressed) = (button::A | button::CLICK, button::A | button::CLICK),
            }
        }
        Held { id, model: 7, input }
    }

    /// Only the press that sits him down.
    pub fn joins(device: Device, id: u32) -> Held {
        let input = match device {
            Device::Keyboard => DeviceInput { device: device as u32, keys: key::ENTER, keys_pressed: key::ENTER, pads: 1, ..Default::default() },
            _ => DeviceInput { device: device as u32, buttons: button::A | button::CLICK, pressed: button::A | button::CLICK, pads: 1, ..Default::default() },
        };
        Held { id, model: 7, input }
    }

    /// Nothing in his hands.
    pub fn idle(device: Device, id: u32) -> Held {
        Held { id, model: 7, input: DeviceInput { device: device as u32, pads: 1, ..Default::default() } }
    }
}
