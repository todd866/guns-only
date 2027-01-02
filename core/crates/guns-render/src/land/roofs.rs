//! The snow on the roofs nearest to the eye, which has a depth of its own: see roof_snow.wgsl.

use core::ops::Range;

use guns_core::V3;
use guns_world::towns::Build;

use super::grid::{COUNT, SQUARE};
use super::towns::Block;

/// Corners of one blanket: eleven cells along and twelve across, as roof_snow.wgsl has them.
pub const CORNERS: u32 = 11 * 12 * 6;
/// The most that are drawn at once.
pub const ROOM: usize = 160;

/// One roof with snow on it, and how much of its depth is left at this distance.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Blanket {
    row: Block,
    left: f32,
}

/// Whether this sort of building holds a 3D snow blanket on its roof (pitched roofs and low/mid flat commercial roofs).
pub(super) fn holds(build: u8, height_half_m: u8) -> bool {
    (64..192).contains(&build)
        || [Build::House, Build::Shed, Build::Barn, Build::Trailer].iter().any(|b| *b as u8 == build)
        || ((build == Build::Block as u8 || build == super::towns::SHOP_BOARDED) && height_half_m <= 32)
}

/// All of a map's, square by square.
pub(super) struct Roofs {
    rows: Vec<Block>,
    of_square: Vec<Range<usize>>,
}

impl Roofs {
    /// The rows come in the order of their squares.
    pub fn new(rows: Vec<Block>) -> Roofs {
        let of_square = (0..COUNT).map(|k| rows.partition_point(|r| r.square() < k)..rows.partition_point(|r| r.square() <= k)).collect();
        Roofs { rows, of_square }
    }

    /// Those within `range` metres, `most` of them at most. The snow settles away towards the last of them, so none comes or goes
    /// at a stroke.
    pub fn nearest(&self, middles: &[V3], eye: V3, [range, most]: [f64; 2], out: &mut Vec<Blanket>) {
        out.clear();
        let mut near: Vec<(f64, &Block)> = Vec::new();
        for (rows, middle) in self.of_square.iter().zip(middles).filter(|(r, _)| !r.is_empty()) {
            let from = eye - *middle;
            if from.x.abs().max(from.z.abs()) > 0.5 * SQUARE + range {
                continue;
            }
            near.extend(self.rows[rows.clone()].iter().map(|r| {
                let [east, _, north] = r.place();
                ((east - from.x).hypot(north - from.z), r)
            }).filter(|(away, _)| *away < range));
        }
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let most = (most as usize).min(ROOM);
        let last = near.get(most).map_or(range, |n| n.0);
        out.extend(near.iter().take(most).map(|(away, row)| Blanket { row: **row, left: 1.0 - guns_core::math::smoothstep(*away, 0.72 * last, last) as f32 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_roofs_are_deep_in_snow_and_none_appears_at_a_stroke() {
        let mut middles = vec![V3::ZERO; COUNT];
        middles.iter_mut().enumerate().for_each(|(k, m)| m.x = k as f64 * SQUARE);
        let rows = (0..40).map(|k| Block::house(k as f64 * 9.0 - 100.0, 1)).chain([Block::house(0.0, 5)]).collect();
        let (roofs, mut out) = (Roofs::new(rows), Vec::new());
        let mut before: Vec<(i32, f32)> = Vec::new();
        for step in 0..400 {
            let eye = V3 { x: SQUARE - 60.0 + 0.25 * f64::from(step), y: 3.0, z: 4.0 };
            roofs.nearest(&middles, eye, [90.0, 9.0], &mut out);
            assert!((1..=9).contains(&out.len()) && out[0].left > 0.99);
            assert!(out.windows(2).all(|w| w[0].left >= w[1].left));
            let now: Vec<(i32, f32)> = out.iter().map(|b| (b.row.place()[0] as i32, b.left)).collect();
            // Whatever has come or gone since the last picture had next to no depth.
            for (a, b) in [(&before, &now), (&now, &before)] {
                assert!(step == 0 || a.iter().all(|(id, left)| *left < 0.05 || b.iter().any(|(other, _)| other == id)), "{step}");
            }
            before = now;
        }
    }
}
