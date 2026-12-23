//! `guns cub NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]` draws the small aeroplane by itself against the sky.

use crate::offscreen::Stage;
use guns_app::{Craft, CraftAssets};
use guns_core::frame::{Dials, Rotors, Surfaces};
use guns_core::units::deg;
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

const STUDIO: [&str; 10] = ["three-quarter", "side", "behind", "above", "below", "nose", "door", "seat", "seat-left", "seat-right"];

fn cub(att: Quat) -> JetFrame {
    JetFrame {
        id: JetId(1),
        kind: JetKind::Cub,
        livery: Livery::School,
        pos: v3(0.0, 1_200.0, 0.0),
        vel: att.forward() * 27.0,
        att,
        tas: 27.0,
        cas: 27.0,
        agl: 1_000.0,
        surfaces: Surfaces { flaperon: [0.4; 2], rotors: Rotors { spin: [220.0, 0.0], turn: [0.7, 0.0], ..Default::default() }, ..Default::default() },
        dials: Dials { rpm: [0.78, 0.0], levers: [0.6, 0.0], flaps: 0.4, stick: [0.05, 0.1], ..Default::default() },
        ..Default::default()
    }
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns cub NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]\npictures: {} or all", STUDIO.join(", "));
        std::process::exit(2);
    };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC } };
    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    CraftAssets::read(Craft::Cub, folder).and_then(CraftAssets::prepared).and_then(|f| stage.fit_out(&f)).unwrap_or_else(|e| panic!("{e}"));
    for name in STUDIO.iter().filter(|n| name == "all" || name.split(',').any(|m| m == **n)) {
        studio(&mut stage, name, dir);
        println!("{dir}/{name}.png");
    }
}

fn studio(stage: &mut Stage, name: &str, dir: &str) {
    let light = Light { sun: V3::from_heading(deg(-60.0), deg(34.0)) };
    let mut frame = Frame { player: cub(Quat::from_heading_pitch_bank(0.0, deg(4.0), deg(-4.0))), ..Default::default() };
    if name == "door" || name == "seat-right" {
        frame.player.surfaces.rotors.doors[1] = 1.0;
    }
    let p = frame.player;
    let camera = if name.starts_with("seat") {
        let (side, down) = match name {
            "seat-left" => (-74.0, -18.0),
            "seat-right" => (72.0, -30.0),
            _ => (0.0, -8.0),
        };
        Camera { eye: p.pos + p.att.rotate(stage.eye(JetKind::Cub).unwrap()), att: p.att * Quat::from_heading_pitch_bank(deg(side), deg(down), 0.0), fov_y: deg(66.0), near: 0.05 }
    } else {
        let (from, to, fov) = match name {
            "side" => (v3(-13.0, 0.6, -1.0), v3(0.0, 0.1, -1.2), 34.0),
            "behind" => (v3(-5.5, 2.6, -12.5), v3(0.0, 0.1, -0.5), 44.0),
            "above" => (v3(-3.0, 13.0, -2.0), v3(0.0, 0.0, -1.0), 48.0),
            "below" => (v3(-4.0, -7.0, 6.0), v3(0.0, 0.0, -0.4), 60.0),
            "nose" => (v3(2.4, 0.5, 5.6), v3(0.0, -0.1, 0.8), 40.0),
            "door" => (v3(5.5, 0.4, 2.8), v3(0.0, -0.1, 0.0), 36.0),
            _ => (v3(-6.5, 1.6, 8.0), v3(0.0, 0.0, -0.6), 48.0),
        };
        Camera { eye: p.pos + from, att: Quat::look(to - from, if name == "above" { V3::FORWARD } else { V3::UP }), fov_y: deg(fov), near: 0.1 }
    };
    let seat = if name.starts_with("seat") { Seat::Cockpit } else { Seat::Outside };
    stage.picture(&Scene { camera, seat, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame }).save(&format!("{dir}/{name}.png"));
}
