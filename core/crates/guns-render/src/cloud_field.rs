//! Where the cumulus stand and what shape they are, grown from a seed.
//!
//! The field is a square tile that repeats without a seam. Clouds line up in streets along the
//! wind, thickly in some places and not at all in others, as they do over warm land. Each one is a
//! crowd of rising turrets, and each turret a pile of round puffs with smaller puffs on its
//! shoulders. Finer billows are carved by the shader.
//!
//! What the graphics card gets is distance: how far each point is from the nearest cloud. Distance
//! survives coarse sampling far better than density does, and it lets a sight line cross clear air
//! in a few long strides.

use guns_core::{Rng, math::TAU};

use crate::weather::Weather;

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
pub const ROOM_ACROSS: usize = 128;
pub const ROOM_UP: usize = 16;

/// Streets run two tiles along for one across, so a street passes through every part of the tile
/// before it repeats, more than a hundred kilometres on.
const ALONG: [f32; 2] = [0.894_427_2, 0.447_213_6];
const STREET: f32 = TILE * 2.236_068;
/// Distance between streets: about twice the depth of the air the sun has stirred.
const STREETS: usize = 5;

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

    fn cell(self) -> [f32; 3] {
        let across = TILE / self.across as f32;
        [across, across, (CEILING - FLOOR) / self.up as f32]
    }
}

pub struct CloudField {
    pub grid: Grid,
    /// Signed distance to the nearest cloud, -REACH..REACH in 0..255. East fastest, then north, then up.
    pub hull: Vec<u8>,
    /// Clear distance around each cell of the coarse grid, in units of STRIDE.
    pub room: Vec<u8>,
    /// Height of the tallest top.
    pub top: f32,
}

impl CloudField {
    pub fn grow(weather: &Weather, grid: Grid) -> CloudField {
        let puffs = plant(weather);
        let top = puffs.iter().map(|p| p.at[2] + p.radius).fold(BASE, f32::max);
        CloudField { grid, hull: hull(&puffs, grid), room: room(&puffs), top }
    }
}

/// Every puff of every cloud in the tile.
pub fn plant(weather: &Weather) -> Vec<Puff> {
    let mut rng = Rng::stream(weather.seed, "clouds", 0);
    let swell = Swell::new(&mut rng);
    let mut puffs = Vec::new();
    if weather.cumulus <= 0.0 {
        return puffs;
    }
    // Clouds stand closer together, and more of the weak ones survive, as the cover grows.
    let gap = 3_300.0 * (0.3 / weather.cumulus.clamp(0.03, 0.6)).powf(0.6);
    for street in 0..STREETS {
        let wander = [rng.range(0.0, TAU) as f32, rng.range(0.0, TAU) as f32];
        let mut along = rng.range(0.0, gap as f64) as f32;
        while along < STREET - gap * 0.3 {
            let turn = along / STREET * TAU as f32;
            let aside = 650.0 * (turn * 3.0 + wander[0]).sin() + 350.0 * (turn * 11.0 + wander[1]).sin() + 420.0 * rng.normal() as f32;
            let start = TILE / 2.236_068 * (street as f32 + 0.5) / STREETS as f32;
            let at = [ALONG[0] * along - ALONG[1] * (start + aside), ALONG[1] * along + ALONG[0] * (start + aside)];
            // Between nothing and one and a half, and above one only where the land is hottest.
            let vigour = swell.at(at) + 1.1 * (weather.cumulus - 0.3);
            if vigour > 0.25 {
                let radius = 960.0 * (0.45 * rng.normal() as f32).exp() * (0.35 + 0.75 * vigour);
                cloud(&mut rng, &mut puffs, at, radius.clamp(380.0, 2_300.0), vigour);
            }
            along += gap * rng.range(0.55, 1.5) as f32;
        }
    }
    puffs
}

/// Ground that heats unevenly: a few broad waves that fit the tile.
struct Swell([[f32; 4]; 5]);

impl Swell {
    fn new(rng: &mut Rng) -> Swell {
        const WAVES: [[f32; 2]; 5] = [[1.0, 1.0], [2.0, -1.0], [1.0, -3.0], [3.0, 2.0], [-2.0, 4.0]];
        Swell(WAVES.map(|w| [w[0], w[1], rng.range(0.0, TAU) as f32, rng.range(0.7, 1.3) as f32 / 5.0]))
    }

    fn at(&self, p: [f32; 2]) -> f32 {
        let k = TAU as f32 / TILE;
        0.72 + self.0.iter().map(|w| w[3] * ((w[0] * p[0] + w[1] * p[1]) * k + w[2]).sin()).sum::<f32>()
    }
}

/// One cloud: a tall turret in the middle, lower ones crowding round it, and a broad low skirt that
/// gives it its flat base.
fn cloud(rng: &mut Rng, puffs: &mut Vec<Puff>, at: [f32; 2], radius: f32, vigour: f32) {
    // A few on the hottest ground keep climbing. Most run into warmer air and spread instead.
    let eager = radius * rng.range(0.75, 1.3) as f32;
    let tower = vigour > 0.95 && radius > 750.0 && rng.chance(0.15);
    // Fair-weather cloud is broader than it is tall.
    let height = if tower { eager * 1.45 } else { (1_750.0 * (1.0 - (-eager / 1_500.0).exp())).min(0.8 * radius) };
    let height = height.clamp(240.0, CEILING - BASE - 180.0);
    // Out from the middle on an even spiral, stretched along the wind.
    let place = |rng: &mut Rng, i: usize, of: usize, reach: f32| {
        let out = if i == 0 { 0.0 } else { ((i as f32 + rng.range(-0.4, 0.4) as f32) / of as f32).sqrt() * reach };
        let turn = i as f32 * 2.4 + rng.range(-0.6, 0.6) as f32;
        let (e, n) = (out * turn.cos() * 1.3 * radius, out * turn.sin() * 0.85 * radius);
        (out, [at[0] + ALONG[0] * e - ALONG[1] * n, at[1] + ALONG[1] * e + ALONG[0] * n])
    };
    let skirt = 3 + (radius / 110.0) as usize;
    for i in 0..skirt {
        let (out, foot) = place(rng, i, skirt, 1.0);
        let size = (radius * rng.range(0.3, 0.46) as f32 * (1.15 - 0.45 * out)).max(130.0);
        puffs.push(Puff { at: [foot[0], foot[1], BASE + size * rng.range(-0.05, 0.4) as f32], radius: size });
    }
    // The top leans downwind.
    let lean = [ALONG[0] * 0.25, ALONG[1] * 0.25];
    let turrets = 2 + (radius / 170.0).min(12.0) as usize;
    for i in 0..turrets {
        let (out, foot) = place(rng, i, turrets, 0.95);
        let top = height * (1.0 - 0.6 * out.powf(1.6)) * if i == 0 { 1.0 } else { rng.range(0.55, 1.0) as f32 };
        let width = (radius * (0.46 - 0.18 * out) * rng.range(0.75, 1.25) as f32).max(125.0);
        turret(rng, puffs, foot, top.max(width * 0.7), width, lean);
    }
}

fn turret(rng: &mut Rng, puffs: &mut Vec<Puff>, foot: [f32; 2], top: f32, width: f32, lean: [f32; 2]) {
    let mut up = width * 0.15;
    loop {
        let share = (up / top).min(1.0);
        // Widest a little below the crown, as a rising bubble is.
        let radius = width * (0.95 - 0.38 * share * share) * rng.range(0.88, 1.1) as f32;
        let last = up + radius >= top;
        let up_here = if last { (top - radius).max(radius * 0.2) } else { up };
        let sway = radius * 0.28;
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

/// Smaller puffs budding from the sides and crown of a larger one.
fn shoulders(rng: &mut Rng, puffs: &mut Vec<Puff>, at: [f32; 3], radius: f32) {
    let count = 7;
    let spin = rng.range(0.0, TAU) as f32;
    for i in 0..count {
        let size = radius * rng.range(0.34, 0.58) as f32;
        if size < 85.0 {
            continue;
        }
        let rise = 0.95 - 1.15 * (i as f32 + 0.5) / count as f32;
        let across = (1.0 - rise * rise).max(0.0).sqrt();
        let turn = spin + i as f32 * 2.4 + rng.range(-0.3, 0.3) as f32;
        let out = radius * rng.range(0.74, 0.92) as f32;
        puffs.push(Puff { at: [at[0] + out * across * turn.cos(), at[1] + out * across * turn.sin(), at[2] + out * rise], radius: size });
    }
}

/// Lowest of two distances, with the crease between them rounded over `CREASE` metres.
fn join(a: f32, b: f32) -> f32 {
    const CREASE: f32 = 70.0;
    let near = (CREASE - (a - b).abs()).max(0.0) / CREASE;
    a.min(b) - near * near * CREASE * 0.25
}

fn hull(puffs: &[Puff], grid: Grid) -> Vec<u8> {
    let cell = grid.cell();
    let (across, up) = (grid.across as i32, grid.up as i32);
    let mut far = vec![REACH; grid.across * grid.across * grid.up];
    for p in puffs {
        let reach = p.radius + REACH;
        let at = [p.at[0], p.at[1], p.at[2] - FLOOR];
        // Samples sit at the centres of cells.
        let first = |i: usize| ((at[i] - reach) / cell[i] - 0.5).ceil() as i32;
        let last = |i: usize| ((at[i] + reach) / cell[i] - 0.5).floor() as i32;
        let offset = |i: usize, k: i32| (k as f32 + 0.5) * cell[i] - at[i];
        for z in first(2).max(0)..=last(2).min(up - 1) {
            for y in first(1)..=last(1) {
                let flat = offset(2, z).powi(2) + offset(1, y).powi(2);
                if flat > reach * reach {
                    continue;
                }
                let row = ((z * across + y.rem_euclid(across)) * across) as usize;
                for x in first(0)..=last(0) {
                    let d = (flat + offset(0, x).powi(2)).sqrt() - p.radius;
                    if d < REACH {
                        let here = &mut far[row + x.rem_euclid(across) as usize];
                        *here = join(*here, d);
                    }
                }
            }
        }
    }
    far.iter().map(|d| ((d / REACH).clamp(-1.0, 1.0) * 127.5 + 127.5).round() as u8).collect()
}

/// For each coarse cell, a distance every point in it can travel in any direction without meeting a
/// cloud.
fn room(puffs: &[Puff]) -> Vec<u8> {
    let n = ROOM_ACROSS as i32;
    let cell = [TILE / n as f32, TILE / n as f32, (CEILING - FLOOR) / ROOM_UP as f32];
    // Squared clear distance so far: nothing in cells a puff touches, unknown elsewhere.
    let mut clear = vec![f32::MAX; ROOM_ACROSS * ROOM_ACROSS * ROOM_UP];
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
            for k in 0..len {
                clear[start + k * stride] = (0..len)
                    .map(|j| {
                        let apart = j.abs_diff(k);
                        let apart = if axis == 2 { apart } else { apart.min(len - apart) };
                        line[j] + (apart.saturating_sub(1) as f32 * cell[axis]).powi(2)
                    })
                    .fold(f32::MAX, f32::min);
            }
        }
    }
    clear.iter().map(|d| (d.sqrt() / STRIDE).min(255.0) as u8).collect()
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

    #[test]
    fn tops_differ_and_stay_under_the_ceiling() {
        for seed in 1..6 {
            let puffs = plant(&Weather { seed, ..noon() });
            let tops = || puffs.iter().map(|p| p.at[2] + p.radius);
            assert!(tops().all(|t| t < CEILING - 60.0));
            let share = |over: f32| tops().filter(|t| *t > over).count() as f32 / puffs.len() as f32;
            assert!(share(2_000.0) > 0.3 && share(3_600.0) < 0.15, "seed {seed}: {} {}", share(2_000.0), share(3_600.0));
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
            assert!(kept <= truth.clamp(-REACH, REACH) + 2.0, "{at:?}: {kept} but really {truth}");
            // Rounding creases can only bring the surface a little closer.
            assert!(truth < 0.0 || kept > truth.min(REACH) - 90.0, "{at:?}: {kept} but really {truth}");
            let coarse = [i[0] / 2, i[1] / 2, i[2] / 2];
            let room = f.room[(coarse[2] * ROOM_ACROSS + coarse[1]) * ROOM_ACROSS + coarse[0]] as f32 * STRIDE;
            assert!(room <= truth.max(0.0), "{at:?}: room {room} but really {truth}");
        }
    }
}
