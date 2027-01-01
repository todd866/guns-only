use guns_core::{V3, v3};
use guns_flight::{Atmosphere, helo::*};

fn run(mut h: Helo) -> (Helo, u64) {
    let mut hands = Hands::default();
    let mut digest = 0u64;
    let ground = |_: V3| Under::level(0.0);
    for tick in 0..7200 {
        let roll = match tick / 600 { 1 => 0.85, 2 => -0.85, _ => 0.0 };
        let ask = Ask { roll, cruise: (tick < 3000).then_some(51.5), ..Default::default() };
        h.step(&hands.sticks(&ask, &h, &ground), |_| V3::ZERO, &ground, None);
        for x in [h.pos.x, h.pos.y, h.pos.z, h.power, h.rotor.omega, h.rates.x] {
            digest = digest.rotate_left(9) ^ x.to_bits();
        }
    }
    (h, digest)
}

fn start() -> Start {
    Start { pos: v3(0.0, 60.0, 0.0), vel: V3::FORWARD * 51.5, heading: 0.0, cargo: 0.0, fuel: 900.0, parked: false }
}

#[test]
fn recorded_medium_twin() {
    let (_, digest) = run(Helo::new(start(), V3::ZERO, Atmosphere::Standard));
    assert_eq!(digest, 16209761987974994511);
}

#[test]
fn river() {
    let (h, _) = run(Helo::of(&data::GUNSHIP, start(), V3::ZERO, Atmosphere::Standard));
    println!("{:?} {:?} {} {}", h.pos, h.vel, h.power, h.torque());
    assert!(h.broken.is_none() && h.vel.length() < 0.5 && (h.pos.y-60.0).abs() < 7.0);
}

#[test]
fn standard_day() {
    use guns_core::{DT, units::{KT, FT, to_deg}};
    let ground = |_: V3| Under::level(-500.0);
    let mut best = 0.0_f64;
    let climbs = (3..=10).map(|k| (0.0, f64::from(k)*10.0));
    for (height, knots) in climbs.chain([(0.0, 0.0), (3500.0, 0.0), (3700.0, 0.0), (0.0, 150.0), (0.0, 152.0)]) {
        let climb = knots > 0.0 && knots < 120.0;
        let start = Start { pos: V3::UP * height, vel: V3::FORWARD * (knots * KT), cargo: 573.0, ..start() };
        let mut h = Helo::of(&data::GUNSHIP, start, V3::ZERO, Atmosphere::Standard);
        let mut hands = Hands::default();
        let ask = Ask { cruise: Some(knots * KT), ..Default::default() };
        let mut lever = 0.0;
        // Over the last twenty seconds: past 145 knots the nose nods, and one moment of it says little.
        let (mut torque, mut speed) = (0.0, 0.0);
        for tick in 0..6000 {
            h.fuel = start.fuel;
            let mut s = hands.sticks(&ask, &h, &ground);
            if tick < 4320 {
                lever = s.collective;
            } else if climb {
                lever = (lever + 0.4 * (1.0 - h.torque()).min(h.rotor_speed() * 4.0 - 3.86) * DT).clamp(0.0, 1.0);
                s.collective = lever;
            }
            h.step(&s, |_| V3::ZERO, &ground, None);
            if tick >= 3600 {
                torque += h.torque() / 2400.0;
                speed += h.tas() / KT / 2400.0;
            }
        }
        let power = h.power;
        let level = h.clone();
        let mut s = h.servos;
        s.roll = 1.0;
        let mut peak = 0.0_f64;
        for _ in 0..120 {
            h.step(&s, |_| V3::ZERO, &ground, None);
            peak = peak.max(to_deg(h.rates.x));
        }
        let h = level;
        assert!(h.broken.is_none());
        if climb {
            best = best.max(h.vel.y * 60.0 / FT);
        } else {
            assert!((h.pos.y - height).abs() < 3.0 && (h.tas() / KT - knots).abs() < 2.0);
        }
        if knots == 152.0 {
            // As fast as it goes level: on the 97 percent at which the controls mind the gearbox, and no faster than asked.
            assert!((0.965..0.98).contains(&torque) && (149.0..152.0).contains(&speed), "{torque} {speed}");
        }
        if knots == 0.0 && height == 0.0 {
            assert!((1.45e6..1.62e6).contains(&power) && (110.0..135.0).contains(&peak));
        }
        println!("{height} {knots} {:.1} kt {:.0} ft/min {:.0} W {:.2} torque {:.1} roll {:.0} m", h.tas()/KT, h.vel.y*60.0/FT, power, power/data::GUNSHIP.full, peak, h.pos.y);
    }
    assert!((2520.0..3080.0).contains(&best));
}
