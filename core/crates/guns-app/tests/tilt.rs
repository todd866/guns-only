//! A phone that is tilted to steer, through the same doors as the page: what its sensors say, a finger on the lever,
//! and the questions the page has to ask.

use guns_app::runway::Runway;
use guns_app::tilt::Reading;
use guns_app::{App, Buttons, Glass, Go, Land, Page};
use guns_core::units::{to_deg, to_kt};
use guns_core::{Device, DeviceInput, JetKind, V3, button};

struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
    fn runways(&self) -> &[Runway] {
        &[Runway { threshold: V3::ZERO, heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 }]
    }
}

const GLASS: Glass = Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] };

struct Phone {
    app: App,
    time: f64,
    /// How far it is tilted from the way it is held, right and nearer, degrees. Nothing when it does not say.
    tilt: Option<[f64; 2]>,
    lever: Option<f64>,
}

impl Phone {
    fn new(saved: &[u8]) -> Phone {
        let mut app = App::new(Box::new(Field), saved, false);
        app.set_glass(Some(GLASS));
        app.set_shape((844, 390));
        app.can_tilt();
        Phone { app, time: 5.0, tilt: None, lever: None }
    }
    /// Flying about, tilted.
    fn flying() -> Phone {
        let mut p = Phone::new(b"begun yes\nsteer tilt");
        p.tilt = Some([0.0; 2]);
        p.app.fly_to(Go::About, &DeviceInput::default());
        p.frames(60, DeviceInput::default());
        assert!(p.app.is_tilted());
        p
    }
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            if let Some([right, back]) = self.tilt {
                self.app.feel(&Reading { time: self.time, alpha: 20.0, beta: 40.0 + back, gamma: right, turned: 0.0 });
            }
            self.app.slide(self.lever);
            self.app.advance(self.time, &DeviceInput { device: Device::Touch as u32, ..input });
        }
    }
    fn hold(&mut self, seconds: f64, tilt: [f64; 2]) {
        self.tilt = Some(tilt);
        self.frames((seconds * 60.0) as u32, DeviceInput::default());
    }
    fn tap(&mut self, touch: [f32; 2]) {
        self.frames(1, DeviceInput { pressed: button::A, touch, ..Default::default() });
        self.frames(20, DeviceInput::default());
    }
    fn press(&mut self, pressed: u32) {
        self.frames(1, DeviceInput { pressed, buttons: pressed, ..Default::default() });
        self.frames(20, DeviceInput::default());
    }
    fn bank(&self) -> f64 {
        to_deg(self.app.frame().player.att.heading_pitch_bank().2)
    }
    fn saved(&mut self) -> String {
        self.app.unsaved().unwrap_or_default()
    }
}

/// The second of two answers in the middle of the glass, and the first.
const TILT: [f32; 2] = [0.0, -0.35];
const THUMB: [f32; 2] = [0.0, 0.1];

#[test]
fn a_stranger_is_asked_once_and_the_page_is_told_when_to_ask_the_phone() {
    let mut p = Phone::new(b"");
    p.frames(5, DeviceInput::default());
    assert_eq!(p.app.page(), Page::Paused, "asked before anybody says anything");
    assert!(!p.app.needs_the_sensors(THUMB, true) && p.app.needs_the_sensors(TILT, true));
    assert!(!p.app.needs_the_sensors(TILT, false), "a slide is not an answer");
    p.tap(TILT);
    assert_eq!(p.app.page(), Page::Flying);
    assert!(p.saved().contains("steer tilt"));
    // Until the phone has answered the thumb flies, and every touch is a chance to ask.
    assert!(!p.app.is_tilted() && p.app.needs_the_sensors([0.0; 2], false));
    p.hold(1.0, [0.0; 2]);
    assert!(p.app.is_tilted() && !p.app.needs_the_sensors([0.0; 2], true));

    let mut p = Phone::new(b"");
    p.frames(5, DeviceInput::default());
    p.tap(THUMB);
    let saved = p.saved();
    assert!(p.app.page() == Page::Flying && saved.contains("steer thumb"));
    let mut p = Phone::new(saved.as_bytes());
    p.frames(30, DeviceInput::default());
    assert_eq!(p.app.page(), Page::Flying, "and not again");
}

/// The tap that asks for the sensors is not also a tap for the menu, whether they answer at once or a second later.
#[test]
fn the_tap_that_asks_for_the_sensors_opens_no_menu() {
    let tap = DeviceInput { pressed: button::A, touch: [0.0; 2], ..Default::default() };
    for pictures in [0, 1, 60] {
        let mut p = Phone::new(b"begun yes\nsteer tilt");
        p.app.fly_to(Go::About, &DeviceInput::default());
        p.frames(30, DeviceInput::default());
        assert!(p.app.needs_the_sensors([0.0; 2], true) && !p.app.is_tilted());
        if pictures > 0 {
            p.frames(1, tap);
            p.frames(pictures, DeviceInput::default());
        }
        // The first thing the sensors say comes with the next picture, and for a quick phone the tap does too.
        p.tilt = Some([0.0; 2]);
        p.frames(1, if pictures == 0 { tap } else { DeviceInput::default() });
        p.frames(20, DeviceInput::default());
        assert!(p.app.is_tilted() && p.app.page() == Page::Flying, "{pictures}: {:?}", p.app.page());
        p.tap([0.0; 2]);
        assert_eq!(p.app.page(), Page::Paused, "{pictures}: the next tap is the menu");
    }
}

/// How it is steered is a line of settings, behind IN THIS GAME. The browser gives the sensors only to the tap that asks for
/// them, so the last tap on the way has to ask, and none before it.
#[test]
fn the_line_in_settings_asks_for_the_sensors() {
    let mut p = Phone::new(b"begun yes\nsteer thumb");
    p.app.fly_to(Go::About, &DeviceInput::default());
    p.frames(30, DeviceInput::default());
    p.tap([0.0; 2]);
    assert_eq!(p.app.page(), Page::Paused);
    let taps = p.app.taps("steer");
    assert!(taps.len() > 2, "{taps:?}");
    for (i, at) in taps.iter().enumerate() {
        assert_eq!(p.app.needs_the_sensors(*at, true), i + 1 == taps.len(), "tap {i} of {taps:?}");
        p.tap(*at);
        p.frames(40, DeviceInput::default());
    }
}

#[test]
fn a_phone_that_says_no_is_flown_with_a_thumb() {
    let mut p = Phone::new(b"begun yes\nsteer tilt");
    p.app.fly_to(Go::About, &DeviceInput::default());
    p.frames(30, DeviceInput::default());
    p.app.no_sensors();
    assert!(p.saved().contains("steer thumb"));
    p.frames(40, DeviceInput { left: [0.8, 0.0], touching: 1, ..Default::default() });
    assert!(p.bank() > 15.0, "{}", p.bank());
}

#[test]
fn sideways_is_how_fast_it_rolls_and_near_is_how_hard_it_pulls() {
    let mut rates = Vec::new();
    for tilt in [5.0, 12.0, 25.0] {
        let mut p = Phone::flying();
        p.hold(1.0, [tilt, 0.0]);
        rates.push(to_deg(p.app.frame().player.rates.x));
    }
    let mut loads = Vec::new();
    for tilt in [5.0, 12.0, 25.0] {
        let mut p = Phone::flying();
        p.hold(1.2, [0.0, tilt]);
        loads.push(p.app.frame().player.g);
    }
    println!("tilted 5, 12 and 25 degrees: {rates:.0?} degrees a second, {loads:.1?} G");
    assert!(rates[0] > 4.0 && rates[1] > 2.0 * rates[0] && rates[2] > 120.0 && loads[0] > 1.2 && loads[2] > loads[1] && loads[1] > loads[0]);

    // Level again, it keeps the bank it has.
    let mut p = Phone::flying();
    while p.bank() < 40.0 {
        p.hold(1.0 / 60.0, [14.0, 0.0]);
    }
    p.hold(0.5, [0.0; 2]);
    let bank = p.bank();
    p.hold(4.0, [0.0; 2]);
    assert!(bank > 38.0 && (p.bank() - bank).abs() < 5.0, "{bank} {}", p.bank());
}

#[test]
fn the_middle_is_wherever_it_is_held_when_flying_goes_on_and_at_one_tap() {
    let mut p = Phone::flying();
    p.tap([0.0, 0.0]);
    assert_eq!(p.app.page(), Page::Paused);
    // Put down, and picked up in another way.
    p.hold(1.0, [9.0, -20.0]);
    p.tap([0.98, 0.98]);
    assert_eq!(p.app.page(), Page::Flying);
    p.hold(2.0, [9.0, -20.0]);
    assert!(p.bank().abs() < 2.0, "{}", p.bank());
    p.hold(0.5, [18.0, -20.0]);
    assert!(p.bank() > 5.0);
    p.app.centre();
    p.hold(0.6, [18.0, -20.0]);
    let bank = p.bank();
    p.hold(1.0, [18.0, -20.0]);
    assert!((p.bank() - bank).abs() < 3.0, "{bank} {}", p.bank());
}

#[test]
fn the_lever_stays_where_it_is_put_with_a_notch_at_dry_power() {
    let mut p = Phone::flying();
    assert_eq!(p.app.buttons(), Buttons::Tilted);
    for (put, power) in [(0.2, 0.4), (0.51, 1.0), (0.9, 1.8)] {
        p.lever = Some(put);
        p.frames(10, DeviceInput::default());
        p.lever = None;
        p.hold(3.0, [0.0; 2]);
        let throttle = p.app.frame().player.throttle;
        assert!((throttle - power).abs() < 0.02 && (p.app.lever() - power * 0.5).abs() < 0.02, "{put}: {throttle} {}", p.app.lever());
    }
}

#[test]
fn the_thumbs_look_round_lower_the_wheels_and_change_the_view() {
    let mut p = Phone::flying();
    p.frames(60, DeviceInput { left: [0.9, 0.2], touching: 1, ..Default::default() });
    assert!(p.bank().abs() < 1.0, "a thumb does not steer: {}", p.bank());
    p.press(button::DOWN);
    p.hold(6.0, [0.0; 2]);
    assert!(p.app.frame().player.surfaces.gear > 0.9, "{}", p.app.frame().player.surfaces.gear);
    p.saved();
    p.press(button::PLAY_PAUSE);
    assert!(p.saved().contains("view chase"));
}

#[test]
fn when_the_sensors_fall_silent_a_thumb_flies_until_they_speak() {
    let mut p = Phone::flying();
    p.tilt = None;
    p.app.stop_feeling();
    p.frames(30, DeviceInput { left: [0.8, 0.0], touching: 1, ..Default::default() });
    assert!(p.bank() > 15.0 && !p.app.is_tilted());
    p.hold(0.5, [0.0; 2]);
    assert!(p.app.is_tilted());
}

#[test]
fn the_helicopter_tilts_with_the_phone_and_keeps_its_height() {
    let mut p = Phone::new(b"begun yes\nsteer tilt");
    p.tilt = Some([0.0; 2]);
    p.app.fly_to(Go::Clearing, &DeviceInput::default());
    p.frames(30, DeviceInput::default());
    p.app.arrives(guns_app::Craft::Heron, true);
    p.frames(60, DeviceInput::default());
    assert_eq!((p.app.frame().player.kind, p.app.buttons()), (JetKind::Heron, Buttons::TiltedHelicopter));
    let height = p.app.frame().player.pos.y;
    // Nose down for some seconds, then level: it goes on, at the height it had.
    p.hold(4.0, [0.0, -8.0]);
    let (_, pitch, _) = p.app.frame().player.att.heading_pitch_bank();
    let fast = to_kt(p.app.frame().player.vel.flat().length());
    p.hold(6.0, [0.0; 2]);
    let after = p.app.frame().player.pos.y;
    println!("helicopter: nose at {:.1} degrees, {fast:.0} knots, height {height:.0} then {after:.0}", to_deg(pitch));
    assert!(to_deg(pitch) < -2.0 && (after - height).abs() < 8.0, "{pitch} {height} {after}");
    // It leans the way the phone leans.
    p.hold(1.5, [12.0, 0.0]);
    assert!(p.bank() > 6.0, "{}", p.bank());
    p.hold(1.5, [0.0; 2]);
    // And up with the lever, for as long as a finger has it.
    let before = p.app.frame().player.pos.y;
    p.lever = Some(0.9);
    p.hold(4.0, [0.0; 2]);
    p.lever = None;
    p.hold(3.0, [0.0; 2]);
    let up = p.app.frame().player.pos.y;
    p.hold(5.0, [0.0; 2]);
    assert!(up > before + 6.0 && (p.app.frame().player.pos.y - up).abs() < 4.0, "{before} {up} {}", p.app.frame().player.pos.y);
    assert!(p.app.frame().player.alive);
}
