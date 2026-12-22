//! What a mission may ask for, and what goes on round a farm, a house and an airfield.

use crate::birds;
use crate::chance::{between, hash, pick};
use crate::country::Country;
use crate::folk::{Person, Temper};
use crate::hay::Hay;
use crate::herds::Herd;
use crate::life::{Cast, Fixture};
use crate::picture::{Body, Shape};
use crate::route::{Manner, Route, Surface};
use crate::smoke::Smoke;
use crate::traffic::{Road, Vehicle};
use guns_core::{Quat, V3, v3};
use guns_world::roads::Roads;

/// Something to have at a place, east and north in metres.
#[derive(Clone, Debug)]
pub enum Ask {
    /// Cows, horses, sheep, moose or bears: how many, and how far across they are spread.
    Animals { shape: Shape, count: i32, at: [f64; 2], spread: f64 },
    /// Geese feeding on the ground, that all go up at once.
    Feeding { count: i32, at: [f64; 2] },
    /// Geese going round in a V over a place.
    Geese { at: [f64; 2] },
    Person { at: [f64; 2], facing: f64, temper: Temper },
    /// Cars pulled up in a row, facing this way, and people beside them who film.
    Audience { cars: i32, at: [f64; 2], facing: f64 },
    /// A tractor working back and forth between two ends of a strip, gulls behind it and a farmer who minds.
    Tractor { from: [f64; 2], to: [f64; 2] },
    /// Cranes on a sandbar, that all go up at once.
    Cranes { count: i32, at: [f64; 2] },
    /// A fast flat boat going there and back along a line of water.
    Boat { along: Vec<[f64; 2]> },
    /// A pickup on whichever unpaved road is nearest, on a map that has roads.
    Pickup { near: [f64; 2] },
    /// Cut hay lying in rows that head this way: half its length along them and across. See [`crate::hay`].
    Hay { at: [f64; 2], facing: f64, half: [f64; 2] },
    /// A car, or several close together, going there and back along a line.
    Convoy { along: Vec<[f64; 2]>, cars: i32, surface: Surface },
    Bonfire { at: [f64; 2] },
    /// A great many people standing about, this far to each side of a place and in front of and behind it, most of
    /// them facing one way.
    Crowd { count: i32, at: [f64; 2], half: [f64; 2], facing: f64 },
    /// Jets taxiing there and back along a line, and people, a tug and a fuel truck at work round an apron.
    Airfield { taxiway: Vec<[f64; 2]>, jets: i32, apron: [f64; 2], facing: f64 },
}

/// A house: the middle of its floor, the way it faces, and its height to the ridge, metres.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    pub at: V3,
    pub heading: f64,
    pub tall: f64,
}

fn fixture(shape: Shape, at: [f64; 2], facing: f64, tint: [f32; 3], land: &dyn Country) -> Fixture {
    let body = Body { shape, at: v3(at[0], land.height(at[0], at[1]), at[1]), turn: Quat::from_heading_pitch_bank(facing, 0.0, 0.0), scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO };
    Fixture { body, flaps: shape == Shape::Washing }
}

/// So far to the right of a place and so far ahead of it, facing that way.
fn beside(at: [f64; 2], facing: f64, right: f64, ahead: f64) -> [f64; 2] {
    let way = V3::from_heading(facing, 0.0);
    [at[0] + way.z * right + way.x * ahead, at[1] - way.x * right + way.z * ahead]
}

impl Cast {
    /// A tractor in its field, with gulls behind it more often than not, and sometimes the farmer's family.
    pub fn plough(&mut self, road: Road, seed: u32, land: &dyn Country) {
        if pick(seed, 0, 60) < 0.7 {
            self.flocks.push(birds::gulls(road.route.clone(), road.vehicles[0].ahead, seed));
        }
        if pick(seed, 0, 61) < 0.6 {
            let c = road.route.centre;
            let at = beside([c.x, c.z], pick(seed, 0, 62) * guns_core::math::TAU, 0.0, 70.0);
            self.folk.push(Person::new(at, 0.0, if pick(seed, 0, 63) < 0.6 { Temper::ShakesFist } else { Temper::Waves }, seed, land));
        }
        self.roads.push(road);
    }

    pub fn live_at(&mut self, home: &Home, seed: u32, land: &dyn Country) {
        let own = |what: i32| pick(seed, 0, what);
        let at = [home.at.x, home.at.z];
        if own(1) < 0.45 {
            let roof = beside(at, home.heading, 1.5, 0.0);
            self.smokes.push(Smoke::chimney(v3(roof[0], home.at.y + home.tall, roof[1]), seed));
        }
        if own(2) < 0.28 {
            self.fixtures.push(fixture(Shape::Washing, beside(at, home.heading, 3.0, -13.0), home.heading + 0.5, [0.7, 0.7, 0.7], land));
        }
        if own(3) < 0.40 {
            self.folk.push(Person::anyone(beside(at, home.heading, between(seed, 0, 4, -8.0, 8.0), between(seed, 0, 5, 8.0, 12.0)), seed, land));
        }
        if own(6) < 0.35 {
            let car = Vehicle::new(if own(7) < 0.5 { Shape::Pickup } else { Shape::Car }, 0.0, seed);
            self.fixtures.push(fixture(car.shape, beside(at, home.heading, 8.5, 5.0), home.heading + 0.1, car.tint, land));
        }
        if own(8) < 0.06 {
            self.smokes.push(Smoke::bonfire(home_ground(beside(at, home.heading, -6.0, -24.0), land), seed));
        }
    }
}

fn home_ground(at: [f64; 2], land: &dyn Country) -> V3 {
    v3(at[0], land.height(at[0], at[1]) + 0.3, at[1])
}

pub fn cast(ask: &Ask, seed: u32, land: &dyn Country, roads: Option<&Roads>) -> Cast {
    let mut out = Cast::default();
    match ask {
        Ask::Animals { shape, count, at, spread } => out.herds.push(Herd::new(*shape, *count, *at, *spread, seed, land)),
        Ask::Feeding { count, at } => out.flocks.push(birds::feeding(*at, *count, seed, land)),
        Ask::Cranes { count, at } => out.flocks.push(birds::resting_cranes(*at, *count, seed, land)),
        Ask::Boat { along } => {
            let route = Route::there_and_back(along, &Manner { side: 0.0, ..Manner::road(Surface::Water, 15.0) }, land);
            out.roads.push(Road { route: route.into(), vehicles: vec![Vehicle::new(Shape::Boat, 0.0, seed)], train: None });
        }
        Ask::Pickup { near } => {
            let Some(roads) = roads else { return out };
            let long = |w: usize| roads.walked(w).last().is_some_and(|l| *l > 250.0);
            let dusty = roads.near(*near, 1_500.0).into_iter().filter(|w| roads.ways[*w].surface.dusty() && long(*w));
            if let Some(way) = dusty.min_by(|a, b| roads.away(*a, *near).total_cmp(&roads.away(*b, *near))) {
                let line: Vec<[f64; 2]> = roads.line(way).iter().map(|p| p.map(f64::from)).collect();
                let route = Route::there_and_back(&line, &Manner::road(Surface::Dirt, 15.0), land);
                out.roads.push(Road { route: route.into(), vehicles: vec![Vehicle::new(Shape::Pickup, 0.0, seed)], train: None });
            }
        }
        Ask::Hay { at, facing, half } => out.hay = Some(Hay::new(*at, *facing, *half, land)),
        Ask::Geese { at } => out.flocks.push(birds::geese(*at, seed, land)),
        Ask::Person { at, facing, temper } => out.folk.push(Person::new(*at, *facing, *temper, seed, land)),
        Ask::Crowd { count, at, half, facing } => {
            for k in 0..*count {
                let mine = hash(k, 27, seed);
                let spot = beside(*at, *facing, between(mine, 0, 1, -half[0], half[0]), between(mine, 0, 2, -half[1], half[1]));
                let temper = match pick(mine, 0, 3) {
                    p if p < 0.42 => Temper::Films,
                    p if p < 0.80 => Temper::Waves,
                    _ => Temper::CoversEars,
                };
                out.folk.push(Person::new(spot, facing + 0.9 * (pick(mine, 0, 4) - 0.5), temper, mine, land));
            }
        }
        Ask::Bonfire { at } => out.smokes.push(Smoke::bonfire(home_ground(*at, land), seed)),
        Ask::Audience { cars, at, facing } => {
            for k in 0..*cars {
                let mine = hash(k, 21, seed);
                let across = (k as f64 - (*cars - 1) as f64 * 0.5) * 3.4;
                let car = Vehicle::new(if pick(mine, 0, 1) < 0.4 { Shape::Pickup } else { Shape::Car }, 0.0, mine);
                out.fixtures.push(fixture(car.shape, beside(*at, *facing, across, 0.0), facing + 0.08 * (pick(mine, 0, 2) - 0.5), car.tint, land));
                for i in 0..1 + (pick(mine, 0, 3) * 2.6) as i32 {
                    let temper = if pick(mine, i, 4) < 0.7 { Temper::Films } else { Temper::Waves };
                    out.folk.push(Person::new(beside(*at, *facing, across + 1.1 * i as f64 - 0.9, 5.4 + pick(mine, i, 5)), facing + 0.5 * (pick(mine, i, 6) - 0.5), temper, hash(i, 22, mine), land));
                }
            }
        }
        Ask::Tractor { from, to } => {
            let long = crate::route::length(&[*from, *to]).max(1.0);
            let side = [(to[1] - from[1]) / long * 7.0, (from[0] - to[0]) / long * 7.0];
            let off = |p: &[f64; 2], k: i32| [p[0] + side[0] * k as f64, p[1] + side[1] * k as f64];
            let ring: Vec<[f64; 2]> = [0, 2, 4, 6, 5, 3, 1].iter().enumerate().flat_map(|(i, k)| if i % 2 == 0 { [off(from, *k), off(to, *k)] } else { [off(to, *k), off(from, *k)] }).collect();
            // Seven rows end at the far side, so one more brings it home.
            let ring: Vec<[f64; 2]> = ring.into_iter().chain([off(to, -1), off(from, -1)]).collect();
            let route = Route::round(&ring, 5.0, &Manner { top: 3.4, ..Manner::road(Surface::Dirt, 3.4) }, land);
            let mut tractor = Vehicle::new(Shape::Tractor, pick(seed, 0, 1) * route.period(), seed);
            tractor.tows = Some(Shape::Trailer);
            let road = Road { route: route.into(), vehicles: vec![tractor], train: None };
            out.flocks.push(birds::gulls(road.route.clone(), road.vehicles[0].ahead, seed));
            out.folk.push(Person::new(off(from, 11), 0.0, Temper::ShakesFist, seed, land));
            out.roads.push(road);
        }
        Ask::Convoy { along, cars, surface } => {
            let route = Route::there_and_back(along, &Manner::road(*surface, 17.0), land);
            let vehicles = (0..*cars).map(|k| Vehicle::new(if pick(seed, k, 1) < 0.5 { Shape::Car } else { Shape::Pickup }, -2.2 * k as f64, hash(k, 23, seed))).collect();
            out.roads.push(Road { route: route.into(), vehicles, train: None });
        }
        Ask::Airfield { taxiway, jets, apron, facing } => {
            let route = Route::there_and_back(taxiway, &Manner { side: 0.0, turn: 13.0, corner: 1.0, push: 0.6, brake: 0.8, ..Manner::road(Surface::Paved, 8.0) }, land);
            // Well apart, and never two on the same stretch in opposite directions for long.
            let vehicles = (0..*jets).map(|k| Vehicle::new(Shape::Tug, 14.0 * k as f64, hash(k, 24, seed))).collect();
            out.taxiing.push(Road { route: route.into(), vehicles, train: None });
            for (k, shape, top) in [(0, Shape::FuelTruck, 5.5), (1, Shape::Tug, 3.5)] {
                let ring: Vec<[f64; 2]> = [(-34.0, -46.0), (34.0, -46.0), (34.0, 46.0), (-34.0, 46.0)].map(|(x, y)| beside(*apron, *facing, x * (1.0 - 0.45 * k as f64), y * (1.0 - 0.3 * k as f64))).into();
                let route = Route::round(&ring, 4.0, &Manner { corner: 1.5, ..Manner::road(Surface::Paved, top) }, land);
                let vehicle = Vehicle::new(shape, 30.0 * k as f64, hash(k, 25, seed));
                out.roads.push(Road { route: route.into(), vehicles: vec![vehicle], train: None });
            }
            for k in 0..7 {
                let at = beside(*apron, *facing, between(seed, k, 31, -22.0, 22.0), between(seed, k, 32, -26.0, 26.0));
                let temper = if k < 2 { Temper::Marshals } else { [Temper::Waves, Temper::Films, Temper::CoversEars][k as usize % 3] };
                out.folk.push(Person::new(at, facing + pick(seed, k, 33) * 6.0 * (k > 1) as u8 as f64, temper, hash(k, 26, seed), land));
            }
        }
    }
    out
}
