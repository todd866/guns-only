//! A way that something travels round and round, and its timetable. Where a car is follows from the
//! time alone, so every replay and every photograph finds it in the same place.

use crate::country::Country;
use guns_core::math::sin_cos;
use guns_core::{V3, v3};

/// What the way is made of, which decides how much dust it raises.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Surface {
    Paved,
    Gravel,
    #[default]
    Dirt,
    Water,
    Rail,
}

/// How a way is driven.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    pub surface: Surface,
    /// Speed on the straight, m/s.
    pub top: f64,
    /// Metres from the middle of the way to the middle of the driver's own side. Right is positive.
    pub side: f64,
    /// Radius of the turn at each end, metres.
    pub turn: f64,
    /// How hard it corners, speeds up and slows down, m/s².
    pub corner: f64,
    pub push: f64,
    pub brake: f64,
}

impl Manner {
    pub fn road(surface: Surface, top: f64) -> Manner {
        Manner { surface, top, side: 1.3, turn: 5.5, corner: 2.4, push: 1.3, brake: 2.2 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: V3,
    /// Seconds and metres since the start.
    time: f64,
    along: f64,
    /// How much dust wheels raise here.
    dust: f64,
}

/// One point of a way as it is laid out: where, how far to the right of the middle to keep, how fast it is
/// driven, how dusty it is, and its height where that is not the ground's.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    pub at: [f64; 2],
    pub side: f64,
    pub top: f64,
    pub dust: f64,
    pub height: Option<f64>,
}

/// Where a traveller is, and how it moves.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: V3,
    pub vel: V3,
    /// Metres since the start of the way.
    pub along: f64,
    pub dust: f64,
}

/// A closed way: out along one side and back along the other, or once round.
#[derive(Clone, Debug)]
pub struct Route {
    pub surface: Surface,
    /// Nobody turns round at the end: they leave the way there, and others join it at the start.
    pub through: bool,
    /// The first again at the end, one period later.
    marks: Vec<Mark>,
    pub(crate) narrow: Vec<crate::trips::Passage>,
    /// A ball that holds all of it.
    pub centre: V3,
    pub reach: f64,
}

const STEP: f64 = 4.0;
/// Below this nothing on a road goes.
const CRAWL: f64 = 1.5;

type Line = Vec<[f64; 2]>;

fn away(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (x, y) = (b[0] - a[0], b[1] - a[1]);
    (x * x + y * y).sqrt()
}

pub fn length(line: &[[f64; 2]]) -> f64 {
    line.windows(2).map(|w| away(w[0], w[1])).sum()
}

/// The same line with a point every `step` metres or a little less, ends kept.
pub fn evenly(line: &[[f64; 2]], step: f64) -> Line {
    let long = length(line);
    let parts = (long / step).ceil().max(1.0) as usize;
    let mut out = Vec::with_capacity(parts + 1);
    let (mut k, mut walked) = (0, 0.0);
    for i in 0..=parts {
        let want = long * i as f64 / parts as f64;
        while k + 2 < line.len() && walked + away(line[k], line[k + 1]) < want {
            walked += away(line[k], line[k + 1]);
            k += 1;
        }
        let (a, b) = (line[k], line[(k + 1).min(line.len() - 1)]);
        let t = ((want - walked) / away(a, b).max(1e-9)).clamp(0.0, 1.0);
        out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
    }
    out
}

/// Take the corners off, as wheels do. The ends stay, unless it is a ring.
fn eased(mut line: Line, times: usize, ring: bool) -> Line {
    let n = line.len();
    let mut next = line.clone();
    for _ in 0..times {
        for k in 0..n {
            if !ring && (k == 0 || k == n - 1) {
                continue;
            }
            let (a, b, c) = (line[(k + n - 1) % n], line[k], line[(k + 1) % n]);
            next[k] = [(a[0] + 2.0 * b[0] + c[0]) * 0.25, (a[1] + 2.0 * b[1] + c[1]) * 0.25];
        }
        core::mem::swap(&mut line, &mut next);
    }
    line
}

/// Unit vector along the line at one of its points.
fn heading(line: &[[f64; 2]], k: usize) -> [f64; 2] {
    let (a, b) = (line[k.saturating_sub(1)], line[(k + 1).min(line.len() - 1)]);
    let long = away(a, b).max(1e-9);
    [(b[0] - a[0]) / long, (b[1] - a[1]) / long]
}

impl Route {
    /// Out along a road on the driver's own side, round at the end, and back along the other.
    pub fn there_and_back(road: &[[f64; 2]], manner: &Manner, land: &dyn Country) -> Route {
        let middle = eased(evenly(road, STEP), 14, false);
        let last = middle.len() - 1;
        // Swing out before the turn, so that it is as wide as the wheels need.
        let beside = |k: usize, hand: f64| {
            let to_end = (k.min(last - k) as f64 * STEP / 22.0).min(1.0);
            let ease = to_end * to_end * (3.0 - 2.0 * to_end);
            let off = hand * (manner.turn + (manner.side - manner.turn) * ease);
            let [x, y] = heading(&middle, k);
            [middle[k][0] + y * off, middle[k][1] - x * off]
        };
        let mut line: Line = Vec::with_capacity(middle.len() * 2 + 16);
        let turn = |line: &mut Line, k: usize, ahead: [f64; 2]| {
            let steps = (core::f64::consts::PI * manner.turn / 2.5).ceil().max(4.0) as usize;
            for i in 1..steps {
                let (s, c) = sin_cos(core::f64::consts::PI * i as f64 / steps as f64);
                let [x, y] = ahead;
                line.push([middle[k][0] + (y * c + x * s) * manner.turn, middle[k][1] + (y * s - x * c) * manner.turn]);
            }
        };
        line.extend((0..=last).map(|k| beside(k, 1.0)));
        turn(&mut line, last, heading(&middle, last));
        line.extend((0..=last).rev().map(|k| beside(k, -1.0)));
        turn(&mut line, 0, heading(&middle, 0).map(|v| -v));
        Route::timed(line, manner, land)
    }

    /// Round and round a ring.
    pub fn round(ring: &[[f64; 2]], step: f64, manner: &Manner, land: &dyn Country) -> Route {
        let mut closed = ring.to_vec();
        closed.push(ring[0]);
        let mut line = evenly(&closed, step);
        line.pop();
        Route::timed(eased(line, 6, true), manner, land)
    }

    /// From one end to the other. The points are to be a few metres apart.
    pub fn through(lay: Vec<Lay>, surface: Surface, manner: &Manner, land: &dyn Country) -> Route {
        Self::passing(lay,surface,manner,land,&[],0.)
    }

    pub(crate) fn passing(mut lay: Vec<Lay>, surface: Surface, manner: &Manner, land: &dyn Country,
                          bays: &[crate::trips::Bay], half: f64) -> Route {
        let n = lay.len();
        for _ in 0..6 {
            let mut before = lay[0];
            for k in 1..n - 1 {
                let (a, b, c) = (before, lay[k], lay[k + 1]);
                before = b;
                let mean = |f: &dyn Fn(&Lay) -> f64| (f(&a) + 2.0 * f(&b) + f(&c)) * 0.25;
                lay[k] = Lay { at: [mean(&|l| l.at[0]), mean(&|l| l.at[1])], side: mean(&|l| l.side), dust: mean(&|l| l.dust), ..b };
            }
        }
        let middle: Line = lay.iter().map(|l| l.at).collect();
        for (k, l) in lay.iter_mut().enumerate() {
            let [x, y] = heading(&middle, k);
            l.at = [l.at[0] + y * l.side, l.at[1] - x * l.side];
        }
        let narrow = crate::trips::make_room(&mut lay,bays,half);
        let mut route = Route::laid(&lay, surface, manner, land, false);
        route.narrow = narrow;
        route
    }

    fn timed(line: Line, manner: &Manner, land: &dyn Country) -> Route {
        let dust = if manner.surface == Surface::Dirt { 1.0 } else if manner.surface == Surface::Gravel { 0.8 } else { 0.0 };
        let lay: Vec<Lay> = line.into_iter().map(|at| Lay { at, side: 0.0, top: manner.top, dust, height: None }).collect();
        Route::laid(&lay, manner.surface, manner, land, true)
    }

    pub fn laid(lay: &[Lay], surface: Surface, manner: &Manner, land: &dyn Country, ring: bool) -> Route {
        let n = lay.len();
        // Past the end of an open way it goes on as it was.
        let at = |k: isize| lay[if ring { k.rem_euclid(n as isize) as usize } else { k.clamp(0, n as isize - 1) as usize }].at;
        // As fast as each bend allows, then no faster than one can get up to or slow down from.
        let mut speed: Vec<f64> = (0..n as isize)
            .map(|k| {
                let (a, b, c) = (at(k - 2), at(k), at(k + 2));
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
                let (lu, lv) = (away(a, b).max(1e-6), away(b, c).max(1e-6));
                let bend = (u[0] * v[1] - u[1] * v[0]).abs() / (lu * lv) * 2.0 / (lu + lv);
                let top = lay[k as usize].top;
                (manner.corner / bend.max(1e-6)).sqrt().clamp(CRAWL.min(top), top)
            })
            .collect();
        let rounds = if ring { 2 * n } else { n - 1 };
        for k in 0..rounds {
            let (a, b) = (k % n, (k + 1) % n);
            speed[b] = speed[b].min((speed[a] * speed[a] + 2.0 * manner.push * away(lay[a].at, lay[b].at)).sqrt());
        }
        for k in (0..rounds).rev() {
            let (a, b) = (k % n, (k + 1) % n);
            speed[a] = speed[a].min((speed[b] * speed[b] + 2.0 * manner.brake * away(lay[a].at, lay[b].at)).sqrt());
        }
        let (mut time, mut along) = (0.0, 0.0);
        let mut marks = Vec::with_capacity(n + 1);
        let (mut low, mut high) = (v3(f64::MAX, f64::MAX, f64::MAX), v3(f64::MIN, f64::MIN, f64::MIN));
        for k in 0..if ring { n + 1 } else { n } {
            let l = &lay[k % n];
            let [x, z] = l.at;
            let here = v3(x, l.height.unwrap_or_else(|| land.height(x, z)), z);
            marks.push(Mark { at: here, time, along, dust: l.dust });
            (low, high) = (v3(low.x.min(here.x), low.y.min(here.y), low.z.min(here.z)), v3(high.x.max(here.x), high.y.max(here.y), high.z.max(here.z)));
            let step = away(l.at, at(k as isize + 1));
            along += step;
            time += step / (0.5 * (speed[k % n] + speed[(k + 1) % n]));
        }
        Route { surface, through: !ring, marks, narrow: Vec::new(), centre: (low + high) * 0.5, reach: (high - low).length() * 0.5 }
    }

    /// How much of something is there, 0..1: on a way that is left at the end, things come and go over its
    /// first and last stretch.
    pub fn presence(&self, along: f64) -> f64 {
        if !self.through {
            return 1.0;
        }
        (along.min(self.round_trip() - along) / 60.0).clamp(0.0, 1.0)
    }

    /// Seconds to go round once.
    pub fn period(&self) -> f64 {
        self.marks[self.marks.len() - 1].time
    }

    /// Metres round.
    pub fn round_trip(&self) -> f64 {
        self.marks[self.marks.len() - 1].along
    }

    fn between(&self, k: usize, t: f64) -> Spot {
        let (a, b) = (&self.marks[k], &self.marks[k + 1]);
        let way = b.at - a.at;
        // The way it points turns smoothly from one stretch to the next.
        let n = self.marks.len() - 1;
        let before = if k > 0 { a.at - self.marks[k - 1].at } else if self.through { way } else { a.at - self.marks[n - 1].at };
        let after = if k + 2 <= n { self.marks[k + 2].at - b.at } else if self.through { way } else { self.marks[1].at - b.at };
        let unit = |v: V3| v.unit_or(V3::FORWARD);
        let (u, v, w) = (unit(before), unit(way), unit(after));
        let turned = if t < 0.5 { (u + v).lerp(v * 2.0, t * 2.0) } else { (v * 2.0).lerp(v + w, t * 2.0 - 1.0) };
        let speed = way.length() / (b.time - a.time).max(1e-6);
        Spot { at: a.at + way * t, vel: unit(turned) * speed, along: a.along + (b.along - a.along) * t, dust: a.dust }
    }

    /// Whether anything on it raises dust.
    pub fn dusty(&self) -> bool {
        self.marks.iter().any(|m| m.dust > 0.0)
    }

    /// Where a traveller is that set out at zero.
    pub fn at_time(&self, time: f64) -> Spot {
        let t = time.rem_euclid(self.period());
        let k = self.marks.partition_point(|m| m.time <= t).clamp(1, self.marks.len() - 1) - 1;
        self.on_mark(k, t)
    }

    fn on_mark(&self, k: usize, t: f64) -> Spot {
        let (a, b) = (self.marks[k].time, self.marks[k + 1].time);
        self.between(k, ((t - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
    }

    /// And the place so many metres round, for what is towed.
    pub fn at_distance(&self, along: f64) -> Spot {
        let d = if self.through { along.clamp(0.0, self.round_trip()) } else { along.rem_euclid(self.round_trip()) };
        let k = self.marks.partition_point(|m| m.along <= d).clamp(1, self.marks.len() - 1) - 1;
        let (a, b) = (self.marks[k].along, self.marks[k + 1].along);
        self.between(k, ((d - a) / (b - a).max(1e-6)).clamp(0.0, 1.0))
    }

    /// Looks back along the way, each time a little earlier than the last.
    pub fn back_from(&self, time: f64) -> Back<'_> {
        let t = time.rem_euclid(self.period());
        let k = self.marks.partition_point(|m| m.time <= t).clamp(1, self.marks.len() - 1) - 1;
        Back { route: self, k, rounds: time - t }
    }
}

/// Finds one earlier place after another without searching for each.
pub struct Back<'a> {
    route: &'a Route,
    k: usize,
    /// Time at which the round that `k` is in began.
    rounds: f64,
}

impl Back<'_> {
    /// Must not be later than the time before.
    pub fn at(&mut self, time: f64) -> Spot {
        let mut t = time - self.rounds;
        while t < self.route.marks[self.k].time {
            if self.k == 0 {
                self.k = self.route.marks.len() - 1;
                self.rounds -= self.route.period();
                t += self.route.period();
            }
            self.k -= 1;
        }
        // The way it points need not turn smoothly for dust, which saves most of the work.
        let (a, b) = (&self.route.marks[self.k], &self.route.marks[self.k + 1]);
        let gap = (b.time - a.time).max(1e-6);
        let u = ((t - a.time) / gap).clamp(0.0, 1.0);
        Spot { at: a.at + (b.at - a.at) * u, vel: (b.at - a.at) * (1.0 / gap), along: a.along + (b.along - a.along) * u, dust: a.dust }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;

    fn bent() -> Route {
        let road = [[0.0, 0.0], [300.0, 0.0], [300.0, 260.0], [700.0, 400.0]];
        Route::there_and_back(&road, &Manner::road(Surface::Dirt, 18.0), &Prairie)
    }

    #[test]
    fn a_car_keeps_right_and_slows_for_bends() {
        let r = bent();
        let speeds: Vec<f64> = (0..(r.period() * 4.0) as usize).map(|k| r.at_time(k as f64 * 0.25).vel.length()).collect();
        assert!(speeds.iter().any(|v| *v > 17.0) && speeds.iter().all(|v| *v < 18.1));
        let first = r.at_time(8.0);
        assert!(first.vel.x > 5.0 && (first.at.z + 1.3).abs() < 0.2, "{first:?}");
        // The way back is on the other side.
        let home = r.at_distance(r.round_trip() - 100.0);
        assert!(home.vel.x < -3.0 && (home.at.z - 1.3).abs() < 0.3, "{home:?}");
    }

    #[test]
    fn it_never_jumps_and_never_spins() {
        let r = bent();
        let mut before = r.at_time(-1.0 / 60.0);
        for k in 0..(r.period() * 60.0) as usize + 60 {
            let now = r.at_time(k as f64 / 60.0);
            assert!((now.at - before.at).length() < 0.35, "at {k}");
            assert!(now.vel.unit().dot(before.vel.unit()) > 0.99, "at {k}: {before:?} {now:?}");
            before = now;
        }
    }

    #[test]
    fn looking_back_finds_the_same_places() {
        let r = bent();
        let start = r.period() * 2.0 + 3.0;
        let mut back = r.back_from(start);
        for k in 0..900 {
            let t = start - k as f64 * 0.31;
            assert!((back.at(t).at - r.at_time(t).at).length() < 1e-6, "{k}");
        }
    }
}
