//! The landscape: land, water, woods, fields, the village and the home airfield.
//!
//! Everything is worked out from two files when a sortie loads. After that each frame picks which
//! squares of land and which plants are in view, and draws them nearest first.

pub mod arrive;
mod base;
mod city;
mod bake;
mod broadleaf;
mod company;
mod conifer;
mod clear;
mod crowd;
mod driveways;
mod fields;
mod grid;
mod hill_shadow;
mod kit;
mod laid;
mod made;
mod neighbourhood;
mod porches;
mod paint;
mod parked;
pub use parked::{paint as parked_paint, parked_pair};
mod patches;
mod places;
mod plants;
mod roofs;
mod ski;
mod skibase;
pub(crate) mod skyline;
mod towns;
mod yards;
pub use towns::{PARKED_CAR, has_cars, parked_cars};

use std::sync::Arc;

use guns_core::V3;
use guns_life::picture::WASH;
use guns_world::roads::Roads;
use guns_world::towns::Towns;
use guns_world::{Ground, Map, PackError, maps};

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT, InAir};
use crate::jets::ground_shadow_wgsl;
use crate::{Camera, FRAME_WGSL, Gpu, LIGHT_WGSL, Light};
use arrive::{Arrival, Arrived, Prepared};
use clear::Built;
use crowd::{Crowd, ORIGINS, Placed, ROOM};
use hill_shadow::{HillShade, Pending};
use kit::{Corner, Kit};
use made::{Made, Point, Strip};
use neighbourhood::{District, MAX_STREET_LAMPS};
use paint::{Ink, Paint};
use patches::{Patch, Squares, View};
use places::Places;
pub use plants::{Burnt, KEPT_OFF, Kept};
use plants::{Bed, Plants, Soil};
use towns::{Block, Buildings};

pub use hill_shadow::Hills;
pub use laid::Laid;
use laid::Laying;
pub use places::{VILLAGE, Visitor};

#[derive(Clone, Debug, PartialEq)]
pub struct LandError(pub String);

impl core::fmt::Display for LandError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for LandError {}
impl From<PackError> for LandError {
    fn from(e: PackError) -> LandError {
        LandError(e.to_string())
    }
}

/// The contents of the files in core/assets.
#[derive(Clone, Copy)]
pub struct LandFiles<'a> {
    /// The map's terrain: `Map::world`.
    pub world: &'a [u8],
    /// Its roads and its towns, if it has them: `Map::roads` and `Map::towns`.
    pub built: Option<[&'a [u8]; 2]>,
    /// scenery/scenery.gws
    pub scenery: &'a [u8],
    /// Where the sun will be. Another is allowed later, but costs half a second when it comes.
    pub sun: V3,
}

/// What the time of year and of day does to the land. May change at any time, except that the snow
/// line also decides where trees stop when the land is loaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Season {
    /// Height above which snow lies, metres.
    pub snow_line: f32,
    /// 0 every leaf green, 1 the second week of October.
    pub autumn: f32,
    /// Mist on the valley floors: thickness per metre, 0 for none, and depth in metres.
    pub mist: f32,
    pub mist_depth: f32,
    /// Brightness of the runway lights in scene light, where white paper in the sun is about 6. 0 for off,
    /// about 5 by night, 150 to show by day.
    pub lamps: f32,
    /// How much of December it is on a northern map: 0 changes nothing; at 1 snow lies everywhere, the birches
    /// are bare and still water is ice.
    pub winter: f32,
    /// Snow falling, or cloud down on the ground: how much of what is seen is lost in each metre, 0 for none.
    pub white: f32,
    /// Breath frozen on the inside of the cockpit's glass, 0..1.
    pub frost: f32,
}

impl Season {
    /// The usual one for a map.
    pub fn of(map: &Map) -> Season {
        Season { snow_line: map.snow_line as f32, ..Season::default() }
    }
}

impl Default for Season {
    fn default() -> Season {
        Season { snow_line: 1_780.0, autumn: 1.0, mist: 0.0, mist_depth: 60.0, lamps: 0.0, winter: 0.0, white: 0.0, frost: 0.0 }
    }
}

/// Contact and short recovery strip for up to two cars, relative to this camera.
pub(crate) type Tyres = [[[f32;4];2];8];

/// Keep in step with `Land` in land.wgsl.
pub use towns::SHOP_SIGNS;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LandUniforms {
    season: [f32; 4],
    paint: [f32; 4],
    runway: [f32; 4],
    grass: [f32; 4],
    grass_cell: [f32; 4],
    grass_near: [f32; 4],
    grass_planes: [f32; 4],
    trees: [f32; 4],
    rotor: [f32; 4],
    look: [f32; 4],
    panels: [[f32; 4]; 64],
    wash: [[f32; 4]; WASH],
    tyres: Tyres,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Glow {
    at: [f32; 4],
    light: [f32; 4],
}

/// How far a street lamp lights the road round it, metres.
const LAMP_REACH: f32 = 11.0;

/// Distances that depend on what the machine can afford, metres.
struct Budget {
    /// Trees are drawn up to here; beyond, the land's own canopy stands for them.
    sight: f32,
    /// Full models, then simple ones, then crowns of a few triangles.
    full: f32,
    simple: f32,
    /// Passed to `Squares`: the land's triangles halve in size each time this doubles.
    fineness: f64,
    /// Near fine and mid squares of grass, scrub and small stones: cells to a side, and metres to a cell.
    grass: [(u32, f32); 2],
    /// Cells to a side of each of the five squares of broken ice: see ice.wgsl.
    seracs: u32,
    /// How far off big roads and railways are drawn, then streets and car parks, then buildings; and the least
    /// share of its distance that a building must measure to be drawn.
    big_roads: f32,
    lanes: f32,
    buildings: f32,
    least: f32,
    /// Streamed street-level furniture (street lights, signs, hydrants, poles, parked cars): horizontal range,
    /// altitude ceiling above ground, chunks streamed per frame while moving, and visible instance cap.
    street_sight: f32,
    street_ceiling: f32,
    street_chunks: usize,
    street_max: usize,
    /// Within how many metres the cars in a car park are drawn as cars, and at most how many.
    parked: [f64; 2],
    /// The same for roofs whose snow has a depth.
    roofs: [f64; 2],
}

const TV: Budget = Budget { sight: 1_800.0, full: 80.0, simple: 300.0, fineness: 88.0, grass: [(84, 0.72), (110, 2.1)], seracs: 72, big_roads: 30_000.0, lanes: 9_000.0, buildings: 9_000.0, least: 0.0022, street_sight: 420.0, street_ceiling: 420.0, street_chunks: 1, street_max: 450, parked: [65.0, 24.0], roofs: [75.0, 14.0] };
const MAC: Budget = Budget { sight: 2_600.0, full: 170.0, simple: 550.0, fineness: 128.0, grass: [(132, 0.56), (180, 1.7)], seracs: 104, big_roads: 60_000.0, lanes: 15_000.0, buildings: 18_000.0, least: 0.0016, street_sight: 680.0, street_ceiling: 650.0, street_chunks: 2, street_max: 1_200, parked: [100.0, 48.0], roofs: [160.0, 60.0] };

// Preserve plant locations and increase the radius of both ground layers.
const ULTRA: Budget = Budget {
    sight: 3300., full: 300., simple: 900., fineness: 192.,
    grass: [(192, 0.56), (256, 1.7)], seracs: 144,
    street_sight: 1000., street_chunks: 4, street_max: 2400,
    buildings: 24000., least: 0.0011, roofs: [260., 150.], ..MAC
};

impl Budget {
    /// A long lens brings far trees close, and shows few of them at once.
    fn through(&self, camera: &Camera) -> Budget {
        let closer = (0.55 / (camera.fov_y * 0.5).tan()).max(1.0) as f32;
        let sight = self.sight;
        Budget { full: (self.full * closer).min(sight * 0.7), simple: (self.simple * closer).min(sight), ..*self }
    }
}

fn budget(gpu: &Gpu) -> &'static Budget {
    match gpu.quality.detail { 0 => &TV, 1 => &MAC, _ => &ULTRA }
}

/// Grass is drawn below this height above the ground.
const GRASS_CEILING: f64 = 200.0;
// Five triangles in the field. In the inner square, three groups of
// nine curved blades with three triangles apiece. Keep in step with grass.wgsl.
const FIELD: u32 = 5 * 3;
const CONTACT: u32 = 7 * 6; // One quad for each distinct close root.
const BLADES: u32 = 3 * 9 * 9;

// Two points at the root, two at the knee, one tip. Adjacent triangles
// share the wind, lighting and tyre calculations at their common corners.
// The first FIELD vertex numbers belong to the non-indexed field draw.
// Pad the upload to four bytes. Only BLADES indices are drawn.
fn blade_indices() -> [u16; BLADES as usize + 1] {
    let order = [0,1,2, 2,1,3, 2,3,4];
    core::array::from_fn(|i| if i < BLADES as usize { FIELD as u16 + (i/9) as u16 * 5 + order[i%9] } else { 0 })
}

// Horizontal wedge enclosing all four corner rays, independent of ground
// elevation. A steep view can see behind the horizontal eye direction:
// in that case leave all cells to the ordinary vertex and clip tests.
fn grass_planes(camera: &Camera, aspect: f64) -> [f32;4] {
    let forward = camera.att.forward();
    let axis = forward.flat().unit_or(V3::ZERO);
    let side = V3::UP.cross(axis);
    let height = guns_core::math::tan(camera.fov_y*0.5);
    let mut slopes = [0_f64;2];
    for x in [-1.,1.] {
        for y in [-1.,1.] {
            let ray = forward + camera.att.right()*(x*height*aspect) + camera.att.up()*(y*height);
            let ahead = ray.dot(axis);
            if ahead <= 0.001 { return [0.;4]; }
            let slope = ray.dot(side)/ahead;
            slopes[0] = slopes[0].max(-slope);
            slopes[1] = slopes[1].max(slope);
        }
    }
    let left = (axis*slopes[0]+side).unit();
    let right = (axis*slopes[1]-side).unit();
    [left.x as f32,left.z as f32,right.x as f32,right.z as f32]
}

#[test]
fn grass_wedge_keeps_the_whole_pane_at_any_height() {
    for aspect in [0.44,0.89,1.78,3.55] {
        for (pitch,bank) in [(0.,0.),(-0.42,0.3),(0.85,-1.1),(-1.56,0.)] {
            let att = guns_core::Quat::from_heading_pitch_bank(2.4,pitch,bank);
            let camera = Camera { eye: V3::ZERO, att, fov_y: 1.1, near: 0.1 };
            let [a,b,c,d] = grass_planes(&camera,aspect).map(f64::from);
            if pitch < -1.5 { assert_eq!([a,b,c,d],[0.;4]); }
            if pitch == 0. {
                let off = att.right();
                assert!((a*off.x+b*off.z).min(c*off.x+d*off.z) < -0.3);
            }
            for i in -5..=5 {
                for j in -5..=5 {
                    let ray = att.forward()+(att.right()*(aspect*f64::from(i))+att.up()*f64::from(j))
                        *(guns_core::math::tan(0.55)/5.);
                    assert!(a*ray.x+b*ray.z >= -1e-6 && c*ray.x+d*ray.z >= -1e-6);
                }
            }
        }
    }
}

fn blade_side(side: u32) -> u32 {
    if side == TV.grass[1].0 { 16 } else { 26 }
}
/// And ice below this.
const SERAC_CEILING: f64 = 700.0;
const PATCH_ROOM: usize = 512;
const GROUNDS: usize = 5;

struct Pipelines {
    /// See [`patches::Seen::program`].
    ground: [wgpu::RenderPipeline; GROUNDS],
    /// By [`crowd::Fade`], for the trees of cut-out boughs and for everything else.
    scenery: [[wgpu::RenderPipeline; 4]; 2],
    grass: wgpu::RenderPipeline,
    contact: wgpu::RenderPipeline,
    seracs: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
    made: wgpu::RenderPipeline,
    beds: wgpu::RenderPipeline,
    /// Snow thrown up beside the roads.
    banks: wgpu::RenderPipeline,
    runways: wgpu::RenderPipeline,
    /// Plain near, dedicated near shopfronts (<= 180 m), and far: see towns.rs.
    buildings: [wgpu::RenderPipeline; 3],
    roof_snow: wgpu::RenderPipeline,
}

/// Air blown down on the ground by a helicopter: where, and how fast, m/s.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blown {
    pub at: V3,
    pub speed: f32,
}

impl Blown {
    pub fn under(aircraft: &guns_core::JetFrame) -> Blown {
        Blown { at: aircraft.pos, speed: aircraft.surfaces.rotors.wash }
    }
}

pub struct Land {
    pub(crate) tyres: Tyres,
    pub season: Season,
    pub blown: Blown,
    /// How hard the noise of jets shakes canvas and flags, 0 to 1.
    pub noise: f32,
    /// Where the camera is about to jump to, and how many squares of trees to grow there with each picture
    /// until it does. Then the jump costs no more than any other picture.
    pub next: Option<(V3, usize)>,
    /// Whom the trees and the painted ground are for, when several cameras share them: a place between them all.
    pub about: Option<V3>,
    /// A small light that somebody has left on the ground: where, and its colour.
    pub torch: Option<(V3, [f32; 3])>,
    /// Where a low jet has just gone over: see [`guns_life::Picture::wash`].
    pub(crate) panels: Vec<[f32;4]>,
    pub(crate) wash: Vec<(V3, f32, f32)>,
    /// The parked cars that are near enough to be more than boxes.
    pub taken: Vec<[f64;2]>,
    pub(crate) parked: Vec<guns_life::Body>,
    pub hills: Hills,
    /// Where the sun may soon jump to, when that is known.
    pub next_sun: Option<V3>,
    /// Work out the hills' shadows whole as soon as the sun moves, for pictures that have to be right the first
    /// time. Otherwise it takes a dozen pictures, and none of them waits.
    pub at_once: bool,
    /// What the pipelines were made for.
    map: &'static Map,
    outer_layouts: [wgpu::BindGroupLayout; 2],
    layout: wgpu::BindGroupLayout,
    scenery_layout: wgpu::BindGroupLayout,
    pipelines: Option<InAir<Pipelines>>,
    uniforms: wgpu::Buffer,
    /// Clamped and slanting, repeating and slanting, clamped and plain.
    samplers: [wgpu::Sampler; 3],
    patch_indices: wgpu::Buffer,
    blade_indices: wgpu::Buffer,
    patches: wgpu::Buffer,
    placed: wgpu::Buffer,
    origins: wgpu::Buffer,
    /// Where the middle of each square of the map lies from the eye: see grid.rs.
    squares: wgpu::Buffer,
    /// Room for the roofs with snow on them, and which there are.
    blankets: wgpu::Buffer,
    snowed_under: Vec<roofs::Blanket>,
    loaded: Option<Loaded>,
    /// Land that is all here and not yet shown, with the shadows of its hills.
    waiting: Option<(Loaded, HillShade)>,
    frame: Drawn,
}

/// What this frame draws, worked out by `prepare`.
#[derive(Default)]
struct Drawn {
    /// Patches for each of the ground's programs, as they lie in the buffer.
    tiers: [core::ops::Range<u32>; GROUNDS],
    grass: u32,
    blades: u32,
    /// Cells of broken ice.
    seracs: u32,
    lamps: u32,
}

/// Near-field resources only. The second camera still uses the same terrain,
/// packed models, road network, lighting, visibility buffers and hill shadows.
struct LocalScenery {
    district: District,
    plants: Plants,
    paint: Paint,
    group: wgpu::BindGroup,
}

struct Loaded {
    other: Option<Box<LocalScenery>>,
    views: Vec<wgpu::TextureView>,
    ground: Arc<Ground>,
    squares: Squares,
    climate: Arc<[u8]>,
    soil: Arc<Soil>,
    outlook: Vec<[f32; 2]>,
    far_water: Vec<f32>,
    kit: Kit,
    places: Places,
    district: District,
    plants: Plants,
    paint: Paint,
    /// Shadows for another sun being worked out, and whether they are ready.
    casting: Option<Pending>,
    spare: Option<Hills>,
    /// The sun the hills' shadows were worked out for.
    sun: Option<V3>,
    group: wgpu::BindGroup,
    scenery_group: wgpu::BindGroup,
    _tree_textures: [wgpu::Texture; 3],
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    lamps: wgpu::Buffer,
    /// The feet of the coast's street lamps, and how the ground leans there, east and north.
    street: Vec<(V3, [f32; 2])>,
    crowd: Crowd,
    built: Option<Standing>,
}

/// The real roads and buildings of a map that has them.
struct Standing {
    what: Arc<Built>,
    middles: Vec<V3>,
    made: Made,
    buildings: Buildings,
    strips: wgpu::Buffer,
}

impl Land {
    pub fn new(gpu: &Gpu, frame_layout: &wgpu::BindGroupLayout, jet_shadows: &wgpu::BindGroupLayout) -> Land {
        let device = &gpu.device;
        let layout = layout(device);
        let scenery_layout = scenery_layout(device);
        let sampler = |label, address, slanting| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: if slanting > 1 { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
                anisotropy_clamp: slanting,
                ..Default::default()
            })
        };
        // Every step up costs another set of reads on ground seen at a slant, which is most of it.
        let slanting = match gpu.quality.detail { 0 => 2, 1 => 4, _ => 16 };
        let buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Land {
            season: Season::default(),
            blown: Blown::default(),
            noise: 0.0,
            next: None,
            about: None,
            torch: None,
            panels: Vec::new(),
            tyres: Tyres::default(),
            wash: Vec::with_capacity(WASH),
            taken: Vec::new(),
            parked: Vec::new(),
            hills: Hills::new(gpu),
            next_sun: None,
            at_once: true,
            map: &maps::CANYON,
            // The first map may be different. Both the draft and the finished land use its pipelines.
            pipelines: None,
            outer_layouts: [frame_layout.clone(), jet_shadows.clone()],
            layout,
            scenery_layout,
            uniforms: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("land"),
                size: size_of::<LandUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            samplers: [
                sampler("spread", wgpu::AddressMode::ClampToEdge, slanting),
                sampler("repeats", wgpu::AddressMode::Repeat, slanting),
                sampler("blended", wgpu::AddressMode::ClampToEdge, 1),
            ],
            blade_indices: filled(gpu, "blade indices", wgpu::BufferUsages::INDEX, &blade_indices()),
            patch_indices: filled(gpu, "patch indices", wgpu::BufferUsages::INDEX, &patches::indices()),
            patches: buffer("patches", PATCH_ROOM * size_of::<Patch>()),
            placed: buffer("trees and buildings", ROOM * size_of::<Placed>()),
            blankets: buffer("snow on roofs", roofs::ROOM * size_of::<roofs::Blanket>()),
            snowed_under: Vec::new(),
            origins: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("origins"),
                size: (ORIGINS * 16) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            squares: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("squares"),
                size: (grid::COUNT * 16) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            loaded: None,
            waiting: None,
            frame: Drawn::default(),
        }
    }

    /// East variation in degrees, including while the detailed ground is streaming.
    pub fn variation(&self) -> f64 {
        self.map.variation
    }

    /// Make ready to draw this map. It takes a moment, so do it before the first picture where that can be;
    /// [`Land::settle`] does it otherwise.
    pub fn expect(&mut self, gpu: &Gpu, map: &'static Map) {
        if self.pipelines.is_none() || self.map != map {
            let [frame, jets] = &self.outer_layouts;
            self.pipelines = Some(InAir::open(|thick| pipelines(gpu, [frame, &self.layout, jets], &self.scenery_layout, map, thick)));
            self.map = map;
            self.season.snow_line = map.snow_line as f32;
        }
    }

    /// See [`InAir`].
    pub(crate) fn suit(&mut self, gpu: &Gpu, thick: bool) {
        let ([frame, jets], layout, scenery_layout, map) = (&self.outer_layouts, &self.layout, &self.scenery_layout, self.map);
        if let Some(set) = &mut self.pipelines {
            set.suit(thick, |thick| pipelines(gpu, [frame, layout, jets], scenery_layout, map, thick));
        }
    }

    /// Takes a second or two, so do it behind a loading screen. Until then nothing is drawn.
    pub fn load(&mut self, gpu: &Gpu, files: &LandFiles<'_>) -> Result<(), LandError> {
        let prepared = Prepared::new(files.world, files.sun)?;
        let laid = files.built.map(|b| prepared.lay(b)).transpose()?;
        self.settle(gpu, Arrival::whole(gpu, prepared, laid.as_ref()), files.scenery, files.built)
    }

    /// Show land that has arrived. `scenery` is the file scenery/scenery.gws, and `built` the map's roads and
    /// towns, if what was laid of them is in the arrival.
    pub fn settle(&mut self, gpu: &Gpu, arrival: Arrival, scenery: &[u8], built: Option<[&[u8]; 2]>) -> Result<(), LandError> {
        self.wait(gpu, arrival, scenery, built)?;
        self.change(gpu);
        Ok(())
    }

    /// The same without showing it yet: grow its trees with [`Land::grow`], and then [`Land::change`] costs no more
    /// than any other picture.
    pub fn wait(&mut self, gpu: &Gpu, arrival: Arrival, scenery: &[u8], built: Option<[&[u8]; 2]>) -> Result<(), LandError> {
        self.expect(gpu, arrival.map());
        self.waiting = Some(Loaded::new(gpu, arrival, scenery, built, self)?);
        Ok(())
    }

    /// Grow one square of trees round this place on the land that waits. False when there are enough.
    pub fn grow(&mut self, gpu: &Gpu, eye: V3, _sun: V3) -> bool {
        let Some((l, _)) = &mut self.waiting else { return false };
        let sight = budget(gpu).sight as f64;
        if eye.y - l.ground.ceiling(eye.x, eye.z, sight) >= sight {
            return false;
        }
        let built = l.built.as_ref().map(|b| b.what.clone());
        let bed = Bed { soil: &l.soil, ground: &l.ground, places: &l.places, built: built.as_deref() };
        l.plants.grow_one(eye, [self.season.autumn, self.season.winter], sight.max(paint::HALF + 300.0), &bed)
    }

    /// Show the land that waits, in place of any that is shown.
    pub fn change(&mut self, gpu: &Gpu) {
        if let Some((loaded, shade)) = self.waiting.take() {
            self.hills.show(gpu, &shade);
            self.loaded = Some(loaded);
        }
    }

    /// The ground the picture stands on, once it is loaded. Shared, so that the flight stands on it too.
    pub fn ground(&self) -> Option<&Arc<Ground>> {
        self.loaded.as_ref().map(|l| &l.ground)
    }

    /// The real roads and buildings, on a map that has them.
    pub fn roads(&self) -> Option<&Arc<Roads>> {
        self.loaded.as_ref()?.built.as_ref().map(|b| &b.what.roads)
    }
    pub fn towns(&self) -> Option<&Arc<Towns>> {
        self.loaded.as_ref()?.built.as_ref().map(|b| &b.what.towns)
    }

    /// Triangles of roads and of buildings in the frame last chosen.
    /// Submitted land geometry, including the two grass draws and both sides of LOD fades.
    pub fn geometry(&self) -> (usize, usize) {
        let Some(l) = &self.loaded else { return (0, 0) };
        let mut calls = l.crowd.draws.len();
        let mut triangles = l.crowd.draws.iter().map(|b| b.indices.len() / 3 * b.rows.len()).sum::<usize>();
        for tier in &self.frame.tiers {
            calls += usize::from(!tier.is_empty());
            triangles += tier.len() * self.patch_indices.size() as usize / 6;
        }
        for (rows, per_row) in [(self.frame.grass, FIELD / 3), (self.frame.blades, BLADES / 3), (self.frame.blades, CONTACT / 3),
                                (self.frame.seracs, 2), (self.frame.lamps, 1)] {
            calls += usize::from(rows > 0);
            triangles += rows as usize * per_row as usize;
        }
        if let Some(b) = &l.built {
            calls += b.made.calls() + b.buildings.calls() + usize::from(b.made.runways() > 0);
            calls += usize::from(!self.snowed_under.is_empty());
            triangles += self.snowed_under.len() * roofs::CORNERS as usize / 3;
            triangles += (b.made.triangles() + b.buildings.triangles() + 16 * b.made.runways()) as usize;
        }
        (triangles, calls)
    }

    pub fn building_instances(&self) -> u32 {
        self.loaded.as_ref().and_then(|l| l.built.as_ref()).map_or(0, |b| b.buildings.instances())
    }

    pub fn built_triangles(&self) -> (u32, u32) {
        self.loaded.as_ref().and_then(|l| l.built.as_ref()).map_or((0, 0), |b| (b.made.triangles(), b.buildings.triangles()))
    }

    /// Resident plants and submitted scenery instances for the most recent eye.
    pub fn vegetation_stats(&self) -> (usize, usize) {
        self.loaded.as_ref().map_or((0,0), |l| (
            l.plants.squares().map(|q| q.placed.len()).sum(),
            l.crowd.draws.iter().map(|d| d.rows.len()).sum(),
        ))
    }

    /// Triangles and draw calls submitted for scenery (trees and standing props) in the last frame.
    pub fn scenery_geometry(&self) -> (usize, usize) {
        self.loaded.as_ref().map_or((0, 0), |l| (
            l.crowd.draws.iter().map(|b| b.indices.len() / 3 * b.rows.len()).sum(),
            l.crowd.draws.len(),
        ))
    }

    /// Scenery `(triangles, calls, instances)` split by fade state: Whole, Near, Out, In.
    pub fn scenery_breakdown(&self) -> [(usize, usize, usize); 4] {
        let mut out = [(0, 0, 0); 4];
        if let Some(l) = &self.loaded {
            for b in &l.crowd.draws {
                let slot = &mut out[b.fade as usize];
                slot.0 += b.indices.len() / 3 * b.rows.len();
                slot.1 += 1;
                slot.2 += b.rows.len();
            }
        }
        out
    }

    /// Estimated rasterized scenery pixels (dots) in the last frame: `(total, alpha_tested)`.
    pub fn scenery_dots(&self) -> (u64, u64) {
        self.loaded.as_ref().map_or((0, 0), |l| (l.crowd.dots[0], l.crowd.dots[1]))
    }

    /// Ensure coastal models (redwood, yucca, palm, sage) are present in the loaded kit, for study shots.
    pub fn ensure_coast(&mut self, gpu: &Gpu) {
        let Some(l) = &mut self.loaded else { return };
        if l.kit.find("redwood").is_ok() { return; }
        l.kit.coast(gpu.quality.detail > 0);
        l.corners = filled::<Corner>(gpu, "scenery corners", wgpu::BufferUsages::VERTEX, &l.kit.corners);
        l.indices = filled(gpu, "scenery indices", wgpu::BufferUsages::INDEX, &l.kit.indices);
        l.plants.refresh_sizes(&l.kit);
    }

    /// Plant isolated specimen trees through the real vegetation pipeline, for visual inspection.
    pub fn set_specimens(&mut self, specimens: &[(&str, [f64; 2], f32, [f32; 3])]) -> Result<(), LandError> {
        let Some(l) = &mut self.loaded else { return Ok(()) };
        let mut next = Vec::with_capacity(specimens.len());
        for &(name, at, scale, color) in specimens {
            next.push((l.kit.find(name)?, at, scale, color));
        }
        l.other = None;
        l.paint.forget();
        l.plants.specimens = next;
        l.plants.forget();
        Ok(())
    }

    /// Cover fractions `(forest, field, water, gravel)` at a world coordinate.
    pub fn cover_at(&self, east: f64, north: f64) -> [f32; 4] {
        self.loaded.as_ref().map_or([0.0; 4], |l| l.soil.cover_at(east, north))
    }

    /// Streamed street-furniture state: `(loaded_chunks, loaded_items, loaded_lamps)`.
    pub fn district_stats(&self) -> (usize, usize, usize) {
        self.loaded.as_ref().map_or((0, 0, 0), |l| l.district.stats())
    }

    /// Driveway parked cars as `(at, heading, ground_y)`, for solid collision in `guns-app`.
    pub fn driveway_cars(&self) -> Vec<([f64; 2], f64, f64)> {
        self.loaded
            .as_ref()
            .and_then(|l| l.built.as_ref())
            .map(|b| b.buildings.parked.iter().filter(|p| p.is_driveway()).map(parked::Parked::pose).collect())
            .unwrap_or_default()
    }

    /// Loaded footpaths for on-site capture, from the bottom tread to the verge.
    pub fn garden_walks(&self) -> impl Iterator<Item=[[f64;2];2]> + '_ {
        self.loaded.iter().flat_map(|l|l.district.chunks()).flat_map(|c|c.walks.iter().copied())
    }

    pub(crate) fn drop_other(&mut self) {
        if let Some(l) = &mut self.loaded { l.other = None; }
    }

    pub(crate) fn has_other(&self) -> bool {
        self.loaded.as_ref().is_some_and(|l| l.other.is_some())
    }

    /// Swap only between submissions, when the previous view is already encoded.
    pub(crate) fn swap_local(&mut self, gpu: &Gpu) {
        let Some(l) = &self.loaded else { return };
        if l.other.is_none() {
            let paint = Paint::new(gpu, &self.samplers[2]);
            let group = Loaded::bind(gpu, self, &l.views, &paint);
            let mut plants = Plants::new(&l.kit, self.season.snow_line as f64).expect("validated scenery kit");
            plants.clearing = l.plants.clearing;
            plants.specimens = l.plants.specimens.clone();
            plants.kept.clone_from(&l.plants.kept);
            plants.burnt = l.plants.burnt.clone();
            let district = l.district.another();
            self.loaded.as_mut().unwrap().other = Some(Box::new(LocalScenery { district, plants, paint, group }));
        }
        let l = self.loaded.as_mut().unwrap();
        let other = l.other.as_mut().unwrap();
        std::mem::swap(&mut l.plants, &mut other.plants);
        std::mem::swap(&mut l.district, &mut other.district);
        std::mem::swap(&mut l.paint, &mut other.paint);
        std::mem::swap(&mut l.group, &mut other.group);
    }

    /// Mark burnt hillside cells so standing spruce and birch turn into scorched and blackened trunks.
    pub fn set_burnt(&mut self, burnt: Option<Burnt>) {
        if let Some(l) = &mut self.loaded {
            l.plants.set_burnt(burnt.clone());
            if let Some(other) = &mut l.other {
                other.plants.set_burnt(burnt);
            }
        }
    }

    /// Reserve the ground under temporary buildings. Regrow the same
    /// seeded woodland when the players leave the activity.
    pub fn clearing(&mut self, area:Option<([f64;2],[f64;2])>) {
        if let Some(l) = &mut self.loaded && l.plants.clearing!=area {
            l.other = None;
            l.paint.forget();
            l.plants.clearing=area;
            l.plants.forget();
        }
    }

    /// Keep these yards clear of trees for good, with room for boughs around them. Regrows what is near
    /// when the list changes, so set it once.
    pub fn keep_clear(&mut self, kept: &[Kept]) {
        if let Some(l) = &mut self.loaded && l.plants.kept != kept {
            l.other = None;
            l.paint.forget();
            l.plants.kept = kept.to_vec();
            l.plants.forget();
        }
    }

    /// Put these on the ground in place of the last visitors, and clear the trees from around them. Costs
    /// a moment, so do it with a cut.
    pub fn receive(&mut self, visitors: &[Visitor]) -> Result<(), LandError> {
        let Some(l) = self.loaded.as_mut().filter(|l| l.places.visitors() != visitors) else { return Ok(()) };
        l.places.receive(&l.kit, &l.ground, visitors)?;
        l.other = None;
        l.plants.forget();
        l.paint.forget();
        Ok(())
    }

    /// These aircraft of `guns_world::base::PARKED` are away, and so are the wheels that the big ones stand on.
    pub fn leave_out(&mut self, missing: &[usize]) {
        if let Some(l) = &mut self.loaded {
            l.places.leave_out(&l.kit, missing);
        }
    }

    /// The same with what covers it, for whatever is to live there.
    pub fn country(&self) -> Option<Arc<Countryside>> {
        self.loaded.as_ref().map(|l| Arc::new(Countryside { ground: l.ground.clone(), climate: l.climate.clone(), soil: l.soil.clone() }))
    }

    /// The houses, for whoever lives in them.
    pub fn homes(&self) -> Vec<guns_life::Home> {
        let Some(l) = &self.loaded else { return Vec::new() };
        if let Some(b) = &l.built {
            return clear::homes(&b.what.towns, &l.ground);
        }
        let houses = l.places.standing.iter().filter(|s| l.kit.items[s.item].name.starts_with("house"));
        houses.map(|s| guns_life::Home { at: s.at, heading: s.heading, tall: l.kit.items[s.item].height() as f64 }).collect()
    }

    /// Choose what to draw. Call it before the scene's own pass begins.
    pub fn prepare(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, camera: &Camera, light: &Light, size: (u32, u32)) {
        let Some(l) = &mut self.loaded else { return };
        let budget = &budget(gpu).through(camera);
        let aspect = size.0 as f64 / size.1.max(1) as f64;
        let eye = camera.eye;
        l.shade_hills(gpu, &mut self.hills, light.sun, self.next_sun, self.at_once);

        let built = l.built.as_ref().map(|b| b.what.clone());
        // Trees are drawn only from within their range, so high up there are none to tend.
        let above_ground = eye.y - l.ground.height(eye.x, eye.z);
        let sight = budget.sight as f64;
        if eye.y - l.ground.ceiling(eye.x, eye.z, sight) < sight {
            let bed = Bed { soil: &l.soil, ground: &l.ground, places: &l.places, built: built.as_deref() };
            l.plants.tend(self.about.map_or(eye, |a| V3 { y: eye.y, ..a }), self.next, [self.season.autumn, self.season.winter], sight.max(paint::HALF + 300.0), &bed);
        }
        l.district.tend(self.about.map_or(eye, |a| V3 { y: eye.y, ..a }), self.next, above_ground, budget, &l.kit, &l.ground, Some(&l.soil), built.as_deref());
        let ink = Ink { kit: &l.kit, ground: &l.ground, places: &l.places, district: &l.district, plants: &l.plants, built: built.as_deref(), sun: light.sun };
        let middle = l.paint.follow(gpu, encoder, self.about.unwrap_or(eye), &ink);

        let mut patches = l.squares.in_view(camera, aspect);
        patches.truncate(PATCH_ROOM);
        // Each program's together, and still the nearest first.
        patches.sort_by_key(patches::Seen::program);
        let mut from = 0;
        self.frame.tiers = core::array::from_fn(|k| {
            let first = from;
            from += patches.iter().filter(|p| p.program() == k).count() as u32;
            first..from
        });
        let rows: Vec<Patch> = patches.into_iter().map(|p| p.patch).collect();
        gpu.queue.write_buffer(&self.patches, 0, bytemuck::cast_slice(&rows));

        let view = View::new(camera, aspect);
        let full = crowd::thinned(budget.full, l.plants.thickness(eye, &l.kit));
        let fy = size.1.max(1) as f64 / (2.0 * guns_core::math::tan(camera.fov_y * 0.5));
        let pixel_scale = (fy * fy) as f32;
        l.crowd.gather(gpu, &self.placed, &view, budget, full, pixel_scale, &l.kit, &l.plants, &l.places, &l.district, self.wash.len() > 1);
        gpu.queue.write_buffer(&self.origins, 0, bytemuck::cast_slice(&l.crowd.origins));

        self.parked.clear();
        self.snowed_under.clear();
        let mut within = 0.0;
        if let Some(b) = &mut l.built {
            let rows: Vec<[f32; 4]> = b.middles.iter().map(|m| (*m - eye).to_f32()).map(|[x, y, z]| [x, y, z, 0.0]).collect();
            gpu.queue.write_buffer(&self.squares, 0, bytemuck::cast_slice(&rows));
            b.made.choose(&view, budget, &b.middles, above_ground, self.season.winter > 0.0);
            b.buildings.choose(&view, budget, &b.middles);
            b.buildings.vacancies(gpu,&b.middles,&self.taken);
            within = parked::nearest(&b.buildings.parked,&self.taken, eye, budget.parked, self.season.winter > 0.5, &mut self.parked);
            if self.season.winter > 0.05 && above_ground < budget.roofs[0] {
                b.buildings.roofs.nearest(&b.middles, eye, budget.roofs, &mut self.snowed_under);
                gpu.queue.write_buffer(&self.blankets, 0, bytemuck::cast_slice(&self.snowed_under));
            }
            gpu.queue.write_buffer(&b.strips, 0, bytemuck::cast_slice(&b.made.strips(eye)));
        }

        let night = (1.0 - (light.sun.y - 0.02) / 0.14).clamp(0.0, 1.0) as f32;
        let mut glows: Vec<Glow> = if self.season.lamps > 0.0 { l.places.lamps.iter().map(|lamp| lamp.signals_to(eye, self.season.lamps)).collect() } else { Vec::new() };
        if self.season.lamps > 0.0 && above_ground <= budget.street_ceiling as f64 {
            let max_d2 = (budget.street_sight as f64).powi(2);
            let door_d2 = 220.0 * 220.0;
            let mut chunks: Vec<(f64, &neighbourhood::DistrictChunk)> = l
                .district
                .chunks()
                .filter_map(|c| {
                    let away = ((c.center - eye).length() - c.radius).max(0.0);
                    (away < budget.street_sight as f64 && view.holds(c.center - V3::UP * fallen(away), c.radius)).then_some((away, c))
                })
                .collect();
            chunks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut street_count = 0usize;
            for (_, chunk) in &chunks {
                for lamp in &chunk.lamps {
                    if street_count >= MAX_STREET_LAMPS {
                        break;
                    }
                    if (lamp.at - eye).length_sq() <= max_d2 && view.holds(lamp.at, 1.0) {
                        glows.push(lamp.seen_from(eye, self.season.lamps));
                        street_count += 1;
                    }
                }
            }
            // Front-door lamps come on from dusk, sharing the same capped lamp buffer.
            if night > 0.0 {
                let door_gain = self.season.lamps * night;
                for (_, chunk) in &chunks {
                    if street_count >= MAX_STREET_LAMPS {
                        break;
                    }
                    for lamp in &chunk.door_lamps {
                        if street_count >= MAX_STREET_LAMPS {
                            break;
                        }
                        if (lamp.at - eye).length_sq() <= door_d2 && view.holds(lamp.at, 0.5) {
                            glows.push(lamp.seen_from(eye, door_gain));
                            street_count += 1;
                        }
                    }
                }
            }
        }
        // Street lamps on the coast come on at dusk: the lamp, and what it lights of the road.
        if night > 0.0 {
            if *self.map == maps::ALASKA {
                for foot in guns_world::base::strip_masts() {
                    let at = foot+V3::UP*24.3;
                    if (at-eye).length_sq() < 1600.*1600. {
                        let lamp = places::Lamp { at, radius: 2., color: [1.,0.88,0.73] };
                        glows.push(lamp.seen_from(eye,8.*night));
                    }
                }
            }
            for &(foot, slope) in &l.street {
                let away = (foot - eye).length_sq();
                if away < 1_600.0 * 1_600.0 {
                    glows.push(places::Lamp { at: foot + V3::UP * 8.2, radius: 0.55, color: [1.0, 0.74, 0.42] }.seen_from(eye, 5.0 * night));
                }
                if away < 420.0 * 420.0 {
                    let [x, y, z] = (foot + V3::UP * 0.2 - eye).to_f32();
                    glows.push(Glow { at: [x, y, z, -LAMP_REACH], light: [slope[0], slope[1], 0.0, night] });
                }
            }
        }
        // The lamp itself, and the snow it lights round it.
        let torch = self.torch.iter().flat_map(|&(at, color)| [(0.35, 9.0), (2.4, 0.16)].map(|(radius, gain)| places::Lamp { at, radius, color }.seen_from(eye, gain)));
        glows.extend(torch);
        gpu.queue.write_buffer(&l.lamps, 0, bytemuck::cast_slice(&glows));
        self.frame.lamps = glows.len() as u32;

        let [(near_side, near_cell), (side, cell)] = budget.grass;
        // Two concentric squares ahead of the eye: dense grass, scrub and stones within ~30 m, coarser tufts beyond.
        let forward = camera.att.forward().flat().unit_or(V3::ZERO);
        let grid_at = |s: u32, c: f32, lead: f64| {
            let half = s as f64 * c as f64 * 0.5;
            let ahead = forward * (half * lead);
            let first = |v: f64| ((v - half) / c as f64).floor();
            (first(eye.x + ahead.x), first(eye.z + ahead.z))
        };
        let (near_east, near_north) = grid_at(near_side, near_cell, 0.70);
        let (east, north) = grid_at(side, cell, 0.85);
        // Outer ring matches grass.wgsl's single field grid; `inner * inner` holds the close curved blades.
        self.frame.grass = if above_ground < GRASS_CEILING { side * side } else { 0 };

        let inner = blade_side(side);
        self.frame.blades = if above_ground.abs() < f64::from(inner) * f64::from(cell) * 0.5 {
            inner * inner
        } else { 0 };

        // Where broken ice may stand about the eye.
        let icy = |east: f64, north: f64| l.soil.kinds_at(eye.x + east, eye.z + north)[0] > 0.3;
        let near_ice = above_ground < SERAC_CEILING && [(0.0, 0.0), (500.0, 0.0), (-500.0, 0.0), (0.0, 500.0), (0.0, -500.0), (1_200.0, 0.0), (-1_200.0, 0.0), (0.0, 1_200.0), (0.0, -1_200.0)].into_iter().any(|(e, n)| icy(e, n));
        self.frame.seracs = if near_ice { 5 * budget.seracs * budget.seracs } else { 0 };
        let home = l.ground.map().runways.first().unwrap_or_else(|| maps::CANYON.home());
        let (sin, cos) = home.heading().sin_cos();
        let s = &self.season;
        let uniforms = LandUniforms {
            season: [s.snow_line, s.autumn, s.mist, s.mist_depth],
            paint: [(middle.x - eye.x) as f32, (middle.z - eye.z) as f32, (0.5 / paint::HALF) as f32, (within * within) as f32],
            runway: [(home.threshold.x - eye.x) as f32, (home.threshold.z - eye.z) as f32, sin as f32, cos as f32],
            grass: [(east * cell as f64 - eye.x) as f32, (north * cell as f64 - eye.z) as f32, cell, side as f32],
            grass_cell: [east as f32, north as f32, inner as f32, above_ground as f32],
            grass_near: [(near_east * near_cell as f64 - eye.x) as f32, (near_north * near_cell as f64 - eye.z) as f32, near_cell, near_side as f32],
            grass_planes: grass_planes(camera,aspect),
            trees: [1.0 / budget.sight, full, budget.simple, self.wash.len() as f32],
            rotor: [(self.blown.at.x - eye.x) as f32, (self.blown.at.z - eye.z) as f32, (self.blown.speed / 12.0).clamp(0.0, 1.0), self.noise.clamp(0.0, 1.0)],
            look: [l.ground.map().height_step as f32, l.ground.map().northern as u32 as f32, budget.seracs as f32, self.season.winter],
            tyres: self.tyres,
            panels: std::array::from_fn(|i| self.panels.get(i).map_or([0.;4], |&[x,z,s,c]| {
                [(f64::from(x)-eye.x) as f32,(f64::from(z)-eye.z) as f32,s,c]
            })),
            wash: core::array::from_fn(|k| self.wash.get(k).map_or([0.0; 4], |(at, age, strength)| [(at.x - eye.x) as f32, (at.z - eye.z) as f32, *age, *strength])),
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    /// Everything that hides what is behind it, nearest first. `jet_shadows` is what falls on it.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, jet_shadows: &wgpu::BindGroup) {
        let Some(l) = &self.loaded else { return };
        let pipes = self.pipelines.as_ref().expect("loaded land has pipelines");
        pass.set_bind_group(2, jet_shadows, &[]);
        if !l.crowd.draws.is_empty() {
            pass.set_bind_group(1, &l.scenery_group, &[]);
            pass.set_vertex_buffer(0, l.corners.slice(..));
            pass.set_vertex_buffer(1, self.placed.slice(..));
            pass.set_index_buffer(l.indices.slice(..), wgpu::IndexFormat::Uint32);
            let mut set = None;
            for batch in &l.crowd.draws {
                if set != Some((batch.fade, batch.cutout)) {
                    set = Some((batch.fade, batch.cutout));
                    pass.set_pipeline(&pipes.scenery[usize::from(batch.cutout)][batch.fade as usize]);
                }
                pass.draw_indexed(batch.indices.clone(), 0, batch.rows.clone());
            }
        }
        pass.set_bind_group(1, &l.group, &[]);
        if let Some(b) = &l.built {
            b.buildings.draw(pass, &pipes.buildings);
            if !self.snowed_under.is_empty() {
                pass.set_pipeline(&pipes.roof_snow);
                pass.set_vertex_buffer(0, self.blankets.slice(..));
                pass.draw(0..roofs::CORNERS, 0..self.snowed_under.len() as u32);
            }
        }
        // Before the ground, which need not be worked out under it.
        if let Some(b) = l.built.as_ref().filter(|b| b.made.has_beds()) {
            pass.set_pipeline(&pipes.beds);
            b.made.draw_beds(pass, &self.squares);
        }
        pass.set_vertex_buffer(0, self.patches.slice(..));
        pass.set_index_buffer(self.patch_indices.slice(..), wgpu::IndexFormat::Uint16);
        let count = (self.patch_indices.size() / 2) as u32;
        for (pipeline, patches) in pipes.ground.iter().zip(&self.frame.tiers) {
            if !patches.is_empty() {
                pass.set_pipeline(pipeline);
                pass.draw_indexed(0..count, 0, patches.clone());
            }
        }
        if self.frame.grass > 0 {
            if self.frame.blades > 0 {
                pass.set_pipeline(&pipes.contact);
                pass.draw(0..CONTACT, 0..self.frame.blades);
            }
            pass.set_pipeline(&pipes.grass);
            pass.draw(0..FIELD, 0..self.frame.grass);
            if self.frame.blades > 0 {
                pass.set_index_buffer(self.blade_indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..BLADES, 0, 0..self.frame.blades);
            }
        }
        if self.frame.seracs > 0 {
            pass.set_pipeline(&pipes.seracs);
            pass.draw(0..6, 0..self.frame.seracs);
        }
        // Over the finished ground, and hidden by all that stands on it.
        if let Some(b) = &l.built {
            if b.made.has_banks() {
                pass.set_pipeline(&pipes.banks);
                b.made.draw_banks(pass, &self.squares);
            }
            pass.set_pipeline(&pipes.made);
            b.made.draw(pass, &self.squares);
            if b.made.runways() > 0 {
                pass.set_pipeline(&pipes.runways);
                pass.set_vertex_buffer(0, b.strips.slice(..));
                pass.draw(0..48, 0..b.made.runways());
            }
        }
    }

    /// Lights, once everything they shine over is there.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, jet_shadows: &wgpu::BindGroup) {
        let Some(l) = self.loaded.as_ref().filter(|_| self.frame.lamps > 0) else { return };
        let pipes = self.pipelines.as_ref().expect("loaded land has pipelines");
        pass.set_bind_group(1, &l.group, &[]);
        pass.set_bind_group(2, jet_shadows, &[]);
        pass.set_pipeline(&pipes.lamps);
        pass.set_vertex_buffer(0, l.lamps.slice(..));
        pass.draw(0..3, 0..self.frame.lamps);
    }
}

/// The land as those who live on it know it.
pub struct Countryside {
    ground: Arc<Ground>,
    climate: Arc<[u8]>,
    soil: Arc<Soil>,
}

// Bilinear texel centres and the same transition as coast_cold in land.wgsl.
fn winter_fraction(climate: &[u8], east: f64, north: f64) -> f64 {
    if climate.is_empty() { return 1.; }
    let side = climate.len().isqrt();
    let texel = |m: f64| ((m / (2.*guns_world::NEAR_HALF) + 0.5) * side as f64 - 0.5)
        .clamp(0., (side-1) as f64);
    let (x,z) = (texel(east),texel(north));
    let row = |j: usize| {
        let at = |i: usize| f64::from(climate[j*side + i]);
        let i = x as usize;
        at(i) + (at((i+1).min(side-1)) - at(i))*x.fract()
    };
    let j = z as usize;
    let zone = (row(j) + (row((j+1).min(side-1)) - row(j))*z.fract()) / 51.;
    1. - guns_core::math::smoothstep(zone,1.,2.)
}

#[test]
fn a_runway_lamp_is_a_small_lens_close_by_and_all_its_glare_from_afar() {
    let lamp = places::Lamp { at: V3::ZERO, radius: 0.5, color: [1.0; 3] };
    let seen = |away: f64| lamp.signals_to(guns_core::v3(0.0, 0.0, away), 150.0);
    assert!(seen(12.0).at[3] < 0.13 && seen(12.0).light[3] < 50.0);
    assert!(seen(400.0).at[3] == 0.5 && seen(400.0).light[3] == 150.0);
    // It never looks smaller as it comes nearer, by more than an eye would notice.
    let wide = |away: f64| f64::from(seen(away).at[3]) / away;
    assert!((2..80).all(|k| wide(f64::from(k) * 5.0) > 0.85 * wide(f64::from(k + 1) * 5.0)));
}

#[test]
fn coast_snow_follows_the_rendered_zone_between_texel_centres() {
    let half = guns_world::NEAR_HALF;
    let zones = [51,51,102,102];
    assert_eq!(winter_fraction(&zones,0.,-half),1.);
    assert_eq!(winter_fraction(&zones,0.,0.),0.5);
    assert_eq!(winter_fraction(&zones,0.,half),0.);
    assert_eq!(winter_fraction(&[],0.,0.),1.);
}

impl guns_life::Country for Countryside {
    fn winter_fraction(&self, east: f64, north: f64) -> f64 {
        winter_fraction(&self.climate, east, north)
    }
    fn height(&self, east: f64, north: f64) -> f64 {
        self.ground.height(east, north)
    }
    fn cover(&self, east: f64, north: f64) -> guns_life::Cover {
        let [forest, field, water, gravel] = self.soil.cover_at(east, north).map(f64::from);
        guns_life::Cover { forest, field, water, gravel }
    }
}

impl places::Lamp {
    fn seen_from(&self, eye: V3, gain: f32) -> Glow {
        let [x, y, z] = (self.at - eye).to_f32();
        Glow { at: [x, y, z, self.radius], light: [self.color[0], self.color[1], self.color[2], gain] }
    }

    /// A lamp beside a runway throws its light far along it, and from a mile off that glare is all there is to see. From close
    /// by it is a lens no wider than a hand is long, and not a ball of light as big as a man.
    fn signals_to(&self, eye: V3, gain: f32) -> Glow {
        const LENS: f32 = 0.12;
        let far = guns_core::math::smoothstep((self.at - eye).length(), 40.0, 320.0) as f32;
        let radius = self.radius.min(LENS + (self.radius - LENS).max(0.0) * far);
        places::Lamp { radius, ..*self }.seen_from(eye, gain * (0.3 + 0.7 * far))
    }
}

impl Standing {
    fn new(gpu: &Gpu, [roads, towns]: [&[u8]; 2], mut laid: Laying, ground: &Ground) -> Result<Standing, LandError> {
        let what = Built::new(Roads::read(roads)?, Towns::read(towns)?);
        let missing = || LandError("the roads and buildings have not all come".into());
        let made = Made::new(&mut laid, ground.map()).ok_or_else(missing)?;
        Ok(Standing {
            buildings: Buildings::new(gpu, &mut laid).ok_or_else(missing)?,
            strips: filled(gpu, "runways", wgpu::BufferUsages::VERTEX, &made.strips(V3::ZERO)),
            made,
            middles: grid::middles(ground),
            what: Arc::new(what),
        })
    }
}

impl Loaded {
    fn bind(gpu: &Gpu, land: &Land, views: &[wgpu::TextureView], paint: &Paint) -> wgpu::BindGroup {
        // The kinds of ground come last in both lists.
        let (kinds, terrain) = views.split_last().expect("terrain textures");

        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: land.uniforms.as_entire_binding() }];
        entries.extend((1..).zip(&land.samplers).map(|(binding, s)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) }));
        entries.extend((4..).zip(terrain.iter().chain([&paint.view])).map(|(binding, v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }));
        entries.push(wgpu::BindGroupEntry { binding: 12, resource: land.origins.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 14, resource: land.squares.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(kinds) });
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("land"), layout: &land.layout, entries: &entries })
    }

    fn bind_scenery(gpu: &Gpu, land: &Land, views: &[wgpu::TextureView], trees: &[wgpu::TextureView; 3]) -> wgpu::BindGroup {
        // views: [0] near_h, [1] far_h, [2] near_land, [3] near_cover, [4] far_land, [5] strokes, [6] tops, [7] kinds
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: land.uniforms.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&land.samplers[0]) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&land.samplers[1]) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&land.samplers[2]) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&views[2]) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&views[5]) },
            wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&views[6]) },
            wgpu::BindGroupEntry { binding: 12, resource: land.origins.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(&trees[0]) },
            wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::TextureView(&trees[1]) },
            wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::TextureView(&trees[2]) },
        ];
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("scenery"), layout: &land.scenery_layout, entries: &entries })
    }

    fn new(gpu: &Gpu, arrival: Arrival, scenery: &[u8], built: Option<[&[u8]; 2]>, land: &Land) -> Result<(Loaded, HillShade), LandError> {
        let Arrived { pictures, ground, climate, soil, outlook, far_water, shade, laid } = arrival.arrived();
        let built = built.map(|files| Standing::new(gpu, files, laid, &ground)).transpose()?;
        let mut kit = Kit::read(scenery, gpu.quality.detail > 0)?;
        if *ground.map() == maps::PACIFIC {
            kit.coast(gpu.quality.detail > 0);
        }
        let mut places = Places::new(&kit, &ground, Some(&soil), built.as_ref().map(|b| &*b.what))?;
        if *ground.map() == maps::ALASKA {
            ski::lifts(&mut kit, &mut places, &ground)?;
        }
        let district = District::new(&ground, built.as_ref().map(|b| &*b.what), places.origins[4]);
        let plants = Plants::new(&kit, land.season.snow_line as f64)?;
        let paint = Paint::new(gpu, &land.samplers[2]);
        let views: Vec<wgpu::TextureView> = pictures.iter().map(|t| t.create_view(&Default::default())).collect();
        let group = Self::bind(gpu, land, &views, &paint);
        let upload_sheet_array = |label: &str, layer0: bake::Copies<[u8; 4]>, layer1: bake::Copies<[u8; 4]>| -> wgpu::Texture {
            let side = layer0[0].0;
            let tex = picture_array(gpu, label, wgpu::TextureFormat::Rgba8Unorm, side, layer0.len(), 2);
            for (layer, mips) in [layer0, layer1].into_iter().enumerate() {
                for (level, (n, texels)) in mips.into_iter().enumerate() {
                    write_layer(gpu, &tex, level as u32, n, layer as u32, bytemuck::cast_slice(&texels));
                }
            }
            tex
        };
        let tree_textures = [
            upload_sheet_array(
                "tree color",
                bake::tree_color_mips(kit.sheets.color.texels.clone(), kit.sheets.color.width as usize),
                bake::leaf_color_mips(kit.sheets.leaf_color.texels.clone(), kit.sheets.leaf_color.width as usize),
            ),
            upload_sheet_array(
                "tree detail",
                bake::tree_detail_mips(kit.sheets.detail.texels.clone(), kit.sheets.detail.width as usize),
                bake::tree_detail_mips(kit.sheets.leaf_detail.texels.clone(), kit.sheets.leaf_detail.width as usize),
            ),
            upload_sheet_array(
                "tree snow",
                bake::tree_snow_mips(kit.sheets.snow.texels.clone(), kit.sheets.snow.width as usize),
                bake::leaf_winter_mips(kit.sheets.leaf_winter.texels.clone(), kit.sheets.leaf_winter.width as usize),
            ),
        ];
        let tree_views = tree_textures.each_ref().map(|t| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        });
        let scenery_group = Self::bind_scenery(gpu, land, &views, &tree_views);

        let street: Vec<_> = built.iter().filter(|_| *ground.map() == maps::PACIFIC).flat_map(|b| &b.what.towns.buildings)
            .filter(|b| b.build == guns_world::towns::Build::Glasshouse)
            .map(|b| {
                let [x, z] = b.at.map(f64::from);
                let lean = |dx: f64, dz: f64| ((ground.height(x + dx, z + dz) - ground.height(x - dx, z - dz)) / 12.0) as f32;
                (V3 { x, y: ground.height(x, z), z }, [lean(6.0, 0.0), lean(0.0, 6.0)])
            })
            .collect();
        let most_lamps = (places.lamps.len() + 5 + MAX_STREET_LAMPS + 2 + 2 * street.len()) * size_of::<Glow>();
        let loaded = Loaded {
            other: None, views,
            squares: Squares::new(&ground, &soil, &rare_places(ground.map()), budget(gpu).fineness),
            corners: filled::<Corner>(gpu, "scenery corners", wgpu::BufferUsages::VERTEX, &kit.corners),
            indices: filled(gpu, "scenery indices", wgpu::BufferUsages::INDEX, &kit.indices),
            lamps: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lamps"),
                size: most_lamps as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            street,
            outlook,
            far_water,
            sun: Some(shade.sun),
            casting: None,
            spare: None,
            crowd: Crowd::default(),
            built,
            ground,
            climate: climate.into(),
            soil: Arc::new(soil),
            kit,
            places,
            district,
            plants,
            paint,
            group,
            scenery_group,
            _tree_textures: tree_textures,
        };
        Ok((loaded, shade))
    }

    /// Have the hills' shadows right for this sun, or on the way to it, and with nothing better to do get ready
    /// for the next.
    fn shade_hills(&mut self, gpu: &Gpu, hills: &mut Hills, sun: V3, next: Option<V3>, at_once: bool) {
        // A driving clock advances every tick. Finish a nearby cast instead of
        // restarting its first rows forever. Direct lighting still tracks every tick.
        let close = |a: V3, b: V3| a == b || (!at_once && (a-b).length_sq() < 0.004 * 0.004);
        let now = self.sun.is_none_or(|lit| !close(lit,sun));
        let target = if now { Some(sun) } else { next.filter(|n| !close(*n,sun)) };
        let Some(target) = target else { return };
        if self.casting.as_ref().is_none_or(|p| !close(p.cast.sun,target)) {
            self.casting = Some(Pending::new(self.ground.map().height_step,target));
        }
        let rows = if at_once { usize::MAX } else if now { ROWS_NOW } else { ROWS_AHEAD };
        let pending = self.casting.as_mut().unwrap();
        let ready = pending.advance(gpu, &mut self.spare, [&self.ground.near, &self.ground.far], &self.outlook, &self.far_water, rows);
        if now && ready {
            self.sun = Some(pending.cast.sun);
            self.paint.forget();
            if let Some(other) = &mut self.other { other.paint.forget(); }
            let next = self.spare.as_mut().expect("completed hill maps");
            next.generation = hills.generation.wrapping_add(1);
            std::mem::swap(hills, next);
            self.casting = None;
        }
    }
}

/// Rows of the hills' shadows worked out with each picture while somebody waits for them, and while nobody does.
const ROWS_NOW: usize = 64;
const ROWS_AHEAD: usize = 40;

/// Keep in step with `fallen` in land.wgsl.
fn fallen(away: f64) -> f64 {
    (away - 12_000.0).max(0.0).powi(2) / 12_742_000.0
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::{BindingType as B, ShaderStages as S, TextureSampleType as T};
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let picture = |sample_type| B::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    let (soft, whole) = (T::Float { filterable: true }, T::Uint);
    let sampler = B::Sampler(wgpu::SamplerBindingType::Filtering);
    let uniform = B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    let mut entries = vec![entry(0, S::VERTEX_FRAGMENT, uniform)];
    entries.extend((1..4).map(|i| entry(i, S::VERTEX_FRAGMENT, sampler)));
    // Each stage may read sixteen textures, and light.wgsl has some of them.
    entries.extend((4..6).map(|i| entry(i, S::VERTEX, picture(whole))));
    entries.extend((6..10).map(|i| entry(i, S::VERTEX_FRAGMENT, picture(soft))));
    entries.push(entry(10, S::FRAGMENT, picture(soft)));
    entries.push(entry(11, S::VERTEX_FRAGMENT, picture(soft)));
    entries.push(entry(12, S::VERTEX, uniform));
    entries.push(entry(13, S::VERTEX_FRAGMENT, picture(soft)));
    entries.push(entry(14, S::VERTEX, uniform));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("land"), entries: &entries })
}

fn scenery_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::{BindingType as B, ShaderStages as S, TextureSampleType as T};
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let picture = B::Texture { sample_type: T::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
    let picture_arr = B::Texture { sample_type: T::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
    let sampler = B::Sampler(wgpu::SamplerBindingType::Filtering);
    let uniform = B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    // 6 fragment textures here + 8 in light/hills + 1 jet shadow = 15 (within the 16-texture stage limit).
    let entries = [
        entry(0, S::VERTEX_FRAGMENT, uniform),
        entry(1, S::VERTEX_FRAGMENT, sampler),
        entry(2, S::VERTEX_FRAGMENT, sampler),
        entry(3, S::VERTEX_FRAGMENT, sampler),
        entry(6, S::VERTEX_FRAGMENT, picture),
        entry(9, S::VERTEX_FRAGMENT, picture),
        entry(10, S::FRAGMENT, picture),
        entry(12, S::VERTEX, uniform),
        entry(15, S::FRAGMENT, picture_arr),
        entry(16, S::FRAGMENT, picture_arr),
        entry(17, S::FRAGMENT, picture_arr),
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("scenery"), entries: &entries })
}

/// How a thing goes into the picture.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    Solid,
    /// A solid ridge with a loose fringe blended into the ground below.
    Windrow,
    /// A thin sheet over what is there.
    Sheet,
    /// Light added to it.
    Glow,
}

// The wheel contact and road paint read the same survey. The negative
// and positive approaches are mirror images about the pump island.
fn forecourt_wgsl(map: &Map) -> String {
    use guns_world::access::{BAY, FUEL_STOPS, LANE_OFFSET, PATCHES, PUMP};
    use std::fmt::Write;
    let [left, right, low, high, slope] = PATCHES[2];
    debug_assert_eq!(PATCHES[0], [left, right, -high, -low, -slope]);
    let mut text = format!("const PUMP_X = {PUMP:.3}; const BAY_OFFSET = {LANE_OFFSET:.3}; const BAY_END = {:.3};", BAY[1]);
    writeln!(text, "const DRIVE_BOUNDS = vec4f({left}.,{right}.,{low}.,{high}.); const DRIVE_SLOPE = {slope}.;").unwrap();
    writeln!(text, "const HAS_STATIONS = {}; const SITE_COUNT = {}u; const STATIONS = array(", *map == guns_world::maps::ALASKA, FUEL_STOPS.len()).unwrap();
    for f in FUEL_STOPS {
        let [x,z] = f.point(0.,0.);
        let [u,v] = f.point(1.,0.);
        writeln!(text, "vec4f({x:.6},{z:.6},{:.9},{:.9}),", u-x, v-z).unwrap();
    }
    text.push_str(");\n");
    text
}

fn rc_pavement_wgsl(map: &Map) -> String {
    use guns_world::base::{rc_start, RC_GATES, GATE_HALF_WIDTH, GATE_DEPTH};
    let start = rc_start(map);
    let [x,z] = start.unwrap_or_default();
    let gates = RC_GATES.map(|[u,v]| format!("vec2f({u:.3},{v:.3})")).join(",");
    format!("const HAS_RC = {}; const RC_START = vec2f({x:.3},{z:.3}); const RC_GATES = array({gates});
             const RC_HALF_WIDTH = {GATE_HALF_WIDTH:.3}; const RC_DEPTH = {GATE_DEPTH:.3};", start.is_some())
        + "\n" + include_str!("../shaders/land/odyssey.wgsl")
}

/// Corners of what the ground's shader draws in a few places only, and leaves out where it is `PLAIN`: runs, bars that are
/// landed on, the docks, the trail on the bluff and the car park by the lifts. Keep in step with north.wgsl and ground.wgsl.
fn rare_places(map: &Map) -> Vec<[f64; 4]> {
    let round = |[x, z]: [f64; 2], [w, h]: [f64; 2]| [x - w, z - h, x + w, z + h];
    let between = |a: [f64; 2], b: [f64; 2], far: f64| [a[0].min(b[0]) - far, a[1].min(b[1]) - far, a[0].max(b[0]) + far, a[1].max(b[1]) + far];
    let mut places: Vec<_> = ski::cuts().map(|(a, b, half)| between(a, b, half)).collect();
    if *map != maps::PACIFIC {
        places.extend(guns_world::bars::BARS.iter().map(|b| between(b.from, b.point(b.length, 0.0), 60.0)));
        places.push(round([-39_628.0, -7_480.0], [700.0; 2]));
    }
    places.extend([round([-44_120.0, -19_540.0], [175.0, 181.0]), round([2_054.0, -39_143.0], [25.0, 31.0])]);
    places
}

fn north_wgsl() -> String {
    use std::fmt::Write;
    let mut source = ski::wgsl();
    // Use the very same bends as steering and recovery. No separate ribbon to intersect the terrain.
    source.push_str("fn trail_offset(place: vec2f) -> vec2f { var nearest = vec2f(6.);\n");
    for pair in guns_life::rough::LINE.windows(2) {
        let [x,z] = pair[0];
        let (u,v) = (pair[1][0]-x,pair[1][1]-z);
        writeln!(source, "  nearest = closer_leg(place-vec2f({x:.1},{z:.1}),vec2f({u:.1},{v:.1}),nearest);").unwrap();
    }
    source.push_str("  return nearest; }\n");
    source.push_str(include_str!("../shaders/land/north.wgsl"));
    source
}

fn pipelines(gpu: &Gpu, groups: [&wgpu::BindGroupLayout; 3], scenery_group: &wgpu::BindGroupLayout, map: &Map, thick: bool) -> Pipelines {
    let device = &gpu.device;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("land"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let scenery_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("scenery"),
        bind_group_layouts: &[Some(groups[0]), Some(scenery_group), Some(groups[2])],
        immediate_size: 0,
    });
    let common = include_str!("../shaders/land/land.wgsl");
    let parcels = include_str!("../shaders/land/parcels.wgsl");
    let pavement = include_str!("../shaders/land/pavement.wgsl");
    let foot = include_str!("../shaders/land/foot.wgsl");
    let jet_shadow = ground_shadow_wgsl(2);
    let shader = |label, parts: &[&str]| gpu.shader_in(thick, label, &[&[gpu.halves_wgsl(), FRAME_WGSL, LIGHT_WGSL, common], parts].concat());
    let pipeline_with = |pipe_layout: &wgpu::PipelineLayout, label, (module, entry): (&wgpu::ShaderModule, &str), constants: &[(&str, f64)], buffers: &[Option<wgpu::VertexBufferLayout<'_>>], goes: Goes, a2c: bool| {
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(pipe_layout),
            vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: compilation_options.clone(), buffers },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(matches!(goes, Goes::Solid | Goes::Windrow)),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: gpu.quality.samples,
                alpha_to_coverage_enabled: a2c && gpu.quality.samples > 1,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options,
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: match goes {
                        Goes::Solid => None,
                        Goes::Windrow | Goes::Sheet => Some(wgpu::BlendState::ALPHA_BLENDING),
                        Goes::Glow => Some(wgpu::BlendState { color: add, alpha: add }),
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let pipeline = |label, entry, constants: &[(&str, f64)], buffers: &[Option<wgpu::VertexBufferLayout<'_>>], goes| {
        pipeline_with(&layout, label, entry, constants, buffers, goes, false)
    };
    let rows = |size: usize, step_mode, attributes| Some(wgpu::VertexBufferLayout { array_stride: size as u64, step_mode, attributes });
    let (each_corner, each_one) = (wgpu::VertexStepMode::Vertex, wgpu::VertexStepMode::Instance);
    let two = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4];
    let placed = wgpu::vertex_attr_array![3 => Float32x4, 4 => Snorm16x2, 5 => Unorm8x4, 6 => Float32, 7 => Uint32];
    let winter = gpu.winter.as_deref().unwrap_or(include_str!("../shaders/land/winter.wgsl"));
    let pacific = ("PACIFIC", f64::from(*map == maps::PACIFIC));
    let ground = shader("ground", &[&jet_shadow, winter, parcels, pavement, &guns_world::bars::wgsl(),
        &north_wgsl(), include_str!("../shaders/land/ground.wgsl")]);
    let scenery = shader("scenery", &[&jet_shadow, include_str!("../shaders/land/scenery.wgsl")]);
    let grass = shader("grass", &[&jet_shadow, parcels, pavement, foot, include_str!("../shaders/land/grass.wgsl")]);
    let seracs = shader("seracs", &[&jet_shadow, foot, include_str!("../shaders/land/ice.wgsl")]);
    let lamps = shader("lamps", &[include_str!("../shaders/land/lamps.wgsl")]);
    let bays = forecourt_wgsl(map);
    let made = shader("roads", &[&jet_shadow, winter, &guns_world::gravel::wgsl(), &guns_world::water::wgsl(), &bays, &rc_pavement_wgsl(map), include_str!("../shaders/land/made.wgsl")]);
    let beds = shader("under the roads", &[include_str!("../shaders/land/road_bed.wgsl")]);
    let runways = shader("runways", &[&jet_shadow, &rc_pavement_wgsl(map), include_str!("../shaders/land/runway.wgsl")]);
    let buildings = shader("buildings", &[&jet_shadow, foot, include_str!("../shaders/land/buildings.wgsl")]);
    let point = wgpu::vertex_attr_array![0 => Sint16x4, 1 => Snorm8x2, 2 => Uint8x2];
    let origin = wgpu::vertex_attr_array![3 => Float32x4];
    let strip = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint8x4, 3 => Uint8x4, 4 => Float32x2];
    let block = wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Uint16x2, 2 => Uint8x2, 3 => Uint16];
    let roof = wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Uint16x2, 2 => Uint8x2, 3 => Uint16, 4 => Float32];
    let roof_snow = shader("snow on roofs", &[&jet_shadow, include_str!("../shaders/land/roof_snow.wgsl")]);
    let rich = ("RICH", f64::from(gpu.quality.detail > 0));
    let ground = |tier: f64, plain: f64| pipeline("ground", (&ground, "fs"), &[pacific, rich, ("TIER", tier), ("PLAIN", plain), ("NORTHERN", map.northern as u32 as f64)], &[rows(size_of::<Patch>(), each_one, &two)], Goes::Solid);
    let [near, middle, far] = [2.0, 1.0, 0.0].map(|tier| ground(tier, 0.0));
    // The valley has one kind of country, and no use for a second program.
    let [plain_near, plain_middle] = if map.northern || *map == maps::PACIFIC { [2.0, 1.0].map(|tier| ground(tier, 1.0)) } else { [near.clone(), middle.clone()] };
    let grounds = [plain_near, near, plain_middle, middle, far];
    Pipelines {
        ground: grounds,
        scenery: [0.0, 1.0].map(|cutout| [("fs", 0.0, false), ("fs_near", 0.0, true), ("fs_changing", 0.0, false), ("fs_changing", 1.0, false)].map(|(entry, coming, a2c)| {
            pipeline_with(
                &scenery_pipe_layout,
                "scenery",
                (&scenery, entry),
                &[pacific, ("CUTOUT", cutout), ("COMING", coming), ("CUT_LEAVES", f64::from(entry == "fs_near")), ("A2C", f64::from(a2c && gpu.quality.samples > 1)), rich],
                &[rows(size_of::<Corner>(), each_corner, &corner), rows(size_of::<Placed>(), each_one, &placed)],
                Goes::Solid,
                a2c,
            )
        })),
        seracs: pipeline("seracs", (&seracs, "fs"), &[], &[], Goes::Solid),
        contact: pipeline("scrub contact", (&grass, "contact"), &[pacific, ("CONTACT", 1.)], &[], Goes::Sheet),
        grass: pipeline("grass", (&grass, "fs"), &[pacific], &[], Goes::Solid),
        lamps: pipeline("lamps", (&lamps, "fs"), &[], &[rows(size_of::<Glow>(), each_one, &two)], Goes::Glow),
        made: pipeline("roads", (&made, "fs"), &[pacific, rich, ("DETAILED_GRAVEL", f64::from(gpu.quality.detail > 0))], &[rows(size_of::<Point>(), each_corner, &point), rows(16, each_one, &origin)], Goes::Sheet),
        beds: pipeline("under the roads", (&beds, "fs"), &[], &[rows(size_of::<Point>(), each_corner, &point), rows(16, each_one, &origin)], Goes::Solid),
        banks: pipeline("snow beside the roads", (&made, "fs_bank"), &[pacific, rich, ("BANK_SAMPLES", f64::from(gpu.quality.samples))], &[rows(size_of::<Point>(), each_corner, &point), rows(16, each_one, &origin)], Goes::Windrow),
        runways: pipeline("runways", (&runways, "fs"), &[], &[rows(size_of::<Strip>(), each_one, &strip)], Goes::Sheet),
        buildings: [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0)].map(|(far, shop)| pipeline("buildings", (&buildings, "fs"), &[("FAR", far), ("SHOP", shop), rich, pacific], &[rows(size_of::<Block>(), each_one, &block)], Goes::Solid)),
        roof_snow: pipeline("snow on roofs", (&roof_snow, "fs"), &[], &[rows(size_of::<roofs::Blanket>(), each_one, &roof)], Goes::Solid),
    }
}

fn filled<T: bytemuck::Pod>(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, rows: &[T]) -> wgpu::Buffer {
    let bytes: &[u8] = bytemuck::cast_slice(rows);
    let size = (bytes.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
}

fn picture_array(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, side: usize, sizes: usize, layers: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: layers },
        mip_level_count: sizes as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    })
}

fn write_layer(gpu: &Gpu, texture: &wgpu::Texture, level: u32, side: usize, layer: u32, bytes: &[u8]) {
    let texel = texture.format().block_copy_size(None).expect("a plain format") as usize;
    let origin = wgpu::Origin3d { x: 0, y: 0, z: layer };
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin, aspect: wgpu::TextureAspect::All },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((side * texel) as u32), rows_per_image: Some(side as u32) },
        wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
    );
    gpu.queue.submit([]);
}

fn picture(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, side: usize, sizes: usize) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        mip_level_count: sizes as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn write(gpu: &Gpu, texture: &wgpu::Texture, level: u32, side: usize, first_row: usize, bytes: &[u8]) {
    let texel = texture.format().block_copy_size(None).expect("a plain format") as usize;
    let origin = wgpu::Origin3d { x: 0, y: first_row as u32, z: 0 };
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin, aspect: wgpu::TextureAspect::All },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((side * texel) as u32), rows_per_image: None },
        wgpu::Extent3d { width: side as u32, height: (bytes.len() / (side * texel)) as u32, depth_or_array_layers: 1 },
    );
    // Hand each picture over before making the next, so that no more than one waits in memory.
    gpu.queue.submit([]);
}

#[test]
fn contact_quads_visit_each_close_root_once() {
    let mut counts = [0; 7];
    for i in 0..CONTACT {
        let quad = i / 6;
        let vertex = if quad == 0 { 0 } else { 45 + (quad-1)*15 };
        let group = vertex / 45;
        let tuft = vertex % 45 / 15;
        counts[(group + 2*tuft) as usize] += 1;
    }
    assert_eq!(counts, [6; 7]);
}

#[test]
fn curved_grass_fits_the_seven_triangle_field_budget() {
    // Decode the indexed draw as the shader does. Every old corner still
    // belongs to the same group, seed and bend point.
    let indices = blade_indices();
    assert_eq!(size_of_val(&indices) % 4, 0);
    for (i, index) in indices.into_iter().take(BLADES as usize).enumerate() {
        let v = usize::from(index) - FIELD as usize;
        assert_eq!((v/45, v/5, v%5), (i/81, i/9, [0,1,2,2,1,3,2,3,4][i%9]));
    }
    let mut roots = [0; 7];
    for blade in indices[..BLADES as usize].as_chunks::<9>().0 {
        let root = |index: u16| {
            let v = usize::from(index) - FIELD as usize;
            if v < 45 { 0 } else { v / 45 + 2 * (v % 45 / 15) }
        };
        assert!(blade.iter().all(|&v| root(v) == root(blade[0])));
        roots[root(blade[0])] += 1;
    }
    assert_eq!(roots, [9, 3, 3, 3, 3, 3, 3]);
    // A stone reuses the first five sprays. The two vertices of each
    // vertical edge must coincide with the next face, including the wrap.
    let rim = |v: u16| {
        let corner = v - FIELD as u16;
        let point = corner % 5;
        ((corner/5 + point%2)%5,point/2)
    };
    let faces = &indices[..5*9];
    for i in 0..5 {
        let face = &faces[i*9..][..9];
        let next = &faces[(i+1)%5*9..][..9];
        assert_eq!(rim(face[1]),rim(next[0]));
        assert_eq!(rim(face[5]),rim(next[2]));
        assert_eq!(rim(face[8]).1,2);
    }
    for (side, cell) in [TV.grass[1], MAC.grass[1]] {
        let inner = blade_side(side);
        assert_eq!(inner % 2, 0);
        assert!(FIELD * side * side + BLADES * inner * inner <= 21 * side * side);
        // Leave at least a cell for the outermost stem to disappear
        // before the inner square advances to the next world cell.
        let radius = (inner as f32 * 0.5 - 1.) * cell;
        assert!((14.0..22.0).contains(&radius));
    }
}

#[cfg(all(test,any(target_vendor="apple",target_os="linux")))]
#[test]
fn pass_shaders_validate_in_both_precisions() {
    use wgpu::naga::{front::wgsl,valid::{Capabilities,ValidationFlags,Validator}};
    let shadow = ground_shadow_wgsl(2);
    let bars = guns_world::bars::wgsl();
    for (scalar,capabilities) in [("f32",Capabilities::empty()),("f16",Capabilities::SHADER_FLOAT16)] {
        let enable = if scalar == "f16" { "enable f16;" } else { "" };
        let aliases = format!("{enable}\nalias half = {scalar}; alias half2 = vec2<{scalar}>; alias half3 = vec3<{scalar}>; alias half4 = vec4<{scalar}>;\n");
        // Contact shadows and tyre tracks multiply the road in their own pass.
        let shade=["diagnostic(off, derivative_uniformity);\n",&aliases,FRAME_WGSL,LIGHT_WGSL,
            crate::life::STREET_WGSL,include_str!("../shaders/life/shade.wgsl"),"\nconst THICK = true;\n"].concat();
        let module=wgsl::parse_str(&shade).unwrap_or_else(|e|panic!("{}",e.emit_to_string(&shade)));
        Validator::new(ValidationFlags::all(),capabilities).validate(&module)
            .unwrap_or_else(|e|panic!("{}",e.emit_to_string(&shade)));
        for fire_shader in [
            include_str!("../shaders/fire/house.wgsl"),
            include_str!("../shaders/fire/flame.wgsl"),
            include_str!("../shaders/fire/smoke.wgsl"),
            include_str!("../shaders/fire/sparks.wgsl"),
            include_str!("../shaders/fire/water.wgsl"),
            include_str!("../shaders/fire/ice.wgsl"),
        ] {
            let src = ["diagnostic(off, derivative_uniformity);\n", &aliases, FRAME_WGSL, LIGHT_WGSL, fire_shader, "\nconst THICK = true;\n"].concat();
            let module = wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
            Validator::new(ValidationFlags::all(), capabilities).validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        }
        let common = ["diagnostic(off, derivative_uniformity);\n",&aliases,FRAME_WGSL,LIGHT_WGSL,
            include_str!("../shaders/land/land.wgsl"),&shadow].concat();
        let roads = [include_str!("../shaders/land/parcels.wgsl"),
            include_str!("../shaders/land/pavement.wgsl")].concat();
        let body = ["diagnostic(off, derivative_uniformity);\n",&aliases,FRAME_WGSL,LIGHT_WGSL,
            &guns_world::gravel::wgsl(),include_str!("../shaders/life/pose.wgsl"),
            crate::life::STREET_WGSL,include_str!("../shaders/life/body.wgsl"),"\nconst THICK = true;\n"].concat();
        let traffic = ["diagnostic(off, derivative_uniformity);\n",&aliases,FRAME_WGSL,LIGHT_WGSL,
            include_str!("../shaders/near_air.wgsl"),include_str!("../shaders/shine.wgsl"),
            &crate::models::material_constants(),include_str!("../shaders/car_grime.wgsl"),
            include_str!("../shaders/traffic.wgsl"),"\nconst THICK = true;\n"].concat();
        let land = |parts: &[&str]| format!("{common}{}\nconst THICK = true;\n",parts.concat());
        for (source, detailed, pacific) in [
            (land(&[include_str!("../shaders/land/winter.wgsl"),&guns_world::gravel::wgsl(),
                &guns_world::water::wgsl(),&forecourt_wgsl(&guns_world::maps::PACIFIC),
                &rc_pavement_wgsl(&guns_world::maps::PACIFIC),include_str!("../shaders/land/made.wgsl")]), true, true),
            (land(&[&rc_pavement_wgsl(&guns_world::maps::ALASKA),include_str!("../shaders/land/runway.wgsl")]), false, false),
            (land(&[&rc_pavement_wgsl(&guns_world::maps::CANYON),include_str!("../shaders/land/runway.wgsl")]), false, false),
            (land(&[include_str!("../shaders/land/foot.wgsl"), include_str!("../shaders/land/buildings.wgsl")]), true, false),
            (land(&[include_str!("../shaders/land/roof_snow.wgsl")]), false, false),
            (land(&[include_str!("../shaders/land/road_bed.wgsl")]), false, false),
            (land(&[include_str!("../shaders/land/scenery.wgsl")]), true, false),
            (body, true, false),
            (traffic, true, false),
            (land(&[&roads,include_str!("../shaders/land/foot.wgsl"),include_str!("../shaders/land/grass.wgsl")]), false, false),
            (land(&[include_str!("../shaders/land/winter.wgsl"),&roads,&bars,&north_wgsl(),include_str!("../shaders/land/ground.wgsl")]), true, false),
        ] {
            let module = wgsl::parse_str(&source).unwrap_or_else(|e|panic!("{}",e.emit_to_string(&source)));
            let info = Validator::new(ValidationFlags::all(),capabilities).validate(&module)
                .unwrap_or_else(|e|panic!("{}",e.emit_to_string(&source)));
            if detailed {
                assert!(module.overrides.iter().any(|(_, o)| o.name.as_deref() == Some("RICH")));
                let has_shop = module.overrides.iter().any(|(_, o)| o.name.as_deref() == Some("SHOP"));
                let shops: &[f64] = if has_shop { &[0., 1.] } else { &[0.] };
                for rich in [0., 1.] {
                    for &shop in shops {
                        let mut constants = wgpu::naga::back::PipelineConstants::default();
                        constants.insert("RICH".to_owned(), rich);
                        if has_shop {
                            constants.insert("SHOP".to_owned(), shop);
                        }
                        if pacific {
                            constants.insert("PACIFIC".to_owned(), 1.);
                        }
                        let (specialized, _) = wgpu::naga::back::pipeline_constants::process_overrides(
                            &module, &info, None, &constants).unwrap();
                        Validator::new(ValidationFlags::all(),capabilities).validate(&specialized)
                            .unwrap_or_else(|e|panic!("RICH={rich} SHOP={shop}: {}",e.emit_to_string(&source)));
                    }
                }
            }
        }
    }
}

#[test]
fn local_ground_paint_validates() {
    use wgpu::naga::{front::wgsl,valid::{Capabilities,ValidationFlags,Validator}};
    let source=include_str!("../shaders/land/paint.wgsl");
    let module=wgsl::parse_str(source).unwrap_or_else(|e|panic!("{}",e.emit_to_string(source)));
    Validator::new(ValidationFlags::all(),Capabilities::empty()).validate(&module)
        .unwrap_or_else(|e|panic!("{}",e.emit_to_string(source)));
}

/// A patch drawn without the rare things holds none of them, and the streets lie in such patches.
#[test]
fn plain_country_holds_none_of_what_its_shader_leaves_out() {
    use guns_world::{NEAR_HALF, Pack, maps::ALASKA};
    let world = std::fs::read(format!("{}/../../assets/world/{}", env!("CARGO_MANIFEST_DIR"), ALASKA.world)).unwrap();
    let pack = Pack::open(&world).unwrap();
    let ground = Ground::read(&pack).unwrap();
    let [mut cover, mut kinds] = bake::cover_land(&pack).unwrap();
    let soil = Soil { green: Vec::new(), wet: Vec::new(), cover: cover.swap_remove(1).1, kinds: kinds.swap_remove(0).1 };
    let squares = Squares::new(&ground, &soil, &rare_places(&ALASKA), 128.0);
    let node = |v: f64| ((v + NEAR_HALF) / guns_world::NEAR_SPACING) as usize;
    let plain = |[x, z]: [f64; 2]| squares.is_plain(0, [node(x), node(z)]);
    for street in [[-36_085.0, -22_295.0], [-38_521.0, -10_316.0], [-39_449.0, -9_972.0]] {
        assert!(plain(street), "{street:?} is drawn with everything");
    }
    for p in guns_life::rough::LINE { assert!(!plain(*p), "the trail at {p:?}"); }
    for (a, b, _) in ski::cuts() { assert!(!plain(a) && !plain(b), "a run from {a:?}"); }
    for b in guns_world::bars::BARS { assert!(!plain(b.from) && !plain(b.point(b.length, 0.0)), "{}", b.name); }
    let (mut of, mut all) = (0, 0);
    for k in 0..40_000 {
        // Evenly all over the near square.
        let at = [(k as f64 * 0.754_877_666).fract(), (k as f64 * 0.569_840_291).fract()].map(|v| (v * 2.0 - 1.0) * (NEAR_HALF - 1.0));
        all += 1;
        for level in 0..5 {
            if !squares.is_plain(level, at.map(|v| node(v) >> level)) { continue; }
            of += usize::from(level == 0);
            let high = ground.height(at[0], at[1]);
            let [_, _, water, _] = soil.cover_at(at[0], at[1]);
            assert!(high <= 610.0 && (high >= 12.0 || water < 0.12), "{at:?} is {high} m up, water {water}");
            assert_eq!(soil.kinds_at(at[0], at[1])[0], 0.0, "ice at {at:?}");
        }
    }
    assert!(of * 8 > all, "only {of} of {all} places are plain");
}
