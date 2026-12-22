//! Playing through the whole app with no display.

use guns_app::runway::Runway;
use guns_app::{App, Land, Page, Plain};
use guns_core::{Device, DeviceInput, Frame, button, key, v3};

/// Somebody who has had the first flight, and somebody who wants no help either.
const BEEN: &[u8] = b"begun yes";
const PLAIN: &[u8] = b"begun yes\nhelp off";

struct Player {
    app: App,
    time: f64,
}

impl Player {
    fn new(saved: &[u8]) -> Player {
        Player { app: App::new(Box::new(Plain), saved, false), time: 5.0 }
    }
    /// Out of the mission that a visit begins with, and about the sky.
    fn free(mut self) -> Player {
        self.frames(5, pad());
        self.press(button::MENU);
        self.press(button::DOWN);
        self.press(button::DOWN);
        self.press(button::A);
        assert_eq!(self.app.page(), Page::Flying);
        self
    }
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &input);
        }
    }
    fn press(&mut self, pressed: u32) {
        self.frames(1, DeviceInput { pressed, buttons: pressed, ..pad() });
        self.frames(20, pad());
    }
}

fn pad() -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() }
}

#[test]
fn back_pauses_resumes_and_belongs_to_the_system_only_on_the_title() {
    let mut p = Player::new(b"");
    p.frames(5, pad());
    let back = |p: &mut Player| {
        p.time += 1.0 / 60.0;
        p.app.advance(p.time, &pad()).system_back
    };
    // It opens in the air, with nothing to choose first.
    assert_eq!(p.app.page(), Page::Flying);
    assert!(!back(&mut p));
    p.press(button::MENU);
    assert_eq!(p.app.page(), Page::Paused);
    let still = p.app.frame().player.pos;
    p.frames(60, pad());
    assert_eq!(p.app.frame().player.pos, still);
    p.press(button::MENU);
    assert_eq!(p.app.page(), Page::Flying);

    // "End flight" is the last line of the menu.
    p.press(button::MENU);
    (0..10).for_each(|_| p.press(button::DOWN));
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Title);
    assert!(back(&mut p));
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Flying);
}

#[test]
fn untouched_it_flies_itself() {
    let mut p = Player::new(b"");
    let height = p.app.frame().player.pos.y;
    p.frames(60 * 60, DeviceInput::default());
    let jet = &p.app.frame().player;
    assert_eq!(p.app.page(), Page::Flying);
    assert!((jet.pos.y - height).abs() < 60.0 && jet.vel.elevation().abs() < 0.02, "{} m", jet.pos.y);
}

#[test]
fn a_new_camera_or_a_new_flight_is_a_cut_and_pausing_is_not() {
    let mut p = Player::new(BEEN).free();
    assert!(p.app.take_cut());
    p.frames(10, pad());
    p.press(button::MENU);
    p.press(button::MENU);
    assert!(!p.app.take_cut(), "nothing jumped");
    p.press(button::R3);
    assert!(p.app.take_cut() && !p.app.take_cut());
    p.frames(1, DeviceInput { device: Device::Keyboard as u32, keys_pressed: key::R, keys: key::R, ..Default::default() });
    assert!(p.app.take_cut());
}

/// On the web the flight begins before the land has come.
#[test]
fn land_that_arrives_lifts_the_jet_clear_of_it() {
    struct High;
    impl guns_app::Land for High {
        fn height(&self, _: f64, _: f64) -> f64 {
            1_500.0
        }
        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
            1_500.0
        }
    }
    let mut p = Player::new(b"");
    p.frames(30, pad());
    assert!(!p.app.veil());
    p.frames(60, pad());
    assert!(p.app.veil(), "nothing can be seen while the land changes");
    p.app.land_arrives(Box::new(High));
    p.frames(120, pad());
    let jet = &p.app.frame().player;
    assert!(jet.alive && jet.pos.y > 1_600.0 && jet.agl > 100.0, "{}", jet.pos.y);
}

#[test]
fn losing_the_controller_in_the_air_pauses() {
    let mut p = Player::new(b"");
    p.frames(2, pad());
    p.frames(2, DeviceInput::default());
    assert_eq!(p.app.page(), Page::Paused);
}

#[test]
fn handling_changes_in_the_air_and_is_remembered() {
    let mut p = Player::new(PLAIN).free();
    p.frames(2, pad());
    assert_eq!(p.app.unsaved(), None);
    p.press(button::LEFT);
    let saved = p.app.unsaved().expect("a change to keep");
    assert!(saved.contains("laws original"));
    assert_eq!(p.app.unsaved(), None);

    let mut again = Player::new(saved.as_bytes()).free();
    again.frames(2, pad());
    again.press(button::LEFT);
    assert!(again.app.unsaved().unwrap().contains("laws corrected"));
}

#[test]
fn a_crash_is_over_and_flying_again_in_under_two_seconds() {
    let mut p = Player::new(PLAIN).free();
    let begun_at = p.app.frame().player.pos;
    let keys = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
    p.frames(2, keys(0));
    // Push over with the override held, which keeps the ground avoidance off, and wait for the ground.
    let mut frames = 0;
    while p.app.frame().player.alive {
        let diving = p.app.frame().player.vel.elevation() < -0.6;
        p.frames(1, keys(key::SPACE | if diving || frames % 3 > 0 { 0 } else { key::UP }));
        frames += 1;
        assert!(frames < 60 * 90, "never reached the ground");
    }
    let mut waited = 0;
    while !p.app.frame().player.alive {
        p.frames(1, keys(0));
        waited += 1;
    }
    assert!(waited < 120, "{waited} pictures");
    assert_eq!(p.app.page(), Page::Flying);
    assert!((p.app.frame().player.pos - begun_at).length() < 100.0);
}

#[test]
fn a_long_sleep_does_not_race_to_catch_up() {
    let mut p = Player::new(b"");
    p.frames(10, pad());
    let before = p.app.frame().time;
    p.time += 3600.0;
    p.frames(1, pad());
    assert!(p.app.frame().time - before < 0.2);
}

/// Level ground with a runway on it, a long way from the canyon.
struct Field;
const RUNWAY: Runway =
    Runway { threshold: v3(33_000.0, 335.8, 29_700.0), heading: 5.934, length: 2_800.0, width: 45.0, break_left: true };
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        RUNWAY.threshold.y
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        RUNWAY.threshold.y
    }
    fn runway(&self) -> Option<Runway> {
        Some(RUNWAY)
    }
}

/// Someone at a keyboard who looks four times a second and holds one arrow or lets go of it.
fn keys(frame: &Frame) -> u32 {
    let (a, jet) = (&frame.approach, &frame.player);
    let height = jet.pos.y - RUNWAY.threshold.y - 2.0;
    let climb = if a.flare { -0.015 - 0.0045 * height.max(0.0) } else { -0.052 - (a.vertical / 300.0).clamp(-0.05, 0.05) };
    let off = climb - jet.vel.elevation();
    let bank =
        (-0.003 * a.lateral - 1.6 * RUNWAY.off_heading(jet.vel.heading())).clamp(-0.3, 0.3) - jet.att.heading_pitch_bank().2;
    let mut held = 0;
    held |= if off > 0.012 {
        key::DOWN
    } else if off < -0.012 {
        key::UP
    } else {
        0
    };
    held | if bank > 0.05 {
        key::RIGHT
    } else if bank < -0.05 {
        key::LEFT
    } else {
        0
    }
}

#[test]
fn landing_practice_can_be_flown_from_the_keyboard_and_again() {
    let mut p = Player { app: App::new(Box::new(Field), BEEN, false), time: 5.0 }.free();
    let keyboard = |keys: u32| DeviceInput { device: Device::Keyboard as u32, keys, ..Default::default() };
    let press = |p: &mut Player, k: u32| {
        p.frames(1, DeviceInput { keys_pressed: k, ..keyboard(k) });
        p.frames(3, keyboard(0));
    };
    p.frames(5, keyboard(0));
    press(&mut p, key::ESCAPE);
    (0..4).for_each(|_| press(&mut p, key::DOWN));
    // On the runway, the overhead break, straight in. Closing the menu begins there.
    (0..3).for_each(|_| press(&mut p, key::ENTER));
    press(&mut p, key::ESCAPE);
    assert!(p.app.page() == Page::Flying && p.app.frame().approach.active);

    let mut looks = 0;
    while p.app.frame().approach.grade.is_none() {
        let held = if p.app.frame().player.on_ground { 0 } else { keys(p.app.frame()) };
        p.frames(15, keyboard(held));
        looks += 1;
        assert!(looks < 4 * 120, "{:?}", p.app.frame().approach);
    }
    let grade = p.app.frame().approach.grade.unwrap();
    println!("keyboard: {grade}");
    assert!(grade >= 70, "{grade}");
    // Nobody touched the power: it slows down and stays down.
    p.frames(60 * 40, keyboard(0));
    assert!(p.app.frame().player.on_ground && p.app.frame().player.vel.length() < 0.1);
    press(&mut p, key::ENTER);
    assert!(p.app.frame().approach.active && !p.app.frame().player.on_ground);
}

#[test]
fn enter_does_nothing_in_the_air_and_the_menu_goes_back_to_free_flight() {
    let mut p = Player { app: App::new(Box::new(Field), BEEN, false), time: 5.0 }.free();
    p.frames(60, pad());
    let before = p.app.frame().player.pos;
    p.press(button::A);
    assert!((p.app.frame().player.pos - before).length() < 100.0);
    for (presses, active) in [(3, true), (1, false)] {
        p.press(button::MENU);
        (0..4).for_each(|_| p.press(button::DOWN));
        (0..presses).for_each(|_| p.press(button::A));
        p.press(button::MENU);
        assert_eq!(p.app.frame().approach.active, active);
    }
}
