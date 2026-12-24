//! Buildings stop the helicopter and the small aeroplane as they stop the jet, on the real map of Alaska.
//! `cargo test -p guns-app --test solid -- --nocapture` tells what that costs over the middle of Anchorage.

use guns_app::bush::Bush;
use guns_app::helo::{Ask, HeloFlight, Job, Sortie};
use guns_app::helo_guest::Guest;
use guns_app::{Land, Terrain};
use guns_core::units::deg;
use guns_core::{V3, v3};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{self, Broken, data};
use guns_render::guns_world::towns::{Build, Building, Towns};
use guns_render::guns_world::{Ground, Pack, maps};
use std::sync::{Arc, LazyLock};

static TOWNS: LazyLock<Arc<Towns>> = LazyLock::new(|| Arc::new(Towns::read(&read("alaska.gwt")).unwrap()));
static GROUND: LazyLock<Arc<Ground>> = LazyLock::new(|| Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap()));
static LAND: LazyLock<Terrain> = LazyLock::new(|| Terrain::new(GROUND.clone(), Some(TOWNS.clone())));

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// A large shop with nothing taller near it, its middle on the roof.
fn shop() -> (&'static Building, V3) {
    let alone = |b: &&Building| {
        let at = b.at.map(f64::from);
        b.build == Build::Block && b.width > 34.0 && b.length > 34.0 && (10.0..20.0).contains(&b.height) && TOWNS.near(at, 90.0).filter(|o| o.build != Build::Fence && !o.build.is_aircraft()).count() == 1
    };
    let b = TOWNS.buildings.iter().find(alone).expect("one of those");
    (b, v3(b.at[0].into(), b.top(&GROUND), b.at[1].into()))
}
/// Through the air at this place and that way, and nothing else.
fn flying(at: V3, heading: f64, speed: f64) -> Sortie {
    Sortie { from: (at.x, at.z), height: at.y - LAND.height(at.x, at.z), heading, speed, calm: true, ..Sortie::home() }
}

#[test]
fn a_helicopter_stands_on_a_level_roof_and_not_on_a_ridge() {
    let (_, roof) = shop();
    let down = Ask::Sticks(helo::Ask { climb: -1.0, ..Default::default() }, 0.0);
    let settle = |at: V3| {
        let mut f = HeloFlight::new(flying(at + V3::UP * 12.0, 0.0, 0.0), &*LAND);
        (0..120 * 25).for_each(|_| f.step(&down, &*LAND));
        f
    };
    let f = settle(roof);
    println!("on the roof: wheels {:.2} m over it, {:?}", f.helo.height, f.helo.broken);
    assert!(f.helo.broken.is_none() && f.helo.on_ground() && (f.helo.pos.y - roof.y - helo::STANDS).abs() < 0.4, "{:?} {:?}", f.helo.broken, f.helo.pos - roof);
    let house = TOWNS.buildings.iter().find(|b| b.build == Build::House && b.height > 6.0).unwrap();
    let f = settle(v3(house.at[0].into(), house.top(&GROUND), house.at[1].into()));
    assert!(f.helo.broken.is_some());
}

#[test]
fn walls_stop_whatever_flies_and_the_air_over_them_does_not() {
    let (b, roof) = shop();
    let out = 0.5 * f64::from(b.length + b.width) + 25.0;
    for (up, hits) in [(-3.0, true), (12.0, false)] {
        let from = roof - V3::RIGHT * out + V3::UP * up;
        let mut f = HeloFlight::new(flying(from, deg(90.0), 20.0), &*LAND);
        let mut bush = Bush::new(0, true, &*LAND);
        let mut first = None;
        for i in 0..(2.0 * out / 20.0 * 120.0) as usize {
            // Carried along the line, because this is about what they meet and not about who flies.
            let at = from + V3::RIGHT * (20.0 / 120.0 * i as f64);
            if f.helo.broken.is_none() {
                (f.helo.pos, f.helo.vel) = (at, V3::RIGHT * 20.0);
                f.step(&Ask::default(), &*LAND);
                first = f.helo.broken.map(|how| (how, (f.helo.pos - roof).x.abs()));
            }
            if bush.cub.broken.is_none() {
                (bush.cub.pos, bush.cub.vel) = (at, V3::RIGHT * 20.0);
                bush.step(&*LAND);
            }
        }
        println!("{up} m over the roof: {first:?}, {:?}", bush.cub.broken);
        assert!(first.is_some() == hits && first.is_none_or(|(how, off)| how == Broken::Rotor && off > 15.0));
        assert_eq!(bush.cub.broken.is_some(), hits);
    }
}

/// From two kilometres out down to every strip there is, straight in from both ends.
#[test]
fn every_way_in_to_a_strip_is_clear() {
    let middle = |a: [f64; 2], b: [f64; 2]| v3(0.5 * (a[0] + b[0]), 0.0, 0.5 * (a[1] + b[1]));
    let mapped = maps::ALASKA.runways.iter().map(|r| (r.field.to_string(), r.point(r.short[0], 0.0), r.point(r.length - r.short[1], 0.0)));
    let small = TOWNS.strips.iter().map(|s| (if (middle(s.from, s.to) - HOOD).length() < 100.0 { "Lake Hood".into() } else { format!("a strip near {:.0?}", middle(s.from, s.to).to_f32()) }, v3(s.from[0], 0.0, s.from[1]), v3(s.to[0], 0.0, s.to[1])));
    let mut shut = Vec::new();
    let mut looked = 0;
    for (name, a, b) in mapped.chain(small) {
        for (to, far) in [(a, b), (b, a)] {
            looked += 1;
            let way = (to - far).flat().unit();
            let right = v3(-way.z, 0.0, way.x);
            let floor = LAND.height(to.x, to.z);
            // The aeroplane comes down at five degrees, and the helicopter at eight.
            let ways: [(&str, f64, &[f64], f64); 2] = [("aeroplane", 0.087, &[-5.0, -2.5, 0.0, 2.5, 5.0], 0.6), ("helicopter", 0.140, &[0.0], data::main::RADIUS)];
            for (what, steep, across, round) in ways {
                let hit = (0..400).map(|k| 5.0 * k as f64).find(|d| across.iter().any(|x| { let p = to + way * *d + right * *x; LAND.struck(V3 { y: floor + 2.5 + steep * d, ..p }, round) }));
                if let Some(d) = hit {
                    shut.push(format!("{name}, heading {:.0}: the {what} meets a building {d:.0} m short", (way * -1.0).heading().to_degrees().rem_euclid(360.0)));
                }
            }
        }
    }
    println!("{looked} ways in; shut:\n{}", shut.join("\n"));
    // Those three have had something at their very ends all along.
    assert!(looked > 300 && shut.len() <= 3 && !shut.iter().any(|s| s.contains("Merrill") || s.contains("Lake Hood")));
}

#[test]
fn a_guest_flies_in_to_merrill_and_lake_hood() {
    // Lake Hood's own strip is one of the small ones.
    let hood = TOWNS.strips.iter().map(|s| v3(0.5 * (s.from[0] + s.to[0]), 0.0, 0.5 * (s.from[1] + s.to[1]))).min_by(|a, b| (*a - HOOD).length().total_cmp(&(*b - HOOD).length())).unwrap();
    assert!((hood - HOOD).length() < 100.0, "{hood:?}");
    let merrill = maps::ALASKA.runways.iter().find(|r| r.field == "Merrill").unwrap();
    for (name, to) in [("Merrill", merrill.point(0.5 * merrill.length, 0.0)), ("Lake Hood", hood)] {
        for heading in [0.0, 90.0, 180.0, 270.0].map(deg) {
            let from = to - V3::from_heading(heading, 0.0) * 900.0;
            let at = V3 { y: LAND.height(from.x, from.z) + 60.0, ..from };
            let sortie = Sortie { job: Job::Land { at: to, within: 9.0 }, ..flying(at, heading, 25.0) };
            let (mut f, mut guest) = (HeloFlight::new(sortie, &*LAND), Guest::default());
            while f.stage() != Stage::Done {
                let ask = guest.ask(&f, &*LAND);
                f.step(&ask, &*LAND);
                assert!(f.crashed.is_none() && f.time() < 240.0, "{name} from {heading:.1}: {:?} {:.0?} after {:.0} s", f.helo.broken, (f.helo.pos - to).to_f32(), f.time());
            }
            println!("{name}: down after {:.0} s", f.time());
        }
    }
}
/// The gravel strip beside the float plane base, by the big airport.
const HOOD: V3 = v3(-43_861.0, 0.0, -13_472.0);

#[test]
fn what_it_costs_over_the_middle_of_anchorage() {
    let bare = Terrain::new(GROUND.clone(), None);
    // Where the towers are.
    let tower = TOWNS.buildings.iter().filter(|b| b.build == Build::Tower).max_by_key(|b| TOWNS.near(b.at.map(f64::from), 300.0).count()).unwrap();
    let at = v3(tower.at[0].into(), tower.top(&GROUND) + 40.0, tower.at[1].into());
    let took = |land: &Terrain| {
        let mut f = HeloFlight::new(flying(at, 0.0, 0.0), land);
        let mut bush = Bush::new(0, true, land);
        let round = |what: &mut dyn FnMut()| { let from = std::time::Instant::now(); (0..6_000).for_each(|_| what()); from.elapsed().as_secs_f64() / 6_000.0 * 1e6 };
        let helo = round(&mut || f.step(&Ask::default(), land));
        assert!(f.helo.broken.is_none());
        let cub = round(&mut || { bush.cub.pos = at; bush.step(land) });
        [helo, cub]
    };
    let [without, with] = [&bare, &*LAND].map(|land| (0..5).map(|_| took(land)).fold([f64::MAX; 2], |a, b| [a[0].min(b[0]), a[1].min(b[1])]));
    println!("microseconds a tick, helicopter and small aeroplane: {without:.1?} with no buildings, {with:.1?} over {} of them", TOWNS.near([at.x, at.z], 300.0).count());
    assert!(with[0] < without[0] + 60.0 && with[1] < without[1] + 60.0);
}
