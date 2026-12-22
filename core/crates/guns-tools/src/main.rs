//! `guns shot OUT.png [WIDTHxHEIGHT]`: draw one picture with no display attached.
//! `guns bake MODELS OUT`: pack textures for the graphics card; see bake.rs.
//! `guns jets SCENE OUT.png [WIDTHxHEIGHT]`: draw a named picture of aircraft; see jets.rs.
//! `guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail]`: draw named pictures of the land; see land.rs.
//! `guns metalfx DIRECTORY`: check the scaler on a Mac; see metalfx.rs.
//! `guns time`: how long the whole picture takes on this machine; see timing.rs.
//! `guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail]`: draw the jet over the land; see world.rs.
//! `guns sky NAME DIR [WIDTHxHEIGHT] [detail]`: draw named views of the sky.
#![allow(clippy::disallowed_methods)]

#[cfg(feature = "bake")]
mod bake;
mod jets;
mod land;
mod metalfx;
mod offscreen;
mod picture;
mod sky;
mod timing;
mod world;

use guns_core::{Frame, Quat, units::deg, v3};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("shot") => shot(&args[1..]),
        #[cfg(feature = "bake")]
        Some("bake") => bake::run(&args[1..]),
        Some("jets") => jets::run(&args[1..]),
        Some("land") => land::run(&args[1..]),
        Some("world") => world::run(&args[1..]),
        Some("metalfx") => metalfx::run(&args[1..]),
        Some("time") => timing::run(&args[1..]),
        Some("sky") => sky::run(&args[1..]),
        _ => {
            eprintln!("usage: guns shot OUT.png [WIDTHxHEIGHT]\n       guns jets SCENE OUT.png [WIDTHxHEIGHT]\n       guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail]\n       guns time [--seconds N] [--view NAME] [--setting PART] [--metalfx]\n       guns metalfx DIRECTORY\n       guns sky NAME DIRECTORY [WIDTHxHEIGHT] [detail]\n       guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail]");
            std::process::exit(2);
        }
    }
}

fn shot(args: &[String]) {
    let out = args.first().expect("a file to write");
    let size = args.get(1).and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let mut stage = offscreen::Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    stage.clouds(&Weather::default());
    let frame = Frame::default();
    let scene = Scene {
        seat: Seat::Outside,
        frame: &frame,
        camera: Camera { eye: v3(0.0, 3000.0, 0.0), att: Quat::from_heading_pitch_bank(0.6, deg(-6.0), deg(25.0)), fov_y: deg(60.0), near: 0.1 },
        light: Light { sun: guns_core::V3::from_heading(deg(70.0), deg(14.0)) },
        weather: Weather::default(),
        time: 0.0,
        exposure: 1.0,
    };
    let t = std::time::Instant::now();
    let picture = stage.picture(&scene);
    println!("{} on {} in {:.0} ms", out, stage.device_name(), t.elapsed().as_secs_f64() * 1e3);
    picture.save(out);
}
