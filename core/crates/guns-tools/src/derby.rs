//! Offscreen picture tour of the drone race (`guns derby OUT [WIDTHxHEIGHT] [mac|tv]`).
use guns_app::wheels::derby::course::{Course, SITE};
use guns_app::wheels::derby::drones::{DroneKind, MAX_RACERS};
use guns_app::wheels::derby::knocks::KnockScore;
use guns_app::wheels::derby::page::{CarSnap, TapeBuffer};
use guns_app::wheels::{Wheels, Which};
use guns_app::{App, Go};
use guns_core::math::atan2;
use guns_core::{DT, Device, DeviceInput, Held, Quat, V3, v3};
use guns_render::Quality;

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns derby OUT [WIDTHxHEIGHT] [mac|tv]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let want_tier = args.get(2).map(String::as_str);
    let want_shot = args.get(3).map(String::as_str);
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");

    for (name, tier) in [("tv", Quality::TV), ("mac", Quality::MAC)] {
        if want_tier.is_some_and(|s| s != name) {
            continue;
        }
        let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
        let land = stage.load_all(&files).expect("the Alaska map");
        stage.load_pickup(&assets);
        let course = Course::lay(SITE, &land);
        let wants = |label: &str| want_shot.is_none_or(|s| s.split(',').any(|item| item == label));

        let mut snap = |label: &str, app: &mut App| {
            stage.cut(app);
            stage.draw_app(app);
            let path = format!("{dir}/{name}-{label}.png");
            stage.picture_of(app).save(&path);
            let (lt, lc) = stage.land().geometry();
            let (bt, bc) = stage.life().body_geometry();
            println!("{path} land=({lt},{lc}) bodies=({bt},{bc})");
        };

        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        let go_pad = DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0, 0.85], ..Default::default() };

        let make_app = |cockpit: bool, day: f64, hour: f64, which: Which, at: [f64; 2], heading: f64| {
            let line = if cockpit { "about cockpit\n" } else { "view chase\n" };
            let cfg = crate::player::known(&format!("begun yes\nover alaska-drive\n{line}"));
            let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
            app.set_shape(size);
            app.advance(0.0, &idle);
            app.fly_to(Go::Drive, &idle);
            let mut w = Wheels::free_drive(&land, None);
            (w.sky.day, w.sky.hour, w.sky.phase) = (day, hour, 0.0);
            w.pick_car(which, &land);
            w.cars.left = 0.0;
            w.stand(at, heading, &land);
            w.inside = cockpit;
            w.hands.gentle = true;
            app.drive(w);
            app
        };

        // Start a fresh race cleanly past GREEN lights, optionally staging the whole pack mid-course at speed.
        let start_race = |app: &mut App, extra_frames: u32, input: DeviceInput| {
            for f in 1..=130 {
                app.advance(f as f64 / 60.0, &idle);
            }
            for f in 1..=extra_frames {
                app.advance((130 + f) as f64 / 60.0, &input);
            }
        };

        let stage_mid_race = |app: &mut App, d_along: f64, speed: f64, offsets: &[(f64, f64)]| {
            start_race(app, 10, go_pad);
            let w = app.driving_mut().unwrap();
            let (p_at, p_h) = course.lane(d_along, -1.6);
            w.stand(p_at, p_h, &land);
            w.car.vel = V3::from_heading(p_h, 0.0) * speed;
            let d = w.derby_mut().unwrap();
            if let Some(r0) = d.race[0].as_mut() {
                r0.distance = d_along;
                r0.ticks = r0.ticks.max(1200);
            }
            for (i, rv) in d.rivals.iter_mut().enumerate() {
                let (dd, side) = offsets.get(i).copied().unwrap_or((6.0 + i as f64 * 4.5, if i % 2 == 0 { 1.8 } else { -1.8 }));
                let dist = d_along + dd;
                let (ra, rh) = course.lane(dist, side);
                let ry = course.bed_y_at(course.grid_s + dist) + 0.06;
                rv.car = guns_flight::car::Car::new(rv.which.make(), ra, rh, ry);
                rv.car.vel = V3::from_heading(rh, 0.0) * (speed * 0.96);
                rv.before_pos = rv.car.pos;
                rv.before_att = rv.car.att;
                rv.shown_pos = rv.car.pos;
                rv.shown_att = rv.car.att;
                rv.distance = dist;
                rv.moving = true;
            }
        };

        // 1. From the road approaching the property entrance and DRONE RACE sign.
        if wants("road") {
            let at = SITE.world([-78.0, -SITE.road_dist]);
            let aim = SITE.world([-10.0, 2.0]);
            let h = atan2(aim[0] - at[0], aim[1] - at[1]);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            for f in 1..=20 { app.advance(f as f64 / 60.0, &idle); }
            snap("road", &mut app);
        }

        // 2. On the start/finish line with the five shed rivals staged and amber lights lit.
        if wants("line") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            for f in 1..=60 { app.advance(f as f64 / 60.0, &idle); }
            snap("line", &mut app);
        }

        // 3. From behind in the pack just after green light.
        if wants("pack") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Rally, at, h);
            start_race(&mut app, 110, go_pad);
            snap("pack", &mut app);
        }

        // 4. From the driver's seat (cockpit) in the pack.
        if wants("seat") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(true, 60.0, 13.0, Which::Truck, at, h);
            start_race(&mut app, 95, go_pad);
            snap("seat", &mut app);
        }

        // 5. A drone aboard (on the roof + wordless quad badge beside the place card).
        if wants("aboard") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            start_race(&mut app, 80, go_pad);
            app.driving_mut().unwrap().derby_mut().unwrap().drones.give(0, DroneKind::Chaser);
            for f in 1..=10 { app.advance((210 + f) as f64 / 60.0, &go_pad); }
            snap("aboard", &mut app);
        }

        // 6. Chaser at work (mid-race: boxing glove drone visibly diving ahead/above + blinking warning).
        if wants("chaser") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(&mut app, 45.0, 15.0, &[(10.0, 1.8), (16.0, -1.8), (22.0, 2.0), (-8.0, 1.6), (28.0, 0.0), (13.0, -0.5)]);
            for f in 1..=8 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            {
                let w = app.driving_mut().unwrap();
                let car_pos = w.car.pos;
                let car_fwd = w.car.att.forward();
                let d = w.derby_mut().unwrap();
                let racers = d.last_racers;
                let c = d.course.clone();
                d.drones.launch(&c, &racers, 2, DroneKind::Chaser);
                if let Some(ch) = d.drones.active.last_mut() {
                    ch.target = 0;
                    ch.pos = car_pos + V3::UP * 3.1 + car_fwd * 4.2;
                    ch.vel = -car_fwd * 2.0;
                    ch.phase = guns_app::wheels::derby::drones::FlightPhase::Drop;
                }
            }
            for f in 1..=3 { app.advance((153 + f) as f64 / 60.0, &go_pad); }
            snap("chaser", &mut app);
        }

        // 7. Splatter at work (mid-race at speed with wet ragged slush lumps & sliding drips, clear middle third).
        if wants("splatter") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(&mut app, 95.0, 16.0, &[(9.0, 1.6), (15.0, -1.4), (21.0, 2.0), (5.0, 2.2), (26.0, 0.0), (12.0, -0.2)]);
            app.driving_mut().unwrap().derby_mut().unwrap().drones.splatter[0] = (175, 4242);
            for f in 1..=10 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("splatter", &mut app);
        }

        // 8. Tow at work (visible thin tow cable pulling ahead).
        if wants("tow") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            start_race(&mut app, 85, go_pad);
            {
                let d = app.driving_mut().unwrap().derby_mut().unwrap();
                let racers = d.last_racers;
                let c = d.course.clone();
                d.drones.launch(&c, &racers, 0, DroneKind::Tow);
            }
            for f in 1..=18 { app.advance((215 + f) as f64 / 60.0, &go_pad); }
            snap("tow", &mut app);
        }

        // 9. Umbrella at work (green shield drone hovering above the roof).
        if wants("umbrella") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            start_race(&mut app, 85, go_pad);
            {
                let d = app.driving_mut().unwrap().derby_mut().unwrap();
                let racers = d.last_racers;
                let c = d.course.clone();
                d.drones.launch(&c, &racers, 0, DroneKind::Umbrella);
            }
            for f in 1..=14 { app.advance((215 + f) as f64 / 60.0, &go_pad); }
            snap("umbrella", &mut app);
        }

        // 10. A knock in the air (truck upside down over the snow-banked track with debris & rivals below).
        if wants("knock") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(true, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(&mut app, 62.0, 16.0, &[(8.0, 1.8), (14.0, -1.6), (20.0, 1.2), (-6.0, 2.0), (24.0, -0.5), (10.0, 0.2)]);
            {
                let w = app.driving_mut().unwrap();
                let mut car = w.car.clone();
                let d = w.derby_mut().unwrap();
                let c = d.course.clone();
                d.knocks.trigger(0, &mut car, &c, 1337, false, 400);
                w.car = car;
            }
            for f in 1..=21 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("knock", &mut app);
        }

        // 11. The big ramp (winter shovelled snow with boards + summer shed-scrap earth ramp from both ends).
        if wants("ramp") {
            let [rx, rz] = SITE.world([-84.0, 0.0]);
            let mut app = make_app(false, 60.0, 13.0, Which::Buggy, [rx, rz], course.ramp_heading);
            app.driving_mut().unwrap().car.vel = V3::from_heading(course.ramp_heading, 0.0) * 26.0;
            for f in 1..=86 { app.advance(f as f64 / 60.0, &go_pad); }
            snap("ramp", &mut app);
        }
        if wants("ramp-summer") {
            // Summer ramp approach (plywood lip + tyres/pallets/logs) and back view (yellow tractor bucket lip).
            let [rx, rz] = SITE.world([-86.0, 3.5]);
            let mut app = make_app(false, 200.0, 13.0, Which::Buggy, [rx, rz], course.ramp_heading - 0.14);
            app.driving_mut().unwrap().car.vel = V3::from_heading(course.ramp_heading, 0.0) * 10.0;
            for f in 1..=6 { app.advance(f as f64 / 60.0, &idle); }
            snap("ramp-summer", &mut app);
            let [bx, bz] = SITE.world([-22.0, -3.5]);
            let mut app2 = make_app(false, 200.0, 13.0, Which::Buggy, [bx, bz], course.ramp_heading + core::f64::consts::PI + 0.14);
            for f in 1..=4 { app2.advance(f as f64 / 60.0, &idle); }
            snap("ramp-summer-bucket", &mut app2);
        }

        // 12. The open-ended barn (approach showing the 5.5 m doorway and bypass).
        if wants("barn") {
            let (at, h) = course.lane(260.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            app.driving_mut().unwrap().car.vel = V3::from_heading(h, 0.0) * 14.0;
            for f in 1..=22 { app.advance(f as f64 / 60.0, &go_pad); }
            snap("barn", &mut app);
        }

        // 12b. The pack in the barn (6 machines charging through the 5.5 m doorway & outer bypass!).
        if wants("barn-pack") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(
                &mut app,
                274.0,
                14.5,
                &[(9.0, 0.4), (16.0, -0.8), (12.0, 6.2), (22.0, 0.2), (5.5, 1.3), (13.0, 0.0)],
            );
            for f in 1..=14 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("barn-pack", &mut app);
        }

        // 12c. The pond at speed from the driver's seat (cockpit view across the glossy frozen pond).
        if wants("pond-seat") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(true, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(
                &mut app,
                118.0,
                17.5,
                &[(11.0, 2.2), (18.0, -1.6), (25.0, 1.4), (7.0, 2.8), (30.0, 0.2), (15.0, 0.4)],
            );
            for f in 1..=16 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("pond-seat", &mut app);
        }

        // 12d. The crowd close up (racing right past the start paddock bales, cheering fans, soup trailer, & fire drum).
        if wants("crowd") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            stage_mid_race(&mut app, -14.0, 14.0, &[(10.0, -2.0), (16.0, 1.5), (22.0, -1.2), (6.0, 2.2), (26.0, 0.0), (13.0, 0.4)]);
            // Place player close along the crowd side of the track (still facing along track so race HUD stays clean!).
            let (p_at, p_h) = course.lane(-11.0, 3.0);
            {
                let w = app.driving_mut().unwrap();
                w.stand(p_at, p_h + 0.16, &land);
                w.car.vel = V3::from_heading(p_h, 0.0) * 14.0;
                let d = w.derby_mut().unwrap();
                if let Some(r0) = d.race[0].as_mut() { r0.distance = -11.0; }
                d.knocks.states[2].active = true;
                d.last_racers[2].active = true;
                d.last_racers[2].pos = v3(SITE.world([10.0, 0.0])[0], course.base_y + 3.5, SITE.world([10.0, 0.0])[1]);
            }
            for f in 1..=8 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("crowd", &mut app);
        }

        // 13. The finish (large place card + gold star right after crossing the line).
        if wants("finish") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            start_race(&mut app, 65, go_pad);
            {
                let d = app.driving_mut().unwrap().derby_mut().unwrap();
                if let Some(r) = d.race[0].as_mut() {
                    r.place = 1;
                    r.result = Some((120 * 112, true));
                }
                d.clip = None;
            }
            snap("finish", &mut app);
        }

        // 14. The post-finish crowd-phone highlight clip (upright frame, eye + viral view count).
        if wants("clip") {
            let (at, h) = course.lane(30.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            let mut tape = TapeBuffer::default();
            let score = KnockScore { racer: 0, turns: 2, peak_height: 4.8, race_tick: 600 };
            for t in 0..700u32 {
                let prog = (f64::from(t) / 700.0).clamp(0.0, 1.0);
                let mut cars = [CarSnap::default(); MAX_RACERS];
                let d_car = 20.0 + prog * 45.0;
                let ([cx, cz], ch) = course.lane(d_car, 0.0);
                let cy = course.bed_y_at(course.grid_s + d_car);
                let jump_y = (4.0 * prog * (1.0 - prog) * 4.5).max(0.0);
                let flip = Quat::from_heading_pitch_bank(ch, 0.0, 0.0)
                    * Quat::from_axis_angle(V3::FORWARD, prog * 2.0 * core::f64::consts::TAU);
                cars[0] = CarSnap {
                    active: true,
                    which: Which::Truck,
                    rival_kind: None,
                    pos: v3(cx, cy + Which::Truck.make().high + jump_y, cz),
                    att: flip,
                    paint: [0.02, 0.34, 0.68],
                    tiny: false,
                    steer: 0.0,
                    spin: prog * 40.0,
                };
                for i in 0..6 {
                    let d_rv = 12.0 + i as f64 * 5.0 + prog * 40.0;
                    let ([rx, rz], rh) = course.lane(d_rv, (i as f64 - 2.5) * 2.0);
                    let ry = course.bed_y_at(course.grid_s + d_rv);
                    let rk = guns_app::wheels::derby::RivalKind::ALL[i];
                    cars[2 + i] = CarSnap {
                        active: true,
                        which: rk.which(),
                        rival_kind: Some(rk),
                        pos: v3(rx, ry + rk.which().make().high, rz),
                        att: Quat::from_heading_pitch_bank(rh, 0.0, 0.0),
                        paint: rk.paint(),
                        tiny: rk.tiny(),
                        steer: 0.0,
                        spin: prog * 40.0,
                    };
                }
                tape.record(t, cars, Some(score));
            }
            let mut clip = tape.make_clip(Some(score)).unwrap();
            clip.ticks = 260; // mid-air tumble with climbing view count
            app.driving_mut().unwrap().derby_mut().unwrap().clip = Some(clip);
            for f in 1..=4 { app.advance(f as f64 / 60.0, &idle); }
            snap("clip", &mut app);
        }

        // 14b. The 4 s post-clip hay-bale podium (three winners on hay bales with machines behind them).
        if wants("podium") {
            use guns_app::wheels::derby::RivalKind;
            use guns_app::wheels::derby::page::{PodiumEntry, PodiumPlayer};
            let (at, h) = course.lane(5.0, 0.0);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at, h);
            let entries = [
                PodiumEntry {
                    place: 1,
                    seat: Some(0),
                    rival_kind: None,
                    which: Which::Truck,
                    paint: [0.02, 0.34, 0.68],
                    tiny: false,
                },
                PodiumEntry {
                    place: 2,
                    seat: None,
                    rival_kind: Some(RivalKind::Snowmobile),
                    which: RivalKind::Snowmobile.which(),
                    paint: RivalKind::Snowmobile.paint(),
                    tiny: false,
                },
                PodiumEntry {
                    place: 3,
                    seat: None,
                    rival_kind: Some(RivalKind::Buggy),
                    which: RivalKind::Buggy.which(),
                    paint: RivalKind::Buggy.paint(),
                    tiny: false,
                },
            ];
            {
                let d = app.driving_mut().unwrap().derby_mut().unwrap();
                d.podium = Some(PodiumPlayer { entries, ticks: 120 });
                d.race[0] = Some(guns_app::wheels::derby::Race {
                    ticks: 120 * 120,
                    distance: 3.0 * course.circuit.length,
                    still: 0,
                    wrong_way: 0,
                    which: Which::Truck,
                    place: 1,
                    result: Some((120 * 115, true)),
                });
            }
            for f in 1..=2 { app.advance(f as f64 / 60.0, &idle); }
            snap("podium", &mut app);
        }

        // 15. Split screen (two players racing side by side in the pack past Turn 1).
        if wants("split") {
            let (at1, h) = course.lane(-2.0, -2.5);
            let mut app = make_app(false, 60.0, 13.0, Which::Truck, at1, h);
            {
                let w = app.driving_mut().unwrap();
                w.add_second_player(&land);
                w.stand_second(course.lane(-2.0, 2.5).0, h, &land);
            }
            let pad_idle = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
            let pad_go = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 0.85], ..Default::default() };
            let mut held = [1, 2].map(|id| Held { id, model: id, input: pad_idle });
            for f in 1..=140 {
                let input = if f < 130 { pad_idle } else { pad_go };
                held[0].input = input;
                held[1].input = input;
                app.advance_all(f as f64 / 60.0, &held);
            }
            // Move both players & 4 rivals into live pack action approaching Turn 1!
            {
                let w = app.driving_mut().unwrap();
                let (p1_at, h1) = course.lane(52.0, -2.0);
                let (p2_at, h2) = course.lane(56.0, 2.0);
                w.stand(p1_at, h1, &land);
                w.car.vel = V3::from_heading(h1, 0.0) * 15.5;
                w.stand_second(p2_at, h2, &land);
                if let Some(c) = w.companion_mut() {
                    c.car.vel = V3::from_heading(h2, 0.0) * 15.5;
                }
                let d = w.derby_mut().unwrap();
                if let Some(r0) = d.race[0].as_mut() { r0.distance = 52.0; r0.ticks = r0.ticks.max(720); }
                if let Some(r1) = d.race[1].as_mut() { r1.distance = 56.0; r1.ticks = r1.ticks.max(720); }
                for (i, rv) in d.rivals.iter_mut().enumerate() {
                    let dist = 62.0 + i as f64 * 5.5;
                    let side = if i % 2 == 0 { -1.8 } else { 1.8 };
                    let (ra, rh) = course.lane(dist, side);
                    rv.car = guns_flight::car::Car::new(rv.which.make(), ra, rh, course.bed_y_at(course.grid_s + dist) + 0.06);
                    rv.car.vel = V3::from_heading(rh, 0.0) * 15.0;
                    rv.before_pos = rv.car.pos;
                    rv.before_att = rv.car.att;
                    rv.shown_pos = rv.car.pos;
                    rv.shown_att = rv.car.att;
                    rv.distance = dist;
                    rv.moving = true;
                }
            }
            for f in 1..=20 {
                held[0].input = pad_go;
                held[1].input = pad_go;
                app.advance_all((140 + f) as f64 / 60.0, &held);
            }
            snap("split", &mut app);
        }

        // 16. Dusk with all lamps (Alaska March twilight hour=19.75 -> lamps=1.0, headlights, arch bulbs, lamp strings & fire glowing!).
        if wants("dusk") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 60.0, 19.75, Which::Truck, at, h);
            stage_mid_race(&mut app, -10.0, 13.0, &[(12.0, -2.0), (16.0, 2.0), (22.0, -1.6), (27.0, 1.8), (33.0, -1.2), (19.0, 0.4)]);
            for f in 1..=10 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("dusk", &mut app);
        }

        // 17. Summer (pack racing across the muddy pond and bare-earth grass-edged track throwing mud spray).
        if wants("summer") {
            let (at, h) = course.lane(-2.0, 0.0);
            let mut app = make_app(false, 185.0, 13.0, Which::Buggy, at, h);
            stage_mid_race(&mut app, 112.0, 16.0, &[(10.0, 1.8), (16.0, -1.5), (22.0, 1.6), (6.0, 2.2), (28.0, -0.4), (13.0, 0.3)]);
            for f in 1..=24 { app.advance((145 + f) as f64 / 60.0, &go_pad); }
            snap("summer", &mut app);
        }

        // 18-21. Before each bend: Turn 1 (yard -> pond), Pond apex (-> barn), Barn exit (-> S-trail), S-trail (-> ramp).
        for &(label, d_along, day) in &[
            ("bend1", 40.0_f64, 60.0_f64),
            ("bend2", 140.0, 60.0),
            ("bend3", 335.0, 60.0),
            ("bend4", 465.0, 60.0),
        ] {
            if wants(label) {
                let (at, h) = course.lane(d_along, 0.0);
                let mut app = make_app(false, day, 13.0, Which::Truck, at, h);
                app.driving_mut().unwrap().car.vel = V3::from_heading(h, 0.0) * 14.0;
                for f in 1..=12 { app.advance(f as f64 / 60.0, &go_pad); }
                snap(label, &mut app);
            }
        }

        // 22. Bird's-eye views from above (winter & summer) showing the whole ploughed track loop.
        for &(label, day) in &[("above", 60.0_f64), ("above-summer", 185.0_f64)] {
            if wants(label) {
                let (at, h) = course.lane(-2.0, 0.0);
                let mut app = make_app(false, day, 13.0, Which::Truck, at, h);
                for f in 1..=20 { app.advance(f as f64 / 60.0, &idle); }
                stage.cut(&mut app);
                stage.show_life(&mut app);
                let center = course.center;
                let eye = v3(center[0] - 55.0, course.base_y + 185.0, center[1] - 115.0);
                let aim = v3(center[0] + 6.0, course.base_y, center[1] + 5.0);
                let cam = guns_render::Camera {
                    eye,
                    att: Quat::look((aim - eye).unit(), V3::UP),
                    fov_y: guns_core::units::deg(54.0),
                    near: 1.0,
                };
                let frame = guns_core::Frame {
                    player: guns_core::JetFrame { id: guns_core::JetId(1), pos: eye + V3::UP * 5000.0, alive: false, ..Default::default() },
                    ..Default::default()
                };
                let light = guns_render::Light { sun: V3::from_heading(guns_core::units::deg(145.0), guns_core::units::deg(28.0)) };
                let scene = guns_render::Scene {
                    camera: cam,
                    seat: guns_render::Seat::Outside,
                    light,
                    weather: guns_render::Weather::default(),
                    time: 1.0,
                    exposure: 1.0,
                    frame: &frame,
                };
                let path = format!("{dir}/{name}-{label}.png");
                stage.picture(&scene).save(&path);
                let (lt, lc) = stage.land().geometry();
                let (bt, bc) = stage.life().body_geometry();
                println!("{path} land=({lt},{lc}) bodies=({bt},{bc})");
            }
        }

        let _ = DT;
    }
}
