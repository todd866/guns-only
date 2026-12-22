//! What is worked out once from the terrain pack, so that no frame has to: slopes, soft edges for
//! every kind of cover, how much sky each place sees, and the patterns that break up flat colour.

use guns_world::{Ground, Layer, NEAR_NODES, Pack, PackError, pack::cover, work};

/// A picture and its smaller copies, largest first. Each entry is one side in texels, and the texels.
pub type Copies<T> = Vec<(usize, Vec<T>)>;

pub struct Baked {
    /// Heights in the ground's own steps: the near grid's five sizes and the far grid's five.
    pub near_heights: Copies<u16>,
    pub far_heights: Copies<u16>,
    /// Climb to the east, climb to the north, greenness, brightness.
    pub near: Copies<[u8; 4]>,
    /// Share of forest, old field, water and bare gravel.
    pub cover: Copies<[u8; 4]>,
    /// The horizon ring: climb to the east, climb to the north, forest, old field.
    pub far: Copies<[u8; 4]>,
    /// Water in the horizon ring, for each far node, 0..1.
    pub far_water: Vec<f32>,
    /// Every 120 m: share of the sky in view, and the height of the valley floor near by, metres.
    pub outlook: Vec<[f32; 2]>,
}

pub const OUTLOOK: usize = 1024;
pub const FAR: usize = 2048;

impl Baked {
    pub fn new(pack: &Pack<'_>, ground: &Ground) -> Result<Baked, PackError> {
        let mut near_heights = vec![(NEAR_NODES, ground.near.clone())];
        near_heights.extend(coarser_near_heights(pack)?);
        let far_heights = far_heights(ground);
        let (near, cover) = (near_land(pack, ground)?, cover_land(pack)?);
        let (far, far_water) = far_land(pack, ground)?;
        let outlook = outlook(&near_heights[2].1);
        Ok(Baked { near_heights, far_heights, near, cover, far, far_water, outlook })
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

pub fn near_land(pack: &Pack<'_>, ground: &Ground) -> Result<Copies<[u8; 4]>, PackError> {
    let tint = pack.plain(Layer::Tint, 0, NEAR_NODES)?;
    let whole = grid(NEAR_NODES, |i, j| {
        let [e, n] = climb(&ground.near, NEAR_NODES, guns_world::NEAR_SPACING as f32, i, j);
        let t = tint[j * NEAR_NODES + i];
        [coded(e, dither(i, j, 0)), coded(n, dither(i, j, 1)), (t & 15) * 17, (t >> 4) * 17]
    });
    Ok(shrink(whole, NEAR_NODES, average_with_slopes))
}

pub fn cover_land(pack: &Pack<'_>) -> Result<Copies<[u8; 4]>, PackError> {
    Ok(shrink(cover_shares(pack.plain(Layer::Cover, 0, 2 * NEAR_NODES)?), NEAR_NODES, average))
}

/// The horizon ring, and the water in it.
pub fn far_land(pack: &Pack<'_>, ground: &Ground) -> Result<(Copies<[u8; 4]>, Vec<f32>), PackError> {
    let shares = pack.plain(Layer::FarCover, 0, FAR)?;
    let whole = grid(FAR, |i, j| {
        let [e, n] = climb(&ground.far, guns_world::FAR_NODES, guns_world::FAR_SPACING as f32, i / 2, j / 2);
        let s = shares[j * FAR + i];
        [coded(e, dither(i, j, 0)), coded(n, dither(i, j, 1)), (s & 15) * 17, (s >> 4) * 17]
    });
    let water = pack.plain(Layer::FarWater, 0, FAR)?;
    let far_water = grid(FAR / 2, |i, j| {
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| water[(2 * j + b) * FAR + 2 * i + a] as f32).sum::<f32>() / 1020.0
    });
    Ok((shrink(whole, FAR, average_with_slopes), far_water))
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

/// Climb east and north at the middle of a cell, which is where the texel that holds it is centred.
fn climb(h: &[u16], side: usize, spacing: f32, i: usize, j: usize) -> [f32; 2] {
    let at = |i: usize, j: usize| h[j.min(side - 1) * side + i.min(side - 1)] as f32 * guns_world::HEIGHT_STEP as f32;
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
                cover::BARE => c[3] += 63,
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

/// How much sky a place sees, from twelve bearings, and how low the land near it goes.
pub fn outlook(h: &[u16]) -> Vec<[f32; 2]> {
    let n = OUTLOOK;
    let at = |i: usize, j: usize| h[j * n + i] as f32 * guns_world::HEIGHT_STEP as f32;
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
