//! The pilot's own look through the whole app: it turns the picture and nothing else, and stands aside where it should.

use guns_app::runway::Runway;
use guns_app::{App, Go, Land};
use guns_core::units::to_deg;
use guns_core::{Device, DeviceInput, v3};

struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        300.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        300.0
    }
    fn runway(&self) -> Option<Runway> {
        Some(Runway { threshold: v3(33_000.0, 300.0, 29_700.0), heading: 5.93, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.2 })
    }
}

struct Somebody {
    app: App,
    time: f64,
}

impl Somebody {
    fn new(more: &str) -> Somebody {
        let mut app = App::new(Box::new(Field), format!("begun yes\npilot yes\n{more}").as_bytes(), false);
        app.fly_free();
        let mut out = Somebody { app, time: 5.0 };
        out.frame(DeviceInput::default());
        out
    }
    fn frame(&mut self, input: DeviceInput) {
        self.time += 1.0 / 60.0;
        self.app.advance(self.time, &DeviceInput { device: Device::Pad as u32, pads: 1, ..input });
    }
    /// How far the picture is turned up from the nose, and how high and low it sees, degrees.
    fn up(&self) -> f64 {
        let (camera, nose) = (self.app.scene().camera, self.app.frame().player.att);
        to_deg(nose.unrotate(camera.att.forward()).elevation())
    }
    fn width(&self) -> f64 {
        to_deg(self.app.scene().camera.fov_y)
    }
}

/// A roll, a hard pull, a loop, a push and a look to the side.
fn hands(i: usize) -> DeviceInput {
    let (left, right) = match i {
        0..60 => ([0.0, 0.0], [0.0; 2]),
        60..95 => ([0.9, 0.0], [0.0; 2]),
        95..400 => ([0.0, -0.9], [0.0; 2]),
        400..435 => ([-0.8, -0.3], [0.0; 2]),
        435..1100 => ([0.05, -0.75], [0.0; 2]),
        1100..1200 => ([0.0, 0.5], [0.0; 2]),
        _ => ([0.0, -0.6], [0.7, 0.2]),
    };
    DeviceInput { left, right, triggers: [0.0, if i < 500 { 1.0 } else { 0.0 }], ..Default::default() }
}

/// The same hands fly the same flight to the last bit, whatever the picture does.
#[test]
fn it_is_only_the_picture() {
    let all = ["look off\nwidth 60", "look some", "look full\nwidth 90", "look full\nview chase"];
    let mut flights = all.map(Somebody::new);
    let mut turned = [0.0f64; 4];
    for i in 0..1_400 {
        for (f, most) in flights.iter_mut().zip(&mut turned) {
            f.frame(hands(i));
            *most = most.max(if i < 1_200 { f.up() } else { 0.0 });
        }
        let first = flights[0].app.frame().player;
        assert!(flights.iter().all(|f| f.app.frame().player == first), "{i}");
    }
    println!("furthest up: {turned:.1?}");
    assert!(turned[0] < 3.0 && turned[1] > 12.0 && turned[2] > 1.6 * turned[1]);
}

#[test]
fn a_hard_turn_looks_up_and_a_hand_comes_first() {
    let mut p = Somebody::new("view cockpit\nlook full");
    assert!(p.up().abs() < 2.0 && (p.width() - 78.0).abs() < 0.1, "{} {}", p.up(), p.width());
    (0..260).for_each(|i| p.frame(hands(i)));
    let turned = p.up();
    assert!(turned > 20.0 && p.width() > 80.0, "{turned} {}", p.width());
    // The player looks to the left, and the gaze lets go of it.
    (0..30).for_each(|i| p.frame(DeviceInput { right: [-1.0, 0.0], ..hands(200 + i) }));
    assert!(p.up() < 0.3 * turned, "{}", p.up());
}

/// On the way in to land it looks where it lands, however it is flown.
#[test]
fn it_stands_aside_for_a_landing() {
    let mut p = Somebody::new("view cockpit\nlook full");
    p.app.fly_to(Go::StraightIn, &DeviceInput::default());
    for i in 0..240 {
        p.frame(DeviceInput { left: [0.0, if i > 60 { -0.8 } else { 0.0 }], ..Default::default() });
        assert!(p.up() < 3.0, "{i}: {}", p.up());
    }
}

/// The width is turned with left and right, and kept.
#[test]
fn a_television_sees_less_than_a_desk() {
    let mut p = Somebody::new("view cockpit");
    assert_eq!(p.width().round(), 78.0);
    p.app.set_far(true);
    assert_eq!(p.width().round(), 66.0);
    let set = Somebody::new("view cockpit\nwidth 84");
    assert_eq!(set.width().round(), 84.0);
}
