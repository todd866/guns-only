//! The tug and the truck, driven by numbers on flat and on sloping ground.

use guns_core::math::{TAU, wrap_pi};
use guns_core::units::to_deg;
use guns_core::{Rng, V3};
use guns_flight::car::makes::{PICKUP, TUG};
use guns_flight::car::{Car, Footing, Pedals};

fn flat(_: f64, _: f64) -> Footing {
    Footing::paved(0.0, V3::UP)
}
fn grass(_: f64, _: f64) -> Footing {
    Footing { grip: 0.55, soft: 0.06, rough: 0.03, ..Footing::paved(0.0, V3::UP) }
}

fn run(car: &mut Car, seconds: f64, pedals: Pedals, under: &dyn Fn(f64, f64) -> Footing, mut see: impl FnMut(&Car)) {
    for _ in 0..(seconds * 120.0) as usize {
        car.step(&pedals, under);
        see(car);
    }
}
fn go(go: f64, steer: f64) -> Pedals {
    Pedals { go, steer, ..Default::default() }
}
fn lean(car: &Car) -> f64 {
    to_deg(car.att.heading_pitch_bank().2)
}
fn nod(car: &Car) -> f64 {
    to_deg(car.att.heading_pitch_bank().1)
}

#[test]
fn they_stand_still_and_level() {
    for make in [&TUG, &PICKUP] {
        let mut car = Car::new(make, [3.0, 4.0], 1.0, 0.0);
        run(&mut car, 5.0, go(0.0, 0.0), &flat, |_| ());
        assert!(car.vel.length() < 1e-3 && car.floor().y.abs() < 0.03 && nod(&car).abs() < 1.5, "{}: {:?} {} {}", make.name, car.vel, car.floor().y, nod(&car));
        assert!((car.pos.x - 3.0).abs() < 0.01 && (car.pos.z - 4.0).abs() < 0.01);
    }
}

#[test]
fn how_they_go_and_stop() {
    for (make, sixty, longest) in [(&TUG, 7.0, 13.0), (&PICKUP, 6.0, 22.0)] {
        let mut car = Car::new(make, [0.0; 2], 0.0, 0.0);
        let (mut time, mut at_ten) = (0.0, None);
        let mut squat = 0.0f64;
        run(&mut car, 30.0, go(1.0, 0.0), &flat, |c| {
            time += 1.0 / 120.0;
            squat = squat.max(nod(c));
            if at_ten.is_none() && c.speed() > 0.8 * c.make.top_speed.min(20.0) {
                at_ten = Some(time);
            }
        });
        let top = car.speed();
        assert!(at_ten.is_some_and(|t| t < sixty), "{} {at_ten:?} top {top}", make.name);
        car.vel = car.vel.unit() * top.min(13.0);
        let from = car.pos.z;
        let mut dive = 0.0f64;
        run(&mut car, 6.0, go(-1.0, 0.0), &flat, |c| dive = dive.min(nod(c)));
        println!("{}: top {top:.1} m/s, there in {at_ten:?}, squats {squat:.1}, stops from {:.1} in {:.1} m, dives {dive:.1}", make.name, top.min(13.0), car.pos.z - from);
        assert!(car.vel.length() < 0.01 && car.pos.z - from < longest);
    }
}

/// How small a circle, how far it leans, and whether it holds.
#[test]
fn round_in_circles() {
    for make in [&TUG, &PICKUP] {
        for (lever, seconds) in [(0.12, 20.0), (0.5, 20.0), (1.0, 20.0)] {
            let mut car = Car::new(make, [0.0; 2], 0.0, 0.0);
            let (mut turned, mut was, mut far, mut most, mut slip, mut fast) = (0.0, 0.0, 0.0, 0.0f64, 0.0f64, 0.0);
            run(&mut car, seconds, go(lever, 1.0), &flat, |c| {
                let h = c.att.heading_pitch_bank().0;
                turned += wrap_pi(h - was);
                was = h;
                far += c.vel.length() / 120.0;
                most = most.max(lean(c).abs());
                slip = slip.max(to_deg(wrap_pi(c.vel.heading() - h)).abs() * f64::from(u8::from(c.vel.length() > 2.0)));
                fast = c.vel.length();
            });
            println!("{} at {lever}: {:.1} turns, circle {:.1} m across, {fast:.1} m/s, leans {most:.1}, slides {slip:.0} degrees", make.name, turned / TAU, 2.0 * far / turned);
            assert!(turned > TAU && most < 14.0);
        }
    }
}

#[test]
fn the_handbrake_brings_the_tail_round() {
    let mut car = Car::new(&PICKUP, [0.0; 2], 0.0, 0.0);
    run(&mut car, 4.0, go(0.7, 0.0), &flat, |_| ());
    let from = car.speed();
    run(&mut car, 1.3, Pedals { steer: 1.0, handbrake: true, ..Default::default() }, &flat, |_| ());
    let h = to_deg(car.att.heading_pitch_bank().0);
    println!("from {from:.1} m/s it comes round {h:.0} degrees");
    assert!(h > 60.0, "{h}");
}

#[test]
fn a_steep_street_does_not_carry_it_off() {
    let slope = |_: f64, z: f64| Footing::paved(z * 0.15, guns_core::v3(0.0, 1.0, -0.15).unit());
    for make in [&TUG, &PICKUP] {
        let mut car = Car::new(make, [0.0; 2], 0.3, 0.0);
        run(&mut car, 2.0, go(-1.0, 0.0), &slope, |_| ());
        let at = car.pos;
        run(&mut car, 10.0, go(-1.0, 0.0), &slope, |_| ());
        assert!((car.pos - at).length() < 0.15, "{} {}", make.name, (car.pos - at).length());
        run(&mut car, 6.0, go(1.0, 0.0), &slope, |_| ());
        assert!(car.speed() > 3.0, "{} climbs at {}", make.name, car.speed());
    }
}

/// Whatever anybody does with it for ten minutes, on grass and over kerbs, it stays on its wheels and in one piece.
#[test]
fn nobody_can_break_it() {
    for (make, seed) in [(&TUG, 1), (&TUG, 2), (&PICKUP, 3), (&PICKUP, 4)] {
        let kerbs = |x: f64, z: f64| Footing { height: if (x / 31.0).floor() as i64 % 2 == 0 { 0.12 } else { 0.0 }, ..if (z / 40.0).floor() as i64 % 2 == 0 { grass(x, z) } else { flat(x, z) } };
        let drive = || {
            let mut random = Rng::new(seed);
            let mut car = Car::new(make, [0.0; 2], 0.0, 0.0);
            let mut most = 0.0f64;
            for _ in 0..600 {
                let p = Pedals { steer: 2.4 * random.unit() - 1.2, go: 2.0 * random.unit() - 0.7, reverse: random.unit() < 0.1, handbrake: random.unit() < 0.15 };
                run(&mut car, 1.0, p, &kerbs, |c| most = most.max(lean(c).abs()));
                assert!(car.pos.is_finite() && car.pos.y > 0.2 && car.pos.y < 2.5 && car.vel.length() < 60.0, "{car:?}");
            }
            println!("{}: leaned {most:.0} degrees at the most", make.name);
            assert!(most < 40.0, "{most}");
            car
        };
        assert_eq!(drive(), drive());
    }
}
