//! From what is in somebody's hands to a hand in the cockpit and a stick.
//!
//! The four buttons under a thumb are a finger, a thumb down, a hand on its side and a flat hand, wherever they are on what he
//! holds, and the same four are the answers. On glass a tap cannot be held, so one by itself counts as held, and several
//! quickly as taps.

use super::hand::Keys;
use crate::glass::under;
use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Debug, Default)]
pub struct Press {
    landed: Option<[f32; 2]>,
    /// The box that was tapped last, how long ago, and whether the tap before it was close.
    tapped: Option<(usize, f64, bool)>,
}

/// A second tap within this long is one of several, seconds. After that the first is held for so long.
const SOON: f64 = 0.40;
const HELD: f64 = 0.95;
const TAP: f64 = 0.13;

impl Press {
    pub fn read(&mut self, input: &DeviceInput, pads: &[[f32; 4]], wide: f32, reads: bool, dt: f64) -> (Keys, [f64; 2]) {
        let (b, k) = (input.buttons | input.pressed, input.keys | input.keys_pressed);
        let lean = |x: f32| f64::from(x.signum() * (x.abs() - 0.15).max(0.0) / 0.85);
        let pair = |more: u32, less: u32| f64::from(u8::from(k & more != 0)) - f64::from(u8::from(k & less != 0));
        match Device::from_u32(input.device) {
            Device::Remote => {
                let from = *self.landed.get_or_insert(input.touch);
                if input.touching == 0 {
                    self.landed = None;
                }
                let slide = if input.touching != 0 { [0, 1].map(|i| lean((input.touch[i] - from[i]) / 0.7).clamp(-1.0, 1.0)) } else { [0.0; 2] };
                let on = |bit: u32| b & bit != 0;
                (Keys { finger: on(button::CLICK | button::A), thumb: on(button::RIGHT), side: on(button::LEFT), flat: on(button::UP), nod: on(button::DOWN), again: on(button::PLAY_PAUSE), ..Default::default() }, slide)
            }
            Device::Touch => (self.taps(input, pads, wide, reads, dt), input.left.map(lean)),
            Device::Pad => {
                let on = |bit: u32| b & bit != 0;
                let keys = Keys {
                    finger: on(button::A),
                    thumb: on(button::B),
                    side: on(button::X),
                    flat: on(button::Y),
                    ear: on(button::UP),
                    drink: on(button::LEFT),
                    push: on(button::RIGHT),
                    nod: on(button::DOWN),
                    again: on(button::LB | button::RB),
                };
                (keys, input.left.map(lean))
            }
            _ => {
                let on = |bit: u32| k & bit != 0;
                (Keys { finger: on(key::J), thumb: on(key::L), side: on(key::K), flat: on(key::I), nod: on(key::SPACE), again: on(key::H), ..Default::default() }, [pair(key::RIGHT | key::D, key::LEFT | key::A), pair(key::UP | key::W, key::DOWN | key::S)])
            }
        }
    }

    fn taps(&mut self, input: &DeviceInput, pads: &[[f32; 4]], wide: f32, reads: bool, dt: f64) -> Keys {
        if let Some((_, age, _)) = &mut self.tapped {
            *age += dt;
        }
        let mut keys = Keys::default();
        let on = (input.pressed & button::A != 0).then(|| pads.iter().position(|p| under(p, wide, input))).flatten();
        if let Some(i) = on {
            let soon = self.tapped.is_some_and(|(last, age, _)| last == i && age < SOON);
            let was = self.tapped.replace((i, 0.0, soon));
            if was.is_some_and(|(last, age, more)| last == i && age < if more { TAP } else { HELD }) {
                // Let go for one picture, so that it can be pressed again.
                return keys;
            }
        }
        let Some((i, age, soon)) = self.tapped else { return keys };
        // A finger that was held would be a fist, and an answer or a nod is only pressed.
        let short = soon || reads || matches!(i, 0 | 2 | 4);
        if age < if short { TAP } else { HELD } {
            let which = [&mut keys.finger, &mut keys.thumb, &mut keys.side, &mut keys.flat];
            match which.into_iter().nth(i) {
                Some(key) => *key = true,
                None if reads => keys.again = true,
                None => keys.nod = true,
            }
        }
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::super::hand::{Hand, Made};
    use super::super::signs::Sign;
    use super::*;

    /// On glass one tap is the wheels, and several are something else.
    #[test]
    fn taps_on_glass_make_both_fists() {
        let pads: Vec<[f32; 4]> = (0..5).map(|i| [i as f32 * 100.0, 900.0, i as f32 * 100.0 + 90.0, 1_000.0]).collect();
        let makes = |at: &[usize], pad: usize| {
            let (mut press, mut hand, mut said) = (Press::default(), Hand::default(), Vec::new());
            for picture in 0..60 * 5 {
                let x = pad as f32 * 100.0 + 45.0;
                let mut input = DeviceInput { device: Device::Touch as u32, touch: [x / 250.0 - 1.0, 1.0 - 950.0 / 540.0], ..Default::default() };
                input.pressed = if at.contains(&picture) { button::A } else { 0 };
                let (keys, _) = press.read(&input, &pads, 500.0, false, 1.0 / 60.0);
                (0..2).for_each(|_| said.extend(hand.step(&keys).into_iter().flatten()));
            }
            said
        };
        assert_eq!(makes(&[30], 1), [Made::Sign(Sign::Gear)]);
        assert_eq!(makes(&[30, 45, 60, 75], 1), [Made::Sign(Sign::LandNow)]);
        assert_eq!(makes(&[30, 45, 60], 0), [Made::Sign(Sign::Digit(3))]);
        assert_eq!(makes(&[30], 3), [Made::Sign(Sign::Flaps)]);
        assert_eq!(makes(&[30, 46, 62], 3), [Made::Sign(Sign::SpeedBrake)]);
        assert_eq!(makes(&[30], 4), [Made::Nod]);
    }
}
