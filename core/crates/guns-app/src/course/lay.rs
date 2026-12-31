//! From a plan to a course on the map: the line, metre by metre, and the gates across it.

use super::read::{Follows, Plan, Put};
use super::Gate;
use crate::land::Land;
use guns_core::math::{atan2, sin_cos, sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{V3, v3};
use guns_render::guns_world::roads::{Kind, Roads};
use std::collections::BTreeSet;

/// Metres between the points of a line.
pub const STEP: f64 = 4.0;

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

/// A way over the land, as points a few metres apart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub points: Vec<[f64; 2]>,
    /// Height of the ground at each.
    pub heights: Vec<f64>,
    /// How wide it is there, and nothing where it is not a road.
    pub wide: Vec<f64>,
}

impl Line {
    pub fn length(&self) -> f64 {
        self.points.len().saturating_sub(1) as f64 * STEP
    }
    fn part(&self, along: f64) -> (usize, f64) {
        let k = (along / STEP).clamp(0.0, self.points.len() as f64 - 1.000_001);
        (k as usize, k.fract())
    }
    /// The place so many metres on, and the way it heads there.
    pub fn at(&self, along: f64) -> ([f64; 2], f64) {
        let (k, t) = self.part(along);
        let (a, b) = (self.points[k], self.points[k + 1]);
        ([0, 1].map(|i| a[i] + (b[i] - a[i]) * t), atan2(b[0] - a[0], b[1] - a[1]))
    }
    pub fn height(&self, along: f64) -> f64 {
        let (k, t) = self.part(along);
        self.heights[k] + (self.heights[k + 1] - self.heights[k]) * t
    }
    pub fn wide(&self, along: f64) -> f64 {
        self.wide[self.part(along).0]
    }
    /// How far along the nearest part of it is and how far to the right of it a place is, looking no farther from `from` than
    /// `reach`: where it comes back past itself, the other side of a hairpin is not nearer.
    pub fn nearest(&self, at: [f64; 2], from: f64, reach: f64) -> (f64, f64) {
        let (first, last) = (self.part(from - reach).0, self.part(from + reach).0);
        let mut best = (from, f64::MAX);
        for k in first..=last {
            let (a, b) = (self.points[k], self.points[k + 1]);
            let (d, q) = ([b[0] - a[0], b[1] - a[1]], [at[0] - a[0], at[1] - a[1]]);
            let long = (sq(d[0]) + sq(d[1])).max(1e-9);
            let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
            let off = apart(q, [d[0] * t, d[1] * t]);
            if off < best.1.abs() {
                let right = q[0] * d[1] - q[1] * d[0];
                best = ((k as f64 + t) * STEP, if right < 0.0 { -off } else { off });
            }
        }
        best
    }
    /// How much it turns to the right between two places on it, radians.
    pub fn turns(&self, from: f64, to: f64) -> f64 {
        wrap_pi(self.at(to).1 - self.at(from).1)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub title: String,
    pub line: Line,
    pub gates: Vec<Gate>,
    pub par: f64,
    pub hints: Vec<String>,
}

impl Course {
    /// Nothing if a road it follows is not there: the land may be a draft of itself, which has none.
    pub fn lay(plan: &Plan, land: &dyn Land) -> Result<Course, String> {
        let (line, gates) = if plan.through.is_empty() {
            let gates = own_gates(plan, land);
            let line = level(evenly(&gates.iter().map(|g| ([g.at.x, g.at.z], 0.0)).collect::<Vec<_>>()), land);
            (line, gates)
        } else {
            let bones = match plan.follows {
                Follows::Free => plan.through.iter().map(|p| (*p, 0.0)).collect(),
                how => by_road(&land.built().ok_or("there are no roads yet")?.roads, &plan.through, how == Follows::Loose)?,
            };
            let line = level(evenly(&bones), land);
            let long = line.length();
            let parts = (long / plan.every).round().max(1.0);
            let gates = (1..=parts as usize).map(|k| {
                let along = long * k as f64 / parts;
                let ([x, z], heading) = line.at(along);
                Gate { at: v3(x, line.height(along) - 3.0, z), heading, half: 0.5 * plan.wide, high: 30.0, both: false, along }
            });
            let gates = gates.collect();
            (line, gates)
        };
        Ok(Course { title: plan.title.clone(), line, gates, par: plan.par, hints: plan.hints.clone() })
    }
}

impl Put {
    /// Where that is on the map, for a course whose own middle is at `foot`.
    pub fn stands(&self, foot: V3, heading: f64, along: f64) -> Gate {
        let (s, c) = sin_cos(heading);
        let [x, y, z] = self.at;
        Gate { at: foot + v3(c * x + s * z, y, c * z - s * x), heading: heading + deg(self.heading_deg), half: 0.5 * self.wide, high: self.high, both: self.both, along }
    }
}

/// Gates that the file has put where they are.
fn own_gates(plan: &Plan, land: &dyn Land) -> Vec<Gate> {
    let [east, north, heading] = plan.at;
    let foot = v3(east, land.height(east, north), north);
    let mut gates: Vec<Gate> = plan.gates.iter().map(|g| g.stands(foot, deg(heading), 0.0)).collect();
    for k in 1..gates.len() {
        gates[k].along = gates[k - 1].along + (gates[k].at - gates[k - 1].at).length();
    }
    gates
}

/// The same line with its points as far from each other as they are to be. Its last few metres are left out.
fn evenly(bones: &[([f64; 2], f64)]) -> Vec<([f64; 2], f64)> {
    let mut out: Vec<_> = bones.first().copied().into_iter().collect();
    let mut owed = STEP;
    for pair in bones.windows(2) {
        let long = apart(pair[0].0, pair[1].0);
        let mut done = 0.0;
        while long - done >= owed {
            done += owed;
            owed = STEP;
            out.push(([0, 1].map(|i| pair[0].0[i] + (pair[1].0[i] - pair[0].0[i]) * done / long), pair[1].1));
        }
        owed -= long - done;
    }
    out
}

/// A map draws a bend as a few straight pieces. This is the bend that they stand for, near enough to stay on the road.
fn level(line: Vec<([f64; 2], f64)>, land: &dyn Land) -> Line {
    let last = line.len().saturating_sub(1);
    let points: Vec<[f64; 2]> = (0..line.len()).map(|k| {
        let near = 2.min(k).min(last - k);
        [0, 1].map(|i| line[k - near..=k + near].iter().map(|p| p.0[i]).sum::<f64>() / (2 * near + 1) as f64)
    }).collect();
    Line { heights: points.iter().map(|p| land.height(p[0], p[1])).collect(), wide: line.iter().map(|p| p.1).collect(), points }
}

/// The middle of the road from place to place, and how wide it is. A place is the nearest point of any road that will do.
fn by_road(roads: &Roads, through: &[[f64; 2]], loose: bool) -> Result<Vec<([f64; 2], f64)>, String> {
    let open = |w: usize| {
        let way = &roads.ways[w];
        !way.tunnel && !matches!(way.kind, Kind::Rail | Kind::Taxiway) && (!loose || way.surface.dusty())
    };
    let snap = |p: [f64; 2]| {
        let near = roads.near(p, 40.0).into_iter().filter(|w| open(*w)).min_by(|a, b| roads.away(*a, p).total_cmp(&roads.away(*b, p)));
        let way = near.ok_or_else(|| format!("no {}road at {} {}", if loose { "loose " } else { "" }, p[0], p[1]))?;
        // The nearest place on it, to a metre.
        let metres = (0..=roads.ways[way].length as usize).map(|m| m as f64).min_by(|a, b| apart(roads.along(way, *a).0, p).total_cmp(&apart(roads.along(way, *b).0, p)));
        Ok::<_, String>((way, metres.unwrap_or(0.0)))
    };
    let mut out: Vec<([f64; 2], f64)> = Vec::new();
    // A piece of one way, from here to there on it.
    let mut walk = |way: usize, from: f64, to: f64| {
        let parts = ((to - from).abs() / 2.0).ceil().max(1.0) as usize;
        out.extend((0..=parts).map(|k| (roads.along(way, from + (to - from) * k as f64 / parts as f64).0, roads.ways[way].width)));
    };
    let stops = through.iter().map(|p| snap(*p)).collect::<Result<Vec<_>, _>>()?;
    for pair in stops.windows(2) {
        let [(a, from), (b, to)] = [pair[0], pair[1]];
        if a == b {
            walk(a, from, to);
            continue;
        }
        let (first, ways) = shortest(roads, (a, from), (b, to), &open).ok_or_else(|| format!("no way by road from {:?} to {:?}", roads.along(a, from).0, roads.along(b, to).0))?;
        let mut at = first;
        walk(a, from, if at == roads.ways[a].to { roads.ways[a].length } else { 0.0 });
        for (w, forward) in ways {
            let (long, way) = (roads.ways[w].length, &roads.ways[w]);
            if forward { walk(w, 0.0, long) } else { walk(w, long, 0.0) }
            at = if forward { way.to } else { way.from };
        }
        walk(b, if at == roads.ways[b].from { 0.0 } else { roads.ways[b].length }, to);
    }
    out.dedup_by(|a, b| apart(a.0, b.0) < 1e-6);
    Ok(out)
}

/// The node where the first way is left, and the whole ways from there to the last one, each with whether it is gone along forwards.
fn shortest(roads: &Roads, (a, from): (usize, f64), (b, to): (usize, f64), open: &dyn Fn(usize) -> bool) -> Option<(usize, Vec<(usize, bool)>)> {
    let mut best = vec![(f64::MAX, usize::MAX); roads.nodes.len()];
    let mut next = BTreeSet::new();
    for (node, far) in [(roads.ways[a].from, from), (roads.ways[a].to, roads.ways[a].length - from)] {
        best[node] = (far, usize::MAX);
        next.insert(((far * 100.0) as u64, node));
    }
    while let Some((_, n)) = next.pop_first() {
        for w in roads.at(n).iter().map(|w| *w as usize).filter(|w| *w != a && *w != b && open(*w)) {
            let way = &roads.ways[w];
            let other = if way.from == n { way.to } else { way.from };
            let far = best[n].0 + way.length;
            if far < best[other].0 {
                best[other] = (far, w);
                next.insert(((far * 100.0) as u64, other));
            }
        }
    }
    let ends = [(roads.ways[b].from, to), (roads.ways[b].to, roads.ways[b].length - to)];
    let (mut n, _) = ends.into_iter().filter(|(n, _)| best[*n].0 < f64::MAX).min_by(|x, y| (best[x.0].0 + x.1).total_cmp(&(best[y.0].0 + y.1)))?;
    let mut ways = Vec::new();
    while best[n].1 != usize::MAX {
        let way = &roads.ways[best[n].1];
        ways.push((best[n].1, way.to == n));
        n = if way.to == n { way.from } else { way.to };
    }
    ways.reverse();
    Some((n, ways))
}
