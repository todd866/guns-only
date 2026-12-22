//! The apps' own demo, flown without a display and faster or slower than life.

use crate::offscreen::Stage;
use guns_app::{App, Assets};
use guns_core::DeviceInput;
use guns_core::units::{to_deg, to_kt};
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

pub fn fly(args: &[String]) {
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
    let mut app = App::new(Box::new(ground), b"", true);
    app.bring_to_life(stage.land().country().expect("the land is loaded"));
    stage.clouds(&app.scene().weather);
    app.set_machine(&stage.device_name());
    let mut left = PICTURES.iter().peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        stage.show_life(&mut app);
        if t < *at && t >= *at - LEAD {
            stage.draw(&app.scene());
        } else if t >= *at {
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&format!("{folder}/{name}.png"));
            let jet = &app.frame().player;
            println!("{name}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
            left.next();
        }
    }
}
