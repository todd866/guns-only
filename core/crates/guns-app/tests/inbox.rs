//! A campaign day from the menu to the air, with no display.

use guns_app::inbox::SAMPLE;
use guns_app::{App, Page, Plain};
use guns_core::{Device, DeviceInput, button};

struct Player {
    app: App,
    clock: f64,
}

impl Player {
    fn new(saved: &[u8], mail: bool) -> Player {
        let mut app = App::new(Box::new(Plain), saved, false);
        app.set_shape((1920, 1080));
        if mail {
            app.give_mail(SAMPLE);
        }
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

#[test]
fn the_menu_has_mail_only_when_there_is_some() {
    for mail in [false, true] {
        let mut p = Player::new(SAVED, mail);
        p.press(button::MENU);
        assert_eq!(p.app.page(), Page::Paused);
        p.press(button::DOWN);
        p.press(button::A);
        // The second line is the mail, or else it begins the flight again.
        assert_eq!(p.app.page(), if mail { Page::Paused } else { Page::Flying });
    }
}

#[test]
fn a_day_is_begun_and_saved() {
    let mut p = Player::new(SAVED, true);
    for b in [button::MENU, button::DOWN, button::A, button::A] {
        p.press(b);
    }
    assert_eq!(p.app.page(), Page::Paused, "there is a chore");
    p.press(button::A);
    assert_eq!(p.app.page(), Page::Flying);
    let saved = p.app.unsaved().expect("something to save");
    assert!(saved.contains("over alaska-low"), "{saved}");
    assert!(saved.contains("inbox 1\ninbox-did 1 opened:1/training answered:1/training trained-ladder flew:1\n"), "{saved}");
    // With the days gone for a visit, what was done stays.
    let mut p = Player::new(saved.as_bytes(), false);
    p.app.fly_to(guns_app::Go::About, &DeviceInput::default());
    let again = p.app.unsaved().expect("something to save");
    assert!(again.contains("answered:1/training"), "{again}");
}

#[test]
fn a_free_flight_has_nothing_to_do_with_it() {
    let mut p = Player::new(SAVED, true);
    p.app.fly_to(guns_app::Go::TakeOff, &DeviceInput::default());
    assert_eq!(p.app.page(), Page::Flying);
    assert!(!p.app.unsaved().expect("something to save").contains("inbox"));
}
