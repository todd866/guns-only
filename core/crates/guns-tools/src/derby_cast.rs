//! `guns derby-cast OUT [WIDTHxHEIGHT] [mac|tv]`: draws the entire drone-race cast
//! on the real Alaskan land in winter daylight, dusk, and summer:
//! - Each of the six machines with its driver (front quarter and behind)
//! - All six machines in a row
//! - All six drivers beside the game's two people (full body and face close-up)
//! - Each of the four drones from below and behind at 4 m and 15 m (showing action 0..1)
//! - All seven loose crash parts
//! - The whole race yard at winter day, winter dusk, and summer day

use crate::offscreen::Stage;
use guns_app::{Assets, Land};
use guns_core::{Frame, JetFrame, JetId, Quat, V3, units::deg, v3};
use guns_life::{Body, Picture, Puff, Shape};
use guns_render::models::living::derby_machines::{
    PICKUP_LIFT, PICKUP_WHEEL_RADIUS, QUAD_BARS_AT, QUAD_FRONT_AXLE, QUAD_HALF_TRACK, QUAD_REAR_AXLE, QUAD_WHEEL_RADIUS,
};
use guns_render::land::Season;
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};
use guns_world::maps;

fn body(shape: Shape, at: V3, turn: Quat, tint: [f32; 3]) -> Body {
    Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO }
}

fn facing(heading: f64) -> Quat {
    Quat::from_heading_pitch_bank(heading, 0.0, 0.0)
}

fn looking(eye: V3, at: V3, fov_deg: f64) -> Camera {
    Camera { eye, att: Quat::look((at - eye).unit(), V3::UP), fov_y: deg(fov_deg), near: 0.15 }
}

/// Assemble one of the six derby machines with its driver seated/astride (or toy figure for RC).
fn add_machine(pic: &mut Picture, kind: usize, ground_at: V3, turn: Quat, lamps: f32) {
    let put = |pic: &mut Picture, shape: Shape, local: V3, rot: Quat, scale: f32, tint: [f32; 3], pose: [f32; 4]| {
        pic.add(Body { shape, at: ground_at + turn.rotate(local), turn: turn * rot, scale, tint, pose, vel: V3::ZERO });
    };
    match kind {
        // A. Lifted Kodiak pickup on giant mud tyres + chrome stacks + toothed plough + bed sofa + Driver 1 (Beard)
        0 => {
            let paint = [0.04, 0.16, 0.28];
            let lift = v3(0.0, PICKUP_LIFT, 0.0);
            for shape in [Shape::OwnTruck, Shape::TruckFenders, Shape::TruckBed, Shape::TruckNose, Shape::DerbyPickupKit] {
                put(pic, shape, lift, Quat::IDENTITY, 1.0, paint, [0.0, 0.6, 0.0, lamps]);
            }
            put(pic, Shape::TruckFittings, lift, Quat::IDENTITY, 1.0, [0.6; 3], [0.0; 4]);
            put(pic, Shape::TruckGlass, lift, Quat::IDENTITY, 1.0, [0.6; 3], [0.0; 4]);
            put(pic, Shape::HandWheel, lift + v3(-0.40, 1.122, 0.34), Quat::from_axis_angle(V3::RIGHT, deg(24.0)), 1.0, [0.6; 3], [0.0; 4]);
            // Giant 0.54 m mud tyres on the ground
            for &(z, x, left) in &[
                (1.62, -0.92, true),
                (1.62, 0.92, false),
                (-1.98, -0.92, true),
                (-1.98, 0.92, false),
            ] {
                let rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::DerbyMonsterWheel, v3(x, PICKUP_WHEEL_RADIUS, z), rot, PICKUP_WHEEL_RADIUS as f32, [1.0; 3], [0.0, 0.8, 0.05, 0.0]);
            }
            // Driver 1 (big beard & ear-flap cap) seated cleanly with hands on steering wheel
            put(pic, Shape::DerbyDriverBeard, lift + v3(-0.40, 0.70, -0.36), Quat::IDENTITY, 0.94, [1.0; 3], [0.0, -2.5, 0.0, 0.0]);
        }
        // B. Snowmobile + shark fin + plywood flames + milk crate + Driver 3 (very tall & thin with ski goggles)
        1 => {
            let paint = [0.68, 0.06, 0.04];
            let ride = v3(0.0, 0.07, 0.0);
            put(pic, Shape::SledHull, ride, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, lamps]);
            put(pic, Shape::SledTrack, ride, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            for x in [-0.46, 0.46] {
                put(pic, Shape::SledSki, v3(x, 0.05, 0.94), Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            }
            put(pic, Shape::SledBars, ride + v3(0.0, 0.99, 0.055), Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(pic, Shape::SledDial, ride + v3(0.0, 1.053, 0.319), Quat::from_axis_angle(V3::RIGHT, 0.76), 1.0, paint, [0.0; 4]);
            put(pic, Shape::DerbySledKit, ride, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            // Driver 3 (tall thin woman with ski goggles) sitting astride
            put(pic, Shape::DerbyDriverGoggles, ride + v3(0.0, 0.58, -0.44), Quat::IDENTITY, 0.98, [1.0; 3], [0.0, -3.5, 0.1, 0.0]);
        }
        // C. New Quad bike with racks & bull horns + fat tyres + Driver 5 (pink snowsuit & fur hat)
        2 => {
            let paint = [0.10, 0.24, 0.08];
            put(pic, Shape::DerbyQuad, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, lamps]);
            put(pic, Shape::DerbyQuadBars, v3(QUAD_BARS_AT[0], QUAD_BARS_AT[1], QUAD_BARS_AT[2]), Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            for &(z, x, left) in &[
                (QUAD_FRONT_AXLE, -QUAD_HALF_TRACK, true),
                (QUAD_FRONT_AXLE, QUAD_HALF_TRACK, false),
                (QUAD_REAR_AXLE, -QUAD_HALF_TRACK, true),
                (QUAD_REAR_AXLE, QUAD_HALF_TRACK, false),
            ] {
                let rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::DerbyQuadWheel, v3(x, QUAD_WHEEL_RADIUS, z), rot, QUAD_WHEEL_RADIUS as f32, [1.0; 3], [0.0, 0.8, 0.05, 0.0]);
            }
            // Driver 5 (young woman in bright pink snowsuit & fur hat) sitting astride
            put(pic, Shape::DerbyDriverSnowsuit, v3(0.0, 0.68, -0.24), Quat::IDENTITY, 0.98, [1.0; 3], [0.0, -3.5, 0.0, 0.0]);
        }
        // D. Kart + white garden chair + lawnmower engine with pull cord + Driver 4 (round hi-vis & moustache)
        3 => {
            let paint = [0.04, 0.22, 0.48];
            put(pic, Shape::Kart, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(pic, Shape::KartTail, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(pic, Shape::DerbyKartKit, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0; 4]);
            put(pic, Shape::HandWheel, v3(0.0, 0.51, 0.21), Quat::from_axis_angle(V3::RIGHT, deg(29.0)), 0.72, [0.6; 3], [0.0; 4]);
            for &(z, x, left) in &[(0.61, -0.515, true), (0.61, 0.515, false), (-0.46, -0.515, true), (-0.46, 0.515, false)] {
                let rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::RoadWheel, v3(x, 0.15, z), rot, 0.15, [1.0; 3], [0.0; 4]);
            }
            // Driver 4 (round man in hi-vis overall with big moustache) seated in the garden chair!
            put(pic, Shape::DerbyDriverHiVis, v3(0.0, 0.24, -0.28), Quat::IDENTITY, 0.92, [1.0; 3], [0.0, -2.5, 0.1, 0.0]);
        }
        // E. Buggy + scaffolding-pipe roll cage + snowball bath tub on roof + Driver 2 (grey plait & welding apron)
        4 => {
            let paint = [0.06, 0.34, 0.36];
            for shape in [Shape::Buggy, Shape::HarePanels, Shape::HareCooler, Shape::DerbyBuggyKit] {
                put(pic, shape, V3::ZERO, Quat::IDENTITY, 1.0, paint, [1.0, 0.5, 0.0, lamps]);
            }
            put(pic, Shape::HandWheel, v3(-0.36, 1.17, 0.21), Quat::from_axis_angle(V3::RIGHT, deg(20.0)), 1.0, [0.6; 3], [0.0; 4]);
            for &(z, x, left) in &[(1.18, -0.87, true), (1.18, 0.87, false), (-1.26, -0.87, true), (-1.26, 0.87, false)] {
                let rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::HareWheel, v3(x, 0.40, z), rot, 0.40, [1.0; 3], [0.0, 0.8, 0.05, 0.0]);
                let arm_rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::HareCorner, v3(0.0, 0.0, z), arm_rot, 1.0, [1.0; 3], [0.0; 4]);
            }
            // Driver 2 (woman with grey plait & leather welding apron) seated inside the scaffold cage
            put(pic, Shape::DerbyDriverWelder, v3(-0.36, 0.74, -0.32), Quat::IDENTITY, 0.94, [1.0; 3], [0.0, -2.5, 0.0, 0.0]);
        }
        // F. True-size RC car (Odyssey) + 1.9 m whip flag + toy figure + blinding front LED bar
        _ => {
            let paint = [0.78, 0.14, 0.03];
            put(pic, Shape::Odyssey, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, 1.0]);
            put(pic, Shape::DerbyRcKit, V3::ZERO, Quat::IDENTITY, 1.0, paint, [0.0, 0.0, 0.0, 1.0]);
            for &(z, x, left) in &[(0.28, -0.23, true), (0.28, 0.23, false), (-0.28, -0.23, true), (-0.28, 0.23, false)] {
                let rot = Quat::from_axis_angle(V3::UP, if left { deg(180.0) } else { 0.0 });
                put(pic, Shape::OdysseyWheel, v3(x, 0.116, z), rot, 0.116, [1.0; 3], [0.0; 4]);
            }
        }
    }
}

/// Build the full race yard: open-ended barn (with RC owner on the roof), start arch,
/// tyre & bale walls, oil-drum fire with smoke/sparks, lamp strings, camp chairs,
/// sledges, soup trailer with steam, eight crowd people in three poses, machines & drones.
fn build_yard(land: &dyn Land, origin: V3, summer: bool, lamps: f32) -> Picture {
    let mut pic = Picture::roomy();
    let snow_hide = if summer { 1.0_f32 } else { 0.0_f32 };
    let at = |x: f64, z: f64, up: f64| v3(origin.x + x, land.height(origin.x + x, origin.z + z) + up, origin.z + z);

    // 1. Open-ended barn (5.5 m wide inside) along the track at z = -4.0
    let barn_pos = at(0.0, -4.0, 0.0);
    pic.add(Body { shape: Shape::DerbyBarn, at: barn_pos, turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [0.0, snow_hide, 0.0, lamps], vel: V3::ZERO });

    // RC owner (old man in dressing gown over thermals & rubber boots) standing on the barn roof platform holding the transmitter!
    let roof_spot = barn_pos + v3(0.0, 6.01, 3.15);
    pic.add(Body { shape: Shape::DerbyDriverGown, at: roof_spot, turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [0.0, -4.5, 0.0, 0.0], vel: V3::ZERO });
    pic.add(Body { shape: Shape::DerbyTransmitter, at: roof_spot + v3(0.0, 1.08, 0.34), turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });

    // 2. Start arch with tractor lamps at z = +8.5
    pic.add(Body { shape: Shape::DerbyStartArch, at: at(0.0, 8.5, 0.0), turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [0.0, 0.0, 0.0, lamps], vel: V3::ZERO });

    // 3. Tyre walls & straw bale walls framing the track corridor
    for &(x, z, ang) in &[
        (-4.4, 3.8, deg(90.0)),
        (4.4, 3.8, deg(90.0)),
        (-5.2, 12.2, deg(76.0)),
        (5.2, 12.2, deg(-76.0)),
    ] {
        pic.add(Body { shape: Shape::DerbyTyreWall, at: at(x, z, 0.0), turn: facing(ang), scale: 1.0, tint: [1.0; 3], pose: [0.0, snow_hide, 0.0, 0.0], vel: V3::ZERO });
    }
    for &(x, z, ang) in &[
        (-4.6, 0.2, deg(90.0)),
        (4.6, 0.2, deg(90.0)),
        (-6.2, 7.6, deg(15.0)),
        (6.4, 7.6, deg(-18.0)),
    ] {
        pic.add(Body { shape: Shape::DerbyBaleWall, at: at(x, z, 0.0), turn: facing(ang), scale: 1.0, tint: [1.0; 3], pose: [0.0, snow_hide, 0.0, 0.0], vel: V3::ZERO });
    }

    // 4. Oil-drum fire with rising smoke & warm spark puffs on the left spectator paddock
    let fire_at = at(-6.8, 3.6, 0.0);
    pic.add(Body { shape: Shape::DerbyFireDrum, at: fire_at, turn: facing(0.4), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });
    for k in 0..8 {
        let t = k as f32 / 8.0;
        let up = 1.15 + t * 3.8;
        pic.puffs.push(Puff {
            at: fire_at + v3(0.18 * f64::from(t), f64::from(up), -0.10 * f64::from(t)),
            radius: 0.28 + 0.55 * t,
            thick: (0.42 * (1.0 - t * 0.7)).max(0.06),
            color: if k < 2 { [0.95, 0.45, 0.14] } else { [0.58, 0.56, 0.55] },
            above: up + 4.0,
            seed: k as f32 * 0.13,
            age: 1.0 + t * 5.0,
            lies: 0.4,
        });
    }

    // 5. Strings of festoon lamps flanking the spectator yard
    pic.add(Body { shape: Shape::DerbyLampString, at: at(-7.0, 6.2, 0.0), turn: facing(deg(22.0)), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });
    pic.add(Body { shape: Shape::DerbyLampString, at: at(7.0, 6.0, 0.0), turn: facing(deg(-20.0)), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });

    // 6. Soup trailer on the right paddock with rising steam puffs!
    let soup_at = at(7.6, 3.2, 0.0);
    pic.add(Body { shape: Shape::DerbySoupTrailer, at: soup_at, turn: facing(deg(-110.0)), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });
    let pot_world = soup_at + facing(deg(-110.0)).rotate(v3(0.88, 1.72, 0.0));
    for k in 0..6 {
        let t = k as f32 / 6.0;
        let up = 0.15 + t * 1.9;
        pic.puffs.push(Puff {
            at: pot_world + v3(-0.08 * f64::from(t), f64::from(up), 0.06 * f64::from(t)),
            radius: 0.18 + 0.34 * t,
            thick: (0.36 * (1.0 - t * 0.72)).max(0.05),
            color: [0.90, 0.92, 0.95],
            above: up + 4.0,
            seed: 0.41 + k as f32 * 0.11,
            age: 0.8 + t * 3.0,
            lies: 0.2,
        });
    }

    // 7. Camp chairs & winter sledges
    pic.add(body(Shape::DerbyCampChair, at(-8.4, 2.2, 0.0), facing(deg(48.0)), [0.06, 0.26, 0.12]));
    pic.add(body(Shape::DerbyCampChair, at(-8.8, 3.4, 0.0), facing(deg(75.0)), [0.08, 0.14, 0.36]));
    pic.add(body(Shape::DerbySledge, at(-5.6, 5.8, 0.0), facing(deg(34.0)), [1.0; 3]));
    pic.add(body(Shape::DerbySledge, at(6.0, 5.8, 0.0), facing(deg(-42.0)), [1.0; 3]));

    // 8. Eight people of the crowd in all three poses (cheering, warming hands, holding glowing phone!)
    let crowd_specs: [(Shape, f64, f64, f64, f32, [f32; 3]); 8] = [
        // Three warming their hands around the fire drum
        (Shape::DerbyCrowdWarm, -6.1, 2.5, deg(-28.0), 0.98, [0.58, 0.08, 0.06]),
        (Shape::DerbyCrowdWarm, -7.8, 3.1, deg(68.0), 1.03, [0.05, 0.24, 0.34]),
        (Shape::DerbyCrowdWarm, -7.0, 4.7, deg(172.0), 0.95, [0.16, 0.30, 0.10]),
        // Three cheering near the start & soup trailer
        (Shape::DerbyCrowdCheer, -5.2, 9.6, deg(62.0), 1.02, [0.74, 0.36, 0.03]),
        (Shape::DerbyCrowdCheer, 5.3, 9.4, deg(-65.0), 0.96, [0.44, 0.06, 0.36]),
        (Shape::DerbyCrowdCheer, 6.2, 4.6, deg(-55.0), 1.00, [0.08, 0.38, 0.28]),
        // Two holding up glowing telephones filming the race!
        (Shape::DerbyCrowdPhone, -4.8, 6.4, deg(85.0), 0.99, [0.06, 0.12, 0.32]),
        (Shape::DerbyCrowdPhone, 4.9, 6.6, deg(-82.0), 1.04, [0.64, 0.12, 0.08]),
    ];
    for (shape, x, z, ang, sc, tint) in crowd_specs {
        pic.add(Body { shape, at: at(x, z, 0.0), turn: facing(ang), scale: sc, tint, pose: [0.0; 4], vel: V3::ZERO });
    }

    // 9. Machines staged on the grid + drones hovering overhead!
    add_machine(&mut pic, 0, at(-1.3, 4.4, 0.0), facing(deg(3.0)), lamps);
    add_machine(&mut pic, 4, at(1.4, 5.4, 0.0), facing(deg(-4.0)), lamps);
    add_machine(&mut pic, 2, at(-1.2, 10.6, 0.0), facing(deg(5.0)), lamps);
    add_machine(&mut pic, 3, at(1.1, 11.2, 0.0), facing(deg(-6.0)), lamps);
    add_machine(&mut pic, 1, at(0.0, -0.8, 0.0), facing(0.0), lamps);
    add_machine(&mut pic, 5, at(0.0, 12.8, 0.0), facing(0.0), 1.0);

    // Four drones hovering in action over the yard!
    pic.add(Body { shape: Shape::DerbyDroneChaser, at: at(-2.4, 9.5, 3.6), turn: facing(deg(25.0)), scale: 1.0, tint: [1.0; 3], pose: [0.85, 0.0, 0.0, 1.0], vel: V3::ZERO });
    pic.add(Body { shape: Shape::DerbyDroneSplatter, at: at(2.2, 10.2, 3.9), turn: facing(deg(-30.0)), scale: 1.0, tint: [1.0; 3], pose: [0.75, 0.0, 0.0, 1.0], vel: V3::ZERO });
    pic.add(Body { shape: Shape::DerbyDroneTow, at: at(-1.6, 5.8, 4.8), turn: facing(deg(10.0)), scale: 1.0, tint: [1.0; 3], pose: [0.60, 0.0, 0.0, 1.0], vel: V3::ZERO });
    pic.add(Body { shape: Shape::DerbyDroneUmbrella, at: at(2.8, 5.2, 4.1), turn: facing(deg(-15.0)), scale: 1.0, tint: [1.0; 3], pose: [1.0, 0.0, 0.0, 1.0], vel: V3::ZERO });

    pic
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("usage: guns derby-cast OUT [WIDTHxHEIGHT] [mac|tv]");
    std::fs::create_dir_all(dir).expect("create output folder");
    let size = crate::size(args.get(1));
    let tier = args.get(2).map_or("tv", String::as_str);
    let quality = if tier == "mac" { Quality { scale: 1.0, ..Quality::MAC } } else { Quality { scale: 1.0, ..Quality::TV } };
    let mut stage = Stage::open(size, quality);
    let assets_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = Assets::read_for(&assets_dir, b"begun yes\nover alaska-drive\n").expect("assets");
    let terrain = stage.load_all(&files).expect("load terrain");
    let land: &dyn Land = &terrain;

    // Clean flat open pad on the Alaska apron (offset well clear of runway signs).
    let (ox, oz) = (guns_world::base::MIDDLE[0] + 120.0, guns_world::base::MIDDLE[1] + 70.0);
    let origin = v3(ox, land.height(ox, oz), oz);
    let day_light = Light { sun: V3::from_heading(deg(145.0), deg(28.0)) };
    let dusk_light = Light { sun: V3::from_heading(deg(235.0), deg(-1.2)) };
    let weather = Weather::default();
    stage.clouds(&weather);

    let set_winter = |stage: &mut Stage, lamps: f32| {
        // Clear crisp Alaskan winter: snowy ground (winter=1, snow_line=0) with zero blizzard whiteout fog (white=0)!
        stage.land().season = Season { winter: 1.0, snow_line: 0.0, white: 0.0, frost: 0.35, lamps, ..Season::of(&maps::ALASKA) };
    };
    let set_summer = |stage: &mut Stage| {
        stage.land().season = Season { winter: 0.0, autumn: 0.0, snow_line: 1600.0, white: 0.0, frost: 0.0, lamps: 0.0, ..Season::of(&maps::ALASKA) };
    };

    let render = |stage: &mut Stage, pic: &Picture, cam: Camera, light: Light, time: f64, name: &str| {
        let frame = Frame { player: JetFrame { id: JetId(1), pos: cam.eye + V3::UP * 5000.0, alive: false, ..Default::default() }, ..Default::default() };
        let scene = Scene { camera: cam, seat: Seat::Outside, light, weather, time, exposure: 1.0, frame: &frame };
        stage.life().show(pic);
        let path = format!("{dir}/{tier}-{name}.png");
        stage.picture(&scene).save(&path);
        println!("{path}");
    };

    // --- 1. Each of the six machines with its driver: front quarter & behind ---
    set_winter(&mut stage, 0.0);
    let machine_names = ["pickup", "sled", "quad", "kart", "buggy", "rc"];
    let machine_views: [(f64, f64, f64, f64); 6] = [
        // (dist_front, up_front, look_y, dist_back)
        (6.8, 2.2, 1.25, 6.4), // pickup
        (3.8, 1.4, 0.90, 3.8), // sled
        (3.6, 1.4, 0.90, 3.6), // quad
        (3.2, 1.2, 0.65, 3.2), // kart
        (5.0, 2.0, 1.35, 5.0), // buggy
        (3.2, 1.3, 0.98, 3.2), // rc (frames tall 1.9 m whip flag + tiny car & toy driver!)
    ];
    for (idx, &mname) in machine_names.iter().enumerate() {
        let mut pic = Picture::roomy();
        let spot = v3(origin.x, land.height(origin.x, origin.z), origin.z);
        add_machine(&mut pic, idx, spot, facing(0.0), 0.35);
        let (df, uf, ly, db) = machine_views[idx];
        let look = spot + v3(0.0, ly, 0.0);
        // Front-right quarter view (catching sunlight cleanly on the face & nose)
        render(&mut stage, &pic, looking(spot + v3(df * 0.62, uf, df * 0.78), look, 40.0), day_light, 1.0, &format!("machine-{mname}-front"));
        // Rear-left quarter view (catching tail, sofa/crate/lawnmower/tub/flag & driver from behind)
        render(&mut stage, &pic, looking(spot + v3(-db * 0.45, uf, -db * 0.89), look, 40.0), day_light, 1.0, &format!("machine-{mname}-back"));
    }

    // --- 2. All six machines in a row ---
    {
        let mut pic = Picture::roomy();
        let xs = [-8.4, -4.6, -1.6, 1.1, 4.4, 7.6];
        for (idx, &x) in xs.iter().enumerate() {
            let spot = v3(origin.x + x, land.height(origin.x + x, origin.z), origin.z);
            add_machine(&mut pic, idx, spot, facing(deg(18.0)), 0.4);
        }
        render(&mut stage, &pic, looking(origin + v3(1.5, 3.6, 16.5), origin + v3(-0.3, 1.1, 0.0), 42.0), day_light, 1.0, "all-machines");
    }

    // --- 3. Six drivers in a row beside the two people of the game (Explorer + Person) ---
    {
        let mut pic = Picture::roomy();
        let cast: [(Shape, [f32; 3], [f32; 4]); 8] = [
            (Shape::Explorer, [0.82, 0.24, 0.03], [0.0, 0.0, 0.0, 0.0]),
            (Shape::Person, [0.08, 0.22, 0.36], [0.0, -4.0, 0.0, 0.0]),
            (Shape::DerbyDriverBeard, [1.0; 3], [0.0; 4]),
            (Shape::DerbyDriverWelder, [1.0; 3], [0.0; 4]),
            (Shape::DerbyDriverGoggles, [1.0; 3], [0.0; 4]),
            (Shape::DerbyDriverHiVis, [1.0; 3], [0.0; 4]),
            (Shape::DerbyDriverSnowsuit, [1.0; 3], [0.0; 4]),
            (Shape::DerbyDriverGown, [1.0; 3], [0.0, -4.5, 0.0, 0.0]),
        ];
        for (i, &(shape, tint, pose)) in cast.iter().enumerate() {
            let x = (i as f64 - 3.5) * 1.05;
            let spot = v3(origin.x + x, land.height(origin.x + x, origin.z), origin.z);
            pic.add(Body { shape, at: spot, turn: facing(0.0), scale: 1.0, tint, pose, vel: V3::ZERO });
            if shape == Shape::DerbyDriverGown {
                pic.add(Body { shape: Shape::DerbyTransmitter, at: spot + v3(0.0, 1.08, 0.34), turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO });
            }
        }
        render(&mut stage, &pic, looking(origin + v3(0.0, 1.35, 8.6), origin + v3(0.0, 1.05, 0.0), 34.0), day_light, 1.0, "drivers-lineup");
        // Closer waist-up face comparison shot of ALL six drivers beside Explorer & Person
        render(&mut stage, &pic, looking(origin + v3(0.2, 1.56, 6.4), origin + v3(0.2, 1.54, 0.0), 30.0), day_light, 1.0, "drivers-faces");
    }

    // --- 4. Four drones: from below and from behind at 4 m and 15 m ---
    let drones: [(&str, Shape); 4] = [
        ("chaser", Shape::DerbyDroneChaser),
        ("splatter", Shape::DerbyDroneSplatter),
        ("tow", Shape::DerbyDroneTow),
        ("umbrella", Shape::DerbyDroneUmbrella),
    ];
    for &(dname, shape) in &drones {
        let hover = origin + v3(0.0, 3.6, 0.0);
        let mut pic = Picture::roomy();
        let act = if shape == Shape::DerbyDroneTow { 0.65_f32 } else { 1.0_f32 };
        let aim = if shape == Shape::DerbyDroneTow { hover - v3(0.0, 0.55, 0.0) } else { hover };
        pic.add(Body { shape, at: hover, turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [act, 0.0, 0.0, 1.0], vel: V3::ZERO });
        // 4 m from below (looking up from ahead/below like a driver spotting it!)
        let eye_below = aim + v3(1.1, -2.5, 2.9); // ~4.0 m distance
        render(&mut stage, &pic, looking(eye_below, aim, 38.0), day_light, 0.25, &format!("drone-{dname}-4m-below"));
        // 4 m from behind (slight rear-quarter so forward boxing glove / hook / umbrella reads clearly)
        let eye_behind = aim + v3(1.6, 0.40, -3.65); // ~4.0 m distance
        render(&mut stage, &pic, looking(eye_behind, aim, 38.0), day_light, 0.25, &format!("drone-{dname}-4m-behind"));
    }
    // All four drones side by side at 15 m (from below and from behind) + action 0 vs 1 check
    {
        let mut pic = Picture::roomy();
        let hover_y = 6.0;
        for (i, &(_, shape)) in drones.iter().enumerate() {
            let x = (i as f64 - 1.5) * 2.6;
            pic.add(Body { shape, at: origin + v3(x, hover_y, 0.0), turn: facing(0.0), scale: 1.0, tint: [1.0; 3], pose: [1.0, 0.0, 0.0, 1.0], vel: V3::ZERO });
        }
        let target = origin + v3(0.0, hover_y, 0.0);
        // 15 m below (driver looking up from the road)
        render(&mut stage, &pic, looking(target + v3(0.0, -4.8, 14.2), target, 38.0), day_light, 0.25, "drones-15m-below");
        // 15 m behind
        render(&mut stage, &pic, looking(target + v3(2.2, 1.0, -14.8), target, 38.0), day_light, 0.25, "drones-15m-behind");

        // Close side-by-side comparison of action = 0.0 (top row) vs action = 1.0 (bottom row)
        let mut cmp = Picture::roomy();
        for (i, &(_, shape)) in drones.iter().enumerate() {
            let x = (i as f64 - 1.5) * 2.2;
            cmp.add(Body { shape, at: origin + v3(x, 4.7, 0.0), turn: facing(deg(28.0)), scale: 1.0, tint: [1.0; 3], pose: [0.0, 0.0, 0.0, 1.0], vel: V3::ZERO });
            cmp.add(Body { shape, at: origin + v3(x, 2.8, 0.0), turn: facing(deg(28.0)), scale: 1.0, tint: [1.0; 3], pose: [1.0, 0.0, 0.0, 1.0], vel: V3::ZERO });
        }
        render(&mut stage, &cmp, looking(origin + v3(0.0, 3.3, 9.6), origin + v3(0.0, 3.3, 0.0), 38.0), day_light, 0.25, "drones-action-0-vs-1");
    }

    // --- 5. All seven loose crash parts in a row ---
    {
        let mut pic = Picture::roomy();
        let loose = [
            Shape::DerbyLooseFurHat,
            Shape::DerbyLooseCap,
            Shape::DerbyLooseHubCap,
            Shape::DerbyLooseBumper,
            Shape::DerbyLooseDoor,
            Shape::DerbyLooseChair,
            Shape::DerbyLooseBale,
        ];
        let xs = [-3.9, -3.0, -2.0, -0.5, 1.3, 2.8, 4.1];
        for (&shape, &x) in loose.iter().zip(&xs) {
            let spot = v3(origin.x + x, land.height(origin.x + x, origin.z) + 0.05, origin.z);
            pic.add(body(shape, spot, facing(deg(20.0)), [1.0; 3]));
        }
        render(&mut stage, &pic, looking(origin + v3(0.2, 2.2, 7.6), origin + v3(0.2, 0.55, 0.0), 40.0), day_light, 1.0, "loose-parts");
    }

    // --- 6. The whole place: winter day, winter dusk, and summer day ---
    let place_cam = looking(origin + v3(-11.5, 4.8, 22.5), origin + v3(0.0, 2.2, 3.0), 46.0);
    let place_close = looking(origin + v3(-9.5, 2.2, 12.2), origin + v3(0.0, 1.8, 3.2), 46.0);

    // Winter day
    set_winter(&mut stage, 0.0);
    let yard_day = build_yard(land, origin, false, 0.25);
    render(&mut stage, &yard_day, place_cam, day_light, 2.0, "place-winter-day");
    render(&mut stage, &yard_day, place_close, day_light, 2.0, "place-winter-day-close");

    // Winter dusk (glowing barn lamps, tractor start lamps, lamp strings, fire drum, soup counter & phone screens!)
    set_winter(&mut stage, 1.0);
    let yard_dusk = build_yard(land, origin, false, 1.0);
    render(&mut stage, &yard_dusk, place_cam, dusk_light, 2.0, "place-winter-dusk");
    render(&mut stage, &yard_dusk, place_close, dusk_light, 2.0, "place-winter-dusk-close");

    // Summer day (no snow on ground, barn roof, tyre walls, or hay bales!)
    set_summer(&mut stage);
    let yard_summer = build_yard(land, origin, true, 0.0);
    render(&mut stage, &yard_summer, place_cam, day_light, 2.0, "place-summer-day");
}
