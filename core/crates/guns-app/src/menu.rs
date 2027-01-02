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
    /// What comes next, where the game opens and when a flight is over: see front.rs.
    Front,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// To the road, in the car that was last driven, where it was left. In a fight the line is called DRIVE.
    SavedDrive,
    #[default]
    Resume,
    /// At the wheel: the car in hand. Left and right change it, behind the page. See [`Choice::turned`].
    Car,
    /// At the wheel: the map, the way to the nearest rally start, the weather over the drive, and the truck's radio.
    Map,
    Rally,
    Weather,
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
    /// Settings, on a page of their own: what is used, and the rest behind more.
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
    /// The fight is over and he flies on where he is. While there is a fight.
    KnockItOff,
    HudScales,
    PracticeSight,
    Padlock,
    /// The fight begins again from where he is, at once. While there is a fight.
    NewFight,
    /// Two players: their seats, and one of them leaving. One line, in settings: see [`Menu::swap_seats`].
    Players,
}

/// For somebody who has been here a minute.
const FIRST: [Choice; 6] = [Choice::Resume, Choice::Skip, Choice::Comfort, Choice::Sound, Choice::End, Choice::Classic];

const CHOICES: [Choice; 8] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Sound,
    Choice::Comfort,
    Choice::Credits,
    Choice::End,
    Choice::Classic,
];

/// In the helicopter, whose help and controls are its own.
const IN_HELICOPTER: [Choice; 8] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::HelicopterHelp,
    Choice::HelicopterControls,
    Choice::Sound,
    Choice::End,
    Choice::Classic,
];

/// With two people in it. There is one picture, so there is no view to choose.
const IN_CREW: [Choice; 9] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::HelicopterHelp,
    Choice::Leave,
    Choice::Sound,
    Choice::End,
    Choice::Classic,
];

const IN_CREW_ALONE: [Choice; 9] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::HelicopterHelp,
    Choice::HelicopterControls,
    Choice::Sound,
    Choice::End,
    Choice::Classic,
];

/// Backing up a C-17, by two people and by one.
const ON_THE_RAMP: [Choice; 8] = [
    Choice::Resume,
    Choice::Restart,
    Choice::Else,
    Choice::Seats,
    Choice::Leave,
    Choice::Sound,
    Choice::End,
    Choice::Classic,
];
const ON_THE_RAMP_ALONE: [Choice; 7] =
    [Choice::Resume, Choice::Restart, Choice::Else, Choice::Seats, Choice::Sound, Choice::End, Choice::Classic];

/// The same three with [`Choice::Steer`] after the sound.
const FIRST_TILTS: [Choice; 7] = with_steer(&FIRST);
const CHOICES_TILTS: [Choice; 9] = with_steer(&CHOICES);
const IN_HELICOPTER_TILTS: [Choice; 9] = with_steer(&IN_HELICOPTER);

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
    /// Low-level pylon air race over Alaskan water, against the clock and a ghost.
    AirRace,
    /// A burning summer hillside above cabins, fought from the air with a bucket and a scooping aeroplane.
    HillFire,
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
    Turnagain,
    TandemRamp,
    TandemArm,
    TandemValley,
    Storm,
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
    /// A loose road against the clock.
    Rally,
    /// A small one with four propellers, round a hangar.
    Drone,
    /// A jet behind it.
    Tow,
    /// Laps of the runway.
    Closed,
    /// One aircraft against another with the gun, one after another, over whatever land is here. It is the first line of the
    /// door and of FLY, and is kept by no word of a country.
    Dogfight,
    /// The practice with a camera, against Halo.
    Duel,
    /// One radio between two of them.
    NoRadio,
    /// On foot in the hangar, up to four people against each other. Not in a browser.
    Hangar,
    /// In open space, flying a pod round an asteroid and into its tunnel. Not in a browser.
    Space,
    /// Two to four people in pods flying into the asteroid mine together. Not in a browser.
    SpaceCoop,
    /// Two to four people in pods fighting in the asteroid mine, first to ten. Not in a browser.
    SpaceMatch,
    MineLink,
    /// Local invitation only. Both walkers stay in the loaded world.
    Alyeska,
    KartSprint,
    /// Free Drive, at the line of the race with captured drones on a friend's field.
    Derby,
    GoldRun,
    Lunar,
    Mars,
    Venus,
    Astronaut,
    Marines,
    Viper,
    Eagle,
}

impl Go {
    /// What each is called in the record: first the country, by which the web page knows what to fetch.
    const WORDS: [(&str, Go); 67] = [
        ("canyon-photographs", Go::Photographs),
        ("canyon-about", Go::About),
        ("canyon-take-off", Go::TakeOff),
        ("canyon-overhead", Go::Land),
        ("canyon-straight-in", Go::StraightIn),
        ("canyon-follow", Go::Follow),
        ("canyon-pair", Go::Pair),
        ("canyon-hangar", Go::Hangar),
        ("space-rock", Go::Space),
        ("space-coop", Go::SpaceCoop),
        ("space-arena", Go::SpaceMatch),
        ("mine-link", Go::MineLink),
        ("moon-rocks", Go::Lunar),
        ("mars", Go::Mars),
        ("venus", Go::Venus),
        ("astronaut", Go::Astronaut),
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
        ("alaska-tandem", Go::Turnagain),
        ("alaska-tandem-ramp", Go::TandemRamp),
        ("alaska-tandem-arm", Go::TandemArm),
        ("canyon-tandem", Go::TandemValley),
        ("canyon-heli-free", Go::Hover),
        ("canyon-storm", Go::Storm),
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
        ("alaska-derby", Go::Derby),
        ("alaska-errand", Go::Errand),
        ("alaska-day", Go::Day),
        ("alaska-rally", Go::Rally),
        ("alaska-drone", Go::Drone),
        ("alaska-tow", Go::Tow),
        ("alaska-bar", Go::Gravel),
        ("alaska-race", Go::AirRace),
        ("alaska-hillfire", Go::HillFire),
        ("alaska-knik", Go::KnikArm),
        ("alaska-ramp-06", Go::Ramp06),
        ("alaska-off-24", Go::TakeOff24),
        ("alaska-off-06", Go::TakeOff06),
        ("alaska-break-06", Go::Break06),
        ("alaska-break-24", Go::Break24),
        ("alaska-palmer", Go::Palmer),
        ("alaska-viper", Go::Viper),
        ("alaska-eagle", Go::Eagle),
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
            Go::Turnagain => Sortie::gunship(crate::raid::START_AT, crate::raid::START_HEADING_DEG, crate::raid::START_HEIGHT_M),
            Go::TandemRamp => Sortie::gunship(Sortie::APRON, Sortie::APRON_HEADING, 0.0),
            Go::TandemArm => Sortie::gunship((-39_000.0,1_000.0), 67.0, 65.0),
            Go::TandemValley => Sortie::gunship(Sortie::home().from, 20.0, 0.0),
            Go::Storm => Sortie { speed: 26.0, height: 105.0, calm: true, livery: guns_core::Livery::Navy, ..Sortie::home() },
            Go::Still | Go::Lift | Go::Dusk | Go::Snow | Go::Auto => Scene::sortie(self.scene()?),
            _ => return None,
        })
    }

    /// What flies it.
    pub fn craft(self) -> Craft {
        if matches!(self, Go::Turnagain | Go::TandemRamp | Go::TandemArm | Go::TandemValley) {
            Craft::Gunship
        } else if self.sortie().is_some() || self == Go::HillFire {
            Craft::Heron
        } else if matches!(self, Go::Gravel | Go::AirRace) {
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
            Go::Eagle | Go::Viper | Go::Ramp06 | Go::TakeOff06 | Go::Break06 => Some(["Elmendorf", "06"]),
            Go::Palmer => Some(["Palmer", "34"]),
            _ => None,
        }
    }

    /// `learner` has yet to land without help.
    pub fn name(self, learner: bool) -> &'static str {
        match self {
            Go::Photographs => "PHOTOGRAPHS FOR DOT",
            Go::Push => "THE PUSH",
            Go::Dogfight => "DOGFIGHT",
            Go::Duel => "FIGHT WITH HALO, NO GUNS",
            Go::Low => "THE LOW ROUTE",
            Go::Flypast => "SIX SECONDS AT THE FAIR",
            Go::Lead => "LEAD SOMEBODY",
            Go::Trail => "TRAIL DEPARTURE",
            Go::About | Go::SchoolAbout => "FREE FLIGHT",
            Go::Follow => "JOIN UP, IN THE F-15EX",
            Go::SchoolFollow => "JOIN UP, IN THE TRAINER",
            Go::Pair => "JOIN UP",
            Go::Back => "BACK UP A C-17",
            Go::Drive => "FREE DRIVE",
            Go::Alyeska => "ALYESKA",
            Go::Marines => "ROBOT MARINES",
            Go::KartSprint => "RUNWAY KARTS",
            Go::Derby => crate::words::DERBY,
            Go::GoldRun => "GOLD RUN",
            Go::Lunar => "MOON ROCKS",
            Go::Mars => "MARS EXPEDITION",
            Go::Venus => "VENUS CLOUD BASE",
            Go::Astronaut => "ASTRONAUT TRAINING",
            Go::Day => "THE DAY",
            Go::Errand => "THROUGH THE GATE TO THE JET",
            Go::Rally => "RALLY OVER HATCHER PASS",
            Go::Drone => "RACE A SMALL DRONE",
            Go::Tow => "TOW A JET",
            Go::Gravel => "LAND ON A GRAVEL BAR",
            Go::AirRace => "AIR RACE",
            Go::HillFire => "HILLSIDE FIRE",
            Go::Ramp => "FROM THE RAMP",
            Go::TakeOff | Go::SchoolOff => "TAKE OFF",
            Go::Land if learner => "LEARN TO LAND",
            Go::Land | Go::SchoolOverhead => "THE OVERHEAD AND LAND",
            Go::StraightIn | Go::SchoolStraightIn => "LAND, STRAIGHT IN",
            Go::First => "THE FIRST FLIGHT AGAIN",
            Go::Loop => "THE LOOP",
            Go::Closed => "LAPS OF THE RUNWAY",
            Go::NoRadio => "ONE RADIO, NO TALKING",
            Go::Hangar => "FOUR PLAYERS, IN THE HANGAR",
            Go::Space => "MINE",
            Go::SpaceCoop => "MINE CO-OP",
            Go::SpaceMatch => "MINE ARENA",
            Go::MineLink => "MINE LINK",
            Go::KnikArm => "OVER THE KNIK ARM",
            Go::Eagle => "F-15EX CIRCUIT",
            Go::Viper => "F-16 CIRCUIT",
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
            Go::Hover => "FREE FLIGHT",
            Go::Turnagain | Go::TandemRamp | Go::TandemArm | Go::TandemValley => crate::words::TANDEM,
            Go::Storm => "STORM WINGS",
            Go::Still => "LEARN TO HOVER",
            Go::Lift => "WINCH BY VOICE",
            Go::Dusk => "WINCH IN THE DARK",
            Go::Snow => "LAND IN LOOSE SNOW",
            Go::Auto => "LAND WITHOUT ENGINES",
        }
    }

    /// There is something for a second person to do in it.
    pub fn takes_two(self) -> bool {
        matches!(self, Go::Turnagain | Go::TandemRamp | Go::TandemArm | Go::TandemValley | Go::Crew | Go::Back | Go::Pair | Go::NoRadio | Go::Tow | Go::AirRace | Go::HillFire | Go::SpaceCoop | Go::SpaceMatch | Go::GoldRun)
    }

    /// What the player does, in one plain line. Nothing in it that the flight does not do.
    pub fn does(self) -> &'static str {
        match self {
            Go::Photographs => "FLY PAST A PHOTOGRAPHER AND SEE THE PICTURE",
            Go::Low => "DOWN A RIVER AS LOW AS YOU DARE",
            Go::Dogfight => "GET BEHIND HIM WITH THE GUN. ONE AFTER ANOTHER",
            Go::Duel => "PUT THE CIRCLE ON HIM AND HOLD IT. NO WEAPONS",
            Go::Flypast => "BE OVER THE FAIR ON THE LAST NOTE OF THE SONG",
            Go::Gravel => "LOOK A RIVER BAR OVER, LAND ON IT AND LEAVE AGAIN",
            Go::AirRace => "PYLONS OVER THE WATER, AGAINST THE CLOCK",
            Go::HillFire => "FIGHT A SUMMER HILLSIDE FIRE WITH A BUCKET AND A SCOOPING AEROPLANE",
            Go::Push => "WAIT WITH NINETY OTHERS AND LEAVE ON THE SECOND",
            Go::Lead => "TURN GENTLY, WITH SOMEBODY ON YOUR WING",
            Go::Trail => "INTO CLOUD BEHIND ANOTHER JET, BY THE CLOCK",
            Go::Follow => "COME UP BESIDE A LEADER WHO IS TURNING",
            Go::Crew => "ONE FLIES AND ONE WORKS THE HOIST",
            Go::Back => "ONE BACKS A C-17 UP, ONE TELLS IT WHEN TO STOP",
            Go::Day => "DRIVE TO YOUR JET, FLY IT AND DRIVE HOME",
            Go::Errand => "ON FOOT AND BY TRUCK: SHOW YOUR CARD AT THE GATE",
            Go::Rally => "THREE MINUTES OF LOOSE ROAD, AGAINST THE CLOCK",
            Go::Drone => "ROUND A HANGAR, AGAINST ONE THAT FLIES ITSELF",
            Go::Alyeska => "SKI OR SNOWBOARD TOGETHER",
            Go::Marines => "TAKE THE TANK FROM THE BEACH INTO TOWN",
            Go::KartSprint => "RACE TWO KARTS DOWN THE RUNWAY",
            Go::Derby => "THREE LAPS OF A FRIEND'S FIELD. CATCH A DRONE AND LET IT GO",
            Go::Mars => "VISIT TWO MARS STATIONS AND SAMPLE THE RED PLANET",
            Go::Venus => "LAND ON A FLOATING BASE AND PICK UP CLOUD SAMPLES",
            Go::Astronaut => "LAND AND TEST THE ROVERS ON THE ALASKA RANGE",
            Go::Lunar => "LAND A SHIP AND BRING BACK THREE KINDS OF MOON ROCK",
            Go::GoldRun => "CUT GOLD AND FILL THE BAY WITH TWO MINING PODS",
            Go::Drive => "EXPLORE ALASKA OR RACE. A ON PAD 2 TO JOIN",
            Go::Tow => "TOW A JET INTO LINE WITHOUT HITTING ANYTHING",
            Go::Pair => "ONE LEADS THE TURN AND ONE JOINS UP",
            Go::NoRadio => "TALK WITH YOUR HANDS AND SEE WHAT HE TOOK IT FOR",
            Go::Hangar => "FIRST TO TEN. THE COMPUTER TAKES THE EMPTY PLACES",
            Go::Space => "FLY A POD ROUND AN ASTEROID AND INTO ITS TUNNEL",
            Go::SpaceCoop => "TWO TO FOUR PODS INTO THE ASTEROID MINE TOGETHER",
            Go::MineLink => "MINE TOGETHER ON MAC AND APPLE TV",
            Go::SpaceMatch => "FIRST TO TEN. BLAST THE ROCK",
            Go::Land => "ROUND THE FIELD AND DOWN, IN THE F-15EX",
            Go::SchoolFollow => "CUT THE CORNER AND COME UP BESIDE A LEADER",
            Go::Loop => "UP, OVER AND ROUND, WITH AN INSTRUCTOR BEHIND YOU",
            Go::Closed => "TOUCH THE RUNWAY AND GO ROUND, THREE TIMES",
            Go::First => "THE CONTROLS, ONE AT A TIME",
            Go::Still => "STAY OVER A SQUARE WHILE SOMEBODY TALKS YOU THROUGH",
            Go::Clearing => "DOWN BETWEEN THE TREES",
            Go::Ship => "DOWN ON A DECK THAT MOVES",
            Go::Rescue => "HOLD STILL OVER A SWIMMER WHILE THE WINCH WORKS",
            Go::Storm => "LEAVE THE AIRFIELD AND FREE THE VALLEY DRAKES",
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
    pub saved_drive: bool,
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
    /// The expedition is on the surface with a rover for each driver.
    pub rover_pair: bool,
    /// It is the C-17 on the ground.
    pub backs: bool,
    /// There are days of a campaign to begin at a desk.
    pub mail: bool,
    /// And one of them goes from door to door.
    pub day: Daily,
    /// There is a front door to go back to.
    pub fronted: bool,
    pub return_to: Option<&'static str>,
    pub driving: bool,
    /// The phone can feel how it is held.
    pub tilts: bool,
    /// There are photographs kept over this map.
    pub album: bool,
    /// There is a radio to turn, and a view that is not in the usual lines, for somebody with a remote or phone.
    pub radio: bool,
    pub home: bool,
    pub views: bool,
    /// A fight is on: it can be knocked off from here.
    pub fight: bool,
    pub practice: bool,
    pub reference: Option<&'static str>,
    /// At the wheel, on the line of the car: which way it was last asked to change. -1 is the car before, 1 the next.
    pub turned: i8,
    /// Inside a game begun from the drive: a sprint, the karts, a resort. The line of the rally is then the way out of it.
    pub game: bool,
}

impl Menu {
    /// The lines of the pause page: five, the first RESUME and the last two the main menu and SETTINGS, so that whatever
    /// is played the way to something else is in the same place. `Pause.rows` in core/lean/Couch.lean. At the wheel the car
    /// in hand is named and left and right change it, and the map is there. In a fight it begins again at once. Anywhere
    /// else the flight begins again.
    pub fn choices(&self) -> Vec<Choice> {
        if self.driving {
            return vec![Choice::Resume, Choice::Car, Choice::Map, Choice::End, Choice::Comfort];
        }
        if self.fight {
            return vec![Choice::Resume, Choice::NewFight, Choice::SavedDrive, Choice::End, Choice::Comfort];
        }
        vec![Choice::Resume, Choice::Restart, Choice::SavedDrive, Choice::End, Choice::Comfort]
    }

    /// The pause page as it was, with everything on it. It is not drawn: [`Menu::kept`] says which of its lines are
    /// in settings now, so that a test can show that nothing that could be reached is lost.
    pub fn before(&self) -> Vec<Choice> {
        if self.driving {
            // While something is going on that was begun from the drive (a game, a race, a route, the base), the line of
            // the rally is the way back to plain driving, as the old RESTART was: DRIVE, or with two, DRIVE TOGETHER. With two
            // drivers that line and their seats are always there, and the map, the weather and the rally give way to them.
            let fourth = if self.game { Choice::Restart } else { Choice::Rally };
            if !self.several {
                return vec![Choice::Resume, Choice::Car, Choice::Map, fourth, Choice::Weather, Choice::Radio, Choice::Comfort, Choice::End];
            }
            return vec![Choice::Resume, Choice::Car, Choice::Restart, Choice::Radio, Choice::Comfort, Choice::Seats, Choice::Leave, Choice::End];
        }
        let mut all = self.usual().to_vec();
        if self.saved_drive { all.insert(0, Choice::SavedDrive); }
        if self.rover_pair {
            all.insert(1, Choice::Leave);
        }
        if !self.first {
            let day: &[Choice] = match self.day {
                Daily::None => &[],
                Daily::Offered | Daily::Begun if self.fronted => &[],
                Daily::Offered | Daily::Begun => &[Choice::Day],
                Daily::Walks => &[Choice::Flight, Choice::EndDay],
                Daily::Flies => &[Choice::Day, Choice::EndDay],
            };
            let mail = self.mail && (!self.fronted || matches!(self.day, Daily::Walks | Daily::Flies));
            all.splice(1..1, day.iter().copied().chain(mail.then_some(Choice::Mail)));
        }
        if self.home {
            all.insert(1, Choice::Home);
        }
        if self.fight {
            all.insert(1, Choice::KnockItOff);
        }
        if let Some(sound) = all.iter().position(|c| *c == Choice::Sound) {
            // Keep the fight within eight rows. Sound is also on the first settings page.
            if self.fight {
                all[sound] = Choice::HudScales;
            } else if self.reference.is_some() {
                all[sound] = Choice::Padlock;
            } else if self.practice {
                all.insert(sound, Choice::PracticeSight);
            }
            all.splice(
                sound..sound,
                self.album.then_some(Choice::Album).into_iter().chain(self.views.then_some(Choice::View)).chain(self.radio.then_some(Choice::Radio)),
            );
        }
        all
    }

    /// What stood on the pause page and stands in settings now, in the part for what is being played: in their old
    /// order, and with two players their seats and leaving as one line at the end. Sound is on the first page of settings and
    /// the credits are its last line; what else there is to fly is a line of the main menu, where that is the way out.
    /// `Pause.nothing_lost` in core/lean/Couch.lean.
    pub fn kept(&self) -> Vec<Choice> {
        let (page, before) = (self.choices(), self.before());
        let mut kept: Vec<Choice> = before
            .iter()
            .copied()
            .filter(|c| !page.contains(c) && !matches!(c, Choice::Sound | Choice::Credits | Choice::Seats | Choice::Leave))
            .filter(|c| *c != Choice::Else || !self.fronted || self.return_to.is_some())
            // In a fight the old RESTART is the page's own NEW FIGHT.
            .filter(|c| *c != Choice::Restart || !self.fight)
            // The view is a line of the first page of settings. In the rover each of two has their own, and this is the one.
            .filter(|c| *c != Choice::View || self.rover_pair)
            .collect();
        if before.iter().any(|c| matches!(c, Choice::Seats | Choice::Leave)) {
            kept.push(Choice::Players);
        }
        kept
    }

    /// In the line of the car, left and right are the car before and the next: the page stays where it is.
    pub fn turns(&self) -> bool {
        self.driving && self.lit() == Choice::Car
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
        self.choices().get(self.item).copied().unwrap_or(Choice::Resume)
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
        if self.turns() && (p.left || p.right) {
            self.turned = if p.left { -1 } else { 1 };
            return Some(Choice::Car);
        }
        self.turned = if p.choose { 1 } else { 0 };
        if p.up {
            self.item = self.item.saturating_sub(1);
        }
        if p.down {
            self.item = (self.item + 1).min(self.choices().len() - 1);
        }
        if p.back {
            return Some(Choice::Resume);
        }
        p.choose.then(|| self.lit())
    }
}

#[test]
fn every_pause_row_selects_what_it_shows_and_back_resumes() {
    for flags in 0u32..1024 {
        let [classic, tilts, several, album, radio, home, views, fight, mail, fronted] =
            [1,2,4,8,16,32,64,128,256,512].map(|n| flags & n != 0);
        for mode in 0..7 {
            let mut menu = Menu { page: Page::Paused, classic, tilts, several, album, radio, home, views, fight, mail, fronted,
                first: mode == 1, crew: mode == 2, backs: mode == 3, helicopter: mode == 4, driving: mode == 5, rover_pair: mode == 6 && several, ..Default::default() };
            let rows = menu.choices();
            assert_eq!(rows[0], Choice::Resume);
            for (i, &row) in rows.iter().enumerate() {
                assert_eq!(menu.item, i);
                assert_eq!(menu.lit(), row);
                assert_eq!(menu.press(Presses { choose: true, ..Default::default() }), Some(row));
                assert_eq!(menu.press(Presses { back: true, ..Default::default() }), Some(Choice::Resume));
                menu.press(Presses { down: true, ..Default::default() });
            }
            assert_eq!(menu.item, rows.len() - 1);
            for _ in &rows { menu.press(Presses { up: true, ..Default::default() }); }
            assert_eq!(menu.item, 0);
        }
    }
}

    /// A line of the page as Lean writes it: `label` in core/lean/Couch.lean.
    #[cfg(test)]
    fn label(c: Choice) -> &'static str {
        match c {
            Choice::Resume => "Resume",
            Choice::Restart => "Start again",
            Choice::Car => "Car",
            Choice::Map => "Map",
            Choice::End => "Main menu",
            Choice::SavedDrive => "Drive",
            Choice::NewFight => "New fight",
            Choice::Comfort => "Settings",
            _ => "",
        }
    }

    /// What the page is, at the wheel, in a fight and anywhere else: `Pause.fixtures` in core/lean/Couch.lean.
    #[test]
    fn the_pause_page_matches_lean() {
        let mut out = String::new();
        // At the wheel, in a fight and anywhere else; in a game or not, with one player or with two, the page is the same.
        for (driving, fight) in [(true, false), (false, true), (false, false)] {
            let rows = Menu { page: Page::Paused, driving, fight, ..Default::default() }.choices();
            out.push_str(&rows.iter().map(|c| label(*c)).collect::<Vec<_>>().join(" "));
            out.push('\n');
            for item in 0..rows.len() {
                let [up, down] = [true, false].map(|up| {
                    let mut m = Menu { page: Page::Paused, driving, fight, item, ..Default::default() };
                    m.press(Presses { up, down: !up, ..Default::default() });
                    m.item
                });
                out.push_str(&format!("{up} {down}\n"));
            }
            // On the line of the car: left and right change it and the light stays on that line.
            if let Some(car) = rows.iter().position(|c| *c == Choice::Car) {
                let mut m = Menu { page: Page::Paused, driving, item: car, ..Default::default() };
                for (left, right) in [(true, false), (false, true)] {
                    let got = m.press(Presses { left, right, ..Default::default() });
                    out.push_str(&format!("{} {} {}\n", usize::from(got == Some(Choice::Car)), m.turned + 1, m.item));
                }
            }
        }
        assert_eq!(out, include_str!("../../../lean/vectors/drive.txt"));
    }

    /// The page is five lines, in its order, whatever else is true; and nowhere but the line of the car does left or right do anything.
    #[test]
    fn the_pause_page_is_five_lines_in_order_whatever_else_is_true() {
        use Choice::*;
        for flags in 0u32..2048 {
            let f = |n: u32| flags & n != 0;
            for mode in 0..8 {
                let menu = Menu {
                    page: Page::Paused,
                    classic: f(1), tilts: f(2), several: f(4), album: f(8), radio: f(16), home: f(32), views: f(64), fight: f(128), mail: f(256), fronted: f(512),
                    game: f(1024), saved_drive: true, reference: f(64).then_some("VIEW"), practice: f(128),
                    first: mode == 1, crew: mode == 2, backs: mode == 3, helicopter: mode == 4, driving: mode == 5, rover_pair: mode == 6 && f(4),
                    day: [Daily::None, Daily::Offered, Daily::Walks, Daily::Flies][((flags >> 11) % 4) as usize],
                    ..Default::default()
                };
                let rows = menu.choices();
                assert_eq!(rows.len(), 5, "{flags} {mode}: {rows:?}");
                assert_eq!(rows[0], Resume);
                assert_eq!(rows[4], Comfort);
                assert_eq!(rows[3], End);
                let want = match (menu.driving, menu.fight) {
                    (true, _) => vec![Resume, Car, Map, End, Comfort],
                    (false, true) => vec![Resume, NewFight, SavedDrive, End, Comfort],
                    (false, false) => vec![Resume, Restart, SavedDrive, End, Comfort],
                };
                assert_eq!(rows, want, "{flags} {mode}");
                // Anywhere else on the page, left and right are nothing.
                for item in (0..rows.len()).filter(|i| rows[*i] != Car) {
                    let mut m = Menu { item, ..menu };
                    assert_eq!(m.press(Presses { left: true, ..Default::default() }), None, "{flags}");
                    assert_eq!(m.press(Presses { right: true, ..Default::default() }), None, "{flags}");
                }
            }
        }
    }

    /// Every line that stood on the page is still to be reached: on the page, or in settings, in the part for what is being
    /// played. `Pause.nothing_lost` in core/lean/Couch.lean.
    #[test]
    fn nothing_that_stood_on_the_page_is_lost() {
        use Choice::*;
        for flags in 0u32..2048 {
            let f = |n: u32| flags & n != 0;
            for mode in 0..8 {
                let menu = Menu {
                    page: Page::Paused,
                    classic: f(1), tilts: f(2), several: f(4), album: f(8), radio: f(16), home: f(32), views: f(64), fight: f(128), mail: f(256), fronted: f(512),
                    game: f(1024), saved_drive: true, reference: f(64).then_some("VIEW"), practice: f(128),
                    first: mode == 1, crew: mode == 2, backs: mode == 3, helicopter: mode == 4, driving: mode == 5, rover_pair: mode == 6 && f(4),
                    day: [Daily::None, Daily::Offered, Daily::Walks, Daily::Flies][((flags >> 11) % 4) as usize],
                    ..Default::default()
                };
                let (page, kept) = (menu.choices(), menu.kept());
                assert!(kept.iter().enumerate().all(|(i, c)| !kept[..i].contains(c)), "no line twice: {kept:?}");
                assert!(kept.iter().all(|k| !page.contains(k)), "{flags} {mode}: a line on the page and in settings");
                for old in menu.before() {
                    // On the page, or in settings: on its first page, in the part for this, or in its last lines.
                    let reached = match old {
                        // Lines of the first page of settings.
                        Sound | Credits | View => true,
                        // What else there is to fly: a line of the main menu.
                        Else => kept.contains(&old) || menu.fronted && page.contains(&End),
                        Seats | Leave => kept.contains(&Players),
                        // In a fight the old RESTART is the page's own NEW FIGHT.
                        Restart => page.contains(&old) || kept.contains(&old) || menu.fight,
                        _ => page.contains(&old) || kept.contains(&old),
                    };
                    assert!(reached, "{flags} {mode}: {old:?} is nowhere. Page {page:?}, settings {kept:?}");
                }
                // The seats and leaving are one line, and only where one of them stood.
                assert_eq!(kept.contains(&Players), menu.before().iter().any(|c| matches!(c, Seats | Leave)), "{flags} {mode}");
            }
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
    fn a_phone_that_feels_how_it_is_held_has_its_line_in_settings() {
        for (helicopter, first) in [(false, false), (false, true), (true, false)] {
            let menu = |tilts| Menu { classic: true, helicopter, first, tilts, ..Default::default() }.choices();
            // The page is the same; the line is in settings, after the sound.
            let (plain, more) = (menu(false), menu(true));
            assert_eq!(plain, more);
            let kept = |tilts| Menu { classic: true, helicopter, first, tilts, ..Default::default() }.kept();
            let (plain, more) = (kept(false), kept(true));
            let at = more.iter().position(|c| *c == Choice::Steer).unwrap();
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
