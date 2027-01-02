//! Somebody who has never played sits down in Free Drive, and finds out how to drive, how to change the car and where to go.
//! Everything here is played only through the inputs a player has: keys, a pad, the remote and a thumb on glass.

use guns_app::wheels::cars::{self, Way};
use guns_app::wheels::explore::MapView;
use guns_app::wheels::save::DriveSave;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Glass, Go, Land, Page, Terrain};
use guns_core::math::{sin_cos, sq, wrap_pi};
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, Held, Quat, V3, button, key};
use guns_flight::car::Make;
use guns_render::guns_life::{Country, Cover};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

use guns_app::wheels::lessons::{Doing, Lesson, Lessons};
use guns_app::wheels::stuck::Way as Stuck;
use guns_app::wheels::under::Solid;

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// The land's cover as the game reads it: the sea where the ground is under the water, and a wood wherever a test puts one.
struct LandCover(Option<[f64; 4]>);

impl Country for LandCover {
    fn height(&self, east: f64, north: f64) -> f64 {
        Land::height(&*LAND, east, north)
    }
    fn cover(&self, east: f64, north: f64) -> Cover {
        let wood = self.0.is_some_and(|[e0, n0, e1, n1]| (e0..e1).contains(&east) && (n0..n1).contains(&north));
        if Land::height(&*LAND, east, north) <= 0.3 {
            Cover { water: 1.0, ..Default::default() }
        } else if wood {
            Cover { forest: 1.0, ..Default::default() }
        } else {
            Cover { field: 1.0, ..Default::default() }
        }
    }
}

fn cover() -> LandCover {
    LandCover(None)
}

/// Go on for so many pictures with nothing pressed.
fn rest(app: &mut App, hand: Hand, pictures: usize, time: &mut f64) {
    drive(app, hand, &hand.rest(), pictures, time);
}

/// Choose the line that is lit.
fn choose(hand: Hand, row: Option<usize>, rows: usize) -> DeviceInput {
    match hand {
        Hand::Keys => DeviceInput { device: Device::Keyboard as u32, keys: key::ENTER, keys_pressed: key::ENTER, ..Default::default() },
        Hand::Pad => DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() },
        Hand::Remote => DeviceInput { device: Device::Remote as u32, pressed: button::CLICK, ..Default::default() },
        // A finger picks the line itself.
        Hand::Phone => tap(GLASS.lines(WIDE, rows)[row.expect("the line")], WIDE),
    }
}

const WIDE: f32 = 1080.0 * 852.0 / 393.0;

/// The thumb lands on the ring of a remote, then slides one way: a press of that side.
fn slide(app: &mut App, hand: Hand, way: [f32; 2], time: &mut f64) {
    if hand != Hand::Remote {
        return;
    }
    drive(app, hand, &DeviceInput { device: Device::Remote as u32, touching: 1, ..Default::default() }, 1, time);
    drive(app, hand, &DeviceInput { device: Device::Remote as u32, touching: 1, touch: way, ..Default::default() }, 1, time);
    rest(app, hand, 1, time);
}

/// Move the light of a page down so many lines from the first.
fn down_lines(app: &mut App, hand: Hand, lines: usize, time: &mut f64) {
    for _ in 0..if hand == Hand::Phone { 0 } else { lines } {
        if hand == Hand::Remote {
            slide(app, hand, [0.0, -0.8], time);
        } else {
            drive(app, hand, &down(hand), 1, time);
            rest(app, hand, 1, time);
        }
    }
}

/// A turn on the lit line, to the left or to the right.
fn turn(app: &mut App, hand: Hand, left: bool, time: &mut f64) {
    if hand == Hand::Remote {
        slide(app, hand, [if left { -0.8 } else { 0.8 }, 0.0], time);
        return;
    }
    let (keys, pressed) = match (hand, left) {
        (Hand::Keys, true) => (key::LEFT, 0),
        (Hand::Keys, false) => (key::RIGHT, 0),
        (_, true) => (0, button::LEFT),
        (_, false) => (0, button::RIGHT),
    };
    drive(app, hand, &DeviceInput { device: hand.device() as u32, pads: 2, keys, keys_pressed: keys, pressed, ..Default::default() }, 1, time);
    rest(app, hand, 1, time);
}

/// The four things a player can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    Keys,
    Pad,
    Remote,
    Phone,
}

impl Hand {
    const ALL: [Hand; 4] = [Hand::Keys, Hand::Pad, Hand::Remote, Hand::Phone];

    fn device(self) -> Device {
        match self {
            Hand::Keys => Device::Keyboard,
            Hand::Pad => Device::Pad,
            Hand::Remote => Device::Remote,
            Hand::Phone => Device::Touch,
        }
    }

    fn rest(self) -> DeviceInput {
        // A remote by script says that its ring's names are already the player's own, as the game's own scripted players do.
        DeviceInput { device: self.device() as u32, pads: 2, touching: if self == Hand::Remote { guns_app::remote::TURNED } else { 0 }, ..Default::default() }
    }

    /// Go, brake, and which way the wheel is turned, -1 to 1.
    fn hold(self, go: bool, brake: bool, steer: f32) -> DeviceInput {
        let mut input = self.rest();
        let (g, b) = (u32::from(go), u32::from(brake));
        match self {
            Hand::Keys => input.keys = (key::UP * g) | (key::DOWN * b) | (key::A * u32::from(steer < 0.0)) | (key::D * u32::from(steer > 0.0)),
            Hand::Pad => {
                input.triggers = [0.8 * b as f32, 0.8 * g as f32];
                input.left = [steer, 0.0];
            }
            // Click by click it goes faster, and Play is the brake.
            Hand::Remote => {
                input.pressed = button::CLICK * g;
                input.buttons = button::PLAY_PAUSE * b;
                if steer != 0.0 {
                    (input.touching, input.left) = (1, [steer, 0.0]);
                }
            }
            Hand::Phone => {
                input.triggers = [0.8 * b as f32, 0.8 * g as f32];
                input.left = [steer, 0.0];
                input.touching = u32::from(go || brake || steer != 0.0);
            }
        }
        input
    }

    /// One press, held for a single picture: the car, the car before, the map, the view, the horn, or back on the road.
    fn press(self, what: Press) -> DeviceInput {
        held_with(self, what, self.rest())
    }

    fn has(self, what: Press) -> bool {
        !matches!((self, what), (Hand::Remote | Hand::Phone, Press::View | Press::Horn) | (Hand::Phone, Press::Shut))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Car,
    Back,
    Map,
    View,
    Horn,
    Road,
    Menu,
    /// What shuts the map's page.
    Shut,
}

/// `what` pressed while `held` is held, as a shell reports it: down this picture, and held for it.
fn held_with(hand: Hand, what: Press, held: DeviceInput) -> DeviceInput {
    let mut input = held;
    match (hand, what) {
        (Hand::Keys, Press::Car) => input.keys_pressed = key::X,
        (Hand::Keys, Press::Back) => input.keys_pressed = key::Z,
        (Hand::Keys, Press::Map | Press::Shut) => input.keys_pressed = key::TAB,
        (Hand::Keys, Press::View) => input.keys_pressed = key::C,
        (Hand::Keys, Press::Horn) => input.keys = key::H,
        (Hand::Keys, Press::Road) => input.keys_pressed = key::R,
        (Hand::Keys, Press::Menu) => input.keys_pressed = key::ESCAPE,
        (Hand::Pad, Press::Car) => input.pressed = button::Y,
        (Hand::Pad, Press::Back) => input.pressed = button::LEFT,
        (Hand::Pad, Press::Map) => input.pressed = button::UP,
        (Hand::Pad, Press::Shut) => input.pressed = button::B,
        (Hand::Pad, Press::View) => input.pressed = button::R3,
        (Hand::Pad, Press::Horn) => input.buttons = button::X,
        (Hand::Pad, Press::Road) => input.pressed = button::LB,
        (Hand::Pad, Press::Menu) => input.pressed = button::MENU,
        (Hand::Remote, Press::Car) => input.pressed = button::LEFT,
        (Hand::Remote, Press::Back | Press::Map) => input.pressed = button::RIGHT,
        (Hand::Remote, Press::Shut) => input.pressed = button::PLAY_PAUSE,
        (Hand::Remote, Press::Menu) => input.pressed = button::MENU,
        (Hand::Remote, Press::Road) => input.pressed = button::DOWN,
        // A thumb has caps and strips for its buttons; where they are is known when they are drawn.
        (Hand::Phone, Press::Menu) => {
            input.pressed = button::A;
            input.touch = [-0.92, 0.86];
        }
        _ => {}
    }
    // What went down is held for that picture too.
    input.keys |= input.keys_pressed;
    input.buttons |= input.pressed;
    input
}

/// A thumb coming down in the middle of a box of the picture. `wide` is the picture's width in the units of the overlay.
fn tap(box_: [f32; 4], wide: f32) -> DeviceInput {
    let [x, y] = [0.5 * (box_[0] + box_[2]), 0.5 * (box_[1] + box_[3])];
    DeviceInput { device: Device::Touch as u32, pads: 2, pressed: button::A, touch: [2.0 * x / wide - 1.0, 1.0 - 2.0 * y / 1080.0], ..Default::default() }
}

const PHONE: (u32, u32) = (852, 393);
const GLASS: Glass = Glass { tall: 393.0, edges: [47.0, 0.0, 47.0, 21.0] };

/// A new player in Free Drive on a television-sized picture, or on a phone, holding `hand`.
fn sit_down(hand: Hand) -> App {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    app.set_shape(if hand == Hand::Phone { PHONE } else { (1920, 1080) });
    if hand == Hand::Phone {
        app.set_glass(Some(GLASS));
    }
    let first = hand.rest();
    app.advance(0.0, &first);
    app.fly_to(Go::Drive, &first);
    app
}

fn size(hand: Hand) -> (u32, u32) {
    if hand == Hand::Phone { PHONE } else { (1920, 1080) }
}

fn wide(hand: Hand) -> f32 {
    app_width(size(hand))
}

fn app_width(size: (u32, u32)) -> f32 {
    1080.0 * size.0 as f32 / size.1 as f32
}

/// Go on for so many pictures holding `input`, as a shell hands it to the game.
fn drive(app: &mut App, hand: Hand, input: &DeviceInput, pictures: usize, time: &mut f64) {
    for n in 0..pictures {
        *time += 1.0 / 60.0;
        // A press is one picture long: what is held after it is nothing.
        let held = if n == 0 { *input } else if matches!(input.device, d if d == Device::Keyboard as u32) { DeviceInput { device: input.device, keys: input.keys, ..Default::default() } } else { DeviceInput { device: input.device, pads: input.pads, buttons: input.buttons, triggers: input.triggers, left: input.left, touching: input.touching, touch: input.touch, ..Default::default() } };
        app.advance_all(*time, &[Held { id: 1, model: 1, input: held }]);
    }
    let _ = hand;
}

/// Back stops the drive, and Back again goes on: never twice within a quarter of a second, as no finger could.
fn back(app: &mut App, hand: Hand, time: &mut f64) {
    rest(app, hand, 18, time);
    tap_press(app, hand, &hand.press(Press::Menu), time);
}

/// A press as a finger makes it: down for one picture and held for two more, then let go.
fn tap_press(app: &mut App, hand: Hand, press: &DeviceInput, time: &mut f64) {
    drive(app, hand, press, 3, time);
    drive(app, hand, &hand.rest(), 3, time);
}

fn labels(app: &App, hand: Hand) -> Vec<String> {
    app.overlay(size(hand)).labels().iter().map(|(words, _)| words.clone()).collect()
}

fn car(app: &App) -> Which {
    app.driving().expect("driving").which
}

/// A word as the page shows it.
fn said(word: &str) -> String {
    guns_app::words::shown(word).into_owned()
}

#[test]
fn a_new_player_is_told_to_go_only_when_they_do_not_and_the_rest_is_found_by_driving() {
    for hand in Hand::ALL {
        let mut app = sit_down(hand);
        let mut time = 0.0;
        let asked = |app: &App, word: &str| labels(app, hand).iter().any(|l| *l == said(word));
        drive(&mut app, hand, &hand.rest(), 4, &mut time);
        let start = app.driving().unwrap().car.pos;
        // The first picture is the road: only the two caps in the corner are on it.
        for word in ["GO", "BRAKE", "STEER", "VIEW", "HORN"] {
            assert!(!asked(&app, word), "{hand:?} is told {word} before anything has happened: {:?}", labels(&app, hand));
        }
        for word in ["CAR", "MAP"] {
            assert_eq!(labels(&app, hand).iter().filter(|l| **l == said(word)).count(), 1, "{hand:?}: {word}");
        }
        // Three seconds of sitting there: GO, and nothing else beside it. With the remote the car goes by itself.
        drive(&mut app, hand, &hand.rest(), 200, &mut time);
        assert!(asked(&app, "GO") == (hand != Hand::Remote) && !asked(&app, "BRAKE") && !asked(&app, "STEER"), "{hand:?}: {:?}", labels(&app, hand));
        drive(&mut app, hand, &hand.hold(true, false, 0.0), 75, &mut time);
        assert!(!asked(&app, "GO"), "{hand:?}: GO stayed");
        let speed = app.driving().unwrap().car.speed();
        assert!(speed > 1.0, "{hand:?}: the car did not go: {speed}");
        // Brake, for a second: the car slows.
        drive(&mut app, hand, &hand.hold(false, true, 0.0), 75, &mut time);
        assert!(app.driving().unwrap().car.speed() < speed, "{hand:?}: the car did not slow");
        // Steer, for a second, going slowly: the car turns.
        drive(&mut app, hand, &hand.hold(true, false, 0.0), 50, &mut time);
        let (was, at) = (app.driving().unwrap().car.att.forward().heading(), app.driving().unwrap().car.pos);
        drive(&mut app, hand, &hand.hold(true, false, -1.0), 75, &mut time);
        let turned = wrap_pi(app.driving().unwrap().car.att.forward().heading() - was).abs();
        assert!(to_deg(turned) > 3.0, "{hand:?}: the car did not turn: {} degrees", to_deg(turned));
        assert!((app.driving().unwrap().car.pos - at).flat().length() > 3.0, "{hand:?}: the car stopped while it turned");
        assert!(((app.driving().unwrap().car.pos - start).flat().length()) > 5.0, "{hand:?}: the car went nowhere");
        // Whoever has found them is told none of them.
        for word in [Lesson::Go, Lesson::Brake, Lesson::Steer] {
            assert!(app.driving().unwrap().lessons.knows(word) && !asked(&app, word.word()), "{hand:?}: {word:?}");
        }
        drive(&mut app, hand, &hand.rest(), 380, &mut time);
        assert!(app.driving().unwrap().lessons.said().is_none(), "{hand:?}: parked, and asked again");
        // The car: one press opens the strip, names the car in hand and goes one on.
        let before = car(&app);
        let strip = if hand == Hand::Phone { tap(app.driving().unwrap().car_cap(), wide(hand)) } else { hand.press(Press::Car) };
        let next = cars::step(before, Way::On);
        tap_press(&mut app, hand, &strip, &mut time);
        drive(&mut app, hand, &hand.rest(), 2, &mut time);
        assert_eq!(car(&app), next, "{hand:?}: the first press did not go one on");
        let shown = labels(&app, hand);
        assert!(shown.iter().any(|l| *l == said(cars::name(next))) && shown.iter().any(|l| *l == said(cars::good(next))), "{hand:?}: the strip does not name the car: {shown:?}");
        assert!(app.driving().unwrap().strip().is_some(), "{hand:?}: the strip is not showing");
        // Back: the car before, by the cross, Z or the ring.
        let back = if hand == Hand::Phone { tap(spot_of(app.driving().unwrap(), -1), wide(hand)) } else { hand.press(Press::Back) };
        tap_press(&mut app, hand, &back, &mut time);
        drive(&mut app, hand, &hand.rest(), 2, &mut time);
        assert_eq!(car(&app), before, "{hand:?}: back did not bring the car before");
        // It goes away 2.5 seconds after the last press.
        drive(&mut app, hand, &hand.rest(), 130, &mut time);
        assert!(app.driving().unwrap().strip().is_some(), "{hand:?}: the strip went before 2.5 seconds");
        drive(&mut app, hand, &hand.rest(), 30, &mut time);
        assert!(app.driving().unwrap().strip().is_none(), "{hand:?}: the strip stayed");
        // The map.
        let map = if hand == Hand::Phone { tap(map_cap(&app), wide(hand)) } else { hand.press(Press::Map) };
        tap_press(&mut app, hand, &map, &mut time);
        assert_ne!(app.driving().unwrap().explore.map_view, MapView::Mini, "{hand:?}: the map did not change");
        // The map's page has the next press for itself: it shuts the map. On glass that is the cross at the foot of the page.
        if hand == Hand::Phone && app.driving().unwrap().explore.map_view == MapView::Full {
            let span = (wide(hand) * 0.9).min(1_370.0);
            let left = (wide(hand) - span) * 0.5;
            rest(&mut app, hand, 30, &mut time);
            tap_press(&mut app, hand, &tap([left + 0.82 * span, 910.0, left + span - 6.0, 988.0], wide(hand)), &mut time);
            assert_ne!(app.driving().unwrap().explore.map_view, MapView::Full, "a thumb could not shut the map: {:?}", labels(&app, hand));
        }
        if hand.has(Press::Shut) && app.driving().unwrap().explore.map_view == MapView::Full {
            tap_press(&mut app, hand, &hand.press(Press::Shut), &mut time);
            rest(&mut app, hand, 2, &mut time);
            assert_ne!(app.driving().unwrap().explore.map_view, MapView::Full, "{hand:?}: the map would not shut: {:?}", labels(&app, hand));
        }
        drive(&mut app, hand, &hand.rest(), 400, &mut time);
        if hand.has(Press::View) {
            let inside = app.driving().unwrap().inside;
            tap_press(&mut app, hand, &hand.press(Press::View), &mut time);
            assert_eq!(app.driving().unwrap().inside, !inside, "{hand:?}: the view did not change");
            drive(&mut app, hand, &hand.rest(), 5, &mut time);
            // Held, the horn sounds.
            drive(&mut app, hand, &hand.press(Press::Horn), 1, &mut time);
            assert!(app.driving().unwrap().hoots, "{hand:?}: no horn");
            rest(&mut app, hand, 3, &mut time);
        }
        drive(&mut app, hand, &hand.rest(), 500, &mut time);
        // A lesson's word and a cap's word are shown in sentence case.
        let left: Vec<_> = labels(&app, hand).into_iter().filter(|l| ["GO", "BRAKE", "STEER", "CAR", "MAP", "VIEW", "HORN"].iter().any(|w| l.as_str() == guns_app::words::shown(w).as_ref() || l.as_str() == *w)).collect();
        // Standing still, only the two caps in the corner are left.
        assert_eq!(left, vec![said("CAR"), said("MAP")], "{hand:?}: said again: {left:?}");
        // And on the move not even those, except on glass, where they are the buttons.
        drive(&mut app, hand, &hand.hold(true, false, 0.0), 260, &mut time);
        assert!(app.driving().unwrap().car.speed() > 1.0, "{hand:?}: it does not move");
        for word in ["CAR", "MAP"] {
            assert_eq!(asked(&app, word), hand == Hand::Phone, "{hand:?}: {word} on the move: {:?}", labels(&app, hand));
        }
    }
}

/// The map's cap on glass, beside the car's.
fn map_cap(app: &App) -> [f32; 4] {
    let cap = app.driving().unwrap().car_cap();
    [cap[2], cap[1], cap[2] + (cap[2] - cap[0]), cap[3]]
}

/// The place in the strip of the car `away` from the one in hand.
fn spot_of(w: &Wheels, away: isize) -> [f32; 4] {
    let strip = w.strip().expect("the strip is showing");
    let [x, y] = cars::spot(&strip, away);
    [x - 30.0, y - 60.0, x + 30.0, y + 10.0]
}

/// One frame at a time, straight at the wheel.
fn frame(w: &mut Wheels, input: &DeviceInput, country: &dyn Country) {
    w.read(input, &*LAND);
    w.tick(&*LAND, Some(country), &[]);
    w.tick(&*LAND, Some(country), &[]);
}

fn seconds(w: &mut Wheels, input: &DeviceInput, for_: f64, country: &dyn Country) {
    for _ in 0..(for_ * 120.0) as usize {
        frame(w, input, country);
    }
}

#[test]
fn the_car_changes_forward_and_back_while_the_wheel_stays_turned() {
    let country = cover();
    for hand in [Hand::Keys, Hand::Pad, Hand::Remote] {
        let mut w = Wheels::free_drive(&*LAND, None);
        w.read(&hand.rest(), &*LAND);
        seconds(&mut w, &hand.hold(true, false, 0.0), 1.2, &country);
        let (road, was) = (w.car.att.forward().heading(), w.which);
        let steering = hand.hold(false, false, -1.0);
        let on = |steering: DeviceInput| held_with(hand, Press::Car, steering);
        let back = |steering: DeviceInput| held_with(hand, Press::Back, steering);
        let (mut turned, mut held, mut off) = (road, 0usize, 0usize);
        for step in 0..240 {
            // On, back and on, each pressed while the wheel is held over to the left.
            let press = match step {
                20 => on(steering),
                80 => back(steering),
                140 => on(steering),
                _ => steering,
            };
            frame(&mut w, &press, &country);
            // All through the strip the hand's wheel still reaches the car.
            if step >= 30 {
                held += usize::from(w.wheel() < -0.3);
                off += usize::from(w.wheel() >= -0.3);
            }
            turned = w.car.att.forward().heading();
        }
        // On, back and on: one car on in all.
        assert_eq!(w.which, cars::step(was, Way::On), "{hand:?}: the car in hand");
        assert_eq!((off, held), (0, 210), "{hand:?}: {off} ticks with the wheel not turned by the hand, of 210");
        assert!(held > 150, "{hand:?}: the wheel was let go while the strip showed: {held}");
        assert!(to_deg(wrap_pi(turned - road).abs()) > 30.0, "{hand:?}: the car did not keep turning");
    }
}

/// How far the lowest wheel or the floor of the body is under the ground: nought or more when nothing is.
fn buried(w: &Wheels) -> f64 {
    let under = |p: V3| {
        let mut near = guns_app::wheels::under::Near::default();
        near.look(p, &*LAND);
        p.y - near.footing([p.x, p.z], p.y, &*LAND, None).height
    };
    let floor = w.car.floor();
    under(floor).min(w.car.wheels.iter().map(|wheel| under(wheel.at)).fold(f64::MAX, f64::min))
}

fn clear(w: &Wheels, about: &[Solid]) -> bool {
    let box_ = w.car_box();
    about.iter().all(|solid| !cars::touching(&box_, solid))
}

/// A place with a slope of so much, and no road or water on it.
fn slope(from: f64, to: f64) -> [f64; 2] {
    let country = cover();
    (0..900).step_by(3).find_map(|n| {
        let at = [-36_000.0 + f64::from(n) * 40.0, -36_000.0 + f64::from(n % 13) * 700.0];
        let steep = country.steepness(at[0], at[1]);
        ((from..to).contains(&steep) && country.cover(at[0], at[1]).water < 0.5 && guns_app::wheels::highway::snap_to_road(at, 0.0, &*LAND).is_none_or(|(p, _, _)| (sq(p[0] - at[0]) + sq(p[1] - at[1])).sqrt() > 60.0)).then_some(at)
    }).unwrap_or_else(|| panic!("no slope between {from} and {to}"))
}

#[test]
fn every_car_put_down_stays_above_the_ground_and_clear_of_what_stands_there() {
    let country = cover();
    let start = Wheels::free_drive(&*LAND, None);
    let road = ([start.car.pos.x, start.car.pos.z], start.car.att.forward().heading());
    let hill = slope(0.09, 0.16);
    drop(start);
    let wall = Solid { at: [0.0, 0.0], heading: 0.0, half: [0.15, 6.0], top: f64::MAX, vel: V3::ZERO, who: 0 };
    let mut checked = 0;
    for (place, at, heading) in [("a road", road.0, road.1), ("a slope", hill, deg(20.0))] {
        for speed in [0.0, 15.0, 40.0] {
            for from in cars::RING {
                for to in cars::RING.iter().filter(|to| **to != from) {
                    let mut w = Wheels::free_drive(&*LAND, None);
                    let near = guns_app::wheels::highway::snap_to_road(at, heading, &*LAND).filter(|_| place == "a road").map_or((at, heading), |(p, h, _)| (p, h));
                    w.stand(near.0, near.1, &*LAND);
                    w.which = from;
                    w.car.make = from.make();
                    let (s, c) = sin_cos(near.1);
                    // Beside a wall: a hand's width from its left side, closer than a wider car would sit.
                    let beside = [near.0[0] - c * (0.5 * from.make().wide + 0.45), near.0[1] + s * (0.5 * from.make().wide + 0.45)];
                    let wall = if place == "a road" { Some(Solid { at: beside, heading: near.1, ..wall }) } else { None };
                    if let Some(wall) = wall {
                        w.stand_among(vec![wall]);
                    }
                    w.car.vel = w.car.att.forward() * speed;
                    let before = w.car.pos;
                    w.pick_car(*to, &*LAND);
                    let make: &Make = w.which.make();
                    assert_eq!(w.which, *to);
                    // At the speed it had, as fast as the new car can go.
                    let want = speed.min(make.top_speed);
                    assert!((w.car.speed() - want).abs() < 1e-6, "{place} {from:?} to {to:?} at {speed}: {} instead of {want}", w.car.speed());
                    assert!(buried(&w) >= -0.06, "{place} {from:?} to {to:?} at {speed}: under the ground by {:.2} m", -buried(&w));
                    let about: Vec<Solid> = w.stands().to_vec();
                    assert!(clear(&w, &about), "{place} {from:?} to {to:?} at {speed}: inside something");
                    if wall.is_some() {
                        assert!((w.car.pos - before).flat().length() < 3.0, "moved {:.1} m from the wall", (w.car.pos - before).flat().length());
                    }
                    // And it stays there for a second, with nobody touching anything.
                    seconds(&mut w, &DeviceInput::default(), 1.0, &country);
                    // A snowmobile lies as deep in powder as its belt presses it, and no other machine goes under at all.
                    let deep = if *to == Which::Snowmobile && place == "a slope" { guns_flight::car::sled::sink(w.car.speed()) } else { 0. };
                    assert!(buried(&w) >= -0.06 - deep, "{place} {from:?} to {to:?} at {speed}: sank under the ground by {:.2} m", -buried(&w));
                    assert!(clear(&w, &about), "{place} {from:?} to {to:?} at {speed}: sank into something");
                    assert!(w.car.att.up().y > 0.8, "{place} {from:?} to {to:?} at {speed}: on its side");
                    checked += 1;
                }
            }
        }
    }
    assert_eq!(checked, 2 * 3 * 12 * 11);
}

/// The pause page at the wheel, for whoever holds whatever, with one driver and with two.
#[test]
fn the_pause_page_is_five_lines_in_order_for_every_device_with_one_driver_or_two() {
    let page = ["RESUME", "CAR", "MAP", "MAIN MENU", "SETTINGS"];
    for hand in Hand::ALL {
        let mut app = sit_down(hand);
        let mut time = 0.0;
        drive(&mut app, hand, &hand.hold(true, false, 0.0), 120, &mut time);
        back(&mut app, hand, &mut time);
        assert_eq!(app.page(), Page::Paused, "{hand:?}: Back did not stop it");
        let shown = labels(&app, hand);
        for word in page {
            assert!(shown.iter().any(|l| l.starts_with(said(word).as_str())), "{hand:?}: no {word} on the page: {shown:?}");
        }
        // Five lines, and what else the page held is in settings now.
        for gone in ["RALLY", "WEATHER", "RADIO", "RESTART", "MAIL", "BEGIN THE DAY", "CREDITS", "END FLIGHT", "SOMETHING ELSE", "SOUND"] {
            assert!(!shown.iter().any(|l| l.starts_with(said(gone).as_str())), "{hand:?}: {gone} is still on the page: {shown:?}");
        }
        assert_eq!(app.told().len(), 5, "{hand:?}: {:?}", app.told());
        assert!(shown.iter().any(|l| l.starts_with(said(&format!("CAR: {}", cars::name(car(&app)))).as_str())), "{hand:?}: the car is not named: {shown:?}");

        // CAR: left and right change it behind the page, and the page stays. On glass a line is pressed, not turned.
        let was = car(&app);
        if hand == Hand::Phone {
            tap_press(&mut app, hand, &choose(hand, Some(1), 5), &mut time);
            assert_eq!((app.page(), car(&app)), (Page::Paused, cars::step(was, Way::On)), "{hand:?}: a press on CAR on glass");
        } else {
            down_lines(&mut app, hand, 1, &mut time);
            turn(&mut app, hand, false, &mut time);
            assert_eq!((app.page(), car(&app)), (Page::Paused, cars::step(was, Way::On)), "{hand:?}: right on CAR");
            turn(&mut app, hand, true, &mut time);
            assert_eq!((app.page(), car(&app)), (Page::Paused, was), "{hand:?}: left on CAR");
        }
        // RESUME: Back again goes on.
        back(&mut app, hand, &mut time);
        assert_eq!(app.page(), Page::Flying, "{hand:?}: Back did not go on");

        // MAP: the map's page, and driving.
        pause_again(&mut app, hand, &mut time);
        down_lines(&mut app, hand, 2, &mut time);
        tap_press(&mut app, hand, &choose(hand, Some(2), 5), &mut time);
        rest(&mut app, hand, 2, &mut time);
        assert!(app.page() == Page::Flying && matches!(app.driving().unwrap().explore.map_view, MapView::Full | MapView::Off | MapView::Mini), "{hand:?}: MAP");
        assert_ne!(app.driving().unwrap().explore.map_view, MapView::Mini, "{hand:?}: MAP did nothing");
        // The map's page has the next press of the button for itself: it closes the map.
        if hand.has(Press::Shut) && app.driving().unwrap().explore.map_view == MapView::Full {
            tap_press(&mut app, hand, &hand.press(Press::Shut), &mut time);
            rest(&mut app, hand, 2, &mut time);
            assert_ne!(app.driving().unwrap().explore.map_view, MapView::Full, "{hand:?}: the map would not close");
        }
        // RALLY is in settings now, behind IN THIS GAME: the guide line to the nearest rally start, and driving.
        pause_again(&mut app, hand, &mut time);
        press_way(&mut app, hand, "rally", &mut time);
        rest(&mut app, hand, 2, &mut time);
        assert_eq!(app.page(), Page::Flying, "{hand:?}: RALLY leaves the page");
        assert!(app.driving().unwrap().guided(), "{hand:?}: RALLY laid no guide line");
        // WEATHER and RADIO are in settings now: each turns, and the page of settings stays.
        pause_again(&mut app, hand, &mut time);
        let sky = app.driving().unwrap().sky.phase;
        press_way(&mut app, hand, "weather", &mut time);
        rest(&mut app, hand, 2, &mut time);
        assert!((app.page(), app.driving().unwrap().sky.phase != sky) == (Page::Paused, true), "{hand:?}: WEATHER");
        let station = app.driving().unwrap().radio.id().to_owned();
        press_way(&mut app, hand, "radio", &mut time);
        rest(&mut app, hand, 2, &mut time);
        assert!((app.page(), app.driving().unwrap().radio.id() != station) == (Page::Paused, true), "{hand:?}: RADIO");
        assert!(app.told().iter().any(|t| t.name == "radio"), "{hand:?}: {:?}", app.told());
        // MAIN MENU is on the page, behind the settings that are open: out of the drive.
        press_way(&mut app, hand, "end", &mut time);
        rest(&mut app, hand, 2, &mut time);
        assert!(!matches!(app.page(), Page::Paused | Page::Flying), "{hand:?}: MAIN MENU stays in the drive: {:?}", app.page());
    }

    // Two pads: the same five lines; the way back to plain driving, the radio and their seats are in settings, on one line
    // for the seats and leaving.
    let hand = Hand::Pad;
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    app.set_shape((1920, 1080));
    let mine = Held { id: 1, model: 1, input: hand.rest() };
    app.advance_all(0.0, &[mine]);
    app.fly_to(Go::Drive, &hand.rest());
    // A second pad joins with A.
    let join = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() };
    app.advance_all(0.05, &[mine, Held { id: 2, model: 2, input: join }]);
    assert_eq!(app.panes(), 2, "the second pad did not join");
    let mut time = 0.05;
    for n in 1..120 {
        time += 1.0 / 60.0;
        let held = Held { id: 1, model: 1, input: if n == 110 { hand.press(Press::Menu) } else { hand.rest() } };
        let other = Held { id: 2, model: 2, input: DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() } };
        app.advance_all(time, &[held, other]);
    }
    assert_eq!(app.page(), Page::Paused);
    let shown = labels(&app, hand);
    for word in page {
        assert!(shown.iter().any(|l| l.starts_with(said(word).as_str())), "two pads: no {word}: {shown:?}");
    }
    for gone in ["RALLY", "RADIO", "DRIVE TOGETHER", "SWAP CONTROLLERS", "PLAY SOLO"] {
        assert!(!shown.iter().any(|l| l.starts_with(said(gone).as_str())), "two pads: {gone} is on the page: {shown:?}");
    }
    let both = |app: &mut App, time: &mut f64, mine: DeviceInput, pictures: usize| {
        for n in 0..pictures {
            *time += 1.0 / 60.0;
            // A press is down for one picture and held for two more: as a finger does it.
            let held = if n == 0 { mine } else { DeviceInput { device: mine.device, pads: mine.pads, buttons: mine.buttons, ..Default::default() } };
            let other = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
            app.advance_all(*time, &[Held { id: 1, model: 1, input: held }, Held { id: 2, model: 2, input: other }]);
        }
    };
    let press = |app: &mut App, time: &mut f64, mine: DeviceInput| {
        both(app, time, mine, 3);
        both(app, time, hand.rest(), 4);
    };
    // In settings, behind IN THIS GAME: the way back to plain driving, the radio, and their seats and leaving on one line.
    let way = app.way("seats");
    for step in &way[..way.len() - 1] {
        press(&mut app, &mut time, pad_press(*step));
    }
    let shown = labels(&app, hand);
    for word in ["DRIVE TOGETHER", "RADIO", "PLAYERS: SWAP CONTROLLERS"] {
        assert!(shown.iter().any(|l| l.starts_with(said(word).as_str())), "two pads: no {word} in settings: {shown:?}");
    }
    assert_eq!(app.told().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["back to the settings", "restart", "radio", "players", "all trips"], "{:?}", app.told());
    // The same line, turned, says that the other player leaves.
    press(&mut app, &mut time, pad_press(guns_app::Way::Right));
    assert!(labels(&app, hand).iter().any(|l| l.starts_with(said("PLAYERS: PLAY SOLO ON THIS CONTROLLER").as_str())), "{:?}", labels(&app, hand));
    // Left says the other thing again.
    press(&mut app, &mut time, DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::LEFT, pressed: button::LEFT, ..Default::default() });
    // SWAP CONTROLLERS: each takes the other's, and both keep their cars.
    press(&mut app, &mut time, pad_press(guns_app::Way::Choose));
    assert_eq!((app.page(), app.panes()), (Page::Flying, 2), "swapping controllers left the road or a driver");
    // PLAY SOLO ON THIS CONTROLLER: one picture, and the road. The line is turned to say so, then pressed.
    let back = |app: &mut App, time: &mut f64| {
        both(app, time, hand.rest(), 18);
        press(app, time, hand.press(Press::Menu));
    };
    back(&mut app, &mut time);
    assert_eq!(app.page(), Page::Paused, "Back did not stop it");
    for step in app.way("leave") {
        press(&mut app, &mut time, pad_press(step));
    }
    assert_eq!((app.page(), app.panes()), (Page::Flying, 1), "going solo");
}

/// A press of the ring and the middle for whatever is in the hand, as `App::way` says: page by page, into settings where the
/// line is now. On glass it is a tap on each page.
fn press_way(app: &mut App, hand: Hand, name: &str, time: &mut f64) {
    let way = app.way(name);
    if hand == Hand::Phone {
        for touch in app.taps(name) {
            tap_press(app, hand, &DeviceInput { device: Device::Touch as u32, pressed: button::A, touch, ..Default::default() }, time);
        }
        return;
    }
    for step in way {
        match (hand, step) {
            (Hand::Remote, guns_app::Way::Down) => slide(app, hand, [0.0, -0.8], time),
            (Hand::Remote, guns_app::Way::Up) => slide(app, hand, [0.0, 0.8], time),
            (Hand::Remote, guns_app::Way::Right) => turn(app, hand, false, time),
            (Hand::Remote, guns_app::Way::Back) => back(app, hand, time),
            (Hand::Remote, guns_app::Way::Choose) => tap_press(app, hand, &choose(hand, None, 0), time),
            _ => tap_press(app, hand, &DeviceInput {
                device: hand.device() as u32,
                keys: step.key(),
                keys_pressed: step.key(),
                pads: 2,
                buttons: step.button(),
                pressed: step.button(),
                ..Default::default()
            }, time),
        }
        rest(app, hand, 2, time);
    }
}

/// A press of a pad for one step of the way.
fn pad_press(step: guns_app::Way) -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 2, buttons: step.button(), pressed: step.button(), ..Default::default() }
}

fn pause_again(app: &mut App, hand: Hand, time: &mut f64) {
    back(app, hand, time);
    assert_eq!(app.page(), Page::Paused, "{hand:?}: Back did not stop it");
}

/// The stick or key that moves the light of a menu down one line.
fn down(hand: Hand) -> DeviceInput {
    match hand {
        Hand::Keys => DeviceInput { device: Device::Keyboard as u32, keys: key::DOWN, keys_pressed: key::DOWN, ..Default::default() },
        Hand::Pad => DeviceInput { device: Device::Pad as u32, pads: 2, pressed: button::DOWN, ..Default::default() },
        _ => hand.rest(),
    }
}

#[test]
fn stuck_in_each_way_and_back_on_the_road() {
    let country = cover();
    for hand in [Hand::Keys, Hand::Pad, Hand::Remote] {
        // The wheels turning against a wall: after three seconds the line, and the cap puts it back on the road.
        let mut w = Wheels::free_drive(&*LAND, None);
        let at = w.car.pos;
        let heading = w.car.att.forward().heading();
        let (s, c) = sin_cos(heading);
        let wall = Solid { at: [at.x + s * 2.6, at.z + c * 2.6], heading, half: [40.0, 0.5], top: w.car.floor().y + 3.0, vel: V3::ZERO, who: 0 };
        w.stand_among(vec![wall]);
        w.read(&hand.rest(), &*LAND);
        let power = hand.hold(true, false, 0.0);
        seconds(&mut w, &power, 3.0, &country);
        assert!(!w.stuck.line(), "{hand:?}: the line came before three seconds against the wall");
        let mut waited = 3.0;
        while !w.stuck.line() && waited < 9.0 {
            seconds(&mut w, &power, 0.25, &country);
            waited += 0.25;
        }
        assert!(w.stuck.line(), "{hand:?}: no line against the wall after {waited} s: {:?} speed {:.2}", w.stuck, w.car.speed());
        frame(&mut w, &hand.press(Press::Road), &country);
        assert!(!w.stuck.line() && w.stuck.way == Stuck::Free, "{hand:?}: not back on the road");
        let spot = guns_app::wheels::highway::snap_to_road([w.car.pos.x, w.car.pos.z], w.car.att.forward().heading(), &*LAND).unwrap();
        assert!((sq(spot.0[0] - w.car.pos.x) + sq(spot.0[1] - w.car.pos.z)).sqrt() < 4.0, "{hand:?}: not on the road");
    }
    // On its roof: the line after three seconds, and after eight it is back on the road by itself.
    let mut w = Wheels::free_drive(&*LAND, None);
    w.read(&Hand::Pad.rest(), &*LAND);
    let road = guns_app::wheels::highway::snap_to_road([w.car.pos.x, w.car.pos.z], w.car.att.forward().heading(), &*LAND).unwrap();
    let off = [road.0[0] + 30.0, road.0[1] + 30.0];
    w.stand(off, road.1, &*LAND);
    w.car.att = Quat::from_heading_pitch_bank(road.1, std::f64::consts::PI, 0.0);
    seconds(&mut w, &Hand::Pad.rest(), 3.3, &country);
    assert!(w.stuck.line() && !w.stuck.by_itself(), "on its roof: the line after three seconds, and no sooner than eight");
    seconds(&mut w, &Hand::Pad.rest(), 5.0, &country);
    assert!(w.car.att.up().y > 0.9 && w.car.speed().abs() < 0.5, "on its roof for eight seconds: not put back {:?} {}", w.car.att.up(), w.car.speed());
    let spot = guns_app::wheels::highway::snap_to_road([w.car.pos.x, w.car.pos.z], w.car.att.forward().heading(), &*LAND).unwrap();
    assert!((sq(spot.0[0] - w.car.pos.x) + sq(spot.0[1] - w.car.pos.z)).sqrt() < 4.0 && wrap_pi(spot.1 - w.car.att.forward().heading()).abs() < 0.05, "not on the road, facing along it");
    // Wood over the road where the drive begins: however long the car rests there, there is no line.
    let mut w = Wheels::free_drive(&*LAND, None);
    w.read(&Hand::Pad.rest(), &*LAND);
    let at = w.car.pos;
    let wood = LandCover(Some([at.x - 200.0, at.z - 200.0, at.x + 200.0, at.z + 200.0]));
    seconds(&mut w, &Hand::Pad.rest(), 30.0, &wood);
    assert!(!w.stuck.line(), "on the road under trees: the line came: {:?}", w.stuck);
    // Deep in trees off the road, against a trunk: the line after three seconds, and it is the driver's own to get out of.
    let mut w = Wheels::free_drive(&*LAND, None);
    w.read(&Hand::Pad.rest(), &*LAND);
    let road = guns_app::wheels::highway::snap_to_road([w.car.pos.x, w.car.pos.z], w.car.att.forward().heading(), &*LAND).unwrap();
    w.stand([road.0[0] + 30.0, road.0[1] + 30.0], road.1, &*LAND);
    w.read(&Hand::Pad.rest(), &*LAND);
    let at = w.car.pos;
    let (s, c) = sin_cos(w.car.att.forward().heading());
    let trunk = Solid { at: [at.x + s * 4.0, at.z + c * 4.0], heading: 0.0, half: [0.3, 0.3], top: w.car.floor().y + 3.0, vel: V3::ZERO, who: 0 };
    w.stand_among(vec![trunk]);
    w.read(&Hand::Pad.rest(), &*LAND);
    seconds(&mut w, &Hand::Pad.hold(true, false, 0.0), 30.0, &wood);
    assert!(w.stuck.line(), "deep in trees: no line");
    assert!(!w.stuck.by_itself() && w.car.att.up().y > 0.9, "deep in trees: moved by itself");
    frame(&mut w, &Hand::Pad.press(Press::Road), &wood);
    assert!(!w.stuck.line(), "deep in trees: not back on the road");
    // In water: the line after three seconds, and after eight back on the road by itself.
    let wet = (0..6000).find_map(|n| {
        let at = [-37_000.0 - f64::from(n) * 5.0, -25_000.0 + f64::from(n % 11) * 40.0];
        (country.cover(at[0], at[1]).water > 0.5 && LAND.height(at[0], at[1]) > -2.0).then_some(at)
    }).expect("water near the road");
    let mut w = Wheels::free_drive(&*LAND, None);
    w.stand(wet, 0.0, &*LAND);
    w.read(&Hand::Pad.rest(), &*LAND);
    seconds(&mut w, &Hand::Pad.rest(), 3.3, &country);
    assert!(w.stuck.line(), "in water: no line: {:?}", w.stuck);
    seconds(&mut w, &Hand::Pad.rest(), 5.2, &country);
    let spot = guns_app::wheels::highway::snap_to_road([w.car.pos.x, w.car.pos.z], 0.0, &*LAND).unwrap();
    assert!((sq(spot.0[0] - w.car.pos.x) + sq(spot.0[1] - w.car.pos.z)).sqrt() < 4.0, "in water for eight seconds: not put back on the road ({:.0}, {:.0})", w.car.pos.x, w.car.pos.z);
    // Standing still on the road, or going about, nothing says it is stuck.
    let mut w = Wheels::free_drive(&*LAND, None);
    w.read(&Hand::Pad.rest(), &*LAND);
    seconds(&mut w, &Hand::Pad.rest(), 30.0, &country);
    assert!(!w.stuck.line(), "standing still is not stuck");
}

#[test]
fn the_save_keeps_the_car_and_what_was_learned() {
    let mut w = Wheels::free_drive(&*LAND, None);
    let saved = DriveSave::read(w.snapshot().write().as_bytes());
    assert_eq!(saved.lessons, 0);
    w.pick_car(Which::Kart, &*LAND);
    let mut lessons = Lessons::default();
    let mut doing = [false; 7];
    doing[Lesson::Go as usize] = true;
    let doing = Doing { what: doing, pressed: true, speed: 5.0, busy: false };
    for _ in 0..130 {
        lessons.watch(&doing, Device::Pad, 1.0 / 120.0);
    }
    w.lessons = lessons;
    let written = w.snapshot().write();
    let back = DriveSave::read(written.as_bytes());
    assert_eq!(back.which, Which::Kart, "the car is not kept");
    assert_eq!(back.lessons, 1, "what was learned is not kept");
    // The next visit begins in that car, and asks for nothing that was learned.
    let again = Wheels::free_drive(&*LAND, Some(&back));
    assert_eq!(again.which, Which::Kart);
    assert_eq!(again.lessons.done, 1);
    assert!(again.lessons.knows(Lesson::Go) && !again.lessons.knows(Lesson::Brake));
    // A damaged line claims nothing.
    assert_eq!(DriveSave::read(format!("{}\ndrive-lessons 255\n", written.replace("drive-lessons", "drive-old")).as_bytes()).lessons, 0b111_1111);
    // Whoever takes the second car is not told again what they learned there on another day.
    let mut w = Wheels::free_drive(&*LAND, Some(&back));
    w.add_second_player(&*LAND);
    w.companion_mut().unwrap().lessons = Lessons::saved(0b110);
    let pair = DriveSave::read(w.take_save().expect("something was learned").write().as_bytes());
    assert_eq!((pair.lessons, pair.second_lessons), (1, 0b110));
    assert!(w.take_save().is_none(), "it is written once");
    let mut w = Wheels::free_drive(&*LAND, Some(&pair));
    w.add_second_player(&*LAND);
    assert_eq!(w.companion().unwrap().lessons.done, 0b110);
    // What is learned on the way is written at the next save.
    let mut w = Wheels::free_drive(&*LAND, Some(&back));
    assert!(w.take_save().is_none(), "nothing has changed");
    w.pick_car(Which::Tug, &*LAND);
    let next = w.take_save().expect("the car changed");
    assert_eq!((next.which, next.lessons), (Which::Tug, 1));
}

#[test]
fn a_new_car_stands_where_it_is_put_and_does_not_drop() {
    let mut w = guns_app::wheels::Wheels::free_drive(&*LAND, None);
    for _ in 0..240 {
        w.tick(&*LAND, None, &[]);
    }
    for _ in cars::RING {
        let next = cars::step(w.which, Way::On);
        w.step_car(Way::On, &*LAND);
        assert_eq!(w.which, next);
        let (floor, mut most, mut far) = (w.car.floor().y, 0.0f64, 0.0f64);
        for n in 0..120 {
            w.tick(&*LAND, None, &[]);
            assert!(w.car.vel.y.abs() < 0.6, "{next:?} moves at {:.2} m/s after {n}", w.car.vel.y);
            assert!((w.car.floor().y - floor).abs() < 0.08, "{next:?} went {:.2} m", w.car.floor().y - floor);
            (most, far) = (most.max(w.car.vel.y.abs()), far.max((w.car.floor().y - floor).abs()));
        }
        println!("{next:?}: {most:.2} m/s, {far:.3} m");
    }
}
