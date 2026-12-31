//! Cut-and-fill geometry shared by the road mesh and the suspension.
use crate::roads::Lie;
include!("bevel.rs");

/// Inner and outer vertices measured outwards from the road centre.
/// A missing outer vertex pinches this end of the bank to a point.
pub fn section(row: &Lie, half: f64, right: bool) -> [[f64; 2]; 2] {
    let inner = [half, row.high[usize::from(right)]];
    [inner, row.fill[usize::from(!right)].unwrap_or(inner)]
}

/// Height, cross slope (positive to the right), and climb per metre.
/// The diagonal connects near right to far left, just like the renderer.
/// Reverse the stations on the left so both banks use the same equations.
pub fn bank(rows: [&Lie; 2], half: f64, length: f64, fraction: f64, offset: f64) -> Option<[f64; 3]> {
    let right = offset > 0.;
    let (a, b, t, sign) = if right { (rows[0], rows[1], fraction, 1.) } else { (rows[1], rows[0], 1. - fraction, -1.) };
    let [[_, ya], [ra, za]] = section(a, half, right);
    let [[_, yb], [rb, zb]] = section(b, half, right);
    let (wa, wb, x) = (ra - half, rb - half, offset.abs() - half);
    let diagonal = wa * (1. - t);
    let width = diagonal + wb * t;
    if x < 0. || x >= width || length <= 0. {
        return None;
    }
    let (height, cross, rise) = if x < diagonal {
        let cross = (za - ya) / wa;
        (ya + (yb - ya) * t + x * cross, cross, yb - ya)
    } else {
        let cross = (zb - yb) / wb;
        (za + (zb - za) * t + (x - width) * cross, cross, zb - za - (wb - wa) * cross)
    };
    Some([height, sign * cross, sign * rise / length])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_faces_match_the_vertices_and_push_downhill() {
        let row = |height, width, drop| Lie { high: [height; 2], cut: 1., fill: [Some([5. + width, height - drop]); 2] };
        let (a, b) = (row(4., 2., 1.), row(5., 4., 3.));
        // Centroids of the two rendered triangles. Reverse the road for the other bank.
        for (t, x, y, slope, rise) in [(1. / 3., 2. / 3., 4., -0.5, 0.1), (2. / 3., 2., 10. / 3., -0.75, 0.05)] {
            for (rows, u, hand) in [([&a, &b], t, 1.), ([&b, &a], 1. - t, -1.)] {
                let sample = |s, r| bank(rows, 5., 10., s, r).unwrap();
                let r = hand * (5. + x);
                let [h, dx, dz] = sample(u, r);
                assert!((h - y).abs() < 1e-9 && (dx - hand * slope).abs() < 1e-9 && (dz - hand * rise).abs() < 1e-9);
                assert!((sample(u, r + 0.001)[0] - h - 0.001 * dx).abs() < 1e-9);
                assert!((sample(u + 0.0001, r)[0] - h - 0.001 * dz).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn taper_has_no_singular_tip_or_gap_at_the_diagonal() {
        let full = Lie { high: [2.; 2], cut: 1., fill: [Some([7., 0.]); 2] };
        let tip = Lie { fill: [None; 2], ..full };
        for rows in [[&full, &tip], [&tip, &full]] {
            assert_eq!(bank(rows, 5., 10., 0.5, 5.5), Some([1.5, -1., 0.]));
            assert_eq!(bank(rows, 5., 10., 0.5, 6.), None);
        }
        assert!(bank([&tip, &tip], 5., 10., 0.5, 5.).is_none());
    }
}
