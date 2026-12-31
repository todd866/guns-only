//! What each kind of controller asks of somebody on foot. The first stick walks and the second looks, and a trigger that is
//! only on or off is enough: nothing needs a stick to be clicked or a paddle to be held. The television remote has one thumb:
//! the ring walks ahead and back and turns left and right, and pressing it in the middle fires.

use guns_core::math::pow;
use guns_core::{Device, DeviceInput, button, key};

/// What somebody asks for, as the stick stands: walking is to the right and ahead, as they look; looking is to the right and up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    pub walk: [f64; 2],
    pub look: [f64; 2],
    pub fire: bool,
}

/// A stick whose first part of the push is for fine aim and the last for speed: 1 for none of that.
const CURVE: f64 = 1.6;

/// How fast the aim turns, as a share of its most, for a stick pushed this far.
pub fn keen(stick: f64) -> f64 {
    stick.signum() * pow(stick.abs().min(1.0), CURVE)
}

/// The stick that asks for a share of the turn: the way back through [`keen`].
pub fn unkeen(share: f64) -> f64 {
    share.clamp(-1.0, 1.0).signum() * pow(share.abs().clamp(0.0, 1.0), 1.0 / CURVE)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    pub wish: Wish,
    /// Nothing fires until the trigger has been let go once: it may be down from before, when a menu closed or a match began.
    armed: bool,
}

/// A stick with the middle taken out, and what is left spread over the whole of its travel.
fn stick(v: [f32; 2], dead: f64) -> [f64; 2] {
    let (x, y) = (f64::from(v[0]), f64::from(v[1]));
    let long = (x * x + y * y).sqrt();
    if long <= dead {
        return [0.0; 2];
    }
    let by = ((long.min(1.0) - dead) / (1.0 - dead)) / long;
    [x * by, y * by]
}

impl Hands {
    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput) {
        let held = |b: u32| f64::from(u8::from(input.buttons & b != 0));
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let (walk, look, fire) = match Device::from_u32(input.device) {
            Device::Pad => (stick(input.left, 0.14), stick(input.right, 0.10), input.triggers[0] > 0.5 || input.triggers[1] > 0.5),
            Device::Remote => {
                // The ring: the top walks ahead, the bottom back, and the sides turn. A thumb on the pad is read by where it rests.
                let (mut x, mut y) = (held(button::RIGHT) - held(button::LEFT), held(button::UP) - held(button::DOWN));
                if x == 0.0 && y == 0.0 && input.touching != 0 {
                    [x, y] = stick(input.touch, 0.22);
                }
                ([0.0, y], [x, 0.0], input.buttons & button::CLICK != 0)
            }
            Device::Keyboard => ([pair(key::D, key::A), pair(key::W | key::UP, key::S | key::DOWN)], [pair(key::L, key::J), pair(key::I, key::K)], input.keys & (key::SPACE | key::ENTER) != 0),
            _ => ([0.0; 2], [0.0; 2], false),
        };
        self.armed |= !fire;
        self.wish = Wish { walk, look, fire: fire && self.armed };
    }

    /// Nobody pushes. What is down stays down.
    pub fn rest(&mut self) {
        (self.wish.walk, self.wish.look) = ([0.0; 2], [0.0; 2]);
    }

    /// The picture changed while the trigger was down.
    pub fn close(&mut self) {
        self.armed = false;
        self.wish.fire = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(device: Device, f: impl FnOnce(&mut DeviceInput)) -> DeviceInput {
        let mut input = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
        f(&mut input);
        input
    }

    #[test]
    fn a_trigger_that_is_down_from_before_does_nothing_until_it_is_let_go() {
        let down = held(Device::Pad, |i| i.triggers = [0.0, 1.0]);
        let mut h = Hands::default();
        for _ in 0..10 {
            h.read(&down);
            assert!(!h.wish.fire);
        }
        h.read(&held(Device::Pad, |_| {}));
        h.read(&down);
        assert!(h.wish.fire);
        // On or off is enough: half way counts as down.
        h.read(&held(Device::Pad, |i| i.triggers = [0.51, 0.0]));
        assert!(h.wish.fire);
        h.close();
        h.read(&down);
        assert!(!h.wish.fire);
    }

    #[test]
    fn the_sticks_are_dead_in_the_middle_and_alive_at_their_edges() {
        let mut h = Hands::default();
        h.read(&held(Device::Pad, |i| i.left = [0.09, 0.09]));
        assert_eq!(h.wish.walk, [0.0, 0.0]);
        h.read(&held(Device::Pad, |i| i.left = [1.0, 0.0]));
        assert!((h.wish.walk[0] - 1.0).abs() < 1e-9);
        h.read(&held(Device::Pad, |i| i.left = [0.57, 0.0]));
        assert!((h.wish.walk[0] - 0.5).abs() < 1e-6, "{}", h.wish.walk[0]);
        // Half a stick turns at a third of the speed, and the way back through it is exact.
        h.read(&held(Device::Pad, |i| i.right = [0.55, 0.0]));
        let share = keen(h.wish.look[0]);
        assert!(share > 0.25 && share < 0.42, "{share}");
        assert!((unkeen(share) - h.wish.look[0]).abs() < 1e-9);
        assert_eq!(keen(0.0), 0.0);
    }

    #[test]
    fn the_remote_walks_with_its_ring_and_fires_with_its_middle() {
        let mut h = Hands::default();
        h.read(&held(Device::Remote, |_| ()));
        h.read(&held(Device::Remote, |i| i.buttons = button::UP | button::CLICK));
        assert_eq!((h.wish.walk, h.wish.look, h.wish.fire), ([0.0, 1.0], [0.0, 0.0], true));
        h.read(&held(Device::Remote, |i| i.buttons = button::LEFT));
        assert_eq!((h.wish.walk, h.wish.look, h.wish.fire), ([0.0, 0.0], [-1.0, 0.0], false));
        h.read(&held(Device::Remote, |i| i.buttons = button::RIGHT));
        assert_eq!(h.wish.look, [1.0, 0.0]);
        // A thumb resting on the pad, by where it rests.
        h.read(&held(Device::Remote, |i| (i.touching, i.touch) = (1, [0.0, 0.8])));
        assert!(h.wish.walk[1] > 0.7 && h.wish.look == [0.0, 0.0], "{:?}", h.wish);
        h.read(&held(Device::Remote, |i| (i.touching, i.touch) = (1, [0.1, 0.1])));
        assert_eq!(h.wish.walk, [0.0, 0.0]);
    }
}
