//! A way through the air, and its timetable: straight legs with round corners, each part flown at its own height and
//! speed. Where somebody is on it follows from the time alone.

use crate::country::Country;
use guns_core::math::{G0, TAU, atan2, cos, sin, tan, wrap_pi};
use guns_core::{V3, v3};

/// A place on the way: east and north, metres above the sea, and how fast it is passed, m/s.
#[derive(Clone, Copy, Debug)]
pub struct Fix {
    pub at: [f64; 2],
    pub height: f64,
    pub speed: f64,
    /// How wide the corner here is, metres.
    pub turn: f64,
    /// `height` is counted from the ground, all the way from here to the next one.
    pub over: bool,
    /// Seconds he stands here.
    pub waits: f64,
}

pub const fn fix(east: f64, north: f64, height: f64, speed: f64, turn: f64) -> Fix {
    Fix { at: [east, north], height, speed, turn, over: false, waits: 0.0 }
}

impl Fix {
    /// The height is above the ground.
    pub const fn over(self) -> Fix {
        Fix { over: true, ..self }
    }
    pub const fn waits(self, seconds: f64) -> Fix {
        Fix { waits: seconds, ..self }
    }
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: V3,
    speed: f64,
    time: f64,
    /// How sharply the way turns from here, right positive, 1/m, and where it points.
    bends: f64,
    heading: f64,
}

pub struct Airway {
    marks: Vec<Mark>,
    /// It ends where it began, and goes on.
    pub ring: bool,
}

/// Where somebody is, how he moves, and how far he leans, right positive.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: V3,
    pub vel: V3,
    pub heading: f64,
    pub bank: f64,
}

/// Metres between the places where the ground is asked for its height.
const LOOKS: f64 = 150.0;
/// Nobody goes slower than this until he has stopped.
const CRAWL: f64 = 1.0;
/// Seconds either side over which a corner in height is rounded, and a roll into a turn takes.
const EASE: f64 = 2.2;

fn put(marks: &mut Vec<Mark>, at: [f64; 2], height: f64, speed: f64, waits: f64) {
    let at = v3(at[0], height, at[1]);
    let (time, near) = marks.last().map_or((0.0, false), |m| {
        let far = (at - m.at).flat().length();
        (m.time + 2.0 * far / (m.speed + speed).max(2.0 * CRAWL), far < 0.05)
    });
    if !near {
        marks.push(Mark { at, speed: speed.max(CRAWL), time, bends: 0.0, heading: 0.0 });
    }
    if waits > 0.0 {
        let last = *marks.last().expect("just put there");
        marks.push(Mark { time: last.time + waits, ..last });
    }
}

impl Airway {
    pub fn new(fixes: &[Fix], ring: bool, land: &dyn Country) -> Airway {
        let mut marks: Vec<Mark> = Vec::new();
        let n = fixes.len();
        let get = |k: usize| &fixes[k % n];
        let way = |a: &Fix, b: &Fix| [b.at[0] - a.at[0], b.at[1] - a.at[1]];
        let long = |v: [f64; 2]| (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-6);
        // How much of each leg the corner at its beginning takes.
        let cut = |k: usize| -> (f64, f64) {
            if !ring && (k == 0 || k + 1 >= n) {
                return (0.0, 0.0);
            }
            let (from, to) = (way(get(k + n - 1), get(k)), way(get(k), get(k + 1)));
            let turns = wrap_pi(atan2(to[0], to[1]) - atan2(from[0], from[1]));
            let most = 0.49 * long(from).min(long(to));
            ((get(k).turn * tan(0.5 * turns.abs().min(3.0))).min(most), turns)
        };
        let legs = if ring { n } else { n - 1 };
        for k in 0..legs {
            let (a, b) = (get(k), get(k + 1));
            let leg = way(a, b);
            let far = long(leg);
            let ahead = [leg[0] / far, leg[1] / far];
            let ground = |p: [f64; 2]| if a.over { land.height(p[0], p[1]) } else { 0.0 };
            let on = |d: f64| [a.at[0] + ahead[0] * d, a.at[1] + ahead[1] * d];
            let level = |d: f64| a.height + (b.height - a.height) * d / far;
            let speed = |d: f64| a.speed + (b.speed - a.speed) * d / far;
            let (start, _) = cut(k);
            let (stop, turns) = cut(k + 1);
            if k == 0 || start == 0.0 {
                put(&mut marks, on(start), level(start) + ground(on(start)), speed(start), if start == 0.0 { a.waits } else { 0.0 });
            }
            let end = far - stop;
            if a.over {
                let parts = ((end - start) / LOOKS).ceil().max(1.0) as i32;
                for i in 1..parts {
                    let d = start + (end - start) * f64::from(i) / f64::from(parts);
                    put(&mut marks, on(d), level(d) + ground(on(d)), speed(d), 0.0);
                }
            }
            if stop > 0.0 {
                put(&mut marks, on(end), level(end) + ground(on(end)), speed(end), 0.0);
                // Round the corner: from this leg onto the next, whose heights go on from the corner's.
                let c = get(k + 2);
                let next = way(b, c);
                let next_far = long(next);
                let radius = stop / tan(0.5 * turns.abs().min(3.0)).max(1e-6);
                let parts = (turns.abs() / 0.12).ceil().max(1.0) as i32;
                let heading = atan2(ahead[0], ahead[1]);
                let side = turns.signum();
                let from = on(end);
                let height_out = b.height + (c.height - b.height) * stop / next_far;
                let speed_out = b.speed + (c.speed - b.speed) * stop / next_far;
                for i in 1..=parts {
                    let t = f64::from(i) / f64::from(parts);
                    let turned = turns.abs() * t;
                    let (along, across) = (radius * sin(turned), side * radius * (1.0 - cos(turned)));
                    let (s, c) = (sin(heading), cos(heading));
                    let p = [from[0] + s * along + c * across, from[1] + c * along - s * across];
                    let g = if b.over { land.height(p[0], p[1]) } else { 0.0 };
                    put(&mut marks, p, level(end) + (height_out - level(end)) * t + g, speed(end) + (speed_out - speed(end)) * t, 0.0);
                }
            } else if !ring && k + 1 == legs {
                put(&mut marks, on(far), level(far) + if b.over { land.height(b.at[0], b.at[1]) } else { 0.0 }, b.speed, b.waits);
            }
        }
        if ring {
            let first = marks[0];
            put(&mut marks, [first.at.x, first.at.z], first.at.y, first.speed, 0.0);
            let (last, first) = (marks.len() - 1, marks[0]);
            marks[last].at = first.at;
        }
        // Whoever flies over rough ground looks ahead: he climbs before the hill and not on it.
        for _ in 0..if fixes.iter().any(|f| f.over) { 6 } else { 0 } {
            let heights: Vec<f64> = marks.iter().map(|m| m.at.y).collect();
            for k in 1..marks.len().saturating_sub(1) {
                if marks[k].speed > 15.0 {
                    marks[k].at.y = heights[k].max(0.5 * (heights[k - 1] + heights[k + 1]));
                }
            }
        }
        for k in 0..marks.len() {
            let to = marks.get(k + 1).map(|m| (m.at - marks[k].at).flat()).filter(|v| v.length() > 0.05);
            marks[k].heading = to.map_or_else(|| if k > 0 { marks[k - 1].heading } else { 0.0 }, V3::heading);
        }
        for k in 1..marks.len() {
            let far = (marks[k].at - marks[k - 1].at).flat().length();
            if far > 0.05 {
                marks[k - 1].bends = wrap_pi(marks[k].heading - marks[k - 1].heading) / far;
            }
        }
        // A long straight before a corner does not bend: only the short pieces of the corner do.
        for k in 0..marks.len().saturating_sub(1) {
            if (marks[k + 1].at - marks[k].at).flat().length() > 0.3 * LOOKS && marks[k].bends.abs() < 1.0 / 4_000.0 {
                marks[k].bends = 0.0;
            }
        }
        Airway { marks, ring }
    }

    /// How long it takes, seconds.
    pub fn lasts(&self) -> f64 {
        self.marks.last().map_or(1.0, |m| m.time.max(1.0))
    }

    /// Whether he stands still where he begins.
    pub fn waits(&self) -> bool {
        self.marks.len() > 1 && self.marks[1].time > 1.0 && (self.marks[1].at - self.marks[0].at).length() < 0.05
    }

    /// Exactly on the way.
    fn at(&self, time: f64) -> (V3, f64, f64, f64) {
        let lasts = self.lasts();
        let time = if self.ring { time.rem_euclid(lasts) } else { time.clamp(0.0, lasts) };
        let k = self.marks.partition_point(|m| m.time <= time).clamp(1, self.marks.len() - 1);
        let (a, b) = (&self.marks[k - 1], &self.marks[k]);
        let gap = b.time - a.time;
        let far = (b.at - a.at).flat().length();
        if gap < 1e-9 || far < 0.05 {
            return (a.at, 0.0, a.heading, 0.0);
        }
        let t = time - a.time;
        // Evenly quicker or slower from one to the next.
        let share = ((a.speed + 0.5 * (b.speed - a.speed) * t / gap) * t / far).clamp(0.0, 1.0);
        let speed = a.speed + (b.speed - a.speed) * t / gap;
        (a.at + (b.at - a.at) * share, speed, a.heading, a.bends)
    }

    /// Near enough where he will be, for whoever looks ahead.
    pub fn place(&self, time: f64) -> V3 {
        self.at(time).0
    }

    pub fn spot(&self, time: f64) -> Spot {
        const HALF: f64 = 0.7;
        let (here, speed, heading, _) = self.at(time);
        let (before, after) = (self.at(time - HALF).0, self.at(time + HALF).0);
        // Off the ends of the way he goes on as he was.
        let edge = !self.ring && !(HALF..self.lasts() - HALF).contains(&time);
        let moved = (after - before) * (0.5 / HALF);
        let level = moved.flat();
        let heading = if level.length() > 0.6 && !edge { level.heading() } else { heading };
        // Most of it is what is here now, and less and less what is further off.
        const LOOKS: i32 = 6;
        let (mut height, mut lean) = (0.0, 0.0);
        for k in -LOOKS + 1..LOOKS {
            let share = f64::from(LOOKS - k.abs()) / f64::from(LOOKS * LOOKS);
            let (p, v, _, bends) = self.at(time + EASE * f64::from(k) / f64::from(LOOKS));
            height += share * p.y;
            lean += share * v * v * bends / G0;
        }
        let flat = if edge { here } else { (here * 2.0 + before + after) * 0.25 };
        let vel = V3 { y: moved.y, ..V3::from_heading(heading, 0.0) * speed.min(level.length() + 0.5) };
        Spot { at: V3 { y: height, ..flat }, vel, heading, bank: atan2(lean, 1.0).clamp(-0.9, 0.9) }
    }
}

/// Corners of a ring round a place, for [`Airway::new`]: `times` round to the right, from one height to another.
pub fn circles(middle: [f64; 2], radius: f64, times: i32, heights: [f64; 2], speed: f64) -> Vec<Fix> {
    const SIDES: i32 = 10;
    let out = radius / cos(TAU * 0.5 / f64::from(SIDES));
    (0..times * SIDES)
        .map(|k| {
            let round = TAU * f64::from(k) / f64::from(SIDES);
            let up = heights[0] + (heights[1] - heights[0]) * f64::from(k) / f64::from(times * SIDES);
            fix(middle[0] + out * sin(round), middle[1] + out * cos(round), up, speed, radius)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;

    fn oval() -> Airway {
        Airway::new(&[fix(0.0, 0.0, 0.0, 28.0, 0.0), fix(0.0, 700.0, 0.0, 30.0, 0.0), fix(0.0, 2_000.0, 120.0, 34.0, 250.0), fix(-1_000.0, 2_000.0, 220.0, 40.0, 250.0), fix(-1_000.0, -1_500.0, 240.0, 40.0, 250.0), fix(0.0, -1_500.0, 90.0, 33.0, 250.0)], true, &Prairie)
    }

    #[test]
    fn it_is_flown_smoothly_and_comes_round() {
        let way = oval();
        let lasts = way.lasts();
        assert!((200.0..320.0).contains(&lasts), "{lasts}");
        let mut before = way.spot(0.0);
        for k in 1..=(lasts * 20.0) as i32 {
            let now = way.spot(f64::from(k) / 20.0);
            let went = (now.at - before.at).length() * 20.0;
            assert!((20.0..46.0).contains(&went), "{went} at {k}");
            assert!(wrap_pi(now.heading - before.heading).abs() < 0.03 && (now.bank - before.bank).abs() < 0.12, "{k}: {before:?} {now:?}");
            assert!(now.at.y > -0.1 && (now.vel - before.vel).length() < 1.5, "{k}: {before:?} {now:?}");
            before = now;
        }
        assert!((way.spot(lasts).at - way.spot(0.0).at).length() < 1.0);
        // To the left, and so leaning left on every corner.
        let leans: Vec<f64> = (0..200).map(|k| way.spot(lasts * f64::from(k) / 200.0).bank).collect();
        assert!(leans.iter().all(|b| *b < 0.02) && leans.iter().any(|b| *b < -0.35));
    }

    #[test]
    fn whoever_waits_stands_still() {
        let way = Airway::new(&[fix(0.0, 0.0, 0.0, 0.0, 0.0).waits(40.0), fix(0.0, 900.0, 0.0, 60.0, 0.0), fix(0.0, 5_000.0, 400.0, 80.0, 0.0)], false, &Prairie);
        assert!((way.spot(3.0).at - way.spot(38.0).at).length() < 0.1);
        assert!(way.spot(45.0).at.z > 1.0 && way.spot(way.lasts() - 1.0).at.y > 350.0);
    }
}
