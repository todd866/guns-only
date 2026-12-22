//! Landing: that the guidance brings the jet down safely, and that what goes wrong is told apart.

use guns_app::Land;
use guns_app::flight::{Flight, Intent};
use guns_app::runway::{Fault, Runway};
use guns_app::thumb::{SPEED_START, Thumb};
use guns_core::units::{KT, LB, deg};
use guns_core::{Controls, EventKind, V3, v3};
use guns_flight::{Handling, f22};

const FIELD: f64 = 335.8;
/// Level ground with the home runway on it.
struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        FIELD
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        FIELD
    }
    fn runway(&self) -> Option<Runway> {
        Some(RUNWAY)
    }
}
const RUNWAY: Runway = Runway {
    threshold: v3(33_000.0, FIELD, 29_700.0),
    heading: 340.0 * core::f64::consts::PI / 180.0,
    length: 2_800.0,
    width: 45.0,
};

const NO_THUMB: Intent = Intent::Thumb(Thumb { touching: false, x: 0.0, y: 0.0, speed: SPEED_START });

/// The thumb slid down the pad, as if pulling a stick back.
const PULL: Intent = Intent::Thumb(Thumb { touching: true, x: 0.0, y: -1.0, speed: SPEED_START });

/// Fly on until something decides it. Returns the seconds it took.
fn until(flight: &mut Flight, seconds: f64, mut hand: impl FnMut(&Flight) -> Intent, done: impl Fn(&Flight) -> bool) -> f64 {
    for tick in 0..(seconds * 120.0) as u32 {
        if done(flight) {
            return tick as f64 / 120.0;
        }
        let intent = hand(flight);
        flight.step(&intent, &Field);
    }
    panic!("nothing happened in {seconds} s: {:?} {:?}", flight.jet.pos, flight.rollout);
}
fn down(flight: &Flight) -> bool {
    flight.rollout.is_some() || flight.crashed.is_some()
}

#[test]
fn with_no_hands_it_lands_safely_and_one_pull_makes_it_good() {
    for law in [Handling::Original, Handling::Corrected] {
        for pull in [false, true] {
            for fuel in [500.0, 2_000.0, 4_000.0, 8_000.0, 12_000.0] {
                let mut flight = Flight::on_final(law, &RUNWAY);
                flight.jet.mass = f22::EMPTY_KG + fuel * LB;
                let flew =
                    until(&mut flight, 120.0, |f| if pull && f.frame(&Field).approach.flare { PULL } else { NO_THUMB }, down);
                assert!(flight.crashed.is_none(), "{law:?} {fuel} lb: {:?}", flight.fault);
                let t = flight.rollout.unwrap().touchdown;
                println!(
                    "{law:?} pull {pull} {fuel} lb: {flew:.0} s, sink {:.2}, {:.0} m along, {:.1} m off, grade {}, {:.0} kt",
                    t.sink,
                    t.place.along,
                    t.place.cross,
                    t.grade(),
                    flight.jet.cas() / KT
                );
                assert!(
                    if pull { t.grade() >= 88 } else { (50..88).contains(&t.grade()) },
                    "{law:?} {fuel} lb scored {}: {t:?}",
                    t.grade()
                );
                until(&mut flight, 60.0, |_| NO_THUMB, |f| f.rollout.is_none_or(|r| r.stopped));
                assert!(flight.crashed.is_none());
                let at = RUNWAY.place(flight.jet.pos);
                assert!(at.along < 2_300.0 && at.cross.abs() < 6.0, "stopped at {at:?}");
                assert!(flight.frame(&Field).approach.grade.is_some());
            }
        }
    }
}

/// Someone with two sticks who can see how far off they are and pulls gently near the ground.
fn careful(flight: &Flight) -> Intent {
    let a = flight.frame(&Field).approach;
    let jet = &flight.jet;
    let height = jet.pos.y - FIELD - 2.0;
    let track = RUNWAY.off_heading(jet.vel.heading());
    let bank = (-0.0008 * a.lateral - 1.3 * track).clamp(-0.4, 0.4);
    let climb = if height < 14.0 { -0.012 - 0.0035 * height } else { deg(-3.0) - (a.vertical / 300.0).clamp(-0.05, 0.05) };
    Intent::Hands(Controls {
        pitch: (6.0 * (climb - jet.vel.elevation())).clamp(-1.0, 1.0),
        roll: (3.0 * (bank - jet.lift_bank()) - 0.5 * jet.rates.x).clamp(-1.0, 1.0),
        throttle: 0.0,
        power_free: true,
        ..Default::default()
    })
}

#[test]
fn two_sticks_can_score_full_marks() {
    for law in [Handling::Original, Handling::Corrected] {
        let mut flight = Flight::on_final(law, &RUNWAY);
        until(&mut flight, 120.0, careful, down);
        assert!(flight.crashed.is_none(), "{law:?} {:?}", flight.fault);
        let t = flight.rollout.unwrap().touchdown;
        println!("{law:?} {t:?} {}", t.grade());
        assert!(t.grade() >= 90, "{law:?} {} {t:?}", t.grade());
    }
}

#[test]
fn a_dive_into_the_runway_breaks_the_jet_and_says_why() {
    let mut flight = Flight::on_final(Handling::Original, &RUNWAY);
    let dive = |f: &Flight| {
        let Intent::Hands(c) = careful(f) else { unreachable!() };
        let steep = f.jet.pos.y - FIELD < 16.0;
        Intent::Hands(Controls { pitch: if steep { -0.6 } else { c.pitch }, ..c })
    };
    until(&mut flight, 120.0, dive, down);
    assert!(flight.crashed.is_some() && flight.fault == Some(Fault::TooHard), "{:?} {:?}", flight.fault, flight.rollout);
}

#[test]
fn coming_down_on_the_grass_says_so() {
    let mut flight = Flight::on_final(Handling::Original, &RUNWAY);
    let beside = |f: &Flight| {
        let Intent::Hands(c) = careful(f) else { unreachable!() };
        Intent::Hands(Controls { roll: 0.0, ..c })
    };
    until(&mut flight, 120.0, beside, down);
    assert_eq!((flight.crashed.is_some(), flight.fault), (true, Some(Fault::OffTheRunway)));
}

#[test]
fn wheels_left_up_is_a_crash_and_the_avoidance_tries_to_stop_it() {
    let mut flight = Flight::on_final(Handling::Original, &RUNWAY);
    flight.jet.gear = Default::default();
    let mut took_over = false;
    for _ in 0..90 * 120 {
        let intent = careful(&flight);
        flight.step(&intent, &Field);
        took_over |= flight.frame(&Field).gcas.flying;
    }
    assert!(took_over && flight.crashed.is_none() && flight.rollout.is_none());
}

#[test]
fn stopped_it_can_take_off_again() {
    for law in [Handling::Original, Handling::Corrected] {
        let mut flight = Flight::on_final(law, &RUNWAY);
        until(&mut flight, 120.0, |_| NO_THUMB, down);
        until(&mut flight, 60.0, |_| NO_THUMB, |f| f.rollout.is_some_and(|r| r.stopped));
        // Back to the beginning of the runway, as after a restart, and full power.
        flight.jet.pos = RUNWAY.point(100.0, 0.0);
        let go = |f: &Flight| {
            Intent::Hands(Controls { throttle: 2.0, pitch: if f.jet.cas() > 60.0 { 0.6 } else { 0.0 }, ..Default::default() })
        };
        let ran = until(&mut flight, 40.0, go, |f| f.rollout.is_none());
        assert!(flight.crashed.is_none(), "{law:?}: ran off the end");
        println!("{law:?} airborne after {ran:.0} s and {:.0} m", RUNWAY.place(flight.jet.pos).along);
        until(&mut flight, 30.0, go, |f| f.jet.pos.y > FIELD + 200.0);
        assert!(flight.crashed.is_none());
    }
}

#[test]
fn a_touchdown_is_told_once_and_then_a_stop() {
    let mut flight = Flight::on_final(Handling::Original, &RUNWAY);
    let mut told = Vec::new();
    for _ in 0..120 * 120 {
        flight.step(&NO_THUMB, &Field);
        told.extend(flight.frame(&Field).events.iter().map(|e| e.kind));
    }
    told.retain(|k| *k != EventKind::GearMoved);
    assert_eq!(told, [EventKind::Touchdown, EventKind::Stopped]);
}

/// The wheels are drawn 1.98 m below the middle of the jet.
#[test]
fn it_rolls_on_its_wheels() {
    let mut flight = Flight::on_final(Handling::Original, &RUNWAY);
    until(&mut flight, 120.0, |_| NO_THUMB, down);
    until(&mut flight, 60.0, |_| NO_THUMB, |f| f.rollout.is_some_and(|r| r.stopped));
    assert!((flight.jet.pos.y - FIELD - 1.98).abs() < 0.02 && flight.jet.att.up().dot(V3::UP) > 0.9999);
    assert!(flight.frame(&Field).player.on_ground);
}
