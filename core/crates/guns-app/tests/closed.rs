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

#[test]
fn runway_padlock_follows_the_perch_and_releases_for_flare_without_flying_the_jet() {
    use guns_core::{V3, button, frame::Leg, key};
    use guns_core::units::to_deg;
    for device in [Device::Keyboard, Device::Pad] {
        let mut watched = begin(device, "view cockpit\nflying easy");
        let mut plain = begin(device, "view cockpit\nflying easy");
        let mut pilot = Player::new(device, Skill::Expert);
        pilot.easy = true;
        let mut samples = [0; 3];
        let mut total = [0; 3];
        let mut started = false;
        let mut released = false;
        let mut most = 0.0_f64;
        for tick in 1..18_000 {
            let mut hands = pilot.input(&plain, 1.0 / 60.0);
            let time = 1.0 + f64::from(tick) / 60.0;
            plain.advance(time, &hands);
            if !started && watched.frame().approach.leg == Leg::Break {
                started = true;
                if device == Device::Keyboard {
                    hands.keys |= key::SHIFT | key::T;
                    hands.keys_pressed |= key::T;
                } else {
                    hands.buttons |= button::B;
                    hands.pressed |= button::B;
                }
            }
            watched.advance(time, &hands);
            let f = watched.frame();
            assert_eq!(f.player, plain.frame().player, "{device:?} at {tick}");
            if !started { continue; }
            let a = f.approach;
            if a.flare || f.player.on_ground {
                if !watched.padlocked() { released = true; break; }
                continue;
            }
            assert!(watched.padlocked(), "{device:?} dropped on {:?} at {tick}", a.leg);
            if a.leg == Leg::Break {
                let rear = to_deg(watched.scene().camera.att.forward().angle_to(f.player.att.forward()));
                assert!(rear < 125.0, "looking into the rear seat at {rear} degrees");
            }
            let n = match a.leg {
                Leg::Downwind => 0,
                Leg::Base => 1,
                Leg::Final => 2,
                _ => continue,
            };
            let camera = watched.scene().camera;
            let aim = a.threshold + V3::from_heading(a.heading, 0.0) * guns_app::runway::AIM;
            let error = to_deg(camera.att.forward().angle_to(aim - camera.eye));
            most = most.max(to_deg(camera.att.forward().angle_to(f.player.att.forward())));
            total[n] += 1;
            if error < 5.0 { samples[n] += 1; }
        }
        println!("{device:?} frames within five degrees {samples:?} of {total:?}, widest look {most:.1}");
        assert!(watched.run().unwrap().closed().unwrap().now.called, "gear call lost on {device:?}");
        assert!(released && most > 65.0);
        for (near, frames) in samples.into_iter().zip(total) {
            assert!(frames > 20 && near * 10 >= frames * 9);
        }
    }
}

#[test]
fn touch_can_lock_and_release_the_runway_from_pause() {
    use guns_app::Page;
    use guns_core::button;
    let mut app = begin(Device::Touch, "flying easy");
    let idle = DeviceInput { device: Device::Touch as u32, ..Default::default() };
    let mut time = 1.0;
    let mut frame = |app: &mut App, input| {
        time += 1.0 / 60.0;
        app.advance(time, &input);
    };
    for _ in 0..20 { frame(&mut app, DeviceInput { touching: 1, left: [0.1, 0.0], ..idle }); }
    for expected in [true, false] {
        app.pause();
        for _ in 0..10 { frame(&mut app, idle); }
        // A tap on each page on the way: the lock is in settings, behind IN THIS GAME.
        for touch in app.taps("padlock") {
            frame(&mut app, DeviceInput { pressed: button::A, touch, ..idle });
        }
        for _ in 0..20 { frame(&mut app, idle); }
        assert_eq!(app.page(), Page::Flying);
        assert_eq!(app.padlocked(), expected);
    }
}

#[test]
fn the_base_call_waits_for_actual_gear_extension_even_with_a_late_selection() {
    use guns_core::{frame::Leg, key};
    let mut app = begin(Device::Keyboard, "view cockpit\nflying stick");
    let mut pilot = Player::new(Device::Keyboard, Skill::Expert);
    pilot.easy = false;
    let (mut selected, mut tried_up, mut tried_moving) = (false, false, false);
    for tick in 1..18_000 {
        let mut hands = pilot.input(&app, 1.0 / 60.0);
        let c = app.run().unwrap().closed().unwrap();
        if c.leg == Leg::Downwind {
            hands.keys &= !key::G;
            hands.keys_pressed &= !key::G;
        }
        let mut attempted = false;
        if c.leg == Leg::Base && c.age > 1.1 {
            let gear = app.frame().player.surfaces.gear;
            if !selected && c.age > 2.0 {
                hands.keys |= key::G;
                hands.keys_pressed |= key::G;
                selected = true;
            }
            if !tried_up && gear == 0.0 || !tried_moving && (0.1..0.8).contains(&gear) {
                tried_up |= gear == 0.0;
                tried_moving |= gear > 0.0;
                assert!(!c.is_due());
                hands.keys_pressed |= key::SPACE;
                attempted = true;
            }
        }
        app.advance(1.0 + f64::from(tick)/60.0, &hands);
        let c = app.run().unwrap().closed().unwrap();
        if attempted { assert!(!c.now.called); }
        if c.now.called {
            assert!(selected && tried_up && tried_moving && app.frame().player.surfaces.gear > 0.99);
            assert_eq!(c.now.wheels, Some(false), "late wheels still count against this lap");
            return;
        }
    }
    panic!("no call after late extension, tried up {tried_up}, tried moving {tried_moving}");
}
