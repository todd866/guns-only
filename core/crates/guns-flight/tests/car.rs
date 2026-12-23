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

/// Full power out of a bend brings the back round, more on what is loose, and letting go brings it back.
#[test]
fn the_back_steps_out_and_can_be_caught() {
    let gravel = |_: f64, _: f64| Footing { grip: 0.68, soft: 0.03, rough: 0.008, ..Footing::paved(0.0, V3::UP) };
    let snow = |_: f64, _: f64| Footing { grip: 0.34, soft: 0.04, rough: 0.004, ..Footing::paved(0.0, V3::UP) };
    type Under<'a> = &'a dyn Fn(f64, f64) -> Footing;
    for (name, under) in [("concrete", &flat as Under<'_>), ("gravel", &gravel), ("snow", &snow)] {
        for steer in [0.5, 1.0] {
            let mut car = Car::new(&PICKUP, [0.0; 2], 0.0, 0.0);
            let slide = |c: &Car| if c.vel.length() > 1.0 { to_deg(wrap_pi(c.att.forward().heading() - c.vel.heading())) } else { 0.0 };
            run(&mut car, 12.0, go(0.35, 0.0), under, |c| _ = c);
            let begins = car.speed();
            let mut all = Vec::new();
            let mut n = 0;
            run(&mut car, 4.0, go(1.0, steer), under, |c| {
                if n % 60 == 0 { all.push(slide(c).round()); }
                n += 1;
            });
            let most = all.iter().fold(0.0f64, |a, b| a.max(b.abs()));
            let mut after = Vec::new();
            n = 0;
            run(&mut car, 2.5, go(0.0, 0.0), under, |c| {
                if n % 60 == 0 { after.push(slide(c).round()); }
                n += 1;
            });
            println!("{name} at {steer}, from {begins:.0} m/s: {all:?} then {after:?}, {:.0} m/s", car.vel.length());
            assert!((15.0..50.0).contains(&most) && after.last().is_some_and(|a| a.abs() < 4.0), "{name} at {steer}");
        }
    }
}

/// Off a wall as high as itself, up one, and dropped on its roof: it ends on its wheels, and nothing sends it flying.
#[test]
fn it_always_comes_down_on_its_wheels() {
    let walls = |_: f64, z: f64| Footing::paved(if (20.0..40.0).contains(&z) { 1.2 } else { 0.0 }, V3::UP);
    for make in [&TUG, &PICKUP] {
        for (heading, steer, tilt) in [(0.0, 0.0, 0.0), (0.35, 0.3, 0.0), (0.0, 0.0, 3.0), (0.8, -1.0, 1.4)] {
            let mut car = Car::new(make, [0.0; 2], heading, if tilt > 0.0 { 1.5 } else { 0.0 });
            car.att = guns_core::Quat::from_heading_pitch_bank(heading, 0.0, tilt);
            let mut most = 0.0f64;
            run(&mut car, 7.0, go(1.0, steer), &walls, |c| most = most.max(c.vel.y.abs()));
            run(&mut car, 5.0, go(-1.0, 0.0), &walls, |_| ());
            println!("{} at {heading} with {steer}, tipped {tilt}: at most {most:.1} m/s up or down, ends leaning {:.1}, at {:.1} m/s", make.name, lean(&car), car.vel.length());
            assert!(most < 9.0 && lean(&car).abs() < 25.0 && car.vel.length() < 1.0);
        }
    }
}
