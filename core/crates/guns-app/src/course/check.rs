//! Whether a course can be gone along, on the real map. For `guns courses` and the tests; the game never asks.
//!
//! core/lean/PutBack.lean proves that whoever is put back can always get to the finish if from each gate there is a way to the
//! next. This is where that "if" is looked at.

use super::read::Follows;
use super::{ALL, Course, Plan, bends, lay::STEP};
use crate::land::Land;
use crate::wheels::under::Near;
use guns_core::math::sq;
use guns_core::v3;
use guns_render::guns_life::Country;

/// Steeper than this a car has trouble, metres up for each along.
const STEEP: f64 = 0.30;
/// The least that a road may be wide, metres.
const NARROW: f64 = 4.0;

/// What is wrong with it, and what it is like.
pub fn course(plan: &Plan, land: &dyn Land, country: Option<&dyn Country>) -> (Vec<String>, String) {
    let mut wrong: Vec<String> = Vec::new();
    let c = match Course::lay(plan, land) {
        Ok(c) => c,
        Err(e) => return (vec![e], String::new()),
    };
    // The same thing for a hundred metres is said once.
    let mut say = |what: &str, along: f64, at: [f64; 2]| {
        let words = format!("{what} at {:.0} {:.0}, {:.0} m along", at[0], at[1], (along / 100.0).floor() * 100.0);
        if !wrong.iter().any(|w| w.starts_with(what) && w.ends_with(&words[words.rfind(", ").unwrap_or(0)..])) {
            wrong.push(words);
        }
    };
    let (line, road) = (&c.line, plan.follows != Follows::Free);
    let wet = |at: [f64; 2]| country.is_some_and(|c| c.cover(at[0], at[1]).water > 0.5);
    let gone = |at: [f64; 2]| at.iter().any(|v| v.abs() > 61_000.0) || !land.height(at[0], at[1]).is_finite();
    for g in &c.gates {
        let at = [g.at.x, g.at.z];
        if gone(at) {
            say("is off the map", g.along, at);
        } else if wet(at) && !road {
            say("a gate is in water", g.along, at);
        }
    }
    for pair in c.gates.windows(2) {
        if pair[1].along <= pair[0].along {
            say("a gate comes before the one before it", pair[1].along, [pair[1].at.x, pair[1].at.z]);
        }
    }
    if road {
        let mut near = Near::default();
        for (k, at) in line.points.iter().enumerate() {
            let along = k as f64 * STEP;
            if gone(*at) {
                say("is off the map", along, *at);
                continue;
            }
            let here = v3(at[0], line.heights[k], at[1]);
            near.look(here, land);
            let half = 0.5 * line.wide[k];
            if 2.0 * half < NARROW {
                say(&format!("is only {:.1} m wide", 2.0 * half), along, *at);
            }
            let under = near.footing(*at, line.heights[k], land, country);
            if near.road(*at).is_none() {
                say("has left the road", along, *at);
            } else if plan.follows == Follows::Loose && under.grip > 0.9 {
                say("is paved", along, *at);
            }
            // A road with a wet edge is still a road. One that is all under water is not.
            if wet(*at) && near.road(*at).is_none() {
                say("is under water", along, *at);
            }
            if near.solids.iter().any(|s| s.holds(here).is_some() || s.corners().iter().any(|q| sq(q.x - at[0]) + sq(q.z - at[1]) < sq(half))) {
                say("something stands on it", along, *at);
            }
            if let Some(next) = line.points.get(k + 1) {
                let far = (sq(next[0] - at[0]) + sq(next[1] - at[1])).sqrt();
                if far > 1.5 * STEP {
                    say(&format!("has a hole of {far:.0} m in it"), along, *at);
                }
                let climbs = (line.heights[k + 1] - line.heights[k]).abs() / STEP;
                if climbs > STEEP {
                    say(&format!("climbs {:.0} in a hundred", 100.0 * climbs), along, *at);
                }
            }
        }
        for g in &c.gates {
            if 2.0 * g.half < line.wide(g.along) {
                say("a gate is not as wide as the road", g.along, [g.at.x, g.at.z]);
            }
        }
    }
    let heights = line.heights.iter().fold((f64::MAX, f64::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
    let told = if road {
        format!("{:.0} m, {} gates, {} notes, {:.0} to {:.0} m up", line.length(), c.gates.len(), bends::of(line).len(), heights.0, heights.1)
    } else {
        // What stands between gates that are flown or walked through is for whoever goes there: a test of that game does it.
        format!("{} gates, {:.0} m straight from each to the next", c.gates.len(), c.gates.last().map_or(0.0, |g| g.along))
    };
    (wrong, told)
}

/// Every course that comes with the game: its name, what is wrong with it, and what it is like.
pub fn all(land: &dyn Land, country: Option<&dyn Country>) -> Vec<(String, Vec<String>, String)> {
    ALL.iter().map(|(name, text)| {
        let (wrong, told) = Plan::read(text).map_or_else(|e| (vec![e], String::new()), |p| course(&p, land, country));
        ((*name).to_string(), wrong, told)
    }).collect()
}
