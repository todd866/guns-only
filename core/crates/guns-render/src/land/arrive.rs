//! Bringing the land in, either at once or a little at a time.
//!
//! Working the land out takes seconds and needs no graphics card, so [`Prepared`] can be made
//! somewhere that no picture is waiting for. It comes to about 300 MB. An [`Arrival`] takes it whole,
//! or in small pieces over many pictures, and [`super::Land::settle`] then shows it.

use super::hill_shadow::{self, HillShade};
use super::bake::{self, Baked, FAR, OUTLOOK, PATTERN};
use super::plants::Soil;
use super::{LandError, picture, write};
use crate::gpu::Gpu;
use guns_core::V3;
use guns_world::{FAR_NODES, Ground, NEAR_NODES, Pack};
use half::f16;
use std::sync::Arc;

/// All that can be known about the land without a graphics card.
pub struct Prepared {
    ground: Ground,
    baked: Baked,
    strokes: bake::Copies<[u8; 2]>,
    tops: bake::Copies<[u8; 4]>,
    shade: HillShade,
}

/// Arrays that the game reads as well as the graphics card, or instead of it.
#[derive(Clone, Copy, PartialEq)]
enum Kept {
    NearHeights,
    FarHeights,
    Land,
    Cover,
    FarWater,
    Outlook,
    Highest,
    NearShade,
    FarShade,
}

/// One array of the prepared land.
#[derive(Clone, Copy)]
struct Part {
    /// Which picture it belongs to, and which of its sizes it is.
    picture: Option<(usize, u32)>,
    kept: Option<Kept>,
    side: usize,
    texel: usize,
}

/// Label, format, side and number of sizes. The order is that of the bindings in land.wgsl.
const PICTURES: [(&str, wgpu::TextureFormat, usize, usize, usize); 7] = [
    ("near heights", wgpu::TextureFormat::R16Uint, NEAR_NODES, 5, 2),
    ("far heights", wgpu::TextureFormat::R16Uint, FAR_NODES, 5, 2),
    ("near land", wgpu::TextureFormat::Rgba8Unorm, NEAR_NODES, NEAR_NODES.ilog2() as usize + 1, 4),
    ("near cover", wgpu::TextureFormat::Rgba8Unorm, NEAR_NODES, NEAR_NODES.ilog2() as usize + 1, 4),
    ("far land", wgpu::TextureFormat::Rgba8Unorm, FAR, FAR.ilog2() as usize + 1, 4),
    ("strokes", wgpu::TextureFormat::Rg8Unorm, PATTERN, PATTERN.ilog2() as usize + 1, 2),
    ("tops", wgpu::TextureFormat::Rgba8Unorm, PATTERN, PATTERN.ilog2() as usize + 1, 4),
];

/// Every part, in the order of [`Prepared::parts`].
fn parts() -> Vec<Part> {
    let mut out = Vec::new();
    for (k, (_, _, side, sizes, texel)) in PICTURES.into_iter().enumerate() {
        for level in 0..sizes {
            let kept = [Some(Kept::NearHeights), Some(Kept::FarHeights), Some(Kept::Land), Some(Kept::Cover), None, None, None][k];
            out.push(Part { picture: Some((k, level as u32)), kept: kept.filter(|_| level == 0), side: side >> level, texel });
        }
    }
    let alone = |kept, side, texel| Part { picture: None, kept: Some(kept), side, texel };
    out.extend([
        alone(Kept::FarWater, FAR / 2, 4),
        alone(Kept::Outlook, OUTLOOK, 8),
        alone(Kept::Highest, Ground::BLOCKS, 2),
        alone(Kept::NearShade, hill_shadow::NEAR, 8),
        alone(Kept::FarShade, FAR_NODES, 8),
    ]);
    out
}

impl Prepared {
    /// Takes seconds. `world` is the file world/world.gwp, and `sun` where the sun will be.
    pub fn new(world: &[u8], sun: V3) -> Result<Prepared, LandError> {
        let pack = Pack::open(world)?;
        let ground = Ground::read(&pack)?;
        let baked = Baked::new(&pack, &ground)?;
        let (strokes, tops) = bake::patterns();
        let shade = HillShade::cast([&ground.near, &ground.far], sun, &baked.outlook, &baked.far_water);
        Ok(Prepared { ground, baked, strokes, tops, shade })
    }

    /// Everything as plain bytes, for [`Arrival::give`].
    pub fn parts(&self) -> Vec<&[u8]> {
        fn sizes<T: bytemuck::Pod>(c: &bake::Copies<T>) -> impl Iterator<Item = &[u8]> {
            c.iter().map(|(_, texels)| bytemuck::cast_slice(texels))
        }
        let b = &self.baked;
        let alone: [&[u8]; 5] = [
            bytemuck::cast_slice(&b.far_water),
            bytemuck::cast_slice(&b.outlook),
            bytemuck::cast_slice(self.ground.highest()),
            bytemuck::cast_slice(&self.shade.near),
            bytemuck::cast_slice(&self.shade.far),
        ];
        sizes(&b.near_heights)
            .chain(sizes(&b.far_heights))
            .chain(sizes(&b.near))
            .chain(sizes(&b.cover))
            .chain(sizes(&b.far))
            .chain(sizes(&self.strokes))
            .chain(sizes(&self.tops))
            .chain(alone)
            .collect()
    }
}

/// The same as [`Prepared`], for somewhere short of memory: each part is given away with its number as soon as it
/// is done, in no order, and is not kept. It never has more than about half of them at once.
pub fn hand_over(world: &[u8], sun: V3, mut give: impl FnMut(usize, &[u8])) -> Result<(), LandError> {
    // The number of a picture's largest size.
    let first = |picture: usize| PICTURES[..picture].iter().map(|p| p.3).sum::<usize>();
    fn all<T: bytemuck::Pod>(give: &mut impl FnMut(usize, &[u8]), from: usize, copies: bake::Copies<T>) {
        for (i, (_, texels)) in copies.into_iter().enumerate() {
            give(from + i, bytemuck::cast_slice(&texels));
        }
    }
    let give = &mut give;
    let pack = Pack::open(world)?;
    // The largest first, while there is nothing else.
    all(give, first(3), bake::cover_land(&pack)?);
    let ground = Ground::read(&pack)?;
    all(give, first(2), bake::near_land(&pack, &ground)?);
    give(first(0), bytemuck::cast_slice(&ground.near));
    let coarser = bake::coarser_near_heights(&pack)?;
    let outlook = bake::outlook(&coarser[1].1);
    all(give, first(0) + 1, coarser);
    all(give, first(1), bake::far_heights(&ground));
    let (far, far_water) = bake::far_land(&pack, &ground)?;
    all(give, first(4), far);
    let (strokes, tops) = bake::patterns();
    all(give, first(5), strokes);
    all(give, first(6), tops);
    let shade = HillShade::cast([&ground.near, &ground.far], sun, &outlook, &far_water);
    let alone: [&[u8]; 5] = [
        bytemuck::cast_slice(&far_water),
        bytemuck::cast_slice(&outlook),
        bytemuck::cast_slice(ground.highest()),
        bytemuck::cast_slice(&shade.near),
        bytemuck::cast_slice(&shade.far),
    ];
    alone.into_iter().enumerate().for_each(|(i, bytes)| give(first(PICTURES.len()) + i, bytes));
    Ok(())
}

/// Land on its way in.
pub struct Arrival {
    parts: Vec<Part>,
    pictures: [wgpu::Texture; 7],
    near: Vec<u16>,
    far: Vec<u16>,
    highest: Vec<u16>,
    soil: Soil,
    outlook: Vec<[f32; 2]>,
    far_water: Vec<f32>,
    shade: HillShade,
}

/// What [`super::Land`] keeps of it.
pub(super) struct Arrived {
    pub pictures: [wgpu::Texture; 7],
    pub ground: Arc<Ground>,
    pub soil: Soil,
    pub outlook: Vec<[f32; 2]>,
    pub far_water: Vec<f32>,
    pub shade: HillShade,
}

impl Arrival {
    /// Room for everything, with nothing in it yet. `sun` is the one it was prepared for.
    pub fn new(gpu: &Gpu, sun: V3) -> Arrival {
        let square = |n: usize| n * n;
        Arrival {
            parts: parts(),
            pictures: PICTURES.map(|(label, format, side, sizes, _)| picture(gpu, label, format, side, sizes)),
            near: vec![0; square(NEAR_NODES)],
            far: vec![0; square(FAR_NODES)],
            highest: vec![0; square(Ground::BLOCKS)],
            soil: Soil { land: vec![[0; 4]; square(NEAR_NODES)], cover: vec![[0; 4]; square(NEAR_NODES)] },
            outlook: vec![[0.0; 2]; square(OUTLOOK)],
            far_water: vec![0.0; square(FAR / 2)],
            shade: HillShade { sun, near: vec![[f16::ZERO; 4]; square(hill_shadow::NEAR)], far: vec![[f16::ZERO; 4]; square(FAR_NODES)] },
        }
    }

    /// All of it at once, without keeping two copies of anything.
    pub fn whole(gpu: &Gpu, prepared: Prepared) -> Arrival {
        let pictures = PICTURES.map(|(label, format, side, sizes, _)| picture(gpu, label, format, side, sizes));
        for (part, bytes) in parts().iter().zip(prepared.parts()) {
            if let Some((k, level)) = part.picture {
                write(gpu, &pictures[k], level, part.side, 0, bytes);
            }
        }
        let Prepared { ground, mut baked, shade, .. } = prepared;
        let (near, far, highest) = ground.into_parts();
        // The planting reads only the full-size maps; the copies go.
        let soil = Soil { land: baked.near.swap_remove(0).1, cover: baked.cover.swap_remove(0).1 };
        Arrival { parts: Vec::new(), pictures, near, far, highest, soil, outlook: baked.outlook, far_water: baked.far_water, shade }
    }

    /// How many parts there are.
    pub fn count(&self) -> usize {
        self.parts.len()
    }

    /// Bytes in one row of a part. Pieces must hold whole rows. `None` past the last part.
    pub fn row_bytes(&self, part: usize) -> Option<usize> {
        self.parts.get(part).map(|p| p.side * p.texel)
    }

    /// Some rows of one part, counted from its first.
    pub fn give(&mut self, gpu: &Gpu, part: usize, first_row: usize, rows: &[u8]) {
        let p = self.parts[part];
        if let Some((k, level)) = p.picture {
            write(gpu, &self.pictures[k], level, p.side, first_row, rows);
        }
        let keep: &mut [u8] = match p.kept {
            None => return,
            Some(Kept::NearHeights) => bytemuck::cast_slice_mut(&mut self.near),
            Some(Kept::FarHeights) => bytemuck::cast_slice_mut(&mut self.far),
            Some(Kept::Land) => bytemuck::cast_slice_mut(&mut self.soil.land),
            Some(Kept::Cover) => bytemuck::cast_slice_mut(&mut self.soil.cover),
            Some(Kept::FarWater) => bytemuck::cast_slice_mut(&mut self.far_water),
            Some(Kept::Outlook) => bytemuck::cast_slice_mut(&mut self.outlook),
            Some(Kept::Highest) => bytemuck::cast_slice_mut(&mut self.highest),
            Some(Kept::NearShade) => bytemuck::cast_slice_mut(&mut self.shade.near),
            Some(Kept::FarShade) => bytemuck::cast_slice_mut(&mut self.shade.far),
        };
        let at = first_row * p.side * p.texel;
        keep[at..at + rows.len()].copy_from_slice(rows);
    }

    pub(super) fn arrived(self) -> Arrived {
        let ground = Arc::new(Ground::from_parts(self.near, self.far, self.highest));
        Arrived { pictures: self.pictures, ground, soil: self.soil, outlook: self.outlook, far_water: self.far_water, shade: self.shade }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list of parts and the arrays themselves are written down in two places. If they part company,
    /// a browser draws nonsense and nothing else notices.
    #[test]
    fn every_part_is_as_large_as_the_list_says() {
        let world = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        let prepared = Prepared::new(&world, V3::UP).unwrap();
        let (listed, held) = (parts(), prepared.parts());
        assert_eq!(listed.len(), held.len());
        for (i, (p, bytes)) in listed.iter().zip(held).enumerate() {
            assert_eq!(bytes.len(), p.side * p.side * p.texel, "part {i}");
        }
    }

    #[test]
    fn handed_over_a_part_at_a_time_it_is_the_same_land() {
        let world = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        let sun = V3::from_heading(4.0, 0.2);
        let prepared = Prepared::new(&world, sun).unwrap();
        let held = prepared.parts();
        let mut seen = vec![false; held.len()];
        hand_over(&world, sun, |i, bytes| {
            assert!(held[i] == bytes, "part {i}");
            assert!(!std::mem::replace(&mut seen[i], true), "part {i} came twice");
        })
        .unwrap();
        assert!(seen.iter().all(|s| *s));
    }
}
