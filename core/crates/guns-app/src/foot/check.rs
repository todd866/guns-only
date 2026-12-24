//! Whether an errand can be done: every place is on the map and can be stood on, and there is a way from each to the next.
//! For `guns errands` and the tests; the game never asks.

use super::day::{self, Step};
use super::errand::{self, By, Errand, Gives, How, Place};
use super::guest::{is_free, on_foot};
use super::Foot;
use crate::land::Land;
use crate::wheels::guest::by_road;
use crate::wheels::under::Solid;
use guns_core::math::{sq, wrap_pi};
use guns_core::units::{deg, to_deg};
use guns_render::guns_life::Country;
use guns_render::guns_world::roads::Kind;

/// Farther than this nobody walks for an errand, metres.
const WALK: f64 = 900.0;
/// A place for a truck is on a road or this near to its edge.
const BESIDE: f64 = 3.0;

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

pub fn place(p: &Place, land: &dyn Land, country: Option<&dyn Country>) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut say = |what: String| wrong.push(format!("{}: {what}", p.name));
    let height = land.height(p.at[0], p.at[1]);
    if p.at.iter().any(|v| v.abs() > 61_000.0) || !height.is_finite() {
        say("is not on the map".into());
        return wrong;
    }
    let roads = land.built().map(|b| b.roads.clone());
    let nearest = roads.as_ref().and_then(|r| {
        let open = |w: &usize| !r.ways[*w].tunnel && !matches!(r.ways[*w].kind, Kind::Rail | Kind::Taxiway);
        r.near(p.at, 60.0).into_iter().filter(open).map(|w| (r.away(w, p.at), w)).min_by(|a, b| a.0.total_cmp(&b.0))
    });
    match p.how {
        How::Road | How::Gate => match (nearest, &roads) {
            (Some((far, w)), Some(r)) => {
                let way = &r.ways[w];
                if far > 0.5 * way.width + BESIDE {
                    say(format!("is {far:.0} m from the nearest road"));
                }
                if p.how == How::Gate {
                    // Across it, and in the middle.
                    let steps = (way.length / 0.5) as usize;
                    let along = (0..=steps).map(|k| r.along(w, k as f64 * 0.5)).min_by(|a, b| apart(a.0, p.at).total_cmp(&apart(b.0, p.at))).expect("a road has a beginning");
                    let off = to_deg(wrap_pi(along.1 - deg(p.heading_deg))).abs();
                    let off = off.min(180.0 - off);
                    if apart(along.0, p.at) > 0.8 {
                        say(format!("is {:.1} m from the middle of its road, which is at {:.1} {:.1}", apart(along.0, p.at), along.0[0], along.0[1]));
                    }
                    if off > 4.0 {
                        say(format!("stands {off:.0} degrees askew: the road runs at {:.1}", to_deg(along.1).rem_euclid(360.0)));
                    }
                }
            }
            _ => say("has no road near it".into()),
        },
        How::Foot | How::Jet | How::Door => {}
    }
    if p.how != How::Jet && !is_free(p.at, land, country) {
        say("is in water, or something stands there".into());
    }
    wrong
}

/// The first place on this way by road where a truck would not get past, on either side of the road.
fn shut(way: &[[f64; 2]], land: &dyn Land, others: &[Solid]) -> Option<[f64; 2]> {
    /// Half of its width, and a little to spare.
    const HALF: f64 = 1.35;
    let roads = land.built().map(|b| b.roads.clone())?;
    let near: Vec<&Solid> = others.iter().filter(|s| way.iter().any(|p| apart(*p, s.at) < 30.0)).collect();
    for pair in way.windows(2).filter(|p| near.iter().any(|s| apart(p[0], s.at) < 40.0)) {
        let long = apart(pair[0], pair[1]).max(1e-6);
        let along = [(pair[1][0] - pair[0][0]) / long, (pair[1][1] - pair[0][1]) / long];
        for k in 0..=(long / 1.5) as usize {
            let p = [0, 1].map(|i| pair[0][i] + along[i] * 1.5 * k as f64);
            let room = roads.near(p, 12.0).into_iter().filter(|w| roads.ways[*w].kind != Kind::Rail).map(|w| 0.5 * roads.ways[w].width - roads.away(w, p)).fold(0.0, f64::max);
            let free = |side: i32| {
                let off = 0.5 * f64::from(side);
                let q = guns_core::v3(p[0] + along[1] * off, 0.0, p[1] - along[0] * off);
                let on = roads.near([q.x, q.z], 12.0).into_iter().any(|w| roads.away(w, [q.x, q.z]) < 0.5 * roads.ways[w].width);
                (on || off == 0.0) && !near.iter().any(|s| Solid { half: s.half.map(|h| h + HALF), ..**s }.holds(q).is_some())
            };
            if room > 0.0 && !(-18..=18).any(free) {
                return Some(p);
            }
        }
    }
    None
}

/// Everything that is wrong with it, and how long each leg is, metres.
/// `others` stand about besides the aircraft and what is on the map.
pub fn errand(e: &Errand, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) -> (Vec<String>, Vec<f64>) {
    let (mut wrong, mut long) = (Vec::new(), Vec::new());
    for p in std::iter::once(&e.from).chain(e.legs.iter().map(|l| &l.1)) {
        wrong.extend(place(p, land, country));
    }
    let mut from = e.from.clone();
    for (k, (by, to)) in e.legs.iter().enumerate() {
        let far = |way: &[[f64; 2]]| way.windows(2).map(|p| apart(p[0], p[1])).sum::<f64>();
        match by {
            By::Truck => {
                if from.how != How::Road || to.how != How::Road {
                    wrong.push(format!("{} to {}: a truck goes from a road to a road", from.name, to.name));
                    continue;
                }
                let way = land.built().map(|b| by_road(&b.roads, from.at, to.at)).unwrap_or_default();
                match way.last() {
                    Some(end) if apart(*end, to.at) < 60.0 && apart(way[0], from.at) < 120.0 => {
                        if let Some(shut) = shut(&way, land, others) {
                            wrong.push(format!("{} to {}: nothing on wheels gets past what stands at {:.0} {:.0}", from.name, to.name, shut[0], shut[1]));
                        }
                        long.push(far(&way));
                    }
                    _ => wrong.push(format!("{} to {}: there is no way by road", from.name, to.name)),
                }
            }
            By::Foot => {
                // What stands about where he walks is in his way as it will be then.
                let mut f = Foot::new(e.clone(), Vec::new(), land);
                f.leg = k;
                let solids: Vec<_> = crate::wheels::parked().into_iter().chain(others.iter().copied()).collect();
                match on_foot(from.at, f.goal_at(), WALK, &solids, land, country) {
                    Some(way) => long.push(far(&way)),
                    None => wrong.push(format!("{} to {}: there is no way on foot of less than {WALK:.0} m", from.name, to.name)),
                }
            }
        }
        from = to.clone();
    }
    if let (Gives::Flight(go), Some(last)) = (e.gives, e.legs.last())
        && (go.map() != land.map() || last.1.how != How::Jet)
    {
        wrong.push(format!("gives a flight, and ends at {}, which is no jet on that map", last.1.name));
    }
    if e.says.len() > 150 {
        wrong.push(format!("says {} letters; 150 fit", e.says.len()));
    }
    (wrong, long)
}

/// Whether every step of a day can be done from where the last one ended, round whatever else stands about on it: what is wrong, and
/// how long each is, metres.
pub fn day(number: u32, steps: &[Step], land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) -> (Vec<String>, Vec<f64>) {
    let mut wrong = day::faults(number, steps);
    let mut long = Vec::new();
    if !wrong.is_empty() {
        return (wrong, long);
    }
    for k in 0..steps.len() {
        let (Ok(Some(e)), Ok(s)) = (day::errand(number, steps, k), day::stands(steps, k)) else { continue };
        let covered = |p: &Place| others.iter().any(|s| Solid { half: s.half.map(|h| h + 1.6), ..*s }.holds(guns_core::v3(p.at[0], 0.0, p.at[1])).is_some());
        wrong.extend(e.legs.iter().filter(|l| covered(&l.1)).map(|l| format!("step {}: something stands at {}", k + 1, l.1.name)));
        let (bad, far) = errand(&e, land, country, others);
        long.push(far.iter().sum());
        wrong.extend(bad.into_iter().map(|w| format!("step {}: {w}", k + 1)));
        // Back to the truck first, if that is somewhere else.
        if e.legs[0].0 == By::Truck && s.here != s.truck && on_foot(s.here.at, s.truck.at, WALK, &crate::wheels::parked().into_iter().chain(others.iter().copied()).collect::<Vec<_>>(), land, country).is_none() {
            wrong.push(format!("step {}: there is no way on foot from {} back to the truck at {}", k + 1, s.here.name, s.truck.name));
        }
    }
    (wrong, long)
}

/// All of those that come with the game.
pub fn all(land: &dyn Land, country: Option<&dyn Country>) -> Vec<(String, Vec<String>, Vec<f64>)> {
    let places = match errand::places(errand::PLACES) {
        Ok(places) => places,
        Err(e) => return vec![("places.txt".into(), vec![e], Vec::new())],
    };
    let mut told = vec![("places.txt".to_string(), places.iter().flat_map(|p| place(p, land, country)).collect::<Vec<_>>(), Vec::new())];
    for (name, text) in errand::ERRANDS {
        told.push(match Errand::read(text, &places) {
            Ok(e) => { let (wrong, long) = errand(&e, land, country, &[]); (name.into(), wrong, long) }
            Err(e) => (name.into(), vec![e], Vec::new()),
        });
    }
    told
}
