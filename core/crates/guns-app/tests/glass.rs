//! A thumb on a phone, with no display.

use guns_app::{App, Glass, Page, Plain};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button};

const TALL: f32 = 390.0;
const WIDE: f32 = 844.0;

struct Phone {
    app: App,
    time: f64,
}

impl Phone {
    fn new() -> Phone {
        let mut app = App::new(Box::new(Plain), b"", false);
        app.set_shape((WIDE as u32, TALL as u32));
        app.set_glass(Some(Glass { tall: TALL, edges: [47.0, 0.0, 47.0, 21.0] }));
        Phone { app, time: 5.0 }
    }
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &DeviceInput { device: Device::Touch as u32, ..input });
        }
    }
    /// A tap this many points from the left and the top.
    fn tap(&mut self, x: f32, y: f32) {
        let touch = [2.0 * x / WIDE - 1.0, 1.0 - 2.0 * y / TALL];
        self.frames(1, DeviceInput { pressed: button::A, touch, ..Default::default() });
        self.frames(20, DeviceInput { touch, ..Default::default() });
    }
    fn slide(&mut self, seconds: u32, x: f32, y: f32) {
        self.frames(60 * seconds, DeviceInput { left: [x, y], touching: 1, ..Default::default() });
    }
}

#[test]
fn a_slide_leans_that_way_and_up_climbs_and_lifting_levels() {
    let mut p = Phone::new();
    p.slide(3, 0.7, 0.5);
    let jet = p.app.frame().player.clone();
    let (_, _, bank) = jet.att.heading_pitch_bank();
    assert!(bank > deg(20.0) && jet.vel.elevation() > deg(5.0), "{bank} {}", jet.vel.elevation());
    p.frames(60 * 8, DeviceInput::default());
    let jet = &p.app.frame().player;
    let (_, _, bank) = jet.att.heading_pitch_bank();
    assert!(bank.abs() < deg(1.5) && jet.vel.elevation().abs() < deg(2.0), "{bank} {}", jet.vel.elevation());
}

#[test]
fn faster_and_slower_are_offered_once_the_thumb_is_busy_flying() {
    let mut p = Phone::new();
    p.frames(60 * 20, DeviceInput::default());
    assert!(!p.app.wants_speed(), "nobody has flown yet");
    p.slide(7, 0.2, 0.0);
    assert!(p.app.wants_speed());
    p.tap(400.0, 200.0);
    assert!(!p.app.wants_speed(), "not over the menu");
}

#[test]
fn a_tap_opens_the_menu_chooses_a_line_and_beside_it_goes_back() {
    let mut p = Phone::new();
    p.frames(5, DeviceInput::default());
    p.tap(400.0, 200.0);
    assert_eq!(p.app.page(), Page::Paused);
    p.tap(20.0, 20.0);
    assert_eq!(p.app.page(), Page::Flying);
    // "End flight" is third in the second column.
    p.tap(400.0, 200.0);
    p.tap(600.0, 215.0);
    assert_eq!(p.app.page(), Page::Title);
    p.tap(400.0, 200.0);
    assert_eq!(p.app.page(), Page::Flying);
}
