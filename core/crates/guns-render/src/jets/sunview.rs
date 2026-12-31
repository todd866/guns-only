//! The jet as the sun sees it: the arithmetic of fitting a shadow map.
//!
//! The view is fixed to the jet, not to the world. While the jet flies straight the map does not
//! change at all, and while it rolls the map turns with it, so shadow edges never crawl.

use crate::affine::Affine;
use guns_core::{V3, v3};

/// From body axes to a square seen from the sun: x and y run -1..1 across it, and z runs from 0
/// nearest the sun to 1 furthest away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunView {
    pub square: Affine,
    /// Metres across half the square, each way.
    pub half: (f64, f64),
    /// Metres from the body origin towards the sun to the front of the bounding volume.
    pub sunward: f64,
}

/// Room for moving surfaces and for softening the edge of the shadow, metres.
const MARGIN: f64 = 0.35;

/// Fit a view around the points `inside`. Things as far as `reach` metres outside, along the light
/// only, still cast shadows into it.
pub fn fit(sun: V3, inside: &[V3], reach: f64) -> SunView {
    let down = -sun;
    // The nose always points the same way across the map. Only a sun dead ahead or behind has no
    // such direction, and it takes the wings instead.
    let up = V3::FORWARD.reject(down);
    let up = if up.length_sq() < 1e-6 { V3::RIGHT.reject(down) } else { up }.unit();
    let across = up.cross(down);
    let span = |axis: V3| {
        let (lo, hi) = inside.iter().map(|p| p.dot(axis)).fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
        ((lo + hi) * 0.5, (hi - lo) * 0.5 + MARGIN)
    };
    let ((cx, hx), (cy, hy), (cz, hz)) = (span(across), span(up), span(down));
    let hz = hz + reach;
    // Rows of the mapping, turned into the columns an Affine is made of.
    let (rx, ry, rz) = (across / hx, up / hy, down * (0.5 / hz));
    SunView {
        square: Affine {
            x: v3(rx.x, ry.x, rz.x),
            y: v3(rx.y, ry.y, rz.y),
            z: v3(rx.z, ry.z, rz.z),
            origin: v3(-cx / hx, -cy / hy, 0.5 - cz * 0.5 / hz),
        },
        half: (hx, hy),
        sunward: hz - cz,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::math;

    fn jet() -> Vec<V3> {
        vec![v3(0.0, 0.0, 10.0), v3(0.0, 0.0, -8.5), v3(6.8, 0.0, -2.0), v3(-6.8, 0.0, -2.0), v3(1.5, 3.0, -5.0), v3(-1.5, 3.0, -5.0), v3(0.0, -1.0, 0.0)]
    }

    #[test]
    fn everything_fits_with_the_sunny_side_nearest() {
        for (heading, height) in [(0.0, 1.5), (1.0, 0.2), (3.0, -0.4), (0.0, 0.0), (math::PI, 0.0)] {
            let sun = V3::from_heading(heading, height);
            let view = fit(sun, &jet(), 0.0);
            for p in jet() {
                let q = view.square.point(p);
                assert!(q.x.abs() < 1.0 && q.y.abs() < 1.0 && q.z > 0.0 && q.z < 1.0, "{q:?}");
                assert!(view.square.point(p + sun).z < q.z);
            }
        }
    }

    #[test]
    fn the_view_turns_smoothly_with_the_jet() {
        let mut before = None;
        for i in 0..720 {
            let bank = i as f64 * math::PI / 360.0;
            let sun = guns_core::Quat::from_heading_pitch_bank(0.7, 0.0, bank).unrotate(V3::from_heading(1.9, 0.2));
            let view = fit(sun, &jet(), 0.0);
            let tip = view.square.point(v3(6.8, 0.0, -2.0));
            let tip = v3(tip.x * view.half.0, tip.y * view.half.1, 0.0);
            if let Some(b) = before {
                // Half a degree moves a wingtip about six centimetres.
                assert!((tip - b as V3).length() < 0.12, "jumped at {i}");
            }
            before = Some(tip);
        }
    }
}
