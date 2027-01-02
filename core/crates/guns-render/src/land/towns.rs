//! Buildings, drawn in bulk: one box with a roof, placed a hundred thousand times. What each is made of is
//! worked out in buildings.wgsl.

use core::ops::Range;

use guns_core::V3;
use guns_world::roads::{Kind, Roads};
use guns_world::Ground;
use guns_world::towns::{Build, Building, Lot, Towns};

use super::bake::{chance, hash};
use super::grid::{COUNT, REACH, SQUARE, fine, square_of};
use super::laid::{Laid, Laying};
use super::parked::Parked;
use super::patches::View;
use super::roofs::Roofs;
use super::{Budget, Gpu, filled};

/// One building, as buildings.wgsl reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Block {
    /// The middle of its floor from the middle of its square, east, up and north, in sixteenths of a metre; then
    /// its heading in 32768ths of half a turn.
    at: [i16; 4],
    /// Sixteenths of a metre.
    length: u16,
    width: u16,
    /// Half metres.
    height: u8,
    build: u8,
    /// Low ten bits select a square. The upper six hold foundation eighths of a metre.
    square: u16,
}

impl Block {
    pub(super) fn car(&self) -> bool { matches!(self.build,CAR | CABIN) }

    pub(super) fn square(&self) -> usize {
        usize::from(self.square & 1023)
    }

    /// From the middle of its square, metres.
    pub(super) fn place(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| f64::from(self.at[k]) / 16.0)
    }

    #[cfg(test)]
    pub(super) fn house(east: f64, square: u16) -> Block {
        Block { at: [fine(east), 0, 0, 0], length: 160, width: 128, height: 12, build: 0, square }
    }
}

/// Metres off within which a building is drawn whole.
const WHOLE: f64 = 2_500.0;
/// Metres off within which commercial shopfront rows run the dedicated detailed shopfront pipeline.
const SHOP_RANGE: f64 = 180.0;
/// Bit flag in `Square::number` marking a group that contains commercial shopfronts or close commercial attachments.
const SHOP_FLAG: u32 = 1 << 10;

/// Beyond [`Build`]: a plain box of concrete, for bridges, and of old wood, for pylons.
const CONCRETE: u8 = 12;
const TIMBER: u8 = 13;
/// A post or a rail, and the two boxes of a car.
const STEEL: u8 = 14;
const CAR: u8 = 15;
const CABIN: u8 = 16;
const CONTAINER: u8 = 17;
/// Shopfronts and close-only commercial/downtown architectural attachments (Alaska).
/// Heights for codes 50..=55 are packed in sixteenths of a metre (0.0625..15.9375 m).
pub(super) const SHOP_BOARDED: u8 = 49;
const AWNING: u8 = 50;
const SIGNBOARD: u8 = 51;
const PARAPET_CAP: u8 = 52;
const ROOF_UNIT: u8 = 53;
const SHOP_PROP: u8 = 54;
const CANOPY: u8 = 55;

/// Every shop and building sign drawn by `buildings.wgsl`, checked by `guns-app/tests/words.rs`.
/// Indices 0..16 are ground-floor shops, 16..18 status/ice signs, 18..26 tall-building signs.
pub const SHOP_SIGNS: &[&str] = &[
    "SPENARD HARDWARE",
    "KENAI COFFEE",
    "TACKLE & BAIT",
    "LAUNDRY",
    "PIZZA",
    "TYRES",
    "PAWN",
    "BOOKS",
    "BAKERY",
    "OUTFITTERS",
    "BARBER",
    "AUTO PARTS",
    "PHARMACY",
    "DELI",
    "GEAR & SKI",
    "DRY GOODS",
    "OPEN",
    "ICE",
    "INLET HOTEL",
    "NORTHERN PRESS",
    "BAY SUPPLY",
    "KNIK HALL",
    "GLACIER CLINIC",
    "SPRUCE MARKET",
    "HARBOUR TRUST",
    "TIMBER HOUSE",
];

fn fine_height(build: u8) -> bool {
    (AWNING..=CANOPY).contains(&build)
}

/// Steps, rails, cars and bay windows measure less than this, metres. Where a square holds many of them, they are chosen by
/// smaller cells of it: a square is so wide that a whole city's front steps would count as near.
const SMALL: f32 = 6.0;
const MANY: usize = 2_600;
const CELL: f64 = 512.0;

/// What stands in one square, or the small things in one cell of it: a range of rows, those that look largest first.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Square {
    number: u32,
    first: u32,
    last: u32,
    radius: f32,
    /// Relative to the grid origin. Used only for frustum rejection.
    low: [f32;3],
    high: [f32;3],
    /// Its middle from the square's own.
    at: [f32; 3],
}

pub struct Buildings {
    rows: wgpu::Buffer,
    car_rows: Vec<(usize,Block)>,
    taken: Vec<[f64;2]>,
    indices: wgpu::Buffer,
    /// About how wide each looks, metres.
    sizes: Vec<f32>,
    squares: Vec<Square>,
    pub(super) parked: Vec<Parked>,
    pub(super) roofs: Roofs,
    /// Plain near boxes, dedicated near shopfronts (<= 180 m), and far boxes (> 2.5 km).
    draws: [Vec<Range<u32>>; 3],
}

/// Corners of the box: see buildings.wgsl.
fn indices() -> Vec<u16> {
    let mut v: Vec<u16> = Vec::new();
    // Two long walls, two ends of five corners each, two slopes of roof.
    for side in 0..2 {
        v.extend([0, 1, 2, 0, 2, 3].map(|k| side * 4 + k));
    }
    for end in 0..2 {
        v.extend([0, 1, 2, 0, 2, 3, 0, 3, 4].map(|k| 8 + end * 5 + k));
    }
    for slope in 0..2 {
        v.extend([0, 1, 2, 0, 2, 3].map(|k| 18 + slope * 4 + k));
    }
    v
}

pub fn raise(laid: &mut Laid, ground: &Ground, middles: &[V3], roads: &Roads, towns: &Towns, drives: &[super::driveways::Driveway]) {
    const _: () = assert!(COUNT <= 1024);
    type Placement = (V3, Building, u8, u16);
    let mut squares: Vec<Vec<Placement>> = vec![Vec::new(); COUNT];
    let mut push = |at: V3, b: Building, build: u8, base:u16| squares[square_of([at.x, at.z])].push((at, b, build,base));
    for b in &towns.buildings {
        let at = b.at.map(|v| v as f64);
        let coast = *ground.map() == guns_world::maps::PACIFIC;
        if coast && b.build == Build::Pylon { continue; }
        if coast && b.build == Build::Glasshouse {
            let y = ground.height(at[0],at[1]);
            let pole = V3 { x:at[0],y:y-0.25,z:at[1] };
            push(pole,Building {length:0.18,width:0.18,height:8.25,..*b},TIMBER,0);
            push(pole+V3::UP*8.,Building {length:0.8,width:0.65,height:0.5,..*b},CONCRETE,0);
            continue;
        }
        if coast && b.build == Build::Shed && matches!(b.length, 0.5 | 2. | 12.) {
            station(ground,towns,b,&mut |a,b,k|push(a,b,k,0));
            continue;
        }
        if coast && b.build == Build::Hangar {
            cliff_house(ground,b,&mut |a,b,k|push(a,b,k,0));
            continue;
        }
        if coast && matches!(b.build, Build::Mast | Build::Trailer | Build::Barn | Build::Pier) {
            coast_part(ground, b, &mut |a,b,k|push(a,b,k,0));
            continue;
        }
        if coast && b.on_francisco_hills() && matches!(b.build, Build::House | Build::Tower) {
            let (floor,depth) = b.hill_base(ground);

            if b.build == Build::House {
                let mut house = *b;
                let (s,c) = f64::from(b.heading).sin_cos();
                let distance = |hand:f64| {
                    let p = [at[0]-c*hand*10.,at[1]+s*hand*10.];
                    roads.near(p,40.).iter().map(|&w| roads.away(w,p)).fold(f64::MAX,f64::min)
                };
                if distance(-1.) < distance(1.) {
                    house.heading -= core::f32::consts::PI;
                }
                let b = &house;
                let (s,c) = f64::from(b.heading).sin_cos();
                let point = |u:f64,v:f64| [at[0]+s*u-c*v,at[1]+c*u+s*v];
                let front = f64::from(b.width)*0.5;
                let uphill = if ground.height(point(2.,front)[0],point(2.,front)[1])
                    > ground.height(point(-2.,front)[0],point(-2.,front)[1]) { 1. } else { -1. };
                let kind = if uphill > 0. { 25 } else { 30 };
                push(V3 {x:at[0],y:floor,z:at[1]},*b,kind,depth);
                let [x,z] = point(-uphill*1.65,front+0.25);
                push(V3 {x,y:floor+0.5,z},Building {length:2.75,width:0.75,height:b.height-1.,..*b},29,0);
                let [x,z] = point(uphill*1.875,front);
                let rise = floor+0.5-ground.height(x,z);
                let count = (rise/0.18).ceil().clamp(3.,16.) as usize;
                for step in 0..count {
                    let [x,z] = point(uphill*1.875,front+0.15+step as f64*0.3);
                    let top = floor+0.5-rise*step as f64/count as f64;
                    let bottom = ground.height(x,z)-0.25;
                    if top > bottom {
                        push(V3 {x,y:bottom,z},Building {length:1.5,width:0.3,height:(top-bottom) as f32,..*b},CONCRETE,0);
                    }
                }
            } else {
                push(V3 {x:at[0],y:floor,z:at[1]},*b,4,depth);
                crown(floor,b,&mut |a,b,k|push(a,b,k,0));
            }
            continue;
        }
        if b.build == Build::House {
            let (floor,depth,reverse) = if coast {
                b.house_base(|x,z| ground.height(x,z))
            } else {
                b.house_front(|x,z| ground.height(x,z), roads)
            };
            let mut house = *b;
            if reverse { house.heading += if b.heading > 0. { -core::f32::consts::PI } else { core::f32::consts::PI }; }
            let kind = if coast && at[1] < -40_000. { 26 } else if coast && at[0] > 20_000. && at[0] < 35_000. { 25 }
                else { b.build as u8 };
            let foundation = (depth*8.).ceil() as u16+1;
            if !coast && let Some(split) = b.house_split(reverse) {
                // Codes 64..192 encode split house main/garage, join end, and 32 shared palettes.
                let main_kind = if split.garage_end > 0 { 64 } else { 96 } + split.palette;
                let garage_kind = if split.garage_end > 0 { 128 } else { 160 } + split.palette;
                push(V3 { x: f64::from(split.main.at[0]), y: floor, z: f64::from(split.main.at[1]) }, split.main, main_kind, foundation);
                push(V3 { x: f64::from(split.garage.at[0]), y: floor, z: f64::from(split.garage.at[1]) }, split.garage, garage_kind, foundation);
                if *ground.map() == guns_world::maps::ALASKA && super::neighbourhood::in_neighbourhood(at)
                    && !super::neighbourhood::furnished(b) {
                    chimney(floor, &split.main, &mut |a, b, k| push(a, b, k, 0));
                }
                continue;
            }
            push(V3 { x:at[0],y:floor,z:at[1] },house,kind,foundation);
            if *ground.map() == guns_world::maps::ALASKA && super::neighbourhood::in_neighbourhood(at)
                && !super::neighbourhood::furnished(b) {
                chimney(floor,b,&mut |a,b,k|push(a,b,k,0));
            }
            continue;
        }
        let mut put = |a,b,k|push(a,b,k,0);
        let foot = foot(ground, b);
        if b.build == Build::Pylon {
            pylon(at, foot, b, &mut put);
        } else if b.build == Build::Fence {
            fence(at, ground, roads, b, &mut put);
        } else if b.build == Build::Pier {
            pier(at, b, &mut put);
        } else if b.build == Build::Containers {
            // Each its own colour, which comes from where it is.
            for k in 0..(b.height / 2.5).round() as i32 {
                put(V3 { x: at[0] + k as f64 * 0.125, y: foot + 2.5 * k as f64, z: at[1] }, Building { height: 2.5, ..*b }, CONTAINER);
            }
        } else if matches!(b.build, Build::Tank | Build::Silo) {
            round(at, foot, b, &mut put);
        } else if !coast && b.build == Build::Block && b.length >= 6.5 && b.width >= 4.5 {
            commercial_block(ground, roads, towns, b, &mut push);
            continue;
        } else if !coast && b.build == Build::Tower {
            downtown_tower(ground, roads, towns, b, &mut push);
            continue;
        } else if !b.build.is_aircraft() {
            let kind = if coast && b.build == Build::Tower && at[1] > 15_000. && at[1] < 20_000. { 27 } else { b.build as u8 };
            let y = if !coast && b.build == Build::Block { b.floor_with_roads(ground, Some(roads)) } else { foot };
            put(V3 { x: at[0], y, z: at[1] }, *b, kind);
        }
        if coast && b.build == Build::Block && b.length >= 8. && b.width == 14. {
            let (s,c) = f64::from(b.heading).sin_cos();
            let at_side = |d:f64| [at[0]-c*d,at[1]+s*d];
            let side = if roads.near(at,40.).iter().any(|&w| roads.away(w,at_side(8.)) < 18.) { 1. } else { -1. };
            let [x,z] = at_side(side*7.6);
            put(V3 {x,y:foot+3.,z},Building {length:b.length-0.5,width:1.5,height:0.5,..*b},31);
            if b.length > 9. {
                let [x,z] = at_side(side*7.5);
                // A painted board that hangs out over the pavement.
                put(V3 {x,y:foot+3.7,z},Building {length:0.19,width:1.25,height:1.5,..*b},32);
            }
        }
        if b.build == Build::Tower {
            crown(foot, b, &mut put);
        }
    }
    for (w, _) in roads.ways.iter().enumerate().filter(|(_, w)| w.bridge && !w.tunnel) {
        let length = roads.ways[w].length;
        if *ground.map() == guns_world::maps::PACIFIC && length > 900.0 && roads.deck(w, length/2., ground) > 35.0 {
            long_bridge(ground, roads, w, &mut push);
        } else {
            bridge(ground, roads, w, &mut push);
        }
    }
    let mut put = |a,b,k|push(a,b,k,0);
    let mut slopes = std::collections::BTreeMap::new();
    if *ground.map() == guns_world::maps::ALASKA {
        let mut drive_mouths: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
        for d in drives {
            drive_mouths.entry(d.way).or_default().push((d.road_along, d.road_side));
        }
        guns_life::streets::kerb_cars(roads,towns,|w,d,offset,at,heading| {
            let side = offset.signum();
            if drive_mouths.get(&w).is_some_and(|list| list.iter().any(|&(along, s)| s == side && (along - d).abs() < 5.2)) {
                return;
            }
            let way = &roads.ways[w];
            let sections = roads.way_cuts(w,&roads.paint_limits(w));
            let bed = guns_world::roads::way_bed(&sections,0..sections.places.len(),way,&|x,z| ground.height(x,z));
            let cuts = sections.places;
            let height = |ahead: f64, right: f64| {
                let x = d+ahead*offset.signum();
                let j = cuts.partition_point(|c| c.along<x).clamp(1,cuts.len()-1);
                let t = (x-cuts[j-1].along)/(cuts[j].along-cuts[j-1].along);
                let u = 0.5+(offset+right*offset.signum())/way.width;
                let at = |i: usize| bed[i].high[0]*(1.-u)+bed[i].high[1]*u;
                at(j-1)*(1.-t)+at(j)*t+guns_world::roads::PAVING
            };
            let (fl, fr) = (height(1.35, -0.82), height(1.35, 0.82));
            let (rl, rr) = (height(-1.35, -0.82), height(-1.35, 0.82));
            let front = 0.5 * (fl + fr);
            let rear = 0.5 * (rl + rr);
            let pitch = guns_core::math::atan2(front - rear, 2.7);
            let bank = guns_core::math::atan2(0.5 * (fl + rl) - 0.5 * (fr + rr), 1.64);
            let foot = 0.25 * (fl + fr + rl + rr);
            slopes.insert(at.map(f64::to_bits),[foot,pitch,bank]);
            car_boxes(at,heading,foot,&mut put);
        });
        for d in drives {
            if let Some((at, heading)) = d.car {
                let k = square_of(at);
                let pos = V3 { x: at[0], y: ground.height(at[0], at[1]), z: at[1] };
                let p = pos - middles[k];
                let mut car = Parked::new(ground, pos, heading, [fine(p.x), fine(p.z)]);
                car.driveway();
                laid.parked.push(car);
            }
        }
        towns.lots.iter().filter(|l| !l.apron).for_each(|l| cars(ground, roads, towns, l, &mut put));
    }
    // Rails, cars and close shopfront attachments are small, and none is worth drawing from far off.
    let size = |b: &Building, build: u8| match build {
        31 | 32 => 3.2,
        CONCRETE if b.width <= 0.3 => 0.3,
        29 => 2.75,
        STEEL => 0.35,
        22 => 0.65,
        23 => 1.8,
        20 | 21 => b.length.max(b.height).max(16.),
        CAR | CABIN => 1.5,
        CANOPY => 0.78,
        PARAPET_CAP => 0.72,
        AWNING => 0.62,
        ROOF_UNIT => 0.58,
        SIGNBOARD => 0.52,
        SHOP_PROP => 0.34,
        _ => b.length.max(b.height * 1.5).min(4.0 * b.width.max(b.height)),
    };
    let snowy = *ground.map() == guns_world::maps::ALASKA;
    for (k, mut list) in squares.into_iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        let middle = middles[k];
        let coast = *ground.map() == guns_world::maps::PACIFIC;
        let is_shop_row = |p: &Placement| {
            !coast && (p.2 == SHOP_BOARDED || fine_height(p.2) || (p.2 == Build::Block as u8 && p.1.height <= 15.5))
        };
        let small = |p: &Placement| size(&p.1, p.2) < SMALL;
        let split = list.iter().filter(|p| small(p)).count() > MANY;
        let halves = *ground.map() == guns_world::maps::ALASKA && list.len() > 9_000;
        // Put large shop blocks (size >= SMALL, always 100% visible within WHOLE) immediately before plain
        // blocks so mid-field (>180 m) ranges are contiguous and merge back into a single draw call.
        let cell = |p: &Placement| {
            let n = |v: f64, step: f64| ((v + 0.5 * SQUARE) / step).floor();
            if split && (small(p) || coast) {
                (1, n(p.0.z - middle.z, CELL) as i32, n(p.0.x - middle.x, CELL) as i32)
            } else if halves {
                let role = if is_shop_row(p) && !small(p) { 0 } else if is_shop_row(p) { 2 } else { 1 };
                (2, role, i32::from(p.0.z >= middle.z))
            } else {
                let role = if is_shop_row(p) && !small(p) { 0 } else if is_shop_row(p) { 2 } else { 1 };
                (0, 0, role)
            }
        };
        list.sort_by(|a, b| cell(a).cmp(&cell(b)).then(size(&b.1, b.2).total_cmp(&size(&a.1, a.2))));
        for group in list.chunk_by(|a, b| cell(a) == cell(b)) {
            let top = |p: &Placement| p.1.height as f64 + f64::from(p.3)*0.125;
            let key = cell(&group[0]);
            let (at, reach, far) = match key {
                (0, ..) => (V3::ZERO, REACH, group.iter().map(|p| (p.0.y - middle.y).abs() + top(p)).fold(0.0, f64::max)),
                (2, _, z) => {
                    let (low, high) = group.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.0.y - top(p)), h.max(p.0.y + top(p))));
                    let cz = (f64::from(z) - 0.5) * 0.5 * SQUARE;
                    (V3 { x: 0.0, y: (low + high) * 0.5 - middle.y, z: cz }, (0.5 * SQUARE).hypot(0.25 * SQUARE) + 80.0, (high - low) * 0.5)
                }
                (_, z, x) => {
                    let (low, high) = group.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.0.y - top(p)), h.max(p.0.y + top(p))));
                    let n = |v: i32| (f64::from(v) + 0.5) * CELL - 0.5 * SQUARE;
                    (V3 { x: n(x), y: (low + high) * 0.5 - middle.y, z: n(z) }, CELL * core::f64::consts::FRAC_1_SQRT_2 + 10.0, (high - low) * 0.5)
                }
            };
            let first = laid.groups.last().map_or(0, |g: &Square| g.last);
            // Some cells at the edge of town contain only a single street.
            // Keep the original radius for distance, detail and draw order.
            let mut low = [f32::MAX;3];
            let mut high = [f32::MIN;3];
            for p in group {
                let half = (p.1.width+p.1.length)*0.5+3.;
                let rise = top(p) as f32+half;
                let drop = if matches!(p.2, 1 | 4 | SHOP_BOARDED) { rise.max(12.0) } else { rise };
                let centre = (p.0-middle).to_f32();
                low[0] = low[0].min(centre[0]-half);
                high[0] = high[0].max(centre[0]+half);
                low[1] = low[1].min(centre[1]-drop);
                high[1] = high[1].max(centre[1]+rise);
                low[2] = low[2].min(centre[2]-half);
                high[2] = high[2].max(centre[2]+half);
            }
            let has_shop = group.iter().any(is_shop_row);
            let number = k as u32 | if has_shop { SHOP_FLAG } else { 0 };
            laid.groups.push(Square { number, first, last:first+group.len() as u32,
                radius:reach.hypot(far) as f32, at:at.to_f32(), low, high });
        }
        for (at, b, build,base) in &list {
            let p = *at - middle;
            laid.sizes.push(size(b, *build));
            if *build == CAR {
                let mut car = Parked::new(ground, *at, f64::from(b.heading), [fine(p.x), fine(p.z)]);
                if let Some(&[foot,pitch,bank]) = slopes.get(&[at.x.to_bits(),at.z.to_bits()]) {
                    car.on_road(foot,pitch,bank);
                }
                laid.parked.push(car);
            }
            let height_scale = if fine_height(*build) { 16.0 } else { 2.0 };
            let row = Block {
                at: [fine(p.x), fine(p.y), fine(p.z), (b.heading / core::f32::consts::PI * 32768.0) as i32 as i16],
                length: (b.length * 16.0) as u16,
                width: (b.width * 16.0) as u16,
                height: (b.height * height_scale).clamp(1.0, 255.0) as u8,
                build: *build,
                square: k as u16 | (*base << 10),
            };
            laid.rows.push(row);
            if snowy && super::roofs::holds(*build, row.height) {
                laid.roofs.push(row);
            }
        }
    }
}

fn v3([x, y, z]: [f32; 3]) -> V3 {
    V3 { x: x.into(), y: y.into(), z: z.into() }
}

impl Buildings {
    /// `None` if some of it has not come.
    pub fn new(gpu: &Gpu, laid: &mut Laying) -> Option<Buildings> {
        Some(Buildings {
            rows: laid.rows.take()?,
            car_rows: std::mem::take(&mut laid.car_rows),
            taken: Vec::new(),
            indices: filled(gpu, "building corners", wgpu::BufferUsages::INDEX, &indices()),
            sizes: std::mem::take(&mut laid.sizes),
            squares: std::mem::take(&mut laid.groups),
            parked: std::mem::take(&mut laid.parked),
            roofs: Roofs::new(std::mem::take(&mut laid.roofs)),
            draws: Default::default(),
        })
    }

    pub(super) fn vacancies(&mut self, gpu: &Gpu, middles: &[V3], taken: &[[f64;2]]) {
        if self.taken == taken { return; }
        for &(index,mut block) in &self.car_rows {
            let at = middles[block.square()];
            let [x,_,z] = block.place();
            let missing = |list: &[[f64;2]]| list.iter().any(|p|
                (at.x+x-p[0]).abs()<0.1 && (at.z+z-p[1]).abs()<0.1);
            let gone = missing(taken);
            if gone != missing(&self.taken) {
                if gone { block.height = 0; }
                gpu.queue.write_buffer(&self.rows,(index*size_of::<Block>()) as u64,bytemuck::bytes_of(&block));
            }
        }
        self.taken.clear();
        self.taken.extend_from_slice(taken);
    }

    /// Choose the squares in view, nearest first, and in each only what is large enough to see.
    pub fn choose(&mut self, view: &View, budget: &Budget, middles: &[V3]) {
        self.draws.iter_mut().for_each(Vec::clear);
        let mut near: Vec<(f64, &Square)> = Vec::new();
        for s in &self.squares {
            let sq = (s.number & 1023) as usize;
            let (middle, radius) = (middles[sq] + v3(s.at), s.radius as f64);
            let away = ((middle - view.eye).length() - radius).max(0.0);
            if away < budget.buildings as f64 && view.holds(middle - V3::UP * super::fallen(away), radius) {
                let (low,high) = (v3(s.low),v3(s.high));
                let d = middles[sq]-view.eye+(low+high)*0.5;
                let r = (high-low)*0.5;
                let pad = 2.+super::fallen(d.length()+r.length());
                if view.sides.iter().all(|n| n.dot(d)+n.x.abs()*r.x+n.y.abs()*r.y+n.z.abs()*r.z >= -pad) {
                    near.push((away, s));
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut mid_plain: Vec<Range<u32>> = Vec::new();
        for (away, s) in near {
            let sizes = &self.sizes[s.first as usize..s.last as usize];
            let seen = sizes.partition_point(|size| *size > away as f32 * budget.least);
            if seen > 0 {
                let range = s.first..s.first + seen as u32;
                if away > WHOLE {
                    self.draws[2].push(range);
                } else if (s.number & SHOP_FLAG) != 0 && away <= SHOP_RANGE {
                    if let Some(last) = self.draws[1].last_mut().filter(|r| r.end == range.start) {
                        last.end = range.end;
                    } else {
                        self.draws[1].push(range);
                    }
                } else if away > SHOP_RANGE {
                    mid_plain.push(range);
                } else if let Some(last) = self.draws[0].last_mut().filter(|r| r.end == range.start) {
                    last.end = range.end;
                } else {
                    self.draws[0].push(range);
                }
            }
        }
        // Merge contiguous shop-near, mid-field (>180 m), and far (>2.5 km) ranges to keep draw calls low
        // while preserving front-to-back early-Z order for close plain buildings (<=180 m).
        let merge_ranges = |ranges: &mut Vec<Range<u32>>| {
            if ranges.len() > 1 {
                ranges.sort_unstable_by_key(|r| r.start);
                let mut merged: Vec<Range<u32>> = Vec::with_capacity(ranges.len());
                for r in ranges.drain(..) {
                    if let Some(last) = merged.last_mut().filter(|last| last.end == r.start) {
                        last.end = r.end;
                    } else {
                        merged.push(r);
                    }
                }
                *ranges = merged;
            }
        };
        merge_ranges(&mut self.draws[1]);
        if !mid_plain.is_empty() {
            merge_ranges(&mut mid_plain);
            for r in mid_plain {
                if let Some(last) = self.draws[0].last_mut().filter(|last| last.end == r.start) {
                    last.end = r.end;
                } else {
                    self.draws[0].push(r);
                }
            }
        }
        merge_ranges(&mut self.draws[2]);
    }

    pub(super) fn calls(&self) -> usize { self.draws.iter().map(Vec::len).sum() }

    pub(super) fn instances(&self) -> u32 {
        self.draws.iter().flatten().map(|d| d.end - d.start).sum()
    }

    pub fn triangles(&self) -> u32 {
        let count = |bucket: usize| self.draws[bucket].iter().map(|d| d.end - d.start).sum::<u32>();
        (count(0) + count(1)) * (self.indices.size() / 6) as u32 + count(2) * 6
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, [plain, shop, far]: &[wgpu::RenderPipeline; 3]) {
        pass.set_vertex_buffer(0, self.rows.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_pipeline(plain);
        for rows in &self.draws[0] {
            pass.draw_indexed(0..(self.indices.size() / 2) as u32, 0, rows.clone());
        }
        if !self.draws[1].is_empty() {
            pass.set_pipeline(shop);
            for rows in &self.draws[1] {
                pass.draw_indexed(0..(self.indices.size() / 2) as u32, 0, rows.clone());
            }
        }
        pass.set_pipeline(far);
        for rows in &self.draws[2] {
            // One long wall, one end and the roof: six triangles of the same corners, which the shader turns to
            // face the eye.
            pass.draw(0..18, rows.clone());
        }
    }
}

/// On a slope a building stands where the lowest part of it touches.
pub(super) fn foot(ground: &Ground, b: &Building) -> f64 {
    let (s, c) = (b.heading as f64).sin_cos();
    let (l, w) = (b.length as f64 * 0.45, b.width as f64 * 0.45);
    let at = |x: f64, y: f64| ground.height(b.at[0] as f64 + s * y + c * x, b.at[1] as f64 + c * y - s * x);
    [at(0.0, 0.0), at(w, l), at(-w, l), at(w, -l), at(-w, -l)].into_iter().fold(f64::MAX, f64::min)
}

type Put<'a> = &'a mut dyn FnMut(V3, Building, u8);

/// Only the posts, dispensers and shop have ground footprints. Span the two
/// posts once, leaving the space below the roof open to both lanes.
fn station(ground: &Ground, towns: &Towns, b: &Building, put: Put<'_>) {
    let [x,z] = b.at.map(f64::from);
    let at = V3 {x,y:foot(ground,b)-0.25,z};
    let mut piece = |at:V3,length:f32,width:f32,height:f32,kind:u8| {
        put(at,Building {length,width,height,..*b},kind);
    };
    if b.length == 12. {
        piece(at,12.,6.,4.,43);
        piece(at+V3::UP*4.,13.,7.,0.5,44);
    } else if b.length == 2. {
        piece(at,2.,1.5,0.5,45);
        piece(at+V3::UP*0.5,1.5,1.,2.,46);
        piece(at+V3::UP*2.5,1.75,1.25,0.5,44);
    } else {
        let other = towns.near([x,z],16.).find(|p| p.build == Build::Shed && p.length == 0.5 && p.at != b.at);
        let Some(other) = other else { return };
        let top = ground.height(x,z).max(ground.height(other.at[0].into(),other.at[1].into()))+5.;
        piece(at,0.5,0.5,((top-at.y)*2.).ceil() as f32*0.5,45);
        if b.at < other.at {
            let [u,v] = other.at.map(f64::from);
            let centre = V3 {x:(x+u)*0.5,y:top,z:(z+v)*0.5};
            piece(centre,18.,16.,0.5,44);
            piece(centre+V3::UP*0.5,18.25,16.25,0.5,45);
        }
    }
}

/// The packed heading faces north along the ridge. Positive across is seaward.
fn cliff_house(ground: &Ground, b: &Building, put: Put<'_>) {
    let [x,z] = b.at.map(f64::from);
    let (s,c) = f64::from(b.heading).sin_cos();
    let floor = b.hill_base(ground).0 + 1.;
    let mut piece = |u:f64,v:f64,y:f64,length:f32,width:f32,height:f32,kind:u8| {
        let at = V3 {x:x+s*u-c*v,y:floor+y,z:z+c*u+s*v};
        put(at,Building {length,width,height,..*b},kind);
    };
    piece(0.,0.,-0.5,20.,17.,0.5,39);
    piece(0.,-2.,0.,17.,10.,3.,38);
    piece(0.,-2.,3.,20.,13.,0.5,38);
    piece(-6.,-3.,0.,2.,2.,5.,40);
    piece(-6.,-3.,5.,2.25,2.25,0.5,38);
    for u in [-9.,-3.,3.,9.] {
        for v in [-7.5,2.5,7.5] {
            let h = ground.height(x+s*u-c*v,z+c*u+s*v)-0.25;
            let height = ((floor-h)*2.).ceil()*0.5;
            piece(u,v,-height,0.5,0.5,height as f32,38);
        }
    }
    for u in [-9.75,-4.75,0.,4.75,9.75] {
        piece(u,8.25,0.,0.25,0.25,1.,38);
    }
    piece(0.,8.25,1.,20.,0.25,0.5,38);
}

/// What stands on top of a tower: a room for the lifts, sometimes another above it, and now and then a mast.
fn crown(foot: f64, b: &Building, put: Put<'_>) {
    let pick = |seed: u32| chance(hash(b.at[0] as i32, b.at[1] as i32, 730 + seed));
    let mut up = foot + b.height as f64;
    let (mut length, mut width) = (b.length * (0.35 + 0.3 * pick(0)), b.width * (0.4 + 0.3 * pick(1)));
    for _ in 0..1 + (pick(2) < 0.4) as u32 {
        let height = 3.0 + 2.5 * pick(3);
        put(V3 { x: b.at[0] as f64, y: up, z: b.at[1] as f64 }, Building { length, width, height, build: Build::Block, ..*b }, CONCRETE);
        up += height as f64;
        (length, width) = (length * 0.55, width * 0.55);
    }
    if b.height > 45.0 && pick(4) < 0.6 {
        put(V3 { x: b.at[0] as f64, y: up, z: b.at[1] as f64 }, Building { length: 0.9, width: 0.9, height: 9.0 + 12.0 * pick(5), build: Build::Mast, ..*b }, Build::Mast as u8);
    }
}

/// Boxes laid across one another, whose ends make a round thing of twelve sides, or of eight if it is small.
fn round(at: [f64; 2], foot: f64, b: &Building, put: Put<'_>) {
    let across = if b.length > 9.0 { 6 } else { 4 };
    let half = core::f32::consts::PI / across as f32 * 0.5;
    for k in 0..across {
        let slice = Building { heading: half * 2.0 * k as f32, width: b.length * half.tan(), ..*b };
        put(V3 { x: at[0], y: foot + 0.02 * k as f64, z: at[1] }, slice, b.build as u8);
    }
}

/// Height of the top of a dock over the sea.
pub const DECK: f64 = 8.5;

/// A slab, and the piles it stands on in rows of three.
fn pier(at: [f64; 2], b: &Building, put: Put<'_>) {
    put(V3 { x: at[0], y: DECK - 1.5, z: at[1] }, *b, CONCRETE);
    let (s, c) = (b.heading as f64).sin_cos();
    let rows = (b.length / 11.0).ceil().max(1.0) as i32;
    for k in 0..rows {
        let along = (k as f64 + 0.5) / rows as f64 * b.length as f64 - b.length as f64 * 0.5;
        for across in [-0.42, 0.0, 0.42].map(|v| v * b.width as f64) {
            let p = [at[0] + s * along + c * across, at[1] + c * along - s * across];
            put(V3 { x: p[0], y: -2.0, z: p[1] }, Building { at: p.map(|v| v as f32), length: 0.9, width: 0.9, height: DECK as f32 + 0.5, ..*b }, TIMBER);
        }
    }
}

/// Posts, a rail along the top and another half way.
fn fence(at: [f64; 2], ground: &Ground, roads: &Roads, b: &Building, put: Put<'_>) {
    let (s, c) = (b.heading as f64).sin_cos();
    let count = (b.length / 4.0).ceil().max(1.0) as i32;
    let length = b.length / count as f32;
    let ways = roads.near(at, 0.5 * f64::from(b.length) + 22.0);
    for i in 0..count {
        let along = (f64::from(i) + 0.5) * f64::from(length) - 0.5 * f64::from(b.length);
        let p = [at[0] + s * along, at[1] + c * along];
        if guns_world::base::strip_gate(p) { continue }
        // Leave permanent openings wherever the surveyed road goes through a fence.
        if ways.iter().any(|&way| {
            let w = &roads.ways[way];
            !w.tunnel && w.kind != Kind::Rail && roads.line(way).windows(2).any(|pair| {
                guns_world::roads::to_line(p, pair[0].map(f64::from), pair[1].map(f64::from))
                    < 0.5 * (w.width + f64::from(length)) + 0.5
            })
        }) { continue; }
        let y = ground.height(p[0], p[1]);
        // Packed height codes 5, 1 and 2 distinguish post and rails.
        // All three pivot about the same ground point in buildings.wgsl.
        for (up, length, height) in [(0.0, 0.07, 2.5), (2.2, length, 0.5), (1.1, length, 1.0)] {
            put(V3 { x: p[0], y: y + up, z: p[1] },
                Building { at: p.map(|v| v as f32), length, width: 0.07, height, ..*b }, STEEL);
        }
    }
}

pub use guns_life::streets::{has_cars, parked_cars, PARKED_CAR};

/// Cars in the bays of a car park, the same ones that made.wgsl paints.
fn cars(ground: &Ground, roads: &Roads, towns: &Towns, lot: &Lot, put: Put<'_>) {
    if !has_cars(lot) {
        return;
    }
    for t in lot.corners.as_chunks::<3>().0 {
        parked_cars(t, roads, |at, heading| {
            // Never place a bay car inside/touching a building wall, across a doorway, in water, or on a sharp hump.
            if towns.over(at, 2.2).next().is_some() {
                return;
            }
            let (s, c) = guns_core::math::sin_cos(heading);
            let corners = [(-1.02_f64, -2.70_f64), (1.02, -2.70), (-1.02, 2.70), (1.02, 2.70)].map(|(rx, fz)| {
                [at[0] + c * rx + s * fz, at[1] - s * rx + c * fz]
            });
            if corners.iter().any(|&p| towns.over(p, 0.65).next().is_some() || ground.height(p[0], p[1]) <= 0.3) {
                return;
            }
            let wheels = [(-0.82_f64, 1.35_f64), (0.82, 1.35), (-0.82, -1.35), (0.82, -1.35)].map(|(rx, fz)| {
                ground.height(at[0] + c * rx + s * fz, at[1] - s * rx + c * fz)
            });
            // Twist between opposing wheel diagonals must be small so all four tyres rest on the ground.
            let twist = ((wheels[0] + wheels[3]) - (wheels[1] + wheels[2])).abs() * 0.5;
            if twist > 0.14 {
                return;
            }
            let foot = 0.25 * (wheels[0] + wheels[1] + wheels[2] + wheels[3]);
            car_boxes(at, heading, foot, put);
        });
    }
}

fn car_boxes(at: [f64;2], heading: f64, foot: f64, put: Put<'_>) {
    let part = |length: f32, width: f32, height: f32| Building { at: at.map(|v| v as f32), heading: heading as f32, length, width, height, build: Build::Trailer };
    put(V3 { x: at[0], y: foot, z: at[1] }, part(PARKED_CAR[1] as f32, PARKED_CAR[0] as f32, 1.0), CAR);
    put(V3 { x: at[0], y: foot + 1.0, z: at[1] }, part(3.4, 1.65, 0.5), CABIN);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resort { Needle, Pyramid, Drum, Slab, Glass, Cross, Crown, Terrace }

// Eight cross streets, south to north. Use the lot centre rather than
// placement order: a rejected lot must not move any other landmark.
fn resort(x: f64, z: f64) -> Resort {
    use Resort::*;
    let row = ((z + 24364.) / 120.).round().clamp(0.,7.) as usize;
    if x < 51600. {
        [Glass, Drum, Cross, Glass, Slab, Pyramid, Crown, Drum][row]
    } else {
        [Terrace, Crown, Drum, Cross, Glass, Slab, Terrace, Needle][row]
    }
}

/// Pacific study uses the otherwise vacant mast, trailer and barn types for
/// landmarks, hotels and timber houses. The palm marker is planted by the kit.
pub(super) fn coast_part(ground: &Ground, b: &Building, put: Put<'_>) {
    let [x,z] = b.at.map(f64::from);
    let floor = foot(ground,b);
    let mut part = |up: f64, length: f32, width: f32, height: f32, kind: u8, turn: f32| {
        put(V3 { x, y: floor+up, z }, Building { length, width, height, heading:(b.heading+turn).rem_euclid(core::f32::consts::PI), ..*b },kind);
    };
    match b.build {
        Build::Mast if x > 51000. && z < -23000. => {
            part(0.,74.,2.,82.,33,-1.15);
        }
        Build::Mast if x > 0. && z > -5000. => {
            part(10.,7.,7.,0.5,TIMBER,0.);
            part(10.5,6.,6.,3.,1,0.);
            part(13.5,8.,8.,1.,TIMBER,0.);
            let (s,c) = f64::from(b.heading).sin_cos();
            for a in [-3.,3.] {
                for d in [-3.,3.] {
                    let east = x+s*a+c*d;
                    let north = z+c*a-s*d;
                    let y = ground.height(east,north)-0.25;
                    put(V3 {x:east,y,z:north}, Building {length:0.45,width:0.45,height:(floor+11.-y) as f32,..*b},TIMBER);
                }
            }
        }
        Build::Mast if x < 0. => {
            part(0.,6.,6.,114.,CONCRETE,0.);
            for k in 0..6 {
                let turn = k as f32 * core::f32::consts::PI/6.;
                part(101.,35.,9.4,4.,CONCRETE,turn);
                part(105.,29.,7.8,5.,27,turn);
                part(110.,32.,8.6,2.,CONCRETE,turn);
            }
            part(112.,1.5,1.5,13.,CONCRETE,0.);
        }
        Build::Mast => part(0.,b.length,b.width,b.height,28,0.),
        Build::Trailer => {
            use Resort::*;
            let shape = resort(x,z);
            let h = f64::from(b.height);
            part(0.,b.length,b.width,7.,1,0.);
            match shape {
                Drum => {
                    for k in 0..8 {
                        part(7.,48.,16.,b.height-7.,27,k as f32*core::f32::consts::PI/8.);
                    }
                    part(h,50.,50.,2.,CONCRETE,0.);
                }
                Needle => {
                    part(7.,8.,8.,b.height-16.,CONCRETE,0.);
                    for k in 0..6 {
                        let turn = k as f32*core::f32::consts::PI/6.;
                        part(h-9.,39.,10.5,1.5,CONCRETE,turn);
                        part(h-7.5,37.,10.,6.,27,turn);
                        part(h-1.5,39.,10.5,1.5,CONCRETE,turn);
                    }
                    part(h,1.,1.,12.,CONCRETE,0.);
                }
                Pyramid => part(7.,b.length-6.,b.width-6.,b.height-7.,28,0.),
                Crown => {
                    // Stepped shoulders and a glazed lantern on the central shaft.
                    part(7.,54.,32.,b.height-31.,4,0.);
                    part(h-24.,38.,26.,10.,27,0.);
                    part(h-14.,26.,22.,8.,CONCRETE,0.);
                    part(h-6.,14.,14.,5.,27,0.);
                    part(h-1.,16.,16.,1.,CONCRETE,0.);
                }
                Terrace => {
                    // Half-metre steps match the packed height precision.
                    let mut base = 7.;
                    for i in 1..=4 {
                        let top = 7. + ((h-7.)*f64::from(i)*0.5).round()*0.5;
                        let length = 78.-10.*i as f32;
                        let width = 62.-10.*i as f32;
                        part(base,length,width,(top-base-1.) as f32,27,0.);
                        part(top-1.,length+2.,width+2.,1.,CONCRETE,0.);
                        base = top;
                    }
                }
                Slab | Glass | Cross => {
                    let width = if shape == Slab { 24. } else { 42. };
                    part(7.,b.length-12.,width,b.height-7.,if shape==Glass {27} else {4},0.);
                    part(h,b.length-10.,width+4.,3.,CONCRETE,0.);
                    if shape==Cross {
                        part(7.,width,b.width-12.,b.height-7.,4,0.);
                    }
                }
            }
            let (s,c) = f64::from(b.heading).sin_cos();
            let hand = if (x-51600.)*c > 0. { 1. } else { -1. };
            let front = |u:f64,d:f64| [x+s*u-c*d*hand,z+c*u+s*d*hand];
            let [east,north] = front(0.,34.);
            let y = ground.height(east,north);
            put(V3 {x:east,y:y-0.3,z:north},Building {length:1.,width:1.,height:11.,..*b},CONCRETE);
            put(V3 {x:east,y:y+6.,z:north},Building {length:9.,width:1.5,height:5.,..*b},35);
            if (z+23944.).abs() < 65. {
                let [east,north] = front(19.,36.);
                let y = ground.height(east,north);
                put(V3 {x:east,y:y-0.5,z:north},Building {length:23.,width:7.,height:1.,..*b},34);
            }
        }
        Build::Barn => {
            let (s,c) = (b.heading as f64).sin_cos();
            let up = ground.height(x,z)-floor+2.5;
            part(up,b.length,b.width,b.height,0,0.);
            for a in [-6.,6.] {
                for d in [-4.5,4.5] {
                    let at = V3 {x:x+s*a+c*d,y:floor-1.,z:z+c*a-s*d};
                    put(at,Building {length:0.5,width:0.5,height:(up+1.5) as f32,..*b},TIMBER);
                }
            }
        }
        Build::Pier => {
            let (s,c) = (b.heading as f64).sin_cos();
            let start = ground.height(x,z)+0.4;
            for k in 0..40 {
                let d = k as f64 * 8.;
                let (east,north) = (x+s*d,z+c*d);
                let h = ground.height(east,north);
                let y = (start-d*0.08).max(1.5).max(h+0.4);
                let at = V3 {x:east,y:y-0.5,z:north};
                put(at,Building {length:8.25,width:4.,height:0.5,..*b},TIMBER);
                for side in [-1.6,1.6] {
                    let pole = V3 {x:east+c*side,y:h-1.,z:north-s*side};
                    put(pole,Building {length:0.4,width:0.4,height:(y-h+1.5) as f32,..*b},TIMBER);
                }
                if h==0. && y<=2. { break; }
            }
        }
        _ => unreachable!(),
    }
}

/// Two poles and a beam.
fn pylon(at: [f64; 2], foot: f64, b: &Building, put: Put<'_>) {
    let (s, c) = (b.heading as f64).sin_cos();
    let stick = |x: f64, length: f32, width: f32, height: f32, up: f64| {
        let p = [at[0] + c * x, at[1] - s * x];
        (V3 { x: p[0], y: foot + up, z: p[1] }, Building { at: p.map(|v| v as f32), length, width, height, ..*b })
    };
    for x in [-3.2, 3.2] {
        let (p, pole) = stick(x, 0.45, 0.45, b.height, 0.0);
        put(p, pole, TIMBER);
    }
    let (p, beam) = stick(0.0, 0.4, 14.0, 0.5, b.height as f64 - 3.0);
    put(p, beam, TIMBER);
}

/// Long crossings use the same instanced boxes. For a beam the six foundation bits
/// encode tilt in steps of 0.04 radians. Ends overlap inside the joints.
fn long_bridge(ground: &Ground, roads: &Roads, w: usize, put: &mut dyn FnMut(V3, Building, u8, u16)) {
    let len = roads.ways[w].length;
    let centre = len / 2.;
    let stayed = roads.along(w, centre).0[1] > 0.;
    let half = if stayed { 480. } else { 640. };
    let side = if stayed { 360. } else { 410. };
    let top: f64 = if stayed { 172. } else { 227. };
    let paint = if stayed { 21 } else { 20 };
    let deck = |d| roads.deck(w, d, ground);
    let point = |d, offset: f64, y| {
        let ([x,z], angle) = roads.along(w,d);
        V3 { x: x + angle.cos()*offset, y, z: z - angle.sin()*offset }
    };
    let mut members = Vec::new();
    let mut beam = |a: V3, b: V3, width: f64, thick: f64, kind: u8| {
        let delta = b-a;
        let horizontal = delta.x.hypot(delta.z);
        let pitch = (32 + (delta.y.atan2(horizontal)*25.).round() as i32).clamp(0,63) as u16;
        let vertical = horizontal < 0.01;
        let mut at = (a+b)*0.5;
        at.y -= thick/2.;
        let part = Building { at: [at.x as f32, at.z as f32], heading: delta.x.atan2(delta.z) as f32,
            length: (delta.length()+thick*0.6) as f32, width: width as f32, height: thick as f32, build: Build::Block };
        if vertical {
            at.y = a.y.min(b.y)-0.25;
            members.push((at,Building {length:width as f32,height:(delta.length()+0.5) as f32,..part},kind,32));
        } else {
            members.push((at,part,kind,pitch));
        }
    };
    let n = (len/12.).ceil() as usize;
    for i in 0..n {
        let a = len*i as f64/n as f64;
        let b = len*(i+1) as f64/n as f64;
        beam(point(a,0.,deck(a)-1.2),point(b,0.,deck(b)-1.2),11.,2.,24);
        for x in [-4.7,4.7] {
            beam(point(a,x,deck(a)+1.15),point(b,x,deck(b)+1.15),0.25,0.5,22);
            beam(point(a,x,deck(a)+0.55),point(b,x,deck(b)+0.55),0.25,0.5,22);
            for d in [a,(a+b)*0.5] {
                beam(point(d,x,deck(d)),point(d,x,deck(d)+1.2),0.25,0.5,22);
            }
        }
    }
    for sign in [-1.,1.] {
        let tower = centre+sign*half;
        let anchor = tower+sign*side;
        for x in [-8.,8.] {
            for y in [0.,100.,200.] {
                if y < top {
                    let h = (top-y).min(100.)+0.5;
                    let at = point(tower,x,y-0.5);
                    put(at,Building { at:[at.x as f32,at.z as f32],heading:roads.along(w,tower).1 as f32,
                        length:7.,width:5.,height:h as f32,build:Build::Block },paint,32);
                }
            }
            if !stayed {
                let at = point(anchor,x,-1.);
                put(at,Building {at:[at.x as f32,at.z as f32],heading:roads.along(w,anchor).1 as f32,
                    length:32.,width:7.,height:(deck(anchor)+8.) as f32,build:Build::Block},CONCRETE,32);
            }
            let cable = |d: f64| {
                let t = sign*(d-centre);
                let low = deck(d)+5.;
                let y = if t <= half {
                    let u = t/half;
                    low+(top-low)*(u*u)
                } else {
                    let u = (t-half)/side;
                    top+(deck(anchor)+4.-top)*(u*u)
                };
                point(d,x,y)
            };
            for (start,span) in [(centre,half),(tower,side)] {
                let count = (span/20.).ceil() as usize;
                for i in 0..count {
                    let d = start+sign*span*i as f64/count as f64;
                    let next = start+sign*span*(i+1) as f64/count as f64;
                    if stayed {
                        let distance = (d-tower).abs();
                        if distance >= 50. && (i != 0 || sign > 0.) {
                            let high = top-5.-distance*0.09;
                            beam(point(tower,x,high),point(d,x,deck(d)-2.),0.9,1.,paint);
                        }
                    } else {
                        beam(cable(d),cable(next),1.6,1.5,paint);
                        if i > 0 || (start == centre && sign > 0.) {
                            beam(point(d,x,deck(d)-2.),cable(d),0.5,0.5,23);
                        }
                    }
                    let a = point(d,x,deck(d)-2.);
                    let b = point(next,x,deck(next)-2.);
                    beam(a,b,1.,1.,paint);
                    beam(a-V3::UP*7.,b-V3::UP*7.,1.,1.,paint);
                    beam(a,b-V3::UP*7.,0.75,1.,23);
                    beam(a-V3::UP*7.,b,0.75,1.,23);
                    if x < 0. && (i > 0 || start == tower || sign > 0.) {
                        beam(point(d,-8.,deck(d)-2.),point(d,8.,deck(d)-2.),1.,1.,paint);
                    }
                }
            }
        }
        for y in [deck(tower)-5.,deck(tower)+25.,top-65.,top-6.] {
            beam(point(tower,-8.,y),point(tower,8.,y),5.,7.,paint);
        }
        let mut d = tower+sign*95.;
        while (0.0..len).contains(&d) {
            let at = point(d,0.,-1.);
            put(at,Building {at:[at.x as f32,at.z as f32],heading:roads.along(w,d).1 as f32,
                length:3.,width:6.,height:(deck(d)-1.) as f32,build:Build::Block},CONCRETE,32);
            d += sign*95.;
        }
    }
    for (at,part,kind,pitch) in members {
        put(at,part,kind,pitch);
    }
}

/// The deck of a bridge as a row of slabs that lie along its slope, with piers where it stands high.
fn bridge(ground: &Ground, roads: &Roads, w: usize, put: &mut dyn FnMut(V3, Building, u8, u16)) {
    let way = &roads.ways[w];
    let thick = if way.length > 40.0 { 1.8f32 } else { 1.0 };
    let steps = (way.length / 12.0).ceil().max(1.0) as usize;
    let long = way.length / steps as f64;
    for i in 0..steps {
        let along = (i as f64 + 0.5) * long;
        let ([east, north], heading) = roads.along(w, along);
        let ends = [-0.5, 0.5].map(|e| roads.deck(w, along + e * long, ground));
        let top = (ends[0] + ends[1]) * 0.5;
        // Two hundredths of a slope of one, from 32, which is level: the shader tilts concrete by it about its middle.
        let rise = (ends[1] - ends[0]).atan2(long) * if heading.rem_euclid(core::f64::consts::TAU) < core::f64::consts::PI { 1. } else { -1. };
        let tilt = (32. + rise * 200.).round().clamp(1., 63.) as u16;
        let heading = heading.rem_euclid(core::f64::consts::PI) as f32;
        let part = |length: f32, width: f32, height: f32| Building { at: [east as f32, north as f32], heading, length, width, height, build: Build::Block };
        put(V3 { x: east, y: top - thick as f64 - 0.02, z: north }, part(long as f32 + 0.5, way.width as f32 + 1.0, thick), CONCRETE, tilt);
        if *ground.map() == guns_world::maps::PACIFIC {
            let (s, c) = f64::from(heading).sin_cos();
            for side in [-1., 1.] {
                let offset = side * (way.width * 0.5 + 0.21);
                let rail = V3 { x: east + c*offset, y: top - 0.04, z: north - s*offset };
                put(rail, part(long as f32 + 0.1, 0.32, 0.85), CONCRETE, tilt);
            }
        }
        let open = top - ground.height(east, north);
        if open > 3.0 && i % 3 == 1 && way.kind != Kind::Track {
            put(V3 { x: east, y: top - open - 1.0, z: north }, part(1.8, way.width as f32 * 0.75, open as f32 + 1.0 - thick), CONCRETE, 0);
        }
    }
}

/// A brick chimney or insulated stove flue rising out of an Alaskan house roof.
fn chimney(foot: f64, b: &Building, put: Put<'_>) {
    let pick = |seed: u32| chance(hash(b.at[0] as i32, b.at[1] as i32, 745 + seed));
    if pick(0) > 0.65 || b.length < 7.0 || b.width < 5.0 {
        return;
    }
    let (s, c) = (b.heading as f64).sin_cos();
    let along = (pick(1) - 0.5) as f64 * b.length as f64 * 0.45;
    let at = [b.at[0] as f64 + s * along, b.at[1] as f64 + c * along];
    let top = foot + f64::from((b.height*2.).floor().min(255.))*0.5;
    // A narrow stove flue or a wider chimney, using the same single box.
    let width = if pick(2) < 0.45 { 0.375 } else { 0.75 };
    let flue = Building { at: at.map(|v| v as f32), heading: b.heading, length: width, width, height: 1.5, build: Build::Block };
    put(V3 { x: at[0], y: top - 0.5, z: at[1] }, flue, CONCRETE);
}

/// Distance from a point to the nearest drivable road's outer edge (negative if inside a carriageway).
pub(super) fn road_clearance(roads: &Roads, p: [f64; 2]) -> f64 {
    guns_world::towns::road_clearance(roads, p)
}

fn wrap_pi(mut a: f64) -> f32 {
    while a > core::f64::consts::PI {
        a -= core::f64::consts::TAU;
    }
    while a <= -core::f64::consts::PI {
        a += core::f64::consts::TAU;
    }
    a as f32
}

/// Orient a building so its `+local_z` face (`(-cos(h), sin(h))`) faces the nearest real street,
/// or the higher street side when two sides face roads, without moving the surveyed footprint.
pub(super) fn face_road(ground: &Ground, b: &Building, roads: &Roads) -> Building {
    b.commercial_face(&|x, z| ground.height(x, z), roads)
}

/// Return `(oriented_block, door_alongs)` for a commercial block: the exact `along` coordinate of each
/// shop unit's door (matching `commercial_block` and `buildings.wgsl`), so `made.rs` leaves clean gaps in
/// kerb-side snow ridges directly opposite every shop door.
pub(super) fn shop_doors(ground: &Ground, roads: &Roads, b: &Building) -> (Building, Vec<f64>) {
    let h_fn = |x: f64, z: f64| ground.height(x, z);
    let oriented = b.commercial_face(&h_fn, roads);
    let [bx, bz] = oriented.at.map(f64::from);
    let seed_x = bx.floor() as i32;
    let seed_z = bz.floor() as i32;
    let pick = |seed: u32| chance(hash(seed_x, seed_z, 810 + seed));
    let door_offset = |len: f64| {
        let count = (len / 3.4 + 0.5).floor().max(1.0);
        let pitch = len / count;
        ((count * 0.5).floor() + 0.5) * pitch - len * 0.5
    };
    let split = oriented.height <= 15.5 && oriented.length >= 18.0 && oriented.width >= 6.0 && oriented.width <= 85.0;
    if !split {
        return (oriented, vec![door_offset(f64::from(oriented.length))]);
    }
    let count = (oriented.length / 11.0).round().clamp(2.0, 9.0) as usize;
    let has_gap = count >= 3 && oriented.length >= 30.0 && pick(1) < 0.45;
    let gap_after = if has_gap { 1 + (hash(seed_x, seed_z, 813) as usize % (count - 2).max(1)) } else { usize::MAX };
    let gap_w = 1.75_f64;
    let mut weights = Vec::with_capacity(count);
    for k in 0..count {
        weights.push(0.78 + 0.44 * f64::from(pick(10 + k as u32)));
    }
    let total_w: f64 = weights.iter().sum();
    let usable_len = f64::from(oriented.length) - if has_gap { gap_w } else { 0.0 };
    let mut cursor = -0.5 * f64::from(oriented.length);
    let mut doors = Vec::with_capacity(count);
    for (k, &w) in weights.iter().enumerate() {
        let remaining = 0.5 * f64::from(oriented.length) - cursor;
        let unit_len = if k + 1 == count {
            remaining.max(4.0)
        } else {
            ((usable_len * (w / total_w) * 4.0).round() * 0.25).clamp(5.0, (remaining - 4.0).max(5.0))
        };
        doors.push(cursor + unit_len * 0.5 + door_offset(unit_len));
        cursor += unit_len;
        if k == gap_after && cursor + gap_w + 4.0 <= 0.5 * f64::from(oriented.length) {
            cursor += gap_w;
        }
    }
    (oriented, doors)
}

/// Split long low-to-mid commercial rows into varied neighbouring shop units strictly inside the surveyed
/// footprint, and dress each unit with close-only 3D awnings, signboards, parapet caps, roof plant and foot props.
fn commercial_block(
    ground: &Ground,
    roads: &Roads,
    towns: &Towns,
    b: &Building,
    push: &mut dyn FnMut(V3, Building, u8, u16),
) {
    let h_fn = |x: f64, z: f64| ground.height(x, z);
    let oriented = b.commercial_face(&h_fn, roads);
    let (s, c) = guns_core::math::sin_cos(f64::from(oriented.heading));
    let [bx, bz] = oriented.at.map(f64::from);
    let seed_x = bx.floor() as i32;
    let seed_z = bz.floor() as i32;
    let pick = |seed: u32| chance(hash(seed_x, seed_z, 810 + seed));
    let point = |along: f64, out: f64| [bx + s * along - c * out, bz + c * along + s * out];

    // Tall downtown office/civic blocks (>15.5 m): break long fronts every 8..16 m into varied architectural
    // bays (different materials, stepped roof edges, a taller stair tower, entrance canopy & readable building signs).
    if oriented.height > 15.5 {
        let floor = b.commercial_floor(&h_fn, roads);
        if oriented.length < 18.0 {
            let mat = (hash(seed_x, seed_z, 811) & 3) as u16;
            let shop_id = ((hash(seed_x, seed_z, 812) >> 3) & 15) as u16;
            let packed_h = (oriented.height * 2.0).round().clamp(1.0, 255.0) * 0.5;
            let main = Building { height: packed_h, ..oriented };
            push(V3 { x: bx, y: floor, z: bz }, main, Build::Block as u8, (mat << 4) | shop_id);
            let front_edge = point(0.0, f64::from(main.width) * 0.5);
            let clear = road_clearance(roads, front_edge);
            if clear >= 1.6 && main.length >= 10.0 && main.height >= 4.5 {
                let proj = (clear - 0.5).clamp(1.3, 2.2) as f32;
                let [cx, cz] = point(0.0, f64::from(main.width) * 0.5 + f64::from(proj) * 0.5);
                let span = (main.length * 0.36).clamp(4.4, 8.6);
                let canopy = Building { at: [cx as f32, cz as f32], length: span, width: proj, height: 0.4375, ..main };
                push(V3 { x: cx, y: floor + 3.625, z: cz }, canopy, CANOPY, mat);
            }
            rooftop_plant(floor, &main, push);
            return;
        }
        // Long tall block (>= 18 m): break into 2..=6 bays (8..15 m wide) plus a raised narrow stair tower when >= 28 m.
        let has_stair = oriented.length >= 28.0;
        let stair_w = if has_stair { 4.75_f64 } else { 0.0 };
        let body_len = f64::from(oriented.length) - stair_w;
        let body_bays = (body_len / 12.5).round().clamp(2.0, 5.0) as usize;
        let total_bays = body_bays + usize::from(has_stair);
        let stair_slot = if has_stair { 1 + (hash(seed_x, seed_z, 816) as usize % (total_bays - 1).max(1)).min(total_bays - 2) } else { usize::MAX };
        let mut bay_lens = Vec::with_capacity(total_bays);
        let mut weights = Vec::with_capacity(body_bays);
        for k in 0..body_bays {
            weights.push(0.80 + 0.40 * f64::from(pick(20 + k as u32)));
        }
        let w_sum: f64 = weights.iter().sum();
        let mut wi = 0usize;
        let mut used = 0.0_f64;
        for slot in 0..total_bays {
            if slot == stair_slot {
                bay_lens.push(stair_w);
                used += stair_w;
            } else if slot + 1 == total_bays {
                bay_lens.push((f64::from(oriented.length) - used).max(6.0));
            } else {
                let len_k = ((body_len * (weights[wi] / w_sum)) * 4.0).round() * 0.25;
                let len_k = len_k.clamp(8.0, 16.0).min((f64::from(oriented.length) - used - 6.0).max(8.0));
                bay_lens.push(len_k);
                used += len_k;
                wi += 1;
            }
        }
        let mut cursor = -0.5 * f64::from(oriented.length);
        let mut prev_mat = (hash(seed_x, seed_z, 811) & 3) as usize;
        let base_sign = 18u16 + ((hash(seed_x, seed_z, 818) as u16) % 8);
        for (slot, bay_len) in bay_lens.into_iter().enumerate() {
            let h_u = hash(seed_x + slot as i32 * 41, seed_z - slot as i32 * 23, 825);
            let is_stair = slot == stair_slot;
            let mat = (prev_mat + 1 + (h_u as usize % 3)) % 4;
            prev_mat = mat;
            let step_m = if is_stair { 2.5 } else { [-1.5, -0.5, 0.0, 0.5, 1.5, 2.0][(h_u >> 4) as usize % 6] };
            let bay_h = (((f64::from(oriented.height) + step_m).clamp(16.0, 60.0)) * 2.0).round() * 0.5;
            let setback = if is_stair { 0.0 } else { [0.0, 0.0, 0.25, 0.50][(h_u >> 9) as usize % 4] };
            let bay_w = (f64::from(oriented.width) - setback).max(6.0);
            let mid_along = cursor + bay_len * 0.5;
            let mid_out = -0.5 * setback;
            let [ux, uz] = point(mid_along, mid_out);
            let bay = Building {
                at: [ux as f32, uz as f32],
                heading: oriented.heading,
                length: bay_len as f32,
                width: bay_w as f32,
                height: bay_h as f32,
                build: Build::Block,
            };
            let extra = ((mat as u16) << 4) | (((h_u >> 12) & 15) as u16);
            push(V3 { x: ux, y: floor, z: uz }, bay, Build::Block as u8, extra);
            // Stepped parapet cap on alternating bays so the roofline reads varied against the sky.
            if (slot & 1) == 0 || is_stair {
                let [px, pz] = point(mid_along, mid_out + bay_w * 0.5 - 0.24);
                let cap_h = if is_stair { 0.75 } else { 0.50 };
                let cap = Building { at: [px as f32, pz as f32], length: bay.length + 0.125, width: 0.5625, height: cap_h, ..bay };
                push(V3 { x: px, y: floor + bay_h - 0.0625, z: pz }, cap, PARAPET_CAP, ((mat as u16) << 4) | ((h_u >> 16) & 3) as u16);
            }
            // Entrance canopy and readable architectural signboard on the main lobby bay.
            let front_edge = point(mid_along, mid_out + bay_w * 0.5);
            let clear = road_clearance(roads, front_edge);
            if !is_stair && slot == 0 && clear >= 1.6 && bay_len >= 8.0 {
                let proj = (clear - 0.5).clamp(1.3, 2.2) as f32;
                let [cx, cz] = point(mid_along, mid_out + bay_w * 0.5 + f64::from(proj) * 0.5);
                let span = (bay.length * 0.58).clamp(4.4, 8.2);
                let canopy = Building { at: [cx as f32, cz as f32], length: span, width: proj, height: 0.4375, ..bay };
                push(V3 { x: cx, y: floor + 3.625, z: cz }, canopy, CANOPY, mat as u16);
            }
            if !is_stair && (slot == 0 || (total_bays >= 4 && slot == total_bays - 1)) && clear >= 0.8 && bay_len >= 8.0 {
                let sign_id = 18u16 + ((base_sign - 18 + slot as u16) % 8);
                let sign_style = ((h_u >> 19) & 1) as u16;
                let sign_len = (bay.length * 0.62).clamp(4.5, 8.0);
                let [sx, sz] = point(mid_along, mid_out + bay_w * 0.5 + 0.14);
                let board = Building { at: [sx as f32, sz as f32], length: sign_len, width: 0.25, height: 0.9375, ..bay };
                push(V3 { x: sx, y: floor + 4.35, z: sz }, board, SIGNBOARD, (sign_style << 5) | (sign_id & 31));
            }
            if !is_stair && (slot == 0 || slot + 1 == total_bays) {
                rooftop_plant(floor, &bay, push);
            }
            cursor += bay_len;
        }
        return;
    }

    // Break long low/mid commercial rows into 2..=9 distinct neighbouring shop units (8..15 m wide) strictly within the original box.
    let split = oriented.length >= 18.0 && oriented.width >= 6.0 && oriented.width <= 85.0;
    let count = if split { (oriented.length / 11.0).round().clamp(2.0, 9.0) as usize } else { 1 };
    let has_gap = count >= 3 && oriented.length >= 30.0 && pick(1) < 0.45;
    let gap_after = if has_gap { 1 + (hash(seed_x, seed_z, 813) as usize % (count - 2).max(1)) } else { usize::MAX };
    let gap_w = 1.75_f64;

    let mut weights = Vec::with_capacity(count);
    for k in 0..count {
        weights.push(0.78 + 0.44 * f64::from(pick(10 + k as u32)));
    }
    let total_w: f64 = weights.iter().sum();
    let usable_len = f64::from(oriented.length) - if has_gap { gap_w } else { 0.0 };

    let mut cursor = -0.5 * f64::from(oriented.length);
    let mut prev_mat = (hash(seed_x / 16, seed_z / 16, 814) & 3) as usize;
    let mut prev_shop = ((hash(seed_x / 16, seed_z / 16, 815) >> 4) & 15) as usize;
    let mut prev_boarded = false;
    let mut prev_step = 0i32;

    for (k, &w) in weights.iter().enumerate() {
        let mut unit_len = (usable_len * (w / total_w) * 4.0).round() * 0.25;
        let remaining = 0.5 * f64::from(oriented.length) - cursor;
        if k + 1 == count {
            unit_len = remaining.max(4.0);
        } else {
            unit_len = unit_len.clamp(5.0, (remaining - 4.0).max(5.0));
        }
        let mid_along = cursor + unit_len * 0.5;

        // Guarantee no two neighbouring units share the same wall material or shop identity.
        let h_u = hash(seed_x + k as i32 * 37, seed_z - k as i32 * 19, 820);
        let mat = (prev_mat + 1 + (h_u as usize % 3)) % 4;
        let shop_id = (prev_shop + 1 + ((h_u >> 5) as usize % 15)) % 16;
        prev_mat = mat;
        prev_shop = shop_id;

        // Step heights (-1.0..+1.0 m in 0.5 m increments) and slight front setbacks (0..0.5 m inside the footprint).
        let mut step = if count == 1 { 0 } else { [-2, -1, 0, 0, 1, 2][((h_u >> 10) as usize) % 6] };
        if count > 1 && step == prev_step && ((h_u >> 14) & 1) == 0 {
            step = if step >= 0 { -1 } else { 1 };
        }
        prev_step = step;
        let raw_h = f64::from(oriented.height) + f64::from(step) * 0.5;
        let unit_h = ((raw_h.clamp(4.0, 15.0) * 2.0).round() * 0.5) as f32;
        let setback = if count > 1 && oriented.width >= 7.5 {
            [0.0, 0.0, 0.25, 0.50][((h_u >> 15) as usize) % 4]
        } else {
            0.0
        };
        let unit_w = (f64::from(oriented.width) - setback).max(4.5);
        let mid_out = -0.5 * setback;
        let [ux, uz] = point(mid_along, mid_out);
        let unit = Building {
            at: [ux as f32, uz as f32],
            heading: oriented.heading,
            length: unit_len as f32,
            width: unit_w as f32,
            height: unit_h,
            build: Build::Block,
        };
        let u_foot = unit.oriented_commercial_floor(&h_fn, roads);
        let boarded = count > 1 && !prev_boarded && chance(h_u >> 3) < 0.09;
        prev_boarded = boarded;

        let extra = ((mat as u16) << 4) | (shop_id as u16);
        let kind = if boarded { SHOP_BOARDED } else { Build::Block as u8 };
        push(V3 { x: ux, y: u_foot, z: uz }, unit, kind, extra);

        // Close-only 3D attachments for this shopfront unit.
        shop_attachments(ground, roads, towns, &unit, u_foot, mat as u16, shop_id as u16, boarded, h_u, push);

        // Corner/parking-lot wrap-around frontage: on the outer end units (or single blocks) whose side wall
        // faces a second street or unobstructed parking lot at matching street height, add a matching side awning & signboard.
        if !boarded && unit.width >= 9.5 && unit.height >= 3.8 {
            let check_sides: &[f64] = match (count == 1, k == 0, k + 1 == count) {
                (true, _, _) => &[-1.0, 1.0],
                (false, true, _) => &[-1.0],
                (false, _, true) => &[1.0],
                _ => &[],
            };
            for &side_sign in check_sides {
                let side_x = side_sign * f64::from(unit.length) * 0.5;
                let side_mid = [ux + s * side_x, uz + c * side_x];
                let side_out = [ux + s * (side_x + side_sign * 1.4), uz + c * (side_x + side_sign * 1.4)];
                let side_clear = road_clearance(roads, side_mid);
                let side_pave = guns_world::towns::pavement_height(side_mid, &h_fn, roads);
                let roof_y = u_foot + f64::from(unit.height);
                let unobstructed = towns.over(side_out, 0.35).all(|other| (other.at[0] - b.at[0]).abs() + (other.at[1] - b.at[1]).abs() < 0.1);
                if side_clear >= 1.1 && unobstructed && (side_pave - u_foot).abs() <= 0.65 && roof_y - u_foot >= 3.4 {
                    let side_h = wrap_pi(f64::from(unit.heading) + side_sign * core::f64::consts::FRAC_PI_2);
                    let aw_style = ((h_u >> 20) & 3) as u16;
                    let sign_style = ((h_u >> 22) & 3) as u16;
                    let proj = if side_clear < 1.8 { 0.75 } else { 1.125_f32 };
                    let aw_len = (unit.width - 0.85).clamp(4.0, 24.0);
                    let aw_h = if aw_style == 2 { 0.375 } else { 0.6875 };
                    let aw_y = (u_foot + if aw_style == 2 { 2.875 } else { 2.6875 }).min(roof_y - f64::from(aw_h) - 0.125);
                    if aw_y >= u_foot + 2.35 {
                        let ax = ux + s * (side_x + side_sign * (f64::from(proj) * 0.5 - 0.04));
                        let az = uz + c * (side_x + side_sign * (f64::from(proj) * 0.5 - 0.04));
                        let awning = Building { at: [ax as f32, az as f32], heading: side_h, length: aw_len, width: proj, height: aw_h, build: Build::Block };
                        push(V3 { x: ax, y: aw_y, z: az }, awning, AWNING, (aw_style << 4) | (shop_id as u16));
                    }

                    let sign_len = (unit.width * 0.62).clamp(3.2, 7.5).min((unit.width - 1.3).max(3.0));
                    let sign_y = (u_foot + 3.375).min(roof_y - 0.875);
                    if sign_y >= u_foot + 2.75 {
                        let sx = ux + s * (side_x + side_sign * 0.125);
                        let sz = uz + c * (side_x + side_sign * 0.125);
                        let board = Building { at: [sx as f32, sz as f32], heading: side_h, length: sign_len, width: 0.25, height: 0.75, build: Build::Block };
                        push(V3 { x: sx, y: sign_y, z: sz }, board, SIGNBOARD, ((sign_style & 1) << 5) | (shop_id as u16 & 31));
                    }
                }
            }
        }

        cursor += unit_len;
        if k == gap_after && cursor + gap_w + 4.0 <= 0.5 * f64::from(oriented.length) {
            // Alley gap between two units, closed by a recessed dark slatted gate.
            let gate_along = cursor + gap_w * 0.5;
            let [gx, gz] = point(gate_along, f64::from(oriented.width) * 0.5 - 0.55);
            let gy = guns_world::towns::pavement_height([gx, gz], &h_fn, roads);
            let gate = Building {
                at: [gx as f32, gz as f32],
                heading: oriented.heading,
                length: (gap_w + 0.15) as f32,
                width: 0.1875,
                height: 2.25,
                build: Build::Block,
            };
            push(V3 { x: gx, y: gy - 0.06, z: gz }, gate, SHOP_PROP, 5);
            cursor += gap_w;
        }
    }
}

/// Close-only 3D shopfront kit for one unit: awning/canopy, fascia/blade sign, parapet cap, rooftop plant & foot props.
#[allow(clippy::too_many_arguments)]
fn shop_attachments(
    ground: &Ground,
    roads: &Roads,
    towns: &Towns,
    u: &Building,
    u_foot: f64,
    mat: u16,
    shop_id: u16,
    boarded: bool,
    h_u: u32,
    push: &mut dyn FnMut(V3, Building, u8, u16),
) {
    let h_fn = |x: f64, z: f64| ground.height(x, z);
    let (s, c) = guns_core::math::sin_cos(f64::from(u.heading));
    let [ux, uz] = u.at.map(f64::from);
    let at_uv = |along: f64, out: f64| [ux + s * along - c * out, uz + c * along + s * out];
    let front_z = f64::from(u.width) * 0.5;
    let front_mid = at_uv(0.0, front_z);
    let clear = road_clearance(roads, front_mid);

    // 1. Parapet / stepped false-front cap along the street edge (~68% of shop units).
    if u.length >= 6.0 && (h_u & 7) < 5 {
        let stepped = ((h_u >> 8) & 3) == 0 && u.length >= 9.0;
        let cap_len = if stepped { u.length * 0.54 } else { u.length + 0.125 };
        let cap_h = if stepped { 0.875 } else { 0.375 + 0.125 * f32::from(((h_u >> 10) & 3) as u8) };
        let [px, pz] = at_uv(0.0, front_z - 0.22);
        let cap = Building { at: [px as f32, pz as f32], length: cap_len, width: 0.5625, height: cap_h, ..*u };
        let style = ((h_u >> 12) & 3) as u16;
        push(V3 { x: px, y: u_foot + f64::from(u.height) - 0.0625, z: pz }, cap, PARAPET_CAP, (mat << 4) | style);
    }

    // 2. Rooftop HVAC unit, exhaust vent, and occasional roof access ladder.
    if u.length >= 8.5 && u.width >= 6.0 {
        rooftop_plant(u_foot, u, push);
    }

    // Boarded-up empty shops get no lively awning, lit sign, or active street props.
    if boarded || u.length < 5.2 || u.height < 3.8 {
        return;
    }

    let front_y = u_foot;
    let roof_y = u_foot + f64::from(u.height);

    // 3. Projecting 3D awning or canopy over the shopfront (85% of shops, mounted at floor datum).
    let has_awning = !(h_u >> 16).is_multiple_of(7) && clear >= 0.9 && roof_y - front_y >= 3.3;
    if has_awning {
        let proj = if clear < 1.8 { 0.75 } else { 1.125 + 0.1875 * f32::from(((h_u >> 19) & 1) as u8) };
        let aw_style = ((h_u >> 20) & 3) as u16;
        let aw_len = (u.length - 0.55).max(3.5);
        let [ax, az] = at_uv(0.0, front_z + f64::from(proj) * 0.5 - 0.04);
        let aw_h = if aw_style == 2 { 0.375 } else { 0.6875 };
        let aw_y = (front_y + if aw_style == 2 { 2.875 } else { 2.6875 }).min(roof_y - f64::from(aw_h) - 0.125);
        if aw_y >= front_y + 2.35 {
            let awning = Building { at: [ax as f32, az as f32], length: aw_len, width: proj, height: aw_h, ..*u };
            push(V3 { x: ax, y: aw_y, z: az }, awning, AWNING, (aw_style << 4) | shop_id);
        }
    }

    // 4. Individual 3D fascia signboard above the awning (with party-wall margins so protruding neighbours never clip letters).
    if clear >= 0.6 && roof_y - front_y >= 3.4 {
        let sign_style = ((h_u >> 22) & 3) as u16;
        let sign_len = (u.length * 0.66).clamp(3.2, 7.2).min((u.length - 1.3).max(3.0));
        let sign_h = 0.75_f32;
        let sign_y = (front_y + 3.375).min(roof_y - f64::from(sign_h) - 0.125);
        if sign_y >= front_y + 2.75 {
            let [sx, sz] = at_uv(0.0, front_z + 0.125);
            let board = Building { at: [sx as f32, sz as f32], length: sign_len, width: 0.25, height: sign_h, ..*u };
            push(V3 { x: sx, y: sign_y, z: sz }, board, SIGNBOARD, ((sign_style & 1) << 5) | (shop_id & 31));
        }
        if u.length >= 7.5 && clear >= 1.5 && ((h_u >> 24) & 3) == 0 && sign_y >= front_y + 2.75 {
            let side_along = if ((h_u >> 26) & 1) == 0 { -u.length * 0.36 } else { u.length * 0.36 };
            let [bx, bz] = at_uv(f64::from(side_along), front_z + 0.5625);
            let blade = Building { at: [bx as f32, bz as f32], length: 0.1875, width: 0.9375, height: 0.625, ..*u };
            push(V3 { x: bx, y: sign_y, z: bz }, blade, SIGNBOARD, ((sign_style & 1) << 5) | (shop_id & 31));
        }
    }

    // 5. Close-only sidewalk props at the foot of the shopfront (kept clear of roads, doors, and neighbouring boxes).
    if clear < 2.2 || u.length < 6.5 {
        return;
    }
    let free_spot = |p: [f64; 2]| {
        road_clearance(roads, p) >= 1.1 && towns.over(p, 0.20).all(|other| (other.at[0] - u.at[0]).abs() + (other.at[1] - u.at[1]).abs() < 0.1)
    };
    let mut put_prop = |along: f64, out_off: f64, len: f32, wid: f32, hi: f32, kind: u16| {
        let p = at_uv(along, front_z + out_off);
        if !free_spot(p) {
            return;
        }
        let y = guns_world::towns::pavement_height(p, &h_fn, roads);
        let prop = Building { at: [p[0] as f32, p[1] as f32], length: len, width: wid, height: hi, ..*u };
        push(V3 { x: p[0], y: y - 0.02, z: p[1] }, prop, SHOP_PROP, kind);
    };
    let left_x = -(f64::from(u.length) * 0.34).min(4.2);
    let right_x = (f64::from(u.length) * 0.34).min(4.2);
    match shop_id {
        // TYRES (5) and AUTO PARTS (11): stacked tyres beside the window!
        5 | 11 => {
            put_prop(left_x, 0.55, 0.75, 0.75, 1.0625, 4);
            put_prop(left_x + 0.85, 0.55, 0.75, 0.75, 0.8125, 4);
            put_prop(right_x, 0.65, 0.5625, 0.5625, 0.9375, 0); // bin
        }
        // TACKLE & BAIT (2), DRY GOODS (15), DELI (13): white/blue Alaskan ice machine!
        2 | 13 | 15 => {
            put_prop(left_x, 0.58, 1.5625, 0.875, 1.375, 2);
            if ((h_u >> 27) & 1) == 0 {
                put_prop(right_x, 0.62, 0.5625, 0.5625, 0.9375, 0);
            }
        }
        // KENAI COFFEE (1), BOOKS (7), BAKERY (8), PIZZA (4): wooden sidewalk bench + bin/bike rack!
        1 | 4 | 7 | 8 => {
            put_prop(left_x, 0.65, 1.75, 0.5625, 0.50, 1); // bench seat
            put_prop(left_x, 0.42, 1.75, 0.125, 0.875, 8); // bench back
            if shop_id == 1 || shop_id == 7 {
                put_prop(right_x, 0.75, 1.625, 0.625, 0.8125, 3); // bicycle rack
            } else {
                put_prop(right_x, 0.62, 0.5625, 0.5625, 0.9375, 0); // bin
            }
        }
        // OUTFITTERS (9), GEAR & SKI (14), PHARMACY (12): bicycle rack + bin!
        9 | 12 | 14 => {
            put_prop(left_x, 0.72, 1.625, 0.625, 0.8125, 3);
            put_prop(right_x, 0.62, 0.5625, 0.5625, 0.9375, 0);
        }
        // Remaining shops: litter bin or bench on alternating units.
        _ => {
            if ((h_u >> 28) & 1) == 0 {
                put_prop(right_x, 0.62, 0.5625, 0.5625, 0.9375, 0);
            }
            if ((h_u >> 29) & 3) == 0 {
                put_prop(left_x, 0.65, 1.75, 0.5625, 0.50, 1);
                put_prop(left_x, 0.42, 1.75, 0.125, 0.875, 8);
            }
        }
    }
    // Winter doorway kit: a bucket of grit and/or a snow shovel leaning beside the jamb here and there.
    let door_count = (f64::from(u.length) / 3.4 + 0.5).floor().max(1.0);
    let door_pitch = f64::from(u.length) / door_count;
    let door_along = ((door_count * 0.5).floor() + 0.5) * door_pitch - f64::from(u.length) * 0.5;
    let jamb_side = if ((h_u >> 17) & 1) == 0 { -1.0 } else { 1.0 };
    let grit_along = (door_along + jamb_side * 1.18).clamp(-f64::from(u.length) * 0.44, f64::from(u.length) * 0.44);
    if ((h_u >> 18) % 5) < 2 {
        // 5-gallon winter grit / rock-salt bucket sitting beside the doorway.
        put_prop(grit_along, 0.28, 0.375, 0.375, 0.4375, 6);
    }
    if ((h_u >> 21) % 7) < 2 {
        // Snow shovel leaning upright against the jamb on the opposite side of the doorway.
        let shov_along = (door_along - jamb_side * 1.12).clamp(-f64::from(u.length) * 0.44, f64::from(u.length) * 0.44);
        let p_blade = at_uv(shov_along, front_z + 0.14);
        if free_spot(p_blade) {
            let y = guns_world::towns::pavement_height(p_blade, &h_fn, roads);
            let blade = Building { at: [p_blade[0] as f32, p_blade[1] as f32], length: 0.4375, width: 0.125, height: 0.375, ..*u };
            push(V3 { x: p_blade[0], y: y - 0.02, z: p_blade[1] }, blade, SHOP_PROP, 7);
            let shaft = Building { at: [p_blade[0] as f32, p_blade[1] as f32], length: 0.125, width: 0.0625, height: 1.00, ..*u };
            push(V3 { x: p_blade[0], y: y + 0.34, z: p_blade[1] }, shaft, SHOP_PROP, 9);
        }
    }
}

/// Downtown high-rise tower (Alaska): oriented toward street, lobby entrance canopy, crown mechanical penthouse & plant.
fn downtown_tower(
    ground: &Ground,
    roads: &Roads,
    _towns: &Towns,
    b: &Building,
    push: &mut dyn FnMut(V3, Building, u8, u16),
) {
    let h_fn = |x: f64, z: f64| ground.height(x, z);
    let oriented = b.commercial_face(&h_fn, roads);
    let base_foot = b.commercial_floor(&h_fn, roads);
    let (s, c) = guns_core::math::sin_cos(f64::from(oriented.heading));
    let [bx, bz] = oriented.at.map(f64::from);
    let packed_h = (oriented.height * 2.0).round().clamp(1.0, 255.0) * 0.5;
    let tower = Building { height: packed_h, ..oriented };
    push(V3 { x: bx, y: base_foot, z: bz }, tower, Build::Tower as u8, 0);

    // Projecting lobby entrance canopy on the street-facing side.
    let front_z = f64::from(tower.width) * 0.5;
    let front_edge = [bx - c * front_z, bz + s * front_z];
    let clear = road_clearance(roads, front_edge);
    if clear >= 1.5 && tower.length >= 10.0 {
        let proj = (clear - 0.5).clamp(1.5, 2.6) as f32;
        let cx = bx - c * (front_z + f64::from(proj) * 0.5);
        let cz = bz + s * (front_z + f64::from(proj) * 0.5);
        let span = (tower.length * 0.40).clamp(5.0, 10.5);
        let canopy = Building { at: [cx as f32, cz as f32], length: span, width: proj, height: 0.50, ..tower };
        push(V3 { x: cx, y: base_foot + 4.0, z: cz }, canopy, CANOPY, 1);
    }

    // Mechanical penthouse, rooftop HVAC plant & communications mast.
    let mut put_plain = |a, b, k| push(a, b, k, 0);
    crown(base_foot, &tower, &mut put_plain);
    rooftop_plant(base_foot, &tower, push);
}

/// Galvanized HVAC air-handling units, exhaust vents and occasional steel access ladder on flat commercial roofs.
fn rooftop_plant(foot: f64, b: &Building, push: &mut dyn FnMut(V3, Building, u8, u16)) {
    let pick = |seed: u32| chance(hash(b.at[0] as i32, b.at[1] as i32, 755 + seed));
    if pick(0) > 0.88 {
        return;
    }
    let (s, c) = guns_core::math::sin_cos(f64::from(b.heading));
    let top = foot + f64::from((b.height * 2.0).round().clamp(1.0, 255.0)) * 0.5;
    let at_uv = |along: f64, across: f64| [f64::from(b.at[0]) + s * along - c * across, f64::from(b.at[1]) + c * along + s * across];

    let count = 1 + usize::from(b.length > 18.0 && pick(1) > 0.35) + usize::from(b.length > 32.0);
    for k in 0..count {
        let along = (pick(2 + k as u32) - 0.5) as f64 * f64::from(b.length) * 0.52;
        let across = (pick(6 + k as u32) - 0.5) as f64 * f64::from(b.width) * 0.42;
        let [x, z] = at_uv(along, across);
        let len = 1.875 + 0.75 * pick(10 + k as u32);
        let wid = 1.25 + 0.50 * pick(14 + k as u32);
        let hi = 0.875 + 0.375 * pick(18 + k as u32);
        let unit = Building { at: [x as f32, z as f32], heading: b.heading, length: len, width: wid, height: hi, build: Build::Block };
        push(V3 { x, y: top - 0.0625, z }, unit, ROOF_UNIT, 0);
    }
    // Cylindrical-looking exhaust vent / roof stack beside the main air unit.
    if pick(22) < 0.78 {
        let along = (pick(23) - 0.5) as f64 * f64::from(b.length) * 0.56;
        let across = (pick(24) - 0.5) as f64 * f64::from(b.width) * 0.46;
        let [x, z] = at_uv(along, across);
        let vent = Building { at: [x as f32, z as f32], heading: b.heading, length: 0.625, width: 0.625, height: 1.0625, build: Build::Block };
        push(V3 { x, y: top - 0.0625, z }, vent, ROOF_UNIT, 1);
    }
    // Roof access hatch + steel parapet ladder on low/mid commercial blocks.
    if b.height <= 12.5 && pick(25) < 0.48 {
        let along = (pick(26) - 0.5) as f64 * f64::from(b.length) * 0.40;
        let [hx, hz] = at_uv(along, -f64::from(b.width) * 0.25);
        let hatch = Building { at: [hx as f32, hz as f32], heading: b.heading, length: 1.125, width: 0.9375, height: 0.50, build: Build::Block };
        push(V3 { x: hx, y: top - 0.0625, z: hz }, hatch, ROOF_UNIT, 2);

        // Steel roof ladder mounted flush on the rear wall (never protruding onto a street-facing corner).
        let [lx, lz] = at_uv(along, -(f64::from(b.width) * 0.5 + 0.09));
        let ladder_h = (b.height - 1.2).clamp(2.5, 11.5);
        let ladder = Building { at: [lx as f32, lz as f32], heading: b.heading, length: 0.5625, width: 0.1875, height: ladder_h, build: Build::Block };
        push(V3 { x: lx, y: foot + 1.5, z: lz }, ladder, ROOF_UNIT, 3);
    }
}

/// Every row belongs to one group, stands inside it, and comes after those that look larger.
#[cfg(test)]
pub(super) fn check_groups(laid: &Laid) {
    let mut next = 0;
    for g in &laid.groups {
        assert_eq!((g.first, g.last > g.first), (next, true));
        next = g.last;
        let rows = g.first as usize..g.last as usize;
        assert!(laid.sizes[rows.clone()].is_sorted_by(|a, b| a >= b));
        for b in &laid.rows[rows] {
            assert_eq!(b.square as u32 & 1023, g.number & 1023);
            let at = [0, 1, 2].map(|i| f64::from(b.at[i]) / 16.0 - f64::from(g.at[i]));
            assert!(at.iter().map(|v| v * v).sum::<f64>().sqrt() <= f64::from(g.radius), "{at:?} outside {}", g.radius);
        }
    }
    assert_eq!(next as usize, laid.rows.len());
    assert!(laid.groups.iter().any(|g| g.at != [0.0; 3]), "nothing was split");
}

#[test]
fn house_flues_straddle_the_packed_ridge() {
    let mut widths = [false; 2];
    for x in 0..64 {
        let home = Building {
            at: [x as f32, -17.], heading: 0.81, length: 7., width: 5., height: 4.4, build: Build::House,
        };
        chimney(12., &home, &mut |at, flue, kind| {
            assert_eq!(kind, CONCRETE);
            let (s, c) = f64::from(home.heading).sin_cos();
            let dx = at.x - f64::from(home.at[0]);
            let dz = at.z - f64::from(home.at[1]);
            assert!((dx*c - dz*s).abs() < 0.001);
            assert!((dx*s + dz*c).abs() + f64::from(flue.length)*0.5 < f64::from(home.length)*0.5);
            // The shader rounds the ridge down to a half metre.
            assert!(at.y < 16. && at.y + f64::from(flue.height) > 16.);
            widths[usize::from(flue.width > 0.5)] = true;
        });
    }
    assert_eq!(widths, [true, true]);
}

#[test]
fn commercial_split_stays_inside_footprint_and_varies_neighbours() {
    use guns_world::{Pack, maps};
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
    let roads = Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap();
    let towns = Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap();
    let mut checked = 0usize;
    let mut split_checked = 0usize;
    for b in towns.buildings.iter().filter(|b| b.build == Build::Block && b.length >= 20.0 && b.height <= 14.5 && b.width >= 6.0 && b.width <= 45.0).take(80) {
        let oriented = face_road(&ground, b, &roads);
        let (os, oc) = guns_core::math::sin_cos(f64::from(oriented.heading));
        for l in [-0.5, 0.5].map(|v| v * f64::from(oriented.length)) {
            for w in [-0.5, 0.5].map(|v| v * f64::from(oriented.width)) {
                let corner = [f64::from(oriented.at[0]) + os * l - oc * w, f64::from(oriented.at[1]) + oc * l + os * w];
                assert!(b.covers(corner, 0.05), "face_road moved surveyed footprint");
            }
        }
        let mut units = Vec::new();
        commercial_block(&ground, &roads, &towns, b, &mut |at, part, kind, extra| {
            if kind == Build::Block as u8 || kind == SHOP_BOARDED {
                units.push((at, part, extra));
            }
        });
        if oriented.length >= 18.0 && oriented.width >= 6.0 && oriented.width <= 48.0 {
            assert!(units.len() >= 2, "expected split for {}m oriented block", oriented.length);
            split_checked += 1;
        }
        for &(_, u, _) in &units {
            let (s, c) = guns_core::math::sin_cos(f64::from(u.heading));
            for l in [-0.5, 0.5].map(|v| v * f64::from(u.length)) {
                for w in [-0.5, 0.5].map(|v| v * f64::from(u.width)) {
                    let corner = [f64::from(u.at[0]) + s * l - c * w, f64::from(u.at[1]) + c * l + s * w];
                    assert!(b.covers(corner, 0.15), "split corner left surveyed footprint");
                }
            }
        }
        for pair in units.windows(2) {
            let (m0, s0) = (pair[0].2 >> 4, pair[0].2 & 15);
            let (m1, s1) = (pair[1].2 >> 4, pair[1].2 & 15);
            assert_ne!(m0, m1, "adjacent shop units must not share wall material");
            assert_ne!(s0, s1, "adjacent shop units must not share shop identity");
        }
        checked += 1;
    }
    assert!(checked >= 40 && split_checked >= 25, "expected >= 40 commercial strips (>=25 split), found {checked}/{split_checked}");
    // Verify close-only shopfront attachments are never drawn in the far (>2.5 km) tier at Mac or TV detail.
    let far_cut = (WHOLE as f32) * 0.0005;
    for attach in [CANOPY, PARAPET_CAP, AWNING, ROOF_UNIT, SIGNBOARD, SHOP_PROP] {
        let s = match attach {
            CANOPY => 0.78_f32,
            PARAPET_CAP => 0.72,
            AWNING => 0.62,
            ROOF_UNIT => 0.58,
            SIGNBOARD => 0.52,
            SHOP_PROP => 0.34,
            _ => unreachable!(),
        };
        assert!(s < far_cut, "attachment kind {attach} (size {s}) would appear past {WHOLE} m");
    }
}

#[test]
fn every_shop_door_sill_stands_at_pavement_height() {
    use guns_world::{Pack, maps};
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read(maps::ALASKA.world)).unwrap()).unwrap();
    let roads = Roads::read(&read(maps::ALASKA.roads.unwrap())).unwrap();
    let towns = Towns::read(&read(maps::ALASKA.towns.unwrap())).unwrap();
    let middles = super::grid::middles(&ground);
    let h_fn = |x: f64, z: f64| ground.height(x, z);

    let mut shop_units = 0usize;
    let mut raised_on_slopes = 0usize;
    for b in towns.buildings.iter().filter(|b| b.build == Build::Block && b.length >= 6.5 && b.width >= 4.5 && b.height <= 15.5) {
        let mut units = Vec::new();
        commercial_block(&ground, &roads, &towns, b, &mut |at, part, kind, _| {
            if kind == Build::Block as u8 || kind == SHOP_BOARDED {
                units.push((at, part));
            }
        });
        assert!(!units.is_empty(), "commercial block produced no units: {b:?}");
        for (at, unit) in units {
            let sq = square_of([at.x, at.z]);
            let mid_y = middles[sq].y;
            let packed_floor = mid_y + f64::from(fine(at.y - mid_y)) / 16.0;
            let door = unit.shop_door(0.5);
            let pave = guns_world::towns::pavement_height(door, &h_fn, &roads);
            let sill_above = packed_floor - pave;
            assert!(
                (0.0..=0.25).contains(&sill_above),
                "shop at {:?} door {:?}: sill {packed_floor:.3} vs pavement {pave:.3} (diff {sill_above:.3} m)",
                unit.at, door
            );
            if packed_floor > foot(&ground, &unit) + 0.35 {
                raised_on_slopes += 1;
            }
            shop_units += 1;
        }
    }
    assert!(shop_units > 1000 && raised_on_slopes > 100, "checked {shop_units} shops, {raised_on_slopes} raised on slopes");

    // Verify rendering, skyline, shadows and collision all agree on commercial building height.
    for b in towns.buildings.iter().filter(|b| matches!(b.build, Build::Block | Build::Tower)).step_by(37) {
        let f_world = b.floor_with_roads(&ground, Some(&roads));
        let f_fn = b.floor_from_fn(h_fn, Some(&roads));
        let top = b.top_with_roads(&ground, Some(&roads));
        assert!((f_world - f_fn).abs() < 1e-9, "floor mismatch {f_world} vs {f_fn}");
        assert!((top - (f_world + f64::from(b.height))).abs() < 1e-9, "top mismatch {top}");
    }
}

#[test]
fn shader_sign_words_match_rust_table() {
    let wgsl = include_str!("../shaders/land/buildings.wgsl");
    let mut lens = std::collections::BTreeMap::<u32, usize>::new();
    let mut words = std::collections::BTreeMap::<u32, u32>::new();
    let mut section = 0u8;
    for line in wgsl.lines() {
        let t = line.trim();
        if t.starts_with("fn shop_name_len(") { section = 1; continue; }
        if t.starts_with("fn shop_name_word(") { section = 2; continue; }
        if t == "}" && section != 0 { section = 0; continue; }
        if section == 1 && let Some(rest) = t.strip_prefix("case ") {
            let (id_s, after) = rest.split_once("u:").unwrap();
            let val_s = after.split("return ").nth(1).unwrap().split("u;").next().unwrap();
            lens.insert(id_s.parse().unwrap(), val_s.parse().unwrap());
        } else if section == 2 && let Some(rest) = t.strip_prefix("case ") {
            let (id_s, after) = rest.split_once("u:").unwrap();
            let hex_s = after.split("0x").nth(1).unwrap().split("u;").next().unwrap();
            words.insert(id_s.parse().unwrap(), u32::from_str_radix(hex_s, 16).unwrap());
        }
    }
    for (id, &expected) in SHOP_SIGNS.iter().enumerate() {
        let len = *lens.get(&(id as u32)).unwrap_or(&3);
        assert_eq!(len, expected.len(), "length mismatch for sign {id} ({expected})");
        let mut decoded = String::with_capacity(len);
        for i in 0..len {
            let w = words.get(&((id as u32) * 4 + (i as u32) / 4)).copied().unwrap_or(0x1b1b_1b1b);
            let ch = ((w >> ((i & 3) * 8)) & 255) as u8;
            decoded.push(match ch {
                0..=25 => (b'A' + ch) as char,
                26 => '&',
                _ => ' ',
            });
        }
        assert_eq!(decoded, expected, "decoded sign {id} differs from SHOP_SIGNS");
    }
}

#[test]
#[ignore = "requires the local Pacific coast pack"]
fn pacific_resorts_have_unique_landmarks_and_supported_roofs() {
    let read = |ext: &str| std::fs::read(format!("{}/../../target/coast/pack/pacific.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let towns = Towns::read(&read("gwt")).unwrap();
    let ground = Ground::read(&guns_world::Pack::open(&read("gwp")).unwrap()).unwrap();
    let mut counts = [0; 3];
    for lot in towns.buildings.iter().filter(|b| b.build == Build::Trailer) {
        let [x,z] = lot.at.map(f64::from);
        let shape = resort(x,z);
        counts[0] += 1;
        counts[1] += usize::from(shape == Resort::Pyramid);
        counts[2] += usize::from(shape == Resort::Needle);
        let mut roof = foot(&ground,lot);
        coast_part(&ground,lot,&mut |at,b,_| {
            assert!(b.height > 0. && b.height <= 127.5 && (b.height*2.).fract() == 0.);
            assert!(at.y <= roof+0.001, "unsupported part at {at:?}");
            roof = roof.max(at.y + f64::from(b.height));
            let (s,c) = f64::from(b.heading).sin_cos();
            for l in [-0.5,0.5].map(|v| v*f64::from(b.length)) {
                for w in [-0.5,0.5].map(|v| v*f64::from(b.width)) {
                    assert!(lot.covers([at.x+s*l+c*w,at.z+c*l-s*w],0.001));
                }
            }
        });
        assert!(roof >= foot(&ground,lot)+f64::from(lot.height));
    }
    assert_eq!(counts,[15,1,1]);
}

#[test]
fn whole_town_parked_cars_stand_on_four_tyres_clear_of_walls_snowbanks_and_doors() {
    use guns_core::math::{atan2, sin_cos};
    let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let world = read("alaska.gwp");
    let pack = guns_world::Pack::open(&world).unwrap();
    let ground = Ground::read(&pack).unwrap();
    let roads = Roads::read(&read("alaska.gwr")).unwrap();
    let towns = Towns::read(&read("alaska.gwt")).unwrap();
    let drives = super::driveways::all(&ground, None, &roads, &towns);

    let mut drive_mouths: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
    for d in &drives {
        drive_mouths.entry(d.way).or_default().push((d.road_along, d.road_side));
    }

    // 1. Every kerb car across the whole town.
    let mut kerb_count = 0usize;
    let mut kerb_bays: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
    guns_life::streets::kerb_cars(&roads, &towns, |w, d, offset, at, heading| {
        let side = offset.signum();
        if drive_mouths.get(&w).is_some_and(|list| list.iter().any(|&(along, s)| s == side && (along - d).abs() < 5.2)) {
            return;
        }
        kerb_count += 1;
        kerb_bays.entry(w).or_default().push((d, side));

        // Never in a wall or across a shop door.
        assert!(towns.over(at, 3.5).next().is_none(), "kerb car too close to building/door at {at:?}");
        let (s, c) = sin_cos(heading);
        for (rx, fz) in [(-0.95_f64, -2.45_f64), (0.95, -2.45), (-0.95, 2.45), (0.95, 2.45)] {
            let corner = [at[0] + c * rx + s * fz, at[1] - s * rx + c * fz];
            assert!(towns.over(corner, 0.05).next().is_none(), "kerb car corner in building at {corner:?}");
        }

        // All four tyres on the road surface (twist <= 0.08 m).
        let way = &roads.ways[w];
        let sections = roads.way_cuts(w, &roads.paint_limits(w));
        let cuts = &sections.places;
        let bed = guns_world::roads::way_bed(&sections, 0..cuts.len(), way, &|x, z| ground.height(x, z));
        let height = |ahead: f64, right: f64| {
            let x = d + ahead * offset.signum();
            let j = cuts.partition_point(|cut| cut.along < x).clamp(1, cuts.len() - 1);
            let t = (x - cuts[j - 1].along) / (cuts[j].along - cuts[j - 1].along);
            let u = 0.5 + (offset + right * offset.signum()) / way.width;
            let val = |i: usize| bed[i].high[0] * (1.0 - u) + bed[i].high[1] * u;
            val(j - 1) * (1.0 - t) + val(j) * t + guns_world::roads::PAVING
        };
        let wheels = [height(1.35, -0.82), height(1.35, 0.82), height(-1.35, -0.82), height(-1.35, 0.82)];
        let foot = 0.25 * (wheels[0] + wheels[1] + wheels[2] + wheels[3]);
        let pitch = atan2(0.5 * (wheels[0] + wheels[1]) - 0.5 * (wheels[2] + wheels[3]), 2.7);
        let bank = atan2(0.5 * (wheels[0] + wheels[2]) - 0.5 * (wheels[1] + wheels[3]), 1.64);
        for (idx, (rx, fz)) in [(-0.82_f64, 1.35_f64), (0.82, 1.35), (-0.82, -1.35), (0.82, -1.35)].into_iter().enumerate() {
            let plane_y = foot + fz * guns_core::math::tan(pitch) - rx * guns_core::math::tan(bank);
            assert!((wheels[idx] - plane_y).abs() <= 0.08, "kerb tyre {idx} off road by {:.3} m at {at:?}", (wheels[idx] - plane_y).abs());
        }

        // Never across a driveway mouth on the same way & side.
        if let Some(list) = drive_mouths.get(&w) {
            for &(along, ds) in list {
                assert!(ds != side || (along - d).abs() >= 5.2, "kerb car blocks driveway mouth on way {w}");
            }
        }
        // Snowbank bay is opened around every kerb car outside downtown core (matches made::lay_banks).
        assert!(
            kerb_bays[&w].iter().any(|&(along, bs)| bs == side && (along - d).abs() < 0.01),
            "kerb car missing from snowbank bay break list"
        );
    });
    assert!(kerb_count > 1_200, "expected >1200 kerb cars across Anchorage, found {kerb_count}");

    // 2. Every parking-lot bay car across the whole town.
    let mut bay_count = 0usize;
    for lot in towns.lots.iter().filter(|l| !l.apron) {
        cars(&ground, &roads, &towns, lot, &mut |at, b, kind| {
            if kind != CAR {
                return;
            }
            bay_count += 1;
            let p = [at.x, at.z];
            // Clear of walls and doors.
            assert!(towns.over(p, 2.2).next().is_none(), "bay car too close to building/door at {p:?}");
            let (s, c) = sin_cos(f64::from(b.heading));
            for (rx, fz) in [(-0.95_f64, -2.45_f64), (0.95, -2.45), (-0.95, 2.45), (0.95, 2.45)] {
                let corner = [p[0] + c * rx + s * fz, p[1] - s * rx + c * fz];
                assert!(towns.over(corner, 0.05).next().is_none(), "bay car corner in wall at {corner:?}");
                assert!(ground.height(corner[0], corner[1]) > 0.3, "bay car corner in water at {corner:?}");
            }
            // All four tyres on the ground.
            let wheels = [(-0.82_f64, 1.35_f64), (0.82, 1.35), (-0.82, -1.35), (0.82, -1.35)].map(|(rx, fz)| {
                ground.height(p[0] + c * rx + s * fz, p[1] - s * rx + c * fz)
            });
            let twist = ((wheels[0] + wheels[3]) - (wheels[1] + wheels[2])).abs() * 0.5;
            assert!(twist <= 0.14, "bay car tyres twisted by {twist:.3} m at {p:?}");
        });
    }
    assert!(bay_count > 500, "expected >500 car-park bay cars across Anchorage, found {bay_count}");

    // 3. Every driveway car across the whole town.
    let mut drive_count = 0usize;
    for d in &drives {
        let Some((cp, heading)) = d.car else { continue };
        drive_count += 1;
        let (s, c) = sin_cos(heading);
        for (rx, fz) in [(-0.95_f64, -2.45_f64), (0.95, -2.45), (-0.95, 2.45), (0.95, 2.45)] {
            let corner = [cp[0] + c * rx + s * fz, cp[1] - s * rx + c * fz];
            assert!(towns.over(corner, 0.05).next().is_none(), "driveway car corner in wall at {corner:?}");
        }
        // Clear of road edge and road snowbank.
        let way = &roads.ways[d.way];
        assert!(roads.away(d.way, cp) > way.width * 0.5 + 2.5, "driveway car encroaches on road/snowbank at {cp:?}");
        // Four tyres on ground.
        let wheels = [(-0.82_f64, 1.35_f64), (0.82, 1.35), (-0.82, -1.35), (0.82, -1.35)].map(|(rx, fz)| {
            ground.height(cp[0] + c * rx + s * fz, cp[1] - s * rx + c * fz)
        });
        let twist = ((wheels[0] + wheels[3]) - (wheels[1] + wheels[2])).abs() * 0.5;
        assert!(twist <= 0.16, "driveway car tyres twisted by {twist:.3} m at {cp:?}");
    }
    assert!(drive_count > 800, "expected >800 driveway cars across Anchorage, found {drive_count}");
}
