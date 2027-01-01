//! The way on foot round what stands in between. The wings and the tail of a jet seldom leave a straight way to its ladder,
//! and whoever follows the mark into the corner between them stays there.

use super::{apart, person};
use crate::wheels::under::Solid;
use guns_core::V3;
use guns_core::math::sin_cos;

/// Metres from a side that he may brush, that he keeps when there is room, and that the corners lie off it.
const BRUSH: f64 = person::ROUND - 0.05;
const ROOM: f64 = person::ROUND + 0.2;
const OFF: f64 = person::ROUND + 0.6;
/// What is farther to the side than this is not in the way of anything.
const ASIDE: f64 = 14.0;

fn wider(s: &Solid, by: f64) -> Solid {
    Solid { half: s.half.map(|h| h + by), ..*s }
}

/// Whether a straight walk goes through it.
fn crosses(s: &Solid, a: [f64; 2], b: [f64; 2]) -> bool {
    let (sin, cos) = sin_cos(s.heading);
    let within = |p: [f64; 2]| {
        let (x, z) = (p[0] - s.at[0], p[1] - s.at[1]);
        [x * cos - z * sin, x * sin + z * cos]
    };
    let (a, b) = (within(a), within(b));
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for k in 0..2 {
        let d = b[k] - a[k];
        if d.abs() < 1e-9 {
            if a[k].abs() >= s.half[k] {
                return false;
            }
            continue;
        }
        let (p, q) = ((-s.half[k] - a[k]) / d, (s.half[k] - a[k]) / d);
        (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
    }
    from < to
}

/// How far a place is from a straight walk.
fn beside(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-9)).clamp(0.0, 1.0);
    apart(p, [a[0] + t * d[0], a[1] + t * d[1]])
}

/// Where to walk first on the shortest way there: the place itself when nothing is in between, or when there is no way round.
pub fn first(here: [f64; 2], to: [f64; 2], solids: impl Iterator<Item = Solid>) -> [f64; 2] {
    let near: Vec<Solid> = solids.filter(|s| beside(s.at, here, to) < s.half[0].max(s.half[1]) + ASIDE).collect();
    if !near.iter().any(|s| crosses(&wider(s, BRUSH), here, to)) {
        return to;
    }
    let mut places = vec![here, to];
    for s in &near {
        places.extend(wider(s, OFF).corners().map(|c| [c.x, c.z]).into_iter().filter(|c| !near.iter().any(|s| wider(s, ROOM).holds(V3 { x: c[0], y: 0.0, z: c[1] }).is_some())));
    }
    // From the far end, so that the last step found is the first to take.
    let mut far = vec![f64::INFINITY; places.len()];
    let mut next = vec![1; places.len()];
    let mut done = vec![false; places.len()];
    far[1] = 0.0;
    while let Some(k) = (0..places.len()).filter(|k| !done[*k] && far[*k].is_finite()).min_by(|a, b| far[*a].total_cmp(&far[*b])) {
        if k == 0 {
            return places[next[0]];
        }
        done[k] = true;
        for n in 0..places.len() {
            let long = far[k] + apart(places[k], places[n]);
            // He stands where he stands, against a wing if he likes.
            let by = if n == 0 { BRUSH } else { ROOM };
            if !done[n] && long < far[n] && !near.iter().any(|s| crosses(&wider(s, by), places[k], places[n])) {
                (far[n], next[n]) = (long, k);
            }
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(at: [f64; 2], half: [f64; 2], heading: f64) -> Solid {
        Solid { at, heading, half, top: f64::MAX, vel: V3::ZERO, who: 0 }
    }

    #[test]
    fn straight_there_when_nothing_is_in_between() {
        assert_eq!(first([0.0, 0.0], [0.0, 20.0], std::iter::empty()), [0.0, 20.0]);
        assert_eq!(first([0.0, 0.0], [0.0, 20.0], [wall([5.0, 10.0], [2.0, 2.0], 0.3)].into_iter()), [0.0, 20.0]);
    }

    #[test]
    fn round_the_nearer_end_of_a_wall_that_is() {
        let wall = wall([2.0, 10.0], [5.0, 0.5], 0.0);
        let [x, z] = first([0.0, 0.0], [0.0, 20.0], [wall].into_iter());
        assert!(x < -3.3 && x > -4.5 && (8.0..12.0).contains(&z), "{x} {z}");
    }

    #[test]
    fn a_place_that_nobody_can_reach_is_pointed_at() {
        assert_eq!(first([0.0, 0.0], [0.0, 20.0], [wall([0.0, 20.0], [3.0, 3.0], 0.0)].into_iter()), [0.0, 20.0]);
    }
}
