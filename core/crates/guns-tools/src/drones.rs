//! `guns fire-drones OUT [WIDTHxHEIGHT] [mac|tv]`: draws the firefighting drones from every angle —
//! roof close-up, take-off, goose line from behind and from below against smoke, bag drops, hot air
//! throwing a drone about, the 40 m hose drone from above, and heat view by day, night and over town.

use guns_app::blaze::drones::{BirdState, Flock, Focus, line::BagJob, thermal_spots};
use guns_app::blaze::{Blaze, Site};
use guns_app::wheels::Wheels;
use guns_app::{App, Land, Terrain};
use guns_core::math::{atan2, sin_cos};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Quat, V3, v3};
use guns_flight::quad::{Quad, Spec};
use guns_render::guns_life::fire::{Air, Tuning};
use guns_render::{Camera, Overlay, Quality, Scene};

fn look_at(eye: V3, target: V3, fov_deg: f64) -> Camera {
    let d = target - eye;
    let heading = atan2(d.x, d.z);
    let pitch = atan2(d.y, d.flat().length().max(1e-4));
    Camera {
        eye,
        att: Quat::from_heading_pitch_bank(heading, pitch, 0.0),
        fov_y: deg(fov_deg),
        near: 0.08,
    }
}

fn make_app(land: &Terrain, size: (u32, u32), truck_at: [f64; 2], heading: f64, hour: f64) -> App {
    let cfg = crate::player::known("begun yes\nover alaska-drive\nview chase\n");
    let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
    app.set_shape(size);
    let mut w = Wheels::free_drive(land, None);
    (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, hour, 0.0);
    w.stand(truck_at, heading, land);
    app.drive(w);
    app
}

fn warm_app(app: &mut App, frames: u32) {
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for f in 0..=frames {
        app.advance(f as f64 / 60.0, &idle);
    }
}

#[allow(clippy::too_many_arguments)]
fn save_custom(
    stage: &mut crate::offscreen::Stage,
    app: &mut App,
    land: &Terrain,
    cam: Camera,
    thermal: bool,
    smoke_blind: f32,
    overlay: Option<Overlay>,
    path: &str,
) {
    stage.cut(app);
    stage.show_life(app);
    if let Some(blaze) = app.blaze.as_deref() {
        stage.life().show_fire(&blaze.fire, &blaze.spray, cam.eye, |e, n| land.height(e, n));
    }
    let spots = if thermal {
        app.blaze.as_deref().map_or_else(Vec::new, |b| thermal_spots(b, cam.eye))
    } else {
        Vec::new()
    };
    stage.set_thermal(thermal, smoke_blind, &spots);
    let ov = overlay.unwrap_or_else(|| Overlay::new(stage.size()));
    let scene = Scene { camera: cam, ..app.scene() };
    stage.picture_under(&scene, &ov).save(path);
}

fn step_both(flock: &mut Flock, blaze: &mut Blaze, land: &Terrain, seconds: f64) {
    let steps = (seconds / DT).round() as usize;
    for _ in 0..steps {
        flock.step(blaze, land);
        blaze.step(land);
    }
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("guns fire-drones OUT [WIDTHxHEIGHT] [mac|tv]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let (name, tier) = if args.get(2).is_some_and(|t| t == "tv") { ("tv", Quality::TV) } else { ("mac", Quality::MAC) };
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
    let land = stage.load_all(&files).expect("the Alaska map");

    let air = Air { wind: v3(2.2, 0.0, 1.0), cold: -7.0, drought: 0.3 };
    let mut blaze = Blaze::begin(Site::Shed, 7, &land, air, Tuning::default());
    for _ in 0..(65.0 / DT) as usize {
        blaze.step(&land);
    }
    let middle = blaze.middle();
    // Park the truck cleanly on the open road shoulder ~26 m from the shed facing the fire.
    let truck_xz = [middle.x - 19.0, middle.z - 18.0];
    let heading = atan2(middle.x - truck_xz[0], middle.z - truck_xz[1]);
    let truck_y = land.height(truck_xz[0], truck_xz[1]);
    let (s, c) = sin_cos(heading);
    let fwd = v3(s, 0.0, c);
    let right = v3(c, 0.0, -s);
    // Sit flush on the Kodiak pickup roof crown (`y = 1.85` above ground).
    let roof = v3(truck_xz[0], truck_y + 1.85, truck_xz[1]) - fwd * 0.15;

    // 1. Roof close-up: neat row of drones resting flush on the truck roof showing arms, motors, rings, gimbal & cloth bags.
    {
        let mut app = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b = blaze.clone();
        b.drones = Some(Flock::parked(roof, heading));
        app.blaze = Some(Box::new(b));
        warm_app(&mut app, 6);
        let cam = look_at(roof + right * 2.4 + V3::UP * 1.15 + fwd * 1.4, roof + V3::UP * 0.10 - fwd * 0.85, 46.0);
        let path = format!("{dir}/{name}-01-roof.png");
        save_custom(&mut stage, &mut app, &land, cam, false, 0.0, None, &path);
        println!("{path}");
    }

    // 2. Take-off: staggered lift-off from the truck roof toward the burning shed and dark rising smoke plume.
    let mut flock = Flock::launch(roof, heading);
    let mut b_takeoff = blaze.clone();
    {
        flock.hands.wish.ahead = 0.48;
        step_both(&mut flock, &mut b_takeoff, &land, 2.5);
        flock.hands.rest();
        let mut app = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b = b_takeoff.clone();
        b.drones = Some(flock.clone());
        app.blaze = Some(Box::new(b));
        warm_app(&mut app, 4);
        let cam = look_at(roof - fwd * 5.8 + right * 4.8 + V3::UP * 2.0, flock.scout.quad.pos + V3::UP * 0.5, 52.0);
        let path = format!("{dir}/{name}-02-takeoff.png");
        save_custom(&mut stage, &mut app, &land, cam, false, 0.0, None, &path);
        println!("{path}");
    }

    // 3, 4, 5. The goose line from behind, from below against smoke, and the letting go over the shed!
    {
        let mut b = b_takeoff.clone();
        let mut f = flock.clone();
        for _ in 0..(4.6 / DT) as usize {
            let to = middle - f.scout.quad.pos;
            let want = (to.flat().length() / 12.0).clamp(0.0, 0.72);
            f.hands.wish.ahead = want;
            f.step(&mut b, &land);
            b.step(&land);
        }
        f.hands.rest();
        // Order a drop so front birds release their 20 L bags and peel off empty on the sweeping return arc
        // while rear birds still stream in with full bulging cloth bags!
        f.order_drop(&b);
        step_both(&mut f, &mut b, &land, 2.2);

        let mut app = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b_shot = b.clone();
        b_shot.drones = Some(f.clone());
        app.blaze = Some(Box::new(b_shot));
        warm_app(&mut app, 2);

        // 03: Line from behind & slightly above in clear open air above the tree crowns, framing all 6 birds against the smoke!
        let center_line = f.line[2].bird.quad.pos.lerp(f.line[4].bird.quad.pos, 0.5);
        let cam_behind = look_at(
            center_line - fwd * 8.5 - right * 4.5 + V3::UP * 3.8,
            middle + V3::UP * 6.5,
            56.0,
        );
        let p3 = format!("{dir}/{name}-03-line-behind.png");
        save_custom(&mut stage, &mut app, &land, cam_behind, false, 0.0, None, &p3);
        println!("{p3} (drops={})", f.drops_completed);

        // 04: Line from below on the clear road shoulder looking up at full bulging bags + empty returning bird against sky & smoke!
        let mid_line = f.line[1].bird.quad.pos.lerp(f.line[3].bird.quad.pos, 0.5);
        let cam_below = look_at(
            v3(roof.x - fwd.x * 1.5 - right.x * 2.5, truck_y + 2.4, roof.z - fwd.z * 1.5 - right.z * 2.5),
            mid_line + V3::UP * 1.2,
            54.0,
        );
        let p4 = format!("{dir}/{name}-04-line-below.png");
        save_custom(&mut stage, &mut app, &land, cam_below, false, 0.0, None, &p4);
        println!("{p4}");

        // 05: The letting go — closer clear angle showing water drops splashing into the burning shed & drones peeling off!
        step_both(&mut f, &mut b, &land, 1.4);
        let mut app5 = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b5 = b.clone();
        b5.drones = Some(f.clone());
        app5.blaze = Some(Box::new(b5));
        warm_app(&mut app5, 2);
        let cam_drop = look_at(middle - fwd * 12.0 - right * 6.5 + V3::UP * 10.5, middle + V3::UP * 4.5, 50.0);
        let p5 = format!("{dir}/{name}-05-drop.png");
        save_custom(&mut stage, &mut app5, &land, cam_drop, false, 0.0, None, &p5);
        println!("{p5} (drops={}, parcels={})", f.drops_completed, b.spray.parcels().len());
    }

    // 6. Hot air throwing a drone about over the flames (sharp tip, blinking orange-red warning lamps).
    {
        let mut b = blaze.clone();
        let mut f = Flock::launch(roof, heading);
        let hot = b.fire.hearths().iter().max_by(|x, y| x.power.total_cmp(&y.power)).map_or(middle, |h| h.at);
        f.scout.quad = Quad::hovering_with(&Spec::FIRE, v3(hot.x, hot.y + 4.4, hot.z), heading);
        f.scout.before = f.scout.quad;
        f.scout.state = BirdState::Airborne;
        step_both(&mut f, &mut b, &land, 1.35);
        f.scout.heat_load = f.scout.heat_load.max(0.75);
        // Set time to an "on" phase of the 7 Hz warning blink so the orange-red warning lamps shine brightly!
        f.time = 0.04;
        let mut app = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b6 = b.clone();
        b6.drones = Some(f.clone());
        app.blaze = Some(Box::new(b6));
        warm_app(&mut app, 1);
        let dpos = f.scout.quad.pos;
        let cam_hot = look_at(dpos + right * 2.4 - fwd * 2.2 + V3::UP * 1.1, dpos - V3::UP * 0.5, 48.0);
        let p6 = format!("{dir}/{name}-06-updraught.png");
        save_custom(&mut stage, &mut app, &land, cam_hot, false, 0.0, None, &p6);
        println!("{p6} (heat_load={:.2}, up={:.1} m/s)", f.scout.heat_load, f.scout.last_updraught.y);
    }

    // 7. The hose drone from above and behind: silky smooth sagging 40 m line from truck + 4 L/s water stream into roof.
    {
        let mut b = blaze.clone();
        let mut f = Flock::launch(roof, heading);
        f.toggle_focus();
        assert_eq!(f.focus, Focus::Hose);
        let over = middle - fwd * 6.0 + V3::UP * 10.5;
        f.hose.bird.quad = Quad::hovering_with(&Spec::FIRE, over, heading);
        f.hose.bird.before = f.hose.bird.quad;
        f.hose.bird.state = BirdState::Airborne;
        f.hose.spraying = true;
        step_both(&mut f, &mut b, &land, 2.4);
        let mut app = make_app(&land, size, truck_xz, heading, 13.0);
        let mut b7 = b.clone();
        b7.drones = Some(f.clone());
        app.blaze = Some(Box::new(b7));
        warm_app(&mut app, 2);
        let hpos = f.hose.bird.quad.pos;
        // Closer clear road-side angle showing the leaning hose drone, smooth sagging hose, and 4 L/s water stream!
        let cam_hose = look_at(hpos - fwd * 5.2 - right * 4.8 + V3::UP * 3.6, middle - fwd * 2.0 + V3::UP * 4.2, 54.0);
        let p7 = format!("{dir}/{name}-07-hose.png");
        save_custom(&mut stage, &mut app, &land, cam_hose, false, 0.0, None, &p7);
        println!("{p7} (push={:.0} N, parcels={})", f.hose.last_jet_push.length(), b.spray.parcels().len());
    }

    // 8 & 9. Thermal heat view by DAY and by true dark NIGHT over the fire (black snow, grey truck, white fire & coals!).
    for (tag, hour) in [("08-heat-day", 13.0), ("09-heat-night", 2.0)] {
        let mut b = blaze.clone();
        let splash: Vec<V3> = b.fire.cells().iter().filter(|c| c.flame > 0.1).step_by(2).map(|c| c.at).collect();
        for at in splash {
            b.fire.strike(at, 1.5, 13.0, true);
        }
        let mut f = Flock::launch(roof, heading);
        f.scout.quad = Quad::hovering_with(
            &Spec::FIRE,
            middle - fwd * 14.0 + right * 8.0 + V3::UP * 11.0,
            atan2(fwd.x - right.x * 0.4, fwd.z - right.z * 0.4),
        );
        f.scout.before = f.scout.quad;
        f.scout.state = BirdState::Airborne;
        f.thermal = true;
        for bag in &mut f.line {
            bag.job = BagJob::Rack;
        }
        let mut app = make_app(&land, size, truck_xz, heading, hour);
        app.blaze = Some(Box::new(b));
        warm_app(&mut app, 4);
        if let Some(bl) = &mut app.blaze {
            bl.drones = Some(f.clone());
        }
        // Frame BOTH the parked warm truck AND the blazing fire & glowing coals in the same thermal picture!
        let cam = look_at(roof - fwd * 10.0 - right * 11.0 + V3::UP * 12.0, middle - fwd * 5.0 + V3::UP * 1.5, 56.0);
        let ov = app.overlay(size);
        let path = format!("{dir}/{name}-{tag}.png");
        save_custom(&mut stage, &mut app, &land, cam, true, 0.0, Some(ov), &path);
        println!("{path}");
    }

    // 10. Thermal heat view over the town & highway (vehicles, buildings, people, black snow).
    {
        let town_xz = [-36_610.0, -25_120.0];
        let mut app = make_app(&land, size, town_xz, 0.4, 13.5);
        app.thermal_preview = true;
        warm_app(&mut app, 24);
        let eye_y = land.height(town_xz[0], town_xz[1]) + 16.0;
        let cam = look_at(v3(town_xz[0] - 18.0, eye_y, town_xz[1] - 24.0), v3(town_xz[0] + 6.0, eye_y - 13.5, town_xz[1] + 10.0), 54.0);
        let ov = app.overlay(size);
        let path = format!("{dir}/{name}-10-heat-town.png");
        save_custom(&mut stage, &mut app, &land, cam, true, 0.0, Some(ov), &path);
        println!("{path}");
    }
}
