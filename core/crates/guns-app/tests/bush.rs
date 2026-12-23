//! The gravel bars, played by script on every kind of controller.
//! `cargo test -p guns-app --test bush -- --nocapture` prints the sheets.

use guns_app::bush::guest::Guest;
use guns_app::bush::{Bush, LENGTH, NEED, Stage, page};
use guns_app::{App, Craft, Glass, Go, Land, Terrain};
use guns_core::units::to_deg;
use guns_core::{DT, Device, DeviceInput};
use guns_render::guns_world::towns::Towns;
use guns_render::guns_world::{Ground, Map, Pack, maps};
use std::sync::Arc;

/// The river bed, level: what is on it comes from the bars themselves.
struct Bed;
impl Land for Bed {
    fn height(&self, _: f64, _: f64) -> f64 {
        8.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        8.0
    }
    fn map(&self) -> &'static Map {
        &maps::ALASKA
    }
}

/// Until the sheet, or for so many seconds.
fn play(which: usize, guest: &mut Guest, most: f64) -> Bush {
    let mut b = Bush::new(which, true, &Bed);
    let trace = std::env::var("TRACE").is_ok();
    let mut was = Stage::Over;
    let picture = 1.0 / 60.0;
    while b.stage != Stage::Over && b.time < most {
        let input = guest.input(&b, b.wheels_up(&Bed));
        b.read(&input, guest.shape.0, guest.shape.1, &Bed, picture);
        for _ in 0..(picture / DT).round() as usize {
            b.step(&Bed);
        }
        if trace && (b.stage != was || (b.time * 60.0) as i64 % 30 == 0) {
            let [past, right] = b.place();
            let (_, nose, bank) = b.cub.att.heading_pitch_bank();
            println!("{:6.1} {:?} past {past:.0} right {right:.1} up {:.2} mph {:.0} vy {:.2} nose {:.0} bank {:.0} thr {:.2} pull {:.2} off {:.0} r {:.2} foot {:.2} {:?}", b.time, b.stage, b.wheels_up(&Bed), b.cub.tas() / 0.44704, b.cub.vel.y, to_deg(nose), to_deg(bank), b.cub.throttle, b.cub.surfaces.elevator, to_deg(guns_core::math::wrap_pi(b.cub.att.heading_pitch_bank().0 - b.heading())), b.cub.rates.z, b.cub.surfaces.rudder, b.cub.broken);
        }
        was = b.stage;
    }
    b
}

fn read_out(what: &str, b: &Bush) {
    println!("{what}: {:.0} s\n    {}", b.time, page::rows(b).into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n    "));
}

#[test]
fn everybody_gets_in_and_out_of_the_long_bar() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        let b = play(0, &mut Guest::new(device), 400.0);
        read_out(&format!("{device:?}"), &b);
        let n = b.notes;
        assert_eq!(b.stage, Stage::Over, "{device:?}");
        assert_eq!(n.broken, 0, "{device:?}");
        assert!((n.length().unwrap() / b.bar().length - 1.0).abs() < 0.12, "{device:?}");
        assert!(n.spot.unwrap().abs() < 2.0 * LENGTH && n.rolled > 6.0, "{device:?}");
        assert!((120.0..230.0).contains(&(b.time)), "two to three minutes and not {:.0} s", b.time);
    }
}

#[test]
fn each_bar_can_be_done() {
    for which in 0..4 {
        let b = play(which, &mut Guest::new(Device::Pad), 400.0);
        read_out(b.bar().name, &b);
        assert_eq!(b.stage, Stage::Over);
    }
}

#[test]
fn what_a_take_off_needs_is_what_the_card_says() {
    let b = play(0, &mut Guest::new(Device::Pad), 400.0);
    let run = b.notes.run.unwrap();
    println!("off in {run:.0} m; the card allows {:.0}", NEED / 1.5);
    assert!((run * 1.5 / NEED - 1.0).abs() < 0.2);
}

/// Left alone on the way down it comes down near the place, and not always near enough: the player has to do something,
/// and not a lot.
#[test]
fn left_alone_it_lands_near_the_place() {
    for which in 0..4 {
        let mut guest = Guest::new(Device::Pad);
        guest.rests = true;
        let b = play(which, &mut guest, 400.0);
        let spot = b.notes.spot.unwrap() / LENGTH;
        println!("{}: {spot:.1} lengths past the place", b.bar().name);
        assert!((-1.0..2.5).contains(&spot));
    }
}

/// On the land itself, through the menu and the whole game, as a player gets it.
#[test]
fn the_game_takes_them_there_and_back() {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
    let mut app = App::new(Box::new(Terrain::new(ground, Some(towns))), b"begun yes\nover alaska-knik\nview chase", false);
    let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &none);
    app.fly_to(Go::Gravel, &none);
    assert_eq!(app.wants(), Some(Craft::Cub));
    app.arrives(Craft::Cub, true);
    let mut time = 0.0;
    for which in 0..4 {
        app.begin_bar(which);
        let mut guest = Guest::new(Device::Pad);
        let from = time;
        while app.bushed().unwrap().stage != Stage::Over && time - from < 300.0 {
            let input = guest.input(app.bushed().unwrap(), app.bar_height());
            time += 1.0 / 60.0;
            app.advance(time, &input);
            assert!(app.frame().player.pos.is_finite());
        }
        let b = app.bushed().unwrap();
        read_out(b.bar().name, b);
        assert_eq!((b.stage, b.notes.broken), (Stage::Over, 0), "{}", b.bar().name);
    }
    // On to the next with a press, and out of it by the menu.
    for _ in 0..200 {
        let input = Guest::new(Device::Pad).input(app.bushed().unwrap(), 0.0);
        time += 1.0 / 60.0;
        app.advance(time, &input);
    }
    app.fly_to(Go::KnikArm, &none);
    assert!(app.bushed().is_none());
}

/// Whoever wants no help has it in his own hands: it can be flown down the bar and it can be broken.
#[test]
fn with_no_help_it_does_what_it_is_told() {
    let mut b = Bush::new(0, false, &Bed);
    b.begin(Stage::Final, &Bed);
    let dive = DeviceInput { device: Device::Pad as u32, pads: 1, left: [0.0, 1.0], ..Default::default() };
    let mut broke = false;
    for _ in 0..60 * 10 {
        b.read(&dive, 1_920.0, None, &Bed, 1.0 / 60.0);
        b.step(&Bed);
        b.step(&Bed);
        broke |= b.fallen.is_some();
    }
    assert!(broke && b.notes.broken > 0 && b.stage == Stage::Final);
}

/// Held upright, with fingers, to the sheet and past it.
#[test]
fn a_phone_gets_past_the_cards() {
    let mut guest = Guest::new(Device::Touch);
    guest.shape = (499.0, Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] }));
    let b = play(0, &mut guest, 400.0);
    assert_eq!((b.stage, b.notes.left), (Stage::Over, false));
    guest.leaves = true;
    let b = play(0, &mut guest, 400.0);
    assert!(b.stage == Stage::Over && b.notes.left && b.notes.spot.is_none());
}
