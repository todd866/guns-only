//! Which screen the player is on, and what a press does there.
//!
//! Apple's rule for a game on the television: Back pauses a flight, Back again resumes it, and only at
//! the top level does Back leave for the Home Screen. No app can send itself there, so on the title the
//! button is handed to the system.

use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    Title,
    /// Where the game opens: in the air, with nothing to choose first.
    #[default]
    Flying,
    Paused,
    /// Looking at what a mission has made: a film, a photograph, or how it went.
    Viewing,
    /// The photographs that were kept.
    Album,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Resume,
    Restart,
    /// Everything there is to fly, on a page of its own: see [`Go`].
    Else,
    Album,
    View,
    /// Help, size of text, units and buttons, on a page of their own.
    Comfort,
    /// Leave the first flight.
    Skip,
    /// Sound on or off. Left and right make it quieter and louder.
    Sound,
    Credits,
    End,
    /// Leave for the old game. Only the web page has one to go to.
    Classic,
}

/// For somebody who has been here a minute.
const FIRST: [Choice; 7] =
    [Choice::Resume, Choice::Skip, Choice::Comfort, Choice::View, Choice::Sound, Choice::End, Choice::Classic];

const CHOICES: [Choice; 10] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Album,
    Choice::View,
    Choice::Sound,
    Choice::Comfort,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];

/// What there is to fly. A new thing to do is a line here and in [`Go::ALL`], a name in [`Go::name`], and what
/// it does in `App::fly_to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Photographs,
    /// Over a lake at eleven, with ninety others.
    Push,
    About,
    /// Behind somebody who flies to be caught.
    Follow,
    /// From cold on the ramp: start, taxi out behind a leader, and follow him up.
    Ramp,
    TakeOff,
    Land,
    StraightIn,
    First,
}

impl Go {
    pub const ALL: [Go; 9] = [Go::Photographs, Go::Push, Go::About, Go::TakeOff, Go::Land, Go::StraightIn, Go::Follow, Go::Ramp, Go::First];

    /// `learner` has yet to land without help.
    pub fn name(self, learner: bool) -> &'static str {
        match self {
            Go::Photographs => "PHOTOGRAPHS FOR DOT",
            Go::Push => "THE PUSH",
            Go::About => "FLY ABOUT",
            Go::Follow => "FOLLOW A FRIEND",
            Go::Ramp => "FROM THE RAMP",
            Go::TakeOff => "TAKE OFF",
            Go::Land if learner => "LEARN TO LAND",
            Go::Land => "THE OVERHEAD AND LAND",
            Go::StraightIn => "LAND, STRAIGHT IN",
            Go::First => "THE FIRST FLIGHT AGAIN",
        }
    }
}

/// Presses that move through a menu, each true for one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Presses {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub choose: bool,
    pub back: bool,
}

/// Turns buttons, keys, a stick or a thumb into [`Presses`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Reader {
    /// Which way the stick or the thumb leans: right, then up.
    leaning: [i8; 2],
    /// Where the thumb landed on the remote's pad.
    landed: Option<[f32; 2]>,
}

impl Reader {
    pub fn read(&mut self, input: &DeviceInput) -> Presses {
        if input.touching == 0 {
            self.landed = None;
        }
        let slide = match Device::from_u32(input.device) {
            Device::Pad => input.left,
            // Measured from where it landed: a thumb that comes down on the ring has not slid there.
            Device::Remote if input.touching != 0 => {
                let [x, y] = *self.landed.get_or_insert(input.touch);
                [input.touch[0] - x, input.touch[1] - y]
            }
            _ => [0.0; 2],
        };
        // One step each time the stick leaves the middle.
        let step: [i8; 2] = std::array::from_fn(|i| {
            let (along, across) = (slide[i], slide[1 - i]);
            let leaning = if along.abs() < 0.3 {
                0
            } else if along.abs() > 0.6 && along.abs() > across.abs() {
                along.signum() as i8
            } else {
                self.leaning[i]
            };
            let before = std::mem::replace(&mut self.leaning[i], leaning);
            if leaning != before { leaning } else { 0 }
        });

        let (b, k) = (input.pressed, input.keys_pressed);
        Presses {
            up: b & button::UP != 0 || k & key::UP != 0 || step[1] > 0,
            down: b & button::DOWN != 0 || k & key::DOWN != 0 || step[1] < 0,
            left: b & button::LEFT != 0 || k & key::LEFT != 0 || step[0] < 0,
            right: b & button::RIGHT != 0 || k & key::RIGHT != 0 || step[0] > 0,
            choose: b & (button::A | button::CLICK | button::PLAY_PAUSE) != 0 || k & (key::ENTER | key::SPACE) != 0,
            back: b & (button::MENU | button::B) != 0 || k & key::ESCAPE != 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Menu {
    pub page: Page,
    /// The line of the pause menu that is lit.
    pub item: usize,
    /// The old game is there to go to.
    pub classic: bool,
    /// Paused in the first flight.
    pub first: bool,
}

impl Menu {
    pub fn choices(&self) -> &'static [Choice] {
        let all: &[Choice] = if self.first { &FIRST } else { &CHOICES };
        if self.classic { all } else { &all[..all.len() - 1] }
    }

    /// The line that is lit.
    pub fn lit(&self) -> Choice {
        self.choices()[self.item]
    }

    pub fn pause(&mut self) {
        if self.page == Page::Flying {
            *self = Menu { page: Page::Paused, item: 0, ..*self };
        }
    }

    /// What was chosen, if anything. Changing the page is the caller's part.
    pub fn press(&mut self, p: Presses) -> Option<Choice> {
        if self.page != Page::Paused {
            return None;
        }
        if p.up {
            self.item = self.item.saturating_sub(1);
        }
        if p.down {
            self.item = (self.item + 1).min(self.choices().len() - 1);
        }
        if p.back {
            return Some(Choice::Resume);
        }
        p.choose.then_some(self.choices()[self.item])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_stick_moves_once() {
        let mut reader = Reader::default();
        let up = DeviceInput { device: Device::Pad as u32, left: [0.0, 0.9], ..Default::default() };
        assert!(reader.read(&up).up);
        assert!(!reader.read(&up).up);
        reader.read(&DeviceInput::default());
        assert!(reader.read(&up).up);
    }

    #[test]
    fn a_lean_to_the_side_does_not_move_up_or_down() {
        let mut reader = Reader::default();
        let side = DeviceInput { device: Device::Pad as u32, left: [-0.9, 0.65], ..Default::default() };
        assert_eq!(reader.read(&side), Presses { left: true, ..Default::default() });
        assert_eq!(reader.read(&side), Presses::default());
    }

    #[test]
    fn a_ring_press_moves_and_a_centre_press_chooses() {
        let mut reader = Reader::default();
        let press = |b| DeviceInput { device: Device::Remote as u32, pressed: b, ..Default::default() };
        assert_eq!(reader.read(&press(button::DOWN)), Presses { down: true, ..Default::default() });
        assert_eq!(reader.read(&press(button::CLICK)), Presses { choose: true, ..Default::default() });
    }

    #[test]
    fn back_resumes_a_paused_flight() {
        let mut menu = Menu { page: Page::Flying, item: 3, ..Default::default() };
        assert_eq!(menu.press(Presses { back: true, ..Default::default() }), None);
        menu.pause();
        assert_eq!((menu.page, menu.item), (Page::Paused, 0));
        assert_eq!(menu.press(Presses { back: true, ..Default::default() }), Some(Choice::Resume));
    }
}
