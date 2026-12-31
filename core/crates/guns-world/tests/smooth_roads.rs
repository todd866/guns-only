//! What a wheel feels on the roads of the Alaska map: no steps, and no slope that is not there in truth.
//!
//! `cargo test -p guns-world --test smooth_roads --profile quick -- --nocapture` prints what is left to mend.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use guns_core::math;
use guns_world::roads::{Kind, Roads};
use guns_world::{Ground, Pack, maps};

struct Place {
    ground: Ground,
    roads: Roads,
}

static ALASKA: LazyLock<Place> = LazyLock::new(|| {
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    Place { ground: Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap(), roads: Roads::read(&read("alaska.gwr")).unwrap() }
});

/// Metres between the places where the height is read.
const APART: f64 = 0.25;
/// What a car feels as a bump, metres.
const STEP: f64 = 0.05;
/// The steepest that a street is, unless it is really steeper.
const STEEP: f64 = 0.12;

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (math::sq(a[0] - b[0]) + math::sq(a[1] - b[1])).sqrt()
}

impl Place {
    /// Height of the road so far along a way and so far to the right of its middle.
    fn height(&self, way: usize, metres: f64, right: f64) -> f64 {
        if self.roads.ways[way].bridge {
            return self.roads.deck(way, metres, &self.ground);
        }
        let ([e, n], heading) = self.roads.along(way, metres);
        let (s, c) = math::sin_cos(heading);
        self.ground.height(e + c * right, n - s * right)
    }

    fn open(&self, way: usize) -> bool {
        let w = &self.roads.ways[way];
        !w.tunnel && !matches!(w.kind, Kind::Rail | Kind::Taxiway)
    }

    /// The shortest way by road: the ways, and whether each is driven from its beginning.
    fn route(&self, from: [f64; 2], to: [f64; 2]) -> Vec<(usize, bool)> {
        let r = &self.roads;
        let far = |n: usize, p: [f64; 2]| apart(r.nodes[n].at, p);
        // On the net that all are part of, and not some yard's own.
        let main = |w: usize| (r.ways[w].kind as u8) <= Kind::Tertiary as u8;
        let nearest = |p| (0..r.nodes.len()).filter(|n| r.at(*n).iter().any(|w| main(*w as usize))).min_by(|a, b| far(*a, p).total_cmp(&far(*b, p))).unwrap();
        let (start, goal) = (nearest(from), nearest(to));
        let mut best = vec![(f64::MAX, usize::MAX); r.nodes.len()];
        best[start].0 = 0.0;
        let mut next = BTreeSet::from([(0u64, start)]);
        while let Some((_, n)) = next.pop_first() {
            for w in r.at(n).iter().map(|w| *w as usize).filter(|w| self.open(*w)) {
                let way = &r.ways[w];
                if way.one_way && way.from != n {
                    continue;
                }
                let other = if way.from == n { way.to } else { way.from };
                // Main roads where there are any.
                let long = best[n].0 + way.length * if (way.kind as u8) < Kind::Street as u8 || way.kind == Kind::Link { 1.0 } else { 1.6 };
                if long < best[other].0 {
                    best[other] = (long, w);
                    next.insert(((long * 100.0) as u64, other));
                }
            }
        }
        let (mut out, mut n) = (Vec::new(), goal);
        while n != start {
            let w = best[n].1;
            assert!(w != usize::MAX, "no way by road");
            out.push((w, r.ways[w].to == n));
            n = if r.ways[w].to == n { r.ways[w].from } else { r.ways[w].to };
        }
        out.reverse();
        out
    }
}

#[derive(Default)]
struct Felt {
    km: f64,
    steps: Vec<(f64, [f64; 2])>,
    steep: Vec<(f64, [f64; 2])>,
    /// How much the slope changes from one ten metres to the next: the worst, and where.
    wave: (f64, [f64; 2]),
}

impl Felt {
    fn drive(&mut self, place: &Place, way: usize, right: f64) {
        let w = &place.roads.ways[way];
        let count = (w.length / APART) as usize;
        let h: Vec<f64> = (0..=count).map(|k| place.height(way, k as f64 * APART, right)).collect();
        let at = |k: usize| place.roads.along(way, k as f64 * APART).0.map(f64::round);
        for k in 1..count {
            let bump = h[k + 1] - 2.0 * h[k] + h[k - 1];
            if bump.abs() > STEP {
                self.steps.push((bump, at(k)));
            }
        }
        const TEN: usize = 40;
        for k in (0..count.saturating_sub(TEN)).step_by(TEN / 4) {
            let slope = (h[k + TEN] - h[k]) / 10.0;
            if slope.abs() > STEEP {
                self.steep.push((slope, at(k)));
            }
            if k + 2 * TEN <= count {
                let bend = (h[k + 2 * TEN] - h[k + TEN]) / 10.0 - slope;
                if bend.abs() > self.wave.0.abs() {
                    self.wave = (bend, at(k + TEN));
                }
            }
        }
        self.km += w.length / 1000.0;
    }

    /// From one way to the next, where they meet.
    fn cross(&mut self, place: &Place, (a, on): (usize, bool), (b, forward): (usize, bool)) {
        let end = |w: usize, last: bool| place.height(w, if last { place.roads.ways[w].length } else { 0.0 }, 0.0);
        let step = end(b, !forward) - end(a, on);
        if step.abs() > STEP {
            let w = &place.roads.ways[a];
            self.steps.push((step, place.roads.nodes[if on { w.to } else { w.from }].at));
        }
    }

    fn tell(&self, name: &str) {
        println!("{name}: {:.1} km, {} steps, {} places steeper than 12 %, slope changes by at most {:.1} % in ten metres at {:?}", self.km, self.steps.len(), self.steep.len(), self.wave.0 * 100.0, self.wave.1);
        let mut told: Vec<[f64; 2]> = Vec::new();
        for (what, list) in [("step", &self.steps), ("slope", &self.steep)] {
            let mut list = list.clone();
            list.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
            for (much, at) in list {
                if told.len() < 14 && told.iter().all(|t| apart(*t, at) > 60.0) {
                    println!("    {what} {much:.2} at {:.0}, {:.0}", at[0], at[1]);
                    told.push(at);
                }
            }
        }
    }
}

#[test]
fn a_car_feels_no_steps_on_the_main_roads() {
    let p = &*ALASKA;
    const GATE: [f64; 2] = [-35_230.0, -6_440.0];
    const CITY: [f64; 2] = [-39_900.0, -10_250.0];
    let mut bad = Vec::new();
    for (name, from, to) in [
        ("ramp to downtown", GATE, CITY),
        ("downtown to the port", CITY, [-39_430.0, -9_002.0]),
        ("ramp to Palmer by the Glenn Highway", GATE, [2_000.0, 32_000.0]),
        ("downtown to Portage by the Seward Highway", CITY, [9_000.0, -52_500.0]),
    ] {
        let mut felt = Felt::default();
        let route = p.route(from, to);
        for pair in route.windows(2) {
            felt.cross(p, pair[0], pair[1]);
        }
        for (w, forward) in route {
            let way = &p.roads.ways[w];
            let lane = 0.5 * way.width / f64::from(way.lanes.max(1));
            felt.drive(p, w, 0.0);
            felt.drive(p, w, if forward { lane } else { -lane });
        }
        felt.km *= 0.5;
        felt.tell(name);
        if !felt.steps.is_empty() || !felt.steep.is_empty() {
            bad.push(name);
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// The full Seward Highway corridor out of Anchorage — down Turnagain Arm, up the Girdwood spur, out Portage Glacier Road,
/// and up Turnagain Pass to the southern fine-map boundary — has no abrupt steps and stays drivable end to end.
#[test]
fn seward_highway_and_spurs_are_smooth_to_the_map_edge() {
    let p = &*ALASKA;
    const CITY: [f64; 2] = [-38_527.0, -10_311.0];
    for (name, from, to, min_km) in [
        ("Seward Highway to Girdwood town", CITY, [2_054.0, -38_735.0], 62.0),
        ("Seward Highway to Portage Lake", CITY, [16_575.0, -58_431.0], 83.0),
        ("Seward Highway to Turnagain Pass map edge", CITY, [-4_485.0, -60_597.0], 94.0),
    ] {
        let mut felt = Felt::default();
        let route = p.route(from, to);
        for pair in route.windows(2) {
            felt.cross(p, pair[0], pair[1]);
        }
        for (w, forward) in route {
            let way = &p.roads.ways[w];
            let lane = 0.5 * way.width / f64::from(way.lanes.max(1));
            felt.drive(p, w, 0.0);
            felt.drive(p, w, if forward { lane } else { -lane });
        }
        felt.km *= 0.5;
        felt.tell(name);
        assert!(felt.km >= min_km, "{name}: {:.1} km < {min_km}", felt.km);
        assert!(felt.steps.is_empty(), "{name} had {} steps", felt.steps.len());
        assert!(felt.steep.is_empty(), "{name} had {} steep spots", felt.steep.len());
    }
}

/// Every road and drive there is. A few may be left, and are printed.
#[test]
fn few_roads_anywhere_are_rough() {
    let p = &*ALASKA;
    let mut felt = Felt::default();
    for (w, way) in p.roads.ways.iter().enumerate().filter(|(w, way)| p.open(*w) && way.kind != Kind::Track) {
        felt.drive(p, w, 0.0);
        for n in [way.from, way.to] {
            let first = *p.roads.at(n).iter().find(|o| p.open(**o as usize)).unwrap() as usize;
            if first != w {
                felt.cross(p, (first, p.roads.ways[first].to == n), (w, way.from == n));
            }
        }
    }
    felt.tell("all roads but tracks");
    let steep = felt.steep.len() as f64 * 0.0025 / felt.km;
    println!("{:.2} % of their length is steeper than 12 %", 100.0 * steep);
    assert!(felt.steps.len() < 120 && felt.steps.iter().all(|s| s.0.abs() < 0.15) && steep < 0.006);
}

/// Where a road goes over another there is room to pass under it.
#[test]
fn there_is_room_under_most_bridges() {
    let (p, mut rooms) = (&*ALASKA, Vec::new());
    let r = &p.roads;
    for (b, bridge) in r.ways.iter().enumerate().filter(|(_, w)| w.bridge && !w.tunnel) {
        let mut on = 0.0;
        while on < bridge.length {
            let at = r.along(b, on).0;
            on += 1.0;
            for w in r.near(at, 0.6) {
                let below = &r.ways[w];
                let apart = [below.from, below.to].iter().all(|n| ![bridge.from, bridge.to].contains(n));
                if !below.bridge && !below.tunnel && apart && rooms.iter().all(|(_, a, c, _): &(f64, usize, usize, [f64; 2])| (*a, *c) != (b, w)) {
                    rooms.push((r.deck(b, on, &p.ground) - p.ground.height(at[0], at[1]), b, w, at.map(f64::round)));
                }
            }
        }
    }
    rooms.sort_by(|a, b| a.0.total_cmp(&b.0));
    let low = |m: f64| rooms.iter().filter(|r| r.0 < m).count();
    println!("{} crossings; {} with less than 1 m, {} than 3, {} than 4.5", rooms.len(), low(1.0), low(3.0), low(4.5));
    assert!(rooms.len() > 200 && low(1.0) < 5 && low(4.5) * 4 < rooms.len());
    for (room, b, w, at) in rooms.iter().take(20) {
        println!("    {room:.1} m at {at:?}: {:?} over {:?}, {:.0} m long", r.ways[*b].kind, r.ways[*w].kind, r.ways[*b].length);
    }
}

#[test]
fn runways_are_where_the_ground_is() {
    let p = &*ALASKA;
    for r in maps::ALASKA.runways {
        for k in 0..=10 {
            let at = r.point(r.length * f64::from(k) / 10.0, 0.0);
            let under = p.ground.height(at.x, at.z);
            assert!((under - at.y).abs() < 0.06, "{} {:?}: {under:.2} under {:.2}", r.field, r.names, at.y);
        }
    }
}
