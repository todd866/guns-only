//! From cold on the ramp to the air: starting, driving, queueing, and clearing the runway for whoever is next.

use guns_app::Land;
use guns_app::help::Ring;
use guns_app::flight::{Flight, Intent, PLAYER};
use guns_app::runway::Runway;
use guns_app::taxi::{Drive, Path, Ways};
use guns_app::thumb::Thumb;
use guns_app::wing::{Body, Friend, Order, Roll, Wing};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{EventKind, JetId, V3, v3};
use guns_flight::Handling;
use std::sync::Arc;

struct Field;
const HIGH: f64 = 120.0;
fn runway() -> Runway {
    Runway { threshold: v3(0.0, HIGH, 0.0), heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.2 }
}
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        HIGH
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        HIGH
    }
    fn runway(&self) -> Option<Runway> {
        Some(runway())
    }
    fn ways(&self) -> Option<Ways> {
        thread_local!(static WAYS: Ways = Ways {
            out: Arc::new(Path::new(&[[215.0, 720.0], [120.0, 720.0], [120.0, 12.0], [0.0, 12.0], [0.0, 90.0]], 0.0)),
            back: Arc::new(Path::new(&[[0.0, 100.0], [0.0, 2_788.0], [120.0, 2_788.0], [120.0, 720.0], [215.0, 720.0]], 2_688.0)),
            other_back: None,
        });
        Some(WAYS.with(Clone::clone))
    }
}
const OUT: Drive = Drive { go: 0.6, brake: 0.0, steer: 0.0, help: true };

fn alone(help_line: bool) -> Flight {
    let mut f = Flight::on_the_ramp(Handling::Corrected, &runway(), &Field.ways().unwrap(), &Field, false);
    f.startup = None;
    if help_line {
        f.wing = Wing::default();
    }
    f
}
fn step(f: &mut Flight, drive: Drive) {
    f.step(&Intent::Drive(drive), &Field);
}

#[test]
fn it_is_heavy_and_late_and_a_stamp_puts_the_nose_down() {
    let mut f = alone(true);
    let speed = |f: &Flight| f.jet.vel.length();
    (0..60).for_each(|_| step(&mut f, Drive { go: 1.0, ..OUT }));
    assert!(speed(&f) < 0.3, "{} after half a second", speed(&f));
    (0..8 * 120).for_each(|_| step(&mut f, Drive { go: 1.0, ..OUT }));
    let rolling = speed(&f);
    assert!(rolling > 3.0, "{rolling}");
    // Off the power it rolls on.
    (0..120).for_each(|_| step(&mut f, Drive { go: 0.0, ..OUT }));
    assert!(speed(&f) > 0.6 * rolling);
    let again = || {
        let mut f = alone(true);
        (0..8 * 120).for_each(|_| step(&mut f, Drive { go: 1.0, ..OUT }));
        f
    };
    let run = |brake: f64| {
        let mut f = again();
        (0..4 * 120).for_each(|_| step(&mut f, Drive { go: 0.0, brake, ..OUT }));
        to_deg(f.frame(&Field).taxi.hardest)
    };
    let (gentle, stamp) = (run(0.25), run(1.0));
    println!("nose down {gentle:.1} degrees for a gentle foot, {stamp:.1} for a stamp");
    assert!(gentle < 1.2 && stamp > 2.5);
}

/// Without help the engines push as they idle, and it has to be held with the brakes.
#[test]
fn idling_is_enough_to_roll_and_has_to_be_braked() {
    let mut f = alone(true);
    let speed = |f: &Flight| f.jet.vel.length() / KT;
    let feet = |brake: f64| Drive { brake, ..Default::default() };
    (0..5 * 120).for_each(|_| step(&mut f, feet(0.0)));
    assert_eq!(speed(&f), 0.0, "nobody has let the parking brake off");
    (0..60).for_each(|_| step(&mut f, feet(1.0)));
    (0..15 * 120).for_each(|_| step(&mut f, feet(0.0)));
    let rolling = speed(&f);
    assert!((4.0..12.0).contains(&rolling), "{rolling} knots after fifteen seconds");
    (0..4 * 120).for_each(|_| step(&mut f, feet(0.6)));
    assert_eq!(speed(&f), 0.0);
    (0..5 * 120).for_each(|_| step(&mut f, feet(0.0)));
    assert!(speed(&f) > 1.0, "and off it goes again");

    // With help it stands still until it is asked to go.
    let mut f = alone(true);
    (0..10 * 120).for_each(|_| step(&mut f, Drive { help: true, ..Default::default() }));
    assert_eq!(speed(&f), 0.0);
}

#[test]
fn hands_off_the_steering_it_keeps_to_the_line_and_comes_out_on_the_runway() {
    let mut f = alone(true);
    let mut worst = 0.0f64;
    let mut ticks = 0;
    while f.taxi.is_some() {
        step(&mut f, OUT);
        worst = worst.max(f.frame(&Field).taxi.off_line.abs());
        ticks += 1;
        assert!(ticks < 400 * 120, "{:?}", f.frame(&Field).taxi);
    }
    println!("out in {:.0} s, never more than {worst:.1} m off the line", ticks as f64 / 120.0);
    assert!(worst < 2.5);
    f.step(&Intent::Thumb(Thumb::default()), &Field);
    let at = runway().place(f.jet.pos);
    assert!(
        f.leg() == Leg::LineUp && at.cross.abs() < 1.5 && runway().off_heading(f.jet.att.forward().heading()).abs() < deg(6.0),
        "{at:?}"
    );
}

#[test]
fn whoever_goes_off_the_edge_is_pulled_back_on() {
    let mut f = alone(true);
    for _ in 0..60 * 120 {
        step(&mut f, Drive { steer: 1.0, ..OUT });
        if f.frame(&Field).taxi.pulled_out > 0 {
            break;
        }
    }
    let t = f.frame(&Field).taxi;
    assert!(t.pulled_out == 1 && t.off_line.abs() < 0.5 && !t.on_grass, "{t:?}");
}

/// Ten in a line, moved off, stopped and moved off again. Nobody touches the one ahead, and somebody who
/// drives at them with both feet on the wrong pedal does not either.
#[test]
fn a_queue_moves_and_stops_and_nobody_runs_into_anybody() {
    for foot in [0.6, 1.0] {
        let mut f = alone(true);
        let way = f.taxi.as_ref().unwrap().path.clone();
        f.wing = Wing::of(
            (0..10u32)
                .map(|i| {
                    Friend::new(
                        JetId(10 + i),
                        Body::Roll(Roll::new(way.clone(), 60.0 + 45.0 * i as f64, 0.0, &Field)),
                        vec![Order::Taxi],
                    )
                })
                .collect(),
        );
        let mut nearest = f64::MAX;
        let mut nod = 0.0f64;
        for tick in 0..300 * 120 {
            f.wing.hold = (60 * 120..80 * 120).contains(&tick);
            step(&mut f, Drive { go: foot, help: foot < 0.9, ..OUT });
            let frame = f.frame(&Field);
            let me = f.taxi.as_ref().map_or(way.length(), |t| t.along);
            let mut places: Vec<f64> = f.wing.rolling().iter().map(|r| r.1).chain([me]).collect();
            places.sort_by(f64::total_cmp);
            nearest = nearest.min(places.windows(2).map(|p| p[1] - p[0]).fold(f64::MAX, f64::min));
            if f.wing.hold {
                nod = nod.max(frame.others.iter().map(|o| -o.att.forward().elevation()).fold(0.0, f64::max));
            }
            if tick == 79 * 120 {
                assert!(frame.others.iter().all(|o| o.vel.length() < 0.1), "they were told to stand still");
            }
        }
        println!("foot {foot}: never nearer than {nearest:.0} m between middles, noses down {:.1} degrees", to_deg(nod));
        // An F-22 is 19 m long.
        assert!(nearest > 25.0 && nod > deg(0.4), "{nearest} {nod}");
    }
}

#[test]
fn a_failed_start_stays_parked_and_burns_no_fuel_while_dark() {
    let mut flight = Flight::on_the_ramp(Handling::Corrected, &runway(), &Field.ways().unwrap(), &Field, true);
    flight.fill(9000.);
    let mut dark = false;
    for tick in 0..60 * 120 {
        let before = flight.jet.fuel.unwrap();
        let step = flight.frame(&Field).start.step;
        if matches!(step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && tick % 120 == 119 {
            flight.press();
        }
        flight.step(&Intent::Drive(OUT), &Field);
        let now = flight.frame(&Field).start.step;
        if now == StartStep::Running {
            assert!(dark && flight.jet.fuel.unwrap() < before);
            return;
        }
        dark |= now == StartStep::Dark;
        assert_eq!(flight.jet.vel, V3::ZERO);
        assert_eq!(flight.jet.thrust, 0.);
        if now == StartStep::Turning {
            assert!(flight.jet.fuel.unwrap() < before);
        } else {
            assert_eq!(flight.jet.fuel, Some(before));
        }
    }
    panic!("the restart never reached idle");
}

/// The whole of it, as somebody new would do it: the sign, the start that fails, out behind the leader,
/// fifteen seconds after him, and up to follow.
#[test]
fn from_cold_to_following_him_into_the_sky() {
    let mut f = Flight::on_the_ramp(Handling::Corrected, &runway(), &Field.ways().unwrap(), &Field, true);
    let mut at = std::collections::BTreeMap::new();
    let mut presses = 0;
    for tick in 0..500 * 120 {
        let now = tick as f64 / 120.0;
        let frame = f.frame(&Field);
        if matches!(frame.start.step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && tick % 120 == 0 {
            f.press();
            presses += 1;
        }
        let intent = if frame.taxi.on {
            Intent::Drive(OUT)
        } else if !frame.player.on_ground && frame.approach.leg == Leg::None && frame.wing.cue != V3::ZERO {
            // Up, and with the wheels in: at the circle, which is all there is to it.
            let cue = frame.wing.cue;
            Intent::Ring(Ring { heading: cue.heading(), climb: cue.elevation(), power: 0.0, speed: 330.0 * KT })
        } else {
            let go = frame.wing.since.is_some_and(|t| t >= 15.0);
            let lift = frame.approach.leg == Leg::Rotate;
            Intent::Thumb(Thumb { go, touching: lift, y: if lift { -0.6 } else { 0.0 }, speed: 300.0 * KT, ..Default::default() })
        };
        f.step(&intent, &Field);
        let frame = f.frame(&Field);
        let mut note = |what: &'static str, is: bool| {
            if is {
                at.entry(what).or_insert(now);
            }
        };
        note("1 running", frame.start.step == StartStep::Running);
        note("2 on the runway", !frame.taxi.on && frame.approach.leg == Leg::LineUp);
        note("3 he goes", frame.wing.since.is_some());
        note("4 rolling", frame.approach.leg == Leg::Roll);
        note("5 off the ground", !frame.player.on_ground);
        note("6 following", frame.wing.phase == WingPhase::Settled);
        assert!(frame.player.alive, "{now}: {at:?}");
        if at.contains_key("6 following") {
            break;
        }
    }
    println!("{presses} presses; {at:.0?}");
    assert!(at.contains_key("6 following") && at.contains_key("4 rolling"), "{at:?} {:?}", f.frame(&Field).wing);
    assert!(at["4 rolling"] - at["3 he goes"] >= 14.9, "{at:?} {:?}", f.frame(&Field).wing);
}

/// Landed friends drive on to the end and away, so that whoever lands behind them has the runway to himself.
#[test]
fn those_who_have_landed_clear_the_runway_in_turn() {
    let mut f = Flight::on_initial(Handling::Corrected, &runway());
    let behind = |by: f64| {
        let mut g = Flight::on_initial(Handling::Corrected, &runway());
        g.jet.pos -= g.jet.vel.unit() * by;
        Body::Flight(Box::new(g))
    };
    f.wing =
        Wing::of((0..3u32).map(|i| Friend::new(JetId(10 + i), behind(800.0 * (i + 1) as f64), vec![Order::Overhead])).collect());
    let mut landed = 0;
    let mut nearest = f64::MAX;
    // Each comes in with room behind the one before, whose air has sunk and parted by then: nobody is thrown about.
    let mut down: Vec<(u32, f64)> = Vec::new();
    let mut thrown = 0.0f64;
    for tick in 0..620 * 120 {
        for w in &f.wing.friends {
            if let Body::Flight(g) = &w.body {
                if g.rollout.is_some() && !down.iter().any(|d| d.0 == w.id.0) {
                    // How far the one before him had got when he touched.
                    down.push((w.id.0, f64::from(tick) / 120.0));
                }
                if g.leg() == Leg::Final && g.rollout.is_none() {
                    thrown = thrown.max(g.jet.outside.moment.x.abs());
                }
            }
        }
        // The player lands first and drives off by the same line.
        let intent = if f.taxi.is_some() {
            Intent::Drive(OUT)
        } else {
            Intent::Thumb(Thumb { touching: f.flaring(), y: if f.flaring() { -1.0 } else { 0.0 }, ..Default::default() })
        };
        f.step(&intent, &Field);
        if f.taxi.is_none() && f.landing().is_some() && f.jet.vel.length() < 25.0 {
            f.drive_off(&Field);
        }
        let frame = f.frame(&Field);
        assert!(frame.player.alive, "{tick}");
        landed += frame.events.iter().filter(|e| e.kind == EventKind::Touchdown).count();
        let all: Vec<_> = std::iter::once(&frame.player).chain(&frame.others).filter(|j| j.on_ground).map(|j| j.pos).collect();
        for i in 0..all.len() {
            for j in 0..i {
                nearest = nearest.min((all[i] - all[j]).length());
            }
        }
    }
    let off = f.wing.friends.iter().filter(|w| matches!(&w.body, Body::Roll(r) if r.along > 2_800.0)).count();
    println!("{landed} landing by the player, {off} friends off the runway, never nearer than {nearest:.0} m on the ground");
    let gaps: Vec<f64> = down.windows(2).map(|d| d[1].1 - d[0].1).collect();
    println!("touched down {down:?}, {gaps:.0?} s apart, thrown about by {:.0} kNm at most", thrown / 1e3);
    // Six thousand feet at 150 knots is 24 seconds.
    assert!(gaps.len() == 2 && gaps.iter().all(|g| *g > 18.0) && thrown < 12_000.0, "{gaps:?} {thrown}");
    assert!(landed == 1 && off == 3 && nearest > 25.0, "{off} {nearest}");
    assert_ne!(f.wing.friends[0].id, PLAYER);
}
