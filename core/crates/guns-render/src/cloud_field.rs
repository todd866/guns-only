//! Where the cumulus stand and what shape they are, grown from a seed.
//!
//! The field is a square tile that repeats without a seam. Clouds line up in streets along the
//! wind, in clusters with open air between them, as they do over warm land. Each one is a crowd of
//! rising turrets, and each turret a pile of puffs of many sizes. The whole surface is then dented
//! unevenly, so that no puff reads as a ball. Finer billows are carved by the shader.
//!
//! What the graphics card gets is distance: how far each point is from the nearest cloud. Distance
//! survives coarse sampling far better than density does, and it lets a sight line cross clear air
//! in a few long strides.
//!
//! The layout must be the same on every machine, so everything that decides it goes through
//! `guns_core::math`, and each cluster draws from a random stream of its own.

use guns_core::{
    Rng,
    math::{self, TAU},
};

use crate::{Quality, Weather};

/// Metres before the field repeats.
pub const TILE: f32 = 49_152.0;
/// Heights the field covers, and the level every base sits at, metres.
pub const FLOOR: f32 = 1_440.0;
pub const CEILING: f32 = 5_280.0;
pub const BASE: f32 = 1_500.0;
/// Distances stored run from this deep inside a cloud to this far outside it, metres.
pub const REACH: f32 = 320.0;
/// The coarse grid says how far it is safe to stride. A step of its bytes is this many metres.
pub const STRIDE: f32 = 32.0;
pub const ROOM_ACROSS: usize = 256;
pub const ROOM_UP: usize = 32;

/// Streets run two tiles along for one across, so a street passes through every part of the tile
/// before it repeats, more than a hundred kilometres on.
const ALONG: [f32; 2] = [0.894_427_2, 0.447_213_6];
const STREET: f32 = TILE * 2.236_068;
/// Streets stand some five and a half kilometres apart: two or three times the depth of the air the
/// sun has stirred.
const STREETS: usize = 4;
/// Clouds with less body than this are gone before anyone sees them.
const SMALLEST: f32 = 520.0;

/// A ball of cloud. `at` is east, north and up in metres, in the field's own axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puff {
    pub at: [f32; 3],
    pub radius: f32,
}

/// Sample counts of the fine grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub across: usize,
    pub up: usize,
}

impl Grid {
    pub const TV: Grid = Grid { across: 512, up: 64 };
    pub const MAC: Grid = Grid { across: 768, up: 96 };

    pub fn of(quality: Quality) -> Grid {
        if quality.detail > 0 { Grid::MAC } else { Grid::TV }
    }

    fn cell(self) -> [f32; 3] {
        let across = TILE / self.across as f32;
        [across, across, (CEILING - FLOOR) / self.up as f32]
    }
}

pub struct CloudField {
    /// The weather it was grown for.
    pub weather: Weather,
    pub grid: Grid,
    /// Signed distance to the nearest cloud, -REACH..REACH in 0..255. East fastest, then north, then up.
    pub hull: Vec<u8>,
    /// Clear distance around each cell of the coarse grid, in units of STRIDE.
    pub room: Vec<u8>,
    /// Height of the tallest top.
    pub top: f32,
}

impl CloudField {
    /// Only these two inputs affect plant(), hull() and room(). Wind
    /// rotates the existing field and visibility changes the air around it.
    pub fn matches(grown: Option<Weather>, sky: &Weather) -> bool {
        grown.is_some_and(|w| w.seed == sky.seed && w.cumulus == sky.cumulus)
    }

    /// Takes most of a second, so it belongs on another thread or behind a loading screen.
    pub fn grow(weather: &Weather, grid: Grid) -> CloudField {
        let puffs = plant(weather);
        let top = puffs.iter().map(|p| p.at[2] + p.radius).fold(BASE, f32::max);
        CloudField { weather: *weather, grid, hull: hull(&puffs, grid, weather.seed), room: room(&puffs), top }
    }
}

fn sin_cos(x: f32) -> (f32, f32) {
    let (s, c) = math::sin_cos(x as f64);
    (s as f32, c as f32)
}
fn exp(x: f32) -> f32 {
    math::exp(x as f64) as f32
}
fn pow(x: f32, y: f64) -> f32 {
    math::pow(x as f64, y) as f32
}

/// Every puff of every cloud in the tile.
pub fn plant(weather: &Weather) -> Vec<Puff> {
    let mut puffs = Vec::new();
    if weather.cumulus <= 0.0 {
        return puffs;
    }
    let mut rng = Rng::stream(weather.seed, "clouds", 0);
    let swell = Swell::new(&mut rng);
    // Clusters stand closer together, and more of the weak ones survive, as the cover grows.
    let gap = 4_100.0 * pow(0.3 / weather.cumulus.clamp(0.03, 0.6), 0.5);
    let places = (STREET / gap) as u32;
    for street in 0..STREETS {
        let wander = [rng.range(0.0, TAU) as f32, rng.range(0.0, TAU) as f32];
        for place in 0..places {
            let mut rng = Rng::stream(weather.seed, "cluster", (street as u64) << 32 | place as u64);
            let along = (place as f32 + rng.range(-0.3, 0.3) as f32) / places as f32;
            let turn = along * TAU as f32;
            let aside = 650.0 * sin_cos(turn * 3.0 + wander[0]).0 + 350.0 * sin_cos(turn * 11.0 + wander[1]).0 + 260.0 * rng.normal() as f32;
            let start = TILE / 2.236_068 * (street as f32 + 0.5) / STREETS as f32;
            let at = on_street(along * STREET, start + aside);
            // Between nothing and one and a half, and above one only where the land is hottest.
            let vigour = swell.at(at) + 1.1 * (weather.cumulus - 0.3);
            if vigour > 0.3 {
                cluster(&mut rng, &mut puffs, at, vigour);
            }
        }
    }
    puffs
}

/// A point this far along the wind and this far to its left.
fn on_street(along: f32, aside: f32) -> [f32; 2] {
    [ALONG[0] * along - ALONG[1] * aside, ALONG[1] * along + ALONG[0] * aside]
}

/// Ground that heats unevenly: a few broad waves that fit the tile.
struct Swell([[f32; 4]; 6]);

impl Swell {
    fn new(rng: &mut Rng) -> Swell {
        const WAVES: [[f32; 2]; 6] = [[1.0, 1.0], [2.0, -1.0], [1.0, -3.0], [3.0, 2.0], [-2.0, 5.0], [6.0, 3.0]];
        Swell(WAVES.map(|w| [w[0], w[1], rng.range(0.0, TAU) as f32, rng.range(0.7, 1.3) as f32 / 5.0]))
    }

    fn at(&self, p: [f32; 2]) -> f32 {
        let k = TAU as f32 / TILE;
        0.68 + self.0.iter().map(|w| w[3] * sin_cos((w[0] * p[0] + w[1] * p[1]) * k + w[2]).0).sum::<f32>()
    }
}

/// One large cloud with a few lesser ones leaning on it or trailing along the street.
fn cluster(rng: &mut Rng, puffs: &mut Vec<Puff>, at: [f32; 2], vigour: f32) {
    let radius = (820.0 * exp(0.35 * rng.normal() as f32) * (0.4 + 0.75 * vigour)).clamp(SMALLEST, 2_100.0);
    cloud(rng, puffs, at, radius, vigour);
    let friends = (vigour * 2.6 + rng.range(-0.8, 0.8) as f32).clamp(0.0, 5.0) as usize;
    let mut reach = [radius, radius];
    for i in 0..friends {
        let side = i % 2;
        let size = (radius * rng.range(0.4, 0.85) as f32).max(SMALLEST);
        let step = reach[side] + size * rng.range(0.45, 1.25) as f32;
        reach[side] = step + size * 0.8;
        let aside = radius * 0.55 * rng.signed() as f32;
        let along = if side == 0 { step } else { -step };
        let offset = on_street(along, aside);
        let strength = vigour * rng.range(0.45, 1.0) as f32;
        cloud(rng, puffs, [at[0] + offset[0], at[1] + offset[1]], size, strength);
    }
}

/// One cloud: a tall turret in the middle, lower ones crowding round it, and a broad low skirt that
/// gives it its flat base.
fn cloud(rng: &mut Rng, puffs: &mut Vec<Puff>, at: [f32; 2], radius: f32, vigour: f32) {
    // A few on the hottest ground keep climbing. Most run into warmer air and spread instead.
    let eager = radius * rng.range(0.75, 1.3) as f32;
    let tower = vigour > 0.95 && radius > 750.0 && rng.chance(0.15);
    // Fair-weather cloud is broader than it is tall.
    let height = if tower { eager * 1.45 } else { (1_750.0 * (1.0 - exp(-eager / 1_500.0))).min(0.8 * radius) };
    let height = height.clamp(240.0, CEILING - BASE - 180.0);
    // Out from the middle on an even spiral, stretched along the wind.
    let place = |rng: &mut Rng, i: usize, of: usize, reach: f32| {
        let out = if i == 0 { 0.0 } else { ((i as f32 + rng.range(-0.4, 0.4) as f32) / of as f32).sqrt() * reach };
        let (sin, cos) = sin_cos(i as f32 * 2.4 + rng.range(-0.6, 0.6) as f32);
        let offset = on_street(out * cos * 1.35 * radius, out * sin * 0.8 * radius);
        (out, [at[0] + offset[0], at[1] + offset[1]])
    };
    let skirt = 5 + (radius / 90.0) as usize;
    for i in 0..skirt {
        let (out, foot) = place(rng, i, skirt, 1.05);
        let size = (radius * rng.range(0.28, 0.5) as f32 * (1.15 - 0.5 * out)).max(210.0);
        puffs.push(Puff { at: [foot[0], foot[1], BASE + size * rng.range(-0.1, 0.35) as f32], radius: size });
    }
    // The top leans downwind.
    let lean = [ALONG[0] * 0.25, ALONG[1] * 0.25];
    let turrets = 2 + (radius / 170.0).min(12.0) as usize;
    for i in 0..turrets {
        let (out, foot) = place(rng, i, turrets, 0.95);
        let top = height * (1.0 - 0.6 * pow(out, 1.6)) * if i == 0 { 1.0 } else { rng.range(0.5, 1.0) as f32 };
        let width = (radius * (0.48 - 0.19 * out) * rng.range(0.7, 1.3) as f32).max(170.0);
        turret(rng, puffs, foot, top.max(width * 0.7), width, lean);
    }
}

fn turret(rng: &mut Rng, puffs: &mut Vec<Puff>, foot: [f32; 2], top: f32, width: f32, lean: [f32; 2]) {
    let mut up = width * 0.15;
    loop {
        let share = (up / top).min(1.0);
        // Widest a little below the crown, as a rising bubble is.
        let radius = width * (0.95 - 0.38 * share * share) * rng.range(0.8, 1.15) as f32;
        let last = up + radius >= top;
        let up_here = if last { (top - radius).max(radius * 0.2) } else { up };
        let sway = radius * 0.36;
        let at = [
            foot[0] + lean[0] * up_here + sway * rng.signed() as f32,
            foot[1] + lean[1] * up_here + sway * rng.signed() as f32,
            BASE + up_here,
        ];
        puffs.push(Puff { at, radius });
        shoulders(rng, puffs, at, radius);
        if last {
            return;
        }
        up += radius * 0.8;
    }
}

/// Smaller puffs budding from the sides and crown of a larger one: a few big, most small.
fn shoulders(rng: &mut Rng, puffs: &mut Vec<Puff>, at: [f32; 3], radius: f32) {
    let count = 8;
    let spin = rng.range(0.0, TAU) as f32;
    for i in 0..count {
        let size = radius * (0.22 + 0.5 * pow(rng.unit() as f32, 1.8));
        let rise = 0.95 - 1.15 * (i as f32 + rng.unit() as f32) / count as f32;
        let across = (1.0 - rise * rise).max(0.0).sqrt();
        let (sin, cos) = sin_cos(spin + i as f32 * 2.4 + rng.range(-0.7, 0.7) as f32);
        let out = radius * rng.range(0.7, 0.98) as f32;
        if size > 95.0 {
            // The field has a lid, and a cloud that reached it would be sliced flat.
            let up = (at[2] + out * rise).min(CEILING - 80.0 - size);
            puffs.push(Puff { at: [at[0] + out * across * cos, at[1] + out * across * sin, up], radius: size });
        }
    }
}

/// Lowest of two distances, with the crease between them rounded over `CREASE` metres.
fn join(a: f32, b: f32) -> f32 {
    const CREASE: f32 = 70.0;
    let near = (CREASE - (a - b).abs()).max(0.0) / CREASE;
    a.min(b) - near * near * CREASE * 0.25
}

/// Deepest dent in the surface, metres.
const DENT: f32 = 130.0;

/// How far the surface is dented on one level of the grid, 0..DENT: smooth random numbers at two
/// sizes, both of which fit the tile.
fn dents(seed: u64, height: f32, across: usize) -> Vec<f32> {
    let mut out = vec![0.0; across * across];
    for (size, depth) in [(384.0f32, 0.65 * DENT), (192.0, 0.35 * DENT)] {
        let n = (TILE / size) as usize;
        let up = height / size;
        let level = |k: u64| -> Vec<f32> {
            let mut rng = Rng::stream(seed, "dents", (n as u64) << 32 | k);
            (0..n * n).map(|_| rng.unit() as f32).collect()
        };
        let ease = |f: f32| f * f * (3.0 - 2.0 * f);
        let (low, high, rise) = (level(up as u64), level(up as u64 + 1), ease(up.fract()));
        let plane: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + (b - a) * rise).collect();
        // The cell each sample falls in, the next one, and how far between them.
        let steps: Vec<(usize, usize, f32)> = (0..across)
            .map(|i| {
                let at = (i as f32 + 0.5) / across as f32 * n as f32;
                (at as usize, (at as usize + 1) % n, ease(at.fract()))
            })
            .collect();
        let mut line = vec![0.0; n];
        for (row, &(y0, y1, fy)) in out.chunks_mut(across).zip(&steps) {
            for (x, l) in line.iter_mut().enumerate() {
                *l = (plane[y0 * n + x] + (plane[y1 * n + x] - plane[y0 * n + x]) * fy) * depth;
            }
            for (d, &(x0, x1, fx)) in row.iter_mut().zip(&steps) {
                *d += line[x0] + (line[x1] - line[x0]) * fx;
            }
        }
    }
    out
}

/// One level at a time, so that it never needs more than a few megabytes beside the result.
fn hull(puffs: &[Puff], grid: Grid, seed: u64) -> Vec<u8> {
    let cell = grid.cell();
    let across = grid.across as i32;
    let mut out = Vec::with_capacity(grid.across * grid.across * grid.up);
    let mut far = vec![REACH; grid.across * grid.across];
    for z in 0..grid.up {
        far.fill(REACH);
        let height = (z as f32 + 0.5) * cell[2];
        for p in puffs {
            let reach = p.radius + REACH;
            let up = height - (p.at[2] - FLOOR);
            if up.abs() > reach {
                continue;
            }
            // Samples sit at the centres of cells.
            let first = |i: usize| ((p.at[i] - reach) / cell[i] - 0.5).ceil() as i32;
            let last = |i: usize| ((p.at[i] + reach) / cell[i] - 0.5).floor() as i32;
            let offset = |i: usize, k: i32| (k as f32 + 0.5) * cell[i] - p.at[i];
            for y in first(1)..=last(1) {
                let flat = up * up + offset(1, y) * offset(1, y);
                if flat > reach * reach {
                    continue;
                }
                let row = (y.rem_euclid(across) * across) as usize;
                for x in first(0)..=last(0) {
                    let aside = offset(0, x);
                    let d = (flat + aside * aside).sqrt() - p.radius;
                    if d < REACH {
                        let here = &mut far[row + x.rem_euclid(across) as usize];
                        *here = join(*here, d);
                    }
                }
            }
        }
        let dents = dents(seed, height, grid.across);
        out.extend(far.iter().zip(dents).map(|(d, dent)| (((d + dent) / REACH).clamp(-1.0, 1.0) * 127.5 + 127.5).round() as u8));
    }
    out
}

/// For each coarse cell, a distance every point in it can travel in any direction without meeting a
/// cloud.
fn room(puffs: &[Puff]) -> Vec<u8> {
    let n = ROOM_ACROSS as i32;
    let cell = [TILE / n as f32, TILE / n as f32, (CEILING - FLOOR) / ROOM_UP as f32];
    // Squared clear distance so far: nothing in cells a puff touches, and elsewhere the most a byte
    // can hold, beyond which there is no need to look.
    let farthest = (255.0 * STRIDE) * (255.0 * STRIDE);
    let mut clear = vec![farthest; ROOM_ACROSS * ROOM_ACROSS * ROOM_UP];
    for p in puffs {
        // Rounded creases swell a little past the puffs themselves.
        let reach = p.radius + 40.0;
        let at = [p.at[0], p.at[1], p.at[2] - FLOOR];
        let range = |i: usize| ((at[i] - reach) / cell[i]).floor() as i32..=((at[i] + reach) / cell[i]).floor() as i32;
        for z in range(2).filter(|z| (0..ROOM_UP as i32).contains(z)) {
            for y in range(1) {
                for x in range(0) {
                    clear[((z * n + y.rem_euclid(n)) * n + x.rem_euclid(n)) as usize] = 0.0;
                }
            }
        }
    }
    // Spread along one axis at a time. Between cells i apart there are i - 1 whole cells of clear air.
    for (axis, stride, len) in [(0, 1, ROOM_ACROSS), (1, ROOM_ACROSS, ROOM_ACROSS), (2, ROOM_ACROSS * ROOM_ACROSS, ROOM_UP)] {
        let mut line = vec![0.0f32; len];
        for start in (0..clear.len()).filter(|i| i / stride % len == 0) {
            (0..len).for_each(|k| line[k] = clear[start + k * stride]);
            if line.iter().all(|l| *l == farthest) {
                continue;
            }
            for k in 0..len {
                // Look outward until even an empty cell there could not be nearer.
                let mut best = line[k];
                for apart in 1..=if axis == 2 { len - 1 } else { len / 2 } {
                    let gap = ((apart - 1) as f32 * cell[axis]).powi(2);
                    if gap >= best {
                        break;
                    }
                    let (a, b) = if axis == 2 {
                        (k.checked_sub(apart), (k + apart < len).then_some(k + apart))
                    } else {
                        (Some((k + len - apart) % len), Some((k + apart) % len))
                    };
                    for j in [a, b].into_iter().flatten() {
                        best = best.min(line[j] + gap);
                    }
                }
                clear[start + k * stride] = best;
            }
        }
    }
    clear.iter().map(|d| (d.sqrt() / STRIDE) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TimeOfDay;

    /// Coarse enough to grow in a moment.
    const SMALL: Grid = Grid { across: 256, up: 32 };

    fn noon() -> Weather {
        TimeOfDay::Noon.weather(7)
    }

    #[test]
    fn weather_can_move_and_obscure_the_same_clouds() {
        let a = noon();
        let b = Weather { visibility: 31000., cirrus: 0.8, wind: guns_core::v3(3.,0.,7.),
            blanket: Some([1200.,2100.]), ..a };
        assert_eq!(plant(&a),plant(&b));
        assert!(CloudField::matches(Some(a),&b));
        assert!(!CloudField::matches(None,&a));
        assert!(!CloudField::matches(Some(a),&Weather { seed: a.seed+1, ..a }));
        assert!(!CloudField::matches(Some(a),&Weather { cumulus: a.cumulus*0.35, ..a }));
    }

    fn wrapped(d: f32) -> f32 {
        (d + TILE * 1.5).rem_euclid(TILE) - TILE * 0.5
    }

    /// Distance from a point to the nearest puff, the slow way.
    fn slow(puffs: &[Puff], at: [f32; 3]) -> f32 {
        puffs
            .iter()
            .map(|p| (wrapped(p.at[0] - at[0]).powi(2) + wrapped(p.at[1] - at[1]).powi(2) + (p.at[2] - at[2]).powi(2)).sqrt() - p.radius)
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn the_seed_decides_everything() {
        assert_eq!(plant(&noon()), plant(&noon()));
        assert_ne!(plant(&noon()), plant(&Weather { seed: 8, ..noon() }));
        assert!(plant(&Weather { cumulus: 0.0, ..noon() }).is_empty());
    }

    /// Every machine must grow the same sky. If this changes on purpose, write down the new number.
    #[test]
    fn the_layout_is_the_same_everywhere() {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for n in plant(&noon()).iter().flat_map(|p| [p.at[0], p.at[1], p.at[2], p.radius]) {
            hash = (hash ^ n.to_bits() as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
        assert_eq!(hash, 0x8201_d79d_32dd_0705, "{hash:#x}");
    }

    #[test]
    fn tops_differ_and_stay_under_the_ceiling() {
        for seed in 1..6 {
            let puffs = plant(&Weather { seed, ..noon() });
            let tops = || puffs.iter().map(|p| p.at[2] + p.radius);
            assert!(tops().all(|t| t < CEILING - 60.0));
            let share = |over: f32| tops().filter(|t| *t > over).count() as f32 / puffs.len() as f32;
            assert!(share(2_000.0) > 0.2 && share(3_600.0) < 0.15, "seed {seed}: {} {}", share(2_000.0), share(3_600.0));
        }
    }

    #[test]
    fn cover_follows_the_weather() {
        let cover = |w: &Weather| {
            let f = CloudField::grow(w, SMALL);
            let floor = f.grid.across * f.grid.across;
            let shaded = (0..floor).filter(|i| (0..f.grid.up).any(|z| f.hull[z * floor + i] < 110)).count();
            shaded as f32 / floor as f32
        };
        let (few, many) = (cover(&Weather { cumulus: 0.12, ..noon() }), cover(&noon()));
        assert!((0.015..0.12).contains(&few), "{few}");
        assert!((0.12..0.35).contains(&many), "{many}");
    }

    #[test]
    fn stored_distance_is_true_and_never_too_long() {
        let puffs = plant(&noon());
        let f = CloudField::grow(&noon(), SMALL);
        let cell = SMALL.cell();
        let mut rng = Rng::new(3);
        for _ in 0..400 {
            let i = [rng.below(256) as usize, rng.below(256) as usize, rng.below(32) as usize];
            let at = [(i[0] as f32 + 0.5) * cell[0], (i[1] as f32 + 0.5) * cell[1], FLOOR + (i[2] as f32 + 0.5) * cell[2]];
            let truth = slow(&puffs, at);
            let kept = f.hull[(i[2] * 256 + i[1]) * 256 + i[0]] as f32 / 127.5 * REACH - REACH;
            assert!(kept <= (truth + DENT).clamp(-REACH, REACH) + 2.0, "{at:?}: {kept} but really {truth}");
            // Rounding creases can only bring the surface a little closer.
            assert!(truth < 0.0 || kept > truth.min(REACH) - 90.0, "{at:?}: {kept} but really {truth}");
            // This grid and the coarse one have the same cells.
            let room = f.room[(i[2] * ROOM_ACROSS + i[1]) * ROOM_ACROSS + i[0]] as f32 * STRIDE;
            assert!(room <= truth.max(0.0), "{at:?}: room {room} but really {truth}");
        }
    }
}
