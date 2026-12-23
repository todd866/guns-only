//! What the buttons mean for each of the two jobs, on whatever is in the hand.
//!
//! Driving is a stick and one button: go, and stop. The other job is where to look, and words: they are laid out as he
//! sees them, so number one, which is on the right of the picture, is on the right in the hand.

use super::body::Drive;
use crate::couch::PLACES;
use super::{Ask, Look, Word};
use guns_core::{Device, DeviceInput, button, key};

/// For each person, because a thumb is measured from where it came down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    landed: [Option<[f32; 2]>; PLACES],
}

fn pair(keys: u32, more: u32, less: u32) -> f64 {
    f64::from(u8::from(keys & more != 0)) - f64::from(u8::from(keys & less != 0))
}

impl Hands {
    /// How far a stick or a thumb leans to the right, -1..1.
    fn leans(&mut self, who: usize, input: &DeviceInput) -> f64 {
        let landed = &mut self.landed[who];
        let across = match Device::from_u32(input.device) {
            Device::Remote if input.touching != 0 => (input.touch[0] - landed.get_or_insert(input.touch)[0]) / 0.7,
            Device::Pad | Device::Touch => input.left[0],
            _ => 0.0,
        };
        if input.touching == 0 {
            *landed = None;
        }
        let across = f64::from(across);
        (across.signum() * (across.abs() - 0.12).max(0.0) / 0.88).clamp(-1.0, 1.0)
    }

    pub fn drive(&mut self, who: usize, input: &DeviceInput) -> Drive {
        let lean = self.leans(who, input);
        match Device::from_u32(input.device) {
            Device::Keyboard | Device::None => Drive {
                steer: 0.75 * pair(input.keys, key::RIGHT, key::LEFT),
                more: pair(input.keys, key::DOWN, 0).max(0.0),
                brake: if input.keys & key::UP != 0 { 1.0 } else { 0.0 },
                press: input.keys_pressed & key::SPACE != 0,
            },
            _ => Drive {
                steer: lean * lean.abs().sqrt(),
                more: f64::from(input.triggers[1]),
                brake: f64::from(input.triggers[0]),
                press: input.pressed & (button::A | button::CLICK) != 0,
            },
        }
    }

    pub fn ask(&mut self, who: usize, input: &DeviceInput) -> Ask {
        let lean = self.leans(who, input);
        let keys = matches!(Device::from_u32(input.device), Device::Keyboard | Device::None);
        let lean = if keys { pair(input.keys, key::D, key::A) } else { lean };
        // Number one's wing is on his right.
        let look = if lean > 0.35 { Look::Left } else if lean < -0.35 { Look::Right } else { Look::Back };
        let (b, k) = (if keys { 0 } else { input.pressed }, if keys { input.keys_pressed } else { 0 });
        let toward = i8::from(b & (button::X | button::LEFT) != 0 || k & key::J != 0) - i8::from(b & (button::B | button::RIGHT) != 0 || k & key::L != 0);
        let say = if b & (button::A | button::CLICK) != 0 || k & key::K != 0 {
            Some(Word::Stop)
        } else if b & (button::Y | button::UP) != 0 || k & key::I != 0 {
            Some(Word::Straight)
        } else if b & (button::RB | button::LB | button::DOWN) != 0 || k & key::H != 0 {
            Some(Word::Feet)
        } else {
            None
        };
        Ask { look, say, toward, tell: false }
    }
}
