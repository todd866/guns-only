//! `guns mission push FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote] [first|regular|expert|perfect|nobody] [detail] [SECONDS,...]`
//!
//! Flies the push through the app with a scripted player and keeps what the player sees, so many seconds
//! before everybody goes, or after it for those less than nothing.

use crate::offscreen::Stage;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets};
use guns_core::{Device, DeviceInput};
use guns_render::{Quality, Scene};
use guns_render::guns_world::maps::ALASKA;
use std::time::Instant;

/// `guns mission low|flypast|hold FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote] [first|...] [detail] [SECONDS,...] [HEIGHT]`
///
/// The same for those, by seconds from the beginning, and then the photograph if there is one. HEIGHT is for the
/// low route; `wrong` in its place sends the flypast over the other tent.
pub fn timed(id: &str, args: &[String]) {
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let word = |i: usize, usual: &str| args.get(i).map_or(usual.to_string(), Clone::clone);
    let device = match word(2, "keyboard").as_str() {
        "pad" => Device::Pad,
        "remote" => Device::Remote,
        "touch" => Device::Touch,
        _ => Device::Keyboard,
    };
    let skill = Skill::ALL[["first", "regular", "expert", "perfect"].iter().position(|w| *w == word(3, "regular")).expect("a skill")];
    let quality = if word(4, "1") == "1" { Quality::MAC } else { Quality::TV };
    let moments: Vec<f64> = word(5, "5,40,88,120,150,172,176,180,184").split(',').map(|t| t.parse().expect("seconds")).collect();
    let mut stage = Stage::open(size, quality);
    let map = guns_app::mission::list::find(id).expect("a mission").map;
    let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), map).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let view = std::env::var("GUNS_VIEW").unwrap_or("chase".into());
    // How many rounds against somebody have been won already: `GUNS_WON=2`.
    let won = std::env::var("GUNS_WON").map_or(String::new(), |n| format!("\nbest {id} 0 {n}"));
    let saved = format!("begun yes\nmet speed height ring compass power ground load runway ladder\nview {view}{won}");
    let mut app = App::new(Box::new(ground), saved.as_bytes(), false);
    assert!(app.begin_mission(id));
    app.bring_to_life(stage.land());
    stage.clouds(&app.scene().weather);
    let mut player = Player::new(device, skill);
    player.height = args.get(6).and_then(|h| h.parse().ok());
    player.other_tent = args.get(6).is_some_and(|w| w == "wrong");
    player.wrong = ["slow", "weak", "hard", "leaning", "stops", "early", "fast", "silent", "tight", "late", "around"].into_iter().find(|w| args.get(6).is_some_and(|a| a == w)).unwrap_or("");
    crate::phone(&mut app, device, size);
    let mut time = 1.0;
    let mut left = moments;
    loop {
        let input = player.input(&app, DT);
        time += DT;
        app.advance(time, &input);
        let Some(run) = app.run() else { break };
        let (now, part, age) = (app.frame().time, run.stage, run.age);
        if part == guns_app::mission::Stage::Print {
            if age > 1.5 {
                stage.play(&mut app, 48).save(&format!("{folder}/{id}-photo.png"));
                break;
            }
            continue;
        }
        let Some(at) = left.first().copied() else {
            if args.get(7).is_some() || id != "low" { break } else { continue }
        };
        if now >= at {
            stage.show_life(&mut app);
            // From anywhere: GUNS_EYE is east, height, north, compass heading and climb.
            if let Ok(eye) = std::env::var("GUNS_EYE") {
                let v: Vec<f64> = eye.split(',').map(|v| v.parse().expect("a number")).collect();
                let camera = guns_render::Camera { eye: guns_core::v3(v[0], v[1], v[2]), att: guns_core::Quat::from_heading_pitch_bank(v[3].to_radians(), v[4].to_radians(), 0.0), ..app.scene().camera };
                stage.receive(app.company());
                let scene = guns_render::Scene { camera, ..app.scene() };
                (0..8).for_each(|_| stage.draw(&scene));
                stage.picture(&scene).save(&format!("{folder}/eye-{at:05.1}.png"));
            }
            stage.play(&mut app, 1).save(&format!("{folder}/{id}-{at:05.1}.png"));
            println!("{at} s, {:.0} m up", app.frame().player.agl);
            left.remove(0);
        } else if now > at - LEAD {
            stage.receive(app.company());
            stage.show_life(&mut app);
            stage.draw(&app.scene());
        }
    }
    println!("{:?}", app.record());
}

const DT: f64 = 1.0 / 60.0;
/// Pictures drawn before each that is kept, for the light and the clouds to settle.
const LEAD: f64 = 0.35;

/// What the moment costs: `guns mission push cost`. The eight seconds round everybody going, flown by the app,
/// one frame at a time, with everybody and then with nobody. The difference is what they cost.
fn cost() {
    const AROUND: (f64, f64) = (2.0, -6.0);
    let settings = [
        ("mac-1.00", (2560, 1664), Quality::MAC),
        ("mac-0.60", (2560, 1664), Quality { scale: 0.60, ..Quality::MAC }),
        ("tv-0.50", (3840, 2160), Quality { scale: 0.50, ..Quality::TV }),
    ];
    println!("milliseconds a frame, middle and 99th in a hundred");
    println!("{:9} {:9} {:>7} {:>15} {:>15} {:>15}", "setting", "with", "drawn", "flying", "handing over", "graphics card");
    for (name, size, quality) in settings {
        let mut stage = Stage::open(size, quality);
        let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), &ALASKA).expect("the game's files");
        let ground = stage.load_all(&assets).expect("files that load");
        if name == "mac-1.00" {
            println!("on {}", stage.device_name());
        }
        stage.clouds(&guns_app::when::weather_over(&ALASKA));
        for everybody in [true, false] {
            let mut app = App::new(Box::new(ground.clone()), SAVED, false);
            let mut player = Player::new(Device::Keyboard, Skill::Perfect);
            let (mut time, mut spent) = (1.0, [Vec::new(), Vec::new(), Vec::new()]);
            let mut others = 0;
            while time < 260.0 {
                let input = player.input(&app, DT);
                time += DT;
                let start = Instant::now();
                app.advance(time, &input);
                let flown = Instant::now();
                let Some(left) = app.run().and_then(|r| r.push()).map(|p| p.left()) else { break };
                if left < AROUND.1 {
                    break;
                }
                // Some before the clock starts, for the clouds and the card to settle.
                if left > AROUND.0 + 0.7 {
                    continue;
                }
                let mut frame = app.scene().frame.clone();
                if !everybody {
                    frame.others.clear();
                }
                others = frame.others.len();
                stage.receive(app.company());
                stage.trails(if everybody { app.trails().collect() } else { Vec::new() });
                stage.start(&Scene { frame: &frame, ..app.scene() });
                let handed = Instant::now();
                stage.wait_all();
                if left <= AROUND.0 {
                    for (to, d) in spent.iter_mut().zip([flown - start, handed - flown, handed.elapsed()]) {
                        to.push(d.as_secs_f64() * 1e3);
                    }
                }
            }
            let [flying, handing, card] = spent.map(|mut ms| {
                ms.sort_by(f64::total_cmp);
                let at = |share: f64| ms.get(((ms.len().max(1) - 1) as f64 * share).round() as usize).copied().unwrap_or(f64::NAN);
                format!("{:7.2} {:7.2}", at(0.5), at(0.99))
            });
            println!("{name:9} {:9} {others:7} {flying} {handing} {card}", if everybody { "everybody" } else { "nobody" });
        }
    }
}

/// Somebody who has done all this before, so that nothing is being taught.
const SAVED: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "cost") {
        return cost();
    }
    let folder = args.first().expect("a folder to write");
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let size = crate::size(args.get(1));
    let word = |i: usize, usual: &str| args.get(i).map_or(usual.to_string(), Clone::clone);
    let device = match word(2, "keyboard").as_str() {
        "pad" => Device::Pad,
        "remote" => Device::Remote,
        _ => Device::Keyboard,
    };
    let skill = match word(3, "first").as_str() {
        "regular" => Some(Skill::Regular),
        "expert" => Some(Skill::Expert),
        "perfect" => Some(Skill::Perfect),
        "nobody" => None,
        _ => Some(Skill::First),
    };
    let quality = if word(4, "1") == "1" { Quality::MAC } else { Quality::TV };
    let moments: Vec<f64> = word(5, "208,190,172,120,60,20,2,0,-1,-2,-3.5,-5,-7,-11").split(',').map(|t| t.parse().expect("seconds")).collect();
    let mut stage = Stage::open(size, quality);
    let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), &ALASKA).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let mut app = App::new(Box::new(ground), SAVED, false);
    stage.clouds(&app.scene().weather);
    let mut player = skill.map(|skill| Player::new(device, skill));
    let mut time = 1.0;
    let mut kept = vec![false; moments.len()];
    while kept.contains(&false) && time < 260.0 {
        let input = player.as_mut().map_or(DeviceInput { device: device as u32, pads: 1, ..Default::default() }, |p| p.input(&app, DT));
        time += DT;
        app.advance(time, &input);
        let Some(left) = app.run().and_then(|r| r.push()).map(|p| p.left()) else { break };
        for (at, kept) in moments.iter().zip(&mut kept).filter(|(_, kept)| !**kept) {
            if left <= *at {
                stage.play(&mut app, 1).save(&format!("{folder}/push-{:05.1}.png", 210.0 - at));
                println!("{at} s before");
                *kept = true;
                break;
            } else if left <= at + LEAD {
                stage.receive(app.company());
                stage.trails(app.trails().collect());
                stage.draw(&app.scene());
                break;
            }
        }
    }
    println!("{:?}", app.record());
}
