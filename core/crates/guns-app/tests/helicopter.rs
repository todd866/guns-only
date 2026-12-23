//! The helicopter through the whole app: chosen in the pause menu, waited for, flown with each device.

use guns_app::runway::Runway;
use guns_app::{App, Craft, Glass, Go, Land, Page};
use guns_core::{Device, DeviceInput, EventKind, JetKind, V3, button, key};

/// Level grass with a runway and, east of it, a lake.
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

struct Player {
    app: App,
    time: f64,
    device: Device,
}

impl Player {
    fn new(device: Device) -> Player {
        let mut app = App::new(Box::new(Field), b"begun yes", false);
        app.fly_free();
        let mut p = Player { app, time: 5.0, device };
        if device == Device::Touch {
            p.app.set_glass(Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
            p.app.set_shape((844, 390));
        }
        p.frames(5, idle());
        p
    }
    fn frames(&mut self, n: u32, input: DeviceInput) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &DeviceInput { device: self.device as u32, pads: 1, ..input });
        }
    }
    fn press(&mut self, b: u32, k: u32) {
        self.frames(1, DeviceInput { pressed: b, buttons: b, keys_pressed: k, keys: k, ..idle() });
        self.frames(20, idle());
    }
    fn tap(&mut self, touch: [f32; 2]) {
        self.frames(1, DeviceInput { pressed: button::A, touch, ..idle() });
        self.frames(20, idle());
    }
    /// A finger on this line of a page of so many.
    fn tap_line(&mut self, line: usize, of: usize) {
        let wide = 1080.0 * 844.0 / 390.0;
        let glass = Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] };
        let [l, t, r, b] = glass.lines(wide, of)[line];
        self.tap([(l + r) / wide - 1.0, 1.0 - (t + b) / 1080.0]);
    }
    /// The page of things to fly, from the pause menu, and this line of the helicopter's page.
    fn choose_trip(&mut self, trip: Go) {
        let trips: &[Go] = if self.device == Device::Touch { &Go::HELICOPTER } else { &Go::HELICOPTER_FOR_TWO };
        let line = trips.iter().position(|go| *go == trip).unwrap();
        let there: &[Go] = if self.device == Device::Touch { &Go::VALLEY } else { &Go::VALLEY_FOR_TWO };
        let page = there.iter().position(|go| *go == Go::ToHelicopter).unwrap();
        let (menu, down, yes) = match self.device {
            Device::Keyboard => ((0, key::ESCAPE), (0, key::DOWN), (0, key::ENTER)),
            Device::Pad => ((button::MENU, 0), (button::DOWN, 0), (button::A, 0)),
            _ => ((button::MENU, 0), (button::DOWN, 0), (button::CLICK, 0)),
        };
        if self.device == Device::Touch {
            self.tap([0.0, 0.0]);
            // The third of nine, in two columns of five.
            self.tap([-0.4, 0.054]);
            // Which opens the page of whatever is being flown.
            if self.kind() == JetKind::F22 {
                self.tap_line(page, Go::VALLEY.len());
            }
            self.tap_line(line, Go::HELICOPTER.len());
            return;
        }
        self.press(menu.0, menu.1);
        (0..2).for_each(|_| self.press(down.0, down.1));
        self.press(yes.0, yes.1);
        if self.kind() == JetKind::F22 {
            (0..page).for_each(|_| self.press(down.0, down.1));
            self.press(yes.0, yes.1);
        }
        (0..line).for_each(|_| self.press(down.0, down.1));
        self.press(yes.0, yes.1);
    }
    /// The files come after a second, while the jet flies on.
    fn wait(&mut self) {
        assert_eq!((self.app.wants(), self.app.wants()), (Some(Craft::Heron), None), "asked for once");
        self.frames(60, idle());
        assert_eq!((self.app.page(), self.kind()), (Page::Flying, JetKind::F22));
        self.app.arrives(Craft::Heron, true);
        self.frames(2, idle());
        assert_eq!((self.app.page(), self.kind()), (Page::Flying, JetKind::Heron));
    }
    fn kind(&self) -> JetKind {
        self.app.frame().player.kind
    }
    fn agl(&self) -> f64 {
        self.app.frame().player.agl
    }
}

fn idle() -> DeviceInput {
    DeviceInput::default()
}

const ALL: [Device; 4] = [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch];

/// What going up is, on each. The remote's thumb slides the place to go instead.
fn up(device: Device) -> DeviceInput {
    match device {
        Device::Keyboard => DeviceInput { keys: key::W, ..idle() },
        _ => DeviceInput { triggers: [0.0, 1.0], ..idle() },
    }
}

#[test]
fn every_device_chooses_it_waits_for_it_and_lifts_off() {
    for device in ALL {
        let mut p = Player::new(device);
        p.choose_trip(Go::Hover);
        p.wait();
        let stood = p.agl();
        if device == Device::Remote {
            // One short stroke: over there, not off across the country.
            (0..20).for_each(|i| p.frames(1, DeviceInput { touching: 1, touch: [0.0, -0.4 + i as f32 * 0.03], ..idle() }));
            p.frames(300, idle());
        } else {
            p.frames(300, up(device));
        }
        assert!(p.agl() > stood + 3.0, "{device:?}: {} m", p.agl() - stood);
        // And hangs there when it is let go.
        p.frames(600, idle());
        let craft = &p.app.frame().player;
        assert!(craft.alive && craft.vel.length() < 3.0 && craft.agl > stood + 2.0, "{device:?} {:?}", craft.vel);
    }
}

#[test]
fn they_fly_the_way_the_thumb_points_and_stop() {
    for device in [Device::Pad, Device::Keyboard, Device::Touch] {
        let mut p = Player::new(device);
        p.choose_trip(Go::Hover);
        p.wait();
        p.frames(240, up(device));
        let nose = p.app.frame().player.att.forward().flat().unit();
        let ahead = if device == Device::Keyboard { DeviceInput { keys: key::UP, ..idle() } } else { DeviceInput { left: [0.0, 1.0], touching: 1, ..idle() } };
        p.frames(420, ahead);
        let height = p.agl();
        assert!(p.app.frame().player.vel.dot(nose) > 8.0, "{device:?} {:?}", p.app.frame().player.vel);
        p.frames(900, idle());
        assert!((p.agl() - height).abs() < 6.0, "{device:?} it holds its height: {height} and then {}", p.agl());
        assert!(p.app.frame().player.vel.length() < 1.5, "{device:?} {:?}", p.app.frame().player.vel);
    }
}

#[test]
fn somebody_who_goes_elsewhere_meanwhile_is_left_alone_and_a_failure_says_so() {
    let mut p = Player::new(Device::Pad);
    p.choose_trip(Go::Ship);
    assert_eq!(p.app.wants(), Some(Craft::Heron));
    p.app.fly_to(Go::About, &idle());
    p.frames(5, idle());
    p.app.arrives(Craft::Heron, true);
    p.frames(2, idle());
    assert_eq!((p.app.page(), p.kind()), (Page::Flying, JetKind::F22));
    // The next time there is nothing to wait for.
    p.choose_trip(Go::Ship);
    assert_eq!((p.app.page(), p.kind()), (Page::Flying, JetKind::Heron));

    let mut p = Player::new(Device::Pad);
    p.choose_trip(Go::Rescue);
    assert_eq!(p.app.wants(), Some(Craft::Heron));
    p.app.arrives(Craft::Heron, false);
    p.frames(5, idle());
    assert_eq!((p.app.page(), p.kind()), (Page::Flying, JetKind::F22));
    // It can be asked for again.
    p.choose_trip(Go::Rescue);
    assert_eq!(p.app.wants(), Some(Craft::Heron));
}

#[test]
fn another_flight_leads_back_to_the_jet_and_so_does_the_end() {
    let mut p = Player::new(Device::Pad);
    p.choose_trip(Go::Ship);
    p.wait();
    p.app.fly_to(Go::TakeOff, &idle());
    p.frames(5, idle());
    assert_eq!((p.app.page(), p.kind()), (Page::Flying, JetKind::F22));
    p.choose_trip(Go::Rescue);
    assert_eq!(p.kind(), JetKind::Heron);
    p.press(button::MENU, 0);
    (0..12).for_each(|_| p.press(button::DOWN, 0));
    p.press(button::A, 0);
    assert_eq!((p.app.page(), p.kind()), (Page::Title, JetKind::F22));
}

#[test]
fn easy_help_is_the_default_and_a_change_is_kept() {
    let mut p = Player::new(Device::Pad);
    p.choose_trip(Go::Hover);
    p.wait();
    p.press(button::LEFT, 0);
    let saved = p.app.unsaved().unwrap();
    assert!(saved.contains("helicopter steady") && saved.contains("laws corrected"), "{saved}");
}

/// Dropped from high up it breaks, says why, and begins again where it did.
#[test]
fn a_crash_begins_the_same_trip_again() {
    let mut p = Player::new(Device::Keyboard);
    p.choose_trip(Go::Hover);
    p.wait();
    let from = p.app.frame().player.pos;
    // No help at all, up for a while, and then the lever down.
    (0..2).for_each(|_| p.press(0, key::T));
    p.frames(420, DeviceInput { keys: key::W, ..idle() });
    let mut broken = false;
    for _ in 0..60 * 40 {
        p.frames(1, DeviceInput { keys: key::S | key::UP, ..idle() });
        broken |= p.app.frame().events.iter().any(|e| e.kind == EventKind::CrashedGround) || !p.app.frame().player.alive;
        if broken {
            break;
        }
    }
    assert!(broken, "{:?}", p.app.frame().player.pos);
    p.frames(60 * 4, idle());
    let craft = &p.app.frame().player;
    assert!(craft.alive && craft.kind == JetKind::Heron && (craft.pos - from).length() < 2.0, "{:?}", craft.pos);
}

/// On the web page a rough map of the land is there first, without a runway, and here it is forty metres out.
struct Rough;
impl Land for Rough {
    fn height(&self, _: f64, _: f64) -> f64 {
        40.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        40.0
    }
    fn is_whole(&self) -> bool {
        false
    }
}

#[test]
fn it_waits_for_all_of_the_land_as_well() {
    let mut p = Player::new(Device::Pad);
    p.app.land_arrives(Box::new(Rough));
    p.app.fly_to(Go::Hover, &idle());
    assert_eq!(p.app.wants(), Some(Craft::Heron));
    p.app.arrives(Craft::Heron, true);
    p.frames(60, idle());
    assert_eq!(p.kind(), JetKind::F22);
    p.app.land_arrives(Box::new(Field));
    p.frames(2, idle());
    assert_eq!(p.kind(), JetKind::Heron);
    assert!(p.agl() < 3.0, "it stands on the ground: {} m", p.agl());
}

/// The first time there are a few things to try, drawn for what is in the hands, and never again.
#[test]
fn the_first_time_there_is_a_short_list_of_things_to_try() {
    use guns_app::teach::Move;
    for device in [Device::Keyboard, Device::Pad, Device::Touch, Device::Remote] {
        let mut p = Player::new(device);
        p.app.fly_to(Go::Hover, &idle());
        p.app.arrives(Craft::Heron, true);
        p.frames(2, idle());
        assert_eq!(p.app.frame().player.kind, JetKind::Heron);
        let from = p.time;
        while p.app.tries().is_some() || p.time - from < 1.0 {
            let input = match (device, p.app.caption().control) {
                (Device::Keyboard, Some(Move::Fly(_))) => DeviceInput { keys: key::RIGHT, ..idle() },
                (Device::Keyboard, Some(Move::Power(_))) => DeviceInput { keys: key::W, ..idle() },
                (Device::Keyboard, Some(Move::Turn(_))) => DeviceInput { keys: key::D, ..idle() },
                (Device::Remote, Some(Move::Fly(_))) => DeviceInput { touching: 1, touch: [((p.time - from) as f32 * 0.4).min(0.9), 0.0], ..idle() },
                (Device::Pad | Device::Touch, Some(Move::Fly(_))) => DeviceInput { left: [1.0, 0.0], touching: 1, ..idle() },
                (_, Some(Move::Power(_))) => DeviceInput { triggers: [0.0, 1.0], ..idle() },
                (_, Some(Move::Turn(_))) => DeviceInput { right: [1.0, 0.0], ..idle() },
                _ => idle(),
            };
            p.frames(1, input);
            let jet = &p.app.frame().player;
            assert!(jet.alive && p.time - from < 60.0, "{device:?} {:?} {:?} at {:.1} m/s", p.app.lesson(), p.app.tries().map(|t| t.marks().to_vec()), jet.vel.length());
        }
        println!("{device:?}: {:.0} s", p.time - from);
        p.app.fly_to(Go::Hover, &idle());
        p.frames(30, idle());
        assert!(p.app.tries().is_none(), "once is enough");
    }
}
