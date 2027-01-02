//! `guns dials OUT [WIDTHxHEIGHT] [FILTER]`: one close-up verification sheet per aircraft
//! (fighter, trainer, attack helicopter, rescue helicopter, bush plane), each in five states:
//! 1. level at a middling speed
//! 2. climbing in a 30-degree right bank
//! 3. diving in a 45-degree left bank
//! 4. low fuel and one engine out
//! 5. on the ground, switched off
//!
//! Under each picture the tool writes the true flight values in plain lettering so every dial,
//! tape, lamp and number can be read against the truth.

use std::path::Path;

use crate::offscreen::Stage;
use crate::picture::Picture;
use guns_app::{Craft, CraftAssets};
use guns_core::frame::{Dials, Rotors, StartFrame, StartStep, Surfaces};
use guns_core::units::{FT, KT, deg, to_deg, to_ft, to_kt};
use guns_core::{Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, v3};
use guns_render::{Camera, Light, Quality, Scene, Seat, Weather};

const MPH: f64 = 0.44704;
const HERON_OMEGA: f32 = 27.0;
const GUNSHIP_OMEGA: f32 = 289.0 * core::f32::consts::PI / 30.0;

struct PanelView {
    forward: f64,
    up: f64,
    right: f64,
    pitch_deg: f64,
    yaw_deg: f64,
    fov_deg: f64,
}

struct Case {
    title: &'static str,
    frame: Frame,
    notes: String,
}

pub fn run(args: &[String]) {
    let dir = args.first().expect("usage: guns dials OUT [WIDTHxHEIGHT] [FILTER]");
    std::fs::create_dir_all(dir).expect("create output directory");

    let (panel_size, filter) = match args.get(1) {
        Some(s) if s.contains('x') => (crate::size(Some(s)), args.get(2).map_or("all", String::as_str)),
        Some(s) => ((960, 540), s.as_str()),
        None => ((960, 540), "all"),
    };
    let want = |name: &str| filter == "all" || filter.split(',').any(|f| name.contains(f));

    let assets_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let models_dir = assets_dir.join("models");

    let mut stage = Stage::open(panel_size, Quality { scale: 1.0, ..Quality::MAC });
    let _ = crate::jets::load_ours(&mut stage, &models_dir, None);
    stage.show_own_displays();
    for craft in Craft::LATER {
        let files = CraftAssets::read(craft, &assets_dir)
            .and_then(CraftAssets::prepared)
            .unwrap_or_else(|e| panic!("{craft:?}: {e}"));
        stage.fit_out(&files).unwrap_or_else(|e| panic!("{craft:?}: {e}"));
    }

    let clear = Weather::default();
    stage.clouds(&clear);
    stage.sea(Some(0.0));
    let variation = stage.land().variation();

    let aircraft: [(&str, &str, JetKind, PanelView, Vec<Case>); 5] = [
        (
            "fighter",
            "FIGHTER",
            JetKind::F22,
            PanelView { forward: 0.08, up: -0.08, right: 0.0, pitch_deg: -25.0, yaw_deg: 0.0, fov_deg: 56.0 },
            fighter_cases(variation),
        ),
        (
            "swift",
            "TRAINER",
            JetKind::Swift,
            PanelView { forward: 0.08, up: -0.08, right: 0.0, pitch_deg: -25.0, yaw_deg: 0.0, fov_deg: 55.0 },
            swift_cases(variation),
        ),
        (
            "gunship",
            "ATTACK HELICOPTER",
            JetKind::Gunship,
            PanelView { forward: 0.10, up: -0.06, right: 0.0, pitch_deg: -19.0, yaw_deg: 0.0, fov_deg: 54.0 },
            gunship_cases(variation),
        ),
        (
            "heron",
            "RESCUE HELICOPTER",
            JetKind::Heron,
            PanelView { forward: 0.02, up: -0.07, right: -0.16, pitch_deg: -20.0, yaw_deg: 0.0, fov_deg: 62.0 },
            heron_cases(variation),
        ),
        (
            "cub",
            "BUSH PLANE",
            JetKind::Cub,
            PanelView { forward: 0.08, up: -0.04, right: 0.0, pitch_deg: -14.0, yaw_deg: 0.0, fov_deg: 60.0 },
            cub_cases(variation),
        ),
    ];

    for (tag, label, kind, view, cases) in aircraft {
        if !want(tag) {
            continue;
        }
        let eye_local = stage.eye(kind).expect("cockpit eye locator");
        let caption_h = (panel_size.1 / 4).clamp(112, 168);
        let mut tiles = Vec::with_capacity(6);
        for (idx, case) in cases.iter().enumerate() {
            let jet = &case.frame.player;
            let (hdg, _, _) = jet.att.heading_pitch_bank();
            // Keep daylight from high behind-left relative to the aircraft so every panel reads clearly.
            let light = Light { sun: V3::from_heading(hdg + deg(150.0), deg(38.0)) };
            let local_cam = eye_local + v3(view.right, view.up, view.forward);
            let eye = jet.pos + jet.att.rotate(local_cam);
            let cam_att = jet.att * Quat::from_heading_pitch_bank(deg(view.yaw_deg), deg(view.pitch_deg), 0.0);
            let camera = Camera { eye, att: cam_att, fov_y: deg(view.fov_deg), near: 0.04 };
            // Jump time by 10 s between states so needle damping snaps cleanly to each state's equilibrium.
            let scene = Scene {
                camera,
                seat: Seat::Cockpit,
                light,
                weather: clear,
                time: (idx as f64 + 1.0) * 10.0,
                exposure: 1.0,
                frame: &case.frame,
            };
            let shot = stage.picture(&scene);
            let lines = truth_lines(case, variation);
            tiles.push(with_caption(&shot, caption_h, case.title, &lines));
        }
        tiles.push(legend_tile((panel_size.0, panel_size.1 + caption_h), label, variation));
        let sheet = Picture::grid(&tiles, 2);
        let out = format!("{dir}/{tag}.png");
        sheet.save(&out);
        println!("{out}");
    }
}

fn vel_with_climb(att: Quat, speed: f64, climb_fpm: f64) -> V3 {
    let vy = climb_fpm * FT / 60.0;
    let mut fwd = att.forward();
    fwd.y = 0.0;
    let horiz = (speed * speed - vy * vy).max(0.0).sqrt();
    let dir = if fwd.length() > 1e-6 { fwd.unit() } else { V3::FORWARD };
    v3(dir.x * horiz, vy, dir.z * horiz)
}

fn fighter_cases(variation: f64) -> Vec<Case> {
    let h = |mag_deg: f64| deg(mag_deg + variation);
    let make = |hdg_m, pitch_d, bank_d, kt, mach, alt_ft, agl_ft, vsi, power, rpm, fuel, gear, out1, off| {
        let att = Quat::from_heading_pitch_bank(h(hdg_m), deg(pitch_d), deg(bank_d));
        let tas = kt * KT;
        let vel = if off { V3::ZERO } else { vel_with_climb(att, tas, vsi) };
        let mut surfaces = Surfaces { gear: if gear { 1.0 } else { 0.0 }, ..Default::default() };
        surfaces.engines_out = [out1, false];
        if off {
            surfaces.brake = 1.0;
        }
        let player = JetFrame {
            id: JetId(1),
            kind: JetKind::F22,
            livery: Livery::School,
            pos: v3(0.0, alt_ft * FT, 0.0),
            att,
            vel,
            cas: kt * KT,
            tas,
            mach,
            alpha: deg(if off { 0.0 } else if gear { 8.0 } else { 3.5 }),
            g: if off { 1.0 } else if bank_d > 10.0 { 1.15 } else if bank_d < -10.0 { 1.4 } else { 1.0 },
            agl: agl_ft * FT,
            on_ground: off,
            power,
            throttle: power,
            running: if off { 0.0 } else { 1.0 },
            surfaces,
            dials: Dials { fuel, rpm, gauge: 0.60, ..Default::default() },
            ..Default::default()
        };
        let start = if off {
            StartFrame { step: StartStep::Cold, ..Default::default() }
        } else {
            StartFrame::default()
        };
        Frame { player, start, ..Default::default() }
    };
    vec![
        Case {
            title: "1 LEVEL CRUISE",
            frame: make(90.0, 2.0, 0.0, 300.0, 0.50, 5000.0, 3000.0, 0.0, 0.70, [0.85, 0.85], 6500.0, false, false, false),
            notes: "GEAR UP / NO WARN / ADI LEVEL".into(),
        },
        Case {
            title: "2 CLIMB 30 DEG RIGHT BANK",
            frame: make(130.0, 12.0, 30.0, 270.0, 0.46, 6200.0, 4200.0, 2000.0, 0.90, [0.95, 0.95], 6100.0, false, false, false),
            notes: "HORIZON GROUND RIGHT / SKY ABOVE".into(),
        },
        Case {
            title: "3 DIVE 45 DEG LEFT BANK",
            frame: make(315.0, -12.0, -45.0, 380.0, 0.62, 4200.0, 2200.0, -2500.0, 0.30, [0.68, 0.68], 5800.0, false, false, false),
            notes: "HORIZON GROUND LEFT / NOSE DOWN".into(),
        },
        Case {
            title: "4 LOW FUEL + ENG 1 OUT + GEAR DN",
            frame: make(240.0, 1.0, 0.0, 180.0, 0.28, 2600.0, 1200.0, 0.0, 0.55, [0.0, 0.92], 1800.0, true, true, false),
            notes: "ENG 1 OUT (WARN) / LOW FUEL / GEAR DN ON-SPD".into(),
        },
        Case {
            title: "5 GROUND SWITCHED OFF",
            frame: make(90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, [0.0, 0.0], 1500.0, true, false, true),
            notes: "COLD DARK / ALL SCREENS & LAMPS OFF".into(),
        },
    ]
}

fn swift_cases(variation: f64) -> Vec<Case> {
    let h = |mag_deg: f64| deg(mag_deg + variation);
    let make = |hdg_m, pitch_d, bank_d, kt, alt_ft, agl_ft, vsi, g, gauge, rpm, fuel, flaps, gear, out1, off| {
        let att = Quat::from_heading_pitch_bank(h(hdg_m), deg(pitch_d), deg(bank_d));
        let tas = kt * KT;
        let vel = if off { V3::ZERO } else { vel_with_climb(att, tas, vsi) };
        let mut surfaces = Surfaces { gear: if gear { 1.0 } else { 0.0 }, ..Default::default() };
        surfaces.engines_out = [out1, false];
        let player = JetFrame {
            id: JetId(1),
            kind: JetKind::Swift,
            livery: Livery::School,
            pos: v3(0.0, alt_ft * FT, 0.0),
            att,
            vel,
            cas: kt * KT,
            tas,
            g,
            agl: agl_ft * FT,
            on_ground: off,
            power: if off { 0.0 } else { 0.7 },
            throttle: if off { 0.0 } else { 0.7 },
            running: if off { 0.0 } else { 1.0 },
            surfaces,
            dials: Dials {
                gauge,
                rpm,
                fuel,
                flaps,
                levers: if off { [0.0, 0.0] } else { [0.72, 0.72] },
                ..Default::default()
            },
            ..Default::default()
        };
        Frame { player, ..Default::default() }
    };
    vec![
        Case {
            title: "1 LEVEL CRUISE",
            frame: make(90.0, 2.0, 0.0, 260.0, 4000.0, 2500.0, 0.0, 1.0, 0.24, [0.85, 0.85], 2200.0, 0.0, false, false, false),
            notes: "GEAR UP (DARK) / ALL 12 CAUT DARK".into(),
        },
        Case {
            title: "2 CLIMB 30 DEG RIGHT BANK",
            frame: make(130.0, 12.0, 30.0, 240.0, 5200.0, 3500.0, 2000.0, 1.3, 0.36, [0.95, 0.95], 2000.0, 0.0, false, false, false),
            notes: "BALL GROUND RIGHT + SKY UP / +2000 FPM".into(),
        },
        Case {
            title: "3 DIVE 45 DEG LEFT BANK",
            frame: make(315.0, -12.0, -45.0, 340.0, 3400.0, 1800.0, -2500.0, 1.5, 0.16, [0.65, 0.65], 1800.0, 0.0, false, false, false),
            notes: "BALL GROUND LEFT + BROWN UP / -2500 FPM".into(),
        },
        Case {
            title: "4 LOW FUEL + ENG L OUT + GEAR DN",
            frame: make(240.0, 1.0, 0.0, 160.0, 2200.0, 1000.0, 0.0, 1.0, 0.60, [0.0, 0.90], 280.0, 0.5, true, true, false),
            notes: "3 GREEN GEAR / MASTER OIL-L GEN-L HYD-U FUEL-LO".into(),
        },
        Case {
            title: "5 GROUND SWITCHED OFF",
            frame: make(90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, [0.0, 0.0], 1600.0, 0.0, true, false, true),
            notes: "ALL LAMPS & INDEXER DARK / RPM 0 / SPD 0".into(),
        },
    ]
}

fn gunship_cases(variation: f64) -> Vec<Case> {
    let h = |mag_deg: f64| deg(mag_deg + variation);
    let make = |hdg_m, pitch_d, bank_d, kt, alt_ft, agl_ft, vsi, power, nr_frac, rpm, fuel, out1, off| {
        let att = Quat::from_heading_pitch_bank(h(hdg_m), deg(pitch_d), deg(bank_d));
        let tas = kt * KT;
        let vel = if off { V3::ZERO } else { vel_with_climb(att, tas, vsi) };
        let rotors = Rotors {
            spin: [GUNSHIP_OMEGA * nr_frac, 140.0 * nr_frac],
            turn: [0.35, 1.6],
            ..Default::default()
        };
        let mut surfaces = Surfaces { gear: 1.0, rotors, ..Default::default() };
        surfaces.engines_out = [out1, false];
        let player = JetFrame {
            id: JetId(1),
            kind: JetKind::Gunship,
            livery: Livery::Army,
            pos: v3(0.0, alt_ft * FT, 0.0),
            att,
            vel,
            cas: kt * KT,
            tas,
            agl: agl_ft * FT,
            on_ground: off,
            power,
            throttle: if off { 0.0 } else { 0.55 },
            running: if off { 0.0 } else { 1.0 },
            surfaces,
            dials: Dials { fuel, rpm, ..Default::default() },
            ..Default::default()
        };
        Frame { player, ..Default::default() }
    };
    vec![
        Case {
            title: "1 LEVEL CRUISE",
            frame: make(90.0, 0.0, 0.0, 90.0, 2500.0, 1200.0, 0.0, 0.65, 1.0, [0.86, 0.86], 1400.0, false, false),
            notes: "NR 100% / TRQ 65/65 / EYEBROW ALL DARK".into(),
        },
        Case {
            title: "2 CLIMB 30 DEG RIGHT BANK",
            frame: make(130.0, 10.0, 30.0, 70.0, 3200.0, 1800.0, 1000.0, 0.85, 1.0, [0.93, 0.93], 1300.0, false, false),
            notes: "MFDS + STBY ATT GROUND RIGHT + SKY UP".into(),
        },
        Case {
            title: "3 DIVE 45 DEG LEFT BANK",
            frame: make(315.0, -10.0, -45.0, 115.0, 1800.0, 600.0, -1200.0, 0.35, 1.0, [0.75, 0.75], 1200.0, false, false),
            notes: "MFDS + STBY ATT GROUND LEFT + NOSE DN".into(),
        },
        Case {
            title: "4 LOW FUEL + ENG 1 OUT",
            frame: make(240.0, 1.0, 0.0, 65.0, 1500.0, 500.0, 0.0, 0.60, 1.0, [0.0, 0.94], 250.0, true, false),
            notes: "MASTER WARN+CAUT LIT / FIRE DARK / ENG1 0%".into(),
        },
        Case {
            title: "5 GROUND SWITCHED OFF",
            frame: make(90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, [0.0, 0.0], 1000.0, false, true),
            notes: "MFDS & LAMPS DARK / STBY ATT OFF / IAS 0".into(),
        },
    ]
}

fn heron_cases(variation: f64) -> Vec<Case> {
    let h = |mag_deg: f64| deg(mag_deg + variation);
    let make = |hdg_m, pitch_d, bank_d, kt, alt_ft, agl_ft, vsi, power, nr_frac, rpm, fuel, out1, off| {
        let att = Quat::from_heading_pitch_bank(h(hdg_m), deg(pitch_d), deg(bank_d));
        let tas = kt * KT;
        let vel = if off { V3::ZERO } else { vel_with_climb(att, tas, vsi) };
        let rotors = Rotors {
            spin: [HERON_OMEGA * nr_frac, 124.6 * nr_frac],
            turn: [0.4, 1.84],
            sas: !off,
            ..Default::default()
        };
        let mut surfaces = Surfaces { gear: 1.0, rotors, brake: if off { 1.0 } else { 0.0 }, ..Default::default() };
        surfaces.engines_out = [out1, false];
        let player = JetFrame {
            id: JetId(1),
            kind: JetKind::Heron,
            livery: Livery::Army,
            pos: v3(0.0, alt_ft * FT, 0.0),
            att,
            vel,
            cas: kt * KT,
            tas,
            agl: agl_ft * FT,
            on_ground: off,
            power,
            throttle: if off { 0.0 } else { 0.55 },
            running: if off { 0.0 } else { 1.0 },
            surfaces,
            dials: Dials { fuel, rpm, ..Default::default() },
            ..Default::default()
        };
        Frame { player, ..Default::default() }
    };
    vec![
        Case {
            title: "1 LEVEL CRUISE",
            frame: make(90.0, 0.0, 0.0, 80.0, 2500.0, 300.0, 0.0, 0.70, 1.0, [0.86, 0.86], 1800.0, false, false),
            notes: "EYEBROW + FIRE ALL DARK / CAP OK GREEN".into(),
        },
        Case {
            title: "2 CLIMB 30 DEG RIGHT BANK",
            frame: make(130.0, 10.0, 30.0, 65.0, 3200.0, 400.0, 1000.0, 0.88, 1.0, [0.94, 0.94], 1700.0, false, false),
            notes: "PFD + BALL GROUND RIGHT + SKY UP / +1000".into(),
        },
        Case {
            title: "3 DIVE 45 DEG LEFT BANK",
            frame: make(315.0, -10.0, -45.0, 110.0, 1800.0, 200.0, -1200.0, 0.35, 1.0, [0.74, 0.74], 1600.0, false, false),
            notes: "PFD + BALL GROUND LEFT + NOSE DN / -1200".into(),
        },
        Case {
            title: "4 LOW FUEL + ENG 1 OUT",
            frame: make(240.0, 1.0, 0.0, 60.0, 1500.0, 250.0, 0.0, 0.60, 1.0, [0.0, 0.94], 280.0, true, false),
            notes: "WARN+CAUT+ENG1 LIT / ENG2 RPM FIRE DARK / HYD1 OFF".into(),
        },
        Case {
            title: "5 GROUND SWITCHED OFF",
            frame: make(90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, [0.0, 0.0], 1200.0, false, true),
            notes: "SCREENS LAMPS RADIOS DARK / NEEDLES AT ZERO".into(),
        },
    ]
}

fn cub_cases(variation: f64) -> Vec<Case> {
    let h = |mag_deg: f64| deg(mag_deg + variation);
    let make = |hdg_m, pitch_d, bank_d, mph, alt_ft, agl_ft, vsi, rpm_frac, fuel, beta_d, off| {
        let att = Quat::from_heading_pitch_bank(h(hdg_m), deg(pitch_d), deg(bank_d));
        let tas = mph * MPH;
        let vel = if off { V3::ZERO } else { vel_with_climb(att, tas, vsi) };
        let rotors = Rotors {
            spin: [if off { 0.0 } else { (rpm_frac * 282.0) as f32 }, 0.0],
            turn: [0.7, 0.0],
            ..Default::default()
        };
        let player = JetFrame {
            id: JetId(1),
            kind: JetKind::Cub,
            livery: Livery::School,
            pos: v3(0.0, alt_ft * FT, 0.0),
            att,
            vel,
            cas: tas,
            tas,
            beta: deg(beta_d),
            agl: agl_ft * FT,
            on_ground: off,
            power: if off { 0.0 } else { rpm_frac },
            throttle: if off { 0.0 } else { rpm_frac },
            running: if off { 0.0 } else { 1.0 },
            surfaces: Surfaces { gear: 1.0, rotors, ..Default::default() },
            dials: Dials {
                rpm: [rpm_frac as f32, 0.0],
                fuel,
                levers: [if off { 0.0 } else { rpm_frac as f32 }, 0.0],
                ..Default::default()
            },
            ..Default::default()
        };
        Frame { player, ..Default::default() }
    };
    vec![
        Case {
            title: "1 LEVEL CRUISE",
            frame: make(90.0, 1.0, 0.0, 75.0, 2400.0, 1200.0, 0.0, 2100.0 / 2700.0, 0.75, 0.0, false),
            notes: "75 MPH / 2100 RPM / OIL 64 PSI / FUEL 75%".into(),
        },
        Case {
            title: "2 CLIMB 30 DEG RIGHT BANK",
            frame: make(130.0, 10.0, 30.0, 65.0, 3100.0, 1800.0, 600.0, 2400.0 / 2700.0, 0.70, 0.0, false),
            notes: "65 MPH / +600 FPM / 2400 RPM / OIL 69 PSI".into(),
        },
        Case {
            title: "3 DIVE 45 DEG LEFT BANK (SLIP R)",
            frame: make(315.0, -10.0, -45.0, 95.0, 1900.0, 700.0, -800.0, 1500.0 / 2700.0, 0.65, 6.0, false),
            notes: "95 MPH / -800 FPM / SLIP BALL RIGHT".into(),
        },
        Case {
            title: "4 LOW FUEL + ENGINE OUT (GLIDE)",
            frame: make(240.0, -4.0, 0.0, 55.0, 1400.0, 600.0, -500.0, 0.0, 0.12, 0.0, false),
            notes: "55 MPH / 0 RPM / OIL 0 PSI / FUEL 12%".into(),
        },
        Case {
            title: "5 GROUND SWITCHED OFF",
            frame: make(90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.50, 0.0, true),
            notes: "0 MPH / 0 FT / 0 RPM / OIL 0 / RADIO DARK".into(),
        },
    ]
}

fn truth_lines(case: &Case, variation: f64) -> Vec<String> {
    let j = &case.frame.player;
    let (hdg, pitch, bank) = j.att.heading_pitch_bank();
    let mag = (to_deg(hdg) - variation).rem_euclid(360.0);
    let msl = to_ft(j.pos.y).round() as i32;
    let agl = to_ft(j.agl.max(0.0)).round() as i32;
    let vsi = (to_ft(j.vel.y) * 60.0).round() as i32;
    let p_deg = to_deg(pitch).round() as i32;
    let b_deg = to_deg(bank).round() as i32;
    let line1 = if j.kind == JetKind::Cub {
        let mph = (j.cas / MPH).round() as i32;
        format!("SPD {mph} MPH   ALT {msl} FT   VSI {vsi:+} FPM   HDG {mag:03.0}M")
    } else {
        let kt = to_kt(j.cas).round() as i32;
        format!("CAS {kt} KT   ALT {msl} FT   AGL {agl} FT   VSI {vsi:+} FPM   HDG {mag:03.0}M")
    };
    let line2 = match j.kind {
        JetKind::Cub => {
            let rpm = (j.dials.rpm[0] as f64 * 2700.0).round() as i32;
            let oil = if j.dials.rpm[0] < 0.02 || j.running < 0.05 { 0 } else { (25.0 + 50.0 * j.dials.rpm[0] as f64).round() as i32 };
            let fuel = (j.dials.fuel * 100.0).round() as i32;
            format!("PITCH {p_deg:+} DEG   BANK {b_deg:+} DEG   RPM {rpm}   OIL {oil} PSI   FUEL {fuel}%")
        }
        JetKind::Heron | JetKind::Gunship => {
            let omega = if j.kind == JetKind::Gunship { GUNSHIP_OMEGA } else { HERON_OMEGA };
            let nr = ((j.surfaces.rotors.spin[0] / omega) * 100.0).round() as i32;
            let trq = (j.power * 100.0).round() as i32;
            let n1 = (j.dials.rpm[0] * 100.0).round() as i32;
            let n2 = (j.dials.rpm[1] * 100.0).round() as i32;
            let fuel = j.dials.fuel.round() as i32;
            format!("PITCH {p_deg:+}  BANK {b_deg:+}  TRQ {trq}%  NR {nr}%  NG {n1}/{n2}%  FUEL {fuel} LB")
        }
        JetKind::Swift => {
            let r1 = (j.dials.rpm[0] * 100.0).round() as i32;
            let r2 = (j.dials.rpm[1] * 100.0).round() as i32;
            let fuel = j.dials.fuel.round() as i32;
            let fl = (j.dials.flaps * 100.0).round() as i32;
            format!("PITCH {p_deg:+}  BANK {b_deg:+}  G {:.1}  RPM {r1}/{r2}%  FUEL {fuel} LB  FLAP {fl}%", j.g)
        }
        _ => {
            let pwr = (j.power * 100.0).round() as i32;
            let fuel = j.dials.fuel.round() as i32;
            format!("PITCH {p_deg:+}  BANK {b_deg:+}  MACH {:.2}  PWR {pwr}%  FUEL {fuel} LB", j.mach)
        }
    };
    vec![line1, line2, case.notes.clone()]
}

fn with_caption(shot: &Picture, caption_h: u32, title: &str, lines: &[String]) -> Picture {
    let (w, h) = shot.size;
    let mut out = Picture::blank((w, h + caption_h));
    out.paste(shot, (0, 0));
    fill_rect(&mut out, 0, h, w, caption_h, [18, 21, 26, 255]);
    fill_rect(&mut out, 0, h, w, 2, [58, 66, 78, 255]);

    let margin_x = 18.0_f32;
    let title_h = (caption_h as f32 * 0.165).clamp(14.0, 22.0);
    let body_h = (caption_h as f32 * 0.135).clamp(11.0, 18.0);
    let step = caption_h as f32 * 0.225;
    let y0 = h as f32 + title_h + 10.0;
    draw_text(&mut out, title, margin_x, y0, title_h, 1.5, [248, 212, 108, 255]);
    for (i, line) in lines.iter().enumerate() {
        let color = if i + 1 == lines.len() { [152, 224, 172, 255] } else { [232, 238, 246, 255] };
        draw_text(&mut out, line, margin_x, y0 + (i as f32 + 1.0) * step, body_h, 1.25, color);
    }
    out
}

fn legend_tile(size: (u32, u32), label: &str, variation: f64) -> Picture {
    let mut pic = Picture::blank(size);
    fill_rect(&mut pic, 0, 0, size.0, size.1, [16, 19, 24, 255]);
    let x = 44.0_f32;
    let mut y = 84.0_f32;
    draw_text(&mut pic, label, x, y, 36.0, 2.4, [248, 212, 108, 255]);
    y += 56.0;
    draw_text(&mut pic, "TRUE DIALS VERIFICATION SHEET", x, y, 22.0, 1.7, [205, 216, 230, 255]);
    y += 54.0;
    let info = [
        format!("MAGNETIC VARIATION: {variation:.1} DEG"),
        "PANELS: 1 LEVEL  2 CLIMB 30R  3 DIVE 45L".into(),
        "        4 LOW FUEL + ENG 1 OUT  5 OFF".into(),
        "".into(),
        "BANK +RIGHT: GROUND ON RIGHT / SKY ON LEFT".into(),
        "BANK -LEFT:  GROUND ON LEFT  / SKY ON RIGHT".into(),
        "PITCH +UP:   MORE SKY ABOVE FIXED SYMBOL".into(),
        "LAMPS DARK UNTIL THEIR OWN FAULT IS REAL".into(),
    ];
    for line in &info {
        if !line.is_empty() {
            draw_text(&mut pic, line, x, y, 16.0, 1.4, [180, 196, 214, 255]);
        }
        y += 34.0;
    }
    pic
}

fn fill_rect(pic: &mut Picture, x0: u32, y0: u32, w: u32, h: u32, rgba: [u8; 4]) {
    let x1 = (x0 + w).min(pic.size.0);
    let y1 = (y0 + h).min(pic.size.1);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * pic.size.0 + x) * 4) as usize;
            pic.rgba[i..i + 4].copy_from_slice(&rgba);
        }
    }
}

fn glyph_strokes(ch: char) -> &'static str {
    match ch.to_ascii_uppercase() {
        'A' => "00 04 26 44 40|02 42",
        'B' => "00 06 36 45 44 33 03|33 42 41 30 00",
        'C' => "45 36 16 05 01 10 30 41",
        'D' => "00 06 26 44 42 20 00",
        'E' => "46 06 00 40|03 33",
        'F' => "46 06 00|03 33",
        'G' => "45 36 16 05 01 10 30 41 43 23",
        'H' => "00 06|40 46|03 43",
        'I' => "10 30|20 26|16 36",
        'J' => "01 10 30 41 46",
        'K' => "00 06|02 46|13 40",
        'L' => "06 00 40",
        'M' => "00 06 23 46 40",
        'N' => "00 06 40 46",
        'O' | '0' => "10 01 05 16 36 45 41 30 10",
        'P' => "00 06 36 45 44 33 03",
        'Q' => "10 01 05 16 36 45 41 30 10|22 40",
        'R' => "00 06 36 45 44 33 03|23 40",
        'S' => "01 10 30 41 42 33 13 04 05 16 36 45",
        'T' => "06 46|26 20",
        'U' => "06 01 10 30 41 46",
        'V' => "06 20 46",
        'W' => "06 10 23 30 46",
        'X' => "00 46|06 40",
        'Y' => "06 23 46|23 20",
        'Z' => "06 46 00 40",
        '1' => "14 26 20|10 30",
        '2' => "05 16 36 45 44 00 40",
        '3' => "05 16 36 45 44 33 13|33 42 41 30 10 01",
        '4' => "30 36 02 42",
        '5' => "46 06 03 33 42 41 30 10 01",
        '6' => "45 36 16 05 01 10 30 41 42 33 03",
        '7' => "06 46 10",
        '8' => "13 04 05 16 36 45 44 33 13 02 01 10 30 41 42 33",
        '9' => "01 10 30 41 45 36 16 05 04 13 43",
        '.' => "20 20",
        ':' => "24 24|21 21",
        '-' => "13 33",
        '+' => "03 43|21 25",
        '/' => "00 46",
        '(' => "36 24 22 30",
        ')' => "16 24 22 10",
        '%' => "00 46|05 15|31 41",
        '&' => "40 04 05 16 25 24 02 01 10 20 42",
        _ => "",
    }
}

fn draw_text(pic: &mut Picture, text: &str, x0: f32, baseline_y: f32, height: f32, radius: f32, color: [u8; 4]) {
    const ADVANCE: f32 = 5.6;
    const TALL: f32 = 6.0;
    let count = text.chars().count() as f32;
    let natural = if count == 0.0 { 0.0 } else { (count * ADVANCE - (ADVANCE - 4.0)) / TALL * height };
    let max_w = (pic.size.0 as f32 - x0 - 16.0).max(60.0);
    let scale = if natural > max_w && natural > 0.0 { height * (max_w / natural) } else { height };
    for (i, ch) in text.chars().enumerate() {
        for stroke in glyph_strokes(ch).split('|') {
            let mut pts = stroke.split_ascii_whitespace().map(|p| {
                let d = |k: usize| f32::from(p.as_bytes()[k] - b'0');
                [x0 + (i as f32 * ADVANCE + d(0)) / TALL * scale, baseline_y - d(1) / TALL * scale]
            });
            let Some(mut from) = pts.next() else { continue };
            for to in pts {
                draw_segment(pic, from, to, radius, color);
                from = to;
            }
        }
    }
}

fn draw_segment(pic: &mut Picture, a: [f32; 2], b: [f32; 2], radius: f32, color: [u8; 4]) {
    let pad = radius + 1.0;
    let min_x = (a[0].min(b[0]) - pad).floor().max(0.0) as u32;
    let max_x = (a[0].max(b[0]) + pad).ceil().min((pic.size.0 - 1) as f32) as u32;
    let min_y = (a[1].min(b[1]) - pad).floor().max(0.0) as u32;
    let max_y = (a[1].max(b[1]) + pad).ceil().min((pic.size.1 - 1) as f32) as u32;
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let ap = [x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]];
            let t = if len2 > 1e-6 { ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let dx = ap[0] - ab[0] * t;
            let dy = ap[1] - ab[1] * t;
            let d = (dx * dx + dy * dy).sqrt();
            let cov = (radius + 0.65 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let i = ((y * pic.size.0 + x) * 4) as usize;
                for c in 0..3 {
                    let dst = f32::from(pic.rgba[i + c]);
                    let src = f32::from(color[c]);
                    pic.rgba[i + c] = (dst + (src - dst) * cov).round().clamp(0.0, 255.0) as u8;
                }
                pic.rgba[i + 3] = 255;
            }
        }
    }
}
