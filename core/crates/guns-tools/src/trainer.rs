//! The trainer.
//!
//! `guns trainer NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws one of the named pictures, or `all`. Models come from
//! core/assets, or from the folder that the variable TRAINER_MODELS names.

use crate::jets::{load_aircraft, models, read};
use crate::offscreen::Stage;
use guns_core::frame::{Dials, Surfaces};
use guns_core::units::{FT, KT, deg};
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::jets::CockpitFiles;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use std::path::{Path, PathBuf};

const STUDIO: [&str; 14] =
    ["quarter", "side", "behind", "above", "below", "nose", "landing", "pair", "burners", "seat", "seat-down", "seat-left", "seat-back", "seat-turn"];

pub fn folder() -> PathBuf {
    std::env::var_os("TRAINER_MODELS").map_or_else(models, PathBuf::from)
}

pub fn load(stage: &mut Stage, dir: &Path) {
    let kind = |name: &str| if dir.join(name).with_extension("webp").exists() { "webp" } else { "png" };
    let file = |file: &str| read(dir, None, "swift", file);
    load_aircraft(stage, JetKind::Swift, "swift", file, &[(Livery::School, format!("swift_color.{}", kind("swift_color")))]).unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let part = |name: String| file(&name).unwrap_or_else(|e| panic!("{e}"));
    let end = kind("swift_cockpit_color");
    let (model, color, detail) = (part("swift_cockpit.glb".into()), part(format!("swift_cockpit_color.{end}")), part(format!("swift_cockpit_detail.{end}")));
    stage.load_cockpit_of(JetKind::Swift, &CockpitFiles { model: &model, color: &color, detail: &detail }).expect("the trainer's cockpit");
}

fn swift(id: u32, pos: V3, att: Quat) -> JetFrame {
    let dials = Dials { gauge: 0.24, rpm: [0.88, 0.88], fuel: 2_600.0, flaps: 0.0, levers: [0.78; 2], stick: [0.0, 0.05], shake: 0.0 };
    JetFrame { id: JetId(id), kind: JetKind::Swift, livery: Livery::School, pos, att, vel: att.forward() * 170.0, cas: 300.0 * KT, tas: 170.0, agl: 900.0, power: 0.7, throttle: 0.7, dials, ..Default::default() }
}

pub fn run(args: &[String]) {
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns trainer NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]\npictures: {} or all", STUDIO.join(", "));
        std::process::exit(2);
    };
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC } };
    let mut stage = Stage::open(size, quality);
    load(&mut stage, &folder());
    for name in STUDIO.iter().filter(|n| name == "all" || name.split(',').any(|m| m == **n)) {
        studio(&mut stage, name, dir);
        println!("{dir}/{name}.png");
    }
}

fn studio(stage: &mut Stage, name: &str, dir: &str) {
    let middle = v3(0.0, 1_200.0, 0.0);
    let light = Light { sun: V3::from_heading(deg(-60.0), deg(34.0)) };
    let mut frame = Frame::default();
    if name.starts_with("seat") {
        let att = if name == "seat-turn" { Quat::from_heading_pitch_bank(deg(20.0), deg(4.0), deg(-62.0)) } else { Quat::from_heading_pitch_bank(deg(20.0), deg(2.5), deg(-5.0)) };
        let mut player = swift(1, middle, att);
        if name == "seat-turn" {
            (player.g, player.cas, player.dials.gauge) = (4.2, 410.0 * KT, 0.62);
            player.vel.y = 1_500.0 * FT / 60.0;
        }
        let (side, up) = match name {
            "seat-left" => (-68.0, -12.0),
            "seat-down" => (0.0, -34.0),
            "seat-back" => (-150.0, -4.0),
            _ => (0.0, -7.0),
        };
        let camera = Camera { eye: middle + att.rotate(stage.eye(JetKind::Swift).unwrap()), att: att * Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0), fov_y: deg(66.0), near: 0.05 };
        frame.player = player;
        return stage.picture(&Scene { camera, seat: Seat::Cockpit, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame }).save(&format!("{dir}/{name}.png"));
    }
    let att = Quat::from_heading_pitch_bank(0.0, deg(3.0), deg(-3.0));
    let (from, to, fov) = match name {
        "side" => (v3(-17.0, 0.8, 0.4), v3(0.0, 0.4, 0.4), 46.0),
        "behind" => (v3(-6.5, 3.2, -14.5), v3(0.0, 0.2, 0.0), 44.0),
        "above" => (v3(-3.0, 17.0, 1.0), v3(0.0, 0.0, 0.6), 48.0),
        "below" => (v3(-5.0, -10.0, 9.0), v3(0.0, 0.0, 0.4), 52.0),
        "nose" => (v3(3.4, 1.4, 8.6), v3(0.0, 0.35, 3.4), 40.0),
        "landing" => (v3(-8.5, 0.4, 11.5), v3(0.0, -0.1, 0.6), 46.0),
        "pair" => (v3(-13.0, 2.6, 10.0), v3(2.5, 0.0, -1.5), 50.0),
        "burners" => (v3(4.6, 1.3, -13.0), v3(0.0, 0.0, -4.0), 44.0),
        _ => (v3(-8.5, 2.6, 12.5), v3(0.0, 0.2, 0.8), 42.0),
    };
    frame.player = swift(1, middle, att);
    match name {
        "landing" => {
            frame.player.surfaces = Surfaces { gear: 1.0, flaperon: [1.0; 2], tail: [-0.3; 2], brake: 1.0, ..Default::default() };
            frame.player.att = Quat::from_heading_pitch_bank(0.0, deg(8.0), 0.0);
        }
        // Fingertip: beside and behind, three feet between the wing tips.
        "pair" => frame.others.push(swift(2, middle + att.rotate(v3(8.6, -1.1, -4.6)), att)),
        "burners" => (frame.player.power, frame.player.burner) = (2.0, 1.0),
        _ => {}
    }
    let camera = Camera { eye: middle + from, att: Quat::look(to - from, V3::UP), fov_y: deg(fov), near: 0.1 };
    let camera = if name == "above" { Camera { att: Quat::look(to - from, V3::FORWARD), ..camera } } else { camera };
    stage.picture(&Scene { camera, seat: Seat::Outside, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame }).save(&format!("{dir}/{name}.png"));
}
