//! Clouds: real volumes that can be flown over, under, past and through.
//!
//! The layout is grown on the processor once ([`crate::cloud_field`]), handed over, and lit on the
//! graphics card whenever the sun or the weather changes. Each frame then marches one pixel in four of a layer
//! somewhat smaller than the scene, and settles it with the layers before.
//!
//! The layer is finished before anything solid is drawn. A surface asks it how much cloud stands in
//! front of itself (`through_air` in light.wgsl), so no depth buffer is ever stored, wings have
//! clean edges against cloud, and smoke and tracers are hidden and shown correctly too.

use guns_core::{V3, math};

use crate::cloud_field::{BASE, CloudField, Grid, ROOM_ACROSS, ROOM_UP, TILE};
use crate::gpu::{Gpu, HDR_FORMAT, InAir, Target};
use crate::weather::Weather;
use crate::wiring::{self, Slot, seen};
use crate::{FRAME_WGSL, FrameUniforms, LIGHT_WGSL, Scene};

pub const FIELD_WGSL: &str = include_str!("shaders/cloud_field.wgsl");

const NOISE_SIZE: u32 = 128;
const NOISE_MIPS: u32 = 7;
const CIRRUS_SIZE: u32 = 512;
const CIRRUS_MIPS: u32 = 8;
const TABLE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Which of each block of four pixels is traced, picture after picture.
const TURNS: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]];
/// A longer wait or a longer jump than this between pictures is a cut, and nothing carries over.
const CUT_SECONDS: f64 = 0.5;
const CUT_METRES: f64 = 400.0;

/// Keep in step with `Clouds` in cloud_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CloudUniforms {
    eye: [f32; 4],
    turn: [f32; 4],
    size: [f32; 4],
    moved: [f32; 4],
    last_view_proj: crate::camera::Mat4,
    turn_of: [f32; 4],
    blanket: [f32; 4],
}

/// What has to be known of the last picture to follow its clouds into this one.
#[derive(Clone, Copy)]
struct Last {
    cumulus: bool,
    turn: [f64; 2],
    view_proj: crate::camera::Mat4,
    eye: V3,
    time: f64,
}

/// A cloud layer: light with the share let through, and the distances that go with it.
struct Layer {
    light: Target,
    reach: Target,
}

impl Layer {
    fn new(gpu: &Gpu, size: (u32, u32)) -> Layer {
        Layer { light: gpu.target("cloud layer", size, HDR_FORMAT, 1), reach: gpu.target("cloud reach", size, HDR_FORMAT, 1) }
    }
    fn views(&self) -> [&wgpu::TextureView; 2] {
        [&self.light.view, &self.reach.view]
    }
}

/// Everything that depends on the size of the picture.
struct Sized {
    size: (u32, u32),
    fresh: Layer,
    settled: [Layer; 2],
    /// Reads the fresh trace and the other settled layer; writes the one of its own index.
    settle: [wgpu::BindGroup; 2],
}

/// What one camera's clouds have settled to: each pane of a shared display has its own.
pub struct Settled {
    sized: Sized,
    last: Option<Last>,
    count: u32,
}

impl Settled {
    pub fn layers(&self) -> [[&wgpu::TextureView; 2]; 2] {
        [self.sized.settled[0].views(), self.sized.settled[1].views()]
    }
}

#[cfg(not(target_arch = "wasm32"))]
enum Change {
    Dormant,
    Primed(u8),
    Growing(std::thread::JoinHandle<CloudField>),
    Sending(CloudField, u32),
    Lighting(Weather, V3, u32),
    Failed(Weather),
}

// Keep the freshly lit field through a short opening scene. In particular
// the snowy apron may only appear for a handful of frames before a stage.
// Count display frames, not cameras. A sustained winter drive still grows
// its own layout, and later weather changes have no start-up delay.
#[cfg(not(target_arch = "wasm32"))]
fn hold_primed(change: &mut Option<Change>, needs_other: bool) -> bool {
    if let Some(Change::Primed(left)) = change {
        if needs_other && *left > 0 {
            *left -= 1;
            return true;
        }
        *change = None;
    }
    false
}

// A layer is contiguous in both one-byte textures. Bound the transfer
// independently of resolution and never split a layer across two writes.
#[cfg(not(target_arch = "wasm32"))]
fn layer_count(side: u32, depth: u32, first: u32) -> u32 {
    ((1024 * 1024 / (side * side)).max(1)).min(depth - first)
}

pub struct Clouds {
    pub uniforms: wgpu::Buffer,
    pub shade: wgpu::TextureView,
    pub tiled: wgpu::Sampler,
    grid: Grid,
    hull: wgpu::Texture,
    room: wgpu::Texture,
    top: f32,
    sun: wgpu::Buffer,
    shading: (wgpu::ComputePipeline, wgpu::BindGroup),
    bare: wgpu::BindGroup,
    march: InAir<wgpu::RenderPipeline>,
    march_layout: wgpu::BindGroupLayout,
    march_group: wgpu::BindGroup,
    settle: wgpu::RenderPipeline,
    settle_layout: wgpu::BindGroupLayout,
    smooth_clamp: wgpu::Sampler,
    seen: Settled,
    /// The weather the field in hand was grown for, and the sun it is lit by.
    grown: Option<Weather>,
    #[cfg(not(target_arch = "wasm32"))]
    change: Option<Change>,
    reveal: f32,
    lighting: Lighting,
}

/// Small clock steps can reuse the last illumination while the sun moves
/// less than a texel. Hold the target fixed through a sweep. A time jump or
/// a new field needs all its layers before either camera may sample it.
#[derive(Default)]
struct Lighting {
    lit: Option<V3>,
    sweep: Option<(V3, u32)>,
}

impl Lighting {
    fn update(&mut self, sun: V3, depth: u32) -> Option<(V3, u32, u32)> {
        if self.lit.is_none_or(|old| (old - sun).length_sq() > 0.01 * 0.01) {
            self.lit = Some(sun);
            self.sweep = None;
            return Some((sun, 0, depth));
        }
        let (target, first) = match self.sweep {
            Some(work) => work,
            None if self.lit.is_some_and(|old| (old - sun).length_sq() > 0.0017 * 0.0017) => (sun, 0),
            None => return None,
        };
        if first + 1 == depth {
            self.lit = Some(target);
            self.sweep = None;
        } else {
            self.sweep = Some((target, first + 1));
        }
        Some((target, first, 1))
    }
}

impl Clouds {
    /// `frame_layout` is group 0 as every pass sees it.
    pub fn new(gpu: &Gpu, frame: &wgpu::Buffer, air: &wgpu::Buffer, frame_layout: &wgpu::BindGroupLayout, scene: (u32, u32)) -> Clouds {
        let device = &gpu.device;
        let grid = Grid::of(gpu.quality);
        let buffer = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let uniforms = buffer("clouds", size_of::<CloudUniforms>() as u64);
        let sun = buffer("sun over the clouds", 16);
        let smooth = wgpu::FilterMode::Linear;
        let repeat = wgpu::AddressMode::Repeat;
        // Repeats sideways but not upward, where the field ends. The noise repeats every way.
        let tiled = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("tiled"),
            address_mode_u: repeat,
            address_mode_v: repeat,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: smooth,
            min_filter: smooth,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let endless = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("endless"),
            address_mode_u: repeat,
            address_mode_v: repeat,
            address_mode_w: repeat,
            mag_filter: smooth,
            min_filter: smooth,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let smooth_clamp =
            device.create_sampler(&wgpu::SamplerDescriptor { label: Some("smooth clamp"), mag_filter: smooth, min_filter: smooth, ..Default::default() });
        let across = grid.across as u32;
        let hull = solid(gpu, "cloud hull", [across, across, grid.up as u32], wgpu::TextureFormat::R8Unorm, 1);
        let room = solid(gpu, "cloud room", [ROOM_ACROSS as u32, ROOM_ACROSS as u32, ROOM_UP as u32], wgpu::TextureFormat::R8Unorm, 1);
        let shade_size = [across / 2, across / 2, grid.up as u32 / 2];
        let shade = solid(gpu, "cloud shade", shade_size, TABLE_FORMAT, 1).create_view(&Default::default());
        let (hull_view, room_view) = (hull.create_view(&Default::default()), room.create_view(&Default::default()));
        let noise = noise(gpu);
        let cirrus = cirrus(gpu);

        let compute = wgpu::ShaderStages::COMPUTE;
        let shading_layout = wiring::layout(device, "cloud shade", compute, &[Slot::Sampler, Slot::Solid, Slot::Uniform, Slot::WriteSolid(TABLE_FORMAT)]);
        let shading = (
            wiring::compute(
                device,
                "cloud shade",
                &gpu.shader("cloud shade", &[FIELD_WGSL, include_str!("shaders/cloud_shade.wgsl")]),
                "main",
                &[&shading_layout],
            ),
            wiring::group(
                device,
                "cloud shade",
                &shading_layout,
                &[wgpu::BindingResource::Sampler(&tiled), seen(&hull_view), sun.as_entire_binding(), seen(&shade)],
            ),
        );

        let drawn = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let march_layout = wiring::layout(device, "cloud march", drawn, &[Slot::Sampler, Slot::Solid, Slot::Solid, Slot::Solid, Slot::Flat]);
        let march_group = wiring::group(
            device,
            "cloud march",
            &march_layout,
            &[wgpu::BindingResource::Sampler(&endless), seen(&hull_view), seen(&room_view), seen(&noise), seen(&cirrus)],
        );
        let march = InAir::open(|thick| march(gpu, frame_layout, &march_layout, thick));
        let bare_layout = wiring::layout(device, "bare", drawn, &[Slot::Uniform; 3]);
        let bare = wiring::group(
            device,
            "bare",
            &bare_layout,
            &[frame.as_entire_binding(), air.as_entire_binding(), uniforms.as_entire_binding()],
        );
        let settle_layout = wiring::layout(device, "cloud settle", drawn, &[Slot::Flat, Slot::Flat, Slot::Flat, Slot::Flat, Slot::Sampler]);
        let settle = wiring::full_screen(
            device,
            "cloud settle",
            &gpu.shader("cloud settle", &[FRAME_WGSL, FIELD_WGSL, include_str!("shaders/cloud_settle.wgsl")]),
            "fs",
            &[&bare_layout, &settle_layout],
            &[HDR_FORMAT, HDR_FORMAT],
            None,
        );
        let sized = sized(gpu, &settle_layout, &smooth_clamp, scene);
        Clouds {
            uniforms,
            shade,
            tiled,
            grid,
            hull,
            room,
            top: BASE,
            sun,
            shading,
            bare,
            march,
            march_layout,
            march_group,
            settle,
            settle_layout,
            smooth_clamp,
            seen: Settled { sized, last: None, count: 0 },
            grown: None,
            #[cfg(not(target_arch = "wasm32"))]
            change: Some(Change::Dormant),
            reveal: 1.,
            lighting: Lighting::default(),
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, scene: (u32, u32)) {
        self.seen.sized = sized(gpu, &self.settle_layout, &self.smooth_clamp, scene);
        self.seen.last = None;
    }
    /// The same for another camera, which has seen nothing yet.
    pub fn another(&self, gpu: &Gpu, scene: (u32, u32)) -> Settled {
        Settled { sized: sized(gpu, &self.settle_layout, &self.smooth_clamp, scene), last: None, count: 0 }
    }
    pub fn swap(&mut self, other: &mut Settled) {
        std::mem::swap(&mut self.seen, other);
    }

    /// The two settled layers, as light and reach. They take turns.
    pub fn layers(&self) -> [[&wgpu::TextureView; 2]; 2] {
        self.seen.layers()
    }

    /// See [`InAir`].
    pub fn suit(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, thick: bool) {
        let layout = &self.march_layout;
        self.march.suit(thick, |thick| march(gpu, frame, layout, thick));
    }

    /// The next picture has nothing to do with the last.
    pub fn cut(&mut self) {
        self.seen.last = None;
    }

    /// Bring the field up to date and say how the clouds have moved. Returns which settled layer this
    /// picture is about to fill.
    pub fn prepare(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, frame: &FrameUniforms, scene: &Scene<'_>, first_view: bool) -> usize {
        let weather = &scene.weather;
        let turn = turn(weather.wind);
        let any = weather.cumulus > 0.0 && CloudField::matches(self.grown, weather);
        // Measure the sun in the field's coordinates. The driving clock
        // moves every tick, but a shift below a tenth of a degree cannot
        // resolve another cell of the cloud shadow volume.
        let sun = field_sun(turn, scene.light.sun);
        // All panes must see exactly the same slices on a display frame.
        if first_view && any && let Some((target, first, count)) = self.lighting.update(sun, self.grid.up as u32 / 2) {
            self.light(gpu, encoder, target, first, count);
        }
        let eye = scene.camera.eye;
        let last = self.seen.last.filter(|l| l.cumulus == any
            && (!any || (l.turn[0]*turn[0] + l.turn[1]*turn[1]) > 0.999999)
            && (0.0..CUT_SECONDS).contains(&(scene.time - l.time)) && (eye - l.eye).length() < CUT_METRES);
        let moved = last.map_or(V3::ZERO, |l| eye - l.eye - weather.wind * (scene.time - l.time));
        self.seen.count = self.seen.count.wrapping_add(1);
        let which = (self.seen.count & 1) as usize;
        let at = to_field(turn, eye - weather.wind * scene.time);
        let tile = TILE as f64;
        let (w, h) = (self.seen.sized.size.0 as f32, self.seen.sized.size.1 as f32);
        let of = TURNS[(self.seen.count % 4) as usize];
        let uniforms = CloudUniforms {
            eye: [at[0].rem_euclid(tile) as f32, at[1].rem_euclid(tile) as f32, if any { self.reveal } else { 0. }, (self.seen.count % 64) as f32],
            turn: [turn[0] as f32, turn[1] as f32, weather.cirrus, self.top],
            size: [w, h, 1.0 / w, 1.0 / h],
            moved: [moved.x as f32, moved.y as f32, moved.z as f32, 0.0],
            last_view_proj: last.map_or(frame.view_proj, |l| l.view_proj),
            turn_of: [of[0], of[1], last.is_some() as u32 as f32, 0.0],
            blanket: weather.blanket.map_or([0.0; 4], |[low, high]| [low, high, 1.0, 0.0]),
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.seen.last = Some(Last { cumulus: any, turn, view_proj: frame.view_proj, eye, time: scene.time });
        which
    }

    /// March and settle the clouds into layer `which`. Group 0 must hold the other layer meanwhile.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, frame_group: &wgpu::BindGroup, which: usize) {
        wiring::cover(encoder, "cloud march", &self.march, &[frame_group, &self.march_group], &self.seen.sized.fresh.views());
        wiring::cover(encoder, "cloud settle", &self.settle, &[&self.bare, &self.seen.sized.settle[which]], &self.seen.sized.settled[which].views());
    }

    // A winter base view can hide the map's loaded clouds until the
    // rally opens. Light them during rehearsal, never an incomplete upload.
    pub(crate) fn prime(&mut self, gpu: &Gpu, weather: &Weather, sun: V3) {
        if self.lighting.lit.is_some() || weather.cumulus <= 0. || !self.ready(weather) { return; }
        let sun = field_sun(turn(weather.wind), sun);
        let depth = self.grid.up as u32 / 2;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.light(gpu, &mut encoder, sun, 0, depth);
        gpu.queue.submit([encoder.finish()]);
        self.lighting = Lighting { lit: Some(sun), sweep: None };
        #[cfg(not(target_arch = "wasm32"))]
        if self.change.is_none() { self.change = Some(Change::Primed(12)); }
    }

    pub(crate) fn ready(&self, weather: &Weather) -> bool {
        self.reveal >= 1. && CloudField::matches(self.grown, weather)
    }

    // A map loads one layout. A winter drive can ask for a sparser one.
    // Called once per display frame, so both drivers use the same volume.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn follow(&mut self, gpu: &Gpu, scene: &Scene<'_>) {
        let weather = scene.weather;
        if matches!(self.change, Some(Change::Dormant)) { return; }
        self.reveal = (self.reveal + 0.04).min(1.);
        let needs_other = weather.cumulus > 0. && !CloudField::matches(self.grown, &weather);
        if hold_primed(&mut self.change, needs_other) { return; }
        if let Some(Change::Growing(job)) = &self.change {
            if !job.is_finished() { return; }
            let Some(Change::Growing(job)) = self.change.take() else { unreachable!() };
            self.change = Some(match job.join() {
                Ok(field) => Change::Sending(field, 0),
                Err(_) => Change::Failed(weather),
            });
        }
        if !needs_other {
            self.change = None;
            return;
        }
        if let Some(Change::Failed(w)) = &self.change && CloudField::matches(Some(*w), &weather) { return; }
        // Keep the new field hidden while lighting four depth slices per frame.
        // Both panes then see the same complete shadows from the first visible frame.
        if let Some(Change::Lighting(w, sun, group)) = self.change && CloudField::matches(Some(w), &weather) {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.light(gpu, &mut encoder, sun, group * 4, 4);
            gpu.queue.submit([encoder.finish()]);
            if group + 1 == (self.grid.up as u32 / 2).div_ceil(4) {
                self.grown = Some(w);
                self.lighting = Lighting { lit: Some(sun), sweep: None };
                self.reveal = 0.;
                self.change = None;
            } else {
                self.change = Some(Change::Lighting(w, sun, group + 1));
            }
            return;
        }
        if let Some(Change::Sending(field, first)) = &mut self.change && CloudField::matches(Some(field.weather), &weather) {
            // The old layout is already hidden. Invalidate its key before
            // overwriting any bytes in case the driver switches back.
            self.grown = None;
            let hull_depth = self.hull.depth_or_array_layers();
            let (texture, bytes, z) = if *first < hull_depth {
                (&self.hull, &field.hull, *first)
            } else {
                (&self.room, &field.room, *first - hull_depth)
            };
            let mut target = texture.as_image_copy();
            target.origin.z = z;
            let mut size = texture.size();
            size.depth_or_array_layers = layer_count(size.width, size.depth_or_array_layers, z);
            let stride = (size.width * size.height) as usize;
            let end = z + size.depth_or_array_layers;
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width), rows_per_image: Some(size.height) };
            gpu.queue.write_texture(target, &bytes[z as usize*stride..end as usize*stride], layout, size);
            *first += size.depth_or_array_layers;
            if *first == hull_depth + self.room.depth_or_array_layers() {
                self.top = field.top;
                let sun = field_sun(turn(weather.wind), scene.light.sun);
                self.change = Some(Change::Lighting(field.weather, sun, 0));
            }
            return;
        }
        let grid = self.grid;
        let worker = std::thread::Builder::new().name("seasonal clouds".into());
        self.change = Some(match worker.spawn(move || CloudField::grow(&weather, grid)) {
            Ok(job) => Change::Growing(job),
            Err(_) => Change::Failed(weather),
        });
    }

    /// Pass a grown field on to the graphics card.
    pub fn take(&mut self, gpu: &Gpu, field: &CloudField) {
        assert_eq!(field.grid, self.grid, "clouds must be grown for this machine");
        #[cfg(not(target_arch = "wasm32"))]
        if !matches!(self.change, Some(Change::Growing(_))) { self.change = None; }
        self.reveal = 1.;
        self.top = field.top;
        self.grown = Some(field.weather);
        self.lighting = Lighting::default();
        self.seen.last = None;
        for (texture, bytes) in [(&self.hull, &field.hull), (&self.room, &field.room)] {
            let size = texture.size();
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width), rows_per_image: Some(size.height) };
            gpu.queue.write_texture(texture.as_image_copy(), bytes, layout, size);
        }
    }

    /// Work out how deep in cloud every point lies, now that the sun or the clouds have changed.
    fn light(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, sun: V3, first: u32, count: u32) {
        gpu.queue.write_buffer(&self.sun, 0, bytemuck::cast_slice(&[sun.x as f32, sun.z as f32, sun.y as f32, first as f32]));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("cloud shade"), ..Default::default() });
        pass.set_pipeline(&self.shading.0);
        pass.set_bind_group(0, &self.shading.1, &[]);
        let groups = |n: usize| (n as u32 / 2).div_ceil(8);
        pass.dispatch_workgroups(groups(self.grid.across), groups(self.grid.across), count);
    }
}

fn march(gpu: &Gpu, frame: &wgpu::BindGroupLayout, layout: &wgpu::BindGroupLayout, thick: bool) -> wgpu::RenderPipeline {
    wiring::full_screen(
        &gpu.device,
        "cloud march",
        &gpu.shader_in(thick, "cloud march", &[
            FRAME_WGSL,
            LIGHT_WGSL,
            if gpu.quality.detail > 0 { "const RICH = true;\n" } else { "const RICH = false;\n" },
            include_str!("shaders/cloud_march.wgsl"),
            include_str!("shaders/cloud_ice.wgsl"),
            include_str!("shaders/cloud_shafts.wgsl"),
        ]),
        "fs",
        &[frame, layout],
        &[HDR_FORMAT, HDR_FORMAT],
        None,
    )
}

fn field_sun(rotation: [f64; 2], sun: V3) -> V3 {
    let flat = to_field(rotation, sun);
    guns_core::v3(flat[0], sun.y, flat[1])
}

/// Cosine and sine of the turn from world axes to the field's, which lays its streets along the wind.
fn turn(wind: V3) -> [f64; 2] {
    let (east, north) = if wind.flat().length() > 0.1 { (wind.x, wind.z) } else { (1.0, 0.0) };
    let angle = math::atan2(north, east) - math::atan2(1.0, 2.0);
    [math::cos(angle), math::sin(angle)]
}

/// Keep in step with `to_field` in cloud_field.wgsl.
fn to_field(turn: [f64; 2], v: V3) -> [f64; 2] {
    [v.x * turn[0] + v.z * turn[1], v.z * turn[0] - v.x * turn[1]]
}

/// Where a point of the field (metres along and across, as in [`crate::cloud_field`]) has drifted to in
/// the world, at sea level.
pub fn in_world(weather: &Weather, time: f64, at: [f64; 2]) -> V3 {
    let [cos, sin] = turn(weather.wind);
    guns_core::v3(at[0] * cos - at[1] * sin, 0.0, at[1] * cos + at[0] * sin) + weather.wind.flat() * time
}

fn sized(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, scene: (u32, u32)) -> Sized {
    // A fast card has the power for a layer three quarters the size of the scene instead of half.
    let share = match gpu.quality.detail { 0 => 2, 1 => 3, _ => 4 };
    let size = ((scene.0 * share).div_ceil(4), (scene.1 * share).div_ceil(4));
    let fresh = Layer::new(gpu, (size.0.div_ceil(2), size.1.div_ceil(2)));
    let settled = [Layer::new(gpu, size), Layer::new(gpu, size)];
    let settle = [1, 0].map(|other| {
        let (now, before): (&Layer, &Layer) = (&fresh, &settled[other]);
        let resources =
            [seen(&now.light.view), seen(&now.reach.view), seen(&before.light.view), seen(&before.reach.view), wgpu::BindingResource::Sampler(sampler)];
        wiring::group(&gpu.device, "cloud settle", layout, &resources)
    });
    Sized { size, fresh, settled, settle }
}

fn solid(gpu: &Gpu, label: &str, size: [u32; 3], format: wgpu::TextureFormat, mips: u32) -> wgpu::Texture {
    // Bytes that come from the processor cannot be written by shaders in this format, and need not be.
    let filled = if format == TABLE_FORMAT { wgpu::TextureUsages::STORAGE_BINDING } else { wgpu::TextureUsages::COPY_DST };
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: filled | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// The noise that billows and wisps are carved with.
fn noise(gpu: &Gpu) -> wgpu::TextureView {
    let texture = solid(gpu, "cloud noise", [NOISE_SIZE; 3], TABLE_FORMAT, NOISE_MIPS);
    fill(gpu, "cloud noise", include_str!("shaders/cloud_noise.wgsl"), &texture, [Slot::WriteSolid(TABLE_FORMAT), Slot::Solid], 4)
}

fn cirrus(gpu: &Gpu) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cirrus"),
        size: wgpu::Extent3d { width: CIRRUS_SIZE, height: CIRRUS_SIZE, depth_or_array_layers: 1 },
        mip_level_count: CIRRUS_MIPS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TABLE_FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    fill(gpu, "cirrus", include_str!("shaders/cirrus.wgsl"), &texture, [Slot::WriteFlat(TABLE_FORMAT), Slot::Flat], 8)
}

/// Run a shader's `fill` over a texture, then its `halve` to make each smaller copy. `slots` are how
/// a copy is written and how the one before it is read; `block` is the shader's workgroup size.
fn fill(gpu: &Gpu, label: &str, source: &str, texture: &wgpu::Texture, slots: [Slot; 2], block: u32) -> wgpu::TextureView {
    let device = &gpu.device;
    let module = gpu.shader(label, &[source]);
    let layout = |slots: &[Slot]| wiring::layout(device, label, wgpu::ShaderStages::COMPUTE, slots);
    let (first, later) = (layout(&slots[..1]), layout(&slots));
    let (filling, halving) = (wiring::compute(device, label, &module, "fill", &[&first]), wiring::compute(device, label, &module, "halve", &[&later]));
    let mip = |level| {
        texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: level, mip_level_count: Some(1), ..Default::default() })
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for level in 0..texture.mip_level_count() {
            if level == 0 {
                pass.set_pipeline(&filling);
                pass.set_bind_group(0, &wiring::group(device, label, &first, &[seen(&mip(0))]), &[]);
            } else {
                pass.set_pipeline(&halving);
                pass.set_bind_group(0, &wiring::group(device, label, &later, &[seen(&mip(level)), seen(&mip(level - 1))]), &[]);
            }
            let groups = |n: u32| (n >> level).div_ceil(block);
            let up = if texture.dimension() == wgpu::TextureDimension::D3 { groups(texture.depth_or_array_layers()) } else { 1 };
            pass.dispatch_workgroups(groups(texture.width()), groups(texture.height()), up);
        }
    }
    gpu.queue.submit([encoder.finish()]);
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn opening_weather_wait_is_bounded_and_ends_on_return() {
        let mut change = Some(Change::Primed(12));
        for _ in 0..9 { assert!(hold_primed(&mut change,true)); }
        assert!(!hold_primed(&mut change,false));
        assert!(change.is_none());
        assert!(!hold_primed(&mut change,true));

        let mut change = Some(Change::Primed(12));
        for _ in 0..12 { assert!(hold_primed(&mut change,true)); }
        assert!(!hold_primed(&mut change,true));
        assert!(change.is_none());
        change = Some(Change::Failed(Weather::default()));
        assert!(!hold_primed(&mut change,true));
        assert!(matches!(change,Some(Change::Failed(_))));
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn seasonal_uploads_cover_each_volume_in_bounded_batches() {
        for grid in [Grid::TV, Grid::MAC, Grid { across: ROOM_ACROSS, up: ROOM_UP }] {
            let mut first = 0;
            while first < grid.up {
                let count = layer_count(grid.across as u32, grid.up as u32, first as u32) as usize;
                assert!(count > 0 && count * grid.across * grid.across <= 1024*1024);
                first += count;
            }
            assert_eq!(first, grid.up);
        }
    }

    #[test]
    fn moving_sun_visits_every_layer_once_and_jumps_replace_partial_work() {
        for grid in [Grid::TV, Grid::MAC] {
            let depth = grid.up as u32 / 2;
            let mut lighting = Lighting::default();
            let day = v3(0., 1., 0.);
            assert_eq!(lighting.update(day, depth), Some((day, 0, depth)));
            assert_eq!(lighting.update(day, depth), None);
            let dusk = v3(0.002, 1., 0.);
            for z in 0..depth {
                let moving = dusk + v3(z as f64 * 0.00001, 0., 0.);
                assert_eq!(lighting.update(moving, depth), Some((dusk, z, 1)));
            }
            assert_eq!(lighting.update(dusk, depth), None);
            assert_eq!(lighting.update(day, depth), Some((day, 0, 1)));
            let noon = v3(0.5, 0.86, 0.);
            assert_eq!(lighting.update(noon, depth), Some((noon, 0, depth)));
            assert_eq!(lighting.update(noon, depth), None);
        }
    }

    #[test]
    fn streets_lie_along_the_wind() {
        for wind in [v3(6.0, 0.0, 3.0), v3(-4.0, 0.0, 9.0), v3(0.0, 0.0, -5.0)] {
            let along = to_field(turn(wind), wind.unit());
            let back = in_world(&Weather { wind, ..Default::default() }, 0.0, along);
            assert!((back - wind.unit()).length() < 1e-9);
            assert!((along[0] - 2.0 / 5f64.sqrt()).abs() < 1e-9 && (along[1] - 1.0 / 5f64.sqrt()).abs() < 1e-9, "{along:?}");
        }
    }

    /// The value of a number written in one of the cloud shaders.
    fn written(name: &str) -> f32 {
        let all = [FIELD_WGSL, include_str!("shaders/cloud_ice.wgsl"), include_str!("shaders/cloud_march.wgsl")].concat();
        let start = format!("const {name} = ");
        all.lines().find_map(|l| l.strip_prefix(&start)?.strip_suffix(';')?.parse().ok()).expect(name)
    }

    #[test]
    fn shaders_and_field_agree() {
        use crate::cloud_field::{CEILING, FLOOR, REACH};
        for (name, value) in [("CLOUD_TILE", TILE), ("CLOUD_FLOOR", FLOOR), ("CLOUD_CEILING", CEILING), ("CLOUD_BASE", BASE), ("CLOUD_REACH", REACH)] {
            assert_eq!(written(name), value, "{name}");
        }
    }

    /// The eye jumps back by a whole tile at its edge, and nothing in the sky may notice.
    #[test]
    fn every_pattern_fits_the_tile() {
        let ice = written("ICE_TILE");
        for period in [1228.8, 175.542_86, ice, ice / written("ICE_FINER"), ice / written("ICE_FINEST")] {
            let times = TILE / period;
            assert!((times - times.round()).abs() < 1e-3, "{period} fits {times} times");
        }
    }

    #[test]
    fn four_pictures_trace_every_pixel() {
        for x in [0.0, 1.0] {
            for y in [0.0, 1.0] {
                assert!(TURNS.contains(&[x, y]));
            }
        }
    }
}
