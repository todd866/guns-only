//! "Back on the road" is for a car that needs it. Over the real map, where forest and tide come right up to the road, a car
//! that simply stands on a road is told nothing; one that is wedged is.

use guns_app::wheels::highway::snap_to_road;
use guns_app::wheels::stuck::Way;
use guns_app::wheels::under::Solid;
use guns_app::wheels::Wheels;
use guns_app::{Land, Terrain};
use guns_core::math::sin_cos;
use guns_core::{Device, DeviceInput, V3, key};
use guns_render::guns_life::{Country, Cover};
use guns_render::guns_world::{Ground, Layer, NEAR_HALF, Pack, pack::cover, roads::Roads, towns::Towns};
use std::sync::{Arc, LazyLock};

const SIDE: usize = 8192;

static MAP: LazyLock<(Terrain, Vec<u8>)> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let bytes = read("alaska.gwp");
    let pack = Pack::open(&bytes).unwrap();
    let (ground, kinds) = (Arc::new(Ground::read(&pack).unwrap()), pack.plain(Layer::Cover, 0, SIDE).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    (Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap()))), kinds)
});

/// What grows and stands on the real map, every 15 m.
struct Real;

impl Country for Real {
    fn height(&self, east: f64, north: f64) -> f64 {
        Land::height(&MAP.0, east, north)
    }

    fn cover(&self, east: f64, north: f64) -> Cover {
        let at = |v: f64| (((v + NEAR_HALF) / (2.0 * NEAR_HALF) * SIDE as f64) as usize).min(SIDE - 1);
        match MAP.1[at(north) * SIDE + at(east)] {
            cover::FOREST => Cover { forest: 1.0, ..Default::default() },
            cover::WATER => Cover { water: 1.0, ..Default::default() },
            _ => Cover { field: 1.0, ..Default::default() },
        }
    }
}

fn keys(held: u32) -> DeviceInput {
    DeviceInput { device: Device::Keyboard as u32, keys: held, ..Default::default() }
}

/// So long with these keys held. Gives the first way in which the line said it was stuck.
fn seconds(w: &mut Wheels, held: u32, for_: f64) -> Option<Way> {
    let mut said = None;
    for _ in 0..(for_ * 60.0) as usize {
        w.read(&keys(held), &MAP.0);
        w.tick(&MAP.0, Some(&Real), &[]);
        w.tick(&MAP.0, Some(&Real), &[]);
        said = said.or(w.stuck.line().then_some(w.stuck.way));
    }
    said
}

#[test]
fn a_car_that_stands_on_a_road_is_told_nothing() {
    let mut w = Wheels::free_drive(&MAP.0, None);
    let first = w.car.pos;
    assert_eq!(seconds(&mut w, 0, 6.0), None, "at the start, {:.0} {:.0}", first.x, first.z);
    // Along the roads that lead out of the city, through woods and beside the tide, in the lane.
    let (mut woods, mut said) = (0, Vec::new());
    for n in 0..60 {
        let near = [first.x + f64::from(n % 10) * 1_300.0, first.z - f64::from(n / 10) * 1_100.0];
        let Some((at, heading, _)) = snap_to_road(near, 0.0, &MAP.0) else { continue };
        woods += usize::from(Real.cover(at[0], at[1]).forest > 0.5);
        w.stand(at, heading, &MAP.0);
        said.extend(seconds(&mut w, 0, 3.6).map(|way| (way, at)));
    }
    assert!(woods >= 5, "only {woods} of the places stand in the woods of the map");
    assert!(said.is_empty(), "{} of 60 are told to go back to the road they stand on: {:?}", said.len(), &said[..said.len().min(4)]);
}

/// The wheels turning and no way made is stuck wherever it is, on a road too: a child cannot see what holds the car.
#[test]
fn a_car_that_is_wedged_on_a_road_is_shown_the_way_out() {
    let mut w = Wheels::free_drive(&MAP.0, None);
    let (at, heading) = (w.car.pos, w.car.att.forward().heading());
    let (s, c) = sin_cos(heading);
    let wall = Solid { at: [at.x + s * 2.6, at.z + c * 2.6], heading, half: [40.0, 0.5], top: w.car.floor().y + 3.0, vel: V3::ZERO, who: 0 };
    w.stand_among(vec![wall]);
    assert_eq!(seconds(&mut w, key::UP, 8.0), Some(Way::Wheels));
}
