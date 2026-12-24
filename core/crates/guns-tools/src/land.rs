//! Named pictures of the land, so that anyone can draw the same one again.
//!
//! `guns land NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws every scene whose name contains NAME, or
//! all of them. `guns land cost -` and
//! `guns land cost-alaska -` time each scene, and with GUNS_BARE set do so
//! without roads and buildings, which means something only on a graphics card.

use std::path::{Path, PathBuf};

use guns_render::guns_world::{Map, maps};
use guns_core::{Frame, Quat, V3, units::deg, v3};
use guns_render::land::{LandFiles, Season, VILLAGE};
use guns_render::{Camera, Light, Quality, Scene, Seat, TimeOfDay, Weather};

use crate::offscreen::Stage;

#[derive(Clone, Copy, PartialEq)]
enum Time {
    /// Long low evening light: the default.
    Gold,
    /// Just after sunrise, with mist in the valleys.
    Dawn,
    Noon,
    /// The air after a front has gone through: gold light and no cloud but the high thin sort.
    Clear,
    /// The shortest day, a little after three in the afternoon.
    December,
}

impl Time {
    /// Real for 48.55 N in the second week of October.
    fn light(self) -> Light {
        let (heading, height) = match self {
            // An hour is added because the map keeps summer time.
            Time::December => return Light { sun: maps::ALASKA.sun(355.0, 15.13 + 1.0) },
            Time::Gold | Time::Clear => (245.0, 12.0),
            Time::Dawn => (111.6, 9.5),
            Time::Noon => (199.0, 33.0),
        };
        Light { sun: V3::from_heading(deg(heading), deg(height)) }
    }

    fn weather(self) -> Weather {
        let usual = self.sky().weather(1);
        if matches!(self, Time::Clear | Time::December) { Weather { visibility: 420e3, cumulus: 0.03, cirrus: 0.25, ..usual } } else { usual }
    }

    fn sky(self) -> TimeOfDay {
        match self {
            Time::Gold | Time::Clear | Time::December => TimeOfDay::Evening,
            Time::Dawn => TimeOfDay::Morning,
            Time::Noon => TimeOfDay::Noon,
        }
    }
}

/// Runway lights bright enough to be found by day.
const LIT: f32 = 150.0;

enum Height {
    Sea(f64),
    Ground(f64),
}
use Height::{Ground, Sea};

struct View {
    name: &'static str,
    time: Time,
    east: f64,
    north: f64,
    height: Height,
    heading: f64,
    pitch: f64,
    lamps: f32,
}

const fn view(name: &'static str, time: Time, (east, north, height): (f64, f64, Height), heading: f64, pitch: f64, lamps: f32) -> View {
    View { name, time, east, north, height, heading, pitch, lamps }
}

/// The first twelve have the cameras of the target pictures.
const CANYON: &[View] = &[
    view("gold-10000ft-canyon", Time::Gold, (18_000.0, 46_000.0, Sea(3048.0)), 215.0, -10.0, 0.0),
    view("gold-10000ft-crosssun", Time::Gold, (20_000.0, 20_000.0, Sea(3048.0)), 330.0, -9.0, 0.0),
    view("gold-200ft-canyon", Time::Gold, (14_000.0, 36_000.0, Ground(61.0)), 235.0, -3.0, 0.0),
    view("gold-200ft-forest", Time::Gold, (-20_000.0, -22_000.0, Ground(61.0)), 215.0, -2.0, 0.0),
    view("gold-final-3nm", Time::Gold, (34_900.264, 24_479.068, Sea(660.7)), 340.0, -4.5, LIT),
    view("gold-merge-cross", Time::Gold, (22_000.0, 38_000.0, Sea(3048.0)), 250.0, -5.0, 0.0),
    view("noon-10000ft-clouds", Time::Noon, (16_000.0, 22_000.0, Sea(3048.0)), 20.0, -3.0, 0.0),
    view("noon-10000ft-mountains", Time::Noon, (-18_000.0, -16_000.0, Sea(3048.0)), 225.0, -9.0, 0.0),
    view("noon-200ft-fields", Time::Noon, (22_000.0, 12_000.0, Ground(61.0)), 300.0, -3.0, 0.0),
    view("noon-final-2nm", Time::Noon, (34_266.843, 26_219.379, Sea(563.64)), 340.0, -4.5, LIT),
    view("dawn-canyon-mist", Time::Dawn, (10_000.0, 34_000.0, Sea(1100.0)), 75.0, -9.0, 0.0),
    view("dawn-final-1nm", Time::Dawn, (33_633.421, 27_959.689, Sea(466.58)), 340.0, -4.0, LIT),
    // Open ground is where the target pictures were weakest.
    view("gold-200ft-fields", Time::Gold, (22_000.0, 12_000.0, Ground(61.0)), 330.0, -3.0, 0.0),
    view("gold-50ft-fields", Time::Gold, (21_000.0, 12_600.0, Ground(15.0)), 330.0, -2.0, 0.0),
    view("gold-village-300ft", Time::Gold, (VILLAGE[0] + 150.0, VILLAGE[1] - 150.0, Ground(91.0)), 312.0, -17.0, 0.0),
    view("noon-village-300ft", Time::Noon, (VILLAGE[0] + 150.0, VILLAGE[1] - 150.0, Ground(91.0)), 312.0, -17.0, 0.0),
    view("gold-runway-1mile", Time::Gold, (33_550.4, 28_187.7, Sea(421.0)), 340.0, -4.0, LIT),
    view("gold-airfield", Time::Gold, (32_950.0, 29_900.0, Sea(400.0)), 20.0, -10.0, LIT),
];

/// Real places: spec/alaska.md.
const ALASKA: &[View] = &[
    view("alaska-arrival", Time::Gold, (-52_000.0, -11_500.0, Sea(900.0)), 72.0, -6.0, 0.0),
    view("alaska-city", Time::Gold, (-41_500.0, -8_000.0, Sea(420.0)), 128.0, -9.0, 0.0),
    view("alaska-final-2nm", Time::Gold, (-40_628.0, -7_195.0, Sea(265.0)), 80.6, -4.0, LIT),
    view("alaska-field", Time::Noon, (-38_200.0, -8_600.0, Sea(520.0)), 52.0, -14.0, 0.0),
    view("alaska-high", Time::Gold, (-30_000.0, -30_000.0, Sea(3048.0)), 40.0, -9.0, 0.0),
    view("alaska-glacier", Time::Noon, (24_500.0, 14_500.0, Sea(420.0)), 106.0, -5.0, 0.0),
    view("alaska-ice-200ft", Time::Gold, (35_000.0, 9_200.0, Ground(61.0)), 95.0, -4.0, 0.0),
    view("alaska-farms", Time::Gold, (4_500.0, 26_500.0, Ground(300.0)), 335.0, -12.0, 0.0),
    view("alaska-farms-100ft", Time::Gold, (-49_300.0, 5_200.0, Ground(30.0)), 20.0, -3.0, 0.0),
    view("alaska-arm", Time::Gold, (-21_000.0, -39_500.0, Sea(160.0)), 108.0, -1.5, 0.0),
    view("alaska-lake", Time::Noon, (2_200.0, 12_600.0, Ground(200.0)), 145.0, -7.0, 0.0),
    view("alaska-highway-100ft", Time::Noon, (-23_600.0, -1_800.0, Ground(30.0)), 48.0, -6.0, 0.0),
    view("alaska-river", Time::Noon, (12_000.0, 21_000.0, Ground(250.0)), 112.0, -9.0, 0.0),
    view("alaska-valley-300ft", Time::Gold, (-14_000.0, -2_500.0, Ground(91.0)), 122.0, 1.0, 0.0),
    view("alaska-streets-500ft", Time::Noon, (-33_000.0, -15_500.0, Ground(150.0)), 200.0, -20.0, 0.0),
    view("alaska-denali", Time::Gold, (-20_000.0, 25_000.0, Sea(3600.0)), 334.0, -2.0, 0.0),
    view("alaska-lakes", Time::Gold, (-22_000.0, 30_000.0, Ground(250.0)), 262.0, -9.0, 0.0),
    view("alaska-suburb-300ft", Time::Gold, (-34_000.0, -21_500.0, Ground(90.0)), 60.0, -12.0, 0.0),
    view("alaska-downtown-500ft", Time::Gold, (-41_300.0, -10_900.0, Sea(170.0)), 78.0, -5.0, 0.0),
    view("alaska-short-final", Time::Gold, (-38_250.0, -6_800.0, Sea(118.0)), 80.6, -3.5, LIT),
    view("alaska-ramp", Time::Noon, (-37_150.0, -7_150.0, Ground(45.0)), 48.0, -14.0, LIT),
    view("alaska-numbers", Time::Gold, (-37_380.0, -6_658.0, Ground(45.0)), 80.6, -22.0, LIT),
    view("alaska-closed", Time::Noon, (-34_556.0, -7_760.0, Ground(70.0)), 0.6, -20.0, 0.0),
    view("alaska-palmer", Time::Gold, (3_330.0, 34_300.0, Ground(190.0)), 180.0, -9.0, LIT),
    view("alaska-butte-500ft", Time::Gold, (11_500.0, 22_600.0, Ground(150.0)), 294.0, -4.0, 0.0),
    view("alaska-twelvemile", Time::Noon, (-30_200.0, 49_300.0, Ground(350.0)), 0.0, -14.0, 0.0),
    view("alaska-docks", Time::Gold, (-40_600.0, -7_400.0, Sea(200.0)), 140.0, -12.0, 0.0),
    view("alaska-farms-august", Time::Noon, (11_500.0, 24_600.0, Ground(200.0)), 285.0, -10.0, 0.0),
    view("alaska-glacier-august", Time::Noon, (38_500.0, 12_500.0, Sea(900.0)), 285.0, -12.0, 0.0),
    view("alaska-ice-100ft", Time::Noon, (37_500.0, 9_900.0, Ground(32.0)), 285.0, -7.0, 0.0),
    view("alaska-towers", Time::Gold, (-40_500.0, -9_350.0, Sea(115.0)), 135.0, -6.0, 0.0),
    view("alaska-tide", Time::Gold, (-37_500.0, 500.0, Sea(330.0)), 215.0, -9.0, 0.0),
    view("alaska-tide-low", Time::Noon, (-31_500.0, 7_800.0, Sea(60.0)), 38.0, -5.0, 0.0),
    view("alaska-clear-denali", Time::Clear, (-24_000.0, 30_000.0, Sea(1500.0)), 334.0, 0.0, 0.0),
    view("alaska-clear-denali-city", Time::Clear, (-39_000.0, -14_500.0, Sea(700.0)), 346.0, -2.0, 0.0),
    // Ice and rivers: from 3,000, 1,000 and 200 feet, and into the sun and away from it.
    view("place-knik-3000ft", Time::Noon, (28_000.0, 14_000.0, Sea(980.0)), 118.0, -9.0, 0.0),
    view("place-knik-1000ft", Time::Noon, (29_200.0, 11_800.0, Sea(350.0)), 105.0, -8.0, 0.0),
    view("place-knik-200ft", Time::Gold, (31_050.0, 7_600.0, Sea(85.0)), 75.0, -4.0, 0.0),
    view("place-knik-ice-1000ft", Time::Gold, (40_000.0, 9_600.0, Ground(300.0)), 285.0, -9.0, 0.0),
    view("place-knik-ice-200ft", Time::Noon, (36_000.0, 8_600.0, Ground(60.0)), 290.0, -6.0, 0.0),
    view("place-knik-front", Time::Noon, (31_250.0, 6_700.0, Sea(95.0)), 60.0, -6.0, 0.0),
    view("place-knik-face", Time::Noon, (31_180.0, 7_150.0, Sea(75.0)), 80.0, -3.0, 0.0),
    view("place-knik-low", Time::Noon, (30_900.0, 9_700.0, Sea(58.0)), 75.0, -2.0, 0.0),
    view("place-bar-long", Time::Gold, (17_640.0, 18_070.0, Ground(28.0)), 300.0, -7.0, 0.0),
    view("place-bar-soft", Time::Noon, (19_520.0, 18_600.0, Ground(45.0)), 82.0, -14.0, 0.0),
    view("place-bars-500ft", Time::Noon, (20_600.0, 17_900.0, Ground(152.0)), 292.0, -11.0, 0.0),
    view("place-river-to-sun", Time::Gold, (21_500.0, 19_300.0, Ground(152.0)), 262.0, -7.0, 0.0),
    view("place-river-from-sun", Time::Gold, (13_500.0, 22_300.0, Ground(152.0)), 108.0, -7.0, 0.0),
    view("place-river-200ft", Time::Gold, (24_000.0, 16_600.0, Ground(60.0)), 285.0, -4.0, 0.0),
    view("place-matanuska", Time::Noon, (2_800.0, 25_300.0, Ground(300.0)), 20.0, -12.0, 0.0),
    view("place-gorge", Time::Noon, (30_600.0, 7_900.0, Sea(170.0)), 176.0, -3.0, 0.0),
    view("place-coast-road", Time::Noon, (-26_500.0, -35_000.0, Sea(60.0)), 120.0, -2.0, 0.0),
    // The base from a cockpit on the ground and from the circuit.
    view("base-stand", Time::Gold, (-36_492.0, -6_800.0, Ground(4.2)), 5.0, -1.0, LIT),
    view("base-stand-left", Time::Gold, (-36_492.0, -6_800.0, Ground(4.2)), 285.0, 0.0, LIT),
    view("base-taxi", Time::Noon, (-37_000.0, -6_826.0, Ground(4.2)), 252.0, -1.0, LIT),
    view("base-hold", Time::Gold, (-37_226.0, -6_790.0, Ground(4.2)), 352.0, -3.0, LIT),
    view("base-long-ramp", Time::Noon, (-35_900.0, -6_490.0, Ground(4.2)), 95.0, -1.0, LIT),
    view("base-hangars", Time::Gold, (-35_100.0, -6_440.0, Ground(4.2)), 128.0, 0.0, LIT),
    view("base-tower", Time::Noon, (-35_080.0, -6_430.0, Ground(9.0)), 128.0, 2.0, LIT),
    view("base-walk", Time::Noon, (-36_515.0, -6_690.0, Ground(1.7)), 215.0, 3.0, LIT),
    view("base-parking", Time::Noon, (-35_318.0, -6_978.0, Ground(1.7)), 60.0, 0.0, LIT),
    view("base-short-final", Time::December, (-37_800.0, -6_728.0, Sea(88.0)), 80.6, -4.0, LIT),
    view("base-final", Time::Gold, (-38_050.0, -6_770.0, Sea(105.0)), 80.6, -4.0, LIT),
    view("base-circuit", Time::Gold, (-36_800.0, -8_400.0, Sea(518.0)), 40.0, -20.0, LIT),
    view("base-car-park", Time::Noon, (-35_330.0, -7_000.0, Ground(20.0)), 60.0, -12.0, LIT),
    view("base-gate", Time::Noon, (-34_700.0, -7_250.0, Ground(60.0)), 330.0, -14.0, LIT),
    // Helicopter places, from low down.
    view("alaska-lift-december", Time::December, (43_560.0, 4_000.0, Ground(18.0)), 90.0, -4.0, 0.0),
    view("alaska-lift-far-december", Time::December, (42_900.0, 4_500.0, Ground(140.0)), 125.0, -7.0, 0.0),
    view("alaska-box-december", Time::December, (-26_260.0, -4_120.0, Ground(9.0)), 45.0, -6.0, 0.0),
    view("alaska-river-december", Time::December, (12_000.0, 21_000.0, Ground(60.0)), 112.0, -5.0, 0.0),
    view("alaska-lift-east", Time::Noon, (43_560.0, 4_000.0, Ground(18.0)), 90.0, -4.0, 0.0),
    view("alaska-lift-south", Time::Noon, (43_600.0, 4_040.0, Ground(18.0)), 180.0, 6.0, 0.0),
    view("alaska-lift-far", Time::Noon, (42_900.0, 4_500.0, Ground(140.0)), 125.0, -7.0, 0.0),
    view("alaska-box", Time::Noon, (-26_260.0, -4_120.0, Ground(9.0)), 45.0, -6.0, 0.0),
    // The city, from the inlet, over the harbour, over the station and between the towers.
    view("city-inlet", Time::Gold, (-42_300.0, -8_900.0, Sea(250.0)), 118.0, -3.0, LIT),
    view("city-towers", Time::Noon, (-40_900.0, -9_700.0, Sea(150.0)), 128.0, -4.0, LIT),
    view("city-street", Time::Noon, (-40_020.0, -10_238.0, Ground(2.2)), 90.0, 9.0, LIT),
    view("city-port", Time::Gold, (-40_350.0, -7_900.0, Sea(75.0)), 76.0, -5.0, LIT),
    view("city-port-close", Time::Noon, (-39_900.0, -8_600.0, Sea(75.0)), 48.0, -9.0, LIT),
    view("city-station", Time::Noon, (-39_560.0, -9_560.0, Sea(26.0)), 256.0, -6.0, LIT),
    view("city-hood", Time::Gold, (-44_900.0, -13_500.0, Sea(170.0)), 122.0, -12.0, LIT),
    view("city-hood-low", Time::Noon, (-44_330.0, -14_130.0, Ground(3.0)), 335.0, -1.0, LIT),
    view("city-hood-slips", Time::Gold, (-43_440.0, -14_440.0, Ground(4.0)), 112.0, -1.0, LIT),
    view("city-airport", Time::Noon, (-45_150.0, -14_050.0, Ground(60.0)), 160.0, -9.0, LIT),
    view("city-merrill", Time::Gold, (-38_300.0, -10_900.0, Ground(120.0)), 75.0, -11.0, LIT),
    view("city-tie-downs", Time::Noon, (-37_250.0, -10_560.0, Ground(1.7)), 100.0, 0.0, LIT),
    view("city-dock", Time::Gold, (-39_560.0, -7_330.0, Ground(12.0)), 205.0, 3.0, LIT),
    // Bridges with room under them, the road along the arm, and a gate.
    view("road-overpass", Time::Noon, (-38_140.0, -18_120.0, Ground(9.0)), 125.0, -2.0, 0.0),
    view("road-overpass-300ft", Time::Gold, (-38_300.0, -18_000.0, Ground(90.0)), 125.0, -18.0, 0.0),
    view("road-under", Time::Noon, (-38_160.0, -18_207.0, Ground(1.4)), 90.0, 1.0, 0.0),
    view("road-seward", Time::Gold, (-26_900.0, -34_420.0, Ground(14.0)), 125.0, -3.0, 0.0),
    view("road-glenn", Time::Noon, (-16_700.0, 10_000.0, Ground(60.0)), 30.0, -10.0, 0.0),
    view("road-gate", Time::Noon, (-35_800.0, -6_617.0, Ground(2.6)), 168.0, -3.0, 0.0),
    view("palmer-final", Time::Gold, (3_323.0, 29_400.0, Sea(165.0)), 0.0, -4.0, LIT),
    view("palmer-ramp", Time::Noon, (3_060.0, 31_960.0, Ground(1.8)), 335.0, 1.0, LIT),
    view("palmer-town", Time::Gold, (1_500.0, 31_500.0, Ground(90.0)), 35.0, -8.0, LIT),
    view("palmer-tower", Time::Noon, (2_010.0, 32_400.0, Ground(1.8)), 74.0, 11.0, LIT),
    view("palmer-farms", Time::Gold, (1_200.0, 29_700.0, Ground(60.0)), 70.0, -8.0, LIT),
    view("palmer-butte", Time::Gold, (3_400.0, 24_600.0, Sea(260.0)), 46.0, -3.0, 0.0),
    view("palmer-butte-top", Time::Gold, (5_194.0, 26_292.0, Ground(1.8)), 160.0, -6.0, 0.0),
    view("alaska-down", Time::Noon, (-37_000.0, -10_500.0, Sea(3048.0)), 90.0, -60.0, 0.0),
];

impl View {
    fn season(&self, map: &Map) -> Season {
        if self.name.ends_with("december") {
            return Season { winter: 1.0, snow_line: 300.0, lamps: self.lamps, ..Season::of(map) };
        }
        let usual = Season { mist: if self.time == Time::Dawn { 0.02 } else { 0.0 }, lamps: self.lamps, ..Season::of(map) };
        // The middle of August, before anything has turned.
        if self.name.ends_with("august") { Season { autumn: 0.0, snow_line: 1_900.0, ..usual } } else { usual }
    }

    fn camera(&self, stage: &mut Stage) -> Camera {
        let height = match self.height {
            Sea(h) => h,
            Ground(h) => h + stage.land().ground().expect("the land is loaded").height(self.east, self.north),
        };
        Camera {
            eye: v3(self.east, height, self.north),
            att: Quat::from_heading_pitch_bank(deg(self.heading), deg(self.pitch), 0.0),
            fov_y: deg(60.0),
            near: 0.1,
        }
    }
}

fn scene<'a>(view: &View, camera: Camera, frame: &'a Frame) -> Scene<'a> {
    Scene { seat: Seat::Outside, frame, camera, light: view.time.light(), weather: view.time.weather(), time: 100.0, exposure: 1.0 }
}

/// core/assets, where this program was built.
pub fn assets() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into()
}

pub fn load_land(stage: &mut Stage, assets: &Path, map: &'static Map) {
    let read = |file: &str| std::fs::read(assets.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    let start = std::time::Instant::now();
    // Without them, to see what they cost.
    let bare = std::env::var_os("GUNS_BARE").is_some();
    let built = map.roads.zip(map.towns).filter(|_| !bare).map(|(r, t)| [r, t].map(|f| read(&format!("world/{f}"))));
    let built = built.as_ref().map(|b| [&b[0][..], &b[1][..]]);
    stage.load_land(&LandFiles { built, world: &read(&format!("world/{}", map.world)), scenery: &read("scenery/scenery.gws"), sun: Time::Gold.light().sun }).unwrap_or_else(|e| panic!("{e}"));
    println!("land loaded in {:.1} s on {}", start.elapsed().as_secs_f64(), stage.device_name());
}

/// `guns land ground EAST NORTH`: heights round a place, for whoever chooses one, north at the top. Two squares, 20 and
/// 150 metres between the numbers.
fn ground(args: &[String]) {
    let [east, north] = [0, 1].map(|i| args[i].parse::<f64>().expect("east and north in metres"));
    let bytes = std::fs::read(assets().join("world").join(maps::ALASKA.world)).expect("the map");
    let ground = guns_world::Ground::read(&guns_world::Pack::open(&bytes).expect("a pack")).expect("ground");
    let middle = ground.height(east, north);
    println!("{middle:.1} m at the middle; the rest is above or below that");
    for step in [20.0, 150.0] {
        println!("{step} m apart");
        for j in (-6..=6).rev() {
            println!("{}", (-6..=6).map(|i| format!("{:6.0}", ground.height(east + i as f64 * step, north + j as f64 * step) - middle)).collect::<String>());
        }
    }
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "ground") {
        return ground(&args[1..]);
    }
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1] [scale]\nscenes: all, cost, or any part of these names");
        CANYON.iter().chain(ALASKA).for_each(|v| eprintln!("  {}", v.name));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let mut stage = Stage::open(size, Quality { scale: rest.get(2).map_or(1.0, |s| s.parse().unwrap()), detail, ..Quality::MAC });
    let cost_of = name.strip_prefix("cost");
    let wanted = |v: &&View| cost_of.is_some() || name == "all" || v.name.contains(name.as_str());
    for (map, views) in [(&maps::CANYON, CANYON), (&maps::ALASKA, ALASKA)] {
        let views: Vec<&View> = views.iter().filter(wanted).collect();
        // `cost` is the first map alone, and `cost-alaska` the second.
        if views.is_empty() || cost_of.is_some_and(|c| (c == "-alaska") != map.northern) {
            continue;
        }
        load_land(&mut stage, &assets(), map);
        match cost_of {
            Some(_) => cost(&mut stage, map, &views),
            None => draw(&mut stage, map, &views, dir),
        }
    }
}

/// The aircraft that stand about at home.
fn with_parked(stage: &mut Stage, map: &Map) -> Frame {
    let mut frame = Frame::default();
    frame.others.extend(guns_app::land::parked(map, map.home().threshold, &[]));
    if !frame.others.is_empty() {
        let files = guns_app::Assets::read_with(&assets(), &maps::ALASKA).expect("the jet");
        stage.load_jets(&files);
        stage.load_heavies();
    }
    frame
}

fn draw(stage: &mut Stage, map: &Map, views: &[&View], dir: &str) {
    let frame = with_parked(stage, map);
    for view in views {
        let start = std::time::Instant::now();
        stage.land().season = view.season(map);
        stage.clouds(&view.time.weather());
        let camera = view.camera(stage);
        // The clouds settle over a few frames.
        let settle = std::env::var("GUNS_SETTLE").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
        (0..settle).for_each(|_| stage.draw(&scene(view, camera, &frame)));
        let picture = stage.picture(&scene(view, camera, &frame));
        let path = format!("{dir}/{}.png", view.name);
        picture.save(&path);
        println!("{path} in {:.1} s", start.elapsed().as_secs_f64());
    }
}

/// Time of a frame in level flight: the whole of it, and the processor's share in choosing what of
/// the land to draw, on average and at worst. The worst matters as much, because one slow frame is
/// seen as a hitch.
fn cost(stage: &mut Stage, map: &Map, views: &[&View]) {
    let timed = std::env::var("GUNS_TIMED").ok().and_then(|n| n.parse().ok()).unwrap_or(300usize);
    let frame = with_parked(stage, map);
    println!("{:24} {:>8} {:>12} {:>8} {:>16}", "", "frame ms", "choosing ms", "at worst", "roads, buildings");
    for view in views {
        stage.land().season = view.season(map);
        stage.clouds(&view.time.weather());
        let mut camera = view.camera(stage);
        let step = camera.att.forward().flat() * (230.0 / 60.0);
        (0..30).for_each(|_| stage.draw(&scene(view, camera, &frame)));
        let (mut whole, mut choosing) = (0.0, Vec::with_capacity(timed));
        for _ in 0..timed {
            camera.eye += step;
            choosing.push(stage.choose_land(&scene(view, camera, &frame)));
            let start = std::time::Instant::now();
            stage.draw(&scene(view, camera, &frame));
            whole += start.elapsed().as_secs_f64() * 1e3;
        }
        let (mean, worst) = (choosing.iter().sum::<f64>() / timed as f64, choosing.iter().copied().fold(0.0, f64::max));
        let (roads, buildings) = stage.land().built_triangles();
        println!("{:24} {:8.2} {mean:12.2} {worst:8.2} {:>16}", view.name, whole / timed as f64, format!("{}k, {}k", roads / 1000, buildings / 1000));
    }
    println!("on {}", stage.device_name());
}
