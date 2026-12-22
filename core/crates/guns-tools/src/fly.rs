//! The apps' own demo, flown without a display and faster or slower than life.

use crate::offscreen::{Stage, save_png};
use guns_app::{App, Plain};
use guns_core::DeviceInput;
use guns_core::units::{to_deg, to_kt};
use guns_render::Quality;

/// Seconds into the demo, and what is on the screen then.
const PICTURES: [(f64, &str); 9] = [
    (2.0, "1-title"),
    (4.0, "2-cockpit"),
    (7.6, "3-rolling"),
    (10.0, "4-turning"),
    (12.5, "5-chase"),
    (16.0, "6-corrected"),
    (20.0, "7-paused"),
    (23.0, "8-remote"),
    (27.5, "9-remote-turn"),
];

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
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let mut app = App::new(Box::new(Plain), b"timing on", true);
    app.set_machine(&stage.device_name());
    let mut left = PICTURES.iter().peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        if t >= *at {
            save_png(&format!("{folder}/{name}.png"), size, &stage.picture(&app.scene(), &app.overlay(size)));
            let jet = &app.frame().player;
            println!("{name}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
            left.next();
        }
    }
}
