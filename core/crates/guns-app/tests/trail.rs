//! A departure in trail: what the rules say, what comes of keeping them, and what comes of turning when he says
//! "turning".

use guns_app::App;
use guns_app::mission::{Stage, Trail};
use guns_app::scripted::{Player, Skill, fly};
use guns_core::units::NM;
use guns_core::{Device, DeviceInput};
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
    let mut player = Player::new(device, skill);
    player.wrong = wrong;
    let (mut said, mut n): (Vec<String>, _) = (Vec::new(), 0);
    let over = fly(&mut app, &mut player, 6.0, |a| {
        n += 1;
        if n % 180 == 0 && std::env::var("TRACE").is_ok() {
            let (j, o) = (&a.frame().player, &a.frame().others[0]);
            println!("  {:5.1} me {:4.0} kt {:5.0} m {:4.0} hdg {:3.0} bank thr {:.2} ground {} | him {:4.0} kt {:5.0} m {:4.0} hdg | {:.1} nm {:?}", a.frame().time, j.cas / 0.5144, j.pos.y, j.vel.heading().to_degrees(), j.att.heading_pitch_bank().2.to_degrees(), j.throttle, j.on_ground, o.cas / 0.5144, o.pos.y, o.vel.heading().to_degrees(), (o.pos - j.pos).length() / NM, trail(a).due());
        }
        if let Some((line, _)) = a.run().unwrap().speech.showing() {
            let line = format!("{}: {}", line.who, trail(a).filled(line.text));
            if said.last().is_none_or(|s| !s.ends_with(&line)) {
                said.push(format!("{:5.1} {line}", a.frame().time));
            }
        }
    });
    println!("{device:?} {skill:?} {wrong}: {:?} crashes {}\n   {}", trail(&app).flown, app.record().unwrap().crashes, said.join("\n   "));
    assert!(over && app.record().unwrap().crashes == 0);
    (app, said)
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
        for words in ["negative contact", "tied", "visual"] {
            assert!(said.iter().any(|s| s.contains(words)), "{words}");
        }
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
