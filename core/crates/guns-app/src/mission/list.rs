//! The missions, as data. A new one is an entry here and some words in words.txt; places, runways and
//! aircraft belong to the mission and never to the code that flies it.

use guns_render::TimeOfDay;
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

/// What there is to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    Photographs(Spotter),
}

#[derive(Clone, Copy, Debug)]
pub struct Mission {
    /// Never shown and never changed: saved games know it by this.
    pub id: &'static str,
    pub title: &'static str,
    pub craft: Craft,
    /// The map it happens on.
    pub map: &'static str,
    pub sky: TimeOfDay,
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

pub const MISSIONS: [Mission; 1] = [Mission {
    id: "topside",
    title: "TOPSIDE",
    craft: Craft::Raptor,
    map: "west",
    sky: TimeOfDay::Evening,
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
}];

pub fn find(id: &str) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.id == id)
}
