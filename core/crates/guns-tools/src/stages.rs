//! `guns stages FOLDER [WIDTHxHEIGHT] [tv|mac|both] [EVERY seconds] [HOUR] [DAY] [drive|stills|map|all]`: the rally stages as a player comes upon them,
//! drawn with no window. A scripted driver sets off from where Free Drive begins, goes through the first arch and turns off
//! halfway, with a picture every so many seconds and a few while the plate fades; then every stage's start from far and from
//! near, its middle and its finish, from a car standing on the road before each. The pictures are the point: what they cost is
//! only a measurement on a machine with a graphics card.

use guns_app::wheels::guest::{Guest, by_road};
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go, Land, Terrain};
use guns_core::math::sq;
use guns_core::{Device, DeviceInput};
use guns_render::Quality;

const FIRST: &str = "potter-marsh";

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let tier = args.get(2).map_or("both", String::as_str);
    let every: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let hour: f64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(14.0);
    let day: f64 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(263.0);
    let part = args.get(6).map_or("all", String::as_str);
    for (name, quality) in [("tv", Quality::TV), ("mac", Quality::MAC)] {
        if tier == "both" || tier == name {
            pictures(dir, size, Quality { scale: 1.0, ..quality }, name, every, hour, day, part);
        }
    }
}

fn pad(steer: f32, go: f32) -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, left: [steer, 0.0], triggers: [(-go).max(0.0), go.max(0.0)], ..Default::default() }
}

#[allow(clippy::too_many_arguments)] // it is a command line
fn pictures(dir: &str, size: (u32, u32), quality: Quality, tier: &str, every: f64, hour: f64, day: f64, part: &str) {
    let mut stage = crate::offscreen::Stage::open(size, quality);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let ground: Terrain = stage.load_all(&files).expect("files that load");
    let land: &dyn Land = &ground;
    let mut app = App::new(Box::new(ground.clone()), b"begun yes\nover alaska-drive\nview chase\n", false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Drive, &none);
    let snap = |stage: &mut crate::offscreen::Stage, app: &mut App, name: &str| {
        stage.cut(app);
        for _ in 0..2 {
            stage.show_life(app);
            stage.draw_app(app);
        }
        stage.show_life(app);
        let path = format!("{dir}/{tier}-{name}.png");
        stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
        let w = app.driving().expect("driving");
        let on = w.stage(0).map_or_else(|| "no stage".to_string(), |s| format!("{} {:.1} s, {:.0} m along, {:.0} m off{}", s.name, s.seconds, s.along, s.off, if w.stage_leaving(0) { ", fading" } else { "" }));
        println!("{path}: at {:.0} {:.0}, {:.1} m/s, {on}", w.car.pos.x, w.car.pos.z, w.car.speed());
    };

    // The full map is opaque. Draw the same overlay once for each sky and seating arrangement.
    if part == "map" {
        for (season,day) in [("day",180.),("snow",20.)] {
            for pair in [false,true] {
                let mut w = Wheels::free_drive(land,None);
                w.sky.day = day;
                w.device = if size.1 < 500 { Device::Touch } else if pair { Device::Pad } else { Device::Remote };
                if pair { w.add_second_player(land); }
                w.open_map(land);
                app.drive(w);
                let seats = if pair { "split" } else { "solo" };
                let overlay = app.overlay(size);
                stage.picture_by(|_,_| {}, &overlay).save(&format!("{dir}/{tier}-{season}-{seats}.png"));
            }
        }
        return;
    }

    // From where Free Drive begins: down the way out to the trunk road, and along the first stage's line to its middle.
    if matches!(part, "all" | "drive") {
        app.bring_to_life(stage.land());
    let (begin, line) = {
        let w = app.driving().expect("driving");
        ([w.car.pos.x, w.car.pos.z], w.stage_road(FIRST).expect("the first stage is laid").course.line.clone())
    };
    // The first node of the trunk road that the causeway is on.
    let trunk = [-36_708.0, -25_713.0];
    let mut places = by_road(land.built().expect("roads").roads.as_ref(), begin, trunk);
    places.extend(line.points.iter().copied());
    let ([ax, az], _) = line.at(0.5 * line.length());
    let mut guest = Guest::new(Device::Pad, places, 15.0);
    let (mut next, mut turned, mut faded, mut shots) = (0.0_f64, None, 0, 0);
    for frame in 1..60 * 240 {
        let t = frame as f64 / 60.0;
        let here = app.driving().unwrap().car.pos;
        let past = app.driving().unwrap().stage(0).is_some() && apart([here.x, here.z], [ax, az]) < 25.0;
        if past && turned.is_none() {
            turned = Some(frame);
        }
        // Off the stage: to the right under power for a moment, on a little, then to a standstill.
        let input = match turned {
            None => guest.input(app.driving().expect("driving")),
            Some(at) if (frame - at) < 45 => pad(0.5, 0.4),
            Some(at) if (frame - at) < 110 => pad(0.0, 0.3),
            Some(_) => pad(0.0, -1.0),
        };
        app.advance(t, &input);
        if app.driving().unwrap().stage_leaving(0) && faded < 4 {
            faded += 1;
            snap(&mut stage, &mut app, &format!("first-fade-{faded}"));
        }
        let since = turned.map_or(0.0, |at| (frame - at) as f64 / 60.0);
        if t >= next && since < 10.0 {
            next = t + every;
            shots += 1;
            snap(&mut stage, &mut app, &format!("first-{shots:02}"));
        }
        if since >= 10.0 {
            break;
        }
    }
    }
    if !matches!(part, "all" | "stills" | "junctions") {
        return;
    }

    // The shared map opened by MAP on the pause page.
    if part != "junctions" {
        let mut w = Wheels::free_drive(land, None);
        w.open_map(land);
        app.drive(w);
        for i in 1..=6 { app.advance(0.3 + i as f64 / 60.0, &none); }
        snap(&mut stage, &mut app, "map-full");
        // And the round one on the way up to Hatcher Pass.
        if let Some((at, heading)) = app.driving().expect("driving").stage_approach("hatcher-pass", 300.0, land) {
            let mut w = Wheels::free_drive(land, None);
            w.stand(at, heading, land);
            app.drive(w);
            for i in 1..=12 { app.advance(i as f64 / 60.0, &none); }
            snap(&mut stage, &mut app, "map-mini");
        }
    }

    // Every stage: its start from far off and from near, its middle and its finish, each from a car standing on the
    // road before it and looking the way the stage goes.
    for name in guns_app::wheels::stages::NAMES {
        let line = app.driving().expect("driving").stage_road(name).expect("laid").course.line.clone();
        let long = line.length();
        // As far back as the road before the arch allows, and then from near.
        for (what, backs) in [("start-far", &[300.0, 240.0, 180.0, 120.0, 80.0][..]), ("start", &[60.0, 45.0, 30.0][..])] {
            if part == "junctions" { break; }
            let Some((at, heading)) = backs.iter().find_map(|back| app.driving().expect("driving").stage_approach(name, *back, land)) else { continue };
            stand(&mut app, &mut stage, land, size, tier, dir, name, what, at, heading, hour, day, &none);
        }
        // The sign on the main road at the junction before it, from a car that is coming to the junction.
        if let Some((at, way)) = app.driving().expect("driving").stage_junction(name) {
            let (s, c) = guns_core::math::sin_cos(way);
            stand(&mut app, &mut stage, land, size, tier, dir, name, "junction", [at[0] - s * 70.0, at[1] - c * 70.0], way, hour, day, &none);
        }
        for (what, along) in [("middle", 0.5 * long - 90.0), ("finish", long - 150.0)] {
            if part == "junctions" { break; }
            let (at, heading) = line.at(along);
            stand(&mut app, &mut stage, land, size, tier, dir, name, what, at, heading, hour, day, &none);
        }
    }
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn stand(app: &mut App, stage: &mut crate::offscreen::Stage, land: &dyn Land, size: (u32, u32), tier: &str, dir: &str, name: &str, what: &str, at: [f64; 2], heading: f64, hour: f64, day: f64, none: &DeviceInput) {
    let mut w = Wheels::free_drive(land, None);
    while w.which != Which::Rally {
        w.change(land);
    }
    (w.sky.hour, w.sky.day, w.sky.phase) = (hour, day, 0.3);
    w.stand(at, heading, land);
    app.drive(w);
    for i in 1..=12 {
        app.advance(i as f64 / 60.0, none);
    }
    stage.cut(app);
    for _ in 0..2 {
        stage.show_life(app);
        stage.draw_app(app);
    }
    stage.show_life(app);
    let path = format!("{dir}/{tier}-{name}-{what}.png");
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
    let w = app.driving().expect("driving");
    println!("{path}: at {:.0} {:.0}, {:.0} m up", w.car.pos.x, w.car.pos.z, w.car.pos.y);
}
