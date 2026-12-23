//! A departure in trail: what the rules say, what comes of keeping them, and what comes of turning when he says
//! "turning".

use guns_app::App;
use guns_app::mission::{Stage, Trail};
use guns_app::scripted::{Player, Skill, fly};
use guns_core::units::NM;
use guns_core::{Device, DeviceInput, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

const SEEN: &[u8] = b"begun yes\nmet speed height ring compass power ground load runway ladder\nview chase";

fn app() -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), SEEN, false);
    assert!(app.begin_mission("trail"));
    app
}

fn trail(app: &App) -> &Trail {
    app.run().unwrap().trail().unwrap()
}

fn flown(device: Device, skill: Skill, wrong: &'static str) -> (App, Vec<String>) {
    let mut app = app();
    let said = to_the_end(&mut app, device, skill, wrong);
    (app, said)
}

fn to_the_end(app: &mut App, device: Device, skill: Skill, wrong: &'static str) -> Vec<String> {
    let mut player = Player::new(device, skill);
    player.wrong = wrong;
    let (mut said, mut n): (Vec<String>, _) = (Vec::new(), 0);
    let over = fly(app, &mut player, 6.0, |a| {
        n += 1;
        if n % 180 == 0 && std::env::var("TRACE").is_ok() {
            let (j, o) = (&a.frame().player, &a.frame().others[0]);
            println!("  {:5.1} me {:4.0} kt {:5.0} m {:4.0} hdg {:3.0} bank thr {:.2} ground {} | him {:4.0} kt {:5.0} m {:4.0} hdg | {:.1} nm {:?}", a.frame().time, j.cas / 0.5144, j.pos.y, j.vel.heading().to_degrees(), j.att.heading_pitch_bank().2.to_degrees(), j.throttle, j.on_ground, o.cas / 0.5144, o.pos.y, o.vel.heading().to_degrees(), (o.pos - j.pos).length() / NM, trail(a).due());
        }
        if let Some((line, _)) = a.run().unwrap().speech.showing() {
            let line = format!("{}: {}", line.who, trail(a).filled(line.text));
            if said.last().is_none_or(|s| !s.ends_with(&line)) {
                // What he reads out is what is on the glass before him, to the nearest ten degrees.
                if line.starts_with("YOU") && line.contains("thousand") {
                    let nose = trail(a).compass(a.frame().player.att.forward().heading());
                    let ten = (nose / 10.0).round() as usize % 36;
                    let words = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
                    let near = [ten + 35, ten, ten + 1].map(|t| if t % 36 == 0 { 36 } else { t % 36 }).map(|t| format!("{} {} zero", words[t / 10], words[t % 10]));
                    assert!(line.contains(&near[1]) || (nose / 10.0).fract() > 0.35 && (nose / 10.0).fract() < 0.65 && near.iter().any(|n| line.contains(n)), "{line} at {nose:.1}");
                }
                said.push(format!("{:5.1} {line}", a.frame().time));
            }
        }
    });
    println!("{device:?} {skill:?} {wrong}: {:?} crashes {}\n   {}", trail(app).flown, app.record().unwrap().crashes, said.join("\n   "));
    assert!(over && app.record().unwrap().crashes == 0);
    said
}

#[test]
fn who_waits_before_he_turns_is_where_the_rules_put_him() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote] {
        let (app, said) = flown(device, Skill::Regular, "");
        let (f, r) = (&trail(&app).flown, trail(&app).rules);
        let (behind, left) = f.behind.unwrap();
        assert!((f.interval.unwrap() - r.interval).abs() < 3.0 && (f.turned.unwrap() - r.interval).abs() < 3.0, "{f:?}");
        assert!((r.miles[0]..r.miles[1] + 0.2).contains(&(behind / NM)) && left.abs() < 0.4 * NM, "{f:?}");
        assert!(f.bank < 31.0 && f.apart.unwrap() > 304.0, "{f:?}");
        assert_eq!(f.calls.0, f.calls.1);
        for words in ["negative contact", "visual"] {
            assert!(said.iter().any(|s| s.contains(words)), "{words}");
        }
        // His sensors have him first, or not at all.
        let at = |words: &str| said.iter().position(|s| s.contains(words));
        assert!(at("tied").is_none_or(|tied| Some(tied) < at("visual")));
        // Once he has him nobody has anything to say until they see each other.
        assert!(!said.iter().any(|s| s.contains("ahead of you")));
    }
}

/// Nobody makes him wait. He finds out from the numbers, and his leader puts it right.
#[test]
fn who_turns_when_his_leader_says_so_is_somewhere_else() {
    let (app, _) = flown(Device::Pad, Skill::Expert, "early");
    let (behind, left) = trail(&app).flown.behind.unwrap();
    assert!(behind / NM < 1.0 && left.abs() / NM > 1.2, "{:.1} {:.1}", behind / NM, left / NM);

    let (app, said) = flown(Device::Pad, Skill::Expert, "fast");
    assert!(trail(&app).flown.behind.unwrap().0 < 0.0);
    let at = |words: &str| said.iter().position(|s| s.contains(words)).unwrap_or_else(|| panic!("{words}"));
    assert!(at("I'm ahead of you") < at("maintain") && at("maintain") < at("request block"));
    let (level, other) = trail(&app).levels.unwrap();
    assert!(level.abs_diff(other) >= 1);
}

#[test]
fn whoever_says_nothing_or_does_nothing_comes_to_no_harm() {
    let (app, _) = flown(Device::Keyboard, Skill::Regular, "silent");
    assert_eq!(trail(&app).flown.calls.0, 0);
    let mut app = self::app();
    for i in 0..60 * 300 {
        app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { device: Device::Keyboard as u32, ..Default::default() });
    }
    assert_eq!((app.run().unwrap().stage, app.record().unwrap().crashes), (Stage::Done, 0));
}

/// Once the turn has been seen, it is what is worth trying again, and it is only seconds away.
#[test]
fn again_begins_just_before_he_turns() {
    let (mut app, _) = flown(Device::Keyboard, Skill::Regular, "early");
    let none = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let mut time = 1_000.0;
    let mut press = |app: &mut App, keys: u32| {
        for keys_pressed in [keys, 0, 0] {
            time += 1.0 / 60.0;
            app.advance(time, &DeviceInput { keys: keys_pressed, keys_pressed, ..none });
        }
    };
    (0..60).for_each(|_| press(&mut app, 0));
    press(&mut app, key::ENTER);
    assert_eq!(app.run().unwrap().stage, Stage::Fly);
    assert!(!app.frame().player.on_ground && trail(&app).since_lead_turned().is_none());
    let mut waited = 0;
    while trail(&app).since_lead_turned().is_none() {
        press(&mut app, 0);
        waited += 1;
    }
    assert!((3 * 20..10 * 20).contains(&waited), "{} s", f64::from(waited) / 20.0);
    // And from there it comes out as it does from the runway.
    let mut again = self::app();
    let _ = to_the_end(&mut again, Device::Pad, Skill::Regular, "early");
    (0..60).for_each(|_| press(&mut again, 0));
    press(&mut again, key::ENTER);
    to_the_end(&mut again, Device::Pad, Skill::Regular, "");
    let (f, r) = (&trail(&again).flown, trail(&again).rules);
    let (behind, left) = f.behind.unwrap();
    assert!((r.miles[0]..r.miles[1] + 0.2).contains(&(behind / NM)) && left.abs() < 0.5 * NM, "{f:?}");
}
