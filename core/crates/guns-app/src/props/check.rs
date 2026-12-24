//! Whether each thing that is said to stand somewhere can, on the real map, and whether the errands can still be done round them.
//! What is wrong with the days and the marks is found with the mail: see `inbox/check.rs`.

use super::{Kind, Prop};
use crate::foot::{check, errand};
use crate::land::Land;
use crate::wheels::under::{Near, Solid};
use guns_core::{V3, v3};
use guns_render::guns_life::Country;
use guns_render::guns_world::roads::Kind as Way;

/// How far a board may be from the wall that it is nailed to, metres.
const NAILED: f64 = 0.7;

/// Its middle, its corners and the middles of its sides.
fn points(s: &Solid) -> Vec<V3> {
    let c = s.corners();
    let middle = v3(s.at[0], 0.0, s.at[1]);
    (0..4).flat_map(|k| [c[k], c[k].lerp(c[(k + 1) % 4], 0.5)]).chain([middle]).collect()
}
fn meet(a: &Solid, b: &Solid) -> bool {
    points(a).iter().any(|p| b.holds(*p).is_some()) || points(b).iter().any(|p| a.holds(*p).is_some())
}
fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    v3(a[0] - b[0], 0.0, a[1] - b[1]).length()
}
/// They are never there together.
fn apart(a: &Prop, b: &Prop) -> bool {
    a.days[0] > b.days[1] || b.days[0] > a.days[1] || a.needs.iter().any(|n| b.needs.iter().any(|m| m.what == n.what && m.not != n.not))
}

/// What there is to run into on this day, whatever its marks.
pub fn standing(props: &[Prop], day: u32, land: &dyn Land) -> Vec<Solid> {
    props.iter().filter(|p| (p.days[0]..=p.days[1]).contains(&day)).flat_map(|p| p.pieces(land)).filter_map(|p| p.solid()).collect()
}

/// `days` are those of the campaign.
pub fn ground(props: &[Prop], days: &[u32], land: &dyn Land, country: Option<&dyn Country>) -> Vec<String> {
    let mut wrong = Vec::new();
    let made: Vec<Vec<Solid>> = props.iter().map(|p| p.pieces(land).iter().filter_map(|p| p.solid()).collect()).collect();
    let roads = land.built().map(|b| b.roads.clone());
    let mut near = Near::default();
    for (p, solids) in props.iter().zip(&made) {
        let mut say = |what: String| wrong.push(format!("props: {} {what}", p.id));
        if p.at.iter().any(|v| v.abs() > 61_000.0) {
            say("is not on the map".into());
            continue;
        }
        if p.kind == Kind::Missing {
            if p.takes().is_none() {
                say("is about an aircraft, and none is parked within 15 m of there".into());
            }
            continue;
        }
        let (mut wet, mut on_road, mut on_track, mut walls, mut into, mut runway) = (false, false, 0, 0, false, false);
        for s in solids {
            near.look(v3(s.at[0], land.height(s.at[0], s.at[1]), s.at[1]), land);
            for q in points(s) {
                wet |= country.is_some_and(|c| c.cover(q.x, q.z).water > 0.5);
                runway |= land.map().runways.iter().any(|r| { let d = q - r.point(0.0, 0.0).flat(); let way = V3::from_heading(r.heading(), 0.0); (-60.0..r.length + 60.0).contains(&d.dot(way)) && d.reject(way).flat().length() < 0.5 * r.width + 8.0 });
                if let Some(r) = &roads {
                    let ways = r.near([q.x, q.z], 25.0);
                    on_road |= ways.iter().any(|w| !matches!(r.ways[*w].kind, Way::Rail) && !r.ways[*w].tunnel && r.away(*w, [q.x, q.z]) < 0.5 * r.ways[*w].width);
                }
            }
            on_track += usize::from(roads.as_ref().is_some_and(|r| r.near(s.at, 25.0).iter().any(|w| r.ways[*w].kind == Way::Rail && r.away(*w, s.at) < 1.2)));
            into |= p.kind != Kind::Boards && near.solids.iter().any(|b| meet(s, b));
            walls += usize::from(near.solids.iter().any(|b| meet(&Solid { half: s.half.map(|h| h + NAILED), ..*s }, b)));
        }
        if wet {
            say("is in water".into());
        }
        if runway {
            say("is on a runway, or too near to one".into());
        }
        if on_road && !p.blocks {
            say("is on a road. If it is meant to be, say \"blocks: yes\"".into());
        }
        if p.blocks && !on_road {
            say("says that it blocks a road, and is on none".into());
        }
        if into {
            say("stands in something that is there already".into());
        }
        if p.kind == Kind::Boards && walls < solids.len() {
            say("has a board with no wall behind it".into());
        }
        if p.kind == Kind::Train && on_track < solids.len() {
            say(format!("has {} of its {} wagons on a track: it is not on one, or that ends", on_track, solids.len()));
        }
        // The last wagons of a train that is too long for its track are all in one place.
        if p.kind == Kind::Train && solids.windows(2).any(|s| far(s[0].at, s[1].at) < 14.0) {
            say("is longer than its track".into());
        }
    }
    for (i, a) in props.iter().enumerate() {
        for (k, b) in props.iter().enumerate().skip(i + 1).filter(|(_, b)| !apart(a, b)) {
            let close = far(a.at, b.at) < a.reach() + b.reach() + 10.0;
            if close && made[i].iter().any(|s| made[k].iter().any(|t| meet(s, t))) {
                wrong.push(format!("props: {} and {} stand in each other", a.id, b.id));
            }
        }
    }
    // Every errand on every day, with all of that day's things there. A day like one before it is not looked at again.
    let mut looked: Vec<Vec<usize>> = Vec::new();
    for day in days {
        let here: Vec<usize> = (0..props.len()).filter(|k| (props[*k].days[0]..=props[*k].days[1]).contains(day)).collect();
        if here.is_empty() || looked.contains(&here) {
            continue;
        }
        let solids: Vec<Solid> = here.iter().flat_map(|k| made[*k].iter().copied()).collect();
        for (name, _) in errand::ERRANDS {
            let Some(e) = errand::find(name) else { continue };
            for place in std::iter::once(&e.from).chain(e.legs.iter().map(|l| &l.1)) {
                let at = v3(place.at[0], 0.0, place.at[1]);
                if solids.iter().any(|s| Solid { half: s.half.map(|h| h + 1.6), ..*s }.holds(at).is_some()) {
                    wrong.push(format!("props, day {day}: something stands at {}, where the errand {name} goes", place.name));
                }
            }
            // What was wrong without them is not their doing.
            let before = check::errand(&e, land, country, &[]).0;
            wrong.extend(check::errand(&e, land, country, &solids).0.into_iter().filter(|w| !before.contains(w)).map(|w| format!("props, day {day}: the errand {name}: {w}")));
        }
        looked.push(here);
    }
    wrong
}
