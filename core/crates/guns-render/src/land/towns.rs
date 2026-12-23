//! Buildings, drawn in bulk: one box with a roof, placed a hundred thousand times. What each is made of is
//! worked out in buildings.wgsl.

use core::ops::Range;

use guns_core::V3;
use guns_world::roads::{Kind, Roads};
use guns_world::Ground;
use guns_world::towns::{Build, Building, Lot, Towns};

use super::bake::{chance, hash};
use super::grid::{COUNT, REACH, fine, square_of};
use super::laid::{Laid, Laying};
use super::patches::View;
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
    /// Its square's number.
    square: u16,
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

/// What stands in one square: a range of rows, those that look largest first.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Square {
    number: u32,
    first: u32,
    last: u32,
    radius: f32,
}

pub struct Buildings {
    rows: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// About how wide each looks, metres.
    sizes: Vec<f32>,
    squares: Vec<Square>,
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

pub fn raise(laid: &mut Laid, ground: &Ground, middles: &[V3], roads: &Roads, towns: &Towns) {
    let mut squares: Vec<Vec<(V3, Building, u8)>> = vec![Vec::new(); COUNT];
    let mut put = |at: V3, b: Building, build: u8| squares[square_of([at.x, at.z])].push((at, b, build));
    for b in &towns.buildings {
        let at = b.at.map(|v| v as f64);
        let foot = foot(ground, b);
        if b.build == Build::Pylon {
            pylon(at, foot, b, &mut put);
        } else if b.build == Build::Fence {
            fence(at, ground, b, &mut put);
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
            put(V3 { x: at[0], y: foot, z: at[1] }, *b, b.build as u8);
        }
        if b.build == Build::Tower {
            crown(foot, b, &mut put);
        }
    }
    for (w, _) in roads.ways.iter().enumerate().filter(|(_, w)| w.bridge && !w.tunnel) {
        bridge(ground, roads, w, &mut put);
    }
    if *ground.map() == guns_world::maps::ALASKA {
        towns.lots.iter().filter(|l| !l.apron).for_each(|l| cars(ground, roads, l, &mut put));
    }
    // Rails are long and cars many, and neither is worth drawing from far off.
    let size = |b: &Building, build: u8| match build {
        STEEL => 0.35,
        CAR | CABIN => 1.5,
        _ => b.length.max(b.height * 1.5).min(4.0 * b.width.max(b.height)),
    };
    for (k, mut list) in squares.into_iter().enumerate().filter(|(_, l)| !l.is_empty()) {
        list.sort_by(|a, b| size(&b.1, b.2).total_cmp(&size(&a.1, a.2)));
        let middle = middles[k];
        let far = list.iter().map(|b| (b.0.y - middle.y).abs() + b.1.height as f64).fold(0.0, f64::max);
        let first = laid.rows.len() as u32;
        for (at, b, build) in &list {
            let p = *at - middle;
            laid.sizes.push(size(b, *build));
            laid.rows.push(Block {
                at: [fine(p.x), fine(p.y), fine(p.z), (b.heading / core::f32::consts::PI * 32768.0) as i32 as i16],
                length: (b.length * 16.0) as u16,
                width: (b.width * 16.0) as u16,
                height: (b.height * 2.0).clamp(1.0, 255.0) as u8,
                build: *build,
                square: k as u16,
            });
        }
        laid.groups.push(Square { number: k as u32, first, last: laid.rows.len() as u32, radius: REACH.hypot(far) as f32 });
    }
}

impl Buildings {
    /// `None` if some of it has not come.
    pub fn new(gpu: &Gpu, laid: &mut Laying) -> Option<Buildings> {
        Some(Buildings {
            rows: laid.rows.take()?,
            indices: filled(gpu, "building corners", wgpu::BufferUsages::INDEX, &indices()),
            sizes: std::mem::take(&mut laid.sizes),
            squares: std::mem::take(&mut laid.groups),
            draws: Default::default(),
        })
    }

    /// Choose the squares in view, nearest first, and in each only what is large enough to see.
    pub fn choose(&mut self, view: &View, budget: &Budget, middles: &[V3]) {
        self.draws.iter_mut().for_each(Vec::clear);
        let mut near: Vec<(f64, &Square)> = Vec::new();
        for s in &self.squares {
            let (middle, radius) = (middles[s.number as usize], s.radius as f64);
            let away = ((middle - view.eye).length() - radius).max(0.0);
            if away < budget.buildings as f64 && view.holds(middle - V3::UP * super::fallen(away), radius) {
                near.push((away, s));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (away, s) in near {
            let sizes = &self.sizes[s.first as usize..s.last as usize];
            let seen = sizes.partition_point(|size| *size > away as f32 * budget.least);
            if seen > 0 {
                self.draws[(away > WHOLE) as usize].push(s.first..s.first + seen as u32);
            }
        }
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
fn foot(ground: &Ground, b: &Building) -> f64 {
    let (s, c) = (b.heading as f64).sin_cos();
    let (l, w) = (b.length as f64 * 0.45, b.width as f64 * 0.45);
    let at = |x: f64, y: f64| ground.height(b.at[0] as f64 + s * y + c * x, b.at[1] as f64 + c * y - s * x);
    [at(0.0, 0.0), at(w, l), at(-w, l), at(w, -l), at(-w, -l)].into_iter().fold(f64::MAX, f64::min)
}

type Put<'a> = &'a mut dyn FnMut(V3, Building, u8);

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
fn fence(at: [f64; 2], ground: &Ground, b: &Building, put: Put<'_>) {
    let (s, c) = (b.heading as f64).sin_cos();
    let mut part = |along: f64, up: f64, length: f32, height: f32| {
        let p = [at[0] + s * along, at[1] + c * along];
        put(V3 { x: p[0], y: ground.height(p[0], p[1]) + up, z: p[1] }, Building { at: p.map(|v| v as f32), length, width: 0.07, height, ..*b }, STEEL);
    };
    let long = b.length as f64;
    let posts = (long / 5.0).ceil().max(1.0) as i32;
    (0..posts).for_each(|k| part((k as f64 + 0.5) * long / posts as f64 - long * 0.5, 0.0, 0.07, 2.5));
    let bays = (long / 20.0).ceil().max(1.0) as i32;
    for k in 0..bays {
        let middle = (k as f64 + 0.5) * long / bays as f64 - long * 0.5;
        part(middle, 2.2, (long / bays as f64) as f32, 0.5);
        part(middle, 1.1, (long / bays as f64) as f32, 0.5);
    }
}

/// Where people drive to: the base, downtown, the lake with the floatplanes and Palmer. Middle and reach, metres.
const BUSY: [[f64; 3]; 4] = [[-35_600.0, -6_600.0, 3_300.0], [-39_500.0, -10_600.0, 2_600.0], [-45_300.0, -14_700.0, 2_600.0], [2_400.0, 31_200.0, 2_400.0]];

/// Cars in the bays of a car park, the same ones that made.wgsl paints.
fn cars(ground: &Ground, roads: &Roads, lot: &Lot, put: Put<'_>) {
    if !has_cars(lot) {
        return;
    }
    for t in lot.corners.as_chunks::<3>().0 {
        parked_cars(t, roads, |at| {
            let part = |length: f32, width: f32, height: f32| Building { at: at.map(|v| v as f32), heading: PARKED_CAR[2] as f32, length, width, height, build: Build::Trailer };
            let foot = ground.height(at[0], at[1]);
            put(V3 { x: at[0], y: foot, z: at[1] }, part(PARKED_CAR[1] as f32, PARKED_CAR[0] as f32, 1.0), CAR);
            put(V3 { x: at[0], y: foot + 1.0, z: at[1] }, part(3.4, 1.65, 0.5), CABIN);
        });
    }
}

/// Whether anybody leaves a car here.
pub fn has_cars(lot: &Lot) -> bool {
    !lot.apron && lot.corners.first().is_some_and(|p| BUSY.iter().any(|[x, y, reach]| (p[0] - x).hypot(p[1] - y) < *reach))
}
/// How wide each of them is, how long, and its heading.
pub const PARKED_CAR: [f64; 3] = [1.85, 4.7, 0.012];
/// The middles of those that stand in one triangle of a car park. Nobody leaves one on the way through.
pub fn parked_cars(t: &[[f64; 2]; 3], roads: &Roads, mut car: impl FnMut([f64; 2])) {
    let middle = [0, 1].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0);
    let reach = t.iter().map(|p| (p[0] - middle[0]).hypot(p[1] - middle[1])).fold(0.0, f64::max);
    let ways = roads.near(middle, reach + 8.0);
    let free = |at: [f64; 2]| ways.iter().all(|w| roads.away(*w, at) > 0.5 * roads.ways[*w].width.min(5.5) + 1.3);
    const TURN: [f64; 2] = [0.999, 0.012];
    {
        let q = t.map(|p| [p[0] * TURN[0] - p[1] * TURN[1], p[1] * TURN[0] + p[0] * TURN[1]]);
        let span = |k: usize| q.iter().fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[k]), h.max(p[k])));
        let ((west, east), (south, north)) = (span(0), span(1));
        let side = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        for line in (south / 17.5).floor() as i32..=(north / 17.5).floor() as i32 {
            for bay in (west / 2.75).floor() as i32..=(east / 2.75).floor() as i32 {
                for row in 0..2 {
                    let p = [(bay as f64 + 0.5) * 2.75, line as f64 * 17.5 + 8.75 + if row == 1 { 2.7 } else { -2.7 }];
                    let turns = [side(q[0], q[1], p), side(q[1], q[2], p), side(q[2], q[0], p)];
                    if chance(hash(bay, line * 2 + row, 77)) > 0.45 || !(turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t < 0.0)) {
                        continue;
                    }
                    let whole = TURN[0] * TURN[0] + TURN[1] * TURN[1];
                    let at = [(p[0] * TURN[0] + p[1] * TURN[1]) / whole, (p[1] * TURN[0] - p[0] * TURN[1]) / whole];
                    if free(at) {
                        car(at);
                    }
                }
            }
        }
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

/// The deck of a bridge as a row of slabs, with piers where it stands high.
fn bridge(ground: &Ground, roads: &Roads, w: usize, put: Put<'_>) {
    let way = &roads.ways[w];
    let thick = if way.length > 40.0 { 1.8f32 } else { 1.0 };
    let steps = (way.length / 12.0).ceil().max(1.0) as usize;
    let long = way.length / steps as f64;
    for i in 0..steps {
        let along = (i as f64 + 0.5) * long;
        let ([east, north], heading) = roads.along(w, along);
        let top = roads.deck(w, along, ground);
        let heading = heading.rem_euclid(core::f64::consts::PI) as f32;
        let part = |length: f32, width: f32, height: f32| Building { at: [east as f32, north as f32], heading, length, width, height, build: Build::Block };
        put(V3 { x: east, y: top - thick as f64 - 0.02, z: north }, part(long as f32 + 0.5, way.width as f32 + 1.0, thick), CONCRETE);
        let open = top - ground.height(east, north);
        if open > 3.0 && i % 3 == 1 && way.kind != Kind::Track {
            put(V3 { x: east, y: top - open - 1.0, z: north }, part(1.8, way.width as f32 * 0.75, open as f32 + 1.0 - thick), CONCRETE);
        }
    }
}
