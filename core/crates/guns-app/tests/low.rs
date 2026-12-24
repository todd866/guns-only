//! The low route, flown down the real river and round the real hill.

use guns_app::App;
use guns_app::mission::Stage;
use guns_app::scripted::{Player, Skill, fly};
use guns_core::{Device, DeviceInput, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Somebody who has had the first flight.
const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn app() -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), SEEN, false);
    assert!(app.begin_mission("low"));
    app
}

#[test]
fn every_kind_of_player_gets_home_and_is_photographed() {
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        for skill in Skill::ALL {
            let mut app = app();
            let (mut caught, mut said) = (0, Vec::new());
            let mut goal = "";
            let done = fly(&mut app, &mut Player::new(device, skill), 8.0, |a| {
                let run = a.run().unwrap();
                caught += usize::from(a.frame().gcas.flying && run.stage == Stage::Fly);
                if run.low().unwrap().goal().0 != goal {
                    goal = run.low().unwrap().goal().0;
                    let j = &a.frame().player;
                    println!("   {:5.1} s at {:.0} {:.0}, {:.0} m up: {goal}", a.frame().time, j.pos.x, j.pos.z, j.agl);
                }
                if let Some((line, _)) = run.speech.showing() && said.last() != Some(&line.text) {
                    said.push(line.text);
                }
            });
            let r = app.record().unwrap();
            let photo = &app.run().unwrap().photographs().unwrap().photos[0];
            println!("{device:?} {skill:?}: {:.0} medal {} lowest {:.0} m nearest {:.0} {:?} caught {:.1} s crashes {}\n     {:?} top {:.2} fill {:.2} sun {:.2} lit {}\n     {said:?} {}", r.score, r.medal, r.lowest, r.nearest, r.notes, caught as f64 / 60.0, r.crashes, photo.facts, photo.sight.top, photo.sight.fill, photo.sight.sun_behind, photo.sight.sunlit, photo.caption.text);
            assert!(done && r.crashes == 0, "{device:?} {skill:?}");
            assert!(!r.notes.contains(&"saved") && caught == 0, "nobody takes it from somebody who flies the route");
        }
    }
}

#[test]
fn the_height_he_kept_is_what_is_kept() {
    for (height, note) in [(95.0, "low"), (225.0, "as-told"), (380.0, "right")] {
        let mut app = app();
        let mut player = Player::new(Device::Pad, Skill::Expert);
        player.height = Some(height);
        assert!(fly(&mut app, &mut player, 8.0, |_| {}));
        let r = app.record().unwrap();
        println!("{height}: {:.0} m {:?}", r.lowest, r.notes);
        assert!(r.notes.contains(&note), "{height} {:?} {}", r.notes, r.lowest);
    }
}

#[test]
fn a_jet_that_saves_itself_goes_home() {
    let mut app = app();
    for i in 0..60 * 120 {
        let keys = if app.frame().gcas.flying { 0 } else { key::UP };
        app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        if app.run().unwrap().stage != Stage::Fly {
            break;
        }
    }
    let r = app.record().unwrap();
    println!("{r:?}");
    assert!(r.notes.contains(&"saved") && r.notes.contains(&"low") && r.crashes == 0);
    assert_eq!(app.run().unwrap().photographs().unwrap().photos[0].facts, ["saved"]);
}

#[test]
fn every_page_fits_every_window() {
    for device in [Device::Keyboard, Device::Remote] {
        let mut app = app();
        let mut count = 0;
        fly(&mut app, &mut Player::new(device, Skill::First), 8.0, |a| {
            count += 1;
            if count % 29 == 0 {
                for (w, h) in [(1024, 642), (1920, 1080), (3840, 2160), (900, 560), (1280, 960)] {
                    let [left, top, right, bottom] = a.overlay((w, h)).bounds();
                    assert!(left >= -0.5 && top >= -0.5 && right <= w as f32 + 0.5 && bottom <= h as f32 + 0.5, "{w}x{h} {device:?} {left} {top} {right} {bottom}");
                }
            }
        });
    }
}
