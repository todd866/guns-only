//! The missions, as data. A new one is an entry here and some words in words.txt; places, runways and
//! aircraft belong to the mission and never to the code that flies it.

use crate::when::{AUGUST_14, Conditions, When, weather_over, Sky};
use crate::wing::join;
use guns_core::JetKind;
use guns_core::units::FT;
use guns_render::guns_world::{Map, maps};
use guns_render::guns_life::{Ask as Lively, Temper};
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

/// A low way through real country, with somebody watching from beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LowRoute {
    /// Where to go next, in order, and what each is called on the glass.
    pub way: &'static [(&'static str, Place)],
    pub spotter: Spotter,
    /// Which of `way` is beside her.
    pub beside: usize,
    /// The heights somebody has said not to go below, metres: what his leader told him, and what the rule is.
    pub floors: [f64; 2],
    /// The field of cut hay he is bound to pass.
    pub hay: Place,
    /// A town that does not want him: its middle, and how far round.
    pub town: (Place, f64),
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
    /// These do not wait in a turn of their own. They follow the player in, unseen, with their first in this place
    /// from him, and come past him when he has turned.
    pub follow: Option<join::Place>,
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
    Low(LowRoute),
}

impl Task {
    pub fn spotter(&self) -> Option<&Spotter> {
        match self {
            Task::Photographs(s) => Some(s),
            Task::Low(l) => Some(&l.spotter),
            Task::Push(_) => None,
        }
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
            None => {
                let usual = When::default().conditions(self.map);
                self.sky.as_ref().map_or(usual, |sky| usual.under(sky))
            }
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
    /// Another sky over the first map, in place of its usual evening.
    pub sky: Option<Sky>,
    /// What the light is called, when the same thing can be done in several, and the word for it in words.txt.
    pub light: [&'static str; 2],
    /// The mission that has to have earned a medal before this one is offered.
    pub opens_after: Option<&'static str>,
    pub start: Start,
    pub task: Task,
    /// For a controller or keys, and for the remote, which has its own.
    pub medals: [Medals; 2],
    /// Who and what stands on the ground for it.
    pub company: &'static [Visitor],
    /// The same after the jet has blown the hay about, if there is hay.
    pub after: &'static [Visitor],
    /// Who and what lives there for it, beyond those who always do.
    pub life: fn() -> Vec<Lively>,
}

fn nobody() -> Vec<Lively> {
    Vec::new()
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

/// Near the top of a lone hill above the farms, on its north side, with the noon sun behind.
const BUTTE: Place = [5_150.0, 26_432.0];
/// The bottom field: its middle, and half its length and width.
const FIELD: Place = [4_314.0, 26_776.0];
const ACROSS: [f64; 2] = [144.0, 165.0];
const ROWS: usize = 22;
const LONG: usize = 6;
const FENCES: usize = 2 * LONG + 14;
const HILL: usize = 9;

/// Hay in rows from south to north, a fence round it, and somebody on the hill with a few trees gone from in
/// front of her.
const fn farm(blown: bool) -> [Visitor; ROWS * LONG + FENCES + HILL] {
    let mut all = [clearing(5_150.0, 26_500.0, 60.0); ROWS * LONG + FENCES + HILL];
    let mut n = 0;
    while n < ROWS * LONG {
        let (row, along) = ((n / LONG) as f64, (n % LONG) as f64);
        let at = [FIELD[0] - ACROSS[1] + 7.5 + 15.0 * row, FIELD[1] - ACROSS[0] + 24.0 + 48.0 * along];
        all[n] = if blown {
            // The same mess never lies twice the same way.
            let (aside, on) = (((n * 37) % 11) as f64 - 5.0, ((n * 53) % 17) as f64 - 8.0);
            Visitor { name: "windrow_blown", at: [at[0] + 0.8 * aside, at[1] + on], heading: 0.12 * aside + if n % 3 == 0 { std::f64::consts::PI } else { 0.0 }, room: 4.0 }
        } else {
            Visitor { name: "windrow", at, heading: 0.0, room: 4.0 }
        };
        n += 1;
    }
    // One stretch beside each piece of row up each side, and seven along the top and the bottom.
    let mut k = 0;
    while k < FENCES {
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let i = (k / 2) as f64;
        all[n + k] = if k < 2 * LONG {
            Visitor { name: "fence", at: [FIELD[0] + side * (ACROSS[1] + 6.0), FIELD[1] - ACROSS[0] + 24.0 + 48.0 * i], heading: 0.0, room: 5.0 }
        } else {
            Visitor { name: "fence", at: [FIELD[0] - ACROSS[1] + 21.0 + 48.0 * (i - LONG as f64), FIELD[1] + side * (ACROSS[0] + 5.0)], heading: std::f64::consts::FRAC_PI_2, room: 5.0 }
        };
        k += 1;
    }
    let hill = [
        Visitor { name: "spotter", at: BUTTE, heading: 0.3, room: 14.0 },
        clearing(5_150.0, 26_470.0, 45.0),
        clearing(5_100.0, 26_500.0, 60.0),
        clearing(5_200.0, 26_500.0, 60.0),
        clearing(5_260.0, 26_540.0, 70.0),
        clearing(5_040.0, 26_540.0, 70.0),
        clearing(5_150.0, 26_570.0, 80.0),
        clearing(4_960.0, 26_500.0, 70.0),
        clearing(5_340.0, 26_500.0, 70.0),
    ];
    let mut k = 0;
    while k < HILL {
        all[n + FENCES + k] = hill[k];
        k += 1;
    }
    all
}
static RAKED: [Visitor; ROWS * LONG + FENCES + HILL] = farm(false);
static BLOWN: [Visitor; ROWS * LONG + FENCES + HILL] = farm(true);

/// Along the river and at the farm.
fn river() -> Vec<Lively> {
    vec![
        Lively::Boat { along: vec![[20_650.0, 19_190.0], [19_700.0, 19_230.0], [18_860.0, 19_250.0]] },
        Lively::Cranes { count: 70, at: [20_250.0, 18_700.0] },
        Lively::Pickup { near: [20_900.0, 20_000.0] },
        Lively::Pickup { near: [5_490.0, 27_450.0] },
        Lively::Hay { at: FIELD, facing: 0.0, half: ACROSS },
        Lively::Person { at: [4_314.0, 26_622.0], facing: std::f64::consts::PI, temper: Temper::ShakesFist },
    ]
}

/// Four fighters, as they mostly come.
const fn four(right: f64, high: f64, ahead: f64, bank: f64, speed: f64) -> Group {
    Group { kind: JetKind::F22, many: 4, right, high, ahead, bank, speed, trail: false, follow: None }
}
/// Four who come in behind the player: right, up and ahead of him, metres.
const fn behind(right: f64, up: f64, ahead: f64) -> Group {
    Group { follow: Some(join::Place { right, up, ahead }), ..four(right, up, ahead, 43.0, 230.0) }
}
const fn trailing(right: f64, high: f64, ahead: f64, bank: f64, speed: f64) -> Group {
    Group { trail: true, ..four(right, high, ahead, bank, speed) }
}
const fn heavy(kind: JetKind, many: u32, right: f64, high: f64, ahead: f64, speed: f64) -> Group {
    Group { kind, many, right, high, ahead, bank: 24.0, speed, trail: false, follow: None }
}

/// Eighty-six, who with the player and the three beside him are ninety. Each group has a block of height to
/// itself wherever its turn crosses another's. The first twelve follow the player in, and come past close
/// overhead and below as everybody goes.
const EVERYONE: [Group; 24] = [
    behind(48.0, 33.0, -70.0),
    behind(-72.0, 40.0, -125.0),
    behind(82.0, -24.0, -100.0),
    four(70.0, 85.0, 170.0, 40.0, 211.0),
    four(-170.0, 112.0, 250.0, 41.0, 212.0),
    four(10.0, 165.0, 340.0, 42.0, 214.0),
    four(-250.0, -75.0, 400.0, 40.0, 211.0),
    four(260.0, 135.0, 520.0, 43.0, 215.0),
    four(470.0, -105.0, 900.0, 41.0, 213.0),
    four(-450.0, 205.0, 860.0, 42.0, 214.0),
    four(120.0, 320.0, 1_250.0, 44.0, 216.0),
    four(-600.0, -140.0, 1_450.0, 40.0, 211.0),
    four(880.0, 280.0, 1_700.0, 42.0, 213.0),
    four(-900.0, 240.0, 1_950.0, 41.0, 212.0),
    trailing(300.0, 2_500.0, 5_200.0, 36.0, 238.0),
    trailing(-1_100.0, 2_750.0, 6_100.0, 38.0, 240.0),
    trailing(2_600.0, 3_000.0, 7_600.0, 35.0, 239.0),
    trailing(-3_000.0, 3_250.0, 8_700.0, 37.0, 241.0),
    trailing(700.0, 3_500.0, 10_200.0, 36.0, 240.0),
    trailing(-5_200.0, 2_600.0, 9_800.0, 38.0, 239.0),
    heavy(JetKind::Tanker, 2, 330.0, 430.0, 1_500.0, 206.0),
    heavy(JetKind::Airlifter, 2, 330.0, -290.0, 1_000.0, 196.0),
    heavy(JetKind::Airlifter, 1, -480.0, -330.0, 1_400.0, 198.0),
    heavy(JetKind::Radar, 1, 760.0, 560.0, 1_900.0, 205.0),
];

/// The lake where two valleys part, up in the mountains north of the head of the inlet.
const LAKE: Place = [-30_184.0, 51_597.0];

/// The photograph mission, in the evening of the first visit.
const TOPSIDE: Mission = Mission {
    id: "topside",
    title: "TOPSIDE",
    craft: Craft::Raptor,
    map: &maps::CANYON,
    when: None,
    sky: None,
    light: ["EVENING", "evening"],
    opens_after: None,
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
    after: &[],
    life: nobody,
};

/// The other side of the valley, with the morning behind it. She has walked round.
const EAST_BANK: Place = [-38_766.0, -21_709.0];

/// The same valley again for whoever did well enough to be asked back.
const DAWN: Mission = Mission {
    id: "topside-dawn",
    sky: Some(Sky { sun: [114.0, 11.5], snow_line: 1_780.0, mist: 0.0065, falling: 0.0 }),
    light: ["DAWN MIST", "dawn"],
    opens_after: Some("topside"),
    task: Task::Photographs(Spotter { at: EAST_BANK, eye: 1.25, other: [-38_742.0, -21_736.0], asks: &[Ask::Top, Ask::Look, Ask::Burner] }),
    company: &[
        Visitor { name: "spotter", at: EAST_BANK, heading: 4.2, room: 16.0 },
        sheep(-38_742.0, -21_736.0, 0.4),
        sheep(-38_735.0, -21_728.0, 2.9),
        sheep(-38_748.0, -21_728.0, 5.3),
        clearing(-38_820.0, -21_740.0, 75.0),
        clearing(-38_880.0, -21_800.0, 95.0),
        clearing(-38_900.0, -21_690.0, 95.0),
        clearing(-38_830.0, -21_860.0, 90.0),
        clearing(-38_900.0, -21_580.0, 90.0),
    ],
    ..TOPSIDE
};
const LAST_LIGHT: Mission = Mission {
    id: "topside-late",
    sky: Some(Sky { sun: [247.0, 9.9], snow_line: 1_780.0, mist: 0.0, falling: 0.0 }),
    light: ["LAST LIGHT", "late"],
    opens_after: Some("topside-dawn"),
    ..TOPSIDE
};
const SNOW: Mission = Mission {
    id: "topside-snow",
    sky: Some(Sky { sun: [222.0, 23.0], snow_line: 700.0, mist: 0.0, falling: 0.000_12 }),
    light: ["FIRST SNOW", "snow"],
    opens_after: Some("topside-late"),
    ..TOPSIDE
};

/// In the order they are offered.
pub static MISSIONS: [Mission; 6] = [TOPSIDE, DAWN, LAST_LIGHT, SNOW, Mission {
    id: "push",
    title: "THE PUSH",
    craft: Craft::Raptor,
    map: &maps::ALASKA,
    when: Some((AUGUST_14, 11.0)),
    sky: None,
    light: [""; 2],
    opens_after: None,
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
    after: &[],
    life: nobody,
}, Mission {
    id: "low",
    title: "THE LOW ROUTE",
    craft: Craft::Raptor,
    map: &maps::ALASKA,
    when: Some((AUGUST_14, 12.2)),
    sky: None,
    light: [""; 2],
    opens_after: None,
    start: Start { at: [40_000.0, 9_800.0], height: 1_244.0, heading: 288.0, knots: 420.0, damp: 0.7 },
    task: Task::Low(LowRoute {
        way: &[
            ("THE RIVER", [31_500.0, 12_500.0]),
            ("THE RIVER", [27_800.0, 13_300.0]),
            ("THE RIVER", [20_300.0, 18_900.0]),
            ("THE NARROWS", [10_300.0, 21_900.0]),
            ("ROUND BEHIND THE HILL", [7_900.0, 25_300.0]),
            ("THE HILL", [5_250.0, 26_930.0]),
            ("THE FLATS", [-9_000.0, 22_500.0]),
        ],
        spotter: Spotter { at: BUTTE, eye: 1.25, other: [5_128.0, 26_452.0], asks: &[Ask::Look] },
        beside: 5,
        floors: [500.0 * FT, 1_000.0 * FT],
        hay: FIELD,
        town: ([3_000.0, 31_300.0], 1_900.0),
    }),
    // From scripted players (tests/low.rs). Nobody prints anything here: the story keeps that for later.
    medals: [[40.0, 57.0, 73.0, 101.0], [60.0, 76.0, 93.0, 101.0]],
    company: &RAKED,
    after: &BLOWN,
    life: river,
}];

pub fn find(id: &str) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.id == id)
}

/// What to fly first over this map.
pub fn first(map: &Map) -> &'static Mission {
    MISSIONS.iter().find(|m| m.map == map).unwrap_or(&MISSIONS[0])
}

/// The same thing to do in every light there is, in the order they open.
pub fn lights(mission: &Mission) -> impl Iterator<Item = &'static Mission> {
    let map = mission.map;
    let lit = !mission.light[0].is_empty();
    MISSIONS.iter().filter(move |m| lit && m.map == map && !m.light[0].is_empty())
}

/// What doing this well opens.
pub fn opened_by(id: &str) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.opens_after == Some(id))
}
