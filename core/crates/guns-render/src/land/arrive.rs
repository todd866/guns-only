//! Bringing the land in, either at once or a little at a time.
//!
//! Working the land out takes seconds and needs no graphics card, so [`Prepared`] can be made
//! somewhere that no picture is waiting for. It comes to about 300 MB. An [`Arrival`] takes it whole,
//! or in small pieces over many pictures, and [`super::Land::settle`] then shows it.

use super::hill_shadow::{self, HillShade};
use super::bake::{self, Baked, FAR, OUTLOOK, PATTERN, Sizes};
use super::laid::{COLUMNS, Laid, Laying};
use super::plants::{self, Soil};
use super::{LandError, picture, write};
use crate::gpu::Gpu;
use guns_core::V3;
use guns_world::roads::Roads;
use guns_world::towns::Towns;
use guns_world::{FAR_NODES, Ground, Map, NEAR_NODES, Pack};
use half::f16;
use std::sync::Arc;

/// All that can be known about the land without a graphics card.
pub struct Prepared {
    sizes: Sizes,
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
    Kinds,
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

const COUNT: usize = 8;

/// Label, format, side, number of sizes and bytes to a texel. The order is that of the bindings in land.wgsl,
/// but for the last, which is in north.wgsl.
fn pictures(sizes: Sizes) -> [(&'static str, wgpu::TextureFormat, usize, usize, usize); COUNT] {
    let Sizes { land, kinds } = sizes;
    [
        ("near heights", wgpu::TextureFormat::R16Uint, NEAR_NODES, 5, 2),
        ("far heights", wgpu::TextureFormat::R16Uint, FAR_NODES, 5, 2),
        ("near land", wgpu::TextureFormat::Rgba8Unorm, land, land.ilog2() as usize + 1, 4),
        ("near cover", wgpu::TextureFormat::Rgba8Unorm, land, land.ilog2() as usize + 1, 4),
        ("far land", wgpu::TextureFormat::Rgba8Unorm, FAR, FAR.ilog2() as usize + 1, 4),
        ("strokes", wgpu::TextureFormat::Rg8Unorm, PATTERN, PATTERN.ilog2() as usize + 1, 2),
        ("tops", wgpu::TextureFormat::Rgba8Unorm, PATTERN, PATTERN.ilog2() as usize + 1, 4),
        ("kinds of ground", wgpu::TextureFormat::Rgba8Unorm, kinds, kinds.ilog2() as usize + 1, 4),
    ]
}

/// Every part, in the order of [`Prepared::parts`].
fn parts(sizes: Sizes) -> Vec<Part> {
    let mut out = Vec::new();
    for (k, (_, _, side, sizes, texel)) in pictures(sizes).into_iter().enumerate() {
        for level in 0..sizes {
            let kept = [Some(Kept::NearHeights), Some(Kept::FarHeights), Some(Kept::Land), Some(Kept::Cover), None, None, None, Some(Kept::Kinds)][k];
            // The planting makes do with half the detail, which is one of the smaller copies, but for where there is water.
            let half = side >> level == plants::SIDE;
            let keeps = match kept {
                Some(Kept::Land) => half,
                Some(Kept::Cover) => half || level == 0,
                _ => level == 0,
            };
            out.push(Part { picture: Some((k, level as u32)), kept: kept.filter(|_| keeps), side: side >> level, texel });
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
        let shade = HillShade::cast([&ground.near, &ground.far], pack.map().height_step, sun, &baked.outlook, &baked.far_water);
        Ok(Prepared { sizes: Sizes::of(pack.map(), pack.is_draft()), ground, baked, strokes, tops, shade })
    }

    /// Put the map's roads and towns on it: the files `Map::roads` and `Map::towns`.
    pub fn lay(&self, [roads, towns]: [&[u8]; 2]) -> Result<Laid, LandError> {
        let half = self.baked.near.iter().position(|(side, _)| *side == plants::SIDE).unwrap_or(0);
        let channel = plants::tint_channel(self.ground.map());
        let soil = Soil {
            green: self.baked.near[half].1.iter().map(|t| t[channel]).collect(),
            wet: plants::wet(&self.baked.cover[0].1).collect(),
            cover: self.baked.cover[half].1.clone(),
            kinds: self.baked.kinds[0].1.clone(),
        };
        Ok(Laid::new_with_soil(&self.ground, Some(&soil), &Roads::read(roads)?, &Towns::read(towns)?))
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
            .chain(sizes(&b.kinds))
            .chain(alone)
            .collect()
    }
}

/// The same as [`Prepared`], for somewhere short of memory: each part is given away with its number as soon as it
/// is done, in no order, and is not kept. It never has more than about half of them at once. `built` is the
/// map's roads and towns; what [`Prepared::lay`] would make of them comes too, its columns numbered after all the parts.
pub fn hand_over(world: &[u8], built: Option<[&[u8]; 2]>, sun: V3, mut give: impl FnMut(usize, &[u8])) -> Result<(), LandError> {
    fn all<T: bytemuck::Pod>(give: &mut impl FnMut(usize, &[u8]), from: usize, copies: bake::Copies<T>) {
        for (i, (_, texels)) in copies.into_iter().enumerate() {
            give(from + i, bytemuck::cast_slice(&texels));
        }
    }
    let give = &mut give;
    let pack = Pack::open(world)?;
    let pictures = pictures(Sizes::of(pack.map(), pack.is_draft()));
    // The number of a picture's largest size.
    let first = |picture: usize| pictures[..picture].iter().map(|p| p.3).sum::<usize>();
    // The largest first, while there is nothing else.
    let [cover, kinds] = bake::cover_land(&pack)?;
    let soil_cover = built.map(|_| {
        let half = cover.iter().position(|(side, _)| *side == plants::SIDE).unwrap_or(0);
        (plants::wet(&cover[0].1).collect::<Vec<_>>(), cover[half].1.clone(), kinds[0].1.clone())
    });
    all(give, first(3), cover);
    all(give, first(7), kinds);
    let ground = Ground::read(&pack)?;
    let coarser = bake::coarser_near_heights(&pack)?;
    let near = bake::near_land(&pack, &ground, &coarser[0].1)?;
    let soil = soil_cover.map(|(wet, cover, kinds)| {
        let half = near.iter().position(|(side, _)| *side == plants::SIDE).unwrap_or(0);
        let channel = plants::tint_channel(pack.map());
        Soil { green: near[half].1.iter().map(|t| t[channel]).collect(), wet, cover, kinds }
    });
    all(give, first(2), near);
    give(first(0), bytemuck::cast_slice(&ground.near));
    let outlook = bake::outlook(&coarser[1].1, pack.map());
    all(give, first(0) + 1, coarser);
    all(give, first(1), bake::far_heights(&ground));
    let (far, far_water) = bake::far_land(&pack, &ground)?;
    all(give, first(4), far);
    let (strokes, tops) = bake::patterns();
    all(give, first(5), strokes);
    all(give, first(6), tops);
    let shade = HillShade::cast([&ground.near, &ground.far], pack.map().height_step, sun, &outlook, &far_water);
    let alone: [&[u8]; 5] = [
        bytemuck::cast_slice(&far_water),
        bytemuck::cast_slice(&outlook),
        bytemuck::cast_slice(ground.highest()),
        bytemuck::cast_slice(&shade.near),
        bytemuck::cast_slice(&shade.far),
    ];
    let count = first(pictures.len());
    alone.iter().enumerate().for_each(|(i, bytes)| give(count + i, bytes));
    if let Some([roads, towns]) = built {
        drop((outlook, shade));
        let laid = Laid::new_with_soil(&ground, soil.as_ref(), &Roads::read(roads)?, &Towns::read(towns)?);
        laid.columns().iter().enumerate().for_each(|(i, bytes)| give(count + 5 + i, bytes));
    }
    Ok(())
}

/// Land on its way in.
pub struct Arrival {
    map: &'static Map,
    parts: Vec<Part>,
    pictures: [wgpu::Texture; COUNT],
    near: Vec<u16>,
    far: Vec<u16>,
    highest: Vec<u16>,
    climate: Vec<u8>,
    soil: Soil,
    outlook: Vec<[f32; 2]>,
    far_water: Vec<f32>,
    shade: HillShade,
    /// Whether roads and buildings come with it, and those that have.
    built: bool,
    laid: Laying,
}

/// What [`super::Land`] keeps of it.
pub(super) struct Arrived {
    pub pictures: [wgpu::Texture; COUNT],
    pub ground: Arc<Ground>,
    pub climate: Vec<u8>,
    pub soil: Soil,
    pub outlook: Vec<[f32; 2]>,
    pub far_water: Vec<f32>,
    pub shade: HillShade,
    pub laid: Laying,
}

impl Arrival {
    /// Room for everything, with nothing in it yet. `map` and `sun` are the ones it was prepared for, and
    /// `draft` whether the pack was one. `built` says that roads and buildings come too.
    pub fn new(gpu: &Gpu, map: &'static Map, draft: bool, built: bool, sun: V3) -> Arrival {
        let sizes = Sizes::of(map, draft);
        let square = |n: usize| n * n;
        Arrival {
            map,
            parts: parts(sizes),
            pictures: pictures(sizes).map(|(label, format, side, sizes, _)| picture(gpu, label, format, side, sizes)),
            near: vec![0; square(NEAR_NODES)],
            far: vec![0; square(FAR_NODES)],
            highest: vec![0; square(Ground::BLOCKS)],
            climate: Vec::new(),
            soil: Soil { green: vec![0; square(plants::SIDE)], cover: vec![[0; 4]; square(plants::SIDE)], wet: vec![0; square(sizes.land) / 8], kinds: vec![[0; 4]; square(sizes.kinds)] },
            outlook: vec![[0.0; 2]; square(OUTLOOK)],
            far_water: vec![0.0; square(FAR / 2)],
            shade: HillShade { sun, near: vec![[f16::ZERO; 4]; square(hill_shadow::NEAR)], far: vec![[f16::ZERO; 4]; square(FAR_NODES)] },
            built,
            laid: Laying::default(),
        }
    }

    /// All of it at once, without keeping two copies of anything.
    pub fn whole(gpu: &Gpu, prepared: Prepared, laid: Option<&Laid>) -> Arrival {
        let map = prepared.ground.map();
        let sizes = prepared.sizes;
        let pictures = pictures(sizes).map(|(label, format, side, sizes, _)| picture(gpu, label, format, side, sizes));
        for (part, bytes) in parts(sizes).iter().zip(prepared.parts()) {
            if let Some((k, level)) = part.picture {
                write(gpu, &pictures[k], level, part.side, 0, bytes);
            }
        }
        let Prepared { ground, mut baked, shade, .. } = prepared;
        let (near, far, highest) = ground.into_parts();
        // The planting reads one size of each map; the others go.
        let half = baked.near.iter().position(|(side, _)| *side == plants::SIDE).unwrap_or(0);
        // The coast uses the upper tint nibble for climate instead of brightness.
        let channel = plants::tint_channel(map);
        // Keep just the alpha at mip six, exactly as coast_zone samples it.
        let climate = if *map == guns_world::maps::PACIFIC {
            baked.near[6].1.iter().map(|t| t[3]).collect()
        } else { Vec::new() };
        let green = baked.near.swap_remove(half).1.iter().map(|t| t[channel]).collect();
        let wet = plants::wet(&baked.cover[0].1).collect();
        let soil = Soil { green, wet, cover: baked.cover.swap_remove(half).1, kinds: baked.kinds.swap_remove(0).1 };
        let mut arrived = Laying::default();
        for (i, bytes) in laid.iter().flat_map(|l| l.columns()).enumerate() {
            arrived.begin(gpu, i, bytes.len());
            arrived.give(gpu, i, 0, bytes);
        }
        let built = laid.is_some();
        Arrival { map, parts: Vec::new(), pictures, near, far, highest, climate, soil, outlook: baked.outlook, far_water: baked.far_water, shade, built, laid: arrived }
    }

    pub fn map(&self) -> &'static Map {
        self.map
    }

    /// How many parts there are.
    pub fn count(&self) -> usize {
        self.parts.len() + if self.built { COLUMNS.len() } else { 0 }
    }

    /// Bytes in one row of a part. Pieces must hold whole rows. `None` past the last part.
    pub fn row_bytes(&self, part: usize) -> Option<usize> {
        match part.checked_sub(self.parts.len()) {
            None => self.parts.get(part).map(|p| p.side * p.texel),
            Some(column) => COLUMNS.get(column).copied().filter(|_| self.built),
        }
    }

    /// Before the first piece of a part: how many bytes it will be in all.
    pub fn begin(&mut self, gpu: &Gpu, part: usize, bytes: usize) {
        if let Some(column) = part.checked_sub(self.parts.len()) {
            self.laid.begin(gpu, column, bytes);
        }
    }

    /// Some rows of one part, counted from its first.
    pub fn give(&mut self, gpu: &Gpu, part: usize, first_row: usize, rows: &[u8]) {
        if let Some(column) = part.checked_sub(self.parts.len()) {
            return self.laid.give(gpu, column, first_row * COLUMNS[column], rows);
        }
        let p = self.parts[part];
        if let Some((k, level)) = p.picture {
            write(gpu, &self.pictures[k], level, p.side, first_row, rows);
            if k == 2 && level == 6 && *self.map == guns_world::maps::PACIFIC {
                self.climate.resize(p.side * p.side, 0);
                for (dst, src) in self.climate[first_row*p.side..].iter_mut().zip(rows.as_chunks::<4>().0) {
                    *dst = src[3];
                }
            }
        }
        let keep: &mut [u8] = match p.kept {
            None => return,
            Some(Kept::NearHeights) => bytemuck::cast_slice_mut(&mut self.near),
            Some(Kept::FarHeights) => bytemuck::cast_slice_mut(&mut self.far),
            Some(Kept::Land) => {
                let texels = rows.as_chunks::<4>().0;
                let channel = plants::tint_channel(self.map);
                let kept = &mut self.soil.green[first_row * p.side..][..texels.len()];
                return kept.iter_mut().zip(texels).for_each(|(green, t)| *green = t[channel]);
            }
            Some(Kept::Cover) => {
                if p.picture.is_some_and(|(_, level)| level == 0) {
                    let wet = &mut self.soil.wet[first_row * p.side / 8..];
                    wet.iter_mut().zip(plants::wet(rows.as_chunks::<4>().0)).for_each(|(kept, new)| *kept = new);
                }
                if p.side != plants::SIDE {
                    return;
                }
                bytemuck::cast_slice_mut(&mut self.soil.cover)
            }
            Some(Kept::Kinds) => bytemuck::cast_slice_mut(&mut self.soil.kinds),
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
        let ground = Arc::new(Ground::from_parts(self.map, self.near, self.far, self.highest));
        Arrived { pictures: self.pictures, ground, climate: self.climate, soil: self.soil, outlook: self.outlook, far_water: self.far_water, shade: self.shade, laid: self.laid }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list of parts and the arrays themselves are written down in two places. If they part company,
    /// a browser draws nonsense and nothing else notices.
    #[test]
    fn every_part_is_as_large_as_the_list_says() {
        for map in guns_world::maps::MAPS {
            let world = std::fs::read(format!("{}/../../assets/world/{}", env!("CARGO_MANIFEST_DIR"), map.world)).unwrap();
            let prepared = Prepared::new(&world, V3::UP).unwrap();
            assert!(prepared.ground.map() == map);
            let (listed, held) = (parts(prepared.sizes), prepared.parts());
            assert_eq!(listed.len(), held.len());
            for (i, (p, bytes)) in listed.iter().zip(held).enumerate() {
                assert_eq!(bytes.len(), p.side * p.side * p.texel, "part {i} of {}", map.name);
            }
        }
    }

    #[test]
    fn handed_over_a_part_at_a_time_it_is_the_same_land() {
        for map in guns_world::maps::MAPS {
            let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
            let (world, sun) = (read(map.world), V3::from_heading(4.0, 0.2));
            let built = map.roads.zip(map.towns).map(|(r, t)| [r, t].map(read));
            let built = built.as_ref().map(|b| [&b[0][..], &b[1][..]]);
            let prepared = Prepared::new(&world, sun).unwrap();
            let laid = built.map(|b| prepared.lay(b).unwrap());
            let mut held = prepared.parts();
            held.extend(laid.iter().flat_map(|l| l.columns()));
            let mut seen = vec![false; held.len()];
            hand_over(&world, built, sun, |i, bytes| {
                assert!(held[i] == bytes, "part {i} of {}", map.name);
                assert!(!std::mem::replace(&mut seen[i], true), "part {i} came twice");
            })
            .unwrap();
            assert!(seen.iter().all(|s| *s));
        }
    }

    /// And how long the longest of the slices takes, which is what a player would feel.
    #[test]
    fn the_hills_shadows_come_out_the_same_in_slices() {
        let map = guns_world::maps::MAPS[0];
        let world = std::fs::read(format!("{}/../../assets/world/{}", env!("CARGO_MANIFEST_DIR"), map.world)).unwrap();
        let evening = V3::from_heading(4.3, 0.2);
        let p = Prepared::new(&world, evening).unwrap();
        let mut casting = hill_shadow::Casting::new(map.height_step, evening);
        let (mut slices, mut longest) = (0, 0.0f64);
        let mut written = 0;
        loop {
            let began = std::time::Instant::now();
            let mut batch = 0;
            let ready = casting.go([&p.ground.near, &p.ground.far], &p.baked.outlook, &p.baked.far_water,
                super::super::ROWS_NOW, |offset,data| {
                    assert_eq!(written,offset);
                    let (map,start) = if offset < p.shade.near.len() { (&p.shade.near, offset) }
                        else { (&p.shade.far, offset-p.shade.near.len()) };
                    assert!(data == &map[start..start+data.len()]);
                    written += data.len();
                    batch += data.len();
                });
            assert!(batch <= super::super::ROWS_NOW * hill_shadow::NEAR);
            longest = longest.max(began.elapsed().as_secs_f64() * 1e3);
            slices += 1;
            if ready {
                break;
            }
        }
        println!("{slices} slices, the longest {longest:.1} ms");
        assert_eq!(written, p.shade.near.len()+p.shade.far.len());
        assert!(slices > 10);
    }
}
