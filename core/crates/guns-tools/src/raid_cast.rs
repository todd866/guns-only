//! `guns raid-cast OUT [WIDTHxHEIGHT] [mac|tv] [FILTER]`
//! Renders the five red arctic machines, their walk/poses, helicopter range tests (100/300/800 m
//! from 40 m height against snow, mud, and autumn), dusk lights, hit states, wrecks, and loose parts.

use crate::land::{assets, load_land};
use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::helo::Sortie;
use guns_core::{Frame, JetFrame, JetId, Quat, V3, units::deg, v3};
use guns_life::{Body, Picture as LifePic, Shape};
use guns_render::models::living::raiders::crane_knees;
use guns_render::guns_world::maps;
use guns_render::land::Season;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

fn camera(eye: V3, at: V3, fov_deg: f64) -> Camera {
    Camera { eye, att: Quat::look((at - eye).unit(), V3::UP), fov_y: deg(fov_deg), near: 0.25 }
}

fn body(shape: Shape, at: V3, heading: f64, pose: [f32; 4]) -> Body {
    Body {
        shape,
        at,
        turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
        scale: 1.0,
        tint: [1.0, 1.0, 1.0],
        pose,
        vel: V3::ZERO,
    }
}

fn scale_refs(ground: &dyn guns_app::Land, origin: V3, offset_x: f64, offset_z: f64, heading: f64) -> [Body; 2] {
    let p_truck = origin + v3(offset_x, 0.0, offset_z);
    let p_person = origin + v3(offset_x - 2.35, 0.0, offset_z + 1.1);
    let truck = Body {
        shape: Shape::Pickup,
        at: v3(p_truck.x, ground.height(p_truck.x, p_truck.z), p_truck.z),
        turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
        scale: 1.0,
        tint: [0.10, 0.24, 0.42],
        pose: [0.0; 4],
        vel: V3::ZERO,
    };
    let person = Body {
        shape: Shape::Explorer,
        at: v3(p_person.x, ground.height(p_person.x, p_person.z), p_person.z),
        turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
        scale: 1.0,
        tint: [0.85, 0.36, 0.05],
        pose: [0.0; 4],
        vel: V3::ZERO,
    };
    [truck, person]
}

fn snap(stage: &mut Stage, bodies: &[Body], cam: Camera, light: Light, time: f64) -> Picture {
    let mut pic = LifePic::default();
    for b in bodies {
        pic.add(*b);
    }
    stage.life().show(&pic);
    let frame = Frame { player: JetFrame { id: JetId(1), pos: cam.eye + V3::UP * 5000.0, alive: false, ..Default::default() }, ..Default::default() };
    let scene = Scene { camera: cam, seat: Seat::Outside, light, weather: Weather::default(), time, exposure: 1.0, frame: &frame };
    stage.picture(&scene)
}

fn save(stage: &mut Stage, bodies: &[Body], cam: Camera, light: Light, time: f64, path: &str) {
    let pic = snap(stage, bodies, cam, light, time);
    pic.save(path);
    println!("{path}");
}

/// Find a flat terrain spot in Alaska suitable for snow, grey mud/silt, or autumn woods backdrop.
fn spot(ground: &dyn guns_app::Land, east: f64, north: f64) -> V3 {
    v3(east, ground.height(east, north), north)
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("usage: guns raid-cast OUT [WIDTHxHEIGHT] [mac|tv] [FILTER]");
    std::fs::create_dir_all(dir).expect("output folder");
    let size = args.get(1).map_or((1280, 720), |s| crate::size(Some(s)));
    let is_mac = args.get(2).is_none_or(|s| s != "tv");
    let filter = args.get(3).map(String::as_str);
    let want = |name: &str| filter.is_none_or(|f| f.split(',').any(|t| t == "all" || name.contains(t)));

    let quality = if is_mac { Quality { scale: 1.0, ..Quality::MAC } } else { Quality { scale: 1.0, ..Quality::TV } };
    let mut stage = Stage::open(size, quality);
    load_land(&mut stage, &assets(), &maps::ALASKA);
    stage.clouds(&Weather::default());
    let ground = stage.land().ground().expect("alaska land").clone();

    // Flat paved airbase apron for clean close-up hero shots & walk strips.
    let apron = spot(&ground, Sortie::APRON.0, Sortie::APRON.1);
    let day_light = Light { sun: V3::from_heading(deg(-42.0), deg(26.0)) };
    let dusk_light = Light { sun: V3::from_heading(deg(-82.0), deg(0.6)) };

    // ------------------------------------------------------------------
    // 1. Each machine alone: front quarter & behind, beside Pickup + Person
    // ------------------------------------------------------------------
    stage.land().season = Season { winter: 1.0, autumn: 0.0, snow_line: 0.0, lamps: 0.0, ..Season::of(&maps::ALASKA) };
    /// Name, shape and pose, how high it hangs, where the camera stands in front and behind and looks, and how far off the truck is.
    type Alone = (&'static str, Shape, [f32; 4], f64, V3, V3, V3, f64);
    let solo: [Alone; 5] = [
        ("walker", Shape::RaiderWalker, [0.5, 0.35, 0.25, 0.0], 0.0, v3(7.2, 4.2, 8.2), v3(-7.0, 4.4, -8.5), v3(0.0, 3.0, 0.0), 5.6),
        ("hull", Shape::RaiderHull, [1.2, 0.96, 0.35, 0.0], 0.0, v3(11.5, 5.2, 12.5), v3(-11.0, 5.4, -12.0), v3(0.0, 2.0, 0.0), 7.2),
        ("drone", Shape::RaiderDrone, [0.24, -0.14, 0.20, 0.0], 2.1, v3(4.6, 3.0, 5.0), v3(-4.5, 3.0, -5.0), v3(0.0, 2.2, 0.0), 4.6),
        ("tower", Shape::RaiderTower, [1.0, 0.25, 0.22, 0.0], 0.0, v3(17.5, 9.8, 19.0), v3(-17.5, 9.8, -19.0), v3(0.0, 7.2, 0.0), 7.4),
        ("crane", Shape::RaiderCrane, [0.3, crane_knees(0, 0, 0, 0), 0.15, 0.0], 0.0, v3(36.0, 19.0, 38.0), v3(-34.0, 20.0, -36.0), v3(0.0, 15.5, 4.0), 13.5),
    ];
    for (name, shape, pose, lift_y, front_off, back_off, target_off, ref_x) in solo {
        if !want(name) { continue; }
        let at = v3(apron.x, apron.y + lift_y, apron.z);
        let [truck, person] = scale_refs(&ground, apron, ref_x, 0.5, 0.0);
        let bodies = [body(shape, at, 0.0, pose), truck, person];
        save(&mut stage, &bodies, camera(apron + front_off, apron + target_off, 42.0), day_light, 1.5, &format!("{dir}/{name}-front.png"));
        save(&mut stage, &bodies, camera(apron + back_off, apron + target_off, 42.0), day_light, 1.5, &format!("{dir}/{name}-back.png"));
    }

    // ------------------------------------------------------------------
    // 2. Walker walk as 8 pictures in a row + crouch/turn/stagger/fall strip
    // ------------------------------------------------------------------
    if want("walk") {
        let mut strip = Vec::with_capacity(8);
        let cam = camera(apron + v3(8.5, 3.6, 5.2), apron + v3(0.0, 2.8, 0.0), 42.0);
        for k in 0..8 {
            let phase = (k as f32 / 8.0) * core::f32::consts::TAU;
            let b = body(Shape::RaiderWalker, apron, 0.0, [phase, 1.0, 0.15, 0.0]);
            strip.push(snap(&mut stage, &[b], cam, day_light, 1.0 + f64::from(k) * 0.1));
        }
        let path = format!("{dir}/walker-walk.png");
        Picture::grid(&strip, 4).save(&path);
        println!("{path}");

        let poses: [[f32; 4]; 4] = [
            [0.0, -1.0, 0.35, 0.0],  // crouch to shoot
            [1.6, 1.8, -0.5, 0.0],   // turn on the spot
            [0.2, 0.0, 0.0, 0.50],   // hit plate gone + stagger right
            [0.2, 0.0, 0.0, 2.00],   // full fall lying on ground
        ];
        let mut pstrip = Vec::with_capacity(4);
        for (k, pose) in poses.into_iter().enumerate() {
            let b = body(Shape::RaiderWalker, apron, 0.0, pose);
            pstrip.push(snap(&mut stage, &[b], camera(apron + v3(8.2, 3.8, 7.6), apron + v3(0.8, 2.2, 0.0), 44.0), day_light, 1.0 + k as f64 * 0.1));
        }
        let path = format!("{dir}/walker-poses.png");
        Picture::grid(&pstrip, 4).save(&path);
        println!("{path}");
    }

    // ------------------------------------------------------------------
    // 3. All 5 machines at 100, 300 & 800 m from helicopter at 40 m height
    //    against snow, mud (river silt), and autumn woods!
    // ------------------------------------------------------------------
    // Locations on Alaska:
    // - snow: flat snowfield near apron
    // - mud: grey Knik gravel/silt bar (19_650, 18_640) in summer/spring (no snow)
    // - autumn: forested flat near (-34_600, -5_600) in peak October autumn
    /// Name, where it is, which way the helicopter comes from, and the time of year.
    type Backdrop = (&'static str, (f64, f64), (f64, f64), Season);
    let backdrops: [Backdrop; 3] = [
        ("snow", (Sortie::APRON.0, Sortie::APRON.1), (0.28, 0.96), Season { winter: 1.0, autumn: 0.0, snow_line: 0.0, lamps: 0.0, ..Season::of(&maps::ALASKA) }),
        ("mud", (19_660.0, 18_640.0), (0.28, 0.96), Season { winter: 0.0, autumn: 0.0, snow_line: 900.0, lamps: 0.0, ..Season::of(&maps::ALASKA) }),
        ("autumn", (-33_770.0, -7_240.0), (-0.52, 0.85), Season { winter: 0.0, autumn: 1.0, snow_line: 900.0, lamps: 0.0, ..Season::of(&maps::ALASKA) }),
    ];
    for (bg_name, (bx, bz), (dir_x, dir_z), season) in backdrops {
        if !want("range") && !want(bg_name) { continue; }
        stage.land().season = season;
        let base = spot(&ground, bx, bz);
        // Line all five up facing the approaching helicopter
        let lineup = |dx: f64, dz: f64, lift: f64| {
            let p = base + v3(dx, 0.0, dz);
            v3(p.x, ground.height(p.x, p.z) + lift, p.z)
        };
        // Crane has mixed knee states (FL whole, FR hit, RL broken, RR whole) so 300 m knee legibility is directly visible!
        let cast = [
            body(Shape::RaiderDrone, lineup(-26.0, 4.0, 8.0), 0.2, [0.24, -0.15, 0.0, 0.0]),
            body(Shape::RaiderWalker, lineup(-15.0, 2.0, 0.0), 0.2, [0.8, 1.0, 0.2, 0.0]),
            body(Shape::RaiderHull, lineup(-2.0, 0.0, 0.0), 0.35, [1.0, 0.9, 0.25, 0.0]),
            body(Shape::RaiderTower, lineup(14.0, -2.0, 0.0), -0.2, [1.0, 0.3, 0.2, 0.0]),
            body(Shape::RaiderCrane, lineup(38.0, -6.0, 0.0), -0.15, [0.4, crane_knees(0, 1, 2, 0), 0.1, 0.0]),
        ];
        for dist in [100.0_f64, 300.0, 800.0] {
            let eye_xz = base + v3(dist * dir_x, 0.0, dist * dir_z);
            let eye = v3(eye_xz.x, ground.height(eye_xz.x, eye_xz.z) + 40.0, eye_xz.z);
            let fov = if dist > 500.0 { 36.0 } else { 44.0 };
            save(
                &mut stage,
                &cast,
                camera(eye, base + v3(8.0, 6.0, 0.0), fov),
                day_light,
                2.0,
                &format!("{dir}/range-{bg_name}-{:.0}.png", dist),
            );
        }
    }

    // ------------------------------------------------------------------
    // 4. Dusk with their lights (close + 300 m)
    // ------------------------------------------------------------------
    if want("dusk") {
        stage.land().season = Season { winter: 1.0, autumn: 0.0, snow_line: 0.0, lamps: 8.0, ..Season::of(&maps::ALASKA) };
        let lineup = |dx: f64, dz: f64, lift: f64| {
            let p = apron + v3(dx, 0.0, dz);
            v3(p.x, ground.height(p.x, p.z) + lift, p.z)
        };
        let cast = [
            body(Shape::RaiderDrone, lineup(-18.0, 4.0, 4.5), 0.2, [0.22, -0.12, 0.0, 0.0]),
            body(Shape::RaiderWalker, lineup(-10.0, 2.0, 0.0), 0.15, [0.4, 0.8, 0.15, 0.0]),
            body(Shape::RaiderHull, lineup(1.0, 0.0, 0.0), 0.25, [0.0, 0.6, 0.2, 0.0]),
            body(Shape::RaiderTower, lineup(14.0, -1.0, 0.0), -0.15, [1.0, 0.15, 0.18, 0.0]),
            body(Shape::RaiderCrane, lineup(34.0, -4.0, 0.0), -0.15, [0.0, crane_knees(0, 1, 2, 0), 0.1, 0.0]),
        ];
        save(&mut stage, &cast, camera(apron + v3(10.0, 12.0, 52.0), apron + v3(8.0, 8.0, 0.0), 46.0), dusk_light, 3.0, &format!("{dir}/dusk-close.png"));
        save(&mut stage, &cast, camera(apron + v3(65.0, 40.0, 290.0), apron + v3(10.0, 8.0, 0.0), 40.0), dusk_light, 3.0, &format!("{dir}/dusk-300.png"));
    }

    // ------------------------------------------------------------------
    // 5. Hit states, Wrecks, Crane Knee States, and 5 Loose Flying Parts
    // ------------------------------------------------------------------
    if want("broken") {
        stage.land().season = Season { winter: 1.0, autumn: 0.0, snow_line: 0.0, lamps: 0.0, ..Season::of(&maps::ALASKA) };
        let at = |dx: f64, dz: f64, lift: f64| {
            let p = apron + v3(dx, 0.0, dz);
            v3(p.x, ground.height(p.x, p.z) + lift, p.z)
        };
        // Hit lineup (all 5 with hit plates blown off facing camera; crane kneeling with 2 broken knees)
        let hit = [
            body(Shape::RaiderDrone, at(-15.0, 2.0, 2.2), 0.55, [0.15, 0.20, 0.0, 1.0]),
            body(Shape::RaiderWalker, at(-8.0, 1.0, 0.0), 0.55, [0.2, 0.0, 0.0, 0.45]),
            body(Shape::RaiderHull, at(2.0, 0.0, 0.0), 0.55, [0.0, 0.3, 0.2, 1.0]),
            body(Shape::RaiderTower, at(13.0, -1.0, 0.0), 0.15, [0.85, 0.2, 0.15, 1.0]),
            body(Shape::RaiderCrane, at(34.0, -5.0, 0.0), 0.25, [0.0, crane_knees(2, 1, 2, 0), 0.1, 0.0]),
        ];
        save(&mut stage, &hit, camera(apron + v3(22.0, 14.0, 48.0), apron + v3(8.0, 6.0, 0.0), 46.0), day_light, 2.0, &format!("{dir}/broken-hit.png"));

        // Wrecks lineup (clear of parked apron fuel trucks)
        let wrecks = [
            body(Shape::RaiderDroneWreck, at(-24.0, -10.0, 0.0), 0.2, [0.0; 4]),
            body(Shape::RaiderWalkerWreck, at(-17.0, -11.0, 0.0), 0.1, [0.0; 4]),
            body(Shape::RaiderHullWreck, at(-6.0, -13.0, 0.0), 0.2, [0.0; 4]),
            body(Shape::RaiderTowerWreck, at(6.0, -15.0, 0.0), -0.1, [0.0; 4]),
            body(Shape::RaiderCraneWreck, at(26.0, -19.0, 0.0), -0.15, [0.0; 4]),
        ];
        save(&mut stage, &wrecks, camera(apron + v3(10.0, 16.0, 34.0), apron + v3(0.0, 3.0, -13.0), 46.0), day_light, 2.0, &format!("{dir}/broken-wrecks.png"));

        // Five loose flying/fallen parts beside an explorer person for scale (at dusk so lit detached head glows!)
        let [_, person] = scale_refs(&ground, apron, 9.0, 0.0, 0.0);
        let parts = [
            body(Shape::RaiderPartFoot, at(-5.0, 0.0, 0.0), 0.3, [0.0; 4]),
            body(Shape::RaiderPartPlate, at(-2.5, 0.0, 0.0), 0.4, [0.0; 4]),
            body(Shape::RaiderPartBarrel, at(0.2, 0.0, 0.0), 0.5, [0.0; 4]),
            body(Shape::RaiderPartRing, at(3.0, 0.0, 0.0), 0.2, [0.0; 4]),
            body(Shape::RaiderPartHead, at(5.6, 0.0, 0.0), 0.2, [0.0; 4]),
            person,
        ];
        save(&mut stage, &parts, camera(apron + v3(1.5, 2.6, 9.5), apron + v3(1.0, 0.5, 0.0), 42.0), day_light, 2.0, &format!("{dir}/broken-parts.png"));

        // Crane 3-state damage progression: standing (all whole) -> kneeling (2 broken) -> collapsed boom across road (4 broken)
        let mut cstrip = Vec::with_capacity(3);
        let ccam = camera(apron + v3(36.0, 18.0, 36.0), apron + v3(0.0, 11.0, 6.0), 44.0);
        for pose in [
            [0.0, crane_knees(0, 0, 0, 0), 0.0, 0.0],
            [0.0, crane_knees(2, 1, 2, 0), 0.0, 0.0],
            [0.0, crane_knees(2, 2, 2, 2), 0.0, 1.0],
        ] {
            let c = body(Shape::RaiderCrane, apron, 0.0, pose);
            cstrip.push(snap(&mut stage, &[c], ccam, day_light, 2.0));
        }
        let path = format!("{dir}/crane-states.png");
        Picture::grid(&cstrip, 3).save(&path);
        println!("{path}");
    }
}
