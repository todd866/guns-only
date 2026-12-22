//! Pictures with no display attached.
//!
//! `guns shot OUT.png [WIDTHxHEIGHT]` draws one fixed view.
//! `guns fly FOLDER [WIDTHxHEIGHT]` flies the demo the apps have, and keeps a picture of each part.
#![allow(clippy::disallowed_methods)]

mod fly;
mod offscreen;

use guns_core::{Frame, Quat, units::deg, v3};
use guns_render::{Camera, Light, Overlay, Quality, Scene, Seat};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("shot") => shot(&args[1..]),
        Some("fly") => fly::fly(&args[1..]),
        _ => {
            eprintln!("usage: guns shot OUT.png [WIDTHxHEIGHT]\n       guns fly FOLDER [WIDTHxHEIGHT]");
            std::process::exit(2);
        }
    }
}

/// A size such as 1280x720, or that of a television when none is given.
fn size(arg: Option<&String>) -> (u32, u32) {
    arg.and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()))
}

fn shot(args: &[String]) {
    let out = args.first().expect("a file to write");
    let size = size(args.get(1));
    let mut stage = offscreen::Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let frame = Frame::default();
    let scene = Scene {
        seat: Seat::Outside,
        frame: &frame,
        camera: Camera { eye: v3(0.0, 3000.0, 0.0), att: Quat::from_heading_pitch_bank(0.6, deg(-6.0), deg(25.0)), fov_y: deg(60.0), near: 0.1 },
        light: Light { sun: guns_core::V3::from_heading(deg(70.0), deg(14.0)) },
        time: 0.0,
        exposure: 1.0,
    };
    let t = std::time::Instant::now();
    let pixels = stage.picture(&scene, &Overlay::new(size));
    println!("{} on {} in {:.0} ms", out, stage.device_name(), t.elapsed().as_secs_f64() * 1e3);
    offscreen::save_png(out, size, &pixels);
}
