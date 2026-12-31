//! Leaving the runway and coming back to it: that flying as the marks ask works for every weight and every
//! kind of control, and that what goes wrong is told apart.

use guns_app::Land;
use guns_app::circuit::aerobrake;
use guns_app::flight::{Flight, Intent};
use guns_app::hands::SHORT;
use guns_app::runway::{Fault, Landing, Runway, Touchdown};
use guns_app::thumb::{SPEED_START, Thumb};
use guns_core::frame::Leg;
use guns_core::math::cos;
use guns_core::units::{KT, LB};
use guns_core::{Controls, EventKind, V3, v3};
use guns_flight::{Gear, Handling, Jet};
use guns_render::guns_world::{Ground, Pack};
use std::sync::Arc;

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
    break_left: true,
    circuit: 457.2,
};

const LAWS: [Handling; 2] = [Handling::Original, Handling::Corrected];
const THUMB: Thumb = Thumb { touching: false, x: 0.0, y: 0.0, speed: SPEED_START, go: false, lifts: false, faster: 0.0 };
const NO_THUMB: Intent = Intent::Thumb(THUMB);
/// The thumb slid down the pad, as if pulling a stick back.
const PULL: Intent = Intent::Thumb(Thumb { touching: true, y: -1.0, ..THUMB });

/// Fly on until something decides it. Returns the seconds it took.
fn until(flight: &mut Flight, seconds: f64, mut hand: impl FnMut(&mut Flight) -> Intent, done: impl Fn(&Flight) -> bool) -> f64 {
    for tick in 0..(seconds * 120.0) as u32 {
        if done(flight) {
            return tick as f64 / 120.0;
        }
        let intent = hand(flight);
        flight.step(&intent, &Field);
    }
    let a = flight.frame(&Field).approach;
    panic!("nothing happened in {seconds} s: {a:?} {:?} {:?}", RUNWAY.place(flight.jet.pos), flight.rollout);
}
fn down(flight: &Flight) -> bool {
    flight.rollout.is_some() || flight.crashed.is_some()
}
fn leg(flight: &Flight) -> Leg {
    flight.frame(&Field).approach.leg
}
fn weigh(flight: &mut Flight, fuel: f64) {
    let frame = flight.jet.frame;
    flight.jet.mass = frame.empty_kg + fuel.min(frame.full_lb) * LB;
}

#[test]
fn with_no_hands_it_lands_safely_and_one_pull_makes_it_good() {
    for law in LAWS {
        for fuel in [500.0, 2_000.0, 5_000.0, 8_000.0, 12_000.0, 18_000.0] {
            let mut grades = [false, true].map(|pull| {
                let mut flight = Flight::on_final(law, &RUNWAY);
                weigh(&mut flight, fuel);
                until(&mut flight, 120.0, |f| if pull && f.frame(&Field).approach.flare { PULL } else { NO_THUMB }, down);
                assert!(flight.crashed.is_none(), "{law:?} {fuel} lb: {:?}", flight.fault);
                let t = flight.rollout.unwrap().touchdown.unwrap();
                let l = t.landing();
                println!("{law:?} pull {pull} {fuel} lb: {:.0} kt, {t:?} {l:?}", flight.jet.cas() / KT);
                until(&mut flight, 60.0, |_| NO_THUMB, |f| f.rollout.is_none_or(|r| r.stopped));
                let at = RUNWAY.place(flight.jet.pos);
                assert!(flight.crashed.is_none() && at.along < 2_300.0 && at.cross.abs() < 6.0, "stopped at {at:?}");
                assert_eq!(flight.landing(), Some(l));
                l.grade
            });
            assert!(grades[0] >= 60 && grades[1] >= 90, "{law:?} {fuel} lb scored {grades:?}");
            grades.sort();
            assert!(grades[0] < grades[1]);
        }
    }
}

/// The browser game broke any jet with 5,000 lb of fuel or less for landing as slowly as a light jet should:
/// under 55 m/s, whatever it weighed.
#[test]
fn a_light_jet_is_not_lost_for_landing_properly() {
    for law in LAWS {
        for fuel in [0.0, 1_000.0, 3_000.0, 5_000.0] {
            let mut flight = Flight::on_final(law, &RUNWAY);
            weigh(&mut flight, fuel);
            let mut slowest = f64::MAX;
            until(
                &mut flight,
                120.0,
                |f| {
                    slowest = slowest.min(f.jet.cas());
                    if f.frame(&Field).approach.flare { PULL } else { NO_THUMB }
                },
                down,
            );
            println!("{law:?} {fuel} lb: down at {slowest:.1} m/s {:?}", flight.rollout.map(|r| r.touchdown));
            assert!(flight.crashed.is_none() && flight.rollout.unwrap().touchdown.unwrap().landing().grade >= 90);
        }
        // And slow alone breaks nothing.
        let mut flight = Flight::on_final(law, &RUNWAY);
        weigh(&mut flight, 1_000.0);
        flight.jet.vel = V3::from_heading(RUNWAY.heading, 0.0) * 50.0 - V3::UP;
        flight.jet.velocity_in_air = flight.jet.vel;
        assert_eq!(Touchdown::judge(&at_the_numbers(flight.jet), &RUNWAY).unwrap().fault, None);
    }
}
fn at_the_numbers(mut jet: Jet) -> Jet {
    jet.pos = RUNWAY.point(400.0, 0.0);
    jet
}

/// Someone at two sticks who does what the marks say: puts the path marker on the diamond, and works the
/// power, the gear and the flare as the line of advice asks.
fn follow(flight: &mut Flight, fuel_power: f64) -> Intent {
    let a = flight.frame(&Field).approach;
    let jet = &mut flight.jet;
    match a.leg {
        Leg::Away if jet.vel.y > 1.0 && jet.pos.y > FIELD + 17.0 => jet.gear.down = false,
        Leg::Downwind if jet.cas() < 245.0 * KT && RUNWAY.place(jet.pos).along < 300.0 => jet.gear.down = true,
        _ => {}
    }
    let taking_off = matches!(a.leg, Leg::LineUp | Leg::Roll | Leg::Rotate | Leg::Away);
    let mut c = Controls { throttle: fuel_power, power_free: !taking_off, ..Default::default() };
    match a.leg {
        Leg::Rotate => c.pitch = 0.85,
        Leg::RollOut => c.pitch = if aerobrake(jet.cas(), &RUNWAY, jet.pos) { 1.0 } else { 0.0 },
        Leg::LineUp | Leg::Roll | Leg::None => {}
        _ => {
            let to = a.steer;
            let round = guns_core::math::remainder(to.heading() - jet.vel.heading(), guns_core::math::TAU);
            // Bank that brings the marker round to the diamond in the two and a half seconds it leads by.
            let bank = guns_core::math::atan2(jet.vel.length() * round / 2.5, 9.81).clamp(-1.25, 1.25);
            c.roll = (2.2 * (bank - jet.lift_bank()) - 0.4 * jet.rates.x).clamp(-1.0, 1.0);
            let climb = if a.flare && a.leg == Leg::Final {
                -0.012 - 0.0045 * (jet.pos.y - FIELD - 2.5).max(0.0)
            } else {
                to.elevation()
            };
            let wanted = 1.0 / cos(jet.lift_bank()).max(0.3) + jet.tas() / 9.81 * 1.2 * (climb - jet.vel.elevation());
            let level = if jet.gear.down { 1.0 / cos(jet.lift_bank()).max(0.6) } else { 1.0 };
            let full = if jet.gear.down { 2.0 } else { jet.pull_available() - 1.0 };
            c.pitch = ((wanted - level) / full.max(0.5)).clamp(-1.0, 1.0);
        }
    }
    Intent::Hands(c)
}

/// The figures on the line-up card in the accident report are 136 knots to rotate and 163 to fly, for an F-22's
/// take-off on full dry power. The heavier jet with the smaller wing needs some ten knots more of each.
#[test]
fn it_takes_off_at_the_speeds_on_the_card() {
    for law in LAWS {
        let mut flight = Flight::lined_up(law, &RUNWAY);
        assert_eq!(leg(&flight), Leg::None);
        until(&mut flight, 60.0, |f| follow(f, 1.0), |f| leg(f) == Leg::Rotate);
        let rotated = flight.jet.cas() / KT;
        until(&mut flight, 60.0, |f| follow(f, 1.0), |f| f.rollout.is_none());
        let (flew, ran) = (flight.jet.cas() / KT, RUNWAY.place(flight.jet.pos).along - 60.0);
        println!("{law:?}: rotated at {rotated:.0} kt, flew at {flew:.0} after {ran:.0} m");
        let more = if law == Handling::Corrected { 9.0 } else { 0.0 };
        assert!((130.0..142.0).contains(&(rotated - more)) && (148.0..172.0).contains(&(flew - more)), "{law:?} {rotated} {flew}");
        assert!((300.0..1_500.0).contains(&ran));
        until(&mut flight, 60.0, |f| follow(f, 1.0), |f| f.jet.gear.leg == 0.0 && f.jet.pos.y > FIELD + 150.0);
        assert!(flight.crashed.is_none() && flight.landing().is_none());
    }
}

#[test]
fn wheels_raised_too_soon_drop_the_jet_on_its_belly() {
    let mut flight = Flight::lined_up(Handling::Corrected, &RUNWAY);
    until(&mut flight, 60.0, |f| follow(f, 1.0), |f| f.rollout.is_none());
    flight.jet.gear = Gear { door: 0.0, leg: 0.0, down: false };
    let sink = |_: &mut Flight| Intent::Hands(Controls { pitch: -0.1, override_limit: true, ..Default::default() });
    until(&mut flight, 20.0, sink, |f| f.crashed.is_some());
    assert_eq!(flight.landing().unwrap(), Landing { grade: 0, reason: "WHEELS NOT DOWN" });
}

#[test]
fn a_thumb_takes_off_and_the_jet_sees_to_its_gear() {
    for law in LAWS {
        let mut flight = Flight::lined_up(law, &RUNWAY);
        for _ in 0..600 {
            flight.step(&NO_THUMB, &Field);
        }
        assert!(flight.jet.vel.length() < 0.1);
        let go = Intent::Thumb(Thumb { go: true, ..THUMB });
        let lift = Intent::Thumb(Thumb { go: true, touching: true, y: -0.6, ..THUMB });
        until(&mut flight, 60.0, |f| if leg(f) == Leg::Rotate { lift } else { go }, |f| f.rollout.is_none());
        until(&mut flight, 60.0, |_| NO_THUMB, |f| f.jet.gear.leg == 0.0);
        until(&mut flight, 60.0, |_| NO_THUMB, |f| f.jet.pos.y > FIELD + 60.0);
        assert!(flight.crashed.is_none());
    }
}

/// Round the overhead circuit in both directions, by thumb and by hand, heavy and light. Ground avoidance is
/// on guard all the way and must find nothing to do.
#[test]
fn the_overhead_break_ends_in_a_landing() {
    for law in LAWS {
        for break_left in [true, false] {
            for fuel in [2_000.0, 12_000.0] {
                for by_thumb in [true, false] {
                    let runway = Runway { break_left, ..RUNWAY };
                    struct Turned(Runway);
                    impl Land for Turned {
                        fn height(&self, _: f64, _: f64) -> f64 {
                            FIELD
                        }
                        fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
                            FIELD
                        }
                        fn runway(&self) -> Option<Runway> {
                            Some(self.0)
                        }
                    }
                    let land = Turned(runway);
                    let mut flight = Flight::on_initial(law, &runway);
                    weigh(&mut flight, fuel);
                    let what = format!("{law:?} left {break_left} {fuel} lb thumb {by_thumb}");
                    let (mut legs, mut hardest, mut widest) = (vec![], 0.0f64, 0.0f64);
                    let mut ticks = 0;
                    while flight.landing().is_none() {
                        let a = flight.frame(&land).approach;
                        let intent = if !by_thumb {
                            follow(&mut flight, 0.0)
                        } else if a.flare && a.leg == Leg::Final {
                            PULL
                        } else {
                            NO_THUMB
                        };
                        flight.step(&intent, &land);
                        let a = flight.frame(&land).approach;
                        if legs.last() != Some(&a.leg) {
                            let at = runway.place(flight.jet.pos);
                            println!(
                                "{what}: {:?} at {:.0} s, {:.0} along {:.0} aside, {:.0} m up, {:.0} kt",
                                a.leg,
                                ticks as f64 / 120.0,
                                at.along,
                                at.cross,
                                flight.jet.pos.y - FIELD,
                                flight.jet.cas() / KT
                            );
                            legs.push(a.leg);
                        }
                        if a.leg == Leg::Break {
                            hardest = hardest.max(flight.jet.g);
                        }
                        widest = widest.max(runway.place(flight.jet.pos).cross.abs());
                        assert!(!flight.frame(&land).gcas.flying, "{what}: avoidance took over in {:?}", a.leg);
                        ticks += 1;
                        assert!(ticks < 300 * 120, "{what}: {a:?}");
                    }
                    let l = flight.landing().unwrap();
                    println!("{what}: {l:?} after {:.0} s, {hardest:.1} G, {widest:.0} m wide", ticks as f64 / 120.0);
                    assert_eq!(legs, [Leg::Initial, Leg::Break, Leg::Downwind, Leg::Base, Leg::Final, Leg::RollOut], "{what}");
                    assert!((2.5..4.0).contains(&hardest) && (1_200.0..2_600.0).contains(&widest), "{what}");
                    assert!(l.grade >= 75, "{what}: {l:?}");
                }
            }
        }
    }
}

/// The same over the real hills round the home runway, where the ground is not flat and comes closer.
#[test]
fn the_circuit_clears_the_land_round_home() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
    let land = Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap());
    let runway = land.runway().unwrap();
    for law in LAWS {
        let mut flight = Flight::lined_up(law, &runway);
        let mut lowest = f64::MAX;
        for tick in 0..700 * 120 {
            let a = flight.frame(&land).approach;
            let thumb = match a.leg {
                Leg::LineUp | Leg::Roll => Thumb { go: true, ..THUMB },
                Leg::Rotate => Thumb { go: true, touching: true, y: -0.6, ..THUMB },
                Leg::Final if a.flare => Thumb { touching: true, y: -1.0, ..THUMB },
                _ => THUMB,
            };
            flight.step(&Intent::Thumb(thumb), &land);
            if tick == 60 * 120 {
                flight.go_home();
            }
            let f = flight.frame(&land);
            assert!(!f.gcas.flying, "{law:?}: avoidance took over in {:?}", a.leg);
            if matches!(a.leg, Leg::Initial | Leg::Break | Leg::Downwind | Leg::Base) {
                lowest = lowest.min(f.player.agl);
            }
            if tick > 60 * 120 && flight.landing().is_some() {
                break;
            }
        }
        println!("{law:?}: {:?}, never under {lowest:.0} m", flight.landing());
        assert!(flight.landing().unwrap().grade >= 80 && lowest > 90.0, "{law:?}");
    }
}

/// One flight, as a mission would chain it: off the runway, away somewhere, and home to land.
#[test]
fn it_goes_out_and_comes_home() {
    for law in LAWS {
        let mut flight = Flight::lined_up(law, &RUNWAY);
        until(&mut flight, 60.0, |f| follow(f, 1.0), |f| leg(f) == Leg::None && f.rollout.is_none());
        let away = |_: &mut Flight| Intent::Thumb(Thumb { touching: true, x: 0.5, y: 0.0, ..THUMB });
        until(&mut flight, 60.0, away, |f| f.jet.vel.heading() > 1.0 && f.jet.vel.heading() < 2.0);
        for _ in 0..40 * 120 {
            flight.step(&NO_THUMB, &Field);
        }
        flight.go_home();
        let took = until(
            &mut flight,
            600.0,
            |f| if f.frame(&Field).approach.flare { PULL } else { NO_THUMB },
            |f| f.landing().is_some(),
        );
        println!("{law:?}: home after {took:.0} s: {:?}", flight.landing());
        assert!(flight.landing().unwrap().grade >= 80);
    }
}

#[test]
fn a_straight_in_can_be_flown_by_hand() {
    for law in LAWS {
        let mut flight = Flight::on_final(law, &RUNWAY);
        until(&mut flight, 120.0, |f| follow(f, 0.0), down);
        let l = flight.rollout.expect("on its wheels").touchdown.unwrap().landing();
        println!("{law:?} {l:?}");
        assert!(l.grade >= 85, "{law:?} {l:?}");
    }
}

/// With help the brakes come on and the nose finds the middle. Without it neither happens until somebody does it.
#[test]
fn without_help_nothing_brakes_or_steers_after_landing_but_the_pilot() {
    let rolled = |unhelped: bool, throttle: f64, roll: f64| {
        let mut flight = Flight::on_final(Handling::Corrected, &RUNWAY);
        until(&mut flight, 120.0, |f| follow(f, 0.0), down);
        let hands = Intent::Hands(Controls { unhelped, throttle, roll, ..Default::default() });
        // The nose comes down.
        let settle = Intent::Hands(Controls { unhelped, throttle, ..Default::default() });
        (0..4 * 120).for_each(|_| flight.step(&settle, &Field));
        let (speed, heading) = (flight.jet.vel.length() / KT, flight.jet.vel.heading());
        (0..2 * 120).for_each(|_| flight.step(&hands, &Field));
        println!("{unhelped} {throttle} {roll}: {:?} heading {:.2}", RUNWAY.place(flight.jet.pos), heading.to_degrees());
        assert!(flight.crashed.is_none(), "{unhelped} {throttle} {roll}");
        (speed - flight.jet.vel.length() / KT, (flight.jet.vel.heading() - heading).abs(), flight.landing().is_some())
    };
    let (helped, ..) = rolled(false, 0.0, 0.0);
    let (alone, turned, graded) = rolled(true, SHORT, 0.0);
    let (braked, _, done) = rolled(true, 0.0, 0.0);
    println!("in two seconds: helped {helped:.0} knots, alone {alone:.0}, on the brakes {braked:.0}");
    assert!(helped > 10.0 && braked > 10.0 && alone < 6.0, "{helped} {alone} {braked}");
    assert!(turned < 1e-6 && !graded && done, "{turned} {graded} {done}");
    assert!(rolled(true, SHORT, 0.2).1 > 0.01, "and he can steer it");
}

/// Two engines: about 45 pounds a minute standing, and more than two thousand with everything lit low down.
#[test]
fn fuel_burns_by_how_hard_the_engines_push_and_the_jet_gets_lighter() {
    let minute = |throttle: f64| {
        let mut flight = Flight::begin(Handling::Corrected, v3(0.0, 600.0, 0.0), V3::FORWARD, 400.0 * KT);
        let frame = flight.jet.frame;
        flight.fill(frame.full_lb);
        let hands = Intent::Hands(Controls { throttle, ..Default::default() });
        (0..15 * 120).for_each(|_| flight.step(&hands, &Field));
        let left = flight.frame(&Field).sortie.fuel;
        assert!((flight.jet.mass - frame.empty_kg - left * LB).abs() < 0.1);
        (frame.full_lb - left) * 4.0
    };
    let [idle, dry, lit] = [0.0, 1.0, 2.0].map(minute);
    println!("a minute: idle {idle:.0} lb, dry {dry:.0}, burner {lit:.0}");
    assert!((40.0..90.0).contains(&idle) && (380.0..750.0).contains(&dry) && (1_600.0..2_700.0).contains(&lit), "{idle} {dry} {lit}");
}

/// One lever: just short of all the way back is idle, and all the way back puts the speed brake out.
#[test]
fn the_speed_brake_comes_out_when_the_lever_is_all_the_way_back() {
    let after = |throttle: f64| {
        let mut flight = Flight::begin(Handling::Corrected, v3(0.0, 3_000.0, 0.0), V3::FORWARD, 400.0 * KT);
        (0..5 * 120).for_each(|_| flight.step(&Intent::Hands(Controls { throttle, ..Default::default() }), &Field));
        (flight.jet.brake, flight.jet.cas() / KT)
    };
    let ((shut, fast), (out, slow)) = (after(SHORT), after(0.0));
    assert!(shut < 0.01 && out > 0.9, "{shut} {out}");
    assert!(slow < fast - 10.0, "{slow} against {fast}");
}

/// With 15 m trees as the ground, as near to the runway as an airfield lets them grow.
struct Wood;
impl Land for Wood {
    fn height(&self, east: f64, north: f64) -> f64 {
        FIELD + if RUNWAY.place(v3(east, FIELD, north)).along < -400.0 { 15.0 } else { 0.0 }
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        FIELD + 15.0
    }
    fn runway(&self) -> Option<Runway> {
        Some(RUNWAY)
    }
}

#[test]
fn an_approach_that_falls_short_is_caught_above_the_trees_and_a_good_one_is_left_alone() {
    for law in LAWS {
        for (steep, caught) in [(0.0, false), (-0.12, true), (-0.25, true)] {
            let mut flight = Flight::on_final(law, &RUNWAY);
            let mut took = false;
            for _ in 0..70 * 120 {
                let Intent::Hands(c) = follow(&mut flight, 0.0) else { unreachable!() };
                let short = flight.frame(&Wood).approach.distance > 500.0;
                let pitch = if steep < 0.0 && short { steep } else { c.pitch };
                flight.step(&Intent::Hands(Controls { pitch, ..c }), &Wood);
                took |= flight.frame(&Wood).gcas.flying;
                if flight.landing().is_some() {
                    break;
                }
            }
            assert!(flight.crashed.is_none(), "{law:?} {steep}: {:?}", flight.fault);
            assert_eq!(took, caught, "{law:?} {steep}");
        }
    }
}

#[test]
fn a_dive_into_the_runway_is_caught_unless_the_pilot_insists() {
    let mut flight = Flight::on_final(Handling::Corrected, &RUNWAY);
    let dive = |f: &mut Flight, insist: bool| {
        let Intent::Hands(c) = follow(f, 0.0) else { unreachable!() };
        let low = f.jet.pos.y - FIELD < if insist { 14.0 } else { 40.0 };
        Intent::Hands(Controls { pitch: if low { -0.8 } else { c.pitch }, override_limit: low && insist, ..c })
    };
    until(&mut flight, 120.0, |f| dive(f, false), |f| f.frame(&Field).gcas.flying);
    until(&mut flight, 60.0, |_| NO_THUMB, |f| f.rollout.is_some());
    assert!(flight.crashed.is_none());
    let mut flight = Flight::on_final(Handling::Corrected, &RUNWAY);
    until(&mut flight, 120.0, |f| dive(f, true), down);
    assert_eq!(flight.landing(), Some(Landing { grade: 0, reason: Fault::TooHard.words() }), "{:?}", flight.rollout);
}

#[test]
fn coming_down_on_the_grass_says_so() {
    let mut flight = Flight::on_final(Handling::Corrected, &RUNWAY);
    let beside = |f: &mut Flight| {
        let Intent::Hands(c) = follow(f, 0.0) else { unreachable!() };
        // Ground avoidance would not have it, unless the pilot insists.
        Intent::Hands(Controls { roll: 0.0, override_limit: f.jet.pos.y < FIELD + 15.0, ..c })
    };
    until(&mut flight, 120.0, beside, down);
    assert_eq!(flight.fault, Some(Fault::OffTheRunway));
}

#[test]
fn after_landing_it_can_go_again() {
    for law in LAWS {
        let mut flight = Flight::on_final(law, &RUNWAY);
        until(&mut flight, 120.0, |_| NO_THUMB, down);
        until(&mut flight, 60.0, |f| follow(f, 1.0), |_| true);
        let go = |f: &mut Flight| {
            Intent::Hands(Controls { throttle: 1.0, pitch: if f.jet.cas() > 68.0 { 0.8 } else { 0.0 }, ..Default::default() })
        };
        until(&mut flight, 40.0, go, |f| f.rollout.is_none());
        assert!(flight.landing().is_none());
        until(&mut flight, 30.0, go, |f| f.jet.pos.y > FIELD + 200.0);
    }
}

#[test]
fn a_touchdown_is_told_once_and_then_a_stop() {
    let mut flight = Flight::on_final(Handling::Corrected, &RUNWAY);
    let mut told = Vec::new();
    for _ in 0..140 * 120 {
        flight.step(&NO_THUMB, &Field);
        told.extend(flight.frame(&Field).events.iter().map(|e| e.kind));
    }
    assert_eq!(told, [EventKind::Touchdown, EventKind::Stopped]);
    // The wheels are drawn 1.98 m below the middle of the jet.
    assert!((flight.jet.pos.y - FIELD - 1.98).abs() < 0.02 && flight.jet.att.up().dot(V3::UP) > 0.9999);
    assert!(flight.frame(&Field).player.on_ground);
}

#[test]
fn there_is_a_speed_to_fly_in_the_circuit_and_none_in_ordinary_flight() {
    let mut flight = Flight::new(Handling::Corrected);
    flight.step(&NO_THUMB, &Field);
    let away = flight.frame(&Field).approach;
    assert_eq!((away.leg, away.speed), (Leg::None, 0.0));
    for mut flight in [Flight::on_initial(Handling::Corrected, &RUNWAY), Flight::on_final(Handling::Corrected, &RUNWAY)] {
        flight.step(&NO_THUMB, &Field);
        let a = flight.frame(&Field).approach;
        assert!(a.leg != Leg::None && a.speed > 60.0, "{a:?}");
    }
}

/// The same hands on a phone that is tilted, with the shake that hands have, through the sensors' angles.
#[test]
fn a_tilted_phone_flies_the_overhead_and_lands() {
    use guns_app::tilt::{DEAD, FULL, Reading, Tilt};
    for law in LAWS {
        let mut flight = Flight::on_initial(law, &RUNWAY);
        let (mut tilt, mut time) = (Tilt::default(), 0.0);
        let mut feel = |tilt: &mut Tilt, right: f64, back: f64| {
            time += 1.0 / 60.0;
            let shake = 0.25 * guns_core::math::sin(56.5 * time);
            tilt.feel(&Reading { time, alpha: 0.0, beta: 40.0 + back + shake, gamma: right - shake, turned: 0.0 });
        };
        (0..30).for_each(|_| feel(&mut tilt, 0.0, 0.0));
        // How far to tilt for so much of the jet's stick, which is finer near its middle.
        let far = |c: f64| {
            let mut x = c;
            (0..8).for_each(|_| x -= (0.65 * x + 0.35 * x * x * x - c) / (0.65 + 1.05 * x * x));
            if x.abs() < 0.01 { 0.0 } else { x.signum() * (DEAD + x.abs() * (FULL - DEAD)) }
        };
        let mut wish = Controls::default();
        for tick in 0..300 * 120 {
            if tick % 2 == 0 {
                let Intent::Hands(c) = follow(&mut flight, 0.0) else { unreachable!() };
                wish = c;
                feel(&mut tilt, far(c.roll), far(c.pitch));
            }
            let [x, y] = tilt.stick().map(f64::from).map(|v| 0.65 * v + 0.35 * v * v * v);
            flight.step(&Intent::Hands(Controls { roll: x, pitch: -y, ..wish }), &Field);
            if flight.landing().is_some() {
                break;
            }
        }
        let l = flight.landing().expect("down");
        println!("{law:?} by tilting: {l:?}");
        assert!(l.grade >= 75, "{law:?} {l:?}");
    }
}
