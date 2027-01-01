//! One stick, or the arrows, or a thumb. One button does whatever is written on the screen, and held down it leaves the rest
//! of the errand out.

use guns_core::{Device, DeviceInput, button, key};

/// Let go within this it was a press, seconds: a small thumb takes its time. The ring begins to fill at `RING`, and at `HOLD` it is meant.
const TAP: f64 = 0.80;
const RING: f64 = 0.40;
const HOLD: f64 = 1.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    /// To the right and forward, -1..1.
    pub stick: [f64; 2],
    /// Turning the head: right and up.
    pub look: [f64; 2],
    /// Left and right turn him and do not send him sideways: there is nothing else to turn with.
    pub turns: bool,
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
            Device::Remote => (input.left.map(f64::from), [0.0; 2]),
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
        self.held.map_or(0.0, |h| ((h - RING) / (HOLD - RING)).clamp(0.0, 1.0))
    }

    /// Nobody pushes. A button that is down goes on being down.
    pub fn rest(&mut self) {
        (self.stick, self.look) = ([0.0; 2], [0.0; 2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What comes of the button held down for so long, a sixtieth at a time.
    fn held(seconds: f64) -> Option<Press> {
        let mut hands = Hands::default();
        let mut input = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::A, pressed: button::A, ..Default::default() };
        for _ in 0..(seconds * 60.0) as u32 {
            if let Some(press) = hands.read(&input, true, 1.0 / 60.0) {
                return Some(press);
            }
            input.pressed = 0;
        }
        hands.read(&DeviceInput { buttons: 0, pressed: 0, ..input }, true, 1.0 / 60.0)
    }

    #[test]
    fn a_slow_thumb_presses_too() {
        for seconds in [0.02, 0.2, 0.5, 0.7] {
            assert_eq!(held(seconds), Some(Press::Tap), "{seconds} s");
        }
        assert_eq!(held(0.95), None, "let go while the ring is nearly full: thought better of it");
        assert_eq!(held(1.3), Some(Press::Held));
    }
}
