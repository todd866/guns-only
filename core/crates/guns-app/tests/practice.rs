//! Hover practice on a controller and on keys: one control at a time with the instructor on the rest, then all four
//! stabilised, then on a controller bare. Crashes are real and begin the same lesson again.

use guns_app::helo_guest::Pilot;
use guns_app::helo_play::HeloPlay;
use guns_app::scene::hover::{FACING, HALF, PLACE};
use guns_app::scene::practice::{ALL, BARE, CYCLIC, DOWN, HIGH, LEVER, PEDALS, Practice};
use guns_app::scene::Scene;
use guns_app::Plain;
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, V3, button, v3};
use guns_flight::helo::{Help, Holding, STANDS};

const FRAME: f64 = 1.0 / 60.0;

fn practice(play: &HeloPlay) -> &Practice {
    match play.scene.as_ref().expect("hover scene") {
        Scene::Hover(h) => h.practice.as_deref().expect("practice"),
        _ => panic!("not hover"),
    }
}

fn step(play: &mut HeloPlay, input: &DeviceInput) {
    play.read(input, FRAME);
    (0..2).for_each(|_| play.step(&Plain));
}

fn square_middle() -> V3 {
    v3(PLACE[0], STANDS + HIGH, PLACE[1])
}

/// Fly the hover practice through every lesson on `device`, returning the sequence of lessons seen.
fn fly_all(device: Device) -> (Vec<usize>, HeloPlay) {
    let keys = device == Device::Keyboard;
    let mut play = HeloPlay::practice(LEVER, keys, Help::Steady, &Plain);
    let mut pilot = Pilot::seeing(device);
    let place = square_middle();
    let facing = V3::from_heading(deg(FACING), 0.0);
    let right = V3::UP.cross(facing);
    let mut seen = Vec::new();
    let mut trimmed = false;
    let mut trim_frames = 0u32;

    for _ in 0..60 * 300 {
        let p = practice(&play);
        let lesson = p.lesson;
        if seen.last().copied() != Some(lesson) {
            seen.push(lesson);
            // Reset the pilot on transitions where control ownership changes so its mirrored keys/hand stay in sync.
            pilot = Pilot::seeing(device);
        }
        // Check instructor label, control ownership, and stabilisation at each lesson.
        match lesson {
            LEVER => {
                assert_eq!(p.instructor(), Some("I HAVE THE CYCLIC AND THE PEDALS"));
                assert_eq!(p.holding(), Holding { lever: true, ..Holding::NONE });
                assert!(p.steadied());
                pilot.over(place, deg(FACING));
            }
            PEDALS => {
                assert_eq!(p.instructor(), Some("I HAVE THE CYCLIC AND THE LEVER"));
                assert!(p.holding() == Holding { pedals: true, ..Holding::NONE } || p.holding() == Holding::NONE);
                assert!(p.steadied());
                let asked = p.asks(device).map(|(w, _)| w).unwrap_or("");
                let nose = if asked.contains("OTHER WAY") { deg(FACING + 30.0) } else { deg(FACING - 30.0) };
                pilot.over(place, nose);
            }
            CYCLIC => {
                assert_eq!(p.instructor(), Some("I HAVE THE LEVER AND THE PEDALS"));
                assert!(p.holding() == Holding { cyclic: true, ..Holding::NONE } || p.holding() == Holding::NONE);
                assert!(p.steadied());
                let asked = p.asks(device).map(|(w, _)| w).unwrap_or("");
                let target = if asked.contains("ONE SQUARE OVER") { place + right * 2.0 * HALF } else { place };
                pilot.over(target, deg(FACING));
            }
            ALL | BARE => {
                assert_eq!(p.instructor(), None);
                assert_eq!(p.holding(), Holding::ALL);
                assert_eq!(p.steadied(), lesson == ALL);
                pilot.over(place, deg(FACING));
            }
            DOWN => {
                // Land gently on the square: lever down once over the place.
                pilot.over(V3 { y: STANDS, ..place }, deg(FACING));
            }
            _ => unreachable!(),
        }

        let mut input = pilot.input(&play, &Plain);
        // In ALL on a controller, tap trim once settled and verify the trim actually takes (not cancelled by practice.rs).
        if device == Device::Pad && lesson == ALL && !trimmed && practice(&play).t > 4.0 {
            trim_frames += 1;
            if trim_frames <= 2 {
                input.buttons |= button::LB;
                input.pressed |= button::LB;
            } else {
                trimmed = true;
                assert!(play.flight.trim()[2].abs() > 0.3, "trim in practice did not hold: {:?}", play.flight.trim());
            }
        }
        if lesson == DOWN && play.flight.helo.on_ground() {
            // Pull the collective all the way down once on the wheels to finish the practice.
            input = if keys {
                DeviceInput { device: device as u32, keys: guns_core::key::S, ..Default::default() }
            } else {
                DeviceInput { device: device as u32, pads: 1, right: [0.0, -1.0], ..Default::default() }
            };
        }

        step(&mut play, &input);
        assert!(play.flight.crashed.is_none(), "{device:?} crashed in lesson {lesson}: {:?}", play.flight.helo.broken);
        if play.scene.as_ref().and_then(Scene::outcome).is_some() {
            return (seen, play);
        }
    }
    panic!("{device:?} did not finish practice; got to lessons {seen:?}, inside {:.1}", practice(&play).inside);
}

#[test]
fn a_controller_passes_every_lesson_including_bare_and_trim_works() {
    let (seen, play) = fly_all(Device::Pad);
    let outcome = play.scene.as_ref().unwrap().outcome().unwrap();
    println!("Pad practice: lessons {seen:?}, inside {:.1} s, tries {}", outcome.inside, outcome.tries);
    assert_eq!(seen, vec![LEVER, PEDALS, CYCLIC, ALL, BARE, DOWN]);
    assert!(outcome.inside >= 30.0);
}

#[test]
fn keys_pass_every_stabilised_lesson_and_skip_bare() {
    let (seen, play) = fly_all(Device::Keyboard);
    let outcome = play.scene.as_ref().unwrap().outcome().unwrap();
    println!("Keyboard practice: lessons {seen:?}, inside {:.1} s, tries {}", outcome.inside, outcome.tries);
    assert_eq!(seen, vec![LEVER, PEDALS, CYCLIC, ALL, DOWN]);
    assert!(outcome.inside >= 45.0);
}

#[test]
fn the_instructor_takes_a_runaway_and_a_crash_restarts_the_same_lesson() {
    // Runaway in CYCLIC: once the instructor lifts to 10 ft and hands over cyclic, pushing forward drifts it past the limit
    // until the instructor says "I have it" and brings it back over the square.
    let mut play = HeloPlay::practice(CYCLIC, false, Help::Steady, &Plain);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let (mut took, mut returned) = (false, false);
    for _ in 0..60 * 60 {
        let pushing = !took && practice(&play).holding().cyclic;
        let input = if pushing { DeviceInput { left: [0.0, 0.35], ..pad } } else { pad };
        step(&mut play, &input);
        assert!(play.flight.crashed.is_none(), "instructor should catch it before a crash: {:?}", play.flight.helo.broken);
        if practice(&play).instructor() == Some("I HAVE IT") {
            assert_eq!(practice(&play).holding(), Holding::NONE);
            took = true;
        } else if took {
            returned = true;
            break;
        }
    }
    assert!(took && returned, "took {took}, returned {returned}");

    // Crash in ALL: climb high with full collective and lean hard over into the ground.
    let mut play = HeloPlay::practice(ALL, false, Help::Steady, &Plain);
    for i in 0..60 * 25 {
        let input = if i < 60 * 6 {
            DeviceInput { right: [0.0, 1.0], ..pad }
        } else {
            DeviceInput { left: [1.0, 1.0], right: [0.0, -1.0], ..pad }
        };
        step(&mut play, &input);
        if play.flight.crashed.is_some() {
            break;
        }
    }
    assert!(play.flight.crashed.is_some(), "practice with the real model can be crashed");
    let restarted = play.again(Help::Steady, &Plain);
    assert_eq!(practice(&restarted).lesson, ALL, "a crash restarts the lesson it was in");
}
