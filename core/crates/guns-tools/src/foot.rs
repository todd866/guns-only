//! `guns courses [FILE ...]` checks every course that comes with the game, or these files, on the real map: on the map, dry,
//! not paved where it should not be, wide enough, and nothing standing on it. Ends with 1 if one cannot be gone along.
//!
//! `guns errands [FILE ...]` checks every errand that comes with the game, or these files, on the real map: that each place is
//! there and dry, that a gate is across its road, and that there is a way from each to the next. Ends with 1 if one cannot be done.
//!
//! `guns foot FOLDER WIDTHxHEIGHT [pad|keyboard|remote|phone] [behind|eyes] [FROM TO EVERY]` does the first of them by script and
//! keeps pictures: at the moments that matter, or every so many seconds.

use crate::offscreen::Stage;
use guns_app::foot::errand::{self, Errand};
use guns_app::foot::{Outcome, check, guest::Guest};
use guns_app::course;
use guns_app::{App, Go, Terrain};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

fn alaska(stage: &mut Stage) -> Terrain {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files");
    stage.load_all(&files).expect("files that load")
}

/// `guns courses [FILE...]`: every course that comes with the game, or those in the files given, on the real map.
pub fn courses(args: &[String]) {
    let mut stage = Stage::open((64, 64), Quality::TV);
    let land = alaska(&mut stage);
    let country = stage.land().country();
    let country = country.as_deref().map(|c| c as &dyn guns_render::guns_life::Country);
    let told = if args.is_empty() {
        course::check::all(&land, country)
    } else {
        args.iter().map(|file| {
            let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            match course::Plan::read(&text) {
                Ok(plan) => { let (wrong, told) = course::check::course(&plan, &land, country); (file.clone(), wrong, told) }
                Err(e) => (file.clone(), vec![e], String::new()),
            }
        }).collect()
    };
    let mut bad = false;
    for (name, wrong, told) in told {
        println!("{} {name}  {told}", if wrong.is_empty() { "ok " } else { "BAD" });
        wrong.iter().for_each(|w| println!("      {w}"));
        bad |= !wrong.is_empty();
    }
    std::process::exit(i32::from(bad));
}

pub fn errands(args: &[String]) {
    let mut stage = Stage::open((64, 64), Quality::TV);
    let land = alaska(&mut stage);
    let country = stage.land().country();
    let country = country.as_deref().map(|c| c as &dyn guns_render::guns_life::Country);
    let told = if args.is_empty() {
        check::all(&land, country)
    } else {
        let places = errand::places(errand::PLACES).unwrap_or_else(|e| panic!("{e}"));
        args.iter().map(|file| {
            let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
            match Errand::read(&text, &places) {
                Ok(e) => { let (wrong, long) = check::errand(&e, &land, country, &[]); (file.clone(), wrong, long) }
                Err(e) => (file.clone(), vec![e], Vec::new()),
            }
        }).collect()
    };
    let mut bad = false;
    for (name, wrong, long) in told {
        let legs = long.iter().map(|m| format!("{m:.0} m")).collect::<Vec<_>>().join(", ");
        println!("{} {name}  {legs}", if wrong.is_empty() { "ok " } else { "BAD" });
        wrong.iter().for_each(|w| println!("      {w}"));
        bad |= !wrong.is_empty();
    }
    std::process::exit(i32::from(bad));
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let word = |i: usize| args.get(i).map_or("", String::as_str);
    let number = |i: usize| args.get(i).and_then(|n| n.parse::<f64>().ok());
    let device = match word(2) { "keyboard" => Device::Keyboard, "remote" => Device::Remote, "phone" => Device::Touch, _ => Device::Pad };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let land = alaska(&mut stage);
    let view = if word(3) == "eyes" { "cockpit" } else { "chase" };
    let mut app = App::new(Box::new(land.clone()), format!("begun yes\nover alaska-knik\nview {view}").as_bytes(), false);
    app.set_shape(size);
    crate::phone(&mut app, device, size);
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Errand, &none);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let country = stage.land().country();
    let country = country.as_deref().map(|c| c as &dyn guns_render::guns_life::Country);
    let mut guest = Guest::new(device);
    guest.shape = (size.0 as f32 / size.1 as f32 * 1_080.0, app.glass());
    let mut wanted = vec!["1-begins", "2-gate", "3-card", "4-opens", "5-through", "6-street", "7-parked", "8-out", "9-walks", "a-near", "b-ladder", "c-jet"];
    let (mut since, mut last) = (0.0, String::new());
    let (from, to, every) = (number(4), number(5).unwrap_or(1e9), number(6).unwrap_or(1.0));
    let mut next = from.unwrap_or(0.0);
    let mut horn = 0;
    for i in 1..60 * 420 {
        let time = f64::from(i) / 60.0;
        let mut input = app.on_foot().map_or(none, |f| guest.input(f, &land, country));
        if horn > 0 {
            horn -= 1;
            input.buttons |= button::X;
        }
        app.advance(time, &input);
        stage.cut(&mut app);
        let name = match app.on_foot() {
            None => { since += 1.0 / 60.0; if since > 0.6 { "c-jet" } else { "" } }
            Some(f) => {
                let gate = &f.gates[0];
                let [before, _] = gate.place(f.here());
                let point = f.point().map(|p| p.outcome);
                match () {
                    () if time > 1.2 && time < 1.4 => "1-begins",
                    () if f.leg == 0 && f.drives && (14.0..20.0).contains(&before) => "2-gate",
                    () if f.leg == 0 && matches!(point, Some(Outcome::ShowCard(_))) && f.truck.car.vel.length() < 0.1 => "3-card",
                    () if f.leg == 0 && f.drives && gate.is_up() && before > 2.0 => "4-opens",
                    () if f.leg == 0 && f.drives && (-14.0..-8.0).contains(&before) => "5-through",
                    () if f.leg == 0 && f.drives && f.left() < 420.0 && f.left() > 380.0 => "6-street",
                    () if f.leg == 0 && f.drives && f.left() < 20.0 && f.truck.car.vel.length() < 0.2 => "7-parked",
                    () if f.leg == 1 && f.age > 0.3 && f.age < 1.0 => "8-out",
                    () if f.leg == 1 && (55.0..60.0).contains(&f.left()) => "9-walks",
                    () if f.leg == 1 && (12.0..15.0).contains(&f.left()) => "a-near",
                    () if f.leg == 1 && point == Some(Outcome::Arrive) => "b-ladder",
                    () => "",
                }
            }
        };
        let mut keep = None;
        if from.is_some() {
            if time >= next && time <= to {
                next += every;
                keep = Some(format!("{time:06.1}"));
            }
        } else if let Some(k) = wanted.iter().position(|w| *w == name) {
            keep = Some(wanted.remove(k).to_string());
        }
        if let Some(name) = keep {
            for _ in 0..3 {
                stage.show_life(&mut app);
                stage.draw(&app.scene());
            }
            let path = format!("{dir}/{name}.png");
            stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
            last = path.clone();
            println!("{path} {time:.1} s {:?}", app.on_foot().map(|f| (f.leg, f.here(), f.left().round())));
        }
        if wanted.is_empty() || from.is_some() && time > to || since > 1.0 {
            break;
        }
    }
    println!("{last} was the last");
}
