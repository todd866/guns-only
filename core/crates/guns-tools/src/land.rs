//! Named pictures of the land, so that anyone can draw the same one again.
//!
//! `guns land NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws every scene whose name contains NAME, or
//! all of them. `guns land cost -` times each scene, which means something only on a graphics card.

use std::path::{Path, PathBuf};

use guns_core::{Frame, Quat, V3, units::deg, v3};
use guns_render::land::{LandFiles, Season, VILLAGE};
use guns_render::{Camera, Light, Quality, Scene, Seat, TimeOfDay};

use crate::offscreen::Stage;

#[derive(Clone, Copy, PartialEq)]
enum Time {
    /// Long low evening light: the default.
    Gold,
    /// Just after sunrise, with mist in the valleys.
    Dawn,
    Noon,
}

impl Time {
    /// Real for 48.55 N in the second week of October.
    fn light(self) -> Light {
        let (heading, height) = match self {
            Time::Gold => (245.0, 12.0),
            Time::Dawn => (111.6, 9.5),
            Time::Noon => (199.0, 33.0),
        };
        Light { sun: V3::from_heading(deg(heading), deg(height)) }
    }

    fn sky(self) -> TimeOfDay {
        match self {
            Time::Gold => TimeOfDay::Evening,
            Time::Dawn => TimeOfDay::Morning,
            Time::Noon => TimeOfDay::Noon,
        }
    }

    fn season(self, lamps: f32) -> Season {
        Season { mist: if self == Time::Dawn { 0.02 } else { 0.0 }, lamps, ..Season::default() }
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
const VIEWS: &[View] = &[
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

impl View {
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
    Scene { seat: Seat::Outside, frame, camera, light: view.time.light(), weather: view.time.sky().weather(1), time: 100.0, exposure: 1.0 }
}

/// core/assets, where this program was built.
pub fn assets() -> PathBuf {
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into()
}

pub fn load_land(stage: &mut Stage, assets: &Path) {
    let read = |file: &str| std::fs::read(assets.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    let start = std::time::Instant::now();
    stage.load_land(&LandFiles { world: &read("world/world.gwp"), scenery: &read("scenery/scenery.gws"), sun: Time::Gold.light().sun }).unwrap_or_else(|e| panic!("{e}"));
    println!("land loaded in {:.1} s on {}", start.elapsed().as_secs_f64(), stage.device_name());
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1] [scale]\nscenes: all, cost, or any part of these names");
        VIEWS.iter().for_each(|v| eprintln!("  {}", v.name));
        std::process::exit(2);
    };
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let detail = rest.get(1).map_or(1, |d| d.parse().unwrap());
    let mut stage = Stage::open(size, Quality { scale: rest.get(2).map_or(1.0, |s| s.parse().unwrap()), detail, ..Quality::MAC });
    load_land(&mut stage, &assets());
    if name == "cost" {
        return cost(&mut stage);
    }
    let frame = Frame::default();
    for view in VIEWS.iter().filter(|v| name == "all" || v.name.contains(name.as_str())) {
        let start = std::time::Instant::now();
        stage.land().season = view.time.season(view.lamps);
        stage.clouds(&view.time.sky().weather(1));
        let camera = view.camera(&mut stage);
        // The clouds settle over a few frames.
        (0..12).for_each(|_| stage.draw(&scene(view, camera, &frame)));
        let picture = stage.picture(&scene(view, camera, &frame));
        let path = format!("{dir}/{}.png", view.name);
        picture.save(&path);
        println!("{path} in {:.1} s", start.elapsed().as_secs_f64());
    }
}

/// Time of a frame in level flight: the whole of it, and the processor's share in choosing what of
/// the land to draw, on average and at worst. The worst matters as much, because one slow frame is
/// seen as a hitch.
fn cost(stage: &mut Stage) {
    const TIMED: usize = 300;
    let frame = Frame::default();
    println!("{:24} {:>8} {:>12} {:>8}", "", "frame ms", "choosing ms", "at worst");
    for view in VIEWS {
        stage.land().season = view.time.season(view.lamps);
        stage.clouds(&view.time.sky().weather(1));
        let mut camera = view.camera(stage);
        let step = camera.att.forward().flat() * (230.0 / 60.0);
        (0..30).for_each(|_| stage.draw(&scene(view, camera, &frame)));
        let (mut whole, mut choosing) = (0.0, Vec::with_capacity(TIMED));
        for _ in 0..TIMED {
            camera.eye += step;
            choosing.push(stage.choose_land(&scene(view, camera, &frame)));
            let start = std::time::Instant::now();
            stage.draw(&scene(view, camera, &frame));
            whole += start.elapsed().as_secs_f64() * 1e3;
        }
        let (mean, worst) = (choosing.iter().sum::<f64>() / TIMED as f64, choosing.iter().copied().fold(0.0, f64::max));
        println!("{:24} {:8.2} {mean:12.2} {worst:8.2}", view.name, whole / TIMED as f64);
    }
    println!("on {}", stage.device_name());
}
