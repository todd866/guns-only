//! `guns cub NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]` draws the small aeroplane by itself against the sky.

use crate::offscreen::Stage;
use guns_app::bush::Stage as Bar;
use guns_app::bush::guest::Guest;
use guns_app::{App, Craft, CraftAssets, Go};
use guns_core::frame::{Dials, Rotors, Surfaces};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, button, key, v3};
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

/// `guns cub bar DIRECTORY [WIDTHxHEIGHT] [detail] [which] [pad, keyboard, remote or phone]`: a gravel bar from the first look to
/// the sheet, through the game, with a picture whenever something is worth one. GUNS_VIEW is cockpit or chase.
fn bar(args: &[String]) {
    let [dir, rest @ ..] = args else { panic!("a folder") };
    let word = |i: usize, usual: &str| rest.get(i).map_or(usual.to_string(), Clone::clone);
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if word(1, "1") == "0" { Quality::TV } else { Quality::MAC } };
    let (which, by) = (word(2, "0").parse().expect("a bar"), word(3, "pad"));
    let device = match by.as_str() {
        "keyboard" => Device::Keyboard,
        "remote" => Device::Remote,
        "phone" => Device::Touch,
        _ => Device::Pad,
    };
    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    let files = guns_app::Assets::read_for(folder, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let view = std::env::var("GUNS_VIEW").unwrap_or("cockpit".into());
    let mut app = App::new(Box::new(ground), format!("begun yes\nover alaska-knik\nview {view}").as_bytes(), false);
    app.bring_to_life(stage.land());
    app.set_shape(size);
    let glass = (by == "phone").then_some(guns_app::Glass { tall: size.1 as f32, edges: if size.0 > size.1 { [47.0, 0.0, 47.0, 21.0] } else { [0.0, 47.0, 0.0, 34.0] } });
    app.set_glass(glass);
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let craft = CraftAssets::read(Craft::Cub, folder).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    app.advance(0.0, &none);
    app.fly_to(Go::Gravel, &none);
    app.wants();
    stage.bring(&mut app, &craft);
    app.begin_bar(which);
    if view == "chase" {
        // Every go begins in the seat. This is the press for outside.
        let press = match device {
            Device::Pad => button::R3,
            Device::Keyboard => 0,
            _ => button::PLAY_PAUSE,
        };
        let keys = if device == Device::Keyboard { key::C } else { 0 };
        app.advance(0.5, &DeviceInput { pressed: press, buttons: press, keys, keys_pressed: keys, ..none });
    }
    stage.clouds(&app.scene().weather);
    let mut guest = Guest::new(device);
    guest.shape = (size.0 as f32 / size.1 as f32 * 1_080.0, glass);
    // Where in each stage, metres past the edge, and a word for the picture.
    let mut wanted = vec![
        (Bar::High, -40.0, "1-high"), (Bar::High, 90.0, "1-high-beside"), (Bar::Middle, 60.0, "2-middle"), (Bar::Low, 40.0, "3-low"), (Bar::Wheel, 60.0, "4-wheel"),
        (Bar::Final, -220.0, "5-final"), (Bar::Final, -40.0, "5-short"), (Bar::Down, 30.0, "6-down"), (Bar::Away, 90.0, "7-away"), (Bar::Away, 160.0, "7-away-up"),
    ];
    let mut cards = vec![(Bar::Decide, "4-card"), (Bar::Over, "8-sheet")];
    for i in 1..60 * 300 {
        let Some(b) = app.bushed() else { panic!("not at the river") };
        let up = app.bar_height();
        let input = guest.input(b, up);
        app.advance(f64::from(i) / 60.0, &input);
        stage.cut(&mut app);
        let b = app.bushed().expect("still there");
        let (at, past, age) = (b.stage, b.place()[0], b.age);
        let mut name = None;
        let near = wanted.iter().any(|w| w.0 == at && (w.1 - 9.0..w.1).contains(&past)) || cards.iter().any(|c| c.0 == at) && age < 1.0;
        if let Some(k) = wanted.iter().position(|w| w.0 == at && past >= w.1) {
            name = Some(wanted.remove(k).2);
        } else if let Some(k) = cards.iter().position(|c| c.0 == at && age > 0.6 || b.stage == Bar::Over && c.0 == Bar::Over) {
            name = Some(cards.remove(k).1);
        }
        if near || name.is_some() {
            stage.show_life(&mut app);
            stage.draw(&app.scene());
        }
        if let Some(name) = name {
            let path = format!("{dir}/{name}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            println!("{path}");
        }
        if cards.is_empty() {
            break;
        }
    }
}

/// `guns cub controls DIRECTORY [WIDTHxHEIGHT] [pad|keyboard|remote]`: the small aeroplane's controls page over the river.
fn controls(args: &[String]) {
    let [dir, rest @ ..] = args else { panic!("a folder") };
    std::fs::create_dir_all(dir).expect("a folder to write in");
    let size = crate::size(rest.first());
    let device = match rest.get(1).map(String::as_str) {
        Some("keyboard") => Device::Keyboard,
        Some("remote") => Device::Remote,
        _ => Device::Pad,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    let files = guns_app::Assets::read_for(folder, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground), b"begun yes\nover alaska-knik\nview cockpit", false);
    app.bring_to_life(stage.land());
    app.set_shape(size);
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let craft = CraftAssets::read(Craft::Cub, folder).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
    app.advance(0.0, &none);
    app.fly_to(Go::Gravel, &none);
    app.wants();
    stage.bring(&mut app, &craft);
    stage.clouds(&app.scene().weather);
    for i in 1..=20 {
        app.advance(f64::from(i) / 60.0, &none);
        stage.cut(&mut app);
        stage.show_life(&mut app);
        stage.draw(&app.scene());
    }
    let open = match device {
        Device::Keyboard => DeviceInput { keys: key::TAB, keys_pressed: key::TAB, ..none },
        _ => DeviceInput { buttons: button::OPTIONS, pressed: button::OPTIONS, ..none },
    };
    app.advance(21.0 / 60.0, &open);
    let path = format!("{dir}/bush-controls.png");
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
    println!("{path}");
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "bar") {
        return bar(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "controls") {
        return controls(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "turntable") {
        return turntable(&args[1..]);
    }
    let [name, dir, rest @ ..] = args else {
        eprintln!("usage: guns cub NAME DIRECTORY [WIDTHxHEIGHT] [detail 0 or 1]\npictures: {} or all, or turntable", STUDIO.join(", "));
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

/// `guns cub turntable DIRECTORY [WIDTHxHEIGHT] [detail]`: 8-direction eye turntable plus detail, dusk and snow views.
fn turntable(args: &[String]) {
    let [dir, rest @ ..] = args else { panic!("a folder") };
    std::fs::create_dir_all(dir).expect("a folder to write in");
    let size = crate::size(rest.first());
    let quality = Quality { scale: 1.0, ..if rest.get(1).is_some_and(|d| d == "0") { Quality::TV } else { Quality::MAC } };
    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"));
    CraftAssets::read(Craft::Cub, folder).and_then(CraftAssets::prepared).and_then(|f| stage.fit_out(&f)).unwrap_or_else(|e| panic!("{e}"));
    let eye = stage.eye(JetKind::Cub).unwrap();
    let day = Light { sun: V3::from_heading(deg(-55.0), deg(34.0)) };
    let dusk = Light { sun: V3::from_heading(deg(-110.0), deg(-1.5)) };
    let snow_w = Weather { visibility: 8_000.0, blanket: Some([600.0, 2_600.0]), ..Weather::default() };
    let base = cub(Quat::from_heading_pitch_bank(0.0, deg(4.0), deg(-4.0)));
    let mut shot = |name: &str, yaw: f64, pitch: f64, fov: f64, door: f32, light: Light, weather: Weather| {
        let mut frame = Frame { player: base, ..Default::default() };
        frame.player.surfaces.rotors.doors[1] = door;
        let p = frame.player;
        let camera = Camera { eye: p.pos + p.att.rotate(eye), att: p.att * Quat::from_heading_pitch_bank(deg(yaw), deg(pitch), 0.0), fov_y: deg(fov), near: 0.04 };
        let pic = stage.picture(&Scene { camera, seat: Seat::Cockpit, light, weather, time: 2.0, exposure: 1.0, frame: &frame });
        let path = format!("{dir}/{name}.png");
        pic.save(&path);
        println!("{path}");
        pic
    };
    let mut ring = Vec::new();
    for k in 0..8 {
        let yaw = f64::from(k) * 45.0;
        ring.push(shot(&format!("turn-{k}-{yaw:03.0}"), yaw, -10.0, 68.0, 0.0, day, Weather::default()));
    }
    crate::picture::Picture::grid(&ring, 4).save(&format!("{dir}/turntable.png"));
    println!("{dir}/turntable.png");
    shot("ahead", 0.0, -5.3, 68.0, 0.0, day, Weather::default());
    shot("panel", 0.0, -24.0, 62.0, 0.0, day, Weather::default());
    shot("floor", 0.0, -55.0, 72.0, 0.0, day, Weather::default());
    shot("skylight", 0.0, 42.0, 72.0, 0.0, day, Weather::default());
    shot("controls-left", -48.0, -28.0, 66.0, 0.0, day, Weather::default());
    shot("left-wall", -78.0, -40.0, 68.0, 0.0, day, Weather::default());
    shot("door-closed", 72.0, -26.0, 66.0, 0.0, day, Weather::default());
    shot("door-open", 72.0, -26.0, 66.0, 1.0, day, Weather::default());
    shot("back-props", 150.0, -16.0, 68.0, 0.0, day, Weather::default());
    shot("dusk-panel", 0.0, -22.0, 64.0, 0.0, dusk, Weather::default());
    shot("snow-ahead", 0.0, -8.0, 68.0, 0.0, day, snow_w);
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
