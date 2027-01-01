//! Flying over the real country: its runways, its hills and its houses, and going there from the valley.

use guns_app::flight::{Begin, Flight, Intent};
use guns_app::help::Ring;
use guns_app::runway::Runway;
use guns_app::thumb::{SPEED_START, Thumb};
use guns_app::when::When;
use guns_app::{App, Go, Land, Page, Plain, Settings, Terrain};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::units::{FT, KT, to_deg};
use guns_core::{Controls, Device, DeviceInput, Rng, V3, v3};
use guns_flight::Handling;
use guns_app::taxi::Drive;
use guns_render::guns_world::roads::{Kind, Roads};
use guns_render::guns_world::towns::Towns;
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::{Arc, OnceLock};

const THUMB: Thumb = Thumb { touching: false, x: 0.0, y: 0.0, speed: SPEED_START, go: false, lifts: false, faster: 0.0 };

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

/// The one whose number is `heading`, near enough, at Elmendorf or at Palmer.
fn runway(land: &Terrain, heading: f64, elmendorf: bool) -> Runway {
    let field = if elmendorf { "Elmendorf" } else { "Palmer" };
    let there = |r: &&Runway| {
        let at = r.point(r.length * 0.5, 0.0);
        maps::ALASKA.runways.iter().filter(|s| s.field == field && !s.closed).any(|s| (s.point(s.length * 0.5, 0.0) - at).length() < 200.0)
    };
    let is = |r: &&Runway| off(to_deg(r.heading), heading) < 25.0;
    *land.runways().iter().filter(there).find(is).expect("a runway")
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

/// From cold, along the real taxiways behind a leader, up after him; and the way back is paving all the way.
#[test]
fn it_taxies_out_at_elmendorf() {
    let land = alaska();
    let (runway, ways) = (land.runway().unwrap(), land.ways().unwrap());
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let (towns, roads) = (Towns::read(&read("alaska.gwt")).unwrap(), Roads::read(&read("alaska.gwr")).unwrap());
    let closed = maps::ALASKA.runways.iter().find(|r| r.closed).unwrap();
    for path in [&ways.out, &ways.back, ways.other_back.as_ref().unwrap()] {
        for k in 0..(path.length() / 5.0) as u32 {
            let ([x, z], _) = path.at(f64::from(k) * 5.0);
            let on = |r: &Runway| r.place(v3(x, 0.0, z)).cross.abs() < r.width * 0.5 + 8.0;
            let line = roads.near([x, z], 9.0).iter().any(|w| roads.ways[*w].kind == Kind::Taxiway);
            let paved = on(&runway) || on(&closed.into()) || line || towns.lots.iter().any(|l| l.apron && l.covers([x, z]));
            assert!(paved, "grass at {x:.0} {z:.0}");
            assert!(land.roof(x, z, 14.0) < land.height(x, z), "a building at {x:.0} {z:.0}");
        }
    }
    let mut f = Flight::on_the_ramp(Handling::Corrected, &runway, &ways, &land, false);
    let mut lined_up = None;
    for tick in 0..900 * 120 {
        let frame = f.frame(&land);
        if matches!(frame.start.step, StartStep::Cold | StartStep::Clear | StartStep::Dark) && tick % 120 == 0 {
            f.press();
        }
        let intent = if frame.taxi.on {
            Intent::Drive(Drive { go: 0.6, help: true, ..Default::default() })
        } else if !frame.player.on_ground && frame.approach.leg == Leg::None && frame.wing.cue != V3::ZERO {
            let cue = frame.wing.cue;
            Intent::Ring(Ring { heading: cue.heading(), climb: cue.elevation(), power: 0.0, speed: 330.0 * KT })
        } else {
            let lift = frame.approach.leg == Leg::Rotate;
            let go = frame.wing.since.is_some_and(|t| t >= 15.0);
            Intent::Thumb(Thumb { go, touching: lift, y: if lift { -0.6 } else { 0.0 }, speed: 300.0 * KT, ..THUMB })
        };
        f.step(&intent, &land);
        assert!(f.crashed.is_none());
        if !f.frame(&land).taxi.on && lined_up.is_none() {
            lined_up = Some((tick / 120, runway.place(f.jet.pos)));
        }
        if f.frame(&land).wing.phase == WingPhase::Settled {
            let (when, at) = lined_up.expect("a take-off");
            println!("lined up after {when} s, {at:?}; following after {} s", tick / 120);
            return assert!(at.cross.abs() < 6.0 && at.along < 400.0);
        }
    }
    panic!("lined up {lined_up:?}, and now at {:?}", f.jet.pos);
}

/// Landed from either end, he can drive back to the ramp. From Palmer there is no way there.
#[test]
fn it_drives_back_to_the_ramp_from_either_end() {
    let land = alaska();
    for (heading, elmendorf) in [(80.0, true), (260.0, true), (0.0, false)] {
        let runway = runway(&land, heading, elmendorf);
        let mut f = Flight::from(Begin::StraightIn, Handling::Corrected, &runway, &maps::ALASKA);
        let mut ticks = 0;
        while !(f.landing().is_some() && f.jet.vel.length() < 25.0) {
            let flare = f.frame(&land).approach.flare;
            f.step(&Intent::Thumb(if flare { Thumb { touching: true, y: -1.0, ..THUMB } } else { THUMB }), &land);
            ticks += 1;
            assert!(ticks < 300 * 120 && f.crashed.is_none());
        }
        assert_eq!(f.can_drive_off(&land), elmendorf, "{heading}");
        f.drive_off(&land);
        if !elmendorf {
            assert!(f.rollout.is_some());
            continue;
        }
        for _ in 0..900 * 120 {
            f.step(&Intent::Drive(Drive { go: 0.6, help: true, ..Default::default() }), &land);
        }
        let away = f.jet.pos - v3(-36_492.0, f.jet.pos.y, -6_800.0);
        assert!(away.length() < 12.0 && f.crashed.is_none(), "{heading}: {:?}", f.jet.pos);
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

/// Whoever is thrown at the middle of the city with any stick at all nearly always comes out of it. Between the towers there is not
/// always a last moment.
#[test]
fn the_towers_are_kept_clear_of() {
    let land = alaska();
    let mut random = Rng::stream(7, "city", 0);
    let (mut saves, mut among, mut hits) = (0, 0, 0);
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
                if flight.crashed.is_some() {
                    println!("{law:?} at {:?} from {from}", flight.jet.pos);
                    hits += 1;
                    break;
                }
                flying |= flight.frame(&land).gcas.flying;
                among += u32::from(land.roof(flight.jet.pos.x, flight.jet.pos.z, 60.0) > flight.jet.pos.y - 15.0);
            }
            saves += u32::from(flying);
        }
    }
    println!("saved {saves} of 120, {among} ticks close by a roof");
    assert!(hits <= 4, "{hits}");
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
    // The usual day is the winter that the roads and the fight have.
    assert_eq!(*p.app.conditions(), When::Winter.conditions(&maps::ALASKA));
    p.app.turn_day();
    p.frames(3);
    let evening = *p.app.conditions();
    assert_eq!(evening, When::September.conditions(&maps::ALASKA));
    p.app.turn_day();
    p.frames(3);
    assert!(p.app.conditions().autumn == evening.autumn && p.app.conditions().weather != evening.weather);
    p.app.turn_day();
    p.frames(3);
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

#[test]
fn procedure_lock_tracks_the_current_route_point_wingman_or_fair() {
    use guns_core::key;
    for id in ["low", "hold", "flypast"] {
        let land = alaska();
        let mut app = App::new(Box::new(alaska()), b"begun yes\nview cockpit\nflying stick\n", false);
        assert!(app.begin_mission(id));
        let keys = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        for i in 1..121 {
            let key = match i { 2 => key::DOWN, 35 => key::T, _ => 0 };
            app.advance(1.0 + f64::from(i) / 60.0, &DeviceInput { keys: key, keys_pressed: key, ..keys });
        }
        assert!(app.padlocked(), "{id}");
        let run = app.run().unwrap();
        let at = match id {
            "low" => {
                let (_, p) = run.low().unwrap().goal();
                v3(p.x, land.height(p.x,p.z), p.z)
            }
            "hold" => app.frame().jet(guns_core::JetId(2)).unwrap().pos,
            _ => run.flypast().unwrap().fair(),
        };
        let camera = app.scene().camera;
        let error = to_deg(camera.att.forward().angle_to(at - camera.eye));
        println!("{id} error {error:.2} degrees");
        assert!(error < 4.0, "{id} {error}");
    }
}
