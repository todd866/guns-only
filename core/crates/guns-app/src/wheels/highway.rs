//! The Seward Highway out of Anchorage along Turnagain Arm: spine, mileposts, side spurs,
//! road snapping, and fine-map turnaround boundary.
//!
//! All coordinates are verified against OpenStreetMap in `alaska.gwr` inside the 122.88 km
//! fine terrain square (`NEAR_HALF = 61,440 m`). Continuously drivable from Downtown Anchorage
//! past Potter Marsh, Beluga Point, Indian, Bird Creek, Girdwood (60.8 km junction / 65.6 km town),
//! Portage (78.8 km, plus 8.1 km Portage Glacier Road spur to Portage Lake), and up Turnagain Pass
//! to the southern fine-map boundary at 98.4 km (`north = -61,285 m`).

use crate::land::Land;
use crate::wheels::under::Near;
use guns_core::math::{atan2, cos, sin_cos, sq, wrap_pi};
use guns_core::{Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};
use guns_render::guns_world::NEAR_HALF;
use guns_render::guns_world::roads::RoadSpot;

/// Metres per statute mile.
pub const MILE_M: f64 = 1_609.344;
/// Safe inner margin inside `NEAR_HALF` so cars stay well inside the fine 30 m terrain grid.
pub const FINE_MARGIN: f64 = NEAR_HALF - 450.0;
/// Southbound Turnagain Pass turnaround warning line, north metres.
pub const SOUTH_EDGE_NORTH: f64 = -60_750.0;

/// Verified highway spine points from Downtown Anchorage south along Turnagain Arm to Turnagain Pass:
/// (east_m, north_m, km_from_anchorage, stretch_name).
pub const SPINE: &[([f64; 2], f64, &str)] = &[
    ([-38_527.0, -10_311.0], 0.0, "ANCHORAGE"),
    ([-38_071.0, -15_304.0], 5.3, "SOUTH ANCHORAGE"),
    ([-38_082.0, -20_147.0], 10.2, "SOUTH ANCHORAGE"),
    ([-36_842.0, -24_972.0], 15.3, "RABBIT CREEK"),
    ([-34_843.0, -28_731.0], 21.8, "POTTER MARSH"),
    ([-33_167.0, -30_961.0], 22.5, "POTTER MARSH"),
    ([-31_193.0, -32_673.0], 25.9, "MCHUGH CREEK"),
    ([-29_120.0, -33_779.0], 28.4, "BELUGA POINT"),
    ([-26_952.0, -34_496.0], 30.0, "TURNAGAIN ARM"),
    ([-24_944.0, -36_084.0], 33.4, "FALLS CREEK"),
    ([-23_020.0, -36_225.0], 35.4, "WINDY CORNER"),
    ([-20_949.0, -36_373.0], 36.9, "TURNAGAIN ARM"),
    ([-19_233.0, -36_052.0], 39.4, "INDIAN"),
    ([-17_598.0, -37_344.0], 40.9, "INDIAN"),
    ([-15_506.0, -38_546.0], 44.4, "BIRD CREEK"),
    ([-14_273.0, -39_724.0], 45.1, "BIRD CREEK"),
    ([-12_069.0, -40_698.0], 48.2, "BIRD POINT"),
    ([-10_476.0, -42_355.0], 50.0, "BIRD POINT"),
    ([-5_307.0, -41_382.0], 55.3, "TURNAGAIN ARM"),
    ([-937.0, -41_052.0], 60.8, "GIRDWOOD JUNCTION"),
    ([5_571.0, -47_374.0], 69.1, "TWENTY MILE FLATS"),
    ([6_288.0, -49_035.0], 70.9, "TWENTY MILE FLATS"),
    ([9_081.0, -52_279.0], 75.3, "PORTAGE FLATS"),
    ([8_950.0, -54_071.0], 78.8, "PORTAGE"),
    ([5_650.0, -52_279.0], 82.5, "INGRAM CREEK"),
    ([2_048.0, -53_606.0], 87.1, "TURNAGAIN PASS"),
    ([-2_023.0, -56_484.0], 92.1, "TURNAGAIN PASS"),
    ([-3_199.0, -57_934.0], 95.2, "TURNAGAIN PASS"),
    ([-4_485.0, -60_597.0], 97.7, "TURNAGAIN PASS"),
    ([-4_776.0, -61_285.0], 98.4, "TURNAGAIN PASS"),
];

/// Side spurs off the Seward Highway that are continuously drivable in `alaska.gwr`.
pub const GIRDWOOD_SPUR: &[([f64; 2], &str)] = &[
    ([-937.0, -41_052.0], "GIRDWOOD JUNCTION"),
    ([850.0, -39_800.0], "ALYESKA HIGHWAY"),
    ([2_054.0, -38_735.0], "GIRDWOOD"),
];

pub const PORTAGE_SPUR: &[([f64; 2], &str)] = &[
    ([8_950.0, -54_071.0], "PORTAGE"),
    ([13_000.0, -56_300.0], "PORTAGE GLACIER RD"),
    ([16_575.0, -58_431.0], "PORTAGE LAKE"),
];

/// Default Free Drive departure on the Seward Highway heading south out of Anchorage toward Potter Marsh.
pub const DEPARTURE: [f64; 2] = [-36_842.0, -24_972.0];
pub const DEPARTURE_HEADING_DEG: f64 = 165.0;

/// Southern Turnagain Pass turnaround point just north of the fine-map boundary.
pub const TURNAROUND_AT: [f64; 2] = [-4_485.0, -60_597.0];

/// Where a vehicle sits relative to the Seward Highway corridor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Milepost {
    /// Kilometres from Downtown Anchorage along the highway spine.
    pub km: f64,
    /// Statute miles from Downtown Anchorage.
    pub miles: f64,
    /// Nearest named highway stretch or side spur.
    pub stretch: &'static str,
    /// Corridor southbound heading at this stretch, radians.
    pub heading: f64,
    /// Distance laterally from the highway spine or spur, metres.
    pub off_highway: f64,
    /// True when approaching the southern fine-map boundary on Turnagain Pass.
    pub near_boundary: bool,
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

fn project(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> (f64, f64) {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let len_sq = (sq(d[0]) + sq(d[1])).max(1e-9);
    let t = ((q[0] * d[0] + q[1] * d[1]) / len_sq).clamp(0.0, 1.0);
    let dist = apart(q, [d[0] * t, d[1] * t]);
    (t, dist)
}

/// Find the milepost and stretch name along the Seward Highway (including Girdwood and Portage spurs).
pub fn milepost(at: [f64; 2]) -> Milepost {
    let mut best = (f64::MAX, 0.0, SPINE[0].2, 0.0);
    for pair in SPINE.windows(2) {
        let (t, dist) = project(at, pair[0].0, pair[1].0);
        if dist < best.0 {
            let km = pair[0].1 + (pair[1].1 - pair[0].1) * t;
            let stretch = if t < 0.5 { pair[0].2 } else { pair[1].2 };
            let heading = atan2(pair[1].0[0] - pair[0].0[0], pair[1].0[1] - pair[0].0[1]);
            best = (dist, km, stretch, heading);
        }
    }
    for (spur, base_km) in [(GIRDWOOD_SPUR, 60.8), (PORTAGE_SPUR, 78.8)] {
        let mut walked = 0.0;
        for pair in spur.windows(2) {
            let seg = apart(pair[0].0, pair[1].0);
            let (t, dist) = project(at, pair[0].0, pair[1].0);
            if dist + 80.0 < best.0 {
                let km = base_km + (walked + seg * t) * 0.001;
                let stretch = if t < 0.5 { pair[0].1 } else { pair[1].1 };
                let heading = atan2(pair[1].0[0] - pair[0].0[0], pair[1].0[1] - pair[0].0[1]);
                best = (dist, km, stretch, heading);
            }
            walked += seg;
        }
    }
    let near_boundary = at[1] <= SOUTH_EDGE_NORTH || at[0].abs() >= FINE_MARGIN || at[1].abs() >= FINE_MARGIN;
    Milepost {
        km: best.1,
        miles: best.1 * 1_000.0 / MILE_M,
        stretch: best.2,
        heading: best.3,
        off_highway: best.0,
        near_boundary,
    }
}

/// Snap any position onto the right-hand lane of the nearest drivable road inside the fine-map margin,
/// facing the travel direction closest to `preferred_heading`.
pub fn snap_to_road(at: [f64; 2], preferred_heading: f64, land: &dyn Land) -> Option<([f64; 2], f64, f64)> {
    let clamped = [at[0].clamp(-FINE_MARGIN, FINE_MARGIN), at[1].clamp(-FINE_MARGIN, FINE_MARGIN)];
    let built = land.built()?;
    let spot: RoadSpot = built.roads.nearest_drivable(clamped, preferred_heading, 4_000.0)?;
    let mut heading = spot.heading;
    // Near the southern fine-map boundary on Turnagain Pass, face north back toward Anchorage.
    if spot.at[1] < SOUTH_EDGE_NORTH - 120.0 && cos(heading) < 0.0 {
        heading = wrap_pi(heading + core::f64::consts::PI);
    }
    let mut near = Near::default();
    near.look(v3(spot.at[0], 0.0, spot.at[1]), land);
    let y = near.footing(spot.at, land.height(spot.at[0], spot.at[1]), land, None).height + 0.08;
    Some((spot.at, heading, y))
}

/// At a divided highway start, let either child accelerate past the other.
/// Only use a neighbouring lane with the same direction of travel.
pub(super) fn adjacent_lane(pos: V3, h: f64, land: &dyn Land) -> Option<([f64; 2], f64)> {
    let roads = &land.built()?.roads;
    let spot = roads.nearest_drivable([pos.x, pos.z], h, 12.)?;
    let way = &roads.ways[spot.way];
    let spacing = way.lane_spacing();
    if !way.one_way || way.lanes < 2 || spacing < 3. || cos(spot.heading - h) < 0.96 {
        return None;
    }
    let (s, c) = sin_cos(spot.heading);
    let dx = pos.x - spot.at[0];
    let dz = pos.z - spot.at[1];
    if dx*dx + dz*dz > sq(0.65) { return None; }
    Some(([spot.at[0] - c*spacing, spot.at[1] + s*spacing], spot.heading))
}

/// Start on the current map’s road, even before a save exists.
pub fn departure_pose(land: &dyn Land) -> ([f64; 2], f64) {
    if *land.map() == guns_render::guns_world::maps::PACIFIC {
        return super::coast::departure(land);
    }
    let pref = guns_core::units::deg(DEPARTURE_HEADING_DEG);
    snap_to_road(DEPARTURE, pref, land).map_or((DEPARTURE, pref), |(at, h, _)| (at, h))
}

/// Roadside highway markers: milepost shoulder boards at key spine points and the Turnagain Pass
/// southern turnaround signs. Culled to 450 m around `eye` so GPU cost stays negligible.
pub fn roadside_bodies(eye: V3, land: &dyn Land) -> Vec<Body> {
    const REACH_SQ: f64 = 450.0 * 450.0;
    const SIGN_GREEN: [f32; 3] = [0.025, 0.22, 0.07];
    const WARN_AMBER: [f32; 3] = [0.70, 0.34, 0.02];
    let mut out = Vec::new();

    for (i, pair) in SPINE.windows(2).enumerate() {
        // Place subtle roadside milepost markers at selected highway points (every second spine point).
        if i == 0 || i % 2 != 0 {
            continue;
        }
        let at = pair[0].0;
        if sq(at[0] - eye.x) + sq(at[1] - eye.z) > REACH_SQ {
            continue;
        }
        let heading = atan2(pair[1].0[0] - at[0], pair[1].0[1] - at[1]);
        let (s, c) = sin_cos(heading);
        // Set 8.5 m off the highway centreline on the right shoulder so traffic and players stay clear.
        let p = [at[0] + c * 8.5, at[1] - s * 8.5];
        let y = land.height(p[0], p[1]);
        let turn = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        out.push(Body { shape: Shape::Booth, at: v3(p[0], y, p[1]), turn, scale: 0.85, tint: SIGN_GREEN, pose: [0.0; 4], vel: V3::ZERO });
    }

    // Southern Turnagain Pass fine-map turnaround warning markers on both shoulders.
    if sq(TURNAROUND_AT[0] - eye.x) + sq(TURNAROUND_AT[1] - eye.z) <= REACH_SQ {
        let heading = atan2(SPINE[SPINE.len() - 1].0[0] - TURNAROUND_AT[0], SPINE[SPINE.len() - 1].0[1] - TURNAROUND_AT[1]);
        let (s, c) = sin_cos(heading);
        for side in [-1.0, 1.0] {
            let p = [TURNAROUND_AT[0] + c * 7.5 * side, TURNAROUND_AT[1] - s * 7.5 * side];
            let y = land.height(p[0], p[1]);
            let turn = Quat::from_heading_pitch_bank(heading + core::f64::consts::PI, 0.0, 0.0);
            out.push(Body { shape: Shape::RoadBoard, at: v3(p[0], y, p[1]), turn, scale: 1.0, tint: WARN_AMBER, pose: [0.0; 4], vel: V3::ZERO });
            for k in [-2.2, 2.2] {
                let cp = [p[0] + s * k, p[1] + c * k];
                out.push(Body { shape: Shape::Cone, at: v3(cp[0], land.height(cp[0], cp[1]), cp[1]), turn, scale: 1.0, tint: WARN_AMBER, pose: [0.0; 4], vel: V3::ZERO });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mileposts_increase_monotonically_along_seward_highway() {
        for pair in SPINE.windows(2) {
            assert!(pair[1].1 > pair[0].1, "non-monotonic km: {:?} -> {:?}", pair[0], pair[1]);
            assert!(pair[0].0[0].abs() < NEAR_HALF && pair[0].0[1].abs() < NEAR_HALF);
        }
        let beluga = milepost([-29_120.0, -33_779.0]);
        assert_eq!(beluga.stretch, "BELUGA POINT");
        assert!((beluga.km - 28.4).abs() < 0.2 && beluga.off_highway < 5.0 && !beluga.near_boundary);

        let girdwood = milepost([2_054.0, -38_735.0]);
        assert_eq!(girdwood.stretch, "GIRDWOOD");
        assert!(girdwood.km > 63.0 && girdwood.km < 67.0);

        let portage_lake = milepost([16_575.0, -58_431.0]);
        assert_eq!(portage_lake.stretch, "PORTAGE LAKE");
        assert!(portage_lake.km > 85.0 && portage_lake.km < 90.0);

        let edge = milepost([-4_776.0, -61_200.0]);
        assert!(edge.near_boundary && edge.km > 97.0);
    }
}
