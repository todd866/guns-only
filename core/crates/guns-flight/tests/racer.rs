//! Verification of the Edge 540-class race aeroplane against published figures and aerobatic instructor checks.

use guns_core::math::{G0, cos, wrap_pi};
use guns_core::units::{FT, KT, deg, to_deg, to_kt};
use guns_core::{DT, Quat, V3, v3};
use guns_flight::Atmosphere;
use guns_flight::cub::{Cub, Hands, Start, Surface};

fn calm(_: V3) -> V3 {
    V3::ZERO
}

fn flat(_: V3) -> Surface {
    Surface::level(-500.0)
}

fn level_racer(kt: f64, y: f64) -> Cub {
    Cub::racer(Start { pos: v3(0.0, y, 0.0), heading: 0.0, speed: kt * KT, climb: 0.0, flaps: 0.0 }, V3::ZERO, Atmosphere::Temperate)
}

/// Fly level at constant throttle and return settled true airspeed (kt).
fn level_speed_at(throttle: f64, start_kt: f64) -> f64 {
    let mut c = level_racer(start_kt, 100.0);
    let mut pull_trim = 0.0;
    for _ in 0..120 * 45 {
        let alt_err = 100.0 - c.pos.y;
        let want_vy = (0.4 * alt_err).clamp(-5.0, 5.0);
        let vy_err = want_vy - c.vel.y;
        pull_trim = (pull_trim + 0.04 * vy_err * DT).clamp(-0.3, 0.3);
        let pull = (pull_trim + 0.04 * vy_err - 0.35 * c.rates.y).clamp(-0.5, 0.5);
        let (_, _, bank) = c.att.heading_pitch_bank();
        let roll = (-1.6 * bank - 0.15 * c.rates.x).clamp(-0.5, 0.5);
        let yaw = (1.5 * c.beta() - 0.8 * c.rates.z).clamp(-0.5, 0.5);
        c.step(&Hands { pull, roll, yaw, throttle, ..Default::default() }, calm, &flat);
    }
    to_kt(c.tas())
}

/// 1g power-off clean stall deceleration (~1 kt/s) until wing stalls.
fn clean_stall_kt() -> f64 {
    let mut c = level_racer(75.0, 1_000.0);
    let mut slowest = c.tas();
    let mut want_speed = c.tas();
    let mut pull_i = 0.0;
    for i in 0..120 * 45 {
        want_speed -= 0.50 * DT;
        let err = c.tas() - want_speed;
        let want_vy = (-0.3 * err).clamp(-4.0, 4.0);
        let vy_err = want_vy - c.vel.y;
        pull_i = (pull_i + 0.08 * vy_err * DT).clamp(-0.4, 1.0);
        let pull = (pull_i + 0.06 * vy_err - 0.35 * c.rates.y).clamp(-0.5, 1.0);
        let (_, _, bank) = c.att.heading_pitch_bank();
        let roll = (-1.8 * bank - 0.25 * c.rates.x).clamp(-0.5, 0.5);
        let yaw = (1.5 * c.beta() - 0.8 * c.rates.z).clamp(-0.5, 0.5);
        c.step(&Hands { pull, roll, yaw, throttle: 0.0, ..Default::default() }, calm, &flat);
        slowest = slowest.min(c.tas());
        let avg_stall = 0.5 * (c.stalled[0] + c.stalled[1]);
        if i > 180 && (avg_stall > 0.35 || pull > 0.98) {
            break;
        }
    }
    to_kt(slowest)
}

/// Full-power sea-level climb rate at `kt` (ft/min).
fn climb_fpm(kt: f64) -> f64 {
    let mut c = level_racer(kt, 20.0);
    let mut want_pitch = deg(20.0);
    let mut y0 = 0.0;
    for i in 0..120 * 25 {
        let v_err = c.tas() - kt * KT;
        want_pitch = (want_pitch + 0.025 * v_err * DT).clamp(deg(2.0), deg(38.0));
        let (_, pitch, bank) = c.att.heading_pitch_bank();
        let pull = (1.6 * (want_pitch - pitch) - 0.55 * c.rates.y).clamp(-0.6, 0.6);
        let roll = (-1.6 * bank - 0.15 * c.rates.x).clamp(-0.5, 0.5);
        let yaw = (1.5 * c.beta() - 0.8 * c.rates.z).clamp(-0.5, 0.5);
        c.step(&Hands { pull, roll, yaw, throttle: 1.0, ..Default::default() }, calm, &flat);
        if i == 120 * 15 {
            y0 = c.pos.y;
        }
    }
    (c.pos.y - y0) / 10.0 / FT * 60.0
}

/// Steady roll rate at full aileron deflection at `kt` (deg/s).
fn roll_rate_deg_s(kt: f64) -> f64 {
    let mut c = level_racer(kt, 500.0);
    let mut peak = 0.0f64;
    for _ in 0..120 {
        let yaw = (1.5 * c.beta() - 0.6 * c.rates.z).clamp(-0.5, 0.5);
        c.step(&Hands { roll: 1.0, yaw, throttle: 1.0, ..Default::default() }, calm, &flat);
        peak = peak.max(to_deg(c.rates.x));
    }
    peak
}

/// Maximum sustained level-turn G (zero net speed loss and zero altitude loss) at `kt`.
fn sustained_g_at(kt: f64) -> f64 {
    let target_v = kt * KT;
    let (mut lo, mut hi) = (1.2, 7.0);
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        let bank_target = guns_core::math::acos(1.0 / mid);
        let mut c = level_racer(kt, 500.0);
        c.att = Quat::from_heading_pitch_bank(0.0, 0.0, bank_target);
        let mut pull_i = 0.15;
        let mut v_start = 0.0;
        for i in 0..120 * 8 {
            let (_, _, bank) = c.att.heading_pitch_bank();
            let roll = (2.5 * wrap_pi(bank_target - bank) - 0.35 * c.rates.x).clamp(-1.0, 1.0);
            let vy_err = -c.vel.y;
            let want_g = ((1.0 + 0.25 * vy_err) / cos(bank).max(0.12)).clamp(0.5, 11.0);
            pull_i = (pull_i + 0.04 * (want_g - c.g) * DT).clamp(-0.3, 1.0);
            let pull = (pull_i + 0.08 * (want_g - c.g) - 0.28 * c.rates.y).clamp(-0.5, 1.0);
            let yaw = (1.5 * c.beta()).clamp(-0.5, 0.5);
            c.step(&Hands { pull, roll, yaw, throttle: 1.0, ..Default::default() }, calm, &flat);
            if i == 120 * 3 {
                v_start = c.tas();
            }
        }
        // If airspeed held or rose during seconds 3..8, this G is sustainable.
        if c.tas() >= v_start.min(target_v) - 0.1 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Peak instantaneous G pulled at `kt` with a controlled ramp to maximum lift (just before stall break).
fn peak_g_at(kt: f64) -> (f64, f64) {
    let mut best_g = 0.0f64;
    let mut best_stall = 0.0f64;
    for pull_cmd in [0.45, 0.60, 0.75, 0.90, 1.0] {
        let mut c = level_racer(kt, 500.0);
        let mut max_g = 0.0f64;
        let mut max_stall = 0.0f64;
        for _ in 0..90 {
            c.step(&Hands { pull: pull_cmd, throttle: 1.0, ..Default::default() }, calm, &flat);
            max_g = max_g.max(c.g);
            max_stall = max_stall.max(0.5 * (c.stalled[0] + c.stalled[1]));
        }
        if max_g > best_g {
            best_g = max_g;
            best_stall = max_stall;
        }
    }
    (best_g, best_stall)
}

/// Measure actual horizontal turn radius at `kt` and `target_g` (m), alongside exact kinematic `V^2 / (g * sqrt(n^2 - 1))`.
fn turn_radius_at(kt: f64, target_g: f64) -> (f64, f64, f64, f64) {
    let bank_target = guns_core::math::acos(1.0 / target_g);
    let mut c = level_racer(kt, 500.0);
    c.att = Quat::from_heading_pitch_bank(0.0, 0.0, bank_target);
    let mut pull_i = 0.20;
    let mut hdg_start = 0.0;
    let mut total_turn = 0.0;
    let mut sum_v = 0.0;
    let mut sum_g = 0.0;
    let mut samples = 0;
    for i in 0..120 * 4 {
        let (_, _, bank) = c.att.heading_pitch_bank();
        let roll = (2.8 * wrap_pi(bank_target - bank) - 0.35 * c.rates.x).clamp(-1.0, 1.0);
        let vy_err = -c.vel.y;
        let want_g = ((1.0 + 0.25 * vy_err) / cos(bank).max(0.10)).clamp(0.5, 11.0);
        pull_i = (pull_i + 0.05 * (want_g - c.g) * DT).clamp(-0.3, 1.0);
        let pull = (pull_i + 0.08 * (want_g - c.g) - 0.25 * c.rates.y).clamp(-0.5, 1.0);
        let yaw = (1.5 * c.beta()).clamp(-0.5, 0.5);
        let prev_hdg = c.vel.flat().heading();
        c.step(&Hands { pull, roll, yaw, throttle: 1.0, ..Default::default() }, calm, &flat);
        // Sample over 0.5 s .. 1.5 s (settled turn before speed decays too far).
        if (60..180).contains(&i) {
            if i == 60 {
                hdg_start = prev_hdg;
            }
            total_turn += wrap_pi(c.vel.flat().heading() - prev_hdg).abs();
            sum_v += c.vel.flat().length();
            sum_g += c.g;
            samples += 1;
        }
    }
    let _ = hdg_start;
    let mean_v = sum_v / f64::from(samples);
    let mean_g = sum_g / f64::from(samples);
    let omega = total_turn / (f64::from(samples) * DT);
    let measured_r = mean_v / omega;
    let exact_r = mean_v * mean_v / (G0 * (mean_g * mean_g - 1.0).max(0.1).sqrt());
    (measured_r, exact_r, to_kt(mean_v), mean_g)
}

#[test]
fn figures() {
    let vmax = level_speed_at(1.0, 195.0);
    let vcruise75 = level_speed_at(0.75, 180.0);
    let vs = clean_stall_kt();
    let roc_95 = climb_fpm(95.0);
    let roc_105 = climb_fpm(105.0);
    let roc = roc_95.max(roc_105);
    let roll_170 = roll_rate_deg_s(170.0);
    let roll_185 = roll_rate_deg_s(185.0);
    let sg_130 = sustained_g_at(130.0);
    let sg_150 = sustained_g_at(150.0);
    let (pg_170, st_170) = peak_g_at(170.0);
    let (pg_185, st_185) = peak_g_at(185.0);
    let (pg_195, st_195) = peak_g_at(195.0);
    let (r_meas, r_exact, r_kt, r_g) = turn_radius_at(160.0, 6.0);

    // Level acceleration time from 120 kt to 190 kt.
    let mut acc = level_racer(120.0, 100.0);
    let mut t_190 = 0.0;
    let mut pull_i = 0.0;
    for i in 0..120 * 40 {
        let vy_err = -acc.vel.y;
        pull_i = (pull_i + 0.05 * vy_err * DT).clamp(-0.3, 0.3);
        let pull = (pull_i + 0.04 * vy_err - 0.35 * acc.rates.y).clamp(-0.5, 0.5);
        let (_, _, bank) = acc.att.heading_pitch_bank();
        let roll = (-1.6 * bank - 0.15 * acc.rates.x).clamp(-0.5, 0.5);
        let yaw = (1.5 * acc.beta() - 0.8 * acc.rates.z).clamp(-0.5, 0.5);
        acc.step(&Hands { pull, roll, yaw, throttle: 1.0, ..Default::default() }, calm, &flat);
        if to_kt(acc.tas()) >= 190.0 {
            t_190 = f64::from(i) * DT;
            break;
        }
    }

    println!("=== EDGE 540-CLASS RACER FIGURES ===");
    println!("Level top speed (100% pwr):  {vmax:6.1} kt   (published ~200 kt, {:+.1}%)", 100.0 * (vmax / 200.0 - 1.0));
    println!("75% power cruise speed:      {vcruise75:6.1} kt   (published 182.5 kt, {:+.1}%)", 100.0 * (vcruise75 / 182.5 - 1.0));
    println!("Clean stall speed (703 kg):  {vs:6.1} kt   (published 51.0 kt, {:+.1}%)", 100.0 * (vs / 51.0 - 1.0));
    println!("Best climb rate (sea level): {roc:6.0} fpm  (published 3700 fpm, {:+.1}%)", 100.0 * (roc / 3700.0 - 1.0));
    println!("Roll rate at V_A (170 kt):   {roll_170:6.1} deg/s (published 420 deg/s, {:+.1}%)", 100.0 * (roll_170 / 420.0 - 1.0));
    println!("Roll rate at 185 kt:         {roll_185:6.1} deg/s");
    println!("Sustained G at 130 kt:       {sg_130:6.2} G");
    println!("Sustained G at 150 kt:       {sg_150:6.2} G");
    println!("Peak G at V_A (170 kt):      {pg_170:6.2} G    (stall={st_170:.2}; published structural ±12 G)");
    println!("Peak G at 185 kt:            {pg_185:6.2} G    (stall={st_185:.2})");
    println!("Peak G at 195 kt:            {pg_195:6.2} G    (stall={st_195:.2})");
    println!("Turn radius ({r_kt:.0} kt, {r_g:.2} G): {r_meas:6.1} m   (kinematic V^2/(g*sqrt(n^2-1)) = {r_exact:6.1} m, {:+.1}%)", 100.0 * (r_meas / r_exact - 1.0));
    println!("Level accel 120 -> 190 kt:   {t_190:6.1} s");

    assert!((190.0..=210.0).contains(&vmax), "level top speed {vmax:.1} kt");
    assert!((174.0..=192.0).contains(&vcruise75), "75% cruise {vcruise75:.1} kt");
    assert!((48.0..=55.0).contains(&vs), "clean stall {vs:.1} kt");
    assert!((3300.0..=4100.0).contains(&roc), "best climb {roc:.0} fpm");
    assert!((380.0..=460.0).contains(&roll_170), "roll rate at 170 kt {roll_170:.1} deg/s");
    assert!((3.4..=4.8).contains(&sg_130), "sustained G at 130 kt {sg_130:.2}");
    assert!(pg_170 > 9.5 && pg_195 > 12.0, "peak G: 170kt={pg_170:.1}, 195kt={pg_195:.1}");
    assert!((r_meas / r_exact - 1.0).abs() < 0.08, "turn radius {r_meas:.1} vs exact {r_exact:.1}");
    assert!(t_190 > 12.0, "engine should rebuild speed slowly: 120->190 kt in {t_190:.1} s");
}

#[test]
fn instructor_checks_inverted_stall_vertical_and_coupling() {
    // 1. Inverted flight: symmetrical airfoil flies inverted at -1 G with forward stick push.
    let mut inv = level_racer(150.0, 500.0);
    inv.att = Quat::from_heading_pitch_bank(0.0, deg(-2.0), deg(180.0));
    inv.trim = 0.0;
    for _ in 0..120 * 3 {
        let vy_err = -inv.vel.y;
        // Inverted: pushing stick forward (pull < 0) raises nose relative to ground (increases altitude).
        let pull = (-0.06 - 0.04 * vy_err - 0.30 * inv.rates.y).clamp(-0.6, 0.4);
        let (_, _, bank) = inv.att.heading_pitch_bank();
        let roll_err = wrap_pi(deg(180.0) - bank);
        let roll = (1.5 * roll_err - 0.20 * inv.rates.x).clamp(-0.5, 0.5);
        inv.step(&Hands { pull, roll, throttle: 0.75, ..Default::default() }, calm, &flat);
    }
    assert!(inv.g < -0.7 && inv.g > -1.4, "inverted level should hold ~-1 G, got {:.2}", inv.g);

    // 2. Vertical line from 180 kt loses speed steadily and peaks cleanly (T/W < 1).
    let mut vert = level_racer(180.0, 500.0);
    vert.att = Quat::from_heading_pitch_bank(0.0, deg(88.0), 0.0);
    vert.vel = vert.att.forward() * (180.0 * KT);
    vert.velocity_in_air = vert.vel;
    vert.trim = 0.0;
    vert.throttle = 1.0;
    vert.spin = vert.specs().prop_full;
    let y0 = vert.pos.y;
    let mut t_60 = 0.0;
    for i in 0..120 * 15 {
        let (_, pitch, _) = vert.att.heading_pitch_bank();
        let pull = ((deg(88.0) - pitch) * 1.0 - vert.rates.y * 0.4).clamp(-0.5, 0.5);
        vert.step(&Hands { pull, throttle: 1.0, ..Default::default() }, calm, &flat);
        if to_kt(vert.tas()) < 60.0 {
            t_60 = f64::from(i) * DT;
            break;
        }
    }
    let gain_m = vert.pos.y - y0;
    println!("Vertical line 180 -> 60 kt: {t_60:.1} s, height gained {gain_m:.0} m ({:.0} ft)", gain_m / FT);
    assert!(t_60 > 6.5 && t_60 < 14.0, "vertical climb time {t_60:.1} s");
    assert!((400.0..=750.0).contains(&gain_m), "vertical height gain {gain_m:.0} m");

    // 3. Accelerated stall when pulling too hard at 135 kt.
    let mut accel = level_racer(135.0, 500.0);
    let mut max_stall = 0.0f64;
    let mut max_g = 0.0f64;
    for _ in 0..120 * 2 {
        accel.step(&Hands { pull: 1.0, throttle: 1.0, ..Default::default() }, calm, &flat);
        max_stall = max_stall.max(0.5 * (accel.stalled[0] + accel.stalled[1]));
        max_g = max_g.max(accel.g);
    }
    println!("Accelerated stall at 135 kt: peak {max_g:.2} G, max stall {max_stall:.2}");
    assert!(max_stall > 0.5, "accelerated stall at 135 kt: {max_stall:.2}");

    // 4. Determinism: identical inputs produce bit-identical state.
    let run = || {
        let mut c = level_racer(170.0, 300.0);
        for _ in 0..120 * 2 {
            c.step(&Hands { roll: 0.4, pull: 0.35, throttle: 1.0, ..Default::default() }, calm, &flat);
        }
        (c.pos, c.vel, c.att, c.spin)
    };
    assert_eq!(run(), run());
}
