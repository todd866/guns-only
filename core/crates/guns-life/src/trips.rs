//! Traffic on real roads: trips picked out of the graph in `guns_world::roads`, each driven by a handful
//! of vehicles one after another.

use crate::chance::{between, hash, pick};
use crate::country::Country;
use crate::picture::Shape;
use crate::route::{Lay, Manner, Route, Surface};
use crate::traffic::{Road, Vehicle};
use guns_core::{V3,v3};
use guns_world::roads::{Kind, Roads, Surface as Top, Way};

/// Vehicles to a kilometre. Dirt roads have more than a survey would count, because their dust is worth seeing.
fn busy(way: &Way) -> f64 {
    if way.tunnel {
        return 0.0;
    }
    match way.kind {
        Kind::Motorway => 9.0,
        Kind::Trunk | Kind::Primary => 7.0,
        Kind::Secondary => 4.0,
        Kind::Tertiary | Kind::Link => 2.0,
        Kind::Street if way.surface.dusty() => 1.4,
        Kind::Street => 0.6,
        Kind::Track => 0.5,
        Kind::Service | Kind::Rail | Kind::Taxiway => 0.0,
    }
}

const STEP: f64 = 6.0;
/// The most trips that begin in one square.
const MOST: usize = 9;
/// Vehicles on one trip.
const TOGETHER: f64 = 5.0;

struct Leg {
    way: usize,
    forward: bool,
}

/// Go on from a way, at each meeting taking the road most like this one that turns least.
fn follow(roads: &Roads, first: Leg, long: f64, seed: u32) -> Vec<Leg> {
    let mut trip = vec![first];
    let mut gone = roads.ways[trip[0].way].length;
    while gone < long {
        let last = &trip[trip.len() - 1];
        let here = &roads.ways[last.way];
        let node = if last.forward { here.to } else { here.from };
        let (_, mut heading) = roads.along(last.way, if last.forward { here.length } else { 0.0 });
        if !last.forward {
            heading += core::f64::consts::PI;
        }
        let rail = here.kind == Kind::Rail;
        let best = roads
            .at(node)
            .iter()
            .map(|w| *w as usize)
            .filter(|w| *w != last.way && !trip.iter().any(|l| l.way == *w))
            .filter_map(|w| {
                let next = &roads.ways[w];
                let forward = next.from == node;
                if (next.one_way && !forward) || (next.kind == Kind::Rail) != rail || matches!(next.kind, Kind::Service | Kind::Taxiway) || next.tunnel {
                    return None;
                }
                let (_, mut leaves) = roads.along(w, if forward { 0.0 } else { next.length });
                if !forward {
                    leaves += core::f64::consts::PI;
                }
                let turn = guns_core::math::wrap_pi(leaves - heading).abs();
                let other = (next.kind as i32 - here.kind as i32).abs() as f64;
                // Now and then somebody turns off.
                let whim = pick(seed, w as i32, 3) * if rail { 0.0 } else { 1.1 };
                (turn < if rail { 0.5 } else { 2.2 }).then_some((turn + 0.35 * other + whim, w, forward))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, way, forward)) = best else { break };
        gone += roads.ways[way].length;
        trip.push(Leg { way, forward });
    }
    trip
}

pub(crate) type Parking = std::collections::BTreeMap<usize,Vec<(f64,f64)>>;

pub(crate) struct Bay {
    section: (usize,usize),
    index: usize,
    at: V3,
    forward: V3,
    passing: bool,
}

#[derive(Clone,Debug)]
pub(crate) struct Passage {
    pub section: (usize,usize),
    pub start: f64,
    pub end: f64,
    pub passing: bool,
}

// Work on the smoothed route. Each bay imposes a maximum sideways position, so successive
// cars cannot add their displacements. Keep the rear axle clear before easing back.
pub(crate) fn make_room(line: &mut [Lay], bays: &[Bay], half: f64) -> Vec<Passage> {
    if bays.is_empty() { return Vec::new(); }
    let flat = |p: &Lay| v3(p.at[0],0.,p.at[1]);
    let mut along = vec![0.;line.len()];
    for (i,pair) in line.windows(2).enumerate() {
        along[i+1] = along[i]+(flat(&pair[1])-flat(&pair[0])).length();
    }
    let mut narrow = Vec::<Passage>::new();
    let mut shift = vec![(0_f64,V3::ZERO);line.len()];
    for bay in bays {
        let dir = bay.forward;
        let right = V3::UP.cross(dir);
        let d = along[bay.index]+(bay.at-flat(&line[bay.index])).dot(dir);
        if let Some(last) = narrow.last_mut().filter(|p| p.section==bay.section) {
            last.end = d+25.;
        } else {
            narrow.push(Passage { section: bay.section, start: (d-25.).max(8.), end: d+25., passing: bay.passing });
        }
        if !bay.passing { continue; }
        let first = along.partition_point(|a| *a<d-36.);
        for k in first..line.len() {
            let delta = along[k]-d;
            if delta>36. { break; }
            let ease = guns_core::math::smoothstep(delta.abs(),16.,36.);
            let clear = (bay.at-flat(&line[k])).dot(right)-0.5*crate::streets::PARKED_CAR[0]-half-0.4;
            let need = (-clear).clamp(0.,line[k].side+1.25)*(1.-ease);
            if need>shift[k].0 { shift[k] = (need,right); }
        }
    }
    // A trip may start at the junction itself. Enter slowly enough to yield before the first bay.
    if narrow[0].start<28. {
        for p in line.iter_mut().take(3) { p.top = p.top.min(4.); }
    }
    for (p,(s,r)) in line.iter_mut().zip(shift) {
        p.at = [p.at[0]-s*r.x,p.at[1]-s*r.z];
    }
    narrow
}

fn bays(roads: &Roads, trip: &[Leg], parking: &Parking) -> Vec<Bay> {
    let mut out = Vec::new();
    let mut first = 0;
    for leg in trip {
        let way = &roads.ways[leg.way];
        let steps = (way.length/STEP).ceil().max(1.) as usize;
        if let Some(row) = parking.get(&leg.way) {
            // Number the rows in survey order, so drivers approaching from either end
            // agree where there is room to pass between them.
            let mut section = 0;
            for (i,&(d,offset)) in row.iter().enumerate() {
                if i>0 && d-row[i-1].0>=90. { section+=1; }
                let (p,h) = roads.along(leg.way,d);
                let forward = V3::from_heading(h,0.);
                let at = v3(p[0],0.,p[1])+V3::UP.cross(forward)*offset;
                let k = (d/way.length*steps as f64).round() as usize;
                out.push(Bay { section: (leg.way,section), index: first+if leg.forward {k} else {steps-k}, at,
                    forward: if leg.forward {forward} else {-forward}, passing: leg.forward==(offset>0.) });
            }
        }
        first+=steps;
    }
    out.sort_by_key(|b| b.index);
    out
}

/// Lay a trip out, a point every few metres.
fn lay(roads: &Roads, trip: &[Leg], top: f64, land: &dyn Country) -> Vec<Lay> {
    let mut out: Vec<Lay> = Vec::new();
    for leg in trip {
        let way = &roads.ways[leg.way];
        let steps = (way.length / STEP).ceil().max(1.0) as usize;
        // The middle of the outermost lane on this side.
        let side = if way.kind == Kind::Rail { 0.0 } else { way.right_lane() };
        let dust = match way.surface {
            Top::Dirt => 1.0,
            Top::Gravel => 0.85,
            _ => 0.0,
        };
        let ends = [way.from, way.to].map(|n| land.height(roads.nodes[n].at[0], roads.nodes[n].at[1]));
        for k in (out.len().min(1))..=steps {
            let t = k as f64 / steps as f64;
            let t = if leg.forward { t } else { 1.0 - t };
            let (at, _) = roads.along(leg.way, t * way.length);
            let ground = land.height(at[0], at[1]);
            let height = if way.bridge { (ends[0] + (ends[1] - ends[0]) * t).max(ground) } else { ground };
            out.push(Lay { at, side, top: way.speed.min(top), dust, height: Some(height + 0.1) });
        }
    }
    out
}

fn who(way: &Way, seed: u32, k: i32) -> Shape {
    let p = pick(seed, k, 13);
    match way.kind {
        Kind::Track if p < 0.25 => Shape::Tractor,
        _ if p < 0.42 => Shape::Pickup,
        _ if p < 0.86 => Shape::Car,
        _ if p < 0.97 => Shape::Lorry,
        _ => Shape::Bus,
    }
}

/// Trips that begin in the square with this south-west corner.
pub(crate) fn trips_from(roads: &Roads, parking: &Parking, corner: [f64; 2], side: f64, seed: u32, land: &dyn Country, out: &mut Vec<Road>) {
    let middle = corner.map(|v| v + side * 0.5);
    let mut mine: Vec<(usize, f64)> = Vec::new();
    let mut rails: Vec<usize> = Vec::new();
    for w in roads.near(middle, side * 0.75) {
        let way = &roads.ways[w];
        let (at, _) = roads.along(w, way.length * 0.5);
        if (0..2).any(|k| at[k] < corner[k] || at[k] >= corner[k] + side) {
            continue;
        }
        if way.kind == Kind::Rail && !way.tunnel && way.length > 150.0 {
            rails.push(w);
        }
        let share = busy(way) * way.length * 0.001;
        if share > 0.0 {
            mine.push((w, share));
        }
    }
    // Each dusty road gets its own drivers, whatever goes on round it.
    for dusty in [true, false] {
        let some = || mine.iter().filter(|m| roads.ways[m.0].surface.dusty() == dusty);
        let all: f64 = some().map(|m| m.1).sum();
        let own = hash(corner[0] as i32, corner[1] as i32, seed ^ dusty as u32);
        let each = if dusty { 2.0 } else { TOGETHER };
        let count = ((all / each + pick(own, 0, 1)) as usize).min(MOST);
        for k in 0..count {
            let own = hash(k as i32, 5, own);
            let mut want = all * (k as f64 + pick(own, 0, 2)) / count as f64;
            let Some((w, _)) = some().find(|m| {
                want -= m.1;
                want <= 0.0
            }) else {
                continue;
            };
            let way = &roads.ways[*w];
            let forward = way.one_way || pick(own, 0, 3) < 0.5;
            let trip = follow(roads, Leg { way: *w, forward }, if dusty { 2_600.0 } else { 4_500.0 }, own);
            let slow = way.kind == Kind::Track && pick(own, 0, 13) < 0.25;
            let line = lay(roads, &trip, if slow { 8.5 } else { between(own, 0, 6, 0.85, 1.1) * 27.0 }, land);
            let long = line.len() as f64 * STEP;
            if long < 260.0 {
                continue;
            }
            let several = ((each * long / 4_500.0 + pick(own, 0, 7)) as i32).max(1);
            let half = (0..several).map(|i| match who(way,own,i) {
                Shape::Car => 0.94_f64, Shape::Pickup => 1.05, _ => 1.3,
            }).fold(if slow {1.3} else {0.},f64::max);
            let route = Route::passing(line, if dusty { Surface::Gravel } else { Surface::Paved },
                &Manner { corner: 2.6, push: 1.6, ..Manner::road(Surface::Paved, 30.0) }, land,
                &bays(roads,&trip,parking),half);
            let gap = route.period() / several as f64;
            let vehicles = (0..several).map(|i| Vehicle::new(if slow { Shape::Tractor } else { who(way, own, i) }, gap * (i as f64 + 0.7 * pick(own, i, 14)), hash(i, own as i32, 77))).collect();
            out.push(Road { route: route.into(), vehicles, train: None });
        }
    }
    let own = hash(corner[0] as i32, corner[1] as i32, seed ^ 0x7a);
    // Higher chance of a coastal freight train along the Turnagain Arm track beside the Seward Highway.
    let coastal_rail = middle[1] < -24_000.0 && middle[0] > -38_000.0;
    let rail_chance = if coastal_rail { 0.55 } else { 0.30 };
    if let Some(w) = rails.first().filter(|_| pick(own, 0, 1) < rail_chance) {
        let trip = follow(roads, Leg { way: *w, forward: pick(own, 0, 2) < 0.5 }, 12_000.0, own);
        let line = lay(roads, &trip, 15.0, land);
        if line.len() as f64 * STEP > 3_000.0 {
            let route = Route::through(line, Surface::Rail, &Manner { corner: 1.2, push: 0.2, brake: 0.2, ..Manner::road(Surface::Rail, 15.0) }, land);
            out.push(Road { vehicles: Vec::new(), train: Some(Train::new(&route, own)), route: route.into() });
        }
    }
}

/// A freight train.
pub struct Train {
    pub ahead: f64,
    pub wagons: i32,
    pub seed: u32,
}

impl Train {
    fn new(route: &Route, seed: u32) -> Train {
        Train { ahead: pick(seed, 0, 8) * route.period(), wagons: between(seed, 0, 9, 26.0, 60.0) as i32, seed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{country::Prairie,traffic::size};
    use guns_world::towns::Towns;

    #[test]
    fn an_hour_of_opposing_traffic_on_ten_parked_streets() {
        let read = |file| std::fs::read(format!("{}/../../assets/world/{file}",env!("CARGO_MANIFEST_DIR"))).unwrap();
        let roads = Roads::read(&read("alaska.gwr")).unwrap();
        let towns = Towns::read(&read("alaska.gwt")).unwrap();
        let mut parking = Parking::new();
        crate::streets::kerb_cars(&roads,&towns,|w,d,offset,_,_| parking.entry(w).or_default().push((d,offset)));
        let mut streets = 0;
        let mut waits = 0;
        for (&way,row) in &parking {
            let street = &roads.ways[way];
            if street.one_way || street.length<120. || street.length>230. || row.len()<2 { continue; }
            let mut cars = [true,false].map(|forward| {
                let trip = [Leg { way,forward }];
                let line = lay(&roads,&trip,12.,&Prairie);
                let path = Route::passing(line,Surface::Paved,&Manner::road(Surface::Paved,12.),&Prairie,
                    &bays(&roads,&trip,&parking),1.3);
                let v = Vehicle::new(Shape::Bus,0.,u32::from(forward));
                Road { route: path.into(), vehicles: vec![v], train: None }
            });
            let parked = bays(&roads,&[Leg { way,forward: true }],&parking);
            let mut approaches = Vec::new();
            for step in 0..3600*120 {
                let time = f64::from(step)*guns_core::DT;
                approaches.clear();
                for car in &cars { car.approaches(time,&mut approaches); }
                for car in &mut cars {
                    car.yield_to(&[],&[],&[],&approaches,time,guns_core::DT);
                    let v = &car.vehicles[0];
                    assert!(v.stood<30.,"way {way}, {time}");
                    waits+=usize::from(v.stood>0.);
                    let front = car.route.at_time(time+v.ahead);
                    let back = car.route.at_distance(front.along-6.);
                    let axis = (front.at-back.at).unit_or(front.vel.unit());
                    let (nose,length) = size(v.shape);
                    let middle = front.at+axis*(nose-length*0.5);
                    for bay in &parked {
                        let delta = bay.at-middle;
                        if delta.length_sq()>100. { continue; }
                        // Project both footprints onto all four separating axes.
                        let right = V3::UP.cross(axis);
                        let side = V3::UP.cross(bay.forward);
                        let gap = [axis,right,bay.forward,side].into_iter().map(|n|
                            delta.dot(n).abs()-axis.dot(n).abs()*length*0.5-right.dot(n).abs()*1.3
                            -bay.forward.dot(n).abs()*2.35-side.dot(n).abs()*0.925).fold(f64::MIN,f64::max);
                        assert!(gap>=0.3,"way {way}, {time}, clearance {gap}");
                    }
                }
            }
            streets+=1;
            if streets==10 { break; }
        }
        assert_eq!(streets,10);
        assert!(waits>0);
    }
}
