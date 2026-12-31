//! The tug and the truck, driven by numbers on flat and on sloping ground.

use guns_core::math::{TAU, wrap_pi};
use guns_core::units::to_deg;
use guns_core::{Rng, V3};
use guns_flight::car::makes::{PICKUP, RALLY, TUG};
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
                let p = Pedals { brake: 0., steer: 2.4 * random.unit() - 1.2, go: 2.0 * random.unit() - 0.7, reverse: random.unit() < 0.1, handbrake: random.unit() < 0.15 };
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

fn gravel(_: f64, _: f64) -> Footing {
    Footing { grip: 0.68, soft: 0.03, rough: 0.010, ..Footing::paved(0.0, V3::UP) }
}
/// Radius of the way it goes, metres, and how far it points into the bend from there, degrees.
fn way(car: &mut Car, seconds: f64, pedals: Pedals) -> (f64, f64) {
    let from = car.vel.heading();
    let (mut far, mut slides) = (0.0, 0.0);
    run(car, seconds, pedals, &gravel, |c| {
        far += c.vel.length() / 120.0;
        slides += to_deg(wrap_pi(c.att.forward().heading() - c.vel.heading())) / (120.0 * seconds);
    });
    (far / wrap_pi(car.vel.heading() - from).max(1e-3), slides)
}

/// On a loose road the feet steer as much as the hands do: this is what makes it worth driving.
#[test]
fn a_rally_car_is_steered_with_the_feet() {
    let mut car = Car::new(&RALLY, [0.0; 2], 0.0, 0.0);
    let mut sixty = 0.0;
    run(&mut car, 12.0, go(1.0, 0.0), &gravel, |c| if c.speed() < 26.8 { sixty += 1.0 / 120.0 });
    println!("sixty in {sixty:.1} s, {:.1} m/s after 12", car.speed());
    assert!((3.5..6.5).contains(&sixty), "{sixty}");
    car.vel = car.vel.unit() * 25.0;
    let from = car.pos.z;
    run(&mut car, 7.0, go(-1.0, 0.0), &gravel, |_| ());
    println!("stops from 25 m/s in {:.0} m", car.pos.z - from);
    assert!(car.pos.z - from < 62.0);

    for fast in [14.0, 18.0, 23.0] {
        let mut into = Car::new(&RALLY, [0.0; 2], 0.0, 0.0);
        run(&mut into, 1.0, go(0.0, 0.0), &gravel, |_| ());
        into.vel = into.att.forward() * fast;
        run(&mut into, 0.2, go(0.3, 0.0), &gravel, |_| ());
        let ((_, _), held) = (way(&mut into, 0.7, go(0.3, 0.55)), into.speed());
        let [lift, hold, power] = [0.0, 0.3, 1.0].map(|g| way(&mut into.clone(), 1.2, go(g, 0.55)));
        println!("{fast} m/s, {held:.1} at the turn: lifts {:.0} m {:.0} deg; holds {:.0} m {:.0} deg; power {:.0} m {:.0} deg", lift.0, lift.1, hold.0, hold.1, power.0, power.1);
        assert!(lift.0 < 0.92 * hold.0 && power.0 > 1.08 * hold.0, "lift {lift:?} hold {hold:?} power {power:?}");
        assert!(lift.1 > hold.1, "it does not turn in");
    }

    // Round a hairpin by the lever: nose round first, and then the way it goes.
    let mut car = Car::new(&RALLY, [0.0; 2], 0.0, 0.0);
    run(&mut car, 1.0, go(0.0, 0.0), &gravel, |_| ());
    car.vel = car.att.forward() * 13.0;
    run(&mut car, 0.15, go(0.0, 1.0), &gravel, |_| ());
    let mut turned = 0.0;
    let mut was = car.att.forward().heading();
    let mut see = |c: &Car| { let h = c.att.forward().heading(); turned += wrap_pi(h - was); was = h };
    run(&mut car, 1.1, Pedals { steer: 1.0, handbrake: true, ..Default::default() }, &gravel, &mut see);
    let (nose, went) = (to_deg(car.att.forward().heading()), to_deg(car.vel.heading()));
    run(&mut car, 1.6, go(1.0, 0.5), &gravel, &mut see);
    println!("handbrake: nose {nose:.0}, going {went:.0}; then turned {:.0} in all, going {:.1} m/s, {:.0} m wide", to_deg(turned), car.speed(), car.pos.x);
    assert!(nose > 65.0 && nose - went > 45.0 && to_deg(turned) > 100.0 && car.speed() > 5.0 && car.pos.x < 22.0);
}

/// Whatever is done with it, it is never past catching, never on its roof and never off into the sky.
#[test]
fn a_rally_car_can_be_caught() {
    let mut luck = Rng::new(9);
    let mut car = Car::new(&RALLY, [0.0; 2], 0.0, 0.0);
    let mut most = 0.0f64;
    for _ in 0..240 {
        let pedals = Pedals { brake: 0., steer: luck.unit() * 2.4 - 1.2, go: luck.unit() * 2.0 - 0.6, handbrake: luck.unit() > 0.8, reverse: false };
        run(&mut car, 0.6, pedals, &gravel, |c| most = most.max(lean(c).abs()));
        assert!(car.pos.is_finite() && car.floor().y.abs() < 1.0);
    }
    println!("leans {most:.0} at most");
    assert!(most < 25.0);
    // Hands off: straight again within two seconds.
    car.vel = car.att.forward() * 20.0 + car.att.right() * 9.0;
    run(&mut car, 2.0, go(0.2, 0.0), &gravel, |_| ());
    assert!(to_deg(wrap_pi(car.att.forward().heading() - car.vel.heading())).abs() < 6.0);
}

#[test]
fn all_four_patches_follow_a_banked_climb() {
    use guns_core::Quat;
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    for make in [&BUGGY, &RALLY, &PICKUP, &TOURER, &COUPE, &KART, &TUG] {
        for bank in [-0.31, 0.31] {
            let mut car = Car::new(make, [0.; 2], 0., 0.);
            car.att = Quat::from_heading_pitch_bank(0.4, 0.18, bank);
            let n = car.att.up();
            car.pos = n * make.high;
            car.vel = car.att.forward() * 16.;
            let plane = |x: f64, z: f64| Footing { rough: 0., ..Footing::paved(-(x*n.x + z*n.z)/n.y, n) };
            car.step(&Pedals::default(), &plane);
            let gap = car.wheels.iter().map(|w| w.at.dot(n).abs()).fold(0., f64::max);
            assert!(gap < 1e-7, "{} patch missed slope by {gap} m", make.name);
            assert!(car.wheels.iter().all(|w| w.load > 0.));
        }
    }
}

#[test]
fn the_tread_finds_narrow_grip_strips_on_banks_and_grades() {
    use guns_core::{Quat,v3};
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    use std::cell::Cell;
    for make in [&BUGGY, &RALLY, &PICKUP, &TOURER, &COUPE, &KART, &TUG] {
        for (pitch,bank) in [(0.,0.32),(0.,-0.32),(0.28,0.),(-0.28,0.)] {
            let mut car=Car::new(make,[0.;2],0.,0.);
            car.att=Quat::from_heading_pitch_bank(0.7,pitch,bank);
            let n=car.att.up();
            car.pos=n*make.high;
            let axis=if bank!=0. { car.att.right() } else { car.att.forward() };
            // One paved strip runs under the right wheels or across the front axle.
            let centre=if bank!=0. { make.track*0.5 } else { make.front };
            let calls=Cell::new(0);
            car.step_on(&Pedals::default(),&|x,z| {
                calls.set(calls.get()+1);
                let y=-(x*n.x+z*n.z)/n.y;
                let on=(v3(x,y,z).dot(axis)-centre).abs()<0.045;
                (Footing { rough:0., grip:if on {1.} else {0.56}, ..Footing::paved(y,n) },if on {0.} else {1.})
            });
            assert_eq!(calls.get(),10);
            for (i,w) in car.wheels.iter().enumerate() {
                let on=if bank!=0. { i%2==1 } else { i<2 };
                assert!(w.load>0. && w.at.dot(n).abs()<1e-7);
                assert_eq!(w.paved,on,"{} wheel {i} pitch {pitch} bank {bank}",make.name);
                assert_eq!(w.loose,if on {0.} else {1.});
            }
        }
    }
}

#[test]
fn a_banked_landing_crosses_the_loose_edge_once_per_tyre() {
    use guns_core::{Quat,v3};
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    for make in [&BUGGY, &RALLY, &PICKUP, &TOURER, &COUPE, &KART, &TUG] {
        for bank in [-0.19,0.19] {
            let mut car=Car::new(make,[0.;2],0.,0.);
            car.att=Quat::from_heading_pitch_bank(0.25,-0.12,bank);
            let n=car.att.up();
            let forward=car.att.forward();
            car.pos=n*(make.high+0.22);
            car.vel=forward*14.;
            let mut entered=[false;4];
            let mut landed=[false;4];
            let mut error=0_f64;
            // Smooth plane, abrupt change of material across the road.
            for _ in 0..125 {
                car.step_on(&Pedals::default(),&|x,z| {
                    let y=-(x*n.x+z*n.z)/n.y;
                    let loose=v3(x,y,z).dot(forward)>8.;
                    (Footing { rough:0., grip:if loose {0.65} else {1.}, ..Footing::paved(y,n) },if loose {1.} else {0.})
                });
                for (i,w) in car.wheels.iter().enumerate() {
                    if w.load<=0. { continue; }
                    let past=w.at.dot(forward)-8.;
                    assert!(w.at.dot(n).abs()<1e-7);
                    if !landed[i] { assert!(w.paved); landed[i]=true; }
                    if !w.paved { entered[i]=true; }
                    assert!(!entered[i] || !w.paved);
                    // The force sample is one substep behind the final pose.
                    if (past>0.)==w.paved { error=error.max(past.abs()); }
                }
            }
            assert!(entered.into_iter().all(|yes|yes) && error<0.08,"{} error {error}",make.name);
        }
    }
}

#[test]
fn rolling_along_a_grade_does_not_pump_the_dampers() {
    // The body has not yet pitched to follow the grade. Compare a moving
    // buggy to the same pose at rest before the springs have time to settle.
    use guns_core::v3;
    use guns_flight::car::makes::BUGGY;
    for grade in [-0.05, 0.05] {
        let n = v3(0., 1., -grade).unit();
        let plane = |_, z| Footing { rough: 0., ..Footing::paved(z*grade, n) };
        let mut parked = Car::new(&BUGGY, [0.; 2], 0., 0.);
        let mut moving = parked.clone();
        moving.vel = v3(0., grade, 1.) * 20.;
        for car in [&mut parked, &mut moving] { car.step(&Pedals::default(), &plane); }
        let total = |c: &Car| c.wheels.iter().map(|w| w.load).sum::<f64>();
        let difference = (total(&moving) - total(&parked)).abs();
        assert!(difference < 0.01 * total(&parked), "grade {grade}, extra load {difference} N");
    }
}

#[test]
fn a_grazing_slope_does_not_jack_up_the_car() {
    use guns_core::v3;
    let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
    let n = v3(0., 1., -5.).unit();
    car.step(&Pedals::default(), &|_, z| Footing::paved(5.*z, n));
    for wheel in car.wheels {
        assert_eq!((wheel.press, wheel.load, wheel.push), (0., 0., V3::ZERO));
        assert!(wheel.at.length() < 3.);
    }
}

#[test]
fn wheelspin_contact_stays_under_the_moving_axle() {
    use guns_core::{Quat, v3};
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    for m in [&RALLY, &COUPE, &BUGGY, &PICKUP, &TOURER, &KART, &TUG] {
        let mut car = Car::new(m, [0.; 2], 0., 0.);
        car.att = Quat::from_heading_pitch_bank(0.42, 0.09, -0.12);
        let n = car.att.up();
        car.pos = n * m.high;
        car.vel = car.att.forward() * 25.;
        let plane = |x: f64, z: f64| Footing { rough: 0., ..Footing::paved(-(x*n.x + z*n.z)/n.y, n) };
        let mut worst: f64 = 0.;
        for tick in 0..100 {
            car.step(&go(0.18, 0.2), &plane);
            if tick == 60 {
                car.bump(car.pos, car.att.right(), 0.16, V3::ZERO);
            }
            for (i, w) in car.wheels.iter().enumerate() {
                let local = car.att.unrotate(w.at - car.pos);
                let anchor = v3(if i.is_multiple_of(2) { -0.5 } else { 0.5 } * m.track, local.y, if i<2 { m.front } else { -m.back });
                worst = worst.max((local-anchor).length());
                if w.load > 0. { assert!(w.at.dot(n).abs() < 1e-7); }
            }
            if tick == 0 { println!("{} at 90 km/h: axle error {worst:.9} m", m.name); }
            assert!(worst < 1e-7, "{} tick {tick}: {worst}", m.name);
        }
    }
}

#[test]
fn wheelspin_handbrake_holds_only_the_rear_in_flight() {
    let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
    car.vel = V3::FORWARD * 25.;
    car.step(&Pedals::default(), &flat);
    car.pos.y += 4.;
    let hold = Pedals { handbrake: true, ..Default::default() };
    run(&mut car, 0.2, hold, &flat, |_| ());
    let angle = car.wheels.map(|w| w.rolled);
    car.step(&hold, &flat);
    assert!(car.wheels.iter().all(|w| w.load == 0.));
    for (i, w) in car.wheels.iter().enumerate() {
        let delta = wrap_pi(w.rolled-angle[i]);
        if i<2 { assert!(delta>0.3); } else { assert_eq!(delta,0.); }
    }
}

#[test]
fn wheelspin_controls_pitch_without_airborne_thrust_and_lands_repeatably() {
    use guns_flight::car::makes::{BUGGY, COUPE};
    for make in [&BUGGY, &COUPE, &RALLY] {
        let mut takeoff = Car::new(make, [0.; 2], 0., 0.);
        takeoff.vel = V3::FORWARD * 18.;
        let strip = |_, _| Footing { rough: 0., ..flat(0., 0.) };
        takeoff.step(&Pedals::default(), &strip);
        // A common launch impulse. All three inputs must follow the same arc.
        takeoff.pos.y += 0.3;
        takeoff.vel.y = 4.5;
        let jump = |input| {
            let mut car = takeoff.clone();
            run(&mut car, 0.55, go(input, 0.), &strip, |c| {
                for w in c.wheels {
                    assert_eq!((w.load, w.slips, w.push), (0., 0., V3::ZERO));
                    assert!((0.0..=make.top_speed).contains(&w.rim_speed));
                }
            });
            car
        };
        let coast = jump(0.);
        let power = jump(1.);
        let brake = jump(-1.);
        println!("{} pitch degrees, power {:.2}, coast {:.2}, brake {:.2}", make.name, nod(&power), nod(&coast), nod(&brake));
        assert!(nod(&power) > nod(&coast)+1. && nod(&brake) < nod(&coast)-1.);
        assert!(brake.wheels.iter().all(|w| w.rim_speed == 0.));
        if make.drives_front == 0. {
            assert_eq!(power.wheels[0].rim_speed, coast.wheels[0].rim_speed);
            assert!(power.wheels[2].rim_speed > power.wheels[0].rim_speed);
        }
        for car in [power, brake] {
            assert_eq!((car.pos, car.vel), (coast.pos, coast.vel));
            let land = || {
                let mut c = car.clone();
                run(&mut c, 2.5, Pedals::default(), &strip, |c| {
                    assert!(nod(c).abs() < 22. && lean(c).abs() < 1.);
                });
                assert!(c.wheels.iter().all(|w| w.load > 0. && (w.rim_speed-c.speed()).abs() < 0.2));
                assert!(nod(&c).abs() < 1. && c.vel.y.abs() < 0.15);
                c
            };
            assert_eq!(land(), land());
        }
    }
}

#[test]
fn wheelspin_touchdown_spends_grip_and_recovers_more_slowly_on_gravel() {
    let recover = |grip| {
        let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
        car.vel = V3::FORWARD * 20.;
        let road = |_, _| Footing { grip, rough: 0., ..flat(0., 0.) };
        // Drop a locked set of wheels onto the same surface, brakes released.
        car.step(&Pedals::default(), &|_, _| Footing::paved(-5., V3::UP));
        assert!(car.wheels.iter().all(|w| w.landing && w.rim_speed == 0.));
        for tick in 1..=120 {
            car.step(&Pedals::default(), &road);
            for w in &car.wheels {
                assert!(w.rim_speed >= 0.);
                assert!(w.push.length() <= 1.085 * RALLY.grip * grip * (1. + w.loose * (RALLY.digs - 1.)) * w.load + 1e-6);
            }
            if tick == 1 {
                assert!(car.wheels.iter().all(|w| w.slips > 10. && w.rim_speed > 0. && w.rim_speed < 10.));
                assert!(car.speed() < 20.);
            }
            if car.wheels.iter().all(|w| !w.landing) {
                assert!(car.speed() > 17.);
                return tick;
            }
        }
        panic!("tyres still skidding after one second");
    };
    let (road, gravel) = (recover(1.), recover(0.48));
    println!("spin recovery from locked wheels, ticks on road {road}, loose {gravel}");
    assert!(gravel > road);
}

#[test]
fn wheelspin_a_small_crest_does_not_trigger_jump_control() {
    let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
    car.vel = V3::FORWARD * 19.;
    car.push = 1.;
    let drop = RALLY.reach + RALLY.radius - RALLY.hangs() + 0.012;
    car.step(&go(1., 0.), &|_, _| Footing { rough: 0., ..Footing::paved(-drop, V3::UP) });
    assert!(car.wheels.iter().all(|w| w.load == 0. && !w.landing));
    assert_eq!(car.spin, V3::ZERO);
}

#[test]
fn rack_correction_is_continuous_through_a_slow_slide() {
    for sign in [-1.,1.] {
        let correction = |speed:f64| {
            let mut c = Car::new(&RALLY,[0.;2],0.,0.);
            c.vel = V3::FORWARD * speed + V3::RIGHT * (sign*3.);
            c.steer = sign*0.2;
            c.step(&go(0.,0.),&gravel);
            sign*c.steer
        };
        assert!((correction(4.999)-correction(5.001)).abs() < 0.002);
        assert!(correction(1.)<0.2 && correction(-5.)<0.2);
        assert!(correction(7.)>0.2);
    }
}

#[test]
fn driven_gravel_tyres_keep_side_force_at_large_slip() {
    for sign in [-1.,1.] {
        let mut c = Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut c,1.,go(0.,0.),&gravel,|_|());
        c.vel = c.att.forward()*8. + c.att.right()*(sign*6.6);
        c.push = 1.;
        let mut measured = 0;
        for _ in 0..15 {
            c.step(&go(1.,sign),&gravel);
            for w in &c.wheels[2..] {
                if w.load < 500. { continue; }
                let side = -sign*w.push.dot(c.att.right());
                let drive = w.push.dot(c.att.forward());
                let peak = w.load * RALLY.grip * RALLY.digs * 0.68 * RALLY.tail_grip;
                assert!(w.push.length() <= 1.061*peak);
                if w.slip_angle.abs()>0.32 && drive>0.5*peak {
                    assert!(side>0.52*peak,"drive {drive} side {side} peak {peak}");
                    measured += 1;
                }
            }
        }
        assert!(measured>=4,"too few loaded contacts: {measured}");
    }
}

#[test]
fn brake_pull_across_the_tread() {
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    for make in [&PICKUP,&COUPE,&BUGGY,&RALLY,&TOURER,&KART] {
        let stop = |side: f64, loose: f64| {
            let mut car = Car::new(make,[0.,0.],0.,0.);
            let brake = go(-1.,0.);
            run(&mut car,1.,brake,&flat, |_| ());
            car.vel = V3::FORWARD * 30.;
            car.pressure = 0.;
            let mut peak = 0.0_f64;
            let mut drift = 0.0_f64;
            for _ in 0..900 {
                car.step_on(&brake,&|x,z| {
                    let mut patch = flat(x,z);
                    if x*side > 0. && (4.0..52.).contains(&z) {
                        patch.grip = 0.72;
                        (patch,loose)
                    } else { (patch,0.) }
                });
                peak = peak.max(car.spin.y.abs());
                drift = drift.max(car.pos.x.abs());
                if car.vel.length() < 0.25 { break }
            }
            assert!(car.vel.length() < 0.25 && (40.0..60.0).contains(&car.pos.z), "{}",make.name);
            assert!(peak < 0.15 && drift < 1., "{} side {side} loose {loose}: {peak} {drift}",make.name);
            (car.pos.x,peak,car.pos.z)
        };
        // Same friction on either side of the old half-tread threshold.
        // The first pass has a slick but fully paved contact, the last
        // has the same surface grip with the tyre's full gravel response.
        for side in [-1.,1.] {
            stop(side,0.);
            let (x,yaw,z) = stop(side,0.4999);
            let (u,spin,v) = stop(side,0.5001);
            assert!((x-u).abs() < 0.01 && (yaw-spin).abs() < 0.001 && (z-v).abs() < 0.02,
                "{} side {side}: offset {x} {u}, yaw {yaw} {spin}, distance {z} {v}",make.name);
            stop(side,1.);
        }
    }
}

#[test]
fn park_across_a_grade_then_pull_away() {
    use guns_flight::car::makes::{BUGGY, COUPE, KART, TOURER};
    let slope = |_: f64, z: f64| Footing::paved(z * 0.15, guns_core::v3(0.,1.,-0.15).unit());
    for make in [&TUG,&PICKUP,&RALLY,&TOURER,&COUPE,&BUGGY,&KART] {
        for h in [0., 0.7, 1.57, 3.4] {
            let mut car = Car::new(make,[0.;2],h,0.);
            run(&mut car,3.,go(-1.,0.),&slope,|_| ());
            let at = car.pos;
            run(&mut car,12.,go(-1.,0.55),&slope,|_| ());
            let slip = (car.pos-at).length();
            assert!(slip < 0.005,"{} h={h} moved {slip} m",make.name);
            run(&mut car,3.,go(1.,0.),&slope,|_| ());
            assert!(car.speed() > 2.,"{} h={h} stayed put",make.name);
        }
    }
}

#[test]
fn park_brake_yields_to_ice_and_releases_on_a_drop() {
    let hill = |_: f64, z: f64| Footing::paved(z*0.18,guns_core::v3(0.,1.,-0.18).unit());
    let ice = |x,z| Footing { grip: 0.04, ..hill(x,z) };
    let mut car = Car::new(&PICKUP,[0.;2],0.,0.);
    let brake = go(-1.,0.);
    run(&mut car,2.,brake,&hill,|_| ());
    assert!(car.wheels.iter().any(|w| w.shear.length() > 0.0001));
    let mut airborne = car.clone();
    airborne.pos.y += 2.;
    airborne.step(&brake,&hill);
    assert!(airborne.wheels.iter().all(|w| w.load == 0. && w.shear == V3::ZERO));
    for (pedals,road) in [(brake,&ice as &dyn Fn(f64,f64)->Footing),(go(-0.01,0.),&hill)] {
        let mut slide = car.clone();
        run(&mut slide,2.,pedals,road,|c| {
            assert!(c.wheels.iter().all(|w| w.shear.length()<0.005));
        });
        assert!(slide.speed() < -0.5 && slide.pos.z < car.pos.z-0.5,"{}",slide.speed());
        assert!(slide.wheels.iter().all(|w| w.shear == V3::ZERO));
    }
    run(&mut car,0.1,Pedals::default(),&hill,|_| ());
    assert!(car.speed()<0. && car.wheels.iter().all(|w| w.shear == V3::ZERO));
}

#[test]
fn park_from_speed_without_a_rebound() {
    let hill = |_: f64, z: f64| Footing::paved(z*0.12,guns_core::v3(0.,1.,-0.12).unit());
    for reverse in [false,true] {
        let mut car = Car::new(&RALLY,[0.;2],0.,0.);
        let brake = go(-1.,0.);
        run(&mut car,1.,brake,&hill,|_| ());
        let sign = if reverse { -1. } else { 1. };
        car.vel = car.att.forward()*(15.*sign);
        let mut min: f64=0.;
        let mut far = [f64::NEG_INFINITY;4];
        run(&mut car,4.,brake,&hill,|c| {
            min=min.min(c.speed()*sign);
            for (z,w) in far.iter_mut().zip(c.wheels) { *z=z.max(sign*w.at.z); }
        });
        // Body pitch unwinds at the stop. Check the rollback at the tread.
        assert!(min > -0.1,"{min}");
        for (z,w) in far.into_iter().zip(car.wheels) {
            assert!(z-sign*w.at.z < 0.005,"rollback {}",z-sign*w.at.z);
        }
        assert!(car.vel.length() < 0.001);
        let at = car.pos;
        run(&mut car,5.,Pedals { handbrake: true,..Default::default() },&hill,|_| ());
        assert!((car.pos-at).length() < 0.015,"{}",(car.pos-at).length());
        assert!(car.wheels[..2].iter().all(|w| w.shear.dot(car.att.forward()).abs() < 1e-8));
    }
}

#[test]
fn park_sideways_on_the_handbrake() {
    let hill = |_: f64, z: f64| Footing::paved(z*0.15,guns_core::v3(0.,1.,-0.15).unit());
    for make in [&PICKUP,&RALLY,&TUG] {
        let mut car = Car::new(make,[0.;2],guns_core::math::TAU/4.,0.);
        run(&mut car,2.,go(-1.,0.),&hill,|_| ());
        let hold = Pedals { handbrake: true,..Default::default() };
        run(&mut car,1.,hold,&hill,|_| ());
        let at = car.pos;
        run(&mut car,12.,hold,&hill,|_| ());
        assert!((car.pos-at).length()<0.005,"{} {}",make.name,(car.pos-at).length());
    }
}

#[test]
fn rally_rear_tyres_spin_back_up_after_a_handbrake_release() {
    let recover = |grip: f64, direction: f64, lateral: f64| {
        let under = |_, _| Footing { grip, rough: 0., ..flat(0.,0.) };
        let mut car = Car::new(&RALLY, [0.;2], 0., 0.);
        run(&mut car, 0.5, go(0.,0.), &under, |_| ());
        car.vel = V3::FORWARD * (direction * 20.);
        run(&mut car, 0.12, Pedals { handbrake: true, ..Default::default() }, &under, |_| ());
        assert!(car.wheels[2..].iter().all(|w| w.rim_speed == 0.));
        car.vel += car.att.right() * lateral;
        let start = car.speed().abs();
        for tick in 1..=120 {
            car.step(&go(0.,0.), &under);
            for w in &car.wheels[2..] {
                let peak = w.load * RALLY.grip * w.surface_grip * RALLY.tail_grip;
                assert!(w.push.length() <= 1.061 * peak + 1e-6);
                assert!(direction * w.rim_speed >= 0.);
                if tick == 1 {
                    assert!((0.01..8.).contains(&(direction * w.rim_speed)), "instant bite at {}", w.rim_speed);
                    assert!(w.slips > 10.);
                }
            }
            if car.wheels[2..].iter().all(|w| !w.landing) {
                assert!(car.speed().abs() < start && car.speed().abs() > start - 4.);
                return tick;
            }
        }
        panic!("rear axle failed to recover");
    };
    for direction in [-1.,1.] {
        let paved = recover(1., direction, 0.);
        let loose = recover(0.5, direction, 0.);
        let sideways = recover(0.5, direction, 4.);
        eprintln!("release at {direction}: paved {paved}, loose {loose}, sideways {sideways} ticks");
        assert!(paved < loose && loose < sideways);
    }
}

#[test]
fn a_fresh_car_has_four_contact_points_before_the_first_tick() {
    for make in [&RALLY, &PICKUP, &TUG] {
        let c = Car::new(make, [-36445.5, -8974.], 1.78, 423.);
        for (i,w) in c.wheels.iter().enumerate() {
            let side = if i%2 == 0 { -0.5 } else { 0.5 };
            let expected = c.place(side * make.track, 0., if i < 2 { make.front } else { -make.back });
            assert!((w.at - expected).length() < 1e-7);
            assert_eq!(w.load, 0.);
        }
    }
}

#[test]
fn tank_counter_rotates_on_the_spot_and_turns_under_power() {
    use guns_flight::car::makes::MORAINE;
    for hand in [-1.,1.] {
        let mut c = Car::new(&MORAINE,[0.,0.],0.,0.);
        run(&mut c, 1., go(0.,0.), &flat, |_| ());
        run(&mut c, 3., go(0.,hand), &flat, |_| ());
        eprintln!("pivot {:?} yaw {} spin {:?}",c.pos,c.att.forward().heading(),c.spin);
        assert!(hand*c.att.forward().heading() > 0.55);
        assert!(c.pos.flat().length() < 0.15);
        assert!(c.wheels[0].rim_speed*hand > 0. && c.wheels[1].rim_speed*hand < 0.);
        assert!(c.wheels.iter().all(|w| w.turned == 0.));
        run(&mut c, 1., go(-1.,0.), &flat, |_| ());
        assert!(c.spin.length() < 0.05);
        let start = c.pos;
        run(&mut c, 4., go(1.,0.), &gravel, |_| ());
        assert!(c.speed() > 7. && (c.pos-start).length() > 18.);
        let heading = c.att.forward().heading();
        run(&mut c, 2., go(0.6,hand), &gravel, |_| ());
        assert!(hand*wrap_pi(c.att.forward().heading()-heading) > 0.22);
        run(&mut c, 4., go(-1.,0.), &gravel, |_| ());
        assert!(c.speed().abs() < 0.3);
    }
}

#[test]
fn rally_crosses_one_wheel_gravel_ridges() {
    use guns_core::v3;
    use guns_flight::car::makes::BUGGY;
    for (make,limit,budget) in [(&RALLY,11,54),(&BUGGY,15,70)] {
        let mut total = 0;
        // A smooth ten-centimetre rise spanning just one wheel track.
        for speed in [12., 20., 28.] {
            for side in [-1., 1.] {
                let ridge = |x: f64, z: f64| {
                    let t = (z - 6.0) / 1.5;
                    let (height, grade) = if x * side > 0. && t.abs() < 1. {
                        (0.10 * guns_core::math::sq(1. - t*t), -0.40 * t * (1. - t*t) / 1.5)
                    } else { (0.,0.) };
                    Footing { height, normal: v3(0.,1.,-grade).unit(), grip: 0.68, soft: 0.03, rough: 0. }
                };
                let mut car = Car::new(make, [0.;2], 0., 0.);
                car.vel = car.att.forward() * speed;
                let mut peak: f64 = 0.;
                let mut roll: f64 = 0.;
                let mut kick: f64 = 0.;
                let mut lost = 0;
                run(&mut car, 1.8, go(0.,0.), &ridge, |c| {
                    peak = peak.max(c.wheels.iter().map(|w| w.load).fold(0., f64::max));
                    roll = roll.max(lean(c).abs());
                    kick = kick.max(c.vel.y.abs());
                    lost += c.wheels.iter().filter(|w| w.load < 1.).count();
                });
                total += lost;
                assert!(peak < 3.0 * make.weight * guns_core::math::G0 / 4. && roll < 1.80 && kick < 0.21);
                assert!(lost <= limit && car.pos.x.abs() < 0.040);
                assert!(lean(&car).abs() < 0.05 && car.wheels.iter().all(|w| w.load > 2000.));
                eprintln!("{} ridge {speed} {side} peak {peak:.1} roll {roll:.3} kick {kick:.3} lost {lost} drift {:.3} settled {:.3}",make.name,car.pos.x,lean(&car));
            }
        }
        assert!(total <= budget, "{} unloaded wheel samples: {total}",make.name);
    }
}

#[test]
fn rally_damper_catches_a_drop_before_the_floor() {
    let road = |_, _| Footing { rough: 0., ..flat(0., 0.) };
    for make in [&RALLY,&guns_flight::car::makes::BUGGY] {
        for height in [0.25, 0.50, 0.80] {
            let mut car = Car::new(make, [0.; 2], 0., 0.);
            let rest = car.pos.y;
            car.vel = V3::FORWARD * 22.;
            car.pos.y += height;
            let mut low = rest;
            let mut peak = 0_f64;
            let mut rebound: f64 = 0.;
            run(&mut car, 2., go(0.,0.), &road, |c| {
                low = low.min(c.pos.y);
                peak = peak.max(c.wheels.iter().map(|w| w.load).sum::<f64>() / (make.weight * guns_core::math::G0));
                rebound = rebound.max(c.vel.y);
            });
            assert!(low - 0.45 * make.high > 0.11 && rebound < 0.95 && peak < 4.10);
            assert!((car.pos.y - rest).abs() < 0.002 && car.vel.y.abs() < 0.01);
            assert!(car.wheels.iter().all(|w| w.landing_gap == 0.));
            eprintln!("{} drop {height} peak {peak:.2} clearance {:.4} rebound {rebound:.3} settled {:.4}", make.name, low - 0.45*make.high, car.pos.y-rest);
        }
    }
}

#[test]
fn rally_washboard_stays_in_contact_and_settles_on_the_exit() {
    let gravel = |_, _| Footing { rough: 0.013, grip: 0.65, soft: 0.034, ..flat(0., 0.) };
    let smooth = |_, _| Footing { rough: 0., ..flat(0., 0.) };
    for speed in [3., 6., 12., 18., 24., 30., 36., 42., 48.] {
        let mut car = Car::new(&RALLY, [0.; 2], 0., 0.);
        let mut peak = 0_f64;
        let mut light = f64::INFINITY;
        let mut heave = 0_f64;
        // Hold only forward speed. Leave pitch, roll and vertical motion
        // free to build up if the suspension excites a resonance.
        for _ in 0..600 {
            car.vel.z = speed;
            car.step(&Pedals::default(), &gravel);
            for wheel in car.wheels {
                light = light.min(wheel.load);
                peak = peak.max(wheel.load);
            }
            heave = heave.max(car.vel.y.abs());
        }
        eprintln!("washboard {speed} m/s, {light:.0}..{peak:.0} N, peak vertical {heave:.3} m/s");
        assert!(light > 300. && peak < 6700. && heave < 0.5);
        run(&mut car, 2., Pedals::default(), &smooth, |_| ());
        assert!(car.vel.y.abs() < 0.002 && lean(&car).abs() < 0.02);
    }
}

// Cross a deep rut on the brake and on power. The three tyres on the bank keep
// supporting the body while the fourth spins freely in free air.
#[test]
fn a_single_lifted_tyre_matches_the_road_gradually() {
    use guns_flight::car::makes::BUGGY;
    for m in [&RALLY, &BUGGY] {
        for corner in 0..4 {
            for pedal in [-1., 1.] {
                cross_rut(m,corner,pedal);
            }
        }
    }
}

fn cross_rut(m: &'static guns_flight::car::Make, corner: usize, pedal: f64) {
    let strip = |_, _| Footing { rough: 0., ..flat(0., 0.) };
    let mut car = Car::new(m,[0.;2],0.,0.);
    car.vel = V3::FORWARD * 22.;
    car.step(&Pedals::default(), &strip);
    car.push = pedal.max(0.);
    for tick in 0..15 {
        let centre = car.pos;
        let rut = |x: f64,z: f64| {
            let index = usize::from(x > centre.x) + 2*usize::from(z < centre.z);
            Footing { height: if index == corner { -0.6 } else { 0. }, ..strip(x,z) }
        };
        car.step(&go(if tick < 9 || pedal > 0. { pedal } else { 0. },0.),&rut);
        assert_eq!(car.wheels[corner].push,V3::ZERO);
        for (i,w) in car.wheels.iter().enumerate() {
            if i != corner {
                assert!(w.load > 0. && !w.landing);
                assert_eq!(w.landing_gap, 0.);
            } else {
                assert_eq!(w.landing_gap, 0.28);
            }
        }
    }
    let old = car.wheels[corner].rim_speed;
    assert!((old - car.speed()) * pedal > 6.);
    car.step(&Pedals::default(), &strip);
    let w = car.wheels[corner];
    eprintln!("{} {corner}: {old:.2} -> {:.2} m/s, load {:.0} N, slip {:.2}",m.name,w.rim_speed,w.load,w.slips);
    assert!(w.load > 0. && w.landing && w.slips > 4.);
    assert!((old - w.rim_speed)*pedal > 0. && (w.rim_speed-car.speed())*pedal > 3.);
    assert!(w.push.z * pedal > 0.);
    assert!(car.spin.y.abs() < 0.35);
    for _ in 0..60 { car.step(&Pedals::default(),&strip); }
    assert!(!car.wheels[corner].landing);
    assert_eq!(car.wheels[corner].landing_gap, 0.);
    assert!((car.wheels[corner].rim_speed-car.speed()).abs() < 0.5);
}

// A ditch along the inside edge takes first the front and then
// the rear wheel. The opening is shorter than either wheelbase.
#[test]
fn a_fixed_ditch_in_a_gravel_bend() {
    use guns_flight::car::makes::BUGGY;
    for m in [&RALLY,&BUGGY] {
        for side in [-1.,1.] {
            let mut car = Car::new(m,[0.;2],0.,0.);
            car.vel = V3::FORWARD * 18.;
            let inside = usize::from(side > 0.);
            let mut lifted = [false;4];
            let mut recovering = [false;4];
            let mut peak = 0_f64;
            let gravel = |x: f64,z: f64| {
                let height = if side*x > 0.3 && (3.0..5.0).contains(&z) { -0.48 } else { 0. };
                Footing { grip: 0.68, soft: 0.025, rough: 0., ..Footing::paved(height,V3::UP) }
            };
            for tick in 0..150 {
                car.step(&go(if tick < 45 { 0.7 } else { 0. }, side*0.24),&gravel);
                for (i,w) in car.wheels.iter().enumerate() {
                    lifted[i] |= w.load == 0. && w.landing;
                    recovering[i] |= w.load > 0. && w.landing;
                }
                peak = peak.max(car.spin.y.abs());
            }
            eprintln!("{} {side} lifted {lifted:?} recovering {recovering:?} yaw {peak:.2}",m.name);
            for i in 0..4 {
                assert_eq!(lifted[i], i%2 == inside);
                assert_eq!(recovering[i], i%2 == inside);
                assert!(!car.wheels[i].landing);
            }
            assert!(peak < 0.8 && car.speed() > 12. && car.spin.y*side > 0.);
        }
    }
}

// Hold power over a crest. At the second front rebound the rally tyre
// clears the washboard by less than the jump threshold. Repeat with
// the throttle cut and the service brake applied at that same instant.
#[test]
fn powered_landing_on_loose_ruts() {
    use guns_flight::car::makes::BUGGY;
    for make in [&RALLY,&BUGGY] {
        for (rough,cut) in [(0.,1.),(0.018,1.),(0.035,1.),(0.035,0.),(0.035,-0.7)] {
            let ground = |_,_| Footing { grip:0.56, soft:0.042, rough, ..flat(0.,0.) };
            let mut car = Car::new(make,[0.;2],0.,0.);
            car.vel = V3::FORWARD * 18.;
            car.step(&go(0.,0.),&ground);
            car.pos.y += 0.3;
            car.vel.y = 3.5;
            let mut first = None;
            let mut last = 0;
            let mut unloaded = false;
            let mut spike = 0_f64;
            for tick in 0..360 {
                let old = car.wheels;
                car.step(&go(if tick < 169 { 1. } else { cut },0.),&ground);
                if car.wheels.iter().any(|w| w.load > 0.) { first.get_or_insert(tick); }
                if first.is_none() { continue; }
                if car.wheels.iter().any(|w| w.landing) { last = tick; }
                for (w,before) in car.wheels.iter().zip(old) {
                    spike = spike.max((w.rim_speed - before.rim_speed).abs());
                    unloaded |= w.load == 0. && w.press > 0.;
                    assert!(w.push.length() <= 1.06 * make.grip * make.digs * 0.56 * w.load + 1e-5);
                }
            }
            println!("{} rough {rough} cut {cut} touchdown {first:?} last {last} peak {spike:.2} m/s",make.name);
            assert!((75..95).contains(&first.unwrap()) && last < 240);
            if rough > 0.03 { assert!(unloaded); }
            assert!(spike < 5. && car.vel.dot(car.att.right()).abs() < 0.5 && car.spin.y.abs() < 0.1);
            let speed = if cut > 0. { 26.0..32.0 } else if cut == 0. { 17.0..22.0 } else { 8.0..14.0 };
            assert!(speed.contains(&car.speed()));
        }
    }
}

#[test]
fn loose_tread_returns_stored_spin_in_either_direction() {
    for way in [-1.,1.] {
        let mut car = Car::new(&RALLY,[0.;2],0.,0.);
        car.vel = V3::FORWARD * (6.*way);
        let loose = |_,_| Footing { grip:0.58, soft:0.04, rough:0., ..flat(0.,0.) };
        let mut pedal = Pedals { reverse:way < 0., ..go(1.,0.) };
        car.step(&pedal,&loose);
        car.wheels[0].rim_speed = 16.*way;
        car.step(&pedal,&loose);
        let rolling = car.wheels[0].rim_speed*way;
        assert!((13.0..16.).contains(&rolling));
        for surface in [&loose as &dyn Fn(f64,f64)->Footing,&flat] {
            let mut c = car.clone();
            pedal.go = 0.;
            c.push = 0.;
            c.step(&pedal,surface);
            assert!(c.wheels[0].landing && c.wheels[0].push.z*way > 0.);
            assert!((rolling-4.0..rolling).contains(&(c.wheels[0].rim_speed*way)));
            run(&mut c,0.5,pedal,surface,|_| {});
            assert!(!c.wheels[0].landing && (c.wheels[0].rim_speed-c.speed()).abs() < 0.3);
        }
    }
}

#[test]
fn a_short_pull_slows_the_rims_before_they_lock() {
    for direction in [-1.,1.] {
        for surface in [flat, gravel, grass] {
            let mut c = Car::new(&RALLY, [0.;2], 0., 0.);
            run(&mut c, 0.5, go(0.,0.), &surface, |_| ());
            c.vel = c.att.forward()*(20.*direction);
            run(&mut c, 0.1, go(0.,0.), &surface, |_| ());
            let pull = Pedals { handbrake:true, ..Default::default() };
            let before = direction*c.wheels[2].rim_speed;
            let mut tap = c.clone();
            tap.step(&pull,&surface);
            let first = direction*tap.wheels[2].rim_speed;
            let mut ticks = 0;
            while ticks < 30 && c.wheels[2..].iter().any(|w| w.rim_speed != 0.) {
                let old = c.wheels.map(|w| w.rim_speed*direction);
                c.step(&pull,&surface);
                ticks += 1;
                for i in [2,3] {
                    let w = &c.wheels[i];
                    assert!((0.0..=old[i]).contains(&(direction*w.rim_speed)));
                    assert!(w.push.length() <= 1.061*w.load*w.surface_grip*RALLY.tail_grip);
                }
            }
            println!("lever at {direction} grip {}: {before:.2} -> {first:.2} m/s, lock {ticks} ticks",surface(0.,0.).grip);
            assert!((1.0..=320./120.+1e-6).contains(&(before-first)));
            assert!((7..=16).contains(&ticks));
            assert!(c.wheels[..2].iter().all(|w| direction*w.rim_speed > 17.));
            assert!(tap.wheels[2..].iter().all(|w| w.landing && w.slips < 4.));
            run(&mut tap,0.15,go(0.,0.),&surface,|_| ());
            assert!(tap.wheels[2..].iter().all(|w| !w.landing && (w.rim_speed-tap.speed()).abs()<0.1));
        }
    }
}

#[test]
fn a_gravel_turn_responds_to_the_length_of_the_pull() {
    for hand in [-1.,1.] {
        let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
        entry.vel = entry.att.forward()*17.;
        run(&mut entry,0.25,go(0.3,0.55*hand),&gravel,|_| ());
        let turn = |duration| {
            let mut car = entry.clone();
            let mut lock = 0;
            for tick in 0..48 {
                let pull = Pedals { handbrake:tick<duration, ..go(0.,0.55*hand) };
                car.step(&pull,&gravel);
                if car.wheels[2..].iter().all(|w| w.rim_speed==0.) { lock += 1; }
            }
            let nose = to_deg(wrap_pi(car.att.forward().heading()-entry.att.forward().heading()))*hand;
            let slide = to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()))*hand;
            run(&mut car,1.6,go(0.6,0.),&gravel,|_| ());
            let exit = to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading())).abs();
            println!("pull {hand} for {duration} ticks: nose {nose:.2} slide {slide:.2} locked {lock} exit {exit:.2}");
            (nose, slide, lock, exit)
        };
        let [coast,tap,flick,hold] = [0,3,12,30].map(turn);
        assert!(coast.0 < tap.0 && tap.0 < flick.0 && flick.0 < hold.0);
        assert!(tap.1 < flick.1 && flick.1 < hold.1);
        assert!(tap.2 == 0 && hold.2 > 10);
        assert!(tap.3 < 3. && flick.3 < 3. && hold.3 < 6.);
    }
}

#[test]
fn left_foot_balances_both_gravel_turns() {
    for hand in [-1.,1.] {
        let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
        entry.vel = entry.att.forward()*17.;
        run(&mut entry,0.25,go(0.48,0.45*hand),&gravel,|_| ());
        let turn = |brake| {
            let mut car = entry.clone();
            run(&mut car,0.55,Pedals { brake, ..go(0.48,0.45*hand) },&gravel,|_| ());
            let nose = to_deg(wrap_pi(car.att.forward().heading()-entry.att.forward().heading()))*hand;
            let speed = car.speed();
            let front = car.wheels[..2].iter().map(|w|w.load).sum::<f64>();
            println!("turn {hand} brake {brake} speed {speed:.3} front {front:.1} yaw {nose:.2}");
            assert_eq!(car.push,0.48);
            assert_eq!(car.pressure,brake);
            assert!(car.wheels.iter().all(|w| w.rim_speed > 0.));
            run(&mut car,0.1,go(0.48,0.),&gravel,|_| ());
            assert_eq!(car.pressure,0.);
            assert_eq!(car.push,0.48);
            (speed,front,nose)
        };
        let [power,brush,both] = [0.,0.24,0.48].map(turn);
        assert!(power.0 > brush.0 && brush.0 > both.0);
        assert!(power.1 < brush.1 && brush.1 < both.1);
        assert!(brush.2 > power.2 + 1.);
        assert!(both.0 < entry.speed());
    }
}

#[test]
fn left_foot_can_brake_the_front_while_the_rear_still_drives() {
    let mut car = Car::new(&RALLY,[0.;2],0.,0.);
    run(&mut car,0.5,go(0.,0.),&flat,|_| ());
    car.vel = car.att.forward()*17.;
    run(&mut car,0.3,Pedals { brake:0.40, ..go(0.48,0.) },&flat,|_| ());
    let force = car.wheels.map(|w| w.push.dot(car.att.forward()));
    println!("longitudinal forces {force:?}");
    assert!(force[..2].iter().all(|&f| f < -100.) && force[2..].iter().all(|&f| f > 100.));
    car.step(&go(-0.40,0.),&flat);
    assert_eq!((car.push,car.pressure),(0.,0.40));
}

#[test]
fn loose_exit_uses_the_loaded_tyre_without_losing_the_turn() {
    use guns_flight::car::{Make,makes::BUGGY};
    static OPEN_RALLY: Make = Make { locking:[0.;2], ..RALLY };
    static OPEN_BUGGY: Make = Make { locking:[0.;2], ..BUGGY };
    for (m,open) in [(&RALLY,&OPEN_RALLY),(&BUGGY,&OPEN_BUGGY)] {
        for hand in [-1.,1.] {
            let mut entry = Car::new(m,[0.;2],0.,0.);
            run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
            entry.vel = entry.att.forward()*17.;
            run(&mut entry,0.8,Pedals { brake:0.32, ..go(0.15,hand*0.52) },&gravel,|_| ());
            for power in [0.65,0.85,1.] {
                let exit = |make: &'static Make| {
                    let mut car = entry.clone();
                    car.make = make;
                    let mut spin = 0.;
                    let mut pull = 0.;
                    let inside = usize::from(hand > 0.);
                    for step in 0..180 {
                        let steer = (0.52 - step as f64/340.).max(0.);
                        car.step(&go(power,steer*hand),&gravel);
                        for axle in car.wheels.as_chunks::<2>().0 {
                            // The inside wheel should take the shorter line.
                            spin += (axle[inside].rim_speed-axle[1-inside].rim_speed).max(0.)/120.;
                            pull += axle[1-inside].push.dot(car.att.forward())/120.;
                        }
                    }
                    let yaw = hand*to_deg(wrap_pi(car.att.forward().heading()-entry.att.forward().heading()));
                    (spin,pull,yaw,car.speed())
                };
                let (spin,pull,yaw,speed) = exit(m);
                let (old,impulse,turn,v) = exit(open);
                println!("{} {hand} {power} spin {old:.3} to {spin:.3} pull {impulse:.2} to {pull:.2} yaw {turn:.2} to {yaw:.2} speed {v:.3} to {speed:.3}",m.name);
                assert!(spin < old && pull > impulse && speed > v);
                assert!((yaw-turn).abs() < 2.);
                if power >= 0.85 {
                    assert!(spin < 0.87*old && speed > v+0.1);
                }
            }
        }
    }
}

#[test]
fn power_after_a_short_pull_on_loose_gravel() {
    let road = |x,z| (gravel(x,z),1.);
    for hand in [-1.,1.] {
        for pull in [0,12,22] {
            let mut car = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { car.step_on(&Pedals::default(),&road); }
            car.vel = car.att.forward()*17.;
            let mut angles = Vec::new();
            for tick in 0..360 {
                let p = match tick {
                    0..30 => go(0.3,0.45*hand),
                    30..60 => Pedals { handbrake: tick < 30+pull, ..go(0.,0.45*hand) },
                    60..120 => go(0.74,0.13*hand),
                    120..145 => go(0.4,-0.26*hand),
                    _ => go(0.5,0.),
                };
                car.step_on(&p,&road);
                if [59,89,119,144,179,239,359].contains(&tick) {
                    angles.push(to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()))*hand);
                }
            }
            // End of the powered arc, then straight again after the catch.
            let arc = angles[2];
            let window = match pull { 0 => 0.0..9.0, 12 => 17.0..23.0, _ => 23.0..29.0 };
            assert!(window.contains(&arc), "hand {hand} pull {pull} slip {angles:.2?}");
            assert!(angles[5].abs() < 4. && angles[6].abs() < 1. && car.speed() > 19.);
            println!("hand {hand} pull {pull} slip {angles:.2?} exit {:.1}",car.speed());
        }
    }
}

#[test]
fn feed_power_back_into_a_gravel_bend_then_catch_the_slide() {
    let road = |x,z| (gravel(x,z),1.);
    for side in [-1.,1.] {
        for speed in [17.,21.,25.] {
            let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
            entry.vel = entry.att.forward()*speed;
            // Turn in on maintenance throttle, lift for 375 ms.
            for t in 0..135 {
                let go = if t<90 { 0.42 } else { 0. };
                let steer = if t<18 { 0. } else { side*0.65 };
                entry.step_on(&Pedals { go,steer,..Default::default() },&road);
            }
            let slip = |c:&Car| side*to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()));
            let exit = |power| {
                let mut car = entry.clone();
                let mut angle = 0.;
                for t in 0..360 {
                    let steer = side*match t { 0..120 => 0.65*0.55, 120..145 => -0.22, _ => 0. };
                    let go = if t<120 { power } else { 0.45 };
                    car.step_on(&Pedals { go,steer,..Default::default() },&road);
                    assert!(slip(&car).abs()<22.);
                    if t==119 { angle=slip(&car); }
                }
                assert!(slip(&car).abs()<2.);
                angle
            };
            let light = exit(0.42);
            for power in [0.80,1.] {
                let held = exit(power);
                assert!(held>9. && held>light+3.,"{speed} {side} {power}: {light} -> {held}");
            }
        }
    }
}

#[test]
fn balance_a_gravel_slide_at_neutral_lock() {
    for speed in [13.,17.,21.,25.] {
        for hand in [-1.,1.] {
            let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
            let road = |x,z| (gravel(x,z),1.);
            for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
            entry.vel = entry.att.forward()*speed;
            for t in 0..60 {
                let pedal = Pedals { handbrake:(30..42).contains(&t), ..go(if t<30 {0.3} else {0.},hand*0.45) };
                entry.step_on(&pedal,&road);
            }
            let slip = |c:&Car| hand*to_deg(wrap_pi(c.att.forward().heading()-c.vel.heading()));
            let mut arcs = Vec::new();
            for steer in [-0.22,0.,0.04,0.13] {
                let mut car = entry.clone();
                let mut trace = vec![slip(&car)];
                for tick in 0..300 {
                    let pedal = match tick {
                        0..60 => go(0.74,hand*steer),
                        60..85 => go(0.4,-0.26*hand),
                        _ => go(0.5,0.),
                    };
                    car.step_on(&pedal,&road);
                    let beta = slip(&car);
                    assert!((-8.0..26.0).contains(&beta),"{speed} {hand} {steer} tick {tick}: {beta}");
                    if [11,29,59,84,119,179,299].contains(&tick) { trace.push(beta); }
                }
                if hand>0. { println!("entry {speed} steer {steer} angles {trace:.2?}"); }
                assert!(trace[6].abs()<4. && trace[7].abs()<0.5);
                arcs.push(trace[3]);
            }
            // At half a second the slide must still respond to both
            // easing off the lock and deliberately steering out of it.
            assert!(arcs.windows(2).all(|a| a[1]-a[0]>1.),"{arcs:?}");
            assert!(arcs[1]-arcs[0]>3. && arcs[1]>if speed<15. {6.} else {12.},"{arcs:?}");
        }
    }
}

#[test]
fn carry_a_long_gravel_arc_then_unwind() {
    let road = |x,z| (gravel(x,z),1.);
    for speed in [13.,17.,21.,25.] {
        for hand in [-1.,1.] {
            let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
            for _ in 0..60 { entry.step_on(&Pedals::default(),&road); }
            entry.vel = entry.att.forward()*speed;
            for t in 0..60 {
                let pedal = Pedals { handbrake:(30..42).contains(&t), ..go(if t<30 {0.3} else {0.},hand*0.45) };
                entry.step_on(&pedal,&road);
            }
            // Branch from the same flick. Compare one and a half seconds
            // after releasing the lever, before the final unwind.
            let mut arcs = Vec::new();
            let mut exits = Vec::new();
            for (steer,power) in [(-0.14,0.74),(0.,0.74),(0.13,0.),(0.13,0.74),(0.22,0.74)] {
                let mut car = entry.clone();
                let mut angles = Vec::new();
                for t in 0..480 {
                    let p = match t {
                        0..60 => go(0.74,0.13*hand),
                        60..240 => go(power,steer*hand),
                        240..270 => go(0.32,-0.23*hand),
                        _ => go(0.44,0.),
                    };
                    car.step_on(&p,&road);
                    let angle = hand*to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()));
                    if [59,89,119,149,179,209,239,269,359,479].contains(&t) { angles.push(angle); }
                    assert!((-10.0..27.0).contains(&angle),"{speed} {hand} {steer} {power} tick {t}: {angle}");
                }
                println!("speed {speed} steer {steer} power {power} side {hand} slip {angles:.1?} exit {:.1}",car.speed());
                assert!(angles[8].abs()<3. && angles[9].abs()<0.5);
                exits.push(car.speed());
                arcs.push(angles[4]);
            }
            let [opposite,centre,lift,hold,deeper] = arcs[..] else { unreachable!() };
            assert!(opposite<centre && centre<hold && hold<deeper,"{arcs:?}");
            if speed>=17. {
                // Lift-off oversteer can briefly exceed the powered angle.
                // Require a bounded slide and a clear speed difference.
                assert!(hold>8. && deeper>11. && lift<hold-3.,"{arcs:?}");
                assert!(exits[3]>speed && exits[3]-exits[2]>4.,"{exits:?}");
            }
        }
    }
}

#[test]
fn electric_launch_recovery_and_hybrid_kickdown() {
    use guns_flight::car::makes::{ARC,FLUX,JADE};
    for make in [&ARC,&FLUX,&JADE] {
        let mut car = Car::new(make,[0.;2],0.,0.);
        for _ in 0..120 { car.step(&Pedals::default(),&flat); }
        car.charge = 0.7;
        for _ in 0..240 { car.step(&go(0.32,0.),&flat); }
        assert!(car.speed()>2. && car.charge<0.7 && car.combustion==0.);
        let mut full = car.clone();
        full.step(&go(1.,0.),&flat);
        assert!(full.combustion<0.05);
        for _ in 1..480 { full.step(&go(1.,0.),&flat); }
        println!("{} 4s kickdown {:.1} km/h, charge {:.6}, engine {}",make.name,full.speed()*3.6,full.charge,full.combustion);
        assert!(full.speed()>19. && full.charge<car.charge);
        assert_eq!(full.combustion,if std::ptr::eq(make,&JADE) { 1. } else { 0. });
        let before = (full.speed(),full.charge);
        for _ in 0..240 { full.step(&Pedals::default(),&flat); }
        assert!(full.speed()<before.0-2. && full.charge>before.1 && full.charge<0.7);
        let saved = full.charge;
        for _ in 0..120 { full.step(&Pedals { handbrake:true,..Default::default() },&flat); }
        assert_eq!(full.charge,saved);
        if std::ptr::eq(make,&JADE) {
            car.charge = 0.01;
            for _ in 0..120 { car.step(&go(0.32,0.),&flat); }
            assert_eq!(car.combustion,1.);
        }
    }
}

#[test]
fn rally_lift_sets_the_nose_before_a_gravel_hairpin() {
    for hand in [-1.,1.] {
        for speed in [10.,14.,19.,26.,36.] {
            let mut entry=Car::new(&RALLY,[0.;2],0.,0.);
            run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
            entry.vel=entry.att.forward()*speed;
            run(&mut entry,0.25,go(0.36,0.42*hand),&gravel,|_| ());
            let corner=|power| {
                let mut car=entry.clone();
                let mut front=0.;
                run(&mut car,0.55,go(power,0.42*hand),&gravel,|c| {
                    front+=(c.wheels[0].load+c.wheels[1].load)/66.;
                });
                let nose=to_deg(wrap_pi(car.att.forward().heading()-entry.att.forward().heading()))*hand;
                let exit=car.vel.length();
                run(&mut car,1.8,go(0.48,0.),&gravel,|_| ());
                let slip=to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading())).abs();
                (nose,front,exit,slip)
            };
            let (lift,hold)=(corner(0.),corner(0.36));
            println!("lift {hand} {speed} gear {:?} yaw {:.3}/{:.3} load {:.0}/{:.0} speed {:.3}/{:.3} exit slip {:.2}",entry.gear_index(),lift.0,hold.0,lift.1,hold.1,lift.2,hold.2,lift.3);
            assert!(lift.0>hold.0+1.5 && lift.1>hold.1+450. && lift.2<hold.2-1. && lift.3<1.);
        }
    }
}

#[test]
fn throttle_alone_can_rotate_hold_and_drive_out_of_a_gravel_bend() {
    // Same approach, steering, exit gate and catch. Only the right trigger
    // changes. A controlled arc must pay at the gate, not just look sideways.
    for hand in [-1.,1.] {
        let mut entry=Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
        entry.vel=entry.att.forward()*17.;
        let take=|power| {
            let mut car=entry.clone();
            let mut peak=0_f64;
            let mut held=0;
            let mut gate=None;
            for tick in 0..420 {
                let (steer,gas)=match tick {
                    0..90 => (0.45,power),
                    90..170 => (0.20,power),
                    170..192 => (-0.14,0.74),
                    _ => (0.,0.70),
                };
                car.step(&go(gas,hand*steer),&gravel);
                let angle=hand*to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()));
                peak=peak.max(angle);
                if (12.0..25.).contains(&angle) { held+=1; }
                if car.pos.z*0.82+hand*car.pos.x*0.572>=52. && gate.is_none() {
                    let x=hand*car.pos.x;
                    assert!((15.0..21.0).contains(&x),"missed gate at {x}");
                    gate=Some((tick,car.vel.length()));
                }
                if tick>=360 { assert!(angle.abs()<2.); }
            }
            let (tick,exit)=gate.unwrap();
            println!("arc {hand} power {power} peak {peak:.1} held {held} gate {tick} speed {exit:.2}");
            (peak,held,tick,exit)
        };
        let tidy=take(0.55);
        let arc=take(0.80);
        assert!(tidy.0<10. && (14.0..23.).contains(&arc.0) && arc.1>=80);
        assert!(arc.2+5<tidy.2 && arc.3>tidy.3+0.1);
    }
}

#[test]
fn full_lock_on_gravel_keeps_the_front_tyres_near_their_peak() {
    // Quarter circle at maintenance throttle. Bound the line as well as
    // scrub so simply opening the steering and running wide cannot pass.
    for hand in [-1.,1.] {
        let mut car = Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut car,0.5,go(0.,0.),&gravel,|_| ());
        car.vel = car.att.forward()*8.;
        let mut scrub = 0.;
        for _ in 0..240 {
            car.step(&Pedals { steer:hand, go:0.3, ..Default::default() },&gravel);
            let beyond = |i:usize| (-hand*car.wheels[i].slip_angle-0.25).max(0.);
            scrub += beyond(0).min(beyond(1))*guns_core::DT;
            if hand*car.att.forward().heading() >= TAU/4. { break; }
        }
        assert!(hand*car.att.forward().heading() >= TAU/4.);
        assert!((9.5..10.1).contains(&(hand*car.pos.x)) && (10.5..11.).contains(&car.pos.z));
        assert!(scrub<0.30 && car.speed()>8.35, "scrub {scrub}, speed {}",car.speed());
    }
}

#[test]
fn throttle_keeps_a_gravel_arc_alive_through_centre() {
    for hand in [-1.,1.] {
        let mut entry = Car::new(&RALLY,[0.;2],0.,0.);
        run(&mut entry,0.5,go(0.,0.),&gravel,|_| ());
        entry.vel = entry.att.forward()*17.;
        for _ in 0..90 { entry.step(&go(0.80,hand*0.45),&gravel); }
        let take = |gas,steer| {
            let mut car = entry.clone();
            let mut samples = [0.;3];
            for tick in 0..330 {
                let pedal = match tick {
                    0..120 => go(gas,hand*steer),
                    120..150 => go(0.50,-0.20*hand),
                    _ => go(0.70,0.),
                };
                car.step(&pedal,&gravel);
                let angle = hand*to_deg(wrap_pi(car.att.forward().heading()-car.vel.heading()));
                assert!((-9.0..18.).contains(&angle),"{hand} {gas} {steer} {tick} {angle}");
                if tick==59 { samples[0]=angle; }
                if tick==89 { samples[1]=angle; }
                if tick==329 { samples[2]=angle; }
            }
            assert!(samples[2].abs()<1.);
            samples
        };
        let centre = take(0.80,0.);
        let feed = take(0.80,0.06);
        let ease = take(0.55,0.);
        let catch = take(0.80,-0.12);
        println!("{hand} centre {centre:.2?} feed {feed:.2?} ease {ease:.2?} catch {catch:.2?}");
        assert!(centre[0]>9. && feed[1]>9. && feed[1]>centre[1]+4.);
        assert!(ease[0]<6. && catch[0]<5. && catch[1]<0.);
    }
}
