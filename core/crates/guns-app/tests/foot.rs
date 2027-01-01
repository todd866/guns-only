//! Errands by truck and on foot, on the real ground and the real roads, done by script on every kind of controller.
//! `cargo test -p guns-app --test foot -- --nocapture` tells how each went.

use guns_app::foot::errand::{self, By, Place};
use guns_app::foot::guest::Guest;
use guns_app::foot::{Foot, Outcome, check};
use guns_app::{App, Go, Land, Terrain};
use guns_core::frame::StartStep;
use guns_core::{Device, DeviceInput, button, key};
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

fn app() -> App {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-knik\nview chase", false);
    app.set_shape((1_920, 1_080));
    app
}
fn none(device: Device) -> DeviceInput {
    DeviceInput { device: device as u32, pads: 1, ..Default::default() }
}

/// Until the flight at the end of it has begun, or for so many seconds. Returns how long it took.
fn do_it(app: &mut App, guest: &mut Guest, inside: bool, most: f64) -> f64 {
    let trace = std::env::var("TRACE").is_ok();
    app.advance(0.0, &none(guest.device));
    app.fly_to(Go::Errand, &none(guest.device));
    let mut time = 0.0;
    let mut turn = inside;
    while app.on_foot().is_some() || time == 0.0 {
        assert!(time < most, "still at it after {most} s: {:?}", app.on_foot().map(|f| (f.leg, f.drives, f.here(), f.left())));
        let mut input = match app.on_foot() {
            Some(f) => guest.input(f, &*LAND, None),
            None => none(guest.device),
        };
        if std::mem::take(&mut turn) {
            (input.pressed, input.keys_pressed) = (input.pressed | if guest.device == Device::Remote { button::PLAY_PAUSE } else { button::R3 }, key::C);
        }
        time += 1.0 / 60.0;
        app.advance(time, &input);
        if let Some(f) = app.on_foot() && trace && (time * 60.0) as i64 % 120 == 0 {
            println!("{time:5.0} leg {} {} at {:.0} {:.0}, {:.1} m/s, {:.0} m left, {:?}", f.leg, if f.drives { "drives" } else { "walks" }, f.here().x, f.here().z, if f.drives { f.truck.car.speed() } else { f.person.vel.length() }, f.left(), f.point().map(|p| p.outcome));
        }
    }
    time
}

#[test]
fn everybody_gets_to_the_jet() {
    for (device, inside) in [(Device::Pad, false), (Device::Keyboard, false), (Device::Remote, false), (Device::Touch, false), (Device::Pad, true), (Device::Keyboard, true)] {
        let mut app = app();
        let took = do_it(&mut app, &mut Guest::new(device), inside, 420.0);
        println!("{device:?}{}: {took:.0} s", if inside { " through the eyes" } else { "" });
        // In the jet, on the ramp, with nothing started.
        assert_eq!(app.frame().start.step, StartStep::Cold, "{device:?}");
        assert!(app.frame().player.on_ground);
    }
}

/// Wherever he is in it, one long press has him in the jet.
#[test]
fn any_of_it_can_be_left_out() {
    for wait in [1.0, 4.0] {
        let mut app = app();
        app.advance(0.0, &none(Device::Pad));
        app.fly_to(Go::Errand, &none(Device::Pad));
        let mut time = 0.0;
        while time < wait + 1.5 {
            time += 1.0 / 60.0;
            let mut input = none(Device::Pad);
            if time > wait {
                input.buttons = button::A;
                input.pressed = if time < wait + 1.0 / 60.0 { button::A } else { 0 };
            }
            app.advance(time, &input);
        }
        assert!(app.on_foot().is_none(), "after {wait} s");
        assert_eq!(app.frame().start.step, StartStep::Cold);
    }
}

/// The arm is down until a card is shown, for a truck and for somebody who walks.
#[test]
fn nobody_goes_through_a_gate_that_is_shut() {
    let mut errand = errand::find("to-the-jet").unwrap();
    for by in [By::Truck, By::Foot] {
        errand.legs[0].0 = by;
        // Forty metres off, on the right of the road.
        let gate = errand::all_places().iter().find(|p| p.name == "gate").unwrap();
        let p = guns_core::V3::from_heading(gate.heading_deg.to_radians(), 0.0);
        let right = if by == By::Truck { 2.6 } else { 2.0 };
        errand.from = Place { at: [gate.at[0] - 40.0 * p.x + right * p.z, gate.at[1] - 40.0 * p.z - right * p.x], heading_deg: gate.heading_deg, ..errand.from.clone() };
        let mut f = Foot::new(errand.clone(), Vec::new(), &*LAND);
        let line = |f: &Foot| f.gates[0].place(f.here())[0];
        let go = DeviceInput { triggers: [0.0, 0.35], left: [0.0, 1.0], ..none(Device::Pad) };
        let push = |f: &mut Foot, seconds: f64| {
            for _ in 0..(seconds * 60.0) as usize {
                f.read(&go, 1_920.0, None, &*LAND, 1.0 / 60.0);
                f.tick(&*LAND, None, &[]);
                f.tick(&*LAND, None, &[]);
                f.follow(1.0, 1.0 / 60.0);
            }
        };
        push(&mut f, if by == By::Truck { 12.0 } else { 40.0 });
        println!("{by:?}: stopped {:.1} m before the arm", line(&f));
        assert!(line(&f) > 0.0 && line(&f) < 12.0, "{by:?} at {:.1}", line(&f));
        f.gates[0].show();
        push(&mut f, if by == By::Truck { 7.0 } else { 14.0 });
        assert!(line(&f) < -3.0, "{by:?} at {:.1} after the card", line(&f));
    }
}

/// Buildings, fences and water stop him, whichever way he runs at them, and he is never inside one.
#[test]
fn he_walks_into_nothing() {
    let mut errand = errand::find("to-the-jet").unwrap();
    errand.legs.remove(0);
    errand.from = errand::all_places().iter().find(|p| p.name == "ramp-road").unwrap().clone();
    let mut far = 0.0;
    for turn in 0..12 {
        let mut f = Foot::new(errand.clone(), Vec::new(), &*LAND);
        let way = guns_core::units::deg(30.0 * f64::from(turn));
        let run = DeviceInput { left: [guns_core::math::sin(way) as f32, guns_core::math::cos(way) as f32], ..none(Device::Pad) };
        for _ in 0..60 * 25 {
            f.read(&run, 1_920.0, None, &*LAND, 1.0 / 60.0);
            for _ in 0..2 {
                f.tick(&*LAND, None, &[]);
                let p = f.person.pos;
                assert!(p.is_finite() && (p.y - LAND.height(p.x, p.z)).abs() < 1.0, "{p:?}");
                assert!(f.solids_near().all(|s| s.top < p.y + 0.4 || s.holds(p).is_none()), "inside something at {p:?}");
            }
        }
        far += f.person.gone;
    }
    // The truck and a fence stop a few of them at once.
    assert!(far > 12.0 * 25.0, "{far:.0} m in all");
}

/// Whoever only follows the mark gets to the ladder, from every side of the jet: its wings and its tail are in the way of most.
#[test]
fn the_mark_leads_round_the_jet() {
    use guns_core::math::{cos, sin};
    let mut errand = errand::find("to-the-jet").unwrap();
    errand.legs.remove(0);
    let jet = errand.legs[0].1.clone();
    let stands = guns_app::wheels::aircraft(guns_core::JetKind::default(), guns_core::v3(jet.at[0], 0.0, jet.at[1]), guns_core::units::deg(jet.heading_deg), guns_core::V3::ZERO, 8_900);
    assert_eq!(stands.len(), 3, "a body, its wings and its tail");
    for far in [14.0, 40.0] {
        for turn in 0..36 {
            let way = guns_core::units::deg(10.0 * f64::from(turn));
            errand.from = errand::all_places().iter().find(|p| p.name == "ramp-road").unwrap().clone();
            (errand.from.at, errand.from.heading_deg) = ([jet.at[0] + far * sin(way), jet.at[1] + far * cos(way)], 10.0 * f64::from(turn) + 180.0);
            let mut f = Foot::new(errand.clone(), Vec::new(), &*LAND);
            f.stand_among(stands.clone());
            let (mut time, from) = (0.0, f.here());
            while f.point().is_none_or(|p| p.outcome != Outcome::Arrive) {
                assert!(time < 40.0, "{far} m off at {turn}0 degrees he stays at {:?}, {:.1} m from the ladder", f.here() - from, f.left());
                let to = f.aside();
                f.read(&DeviceInput { left: [sin(to) as f32, cos(to) as f32], ..none(Device::Pad) }, 1_920.0, None, &*LAND, 1.0 / 60.0);
                f.tick(&*LAND, None, &[]);
                f.tick(&*LAND, None, &[]);
                f.follow(1.0, 1.0 / 60.0);
                time += 1.0 / 60.0;
            }
        }
    }
}

#[test]
fn in_and_out_of_the_truck() {
    use guns_render::guns_life::Shape;
    let driver = |f: &Foot| f.bodies().into_iter().filter(|b| matches!(b.shape, Shape::PickupDriver |
        Shape::RaceSleeve | Shape::RaceCuff | Shape::LeftGlove | Shape::RightGlove)).count();
    let mut f = Foot::new(errand::find("to-the-jet").unwrap(), Vec::new(), &*LAND);
    let press = |f: &mut Foot| {
        for (pressed, buttons) in [(button::A, button::A), (0, button::A), (0, 0)] {
            f.read(&DeviceInput { pressed, buttons, ..none(Device::Pad) }, 1_920.0, None, &*LAND, 1.0 / 60.0);
            f.tick(&*LAND, None, &[]);
        }
    };
    for _ in 0..3 {
        assert_eq!(driver(&f), 7);
        assert_eq!(f.point().map(|p| p.outcome), Some(Outcome::GetOut));
        press(&mut f);
        assert!(!f.drives && f.leg == 0, "a long way from the ramp, so nothing is done yet");
        assert_eq!(driver(&f), 0);
        assert_eq!(f.point().map(|p| p.outcome), Some(Outcome::GetIn));
        press(&mut f);
        assert!(f.drives);
    }
}

/// The same as `guns errands`, but for the water, which only the drawn land knows.
#[test]
fn every_errand_can_be_done() {
    for (name, wrong, long) in check::all(&*LAND, None) {
        println!("{name}: {long:.0?} m");
        assert!(wrong.is_empty(), "{name}: {wrong:#?}");
    }
}

#[test]
fn what_cannot_be_done_is_found() {
    let places = errand::places(errand::PLACES).unwrap();
    let find = |name: &str| places.iter().find(|p| p.name == name).unwrap().clone();
    let moved = |name: &str, by: [f64; 2]| { let p = find(name); Place { at: [p.at[0] + by[0], p.at[1] + by[1]], ..p } };
    let tell = |p: &Place| check::place(p, &*LAND, None).join("; ");
    assert!(tell(&moved("gate", [0.0, 3.0])).contains("from the middle"));
    assert!(tell(&Place { heading_deg: 60.0, ..find("gate") }).contains("askew"));
    assert!(tell(&moved("ramp-road", [12.0, -30.0])).contains("something stands there"));
    assert!(tell(&moved("gate-road", [0.0, -25.0])).contains("road"));
    assert!(tell(&moved("gate-road", [1.0e6, 0.0])).contains("not on the map"));
    let mut e = errand::find("to-the-jet").unwrap();
    e.legs[0].0 = By::Foot;
    // From farther out than anybody walks.
    e.from.at = [-38_326.0, -8_149.0];
    assert!(check::errand(&e, &*LAND, None, &[]).0.join("; ").contains("no way on foot"));
}

/// What a tick costs, walking among buildings and at the wheel. Read it; it depends on the machine.
#[test]
fn how_long_a_tick_takes() {
    let mut f = Foot::new(errand::find("to-the-jet").unwrap(), Vec::new(), &*LAND);
    let input = DeviceInput { left: [0.0, 1.0], ..none(Device::Pad) };
    for (what, leg) in [("driving", 0), ("walking", 1)] {
        if leg == 1 {
            let mut e = f.errand.clone();
            (e.from, e.legs) = (e.legs[0].1.clone(), vec![e.legs[1].clone()]);
            f = Foot::new(e, Vec::new(), &*LAND);
        }
        f.read(&input, 1_920.0, None, &*LAND, 1.0 / 60.0);
        let start = std::time::Instant::now();
        (0..2_400).for_each(|_| f.tick(&*LAND, None, &[]));
        let each = start.elapsed().as_secs_f64() * 1e6 / 2_400.0;
        println!("{what}: {each:.0} microseconds a tick");
        assert!(each < 2_000.0);
    }
}
