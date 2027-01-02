use super::*;

const WINTER: Air = Air { wind: v3(2.0, 0.0, 1.0), cold: -12.0, drought: 0.3 };
const SUMMER: Air = Air { wind: v3(6.0, 0.0, 0.0), cold: 24.0, drought: 0.8 };
const SHED: House = House { at: V3::ZERO, heading: 0.4, length: 12.0, width: 8.0, height: 5.4 };

fn level(_: f64, _: f64) -> f64 {
    0.0
}

fn shed(air: Air) -> Fire {
    let mut f = Fire::new(7, air, Tuning::default());
    f.house(SHED);
    assert!(f.ignite(SHED.place(-5.4, 4.0, 0.8), 1.4) > 0);
    f
}

/// A slope that climbs to the north, with brush all over it.
fn slope(air: Air, degrees: f64, size: [f64; 2]) -> (Fire, impl Fn(f64, f64) -> f64 + Copy) {
    let rise = math::tan(degrees * math::PI / 180.0);
    let ground = move |_: f64, north: f64| north * rise;
    let mut f = Fire::new(11, air, Tuning { embers: 0.0, ..Tuning::default() });
    f.hillside([0.0, 0.0], 0.0, size, 12.0, ground, |_, _| Some(Fuel::Brush));
    (f, ground)
}

fn run(f: &mut Fire, seconds: f64) {
    for _ in 0..(seconds * 120.0) as u64 {
        f.step();
    }
}

/// How far it has come along a direction, metres.
fn front(f: &Fire, way: V3) -> f64 {
    f.cells().iter().filter(|c| c.flame > 0.0 || c.left < 0.98).map(|c| c.at.flat().dot(way)).fold(-1e9, f64::max)
}

/// Everything about it in one number.
fn sum(f: &Fire) -> u64 {
    f.cells().iter().flat_map(|c| [c.left, c.heat, c.flame, c.coals, c.wet, c.ice]).fold(f.caught as u64, |h, x| {
        (h ^ x.to_bits()).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(7)
    })
}

/// Somebody eager with a hose: walks to what burns nearest and holds the jet on it, looking up again every 0.8 s.
/// `above` is how far over the foot of the flame they aim. Gives the seconds until it was out, if it ever was.
fn fight(f: &mut Fire, arrives: f64, until: f64, above: f64, told: bool) -> Option<f64> {
    let (mut water, mut stands) = (Spray::new(3), v3(-18.0, 0.0, 12.0));
    let mut aim: Option<(V3, V3)> = None;
    for tick in 0..(until * 120.0) as u64 {
        let t = tick as f64 * DT;
        if t >= arrives {
            if tick.is_multiple_of(96) {
                aim = f.cells().iter().filter(|c| c.flame > 0.0)
                    .min_by(|a, b| (a.at - stands).length_sq().total_cmp(&(b.at - stands).length_sq())).map(|c| (c.at, c.face));
            }
            if let Some((at, face)) = aim {
                let to = at.flat() + face.flat().unit_or(v3(1.0, 0.0, 0.0)) * 11.0;
                stands += (to - stands).clamp_length(2.5 * DT);
                stands = stands.unit() * stands.length().max(13.0);
                let nozzle = stands + V3::UP * 1.4;
                let goal = at + V3::UP * above;
                let way = Jet::aim(nozzle, goal, V3::ZERO, f.air.wind, Stream::Hose).unwrap_or((goal - nozzle).unit());
                water.pour(&Jet::from_nozzle(nozzle, way, V3::ZERO, Stream::Hose), 0);
            }
        }
        water.step(f, level);
        f.step();
        if told && tick.is_multiple_of(1200) {
            println!("{t:5.0} s: {:3} burning, {:6.0} kW, lost {:4.1} %, {} caught", f.burning(), f.power(), 100.0 * f.lost(), f.caught);
        }
        if t > arrives && f.quiet() > 8.0 {
            return Some(t - 8.0);
        }
    }
    None
}

#[test]
fn a_shed_left_alone_is_lost_but_not_at_once() {
    let mut f = shed(WINTER);
    for at in 1..=10 {
        run(&mut f, 30.0);
        println!("{:4} s: {:3} of {} burning, {:6.0} kW, lost {:4.1} %, {} fallen", at * 30, f.burning(), f.cells().len(), f.power(), 100.0 * f.lost(), f.fallen);
        if at == 1 {
            assert!(f.burning() < f.cells().len() / 6, "half a minute in it is still a corner");
        }
    }
    assert!(f.lost() > 0.6, "nobody came and it stands: {:.2} lost", f.lost());
}

#[test]
fn one_hose_at_the_foot_of_the_flames_saves_the_shed() {
    let mut f = shed(WINTER);
    let out = fight(&mut f, 45.0, 420.0, 0.0, true);
    println!("out after {out:?} s, lost {:.1} %", 100.0 * f.lost());
    // Every flame is down after about three and a half minutes, and then one has to look for coals.
    assert!(out.is_some_and(|s| (120.0..400.0).contains(&s)), "out after {out:?}");
    assert!(f.lost() < 0.25, "{:.2} lost", f.lost());
}

#[test]
fn a_hose_at_the_tips_of_the_flames_does_not() {
    let (mut low, mut high) = (shed(WINTER), shed(WINTER));
    fight(&mut low, 45.0, 200.0, 0.0, false);
    fight(&mut high, 45.0, 200.0, 4.5, false);
    println!("lost {:.1} % against {:.1} %", 100.0 * low.lost(), 100.0 * high.lost());
    assert!(high.burning() > 10 && high.lost() > low.lost() * 1.8);
}

#[test]
fn coals_that_were_only_splashed_come_back_and_soaked_ones_do_not() {
    for (litres, comes_back) in [(4.2, true), (24.0, false)] {
        let mut f = Fire::new(1, SUMMER, Tuning::default());
        f.house(SHED);
        f.ignite(SHED.place(-5.4, 4.0, 0.8), 1.4);
        run(&mut f, 40.0);
        for i in 0..f.cells.len() {
            f.douse(i, litres);
        }
        assert_eq!(f.burning(), 0, "{litres} litres on a square metre put the flames out");
        run(&mut f, 150.0);
        assert_eq!(f.burning() > 0, comes_back, "{litres} litres");
        assert_eq!(f.quiet() > 60.0, !comes_back);
    }
}

#[test]
fn it_climbs_a_slope_twice_as_fast_for_every_ten_degrees_and_runs_with_the_wind() {
    let still = Air { wind: V3::ZERO, ..SUMMER };
    let goes = |air: Air, degrees: f64, way: V3| {
        let (mut f, _) = slope(air, degrees, [480.0, 480.0]);
        f.ignite(V3::ZERO, 10.0);
        run(&mut f, 120.0);
        front(&f, way) / 120.0
    };
    let (flat, up, down) = (goes(still, 0.0, V3::FORWARD), goes(still, 15.0, V3::FORWARD), goes(still, 15.0, -V3::FORWARD));
    let (with, against) = (goes(SUMMER, 0.0, V3::RIGHT), goes(SUMMER, 0.0, -V3::RIGHT));
    println!("level {flat:.2} m/s, up 15 degrees {up:.2}, down {down:.2}; with a wind of 6 m/s {with:.2}, against {against:.2}");
    assert!(up > flat * 1.6 && flat > down);
    assert!(with > flat * 1.5 && against < flat);
    assert!((0.1..1.5).contains(&with), "one can still get ahead of it");
}

#[test]
fn a_wet_strip_ahead_of_it_holds_for_a_while() {
    let reaches = |wet: bool| {
        let (mut f, _) = slope(Air { wind: V3::ZERO, ..SUMMER }, 12.0, [360.0, 120.0]);
        f.ignite(v3(0.0, -25.0, -120.0), 30.0);
        if wet {
            for i in 0..f.cells.len() {
                if (-60.0..-30.0).contains(&f.cells[i].at.z) {
                    f.strike(f.cells[i].at, 3.0, 144.0 * 2.5, false);
                }
            }
        }
        run(&mut f, 150.0);
        front(&f, V3::FORWARD)
    };
    let (dry, wet) = (reaches(false), reaches(true));
    println!("dry it came to {dry:.0} m, wet to {wet:.0} m");
    assert!(dry > wet + 40.0 && wet < -25.0);
}

#[test]
fn water_that_runs_off_freezes_in_winter_and_dries_in_summer() {
    for (air, icy) in [(WINTER, true), (SUMMER, false)] {
        let mut f = Fire::new(5, air, Tuning::default());
        f.house(SHED);
        let mut water = Spray::new(9);
        for _ in 0..40 * 120 {
            water.pour(&Jet::from_nozzle(v3(-14.0, 1.4, 6.0), v3(14.0, 1.0, -6.0), V3::ZERO, Stream::Hose), 0);
            water.step(&mut f, level);
            f.step();
        }
        run(&mut f, 90.0);
        let slip = f.yard().unwrap().squares().map(|(at, ..)| f.slip(at)).fold(0.0, f64::max);
        let hung = f.cells().iter().map(|c| c.ice).fold(0.0, f64::max);
        println!("{:.0} degrees: slip {slip:.2}, {hung:.1} mm on the wall", air.cold);
        assert_eq!(slip > 0.7 && hung > 0.5, icy);
        assert!(icy || slip == 0.0 && hung == 0.0);
    }
}

#[test]
fn a_hand_line_reaches_across_a_street_and_the_cannon_across_a_square() {
    let throws = |stream: Stream| {
        let (mut f, mut water) = (Fire::new(1, Air { wind: V3::ZERO, ..WINTER }, Tuning::default()), Spray::new(2));
        let mut far: f64 = 0.0;
        for _ in 0..8 * 120 {
            water.pour(&Jet::from_nozzle(v3(0.0, 1.5, 0.0), v3(0.0, 0.55, 1.0), V3::ZERO, stream), 0);
            water.step(&mut f, level);
            far = water.splashes().iter().map(|s| s.at.z).fold(far, f64::max);
        }
        far
    };
    let (hose, cannon) = (throws(Stream::Hose), throws(Stream::Cannon));
    println!("hose {hose:.0} m, cannon {cannon:.0} m");
    assert!((26.0..42.0).contains(&hose) && (50.0..80.0).contains(&cannon));
    let push = Jet::from_nozzle(V3::ZERO, V3::FORWARD, V3::ZERO, Stream::Hose).push(V3::ZERO);
    assert!((push.z + 232.0).abs() < 1.0, "a hand line pushes back with {push:?} N");
}

#[test]
fn a_bucket_lands_ahead_of_where_it_was_let_go_and_puts_out_what_it_covers() {
    let (mut f, ground) = slope(Air { wind: V3::ZERO, ..SUMMER }, 0.0, [240.0, 240.0]);
    f.ignite(V3::ZERO, 12.0);
    run(&mut f, 12.0);
    let (before, mut water) = (f.burning(), Spray::new(4));
    water.drop(v3(0.0, 30.0, -30.0), v3(0.0, 0.0, 14.0), 1200.0, Stream::Bucket, 0);
    let mut landed = Vec::new();
    for _ in 0..6 * 120 {
        water.step(&mut f, ground);
        landed.extend(water.splashes().iter().filter(|s| s.age == 0.0).map(|s| s.at));
        f.step();
    }
    let middle = landed.iter().fold(V3::ZERO, |a, b| a + *b) * (1.0 / landed.len() as f64);
    println!("{} parcels about {middle:?}; {before} squares burnt, {} do now", landed.len(), f.burning());
    assert!(landed.len() == 18 && (-15.0..15.0).contains(&middle.z));
    assert!(f.burning() < before);
}

#[test]
fn hot_air_rises_over_it_and_nowhere_else() {
    let mut f = shed(Air { wind: V3::ZERO, ..WINTER });
    run(&mut f, 120.0);
    let over = (0..240).map(|_| { f.step(); f.updraught(v3(0.0, 20.0, 0.0)).y }).fold(0.0, f64::max);
    println!("{:.0} kW: {over:.1} m/s twenty metres up, {:.2} kW on a square metre at 12 m", f.power(), f.heat_at(v3(12.0, 1.5, 0.0)));
    assert!((3.0..16.0).contains(&over));
    assert_eq!(f.updraught(v3(60.0, 20.0, 0.0)), V3::ZERO);
    assert!(f.heat_at(v3(8.0, 1.5, 0.0)) > f.heat_at(v3(25.0, 1.5, 0.0)) * 3.0);
}

#[test]
fn embers_fly_ahead_on_a_dry_windy_day_and_can_be_seen_coming() {
    let mut f = Fire::new(21, Air { wind: v3(10.0, 0.0, 0.0), cold: 27.0, drought: 1.0 }, Tuning::default());
    f.hillside([0.0, 0.0], 0.0, [360.0, 600.0], 12.0, |_, _| 0.0, |_, _| Some(Fuel::Spruce));
    f.ignite(v3(-240.0, 0.0, 0.0), 40.0);
    let mut seen = 0;
    for _ in 0..90 * 120 {
        f.step();
        for e in f.embers().iter().filter(|e| e.left == f.age()) {
            seen += 1;
            assert!(e.lands > e.left + 200 && e.to.x > e.from.x + 15.0, "{e:?}");
        }
    }
    println!("{seen} embers in a minute and a half");
    assert!((1..40).contains(&seen));
}

#[test]
fn it_burns_the_same_twice_and_looking_at_it_changes_nothing() {
    let burn = |look: bool| {
        let mut f = shed(WINTER);
        let mut water = Spray::new(3);
        for tick in 0..90 * 120 {
            if tick > 3000 {
                for hand in 0..2 {
                    water.pour(&Jet::from_nozzle(v3(-12.0, 1.4, 4.0 + hand as f64), v3(8.0, 1.0, -2.0), V3::ZERO, Stream::Hose), hand);
                }
            }
            water.step(&mut f, level);
            f.step();
            if look {
                let mut puffs = Vec::new();
                f.puffs(60, level, &mut puffs);
                let drawn = f.flames(40).count() + f.glows(4).len() + f.patches().count() + puffs.len();
                assert!(f.flames(40).count() <= 40 && puffs.len() <= 60 && drawn > 0);
            }
        }
        sum(&f)
    };
    assert_eq!(burn(false), burn(true));
}

#[test]
#[ignore = "a measurement: run it alone, in release"]
fn what_it_costs() {
    // 1,600 patches, a third of them alight: what the largest fire on a hillside would ask of every tick.
    let (mut f, _) = slope(SUMMER, 10.0, [480.0, 480.0]);
    f.ignite(V3::ZERO, 60.0);
    run(&mut f, 60.0);
    let from = std::time::Instant::now();
    run(&mut f, 10.0);
    println!("{} patches, {} burning: {:.1} microseconds a tick", f.cells().len(), f.burning(), from.elapsed().as_secs_f64() * 1e6 / 1200.0);
}
