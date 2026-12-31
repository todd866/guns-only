//! Repeatable coast-road manoeuvres. The speed is in metres per second.
use guns_core::V3;
use guns_flight::car::{
    Car, Footing, Pedals,
    makes::{BUGGY, COUPE, KART, Make, PICKUP, RALLY, TOURER},
};

fn start(make: &'static Make, speed: f64) -> Car {
    let mut car = Car::new(make, [0.; 2], 0., 0.);
    for _ in 0..120 {
        car.step(&Pedals::default(), &|_, _| Footing::paved(0., V3::UP));
    }
    car.vel = V3::FORWARD * speed;
    car
}

fn stop(make: &'static Make, grip: f64, steer: f64) -> (f64, f64, f64) {
    let mut car = start(make, 25.);
    car.push = 1.;
    let start = car.pos;
    let mut peak: f64 = 0.;
    for _ in 0..720 {
        car.step(&Pedals { go: -1., steer, ..Default::default() }, &|_, _| Footing { grip, ..Footing::paved(0., V3::UP) });
        peak = peak.max(car.spin.y.abs());
        if car.vel.length() < 0.15 {
            break;
        }
    }
    assert!(car.vel.length() < 0.15);
    ((car.pos - start).flat().length(), car.pos.x - start.x, peak)
}

#[test]
fn emergency_braking_from_ninety() {
    for m in [&PICKUP, &TOURER, &RALLY, &COUPE, &BUGGY, &KART] {
        let (d, x, _) = stop(m, 1., 0.);
        let (wet, _, _) = stop(m, 0.905, 0.);
        let (_, swerve, spin) = stop(m, 1., 0.16);
        println!("{} dry {d:.2} wet {wet:.2} lateral {swerve:.2} peak yaw {spin:.2}", m.name);
        assert!(x.abs() < 0.01 && wet > d * 1.07);
        assert!((26.0..37.0).contains(&d), "unexpected stopping distance {d}");
        assert!(swerve > if m == &KART { 1.4 } else { 4.0 });
        assert!(spin < 0.45);
        let (_, left, _) = stop(m, 1., -0.16);
        assert!((left + swerve).abs() < 0.02, "left/right mismatch");
    }
}

#[test]
fn pressure_rises_then_releases_without_leaving_the_brakes_on() {
    let mut car = start(&PICKUP, 22.);
    car.push = 1.;
    for tick in 1..=10 {
        let speed = car.speed();
        car.step(&Pedals { go: -1., ..Default::default() }, &|_, _| Footing::paved(0., V3::UP));
        assert!(car.speed() < speed);
        if tick == 1 {
            assert!(car.pressure > 0.0 && car.pressure < 0.2);
        }
    }
    assert_eq!(car.pressure, 1.0);
    for _ in 0..6 {
        car.step(&Pedals::default(), &|_, _| Footing::paved(0., V3::UP));
    }
    assert_eq!(car.pressure, 0.0);
}

#[test]
fn unloaded_tyres_cannot_carry_cornering_force_over_a_crest() {
    let mut car = start(&COUPE, 21.);
    let input = Pedals { steer: 0.35, go: 0.3, ..Default::default() };
    for _ in 0..50 {
        car.step(&input, &|_, _| Footing::paved(0., V3::UP));
    }
    assert!(car.wheels.iter().any(|w| w.slip_angle.abs() > 0.01));
    car.step(&input, &|_, _| Footing::paved(-5., V3::UP));
    for w in car.wheels {
        assert_eq!((w.slip_angle, w.load, w.push), (0., 0., V3::ZERO));
    }
}

#[test]
fn a_brake_tap_cancels_drive_and_only_the_driven_axle_spins() {
    let mut car = start(&COUPE, 7.);
    let surface = |_, _| Footing { grip: 0.52, soft: 0.03, rough: 0., ..Footing::paved(0., V3::UP) };
    car.push = 1.;
    car.step(&Pedals { go: 1., ..Default::default() }, &surface);
    assert!(car.wheels[2].rolled > car.wheels[0].rolled * 1.15);
    car.step(&Pedals { go: -1., ..Default::default() }, &surface);
    let slowing = car.speed();
    for _ in 0..10 {
        car.step(&Pedals::default(), &surface);
        assert_eq!(car.push, 0.);
        assert!(car.speed() <= slowing);
    }
}

#[test]
fn two_wheels_on_the_shoulder() {
    for m in [&PICKUP, &TOURER, &RALLY, &COUPE, &BUGGY, &KART] {
        for hand in [-1., 1.] {
            let mut car = start(m, 25.);
            let from = car.pos;
            let mut yaw: f64 = 0.;
            let mut offset: f64 = 0.;
            for _ in 0..900 {
                car.step(&Pedals { go: -1., ..Default::default() }, &|x, _| {
                    let loose = x * hand > 0.;
                    Footing {
                        grip: if loose { 0.42 } else { 1. },
                        soft: if loose { 0.045 } else { 0.012 },
                        rough: 0.,
                        ..Footing::paved(0., V3::UP)
                    }
                });
                yaw = yaw.max(car.spin.y.abs());
                offset = offset.max((car.pos.x - from.x).abs());
                if car.vel.length() < 0.15 { break; }
            }
            let distance = (car.pos - from).flat().length();
            println!("{} side {hand}: stop {distance:.2} m, offset {offset:.2} m, yaw {yaw:.3}",m.name);
            assert!(car.vel.length() < 0.15);
            assert!(yaw < 0.16 && offset < 1.4, "{} yaw {yaw}, offset {offset}",m.name);
            assert!((35.0..52.0).contains(&distance), "{} stop {distance}",m.name);
        }
    }
}

#[test]
fn brake_pull_yields_to_the_driver_and_releases_back_on_the_road() {
    let road = |_: f64, _: f64| Footing { rough: 0., ..Footing::paved(0., V3::UP) };
    let brake = Pedals { go: -1., ..Default::default() };
    for make in [&COUPE, &KART] {
        let mut car = start(make, 25.);
        for _ in 0..24 {
            car.step(&brake, &|x,z| Footing { grip: if x < 0. { 0.42 } else { 1. }, ..road(x,z) });
        }
        assert!(car.steer < -0.005);
        // Remove only the last force reading in a second copy. Neither
        // control path should use it once the driver has taken over.
        for input in [
            Pedals { steer: 0.55, ..brake },
            Pedals { steer: -0.55, ..brake },
            Pedals { handbrake: true, ..brake },
            Pedals::default(),
        ] {
            let mut a = car.clone();
            let mut b = car.clone();
            for w in &mut b.wheels { w.push = V3::ZERO; }
            for _ in 0..30 {
                a.step(&input, &road);
                b.step(&input, &road);
                assert_eq!(a,b);
            }
        }
        let mut replay = car.clone();
        for _ in 0..120 {
            car.step(&brake, &road);
            replay.step(&brake, &road);
            assert_eq!(car,replay);
        }
        assert!(car.steer.abs() < 0.005 && car.spin.y.abs() < 0.02);
    }
}

#[test]
fn uneven_gravel_alone_does_not_trigger_road_assist() {
    let brake = Pedals { go: -1., ..Default::default() };
    let mut car = start(&RALLY, 21.);
    let gravel = |x: f64, _: f64| Footing {
        grip: if x < 0. { 0.68 } else { 0.42 },
        rough: 0.010,
        soft: 0.03,
        ..Footing::paved(0., V3::UP)
    };
    for _ in 0..60 {
        let mut reference = car.clone();
        for wheel in &mut reference.wheels { wheel.push = V3::ZERO; }
        reference.step(&brake, &gravel);
        car.step(&brake, &gravel);
        assert_eq!(car, reference);
    }
}

#[test]
fn asphalt_and_gravel_at_the_coast_road_edge() {
    for m in [&PICKUP, &TOURER, &RALLY, &COUPE, &BUGGY, &KART] {
        let mut car = start(m,25.);
        let from = car.pos;
        let mut offset: f64 = 0.;
        for _ in 0..720 {
            car.step(&Pedals { go: -1., ..Default::default() }, &|x,_| {
                let (grip, soft, rough) = if x > 0. { (0.62,0.05,0.02) } else { (1.,0.012,0.0015) };
                Footing { grip, soft, rough, ..Footing::paved(0.,V3::UP) }
            });
            offset = offset.max((car.pos.x - from.x).abs());
            if car.vel.length() < 0.15 { break; }
        }
        let distance = (car.pos - from).flat().length();
        println!("{} shoulder {distance:.2} m, drift {offset:.2} m", m.name);
        assert!(car.vel.length() < 0.15 && distance < 50. && offset < 1.5, "{} drift {offset}",m.name);
    }
}

#[test]
fn feathering_the_throttle_through_a_gravel_bend() {
    let gravel = |_, _| Footing { grip: 0.60, soft: 0.024, ..Footing::paved(0., V3::UP) };
    for steer in [-0.30, 0.30] {
        let mut entry = start(&RALLY, 20.);
        for _ in 0..36 {
            entry.step(&Pedals { steer, go: -0.25, ..Default::default() }, &gravel);
        }
        for _ in 0..8 {
            entry.step(&Pedals { steer, ..Default::default() }, &gravel);
        }
        let response = |go| {
            let mut car = entry.clone();
            car.push = go;
            car.step(&Pedals { steer, go, ..Default::default() }, &gravel);
            let delta = (car.vel - entry.vel) * 120.;
            (delta.dot(entry.att.forward()), (car.spin.y - entry.spin.y) * 120.)
        };
        let mut prev = response(0.);
        let mut peak = (0.0_f64, 0.0_f64);
        for i in 1..=300 {
            let next = response(f64::from(i) / 1000.);
            peak.0 = peak.0.max((next.0 - prev.0).abs());
            peak.1 = peak.1.max((next.1 - prev.1).abs());
            prev = next;
        }
        eprintln!("steer {steer} peak step {peak:?}, coast {:?}, open {prev:?}", response(0.));
        assert!(response(0.).0 < -1. && prev.0 > 0.);
        assert!(peak.0 < 0.03 && peak.1 < 0.01);
    }
}

#[test]
fn light_throttle_can_still_crawl_in_both_directions() {
    for reverse in [false, true] {
        let mut car = start(&RALLY, 0.);
        let surface = |_, _| Footing::paved(0., V3::UP);
        let sign = if reverse { -1. } else { 1. };
        for _ in 0..360 {
            car.step(&Pedals { go: 0.05, reverse, ..Default::default() }, &surface);
        }
        assert!((0.5..1.).contains(&(sign * car.speed())));
        for _ in 0..240 {
            car.step(&Pedals::default(), &surface);
        }
        assert!(car.speed().abs() < 0.01);
    }
}

#[test]
fn trail_braking_has_no_step_at_the_coast_point() {
    // Repeat exactly the same instant on the way into a bend. Only the
    // pressure changes, so the motion of the car cannot hide a jump.
    for (grip,soft) in [(0.595,0.049),(0.76,0.022),(1.,0.012)] {
        for steer in [-0.48,0.48] {
            let road = |_,_| Footing { grip, soft, ..Footing::paved(0., V3::UP) };
            let mut entry = start(&RALLY, 22.);
            for _ in 0..42 {
                entry.step(&Pedals { steer, go: 0.40, ..Default::default() }, &road);
            }
            for _ in 0..18 {
                entry.step(&Pedals { steer, ..Default::default() }, &road);
            }
            let sample = |pressure: f64| {
                let mut c = entry.clone();
                c.pressure = pressure;
                c.step(&Pedals { go: -pressure, steer, ..Default::default() }, &road);
                c
            };
            let mut last = sample(0.);
            let mut peak = [0.0_f64;3];
            for i in 1..=250 {
                let next = sample(f64::from(i)/1000.);
                for (a,b) in last.wheels.iter().zip(&next.wheels) {
                    peak[0] = peak[0].max((a.rim_speed-b.rim_speed).abs());
                    peak[1] = peak[1].max((a.push-b.push).length());
                }
                peak[2] = peak[2].max((next.spin.y-last.spin.y).abs()*120.);
                last = next;
            }
            eprintln!("trail brake {grip} {steer}: peak tread, force and yaw steps {peak:?}");
            assert!(last.speed() < sample(0.).speed());
            assert!(peak[0] < 0.02 && peak[1] < 15. && peak[2] < 0.01);
        }
    }
}

#[test]
fn brake_feedback_follows_the_tread_and_releases_with_pressure() {
    let gravel = |_,_| Footing { grip: 0.66, soft: 0.03, ..Footing::paved(0.,V3::UP) };
    for direction in [-1.,1.] {
        let mut c = start(&RALLY, 25.*direction);
        let pedals = |go| Pedals { go, reverse: direction < 0., ..Default::default() };
        c.step(&pedals(0.),&gravel);
        assert!(c.wheels.iter().all(|w| w.slips < 0.01));
        for _ in 0..10 { c.step(&pedals(-1.),&gravel); }
        for w in &c.wheels {
            assert!((1.5..3.).contains(&w.slips));
            assert!(direction*w.rim_speed > 0.);
            assert!((w.rim_speed.abs()+w.slips-c.speed().abs()).abs() < 0.15);
        }
        for _ in 0..6 { c.step(&pedals(0.),&gravel); }
        assert!(c.wheels.iter().all(|w| w.slips < 0.01));
    }
}

#[test]
fn rear_grip_returns_with_the_rim_in_a_handbrake_turn() {
    for (name,grip,soft) in [("paved",1.,0.012),("gravel",0.58,0.048),("wet",0.42,0.056)] {
        let road = |_,_| Footing { grip, soft, rough: 0., ..Footing::paved(0.,V3::UP) };
        for side in [-1.,1.] {
            for pedal in [0.,0.55,-0.55] {
                let mut car = start(&RALLY,20.);
                let pull = Pedals { steer: side*0.57, handbrake:true, ..Default::default() };
                for _ in 0..38 { car.step(&pull,&road); }
                let lateral = |car: &Car| car.wheels[2..].iter().map(|w| w.push.dot(car.att.right())).sum::<f64>();
                let initial = lateral(&car);
                let yaw = car.spin.y;
                let mut prev = initial;
                let mut peak: f64 = 0.;
                assert!(yaw*side > 0.4 && initial*side > 120.);
                assert!(car.wheels[2..].iter().all(|w| w.rim_speed == 0. && w.landing));
                let mut recovered = 0;
                let mut first = 0.;
                for tick in 1..=180 {
                    let release = Pedals { steer: side*0.25, go:pedal, ..Default::default() };
                    car.step(&release,&road);
                    for w in &car.wheels[2..] {
                        let grip = w.load*RALLY.grip*RALLY.tail_grip*w.surface_grip;
                        assert!(w.push.length() <= 1.06*grip+1e-6);
                    }
                    let force = lateral(&car);
                    if tick == 1 { first = force; }
                    if tick <= 12 { peak = peak.max((force-prev).abs()); }
                    prev = force;
                    if car.wheels[2..].iter().all(|w| !w.landing) { recovered = tick; break; }
                }
                assert!((1..=144).contains(&recovered),"{name} {side} {pedal} ticks {recovered}");
                assert!((first-initial).abs() < 0.16*initial.abs());
                assert!(peak < 550. && first*side > 0.);
                println!("{name} {side} {pedal} yaw {yaw:.3} initial {initial:.1} first {first:.1} peak {peak:.1} ticks {recovered}");
            }
        }
    }
}

#[test]
fn sliding_broadside_through_zero_road_speed() {
    let road = |_,_| Footing { grip:0.58,soft:0.048,rough:0.,..Footing::paved(0.,V3::UP) };
    for side in [-1.,1.] {
        let mut prev = 0.;
        let mut worst: f64 = 0.;
        let mut step: f64 = 0.;
        let mut at = 0.;
        for k in -200..=200 {
            let v = f64::from(k)*0.01;
            let mut car = start(&RALLY,v);
            car.vel += car.att.right()*(14.*side);
            car.step(&Pedals { handbrake:true,..Default::default() },&road);
            let lateral = |c: &Car| c.wheels[2..].iter().map(|w| w.push.dot(c.att.right())).sum::<f64>();
            let initial = lateral(&car);
            car.step(&Pedals::default(),&road);
            let after = lateral(&car);
            if k > -200 && (after-prev).abs() > worst { worst = (after-prev).abs(); at = v; }
            step = step.max((after-initial).abs());
            prev = after;
        }
        assert!(worst < 8. && step < 200.,"{worst} N at {at} m/s, {step} N on release");
        println!("broadside {side} worst {worst:.2} N at {at} m/s step {step:.2}");
    }
}

#[test]
fn powering_out_with_two_tyres_on_the_shoulder() {
    for m in [&RALLY,&BUGGY,&TOURER,&COUPE,&PICKUP] {
        for hand in [-1.,1.] {
            for speed in [0.,12.] {
                let mut car = start(m,speed);
                let mut yaw = 0_f64;
                let mut spin = 0_f64;
                let mut dx = 0_f64;
                for _ in 0..120 {
                    car.step(&Pedals { go: 1., ..Default::default() },&|x,_| {
                        let loose = x*hand>0.;
                        Footing { grip: if loose { 0.42 } else { 1. }, soft: if loose { 0.045 } else { 0.012 },
                            rough: 0., ..Footing::paved(0.,V3::UP) }
                    });
                    yaw = yaw.max(car.spin.y.abs());
                    dx = dx.max(car.pos.x.abs());
                    spin += car.wheels.iter().map(|w| (w.rim_speed-car.speed()).max(0.)).sum::<f64>()/120.;
                }
                let gain = car.speed()-speed;
                if m.drives_front > 0. {
                    assert!(dx < 0.22 && yaw < 0.095 && spin < 1.6);
                    let minimum = if m == &BUGGY { 5.3 } else if m == &RALLY { 4.8 } else { 4.1 };
                    assert!(gain > minimum);
                } else {
                    assert!(gain > 2.3 && spin > 4. && yaw < 0.12);
                }
                println!("{} {hand} at {speed} gain {:.3} lateral {dx:.3} yaw {yaw:.3} spin {spin:.3}",m.name,car.speed()-speed);
            }
        }
    }
}

#[test]
fn leaving_a_loose_patch_one_axle_at_a_time() {
    for m in [&RALLY,&TOURER,&BUGGY] {
        for loose_end in [-1.,1.] {
            let mut car = start(m,0.);
            let mut spin = 0.;
            let mut launch = 0.;
            for i in 0..90 {
                car.step(&Pedals { go: 1., ..Default::default() },&|_,z| {
                    let loose = z*loose_end > 0.;
                    Footing { grip: if loose { 0.33 } else { 1. }, soft: if loose { 0.042 } else { 0.012 },
                        rough: 0., ..Footing::paved(0.,V3::UP) }
                });
                spin += car.wheels.iter().map(|w| (w.rim_speed-car.speed()).max(0.)).sum::<f64>()/90.;
                if i == 59 { launch = car.speed(); }
            }
            println!("{} loose end {loose_end} launch {launch:.3} gain {:.3} spin {spin:.3}",m.name,car.speed());
            assert!(car.pos.x.abs()<0.001);
            if m == &RALLY {
                assert!(launch > if loose_end < 0. { 2.50 } else { 2.80 });
                assert!(spin < 5.);
            } else if m == &TOURER {
                assert!(launch > 2.3 && spin < 0.15);
            } else {
                assert!(launch > 2.55 && spin < 4.5);
            }
        }
    }
}

#[test]
fn a_powered_crossing_keeps_steering_and_releases_the_cut_on_exit() {
    // A damp strip crosses the car diagonally. Both axles enter and
    // leave it one wheel at a time, in either direction of travel.
    for direction in [-1.,1.] {
        for hand in [-1.,1.] {
            let mut car = start(&RALLY,4.*direction);
            let pedals = Pedals { go:1., reverse:direction<0., ..Default::default() };
            let mut crossed = false;
            let mut yaw = 0_f64;
            let mut greatest = 0_f64;
            let mut previous = 0.;
            let mut clear = 0;
            for tick in 0..300 {
                car.step_on(&pedals,&|x,z| {
                    let depth = ((z*direction+x*hand-7.).abs()-2.).clamp(0.,1.);
                    (Footing { grip: 0.34+0.66*depth, rough:0., soft:0.012,..Footing::paved(0.,V3::UP) },0.)
                });
                let wet = car.wheels.iter().filter(|w| w.surface_grip<0.99).count();
                if wet>0 && wet<4 { crossed = true; }
                if crossed && wet==0 { clear += 1; } else { clear = 0; }
                let force = car.wheels.iter().map(|w|w.push.dot(car.att.forward())).sum::<f64>();
                if tick>20 { greatest = greatest.max((force-previous).abs()); }
                previous = force;
                yaw = yaw.max(car.spin.y.abs());
                if clear == 12 { break; }
            }
            println!("cross {direction} {hand} yaw {yaw:.3} force step {greatest:.1} speed {:.2}",car.speed());
            assert_eq!(clear,12);
            assert!(yaw < 0.10 && direction*car.speed() > 6.);
            assert!(greatest < 0.05*RALLY.pull);
            // Once clear, the previous split must not leave an assist
            // latched or pull the wheel away from a deliberate turn.
            let mut left = car.clone();
            for _ in 0..24 {
                for (c,steer) in [(&mut left,-0.6),(&mut car,0.6)] {
                    c.step(&Pedals { steer,..pedals },&|_,_| Footing::paved(0.,V3::UP));
                }
            }
            assert!((car.spin.y-left.spin.y)*direction>0.2);
        }
    }
}

#[test]
fn overrun_follows_the_driven_axles_in_both_directions() {
    // Remove rolling resistance so the measured longitudinal force is
    // entirely driveline braking. Neither service brakes nor ABS are on.
    let mut errors = Vec::new();
    for make in [&RALLY,&COUPE,&KART,&BUGGY,&PICKUP,&TOURER] {
        for speed in [16.,-6.] {
            let mut c = start(make,speed);
            c.step(&Pedals { reverse:speed < 0., ..Default::default() },&|_,_| Footing {
                soft:0., ..Footing::paved(0.,V3::UP)
            });
            let drag = c.wheels.map(|w| -w.push.z*speed.signum());
            let total = drag.iter().sum::<f64>();
            let front = (drag[0]+drag[1])/total;
            eprintln!("{} {speed} m/s: overrun {total:.1} N front {front:.3}",make.name);
            let ratio = if make == &RALLY && speed > 0. {
                assert_eq!(c.gear_index(),Some(1));
                0.90+0.30*speed/18.5
            } else { 1. };
            assert!((total-make.weight*make.engine_brakes*ratio).abs()<0.01);
            // The settled body can still have sub-millinewton lateral scrub.
            assert!(drag.iter().all(|&f| f > -1e-4),"{drag:?}");
            if (front-make.drives_front).abs()>1e-6 { errors.push((make.name,speed,front)); }
        }
    }
    assert!(errors.is_empty(),"{errors:?}");
}

#[test]
fn overrun_in_a_bend_is_progressive() {
    for (grip,soft) in [(0.68,0.03),(1.,0.012)] {
        let road = |_,_| Footing { grip, soft, ..Footing::paved(0.,V3::UP) };
        for steer in [-0.42,0.42] {
            let mut entry = start(&RALLY,19.);
            for _ in 0..54 {
                entry.step(&Pedals { go:0.42,steer,..Default::default() },&road);
            }
            let [lift,hold] = [0.,0.42].map(|go| {
                let mut c = entry.clone();
                let mut last = c.wheels.iter().map(|w| w.push.dot(c.att.forward())).sum::<f64>();
                let mut peak = 0_f64;
                for _ in 0..96 {
                    c.step(&Pedals { go,steer,..Default::default() },&road);
                    let along = c.wheels.iter().map(|w| w.push.dot(c.att.forward())).sum::<f64>();
                    peak = peak.max((along-last).abs()/RALLY.weight);
                    last = along;
                }
                let yaw = (c.att.forward().heading()-entry.att.forward().heading())*steer.signum();
                eprintln!("grip {grip} steer {steer} go {go} peak {peak:.3} m/s² per tick yaw {yaw:.4} speed {:.3}",c.speed());
                assert!(peak < 0.65, "a sudden step as drive changes sign: {peak}");
                assert_eq!(c.push,go);
                (yaw,c.speed())
            });
            assert!(lift.0 > hold.0+0.1 && lift.1 < hold.1-2.);
            // A brush of the independent brake must still apply pressure
            // immediately without switching off the entire lift ramp.
            entry.push = 0.13;
            let sample = |brake| {
                let mut c = entry.clone();
                c.step(&Pedals { brake,steer,..Default::default() },&road);
                (c.push,c.pressure)
            };
            let [free,brush,firm] = [0.,0.001,0.45].map(sample);
            assert!((free.0-brush.0).abs()<0.0001 && brush.1==0.001);
            assert!(firm.0<brush.0 && firm.1>0.12);
        }
    }
}

#[test]
fn exit_brake_brush_does_not_kick_the_car_on_a_gravel_shoulder() {
    for hand in [-1.,1.] {
        let edge = |x:f64,_| Footing { grip: if x*hand > 0. { 0.32 } else { 1.0 }, ..Footing::paved(0.,V3::UP) };
        let mut entry = start(&RALLY,15.);
        let pedal = Pedals { go:1., steer:hand*0.12, ..Default::default() };
        for _ in 0..18 { entry.step(&pedal,&edge); }
        let sample = |brake| {
            let mut c = entry.clone();
            c.pressure = brake;
            c.step(&Pedals { brake,..pedal },&edge);
            let pull = c.wheels.iter().map(|w|w.push.dot(c.att.forward())).sum::<f64>();
            (pull,c.spin.dot(c.att.up()))
        };
        let (pull,yaw) = sample(0.);
        let (brush,rate) = sample(1e-7);
        println!("exit {hand} pull {pull:.2} brush {brush:.2} yaw delta {:.7}",rate-yaw);
        assert!((pull-brush).abs()<0.1 && (rate-yaw).abs()<1e-6);
        // Compare at the same chassis pose so load transfer over the
        // course of a stop cannot hide a step in the drive split.
        let mut last = pull;
        let mut peak = 0.0_f64;
        let mut rise = 0.0_f64;
        for i in 1..=100 {
            let (force,_) = sample(f64::from(i)/100.);
            peak = peak.max((force-last).abs());
            rise = rise.max(force-last);
            last = force;
        }
        println!("sweep {hand} largest step {peak:.2} rise {rise:.2} end {last:.2}");
        assert!(rise < 0.1 && peak < 200. && last < 0.);
    }
}

#[test]
fn exit_brake_rims_follow_residual_pressure() {
    let gravel = |_,_| Footing { grip:0.33, soft:0.02, ..Footing::paved(0.,V3::UP) };
    let mut entry = start(&RALLY,13.);
    let pedal = Pedals { go:1., ..Default::default() };
    for _ in 0..28 { entry.step(&pedal,&gravel); }
    for _ in 0..4 { entry.step(&Pedals { brake:0.36,..pedal },&gravel); }
    let mut brush = entry.clone();
    entry.step(&pedal,&gravel);
    brush.step(&Pedals { brake:1e-7,..pedal },&gravel);
    assert!(entry.pressure > 0. && entry.pressure == brush.pressure);
    let rims = |c:&Car| c.wheels.map(|w| w.rim_speed);
    println!("released {:?} barely touching {:?}",rims(&entry),rims(&brush));
    assert_eq!(rims(&entry),rims(&brush));
}

#[test]
fn exit_brake_winds_down_the_driven_tread_before_skidding() {
    let gravel = |_,_| Footing { grip:0.46, soft:0.02, ..Footing::paved(0.,V3::UP) };
    for way in [-1.,1.] {
        let mut c = start(&RALLY,6.*way);
        let pedal = Pedals { go:0.35, brake:0.9, reverse:way<0., ..Default::default() };
        c.pressure = pedal.brake;
        c.push = pedal.go;
        // Enter on a spinning axle and stay on the same gravel.
        for w in &mut c.wheels {
            w.rim_speed = 11.*way;
            w.loose = 1.;
            w.slips = 5.;
        }
        c.step(&pedal,&gravel);
        for w in &c.wheels {
            assert!(!w.landing && w.brake_slip == 0.);
            assert!((7.0..11.).contains(&(w.rim_speed*way)));
            assert!(w.push.z*way < 0. && w.slips > 1.);
        }
        for _ in 0..12 { c.step(&pedal,&gravel); }
        assert!(c.wheels.iter().all(|w| !w.landing && w.brake_slip > 0. && w.rim_speed*way > 0.));
    }
}

#[test]
fn rally_trail_brake_adds_deceleration_through_the_ratio_blend() {
    // Branch from identical suspension and clutch states so a changing road
    // speed or a bump cannot disguise an inversion in the pedal response.
    for speed in [10.,14.,19.,26.,36.] {
        let mut entry=start(&RALLY,speed);
        let road=|_,_| Footing { soft:0., ..Footing::paved(0.,V3::UP) };
        entry.step(&Pedals::default(),&road);
        let mut last=None;
        for level in 0..=40 {
            let mut c=entry.clone();
            let brake=f64::from(level)/100.;
            c.pressure=brake;
            c.step(&Pedals { brake,..Default::default() },&road);
            let drag=-c.wheels.iter().map(|w|w.push.z).sum::<f64>()/RALLY.weight;
            if let Some(previous)=last {
                let delta=drag-previous;
                assert!((0.05..0.16).contains(&delta),"{speed} m/s, brake {brake}, delta {delta}");
            }
            last=Some(drag);
        }
    }
}
