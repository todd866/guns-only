//! `guns shade MODEL.glb ... [--rays N] [--grow PERCENT] [--check]`: precompute sky occlusion and one-bounce
//! interior shade into glTF models, subdividing large flat faces where shade varies by more than
//! 0.12 (up to +15% triangles).

use std::path::{Path, PathBuf};
use std::time::Instant;

use guns_render::models::shade::{DEFAULT_RAYS, MAX_TRI_GROWTH, shade_glb_within, verify_glb_shade};
use guns_render::models::textures::Picture;

fn find_color_texture(glb_path: &Path) -> Option<PathBuf> {
    let dir = glb_path.parent()?;
    let stem = glb_path.file_stem()?.to_str()?;
    let mut candidates = vec![format!("{stem}_color.webp"), format!("{stem}_color.png")];
    if let Some(prefix) = stem.strip_suffix("_cockpit") {
        candidates.push(format!("{prefix}_color.webp"));
        candidates.push(format!("{prefix}_color.png"));
    }
    for name in candidates {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn run(args: &[String]) {
    if args.first().is_some_and(|a| a == "views") {
        return views(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "whole") {
        // `guns shade whole IN.glb OUT.glb [PART ...]`: a cockpit with everything the game adds to it when it is read, for the
        // workshop, without the parts named.
        let [from, to] = [1, 2].map(|i| args.get(i).expect("guns shade whole IN.glb OUT.glb"));
        let bytes = guns_render::models::whole::write(&std::fs::read(from).expect("a model"), &args[3..]).expect("a model that can be written");
        println!("{to}: {} bytes", bytes.len());
        return std::fs::write(to, bytes).expect("a place to write to");
    }
    if args.first().is_some_and(|a| a == "bench") {
        return bench();
    }
    if args.first().is_some_and(|a| a == "living") {
        return bake_living(args.get(1).map(String::as_str));
    }
    let mut rays = DEFAULT_RAYS;
    let mut check_only = false;
    let mut growth = MAX_TRI_GROWTH;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--rays" => {
                i += 1;
                rays = args.get(i).and_then(|s| s.parse().ok()).expect("--rays expects a count");
            }
            "--check" => check_only = true,
            "--grow" => {
                i += 1;
                growth = args.get(i).and_then(|s| s.parse::<f64>().ok()).expect("--grow expects a per cent") / 100.0;
            }
            other => files.push(PathBuf::from(other)),
        }
        i += 1;
    }
    if files.is_empty() {
        eprintln!("usage: guns shade MODEL.glb [MODEL2.glb ...] [--rays N] [--check]");
        std::process::exit(2);
    }

    for path in files {
        let bytes = std::fs::read(&path).unwrap_or_else(|e| {
            eprintln!("{}: {e}", path.display());
            std::process::exit(1);
        });
        if check_only {
            let report = verify_glb_shade(&bytes).unwrap_or_else(|e| {
                eprintln!("{}: {e}", path.display());
                std::process::exit(1);
            });
            let ok = report.has_shade && report.max_shade > 0 && report.stored_fingerprint.as_deref() == Some(report.computed_fingerprint.as_str());
            println!(
                "{} {} has_shade={} max={} fp={:?} expected={}",
                if ok { "ok" } else { "FAIL" },
                path.display(),
                report.has_shade,
                report.max_shade,
                report.stored_fingerprint,
                report.computed_fingerprint
            );
            if !ok {
                std::process::exit(1);
            }
            continue;
        }
        let color = find_color_texture(&path).and_then(|p| {
            let raw = std::fs::read(&p).ok()?;
            Picture::read(&raw).ok()
        });
        let t0 = Instant::now();
        let (out, stats) = shade_glb_within(&bytes, color.as_ref(), rays, growth).unwrap_or_else(|e| {
            eprintln!("{}: {e}", path.display());
            std::process::exit(1);
        });
        std::fs::write(&path, &out).unwrap_or_else(|e| {
            eprintln!("{}: write failed: {e}", path.display());
            std::process::exit(1);
        });
        let pct = if stats.tris_before > 0 {
            100.0 * (stats.tris_after as f64 - stats.tris_before as f64) / stats.tris_before as f64
        } else {
            0.0
        };
        println!(
            "{}: {} -> {} B | verts {} -> {} | tris {} -> {} ({:+.1}%) | shade mean={:.2} max={} | fp={} | {:.2} s",
            path.display(),
            stats.bytes_before,
            stats.bytes_after,
            stats.verts_before,
            stats.verts_after,
            stats.tris_before,
            stats.tris_after,
            pct,
            stats.mean_shade,
            stats.max_shade,
            stats.fingerprint,
            t0.elapsed().as_secs_f64()
        );
    }
}

/// `guns shade living [OUT]`: precompute full 256-ray shade for all procedural vehicles, boats
/// and people into `living_shade.bin` so runtime startup stays under 0.5 ms per shape.
fn bake_living(out_arg: Option<&str>) {
    use guns_render::models::living::bake_all_living_shade;

    let path = PathBuf::from(out_arg.unwrap_or("crates/guns-models/src/living/living_shade.bin"));
    let t0 = Instant::now();
    let (bytes, stats) = bake_all_living_shade();
    std::fs::write(&path, &bytes).unwrap_or_else(|e| {
        eprintln!("{}: write failed: {e}", path.display());
        std::process::exit(1);
    });
    for s in &stats {
        let kind = if s.is_far { "far" } else if s.detail > 0 { "mac" } else { "tv " };
        let pct = if s.tris_before > 0 {
            100.0 * (s.tris_after as f64 - s.tris_before as f64) / s.tris_before as f64
        } else {
            0.0
        };
        println!(
            "{:<18} {kind} | tris {:>4} -> {:>4} ({:+5.1}%) | verts {:>4} | min_open {:>3}",
            format!("{:?}", s.shape),
            s.tris_before,
            s.tris_after,
            pct,
            s.verts_after,
            s.min_open,
        );
    }
    println!("wrote {} ({} bytes, {} entries) in {:.2} s", path.display(), bytes.len(), stats.len(), t0.elapsed().as_secs_f64());
}

/// `guns shade bench`: time every procedural shape's build (TV and Mac detail) single-threaded
/// and report triangle counts and shade range.
fn bench() {
    use guns_life::Shape;
    use guns_render::models::living::model_at;

    let mut total_tv = 0.0_f64;
    let mut total_mac = 0.0_f64;
    let mut slow = Vec::new();
    println!("{:<18} {:>7} {:>7} {:>8} {:>7} {:>8} {:>9}", "shape", "tv_tri", "far_tri", "tv_ms", "mac_tri", "mac_ms", "min_open");
    for shape in Shape::ALL {
        let t0 = Instant::now();
        let tv = model_at(shape, 0);
        let tv_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        let mac = model_at(shape, 1);
        let mac_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let min_open = mac.near.corners.iter().map(|c| c.color[3]).min().unwrap_or(255);
        total_tv += tv_ms;
        total_mac += mac_ms;
        if min_open < 255 || tv_ms > 1.0 || mac_ms > 1.0 {
            println!(
                "{:<18} {:>7} {:>7} {:>8.2} {:>7} {:>8.2} {:>9}",
                format!("{shape:?}"),
                tv.near.indices.len() / 3,
                tv.far.indices.len() / 3,
                tv_ms,
                mac.near.indices.len() / 3,
                mac_ms,
                min_open,
            );
        }
        if tv_ms > 5.0 || mac_ms > 5.0 {
            slow.push((shape, tv_ms, mac_ms));
        }
    }
    println!("total: tv={total_tv:.2} ms  mac={total_mac:.2} ms");
    if !slow.is_empty() {
        println!("over 5 ms:");
        for (shape, tv_ms, mac_ms) in slow {
            println!("  {shape:?}: tv={tv_ms:.2} ms  mac={mac_ms:.2} ms");
        }
    }
}

/// `guns shade views OUT [WIDTHxHEIGHT] [FILTER]`: draw matched seat views across gaze directions
/// and lighting (sun front, sun behind, overcast, dusk, night) for every cockpit and cabin.
fn views(args: &[String]) {
    use crate::offscreen::Stage;
    use guns_app::wheels::{Wheels, Which};
    use guns_app::{App, Assets, Craft, CraftAssets, Go};
    use guns_core::frame::{Dials, Rotors, Surfaces};
    use guns_core::units::{KT, deg};
    use guns_core::{Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
    use guns_render::jets::CockpitFiles;
    use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

    let dir = args.first().expect("an output directory");
    std::fs::create_dir_all(dir).expect("create output directory");
    let size = args.get(1).map_or((960, 540), |s| crate::size(Some(s)));
    let filter = args.get(2).map_or("all", String::as_str);
    let want = |name: &str| filter == "all" || filter.split(',').any(|f| name.contains(f));

    let assets_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let models_dir = assets_dir.join("models");

    let clear = Weather::default();
    let overcast = Weather { blanket: Some([1200.0, 2600.0]), cumulus: 0.0, cirrus: 0.0, ..Weather::default() };

    let lights: [(&str, Light, Weather); 5] = [
        ("sun-front", Light { sun: V3::from_heading(deg(15.0), deg(28.0)) }, clear),
        ("sun-behind", Light { sun: V3::from_heading(deg(165.0), deg(28.0)) }, clear),
        ("overcast", Light { sun: V3::from_heading(deg(40.0), deg(30.0)) }, overcast),
        ("dusk", Light { sun: V3::from_heading(deg(-55.0), deg(3.5)) }, clear),
        ("night", Light { sun: V3::from_heading(deg(-55.0), deg(-9.0)) }, clear),
    ];

    // 1. Cockpits (and one open-air exterior check).
    if ["cockpits", "fighter", "gunship", "heron", "swift", "cub", "outside"].iter().any(|k| want(k)) {
        let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::MAC });
        let _ = crate::jets::load_ours(&mut stage, &models_dir, None);
        stage.show_own_displays();
        crate::helo::load(&mut stage, &models_dir);
        crate::trainer::load(&mut stage, &models_dir);
        let gun_read = |file: &str| crate::jets::read(&models_dir, None, "gunship", file);
        let _ = crate::jets::load_aircraft(&mut stage, JetKind::Gunship, "gunship", gun_read, &[(Livery::Army, "gunship_color.webp".into())]);
        let _ = stage.load_cockpit_of(JetKind::Gunship, &CockpitFiles {
            model: &gun_read("gunship_cockpit.glb").unwrap(),
            color: &gun_read("gunship_color.webp").unwrap(),
            detail: &gun_read("gunship_detail.webp").unwrap(),
        });
        let cub_craft = CraftAssets::read(Craft::Cub, &assets_dir).and_then(CraftAssets::prepared).unwrap();
        let _ = stage.fit_out(&cub_craft);

        let middle = v3(0.0, 1200.0, 0.0);
        let level = Quat::from_heading_pitch_bank(0.0, deg(2.0), deg(-2.0));

        let crafts: [(&str, JetFrame, f64); 5] = [
            ("fighter", JetFrame {
                id: JetId(1), kind: JetKind::F22, livery: Livery::School, pos: middle, att: level,
                vel: level.forward() * 170.0, cas: 300.0 * KT, tas: 170.0, agl: 900.0, power: 0.7, throttle: 0.7, running: 1.0,
                dials: Dials { fuel: 6200.0, gauge: 0.60, ..Default::default() }, ..Default::default()
            }, 64.0),
            ("gunship", JetFrame {
                id: JetId(1), kind: JetKind::Gunship, livery: Livery::Army, pos: middle, att: level,
                vel: level.forward() * 50.0, cas: 50.0, agl: 900.0, power: 0.67, throttle: 0.5,
                surfaces: Surfaces { gear: 1.0, rotors: crate::helo::turning(0.35), ..Default::default() }, ..Default::default()
            }, 64.0),
            ("heron", JetFrame {
                id: JetId(1), kind: JetKind::Heron, livery: Livery::Army, pos: middle, att: level,
                vel: level.forward() * 42.0, cas: 42.0, agl: 900.0, power: 0.71, throttle: 0.5,
                surfaces: Surfaces { gear: 1.0, rotors: crate::helo::turning(0.4), ..Default::default() }, ..Default::default()
            }, 64.0),
            ("swift", JetFrame {
                id: JetId(1), kind: JetKind::Swift, livery: Livery::School, pos: middle, att: level,
                vel: level.forward() * 170.0, cas: 300.0 * KT, tas: 170.0, agl: 900.0, power: 0.7, throttle: 0.7,
                dials: Dials { gauge: 0.24, rpm: [0.88, 0.88], fuel: 2600.0, levers: [0.78; 2], stick: [0.0, 0.05], ..Default::default() }, ..Default::default()
            }, 66.0),
            ("cub", JetFrame {
                id: JetId(1), kind: JetKind::Cub, livery: Livery::School, pos: middle, att: level,
                vel: level.forward() * 27.0, cas: 27.0, tas: 27.0, agl: 900.0,
                surfaces: Surfaces { flaperon: [0.2; 2], rotors: Rotors { spin: [220.0, 0.0], turn: [0.7, 0.0], ..Default::default() }, ..Default::default() },
                dials: Dials { rpm: [0.78, 0.0], levers: [0.6, 0.0], flaps: 0.2, stick: [0.05, 0.1], ..Default::default() }, ..Default::default()
            }, 66.0),
        ];

        for (tag, player, fov) in crafts {
            if !want(tag) && !want("cockpits") {
                continue;
            }
            let frame = Frame { player, ..Default::default() };
            let eye_local = stage.eye(player.kind).unwrap();
            let eye = middle + level.rotate(eye_local);
            let gazes: [(&str, f64, f64); 4] = [
                ("front", 0.0, -10.0),
                ("down", 0.0, -38.0),
                ("left", -62.0, -18.0),
                ("right", 62.0, -18.0),
            ];
            for (gname, yaw, pitch) in gazes {
                stage.clouds(&clear);
                let camera = Camera { eye, att: level * Quat::from_heading_pitch_bank(deg(yaw), deg(pitch), 0.0), fov_y: deg(fov), near: 0.05 };
                let scene = Scene { camera, seat: Seat::Cockpit, light: lights[0].1, weather: clear, time: 2.0, exposure: 1.0, frame: &frame };
                let out = format!("{dir}/{tag}-{gname}.png");
                stage.picture(&scene).save(&out);
                println!("{out}");
            }
            for (lname, light, weather) in &lights[1..] {
                stage.clouds(weather);
                let camera = Camera { eye, att: level * Quat::from_heading_pitch_bank(0.0, deg(-16.0), 0.0), fov_y: deg(fov), near: 0.05 };
                let scene = Scene { camera, seat: Seat::Cockpit, light: *light, weather: *weather, time: 2.0, exposure: 1.0, frame: &frame };
                let out = format!("{dir}/{tag}-{lname}.png");
                stage.picture(&scene).save(&out);
                println!("{out}");
            }
            // Turned away and in a steep bank, by day and by night: light that goes by the wrong axes shows here and nowhere else.
            for (name, light) in [("banked", lights[1].1), ("banked-night", lights[4].1)] {
                stage.clouds(&clear);
                let att = Quat::from_heading_pitch_bank(deg(130.0), deg(6.0), deg(58.0));
                let mut turned = frame.clone();
                turned.player.att = att;
                turned.player.vel = att.forward() * frame.player.vel.length();
                let camera = Camera { eye: middle + att.rotate(eye_local), att: att * Quat::from_heading_pitch_bank(0.0, deg(-16.0), 0.0), fov_y: deg(fov), near: 0.05 };
                let scene = Scene { camera, seat: Seat::Cockpit, light, weather: clear, time: 2.0, exposure: 1.0, frame: &turned };
                let out = format!("{dir}/{tag}-{name}.png");
                stage.picture(&scene).save(&out);
                println!("{out}");
            }
        }

        // Exterior open-air jet check (must not darken).
        if want("outside") || want("cockpits") {
            let player = JetFrame {
                id: JetId(1), kind: JetKind::F22, livery: Livery::School, pos: middle, att: level,
                vel: level.forward() * 170.0, cas: 300.0 * KT, tas: 170.0, agl: 900.0, ..Default::default()
            };
            let frame = Frame { player, ..Default::default() };
            let from = v3(-10.0, 3.0, 14.0);
            let camera = Camera { eye: middle + from, att: Quat::look(-from, V3::UP), fov_y: deg(42.0), near: 0.1 };
            stage.clouds(&clear);
            let scene = Scene { camera, seat: Seat::Outside, light: lights[0].1, weather: clear, time: 2.0, exposure: 1.0, frame: &frame };
            let out = format!("{dir}/outside-fighter.png");
            stage.picture(&scene).save(&out);
            println!("{out}");
        }
    }

    // 2. Driven vehicles & people on the ground in Alaska.
    if ["vehicles", "kodiak", "rally", "tourer", "coupe", "plough", "kart", "sled", "people"].iter().any(|k| want(k)) {
        let mut stage = Stage::open(size, Quality { scale: 1.0, ..Quality::MAC });
        let saved = crate::player::known("begun yes\nover alaska-drive\nview cockpit\n");
        let files = Assets::read_for(&assets_dir, saved.as_bytes()).expect("assets");
        let ground = stage.load_all(&files).expect("land");
        let mut app = App::new(Box::new(ground.clone()), saved.as_bytes(), false);
        app.set_shape(size);
        let none = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
        app.advance(0.0, &none);
        app.fly_to(Go::Drive, &none);
        app.bring_to_life(stage.land());

        let vehicles: [(&str, Which, bool); 7] = [
            ("kodiak", Which::Truck, true),
            ("rally", Which::Rally, true),
            ("tourer", Which::Tourer, false),
            ("coupe", Which::Coupe, false),
            ("plough", Which::Plough, false),
            ("kart", Which::Kart, false),
            ("sled", Which::Snowmobile, false),
        ];

        for (tag, which, full_lighting) in vehicles {
            if !want(tag) && !want("vehicles") {
                continue;
            }
            let mut w = Wheels::new(which, &ground);
            w.inside = true;
            app.drive(w);
            stage.show_life(&mut app);
            let base = app.scene();
            let base_att = base.camera.att;

            let gazes: &[(&str, f64, f64)] = if full_lighting {
                &[("front", 0.0, -4.0), ("down", 0.0, -34.0), ("left", -55.0, -14.0), ("right", 55.0, -14.0)]
            } else {
                &[("front", 0.0, -4.0), ("down", 0.0, -30.0)]
            };
            for &(gname, yaw, pitch) in gazes {
                stage.clouds(&clear);
                let mut scene = app.scene();
                scene.camera.att = base_att * Quat::from_heading_pitch_bank(deg(yaw), deg(pitch), 0.0);
                scene.light = lights[0].1;
                scene.weather = clear;
                let out = format!("{dir}/{tag}-{gname}.png");
                stage.picture(&scene).save(&out);
                println!("{out}");
            }
            if full_lighting {
                for (lname, light, weather) in &lights[1..] {
                    stage.clouds(weather);
                    let mut scene = app.scene();
                    scene.camera.att = base_att * Quat::from_heading_pitch_bank(deg(10.0), deg(-14.0), 0.0);
                    scene.light = *light;
                    scene.weather = *weather;
                    let out = format!("{dir}/{tag}-{lname}.png");
                    stage.picture(&scene).save(&out);
                    println!("{out}");
                }
            }
        }

        // Explorer standing in the open (under collar, under arm, open sunlight check).
        if want("people") || want("vehicles") {
            let mut w = Wheels::explore(&ground);
            w.inside = false;
            app.drive(w);
            stage.show_life(&mut app);
            let base = app.scene();
            let person_pos = app.driving().and_then(|d| d.person()).map_or(base.camera.eye, |p| p.pos);
            let eye = person_pos + v3(-0.75, 1.32, 1.35);
            let target = person_pos + v3(0.0, 1.24, 0.0);
            stage.clouds(&clear);
            let mut scene = app.scene();
            scene.camera = Camera { eye, att: Quat::look(target - eye, V3::UP), fov_y: deg(42.0), near: 0.05 };
            scene.light = lights[0].1;
            scene.weather = clear;
            let out = format!("{dir}/explorer-close.png");
            stage.picture(&scene).save(&out);
            println!("{out}");
        }
    }
}

