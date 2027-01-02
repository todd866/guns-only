//! Pictures with no display attached.
//!
//! `guns f16` checks clean subsonic F-16 trim and response to throttle and stabilator inputs.
//! `guns shot OUT.png [WIDTHxHEIGHT]` draws one fixed view.
//! `guns fly FOLDER [WIDTHxHEIGHT] [detail]` flies the demo the apps have, and keeps a picture of each part.
//! `guns projector FOLDER [WIDTHxHEIGHT] [detail]` saves the two cockpit projections for the Blender scene.
//! `guns go FOLDER WHAT [WIDTHxHEIGHT] [detail] [WHEN]` goes from the valley to Alaska and keeps what is there: alaska-off-24, for one.
//! `guns wing FOLDER [WIDTHxHEIGHT] [detail]` catches up a leader and flies on his wing.
//! `guns ramp FOLDER [WIDTHxHEIGHT] [detail]` starts the engines and drives out to the runway.
//! `guns back FOLDER [WIDTHxHEIGHT] [CREW] [DEVICE] [EVERY] [bad]` backs a C-17 up; see back.rs.
//! `guns crowd FOLDER [WIDTHxHEIGHT] [detail]` puts ninety aircraft in the sky and looks at them.
//! `guns eagle-check FOLDER 1024x576 1 keys|ramp|circuit` checks each pilot view against flight state.
//! `guns landing FOLDER [WIDTHxHEIGHT] [detail]` takes off, flies the overhead circuit to a landing, and keeps every leg.
//! `guns bake MODELS OUT` packs textures for the graphics card; see bake.rs.
//! `guns helo NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws the helicopter; see helo.rs.
//! `guns inbox [FOLDER] [QUESTIONS.tsv]` checks the mail of a campaign, and `guns inbox pictures OUT` draws it; see inbox.rs.
//! `guns day FOLDER [WIDTHxHEIGHT] [DEVICE]` goes through the first day from door to door; see day.rs.
//! `guns dials FOLDER [WIDTHxHEIGHT] [FILTER]` draws close-up panel verification sheets for all five cockpits; see dials.rs.
//! `guns front FOLDER [WIDTHxHEIGHT] [DEVICE]` draws where the game opens; see day.rs.
//! `guns traffic NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws other people's aircraft over Alaska; see traffic.rs.
//! `guns pair DIRECTORY [WIDTHxHEIGHT] [detail] [01,05,...]` flies the rejoin for two on one display; see pair.rs.
//! `guns trainer NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws the trainer; see trainer.rs.
//! `guns cub NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws the small aeroplane; see cub.rs.
//! `guns jets SCENE OUT.png [WIDTHxHEIGHT]` draws a named picture of aircraft; see jets.rs.
//! `guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail]` draws named pictures of the land; see land.rs.
//! `guns learn FOLDER [WIDTHxHEIGHT] [DEVICE]` flies the first flight as a learner; see learn.rs.
//! `guns look FOLDER [WIDTHxHEIGHT] [WHAT] [SCREEN]` films where the pilot looks by himself; see look.rs.
//! `guns menu FOLDER [WIDTHxHEIGHT] [DEVICE] [alaska]` draws the page of things to fly; see menu.rs.
//! `guns mission FOLDER [WIDTHxHEIGHT] [device] [skill]` flies a mission as a scripted player; see mission.rs.
//! `guns life SCENE DIRECTORY [WIDTHxHEIGHT] [detail]` draws what lives on the land; see life.rs.
//! `guns metalfx DIRECTORY` checks the scaler on a Mac; see metalfx.rs.
//! `guns time` says how long the whole picture takes on this machine; see timing.rs.
//! `guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws the jet over the land; see world.rs.
//! `guns sky NAME DIR [WIDTHxHEIGHT] [detail]` draws named views of the sky.
//! `guns courses [FILE...]` checks every course that comes with the game on the real map, or those in files; see foot.rs.
#![allow(clippy::disallowed_methods)]

#[cfg(feature = "bake")]
mod bake;
mod back;
mod cars;
mod cub;
mod day;
mod dials;
mod derby_cast;
mod drones;
mod engine;
mod fire;
mod fly;
mod helo;
mod hillfire;
mod home;
mod inbox;
mod pair;
mod jets;
mod land;
mod learn;
mod look;
mod menu;
mod life;
mod metalfx;
mod mission;
mod drive;
mod derby;
mod stages;
mod strip;
mod karting;
mod f16;
mod foot;
mod props;
mod quad;
mod race;
mod raid;
mod raid_cast;
mod tow;
mod nordo;
mod push;
mod offscreen;
mod picture;
mod shade;
mod sky;
mod shootout;
mod space;
mod timing;
mod traffic;
mod trainer;
mod trees;
mod world;

use guns_core::{Frame, Quat, units::deg, v3};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

mod opening;
mod player;
mod out;
mod eagle_check;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("shot") => shot(&args[1..]),
        Some("fly") => fly::fly(&args[1..], false),
        Some("projector") => fly::fly(&args[1..], true),
        Some("go") => fly::go(&args[1..]),
        Some("f16") => f16::run(),
        Some("eagle-check") => eagle_check::run(&args[1..]),
        Some("raptor") => fly::raptor(&args[1..]),
        Some("controls") => fly::controls(&args[1..]),
        Some("dogfight") => fly::dogfight(&args[1..]),
        Some("first-break") => fly::first_break(&args[1..]),
        Some("contact") => fly::contact(&args[1..]),
        Some("landing") => fly::landing(&args[1..]),
        Some("wing") => fly::wing(&args[1..]),
        Some("rejoin") => fly::rejoin(&args[1..]),
        Some("traffic") => traffic::run(&args[1..]),
        Some("nordo") => nordo::run(&args[1..]),
        Some("tow") => tow::run(&args[1..]),
        Some("winter") => drive::winter(&args[1..]),
        Some("opening") => opening::run(&args[1..]),
        Some("player") => player::run(&args[1..]),
        Some("out") => out::run(&args[1..]),
        Some("drive") => drive::run(&args[1..]),
        Some("cars") => cars::run(&args[1..]),
        Some("stages") => stages::run(&args[1..]),
        Some("plough") => stages::plough(&args[1..]),
        Some("sledding") => stages::sledding(&args[1..]),
        Some("rough") => stages::rough(&args[1..]),
        Some("fire") => fire::run(&args[1..]),
        Some("fire-drones") => drones::run(&args[1..]),
        Some("hillfire") => hillfire::run(&args[1..]),
        Some("engine") => engine::run(&args[1..]),
        Some("jumps") => stages::jumps(&args[1..]),
        Some("derby") => derby::run(&args[1..]),
        Some("strip") => strip::run(&args[1..]),
        Some("karting") => karting::run(&args[1..]),
        Some("rally") => drive::rally(&args[1..]),
        Some("foot") => foot::run(&args[1..]),
        Some("props") => props::run(&args[1..]),
        Some("quad") => quad::run(&args[1..]),
        Some("race") => race::run(&args[1..]),
        Some("raid") => raid::run(&args[1..]),
        Some("raid-cast") => raid_cast::run(&args[1..]),
        Some("shootout") => shootout::run(&args[1..]),
        Some("space") => space::run(&args[1..]),
        Some("errands") => foot::errands(&args[1..]),
        Some("courses") => foot::courses(&args[1..]),
        Some("back") => back::run(&args[1..]),
        Some("ramp") => fly::ramp(&args[1..]),
        Some("crowd") => fly::crowd(&args[1..]),
        #[cfg(feature = "bake")]
        Some("bake") => bake::run(&args[1..]),
        Some("jets") => jets::run(&args[1..]),
        Some("day") => day::run(&args[1..]),
        Some("dials") => dials::run(&args[1..]),
        Some("derby-cast") => derby_cast::run(&args[1..]),
        Some("front") => day::front(&args[1..]),
        Some("inbox") => inbox::run(&args[1..]),
        Some("helo") => helo::run(&args[1..]),
        Some("gunship") => helo::gunship(&args[1..]),
        Some("home") => home::run(&args[1..]),
        Some("cub") => cub::run(&args[1..]),
        Some("pair") => pair::run(&args[1..]),
        Some("trainer") => trainer::run(&args[1..]),
        Some("learn") => learn::run(&args[1..]),
        Some("look") => look::run(&args[1..]),
        Some("menu") => menu::run(&args[1..]),
        Some("land") => land::run(&args[1..]),
        Some("life") => life::run(&args[1..]),
        Some("world") => world::run(&args[1..]),
        Some("mission") => mission::run(&args[1..]),
        Some("metalfx") => metalfx::run(&args[1..]),
        Some("time") => timing::run(&args[1..]),
        Some("sky") => sky::run(&args[1..]),
        Some("shade") => shade::run(&args[1..]),
        Some("trees") => trees::run(&args[1..]),
        _ => {
            eprintln!("usage: guns shot OUT.png [WIDTHxHEIGHT]\n       guns fly FOLDER [WIDTHxHEIGHT] [detail]\n       guns projector FOLDER [WIDTHxHEIGHT] [detail]\n       guns landing FOLDER [WIDTHxHEIGHT] [detail]\n       guns helo NAME DIRECTORY [WIDTHxHEIGHT] [detail]\n       guns pair DIRECTORY [WIDTHxHEIGHT] [detail] [01,05,...]\n       guns go FOLDER WHAT [WIDTHxHEIGHT] [detail] [WHEN]\n       guns wing FOLDER [WIDTHxHEIGHT] [detail]\n       guns jets SCENE OUT.png [WIDTHxHEIGHT]\n       guns land SCENE DIRECTORY [WIDTHxHEIGHT] [detail]\n       guns time [--seconds N] [--view NAME] [--setting PART] [--metalfx]\n       guns metalfx DIRECTORY\n       guns sky NAME DIRECTORY [WIDTHxHEIGHT] [detail]\n       guns world NAME DIRECTORY [WIDTHxHEIGHT] [detail]");
            std::process::exit(2);
        }
    }
}

/// A size such as 1280x720, or that of a television when none is given.
fn size(arg: Option<&String>) -> (u32, u32) {
    arg.and_then(|s| s.split_once('x')).map_or((1920, 1080), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()))
}

/// A phone held either way, for a game that is played on glass: 390 points across, with a notch.
fn phone(app: &mut guns_app::App, device: guns_core::Device, (w, h): (u32, u32)) {
    if device == guns_core::Device::Touch {
        let points = |of: u32| 390.0 * of as f32 / w.min(h) as f32;
        let edges = if w > h { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 47.0, 0.0, 34.0] };
        app.set_glass(Some(guns_app::Glass { tall: points(h), edges }));
        app.set_shape((w, h));
    }
}

fn shot(args: &[String]) {
    let out = args.first().expect("a file to write");
    let size = size(args.get(1));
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
