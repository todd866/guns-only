//! `guns home OUT [WIDTHxHEIGHT]` draws stills of the Alaskan house, interactive fixtures, dog,
//! tackle shop, road drive, wooden lake dock fishing, caught fish card, and Alaskan Fish Book.
//! `guns home cost [WIDTHxHEIGHT]` measures frame cost with and without the homestead bodies and HUD.

use crate::offscreen::Stage;
use guns_app::home::Home;
use guns_app::home::fish::{CaughtFish, Season, Species};
use guns_app::home::fishing::Phase as FishPhase;
use guns_app::home::guest::{drive_toward, fish_input, one_stick_input};
use guns_app::home::shop::{Lure, Rod, ShopSpot, shop_spot_local};
use guns_app::home::sites::{HOUSE_SITE, SHOP_SITE};
use guns_app::when::{Conditions, weather_over};
use guns_app::{Assets, Terrain};
use guns_core::{Device, DeviceInput, Quat, V3, v3};
use guns_render::guns_life::Picture;
use guns_render::guns_world::maps;
use guns_render::models::living::homestead::{HOUSE_FLOOR, SHOP_FLOOR};
use guns_render::{Camera, Light, Quality, Scene, Seat};
use std::time::Instant;

fn load_alaska(size: (u32, u32), quality: Quality) -> (Stage, Terrain) {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = Assets::read_for(&assets, b"over alaska-knik").expect("Alaska assets");
    let mut stage = Stage::open(size, quality);
    let land: Terrain = stage.load_all(&files).expect("Alaska terrain loads");
    (stage, land)
}

fn look_at(eye: V3, target: V3, fov_deg: f64) -> Camera {
    Camera {
        eye,
        att: Quat::look((target - eye).unit(), V3::UP),
        fov_y: guns_core::units::deg(fov_deg),
        near: 0.12,
    }
}

fn make_scene<'a>(home: &Home, frame: &'a guns_core::Frame, camera: Camera) -> Scene<'a> {
    let weather = weather_over(&maps::ALASKA);
    let cond = Conditions::north(&maps::ALASKA, home.fishing.season.day_of_year(), 14.5, weather);
    Scene {
        seat: Seat::Outside,
        frame,
        camera,
        light: Light { sun: cond.sun },
        weather: cond.weather,
        time: home.time,
        exposure: 1.0,
    }
}

fn snap(stage: &mut Stage, home: &Home, land: &Terrain, camera: Camera, size: (u32, u32), path: &str, draw_hud: bool) {
    let frame = home.frame();
    let scene = make_scene(home, &frame, camera);
    stage.clouds(&scene.weather);
    let pic = Picture {
        bodies: home.bodies(),
        traffic_motion: Vec::new(),
        puffs: home.puffs(camera.eye, land),
        wakes: home.wakes(),
        wash: Vec::new(),
        reflected: Vec::new(),
    };
    stage.life().show(&pic);
    stage.draw(&scene);
    stage.life().show(&pic);
    if draw_hud {
        let ov = home.overlay(size);
        stage.picture_under(&scene, &ov).save(path);
    } else {
        stage.picture(&scene).save(path);
    }
    println!("{path} ({} bodies)", pic.bodies.len());
}

pub fn run(args: &[String]) {
    let size = crate::size(args.get(1));
    if args.first().is_some_and(|a| a == "cost") {
        return cost(size);
    }
    let dir = args.first().expect("an output folder");
    std::fs::create_dir_all(dir).expect("create output folder");
    let (mut stage, land) = load_alaska(size, Quality { scale: 1.0, ..Quality::TV });

    let mut home = Home::new(&land, b"");
    let fl = f64::from(HOUSE_FLOOR);
    // Open front door, turn on lights, tap, TV channel 2, drawer 0, and mount 3 trophy fish for rich indoor stills!
    home.house.doors_open[0] = true;
    home.house.lights_on = [true, true, true];
    home.house.taps_on[0] = true;
    home.house.drawers_open[0] = true;
    home.house.tv_channel = 2;
    let f1 = CaughtFish::from_length(Species::RainbowTrout, 41, Season::Summer);
    let f2 = CaughtFish::from_length(Species::ArcticChar, 54, Season::Autumn);
    let f3 = CaughtFish::from_length(Species::ArcticGrayling, 42, Season::Summer);
    home.book.record(&f1);
    home.book.record(&f2);
    home.book.record(&f3);
    home.house.mount_fish(0, f1);
    home.house.mount_fish(1, f2);
    home.house.mount_fish(2, f3);
    home.tackle.owned_rods = Rod::Pine.bit() | Rod::Birch.bit();
    home.tackle.owned_lures = Lure::Bobber.bit() | Lure::Spinner.bit();
    home.tackle.equipped_rod = Rod::Birch;
    home.tackle.equipped_lure = Lure::Spinner;
    home.tackle.coins = 48;
    home.tackle.keep_fish(f1);
    home.tackle.keep_fish(f2);
    home.dog.pet();

    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for _ in 0..140 {
        home.step(&idle, &land, None);
    }

    // 1. Outside the House (cozy cabin, porch, driveway, pickup truck, Alaska trees)
    let ext_eye = home.house_place.world(v3(-5.8, 3.2, 13.5));
    let ext_to = home.house_place.world(v3(0.5, 1.8, 2.0));
    snap(&mut stage, &home, &land, look_at(ext_eye, ext_to, 52.0), size, &format!("{dir}/01-house-outside.png"), true);

    // 2. Inside the House (warm lights ON, dog on rug, TV glowing, running tap, open drawer, mounted fish on wall!)
    home.place_person(home.house_place.world(v3(-0.35, fl, 2.15)), home.house_place.heading + guns_core::math::PI);
    for _ in 0..120 {
        home.step(&idle, &land, None);
    }
    let in_eye = home.house_place.world(v3(-0.85, fl + 1.78, 2.15));
    let in_to = home.house_place.world(v3(2.35, fl + 1.05, -1.25));
    snap(&mut stage, &home, &land, look_at(in_eye, in_to, 74.0), size, &format!("{dir}/02-house-inside.png"), true);

    // 3. Inside the House with lights OFF (verifying real visual lighting toggle + glowing TV)
    home.house.lights_on = [false, false, false];
    for _ in 0..150 {
        home.step(&idle, &land, None);
    }
    snap(&mut stage, &home, &land, look_at(in_eye, in_to, 74.0), size, &format!("{dir}/03-house-dark.png"), true);
    home.house.lights_on = [true, true, true];

    // 4. Driving the pickup truck along the real Alaska road from House toward Tackle Shop!
    home.driving = true;
    for _ in 0..300 {
        let inp = drive_toward(&home, SHOP_SITE.park, 4.0);
        home.step(&inp, &land, None);
    }
    let drive_cam = home.camera(&land);
    snap(&mut stage, &home, &land, drive_cam, size, &format!("{dir}/04-drive-road.png"), true);

    // 5. Tackle Shop (interior & exterior showing rod rack, lure board, counter, and buy HUD)
    home.driving = false;
    let sfl = f64::from(SHOP_FLOOR);
    home.place_person(home.shop_place.world(shop_spot_local(ShopSpot::RodRack) + v3(0.4, 0.0, 0.6)), home.shop_place.heading + guns_core::math::PI);
    for _ in 0..30 {
        home.step(&idle, &land, None);
    }
    let shop_eye = home.shop_place.world(v3(0.0, sfl + 1.95, 2.85));
    let shop_to = home.shop_place.world(v3(-0.3, sfl + 1.15, -1.6));
    snap(&mut stage, &home, &land, look_at(shop_eye, shop_to, 70.0), size, &format!("{dir}/05-tackle-shop.png"), true);

    // 6. On the Wooden Fishing Dock over real Sand Lake water, reeling a hooked fish!
    let rail = home.fishing_rail_world();
    home.place_person(rail, home.dock_place.heading);
    home.step(&one_stick_input(Device::Remote, [0.0, 0.0], true, true), &land, None);
    for _ in 0..3_600 {
        let inp = fish_input(&home, Device::Remote);
        home.step(&inp, &land, None);
        if home.fishing.phase == FishPhase::Reeling && home.fishing.phase_time > 1.0 {
            break;
        }
    }
    let fish_cam = home.camera(&land);
    snap(&mut stage, &home, &land, fish_cam, size, &format!("{dir}/06-fishing-reel.png"), true);

    // 7. Land the fish and capture the celebratory catch card!
    for _ in 0..3_600 {
        let inp = fish_input(&home, Device::Remote);
        home.step(&inp, &land, None);
        if home.fishing.phase == FishPhase::Landed && home.fishing.phase_time > 0.25 {
            break;
        }
    }
    let land_cam = home.camera(&land);
    snap(&mut stage, &home, &land, land_cam, size, &format!("{dir}/07-fish-caught.png"), true);

    // 8. Alaskan Fish Book spread (discovered species in color + remaining silhouettes!)
    home.fishing.stop();
    home.book_open = true;
    snap(&mut stage, &home, &land, look_at(ext_eye, ext_to, 52.0), size, &format!("{dir}/08-fish-book.png"), true);
}

fn cost(size: (u32, u32)) {
    let (mut stage, land) = load_alaska(size, Quality::MAC);
    let mut home = Home::new(&land, b"");
    home.house.doors_open[0] = true;
    home.house.taps_on[0] = true;
    home.house.tv_channel = 2;
    let f1 = CaughtFish::from_length(Species::ArcticChar, 54, Season::Autumn);
    home.house.mount_fish(0, f1);
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for _ in 0..60 {
        home.step(&idle, &land, None);
    }
    let eye = home.house_place.world(v3(-6.0, 3.2, 13.0));
    let to = home.house_place.world(v3(0.0, 1.5, 0.0));
    let camera = look_at(eye, to, 54.0);
    let frame = home.frame();
    let scene = make_scene(&home, &frame, camera);
    stage.clouds(&scene.weather);
    let pic = Picture {
        bodies: home.bodies(),
        traffic_motion: Vec::new(),
        puffs: home.puffs(camera.eye, &land),
        wakes: home.wakes(),
        wash: Vec::new(),
        reflected: Vec::new(),
    };
    let ov = home.overlay(size);

    println!("homestead frame cost on {}, at {}x{} ({} bodies):", stage.device_name(), size.0, size.1, pic.bodies.len());
    let mut measure = |with_home: bool| {
        let mut times: Vec<[f64; 2]> = (0..5)
            .map(|_| {
                let t0 = Instant::now();
                if with_home {
                    stage.life().show(&pic);
                } else {
                    stage.life().show(&Picture::default());
                }
                stage.start(&scene);
                let handed = t0.elapsed().as_secs_f64();
                stage.wait_all();
                let done = t0.elapsed().as_secs_f64();
                let _ = &ov;
                [handed * 1e3, done * 1e3]
            })
            .skip(1)
            .collect();
        [0, 1].map(|k| {
            times.sort_by(|a, b| a[k].total_cmp(&b[k]));
            times[times.len() / 2][k]
        })
    };
    for (label, with_home) in [("bare Alaska land", false), ("with homestead + shop + dock + dog", true)] {
        let [handed, done] = measure(with_home);
        println!("  {label:36}: {handed:.2} ms submit, {done:.1} ms total");
    }
    let _ = HOUSE_SITE;
}
