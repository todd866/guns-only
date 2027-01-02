//! `guns fire OUT [WIDTHxHEIGHT] [mac|tv] [FILTER]`:
//! Draws the burning shed across its whole life — noticed, alight, roof falling in, hosed,
//! steaming at dusk, coals in the dark, the day after, summer, and a two-floor house —
//! from the road (40 m), from a hose (8 m), from above, from 600 m, and from 2 km, and prints
//! exact triangle, draw-call and covered-pixel counts.
use guns_app::blaze::{Blaze, Site};
use guns_app::wheels::Wheels;
use guns_app::{App, Land};
use guns_core::math::atan2;
use guns_core::{Device, DeviceInput, Quat, V3, v3};
use guns_render::guns_life::fire::{Air, Fire, House, Jet, Spray, Stream, Tuning};
use guns_render::{Camera, Quality, Scene};

struct View {
    label: &'static str,
    kind: ViewKind,
}

enum ViewKind {
    /// Parked car on the road looking at the shed (40 m away).
    Road,
    /// Free camera at `offset` relative to the shed middle, looking at `middle + aim_y * UP`.
    Free { heading: f64, dist: f64, height: f64, aim_y: f64 },
}

fn look_at(eye: V3, target: V3) -> Quat {
    let d = (target - eye).unit();
    let heading = atan2(d.x, d.z);
    let pitch = guns_core::math::asin(d.y.clamp(-0.999, 0.999));
    Quat::from_heading_pitch_bank(heading, pitch, 0.0)
}

fn douse_until(
    blaze: &mut Blaze,
    land: &guns_app::Terrain,
    told: &mut u32,
    nozzles: [V3; 2],
    max_kw: f64,
    max_secs: f64,
    soak_coals: bool,
) {
    let [stand, cannon_at] = nozzles;
    let limit = *told + (max_secs * 120.0) as u32;
    while *told < limit && (blaze.fire.power() > max_kw || (soak_coals && blaze.fire.burning() > 0)) {
        *told += 1;
        let targets: Vec<V3> = blaze
            .fire
            .cells()
            .iter()
            .filter(|c| c.flame > 0.0 || (soak_coals && c.coals > 0.22))
            .map(|c| c.at)
            .collect();
        if !targets.is_empty() {
            let n = targets.len();
            let base = ((*told / 12) as usize) % n;
            for (hand, from, stream, off) in [
                (0u8, stand, Stream::Cannon, 0usize),
                (1u8, cannon_at, Stream::Cannon, n / 3),
                (2u8, blaze.middle() + v3(-12.0, 2.5, 10.0), Stream::Cannon, (2 * n) / 3),
            ] {
                let to = targets[(base + off) % n];
                if let Some(aim) = Jet::aim(from, to, V3::ZERO, blaze.fire.air.wind, stream) {
                    blaze.spray.pour(&Jet::from_nozzle(from, aim, V3::ZERO, stream), hand);
                }
            }
        }
        blaze.step(land);
    }
    // Let hoses clear & water freeze for 5 s so coals, icicles and ice rink settle cleanly.
    let quiet_end = *told + 5 * 120;
    while *told < quiet_end {
        *told += 1;
        blaze.step(land);
    }
}

fn step_blaze(blaze: &mut Blaze, land: &guns_app::Terrain, until_s: f64, told: &mut u32, mode: u8, stand: V3, cannon_at: V3) {
    while f64::from(*told) < until_s * 120.0 {
        *told += 1;
        if mode >= 1 {
            let hot = blaze
                .fire
                .cells()
                .iter()
                .max_by(|a, b| (a.flame + 0.4 * a.coals).total_cmp(&(b.flame + 0.4 * b.coals)))
                .map(|c| c.at);
            if let Some(aim) = hot.and_then(|to| Jet::aim(stand, to, V3::ZERO, blaze.fire.air.wind, Stream::Hose)) {
                blaze.spray.pour(&Jet::from_nozzle(stand, aim, V3::ZERO, Stream::Hose), 0);
            }
        }
        if mode >= 2 {
            // Second hand: thicker roof cannon hitting upper wall/roof & sweeping yard runoff for a visible ice rink!
            let sweep = if (*told / 120).is_multiple_of(4) {
                blaze.middle() + v3(7.5, 0.1, -4.5)
            } else {
                blaze.middle() + v3(1.5, 2.8, 2.0)
            };
            if let Some(aim) = Jet::aim(cannon_at, sweep, V3::ZERO, blaze.fire.air.wind, Stream::Cannon) {
                blaze.spray.pour(&Jet::from_nozzle(cannon_at, aim, V3::ZERO, Stream::Cannon), 1);
            }
        }
        if mode >= 3 {
            // Knock flames all the way down (with hose + roof cannon targeting hottest flames) for coals-in-the-dark & day-after!
            let burning: Vec<V3> = blaze
                .fire
                .cells()
                .iter()
                .filter(|c| c.flame > 0.02 || (mode >= 4 && c.coals > 0.15))
                .map(|c| c.at)
                .collect();
            if !burning.is_empty() {
                let idx = ((*told / 16) as usize) % burning.len();
                let to = burning[idx];
                if let Some(aim) = Jet::aim(cannon_at, to, V3::ZERO, blaze.fire.air.wind, Stream::Cannon) {
                    blaze.spray.pour(&Jet::from_nozzle(cannon_at, aim, V3::ZERO, Stream::Cannon), 1);
                }
                let to2 = burning[(idx + burning.len() / 2) % burning.len()];
                if let Some(aim) = Jet::aim(stand, to2, V3::ZERO, blaze.fire.air.wind, Stream::Cannon) {
                    blaze.spray.pour(&Jet::from_nozzle(stand, aim, V3::ZERO, Stream::Cannon), 2);
                }
            }
        }
        blaze.step(land);
    }
}

#[allow(clippy::too_many_arguments)]
fn capture(
    stage: &mut crate::offscreen::Stage,
    land: &guns_app::Terrain,
    size: (u32, u32),
    blaze: &Blaze,
    day: f64,
    hour: f64,
    view: &View,
    path: &str,
    measure_pixels: bool,
) {
    let middle = blaze.middle();
    let cfg = crate::player::known("begun yes\nover alaska-drive\nview chase\n");
    let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
    app.set_shape(size);
    let mut w = Wheels::free_drive(land, None);
    (w.sky.day, w.sky.hour, w.sky.phase) = (day, hour, 0.15);
    let road_from = middle + V3::from_heading(0.60, 0.0) * 40.0;
    w.stand([road_from.x, road_from.z], atan2(middle.x - road_from.x, middle.z - road_from.z), land);
    app.drive(w);
    app.blaze = Some(Box::new(blaze.clone()));
    let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    for f in 0..=24 {
        app.advance(f as f64 / 60.0, &idle);
    }

    let pic = match view.kind {
        ViewKind::Road => stage.picture_of(&mut app),
        ViewKind::Free { heading, dist, height, aim_y } => {
            stage.cut(&mut app);
            let h_off = V3::from_heading(heading, 0.0) * dist;
            let gx = middle.x + h_off.x;
            let gz = middle.z + h_off.z;
            let eye = v3(gx, land.height(gx, gz) + height, gz);
            let target = middle + V3::UP * aim_y;
            let cam = Camera { eye, att: look_at(eye, target), fov_y: 0.92, near: 0.15 };
            stage.show_life(&mut app);
            // Re-run show_fire from the exact free camera eye so eye-relative coords and LOD match.
            stage.life().show_fire(&blaze.fire, &blaze.spray, cam.eye, |e, n| land.height(e, n));
            let base = app.scene();
            let scene = Scene { camera: cam, ..base };
            stage.picture(&scene)
        }
    };
    let stats = stage.life().fire_stats();
    pic.save(path);

    if measure_pixels {
        // Render identical camera without fire to count exact covered pixels and verify zero idle cost.
        app.blaze = None;
        let bare = match view.kind {
            ViewKind::Road => stage.picture_of(&mut app),
            ViewKind::Free { heading, dist, height, aim_y } => {
                stage.cut(&mut app);
                let h_off = V3::from_heading(heading, 0.0) * dist;
                let gx = middle.x + h_off.x;
                let gz = middle.z + h_off.z;
                let eye = v3(gx, land.height(gx, gz) + height, gz);
                let cam = Camera { eye, att: look_at(eye, middle + V3::UP * aim_y), fov_y: 0.92, near: 0.15 };
                stage.show_life(&mut app);
                let base = app.scene();
                let scene = Scene { camera: cam, ..base };
                stage.picture(&scene)
            }
        };
        let idle_stats = stage.life().fire_stats();
        assert_eq!(idle_stats.calls, 0, "no fire must have zero draw calls");
        assert_eq!(idle_stats.total_tris(), 0, "no fire must have zero triangles");
        let changed = pic
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(bare.rgba.as_chunks::<4>().0.iter())
            .filter(|(a, b)| {
                a[0].abs_diff(b[0]) > 3 || a[1].abs_diff(b[1]) > 3 || a[2].abs_diff(b[2]) > 3
            })
            .count();
        let total = (size.0 as usize) * (size.1 as usize);
        println!(
            "{path} lost {:.0}% power {:.0} kW | tris={} (house={} flame={} smoke={} water={} ice={}) calls={} flames={} puffs={} sparks={} drops={} lights={} | covered={changed}/{total} ({:.1}%)",
            100.0 * blaze.fire.lost(),
            blaze.fire.power(),
            stats.total_tris(),
            stats.house_tris,
            stats.flame_tris,
            stats.smoke_tris,
            stats.water_tris,
            stats.ice_tris,
            stats.calls,
            stats.flames,
            stats.smoke_puffs,
            stats.sparks,
            stats.water_drops,
            stats.lights,
            100.0 * changed as f64 / total as f64,
        );
    } else {
        println!(
            "{path} lost {:.0}% power {:.0} kW | tris={} (house={} flame={} smoke={} water={} ice={}) calls={}",
            100.0 * blaze.fire.lost(),
            blaze.fire.power(),
            stats.total_tris(),
            stats.house_tris,
            stats.flame_tris,
            stats.smoke_tris,
            stats.water_tris,
            stats.ice_tris,
            stats.calls,
        );
    }
}

fn diff_pixels(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0.iter())
        .filter(|(p, q)| p[0].abs_diff(q[0]) > 3 || p[1].abs_diff(q[1]) > 3 || p[2].abs_diff(q[2]) > 3)
        .count()
}

/// Measure draws, corners, flame steps, and exact pixel share covered by flames and smoke
/// near (8 m, 40 m road) and far (600 m, 2 km) for every quality tier (`PHONE`, `TV`, `MAC`, `ULTRA`).
/// Counted in software rendering — NOT measured on a graphics card.
fn speed(args: &[String]) {
    let size = args
        .first()
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let tiers: [(&str, Quality); 4] = [
        ("phone", Quality::PHONE),
        ("tv", Quality::TV),
        ("mac", Quality::MAC),
        ("ultra", Quality::ULTRA),
    ];
    let views = [
        ("near-8m", View { label: "8m", kind: ViewKind::Free { heading: 1.95, dist: 11.5, height: 1.85, aim_y: 2.3 } }),
        ("road-40m", View { label: "road", kind: ViewKind::Road }),
        ("far-600m", View { label: "600m", kind: ViewKind::Free { heading: 0.72, dist: 600.0, height: 22.0, aim_y: 18.0 } }),
        ("far-2km", View { label: "2km", kind: ViewKind::Free { heading: 0.72, dist: 1950.0, height: 48.0, aim_y: 40.0 } }),
    ];

    println!("Fire speed counts at {}x{} (software render — NOT measured on a graphics card):", size.0, size.1);
    println!("| Tier | View | Calls | Tris | Corners | Steps | Flames % | Smoke % | Flames+Smoke % |");
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|");

    for (tier_name, tier) in tiers {
        let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
        let land = stage.load_all(&files).expect("the Alaska map");
        let air_winter = Air { wind: v3(3.2, 0.0, 1.4), cold: -7.0, drought: 0.3 };
        let mut blaze = Blaze::begin(Site::Shed, 7, &land, air_winter, Tuning::default());
        let middle = blaze.middle();
        let stand = middle + v3(0.0, 1.45, 0.0) + V3::from_heading(2.35, 0.0) * 14.0;
        let cannon_at = middle + v3(0.0, 3.0, 0.0) + V3::from_heading(1.25, 0.0) * 18.0;
        let mut told = 0u32;
        step_blaze(&mut blaze, &land, 108.0, &mut told, 2, stand, cannon_at);

        let cfg = crate::player::known("begun yes\nover alaska-drive\nview chase\n");
        let mut app = App::new(Box::new(land.clone()), cfg.as_bytes(), false);
        app.set_shape(size);
        let mut w = Wheels::free_drive(&land, None);
        (w.sky.day, w.sky.hour, w.sky.phase) = (60.0, 13.5, 0.15);
        let road_from = middle + V3::from_heading(0.60, 0.0) * 40.0;
        w.stand([road_from.x, road_from.z], atan2(middle.x - road_from.x, middle.z - road_from.z), &land);
        app.drive(w);
        app.blaze = Some(Box::new(blaze.clone()));
        let idle = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        for f in 0..=24 {
            app.advance(f as f64 / 60.0, &idle);
        }

        let total = (size.0 as usize) * (size.1 as usize);
        let draw_one = |stage: &mut crate::offscreen::Stage, app: &mut App, v: &View, flames: bool, smoke: bool| {
            stage.life().set_fire_layers(flames, smoke);
            match v.kind {
                ViewKind::Road => stage.picture_of(app),
                ViewKind::Free { heading, dist, height, aim_y } => {
                    stage.cut(app);
                    let h_off = V3::from_heading(heading, 0.0) * dist;
                    let gx = middle.x + h_off.x;
                    let gz = middle.z + h_off.z;
                    let eye = v3(gx, land.height(gx, gz) + height, gz);
                    let cam = Camera { eye, att: look_at(eye, middle + V3::UP * aim_y), fov_y: 0.92, near: 0.15 };
                    stage.show_life(app);
                    stage.life().show_fire(&blaze.fire, &blaze.spray, cam.eye, |e, n| land.height(e, n));
                    let base = app.scene();
                    stage.picture(&Scene { camera: cam, ..base })
                }
            }
        };

        for (vlabel, view) in &views {
            let full = draw_one(&mut stage, &mut app, view, true, true);
            let stats = stage.life().fire_stats();
            if tier_name == "tv" {
                assert!(stats.flame_steps <= 24, "TV flame steps {} exceeds 24", stats.flame_steps);
            }
            let no_flames = draw_one(&mut stage, &mut app, view, false, true);
            let no_smoke = draw_one(&mut stage, &mut app, view, true, false);
            let no_both = draw_one(&mut stage, &mut app, view, false, false);
            stage.life().set_fire_layers(true, true);

            let flames_pct = 100.0 * diff_pixels(&full.rgba, &no_flames.rgba) as f64 / total as f64;
            let smoke_pct = 100.0 * diff_pixels(&full.rgba, &no_smoke.rgba) as f64 / total as f64;
            let both_pct = 100.0 * diff_pixels(&full.rgba, &no_both.rgba) as f64 / total as f64;
            println!(
                "| `{tier_name}` | {vlabel} | {} | {} | {} | {} | {:.1}% | {:.1}% | {:.1}% |",
                stats.calls,
                stats.total_tris(),
                stats.total_corners(),
                stats.flame_steps,
                flames_pct,
                smoke_pct,
                both_pct,
            );
        }
    }
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|s| s == "speed") {
        speed(&args[1..]);
        return;
    }
    let dir = args.first().expect("guns fire OUT [WIDTHxHEIGHT] [mac|tv] [FILTER] | guns fire speed [WIDTHxHEIGHT]");
    std::fs::create_dir_all(dir).expect("a folder for the pictures");
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let (name, tier) = if args.get(2).is_some_and(|t| t == "tv") { ("tv", Quality::TV) } else { ("mac", Quality::MAC) };
    let filter = args.get(3).map(String::as_str);

    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let files = guns_app::Assets::read_for(&assets, b"over alaska-drive").expect("the game's files");
    let mut stage = crate::offscreen::Stage::open(size, Quality { scale: 1.0, ..tier });
    let land = stage.load_all(&files).expect("the Alaska map");

    let road_view = View { label: "road", kind: ViewKind::Road };
    let close_8m = View { label: "8m", kind: ViewKind::Free { heading: 1.95, dist: 11.5, height: 1.85, aim_y: 2.3 } };
    let above_view = View { label: "above", kind: ViewKind::Free { heading: 1.35, dist: 9.0, height: 10.5, aim_y: 2.2 } };
    let far_600 = View { label: "600m", kind: ViewKind::Free { heading: 0.72, dist: 600.0, height: 22.0, aim_y: 18.0 } };
    let far_2km = View { label: "2km", kind: ViewKind::Free { heading: 0.72, dist: 1950.0, height: 48.0, aim_y: 40.0 } };

    let air_winter = Air { wind: v3(3.2, 0.0, 1.4), cold: -7.0, drought: 0.3 };
    let mut blaze = Blaze::begin(Site::Shed, 7, &land, air_winter, Tuning::default());
    let middle = blaze.middle();
    let stand = middle + v3(0.0, 1.45, 0.0) + V3::from_heading(2.35, 0.0) * 14.0;
    let cannon_at = middle + v3(0.0, 3.0, 0.0) + V3::from_heading(1.25, 0.0) * 18.0;

    struct Moment<'a> {
        label: &'a str,
        until: f64,
        mode: u8,
        day: f64,
        hour: f64,
        views: &'a [&'a View],
    }

    // Sequence A: fighting the fire (noticed -> alight -> hosed -> steaming at dusk -> coals at night -> day after).
    let mut told = 0u32;
    let active_moments = [
        Moment { label: "1-noticed", until: 2.0, mode: 0, day: 60.0, hour: 13.5, views: &[&road_view, &close_8m] },
        Moment {
            label: "2-alight",
            until: 85.0,
            mode: 0,
            day: 60.0,
            hour: 13.5,
            views: &[&road_view, &close_8m, &above_view, &far_600, &far_2km],
        },
        Moment { label: "3-hosed", until: 108.0, mode: 2, day: 60.0, hour: 13.5, views: &[&road_view, &close_8m] },
        Moment { label: "4-steaming-dusk", until: 136.0, mode: 2, day: 60.0, hour: 19.35, views: &[&road_view, &close_8m] },
    ];

    for m in active_moments {
        step_blaze(&mut blaze, &land, m.until, &mut told, m.mode, stand, cannon_at);
        for v in m.views {
            let tag = format!("{}-{}", m.label, v.label);
            if filter.is_some_and(|f| !tag.contains(f)) { continue; }
            let path = format!("{dir}/{name}-{tag}.png");
            let measure = m.label == "3-hosed" && (v.label == "road" || v.label == "8m");
            capture(&mut stage, &land, size, &blaze, m.day, m.hour, v, &path, measure);
        }
    }

    // Knock flames down to low glowing coals in the dark (`5-coals-night`), then completely out (`6-day-after`).
    douse_until(&mut blaze, &land, &mut told, [stand, cannon_at], 250.0, 140.0, false);
    for v in [&road_view, &close_8m] {
        let tag = format!("5-coals-night-{}", v.label);
        if filter.is_some_and(|f| !tag.contains(f)) { continue; }
        let path = format!("{dir}/{name}-{tag}.png");
        capture(&mut stage, &land, size, &blaze, 60.0, 1.0, v, &path, false);
    }

    douse_until(&mut blaze, &land, &mut told, [stand, cannon_at], 0.0, 120.0, true);
    for v in [&road_view, &close_8m, &above_view] {
        let tag = format!("6-day-after-{}", v.label);
        if filter.is_some_and(|f| !tag.contains(f)) { continue; }
        let path = format!("{dir}/{name}-{tag}.png");
        capture(&mut stage, &land, size, &blaze, 60.0, 13.5, v, &path, false);
    }

    // Sequence B: roof falling in (unhosed shed burnt past 260 s -> fallen roof, black posts, chimney still standing!).
    let mut ruined = Blaze::begin(Site::Shed, 7, &land, air_winter, Tuning::default());
    let mut r_told = 0u32;
    step_blaze(&mut ruined, &land, 275.0, &mut r_told, 0, stand, cannon_at);
    for v in [&road_view, &close_8m, &above_view] {
        let tag = format!("7-collapse-{}", v.label);
        if filter.is_some_and(|f| !tag.contains(f)) { continue; }
        let path = format!("{dir}/{name}-{tag}.png");
        capture(&mut stage, &land, size, &ruined, 60.0, 13.5, v, &path, false);
    }

    // Sequence C: summer daylight (no snow on roof or ground, green spruce & grass).
    let air_summer = Air { wind: v3(3.5, 0.0, 1.2), cold: 16.0, drought: 0.7 };
    let mut summer = Blaze::begin(Site::Shed, 7, &land, air_summer, Tuning::default());
    let mut s_told = 0u32;
    step_blaze(&mut summer, &land, 85.0, &mut s_told, 0, stand, cannon_at);
    for v in [&road_view, &close_8m] {
        let tag = format!("8-summer-{}", v.label);
        if filter.is_some_and(|f| !tag.contains(f)) { continue; }
        let path = format!("{dir}/{name}-{tag}.png");
        capture(&mut stage, &land, size, &summer, 185.0, 14.0, v, &path, false);
    }

    // Sequence D: two-floor house using the exact same rendering code.
    if filter.is_none_or(|f| "9-house2-8m".contains(f)) {
        let mut h2_fire = Fire::new(11, air_winter, Tuning::default());
        let h2 = House { at: middle, heading: -0.173, length: 12.0, width: 9.0, height: 8.6 }.stand(|e, n| land.height(e, n));
        h2_fire.house(h2);
        h2_fire.ignite(h2.place(5.0, 0.0, 1.0), 1.6);
        let mut h2_blaze = Blaze { site: Site::Shed, fire: h2_fire, spray: Spray::new(11), drones: None, peak: 0.0 };
        let mut h2_told = 0u32;
        step_blaze(&mut h2_blaze, &land, 95.0, &mut h2_told, 0, stand, cannon_at);
        let h2_view = View { label: "8m", kind: ViewKind::Free { heading: 1.85, dist: 16.5, height: 2.2, aim_y: 3.6 } };
        let path = format!("{dir}/{name}-9-house2-8m.png");
        capture(&mut stage, &land, size, &h2_blaze, 60.0, 13.5, &h2_view, &path, false);
    }
}
