//! The pilot's own look through the whole app: it turns the picture and nothing else, and stands aside where it should.

use guns_app::runway::Runway;
use guns_app::{App, Go, Land};
use guns_core::units::to_deg;
use guns_core::{Device, DeviceInput, key, v3};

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
        // A look to the side.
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
    assert!(p.up().abs() < 2.0 && (p.width() - 42.0).abs() < 0.1, "{} {}", p.up(), p.width());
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
    assert_eq!(p.width().round(), 42.0);
    p.app.set_far(true);
    assert_eq!(p.width().round(), 39.0);
    let set = Somebody::new("view cockpit\nwidth 84");
    assert_eq!(set.width().round(), 84.0);
}

/// How far and how fast the view goes up from the nose, degrees and degrees a second, when the stick or the key is back for so long, and
/// how much the nose itself does.
fn pulled(device: Device, seconds: f64) -> (f64, f64, f64) {
    let mut p = Somebody::new("view cockpit\nlook full");
    let (mut most, mut quickest, mut was) = (0.0f64, 0.0f64, p.up());
    let mut nose = 0.0f64;
    let from = p.app.frame().player.att;
    for i in 0..150 {
        let held = f64::from(i) / 60.0 < seconds;
        p.time += 1.0 / 60.0;
        let input = match device {
            Device::Keyboard => DeviceInput { keys: if held { key::DOWN } else { 0 }, ..Default::default() },
            _ => DeviceInput { left: [0.0, if held { -1.0 } else { 0.0 }], pads: 1, ..Default::default() },
        };
        p.app.advance(p.time, &DeviceInput { device: device as u32, ..input });
        let up = p.up();
        (most, quickest, was) = (most.max(up), quickest.max((up - was).abs() * 60.0), up);
        nose = nose.max(to_deg(from.unrotate(p.app.frame().player.att.forward()).elevation()));
    }
    (most, quickest, nose)
}

/// A tap moves the nose and leaves the view with it; a pull that is held brings the view up into the turn.
#[test]
fn a_tap_is_not_a_turn() {
    for device in [Device::Pad, Device::Keyboard] {
        let all: Vec<_> = [0.1, 0.2, 0.3, 0.5, 1.0, 2.5].map(|s| (s, pulled(device, s))).into();
        for (s, (most, quickest, nose)) in &all {
            println!("{device:?} {s:.1} s: up {most:.1} degrees at up to {quickest:.0} a second, the nose {nose:.1}");
        }
        for (s, (most, quickest, _)) in &all[..3] {
            assert!(*most < 1.5 && *quickest < 8.0, "{device:?} a tap of {s} s: {most} at {quickest}");
        }
        assert!(all[3..].iter().all(|a| a.1.1 < 48.0), "{device:?}: no quicker when it is held");
        assert!(all[5].1.0 > 20.0, "{device:?} held: {:?}", all[5]);
    }
}

/// A sustained pull should not drive either end of the combiner sill out of frame.
/// Use the same eye and clear aperture as the renderer.
#[test]
fn an_automatic_look_keeps_the_lower_rim_in_view() {
    for width in [60, 66, 78, 90] {
        let mut p = Somebody::new(&format!("view cockpit\nlook full\nwidth {width}"));
        let mut low = 1.0_f64;
        for i in 0..1_200 {
            p.frame(hands(i));
            let scene = p.app.scene();
            let jet = scene.frame.player;
            use guns_render::models::combiner;
            let [_, _, left, right] = combiner::APERTURE;
            for point in [left, right] {
                let corner = jet.pos + jet.att.rotate(combiner::EYE + point);
                let (_, y) = scene.camera.project(16.0 / 9.0, corner).unwrap();
                low = low.min(y);
                assert!(y >= -1.0, "width {width}, frame {i}, rim at {y}");
            }
        }
        println!("width {width}, least clearance {:.1}%", (low + 1.0) * 50.0);
    }
}

#[test]
fn looking_down_settles_on_the_instruments_without_moving_the_jet() {
    let mut normal = Somebody::new("view cockpit\nlook off");
    let mut fixed = Somebody::new("view cockpit\nlook off\nwidth 84");
    let mut ahead = Somebody::new("view cockpit\nlook off");
    for i in 0..100 {
        let look = DeviceInput { right: [0.0, if i < 70 { -1.0 } else { 0.0 }], ..Default::default() };
        let last = guns_core::math::tan(normal.width().to_radians()*0.5);
        normal.frame(look);
        fixed.frame(look);
        ahead.frame(DeviceInput::default());
        assert_eq!(normal.app.frame().player, ahead.app.frame().player);
        assert_eq!(fixed.width().round(), 84.0);
        if i == 24 {
            assert!(normal.width() > 64.0);
        }
        if (27..86).contains(&i) {
            let ratio = guns_core::math::tan(normal.width().to_radians()*0.5)/last;
            assert!(guns_core::math::ln(ratio).abs() <= 3.5/60.0 + 1e-7, "{i} {ratio}");
        }
        if i == 69 {
            // The Eagle's wide display and outboard repeaters share the 16:9 view.
            assert!(!normal.app.frame().player.surfaces.viper_panel);
            assert!((normal.up()+42.0).abs() < 1.0, "{}", normal.up());
            assert_eq!(normal.width().round(), 40.0);
            assert!(fixed.up() < -80.0);
        }
    }
    assert!(normal.up().abs()<1.0);
    assert_eq!(normal.width().round(),42.0);
}

#[test]
fn gear_selector_leads_the_wheels_in_the_pilots_view() {
    use guns_core::frame::GearIndication::*;
    for device in [Device::Keyboard,Device::Pad] {
        let mut p = Somebody::new("view cockpit\nflying stick");
        let mut fly = |select| {
            p.time += 1.0/60.0;
            let mut input = DeviceInput { device: device as u32, ..Default::default() };
            if device == Device::Pad {
                input.pads = 1;
                if select { input.pressed = guns_core::button::DOWN; input.buttons = input.pressed; }
            } else if select {
                input.keys_pressed = key::G;
                input.keys = key::G;
            }
            p.app.advance(p.time,&input);
            let s = p.app.frame().player.surfaces;
            (s.gear_status(),s.gear)
        };
        for _ in 0..30 { fly(false); }
        assert_eq!(fly(false),(Up,0.0));
        assert_eq!(fly(true),(Lowering,0.0),"{device:?}");
        for _ in 0..420 { fly(false); }
        assert_eq!(fly(false),(Down,1.0));
        assert_eq!(fly(true),(Raising,1.0));
        for _ in 0..120 { fly(false); }
        let (stage,leg) = fly(true);
        assert_eq!(stage,Lowering);
        assert!(leg>0.0 && leg<1.0);
    }
}
