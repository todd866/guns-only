//! A thumb on a phone, with no display.

use guns_app::runway::Runway;
use guns_app::{App, Buttons, Glass, Land, Go, Page, Plain};
use guns_core::frame::Leg;
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button, v3};

const TALL: f32 = 390.0;
const WIDE: f32 = 844.0;
const GLASS: Glass = Glass { tall: TALL, edges: [47.0, 0.0, 47.0, 21.0] };

struct Phone {
    app: App,
    time: f64,
}

impl Phone {
    fn new() -> Phone {
        Phone::over(Box::new(Plain))
    }
    /// Somebody who has had the first flight, and is flying about with a thumb that says where to go.
    fn over(land: Box<dyn Land>) -> Phone {
        Phone::with(land, b"begun yes\nlandings 5\nflying easy\nmet speed height ring compass power ground load runway ladder", true)
    }
    /// The same with a thumb that is the stick, as everybody has who has not asked for that.
    fn stick(land: Box<dyn Land>) -> Phone {
        Phone::with(land, b"begun yes\nlandings 5\nmet speed height ring compass power ground load runway ladder", true)
    }
    fn with(land: Box<dyn Land>, saved: &[u8], free: bool) -> Phone {
        let mut app = App::new(land, saved, false);
        if free {
            app.fly_free();
        }
        app.set_shape((WIDE as u32, TALL as u32));
        app.set_glass(Some(GLASS));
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
    let jet = p.app.frame().player;
    let (_, _, bank) = jet.att.heading_pitch_bank();
    assert!(bank > deg(20.0) && jet.vel.elevation() > deg(5.0), "{bank} {}", jet.vel.elevation());
    p.frames(60 * 8, DeviceInput::default());
    let jet = &p.app.frame().player;
    let (_, _, bank) = jet.att.heading_pitch_bank();
    assert!(bank.abs() < deg(1.5) && jet.vel.elevation().abs() < deg(2.0), "{bank} {}", jet.vel.elevation());
}

#[test]
fn a_thumb_is_the_stick_and_lifting_it_lets_go() {
    let mut p = Phone::stick(Box::new(Plain));
    p.frames(5, REST);
    assert_eq!(p.app.buttons(), Buttons::Lever);
    p.frames(40, DeviceInput { left: [0.6, 0.0], touching: 1, ..Default::default() });
    p.frames(30, DeviceInput::default());
    let bank = |p: &Phone| p.app.frame().player.att.heading_pitch_bank().2;
    let before = bank(&p);
    p.frames(60 * 4, DeviceInput::default());
    assert!(before > deg(15.0) && (bank(&p) - before).abs() < deg(5.0), "{before} {}", bank(&p));
    let mut p = Phone::stick(Box::new(Plain));
    p.slide(1, 0.0, -0.6);
    assert!(p.app.frame().player.vel.elevation() > deg(3.0), "down the glass is back");
}

#[test]
fn the_stick_and_the_lever_take_off() {
    let mut p = Phone::stick(Box::new(Field));
    p.frames(5, REST);
    p.begin(Go::TakeOff);
    p.until("it stands on the runway", 5, REST, |p| p.leg() == Leg::LineUp);
    let more = DeviceInput { triggers: [0.0, 1.0], ..REST };
    p.until("fast enough to lift", 60, more, |p| p.leg() == Leg::Rotate);
    p.until("off the ground", 30, DeviceInput { left: [0.0, -0.7], touching: 1, ..REST }, |p| !p.app.frame().player.on_ground);
    p.until("wheels up", 60, DeviceInput { left: [0.0, -0.1], touching: 1, ..REST }, |p| p.app.frame().player.surfaces.gear == 0.0);
    assert!(p.app.frame().player.alive);
}

#[test]
fn faster_and_slower_are_offered_once_the_thumb_is_busy_flying() {
    let mut p = Phone::new();
    p.frames(60 * 20, DeviceInput::default());
    assert_eq!(p.app.buttons(), Buttons::None, "nobody has flown yet");
    p.slide(7, 0.2, 0.0);
    assert_eq!(p.app.buttons(), Buttons::Speed);
    p.tap(400.0, 200.0);
    assert_eq!(p.app.buttons(), Buttons::None, "not over the menu");
}

#[test]
fn a_tap_opens_the_menu_chooses_a_line_and_beside_it_goes_back() {
    let mut p = Phone::new();
    p.frames(5, DeviceInput::default());
    p.tap(400.0, 200.0);
    assert_eq!(p.app.page(), Page::Paused);
    p.tap(20.0, 20.0);
    assert_eq!(p.app.page(), Page::Flying);
    // "End flight" is last in the second column.
    p.tap(400.0, 200.0);
    p.line(8, 9);
    assert_eq!(p.app.page(), Page::Title);
    p.tap(400.0, 200.0);
    assert_eq!(p.app.page(), Page::Flying);
}

/// Level ground with a runway on it.
struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        300.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        300.0
    }
    fn runway(&self) -> Option<Runway> {
        let threshold = v3(33_000.0, 300.0, 29_700.0);
        Some(Runway { threshold, heading: 5.93, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.2 })
    }
}

impl Phone {
    /// Tap this line of a list of so many.
    fn line(&mut self, i: usize, count: usize) {
        let wide = 1080.0 * WIDE / TALL;
        let [l, t, r, b] = GLASS.lines(wide, count)[i];
        self.tap((l + r) * 0.5 * TALL / 1080.0, (t + b) * 0.5 * TALL / 1080.0);
    }
    /// Something else to fly: which, of the page of them.
    fn begin(&mut self, go: Go) {
        self.tap(400.0, 200.0);
        self.line(2, 9);
        let all = Go::over(&guns_render::guns_world::maps::CANYON);
        let which = all.iter().position(|g| *g == go).expect("it is there");
        self.line(which, all.len());
        assert_eq!(self.app.page(), Page::Flying);
    }
    fn leg(&self) -> Leg {
        self.app.frame().approach.leg
    }
    /// Fly like this until it is so.
    fn until(&mut self, what: &str, seconds: u32, input: DeviceInput, done: impl Fn(&Phone) -> bool) {
        for _ in 0..seconds * 60 {
            if done(self) {
                return;
            }
            self.frames(1, input);
        }
        panic!("{what}: {:?} {:?}", self.app.frame().approach, self.app.frame().player.pos);
    }
    fn faster(&mut self) {
        self.frames(3, DeviceInput { triggers: [0.0, 1.0], ..Default::default() });
    }
}
const REST: DeviceInput = DeviceInput {
    device: Device::Touch as u32,
    buttons: 0,
    pressed: 0,
    keys: 0,
    keys_pressed: 0,
    left: [0.0; 2],
    right: [0.0; 2],
    triggers: [0.0; 2],
    touch: [0.0; 2],
    touching: 0,
    pads: 0,
};
const SLIDE_UP: DeviceInput = DeviceInput { left: [0.0, 1.0], touching: 1, ..REST };

#[test]
fn one_thumb_takes_off() {
    let mut p = Phone::over(Box::new(Field));
    p.frames(5, REST);
    p.begin(Go::TakeOff);
    p.until("it stands on the runway", 5, REST, |p| p.leg() == Leg::LineUp);
    assert_eq!(p.app.buttons(), Buttons::Power);
    p.faster();
    p.until("fast enough to lift", 60, REST, |p| p.leg() == Leg::Rotate);
    p.until("off the ground", 30, SLIDE_UP, |p| !p.app.frame().player.on_ground);
    p.until("wheels up", 60, REST, |p| p.app.frame().player.surfaces.gear == 0.0);
    assert!(p.app.frame().player.alive);
}

#[test]
fn one_thumb_flies_the_overhead_lands_and_lands_again() {
    let mut p = Phone::over(Box::new(Field));
    p.frames(5, REST);
    p.begin(Go::Land);
    assert_eq!((p.leg(), p.app.buttons()), (Leg::Initial, Buttons::None));
    p.until("round to final", 240, REST, |p| p.leg() == Leg::Final);
    assert!(p.app.frame().player.surfaces.gear == 1.0, "the wheels see to themselves");
    p.until("low enough to flare", 120, REST, |p| p.app.frame().approach.flare);
    p.until("down", 30, SLIDE_UP, |p| p.app.frame().player.on_ground);
    p.until("a grade", 60, REST, |p| p.app.frame().approach.grade.is_some());
    assert!(p.app.frame().approach.grade.unwrap() >= 80);
    // Beside the card is the menu, as anywhere.
    p.tap(60.0, 200.0);
    assert_eq!(p.app.page(), Page::Paused);
    p.tap(20.0, 370.0);
    // On its button is another.
    p.tap(370.0, 235.0);
    assert_eq!((p.app.page(), p.leg()), (Page::Flying, Leg::Initial));
}

#[test]
fn going_round_again_climbs_away_and_comes_back_to_land() {
    // High on the approach, and in the last of the flare, where the wheels may touch before the engines answer.
    for low in [false, true] {
        let mut p = Phone::over(Box::new(Field));
        p.frames(5, REST);
        p.begin(Go::StraightIn);
        p.until("on final", 5, REST, |p| p.leg() == Leg::Final);
        assert_eq!(p.app.buttons(), Buttons::GoAround);
        p.until("near the runway", 90, REST, |p| p.app.frame().player.agl < if low { 6.0 } else { 100.0 });
        p.faster();
        p.until("on the way home", 90, REST, |p| p.leg() == Leg::Home);
        assert!(p.app.frame().player.alive && p.app.frame().player.surfaces.gear == 0.0);
        p.until("round to final", 600, REST, |p| p.leg() == Leg::Final);
        p.until("a grade", 180, REST, |p| p.app.frame().approach.grade.is_some());
        assert!(p.app.frame().approach.grade.unwrap() >= 60, "{:?}", p.app.frame().approach.grade);
    }
}

/// The first flight, by finger: past it in one tap, the words said again by touching them, and the menu by
/// touching anything else.
#[test]
fn a_finger_knows_what_it_is_touching_in_the_first_flight() {
    let first = || {
        let mut p = Phone::with(Box::new(Plain), b"", false);
        p.frames(60 * 9, REST);
        p
    };
    let mut p = first();
    assert!(p.app.first_flight() && p.app.caption().line.is_some());
    // On the words, near the top.
    p.tap(420.0, 105.0);
    assert!(p.app.page() == Page::Flying && p.app.first_flight(), "{:?}", p.app.page());
    p.tap(420.0, 230.0);
    assert_eq!(p.app.page(), Page::Paused);

    let mut p = first();
    p.tap(420.0, 60.0);
    assert!(!p.app.first_flight() && p.app.known().pilot);
}

#[test]
fn faster_and_slower_come_with_the_lesson_about_speed() {
    let mut p = Phone::with(Box::new(Plain), b"", false);
    let mut seen = false;
    for _ in 0..60 * 300 {
        let c = p.app.caption();
        let asked = p.app.lesson() == Some(guns_app::teach::Skill::Power);
        if asked {
            seen = true;
            assert_eq!(p.app.buttons(), Buttons::Lever);
        } else if !seen {
            assert_eq!(p.app.buttons(), Buttons::None);
        } else if !asked {
            return;
        }
        use guns_app::teach::Move;
        let input = match c.control.filter(|_| !c.showing) {
            // To climb is to pull, and that is down the glass.
            Some(Move::Fly([right, up])) => DeviceInput { left: [right, -up], touching: 1, ..REST },
            Some(Move::Power(_)) => DeviceInput { triggers: [0.0, 1.0], ..REST },
            Some(Move::Look(_)) => DeviceInput { right: [1.0, 0.0], ..REST },
            _ => REST,
        };
        p.frames(1, input);
    }
    panic!("speed was never asked for");
}
