//! End-to-end verification of the Seward Highway corridor, changing coastal weather & light,
//! lookouts, towns, fuel stops, finds, discovery map, own-music radio, Turnagain Arm wildlife,
//! Free Drive save/restore, cosmetic-only wear, one-press road recovery, 2-player split screen,
//! vehicle handling smoothness, and 1/120 s simulation tick cost.

use guns_app::wheels::explore::{FINDS, FUEL_STOPS, LOOKOUTS, MapView, TOWNS};
use guns_app::wheels::guest::{Guest, by_road};
use guns_app::wheels::highway;
use guns_app::wheels::save::DriveSave;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go, Land, Terrain};
use guns_core::math::{sq, wrap_pi};
use guns_core::units::to_deg;
use guns_core::{DT, Device, DeviceInput, Held, V3, button};
use guns_flight::car::makes::{PICKUP, RALLY, TOURER};
use guns_flight::car::{Car, Footing, Pedals};
use guns_render::guns_life::{Country, Cover, Life};
use guns_render::guns_world::{Ground, Pack, maps, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

struct AlaskaCountry(&'static Ground);

impl Country for AlaskaCountry {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.0.height(east, north)
    }
    fn cover(&self, east: f64, north: f64) -> Cover {
        let h = self.0.height(east, north);
        if h <= 0.3 {
            Cover { water: 1.0, ..Default::default() }
        } else if h < 20.0 {
            Cover { forest: 0.20, ..Default::default() }
        } else {
            Cover { forest: 0.10, ..Default::default() }
        }
    }
}

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

/// Drive the Seward Highway out of South Anchorage along Turnagain Arm past Potter Marsh and McHugh Creek
/// to Beluga Point: smooth pavement, zero traps, fog-of-war map fills in, fuel burns gently, no fail state.
#[test]
fn seward_highway_drive_to_beluga_point_is_smooth_and_fills_map() {
    let roads = &LAND.built().unwrap().roads;
    let places = by_road(roads, highway::DEPARTURE, LOOKOUTS[1].at);
    assert!(places.len() > 800, "expected full highway path, got {} points", places.len());
    let start_h = guns_core::math::atan2(places[2][0] - places[0][0], places[2][1] - places[0][1]);
    let mut w = Wheels::free_drive(&*LAND, None);
    w.which = Which::Tourer;
    w.stand(places[0], start_h, &*LAND);
    let cells_before = w.explore.map.explored_count();

    let mut guest = Guest::new(Device::Pad, places, 22.0);
    let (mut jolts, mut was_vy, mut time) = (0usize, 0.0, 0.0);
    while !(guest.is_there() && w.car.vel.length() < 1.0) && time < 900.0 {
        let input = guest.input(&w);
        w.read(&input, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
        time += 1.0 / 60.0;
        let dv_y = (w.car.vel.y - was_vy) * 60.0;
        if dv_y.abs() > 16.0 {
            jolts += 1;
        }
        was_vy = w.car.vel.y;
    }
    assert!(guest.is_there(), "reached Beluga Point along Seward Highway");
    let saved=DriveSave::read(w.snapshot().write().as_bytes());
    assert_eq!(saved.stamps & 7,7,"the Rabbit Creek flags follow the through lanes");
    assert_eq!(Wheels::free_drive(&*LAND,Some(&saved)).snapshot().stamps,saved.stamps);
    assert!(jolts < 4, "smooth coastal highway drive had {jolts} jolts");
    let cells_after = w.explore.map.explored_count();
    assert!(cells_after > cells_before + 10, "map filled in: {cells_before} -> {cells_after}");
    assert!(w.explore.fuel < 0.96 && w.explore.fuel > 0.70, "fuel consumed realistically: {:.3}", w.explore.fuel);
}

/// Turnagain Tourer handling: brisk acceleration, crisp braking, calm highway cornering, hands-off self-straightening,
/// gravel composure, and bit-for-bit determinism.
#[test]
fn turnagain_tourer_handling_is_composed_and_deterministic() {
    let flat = |_: f64, _: f64| Footing::paved(0.0, V3::UP);
    let gravel = |_: f64, _: f64| Footing { grip: 0.68, soft: 0.03, rough: 0.010, ..Footing::paved(0.0, V3::UP) };

    let run_once = || {
        let mut car = Car::new(&TOURER, [0.0; 2], 0.0, 0.0);
        let mut t60 = None;
        for i in 0..120 * 15 {
            car.step(&Pedals { go: 1.0, ..Default::default() }, &flat);
            if t60.is_none() && car.speed() >= 26.8224 {
                t60 = Some(f64::from(i) * DT);
            }
        }
        let t60 = t60.expect("reaches 60 mph");
        assert!((4.5..8.5).contains(&t60), "0-60 mph in {t60:.2} s");
        // Smooth highway lane-change / sweeper stability on asphalt and gravel.
        car.vel = V3::FORWARD * 26.0;
        for _ in 0..120 * 2 {
            car.step(&Pedals { go: 0.4, steer: 0.45, ..Default::default() }, &flat);
        }
        let lean = to_deg(car.att.heading_pitch_bank().2).abs();
        assert!(lean < 12.0, "composed cornering lean {lean:.1} deg");
        // Hands off straightens cleanly on gravel too.
        car.vel = car.att.forward() * 20.0 + car.att.right() * 6.0;
        for _ in 0..120 * 2 {
            car.step(&Pedals { go: 0.15, steer: 0.0, ..Default::default() }, &gravel);
        }
        let slip = to_deg(wrap_pi(car.att.forward().heading() - car.vel.heading())).abs();
        assert!(slip < 5.0, "self-straightens on gravel: slip {slip:.1} deg");
        car
    };
    assert_eq!(run_once(), run_once(), "exact deterministic 1/120 s car physics");
    // Confirm pickup & rally untouched.
    assert!(PICKUP.top_speed > 40.0 && RALLY.top_speed > 50.0);
}

/// Weather and light evolve deterministically; lookouts, towns, fuel stops (refuel + wash + no fail), finds,
/// own-music radio, and Turnagain Arm wildlife all work together.
#[test]
fn weather_lookouts_fuel_finds_radio_and_wildlife_work() {
    let mut w = Wheels::free_drive(&*LAND, None);
    let c0 = w.conditions(&*LAND).expect("northern Alaska conditions");
    let h0 = w.sky.hour;
    // Advance 240 simulated seconds (28,800 ticks): sun moves and weather shifts cleanly.
    for _ in 0..120 * 240 {
        w.sky.step(DT);
        w.radio.step(DT);
    }
    let c1 = w.conditions(&*LAND).expect("updated conditions");
    assert!(w.sky.hour > h0 + 0.35 && (c1.sun - c0.sun).length() > 0.02, "sun moved smoothly");
    // Cycle to coastal mist and verify visibility drops and headlamps rise.
    w.sky.phase = 2.4;
    let c_mist = w.conditions(&*LAND).expect("coastal mist");
    assert!(c_mist.mist > 0.0001 && c_mist.weather.visibility < c0.weather.visibility);
    assert!(w.sky.lamps(&maps::ALASKA) > 0.3, "headlamps turn on in coastal mist");

    // Radio cycles cleanly through music + live weather + off.
    let mp = highway::milepost(LOOKOUTS[1].at);
    assert!(w.radio.line(&w.sky, &mp).unwrap().contains("91.7 FM"));
    w.radio.turn();
    assert!(w.radio.line(&w.sky, &mp).unwrap().contains("98.3 FM"));
    w.radio.turn();
    assert!(w.radio.line(&w.sky, &mp).unwrap().contains("103.5 FM"));
    w.radio.turn();
    assert!(w.radio.line(&w.sky, &mp).unwrap().contains("1620 AM"));
    w.radio.turn();
    assert!(!w.radio.is_on());

    // Lookouts, towns, finds, and fuel stops all sit well inside the fine map and discover cleanly.
    for lo in &LOOKOUTS {
        assert!(lo.at[0].abs() < highway::FINE_MARGIN && lo.at[1].abs() < highway::FINE_MARGIN);
    }
    for town in &TOWNS {
        w.explore.tick(town.at, 15.0, 0.3, 25.0, None, DT);
    }
    assert_eq!(w.explore.found_towns(), TOWNS.len() as u32);
    for find in &FINDS {
        w.explore.tick(find.at, 10.0, 0.2, 20.0, None, DT);
    }
    assert_eq!(w.explore.found_finds(), FINDS.len() as u32);
    // Reserve fuel never fails or strands the car; fuel stop tops up and washes cosmetic wear.
    w.explore.fuel = 0.01;
    w.wear = 0.75;
    assert!(w.explore.on_reserve());
    let station=FUEL_STOPS[2];
    w.explore.tick(station.point(1.,0.),0.,0.,0.,None,DT);
    assert!(!w.explore.refuelling && w.explore.fuel==0.01);
    w.stand(station.point(13.,0.), guns_core::units::deg(station.heading_deg), &*LAND);
    for _ in 0..120 * 4 {
        w.go(&Pedals::default(), &*LAND, None, &[]);
    }
    assert!(w.explore.fuel > 0.99 && w.wear < 0.05, "refuelled {:.2} and washed {:.2}", w.explore.fuel, w.wear);

    // Turnagain Arm wildlife populates along the corridor (Dall sheep / moose / bear / eagles).
    let country = Arc::new(AlaskaCountry(LAND.ground().unwrap()));
    let mut life = Life::new(7, country, V3::ZERO);
    let mut animals = 0usize;
    for spot in [LOOKOUTS[0].at, LOOKOUTS[2].at, LOOKOUTS[4].at] {
        life.people_round(guns_core::v3(spot[0], 20.0, spot[1]));
        animals += life.herds().count() + life.flocks().count();
    }
    assert!(animals > 5, "Turnagain Arm corridor has lively wildlife ({animals} groups)");
}

/// Free Drive: pick vehicles in place, cosmetic-only wear, one-press road recovery facing the right way,
/// place & vehicle ALWAYS saved across sessions, and 2-player split screen join & drive!
#[test]
fn free_drive_save_recovery_cosmetic_wear_and_split_screen() {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    let pad1 = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &pad1);
    app.fly_to(Go::Drive, &pad1);
    assert_eq!(app.panes(), 1);

    // Pick a different vehicle in place (press Y on pad): Truck -> Tourer, without teleporting away.
    let before_pos = app.driving().unwrap().car.pos;
    app.advance(0.05, &DeviceInput { buttons: button::Y, pressed: button::Y, ..pad1 });
    assert_eq!(app.driving().unwrap().which, Which::Tourer);
    assert!((app.driving().unwrap().car.pos - before_pos).flat().length() < 1.0, "switched vehicle in place");

    // Drive forward 5 seconds along the Seward Highway.
    for k in 1..=300 {
        app.advance(0.05 + f64::from(k) / 60.0, &DeviceInput { triggers: [0.0, 0.8], ..pad1 });
    }
    let driven_pos = app.driving().unwrap().car.pos;
    assert!((driven_pos - before_pos).flat().length() > 35.0, "drove south on Seward Highway ({:.1} m)", (driven_pos - before_pos).flat().length());

    // Toggle map view cleanly via D-pad Up.
    assert_eq!(app.driving().unwrap().explore.map_view, MapView::Mini);
    app.advance(5.10, &DeviceInput { buttons: button::UP, pressed: button::UP, ..pad1 });
    assert_eq!(app.driving().unwrap().explore.map_view, MapView::Full);
    app.advance(5.15, &DeviceInput { buttons: button::UP, pressed: button::UP, ..pad1 });
    assert_eq!(app.driving().unwrap().explore.map_view, MapView::Off);

    // Pause forces save of exact place, vehicle, discoveries, and map; reload in a fresh App and verify!
    let final_pos = app.driving().unwrap().car.pos;
    app.pause();
    let saved_text = app.unsaved().expect("Free Drive saved place and vehicle");
    let parsed = DriveSave::read(saved_text.as_bytes());
    assert!(parsed.has_saved && parsed.which == Which::Tourer);
    assert!(sq(parsed.at[0] - final_pos.x) + sq(parsed.at[1] - final_pos.z) < 0.1);

    let mut reloaded = App::new(Box::new(LAND.clone()), saved_text.as_bytes(), false);
    reloaded.advance(0.0, &pad1);
    reloaded.fly_to(Go::Drive, &pad1);
    let w2 = reloaded.driving().unwrap();
    assert_eq!(w2.which, Which::Tourer);
    assert!((w2.car.pos - final_pos).flat().length() < 0.25, "restored exact spot and vehicle");
    assert_eq!(w2.explore.map, parsed.map);

    // One-press road recovery from off-road facing sideways puts the car upright in the right-hand lane facing the road.
    let mut rec = Wheels::free_drive(&*LAND, None);
    rec.stand([-29_120.0, -33_815.0], 1.7, &*LAND);
    rec.wear = 0.5; // Cosmetic wear must not block or degrade anything.
    rec.read(&DeviceInput { device: Device::Pad as u32, buttons: button::LB, pressed: button::LB, ..Default::default() }, &*LAND);
    let spot = LAND.built().unwrap().roads.nearest_drivable([rec.car.pos.x, rec.car.pos.z], 1.7, 200.0).unwrap();
    assert!(spot.distance < 3.5, "snapped cleanly onto Seward Highway lane (dist {:.2} m)", spot.distance);
    assert!(wrap_pi(rec.car.att.forward().heading() - spot.heading).abs() < 0.08, "facing the right way");
    assert_eq!(rec.wear, 0.5, "cosmetic wear preserved until washed");

    // Second player joins in split screen via advance_all and drives independently!
    let mut coop = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    let h1 = Held { id: 1, model: 1, input: pad1 };
    let h2 = Held { id: 2, model: 2, input: DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() } };
    coop.advance_all(0.0, &[h1]);
    coop.fly_to(Go::Drive, &pad1);
    assert_eq!(coop.panes(), 1);
    coop.advance_all(0.05, &[h1, h2]);
    assert_eq!(coop.panes(), 2, "second player joined in split screen");
    let p2_start = coop.driving().unwrap().companion().unwrap().car.pos;
    // Both players accelerate; Player 2 switches vehicle independently.
    let h1_go = Held { id: 1, model: 1, input: DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 0.7], ..Default::default() } };
    let h2_go = Held { id: 2, model: 2, input: DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 0.85], ..Default::default() } };
    for k in 1..=120 {
        let mut b2 = h2_go;
        if k == 1 {
            b2.input.buttons |= button::Y;
            b2.input.pressed |= button::Y;
        }
        coop.advance_all(0.05 + f64::from(k) / 60.0, &[h1_go, b2]);
    }
    let w = coop.driving().unwrap();
    let p2 = w.companion().unwrap();
    assert!((p2.car.pos - p2_start).flat().length() > 12.0, "Player 2 drove independently");
    assert_eq!(p2.which, Which::Rally, "Player 2 switched vehicle independently (Tourer -> Rally)");
    assert!(w.bodies_for(0).len() > 10 && w.bodies_for(1).len() > 10);
}

/// Simulation tick budget check: 1/120 s Free Drive tick (solo and 2-player split screen) stays well under 1 ms.
#[test]
fn free_drive_simulation_tick_is_fast() {
    let mut solo = Wheels::free_drive(&*LAND, None);
    let ped = Pedals { go: 0.65, steer: 0.05, ..Default::default() };
    // Warm up Near cache.
    solo.go(&ped, &*LAND, None, &[]);
    let start = std::time::Instant::now();
    for _ in 0..1_200 {
        solo.go(&ped, &*LAND, None, &[]);
    }
    let solo_us = start.elapsed().as_secs_f64() * 1e6 / 1_200.0;

    solo.add_second_player(&*LAND);
    solo.go(&ped, &*LAND, None, &[]);
    let start2 = std::time::Instant::now();
    for _ in 0..1_200 {
        solo.go(&ped, &*LAND, None, &[]);
    }
    let coop_us = start2.elapsed().as_secs_f64() * 1e6 / 1_200.0;
    println!("Free Drive 1/120 s tick: solo {solo_us:.1} us, 2-player split screen {coop_us:.1} us");
    assert!(solo_us < 500.0 && coop_us < 1_000.0, "tick too slow: solo {solo_us:.1} us, coop {coop_us:.1} us");
}

#[test]
fn every_supply_run_survives_a_reload_and_ends_on_foot_at_a_real_kiosk() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    let exit = DeviceInput { device: Device::Pad as u32, pads: 1, pressed: button::A, ..Default::default() };
    for (i, pump) in FUEL_STOPS.iter().enumerate() {
        let h = guns_core::units::deg(pump.heading_deg);
        w.stand(pump.at, h, &*LAND);
        for _ in 0..360 { w.tick(&*LAND, None, &[]); }
        assert!(!w.explore.manifest.loaded(), "waiting on the road must not start a delivery");
        let [x, z] = guns_app::wheels::supplies::island(i);
        let (s, c) = guns_core::math::sin_cos(h);
        w.stand([x - 3.0 * c, z + 3.0 * s], h, &*LAND);
        for _ in 0..360 { w.tick(&*LAND, None, &[]); }
        let saved = DriveSave::read(w.snapshot().write().as_bytes());
        w = Wheels::free_drive(&*LAND, Some(&saved));
        let target = w.explore.manifest.target(pump.at).unwrap();
        assert_eq!(w.explore.manifest.encode().1, i + 1, "{}", pump.name);
        let [x, z] = target.at;
        let eye = guns_core::v3(x, LAND.height(x, z), z);
        let bodies = w.corridor_bodies(eye, &*LAND);
        assert!(bodies.iter().any(|b| b.shape == Shape::TrailKiosk && (b.at - eye).length() < 0.01));
        let spot = LAND.built().unwrap().roads.nearest_drivable(target.at, 0.0, 300.0).unwrap();
        let distance = (sq(spot.centre[0] - x) + sq(spot.centre[1] - z)).sqrt();
        assert!(eye.y > 0.0 && (6.0..30.0).contains(&distance), "{} at {distance} m from road", target.name);
        w.stand([x + 3.0, z], 0.0, &*LAND);
        w.read(&exit, &*LAND);
        assert!(w.is_walking());
        w.tick(&*LAND, None, &[]);
        assert_eq!(w.explore.manifest.count(), i as u32 + 1);
        w = Wheels::free_drive(&*LAND, Some(&w.snapshot()));
    }
    assert!(w.explore.manifest.target(highway::DEPARTURE).is_none());
}

#[test]
fn steer_from_spawn_under_the_first_canopy() {
    let mut w = Wheels::free_drive(&*LAND, None);
    let [x, z] = guns_app::wheels::supplies::island(0);
    let (s, c) = guns_core::math::sin_cos(guns_core::units::deg(FUEL_STOPS[0].heading_deg));
    let lane = |along: f64| [x - 3.0 * c + along * s, z + 3.0 * s + along * c];
    let path = vec![[w.car.pos.x, w.car.pos.z], lane(-10.0), lane(0.0)];
    let mut driver = Guest::new(Device::Pad, path, 5.0);
    for _ in 0..60 * 20 {
        let input = driver.input(&w);
        w.read(&input, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
        if w.explore.manifest.loaded() { break; }
    }
    assert_eq!(w.explore.manifest.encode(), (0, 1), "stopped at {:?}", w.car.pos);
    assert_eq!(w.knock.0, 0.0, "reached the pump without hitting the island");
}

fn press(w: &mut Wheels, button: u32) {
    let input = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button, pressed: button, ..Default::default() };
    w.read(&input, &*LAND);
}

#[test]
fn road_book_visits_every_start_and_roaming_destination() {
    let mut w = Wheels::free_drive(&*LAND, None);
    for i in 0..13 {
        press(&mut w, button::UP);
        if i > 0 { press(&mut w, button::RIGHT) }
        if i == 3 { press(&mut w, button::B); continue }
        let before = w.car.pos;
        press(&mut w, button::A);
        let start = w.car.pos;
        assert!((start - before).length() > 100.0, "trip {i} did not depart: {:?}", w.explore.notice);
        assert!(!w.is_walking());
        assert_eq!(w.explore.map_view, MapView::Mini);
        let gas = DeviceInput { device: Device::Pad as u32, triggers: [0.0, 0.85], ..Default::default() };
        w.read(&gas, &*LAND);
        for _ in 0..540 { w.tick(&*LAND, None, &[]); }
        eprintln!("trip {i} at {start:?}, travelled {:.1} m", (w.car.pos - start).flat().length());
        assert!((w.car.pos - start).flat().length() > 12.0, "blocked on trip {i}");
    }
}

/// Hatcher Pass is a place now, not a game of its own: the map's entry lays the way to its arch and moves nobody, and the
/// menu's RALLY is Free Drive in the rally car rolling up to it, with the drive's record read as it was.
#[test]
fn the_maps_hatcher_pass_lays_the_way_to_its_arch_and_the_menus_rally_is_free_drive() {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    app.advance(0.0, &pad);
    app.fly_to(Go::Drive, &pad);
    let start = app.driving().unwrap().car.pos;
    for (i, b) in [button::UP, button::RIGHT, button::RIGHT, button::RIGHT, button::A].into_iter().enumerate() {
        app.advance(i as f64 * 0.1 + 0.05, &DeviceInput { pressed: b, buttons: b, ..pad });
        app.advance(i as f64 * 0.1 + 0.09, &pad);
    }
    assert!(app.rally().is_none(), "the old rally was started");
    let w = app.driving().unwrap();
    let arch = w.stage_starts().into_iter().find(|(name, _, _)| *name == "hatcher-pass").expect("Hatcher Pass is laid").1;
    let end = w.guide_end().expect("the way is laid to the arch");
    assert!((sq(end[0] - arch[0]) + sq(end[1] - arch[1])).sqrt() < 60.0);
    assert!((w.car.pos - start).length() < 1.0, "the driver was moved");
    app.fly_to(Go::Rally, &pad);
    assert!(app.rally().is_none(), "the old rally was started from the menu");
    let w = app.driving().expect("driving in Free Drive");
    assert_eq!(w.which, guns_app::wheels::Which::Rally);
    assert!((sq(w.car.pos.x - arch[0]) + sq(w.car.pos.z - arch[1])).sqrt() - 150.0 < 20.0, "not rolling up to the arch");
    let saved = DriveSave::read(app.unsaved().unwrap().as_bytes());
    assert!(saved.has_saved);
}

#[test]
fn new_cars_swap_at_speed_and_sprints_require_ordered_gates() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.car.vel = w.car.att.forward() * 11.0;
    for which in [Which::Tourer, Which::Rally, Which::Buggy, Which::Coupe, Which::Kart] {
        press(&mut w, button::Y);
        assert_eq!(w.which, which);
        assert_eq!(w.car.make, which.make());
        assert!((w.car.speed() - 11.0).abs() < 0.01);
        let back = DriveSave::read(w.snapshot().write().as_bytes());
        assert_eq!(back.which, which);
    }
    for (i, first) in [4, 12, 25].into_iter().enumerate() {
        press(&mut w, button::UP);
        if i > 0 { press(&mut w, button::RIGHT) }
        press(&mut w, button::A);
        for step in [3, 1, 2, 3] {
            let at = highway::SPINE[first + step].0;
            let (p, h, _) = highway::snap_to_road(at, highway::milepost(at).heading, &*LAND).unwrap();
            w.stand(p, h, &*LAND);
            w.car.vel = w.car.att.forward() * 10.0;
            assert_eq!(w.explore.best[i], 0);
            for _ in 0..12 { w.tick(&*LAND, None, &[]); }
        }
        assert!(w.explore.best[i] > 36);
        let save = DriveSave::read(w.snapshot().write().as_bytes());
        assert_eq!(Wheels::free_drive(&*LAND, Some(&save)).explore.best, w.explore.best);
    }
}

#[test]
fn drive_through_a_mapped_fence_in_open_ground() {
    use guns_render::guns_world::towns::Build;
    let mut w = Wheels::free_drive(&*LAND, None);
    let built = LAND.built().unwrap();
    for b in built.towns.buildings.iter().filter(|b| b.build == Build::Fence && b.length > 12.0) {
        let center = b.at.map(f64::from);
        let h = f64::from(b.heading) + std::f64::consts::FRAC_PI_2;
        let (s, c) = guns_core::math::sin_cos(h);
        w.stand([center[0] - 6.0 * s, center[1] - 6.0 * c], h, &*LAND);
        if !w.near.solids.iter().any(|p| p.who == 3 && sq(p.at[0] - center[0]) + sq(p.at[1] - center[1]) < 5.0)
            || w.near.solids.iter().any(|p| p.who != 3) { continue }
        w.car.vel = w.car.att.forward() * 10.0;
        w.meet(std::array::from_fn(|i| i<2),&*LAND);
        assert_eq!(w.panes(),2);
        let count = w.near.solids.len();
        for _ in 0..20 { w.tick(&*LAND, None, &[]); }
        assert!(w.frame().fallen_fences.is_empty(), "approaching a fence must not open it");
        let mut moving = false;
        for _ in 20..150 {
            w.tick(&*LAND, None, &[]);
            moving |= w.frame().fallen_fences.iter().any(|p| p[2]>0.2 && p[3]>0.2);
        }
        let panels = w.frame().fallen_fences;
        assert!(moving && panels.iter().all(|p| p[2]>0.99));
        assert_eq!(w.frame_for(0).fallen_fences,panels);
        assert_eq!(w.frame_for(1).fallen_fences,panels);
        let guest = w.companion().unwrap();
        assert!(guest.near.solids.iter().any(|p| p.who==3));
        assert!(!guest.near.solids.iter().any(|p| panels.iter().any(|f| f[..2]==p.at.map(|v| v as f32))));
        w.car.vel = V3::ZERO;
        press(&mut w,button::A);
        assert!(w.is_walking());
        w.tick(&*LAND,None,&[]);
        assert_eq!(w.frame().fallen_fences,panels);
        assert!(w.near.solids.len()<count && !w.near.solids.is_empty());
        w.near.look(w.car.pos+guns_core::V3::RIGHT*300.,&*LAND);
        w.near.look(w.car.pos,&*LAND);
        for p in &w.near.solids {
            assert!(!panels.iter().any(|f| f[..2]==p.at.map(|v| v as f32)));
        }
        assert!((w.car.pos.x - center[0]) * s + (w.car.pos.z - center[1]) * c > 2.0, "stuck at {center:?}");
        return;
    }
    panic!("no isolated mapped fence found");
}

#[test]
fn drive_each_sprint_from_start_to_finish() {
    let roads = &LAND.built().unwrap().roads;
    for (i, (from, to, changes)) in [(3, 9, 4), (10, 17, 3), (23, 29, 1)].into_iter().enumerate() {
        let mut w = Wheels::free_drive(&*LAND, None);
        for _ in 0..changes { press(&mut w, button::Y); }
        press(&mut w, button::UP);
        for _ in 0..i { press(&mut w, button::RIGHT); }
        press(&mut w, button::A);
        let mut places = by_road(roads, highway::SPINE[from].0, highway::SPINE[to].0);
        let first = places.iter().enumerate().min_by_key(|(_, p)| {
            (sq(p[0] - w.car.pos.x) + sq(p[1] - w.car.pos.z)) as u64
        }).unwrap_or_else(|| panic!("no road for sprint {i}")).0;
        let mut guest = Guest::new(Device::Pad, places.split_off(first), 21.0);
        for _ in 0..96_000 {
            w.read(&guest.input(&w), &*LAND);
            w.tick(&*LAND, None, &[]);
            if w.explore.best[i] > 0 { break }
        }
        assert!(w.explore.best[i] > 0, "missed a gate on sprint {i}: {:?}", w.car.pos);
        eprintln!("sprint {i} in {:?}: {:.1} seconds", w.which, w.explore.best[i] as f64 * DT);
    }
}

#[test]
fn touch_can_pick_a_destination_without_working_the_pedals() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.all_trips(&*LAND);
    let mut tap = |x: f32, y: f32| {
        w.read(&DeviceInput { device: Device::Touch as u32, pressed: button::A,
            touch: [x / 960.0 - 1.0, 1.0 - y / 540.0], ..Default::default() }, &*LAND);
    };
    tap(1330.0, 90.0);
    tap(500.0, 180.0); // Roam
    tap(500.0, 328.0); // Palmer
    tap(900.0, 950.0);
    assert!(!w.is_walking());
    assert_eq!(w.explore.map_view, MapView::Mini);
    assert_eq!(w.which, Which::Tourer);
    assert!((w.car.pos.z - 31_200.0).abs() < 100.0);
}

#[test]
fn chase_view_follows_deliberate_reverse_then_faces_forward_again() {
    let mut w = Wheels::free_drive(&*LAND, None);
    let drive = |w: &mut Wheels, triggers| {
        w.read(&DeviceInput { device: Device::Pad as u32, triggers, ..Default::default() }, &*LAND);
        for _ in 0..360 {
            w.tick(&*LAND, None, &[]);
            w.follow(1.0, DT);
        }
    };
    drive(&mut w, [1.0, 0.0]);
    assert!(w.car.speed() < -1.2);
    assert!(w.camera(&*LAND).att.forward().dot(w.car.att.forward()) < -0.9);
    drive(&mut w, [0.0, 1.0]);
    assert!(w.car.speed() > 1.2);
    assert!(w.camera(&*LAND).att.forward().dot(w.car.att.forward()) > 0.9);
}

#[test]
fn keyboard_and_remote_choose_a_car_and_close_the_book() {
    use guns_core::key;
    for device in [Device::Keyboard, Device::Remote] {
        let mut w = Wheels::free_drive(&*LAND, None);
        let input = |key, b| DeviceInput {
            device: device as u32,
            keys_pressed: if device == Device::Keyboard { key } else { 0 },
            pressed: if device == Device::Remote { b } else { 0 },
            ..Default::default()
        };
        w.read(&input(0, 0), &*LAND);
        w.all_trips(&*LAND);
        assert_eq!(w.explore.map_view, MapView::Full);
        w.read(&input(key::X, button::DOWN), &*LAND);
        assert_eq!(w.which, Which::Tourer);
        w.read(&input(key::ESCAPE, button::PLAY_PAUSE), &*LAND);
        assert_eq!(w.explore.map_view, MapView::Mini);
        w.read(&input(0, 0), &*LAND);
        w.all_trips(&*LAND);
        for _ in 0..12 { w.read(&input(key::RIGHT, button::RIGHT), &*LAND); }
        w.read(&input(key::ENTER, button::CLICK), &*LAND);
        assert_eq!(w.explore.map_view, MapView::Mini);
        assert!((w.car.pos.z - highway::TURNAROUND_AT[1]).abs() < 10.0);
    }
}

#[test]
fn only_the_pilots_clock_holds_until_the_replacement_is_neutral() {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
    let driver = Held { id: 1, model: 1, input: DeviceInput { triggers: [0., 0.8], ..pad } };
    let pilot = |id, pressed| Held { id, model: 2, input: DeviceInput { buttons: pressed, pressed, ..pad } };
    app.advance_all(0., &[driver]);
    app.fly_to(Go::Drive, &pad);
    app.advance_all(0.05, &[driver, pilot(2, button::A)]);
    app.advance_all(0.10, &[driver, pilot(2, button::UP)]);
    app.advance_all(0.15, &[driver, pilot(2, button::R3)]);
    for i in 1..=60 { app.advance_all(0.15 + f64::from(i)/60., &[driver, pilot(2, 0)]); }
    let w = app.driving().unwrap();
    let car = w.car.pos;
    let plane = *w.wingman().unwrap();
    let camera = w.camera_for(1, &*LAND);
    let mut spare = pilot(3, button::A | button::UP);
    spare.input.left[0] = 0.9;
    for i in 1..=120 {
        let t = 1.15 + f64::from(i)/60.;
        if i <= 60 { app.advance_all(t, &[driver]); }
        else { app.advance_all(t, &[spare, driver]); }
        let w = app.driving().unwrap();
        assert_eq!(w.pad_hint(0), None);
        assert_eq!(w.pad_hint(1), Some(if i <= 60 { "RECONNECT OR PRESS A ON A SPARE" } else { "RELEASE CONTROLS" }));
        let jet = w.wingman().unwrap();
        assert_eq!((jet.pos, jet.vel, jet.att), (plane.pos, plane.vel, plane.att));
        let held = w.camera_for(1, &*LAND);
        assert_eq!((held.eye, held.att), (camera.eye, camera.att));
        spare.input.pressed = 0;
    }
    assert!((app.driving().unwrap().car.pos - car).length() > 5.);
    for i in 1..=30 { app.advance_all(3.15 + f64::from(i)/60., &[pilot(3, 0), driver]); }
    let w = app.driving().unwrap();
    assert_eq!(w.pad_hint(1), None);
    assert!((w.wingman().unwrap().pos - plane.pos).length() > 40.);
    assert_eq!([app.place_of(1), app.place_of(3)], [Some(0), Some(1)]);
}

#[test]
fn second_pad_flies_over_the_moving_car_then_rejoins_on_wheels() {
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
    let a = Held { id: 1, model: 1, input: DeviceInput { triggers: [0.0,0.8], ..pad } };
    let b = |pressed| Held { id: 2, model: 2, input: DeviceInput { buttons: pressed, pressed, ..pad } };
    app.advance_all(0.0, &[a]);
    app.fly_to(Go::Drive, &pad);
    app.advance_all(0.05,&[a,b(button::A)]);
    app.advance_all(0.10,&[a,b(button::UP)]);
    let w = app.driving().unwrap();
    let car = w.car.pos;
    let plane = w.wingman().unwrap().pos;
    assert!((plane-car).length() < 400.0);
    for k in 1..=210 {
        let mut pilot = b(0);
        pilot.input.left[0] = 0.4;
        app.advance_all(0.10 + k as f64/60.0,&[a,pilot]);
    }
    let w = app.driving().unwrap();
    let jet = w.frame_for(1);
    assert_eq!(jet.player.kind, guns_core::JetKind::F22);
    assert_eq!(w.frame_for(0).others[0].pos,jet.player.pos);
    assert_eq!(w.frame_for(0).time,jet.time);
    assert!((jet.player.pos-plane).length()>300.0);
    assert!(jet.player.att.heading_pitch_bank().2.abs()>0.05);
    assert!((w.car.pos-car).length()>12.0);
    assert_eq!(w.panes(),2);
    app.advance_all(3.65,&[a,b(button::LB)]);
    let w=app.driving().unwrap();
    assert!((w.wingman().unwrap().pos-w.car.pos).length()<300.0);
    app.advance_all(3.70,&[a,b(button::UP)]);
    let w=app.driving().unwrap();
    assert!(w.wingman().is_none());
    assert!((w.companion().unwrap().car.pos-w.car.pos).length()<20.0);
}

#[test]
fn solo_stop_keeps_the_tour_but_retires_from_a_sprint() {
    for row in [13, 0] {
        let mut w = Wheels::free_drive(&*LAND, None);
        press(&mut w, button::UP);
        for _ in 0..row { press(&mut w, button::RIGHT); }
        press(&mut w, button::A);
        let distance = w.road_distance().unwrap();
        let parked = w.car.pos;
        let expected = (row == 13).then_some(distance);
        press(&mut w, button::A);
        assert!(w.is_walking());
        for _ in 0..60 { w.tick(&*LAND, None, &[]); }
        assert_eq!(w.road_distance(), expected);
        press(&mut w, button::A);
        assert!(!w.is_walking());
        assert!((w.car.pos - parked).length() < 1.0);
        assert_eq!(w.road_distance(), expected);
        if row == 13 {
            w.read(&DeviceInput {
                device: Device::Pad as u32, triggers: [0.0, 0.85], ..Default::default()
            }, &*LAND);
            for _ in 0..360 { w.tick(&*LAND, None, &[]); }
            assert!(w.road_distance().unwrap() < distance - 5.0);
        } else {
            // Cross every remaining gate after reboarding the car.
            for gate in 5..=7 {
                w.stand(highway::SPINE[gate].0, 0.0, &*LAND);
                w.car.vel = w.car.att.forward() * 6.0;
                w.tick(&*LAND, None, &[]);
            }
            assert_eq!(w.sprint_times()[0], None);
            assert_eq!(w.explore.best[0], 0);
        }
    }
}

#[test]
fn all_tours_and_custom_drives_follow_connected_roads() {
    for i in 13..16 {
        let mut w = Wheels::free_drive(&*LAND,None);
        press(&mut w,button::UP);
        for _ in 0..i { press(&mut w,button::RIGHT); }
        press(&mut w,button::A);
        assert!(w.road_distance().is_some_and(|d| d>4000.0), "tour {i} unavailable");
        let before=w.road_distance().unwrap();
        w.read(&DeviceInput{device:Device::Pad as u32,triggers:[0.0,0.85],..Default::default()},&*LAND);
        for _ in 0..360 { w.tick(&*LAND,None,&[]); }
        assert!(w.road_distance().unwrap()<before-5.0, "tour {i} faces backwards");
    }
    let mut w = Wheels::free_drive(&*LAND,None);
    w.add_second_player(&*LAND);
    press(&mut w,button::UP);
    for _ in 0..7 { press(&mut w,button::RIGHT); }
    press(&mut w,button::X);
    press(&mut w,button::RIGHT);
    press(&mut w,button::A);
    assert!(w.road_distance().unwrap()>10000.0);
    assert!((w.car.pos-w.companion().unwrap().car.pos).length()<16.0);
    w.stand(highway::SPINE[7].0,0.0,&*LAND);
    w.tick(&*LAND,None,&[]);
    assert_eq!(w.road_distance(),None);
}

#[test]
fn two_drivers_race_independently_on_a_shared_clock() {
    let mut w=Wheels::free_drive(&*LAND,None);
    w.add_second_player(&*LAND);
    press(&mut w,button::UP);
    press(&mut w,button::A);
    assert_eq!(w.explore.map_view,MapView::Mini);
    assert!((w.car.pos-w.companion().unwrap().car.pos).length()<16.0);
    for gate in 5..=7 {
        w.stand(highway::SPINE[gate].0,0.0,&*LAND);
        w.car.vel=w.car.att.forward()*6.0;
        w.tick(&*LAND,None,&[]);
    }
    assert_eq!(w.sprint_times(),[Some(3),None]);
    assert!(w.companion().unwrap().car.pos.z > -30000.0);
}

#[test]
fn both_players_drive_the_coast_to_separate_finishes() {
    let roads = &LAND.built().unwrap().roads;
    let mut w = Wheels::free_drive(&*LAND, None);
    w.add_second_player(&*LAND);
    press(&mut w, button::UP);
    press(&mut w, button::A);
    let mut proxy = Wheels::free_drive(&*LAND, None);
    let mut path = by_road(roads, highway::SPINE[3].0, highway::SPINE[9].0);
    let start = path.iter().enumerate().min_by_key(|(_, p)| {
        (sq(p[0] - w.car.pos.x) + sq(p[1] - w.car.pos.z)) as u64
    }).unwrap().0;
    let path = path.split_off(start);
    let mut lead = Guest::new(Device::Pad, path.clone(), 21.0);
    let mut chase = Guest::new(Device::Pad, path, 17.0);
    let mut party = std::array::from_fn(|_| None);
    for _ in 0..96_000 {
        proxy.car = w.companion().unwrap().car.clone();
        party[0] = Some(lead.input(&w));
        party[1] = Some(chase.input(&proxy));
        w.read_all(&party, 1920.0, None, &*LAND, DT);
        w.tick(&*LAND, None, &[]);
        if w.sprint_times().iter().all(Option::is_some) { break }
    }
    let [Some(first), Some(second)] = w.sprint_times() else {
        panic!("missing finish {:?} at {:?}, {:?}", w.sprint_times(), w.car.pos, proxy.car.pos)
    };
    assert!(second > first);
    assert_eq!(w.explore.best[0], first);
    eprintln!("two finishes at {:.1}s and {:.1}s", first as f64 * DT, second as f64 * DT);
}

#[test]
fn city_trial_drives_downtown_before_and_after_the_join() {
    let mut app = App::new(Box::new(LAND.clone()), b"", false);
    app.set_far(true);
    app.open_base();
    let mut trial = guns_app::wheels::guest::DriveTrial::city();
    let [x,z] = highway::SPINE[0].0;
    for tick in 0..1050 {
        let now = f64::from(tick)/50.;
        let pads = trial.pads(&mut app,now);
        app.advance_all(now,&pads);
        if matches!(tick,200|800|1000) {
            let w = app.driving().unwrap();
            let positions = w.positions();
            assert_eq!(positions.len(),if tick < 803 { 1 } else { 2 });
            for p in positions { let [e,n] = [p.x-x,p.z-z]; assert!(e*e + n*n < 500.*500., "{p:?}"); }
            if tick != 800 { assert!(w.car.speed() > 2., "tick {tick} speed {}",w.car.speed()); }
        }
    }
}

#[test]
fn pass_trial_drives_at_altitude_and_joins_on_the_same_snow() {
    let mut app = App::new(Box::new(LAND.clone()), b"", false);
    app.set_far(true);
    app.open_base();
    let mut trial = guns_app::wheels::guest::DriveTrial::new(true);
    for tick in 0..1050 {
        let now = f64::from(tick)/50.;
        let pads = trial.pads(&mut app,now);
        app.advance_all(now,&pads);
        if tick == 200 || tick == 1000 {
            let w = app.driving().unwrap();
            assert_eq!(w.panes(), if tick==200 {1} else {2});
            assert_eq!(w.which,Which::Rally);
            for pos in w.positions() {
                assert!(pos.y > 500.);
                assert_eq!(w.conditions_at(&*LAND,pos).unwrap().winter,1.);
            }
            assert!(w.car.speed()>2.);
        }
    }
}

/// Hatcher Pass in split screen is a place too: the way is laid to its arch, nobody is moved, and each driver who goes
/// through it is on their own clock, in the car they have. The fourth saved result, from when it was a sprint, is still read.
#[test]
fn hatcher_lays_the_way_in_split_screen_and_keeps_old_times() {
    let save = DriveSave::read(b"drive-times 54 65 76\n");
    assert_eq!(save.best, [54, 65, 76, 0]);
    let mut w = Wheels::free_drive(&*LAND, None);
    w.add_second_player(&*LAND);
    let (first, second) = (w.car.pos, w.companion().unwrap().car.pos);
    press(&mut w, button::UP);
    for _ in 0..3 { press(&mut w, button::RIGHT); }
    press(&mut w, button::A);
    assert_eq!(w.explore.map_view, MapView::Mini);
    assert_eq!(w.sprint_times(), [None, None], "a sprint was started");
    let arch = w.stage_starts().into_iter().find(|(name, _, _)| *name == "hatcher-pass").expect("Hatcher Pass is laid").1;
    let end = w.guide_end().expect("the way is laid to the arch");
    assert!((sq(end[0] - arch[0]) + sq(end[1] - arch[1])).sqrt() < 60.0);
    assert!((w.car.pos - first).length() < 1.0 && (w.companion().unwrap().car.pos - second).length() < 1.0, "somebody was moved");
    // The first driver rolls up to the arch and is on the clock from it; the other, back at the base, is not.
    let line = w.stage_road("hatcher-pass").unwrap().course.line.clone();
    let (at, heading) = line.at(0.0);
    w.stand(at, heading, &*LAND);
    w.car.vel = w.car.att.forward() * 6.0;
    let gas = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 0.4], ..Default::default() };
    for _ in 0..600 {
        w.read(&gas, &*LAND);
        w.tick(&*LAND, None, &[]);
        if w.stage(0).is_some() { break; }
    }
    let own = w.stage(0).expect("the first driver is not on the clock");
    assert_eq!((own.name, own.length), ("hatcher-pass", line.length()));
    assert!(own.seconds < 2.0 && w.stage(1).is_none(), "the second driver has not gone through the arch");
}

#[test]
fn touch_drive_between_two_arbitrary_map_pins() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.all_trips(&*LAND);
    let mut tap = |x: f32, y: f32| {
        w.read_with(&DeviceInput {
            device: Device::Touch as u32, pressed: button::A, touch: [x / 960.0 - 1.0, 1.0 - y / 540.0],
            ..Default::default()
        }, 1920.0, None, &*LAND, DT);
    };
    let point = |[x,z]: [f64;2]| (957.3 + (x as f32 + 48000.0)*649.3/72000.0, 183.4 + (10000.0-z as f32)*649.3/72000.0);

    let (x,y) = point(highway::SPINE[4].0);
    tap(x,y);
    tap(500.0, 88.0);
    let (x,y) = point(highway::SPINE[7].0);
    tap(x,y);
    tap(800.0, 943.0);
    assert_eq!(w.explore.map_view, MapView::Mini);
    assert!(w.road_distance().unwrap() > 4000.0);
}

#[test]
fn planner_pauses_both_seats_and_cancel_discards_the_start_pin() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.add_second_player(&*LAND);
    let mut party = std::array::from_fn(|_| None);
    party[1] = Some(DeviceInput { device: Device::Pad as u32, pressed: button::UP, ..Default::default() });
    w.read_all(&party, 1920.0, None, &*LAND, DT);
    let jet = w.wingman().unwrap().pos;
    let car = w.car.pos;
    press(&mut w, button::UP);
    press(&mut w, button::X);
    for _ in 0..120 { w.tick(&*LAND, None, &[]); }
    assert_eq!(jet, w.wingman().unwrap().pos);
    assert_eq!(car, w.car.pos);
    press(&mut w, button::B);
    press(&mut w, button::UP);
    press(&mut w, button::RIGHT);
    press(&mut w, button::A);
    assert!((w.car.pos - car).length() > 5000.0);
    assert!((w.wingman().unwrap().pos - w.car.pos).length() < 400.0);
    assert_eq!(w.explore.map_view, MapView::Mini);
}

#[test]
fn a_lost_pad_releases_the_pedals_and_a_pilot_returns_to_their_chosen_car() {
    let mut w = Wheels::free_drive(&*LAND, None);
    let mut seats = std::array::from_fn(|i| i < 2);
    w.meet(seats, &*LAND);
    let mut party = std::array::from_fn(|_| None);
    let pad = |pressed| DeviceInput { device: Device::Pad as u32, pressed, triggers: [0.0, 1.0], ..Default::default() };
    party[1] = Some(pad(button::Y));
    w.read_all(&party, 1920.0, None, &*LAND, DT);
    // Their car is put down at the next tick, when what stands about it is known.
    w.tick(&*LAND, None, &[]);
    assert_eq!(w.companion().unwrap().which, Which::Rally);
    party[1] = None;
    for _ in 0..240 {
        w.read_all(&party, 1920.0, None, &*LAND, DT);
        w.tick(&*LAND, None, &[]);
    }
    assert!(w.companion().unwrap().car.speed().abs() < 1.0);
    party[1] = Some(pad(button::UP));
    w.read_all(&party, 1920.0, None, &*LAND, DT);
    assert!(w.wingman().is_some());
    w.read_all(&party, 1920.0, None, &*LAND, DT);
    assert_eq!(w.companion().unwrap().which, Which::Rally);
    w.read_all(&party, 1920.0, None, &*LAND, DT);
    seats[1] = false;
    w.meet(seats, &*LAND);
    assert_eq!(w.panes(), 1);
    assert!(w.wingman().is_none());
}

#[test]
fn native_pedals_fold_away_for_the_whole_planner() {
    use guns_app::{Buttons, Glass};
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
    app.set_shape((852, 393));
    app.set_glass(Some(Glass { tall: 393.0, edges: [47.0, 0.0, 47.0, 21.0] }));
    let touch = DeviceInput { device: Device::Touch as u32, ..Default::default() };
    app.advance(0.0, &touch);
    app.fly_to(Go::Drive, &touch);
    app.advance(0.05, &touch);
    assert_eq!(app.buttons(), Buttons::Speed);
    let tap = |x: f32, y: f32| DeviceInput {
        touch: [x / 426.0 - 1.0, 1.0 - y / 196.5], pressed: button::A, ..touch
    };
    app.advance(0.10, &tap(748.0, 28.0));
    assert_eq!(app.driving().unwrap().explore.map_view, MapView::Full);
    assert_eq!(app.buttons(), Buttons::None);
    app.advance(0.15, &touch);
    app.advance(0.20, &tap(635.0, 344.0));
    assert_eq!(app.buttons(), Buttons::Speed);
    assert_eq!(app.driving().unwrap().explore.map_view, MapView::Mini);
}

fn launch_by_pad(left: usize) -> Wheels {
    let mut w = Wheels::free_drive(&*LAND,None);
    press(&mut w,button::UP);
    for _ in 0..2 { press(&mut w,button::LB); } // Race to Snow to Sea
    for _ in left..6 { press(&mut w,button::RIGHT); }
    press(&mut w,button::A);
    assert!(w.craft().is_some(), "no berth {left}");
    w
}

fn helm(w: &mut Wheels, steer: f32, power: f32, ticks: usize) {
    let input = DeviceInput {device:Device::Pad as u32, left:[steer,0.0], triggers:[(-power).max(0.0),power.max(0.0)], ..Default::default()};
    w.read(&input,&*LAND);
    for _ in 0..ticks { w.tick(&*LAND,None,&[]); }
}

#[test]
fn sea_trials_compare_the_four_hulls_and_keep_the_parked_car() {
    let mut speeds = Vec::new();
    for left in 1..=4 {
        let mut w = launch_by_pad(left);
        let parked = w.snapshot().at;
        let start = w.frame().player.pos;
        helm(&mut w,0.0,1.0,1200);
        let ahead = w.frame().player;
        let speed = ahead.vel.length();
        speeds.push(speed);
        eprintln!("{:?} in 10s: {speed:.1} m/s, {:.1} m", w.craft(),(ahead.pos-start).length());
        assert!(speed > 3.0);
        assert!(w.wake().is_some());
        assert_eq!(w.snapshot().at,parked);
        helm(&mut w,0.7,0.7,420);
        let turned = w.frame().player;
        assert!(wrap_pi(turned.att.forward().heading()-ahead.att.forward().heading()) > 0.04);
        helm(&mut w,0.0,-1.0,180);
        assert!(w.frame().player.vel.length()<speed);
        press(&mut w,button::UP);
        for _ in 0..2 { press(&mut w,button::RB); }
        press(&mut w,button::A);
        assert!(w.craft().is_none());
        assert_eq!(w.explore.map_view,MapView::Mini);
    }
    assert!(speeds[2] > speeds[3] && speeds[3] > speeds[1] && speeds[1] > speeds[0]);
}

#[test]
fn tow_swings_through_a_turn_and_the_jet_can_join() {
    let mut w = launch_by_pad(1);
    let start = w.tow_position().unwrap();
    helm(&mut w,0.0,1.0,1800);
    assert!((w.tow_position().unwrap()-start).length()>30.0);
    helm(&mut w,0.8,0.85,590);
    let tug = w.frame().player;
    let separation = tug.pos - w.tow_position().unwrap();
    assert!(separation.dot(tug.att.right()).abs()>4.0);
    assert!((28.0..63.0).contains(&separation.length()));
    w.add_second_player(&*LAND);
    let mut party = std::array::from_fn(|_| None);
    party[1] = Some(DeviceInput{device:Device::Pad as u32,pressed:button::UP,..Default::default()});
    w.read_all(&party,1920.0,None,&*LAND,DT);
    assert!((w.wingman().unwrap().pos-tug.pos).length()<300.0);
    assert!(w.bodies_for(1).iter().any(|b| b.shape==guns_render::guns_life::Shape::Barge));
}

#[test]
fn channel_requires_the_stern_to_follow_the_tug() {
    for left in 1..=4 {
        let mut w = launch_by_pad(left);
        let start = w.frame().player.pos;
        helm(&mut w,0.0,1.0,1);
        let mut checked = false;
        for _ in 0..24000 {
            w.tick(&*LAND,None,&[]);
            let distance = (w.frame().player.pos-start).length();
            if left == 1 && (150.0..190.0).contains(&distance) {
                assert_eq!(w.channel_progress(),Some(0));
                checked = true;
            }
            if w.channel_progress()==Some(3) { break }
        }
        assert!(left!=1 || checked);
        assert_eq!(w.channel_progress(),Some(3),"{:?} stalled at {:?}",w.craft(),w.frame().player.pos);
    }
}

#[test]
fn jackrabbit_links_stay_on_the_hubs_through_droop_steering_and_landing() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..3 { w.change(&*LAND); }
    assert_eq!(w.which,Which::Buggy);
    let mut travel = (1_f32,-1_f32);
    let mut steer = false;
    let mut airborne = false;
    let mut measured = false;
    for tick in 0..360 {
        if tick==160 { w.car.pos.y+=0.9; }
        w.read(&DeviceInput {device:Device::Pad as u32,pads:1,triggers:[0.,0.7],
            left:[if tick>70 {0.54} else {0.},0.],..Default::default()},&*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        let parts=w.bodies_for(tick%2);
        let local=|shape| parts.iter().filter(move |b| b.shape==shape && (b.at-w.car.pos).length()<2.6);
        let arms:Vec<_>=local(Shape::HareCorner).collect();
        let wheels:Vec<_>=local(Shape::HareWheel).collect();
        assert_eq!((arms.len(),wheels.len()),(4,4));
        measured |= wheels.iter().all(|b| b.pose[1]==0. && b.pose[3]>0.5);
        for (arm,tyre) in arms.iter().zip(wheels) {
            let [x,y,z,_]=arm.pose;
            let pin=arm.at+arm.turn.rotate(guns_core::v3(0.765+x as f64,0.4+y as f64,z as f64));
            assert!((pin-(tyre.at-tyre.turn.right()*0.105)).length()<1e-5);
            travel=(travel.0.min(y),travel.1.max(y));
            steer |= z.abs()>0.01;
            if tick>160 && tyre.pose[1]==0. { airborne=true; assert_eq!(tyre.pose[2],0.); }
        }
    }
    assert!(measured, "all four suspension rays reach below the jumping buggy");
    assert!(airborne && steer && travel.1-travel.0>0.14,"travel {travel:?}");
}

#[test]
fn buggy_lands_on_its_springs_and_settles() {
    let flat = |_: f64, _: f64| Footing::paved(0.0, V3::UP);
    let mut car = Car::new(&guns_flight::car::makes::BUGGY,[0.0,0.0],0.0,1.2);
    car.vel = car.att.forward()*13.0;
    let mut lowest = 2.0_f64;
    for _ in 0..420 {
        car.step(&Pedals::default(),&flat);
        lowest = lowest.min(car.floor().y);
    }
    assert!(lowest > -0.4 && lowest < -0.05);
    assert!(car.vel.y.abs() < 0.08);
    assert!(car.wheels.iter().all(|wheel| wheel.load > 0.0));
}

#[test]
fn a_shore_stops_the_bow_and_reverse_clears_it() {
    struct Shore(f64);
    impl Land for Shore {
        fn height(&self, x:f64, _:f64) -> f64 { if x>self.0 { 2.0 } else { 0.0 } }
        fn ceiling(&self, _:f64, _:f64, _:f64) -> f64 { 2.0 }
    }
    let mut w = launch_by_pad(3);
    let parked = w.car.pos;
    let shore = Shore(w.frame().player.pos.x+25.0);
    let lever = |power:f32| DeviceInput{device:Device::Pad as u32,triggers:[(-power).max(0.0),power.max(0.0)],..Default::default()};
    w.read(&lever(1.0),&shore);
    for _ in 0..720 { w.tick(&shore,None,&[]); }
    let stop = w.frame().player.pos.x;
    assert!(stop < shore.0-2.5 && stop > shore.0-4.0);
    w.read(&lever(-1.0),&shore);
    for _ in 0..500 { w.tick(&shore,None,&[]); }
    assert!(w.frame().player.pos.x < stop - 4.0);
    press(&mut w,button::Y);
    assert_eq!(w.craft(),None);
    assert_eq!(w.frame().player.pos,parked);
}

#[test]
fn engines_off_the_hull_drifts_and_the_wake_fades() {
    let mut w = launch_by_pad(4);
    let start = w.frame().player.pos;
    let tide = w.current_at_boat().unwrap();
    helm(&mut w,0.0,0.0,2400);
    let frame = w.frame().player;
    assert!((frame.pos-start).dot(tide.unit()) > 15.0);
    assert!((frame.vel-w.current_at_boat().unwrap()).length() < 0.45);
    assert!(w.wake().is_none_or(|wake| wake.strength < 0.12));
}

#[test]
fn both_subs_hold_depth_surface_and_return_to_the_car() {
    use guns_render::guns_life::Shape;
    for left in [5,6] {
        let mut w=launch_by_pad(left);
        let parked=w.car.pos;
        let start=w.frame().player.pos.y;
        assert!(w.cutaway() && start< -20.);
        press(&mut w,button::DOWN);
        helm(&mut w,0.,0.,420);
        assert!((w.frame().player.pos.y-start+15.).abs()<0.3);
        assert!(w.wake().is_none());
        let bodies=w.bodies();
        for shape in [Shape::Reef,Shape::Stream,Shape::WyrmHead,if left==5 {Shape::DeepSub}else{Shape::ScoutSub}] {
            assert!(bodies.iter().any(|b|b.shape==shape));
        }
        press(&mut w,button::A);
        helm(&mut w,0.,0.,40);
        assert!(w.bodies().iter().any(|b|b.shape==Shape::EchoRing));
        for _ in 0..4 {press(&mut w,button::X);}
        helm(&mut w,0.,0.,1250);
        assert!(w.frame().player.pos.y.abs()<0.2);
        press(&mut w,button::Y);
        assert!(!w.cutaway() && w.craft().is_none());
        assert!((w.car.pos-parked).length()<0.01);
    }
}

#[test]
fn category_buttons_jump_to_the_water_and_touch_can_dive_and_ping() {
    let mut w=Wheels::free_drive(&*LAND,None);
    press(&mut w,button::UP);
    for _ in 0..2 { press(&mut w,button::LB); }
    press(&mut w,button::A);
    assert_eq!(w.craft(),Some(guns_app::wheels::Craft::Scout));
    press(&mut w,button::UP);
    for _ in 0..2 { press(&mut w,button::RB); }
    press(&mut w,button::A);
    assert!(w.craft().is_none());
    press(&mut w,button::UP);
    let tap=|w:&mut Wheels,x:f32,y:f32| {
        w.read(&DeviceInput {device:Device::Touch as u32,pressed:button::A,
            touch:[x/960.-1.,1.-y/540.],..Default::default()},&*LAND);
    };
    tap(&mut w,755.,177.);
    tap(&mut w,580.,330.);
    tap(&mut w,900.,950.);
    assert_eq!(w.craft(),Some(guns_app::wheels::Craft::Nuclear));
    tap(&mut w,811.,152.);
    for _ in 0..360 { w.tick(&*LAND,None,&[]); }
    assert!(w.frame().player.pos.y< -54.);
    tap(&mut w,1100.,152.);
    assert!(w.bodies().iter().any(|b|b.shape==guns_render::guns_life::Shape::EchoRing));
}

#[test]
fn two_travellers_share_sun_and_wind_but_sample_local_mist_and_snow() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.add_second_player(&*LAND);
    w.sky.phase = 3.1;
    let coast = guns_core::v3(0.0, 5.0, -35_000.0);
    let pass = guns_core::v3(0.0, 500.0, -12_000.0);
    for day in [guns_app::when::SEPTEMBER_20, guns_app::when::MARCH_2] {
        w.sky.day = day;
        let sample = |pos| w.conditions_at(&*LAND, pos).unwrap();
        let (sea, hill) = (sample(coast), sample(pass));
        assert_eq!(sea.sun, hill.sun);
        assert_eq!(sea.weather.wind, hill.weather.wind);
        assert!(sea.mist > hill.mist && sea.weather.visibility < hill.weather.visibility);
        assert!(sea.white == 0.0 && hill.white > 0.0, "{day}: {} and {}", sea.white, hill.white);
        assert_eq!(sea.winter, 0.);
        assert_eq!(hill.winter, if day == guns_app::when::MARCH_2 { 1. } else { 0. });
        assert_eq!((sample(pass), sample(coast)), (hill, sea));
        assert_eq!(w.conditions(&*LAND), Some(sample(w.frame_for(0).player.pos)));
    }
}

#[test]
fn kart_accelerates_turns_and_keeps_the_driver_in_the_seat() {
    let mut w = Wheels::free_drive(&*LAND, None);
    for _ in 0..5 { w.change(&*LAND); }
    assert_eq!(w.which, Which::Kart);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\nabout cockpit\n", false);
    app.advance(0.0, &pad);
    app.drive(w);
    let heading = app.driving().unwrap().car.att.forward().heading();
    for tick in 1..=180 {
        let steer = if tick > 120 { 0.38 } else { 0.0 };
        app.advance(f64::from(tick)/60., &DeviceInput { left: [steer as f32, 0.], triggers: [0.,0.75], ..pad });
        let w = app.driving().unwrap();
        assert!(w.inside && w.car.att.up().y > 0.75);
        assert!((app.scene().camera.eye - w.car.pos).length() < 1.3);
        if tick == 120 { assert!(w.car.speed() > 5., "speed {}", w.car.speed()); }
    }
    let car = &app.driving().unwrap().car;
    assert!(wrap_pi(car.att.forward().heading()-heading).abs() > 0.12);
}

#[test]
fn tyre_spray_requires_a_moving_wet_contact_and_disperses() {
    use guns_app::wheels::trail::Trail;
    let mut car = Car::new(&PICKUP, [0.,0.], 0., 0.);
    let mut trail = Trail::default();
    let count = |t: &Trail, now| t.puffs(V3::ZERO, now, &|_,_| 0.).len();
    for tick in 0..480 {
        let phase = tick / 120;
        car.vel = V3::FORWARD * if phase == 0 {0.} else {17.};
        car.step(&Pedals::default(), &|_,_| Footing::paved(if phase == 3 {-100.} else {0.}, V3::UP));
        let now = f64::from(tick) / 120.;
        trail.tick(&car,[0.;4],now,if phase == 1 {0.} else {1.});
        if tick == 359 { assert!(count(&trail,now)>8); }
        if tick < 240 || tick == 479 { assert_eq!(count(&trail,now),0); }
    }
}

#[test]
fn stop_lamps_follow_only_the_occupied_pickup_in_both_views() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    assert_eq!(w.which, Which::Truck);
    for (pressure, back) in [(0.,false), (0.75,false), (0.,true), (0.75,true), (0.,false)] {
        w.hands.back = back;
        w.car.pressure = pressure;
        for pane in 0..=1 {
            let bodies = w.bodies_for(pane);
            let truck = bodies.iter().find(|b| b.shape == Shape::OwnTruck).unwrap();
            assert_eq!(truck.pose[2], -(pressure as f32));
            assert_eq!(truck.pose[3], 0.0);
            let bed = bodies.iter().find(|b| b.shape == Shape::TruckBed && b.at == truck.at).unwrap();
            assert_eq!(truck.pose[0], 0.);
            assert_eq!(bed.pose[0], if back { 1. } else { 0. });
            assert_eq!(bed.pose[1..], truck.pose[1..]);
            assert!(bodies.iter().filter(|b| b.shape == Shape::TruckBed && b.at != truck.at)
                .all(|b| b.pose[0] == 0.));
            assert!(bodies.iter().filter(|b| b.at != truck.at || !matches!(b.shape, Shape::OwnTruck | Shape::TruckBed))
                .all(|b| b.pose[2] >= 0.));
        }
    }
}

#[test]
fn rally_grime_follows_each_car_in_both_views_and_keeps_lamp_controls() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    w.meet(std::array::from_fn(|i| i < 2), &*LAND);
    let mut pads = std::array::from_fn(|_| None);
    pads[1] = Some(DeviceInput { device: Device::Pad as u32, pressed: button::Y, ..Default::default() });
    w.read_all(&pads, 1920., None, &*LAND, DT);
    w.tick(&*LAND, None, &[]);
    assert_eq!(w.companion().unwrap().which, Which::Rally);
    for _ in 0..2 { w.change(&*LAND); }
    assert_eq!(w.which, Which::Rally);
    w.car.pressure = 0.875;
    w.hands.back = true;
    for wear in [0.,0.72,1.,0.] {
        w.wear = wear;
        for pane in [0,1] {
            let bodies = w.bodies_for(pane);
            for (floor,film) in [(w.car.floor(),wear),(w.companion().unwrap().car.floor(),0.)] {
                let local = |shape| bodies.iter().find(|b| b.shape == shape && (b.at-floor).length() < 1.5).unwrap();
                for shape in [Shape::RallyCar, Shape::RallySkins, Shape::RallyKit, Shape::RallyCab] {
                    assert_eq!(local(shape).pose[1],film);
                }
                assert_eq!(local(Shape::RallyGlass).pose[1],0.);
            }
            let own = bodies.iter().find(|b| b.shape == Shape::RallyCar && (b.at-w.car.floor()).length() < 1.5).unwrap();
            assert_eq!(own.pose, [1.,wear,-0.875,0.]);
            assert_eq!(own.tint, [0.81,0.795,0.72]);
        }
    }
}

#[test]
fn rally_windows_reveal_the_cabin_without_tinting_the_drivers_view() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    for _ in 0..2 { w.change(&*LAND); }
    assert_eq!(w.which, Which::Rally);
    w.car.pressure = 0.875;
    w.hands.back = true;
    for inside in [true, false] {
        w.inside = inside;
        for pane in 0..=1 {
            let parts = w.bodies_for(pane);
            let here = w.car.floor();
            let count = |shape| parts.iter().filter(|b| b.shape == shape && (b.at-here).length() < 1.5).count();
            let outside = !inside || pane == 1;
            assert_eq!(count(Shape::Racer),usize::from(outside));
            for part in [Shape::RallyCar,Shape::RallySkins,Shape::RallyKit,Shape::RallyCab] {
                assert_eq!(count(part),1,"{part:?}");
            }
            assert_eq!(count(Shape::RallyGlass),usize::from(outside));
            for body in parts.iter().filter(|b| b.shape == Shape::RallyCar) {
                let local = (body.at-here).length() < 1.5;
                assert_eq!(body.pose[0], if local { 1. } else { 0. });
                assert_eq!(body.pose[2], if local { -0.875 } else { 0. });
                if !local || outside {
                    let glass = parts.iter().find(|b| b.shape == Shape::RallyGlass && b.at == body.at).unwrap();
                    assert_eq!(glass.pose[2], body.pose[2]);
                }
            }
        }
    }
}

#[test]
fn gravel_rims_roll_around_the_steered_brake_calipers() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..2 { w.change(&*LAND); }
    let mut spun = false;
    let mut steered = false;
    for tick in 0..210 {
        w.read(&DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0., 0.79],
            left: [if tick > 150 {0.42} else {0.},0.], ..Default::default() }, &*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        if tick<100 { continue; }
        let bodies = w.bodies();
        let wheels: Vec<_> = bodies.iter().filter(|b| b.shape==Shape::GravelWheel && (b.at-w.car.pos).length()<2.).collect();
        assert_eq!(wheels.len(),4);
        for tyre in wheels {
            let brake=bodies.iter().find(|b| b.shape==Shape::RallyCaliper && b.at==tyre.at).unwrap();
            assert!(brake.turn.up().dot(w.car.att.up())>0.9999);
            assert!(brake.turn.right().dot(tyre.turn.right())>0.9999);
            spun |= tyre.turn.up().dot(brake.turn.up()) < -0.75;
            steered |= brake.turn.right().dot(w.car.att.forward()).abs()>0.035;
        }
    }
    assert!(spun && steered);
}

#[test]
fn rally_load_moves_the_rims_but_keeps_the_tread_on_its_patch() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..2 { w.change(&*LAND); }
    let mut transfer = false;
    let mut lifted = false;
    for tick in 0..360 {
        if tick == 300 { w.car.pos.y += 1.5; }
        let triggers = if tick<240 { [0.,0.85] } else { [1.,0.] };
        w.read(&DeviceInput { device:Device::Pad as u32,pads:1,triggers,..Default::default() },&*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        let parts = w.bodies();
        let wheels: Vec<_> = parts.iter().filter(|b| b.shape==Shape::GravelWheel && (b.at-w.car.pos).length()<3.).collect();
        assert_eq!(wheels.len(),4);
        for (tyre,wheel) in wheels.iter().zip(&w.car.wheels) {
            let crush = f64::from(tyre.pose[2]);
            assert!((0.0..=0.086).contains(&crush));
            let down = guns_core::v3(0.,-tyre.pose[0].cos() as f64,-tyre.pose[0].sin() as f64);
            let patch = tyre.at + tyre.turn.rotate(down) * (RALLY.radius*(1.-crush));
            assert!((patch-wheel.at).length()<0.0001,"{tick}: {patch:?} vs {:?}",wheel.at);
            if wheel.load == 0. {
                assert_eq!(crush,0.);
                assert_eq!(tyre.pose[1],0.);
                lifted |= tick>=300;
            }
        }
        transfer |= (250..295).contains(&tick) && wheels[0].pose[2]>wheels[2].pose[2]+0.012;
    }
    assert!(transfer && lifted);
}

#[test]
fn highway_shoulder_vibrates_only_under_a_rolling_tyre() {
    let roads = &LAND.built().unwrap().roads;
    let spot = roads.nearest_drivable(highway::DEPARTURE, 165_f64.to_radians(), 30.).unwrap();
    let mut w = Wheels::free_drive(&*LAND, None);
    w.near.look(w.car.pos, &*LAND);
    let sample = |along, off| {
        let (centre, heading) = roads.along(spot.way, along);
        let (s,c) = guns_core::math::sin_cos(heading);
        let p = [centre[0]+c*off, centre[1]-s*off];
        (p, w.near.footing(p, w.car.pos.y, &*LAND, None))
    };
    // The old 20 m sample lies inside South Bay's driveway. Check that
    // side is quiet, then test both intact shoulders between the mouths.
    let (p, entry) = sample(20., 4.14);
    assert!(FUEL_STOPS[0].paved(p));
    assert_eq!(entry.rough, sample(20., 1.825).1.rough);
    assert!(sample(20., -4.14).1.rough > 4. * entry.rough);
    assert!(!FUEL_STOPS[0].paved(sample(32., 4.14).0));
    let footing = |off| sample(32., off).1;
    let lane = footing(1.825);
    let edge = footing(4.14);
    assert!(edge.rough > 4. * lane.rough);
    assert_eq!(edge.grip, lane.grip);
    assert_eq!(footing(4.6).rough, lane.rough);
    assert_eq!(footing(-4.14).rough, edge.rough);

    // Run the live suspension on a level strip to isolate texture from slope and wheel slip.
    let pass = |speed: f64, rough: f64| {
        let mut car = Car::new(&PICKUP, [0.,0.], 0., 0.);
        car.vel = car.att.forward() * speed;
        for _ in 0..30 {
            car.step(&Pedals::default(), &|x,_| Footing {
                rough: if x > 0. { rough } else { lane.rough },
                ..Footing::paved(0., guns_core::v3(0.,1.,0.))
            });
        }
        car
    };
    let quiet = pass(15.,lane.rough);
    let parked = pass(0.,edge.rough);
    w.car = pass(15.,edge.rough);
    assert!(parked.wheels.iter().all(|wheel| wheel.vibration < 0.01));
    assert!(quiet.wheels.iter().all(|wheel| wheel.vibration == 0.));
    assert_eq!(w.car.wheels[0].vibration, 0.);
    assert!(w.car.wheels[1].vibration > 0.2);
    assert!((w.car.wheels[1].press - quiet.wheels[1].press).abs() > 0.0001);
    assert!(w.rumble()[1] > 0.05);
    for tyre in &mut w.car.wheels { tyre.vibration=1.; tyre.slips=0.; }
    assert_eq!(w.rumble(),[0.,0.10]);
    w.car.wheels[0].vibration=0.;
    assert_eq!(w.rumble(),[0.,0.26]);
    w.car.wheels[1].slips=10.;
    assert_eq!(w.rumble(),[0.,0.35]);
}

#[test]
fn pickup_gauges_read_engine_rpm_and_miles_per_hour_in_the_drivers_pane() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    w.inside = true;
    for tick in 0..360 {
        w.read(&DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.,0.85], ..Default::default() }, &*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        if tick % 12 != 0 { continue; }
        let parts = w.bodies_for(0);
        let needles: Vec<_> = parts.iter().filter(|b| b.shape == Shape::Needle).collect();
        assert_eq!(needles.len(),2);
        for (needle,reading) in needles.iter().zip([w.motor.revs*60./5000.,w.car.speed().abs()/(100.*0.44704)]) {
            let dir = needle.turn.up();
            let angle = guns_core::math::atan2(-dir.dot(w.car.att.right()),dir.dot(w.car.att.up()));
            let expected = 125.-250.*reading.clamp(0.,1.);
            assert!((angle.to_degrees() - expected).abs() < 0.1,"tick {tick}: {} vs {expected}",angle.to_degrees());
        }
    }
    assert!(w.car.speed()>5.);
    w.hands.back = true;
    let reverse = w.bodies_for(0);
    let bars = reverse.iter().filter(|b| b.shape == Shape::WorksSegment && b.scale == 1.);
    assert_eq!(bars.count(),2);
    assert!(!w.bodies_for(1).iter().any(|b| matches!(b.shape,Shape::Needle|Shape::WorksSegment|Shape::TruckCab)));
}

#[test]
fn works_instruments_belong_to_the_driver_and_follow_the_motor() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    for _ in 0..2 { w.change(&*LAND); }
    w.inside = true;
    let local = |s| matches!(s, Shape::WorksBinnacle | Shape::WorksSegment | Shape::WorksRim |
        Shape::WorksPointer | Shape::WorksTrim);
    assert!(!w.bodies_for(1).iter().any(|b| local(b.shape)));
    let parts = w.bodies_for(0);
    for shape in [Shape::WorksBinnacle,Shape::WorksTrim,Shape::WorksRim] {
        assert_eq!(parts.iter().filter(|b| b.shape == shape).count(),1);
    }
    let bars = |w:&Wheels| w.bodies_for(0).iter().filter(|b| b.shape == Shape::WorksSegment).count();
    assert_eq!(bars(&w),2);
    w.motor.revs = 118.;
    assert_eq!(bars(&w),7);
    w.motor.revs = 15.;
    w.hands.back = true;
    let reverse = w.bodies_for(0);
    assert_eq!(bars(&w),2);
    assert!(reverse.iter().filter(|b| b.shape==Shape::WorksSegment)
        .all(|b| (b.at-w.car.floor()).dot(w.car.att.right()) <= -0.359));
    w.hands.back = false;
    assert!(w.bodies_for(0).iter().filter(|b| b.shape == Shape::RallyCar).all(|b| b.pose[0] == 0.));
    let mut shifted = false;
    let mut turned = false;
    for k in 0..540 {
        w.read(&DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.,0.88],
            left:[if k>480 {0.5} else {0.},0.], ..Default::default() }, &*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        if k%12 != 0 { continue; }
        let parts = w.bodies_for(0);
        let rim = parts.iter().find(|b| b.shape==Shape::WorksRim).unwrap();
        turned |= rim.turn.right().dot(w.car.att.right()) < 0.98;
        let pointers: Vec<_> = parts.iter().filter(|b| b.shape==Shape::WorksPointer).collect();
        assert_eq!(pointers.len(),2);
        for (b,fraction) in pointers.iter().zip([w.motor.revs*60./8000., w.car.vel.length()/(140.*0.44704)]) {
            let degrees = 125.-250.*fraction.clamp(0.,1.);
            let dir = b.turn.up();
            let angle = guns_core::math::atan2(-dir.dot(w.car.att.right()),dir.dot(w.car.att.up()));
            assert!((angle.to_degrees()-degrees).abs()<0.1);
        }
        shifted |= parts.iter().filter(|b| b.shape == Shape::WorksSegment && b.scale == 1.).count() == 5;
    }
    assert!(shifted && turned);
    w.inside = false;
    assert!(!w.bodies_for(0).iter().any(|b| local(b.shape)));
}

#[test]
fn northline_has_six_gears_clear_driver_vision_and_loaded_road_tyres() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..4 { w.change(&*LAND); }
    assert_eq!(w.which,Which::Coupe);
    for _ in 0..120 { w.tick(&*LAND,None,&[]); }
    w.inside=true;
    w.car.vel=w.car.att.forward()*59.;
    for _ in 0..480 { w.follow(1.,DT); }
    w.car.pressure=0.75;
    for pane in 0..2 {
        let parts=w.bodies_for(pane);
        let here=w.car.floor();
        let local=|shape| parts.iter().filter(move |b| b.shape==shape && (b.at-here).length()<2.6);
        for part in [Shape::Fastback,Shape::NorthSides,Shape::NorthTrim,Shape::NorthCab,Shape::NorthTail,Shape::NorthNose] {
            assert_eq!(local(part).count(),1);
        }
        assert_eq!(local(Shape::NorthGlass).count(),pane);
        assert_eq!(local(Shape::Driver).count(),pane);
        assert_eq!(local(Shape::WorksPointer).count(),2*(1-pane));
        assert_eq!(local(Shape::WorksSegment).filter(|b| b.scale==1.).count(),6*(1-pane));
        assert_eq!(local(Shape::NorthTail).next().unwrap().pose[2],-0.75);
        assert_eq!(local(Shape::NorthTail).next().unwrap().pose[0],0.);
        assert_eq!(local(Shape::NorthWheel).count(),4);
        for wheel in local(Shape::NorthWheel) {
            assert!(wheel.pose[2]>0. && wheel.pose[2]<=0.072);
            assert!(local(Shape::RallyCaliper).any(|c|c.at==wheel.at));
        }
    }
    w.hands.back=true;
    let bodies=w.bodies_for(0);
    assert!(bodies.iter().any(|b|b.shape==Shape::NorthTail && b.pose[0]==1.));
}

#[test]
fn tourer_has_six_gears_clear_driver_vision_and_loaded_road_tyres() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    w.change(&*LAND);
    assert_eq!(w.which,Which::Tourer);
    for _ in 0..120 { w.tick(&*LAND,None,&[]); }
    w.inside=true;
    w.car.vel=w.car.att.forward()*59.;
    for _ in 0..480 { w.follow(1.,DT); }
    w.car.pressure=0.75;
    for pane in 0..2 {
        let parts=w.bodies_for(pane);
        let here=w.car.floor();
        let local=|shape| parts.iter().filter(move |b| b.shape==shape && (b.at-here).length()<2.6);
        for part in [Shape::Estate,Shape::TourSides,Shape::TourArches,Shape::TourTrim,Shape::TourCab,Shape::TourTail,Shape::TourNose] {
            assert_eq!(local(part).count(),1);
        }
        assert_eq!(local(Shape::RallyCab).count(),0);
        assert_eq!(local(Shape::TourGlass).count(),pane);
        assert_eq!(local(Shape::Driver).count(),pane);
        assert_eq!(local(Shape::WorksPointer).count(),2*(1-pane));
        assert_eq!(local(Shape::WorksSegment).filter(|b| b.scale==1.).count(),6*(1-pane));
        assert_eq!(local(Shape::TourTail).next().unwrap().pose[2],-0.75);
        assert_eq!(local(Shape::TourTail).next().unwrap().pose[0],0.);
        assert_eq!(local(Shape::TourWheel).count(),4);
        for wheel in local(Shape::TourWheel) {
            assert!(wheel.pose[2]>0. && wheel.pose[2]<=0.079);
            assert!(local(Shape::RallyCaliper).any(|c|c.at==wheel.at));
        }
    }
    w.hands.back=true;
    let bodies=w.bodies_for(0);
    assert!(bodies.iter().any(|b|b.shape==Shape::TourTail && b.pose[0]==1.));
}

#[test]
fn race_gloves_follow_the_rim_from_either_seat_or_trackside() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND, None);
    for _ in 0..6 {
        if matches!(w.which, Which::Rally | Which::Buggy | Which::Kart) {
            w.inside = true;
            for steer in [-1., 1.] {
                for _ in 0..120 {
                    w.read(&DeviceInput { device: Device::Pad as u32, pads: 1, left:[steer,0.], ..Default::default() }, &*LAND);
                    w.tick(&*LAND,None,&[]);
                }
                w.follow(1.,DT);
                for pane in 0..=1 {
                    let parts = w.bodies_for(pane);
                    let rim = parts.iter().find(|b| matches!(b.shape,Shape::WorksRim|Shape::HandWheel)).unwrap();
                    let radius = if rim.shape==Shape::WorksRim { 0.186 } else { 0.19 } * f64::from(rim.scale);
                    assert!(rim.turn.right().dot(w.car.att.right()) > 0.3);
                    assert!(rim.turn.right().dot(w.car.att.up()) * f64::from(steer) < -0.3);
                    let count = |shape| parts.iter().filter(|b| b.shape==shape).count();
                    assert_eq!(count(Shape::Racer),pane);
                    assert_eq!(count(Shape::RaceSleeve),2*pane);
                    assert_eq!(count(Shape::RaceCuff),2);
                    for (h,shape) in [(-1.,Shape::LeftGlove),(1.,Shape::RightGlove)] {
                        assert_eq!(count(shape),1);
                        let glove = parts.iter().find(|b| b.shape==shape).unwrap();
                        assert!((glove.at-rim.at-rim.turn.right()*(h*radius)).length()<1e-5);
                        assert!(glove.turn.up().dot(rim.turn.up())>0.99999);
                        assert!(glove.turn.forward().dot(rim.turn.forward())>0.89);
                        let wrist = glove.at-glove.turn.forward()*0.064;
                        assert!(parts.iter().filter(|b| b.shape==Shape::RaceCuff).any(|b|
                            (b.at+b.turn.forward()*f64::from(b.scale)-wrist).length()<1e-5));
                    }
                }
            }
        }
        w.change(&*LAND);
    }
}

#[test]
fn drive_behind_the_tank_but_stop_at_the_cab() {
    for f in FUEL_STOPS {
        let mut w = Wheels::free_drive(&*LAND, None);
        for (along, hit) in [(-3.7, false), (5.4, true)] {
            w.stand(f.point(28., along), guns_core::units::deg(f.heading_deg - 90.), &*LAND);
            w.car.vel = w.car.att.forward() * 6.;
            for _ in 0..300 {
                w.go(&Pedals { go: 0.45, ..Default::default() }, &*LAND, None, &[]);
                if w.knock.0 > 0. || f.local([w.car.pos.x, w.car.pos.z])[0] < 21.8 { break; }
            }
            let [x, z] = f.local([w.car.pos.x, w.car.pos.z]);
            assert_eq!(w.knock.0 > 0., hit, "{} ({x}, {z})", f.name);
            assert!(if hit { x > 24. } else { x < 23. }, "{} ({x}, {z})", f.name);
        }
    }
}

#[test]
fn gravel_guards_follow_airspeed_and_loaded_tread_without_changing_the_lights() {
    use guns_render::guns_life::Shape;
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..2 { w.change(&*LAND); }
    let read = |w:&Wheels| {
        let parts = w.bodies();
        let panel = |shape| parts.iter().find(|b| b.shape==shape && (b.at-w.car.pos).length()<1.5).unwrap().pose;
        assert_eq!(panel(Shape::RallyCar)[2],-(w.car.pressure as f32));
        panel(Shape::RallySkins)
    };
    for tick in 0..360 {
        w.read(&DeviceInput { device:Device::Pad as u32,pads:1,triggers:[0.,1.],..Default::default() },&*LAND);
        w.tick(&*LAND,None,&[]);
        w.follow(1.,DT);
        if tick == 0 { assert!(read(&w)[0] < 0.01); }
    }
    for tyre in &mut w.car.wheels { tyre.loose = 0.; }
    let wind = read(&w);
    assert!(wind[0] > 0.12 && wind[0] == wind[2]);
    for tyre in &mut w.car.wheels[2..] { tyre.loose = 1.; }
    let spray = read(&w);
    assert!(spray[0]==wind[0] && spray[2]>wind[2] && spray[2]<=0.60);
    for tyre in &mut w.car.wheels[2..] { tyre.rim_speed = 0.; }
    assert_eq!(read(&w),wind);
}

#[test]
fn both_rally_drivers_can_balance_the_pedals_independently() {
    let mut w = Wheels::free_drive(&*LAND, None);
    w.meet(std::array::from_fn(|i| i < 2), &*LAND);
    let mut pads = std::array::from_fn(|_| None);
    let pad = |triggers| DeviceInput { device: Device::Pad as u32, triggers, ..Default::default() };
    pads[1] = Some(DeviceInput { pressed: button::Y, ..pad([0.,0.]) });
    w.read_all(&pads,1920.,None,&*LAND,DT);
    w.tick(&*LAND, None, &[]);
    for _ in 0..2 { w.change(&*LAND); }
    assert_eq!((w.which,w.companion().unwrap().which),(Which::Rally,Which::Rally));
    for (a,b,ticks) in [([0.,1.],[0.,1.],132),([0.4,0.6],[0.6,0.6],12),([1.,1.],[0.,0.8],24)] {
        pads[0] = Some(pad(a));
        pads[1] = Some(pad(b));
        w.read_all(&pads,1920.,None,&*LAND,DT);
        for _ in 0..ticks { w.tick(&*LAND,None,&[]); }
        for (car,[brake,gas]) in [(&w.car,a),(&w.companion().unwrap().car,b)] {
            println!("speed {:.2} push {:.2} brake {:.2}",car.speed(),car.push,car.pressure);
            assert!(car.speed()>4.);
            assert!((car.pressure-f64::from(brake)).abs()<1e-5);
            let target = if brake == 1. { 0. } else { f64::from(gas) };
            assert!((car.push-target).abs()<1e-5);
        }
    }
    w.rest();
    for mut hands in [w.hands,w.companion().unwrap().hands] {
        let p = hands.pedals(12.);
        assert_eq!((p.go,p.brake),(0.,0.));
    }
}

#[test]
fn both_drivers_get_the_controls_in_words_on_their_own_pause_page() {
    for seat in 0..2 {
        let mut app = App::new(Box::new(LAND.clone()), b"begun yes\nover alaska-drive\n", false);
        let screen = (1920,1080);
        app.set_shape(screen);
        let pad = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
        let pair = [Held { id: 1, model: 1, input: pad }, Held { id: 2, model: guns_core::UNSURE, input: pad }];
        app.advance_all(0., &pair[..1]);
        app.fly_to(Go::Drive, &pad);
        let press = |app: &mut App, time, player: usize, key| {
            let mut held = pair;
            held[player].input.buttons = key;
            held[player].input.pressed = key;
            app.advance_all(time, &held);
            app.advance_all(time+0.02, &pair);
        };
        press(&mut app, 0.05, 1, button::A);
        assert_eq!(app.panes(),2);
        press(&mut app, 0.10, seat, button::OPTIONS);
        assert_eq!(app.page(), guns_app::Page::Paused);
        assert_eq!(app.chooser(),seat);
        assert_eq!(app.diagram_view().by_place,seat == 1);
        let guide = app.overlay(screen);
        assert!(!guide.is_empty());
        for word in ["GO", "BRAKE", "STEER", "HANDBRAKE", "CAR", "HORN", "VIEW", "LOOK"] {
            assert!(guide.labels().iter().any(|(label, _)| label.as_str() == guns_app::words::shown(word)), "seat {seat}: {word}: {:?}", guide.labels());
        }
        press(&mut app, 0.15, seat, button::OPTIONS);
        assert_eq!(app.page(), guns_app::Page::Flying);
        assert_eq!(app.diagram_view().alpha,0.);
    }
}

#[test]
fn stop_in_the_outside_bay_beside_each_tanker() {
    for (i, f) in FUEL_STOPS.into_iter().enumerate() {
        let mut w = Wheels::free_drive(&*LAND, None);
        let h = guns_core::units::deg(f.heading_deg);
        let start = f.point(19., -13.);
        let stop = w.explore.manifest.target(start).unwrap();
        assert_eq!(stop.at, f.point(19., 0.));
        w.stand(start, h, &*LAND);
        w.explore.fuel = 0.25;
        let mut driver = Guest::new(Device::Pad, vec![start, f.point(19., -7.), stop.at], 3.);
        for _ in 0..900 {
            w.read(&driver.input(&w), &*LAND);
            for _ in 0..2 {
                w.tick(&*LAND, None, &[]);
                assert_eq!(w.knock.0, 0., "contact beside tanker at {}", f.name);
            }
            if w.explore.manifest.loaded() { break; }
        }
        assert_eq!(w.explore.manifest.encode(), (0, i+1), "{}", f.name);
        assert!(w.explore.fuel > 0.9 && f.in_bay([w.car.pos.x, w.car.pos.z]));
    }
}

#[test]
fn enter_load_and_leave_each_forecourt_by_road() {
    for f in FUEL_STOPS {
        let mut w=Wheels::free_drive(&*LAND,None);
        let h=guns_core::units::deg(f.heading_deg);
        let lane=if f.id=="south-bay" {2.} else {1.};
        w.stand(f.point(lane,-32.),h,&*LAND);
        w.explore.fuel=0.3;
        for leaving in [false,true] {
            let points=if leaving {
                [(13.,0.),(13.,8.),(11.,13.),(5.,19.),(lane,26.),(lane,34.)]
            } else {
                [(lane,-32.),(lane,-26.),(5.,-19.),(11.,-13.),(13.,-8.),(13.,0.)]
            };
            let mut driver=Guest::new(Device::Pad,points.map(|(x,z)|f.point(x,z)).to_vec(),5.);
            for _ in 0..1200 {
                w.read(&driver.input(&w),&*LAND);
                for _ in 0..2 {
                    w.tick(&*LAND,None,&[]);
                    let p=[w.car.pos.x,w.car.pos.z];
                    assert_eq!(w.knock.0,0.,"{} contact at {:?}",f.name,f.local(p));
                    for tyre in &w.car.wheels {
                        if tyre.load<=0. {continue;}
                        let q=[tyre.at.x,tyre.at.z];
                        let foot=w.near.footing(q,tyre.at.y,&*LAND,None);
                        let road = w.near.road(q);
                        let gravel = road.is_some_and(|i|
                            LAND.built().unwrap().roads.ways[i].surface==guns_render::guns_world::roads::Surface::Gravel);
                        // The surveyed gravel approach has packed tracks, a loose fringe and
                        // a bevel blending onto the apron. Bare ground must never pass this test.
                        let on_route = road.is_some() || f.paved(q);
                        let grip = if gravel {
                            (0.595..=0.76).contains(&foot.grip) || (f.paved(q) && (0.595..=1.).contains(&foot.grip))
                        } else { foot.grip > 0.95 };
                        assert!(on_route && grip,
                            "{} tyre off route at {:?} grip {}",f.name,f.local(q),foot.grip);
                    }
                }
                if leaving && driver.is_there() || !leaving && w.explore.manifest.loaded() {break;}
            }
            let p=[w.car.pos.x,w.car.pos.z];
            if leaving {
                assert!(f.local(p)[1]>28. && w.near.road(p).is_some(),"{} exit {:?}",f.name,f.local(p));
            } else {
                assert!(f.in_bay(p) && w.explore.manifest.loaded() && w.explore.fuel>0.9,
                    "{} pump {:?} fuel {}",f.name,f.local(p),w.explore.fuel);
            }
        }
    }
}

#[test]
fn low_fog_moves_smoothly_and_clears_above_the_valley() {
    let mut w = Wheels::free_drive(&*LAND,None);
    w.sky.phase = 2.55;
    let sight = |x, h| w.conditions_at(&*LAND,guns_core::v3(x,h,-38_546.)).unwrap().weather.visibility;
    let mut last = sight(0.,10.);
    let mut range = [last,last];
    for x in 1..5000 {
        let now = sight(f64::from(x),10.);
        assert!((last-now).abs() < 80.);
        range = [range[0].min(now),range[1].max(now)];
        last = now;
    }
    assert!(range[0] < 1000. && range[1] > 2500.);
    assert!(sight(0.,500.) > 20_000.);
}

#[test]
fn events_coast_races_and_approaches() {
    let roads = &LAND.built().unwrap().roads;
    for (i,from) in [7,9,15,20,3,10,16,26].into_iter().enumerate() {
        let mut w = Wheels::free_drive(&*LAND, None);
        press(&mut w, button::UP);
        for _ in 0..3 { press(&mut w, button::RB); }
        for _ in 0..i { press(&mut w, button::RIGHT); }
        press(&mut w, button::A);
        assert_eq!(w.explore.map_view, MapView::Mini,"event {i}");
        if i>=4 {
            assert!(w.road_distance().is_some(), "event {i} has no road");
            if i==4 || i==6 {
                let places=by_road(roads,highway::SPINE[from-1].0,highway::SPINE[from+1].0);
                let mut guest=Guest::new(Device::Pad,places,24.);
                for step in 0..100_000 {
                    w.read(&guest.input(&w), &*LAND);
                    w.tick(&*LAND,None,&[]);
                    if step%120==0 && w.snapshot().roadside[i-4]>0 { break; }
                }
                let save=DriveSave::read(w.snapshot().write().as_bytes());
                eprintln!("event {i} speed {} mph at {:?}", save.roadside[i-4],w.car.pos);
                assert!(save.roadside[i-4]>0,"missed speed gate {i}");
                assert_eq!(Wheels::free_drive(&*LAND,Some(&save)).snapshot().roadside,save.roadside);
            }
            continue;
        }
        let mut places=by_road(roads, highway::SPINE[from-1].0,highway::SPINE[[11,13,19,23][i]].0);
        let first=places.iter().enumerate().min_by_key(|(_,p)| {
            (sq(p[0]-w.car.pos.x)+sq(p[1]-w.car.pos.z)) as u64
        }).unwrap().0;
        let mut guest=Guest::new(Device::Pad,places.split_off(first),21.);
        for step in 0..150_000 {
            w.read(&guest.input(&w), &*LAND);
            w.tick(&*LAND,None,&[]);
            if step%120==0 && w.snapshot().event_times[i]>0 { break; }
        }
        let save=DriveSave::read(w.snapshot().write().as_bytes());
        eprintln!("event {i} result {} at {:?}",save.event_times[i],w.car.pos);
        assert!(save.event_times[i]>0,"missed race {i}");
        assert_eq!(save.best,[0;4]);
        assert_eq!(Wheels::free_drive(&*LAND,Some(&save)).snapshot().event_times,save.event_times);
    }
}

#[test]
fn events_rally_handbrake_pass_on_both_signed_bends() {
    for (index,n) in [(5,10),(7,26)] {
        let mut w=Wheels::free_drive(&*LAND,None);
        for _ in 0..8 {
            if w.which==Which::Rally { break; }
            w.change(&*LAND);
        }
        assert_eq!(w.which,Which::Rally);
        press(&mut w,button::UP);
        for _ in 0..3 {press(&mut w,button::RB);}
        for _ in 0..index {press(&mut w,button::RIGHT);}
        press(&mut w,button::A);
        let places=by_road(&LAND.built().unwrap().roads,highway::SPINE[n-1].0,highway::SPINE[n+1].0);
        let mut guest=Guest::new(Device::Pad,places,21.);
        let mut start=None;
        let mut peak=0;
        for tick in 0..100_000 {
            let mut pad=guest.input(&w);
            if let Some(m)=w.drift_metres(0) {
                peak=peak.max(m);
                let elapsed=tick-*start.get_or_insert(tick);
                if elapsed<48 {
                    pad.left[0]=0.68;
                    pad.buttons=button::A;
                }
            } else if start.is_some() { break; }
            w.read(&pad,&*LAND);
            w.tick(&*LAND,None,&[]);
        }
        let score=w.snapshot().roadside[index-4];
        eprintln!("drift {index} start {start:?}, peak {peak}, score {score}, speed {} at {:?}",w.car.speed(),w.car.pos);
        assert!(score>=5 && w.car.speed()>8.);
    }
}

#[test]
fn electric_variants_cycle_save_charge_and_restore_the_drivers_seat() {
    let mut w = Wheels::free_drive(&*LAND,None);
    for _ in 0..5 { press(&mut w,button::Y); }
    assert_eq!(w.which,Which::Kart);
    w.car.charge=0.463;
    for which in [Which::Arc,Which::Flux,Which::Jade] {
        press(&mut w,button::Y);
        assert_eq!(w.which,which);
        let saved = DriveSave::read(w.snapshot().write().as_bytes());
        let mut back = Wheels::free_drive(&*LAND,Some(&saved));
        assert_eq!(back.which,which);
        assert_eq!(back.car.charge,0.463);
        assert!(back.car.electrified());
        assert_eq!(back.motor.gear(),1);
        assert_eq!(back.motor.revs,0.);
        let station = FUEL_STOPS[2];
        back.stand(station.point(13.,0.),guns_core::units::deg(station.heading_deg),&*LAND);
        assert_eq!(back.car.charge,0.463);
        for _ in 0..120 { back.go(&Pedals::default(),&*LAND,None,&[]); }
        assert!((0.63..0.65).contains(&back.car.charge) && back.explore.refuelling);
        back.inside=true;
        assert!(back.bodies_for(0).iter().any(|b| b.shape==guns_render::guns_life::Shape::WorksBinnacle));
    }
    press(&mut w,button::Y);
    assert_eq!(w.which,Which::Odyssey);
    press(&mut w,button::Y);
    assert_eq!(w.which,Which::Tug);
    press(&mut w,button::Y);
    assert_eq!(w.which,Which::Snowmobile);
    press(&mut w,button::Y);
    assert_eq!(w.which,Which::Truck);
    assert_eq!(DriveSave::read(b"drive-car rally 0.4 0.1\n").charge,1.);
}

#[test]
fn jade_lights_follow_the_driver_in_both_views() {
    use guns_render::guns_life::Shape;
    let mut w=Wheels::free_drive(&*LAND,None);
    for _ in 0..8 { w.change(&*LAND); }
    assert_eq!(w.which,Which::Jade);
    w.add_second_player(&*LAND);
    for back in [false,true] {
        w.hands.back=back;
        w.car.pressure=0.75;
        for pane in 0..2 {
            let parts=w.bodies_for(pane);
            let here=w.car.floor();
            let local=|shape| parts.iter().filter(move |b| b.shape==shape && (b.at-here).length()<2.6);
            for part in [Shape::JadeNose,Shape::JadeTail,Shape::JadeTrim] {
                assert_eq!(local(part).count(),1);
            }
            for part in [Shape::TourNose,Shape::TourTail,Shape::TourTrim] {
                assert_eq!(local(part).count(),0);
            }
            let tail=local(Shape::JadeTail).next().unwrap();
            assert_eq!(tail.pose[2],-0.75);
            assert_eq!(tail.pose[0],if back {1.} else {0.});
        }
    }
}

#[test]
fn flag_book_guides_from_here_without_moving_either_driver() {
    for row in 0..3 {
        let mut w = Wheels::free_drive(&*LAND,None);
        w.add_second_player(&*LAND);
        let before = w.positions();
        let partner = w.road_distances()[1];
        for b in [button::UP,button::RB,button::RB].into_iter()
            .chain(std::iter::repeat_n(button::RIGHT,3+row)).chain([button::A]) {
            press(&mut w,b);
        }
        assert_eq!(w.explore.map_view,MapView::Mini,"run {row}");
        assert_eq!(w.positions(),before);
        assert_eq!(w.road_distances()[1],partner);
        assert!(w.road_distance().is_some_and(|d| d>35.),"run {row}");
    }
}

#[test]
fn free_drive_hatcher_tap_survives_refresh_and_stops_on_pause() {
    let plan=guns_app::course::find("hatcher-pass").unwrap();
    let line=guns_app::course::Course::lay(&plan,&*LAND).unwrap().line;
    let (at,heading)=line.at(80.);
    let pad=DeviceInput{device:Device::Pad as u32,pads:1,..Default::default()};
    for pause in [false,true] {
        let mut w=Wheels::free_drive(&*LAND,None);
        for _ in 0..2 { w.change(&*LAND); }
        assert_eq!(w.which,Which::Rally);
        w.stand(at,heading,&*LAND);
        w.car.vel=w.car.att.forward()*18.;
        let mut app=App::new(Box::new(LAND.clone()),b"begun yes\nover alaska-drive\n",false);
        app.advance(0.,&pad);
        app.drive(w);
        let mut locked=0;
        for frame in 1..=55 {
            let turn=(30..45).contains(&frame);
            if pause && frame==31 {
                app.pause();
                app.resume();
            }
            app.advance(f64::from(frame)/50.,&DeviceInput{
                left:[if turn {0.72} else {0.},0.],
                pressed:if frame==30 {button::A} else {0},..pad});
            let car=&app.driving().unwrap().car;
            if frame>=30 && car.wheels[2..].iter().all(|w|w.rim_speed==0.) { locked+=1; }
        }
        let car=&app.driving().unwrap().car;
        println!("Hatcher free drive paused {pause}, locked {locked} frames, exit {:.2}",car.speed());
        assert!(car.wheels[2..].iter().all(|w|w.rim_speed>0.));
        assert!(if pause {locked==0} else {locked>0});
    }
}

#[test]
fn odyssey_runs_on_shared_ground_and_keeps_the_second_car() {
    use guns_render::guns_life::Shape;
    for late in [false,true] {
        let mut w = Wheels::free_drive(&*LAND,None);
        if !late { w.add_second_player(&*LAND); }
        press(&mut w,button::UP);
        for _ in 0..3 { press(&mut w,button::RB); }
        for _ in 0..8 { press(&mut w,button::RIGHT); }
        press(&mut w,button::A);
        assert_eq!(w.which,Which::Odyssey);
        if late { w.add_second_player(&*LAND); }
        assert_eq!(w.panes(),2);
        assert_eq!(w.companion().unwrap().which,Which::Tourer);
        assert!((w.companion().unwrap().car.pos-w.car.pos).length()<5.);
        assert_eq!(DriveSave::read(w.snapshot().write().as_bytes()).which,Which::Odyssey);
        let rides = |w: &Wheels, eye| w.corridor_bodies(eye, &*LAND).into_iter()
            .filter(|b| b.shape == Shape::OdysseySkywheel).map(|b| b.pose).collect::<Vec<_>>();
        let first = rides(&w, w.car.pos);
        assert_eq!(first.len(), 2);
        assert_eq!(first, rides(&w, w.companion().unwrap().car.pos));
        let clock = w.time;
        w.time += 11.;
        let later = rides(&w, w.car.pos);
        assert!((later[0][0] - first[0][0] - std::f32::consts::FRAC_PI_2).abs() < 0.001);
        assert!(later[1][0] > later[0][0]);
        w.time = clock;
        for pressure in [0., 0.85, 0.] {
            w.car.pressure = pressure;
            for pane in 0..2 {
                let bodies = w.bodies_for(pane);
                let shell = bodies.iter().find(|b| b.shape == Shape::Odyssey).unwrap();
                assert_eq!(shell.pose[2], -(pressure as f32));
                assert_eq!(bodies.iter().find(|b| b.shape == Shape::Estate).unwrap().pose[2], 0.);
            }
        }
        let start = w.car.pos;
        for seat in 0..2 {
            let bodies = w.bodies_for(seat);
            assert_eq!(bodies.iter().filter(|b| b.shape==Shape::OdysseyWheel).count(),4);
            assert!(bodies.iter().any(|b|b.shape==Shape::Estate));
            assert!(bodies.iter().any(|b|b.shape==Shape::Odyssey));
        }
        for _ in 0..360 {
            w.read(&DeviceInput { device:Device::Pad as u32,pads:2,triggers:[0.,0.8],..Default::default() },&*LAND);
            w.tick(&*LAND,None,&[]);
            assert!(w.car.att.up().y>0.75, "unstable RC body {:?}",w.car);
        }
        assert!((w.car.pos-start).flat().length()>18.,"RC stopped at {:?}", w.car.pos);
        assert!(w.car.speed()>8. && w.car.speed()<14.5);
    }
}
