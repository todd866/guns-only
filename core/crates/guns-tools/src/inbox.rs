//! `guns inbox [FOLDER] [QUESTIONS.tsv]` reads a campaign's mail over and says everything that is wrong with it. Without a folder it
//! reads the sample. A list of questions beside the days, and `pieces.tsv` and `timeline.tsv` beside that, are read as well, and what stands about is looked at
//! on the map.
//! `guns inbox pictures OUT [WIDTHxHEIGHT] [DEVICE] [FOLDER]` keeps a picture of each page of it.

use crate::offscreen::Stage;
use guns_app::inbox::{SAMPLE, check, mail};
use guns_app::{App, foot, props};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;
use std::path::Path;

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "pictures") {
        return pictures(&args[1..]);
    }
    let folder = args.first().map(Path::new);
    let text = days(folder);
    let pack = mail::pack(&text).unwrap_or_else(|faults| {
        for f in &faults {
            println!("{}", place(&text, f.line) + &f.what);
        }
        std::process::exit(1);
    });
    let list = args.get(1).map(Into::into).or_else(|| Some(folder?.join("questions.tsv")).filter(|p| p.exists()));
    let questions = list.map(|p| check::questions(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))));
    let beyond = folder.map(|f| f.join("pieces.tsv")).filter(|p| p.exists()).map(|p| check::pieces(&std::fs::read_to_string(p).expect("pieces.tsv")));
    let (beyond, unread) = beyond.map_or_else(Default::default, |read| read.map_or_else(|why| (Vec::new(), why), |p| (p, Vec::new())));
    let mut wrong = unread;
    wrong.extend(check::check(&pack, questions.as_deref(), &beyond));
    let events = folder.map(|f| f.join("timeline.tsv")).filter(|p| p.exists());
    wrong.extend(events.iter().flat_map(|p| check::timeline(&pack, &std::fs::read_to_string(p).expect("timeline.tsv"))));
    // What stands about is looked at on the real map, with the water of it.
    if !pack.props.is_empty() || pack.days.iter().any(|d| !d.steps.is_empty()) {
        let mut stage = Stage::open((64, 64), Quality::TV);
        let land = ground(&mut stage);
        let country = stage.land().country();
        let numbers: Vec<u32> = pack.days.iter().map(|d| d.number).collect();
        let country = country.as_deref().map(|c| c as &dyn guns_render::guns_life::Country);
        wrong.extend(props::check::ground(&pack.props, &numbers, &land, country));
        // And whether there is a way from each step of a day to the next. What its words say was read with the mail.
        for d in pack.days.iter().filter(|d| foot::day::faults(d.number, &d.steps).is_empty()) {
            let others = props::check::standing(&pack.props, d.number, &land);
            wrong.extend(foot::check::day(d.number, &d.steps, &land, country, &others).0.into_iter().map(|w| format!("day {}: {w}", d.number)));
        }
    }
    wrong.iter().for_each(|w| println!("{w}"));
    println!("{} days, {} messages, {} stations, {} things that stand about, {} to put right", pack.days.len(), pack.days.iter().map(|d| d.mail.len()).sum::<usize>(), pack.stations.len(), pack.props.len(), wrong.len());
    if !wrong.is_empty() {
        std::process::exit(1);
    }
}

/// Alaska, as the game has it.
pub fn ground(stage: &mut Stage) -> guns_app::Terrain {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    stage.load_all(&guns_app::Assets::read_for(&assets, b"over alaska-knik").expect("the game's files")).expect("files that load")
}

pub fn days(folder: Option<&Path>) -> String {
    folder.map_or_else(|| SAMPLE.into(), |f| mail::folder(f).unwrap_or_else(|| panic!("there is no day-001.txt or the like in {}", f.display())))
}

/// The day and the line of its own file that this line of a pack is.
fn place(pack: &str, line: usize) -> String {
    let above = pack.lines().take(line).enumerate().filter_map(|(i, l)| Some((i + 1, l.strip_prefix("== ").filter(|n| n.contains(' '))?))).last();
    above.map_or(String::new(), |(first, day)| format!("{day}, line {}: ", line - first))
}

fn pictures(args: &[String]) {
    let dir = args.first().expect("a folder to write");
    std::fs::create_dir_all(dir).expect("a folder");
    let size = crate::size(args.get(1));
    let device = match args.get(2).map(String::as_str) {
        Some("touch") => Device::Touch,
        Some("keyboard") => Device::Keyboard,
        _ => Device::Pad,
    };
    let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::TV });
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let saved = b"begun yes\nover alaska-knik";
    let ground = stage.load_all(&guns_app::Assets::read_for(&assets, saved).expect("the game's files")).expect("files that load");
    let mut app = App::new(Box::new(ground), saved, false);
    app.set_shape(size);
    crate::phone(&mut app, device, size);
    app.give_mail(&days(args.get(3).map(Path::new)));
    let none = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let mut clock = 0.0;
    let mut press = |app: &mut App, buttons: u32| {
        for pressed in [buttons, 0] {
            // Buttons work on glass too, for somebody with a controller there.
            let input = DeviceInput { device: if buttons != 0 && device == Device::Touch { Device::Pad as u32 } else { none.device }, pressed, ..none };
            clock += 0.4;
            app.advance(clock, &input);
        }
    };
    press(&mut app, 0);
    press(&mut app, button::MENU);
    use button::{A, B, DOWN, LEFT, RIGHT, UP};
    let script: [(&str, &[u32]); 9] = [
        ("menu", &[]),
        ("begin", &[DOWN, A]),
        ("chore", &[A]),
        ("message", &[B, UP, UP, A]),
        ("attachment", &[LEFT, LEFT, A]),
        ("fridge", &[A, B, UP, A]),
        // K, E and Y.
        ("search", &[B, B, RIGHT, A, RIGHT, DOWN, A, UP, RIGHT, RIGHT, RIGHT, A, DOWN, DOWN, RIGHT, RIGHT, A]),
        ("found", &[B, A]),
        ("flying", &[B, B, B, LEFT, A, A]),
    ];
    for (i, (name, presses)) in script.into_iter().enumerate() {
        for b in presses {
            press(&mut app, *b);
        }
        stage.cut(&mut app);
        stage.draw(&app.scene());
        let path = format!("{dir}/{i}-{name}.png");
        stage.picture_under(&app.scene(), &app.overlay(size)).save(&path);
        println!("{path}");
    }
}
