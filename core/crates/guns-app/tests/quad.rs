//! The small drone, flown round its hangar by script on every kind of controller.
//! `cargo test -p guns-app --test quad -- --nocapture` tells how each went.

use guns_app::quad::racer::{PACES, Racer};
use guns_app::quad::{Practice, Rival, guest::Guest};
use guns_app::wheels::under::Near;
use guns_app::{App, Go, Land, Terrain};
use guns_core::{Device, DeviceInput, V3, button, key, v3};
use guns_render::guns_world::{Ground, Pack, base, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

fn none(device: Device) -> DeviceInput {
    DeviceInput { device: device as u32, pads: 1, ..Default::default() }
}
fn app(device: Device, view: &str) -> App {
    let mut app = App::new(Box::new(LAND.clone()), format!("begun yes\nover alaska-knik\nview {view}").as_bytes(), false);
    app.set_shape((1_920, 1_080));
    app.advance(0.0, &none(device));
    app.fly_to(Go::Drone, &none(device));
    app
}

/// One round. Returns how long it says that took, and how often it broke.
fn round(app: &mut App, guest: &mut Guest, from: f64) -> (f64, u32) {
    let trace = std::env::var("TRACE").is_ok();
    let mut time = from;
    while !app.drone().unwrap().own.is_over() {
        let p = app.drone().unwrap();
        let here = p.room.own(p.own.quad.pos);
        assert!(time - from < 150.0, "still at it: part {} at {here:?}, broke {} times", p.own.run.next, p.own.run.mistakes);
        let input = guest.input(p);
        if trace && (time * 60.0) as i64 % 30 == 0 {
            println!("{time:5.1} part {} at {:.1} {:.1} {:.1}, {:.1} m/s, broke {}, {:?}", p.own.run.next, here.x, here.y, here.z, p.own.quad.vel.length(), p.own.run.mistakes, p.own.hands.wish);
        }
        time += 1.0 / 60.0;
        app.advance(time, &input);
    }
    let own = &app.drone().unwrap().own;
    (own.run.clock(), own.run.mistakes)
}

#[test]
fn everybody_gets_round_and_down_on_the_toolbox() {
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        let (clock, broke) = round(&mut app(device, "chase"), &mut Guest::new(device), 0.0);
        println!("{device:?}: {clock:.1} s, broke {broke}");
        assert!((8.0..70.0).contains(&clock) && broke <= 1, "{device:?} {clock} {broke}");
    }
}

/// A key that is held goes all the way down, though what is asked for is forgotten before each picture.
#[test]
fn a_key_is_as_much_as_a_whole_stick() {
    let mut app = app(Device::Keyboard, "chase");
    let ahead = |app: &App| app.drone().unwrap().own.hands.wish.ahead;
    let push = |app: &mut App, from: i32, keys: u32| {
        for i in 0..60 {
            app.advance(f64::from(from + i) / 60.0, &DeviceInput { keys, ..none(Device::Keyboard) });
        }
    };
    push(&mut app, 1, key::UP);
    assert!(ahead(&app) > 0.99, "{}", ahead(&app));
    push(&mut app, 61, 0);
    assert_eq!(ahead(&app), 0.0);
}

#[test]
fn it_waits_on_the_chest_and_goes_up_when_it_is_pushed() {
    let mut app = app(Device::Pad, "chase");
    let from = app.drone().unwrap().own.quad.pos;
    for i in 1..=120 {
        app.advance(f64::from(i) / 60.0, &none(Device::Pad));
    }
    let own = &app.drone().unwrap().own;
    assert!(own.stands && own.run.clock() == 0.0 && (own.quad.pos - from).length() < 0.02, "{own:?}");
    for i in 121..=200 {
        app.advance(f64::from(i) / 60.0, &DeviceInput { left: [0.0, 0.3], ..none(Device::Pad) });
    }
    let own = &app.drone().unwrap().own;
    assert!(!own.stands && own.quad.pos.y > from.y + 0.4 && own.run.mistakes == 0, "{own:?}");
}

#[test]
fn a_wall_costs_nothing() {
    let mut p = Practice::new(&*LAND);
    let mut guest = Guest::new(Device::Pad);
    // In through the gap, and then straight at the wall as fast as it goes.
    while p.own.run.next == 0 {
        p.read(&guest.input(&p), 1.0 / 60.0);
        (0..2).for_each(|_| p.tick(v3(0.0, 0.0, 0.0)));
    }
    let clock = p.own.run.clock();
    p.read(&DeviceInput { left: [1.0, 0.0], ..none(Device::Pad) }, 1.0 / 60.0);
    let mut ticks = 0;
    while p.own.run.mistakes == 0 {
        p.tick(v3(0.0, 0.0, 0.0));
        ticks += 1;
        assert!(ticks < 600);
    }
    // It is where it came in, in the air, and the clock is as it was.
    let here = p.room.own(p.own.quad.pos);
    assert!((p.own.run.clock() - clock).abs() < 0.02 && here.z > 11.0 && here.x.abs() < 1.5 && !p.own.stands && p.own.run.next == 1, "{here:?} {} {clock}", p.own.run.clock());
}

#[test]
fn it_is_never_inside_anything() {
    let mut p = Practice::new(&*LAND);
    let mut dice = guns_core::Rng::stream(7, "a wild hand", 0);
    let mut input = none(Device::Pad);
    let mut deepest: f64 = 0.0;
    for i in 0..60 * 240 {
        if i % 20 == 0 {
            let mut any = || dice.signed() as f32;
            (input.left, input.right) = ([any(), any()], [any(), any()]);
        }
        input.pressed = if i % 1_800 == 900 { button::LEFT } else { 0 };
        input.triggers[1] = 0.52;
        p.read(&input, 1.0 / 60.0);
        for _ in 0..2 {
            p.tick(v3(1.0, 0.0, 0.5));
            for b in &p.room.blocks {
                deepest = deepest.max(b.touch(p.own.quad.pos, 0.0).map_or(0.0, |(_, d)| d));
            }
        }
        p.take_events();
    }
    println!("broke {} times, {deepest:.3} m into something at most", p.own.run.mistakes);
    assert!(deepest < 0.03 && p.own.run.mistakes > 3);
}

#[test]
fn nothing_else_stands_there() {
    let p = Practice::new(&*LAND);
    let mut near = Near::default();
    near.look(p.room.at, &*LAND);
    let most = near.solids.iter().map(|s| (v3(s.at[0], 0.0, s.at[1]) - p.room.at).flat().length() - s.half[0].max(s.half[1])).fold(f64::MAX, f64::min);
    let jets = base::PARKED.iter().map(|j| (v3(j.at[0], 0.0, j.at[1]) - p.room.at).flat().length()).fold(f64::MAX, f64::min);
    assert!(most > 35.0 && jets > 45.0, "{most} {jets}");
    // And the ramp under it is flat.
    for (x, z) in [(-20.0, -20.0), (20.0, -20.0), (-20.0, 24.0), (20.0, 24.0)] {
        let q = p.room.out(v3(x, 0.0, z));
        assert!((LAND.height(q.x, q.z) - p.room.at.y).abs() < 0.05);
    }
}

#[test]
fn how_long_a_tick_takes() {
    let mut p = Practice::new(&*LAND);
    let input = DeviceInput { keys: key::UP, ..none(Device::Keyboard) };
    p.read(&input, 1.0 / 60.0);
    let from = std::time::Instant::now();
    (0..12_000).for_each(|_| p.tick(v3(0.0, 0.0, 0.0)));
    let took = from.elapsed().as_secs_f64() / 12_000.0;
    println!("{:.1} us a tick", took * 1e6);
    assert!(took < 60e-6);
}

#[test]
fn the_blue_one_gets_round_by_itself_in_the_time_it_is_said_to_take() {
    let room = Practice::new(&*LAND).room;
    for (pace, takes) in PACES {
        for air in [V3::ZERO, v3(3.0, 0.0, -2.0)] {
            let mut rival = Rival::new(&room, Racer::new(pace));
            let mut ticks = 0;
            while !rival.own.is_over() {
                rival.tick(&room, air);
                ticks += 1;
                let own = &rival.own;
                assert!(ticks < 120 * 60, "pace {pace}: part {} at {:?}", own.run.next, room.own(own.quad.pos));
            }
            println!("pace {pace}: {:.2} s, broke {}", rival.own.run.clock(), rival.own.run.mistakes);
            assert!((rival.own.run.clock() - takes).abs() < 0.8 && rival.own.run.mistakes == 0, "pace {pace} {}", rival.own.run.clock());
        }
    }
}

#[test]
fn it_goes_back_when_he_does_and_the_best_time_is_kept() {
    let mut app = app(Device::Pad, "chase");
    let (first, _) = round(&mut app, &mut Guest::new(Device::Pad), 0.0);
    app.advance(500.0, &none(Device::Pad));
    app.advance(500.1, &none(Device::Pad));
    let kept = app.unsaved().expect("something to keep");
    assert!(kept.contains(&format!("quickest alaska-drone {first:.2}")), "{kept}");
    let mut p = Practice::new(&*LAND).with_best(Some(first));
    let mut guest = Guest::new(Device::Pad);
    while p.own.run.next == 0 {
        p.read(&guest.input(&p), 1.0 / 60.0);
        (0..2).for_each(|_| p.tick(V3::ZERO));
    }
    let there = p.rival.own.quad.pos;
    p.read(&DeviceInput { left: [1.0, 0.0], ..none(Device::Pad) }, 1.0 / 60.0);
    while p.own.run.mistakes == 0 {
        p.tick(V3::ZERO);
    }
    assert!((p.rival.own.quad.pos - there).length() < 0.3 && (p.rival.own.run.clock() - p.own.run.clock()).abs() < 0.1);
}
