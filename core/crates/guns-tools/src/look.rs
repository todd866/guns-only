//! `guns look FOLDER [WIDTHxHEIGHT] [loop,turn,barrel,split,valley|all] [desk|tv|phone]`: the same flight seen the old way and as the
//! pilot looks by himself, from the seat and from behind, as strips: the old over the new, seat first. The four fly the same
//! flight to the last bit, or it stops. `guns look - WIDTHxHEIGHT cost` times the widths.

use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets, Go};
use guns_core::math::{cos, wrap_pi};
use guns_core::units::{KT, deg, to_deg, to_kt};
use guns_core::{Device, DeviceInput, JetFrame};
use guns_render::Quality;
use guns_render::guns_world::maps;

const ACROSS: usize = 6;
/// Old and new, from the seat, and then from behind.
const WAYS: [&str; 4] = ["view cockpit\nlook off\nwidth 60", "view cockpit", "view chase\nlook off\nwidth 60", "view chase"];

/// A hand that knows what load and what bank it wants, or how fast to roll.
#[derive(Clone, Copy)]
enum Roll {
    To(f64),
    At(f64),
}

fn hand(jet: &JetFrame, pull: &mut f64, load: f64, roll: Roll, dt: f64) -> DeviceInput {
    *pull = (*pull + 0.35 * (load - jet.g) * dt).clamp(-0.5, 1.0);
    let across = match roll {
        Roll::To(bank) => 1.1 * wrap_pi(bank - jet.att.heading_pitch_bank().2) - 0.25 * jet.rates.x,
        Roll::At(rate) => rate,
    };
    let stick = |v: f64| if v.abs() < 0.01 { 0.0 } else { v.signum() * (0.14 + 0.86 * v.abs()).min(1.0) };
    DeviceInput { device: Device::Pad as u32, pads: 1, left: [stick(across) as f32, -stick(*pull) as f32], triggers: [0.0, 1.0], ..Default::default() }
}

/// What is flown, `t` seconds after it begins: the load and the roll.
fn flown(what: &str, t: f64, jet: &JetFrame) -> (f64, Roll) {
    let level = |bank: f64| (1.0 / cos(bank).max(0.12) - 1.2 * jet.vel.elevation() * 4.0).clamp(1.0, 8.0);
    match what {
        "loop" => (if t < 0.5 { 1.0 } else { 6.0 }, Roll::At(0.0)),
        "turn" => (if t < 0.8 { 1.0 } else { level(deg(80.0)) }, Roll::To(deg(80.0))),
        "barrel" => (if t < 0.4 { 1.0 } else { 3.0 }, Roll::At(if t < 1.0 { 0.0 } else { 0.32 })),
        _ if t < 1.4 => (1.0, Roll::To(deg(179.0))),
        _ => (6.0, Roll::At(0.0)),
    }
}

pub fn run(args: &[String]) {
    let folder = args.first().expect("a folder to write in");
    let size = crate::size(args.get(1));
    let wanted = args.get(2).map_or("all", String::as_str);
    if wanted == "cost" {
        return cost(size);
    }
    std::fs::create_dir_all(folder).expect("the folder should be writable");
    let screen = args.get(3).map_or("desk", String::as_str);
    for what in ["loop", "turn", "barrel", "split", "valley"].into_iter().filter(|w| wanted == "all" || wanted.split(',').any(|a| a == *w)) {
        film(folder, size, what, screen);
    }
}

/// What a wider picture costs: the same second of flight from the seat, drawn at each width, ahead and with the head up in a turn.
fn cost(size: (u32, u32)) {
    const PICTURES: u32 = 150;
    let mut stage = Stage::open(size, Quality::MAC);
    println!("on {}", stage.device_name());
    for (map, go, name) in [(&maps::CANYON, Go::About, "the valley"), (&maps::ALASKA, Go::KnikArm, "over the Knik Arm"), (&maps::ALASKA, Go::Break06, "over Elmendorf")] {
        let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), map).expect("the game's files");
        let ground = stage.load_all(&assets).expect("files that load");
        for (way, turns) in [("look off\nwidth 60", false), ("look off\nwidth 66", false), ("look off\nwidth 78", false), ("look off\nwidth 90", false), ("look off\nwidth 60", true), ("look full\nwidth 78", true)] {
            let mut app = App::new(Box::new(ground.clone()), format!("begun yes\npilot yes\nview cockpit\n{way}").as_bytes(), false);
            app.set_shape(size);
            app.fly_to(go, &DeviceInput::default());
            app.bring_to_life(stage.land());
            stage.clouds(&app.scene().weather);
            let (mut time, mut pull) = (1.0, 0.0);
            let mut frames = |app: &mut App, stage: &mut Stage, n: u32| {
                let began = std::time::Instant::now();
                for _ in 0..n {
                    time += 1.0 / 60.0;
                    let jet = app.frame().player;
                    let (load, roll) = if turns { (5.0, Roll::To(deg(78.0))) } else { (1.0 - 3.0 * jet.vel.elevation(), Roll::To(0.0)) };
                    app.advance(time, &hand(&jet, &mut pull, load, roll, 1.0 / 60.0));
                    stage.show_life(app);
                    stage.draw(&app.scene());
                }
                began.elapsed().as_secs_f64() * 1e3 / f64::from(n)
            };
            frames(&mut app, &mut stage, 120);
            let took = frames(&mut app, &mut stage, PICTURES);
            println!("{name:20} {:32} {took:6.2} ms", format!("{}{}", way.replace('\n', ", "), if turns { ", turning" } else { "" }));
        }
    }
}

fn film(folder: &str, size: (u32, u32), what: &str, screen: &str) {
    let valley = what == "valley";
    let map = if valley { &maps::ALASKA } else { &maps::CANYON };
    let mut stage = Stage::open(size, Quality { scale: 0.7, ..Quality::MAC });
    let assets = Assets::read_with(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").as_ref(), map).expect("the game's files");
    let ground = stage.load_all(&assets).expect("files that load");
    let mut apps = WAYS.map(|way| {
        let mut app = App::new(Box::new(ground.clone()), format!("begun yes\npilot yes\n{way}").as_bytes(), false);
        app.set_shape(size);
        app.set_far(screen == "tv");
        if screen == "phone" {
            crate::phone(&mut app, Device::Touch, size);
        }
        if valley { app.fly_to(Go::Low, &DeviceInput::default()) } else { app.fly_free() }
        app
    });
    stage.clouds(&apps[0].scene().weather);
    let mut player = Player::new(Device::Pad, Skill::Expert);
    let (mut time, mut pull) = (1.0, 0.0);
    let mut strips: [Vec<Picture>; 4] = Default::default();
    let (mut begun, mut last) = (0.0, -9.0);
    let every = match what {
        "loop" => 2.7,
        "turn" | "valley" => 1.6,
        _ => 1.5,
    };
    for n in 0..60 * 200 {
        time += 1.0 / 60.0;
        let jet = apps[0].frame().player;
        // Some speed first.
        let ready = valley || begun > 0.0 || jet.cas > 400.0 * KT;
        begun += if ready { 1.0 / 60.0 } else { 0.0 };
        let input = if valley {
            player.input(&apps[0], 1.0 / 60.0)
        } else if begun < 0.1 {
            hand(&jet, &mut pull, 1.0 - 3.0 * jet.vel.elevation(), Roll::To(0.0), 1.0 / 60.0)
        } else {
            let (load, roll) = flown(what, begun, &jet);
            hand(&jet, &mut pull, load, roll, 1.0 / 60.0)
        };
        for app in &mut apps {
            app.advance(time, &input);
        }
        let first = apps[0].frame().player;
        assert!(apps.iter().all(|a| a.frame().player == first), "{what}: they no longer fly the same flight at {n}");
        let shows = if valley { begun > 8.0 && jet.g > 2.6 } else { begun > 0.6 };
        if shows && begun - last > every {
            last = begun;
            println!("{what} at {begun:.1} s: {:.0} kt, {:.1} G, bank {:.0}, climb {:.0}", to_kt(first.cas), first.g, to_deg(first.att.heading_pitch_bank().2), to_deg(first.vel.elevation()));
            for (app, strip) in apps.iter().zip(&mut strips) {
                // The clouds are drawn a part at a time, and each of the four has a picture of its own to make whole.
                (0..5).for_each(|_| stage.draw(&app.scene()));
                strip.push(stage.picture_under(&app.scene(), &app.overlay(size)));
            }
            if strips[0].len() == ACROSS {
                break;
            }
        }
    }
    let path = format!("{folder}/{what}-{screen}.png");
    let all: Vec<Picture> = strips.into_iter().flatten().collect();
    if all.len() == ACROSS * 4 {
        Picture::grid(&all, ACROSS as u32).save(&path);
        println!("{path}");
    } else {
        println!("{what}: only {} pictures", all.len());
    }
}
