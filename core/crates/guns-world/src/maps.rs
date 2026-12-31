//! The places a mission can be flown over. A map is a choice of the mission; everything that differs from
//! one to the next is said here, so that nothing else has to ask which it is.

use guns_core::math::{asin, atan2, cos, sin, tan};
use guns_core::units::{FT, deg};
use guns_core::{V3, v3};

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
    /// Which way the overhead circuit turns, and its height above the runway, metres.
    pub break_left: bool,
    pub circuit: f64,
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

    /// The same runway from its other end. The circuit stays on the same side of it.
    pub fn other_way(&self) -> Runway {
        let heading_deg = (self.heading_deg + 180.0) % 360.0;
        Runway { threshold: self.point(self.length, 0.0), heading_deg, names: [self.names[1], self.names[0]], short: [self.short[1], self.short[0]], break_left: !self.break_left, ..*self }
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
    /// Its middle: degrees north and east.
    pub middle: [f64; 2],
    /// Hours from Greenwich to the clocks there, in the flying months.
    pub clock: f64,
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
    /// How far east of true north a compass points here, degrees. Runways and headings are given by the compass.
    pub variation: f64,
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
        MAPS.iter().copied().chain([&PACIFIC]).find(|m| m.number == number)
    }

    /// Toward the sun on a day of the year, 1 to 366, at an hour by the clocks there. Right to about a third of a
    /// degree, which is less than the sun's own width.
    pub fn sun(&self, day: f64, hour: f64) -> V3 {
        let turn = core::f64::consts::TAU / 365.24;
        // The earth's place on its way round since the turn of the year, and how far that is from even.
        let round = turn * (day - 1.0 + (hour - self.clock) / 24.0);
        let late = 0.01672 * 2.0 * sin(round - 0.052);
        let along = round - 1.3856 + late;
        let tilt = deg(23.44);
        let north = asin(sin(tilt) * sin(along));
        // The sun is up to a quarter of an hour ahead of or behind the clocks.
        let ahead = {
            let a = atan2(cos(tilt) * sin(along), cos(along)) - (round - 1.3856);
            guns_core::math::wrap_pi(a)
        };
        let noon = 12.0 - self.middle[1] / 15.0 + self.clock;
        let past = deg(15.0 * (hour - noon)) - ahead;
        let up = deg(self.middle[0]);
        let height = asin(sin(up) * sin(north) + cos(up) * cos(north) * cos(past));
        let from_south = atan2(sin(past), cos(past) * sin(up) - tan(north) * cos(up));
        V3::from_heading(from_south + core::f64::consts::PI, height)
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

/// Picture study only. Pack lookup includes it, the player list does not.
pub static PACIFIC: Map = Map {
    number: 3,
    name: "Pacific",
    middle: [48.0, -123.0],
    clock: -8.0,
    world: "pacific.gwp",
    roads: Some("pacific.gwr"),
    towns: Some("pacific.gwt"),
    height_step: 0.1,
    floor_step: 12.0,
    northern: false,
    variation: 0.0,
    snow_line: 1800.0,
    start: [0.0, 6000.0, 0.0],
    start_heading_deg: 0.0,
    runways: &[],
    pads: &[],
};

#[test]
fn study_is_only_in_pack_lookup() {
    assert_eq!(Map::numbered(3).map(|m| m.name), Some("Pacific"));
    assert!(!MAPS.contains(&&PACIFIC));
}

/// The first map: a canyon and a mountain front, with nothing built left on it but an invented runway and
/// village.
pub static CANYON: Map = Map {
    number: 1,
    name: "Canyon",
    middle: [48.55, 25.10],
    clock: 3.0,
    world: "world.gwp",
    roads: None,
    towns: None,
    height_step: 0.05,
    floor_step: 9.0,
    northern: false,
    variation: 0.0,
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
        break_left: true,
        circuit: 1_500.0 * FT,
    }],
    pads: &[],
};

#[allow(clippy::too_many_arguments)]
const fn strip(field: &'static str, names: [&'static str; 2], threshold: V3, heading_deg: f64, length: f64, width: f64, paving: Paving, lit: bool) -> Runway {
    Runway { field, names, threshold, heading_deg, length, width, paving, lit, short: [0.0; 2], closed: false, break_left: true, circuit: 1_500.0 * FT }
}

/// The country round Anchorage: 122.88 km a side, its middle at 61.31 N 149.15 W. Headings are from the
/// map's own north, which is within about a degree of true.
pub static ALASKA: Map = Map {
    number: 2,
    name: "Alaska",
    middle: [61.31, -149.15],
    clock: -8.0,
    world: "alaska.gwp",
    roads: Some("alaska.gwr"),
    towns: Some("alaska.gwt"),
    // The highest mountain of the continent stands on the horizon, and 16 bits have to reach it.
    height_step: 0.1,
    floor_step: 12.0,
    northern: true,
    variation: 14.5,
    snow_line: 1150.0,
    // At about 2,500 feet down the Knik Arm, the base on the left and the city ahead, with the sun going down
    // over the inlet.
    start: [-27_500.0, 780.0, 12_500.0],
    start_heading_deg: 218.0,
    // From the public survey and the published airport directory, each on land made level at its middle height.
    runways: &[
        // Circuits at 1,700 ft on the altimeter, all on the north side.
        Runway { circuit: 1_700.0 * FT - 64.9, ..strip("Elmendorf", ["06", "24"], v3(-37270.1, 64.9, -6639.5), 80.61, 3048.0, 61.0, Paving::Paved, true) },
        // Once 16/34. Renumbered, and closed until further notice.
        Runway { closed: true, ..strip("Elmendorf", ["35", "17"], v3(-34554.2, 64.9, -7625.0), 0.59, 2454.0, 46.0, Paving::Paved, false) },
        strip("Anchorage", ["7R", "25L"], v3(-48060.0, 32.4, -15516.3), 90.64, 3783.0, 61.0, Paving::Paved, true),
        strip("Anchorage", ["7L", "25R"], v3(-46195.0, 32.4, -15324.3), 90.63, 3231.0, 45.7, Paving::Paved, true),
        strip("Anchorage", ["15", "33"], v3(-46485.4, 32.4, -11979.5), 165.62, 3169.0, 60.0, Paving::Paved, true),
        strip("Merrill", ["26", "08"], v3(-36575.6, 39.6, -10295.5), 270.65, 1219.0, 30.0, Paving::Paved, true),
        strip("Merrill", ["17", "35"], v3(-37753.7, 39.6, -10306.8), 180.65, 803.0, 30.0, Paving::Paved, true),
        strip("Bryant", ["36", "18"], v3(-27132.4, 107.4, -5422.0), 11.57, 1248.0, 30.0, Paving::Paved, true),
        strip("Palmer", ["10", "28"], v3(2619.2, 75.9, 31759.2), 113.26, 1102.0, 23.0, Paving::Paved, true),
        Runway { short: [0.0, 153.0], ..strip("Palmer", ["34", "16"], v3(3323.0, 75.9, 30932.3), 359.77, 1831.0, 30.5, Paving::Paved, true) },
        strip("Wasilla", ["04", "22"], v3(-21207.7, 104.0, 28911.1), 56.57, 1120.0, 23.0, Paving::Paved, true),
        strip("Birchwood", ["19R", "1L"], v3(-18782.7, 22.2, 12328.1), 219.71, 1206.0, 30.0, Paving::Paved, true),
        strip("Girdwood", ["02", "20"], v3(1427.6, 47.0, -38276.4), 39.36, 740.0, 18.0, Paving::Gravel, false),
        strip("Campbell", ["02", "20"], v3(-34515.9, 86.5, -17228.0), 45.78, 1479.0, 46.0, Paving::Gravel, false),
        strip("Big Lake", ["07", "25"], v3(-35667.4, 48.8, 25220.2), 90.66, 807.0, 21.0, Paving::Gravel, false),
        strip("Butte", ["07", "25"], v3(6734.0, 24.8, 24560.6), 89.48, 759.0, 15.0, Paving::Gravel, false),
        strip("Fire Island", ["18", "36"], v3(-54380.8, 9.5, -14865.1), 180.40, 804.0, 18.0, Paving::Gravel, false),
        strip("Hope", ["18", "36"], v3(-25616.7, 56.9, -44466.0), 187.87, 779.0, 18.0, Paving::Gravel, false),
        strip("Willow Creek", ["13", "31"], v3(-47946.2, 64.1, 50543.4), 155.14, 1504.0, 23.0, Paving::Gravel, false),
        strip("Lazy Mountain", ["16", "34"], v3(8069.9, 85.9, 30985.9), 176.22, 888.0, 23.0, Paving::Grass, false),
        strip("Hay Flats", ["06", "24"], v3(-10647.5, 31.0, 27064.6), 90.32, 1084.0, 46.0, Paving::Grass, false),
    ],
    pads: &[
        Pad { name: "Elmendorf", at: v3(-35_742.0, 64.9, -5_553.0), radius: 14.0 },
        Pad { name: "Bryant", at: v3(-26_218.0, 107.4, -4_079.0), radius: 13.0 },
        Pad { name: "Girdwood", at: v3(2_629.0, 47.0, -37_882.0), radius: 10.0 },
        Pad { name: "Knik Glacier", at: v3(20_501.0, 62.0, 13_963.0), radius: 14.0 },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::to_deg;

    /// Against published times of the sun at Anchorage.
    #[test]
    fn the_sun_keeps_time() {
        let height = |day, hour| to_deg(asin(ALASKA.sun(day, hour).y));
        // 21 June: highest at 13:58, 52.1 degrees. 21 December, by winter clocks: 12:58, 5.3 degrees at most.
        assert!((height(172.0, 14.0) - 52.1).abs() < 0.4, "{}", height(172.0, 14.0));
        assert!((height(355.0, 14.0) - 5.2).abs() < 0.4, "{}", height(355.0, 14.0));
        // 14 August: up at about 6:20.
        assert!(height(226.0, 6.1) < 0.3 && height(226.0, 6.75) > 0.5);
        // Late in the morning it stands in the south-east, and at two in the south.
        let bearing = |hour| to_deg(ALASKA.sun(226.0, hour).heading()).rem_euclid(360.0);
        assert!((100.0..122.0).contains(&bearing(10.0)) && (176.0..184.0).contains(&bearing(14.05)), "{} {}", bearing(10.0), bearing(14.05));
    }

    #[test]
    fn the_circuit_stays_on_one_side() {
        let home = ALASKA.home();
        assert!(home.break_left && !home.other_way().break_left);
        assert!((home.other_way().other_way().threshold - home.threshold).length() < 1e-6);
    }
}
