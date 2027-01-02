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

/// Beyond [`Build`]: a plain box of concrete, for bridges, and of old wood, for pylons.
const CONCRETE: u8 = 12;
const TIMBER: u8 = 13;
/// A post or a rail, and the two boxes of a car.
const STEEL: u8 = 14;
const CAR: u8 = 15;
const CABIN: u8 = 16;
const CONTAINER: u8 = 17;

/// Steps, rails, cars and bay windows measure less than this, metres. Where a square holds many of them, they are chosen by
/// smaller cells of it: a square is so wide that a whole city's front steps would count as near.
const SMALL: f32 = 6.0;
const MANY: usize = 600;
const CELL: f64 = 384.0;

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
    /// Whole boxes, and those so far off that only what faces the eye is drawn.
    draws: [Vec<Range<u32>>; 2],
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
        } else if !b.build.is_aircraft() {
            let kind = if coast && b.build == Build::Tower && at[1] > 15_000. && at[1] < 20_000. { 27 } else { b.build as u8 };
            put(V3 { x: at[0], y: foot, z: at[1] }, *b, kind);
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
        if b.build == Build::Block && b.length > 10.0 && b.width > 8.0
            && *ground.map() == guns_world::maps::ALASKA && super::neighbourhood::in_neighbourhood(at) {
            rooftop_plant(foot, b, &mut put);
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
        guns_life::streets::kerb_cars(roads,towns,|w,d,offset,at,heading| {
            let way = &roads.ways[w];
            let cuts = roads.way_cuts(w,&roads.paint_limits(w)).places;
            let bed = guns_world::roads::way_bed(&cuts,way,&|x,z| ground.height(x,z));
            let height = |ahead: f64, right: f64| {
                let x = d+ahead*offset.signum();
                let j = cuts.partition_point(|c| c.along<x).clamp(1,cuts.len()-1);
                let t = (x-cuts[j-1].along)/(cuts[j].along-cuts[j-1].along);
                let u = 0.5+(offset+right*offset.signum())/way.width;
                let at = |i: usize| bed[i].high[0]*(1.-u)+bed[i].high[1]*u;
                at(j-1)*(1.-t)+at(j)*t+guns_world::roads::PAVING
            };
            let (front,rear) = (height(1.35,0.),height(-1.35,0.));
            let pitch = guns_core::math::atan2(front-rear,2.7);
            let bank = guns_core::math::atan2(height(0.,-0.8)-height(0.,0.8),1.6);
            slopes.insert(at.map(f64::to_bits),[pitch,bank]);
            car_boxes(at,heading,(front+rear)*0.5,&mut put);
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
        towns.lots.iter().filter(|l| !l.apron).for_each(|l| cars(ground, roads, l, &mut put));
    }
    // Rails and cars are small, and neither is worth drawing from far off.
    let size = |b: &Building, build: u8| match build {
        31 | 32 => 3.2,
        CONCRETE if b.width <= 0.3 => 0.3,
        29 => 2.75,
        STEEL => 0.35,
        22 => 0.65,
        23 => 1.8,
        20 | 21 => b.length.max(b.height).max(16.),
        CAR | CABIN => 1.5,
        _ => b.length.max(b.height * 1.5).min(4.0 * b.width.max(b.height)),
    };
    let snowy = *ground.map() == guns_world::maps::ALASKA;
    for (k, mut list) in squares.into_iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        let middle = middles[k];
        let small = |p: &Placement| size(&p.1, p.2) < SMALL;
        let split = list.iter().filter(|p| small(p)).count() > MANY;
        let halves = *ground.map() == guns_world::maps::ALASKA && list.len() > 5_000;
        let cell = |p: &Placement| {
            let n = |v: f64, step: f64| ((v + 0.5 * SQUARE) / step).floor();
            if split && (small(p) || *ground.map() == guns_world::maps::PACIFIC) {
                (1, n(p.0.z - middle.z, CELL) as i32, n(p.0.x - middle.x, CELL) as i32)
            } else if halves {
                (2, i32::from(p.0.z >= middle.z), 0)
            } else {
                (0, 0, 0)
            }
        };
        list.sort_by(|a, b| cell(a).cmp(&cell(b)).then(size(&b.1, b.2).total_cmp(&size(&a.1, a.2))));
        for group in list.chunk_by(|a, b| cell(a) == cell(b)) {
            let top = |p: &Placement| p.1.height as f64 + f64::from(p.3)*0.125;
            let (at, reach, far) = match cell(&group[0]) {
                (0, ..) => (V3::ZERO, REACH, group.iter().map(|p| (p.0.y - middle.y).abs() + top(p)).fold(0.0, f64::max)),
                (2, z, _) => {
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
                let centre = (p.0-middle).to_f32();
                for (i,r) in [half,rise,half].into_iter().enumerate() {
                    low[i] = low[i].min(centre[i]-r);
                    high[i] = high[i].max(centre[i]+r);
                }
            }
            laid.groups.push(Square { number:k as u32, first, last:first+group.len() as u32,
                radius:reach.hypot(far) as f32, at:at.to_f32(), low, high });
        }
        for (at, b, build,base) in &list {
            let p = *at - middle;
            laid.sizes.push(size(b, *build));
            if *build == CAR {
                let mut car = Parked::new(ground, *at, f64::from(b.heading), [fine(p.x), fine(p.z)]);
                if let Some(&[pitch,bank]) = slopes.get(&[at.x.to_bits(),at.z.to_bits()]) {
                    car.on_road(pitch,bank);
                }
                laid.parked.push(car);
            }
            let row = Block {
                at: [fine(p.x), fine(p.y), fine(p.z), (b.heading / core::f32::consts::PI * 32768.0) as i32 as i16],
                length: (b.length * 16.0) as u16,
                width: (b.width * 16.0) as u16,
                height: (b.height * 2.0).clamp(1.0, 255.0) as u8,
                build: *build,
                square: k as u16 | (*base << 10),
            };
            laid.rows.push(row);
            if snowy && super::roofs::holds(*build) {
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
            let (middle, radius) = (middles[s.number as usize] + v3(s.at), s.radius as f64);
            let away = ((middle - view.eye).length() - radius).max(0.0);
            if away < budget.buildings as f64 && view.holds(middle - V3::UP * super::fallen(away), radius) {
                let (low,high) = (v3(s.low),v3(s.high));
                let d = middles[s.number as usize]-view.eye+(low+high)*0.5;
                let r = (high-low)*0.5;
                let pad = 2.+super::fallen(d.length()+r.length());
                if view.sides.iter().all(|n| n.dot(d)+n.x.abs()*r.x+n.y.abs()*r.y+n.z.abs()*r.z >= -pad) {
                    near.push((away, s));
                }
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (away, s) in near {
            let sizes = &self.sizes[s.first as usize..s.last as usize];
            let seen = sizes.partition_point(|size| *size > away as f32 * budget.least);
            if seen > 0 {
                let draws = &mut self.draws[(away > WHOLE) as usize];
                if let Some(last) = draws.last_mut().filter(|r| r.end==s.first) {
                    last.end += seen as u32;
                } else {
                    draws.push(s.first..s.first+seen as u32);
                }
            }
        }
    }

    pub(super) fn calls(&self) -> usize { self.draws.iter().map(Vec::len).sum() }

    pub(super) fn instances(&self) -> u32 {
        self.draws.iter().flatten().map(|d| d.end - d.start).sum()
    }

    pub fn triangles(&self) -> u32 {
        let count = |far: usize| self.draws[far].iter().map(|d| d.end - d.start).sum::<u32>();
        count(0) * (self.indices.size() / 6) as u32 + count(1) * 6
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, [near, far]: &[wgpu::RenderPipeline; 2]) {
        pass.set_vertex_buffer(0, self.rows.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_pipeline(near);
        for rows in &self.draws[0] {
            pass.draw_indexed(0..(self.indices.size() / 2) as u32, 0, rows.clone());
        }
        pass.set_pipeline(far);
        for rows in &self.draws[1] {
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
fn cars(ground: &Ground, roads: &Roads, lot: &Lot, put: Put<'_>) {
    if !has_cars(lot) {
        return;
    }
    for t in lot.corners.as_chunks::<3>().0 {
        parked_cars(t, roads, |at, heading| {
            car_boxes(at,heading,ground.height(at[0],at[1]),put);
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

/// One or two galvanized/concrete HVAC housings on the flat roof of a neighbourhood commercial or apartment block.
fn rooftop_plant(foot: f64, b: &Building, put: Put<'_>) {
    let pick = |seed: u32| chance(hash(b.at[0] as i32, b.at[1] as i32, 755 + seed));
    if pick(0) > 0.75 {
        return;
    }
    let (s, c) = (b.heading as f64).sin_cos();
    let top = foot + b.height as f64;
    let count = 1 + usize::from(b.length > 22.0 && pick(1) > 0.4);
    for k in 0..count {
        let along = (pick(2 + k as u32) - 0.5) as f64 * b.length as f64 * 0.5;
        let across = (pick(5 + k as u32) - 0.5) as f64 * b.width as f64 * 0.4;
        let at = [b.at[0] as f64 + s * along + c * across, b.at[1] as f64 + c * along - s * across];
        let unit = Building { at: at.map(|v| v as f32), heading: b.heading, length: 2.1, width: 1.4, height: 1.0, build: Build::Block };
        put(V3 { x: at[0], y: top - 0.1, z: at[1] }, unit, CONCRETE);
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
            assert_eq!(b.square as u32 & 1023, g.number);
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
