//! Shared geometry for the Alaska drone-race loop so terrain sheets, grass/bush clearance,
//! snowbanks, and wheel physics all read the exact same surveyed track bed.
use crate::Ground;
use guns_core::math::{atan2, sin_cos, smoothstep, sq, wrap_pi};

/// Ploughed main-track half-width, metres (10.8 m total width, inside 9..12 m).
pub const TRACK_HALF: f64 = 5.4;
/// Ploughed start/finish straight half-width, metres (12.0 m total width).
pub const YARD_TRACK_HALF: f64 = 6.0;
/// Outer corridor half-width including snowbanks/verge, metres.
pub const HALF_WIDTH: f64 = 8.0;
/// Local `along` coordinate of the start/finish line in `made.wgsl`, metres.
pub const START_ALONG: f64 = 42.0;

/// Control waypoints of the ~605 m closed loop in local property coordinates `[u, v]` (metres).
pub const WAYPOINTS: [[f64; 2]; 15] = [
    [-42.0, 0.0],   // 0: yard entry / ramp landing
    [  0.0, 0.0],   // 1: start/finish line
    [ 56.0, 0.0],   // 2: end of yard straight
    [ 98.0, 14.0],  // 3: pond entry
    [114.0, 56.0],  // 4: pond apex (sweeping ice bend)
    [ 98.0, 98.0],  // 5: pond exit
    [ 56.0, 120.0], // 6: straight approach to barn
    [ 12.0, 120.0], // 7: barn entry
    [-30.0, 120.0], // 8: barn exit
    [-66.0, 114.0], // 9: S-trail entry
    [-88.0, 90.0],  // 10: S-trail left apex
    [-78.0, 58.0],  // 11: S-trail middle inflection
    [-90.0, 28.0],  // 12: S-trail right bend
    [-84.0, 2.0],   // 13: line-up into big ramp
    [-68.0, 0.0],   // 14: straight ramp approach
];

/// Surveyed site on the Alaska map.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    /// World `[east, north]` origin of the local property frame (at the start/finish line).
    pub origin: [f64; 2],
    /// Compass heading of the yard straight (`+u`), radians.
    pub heading: f64,
    /// `+1.0` if `+v` extends to the right of `heading`, `-1.0` if to the left.
    pub flip_v: f64,
    /// Distance from yard centreline (`v = 0`) toward the road (`-v`), metres.
    pub road_dist: f64,
    /// Width of the adjacent road, metres.
    pub road_width: f64,
}

/// Verified open, level South Anchorage property beside a driven road.
pub const SITE: Site = Site {
    origin: [-37_893.424, -21_833.438],
    heading: -0.3573,
    flip_v: 1.0,
    road_dist: 24.4,
    road_width: 8.8,
};

impl Site {
    /// Map local property `[u, v]` (metres) to world `[east, north]`.
    pub fn world(self, [u, v]: [f64; 2]) -> [f64; 2] {
        let (s, c) = sin_cos(self.heading);
        let side = v * self.flip_v;
        [self.origin[0] + s * u + c * side, self.origin[1] + c * u - s * side]
    }

    /// Map world `[east, north]` to local property `[u, v]`.
    pub fn local(self, [x, z]: [f64; 2]) -> [f64; 2] {
        let (s, c) = sin_cos(self.heading);
        let (dx, dz) = (x - self.origin[0], z - self.origin[1]);
        let u = dx * s + dz * c;
        let side = dx * c - dz * s;
        [u, side * self.flip_v]
    }

    /// True if world point `p` lies in the mouth where the derby driveway joins the highway.
    pub fn near_driveway_mouth(self, p: [f64; 2]) -> bool {
        let [u, v] = self.local(p);
        (-42.0..=-14.0).contains(&u) && (v + self.road_dist).abs() < self.road_width * 0.5 + 4.5
    }
}

/// One sample along the closed derby loop.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub at: [f64; 2],
    /// Cumulative arc-length from waypoint 0, metres.
    pub along: f64,
    /// Unit vector pointing to the right of travel (`+side`).
    pub side: [f64; 2],
    /// Compass heading of travel, radians.
    pub heading: f64,
    /// Signed curvature `d(heading)/ds`, rad/m (positive = turning right).
    pub curv: f64,
    /// Ploughed visible half-width at this station, metres.
    pub half_width: f64,
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(b[0] - a[0]) + sq(b[1] - a[1])).sqrt()
}

fn catmull(p0: [f64; 2], p1: [f64; 2], p2: [f64; 2], p3: [f64; 2], t: f64) -> [f64; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let eval = |a: f64, b: f64, c: f64, d: f64| {
        0.5 * ((2.0 * b) + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
    };
    [eval(p0[0], p1[0], p2[0], p3[0]), eval(p0[1], p1[1], p2[1], p3[1])]
}

/// Ploughed track half-width at arc distance `d` past the start/finish line (`0..length`).
pub fn track_half_width(d: f64, length: f64) -> f64 {
    let yard = (1.0 - smoothstep(d, 52.0, 68.0)).max(smoothstep(d, length - 42.0, length - 26.0));
    let barn = smoothstep(d, 240.0, 256.0) * (1.0 - smoothstep(d, 344.0, 360.0));
    TRACK_HALF + yard * (YARD_TRACK_HALF - TRACK_HALF) + barn * 2.6
}

/// Dense closed loop samples matching `karting::Circuit::from_waypoints`, plus `(grid_s, length)`.
pub fn loop_samples(site: Site) -> (Vec<Sample>, f64, f64) {
    let n = WAYPOINTS.len();
    let mut raw = Vec::with_capacity(n * 18);
    for i in 0..n {
        let p0 = WAYPOINTS[(i + n - 1) % n];
        let p1 = WAYPOINTS[i];
        let p2 = WAYPOINTS[(i + 1) % n];
        let p3 = WAYPOINTS[(i + 2) % n];
        let seg = dist2(p1, p2);
        let steps = (seg / 2.2).ceil().max(6.0) as usize;
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            raw.push(site.world(catmull(p0, p1, p2, p3, t)));
        }
    }
    let m = raw.len();
    let mut along = Vec::with_capacity(m);
    let mut acc = 0.0;
    for i in 0..m {
        along.push(acc);
        acc += dist2(raw[i], raw[(i + 1) % m]);
    }
    let length = acc;

    let origin = site.world([0.0, 0.0]);
    let mut grid_s = 0.0;
    let mut best_d2 = f64::MAX;
    for i in 0..m {
        let d2 = sq(raw[i][0] - origin[0]) + sq(raw[i][1] - origin[1]);
        if d2 < best_d2 {
            best_d2 = d2;
            grid_s = along[i];
        }
    }

    let mut headings = Vec::with_capacity(m);
    for i in 0..m {
        let prev = raw[(i + m - 1) % m];
        let next = raw[(i + 1) % m];
        headings.push(atan2(next[0] - prev[0], next[1] - prev[1]));
    }
    let mut out = Vec::with_capacity(m);
    for i in 0..m {
        let prev = (i + m - 1) % m;
        let next = (i + 1) % m;
        let ds = dist2(raw[prev], raw[i]) + dist2(raw[i], raw[next]);
        let curv = wrap_pi(headings[next] - headings[prev]) / ds.max(1e-3);
        let (s, c) = sin_cos(headings[i]);
        let d = (along[i] - grid_s).rem_euclid(length);
        out.push(Sample {
            at: raw[i],
            along: along[i],
            side: [c, -s],
            heading: headings[i],
            curv,
            half_width: track_half_width(d, length),
        });
    }
    (out, grid_s, length)
}

/// Flat-across graded elevation (metres above sea level, before `roads::PAVING`) for every sample
/// of `samples`, lifted cleanly above any cross-track terrain ridge so the field's bumps stop at
/// the track's edge. Both `made.rs` and `Course::patch` share this exact profile.
pub fn bed_heights(samples: &[Sample], ground: &dyn Fn(f64, f64) -> f64) -> Vec<f64> {
    let m = samples.len();
    if m == 0 {
        return Vec::new();
    }
    let mut min_needed = vec![0.0_f64; m];
    for (i, sp) in samples.iter().enumerate() {
        let hw = sp.half_width + 0.35;
        let mut top = f64::NEG_INFINITY;
        for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
            let p = [sp.at[0] + sp.side[0] * hw * frac, sp.at[1] + sp.side[1] * hw * frac];
            top = top.max(ground(p[0], p[1]));
        }
        min_needed[i] = top + 0.04;
    }
    // Check mid-segment terrain ridges between consecutive samples so no 30 m terrain triangle pokes through.
    let mut lifted = min_needed.clone();
    for i in 0..m {
        let j = (i + 1) % m;
        let (a, b) = (samples[i], samples[j]);
        for t in [0.25_f64, 0.5, 0.75] {
            let mid_at = [a.at[0] + (b.at[0] - a.at[0]) * t, a.at[1] + (b.at[1] - a.at[1]) * t];
            let mid_side = [a.side[0] + (b.side[0] - a.side[0]) * t, a.side[1] + (b.side[1] - a.side[1]) * t];
            let hw = (a.half_width + (b.half_width - a.half_width) * t) + 0.35;
            let bed_y = lifted[i] * (1.0 - t) + lifted[j] * t;
            for frac in [-1.0_f64, -0.5, 0.0, 0.5, 1.0] {
                let p = [mid_at[0] + mid_side[0] * hw * frac, mid_at[1] + mid_side[1] * hw * frac];
                let gap = ground(p[0], p[1]) + 0.04 - bed_y;
                if gap > 0.0 {
                    let add = gap.min(0.45);
                    lifted[i] += add;
                    lifted[j] += add;
                }
            }
        }
    }
    // Gently smooth longitudinal grade, then re-enforce minimum clearance over the ground.
    let mut y = lifted.clone();
    for _ in 0..3 {
        let prev = y.clone();
        for i in 0..m {
            let a = prev[(i + m - 1) % m];
            let b = prev[i];
            let c = prev[(i + 1) % m];
            y[i] = (0.25 * a + 0.5 * b + 0.25 * c).max(lifted[i]);
        }
    }
    y
}

/// Helper for callers that hold a `&Ground` directly.
pub fn bed_heights_on(samples: &[Sample], ground: &Ground) -> Vec<f64> {
    bed_heights(samples, &|x, z| ground.height(x, z))
}

/// World endpoints `[from_road, to_yard]` and half-width of the cleared driveway into the derby yard.
pub fn driveway(site: Site) -> ([f64; 2], [f64; 2], f64) {
    let from = site.world([-28.0, -(site.road_dist - 0.5 * site.road_width + 0.6)]);
    let to = site.world([-22.0, -YARD_TRACK_HALF + 1.0]);
    (from, to, 4.6)
}
