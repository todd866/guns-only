//! Which squares of land to draw, and how finely. A tree of squares covers the whole map; near the
//! eye it is followed down to 30 m between points, and each step out doubles that.

use guns_core::V3;
use guns_world::{FAR_HALF, Ground, NEAR_HALF, NEAR_NODES, NEAR_SPACING};

use super::plants::Soil;
use crate::Camera;

/// Level 8 is the whole map in one square.
const LEVELS: usize = 9;
/// A node is drawn as four patches of this many cells to a side.
pub const CELLS: usize = 32;
const BLOCKS: usize = 256;
/// Curvature starts here. Nearer, the picture and the simulation agree exactly. Keep in step with
/// `fallen` in land.wgsl.
const LEVEL_REACH: f64 = 12_000.0;
const EARTH_DIAMETER: f64 = 12_742_000.0;

/// How much is worked out for each pixel of a patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Near,
    Middle,
    Far,
}

/// Metres from the eye at which the near and the middle tier's own details have faded out. Keep in
/// step with ground.wgsl.
pub const NEAR_ENDS: f64 = 1_100.0;
pub const MIDDLE_ENDS: f64 = 9_000.0;

/// Patches to a side of the near square, at the finest level.
const SIDE: usize = NEAR_NODES / CELLS;
/// The tide and its ice thin out to nothing at 12 m, and the snow and rock of the mountains begin at 610 m. Coarser copies
/// stray a little from the true height.
const TIDE: f64 = 12.5;
const MOUNTAINS: f64 = 605.0;
/// A share of water, of 255, that the shader shows as dry land: it needs nearly half, and from far off this much is not seen.
const DAMP: u8 = 28;
/// An open bed of gravel, of 255, from which the shader may make a river. It does from 102.
const BED: i32 = 76;

/// A patch in view.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub tier: Tier,
    /// Nothing is there that only some places have: see [`plain`].
    pub plain: bool,
    pub patch: Patch,
}

impl Seen {
    /// Which of the ground's programs draws it: one without and one with the rare things near by and further out, and one for
    /// all that is far away.
    pub fn program(&self) -> usize {
        match (self.tier, self.plain) {
            (Tier::Near, true) => 0,
            (Tier::Near, false) => 1,
            (Tier::Middle, true) => 2,
            (Tier::Middle, false) => 3,
            (Tier::Far, _) => 4,
        }
    }
}

/// Whether nothing but plain country lies in each patch of the near square, for the patches of each level from the finest: none
/// of what ground.wgsl leaves out where it is `PLAIN`. `rare` holds the corners of what only some places have.
fn plain(ground: &Ground, soil: &Soil, rare: &[[f64; 4]]) -> Vec<Vec<bool>> {
    let kinds = &soil.kinds;
    let across = kinds.len().isqrt();
    let each = across / SIDE;
    if each == 0 { return Vec::new(); }
    let covered = soil.cover.len().isqrt();
    // Whether the tide may come to this node. The shader blends this with its neighbours.
    let wet = |column: usize, row: usize| {
        let near = |v: usize, side: usize| (v.saturating_sub(2) * side / NEAR_NODES)..=((v + 2).min(NEAR_NODES - 1) * side / NEAR_NODES);
        near(row, covered).any(|j| near(column, covered).any(|i| {
            let [_, _, water, bare] = soil.cover[j * covered + i];
            let [ice, mud, town, _] = kinds[j * across / covered * across + i * across / covered];
            water > DAMP || i32::from(bare) - i32::from(ice) - i32::from(mud) - i32::from(town) > BED
        }))
    };
    let size = CELLS as f64 * NEAR_SPACING;
    let mut iced = vec![false; SIDE * SIDE];
    guns_world::work::rows(&mut iced, SIDE, |row, out| {
        for (column, o) in out.iter_mut().enumerate() {
            *o = (row * each..(row + 1) * each).any(|j| kinds[j * across + column * each..][..each].iter().any(|k| k[0] > 0));
        }
    });
    // The shader asks how much ice is about in a copy a sixteenth as fine, and blends its neighbours.
    let about = (24.0 / each as f64).ceil() as usize;
    let step = ground.map().height_step;
    let [low, high] = [TIDE, MOUNTAINS].map(|h| (h / step) as u16);
    let mut first = vec![false; SIDE * SIDE];
    guns_world::work::rows(&mut first, SIDE, |row, out| {
        for (column, o) in out.iter_mut().enumerate() {
            // The rim of the near square is blended with the far map.
            if row.min(column) == 0 || row.max(column) == SIDE - 1 { continue; }
            let around = |v: usize| v.saturating_sub(about)..=(v + about).min(SIDE - 1);
            if around(row).any(|j| around(column).any(|i| iced[j * SIDE + i])) { continue; }
            let [x, z] = [column, row].map(|v| v as f64 * size - NEAR_HALF);
            if rare.iter().any(|[x0, z0, x1, z1]| *x1 > x && *x0 < x + size && *z1 > z && *z0 < z + size) { continue; }
            *o = (row * CELLS..=(row + 1) * CELLS).all(|j| {
                let first = column * CELLS;
                ground.near[j * NEAR_NODES + first..][..=CELLS].iter().enumerate().all(|(i, h)| *h <= high && (*h > low || !wet(first + i, j)))
            });
        }
    });
    let mut levels = vec![first];
    while levels.len() < 5 {
        let n = SIDE >> (levels.len() - 1);
        let a = &levels[levels.len() - 1];
        let next = (0..n * n / 4).map(|k| {
            let (x, y) = (k % (n / 2) * 2, k / (n / 2) * 2);
            a[y * n + x] && a[y * n + x + 1] && a[(y + 1) * n + x] && a[(y + 1) * n + x + 1]
        }).collect();
        levels.push(next);
    }
    levels
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Patch {
    /// South-west corner relative to the eye: east, north. Then metres between points, and level.
    corner: [f32; 2],
    spacing: f32,
    level: f32,
    /// The corner's place in the grid of this level, near or far.
    node: [f32; 2],
    /// Metres from the eye over which points move to where the next level has them.
    settle: [f32; 2],
}

struct Box3 {
    low: V3,
    high: V3,
}

/// The lowest and highest ground in every square of the tree.
pub struct Squares {
    levels: Vec<Vec<[f32; 2]>>,
    /// Which patches of the near square are plain country, by level.
    plain: Vec<Vec<bool>>,
    /// Each level is fine enough out to this many times the distance between its points.
    fineness: f64,
}

impl Squares {
    pub fn new(ground: &Ground, soil: &Soil, rare: &[[f64; 4]], fineness: f64) -> Squares {
        let mut first = vec![[0f32; 2]; BLOCKS * BLOCKS];
        guns_world::work::rows(&mut first, BLOCKS, |row, out| {
            for (column, o) in out.iter_mut().enumerate() {
                let (low, high) = ground.block_range(column, row);
                // Coarser copies stray a little from the true height.
                *o = [low as f32 - 5.0, high as f32 + 40.0];
            }
        });
        let mut levels = vec![first];
        while levels.len() < LEVELS {
            let n = BLOCKS >> (levels.len() - 1);
            let a = levels.last().expect("starts with one");
            let next = (0..n * n / 4)
                .map(|k| {
                    let (x, y) = (k % (n / 2) * 2, k / (n / 2) * 2);
                    [y * n + x, y * n + x + 1, (y + 1) * n + x, (y + 1) * n + x + 1]
                        .iter()
                        .fold([f32::MAX, f32::MIN], |r, i| [r[0].min(a[*i][0]), r[1].max(a[*i][1])])
                })
                .collect();
            levels.push(next);
        }
        Squares { levels, plain: plain(ground, soil, rare), fineness }
    }

    /// Patches in view, the nearest first.
    pub fn in_view(&self, camera: &Camera, aspect: f64) -> Vec<Seen> {
        let mut walk = Walk { squares: self, view: View::new(camera, aspect), out: Vec::with_capacity(256) };
        walk.visit(LEVELS - 1, 0, 0);
        walk.out.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tier = |d: f64| match d {
            d if d < NEAR_ENDS => Tier::Near,
            d if d < MIDDLE_ENDS => Tier::Middle,
            _ => Tier::Far,
        };
        walk.out.into_iter().map(|(d, plain, patch)| Seen { tier: tier(d), plain, patch }).collect()
    }

    /// Whether the patch of this level that holds the node `at` is plain country. Nodes count from the near square's corner.
    pub(super) fn is_plain(&self, level: usize, at: [usize; 2]) -> bool {
        let side = SIDE >> level;
        let [column, row] = at.map(|v| v / CELLS);
        column < side && row < side && self.plain.get(level).is_some_and(|p| p[row * side + column])
    }

    /// Metres from the eye within which a level is fine enough.
    fn reach(&self, level: usize) -> f64 {
        self.fineness * NEAR_SPACING * (1u32 << level) as f64
    }

    fn bounds(&self, level: usize, column: usize, row: usize) -> Box3 {
        let size = node_size(level);
        let [low, high] = self.levels[level][row * (BLOCKS >> level) + column];
        let corner = |c: usize, r: usize, y: f32| V3 { x: c as f64 * size - FAR_HALF, y: y as f64, z: r as f64 * size - FAR_HALF };
        Box3 { low: corner(column, row, low), high: corner(column + 1, row + 1, high) }
    }
}

fn node_size(level: usize) -> f64 {
    2.0 * FAR_HALF / (BLOCKS >> level) as f64
}

/// What the camera can see, for whole boxes and for round things.
pub struct View {
    pub eye: V3,
    /// Inward normals of the four sides.
    pub sides: [V3; 4],
}

impl View {
    pub fn new(camera: &Camera, aspect: f64) -> View {
        let ty = guns_core::math::tan(camera.fov_y * 0.5);
        let tx = ty * aspect;
        let (r, u, f) = (camera.att.right(), camera.att.up(), camera.att.forward());
        View { eye: camera.eye, sides: [(f * tx - r).unit(), (f * tx + r).unit(), (f * ty - u).unit(), (f * ty + u).unit()] }
    }

    pub fn holds(&self, centre: V3, radius: f64) -> bool {
        self.sides.iter().all(|n| n.dot(centre - self.eye) > -radius)
    }

    fn distance(&self, b: &Box3) -> f64 {
        let gap = |low: f64, high: f64, at: f64| (low - at).max(at - high).max(0.0);
        let (x, y, z) = (gap(b.low.x, b.high.x, self.eye.x), gap(b.low.y, b.high.y, self.eye.y), gap(b.low.z, b.high.z, self.eye.z));
        (x * x + y * y + z * z).sqrt()
    }

    fn sees(&self, b: &Box3) -> bool {
        // Far land sinks below the level of the map.
        let farthest = self.distance(b) + 1.5 * (b.high.x - b.low.x);
        let sunk = (farthest - LEVEL_REACH).max(0.0).powi(2) / EARTH_DIAMETER;
        let low = b.low.y - sunk;
        self.sides.iter().all(|n| {
            let farthest_in = |low: f64, high: f64, n: f64| if n > 0.0 { high } else { low };
            let p = V3 { x: farthest_in(b.low.x, b.high.x, n.x), y: farthest_in(low, b.high.y, n.y), z: farthest_in(b.low.z, b.high.z, n.z) };
            n.dot(p - self.eye) > -1.0
        })
    }
}

struct Walk<'a> {
    squares: &'a Squares,
    view: View,
    out: Vec<(f64, bool, Patch)>,
}

impl Walk<'_> {
    /// Returns false when this square is too far away to need its own level, so the parent draws it.
    fn visit(&mut self, level: usize, column: usize, row: usize) -> bool {
        let b = self.squares.bounds(level, column, row);
        let away = self.view.distance(&b);
        if away > self.squares.reach(level) && level < LEVELS - 1 {
            return false;
        }
        if !self.view.sees(&b) {
            return true;
        }
        // Fine heights exist only in the near square.
        let fine = b.low.x >= -NEAR_HALF && b.high.x <= NEAR_HALF && b.low.z >= -NEAR_HALF && b.high.z <= NEAR_HALF;
        if level == 0 || (level <= 4 && !fine) || away > self.squares.reach(level - 1) {
            (0..4).for_each(|q| self.draw(level, column, row, q));
            return true;
        }
        for quarter in 0..4 {
            if !self.visit(level - 1, 2 * column + (quarter & 1), 2 * row + (quarter >> 1)) {
                self.draw(level, column, row, quarter);
            }
        }
        true
    }

    fn draw(&mut self, level: usize, column: usize, row: usize, quarter: usize) {
        let spacing = NEAR_SPACING * (1u32 << level) as f64;
        let (i, j) = ((2 * column + (quarter & 1)) * CELLS, (2 * row + (quarter >> 1)) * CELLS);
        let half = node_size(level) * 0.5;
        let whole = self.squares.bounds(level, column, row);
        let low = V3 { x: i as f64 * spacing - FAR_HALF, y: whole.low.y, z: j as f64 * spacing - FAR_HALF };
        let b = Box3 { low, high: V3 { x: low.x + half, y: whole.high.y, z: low.z + half } };
        if !self.view.sees(&b) {
            return;
        }
        // Levels below 4 count from the near square's corner, the others from the map's.
        let first = if level < 4 { ((FAR_HALF - NEAR_HALF) / spacing) as usize } else { 0 };
        let inner = if level == 0 { 0.0 } else { self.squares.reach(level - 1) };
        let settle = if level == LEVELS - 1 { [1e9, 2e9] } else { [0.70, 0.97].map(|k| (inner + (self.squares.reach(level) - inner) * k) as f32) };
        let near = ((FAR_HALF - NEAR_HALF) / spacing) as usize;
        let plain = i.min(j) >= near && self.squares.is_plain(level, [i - near, j - near]);
        self.out.push((
            self.view.distance(&b),
            plain,
            Patch {
                corner: [(low.x - self.view.eye.x) as f32, (low.z - self.view.eye.z) as f32],
                spacing: spacing as f32,
                level: level as f32,
                node: [(i - first) as f32, (j - first) as f32],
                settle,
            },
        ));
    }
}

/// A square of cells with a skirt hanging from its rim, which hides the hairline gaps between
/// patches of different levels.
pub fn indices() -> Vec<u16> {
    let side = CELLS as u16 + 1;
    let mut v = Vec::new();
    for z in 0..side - 1 {
        for x in 0..side - 1 {
            let a = z * side + x;
            v.extend([a, a + side, a + 1, a + 1, a + side, a + side + 1]);
        }
    }
    for edge in 0..4 {
        for k in 0..side - 1 {
            let top = |j: u16| match edge {
                0 => j,
                1 => (side - 1) * side + j,
                2 => j * side,
                _ => j * side + side - 1,
            };
            let hem = |j: u16| side * side + edge * side + j;
            v.extend([top(k), hem(k), top(k + 1), top(k + 1), hem(k), hem(k + 1)]);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Quat, units::deg, v3};

    fn flat(fineness: f64) -> Squares {
        Squares { fineness, plain: Vec::new(), levels: (0..LEVELS).map(|l| vec![[100.0, 300.0]; (BLOCKS >> l) * (BLOCKS >> l)]).collect() }
    }

    /// Every bit of ground in front of the camera is covered once.
    #[test]
    fn patches_tile_the_view() {
        for (height, pitch, fineness) in [(400.0, -3.0, 128.0), (3000.0, -10.0, 90.0), (9000.0, -40.0, 128.0)] {
            let camera = Camera { eye: v3(18_000.0, height, 46_000.0), att: Quat::from_heading_pitch_bank(deg(215.0), deg(pitch), 0.3), fov_y: deg(60.0), near: 0.1 };
            let patches = flat(fineness).in_view(&camera, 16.0 / 9.0);
            assert!((20..400).contains(&patches.len()), "{}", patches.len());
            let view = View::new(&camera, 16.0 / 9.0);
            for i in 0..4000 {
                let (away, turn) = (30.0 * 1.0022f64.powi(i), i as f64 * 2.399);
                let p = v3(camera.eye.x + away * turn.sin(), 200.0, camera.eye.z + away * turn.cos());
                if p.x.abs().max(p.z.abs()) >= FAR_HALF || !view.holds(p, 0.0) {
                    continue;
                }
                let (x, z) = ((p.x - camera.eye.x) as f32, (p.z - camera.eye.z) as f32);
                let over = patches.iter().map(|s| &s.patch).filter(|q| {
                    let size = q.spacing * CELLS as f32;
                    (q.corner[0]..q.corner[0] + size).contains(&x) && (q.corner[1]..q.corner[1] + size).contains(&z)
                });
                assert_eq!(over.count(), 1, "{away} m away");
            }
        }
    }
}
