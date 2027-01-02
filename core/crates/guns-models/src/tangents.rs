//! Works out which way the texture runs across the surface, so that a normal map can be applied.
//! The model files leave this out.

use super::{Corner, Look};
use guns_core::V3;

/// The packed shading data for every corner. Where two halves of a surface share a corner but wear
/// the texture in opposite senses, the corner is split.
pub(super) fn looks(corners: &mut Vec<Corner>, indices: &mut [u32]) -> Vec<Look> {
    let before = corners.len();
    // For each corner, the direction of increasing u, summed separately for the two senses.
    let mut along = vec![[V3::ZERO; 2]; before];
    let mut sense = Vec::with_capacity(indices.len() / 3);
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| corners[i as usize]);
        let (e1, e2) = (b.pos - a.pos, c.pos - a.pos);
        let [du1, dv1] = [b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]].map(f64::from);
        let [du2, dv2] = [c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]].map(f64::from);
        let turned = du1 * dv2 - du2 * dv1 > 0.0;
        sense.push(turned);
        let direction = (e1 * dv2 - e2 * dv1) * if turned { 1.0 } else { -1.0 };
        // Weighting by the angle at the corner makes the answer independent of how a flat face
        // happens to be cut into triangles.
        for (i, p, q) in [(t[0], b, c), (t[1], c, a), (t[2], a, b)] {
            let at = corners[i as usize].pos;
            along[i as usize][turned as usize] += direction.unit() * (p.pos - at).angle_to(q.pos - at);
        }
    }
    let mut twin = vec![u32::MAX; before];
    for (t, &turned) in indices.as_chunks_mut::<3>().0.iter_mut().zip(&sense) {
        for i in t {
            let k = *i as usize;
            let both = along[k][0].length_sq() > 0.0 && along[k][1].length_sq() > 0.0;
            if both && turned {
                if twin[k] == u32::MAX {
                    twin[k] = corners.len() as u32;
                    corners.push(corners[k]);
                    along.push([V3::ZERO, along[k][1]]);
                }
                *i = twin[k];
            }
        }
    }
    corners.iter().enumerate().map(|(i, c)| look(c, along[i], twin.get(i).is_some_and(|&t| t != u32::MAX))).collect()
}

fn look(c: &Corner, along: [V3; 2], split: bool) -> Look {
    let turned = !split && along[1].length_sq() > 0.0;
    let spare = if c.normal.y.abs() < 0.9 { V3::UP } else { V3::RIGHT };
    let tangent = along[turned as usize].reject(c.normal).unit_or(spare.reject(c.normal).unit());
    // Green in the normal map points up the picture, which is against v. In these left-handed axes
    // with u to the right, that is normal x tangent when the texture is not mirrored on the surface.
    let side = if turned { -1.0 } else { 1.0 };
    let n = |x: f64| (x * 32767.0).round() as i16;
    let t = |x: f64| (x * 127.0).round() as i8;
    let u = |x: f32| (x.clamp(0.0, 1.0) * 65535.0).round() as u16;
    Look {
        normal: [n(c.normal.x), n(c.normal.y), n(c.normal.z), n(side)],
        tangent: [t(tangent.x), t(tangent.y), t(tangent.z), 0],
        uv: [u(c.uv[0]), u(c.uv[1])],
        seen: c.seen,
        second: c.second,
    }
}
