//! Published figures. The measured power is read off figure 2 of Yeo, Bousman and Johnson (2004), to about
//! 5 %. The rest is from the operator's manual and data pages named in `helo/data.rs`.

use crate::*;
use guns_core::math::G0;
use guns_core::units::{FT, deg, to_deg};

struct Settled {
    helo: Helo,
    climb: f64,
}

/// Fly level at a speed for long enough to settle, on fuel that never runs down.
fn settled(pounds: f64, height: f64, knots: f64, extra_drag: f64) -> Helo {
    let mut helo = Helo::new(start(pounds, height, knots), V3::ZERO, Atmosphere::Standard);
    helo.extra_drag = extra_drag;
    let mut hands = Hands::default();
    let below = |_: V3| Under::level(-500.0);
    let ask = Ask { cruise: Some(knots * KT), ..Default::default() };
    for _ in 0..ticks(60.0) {
        helo.fuel = FUEL;
        let sticks = hands.sticks(&ask, &helo, &below);
        helo.step(&sticks, |_| V3::ZERO, &below, None);
    }
    helo
}

/// Straight up with a torque, from the hover.
fn climbing(pounds: f64, height: f64, knots: f64, torque: f64) -> Settled {
    let mut helo = settled(pounds, height, knots, 0.0);
    let mut hands = Hands::default();
    let below = |_: V3| Under::level(-500.0);
    let mut lever = helo.servos.collective;
    let from = helo.pos.y;
    for _ in 0..ticks(14.0) {
        helo.fuel = FUEL;
        let ask = Ask { cruise: Some(knots * KT), ..Default::default() };
        let mut sticks = hands.sticks(&ask, &helo, &below);
        lever = (lever + 0.25 * (torque - helo.torque()).min(helo.rotor_speed() * 4.0 - 3.92) * DT).clamp(0.0, 1.0);
        sticks.collective = lever;
        helo.step(&sticks, |_| V3::ZERO, &below, None);
    }
    assert!(helo.pos.y > from);
    Settled { climb: helo.vel.y / FT * 60.0, helo }
}

/// Steady glide without engines at an airspeed: feet a minute, and rotor speed.
fn gliding(pounds: f64, knots: f64) -> (f64, f64) {
    let mut helo = Helo::new(start(pounds, 900.0, knots), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let below = |_: V3| Under::level(-2_000.0);
    let mut speed = 0.0;
    let mut lever = 0.06;
    helo.engines = [false; 2];
    for _ in 0..ticks(45.0) {
        // A level glide is held by an attitude, as a lesson holds one: with the pilot's own law nothing holds the speed.
        let mut sticks = hands.sticks(&Ask { attitude: Some((deg(22.0) * pitch_for(&helo, knots, &mut speed), 0.0)), ..Default::default() }, &helo, &below);
        lever = (lever + 0.05 * (helo.rotor_speed() - 1.0) * DT).clamp(0.0, 0.5);
        sticks.collective = (lever + 1.6 * (helo.rotor_speed() - 1.0)).clamp(0.0, 1.0);
        helo.step(&sticks, |_| V3::ZERO, &below, None);
    }
    (-helo.vel.y / FT * 60.0, helo.rotor_speed())
}

fn pitch_for(helo: &Helo, knots: f64, sum: &mut f64) -> f64 {
    let fast = helo.velocity_in_air.dot(V3::FORWARD) - knots * KT;
    *sum = (*sum + 0.0025 * fast * DT).clamp(-0.6, 0.6);
    (*sum + 0.05 * fast).clamp(-0.6, 0.6)
}

fn row(what: &str, ours: f64, theirs: &str) {
    println!("{what:<62} {ours:>9.2}   {theirs}");
}

#[test]
fn figures_match_what_is_published() {
    println!("{:<62} {:>9}   published", "", "ours");
    // Power in level flight, as a coefficient, on the aircraft as it was measured.
    let height = 1_000.0;
    let density = Atmosphere::Standard.at(height).density;
    let tip = data::main::OMEGA * data::main::RADIUS;
    let mut worst: f64 = 0.0;
    for (weight, measured) in [
        (0.0065, &[(0.11, 3.7), (0.15, 3.4), (0.20, 3.6), (0.26, 4.2), (0.30, 5.3), (0.34, 6.8)][..]),
        (0.0083, &[(0.10, 6.2), (0.13, 5.0), (0.20, 4.7), (0.26, 5.5), (0.30, 6.5), (0.34, 8.1)][..]),
    ] {
        let pounds = weight * density * data::main::AREA * tip * tip / G0 / LB;
        for &(ratio, power) in measured {
            let h = settled(pounds, height, ratio * tip / KT, data::body::TEST_GEAR);
            let ours = h.power / (density * data::main::AREA * tip * tip * tip) * 1e4;
            row(&format!("power coefficient x 10^4, weight {weight}, {:.0} kt", ratio * tip / KT), ours, &format!("{power:.1}"));
            worst = worst.max((ours / power - 1.0).abs());
        }
    }
    assert!(worst < 0.14, "power in level flight is out by {worst}");

    let light = settled(16_638.0, 0.0, 145.0, data::body::TEST_GEAR);
    let nose = to_deg(light.att.heading_pitch_bank().1);
    row("nose at 145 kt, degrees", nose, "-3.5 to -4.5");
    assert!((-6.0..-2.0).contains(&nose));

    // The hover.
    let hover = settled(17_432.0, 0.0, 0.0, 0.0);
    let ideal = (hover.mass() * G0) * (hover.mass() * G0 / (2.0 * 1.225 * data::main::AREA)).sqrt();
    row("shaft power to hover at 17,432 lb, sea level, hp", hover.power / data::HP, "none found");
    let merit = ideal / (hover.rotor.torque * hover.rotor.omega);
    row("figure of merit of the main rotor in that hover", merit, "0.65 to 0.75 for such rotors");
    assert!((0.62..0.76).contains(&merit));
    let high = settled(17_432.0, 11_125.0 * FT, 0.0, 0.0);
    row("power used of what there is, hover at 11,125 ft, standard day", high.power / high.available, "1.00, the published ceiling");
    assert!((0.85..1.02).contains(&(high.power / high.available)) && high.vel.y.abs() < 0.3);

    let up = climbing(17_432.0, 0.0, 0.0, 1.20);
    row("straight up on the gearbox's limit, sea level, ft/min", up.climb, "3,000 or more at 95 % power");
    assert!((2_300.0..4_500.0).contains(&up.climb));
    let hurry = climbing(22_000.0, 0.0, 75.0, 1.0);
    row("best climb at 22,000 lb, ft/min", hurry.climb, "2,020");
    assert!((1_500.0..3_000.0).contains(&hurry.climb), "{}", hurry.helo.rotor_speed());

    // Fastest level flight on 100 % torque.
    let fastest = (140..180).rev().step_by(2).map(f64::from).find(|kt| { let h = settled(17_432.0, 0.0, *kt, 0.0); h.broken.is_none() && h.vel.y.abs() < 0.3 && h.vel.z > (kt - 1.5) * KT });
    let fastest = fastest.expect("some speed");
    row("fastest level flight at 17,432 lb, sea level, kt", fastest, "155 cruise, 159 best");
    assert!((148.0..172.0).contains(&fastest));

    // Without engines.
    let glide = [50.0, 65.0, 80.0, 95.0, 110.0, 130.0].map(|kt| (kt, gliding(16_638.0, kt)));
    for (kt, (fall, rotor)) in glide {
        let slope = kt * KT / (fall * FT / 60.0);
        row(&format!("glide at {kt:.0} kt with the rotor at {:.0} %, ft/min", rotor * 100.0), fall, &format!("(goes {slope:.1} times as far as it falls)"));
    }
    let slowest = glide.iter().min_by(|a, b| a.1.0.total_cmp(&b.1.0)).unwrap().0;
    row("speed that comes down slowest, kt", slowest, "64 to 80");
    let furthest = glide.iter().max_by(|a, b| (a.0 / a.1.0).total_cmp(&(b.0 / b.1.0))).unwrap().0;
    row("speed that glides furthest, kt", furthest, "110");
    assert!((60.0..=80.0).contains(&slowest) && (95.0..=130.0).contains(&furthest));
    assert!(glide.iter().all(|g| (g.1.1 - 1.0).abs() < 0.03));
}
