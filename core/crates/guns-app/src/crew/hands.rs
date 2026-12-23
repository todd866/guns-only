//! What the operator's controls mean: the cable down and up, an arm that pushes it, and telling the pilot which way.

use crate::hands::{round_dead_zone, soften};
use crate::scene::patter::Way;
use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    /// -1 in .. 1 out.
    pub run: f64,
    /// The arm: right and ahead, -1..1.
    pub arm: [f64; 2],
    pub call: Option<Way>,
    /// Said once: "hold your position".
    pub hold: bool,
    thumb: Option<[f32; 2]>,
    /// The remote's ring starts a call, and the end of the count stops it.
    ringing: Option<Way>,
}

/// The press that offers and takes the other seat, on every device.
pub fn wants_to_change(input: &DeviceInput) -> bool {
    let button = if input.device == Device::Remote as u32 { button::PLAY_PAUSE } else { button::Y };
    input.pressed & button != 0 || input.keys_pressed & key::X != 0
}

impl Line {
    /// `over` when what was being called has just come to its end.
    pub fn read(&mut self, input: &DeviceInput, over: bool) {
        let held = |more: u32, less: u32| f64::from(i8::from(input.buttons & more != 0) - i8::from(input.buttons & less != 0));
        let keys = |more: u32, less: u32| f64::from(i8::from(input.keys & more != 0) - i8::from(input.keys & less != 0));
        self.hold = false;
        match Device::from_u32(input.device) {
            Device::Remote => {
                // The middle of the slide is where the thumb came down, and lifting it stops the winch.
                let from = if input.touching != 0 { Some(self.thumb.unwrap_or(input.touch)) } else { None };
                self.thumb = from;
                let slid = from.map_or([0.0; 2], |f| [(input.touch[0] - f[0]) / 0.7, (input.touch[1] - f[1]) / 0.7]);
                let (x, y) = round_dead_zone(slid, 0.10);
                // Down the pad is down the cable.
                (self.run, self.arm) = (-y, [x, 0.0]);
                let rings = [(button::UP, Way::Forward), (button::DOWN, Way::Back), (button::LEFT, Way::Left), (button::RIGHT, Way::Right)];
                if let Some((_, way)) = rings.into_iter().find(|(b, _)| input.pressed & b != 0) {
                    self.ringing = if self.ringing == Some(way) { None } else { Some(way) };
                } else if over {
                    self.ringing = None;
                }
                self.hold = input.pressed & button::CLICK != 0;
                if self.hold {
                    self.ringing = None;
                }
                self.call = self.ringing;
            }
            Device::Keyboard | Device::None => {
                self.run = keys(key::S, key::W);
                self.arm = [keys(key::RIGHT, key::LEFT), keys(key::UP, key::DOWN)];
                self.call = way([keys(key::L, key::J), keys(key::I, key::K)]);
                self.hold = input.keys_pressed & key::H != 0;
            }
            Device::Pad | Device::Touch => {
                self.run = (f64::from(input.triggers[0] - input.triggers[1]) + held(button::DOWN, button::UP)).clamp(-1.0, 1.0);
                let (x, y) = round_dead_zone(input.left, 0.14);
                self.arm = [soften(x), soften(y)];
                let (x, y) = round_dead_zone(input.right, 0.45);
                self.call = way([x, y]);
                self.hold = input.pressed & button::B != 0;
            }
        }
    }

    pub fn rest(&mut self) {
        *self = Line::default();
    }
}

/// One direction at a time, as they are called.
fn way([right, ahead]: [f64; 2]) -> Option<Way> {
    if right.abs().max(ahead.abs()) < 0.05 {
        return None;
    }
    Some(match (ahead.abs() >= right.abs(), ahead > 0.0, right > 0.0) {
        (true, true, _) => Way::Forward,
        (true, false, _) => Way::Back,
        (_, _, true) => Way::Right,
        _ => Way::Left,
    })
}
