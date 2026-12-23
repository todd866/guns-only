//! `guns drive FOLDER WIDTHxHEIGHT tug|truck behind|seat EVERY SECONDS SCRIPT [EAST NORTH HEADING]`: drives about at Elmendorf
//! and keeps a picture every so many seconds. SCRIPT is `circles` (full lock and more and more foot), `slide` (fast, then the
//! handbrake), `stand`, `block` (stands in front of whoever comes along the road and prints what he does), or places to go through as `east,north;east,north`, with `@metres a second` at the end.

use crate::offscreen::Stage;
use guns_app::wheels::guest::Guest;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go};
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let which = if word(2) == "truck" { Which::Truck } else { Which::Tug };
    let (every, seconds) = (number(4).unwrap_or(2.0), number(5).unwrap_or(20.0));
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    let ground = stage.load_all(&files).expect("files that load");
    let mut app = App::new(Box::new(ground.clone()), b"begun yes\nover alaska-knik", false);
    app.set_shape(size);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Drive, &none);
    app.bring_to_life(stage.land());
    if let (Some(east), Some(north), Some(heading)) = (number(7), number(8), number(9)) {
        app.drive(Wheels::at(which, [east, north], deg(heading), &ground));
    } else {
        app.drive(Wheels::new(which, &ground));
    }
    stage.clouds(&app.scene().weather);
    let mut script = word(6).to_string();
    if let Some(to) = script.strip_prefix("to:") {
        // By road.
        let (to, fast) = to.split_once('@').unwrap_or((to, "14"));
        let (e, n) = to.split_once(',').expect("east,north");
        let at = app.driving().expect("driving").car.pos;
        let roads = &guns_app::Land::built(&ground).expect("roads").roads;
        let places = guns_app::wheels::guest::by_road(roads, [at.x, at.z], [e.parse().expect("east"), n.parse().expect("north")]);
        let way = guns_core::math::atan2(places[2][0] - places[0][0], places[2][1] - places[0][1]);
        app.drive(Wheels::at(which, places[0], way, &ground));
        println!("by road: {} places, from {:?}", places.len(), places.first());
        script = places.iter().map(|p| format!("{:.1},{:.1}", p[0], p[1])).collect::<Vec<_>>().join(";") + "@" + fast;
    }
    let mut guest = script.contains(',').then(|| {
        let (places, fast) = script.split_once('@').unwrap_or((&script, "8"));
        let places = places.split(';').filter_map(|p| p.split_once(',')).map(|(e, n)| [e.parse().expect("east"), n.parse().expect("north")]).collect();
        Guest::new(Device::Pad, places, fast.parse().expect("a speed"))
    });
    // Whoever is nearest is met head on where he will be in eleven seconds.
    if script == "block" {
        for i in 1..240 {
            app.advance(i as f64 / 60.0, &none);
        }
        let here = app.driving().expect("driving").car.pos;
        let life = app.life().expect("life");
        let pairs = life.traffic().zip(life.traffic_in(11.0));
        let nearest = pairs.filter(|((s, _, v), (_, _, w))| (*s as u8) < 4 && v.length() > 6.0 && w.length() > 6.0).min_by(|a, b| (a.0.1 - here).length().total_cmp(&(b.0.1 - here).length()));
        let ((shape, at, v), (_, to, w)) = nearest.expect("somebody on the road");
        println!("{shape:?} comes from {:.0} {:.0} at {:.1} m/s", at.x, at.z, v.length());
        app.drive(Wheels::at(which, [to.x, to.z], w.heading() + std::f64::consts::PI, &ground));
    }
    let (mut kept, mut next) = (0, every.min(0.5));
    let mut turn = word(3) != "seat";
    let begins = if script == "block" { 239 } else { 0 };
    for i in 1..(60.0 * seconds) as usize {
        let clock = (i + begins) as f64 / 60.0;
        let time = i as f64 / 60.0;
        let mut input = match &mut guest {
            Some(g) => g.input(app.driving().expect("driving")),
            None => none,
        };
        match script.as_str() {
            "power" => {
                input.triggers[1] = if time < 2.5 { 0.6 } else { 1.0 };
                input.left[0] = if time > 2.5 { 0.8 } else { 0.0 };
            }
            "circles" => (input.left[0], input.triggers[1]) = (1.0, (time / seconds) as f32),
            "slide" => {
                input.triggers[1] = if time < 3.0 { 1.0 } else { 0.35 };
                input.left[0] = if time > 3.2 { 1.0 } else { 0.0 };
                input.buttons = if (3.3..4.4).contains(&time) { button::A } else { 0 };
            }
            _ => {}
        }
        if std::mem::take(&mut turn) {
            input.pressed |= button::R3;
        }
        app.advance(clock, &input);
        stage.cut(&mut app);
        if time >= next {
            next = time + every;
            kept += 1;
            stage.show_life(&mut app);
            stage.draw(&app.scene());
            stage.show_life(&mut app);
            let path = format!("{dir}/drive-{kept:02}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            let w = app.driving().expect("driving");
            if script == "block" {
                let near = app.life().expect("life").traffic().filter(|(_, at, _)| (*at - w.car.pos).length() < 90.0).map(|(s, at, v)| format!("{s:?} {:.0} m off at {:.1} m/s", (at - w.car.pos).length(), v.length())).collect::<Vec<_>>();
                println!("  {near:?} hoots: {:?}", w.hooted.map(f64::round));
            }
            let (h, p, b) = w.car.att.heading_pitch_bank();
            println!("{path} {time:.1} s at {:.0} {:.0}, {:.1} m/s, heading {:.0}, nods {:.1}, leans {:.1}, slips {:.1}, hit {:.1}", w.car.pos.x, w.car.pos.z, w.car.speed(), to_deg(h), to_deg(p), to_deg(b), w.car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max), w.knock.0);
        }
    }
}
