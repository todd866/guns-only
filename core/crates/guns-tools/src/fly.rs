//! The apps' own demo and a landing, flown without a display and faster or slower than life.

use crate::offscreen::Stage;
use guns_app::flight::Begin;
use guns_app::{App, Assets};
use guns_core::frame::{Leg, StartStep};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, button};
use guns_render::Quality;

/// Seconds into the demo, and what is on the screen then.
const PICTURES: [(f64, &str); 7] = [
    (1.0, "1-cockpit"),
    (6.0, "2-turning"),
    (10.5, "3-chase"),
    (15.0, "4-corrected"),
    (18.0, "5-paused"),
    (22.0, "6-remote"),
    (26.0, "7-remote-turn"),
];

/// Exposure, clouds and eyesight carry over from one frame to the next, so a picture needs a few before it.
const LEAD: f64 = 12.0 / 60.0;

struct Print;
impl log::Log for Print {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target().starts_with("guns")
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            println!("{}", r.args());
        }
    }
    fn flush(&self) {}
}

/// The game's files, loaded, and somewhere to draw. `args` are a folder to write, a size and the detail.
fn begin(args: &[String], demo: bool) -> (Stage, App, (u32, u32), &str) {
    log::set_logger(&Print).expect("the only logger");
    log::set_max_level(log::LevelFilter::Info);
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let mut stage = Stage::open(size, if args.get(2).is_some_and(|d| d == "1") { Quality::MAC } else { Quality::TV });
    let started = std::time::Instant::now();
    let folder_of_files = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    let assets = Assets::read(folder_of_files.as_ref()).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    println!("loaded in {:.1} s on {}", started.elapsed().as_secs_f64(), stage.device_name());
    let mut app = App::new(Box::new(ground), b"", demo);
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    app.set_machine(&stage.device_name());
    (stage, app, size, folder)
}

fn keep(stage: &mut Stage, app: &App, size: (u32, u32), file: String) {
    stage.picture_under(&app.scene(), &app.overlay(size)).save(&file);
    let jet = &app.frame().player;
    println!("{file}: {:.0} kt, {:.0} m, {:.1} G, alpha {:.1}", to_kt(jet.cas), jet.pos.y, jet.g, to_deg(jet.alpha));
}

pub fn fly(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, true);
    let mut left = PICTURES.iter().peekable();
    for i in 0.. {
        let t = i as f64 / 60.0;
        app.advance(t, &DeviceInput::default());
        let Some((at, name)) = left.peek() else { break };
        stage.show_life(&mut app);
        if t < *at && t >= *at - LEAD {
            stage.draw(&app.scene());
        } else if t >= *at {
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            left.next();
        }
    }
}

/// A take-off, and then the overhead break to a landing, both by remote: a picture of every leg from the
/// cockpit and from behind.
pub fn landing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false);
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, input: DeviceInput| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        }
    };
    let press = |b: u32| DeviceInput { pressed: b, buttons: b, ..Default::default() };
    frames(&mut app, 5, DeviceInput::default());
    let (mut leg, mut since) = (Leg::None, 0);
    let mut taken = 0;
    for flight in ["1-take-off", "2-overhead"] {
        // Each press of "begin" moves on to the next place, and closing the menu starts there.
        for b in [button::MENU, button::DOWN, button::DOWN, button::CLICK, button::MENU] {
            frames(&mut app, 1, press(b));
            frames(&mut app, 20, DeviceInput::default());
        }
        for _ in 0..240 * 60 {
            let a = app.frame().approach;
            let now = if a.flare { Leg::RollOut } else { a.leg };
            (leg, since) = if now == leg { (leg, since + 1) } else { (now, 0) };
            let input = match a.leg {
                Leg::LineUp if since == 90 => DeviceInput { pressed: button::UP, buttons: button::UP, ..slide(0.0) },
                Leg::Rotate => slide(-0.5),
                _ if a.flare => slide(-0.7),
                // The thumb rests on the pad, because where it lands is the middle.
                _ => slide(0.0),
            };
            frames(&mut app, 1, input);
            // Some way into the leg, when it looks like itself.
            let look_at = match a.leg {
                Leg::None => u32::MAX,
                Leg::RollOut if a.grade.is_some() => since,
                Leg::Initial | Leg::Downwind | Leg::Base => 500,
                Leg::Final if a.flare => 30,
                Leg::Final => 700,
                Leg::Break => 240,
                Leg::Away => 150,
                _ => 60,
            };
            if since == look_at {
                taken += 1;
                for view in ["chase", "cockpit"] {
                    for _ in 0..(LEAD * 60.0) as u32 {
                        frames(&mut app, 1, input);
                        stage.draw(&app.scene());
                    }
                    let what = if a.flare { "Flare".into() } else { format!("{:?}", a.leg) };
                    keep(&mut stage, &app, size, format!("{folder}/{flight}-{taken:02}-{what}-{view}.png"));
                    // The thumb stays where it is.
                    frames(&mut app, 1, DeviceInput { pressed: button::PLAY_PAUSE, buttons: button::PLAY_PAUSE, ..input });
                }
            }
            if a.grade.is_some() || flight.starts_with('1') && a.leg == Leg::None && app.frame().player.pos.y > 700.0 {
                break;
            }
        }
    }
}

/// Catch up a leader and sit on his wing, by remote with the thumb hardly used: far, near, in place, close
/// in, and round a turn.
pub fn wing(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false);
    let mut time = 0.0;
    let mut frames = |app: &mut App, n: u32, input: DeviceInput| {
        for _ in 0..n {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        }
    };
    let press = |b: u32| DeviceInput { pressed: b, buttons: b, ..slide(0.0) };
    frames(&mut app, 5, slide(0.0));
    app.start(Begin::Join);
    frames(&mut app, 30, slide(0.0));
    let mut shoot = |app: &mut App, frames: &mut dyn FnMut(&mut App, u32, DeviceInput), name: &str| {
        for view in ["chase", "cockpit"] {
            for _ in 0..(LEAD * 60.0) as u32 {
                frames(app, 1, slide(0.0));
                stage.draw(&app.scene());
            }
            // His light flashes, and is to be seen doing it.
            while (app.scene().time + f64::from(app.frame().others[0].id.0) * 0.41).rem_euclid(1.33) > 0.08 {
                frames(app, 1, slide(0.0));
            }
            keep(&mut stage, app, size, format!("{folder}/{name}-{view}.png"));
            frames(app, 1, press(button::PLAY_PAUSE));
        }
    };
    shoot(&mut app, &mut frames, "1-far");
    for (name, distance) in [("2-nearer", 700.0), ("3-near", 220.0)] {
        while app.frame().wing.distance > distance {
            frames(&mut app, 1, slide(0.0));
        }
        shoot(&mut app, &mut frames, name);
    }
    let settled = |app: &mut App, frames: &mut dyn FnMut(&mut App, u32, DeviceInput), seconds: f64| {
        for _ in 0..120 * 60 {
            if app.frame().wing.settled > seconds {
                break;
            }
            frames(app, 1, slide(0.0));
        }
        println!("{:?}", app.frame().wing);
    };
    settled(&mut app, &mut frames, 3.0);
    shoot(&mut app, &mut frames, "4-following");
    for name in ["5-beside", "6-close"] {
        frames(&mut app, 1, press(button::UP));
        settled(&mut app, &mut frames, 6.0);
        shoot(&mut app, &mut frames, name);
    }
    app.lead_turns(-25.0);
    frames(&mut app, 12 * 60, slide(0.0));
    shoot(&mut app, &mut frames, "7-turning");
}

/// From cold on the ramp out to the runway behind a leader, by remote, with a picture of each part.
pub fn ramp(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false);
    app.start(Begin::Ramp);
    let (mut time, mut taken) = (0.0, Vec::new());
    for i in 0..340 * 60 {
        let f = app.frame();
        let (step, t) = (f.start.step, f.taxi);
        let click = matches!(step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && i % 90 == 89;
        let y = if t.on { 0.62 } else { 0.0 };
        // The first touch is the middle, so the thumb lands there and then slides.
        let thumb = slide(if i % 600 < 2 { 0.0 } else { y });
        let input = if click { DeviceInput { pressed: button::CLICK, buttons: button::CLICK, ..thumb } } else { thumb };
        let name = match step {
            StartStep::Cold => "1-cold",
            StartStep::Dark => "2-dark",
            StartStep::Counting if f.start.count == 5 => "3-counting",
            StartStep::Turning if f.start.turning > 0.8 => "4-waking",
            StartStep::Running if t.on && t.left < 830.0 => "5-out",
            _ => "",
        };
        let name = match name {
            "5-out" if t.left < 60.0 => "8-onto-the-runway",
            "5-out" if t.left < 230.0 => "7-near-the-end",
            "5-out" if t.left < 520.0 => "6-along",
            _ if !t.on && f.approach.leg == Leg::LineUp && f.wing.since.is_some_and(|s| s > 6.0) => "9-he-goes",
            other => other,
        };
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..input });
        if !name.is_empty() && !taken.contains(&name) {
            taken.push(name);
            for _ in 0..(LEAD * 60.0) as u32 {
                time += 1.0 / 60.0;
                app.advance(time, &DeviceInput { device: Device::Remote as u32, ..thumb });
                stage.draw(&app.scene());
            }
            keep(&mut stage, &app, size, format!("{folder}/{name}.png"));
            // Every other one from the cockpit.
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { device: Device::Remote as u32, pressed: button::PLAY_PAUSE, buttons: button::PLAY_PAUSE, ..thumb });
        }
        if taken.contains(&"9-he-goes") {
            break;
        }
    }
}

/// Ninety aircraft waiting in layers, all turning the same way, seen by somebody among them.
pub fn crowd(args: &[String]) {
    let (mut stage, mut app, size, folder) = begin(args, false);
    app.start(Begin::Join);
    app.fill_the_sky(90);
    let mut time = 0.0;
    for i in 0..15 * 60 {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, ..slide(0.0) });
        if i >= 15 * 60 - 12 {
            stage.draw(&app.scene());
        }
    }
    keep(&mut stage, &app, size, format!("{folder}/crowd.png"));
}

/// A thumb slid up or down the pad.
fn slide(y: f32) -> DeviceInput {
    DeviceInput { touching: 1, touch: [0.0, y], ..Default::default() }
}
