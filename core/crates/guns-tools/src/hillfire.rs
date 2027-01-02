//! `guns hillfire`: find the Alaska hillside fire site (`search`) or render the full gallery of pictures.
use guns_app::App;
use guns_app::blaze::air::{CRAFT_HELO, CRAFT_SCOOPER, HeloView, ScooperView};
use guns_app::blaze::air::pilot::{HeloPilot, ScooperPilot};
use guns_app::blaze::{Blaze, Site, hillside};
use guns_app::land::Land;
use guns_app::when::{AUGUST_14, Conditions, weather_over};
use guns_app::wheels::Wheels;
use guns_core::math::{atan2, cos, sin};
use guns_core::units::{deg, to_deg};
use guns_core::{Device, DeviceInput, Quat, V3, v3};
use guns_render::guns_life::fire::{Jet, Stream, Tuning};
use guns_render::guns_world::pack::cover;
use guns_render::guns_world::roads::{Kind as RoadKind, Roads};
use guns_render::guns_world::towns::{Build, Towns};
use guns_render::guns_world::{Ground, Layer, NEAR_HALF, NEAR_NODES, Pack, maps};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

pub fn run(args: &[String]) {
    if args.first().is_some_and(|s| s == "search") {
        search(&args[1..]);
        return;
    }
    if args.is_empty() {
        eprintln!("usage: guns hillfire OUT [WIDTHxHEIGHT] [mac|tv] | guns hillfire search [OUT_DIR]");
        std::process::exit(2);
    }
    gallery(args);
}

/// Real Alaska terrain + water cover lookup for driving the simulation in `guns hillfire`.
struct AlaskaWater<'a> {
    land: &'a guns_app::Terrain,
    country: Option<&'a dyn guns_render::guns_life::Country>,
}

impl Land for AlaskaWater<'_> {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.land.height(east, north)
    }

    fn ceiling(&self, east: f64, north: f64, clearance: f64) -> f64 {
        self.land.ceiling(east, north, clearance)
    }

    fn wet(&self, east: f64, north: f64) -> bool {
        self.country.is_some_and(|c| c.cover(east, north).water > 0.35)
    }

    fn built(&self) -> Option<&guns_app::wheels::under::Built> {
        self.land.built()
    }
}

fn gallery(args: &[String]) {
    let dir = &args[0];
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let (tier_name, tier) = if args.get(2).is_some_and(|t| t == "tv") { ("tv", Quality::TV) } else { ("mac", Quality::MAC) };

    let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets_dir, b"over alaska-hillfire").expect("the game's files");
    let heron_files = guns_app::CraftAssets::read(guns_app::Craft::Heron, &assets_dir).expect("the Heron helicopter");
    let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
    let land = stage.load_all(&files).expect("the Alaska map");
    let country_arc = stage.land().country();
    let country_ref: Option<&dyn guns_render::guns_life::Country> =
        country_arc.as_deref().map(|c| c as &dyn guns_render::guns_life::Country);
    let water_land = AlaskaWater { land: &land, country: country_ref };

    let weather = Weather { visibility: 220e3, cumulus: 0.18, ..weather_over(&maps::ALASKA) };
    let day_cond = Conditions::north(&maps::ALASKA, AUGUST_14, 15.5, weather);
    let eve_cond = Conditions::north(&maps::ALASKA, AUGUST_14, 20.6, weather);
    stage.clouds(&weather);

    let cfg = crate::player::known("begun yes\nover alaska-hillfire\nview chase\n");
    let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
    app.set_shape(size);
    app.bring_to_life(stage.land());
    app.start_hillfire_panes(1, true);
    stage.bring(&mut app, &heron_files);

    // Helper: draw one picture of `app`'s current air_fire + blaze from a chosen external camera.
    let render_view = |stage: &mut crate::offscreen::Stage,
                       app: &App,
                       eye: V3,
                       look_at: V3,
                       fov_deg: f64,
                       cond: Conditions,
                       pane_craft: usize,
                       path: &str| {
        stage.land().season = cond.season(stage.land().season);
        let blaze = app.blaze.as_deref().expect("blaze");
        let air = app.air_fire().expect("air_fire");
        let camera = Camera { eye, att: Quat::look(look_at - eye, V3::UP), fov_y: deg(fov_deg), near: 0.25 };
        stage.life().show(&Default::default());
        stage.life().show_also(air.bodies(pane_craft, blaze, &water_land), air.puffs(camera.eye, &water_land));
        stage.life().show_fire(&blaze.fire, &blaze.spray, camera.eye, |e, n| water_land.height(e, n));
        let frame = air.frame(CRAFT_HELO);
        let scene = Scene {
            seat: Seat::Outside,
            frame: &frame,
            camera,
            light: cond.light(),
            weather: cond.weather,
            time: air.time,
            exposure: 1.0,
        };
        stage.picture(&scene).save(path);
        println!("saved {path}");
    };

    // Advance 90 s with nobody fighting yet so the hillside front and smoke column are well established.
    if let Some(blaze) = &mut app.blaze {
        for _ in 0..(120 * 90) {
            blaze.step(&water_land);
        }
        if let Some(burnt) = blaze.burnt_mask() {
            stage.land().set_burnt(Some(burnt));
        }
    }

    // 01: The front from the road (summer Free Drive car overlooking the burning slope).
    {
        let mut drive_app = App::new(Box::new(land.clone()), crate::player::known("begun yes\nover alaska-drive\nview chase\n").as_bytes(), false);
        drive_app.set_shape(size);
        drive_app.bring_to_life(stage.land());
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (AUGUST_14, 15.5, 0.0);
        let mid = app.blaze.as_ref().unwrap().middle();
        let r = hillside::ROAD_AT;
        w.stand([r[0], r[1]], atan2(mid.x - r[0], mid.z - r[1]), &land);
        drive_app.drive(w);
        drive_app.blaze = app.blaze.clone();
        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        for f in 0..=18 {
            drive_app.advance(f as f64 / 60.0, &idle);
        }
        let path = format!("{dir}/{tier_name}-01-front-road.png");
        stage.picture_of(&mut drive_app).save(&path);
        println!("saved {path}");
    }

    // 02: The front from the air (overview showing hillside, smoke, cabins, and lake).
    {
        let mid = app.blaze.as_ref().unwrap().middle();
        let lake = v3(hillside::LAKE_MID[0], water_land.height(hillside::LAKE_MID[0], hillside::LAKE_MID[1]), hillside::LAKE_MID[1]);
        let eye = v3(lake.x + 250.0, lake.y + 340.0, lake.z - 520.0);
        let look = mid.lerp(lake, 0.25);
        render_view(&mut stage, &app, eye, look, 54.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-02-front-air.png"));
    }

    // 03: The front from the cabins (looking up the wooded slope toward the flames, clear of foreground shadows).
    {
        let along = V3::from_heading(hillside::HEADING, 0.0);
        let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
        let mid = app.blaze.as_ref().unwrap().middle();
        let cabin_pt = mid + along * (hillside::SIZE[0] * 0.5 + 32.0) - across * 45.0;
        let eye = v3(cabin_pt.x, water_land.height(cabin_pt.x, cabin_pt.z) + 28.0, cabin_pt.z);
        let look = mid - along * 30.0 + V3::UP * 6.0;
        render_view(&mut stage, &app, eye, look, 54.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-03-front-cabins.png"));
    }

    // Drive the helicopter and scooper with scripted pilots to capture every dynamic moment!
    let mut h_pilot = HeloPilot::child();
    let mut s_pilot = ScooperPilot::skilled();
    let mut got_lake = false;
    let mut got_full = false;
    let mut got_door = false;
    let mut got_open = false;
    let mut got_step = false;
    let mut got_pullup = false;
    let mut got_cockpit = false;
    let mut got_sdrop = false;

    for tick in 0..(120 * 110) {
        {
            let mut blaze = app.blaze.take().unwrap();
            let air = app.air_fire_mut().unwrap();
            air.seats = [Some(0), Some(1)];
            let (ask, h_drop) = h_pilot.step(&air.helo.helo, &air.helo.bucket, &blaze, &water_land, air.time);
            air.helo.ask = ask;
            if h_drop && air.helo.bucket.release() {
                air.helo.drops += 1;
            }
            let (hands, s_drop) = s_pilot.step(&air.scooper.scooper, &blaze, &water_land);
            air.scooper.hands = hands;
            if s_drop && air.scooper.scooper.release() {
                air.scooper.drops += 1;
            }
            air.step(&mut blaze, &water_land);
            air.follow(1.0, guns_core::DT);
            blaze.step(&water_land);
            app.blaze = Some(blaze);
        }

        if tick % 12 != 0 {
            continue;
        }
        let (h_pos, h_att, b_pos, b_in_water, b_litres, b_height, b_dumping, s_pos, s_att, s_scooping, s_on_step, s_water, s_height, s_dumping) = {
            let air = app.air_fire().unwrap();
            let h = &air.helo.helo;
            let b = &air.helo.bucket;
            let s = &air.scooper.scooper;
            (h.pos, h.att, b.pos, b.in_water, b.litres, b.height_below, b.dumping, s.pos, s.att, s.scooping, s.on_step, s.water, s.height, s.dumping)
        };
        let fire_mid = app.blaze.as_ref().unwrap().middle();

        // 04: Bucket in the lake (tipped & filling with splash puffs, full helicopter + 30 m line framed cleanly).
        if !got_lake && b_in_water && b_litres > 350.0 {
            got_lake = true;
            let mid_line = b_pos.lerp(h_pos, 0.52);
            let side = V3::from_heading(hillside::LAKE_HEADING + deg(85.0), 0.0);
            let eye = mid_line + side * 56.0 + V3::UP * 6.0;
            render_view(&mut stage, &app, eye, mid_line, 54.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-04-bucket-lake.png"));
        }

        // 05: Bucket full under the helicopter (with runoff water streaming off, full aircraft + bucket framed cleanly).
        if got_lake && !got_full && !b_in_water && b_litres > 1_050.0 && b_height > 8.0 {
            got_full = true;
            let mid_line = b_pos.lerp(h_pos, 0.54);
            let right = h_att.right();
            let fwd = h_att.forward();
            let eye = mid_line + right * 52.0 + fwd * 18.0 + V3::UP * 5.0;
            render_view(&mut stage, &app, eye, mid_line, 54.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-05-bucket-full.png"));
        }

        // 06: Open-door view looking down the 30 m line at the full bucket and ground drop aim mark!
        if got_full && !got_door && b_litres > 900.0 && (h_pos - fire_mid).flat().length() < 260.0 {
            got_door = true;
            app.air_fire_mut().unwrap().set_panes(1);
            app.air_fire_mut().unwrap().helo.view = HeloView::Door;
            let path = format!("{dir}/{tier_name}-06-bucket-door.png");
            stage.picture_of(&mut app).save(&path);
            println!("saved {path}");
            app.air_fire_mut().unwrap().helo.view = HeloView::Chase;
            app.air_fire_mut().unwrap().set_panes(2);
        }

        // 07: Bucket opening over the burning hillside (elevated clear view of helicopter, cable, bucket & water curtain).
        if !got_open && b_dumping && b_litres < 950.0 && b_litres > 200.0 {
            got_open = true;
            let mid_line = b_pos.lerp(h_pos, 0.55);
            let side = -h_att.right();
            let eye = mid_line + side * 42.0 - h_att.forward() * 18.0 + V3::UP * 16.0;
            render_view(&mut stage, &app, eye, b_pos.lerp(h_pos, 0.35), 54.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-07-bucket-open.png"));
        }

        // 08: Scooping aeroplane on the step at 70-90 kt with huge white spray plume!
        if !got_step && s_scooping && s_water > 2_200.0 {
            got_step = true;
            let fwd = s_att.forward();
            let right = s_att.right();
            let eye = s_pos + fwd * 22.0 + right * 36.0 + V3::UP * 7.5;
            let look = s_pos - fwd * 6.0;
            render_view(&mut stage, &app, eye, look, 50.0, day_cond, CRAFT_SCOOPER, &format!("{dir}/{tier_name}-08-scooper-step.png"));
        }

        // 09: Loaded scooper pulling up over the lakeside trees!
        if got_step && !got_pullup && !s_on_step && s_water > 5_500.0 && s_height > 12.0 {
            got_pullup = true;
            let fwd = s_att.forward();
            let right = s_att.right();
            let eye = s_pos + fwd * 30.0 + right * 32.0 - V3::UP * 3.0;
            render_view(&mut stage, &app, eye, s_pos + V3::UP * 1.0, 50.0, day_cond, CRAFT_SCOOPER, &format!("{dir}/{tier_name}-09-scooper-pullup.png"));
        }

        // 10: The second view from outside: off the wing, level, with the hull and floats and the water it carries.
        if got_pullup && !got_cockpit && s_water > 4_000.0 && s_height > 14.0 {
            got_cockpit = true;
            app.air_fire_mut().unwrap().seats = [None, Some(0)];
            app.air_fire_mut().unwrap().scooper.view = ScooperView::Wing;
            let path = format!("{dir}/{tier_name}-10-scooper-wing.png");
            stage.picture_of(&mut app).save(&path);
            println!("saved {path}");
            app.air_fire_mut().unwrap().scooper.view = ScooperView::Chase;
            app.air_fire_mut().unwrap().set_panes(2);
        }

        // 11: Scooper dropping 6,000 L over the trees!
        if !got_sdrop && s_dumping && s_water < 4_800.0 && s_water > 1_000.0 {
            got_sdrop = true;
            let fwd = s_att.forward();
            let right = s_att.right();
            let eye = s_pos + right * 48.0 - fwd * 18.0 + V3::UP * 4.0;
            render_view(&mut stage, &app, eye, s_pos - V3::UP * 10.0, 54.0, day_cond, CRAFT_SCOOPER, &format!("{dir}/{tier_name}-11-scooper-drop.png"));

            // 14: Split screen right here while both aircraft are active over the hillside!
            app.air_fire_mut().unwrap().set_panes(2);
            app.air_fire_mut().unwrap().helo.view = HeloView::Chase;
            app.air_fire_mut().unwrap().scooper.view = ScooperView::Chase;
            let path = format!("{dir}/{tier_name}-14-split-screen.png");
            stage.picture_of(&mut app).save(&path);
            println!("saved {path}");
        }

        if got_lake && got_full && got_door && got_open && got_step && got_pullup && got_cockpit && got_sdrop {
            break;
        }
    }

    // 12: Wet firebreak strip with the fire stopped right at it!
    {
        let mut wet_blaze = Blaze::begin_with_country(
            Site::Hillside,
            7,
            &water_land,
            country_ref,
            hillside::air(),
            Tuning::default(),
        );
        let along = V3::from_heading(hillside::HEADING, 0.0);
        let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
        let strip_mid = v3(hillside::MIDDLE[0], 0.0, hillside::MIDDLE[1]) - along * 70.0;
        // Paint a real 2-second tanker drop strip across the slope ahead of the front so the cells soak to wet = 1.0!
        for _ in 0..240 {
            for s_step in -11..=11 {
                let p = strip_mid + across * (f64::from(s_step) * 8.0);
                let at = v3(p.x, water_land.height(p.x, p.z) + 18.0, p.z);
                wet_blaze.spray.pour(&Jet { at, speed: -V3::UP * 14.0, litres: 900.0, stream: Stream::Tank }, 0);
            }
            wet_blaze.step(&water_land);
        }
        // Let the fire advance for 130 seconds straight into the wet firebreak strip and stop dead at it!
        for _ in 0..(120 * 130) {
            wet_blaze.step(&water_land);
        }
        if let Some(burnt) = wet_blaze.burnt_mask() {
            stage.land().set_burnt(Some(burnt));
        }
        app.blaze = Some(Box::new(wet_blaze));
        // View from the clean green upwind-side ridge looking down across the flames, dark wet strip, and green spruce!
        let eye = strip_mid - along * 10.0 - across * 110.0 + V3::UP * (water_land.height(strip_mid.x, strip_mid.z) + 78.0);
        let look = v3(strip_mid.x, water_land.height(strip_mid.x, strip_mid.z) + 2.0, strip_mid.z);
        render_view(&mut stage, &app, eye, look, 50.0, day_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-12-wet-strip.png"));
    }

    // 13: The burnt slope in warm evening light after the fire has burned through, showing blackened charred trunks!
    {
        let mut burnt_blaze = Blaze::begin_with_country(
            Site::Hillside,
            7,
            &water_land,
            country_ref,
            hillside::air(),
            Tuning::default(),
        );
        for _ in 0..(120 * 1_100) {
            burnt_blaze.step(&water_land);
            if burnt_blaze.fire.burning() == 0 {
                break;
            }
        }
        if let Some(burnt) = burnt_blaze.burnt_mask() {
            stage.land().set_burnt(Some(burnt));
        }
        app.blaze = Some(Box::new(burnt_blaze));
        let mid = app.blaze.as_ref().unwrap().middle();
        let along = V3::from_heading(hillside::HEADING, 0.0);
        let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
        let eye = mid - along * 135.0 - across * 80.0 + V3::UP * (water_land.height(mid.x, mid.z) + 28.0);
        let look = v3(mid.x + along.x * 20.0, water_land.height(mid.x, mid.z) + 8.0, mid.z + along.z * 20.0);
        render_view(&mut stage, &app, eye, look, 54.0, eve_cond, CRAFT_HELO, &format!("{dir}/{tier_name}-13-burnt-evening.png"));
    }
}

#[derive(Clone, Debug)]
struct Candidate {
    score: f64,
    lake_at: [f64; 2],
    lake_y: f64,
    lake_heading: f64,
    lake_len: f64,
    lake_width: f64,
    end_rise: [f64; 2],
    hill_at: [f64; 2],
    hill_y: f64,
    #[allow(dead_code)]
    hill_heading: f64,
    slope_deg: f64,
    forest: f64,
    open: f64,
    dist_lake_hill: f64,
    cabins: Vec<[f64; 2]>,
    cabin_center: [f64; 2],
    road_dist: f64,
    #[allow(dead_code)]
    road_at: [f64; 2],
}

fn search(args: &[String]) {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/world");
    let world = std::fs::read(assets.join("alaska.gwp")).expect("alaska.gwp");
    let pack = Pack::open(&world).expect("pack");
    let ground = Ground::read(&pack).expect("ground");
    let towns = Towns::read(&std::fs::read(assets.join("alaska.gwt")).expect("alaska.gwt")).expect("towns");
    let roads = Roads::read(&std::fs::read(assets.join("alaska.gwr")).expect("alaska.gwr")).expect("roads");
    let classes = pack.plain(Layer::Cover, 0, 2 * NEAR_NODES).expect("cover");
    let side = 2 * NEAR_NODES; // 8192, 15 m cells
    let cell = 2.0 * NEAR_HALF / side as f64; // 15.0 m

    let cover_at = |e: f64, n: f64| -> u8 {
        let i = ((e + NEAR_HALF) / cell).floor() as isize;
        let j = ((n + NEAR_HALF) / cell).floor() as isize;
        if i < 0 || j < 0 || i >= side as isize || j >= side as isize {
            return cover::BARE;
        }
        classes[j as usize * side + i as usize]
    };

    // 1. Find inland water components on a 60 m coarse grid (4x4 of 15 m cells).
    let coarse = side / 4; // 2048
    let step = cell * 4.0; // 60 m
    let mut visited = vec![false; coarse * coarse];
    let is_lake_cell = |cx: usize, cz: usize| -> bool {
        let e = -NEAR_HALF + (cx as f64 + 0.5) * step;
        let n = -NEAR_HALF + (cz as f64 + 0.5) * step;
        if e.abs() > NEAR_HALF - 2000.0 || n.abs() > NEAR_HALF - 2000.0 {
            return false;
        }
        let h = ground.height(e, n);
        // Inland lakes lie above Cook Inlet / Knik Arm sea level (> 4 m).
        if h < 4.0 || h > 600.0 {
            return false;
        }
        let mut water = 0;
        for dj in 0..4 {
            for di in 0..4 {
                if classes[(cz * 4 + dj) * side + (cx * 4 + di)] == cover::WATER {
                    water += 1;
                }
            }
        }
        water >= 10
    };

    let mut lakes = Vec::new();
    let mut queue = Vec::new();
    for cz in 1..coarse - 1 {
        for cx in 1..coarse - 1 {
            let idx = cz * coarse + cx;
            if visited[idx] || !is_lake_cell(cx, cz) {
                continue;
            }
            visited[idx] = true;
            queue.clear();
            queue.push((cx, cz));
            let mut head = 0;
            let mut sum_e = 0.0;
            let mut sum_n = 0.0;
            let mut min_y = f64::MAX;
            let mut max_y = f64::MIN;
            let mut pts = Vec::new();
            while head < queue.len() {
                let (x, z) = queue[head];
                head += 1;
                let e = -NEAR_HALF + (x as f64 + 0.5) * step;
                let n = -NEAR_HALF + (z as f64 + 0.5) * step;
                let y = ground.height(e, n);
                sum_e += e;
                sum_n += n;
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                pts.push([e, n]);
                for (dx, dz) in [(-1isize, 0), (1, 0), (0, -1), (0, 1)] {
                    let nx = (x as isize + dx) as usize;
                    let nz = (z as isize + dz) as usize;
                    if nx > 0 && nx + 1 < coarse && nz > 0 && nz + 1 < coarse {
                        let nidx = nz * coarse + nx;
                        if !visited[nidx] && is_lake_cell(nx, nz) {
                            visited[nidx] = true;
                            queue.push((nx, nz));
                        }
                    }
                }
            }
            // At least ~0.25 km^2 and relatively flat water surface (not a long downhill river).
            if pts.len() >= 55 && (max_y - min_y) < 12.0 {
                let n = pts.len() as f64;
                lakes.push(([sum_e / n, sum_n / n], 0.5 * (min_y + max_y), pts));
            }
        }
    }
    println!("Found {} candidate inland lakes in Alaska", lakes.len());

    struct LakeRun {
        mid: [f64; 2],
        heading: f64,
        len: f64,
        width: f64,
        end_rise: [f64; 2],
    }

    // 2. For each lake, find the best >=900 m straight scoop corridor with clear ends.
    let mut best_all: Vec<Candidate> = Vec::new();
    let mut long_lakes = 0usize;
    for (center, lake_y, pts) in &lakes {
        let mut best_run: Option<LakeRun> = None;
        // Sample seed points along the lake to catch curved or long lakes.
        let stride = (pts.len() / 18).max(1);
        let seeds: Vec<[f64; 2]> = std::iter::once(*center).chain(pts.iter().step_by(stride).copied()).collect();
        for seed in seeds {
            for h_deg in (0..180).step_by(10) {
                let h = deg(h_deg as f64);
                let (sh, ch) = (sin(h), cos(h));
                let across = [ch, -sh];
                let along = [sh, ch];
                // Measure continuous wet chord passing through `seed`, requiring >= 90 m wet width (45 m each side).
                let is_wide_water = |s: f64| -> bool {
                    let p = [seed[0] + along[0] * s, seed[1] + along[1] * s];
                    if (ground.height(p[0], p[1]) - lake_y).abs() > 6.0 {
                        return false;
                    }
                    [-45.0, 0.0, 45.0].iter().all(|&lat| {
                        let q = [p[0] + across[0] * lat, p[1] + across[1] * lat];
                        cover_at(q[0], q[1]) == cover::WATER
                    })
                };
                if !is_wide_water(0.0) {
                    continue;
                }
                let mut fwd = 0.0;
                while fwd < 4000.0 && is_wide_water(fwd + 30.0) {
                    fwd += 30.0;
                }
                let mut bwd = 0.0;
                while bwd < 4000.0 && is_wide_water(-(bwd + 30.0)) {
                    bwd += 30.0;
                }
                let len = fwd + bwd;
                if len < 900.0 {
                    continue;
                }
                let mid_s = 0.5 * (fwd - bwd);
                let mid = [seed[0] + along[0] * mid_s, seed[1] + along[1] * mid_s];
                // Measure average width at the middle.
                let mut width = 90.0;
                for side_sign in [-1.0, 1.0] {
                    let mut w = 45.0;
                    while w < 600.0 {
                        let q = [mid[0] + across[0] * (side_sign * (w + 30.0)), mid[1] + across[1] * (side_sign * (w + 30.0))];
                        if cover_at(q[0], q[1]) == cover::WATER { w += 30.0 } else { break }
                    }
                    width += w - 45.0;
                }
                // Check terrain clearance at both ends: max rise above lake within 600 m past each shore.
                let end_rise = |dir: f64| -> f64 {
                    let edge_s = if dir > 0.0 { fwd } else { -bwd };
                    let mut max_rise = 0.0f64;
                    for d in (60..=600).step_by(60) {
                        let s = edge_s + dir * d as f64;
                        for lat in [-40.0, 0.0, 40.0] {
                            let q = [seed[0] + along[0] * s + across[0] * lat, seed[1] + along[1] * s + across[1] * lat];
                            let rise = ground.height(q[0], q[1]) - lake_y;
                            // Weight near-shore hills harder than far hills (climb slope).
                            let eff = rise * (600.0 / (d as f64).max(180.0));
                            max_rise = max_rise.max(eff);
                        }
                    }
                    max_rise
                };
                let rises = [end_rise(1.0), end_rise(-1.0)];
                if rises[0] > 140.0 || rises[1] > 140.0 {
                    continue;
                }
                let run_score = len.min(2400.0) - 3.0 * (rises[0] + rises[1]);
                if best_run.as_ref().is_none_or(|b| run_score > b.len.min(2400.0) - 3.0 * (b.end_rise[0] + b.end_rise[1])) {
                    best_run = Some(LakeRun { mid, heading: h, len, width, end_rise: rises });
                }
            }
        }
        let Some(LakeRun { mid: lake_mid, heading: lake_h, len: lake_len, width: lake_width, end_rise }) = best_run else { continue };
        long_lakes += 1;

        // 3. Search hillsides within 2 km of the lake's midpoint / shore.
        let mut best_for_lake: Option<Candidate> = None;
        for r in (280..=1950).step_by(120) {
            for a_deg in (0..360).step_by(10) {
                let a = deg(a_deg as f64);
                let hill = [lake_mid[0] + sin(a) * r as f64, lake_mid[1] + cos(a) * r as f64];
                if hill[0].abs() > NEAR_HALF - 1500.0 || hill[1].abs() > NEAR_HALF - 1500.0 {
                    continue;
                }
                let hill_y = ground.height(hill[0], hill[1]);
                if hill_y < lake_y + 12.0 || hill_y > lake_y + 550.0 {
                    continue;
                }
                let norm = ground.normal(hill[0], hill[1]);
                let flat_n = (norm.x * norm.x + norm.z * norm.z).sqrt();
                let slope_deg = to_deg(atan2(flat_n, norm.y));
                if !(9.0..=27.0).contains(&slope_deg) {
                    continue;
                }
                // Downhill direction (normal's horizontal projection).
                let downhill = [norm.x / flat_n.max(1e-6), norm.z / flat_n.max(1e-6)];
                let to_lake = [lake_mid[0] - hill[0], lake_mid[1] - hill[1]];
                let dist = (to_lake[0] * to_lake[0] + to_lake[1] * to_lake[1]).sqrt();
                let face_dot = (downhill[0] * to_lake[0] + downhill[1] * to_lake[1]) / dist.max(1.0);
                if face_dot < 0.0 {
                    continue;
                }
                // Sample the 350 m x 224 m fire patch centered on `hill`, aligned with contour/downhill.
                let down_h = atan2(downhill[0], downhill[1]);
                let across_v = [cos(down_h), -sin(down_h)];
                let mut n_forest = 0usize;
                let mut n_open = 0usize;
                let mut n_bad = 0usize;
                let mut slope_sum = 0.0;
                let mut count = 0usize;
                for ia in -5..=5 {
                    for ib in -3..=3 {
                        let p = [
                            hill[0] + across_v[0] * (ia as f64 * 32.0) + downhill[0] * (ib as f64 * 32.0),
                            hill[1] + across_v[1] * (ia as f64 * 32.0) + downhill[1] * (ib as f64 * 32.0),
                        ];
                        let c = cover_at(p[0], p[1]);
                        match c {
                            cover::FOREST => n_forest += 1,
                            cover::SHRUB | cover::MEADOW | cover::FIELD | cover::WETLAND => n_open += 1,
                            cover::WATER | cover::ICE | cover::MUD => n_bad += 1,
                            _ => {}
                        }
                        let nn = ground.normal(p[0], p[1]);
                        slope_sum += to_deg(atan2((nn.x * nn.x + nn.z * nn.z).sqrt(), nn.y));
                        count += 1;
                    }
                }
                let mean_slope = slope_sum / count as f64;
                let forest = n_forest as f64 / count as f64;
                let open = n_open as f64 / count as f64;
                let bad = n_bad as f64 / count as f64;
                if !(10.0..=25.0).contains(&mean_slope) || forest < 0.15 || (forest + open) < 0.55 || bad > 0.15 {
                    continue;
                }
                // Look for cabins below or beside the slope (within 900 m of hill).
                let all_near: Vec<_> = towns
                    .near(hill, 900.0)
                    .filter(|b| matches!(b.build, Build::House | Build::Shed | Build::Barn | Build::Trailer))
                    .collect();
                let cabins: Vec<[f64; 2]> = all_near
                    .iter()
                    .map(|b| [b.at[0] as f64, b.at[1] as f64])
                    .filter(|p| {
                        let dx = p[0] - hill[0];
                        let dz = p[1] - hill[1];
                        let d = (dx * dx + dz * dz).sqrt();
                        let by = ground.height(p[0], p[1]);
                        (80.0..=850.0).contains(&d) && by <= hill_y + 25.0
                    })
                    .collect();
                if cabins.is_empty() {
                    continue;
                }
                let cabin_center = [
                    cabins.iter().map(|c| c[0]).sum::<f64>() / cabins.len() as f64,
                    cabins.iter().map(|c| c[1]).sum::<f64>() / cabins.len() as f64,
                ];
                // Nearest drivable road.
                let mut road_dist = 9999.0;
                let mut road_at = hill;
                for w in roads.near(hill, 3000.0) {
                    let way = &roads.ways[w];
                    if matches!(way.kind, RoadKind::Rail | RoadKind::Taxiway) || way.tunnel {
                        continue;
                    }
                    let d = roads.away(w, hill);
                    if d < road_dist {
                        road_dist = d;
                        road_at = roads.nodes[way.from].at;
                    }
                }
                // Score the candidate!
                let slope_bonus = 18.0 - (mean_slope - 16.5).abs();
                let mix_bonus = 35.0 * (forest.min(0.65) + open.min(0.35));
                let cabin_bonus = if (3..=25).contains(&cabins.len()) {
                    30.0
                } else if cabins.len() < 3 {
                    10.0 * cabins.len() as f64
                } else {
                    (25.0 - (cabins.len() as f64 - 25.0) * 0.2).max(5.0)
                };
                let dist_bonus = 25.0 - ((dist - 1050.0).abs() / 60.0).min(25.0);
                let lake_bonus = (lake_len.min(2200.0) - 900.0) / 80.0 + (lake_width.min(400.0) / 40.0)
                    - 0.25 * (end_rise[0] + end_rise[1]);
                let road_bonus = if road_dist < 1600.0 { 15.0 * (1.0 - road_dist / 1600.0) } else { 0.0 };
                let score = slope_bonus + mix_bonus + cabin_bonus + dist_bonus + lake_bonus + road_bonus + 18.0 * face_dot;
                let cand = Candidate {
                    score,
                    lake_at: lake_mid,
                    lake_y: *lake_y,
                    lake_heading: lake_h,
                    lake_len,
                    lake_width,
                    end_rise,
                    hill_at: hill,
                    hill_y,
                    hill_heading: down_h,
                    slope_deg: mean_slope,
                    forest,
                    open,
                    dist_lake_hill: dist,
                    cabins,
                    cabin_center,
                    road_dist,
                    road_at,
                };
                if best_for_lake.as_ref().is_none_or(|b| cand.score > b.score) {
                    best_for_lake = Some(cand);
                }
            }
        }
        if let Some(c) = best_for_lake {
            best_all.push(c);
        }
    }

    best_all.sort_by(|a, b| b.score.total_cmp(&a.score));
    println!("Lakes with >=900m scoop corridor: {long_lakes}; with matching hillside + cabins: {}", best_all.len());
    println!("\nTop 10 Alaska hillside + lake + cabins sites:");
    for (rank, c) in best_all.iter().take(10).enumerate() {
        println!(
            "#{:2} score={:5.1} | hill=[{:8.0}, {:8.0}] y={:4.0}m slope={:4.1}deg (forest={:2.0}% open={:2.0}%) | lake=[{:8.0}, {:8.0}] y={:4.0}m len={:4.0}m w={:3.0}m hdg={:3.0}deg ends=[{:.0},{:.0}]m | dist={:4.0}m | cabins={} at [{:.0},{:.0}] | road={:.0}m",
            rank + 1,
            c.score,
            c.hill_at[0],
            c.hill_at[1],
            c.hill_y,
            c.slope_deg,
            c.forest * 100.0,
            c.open * 100.0,
            c.lake_at[0],
            c.lake_at[1],
            c.lake_y,
            c.lake_len,
            c.lake_width,
            to_deg(c.lake_heading),
            c.end_rise[0],
            c.end_rise[1],
            c.dist_lake_hill,
            c.cabins.len(),
            c.cabin_center[0],
            c.cabin_center[1],
            c.road_dist,
        );
    }

    if let Some(out) = args.first() {
        std::fs::create_dir_all(out).expect("create out dir");
        let files = guns_app::Assets::read_for(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"), b"over alaska-drive").expect("assets");
        let mut stage = crate::offscreen::Stage::open((960, 540), Quality { scale: 1.0, ..Quality::TV });
        let _land = stage.load_all(&files).expect("alaska");
        let summer = guns_render::land::Season { snow_line: 1700.0, autumn: 0.0, winter: 0.0, ..Default::default() };
        stage.land().season = summer;
        let sun = guns_render::guns_world::maps::ALASKA.sun(200.0, 15.0);
        let weather = Weather { visibility: 220e3, cumulus: 0.15, ..Default::default() };
        stage.clouds(&weather);
        let frame = guns_core::Frame::default();
        for (rank, c) in best_all.iter().take(5).enumerate() {
            // View from over the lake looking across the water up at the hillside and cabins.
            let from = v3(c.lake_at[0], c.lake_y + 120.0, c.lake_at[1]);
            let look_at = v3(c.hill_at[0], c.hill_y + 10.0, c.hill_at[1]);
            let dir = (look_at - from).unit();
            let eye = from - dir * 320.0;
            let scene = Scene {
                seat: Seat::Outside,
                frame: &frame,
                camera: Camera { eye, att: Quat::look(look_at - eye, V3::UP), fov_y: deg(56.0), near: 0.5 },
                light: Light { sun },
                weather,
                time: 0.0,
                exposure: 1.0,
            };
            let path = format!("{out}/site-{:02}.png", rank + 1);
            stage.picture(&scene).save(&path);
            println!("saved {path}");
        }
    }
}
