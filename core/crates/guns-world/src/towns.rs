//! What stands and lies in towns: buildings as boxes, paved lots, small airstrips. The file is made from
//! OpenStreetMap; its layout is in assets/world/FORMAT.md.

use core::ops::Range;
use std::io::Read;

use guns_core::math;

use crate::{Ground, NEAR_HALF, PackError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Build {
    House = 0,
    /// Shops, schools, flats: a flat roof.
    Block = 1,
    /// Works and warehouses.
    Shed = 2,
    Hangar = 3,
    /// Eight floors or more.
    Tower = 4,
    Barn = 5,
    Tank = 6,
    Trailer = 7,
    Mast = 8,
    Glasshouse = 9,
    /// Carries a power line.
    Pylon = 10,
    Silo = 11,
    /// As long as it is and with no width to speak of.
    Fence = 12,
    /// The deck of a dock, over water.
    Pier = 13,
    /// Aircraft that belong to somebody and are tied down: light ones on wheels and on floats, then an airliner
    /// and a large freighter. Not boxes: the picture has models of them.
    LightPlane = 14,
    FloatPlane = 15,
    Airliner = 16,
    Freighter = 17,
    /// Shipping containers, one on another.
    Containers = 18,
}

impl Build {
    pub fn is_aircraft(self) -> bool {
        matches!(self, Build::LightPlane | Build::FloatPlane | Build::Airliner | Build::Freighter)
    }

    /// Whether it counts when somebody asks how high the roofs are.
    fn is_roof(self) -> bool {
        self != Build::Fence && !self.is_aircraft()
    }
}

/// A box on the ground. A building with a crooked plan is several.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    /// Its middle, east and north.
    pub at: [f32; 2],
    /// Which way its long side runs, radians.
    pub heading: f32,
    pub length: f32,
    pub width: f32,
    /// To the top of the roof.
    pub height: f32,
    pub build: Build,
}

/// A long house split into a main living part and a lower attached garage wing within the surveyed footprint.
#[derive(Clone, Copy, Debug)]
pub struct HouseSplit {
    pub main: Building,
    pub garage: Building,
    /// `+1` when the garage stands at `+along`, `-1` at `-along`.
    pub garage_end: i8,
    /// Positive when the garage front wall projects forward of the main front wall, negative when set back.
    pub front_step: f32,
    /// Ridge drop of the garage below the main roof, metres (0.9..=1.4).
    pub step_down: f32,
    /// Shared siding/roof palette index (0..32) matching both parts in `buildings.wgsl` and `roof_snow.wgsl`.
    pub palette: u8,
}

/// Triangles of paving, already cut where the ground bends.
pub struct Lot {
    /// For aircraft, or for cars.
    pub apron: bool,
    pub corners: Vec<[f64; 2]>,
}

impl Lot {
    pub fn covers(&self, p: [f64; 2]) -> bool {
        let Some(first) = self.corners.first() else { return false };
        // None is larger than this.
        if (first[0] - p[0]).abs().max((first[1] - p[1]).abs()) > 4_000.0 {
            return false;
        }
        let turn = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        self.corners.as_chunks::<3>().0.iter().any(|[a, b, c]| {
            let sides = [turn(*a, *b), turn(*b, *c), turn(*c, *a)];
            sides.iter().all(|s| *s <= 0.0) || sides.iter().all(|s| *s >= 0.0)
        })
    }
}

/// An airstrip too small to be in [`crate::Map::runways`].
pub struct Airstrip {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub width: f64,
    pub gravel: bool,
}

#[derive(Default)]
pub struct Towns {
    /// By square, and within one those seen from farthest first.
    pub buildings: Vec<Building>,
    /// Which buildings stand in each square, south-west first, a row at a time.
    pub squares: Vec<Range<usize>>,
    pub lots: Vec<Lot>,
    pub strips: Vec<Airstrip>,
    roofs: Roofs,
}

/// Which buildings may be over any spot, so that a jet can ask a hundred times a tick.
#[derive(Default)]
struct Roofs {
    /// Where the list of each cell begins, and after the last where it ends.
    first: Vec<u32>,
    which: Vec<u32>,
    /// The tallest building that reaches into each block of cells, metres.
    tallest: Vec<f32>,
}

/// Metres to a side of a cell, cells to a side of the map, and cells to a side of a block.
const CELL: f64 = 96.0;
const CELLS: usize = 1280;
const BLOCK: usize = 16;
/// The most anyone may add to the walls of a building when asking what is over a spot.
const MARGIN: f64 = 20.0;

fn cell(v: f64) -> usize {
    ((v + NEAR_HALF) / CELL).clamp(0.0, CELLS as f64 - 1.0) as usize
}

/// Squares to a side of the map.
pub const SQUARES: usize = 32;
/// Metres to a side of a square.
pub const SQUARE: f64 = 2.0 * NEAR_HALF / SQUARES as f64;
const HEADER: usize = 36;

struct Columns<'a>(&'a [u8]);

impl<'a> Columns<'a> {
    fn bytes(&mut self, count: usize) -> Result<&'a [u8], PackError> {
        let (mine, rest) = self.0.split_at_checked(count).ok_or(PackError::Damaged)?;
        self.0 = rest;
        Ok(mine)
    }
    /// All the low bytes, then all the high ones.
    fn halves(&mut self, count: usize) -> Result<Vec<u16>, PackError> {
        let (low, high) = (self.bytes(count)?, self.bytes(count)?);
        Ok(low.iter().zip(high).map(|(l, h)| u16::from_le_bytes([*l, *h])).collect())
    }
    fn words(&mut self, count: usize) -> Result<Vec<u32>, PackError> {
        Ok(self.bytes(count * 4)?.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect())
    }
    /// Quarter metres.
    fn metres(&mut self, count: usize) -> Result<Vec<f64>, PackError> {
        Ok(self.words(count)?.into_iter().map(|w| w as i32 as f64 * 0.25).collect())
    }
}

impl Towns {
    pub fn read(bytes: &[u8]) -> Result<Towns, PackError> {
        if bytes.len() < HEADER || &bytes[..8] != b"GOTOWNS1" || bytes[8] != 1 {
            return Err(PackError::Foreign);
        }
        let word = |k: usize| u32::from_le_bytes([bytes[k], bytes[k + 1], bytes[k + 2], bytes[k + 3]]) as usize;
        let (n, lots, corners, strips) = (word(12), word(16), word(20), word(24));
        let mut body = Vec::new();
        let mut packed = &bytes[HEADER..];
        ruzstd::decoding::StreamingDecoder::new(&mut packed).ok().and_then(|mut d| d.read_to_end(&mut body).ok()).ok_or(PackError::Damaged)?;
        let mut c = Columns(&body);
        let mut towns = Towns::default();

        let per = c.words(SQUARES * SQUARES)?;
        let (east, north, heading, length, width) = (c.halves(n)?, c.halves(n)?, c.halves(n)?, c.halves(n)?, c.halves(n)?);
        let (height, build) = (c.bytes(n)?, c.bytes(n)?);
        let mut first = 0;
        for (k, count) in per.iter().enumerate() {
            let end = first + *count as usize;
            if end > n {
                return Err(PackError::Damaged);
            }
            let corner = [k % SQUARES, k / SQUARES].map(|v| v as f64 * SQUARE - NEAR_HALF);
            let start = towns.buildings.len();
            for i in first..end {
                let place = |v: u16, corner: f64| (corner + v as f64 / 16.0) as f32;
                towns.buildings.push(Building {
                    at: [place(east[i], corner[0]), place(north[i], corner[1])],
                    heading: heading[i] as f32 / 65536.0 * core::f32::consts::PI,
                    length: length[i] as f32 * 0.25,
                    width: width[i] as f32 * 0.25,
                    height: height[i] as f32 * 0.5,
                    build: build_of(build[i])?,
                });
                // The day lodge replaces the generic shop at the Alyeska bus stop.
                // Drop its footprint before deriving roofs, parked cars and collision.
                if towns.buildings.last().is_some_and(|b| b.build==Build::Block && b.at==[2024.625,-39_137.313]) {
                    towns.buildings.pop();
                    continue;
                }
                // A box looks the same from both ends and an aircraft does not: 100 metres too tall means the other way.
                if let Some(b) = towns.buildings.last_mut().filter(|b| b.build.is_aircraft() && b.height >= 100.0) {
                    b.height -= 100.0;
                    b.heading += core::f32::consts::PI;
                }
            }
            towns.squares.push(start..towns.buildings.len());
            first = end;
        }

        let (kind, count) = (c.bytes(lots)?, c.bytes(lots * 2)?.as_chunks::<2>().0);
        let (east, north) = (c.metres(lots)?, c.metres(lots)?);
        let (across, up) = (c.halves(corners)?, c.halves(corners)?);
        let mut next = 0;
        for i in 0..lots {
            let end = next + 3 * u16::from_le_bytes(count[i]) as usize;
            if end > corners {
                return Err(PackError::Damaged);
            }
            let place = |v: u16, from: f64| from + v as i16 as f64 * 0.25;
            towns.lots.push(Lot { apron: kind[i] == 1, corners: (next..end).map(|k| [place(across[k], east[i]), place(up[k], north[i])]).collect() });
            next = end;
        }

        let ends = [c.metres(strips)?, c.metres(strips)?, c.metres(strips)?, c.metres(strips)?];
        let (width, gravel) = (c.bytes(strips)?, c.bytes(strips)?);
        towns.strips = (0..strips)
            .map(|i| Airstrip { from: [ends[0][i], ends[1][i]], to: [ends[2][i], ends[3][i]], width: width[i] as f64 * 0.5, gravel: gravel[i] == 1 })
            .collect();
        towns.roofs = Roofs::over(&towns.buildings);
        Ok(towns)
    }

    /// Every building whose middle is within `reach` metres of a place, east and north.
    pub fn near(&self, at: [f64; 2], reach: f64) -> impl Iterator<Item = &Building> {
        let n = |v: f64| ((v + NEAR_HALF) / SQUARE).clamp(0.0, SQUARES as f64 - 1.0) as usize;
        let columns = n(at[0] - reach)..=n(at[0] + reach);
        (n(at[1] - reach)..=n(at[1] + reach))
            .flat_map(move |j| columns.clone().map(move |i| j * SQUARES + i))
            .filter_map(|k| self.squares.get(k))
            .flat_map(|s| &self.buildings[s.clone()])
            .filter(move |b| (b.at[0] as f64 - at[0]).abs().max((b.at[1] as f64 - at[1]).abs()) <= reach)
    }

    /// Height above sea level of the highest roof over a place, or within `margin` metres of it, up to 20.
    pub fn roof(&self, at: [f64; 2], margin: f64, ground: &Ground) -> Option<f64> {
        self.over(at, margin).map(|b| b.top(ground)).reduce(f64::max)
    }

    /// The buildings that are over a place, or within `margin` metres of it, up to 20.
    pub fn over(&self, at: [f64; 2], margin: f64) -> impl Iterator<Item = &Building> {
        let k = cell(at[1]) * CELLS + cell(at[0]);
        let mine = self.roofs.first.get(k..k + 2).map_or(&[][..], |list| &self.roofs.which[list[0] as usize..list[1] as usize]);
        let margin = margin.min(MARGIN);
        // Most in a square of the list are nowhere near, and that is told before anything is turned.
        let near = move |b: &&Building| { let far = f64::from(b.length + b.width) * 0.5 + margin; (f64::from(b.at[0]) - at[0]).abs() <= far && (f64::from(b.at[1]) - at[1]).abs() <= far };
        mine.iter().map(|i| &self.buildings[*i as usize]).filter(near).filter(move |b| b.covers(at, margin))
    }

    /// No building within `reach` metres of a place is taller than this.
    pub fn tallest(&self, at: [f64; 2], reach: f64) -> f64 {
        let side = CELLS / BLOCK;
        let mut most = 0.0f32;
        for row in cell(at[1] - reach) / BLOCK..=cell(at[1] + reach) / BLOCK {
            for column in cell(at[0] - reach) / BLOCK..=cell(at[0] + reach) / BLOCK {
                most = most.max(self.roofs.tallest.get(row * side + column).copied().unwrap_or(0.0));
            }
        }
        most as f64
    }
}

impl Roofs {
    fn over(buildings: &[Building]) -> Roofs {
        let cells = |b: &Building| {
            // Its box on the map, turned as it is.
            let (s, c) = math::sin_cos(b.heading as f64);
            let (l, w) = (b.length as f64 * 0.5 + MARGIN, b.width as f64 * 0.5 + MARGIN);
            let (x, y) = (s.abs() * l + c.abs() * w, c.abs() * l + s.abs() * w);
            let [e, n] = b.at.map(|v| v as f64);
            let columns = cell(e - x)..=cell(e + x);
            (cell(n - y)..=cell(n + y)).flat_map(move |j| columns.clone().map(move |i| j * CELLS + i))
        };
        let mut first = vec![0u32; CELLS * CELLS + 2];
        let side = CELLS / BLOCK;
        let mut tallest = vec![0.0f32; side * side];
        for b in buildings.iter().filter(|b| b.build.is_roof()) {
            for k in cells(b) {
                first[k + 2] += 1;
                let block = &mut tallest[k / CELLS / BLOCK * side + k % CELLS / BLOCK];
                *block = block.max(b.height + if b.build == Build::House { 7.75 } else { 0. });
            }
        }
        for k in 2..first.len() {
            first[k] += first[k - 1];
        }
        let mut which = vec![0u32; first[first.len() - 1] as usize];
        for (i, b) in buildings.iter().enumerate().filter(|(_, b)| b.build.is_roof()) {
            for k in cells(b) {
                which[first[k + 1] as usize] = i as u32;
                first[k + 1] += 1;
            }
        }
        first.pop();
        Roofs { first, which, tallest }
    }
}

impl Building {
    /// House floor datum, exposed foundation depth and which long side
    /// faces uphill. Keep the threshold near grade on the high side and
    /// bury the foot on the low side. An extreme cliff stays a cut lot.
    pub fn house_base(&self, height: impl Fn(f64,f64)->f64) -> (f64,f64,bool) {
        let (s,c) = math::sin_cos(f64::from(self.heading));
        let [x,z] = self.at.map(f64::from);
        let l = 0.5*f64::from(self.length);
        let w = 0.5*f64::from(self.width);
        let sample = |along:f64,out:f64| height(x+s*along-c*out,z+c*along+s*out);
        let front = sample(0.,w);
        let back = sample(0.,-w);
        let levels = [height(x,z),front,back,sample(l,w),sample(-l,w),sample(l,-w),sample(-l,-w)];
        let low = levels.into_iter().fold(f64::MAX,f64::min);
        let high = levels.into_iter().fold(f64::MIN,f64::max);
        let depth = (high-low-0.30).clamp(0.,7.75);
        (low+depth,depth,back>front)
    }

    /// Like [`Building::house_base`], but on gentle lots (front and back within 0.45 m)
    /// turns the front door and garage toward the nearest drivable road.
    pub fn house_front(&self, height: impl Fn(f64, f64) -> f64, roads: &crate::roads::Roads) -> (f64, f64, bool) {
        let (floor, depth, uphill) = self.house_base(&height);
        let (s, c) = math::sin_cos(f64::from(self.heading));
        let [x, z] = self.at.map(f64::from);
        let w = 0.5 * f64::from(self.width);
        let front_h = height(x - c * w, z + s * w);
        let back_h = height(x + c * w, z - s * w);
        if (front_h - back_h).abs() > 0.45 {
            return (floor, depth, uphill);
        }
        let road_dist = |sign: f64| {
            let p = [x - c * (w + 10.0) * sign, z + s * (w + 10.0) * sign];
            roads
                .near(p, 42.0)
                .into_iter()
                .filter(|&id| {
                    let way = &roads.ways[id];
                    !way.tunnel && !way.bridge && !matches!(way.kind, crate::roads::Kind::Rail | crate::roads::Kind::Taxiway)
                })
                .map(|id| roads.away(id, p))
                .fold(f64::MAX, f64::min)
        };
        let (d_front, d_back) = (road_dist(1.0), road_dist(-1.0));
        let reverse = if (d_front - d_back).abs() > 1.0 { d_back < d_front } else { uphill };
        (floor, depth, reverse)
    }

    /// Split a long house (`length > 14 m`) into a main living volume and a lower attached garage wing
    /// at one end, staying strictly within the surveyed footprint. `reverse` is the front-flip from
    /// [`Building::house_front`] or [`Building::house_base`].
    pub fn house_split(&self, reverse: bool) -> Option<HouseSplit> {
        if self.build != Build::House || self.length <= 14.0 || self.width < 5.5 || self.width > 24.0 || self.height < 4.5 {
            return None;
        }
        let mut h = (self.at[0].floor() as i32 as u32).wrapping_mul(0x9E37_79B1)
            ^ (self.at[1].floor() as i32 as u32).wrapping_mul(0x85EB_CA77)
            ^ 748u32.wrapping_mul(0xC2B2_AE3D);
        h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
        h ^= h >> 15;

        let heading = if reverse {
            self.heading + if self.heading > 0.0 { -core::f32::consts::PI } else { core::f32::consts::PI }
        } else {
            self.heading
        };
        let (s, c) = math::sin_cos(f64::from(heading));
        let [x, z] = self.at.map(f64::from);

        // Quantize lengths to quarter-metres so both parts sum exactly to the surveyed length.
        let total = (self.length * 4.0).round() * 0.25;
        let max_garage = (total - 8.0).min(7.5);
        if max_garage < 4.5 {
            return None;
        }
        let garage_len = ((total * 0.34).clamp(4.75, max_garage) * 4.0).round() * 0.25;
        let main_len = total - garage_len;
        let garage_end: i8 = if h & 1 == 0 { 1 } else { -1 };
        let sign = f64::from(garage_end);

        // Set the garage wall back or out symmetrically about the shared ridge line so both ridges align
        // and nothing grows outside the surveyed width.
        let step = (if (h >> 1) & 1 == 0 { 0.5_f32 } else { 0.625_f32 }).min((self.width - 5.0) * 0.5).max(0.0);
        let garage_out = (h >> 2) & 1 != 0;
        let (main_width, garage_width) = if garage_out {
            (self.width - 2.0 * step, self.width)
        } else {
            (self.width, self.width - 2.0 * step)
        };
        let front_step = if garage_out { step } else { -step };

        // Tuck the garage 0.125 m into the main end wall so 1/16 m vertex quantization never opens a seam.
        let tuck: f32 = 0.125;
        let along_m = -0.5 * f64::from(garage_len) * sign;
        let along_g = (0.5 * f64::from(main_len) - 0.5 * f64::from(tuck)) * sign;
        let place = |along: f64| [(x + s * along) as f32, (z + c * along) as f32];

        // Keep two-storey (and all main) heights intact; step the garage ridge down by 0.9..=1.4 m.
        let main_h = (self.height * 2.0).floor() * 0.5;
        let garage_h = (main_h - 1.0).max(3.5);
        let palette = ((h >> 4) & 31) as u8;
        let extra_drop = 0.35 * (((h >> 9) & 255) as f32 / 255.0);
        let step_down = (main_h - garage_h + extra_drop).clamp(0.9, 1.4);

        let main = Building { at: place(along_m), heading, length: main_len, width: main_width, height: main_h, build: Build::House };
        let garage = Building { at: place(along_g), heading, length: garage_len + tuck, width: garage_width, height: garage_h, build: Build::House };
        Some(HouseSplit { main, garage, garage_end, front_step, step_down, palette })
    }

    pub fn on_francisco_hills(&self) -> bool {
        (24000.0..30000.0).contains(&self.at[0]) && (-19000.0..-14000.0).contains(&self.at[1])
    }

    /// Half-metre samples leave at most 0.36 m to the nearest point.
    /// At a fifth grade allow 8 cm for that gap and a further 4 cm for packing.
    pub fn hill_base(&self, ground: &Ground) -> (f64, u16) {
        let (s,c) = math::sin_cos(f64::from(self.heading));
        let [x,z] = self.at.map(f64::from);
        let mut low = f64::MAX;
        let mut high = f64::MIN;
        let (nx,nz) = ((self.length*2.).ceil() as usize,(self.width*2.).ceil() as usize);
        for i in 0..=nx {
            let u = (i as f64/nx as f64-0.5)*f64::from(self.length);
            for j in 0..=nz {
                let v = (j as f64/nz as f64-0.5)*f64::from(self.width);
                let h = ground.height(x+s*u-c*v,z+c*u+s*v);
                low = low.min(h);
                high = high.max(h);
            }
        }
        let floor = ((high+0.12)*16.).ceil()/16.;
        (floor, ((floor-low+0.12)*8.).ceil() as u16)
    }

    /// Height above sea level of the top of its roof.
    pub fn top(&self, ground: &Ground) -> f64 {
        let base = if *ground.map() == crate::maps::PACIFIC && self.on_francisco_hills()
            && matches!(self.build, Build::House | Build::Tower) {
            self.hill_base(ground).0
        } else if self.build == Build::House {
            self.house_base(|x,z| ground.height(x,z)).0
        } else { ground.height(self.at[0] as f64, self.at[1] as f64) };
        base + self.height as f64
    }
    /// Drawn with a level top that something could stand on.
    pub fn is_level(&self) -> bool {
        matches!(self.build, Build::Block | Build::Tower | Build::Pier | Build::Containers)
    }

    /// Whether a place is inside it, or within `margin` metres of its walls.
    pub fn covers(&self, at: [f64; 2], margin: f64) -> bool {
        let (s, c) = math::sin_cos(self.heading as f64);
        let (x, y) = (at[0] - self.at[0] as f64, at[1] - self.at[1] as f64);
        (x * s + y * c).abs() <= self.length as f64 * 0.5 + margin && (x * c - y * s).abs() <= self.width as f64 * 0.5 + margin
    }
}

fn build_of(b: u8) -> Result<Build, PackError> {
    use Build::*;
    [House, Block, Shed, Hangar, Tower, Barn, Tank, Trailer, Mast, Glasshouse, Pylon, Silo, Fence, Pier, LightPlane, FloatPlane, Airliner, Freighter, Containers].get(b as usize).copied().ok_or(PackError::Damaged)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn house_floor_clears_the_high_corner_and_reaches_the_low_one() {
        let mut b = Building { at:[0.;2],heading:0.,length:16.,width:10.,height:6.,build:Build::House };
        assert_eq!(b.house_base(|_,_| 2.),(2.,0.,false));
        for h in [0.,1.4,-2.8] {
            b.heading=h;
            let (s,c)=math::sin_cos(f64::from(h));
            for sign in [-1.,1.] {
                let (floor,depth,reverse)=b.house_base(|x,z| 20.+sign*(x*c-z*s)*0.32);
                assert_eq!(reverse,sign>0.);
                assert!((floor-depth-18.4).abs()<1e-6);
                assert!((floor+0.30-21.6).abs()<1e-6);
            }
        }
        assert_eq!(b.house_base(|x,_| 10.*x).1,7.75);
    }

    #[test]
    fn a_city_stands_where_it_should() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).unwrap();
        let towns = Towns::read(&bytes).unwrap();
        assert_eq!(towns.squares.last().unwrap().end, towns.buildings.len());
        let count = |at, reach| towns.near(at, reach).count();
        // Downtown, a suburb of Wasilla, and the middle of a glacier.
        assert!(count([-39_500.0, -10_200.0], 1000.0) > 500 && count([-15_400.0, 30_300.0], 1000.0) > 100 && count([40_000.0, 9_000.0], 3000.0) == 0);
        assert!(towns.near([-39_500.0, -10_200.0], 1000.0).any(|b| b.height > 70.0));
        let b = towns.buildings.iter().find(|b| b.build == Build::Hangar).unwrap();
        assert!(b.covers(b.at.map(|v| v as f64), 0.0) && !b.covers([b.at[0] as f64 + 400.0, b.at[1] as f64], 0.0));
        // Asked quickly or slowly, the same building stands over a place.
        // A fence is not a roof, nor is a parked aircraft, so nothing asks how high it is.
        let roof = |b: &&Building| b.build.is_roof();
        assert!(towns.buildings.iter().any(|b| !roof(&b)) && towns.roofs.which.iter().all(|i| roof(&&towns.buildings[*i as usize])));
        for b in towns.buildings.iter().step_by(487).filter(roof) {
            let at = b.at.map(f64::from);
            let slowly = towns.near(at, 250.0).filter(roof).filter(|b| b.covers(at, 5.0)).map(|b| b.height as f64).fold(0.0, f64::max);
            let k = cell(at[1]) * CELLS + cell(at[0]);
            let mine = &towns.roofs.which[towns.roofs.first[k] as usize..towns.roofs.first[k + 1] as usize];
            let quickly = mine.iter().map(|i| &towns.buildings[*i as usize]).filter(|b| b.covers(at, 5.0)).map(|b| b.height as f64).fold(0.0, f64::max);
            assert!(slowly == quickly && slowly >= b.height as f64 && towns.tallest(at, 10.0) >= slowly);
        }
        assert!(towns.tallest([40_000.0, 9_000.0], 2_000.0) == 0.0);
        assert!(towns.lots.iter().all(|l| l.corners.len() % 3 == 0) && towns.strips.len() > 80);
        assert_eq!(Towns::read(b"nonsense").err(), Some(PackError::Foreign));
    }

    #[test]
    fn long_houses_split_cleanly_within_footprint_and_clear_windows() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwt")).unwrap();
        let towns = Towns::read(&bytes).unwrap();
        let mut split_count = 0usize;
        let mut two_storey = 0usize;
        let mut steps = [0usize; 2];
        let mut heights = std::collections::BTreeMap::<i32, usize>::new();
        for b in towns.buildings.iter().filter(|b| b.build == Build::House && b.length > 14.0) {
            *heights.entry((b.height * 2.0) as i32).or_default() += 1;
        }
        println!("alaska houses >14m half-metre heights: {heights:?}");
        for b in towns.buildings.iter().filter(|b| b.build == Build::House) {
            for reverse in [false, true] {
                let Some(s) = b.house_split(reverse) else {
                    assert!(b.length <= 14.0 || b.width < 5.5 || b.width > 24.0 || b.height < 4.5);
                    continue;
                };
                split_count += 1;
                if b.height >= 7.0 {
                    two_storey += 1;
                    assert!((s.main.height - (b.height * 2.0).floor() * 0.5).abs() < 1e-6, "two-storey height changed");
                }
                assert!((0.9..=1.4).contains(&s.step_down), "step_down {}", s.step_down);
                steps[usize::from(s.front_step > 0.0)] += 1;

                // Both parts must stay strictly inside the surveyed footprint and cover it with no gap.
                let (sn, cs) = math::sin_cos(f64::from(s.main.heading));
                let local = |p: [f64; 2]| {
                    let (dx, dz) = (p[0] - f64::from(b.at[0]), p[1] - f64::from(b.at[1]));
                    (dx * sn + dz * cs, dx * cs - dz * sn)
                };
                let span = |part: &Building| {
                    let (ps, pc) = math::sin_cos(f64::from(part.heading));
                    let (hl, hw) = (0.5 * f64::from(part.length), 0.5 * f64::from(part.width));
                    let mut lo = [f64::MAX; 2];
                    let mut hi = [f64::MIN; 2];
                    for sl in [-1.0, 1.0] {
                        for sw in [-1.0, 1.0] {
                            let p = [f64::from(part.at[0]) + ps * hl * sl + pc * hw * sw, f64::from(part.at[1]) + pc * hl * sl - ps * hw * sw];
                            assert!(b.covers(p, 0.02), "part corner outside surveyed footprint: {b:?} -> {part:?}");
                            let (u, v) = local(p);
                            lo[0] = lo[0].min(u); hi[0] = hi[0].max(u);
                            lo[1] = lo[1].min(v); hi[1] = hi[1].max(v);
                        }
                    }
                    (lo, hi)
                };
                let (m_lo, m_hi) = span(&s.main);
                let (g_lo, g_hi) = span(&s.garage);
                // Together they cover the surveyed length and width, and overlap at the join (no gap).
                let total_l = m_hi[0].max(g_hi[0]) - m_lo[0].min(g_lo[0]);
                let total_w = m_hi[1].max(g_hi[1]) - m_lo[1].min(g_lo[1]);
                assert!((total_l - f64::from(b.length)).abs() < 0.05, "length coverage {total_l} vs {}", b.length);
                assert!((total_w - f64::from(b.width)).abs() < 0.05, "width coverage {total_w} vs {}", b.width);
                let overlap = m_hi[0].min(g_hi[0]) - m_lo[0].max(g_lo[0]);
                assert!(overlap >= 0.10, "gap at join: overlap {overlap}");

                // Match buildings.wgsl roof heights: garage roof never cuts through a window of the main house,
                // and main roof overhang clears the garage door.
                let half_m = f64::from((s.main.width * 16.0) as u16) / 32.0;
                let half_g = f64::from((s.garage.width * 16.0) as u16) / 32.0;
                let tall_m = f64::from(s.main.height);
                let tall_g = tall_m - f64::from(s.step_down);
                let rise_m = (half_m * 0.90).min(tall_m * 0.45);
                let eaves_m = tall_m - rise_m;
                let slip_m = rise_m * 0.45 / half_m.max(0.1);
                let rise_g = (half_g * 0.70).min(tall_g * 0.42).min((tall_g - 2.48).max(0.35));
                let eaves_g = tall_g - rise_g;
                let door_h = 2.15_f64.min(eaves_g - 0.25);
                assert!(eaves_m - slip_m > door_h, "main roof overhang {eaves_m} - {slip_m} cuts garage door {door_h} on {b:?}");
                assert!(tall_g < tall_m - 0.85, "garage ridge {tall_g} not below main ridge {tall_m}");
            }
        }
        assert!(split_count > 500 && two_storey > 50 && steps[0] > 100 && steps[1] > 100,
            "splits={split_count} two_storey={two_storey} steps={steps:?}");
    }
}
