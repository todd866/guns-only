//! `guns player FOLDER [WIDTHxHEIGHT] [mac|tv|touch] [N/M|NAME,NAME] [two]`: one sheet of what the player sees. Every activity there is, taken from the game's
//! own list, gone to in the way the apps go, with somebody's hands on it: soon after it begins, half a minute in, and paused.
//! With N/M only every M-th activity, from the N-th, for M of these side by side. To be looked at, all of it, before anything
//! is installed or put on the website. With names only those activities, and with `two` somebody has the second controller.
//! Whoever plays here knows the controls, as most people do most days. With GUNS_NEW=yes it is somebody's first time.
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::{App, Assets, CraftAssets, Go, Traveller};
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::Quality;

/// The ticks that are kept: five seconds in, half a minute in, and paused.
const PICTURES: [i32; 3] = [60 * 5, 60 * 30, 60 * 30 + 14];
/// How many are drawn before each of them. Without a graphics card every one takes a second or more.
const BEFORE: i32 = 5;

/// A save with everything about the controls already known, so that no lesson stands in the picture.
pub(crate) fn known(save: &str) -> String {
    format!("{save}\nsat jet trainer helicopter pilot hoist lead two back ramp wheels wing\ndrive-lessons 127 127\nknows {0} {0} {0} {0}\n", u32::MAX)
}

/// Turns, pulls, gives it some power and lets go, over and over.
fn hands(t: f64) -> DeviceInput {
    let left = match t.rem_euclid(9.0) {
        x if x < 0.8 => [1.0, 0.0],
        x if (1.8..3.0).contains(&x) => [-1.0, 0.0],
        x if (3.6..5.0).contains(&x) => [0.0, -1.0],
        x if (7.0..7.5).contains(&x) => [-0.6, 0.0],
        _ => [0.0; 2],
    };
    DeviceInput { device: Device::Pad as u32, pads: 1, left, triggers: [0.0, if t.rem_euclid(9.0) < 5.0 { 0.7 } else { 0.0 }], ..Default::default() }
}

/// Half as wide and half as tall.
fn half(p: &Picture) -> Picture {
    let (w, h) = (p.size.0 / 2, p.size.1 / 2);
    let mut out = Picture::blank((w, h));
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let at = |dx: u32, dy: u32| u32::from(p.rgba[(((2 * y + dy) * p.size.0 + 2 * x + dx) * 4 + c) as usize]);
                out.rgba[((y * w + x) * 4 + c) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    out
}

pub fn run(args: &[String]) {
    let dir = &args[0];
    std::fs::create_dir_all(dir).expect("picture directory");
    let size = args.get(1).map_or((1280, 720), |s| crate::size(Some(s)));
    let quality = if args.get(2).is_some_and(|s| s == "mac") { Quality::MAC } else { Quality::TV };
    let mut stage = Stage::open(size, quality);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let first = "begun yes\nover alaska-knik\n";
    let saved = if std::env::var_os("GUNS_NEW").is_some() { first.to_string() } else { known(first) };
    let saved = saved.as_bytes();
    let land = stage.load_all(&Assets::read_for(&folder, saved).expect("the game's files")).expect("land");
    let mut app = App::new(Box::new(land), saved, false);
    app.set_shape(size);
    let touch = args.get(2).is_some_and(|s| s == "touch");
    if touch { app.set_glass(Some(guns_app::Glass { tall: size.1 as f32, edges: [0.0; 4] })); }
    let hands = |t| if touch {
        DeviceInput { device: Device::Touch as u32, pads: 0, ..hands(t) }
    } else { hands(t) };
    app.bring_to_life(stage.land());
    let mut traveller = Traveller::new(&folder);
    let mut time = 0.0;
    app.advance(time, &hands(8.0));
    let mut sheet = Vec::new();
    let (part, of) = args.get(3).and_then(|s| s.split_once('/')).map_or((1, 1), |(n, m)| (n.parse().unwrap(), m.parse().unwrap()));
    // Or only those named, as their pictures are: "mars,venus".
    let named: Vec<&str> = args.get(3).filter(|s| !s.contains('/')).map_or(Vec::new(), |s| s.split(',').collect());
    let wanted = |go: &Go| *go != Go::Day && (named.is_empty() || named.contains(&go.word().unwrap_or("unnamed").replace(' ', "-").as_str()));
    let two = args.get(4).is_some_and(|s| s == "two");
    for go in Go::all().filter(wanted).skip(part - 1).step_by(of) {
        let word = go.word().unwrap_or("unnamed").replace(' ', "-");
        // As the apps open it, so that the pause page is the one a player gets.
        app.open_front();
        app.fly_to(go, &hands(8.0));
        let began = std::time::Instant::now();
        loop {
            time += 1.0 / 60.0;
            app.advance(time, &hands(8.0));
            stage.travel(&mut traveller, &mut app);
            if app.bound_for().is_none() { break; }
            assert!(began.elapsed().as_secs() < 60, "{word}: not there after a minute");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        while let Some(craft) = app.wants().or_else(|| app.wants_cab()) {
            let files = CraftAssets::read(craft, &folder).and_then(CraftAssets::prepared).unwrap_or_else(|e| panic!("{e}"));
            stage.bring(&mut app, &files);
        }
        for tick in 1..=PICTURES[2] {
            time += 1.0 / 60.0;
            let t = f64::from(tick) / 60.0;
            let paused = tick > 60 * 30;
            let press = if tick == 60 * 30 + 1 { button::MENU } else { 0 };
            let first = DeviceInput { pressed: press, buttons: press, ..hands(if paused { 8.0 } else { t }) };
            if two {
                // Somebody else takes the second controller in the fourth second.
                let joins = if tick == 60 * 4 { button::A } else { 0 };
                let other = DeviceInput { pressed: joins, buttons: joins, ..hands(if tick < 60 * 5 { 8.0 } else { t }) };
                app.advance_all(time, &[Held { id: 1, model: 1, input: first }, Held { id: 2, model: 2, input: other }]);
            } else {
                app.advance(time, &first);
            }
            // Clouds, trees and the rock of the mine come over several pictures, and the sky is drawn from the one before.
            // So the last few are drawn too, as on a screen; one alone after a jump of half a minute shows half a world.
            if PICTURES.iter().any(|at| (at - BEFORE..*at).contains(&tick)) {
                stage.clouds(&app.scene().weather);
                stage.settle_space(&mut app);
                stage.cut(&mut app);
                stage.draw_app(&mut app);
            }
            if PICTURES.contains(&tick) {
                let picture = stage.picture_of(&mut app);
                picture.save(&format!("{dir}/{word}-{}.png", if paused { "paused".into() } else { format!("{t:02.0}") }));
                sheet.push(half(&picture));
            }
        }
        println!("{word}");
    }
    // Eight activities to a sheet, two abreast.
    for (n, page) in sheet.chunks(24).enumerate() {
        Picture::grid(page, 6).save(&format!("{dir}/sheet-{part}-{}.png", n + 1));
        println!("{dir}/sheet-{part}-{}.png", n + 1);
    }
}
