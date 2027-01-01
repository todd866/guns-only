//! Named pictures of the land, so that anyone can draw the same one again.
//!
//! `guns land NAME DIRECTORY [WIDTHxHEIGHT] [detail or mac/tv]` draws every scene whose name contains NAME, or
//! all of them. Use `guns land pacific-run OUT 1152x648 tv` for a silent driving clip.
//! `guns land pacific-sprint OUT 1152x648 mac` drives the whole scored RC course.
//! `guns land cost -` and
//! `guns land cost-alaska -` time each scene, and with GUNS_BARE set do so
//! without roads and buildings, which means something only on a graphics card.

use std::path::{Path, PathBuf};

use guns_render::guns_world::{Map, maps, base::VEGAS_RC_START as FIELD};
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
    Dusk,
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
            Time::Dusk => (245.,2.),
        };
        Light { sun: V3::from_heading(deg(heading), deg(height)) }
    }

    fn weather(self) -> Weather {
        let usual = self.sky().weather(1);
        if matches!(self, Time::Clear | Time::December) { Weather { visibility: 420e3, cumulus: 0.03, cirrus: 0.25, ..usual } } else { usual }
    }

    fn sky(self) -> TimeOfDay {
        match self {
            Time::Dusk | Time::Gold | Time::Clear | Time::December => TimeOfDay::Evening,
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
    // Loose stones beside the eye, above the pass.
    view("alaska-stones-december", Time::Noon, (-9_830.0, 51_740.0, Ground(1.7)), 286.0, -9.0, 0.0),
    view("alaska-stones-august", Time::Noon, (-9_830.0, 51_740.0, Ground(1.7)), 286.0, -9.0, 0.0),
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
    // Government Hill at driver height: E Bluff Drive toward the Chugach Mountains, residential streets, and intersection.
    view("hood-bluff-noon", Time::Noon, (-37_910.0, -8_822.0, Ground(1.75)), 106.0, 0.0, 0.0),
    view("hood-bluff-gold", Time::Gold, (-37_910.0, -8_822.0, Ground(1.75)), 106.0, 0.0, LIT),
    view("hood-home-noon", Time::Noon, (-37_905.0, -8_892.0, Ground(1.75)), 101.0, -1.0, 0.0),
    view("hood-corner-gold", Time::Gold, (-38_020.0, -8_866.0, Ground(1.75)), 72.0, 0.0, LIT),
    // Widened Inner Anchorage Bowl driver-height views: Mountain View, Downtown signals, Fairview, and a STOP approach.
    view("hood-mtnview-gold", Time::Gold, (-35_810.0, -9_390.0, Ground(1.75)), 90.0, 0.0, LIT),
    view("hood-downtown-noon", Time::Noon, (-39_445.0, -9_970.0, Ground(1.75)), 90.0, 3.0, 0.0),
    view("hood-fairview-gold", Time::Gold, (-37_045.0, -11_212.0, Ground(1.75)), 90.0, 0.0, LIT),
    view("hood-stop-noon", Time::Noon, (-37_894.0, -8_846.0, Ground(1.75)), 16.0, 0.0, 0.0),
    view("road-overpass-300ft", Time::Gold, (-38_300.0, -18_000.0, Ground(90.0)), 125.0, -18.0, 0.0),
    view("road-under", Time::Noon, (-38_160.0, -18_207.0, Ground(1.4)), 90.0, 1.0, 0.0),
    view("road-girdwood", Time::Noon, (2_054.0, -38_735.0, Ground(14.5)), 20.0, -3.0, 0.0),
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

const PACIFIC: &[View] = &[
    view("pacific-hatcher-street", Time::Noon, (-41421.66, 48566.94, Ground(1.75)), 24.68, 1.0, 0.0),
    view("pacific-hatcher-skyline", Time::Noon, (-42710.20, 46943.31, Ground(1.75)), 38.04, 0.0, 0.0),
    view("pacific-dunes-street", Time::Noon, (8933.72, 719.17, Ground(1.75)), 26.76, 1.0, 0.0),
    view("pacific-dunes-skyline", Time::Noon, (6725.27, 278.06, Ground(1.75)), 77.80, 0.0, 0.0),
    view("pacific-redwood-street", Time::Noon, (11607.08, -8722.15, Ground(1.75)), -177.99, 1.0, 0.0),
    view("pacific-redwood-skyline", Time::Noon, (10851.90, -6522.37, Ground(1.75)), 161.54, 0.0, 0.0),
    view("pacific-station-1", Time::Noon, (-49955.86, 50026.86, Ground(1.75)), 109.37, 3., 0.),
    view("pacific-station-2", Time::Noon, (-38200.74, 40930.50, Ground(1.75)), 87.22, 3., 0.),
    view("pacific-station-3", Time::Noon, (-786.81, 13212.32, Ground(1.75)), -169.43, 3., 0.),
    view("pacific-station-4", Time::Noon, (20028.33, -10878.09, Ground(1.75)), 167.19, 3., 0.),
    view("pacific-station-5", Time::Noon, (35663.28, -36749.62, Ground(1.75)), 129.61, 3., 0.),
    view("pacific-station-6", Time::Noon, (56548.93, -29560.02, Ground(1.75)), 136.70, 3., 0.),
    view("pacific-cliff-street", Time::Noon, (32883.50, -30038.98, Ground(1.75)), -57.70, 1., 0.),
    view("pacific-cliff-skyline", Time::Noon, (32791.03, -29985.36, Ground(63.)), 117.97, -20., 0.),
    view("pacific-cliff-dusk", Time::Dusk, (32815.27, -30021.60, Ground(12.)), 65.27, -7., 0.),
    view("pacific-anchorage-street", Time::Noon, (-36140.90, 35662.21, Ground(1.6)), 168.23, 1.0, 0.0),
    view("pacific-anchorage-in", Time::Noon, (-35701.99, 37478.44, Ground(1.6)), -166.41, 1.0, 0.0),
    view("pacific-anchorage-skyline", Time::Noon, (-35674.46, 37551.96, Ground(1.6)), -166.14, 1.0, 0.0),
    view("pacific-anchorage-above", Time::Noon, (-36161.84, 35884.81, Ground(300.)), 174.63, -38.0, 0.0),
    view("pacific-passage-street", Time::Noon, (-19291.51, 20890.91, Ground(1.6)), 143.27, 1.0, 0.0),
    view("pacific-passage-skyline", Time::Noon, (-20479.02, 22516.43, Ground(1.6)), 143.85, 1.0, 0.0),
    view("pacific-vancouver-street", Time::Noon, (-5318.46, 17023.47, Ground(1.6)), 93.71, 1.0, 0.0),
    view("pacific-vancouver-in", Time::Noon, (-7169.62, 17500.60, Ground(1.6)), 104.45, 1.0, 0.0),
    view("pacific-vancouver-skyline", Time::Noon, (-7241.82, 17533.83, Ground(1.6)), 104.86, 1.0, 0.0),
    view("pacific-vancouver-above", Time::Noon, (-5557.48, 17035.51, Ground(300.)), 92.88, -38.0, 0.0),
    view("pacific-seattle-street", Time::Noon, (-2148.61, 5918.73, Ground(1.6)), 177.47, 1.0, 0.0),
    view("pacific-seattle-in", Time::Noon, (-1726.35, 7780.15, Ground(1.6)), -167.22, 1.0, 0.0),
    view("pacific-seattle-skyline", Time::Noon, (-1713.44, 7857.28, Ground(1.6)), -167.35, 1.0, 0.0),
    view("pacific-seattle-above", Time::Noon, (-2152.47, 6157.94, Ground(300.)), 179.08, -38.0, 0.0),
    view("pacific-francisco-street", Time::Noon, (26970.51, -17459.03, Ground(1.6)), -147.98, 7.0, 0.0),
    view("pacific-francisco-in", Time::Noon, (25226.00, -15263.04, Ground(1.6)), 129.05, 1.0, 0.0),
    view("pacific-francisco-skyline", Time::Noon, (25160.13, -15220.40, Ground(1.6)), 128.81, 1.0, 0.0),
    view("pacific-francisco-above", Time::Noon, (26247.31, -16142.23, Ground(280.)), 130.3, -44.0, 0.0),
    view("pacific-angeles-street", Time::Noon, (43440.05, -34726.10, Ground(1.6)), -0.02, 1.0, 0.0),
    view("pacific-angeles-in", Time::Noon, (42880.22, -36275.90, Ground(1.6)), 19.86, 1.0, 0.0),
    view("pacific-angeles-skyline", Time::Noon, (42807.00, -36305.88, Ground(1.6)), 21.84, 1.0, 0.0),
    view("pacific-angeles-above", Time::Noon, (43440.42, -34966.29, Ground(300.)), -0.09, -38.0, 0.0),
    view("pacific-vegas-wheel", Time::Noon, (51598.45, -23705., Ground(1.6)), 40., 24., 0.),
    view("pacific-vegas-dusk", Time::Dusk, (51598.45, -23943.91, Ground(1.6)), -0.81, 5.0, 0.0),
    view("pacific-seattle-dusk", Time::Dusk, (-2100.0, 6350.0, Ground(70.0)), 179.0, -9.0, 0.0),
    view("pacific-vegas-street", Time::Noon, (51598.45, -23943.91, Ground(1.6)), -0.81, 1.0, 0.0),
    view("pacific-vegas-in", Time::Noon, (51587.56, -25542.31, Ground(1.6)), 0.39, 1.0, 0.0),
    view("pacific-vegas-skyline", Time::Noon, (51519.94, -25966.78, Ground(1.6)), 2.22, 1.0, 0.0),
    view("pacific-vegas-above", Time::Noon, (51599.77, -24183.92, Ground(300.)), -0.31, -38.0, 0.0),
    view("pacific-baja-street", Time::Noon, (51929.54, -43900.32, Ground(1.6)), -172.49, 1.0, 0.0),
    view("pacific-baja-skyline", Time::Noon, (52860.67, -42181.38, Ground(1.6)), -151.56, 1.0, 0.0),
    view("pacific-vegas-drive", Time::Noon, (51_500., -22_865., Ground(1.75)), 160., 1., 0.),
    view("pacific-arctic", Time::Noon, (-52_900.0, 52_950.0, Ground(12.0)), 118.0, -5.0, 0.0),
    view("pacific-hatcher", Time::Noon, (-45_471.0, 45_879.0, Ground(14.0)), 109.0, -4.0, 0.0),
    view("pacific-arm", Time::Noon, (-25_497.0, 30_482.0, Ground(9.0)), 90.0, -3.0, 0.0),
    view("pacific-passage", Time::Noon, (-19_080.0, 20_600.0, Ground(14.0)), 118.0, -5.0, 0.0),
    view("pacific-vancouver", Time::Noon, (-3_701.0, 16_452.0, Ground(10.0)), 94.0, -4.0, 0.0),
    view("pacific-water-river", Time::Noon, (-31_230., 32_234., Ground(3.)), 150., -8., 0.),
    view("pacific-water-bridge", Time::Noon, (12_455., -8_817., Ground(18.)), 48., -13., 0.),
    view("pacific-water-lake", Time::Noon, (1_090., 1_610., Ground(8.)), 46., -4., 0.),
    view("pacific-water-hills", Time::Noon, (28_190., -17_963., Ground(7.)), 166., -9., 0.),
    view("pacific-volcano", Time::Noon, (-2_055.0, 6_853.0, Ground(32.0)), 66.0, 4.0, 0.0),
    view("pacific-dunes", Time::Gold, (6_800.0, 940.0, Ground(16.0)), 318.0, -9.0, 0.0),
    view("pacific-redwood", Time::Noon, (11_620.0, -8_760.0, Ground(12.0)), 90.0, -4.0, 0.0),
    view("pacific-strait", Time::Noon, (20_175.0, -11_072.0, Ground(16.0)), 143.0, -3.0, 0.0),
    view("pacific-bridge-far", Time::Noon, (22_000., -7_350., Sea(450.)), 178., -4., 0.),
    view("pacific-bridge-deck", Time::Noon, (21_574.5, -12_694.5, Sea(54.3)), 135., 6., 0.),
    view("pacific-bridge-north", Time::Noon, (-15_400., 26_600., Ground(12.)), 269., 2., 0.),
    view("pacific-bridge", Time::Noon, (21_000.0, -11_000.0, Ground(30.0)), 151.0, -3.0, 0.0),
    view("pacific-cliff", Time::Noon, (33_495.0, -33_152.0, Ground(14.0)), 153.0, -5.0, 0.0),
    view("pacific-basin", Time::Noon, (51_500.0, -23_000.0, Ground(14.0)), 131.0, -4.0, 0.0),
    view("pacific-thaw", Time::Noon, (-16_511.0, 28_647.0, Ground(6.0)), 164.0, -3.0, 0.0),
    view("pacific-edge", Time::Noon, (16_500.0, -12_615.0, Ground(2.5)), 96.0, -2.0, 0.0),
    view("pacific-field-start", Time::Noon, (FIELD[0]-2., FIELD[1]-3.4, Ground(0.92)), 0.0, -6.0, 0.0),
    view("pacific-field", Time::Noon, (FIELD[0]-60., FIELD[1]-220., Ground(45.0)), 14.0, -14.0, 0.0),
    view("pacific-coast", Time::Noon, (0.0, 0.0, Sea(6000.0)), 315.0, -33.0, 0.0),
];

fn study_files(dir: &Path) -> Result<[Vec<u8>; 3], String> {
    let read = |file: &str| std::fs::read(dir.join(file))
        .map_err(|e| format!("Pacific pack {file}: {e}. Run tools/world/coast/pack.py after pictures.py"));
    Ok([read("pacific.gwp")?, read("pacific.gwr")?, read("pacific.gwt")?])
}

#[test]
fn missing_study_is_reported() {
    let error = study_files(Path::new("missing-pacific-pack")).unwrap_err();
    assert!(error.contains("pacific.gwp") && error.contains("pack.py"));
}

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_river_clearance() {
    use guns_render::guns_world::{Ground, Layer, Pack, roads::Roads, pack::cover::WATER};
    let [world, roads, _] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let pack = Pack::open(&world).unwrap();
    let ground = Ground::read(&pack).unwrap();
    let cover = pack.plain(Layer::Cover,0,8192).unwrap();
    let roads = Roads::read(&roads).unwrap();
    // These are the seven river crossings. The older sea bridges also
    // have wet cells at the shoreline, where the deck meets the ground.
    let sites = [[-35331.,38695.],[-31168.,32219.],[6299.,427.],[9278.,59.],
                 [12526.,-8759.],[28264.,-18083.],[39164.,-36979.]];
    let mut crossings = 0;
    for (id, way) in roads.ways.iter().enumerate() {
        if !sites.iter().any(|&p| roads.near(p,10.).contains(&id)) { continue; }
        let mut least = f64::INFINITY;
        for m in 0..way.length.ceil() as usize {
            let ([x,z], _) = roads.along(id, m as f64);
            let cell = |p: f64| ((p+61440.)/15.) as usize;
            if cover[cell(z)*8192+cell(x)] != WATER || ground.height(x,z) <= 1. { continue; }
            let clearance = roads.deck(id,m as f64,&ground) - ground.height(x,z);
            least = least.min(clearance);
        }
        if least.is_finite() {
            println!("way {id} clearance {least:.2} m at {:?}",roads.nodes[way.from].at);
            assert!(way.bridge && least >= 3., "way {id} clearance {least:.2} m");
            crossings += 1;
        }
    }
    assert_eq!(crossings,7);
}

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_streets_and_footprints() {
    use guns_render::guns_world::{Ground, Layer, Pack, roads::{Kind, Roads}, towns::Towns};
    let [world, roads, towns] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let pack = Pack::open(&world).unwrap();
    let ground = Ground::read(&pack).unwrap();
    let cover = pack.plain(Layer::Cover,0,8192).unwrap();
    let roads = Roads::read(&roads).unwrap();
    let towns = Towns::read(&towns).unwrap();
    assert!(towns.buildings.len() > 1000 && !towns.lots.is_empty());
    let mut reached = vec![false; roads.nodes.len()];
    let mut pending = Vec::new();
    for w in &roads.ways {
        if w.kind == Kind::Primary { pending.extend([w.from,w.to]); }
    }
    while let Some(node) = pending.pop() {
        if std::mem::replace(&mut reached[node],true) { continue; }
        for &id in roads.at(node) {
            let w = &roads.ways[id as usize];
            pending.extend([w.from,w.to]);
        }
    }
    let long = roads.ways.iter().enumerate().filter(|(_,w)| w.bridge && w.length > 900.);
    let decks: Vec<_> = long.map(|(i,w)| roads.deck(i,w.length*0.5,&ground)).collect();
    assert_eq!(decks.len(),2);
    assert!(decks.iter().all(|h| *h > 35.),"{decks:?}");
    for w in &roads.ways {
        if w.kind == Kind::Street { assert!(reached[w.from] && reached[w.to]); }
    }
    let cliff = towns.buildings.iter().find(|b| b.build == guns_render::guns_world::towns::Build::Hangar).unwrap();
    assert!(roads.near(cliff.at.map(f64::from),20.).iter().any(|&w| roads.ways[w].kind == Kind::Street));
    let hill_view = PACIFIC.iter().find(|v| v.name == "pacific-francisco-street").unwrap();
    let eye = [hill_view.east,hill_view.north];
    let (s,c) = hill_view.heading.to_radians().sin_cos();
    for hand in [-1.,1.] {
        let row = towns.near(eye,90.).filter(|b| {
            let [x,z] = b.at.map(f64::from);
            let across = ((z-eye[1])*s-(x-eye[0])*c)*hand;
            let ahead = (x-eye[0])*s+(z-eye[1])*c;
            b.build == guns_render::guns_world::towns::Build::House && (10. ..20.).contains(&across)
                && (0. ..70.).contains(&ahead)
        });
        assert_eq!(row.count(),8);
    }
    let mut towers = 0;
    for b in &towns.buildings {
        use guns_render::guns_world::towns::Build;
        let hill = b.on_francisco_hills() && matches!(b.build, Build::House | Build::Tower);
        if hill && b.build == Build::Tower { towers += 1; }
        let centre = b.at.map(f64::from);
        let (s,c) = f64::from(b.heading).sin_cos();
        let nearby = roads.near(centre,100.);
        for other in towns.near(centre,100.).filter(|other| !std::ptr::eq(*other,b)) {
            let delta = [f64::from(other.at[0]-b.at[0]),f64::from(other.at[1]-b.at[1])];
            let separated = [b,other].into_iter().any(|axis| {
                let angle = f64::from(axis.heading);
                [angle,angle+std::f64::consts::FRAC_PI_2].into_iter().any(|direction| {
                    let (sin,cos) = direction.sin_cos();
                    let reach = |item: &guns_render::guns_world::towns::Building| {
                        let (s,c) = (direction-f64::from(item.heading)).sin_cos();
                        (f64::from(item.length)*c.abs()+f64::from(item.width)*s.abs())*0.5
                    };
                    (delta[0]*sin+delta[1]*cos).abs() >= reach(b)+reach(other)
                })
            });
            assert!(separated, "{b:?} overlaps {other:?}");
        }
        if hill {
            let (floor,depth) = b.hill_base(&ground);
            assert!(depth <= 63, "{b:?} depth {depth}");
            for i in 0..=16 {
                for j in 0..=16 {
                    let u = f64::from(b.length)*(i as f64/16.-0.5);
                    let v = f64::from(b.width)*(j as f64/16.-0.5);
                    let h = ground.height(centre[0]+s*u-c*v,centre[1]+c*u+s*v);
                    assert!(floor >= h && floor-f64::from(depth)*0.125 <= h, "{b:?} at {h}");
                }
            }
        }
        for a in [-0.5,0.,0.5] {
            for d in [-0.5,0.,0.5] {
                let (u,v) = (a*f64::from(b.length),d*f64::from(b.width));
                let p = [centre[0]+s*u-c*v,centre[1]+c*u+s*v];
                let [x,z] = p.map(|x| ((x+61440.)/15.) as usize);
                assert!(ground.height(p[0],p[1]) > 0. && (cover[z*8192+x] < 4 || cover[z*8192+x] == guns_render::guns_world::pack::cover::TOWN),"{b:?}");
                // Match towns.py and Ground::height. A shading normal blends in
                // neighbouring cells, including cliffs past a pier's landfall.
                use guns_render::guns_world::{NEAR_HALF, NEAR_SPACING as STEP};
                let [east,north] = p.map(|v| ((v+NEAR_HALF)/STEP).floor()*STEP-NEAR_HALF);
                let corners = [[0.,0.],[STEP,0.],[0.,STEP],[STEP,STEP]];
                let [sw,se,nw,ne] = corners.map(|[u,v]| ground.height(east+u,north+v));
                for rise in [(sw-se).hypot(sw-nw), (ne-se).hypot(ne-nw)] {
                    let limit = if hill { 0.20 } else { 0.12 };
                    assert!(rise <= limit*STEP,"{b:?} at {p:?}, rise {rise} over {STEP}");
                }
                let dx = ((p[0]-FIELD[0]).abs()-30.).max(0.);
                let dz = ((p[1]-(FIELD[1]+55.)).abs()-80.).max(0.);
                assert!(dx.hypot(dz) > 260.,"{b:?}");
                for &w in &nearby {
                    let way = &roads.ways[w];
                    let furniture = matches!(b.build, guns_render::guns_world::towns::Build::Pylon
                        | guns_render::guns_world::towns::Build::Glasshouse);
                    let margin = if way.kind == Kind::Primary && !furniture {14.} else {way.width/2.};
                    assert!(roads.away(w,p) >= margin,"{b:?} on road {w}");
                }
            }
        }
    }
    assert!((25..=40).contains(&towers), "{towers} towers");
}

impl View {
    fn season(&self, map: &Map) -> Season {
        if *map == maps::PACIFIC {
            let winter = if self.north > 22_000. { 1.0 } else { 0.0 };
            return Season { winter, autumn: 0.0, ..Season::of(map) };
        }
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
        eprintln!("usage: guns land SCENE DIRECTORY [WIDTHxHEIGHT] [0, 1, mac or tv] [scale]\nscenes: all, cost, or any part of these names");
        CANYON.iter().chain(ALASKA).chain(PACIFIC).for_each(|v| eprintln!("  {}", v.name));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let quality = match rest.get(1).map(String::as_str) {
        Some("mac") => Quality::MAC,
        Some("tv") => Quality::TV,
        detail => Quality {
            scale: rest.get(2).map_or(1.0, |s| s.parse().unwrap()),
            detail: detail.map_or(1, |d| d.parse().unwrap()),
            ..Quality::MAC
        },
    };
    let study = name.starts_with("pacific").then(|| {
        let path = assets().join("../target/coast/pack");
        study_files(&path).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2);
        })
    });
    let mut stage = Stage::open(size, quality);
    if let Some([world, roads, towns]) = study {
        let wanted = |v: &&View| match name.as_str() {
            "pacific-cities" => v.name.ends_with("-above") || v.name.ends_with("-in")
                || (v.name.ends_with("-street") || v.name.ends_with("-skyline")) && !v.name.contains("hatcher")
                && !v.name.contains("dunes") && !v.name.contains("redwood") && !v.name.contains("cliff"),
            "pacific-towns" => v.name.ends_with("-street") || v.name.ends_with("-skyline")
                || matches!(v.name, "pacific-francisco-hill" | "pacific-angeles-palms" | "pacific-baja-houses")
                || v.name.starts_with("pacific-bridge") || v.name == "pacific-vegas-drive",
            "pacific-streets" => v.name.ends_with("-street"),
            "pacific-cost" => matches!(v.name, "pacific-vancouver-street" | "pacific-francisco-street" | "pacific-vegas-street"),
            "pacific-time" => TIMED.contains(&&v.name["pacific-".len()..]),
            _ => v.name.starts_with(name.as_str()),
        };
        let views: Vec<_> = PACIFIC.iter().filter(wanted).collect();
        load_pacific(&mut stage, [world, roads, towns]);
        if name == "pacific-time" { return cost(&mut stage, &maps::PACIFIC, &views); }
        if matches!(name.as_str(), "pacific-run" | "pacific-sprint") {
            return rollout(&mut stage, dir, size, if name == "pacific-run" { Drive::Launch } else { Drive::Sprint });
        }
        return draw(&mut stage, &maps::PACIFIC, &views, dir);
    }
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

fn load_pacific(stage: &mut Stage, [world, roads, towns]: [Vec<u8>;3]) {
    let scenery = std::fs::read(assets().join("scenery/scenery.gws")).expect("scenery");
    let files = LandFiles { world: &world, built: Some([&roads, &towns]), scenery: &scenery, sun: Time::Noon.light().sun };
    if let Err(e) = stage.load_land(&files) {
        eprintln!("Pacific pack: {e}");
        std::process::exit(2);
    }
}

/// guns drive OUT SIZE coast mac|tv [survey | FROM TO | [live|pair] EAST NORTH HEADING_DEGREES]
/// Live and pair write frame-times.csv beside the captures after the drive.
pub fn coast(dir: &str, size: (u32,u32), args: &[String]) {
    let quality = match args.first().map(String::as_str) {
        Some("mac") => Quality::MAC,
        Some("tv") => Quality::TV,
        _ => panic!("coast requires mac or tv followed by optional stop names or east north heading"),
    };
    if let [mode, rest @ ..] = &args[1..] && matches!(mode.as_str(), "live" | "pair") {
        let start = match rest {
            [] => None,
            [x,z,h] => {
                let number = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite()).expect("finite drive coordinate");
                let pos = [number(x),number(z),deg(number(h))];
                assert!(pos[..2].iter().all(|v| v.abs() <= guns_render::guns_world::NEAR_HALF));
                Some(pos)
            }
            _ => panic!("live or pair takes optional east north heading in degrees"),
        };
        let mut stage = Stage::open(size, quality);
        return live_drive(&mut stage, size, dir, args[0] == "tv", mode == "pair", start);
    }
    let files = study_files(&assets().join("../target/coast/pack")).expect("coast pack");
    let mut stage = Stage::open(size, quality);
    load_pacific(&mut stage, files);
    rollout(&mut stage, dir, size, Drive::Coast(&args[1..]));
}

/// Exercise the app's controller dispatch, camera, world life and HUD, without a window or audio.
fn live_drive(stage: &mut Stage, size: (u32,u32), dir: &str, far: bool, pair: bool, start: Option<[f64;3]>) {
    use guns_core::{Held, Device, DeviceInput};
    let files = guns_app::Assets::pacific(&assets(), &assets().join("../target/coast/pack")).unwrap();
    let ground = stage.load_all(&files).unwrap();
    let save = start.map_or_else(String::new, |[x,z,h]| format!("drive-pacific-at {x} {z} {h}"));
    let mut app = guns_app::App::new(Box::new(ground), save.as_bytes(), false);
    app.set_shape(size);
    app.set_far(far);
    // Let the first pad claim the driver, then join with a real button press.
    // Constructing two panes directly would bypass couch ownership.
    let pad = |id, pressed| Held { id, model: id+2, input: DeviceInput {
        device: Device::Pad as u32, pads: 2, buttons: pressed, pressed, ..Default::default()
    }};
    app.advance_all(0., &[pad(1, guns_core::button::L3)]);
    if pair {
        app.advance_all(0.02, &[pad(1,0), pad(2,guns_core::button::A)]);
        app.advance_all(0.04, &[pad(1,0), pad(2,0)]);
    }
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let initial = app.driving().unwrap().positions();
    let seats = if pair { 2 } else { 1 };
    assert_eq!(initial.len(),seats);
    if let Some([x,z,_]) = start {
        assert!((initial[0].x-x).abs() < 0.1 && (initial[0].z-z).abs() < 0.1, "missed requested start");
    }
    const FRAMES: usize = 750;
    const WARMUP: usize = 15;
    let mut times: [Vec<f64>;5] = std::array::from_fn(|_| Vec::with_capacity(FRAMES-WARMUP));
    let mut generations = Vec::with_capacity(FRAMES-WARMUP);
    let mut captures = Vec::with_capacity(4);
    let initial_shadow = stage.land().hills.generation;
    let mut previous = initial_shadow;
    let mut late = 0;
    // Stop accelerating after the matched captures. Let the clock run through
    // a full terrain shadow change, including publication of the new textures.
    for frame in 0..FRAMES {
        let inputs = [0,1].map(|seat| Held { id: seat+1, model: seat+3, input: DeviceInput {
            device: Device::Pad as u32, pads: seats as u32,
            triggers: [0.,if (13..150).contains(&frame) { 0.78 - 0.1*seat as f32 } else { 0. }], ..Default::default()
        }});
        let start = std::time::Instant::now();
        app.advance_all((frame+3) as f64 / 50., &inputs[..seats]);
        assert!(app.bound_for().is_none());
        stage.cut(&mut app);
        let prepared = std::time::Instant::now();
        stage.submit_live(&mut app);
        let submitted = std::time::Instant::now();
        stage.wait_all();
        let done = std::time::Instant::now();
        if frame >= WARMUP {
            generations.push(stage.land().hills.generation);
            late += usize::from((done-start).as_secs_f64() > 0.020);
            // GPU execution overlaps submission. Only the remaining wait is
            // measured separately. The percentiles need not add up.
            let parts = [done-start, prepared-start, done-prepared, submitted-prepared, done-submitted];
            for (series, duration) in times.iter_mut().zip(parts) {
                series.push(duration.as_secs_f64()*1000.);
            }
        }
        if matches!(frame, 0|75|149|749) {
            // Keep the readback on the requested frame. Encoding it here
            // stalls submission and perturbs the frames immediately after it.
            captures.push((frame,stage.capture_output()));
        }
        let generation = stage.land().hills.generation;
        if generation != previous {
            println!("hill shadows changed at frame {frame}, {:.2} ms", (done-start).as_secs_f64()*1000.);
            previous = generation;
        }
    }
    assert!(previous > initial_shadow && previous - initial_shadow < 10, "expected incremental shadow refreshes");
    println!("over 20 ms: {late}/{}", times[0].len());
    let end = app.driving().unwrap().positions();
    println!("{}: panes {}, start {initial:?}, end {end:?}", stage.device_name(), app.panes());
    assert_eq!(app.panes(),seats);
    assert_eq!(end.len(),seats);
    let forward = V3::from_heading(start.map_or(0., |p| p[2]),0.);
    for (origin,finish) in initial.iter().zip(end) {
        assert!((finish-*origin).dot(forward) > 4., "controller did not advance its vehicle");
    }
    for (frame,picture) in captures {
        picture.save(&format!("{dir}/drive-{frame}.png"));
    }
    // Preserve frame order before sorting for the summary. Keep formatting
    // and file I/O outside the timed loop, including between measured frames.
    let mut trace = String::from("frame,shadow_generation,frame_ms,update_cut_ms,draw_wait_ms,submission_ms,remaining_wait_ms\n");
    for (i,generation) in generations.iter().enumerate() {
        use std::fmt::Write;
        let [total,update,draw,submit,wait] = times.each_ref().map(|series| series[i]);
        writeln!(trace,"{},{generation},{total:.6},{update:.6},{draw:.6},{submit:.6},{wait:.6}",i+WARMUP).unwrap();
    }
    std::fs::write(Path::new(dir).join("frame-times.csv"),trace).expect("write driving frame times");
    for (label, series) in ["app frame", "update and cut", "draw and wait", "through submission", "remaining wait"].into_iter().zip(&mut times) {
        series.sort_by(f64::total_cmp);
        println!("{label} ms median {:.2}, p95 {:.2}", series[series.len()/2], series[series.len()*95/100]);
    }
}

enum Drive<'a> { Launch, Sprint, Coast(&'a [String]) }

/// Follow the same smooth transitions as rc_pavement through the left
/// starting box. Only the controller sees this line. The timer, vehicle
/// and collision code are the same ones used by a player.
fn sprint_line() -> Vec<[f64; 2]> {
    use guns_render::guns_world::base::RC_GATES;
    let mut line = Vec::new();
    for gates in RC_GATES.windows(2) {
        let [x,z] = gates[0];
        let [u,v] = gates[1];
        for step in 0..8 {
            let t = f64::from(step)/8.;
            line.push([FIELD[0]+x-2.+(u-x)*t*t*(3.-2.*t), FIELD[1]+z+(v-z)*t]);
        }
    }
    let [x,z] = RC_GATES[3];
    for extra in [0., 14.] { line.push([FIELD[0]+x-2., FIELD[1]+z+extra]); }
    line
}

/// A repeatable drive. Encode frames as they arrive
/// so comparisons never leave hundreds of uncompressed pictures on disk.
fn rollout(stage: &mut Stage, dir: &str, size: (u32,u32), mode: Drive<'_>) {
    use guns_core::{Device, DeviceInput};
    use std::{io::Write, process::{Command, Stdio}};
    let land = stage.land();
    let terrain = guns_app::land::Terrain::new(land.ground().unwrap().clone(), land.towns().cloned())
        .with_roads(land.roads().cloned());
    let view = PACIFIC.iter().find(|v| v.name == "pacific-field-start").unwrap();
    land.season = view.season(&maps::PACIFIC);
    let country = land.country().expect("Pacific terrain");
    use guns_render::guns_life::Country;
    use guns_app::wheels::{Wheels, coast::stops, guest::Guest};
    let stop = |name: &str| stops().find(|p| p.name.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| panic!("unknown Pacific stop {name}"));
    let sprint = matches!(mode, Drive::Sprint);
    let coast = if let Drive::Coast(args) = mode { Some(args) } else { None };
    let mut drive = match coast {
        None => Wheels::odyssey_drive(&terrain).unwrap(),
        Some([]) => Wheels::free_drive(&terrain, None),
        Some([mode]) if mode == "survey" => {
            let places = stops().collect::<Vec<_>>();
            let roads = stage.land().roads().unwrap().clone();
            for place in &places {
                assert!(roads.nodes.iter().any(|node| node.at == place.at), "missing junction at {}", place.name);
            }
            let mut joined = 0;
            for pair in places.windows(2) {
                let [a,b] = [pair[0], pair[1]];
                let (at,_) = a.lane(b, &terrain).expect("road at stop");
                let trip = Wheels::coast_trip(&terrain, a, b);
                if trip.is_some() && Wheels::coast_trip(&terrain, b, a).is_some() { joined += 1; }
                println!("{} {:?} offset {:.0} m to {}: {} points", a.name, at,
                    v3(a.at[0]-at[0],0.,a.at[1]-at[1]).length(), b.name, trip.and_then(|w| w.coast_path().map(|p|p.len())).unwrap_or(0));
            }
            assert_eq!(joined,places.len()-1, "unreachable mainland stop");
            println!("{joined} pairs connected in both directions");
            return;
        }
        Some([from,to]) => Wheels::coast_trip(&terrain,stop(from),stop(to)).expect("no connecting Pacific road"),
        Some([x,z,h]) => {
            let parse = |s: &str| s.parse::<f64>().ok().filter(|v| v.is_finite()).expect("finite coordinate");
            let mut w = Wheels::free_drive(&terrain,None);
            w.stand([parse(x),parse(z)],deg(parse(h)),&terrain);
            w
        }
        _ => panic!("expected survey, two stop names or east north heading"),
    };
    let mut guest = if sprint { Some(Guest::new(Device::Pad,sprint_line(),12.)) }
        else { drive.coast_path().map(|p| Guest::new(Device::Pad,p.to_vec(),16.)) };
    let filename = if sprint { "pacific-sprint.mp4" } else if coast.is_some() { "coast.mp4" } else { "pacific-run.mp4" };
    let origin = drive.car.pos;
    println!("local winter fraction {:.3}",country.winter_fraction(origin.x,origin.z));
    stage.clouds(&view.time.weather());
    std::fs::create_dir_all(dir).expect("create driving capture directory");
    let mut movie = Command::new("ffmpeg").args(["-v","error","-nostdin","-f","rawvideo","-s",
        &format!("{}x{}",size.0,size.1),"-pix_fmt","rgba","-r","50","-i","-","-an","-c:v",
        "libx264","-threads","2","-preset","veryfast","-crf","16","-pix_fmt","yuv420p","-y"])
        .arg(Path::new(dir).join(filename)).stdin(Stdio::piped()).spawn().expect("ffmpeg");
    let mut stream = movie.stdin.take().unwrap();
    let mut tick = 0;
    let mut times = Vec::new();
    let frames = if sprint { 650 } else { 200 };
    for n in 0..frames {
        while tick < n*120/50 {
            let throttle = if (30..390).contains(&tick) { 0.72 } else { 0. };
            let input = guest.as_mut().map_or_else(|| DeviceInput {
                device: Device::Pad as u32, pads: 1, triggers: [0.,throttle], ..Default::default()
            }, |pilot| pilot.input(&drive));
            drive.read(&input, &terrain);
            drive.tick(&terrain, Some(country.as_ref()), &[]);
            tick += 1;
        }
        drive.follow(1., 0.02);
        let camera = drive.camera(&terrain);
        let frame = drive.frame();
        stage.life().show(&Default::default());
        stage.life().show_also(drive.corridor_bodies(camera.eye, &terrain), []);
        stage.life().show_also(drive.bodies(), []);
        let mut shot = scene(view, camera, &frame);
        shot.time = n as f64 / 50.;
        if n == 0 { for _ in 0..12 { stage.draw(&shot); } }
        let start = std::time::Instant::now();
        let image = stage.picture(&shot);
        times.push(start.elapsed().as_secs_f64()*1000.);
        if n % 50 == 0 || n + 1 == frames {
            println!("frame {n} at {:?}, {:.2} m/s",drive.car.pos,drive.car.speed());
        }
        if stream.write_all(&image.rgba).is_err() { break; }
    }
    drop(stream);
    assert!(movie.wait().unwrap().success() && times.len() == frames);
    times.sort_by(f64::total_cmp);
    println!("{} render and readback ms median {:.2}, p95 {:.2}", stage.device_name(),times[frames/2-1],times[frames*95/100-1]);
    if sprint {
        let ticks = drive.sprint_times()[0].expect("missed a scored RC gate");
        println!("Vegas sprint finished in {ticks} ticks");
    } else if coast.is_none() {
        assert!(drive.car.pos.z > FIELD[1]+32., "the buggy did not reach the first arch");
    } else {
        if guest.is_some() {
            let p = drive.car.pos;
            let road = stage.land().roads().unwrap().nearest_drivable([p.x,p.z],drive.car.att.forward().heading(),30.)
                .expect("truck left the road");
            let offset = v3(road.at[0]-p.x,0.,road.at[1]-p.z).length();
            println!("distance from right lane centre {offset:.2} m");
            assert!(offset < 1.0 && (p-origin).flat().length() > 10., "truck missed the departure lane");
        }
        let saved = guns_app::wheels::save::DriveSave::read(drive.snapshot().write().as_bytes());
        let resumed = Wheels::free_drive(&terrain, Some(&saved));
        let error = (resumed.car.pos - drive.car.pos).flat().length();
        assert!(error < 0.01, "resume moved the truck by {error} m");
        println!("truck travelled {:.2} m from start, resume error {:.3} m", (drive.car.pos-origin).flat().length(),error);
    }
}

fn draw(stage: &mut Stage, map: &Map, views: &[&View], dir: &str) {
    let frame = if *map == maps::PACIFIC { Frame::default() } else { with_parked(stage, map) };
    for view in views {
        let start = std::time::Instant::now();
        stage.land().season = view.season(map);
        let weather = if *map == maps::PACIFIC {
            Weather { visibility: 420e3, cumulus: 0.0, cirrus: 0.0, ..view.time.weather() }
        } else { view.time.weather() };
        stage.clouds(&weather);
        let camera = view.camera(stage);
        if *map == maps::PACIFIC {
            stage.life().show(&Default::default());
            if view.name.starts_with("pacific-field") {
                let ground = stage.land().ground().unwrap().clone();
                let drive = guns_app::wheels::Wheels::odyssey_drive(&ground).unwrap();
                stage.life().show_also(drive.corridor_bodies(camera.eye, &ground), []);
                stage.life().show_also(drive.bodies(), []);
            }
        }
        // The clouds settle over a few frames.
        let settle = std::env::var("GUNS_SETTLE").ok().and_then(|n| n.parse().ok()).unwrap_or(12);
        // The eye opens slowly after a bright view.
        let settle = if view.time == Time::Dusk && settle != 0 { settle.max(120) } else { settle };
        (0..settle).for_each(|_| stage.draw(&scene(view, camera, &frame)));
        let picture = stage.picture(&scene(view, camera, &frame));
        let path = format!("{dir}/{}.png", view.name);
        picture.save(&path);
        let (triangles, calls) = stage.land().geometry();
        println!("{}: {triangles} land triangles in {calls} draws, {} building instances", view.name, stage.land().building_instances());
        println!("{path} in {:.1} s", start.elapsed().as_secs_f64());
    }
}

/// The places on the coast that `guns land pacific-time` times: open desert first, to set the others against.
const TIMED: &[&str] = &["basin", "arm", "hatcher", "passage", "vancouver", "volcano", "redwood", "strait",
    "vancouver-street", "francisco-street", "vegas-street"];

/// Time of a frame in level flight: the whole of it, and the processor's share in choosing what of
/// the land to draw, on average and at worst. The worst matters as much, because one slow frame is
/// seen as a hitch.
fn cost(stage: &mut Stage, map: &Map, views: &[&View]) {
    let timed = std::env::var("GUNS_TIMED").ok().and_then(|n| n.parse().ok()).unwrap_or(300usize);
    // The coast is for driving, and the other two maps are timed from the air.
    let (frame, speed) = if *map == maps::PACIFIC { (Frame::default(), 30.0) } else { (with_parked(stage, map), 230.0) };
    println!("{:24} {:>8} {:>12} {:>8} {:>16}", "", "frame ms", "choosing ms", "at worst", "roads, buildings");
    for view in views {
        stage.land().season = view.season(map);
        stage.clouds(&view.time.weather());
        let mut camera = view.camera(stage);
        let step = camera.att.forward().flat() * (speed / 60.0);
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

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_bridge_resume_and_join() {
    use guns_app::{land::Terrain, wheels::{Wheels, save::DriveSave}};
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;
    let [world, roads, towns] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&world).unwrap()).unwrap());
    let roads = Arc::new(Roads::read(&roads).unwrap());
    let land = Terrain::new(ground.clone(), Some(Arc::new(Towns::read(&towns).unwrap())))
        .with_roads(Some(roads.clone()));
    let mut crossings = 0;
    for (i, way) in roads.ways.iter().enumerate().filter(|(_,w)| w.bridge && w.length > 900.) {
        let mid = way.length * 0.5;
        let ([x,z], heading) = roads.along(i, mid);
        let deck = roads.deck(i, mid, &ground);
        let below = ground.height(x,z);
        assert!(deck > below + 5.);
        let mut driver = Wheels::free_drive(&land,None);
        driver.stand([x,z],heading,&land);
        let low = driver.snapshot().write();
        let load = |text: &str| Wheels::free_drive(&land,Some(&DriveSave::read(text.as_bytes())));
        assert!(load(&low).car.pos.y < deck - 2., "underpass must remain below");
        driver.car.pos.y += deck - driver.car.floor().y;
        let mut resumed = load(&driver.snapshot().write());
        resumed.add_second_player(&land);
        let cars = resumed.positions();
        println!("bridge {i}: ground {below}, deck {deck}, cars {cars:?}");
        assert_eq!(cars.len(),2);
        for tick in 0..240 {
            resumed.tick(&land,None,&[]);
            if tick % 30 == 0 || tick == 239 {
                for car in resumed.positions() {
                    assert!((car.y-deck).abs() < 3., "fell through bridge {i} at tick {tick}: expected {deck}, got {}",car.y);
                }
            }
        }
        crossings += 1;
    }
    assert_eq!(crossings,2);
}

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_bridge_rails_hold_a_car() {
    use guns_app::{land::Terrain, wheels::Wheels};
    use guns_core::{Device, DeviceInput};
    use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
    use std::sync::Arc;
    let [world, roads, towns] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&world).unwrap()).unwrap());
    let roads = Arc::new(Roads::read(&roads).unwrap());
    let land = Terrain::new(ground.clone(), Some(Arc::new(Towns::read(&towns).unwrap()))).with_roads(Some(roads.clone()));
    let (mut tried, mut touched) = (0, 0);
    for (i, way) in roads.ways.iter().enumerate().filter(|(_, w)| w.bridge && w.length > 60.) {
        let mid = way.length * 0.5;
        let ([x,z], heading) = roads.along(i, mid);
        let deck = roads.deck(i, mid, &ground);
        if deck < ground.height(x,z) + 3. { continue; }
        // At a slant into each rail, with the foot down, and then full lock along it.
        for slant in [-35f64, -12., 12., 35.] {
            let mut car = Wheels::free_drive(&land,None);
            car.stand([x,z], heading + slant.to_radians(), &land);
            car.car.pos.y += deck - car.car.floor().y;
            let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
            car.read(&DeviceInput { triggers: [0.,1.], left: [slant.signum() as f32 * 0.5,0.], ..pad }, &land);
            let mut m = mid;
            for tick in 0..360 {
                car.tick(&land,None,&[]);
                let p = car.car.pos;
                let ([a,b], h) = roads.along(i, m);
                m += (p.x-a)*h.sin() + (p.z-b)*h.cos();
                if !(6.0..way.length-6.0).contains(&m) { break; }
                let ([a,b], h) = roads.along(i, m);
                let off = (p.x-a)*h.cos() - (p.z-b)*h.sin();
                touched += u32::from(off.abs() > way.width*0.5 - 1.6);
                assert!(off.abs() < way.width*0.5 + 0.4, "bridge {i} at {slant} degrees: {off:.2} m off the middle after {tick} ticks");
                assert!(p.y > roads.deck(i, m, &ground) - 1., "fell from bridge {i}");
            }
            tried += 1;
        }
    }
    println!("{tried} runs, {touched} ticks against a rail");
    assert!(tried >= 28 && touched > 200);
}

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_station_lanes_are_open_and_the_islands_are_solid() {
    use guns_app::{Terrain,wheels::under::Near};
    use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::{Build,Towns}};
    use std::sync::Arc;
    let [world, roads, towns] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&world).unwrap()).unwrap());
    let roads = Arc::new(Roads::read(&roads).unwrap());
    let towns = Arc::new(Towns::read(&towns).unwrap());
    let land = Terrain::new(ground.clone(),Some(towns.clone())).with_roads(Some(roads));
    let mut near = Near::default();
    let mut shops = 0;
    for shop in towns.buildings.iter().filter(|b| b.build == Build::Shed && b.length == 12.) {
        shops += 1;
        let [x,z] = shop.at.map(f64::from);
        let point = |x,z| v3(x,ground.height(x,z)+1.,z);
        near.look(point(x,z),&land);
        let mut pieces = 0;
        for b in towns.near([x,z],20.).filter(|b| b.build == Build::Shed) {
            let [u,v] = b.at.map(f64::from);
            assert!(near.solids.iter().any(|solid| solid.holds(point(u,v)).is_some()));
            pieces += 1;
        }
        assert_eq!(pieces,5);
        let (s,c) = f64::from(shop.heading).sin_cos();
        let hand = if near.road([x-c*8.,z+s*8.]).is_some() {1.} else {-1.};
        for lane in [8.,20.] {
            for along in -9..=9 {
                for across in [-1.,0.,1.] {
                    let d = hand*(lane+across);
                    let u = x+s*f64::from(along)-c*d;
                    let v = z+c*f64::from(along)+s*d;
                    assert!(near.road([u,v]).is_some(), "{u} {v}");
                    assert!(near.solids.iter().all(|solid| solid.holds(point(u,v)).is_none()));
                }
            }
        }
    }
    assert_eq!(shops,6);
}

#[test]
#[ignore = "requires the local coast study from tools/world/coast/pack.py"]
fn pacific_parallel_parking_matches_the_bays_and_solids() {
    use guns_app::{Terrain,wheels::{Wheels,under::Near}};
    use guns_render::{guns_life::Shape,guns_world::{Ground,Pack,roads::{Roads,Kind},towns::Towns}};
    use std::sync::Arc;
    let [world, roads, towns] = study_files(&assets().join("../target/coast/pack")).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&world).unwrap()).unwrap());
    let roads = Arc::new(Roads::read(&roads).unwrap());
    let land = Terrain::new(ground,Some(Arc::new(Towns::read(&towns).unwrap()))).with_roads(Some(roads.clone()));
    let mut drive = Wheels::free_drive(&land,None);
    let eye = v3(51733.5,914.,-24031.75);
    let parked = |w: &Wheels| w.corridor_bodies(eye,&land).into_iter()
        .filter(|b| matches!(b.shape,Shape::Car|Shape::Pickup)).collect::<Vec<_>>();
    let cars = parked(&drive);
    drive.add_second_player(&land);
    let joined = parked(&drive);
    assert_eq!(cars.len(),joined.len());
    assert!(cars.iter().any(|b| b.shape == Shape::Car));
    assert!(cars.iter().any(|b| b.shape == Shape::Pickup));
    let mut near = Near::default();
    for (b,other) in cars.iter().zip(joined) {
        assert_eq!((b.at,b.tint,b.shape),(other.at,other.tint,other.shape));
        let forward = b.turn.forward();
        let (offset,base) = if b.shape == Shape::Pickup { (1.65,3.6) } else { (1.30,2.70) };
        let p = b.at + forward*offset;
        near.look(p,&land);
        let bounds = near.solids.iter().filter(|s| s.holds(p).is_some()).collect::<Vec<_>>();
        assert_eq!(bounds.len(),1,"{b:?}");
        let car = bounds[0];
        assert_eq!(car.who,2);
        for axle in [b.at,b.at+forward*base] {
            let road = near.footing([axle.x,axle.z],axle.y,&land,None);
            assert!((road.height-axle.y).abs()<0.035,"{b:?}");
        }
        let ways = roads.near(car.at,10.);
        assert_eq!(ways.len(),1);
        let way = &roads.ways[ways[0]];
        assert_eq!(way.kind,Kind::Street);
        let distance = roads.away(ways[0],car.at);
        assert!(distance-car.half[0] > way.lane_spacing()+1.);
        assert!(distance+car.half[0] < way.width*0.5-1.30);
    }
    println!("{} parked cars checked",cars.len());
}
