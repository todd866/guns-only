//! Controllers as they come, made alike before the game reads them. Nothing is relied on beyond two sticks, a cross, four buttons, two
//! shoulders, two triggers that may be only on and off, and Menu: see docs/game/remote.md.
//!
//! The four buttons go by where they lie. What is printed on them differs from maker to maker, so for some the page draws the
//! place and not the letter.

use guns_core::{Device, DeviceInput, Held, button};

/// How many models may have their letters changed round.
pub const KINDS: usize = 4;
/// A stick that lies no further out than this may be at rest there, and it has to lie still.
const LIES: f32 = 0.32;
const STILL: f32 = 0.006;
/// Seconds that it has to, and for how long after it is first seen a flight is no reason not to believe it.
const SETTLES: f64 = 0.5;
const NEW: f64 = 3.0;

#[derive(Clone, Copy, Debug, Default)]
struct Stick {
    rest: [f32; 2],
    was: [f32; 2],
    still: f64,
    centred: bool,
}

impl Stick {
    fn tidy(&mut self, now: [f32; 2], flying: bool, new: bool, dt: f64) -> [f32; 2] {
        let moved = (now[0] - self.was[0]).abs().max((now[1] - self.was[1]).abs());
        self.still = if moved < STILL { self.still + dt } else { 0.0 };
        self.was = if moved < STILL { self.was } else { now };
        // Once a stick has reported neutral, a gentle sustained turn is input,
        // even in the first three seconds after joining. Learn each axis pair
        // separately so a centred camera cannot hide drift on the movement stick.
        let believe = !flying || (new && !self.centred);
        if now[0].abs().max(now[1].abs()) < STILL {
            self.centred = true;
            self.rest = [0.; 2];
        } else if believe && self.still > SETTLES && now[0].abs().max(now[1].abs()) < LIES {
            self.rest = now;
        }
        if self.rest == [0.0; 2] {
            return now;
        }
        // All the way is still all the way, whichever side of the middle it rests on.
        [0, 1].map(|i| {
            let off = now[i] - self.rest[i];
            (off / (1.0 - self.rest[i] * off.signum()).max(0.5)).clamp(-1.0, 1.0)
        })
    }
}

#[derive(Clone, Copy, Debug)]
struct Pad {
    id: u32,
    seen: f64,
    sticks: [Stick; 2],
}

#[derive(Clone, Debug, Default)]
pub struct Pads {
    all: Vec<Pad>,
}

impl Pads {
    /// Once for each picture. `swapped` are the models whose A is B; `flying` when somebody may be holding a stick a little over.
    pub fn tidy(&mut self, held: &[Held], swapped: &[Option<u32>; KINDS], flying: bool, dt: f64) -> Vec<Held> {
        self.all.retain(|p| held.iter().any(|h| h.id == p.id));
        held.iter()
            .map(|h| {
                if Device::from_u32(h.input.device) != Device::Pad {
                    return *h;
                }
                let at = self.all.iter().position(|p| p.id == h.id).unwrap_or_else(|| {
                    self.all.push(Pad { id: h.id, seen: 0.0, sticks: Default::default() });
                    self.all.len() - 1
                });
                let pad = &mut self.all[at];
                pad.seen += dt;
                let new = pad.seen < NEW;
                let [l, r] = &mut pad.sticks;
                let mut input = DeviceInput { left: l.tidy(h.input.left, flying, new, dt), right: r.tidy(h.input.right, flying, new, dt), ..h.input };
                if swapped.contains(&Some(h.model)) {
                    (input.buttons, input.pressed) = (changed_round(input.buttons), changed_round(input.pressed));
                }
                Held { input, ..*h }
            })
            .collect()
    }
}

/// A for B, and X for Y.
fn changed_round(bits: u32) -> u32 {
    let pairs = [(button::A, button::B), (button::B, button::A), (button::X, button::Y), (button::Y, button::X)];
    let four = button::A | button::B | button::X | button::Y;
    bits & !four | pairs.iter().filter(|(from, _)| bits & from != 0).fold(0, |all, (_, to)| all | to)
}

/// Whether what is printed on its buttons cannot be told, so that the page shows where they lie.
pub fn is_unsure(model: u32) -> bool {
    model & guns_core::UNSURE != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(left: [f32; 2], pressed: u32) -> Held {
        Held { id: 7, model: 40, input: DeviceInput { device: Device::Pad as u32, left, pressed, buttons: pressed, ..Default::default() } }
    }

    #[test]
    fn a_stick_that_does_not_come_back_to_the_middle_is_in_the_middle() {
        let mut pads = Pads::default();
        let mut left = |at: [f32; 2], flying: bool, n: usize| (0..n).map(|_| pads.tidy(&[pad(at, 0)], &[None; KINDS], flying, 1.0 / 60.0)[0].input.left).last().unwrap();
        assert_eq!(left([0.25, -0.2], true, 60), [0.0; 2], "new, in the air");
        assert_eq!(left([1.0, -1.0], true, 1), [1.0, -1.0]);
        assert_eq!(left([-1.0, 1.0], true, 1), [-1.0, 1.0]);
        // Held a little over in a long turn it goes on being that.
        left([0.25, -0.2], true, 300);
        let gentle = left([0.5, -0.2], true, 600);
        assert!((0.25..0.4).contains(&gentle[0]), "{gentle:?}");
        // In a menu it is looked at again.
        assert_eq!(left([-0.1, 0.0], false, 60), [0.0; 2]);
    }

    #[test]
    fn a_new_second_pad_can_hold_a_gentle_turn_and_release_without_reversing() {
        let mut pads = Pads::default();
        for hz in [24,60,120] {
            pads.all.clear();
            for y in [0.,0.27,0.] {
                for _ in 0..hz {
                    let mut second = pad([0.,y],0);
                    second.id = 8;
                    let hands = pads.tidy(&[pad([0.,0.22],0),second], &[None; KINDS], true, 1./f64::from(hz));
                    assert_eq!(hands[1].input.left,[0.,y]);
                    if y != 0. { assert_eq!(hands[0].input.left,[0.;2]); }
                }
            }
        }
    }

    #[test]
    fn letters_can_be_changed_round_for_one_kind_and_not_another() {
        let mut pads = Pads::default();
        let mut says = |b: u32, kinds: [Option<u32>; KINDS]| pads.tidy(&[pad([0.0; 2], b)], &kinds, false, 0.01)[0].input.pressed;
        assert_eq!(says(button::A | button::X | button::LB, [Some(40), None, None, None]), button::B | button::Y | button::LB);
        assert_eq!(says(button::A, [Some(41), None, None, None]), button::A);
    }
}
