//! What stands about on some days: the game's own three on the real map, and what the checker says of others.
//! `cargo test -p guns-app --test props -- --nocapture` tells what a picture's worth of it costs.

use guns_app::inbox::{Inbox, SAMPLE, mail};
use guns_app::props::{Props, check, read};
use guns_app::wheels::under::Near;
use guns_app::{App, Go, Land, Terrain};
use guns_core::{Device, DeviceInput, V3, key, v3};
use guns_render::guns_world::{Ground, Pack, base, roads::{Kind, Roads}, towns::{Build, Towns}};
use std::sync::{Arc, LazyLock};

static LAND: LazyLock<Terrain> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
});

fn wrong(text: &str) -> String {
    check::ground(&read::props(text, 0).expect("it reads"), &[1, 2, 3], &*LAND, None).join("\n")
}
fn on_day(day: u32) -> (Props, Inbox) {
    let pack = mail::pack(SAMPLE).unwrap();
    let inbox = Inbox::read(format!("inbox {day}\n").as_bytes(), pack.days, false);
    let mut props = Props::new(pack.props);
    assert!(props.lay_out(&inbox, &*LAND) && !props.lay_out(&inbox, &*LAND));
    (props, inbox)
}

#[test]
fn the_games_own_can_stand_where_they_do() {
    let pack = mail::pack(SAMPLE).unwrap();
    let days: Vec<u32> = pack.days.iter().map(|d| d.number).collect();
    assert_eq!(check::ground(&pack.props, &days, &*LAND, None), Vec::<String>::new());
}

#[test]
fn one_place_is_another_on_each_of_three_days() {
    let of: Vec<(usize, usize, Vec<usize>)> = (1..=3).map(|d| { let (p, _) = on_day(d); (p.solids().len(), p.bodies(v3(-36_900.0, 70.0, -7_350.0)).count(), p.missing().to_vec()) }).collect();
    println!("solids, bodies and who is away, on each day: {of:?}");
    assert!(of[0].1 != of[1].1 && of[1].1 != of[2].1 && of[0].2.is_empty() && of[1].2 == [3] && of[2].2.is_empty());
}

#[test]
fn what_cannot_stand_there_is_found() {
    let near_gate = "[a]\nkind: cones\nat: -36876 -7327\nsize: 1\n";
    assert_eq!(wrong(near_gate), "");
    for (text, why) in [
        ("[a]\nkind: trailer\nat: -36872 -7351\nheading: 81\n", "on a road"),
        ("[a]\nkind: cones\nat: -36876 -7327\nsize: 1\nblocks: yes\n", "is on none"),
        ("[a]\nkind: trailer\nat: 90000 0\n", "not on the map"),
        ("[a]\nkind: missing-aircraft\nat: -36876 -7327\n", "none is parked"),
        ("[a]\nkind: boards\nat: -36876 -7327\n", "no wall"),
        ("[a]\nkind: train\nat: -36876 -7327\nsize: 2\n", "on a track"),
        ("[a]\nkind: trailer\nat: -36876 -7327\n[b]\nkind: cones\nat: -36876 -7328\nsize: 1\n", "a and b stand in each other"),
        // Right across the only way in.
        ("[a]\nkind: sandbags\nat: -36873.5 -7343\nheading: 171.3\nsize: 9\nblocks: yes\ndays: 2\n", "day 2: the errand to-the-jet: gate-road to ramp-road: nothing on wheels gets past"),
        ("[a]\nkind: trailer\nat: -36538 -6900\nblocks: yes\n", "something stands at ramp-road"),
    ] {
        let said = wrong(text);
        assert!(said.contains(why), "{text} says:\n{said}");
    }
    let two = "[a]\nkind: trailer\nat: -36893 -7334\nheading: 60\ndays: 1\n[b]\nkind: trailer\nat: -36893 -7334\nheading: 60\ndays: 2\n";
    assert_eq!(wrong(two), "", "never there together");
    let home = LAND.map().home().point(500.0, 0.0);
    assert!(wrong(&format!("[a]\nkind: trailer\nat: {} {}\n", home.x, home.z)).contains("runway"));
}

#[test]
fn a_train_follows_its_track_and_a_board_wants_a_wall() {
    let built = LAND.built().unwrap();
    let roads = &built.roads;
    let long = (0..roads.ways.len()).filter(|w| roads.ways[*w].kind == Kind::Rail && !roads.ways[*w].bridge && !roads.ways[*w].tunnel).max_by(|a, b| roads.ways[*a].length.total_cmp(&roads.ways[*b].length)).unwrap();
    let (at, heading) = roads.along(long, 0.5 * roads.ways[long].length);
    let train = |size: u32| wrong(&format!("[a]\nkind: train\nat: {} {}\nheading: {}\nsize: {size}\n", at[0], at[1], heading.to_degrees()));
    assert!(!train(6).contains("track"), "{}", train(6));
    let house = built.towns.buildings.iter().find(|b| b.build == Build::Block && b.width > 12.0 && { let mut n = Near::default(); n.look(v3(b.at[0].into(), 0.0, b.at[1].into()), &*LAND); n.solids.iter().filter(|s| (s.at[0] - f64::from(b.at[0])).abs() < 60.0).count() == 1 }).unwrap();
    let way = V3::from_heading(house.heading.into(), 0.0);
    let half = 0.5 * f64::from(house.length);
    let board = |off: f64| wrong(&format!("[a]\nkind: boards\nat: {} {}\nheading: {}\nsize: 2\n", f64::from(house.at[0]) + way.x * (half + off), f64::from(house.at[1]) + way.z * (half + off), house.heading.to_degrees()));
    assert_eq!(board(0.05), "");
    assert!(board(3.0).contains("no wall"));
}

/// A truck that is driven at the works stops against them, and on another day it drives through where they were.
#[test]
fn a_truck_runs_into_it_on_its_day_and_no_other() {
    let gone = |day: u32| {
        let mut app = App::new(Box::new(LAND.clone()), format!("begun yes\nover alaska-knik\nview chase\nsample {day}\n").as_bytes(), false);
        let none = DeviceInput { device: Device::Keyboard as u32, ..Default::default() };
        app.advance(0.0, &none);
        app.fly_to(Go::Errand, &none);
        // Straight on in his own lane, and the works of the second day are in that.
        let mut knocked: f64 = 0.0;
        for i in 1..60 * 11 {
            let f = app.on_foot().unwrap();
            let (aside, slow) = (f.aside(), f.truck.car.speed() < 7.0);
            knocked = knocked.max(f.truck.knock.0);
            let keys = if slow { key::UP } else { 0 } | if aside > 0.05 { key::RIGHT } else if aside < -0.05 { key::LEFT } else { 0 };
            app.advance(f64::from(i) / 60.0, &DeviceInput { keys, ..none });
        }
        (app.on_foot().unwrap().left(), knocked)
    };
    let [first, second] = [1, 2].map(gone);
    println!("in eleven seconds, metres left and the hardest knock: {first:.1?} on the first day, {second:.1?} on the second");
    assert!(first.1 == 0.0 && second.1 > 2.0 && first.0 < second.0 - 8.0);
}

#[test]
fn two_hundred_cost_little() {
    let kinds = ["mast", "cars", "sandbags", "netted-tank", "trailer", "cones", "road-works", "snow-fence"];
    let text: String = (0..200).map(|k| format!("[p{k}]\nkind: {}\nat: {} {}\n", kinds[k % 8], base::MIDDLE[0] + 40.0 * (k % 20) as f64, base::MIDDLE[1] + 40.0 * (k / 20) as f64)).collect();
    let mut props = Props::new(read::props(&text, 0).unwrap());
    // The ground there is unpacked when it is first asked for.
    props.lay_out(&Inbox::default(), &*LAND);
    props.forget();
    let from = std::time::Instant::now();
    props.lay_out(&Inbox::default(), &*LAND);
    let laid = from.elapsed();
    let eye = v3(base::MIDDLE[0] + 400.0, 300.0, base::MIDDLE[1] - 200.0);
    let from = std::time::Instant::now();
    let bodies = (0..1_000).map(|_| std::hint::black_box(props.bodies(eye).collect::<Vec<_>>()).len()).max().unwrap();
    let each = from.elapsed().as_secs_f64() / 1_000.0;
    println!("200 props: {bodies} bodies, {} solids, {:.1} ms to put out, {:.0} us a picture", props.solids().len(), laid.as_secs_f64() * 1e3, each * 1e6);
    assert!(each < 200e-6);
}

/// Straight at the tallest mast, with nobody pulling up, and past it on the day before it is so tall.
#[test]
fn whatever_flies_crashes_into_a_mast() {
    use guns_app::bush::Bush;
    use guns_app::helo::{HeloFlight, Sortie};
    use guns_flight::helo::Broken;
    let with = |day: u32| { let mut land = LAND.clone(); land.stand(on_day(day).0.tall()); land };
    let [short, tall] = [1, 3].map(with);
    let foot = v3(-36_876.0, LAND.height(-36_876.0, -7_327.0), -7_327.0);
    let at = foot + V3::UP * 40.0;
    // The first is twelve metres high, and the last fifty-four.
    assert!(tall.roof(at.x + 2.0, at.z, 3.0) > foot.y + 53.0 && short.roof(at.x, at.z, 3.0) < foot.y + 13.0 && tall.roof(at.x + 6.0, at.z, 3.0) < foot.y + 20.0);
    assert!(tall.ceiling(at.x + 300.0, at.z, 400.0) >= foot.y + 54.0);
    assert!(tall.struck(at + V3::RIGHT * 3.0, 4.0) && !tall.struck(at + V3::RIGHT * 6.0, 4.0) && !short.struck(at, 4.0) && !tall.struck(at + V3::UP * 20.0, 4.0));

    for (land, hits) in [(&tall, true), (&short, false)] {
        let begins = Sortie { from: (at.x - 40.0, at.z), height: 40.0, heading: std::f64::consts::FRAC_PI_2, speed: 20.0, ..Sortie::home() };
        let mut helo = HeloFlight::new(begins, land);
        let mut bush = Bush::new(0, true, land);
        let mut first = None;
        for i in 0..360 {
            // Carried along the line, because this is about what they meet and not about who flies.
            if helo.helo.broken.is_none() {
                helo.helo.pos = at + V3::RIGHT * (f64::from(i) * 20.0 / 120.0 - 40.0);
                helo.helo.vel = V3::RIGHT * 20.0;
            }
            helo.step(&Default::default(), land);
            if first.is_none() && helo.helo.broken.is_some() {
                first = helo.helo.broken.map(|b| (b, (helo.helo.pos - at).x));
            }
            if bush.cub.broken.is_none() {
                bush.cub.pos = at + V3::RIGHT * (f64::from(i) * 20.0 / 120.0 - 40.0);
                bush.cub.vel = V3::RIGHT * 20.0;
            }
            bush.step(land);
        }
        assert!(first.is_some() == hits && first.is_none_or(|(how, off)| how == Broken::Rotor && (-10.0..-5.0).contains(&off)), "{first:?}");
        assert_eq!(bush.cub.broken.is_some(), hits, "{:?}", bush.cub.broken);
    }
}
