//! What a helicopter does that nothing else does.

use crate::*;
use guns_core::units::{FT, deg, to_deg};

fn easy(helo: &mut Helo, hands: &mut Hands, ask: &Ask, wind: V3) {
    let sticks = hands.sticks(ask, helo, &plain);
    helo.step(&sticks, |_| wind, &plain, None);
}

#[test]
fn hands_off_is_a_hover_even_in_gusts() {
    let mut helo = Helo::new(start(16_638.0, 15.0, 0.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let mut gusts = Gusts::new(v3(6.0, 0.0, 4.0), 3.0);
    let (mut far, mut high) = (0.0f64, 0.0f64);
    let mut from = V3::ZERO;
    for i in 0..ticks(90.0) {
        easy(&mut helo, &mut hands, &Ask::default(), gusts.blow());
        if i == ticks(20.0) {
            from = helo.pos;
        }
        if i > ticks(20.0) {
            far = far.max((helo.pos - from).flat().length());
            high = high.max((helo.pos.y - from.y).abs());
        }
    }
    assert!(helo.broken.is_none() && far < 2.5 && high < 1.5, "wandered {far:.1} m and {high:.1} m up or down");
}

#[test]
fn letting_go_at_speed_comes_to_a_hover() {
    let mut helo = Helo::new(start(16_638.0, 60.0, 80.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let ask = Ask { cruise: Some(80.0 * KT), ..Default::default() };
    (0..ticks(8.0)).for_each(|_| easy(&mut helo, &mut hands, &ask, V3::ZERO));
    let from = helo.pos;
    (0..ticks(35.0)).for_each(|_| easy(&mut helo, &mut hands, &Ask::default(), V3::ZERO));
    assert!(helo.vel.length() < 0.4, "{:?}", helo.vel);
    assert!((helo.pos.y - from.y).abs() < 6.0 && helo.pos.z - from.z < 450.0, "{:?} from {from:?}", helo.pos);
}

#[test]
fn full_stick_anywhere_in_easy_is_safe() {
    let mut random = Rng::stream(3, "guest", 0);
    for guest in 0..6 {
        let mut helo = parked();
        let mut hands = Hands::default();
        let mut ask = Ask::default();
        let (mut lean, mut torque) = (0.0f64, 0.0f64);
        for i in 0..ticks(100.0) {
            if i % 150 == 0 {
                let mut pick = || [-1.0, -0.5, 0.0, 0.0, 0.5, 1.0][random.below(6) as usize];
                ask = Ask { pitch: pick(), roll: pick(), yaw: pick(), climb: if i < 500 { 1.0 } else { pick() }, ..Default::default() };
            }
            easy(&mut helo, &mut hands, &ask, v3(5.0, 0.0, 0.0));
            trace(&helo, i as f64 * DT);
            assert!(helo.broken.is_none(), "guest {guest} broke it after {:.0} s: {:?} {:?} height {:.1} leaning {:?} going {:?} {ask:?}", i as f64 * DT, helo.broken, helo.touched, helo.height, helo.att.heading_pitch_bank(), helo.vel);
            let (_, p, b) = helo.att.heading_pitch_bank();
            lean = lean.max(p.abs()).max(b.abs());
            torque = torque.max(helo.torque() / helo.torque_limit());
        }
        assert!(to_deg(lean) < 45.0 && torque < 1.12, "leaned {:.0} degrees, torque {torque:.2}", to_deg(lean));
    }
}

fn hover_power(height: f64, knots: f64) -> f64 {
    let mut helo = Helo::new(start(16_638.0, height + STANDS, knots), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let ask = Ask { cruise: Some(knots * KT), ..Default::default() };
    // Into the wind over one place, so that the ground stays as far below.
    (0..ticks(40.0)).for_each(|_| easy(&mut helo, &mut hands, &ask, V3::ZERO));
    helo.power / data::HP
}

#[test]
fn the_ground_and_a_little_speed_both_help() {
    let (high, low) = (hover_power(40.0, 0.0), hover_power(1.5, 0.0));
    assert!(low < 0.90 * high && low > 0.65 * high, "{low:.0} near the ground, {high:.0} away from it");
    let (at_20, at_40, at_70) = (hover_power(40.0, 20.0), hover_power(40.0, 40.0), hover_power(40.0, 70.0));
    println!("hp: hover {high:.0}, by the ground {low:.0}, 20 kt {at_20:.0}, 40 kt {at_40:.0}, 70 kt {at_70:.0}");
    assert!(at_20 < 1.02 * high && at_40 < 0.75 * high && at_70 < at_40);
}

#[test]
fn sinking_into_its_own_wake_is_not_cured_with_power_but_by_flying_out() {
    let fall = |cure: &dyn Fn(f64) -> (f64, f64)| {
        let mut helo = Helo::new(start(16_638.0, 1_200.0, 0.0), V3::ZERO, Atmosphere::Standard);
        let mut hands = Hands::default();
        (0..ticks(10.0)).for_each(|_| easy(&mut helo, &mut hands, &Ask::default(), V3::ZERO));
        let hover = helo.servos.collective;
        let mut ring = 0.0f64;
        // Down on a lever well below the hover's until it is in it, straight down.
        let mut i = 0;
        while -helo.vel.y < 8.5 && i < ticks(20.0) {
            // Level, by an attitude a lesson holds: the pilot's own law holds nothing, and this is about the rotor.
            let ask = Ask { attitude: Some((-deg(22.0) * 0.012 * (0.0 - helo.vel.z), -deg(40.0) * 0.012 * helo.vel.x)), lever: hover - 0.17, ..Default::default() };
            easy(&mut helo, &mut hands, &ask, V3::ZERO);
            i += 1;
        }
        for i in 0..ticks(9.0) {
            let (lever, pitch) = cure(i as f64 * DT);
            let ask = Ask { attitude: Some((deg(22.0) * pitch, -deg(40.0) * 0.012 * helo.vel.x)), lever: hover + lever, ..Default::default() };
            easy(&mut helo, &mut hands, &ask, V3::ZERO);
            ring = ring.max(helo.rotor.ring);
        }
        (-helo.vel.y / FT * 60.0, ring)
    };
    let (level, deep) = fall(&|_| (0.0, 0.0));
    let (away, _) = fall(&|_| (0.0, -0.7));
    println!("sinking, ft/min: lever back at the hover {level:.0}, and flying out {away:.0}; wake {deep:.2}");
    assert!(deep > 0.5, "never got into it: {deep}");
    assert!(level > 700.0, "hover power alone stopped it: {level}");
    assert!(away < 0.5 * level, "flying out did not: {away}");
}

#[test]
fn too_fast_and_too_heavy_stalls_the_retreating_blade() {
    let stall = |pounds: f64, height: f64, g: f64| {
        let mut helo = Helo::new(start(pounds, height, 140.0), V3::ZERO, Atmosphere::Standard);
        let mut hands = Hands::default();
        let below = |_: V3| Under::level(-500.0);
        let mut most = 0.0f64;
        for i in 0..ticks(16.0) {
            let ask = Ask { cruise: Some(140.0 * KT), ..Default::default() };
            let mut sticks = hands.sticks(&ask, &helo, &below);
            if i > ticks(12.0) {
                sticks.pitch += 0.35 * g;
            }
            helo.step(&sticks, |_| V3::ZERO, &below, None);
            most = most.max(helo.rotor.stall);
        }
        most
    };
    let (easy, hard) = (stall(16_638.0, 0.0, 0.0), stall(21_500.0, 2_500.0, 1.0));
    assert!(easy < 0.03 && hard > 0.15, "{easy} {hard}");
}

#[test]
fn both_engines_fail_and_it_still_lands() {
    for (pounds, knots, height) in [(16_638.0, 80.0, 300.0), (16_638.0, 110.0, 200.0), (19_000.0, 60.0, 400.0)] {
        let mut helo = Helo::new(start(pounds, height, knots), V3::ZERO, Atmosphere::Standard);
        let mut hands = Hands::default();
        let ask = Ask { cruise: Some(knots * KT), ..Default::default() };
        let (mut hardest, mut touching, mut lowest) = (0.0f64, None, 9.0f64);
        for i in 0..ticks(90.0) {
            if i == ticks(5.0) {
                helo.engines = [false; 2];
            }
            easy(&mut helo, &mut hands, &ask, V3::ZERO);
            trace(&helo, i as f64 * DT);
            if let Some(t) = helo.touched {
                hardest = hardest.max(t.sink);
                touching.get_or_insert(helo.vel.z / KT);
            } else if touching.is_none() {
                lowest = lowest.min(helo.rotor_speed());
            }
        }
        let speed = touching.expect("it comes down");
        println!("{pounds:.0} lb from {knots:.0} kt: rotor never below {:.0} %, down at {speed:.0} kt and {hardest:.1} m/s", lowest * 100.0);
        assert!(helo.broken.is_none() && helo.standing() && helo.vel.length() < 0.2, "{:?} {:?}", helo.broken, helo.vel);
        // The manual allows 60 knots on the level, and 540 ft a minute.
        assert!(speed < 60.0 && hardest < 3.4, "{speed} {hardest}");
    }
}

#[test]
fn one_engine_is_enough_to_fly_away_on() {
    let mut helo = Helo::new(start(17_432.0, 60.0, 80.0), V3::ZERO, Atmosphere::Standard);
    let mut hands = Hands::default();
    let ask = Ask { cruise: Some(80.0 * KT), ..Default::default() };
    for i in 0..ticks(60.0) {
        helo.engines[0] = i < ticks(10.0);
        easy(&mut helo, &mut hands, &ask, V3::ZERO);
    }
    assert!(helo.height > 50.0 && helo.rotor_speed() > 0.98);
}

#[test]
fn it_stands_still_on_its_wheels() {
    let mut helo = parked();
    let mut hands = Hands::default();
    (0..ticks(5.0)).for_each(|_| easy(&mut helo, &mut hands, &Ask::default(), v3(8.0, 0.0, 3.0)));
    let from = helo.pos;
    (0..ticks(60.0)).for_each(|_| easy(&mut helo, &mut hands, &Ask::default(), v3(8.0, 0.0, 3.0)));
    assert!(helo.standing() && (helo.pos - from).length() < 0.05, "{:?}", helo.pos - from);
}

#[test]
fn the_same_flight_twice_is_the_same_to_the_last_bit() {
    let fly = || {
        let mut helo = parked();
        let mut hands = Hands::default();
        for i in 0..ticks(30.0) {
            let t = i as f64 * DT;
            let ask = Ask { climb: if t < 5.0 { 1.0 } else { 0.0 }, pitch: if t > 6.0 { -0.8 } else { 0.0 }, roll: if t > 15.0 { 0.6 } else { 0.0 }, ..Default::default() };
            easy(&mut helo, &mut hands, &ask, v3(4.0, 0.0, 1.0));
        }
        [helo.pos.x, helo.pos.y, helo.pos.z, helo.att.w, helo.rotor.inflow, helo.fuel].map(f64::to_bits)
    };
    assert_eq!(fly(), fly());
}
