//! The missions, as data. A new one is an entry here and some words in words.txt; places, runways and
//! aircraft belong to the mission and never to the code that flies it.

use crate::when::{AUGUST_14, Conditions, When, weather_over};
use guns_core::JetKind;
use guns_render::guns_world::{Map, maps};
use guns_render::land::Visitor;

/// What flies it. Others come with their own flight models.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Craft {
    #[default]
    Raptor,
}

/// East and north, metres.
pub type Place = [f64; 2];

/// How a flown part begins, in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub at: Place,
    /// Height above sea level, metres.
    pub height: f64,
    /// Compass heading, degrees.
    pub heading: f64,
    /// Calibrated airspeed, knots.
    pub knots: f64,
    /// How damp the air is, 0..1: see [`crate::flight::Flight::damp`].
    pub damp: f64,
}

/// What the photographer would like this time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Top,
    Burner,
    Look,
}

impl Ask {
    /// The end of the names of its moments in words.txt.
    pub fn word(self) -> &'static str {
        match self {
            Ask::Top => "top",
            Ask::Burner => "burner",
            Ask::Look => "look",
        }
    }
}

/// Somebody on the ground with a camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spotter {
    pub at: Place,
    /// Height of the lens above the ground, metres.
    pub eye: f64,
    /// What there is to photograph when the jet does not come.
    pub other: Place,
    /// One pass for each.
    pub asks: &'static [Ask],
}

/// Scores for bronze, silver, gold and the hard one above it.
pub type Medals = [f64; 4];

/// Some of the others who are going, who wait in one turn together, to the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub kind: JetKind,
    pub many: u32,
    /// Where the first of them is to be when the time comes, from the place itself: to the right of the way
    /// everybody goes, higher than the player, and further on. Metres.
    pub right: f64,
    pub high: f64,
    pub ahead: f64,
    /// Bank of the turn, degrees, and speed over the ground, m/s.
    pub bank: f64,
    pub speed: f64,
    /// High enough to leave a trail.
    pub trail: bool,
}

/// A place to be over at a second, with everybody else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rendezvous {
    /// What the place is called on the glass.
    pub name: &'static str,
    pub over: Place,
    /// The time, in seconds after midnight, and how long before it the player begins.
    pub due: f64,
    pub wait: f64,
    /// Seconds that the player's watch is ahead of everybody else's. Behind when less than nothing.
    pub watch_error: f64,
    /// Height the player is kept at, metres above the sea.
    pub height: f64,
    /// Compass headings in degrees: the player's way in, and the way everybody goes.
    pub way_in: f64,
    pub heading: f64,
    /// The player has a turn to make when they go. He comes out of it among them if the places of the others are
    /// counted from here: to the right of the place and further on, metres.
    pub among: [f64; 2],
    pub others: &'static [Group],
}

/// What there is to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    Photographs(Spotter),
    Push(Rendezvous),
}

impl Task {
    pub fn spotter(&self) -> Option<&Spotter> {
        if let Task::Photographs(s) = self { Some(s) } else { None }
    }
    pub fn meeting(&self) -> Option<&Rendezvous> {
        if let Task::Push(m) = self { Some(m) } else { None }
    }
}

impl Mission {
    /// Where the sun stands, what grows and what the weather does.
    pub fn conditions(&self) -> Conditions {
        match self.when {
            Some((day, hour)) => Conditions::north(self.map, day, hour, weather_over(self.map)),
            None => When::default().conditions(self.map),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    /// Never shown and never changed: saved games know it by this.
    pub id: &'static str,
    pub title: &'static str,
    pub craft: Craft,
    /// The map it happens on.
    pub map: &'static Map,
    /// The day of the year and the hour, over a map that has seasons.
    pub when: Option<(f64, f64)>,
    pub start: Start,
    pub task: Task,
    /// For a controller or keys, and for the remote, which has its own.
    pub medals: [Medals; 2],
    /// Who and what stands on the ground for it.
    pub company: &'static [Visitor],
}

const fn sheep(east: f64, north: f64, heading: f64) -> Visitor {
    Visitor { name: "sheep", at: [east, north], heading, room: 14.0 }
}

/// Felled hillside, so that the camera sees the valley and not a birch.
const fn clearing(east: f64, north: f64, room: f64) -> Visitor {
    Visitor { name: "", at: [east, north], heading: 0.0, room }
}

/// On the lip of the meadow, where the valley bends round the hill. The evening sun is behind it.
const DOT: Place = [-39_428.0, -22_322.0];

/// Four fighters, as they mostly come.
const fn four(right: f64, high: f64, ahead: f64, bank: f64, speed: f64) -> Group {
    Group { kind: JetKind::F22, many: 4, right, high, ahead, bank, speed, trail: false }
}
const fn trailing(right: f64, high: f64, ahead: f64, bank: f64, speed: f64) -> Group {
    Group { trail: true, ..four(right, high, ahead, bank, speed) }
}
const fn heavy(kind: JetKind, many: u32, right: f64, high: f64, ahead: f64, speed: f64) -> Group {
    Group { kind, many, right, high, ahead, bank: 24.0, speed, trail: false }
}

/// Eighty-six, who with the player and the three beside him are ninety. Each group has a block of height to
/// itself wherever its turn crosses another's. The first two are quicker than the rest and a little behind,
/// so that as everybody goes they come past overhead.
const EVERYONE: [Group; 24] = [
    four(70.0, 100.0, -170.0, 43.0, 236.0),
    four(-120.0, 130.0, -290.0, 43.0, 240.0),
    four(190.0, 95.0, 260.0, 40.0, 211.0),
    four(-170.0, 120.0, 340.0, 41.0, 212.0),
    four(120.0, 190.0, 480.0, 42.0, 214.0),
    four(-420.0, -95.0, 560.0, 40.0, 211.0),
    four(480.0, 140.0, 700.0, 43.0, 215.0),
    four(180.0, -140.0, 800.0, 39.0, 210.0),
    four(1_350.0, -90.0, 1_600.0, 41.0, 213.0),
    four(-1_250.0, 280.0, 1_500.0, 42.0, 214.0),
    four(120.0, 400.0, 1_900.0, 44.0, 216.0),
    four(-900.0, -250.0, 2_300.0, 40.0, 211.0),
    four(2_200.0, 300.0, 2_500.0, 42.0, 213.0),
    four(-2_400.0, 120.0, 2_800.0, 41.0, 212.0),
    trailing(600.0, 2_500.0, 1_800.0, 36.0, 238.0),
    trailing(-900.0, 2_750.0, 2_900.0, 38.0, 240.0),
    trailing(2_600.0, 3_000.0, 3_600.0, 35.0, 239.0),
    trailing(-3_000.0, 3_250.0, 4_700.0, 37.0, 241.0),
    trailing(700.0, 3_500.0, 6_200.0, 36.0, 240.0),
    trailing(-5_200.0, 2_600.0, 6_800.0, 38.0, 239.0),
    heavy(JetKind::Tanker, 2, 900.0, 560.0, 2_100.0, 206.0),
    heavy(JetKind::Airlifter, 2, 380.0, -520.0, 1_500.0, 196.0),
    heavy(JetKind::Airlifter, 1, -1_300.0, -640.0, 2_300.0, 198.0),
    heavy(JetKind::Radar, 1, 1_900.0, 900.0, 3_300.0, 205.0),
];

/// The lake where two valleys part, up in the mountains north of the head of the inlet.
const LAKE: Place = [-30_184.0, 51_597.0];

pub const MISSIONS: [Mission; 2] = [Mission {
    id: "topside",
    title: "TOPSIDE",
    craft: Craft::Raptor,
    map: &maps::CANYON,
    when: None,
    start: Start { at: [-43_251.0, -18_232.0], height: 868.0, heading: 126.0, knots: 420.0, damp: 1.0 },
    task: Task::Photographs(Spotter { at: DOT, eye: 1.25, other: [-39_404.0, -22_292.0], asks: &[Ask::Top, Ask::Burner, Ask::Look] }),
    // From scripted players (tests/topside.rs). With keys or a controller somebody who has just sat down
    // scores about 68, one who has done it before 71, one who knows what makes a photograph 87, and a
    // faultless one 98. The ring does more of the flying, so with the remote it is 89, 90 and 100, and its
    // gold is for doing in every pass what was asked in only one.
    medals: [[48.0, 64.0, 80.0, 92.0], [60.0, 82.0, 95.0, 99.0]],
    company: &[
        Visitor { name: "spotter", at: DOT, heading: 1.15, room: 16.0 },
        sheep(-39_404.0, -22_292.0, 3.7),
        sheep(-39_397.0, -22_299.0, 0.6),
        sheep(-39_409.5, -22_285.0, 2.2),
        sheep(-39_390.0, -22_286.0, 5.0),
        sheep(-39_440.0, -22_351.0, 1.9),
        sheep(-39_452.0, -22_338.0, 4.4),
        sheep(-39_446.0, -22_290.0, 0.1),
        clearing(-39_375.0, -22_270.0, 75.0),
        clearing(-39_320.0, -22_200.0, 95.0),
        clearing(-39_300.0, -22_310.0, 105.0),
        clearing(-39_390.0, -22_140.0, 90.0),
        clearing(-39_260.0, -22_400.0, 90.0),
    ],
}, Mission {
    id: "push",
    title: "THE PUSH",
    craft: Craft::Raptor,
    map: &maps::ALASKA,
    when: Some((AUGUST_14, 11.0)),
    start: Start { at: [1_500.0, 52_000.0], height: 6_100.0, heading: 269.3, knots: 325.0, damp: 0.6 },
    task: Task::Push(Rendezvous {
        name: "THE LAKE",
        over: LAKE,
        due: 11.0 * 3_600.0,
        wait: 210.0,
        watch_error: 0.0,
        height: 6_100.0,
        way_in: 270.0,
        heading: 350.0,
        among: [-200.0, 420.0],
        others: &EVERYONE,
    }),
    // Doing as one is told is about 85, and silver. Gold is for having seen it coming.
    medals: [[40.0, 65.0, 90.0, 97.0]; 2],
    company: &[],
}];

pub fn find(id: &str) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.id == id)
}

/// What to fly first over this map.
pub fn first(map: &Map) -> &'static Mission {
    MISSIONS.iter().find(|m| m.map == map).unwrap_or(&MISSIONS[0])
}
