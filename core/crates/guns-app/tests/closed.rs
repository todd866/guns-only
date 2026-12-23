//! Laps of the runway in the trainer, with every kind of hands.

use guns_app::circuit::{PULL_UP, SLOWEST};
use guns_app::mission::closed::{BANK, GAP, LAPS, Lap, TOUCH};
use guns_app::scripted::{Player, Skill, fly};
use guns_app::{App, Craft, Glass, Go};
use guns_core::units::{FT, KT, NM};
use guns_core::{Device, DeviceInput, JetKind};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

fn begin(device: Device, more: &str) -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), format!("begun yes\nview chase\n{more}").as_bytes(), false);
    if device == Device::Touch {
        app.set_glass(Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
        app.set_shape((844, 390));
    }
    app.fly_to(Go::Closed, &DeviceInput::default());
    assert_eq!(app.wants(), Some(Craft::Swift));
    app.arrives(Craft::Swift, true);
    assert_eq!(app.frame().player.kind, JetKind::Swift);
    app
}

fn say(l: &Lap) {
    println!(
        "  pull {:.0}, slowest {:.0}, gap {:.2}, wheels {:?}, bank {:.0}, sink {:.0}, called {}, out {:?}, touch {:?} ft, around {}, {:.0} s",
        l.pull.unwrap_or(0.0) / KT, l.slowest.unwrap_or(0.0) / KT, l.gap.unwrap_or(0.0) / NM, l.wheels, l.bank.unwrap_or(0.0), l.sink, l.called,
        l.out.map(|(m, h)| ((m / NM * 100.0).round() / 100.0, (h / FT).round())), l.touch.map(|m| (m / FT).round()), l.around, l.took
    );
}

/// Fly it to the end, and how long that took somebody sitting there.
fn flown(device: Device, skill: Skill, easy: bool, wrong: &'static str) -> (App, Vec<Lap>, f64) {
    let mut app = begin(device, if easy { "flying easy" } else { "flying stick" });
    let mut player = Player::new(device, skill);
    (player.easy, player.wrong) = (easy, wrong);
    let mut sat = 0.0;
    let over = fly(&mut app, &mut player, 15.0, |a| {
        sat += 1.0 / 60.0;
        let c = a.run().unwrap().closed().unwrap();
        assert!(a.frame().player.alive, "{device:?} {skill:?} easy {easy} {wrong} at {sat:.0}: {:?} {:?}", c.leg, c.at);
    });
    println!("{device:?} {skill:?} easy {easy} {wrong}: {sat:.0} s");
    let laps = app.run().unwrap().closed().unwrap().laps.clone();
    laps.iter().for_each(say);
    assert!(over && laps.len() >= LAPS, "{over} {}", laps.len());
    (app, laps, sat)
}

#[test]
fn everybody_gets_round_and_round() {
    for (easy, devices) in [(true, &[Device::Pad, Device::Keyboard, Device::Touch, Device::Remote][..]), (false, &[Device::Pad, Device::Keyboard, Device::Touch])] {
        for device in devices {
            for skill in [Skill::First, Skill::Expert] {
                let (_, laps, sat) = flown(*device, skill, easy, "");
                assert_eq!(laps.len(), LAPS);
                // About two minutes each for whoever sits there, and more than that by the clock in the aircraft.
                assert!(sat / 3.0 < 170.0 && laps[0].took > 140.0);
                for l in &laps {
                    assert!(l.pull.unwrap() > PULL_UP - KT && l.slowest.unwrap() > SLOWEST && l.wheels == Some(true) && l.called && !l.around);
                    assert!((GAP[0] - 0.15..GAP[1] + 0.15).contains(&(l.gap.unwrap() / NM)) && l.bank.unwrap() < BANK + 3.0);
                    assert!((TOUCH[0]..TOUCH[1]).contains(&(l.touch.unwrap() / FT)));
                }
            }
        }
    }
}

/// Every mistake is there again half a minute later: no room, then too steep, and then there is nothing for it but to go
/// around, whether he sees that himself or has it done for him. The next lap is none the worse.
#[test]
fn whoever_pulls_too_tight_pays_for_it_in_the_last_turn() {
    for (easy, device) in [(true, Device::Pad), (true, Device::Remote), (true, Device::Keyboard), (false, Device::Pad)] {
        for wrong in ["tight", "around"] {
            let (_, laps, _) = flown(device, Skill::Expert, easy, wrong);
            assert!(laps[0].gap.unwrap() < 0.95 * NM && laps[0].is_too_steep() && laps[0].around, "{device:?} {wrong}");
            assert!(laps[1..].iter().all(|l| !l.around && l.wheels == Some(true)));
        }
    }
}

#[test]
fn whoever_turns_in_late_comes_a_long_way_round_and_whoever_says_nothing_is_asked() {
    let (_, laps, _) = flown(Device::Pad, Skill::Expert, true, "late");
    assert!(laps.iter().all(|l| l.out.unwrap().0 > 1.4 * NM));
    let (_, laps, _) = flown(Device::Remote, Skill::Expert, true, "silent");
    assert!(laps.iter().all(|l| !l.called));
}

/// Nobody touches anything: it goes round by itself, wide, and comes to no harm.
#[test]
fn whoever_does_nothing_comes_to_no_harm() {
    let mut app = begin(Device::Remote, "flying easy");
    let (mut time, mut most) = (1.0, 0);
    for _ in 0..60 * 60 * 8 {
        time += 1.0 / 60.0;
        app.advance(time, &DeviceInput { device: Device::Remote as u32, pads: 1, ..Default::default() });
        assert!(app.frame().player.alive);
        most = most.max(app.run().unwrap().closed().unwrap().laps.len());
    }
    println!("{most} laps");
    assert!(most >= 2);
}
