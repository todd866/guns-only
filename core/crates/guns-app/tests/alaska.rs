//! Flying over the real country: its runways, its hills and its houses, and going there from the valley.

use guns_app::flight::{Begin, Flight, Intent};
use guns_app::runway::Runway;
use guns_app::thumb::{SPEED_START, Thumb};
use guns_app::when::When;
use guns_app::{App, Go, Land, Page, Plain, Settings, Terrain};
use guns_core::frame::Leg;
use guns_core::units::{FT, KT, to_deg};
use guns_core::{Controls, Device, DeviceInput, Rng, V3, v3};
use guns_flight::Handling;
use guns_render::guns_world::towns::Towns;
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::{Arc, OnceLock};

const THUMB: Thumb = Thumb { touching: false, x: 0.0, y: 0.0, speed: SPEED_START, go: false };

fn alaska() -> Terrain {
    static LAND: OnceLock<(Arc<Ground>, Arc<Towns>)> = OnceLock::new();
    let (ground, towns) = LAND.get_or_init(|| {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
        (Arc::new(ground), Arc::new(Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap()))
    });
    Terrain::new(ground.clone(), Some(towns.clone()))
}

/// Degrees between two headings.
fn off(a: f64, b: f64) -> f64 {
    ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs()
}

/// The one whose number is `heading`, near enough.
fn runway(land: &Terrain, heading: f64, elmendorf: bool) -> Runway {
    let is = |r: &&Runway| off(to_deg(r.heading), heading) < 25.0 && (r.threshold.x < -20_000.0) == elmendorf;
    *land.runways().iter().filter(is).max_by(|a, b| a.length.total_cmp(&b.length)).expect("a runway")
}

/// Off each runway, away, home over the top and down, with one thumb. Ground avoidance is on guard all the way,
/// among the hills and the houses, and must find nothing to do, but for the mountains straight ahead of Palmer.
#[test]
fn every_way_home_is_clear() {
    let land = alaska();
    for (name, heading, elmendorf, left) in [("06", 80.0, true, Some(true)), ("24", 260.0, true, Some(false)), ("Palmer 34", 0.0, false, None)] {
        let runway = runway(&land, heading, elmendorf);
        for law in [Handling::Original, Handling::Corrected] {
            let mut flight = Flight::from(Begin::Runway, law, &runway, &maps::ALASKA);
            let (mut lowest, mut side) = (f64::MAX, 0.0f64);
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
                assert!(!f.gcas.flying || !elmendorf && matches!(a.leg, Leg::Away | Leg::None | Leg::Home), "{name} {law:?}: avoidance took over in {:?} at {:?}", a.leg, flight.jet.pos);
                assert!(flight.crashed.is_none(), "{name} {law:?}: {:?} in {:?}", flight.jet.pos, a.leg);
                if matches!(a.leg, Leg::Initial | Leg::Break | Leg::Downwind | Leg::Base) {
                    lowest = lowest.min(f.player.agl);
                }
                if a.leg == Leg::Downwind {
                    side = runway.place(flight.jet.pos).cross;
                }
                if tick > 60 * 120 && flight.landing().is_some() {
                    break;
                }
            }
            println!("{name} {law:?}: {:?}, never under {lowest:.0} m, downwind {side:.0} m aside", flight.landing());
            assert!(flight.landing().is_some_and(|l| l.grade >= 75) && lowest > 80.0, "{name} {law:?}");
            assert!(left.is_none_or(|left| left == (side < 0.0)), "{name}: the wrong way round");
        }
    }
}

#[test]
fn palmer_can_be_landed_at_straight_in_and_from_overhead() {
    let land = alaska();
    let runway = runway(&land, 0.0, false);
    for begin in [Begin::StraightIn, Begin::Overhead] {
        let mut flight = Flight::from(begin, Handling::Corrected, &runway, &maps::ALASKA);
        for _ in 0..300 * 120 {
            let flare = flight.frame(&land).approach.flare;
            flight.step(&Intent::Thumb(if flare { Thumb { touching: true, y: -1.0, ..THUMB } } else { THUMB }), &land);
            assert!(!flight.frame(&land).gcas.flying && flight.crashed.is_none(), "{:?}", flight.jet.pos);
            if flight.landing().is_some() {
                break;
            }
        }
        println!("{:?}", flight.landing());
        assert!(flight.landing().is_some_and(|l| l.grade >= 75));
    }
}

/// Elmendorf stands at 213 feet and its circuit is flown at 1,700.
#[test]
fn elmendorf_is_where_the_book_says() {
    let land = alaska();
    let home = land.runway().unwrap();
    assert!((home.threshold.y / FT - 213.0).abs() < 1.0 && ((home.threshold.y + home.circuit) / FT - 1_700.0).abs() < 2.0);
    let ground = land.height(home.threshold.x, home.threshold.z);
    assert!((ground - home.threshold.y).abs() < 0.3, "{ground}");
}

const TOWERS: [f64; 2] = [-39_700.0, -10_600.0];

/// Whoever is thrown at the middle of the city with any stick at all comes out of it.
#[test]
fn the_towers_are_kept_clear_of() {
    let land = alaska();
    let mut random = Rng::stream(7, "city", 0);
    let (mut saves, mut among) = (0, 0);
    for law in [Handling::Original, Handling::Corrected] {
        for _ in 0..60 {
            let from = random.unit() * std::f64::consts::TAU;
            let pos = v3(TOWERS[0], 0.0, TOWERS[1]) - V3::from_heading(from, 0.0) * 2_500.0;
            let high = land.height(pos.x, pos.z) + 90.0;
            let mut flight = Flight::begin(law, V3 { y: high, ..pos }, V3::from_heading(from, 0.0), 400.0 * KT);
            let stick = Controls { pitch: -0.25 * random.unit(), roll: 0.2 * (random.unit() - 0.5), throttle: 0.8, ..Default::default() };
            let mut flying = false;
            for _ in 0..25 * 120 {
                flight.step(&Intent::Hands(stick), &land);
                assert!(flight.crashed.is_none(), "{law:?} at {:?} from {from}", flight.jet.pos);
                flying |= flight.frame(&land).gcas.flying;
                among += u32::from(land.roof(flight.jet.pos.x, flight.jet.pos.z, 60.0) > flight.jet.pos.y - 15.0);
            }
            saves += u32::from(flying);
        }
    }
    println!("saved {saves} of 120, {among} ticks close by a roof");
    assert!(saves > 60);
}

/// And whoever holds it off flies into the tallest of them.
#[test]
fn a_tower_is_solid() {
    let land = alaska();
    let mut tallest = (0.0, [0.0; 2]);
    for i in -60..60 {
        for j in -60..60 {
            let at = [TOWERS[0] + 15.0 * f64::from(i), TOWERS[1] + 15.0 * f64::from(j)];
            let up = land.roof(at[0], at[1], 0.0) - land.height(at[0], at[1]);
            if up > tallest.0 {
                tallest = (up, at);
            }
        }
    }
    let (up, at) = tallest;
    println!("{up:.0} m at {at:?}");
    assert!(up > 50.0);
    let level = land.height(at[0], at[1]) + up * 0.8;
    let mut flight = Flight::begin(Handling::Corrected, v3(at[0], level, at[1] - 1_200.0), V3::from_heading(0.0, 0.0), 420.0 * KT);
    for _ in 0..10 * 120 {
        flight.step(&Intent::Hands(Controls { throttle: 0.8, override_limit: true, ..Default::default() }), &land);
    }
    assert!(flight.crashed.is_some());
    assert!(V3 { y: 0.0, ..flight.jet.pos - v3(at[0], 0.0, at[1]) }.length() < 1_200.0, "{:?}", flight.jet.pos);
}

struct Somebody {
    app: App,
    time: f64,
}

impl Somebody {
    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            self.app.advance(self.time, &DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() });
        }
    }
    fn choose(&mut self, go: Go) {
        self.app.fly_to(go, &DeviceInput::default());
        self.frames(3);
    }
}

#[test]
fn the_player_goes_there_and_back() {
    let mut p = Somebody { app: App::new(Box::new(Plain), b"begun yes", false), time: 5.0 };
    p.frames(5);
    assert!(p.app.bound_for().is_none());
    // The page of the other country is only a page.
    p.choose(Go::ToAlaska);
    assert!(p.app.bound_for().is_none());
    p.choose(Go::TakeOff24);
    assert_eq!(p.app.bound_for(), Some(&maps::ALASKA));
    assert_eq!(p.app.page(), Page::Flying);
    let kept = p.app.unsaved().expect("something to keep");
    assert_eq!(Settings::read(kept.as_bytes()).map(), &maps::ALASKA);
    while !p.app.veil() {
        p.frames(1);
    }
    p.app.land_arrives(Box::new(alaska()));
    p.frames(1);
    assert!(p.app.bound_for().is_none() && p.app.run().is_none());
    let jet = &p.app.frame().player;
    assert!(jet.on_ground && off(to_deg(jet.att.forward().heading()), 260.6) < 2.0, "{:?} {}", jet.pos, to_deg(jet.att.forward().heading()));

    for (go, height) in [(Go::KnikArm, 2_000.0..4_000.0), (Go::Break06, 1_600.0..1_800.0), (Go::Break24, 1_600.0..1_800.0), (Go::Palmer, 500.0..2_000.0)] {
        p.choose(go);
        let at = p.app.frame().player.pos.y / FT;
        assert!(height.contains(&at), "{go:?}: {at} feet");
        // Again means the same again.
        let was = p.app.frame().player.pos;
        p.frames(200);
        p.choose(go);
        assert!((p.app.frame().player.pos - was).length() < 30.0, "{go:?}");
    }
    let evening = *p.app.conditions();
    p.choose(Go::When);
    assert!(p.app.conditions().autumn == evening.autumn && p.app.conditions().weather != evening.weather);
    p.choose(Go::When);
    assert_eq!(*p.app.conditions(), When::August.conditions(&maps::ALASKA));
    assert_eq!(p.app.scene().light.sun, p.app.conditions().sun);

    // Next time it opens where they left it.
    let kept = p.app.unsaved().expect("something to keep");
    let again = App::new(Box::new(alaska()), kept.as_bytes(), false);
    assert_eq!(*again.conditions(), When::August.conditions(&maps::ALASKA));
    assert!(again.run().is_none() && again.frame().player.pos.x > 0.0, "on final at Palmer: {:?}", again.frame().player.pos);

    // And home for the photographs.
    p.choose(Go::Photographs);
    assert_eq!(p.app.bound_for(), Some(&maps::CANYON));
    p.app.land_arrives(Box::new(Plain));
    p.frames(1);
    assert!(p.app.run().is_some() && p.app.bound_for().is_none());
    assert_eq!(p.app.conditions().sun, guns_app::SKY.light().sun);
    let kept = p.app.unsaved().expect("something to keep");
    assert_eq!(Settings::read(kept.as_bytes()).map(), &maps::CANYON);
}

#[test]
fn land_that_will_not_load_is_not_waited_for() {
    let mut p = Somebody { app: App::new(Box::new(Plain), b"begun yes", false), time: 5.0 };
    p.choose(Go::KnikArm);
    p.app.stay();
    p.frames(30);
    assert!(p.app.bound_for().is_none() && p.app.page() == Page::Flying);
    assert_eq!(Settings::read(p.app.unsaved().unwrap().as_bytes()).map(), &maps::CANYON);
}

/// The web page has a draft of the country first, with no paving on it.
#[test]
fn a_take_off_waits_for_its_runway() {
    let whole = alaska();
    let ground = match whole.map() {
        map if *map == maps::ALASKA => {
            let read = std::fs::read(format!("{}/../../assets/world/{}", env!("CARGO_MANIFEST_DIR"), map.world)).unwrap();
            Arc::new(Ground::read(&Pack::open(&read).unwrap()).unwrap())
        }
        _ => unreachable!(),
    };
    let mut p = Somebody { app: App::new(Box::new(Terrain::new(ground, None)), b"begun yes\nover alaska-off-06", false), time: 5.0 };
    p.frames(60);
    assert!(!p.app.frame().player.on_ground);
    p.app.land_arrives(Box::new(whole));
    p.frames(1);
    assert!(p.app.frame().player.on_ground);
}
