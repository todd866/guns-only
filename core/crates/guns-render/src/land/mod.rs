//! The landscape: land, water, woods, fields, the village and the home airfield.
//!
//! Everything is worked out from two files when a sortie loads. After that each frame picks which
//! squares of land and which plants are in view, and draws them nearest first.

mod bake;
mod fields;
mod hill_shadow;
mod kit;
mod paint;
mod patches;
mod places;
mod plants;

use std::sync::Arc;

use guns_core::V3;
use guns_world::{Ground, NEAR_NODES, Pack, PackError, runway};
use half::f16;

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::jets::ground_shadow_wgsl;
use crate::{Camera, FRAME_WGSL, Gpu, LIGHT_WGSL, Light};
use bake::{Baked, Copies, OUTLOOK};
use kit::{Corner, Kit, VERSIONS};
use paint::{Ink, Paint};
use patches::{Patch, Squares, Tier, View};
use places::Places;
use plants::{Plants, Soil, swell};

pub use places::VILLAGE;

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
    /// world/world.gwp
    pub world: &'a [u8],
    /// scenery/scenery.gws
    pub scenery: &'a [u8],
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
}

impl Default for Season {
    fn default() -> Season {
        Season { snow_line: 1_780.0, autumn: 1.0, mist: 0.0, mist_depth: 60.0, lamps: 0.0 }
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
}

/// One tree or building.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Placed {
    at: [f32; 4],
    turn: [i16; 2],
    tint: [u8; 4],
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
}

const TV: Budget = Budget { sight: 1_600.0, full: 80.0, simple: 300.0, fineness: 88.0, grass: (110, 2.1) };
const MAC: Budget = Budget { sight: 2_600.0, full: 170.0, simple: 550.0, fineness: 128.0, grass: (180, 1.7) };

fn budget(gpu: &Gpu) -> &'static Budget {
    if gpu.quality.detail > 0 { &MAC } else { &TV }
}

/// Grass is drawn below this height above the ground.
const GRASS_CEILING: f64 = 200.0;
const ROOM: usize = 60_000;
const PATCH_ROOM: usize = 512;

struct Pipelines {
    ground: [wgpu::RenderPipeline; 3],
    scenery: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
}

pub struct Land {
    pub season: Season,
    layout: wgpu::BindGroupLayout,
    pipelines: Pipelines,
    uniforms: wgpu::Buffer,
    /// Clamped and slanting, repeating and slanting, clamped and plain.
    samplers: [wgpu::Sampler; 3],
    patch_indices: wgpu::Buffer,
    patches: wgpu::Buffer,
    placed: wgpu::Buffer,
    loaded: Option<Loaded>,
    frame: Drawn,
}

/// What this frame draws, worked out by `prepare`.
#[derive(Default)]
struct Drawn {
    /// Patches in each tier, as they lie in the buffer.
    tiers: [core::ops::Range<u32>; 3],
    /// First index, index count, and instances.
    models: Vec<(core::ops::Range<u32>, core::ops::Range<u32>)>,
    grass: u32,
    lamps: u32,
}

struct Loaded {
    ground: Arc<Ground>,
    squares: Squares,
    soil: Soil,
    outlook: Vec<[f32; 2]>,
    far_water: Vec<f32>,
    kit: Kit,
    places: Places,
    plants: Plants,
    paint: Paint,
    near_shade: wgpu::Texture,
    far_shade: wgpu::Texture,
    /// The sun the hills' shadows were worked out for.
    sun: Option<V3>,
    group: wgpu::BindGroup,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    lamps: wgpu::Buffer,
    /// Room kept from frame to frame for gathering what is in view, by model and version.
    piles: Vec<Vec<Placed>>,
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
            pipelines: pipelines(gpu, [frame_layout, &layout, jet_shadows]),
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
            loaded: None,
            frame: Drawn::default(),
        }
    }

    /// Takes a second or two, so do it behind a loading screen. Until then nothing is drawn.
    pub fn load(&mut self, gpu: &Gpu, files: &LandFiles<'_>) -> Result<(), LandError> {
        self.loaded = Some(Loaded::new(gpu, files, self)?);
        Ok(())
    }

    /// The ground the picture stands on, once it is loaded. Shared, so that the flight stands on it too.
    pub fn ground(&self) -> Option<&Arc<Ground>> {
        self.loaded.as_ref().map(|l| &l.ground)
    }

    /// Choose what to draw. Call it before the scene's own pass begins.
    pub fn prepare(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, camera: &Camera, light: &Light, size: (u32, u32)) {
        let Some(l) = &mut self.loaded else { return };
        let budget = budget(gpu);
        let aspect = size.0 as f64 / size.1.max(1) as f64;
        let eye = camera.eye;
        l.shade_hills(gpu, light.sun);

        // Trees are drawn only from within their range, so high up there are none to tend.
        let above_ground = eye.y - l.ground.height(eye.x, eye.z);
        let sight = budget.sight as f64;
        if eye.y - l.ground.ceiling(eye.x, eye.z, sight) < sight {
            l.plants.tend(eye, sight.max(paint::HALF + 300.0), &l.soil, &l.ground, &l.places);
        }
        let ink = Ink { kit: &l.kit, ground: &l.ground, places: &l.places, plants: &l.plants, sun: light.sun };
        let middle = l.paint.follow(gpu, encoder, eye, &ink);

        let patches = l.squares.in_view(camera, aspect);
        let count = |t: Tier| patches.iter().filter(|p| p.0 == t).count() as u32;
        let (near, both) = (count(Tier::Near), count(Tier::Near) + count(Tier::Middle));
        let last = (patches.len() as u32).min(PATCH_ROOM as u32);
        self.frame.tiers = [0..near.min(last), near.min(last)..both.min(last), both.min(last)..last];
        let rows: Vec<Patch> = patches.into_iter().take(PATCH_ROOM).map(|p| p.1).collect();
        gpu.queue.write_buffer(&self.patches, 0, bytemuck::cast_slice(&rows));

        let view = View::new(camera, aspect);
        let (rows, models) = l.in_view(&view, budget);
        gpu.queue.write_buffer(&self.placed, 0, bytemuck::cast_slice(&rows));
        self.frame.models = models;

        let glows: Vec<Glow> = if self.season.lamps > 0.0 { l.places.lamps.iter().map(|lamp| lamp.seen_from(eye, self.season.lamps)).collect() } else { Vec::new() };
        gpu.queue.write_buffer(&l.lamps, 0, bytemuck::cast_slice(&glows));
        self.frame.lamps = glows.len() as u32;

        let (side, cell) = budget.grass;
        // The square of grass lies ahead of the eye and starts a little behind it.
        let half = side as f64 * cell as f64 * 0.5;
        let ahead = camera.att.forward().flat().unit_or(V3::ZERO) * (half * 0.85);
        let first = |v: f64| ((v - half) / cell as f64).floor();
        let (east, north) = (first(eye.x + ahead.x), first(eye.z + ahead.z));
        self.frame.grass = if above_ground < GRASS_CEILING { side * side } else { 0 };

        let (sin, cos) = guns_core::units::deg(runway::HEADING_DEG).sin_cos();
        let s = &self.season;
        let uniforms = LandUniforms {
            season: [s.snow_line, s.autumn, s.mist, s.mist_depth],
            paint: [(middle.x - eye.x) as f32, (middle.z - eye.z) as f32, (0.5 / paint::HALF) as f32, 0.0],
            runway: [(runway::THRESHOLD.x - eye.x) as f32, (runway::THRESHOLD.z - eye.z) as f32, sin as f32, cos as f32],
            grass: [(east * cell as f64 - eye.x) as f32, (north * cell as f64 - eye.z) as f32, cell, side as f32],
            grass_cell: [east as f32, north as f32, 0.0, above_ground as f32],
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    /// Everything that hides what is behind it, nearest first. `jet_shadows` is what falls on it.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, jet_shadows: &wgpu::BindGroup) {
        let Some(l) = &self.loaded else { return };
        pass.set_bind_group(1, &l.group, &[]);
        pass.set_bind_group(2, jet_shadows, &[]);
        if !self.frame.models.is_empty() {
            pass.set_pipeline(&self.pipelines.scenery);
            pass.set_vertex_buffer(0, l.corners.slice(..));
            pass.set_vertex_buffer(1, self.placed.slice(..));
            pass.set_index_buffer(l.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (indices, placed) in &self.frame.models {
                pass.draw_indexed(indices.clone(), 0, placed.clone());
            }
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

impl places::Lamp {
    fn seen_from(&self, eye: V3, gain: f32) -> Glow {
        let [x, y, z] = (self.at - eye).to_f32();
        Glow { at: [x, y, z, self.radius], light: [self.color[0], self.color[1], self.color[2], gain] }
    }
}

impl Loaded {
    fn new(gpu: &Gpu, files: &LandFiles<'_>, land: &Land) -> Result<Loaded, LandError> {
        let pack = Pack::open(files.world)?;
        let ground = Arc::new(Ground::read(&pack)?);
        let mut baked = Baked::new(&pack, &ground)?;
        let kit = Kit::read(files.scenery)?;
        let places = Places::new(&kit, &ground)?;
        let plants = Plants::new(&kit, land.season.snow_line as f64)?;
        let paint = Paint::new(gpu, &land.samplers[2]);
        let (strokes, tops) = bake::patterns();

        use wgpu::TextureFormat as F;
        let shade = |label, side| picture(gpu, label, F::Rgba16Float, side, 1);
        let (near_shade, far_shade) = (shade("near shade", hill_shadow::NEAR), shade("far shade", guns_world::FAR_NODES));
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let views = [
            view(&copies(gpu, "near heights", F::R16Uint, &baked.near_heights)),
            view(&copies(gpu, "far heights", F::R16Uint, &baked.far_heights)),
            view(&copies(gpu, "near land", F::Rgba8Unorm, &baked.near)),
            view(&copies(gpu, "near cover", F::Rgba8Unorm, &baked.cover)),
            view(&copies(gpu, "far land", F::Rgba8Unorm, &baked.far)),
            view(&near_shade),
            view(&far_shade),
            view(&copies(gpu, "strokes", F::Rg8Unorm, &strokes)),
            view(&copies(gpu, "tops", F::Rgba8Unorm, &tops)),
            paint.view.clone(),
        ];
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: land.uniforms.as_entire_binding() }];
        entries.extend((1..).zip(&land.samplers).map(|(binding, s)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(s) }));
        entries.extend((4..).zip(&views).map(|(binding, v)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }));
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("land"), layout: &land.layout, entries: &entries });

        // The planting reads only the full-size maps; let the copies go.
        let soil = Soil { land: baked.near.swap_remove(0).1, cover: baked.cover.swap_remove(0).1 };
        let most_lamps = places.lamps.len().max(1) * size_of::<Glow>();
        Ok(Loaded {
            squares: Squares::new(&ground, budget(gpu).fineness),
            corners: filled::<Corner>(gpu, "scenery corners", wgpu::BufferUsages::VERTEX, &kit.corners),
            indices: filled(gpu, "scenery indices", wgpu::BufferUsages::INDEX, &kit.indices),
            lamps: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lamps"),
                size: most_lamps as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            outlook: baked.outlook,
            far_water: baked.far_water,
            sun: None,
            piles: vec![Vec::new(); kit.items.len() * VERSIONS],
            ground,
            soil,
            kit,
            places,
            plants,
            paint,
            near_shade,
            far_shade,
            group,
        })
    }

    fn shade_hills(&mut self, gpu: &Gpu, sun: V3) {
        if self.sun == Some(sun) {
            return;
        }
        self.sun = Some(sun);
        self.paint.forget();
        let side = hill_shadow::NEAR;
        let every_other: Vec<u16> = (0..side * side).map(|k| self.ground.near[(k / side * NEAR_NODES + k % side) * 2]).collect();
        let (near, far) = hill_shadow::sweep(&every_other, &self.ground.far, sun);
        let four = |a: f32, b: f32, c: f32, d: f32| [a, b, c, d].map(f16::from_f32);
        // The outlook is kept at half the shade's detail.
        let seen = |k: usize| {
            let along = |v: usize| (v / 2, (v / 2 + 1).min(OUTLOOK - 1), (v % 2) as f32 * 0.5);
            let ((i, i1, u), (j, j1, v)) = (along(k % side), along(k / side));
            let at = |i: usize, j: usize| self.outlook[j * OUTLOOK + i];
            let mix = |c: usize| (at(i, j)[c] * (1.0 - u) + at(i1, j)[c] * u) * (1.0 - v) + (at(i, j1)[c] * (1.0 - u) + at(i1, j1)[c] * u) * v;
            [mix(0), mix(1)]
        };
        let mut rows = vec![[f16::ZERO; 4]; side * side];
        guns_world::work::rows(&mut rows, side, |j, row| {
            for (i, o) in row.iter_mut().enumerate() {
                let k = j * side + i;
                let [open, floor] = seen(k);
                *o = four(near[k][0], near[k][1], open, floor);
            }
        });
        write(gpu, &self.near_shade, 0, side, &rows);
        let rows: Vec<_> = far.iter().zip(&self.far_water).map(|(s, water)| four(s[0], s[1], *water, 0.0)).collect();
        write(gpu, &self.far_shade, 0, guns_world::FAR_NODES, &rows);
    }

    /// Trees and buildings in view, gathered by model, and the draws that show them.
    #[allow(clippy::type_complexity)]
    fn in_view(&mut self, view: &View, budget: &Budget) -> (Vec<Placed>, Vec<(core::ops::Range<u32>, core::ops::Range<u32>)>) {
        let piles = &mut self.piles;
        piles.iter_mut().for_each(Vec::clear);
        let snorm = |v: f32| (v * 32767.0) as i16;
        let eye = view.eye;
        for (corner, plants) in self.plants.squares() {
            // Where the eye is in the square's own numbers, which are small enough for 32 bits.
            let (ex, ey, ez) = ((eye.x - corner[0]) as f32, eye.y as f32, (eye.z - corner[1]) as f32);
            let Some(first) = plants.first() else { continue };
            let half = plants::SQUARE * 0.5;
            let middle = V3 { x: corner[0] + half, y: first.at[1] as f64, z: corner[1] + half };
            if !view.holds(middle, 260.0) {
                continue;
            }
            let gap = |e: f32| (-e).max(e - plants::SQUARE as f32).max(0.0);
            let nearest = (gap(ex).powi(2) + gap(ez).powi(2)).sqrt() / budget.sight;
            for p in plants.iter().take_while(|p| p.reach > nearest) {
                let (x, mut y, z) = (p.at[0] - ex, p.at[1] - ey, p.at[2] - ez);
                let away = (x * x + y * y + z * z).sqrt();
                let share = away / budget.sight;
                if share >= p.reach {
                    continue;
                }
                let item = &self.kit.items[p.item as usize];
                // Grown out of the ground over the last tenth of its range.
                let grown = ((p.reach - share) / (0.1 * p.reach)).min(1.0);
                let mut scale = p.scale;
                if p.in_wood {
                    let larger = swell(share);
                    // The canopy keeps its height; only its trees grow wider.
                    y -= item.height() * scale * (larger - 1.0) * 0.9;
                    scale *= larger;
                }
                y -= item.height() * scale * (1.0 - grown);
                let middle = V3 { x: eye.x + x as f64, y: eye.y + (y + item.height() * scale * 0.5) as f64, z: eye.z + z as f64 };
                if !view.holds(middle, (item.reach() * scale * 0.75) as f64) {
                    continue;
                }
                let version = if away < budget.full { 0 } else if away < budget.simple { 1 } else { 2 };
                let tint = [p.tint[0], p.tint[1], p.tint[2], 255];
                piles[p.item as usize * VERSIONS + version].push(Placed { at: [x, y, z, scale], turn: p.turn.map(snorm), tint });
            }
        }
        for s in &self.places.standing {
            let item = &self.kit.items[s.item];
            let away = (s.at - eye).length() as f32;
            // Dropped when smaller than about a pixel.
            if away > item.reach() * 1_600.0 || !view.holds(s.at, (item.reach() * s.scale) as f64) {
                continue;
            }
            let [x, y, z] = (s.at - eye - V3::UP * fallen(away as f64)).to_f32();
            let version = (away > (15.0 + 7.5 * item.reach()) * budget.full / MAC.full * 1.6) as usize;
            let (sin, cos) = s.heading.sin_cos();
            piles[s.item * VERSIONS + version].push(Placed { at: [x, y, z, s.scale], turn: [snorm(sin as f32), snorm(cos as f32)], tint: [103, 109, 66, 255] });
        }
        let (mut rows, mut draws) = (Vec::with_capacity(ROOM), Vec::new());
        for version in 0..VERSIONS {
            for (item, model) in self.kit.items.iter().enumerate() {
                let pile = &piles[item * VERSIONS + version];
                let from = rows.len() as u32;
                rows.extend(pile.iter().take(ROOM - rows.len()));
                if rows.len() as u32 > from {
                    let (first, count) = model.spans[version];
                    draws.push((first..first + count, from..rows.len() as u32));
                }
            }
        }
        (rows, draws)
    }
}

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
    let mut entries = vec![entry(0, S::VERTEX_FRAGMENT, B::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })];
    entries.extend((1..4).map(|i| entry(i, S::VERTEX_FRAGMENT, sampler)));
    // Each stage may read sixteen textures, and light.wgsl has some of them.
    entries.extend((4..6).map(|i| entry(i, S::VERTEX, picture(whole))));
    entries.extend((6..13).map(|i| entry(i, S::VERTEX_FRAGMENT, picture(soft))));
    entries.push(entry(13, S::FRAGMENT, picture(soft)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("land"), entries: &entries })
}

fn pipelines(gpu: &Gpu, groups: [&wgpu::BindGroupLayout; 3]) -> Pipelines {
    let device = &gpu.device;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("land"),
        bind_group_layouts: &groups.map(Some),
        immediate_size: 0,
    });
    let common = include_str!("../shaders/land/land.wgsl");
    let parcels = include_str!("../shaders/land/parcels.wgsl");
    let pavement = include_str!("../shaders/land/pavement.wgsl");
    let jet_shadow = ground_shadow_wgsl(2);
    let shader = |label, parts: &[&str]| gpu.shader(label, &[&[FRAME_WGSL, LIGHT_WGSL, common], parts].concat());
    let pipeline = |label, module: &wgpu::ShaderModule, constants: &[(&str, f64)], buffers: &[Option<wgpu::VertexBufferLayout<'_>>], glow: bool| {
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let compilation_options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: compilation_options.clone(), buffers },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(!glow),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs"),
                compilation_options,
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: glow.then_some(wgpu::BlendState { color: add, alpha: add }),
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
    let placed = wgpu::vertex_attr_array![3 => Float32x4, 4 => Snorm16x2, 5 => Unorm8x4];
    let ground = shader("ground", &[&jet_shadow, parcels, pavement, include_str!("../shaders/land/ground.wgsl")]);
    let scenery = shader("scenery", &[&jet_shadow, include_str!("../shaders/land/scenery.wgsl")]);
    let grass = shader("grass", &[&jet_shadow, parcels, pavement, include_str!("../shaders/land/grass.wgsl")]);
    let lamps = shader("lamps", &[include_str!("../shaders/land/lamps.wgsl")]);
    Pipelines {
        ground: [2.0, 1.0, 0.0].map(|tier| pipeline("ground", &ground, &[("TIER", tier)], &[rows(size_of::<Patch>(), each_one, &two)], false)),
        scenery: pipeline("scenery", &scenery, &[], &[rows(size_of::<Corner>(), each_corner, &corner), rows(size_of::<Placed>(), each_one, &placed)], false),
        grass: pipeline("grass", &grass, &[], &[], false),
        lamps: pipeline("lamps", &lamps, &[], &[rows(size_of::<Glow>(), each_one, &two)], true),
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

fn copies<T: bytemuck::Pod>(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, sizes: &Copies<T>) -> wgpu::Texture {
    let texture = picture(gpu, label, format, sizes[0].0, sizes.len());
    for (level, (side, rows)) in (0..).zip(sizes) {
        write(gpu, &texture, level, *side, rows);
    }
    texture
}

fn write<T: bytemuck::Pod>(gpu: &Gpu, texture: &wgpu::Texture, level: u32, side: usize, rows: &[T]) {
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level: level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        bytemuck::cast_slice(rows),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((side * size_of::<T>()) as u32), rows_per_image: None },
        wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
    );
    // Hand each picture over before making the next, so that no more than one waits in memory.
    gpu.queue.submit([]);
}
