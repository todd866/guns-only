//! The trainer.
//!
//! `guns trainer NAME DIRECTORY [WIDTHxHEIGHT] [detail]` draws one of the named pictures, or `all`. Models come from
//! core/assets, or from the folder that the variable TRAINER_MODELS names.
//!
//! `guns trainer app DIRECTORY [WIDTHxHEIGHT] [detail]` draws it in the game: each flight on its page, from both seats, and
//! `guns trainer time [ASSETS] [SETTING]` says what it costs beside the jet.

use crate::helo::{SETTINGS, report};
use crate::jets::{load_aircraft, models, read};
use crate::offscreen::Stage;
use crate::land::assets;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Craft, CraftAssets, Go};
use guns_core::frame::{Dials, Surfaces};
use guns_core::units::{FT, KT, deg};
use guns_core::{Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, button, key, v3};
use guns_render::jets::CockpitFiles;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use std::path::{Path, PathBuf};

const STUDIO: [&str; 22] =
    ["quarter", "side", "behind", "above", "below", "nose", "landing", "pair", "burners", "seat", "seat-down", "seat-left", "seat-back", "seat-turn", "seat-card", "seat-card-turn", "seat-instructor", "seat-instructor-turn",
     "seat-level", "seat-climb", "seat-descent", "seat-bank"];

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

/// Seconds into a flight at which to keep a picture.
const TRIPS: [(Go, &str, &[f64]); 7] = [
    (Go::SchoolAbout, "about", &[4.0]),
    (Go::SchoolOff, "off", &[3.0, 21.0, 32.0]),
    (Go::SchoolOverhead, "overhead", &[6.0, 40.0]),
    (Go::SchoolStraightIn, "straight-in", &[4.0, 30.0, 47.0]),
    (Go::SchoolFollow, "follow", &[5.0, 60.0]),
    (Go::Loop, "loop", &[15.0, 25.0, 31.0, 40.0, 50.0, 62.0, 70.0]),
    (Go::Closed, "closed", &[3.0, 38.0, 52.0, 63.0, 72.0, 78.0, 100.0, 143.0, 163.0, 600.0]),
];

fn app(args: &[String]) {
    // After the names: what is in his hands, whether he has help (`easy`), what he does wrong, and when to look.
    let device = match args.get(4).map(String::as_str) {
        Some("touch") => Device::Touch,
        Some("remote") => Device::Remote,
        Some("keyboard") => Device::Keyboard,
        _ => Device::Pad,
    };
    let easy = args.get(5).is_some_and(|w| w == "easy") || device == Device::Remote;
    let saved = format!("view cockpit\nbegun yes\nflying {}\nmet speed height ring compass power ground load runway ladder", if easy { "easy" } else { "stick" });
    let (mut stage, mut app, size, folder) = crate::fly::begin(args, false, saved.as_bytes());
    crate::phone(&mut app, device, size);
    let files = CraftAssets::read(Craft::Swift, &assets()).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let mut time = 0.0;
    for (go, name, when) in TRIPS.into_iter().filter(|(_, name, _)| args.get(3).is_none_or(|only| only.split(',').any(|o| o == *name))) {
        app.fly_to(go, &none);
        if app.wants().is_some() {
            stage.bring(&mut app, &files);
        }
        let mut student = Player::new(device, Skill::Expert);
        student.easy = easy;
        student.wrong = ["tight", "late", "around"].into_iter().find(|w| args.get(6).is_some_and(|a| a == w)).unwrap_or("");
        let when = args.get(7).map_or(when.to_vec(), |w| w.split(',').map(|t| t.parse().expect("seconds")).collect());
        // Optional "lock" in the mistake slot. Keep the pilot's inputs uninterrupted.
        let runway = go == Go::Closed && args.get(6).is_some_and(|s| s == "lock");
        let mut engaged = false;
        let (began, mut left) = (time, when.iter().peekable());
        while let Some(at) = left.peek() {
            time += 1.0 / 60.0;
            let mut input = match go {
                Go::Loop | Go::Closed => student.input(&app, 1.0 / 60.0),
                // A thumb that has asked to go, or asks for nothing.
                Go::SchoolAbout => none,
                _ => DeviceInput { device: Device::Remote as u32, pressed: if go == Go::SchoolOff && (1.0..1.02).contains(&(time - began)) { button::CLICK } else { 0 }, ..Default::default() },
            };
            if runway && !engaged && app.frame().approach.leg == guns_core::frame::Leg::Break {
                input.keys |= key::SHIFT | key::T;
                input.keys_pressed |= key::T;
                engaged = true;
            }
            app.advance(time, &input);
            stage.cut(&mut app);
            // Whatever is asked for after the end is the end.
            let over = go == Go::Closed && app.run().is_some_and(|r| r.stage == guns_app::mission::Stage::Done && r.age > 1.0);
            let short = if over { (began + **at - time).min(0.0) } else { began + **at - time };
            if short < 0.17 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            if short <= 0.0 && runway {
                println!("{at:.0}s {:?} lock {}", app.frame().approach.leg, app.padlocked());
                crate::fly::keep(&mut stage, &app, size, format!("{folder}/runway-{at:.0}.png"));
                left.next();
            } else if short <= 0.0 {
                let look = |app: &mut App, stage: &mut Stage, seat: &str, time: &mut f64| {
                    crate::fly::keep(stage, app, size, format!("{folder}/app-{name}-{at:.0}-{seat}.png"));
                    let turn = DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::C, keys: key::C, ..Default::default() };
                    *time += 1.0 / 60.0;
                    app.advance(*time, &turn);
                    for _ in 0..8 {
                        *time += 1.0 / 60.0;
                        app.advance(*time, &input);
                        stage.cut(app);
                        stage.show_life(app);
                        stage.draw(&app.scene());
                    }
                };
                look(&mut app, &mut stage, "seat", &mut time);
                look(&mut app, &mut stage, "chase", &mut time);
                left.next();
            }
        }
    }
}

/// Milliseconds from one finished picture to the next: the trainer against the jet over the same fields, from both seats
/// and behind a leader, which is a second one to draw.
fn time(args: &[String]) {
    let place = args.first().map_or_else(assets, PathBuf::from);
    println!("{:9} {:16} {:>7} {:>7} {:>7} {:>7}", "setting", "flight", "middle", "95th", "99th", "worst");
    for (setting, size, quality) in SETTINGS.into_iter().filter(|s| args.get(1).is_none_or(|w| s.0.contains(w.as_str()))) {
        for (view, saved) in [("seat", "view cockpit"), ("chase", "view chase")] {
            let mut stage = Stage::open(size, quality);
            let saved = format!("{saved}\nbegun yes");
            let files = guns_app::Assets::read_for(&place, saved.as_bytes()).expect("the game's files");
            let ground = stage.load_all(&files).expect("files that load");
            let mut app = App::new(Box::new(ground), saved.as_bytes(), false);
            app.bring_to_life(stage.land());
            let swift = CraftAssets::read(Craft::Swift, &place).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
            let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
            let mut now = 0.0;
            for (go, name) in [(Go::About, "jet"), (Go::SchoolAbout, "trainer"), (Go::Follow, "jet-follows"), (Go::SchoolFollow, "trainer-follows")] {
                app.fly_to(go, &none);
                if app.wants().is_some() {
                    stage.bring(&mut app, &swift);
                }
                stage.clouds(&app.scene().weather);
                let (mut waiting, mut done) = (None, Vec::new());
                for _ in 0..460 {
                    now += 1.0 / 60.0;
                    app.advance(now, &none);
                    stage.cut(&mut app);
                    stage.show_life(&mut app);
                    stage.start(&app.scene());
                    let mark = stage.mark();
                    if let Some(before) = waiting.replace(mark) {
                        stage.wait(before);
                        done.push(std::time::Instant::now());
                    }
                }
                stage.wait_all();
                report(setting, &format!("{name}-{view}"), &done);
            }
        }
    }
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "time") {
        return time(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "app") {
        return app(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "turntable") {
        return turntable(&args[1..]);
    }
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

fn turntable(args: &[String]) {
    let dir = args.first().expect("usage: guns trainer turntable DIR [WIDTHxHEIGHT] [0|1]");
    std::fs::create_dir_all(dir).expect("turntable directory");
    let size = crate::size(args.get(1));
    let quality = Quality { scale: 1.0, ..if args.get(2).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC } };
    let mut stage = Stage::open(size, quality);
    load(&mut stage, &folder());
    let middle = v3(0.0, 1_200.0, 0.0);
    let att = Quat::from_heading_pitch_bank(deg(20.), deg(2.0), deg(-3.0));
    let eye = middle + att.rotate(stage.eye(JetKind::Swift).unwrap());
    let mut make = |yaw: f64, pitch: f64, fov: f64, sun_el: f64| {
        let frame = Frame { player: swift(1, middle, att), ..Default::default() };
        let camera = Camera { eye, att: att * Quat::from_heading_pitch_bank(deg(yaw), deg(pitch), 0.0), fov_y: deg(fov), near: 0.04 };
        let light = Light { sun: V3::from_heading(deg(-55.0), deg(sun_el)) };
        stage.picture(&Scene { camera, seat: Seat::Cockpit, light, weather: Weather::default(), time: 2.0, exposure: 1.0, frame: &frame })
    };
    let mut ring = Vec::new();
    for (k, yaw) in [0., 45., 90., 135., 180., -135., -90., -45.].into_iter().enumerate() {
        let pic = make(yaw, -8.0, 66.0, 32.0);
        pic.save(&format!("{dir}/dir-{k}-{yaw:+.0}.png"));
        ring.push(pic);
    }
    crate::picture::Picture::grid(&ring, 4).save(&format!("{dir}/turntable.png"));
    make(0.0, -7.0, 64.0, 32.0).save(&format!("{dir}/seat.png"));
    make(0.0, -36.0, 64.0, 32.0).save(&format!("{dir}/seat-down.png"));
    make(-52.0, -38.0, 64.0, 32.0).save(&format!("{dir}/seat-left.png"));
    make(-46.0, -56.0, 64.0, 32.0).save(&format!("{dir}/hands-left.png"));
    make(24.0, -56.0, 64.0, 32.0).save(&format!("{dir}/hands-right.png"));
    make(152.0, -14.0, 66.0, 32.0).save(&format!("{dir}/seat-back.png"));
    make(0.0, -34.0, 64.0, 3.0).save(&format!("{dir}/dusk.png"));
    make(0.0, -34.0, 64.0, -14.0).save(&format!("{dir}/night.png"));
    println!("{dir}/turntable.png");
}

fn studio(stage: &mut Stage, name: &str, dir: &str) {
    let middle = v3(0.0, 1_200.0, 0.0);
    let light = Light { sun: V3::from_heading(deg(-60.0), deg(34.0)) };
    let mut frame = Frame::default();
    if name.starts_with("seat") {
        let check = match name {
            "seat-level" => Some((0.,0.)),
            "seat-climb" => Some((20.,0.)),
            "seat-descent" => Some((-10.,0.)),
            "seat-bank" => Some((0.,45.)),
            _ => None,
        };
        let (pitch,bank) = check.unwrap_or(if name.ends_with("-turn") { (4.,-62.) } else { (2.5,-5.) });
        let att = Quat::from_heading_pitch_bank(deg(20.), deg(pitch), deg(bank));
        let mut player = swift(1, middle, att);
        if name.ends_with("-turn") {
            (player.g, player.cas, player.dials.gauge) = (4.2, 410.0 * KT, 0.62);
            player.vel.y = 1_500.0 * FT / 60.0;
        }
        let (side, up) = match name {
            _ if check.is_some() => (0.,-31.5),
            "seat-left" => (-68.0, -12.0),
            "seat-down" => (0.0, -34.0),
            "seat-card" | "seat-card-turn" => (0.0, -50.0),
            "seat-back" => (-150.0, -4.0),
            "seat-instructor" | "seat-instructor-turn" => (180.0, 5.0),
            _ => (0.0, -7.0),
        };
        let camera = Camera { eye: middle + att.rotate(stage.eye(JetKind::Swift).unwrap()), att: att * Quat::from_heading_pitch_bank(deg(side), deg(up), 0.0), fov_y: deg(if check.is_some() { 19. } else if name.starts_with("seat-card") || name.starts_with("seat-instructor") { 15.0 } else { 66.0 }), near: 0.05 };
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
