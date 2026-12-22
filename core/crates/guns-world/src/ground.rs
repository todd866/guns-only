//! How high the land is. Only additions, multiplications and square roots, which give the same bits
//! on every machine.

use guns_core::{V3, v3};

use crate::{FAR_HALF, FAR_NODES, FAR_SPACING, Layer, Map, NEAR_HALF, NEAR_NODES, NEAR_SPACING, Pack, PackError, work};

/// Fine cells to a side of the smallest square whose highest point is kept.
const BLOCK: usize = 64;

pub struct Ground {
    map: &'static Map,
    /// Metres in one step of a height.
    step: f64,
    /// Whole steps, south row first, west column first.
    pub near: Vec<u16>,
    pub far: Vec<u16>,
    /// The highest node touching each block of the far grid's square, near heights included.
    highest: Vec<u16>,
}

/// Blocks to a side of the whole far square. One block is 1.92 km.
const BLOCKS: usize = Ground::BLOCKS;
const BLOCK_SIZE: f64 = NEAR_SPACING * BLOCK as f64;

struct Cell<'a> {
    grid: &'a [u16],
    nodes: usize,
    spacing: f64,
    step: f64,
    column: usize,
    row: usize,
    /// How far across the cell, 0..1.
    east: f64,
    north: f64,
}

impl Ground {
    /// Blocks to a side of [`Ground::highest`].
    pub const BLOCKS: usize = 256;

    /// From arrays that [`Ground::into_parts`] once gave.
    pub fn from_parts(map: &'static Map, near: Vec<u16>, far: Vec<u16>, highest: Vec<u16>) -> Ground {
        Ground { map, step: map.height_step, near, far, highest }
    }
    /// The near grid, the far grid, and the highest ground in each block.
    pub fn into_parts(self) -> (Vec<u16>, Vec<u16>, Vec<u16>) {
        (self.near, self.far, self.highest)
    }
    pub fn highest(&self) -> &[u16] {
        &self.highest
    }

    pub fn read(pack: &Pack<'_>) -> Result<Ground, PackError> {
        let near = pack.heights(Layer::NearHeight, 0, NEAR_NODES)?;
        let mut far = pack.heights(Layer::FarHeight, 0, FAR_NODES)?;
        // The middle of the far grid continues the fourth copy of the near one exactly.
        let coarse = pack.heights(Layer::NearHeight, 4, NEAR_NODES / 16)?;
        for (row, values) in coarse.as_chunks::<{ NEAR_NODES / 16 }>().0.iter().enumerate() {
            let at = (384 + row) * FAR_NODES + 384;
            far[at..at + values.len()].copy_from_slice(values);
        }
        let highest = highest(&near, &far);
        Ok(Ground::from_parts(pack.map(), near, far, highest))
    }

    pub fn map(&self) -> &'static Map {
        self.map
    }

    /// Metres above sea level, on the very triangle that is drawn there up close.
    pub fn height(&self, east: f64, north: f64) -> f64 {
        let c = self.cell(east, north);
        let [a, b, d, e] = [c.node(0, 0), c.node(1, 0), c.node(0, 1), c.node(1, 1)];
        if c.east + c.north <= 1.0 {
            a + (b - a) * c.east + (d - a) * c.north
        } else {
            e + (d - e) * (1.0 - c.east) + (b - e) * (1.0 - c.north)
        }
    }

    /// The way the ground faces, changing smoothly from place to place.
    pub fn normal(&self, east: f64, north: f64) -> V3 {
        let c = self.cell(east, north);
        let blend = |f: &dyn Fn(usize, usize) -> f64| {
            let (south, across) = (f(0, 0) * (1.0 - c.east) + f(1, 0) * c.east, f(0, 1) * (1.0 - c.east) + f(1, 1) * c.east);
            south * (1.0 - c.north) + across * c.north
        };
        v3(-blend(&|i, j| c.rise(i, j, true)), 1.0, -blend(&|i, j| c.rise(i, j, false))).unit()
    }

    /// Nothing within `reach` metres is higher than this. Cheap, so ask it first.
    pub fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        let block = |v: f64| (((v + FAR_HALF) / BLOCK_SIZE).max(0.0) as usize).min(BLOCKS - 1);
        let mut top = 0;
        for row in block(north - reach)..=block(north + reach) {
            for column in block(east - reach)..=block(east + reach) {
                top = top.max(self.highest[row * BLOCKS + column]);
            }
        }
        top as f64 * self.step
    }

    /// Lowest and highest ground in one 1.92 km block, counted from the far grid's south-west corner.
    pub fn block_range(&self, column: usize, row: usize) -> (f64, f64) {
        let (low, high) = range(&self.near, &self.far, column, row);
        (low as f64 * self.step, high as f64 * self.step)
    }

    fn cell(&self, east: f64, north: f64) -> Cell<'_> {
        let last = NEAR_HALF - NEAR_SPACING;
        let near = east >= -NEAR_HALF && north >= -NEAR_HALF && east < last && north < last;
        let (grid, nodes, spacing, half) =
            if near { (&self.near, NEAR_NODES, NEAR_SPACING, NEAR_HALF) } else { (&self.far, FAR_NODES, FAR_SPACING, FAR_HALF) };
        // Beyond the data the edge goes on for ever.
        let place = |v: f64| ((v + half) / spacing).max(0.0).min((nodes - 2) as f64 + 1.0);
        let (x, y) = (place(east), place(north));
        let (column, row) = ((x as usize).min(nodes - 2), (y as usize).min(nodes - 2));
        Cell { grid, nodes, spacing, step: self.step, column, row, east: x - column as f64, north: y - row as f64 }
    }
}

impl Cell<'_> {
    fn at(&self, column: usize, row: usize) -> f64 {
        self.grid[row * self.nodes + column] as f64 * self.step
    }

    fn node(&self, i: usize, j: usize) -> f64 {
        self.at(self.column + i, self.row + j)
    }

    /// Metres of climb for each metre east, or north, at one corner of the cell.
    fn rise(&self, i: usize, j: usize, east: bool) -> f64 {
        let (x, y) = (self.column + i, self.row + j);
        let around = |v: usize| (v.saturating_sub(1), (v + 1).min(self.nodes - 1));
        let ((a, b), climb) = if east {
            let (a, b) = around(x);
            ((a, b), self.at(b, y) - self.at(a, y))
        } else {
            let (a, b) = around(y);
            ((a, b), self.at(x, b) - self.at(x, a))
        };
        climb / ((b - a) as f64 * self.spacing)
    }
}

fn highest(near: &[u16], far: &[u16]) -> Vec<u16> {
    let mut out = vec![0; BLOCKS * BLOCKS];
    work::rows(&mut out, BLOCKS, |row, out| {
        for (column, o) in out.iter_mut().enumerate() {
            *o = range(near, far, column, row).1;
        }
    });
    out
}

/// Lowest and highest node in or on the edge of a block.
fn range(near: &[u16], far: &[u16], column: usize, row: usize) -> (u16, u16) {
    let (mut low, mut high) = (u16::MAX, 0);
    let mut look = |grid: &[u16], nodes: usize, column: usize, row: usize, cells: usize| {
        for j in row * cells..=((row + 1) * cells).min(nodes - 1) {
            for h in &grid[j * nodes + column * cells..=j * nodes + ((column + 1) * cells).min(nodes - 1)] {
                (low, high) = (low.min(*h), high.max(*h));
            }
        }
    };
    look(far, FAR_NODES, column, row, FAR_NODES / BLOCKS);
    // The near square covers the middle quarter of the blocks each way.
    let first = (BLOCKS - NEAR_NODES / BLOCK) / 2;
    let inside = |v: usize| (first..first + NEAR_NODES / BLOCK).contains(&v);
    if inside(column) && inside(row) {
        look(near, NEAR_NODES, column - first, row - first, BLOCK);
    }
    (low, high)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runway;
    use guns_core::units::deg;
    use std::sync::LazyLock;

    static GROUND: LazyLock<Ground> = LazyLock::new(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        Ground::read(&Pack::open(&bytes).unwrap()).unwrap()
    });

    #[test]
    fn the_runway_is_level() {
        let along = V3::from_heading(deg(runway::HEADING_DEG), 0.0);
        for i in 0..=28 {
            let p = runway::THRESHOLD + along * (i as f64 * 100.0);
            assert!((GROUND.height(p.x, p.z) - runway::THRESHOLD.y).abs() < 0.25);
            assert!(GROUND.normal(p.x, p.z).y > 0.9999);
        }
    }

    #[test]
    fn places_stand_where_the_survey_says() {
        assert!((GROUND.height(-44_640.0, -43_200.0) - 2050.7).abs() < 1.5);
        assert!((GROUND.height(16_000.0, 30_000.0) - 165.0).abs() < 12.0);
        // Far outside every grid there is still ground.
        assert!(GROUND.height(9e5, -9e5).is_finite());
    }

    #[test]
    fn no_step_where_triangles_and_cells_meet() {
        for i in 0..400 {
            let (e, n) = (-20_000.0 + i as f64 * 97.31, 15_000.0 - i as f64 * 53.77);
            let h = GROUND.height(e, n);
            for (de, dn) in [(1e-6, 0.0), (0.0, 1e-6), (-1e-6, -1e-6)] {
                assert!((GROUND.height(e + de, n + dn) - h).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn nothing_stands_above_the_ceiling() {
        for i in 0..500 {
            let (e, n) = (-60_000.0 + i as f64 * 237.0, 58_000.0 - i as f64 * 211.0);
            assert!(GROUND.height(e, n) <= GROUND.ceiling(e, n, 100.0) + 1e-9);
        }
    }

    /// The same places must give the same bits on every machine, or replays part company.
    #[test]
    fn same_bits_everywhere() {
        let mut sum = 0u64;
        for i in 0..2000 {
            let (e, n) = (-55_000.0 + i as f64 * 55.123, 49_000.0 - i as f64 * 48.77);
            let v = GROUND.normal(e, n);
            for x in [GROUND.height(e, n), v.x, v.y, v.z] {
                sum = sum.rotate_left(7) ^ x.to_bits();
            }
        }
        assert_eq!(sum, 0x4008_34de_8523_420b, "{sum:#x}");
    }
}
