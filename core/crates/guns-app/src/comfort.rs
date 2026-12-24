//! Making the game fit a person: size of lettering, units, which hand, which way is up, and which button does
//! what. All of it is applied to the controls before anything else reads them, so nothing else has to know.

use crate::pads::KINDS;
use crate::remote::End;
use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    #[default]
    Both,
    /// One hand, on the left of a keyboard or the left stick.
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Key,
    Button,
}

/// Two controls that have changed places, by bit number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Swap {
    kind: Kind,
    a: u8,
    b: u8,
}
const SWAPS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Comfort {
    pub large: bool,
    pub metric: bool,
    /// Push up to climb.
    pub up: bool,
    pub reach: Reach,
    pub(crate) swaps: [Option<Swap>; SWAPS],
    /// The one hand is looking, not flying: from a press of the stick until it comes back to the middle.
    pub(crate) looking: bool,
    /// A thumb on glass is the stick now, and does not point.
    pub(crate) pulls: bool,
    /// The phone itself is the stick now.
    pub(crate) tilted: bool,
    /// Which hand has the ring of a remote that is held sideways.
    pub ring: End,
    /// Controllers, by model, whose A comes as B and whose X comes as Y.
    pub faces: [Option<u32>; KINDS],
    /// Whether whoever has the menu holds one of them.
    pub(crate) turned: bool,
}

const REACH: [(&str, Reach); 3] = [("both", Reach::Both), ("left", Reach::Left), ("right", Reach::Right)];

impl Comfort {
    pub fn read_line(&mut self, name: &str, rest: &str) {
        let mut words = rest.split_ascii_whitespace();
        let mut word = || words.next().unwrap_or("");
        match name {
            "text" => self.large = word() == "large",
            "units" => self.metric = word() == "metric",
            "climb" => self.up = word() == "up",
            "faces" => {
                if let (Ok(model), Some(room)) = (word().parse(), self.faces.iter_mut().find(|f| f.is_none())) {
                    *room = Some(model);
                }
            }
            "ring" => self.ring = if word() == "right" { End::Right } else { End::Left },
            "hands" => {
                let w = word();
                self.reach = REACH.iter().find(|(n, _)| *n == w).map_or(Reach::Both, |(_, r)| *r);
            }
            "swap" => {
                let kind = if word() == "key" { Kind::Key } else { Kind::Button };
                if let (Ok(a), Ok(b)) = (word().parse::<u8>(), word().parse::<u8>())
                    && a < 32
                    && b < 32
                {
                    self.swap(kind, a, b);
                }
            }
            _ => {}
        }
    }

    pub fn write(&self) -> String {
        let pick = |on: bool, a: &'static str, b: &'static str| if on { a } else { b };
        let reach = REACH.iter().find(|(_, r)| *r == self.reach).map_or("both", |(n, _)| n);
        let mut out = format!(
            "text {}\nunits {}\nclimb {}\nhands {reach}\n",
            pick(self.large, "large", "normal"),
            pick(self.metric, "metric", "pilot"),
            pick(self.up, "up", "back")
        );
        if self.ring == End::Right {
            out += "ring right\n";
        }
        for model in self.faces.iter().flatten() {
            out += &format!("faces {model}\n");
        }
        for s in self.swaps.iter().flatten() {
            out += &format!("swap {} {} {}\n", pick(s.kind == Kind::Key, "key", "button"), s.a, s.b);
        }
        out
    }

    /// Let two controls change places. Pause always stays where it is, or there would be no way back.
    pub fn swap(&mut self, kind: Kind, a: u8, b: u8) -> bool {
        let pause = if kind == Kind::Key { key::ESCAPE } else { button::MENU };
        if a == b || 1u32 << a == pause || 1 << b == pause {
            return false;
        }
        let Some(room) = self.swaps.iter_mut().find(|s| s.is_none()) else { return false };
        *room = Some(Swap { kind, a, b });
        true
    }
    pub fn moved(&self) -> bool {
        self.swaps.iter().any(Option::is_some)
    }
    pub fn put_back(&mut self) {
        self.swaps = Default::default();
    }

    /// The four buttons of this model are the other way about, or are not after all.
    pub fn change_faces(&mut self, model: u32) {
        if let Some(it) = self.faces.iter_mut().find(|f| **f == Some(model)) {
            *it = None;
        } else {
            // With no room the one that was told of first is forgotten.
            let room = self.faces.iter().position(Option::is_none).unwrap_or(0);
            self.faces[room] = Some(model);
        }
    }

    /// Where on the hardware a control is now, by bit number.
    pub fn place(&self, kind: Kind, bit: u8) -> u8 {
        // The swaps as the hands meet them, undone from the last.
        self.swaps.iter().flatten().rev().filter(|s| s.kind == kind).fold(bit, |at, s| {
            if at == s.a {
                s.b
            } else if at == s.b {
                s.a
            } else {
                at
            }
        })
    }

    fn moved_bits(&self, kind: Kind, bits: u32) -> u32 {
        self.swaps.iter().flatten().filter(|s| s.kind == kind).fold(bits, |bits, s| {
            let differ = (bits >> s.a ^ bits >> s.b) & 1;
            bits ^ (differ << s.a | differ << s.b)
        })
    }

    /// The controls as the game should read them, for flying and for menus alike.
    pub fn settle(&self, raw: &DeviceInput) -> DeviceInput {
        DeviceInput {
            buttons: self.moved_bits(Kind::Button, raw.buttons),
            pressed: self.moved_bits(Kind::Button, raw.pressed),
            keys: self.moved_bits(Kind::Key, raw.keys),
            keys_pressed: self.moved_bits(Kind::Key, raw.keys_pressed),
            ..*raw
        }
    }

    /// For the air only: one hand, which way is up, and a finger on glass, which flies like a stick.
    /// `helped` hands take a finger for a stick.
    pub fn for_flying(&mut self, input: &DeviceInput, helped: bool) -> DeviceInput {
        let mut out = *input;
        match Device::from_u32(input.device) {
            Device::Touch if helped => {
                out.device = Device::Pad as u32;
                // It points where to go, so up is up whatever a stick would do. A phone that is tilted is the stick.
                if !self.tilted {
                    out.left[1] = -out.left[1];
                }
                // A finger that rests before it moves is about to fly, not to press.
                out.buttons &= !button::A;
                out.pressed &= !button::A;
            }
            Device::Pad => self.one_stick(&mut out),
            Device::Keyboard => self.half_a_keyboard(&mut out),
            _ => {}
        }
        // Easy flying on glass points already.
        let points = helped && !self.tilted && Device::from_u32(input.device) == Device::Touch;
        if self.up && !points {
            out.left[1] = -out.left[1];
            out.keys = swapped(out.keys, key::UP, key::DOWN);
        }
        out
    }

    fn one_stick(&mut self, out: &mut DeviceInput) {
        let (stick, press, faster, slower) = match self.reach {
            Reach::Both => return,
            Reach::Left => (out.left, button::L3, button::LB, 0),
            Reach::Right => (out.right, button::R3, button::RB, 1),
        };
        let resting = stick[0].abs() < 0.2 && stick[1].abs() < 0.2;
        self.looking = out.buttons & press != 0 || self.looking && !resting;
        let trigger = out.triggers[slower];
        out.triggers = [trigger, if out.buttons & faster != 0 { 1.0 } else { 0.0 }];
        (out.left, out.right) = if self.looking { ([0.0; 2], stick) } else { (stick, [0.0; 2]) };
        if self.reach == Reach::Right && out.pressed & button::Y != 0 {
            // The cross is under the other thumb.
            out.pressed |= button::DOWN;
        }
        out.buttons &= !(button::L3 | button::R3 | button::LB | button::RB);
        out.pressed &= !(button::L3 | button::R3 | button::LB | button::RB);
    }

    /// All of flying under one hand. Left: W A S D fly, T and G are power, R is the
    /// wheels, and space held turns them to
    /// looking. Right: the arrows fly, P and L are power, K is the wheels, and Enter held looks.
    fn half_a_keyboard(&self, out: &mut DeviceInput) {
        let (from, look, power, wheels) = match self.reach {
            Reach::Both => return,
            Reach::Left => ([key::W, key::S, key::A, key::D], key::SPACE, [key::T, key::G], key::R),
            Reach::Right => ([key::UP, key::DOWN, key::LEFT, key::RIGHT], key::ENTER, [key::P, key::L], key::K),
        };
        let to = if out.keys & look != 0 { [key::I, key::K, key::J, key::L] } else { [key::UP, key::DOWN, key::LEFT, key::RIGHT] };
        let spare = key::ESCAPE | key::C | key::H | key::TAB;
        let turn = |bits: u32| {
            let pairs = from.iter().zip(to).chain(power.iter().zip([key::W, key::S])).chain([(&wheels, key::G)]);
            pairs.filter(|(f, _)| bits & **f != 0).fold(bits & spare, |b, (_, t)| b | t)
        };
        (out.keys, out.keys_pressed) = (turn(out.keys), turn(out.keys_pressed));
    }
}

fn swapped(bits: u32, a: u32, b: u32) -> u32 {
    let rest = bits & !(a | b);
    rest | if bits & a != 0 { b } else { 0 } | if bits & b != 0 { a } else { 0 }
}

/// Lines of the page where all this is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Done,
    Pilot,
    /// Easy flying, in place of the jet's own controls.
    Easy,
    Help,
    Text,
    Units,
    /// What the radio in a truck says, in words.
    Radio,
    /// Whether load dims sight.
    Sight,
    Climb,
    /// Which way round a remote is held.
    Ring,
    /// A for B, and X for Y, on this kind of controller.
    Faces,
    Hands,
    Move,
    PutBack,
    /// A card of what every control does.
    Controls,
    /// Which of two flight models. Only for people who will know.
    Handling,
}

/// That page, while it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    pub item: usize,
    pub moving: Moving,
}

/// Moving a button to another place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Moving {
    #[default]
    No,
    /// Waiting for the one to be moved, then for where it goes.
    Which,
    Where(Kind, u8),
}

impl Desk {
    pub fn rows(comfort: &Comfort, device: Device, helped: bool) -> Vec<Row> {
        let mut rows = vec![Row::Done, Row::Controls, Row::Pilot];
        // The remote is always easy.
        rows.extend(if device == Device::Remote { [Row::Ring, Row::Climb] } else { [Row::Easy, Row::Climb] });
        if device == Device::Pad {
            rows.push(Row::Faces);
        }
        rows.extend([Row::Help, Row::Text, Row::Radio, Row::Units, Row::Sight]);
        // On the remote and a phone one hand is enough, and there is nothing to move.
        if !matches!(device, Device::Remote | Device::Touch) {
            rows.extend([Row::Hands, Row::Move]);
            if comfort.moved() {
                rows.push(Row::PutBack);
            }
        }
        if !helped {
            rows.push(Row::Handling);
        }
        rows
    }

    /// Listen for the two presses of a move. `raw` is what the hardware says, before anything is moved.
    pub fn listen(&mut self, comfort: &mut Comfort, raw: &DeviceInput) {
        let one = if raw.keys_pressed != 0 {
            Some((Kind::Key, raw.keys_pressed.trailing_zeros() as u8))
        } else if raw.pressed != 0 {
            Some((Kind::Button, raw.pressed.trailing_zeros() as u8))
        } else {
            None
        };
        let Some((kind, bit)) = one else { return };
        if kind == Kind::Key && 1 << bit == key::ESCAPE || kind == Kind::Button && 1 << bit == button::MENU {
            self.moving = Moving::No;
            return;
        }
        self.moving = match self.moving {
            Moving::Which => Moving::Where(kind, bit),
            Moving::Where(before, from) if before == kind => {
                comfort.swap(kind, from, bit);
                Moving::No
            }
            other => other,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Comfort {
        let mut c = Comfort::default();
        text.lines().filter_map(|l| l.split_once(' ')).for_each(|(a, b)| c.read_line(a, b));
        c
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut c = Comfort { large: true, metric: true, up: true, reach: Reach::Right, ring: End::Right, faces: [Some(9), Some(u32::MAX), None, None], ..Default::default() };
        c.swap(Kind::Key, 1, 6);
        c.swap(Kind::Button, 0, 3);
        assert_eq!(read(&c.write()), c);
        assert_eq!(read("text enormous\nswap key 99 1\nswap\nhands three"), Comfort::default());
    }

    #[test]
    fn a_moved_key_does_the_other_s_work_and_is_drawn_where_it_is() {
        let mut c = Comfort::default();
        let bit = |k: u32| k.trailing_zeros() as u8;
        assert!(c.swap(Kind::Key, bit(key::W), bit(key::I)));
        assert!(c.swap(Kind::Key, bit(key::I), bit(key::P)));
        for k in [key::W, key::I, key::P, key::S] {
            let at = c.place(Kind::Key, bit(k));
            assert_eq!(c.settle(&DeviceInput { keys: 1 << at, ..Default::default() }).keys, k);
        }
        assert!(!c.swap(Kind::Key, bit(key::ESCAPE), bit(key::W)), "there must always be a way out");
        c.put_back();
        assert_eq!(c, Comfort::default());
    }

    #[test]
    fn one_hand_flies_looks_and_has_the_power() {
        let mut c = Comfort { reach: Reach::Right, ..Default::default() };
        let pad = DeviceInput { device: Device::Pad as u32, right: [0.5, -0.5], ..Default::default() };
        assert_eq!(c.for_flying(&pad, true).left, [0.5, -0.5]);
        assert_eq!(c.for_flying(&DeviceInput { buttons: button::RB, ..pad }, true).triggers, [0.0, 1.0]);
        let look = c.for_flying(&DeviceInput { buttons: button::R3, ..pad }, true);
        assert_eq!((look.left, look.right), ([0.0; 2], [0.5, -0.5]));
        assert_eq!(c.for_flying(&pad, true).right, [0.5, -0.5], "until the stick comes back");
        c.for_flying(&DeviceInput { right: [0.0; 2], ..pad }, true);
        assert_eq!(c.for_flying(&pad, true).left, [0.5, -0.5]);

        let mut c = Comfort { reach: Reach::Left, ..Default::default() };
        let keys = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
        assert_eq!(c.for_flying(&keys(key::S | key::D), true).keys, key::DOWN | key::RIGHT);
        assert_eq!(c.for_flying(&keys(key::D | key::SPACE), true).keys, key::L);
        assert_eq!(c.for_flying(&keys(key::T), true).keys, key::W);
    }

    #[test]
    fn up_can_be_up() {
        let mut c = Comfort { up: true, ..Default::default() };
        let keys = DeviceInput { device: Device::Keyboard as u32, keys: key::UP, ..Default::default() };
        assert_eq!(c.for_flying(&keys, true).keys, key::DOWN);
    }

    #[test]
    fn two_presses_move_a_button_and_escape_changes_nothing() {
        let (mut c, mut d) = (Comfort::default(), Desk { moving: Moving::Which, ..Default::default() });
        let press = |k: u32| DeviceInput { keys_pressed: k, keys: k, ..Default::default() };
        d.listen(&mut c, &press(key::W));
        d.listen(&mut c, &press(0));
        d.listen(&mut c, &press(key::P));
        assert_eq!(d.moving, Moving::No);
        assert_eq!(c.settle(&press(key::P)).keys, key::W);
        d.moving = Moving::Which;
        d.listen(&mut c, &press(key::ESCAPE));
        assert_eq!(d.moving, Moving::No);
    }
}
