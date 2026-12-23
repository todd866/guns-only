//! The gravel bars, played by script on every kind of controller.
//! `cargo test -p guns-app --test bush -- --nocapture` prints the sheets.

use guns_app::bush::guest::Guest;
use guns_app::bush::{Bush, LENGTH, NEED, Stage, page};
use guns_app::land::Land;
use guns_core::units::to_deg;
use guns_core::{DT, Device};
use guns_render::guns_world::{Map, maps};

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
        b.read(&input, 1_920.0, None, &Bed, picture);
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
