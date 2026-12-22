//! Playing through the whole app with no display.

use guns_app::{App, Page, Plain};
use guns_core::{Device, DeviceInput, button, key};

struct Player {
    app: App,
    time: f64,
}

impl Player {
    fn new(saved: &[u8]) -> Player {
        Player { app: App::new(Box::new(Plain), saved, false), time: 5.0 }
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
    let mut p = Player::new(b"");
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
    let mut p = Player::new(b"");
    p.frames(2, pad());
    assert_eq!(p.app.unsaved(), None);
    p.press(button::LEFT);
    let saved = p.app.unsaved().expect("a change to keep");
    assert!(saved.contains("handling corrected"));
    assert_eq!(p.app.unsaved(), None);

    let mut again = Player::new(saved.as_bytes());
    again.frames(2, pad());
    again.press(button::LEFT);
    assert!(again.app.unsaved().unwrap().contains("handling original"));
}

#[test]
fn a_crash_is_over_and_flying_again_in_under_two_seconds() {
    let mut p = Player::new(b"");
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

#[test]
fn a_flight_is_heard_from_where_it_is_seen_and_a_pause_is_not() {
    let mut p = Player::new(b"");
    p.frames(30, pad());
    let heard = p.app.heard();
    assert!(heard.playing == 1.0 && heard.outside == 0.0 && heard.volume == 1.0);
    // 400 knots at 3,000 feet.
    assert!((24_000.0..29_000.0).contains(&heard.q), "{}", heard.q);
    p.press(button::R3);
    let heard = p.app.heard();
    assert!(heard.outside == 1.0 && heard.ahead < -0.9, "{}", heard.ahead);

    p.press(button::MENU);
    assert_eq!(p.app.heard().playing, 0.0);
    p.press(button::MENU);
    assert_eq!(p.app.heard().playing, 1.0);
    p.app.suspend();
    assert_eq!(p.app.heard().playing, 0.0);

    // The title shows a jet flying, until the app is left.
    p.frames(2, pad());
    (0..10).for_each(|_| p.press(button::DOWN));
    p.press(button::A);
    assert_eq!((p.app.page(), p.app.heard().playing), (Page::Title, 1.0));
    p.app.suspend();
    assert_eq!(p.app.heard().playing, 0.0);
}

#[test]
fn the_volume_is_in_the_menu_and_is_remembered() {
    let mut p = Player::new(b"");
    p.frames(2, pad());
    p.press(button::MENU);
    (0..4).for_each(|_| p.press(button::DOWN));
    p.press(button::LEFT);
    p.press(button::LEFT);
    assert!((p.app.heard().volume - 0.64).abs() < 1e-6);
    p.press(button::A);
    assert_eq!(p.app.heard().volume, 0.0);
    let saved = p.app.unsaved().expect("a change to keep");
    assert!(saved.contains("sound off\nvolume 8"), "{saved}");
    // Louder is another way to switch it on.
    p.press(button::RIGHT);
    assert!((0.0..0.1).contains(&p.app.heard().volume) && p.app.heard().volume > 0.0);

    let mut again = Player::new(saved.as_bytes());
    again.frames(2, pad());
    assert_eq!(again.app.heard().volume, 0.0);
}

#[test]
fn the_wheels_are_heard_to_let_go_and_to_lock() {
    use guns_app::guns_audio::Cue;
    let mut p = Player::new(b"");
    p.frames(2, pad());
    let count = |p: &Player, cue: Cue| p.app.heard().counts[cue as usize];
    p.press(button::DOWN);
    p.frames(120, pad());
    assert_eq!((count(&p, Cue::GearUnlocked), count(&p, Cue::GearLocked)), (1.0, 0.0));
    assert_eq!(p.app.heard().gear_moving, 1.0);
    p.frames(420, pad());
    assert_eq!((count(&p, Cue::GearUnlocked), count(&p, Cue::GearLocked)), (1.0, 1.0));
    assert!(p.app.heard().gear_moving == 0.0 && p.app.heard().gear == 1.0);
}
