//! `guns engine OUT [WIDTHxHEIGHT] [mac|tv] [views]`: inspect the fire engine, the station,
//! en-route siren traffic, roof cannon, handheld hose, split screen, winter ice rink, and end.

use guns_app::blaze::{Blaze, Site};
use guns_app::blaze::engine::Duty;
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Land};
use guns_core::math::{atan2, sin_cos};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Held, Quat, V3, button, v3};
use guns_render::Quality;
use guns_render::guns_life::fire::Tuning;

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns engine OUT [WIDTHxHEIGHT] [mac|tv] [views]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let (name, tier) = if args.get(2).is_some_and(|t| t == "tv") {
        ("tv", Quality::TV)
    } else {
        ("mac", Quality::MAC)
    };
    let filter = args.get(3).map(String::as_str);
    let want = |shot: &str| filter.is_none_or(|f| f == "all" || f.split(',').any(|v| v == shot));

    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
    let land = stage.load_all(&files).expect("the Alaska map");

    let make_app = |view: &str| {
        let cfg = crate::player::known(&format!("begun yes\nover alaska-drive\nabout {view}\n"));
        let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
        app.set_shape(size);
        app
    };

    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };

    let snap_cam = |stage: &mut crate::offscreen::Stage, app: &mut App, eye: V3, focus: V3, fov: f64, label: &str| {
        stage.cut(app);
        stage.show_life(app);
        if let Some(blaze) = app.blaze.as_deref() {
            stage.life().show_fire(&blaze.fire, &blaze.spray, eye, |e, n| land.height(e, n));
        }
        let mut view = app.scene();
        view.camera.eye = eye;
        view.camera.att = Quat::look(focus - eye, V3::UP);
        view.camera.fov_y = deg(fov);
        let path = format!("{dir}/{name}-{label}.png");
        stage.picture(&view).save(&path);
        println!("{path}");
    };

    let snap_game = |stage: &mut crate::offscreen::Stage, app: &mut App, label: &str| {
        let path = format!("{dir}/{name}-{label}.png");
        stage.picture_of(app).save(&path);
        println!("{path}");
    };

    // 1 & 2. The station by day and at dusk, with the lime-yellow engine standing outside (lamps off).
    for (label, hour) in [("station-day", 13.0), ("station-dusk", 19.35)] {
        if !want(label) {
            continue;
        }
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, hour, 0.0);
        let st = w.fire_station.clone();
        let (s, c) = sin_cos(st.heading);
        let fwd = v3(s, 0.0, c);
        let right = v3(c, 0.0, -s);
        // Park player's pickup slightly down the street so it isn't in the way of the station shot
        let park = st.at + fwd * 22.0 + right * 28.0;
        w.stand([park.x, park.z], st.heading + 1.5, &land);
        app.drive(w);
        for f in 0..=18 {
            app.advance(f as f64 / 60.0, &idle);
        }
        let eye = st.at + fwd * 27.5 - right * 11.5 + V3::UP * 5.2;
        let focus = st.at + fwd * 4.5 + right * 1.0 + V3::UP * 3.6;
        snap_cam(&mut stage, &mut app, eye, focus, 42.0, label);
    }

    // 3..6. The fire engine from four sides (front, left, right, rear) on open apron/street.
    let sides = [
        ("engine-front", v3(4.6, 2.3, 8.2)),
        ("engine-left", v3(-10.4, 2.2, 0.2)),
        ("engine-right", v3(10.4, 2.2, 0.2)),
        ("engine-rear", v3(-4.8, 2.6, -9.2)),
    ];
    for (label, offset) in sides {
        if !want(label) {
            continue;
        }
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.0, 0.0);
        let st = w.fire_station.clone();
        w.pick_car(Which::FireEngine, &land);
        // Place on the clear paved street right in front of the station (no foreground trees)
        let (s, c) = sin_cos(st.heading);
        let street_pt = [st.at.x + s * 22.0 + c * 12.0, st.at.z + c * 22.0 - s * 12.0];
        w.stand(street_pt, st.heading + deg(90.0), &land);
        w.fire_rig[0].lamps = true;
        w.fire_rig[0].cannon_yaw = 0.25;
        w.fire_rig[0].cannon_pitch = 0.18;
        w.cars.left = 0.0;
        app.drive(w);
        for f in 0..=18 {
            app.advance(f as f64 / 60.0, &idle);
        }
        let car = &app.driving().unwrap().car;
        let eye = car.floor() + car.att.rotate(offset);
        let focus = car.floor() + car.att.rotate(v3(0.0, 1.55, -0.35));
        snap_cam(&mut stage, &mut app, eye, focus, 38.0, label);
    }

    // 7. From the driver's seat inside the cab (dashboard, wheel, lit switches, second seat, road ahead).
    if want("engine-seat") {
        let mut app = make_app("cockpit");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.0);
        let st = w.fire_station.clone();
        w.pick_car(Which::FireEngine, &land);
        w.stand([st.engine_at[0] + 18.0, st.engine_at[1] + 10.0], deg(180.0), &land);
        w.inside = true;
        w.fire_rig[0].lamps = true;
        w.cars.left = 0.0;
        app.drive(w);
        for f in 0..=18 {
            app.advance(f as f64 / 60.0, &idle);
        }
        snap_game(&mut stage, &mut app, "engine-seat");
    }

    // 8. On the way with lamps & siren at night (hour 3.0 = Alaska winter night), traffic cars pulled over!
    if want("night-siren") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 3.0, 0.0);
        w.pick_car(Which::FireEngine, &land);
        // Spawn on the busy arterial right beside Free Drive departure so live traffic vehicles pull over ahead!
        let dep = guns_app::wheels::highway::DEPARTURE;
        let mut start = dep;
        let mut hdg = deg(180.0);
        if let Some(built) = land.built()
            && let Some(spot) = built.roads.nearest_drivable(dep, 0.0, 80.0)
        {
            let (pt, rh) = built.roads.along(spot.way, spot.along);
            start = pt;
            hdg = rh;
        }
        w.stand(start, hdg, &land);
        w.fire_rig[0].lamps = true;
        w.fire_rig[0].siren = true;
        w.cars.left = 0.0;
        app.drive(w);
        let mut b = Blaze::begin(Site::Shed, 7, &land, Duty::air_of(app.driving().unwrap()), Duty::tuning(true));
        for _ in 0..120 * 15 {
            b.step(&land);
        }
        app.blaze = Some(Box::new(b));
        let go = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 0.45], ..Default::default() };
        for f in 0..=260 {
            app.advance(f as f64 / 60.0, &go);
        }
        snap_game(&mut stage, &mut app, "night-siren");
    }

    // Open, tree-free side of the shed beside the road (heading 2.35 rad, 22 m out — clear sightline).
    let clear_spot = |mid: V3, dist: f64, angle: f64| -> ([f64; 2], f64) {
        let off = V3::from_heading(angle, 0.0) * dist;
        let at = [mid.x + off.x, mid.z + off.z];
        (at, atan2(-off.x, -off.z))
    };

    // 9. At the fire with the roof cannon spraying + soft landing ring + minimal tank gauge.
    if want("at-fire-cannon") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.0);
        w.pick_car(Which::FireEngine, &land);
        let mut b = Blaze::begin(Site::Shed, 7, &land, Duty::air_of(&w), Duty::tuning(true));
        for _ in 0..120 * 50 {
            b.step(&land);
        }
        let (at, hdg) = clear_spot(b.middle(), 21.0, 2.35);
        w.stand(at, hdg, &land);
        w.fire_rig[0].lamps = true;
        w.fire_rig[0].litres = 2_850.0;
        w.fire_duty.taught_water = true;
        w.cars.left = 0.0;
        app.drive(w);
        app.blaze = Some(Box::new(b));
        let spray = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 1.0], ..Default::default() };
        for f in 0..=150 {
            app.advance(f as f64 / 60.0, &spray);
        }
        snap_game(&mut stage, &mut app, "at-fire-cannon");
    }

    // 10. Hose in hand on foot beside the fire engine, yellow supply line on the snow, leaning into spray.
    if want("at-fire-hose") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.0);
        w.pick_car(Which::FireEngine, &land);
        let mut b = Blaze::begin(Site::Shed, 7, &land, Duty::air_of(&w), Duty::tuning(true));
        for _ in 0..120 * 50 {
            b.step(&land);
        }
        let (at, hdg) = clear_spot(b.middle(), 22.0, 2.35);
        w.stand(at, hdg, &land);
        w.fire_rig[0].lamps = true;
        w.fire_rig[0].litres = 3_100.0;
        w.fire_duty.taught_water = true;
        w.get_out(&land);
        w.cars.left = 0.0;
        app.drive(w);
        app.blaze = Some(Box::new(b));
        // Walk 3.5 m left and slightly forward out from the side of the engine into clear snow, then spray!
        let walk_out = DeviceInput { device: Device::Pad as u32, pads: 1, left: [-0.85, 0.65], ..Default::default() };
        let spray = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 1.0], ..Default::default() };
        for f in 0..=190 {
            let inp = if f < 85 { walk_out } else { spray };
            app.advance(f as f64 / 60.0, &inp);
        }
        snap_game(&mut stage, &mut app, "at-fire-hose");
    }

    // 11. Split screen: P1 spraying roof cannon + P2 on foot holding handheld hose from the one engine.
    if want("split-screen") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.0);
        w.pick_car(Which::FireEngine, &land);
        let mut b = Blaze::begin(Site::Shed, 7, &land, Duty::air_of(&w), Duty::tuning(true));
        for _ in 0..120 * 50 {
            b.step(&land);
        }
        let (at, hdg) = clear_spot(b.middle(), 21.0, 2.35);
        w.stand(at, hdg, &land);
        w.fire_rig[0].lamps = true;
        w.fire_rig[0].litres = 2_600.0;
        w.fire_duty.taught_water = true;
        w.add_second_player(&land);
        w.cars.left = 0.0;
        app.drive(w);
        app.blaze = Some(Box::new(b));
        // Let P2 stand still briefly, step out on foot, walk clear beside the engine, then both spray together!
        let p1_spray = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 1.0], ..Default::default() };
        let p2_idle = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
        let p2_out = DeviceInput { device: Device::Pad as u32, pads: 2, pressed: button::A, ..Default::default() };
        let p2_walk = DeviceInput { device: Device::Pad as u32, pads: 2, left: [-0.85, 0.70], ..Default::default() };
        let p2_spray = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 1.0], ..Default::default() };
        let mut pads = [
            Held { id: 1, model: 1, input: p1_spray },
            Held { id: 2, model: 2, input: p2_idle },
        ];
        for f in 0..=210 {
            pads[1].input = if f < 16 {
                p2_idle
            } else if f == 16 {
                p2_out
            } else if f < 105 {
                p2_walk
            } else {
                p2_spray
            };
            app.advance_all(f as f64 / 60.0, &pads);
        }
        snap_game(&mut stage, &mut app, "split-screen");
    }

    // 12. The winter ice rink beside the shed: engine spinning its wheels leaving after 3 minutes of runoff.
    if want("ice-rink") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.0, 0.0);
        w.pick_car(Which::FireEngine, &land);
        let mut b = Blaze::begin(Site::Shed, 9, &land, Duty::air_of(&w), Tuning::default());
        let mid = b.middle();
        // Open meadow side below the shed (clear of foreground spruce trees!)
        let (at, hdg) = clear_spot(mid, 14.0, 2.35);
        let spot = v3(at[0], land.height(at[0], at[1]), at[1]);
        for dx in [-4.0, -2.0, 0.0, 2.0, 4.0] {
            for dz in [-4.0, -2.0, 0.0, 2.0, 4.0] {
                b.fire.strike(spot + v3(dx, 0.0, dz), 3.0, 180.0, false);
            }
        }
        for _ in 0..120 * 150 {
            b.step(&land);
        }
        w.stand([spot.x, spot.z], hdg + deg(65.0), &land);
        w.fire_duty.rink.update_from(&b);
        w.fire_rig[0].lamps = true;
        w.cars.left = 0.0;
        app.drive(w);
        let go_turn = DeviceInput {
            device: Device::Pad as u32,
            pads: 1,
            left: [0.55, 0.0],
            triggers: [0.0, 1.0],
            ..Default::default()
        };
        for f in 0..=90 {
            app.advance(f as f64 / 60.0, &go_turn);
        }
        app.blaze = Some(Box::new(b));
        let car = &app.driving().unwrap().car;
        let eye = car.floor() + car.att.rotate(v3(-6.2, 2.5, -8.2));
        let focus = car.floor() + car.att.rotate(v3(0.0, 1.3, 0.0));
        snap_cam(&mut stage, &mut app, eye, focus, 42.0, "ice-rink");
    }

    // 13. The end (Out): last steam, lamps still turning, 3-second look, one short standing/best line.
    if want("end-out") {
        let mut app = make_app("chase");
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.0);
        w.pick_car(Which::FireEngine, &land);
        let mut b = Blaze::begin(Site::Shed, 11, &land, Duty::air_of(&w), Duty::tuning(true));
        for _ in 0..120 * 50 {
            b.step(&land);
        }
        let mid = b.middle();
        for _ in 0..5 {
            b.fire.strike(mid + v3(3.5, 2.0, 0.0), 14.0, 6_000.0, true);
            b.fire.strike(mid + v3(-2.5, 3.0, 0.0), 14.0, 6_000.0, true);
        }
        for _ in 0..120 * 12 {
            b.step(&land);
        }
        let (at, hdg) = clear_spot(mid, 21.0, 2.35);
        w.stand(at, hdg, &land);
        w.fire_rig[0].lamps = true;
        w.fire_duty.was_at_fire = true;
        w.fire_duty.taught_water = true;
        w.cars.left = 0.0;
        app.drive(w);
        app.blaze = Some(Box::new(b));
        for f in 0..=48 {
            app.advance(f as f64 / 60.0, &idle);
        }
        snap_game(&mut stage, &mut app, "end-out");
    }

    let _ = DT;
}
