//! `guns trees OUT WxH mac|tv [all|distances|lighting|motion|counts]`:
//! Inspect trees across species, distances, lighting, seasons, and motion, with triangle/call budgets.
//!
//! Subjects: black spruce, white spruce, birch, redwood, and a real Alaskan wood's edge.
//! Distances: 6, 20, 60, 150 and 500 m.
//! Lighting: low sun from the side, against the sun, under cloud, at dusk; with snow and in summer.

use guns_core::{Frame, Quat, V3, units::deg, v3};
use guns_render::guns_world::maps;
use guns_render::land::Season;
use guns_render::{Camera, Light, Quality, Scene, Seat, TimeOfDay, Weather};

use crate::offscreen::Stage;
use crate::picture::Picture;

const DISTANCES: [f64; 5] = [6.0, 20.0, 60.0, 150.0, 500.0];
const NEEDLES: [f32; 3] = [0.028, 0.050, 0.030];
const BIRCH_SUMMER: [f32; 3] = [0.030, 0.054, 0.027];
const AUTUMN_GOLD: [f32; 3] = [0.158, 0.130, 0.040];
const AUTUMN_RUSSET: [f32; 3] = [0.118, 0.082, 0.038];
const AUTUMN_OLIVE: [f32; 3] = [0.026, 0.048, 0.025];
const AUTUMN_STRAW: [f32; 3] = [0.148, 0.128, 0.046];

#[derive(Clone, Copy)]
enum Lighting {
    Side,
    Against,
    Cloud,
    Dusk,
}

impl Lighting {
    const ALL: [Lighting; 4] = [Lighting::Side, Lighting::Against, Lighting::Cloud, Lighting::Dusk];

    fn name(self) -> &'static str {
        match self {
            Lighting::Side => "side",
            Lighting::Against => "against",
            Lighting::Cloud => "cloud",
            Lighting::Dusk => "dusk",
        }
    }

    fn light(self, heading_deg: f64) -> Light {
        let (az, el) = match self {
            Lighting::Side => (heading_deg + 85.0, 13.0),
            Lighting::Against => (heading_deg + 14.0, 12.0),
            Lighting::Cloud => (heading_deg + 60.0, 28.0),
            Lighting::Dusk => (heading_deg + 70.0, 2.2),
        };
        Light { sun: V3::from_heading(deg(az), deg(el)) }
    }

    fn weather(self) -> Weather {
        match self {
            Lighting::Cloud => Weather {
                blanket: Some([900.0, 2400.0]),
                cumulus: 0.0,
                cirrus: 0.0,
                visibility: 80e3,
                ..TimeOfDay::Noon.weather(1)
            },
            Lighting::Dusk => Weather { visibility: 220e3, cumulus: 0.08, cirrus: 0.30, ..TimeOfDay::Evening.weather(1) },
            Lighting::Side | Lighting::Against => Weather { visibility: 320e3, cumulus: 0.05, cirrus: 0.25, ..TimeOfDay::Evening.weather(1) },
        }
    }
}

fn season(winter: bool) -> Season {
    if winter {
        Season { winter: 1.0, autumn: 1.0, snow_line: 0.0, ..Season::of(&maps::ALASKA) }
    } else {
        Season { winter: 0.0, autumn: 0.0, snow_line: 1_900.0, ..Season::of(&maps::ALASKA) }
    }
}

fn shrink_half(p: &Picture) -> Picture {
    let (w, h) = ((p.size.0 / 2).max(1), (p.size.1 / 2).max(1));
    let mut out = Picture::blank((w, h));
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let at = |dx: u32, dy: u32| u32::from(p.rgba[(((2 * y + dy) * p.size.0 + 2 * x + dx) * 4 + c) as usize]);
                out.rgba[((y * w + x) * 4 + c) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    out
}

fn shrink_quarter(p: &Picture) -> Picture {
    shrink_half(&shrink_half(p))
}

fn season_canyon(autumn: f32, winter: f32) -> Season {
    Season {
        autumn,
        winter,
        snow_line: if winter > 0.5 { 0.0 } else { maps::CANYON.snow_line as f32 },
        ..Season::of(&maps::CANYON)
    }
}

fn render_view_season(stage: &mut Stage, eye: V3, heading_deg: f64, pitch_deg: f64, lighting: Lighting, s: Season) -> Picture {
    stage.land().season = s;
    let weather = lighting.weather();
    stage.clouds(&weather);
    let frame = Frame::default();
    let scene = Scene {
        seat: Seat::Outside,
        frame: &frame,
        camera: Camera {
            eye,
            att: Quat::from_heading_pitch_bank(deg(heading_deg), deg(pitch_deg), 0.0),
            fov_y: deg(56.0),
            near: 0.1,
        },
        light: lighting.light(heading_deg),
        weather,
        time: 100.0,
        exposure: 1.0,
    };
    stage.picture(&scene)
}

fn render_view(stage: &mut Stage, eye: V3, heading_deg: f64, pitch_deg: f64, lighting: Lighting, winter: bool) -> Picture {
    render_view_season(stage, eye, heading_deg, pitch_deg, lighting, season(winter))
}

/// Find a flat open meadow on the Canyon map for isolated broadleaf specimens.
fn find_canyon_clearing(stage: &mut Stage) -> [f64; 2] {
    let ground = stage.land().ground().unwrap().clone();
    let mut best = ([21_000.0, 12_600.0], f64::MAX);
    for iy in -12..=12 {
        for ix in -12..=12 {
            let p = [21_000.0 + ix as f64 * 160.0, 12_600.0 + iy as f64 * 160.0];
            let c = stage.land().cover_at(p[0], p[1]);
            if c[2] > 0.05 || c[3] > 0.25 { continue; }
            let h0 = ground.height(p[0], p[1]);
            if h0 > 700.0 { continue; }
            let mut max_diff = 0.0_f64;
            for d in [15.0, 50.0, 150.0, 400.0] {
                max_diff = max_diff.max((ground.height(p[0], p[1] - d) - h0).abs());
            }
            let score = max_diff + (c[0] as f64) * 8.0;
            if score < best.1 { best = (p, score); }
        }
    }
    best.0
}

/// Find a clean deciduous wood's edge on the Canyon map facing south over open ground.
fn find_canyon_edge(stage: &mut Stage) -> [f64; 2] {
    let ground = stage.land().ground().unwrap().clone();
    let mut best = ([-19_500.0, -21_000.0], f64::MAX);
    for &(cx, cz) in &[(-19_500.0, -21_000.0), (14_000.0, 34_000.0), (20_000.0, 14_000.0), (-8_000.0, 8_000.0)] {
        for iy in -20..=20 {
            for ix in -20..=20 {
                let p = [cx + ix as f64 * 140.0, cz + iy as f64 * 140.0];
                let ahead = stage.land().cover_at(p[0], p[1] + 28.0);
                let deep = stage.land().cover_at(p[0], p[1] + 85.0);
                let behind_near = stage.land().cover_at(p[0], p[1] - 28.0);
                let behind_mid = stage.land().cover_at(p[0], p[1] - 120.0);
                let behind_far = stage.land().cover_at(p[0], p[1] - 350.0);
                let h0 = ground.height(p[0], p[1]);
                if h0 > 680.0 || ahead[0] < 0.72 || deep[0] < 0.75 || ahead[2] > 0.05 || behind_near[0] > 0.18 || behind_mid[0] > 0.22 || behind_near[2] > 0.10 {
                    continue;
                }
                let slope = (ground.height(p[0], p[1] - 60.0) - h0).abs() + (ground.height(p[0], p[1] + 40.0) - h0).abs();
                let score = slope + (behind_far[0] as f64) * 20.0 + (behind_far[2] as f64) * 15.0 - (ahead[0] as f64) * 5.0;
                if score < best.1 { best = (p, score); }
            }
        }
    }
    best.0
}

/// Find a dense lowland broadleaf canyon forest (below 600 m so deciduous crowns dominate) for the 75 m and 300 m jet views.
fn find_canyon_forest(stage: &mut Stage) -> [f64; 2] {
    let ground = stage.land().ground().unwrap().clone();
    let mut best = ([-20_000.0, -22_000.0], f64::MIN);
    for &(cx, cz) in &[(-20_000.0, -22_000.0), (14_000.0, 36_000.0), (8_000.0, 26_000.0)] {
        for iy in -12..=12 {
            for ix in -12..=12 {
                let p = [cx + ix as f64 * 200.0, cz + iy as f64 * 200.0];
                let h0 = ground.height(p[0], p[1]);
                if h0 > 620.0 { continue; }
                // Look south-west (heading 215 deg), so sample forest ahead of camera.
                let mut fsum = 0.0_f64;
                for d in [120.0, 280.0, 500.0, 800.0] {
                    let c = stage.land().cover_at(p[0] - d * 0.57, p[1] - d * 0.82);
                    fsum += c[0] as f64 - c[2] as f64 * 0.5;
                }
                if fsum > best.1 { best = (p, fsum); }
            }
        }
    }
    best.0
}

/// Find a flat open meadow in the Matanuska / Palmer valley (away from runways and towns)
/// for isolated specimen studies.
fn find_clearing(stage: &mut Stage) -> [f64; 2] {
    let ground = stage.land().ground().unwrap().clone();
    let mut best = ([6_800.0, 26_800.0], f64::MAX);
    for iy in -12..=12 {
        for ix in -12..=12 {
            let p = [6_800.0 + ix as f64 * 150.0, 26_800.0 + iy as f64 * 150.0];
            let c = stage.land().cover_at(p[0], p[1]);
            if c[2] > 0.05 || c[3] > 0.15 { continue; }
            let h0 = ground.height(p[0], p[1]);
            let mut max_diff = 0.0_f64;
            for d in [15.0, 50.0, 150.0, 400.0] {
                max_diff = max_diff.max((ground.height(p[0], p[1] - d) - h0).abs());
            }
            let score = max_diff + (c[0] as f64) * 5.0;
            if score < best.1 { best = (p, score); }
        }
    }
    best.0
}

/// Find a real Alaskan spruce wood's edge where open snow/field meets dense forest facing south,
/// so backing south from 6 m to 500 m keeps an unobstructed sightline to the forest wall.
fn find_woods_edge(stage: &mut Stage) -> [f64; 2] {
    let ground = stage.land().ground().unwrap().clone();
    let mut best = ([4_200.0, 31_900.0], f64::MAX);
    // Search across Palmer / Matanuska / Birchwood valley flats for a clean dense forest edge.
    for &(cx, cz) in &[(4_200.0, 31_900.0), (-14_000.0, -2_500.0), (-34_000.0, -19_000.0), (11_500.0, 22_600.0)] {
        for iy in -20..=20 {
            for ix in -20..=20 {
                let p = [cx + ix as f64 * 120.0, cz + iy as f64 * 120.0];
                let ahead = stage.land().cover_at(p[0], p[1] + 24.0);
                let deep = stage.land().cover_at(p[0], p[1] + 75.0);
                let behind_near = stage.land().cover_at(p[0], p[1] - 25.0);
                let behind_mid = stage.land().cover_at(p[0], p[1] - 120.0);
                let behind_far = stage.land().cover_at(p[0], p[1] - 350.0);
                if ahead[0] < 0.72 || deep[0] < 0.75 || ahead[2] > 0.05 || behind_near[0] > 0.18 || behind_mid[0] > 0.22 || behind_near[2] > 0.10 {
                    continue;
                }
                let h0 = ground.height(p[0], p[1]);
                let slope = (ground.height(p[0], p[1] - 60.0) - h0).abs() + (ground.height(p[0], p[1] + 40.0) - h0).abs();
                let score = slope + (behind_far[0] as f64) * 20.0 + (behind_far[2] as f64) * 15.0 - (ahead[0] as f64) * 5.0;
                if score < best.1 { best = (p, score); }
            }
        }
    }
    best.0
}

fn frame_tree_pitch(distance: f64, eye_above: f64, target_height: f64) -> f64 {
    let aim_y = (target_height * 0.45).max(1.8);
    ((aim_y - eye_above) / distance).atan().to_degrees().clamp(-12.0, 32.0)
}

fn report_stats(label: &str, stage: &mut Stage) {
    let (land_tris, land_calls) = stage.land().geometry();
    let (scenery_tris, scenery_calls) = stage.land().scenery_geometry();
    let (_, instances) = stage.land().vegetation_stats();
    let bd = stage.land().scenery_breakdown();
    let (dots, alpha_dots) = stage.land().scenery_dots();
    println!(
        "{label}: land={land_tris} tris ({land_calls} calls) | scenery={scenery_tris} tris ({scenery_calls} calls, {instances} inst) | dots={dots} (alpha={alpha_dots}) | whole={} near={} out={} in={}",
        bd[0].0, bd[1].0, bd[2].0, bd[3].0
    );
}

fn diff_metric(a: &Picture, b: &Picture) -> (f64, f64) {
    let mut sum = 0.0;
    let mut max_d = 0.0_f64;
    let pixels = (a.size.0 * a.size.1) as usize;
    for i in 0..pixels {
        let base = i * 4;
        let dr = (a.rgba[base] as f64 - b.rgba[base] as f64).abs();
        let dg = (a.rgba[base + 1] as f64 - b.rgba[base + 1] as f64).abs();
        let db = (a.rgba[base + 2] as f64 - b.rgba[base + 2] as f64).abs();
        let d = (dr + dg + db) / 3.0;
        sum += d;
        if d > max_d { max_d = d; }
    }
    (sum / pixels.max(1) as f64, max_d)
}

pub fn run(args: &[String]) {
    let [dir, rest @ ..] = args else {
        eprintln!("usage: guns trees OUT [WIDTHxHEIGHT] [mac|tv] [all|distances|lighting|motion|counts|round|leaf|leaf-counts|leaf-motion]");
        std::process::exit(2);
    };
    std::fs::create_dir_all(dir).expect("trees output directory");
    let size = rest.first().and_then(|s| s.split_once('x')).map_or((1280, 720), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let mode = rest.get(1).map(String::as_str).unwrap_or("mac");
    let quality = match mode {
        "tv" => Quality::TV,
        "mac" => Quality::MAC,
        other => panic!("expected mac or tv, got {other}"),
    };
    let filter = rest.get(2).map(String::as_str).unwrap_or("all");

    if matches!(filter, "leaf" | "leaf-counts" | "leaf-motion" | "leaf-round") {
        run_leaf(dir, size, quality, mode, filter);
        return;
    }

    let mut stage = Stage::open(size, quality);
    crate::land::load_land(&mut stage, &crate::land::assets(), &maps::ALASKA);
    // Ensure redwood is loaded in the kit so all five subjects can be photographed on one map.
    stage.ensure_coast();

    let clearing = find_clearing(&mut stage);
    let edge = find_woods_edge(&mut stage);
    let ground = stage.land().ground().unwrap().clone();
    println!(
        "guns trees ({mode} {}x{}): clearing=({:.0},{:.0}) edge=({:.0},{:.0}) cover_ahead={:.2} cover_behind={:.2}",
        size.0, size.1, clearing[0], clearing[1], edge[0], edge[1],
        stage.land().cover_at(edge[0], edge[1] + 28.0)[0],
        stage.land().cover_at(edge[0], edge[1] - 25.0)[0],
    );

    // Pick black spruce item if dedicated model exists, otherwise slender spruce_tall_b.
    let black_spruce = if stage.land().set_specimens(&[("spruce_black_a", clearing, 1.0, NEEDLES)]).is_ok() {
        "spruce_black_a"
    } else {
        "spruce_tall_b"
    };

    // 0. Baseline geometry counts for alaska-palmer, wood's edge, and canyon forest.
    if matches!(filter, "all" | "counts" | "round") {
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        let palmer_h = ground.height(3_330.0, 34_300.0) + 190.0;
        let _ = render_view(&mut stage, v3(3_330.0, palmer_h, 34_300.0), 180.0, -9.0, Lighting::Side, true);
        report_stats("alaska-palmer", &mut stage);
        for d in [20.0, 60.0, 150.0] {
            let eye_y = ground.height(edge[0], edge[1] - d) + 1.6;
            let pic = render_view(&mut stage, v3(edge[0], eye_y, edge[1] - d), 0.0, 2.0, Lighting::Side, true);
            report_stats(&format!("woods-edge-{d:.0}m"), &mut stage);
            if filter == "round" {
                pic.save(&format!("{dir}/woods-edge-winter-{d:.0}m.png"));
            }
        }
        if filter == "counts" {
            drop(stage);
            run_leaf(dir, size, quality, mode, "leaf-counts");
            return;
        }
    }

    // Fast inspection round: key views across white spruce, black spruce, wood's edge (6/20/60/150/500m),
    // winter & summer, side & backlit & overcast & dusk.
    if filter == "round" {
        // White spruce winter 6m, 20m, 150m, 500m + summer 20m + against-sun 20m
        stage.land().clearing(Some((clearing, [280.0, 280.0])));
        stage.land().set_specimens(&[("spruce_tall_a", clearing, 0.72, NEEDLES)]).unwrap();
        for &(d, light, winter, name) in &[
            (6.0, Lighting::Side, true, "white-spruce-winter-6m"),
            (20.0, Lighting::Side, true, "white-spruce-winter-20m"),
            (60.0, Lighting::Side, true, "white-spruce-winter-60m"),
            (150.0, Lighting::Side, true, "white-spruce-winter-150m"),
            (500.0, Lighting::Side, true, "white-spruce-winter-500m"),
            (20.0, Lighting::Against, true, "white-spruce-winter-against-20m"),
            (20.0, Lighting::Cloud, true, "white-spruce-winter-cloud-20m"),
            (20.0, Lighting::Dusk, true, "white-spruce-winter-dusk-20m"),
            (20.0, Lighting::Side, false, "white-spruce-summer-20m"),
            (20.0, Lighting::Against, false, "white-spruce-summer-against-20m"),
        ] {
            let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
            let eye_z = clearing[1] - d;
            let eye_y = ground.height(clearing[0], eye_z) + eye_above;
            let pitch = frame_tree_pitch(d, eye_above, 17.0);
            let pic = render_view(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, light, winter);
            pic.save(&format!("{dir}/{name}.png"));
        }
        // Black spruce winter 6m, 20m, 150m + summer 20m
        stage.land().set_specimens(&[(black_spruce, clearing, 0.85, NEEDLES)]).unwrap();
        for &(d, winter, name) in &[
            (6.0, true, "black-spruce-winter-6m"),
            (20.0, true, "black-spruce-winter-20m"),
            (150.0, true, "black-spruce-winter-150m"),
            (20.0, false, "black-spruce-summer-20m"),
        ] {
            let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
            let eye_z = clearing[1] - d;
            let eye_y = ground.height(clearing[0], eye_z) + eye_above;
            let pitch = frame_tree_pitch(d, eye_above, 13.5);
            let pic = render_view(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, Lighting::Side, winter);
            pic.save(&format!("{dir}/{name}.png"));
        }
        // Wood's edge 6m, 500m winter + 20m summer
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        for &(d, winter, name) in &[
            (6.0, true, "woods-edge-winter-6m"),
            (500.0, true, "woods-edge-winter-500m"),
            (20.0, false, "woods-edge-summer-20m"),
        ] {
            let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
            let eye_z = edge[1] - d;
            let eye_y = ground.height(edge[0], eye_z) + eye_above;
            let pic = render_view(&mut stage, v3(edge[0], eye_y, eye_z), 0.0, 2.0, Lighting::Side, winter);
            pic.save(&format!("{dir}/{name}.png"));
        }
        println!("wrote round inspection views to {dir}");
        return;
    }

    // 1. Five subjects x five distances (winter + summer), side sun.
    if matches!(filter, "all" | "distances") {
        struct Subject {
            label: &'static str,
            item: Option<&'static str>,
            scale: f32,
            height_est: f64,
            winter_color: [f32; 3],
            summer_color: [f32; 3],
        }
        let subjects = [
            Subject { label: "black-spruce", item: Some(black_spruce), scale: 0.65, height_est: 12.0, winter_color: NEEDLES, summer_color: NEEDLES },
            Subject { label: "white-spruce", item: Some("spruce_tall_a"), scale: 0.72, height_est: 17.0, winter_color: NEEDLES, summer_color: NEEDLES },
            Subject { label: "birch", item: Some("birch_a"), scale: 0.85, height_est: 14.0, winter_color: [0.0; 3], summer_color: BIRCH_SUMMER },
            Subject { label: "redwood", item: Some("redwood"), scale: 0.85, height_est: 55.0, winter_color: NEEDLES, summer_color: NEEDLES },
            Subject { label: "woods-edge", item: None, scale: 1.0, height_est: 16.0, winter_color: NEEDLES, summer_color: NEEDLES },
        ];

        for (season_name, winter) in [("winter", true), ("summer", false)] {
            let mut thumbs = Vec::new();
            for s in &subjects {
                let target = if let Some(item) = s.item {
                    let item = if winter && item == "birch_a" { "bare birch_a" } else { item };
                    let color = if winter { s.winter_color } else { s.summer_color };
                    stage.land().clearing(Some((clearing, [280.0, 280.0])));
                    stage.land().set_specimens(&[(item, clearing, s.scale, color)]).unwrap();
                    clearing
                } else {
                    stage.land().clearing(None);
                    stage.land().set_specimens(&[]).unwrap();
                    edge
                };
                for &d in &DISTANCES {
                    let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
                    let eye_z = target[1] - d;
                    let eye_y = ground.height(target[0], eye_z) + eye_above;
                    let pitch = if s.item.is_some() {
                        frame_tree_pitch(d, eye_above, s.height_est)
                    } else if d <= 20.0 { 3.5 } else { 1.0 };
                    let pic = render_view(&mut stage, v3(target[0], eye_y, eye_z), 0.0, pitch, Lighting::Side, winter);
                    // Save full-resolution hero views for detailed inspection.
                    let hero = (s.label == "white-spruce" || s.label == "woods-edge")
                        || (s.label == "black-spruce" && (d == 6.0 || d == 20.0 || d == 60.0))
                        || (d == 20.0 && winter);
                    if hero {
                        pic.save(&format!("{dir}/{}-{season_name}-{d:.0}m.png", s.label));
                    }
                    thumbs.push(shrink_quarter(&pic));
                }
            }
            Picture::grid(&thumbs, DISTANCES.len() as u32).save(&format!("{dir}/sheet-distances-{season_name}.png"));
            println!("wrote {dir}/sheet-distances-{season_name}.png");
        }
    }

    // 2. Lighting x season matrix (side, against, cloud, dusk) x (winter, summer) for white spruce 20 m and woods edge 20 m & 150 m.
    if matches!(filter, "all" | "lighting") {
        // White spruce at 20 m
        stage.land().clearing(Some((clearing, [280.0, 280.0])));
        stage.land().set_specimens(&[("spruce_tall_a", clearing, 0.72, NEEDLES)]).unwrap();
        let eye_z = clearing[1] - 20.0;
        let eye_y = ground.height(clearing[0], eye_z) + 1.6;
        let pitch = frame_tree_pitch(20.0, 1.6, 17.0);
        let mut tiles = Vec::new();
        for (sname, winter) in [("winter", true), ("summer", false)] {
            for light in Lighting::ALL {
                let pic = render_view(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, light, winter);
                if winter || matches!(light, Lighting::Against) {
                    pic.save(&format!("{dir}/light-spruce-{sname}-{}.png", light.name()));
                }
                tiles.push(shrink_half(&pic));
            }
        }
        Picture::grid(&tiles, 4).save(&format!("{dir}/sheet-lighting-spruce.png"));
        println!("wrote {dir}/sheet-lighting-spruce.png");

        // Wood's edge at 20 m and 150 m
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        for &d in &[20.0_f64, 150.0] {
            let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
            let eye_z = edge[1] - d;
            let eye_y = ground.height(edge[0], eye_z) + eye_above;
            let mut wtiles = Vec::new();
            for (sname, winter) in [("winter", true), ("summer", false)] {
                for light in Lighting::ALL {
                    let pic = render_view(&mut stage, v3(edge[0], eye_y, eye_z), 0.0, 2.0, light, winter);
                    if winter && d == 20.0 {
                        pic.save(&format!("{dir}/light-woods-{sname}-{}.png", light.name()));
                    }
                    wtiles.push(shrink_half(&pic));
                }
            }
            Picture::grid(&wtiles, 4).save(&format!("{dir}/sheet-lighting-woods-{d:.0}m.png"));
            println!("wrote {dir}/sheet-lighting-woods-{d:.0}m.png");
        }
    }

    // 3. Motion stability check: 24 frames driving past the wood's edge at 60 km/h (16.67 m/s).
    if matches!(filter, "all" | "motion") {
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        let speed = 60.0 / 3.6; // m/s
        let dt = 1.0 / 24.0;
        let mut prev: Option<Picture> = None;
        let mut strip = Vec::new();
        let mut diffs = Vec::new();
        stage.land().season = season(true);
        let weather = Lighting::Side.weather();
        stage.clouds(&weather);
        let frame = Frame::default();
        for k in 0..24 {
            // Drive east parallel to the wood's edge, 22 m out from the edge, looking 25 deg toward the trees.
            let x = edge[0] - 8.0 + speed * dt * k as f64;
            let z = edge[1] - 22.0;
            let y = ground.height(x, z) + 1.5;
            let scene = Scene {
                seat: Seat::Outside,
                frame: &frame,
                camera: Camera {
                    eye: v3(x, y, z),
                    att: Quat::from_heading_pitch_bank(deg(65.0), deg(1.5), 0.0),
                    fov_y: deg(56.0),
                    near: 0.1,
                },
                light: Lighting::Side.light(65.0),
                weather,
                time: 100.0 + dt * k as f64,
                exposure: 1.0,
            };
            if k == 0 { let _ = stage.picture(&scene); }
            let pic = stage.picture(&scene);
            if let Some(p) = &prev {
                diffs.push(diff_metric(p, &pic));
            }
            if k % 4 == 0 {
                pic.save(&format!("{dir}/motion-{k:02}.png"));
            }
            strip.push(shrink_quarter(&pic));
            prev = Some(pic);
        }
        Picture::grid(&strip, 6).save(&format!("{dir}/sheet-motion.png"));
        let mean_d = diffs.iter().map(|d| d.0).sum::<f64>() / diffs.len().max(1) as f64;
        let peak_d = diffs.iter().map(|d| d.0).fold(0.0_f64, f64::max);
        println!("motion 24f @ 60 km/h: mean frame diff={mean_d:.2}/255 peak frame diff={peak_d:.2}/255 -> {dir}/sheet-motion.png");
    }

    if filter == "all" {
        drop(stage);
        run_leaf(dir, size, quality, mode, "leaf");
    }
}

/// Broadleaf tree and Canyon autumn forest inspection:
/// cottonwood, oak, birch, bush at 6/20/60/150/500 m; low jet views at 75 m and 300 m looking 20 deg down;
/// Canyon wood's edge counts; and 24-frame fly-past (250 kt) + drive-past (60 km/h) motion checks.
fn run_leaf(dir: &str, size: (u32, u32), quality: Quality, mode: &str, filter: &str) {
    let mut stage = Stage::open(size, quality);
    crate::land::load_land(&mut stage, &crate::land::assets(), &maps::CANYON);
    let ground = stage.land().ground().unwrap().clone();
    let clearing = find_canyon_clearing(&mut stage);
    let edge = find_canyon_edge(&mut stage);
    let forest = find_canyon_forest(&mut stage);
    println!(
        "guns trees leaf ({mode} {}x{}): clearing=({:.0},{:.0}) edge=({:.0},{:.0}) forest=({:.0},{:.0})",
        size.0, size.1, clearing[0], clearing[1], edge[0], edge[1], forest[0], forest[1]
    );

    let autumn = season_canyon(1.0, 0.0);
    let summer = season_canyon(0.0, 0.0);
    let winter = season_canyon(1.0, 1.0);

    // 1. Low-jet views over the Canyon autumn wood (75 m and 300 m up, looking 20 deg down, low sun) & counts.
    if matches!(filter, "leaf" | "leaf-counts" | "leaf-round") {
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        for &(alt, tag) in &[(75.0_f64, "canyon-forest-75m"), (300.0, "canyon-forest-300m")] {
            let eye_y = ground.height(forest[0], forest[1]) + alt;
            let pic = render_view_season(&mut stage, v3(forest[0], eye_y, forest[1]), 215.0, -20.0, Lighting::Side, autumn);
            report_stats(tag, &mut stage);
            if filter != "leaf-counts" {
                pic.save(&format!("{dir}/{tag}.png"));
            }
        }
        for &d in &[20.0_f64, 60.0, 150.0] {
            let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
            let eye_y = ground.height(edge[0], edge[1] - d) + eye_above;
            let pic = render_view_season(&mut stage, v3(edge[0], eye_y, edge[1] - d), 0.0, 2.0, Lighting::Side, autumn);
            report_stats(&format!("canyon-edge-{d:.0}m"), &mut stage);
            if filter != "leaf-counts" {
                pic.save(&format!("{dir}/canyon-edge-autumn-{d:.0}m.png"));
            }
        }
        if filter == "leaf-counts" { return; }
        // Also capture 6 m and 500 m wood's edge + backlit / summer / winter views of the wood's edge.
        for &(d, s, light, name) in &[
            (6.0, autumn, Lighting::Side, "canyon-edge-autumn-6m"),
            (500.0, autumn, Lighting::Side, "canyon-edge-autumn-500m"),
            (20.0, autumn, Lighting::Against, "canyon-edge-autumn-against-20m"),
            (20.0, summer, Lighting::Side, "canyon-edge-summer-20m"),
            (60.0, winter, Lighting::Side, "canyon-edge-winter-60m"),
            (75.0, summer, Lighting::Side, "canyon-forest-summer-75m"),
        ] {
            let (eye, hdg, pitch) = if name.starts_with("canyon-forest") {
                (v3(forest[0], ground.height(forest[0], forest[1]) + d, forest[1]), 215.0, -20.0)
            } else {
                let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
                (v3(edge[0], ground.height(edge[0], edge[1] - d) + eye_above, edge[1] - d), 0.0, 2.0)
            };
            let pic = render_view_season(&mut stage, eye, hdg, pitch, light, s);
            pic.save(&format!("{dir}/{name}.png"));
        }
    }

    // 2. Specimens at 6, 20, 60, 150, 500 m: cottonwood, oak, birch, bush (autumn) + summer/winter/backlit studies.
    if matches!(filter, "leaf" | "leaf-round") {
        struct LeafSubject {
            label: &'static str,
            item: &'static str,
            scale: f32,
            height_est: f64,
            autumn_col: [f32; 3],
            summer_col: [f32; 3],
        }
        let subjects = [
            LeafSubject { label: "cottonwood", item: "poplar_a", scale: 0.85, height_est: 21.0, autumn_col: AUTUMN_GOLD, summer_col: BIRCH_SUMMER },
            LeafSubject { label: "oak", item: "oak_a", scale: 0.85, height_est: 16.0, autumn_col: AUTUMN_RUSSET, summer_col: AUTUMN_OLIVE },
            LeafSubject { label: "birch", item: "birch_a", scale: 0.90, height_est: 15.0, autumn_col: AUTUMN_STRAW, summer_col: BIRCH_SUMMER },
            LeafSubject { label: "bush", item: "bush_a", scale: 1.0, height_est: 2.7, autumn_col: AUTUMN_RUSSET, summer_col: BIRCH_SUMMER },
        ];
        stage.land().clearing(Some((clearing, [280.0, 280.0])));
        let mut thumbs = Vec::new();
        for s in &subjects {
            stage.land().set_specimens(&[(s.item, clearing, s.scale, s.autumn_col)]).unwrap();
            let dists: &[f64] = if filter == "leaf-round" { &[6.0, 20.0, 150.0] } else { &DISTANCES };
            for &d in dists {
                let eye_above = if d >= 150.0 { 4.5 } else { 1.6 };
                let eye_z = clearing[1] - d;
                let eye_y = ground.height(clearing[0], eye_z) + eye_above;
                let pitch = frame_tree_pitch(d, eye_above, s.height_est);
                let pic = render_view_season(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, Lighting::Side, autumn);
                pic.save(&format!("{dir}/{}-autumn-{d:.0}m.png", s.label));
                thumbs.push(shrink_quarter(&pic));
            }
            // Backlit (against sun) at 20 m, summer at 20 m, and winter bare/frost at 20 m.
            let eye_z = clearing[1] - 20.0;
            let eye_y = ground.height(clearing[0], eye_z) + 1.6;
            let pitch = frame_tree_pitch(20.0, 1.6, s.height_est);
            let pic_back = render_view_season(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, Lighting::Against, autumn);
            pic_back.save(&format!("{dir}/{}-autumn-against-20m.png", s.label));

            stage.land().set_specimens(&[(s.item, clearing, s.scale, s.summer_col)]).unwrap();
            let pic_sum = render_view_season(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, Lighting::Side, summer);
            pic_sum.save(&format!("{dir}/{}-summer-20m.png", s.label));

            let pic_win = render_view_season(&mut stage, v3(clearing[0], eye_y, eye_z), 0.0, pitch, Lighting::Side, winter);
            pic_win.save(&format!("{dir}/{}-winter-20m.png", s.label));
        }
        let cols = if filter == "leaf-round" { 3 } else { DISTANCES.len() as u32 };
        Picture::grid(&thumbs, cols).save(&format!("{dir}/sheet-leaf-distances.png"));
        println!("wrote {dir}/sheet-leaf-distances.png");
    }

    // 3. Motion stability: 24 frames fly-past at 250 kt (128.61 m/s) over canyon woods + 24 frames drive-past at 60 km/h (16.67 m/s).
    if matches!(filter, "leaf" | "leaf-motion") {
        stage.land().clearing(None);
        stage.land().set_specimens(&[]).unwrap();
        let weather = Lighting::Side.weather();
        stage.clouds(&weather);
        stage.land().season = autumn;
        let frame = Frame::default();

        // 250 knots = 128.611 m/s at 75 m AGL, looking 20 deg down over the canyon woods.
        let jet_speed = 250.0 * 1852.0 / 3600.0;
        let dt = 1.0 / 24.0;
        let hdg = 215.0_f64;
        let (sh, ch) = guns_core::math::sin_cos(deg(hdg));
        let mut prev: Option<Picture> = None;
        let mut strip = Vec::new();
        let mut diffs = Vec::new();
        let base_y = ground.height(forest[0], forest[1]) + 85.0;
        for k in 0..24 {
            let dist = jet_speed * dt * k as f64;
            let x = forest[0] + sh * dist;
            let z = forest[1] + ch * dist;
            let y = base_y.max(ground.height(x, z) + 60.0);
            let scene = Scene {
                seat: Seat::Outside,
                frame: &frame,
                camera: Camera {
                    eye: v3(x, y, z),
                    att: Quat::from_heading_pitch_bank(deg(hdg), deg(-20.0), 0.0),
                    fov_y: deg(56.0),
                    near: 0.1,
                },
                light: Lighting::Side.light(hdg),
                weather,
                time: 100.0 + dt * k as f64,
                exposure: 1.0,
            };
            if k == 0 { let _ = stage.picture(&scene); }
            let pic = stage.picture(&scene);
            if let Some(p) = &prev { diffs.push(diff_metric(p, &pic)); }
            if k % 6 == 0 { pic.save(&format!("{dir}/flypast-{k:02}.png")); }
            strip.push(shrink_quarter(&pic));
            prev = Some(pic);
        }
        Picture::grid(&strip, 6).save(&format!("{dir}/sheet-flypast-250kt.png"));
        let mean_d = diffs.iter().map(|d| d.0).sum::<f64>() / diffs.len().max(1) as f64;
        let peak_d = diffs.iter().map(|d| d.0).fold(0.0_f64, f64::max);
        println!("flypast 24f @ 250 kt: mean frame diff={mean_d:.2}/255 peak frame diff={peak_d:.2}/255 -> {dir}/sheet-flypast-250kt.png");

        // 60 km/h drive past the canyon broadleaf wood's edge.
        let car_speed = 60.0 / 3.6;
        let mut prev: Option<Picture> = None;
        let mut strip = Vec::new();
        let mut diffs = Vec::new();
        for k in 0..24 {
            let x = edge[0] - 8.0 + car_speed * dt * k as f64;
            let z = edge[1] - 22.0;
            let y = ground.height(x, z) + 1.5;
            let scene = Scene {
                seat: Seat::Outside,
                frame: &frame,
                camera: Camera {
                    eye: v3(x, y, z),
                    att: Quat::from_heading_pitch_bank(deg(65.0), deg(1.5), 0.0),
                    fov_y: deg(56.0),
                    near: 0.1,
                },
                light: Lighting::Side.light(65.0),
                weather,
                time: 100.0 + dt * k as f64,
                exposure: 1.0,
            };
            if k == 0 { let _ = stage.picture(&scene); }
            let pic = stage.picture(&scene);
            if let Some(p) = &prev { diffs.push(diff_metric(p, &pic)); }
            if k % 6 == 0 { pic.save(&format!("{dir}/drivepast-{k:02}.png")); }
            strip.push(shrink_quarter(&pic));
            prev = Some(pic);
        }
        Picture::grid(&strip, 6).save(&format!("{dir}/sheet-drivepast-60kmh.png"));
        let mean_d = diffs.iter().map(|d| d.0).sum::<f64>() / diffs.len().max(1) as f64;
        let peak_d = diffs.iter().map(|d| d.0).fold(0.0_f64, f64::max);
        println!("drivepast 24f @ 60 km/h: mean frame diff={mean_d:.2}/255 peak frame diff={peak_d:.2}/255 -> {dir}/sheet-drivepast-60kmh.png");
    }
}
