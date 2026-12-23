//! Driving about at Elmendorf and out of the gate, on the real ground and the real roads.

use guns_app::wheels::guest::{Guest, by_road};
use guns_app::wheels::under::Built;
use guns_app::wheels::{Wheels, Which};
use guns_app::{Land, Terrain};
use guns_core::Device;
use guns_core::math::sq;
use guns_core::units::to_deg;
use guns_render::guns_world::{Ground, Pack, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});
fn built() -> &'static Built {
    LAND.built().unwrap()
}

fn go(w: &mut Wheels, guest: &mut Guest, most: f64, mut see: impl FnMut(&Wheels)) -> f64 {
    let mut time = 0.0;
    while !(guest.is_there() && w.car.vel.length() < 0.1) && time < most {
        let input = guest.input(w);
        w.read(&input, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
        time += 1.0 / 60.0;
        see(w);
    }
    time
}

/// By road to the middle of Anchorage, on real streets: nowhere is there a step or a slope that a car cannot manage.
#[test]
fn from_the_ramp_to_the_city() {
    let places = by_road(&built().roads, [-35_230.0, -6_440.0], [-39_900.0, -10_250.0]);
    assert!(places.len() > 300, "{}", places.len());
    let way = guns_core::math::atan2(places[1][0] - places[0][0], places[1][1] - places[0][1]);
    let mut w = Wheels::at(Which::Truck, places[0], way, &*LAND);
    let mut guest = Guest::new(Device::Pad, places, 15.0);
    let (mut far, mut hits, mut jolts, mut was) = (0.0, Vec::new(), Vec::new(), w.car.vel);
    let time = go(&mut w, &mut guest, 1_500.0, |w| {
        far += w.car.vel.length() / 60.0;
        if w.knock.1 < 0.017 {
            hits.push((w.car.pos.x.round(), w.car.pos.z.round(), w.knock.0));
            let near = |s: &&guns_app::wheels::under::Solid| (s.at[0] - w.car.pos.x).abs().max((s.at[1] - w.car.pos.z).abs()) < 5.0 + s.half[0] + s.half[1];
            w.near.solids.iter().filter(near).for_each(|s| println!("  {s:?}"));
        }
        let up = (w.car.vel.y - was.y) * 60.0;
        if up.abs() > 14.0 {
            jolts.push((w.car.pos.x.round(), w.car.pos.z.round(), up.round()));
        }
        was = w.car.vel;
    });
    println!("{:.1} km in {:.0} s, at {:.0} {:.0}, there: {}", far / 1000.0, time, w.car.pos.x, w.car.pos.z, guest.is_there());
    println!("ran into something: {hits:?}\njolts: {jolts:?}");
    assert!(guest.is_there());
}

/// The whole of it again gives the same place to the last bit.
#[test]
fn the_same_hands_drive_the_same_way() {
    let drive = || {
        let mut w = Wheels::new(Which::Tug, &*LAND);
        let mut guest = Guest::new(Device::Keyboard, vec![[-35_260.0, -6_425.0], [-35_300.0, -6_440.0], [-35_260.0, -6_455.0], [-35_228.0, -6_440.0]], 6.0);
        go(&mut w, &mut guest, 60.0, |_| ());
        assert!(guest.is_there());
        println!("{:?} {:.0}", w.car.pos, to_deg(w.car.att.forward().heading()));
        w.car
    };
    assert_eq!(drive(), drive());
}

/// How the road itself runs, a metre at a time, for whoever mends the land. Prints the worst of it.
#[test]
#[ignore = "a survey, to be read"]
fn where_the_roads_are_rough() {
    use guns_app::wheels::under::Near;
    let to: Vec<[f64; 2]> = vec![[-40_500.0, -10_700.0], [-33_000.0, -11_000.0], [2_000.0, 32_000.0], [-52_000.0, -6_000.0], [-38_000.0, -20_000.0]];
    let from = [-35_230.0, -6_440.0];
    let mut told = std::collections::BTreeSet::new();
    for to in to {
        let places = by_road(&built().roads, from, to);
        let mut near = Near::default();
        let mut high = f64::NAN;
        let (mut last, mut far): (Vec<f64>, f64) = (Vec::new(), 0.0);
        for pair in places.windows(2) {
            let long = (sq(pair[1][0] - pair[0][0]) + sq(pair[1][1] - pair[0][1])).sqrt();
            for k in 0..(long / 0.5).ceil() as usize {
                let t = k as f64 * 0.5 / long;
                let at = [pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t];
                if high.is_nan() {
                    high = LAND.height(at[0], at[1]);
                }
                near.look(guns_core::v3(at[0], 0.0, at[1]), &*LAND);
                let f = near.footing(at, high, &*LAND, None);
                far += 0.5;
                let step = f.height - high;
                last.push(f.height);
                let n = last.len();
                let slope = if n > 20 { (last[n - 1] - last[n - 21]) / 10.0 } else { 0.0 };
                let bend = if n > 8 { (last[n - 1] - 2.0 * last[n - 5] + last[n - 9]) / 4.0 } else { 0.0 };
                let spot = |s: &str| format!("{s} at {:.0} {:.0}", (at[0] / 20.0).round() * 20.0, (at[1] / 20.0).round() * 20.0);
                if step.abs() > 0.16 && told.insert(spot("step")) {
                    println!("step of {step:.2} m at {:.0} {:.0}, {far:.0} m on", at[0], at[1]);
                } else if slope.abs() > 0.13 && told.insert(spot("steep")) {
                    println!("slope of {:.0} % at {:.0} {:.0}", 100.0 * slope, at[0], at[1]);
                } else if bend.abs() > 0.10 && told.insert(spot("bend")) {
                    println!("bend of {bend:.2} at {:.0} {:.0}", at[0], at[1]);
                }
                high = f.height;
            }
        }
        println!("== to {to:?}: {:.1} km", far / 1000.0);
    }
}

/// A small aeroplane that is tied down stops a truck, and a truck goes by behind its tail.
#[test]
fn somebody_elses_aeroplane_is_not_driven_through() {
    use guns_render::guns_world::towns::Build;
    let plane = built().towns.buildings.iter().find(|b| b.build == Build::LightPlane && built().towns.near(b.at.map(f64::from), 60.0).count() > 6).unwrap();
    let at = plane.at.map(f64::from);
    println!("one of several at {at:?}, heading {:.0}", to_deg(plane.heading.into()));
    let side = f64::from(plane.heading) + std::f64::consts::FRAC_PI_2;
    let (s, c) = guns_core::math::sin_cos(side);
    let run = |along: f64| {
        let (fs, fc) = guns_core::math::sin_cos(plane.heading.into());
        let from = [at[0] - 9.0 * s + along * fs, at[1] - 9.0 * c + along * fc];
        let mut w = Wheels::at(Which::Truck, from, side, &*LAND);
        let mut hit = 0.0f64;
        for _ in 0..420 {
            w.read(&guns_core::DeviceInput { device: Device::Pad as u32, triggers: [0.0, 0.6], ..Default::default() }, &*LAND);
            w.tick(&*LAND, None, &[]);
            hit = hit.max(w.car.hit);
        }
        hit
    };
    assert!(run(0.0) > 1.0, "through it");
    println!("behind it {:.1}", run(-0.5 * f64::from(plane.length) - 4.0));
}
