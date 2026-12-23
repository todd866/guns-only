//! One stick, or the arrows, or a thumb. One button does whatever is written on the screen, and held down it leaves the rest
//! of the errand out.

use guns_core::{Device, DeviceInput, button, key};

/// Held for this long it is not a tap, seconds, and for this long it is meant.
const TAP: f64 = 0.40;
const HOLD: f64 = 1.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    /// To the right and forward, -1..1.
    pub stick: [f64; 2],
    /// Turning the head: right and up.
    pub look: [f64; 2],
    /// Left and right turn him and do not send him sideways: there is nothing else to turn with.
    pub turns: bool,
    landed: Option<[f32; 2]>,
    /// Seconds that the button has been down, if it counts.
    held: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Tap,
    Held,
}

impl Hands {
    /// Once for each picture. `still` is when a button that goes down may be for the errand: in a car it is the handbrake too.
    pub fn read(&mut self, input: &DeviceInput, still: bool, dt: f64) -> Option<Press> {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.12).max(0.0) / 0.88);
        let device = Device::from_u32(input.device);
        (self.stick, self.look) = match device {
            Device::Pad => (input.left.map(dead), input.right.map(dead)),
            Device::Touch => (input.left.map(|v| dead((v * 1.25).clamp(-1.0, 1.0))), input.right.map(dead)),
            Device::Remote => {
                let from = if input.touching != 0 { Some(*self.landed.get_or_insert(input.touch)) } else { None };
                self.landed = from;
                (from.map_or([0.0; 2], |f| [0, 1].map(|i| dead(((input.touch[i] - f[i]) / 0.6).clamp(-1.0, 1.0)))), [0.0; 2])
            }
            _ => ([pair(key::RIGHT | key::D, key::LEFT | key::A), pair(key::UP | key::W, key::DOWN | key::S)], [pair(key::L, key::J), pair(key::I, key::K)]),
        };
        self.turns = device != Device::Pad;
        let (down, begins) = match device {
            Device::Pad => (input.buttons & button::A != 0, input.pressed & button::A != 0),
            Device::Remote => (input.buttons & button::CLICK != 0, input.pressed & button::CLICK != 0),
            // A finger is on the words or it is not: see page.rs.
            Device::Touch => (false, false),
            _ => (input.keys & (key::SPACE | key::ENTER) != 0, input.keys_pressed & (key::SPACE | key::ENTER) != 0),
        };
        if begins && still {
            self.held = Some(0.0);
        }
        let held = self.held?;
        if !down {
            self.held = None;
            return (held < TAP).then_some(Press::Tap);
        }
        self.held = Some(held + dt);
        if held + dt > HOLD {
            self.held = None;
            return Some(Press::Held);
        }
        None
    }

    /// How far it is from a press to one that is meant, 0..1.
    pub fn holding(&self) -> f64 {
        self.held.map_or(0.0, |h| ((h - TAP) / (HOLD - TAP)).clamp(0.0, 1.0))
    }

    /// Nobody pushes. A button that is down goes on being down.
    pub fn rest(&mut self) {
        (self.stick, self.look) = ([0.0; 2], [0.0; 2]);
    }
}
