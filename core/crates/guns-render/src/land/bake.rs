//! What is worked out once from the terrain pack, so that no frame has to: slopes, soft edges for
//! every kind of cover, how much sky each place sees, and the patterns that break up flat colour.

use guns_world::{Ground, Layer, Map, NEAR_NODES, Pack, PackError, pack::{Piece, cover}, work};

/// A picture and its smaller copies, largest first. Each entry is one side in texels, and the texels.
pub type Copies<T> = Vec<(usize, Vec<T>)>;

pub struct Baked {
    /// Heights in the ground's own steps: the near grid's five sizes and the far grid's five.
    pub near_heights: Copies<u16>,
    pub far_heights: Copies<u16>,
    /// Climb to the east, climb to the north, greenness, brightness.
    pub near: Copies<[u8; 4]>,
    /// Share of forest, old field, water and bare ground of any kind.
    pub cover: Copies<[u8; 4]>,
    /// What kind of ground, on a northern map: ice, tidal mud, town, bog. Next to nothing on others.
    pub kinds: Copies<[u8; 4]>,
    /// The horizon ring: climb to the east, climb to the north, forest, and old field, or on a northern map ice.
    pub far: Copies<[u8; 4]>,
    /// Water in the horizon ring, for each far node, 0..1.
    pub far_water: Vec<f32>,
    /// Every 120 m: share of the sky in view, and the height of the valley floor near by, metres.
    pub outlook: Vec<[f32; 2]>,
}

pub const OUTLOOK: usize = 1024;
pub const FAR: usize = 2048;

/// How large the maps of the near square are. A draft's are smaller, to be ready sooner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// Slopes, tints and cover.
    pub land: usize,
    /// Kinds of ground.
    pub kinds: usize,
}

impl Sizes {
    pub fn of(map: &Map, draft: bool) -> Sizes {
        let land = if draft { NEAR_NODES / 2 } else { NEAR_NODES };
        Sizes { land, kinds: if map.northern || *map == guns_world::maps::PACIFIC { land / 2 } else { 4 } }
    }
}

impl Baked {
    pub fn new(pack: &Pack<'_>, ground: &Ground) -> Result<Baked, PackError> {
        let mut near_heights = vec![(NEAR_NODES, ground.near.clone())];
        near_heights.extend(coarser_near_heights(pack)?);
        let far_heights = far_heights(ground);
        let near = near_land(pack, ground, &near_heights[1].1)?;
        let [cover, kinds] = cover_land(pack)?;
        let (far, far_water) = far_land(pack, ground)?;
        let outlook = outlook(&near_heights[2].1, pack.map());
        Ok(Baked { near_heights, far_heights, near, cover, kinds, far, far_water, outlook })
    }
}

/// All the sizes of the near grid but the first, which the ground has.
pub fn coarser_near_heights(pack: &Pack<'_>) -> Result<Copies<u16>, PackError> {
    (1..5)
        .map(|level| {
            let side = NEAR_NODES >> level;
            Ok((side, pack.heights(Layer::NearHeight, level as u8, side)?))
        })
        .collect()
}

pub fn far_heights(ground: &Ground) -> Copies<u16> {
    coarser(ground.far.clone(), guns_world::FAR_NODES, 5)
}

/// Slopes and tints. `half` is the ground at half the fineness, which is enough for a draft.
pub fn near_land(pack: &Pack<'_>, ground: &Ground, half: &[u16]) -> Result<Copies<[u8; 4]>, PackError> {
    let n = Sizes::of(pack.map(), pack.is_draft()).land;
    let heights = if n == NEAR_NODES { &ground.near[..] } else { half };
    let spacing = (2.0 * guns_world::NEAR_HALF / n as f64 / pack.map().height_step) as f32;
    // Every texel of a draft stands for several, and where it has none for the usual.
    let each = NEAR_NODES / n;
    let tint = if each == 1 {
        pack.plain(Layer::Tint, 0, NEAR_NODES)?
    } else {
        let mut tint = vec![0x88u8; n * n];
        for Piece { column, row, side, raw } in pack.pieces(Layer::Tint)? {
            for (j, i) in (0..side / each).flat_map(|j| (0..side / each).map(move |i| (j, i))) {
                tint[(row * side / each + j) * n + column * side / each + i] = raw[j * each * side + i * each];
            }
        }
        tint
    };
    let whole = grid(n, |i, j| {
        let [e, u] = climb(heights, n, spacing, i, j);
        let t = tint[j * n + i];
        [coded(e, dither(i, j, 0)), coded(u, dither(i, j, 1)), (t & 15) * 17, (t >> 4) * 17]
    });
    Ok(shrink(whole, n, average_with_slopes))
}

/// Shares of cover, and of the kinds of ground.
pub fn cover_land(pack: &Pack<'_>) -> Result<[Copies<[u8; 4]>; 2], PackError> {
    let sizes = Sizes::of(pack.map(), pack.is_draft());
    let [cover, kinds] = if pack.is_draft() {
        draft_cover(pack, sizes)?
    } else {
        let classes = pack.plain(Layer::Cover, 0, 2 * NEAR_NODES)?;
        let kinds = kind_shares(&classes, sizes.kinds);
        [cover_shares(classes), kinds]
    };
    Ok([shrink(cover, sizes.land, average), shrink(kinds, sizes.kinds, average)])
}

/// The horizon ring, and the water in it.
pub fn far_land(pack: &Pack<'_>, ground: &Ground) -> Result<(Copies<[u8; 4]>, Vec<f32>), PackError> {
    let shares = pack.plain(Layer::FarCover, 0, FAR)?;
    let spacing = (guns_world::FAR_SPACING / pack.map().height_step) as f32;
    let whole = grid(FAR, |i, j| {
        let [e, n] = climb(&ground.far, guns_world::FAR_NODES, spacing, i / 2, j / 2);
        let s = shares[j * FAR + i];
        [coded(e, dither(i, j, 0)), coded(n, dither(i, j, 1)), (s & 15) * 17, (s >> 4) * 17]
    });
    let water = pack.plain(Layer::FarWater, 0, FAR)?;
    let far_water = grid(FAR / 2, |i, j| {
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| water[(2 * j + b) * FAR + 2 * i + a] as f32).sum::<f32>() / 1020.0
    });
    Ok((shrink(whole, FAR, average_with_slopes), far_water))
}

/// Cover and kinds of ground from a pack that has fine ones only round the start. Elsewhere they are drawn out from the
/// horizon's, which are blurred but true.
fn draft_cover(pack: &Pack<'_>, sizes: Sizes) -> Result<[Vec<[u8; 4]>; 2], PackError> {
    let (shares, water) = (pack.plain(Layer::FarCover, 0, FAR)?, pack.plain(Layer::FarWater, 0, FAR)?);
    let n = sizes.land;
    let far = |i: usize, j: usize, side: usize, of: &dyn Fn(usize) -> f32| {
        // Texels of the far map, whose middle half covers the near square.
        let place = |v: usize| (v as f32 + 0.5) / side as f32 * (FAR / 4) as f32 - 0.5 + (FAR * 3 / 8) as f32;
        let (x, y) = (place(i), place(j));
        let (a, b) = (x.floor(), y.floor());
        let at = |di: usize, dj: usize| of((b as usize + dj) * FAR + a as usize + di);
        let (u, v) = (x - a, y - b);
        (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
    };
    let (low, high, wet) = (|k: usize| (shares[k] & 15) as f32 * 17.0, |k: usize| (shares[k] >> 4) as f32 * 17.0, |k: usize| water[k] as f32);
    let northern = pack.map().northern;
    let mut cover = grid(n, |i, j| {
        let (forest, other, water) = (far(i, j, n, &low), far(i, j, n, &high), far(i, j, n, &wet));
        // In the north the other share is ice, which is a kind of bare ground.
        let (field, bare) = if northern { (0.0, other) } else { (other, 0.0) };
        [forest, field, water, bare].map(|v| (v * 252.0 / 255.0) as u8)
    });
    let mut kinds = grid(sizes.kinds, |i, j| if northern { [far(i, j, sizes.kinds, &high) as u8, 0, 0, 0] } else { [0; 4] });
    for Piece { column, row, side, raw: classes } in pack.pieces(Layer::Cover)? {
        let count = |out: &mut [[u8; 4]], across: usize, of: &dyn Fn(u8) -> Option<usize>| {
            let each = 2 * NEAR_NODES / across;
            for (j, i) in (0..side / each).flat_map(|j| (0..side / each).map(move |i| (j, i))) {
                let mut sum = [0u32; 4];
                for (y, x) in (0..each).flat_map(|y| (0..each).map(move |x| (y, x))) {
                    if let Some(k) = of(classes[(j * each + y) * side + i * each + x]) {
                        sum[k] += 1;
                    }
                }
                out[(row * side / each + j) * across + column * side / each + i] = sum.map(|s| (s * 252 / (each * each) as u32) as u8);
            }
        };
        count(&mut cover, n, &|c| match c {
            cover::FOREST => Some(0),
            cover::FIELD => Some(1),
            cover::WATER => Some(2),
            cover::BARE | cover::ICE | cover::MUD | cover::TOWN => Some(3),
            _ => None,
        });
        if northern {
            count(&mut kinds, sizes.kinds, &|c| match c {
                cover::ICE => Some(0),
                cover::MUD => Some(1),
                cover::TOWN => Some(2),
                cover::WETLAND => Some(3),
                _ => None,
            });
        }
    }
    Ok([cover, kinds])
}

fn grid<T: Copy + Default + Send>(side: usize, f: impl Fn(usize, usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); side * side];
    work::rows(&mut out, side, |j, row| row.iter_mut().enumerate().for_each(|(i, o)| *o = f(i, j)));
    out
}

/// Coarser copies whose nodes lie on nodes of the finer one. A little of the local maximum is kept,
/// so that far ridges stay sharp.
fn coarser(first: Vec<u16>, side: usize, count: usize) -> Copies<u16> {
    let mut v = vec![(side, first)];
    while v.len() < count {
        let (n, a) = v.last().expect("starts with one");
        let n = *n;
        let next = grid(n / 2, |i, j| {
            let (mut sum, mut top) = (0u32, 0u16);
            for (dj, wj) in [(-1isize, 1), (0, 2), (1, 1)] {
                for (di, wi) in [(-1isize, 1), (0, 2), (1, 1)] {
                    let at = |v: usize, d: isize| (2 * v).saturating_add_signed(d).min(n - 1);
                    let h = a[at(j, dj) * n + at(i, di)];
                    sum += h as u32 * wi * wj;
                    top = top.max(h);
                }
            }
            let mean = sum as f32 / 16.0;
            (mean + 0.25 * (top as f32 - mean) + 0.5) as u16
        });
        v.push((n / 2, next));
    }
    v
}

/// Climb east and north at the middle of a cell, which is where the texel that holds it is centred. `spacing`
/// is in steps of a height.
fn climb(h: &[u16], side: usize, spacing: f32, i: usize, j: usize) -> [f32; 2] {
    let at = |i: usize, j: usize| h[j.min(side - 1) * side + i.min(side - 1)] as f32;
    let [sw, se, nw, ne] = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
    [(se + ne - sw - nw) / (2.0 * spacing), (nw + ne - sw - se) / (2.0 * spacing)]
}

/// A slope of up to 2 in a byte, finest near level. `undone` in ground.wgsl reverses it.
fn coded(slope: f32, dither: f32) -> u8 {
    let v = slope.signum() * (slope.abs().min(2.0) / 2.0).sqrt();
    ((v * 0.5 + 0.5) * 255.0 + dither).round().clamp(0.0, 255.0) as u8
}

fn undone(byte: u8) -> f32 {
    let v = byte as f32 / 127.5 - 1.0;
    v * v.abs() * 2.0
}

/// Even noise of one byte step, so that gentle slopes do not show as terraces.
fn dither(i: usize, j: usize, k: usize) -> f32 {
    let x = (0.067_110_56 * i as f32 + 0.005_837_15 * j as f32 + 0.37 * k as f32).fract();
    (52.982_918 * x).fract() - 0.5
}

fn average([a, b, c, d]: [[u8; 4]; 4], _: (usize, usize)) -> [u8; 4] {
    core::array::from_fn(|k| ((a[k] as u32 + b[k] as u32 + c[k] as u32 + d[k] as u32 + 2) / 4) as u8)
}

fn average_with_slopes(four: [[u8; 4]; 4], at: (usize, usize)) -> [u8; 4] {
    let plain = average(four, at);
    let slope = |k: usize| coded(four.iter().map(|t| undone(t[k])).sum::<f32>() * 0.25, dither(at.0, at.1, k));
    [slope(0), slope(1), plain[2], plain[3]]
}

pub fn shrink<T: Copy + Default + Send + Sync>(first: Vec<T>, side: usize, mix: impl Fn([T; 4], (usize, usize)) -> T + Sync) -> Copies<T> {
    let mut v = vec![(side, first)];
    while let Some((n, a)) = v.last().filter(|(n, _)| *n > 1) {
        let n = *n;
        let at = |i: usize, j: usize| a[j * n + i];
        let next = grid(n / 2, |i, j| {
            let (x, y) = (2 * i, 2 * j);
            mix([at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)], (i, j))
        });
        v.push((n / 2, next));
    }
    v
}

/// Four 15 m squares into one 30 m texel, then a light blur, so that the line where a share passes
/// one half is a smooth curve and not a staircase.
fn cover_shares(classes: Vec<u8>) -> Vec<[u8; 4]> {
    let n = NEAR_NODES;
    let raw = grid(n, |i, j| {
        let mut c = [0u8; 4];
        for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            match classes[(2 * j + dj) * 2 * n + 2 * i + di] {
                cover::FOREST => c[0] += 63,
                cover::FIELD => c[1] += 63,
                cover::WATER => c[2] += 63,
                cover::BARE | cover::ICE | cover::MUD | cover::TOWN => c[3] += 63,
                _ => {}
            }
        }
        c
    });
    // As large as what is made from it.
    drop(classes);
    grid(n, |i, j| {
        let mut sum = [0u32; 4];
        for (dj, wj) in [(-1isize, 1), (0, 2), (1, 1)] {
            for (di, wi) in [(-1isize, 1), (0, 2), (1, 1)] {
                let at = |v: usize, d: isize| v.saturating_add_signed(d).min(n - 1);
                let t = raw[at(j, dj) * n + at(i, di)];
                (0..4).for_each(|k| sum[k] += t[k] as u32 * wi * wj);
            }
        }
        sum.map(|s| (s / 16) as u8)
    })
}

/// Sixteen 15 m squares into one 60 m texel.
fn kind_shares(classes: &[u8], side: usize) -> Vec<[u8; 4]> {
    let (n, each) = (2 * NEAR_NODES, 2 * NEAR_NODES / side);
    // Where there are no such classes one look in a while is enough to see it.
    let step = each.div_ceil(16);
    let share = 255.0 / (each / step).pow(2) as f32;
    grid(side, |i, j| {
        let mut count = [0u32; 4];
        for (y, x) in (0..each).step_by(step).flat_map(|y| (0..each).step_by(step).map(move |x| (y, x))) {
            match classes[(each * j + y) * n + each * i + x] {
                cover::ICE => count[0] += 1,
                cover::MUD => count[1] += 1,
                cover::TOWN => count[2] += 1,
                cover::WETLAND => count[3] += 1,
                _ => {}
            }
        }
        count.map(|c| (c as f32 * share) as u8)
    })
}

/// How much sky a place sees, from twelve bearings, and how low the land near it goes. A million places with 120 looks
/// each: it goes row by row, one look for the whole row at a time, which is many times quicker than place by place.
pub fn outlook(h: &[u16], map: &Map) -> Vec<[f32; 2]> {
    const REACH: usize = 10;
    let step = map.height_step as f32;
    let n = OUTLOOK;
    let near = |v: usize, d: isize| v.saturating_add_signed(d).min(n - 1);
    let lowest_across = grid(n, |i, j| h[j * n + i.saturating_sub(8)..j * n + (i + 9).min(n)].iter().fold(u16::MAX, |a, b| a.min(*b)));
    let mut lowest = vec![u16::MAX; n * n];
    work::rows(&mut lowest, n, |j, row| {
        for d in -8..=8 {
            let other = &lowest_across[near(j, d) * n..][..n];
            row.iter_mut().zip(other).for_each(|(a, b)| *a = (*a).min(*b));
        }
    });
    let bell: Vec<f32> = (0..=2 * REACH).map(|k| k as f32 - REACH as f32).map(|d| (-(d * d) / 40.0).exp()).collect();
    let whole: f32 = bell.iter().sum();
    let mut soft_across = vec![0f32; n * n];
    work::rows(&mut soft_across, n, |j, row| {
        // The row with its ends drawn out, so that every place has all its neighbours.
        let wide: Vec<f32> = (0..n + 2 * REACH).map(|k| lowest[j * n + near(k, -(REACH as isize))] as f32 * step).collect();
        for (k, w) in bell.iter().enumerate() {
            row.iter_mut().zip(&wide[k..]).for_each(|(a, b)| *a += b * w);
        }
        row.iter_mut().for_each(|a| *a /= whole);
    });
    /// One look: how many columns and rows away, how far that is, and the last place there is to look at.
    struct Look { east: isize, north: isize, run: f32, last: [usize; 2] }
    let ways: Vec<Vec<Look>> = (0..12).map(|a| {
        let (north, east) = (a as f32 * core::f32::consts::TAU / 12.0 + 0.13).sin_cos();
        let mut d = 1.0f32;
        (0..10).map(|_| {
            let off = [east * d, north * d];
            // Between the last two places the look is already over the edge.
            let last = off.map(|o| if o.fract() == 0.0 { n } else { n - 1 });
            let look = Look { east: off[0].floor() as isize, north: off[1].floor() as isize, run: d * 120.0, last };
            d *= 1.55;
            look
        }).collect()
    }).collect();
    let mut out = vec![[0f32; 2]; n * n];
    work::rows(&mut out, n, |j, row| {
        let here: Vec<f32> = h[j * n..][..n].iter().map(|v| *v as f32 * step + 2.0).collect();
        let (mut seen, mut steepest, mut floor) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]);
        for looks in &ways {
            steepest.fill(0.0);
            for look in looks {
                let Some(y) = j.checked_add_signed(look.north).filter(|y| *y < look.last[1]) else { break };
                let from = look.east.min(0).unsigned_abs();
                let to = look.last[0].saturating_add_signed(-look.east).min(n);
                if from >= to { break; }
                let there = &h[y * n + from.saturating_add_signed(look.east)..][..to - from];
                for ((s, v), here) in steepest[from..to].iter_mut().zip(there).zip(&here[from..to]) {
                    let climb = (*v as f32 * step - here) / look.run;
                    // `max` would ask about numbers that are none, and in a browser that is a call.
                    *s = if climb > *s { climb } else { *s };
                }
            }
            seen.iter_mut().zip(&steepest).for_each(|(a, s)| *a += 1.0 - s / (1.0 + s * s).sqrt());
        }
        for (k, w) in bell.iter().enumerate() {
            let other = &soft_across[near(j, k as isize - REACH as isize) * n..][..n];
            floor.iter_mut().zip(other).for_each(|(a, b)| *a += b * w);
        }
        for ((o, seen), floor) in row.iter_mut().zip(&seen).zip(&floor) {
            *o = [(seen / 12.0).powf(1.25), floor / whole];
        }
    });
    out
}

pub const PATTERN: usize = 512;

/// Two patterns that repeat without a seam. The first is soft clouds, then brush strokes. The second
/// is a floor of round tops: how high, which one, and the climb east and north. Stretched one way it
/// is the crowns of a wood, and shrunk it is tussocks of grass.
pub fn patterns() -> (Copies<[u8; 2]>, Copies<[u8; 4]>) {
    let n = PATTERN;
    let unit = |v: usize| v as f32 / n as f32;
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
    let soft = grid(n, |i, j| {
        let (u, v) = (unit(i), unit(j));
        let stretch = |x: f32| (x - 0.5) * 1.9 + 0.5;
        let bend = |seed| (cloudy(u * 4.0, v * 4.0, 4, seed, 3) - 0.5) * 0.12;
        [byte(stretch(cloudy(u * 5.0, v * 5.0, 5, 11, 6))), byte(stretch(strokes(u + bend(71), v + bend(91))))]
    });
    let tops = grid(n, |i, j| top(unit(i), unit(j)));
    let round = grid(n, |i, j| {
        let at = |i: usize, j: usize| tops[(j % n) * n + i % n][0];
        let climb = |a: f32, b: f32| byte((a - b) * 2.5 * 0.5 + 0.5);
        let [high, which] = tops[j * n + i];
        [byte(high), byte(which), climb(at(i + 1, j), at(i + n - 1, j)), climb(at(i, j + 1), at(i, j + n - 1))]
    });
    let halve = |[a, b, c, d]: [[u8; 2]; 4], _: (usize, usize)| {
        core::array::from_fn(|k| ((a[k] as u32 + b[k] as u32 + c[k] as u32 + d[k] as u32 + 2) / 4) as u8)
    };
    (shrink(soft, n, halve), shrink(round, n, average))
}

/// Coverage-preserving mip chain for a baked tree atlas (`tree_color` or `tree_snow`).
///
/// The atlas is square (`side x side`) with 4x2 square bough tiles in the top half and 8x2 portrait
/// impostor views in the bottom half. Each tile keeps its mip-0 4-sample alpha-to-coverage fraction
/// as the texture shrinks so forests never go bald in the distance.
pub fn tree_color_mips(mut base: Vec<[u8; 4]>, side: usize) -> Copies<[u8; 4]> {
    // Strip lossy WebP low-alpha ringing in transparent sky pixels so coverage rescaling never creates ghost boxes.
    for p in &mut base {
        if p[3] < 12 { p[3] = 0; }
    }
    let regions = atlas_regions(side);
    zero_region_borders(&mut base, side, 3, &regions);
    let targets = tile_coverages(&base, side, 3, &regions);
    // Keep a full mip chain down to 1x1 so every GPU/driver samples cleanly at any distance;
    // scenery.wgsl clamps gradients to mip <= 5 (64x64) so cells never merge across borders.
    let mut levels = vec![(side, base)];
    while let Some((n, prev)) = levels.last().filter(|(n, _)| *n > 1) {
        let n = *n;
        let next_n = n / 2;
        let mut next = grid(next_n, |i, j| {
            let (x, y) = (2 * i, 2 * j);
            let four = [prev[y * n + x], prev[y * n + x + 1], prev[(y + 1) * n + x], prev[(y + 1) * n + x + 1]];
            let mut wsum = 0.0_f32;
            let mut rgb = [0.0_f32; 3];
            let mut asum = 0.0_f32;
            for t in four {
                let a = t[3] as f32 / 255.0;
                asum += a;
                let w = a.max(0.01);
                wsum += w;
                for k in 0..3 {
                    let c = t[k] as f32 / 255.0;
                    rgb[k] += c * c * w;
                }
            }
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let a_out = byte(asum * 0.25);
            [byte((rgb[0] / wsum).sqrt()), byte((rgb[1] / wsum).sqrt()), byte((rgb[2] / wsum).sqrt()), if next_n >= 32 && a_out < 10 { 0 } else { a_out }]
        });
        if next_n >= 16 {
            let next_regions = atlas_regions(next_n);
            if next_n >= 32 { zero_region_borders(&mut next, next_n, 3, &next_regions); }
            rescale_tile_coverage(&mut next, next_n, 3, &next_regions, &targets, None);
        }
        levels.push((next_n, next));
    }
    levels
}

/// Mip chain for the baked tree detail sheet (tangent normal XY, AO, translucency).
pub fn tree_detail_mips(base: Vec<[u8; 4]>, side: usize) -> Copies<[u8; 4]> {
    shrink(base, side, |four, _| {
        let (mut nx, mut ny, mut nz) = (0.0_f32, 0.0_f32, 0.0_f32);
        let (mut ao, mut tr) = (0u32, 0u32);
        for t in four {
            let x = t[0] as f32 / 127.5 - 1.0;
            let y = t[1] as f32 / 127.5 - 1.0;
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            nx += x;
            ny += y;
            nz += z;
            ao += t[2] as u32;
            tr += t[3] as u32;
        }
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-4);
        let enc = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        [enc(nx / len), enc(ny / len), ((ao + 2) / 4) as u8, ((tr + 2) / 4) as u8]
    })
}

/// Coverage-preserving mip chain for the baked tree snow cushion sheet (snow cov, snow normal XY, retention).
pub fn tree_snow_mips(mut base: Vec<[u8; 4]>, side: usize) -> Copies<[u8; 4]> {
    for p in &mut base {
        if p[0] < 12 { p[0] = 0; p[3] = 0; }
    }
    let regions = atlas_regions(side);
    zero_region_borders(&mut base, side, 0, &regions);
    let targets = tile_coverages(&base, side, 0, &regions);
    let mut levels = vec![(side, base)];
    while let Some((n, prev)) = levels.last().filter(|(n, _)| *n > 1) {
        let n = *n;
        let next_n = n / 2;
        let mut next = grid(next_n, |i, j| {
            let (x, y) = (2 * i, 2 * j);
            let four = [prev[y * n + x], prev[y * n + x + 1], prev[(y + 1) * n + x], prev[(y + 1) * n + x + 1]];
            let (mut cov, mut ret) = (0u32, 0u32);
            let (mut nx, mut ny, mut nz) = (0.0_f32, 0.0_f32, 0.0_f32);
            for t in four {
                cov += t[0] as u32;
                let lx = t[1] as f32 / 127.5 - 1.0;
                let ly = t[2] as f32 / 127.5 - 1.0;
                let lz = (1.0 - lx * lx - ly * ly).max(0.0).sqrt();
                let w = (t[0] as f32 / 255.0).max(0.02);
                nx += lx * w;
                ny += ly * w;
                nz += lz * w;
                ret += t[3] as u32;
            }
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-4);
            let enc = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let c_out = ((cov + 2) / 4) as u8;
            let r_out = ((ret + 2) / 4) as u8;
            if next_n >= 32 && c_out < 10 { [0, enc(nx / len), enc(ny / len), 0] } else { [c_out, enc(nx / len), enc(ny / len), r_out] }
        });
        if next_n >= 16 {
            let next_regions = atlas_regions(next_n);
            if next_n >= 32 { zero_region_borders(&mut next, next_n, 0, &next_regions); }
            rescale_tile_coverage(&mut next, next_n, 0, &next_regions, &targets, Some(3));
        }
        levels.push((next_n, next));
    }
    levels
}

/// Top half: 4x2 square bough tiles. Bottom half: 8x2 portrait impostor views.
fn atlas_regions(side: usize) -> Vec<[usize; 4]> {
    let mut out = Vec::with_capacity(24);
    let q = side / 4;
    let e = side / 8;
    for row in 0..2 {
        for col in 0..4 {
            out.push([col * q, row * q, (col + 1) * q, (row + 1) * q]);
        }
    }
    for row in 2..4 {
        for col in 0..8 {
            out.push([col * e, row * q, (col + 1) * e, (row + 1) * q]);
        }
    }
    out
}

/// Broadleaf cutout atlas regions (Layer 1):
/// Row 0: 4 square side twigs; Row 1 left: 2 square top twigs; Row 1 right: 6 square overhead impostors
/// (skipping the 2 opaque tileable bark cells at (5,3) and (7,3)); Rows 2-3: 4x8 = 32 square side impostors.
fn leaf_atlas_regions(side: usize) -> Vec<[usize; 4]> {
    let mut out = Vec::with_capacity(44);
    let q = side / 4;
    let e = side / 8;
    for col in 0..4 {
        out.push([col * q, 0, (col + 1) * q, q]);
    }
    for col in 0..2 {
        out.push([col * q, q, (col + 1) * q, 2 * q]);
    }
    for row in 2..4 {
        for col in 4..8 {
            // (5,3) holds furrowed bark and (7,3) holds paper birch bark: opaque seamless tiles, never zero-bordered.
            if row == 3 && (col == 5 || col == 7) {
                continue;
            }
            out.push([col * e, row * e, (col + 1) * e, (row + 1) * e]);
        }
    }
    for row in 4..8 {
        for col in 0..8 {
            out.push([col * e, row * e, (col + 1) * e, (row + 1) * e]);
        }
    }
    out
}

/// Coverage-preserving mip chain for the baked broadleaf attribute atlas (`leaf_color`).
pub fn leaf_color_mips(mut base: Vec<[u8; 4]>, side: usize) -> Copies<[u8; 4]> {
    for p in &mut base {
        if p[3] < 12 { p[3] = 0; }
    }
    let regions = leaf_atlas_regions(side);
    zero_region_borders(&mut base, side, 3, &regions);
    let targets = tile_coverages(&base, side, 3, &regions);
    let mut levels = vec![(side, base)];
    while let Some((n, prev)) = levels.last().filter(|(n, _)| *n > 1) {
        let n = *n;
        let next_n = n / 2;
        let mut next = grid(next_n, |i, j| {
            let (x, y) = (2 * i, 2 * j);
            let four = [prev[y * n + x], prev[y * n + x + 1], prev[(y + 1) * n + x], prev[(y + 1) * n + x + 1]];
            let mut wsum = 0.0_f32;
            let (mut luma, mut wood, mut turn, mut asum) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            for t in four {
                let a = t[3] as f32 / 255.0;
                asum += a;
                let w = a.max(0.01);
                wsum += w;
                let l = t[0] as f32 / 255.0;
                luma += l * l * w;
                wood += (t[1] as f32 / 255.0) * w;
                turn += (t[2] as f32 / 255.0) * w;
            }
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let a_out = byte(asum * 0.25);
            [
                byte((luma / wsum).sqrt()),
                byte(wood / wsum),
                byte(turn / wsum),
                if next_n >= 32 && a_out < 10 { 0 } else { a_out },
            ]
        });
        if next_n >= 16 {
            let next_regions = leaf_atlas_regions(next_n);
            if next_n >= 32 { zero_region_borders(&mut next, next_n, 3, &next_regions); }
            rescale_tile_coverage(&mut next, next_n, 3, &next_regions, &targets, None);
        }
        levels.push((next_n, next));
    }
    levels
}

/// Coverage-preserving mip chain for the broadleaf winter sheet (R=bare twigs, G=sparse leaves, B=rime, A=retention).
pub fn leaf_winter_mips(mut base: Vec<[u8; 4]>, side: usize) -> Copies<[u8; 4]> {
    for p in &mut base {
        for v in p.iter_mut().take(3) {
            if *v < 10 { *v = 0; }
        }
        if p[2] == 0 { p[3] = 0; }
    }
    let regions = leaf_atlas_regions(side);
    for ch in 0..3 {
        zero_region_borders(&mut base, side, ch, &regions);
    }
    let targets = [
        tile_coverages(&base, side, 0, &regions),
        tile_coverages(&base, side, 1, &regions),
        tile_coverages(&base, side, 2, &regions),
    ];
    let mut levels = vec![(side, base)];
    while let Some((n, prev)) = levels.last().filter(|(n, _)| *n > 1) {
        let n = *n;
        let next_n = n / 2;
        let mut next = grid(next_n, |i, j| {
            let (x, y) = (2 * i, 2 * j);
            let four = [prev[y * n + x], prev[y * n + x + 1], prev[(y + 1) * n + x], prev[(y + 1) * n + x + 1]];
            core::array::from_fn(|k| {
                let v = ((four[0][k] as u32 + four[1][k] as u32 + four[2][k] as u32 + four[3][k] as u32 + 2) / 4) as u8;
                if next_n >= 32 && k < 3 && v < 8 { 0 } else { v }
            })
        });
        if next_n >= 16 {
            let next_regions = leaf_atlas_regions(next_n);
            for (ch, target) in targets.iter().enumerate() {
                if next_n >= 32 { zero_region_borders(&mut next, next_n, ch, &next_regions); }
                rescale_tile_coverage(&mut next, next_n, ch, &next_regions, target, if ch == 2 { Some(3) } else { None });
            }
        }
        levels.push((next_n, next));
    }
    levels
}

fn sample4_cov(a: f32) -> f32 {
    if a < 0.11 { 0.0 } else { ((a - 0.11) / 0.84).min(1.0) }
}

fn zero_region_borders(texels: &mut [[u8; 4]], side: usize, ch: usize, regions: &[[usize; 4]]) {
    for &[x0, y0, x1, y1] in regions {
        if x1 <= x0 + 2 || y1 <= y0 + 2 { continue; }
        for x in x0..x1 {
            texels[y0 * side + x][ch] = 0;
            texels[(y1 - 1) * side + x][ch] = 0;
        }
        for y in y0..y1 {
            texels[y * side + x0][ch] = 0;
            texels[y * side + (x1 - 1)][ch] = 0;
        }
    }
}

fn tile_coverages(texels: &[[u8; 4]], side: usize, ch: usize, regions: &[[usize; 4]]) -> Vec<f32> {
    regions.iter().map(|&[x0, y0, x1, y1]| {
        let count = ((x1 - x0) * (y1 - y0)).max(1) as f32;
        let mut sum = 0.0_f32;
        for y in y0..y1 {
            for x in x0..x1 {
                sum += sample4_cov(texels[y * side + x][ch] as f32 / 255.0);
            }
        }
        sum / count
    }).collect()
}

fn rescale_tile_coverage(texels: &mut [[u8; 4]], side: usize, ch: usize, regions: &[[usize; 4]], targets: &[f32], also_scale: Option<usize>) {
    for (&[x0, y0, x1, y1], &target) in regions.iter().zip(targets) {
        if target < 0.002 { continue; }
        let count = ((x1 - x0) * (y1 - y0)).max(1) as f32;
        let (mut lo, mut hi) = (0.5_f32, 4.0_f32);
        for _ in 0..10 {
            let mid = 0.5 * (lo + hi);
            let mut sum = 0.0_f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += sample4_cov((texels[y * side + x][ch] as f32 / 255.0 * mid).min(1.0));
                }
            }
            if sum / count < target { lo = mid; } else { hi = mid; }
        }
        let scale = 0.5 * (lo + hi);
        for y in y0..y1 {
            for x in x0..x1 {
                let p = &mut texels[y * side + x];
                if p[ch] < 16 {
                    p[ch] = 0;
                    if let Some(other) = also_scale { p[other] = 0; }
                    continue;
                }
                p[ch] = ((p[ch] as f32 * scale).min(255.0) + 0.5) as u8;
                if let Some(other) = also_scale {
                    p[other] = ((p[other] as f32 * scale.min(2.0)).min(255.0) + 0.5) as u8;
                }
            }
        }
    }
}

/// Whole-number noise, the same here and in the shaders.
pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// 0..1 from a hash.
pub fn chance(h: u32) -> f32 {
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

fn lattice(x: f32, y: f32, (across, down): (i32, i32), seed: u32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - cx), ease(y - cy));
    let at = |i: i32, j: i32| chance(hash((cx as i32 + i).rem_euclid(across), (cy as i32 + j).rem_euclid(down), seed));
    (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v
}

fn cloudy(x: f32, y: f32, period: i32, seed: u32, octaves: u32) -> f32 {
    let (mut sum, mut all, mut share, mut times) = (0.0, 0.0, 1.0, 1);
    for k in 0..octaves {
        sum += share * lattice(x * times as f32, y * times as f32, (period * times, period * times), seed + k);
        all += share;
        share *= 0.55;
        times *= 2;
    }
    sum / all
}

fn strokes(u: f32, v: f32) -> f32 {
    let (mut sum, mut all, mut share) = (0.0, 0.0, 1.0);
    for (k, (across, down)) in [(18, 5), (36, 9), (72, 19), (150, 40)].into_iter().enumerate() {
        sum += share * lattice(u.rem_euclid(1.0) * across as f32, v.rem_euclid(1.0) * down as f32, (across, down), 200 + k as u32);
        all += share;
        share *= 0.62;
    }
    sum / all
}

/// Height of the highest round top over a place, and a number for whose it is.
fn top(u: f32, v: f32) -> [f32; 2] {
    const ACROSS: i32 = 52;
    let (x, y) = (u * ACROSS as f32, v * ACROSS as f32);
    let mut best = [0.0, 0.0];
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (x.floor() as i32 + i, y.floor() as i32 + j);
            let pick = |seed| chance(hash(cx.rem_euclid(ACROSS), cy.rem_euclid(ACROSS), seed));
            let (dx, dy) = (x - cx as f32 - 0.15 - 0.7 * pick(5), y - cy as f32 - 0.15 - 0.7 * pick(6));
            let radius = 0.55 + 0.35 * pick(7);
            let rest = 1.0 - (dx * dx + dy * dy) / (radius * radius);
            let high = (0.65 + 0.35 * pick(8)) * rest.max(0.0).sqrt();
            if high > best[0] {
                best = [high, pick(9)];
            }
        }
    }
    best
}

#[test]
fn the_coast_has_the_northern_ground_grid() {
    let sizes = Sizes::of(&guns_world::maps::PACIFIC, false);
    assert_eq!(sizes.kinds, sizes.land / 2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_world::maps::ALASKA;

    /// The outlook place by place, as it reads.
    fn slowly(h: &[u16], map: &Map) -> Vec<[f32; 2]> {
        let step = map.height_step as f32;
        let n = OUTLOOK;
        let at = |i: usize, j: usize| h[j * n + i] as f32 * step;
        let near = |v: usize, d: isize| v.saturating_add_signed(d).min(n - 1);
        let lowest_across = grid(n, |i, j| (-8..=8).map(|d| at(near(i, d), j)).fold(f32::MAX, f32::min));
        let lowest = grid(n, |i, j| (-8..=8).map(|d| lowest_across[near(j, d) * n + i]).fold(f32::MAX, f32::min));
        let bell: Vec<(isize, f32)> = (-10..=10).map(|d| (d, (-(d * d) as f32 / 40.0).exp())).collect();
        let whole: f32 = bell.iter().map(|b| b.1).sum();
        let soft_across = grid(n, |i, j| bell.iter().map(|(d, w)| lowest[j * n + near(i, *d)] * w).sum::<f32>() / whole);
        let floor = grid(n, |i, j| bell.iter().map(|(d, w)| soft_across[near(j, *d) * n + i] * w).sum::<f32>() / whole);
        let ways: Vec<(f32, f32)> = (0..12).map(|a| (a as f32 * core::f32::consts::TAU / 12.0 + 0.13).sin_cos()).collect();
        grid(n, |i, j| {
            let here = at(i, j) + 2.0;
            let mut seen = 0.0;
            for (north, east) in &ways {
                let (mut steepest, mut d) = (0f32, 1.0f32);
                for _ in 0..10 {
                    let (x, y) = (i as f32 + east * d, j as f32 + north * d);
                    if x < 0.0 || y < 0.0 || x > (n - 1) as f32 || y > (n - 1) as f32 {
                        break;
                    }
                    steepest = steepest.max((at(x as usize, y as usize) - here) / (d * 120.0));
                    d *= 1.55;
                }
                seen += 1.0 - steepest / (1.0 + steepest * steepest).sqrt();
            }
            [(seen / 12.0).powf(1.25), floor[j * n + i]]
        })
    }

    #[test]
    fn the_outlook_row_by_row_is_the_outlook_place_by_place() {
        // Hills of every size, a plain, a cliff along one edge and a peak in a corner.
        let h: Vec<u16> = (0..OUTLOOK * OUTLOOK).map(|k| {
            let (i, j) = (k % OUTLOOK, k / OUTLOOK);
            let rough = (hash(i as i32, j as i32, 5) % 90) as f32 + 9_000.0 * cloudy(i as f32 / 90.0, j as f32 / 90.0, 900, 3, 4);
            if i + j < 9 { 40_000 } else if i > 1_000 { 15_000 } else if j > 900 { 700 } else { rough as u16 }
        }).collect();
        let (quick, slow) = (outlook(&h, &ALASKA), slowly(&h, &ALASKA));
        let different = quick.iter().zip(&slow).filter(|(a, b)| a != b).count();
        assert_eq!(different, 0);
    }

    #[test]
    fn tree_color_mips_preserve_coverage_across_sizes() {
        // Fine 1-pixel spruce needles in tile (0,0): plain averaging drops coverage sharply,
        // while coverage-preserving rescaling keeps 4-sample pass rate steady across mips.
        let side = 128;
        let mut base = vec![[30, 60, 35, 0]; side * side];
        for y in 4..28 {
            for x in 4..28 {
                if (x + y * 3) % 3 == 0 {
                    base[y * side + x] = [60, 110, 65, 255];
                }
            }
        }
        let levels = tree_color_mips(base, side);
        let t0 = tile_coverages(&levels[0].1, levels[0].0, 3, &atlas_regions(levels[0].0))[0];
        for (n, texels) in &levels[1..=3] {
            let tk = tile_coverages(texels, *n, 3, &atlas_regions(*n))[0];
            assert!((tk - t0).abs() < 0.04, "mip {n}: coverage {tk:.3} drifted from {t0:.3}");
        }
    }

    #[test]
    fn packed_impostor_mips_keep_coverage_at_every_level() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        let kit = super::super::kit::Kit::read(&file, true).unwrap();
        let levels = tree_color_mips(kit.sheets.color.texels, kit.sheets.color.width as usize);
        let t0 = tile_coverages(&levels[0].1, levels[0].0, 3, &atlas_regions(levels[0].0));
        for (lvl, (n, texels)) in levels.iter().enumerate() {
            if *n < 32 { continue; }
            let tk = tile_coverages(texels, *n, 3, &atlas_regions(*n));
            assert!(tk[8] > t0[8] * 0.70, "mip {lvl} ({n}): white impostor dropped to {:.3} vs {:.3}", tk[8], t0[8]);
            assert!(tk[16] > t0[16] * 0.70, "mip {lvl} ({n}): black impostor dropped to {:.3} vs {:.3}", tk[16], t0[16]);
        }
    }
}
