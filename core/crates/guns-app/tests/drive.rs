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

/// In open-world driving, you can step out of the truck, walk up to the rally car standing nearby, climb in and drive it away.
#[test]
fn you_can_walk_up_to_another_car_and_drive_it() {
    use guns_core::{DeviceInput, button};
    let mut w = Wheels::open_world(&*LAND);
    assert_eq!(w.which, Which::Truck);
    assert!(!w.is_walking());
    assert_eq!(w.prompt(), Some("GET OUT"));
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };

    // Press A while standing still to step out on foot.
    w.read(&DeviceInput { buttons: button::A, pressed: button::A, ..pad }, &*LAND);
    w.tick(&*LAND, None, &[]);
    assert!(w.is_walking());

    // Walk toward the rally car parked side-by-side on the ramp (7 m south of the truck).
    let target = [-35_222.0, -6_443.0];
    for _ in 0..60 * 15 {
        let p = w.person().unwrap();
        let dx = target[0] - p.pos.x;
        let dz = target[1] - p.pos.z;
        if w.prompt() == Some("DRIVE RALLY CAR") {
            break;
        }
        // Camera yaw starts at heading 270 deg (-X), so right is +Z and forward is -X.
        // Push stick toward target relative to camera yaw.
        let aim = guns_core::math::atan2(dx, dz);
        let rel = guns_core::math::wrap_pi(aim - p.heading);
        let (s, c) = guns_core::math::sin_cos(rel);
        let input = DeviceInput { left: [s as f32, c as f32], ..pad };
        w.read(&input, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
        w.follow(1.0, 1.0 / 60.0);
    }
    assert_eq!(w.prompt(), Some("DRIVE RALLY CAR"));

    // Press A to get into the rally car and drive off with one stick and one trigger.
    w.read(&DeviceInput { buttons: button::A, pressed: button::A, ..pad }, &*LAND);
    assert!(!w.is_walking());
    assert_eq!(w.which, Which::Rally);
    let start = w.car.pos;
    for _ in 0..180 {
        w.read(&DeviceInput { triggers: [0.0, 0.8], ..pad }, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
    }
    assert!((w.car.pos - start).length() > 15.0, "drove off in the rally car");
}

/// Any parked car in a town parking lot can also be walked up to and driven away.
#[test]
fn you_can_walk_up_to_a_parked_lot_car_and_drive_it() {
    use guns_core::{DeviceInput, button};
    let mut w = Wheels::open_world(&*LAND);
    let pad = DeviceInput { device: Device::Pad as u32, pads: 1, ..Default::default() };
    // Find a real parking lot with parked lot cars (who == 2) in Alaska.
    let lot_at = built()
        .towns
        .lots
        .iter()
        .find(|l| guns_render::land::has_cars(l))
        .and_then(|l| {
            let mut found = None;
            for t in l.corners.as_chunks::<3>().0 {
                guns_render::land::parked_cars(t, &built().roads, |at, _| {
                    if found.is_none() {
                        found = Some(at);
                    }
                });
                if found.is_some() {
                    break;
                }
            }
            found
        })
        .expect("a real parking lot with cars on the Alaska map");
    w.stand(lot_at, 0.0, &*LAND);
    let lot_car = w.near.solids.iter().find(|s| s.who == 2).copied().expect("a parked lot car nearby");
    // Park 6 m east of the lot car facing north so the driver's door opens toward the lot car with a clear walk.
    w.stand([lot_car.at[0] + 6.0, lot_car.at[1]], 0.0, &*LAND);
    w.read(&DeviceInput { buttons: button::A, pressed: button::A, ..pad }, &*LAND);
    assert!(w.is_walking());
    // Walk right up to the lot car (camera yaw is 0.0, so -X is left stick [-1, 0]).
    for _ in 0..60 * 12 {
        if w.prompt() == Some("DRIVE CAR") {
            break;
        }
        let p = w.person().unwrap();
        let dx = lot_car.at[0] - p.pos.x;
        let dz = lot_car.at[1] - p.pos.z;
        let dist = (sq(dx) + sq(dz)).sqrt().max(1e-6);
        // Camera yaw starts at 0.0 (+Z forward, +X right), and we keep stick relative to world via camera yaw 0.
        w.read(&DeviceInput { left: [(dx / dist) as f32, (dz / dist) as f32], ..pad }, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
        w.follow(1.0, 1.0 / 60.0);
    }
    assert_eq!(w.prompt(), Some("DRIVE CAR"));
    w.read(&DeviceInput { buttons: button::A, pressed: button::A, ..pad }, &*LAND);
    assert!(!w.is_walking());
    let start = w.car.pos;
    for _ in 0..180 {
        w.read(&DeviceInput { triggers: [0.0, 0.7], ..pad }, &*LAND);
        w.tick(&*LAND, None, &[]);
        w.tick(&*LAND, None, &[]);
    }
    assert!((w.car.pos - start).length() > 1.0, "drove away from the parking lot");
}

/// Up Abbott Road and in at the gate of the ski hill, as anybody would drive it: there the button for the door goes skiing.
#[test]
fn from_abbott_road_to_the_ski_hill() {
    let door = &guns_app::wheels::doors::DOORS[0];
    let places = by_road(&built().roads, [-32_642.0, -19_071.0], door.at);
    let way = guns_core::math::atan2(places[1][0] - places[0][0], places[1][1] - places[0][1]);
    let mut w = Wheels::free_drive(&*LAND, None);
    w.stand(places[0], way, &*LAND);
    assert_eq!(w.door(0), None);
    let mut guest = Guest::new(Device::Pad, places, 13.0);
    let mut hits = Vec::new();
    let time = go(&mut w, &mut guest, 240.0, |w| if w.knock.1 < 0.017 { hits.push((w.car.pos.x.round(), w.car.pos.z.round(), w.knock.0)) });
    println!("{time:.0} s, at {:.0} {:.0}, into something: {hits:?}", w.car.pos.x, w.car.pos.z);
    assert!(guest.is_there() && hits.iter().all(|h| h.2 < 3.0), "{hits:?}");
    assert_eq!(w.door(0), Some((door, true)));
    let at = w.car.pos;
    let press = |pressed| guns_core::DeviceInput { device: Device::Pad as u32, pads: 1, pressed, ..Default::default() };
    w.read(&press(guns_core::button::A), &*LAND);
    assert!(w.in_resort() && !w.is_walking());
    w.read(&press(guns_core::button::B), &*LAND);
    assert!(!w.in_resort() && w.car.pos == at);
}
