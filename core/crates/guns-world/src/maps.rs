//! The places a mission can be flown over. A map is a choice of the mission; everything that differs from
//! one to the next is said here, so that nothing else has to ask which it is.

use guns_core::{V3, units::deg, v3};

/// What a runway is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paving {
    Paved,
    Gravel,
    Grass,
}

/// A runway, or one that is landed on from the other end: see [`Runway::other_way`]. Its land is level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runway {
    /// The place it belongs to.
    pub field: &'static str,
    /// What is painted on the end that is landed over, and on the other.
    pub names: [&'static str; 2],
    /// Middle of the end that is landed over: east, height and north, metres.
    pub threshold: V3,
    pub heading_deg: f64,
    pub length: f64,
    pub width: f64,
    pub paving: Paving,
    /// Edge, threshold and approach lights.
    pub lit: bool,
    /// Metres at each end where a landing jet may not touch down yet, though the paving is there: at the
    /// threshold's end and at the other.
    pub short: [f64; 2],
    /// Crossed out: nothing lands here.
    pub closed: bool,
}

impl Runway {
    pub fn heading(&self) -> f64 {
        deg(self.heading_deg)
    }

    /// A place `along` metres past the threshold and `across` metres right of the centre line.
    pub fn point(&self, along: f64, across: f64) -> V3 {
        let ahead = V3::from_heading(self.heading(), 0.0);
        self.threshold + ahead * along + V3::UP.cross(ahead) * across
    }

    pub fn other_way(&self) -> Runway {
        let heading_deg = (self.heading_deg + 180.0) % 360.0;
        Runway { threshold: self.point(self.length, 0.0), heading_deg, names: [self.names[1], self.names[0]], short: [self.short[1], self.short[0]], ..*self }
    }
}

/// A round place marked for helicopters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pad {
    pub name: &'static str,
    pub at: V3,
    pub radius: f64,
}

#[derive(Debug)]
pub struct Map {
    /// Written in the terrain pack.
    pub number: u32,
    pub name: &'static str,
    /// Files in core/assets/world.
    pub world: &'static str,
    pub roads: Option<&'static str>,
    pub towns: Option<&'static str>,
    /// Heights are kept as whole steps of this many metres above sea level.
    pub height_step: f64,
    /// And on the rough map that a web page begins with, of this many: see `Floor` in guns-app.
    pub floor_step: f64,
    /// Subarctic: birch and spruce, tundra, ice, silt and grey rock, in place of beech, old fields and red
    /// rock.
    pub northern: bool,
    /// Height above which autumn's first snow lies, metres.
    pub snow_line: f64,
    /// Where a flight begins that nothing else has been said about: east, height and north, and heading.
    pub start: [f64; 3],
    pub start_heading_deg: f64,
    /// Home first.
    pub runways: &'static [Runway],
    pub pads: &'static [Pad],
}

impl Map {
    pub fn numbered(number: u32) -> Option<&'static Map> {
        MAPS.iter().copied().find(|m| m.number == number)
    }

    pub fn home(&self) -> &Runway {
        &self.runways[0]
    }
}

/// By identity: there is one of each.
impl PartialEq for Map {
    fn eq(&self, other: &Map) -> bool {
        self.number == other.number
    }
}

pub static MAPS: [&Map; 2] = [&CANYON, &ALASKA];

/// The first map: a canyon and a mountain front, with nothing built left on it but an invented runway and
/// village.
pub static CANYON: Map = Map {
    number: 1,
    name: "Canyon",
    world: "world.gwp",
    roads: None,
    towns: None,
    height_step: 0.05,
    floor_step: 9.0,
    northern: false,
    snow_line: 1780.0,
    // Over the canyon at about 3,000 feet, with the evening sun ahead.
    start: [18_000.0, 930.0, 42_000.0],
    start_heading_deg: 225.0,
    runways: &[Runway {
        field: "Home",
        names: ["34", "16"],
        threshold: crate::runway::THRESHOLD,
        heading_deg: crate::runway::HEADING_DEG,
        length: crate::runway::LENGTH,
        width: crate::runway::WIDTH,
        paving: Paving::Paved,
        lit: true,
        short: [0.0; 2],
        closed: false,
    }],
    pads: &[],
};

#[allow(clippy::too_many_arguments)]
const fn strip(field: &'static str, names: [&'static str; 2], threshold: V3, heading_deg: f64, length: f64, width: f64, paving: Paving, lit: bool) -> Runway {
    Runway { field, names, threshold, heading_deg, length, width, paving, lit, short: [0.0; 2], closed: false }
}

/// The country round Anchorage: 122.88 km a side, its middle at 61.31 N 149.15 W. Headings are from the
/// map's own north, which is within about a degree of true.
pub static ALASKA: Map = Map {
    number: 2,
    name: "Alaska",
    world: "alaska.gwp",
    roads: Some("alaska.gwr"),
    towns: Some("alaska.gwt"),
    // The highest mountain of the continent stands on the horizon, and 16 bits have to reach it.
    height_step: 0.1,
    floor_step: 12.0,
    northern: true,
    snow_line: 1150.0,
    // At about 3,000 feet, the farms of Palmer ahead, then the river and the wall of the Chugach.
    start: [-1_000.0, 930.0, 42_000.0],
    start_heading_deg: 188.0,
    // From the public survey and the published airport directory, each on land made level at its middle height.
    runways: &[
        strip("Elmendorf", ["06", "24"], v3(-37270.1, 57.9, -6639.5), 80.61, 3048.0, 61.0, Paving::Paved, true),
        // Once 16/34. Renumbered, and closed until further notice.
        Runway { closed: true, ..strip("Elmendorf", ["35", "17"], v3(-34554.2, 57.9, -7625.0), 0.59, 2454.0, 46.0, Paving::Paved, false) },
        strip("Anchorage", ["7R", "25L"], v3(-48060.0, 32.4, -15516.3), 90.64, 3783.0, 61.0, Paving::Paved, true),
        strip("Anchorage", ["7L", "25R"], v3(-46195.0, 32.4, -15324.3), 90.63, 3231.0, 45.7, Paving::Paved, true),
        strip("Anchorage", ["15", "33"], v3(-46485.4, 32.4, -11979.5), 165.62, 3169.0, 60.0, Paving::Paved, true),
        strip("Merrill", ["26", "08"], v3(-36575.6, 39.6, -10295.5), 270.65, 1219.0, 30.0, Paving::Paved, true),
        strip("Merrill", ["17", "35"], v3(-37753.7, 39.6, -10306.8), 180.65, 803.0, 30.0, Paving::Paved, true),
        strip("Bryant", ["36", "18"], v3(-27132.4, 107.4, -5422.0), 11.57, 1248.0, 30.0, Paving::Paved, true),
        strip("Palmer", ["10", "28"], v3(2619.2, 70.4, 31759.2), 113.26, 1102.0, 23.0, Paving::Paved, true),
        Runway { short: [0.0, 153.0], ..strip("Palmer", ["34", "16"], v3(3323.0, 70.4, 30932.3), 359.77, 1831.0, 30.5, Paving::Paved, true) },
        strip("Wasilla", ["04", "22"], v3(-21207.7, 104.0, 28911.1), 56.57, 1120.0, 23.0, Paving::Paved, true),
        strip("Birchwood", ["19R", "1L"], v3(-18782.7, 22.2, 12328.1), 219.71, 1206.0, 30.0, Paving::Paved, true),
        strip("Girdwood", ["02", "20"], v3(1427.6, 47.0, -38276.4), 39.36, 740.0, 18.0, Paving::Gravel, false),
        strip("Campbell", ["02", "20"], v3(-34515.9, 87.0, -17228.0), 45.78, 1479.0, 46.0, Paving::Gravel, false),
        strip("Big Lake", ["07", "25"], v3(-35667.4, 49.0, 25220.2), 90.66, 807.0, 21.0, Paving::Gravel, false),
        strip("Butte", ["07", "25"], v3(6734.0, 24.8, 24560.6), 89.48, 759.0, 15.0, Paving::Gravel, false),
        strip("Fire Island", ["18", "36"], v3(-54380.8, 9.5, -14865.1), 180.40, 804.0, 18.0, Paving::Gravel, false),
        strip("Hope", ["18", "36"], v3(-25616.7, 56.9, -44466.0), 187.87, 779.0, 18.0, Paving::Gravel, false),
        strip("Willow Creek", ["13", "31"], v3(-47946.2, 64.1, 50543.4), 155.14, 1504.0, 23.0, Paving::Gravel, false),
        strip("Lazy Mountain", ["16", "34"], v3(8069.9, 85.9, 30985.9), 176.22, 888.0, 23.0, Paving::Grass, false),
        strip("Hay Flats", ["06", "24"], v3(-10647.5, 31.0, 27064.6), 90.32, 1084.0, 46.0, Paving::Grass, false),
    ],
    pads: &[
        Pad { name: "Elmendorf", at: v3(-35_742.0, 57.9, -5_553.0), radius: 14.0 },
        Pad { name: "Bryant", at: v3(-26_218.0, 107.4, -4_079.0), radius: 13.0 },
        Pad { name: "Girdwood", at: v3(2_629.0, 47.0, -37_882.0), radius: 10.0 },
        Pad { name: "Knik Glacier", at: v3(20_501.0, 62.0, 13_963.0), radius: 14.0 },
    ],
};
