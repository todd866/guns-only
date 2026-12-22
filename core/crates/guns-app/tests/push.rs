//! The push, flown over the real mountains through the same controls as a person has.

use guns_app::mission::Stage;
use guns_app::scripted::{Player, Skill, fly};
use guns_app::{App, Page};
use guns_core::math::wrap_pi;
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, V3, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Somebody who has had the first flight.
const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn ground() -> Arc<Ground> {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    GROUND
        .get_or_init(|| {
            let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
            Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
        })
        .clone()
}

fn app() -> App {
    App::new(Box::new(ground()), SEEN, false)
}

/// The first who is waiting in a turn, and not following the player in.
const FOLLOWED: u32 = 22;

/// Fly it with a function of the time left for hands, on the keyboard.
fn by_hand(app: &mut App, keys: impl Fn(f64) -> u32) {
    for i in 0..60 * 230 {
        let keys = app.run().and_then(|r| r.push()).map_or(0, |p| keys(p.left()));
        app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        if app.run().unwrap().stage == Stage::Done {
            return;
        }
    }
    panic!("it never ended");
}

#[test]
fn every_kind_of_player_is_over_the_lake_as_everybody_goes() {
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        for skill in Skill::ALL {
            let mut app = app();
            let mut nearest = f64::MAX;
            let mut said = Vec::new();
            let mut over = f64::MAX;
            let done = fly(&mut app, &mut Player::new(device, skill), 5.0, |a| {
                let run = a.run().unwrap();
                let p = run.push().unwrap();
                let jet = &a.frame().player;
                if p.left().abs() < 0.02 {
                    over = (p.place() - jet.pos).flat().length();
                }
                for o in a.frame().others.iter().filter(|o| o.id.0 >= 10) {
                    nearest = nearest.min((o.pos - jet.pos).length());
                }
                if let Some((line, _)) = run.speech.showing()
                    && said.last() != Some(&line.text)
                {
                    said.push(line.text);
                }
            });
            for id in 2..5 {
                let f = app.frame();
                let him = f.others.iter().find(|o| o.id.0 == id).unwrap();
                println!("   {id}: {:.0} m away at the end, going {:.0} m/s to {:.0}", (him.pos - f.player.pos).length(), him.vel.length(), f.player.vel.length());
            }
            let r = app.record().unwrap();
            println!("{device:?} {skill:?}: {:.0} medal {} late {:.1} {:?}, {over:.0} m from it; nearest other {nearest:.0} m\n     {said:?}", r.score, r.medal, r.late.unwrap(), r.notes);
            assert!(done);
            assert!(over < 1_500.0, "{over}");
            assert!(r.late.unwrap().abs() < 4.0);
            let wanted = if matches!(skill, Skill::Expert | Skill::Perfect) { 3 } else { 2 };
            assert!(r.medal >= wanted && (wanted == 3 || r.medal < 3), "{device:?} {skill:?}");
            assert!(nearest > 25.0, "{nearest}");
        }
    }
}

#[test]
fn everybody_faces_north_at_the_second_and_then_goes() {
    let mut app = app();
    let mut checked = false;
    let mut start = Vec::new();
    let mut closest = (f64::MAX, 0, 0, 0.0);
    fly(&mut app, &mut Player::new(Device::Pad, Skill::Expert), 5.0, |a| {
        let left = a.run().unwrap().push().unwrap().left();
        // Nobody comes near anybody else on the way, whichever turn he is in.
        let all: Vec<_> = a.frame().others.iter().filter(|o| o.id.0 >= FOLLOWED).collect();
        if (left * 2.0).fract() < 0.03 {
            for (i, x) in all.iter().enumerate() {
                for y in &all[i + 1..] {
                    let apart = (y.pos - x.pos).length();
                    if apart < closest.0 {
                        closest = (apart, x.id.0, y.id.0, left);
                    }
                }
            }
        }
        let others: Vec<_> = a.frame().others.iter().filter(|o| o.id.0 >= FOLLOWED).collect();
        if left > 0.0 && left < 0.02 {
            checked = true;
            assert_eq!(a.frame().others.len(), 89);
            start = others.iter().map(|o| (o.id, o.pos, o.vel.length())).collect();
            for o in &others {
                let off = to_deg(wrap_pi(o.vel.heading() - deg(350.0))).abs();
                assert!(off < 4.0, "{:?} {off}", o.id);
            }
        }
        if left < -5.0 && !start.is_empty() {
            for (id, pos, speed) in start.drain(..) {
                let o = others.iter().find(|o| o.id == id).unwrap();
                assert!((o.pos - pos).dot(V3::from_heading(deg(350.0), 0.0)) > 900.0 && o.vel.length() > speed + 5.0);
            }
        }
    });
    println!("closest {closest:?}");
    assert!(checked && start.is_empty() && closest.0 > 25.0, "{closest:?}");
}

#[test]
fn nobody_can_miss_it() {
    // Hands off; away from it the whole time; as slow and as fast as it goes.
    for (name, keys) in [("nothing", 0), ("left", key::LEFT), ("right", key::RIGHT), ("slow", key::S), ("fast", key::W)] {
        let mut app = app();
        by_hand(&mut app, |left| if left > 20.0 { keys } else { 0 });
        let r = app.record().unwrap();
        println!("{name}: {:.0} late {:.1} {:?}", r.score, r.late.unwrap(), r.notes);
        let jet = &app.frame().player;
        let place = app.run().unwrap().push().unwrap().place();
        assert!((place - jet.pos).flat().length() < 14_000.0, "{name}");
        assert_eq!(app.page(), Page::Viewing);
    }
}

#[test]
fn the_same_hands_arrive_at_the_same_moment() {
    let once = || {
        let mut app = app();
        fly(&mut app, &mut Player::new(Device::Remote, Skill::Regular), 5.0, |_| {});
        (app.record().unwrap().clone(), app.frame().others.iter().map(|o| o.pos).collect::<Vec<_>>())
    };
    assert_eq!(once(), once());
}

#[test]
fn every_page_fits_every_window() {
    let sizes = [(1024, 642), (1920, 1080), (3840, 2160), (900, 560), (1280, 960)];
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        let mut app = app();
        let mut count = 0;
        fly(&mut app, &mut Player::new(device, Skill::First), 5.0, |a| {
            count += 1;
            if count % 23 == 0 {
                for (w, h) in sizes {
                    let [left, top, right, bottom] = a.overlay((w, h)).bounds();
                    assert!(left >= -0.5 && top >= -0.5 && right <= w as f32 + 0.5 && bottom <= h as f32 + 0.5, "{w}x{h} {device:?} {left} {top} {right} {bottom}");
                }
            }
        });
    }
}

/// He comes out of his turn with them, and not beside an empty sky.
#[test]
fn the_player_is_in_the_middle_of_it() {
    for (device, skill) in [(Device::Keyboard, Skill::First), (Device::Remote, Skill::First), (Device::Pad, Skill::Expert)] {
        let mut app = app();
        let mut looked = Vec::new();
        fly(&mut app, &mut Player::new(device, skill), 5.0, |a| {
            let left = a.run().unwrap().push().unwrap().left();
            for (i, at) in [-1.0, -3.0, -5.0, -7.0, -9.0, -11.0].into_iter().enumerate() {
                if left > at || looked.len() != i {
                    continue;
                }
                let me = &a.frame().player;
                println!("   {left:.1}: {:.0} kt, {:.0} m up, heading {:.0}, bank {:.0}", me.cas / 0.5144, me.pos.y, me.vel.heading().to_degrees(), me.att.heading_pitch_bank().2.to_degrees());
                let ahead = V3::from_heading(deg(350.0), 0.0);
                let mut seen = 0;
                for o in a.frame().others.iter() {
                    let to = o.pos - me.pos;
                    let (right, up, on) = (to.dot(V3::UP.cross(ahead)), to.y, to.dot(ahead));
                    if o.id.0 < 5 || o.id.0 < 38 && (o.id.0 - 10).is_multiple_of(4) {
                        print!("{}:{right:.0}/{up:.0}/{on:.0} ", o.id.0);
                    }
                    seen += u32::from((-60.0..2_500.0).contains(&on) && right.abs() < 0.46 * (on + 98.0) && (-0.16..0.35).contains(&(up / (on + 98.0))));
                }
                println!("{device:?} {skill:?} {at}: {seen} in the picture within 2,500 m");
                looked.push(seen);
            }
        });
        assert!(looked.len() == 6 && looked[2..].iter().all(|n| *n >= 25), "{looked:?}");
    }
}

/// Somebody in the other country asks for it: the shell is told which land to bring, and it begins there.
#[test]
fn it_waits_for_its_own_country() {
    use guns_render::guns_world::maps::{ALASKA, CANYON};
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let mut app = App::new(Box::new(Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())), SEEN, false);
    let keyboard = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    (0..5).for_each(|i| _ = app.advance(1.0 + f64::from(i) / 60.0, &keyboard));
    assert!(app.bound_for().is_none() && app.run().unwrap().photographs().is_some());
    assert!(app.begin_mission("push"));
    assert!(app.bound_for() == Some(&ALASKA) && ALASKA != CANYON);
    (0..90).for_each(|i| _ = app.advance(2.0 + f64::from(i) / 60.0, &keyboard));
    app.land_arrives(Box::new(ground()));
    assert!(app.bound_for().is_none() && app.run().unwrap().push().is_some());
    assert_eq!(app.frame().others.len(), 89);
}
