//! What each kind of controller asks of it. The first stick goes where it is pushed and letting go stops, as in the
//! helicopter; the second turns it and takes it up and down. With one thumb there is one stick: it turns towards where that
//! points, and the height is looked after.

use crate::hands::round_dead_zone;
use guns_core::math::approach;
use crate::remote;
use guns_core::{Device, DeviceInput, key};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wish {
    pub right: f64,
    pub ahead: f64,
    pub climb: f64,
    pub turn: f64,
    /// How much thrust, for whoever holds it up himself, 0..1.
    pub thrust: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    pub wish: Wish,
    /// There is one thumb, and nothing else to turn or climb with.
    pub thumb: bool,
    /// A finger has used the buttons for up and down, or the second stick, so it wants to do it all itself.
    both: bool,
    lever: f64,
    /// A trigger has been seen half way.
    graded: bool,
    /// How far down each pair of keys has come: right, ahead and round. Kept apart from the wish, which is forgotten before each picture.
    keys: [f64; 3],
}

/// Seconds that a key takes to be all the way down, because it cannot be half pressed.
const KEY: f64 = 0.45;

impl Hands {
    pub fn read(&mut self, input: &DeviceInput, dt: f64) {
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        let fine = |v: f64| v * (0.45 + 0.55 * v.abs());
        let stick = |v: [f32; 2], dead: f64| { let (x, y) = round_dead_zone(v, dead); (fine(x), fine(y)) };
        let lift = f64::from(input.triggers[1] - input.triggers[0]);
        let w = &mut self.wish;
        match Device::from_u32(input.device) {
            Device::Pad => {
                // Some triggers are only on and off. Then the two of them move a lever, as two keys do.
                self.graded |= input.triggers.iter().any(|t| (0.04..0.96).contains(t));
                self.lever = (self.lever + 0.9 * lift * dt).clamp(0.0, 1.0);
                self.thumb = false;
                let ((right, ahead), (turn, up)) = (stick(input.left, 0.12), stick(input.right, 0.14));
                *w = Wish { right, ahead, turn, climb: (up + lift).clamp(-1.0, 1.0), thrust: if self.graded { input.triggers[1].into() } else { self.lever } };
            }
            Device::Touch => {
                let ((right, ahead), (turn, up)) = (stick(input.left, 0.08), stick(input.right, 0.12));
                self.both |= turn != 0.0;
                self.thumb = !self.both;
                *w = Wish { right, ahead, turn, climb: (up + lift).clamp(-1.0, 1.0), thrust: 0.0 };
            }
            Device::Remote => {
                self.thumb = true;
                let (right, ahead) = stick(input.left, 0.0);
                let press = f64::from(u8::from(remote::middle(input))) - f64::from(u8::from(remote::slows(input)));
                *w = Wish { right, ahead, climb: press, ..Wish::default() };
            }
            _ => {
                self.thumb = false;
                // Gone at once when it is let go, and the other way at once.
                let key = |now: f64, to: f64| if to == 0.0 { 0.0 } else { approach(if now * to < 0.0 { 0.0 } else { now.abs().max(0.12) * to }, to, dt / KEY) };
                let climb = pair(key::W, key::S);
                self.lever = (self.lever + 0.9 * climb * dt).clamp(0.0, 1.0);
                self.keys = [key(self.keys[0], pair(key::RIGHT, key::LEFT)), key(self.keys[1], pair(key::UP, key::DOWN)), key(self.keys[2], pair(key::D, key::A))];
                let [right, ahead, turn] = self.keys;
                *w = Wish { right, ahead, turn, climb, thrust: self.lever };
            }
        }
    }

    pub fn rest(&mut self) {
        self.wish = Wish::default();
    }
    /// Begin with as much thrust as holds it up.
    pub fn hold(&mut self) {
        self.lever = 0.5;
    }
    /// Nobody asks for anything.
    pub fn idle(&self) -> bool {
        let w = &self.wish;
        w.right == 0.0 && w.ahead == 0.0 && w.climb == 0.0 && w.turn == 0.0
    }
}
