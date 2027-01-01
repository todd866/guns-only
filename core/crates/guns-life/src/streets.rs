//! Street measurements shared with street furniture, parked traffic and the pavement mesh.

use guns_world::{roads::{Kind, Roads}, towns::{Lot, Towns}};
use crate::chance::hash;

fn chance(h: u32) -> f32 { crate::chance::chance(h) as f32 }

/// A named area of Anchorage furnished at street level: `[west, east, south, north]`, metres from map middle.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub west: f64,
    pub east: f64,
    pub south: f64,
    pub north: f64,
}

impl Zone {
    pub const fn new(west: f64, east: f64, south: f64, north: f64) -> Zone {
        Zone { west, east, south, north }
    }

    pub fn holds(self, p: [f64; 2]) -> bool {
        p[0] >= self.west && p[0] <= self.east && p[1] >= self.south && p[1] <= self.north
    }
}

/// Step 1: Government Hill, the historic Anchorage neighbourhood immediately outside Elmendorf's gate (centred on
/// E Bluff Drive and the residential grid around `home` at -37888, -8894).
pub const GOVERNMENT_HILL: Zone = Zone::new(-39_250.0, -37_100.0, -9_450.0, -7_700.0);
/// Step 2 widening across the contiguous Inner Anchorage Bowl (22 km2, ~9,170 buildings, ~2,690 urban ways),
/// stopping before Midtown/South Anchorage's big-box strip corridors and the steep Chugach foothill roads.
pub const MOUNTAIN_VIEW: Zone = Zone::new(-37_100.0, -34_000.0, -10_100.0, -8_100.0);
pub const DOWNTOWN: Zone = Zone::new(-41_200.0, -38_200.0, -11_500.0, -9_450.0);
pub const FAIRVIEW: Zone = Zone::new(-38_200.0, -34_800.0, -11_800.0, -10_100.0);
/// Central downtown business district where utilities run underground (no wooden poles or roadside mailboxes).
pub const DOWNTOWN_CORE: Zone = Zone::new(-40_400.0, -38_600.0, -10_750.0, -9_600.0);

/// Neighbourhoods furnished at street level. Widened only where driver-height stills hold up.
pub const ZONES: &[Zone] = &[GOVERNMENT_HILL, MOUNTAIN_VIEW, DOWNTOWN, FAIRVIEW];

/// Whether a place lies in a detailed street-level neighbourhood.
pub fn in_neighbourhood(p: [f64; 2]) -> bool {
    ZONES.iter().any(|z| z.holds(p))
}

/// Sidewalk + curb offset from road centre to behind the curb, where poles and signs stand.
pub fn pole_offset(kind: Kind, half_width: f64) -> f64 {
    match kind {
        Kind::Street => half_width + 0.25,
        _ => half_width + 1.55,
    }
}

/// Where people drive to: the base, downtown, the lake with the floatplanes and Palmer. Middle and reach, metres.
const BUSY: [[f64; 3]; 4] = [[-35_600.0, -6_600.0, 3_300.0], [-39_500.0, -10_600.0, 2_600.0], [-45_300.0, -14_700.0, 2_600.0], [2_400.0, 31_200.0, 2_400.0]];

/// Whether anybody leaves a car here.
pub fn has_cars(lot: &Lot) -> bool {
    !lot.apron && lot.corners.first().is_some_and(|p| BUSY.iter().any(|[x, y, reach]| guns_core::v3(p[0] - x, 0., p[1] - y).length() < *reach))
}
/// How wide each of them is, how long, and its heading.
pub const PARKED_CAR: [f64; 3] = [1.85, 4.7, 0.012];
/// The middles and headings of those that stand in one triangle of a car park. Nobody leaves one on the way through. Most have
/// driven straight in, so that two rows stand nose to nose.
pub fn parked_cars(t: &[[f64; 2]; 3], roads: &Roads, mut car: impl FnMut([f64; 2], f64)) {
    let middle = [0, 1].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
    let reach = t.iter().map(|p| guns_core::v3(p[0] - middle[0], 0., p[1] - middle[1]).length()).fold(0.0, f64::max);
    let ways = roads.near(middle, reach + 8.0);
    let free = |at: [f64; 2]| ways.iter().all(|w| roads.away(*w, at) > 0.5 * roads.ways[*w].width.min(5.5) + 1.3);
    const TURN: [f64; 2] = [0.999, 0.012];
    {
        let q = t.map(|p| [p[0] * TURN[0] - p[1] * TURN[1], p[1] * TURN[0] + p[0] * TURN[1]]);
        let span = |k: usize| q.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[k]), h.max(p[k])));
        let ((west, east), (south, north)) = (span(0), span(1));
        let side = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        for line in (south / 17.5).floor() as i32..=(north / 17.5).floor() as i32 {
            for bay in (west / 2.75).floor() as i32..=(east / 2.75).floor() as i32 {
                for row in 0..2 {
                    let p = [(bay as f64 + 0.5) * 2.75, line as f64 * 17.5 + 8.75 + if row == 1 { 2.7 } else { -2.7 }];
                    let turns = [side(q[0], q[1], p), side(q[1], q[2], p), side(q[2], q[0], p)];
                    if chance(hash(bay, line * 2 + row, 77)) > 0.45 || !(turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t < 0.0)) {
                        continue;
                    }
                    let whole = TURN[0] * TURN[0] + TURN[1] * TURN[1];
                    let at = [(p[0] * TURN[0] + p[1] * TURN[1]) / whole, (p[1] * TURN[0] - p[0] * TURN[1]) / whole];
                    if free(at) {
                        let backed = chance(hash(bay, line * 2 + row, 79)) < 0.18;
                        car(at, PARKED_CAR[2] + if (row == 1) != backed { core::f64::consts::PI } else { 0.0 });
                    }
                }
            }
        }
    }
}

pub fn inset_kerb(kind: Kind, half: f64, coast: bool) -> bool {
    kind == Kind::Street && (!coast || half >= 8.5)
}

/// Inner edge, outer edge and rise in metres, quantized as in the road vertices.
pub fn pavement(kind: Kind, half: f64, coast: bool, downtown: bool) -> [f64; 3] {
    let edge = if inset_kerb(kind, half, coast) { (half - 1.25).max(2.0) } else { half };
    let inner = (edge * 4.0).round() * 0.25;
    [inner, inner + if downtown { 2.5 } else { 1.25 }, 0.16]
}

pub fn shelter(roads: &Roads, towns: &Towns, w: usize) -> Option<([f64; 2], f64)> {
    let way = &roads.ways[w];
    if !matches!(way.kind, Kind::Tertiary | Kind::Primary) || way.length <= 120.0
        || chance(hash(w as i32, 23, 803)) >= 0.35 {
        return None;
    }
    let (pt, hdg) = roads.along(w, way.length * 0.5);
    let (s, c) = guns_core::math::sin_cos(hdg);
    let out = pole_offset(way.kind, way.width * 0.5) + 1.15;
    let pos = [pt[0] + c * out, pt[1] - s * out];
    let clear = towns.over(pos, 2.2).next().is_none() && roads.near(pos, 12.0).into_iter().all(|o| {
        let other = &roads.ways[o];
        o == w || other.tunnel || roads.away(o, pos) > other.width * 0.5 + 0.8
    });
    clear.then_some((pos, hdg))
}

/// Kerb parking in way order. Report way, distance along it, signed offset, centre and heading.
pub fn kerb_cars(roads: &Roads, towns: &Towns, mut car: impl FnMut(usize,f64,f64,[f64;2],f64)) {
    const MIDTOWN: Zone = Zone::new(-39_400.,-38_400.,-13_200.,-12_600.);
    let mut placed = Vec::<[f64;2]>::new();
    for (w,way) in roads.ways.iter().enumerate() {
        if way.kind != Kind::Street || way.bridge || way.tunnel || way.width < 9. || way.length <= 42. { continue; }
        let middle = roads.along(w,way.length*0.5).0;
        // Keep both directions of the scripted home-to-gate drive clear on Government Hill.
        if GOVERNMENT_HILL.holds(middle) && matches!(w,30402..=30413 | 30418 | 30745 | 30850..=30851 | 36235..=36238) {
            continue;
        }
        let dense = DOWNTOWN_CORE.holds(middle) || MIDTOWN.holds(middle);
        if !dense && !in_neighbourhood(middle) { continue; }
        // Hydrants stand 6.5 m past the widest cross street's edge. Leave another car length clear.
        let pad = |node| roads.at(node).iter().map(|&id| roads.ways[id as usize].width*0.5)
            .fold(0.,f64::max)+11.;
        // On short downtown blocks off an avenue, use the approach kerb. Hydrants at the
        // junction are always on the departing side. Keep the opposite end clear as usual.
        let approach = dense && !way.one_way && way.length<65. && roads.at(way.from).iter()
            .any(|&id| matches!(roads.ways[id as usize].kind,Kind::Primary | Kind::Secondary));
        let start = pad(way.from)-if approach { 6.9 } else { 0. };
        let stop = way.length-pad(way.to);
        let side = if !approach && (way.one_way || w.is_multiple_of(2)) { 1. } else { -1. };
        let offset = (way.width*0.5-2.30)*side;
        let stride = if dense { 31. } else { 26. };
        for i in 0..=((stop-start)/stride).floor() as i32 {
            let roll = chance(hash(w as i32,i,813));
            if roll >= if dense { 0.65 } else { 0.36 } { continue; }
            let count = if !dense { 1 } else if roll<0.35 && way.length>65. { 2 } else { 3 };
            for slot in 0..count {
                let mut d = start+f64::from(i)*stride+f64::from(slot)*if approach { 5.35 } else { 6.5 };
                // A long vehicle turning between side streets needs extra room at the corner.
                if !dense && d<18. && roads.at(way.from).len()>=3 { d = 24.; }
                if d>stop { break; }
                let (pt,heading) = roads.along(w,d);
                if !in_neighbourhood(pt) && !MIDTOWN.holds(pt) { continue; }
                let (s,c) = guns_core::math::sin_cos(heading);
                let at = [pt[0]+c*offset,pt[1]-s*offset];
                // Keep bends, doors and access roads clear, including across chunk boundaries.
                if [-20.,20.].iter().any(|a| {
                    let (p,_) = roads.along(w,d+a);
                    ((p[0]-pt[0])*c-(p[1]-pt[1])*s).abs()>0.22
                }) || placed.iter().any(|q| guns_core::v3(q[0]-at[0],0.,q[1]-at[1]).length_sq()<27.)
                    || towns.over(at,3.5).next().is_some()
                    || roads.near(at,20.).into_iter().any(|o| o!=w && roads.away(o,at)<=roads.ways[o].width*0.5+4.) {
                    continue;
                }
                placed.push(at);
                car(w,d,offset,at,heading+if side<0. { core::f64::consts::PI } else { 0. });
            }
        }
    }
}
