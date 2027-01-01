//! The helicopter through the whole app: chosen in the pause menu, waited for, flown with each device.

use guns_app::helo_guest::Pilot;
use guns_app::runway::Runway;
use guns_app::{App, Craft, Glass, Go, Land, Page};
use guns_core::{Device, DeviceInput, EventKind, JetKind, V3, button, key};

mod by_name;
use by_name::Menus;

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
    /// The page of things to fly, from the pause menu, and one of the helicopter's.
    fn choose_trip(&mut self, trip: Go) {
        match self.device {
            Device::Keyboard => self.press(0, key::ESCAPE),
            Device::Touch => self.tap([0.0, 0.0]),
            _ => self.press(button::MENU, 0),
        }
        self.choose(trip);
    }
    /// However many lines down it is, up to it and no further.
    fn to(&mut self, name: &str) {
        let way = self.app.way(name);
        if self.device == Device::Touch {
            // A tap on each page on the way, in settings too.
            return self.app.taps(name).into_iter().for_each(|at| self.tap(at));
        }
        let keys = self.device == Device::Keyboard;
        // Every press but the last is on the way: a page of settings may be opened to get there.
        for step in &way[..way.len() - 1] {
            let b = if keys { 0 } else { step.button() };
            let k = if keys { step.key() } else { 0 };
            self.press(if step.is_choose() && !keys { button::A } else { b }, k);
        }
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

impl Menus for Player {
    fn app(&self) -> &App {
        &self.app
    }
    /// On glass a finger both goes to a line and touches it, and touching a line again turns it.
    fn line(&mut self, name: &str) {
        self.to(name);
        match self.device {
            Device::Keyboard => self.press(0, key::ENTER),
            Device::Pad => self.press(button::A, 0),
            Device::Touch => {}
            _ => self.press(button::CLICK, 0),
        }
    }
    fn left(&mut self, name: &str) {
        self.to(name);
        match self.device {
            Device::Keyboard => self.press(0, key::LEFT),
            Device::Touch => {}
            _ => self.press(button::LEFT, 0),
        }
    }
}

fn idle() -> DeviceInput {
    DeviceInput::default()
}

const ALL: [Device; 4] = [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch];

/// What going up is, on each. On a controller the right stick is the collective; on the remote it is the middle.
fn up(device: Device) -> DeviceInput {
    match device {
        Device::Keyboard => DeviceInput { keys: key::W, ..idle() },
        Device::Remote => DeviceInput { buttons: button::CLICK, ..idle() },
        Device::Pad => DeviceInput { right: [0.0, 1.0], ..idle() },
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
        if device == Device::Pad || device == Device::Keyboard {
            // By its own controls. The collective comes up and it lifts, and let go the lever stays where it was put. Nothing
            // holds it over the field: with nobody on the pedals the nose goes round.
            // The lever comes up at its own pace: on a controller the stick is held up for three seconds, and on keys W is held.
            let high = |p: &Player| p.agl() - stood;
            for _ in 0..60 * 8 {
                p.frames(1, up(device));
                if high(&p) > 1.5 {
                    break;
                }
            }
            assert!(high(&p) > 1.0, "{device:?}: {} m after the collective came up", high(&p));
            let nose = p.app.frame().player.att.heading_pitch_bank().0;
            p.frames(600, idle());
            let craft = &p.app.frame().player;
            let turned = (craft.att.heading_pitch_bank().0 - nose).abs().to_degrees();
            assert!(craft.agl > stood + 0.5, "{device:?}: the lever did not stay where it was put: {} m", craft.agl - stood);
            assert!(!craft.alive || craft.vel.length() >= 3.0 || turned >= 30.0, "{device:?}: it hangs there by itself: {:?} {turned}", craft.vel);
            continue;
        }
        p.frames(300, up(device));
        assert!(p.agl() > stood + 3.0, "{device:?}: {} m", p.agl() - stood);
        // And hangs there when it is let go.
        p.frames(600, idle());
        let craft = &p.app.frame().player;
        assert!(craft.alive && craft.vel.length() < 3.0 && craft.agl > stood + 2.0, "{device:?} {:?}", craft.vel);
    }
}

/// On glass, where the aircraft is flown for the player, a thumb points and letting go is a hover. On a controller and on keys it
/// is not: the cyclic goes to the blades, and leaning takes stopping.
#[test]
fn a_thumb_on_glass_flies_the_way_it_points_and_stops() {
    let device = Device::Touch;
    let mut p = Player::new(device);
    p.choose_trip(Go::Hover);
    p.wait();
    p.frames(240, up(device));
    let nose = p.app.frame().player.att.forward().flat().unit();
    let ahead = DeviceInput { left: [0.0, 1.0], touching: 1, ..idle() };
    p.frames(420, ahead);
    let height = p.agl();
    assert!(p.app.frame().player.vel.dot(nose) > 8.0, "{device:?} {:?}", p.app.frame().player.vel);
    p.frames(900, idle());
    assert!((p.agl() - height).abs() < 6.0, "{device:?} it holds its height: {height} and then {}", p.agl());
    assert!(p.app.frame().player.vel.length() < 1.5, "{device:?} {:?}", p.app.frame().player.vel);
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
    // The end of the flight is the last line but one of the page, where the main menu is the way out.
    for step in p.app.way("end") {
        p.press(if step.is_choose() { button::A } else { step.button() }, 0);
    }
    assert_eq!((p.app.page(), p.kind()), (Page::Title, JetKind::F22));
}

/// The stabilisation is on by default, and the cross switches it off for good.
#[test]
fn the_stabilisation_is_on_by_default_and_switched_off_is_kept() {
    let mut p = Player::new(Device::Pad);
    p.choose_trip(Go::Hover);
    p.wait();
    p.press(button::LEFT, 0);
    let saved = p.app.unsaved().unwrap();
    assert!(saved.contains("helicopter none") && saved.contains("laws corrected"), "{saved}");
    // And back on.
    p.press(button::LEFT, 0);
    assert!(p.app.unsaved().unwrap().contains("helicopter steady"), "{}", p.app.unsaved().unwrap());
}

/// Dropped from high up it breaks, says why, and begins again where it did.
#[test]
fn a_crash_begins_the_same_trip_again() {
    let mut p = Player::new(Device::Keyboard);
    p.choose_trip(Go::Hover);
    p.wait();
    let from = p.app.frame().player.pos;
    // The lever up for a while, and then right back.
    p.frames(300, DeviceInput { keys: key::W, ..idle() });
    let mut broken = false;
    for _ in 0..60 * 40 {
        p.frames(1, DeviceInput { keys: key::S, ..idle() });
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

/// The first time there are a few things to try, drawn for what is in the hands, and never again. By its own controls the list has
/// no "let go" in it, since nothing stops it, and whoever tries it is careful: the instructor's own hand is at the controls.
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
        if matches!(device, Device::Pad | Device::Keyboard) {
            // By its own controls. The instructor's own hand is at them, as careful as anybody could be: up to three metres
            // and held there, on until it is going, stopped again, and the nose round a little.
            let marks = p.app.tries().unwrap().marks().to_vec();
            assert_eq!(marks.len(), 3, "up, go and turn: letting go is nothing to try by its own controls");
            let (stood, began, nose) = (p.agl(), p.app.frame().player.pos, p.app.frame().player.att.heading_pitch_bank().0);
            let ahead = V3::from_heading(nose, 0.0);
            let home = |along: f64| V3 { y: began.y + 3.0, ..began + ahead * along };
            let mut pilot = Pilot::seeing(device);
            pilot.over(began, nose);
            let (mut raised, mut went, mut back, mut turned) = (false, false, false, false);
            while p.app.tries().is_some() {
                let jet = &p.app.frame().player;
                let done = p.app.tries().unwrap().marks().to_vec();
                let (speed, off) = (jet.vel.flat().length(), (jet.pos - began).flat().length());
                if !raised && jet.agl > stood + 2.5 {
                    pilot.over(home(0.0), nose);
                    raised = true;
                } else if raised && !went && done[0] {
                    pilot.over(home(30.0), nose);
                    went = true;
                } else if went && !back && done[1] && off > 12.0 {
                    pilot.over(home(0.0), nose);
                    back = true;
                } else if back && !turned && speed < 2.0 && off < 8.0 {
                    pilot.over(home(0.0), nose + 1.0);
                    turned = true;
                }
                let input = pilot.input(p.app.helicopter().unwrap(), &Field);
                p.frames(1, input);
                let jet = &p.app.frame().player;
                assert!(jet.alive && p.time - from < 120.0, "{device:?} {:?} at {:.1} m/s, {:.1} m up", p.app.tries().map(|t| t.marks().to_vec()), jet.vel.length(), jet.agl - stood);
            }
            println!("{device:?} by its own controls: {:.0} s", p.time - from);
        } else {
            while p.app.tries().is_some() || p.time - from < 1.0 {
                let input = match (device, p.app.caption().control) {
                    (Device::Remote, Some(Move::Fly(_))) => DeviceInput { left: [0.7, 0.0], ..idle() },
                    (Device::Touch, Some(Move::Fly(_))) => DeviceInput { left: [1.0, 0.0], touching: 1, ..idle() },
                    (_, Some(Move::Power(_))) => up(device),
                    (_, Some(Move::Turn(_))) => DeviceInput { right: [1.0, 0.0], ..idle() },
                    _ => idle(),
                };
                p.frames(1, input);
                let jet = &p.app.frame().player;
                assert!(jet.alive && p.time - from < 60.0, "{device:?} {:?} at {:.1} m/s", p.app.tries().map(|t| t.marks().to_vec()), jet.vel.length());
            }
            println!("{device:?}: {:.0} s", p.time - from);
        }
        p.app.fly_to(Go::Hover, &idle());
        p.frames(30, idle());
        assert!(p.app.tries().is_none(), "once is enough");
    }
}
