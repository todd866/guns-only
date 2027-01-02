//! Residential driveways in front of garage doors that face a road within 40 m.
//!
//! Shared between road/snowbank laying (`made.rs`), parked driveway cars (`towns.rs`),
//! yard clearance (`neighbourhood.rs`), and grass suppression (`paint.rs`). Trees are never cut:
//! if a tree, water, another building, or a slope steeper than 12% blocks the way, no drive is laid.

use guns_core::math::{atan2, sin_cos};
use guns_world::roads::{Kind, Roads, to_line};
use guns_world::towns::{Build, Building, Towns};
use guns_world::{Ground, maps};

use super::bake::hash;
use super::plants::{self, Soil};

/// One cleared residential driveway from a garage door to the edge of a road.
#[derive(Clone, Copy, Debug)]
pub struct Driveway {
    /// Start at the garage front wall.
    pub from: [f64; 2],
    /// End at the edge of the road carriageway.
    pub to: [f64; 2],
    /// Length from garage wall to road edge, metres.
    pub length: f64,
    /// Half-width of the cleared driving surface, metres.
    pub half_width: f64,
    /// Road way index it meets.
    pub way: usize,
    /// Station along that road way, metres.
    pub road_along: f64,
    /// Which side of that road (`+1.0` = right edge, `-1.0` = left edge).
    pub road_side: f64,
    /// Optional parked car resting on the drive: `(centre, heading)`.
    pub car: Option<([f64; 2], f64)>,
}

const MAX_DRIVE: f64 = 40.0;
const MIN_DRIVE: f64 = 3.0;
const MAX_GRADE: f64 = 0.12;

/// Compute the driveway for a single house, if its garage door faces or nearly faces a road
/// within 40 m and the path is clear of water, other buildings, steep slopes (>12%), and trees.
pub(super) fn house_driveway(
    b: &Building,
    ground: &Ground,
    soil: Option<&Soil>,
    roads: &Roads,
    towns: &Towns,
) -> Option<Driveway> {
    if b.build != Build::House || *ground.map() != maps::ALASKA {
        return None;
    }
    let (_, _, reverse) = b.house_front(|x, z| ground.height(x, z), roads);
    let split = b.house_split(reverse)?;
    let g = split.garage;
    let (s, c) = sin_cos(f64::from(g.heading));
    // Local +Z (front face of garage) points along (-c, s).
    let facing = [-c, s];
    let door = [
        f64::from(g.at[0]) + facing[0] * (0.5 * f64::from(g.width)),
        f64::from(g.at[1]) + facing[1] * (0.5 * f64::from(g.width)),
    ];
    let half_width = if g.length >= 5.5 { 1.95 } else { 1.65 };

    let nearby = roads.near(door, MAX_DRIVE + 12.0);
    let mut best_score = f64::MAX;
    let mut best: Option<Driveway> = None;

    for &w in &nearby {
        let way = &roads.ways[w];
        if way.tunnel
            || way.bridge
            || !matches!(way.kind, Kind::Street | Kind::Service | Kind::Tertiary | Kind::Secondary | Kind::Primary)
        {
            continue;
        }
        let line = roads.line(w);
        let walked = roads.walked(w);
        for (seg_idx, pair) in line.windows(2).enumerate() {
            let [a, p1] = [pair[0], pair[1]].map(|p| p.map(f64::from));
            let [dx, dz] = [p1[0] - a[0], p1[1] - a[1]];
            let seg_len2 = dx * dx + dz * dz;
            if seg_len2 < 1e-6 {
                continue;
            }
            let t = (((door[0] - a[0]) * dx + (door[1] - a[1]) * dz) / seg_len2).clamp(0.0, 1.0);
            let road_pt = [a[0] + t * dx, a[1] + t * dz];
            let [vx, vz] = [road_pt[0] - door[0], road_pt[1] - door[1]];
            let dist = (vx * vx + vz * vz).sqrt();
            let length = dist - way.width * 0.5;
            if !(MIN_DRIVE..=MAX_DRIVE).contains(&length) || dist < 1e-6 {
                continue;
            }
            let dir = [vx / dist, vz / dist];
            let forward = dir[0] * facing[0] + dir[1] * facing[1];
            // Garage door must face or nearly face the road (within ~30 degrees, never cutting diagonally across the yard).
            if forward < 0.86 {
                continue;
            }
            let score = length + 4.0 * (1.0 - forward);
            if score >= best_score {
                continue;
            }
            let end = [door[0] + dir[0] * length, door[1] + dir[1] * length];
            // Never graze the front wall or front porch of the house's own main wing.
            let m = split.main;
            let main_front = [
                f64::from(m.at[0]) + facing[0] * (0.5 * f64::from(m.width) + 1.0),
                f64::from(m.at[1]) + facing[1] * (0.5 * f64::from(m.width) + 1.0),
            ];
            if to_line(main_front, door, end) < half_width + 1.2 {
                continue;
            }
            // Must actually meet this road's edge without a nearer segment of the same or another road intervening.
            if (roads.away(w, end) - way.width * 0.5).abs() > 0.25 {
                continue;
            }
            let mid = [(door[0] + end[0]) * 0.5, (door[1] + end[1]) * 0.5];
            let crosses_other = nearby.iter().any(|&other| {
                if other == w {
                    return false;
                }
                let ow = &roads.ways[other];
                if ow.tunnel || ow.bridge {
                    return false;
                }
                let pad = ow.width * 0.5 + 1.0;
                roads.away(other, mid) < pad || roads.away(other, end) < ow.width * 0.5 + 0.3
            });
            if crosses_other {
                continue;
            }

            // Check clearance: water, another house/building, slope > 12%, and existing trees.
            let right = [dir[1], -dir[0]];
            let steps = (length / 1.0).ceil().max(2.0) as usize;
            let mut prev_h = ground.height(door[0], door[1]);
            let end_h = ground.height(end[0], end[1]);
            if (end_h - prev_h).abs() > MAX_GRADE * length {
                continue;
            }
            let mut clear = prev_h > 0.3 && end_h > 0.3;
            for k in 1..=steps {
                if !clear {
                    break;
                }
                let frac = k as f64 / steps as f64;
                let p = [door[0] + dir[0] * (length * frac), door[1] + dir[1] * (length * frac)];
                let h = ground.height(p[0], p[1]);
                let step_len = length / steps as f64;
                if h <= 0.3 || (h - prev_h).abs() > MAX_GRADE * step_len {
                    clear = false;
                    break;
                }
                prev_h = h;
                // Cross-slope check across the drive width.
                let hl = ground.height(p[0] - right[0] * half_width, p[1] - right[1] * half_width);
                let hr = ground.height(p[0] + right[0] * half_width, p[1] + right[1] * half_width);
                if hl <= 0.3 || hr <= 0.3 || (hr - hl).abs() > MAX_GRADE * (2.0 * half_width) {
                    clear = false;
                    break;
                }
                // Water cover check.
                if let Some(s) = soil
                    && (s.is_wet(p[0], p[1]) || s.cover_at(p[0], p[1])[2] > 0.25)
                {
                    clear = false;
                    break;
                }
                // Keep clear of all other buildings (allow touching own house only near the door).
                let margin = if frac * length < 1.2 { 0.3 } else { half_width + 0.2 };
                if towns.over(p, margin).any(|other| !std::ptr::eq(other, b)) {
                    clear = false;
                    break;
                }
            }
            if !clear {
                continue;
            }
            // Trees are not cut: if an existing tree stands in or beside the drive, skip it.
            if let Some(s) = soil
                && plants::has_alaska_tree_near(door, end, half_width + 0.55, s, ground, roads, towns)
            {
                continue;
            }

            let seg_len = seg_len2.sqrt();
            let road_along = f64::from(walked[seg_idx]) + t * seg_len;
            // Side of the road: `side` of `Cut` points right of way direction (dz, -dx) / seg_len.
            let road_right = [dz / seg_len, -dx / seg_len];
            let to_door = [door[0] - road_pt[0], door[1] - road_pt[1]];
            let road_side = if to_door[0] * road_right[0] + to_door[1] * road_right[1] >= 0.0 { 1.0 } else { -1.0 };

            let h_bits = hash(b.at[0] as i32, b.at[1] as i32, 761);
            let car = if length >= 6.8 && (h_bits & 1) == 0 {
                // Place car clear of both garage door and road edge.
                let along_car = (3.4_f64).min(length - 3.3).max(3.05);
                let cp = [door[0] + dir[0] * along_car, door[1] + dir[1] * along_car];
                let drive_heading = atan2(dir[0], dir[1]);
                let car_heading = if (h_bits >> 1).is_multiple_of(5) {
                    drive_heading
                } else {
                    drive_heading + core::f64::consts::PI
                };
                let (cs, cc) = sin_cos(car_heading);
                let corners_clear = [(-0.98_f64, -2.60_f64), (0.98, -2.60), (-0.98, 2.60), (0.98, 2.60)]
                    .into_iter()
                    .all(|(rx, fz)| {
                        let q = [cp[0] + cc * rx + cs * fz, cp[1] - cs * rx + cc * fz];
                        towns.over(q, 0.15).next().is_none()
                    });
                if corners_clear
                    && towns.over(cp, 1.35).all(|other| std::ptr::eq(other, b))
                    && roads.away(w, cp) > way.width * 0.5 + 2.7
                {
                    Some((cp, car_heading))
                } else {
                    None
                }
            } else {
                None
            };

            best_score = score;
            best = Some(Driveway { from: door, to: end, length, half_width, way: w, road_along, road_side, car });
        }
    }
    best
}

/// All valid residential driveways across Alaska, deduplicated so two neighbouring mouths
/// never overlap on the same road bank.
pub(super) fn all(ground: &Ground, soil: Option<&Soil>, roads: &Roads, towns: &Towns) -> Vec<Driveway> {
    if *ground.map() != maps::ALASKA {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut by_way: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
    for b in &towns.buildings {
        if b.build != Build::House || b.length <= 14.0 {
            continue;
        }
        let Some(d) = house_driveway(b, ground, soil, roads, towns) else {
            continue;
        };
        let mouths = by_way.entry(d.way).or_default();
        if mouths.iter().any(|&(along, side)| side == d.road_side && (along - d.road_along).abs() < 4.2) {
            continue;
        }
        mouths.push((d.road_along, d.road_side));
        out.push(d);
    }
    out
}

/// Whether a point lies on or within `pad` metres of a driveway.
pub(super) fn hits(drives: &[([f64; 2], [f64; 2], f64)], p: [f64; 2], pad: f64) -> bool {
    drives.iter().any(|&(a, b, half)| to_line(p, a, b) < half + pad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::bake::Baked;
    use guns_world::Pack;

    #[test]
    fn driveways_respect_slope_water_buildings_trees_and_park_cars() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let world = read("alaska.gwp");
        let pack = Pack::open(&world).unwrap();
        let ground = Ground::read(&pack).unwrap();
        let baked = Baked::new(&pack, &ground).unwrap();
        let half = baked.near.iter().position(|(side, _)| *side == plants::SIDE).unwrap_or(0);
        let soil = Soil {
            green: baked.near[half].1.iter().map(|t| t[plants::GREEN]).collect(),
            wet: plants::wet(&baked.cover[0].1).collect(),
            cover: baked.cover[half].1.clone(),
            kinds: baked.kinds[0].1.clone(),
        };
        let roads = Roads::read(&read("alaska.gwr")).unwrap();
        let towns = Towns::read(&read("alaska.gwt")).unwrap();
        let drives = all(&ground, Some(&soil), &roads, &towns);
        let with_car = drives.iter().filter(|d| d.car.is_some()).count();
        let eligible_car = drives.iter().filter(|d| d.length >= 6.8).count();
        println!("Alaska driveways: {} total, {} eligible for car, {} parked cars", drives.len(), eligible_car, with_car);
        assert!(drives.len() > 2000, "expected thousands of residential drives, got {}", drives.len());
        assert!(with_car > eligible_car / 3 && with_car < (eligible_car * 2) / 3,
            "expected about half of drives to have a parked car: {with_car}/{eligible_car}");
        for d in drives.iter().step_by(7) {
            assert!((MIN_DRIVE..=MAX_DRIVE).contains(&d.length));
            let h0 = ground.height(d.from[0], d.from[1]);
            let h1 = ground.height(d.to[0], d.to[1]);
            assert!(h0 > 0.3 && h1 > 0.3);
            assert!((h1 - h0).abs() <= MAX_GRADE * d.length + 1e-6);
            assert!(!plants::has_alaska_tree_near(d.from, d.to, d.half_width + 0.55, &soil, &ground, &roads, &towns));
            if let Some((cp, _)) = d.car {
                let way = &roads.ways[d.way];
                assert!(roads.away(d.way, cp) > way.width * 0.5 + 2.5);
            }
        }
    }
}
