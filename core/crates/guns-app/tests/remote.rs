//! Everything with one thumb on the ring and the other on Play/Pause: the remote as it lies in the hands, sideways for play and
//! upright in menus. What a script wants to do goes through a thumb here, which can be in only one place at a time.
//! `cargo test -p guns-app --test remote -- --nocapture` tells how long each part took.

use guns_app::flight::Begin;
use guns_app::foot::guest::Guest;
use guns_app::remote::End;
use guns_app::{App, Go, Page, Terrain, Told};
use guns_core::frame::Leg;
use guns_core::units::KT;
use guns_core::{Device, DeviceInput, button};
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

/// Two thumbs and a remote. One moves about the ring and its middle at the speed of a thumb, and the other is on Play/Pause.
struct Hands {
    end: End,
    /// Where the first thumb is, right and up as the player sees it, and what it was pressing.
    at: [f32; 2],
    was: u32,
}

impl Hands {
    /// What the remote says when the player wants this: a stick, the middle, and Play/Pause.
    fn hold(&mut self, wants: &DeviceInput) -> DeviceInput {
        let [x, y] = wants.left;
        let long = (x * x + y * y).sqrt();
        let presses = long > 0.72;
        let to = if wants.buttons & button::CLICK != 0 || long < 0.05 { [0.0; 2] } else { [x, y].map(|v| v / long * if presses { 0.95 } else { 0.35 + 0.65 * long / 0.7 }) };
        // From one side to the other in about a sixth of a second.
        let gap = [to[0] - self.at[0], to[1] - self.at[1]];
        let far = (gap[0] * gap[0] + gap[1] * gap[1]).sqrt();
        let step = if far > 0.2 { 0.2 / far } else { 1.0 };
        self.at = [self.at[0] + gap[0] * step, self.at[1] + gap[1] * step];
        let there = far * (1.0 - step) < 0.05;
        // The remote lies on its side, so its own right is away from him with the ring on the left.
        let own = |[x, y]: [f32; 2]| if self.end == End::Left { [y, -x] } else { [-y, x] };
        let touch = own(self.at);
        let mut buttons = wants.buttons & !(button::CLICK | button::UP | button::DOWN | button::LEFT | button::RIGHT);
        if there && wants.buttons & button::CLICK != 0 {
            buttons |= button::CLICK;
        } else if there && presses {
            buttons |= if touch[0].abs() > touch[1].abs() { if touch[0] > 0.0 { button::RIGHT } else { button::LEFT } } else if touch[1] > 0.0 { button::UP } else { button::DOWN };
        }
        let pressed = buttons & !self.was;
        self.was = buttons;
        DeviceInput { device: Device::Remote as u32, touch, touching: 1, buttons, pressed, ..Default::default() }
    }
}

struct Player {
    app: App,
    land: &'static Terrain,
    hands: Hands,
    guest: Guest,
    time: f64,
    /// Every button that was ever used.
    used: u32,
}

impl Player {
    fn new(land: &'static Terrain, saved: &str, end: End) -> Player {
        let ring = if end == End::Right { "ring right\n" } else { "" };
        let mut app = App::new(Box::new(land.clone()), format!("begun yes\n{ring}{saved}").as_bytes(), false);
        app.set_shape((1_920, 1_080));
        let mut p = Player { app, land, hands: Hands { end, at: [0.0; 2], was: 0 }, guest: Guest::new(Device::Remote), time: 0.0, used: 0 };
        p.wait(0.1);
        p
    }
    fn frame(&mut self, wants: &DeviceInput) {
        self.time += 1.0 / 60.0;
        let input = self.hands.hold(wants);
        self.used |= input.buttons;
        self.app.advance(self.time, &input);
    }
    fn hold(&mut self, left: [f32; 2], buttons: u32, seconds: f64) {
        (0..(seconds * 60.0).round() as u32).for_each(|_| self.frame(&DeviceInput { left, buttons, ..Default::default() }));
    }
    fn wait(&mut self, seconds: f64) {
        self.hold([0.0; 2], 0, seconds);
    }
    /// In a menu it is upright, and the ring is what it says.
    fn push(&mut self, b: u32) {
        self.used |= b;
        for (buttons, n) in [(b, 4), (0, 20)] {
            for i in 0..n {
                self.time += 1.0 / 60.0;
                self.app.advance(self.time, &DeviceInput { device: Device::Remote as u32, buttons, pressed: if i == 0 { buttons } else { 0 }, ..Default::default() });
            }
        }
    }
    fn line(&mut self, name: &str) {
        assert!(self.app.told().iter().any(|t| t.name == name), "{name} in {:?}", self.app.told().iter().map(|t| &t.name).collect::<Vec<_>>());
        let down = Told::down_to(&self.app.told(), name);
        (0..down.abs()).for_each(|_| self.push(if down > 0 { button::DOWN } else { button::UP }));
        self.push(button::CLICK);
    }
    fn menu(&mut self, name: &str) {
        self.push(button::MENU);
        assert_eq!(self.app.page(), Page::Paused);
        self.line(name);
    }
    fn until(&mut self, what: &str, most: f64, mut wants: impl FnMut(&App, f64) -> DeviceInput, is: impl Fn(&App) -> bool) {
        let from = self.time;
        while !is(&self.app) {
            let f = self.app.frame();
            assert!(self.time - from < most && f.player.alive, "{what}: {:?} {:?} {:?}", f.approach.leg, f.taxi, self.app.on_foot().map(|f| (f.goal().name.clone(), f.left())));
            let input = wants(&self.app, self.time - from);
            self.frame(&input);
        }
        println!("{what}: {:.0} s", self.time - from);
    }
    /// Whatever there is to do on foot and at the wheel.
    fn errand(&mut self, what: &str, most: f64, is: impl Fn(&App) -> bool) {
        let from = self.time;
        while !is(&self.app) {
            assert!(self.time - from < most, "{what}: {:?}", self.app.on_foot().map(|f| (f.leg, f.drives, f.here(), f.left(), f.goal().name.clone(), f.point())));
            let input = self.app.on_foot().map_or(DeviceInput::default(), |f| self.guest.input(f, self.land, None));
            self.frame(&input);
        }
        println!("{what}: {:.0} s", self.time - from);
        self.wait(0.3);
    }
}

fn nothing(_: &App, _: f64) -> DeviceInput {
    DeviceInput::default()
}
fn throttle(p: &Player) -> f64 {
    p.app.frame().player.throttle
}
const FOUR: u32 = button::UP | button::DOWN | button::LEFT | button::RIGHT | button::CLICK | button::PLAY_PAUSE | button::MENU;

/// Off the runway, about for a while, home, down, and back to the ramp, whichever way round it is held.
#[test]
fn a_whole_flight() {
    for end in [End::Left, End::Right] {
        let mut p = Player::new(&VALLEY, "", end);
        p.app.start(Begin::Runway);
        p.wait(2.0);
        assert_eq!(p.app.frame().approach.leg, Leg::LineUp);
        p.hold([0.0; 2], button::CLICK, 0.3);
        // Not another touch until the wheels are up.
        p.until("off the ground", 60.0, nothing, |a| !a.frame().player.on_ground && a.frame().player.agl > 30.0);
        p.until("clean", 30.0, nothing, |a| a.frame().player.surfaces.gear == 0.0 && a.frame().approach.leg == Leg::None);
        // Clean and in the open air, the engine is at full power, with the burner, by itself: the middle is the gun here. Before
        // it held the speed it had and one press on the middle was everything (owner, 24 December 2026).
        p.wait(5.0);
        assert!(throttle(&p) > 1.9 && p.app.note() != Some("MIDDLE: FULL"), "full power by itself: {}", throttle(&p));
        let left = p.app.frame().player.ammo;
        p.hold([0.0; 2], button::CLICK, 0.5);
        assert!(p.app.frame().player.ammo < left && throttle(&p) > 1.9, "the middle fires, {} rounds, and does nothing to the speed", left - p.app.frame().player.ammo);
        // The other thumb slows it down for as long as it is held, brake and all, and letting go is everything again. The
        // engines run down and the brake comes out first, and then it loses speed.
        p.hold([0.0; 2], button::PLAY_PAUSE, 1.5);
        let still = p.app.frame().player.cas;
        p.hold([0.0; 2], button::PLAY_PAUSE, 3.0);
        assert!(throttle(&p) < 0.1 && p.app.frame().player.surfaces.brake > 0.5 && p.app.frame().player.cas < still - 10.0 * KT, "{} of the lever, brake {}, {} kt after 1.5 s and {} after 4.5", throttle(&p), p.app.frame().player.surfaces.brake, still / KT, p.app.frame().player.cas / KT);
        p.wait(1.0);
        assert!(p.app.frame().player.surfaces.brake < 0.1 && throttle(&p) > 1.9, "let go, and everything is on again");
        // Out here the ring is the jet's own stick, as it has been since the owner flew it on 24 December 2026: a moment to the
        // right rolls it, the bank stays, and it goes on round that way. Before, the thumb said how far to lean and never more than
        // 75 degrees, and the wings came level when it lifted.
        let way = p.app.frame().player.vel.heading();
        p.hold([1.0, 0.0], 0, 0.4);
        let banked = p.app.frame().player;
        assert!(banked.att.up().x > 0.4 && banked.att.up().y > 0.2, "banked to the right: up {:?}", banked.att.up());
        p.wait(4.0);
        let gone = p.app.frame().player;
        // How far round it goes at one G depends on how fast it is, and with the engine at full power it is fast.
        let ought = 0.5 * guns_core::math::G0 * gone.att.up().x * 4.0 / gone.vel.length();
        let round = guns_core::math::wrap_pi(gone.vel.heading() - way);
        assert!(round > ought && gone.att.up().x > 0.3 && gone.att.up().y > 0.0, "to the right it goes on round to the right, by {round:.3} and at least {ought:.3}, and stays banked: {:?}", gone.att.up());
        // Toward him is a pull, and as hard as the jet goes.
        p.hold([0.0, -1.0], 0, 0.6);
        assert!(p.app.frame().player.g > 3.0 && p.app.frame().player.vel.y > 10.0, "toward him is up: {} G", p.app.frame().player.g);
        // And a moment the other way brings the wings back.
        p.hold([-1.0, 0.0], 0, 0.4);
        p.wait(2.0);
        let level = p.app.frame().player;
        assert!(level.att.up().x.abs() < 0.5 && level.att.up().y > 0.8, "back the other way: up {:?}", level.att.up());

        p.menu("home");
        assert_eq!(p.app.frame().approach.leg, Leg::Home);
        // All the way round he taps, for no reason, and never once does it light.
        let mut lit: f64 = 0.0;
        let from = p.time;
        while p.app.frame().approach.leg != Leg::RollOut {
            let t = p.time - from;
            assert!(t < 900.0 && p.app.frame().player.alive, "{:?} {:?}", p.app.frame().approach.leg, p.app.frame().player.pos);
            let on = t % 7.0 < 0.1;
            let b = if ((t / 7.0) as u32).is_multiple_of(2) { button::CLICK } else { button::PLAY_PAUSE };
            p.frame(&DeviceInput { buttons: if on { b } else { 0 }, ..Default::default() });
            lit = if p.app.frame().approach.leg == Leg::Home { lit } else { lit.max(throttle(&p)) };
        }
        println!("home and down: {:.0} s", p.time - from);
        assert!(lit < 1.05, "{lit}");
        p.until("stopped", 120.0, nothing, |a| a.frame().approach.grade.is_some());
        println!("grade {:?}", p.app.frame().approach.grade);
        assert!(p.app.frame().approach.grade.unwrap() > 60);
        assert_eq!(p.used & !FOUR, 0);
    }
}

/// From cold on the ramp to the runway behind somebody, and off a runway back to the ramp: it rolls by itself, and stops when told.
#[test]
fn out_to_the_runway_and_in_from_it() {
    let mut p = Player::new(&NORTH, "over alaska-ramp-06\n", End::Left);
    p.app.fly_to(Go::Ramp06, &DeviceInput::default());
    p.wait(1.0);
    assert!(p.app.frame().taxi.on);
    // The middle, whenever it says so, and to go on. Play/Pause behind somebody.
    let hand = |a: &App, t: f64| {
        let f = a.frame();
        let near = f.taxi.gap.is_some_and(|g| g < 45.0) || f.taxi.held;
        let b = if near && f.player.vel.length() > 0.2 { button::PLAY_PAUSE } else if !near && f.player.vel.length() < 0.5 && t % 2.0 < 0.2 { button::CLICK } else { 0 };
        DeviceInput { buttons: b, ..Default::default() }
    };
    p.until("started and out to the runway", 400.0, hand, |a| !a.frame().taxi.on);
    p.wait(0.2);
    assert_eq!(p.app.frame().approach.leg, Leg::LineUp);

    p.app.fly_to(Go::Break24, &DeviceInput::default());
    p.until("down", 500.0, nothing, |a| a.frame().approach.grade.is_some());
    p.until("slow", 60.0, nothing, |a| a.frame().player.vel.length() < 25.0);
    p.hold([0.0; 2], button::PLAY_PAUSE, 0.1);
    assert!(p.app.frame().taxi.on, "off the runway by the way back");
    p.wait(0.5);
    p.hold([0.0; 2], button::CLICK, 0.1);
    p.wait(20.0);
    let fast = p.app.frame().player.vel.length();
    assert!((5.0..9.0).contains(&fast) && !p.app.frame().taxi.on_grass, "{fast}");
    p.hold([0.0; 2], button::PLAY_PAUSE, 6.0);
    p.wait(5.0);
    assert!(p.app.frame().player.vel.length() < 0.3, "and there it stays");
}

/// On the last mile a tap is five knots, and holding on is everything.
#[test]
fn landing_a_tap_is_a_little_and_holding_goes_around() {
    let mut p = Player::new(&VALLEY, "", End::Left);
    p.app.start(Begin::StraightIn);
    p.until("on final", 60.0, nothing, |a| a.frame().approach.leg == Leg::Final && a.frame().player.surfaces.gear == 1.0);
    p.wait(8.0);
    let before = p.app.frame().player.cas;
    for _ in 0..2 {
        p.hold([0.0; 2], button::CLICK, 0.1);
        p.wait(0.4);
        assert!(throttle(&p) < 1.01);
    }
    p.wait(6.0);
    let faster = (p.app.frame().player.cas - before) / KT;
    assert!((5.0..15.0).contains(&faster), "{faster}");
    p.hold([0.0; 2], button::CLICK, 1.2);
    p.wait(1.0);
    assert_eq!(p.app.frame().approach.leg, Leg::Away);
    p.until("up again", 30.0, nothing, |a| a.frame().player.surfaces.gear == 0.0);
    assert!(p.app.frame().player.alive);
}

/// The menu, the drive in, the gate, the mail, the walk, the flight and home again.
#[test]
fn a_whole_day() {
    for end in [End::Left, End::Right] {
        let mut p = Player::new(&NORTH, "view chase\nover alaska-knik\n", end);
        // Days with a chore at the jet.
        p.app.give_mail(guns_app::inbox::TRIAL);
        let reads = |a: &App| a.told().iter().any(|t| t.name == "search");
        let goes_to = |name: &'static str| move |a: &App| a.on_foot().is_some_and(|f| f.goal().name == name);
        p.menu("day");
        assert!(p.app.on_foot().unwrap().drives);
        p.errand("home to the gate", 500.0, goes_to("desk"));
        p.errand("through it to the office", 300.0, goes_to("door"));
        p.errand("to the door", 60.0, reads);
        while reads(&p.app) {
            p.push(button::MENU);
        }
        p.errand("to the jet, and there is a chore", 200.0, reads);
        p.push(button::CLICK);
        assert!(p.app.on_foot().is_none() && p.app.page() == Page::Flying);
        p.wait(60.0);
        p.menu("day");
        assert!(goes_to("home")(&p.app));
        p.errand("home again", 700.0, |a| a.on_foot().is_none());
        assert_eq!(p.used & !FOUR, 0, "nothing but the ring, its middle, Play/Pause and Back");
    }
}
