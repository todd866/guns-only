//! The poorest controller there is, for everything: triggers that are only on and off, no clicks in the sticks, nothing but Menu besides,
//! sticks that never quite come back, and A where B should be. And a remote beside it, to change to at any moment.

use guns_app::foot::guest::Guest;
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Go, Page, Terrain, Told};
use guns_app::mission::Stage;
use guns_core::{Device, DeviceInput, Held, button};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
static VALLEY: LazyLock<Terrain> = LazyLock::new(|| Terrain::new(Arc::new(Ground::read(&Pack::open(&read("world.gwp")).unwrap()).unwrap()), None));
static NORTH: LazyLock<Terrain> = LazyLock::new(|| {
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    Terrain::new(ground, Some(Arc::new(Towns::read(&read("alaska.gwt")).unwrap()))).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

const MODEL: u32 = 77 | guns_core::UNSURE;

/// What such a controller says when its player does this.
fn poor(i: &DeviceInput, was: &mut u32) -> DeviceInput {
    let drift = |[x, y]: [f32; 2], [a, b]: [f32; 2]| [(x + a).clamp(-1.0, 1.0), (y + b).clamp(-1.0, 1.0)];
    let gone = button::L3 | button::R3 | button::OPTIONS;
    let pairs = [(button::A, button::B), (button::B, button::A), (button::X, button::Y), (button::Y, button::X)];
    let four = pairs.iter().fold(0, |all, (b, _)| all | b);
    let swap = |bits: u32| bits & !four & !gone | pairs.iter().filter(|(b, _)| bits & b != 0).fold(0, |all, (_, to)| all | to);
    // A trigger that would be half pulled is one that is pulled half of the time, twice a second.
    *was = was.wrapping_add(1);
    let share = f32::from((*was % 30) as u8) / 30.0 + 0.02;
    DeviceInput {
        left: drift(i.left, [0.21, -0.17]),
        right: drift(i.right, [-0.19, 0.12]),
        triggers: i.triggers.map(|t| if t > share { 1.0 } else { 0.0 }),
        buttons: swap(i.buttons),
        pressed: swap(i.pressed),
        ..*i
    }
}

struct Sofa {
    app: App,
    land: &'static Terrain,
    time: f64,
    count: u32,
}

impl Sofa {
    fn new(land: &'static Terrain, saved: &str) -> Sofa {
        let mut app = App::new(Box::new(land.clone()), format!("begun yes\n{saved}").as_bytes(), false);
        app.set_shape((1_920, 1_080));
        let mut s = Sofa { app, land, time: 0.0, count: 0 };
        s.wait(1.0);
        s
    }
    /// The controller and the remote, which both lie there all the time.
    fn frame(&mut self, pad: &DeviceInput, remote: &DeviceInput) {
        self.time += 1.0 / 60.0;
        let pad = poor(&DeviceInput { device: Device::Pad as u32, pads: 1, ..*pad }, &mut self.count);
        let remote = DeviceInput { device: Device::Remote as u32, pads: 1, ..*remote };
        self.app.advance_all(self.time, &[Held { id: 2, model: MODEL, input: pad }, Held { id: 3, model: 5, input: remote }]);
    }
    fn wait(&mut self, seconds: f64) {
        (0..(seconds * 60.0) as u32).for_each(|_| self.frame(&DeviceInput::default(), &DeviceInput::default()));
    }
    fn press(&mut self, b: u32) {
        self.frame(&DeviceInput { buttons: b, pressed: b, ..Default::default() }, &DeviceInput::default());
        self.wait(0.35);
    }
    fn click(&mut self, b: u32) {
        self.frame(&DeviceInput::default(), &DeviceInput { buttons: b, pressed: b, ..Default::default() });
        self.wait(0.35);
    }
    fn line(&mut self, name: &str, choose: u32) {
        let down = Told::down_to(&self.app.told(), name);
        (0..down.abs()).for_each(|_| self.press(if down > 0 { button::DOWN } else { button::UP }));
        self.press(choose);
    }
}

/// With the setting for it, which can be reached whatever the letters do.
fn swapped() -> String {
    format!("faces {MODEL}\n")
}

#[test]
fn the_setting_is_found_with_the_wrong_letters() {
    let mut s = Sofa::new(&VALLEY, "");
    s.press(button::MENU);
    assert_eq!(s.app.page(), Page::Paused);
    // The near one does not choose, so he tries the one beside it.
    s.line("comfort", button::B);
    s.line("more", button::B);
    s.line("swap a and b, x and y", button::B);
    let saved = s.app.unsaved().expect("it is kept");
    assert!(saved.contains(&swapped()), "{saved}");
    // From here on it does.
    s.line("back", button::A);
    s.line("back to the menu", button::A);
    s.line("resume", button::A);
    assert_eq!(s.app.page(), Page::Flying);
}

#[test]
fn a_whole_day_on_it() {
    let mut s = Sofa::new(&NORTH, &format!("view chase\nover alaska-knik\n{}", swapped()));
    // Days with a chore at the jet.
    s.app.give_mail(guns_app::inbox::TRIAL);
    let mut guest = Guest::new(Device::Pad);
    let reads = |a: &App| a.told().iter().any(|t| t.name == "search");
    s.press(button::MENU);
    s.line("day", button::A);
    let mut until = |s: &mut Sofa, what: &str, most: f64, is: &dyn Fn(&App) -> bool| {
        let from = s.time;
        while !is(&s.app) {
            assert!(s.time - from < most, "{what}: {:?}", s.app.on_foot().map(|f| (f.goal().name.clone(), f.left(), f.drives)));
            let input = s.app.on_foot().map_or(DeviceInput::default(), |f| guest.input(f, s.land, None));
            s.frame(&input, &DeviceInput::default());
        }
        println!("{what}: {:.0} s", s.time - from);
        s.wait(0.35);
    };
    until(&mut s, "to the mail", 700.0, &reads);
    while reads(&s.app) {
        s.press(button::B);
    }
    until(&mut s, "to the jet", 200.0, &reads);
    s.press(button::A);
    assert!(s.app.on_foot().is_none() && s.app.page() == Page::Flying);
    s.wait(60.0);
    s.press(button::MENU);
    s.line("day", button::A);
    until(&mut s, "home", 600.0, &|a| a.on_foot().is_none());
}

/// Every kind of mission, easy and not.
#[test]
fn every_mission_can_be_flown_on_it() {
    let north = [Go::Push, Go::Low, Go::Flypast, Go::Lead, Go::Trail, Go::Duel];
    let valley = [Go::Photographs, Go::Follow, Go::Closed, Go::Loop];
    for easy in [false, true] {
        for go in north.into_iter().chain(valley) {
            let land = if north.contains(&go) { &NORTH } else { &VALLEY };
            let mut s = Sofa::new(land, &format!("{}{}flying {}\n", if north.contains(&go) { "over alaska-low\n" } else { "" }, swapped(), if easy { "easy" } else { "stick" }));
            s.app.fly_to(go, &DeviceInput::default());
            let mut player = Player::new(Device::Pad, Skill::Regular);
            player.easy = easy;
            let from = s.time;
            while s.app.run().is_none_or(|r| r.stage != Stage::Done) {
                assert!(s.time - from < 900.0 && s.app.frame().player.alive, "{go:?} easy {easy}: {:?}", s.app.frame().player.alive);
                let input = player.input(&s.app, 1.0 / 60.0);
                s.frame(&input, &DeviceInput::default());
            }
            println!("{go:?} easy {easy}: {:.0} s", s.time - from);
        }
    }
}

/// Put the one down and take the other up, in the middle of things. The press that does it does nothing else.
#[test]
fn either_can_be_picked_up_at_any_moment() {
    let mut s = Sofa::new(&VALLEY, &format!("flying easy\n{}", swapped()));
    s.frame(&DeviceInput { left: [0.8, 0.0], ..Default::default() }, &DeviceInput::default());
    s.wait(1.0);
    for _ in 0..3 {
        s.click(button::CLICK);
        assert_eq!((s.app.device(), s.app.couch().people()), (Device::Remote, 1));
        s.wait(1.0);
        assert!(s.app.frame().player.throttle < 1.05, "nothing is lit by picking it up");
        s.press(button::A);
        assert_eq!((s.app.device(), s.app.couch().people()), (Device::Pad, 1));
        s.wait(1.0);
    }
    // A stick that has drifted does not take it back.
    s.click(button::CLICK);
    s.wait(20.0);
    assert_eq!(s.app.device(), Device::Remote);
    // With the menu open as well.
    s.click(button::MENU);
    s.wait(1.0);
    s.press(button::DOWN);
    assert_eq!((s.app.page(), s.app.device()), (Page::Paused, Device::Pad));
}
