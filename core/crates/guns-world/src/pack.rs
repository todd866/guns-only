//! Reads `world.gwp`. The layout is described in assets/world/FORMAT.md.

use std::io::Read;

use crate::{Map, NEAR_NODES, work};

/// What a tile holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Layer {
    /// Heights every 30 m, and four coarser copies.
    NearHeight = 0,
    /// Heights every 480 m, and two coarser copies.
    FarHeight = 1,
    /// What grows on each 15 m square.
    Cover = 2,
    /// Low four bits: how green open ground is, or how much of a wood is conifer. High four: brightness.
    Tint = 3,
    /// Low four bits: share of forest. High four: share of old fields.
    FarCover = 4,
    FarWater = 5,
}

/// Classes in `Layer::Cover`.
pub mod cover {
    pub const FOREST: u8 = 0;
    pub const SHRUB: u8 = 1;
    pub const MEADOW: u8 = 2;
    pub const FIELD: u8 = 3;
    pub const BARE: u8 = 4;
    pub const WATER: u8 = 5;
    pub const WETLAND: u8 = 6;
    /// From here on, only on northern maps.
    pub const ICE: u8 = 7;
    /// Bare at low tide.
    pub const MUD: u8 = 8;
    pub const TOWN: u8 = 9;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackError {
    /// Not a terrain pack, or one from another version of the game.
    Foreign,
    CutShort,
    /// A tile does not hold what the directory says it does.
    Damaged,
}

impl core::fmt::Display for PackError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            PackError::Foreign => "not a terrain pack this version can read",
            PackError::CutShort => "the terrain pack is cut short",
            PackError::Damaged => "the terrain pack is damaged",
        })
    }
}
impl std::error::Error for PackError {}

#[derive(Clone, Copy)]
struct Tile {
    layer: u8,
    level: u8,
    column: usize,
    row: usize,
    side: usize,
    start: usize,
    end: usize,
    base: f32,
    step: f32,
    heights: bool,
}

/// One tile of a layer of plain bytes: its place in the grid of tiles, how many values to a side, and what they are.
pub struct Piece {
    pub column: usize,
    pub row: usize,
    pub side: usize,
    pub raw: Vec<u8>,
}

pub struct Pack<'a> {
    bytes: &'a [u8],
    tiles: Vec<Tile>,
    map: &'static Map,
}

const HEADER: usize = 32;
const ENTRY: usize = 40;

impl<'a> Pack<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Pack<'a>, PackError> {
        if bytes.len() < HEADER || &bytes[..8] != b"GOWORLD1" {
            return Err(PackError::Foreign);
        }
        // Version 1 had one map. Version 2 names its own in the high half.
        let map = match (word(bytes, 8) & 0xffff, word(bytes, 8) >> 16) {
            (1, 0) => Map::numbered(1),
            (2, number) => Map::numbered(number),
            _ => None,
        }
        .ok_or(PackError::Foreign)?;
        let directory = bytes.get(HEADER..HEADER + ENTRY * word(bytes, 12) as usize).ok_or(PackError::CutShort)?;
        let tiles = directory.as_chunks::<ENTRY>().0.iter().map(|e| tile(e, bytes.len())).collect::<Result<_, _>>()?;
        Ok(Pack { bytes, tiles, map })
    }

    pub fn map(&self) -> &'static Map {
        self.map
    }

    /// One layer at one level as a square grid of `side`, south row first.
    pub fn plain(&self, layer: Layer, level: u8, side: usize) -> Result<Vec<u8>, PackError> {
        self.grid(layer, level, side, |tile, raw| (raw.len() == tile.side * tile.side).then_some(raw))
    }

    /// Whether this is only enough of a map to begin with: the whole of it coarsely, and the country round the
    /// start finely. See apps/web/pack.py.
    pub fn is_draft(&self) -> bool {
        !self.is_whole(Layer::NearHeight, 0, NEAR_NODES)
    }

    fn is_whole(&self, layer: Layer, level: u8, side: usize) -> bool {
        self.tiles.iter().filter(|t| t.layer == layer as u8 && t.level == level).map(|t| t.side * t.side).sum::<usize>() == side * side
    }

    /// The tiles there are of one layer, unpacked.
    pub fn pieces(&self, layer: Layer) -> Result<Vec<Piece>, PackError> {
        let tiles = self.tiles.iter().filter(|t| t.layer == layer as u8 && t.level == 0);
        tiles
            .map(|t| {
                let raw = unpack(&self.bytes[t.start..t.end]).filter(|raw| raw.len() == t.side * t.side).ok_or(PackError::Damaged)?;
                Ok(Piece { column: t.column, row: t.row, side: t.side, raw })
            })
            .collect()
    }

    /// Heights in the map's own steps. Where a draft has none this fine, they are drawn out from coarser ones.
    pub fn heights(&self, layer: Layer, level: u8, side: usize) -> Result<Vec<u16>, PackError> {
        if layer == Layer::NearHeight && level < 4 && !self.is_whole(layer, level, side) {
            let mut grid = finer(&self.heights(layer, level + 1, side / 2)?, side);
            for t in self.tiles.iter().filter(|t| t.layer == layer as u8 && t.level == level) {
                let values = unpack(&self.bytes[t.start..t.end]).and_then(|raw| heights(t, raw, self.map.height_step)).ok_or(PackError::Damaged)?;
                if (t.column + 1) * t.side > side || (t.row + 1) * t.side > side {
                    return Err(PackError::Damaged);
                }
                for (j, row) in values.chunks_exact(t.side).enumerate() {
                    let at = (t.row * t.side + j) * side + t.column * t.side;
                    grid[at..at + t.side].copy_from_slice(row);
                }
            }
            return Ok(grid);
        }
        self.grid(layer, level, side, |tile, raw| heights(tile, raw, self.map.height_step))
    }

    fn grid<T: Copy + Default + Send>(
        &self,
        layer: Layer,
        level: u8,
        side: usize,
        read: impl Fn(&Tile, Vec<u8>) -> Option<Vec<T>> + Sync,
    ) -> Result<Vec<T>, PackError> {
        let tiles: Vec<Tile> = self.tiles.iter().filter(|t| t.layer == layer as u8 && t.level == level).copied().collect();
        let mut grid = vec![T::default(); side * side];
        let mut filled = 0;
        // Some at a time, so that the whole grid is never there twice. A phone's browser has little to spare.
        for some in tiles.chunks(64) {
            let mut read_tiles: Vec<Option<Vec<T>>> = vec![None; some.len()];
            work::rows(&mut read_tiles, 1, |i, out| {
                out[0] = unpack(&self.bytes[some[i].start..some[i].end]).and_then(|raw| read(&some[i], raw));
            });
            for (t, values) in some.iter().zip(read_tiles) {
                let values = values.ok_or(PackError::Damaged)?;
                if (t.column + 1) * t.side > side || (t.row + 1) * t.side > side {
                    return Err(PackError::Damaged);
                }
                for (j, row) in values.chunks_exact(t.side).enumerate() {
                    let at = (t.row * t.side + j) * side + t.column * t.side;
                    grid[at..at + t.side].copy_from_slice(row);
                }
                filled += values.len();
            }
        }
        if filled == grid.len() { Ok(grid) } else { Err(PackError::Damaged) }
    }
}

/// Twice as many points each way, the new ones halfway between the old.
fn finer(coarse: &[u16], side: usize) -> Vec<u16> {
    let n = side / 2;
    let mut out = vec![0; side * side];
    work::rows(&mut out, side, |j, row| {
        let (south, north) = (j / 2, (j / 2 + j % 2).min(n - 1));
        for (i, o) in row.iter_mut().enumerate() {
            let (west, east) = (i / 2, (i / 2 + i % 2).min(n - 1));
            let sum = coarse[south * n + west] as u32 + coarse[south * n + east] as u32 + coarse[north * n + west] as u32 + coarse[north * n + east] as u32;
            *o = (sum.div_ceil(4)) as u16;
        }
    });
    out
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn tile(e: &[u8], file: usize) -> Result<Tile, PackError> {
    let half = |at: usize| u16::from_le_bytes([e[at], e[at + 1]]) as usize;
    let start = word(e, 8) as u64 | (word(e, 12) as u64) << 32;
    let end = start.checked_add(word(e, 16) as u64).filter(|end| *end <= file as u64).ok_or(PackError::CutShort)?;
    let side = half(6);
    if side == 0 {
        return Err(PackError::Damaged);
    }
    Ok(Tile {
        layer: e[0],
        level: e[1],
        column: half(2),
        row: half(4),
        side,
        start: start as usize,
        end: end as usize,
        base: f32::from_bits(word(e, 24)),
        step: f32::from_bits(word(e, 28)),
        heights: word(e, 32) == 1,
    })
}

fn unpack(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut raw = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(&mut body).ok()?.read_to_end(&mut raw).ok()?;
    Some(raw)
}

/// Each height is stored as its difference from what the west, south and south-west neighbours
/// suggest, low bytes first and then high bytes.
fn heights(tile: &Tile, raw: Vec<u8>, height_step: f64) -> Option<Vec<u16>> {
    let (n, count) = (tile.side, tile.side * tile.side);
    if raw.len() != 2 * count || !tile.heights {
        return None;
    }
    let mut steps = vec![0i32; count];
    for k in 0..count {
        let z = raw[k] as i32 | (raw[count + k] as i32) << 8;
        let difference = (z >> 1) ^ -(z & 1);
        steps[k] = difference
            + match (k % n, k / n) {
                (0, 0) => 0,
                (_, 0) => steps[k - 1],
                (0, _) => steps[k - n],
                _ => steps[k - 1] + steps[k - n] - steps[k - n - 1],
            };
    }
    let whole = |q: i32| {
        let h = (tile.base as f64 + q as f64 * tile.step as f64) / height_step;
        (0.0..=65535.0).contains(&h).then_some((h + 0.5) as u16)
    };
    steps.into_iter().map(whole).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_what_it_cannot_read() {
        assert_eq!(Pack::open(b"nonsense").err(), Some(PackError::Foreign));
        let mut short = b"GOWORLD1".to_vec();
        short.extend(1u32.to_le_bytes());
        short.extend(3u32.to_le_bytes());
        short.extend([0; 16]);
        assert_eq!(Pack::open(&short).err(), Some(PackError::CutShort));
        // A tile that claims to lie past the end of the file.
        short[12] = 1;
        short.extend([255u8; ENTRY]);
        assert_eq!(Pack::open(&short).err(), Some(PackError::CutShort));
    }
}
