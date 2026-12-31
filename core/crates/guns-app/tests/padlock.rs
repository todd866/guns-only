//! Padlock view: tap A on a pad (or tap Play/Pause on the Apple TV remote, or T on keys) to lock onto
//! the other aircraft, tap again to let go, with an off-screen arrow pointing to him when out of view.

use guns_app::{App, Go, Plain};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button, key};

fn dogfight_app(view: &str) -> App {
    let mut app = App::new(Box::new(Plain), format!("begun yes\nflying stick\nview {view}\n").as_bytes(), false);
    app.set_shape((1920, 1080));
    app.fly_to(Go::Dogfight, &DeviceInput::default());
    app
}

fn step(app: &mut App, t: &mut f64, frames: u32, input: DeviceInput) {
    for i in 0..frames {
        *t += 1.0 / 60.0;
        let in_frame = DeviceInput {
            pressed: if i == 0 { input.pressed } else { 0 },
            keys_pressed: if i == 0 { input.keys_pressed } else { 0 },
            ..input
        };
        app.advance(*t, &in_frame);
    }
}

/// Tap A locks on and turns the pilot's head well past the normal 15-degree glance to keep the enemy in view;
/// tap A again releases padlock and the view returns ahead.
#[test]
fn pad_tap_a_toggles_padlock_and_tracks_off_nose() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    step(&mut app, &mut t, 5, idle);
    assert!(!app.padlocked());

    // Fly straight past the merge so the opponent ends up well abeam / behind (> 60 degrees off the nose).
    step(&mut app, &mut t, 60 * 5, idle);
    let him = app.dogfight().other().expect("opponent is flying").jet().pos;
    let me = app.frame().player;
    let off_nose = me.att.forward().angle_to((him - me.pos).unit());
    assert!(off_nose > deg(45.0), "expected opponent well off nose after pass, got {:.1} deg", off_nose.to_degrees());

    // Without padlock, cockpit camera stays near the nose (within ~20 deg).
    let cam_before = app.scene().camera.att.forward();
    let look_before = cam_before.angle_to(me.att.forward());
    assert!(look_before < deg(25.0), "without padlock camera should stay near nose, was {:.1} deg", look_before.to_degrees());

    // Tap A: padlock engages and camera swings toward the opponent well past 25 deg.
    step(&mut app, &mut t, 1, DeviceInput { buttons: button::A, pressed: button::A, ..idle });
    assert!(app.padlocked(), "tap A must engage padlock");
    step(&mut app, &mut t, 60, idle);
    let me = app.frame().player;
    let him = app.dogfight().other().unwrap().jet().pos;
    let to_him = (him - me.pos).unit();
    let cam_locked = app.scene().camera.att.forward();
    assert!(cam_locked.angle_to(me.att.forward()) > deg(25.0), "padlocked camera must turn past the 15-deg glance");
    assert!(cam_locked.angle_to(to_him) < me.att.forward().angle_to(to_him), "padlocked camera must point closer to him");

    // Tap A again: padlock lets go and camera swings back toward straight ahead.
    step(&mut app, &mut t, 1, DeviceInput { buttons: button::A, pressed: button::A, ..idle });
    assert!(!app.padlocked(), "second tap A must release padlock");
    step(&mut app, &mut t, 90, idle);
    let me = app.frame().player;
    let cam_after = app.scene().camera.att.forward();
    assert!(cam_after.angle_to(me.att.forward()) < deg(25.0), "unlocked camera must return near nose");
}

/// On the Apple TV remote, a quick tap of Play/Pause toggles padlock on and off, while holding Play/Pause slows
/// the jet without toggling padlock.
#[test]
fn remote_tap_play_pause_toggles_padlock_and_hold_slows() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Remote as u32, ..Default::default() };
    step(&mut app, &mut t, 10, idle);
    assert!(!app.padlocked());

    // Quick tap (< 0.28 s) on Play/Pause: toggles padlock ON on release.
    step(&mut app, &mut t, 5, DeviceInput { buttons: button::PLAY_PAUSE, pressed: button::PLAY_PAUSE, ..idle });
    step(&mut app, &mut t, 2, idle);
    assert!(app.padlocked(), "quick tap of Play/Pause on Apple TV remote must engage padlock");

    // Holding Play/Pause for 0.5 s slows the jet and does NOT release padlock.
    step(&mut app, &mut t, 30, DeviceInput { buttons: button::PLAY_PAUSE, pressed: button::PLAY_PAUSE, ..idle });
    assert!(app.frame().player.throttle < 0.2, "holding Play/Pause must still slow the jet");
    step(&mut app, &mut t, 2, idle);
    assert!(app.padlocked(), "holding Play/Pause must not toggle padlock off");

    // Another quick tap releases padlock.
    step(&mut app, &mut t, 4, DeviceInput { buttons: button::PLAY_PAUSE, pressed: button::PLAY_PAUSE, ..idle });
    step(&mut app, &mut t, 2, idle);
    assert!(!app.padlocked(), "second quick tap of Play/Pause must release padlock");
}

/// Keyboard T also toggles padlock cleanly when no tower is active.
#[test]
fn keyboard_t_toggles_padlock() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    step(&mut app, &mut t, 10, idle);
    step(&mut app, &mut t, 1, DeviceInput { keys: key::T, keys_pressed: key::T, ..idle });
    assert!(app.padlocked());
    step(&mut app, &mut t, 1, DeviceInput { keys: key::T, keys_pressed: key::T, ..idle });
    assert!(!app.padlocked());
}

/// Pausing clears the sight behind the menu. The same air data returns on resume.
#[test]
fn pause_keeps_flight_marks_out_of_the_menu() {
    use guns_app::Page;
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let escape = DeviceInput { keys: key::ESCAPE, keys_pressed: key::ESCAPE, ..idle };
    let width = |app: &App| {
        let [l,_,r,_] = app.overlay((1920,1080)).text_bounds();
        r-l
    };
    step(&mut app, &mut t, 10, idle);
    assert!(width(&app) > 960.0);
    step(&mut app, &mut t, 1, escape);
    step(&mut app, &mut t, 3, idle);
    assert_eq!(app.page(), Page::Paused);
    assert!(width(&app) <= 640.0, "air data behind the menu");
    step(&mut app, &mut t, 1, escape);
    step(&mut app, &mut t, 3, idle);
    assert_eq!(app.page(), Page::Flying);
    assert!(width(&app) > 960.0);
}

/// When the opponent is off screen (behind or high above), the overlay draws the off-screen arrow and PADLOCK label
/// cleanly inside the screen bounds.
#[test]
fn off_screen_arrow_stays_on_screen_when_locked() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    step(&mut app, &mut t, 60 * 5, idle);
    step(&mut app, &mut t, 1, DeviceInput { buttons: button::A, pressed: button::A, ..idle });
    step(&mut app, &mut t, 5, idle);
    let o = app.overlay((1920, 1080));
    let [l, top, r, bot] = o.bounds();
    assert!(l >= 0.0 && top >= 0.0 && r <= 1920.0 && bot <= 1080.0, "out of bounds: [{l}, {top}, {r}, {bot}]");
}

#[test]
fn the_second_hand_can_open_and_close_the_flight_guide() {
    use guns_core::Held;
    let mut app = dogfight_app("cockpit");
    let mut t = 0.0;
    let keyboard = |keys| DeviceInput { device: Device::Keyboard as u32, keys, keys_pressed: keys, ..Default::default() };
    let pad = |buttons, pressed| DeviceInput { device: Device::Pad as u32, pads: 1, buttons, pressed, ..Default::default() };
    let frame = |app: &mut App, t: &mut f64, first: DeviceInput, second: Option<DeviceInput>| {
        *t += 1.0 / 60.0;
        let mut held = vec![Held { id: 1, model: 1, input: first }];
        if let Some(input) = second { held.push(Held { id: 2, model: guns_core::UNSURE | 2, input }); }

        app.advance_all(*t, &held);
    };

    frame(&mut app, &mut t, keyboard(key::RIGHT), None);
    // The pad joins the still-solo flight, leaving the invitation on screen.
    frame(&mut app, &mut t, keyboard(0), Some(pad(button::OPTIONS, button::OPTIONS)));
    assert_eq!((app.couch().people(), app.page()), (2, guns_app::Page::Flying));
    frame(&mut app, &mut t, keyboard(0), Some(pad(0, 0)));

    // Seat 1 asks for the guide. OPTIONS plus RB must not leak gunfire to the pilot.
    let before = app.frame().player;
    frame(&mut app, &mut t, keyboard(0), Some(pad(button::OPTIONS | button::RB, button::OPTIONS | button::RB)));
    assert_eq!((app.page(), app.chooser(), app.device()), (guns_app::Page::Paused, 1, Device::Pad));
    assert!(app.diagram_view().by_place, "seat 1's positional controller should drive the guide");
    assert_eq!((app.padlocked(), app.frame().player.ammo, app.frame().player.pos), (false, before.ammo, before.pos));

    // Release, then press OPTIONS plus RB again. The second hand must resume without changing flight state.
    frame(&mut app, &mut t, keyboard(0), Some(pad(0, 0)));
    frame(&mut app, &mut t, keyboard(0), Some(pad(button::OPTIONS | button::RB, button::OPTIONS | button::RB)));
    assert_eq!(app.page(), guns_app::Page::Flying);
    assert_eq!((app.padlocked(), app.frame().player.ammo), (false, before.ammo));

    // If the requesting pad disappears while the guide is open, the original keyboard owner
    // can still close it; the guide must not strand the flight on a lost chooser.
    frame(&mut app, &mut t, keyboard(0), Some(pad(0, 0)));
    frame(&mut app, &mut t, keyboard(0), Some(pad(button::OPTIONS, button::OPTIONS)));
    assert_eq!(app.page(), guns_app::Page::Paused);
    frame(&mut app, &mut t, keyboard(key::H), None);
    assert_eq!(app.page(), guns_app::Page::Flying);
}

#[test]
fn joining_a_hold_mid_press_does_not_lock_on_release() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Remote as u32, ..Default::default() };
    step(&mut app, &mut t, 10, idle);
    step(&mut app, &mut t, 3, DeviceInput { buttons: button::PLAY_PAUSE, ..idle });
    step(&mut app, &mut t, 2, idle);
    assert!(!app.padlocked());
}

#[test]
fn optical_look_yields_to_padlock_and_recenter() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    step(&mut app, &mut t, 10, idle);
    app.head_pose(0.05, 0.0, false);
    for _ in 0..20 {
        app.head_pose(0.5, 0.02, false);
        step(&mut app, &mut t, 1, idle);
    }
    let off = |app: &App| app.scene().camera.att.forward().angle_to(app.frame().player.att.forward());
    assert!(off(&app) > deg(100.0));
    // Looking behind the wing must not take away either air-data column.
    let [left, top, right, bottom] = app.overlay((1920, 1080)).text_bounds();
    assert!(left < 550.0 && right > 1370.0 && top > 0.0 && bottom < 540.0,
        "missing or misplaced air data during a shoulder check: {left} {top} {right} {bottom}");
    let tap = DeviceInput { keys: key::T, keys_pressed: key::T, ..idle };
    step(&mut app, &mut t, 1, tap);
    assert!(app.padlocked());
    assert!(off(&app) < deg(25.0));
    app.head_pose(0.0, 0.0, true);
    step(&mut app, &mut t, 2, idle);
    step(&mut app, &mut t, 1, tap);
    app.head_pose(0.5, 0.02, false);
    assert!(!app.padlocked());
    assert!(off(&app) < deg(25.0));
}

#[test]
fn a_stray_face_after_a_dropout_cannot_pull_the_view_away() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let off = |app: &App| app.scene().camera.att.forward().angle_to(app.frame().player.att.forward());
    step(&mut app, &mut t, 10, idle);
    app.head_pose(0.08, -0.1, false);
    step(&mut app, &mut t, 60, idle);
    app.head_pose(-0.49, -0.1, false);
    step(&mut app, &mut t, 3, idle);
    println!("one stray reading, off nose {:.1} degrees", off(&app).to_degrees());
    assert!(off(&app) < deg(2.0));
    // A conflicting sample is a new candidate. The next one confirms it.
    app.head_pose(0.61, -0.1, false);
    step(&mut app, &mut t, 2, idle);
    assert!(off(&app) < deg(2.0));
    for i in 0..30 {
        if i % 2 == 0 { app.head_pose(0.62, -0.1, false); }
        step(&mut app, &mut t, 1, idle);
        if i == 0 {
            println!("first frame on recovery, off nose {:.1} degrees", off(&app).to_degrees());
            assert!(off(&app) > deg(1.0) && off(&app) < deg(12.0));
        }
    }
    assert!(off(&app) > deg(145.0));
    step(&mut app, &mut t, 90, idle);
    assert!(off(&app) < deg(2.0));
}

#[test]
fn look_through_the_glass_scan_while_pulling_and_return_to_the_same_flight() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut looking = dogfight_app("cockpit\nfight-cockpit on");
        let mut forward = dogfight_app("cockpit\nfight-cockpit on");
        let phone = device == Device::Touch;
        let size = if phone { (1704,786) } else { (1920,1080) };
        if phone {
            for app in [&mut looking, &mut forward] {
                app.set_shape(size);
                app.set_glass(Some(guns_app::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }));
            }
        }
        let mut t = 1.0;
        let mut furthest = 0.0_f64;
        let mut widest = 0.0_f64;
        let mut load = 0.0_f64;
        for i in 0..125 {
            let mut input = DeviceInput { device: device as u32, pads: u32::from(device == Device::Pad), ..Default::default() };
            if (10..75).contains(&i) {
                if device == Device::Keyboard { input.keys = key::DOWN; } else { input.left[1] = -1.0; }
            }
            if (10..28).contains(&i) {
                if device == Device::Keyboard { input.keys |= key::RIGHT; } else { input.left[0] = 0.6; }
            }
            t += 1.0/60.0;
            forward.advance(t, &input);
            if (15..80).contains(&i) {
                if device == Device::Keyboard { input.keys |= key::L; } else { input.right[0] = 1.0; }
            }
            looking.advance(t, &input);
            assert_eq!(looking.frame().player, forward.frame().player);
            let jet = looking.frame().player;
            let cam = looking.scene().camera;
            let angle = cam.att.forward().angle_to(jet.att.forward()).to_degrees();
            let width = cam.fov_y.to_degrees();
            if i == 8 || i == 124 {
                let normal = if phone { 39.0 } else { 42.0 };
                assert!(angle < 2.0 && (width-normal).abs() < 0.1, "{device:?} {i} {angle} {width}");
                let overlay = looking.overlay(size);
                let (mut left, mut right) = (size.0 as f32, 0.0_f32);
                for ([x,_,u,_],_,_) in overlay.projected_lines() {
                    left = left.min(x.min(u));
                    right = right.max(x.max(u));
                }
                let share = (right-left)/size.0 as f32;
                println!("{device:?} picture {i}, HUD {:.1}% of screen width", 100.0*share);
                assert!(share > if phone { 0.31 } else { 0.35 });
            }
            if angle > 45.0 { load = load.max(jet.g); }
            furthest = furthest.max(angle);
            widest = widest.max(width);
        }
        println!("{device:?} looked {furthest:.1} deg, field {widest:.1} deg, pulled {load:.1} G");
        assert!(furthest > 120.0 && widest > if phone { 65.0 } else { 75.0 });
        assert!(load > 5.0);
    }
}

/// Replay the same crossing as the Metal capture. The other aircraft should stay
/// near the centre, including at the fastest part of the merge.
#[test]
fn tracks_through_the_merge_and_back_to_the_nose() {
    let mut app = dogfight_app("cockpit");
    let mut t = 0.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let toggle = DeviceInput { keys: key::T, keys_pressed: key::T, ..idle };
    step(&mut app, &mut t, 205, idle);
    step(&mut app, &mut t, 1, toggle);
    let mut worst = 0.0_f64;
    for i in 206..390 {
        step(&mut app, &mut t, 1, idle);
        if i < 238 { continue; }
        let cam = app.scene().camera;
        let target = app.dogfight().other().unwrap().jet().pos;
        let error = cam.att.forward().angle_to((target - cam.eye).unit());
        worst = worst.max(error);
    }
    println!("Maximum error during the crossing {:.1} degrees", worst.to_degrees());
    assert!(worst < deg(12.0));
    step(&mut app, &mut t, 1, toggle);
    step(&mut app, &mut t, 90, idle);
    let forward = app.frame().player.att.forward();
    assert!(app.scene().camera.att.forward().angle_to(forward) < deg(16.0));
}

#[test]
fn phone_padlock_keeps_the_strip_readable_while_rolling_through_the_pass() {
    for (display, edges) in [((852,393), [59.0,0.0,59.0,21.0]), ((393,852), [0.0,59.0,0.0,34.0])] {
        let mut app = dogfight_app("cockpit");
        app.set_shape(display);
        app.set_glass(Some(guns_app::Glass { tall: display.1 as f32, edges }));
        let mut time = 0.0;
        let idle = DeviceInput { device: Device::Touch as u32, ..Default::default() };
        step(&mut app, &mut time, 160, idle);
        let lock = DeviceInput { triggers: [1.0,0.0], ..idle };
        step(&mut app, &mut time, 1, lock);
        let mut aft = false;
        for i in 0..240 {
            let roll = if (105..132).contains(&i) { 0.65 } else { 0.0 };
            step(&mut app, &mut time, 1, DeviceInput { left: [roll,0.0], ..idle });
            assert!(app.padlocked());
            let cam = app.scene().camera;
            aft |= cam.att.forward().dot(app.frame().player.att.forward()) < -0.5;
            if i % 10 != 0 { continue; }
            let overlay = app.overlay(display);
            let [l,t,r,b] = overlay.text_bounds();
            assert!(l >= edges[0] && t >= edges[1] && r <= display.0 as f32 - edges[2] && b <= display.1 as f32 - edges[3], "{display:?} {:?}", overlay.text_bounds());
            assert!(overlay.smallest_text() >= 9.9, "{display:?} {}", overlay.smallest_text());
        }
        assert!(aft);
        assert!(app.frame().player.att.right().y.abs() > 0.25);
        step(&mut app, &mut time, 1, lock);
        assert!(!app.padlocked());
    }
}

/// Track an opening pass, then let go with the other jet behind us.
#[test]
fn release_restores_the_sight_after_a_pass() {
    for hz in [30, 60, 120] {
        let mut app = dogfight_app("cockpit");
        app.set_shape((852, 393));
        app.set_glass(Some(guns_app::Glass { tall: 393.0, edges: [59.0, 0.0, 59.0, 21.0] }));
        let mut normal = 0.0;
        let mut peak = 1.0_f64;
        let mut closest = f64::MAX;
        let mut at_pass = 0.0;
        let mut recovered = None;
        let release = hz * 7;
        for i in 0..=release + hz * 3 {
            let tap = i == hz || i == release;
            app.advance(1000.0 + f64::from(i) / f64::from(hz), &DeviceInput {
                device: Device::Touch as u32, triggers: [if tap { 1.0 } else { 0.0 }, 0.0], ..Default::default()
            });
            let cam = app.scene().camera;
            let jet = &app.frame().player;
            let half_height = guns_core::math::tan(cam.fov_y * 0.5);
            if i == hz - 1 { normal = half_height; }
            let scale = normal / half_height;
            let off = cam.att.forward().angle_to(jet.att.forward()).to_degrees();
            if (hz..release).contains(&i) {
                assert!(app.padlocked());
                let distance = (app.dogfight().other().unwrap().jet().pos - jet.pos).length();
                if distance < closest { closest = distance; at_pass = scale; }
                peak = peak.max(scale);
            }
            if i == release - 1 { assert!(off > 120.0, "{off}"); }
            if i >= release && off < 2.0 && (scale - 1.0).abs() < 0.01 {
                recovered.get_or_insert(f64::from(i - release + 1) / f64::from(hz));
            }
        }
        println!("{hz} Hz: {peak:.2}x, closest {closest:.0} m at {at_pass:.2}x, restored {recovered:?}");
        assert!((1.65..=1.81).contains(&peak), "{hz} Hz, peak {peak}");
        assert!(closest < 400.0 && (at_pass - 1.0).abs() < 0.02, "{hz} Hz, pass {at_pass}");
        assert!(recovered.is_some_and(|seconds| seconds <= 0.75), "{hz} Hz, {recovered:?}");
    }
}

/// Follow the other aircraft to six o'clock, check the forward sight
/// without leaving the fight, then pick up its new position on release.
#[test]
fn hold_while_locked_checks_the_nose_and_reacquires_the_moving_target() {
    for hz in [30, 60, 120] {
        for device in [Device::Keyboard, Device::Pad, Device::Touch] {
            let mut app = dogfight_app("cockpit");
            if device == Device::Touch {
                app.set_shape((852,393));
                app.set_glass(Some(guns_app::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }));
            }
            let mut frame = 0;
            let mut fly = |app: &mut App, count: u32, held: bool| {
                for i in 0..count {
                    let mut input = DeviceInput { device: device as u32, ..Default::default() };
                    if device == Device::Pad { input.pads = 1; }
                    if held {
                        match device {
                            Device::Keyboard => {
                                input.keys = key::T;
                                if i == 0 { input.keys_pressed = key::T; }
                            }
                            Device::Pad => {
                                input.buttons = button::A;
                                if i == 0 { input.pressed = button::A; }
                            }
                            Device::Touch => input.triggers[0] = 1.0,
                            _ => unreachable!(),
                        }
                    }
                    app.advance(20.0+f64::from(frame)/f64::from(hz), &input);
                    frame += 1;
                }
            };
            let errors = |app: &App| {
                let jet = app.frame().player;
                let eye = app.scene().camera;
                let other = app.dogfight().other().unwrap().jet().pos;
                let look = eye.att.forward();
                (look.angle_to(jet.att.forward()),look.angle_to((other-eye.eye).unit()))
            };
            fly(&mut app, hz, false);
            let normal = app.scene().camera.fov_y;
            fly(&mut app, 1, true);
            fly(&mut app, hz*6, false);
            let before = errors(&app);
            assert!(app.padlocked() && before.0 > deg(90.0));
            let jet = app.frame().player;
            fly(&mut app, hz, true);
            let ahead = errors(&app);
            assert!(!app.padlocked());
            assert!(ahead.0 < deg(2.0) && ahead.1 > deg(90.0), "{device:?} {hz} {ahead:?}");
            assert!((app.scene().camera.fov_y/normal-1.0).abs() < 0.01);
            fly(&mut app, hz, false);
            let back = errors(&app);
            println!("{device:?} {hz} Hz, nose {:.2} deg, target {:.2} deg", ahead.0.to_degrees(), back.1.to_degrees());
            assert!(app.padlocked() && back.1 < deg(6.0), "{device:?} {hz} {back:?}");
            assert_eq!(app.frame().player.ammo, jet.ammo);
            assert_eq!(app.frame().player.throttle, jet.throttle);
            // A short tap here still releases the lock for good.
            fly(&mut app, hz/6, true);
            fly(&mut app, hz, false);
            assert!(!app.padlocked() && errors(&app).0 < deg(2.0));
        }
    }
}

#[test]
fn a_pause_or_device_change_cannot_complete_a_held_glance() {
    let keyboard = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let lock = DeviceInput { keys: key::T, keys_pressed: key::T, ..keyboard };
    for pause in [false, true] {
        let mut app = dogfight_app("cockpit");
        let mut t = 1.0;
        step(&mut app, &mut t, 8, keyboard);
        step(&mut app, &mut t, 1, lock);
        step(&mut app, &mut t, 4, keyboard);
        assert!(app.padlocked());
        step(&mut app, &mut t, 30, lock);
        assert!(!app.padlocked());
        if pause {
            app.pause();
            step(&mut app, &mut t, 4, keyboard);
            step(&mut app, &mut t, 1, DeviceInput { keys_pressed: key::ESCAPE, ..keyboard });
            assert_eq!(app.page(), guns_app::Page::Flying);
        } else {
            step(&mut app, &mut t, 4, DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
        }
        step(&mut app, &mut t, 10, keyboard);
        assert!(!app.padlocked());
    }
}

#[test]
fn a_glance_overrides_head_tracking_only_while_the_lock_is_in_use() {
    let mut app = dogfight_app("cockpit");
    let mut t = 1.0;
    let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
    let tap = DeviceInput { keys: key::T, keys_pressed: key::T, ..idle };
    let held = DeviceInput { keys: key::T, ..idle };
    let off = |app: &App| app.scene().camera.att.forward().angle_to(app.frame().player.att.forward());
    step(&mut app, &mut t, 10, idle);
    app.head_pose(0.0,0.0,false); // First sample establishes neutral.
    step(&mut app, &mut t, 1, tap);
    step(&mut app, &mut t, 2, idle);
    step(&mut app, &mut t, 1, tap);
    for _ in 0..60 {
        app.head_pose(0.56,0.0,false);
        step(&mut app, &mut t, 1, held);
    }
    assert!(!app.padlocked() && off(&app) < deg(2.0));
    step(&mut app, &mut t, 1, idle);
    assert!(app.padlocked());
    step(&mut app, &mut t, 1, tap);
    for _ in 0..60 {
        app.head_pose(0.56,0.0,false);
        step(&mut app, &mut t, 1, idle);
    }
    assert!(!app.padlocked() && off(&app) > deg(60.0));
}

#[test]
fn the_cockpit_switch_remembers_the_pilot_view_through_chase_and_padlock() {
    use guns_render::Seat;
    for hands in ["both", "left", "right"] {
        let mut app = dogfight_app(&format!("cockpit\nhands {hands}"));
        let mut t = 1.0;
        let idle = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        step(&mut app,&mut t,5,idle);
        let press = |app: &mut App, t: &mut f64, keys| {
            step(app,t,1,DeviceInput { keys, keys_pressed: keys, ..idle });
            step(app,t,2,idle);
        };
        assert_eq!(app.scene().seat,Seat::Hud);
        press(&mut app,&mut t,key::V);
        assert_eq!(app.scene().seat,Seat::Cockpit);
        press(&mut app,&mut t,key::DIM);
        let saved = app.unsaved().unwrap();
        assert!(saved.contains("fight-cockpit on\n") && saved.contains("hud 5\n"));
        let mut again = App::new(Box::new(Plain),saved.as_bytes(),false);
        again.fly_to(Go::Dogfight,&idle);
        let mut start = 1.0;
        step(&mut again,&mut start,5,idle);
        assert_eq!(again.scene().seat,Seat::Cockpit);
        press(&mut app,&mut t,key::C);
        assert_eq!(app.scene().seat,Seat::Outside);
        press(&mut app,&mut t,key::C);
        assert_eq!(app.scene().seat,Seat::Cockpit);
        let lock = match hands { "left" => key::X, "right" => key::J, _ => key::T };
        press(&mut app,&mut t,lock);
        assert!(app.padlocked());
        assert_eq!(app.scene().seat,Seat::Hud);
        press(&mut app,&mut t,lock);
        assert!(!app.padlocked());
        assert_eq!(app.scene().seat,Seat::Cockpit);
        press(&mut app,&mut t,key::V);
        assert_eq!(app.scene().seat,Seat::Hud);
        assert!(!app.unsaved().unwrap().contains("fight-cockpit on"));
    }
}

#[test]
fn the_cockpit_switch_never_moves_the_jet_or_changes_the_shot() {
    let mut clear = dogfight_app("cockpit");
    let mut deck = dogfight_app("cockpit\nfight-cockpit on");
    for i in 0..600 {
        let keys = match i {
            50..=74 => key::LEFT,
            75..=260 => key::DOWN,
            280..=312 => key::SPACE,
            _ => 0,
        };
        let t = 1.0+f64::from(i)/60.0;
        for app in [&mut clear,&mut deck] {
            app.advance(t,&DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() });
            if i%15 == 0 { let _ = app.overlay((1366,768)); }
        }
        assert_eq!(clear.frame().player,deck.frame().player,"frame {i}");
        assert_eq!(clear.dogfight().guns.shots,deck.dogfight().guns.shots);
    }
    assert!(deck.dogfight().guns.shots>0);
}

#[test]
fn cockpit_lock_and_nose_checks_keep_a_continuous_image_scale() {
    use guns_core::math::tan;
    for hz in [30, 60, 120] {
        for (view, phone) in [("cockpit\nfight-cockpit on", false), ("cockpit\nfight-cockpit on", true),
            ("cockpit\nfight-cockpit on\nwidth 39", false), ("cockpit", false)] {
            let mut app = dogfight_app(view);
            if phone {
                app.set_shape((852, 393));
                app.set_glass(Some(guns_app::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }));
            }
            let mut previous = 0.0;
            let mut worst = 1.0_f64;
            let mut normal = 0.0;
            for i in 0..=10*hz {
                let held = i == hz || (6*hz..7*hz).contains(&i) || i == 9*hz;
                let mut input = DeviceInput::default();
                if phone {
                    input.device = Device::Touch as u32;
                    input.triggers[0] = if held { 1.0 } else { 0.0 };
                } else {
                    input.device = Device::Keyboard as u32;
                    if held { input.keys = key::T; }
                    if i == hz || i == 6*hz || i == 9*hz { input.keys_pressed = key::T; }
                }
                app.advance(1.0 + f64::from(i)/f64::from(hz), &input);
                let camera = app.scene().camera;
                let extent = tan(camera.fov_y * 0.5);
                if i == hz-1 { normal = extent; }
                if i >= hz { worst = worst.max(extent / previous).max(previous / extent); }
                if i == 6*hz || i == 9*hz {
                    assert!(camera.att.forward().dot(app.frame().player.att.forward()) < 0.0);
                    assert_eq!(app.scene().seat, guns_render::Seat::Hud, "headrest at release");
                }
                if i == 7*hz-1 || i == 10*hz {
                    if view.contains("fight-cockpit on") { assert_eq!(app.scene().seat, guns_render::Seat::Cockpit); }
                    assert!(!app.padlocked() && (extent/normal-1.0).abs() < 0.01);
                    assert!(camera.att.forward().angle_to(app.frame().player.att.forward()) < deg(2.0));
                }
                if i == 6*hz-1 || i == 9*hz-1 {
                    assert!(app.padlocked());
                    let him = app.dogfight().other().unwrap().jet().pos;
                    assert!(camera.att.forward().angle_to(him - camera.eye) < deg(7.0));
                }
                previous = extent;
            }
            println!("{hz} Hz, {view:?}, phone {phone}, worst scale step {worst:.4}");
            assert!(worst <= 1.0 + 4.0/f64::from(hz));
        }
    }
}

/// Same distance from centre, rolled left or right. Measure the accelerometer
/// over the last fifth of a second, after the stick and wing have settled.
#[test]
fn pad_pull_keeps_the_load_in_a_locked_break() {
    for radius in [0.70, 0.80, 0.90, 0.95, 1.0] {
        let mut loads = Vec::new();
        for angle in [-45., -30., 0., 30., 45.] {
            let mut app = dogfight_app("cockpit\nfight-cockpit on");
            let mut t = 1.0;
            let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
            step(&mut app, &mut t, 29, idle);
            step(&mut app, &mut t, 1, DeviceInput { buttons: button::A, pressed: button::A, ..idle });
            let (s,c) = guns_core::math::sin_cos(deg(angle));
            let stick = DeviceInput { left: [(radius*s) as f32, (-radius*c) as f32], ..idle };
            step(&mut app, &mut t, 48, stick);
            let mut total = 0.;
            for _ in 0..13 {
                step(&mut app, &mut t, 1, stick);
                assert!(app.padlocked());
                total += app.frame().player.g;
            }
            loads.push(total/13.);
            step(&mut app, &mut t, 60, idle);
            assert!(app.frame().player.g < 2.);
        }
        println!("Stick radius {radius}: {loads:.3?} G");
        for load in &loads {
            assert!((load-loads[2]).abs() < 0.20, "{radius} {loads:?}");
            if radius == 1.0 { assert!((8.5..=9.25).contains(load)); }
        }
    }
}

#[test]
fn instrument_check_returns_to_the_fight_on_every_control() {
    for device in [Device::Keyboard, Device::Pad, Device::Touch] {
        let mut app = dogfight_app("cockpit\nfight-cockpit on");
        let phone = device == Device::Touch;
        if phone {
            app.set_shape((1704,786));
            app.set_glass(Some(guns_app::Glass { tall:393.0, edges:[59.0,0.0,59.0,21.0] }));
        }
        for i in 0..105 {
            let mut input = DeviceInput { device:device as u32, pads:u32::from(device==Device::Pad), ..Default::default() };
            if (5..80).contains(&i) {
                if device==Device::Keyboard { input.keys = key::K; } else { input.right[1] = -1.0; }
            }
            app.advance(1.0+i as f64/60.0, &input);
            if i==79 || i==104 {
                let scene = app.scene();
                let angle = scene.frame.player.att.unrotate(scene.camera.att.forward()).elevation().to_degrees();
                let field = scene.camera.fov_y.to_degrees();
                println!("{device:?} frame {i} pitch {angle:.2} field {field:.2}");
                if i==79 {
                    assert!((angle+42.0).abs()<2.0 && (field-40.0).abs()<0.1);
                    // Both horizontal edges of the wide display stay in view.
                    for elevation in [-30.0, -54.0] {
                        assert!((angle-elevation).abs()<field*0.5-3.0);
                    }
                } else {
                    assert!(angle.abs()<2.0 && field.round()==if phone {39.0} else {42.0});
                }
            }
        }
    }
}
