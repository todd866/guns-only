//! Integration tests for space mode: menu entry, 3D-shooter controls, up-is-up look, stop-on-release, pause, and `--space`.

use guns_app::{App, Go, Page, Plain};
use guns_core::{Device, DeviceInput, button, key};

#[test]
fn fly_to_space_responds_to_shooter_pad_remote_keyboard_and_pause() {
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.advance(0.0, &Default::default());
    app.fly_to(Go::Space, &DeviceInput::default());
    assert!(app.in_space() && app.page() == Page::Flying);

    // Push right stick UP -> pod looks UP; push left stick forward -> moves forward; right trigger fires.
    let start_att = app.space().unwrap().ship.att;
    let start_up = start_att.up();
    let pad_up_and_go = DeviceInput {
        device: Device::Pad as u32,
        pads: 1,
        left: [0.0, 1.0],
        right: [0.0, 1.0],
        triggers: [0.0, 1.0],
        ..Default::default()
    };
    for i in 1..=20 {
        app.advance(f64::from(i) / 60.0, &pad_up_and_go);
    }
    let s = app.space().unwrap();
    assert!(s.ship.att.forward().dot(start_up) > 0.25, "right stick up should pitch pod nose up");
    assert!(s.ship.vel.length() > 5.0, "left stick forward should accelerate pod");
    assert!(!s.shots.is_empty(), "right trigger should fire");

    // Release sticks -> pod stops cleanly instead of drifting.
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for i in 21..=140 {
        app.advance(f64::from(i) / 60.0, &idle);
    }
    assert!(app.space().unwrap().ship.vel.length() < 0.2, "pod should stop when left stick is released");

    // A moves up, B moves down, LB/RB roll.
    let up_axis = app.space().unwrap().ship.att.up();
    let press_a = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::A, ..Default::default() };
    for i in 141..=165 {
        app.advance(f64::from(i) / 60.0, &press_a);
    }
    assert!(app.space().unwrap().ship.vel.dot(up_axis) > 3.0, "A should move pod up");

    // Pause with Escape and verify controls overlay draws without panicking.
    app.advance(3.0, &DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::ESCAPE, ..Default::default() });
    assert_eq!(app.page(), Page::Paused);
    let _ = app.overlay((1280, 720));
}

#[test]
fn time_space_starts_autonomous_path_and_flies_cleanly() {
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.advance(0.0, &Default::default());
    app.time_space();
    assert!(app.in_space());
    assert!(app.space().unwrap().pilot.is_some());
    for i in 1..=300 {
        app.advance(f64::from(i) / 60.0, &DeviceInput::default());
    }
    let s = app.space().unwrap();
    assert!(s.time > 4.5 && s.rock.field(s.ship.pos, 0.0) > 1.0);
}

#[test]
fn space_coop_and_touch_both_use_shooter_controls_with_up_is_up() {
    // 1. Space Co-op: both P1 and P2 join, move on left stick, look up on right stick up, fire on right trigger, stop on release.
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.advance(0.0, &Default::default());
    app.fly_to(Go::SpaceCoop, &DeviceInput::default());
    let p1_join = guns_core::Held {
        id: 1,
        model: 1,
        input: DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() },
    };
    let p2_join = guns_core::Held {
        id: 2,
        model: 1,
        input: DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() },
    };
    app.advance_all(1.0 / 60.0, &[p1_join, p2_join]);
    assert!(app.space().unwrap().pods[1].human, "Pad 2 must join as human pod");

    let p1_go = guns_core::Held {
        id: 1,
        model: 1,
        input: DeviceInput { device: Device::Pad as u32, pads: 2, left: [0.0, 1.0], right: [0.0, 1.0], triggers: [0.0, 1.0], ..Default::default() },
    };
    let p2_go = guns_core::Held {
        id: 2,
        model: 1,
        input: DeviceInput { device: Device::Pad as u32, pads: 2, left: [1.0, 0.0], right: [0.0, 1.0], triggers: [0.0, 1.0], ..Default::default() },
    };
    let up0 = app.space().unwrap().pods[0].ship.att.up();
    let up1 = app.space().unwrap().pods[1].ship.att.up();
    for i in 2..=26 {
        app.advance_all(f64::from(i) / 60.0, &[p1_go, p2_go]);
    }
    let s = app.space().unwrap();
    assert!(s.pods[0].ship.att.forward().dot(up0) > 0.25, "coop P1 right stick up must look up");
    assert!(s.pods[1].ship.att.forward().dot(up1) > 0.25, "coop P2 right stick up must look up");
    assert!(s.pods[0].ship.vel.length() > 5.0 && s.pods[1].ship.vel.length() > 3.0, "coop P1 and P2 left sticks move");
    assert!(s.shots.iter().any(|b| b.owner == 0) && s.shots.iter().any(|b| b.owner == 1), "coop P1 and P2 right triggers fire");
    let p1_idle = guns_core::Held { id: 1, model: 1, input: DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() } };
    let p2_idle = guns_core::Held { id: 2, model: 1, input: DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() } };
    for i in 27..=150 {
        app.advance_all(f64::from(i) / 60.0, &[p1_idle, p2_idle]);
    }
    let s = app.space().unwrap();
    assert!(s.pods[0].ship.vel.length() < 0.2 && s.pods[1].ship.vel.length() < 0.2, "coop P1 and P2 stop when sticks release");

    // 2. Touch (iPhone/iPad) in Space: left thumb moves & stops on release, right thumb looks with up-is-up, right trigger fires.
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.advance(0.0, &Default::default());
    app.fly_to(Go::Space, &DeviceInput::default());
    let up0 = app.space().unwrap().ship.att.up();
    let touch_go = DeviceInput { device: Device::Touch as u32, left: [0.0, 0.8], right: [0.0, 0.8], triggers: [0.0, 1.0], ..Default::default() };
    for i in 1..=24 {
        app.advance(f64::from(i) / 60.0, &touch_go);
    }
    let s = app.space().unwrap();
    assert!(s.ship.att.forward().dot(up0) > 0.25, "touch right thumb up must look up");
    assert!(s.ship.vel.length() > 5.0, "touch left thumb forward must move pod");
    assert!(!s.shots.is_empty(), "touch fire must fire");
    let touch_idle = DeviceInput { device: Device::Touch as u32, ..Default::default() };
    for i in 25..=145 {
        app.advance(f64::from(i) / 60.0, &touch_idle);
    }
    assert!(app.space().unwrap().ship.vel.length() < 0.2, "touch pod must stop when thumb lifts");
}

#[test]
fn link_is_opt_in_and_each_screen_gets_its_own_pilot() {
    let game = || {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.advance(0.0, &Default::default());
        assert_eq!(app.link_id(), 0);
        app.fly_to(Go::MineLink, &Default::default());
        assert_ne!(app.link_id(), 0);
        app
    };
    let (mut mac, mut tv) = (game(), game());
    let start = mac.space().unwrap().pods[1].ship.pos;
    for i in 1..=90 {
        let now = f64::from(i) / 60.0;
        mac.advance(now, &DeviceInput { device: Device::Keyboard as u32, keys: key::W, ..Default::default() });
        if i % 2 == 1 {
            tv.advance(now, &DeviceInput { device: Device::Remote as u32, left: [0.25, 0.0], ..Default::default() });
            assert!(mac.link_receive(true, &tv.link_packet(false, now)));
        }
        assert!(tv.link_receive(false, &mac.link_packet(true, now)));
    }
    let s = mac.space().unwrap();
    assert!((s.pods[1].ship.pos - start).length() > 1.0);
    for (i, pod) in s.pods.iter().enumerate() {
        assert_eq!(pod.ship.pos, tv.space().unwrap().pods[i].ship.pos);
    }
    let _ = tv.overlay((1920, 1080));
    mac.reset_link();
    assert_eq!(mac.space().unwrap().time, 0.0);
    mac.fly_to(Go::SpaceCoop, &Default::default());
    assert_eq!(mac.link_id(), 0);
    assert!(mac.space().unwrap().is_coop());
}

#[test]
fn host_restores_banked_ore_and_guest_never_overwrites_its_own_save() {
    let start = |saved: &[u8]| {
        let mut app = App::new(Box::new(Plain), saved, false);
        app.advance(0.0, &Default::default());
        app.fly_to(Go::MineLink, &DeviceInput::default());
        app
    };
    let mut host = start(b"begun yes\nmine-bank 29\n");
    let mut guest = start(b"begun yes\nmine-bank 6\n");
    for n in 0..3 {
        let t = f64::from(n) / 60.0;
        if n == 1 { host.space_mut().unwrap().pods[0].cargo_ore = 1; }
        if n == 1 { guest.space_mut().unwrap().pods[0].cargo_ore = 1; }
        assert!(host.link_receive(true, &guest.link_packet(false, t)));
        assert!(guest.link_receive(false, &host.link_packet(true, t)));
    }
    assert_eq!(guest.space().unwrap().banked_ore, 30);
    assert_eq!(guest.space().unwrap().contract.unwrap().number, 3);
    let saved = host.unsaved().unwrap();
    assert!(saved.contains("mine-bank 30\n"));
    let mut next = start(saved.as_bytes());
    next.link_packet(true, 0.0);
    assert_eq!(next.space().unwrap().banked_ore, 30);
    assert!(next.space().unwrap().wide_beam);
    guest.reset_link();
    guest.link_packet(true, 0.0);
    assert_eq!(guest.space().unwrap().banked_ore, 6);
}

#[test]
fn opening_shift_with_keyboard_and_sideways_remote() {
    let start = || {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.advance(0.0, &Default::default());
        app.fly_to(Go::MineLink, &DeviceInput::default());
        app
    };
    let (mut mac, mut tv) = (start(), start());
    let mut loaded = [false; 2];
    for frame in 0..1_800 {
        let time = f64::from(frame) / 60.0;
        let drill = (15..45).contains(&frame);
        let keys = if drill { key::SPACE } else if loaded[0] && mac.space().unwrap().pods[0].cargo_ore > 0 { key::S } else if loaded[0] { 0 } else if frame >= 45 { key::W } else { 0 };
        let buttons = if drill { button::CLICK } else if loaded[1] { button::PLAY_PAUSE } else { 0 };
        mac.advance(time, &DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
        if frame % 2 == 0 {
            tv.advance(time, &DeviceInput { device: Device::Remote as u32, buttons, ..Default::default() });
            assert!(mac.link_receive(true, &tv.link_packet(false, time)));
        }
        assert!(tv.link_receive(false, &mac.link_packet(true, time)));
        let s = mac.space().unwrap();
        for (i, pilot) in s.pods.iter().enumerate() {
            loaded[i] |= pilot.cargo_ore == 6;
            if pilot.cargo_ore == 6 { assert_eq!(s.objective_for(i).1, "HOME"); }
            assert_eq!(pilot.ship.pos, tv.space().unwrap().pods[i].ship.pos);
        }
        if s.banked_ore >= 12 { break; }
    }
    let mine = tv.space().unwrap();
    assert_eq!(mine.banked_ore, 12, "loaded {loaded:?}, cargo {:?}, left {}, range {:?}",
        mine.pods.iter().map(|p| p.cargo_ore).collect::<Vec<_>>(), mine.ore_chunks.len(),
        mine.pods.iter().enumerate().map(|(i,p)| (p.ship.pos - mine.objective_for(i).0).length()).collect::<Vec<_>>());
    assert_eq!(loaded, [true; 2]);
    assert!(mac.unsaved().unwrap().contains("mine-bank 12\n"));
}

#[test]
fn silent_link_trial_reaches_the_next_job_with_delayed_guest_input() {
    let start = || {
        let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
        app.advance(0.0, &Default::default());
        app
    };
    let (mut mac, mut tv) = (start(), start());
    let mut pending = Vec::new();
    for frame in 0..1_200 {
        let t = f64::from(frame) / 60.0;
        mac.advance(t, &Default::default());
        let total = mac.link_trial(true);
        if frame % 2 == 0 {
            tv.advance(t, &Default::default());
            assert_eq!(tv.link_trial(false), total);
            if total == 12 { return; }
            if !pending.is_empty() { assert!(mac.link_receive(true, &pending)); }
            pending = tv.link_packet(false, t);
        }
        let batch = mac.link_packet(true, t);
        if !batch.is_empty() { assert!(tv.link_receive(false, &batch)); }
    }
    panic!("trial did not finish: {:?}", mac.space().unwrap().banked_ore);
}

#[test]
fn rejoining_restores_work_before_live_batches_and_never_writes_the_guest_profile() {
    let start=|saved:&[u8]| {
        let mut app=App::new(Box::new(Plain),saved,false);
        app.advance(0.,&Default::default());
        app.fly_to(Go::MineLink,&Default::default());
        app
    };
    let mut mac=start(b"begun yes\n");
    let mut tv=start(b"begun yes\nmine-bank 31\n");
    let mut latest=String::new();
    for frame in 0..2500 {
        let t=f64::from(frame)/60.;
        mac.link_trial(true);
        tv.link_trial(false);
        assert!(mac.link_receive(true,&tv.link_packet(false,t)));
        assert!(tv.link_receive(false,&mac.link_packet(true,t)));
        if let Some(saved)=mac.unsaved() {latest=saved;}
        let s=mac.space().unwrap();
        if s.banked_ore==12 && s.shift.as_ref().unwrap().loaded() {break;}
    }
    let s=mac.space().unwrap();
    assert_eq!(s.banked_ore,12);
    assert!(s.shift.as_ref().unwrap().loaded());
    assert!(latest.contains("\nmine-log ") && latest.len() < 1<<18);
    let before=s.shift.as_ref().unwrap().balance();
    let cuts=s.rock.carve_count();
    assert!(cuts>1 && before.hauler_kg==20 && before.waiting_kg>0);
    let mut mac=start(latest.as_bytes());
    tv.reset_link();
    let mut fragments=0;
    for i in 0..100 {
        let t=f64::from(i)/60.;
        assert!(mac.link_receive(true,&tv.link_packet(false,t)));
        let packet=mac.link_packet(true,t);
        assert!(packet.len()<=512);
        if packet.first()==Some(&0xfe) {
            fragments+=1;
            assert_eq!(tv.space().unwrap().rock.carve_count(),0);
            assert_eq!(mac.space().unwrap().time,0.);
            assert!(tv.link_receive(false,&packet));
            if fragments==1 {
                assert!(!tv.link_receive(false,&packet),"duplicate fragment");
                tv.reset_link();
                assert!(!tv.link_receive(false,&[0xfe,1,0,0]),"missing first fragment");
                assert!(tv.link_receive(false,&packet));
            }
        } else {
            assert!(tv.link_receive(false,&packet));
            break;
        }
    }
    assert!(fragments>=2);
    for game in [&mac,&tv] {
        let s=game.space().unwrap();
        assert_eq!(s.time,0.);
        assert_eq!(s.rock.carve_count(),cuts);
        assert_eq!(s.shift.as_ref().unwrap().balance(),before);
        assert_eq!(s.banked_ore,12);
    }
    for frame in 100..1500 {
        let t=f64::from(frame)/60.;
        assert!(mac.link_receive(true,&tv.link_packet(false,t)));
        assert!(tv.link_receive(false,&mac.link_packet(true,t)));
        assert_eq!(tv.space().unwrap().shift,mac.space().unwrap().shift);
        if mac.space().unwrap().line().unwrap().2==20 {break;}
    }
    let s=mac.space().unwrap();
    assert_eq!(s.line().unwrap().2,20);
    assert_eq!(s.rock.carve_count(),cuts);
    assert_eq!(s.banked_ore,12);
    assert_eq!(s.shift.as_ref().unwrap().lots().len(),7);
    assert!(s.shift.as_ref().unwrap().balance().conserved());
    mac.reset_link();
    mac.link_packet(true,99.);
    assert_eq!(mac.space().unwrap().line().unwrap().2,20);
    tv.reset_link();
    tv.link_packet(true,99.);
    assert_eq!(tv.space().unwrap().banked_ore,31);
    assert_eq!(tv.space().unwrap().rock.carve_count(),0);
}

#[test]
fn time_space_coop_starts_two_panes_with_bench() {
    let mut app = App::new(Box::new(Plain), b"begun yes\n", false);
    app.set_shape((1920, 1080));
    app.advance(0.0, &Default::default());
    app.time_space_coop();
    assert!(app.has_space_bench(), "space bench should be active");
    let s = app.space().expect("space active");
    assert_eq!(s.pods.len(), 2, "time_space_coop should spawn 2 pods");
    assert!(s.pilot.is_some(), "pod 0 should fly the set path");
}
