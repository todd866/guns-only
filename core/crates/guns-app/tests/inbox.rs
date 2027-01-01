//! A campaign day from the menu to the air, with no display.

use guns_app::inbox::TRIAL;
use guns_app::{App, Page, Plain};
use guns_core::{Device, DeviceInput, button};

struct Player {
    app: App,
    clock: f64,
}

impl Player {
    fn new(saved: &[u8]) -> Player {
        let mut app = App::new(Box::new(Plain), saved, false);
        app.set_shape((1920, 1080));
        // The days alone, without their steps: those are in day.rs.
        app.give_mail(&TRIAL.lines().filter(|l| !l.starts_with("steps:")).map(|l| format!("{l}\n")).collect::<String>());
        let mut p = Player { app, clock: 0.0 };
        p.press(0);
        p
    }
    fn press(&mut self, pressed: u32) {
        for pressed in [pressed, 0] {
            self.clock += 0.4;
            self.app.advance(self.clock, &DeviceInput { device: Device::Pad as u32, pads: 1, pressed, ..Default::default() });
        }
    }
}

const SAVED: &[u8] = b"begun yes\nlaws original\n";

/// Sits down at the desk, and says which day it is.
fn day(p: &mut Player) -> String {
    // Two presses of the same button too soon after one another are one.
    (0..5).for_each(|_| p.press(0));
    p.press(button::MENU);
    // With the ring and the middle alone: the mail is in settings, behind IN THIS GAME.
    for step in p.app.way("mail") {
        p.press(if step.is_choose() { button::A } else { step.button() });
    }
    let saved = p.app.unsaved().expect("something to save");
    saved.lines().filter(|l| l.starts_with("inbox ") || l.starts_with("sample ")).collect::<Vec<_>>().join(" | ")
}

#[test]
fn a_game_with_no_days_of_its_own_has_the_sample() {
    let mut p = Player::new(SAVED);
    p.press(button::MENU);
    // The mail is a line of settings now, behind IN THIS GAME, and the ring and the middle reach it.
    assert!(p.app.way("mail").len() > 1, "{:?}", p.app.menu_kept());
    (0..5).for_each(|_| p.press(0));
    p.press(button::MENU);
    assert_eq!(day(&mut p), "sample 1");
}

#[test]
fn a_campaign_takes_its_place_and_has_its_own_record() {
    let mut p = Player::new(b"begun yes\nsample 2\nsample-did 1 flew:1\n");
    p.app.give_mail(&TRIAL.lines().filter(|l| !l.starts_with("steps:")).map(|l| format!("{l}\n")).collect::<String>().replace("== sample\n", "").replace("== day 1", "== day 14").replace("== day 2", "== day 15").replace("== day 3", "== day 16"));
    assert_eq!(day(&mut p), "sample 2 | inbox 14");
    // A broken pack, or an empty one, changes nothing.
    p.app.give_mail("== day 1\nhello\n");
    p.app.give_mail("");
    (0..5).for_each(|_| p.press(0));
    p.press(button::MENU);
    assert_eq!(day(&mut p), "sample 2 | inbox 14");
}

#[test]
fn a_day_is_over_once_its_flight_is_under_way() {
    let mut p = Player::new(SAVED);
    day(&mut p);
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Paused, "there is a chore");
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Flying);
    let saved = p.app.unsaved().expect("something to save");
    assert!(saved.contains("over alaska-low") && saved.contains("sample 1 away\nsample-did 1 opened:1/training answered:1/training trained-ladder\n"), "{saved}");
    // On the web the page begins again over the other map, and goes on from what was saved. This map is not that one, so
    // no time passes here.
    for _ in 0..200 {
        p.press(0);
    }
    assert!(p.app.unsaved().is_none_or(|s| !s.contains("flew:1")), "it has not begun");
}

#[test]
fn a_minute_of_it_is_enough() {
    let saved = b"begun yes\nsample 1 away\n";
    let fly = |p: &mut Player, seconds: usize| {
        for _ in 0..seconds * 10 {
            p.clock += 0.1;
            p.app.advance(p.clock, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
        }
    };
    let mut p = Player::new(saved);
    fly(&mut p, 40);
    p.app.fly_to(guns_app::Go::About, &DeviceInput::default());
    fly(&mut p, 80);
    assert_eq!(day(&mut p), "sample 1", "he turned back for something else");
    let mut p = Player::new(saved);
    fly(&mut p, 80);
    assert_eq!(day(&mut p), "sample 2");
}

#[test]
fn a_free_flight_has_nothing_to_do_with_it() {
    let mut p = Player::new(SAVED);
    p.app.fly_to(guns_app::Go::TakeOff, &DeviceInput::default());
    assert_eq!(p.app.page(), Page::Flying);
    let saved = p.app.unsaved().expect("something to save");
    assert!(!saved.contains("inbox") && !saved.contains("sample"));
}
