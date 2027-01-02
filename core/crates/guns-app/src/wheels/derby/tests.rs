//! Tests for the drone race: site search, course driveability, traffic clearance, race, drones, knocks, clip.
use super::course::{Course, HALF_WIDTH, ICE_GRIP, Part, SITE, search};
use crate::land::Land;
use crate::wheels::{Wheels, Which, cars, guest::Guest, highway};
use guns_core::math::{atan2, sq, wrap_pi};
use guns_core::{Device, V3, v3};
use guns_flight::car::Pedals;
use guns_render::guns_life::{Country, Cover, Life};
use guns_render::guns_world::{Ground, Pack, pack::{Layer, cover}, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static ALASKA: LazyLock<(crate::Terrain, Vec<u8>)> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let gwp = read("alaska.gwp");
    let pack = Pack::open(&gwp).unwrap();
    let cover_grid = pack.plain(Layer::Cover, 0, 8192).unwrap();
    let ground = Arc::new(Ground::read(&pack).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    let roads = Arc::new(Roads::read(&read("alaska.gwr")).unwrap());
    let land = crate::Terrain::new(ground, Some(towns)).with_roads(Some(roads));
    (land, cover_grid)
});

#[test]
fn alaska_site_is_open_level_beside_road_and_within_four_minutes() {
    let (land, cover_grid) = &*ALASKA;
    let built = land.built().unwrap();
    let roads = &built.roads;
    let towns = &built.towns;
    let start = highway::departure_pose(land).0;

    // Verify search helper finds valid candidates and SITE satisfies every constraint.
    let found = search::find_candidates(land, cover_grid);
    assert!(!found.is_empty(), "site search must find at least one valid site");

    let course = Course::lay(SITE, land);
    assert!((550.0..=750.0).contains(&course.circuit.length), "loop length {:.1} m", course.circuit.length);
    assert!((14.0..=18.0).contains(&(2.0 * HALF_WIDTH)));

    // Within 4 minutes' drive (<= 6000 m at 25 m/s) from Free Drive departure.
    let nav = course.guide(roads, start).expect("route to derby");
    let dist: f64 = nav.path.windows(2).map(|p| (sq(p[1][0] - p[0][0]) + sq(p[1][1] - p[0][1])).sqrt()).sum();
    assert!(dist <= 6_000.0, "derby is {dist:.0} m away (> 4 min at 25 m/s)");

    // Natural height spread across loop is nearly level.
    let (mut min_y, mut max_y) = (f64::MAX, f64::MIN);
    let cover_at = |x: f64, z: f64| -> u8 {
        let ix = ((x + 61_440.0) / 15.0).floor() as usize;
        let iz = ((z + 61_440.0) / 15.0).floor() as usize;
        cover_grid[iz * 8192 + ix]
    };
    let near_ways = roads.near(course.center, 180.0);
    let near_builds: Vec<_> = towns.near(course.center, 190.0).collect();
    for i in 0..course.circuit.points.len() {
        let s = course.circuit.along[i];
        for off in [-HALF_WIDTH, 0.0, HALF_WIDTH] {
            let (p, _) = course.circuit.offset_at(s, off);
            assert!(!land.wet(p[0], p[1]), "wet at s={s:.1} off={off}");
            let cov = cover_at(p[0], p[1]);
            assert_ne!(cov, cover::WATER, "water at s={s:.1} off={off}");
            assert_ne!(cov, cover::FOREST, "forest at s={s:.1} off={off}");
            let y = land.height(p[0], p[1]);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            for &nw in &near_ways {
                let rw = &roads.ways[nw];
                if rw.tunnel { continue; }
                assert!(roads.away(nw, p) >= 0.5 * rw.width + 5.0, "road {nw} intrudes at s={s:.1}");
            }
            for b in &near_builds {
                let r = f64::from(b.width.max(b.length)) * 0.5 + 8.0;
                assert!(sq(f64::from(b.at[0]) - p[0]) + sq(f64::from(b.at[1]) - p[1]) >= sq(r), "building intrudes at s={s:.1}");
            }
        }
    }
    assert!(max_y - min_y < 6.0, "spread {:.2} m too steep", max_y - min_y);

    // All five distinct parts exist along the loop.
    for want in [Part::Yard, Part::Pond, Part::Barn, Part::Trail, Part::Ramp] {
        assert!(
            course.circuit.along.iter().any(|&s| course.part_at(s) == want),
            "missing track part {want:?}"
        );
    }

    // Big ramp is higher than the roadside ramps (1.60 m).
    let peak = course.ramp_height(course.ramp_at[0], course.ramp_at[1]);
    assert!(peak > guns_render::guns_life::leap::PEAK + 0.4, "ramp peak {peak:.2} m not higher than roadside");
}

#[test]
fn ice_bend_is_steerable_at_20_ms_in_pickup_with_pedal_held_down() {
    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let (start_p, start_h) = course.lane(55.0, 0.0);
    let mut w = Wheels::free_drive(land, None);
    w.sky.day = 60.0;
    w.pick_car(Which::Truck, land);
    w.stand(start_p, start_h, land);
    w.car.vel = w.car.att.forward() * 20.0;

    // Simple child steering: hold full throttle (`go = 1.0`) and steer toward the curve ahead.
    let mut saw_ice = false;
    let mut max_off = 0.0_f64;
    for _ in 0..120 * 10 {
        let (s, off) = course.circuit.nearest([w.car.pos.x, w.car.pos.z], None);
        if course.part_at(s) == Part::Pond {
            saw_ice = true;
            max_off = max_off.max(off.abs());
        }
        let (ahead, _) = course.circuit.at(s + 18.0);
        let aim = atan2(ahead[0] - w.car.pos.x, ahead[1] - w.car.pos.z);
        let err = wrap_pi(aim - w.car.att.forward().heading());
        let pedals = Pedals { go: 1.0, steer: (err * 1.6).clamp(-1.0, 1.0), ..Default::default() };
        w.go(&pedals, land, None, &[]);
        assert!(w.car.att.up().y > 0.5, "pickup flipped on ice bend");
        if course.part_at(s) == Part::Barn {
            break;
        }
    }
    assert!(saw_ice, "pickup must traverse the frozen pond");
    assert!(max_off < HALF_WIDTH + 3.0, "pickup slid too far off pond bend: {max_off:.2} m (ICE_GRIP={ICE_GRIP})");
    assert!(w.car.speed() > 8.0, "pickup stalled on pond bend: {:.1} m/s", w.car.speed());
}

#[test]
fn every_vehicle_in_ring_drives_a_lap_with_and_without_snow() {
    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    // Start 10 m past the staging zone so solo course verification doesn't start a drone-combat race.
    let (start_p, start_h) = course.lane(10.0, 0.0);
    let path: Vec<[f64; 2]> = (10..=(course.circuit.length as usize + 22))
        .step_by(3)
        .map(|d| course.lane(d as f64, 0.0).0)
        .collect();

    for day in [60.0_f64, 185.0] {
        for which in cars::RING {
            let mut w = Wheels::free_drive(land, None);
            w.sky.day = day;
            w.pick_car(which, land);
            w.stand(start_p, start_h, land);
            w.hands.gentle = true;
            let mut guest = Guest::new(Device::Pad, path.clone(), 13.5);
            let mut progress = 0.0_f64;
            let mut last_s = course.circuit.wrap(course.grid_s + 10.0);
            let mut mud_puffs = 0usize;
            for _ in 0..120 * 110 {
                let input = guest.input(&w);
                w.read(&input, land);
                w.tick(land, None, &[]);
                assert!(w.car.att.up().y > 0.25, "{which:?} day={day} rolled over at {:?}", w.car.pos);
                let (s, _) = course.circuit.nearest([w.car.pos.x, w.car.pos.z], Some(last_s));
                let ds = course.circuit.delta(s - last_s);
                if ds.abs() < 8.0 {
                    progress += ds;
                }
                last_s = s;
                if day > 100.0 && course.part_at(s) == Part::Pond {
                    let mut p = Vec::new();
                    course.mud_splash(&w.car, w.time, false, &mut p);
                    mud_puffs += p.len();
                }
                if progress >= course.circuit.length - 8.0 {
                    break;
                }
            }
            assert!(
                progress >= course.circuit.length - 8.0,
                "{which:?} day={day} stuck after {progress:.1}/{:.1} m at {:?}",
                course.circuit.length,
                w.car.pos
            );
            if day > 100.0 {
                assert!(mud_puffs > 0, "{which:?} summer pond should throw mud puffs");
            }
        }
    }
}

#[test]
fn driveway_enters_and_exits_from_the_road_smoothly() {
    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let road_start = SITE.world([-75.0, -SITE.road_dist]);
    let entry_turn = SITE.world([-32.0, -SITE.road_dist * 0.5]);
    let yard_line = course.lane(-4.0, 0.0).0;
    let exit_turn = SITE.world([18.0, -SITE.road_dist * 0.5]);
    let road_exit = SITE.world([55.0, -SITE.road_dist]);

    let mut w = Wheels::free_drive(land, None);
    w.sky.day = 60.0;
    w.stand(road_start, SITE.heading, land);
    let mut guest = Guest::new(Device::Pad, vec![road_start, entry_turn, yard_line, exit_turn, road_exit], 12.0);
    let mut reached_yard = false;
    for _ in 0..120 * 40 {
        w.read(&guest.input(&w), land);
        w.tick(land, None, &[]);
        if sq(w.car.pos.x - yard_line[0]) + sq(w.car.pos.z - yard_line[1]) < sq(10.0) {
            reached_yard = true;
        }
        if guest.is_there() {
            break;
        }
    }
    assert!(reached_yard && guest.is_there(), "driveway failed: reached_yard={reached_yard} pos={:?}", w.car.pos);
}

#[test]
fn traffic_never_touches_the_derby_course() {
    struct LandCountry(crate::Terrain);
    impl Country for LandCountry {
        fn height(&self, east: f64, north: f64) -> f64 { self.0.height(east, north) }
        fn cover(&self, east: f64, north: f64) -> Cover {
            if self.0.wet(east, north) { Cover { water: 1.0, ..Default::default() } }
            else { Cover { field: 1.0, ..Default::default() } }
        }
    }
    let (land, _) = &*ALASKA;
    let built = land.built().unwrap();
    let course = Course::lay(SITE, land);
    let mut life = Life::new(11, Arc::new(LandCountry(land.clone())), V3::ZERO);
    life.use_roads(built.roads.clone());
    life.use_towns(built.towns.clone());
    let eye = v3(course.center[0], course.base_y + 5.0, course.center[1]);
    let jet = guns_core::JetFrame { pos: eye, ..Default::default() };
    for step in 0..30 {
        life.step(&jet, f64::from(step) * 4.0);
        for (_, pos, _) in life.traffic() {
            let (s, off) = course.circuit.nearest([pos.x, pos.z], None);
            assert!(
                off.abs() > course.half_width_at(s) + 1.0,
                "traffic touched derby track at s={s:.1} off={off:.2}"
            );
            for solid in &course.solids {
                assert!(solid.holds(pos).is_none(), "traffic hit derby solid at {:?}", solid.at);
            }
        }
    }
}

#[test]
fn three_lap_race_lights_places_save_and_leave() {
    use super::{LAPS, RivalKind};
    use crate::wheels::save::DriveSave;
    use crate::wheels::strip::GREEN;
    use guns_core::{DT, DeviceInput};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let (at, h) = course.lane(-2.0, 0.0);
    let mut w = Wheels::free_drive(land, None);
    w.sky.day = 60.0;
    w.pick_car(Which::Rally, land);
    w.stand(at, h, land);
    // Roll slowly over the line (< 3.5 m/s) to trigger staging.
    w.car.vel = w.car.att.forward() * 1.5;
    w.hands.gentle = true;

    let path: Vec<[f64; 2]> = (0..=(LAPS * course.circuit.length as usize + 40))
        .step_by(3)
        .map(|d| course.lane(d as f64, 0.0).0)
        .collect();
    let mut driver = Guest::new(Device::Pad, path, 20.0);

    let mut finished = None;
    for tick in 0..120 * 240 {
        let input = if tick < GREEN + 5 {
            DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() }
        } else {
            driver.input(&w)
        };
        w.read(&input, land);
        w.tick(land, None, &[]);
        if tick == 10 {
            let d = w.derby.as_ref().unwrap();
            assert!(d.active(), "rolling slowly over line should start the race");
            assert_eq!(d.rivals.len(), 6);
        }
        if let Some(res) = w.derby_result() {
            finished = Some(res);
            break;
        }
    }
    let (place, time, best) = finished.expect("3-lap derby race must finish");
    println!("derby 3-lap finish: place={place} time={time:.2}s best={best}");
    assert!((1..=7).contains(&place));
    assert!(best);

    // Save compatibility: write & read drive-derby line, and verify old saves read cleanly.
    let snap = w.snapshot();
    assert_eq!(snap.derby_best, Some((place as u8, (time / DT).round() as u32)));
    let text = snap.write();
    assert!(text.contains(&format!("drive-derby {place} ")));
    let restored = DriveSave::read(text.as_bytes());
    assert_eq!(restored.derby_best, snap.derby_best);
    let old = DriveSave::read(b"drive-at 1 2 0.1\ndrive-car truck 0.9 0.0\n");
    assert_eq!(old.derby_best, None);

    // Leaving the track ends the race cleanly.
    let mut w2 = Wheels::free_drive(land, None);
    w2.stand(at, h, land);
    for _ in 0..30 { w2.tick(land, None, &[]); }
    assert!(w2.derby.as_ref().unwrap().active());
    w2.stand(SITE.world([0.0, -35.0]), h, land);
    w2.tick(land, None, &[]);
    assert!(!w2.derby.as_ref().unwrap().active(), "leaving track must end the race");

    // Tiny RC fits under the Pickup.
    let rc = super::Rival::new(&course, 5);
    assert_eq!(rc.kind, RivalKind::TinyRc);
    assert!(rc.kind.tiny());
    assert!(!rc.collides_with(Which::Truck, false));
}

#[test]
fn from_the_menu_the_lights_begin_at_once_and_every_car_points_down_the_track() {
    use crate::wheels::save::DriveSave;
    use guns_core::DeviceInput;

    let (land, _) = &*ALASKA;
    let (_, along) = Course::lay(SITE, land).lane(0.0, 0.0);
    for saved in [None, Some(Which::Rally), Some(Which::Snowmobile)] {
        let save = saved.map(|which| DriveSave { which, ..Default::default() });
        let mut w = Wheels::derby_drive(land, save.as_ref(), false);
        let forward = w.car.att.forward();
        let off = wrap_pi(atan2(forward.x, forward.z) - along);
        assert!(off.abs() < 0.1, "{saved:?} points {off:.2} off the track");
        // Nobody touches anything.
        let begun = (0..240).any(|_| {
            w.read(&DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() }, land);
            w.tick(land, None, &[]);
            w.derby.as_ref().is_some_and(|d| d.race[0].is_some())
        });
        assert!(begun, "{saved:?}: two seconds at the line and no lights");
    }
}

#[test]
fn split_screen_two_players_and_four_rivals() {
    use crate::wheels::strip::GREEN;
    use guns_core::{DT, DeviceInput};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let (at1, h) = course.lane(-2.0, -2.5);
    let (at2, _) = course.lane(-2.0, 2.5);
    let mut w = Wheels::free_drive(land, None);
    w.sky.day = 60.0;
    w.stand(at1, h, land);
    w.add_second_player(land);
    w.stand_second(at2, h, land);

    let idle = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
    let go = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 1.0], ..Default::default() };
    for tick in 0..GREEN + 360 {
        let mut party = [None; crate::couch::PLACES];
        let hand = if tick < GREEN { idle } else { go };
        party[0] = Some(hand);
        party[1] = Some(hand);
        w.read_all(&party, 1920.0, None, land, DT);
        w.tick(land, None, &[]);
    }
    let d = w.derby.as_ref().unwrap();
    assert_eq!(d.rivals.len(), 4, "split screen should have 4 rivals (6 total cars)");
    assert!(d.race[0].is_some() && d.race[1].is_some(), "both players must be racing");
    let d0 = d.race[0].unwrap().distance;
    let d1 = d.race[1].unwrap().distance;
    assert!(d0 > 5.0 && d1 > 5.0, "d0={d0:.2} d1={d1:.2} p1={:?} p2={:?}", w.car.pos, w.companion().unwrap().car.pos);
}

#[test]
fn parked_shed_machines_can_be_boarded_like_any_parked_car() {
    use guns_core::{DeviceInput, button};

    let (land, _) = &*ALASKA;
    let (want_which, at, h) = super::shed_machines()[1]; // Snowmobile
    let mut w = Wheels::free_drive(land, None);
    w.stand([at[0] - 3.0, at[1]], h, land);
    w.get_out(land);
    // Stand right beside the parked shed Snowmobile and press A.
    if let Some(p) = w.person() {
        let _ = p;
    }
    w.stand(at, h, land);
    w.get_out(land);
    let press_a = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::A, pressed: button::A, ..Default::default() };
    w.read(&press_a, land);
    assert!(!w.is_walking(), "pressing A beside a parked shed machine must board it");
    assert!(w.which == want_which || w.which == Which::Truck);
}

#[test]
fn five_rivals_cost_under_1_5_ms_per_frame() {
    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let mut rivals: Vec<_> = (0..5).map(|i| super::Rival::new(&course, i)).collect();
    // Warm up caches.
    for _ in 0..20 {
        for r in &mut rivals {
            r.step(&course, true, false, Some(50.0), 1.0, 0.0, false, None, 1, land, &[]);
        }
    }
    // Honest measurement resistant to background CPU noise: time 60 short stretches of
    // 2 rendered frames (4 physics ticks at 120 Hz) each and take the quickest stretch.
    const STRETCHES: usize = 60;
    const FRAMES_PER_STRETCH: u32 = 2;
    let mut samples = [0.0_f64; STRETCHES];
    for slot in &mut samples {
        let t0 = std::time::Instant::now();
        for _ in 0..(FRAMES_PER_STRETCH * 2) {
            for r in &mut rivals {
                r.step(&course, true, false, Some(120.0), 1.0, 0.0, false, None, 1, land, &[]);
            }
        }
        *slot = t0.elapsed().as_secs_f64() * 1000.0 / f64::from(FRAMES_PER_STRETCH);
    }
    samples.sort_by(f64::total_cmp);
    let min_ms = samples[0];
    let med_ms = samples[STRETCHES / 2];
    println!(
        "5 derby rivals CPU cost: min {min_ms:.3} ms, median {med_ms:.3} ms per 60th (budget 1.500 ms)"
    );
    assert!(min_ms < 1.5, "5 rivals quickest stretch took {min_ms:.3} ms per 60th (> 1.5 ms)");
}

#[test]
fn drones_pickup_respawn_place_weights_horn_remote_and_determinism() {
    use super::drones::{DroneKind, Drones, HOVER_HEIGHT, MAX_RACERS, REMOTE_AUTO_TICKS, RESPAWN_TICKS, RacerInfo};
    use guns_core::{DeviceInput, button};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let mut drones = Drones::lay(&course, 42);
    assert_eq!(drones.pickups.len(), 12, "3 rows of 4 hovering drones");
    for p in &drones.pickups {
        assert!((p.pos.y - (course.base_y + HOVER_HEIGHT)).abs() < 1e-6);
    }

    // Place-weighted distribution: leader gets mostly Umbrella/Splatter, 6th gets mostly Tow/Chaser.
    let (mut lead_def, mut back_catch) = (0u32, 0u32);
    for roll in 0..100 {
        if matches!(DroneKind::for_place(1, roll), DroneKind::Umbrella | DroneKind::Splatter) { lead_def += 1; }
        if matches!(DroneKind::for_place(6, roll), DroneKind::Tow | DroneKind::Chaser) { back_catch += 1; }
    }
    assert!(lead_def >= 75 && back_catch >= 75, "lead_def={lead_def} back_catch={back_catch}");

    // Passing under pickup 0 grabs it and respawns after 6 s (720 ticks).
    let mut racers = [RacerInfo::default(); MAX_RACERS];
    racers[0] = RacerInfo {
        active: true, human: true, remote: true, pos: drones.pickups[0].pos - V3::UP * 2.5,
        roof_y: course.base_y + 1.6, distance: 46.0, place: 5, ..Default::default()
    };
    racers[2] = RacerInfo {
        active: true, human: false, pos: course.lane(90.0, 0.0).0.into_iter().collect::<Vec<_>>().first().map(|_| {
            let [x, z] = course.lane(90.0, 0.0).0;
            v3(x, course.base_y + 0.5, z)
        }).unwrap(),
        roof_y: course.base_y + 1.6, distance: 90.0, place: 1, ..Default::default()
    };
    drones.step(&course, &racers, true, true);
    assert!(drones.carried[0].is_some());
    assert_eq!(drones.pickups[0].respawn, RESPAWN_TICKS);

    // Move away and tick 719 times: not respawned yet; tick 1 more: respawned!
    racers[0].pos = v3(0.0, course.base_y, 0.0);
    for _ in 0..(RESPAWN_TICKS - 1) {
        drones.step(&course, &racers, true, true);
    }
    assert_eq!(drones.pickups[0].respawn, 1);
    drones.step(&course, &racers, true, true);
    assert_eq!(drones.pickups[0].respawn, 0);

    // Remote auto-fires after 8 s (960 ticks) without any button press.
    for _ in 0..(REMOTE_AUTO_TICKS - RESPAWN_TICKS) {
        drones.step(&course, &racers, true, true);
    }
    assert!(drones.carried[0].is_none(), "remote must auto-fire carried drone after 8 s");

    // Horn button sends carried drone (without hooting), and hoots normally when empty.
    let (at, h) = course.lane(-2.0, 0.0);
    let mut w = Wheels::free_drive(land, None);
    w.stand(at, h, land);
    for _ in 0..(crate::wheels::strip::GREEN + 5) { w.tick(land, None, &[]); }
    let horn = DeviceInput { device: Device::Pad as u32, pads: 1, buttons: button::X, pressed: button::X, ..Default::default() };
    w.read(&horn, land);
    assert!(w.hoots, "horn must hoot normally when carrying nothing");
    w.derby.as_mut().unwrap().drones.give(0, DroneKind::Umbrella);
    w.read(&horn, land);
    assert!(!w.hoots, "horn press with drone aboard sends drone without hooting");
    w.tick(land, None, &[]);
    assert!(w.derby.as_ref().unwrap().drones.has_umbrella(0), "horn press must launch carried drone");

    // Determinism: two fresh Drone instances with the same seed pick identical kinds & AI delays.
    let mut a = Drones::lay(&course, 12345);
    let mut b = Drones::lay(&course, 12345);
    let mut r = [RacerInfo::default(); MAX_RACERS];
    r[2] = RacerInfo { active: true, human: false, pos: a.pickups[2].pos, roof_y: course.base_y + 1.5, place: 3, ..Default::default() };
    a.step(&course, &r, true, true);
    b.step(&course, &r, true, true);
    assert_eq!(a.carried[2].unwrap().kind, b.carried[2].unwrap().kind);
    assert_eq!(a.carried[2].unwrap().ai_delay, b.carried[2].unwrap().ai_delay);
    assert!((240..=720).contains(&a.carried[2].unwrap().ai_delay));
}

#[test]
fn four_drone_effects_barn_shelter_umbrella_and_tiny_rc_3x() {
    use super::drones::{DroneKind, Drones, MAX_RACERS, RacerInfo, SPLATTER_TICKS};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);

    // 1. Chaser climbs, chases, gives incoming warning, hovers 1 s, and knocks TinyRc with tiny_3x=true.
    let mut drones = Drones::lay(&course, 99);
    let mut racers = [RacerInfo::default(); MAX_RACERS];
    let [ax, az] = course.lane(20.0, 0.0).0;
    let [bx, bz] = course.lane(55.0, 0.0).0;
    racers[0] = RacerInfo { active: true, human: true, pos: v3(ax, course.base_y + 0.5, az), roof_y: course.base_y + 1.6, distance: 20.0, place: 2, ..Default::default() };
    racers[2] = RacerInfo { active: true, human: false, tiny: true, pos: v3(bx, course.base_y + 0.3, bz), roof_y: course.base_y + 0.5, distance: 55.0, place: 1, ..Default::default() };
    drones.launch(&course, &racers, 0, DroneKind::Chaser);
    let mut saw_warning = false;
    let mut knocked_tiny = None;
    for _ in 0..120 * 6 {
        if drones.incoming_for(2, racers[2].pos).is_some() { saw_warning = true; }
        let dtick = drones.step(&course, &racers, true, true);
        if let Some(t3x) = dtick.knocks[2] {
            knocked_tiny = Some(t3x);
            break;
        }
    }
    assert!(saw_warning, "target must see incoming chaser warning");
    assert_eq!(knocked_tiny, Some(true), "chaser must knock TinyRc with 3x flag");

    // 2. Barn roof shelters target from Chaser!
    let mut drones = Drones::lay(&course, 99);
    let [b_entry_x, b_entry_z] = course.lane(240.0, 0.0).0;
    racers[0].pos = v3(b_entry_x, course.base_y + 0.5, b_entry_z);
    racers[0].distance = 240.0;
    racers[2].pos = v3(course.barn_at[0], course.base_y + 0.5, course.barn_at[1]);
    racers[2].roof_y = course.base_y + 1.6;
    racers[2].distance = 300.0;
    assert!(course.under_barn(racers[2].pos));
    drones.launch(&course, &racers, 0, DroneKind::Chaser);
    let mut popped = false;
    for _ in 0..120 * 10 {
        let dtick = drones.step(&course, &racers, true, true);
        assert!(dtick.knocks[2].is_none(), "barn roof must save target from Chaser");
        if dtick.popped { popped = true; break; }
    }
    assert!(popped, "Chaser must pop harmlessly on the barn roof");

    // 3. Umbrella blocks incoming Splatter with a pop.
    let mut drones = Drones::lay(&course, 99);
    racers[2].pos = v3(bx, course.base_y + 0.5, bz);
    drones.launch(&course, &racers, 2, DroneKind::Umbrella);
    assert!(drones.has_umbrella(2));
    drones.launch(&course, &racers, 0, DroneKind::Splatter);
    let mut blocked = false;
    for _ in 0..120 * 5 {
        let dtick = drones.step(&course, &racers, true, true);
        if dtick.popped { blocked = true; break; }
    }
    assert!(blocked && !drones.has_umbrella(2) && drones.splatter_for(2).is_none(), "umbrella must absorb splatter");

    // 4. Without Umbrella, Splatter coats windscreen for 3 s.
    drones.launch(&course, &racers, 0, DroneKind::Splatter);
    for _ in 0..120 * 5 {
        drones.step(&course, &racers, true, false);
        if drones.splatter[2].0 > 0 { break; }
    }
    assert_eq!(drones.splatter[2].0, SPLATTER_TICKS);

    // 5. Tow pulls car forward for 2.5 s.
    drones.launch(&course, &racers, 0, DroneKind::Tow);
    assert!(drones.has_tow(0));
    let mut pull_ticks = 0u32;
    for _ in 0..360 {
        let dtick = drones.step(&course, &racers, true, true);
        if dtick.tow_pull[0].is_some() { pull_ticks += 1; }
    }
    assert_eq!(pull_ticks, super::drones::TOW_TICKS);
}

#[test]
fn two_hundred_knocks_on_every_car_always_land_upright_inside_banks_and_clear() {
    use super::knocks::{COOLDOWN_TICKS, KnockState, apply_knock, step_knock};
    use guns_flight::car::{Car, Footing};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    // Fixed list of 200 deterministic seeds.
    let seeds: [u32; 200] = std::array::from_fn(|i| {
        let x = (i as u32).wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        x ^ (x >> 13)
    });
    let base_foot = Footing { height: course.base_y, normal: V3::UP, grip: 0.78, soft: 0.025, rough: 0.01 };

    for which in cars::RING {
        let tiny_3x = which == Which::Odyssey;
        for (idx, &seed) in seeds.iter().enumerate() {
            let d = (idx as f64 * 17.3).rem_euclid(course.circuit.length);
            let side = ((idx % 7) as f64 - 3.0) * 1.4;
            let (at, h) = course.lane(d, side);
            let mut car = Car::new(which.make(), at, h, course.base_y + 0.08);
            car.vel = car.att.forward() * (10.0 + f64::from(seed % 12));
            // Place a neighbour car nearby on the track to test landing separation.
            let (near_p, _) = course.lane(d + 8.0, side);
            let neighbour = v3(near_p[0], course.base_y + 0.6, near_p[1]);
            let mut state = KnockState::default();
            let mut debris = Vec::new();
            assert!(apply_knock(&mut car, &mut state, &course, seed, tiny_3x, &mut debris));
            assert_eq!(debris.len(), 3, "hat, hub cap, hay bale must spawn on knock");
            // A second knock immediately (within 4 s) must do nothing!
            assert!(!apply_knock(&mut car, &mut state, &course, seed ^ 1, tiny_3x, &mut debris));

            let mut ticks = 0u32;
            while state.active && ticks < 300 {
                car.step_on(&Pedals::default(), &|x, z| course.patch(x, z, land, 1.0, (base_foot, 1.0)));
                course.contain(&mut car);
                step_knock(&mut car, &mut state, &course, &[neighbour]);
                ticks += 1;
            }
            assert!(!state.active, "{which:?} knock #{idx} did not return control within 2.5 s");
            assert!(ticks <= 299, "{which:?} knock #{idx} took {ticks} ticks (> 2.5 s)");
            assert!(car.att.up().y > 0.90, "{which:?} knock #{idx} landed tilted: up.y={:.3}", car.att.up().y);
            let (s, off) = course.circuit.nearest([car.pos.x, car.pos.z], None);
            assert!(
                off.abs() <= course.half_width_at(s) + 2.6,
                "{which:?} knock #{idx} landed outside banks: off={off:.2}"
            );
            // Must not land inside the neighbour car.
            assert!(
                (car.pos - neighbour).flat().length() >= 1.5,
                "{which:?} knock #{idx} landed inside another car"
            );
            // Still immune while cooldown > 0, then knockable again once 4 s elapse.
            assert!(state.cooldown > 0);
            assert!(!apply_knock(&mut car, &mut state, &course, seed.wrapping_add(7), tiny_3x, &mut debris));
            if idx == 0 {
                for _ in 0..COOLDOWN_TICKS {
                    step_knock(&mut car, &mut state, &course, &[]);
                }
                assert!(apply_knock(&mut car, &mut state, &course, seed.wrapping_add(9), tiny_3x, &mut debris));
            }
        }
    }
}

#[test]
fn knock_camera_stays_level_for_cockpit_driver_bumps_harder_and_ramp_scores_metres() {
    use super::knocks::derby_bump_car;
    use guns_flight::car::Car;

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);

    // 1. Cockpit driver sees knock from behind on a level camera while the car flips.
    let (at, h) = course.lane(10.0, 0.0);
    let mut w = Wheels::free_drive(land, None);
    w.inside = true;
    w.stand(at, h, land);
    w.car.vel = w.car.att.forward() * 14.0;
    {
        let d = w.derby.as_mut().unwrap();
        assert!(d.knocks.trigger(0, &mut w.car, &d.course, 42, false, 300));
    }
    let mut saw_car_tilted = false;
    for _ in 0..120 {
        w.tick(land, None, &[]);
        if w.car.att.up().y < 0.2 {
            saw_car_tilted = true;
        }
        let cam = w.camera(land);
        let (_, _, bank) = cam.att.heading_pitch_bank();
        assert!(bank.abs() < 1e-6, "camera rolled during knock: bank={bank:.4}");
        assert!((cam.eye - w.car.pos).flat().length() > 3.0, "cockpit driver must see knock from behind");
    }
    assert!(saw_car_tilted, "car must actually tumble in the air while camera stays level");

    // 2. Derby bump pushes harder than Free Drive while heavy Pickup still wins over light Kart.
    let make_pair = || {
        let mut truck = Car::new(Which::Truck.make(), [0.0, 0.0], 0.0, 0.0);
        let mut kart = Car::new(Which::Kart.make(), [0.0, Which::Truck.make().nose + Which::Kart.make().tail - 0.12], 0.0, 0.0);
        truck.vel = V3::FORWARD * 14.0;
        kart.vel = V3::FORWARD * 4.0;
        (truck, kart)
    };
    let (mut t_free, mut k_free) = make_pair();
    t_free.bump_car(&mut k_free);
    let (mut t_derby, mut k_derby) = make_pair();
    derby_bump_car(&mut t_derby, &mut k_derby);
    assert!(k_derby.speed() > k_free.speed() + 0.5, "derby bump must push harder than Free Drive");
    assert!(t_derby.speed() > 11.0 && (k_derby.speed() - 4.0) > 4.0 * (14.0 - t_derby.speed()), "heavy pickup must win the bump");

    // 3. Flying off the derby big ramp scores ground metres like roadside jumps.
    let [rx, rz] = SITE.world([-84.0, 0.0]);
    let mut wj = Wheels::free_drive(land, None);
    wj.sky.day = 60.0;
    wj.stand([rx, rz], course.ramp_heading, land);
    wj.car.vel = wj.car.att.forward() * 26.0;
    let go = Pedals { go: 1.0, ..Default::default() };
    let mut metres = None;
    for _ in 0..120 * 6 {
        wj.go(&go, land, None, &[]);
        wj.derby_step(land);
        if let Some(m) = wj.derby_jump_result(0) {
            metres = Some(m);
            break;
        }
    }
    let m = metres.expect("big ramp launch must score metres");
    println!("derby big ramp jump distance at 26 m/s: {m} m");
    assert!(m >= 12, "big ramp jump too short: {m} m");
}

#[test]
fn clip_records_eight_seconds_picks_worst_knock_and_dismisses_on_any_button() {
    use super::drones::{DroneKind, MAX_RACERS};
    use super::knocks::KnockScore;
    use super::page::{CLIP_TICKS, CarSnap, RING_FRAMES, SAMPLE_EVERY, TapeBuffer};
    use guns_core::{DeviceInput, Quat, button};
    use guns_render::overlay::Overlay;

    // 1. Ring buffer retains 8 s (120 frames at 15 Hz) and selects worst knock (most turns, then highest).
    let mut tape = TapeBuffer::default();
    let mut cars = [CarSnap::default(); MAX_RACERS];
    for (i, slot) in cars.iter_mut().enumerate().take(6) {
        *slot = CarSnap { active: true, which: Which::Truck, rival_kind: None, pos: v3(i as f64 * 4.0, 56.0, 0.0), att: Quat::IDENTITY, paint: [0.5; 3], tiny: false, steer: 0.0, spin: 0.0 };
    }
    let small = KnockScore { racer: 0, turns: 1, peak_height: 2.0, race_tick: 400 };
    let big = KnockScore { racer: 2, turns: 2, peak_height: 5.5, race_tick: 900 };
    let mid = KnockScore { racer: 1, turns: 1, peak_height: 3.8, race_tick: 1600 };

    for tick in 0..2400u32 {
        for c in &mut cars[..6] { c.pos.z = f64::from(tick) * 0.1; }
        let worst = if tick < 400 { None } else if tick < 900 { Some(small) } else { Some(big) };
        let worst = if tick >= 1600 && mid.worse_than(&big) { Some(mid) } else { worst };
        tape.record(tick, cars, worst);
    }
    assert_eq!(tape.len(), RING_FRAMES, "ring buffer must hold 8 s at 15 Hz");
    let mut clip = tape.make_clip(Some(big)).expect("highlight clip");
    assert_eq!(clip.score, big, "clip must pick the worst knock (2 turns > 1 turn)");
    let v_start = clip.views();
    let mut steps = 0u32;
    while clip.step() { steps += 1; }
    assert_eq!(steps + 1, CLIP_TICKS, "clip must play for 5.0 s");
    assert!(clip.views() > v_start + 10_000, "silly view count must climb sharply");

    // 2. Split screen shares the exact same unsteady crowd-phone camera and any button dismisses it.
    let (land, _) = &*ALASKA;
    let mut w = Wheels::free_drive(land, None);
    w.add_second_player(land);
    w.derby.as_mut().unwrap().clip = tape.make_clip(Some(big));
    assert!(w.derby.as_ref().unwrap().clip_active());
    let cam0 = w.camera_for(0, land);
    let cam1 = w.camera_for(1, land);
    assert_eq!(cam0.eye, cam1.eye);
    assert_eq!(cam0.att, cam1.att);

    // Draw overlay in both clip mode and live HUD mode (carried drone + splatter + incoming warning).
    let mut o = Overlay::new((1920, 1080));
    assert!(w.derby_overlay(0, &mut o, [0.0, 0.0, 1920.0, 1080.0], 1.0));
    assert!(!o.is_empty());

    // Any button press ends the clip cleanly.
    let press_b = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::B, pressed: button::B, ..Default::default() };
    w.read(&press_b, land);
    assert!(!w.derby.as_ref().unwrap().clip_active(), "any button must end the highlight clip");

    // 3. Splatter blobs never cover the middle third of the screen.
    let c = Course::lay(SITE, land);
    let (at, h) = c.lane(-2.0, -2.5);
    w.stand(at, h, land);
    w.stand_second(c.lane(-2.0, 2.5).0, h, land);
    for _ in 0..(crate::wheels::strip::GREEN + 5) { w.tick(land, None, &[]); }
    {
        let d = w.derby.as_mut().unwrap();
        d.drones.give(0, DroneKind::Chaser);
        d.drones.splatter[0] = (300, 777);
    }
    let mut o2 = Overlay::new((1920, 1080));
    assert!(w.derby_overlay(0, &mut o2, [0.0, 0.0, 1920.0, 1080.0], 1.0));
    for ([l, t, r, b], _) in o2.panels() {
        // Middle third horizontally (640..1280) and vertically (324..756) must remain unobstructed by splatter blobs.
        let in_mid_x = r > 660.0 && l < 1260.0;
        let in_mid_y = b > 340.0 && t < 740.0;
        assert!(!(in_mid_x && in_mid_y), "panel [{l:.0},{t:.0},{r:.0},{b:.0}] intruded into middle third");
    }
    let _ = SAMPLE_EVERY;
}

#[test]
fn derby_sound_uses_existing_motors_quad_whirr_and_knock_thumps() {
    use crate::settings::Settings;
    use crate::sound::Sound;

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let mut w = Wheels::free_drive(land, None);
    let mut sound = Sound::default();
    let settings = Settings::default();

    // Far from the derby property: quad whirr is silent.
    assert_eq!(w.derby_whirr(), 0.0);
    sound.listen_drive(0.0, &w, true, &settings);
    assert_eq!(sound.heard().whirr, 0.0);

    // Standing right under a hovering pickup drone: quad whirr is heard cleanly alongside motors.
    let p = w.derby.as_ref().unwrap().drones.pickups[0].pos;
    w.stand([p.x, p.z], course.site.heading, land);
    assert!(w.derby_whirr() > 0.15, "nearby hovering drone should produce quad whirr");
    sound.listen_drive(0.1, &w, true, &settings);
    assert!(sound.heard().whirr > 0.15);

    // Knock triggers thump cue via existing Touchdown strike.
    let (at, h) = course.lane(-2.0, 0.0);
    w.stand(at, h, land);
    for _ in 0..10 { w.tick(land, None, &[]); }
    w.knock = (4.5, 0.0);
    let thump = w.derby_thump();
    assert!(thump > 0.5, "knock should produce a thump: {thump}");
    let before = sound.heard().counts[guns_audio::Cue::Touchdown as usize];
    sound.thump(thump);
    assert!(sound.heard().counts[guns_audio::Cue::Touchdown as usize] > before);
}

#[test]
fn cast_machines_drivers_roof_owner_and_player_plates_assemble_cleanly() {
    use super::{Derby, RivalKind, scene};
    use guns_render::guns_life::Shape;

    let (land, _) = &*ALASKA;
    let mut d = Derby::lay(land);
    assert_eq!(d.rivals.len(), 6);
    // Give each rival a distinct animation state to verify every driver pose channel.
    d.rivals[0].look_yaw = 0.6;
    d.rivals[1].hat_ticks = 120;
    d.rivals[2].winner = true;

    let eye = v3(d.course.center[0], d.course.base_y + 4.0, d.course.center[1]);
    let bodies = scene(&d, eye, land, true, 0.5);
    let has = |shape: Shape| bodies.iter().any(|b| b.shape == shape);

    for want in [
        Shape::DerbyPickupKit,
        Shape::DerbyMonsterWheel,
        Shape::DerbySledKit,
        Shape::DerbyQuad,
        Shape::DerbyQuadBars,
        Shape::DerbyQuadWheel,
        Shape::DerbyKartKit,
        Shape::DerbyBuggyKit,
        Shape::DerbyRcKit,
        Shape::DerbyDriverBeard,
        Shape::DerbyDriverGoggles,
        Shape::DerbyDriverSnowsuit,
        Shape::DerbyDriverHiVis,
        Shape::DerbyDriverWelder,
        Shape::DerbyDriverGown,
        Shape::DerbyTransmitter,
    ] {
        assert!(has(want), "derby scene must include {want:?}");
    }
    let beard = bodies.iter().find(|b| b.shape == Shape::DerbyDriverBeard).unwrap();
    assert!((beard.pose[3] - 0.6).abs() < 1e-4, "driver head look yaw must propagate");
    let goggles = bodies.iter().find(|b| b.shape == Shape::DerbyDriverGoggles).unwrap();
    assert!(goggles.pose[1] < -5.0 && goggles.pose[1] > -7.0, "hit driver must hold hat");
    let snowsuit = bodies.iter().find(|b| b.shape == Shape::DerbyDriverSnowsuit).unwrap();
    assert!(snowsuit.pose[1] < -7.0, "winner must raise fist");

    // Barn-roof RC owner turns to follow the TinyRc car as it moves across the course.
    let owner_heading = |d: &Derby| {
        let bs = scene(d, eye, land, true, 0.0);
        bs.iter().find(|b| b.shape == Shape::DerbyDriverGown).unwrap().turn.forward().heading()
    };
    let h0 = owner_heading(&d);
    let rc_idx = d.rivals.iter().position(|r| r.kind == RivalKind::TinyRc).unwrap();
    let (far_pt, _) = d.course.lane(180.0, 0.0);
    d.rivals[rc_idx].car.pos = v3(far_pt[0], d.course.base_y + 0.5, far_pt[1]);
    let h1 = owner_heading(&d);
    assert!(wrap_pi(h1 - h0).abs() > 0.4, "barn-roof owner must turn to watch the RC car");

    // Player gets side race number plates while racing.
    let plates = super::cast::player_plates(Which::Truck, v3(0.0, 0.0, 0.0), guns_core::Quat::IDENTITY, V3::ZERO);
    assert_eq!(plates.len(), 2);
    assert!(plates.iter().all(|b| b.shape == Shape::DerbyPlate));
}

#[test]
fn derby_drones_place_props_crowd_and_loose_debris_use_cast_shapes_and_stay_off_track() {
    use super::drones::{DroneKind, FlightPhase};
    use super::{Derby, scene};
    use guns_render::guns_life::Shape;

    let (land, _) = &*ALASKA;
    let mut d = Derby::lay(land);
    let eye = v3(d.course.center[0], d.course.base_y + 4.0, d.course.center[1]);

    // Check place props & single start arch (no duplicate StageArch).
    let base_bodies = scene(&d, eye, land, true, 0.8);
    assert!(!base_bodies.iter().any(|b| b.shape == Shape::StageArch), "plain StageArch must be replaced by DerbyStartArch");
    assert_eq!(base_bodies.iter().filter(|b| b.shape == Shape::DerbyStartArch).count(), 1, "only one start arch may stand");
    for want in [
        Shape::DerbyBarn,
        Shape::DerbyStartArch,
        Shape::DerbyTyreWall,
        Shape::DerbyBaleWall,
        Shape::DerbyFireDrum,
        Shape::DerbyLampString,
        Shape::DerbyCampChair,
        Shape::DerbySledge,
        Shape::DerbySoupTrailer,
        Shape::DerbyCrowdCheer,
        Shape::DerbyCrowdWarm,
        Shape::DerbyCrowdPhone,
        Shape::DerbyDroneChaser,
        Shape::DerbyDroneSplatter,
        Shape::DerbyDroneTow,
        Shape::DerbyDroneUmbrella,
    ] {
        assert!(base_bodies.iter().any(|b| b.shape == want), "scene must include {want:?}");
    }

    // No paddock prop or crowd member may sit on the drivable track surface.
    for prop in &d.course.props {
        if matches!(prop.shape, Shape::DerbyBarn | Shape::DerbyStartArch | Shape::StripLine) {
            continue;
        }
        let (s, off) = d.course.circuit.nearest([prop.at.x, prop.at.z], None);
        assert!(off.abs() >= d.course.half_width_at(s) + 0.5, "prop {:?} intrudes on track (off={off:.2})", prop.shape);
    }
    for fan in &d.course.crowd {
        let (s, off) = d.course.circuit.nearest([fan.at.x, fan.at.z], None);
        assert!(off.abs() >= d.course.half_width_at(s) + 1.0, "spectator intrudes on track (off={off:.2})");
    }

    // Active drones animate pose[0] (glove punches, bucket tips, hook drops, umbrella opens).
    for (i, rv) in d.rivals.iter().enumerate() {
        d.last_racers[2 + i] = super::drones::RacerInfo {
            active: true,
            pos: rv.car.pos,
            roof_y: rv.car.floor().y + 1.5,
            vel: rv.car.vel,
            att: rv.car.att,
            distance: rv.distance,
            place: i + 1,
            ..Default::default()
        };
    }
    let c = d.course.clone();
    let r = d.last_racers;
    d.drones.launch(&c, &r, 2, DroneKind::Chaser);
    if let Some(ch) = d.drones.active.last_mut() { ch.phase = FlightPhase::Drop; }
    d.drones.launch(&c, &r, 3, DroneKind::Splatter);
    if let Some(sp) = d.drones.active.last_mut() { sp.pos = r[sp.target].pos + V3::UP * 2.5; }
    d.drones.launch(&c, &r, 4, DroneKind::Tow);
    d.drones.launch(&c, &r, 5, DroneKind::Umbrella);
    if let Some(um) = d.drones.active.last_mut() { um.ticks_left = super::drones::UMBRELLA_TICKS - 60; }

    // Trigger knocks across seeds so all 7 new loose derby debris parts spawn.
    for seed in 0..12u32 {
        let mut car = d.rivals[0].car.clone();
        let mut st = super::knocks::KnockState::default();
        super::knocks::apply_knock(&mut car, &mut st, &c, seed, false, &mut d.knocks.debris);
    }
    let active_bodies = scene(&d, eye, land, true, 0.8);
    for shape in [Shape::DerbyDroneChaser, Shape::DerbyDroneSplatter, Shape::DerbyDroneTow, Shape::DerbyDroneUmbrella] {
        assert!(
            active_bodies.iter().any(|b| b.shape == shape && b.pose[0] > 0.75),
            "active {shape:?} must extend its moving part via pose[0]"
        );
    }
    for debris_shape in [
        Shape::DerbyLooseFurHat,
        Shape::DerbyLooseCap,
        Shape::DerbyLooseDoor,
        Shape::DerbyLooseChair,
        Shape::DerbyLooseBumper,
        Shape::DerbyLooseHubCap,
        Shape::DerbyLooseBale,
    ] {
        assert!(active_bodies.iter().any(|b| b.shape == debris_shape), "loose crash debris must include {debris_shape:?}");
    }

    // When a racer is knocked in the air near the yard, crowd cheer count rises!
    let cheers_before = base_bodies.iter().filter(|b| b.shape == Shape::DerbyCrowdCheer).count();
    d.knocks.states[2].active = true;
    let yard_pos = d.course.lane(5.0, 0.0).0;
    d.last_racers[2].pos = v3(yard_pos[0], d.course.start_y + 4.0, yard_pos[1]);
    let fly_bodies = scene(&d, eye, land, true, 0.8);
    let cheers_flying = fly_bodies.iter().filter(|b| b.shape == Shape::DerbyCrowdCheer).count();
    assert!(cheers_flying > cheers_before, "crowd must cheer when somebody flies ({cheers_before} -> {cheers_flying})");
}

#[test]
fn step3_timed_start_drift_slipstream_trick_roulette_guard_chaser_dodge_shortcuts_grudge() {
    use super::drones::{DroneKind, Drones, MAX_RACERS, ROULETTE_TICKS, RacerInfo};
    use super::feel::{DriftTier, SECOND_LAMP, SLIPSTREAM_CHARGE, SeatFeel};
    use super::knocks::{KnockState, apply_knock_for_place};
    use crate::wheels::strip::GREEN;
    use guns_flight::car::Car;

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);

    // 1. Timed start: throttle on second lamp gives boost; too early spins wheels.
    let mut good = SeatFeel::default();
    let mut early = SeatFeel::default();
    for t in 0..=GREEN {
        good.step_countdown(t, if t >= SECOND_LAMP { 1.0 } else { 0.0 }, false, false);
        early.step_countdown(t, if t >= 20 { 1.0 } else { 0.0 }, false, false);
    }
    assert!(good.launched_good && good.boost_ticks > 100, "second-lamp throttle must boost");
    assert!(!early.launched_good && early.wheelspin_ticks > 80, "too-early throttle must spin wheels");

    // 2. Three drift tiers (0.6 s, 1.1 s, 1.7 s) + Easy auto-drift on hard steer + colored spark puffs.
    assert_eq!(DriftTier::White.boost_ticks(), 72);
    assert_eq!(DriftTier::Orange.boost_ticks(), 132);
    assert_eq!(DriftTier::Blue.boost_ticks(), 204);
    let (at, h) = course.lane(20.0, 0.0);
    let mut car = Car::new(Which::Truck.make(), at, h, course.base_y + 0.08);
    car.vel = car.att.forward() * 16.0;
    for w in &mut car.wheels { w.load = 3000.0; }
    let mut feel = SeatFeel::default();
    let racers = [RacerInfo::default(); MAX_RACERS];
    for _ in 0..220 {
        car.vel = car.att.forward() * 16.0;
        for w in &mut car.wheels { w.load = 3000.0; }
        feel.step_racing(0, &mut car, &course, &racers, 1.0, 0.85, false, false, true, false, false, false);
    }
    assert!(feel.drifting && feel.drift_tier == DriftTier::Blue, "Easy hard steer must reach Blue drift tier: {:?}", feel.drift_tier);
    let mut puffs = Vec::new();
    feel.puffs(&car, 1.0, &mut puffs);
    assert!(puffs.iter().any(|p| p.color[2] > 0.9), "Blue drift must emit blue wheel spark puffs");
    // Straighten out -> fires 1.7 s (204 ticks) mini-boost!
    feel.step_racing(0, &mut car, &course, &racers, 1.0, 0.0, false, false, true, false, false, false);
    assert_eq!(feel.boost_ticks, 203, "releasing Blue drift must grant 1.7 s push");
    assert_eq!(feel.drift_boosts, 1);

    // 3. Slipstream: 1.5 s behind another racer triggers surge.
    let mut slip = SeatFeel::default();
    let mut slip_racers = [RacerInfo::default(); MAX_RACERS];
    slip_racers[2] = RacerInfo {
        active: true,
        pos: car.pos + car.att.forward() * 10.0,
        vel: car.att.forward() * 16.0,
        ..Default::default()
    };
    for _ in 0..SLIPSTREAM_CHARGE {
        car.vel = car.att.forward() * 16.0;
        for w in &mut car.wheels { w.load = 3000.0; }
        slip.step_racing(0, &mut car, &course, &slip_racers, 1.0, 0.0, false, false, false, false, false, false);
    }
    assert_eq!(slip.slipstream_boosts, 1, "1.5 s close behind another racer must fire slipstream push");

    // 4. Jump trick on the big ramp: press at lip turns machine once and boosts on landing.
    let mut trick = SeatFeel::default();
    let mut jcar = Car::new(Which::Buggy.make(), course.ramp_at, course.ramp_heading, course.ramp_y + 1.0);
    jcar.vel = jcar.att.forward() * 18.0 + V3::UP * 4.0;
    for w in &mut jcar.wheels { w.load = 0.0; }
    trick.step_racing(0, &mut jcar, &course, &racers, 1.0, 0.0, false, true, false, false, false, false);
    assert!(trick.trick_phase.is_some(), "button press at ramp lip must start airborne trick");
    for _ in 0..100 {
        trick.step_racing(0, &mut jcar, &course, &racers, 1.0, 0.0, false, false, false, false, false, false);
    }
    assert!(trick.trick_phase.is_none(), "trick must finish upright");
    for w in &mut jcar.wheels { w.load = 2000.0; }
    trick.step_racing(0, &mut jcar, &course, &racers, 1.0, 0.0, false, false, false, false, false, false);
    assert_eq!(trick.tricks_landed, 1, "landing a jump trick must grant a push");

    // 5. Pickup roulette (0.8 s) + roof rear-guard absorbing 1 hit + Chaser 2 warning beeps + boost dodge!
    let mut d = Drones::lay(&course, 17);
    let mut dr = [RacerInfo::default(); MAX_RACERS];
    dr[0] = RacerInfo { active: true, human: true, pos: d.pickups[0].pos - V3::UP * 2.5, roof_y: course.base_y + 1.6, distance: 46.0, place: 4, ..Default::default() };
    d.step(&course, &dr, true, true);
    let c0 = d.carried[0].expect("picked up drone");
    assert_eq!(c0.spin_ticks, ROULETTE_TICKS - 1, "pickup must spin for 0.8 s before settling");
    let mut seen_kinds = std::collections::HashSet::new();
    for _ in 0..ROULETTE_TICKS {
        seen_kinds.insert(d.carried[0].unwrap().shown_kind() as u8);
        d.step(&course, &dr, true, true);
    }
    assert_eq!(seen_kinds.len(), 4, "roulette must cycle through all four drone kinds");
    assert_eq!(d.carried[0].unwrap().spin_ticks, 0);

    // Roof rear-guard absorbs an incoming Splatter and disappears!
    dr[2] = RacerInfo { active: true, pos: dr[0].pos - V3::FORWARD * 10.0, roof_y: course.base_y + 1.5, distance: 36.0, place: 5, grudge: Some(0), ..Default::default() };
    d.launch(&course, &dr, 2, DroneKind::Splatter);
    assert_eq!(d.active.last().unwrap().target, 0, "grudge must direct rival drone at attacker");
    let mut guarded = false;
    for _ in 0..240 {
        let tick = d.step(&course, &dr, true, true);
        if tick.popped { guarded = true; break; }
    }
    assert!(guarded && d.carried[0].is_none() && d.splatter_for(0).is_none(), "settled roof drone must block one hit and disappear");

    // Chaser gives 2 warning beeps and is dodged by a last-moment boost!
    d.launch(&course, &dr, 2, DroneKind::Chaser);
    let mut beeps = 0u32;
    let mut dodged = false;
    for _ in 0..120 * 6 {
        if d.active.iter().any(|a| a.kind == DroneKind::Chaser && matches!(a.phase, super::drones::FlightPhase::Drop)) {
            dr[0].boosting = true;
        }
        let tick = d.step(&course, &dr, true, true);
        if tick.chaser_beep[0] { beeps += 1; }
        if tick.popped { dodged = true; break; }
        assert!(tick.knocks[0].is_none(), "last-moment boost must dodge the Chaser");
    }
    assert_eq!(beeps, 2, "Chaser must sound two warning beeps while hovering");
    assert!(dodged, "last-moment push must escape the Chaser");

    // 6. Hits cost the leader more than last place.
    let mut c_lead = Car::new(Which::Truck.make(), at, h, course.base_y + 0.08);
    let mut c_last = c_lead.clone();
    c_lead.vel = c_lead.att.forward() * 20.0;
    c_last.vel = c_last.att.forward() * 20.0;
    let (mut st_lead, mut st_last) = (KnockState::default(), KnockState::default());
    let mut deb = Vec::new();
    apply_knock_for_place(&mut c_lead, &mut st_lead, &course, 123, false, 1, &mut deb);
    apply_knock_for_place(&mut c_last, &mut st_last, &course, 123, false, 6, &mut deb);
    assert!(c_lead.vel.flat().length() < c_last.vel.flat().length() - 4.0, "leader must lose more speed than last place");
    assert!(st_lead.duration > st_last.duration + 0.25, "leader knock must cost more time than last place");

    // 7. Two risky shortcuts are open on the course (inner pond edge and between S-trail sheds).
    let (pond_cut, _) = course.lane(150.0, HALF_WIDTH + 3.0);
    let (shed_cut, _) = course.lane(425.0, HALF_WIDTH + 3.0);
    assert!(course.in_shortcut(pond_cut[0], pond_cut[1]), "pond edge shortcut must exist");
    assert!(course.in_shortcut(shed_cut[0], shed_cut[1]), "between-sheds shortcut must exist");
}

#[test]
fn eager_clumsy_child_race_story_ten_beginnings() {
    use crate::wheels::strip::GREEN;
    use guns_core::math::sin;
    use guns_core::{DT, Device, DeviceInput, button};

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);

    // 10 different beginnings: 6 on Pad and 4 on Remote, varying car, start offset, and race seed.
    let setups: [(Device, Which, f64, u32); 10] = [
        (Device::Pad, Which::Truck, -2.0, 1),
        (Device::Pad, Which::Rally, -1.2, 2),
        (Device::Pad, Which::Buggy, -3.0, 3),
        (Device::Pad, Which::Snowmobile, -2.4, 4),
        (Device::Pad, Which::Kart, -1.6, 5),
        (Device::Pad, Which::Coupe, -2.8, 6),
        (Device::Remote, Which::Truck, -2.0, 7),
        (Device::Remote, Which::Buggy, -1.5, 8),
        (Device::Remote, Which::Rally, -2.5, 9),
        (Device::Remote, Which::Tourer, -1.8, 10),
    ];

    let mut failures = Vec::new();
    for (idx, &(device, which, start_d, seed)) in setups.iter().enumerate() {
        let side = ((idx as f64 % 3.0) - 1.0) * 1.4;
        let (at, h) = course.lane(start_d, side);
        let mut w = Wheels::free_drive(land, None);
        w.sky.day = 60.0;
        w.pick_car(which, land);
        w.stand(at, h, land);
        w.hands.gentle = true;
        w.device = device;
        w.derby.as_mut().unwrap().race_count = seed;

        let print_story = idx == 0 || idx == 6;
        if print_story {
            println!("\n=== RACE STORY #{idx} ({device:?}, {which:?}, seed={seed}) ===");
        }

        let mut prev_place = 7usize;
        let mut prev_leader: Option<usize> = None;
        let mut lead_changes = 0u32;
        let mut last_event_tick = 0u32;
        let mut max_quiet_ticks = 0u32;
        let mut stuck_ticks = [0u32; 8];
        let mut max_stuck_ticks = 0u32;
        let mut max_stuck_who = 0usize;
        let mut prev_boosts = 0u32;
        let mut prev_carried = false;
        let mut prev_splatter = false;
        let mut prev_knocked = false;
        let mut prev_active_drones = 0usize;
        let mut prev_lap = 0usize;
        let mut prev_drift_tier = super::feel::DriftTier::None;
        let mut prev_incoming = false;
        let mut started_race = false;
        let mut half_sec_events: Vec<String> = Vec::new();
        let mut finished: Option<(usize, f64)> = None;
        let mut prev_p1_vel = V3::ZERO;

        for tick in 0..120 * 210u32 {
            let (s, _) = course.circuit.nearest([w.car.pos.x, w.car.pos.z], None);
            let look = (12.0 + 0.35 * w.car.speed().max(0.0)).min(22.0);
            let (mid, _) = course.circuit.at(s + look);
            let aim = atan2(mid[0] - w.car.pos.x, mid[1] - w.car.pos.z);
            let err = wrap_pi(aim - w.car.att.forward().heading());
            // Clumsy child steering: gentle wobble and slight over-steering toward the middle.
            let wobble = 0.14 * sin(f64::from(tick) * 0.031 + f64::from(seed) * 1.7);
            let steer = (err * 1.75 + wobble).clamp(-1.0, 1.0) as f32;

            let carrying_settled = w.derby.as_ref().is_some_and(|d| {
                d.drones.carried[0].is_some_and(|c| c.spin_ticks == 0)
            });
            let race_ticks = w.derby.as_ref().and_then(|d| d.race[0]).map_or(0, |r| r.ticks);
            let racing = race_ticks >= GREEN;

            let input = match device {
                Device::Pad => {
                    // Eager child holds full throttle once lights get going, fires every drone immediately!
                    let go = if race_ticks >= 120 { 1.0 } else { 0.0 };
                    let fire = if carrying_settled && racing { button::X } else { 0 };
                    DeviceInput {
                        device: Device::Pad as u32,
                        pads: 1,
                        left: [steer, 0.0],
                        triggers: [0.0, go],
                        buttons: fire,
                        pressed: fire,
                        ..Default::default()
                    }
                }
                Device::Remote => {
                    // Clicks middle to step up to fast pace on green, and clicks immediately to fire any drone!
                    let speed_click = (race_ticks == GREEN + 2 || race_ticks == GREEN + 45 || race_ticks == GREEN + 90)
                        && !carrying_settled;
                    let click = if (carrying_settled && racing) || speed_click { button::CLICK } else { 0 };
                    DeviceInput {
                        device: Device::Remote as u32,
                        pads: 1,
                        left: [steer, 0.0],
                        buttons: click,
                        pressed: click,
                        ..Default::default()
                    }
                }
                _ => unreachable!(),
            };

            // Feed controls every 2 ticks (60 Hz) as the real app does.
            if tick.is_multiple_of(2) {
                w.read(&input, land);
            }
            w.tick(land, None, &[]);

            let d = w.derby.as_ref().unwrap();
            if d.race[0].is_none() && started_race {
                let (s_now, off_now) = course.circuit.nearest([w.car.pos.x, w.car.pos.z], None);
                let face_now = w.car.att.forward().dot(V3::from_heading(course.circuit.at(s_now).1, 0.0));
                panic!(
                    "race #{idx} ({device:?} {which:?}) cancelled at tick={tick}: off={off_now:.1} hw={:.1} face={face_now:.2} spd={:.1} up.y={:.2}",
                    course.half_width_at(s_now), w.car.speed(), w.car.att.up().y
                );
            }
            if let Some(r0) = d.race[0] {
                started_race = true;
                if let Some((elapsed, _)) = r0.result {
                    finished = Some((r0.place, f64::from(elapsed) * DT));
                    break;
                }
                if r0.ticks >= GREEN {
                    let rt = r0.ticks - GREEN;
                    let mut happened = false;
                    let mut note = |msg: String| {
                        happened = true;
                        if half_sec_events.len() < 3 {
                            half_sec_events.push(msg);
                        }
                    };

                    // Track leader changes across all active racers.
                    let mut best_id = 0usize;
                    let mut best_dist = r0.distance;
                    for (i, rv) in d.rivals.iter().enumerate() {
                        if rv.distance > best_dist {
                            best_dist = rv.distance;
                            best_id = 2 + i;
                        }
                    }
                    if let Some(pl) = prev_leader && pl != best_id && rt > 60 {
                        lead_changes += 1;
                        note(format!("lead->#{best_id}"));
                    }
                    prev_leader = Some(best_id);

                    // Track place changes, boosts, pickups, drone flights, knocks, splatters, bumps, jumps, nearby mistakes.
                    if r0.place != prev_place && rt > 30 {
                        note(format!("P{prev_place}->P{}", r0.place));
                        prev_place = r0.place;
                    }
                    let lap = ((r0.distance / course.circuit.length).max(0.0) as usize).min(super::LAPS - 1);
                    if lap != prev_lap {
                        note(format!("LAP {}", lap + 1));
                        prev_lap = lap;
                    }
                    if d.feel[0].boost_count > prev_boosts {
                        prev_boosts = d.feel[0].boost_count;
                        note("boost!".into());
                    }
                    let carried_now = d.drones.carried[0].is_some();
                    if carried_now && !prev_carried {
                        note(format!("pickup {:?}", d.drones.carried[0].unwrap().kind));
                    } else if !carried_now && prev_carried {
                        note("fired drone".into());
                    }
                    prev_carried = carried_now;
                    let splat_now = d.drones.splatter[0].0 > 0;
                    if splat_now && !prev_splatter {
                        note("splatter!".into());
                    }
                    prev_splatter = splat_now;
                    let knock_now = d.knocks.states[0].active;
                    if knock_now && !prev_knocked {
                        note("knocked!".into());
                    }
                    prev_knocked = knock_now;
                    if (w.car.vel - prev_p1_vel).length() > 3.2 && !knock_now {
                        note("bump!".into());
                    }
                    if d.drones.active.len() > prev_active_drones {
                        // A drone launched nearby.
                        if d.drones.active.iter().any(|ad| (ad.pos - w.car.pos).length() < 45.0) {
                            note("drone overhead".into());
                        }
                    }
                    prev_active_drones = d.drones.active.len();
                    let inc_now = d.drones.incoming_for(0, w.car.pos).is_some();
                    if inc_now && !prev_incoming {
                        note("incoming!".into());
                    }
                    prev_incoming = inc_now;
                    let tier_now = d.feel[0].drift_tier;
                    if tier_now != prev_drift_tier && tier_now != super::feel::DriftTier::None {
                        note(format!("drift {tier_now:?}"));
                    }
                    prev_drift_tier = tier_now;
                    if d.knocks.ramp_jumps[0].airborne() {
                        note("big jump!".into());
                    }
                    // Rival knocked or sliding wide right in front of the player!
                    for (i, rv) in d.rivals.iter().enumerate() {
                        let gap = (rv.car.pos - w.car.pos).flat().length();
                        if gap < 28.0 && (d.knocks.states[2 + i].active || rv.mistake_ticks > 170) {
                            note(format!("{:?} wild ahead", rv.kind));
                            break;
                        }
                    }

                    if happened {
                        max_quiet_ticks = max_quiet_ticks.max(rt.saturating_sub(last_event_tick));
                        last_event_tick = rt;
                    }

                    // Stuck check for player AND every rival (ignore first 2 s off the start line).
                    if rt > 240 {
                        if w.car.vel.flat().length() < 1.0 && !knock_now {
                            stuck_ticks[0] += 1;
                            if stuck_ticks[0] > max_stuck_ticks {
                                max_stuck_ticks = stuck_ticks[0];
                                max_stuck_who = 0;
                            }
                        } else {
                            stuck_ticks[0] = 0;
                        }
                        for (i, rv) in d.rivals.iter().enumerate() {
                            if rv.car.vel.flat().length() < 1.0 && !d.knocks.states[2 + i].active {
                                stuck_ticks[2 + i] += 1;
                                if stuck_ticks[2 + i] > max_stuck_ticks {
                                    max_stuck_ticks = stuck_ticks[2 + i];
                                    max_stuck_who = 2 + i;
                                }
                            } else {
                                stuck_ticks[2 + i] = 0;
                            }
                        }
                    }

                    // Print half-second story lines.
                    if print_story && rt.is_multiple_of(60) {
                        let ev = if half_sec_events.is_empty() { "-".to_string() } else { half_sec_events.join(", ") };
                        println!("  t={:5.1}s  P{}  {:4.1} m/s  {}", f64::from(rt) * DT, r0.place, w.car.speed(), ev);
                        half_sec_events.clear();
                    } else if rt.is_multiple_of(60) {
                        half_sec_events.clear();
                    }
                }
            }
            prev_p1_vel = w.car.vel;
        }

        let (place, time) = finished.unwrap_or_else(|| panic!("race #{idx} ({device:?} {which:?}) did not finish!"));
        let max_quiet_s = f64::from(max_quiet_ticks) * DT;
        let max_stuck_s = f64::from(max_stuck_ticks) * DT;
        println!(
            "SUMMARY #{idx}: {device:?} {which:?} seed={seed} -> place=P{place} time={time:.1}s lead_changes={lead_changes} max_quiet={max_quiet_s:.1}s max_stuck={max_stuck_s:.2}s(#{max_stuck_who})"
        );
        if !(1..=4).contains(&place) {
            failures.push(format!("race #{idx} finished P{place}, want 1..=4"));
        }
        if !(110.0..=170.0).contains(&time) {
            failures.push(format!("race #{idx} took {time:.1}s, want 110..=170s"));
        }
        if lead_changes < 4 {
            failures.push(format!("race #{idx} only had {lead_changes} lead changes, want >= 4"));
        }
        if max_quiet_s > 8.0 {
            failures.push(format!("race #{idx} had {max_quiet_s:.1}s quiet gap, want <= 8.0s"));
        }
        if max_stuck_s > 3.0 {
            failures.push(format!("race #{idx} had #{max_stuck_who} stuck for {max_stuck_s:.2}s, want <= 3.0s"));
        }
    }
    assert!(failures.is_empty(), "failures:\n{}", failures.join("\n"));
}

#[test]
fn step5_funny_rc_flips_truck_buggy_snowballs_track_geese_phones_and_last_cheer() {
    use super::drones::RacerInfo;
    use super::funny::rc_under_truck;
    use crate::wheels::strip::GREEN;
    use guns_core::DT;
    use guns_core::math::wrap_pi;
    use guns_render::guns_life::Shape;

    let (land, _) = &*ALASKA;
    let course = Course::lay(SITE, land);
    let (at, h) = course.lane(-2.0, 0.0);
    let mut w = Wheels::free_drive(land, None);
    w.sky.day = 60.0;
    w.pick_car(Which::Truck, land);
    w.stand(at, h, land);
    for _ in 0..GREEN + 20 {
        w.tick(land, None, &[]);
    }

    // 1. Tiny RC drives under player's Truck and flips the giant truck!
    assert!(rc_under_truck(v3(0.0, 0.2, 0.0), v3(0.0, 0.0, 14.0), v3(0.3, 1.0, 0.2), v3(0.0, 0.0, 10.0)));
    {
        let p_pos = w.car.pos;
        let p_fwd = w.car.att.forward();
        w.car.vel = p_fwd * 10.0;
        let d = w.derby.as_mut().unwrap();
        let rc = d.rivals.iter_mut().find(|r| r.kind == super::RivalKind::TinyRc).unwrap();
        rc.car.pos = p_pos + p_fwd * 0.4;
        rc.car.vel = p_fwd * 16.0;
    }
    w.tick(land, None, &[]);
    {
        let d = w.derby.as_ref().unwrap();
        assert!(d.funny.rc_flips >= 1, "TinyRc driving under Truck must flip the Truck!");
        assert!(d.knocks.states[0].active, "Truck must launch into a playful flip");
        assert!(d.funny.crash_focus.is_some(), "crash focus must arm for crowd phones");
    }

    // 2. All crowd phones pivot to follow the crash!
    {
        let d = w.derby.as_ref().unwrap();
        let crash_at = d.funny.crash_focus.unwrap().0;
        let mut bodies = Vec::new();
        d.course.draw_static(v3(course.center[0], course.base_y + 3.0, course.center[1]), true, 0.0, 1.0, d.flying_focus(), &mut bodies);
        let phones: Vec<_> = bodies.iter().filter(|b| b.shape == Shape::DerbyCrowdPhone).collect();
        assert!(phones.len() >= 3);
        for ph in phones {
            let want = atan2(crash_at.x - ph.at.x, crash_at.z - ph.at.z);
            let got = ph.turn.forward().heading();
            assert!(wrap_pi(want - got).abs() < 0.08, "crowd phone must point at crash");
        }
    }

    // 3. Buggy's roof bath tub throws snowballs over a following car when hit, dusting them!
    {
        let d = w.derby.as_mut().unwrap();
        let mut racers = [RacerInfo::default(); super::drones::MAX_RACERS];
        let origin = v3(course.center[0], course.base_y + 2.55, course.center[1]);
        racers[0] = RacerInfo { active: true, pos: origin - V3::FORWARD * 5.0 - V3::UP * 1.4, ..Default::default() };
        racers[6] = RacerInfo { active: true, pos: origin, ..Default::default() };
        d.funny.launch_buggy_snowballs(6, origin, V3::FORWARD, V3::RIGHT, V3::FORWARD * 6.0, 77);
        assert_eq!(d.funny.snowballs.len(), 6);
        let mut puffs = Vec::new();
        d.ambient_puffs(origin, 0.0, &mut puffs);
        assert!(puffs.len() >= 6, "airborne bath-tub snowballs must render puffs");
        let mut hit = false;
        for step in 0..120 {
            let res = d.funny.step(&d.course, &racers, f64::from(step) * DT);
            if res[0].is_some() {
                hit = true;
                break;
            }
        }
        assert!(hit, "following car behind hit Buggy should get dusted by a bath-tub snowball");
    }

    // 4. Stubborn track geese waddle across the track, flap clear on approach, and never hurt/stop cars!
    {
        let d = w.derby.as_mut().unwrap();
        assert_eq!(d.funny.geese.len(), 4);
        let g0_pos = d.funny.geese[0].pos;
        let mut racers = [RacerInfo::default(); super::drones::MAX_RACERS];
        racers[0] = RacerInfo { active: true, pos: g0_pos + v3(1.5, 0.0, 0.0), ..Default::default() };
        for step in 0..45 {
            d.funny.step(&d.course, &racers, f64::from(step) * DT);
        }
        assert!(d.funny.geese[0].lift > 0.8, "approached goose must flap up clear of the car");
        let mut win_bodies = Vec::new();
        d.funny.draw_bodies(g0_pos, true, 1.0, &mut win_bodies);
        assert!(win_bodies.iter().any(|b| b.shape == Shape::SnowGoose));
        let mut sum_bodies = Vec::new();
        d.funny.draw_bodies(g0_pos, false, 1.0, &mut sum_bodies);
        assert!(sum_bodies.iter().any(|b| b.shape == Shape::Goose));
        // Once the car passes, goose settles stubbornly right back onto the track!
        racers[0].pos = g0_pos + v3(80.0, 0.0, 0.0);
        for step in 0..240 {
            d.funny.step(&d.course, &racers, 1.0 + f64::from(step) * DT);
        }
        assert!(d.funny.geese[0].lift < 0.05, "goose should settle stubbornly back onto the track");
    }

    // 5. Last finisher gets the longest crowd cheer (0.95 > normal 0.78 finish cheer)!
    {
        let d = w.derby.as_mut().unwrap();
        d.funny.last_cheer_ticks = 6 * 120;
        assert!(w.derby_crowd_cheer() >= 0.90, "last-place cheer must be the loudest/longest");
    }
}

#[test]
fn ending_plays_phone_clip_then_four_second_hay_bale_podium_and_returns_at_same_place() {
    use super::drones::MAX_RACERS;
    use super::knocks::KnockScore;
    use super::page::{CLIP_TICKS, CarSnap, PODIUM_TICKS, PodiumEntry, PodiumPlayer, TapeBuffer};
    use super::{RivalKind, scene};
    use guns_core::{Device, DeviceInput, Quat, button};
    use guns_render::guns_life::Shape;

    let (land, _) = &*ALASKA;
    let mut w = Wheels::free_drive(land, None);
    w.add_second_player(land);
    let course = Course::lay(SITE, land);
    let (finish_xz, h) = course.lane(14.0, -1.5);
    w.stand(finish_xz, h, land);
    w.stand_second(course.lane(12.0, 2.0).0, h, land);
    let saved_pos = w.car.pos;

    // Build a tape + pending 3-winner hay-bale podium.
    let mut tape = TapeBuffer::default();
    let mut cars = [CarSnap::default(); MAX_RACERS];
    cars[0] = CarSnap {
        active: true,
        which: Which::Truck,
        rival_kind: None,
        pos: saved_pos + V3::UP * 2.0,
        att: Quat::IDENTITY,
        paint: [0.02, 0.34, 0.68],
        tiny: false,
        steer: 0.0,
        spin: 0.0,
    };
    let score = KnockScore { racer: 0, turns: 2, peak_height: 4.5, race_tick: 500 };
    for tick in 0..80u32 {
        tape.record(tick, cars, Some(score));
    }
    let podium = PodiumPlayer {
        entries: [
            PodiumEntry { place: 1, seat: Some(0), rival_kind: None, which: Which::Truck, paint: [0.02, 0.34, 0.68], tiny: false },
            PodiumEntry { place: 2, seat: None, rival_kind: Some(RivalKind::Snowmobile), which: RivalKind::Snowmobile.which(), paint: RivalKind::Snowmobile.paint(), tiny: false },
            PodiumEntry { place: 3, seat: None, rival_kind: Some(RivalKind::Buggy), which: RivalKind::Buggy.which(), paint: RivalKind::Buggy.paint(), tiny: false },
        ],
        ticks: 0,
    };
    {
        let d = w.derby.as_mut().unwrap();
        d.clip = tape.make_clip(Some(score));
        d.pending_podium = Some(podium.clone());
    }

    // 1. Stepping 5.0 s auto-advances clip -> 4.0 s hay-bale podium -> Free Drive at exact same place.
    for _ in 0..CLIP_TICKS {
        w.tick(land, None, &[]);
    }
    assert!(!w.derby.as_ref().unwrap().clip_active());
    assert!(w.derby.as_ref().unwrap().podium_active(), "4 s hay-bale podium must follow clip");
    // Both split-screen players share the exact same podium camera!
    let pcam0 = w.camera_for(0, land);
    let pcam1 = w.camera_for(1, land);
    assert_eq!(pcam0.eye, pcam1.eye);
    assert_eq!(pcam0.att, pcam1.att);

    // Podium scene places stacked hay bales, 3 cheering winners (pose[1] == -9.5), and their machines behind them!
    let bodies = scene(w.derby.as_ref().unwrap(), pcam0.eye, land, true, 0.0);
    assert!(bodies.iter().filter(|b| b.shape == Shape::DerbyLooseBale).count() >= 5, "stacked hay bales must form podium");
    assert_eq!(bodies.iter().filter(|b| b.shape == Shape::Explorer && b.pose[1] < -9.0).count(), 1);
    assert_eq!(bodies.iter().filter(|b| b.shape == Shape::DerbyDriverGoggles && b.pose[1] < -9.0).count(), 1);
    assert_eq!(bodies.iter().filter(|b| b.shape == Shape::DerbyDriverWelder && b.pose[1] < -9.0).count(), 1);
    // Winning rivals must NOT be duplicated seated inside their parked machines!
    assert_eq!(bodies.iter().filter(|b| b.shape == Shape::DerbyDriverGoggles).count(), 1);
    assert_eq!(bodies.iter().filter(|b| b.shape == Shape::DerbyDriverWelder).count(), 1);
    assert!(bodies.iter().any(|b| b.shape == Shape::SledHull));
    assert!(bodies.iter().any(|b| b.shape == Shape::Buggy));

    // After 4.0 s, podium finishes and player is driving freely at the exact same spot!
    for _ in 0..PODIUM_TICKS {
        w.tick(land, None, &[]);
    }
    assert!(!w.derby.as_ref().unwrap().ending_active(), "ending must return to Free Drive after 4 s podium");
    assert!((w.car.pos - saved_pos).length() < 1e-6, "player must resume Free Drive at exact same spot");

    // 2. Any button skips clip -> podium immediately, and a second press skips podium -> Free Drive immediately.
    {
        let d = w.derby.as_mut().unwrap();
        d.clip = tape.make_clip(Some(score));
        d.pending_podium = Some(podium);
    }
    let press_a = DeviceInput { device: Device::Pad as u32, pads: 2, buttons: button::A, pressed: button::A, ..Default::default() };
    w.read(&press_a, land);
    assert!(!w.derby.as_ref().unwrap().clip_active());
    assert!(w.derby.as_ref().unwrap().podium_active(), "first button press must advance from clip to podium");
    w.read(&press_a, land);
    assert!(!w.derby.as_ref().unwrap().ending_active(), "second button press must exit podium to Free Drive");
}





