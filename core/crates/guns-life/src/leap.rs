//! Ramp height profile shared by the tyre contact patches and the drawn meshes.
//!
//! Symmetric from either end (`along`) and across its width (`across`), with a rounded
//! foot, straight ~7 degree rise to 1.6 m, level 10 m top, and gently sloped flanks so
//! no wheel can catch an edge.
use guns_core::math::smoothstep;

/// Peak height of the level top above the ground, metres.
pub const PEAK: f64 = 1.60;
/// Straight ramp grade (~7.0 degrees: tan 7 deg = 0.12278).
pub const SLOPE: f64 = 0.1228;
/// Half length of the level top, metres (10 m total level top).
pub const TOP_HALF_LENGTH: f64 = 5.0;
/// Horizontal run of the rounded crest lip at each end of the level top, metres.
pub const LIP_RUN: f64 = 2.6;
/// Horizontal run of the rounded concave foot at each end of the ramp, metres.
pub const FOOT_RUN: f64 = 6.4;
/// Where the rounded lip meets the straight slope, metres from centre.
pub const LIP_END: f64 = TOP_HALF_LENGTH + LIP_RUN;
/// Vertical drop across the rounded lip, metres.
const LIP_DROP: f64 = 0.5 * SLOPE * LIP_RUN;
/// Vertical rise across the rounded foot, metres.
const FOOT_RISE: f64 = 0.5 * SLOPE * FOOT_RUN;
/// Horizontal run of the straight 7-degree slope on each side, metres.
pub const STRAIGHT_RUN: f64 = (PEAK - LIP_DROP - FOOT_RISE) / SLOPE;
/// Where the straight slope meets the rounded foot, metres from centre.
pub const FOOT_START: f64 = LIP_END + STRAIGHT_RUN;
/// Total half length of the ramp from centre to ground, metres.
pub const HALF_LENGTH: f64 = FOOT_START + FOOT_RUN;

/// Half width of the flat driving top, metres (9 m wide on top).
pub const TOP_HALF_WIDTH: f64 = 4.5;
/// Total half width including the gently sloped side flanks, metres.
pub const HALF_WIDTH: f64 = 8.5;

/// Height of the ramp surface above its base plane at metres `along` and `across` from centre.
pub fn height(along: f64, across: f64) -> f64 {
    let s = along.abs();
    let w = across.abs();
    if s >= HALF_LENGTH || w >= HALF_WIDTH {
        return 0.0;
    }
    let profile = if s <= TOP_HALF_LENGTH {
        PEAK
    } else if s < LIP_END {
        let u = s - TOP_HALF_LENGTH;
        PEAK - 0.5 * SLOPE * u * u / LIP_RUN
    } else if s < FOOT_START {
        PEAK - LIP_DROP - SLOPE * (s - LIP_END)
    } else {
        let v = HALF_LENGTH - s;
        0.5 * SLOPE * v * v / FOOT_RUN
    };
    let flank = 1.0 - smoothstep(w, TOP_HALF_WIDTH, HALF_WIDTH);
    profile * flank
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_profile_is_symmetric_and_smooth_to_the_ground() {
        assert!((height(0.0, 0.0) - PEAK).abs() < 1e-12);
        assert_eq!(height(HALF_LENGTH, 0.0), 0.0);
        assert_eq!(height(0.0, HALF_WIDTH), 0.0);
        // Symmetric along and across.
        for i in 0..=25 {
            let s = i as f64;
            for j in 0..=10 {
                let w = j as f64;
                assert!((height(s, w) - height(-s, w)).abs() < 1e-12);
                assert!((height(s, w) - height(s, -w)).abs() < 1e-12);
            }
        }
        // Continuous height and slope across every join along the centreline.
        let eps = 1e-5;
        for &join in &[TOP_HALF_LENGTH, LIP_END, FOOT_START, HALF_LENGTH] {
            let left = (height(join, 0.0) - height(join - eps, 0.0)) / eps;
            let right = (height(join + eps, 0.0) - height(join, 0.0)) / eps;
            assert!((left - right).abs() < 1e-3, "slope kink at {join}: {left} vs {right}");
        }
        // Straight section matches SLOPE.
        let mid = 0.5 * (LIP_END + FOOT_START);
        let grade = (height(mid - 0.5, 0.0) - height(mid + 0.5, 0.0)) / 1.0;
        assert!((grade - SLOPE).abs() < 1e-9, "straight grade {grade}");
        // Top is flat across 9 m and level along 10 m.
        assert!((height(TOP_HALF_LENGTH, TOP_HALF_WIDTH) - PEAK).abs() < 1e-12);
        assert!((height(0.0, TOP_HALF_WIDTH) - PEAK).abs() < 1e-12);
    }
}
