//! Roads and buildings worked out for the graphics card. It takes a second or so and needs no card, so it can
//! be done where no picture is waiting, and passed on as bytes.

use guns_world::roads::Roads;
use guns_world::towns::Towns;
use guns_world::Ground;

use super::driveways;
use super::grid;
use super::made::{self, Point};
use super::parked::Parked;
use super::plants::Soil;
use super::towns::{self, Block};
use crate::gpu::Gpu;

#[derive(Default)]
pub struct Laid {
    pub(super) points: Vec<Point>,
    pub(super) indices: Vec<u32>,
    pub(super) sheets: Vec<made::Square>,
    pub(super) rows: Vec<Block>,
    /// About how wide each row looks, metres.
    pub(super) sizes: Vec<f32>,
    pub(super) groups: Vec<towns::Square>,
    /// The cars in the car parks, each of which is two of the rows as well.
    pub(super) parked: Vec<Parked>,
    /// Those of the rows whose roofs hold the snow, again.
    pub(super) roofs: Vec<Block>,
}

impl Laid {
    pub fn new(ground: &Ground, roads: &Roads, towns: &Towns) -> Laid {
        Self::new_with_soil(ground, None, roads, towns)
    }

    pub(super) fn new_with_soil(ground: &Ground, soil: Option<&Soil>, roads: &Roads, towns: &Towns) -> Laid {
        let middles = grid::middles(ground);
        let drives = driveways::all(ground, soil, roads, towns);
        let mut laid = Laid::default();
        made::lay(&mut laid, ground, &middles, roads, towns, &drives);
        towns::raise(&mut laid, ground, &middles, roads, towns, &drives);
        laid
    }

    /// Its arrays as plain bytes, for [`Laying`].
    pub fn columns(&self) -> [&[u8]; COLUMNS.len()] {
        use bytemuck::cast_slice as bytes;
        [bytes(&self.points), bytes(&self.indices), bytes(&self.rows), bytes(&self.sheets), bytes(&self.sizes), bytes(&self.groups), bytes(&self.parked), bytes(&self.roofs)]
    }
}

/// Bytes in one row of each of [`Laid::columns`]. The first three are only for the graphics card.
pub(super) const COLUMNS: [usize; 8] =
    [size_of::<Point>(), size_of::<u32>(), size_of::<Block>(), size_of::<made::Square>(), size_of::<f32>(), size_of::<towns::Square>(), size_of::<Parked>(), size_of::<Block>()];

/// A [`Laid`] on its way in, piece by piece, so that the program never has the whole of what is only for the
/// graphics card.
#[derive(Default)]
pub struct Laying {
    pub(super) points: Option<wgpu::Buffer>,
    pub(super) indices: Option<wgpu::Buffer>,
    pub(super) rows: Option<wgpu::Buffer>,
    pub(super) car_rows: Vec<(usize,Block)>,
    pub(super) sheets: Vec<made::Square>,
    pub(super) sizes: Vec<f32>,
    pub(super) groups: Vec<towns::Square>,
    pub(super) parked: Vec<Parked>,
    pub(super) roofs: Vec<Block>,
}

impl Laying {
    /// Make room for one column of so many bytes.
    pub fn begin(&mut self, gpu: &Gpu, column: usize, bytes: usize) {
        let rows = bytes / COLUMNS[column];
        let buffer = |label, usage| {
            let size = (bytes as u64).max(wgpu::COPY_BUFFER_ALIGNMENT);
            Some(gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }))
        };
        match column {
            0 => self.points = buffer("road points", wgpu::BufferUsages::VERTEX),
            1 => self.indices = buffer("road indices", wgpu::BufferUsages::INDEX),
            2 => self.rows = buffer("buildings", wgpu::BufferUsages::VERTEX),
            3 => self.sheets = vec![bytemuck::Zeroable::zeroed(); rows],
            4 => self.sizes = vec![0.0; rows],
            5 => self.groups = vec![bytemuck::Zeroable::zeroed(); rows],
            6 => self.parked = vec![bytemuck::Zeroable::zeroed(); rows],
            _ => self.roofs = vec![bytemuck::Zeroable::zeroed(); rows],
        }
    }

    /// Whole rows of it, from this byte on.
    pub fn give(&mut self, gpu: &Gpu, column: usize, at: usize, rows: &[u8]) {
        let kept: &mut [u8] = match column {
            0..3 => {
                if column == 2 {
                    // Retain only the two instances per car, so a vacated bay can be restored on a new trip.
                    let stride = COLUMNS[column];
                    for (i,bytes) in rows.chunks_exact(stride).enumerate() {
                        let block: Block = bytemuck::pod_read_unaligned(bytes);
                        if block.car() { self.car_rows.push((at/stride+i,block)); }
                    }
                }
                if let Some(buffer) = [&self.points, &self.indices, &self.rows][column] {
                    gpu.queue.write_buffer(buffer, at as u64, rows);
                }
                return;
            }
            3 => bytemuck::cast_slice_mut(&mut self.sheets),
            4 => bytemuck::cast_slice_mut(&mut self.sizes),
            5 => bytemuck::cast_slice_mut(&mut self.groups),
            6 => bytemuck::cast_slice_mut(&mut self.parked),
            _ => bytemuck::cast_slice_mut(&mut self.roofs),
        };
        kept[at..at + rows.len()].copy_from_slice(rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_world::{Pack, maps};

    #[test]
    fn everything_built_stays_on_the_ground() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
        let (roads, towns) = (Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap(), Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
        let laid = Laid::new(&ground, &roads, &towns);
        assert!(laid.rows.len() > towns.buildings.len() && laid.indices.iter().all(|i| (*i as usize) < laid.points.len()));
        // Every column is whole rows, and can be written to a buffer in pieces of them.
        assert!(laid.columns().iter().zip(COLUMNS).all(|(c, row)| !c.is_empty() && c.len() % row == 0 && row % 4 == 0));
        towns::check_groups(&laid);
        let middles = grid::middles(&ground);
        // Away from bridges, a sheet lies on the ground it was made for.
        let (mut near, mut all) = (0, 0);
        for (k, s) in laid.sheets.iter().enumerate() {
            for i in &laid.indices[s.first[0] as usize..s.last[2] as usize] {
                let p = laid.points[*i as usize].place(middles[k]);
                near += ((p.y - ground.height(p.x, p.z)).abs() < 0.45) as u32;
                all += 1;
            }
        }
        assert!(near as f64 > 0.97 * all as f64, "{near} of {all}");
    }
}
