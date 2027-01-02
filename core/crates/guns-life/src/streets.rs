//! Street measurements shared with street furniture, parked traffic and the pavement mesh.

use guns_core::math::{sin_cos, sq};
use guns_core::{V3, v3};
use guns_world::{roads::{Kind, Roads, to_line}, towns::{Build, Building, Lot, Towns}};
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

/// Anchorage Bowl + Girdwood residential zones where houses get porches, flues, lamps, and yard props.
pub fn furnished_house(b: &Building) -> bool {
    if b.build != Build::House || b.height < 4.5 || !(5.5..=32.0).contains(&b.length) || b.width > 24.0 {
        return false;
    }
    let at = b.at.map(f64::from);
    Zone::new(-46_000.0, -31_000.0, -27_000.0, -7_700.0).holds(at)
        || Zone::new(1_000.0, 3_200.0, -39_500.0, -37_500.0).holds(at)
        || in_neighbourhood(at)
}

/// The bits that settle whether a house has a flue, where it stands and whether it smokes.
pub fn flue_choice(b: &Building) -> u32 {
    hash(b.at[0] as i32, b.at[1] as i32, 745)
}

/// Ridge position (at roof peak) and hash bits of a furnished house's chimney or stove flue.
/// Shared by 3D flue placement and cold-day chimney smoke.
pub fn house_flue(b: &Building, height: impl Fn(f64, f64) -> f64, roads: &Roads) -> Option<(V3, f64, u32)> {
    if !furnished_house(b) {
        return None;
    }
    let base = b.house_front(&height, roads);
    let split = b.house_split(base.2);
    let main = split.map_or(*b, |s| s.main);
    let choice = flue_choice(b);
    if main.width < 4.0 || main.length < 7.0 || choice & 3 == 0 {
        return None;
    }
    let top = base.0 + f64::from((main.height * 2.0).floor().min(255.0)) * 0.5;
    let heading = f64::from(main.heading);
    let (s, c) = sin_cos(heading);
    let shift = split.map_or(0.0, |sp| -0.5 * f64::from(b.length - sp.main.length) * f64::from(sp.garage_end));
    let along = shift
        + f64::from(main.length)
            * (0.19 + 0.16 * f64::from(choice >> 16) / 65535.0)
            * if choice & 4 == 0 { -1.0 } else { 1.0 };
    Some((v3(f64::from(b.at[0]) + s * along, top, f64::from(b.at[1]) + c * along), heading, choice))
}

/// Kind of lived-in yard prop around an Alaskan house.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YardProp {
    Woodpile,
    FenceRail,
    FenceBoard,
    Snowman,
    Sled,
    Shovel,
    Birdhouse,
}

impl YardProp {
    pub fn model_name(self) -> &'static str {
        match self {
            Self::Woodpile => "yard_woodpile",
            Self::FenceRail => "yard_fence_rail",
            Self::FenceBoard => "yard_fence_board",
            Self::Snowman => "yard_snowman",
            Self::Sled => "yard_sled",
            Self::Shovel => "yard_shovel",
            Self::Birdhouse => "yard_birdhouse",
        }
    }

    /// Small items disappear by 120 m; larger yard structures (woodpile, fences) by 260 m.
    pub fn small(self) -> bool {
        matches!(self, Self::Snowman | Self::Sled | Self::Shovel | Self::Birdhouse)
    }
}

/// One placed yard prop: shared between instanced rendering and solid car collision.
#[derive(Clone, Copy, Debug)]
pub struct YardItem {
    pub prop: YardProp,
    pub at: [f64; 2],
    pub heading: f64,
    /// Half-extents `(right, along)` for solid collision when a car leaves the road (`None` for light/seasonal props).
    pub solid_half: Option<[f64; 2]>,
    pub solid_height: f64,
}

/// Deterministic set of 0, 2, or 3 yard props for one house. Always the same house, never standing in
/// a road, another building, a doorway, a front walk corridor, or in front of a garage door.
pub fn house_yard_items(
    b: &Building,
    height: impl Fn(f64, f64) -> f64,
    roads: &Roads,
    towns: &Towns,
) -> Vec<YardItem> {
    let mut out = Vec::new();
    if !furnished_house(b) {
        return out;
    }
    let h = hash(b.at[0] as i32, b.at[1] as i32, 787);
    // About a quarter of houses have an open bare yard so the rest feel chosen, not scattered.
    if (h & 3) == 0 {
        return out;
    }
    let (floor, _, reverse) = b.house_front(&height, roads);
    let split = b.house_split(reverse);
    let main = split.map_or(*b, |s| s.main);
    let main_heading = if split.is_some() {
        f64::from(main.heading)
    } else if reverse {
        f64::from(b.heading) + if b.heading > 0.0 { -core::f64::consts::PI } else { core::f64::consts::PI }
    } else {
        f64::from(b.heading)
    };
    let (ms, mc) = sin_cos(main_heading);
    // Along main wall (+u) is (ms, mc); outward from front wall (+v) is (-mc, ms).
    let front_dir = [-mc, ms];
    let front_heading = main_heading - core::f64::consts::FRAC_PI_2;
    let main_half_l = 0.5 * f64::from(main.length);
    let main_half_w = 0.5 * f64::from(main.width);
    let pt = |u: f64, v: f64| -> [f64; 2] {
        [
            f64::from(main.at[0]) + ms * u + front_dir[0] * (main_half_w + v),
            f64::from(main.at[1]) + mc * u + front_dir[1] * (main_half_w + v),
        ]
    };

    // Match front door bay position on `main`.
    let gpu_len = (main.length * 16.0).floor() / 16.0;
    let bays = (gpu_len / 3.2 + 0.5).floor().max(1.0);
    let door_u = f64::from(((bays * 0.5).floor() + 0.5) * gpu_len / bays - 0.5 * gpu_len);
    let door_pt = pt(door_u, 0.0);
    let walk_far = pt(door_u, 22.0);

    // Keep the garage apron clear even if a tree prevented paving a drive.
    let garage_corridor = split.map(|sp| {
        let g = sp.garage;
        let (gs, gc) = sin_cos(f64::from(g.heading));
        let gf = [-gc, gs];
        let a = [f64::from(g.at[0]) + gf[0] * 0.5 * f64::from(g.width), f64::from(g.at[1]) + gf[1] * 0.5 * f64::from(g.width)];
        let z = [a[0] + gf[0] * 26.0, a[1] + gf[1] * 26.0];
        (a, z, if g.length >= 5.5 { 2.3 } else { 2.0 })
    });

    let near_ways = roads.near(b.at.map(f64::from), 32.0);
    let clear_of_roads = |p: [f64; 2], pad: f64| -> bool {
        near_ways.iter().all(|&w| {
            let way = &roads.ways[w];
            way.tunnel || roads.away(w, p) > way.width * 0.5 + pad
        })
    };
    let clear_of_buildings = |p: [f64; 2], pad: f64, allow_self: bool| -> bool {
        towns.over(p, pad).all(|other| allow_self && std::ptr::eq(other, b))
    };
    let clear_of_corridors = |p: [f64; 2], pad: f64| -> bool {
        if to_line(p, door_pt, walk_far) < 1.35 + pad {
            return false;
        }
        if let Some((ga, gz, gw)) = garage_corridor
            && to_line(p, ga, gz) < gw + pad
        {
            return false;
        }
        true
    };
    let flat_enough = |p: [f64; 2], r: f64| -> bool {
        let h0 = height(p[0], p[1]);
        if h0 <= 0.3 || (h0 - floor).abs() > 1.2 {
            return false;
        }
        [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].into_iter().all(|(dx, dz)| (height(p[0] + dx, p[1] + dz) - h0).abs() < 0.42)
    };
    let far_from_existing = |list: &[YardItem], p: [f64; 2], min_d: f64| -> bool {
        list.iter().all(|it| sq(it.at[0] - p[0]) + sq(it.at[1] - p[1]) > sq(min_d))
    };

    // Choose 2 or 3 props from a curated combination table keyed by house hash.
    const SETS: [[YardProp; 3]; 8] = [
        [YardProp::FenceRail, YardProp::Woodpile, YardProp::Snowman],
        [YardProp::FenceBoard, YardProp::Birdhouse, YardProp::Shovel],
        [YardProp::Woodpile, YardProp::Sled, YardProp::Snowman],
        [YardProp::FenceRail, YardProp::Sled, YardProp::Shovel],
        [YardProp::Woodpile, YardProp::Birdhouse, YardProp::Shovel],
        [YardProp::FenceBoard, YardProp::Snowman, YardProp::Sled],
        [YardProp::Snowman, YardProp::Birdhouse, YardProp::Sled],
        [YardProp::FenceRail, YardProp::Woodpile, YardProp::Birdhouse],
    ];
    let set = SETS[((h >> 2) & 7) as usize];
    let want = if (h >> 5) & 1 == 0 { 2 } else { 3 };
    let side_pref = if (h >> 6) & 1 == 0 { -1.0_f64 } else { 1.0_f64 };
    // Avoid putting side-yard props against the garage join end.
    let open_end = split.map_or(side_pref, |sp| -f64::from(sp.garage_end));

    let mut placed_kinds = 0usize;
    for prop in set {
        if placed_kinds >= want {
            break;
        }
        match prop {
            YardProp::FenceRail | YardProp::FenceBoard => {
                // Place 1 or 2 low 3.6 m fence sections parallel to the front wall, leaving the walk and drive open.
                let mut added_fence = false;
                for &u_try in &[door_u + open_end * 3.8, door_u - open_end * 3.8] {
                    if (u_try).abs() + 1.5 > main_half_l + 2.5 {
                        continue;
                    }
                    let p = pt(u_try, 4.2);
                    let ends_ok = [-1.6, 0.0, 1.6].into_iter().all(|du| {
                        let q = [p[0] + ms * du, p[1] + mc * du];
                        clear_of_roads(q, 1.6) && clear_of_buildings(q, 0.45, false) && clear_of_corridors(q, 0.4)
                    });
                    if ends_ok && flat_enough(p, 1.6) && far_from_existing(&out, p, 2.0) {
                        out.push(YardItem {
                            prop,
                            at: p,
                            heading: front_heading,
                            solid_half: Some([1.8, 0.18]),
                            solid_height: 1.0,
                        });
                        added_fence = true;
                    }
                }
                if added_fence {
                    placed_kinds += 1;
                }
            }
            YardProp::Woodpile => {
                // Stacked woodpile under a small roof, tucked beside the front/side wall away from door and garage.
                let candidates = [
                    (open_end * (main_half_l - 1.3).max(2.0), 1.35, front_heading),
                    (open_end * (main_half_l + 1.2), -1.4, main_heading + if open_end > 0.0 { 0.0 } else { core::f64::consts::PI }),
                ];
                for (u, v, hdg) in candidates {
                    let p = pt(u, v);
                    if clear_of_roads(p, 2.0)
                        && clear_of_buildings(p, 0.55, false)
                        && clear_of_corridors(p, 0.85)
                        && flat_enough(p, 0.9)
                        && far_from_existing(&out, p, 1.8)
                    {
                        out.push(YardItem {
                            prop,
                            at: p,
                            heading: hdg,
                            solid_half: Some([0.85, 0.48]),
                            solid_height: 1.55,
                        });
                        placed_kinds += 1;
                        break;
                    }
                }
            }
            YardProp::Snowman => {
                let u = door_u + open_end * (2.6 + 0.9 * f64::from((h >> 8) & 3) / 3.0);
                let v = 2.6 + 1.2 * f64::from((h >> 10) & 3) / 3.0;
                let p = pt(u.clamp(-main_half_l + 0.8, main_half_l - 0.8), v);
                if clear_of_roads(p, 2.2)
                    && clear_of_buildings(p, 0.7, false)
                    && clear_of_corridors(p, 0.65)
                    && flat_enough(p, 0.5)
                    && far_from_existing(&out, p, 1.6)
                {
                    let turn = front_heading + (f64::from((h >> 12) & 7) - 3.5) * 0.14;
                    out.push(YardItem { prop, at: p, heading: turn, solid_half: None, solid_height: 1.55 });
                    placed_kinds += 1;
                }
            }
            YardProp::Sled => {
                // Lean neatly against the wall beside the front door (opposite the door lamp, clear of porch roof).
                let u = door_u - 1.48;
                if u.abs() < main_half_l - 0.55 {
                    let p = pt(u, 0.36);
                    if clear_of_roads(p, 1.5) && clear_of_buildings(p, 0.15, true) && flat_enough(p, 0.3) && far_from_existing(&out, p, 1.0) {
                        out.push(YardItem { prop, at: p, heading: front_heading, solid_half: None, solid_height: 1.15 });
                        placed_kinds += 1;
                    }
                }
            }
            YardProp::Shovel => {
                // Stuck upright in the snowbank beside the driveway or walk.
                let p = if let Some((ga, gz, gw)) = garage_corridor {
                    let [dx, dz] = [gz[0] - ga[0], gz[1] - ga[1]];
                    let long = (dx * dx + dz * dz).sqrt().max(1.0);
                    let [ux, uz] = [dx / long, dz / long];
                    let [rx, rz] = [uz, -ux];
                    [ga[0] + ux * 2.8 + rx * (gw + 0.15) * open_end, ga[1] + uz * 2.8 + rz * (gw + 0.15) * open_end]
                } else {
                    pt(door_u + open_end * 1.45, 2.4)
                };
                if clear_of_roads(p, 1.8)
                    && clear_of_buildings(p, 0.45, false)
                    && flat_enough(p, 0.35)
                    && far_from_existing(&out, p, 1.2)
                {
                    let turn = front_heading + 0.45 * open_end;
                    out.push(YardItem { prop, at: p, heading: turn, solid_half: None, solid_height: 1.3 });
                    placed_kinds += 1;
                }
            }
            YardProp::Birdhouse => {
                let u = door_u - open_end * (2.5 + 0.8 * f64::from((h >> 15) & 3) / 3.0);
                let v = 2.8 + 1.0 * f64::from((h >> 17) & 3) / 3.0;
                let p = pt(u.clamp(-main_half_l + 0.8, main_half_l - 0.8), v);
                if clear_of_roads(p, 2.0)
                    && clear_of_buildings(p, 0.65, false)
                    && clear_of_corridors(p, 0.55)
                    && flat_enough(p, 0.35)
                    && far_from_existing(&out, p, 1.5)
                {
                    out.push(YardItem {
                        prop,
                        at: p,
                        heading: front_heading,
                        solid_half: Some([0.22, 0.22]),
                        solid_height: 2.1,
                    });
                    placed_kinds += 1;
                }
            }
        }
    }
    out
}
