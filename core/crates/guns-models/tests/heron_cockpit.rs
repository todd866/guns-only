//! Closed-shell, backface, sightline and budget verification for the rescue helicopter cockpit.

use guns_core::{V3, math, v3};
use guns_models::{Model, at_rest};

fn heron_model() -> Model {
    let bytes = include_bytes!("../../../assets/models/heron_cockpit.glb");
    Model::read(bytes).expect("heron_cockpit.glb must load cleanly")
}

#[test]
fn heron_cockpit_fits_budget_and_has_live_parts_and_displays() {
    let model = heron_model();
    let tris = model.indices.len() / 3;
    assert!(tris > 4_000 && tris <= 30_000, "unexpected triangle count: {tris}");
    assert!(!model.glass.is_empty(), "cockpit must contain glazing triangles");
    for required in [
        "shell", "panel", "dials", "consoles", "own_seat", "own_legs", "stick", "lever", "copilot",
        "screen_main", "screen_left", "screen_right", "screen_lower",
        "live_speed_1", "live_ball_1", "live_height_1", "live_climb_1",
        "live_radar_1", "live_compass_1", "live_torque_1", "live_rotor_1",
    ] {
        assert!(model.parts.iter().any(|p| p.name == required), "missing required part {required}");
    }
    let eye = model.locator("loc_eye").expect("loc_eye locator");
    assert!(eye.length() < 1e-4, "cockpit origin must be at eye, got {eye:?}");
}

#[test]
fn heron_cockpit_shell_is_closed_and_front_facing_over_2000_rays() {
    let model = heron_model();
    let rest = at_rest(&model.parts);
    let glass_start = model.glass.start as usize;

    let mut tris = Vec::with_capacity(model.indices.len() / 3);
    for (ti, &[a, b, c]) in model.indices.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = [a as usize, b as usize, c as usize];
        let pt = |idx: usize| {
            let p = model.places[idx];
            rest[p.owner[0] as usize].point(v3(p.pos[0] as f64, p.pos[1] as f64, p.pos[2] as f64))
        };
        let (v0, v1, v2) = (pt(a), pt(b), pt(c));
        let e1 = v1 - v0;
        let e2 = v2 - v0;
        let n = e1.cross(e2);
        let is_glass = ti * 3 >= glass_start;
        let part = model.places[a].owner[0] as usize;
        tris.push((v0, e1, e2, n, is_glass, part));
    }

    const RAYS: usize = 2000;
    let golden = math::PI * (3.0 - 5f64.sqrt());
    let (mut solid_front, mut glass_hits, mut misses, mut backfaces) = (0usize, 0usize, 0usize, 0usize);
    let mut bad_part = String::new();

    for i in 0..RAYS {
        let y = 1.0 - 2.0 * (i as f64 + 0.5) / RAYS as f64;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let (s, c) = math::sin_cos(golden * i as f64);
        let d = v3(r * c, y, r * s);

        let mut best_t = f64::INFINITY;
        let mut best_hit: Option<(V3, bool, usize)> = None;
        for &(v0, e1, e2, n, is_glass, part) in &tris {
            let pvec = d.cross(e2);
            let det = e1.dot(pvec);
            if det.abs() < 1e-10 {
                continue;
            }
            let inv_det = 1.0 / det;
            let tvec = -v0;
            let u = tvec.dot(pvec) * inv_det;
            if !(0.0..=1.0).contains(&u) {
                continue;
            }
            let qvec = tvec.cross(e1);
            let v = d.dot(qvec) * inv_det;
            if v < 0.0 || u + v > 1.0 {
                continue;
            }
            let t = e2.dot(qvec) * inv_det;
            if t > 0.02 && t < best_t {
                best_t = t;
                best_hit = Some((n, is_glass, part));
            }
        }
        match best_hit {
            None => misses += 1,
            Some((_, true, _)) => glass_hits += 1,
            Some((n, false, _)) if n.dot(d) < 0.0 => solid_front += 1,
            Some((_, false, part)) => {
                backfaces += 1;
                if bad_part.is_empty() {
                    bad_part = model.parts[part].name.clone();
                }
            }
        }
    }

    assert_eq!(misses, 0, "cockpit has {misses} open rays (solid={solid_front}, glass={glass_hits})");
    assert_eq!(backfaces, 0, "cockpit has {backfaces} backfacing hits (first on {bad_part})");
    assert!(glass_hits > 250 && solid_front > 900, "unexpected hit split: solid={solid_front} glass={glass_hits}");
}

#[test]
fn heron_cockpit_preserves_forward_and_downward_sightline_over_nose() {
    let model = heron_model();
    let rest = at_rest(&model.parts);
    let glass_start = model.glass.start as usize;

    // Check rays straight ahead from -18 deg down to +12 deg up across +/-12 deg horizontal:
    // none may hit solid geometry (must hit glass cleanly, no nose plate intruding!).
    for yaw_deg in [-10.0_f64, 0.0, 10.0] {
        for pitch_deg in [-18.0_f64, -10.0, -3.0, 0.0, 6.0] {
            let (sy, cy) = math::sin_cos(guns_core::units::deg(yaw_deg));
            let (sp, cp) = math::sin_cos(guns_core::units::deg(pitch_deg));
            let d = v3(sy * cp, sp, cy * cp);
            let mut best_t = f64::INFINITY;
            let mut hit_solid = false;
            for (ti, &[a, b, c]) in model.indices.as_chunks::<3>().0.iter().enumerate() {
                let [a, b, c] = [a as usize, b as usize, c as usize];
                let pt = |idx: usize| {
                    let p = model.places[idx];
                    rest[p.owner[0] as usize].point(v3(p.pos[0] as f64, p.pos[1] as f64, p.pos[2] as f64))
                };
                let (v0, v1, v2) = (pt(a), pt(b), pt(c));
                let (e1, e2) = (v1 - v0, v2 - v0);
                let pvec = d.cross(e2);
                let det = e1.dot(pvec);
                if det.abs() < 1e-10 { continue; }
                let inv = 1.0 / det;
                let tvec = -v0;
                let u = tvec.dot(pvec) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let qvec = tvec.cross(e1);
                let v = d.dot(qvec) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let t = e2.dot(qvec) * inv;
                if t > 0.02 && t < best_t {
                    best_t = t;
                    hit_solid = ti * 3 < glass_start;
                }
            }
            assert!(!hit_solid, "forward sightline blocked at yaw={yaw_deg}, pitch={pitch_deg} (t={best_t:.3})");
        }
    }

    // From the leaning hover/snow camera (+0.02, +0.17, +0.20), verify no exterior nose plate
    // sits behind the lower windscreen down to -36 deg pitch (above the glareshield lip).
    let lean = v3(0.02, 0.17, 0.20);
    for yaw_deg in [-12.0_f64, -4.0, 4.0, 12.0] {
        for pitch_deg in [-36.0_f64, -32.0, -25.0, -17.0] {
            let (sy, cy) = math::sin_cos(guns_core::units::deg(yaw_deg));
            let (sp, cp) = math::sin_cos(guns_core::units::deg(pitch_deg));
            let d = v3(sy * cp, sp, cy * cp);
            for (ti, &[a, b, c]) in model.indices.as_chunks::<3>().0.iter().enumerate() {
                if ti * 3 >= glass_start { continue; }
                let [a, b, c] = [a as usize, b as usize, c as usize];
                let pt = |idx: usize| {
                    let p = model.places[idx];
                    rest[p.owner[0] as usize].point(v3(p.pos[0] as f64, p.pos[1] as f64, p.pos[2] as f64))
                };
                let (v0, v1, v2) = (pt(a), pt(b), pt(c));
                let (e1, e2) = (v1 - v0, v2 - v0);
                let pvec = d.cross(e2);
                let det = e1.dot(pvec);
                if det.abs() < 1e-10 { continue; }
                let inv = 1.0 / det;
                let tvec = lean - v0;
                let u = tvec.dot(pvec) * inv;
                if !(0.0..=1.0).contains(&u) { continue; }
                let qvec = tvec.cross(e1);
                let v = d.dot(qvec) * inv;
                if v < 0.0 || u + v > 1.0 { continue; }
                let t = e2.dot(qvec) * inv;
                let hit = lean + d * t;
                assert!(
                    !(t > 0.05 && hit.z > 0.90),
                    "exterior nose intrudes into leaning view at yaw={yaw_deg}, pitch={pitch_deg} (hit={hit:?})"
                );
            }
        }
    }
}
