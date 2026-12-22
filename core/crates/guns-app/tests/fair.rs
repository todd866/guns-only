//! The flypast at the fair, and going round with somebody on the wing before it.

use guns_app::App;
use guns_app::mission::Stage;
use guns_app::scripted::{Player, Skill, fly};
use guns_core::{Device, DeviceInput, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Somebody who has had the first flight.
const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn app(mission: &str) -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), SEEN, false);
    assert!(app.begin_mission(mission));
    app
}

/// Everything that is said, and how it went.
fn flown(app: &mut App, player: &mut Player) -> Vec<String> {
    let mut said: Vec<String> = Vec::new();
    let mut n = 0;
    assert!(fly(app, player, 6.0, |a| {
        n += 1;
        if n % 600 == 0 && std::env::var("TRACE").is_ok() {
            let j = &a.frame().player;
            println!("      {:.0} at {:.0} {:.0} {:.0} agl {:.0} {:.0} kt pace {:.0} heading {:.0} crashes {}", a.frame().time, j.pos.x, j.pos.z, j.pos.y, j.agl, j.cas / 0.5144, a.run().unwrap().flypast().map_or(0.0, |f| f.pace()), j.vel.heading().to_degrees(), a.record().unwrap().crashes);
        }
        if let Some((line, _)) = a.run().unwrap().speech.showing()
            && said.last().is_none_or(|s| !s.ends_with(line.text))
        {
            let f = a.run().unwrap().flypast();
            said.push(format!("{:5.1} {:3.0} {}: {}", a.frame().time, f.map_or(0.0, |f| f.asked()), line.who, line.text));
        }
    }));
    said
}

#[test]
fn whoever_does_as_asked_is_over_the_right_tent_on_the_last_note() {
    for device in [Device::Keyboard, Device::Pad, Device::Remote] {
        for skill in Skill::ALL {
            let mut app = app("flypast");
            let said = flown(&mut app, &mut Player::new(device, skill));
            let r = app.record().unwrap();
            println!("{device:?} {skill:?}: {:.0} medal {} late {:.1} {:?} lowest {:.0}", r.score, r.medal, r.late.unwrap(), r.notes, r.lowest);
            if device == Device::Keyboard && skill == Skill::First {
                println!("{}", said.join("\n"));
            }
            assert!(r.notes.contains(&"right-tent") && r.late.unwrap().abs() < 6.0 && r.medal >= if skill == Skill::First { 2 } else { 3 }, "{device:?} {skill:?} {r:?}");
        }
    }
}

#[test]
fn every_way_she_sings_it_can_be_met() {
    for take in 0..3 {
        let mut app = app("flypast");
        for _ in 0..take {
            flown(&mut app, &mut Player::new(Device::Pad, Skill::Expert));
            // Again.
            press(&mut app, key::ENTER);
        }
        let said = flown(&mut app, &mut Player::new(Device::Pad, Skill::Expert));
        let r = app.record().unwrap();
        println!("take {take}: late {:.1} {:?}\n{}", r.late.unwrap(), r.notes, said.join("\n"));
        assert!(r.late.unwrap().abs() < 2.5, "take {take}: {:?}", r.late);
    }
}

fn press(app: &mut App, keys: u32) {
    let t = 10_000.0 + app.frame().time * 10.0;
    for i in 0..60 {
        let now = if i == 50 { keys } else { 0 };
        app.advance(t + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, keys: now, keys_pressed: now, ..Default::default() });
    }
}

/// Something to be low over: the flag is at the bottom of the picture for as long as the jets are in the sky.
#[test]
fn the_jets_go_up_over_a_flag() {
    for other_tent in [false, true] {
        let mut app = app("flypast");
        let mut player = Player::new(Device::Keyboard, Skill::Regular);
        player.other_tent = other_tent;
        let mut seen = 0;
        for i in 0..60 * 200 {
            let input = player.input(&app, 1.0 / 60.0);
            app.advance(1.0 + f64::from(i) / 60.0, &input);
            let f = app.run().unwrap().flypast().unwrap();
            if f.shot() == 3 {
                break;
            }
            if f.shot() != 2 {
                continue;
            }
            let which = usize::from(other_tent);
            let [east, north, high] = f.show.flags[which];
            let top = f.tents()[which] + guns_core::v3(east, high, north);
            let scene = app.scene();
            // Up the picture, from -1 at the bottom to 1.
            let up = |at: guns_core::V3| {
                let to = scene.camera.att.unrotate(at - scene.camera.eye);
                to.y / to.z / guns_core::math::tan(scene.camera.fov_y * 0.5)
            };
            let (flag, jet) = (up(top), up(app.frame().player.pos));
            assert!((-0.95..-0.15).contains(&flag) && (0.0..0.8).contains(&jet), "{i}: flag {flag:.2} jet {jet:.2}");
            assert!(scene.camera.eye.y > f.tents()[which].y + 1.0);
            seen += 1;
        }
        assert!(seen > 300, "{seen}");
    }
}

#[test]
fn the_other_tent_and_no_tent_end_as_happily() {
    let mut app = app("flypast");
    let mut player = Player::new(Device::Pad, Skill::Expert);
    player.other_tent = true;
    let said = flown(&mut app, &mut player);
    println!("{}", said.join("\n"));
    let r = app.record().unwrap();
    assert!(r.notes.contains(&"wrong-tent") && r.medal <= 1, "{r:?}");
    // Words from outside the repository say it their own way.
    assert!(option_env!("GUNS_STORY").is_some() || said.iter().any(|s| s.contains("big flag")));
    // Hands off, away from it, and flat out.
    for keys in [0, key::RIGHT, key::W | key::LEFT] {
        let mut app = self::app("flypast");
        for i in 0..60 * 220 {
            app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
            if app.run().unwrap().stage == Stage::Done {
                break;
            }
        }
        let r = app.record().unwrap();
        println!("{keys}: {r:?}");
        assert_eq!(app.run().unwrap().stage, Stage::Done);
        assert_eq!(r.crashes, 0);
    }
}

#[test]
fn the_song_never_goes_back_and_waits_for_them() {
    let mut app = app("flypast");
    let (mut last, mut most) = (0.0, 0.0f64);
    fly(&mut app, &mut Player::new(Device::Pad, Skill::Expert), 6.0, |a| {
        let song = a.run().unwrap().flypast().unwrap().song();
        assert!(song >= last && song <= 1.0);
        most = most.max(song - last);
        last = song;
    });
    assert!(most < 1.5 / 60.0 / 106.0 * 2.0, "{most}");
    assert!(last > 0.98);
}

#[test]
fn gentle_hands_keep_him_and_sudden_ones_do_not() {
    let mut shares = Vec::new();
    for skill in [Skill::First, Skill::Regular] {
        for device in [Device::Keyboard, Device::Pad, Device::Remote] {
            let mut app = app("hold");
            let said = flown(&mut app, &mut Player::new(device, skill));
            let r = app.record().unwrap();
            let share = app.run().unwrap().lead().unwrap().share();
            println!("{device:?} {skill:?}: {:.0} medal {} on the wing {share:.2} {:?}", r.score, r.medal, r.notes);
            if device == Device::Pad {
                println!("{}", said.join("\n"));
            }
            shares.push(share);
        }
    }
    assert!(shares[3..].iter().all(|s| *s > 0.8), "{shares:?}");
    assert!(shares[0] < shares[3], "{shares:?}");
}

#[test]
fn every_page_fits_every_window() {
    for mission in ["flypast", "hold"] {
        for device in [Device::Keyboard, Device::Remote] {
            let mut app = app(mission);
            let mut count = 0;
            fly(&mut app, &mut Player::new(device, Skill::First), 6.0, |a| {
                count += 1;
                if count % 29 == 0 {
                    for (w, h) in [(1024, 642), (1920, 1080), (3840, 2160), (900, 560), (1280, 960)] {
                        let [left, top, right, bottom] = a.overlay((w, h)).bounds();
                        assert!(left >= -0.5 && top >= -0.5 && right <= w as f32 + 0.5 && bottom <= h as f32 + 0.5, "{mission} {w}x{h} {device:?} {left} {top} {right} {bottom}");
                    }
                }
            });
        }
    }
}

/// She is heard on the radio until the noses go up, and then by those who stand in front of her, with the jets on top.
#[test]
fn the_singer_is_heard_from_the_jet_and_then_from_the_crowd() {
    let mut app = app("flypast");
    let mut heard = Vec::new();
    assert!(fly(&mut app, &mut Player::new(Device::Pad, Skill::First), 6.0, |a| heard.push(a.heard())));
    // For whoever wants to hear it: see the example `hear` in guns-audio.
    if let Some(file) = std::env::var_os("GUNS_HEARD") {
        std::fs::write(file, heard.iter().flat_map(|h| h.to_array()).flat_map(f32::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    }
    assert!(heard.windows(2).all(|w| w[1].song >= w[0].song && w[1].song - w[0].song < 0.2));
    let there = heard.iter().position(|h| h.stand > 0.0).unwrap();
    assert!(heard[there].song > 97.0 && heard[..there].iter().all(|h| h.crowd == 1.0 && h.over == 0.0));
    assert!(heard[there..].iter().any(|h| h.over > 0.95 && h.stand == 1.0) && heard.last().unwrap().song == 106.0);
    assert!(heard.iter().all(|h| h.many == 0.0));
}
