//! Making the game fit a person: the view, the sound, size of lettering, units, which hand, which way is up, and
//! which button does what. All of it is applied to the controls before anything else reads them, so nothing else has to
//! know.

use crate::gaze::Into;
use crate::menu::Choice;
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
            out.keys_pressed = swapped(out.keys_pressed, key::UP, key::DOWN);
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
        out.triggers = [out.triggers[slower], f32::from(u8::from(out.buttons & faster != 0))];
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
        let spare = key::ESCAPE | key::C | key::H | key::TAB | key::ONE | key::TWO | key::THREE | key::B;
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

/// Lines of the page where all this is chosen. What is used is on the first page; the rest is behind [`Row::More`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Done,
    /// From the seat or from outside, and how wide the seat's picture is.
    View,
    Sound,
    Hud,
    Controls,
    /// Marks to fly toward, a line of advice and lessons. It never changes how anything flies.
    Coach,
    Text,
    Units,
    More,
    /// Out of the rest of it, back to the first page.
    Back,
    /// Easy flying, in place of the aircraft's own controls.
    Easy,
    /// Whether load dims sight.
    Sight,
    /// How much the pilot looks into his turns.
    Look,
    /// Space mine pod look sensitivity.
    PodLook,
    /// Whether the jet pulls itself off the ground.
    PullUp,
    /// What the radio in a truck says, in words.
    Radio,
    Climb,
    /// Which way round a remote is held.
    Ring,
    /// A for B, and X for Y, on this kind of controller.
    Faces,
    Hands,
    Move,
    PutBack,
    /// Which of two flight models. Only for people who will know.
    Handling,
    /// The part of settings for what is being played: what stood on the pause page and is not on it now.
    Game,
    /// One line of that part. Which one is [`Desk::kept`], by its place.
    Trips,
    Kept,
    /// The last line of settings.
    Credits,
}

/// The first page: what is used, and no more than ten lines.
const USED: [Row; 8] = [Row::Done, Row::View, Row::Sound, Row::Controls, Row::Coach, Row::Text, Row::Units, Row::More];

/// The most lines the part for what is being played has.
pub const MOST_KEPT: usize = 16;

/// That page, while it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    pub item: usize,
    pub moving: Moving,
    /// The rest of it is open, behind [`Row::More`].
    pub more: bool,
    /// How wide the view stands at for somebody who has not touched it.
    pub usual: (Into, u8),
    /// The View row also selects which pilot display to use in a fight.
    pub fight: bool,
    /// The part for what is being played is open. Its lines are `kept`: the first `lines` of them, from the pause page.
    pub game: bool,
    pub trips: bool,
    pub kept: [Choice; MOST_KEPT],
    pub lines: usize,
    /// On the line about two players: a press changes seats (so), or the other player leaves.
    pub players: bool,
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
    /// The rest of it, with the line after the way back lit.
    pub fn open(self) -> Desk {
        Desk { more: true, item: 1, ..self }
    }

    /// The first page, with MORE lit: the way back out of the rest of it.
    pub fn shut(self) -> Desk {
        // MORE is a line further down when there is a part for what is being played.
        Desk { more: false, game: false, item: USED.iter().position(|r| *r == Row::More).unwrap_or(0) + usize::from(self.has_game()), ..self }
    }

    /// Whether there is a part for what is being played.
    pub fn has_game(&self) -> bool {
        self.trips || self.lines > 0
    }

    /// That part, with its first line lit.
    pub fn into_game(self) -> Desk {
        Desk { game: true, more: false, item: 1, players: true, ..self }
    }

    /// The lines of the pause page that are in settings now.
    pub fn keep(mut self, kept: impl IntoIterator<Item = Choice>) -> Desk {
        self.kept = [Choice::Resume; MOST_KEPT];
        self.lines = 0;
        for choice in kept {
            if self.lines < MOST_KEPT && !self.kept[..self.lines].contains(&choice) {
                self.kept[self.lines] = choice;
                self.lines += 1;
            }
        }
        self
    }

    /// The line of that part by its place on the page, if it is one.
    pub fn kept_at(&self, item: usize) -> Option<Choice> {
        (self.game && item >= 1 && item <= self.lines).then(|| self.kept[item - 1])
    }

    /// The lines of the page that is open.
    pub fn rows(&self, comfort: &Comfort, device: Device) -> Vec<Row> {
        if self.game {
            let mut rows = vec![Row::Back];
            rows.extend(std::iter::repeat_n(Row::Kept, self.lines));
            if self.trips { rows.push(Row::Trips); }
            return rows;
        }
        if !self.more {
            let mut rows = USED.to_vec();
            if self.has_game() {
                rows.insert(rows.len() - 1, Row::Game);
            }
            rows.push(Row::Credits);
            return rows;
        }
        // The remote is always easy.
        let mut rows = vec![Row::Back, if device == Device::Remote { Row::Ring } else { Row::Easy }, Row::Climb];
        if device == Device::Pad {
            rows.push(Row::Faces);
        }
        if self.fight || device == Device::Touch { rows.push(Row::Hud); }
        rows.extend([Row::Sight, Row::Look, Row::PodLook, Row::PullUp, Row::Radio, Row::Handling]);
        // On the remote and a phone one hand is enough, and there is nothing to move.
        if !matches!(device, Device::Remote | Device::Touch) {
            rows.extend([Row::Hands, Row::Move]);
            if comfort.moved() {
                rows.push(Row::PutBack);
            }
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
        let keys = DeviceInput { device: Device::Keyboard as u32, keys: key::UP, keys_pressed: key::UP, ..Default::default() };
        let pull = c.for_flying(&keys, true);
        assert_eq!((pull.keys, pull.keys_pressed), (key::DOWN, key::DOWN));
        let ease = c.for_flying(&DeviceInput { keys: key::UP | key::DOWN, keys_pressed: key::DOWN, ..keys }, false);
        assert_eq!(ease.keys_pressed, key::UP);
    }

    /// The first page is what is used, and the credits are its last line. The rest is behind MORE, on every
    /// device: "I already fly" and "marks and advice" are one line, and it is not there twice. What stood on the pause page
    /// for what is being played is behind IN THIS GAME, and only when there is some.
    #[test]
    fn what_is_used_is_on_the_first_page_and_the_rest_behind_more() {
        for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
            for reach in [Reach::Both, Reach::Left, Reach::Right] {
                let mut comfort = Comfort { reach, ..Default::default() };
                let desk = Desk::default();
                let last = [Row::Credits];
                assert_eq!(desk.rows(&comfort, device), [USED.as_slice(), &last].concat(), "{device:?} {reach:?}");
                // A line twice is kept once, and no more than there is room for.
                let kept = Desk::default().keep([Choice::Radio, Choice::Radio, Choice::Else]);
                assert_eq!(kept.lines, 2);
                assert_eq!(kept.kept, [Choice::Radio, Choice::Else, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume, Choice::Resume]);
                let mut in_game = USED.to_vec();
                in_game.insert(7, Row::Game);
                in_game.extend(last);
                assert_eq!(kept.rows(&comfort, device), in_game, "{device:?} {reach:?}");
                // That part opens on its first line, and back out of it lands on IN THIS GAME.
                let game = kept.into_game();
                assert_eq!((game.rows(&comfort, device), game.kept_at(game.item)), (vec![Row::Back, Row::Kept, Row::Kept], Some(Choice::Radio)));
                assert_eq!(game.kept_at(0), None);
                let shut = Desk { game: false, item: 7, ..game };
                assert_eq!(shut.rows(&comfort, device)[shut.item], Row::Game);
                assert!(desk.rows(&comfort, device).iter().filter(|r| **r == Row::Coach).count() == 1);
                let rest = Desk { more: true, ..Default::default() }.rows(&comfort, device);
                assert_eq!(rest[0], Row::Back, "{device:?}");
                // The remote is always easy, and says instead which end its ring is at.
                let first = if device == Device::Remote { Row::Ring } else { Row::Easy };
                for row in [first, Row::Climb, Row::Sight, Row::Look, Row::PullUp, Row::Radio, Row::Handling] {
                    assert!(rest.contains(&row), "{device:?} {reach:?} {row:?}");
                }
                assert!(!rest.contains(&Row::More) && rest.len() <= 12, "{device:?} {rest:?}");
                // Only where there is something to move: the remote and a phone have one hand for it all.
                let hands = rest.contains(&Row::Hands);
                assert_eq!(hands, !matches!(device, Device::Remote | Device::Touch), "{device:?}");
                assert_eq!(rest.contains(&Row::Faces), device == Device::Pad, "{device:?}");
                comfort.swap(Kind::Key, 1, 2);
                let rest = Desk { more: true, ..Default::default() }.rows(&comfort, device);
                assert_eq!(rest.contains(&Row::PutBack), hands, "{device:?}");
            }
        }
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
