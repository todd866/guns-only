//! The apps' own demo and a landing, flown without a display and faster or slower than life.

use crate::offscreen::Stage;
use guns_app::{App, Assets};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

/// Seconds into the demo, and what is on the screen then.
const PICTURES: [(f64, &str); 7] = [
    (1.0, "1-cockpit"),
    (6.0, "2-turning"),
    (10.5, "3-chase"),
    (15.0, "4-corrected"),
    (18.0, "5-paused"),
    (22.0, "6-remote"),
    (26.0, "7-remote-turn"),
];

/// Exposure, clouds and eyesight carry over from one frame to the next, so a picture needs a few before it.
const LEAD: f64 = 12.0 / 60.0;

struct Print;
impl log::Log for Print {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("{}", r.args());
        }
    }
    fn flush(&self) {}
}

/// The game's files, loaded, and somewhere to draw. `args` are a folder to write, a size and the detail.
fn begin(args: &[String], demo: bool) -> (Stage, App, (u32, u32), &str) {
    log::set_logger(&Print).expect("the only logger");
    log::set_max_level(log::LevelFilter::Info);
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let mut stage = Stage::open(size, if args.get(2).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV });
    let started = std::time::Instant::now();
    let folder_of_files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    let assets = Assets::read(folder_of_files.as_ref()).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    println!("loaded in {:.1} s on {}", started.elapsed().as_secs_f64(), stage.device_name());
    let mut app = App::new(Box::new(ground), b"", demo);
    stage.clouds(&app.scene().weather);
    app.set_machine(&stage.device_name());
    (stage, app, size, folder)
}

fn keep(stage: &mut Stage, app: &App, size: (u32, u32), file: String) {
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&file);
    let jet = &app.frame().player;
    println!("{file}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
}

pub fn fly(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, true);
    let mut left = PICTURES.iter().peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        if t < *at && t >= *at - LEAD {
            stage.draw(&app.scene());
        } else if t >= *at {
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            left.next();
        }
    }
}

/// Landing practice with a remote and one pull, from the cockpit and then from behind.
pub fn landing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false);
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, input: DeviceInput| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        }
    };
    let press = |b: u32| DeviceInput { pressed: b, buttons: b, ..Default::default() };
    let rest = DeviceInput::default();
    frames(&mut app, 5, rest);
    for b in [button::MENU, button::DOWN, button::DOWN, button::CLICK] {
        frames(&mut app, 1, press(b));
        frames(&mut app, 20, rest);
    }
    for view in ["cockpit", "chase"] {
        // Metres from the middle of the jet to the place to touch down, then what comes after it.
        for (name, distance) in [("1-far", 3_600.0), ("2-near", 1_000.0), ("3-flare", 60.0)] {
            while app.frame().approach.distance > distance {
                let thumb = pull(&app);
                frames(&mut app, 1, thumb);
            }
            shoot(&mut stage, &mut app, size, format!("{folder}/{view}-{name}.png"), &mut frames);
        }
        while !app.frame().player.on_ground {
            let thumb = pull(&app);
            frames(&mut app, 1, thumb);
        }
        shoot(&mut stage, &mut app, size, format!("{folder}/{view}-4-down.png"), &mut frames);
        while app.frame().approach.grade.is_none() {
            frames(&mut app, 1, rest);
        }
        shoot(&mut stage, &mut app, size, format!("{folder}/{view}-5-graded.png"), &mut frames);
        frames(&mut app, 1, press(button::CLICK));
        frames(&mut app, 1, press(button::PLAY_PAUSE));
    }
}

/// A thumb slid down the pad once the nose has to come up.
fn pull(app: &App) -> DeviceInput {
    let y = if app.frame().approach.flare { -0.7 } else { 0.0 };
    DeviceInput { touching: 1, touch: [0.0, y], ..Default::default() }
}

fn shoot(stage: &mut Stage, app: &mut App, size: (u32, u32), file: String, frames: &mut impl FnMut(&mut App, u32, DeviceInput)) {
    for _ in 0..(LEAD * 60.0) as u32 {
        let thumb = pull(app);
        frames(app, 1, thumb);
        stage.draw(&app.scene());
    }
    keep(stage, app, size, file);
}
