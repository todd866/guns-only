//! The jet looks after itself under one thumb.

use guns_app::Plain;
use guns_app::flight::{Flight, Intent};
use guns_app::thumb::{SPEED_START, Thumb};
use guns_core::units::{KT, deg};
use guns_flight::Handling;

fn hold(flight: &mut Flight, seconds: u32, thumb: Thumb) {
    for _ in 0..seconds * 120 {
        flight.step(&Intent::Thumb(thumb), &Plain);
    }
}

#[test]
fn a_lean_turns_a_slide_climbs_and_letting_go_levels_off() {
    for law in [Handling::Original, Handling::Corrected] {
        let mut flight = Flight::new(law);
        let rest = Thumb { speed: SPEED_START, ..Default::default() };
        let before = flight.jet.vel.heading();
        hold(&mut flight, 6, Thumb { touching: true, x: 0.8, y: -0.3, ..rest });
        let jet = &flight.jet;
        assert!((jet.lift_bank() - deg(60.0)).abs() < deg(6.0), "{law:?} {}", jet.lift_bank());
        assert!(guns_core::math::wrap_pi(jet.vel.heading() - before) > deg(20.0));
        assert!(jet.vel.elevation() > deg(20.0), "{law:?} {}", jet.vel.elevation());
        hold(&mut flight, 14, rest);
        let jet = &flight.jet;
        assert!(jet.lift_bank().abs() < deg(1.0) && jet.vel.elevation().abs() < deg(1.5), "{law:?} {jet:?}");
        hold(&mut flight, 30, rest);
        assert!((flight.jet.cas() - SPEED_START).abs() < 8.0 * KT, "{law:?} {} kt", flight.jet.cas() / KT);
    }
}

/// The steepest slides, held for a minute, stay flyable.
#[test]
fn a_heavy_thumb_cannot_lose_the_jet() {
    for law in [Handling::Original, Handling::Corrected] {
        for (x, y) in [(1.0, -1.0), (-1.0, 1.0), (0.0, -1.0), (0.0, 1.0)] {
            let mut flight = Flight::new(law);
            hold(&mut flight, 60, Thumb { touching: true, x, y, speed: SPEED_START, go: false, lifts: false, faster: 0.0 });
            assert!(flight.crashed.is_none() && flight.jet.alpha().abs() < deg(35.0), "{law:?} {x} {y} {:?}", flight.jet.alpha());
        }
    }
}
