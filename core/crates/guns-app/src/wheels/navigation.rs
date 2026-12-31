//! Route from a road position to another, including the partial roads at either end.
use guns_core::math::{atan2, sq};
use guns_render::guns_world::roads::{Kind, Roads};
use std::collections::BinaryHeap;
use std::cmp::Reverse;
use std::sync::Arc;

type Point = [f64; 2];
const ARRIVAL_RADIUS: f64 = 20.;

#[derive(Clone, Debug)]
pub(super) struct Navigation {
    pub path: Arc<[Point]>,
    pub next: usize,
    pub remaining: f64,
    distances: Arc<[f64]>,
    // Each clone keeps its own last point on the gravel, even when the
    // navigation cursor follows a car cutting across a meadow.
    last_safe: usize,
}

fn distance(a: Point, b: Point) -> f64 {
    (sq(a[0]-b[0])+sq(a[1]-b[1])).sqrt()
}

impl Navigation {
    pub fn plan(roads: &Roads, from: Point, to: Point) -> Option<Self> {
        Self::route(roads, from, to, false)
    }

    /// Use the selected way rather than snapping back to an arbitrary branch at a fork.
    pub(super) fn departure_lane(roads: &Roads, from: Point, to: Point) -> Option<Self> {
        Self::route(roads, from, to, true)
    }

    fn route(roads: &Roads, from: Point, to: Point, lane: bool) -> Option<Self> {
        let start = roads.nearest_drivable(from, 0.0, 4000.0)?;
        let end = roads.nearest_drivable(to, 0.0, 4000.0)?;
        if distance(start.centre, end.centre) < 35.0 { return None }
        let first = &roads.ways[start.way];
        let last = &roads.ways[end.way];
        let mut pieces = Vec::new();
        if start.way == end.way && (!first.one_way || start.along < end.along) {
            pieces.push((start.way, start.along, end.along));
        } else {
            let mut cost = vec![f64::INFINITY; roads.nodes.len()];
            let mut prev = vec![None; cost.len()];
            let mut queue = BinaryHeap::new();
            let key = |d: f64, node| Reverse(((d*1000.0) as u64, node));
            cost[first.to] = first.length - start.along;
            queue.push(key(cost[first.to], first.to));
            if !first.one_way {
                cost[first.from] = start.along;
                queue.push(key(start.along, first.from));
            }
            while let Some(Reverse((d,n))) = queue.pop() {
                if d != (cost[n]*1000.0) as u64 { continue }
                for &id in roads.at(n) {
                    let id = id as usize;
                    let way = &roads.ways[id];
                    if way.tunnel || matches!(way.kind,Kind::Rail|Kind::Taxiway) || way.one_way && way.from != n { continue }
                    let other = if way.from == n { way.to } else { way.from };
                    let total = cost[n] + way.length;
                    if total < cost[other] {
                        cost[other] = total;
                        prev[other] = Some((n,id));
                        queue.push(key(total, other));
                    }
                }
            }
            let back = !last.one_way && cost[last.to]+last.length-end.along < cost[last.from]+end.along;
            let mut n = if back { last.to } else { last.from };
            if !cost[n].is_finite() { return None }
            pieces.push((end.way, if back { last.length } else { 0.0 }, end.along));
            while let Some((source,id)) = prev[n] {
                let way = &roads.ways[id];
                let (a,b) = if way.from == source { (0.0,way.length) } else { (way.length,0.0) };
                pieces.push((id,a,b));
                n = source;
            }
            pieces.push((start.way,start.along,if first.from == n { 0.0 } else { first.length }));
            pieces.reverse();
        }
        // Clear the junction before placing a vehicle. The rest of the way is
        // sampled on the right in either direction, including reverse traversal.
        let mut path = if lane { Vec::new() } else { vec![start.centre] };
        for (id,a,b) in pieces {
            let count = ((b-a).abs()/12.0).ceil() as usize;
            for i in 1..=count {
                let (mut p,h) = roads.along(id,a+(b-a)*i as f64/count as f64);
                if lane {
                    if path.is_empty() && distance(start.centre,p) < 10. { continue; }
                    let right = roads.ways[id].right_lane() * (b-a).signum();
                    let (s,c) = guns_core::math::sin_cos(h);
                    p = [p[0]+right*c,p[1]-right*s];
                }
                if path.last().is_none_or(|&prev| distance(prev,p) > 0.5) { path.push(p) }
            }
        }
        Self::from_path(path)
    }

    pub fn from_path(path: Vec<Point>) -> Option<Self> {
        if path.len() < 2 { return None }
        let mut distances = vec![0.0;path.len()];
        for i in (1..path.len()).rev() {
            distances[i-1] = distances[i] + distance(path[i],path[i-1]);
        }
        Some(Self { remaining: distances[0], next: 1, path: path.into(), distances: distances.into(), last_safe: 0 })
    }

    // Stay on the two segments beside the tracked vertex. A global nearest
    // search can put a car on the other side of a switchback.
    fn on_road(&self, at: Point) -> Option<f64> {
        let mut best = None;
        let mut error = 15.0;
        for i in self.next.saturating_sub(2)..self.next {
            let [x,z] = self.path[i];
            let dx = self.path[i+1][0]-x;
            let dz = self.path[i+1][1]-z;
            let len2 = dx*dx + dz*dz;
            if len2 < 1e-9 { continue }
            // A blocked grid can put a recovering buggy behind point zero.
            let start = if i == 0 { -40./len2.sqrt() } else { 0. };
            let t = (((at[0]-x)*dx + (at[1]-z)*dz)/len2).clamp(start,1.);
            let offset = distance(at,[x+t*dx,z+t*dz]);
            if offset <= error {
                error = offset;
                best = Some(self.distances[i] - t*len2.sqrt());
            }
        }
        best
    }

    pub(super) fn lead(&self, at: Point, other: &Self, there: Point) -> Option<i64> {
        if !Arc::ptr_eq(&self.path,&other.path) { return None }
        let metres = (other.on_road(there)? - self.on_road(at)?).round() as i64;
        gap_cue(metres)
    }

    // Start from the parked driver's tracked bend. A nearby road in space
    // may be hundreds of metres ahead along the other side of a hairpin.
    pub(super) fn behind(&self, parked: Point, clear: impl Fn(Point) -> bool) -> Option<(Point,f64)> {
        let remaining = self.on_road(parked)?;
        let index = (self.next.saturating_sub(6)..self.next).rev().find(|&i| {
            let at = self.path[i];
            (9.0..=18.0).contains(&(self.distances[i]-remaining))
                && (9.0..=18.0).contains(&distance(at,parked))
                && distance(at,self.path[self.path.len()-1]) > ARRIVAL_RADIUS + 1.
                && clear(at)
        })?;
        let [x,z] = self.path[index];
        let [a,b] = self.path[index+1];
        Some(([x,z],atan2(a-x,b-z)))
    }

    pub fn heading(&self) -> f64 {
        let a = self.path[0];
        let b = self.path[1];
        atan2(b[0]-a[0], b[1]-a[1])
    }

    pub fn ahead(&self) -> Point { self.path[(self.next+16).min(self.path.len()-1)] }

    pub(super) fn metres_to_arrival(&self) -> f64 {
        (self.remaining - ARRIVAL_RADIUS).ceil().max(1.)
    }

    pub(super) fn off_road(&self, at: Point) -> bool {
        self.on_road(at).is_none()
    }

    // Search backwards only. The two buggies may have left the road at the
    // same bend, and a walker may be standing beside the parked car.
    pub(super) fn recover(&mut self, occupied: [Point;2]) -> (Point,f64) {
        let clear = |p| occupied.iter().all(|&other| distance(p,other) >= 9.);
        let index = (0..=self.last_safe).rev().find(|&i| clear(self.path[i])).unwrap_or(0);
        let [x,z] = self.path[index];
        let [a,b] = self.path[index+1];
        let heading = atan2(a-x,b-z);
        let mut at = [x,z];
        // At the very start there may be no earlier sample. Extend the
        // starting tangent behind the pair rather than spawn on a player.
        if !clear(at) {
            let (s,c) = guns_core::math::sin_cos(heading);
            for back in [10.,20.,30.,40.] {
                at = [x-back*s,z-back*c];
                if clear(at) { break }
            }
        }
        self.last_safe = index;
        self.next = index+1;
        self.remaining = self.distances[index] + distance(at,[x,z]);
        (at,heading)
    }

    pub fn update(&mut self, at: Point) -> bool {
        let nearest = (self.next.saturating_sub(6)..(self.next+36).min(self.path.len()))
            .min_by(|&a,&b| distance(at,self.path[a]).total_cmp(&distance(at,self.path[b]))).unwrap_or(0);
        self.next = (nearest+1).min(self.path.len()-1);
        if distance(at,self.path[nearest]) <= 7. && nearest+1 < self.path.len()
            && distance(self.path[nearest],self.path[self.path.len()-1]) > ARRIVAL_RADIUS {
            self.last_safe = nearest;
        }
        self.remaining = distance(at,self.path[self.next]) + self.distances[self.next];
        distance(at,self.path[self.path.len()-1]) < ARRIVAL_RADIUS
    }
}

fn gap_cue(metres: i64) -> Option<i64> {
    (metres.abs() >= 25).then_some(metres)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regroup_never_lands_in_the_finish_circle_on_a_folded_road() {
        let mut route = Navigation::from_path(vec![[0.,0.],[0.,4.],[0.,8.],[0.,12.],
            [0.,16.],[0.,20.],[0.,24.],[0.,100.],[3.,100.],[3.,0.]]).unwrap();
        let parked = [0.,24.];
        assert!(!route.update(parked));
        assert_eq!(route.behind(parked, |_| true),None);
    }

    #[test]
    fn two_resets_at_the_start_clear_the_parked_car_and_walker() {
        let mut route = Navigation::from_path(vec![[0.,0.],[0.,4.],[0.,100.]]).unwrap();
        let other = [[0.,0.],[0.,-15.]];
        let (at,heading) = route.recover(other);
        assert!(other.iter().all(|p|distance(*p,at)>=9.));
        assert!(at[1] < 0. && heading.abs() < 0.01);
        assert!(!route.off_road(at));
    }

    #[test]
    fn countdown_ends_at_the_edge_of_the_arrival_circle() {
        let mut route = Navigation::from_path(vec![[0.,0.],[0.,40.]]).unwrap();
        assert_eq!(route.metres_to_arrival(),20.);
        assert!(!route.update([0.,20.]));
        assert_eq!(route.metres_to_arrival(),1.);
        assert!(route.update([0.,20.1]));
    }

    #[test]
    fn gap_matches_lean() {
        for row in include_str!("../../../../lean/vectors/gap.txt").lines() {
            let (gap, cue) = row.split_once(' ').unwrap();
            assert_eq!(gap_cue(gap.parse().unwrap()).unwrap_or(0),cue.parse::<i64>().unwrap());
        }
    }

    #[test]
    fn gap_follows_the_bend_and_ignores_lateral_distance() {
        let path = vec![[0.,0.],[100.,0.],[100.,10.],[0.,10.]];
        let mut a = Navigation::from_path(path.clone()).unwrap();
        let mut b = a.clone();
        let (first,second) = ([40.,-3.],[40.,14.]);
        a.update(first);
        b.update(second);
        assert_eq!(a.lead(first,&b,second),Some(-130));
        assert_eq!(b.lead(second,&a,first),Some(130));
        assert_eq!(a.lead(first,&b,[40.,30.]),None);
        assert_eq!(a.lead(first,&a,[44.,0.]),None);
        let separate = Navigation::from_path(path).unwrap();
        assert_eq!(separate.lead(first,&b,second),None);
    }

    #[test]
    fn departure_clears_the_junction_on_the_right_in_both_directions() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        let roads = Roads::read(&bytes).unwrap();
        let (id, way) = roads.ways.iter().enumerate().find(|(id,w)| {
            if w.tunnel || w.one_way || w.lanes != 2 || w.length < 200. { return false; }
            let a = roads.along(*id, 30.).0;
            let b = roads.along(*id, 150.).0;
            distance(a,b) > 119.9 && [a,b].iter().all(|&p| {
                roads.nearest_drivable(p,0.,20.).is_some_and(|s| s.way == *id)
            })
        }).unwrap();
        for (start,end) in [(30.,150.),(150.,30.)] {
            let a = roads.along(id,start).0;
            let b = roads.along(id,end).0;
            let path = Navigation::departure_lane(&roads,a,b).unwrap();
            let p = path.path[0];
            assert!(distance(a,p) >= 10.);
            // The 120 m chord can cut a bend. Compare with the actual
            // lane at the departure point and its local direction.
            let spot = roads.nearest_drivable(p, path.heading(), 10.).unwrap();
            assert_eq!(spot.way, id);
            assert!(distance(p,spot.at) < 0.1);
            assert!((distance(p,spot.centre)-way.right_lane()).abs() < 0.1);
            assert!(distance(path.path[1],b) < distance(p,b));
        }
    }

    #[test]
    fn reverse_on_a_one_way_requires_going_round() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwr")).unwrap();
        let roads = Roads::read(&bytes).unwrap();
        for (id, way) in roads.ways.iter().enumerate() {
            if !way.one_way || way.length < 200.0 || way.tunnel || way.from == way.to { continue }
            let a = roads.along(id, way.length * 0.3).0;
            let b = roads.along(id, way.length * 0.7).0;
            if [a, b].iter().any(|&p| roads.nearest_drivable(p, 0.0, 20.0).is_none_or(|s| s.way != id)) { continue }
            let Some(forward) = Navigation::plan(&roads, a, b) else { continue };
            let Some(back) = Navigation::plan(&roads, b, a) else { continue };
            assert!(forward.remaining < 0.45 * way.length);
            assert!(back.remaining > 0.55 * way.length);
            assert!(distance(back.path[1], roads.along(id, 0.7 * way.length + 12.0).0) < 3.0);
            return
        }
        panic!("no Alaska one-way road with a return path");
    }
}
