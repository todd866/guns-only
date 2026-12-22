//! Roads and buildings worked out for the graphics card. It takes a second or so and needs no card, so it can
//! be done where no picture is waiting, and passed on as bytes.

use guns_world::roads::Roads;
use guns_world::towns::Towns;
use guns_world::{Ground, PackError};

use super::grid;
use super::made::{self, Point};
use super::towns::{self, Block};

#[derive(Default)]
pub struct Laid {
    pub(super) points: Vec<Point>,
    pub(super) indices: Vec<u32>,
    pub(super) sheets: Vec<made::Square>,
    pub(super) rows: Vec<Block>,
    /// About how wide each row looks, metres.
    pub(super) sizes: Vec<f32>,
    pub(super) groups: Vec<towns::Square>,
}

impl Laid {
    pub fn new(ground: &Ground, roads: &Roads, towns: &Towns) -> Laid {
        let middles = grid::middles(ground);
        let mut laid = Laid::default();
        made::lay(&mut laid, ground, &middles, roads, towns);
        towns::raise(&mut laid, ground, &middles, roads, towns);
        laid
    }

    fn columns(&self) -> [&[u8]; 6] {
        use bytemuck::cast_slice as bytes;
        [bytes(&self.points), bytes(&self.indices), bytes(&self.sheets), bytes(&self.rows), bytes(&self.sizes), bytes(&self.groups)]
    }

    /// For [`Laid::from_bytes`], in the same build of the game.
    pub fn to_bytes(&self) -> Vec<u8> {
        let columns = self.columns();
        let mut out: Vec<u8> = columns.iter().flat_map(|c| (c.len() as u32).to_le_bytes()).collect();
        columns.iter().for_each(|c| out.extend_from_slice(c));
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Laid, PackError> {
        let (lengths, mut rest) = bytes.split_at_checked(24).ok_or(PackError::CutShort)?;
        let mut columns = [&rest[..0]; 6];
        for (column, n) in columns.iter_mut().zip(lengths.as_chunks::<4>().0) {
            (*column, rest) = rest.split_at_checked(u32::from_le_bytes(*n) as usize).ok_or(PackError::CutShort)?;
        }
        fn own<T: bytemuck::AnyBitPattern + bytemuck::NoUninit>(bytes: &[u8]) -> Vec<T> {
            bytemuck::pod_collect_to_vec(&bytes[..bytes.len() / size_of::<T>() * size_of::<T>()])
        }
        let [points, indices, sheets, rows, sizes, groups] = columns;
        Ok(Laid { points: own(points), indices: own(indices), sheets: own(sheets), rows: own(rows), sizes: own(sizes), groups: own(groups) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_world::{Pack, maps};

    #[test]
    fn everything_built_stays_on_the_ground_and_survives_the_journey() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
        let (roads, towns) = (Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap(), Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap());
        let laid = Laid::new(&ground, &roads, &towns);
        assert!(laid.rows.len() > towns.buildings.len() && laid.indices.iter().all(|i| (*i as usize) < laid.points.len()));
        let again = Laid::from_bytes(&laid.to_bytes()).unwrap();
        assert!(again.columns() == laid.columns());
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
        assert!(Laid::from_bytes(&[1; 30]).is_err());
    }
}
