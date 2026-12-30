//! The landscape: land, water, woods, fields, the village and the home airfield.
//!
//! Everything is worked out from two files when a sortie loads. After that each frame picks which
//! squares of land and which plants are in view, and draws them nearest first.

pub mod arrive;
mod base;
mod city;
mod bake;
mod company;
mod clear;
mod crowd;
mod fields;
mod grid;
mod hill_shadow;
mod kit;
mod laid;
mod made;
mod paint;
mod patches;
mod places;
mod plants;
mod towns;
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
use hill_shadow::{Casting, HillShade};
use kit::{Corner, Kit};
use made::{Made, Point, Strip};
use paint::{Ink, Paint};
use patches::{Patch, Squares, Tier, View};
use places::Places;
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

/// Keep in step with `Land` in land.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LandUniforms {
    season: [f32; 4],
    paint: [f32; 4],
    runway: [f32; 4],
    grass: [f32; 4],
    grass_cell: [f32; 4],
    trees: [f32; 4],
    rotor: [f32; 4],
    look: [f32; 4],
    wash: [[f32; 4]; WASH],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Glow {
    at: [f32; 4],
    light: [f32; 4],
}

/// Distances that depend on what the machine can afford, metres.
struct Budget {
    /// Trees are drawn up to here; beyond, the land's own canopy stands for them.
    sight: f32,
    /// Full models, then simple ones, then crowns of a few triangles.
    full: f32,
    simple: f32,
    /// Passed to `Squares`: the land's triangles halve in size each time this doubles.
    fineness: f64,
    /// Side of the square of grass, cells, and metres to a cell.
    grass: (u32, f32),
    /// Cells to a side of each of the five squares of broken ice: see ice.wgsl.
    seracs: u32,
    /// How far off big roads and railways are drawn, then streets and car parks, then buildings; and the least
    /// share of its distance that a building must measure to be drawn.
    big_roads: f32,
    lanes: f32,
    buildings: f32,
    least: f32,
}

const TV: Budget = Budget { sight: 1_800.0, full: 80.0, simple: 300.0, fineness: 88.0, grass: (110, 2.1), seracs: 72, big_roads: 30_000.0, lanes: 9_000.0, buildings: 9_000.0, least: 0.0022 };
const MAC: Budget = Budget { sight: 2_600.0, full: 170.0, simple: 550.0, fineness: 128.0, grass: (180, 1.7), seracs: 104, big_roads: 60_000.0, lanes: 15_000.0, buildings: 18_000.0, least: 0.0016 };

impl Budget {
    /// A long lens brings far trees close, and shows few of them at once.
    fn through(&self, camera: &Camera) -> Budget {
        let closer = (0.55 / (camera.fov_y * 0.5).tan()).max(1.0) as f32;
        let sight = self.sight;
        Budget { full: (self.full * closer).min(sight * 0.7), simple: (self.simple * closer).min(sight), ..*self }
    }
}

fn budget(gpu: &Gpu) -> &'static Budget {
    if gpu.quality.detail > 0 { &MAC } else { &TV }
}

/// Grass is drawn below this height above the ground.
const GRASS_CEILING: f64 = 200.0;
/// And ice below this.
const SERAC_CEILING: f64 = 700.0;
const PATCH_ROOM: usize = 512;

struct Pipelines {
    ground: [wgpu::RenderPipeline; 3],
    /// Whole, going and coming: see `crowd::Fade`.
    scenery: [wgpu::RenderPipeline; 4],
    grass: wgpu::RenderPipeline,
    seracs: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
    made: wgpu::RenderPipeline,
    runways: wgpu::RenderPipeline,
    /// Near and far: see towns.rs.
    buildings: [wgpu::RenderPipeline; 2],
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
    pub(crate) wash: Vec<(V3, f32, f32)>,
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
    pipelines: InAir<Pipelines>,
    uniforms: wgpu::Buffer,
    /// Clamped and slanting, repeating and slanting, clamped and plain.
    samplers: [wgpu::Sampler; 3],
    patch_indices: wgpu::Buffer,
    patches: wgpu::Buffer,
    placed: wgpu::Buffer,
    origins: wgpu::Buffer,
    /// Where the middle of each square of the map lies from the eye: see grid.rs.
    squares: wgpu::Buffer,
    loaded: Option<Loaded>,
    /// Land that is all here and not yet shown, with the shadows of its hills.
    waiting: Option<(Loaded, HillShade)>,
    frame: Drawn,
}

/// What this frame draws, worked out by `prepare`.
#[derive(Default)]
struct Drawn {
    /// Patches in each tier, as they lie in the buffer.
    tiers: [core::ops::Range<u32>; 3],
    grass: u32,
    /// Cells of broken ice.
    seracs: u32,
    lamps: u32,
}

struct Loaded {
    ground: Arc<Ground>,
    squares: Squares,
    soil: Arc<Soil>,
    outlook: Vec<[f32; 2]>,
    far_water: Vec<f32>,
    kit: Kit,
    places: Places,
    plants: Plants,
    paint: Paint,
    /// Shadows for another sun being worked out, and whether they are ready.
    casting: Option<(Casting, bool)>,
    /// The sun the hills' shadows were worked out for.
    sun: Option<V3>,
    group: wgpu::BindGroup,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    lamps: wgpu::Buffer,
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
        let slanting = if gpu.quality.detail > 0 { 4 } else { 2 };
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
            wash: Vec::with_capacity(WASH),
            hills: Hills::new(gpu),
            next_sun: None,
            at_once: true,
            map: &maps::CANYON,
            pipelines: InAir::open(|thick| pipelines(gpu, [frame_layout, &layout, jet_shadows], &maps::CANYON, thick)),
            outer_layouts: [frame_layout.clone(), jet_shadows.clone()],
            layout,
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
            patch_indices: filled(gpu, "patch indices", wgpu::BufferUsages::INDEX, &patches::indices()),
            patches: buffer("patches", PATCH_ROOM * size_of::<Patch>()),
            placed: buffer("trees and buildings", ROOM * size_of::<Placed>()),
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

    /// Make ready to draw this map. It takes a moment, so do it before the first picture where that can be;
    /// [`Land::settle`] does it otherwise.
    pub fn expect(&mut self, gpu: &Gpu, map: &'static Map) {
        if self.map != map {
            let [frame, jets] = &self.outer_layouts;
            self.pipelines = InAir::open(|thick| pipelines(gpu, [frame, &self.layout, jets], map, thick));
            self.map = map;
            self.season.snow_line = map.snow_line as f32;
        }
    }

    /// See [`InAir`].
    pub(crate) fn suit(&mut self, gpu: &Gpu, thick: bool) {
        let ([frame, jets], layout, map) = (&self.outer_layouts, &self.layout, self.map);
        self.pipelines.suit(thick, |thick| pipelines(gpu, [frame, layout, jets], map, thick));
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
        self.expect(gpu, arrival.map());
        self.wait(gpu, arrival, scenery, built)?;
        self.change(gpu);
        Ok(())
    }

    /// The same without showing it yet: grow its trees with [`Land::grow`], and then [`Land::change`] costs no more
    /// than any other picture.
    pub fn wait(&mut self, gpu: &Gpu, arrival: Arrival, scenery: &[u8], built: Option<[&[u8]; 2]>) -> Result<(), LandError> {
        self.waiting = Some(Loaded::new(gpu, arrival, scenery, built, self)?);
        Ok(())
    }

    /// Grow one square of trees round this place on the land that waits. False when there are enough.
    pub fn grow(&mut self, gpu: &Gpu, eye: V3, sun: V3) -> bool {
        let Some((l, _)) = &mut self.waiting else { return false };
        let sight = budget(gpu).sight as f64;
        if eye.y - l.ground.ceiling(eye.x, eye.z, sight) >= sight {
            return false;
        }
        let built = l.built.as_ref().map(|b| b.what.clone());
        let bed = Bed { soil: &l.soil, ground: &l.ground, places: &l.places, built: built.as_deref() };
        l.plants.grow_one(eye, sun, [self.season.autumn, self.season.winter], sight.max(paint::HALF + 300.0), &bed)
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
    pub fn built_triangles(&self) -> (u32, u32) {
        self.loaded.as_ref().and_then(|l| l.built.as_ref()).map_or((0, 0), |b| (b.made.triangles(), b.buildings.triangles()))
    }

    /// Put these on the ground in place of the last visitors, and clear the trees from around them. Costs
    /// a moment, so do it with a cut.
    pub fn receive(&mut self, visitors: &[Visitor]) -> Result<(), LandError> {
        let Some(l) = self.loaded.as_mut().filter(|l| l.places.visitors() != visitors) else { return Ok(()) };
        l.places.receive(&l.kit, &l.ground, visitors)?;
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
        self.loaded.as_ref().map(|l| Arc::new(Countryside { ground: l.ground.clone(), soil: l.soil.clone() }))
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
        l.shade_hills(gpu, &self.hills, light.sun, self.next_sun, self.at_once);

        let built = l.built.as_ref().map(|b| b.what.clone());
        // Trees are drawn only from within their range, so high up there are none to tend.
        let above_ground = eye.y - l.ground.height(eye.x, eye.z);
        let sight = budget.sight as f64;
        if eye.y - l.ground.ceiling(eye.x, eye.z, sight) < sight {
            let bed = Bed { soil: &l.soil, ground: &l.ground, places: &l.places, built: built.as_deref() };
            l.plants.tend(self.about.map_or(eye, |a| V3 { y: eye.y, ..a }), self.next, light.sun, [self.season.autumn, self.season.winter], sight.max(paint::HALF + 300.0), &bed);
        }
        let ink = Ink { kit: &l.kit, ground: &l.ground, places: &l.places, plants: &l.plants, built: built.as_deref(), sun: light.sun };
        let middle = l.paint.follow(gpu, encoder, self.about.unwrap_or(eye), &ink);

        let patches = l.squares.in_view(camera, aspect);
        let count = |t: Tier| patches.iter().filter(|p| p.0 == t).count() as u32;
        let (near, both) = (count(Tier::Near), count(Tier::Near) + count(Tier::Middle));
        let last = (patches.len() as u32).min(PATCH_ROOM as u32);
        self.frame.tiers = [0..near.min(last), near.min(last)..both.min(last), both.min(last)..last];
        let rows: Vec<Patch> = patches.into_iter().take(PATCH_ROOM).map(|p| p.1).collect();
        gpu.queue.write_buffer(&self.patches, 0, bytemuck::cast_slice(&rows));

        let view = View::new(camera, aspect);
        l.crowd.gather(gpu, &self.placed, &view, budget, &l.kit, &l.plants, &l.places, self.wash.len() > 1);
        gpu.queue.write_buffer(&self.origins, 0, bytemuck::cast_slice(&l.crowd.origins));

        if let Some(b) = &mut l.built {
            let rows: Vec<[f32; 4]> = b.middles.iter().map(|m| (*m - eye).to_f32()).map(|[x, y, z]| [x, y, z, 0.0]).collect();
            gpu.queue.write_buffer(&self.squares, 0, bytemuck::cast_slice(&rows));
            b.made.choose(&view, budget, &b.middles, above_ground);
            b.buildings.choose(&view, budget, &b.middles);
            gpu.queue.write_buffer(&b.strips, 0, bytemuck::cast_slice(&b.made.strips(eye)));
        }

        let glows: Vec<Glow> = if self.season.lamps > 0.0 { l.places.lamps.iter().map(|lamp| lamp.seen_from(eye, self.season.lamps)).collect() } else { Vec::new() };
        // The lamp itself, and the snow it lights round it.
        let torch = self.torch.iter().flat_map(|&(at, color)| [(0.35, 9.0), (2.4, 0.16)].map(|(radius, gain)| places::Lamp { at, radius, color }.seen_from(eye, gain)));
        let glows: Vec<Glow> = glows.into_iter().chain(torch).collect();
        gpu.queue.write_buffer(&l.lamps, 0, bytemuck::cast_slice(&glows));
        self.frame.lamps = glows.len() as u32;

        let (side, cell) = budget.grass;
        // The square of grass lies ahead of the eye and starts a little behind it.
        let half = side as f64 * cell as f64 * 0.5;
        let ahead = camera.att.forward().flat().unit_or(V3::ZERO) * (half * 0.85);
        let first = |v: f64| ((v - half) / cell as f64).floor();
        let (east, north) = (first(eye.x + ahead.x), first(eye.z + ahead.z));
        self.frame.grass = if above_ground < GRASS_CEILING { side * side } else { 0 };

        // Where broken ice may stand about the eye.
        let icy = |east: f64, north: f64| l.soil.kinds_at(eye.x + east, eye.z + north)[0] > 0.3;
        let near_ice = above_ground < SERAC_CEILING && [(0.0, 0.0), (500.0, 0.0), (-500.0, 0.0), (0.0, 500.0), (0.0, -500.0), (1_200.0, 0.0), (-1_200.0, 0.0), (0.0, 1_200.0), (0.0, -1_200.0)].into_iter().any(|(e, n)| icy(e, n));
        self.frame.seracs = if near_ice { 5 * budget.seracs * budget.seracs } else { 0 };
        let home = l.ground.map().home();
        let (sin, cos) = home.heading().sin_cos();
        let s = &self.season;
        let uniforms = LandUniforms {
            season: [s.snow_line, s.autumn, s.mist, s.mist_depth],
            paint: [(middle.x - eye.x) as f32, (middle.z - eye.z) as f32, (0.5 / paint::HALF) as f32, 0.0],
            runway: [(home.threshold.x - eye.x) as f32, (home.threshold.z - eye.z) as f32, sin as f32, cos as f32],
            grass: [(east * cell as f64 - eye.x) as f32, (north * cell as f64 - eye.z) as f32, cell, side as f32],
            grass_cell: [east as f32, north as f32, 0.0, above_ground as f32],
            trees: [1.0 / budget.sight, budget.full, budget.simple, self.wash.len() as f32],
            rotor: [(self.blown.at.x - eye.x) as f32, (self.blown.at.z - eye.z) as f32, (self.blown.speed / 12.0).clamp(0.0, 1.0), self.noise.clamp(0.0, 1.0)],
            look: [l.ground.map().height_step as f32, l.ground.map().northern as u32 as f32, budget.seracs as f32, self.season.winter],
            wash: core::array::from_fn(|k| self.wash.get(k).map_or([0.0; 4], |(at, age, strength)| [(at.x - eye.x) as f32, (at.z - eye.z) as f32, *age, *strength])),
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    /// Everything that hides what is behind it, nearest first. `jet_shadows` is what falls on it.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, jet_shadows: &wgpu::BindGroup) {
        let Some(l) = &self.loaded else { return };
        pass.set_bind_group(1, &l.group, &[]);
        pass.set_bind_group(2, jet_shadows, &[]);
        if !l.crowd.draws.is_empty() {
            pass.set_vertex_buffer(0, l.corners.slice(..));
            pass.set_vertex_buffer(1, self.placed.slice(..));
            pass.set_index_buffer(l.indices.slice(..), wgpu::IndexFormat::Uint32);
            let mut set = None;
            for batch in &l.crowd.draws {
                if set != Some(batch.fade) {
                    set = Some(batch.fade);
                    pass.set_pipeline(&self.pipelines.scenery[batch.fade as usize]);
                }
                pass.draw_indexed(batch.indices.clone(), 0, batch.rows.clone());
            }
        }
        if let Some(b) = &l.built {
            b.buildings.draw(pass, &self.pipelines.buildings);
        }
        pass.set_vertex_buffer(0, self.patches.slice(..));
        pass.set_index_buffer(self.patch_indices.slice(..), wgpu::IndexFormat::Uint16);
        let count = (self.patch_indices.size() / 2) as u32;
        for (pipeline, patches) in self.pipelines.ground.iter().zip(&self.frame.tiers) {
            if !patches.is_empty() {
                pass.set_pipeline(pipeline);
                pass.draw_indexed(0..count, 0, patches.clone());
            }
        }
        if self.frame.grass > 0 {
            pass.set_pipeline(&self.pipelines.grass);
            pass.draw(0..21, 0..self.frame.grass);
        }
        if self.frame.seracs > 0 {
            pass.set_pipeline(&self.pipelines.seracs);
            pass.draw(0..6, 0..self.frame.seracs);
        }
        // Over the finished ground, and hidden by all that stands on it.
        if let Some(b) = &l.built {
            pass.set_pipeline(&self.pipelines.made);
            b.made.draw(pass, &self.squares);
            if b.made.runways() > 0 {
                pass.set_pipeline(&self.pipelines.runways);
                pass.set_vertex_buffer(0, b.strips.slice(..));
                pass.draw(0..48, 0..b.made.runways());
            }
        }
    }

    /// Lights, once everything they shine over is there.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>, jet_shadows: &wgpu::BindGroup) {
        let Some(l) = self.loaded.as_ref().filter(|_| self.frame.lamps > 0) else { return };
        pass.set_bind_group(1, &l.group, &[]);
        pass.set_bind_group(2, jet_shadows, &[]);
        pass.set_pipeline(&self.pipelines.lamps);
        pass.set_vertex_buffer(0, l.lamps.slice(..));
        pass.draw(0..3, 0..self.frame.lamps);
    }
}

/// The land as those who live on it know it.
pub struct Countryside {
    ground: Arc<Ground>,
    soil: Arc<Soil>,
}

impl guns_life::Country for Countryside {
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
    fn new(gpu: &Gpu, arrival: Arrival, scenery: &[u8], built: Option<[&[u8]; 2]>, land: &Land) -> Result<(Loaded, HillShade), LandError> {
        let Arrived { pictures, ground, soil, outlook, far_water, shade, laid } = arrival.arrived();
        let built = built.map(|files| Standing::new(gpu, files, laid, &ground)).transpose()?;
        let kit = Kit::read(scenery, gpu.quality.detail > 0)?;
        let places = Places::new(&kit, &ground, Some(&soil), built.as_ref().map(|b| &*b.what))?;
        let plants = Plants::new(&kit, land.season.snow_line as f64)?;
        let paint = Paint::new(gpu, &land.samplers[2]);
        let mut views: Vec<wgpu::TextureView> = pictures.iter().map(|t| t.create_view(&Default::default())).collect();
        // The kinds of ground come last in both lists.
        let kinds = views.pop().expect("there are several");
        views.push(paint.view.clone());
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: land.uniforms.as_entire_binding() }];
        entries.extend((1..).zip(&land.samplers).map(|(binding, s)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) }));
        entries.extend((4..).zip(&views).map(|(binding, v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }));
        entries.push(wgpu::BindGroupEntry { binding: 12, resource: land.origins.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 14, resource: land.squares.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&kinds) });
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("land"), layout: &land.layout, entries: &entries });

        let most_lamps = (places.lamps.len() + 2) * size_of::<Glow>();
        let loaded = Loaded {
            squares: Squares::new(&ground, budget(gpu).fineness),
            corners: filled::<Corner>(gpu, "scenery corners", wgpu::BufferUsages::VERTEX, &kit.corners),
            indices: filled(gpu, "scenery indices", wgpu::BufferUsages::INDEX, &kit.indices),
            lamps: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lamps"),
                size: most_lamps as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            outlook,
            far_water,
            sun: Some(shade.sun),
            casting: None,
            crowd: Crowd::default(),
            built,
            ground,
            soil: Arc::new(soil),
            kit,
            places,
            plants,
            paint,
            group,
        };
        Ok((loaded, shade))
    }

    /// Have the hills' shadows right for this sun, or on the way to it, and with nothing better to do get ready
    /// for the next.
    fn shade_hills(&mut self, gpu: &Gpu, hills: &Hills, sun: V3, next: Option<V3>, at_once: bool) {
        let wanted = if self.sun == Some(sun) { next.filter(|n| *n != sun) } else { Some(sun) };
        let Some(wanted) = wanted else { return };
        let now = wanted == sun;
        let casting = match &mut self.casting {
            Some((c, _)) if c.sun == wanted => self.casting.as_mut(),
            casting => Some(casting.insert((Casting::new(self.ground.map().height_step, wanted), false))),
        };
        let Some((casting, ready)) = casting else { return };
        if !*ready {
            let rows = if at_once { usize::MAX } else if now { ROWS_NOW } else { ROWS_AHEAD };
            *ready = casting.go([&self.ground.near, &self.ground.far], &self.outlook, rows);
        }
        if now && *ready && let Some((casting, _)) = self.casting.take() {
            self.sun = Some(sun);
            self.paint.forget();
            hills.show(gpu, &casting.done(&self.far_water));
        }
    }
}

/// Rows of the hills' shadows worked out with each picture while somebody waits for them, and while nobody does.
const ROWS_NOW: usize = 260;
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

/// How a thing goes into the picture.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    Solid,
    /// A thin sheet over what is there.
    Sheet,
    /// Light added to it.
    Glow,
}

fn pipelines(gpu: &Gpu, groups: [&wgpu::BindGroupLayout; 3], map: &Map, thick: bool) -> Pipelines {
    let device = &gpu.device;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("land"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let common = include_str!("../shaders/land/land.wgsl");
    let parcels = include_str!("../shaders/land/parcels.wgsl");
    let pavement = include_str!("../shaders/land/pavement.wgsl");
    let foot = include_str!("../shaders/land/foot.wgsl");
    let jet_shadow = ground_shadow_wgsl(2);
    let shader = |label, parts: &[&str]| gpu.shader_in(thick, label, &[&[gpu.halves_wgsl(), FRAME_WGSL, LIGHT_WGSL, common], parts].concat());
    let pipeline = |label, (module, entry): (&wgpu::ShaderModule, &str), constants: &[(&str, f64)], buffers: &[Option<wgpu::VertexBufferLayout<'_>>], goes: Goes| {
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: compilation_options.clone(), buffers },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(goes == Goes::Solid),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options,
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: match goes {
                        Goes::Solid => None,
                        Goes::Sheet => Some(wgpu::BlendState::ALPHA_BLENDING),
                        Goes::Glow => Some(wgpu::BlendState { color: add, alpha: add }),
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let rows = |size: usize, step_mode, attributes| Some(wgpu::VertexBufferLayout { array_stride: size as u64, step_mode, attributes });
    let (each_corner, each_one) = (wgpu::VertexStepMode::Vertex, wgpu::VertexStepMode::Instance);
    let two = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
    let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4];
    let placed = wgpu::vertex_attr_array![3 => Float32x4, 4 => Snorm16x2, 5 => Unorm8x4, 6 => Float32, 7 => Uint32];
    let ground = shader("ground", &[&jet_shadow, parcels, pavement, &guns_world::bars::wgsl(), include_str!("../shaders/land/north.wgsl"), include_str!("../shaders/land/ground.wgsl")]);
    let scenery = shader("scenery", &[&jet_shadow, include_str!("../shaders/land/scenery.wgsl")]);
    let grass = shader("grass", &[&jet_shadow, parcels, pavement, foot, include_str!("../shaders/land/grass.wgsl")]);
    let seracs = shader("seracs", &[&jet_shadow, foot, include_str!("../shaders/land/ice.wgsl")]);
    let lamps = shader("lamps", &[include_str!("../shaders/land/lamps.wgsl")]);
    let made = shader("roads", &[&jet_shadow, include_str!("../shaders/land/made.wgsl")]);
    let runways = shader("runways", &[&jet_shadow, include_str!("../shaders/land/runway.wgsl")]);
    let buildings = shader("buildings", &[&jet_shadow, include_str!("../shaders/land/buildings.wgsl")]);
    let point = wgpu::vertex_attr_array![0 => Sint16x4, 1 => Snorm8x2, 2 => Uint8x2];
    let origin = wgpu::vertex_attr_array![3 => Float32x4];
    let strip = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Uint8x4, 3 => Uint8x4, 4 => Float32x2];
    let block = wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Uint16x2, 2 => Uint8x2, 3 => Uint16];
    Pipelines {
        ground: [2.0, 1.0, 0.0].map(|tier| pipeline("ground", (&ground, "fs"), &[("TIER", tier), ("NORTHERN", map.northern as u32 as f64)], &[rows(size_of::<Patch>(), each_one, &two)], Goes::Solid)),
        scenery: [("fs", 0.0), ("fs_near", 0.0), ("fs_changing", 0.0), ("fs_changing", 1.0)].map(|(entry, coming)| {
            pipeline("scenery", (&scenery, entry), &[("COMING", coming)], &[rows(size_of::<Corner>(), each_corner, &corner), rows(size_of::<Placed>(), each_one, &placed)], Goes::Solid)
        }),
        seracs: pipeline("seracs", (&seracs, "fs"), &[], &[], Goes::Solid),
        grass: pipeline("grass", (&grass, "fs"), &[], &[], Goes::Solid),
        lamps: pipeline("lamps", (&lamps, "fs"), &[], &[rows(size_of::<Glow>(), each_one, &two)], Goes::Glow),
        made: pipeline("roads", (&made, "fs"), &[], &[rows(size_of::<Point>(), each_corner, &point), rows(16, each_one, &origin)], Goes::Sheet),
        runways: pipeline("runways", (&runways, "fs"), &[], &[rows(size_of::<Strip>(), each_one, &strip)], Goes::Sheet),
        buildings: [0.0, 1.0].map(|far| pipeline("buildings", (&buildings, "fs"), &[("FAR", far)], &[rows(size_of::<Block>(), each_one, &block)], Goes::Solid)),
    }
}

fn filled<T: bytemuck::Pod>(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, rows: &[T]) -> wgpu::Buffer {
    let bytes: &[u8] = bytemuck::cast_slice(rows);
    let size = (bytes.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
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
