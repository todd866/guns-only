//! The radio in the truck, as somebody has it who drives about, with no display.

use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Glass, Go, Page, Plain};
use guns_core::{Device, DeviceInput, button, key};

struct Player {
    app: App,
    clock: f64,
    device: Device,
}

impl Player {
    fn new(which: Which, saved: &str, device: Device) -> Player {
        let mut app = App::new(Box::new(Plain), format!("begun yes\n{saved}").as_bytes(), false);
        app.set_shape((1920, 1080));
        let mut p = Player { app, clock: 0.0, device };
        p.frames(2, DeviceInput::default());
        p.app.fly_to(Go::About, &DeviceInput::default());
        p.app.drive(Wheels::new(which, &Plain));
        p
    }
    fn frames(&mut self, n: usize, input: DeviceInput) {
        for i in 0..n {
            self.clock += 1.0 / 60.0;
            let first = |v: u32| if i == 0 { v } else { 0 };
            self.app.advance(self.clock, &DeviceInput { device: self.device as u32, pads: 1, pressed: first(input.buttons), keys_pressed: first(input.keys), ..input });
        }
    }
    fn wait(&mut self, seconds: usize) {
        self.frames(seconds * 60, DeviceInput::default());
    }
    fn dial(&self) -> f32 {
        self.app.heard().dial
    }
}

#[test]
fn it_is_in_the_truck_and_not_in_the_tug() {
    let mut p = Player::new(Which::Tug, "", Device::Pad);
    p.wait(2);
    assert_eq!(p.dial(), 0.0);
    let mut p = Player::new(Which::Truck, "", Device::Pad);
    p.wait(2);
    assert_eq!(p.dial(), 1.0);
    // Paused, or gone to do something else, it is quiet.
    p.frames(1, DeviceInput { buttons: button::MENU, ..Default::default() });
    p.wait(1);
    assert!(p.app.page() == Page::Paused && p.dial() == 0.0);
    p.app.fly_to(Go::About, &DeviceInput::default());
    p.wait(1);
    assert_eq!(p.dial(), 0.0);
}

#[test]
fn one_control_is_the_view_and_the_dial() {
    for (device, input) in [(Device::Pad, DeviceInput { buttons: button::R3, ..Default::default() }), (Device::Keyboard, DeviceInput { keys: key::C, ..Default::default() })] {
        let mut p = Player::new(Which::Truck, "view chase\n", device);
        p.wait(1);
        p.frames(5, input);
        p.wait(1);
        let saved = p.app.unsaved().expect("the view is kept");
        assert!(saved.contains("about cockpit") && !saved.contains("dial"), "{device:?} {saved}");
        for dial in ["dial road", "dial off", "dial harbor"] {
            p.frames(40, input);
            p.wait(1);
            let saved = p.app.unsaved().expect("the dial is kept");
            assert!(saved.contains("about cockpit") && saved.contains(dial), "{device:?} {saved}");
            assert_eq!(p.dial() == 0.0, dial == "dial off");
        }
    }
}

/// A remote has no button to spare, so both are lines of the menu, and Play/Pause is the brake and nothing else.
#[test]
fn with_a_remote_they_are_in_the_menu() {
    let mut p = Player::new(Which::Truck, "view chase\n", Device::Remote);
    p.wait(1);
    p.frames(60, DeviceInput { buttons: button::PLAY_PAUSE, ..Default::default() });
    p.wait(1);
    assert!(p.app.unsaved().is_none_or(|s| s.contains("about chase") && !s.contains("dial")));
    p.frames(1, DeviceInput { buttons: button::MENU, ..Default::default() });
    p.wait(1);
    assert_eq!(p.app.page(), Page::Paused);
    for (line, says) in [("radio", "dial"), ("view", "about cockpit")] {
        // The ring and the middle alone, through settings where the line is now: every press but the last is on the way.
        let way = p.app.way(line);
        for step in &way[..way.len() - 1] {
            let b = if step.is_choose() { button::CLICK } else { step.button() };
            p.frames(1, DeviceInput { buttons: b, ..Default::default() });
            p.wait(1);
        }
        p.frames(1, DeviceInput { buttons: button::CLICK, ..Default::default() });
        p.wait(1);
        assert!(p.app.unsaved().is_some_and(|s| s.contains(says)), "{line}");
    }
}

#[test]
fn a_finger_turns_it_by_its_name() {
    let mut p = Player::new(Which::Truck, "steer thumb\n", Device::Touch);
    p.app.set_glass(Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] }));
    p.app.set_shape((780, 1688));
    p.wait(1);
    p.app.unsaved();
    p.frames(1, DeviceInput { buttons: button::A, touch: [0.0, 1.0 - 2.0 * (844.0 - 62.0) / 844.0], ..Default::default() });
    assert!(p.app.unsaved().expect("the dial is kept").contains("dial road"));
}

#[test]
fn what_was_heard_is_kept_with_the_mail() {
    let mut p = Player::new(Which::Truck, "", Device::Pad);
    p.wait(40);
    let saved = p.app.unsaved().expect("something to keep");
    assert!(saved.contains("sample 1\nsample-did 1 heard:harbor/morning\n"), "{saved}");
    // The words can be taken away, and the rest stays.
    let strokes = |saved: &str| {
        let mut p = Player::new(Which::Truck, saved, Device::Pad);
        p.wait(6);
        p.app.overlay((1920, 1080)).mark()
    };
    assert!(strokes("") > strokes("captions off\n") + 40);
}
