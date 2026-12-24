//! Which screen the player is on, and what a press does there.
//!
//! Apple's rule for a game on the television: Back pauses a flight, Back again resumes it, and only at
//! the top level does Back leave for the Home Screen. No app can send itself there, so on the title the
//! button is handed to the system.

use crate::craft::Craft;
use crate::crew::Crew;
use crate::mission::list;
use crate::helo::Sortie;
use crate::scene::{Kind, Scene};
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Map, maps};

/// Where somebody is with today, if it has steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Daily {
    #[default]
    None,
    /// Not begun, and begun but gone from.
    Offered,
    Begun,
    /// In the middle of it, on the ground, and in its flight.
    Walks,
    Flies,
}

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
    /// A day of a campaign from door to door: begin it, or go on with it. And once in it, straight to its flight, or have done.
    Day,
    Flight,
    EndDay,
    /// The desk, on the days of a campaign: see inbox/.
    Mail,
    Album,
    View,
    /// Help, size of text, units and buttons, on a page of their own.
    Comfort,
    /// Leave the first flight.
    Skip,
    /// How much of the flying is done for the player in the helicopter, and what its controls do.
    HelicopterHelp,
    HelicopterControls,
    /// Change seats with whoever else is in the helicopter, and stop playing.
    Seats,
    Leave,
    /// Sound on or off. Left and right make it quieter and louder.
    Sound,
    /// By thumb or by tilting the phone. Only a phone that can feel it has this.
    Steer,
    /// The jet finds the way back and flies the circuit, for somebody with a remote to lean on.
    Home,
    /// Another station, or none, for a remote. Everybody else has a button for it.
    Radio,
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

/// In the helicopter, whose help and controls are its own.
const IN_HELICOPTER: [Choice; 10] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::HelicopterHelp,
    Choice::HelicopterControls,
    Choice::View,
    Choice::Sound,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];

/// With two people in it. There is one picture, so there is no view to choose.
const IN_CREW: [Choice; 11] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::HelicopterHelp,
    Choice::HelicopterControls,
    Choice::Leave,
    Choice::Sound,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];

const IN_CREW_ALONE: [Choice; 10] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::HelicopterHelp,
    Choice::HelicopterControls,
    Choice::Sound,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];

/// Backing up a C-17, by two people and by one.
const ON_THE_RAMP: [Choice; 9] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::Leave,
    Choice::Sound,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];
const ON_THE_RAMP_ALONE: [Choice; 8] =
    [Choice::Resume, Choice::Restart, Choice::Else, Choice::Seats, Choice::Sound, Choice::Credits, Choice::End, Choice::Classic];

/// The same three with [`Choice::Steer`] after the sound.
const FIRST_TILTS: [Choice; 8] = with_steer(&FIRST);
const CHOICES_TILTS: [Choice; 11] = with_steer(&CHOICES);
const IN_HELICOPTER_TILTS: [Choice; 11] = with_steer(&IN_HELICOPTER);

const fn with_steer<const N: usize, const M: usize>(all: &[Choice; N]) -> [Choice; M] {
    let mut out = [Choice::Steer; M];
    let (mut from, mut to) = (0, 0);
    while from < N {
        out[to] = all[from];
        to += if matches!(all[from], Choice::Sound) { 2 } else { 1 };
        from += 1;
    }
    out
}

/// What there is to fly. A new thing to do is a line here, a word in [`Go::WORDS`], a name in [`Go::name`] and what the player
/// does in [`Go::does`], a place in one of the groups in choose.rs, and what it begins in `App::set_out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    Photographs,
    /// Over a lake at eleven, with ninety others.
    Push,
    /// Home along the river, as low as one dares.
    Low,
    /// Over the fair on the last note, and before that round and round with somebody on the wing.
    Flypast,
    Lead,
    /// Into cloud behind somebody, by the rules for it.
    Trail,
    /// A C-17, backwards, with somebody on its ramp.
    Back,
    /// A small aeroplane, and a gravel bar in the river.
    Gravel,
    About,
    /// Up beside somebody who is going round.
    Follow,
    /// The same with a person in each jet.
    Pair,
    /// From cold on the ramp: start, taxi out behind a leader, and follow him up.
    Ramp,
    TakeOff,
    Land,
    StraightIn,
    First,
    /// Flown for an instructor, who fills in a sheet.
    Loop,
    KnikArm,
    /// The same as [`Go::Ramp`], for runway 06.
    Ramp06,
    TakeOff24,
    TakeOff06,
    Break06,
    Break24,
    Palmer,
    /// In the helicopter: each is a sortie of its own.
    Clearing,
    Ship,
    Rescue,
    /// One flies and one works the winch.
    Crew,
    Hover,
    /// And the ones that somebody talks the player through.
    Still,
    Lift,
    Dusk,
    /// Down without the engines.
    Auto,
    /// In and out of snowed-up clearings.
    Snow,
    /// In the trainer, over the first map.
    SchoolAbout,
    SchoolOff,
    SchoolOverhead,
    SchoolStraightIn,
    SchoolFollow,
    /// In the tug or the truck, wherever they like.
    Drive,
    /// An errand: by truck and on foot.
    Errand,
    /// Today, from door to door, from wherever he is in it. Its place in the menu is its own.
    Day,
    /// A small one with four propellers, round a hangar.
    Drone,
    /// A jet behind it.
    Tow,
    /// Laps of the runway.
    Closed,
    /// Against Halo, with a camera.
    Duel,
    /// One radio between two of them.
    NoRadio,
}

impl Go {
    /// What each is called in the record: first the country, by which the web page knows what to fetch.
    const WORDS: [(&str, Go); 47] = [
        ("canyon-photographs", Go::Photographs),
        ("canyon-about", Go::About),
        ("canyon-take-off", Go::TakeOff),
        ("canyon-overhead", Go::Land),
        ("canyon-straight-in", Go::StraightIn),
        ("canyon-follow", Go::Follow),
        ("canyon-pair", Go::Pair),
        ("canyon-ramp", Go::Ramp),
        ("canyon-first", Go::First),
        ("canyon-school-about", Go::SchoolAbout),
        ("canyon-school-off", Go::SchoolOff),
        ("canyon-school-overhead", Go::SchoolOverhead),
        ("canyon-school-straight-in", Go::SchoolStraightIn),
        ("canyon-school-follow", Go::SchoolFollow),
        ("canyon-school-loop", Go::Loop),
        ("canyon-school-closed", Go::Closed),
        ("canyon-school-no-radio", Go::NoRadio),
        ("canyon-heli-clearing", Go::Clearing),
        ("canyon-heli-ship", Go::Ship),
        ("canyon-heli-rescue", Go::Rescue),
        ("canyon-heli-crew", Go::Crew),
        ("canyon-heli-free", Go::Hover),
        ("alaska-heli-hover", Go::Still),
        ("alaska-heli-winch", Go::Lift),
        ("alaska-heli-dusk", Go::Dusk),
        ("canyon-heli-auto", Go::Auto),
        ("alaska-heli-snow", Go::Snow),
        ("alaska-push", Go::Push),
        ("alaska-halo", Go::Duel),
        ("alaska-low", Go::Low),
        ("alaska-flypast", Go::Flypast),
        ("alaska-lead", Go::Lead),
        ("alaska-trail", Go::Trail),
        ("alaska-back", Go::Back),
        ("alaska-drive", Go::Drive),
        ("alaska-errand", Go::Errand),
        ("alaska-day", Go::Day),
        ("alaska-drone", Go::Drone),
        ("alaska-tow", Go::Tow),
        ("alaska-bar", Go::Gravel),
        ("alaska-knik", Go::KnikArm),
        ("alaska-ramp-06", Go::Ramp06),
        ("alaska-off-24", Go::TakeOff24),
        ("alaska-off-06", Go::TakeOff06),
        ("alaska-break-06", Go::Break06),
        ("alaska-break-24", Go::Break24),
        ("alaska-palmer", Go::Palmer),
    ];

    pub fn all() -> impl Iterator<Item = Go> {
        Go::WORDS.into_iter().map(|(_, go)| go)
    }

    /// Where it is flown.
    pub fn map(self) -> &'static Map {
        if self.word().is_some_and(|w| w.starts_with("alaska")) { &maps::ALASKA } else { &maps::CANYON }
    }

    /// What it is to do in the helicopter, if it is flown in that.
    pub fn sortie(self) -> Option<Sortie> {
        Some(match self {
            Go::Clearing => Sortie::clearing(),
            Go::Ship => Sortie::deck(0.5),
            Go::Rescue => Sortie::winch(),
            Go::Crew => Crew::sortie(),
            Go::Hover => Sortie::home(),
            Go::Still | Go::Lift | Go::Dusk | Go::Snow | Go::Auto => Scene::sortie(self.scene()?),
            _ => return None,
        })
    }

    /// What flies it.
    pub fn craft(self) -> Craft {
        if self.sortie().is_some() {
            Craft::Heron
        } else if self == Go::Gravel {
            Craft::Cub
        } else if self.word().is_some_and(|w| w.starts_with("canyon-school")) {
            Craft::Swift
        } else {
            Craft::Raptor
        }
    }

    pub fn scene(self) -> Option<Kind> {
        match self {
            Go::Still => Some(Kind::Hover),
            Go::Lift => Some(Kind::Lift),
            Go::Dusk => Some(Kind::Dusk),
            Go::Snow => Some(Kind::Snow),
            Go::Auto => Some(Kind::Auto),
            _ => None,
        }
    }

    /// The mission it is, if it is one, by its name in `mission::list`.
    pub fn mission(self) -> Option<&'static str> {
        match self {
            Go::Photographs => Some("topside"),
            Go::Push => Some("push"),
            Go::Duel => Some("halo"),
            Go::Low => Some("low"),
            Go::Flypast => Some("flypast"),
            Go::Lead => Some("hold"),
            Go::Trail => Some("trail"),
            Go::Loop => Some("loop"),
            Go::Closed => Some("closed"),
            Go::Follow => Some("rejoin"),
            Go::SchoolFollow => Some("rejoin-school"),
            _ => None,
        }
    }
    pub fn of_mission(id: &str) -> Option<Go> {
        if list::find(id).is_some_and(|m| !m.light[0].is_empty()) {
            return Some(Go::Photographs);
        }
        Go::WORDS.iter().map(|(_, go)| *go).find(|go| go.mission() == Some(id))
    }

    pub fn word(self) -> Option<&'static str> {
        Go::WORDS.iter().find(|(_, go)| *go == self).map(|(word, _)| *word)
    }
    pub fn read(word: &str) -> Option<Go> {
        Go::WORDS.iter().find(|(w, _)| *w == word).map(|(_, go)| *go)
    }

    /// The runway it is about: the field, and the number at the end that is used.
    pub fn runway(self) -> Option<[&'static str; 2]> {
        match self {
            Go::TakeOff24 | Go::Break24 => Some(["Elmendorf", "24"]),
            Go::Ramp06 | Go::TakeOff06 | Go::Break06 => Some(["Elmendorf", "06"]),
            Go::Palmer => Some(["Palmer", "34"]),
            _ => None,
        }
    }

    /// `learner` has yet to land without help.
    pub fn name(self, learner: bool) -> &'static str {
        match self {
            Go::Photographs => "PHOTOGRAPHS FOR DOT",
            Go::Push => "THE PUSH",
            Go::Duel => "DOGFIGHT WITH HALO",
            Go::Low => "THE LOW ROUTE",
            Go::Flypast => "SIX SECONDS AT THE FAIR",
            Go::Lead => "LEAD SOMEBODY",
            Go::Trail => "TRAIL DEPARTURE",
            Go::About | Go::SchoolAbout => "FLY ABOUT",
            Go::Follow => "JOIN UP, IN THE F-22",
            Go::SchoolFollow => "JOIN UP, IN THE TRAINER",
            Go::Pair => "JOIN UP",
            Go::Back => "BACK UP A C-17",
            Go::Drive => "DRIVE ABOUT",
            Go::Day => "THE DAY",
            Go::Errand => "THROUGH THE GATE TO THE JET",
            Go::Drone => "RACE A SMALL DRONE",
            Go::Tow => "TOW A JET",
            Go::Gravel => "LAND ON A GRAVEL BAR",
            Go::Ramp => "FROM THE RAMP",
            Go::TakeOff | Go::SchoolOff => "TAKE OFF",
            Go::Land if learner => "LEARN TO LAND",
            Go::Land | Go::SchoolOverhead => "THE OVERHEAD AND LAND",
            Go::StraightIn | Go::SchoolStraightIn => "LAND, STRAIGHT IN",
            Go::First => "THE FIRST FLIGHT AGAIN",
            Go::Loop => "THE LOOP",
            Go::Closed => "LAPS OF THE RUNWAY",
            Go::NoRadio => "ONE RADIO, NO TALKING",
            Go::KnikArm => "OVER THE KNIK ARM",
            Go::Ramp06 => "FROM THE RAMP",
            Go::TakeOff24 => "TAKE OFF, RUNWAY 24",
            Go::TakeOff06 => "TAKE OFF, RUNWAY 06",
            Go::Break06 => "OVERHEAD, RUNWAY 06",
            Go::Break24 => "OVERHEAD, RUNWAY 24",
            Go::Palmer => "LAND AT PALMER",
            Go::Clearing => "LAND IN A CLEARING",
            Go::Ship => "LAND ON A SHIP",
            Go::Rescue => "RESCUE A SWIMMER",
            Go::Crew => "THE HOIST",
            Go::Hover => "FLY ABOUT",
            Go::Still => "LEARN TO HOVER",
            Go::Lift => "WINCH BY VOICE",
            Go::Dusk => "WINCH IN THE DARK",
            Go::Snow => "LAND IN LOOSE SNOW",
            Go::Auto => "LAND WITHOUT ENGINES",
        }
    }

    /// There is something for a second person to do in it.
    pub fn takes_two(self) -> bool {
        matches!(self, Go::Crew | Go::Back | Go::Pair | Go::NoRadio | Go::Tow)
    }

    /// What the player does, in one plain line. Nothing in it that the flight does not do.
    pub fn does(self) -> &'static str {
        match self {
            Go::Photographs => "FLY PAST A PHOTOGRAPHER AND SEE THE PICTURE",
            Go::Low => "DOWN A RIVER AS LOW AS YOU DARE",
            Go::Duel => "PUT THE CIRCLE ON HIM AND HOLD IT. NO WEAPONS",
            Go::Flypast => "BE OVER THE FAIR ON THE LAST NOTE OF THE SONG",
            Go::Gravel => "LOOK A RIVER BAR OVER, LAND ON IT AND LEAVE AGAIN",
            Go::Push => "WAIT WITH NINETY OTHERS AND LEAVE ON THE SECOND",
            Go::Lead => "TURN GENTLY, WITH SOMEBODY ON YOUR WING",
            Go::Trail => "INTO CLOUD BEHIND ANOTHER JET, BY THE CLOCK",
            Go::Follow => "COME UP BESIDE A LEADER WHO IS TURNING",
            Go::Crew => "ONE FLIES AND ONE WORKS THE HOIST",
            Go::Back => "ONE BACKS A C-17 UP, ONE TELLS IT WHEN TO STOP",
            Go::Errand => "ON FOOT AND BY TRUCK: SHOW YOUR CARD AT THE GATE",
            Go::Drone => "ROUND A HANGAR, AGAINST ONE THAT FLIES ITSELF",
            Go::Drive => "DRIVE A TUG OR A TRUCK, AS FAR AS ANCHORAGE",
            Go::Tow => "TOW A JET INTO LINE WITHOUT HITTING ANYTHING",
            Go::Pair => "ONE LEADS THE TURN AND ONE JOINS UP",
            Go::NoRadio => "TALK WITH YOUR HANDS AND SEE WHAT HE TOOK IT FOR",
            Go::Land => "ROUND THE FIELD AND DOWN, IN THE F-22",
            Go::SchoolFollow => "CUT THE CORNER AND COME UP BESIDE A LEADER",
            Go::Loop => "UP, OVER AND ROUND, WITH AN INSTRUCTOR BEHIND YOU",
            Go::Closed => "TOUCH THE RUNWAY AND GO ROUND, THREE TIMES",
            Go::First => "THE CONTROLS, ONE AT A TIME",
            Go::Still => "STAY OVER A SQUARE WHILE SOMEBODY TALKS YOU THROUGH",
            Go::Clearing => "DOWN BETWEEN THE TREES",
            Go::Ship => "DOWN ON A DECK THAT MOVES",
            Go::Rescue => "HOLD STILL OVER A SWIMMER WHILE THE WINCH WORKS",
            Go::Lift => "YOU CANNOT SEE HIM. GO WHERE THE VOICE SAYS",
            Go::Dusk => "THE SAME BY VOICE, WITH LITTLE LIGHT LEFT",
            Go::Snow => "LAND BEFORE THE SNOW YOU BLOW UP HIDES THE GROUND",
            Go::Auto => "THE ENGINES STOP. ONE PULL AT THE BOTTOM",
            _ => "NOTHING TO DO BUT FLY",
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
    /// It is the helicopter that is being flown.
    pub helicopter: bool,
    /// By a crew of two; and more than one person is playing.
    pub crew: bool,
    pub several: bool,
    /// It is the C-17 on the ground.
    pub backs: bool,
    /// There are days of a campaign to begin at a desk.
    pub mail: bool,
    /// And one of them goes from door to door.
    pub day: Daily,
    /// The phone can feel how it is held.
    pub tilts: bool,
    /// There is a radio to turn, and a view that is not in the usual lines, for somebody with a remote.
    pub radio: bool,
    pub home: bool,
    pub views: bool,
}

impl Menu {
    pub fn choices(&self) -> Vec<Choice> {
        let mut all = self.usual().to_vec();
        if !self.first {
            let day: &[Choice] = match self.day {
                Daily::None => &[],
                Daily::Offered | Daily::Begun => &[Choice::Day],
                Daily::Walks => &[Choice::Flight, Choice::EndDay],
                Daily::Flies => &[Choice::Day, Choice::EndDay],
            };
            all.splice(1..1, day.iter().copied().chain(self.mail.then_some(Choice::Mail)));
        }
        if self.home {
            all.insert(1, Choice::Home);
        }
        if let Some(sound) = all.iter().position(|c| *c == Choice::Sound) {
            all.splice(sound..sound, self.views.then_some(Choice::View).into_iter().chain(self.radio.then_some(Choice::Radio)));
        }
        all
    }
    fn usual(&self) -> &'static [Choice] {
        if self.backs {
            let all: &[Choice] = if self.several { &ON_THE_RAMP } else { &ON_THE_RAMP_ALONE };
            return if self.classic { all } else { &all[..all.len() - 1] };
        }
        if self.crew {
            // One person cannot leave it to nobody.
            let all: &[Choice] = if self.several { &IN_CREW } else { &IN_CREW_ALONE };
            return if self.classic { all } else { &all[..all.len() - 1] };
        }
        let all: &[Choice] = match (self.helicopter, self.first, self.tilts) {
            (true, _, false) => &IN_HELICOPTER,
            (true, _, true) => &IN_HELICOPTER_TILTS,
            (_, true, false) => &FIRST,
            (_, true, true) => &FIRST_TILTS,
            (_, _, false) => &CHOICES,
            (_, _, true) => &CHOICES_TILTS,
        };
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
    fn a_phone_that_feels_how_it_is_held_has_one_line_more() {
        for (helicopter, first) in [(false, false), (false, true), (true, false)] {
            let menu = |tilts| Menu { classic: true, helicopter, first, tilts, ..Default::default() }.choices();
            let (plain, more) = (menu(false), menu(true));
            let at = more.iter().position(|c| *c == Choice::Steer).unwrap();
            assert_eq!(more[at - 1], Choice::Sound);
            assert_eq!([&more[..at], &more[at + 1..]].concat(), plain);
        }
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
