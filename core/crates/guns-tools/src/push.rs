//! `guns mission push FOLDER [WIDTHxHEIGHT] [keyboard|pad|remote] [first|regular|expert|perfect|nobody] [detail] [SECONDS,...]`
//!
//! Flies the push through the app with a scripted player and keeps what the player sees, so many seconds
//! before everybody goes, or after it for those less than nothing.

use crate::offscreen::Stage;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Assets};
use guns_core::{Device, DeviceInput};
use guns_render::Quality;
use guns_render::guns_world::maps::ALASKA;

const DT: f64 = 1.0 / 60.0;
/// Pictures drawn before each that is kept, for the light and the clouds to settle.
const LEAD: f64 = 0.35;

pub fn run(args: &[String]) {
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
    let mut app = App::new(Box::new(ground), b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase", false);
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
