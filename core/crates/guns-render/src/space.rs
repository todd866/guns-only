//! Space renderer: asteroid rock, moored ship, multi-pane split-screen pods, enemies, reactor core, pickups, and HDR bloom.
//!
//! Kept apart from the jet's atmospheric world renderer, matching [`crate::hall`]. Draws into an HDR target with reversed-Z
//! depth, per-pane eye adaptation, 24 dynamic lights, and finishes with a single-pass 13-tap HDR bloom + ACES tone map.

use crate::gpu::{DEPTH_CLEAR, DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::panes::cut;
use crate::space_lod::{Bounds, Planes, RockLod};
use crate::space_mesh::{Mesh, PropVertex, RockField, RockVertex};
use crate::space_props::{ChipInstance, LampLight, MAX_LAMPS, build_world_props};
use crate::space_ship::build_ship;
use crate::space_sky::{GalacticFrame, StarInstance, galactic_frame, stars as catalogue_stars};
use crate::wiring::{self, Slot};
use crate::{Camera, Gpu, Target};
use guns_core::{Quat, V3, v3};
use std::sync::Arc;

pub use crate::space_mesh::RockField as Field;

mod vehicles;
const MAX_PANES: usize = 4;

// A repeatable, 1 MiB lattice shared by every camera. One RGBA texel
// holds the four corners of an XY cell. Adjacent slices give the full
// gradient stencil in two loads. R alone supports trilinear value noise.
const LATTICE: usize = 64;

fn rock_lattice() -> Vec<[u8;4]> {
    let n = LATTICE;
    let mut rng = guns_core::Rng::stream(1,"mine rock grain",0);
    let mut cells = vec![[0;4];n*n*n];
    for cell in &mut cells { cell[0] = (rng.next_u64()>>56) as u8; }
    for slice in cells.chunks_exact_mut(n*n) {
        for y in 0..n {
            for x in 0..n {
                let a = y*n+x;
                let b = y*n+(x+1)%n;
                slice[a] = [slice[a][0],slice[b][0],slice[(a+n)%(n*n)][0],slice[(b+n)%(n*n)][0]];
            }
        }
    }
    cells
}

fn mineral_noise(gpu:&Gpu) -> wgpu::TextureView {
    let n = LATTICE as u32;
    let size = wgpu::Extent3d { width:n,height:n,depth_or_array_layers:n };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rock lattice"), size, mip_level_count:1, sample_count:1,
        dimension:wgpu::TextureDimension::D3, format:wgpu::TextureFormat::Rgba8Unorm,
        usage:wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats:&[],texture_binding_view_dimension:None,
    });
    gpu.queue.write_texture(texture.as_image_copy(),bytemuck::cast_slice(&rock_lattice()),
        wgpu::TexelCopyBufferLayout { offset:0,bytes_per_row:Some(n*4),rows_per_image:Some(n) },size);
    texture.create_view(&Default::default())
}

#[test]
fn packed_cells_share_edges_even_at_the_wrap() {
    let cells = rock_lattice();
    let n = LATTICE;
    assert!(n.is_power_of_two());
    for (i,cell) in cells.iter().enumerate() {
        let x = i/n*n+(i+1)%n;
        let y = i/(n*n)*(n*n)+(i+n)%(n*n);
        assert_eq!([cell[1],cell[3]],[cells[x][0],cells[x][2]]);
        assert_eq!([cell[2],cell[3]],[cells[y][0],cells[y][1]]);
    }
}

/// A moving drone drawn in space (`class`: 0=Miner, 1=Scout, 2=Heavy Enforcer, 3=Drill Sentry).
#[derive(Clone, Copy, Debug)]
pub struct SpaceDrone {
    /// Signed axis requests, separated into six one-way valve openings.
    pub jets: [f32; 6],
    pub pos: V3,
    pub att: Quat,
    pub hostile: bool,
    pub hit_flash: f32,
    pub carrying_ore: bool,
    pub class: u8,
}

/// Another player's pod visible in split-screen co-op.
#[derive(Clone, Copy, Debug)]
pub struct SpacePod {
    pub pos: V3,
    pub att: Quat,
    pub color: [f32; 3],
    pub jets: [f32; 6],
    pub shield_flash: f32,
}

/// A live bolt or heavy blasting charge in flight.
#[derive(Clone, Copy, Debug)]
pub struct SpaceBolt {
    pub pos: V3,
    pub vel: V3,
    pub heavy: bool,
    pub hostile: bool,
}

/// A collectible item floating in the mine (`kind`: 0=Shield, 1=Energy, 2=Charge, 3=BlueKey, 4=GoldKey, 5=MinerPod, 6=QuadUpgrade).
#[derive(Clone, Copy, Debug)]
pub struct SpacePickup {
    pub pos: V3,
    pub kind: u8,
}

/// A sticky flare illuminating dark rock walls.
#[derive(Clone, Copy, Debug)]
pub struct SpaceFlare {
    pub pos: V3,
    pub color: [f32; 3],
}

/// The central fusion reactor core inside the deepest cavern.
#[derive(Clone, Copy, Debug)]
pub struct SpaceReactor {
    pub pos: V3,
    pub integrity: f32,
    pub locked: bool,
}

/// An expanding multi-shell fireball explosion.
#[derive(Clone, Copy, Debug)]
pub struct SpaceExplosion {
    pub pos: V3,
    pub radius: f32,
    pub age: f32,
    pub color: [f32; 3],
}

/// Cosmetic waste rock. Age and lifetime count fixed simulation ticks.
#[derive(Clone, Copy, Debug)]
pub struct Spall {
    pub pos: V3,
    pub vel: V3,
    pub size: f64,
    pub phase: f64,
    pub age: u16,
    pub lifetime: u16,
}

/// A continuous glowing beam (mining laser or magnetic tractor-scoop ribbon).
#[derive(Clone, Copy, Debug)]
pub struct SpaceBeam {
    pub contact: bool,
    pub start: V3,
    pub end: V3,
    pub color: [f32; 3],
    pub width: f32,
}

/// An embedded crystal geode / mineral vein protruding out of rock (`kind`: 0=Cobalt, 1=Gold, 2=Emerald, 3=Platinum).
#[derive(Clone, Copy, Debug)]
pub struct SpaceVein {
    pub pos: V3,
    pub normal: V3,
    pub kind: u8,
    pub richness: f32,
}

/// A tumbling fractured ore gem drifting in zero-G.
#[derive(Clone, Copy, Debug)]
pub struct SpaceOre {
    pub pos: V3,
    pub att: Quat,
    pub kind: u8,
}

/// The Cavern 0 orbital mining rig where ore is delivered and upgrades light up.
#[derive(Clone, Copy, Debug)]
pub struct SpaceRig {
    pub pos: V3,
    /// Number of equipment tiers lit on this shift.
    pub level: u8,
    /// >0 right after ore delivery for a brief emerald pulse.
    pub pulse: f32,
}

/// A transient muzzle or impact flash illuminating nearby rock and steel.
#[derive(Clone, Copy, Debug)]
pub struct SpaceFlash {
    pub pos: V3,
    pub color: [f32; 3],
    pub range: f32,
}

/// Sealed feed cartridge travelling along the cutter ram.
#[derive(Clone,Copy,Debug)]
pub struct Transfer {
    pub base:V3,
    pub tip:V3,
    pub carrier:Option<(V3,Quat)>,
}

/// Everything needed to draw one eye's picture of space.
#[derive(Clone, Debug)]
pub struct SpaceView {
    pub camera: Camera,
    pub sun: V3,
    /// True when direct sunlight can reach surfaces visible from this camera (false deep underground).
    pub sun_needed: bool,
    pub moored: (V3, Quat),
    pub jets: [f32; 6],
    pub time: f64,
    pub exposure: f32,
    /// Which way the ringed planet hangs; nought leaves it over the crater's far rim.
    pub planet: V3,
    pub alarm: f32,
    pub pods: Vec<SpacePod>,
    pub drones: Vec<SpaceDrone>,
    pub bolts: Vec<SpaceBolt>,
    pub pickups: Vec<SpacePickup>,
    pub flares: Vec<SpaceFlare>,
    pub veins: Vec<SpaceVein>,
    pub ore: Vec<SpaceOre>,
    pub beams: Vec<SpaceBeam>,
    pub spall: Vec<Spall>,
    pub reactor: Option<SpaceReactor>,
    pub rig: Option<SpaceRig>,
    pub freight: Option<(V3,V3,V3)>,
    pub bay_beacon: bool,
    pub rack: Option<(V3,Quat,bool)>,
    pub pallet: Option<bool>,
    pub observing: bool,
    pub transfer:Option<Transfer>,
    /// Centre, local vertical and lit state of the surface drop zone.
    pub home: Option<(V3, V3, bool)>,
    pub explosions: Vec<SpaceExplosion>,
    pub flashes: Vec<SpaceFlash>,
}

/// What one picture asked of the graphics card: counted, not timed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost {
    pub triangles: u32,
    pub calls: u32,
    pub passes: u32,
    pub texture_reads: u32,
    pub pixels: u64,
}

/// CPU phase timings and LOD upload counts for one space picture, for stutter diagnosis.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameTiming {
    pub lod_ms: f32,
    pub dyn_ms: f32,
    pub encode_ms: f32,
    pub furnish_ms: f32,
    pub uploads: u32,
    pub chunks: u32,
    pub shadow_calls: u32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    view_proj: guns_models::affine::Mat4,
    eye: [f32; 4],
    sun: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    ship_pos: [f32; 4],
    ship_att: [f32; 4],
    shadow0: guns_models::affine::Mat4,
    shadow1: guns_models::affine::Mat4,
    shadow_origin0: [f32; 4],
    shadow_origin1: [f32; 4],
    /// Pod thrusters: jets0 = [right, left, up, down], jets1 = [ahead, back, total, inv_shadow_size (0 if underground)].
    jets0: [f32; 4],
    jets1: [f32; 4],
    /// x = tan(half_fov_x), y = tan(half_fov_y), z = seed hash float, w = active lamp count.
    lens: [f32; 4],
    /// Real J2000 Galactic basis in space world coordinates (aligned with the Yale BSC star sphere).
    gal_n: [f32; 4],
    gal_c: [f32; 4],
    gal_e: [f32; 4],
    /// Active pane viewport in scene pixels: [w, h, 1/w, 1/h].
    viewport: [f32; 4],
    /// Up to 24 dynamic/world point lights: xyz world pos, w reach radius.
    lamp_pos: [[f32; 4]; MAX_LAMPS],
    /// Linear RGB intensity xyz, w unused.
    lamp_col: [[f32; 4]; MAX_LAMPS],
    flood_pos: [[f32; 4]; 8],
    flood_axis: [[f32; 4]; 8],
    mineral: [[f32; 4]; 8],
    work_vp: guns_models::affine::Mat4,
    work_params: [f32;4],
    light_bins: LightBins,
    spin: [f32;4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowPassU {
    light_vp: guns_models::affine::Mat4,
    ship_pos: [f32; 4],
    ship_att: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MeterUniforms {
    rects: [[f32; 4]; MAX_PANES],
    sun_uv: [[f32; 4]; MAX_PANES],
    trim: [f32; 4],
    meta: [f32; 4],
    display_rects: [[f32;4]; MAX_PANES],
}

struct Targets {
    display: (u32, u32),
    scene: (u32, u32),
    light: Target,
    depth: Target,
    seen: Target,
}

// Adjacent fixtures are built together. Coalesce consecutive visible runs
// so a view of the entire site still submits a single draw.
const SITE_INDICES: usize = 3 * 256;

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

impl GpuMesh {
    fn from_mesh<V: bytemuck::Pod>(gpu: &Gpu, label: &str, mesh: &Mesh<V>) -> GpuMesh {
        let vertices = buffer(gpu, label, wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&mesh.vertices));
        let indices = buffer(gpu, label, wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&mesh.indices));
        GpuMesh { vertices, indices, index_count: mesh.indices.len() as u32 }
    }

    fn triangles(&self) -> u32 {
        self.index_count / 3
    }
}

/// Persistent grow-only dynamic GPU buffer pair + reusable CPU staging vectors (zero per-frame GPU allocations).
#[derive(Default)]
struct DynamicBuffer {
    cpu: Mesh<PropVertex>,
    opaque_count: u32,
    vertices: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    v_cap: u64,
    i_cap: u64,
    index_count: u32,
}

impl DynamicBuffer {
    fn upload(&mut self, gpu: &Gpu, label: &str) {
        self.index_count = self.cpu.indices.len() as u32;
        if self.index_count == 0 {
            return;
        }
        let v_bytes: &[u8] = bytemuck::cast_slice(&self.cpu.vertices);
        let i_bytes: &[u8] = bytemuck::cast_slice(&self.cpu.indices);
        let v_need = (v_bytes.len() as u64).max(4);
        let i_need = (i_bytes.len() as u64).max(4);
        if self.vertices.is_none() || v_need > self.v_cap {
            let cap = v_need.next_power_of_two().max(16 * 1024);
            self.vertices = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: cap,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.v_cap = cap;
        }
        if self.indices.is_none() || i_need > self.i_cap {
            let cap = i_need.next_power_of_two().max(4 * 1024);
            self.indices = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: cap,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.i_cap = cap;
        }
        gpu.queue.write_buffer(self.vertices.as_ref().unwrap(), 0, v_bytes);
        gpu.queue.write_buffer(self.indices.as_ref().unwrap(), 0, i_bytes);
    }

    fn triangles(&self) -> u32 {
        self.index_count / 3
    }
}

pub struct Space {
    targets: Option<Targets>,
    pane_uniforms: [wgpu::Buffer; MAX_PANES],
    pane_groups: [wgpu::BindGroup; MAX_PANES],
    pane_dyn_mesh: [DynamicBuffer; MAX_PANES],
    shadow_size: u32,
    shadow_maps: [Target; 3],
    shadow_u: [wgpu::Buffer; 3],
    shadow_groups: [wgpu::BindGroup; 3],
    shadow_rock_pipe: wgpu::RenderPipeline,
    shadow_site_pipe: wgpu::RenderPipeline,
    shadow_prop_pipe: wgpu::RenderPipeline,
    shadow0_cache: Option<(u64, V3, V3)>,
    shadow1_cache: Option<(u64, V3)>,
    meter_layout: wgpu::BindGroupLayout,
    meter_buf: wgpu::Buffer,
    meter_u: wgpu::Buffer,
    meter_group: Option<wgpu::BindGroup>,
    meter_look_pipe: wgpu::ComputePipeline,
    meter_settle_pipe: wgpu::ComputePipeline,
    last_time: Option<f64>,
    last_eyes: [V3; MAX_PANES],
    last_panes: usize,
    finish_layout: wgpu::BindGroupLayout,
    finish_u: wgpu::Buffer,
    finish_group: Option<wgpu::BindGroup>,
    smooth: wgpu::Sampler,
    rock_pipe: wgpu::RenderPipeline,
    prop_pipe: wgpu::RenderPipeline,
    world_prop_pipe: wgpu::RenderPipeline,
    glass_pipe: wgpu::RenderPipeline,
    chip_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    star_pipe: wgpu::RenderPipeline,
    finish_pipe: wgpu::RenderPipeline,
    lod: Option<RockLod>,
    rock_ref: Option<Arc<dyn RockField>>,
    ship_mesh: GpuMesh,
    ship_bounds: Bounds,
    star_buf: wgpu::Buffer,
    star_count: u32,
    galactic: GalacticFrame,
    world_mesh: Option<GpuMesh>,
    site_batches: Vec<Bounds>,
    chip_mesh: Option<GpuMesh>,
    chip_instances: Option<wgpu::Buffer>,
    chips: Vec<(ChipInstance, Bounds)>,
    visible_chips: Vec<ChipInstance>,
    lamps: Vec<LampLight>,
    lamp_hostiles_scratch: Vec<(f64, usize)>,
    lamp_static_scratch: Vec<(f64, usize)>,
    cost: Cost,
    timing: FrameTiming,
    last_furnish_ms: f32,
}

impl Space {
    pub fn new(gpu: &Gpu, shown: wgpu::TextureFormat) -> Space {
        let device = &gpu.device;
        let module = gpu.shader("space", &[include_str!("shaders/space.wgsl")]);
        let eye_module = gpu.shader("space eye", &[include_str!("shaders/eye.wgsl"), include_str!("shaders/space_eye.wgsl")]);
        let finish_module = gpu.shader("space finish", &[include_str!("shaders/space_finish.wgsl")]);

        // Shadow maps: 2048 on Mac (detail > 0), 1024 on Apple TV / phone (matching Quality::TV in gpu.rs).
        let shadow_size = if gpu.quality.detail > 0 { 2048 } else { 1024 };
        let shadow_maps = [
            shadow_target(gpu, "space shadow 0", shadow_size),
            shadow_target(gpu, "space shadow 1", shadow_size),
            shadow_target(gpu, "mine floodlight", shadow_size/2),
        ];
        let shadow_samp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("space shadow cmp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let lattice = mineral_noise(gpu);
        let repeat = wgpu::AddressMode::Repeat;
        let filter = device.create_sampler(&wgpu::SamplerDescriptor {
            label:Some("rock lattice filter"),
            mag_filter:wgpu::FilterMode::Linear,min_filter:wgpu::FilterMode::Linear,
            address_mode_u:repeat,address_mode_v:repeat,address_mode_w:repeat,..Default::default()
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space frame"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding:4,visibility:wgpu::ShaderStages::FRAGMENT,count:None,
                    ty:wgpu::BindingType::Texture { sample_type:wgpu::TextureSampleType::Float { filterable:true },
                        view_dimension:wgpu::TextureViewDimension::D3,multisampled:false },
                },
                wgpu::BindGroupLayoutEntry {
                    binding:5,visibility:wgpu::ShaderStages::FRAGMENT,count:None,
                    ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                },
            ],
        });

        let make_pane_u = |i: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("space uniforms {i}")),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let pane_uniforms = [make_pane_u(0), make_pane_u(1), make_pane_u(2), make_pane_u(3)];
        let make_pane_g = |i: usize, buf: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("space frame {i}")),
                layout: &frame_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_maps[0].view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&shadow_maps[1].view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
                    wgpu::BindGroupEntry { binding:6,resource:wgpu::BindingResource::TextureView(&shadow_maps[2].view) },
                    wgpu::BindGroupEntry { binding:4,resource:wiring::seen(&lattice) },
                    wgpu::BindGroupEntry { binding:5,resource:wgpu::BindingResource::Sampler(&filter) },
                ],
            })
        };
        let pane_groups = [
            make_pane_g(0, &pane_uniforms[0]),
            make_pane_g(1, &pane_uniforms[1]),
            make_pane_g(2, &pane_uniforms[2]),
            make_pane_g(3, &pane_uniforms[3]),
        ];

        let shadow_layout = wiring::layout(device, "space shadow", wgpu::ShaderStages::VERTEX, &[Slot::Uniform]);
        let make_su = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size_of::<ShadowPassU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let shadow_u = [make_su("space shadow u0"), make_su("space shadow u1"),make_su("work shadow")];
        let shadow_groups = [
            wiring::group(device, "space shadow 0", &shadow_layout, &[shadow_u[0].as_entire_binding()]),
            wiring::group(device, "space shadow 1", &shadow_layout, &[shadow_u[1].as_entire_binding()]),
            wiring::group(device, "work shadow", &shadow_layout, &[shadow_u[2].as_entire_binding()]),
        ];

        let rock_vbuf = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<RockVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x3, 3 => Float32],
        })];
        let prop_vbuf = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<PropVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4],
        })];

        let shadow_rock_pipe = shadow_pipeline(device, "space shadow rock", &shadow_layout, &module, "vs_shadow_rock", &rock_vbuf);
        let shadow_site_pipe = shadow_pipeline(device, "mine site", &shadow_layout, &module, "vs_shadow_site", &prop_vbuf);
        let shadow_prop_pipe = shadow_pipeline(device, "space shadow prop", &shadow_layout, &module, "vs_shadow_prop", &prop_vbuf);

        let meter_layout = wiring::layout(
            device,
            "space meter",
            wgpu::ShaderStages::COMPUTE,
            &[Slot::Flat, Slot::Sampler, Slot::Uniform, Slot::Storage],
        );
        let init_meters: [[u32; 4]; MAX_PANES] = [[0, 0, 0, 1.0_f32.to_bits()]; MAX_PANES];
        let meter_buf = buffer(
            gpu,
            "space meters",
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE,
            bytemuck::cast_slice(&init_meters),
        );
        let meter_u = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("space meter u"),
            size: size_of::<MeterUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let meter_look_pipe = wiring::compute(device, "space look", &eye_module, "space_look", &[&meter_layout]);
        let meter_settle_pipe = wiring::compute(device, "space settle", &eye_module, "space_settle", &[&meter_layout]);

        let finish_layout = wiring::layout(
            device,
            "space finish",
            wgpu::ShaderStages::FRAGMENT,
            &[Slot::Flat, Slot::Sampler, Slot::Uniform, Slot::Uniform, Slot::Uniform],
        );
        let finish_u = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("space finish u"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("space smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let rock_pipe = make_pipeline(device, "space rock", &frame_layout, &module, "vs_rock", "fs_rock", &rock_vbuf, gpu.quality.samples);
        let prop_pipe = make_pipeline(device, "space prop", &frame_layout, &module, "vs_prop", "fs_prop", &prop_vbuf, gpu.quality.samples);
        let glass_pipe = make_pipeline(device, "pressure glass", &frame_layout, &module, "vs_world_prop", "fs_glass", &prop_vbuf, gpu.quality.samples);
        let world_prop_pipe = make_pipeline(device, "space world prop", &frame_layout, &module, "vs_world_prop", "fs_world_prop", &prop_vbuf, gpu.quality.samples);
        let chip_vbuf = [
            prop_vbuf[0].clone(),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<ChipInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4],
            }),
        ];
        let chip_pipe = make_pipeline(device, "space chips", &frame_layout, &module, "vs_chip", "fs_world_prop", &chip_vbuf, gpu.quality.samples);
        let sky_pipe = sky_pipeline(device, &frame_layout, &module, gpu.quality.samples);
        let star_pipe = star_pipeline(device, &frame_layout, &module, gpu.quality.samples);
        let finish_pipe = finish_pipeline(device, &finish_layout, &finish_module, shown);
        let ship = build_ship();
        let ship_mesh = GpuMesh::from_mesh(gpu, "space ship", &ship);
        let ship_bounds = Bounds::of(ship.vertices.iter().map(|v| v.pos));
        let star_data = catalogue_stars();
        let star_count = star_data.len() as u32;
        let star_buf = buffer(gpu, "space stars", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&star_data));
        let galactic = galactic_frame();

        Space {
            targets: None,
            pane_uniforms,
            pane_groups,
            pane_dyn_mesh: std::array::from_fn(|_| DynamicBuffer::default()),
            shadow_size,
            shadow_maps,
            shadow_u,
            shadow_groups,
            shadow_rock_pipe,
            shadow_site_pipe,
            shadow_prop_pipe,
            shadow0_cache: None,
            shadow1_cache: None,
            meter_layout,
            meter_buf,
            meter_u,
            meter_group: None,
            meter_look_pipe,
            meter_settle_pipe,
            last_time: None,
            last_eyes: [V3::ZERO; MAX_PANES],
            last_panes: 0,
            finish_layout,
            finish_u,
            finish_group: None,
            smooth,
            rock_pipe,
            prop_pipe,
            world_prop_pipe,
            glass_pipe,
            chip_pipe,
            sky_pipe,
            star_pipe,
            finish_pipe,
            lod: None,
            rock_ref: None,
            ship_mesh,
            ship_bounds,
            star_buf,
            star_count,
            galactic,
            world_mesh: None,
            site_batches: Vec::new(),
            chip_mesh: None,
            chip_instances: None,
            chips: Vec::new(),
            visible_chips: Vec::new(),
            lamps: Vec::new(),
            lamp_hostiles_scratch: Vec::with_capacity(16),
            lamp_static_scratch: Vec::with_capacity(64),
            cost: Cost::default(),
            timing: FrameTiming::default(),
            last_furnish_ms: 0.0,
        }
    }

    /// Hand the rock field to the background LOD mesher once per rock instance, and build tunnel lamps, arches, cavern rigs & chips.
    pub fn furnish(&mut self, gpu: &Gpu, rock: Arc<dyn RockField>) {
        // A restored survey can share the seed but have different cuts. Retire the old workers and meshes.
        if self.rock_ref.as_ref().is_some_and(|active| Arc::ptr_eq(active, &rock)) {
            return;
        }
        let t0 = std::time::Instant::now();
        let props = build_world_props(rock.as_ref());
        self.site_batches = props.mesh.indices.chunks(SITE_INDICES).map(|batch| {
            Bounds::of(batch.iter().map(|&i| props.mesh.vertices[i as usize].pos))
        }).collect();
        self.world_mesh = (!props.mesh.indices.is_empty()).then(|| GpuMesh::from_mesh(gpu, "space world props", &props.mesh));
        self.chip_mesh = (!props.chip_mesh.indices.is_empty()).then(|| GpuMesh::from_mesh(gpu, "space chip mesh", &props.chip_mesh));
        // Account for every possible orientation and the full sinusoidal drift
        // in vs_chip. Never cull by the unmoving seed point alone.
        let radius = props.chip_mesh.vertices.iter().map(|v| {
            let [x,y,z] = v.pos;
            (x*x+y*y+z*z).sqrt()
        }).fold(0.0_f32, f32::max);
        self.chips = props.chips.into_iter().map(|chip| {
            let corners = [-1.,1.].map(|sign| std::array::from_fn(|i|
                chip.base_pos[i] + sign * (chip.drift[i].abs()*8.0 + radius*chip.base_pos[3])));
            (chip, Bounds::of(corners.into_iter()))
        }).collect();
        let capacity = self.chips.len() * MAX_PANES;
        self.visible_chips = Vec::with_capacity(capacity);
        self.chip_instances = (capacity > 0).then(|| gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("visible chips by pane"),
            size: (capacity * size_of::<ChipInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        self.lamps = props.lamps;
        // Mac quality (detail > 0) gets level-6 (4 m) detail up to 400k triangles; Apple TV gets level-5 (8 m) under 150k.
        let high_detail = gpu.quality.detail > 0;
        self.last_time = None;
        self.rock_ref = Some(Arc::clone(&rock));
        self.lod = Some(RockLod::new(rock, high_detail));
        self.shadow0_cache = None;
        self.shadow1_cache = None;
        self.last_furnish_ms = t0.elapsed().as_secs_f32() * 1e3;
    }

    /// Wait for the background worker threads to finish all LOD chunks around `eye` (offline picture tool only).
    pub fn settle_lod(&mut self, gpu: &Gpu, eye: V3) {
        self.settle_lod_many(gpu, &[eye]);
    }

    /// Wait for all LOD chunks around every eye in split-screen (offline picture tool only).
    pub fn settle_lod_many(&mut self, gpu: &Gpu, eyes: &[V3]) {
        if let Some(rock) = &self.rock_ref {
            let dirty = rock.drain_dirty_boxes();
            if let Some(lod) = &mut self.lod {
                lod.invalidate_boxes(&dirty);
            }
        }
        if let Some(lod) = &mut self.lod {
            lod.settle_many(gpu, eyes);
        }
    }

    pub fn cost(&self) -> Cost {
        self.cost
    }

    pub fn timing(&self) -> FrameTiming {
        self.timing
    }

    pub fn scene(&self) -> (u32, u32) {
        self.targets.as_ref().map_or((0, 0), |t| t.scene)
    }

    pub fn draw(&mut self, gpu: &Gpu, view: &SpaceView, display: (u32, u32), output: &wgpu::TextureView) {
        self.draw_panes(gpu, std::slice::from_ref(view), display, output);
    }

    pub fn draw_panes(&mut self, gpu: &Gpu, views: &[SpaceView], display: (u32, u32), output: &wgpu::TextureView) {
        if views.is_empty() {
            return;
        }
        let n_panes = views.len().min(MAX_PANES);
        let views = &views[..n_panes];
        self.fit(gpu, display);
        let Some(t) = &self.targets else { return };
        let rects = cut(display, n_panes);
        let scale_x = f64::from(t.scene.0) / f64::from(display.0.max(1));
        let scale_y = f64::from(t.scene.1) / f64::from(display.1.max(1));

        let v4 = |v: V3, w: f32| [v.x as f32, v.y as f32, v.z as f32, w];
        let mut eyes = [V3::ZERO; MAX_PANES];
        let mut mid_eye = V3::ZERO;
        let mut any_sun = false;
        for (i, v) in views.iter().enumerate() {
            eyes[i] = v.camera.eye;
            mid_eye += v.camera.eye;
            any_sun |= v.sun_needed;
        }
        let eyes = &eyes[..n_panes];
        mid_eye *= 1.0 / n_panes as f64;
        let sun = views[0].sun.unit();
        let focus0 = if n_panes == 1 {
            views[0].camera.eye + views[0].camera.att.forward() * 140.0
        } else {
            mid_eye
        };
        // Sampling and depth rendering must use the same origin even on a
        // cache hit. The near cascade has ample margin for a 40 m dead band.
        let focus0 = shadow_focus(focus0,sun,self.shadow0_cache);
        let shadow0 = ortho_shadow(focus0, sun, 520.0, 2_800.0);
        let shadow1 = ortho_shadow(V3::ZERO, sun, 2_200.0, 3_200.0);
        let q = views[0].moored.1;
        let ship_world = v4(views[0].moored.0, 0.0);
        let ship_att = [q.x as f32, q.y as f32, q.z as f32, q.w as f32];

        let seed_f = self.rock_ref.as_ref().map_or(1.0, |l| ((l.seed().wrapping_mul(2654435761) & 0xffff) as f32) * 0.013 + 1.0);
        let max_alarm = views.iter().map(|v| v.alarm).fold(0.0_f32, f32::max);
        let time_now = views[0].time as f32;
        gpu.queue.write_buffer(&self.finish_u, 0, bytemuck::bytes_of(&[1.0_f32, max_alarm, time_now, n_panes as f32]));

        let dt = self.last_time.map_or(-1.0, |last| views[0].time - last);
        let jumped = n_panes != self.last_panes
            || (0..n_panes).any(|i| (views[i].camera.eye - self.last_eyes[i]).length_sq() > 25.0 * 25.0);
        let since = if !jumped && (1e-5..0.5).contains(&dt) { dt as f32 } else { -1.0 };
        self.last_time = Some(views[0].time);
        self.last_panes = n_panes;
        self.last_eyes[..n_panes].copy_from_slice(eyes);

        // Drain any live rock carvings and queue overlapping octree chunks for seamless background re-meshing.
        let t_lod = std::time::Instant::now();
        if let Some(rock) = &self.rock_ref {
            let dirty = rock.drain_dirty_boxes();
            if !dirty.is_empty()
                && let Some(lod) = &mut self.lod
            {
                lod.invalidate_boxes(&dirty);
            }
        }
        // Non-blocking LOD update spread smoothly across frames (up to 3 chunks or 1.4 ms per frame).
        let uploads = self.lod.as_mut().map_or(0, |lod| lod.update_many(gpu, eyes, 3, 1.4)) as u32;
        let lod_ms = t_lod.elapsed().as_secs_f32() * 1e3;
        let lod_gen = self.lod.as_ref().map_or(0, RockLod::generation);

        let need_shadow0 = any_sun
            && self
                .shadow0_cache
                .is_none_or(|(g, f, s)| g != lod_gen || f != focus0 || s != sun);
        let need_shadow1 = any_sun
            && (n_panes == 1 || self.shadow1_cache.is_none())
            && self.shadow1_cache.is_none_or(|(g, s)| g != lod_gen || s != sun);
        if need_shadow0 {
            let su = ShadowPassU { light_vp: shadow0, ship_pos: ship_world, ship_att };
            gpu.queue.write_buffer(&self.shadow_u[0], 0, bytemuck::bytes_of(&su));
            self.shadow0_cache = Some((lod_gen, focus0, sun));
        }
        if need_shadow1 {
            let su = ShadowPassU { light_vp: shadow1, ship_pos: ship_world, ship_att };
            gpu.queue.write_buffer(&self.shadow_u[1], 0, bytemuck::bytes_of(&su));
            self.shadow1_cache = Some((lod_gen, sun));
        }
        let inv_shadow = 1.0 / self.shadow_size as f32;
        let mut work = None;

        // Precompute per-pane uniforms and dynamic meshes into persistent buffer slots before encoding.
        let t_dyn = std::time::Instant::now();
        self.visible_chips.clear();
        let mut chip_end = [0u32; MAX_PANES + 1];
        let mut pane_vp = [guns_models::affine::Mat4::default(); MAX_PANES];
        let mut pane_rects = [[0u32; 4]; MAX_PANES];
        let mut pane_fov_y = [0.0_f64; MAX_PANES];
        for (i, view) in views.iter().enumerate() {
            let c = &view.camera;
            let rect = rects[i];
            let sx = ((f64::from(rect[0]) * scale_x).floor() as u32).min(t.scene.0.saturating_sub(1));
            let sy = ((f64::from(rect[1]) * scale_y).floor() as u32).min(t.scene.1.saturating_sub(1));
            let sw = ((f64::from(rect[2]) * scale_x).round() as u32).max(1).min(t.scene.0 - sx);
            let sh = ((f64::from(rect[3]) * scale_y).round() as u32).max(1).min(t.scene.1 - sy);
            pane_rects[i] = [sx, sy, sw, sh];
            let aspect = f64::from(rect[2]) / f64::from(rect[3].max(1));
            let eff_fov_y = if n_panes > 1 && aspect < 1.15 {
                (2.0 * ((c.fov_y * 0.5).tan() * (1.15 / aspect).sqrt()).atan()).min(1.52)
            } else {
                c.fov_y
            };
            pane_fov_y[i] = eff_fov_y;
            let pane_cam = Camera { fov_y: eff_fov_y, ..*c };
            let ship_rel = view.moored.0 - c.eye;
            let pq = view.moored.1;
            let ty = (pane_cam.fov_y * 0.5).tan();
            let tx = ty * aspect;
            let vp = pane_cam.view_proj(aspect);
            pane_vp[i] = vp;
            let planes = Planes::new(&vp);
            self.visible_chips.extend(self.chips.iter().filter_map(|(chip, bounds)|
                planes.sees(c.eye, bounds).then_some(*chip)));
            chip_end[i+1] = self.visible_chips.len() as u32;

            build_dynamic_mesh_into(view, &mut self.pane_dyn_mesh[i].cpu, tx, ty, gpu.quality.detail > 0, n_panes > 1);
            let mut flood_pos = [[0.; 4]; 8];
            let mut flood_axis = [[0.; 4]; 8];
            let mut dip = 0.0_f64;
            if let Some(rock) = &self.rock_ref && let Some(nodes) = rock.works() {
                let (origin, normal) = rock.mouth();
                let front = (nodes[3]-origin).reject(normal).unit();
                let side = normal.cross(front);
                let yard = |x, y, z| origin + side*x + front*y + normal*z;
                let gallery = nodes[3];
                let jobs = [
                    (yard(-67.,-50.,21.),yard(-30.,-41.,0.)),
                    (yard(67.,-50.,21.),yard(30.,-41.,0.)),
                    (yard(-70.,52.,46.),yard(-102.,84.,0.)),
                    (yard(75.,58.,34.),yard(110.,83.,0.)),
                    (gallery-side*26.+normal*24., gallery+front*44.-normal*19.),
                    (gallery+side*22.-normal*21., gallery-side*22.-front*21.+normal*38.),
                ];
                // Approach from the yard. Each surveyor grazes the face from one side,
                // leaving relief readable against the pilot's near-axial headlamps.
                let survey = rock.orbital_sites().into_iter().flat_map(|sites| {
                    [0,2].map(move |idx| {
                        let (centre,radius) = sites[idx];
                        let flank = if idx == 0 { side } else { -side };
                        let outward = (flank*0.97-front*0.54+normal*0.39).unit();
                        (centre+outward*(radius*1.42+32.),centre-front*(radius*0.71)+flank*(radius*0.52))
                    })
                });
                for (k,(anchor,aim)) in jobs.into_iter().chain(survey).enumerate() {
                    let t = view.time * 0.19 + k as f64*2.73;
                    let pos = anchor + side*(t.cos()*3.5) + front*((t*0.8).sin()*2.2) + normal*((t*1.4).sin()*1.2);
                    if (pos-c.eye).length_sq() > 850.*850. { continue; }
                    let axis = (aim + side*((t*0.8).sin()*2.0) - pos).unit();
                    let high = gpu.quality.detail > 0;
                    let range = (pos-c.eye).length();
                    if range < 550. {
                        light_tender(&mut self.pane_dyn_mesh[i].cpu,pos,axis,normal,high && range<175.,view.time+k as f64*0.37);
                    }
                    let (reach,power) = match k {
                        0..=1 => (100.,58000.),
                        2..=3 => (128.,21500.),
                        4..=5 => (112.,29000.),
                        _ => (148.,51000.),
                    };
                    // Reduce headlamp glare when looking into a staffed cut.
                    // Full output returns when looking away or leaving the patch.
                    let offset = aim-c.eye;
                    let distance = offset.length();
                    let facing = (offset.dot(c.att.forward())/distance.max(0.1)+0.45).clamp(0.,1.);
                    let nearby = ((58.-distance)/34.).clamp(0.,1.);
                    dip = dip.max(facing*nearby);
                    flood_pos[k] = v4(pos + axis*1.6, reach);
                    flood_axis[k] = v4(axis, power*((850.-range)/180.).clamp(0.,1.) as f32);
                }
            }
            let batch = &mut self.pane_dyn_mesh[i];
            batch.opaque_count = batch.cpu.indices.len() as u32;
            for pod in &view.pods {
                vehicles::glazing(&mut batch.cpu,pod,c.eye);
            }
            batch.upload(gpu, &format!("space dyn {i}"));

            let (lamp_pos, lamp_col, lamp_count) = collect_lamps(
                view,
                &self.lamps,
                &mut self.lamp_hostiles_scratch,
                &mut self.lamp_static_scratch,
            );
            // Fixed bearing over the crater. Pack it into the spare components of the sky basis.
            let (giant,spin) = self.rock_ref.as_ref().and_then(|rock| {
                let (m,n) = rock.mouth();
                let a = rock.works()?;
                let f = (a[3]-m).reject(n).unit();
                let axis = (n+n.cross(f)*0.26-f*0.44).unit();
                Some((view.planet.unit_or((f+n*0.14).unit()).to_f32(),v4(axis,0.)))
            }).unwrap_or_default();
            let mut mineral = [[0.;4]; 8];
            for (slot, vein) in mineral.iter_mut().zip(view.veins.iter().filter(|v| (v.pos-c.eye).length_sq()<260.*260.)) {
                *slot = v4(vein.pos, f32::from(vein.kind)+1.);
            }
            let gn = self.galactic.north;
            let gc = self.galactic.centre;
            let ge = self.galactic.east;
            if i == 0 {
                work = WorkShadow::nearest(c.eye,&flood_pos,&flood_axis);
                if let Some(spot) = work {
                    let su = ShadowPassU { light_vp:spot.projection(), ship_pos:ship_world, ship_att };
                    gpu.queue.write_buffer(&self.shadow_u[2],0,bytemuck::bytes_of(&su));
                }
            }
            let u = Uniforms {
                view_proj: vp,
                eye: v4(c.eye, view.time as f32),
                sun: v4(view.sun.unit(), view.exposure),
                right: v4(c.att.right(), 0.0),
                up: v4(c.att.up(), 0.0),
                forward: v4(c.att.forward(), 0.0),
                ship_pos: v4(ship_rel, if gpu.quality.detail > 0 { 1.0 } else { 0.0 }),
                ship_att: [pq.x as f32, pq.y as f32, pq.z as f32, pq.w as f32],
                shadow0,
                shadow1,
                shadow_origin0: v4(focus0, 520.0),
                shadow_origin1: v4(V3::ZERO, 2_200.0),
                jets0: [view.jets[0], view.jets[1], view.jets[2], view.jets[3]],
                jets1: [
                    view.jets[4],
                    view.jets[5],
                    view.jets.iter().copied().sum::<f32>().clamp(0.0, 2.0),
                    if view.sun_needed { inv_shadow } else { 0.0 },
                ],
                lens: [tx as f32, ty as f32, seed_f, lamp_count as f32],
                gal_n: [gn[0], gn[1], gn[2], giant[0]],
                gal_c: [gc[0], gc[1], gc[2], giant[1]],
                gal_e: [ge[0], ge[1], ge[2], giant[2]],
                viewport: [sw as f32, sh as f32, 1.0 / sw as f32, 1.0 / sh as f32],
                lamp_pos,
                lamp_col,
                spin,
                light_bins: light_bins(c.eye.to_f32(),&flood_pos,&lamp_pos,&mineral),
                flood_pos,
                flood_axis,
                mineral,
                work_vp: work.map(WorkShadow::projection).unwrap_or_default(),
                work_params: [work.map_or(-1.,|s| s.lamp as f32),work.map_or(0.,|s| s.weight),
                              2.*inv_shadow, (1.-0.84*dip*dip*(3.-2.*dip)) as f32],
            };
            gpu.queue.write_buffer(&self.pane_uniforms[i], 0, bytemuck::bytes_of(&u));
        }
        let inv_scene_w = 1.0 / t.scene.0.max(1) as f32;
        let inv_scene_h = 1.0 / t.scene.1.max(1) as f32;
        let mut meter_rects = [[0.0_f32; 4]; MAX_PANES];
        let mut meter_sun_uv = [[0.0_f32; 4]; MAX_PANES];
        let mut meter_trim = [1.0_f32; 4];
        if let Some(inst) = &self.chip_instances && !self.visible_chips.is_empty() {
            gpu.queue.write_buffer(inst, 0, bytemuck::cast_slice(&self.visible_chips));
        }
        for i in 0..n_panes {
            let [sx, sy, sw, sh] = pane_rects[i];
            let r = [sx as f32 * inv_scene_w, sy as f32 * inv_scene_h, sw as f32 * inv_scene_w, sh as f32 * inv_scene_h];
            meter_rects[i] = r;
            meter_trim[i] = views[i].exposure.max(0.05);
            if views[i].sun_needed {
                let c = &views[i].camera;
                let sdir = views[i].sun.unit();
                let cz = sdir.dot(c.att.forward());
                if cz > 0.05 {
                    let aspect = f64::from(rects[i][2]) / f64::from(rects[i][3].max(1));
                    let ty = (pane_fov_y[i] * 0.5).tan();
                    let tx = ty * aspect;
                    let ndc_x = sdir.dot(c.att.right()) / (cz * tx);
                    let ndc_y = sdir.dot(c.att.up()) / (cz * ty);
                    if ndc_x.abs() <= 0.99 && ndc_y.abs() <= 0.99 {
                        let lu = (ndc_x * 0.5 + 0.5) as f32;
                        let lv = (0.5 - ndc_y * 0.5) as f32;
                        let dist = (((lu - 0.5) * 1.6).powi(2) + ((lv - 0.5) * 1.2).powi(2)).sqrt();
                        let w = (1.0 - ((dist - 0.15) / 0.85).clamp(0.0, 1.0)) * 0.75 + 0.25;
                        meter_sun_uv[i] = [r[0] + lu * r[2], r[1] + lv * r[3], w, 0.0];
                    }
                }
            }
        }
        // Keep the display cut exact. Rounding a scaled render target back up
        // cannot recover the width of the separator (especially on tvOS).
        let mut display_rects=[[0.;4];MAX_PANES];
        for (out,rect) in display_rects.iter_mut().zip(&rects) {
            *out=rect.map(|x| x as f32);
        }
        let mu = MeterUniforms { rects: meter_rects, sun_uv: meter_sun_uv, trim: meter_trim,
            meta: [since, n_panes as f32, 0.0, 0.0], display_rects };
        gpu.queue.write_buffer(&self.meter_u, 0, bytemuck::bytes_of(&mu));
        let dyn_ms = t_dyn.elapsed().as_secs_f32() * 1e3;

        let t_enc = std::time::Instant::now();
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("space") });
        let mut cost = Cost::default();

        // Render shadow cascades only when sunlight is reachable and the cascade is dirty.
        for (k, dirty) in [(0usize, need_shadow0), (1usize, need_shadow1), (2usize, work.is_some())] {
            if !dirty {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(["space shadow 0","space shadow 1","work shadow"][k]),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_maps[k].view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.shadow_groups[k], &[]);
            pass.set_pipeline(&self.shadow_rock_pipe);
            if let Some(lod) = &self.lod {
                for chunk in lod.all_visible() {
                    if chunk.index_count == 0 {
                        continue;
                    }
                    if k == 2 && !work.is_some_and(|s| s.contains(chunk.center,chunk.radius)) {
                        continue;
                    }
                    if k == 0 && (chunk.center - focus0).length() > 520.0 * 1.6 + chunk.radius {
                        continue;
                    }
                    pass.set_vertex_buffer(0, chunk.vertices.slice(..));
                    pass.set_index_buffer(chunk.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..chunk.index_count, 0, 0..1);
                    cost.calls += 1;
                }
            }
            if let Some(site) = &self.world_mesh {
                pass.set_pipeline(&self.shadow_site_pipe);
                pass.set_vertex_buffer(0, site.vertices.slice(..));
                pass.set_index_buffer(site.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..site.index_count, 0, 0..1);
                cost.calls += 1;
            }
            if self.ship_mesh.index_count > 0 {
                pass.set_pipeline(&self.shadow_prop_pipe);
                pass.set_vertex_buffer(0, self.ship_mesh.vertices.slice(..));
                pass.set_index_buffer(self.ship_mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.ship_mesh.index_count, 0, 0..1);
                cost.calls += 1;
            }
            cost.passes += 1;
        }
        let shadow_calls = cost.calls;

        // Single unified render pass across all 1–4 disjoint split-screen viewports so MSAA stays memoryless in tile RAM.
        let smooth = gpu.quality.samples > 1;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("space scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.light.view,
                    resolve_target: if smooth { Some(&t.seen.view) } else { None },
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: if smooth { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth.view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(DEPTH_CLEAR), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            for (i, view) in views.iter().enumerate() {
                let [sx, sy, sw, sh] = pane_rects[i];

                pass.set_viewport(sx as f32, sy as f32, sw as f32, sh as f32, 0.0, 1.0);
                pass.set_scissor_rect(sx, sy, sw, sh);
                pass.set_bind_group(0, &self.pane_groups[i], &[]);

                let planes = Planes::new(&pane_vp[i]);
                pass.set_pipeline(&self.rock_pipe);
                if let Some(lod) = &self.lod {
                    for chunk in lod.chunks(view.camera.eye, &pane_vp[i]) {
                        if chunk.index_count == 0 {
                            continue;
                        }
                        pass.set_vertex_buffer(0, chunk.vertices.slice(..));
                        pass.set_index_buffer(chunk.indices.slice(..), wgpu::IndexFormat::Uint32);
                        chunk.draw_ranges(&planes, view.camera.eye, |range| {
                            cost.triangles += (range.end - range.start) / 3;
                            cost.calls += 1;
                            pass.draw_indexed(range, 0, 0..1);
                        });
                    }
                }
                let (origin, rotation) = view.moored;
                let local = Camera {
                    eye: rotation.unrotate(view.camera.eye-origin),
                    att: rotation.conjugate() * view.camera.att,
                    fov_y: pane_fov_y[i],
                    near: view.camera.near,
                };
                let aspect = f64::from(rects[i][2]) / f64::from(rects[i][3].max(1));
                if Planes::new(&local.view_proj(aspect)).sees(local.eye, &self.ship_bounds) {
                    pass.set_pipeline(&self.prop_pipe);
                    pass.set_vertex_buffer(0, self.ship_mesh.vertices.slice(..));
                    pass.set_index_buffer(self.ship_mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..self.ship_mesh.index_count, 0, 0..1);
                    cost.triangles += self.ship_mesh.triangles();
                    cost.calls += 1;
                }
                if let Some(world) = &self.world_mesh {
                    pass.set_pipeline(&self.world_prop_pipe);
                    pass.set_vertex_buffer(0, world.vertices.slice(..));
                    pass.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
                    planes.ranges(view.camera.eye, &self.site_batches, SITE_INDICES, world.index_count, |range| {
                        cost.triangles += (range.end - range.start) / 3;
                        cost.calls += 1;
                        pass.draw_indexed(range, 0, 0..1);
                    });
                }
                if let (Some(chip), Some(inst)) = (&self.chip_mesh, &self.chip_instances)
                    && chip_end[i+1] > chip_end[i]
                {
                    pass.set_pipeline(&self.chip_pipe);
                    pass.set_vertex_buffer(0, chip.vertices.slice(..));
                    pass.set_vertex_buffer(1, inst.slice(..));
                    pass.set_index_buffer(chip.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..chip.index_count, 0, chip_end[i]..chip_end[i+1]);
                    cost.triangles += chip.triangles() * (chip_end[i+1]-chip_end[i]);
                    cost.calls += 1;
                }
                let dyn_m = &self.pane_dyn_mesh[i];
                if dyn_m.index_count > 0
                    && let (Some(vb), Some(ib)) = (&dyn_m.vertices, &dyn_m.indices)
                {
                    pass.set_pipeline(&self.world_prop_pipe);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..dyn_m.opaque_count, 0, 0..1);
                    cost.triangles += dyn_m.triangles();
                    cost.calls += 1;
                }
                // Milky Way galactic band and the Sun behind all solid geometry (reversed-Z depth == 0),
                // followed by instanced Yale BSC5 stars additively blended with Nyquist-filtered sub-pixel PSFs.
                pass.set_pipeline(&self.sky_pipe);
                pass.draw(0..3, 0..1);
                cost.triangles += 1;
                cost.calls += 1;

                if self.star_count > 0 {
                    pass.set_pipeline(&self.star_pipe);
                    pass.set_vertex_buffer(0, self.star_buf.slice(..));
                    pass.draw(0..3, 0..self.star_count);
                    cost.triangles += self.star_count;
                    cost.calls += 1;
                }

                if dyn_m.opaque_count < dyn_m.index_count
                    && let (Some(vb), Some(ib)) = (&dyn_m.vertices, &dyn_m.indices)
                {
                    pass.set_pipeline(&self.glass_pipe);
                    pass.set_vertex_buffer(0, vb.slice(..));
                    pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(dyn_m.opaque_count..dyn_m.index_count, 0, 0..1);
                    cost.calls += 1;
                }
                cost.texture_reads += if view.sun_needed { 8 } else { 0 };
                cost.pixels += u64::from(sw) * u64::from(sh);
            }
            cost.passes += 1;
        }

        let meter_group = self.meter_group.as_ref().expect("made with targets");
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("space eye"), ..Default::default() });
            pass.set_bind_group(0, meter_group, &[]);
            pass.set_pipeline(&self.meter_look_pipe);
            pass.dispatch_workgroups(5, 3, n_panes as u32);
            pass.set_pipeline(&self.meter_settle_pipe);
            pass.dispatch_workgroups(n_panes as u32, 1, 1);
        }

        let group = self.finish_group.as_ref().expect("made with targets");
        wiring::cover(&mut encoder, "space finish", &self.finish_pipe, &[group], &[output]);
        cost.triangles += 1;
        cost.calls += 1;
        cost.passes += 1;
        cost.texture_reads += 13;

        gpu.queue.submit([encoder.finish()]);
        let encode_ms = t_enc.elapsed().as_secs_f32() * 1e3;
        let furnish_ms = std::mem::take(&mut self.last_furnish_ms);
        self.timing = FrameTiming {
            lod_ms,
            dyn_ms,
            encode_ms,
            furnish_ms,
            uploads,
            chunks: self.lod.as_ref().map_or(0, |l| l.visible_count() as u32),
            shadow_calls,
        };
        self.cost = cost;
    }

    fn fit(&mut self, gpu: &Gpu, display: (u32, u32)) {
        // Start at native pixels through 1080p on Mac. Preserve the engine's adaptive scale under load.
        let mut share = f64::from(gpu.quality.scale);
        if gpu.quality.detail > 0 && !gpu.quality.upscaler {
            let ceiling = (2160. / f64::from(display.0.max(1))).clamp(0.65, 1.);
            share = (share / f64::from(crate::Quality::MAC.scale)).min(1.) * ceiling;
        }
        let shrink = |n: u32| (f64::from(n.max(1)) * share).round().max(1.0) as u32;
        let scene = (shrink(display.0), shrink(display.1));
        if self.targets.as_ref().is_some_and(|t| t.display == display && t.scene == scene) {
            return;
        }
        // Single unified render pass across all panes lets the 4x MSAA target stay memoryless in Metal tile RAM.
        let light = gpu.target("space light", scene, HDR_FORMAT, gpu.quality.samples);
        let depth = gpu.target("space depth", scene, DEPTH_FORMAT, gpu.quality.samples);
        let seen = gpu.target("space seen", scene, HDR_FORMAT, 1);
        let shown = if gpu.quality.samples > 1 { &seen.view } else { &light.view };
        self.meter_group = Some(wiring::group(
            &gpu.device,
            "space meter",
            &self.meter_layout,
            &[
                wiring::seen(shown),
                wgpu::BindingResource::Sampler(&self.smooth),
                self.meter_u.as_entire_binding(),
                self.meter_buf.as_entire_binding(),
            ],
        ));
        self.finish_group = Some(wiring::group(
            &gpu.device,
            "space finish",
            &self.finish_layout,
            &[
                wiring::seen(shown),
                wgpu::BindingResource::Sampler(&self.smooth),
                self.finish_u.as_entire_binding(),
                self.meter_buf.as_entire_binding(),
                self.meter_u.as_entire_binding(),
            ],
        ));
        self.targets = Some(Targets { display, scene, light, depth, seen });
    }
}

// Per-pane broad phase. Intersect three 1D masks to find every light
// whose box can cover a fragment. Edge bins extend to infinity, so even
// orbital views keep distant targets. The shader still checks the sphere.
type LightBins = [[u32;4];64];

fn light_bin(relative:f32) -> usize {
    (relative * (1./16.) + 32.).clamp(0.,63.) as usize
}

fn light_bins(eye:[f32;3], flood:&[[f32;4];8], lamps:&[[f32;4];MAX_LAMPS], ore:&[[f32;4];8]) -> LightBins {
    let mut bins = [[0u32;4];64];
    let mut mark = |p:[f32;4], bit:usize, mineral:bool| {
        if p[3]<=0. { return; }
        // Include a rounding margin around the shader's r² < 180 ore
        // test and the lights' exact distances at world coordinates.
        let radius = if mineral { 13.5 } else { p[3]+0.01 };
        for axis in 0..3 {
            let delta = p[axis]-eye[axis];
            let span = light_bin(delta-radius)..=light_bin(delta+radius);
            let (lane,shift) = if mineral { (3,8*axis+bit) } else { (axis,bit) };
            for row in &mut bins[span] {
                row[lane] |= 1u32<<shift;
            }
        }
    };
    for (i,&p) in flood.iter().chain(lamps).enumerate() { mark(p,i,false); }
    for (i,&p) in ore.iter().enumerate() { mark(p,i,true); }
    bins
}

#[test]
fn local_light_masks_conserve_all_contributors() {
    let eye = [1080.25,-879.5,12.];
    let mut flood = [[0.;4];8];
    let mut lamps = [[0.;4];MAX_LAMPS];
    let mut ore = [[0.;4];8];
    for (i,l) in flood.iter_mut().chain(&mut lamps).enumerate() {
        let j = i as f32;
        *l = [eye[0]+16.*(j-17.),eye[1]-40.*j,eye[2]+j*32.,4.+j*3.];
    }
    for (i,v) in ore.iter_mut().enumerate() {
        *v = [eye[0]+i as f32*16.,eye[1]-17.,eye[2]+900.,1.];
    }
    let bins = light_bins(eye,&flood,&lamps,&ore);
    let candidates = |at:[f32;3]| {
        let [a,b,c] = [0,1,2].map(|k| bins[light_bin(at[k]-eye[k])]);
        (a[0]&b[1]&c[2],a[3]&(b[3]>>8)&(c[3]>>16)&255)
    };
    for (i,&[x,y,z,r]) in flood.iter().chain(&lamps).enumerate() {
        for offset in [-r,0.,r] {
            for at in [[x+offset,y,z],[x,y+offset,z],[x,y,z+offset]] {
                assert_ne!(candidates(at).0 & (1<<i),0);
            }
        }
    }
    for (i,&[x,y,z,_]) in ore.iter().enumerate() {
        assert_ne!(candidates([x-13.42,y,z]).1 & (1<<i),0);
        assert_ne!(candidates([x+13.42,y,z]).1 & (1<<i),0);
    }
    assert_eq!(candidates([eye[0],eye[1]+400.,eye[2]]),(0,0));
    assert_eq!(light_bins(eye,&[[0.;4];8],&[[0.;4];MAX_LAMPS],&[[0.;4];8]),[[0;4];64]);
}

fn collect_lamps(
    view: &SpaceView,
    static_lamps: &[LampLight],
    hostiles: &mut Vec<(f64, usize)>,
    sorted: &mut Vec<(f64, usize)>,
) -> ([[f32; 4]; MAX_LAMPS], [[f32; 4]; MAX_LAMPS], usize) {
    let mut lamp_pos = [[0.0_f32; 4]; MAX_LAMPS];
    let mut lamp_col = [[0.0_f32; 4]; MAX_LAMPS];
    let mut count = 0usize;
    let mut push = |p: V3, range: f32, col: [f32; 3]| {
        if count < MAX_LAMPS {
            lamp_pos[count] = [p.x as f32, p.y as f32, p.z as f32, range];
            lamp_col[count] = [col[0], col[1], col[2], 0.0];
            count += 1;
        }
    };

    // Priority 1: Expanding explosions.
    for e in &view.explosions {
        let fade = (1.0 - e.age).clamp(0.0, 1.0);
        push(e.pos, e.radius * 7.5 + 35.0, e.color.map(|c| c * fade * 2.4));
    }
    // Priority 2: Transient muzzle/hit flashes & glowing mining beam impact points.
    for f in &view.flashes {
        push(f.pos, f.range, f.color);
    }
    for b in &view.beams {
        if b.contact {
            push(b.end, 78.0, [b.color[0] * 7.5, b.color[1] * 7.5, b.color[2] * 7.5]);
        }
    }
    for d in &view.drones {
        if d.class==5 && (d.pos-view.camera.eye).length_sq()<145.*145. {
            let power=if d.carrying_ore {3.8} else {1.9};
            for side in [-1.,1.] {
                push(d.pos+d.att.right()*(side*3.4)+d.att.forward()*1.8,24.,[power,power*0.89,power*0.71]);
            }
        }
    }
    // Nearest glowing crystal geodes cast soft jewel-like bounce onto surrounding rock.
    for vn in view.veins.iter().filter(|v| (v.pos - view.camera.eye).length_sq() < 180.0 * 180.0).take(4) {
        let vc = vein_color(vn.kind);
        push(vn.pos + vn.normal * 2.5, 42.0, vc.map(|c| c * (3.2 * vn.richness.max(0.35))));
    }
    // Priority 2b: Cavern 0 industrial mining rig floodlight.
    if let Some(rig) = view.rig
        && (rig.pos - view.camera.eye).length_sq() < 450.0 * 450.0
    {
        let boost = 1.0 + rig.pulse.clamp(0.0, 1.5);
        let dp = rig.pulse.clamp(0.0, 1.0);
        push(rig.pos + V3::UP * 14.0, 116.0, [1.38 * boost - 0.55 * dp, 1.12 * boost + 0.45 * dp, 0.82 * boost]);
    }
    // Priority 3: Central fusion reactor plasma core.
    if let Some(r) = view.reactor {
        let pulse = 0.78 + 0.22 * (view.time * 5.2).sin() as f32;
        let col = if r.locked {
            [1.6 * pulse, 4.8 * pulse, 8.8 * pulse]
        } else if r.integrity > 0.4 {
            [2.4 * pulse, 6.8 * pulse, 9.8 * pulse]
        } else {
            [11.0 * pulse, 3.2 * pulse, 1.0 * pulse]
        };
        push(r.pos, 240.0, col);
    }
    // Priority 4: Player-thrown sticky flares lighting dark junctions.
    for fl in &view.flares {
        let flick = 0.88 + 0.12 * (view.time * 13.0 + fl.pos.x).sin() as f32;
        push(fl.pos, 115.0, fl.color.map(|c| c * flick));
    }
    // Priority 5: Teammate pod headlamps.
    for pod in &view.pods {
        let fwd = pod.att.forward();
        push(pod.pos + fwd * 3.5, 95.0, [pod.color[0] * 10.0 + 4.0, pod.color[1] * 10.0 + 4.0, pod.color[2] * 10.0 + 4.0]);
    }
    // Priority 6: Keys and stranded miner pods glow softly so players spot objectives in deep shadow.
    for pk in &view.pickups {
        if pk.kind >= 3 {
            let col = match pk.kind {
                3 => [1.5, 5.5, 11.0],
                4 => [11.0, 7.6, 1.4],
                5 => [2.2, 10.0, 4.5],
                _ => [8.0, 2.5, 10.5],
            };
            push(pk.pos, 52.0, col);
        }
    }
    // Priority 7: Nearest hostile beacons.
    hostiles.clear();
    for (idx, d) in view.drones.iter().enumerate() {
        if d.hostile {
            hostiles.push(((d.pos - view.camera.eye).length_sq(), idx));
        }
    }
    hostiles.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, idx) in hostiles.iter().take(4) {
        let d = &view.drones[idx];
        let pulse = 0.5 + 0.5 * (view.time * 7.5 + d.pos.x * 0.1).sin() as f32;
        let col = match d.class {
            2 => [8.0 * pulse, 3.2 * pulse, 0.5 * pulse],
            3 => [9.0 * pulse, 1.0 * pulse, 0.25 * pulse],
            _ => [5.8 * pulse, 1.1 * pulse, 0.35 * pulse],
        };
        push(d.pos, 54.0, col);
    }
    // Priority 8: Static tunnel lamps & cavern rigs (pulse emergency crimson during self-destruct escape).
    sorted.clear();
    for (idx, l) in static_lamps.iter().enumerate() {
        sorted.push(((l.pos - view.camera.eye).length_sq(), idx));
    }
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let alarm_pulse = 0.35 + 0.65 * (0.5 + 0.5 * (view.time * 6.5).sin()) as f32;
    for (static_idx, &(_, idx)) in sorted.iter().enumerate() {
        let l = &static_lamps[idx];
        let mut p = l.pos;
        let mut col = l.color;
        match l.motion {
            1 | 2 => {
                let phase = view.time * if l.motion == 1 { 0.55 } else { -0.42 } + f64::from(l.motion) * 1.7;
                let sweep = v3(phase.sin() * 24.0, (phase * 0.7).cos() * 14.0, (phase * 0.5).sin() * 18.0);
                p += l.dir * 16.0 + sweep;
            }
            3 => {
                let pulse = 0.45 + 0.55 * (0.5 + 0.5 * (view.time * 4.2 + static_idx as f64).sin()) as f32;
                col = col.map(|c| c * pulse);
            }
            _ => {}
        }
        if view.alarm > 0.01 {
            let a = view.alarm.clamp(0.0, 1.0);
            let red = [14.0 * alarm_pulse, 1.4 * alarm_pulse, 0.6 * alarm_pulse];
            col = [col[0] * (1.0 - a) + red[0] * a, col[1] * (1.0 - a) + red[1] * a, col[2] * (1.0 - a) + red[2] * a];
        }
        push(p, l.range, col);
    }
    drop(push);
    (lamp_pos, lamp_col, count)
}

fn buffer(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
    let size = (bytes.len() as u64).max(4);
    let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    if !bytes.is_empty() {
        gpu.queue.write_buffer(&buf, 0, bytes);
    }
    buf
}

#[allow(clippy::too_many_arguments)]
fn make_pipeline(
    device: &wgpu::Device,
    label: &str,
    frame_layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    buffers: &[Option<wgpu::VertexBufferLayout>],
    samples: u32,
) -> wgpu::RenderPipeline {
    let glass = fs == "fs_glass";
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(frame_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!glass),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: glass.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn shadow_target(gpu: &Gpu, label: &str, size: u32) -> Target {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    Target { texture, view }
}

// Quantize the transverse position in light space. 32.5 m is exactly
// 64 near texels on Mac and 32 on TV. Refreshing the map therefore never
// changes the sub-texel alignment of a stationary rock face.
fn shadow_focus(desired:V3,sun:V3,cache:Option<(u64,V3,V3)>) -> V3 {
    if let Some((_,centre,light)) = cache
        && sun==light && (desired-centre).length_sq() <= 40.*40. {
        return centre;
    }
    let (right,up,fwd) = shadow_basis(sun);
    let snap = |axis:V3| axis*((desired.dot(axis)/32.5).round()*32.5);
    snap(right)+snap(up)+snap(fwd)
}

#[test]
fn shadow_grid_stays_locked_through_camera_motion() {
    let sun = v3(0.3,-0.5,0.7).unit();
    let at = v3(744.,-122.,631.);
    let centre = shadow_focus(at,sun,None);
    let cached = Some((42,centre,sun));
    assert_eq!(centre,shadow_focus(at+V3::RIGHT*0.75,sun,cached));
    let moved = shadow_focus(at+V3::RIGHT*112.,sun,cached);
    assert_ne!(centre,moved);
    let old = ortho_shadow(centre,sun,520.,2800.);
    let new = ortho_shadow(moved,sun,520.,2800.);
    for size in [1024.,2048.] {
        for i in 0..2 {
            let pixels = (old[3][i]-new[3][i])*0.5*size;
            assert!((pixels-pixels.round()).abs()<0.001);
        }
    }
}


// A single close-range shadow pass shared by the panes. Fade it out
// before changing emitters so crossing the yard doesn't flip a shadow.
#[derive(Clone, Copy)]
struct WorkShadow {
    lamp: usize,
    pos: V3,
    axis: V3,
    reach: f64,
    weight: f32,
}

impl WorkShadow {
    fn nearest(eye: V3, positions: &[[f32;4];8], axes: &[[f32;4];8]) -> Option<Self> {
        let xyz = |a:[f32;4]| v3(a[0] as f64,a[1] as f64,a[2] as f64);
        let mut result = None;
        let (mut first,mut second) = (145.,145.);
        for (lamp,&p) in positions.iter().enumerate() {
            if p[3]<=0. || axes[lamp][3]<=0. { continue; }
            let pos = xyz(p);
            let axis = xyz(axes[lamp]).unit();
            let reach = f64::from(p[3]);
            // Rank by the lit patch, not just the spacecraft overhead.
            let distance = (eye-pos-axis*(reach*0.4)).length();
            if distance < first {
                second = first;
                first = distance;
                result = Some(Self { lamp,pos,axis,reach,weight:1. });
            } else if distance < second {
                second = distance;
            }
        }
        result.map(|mut s| {
            s.weight = ((second-first)/12.).min(1.) as f32;
            s
        }).filter(|s| s.weight>0.)
    }

    fn contains(self, center:V3, radius:f64) -> bool {
        let delta = center-self.pos;
        let z = delta.dot(self.axis);
        // Conservative sphere test against the circular beam inside a
        // 90 degree perspective frustum. Allow for the PCF footprint.
        z+radius >= 0.5 && z-radius <= self.reach &&
            (delta-self.axis*z).length() <= z + std::f64::consts::SQRT_2*radius + 0.5
    }

    fn projection(self) -> guns_models::affine::Mat4 {
        let (x,y,z) = shadow_basis(-self.axis);
        let near = 0.5;
        let scale = self.reach/(self.reach-near);
        let row = |a:V3| [x.dot(a) as f32,y.dot(a) as f32,(scale*z.dot(a)) as f32,z.dot(a) as f32];
        let mut translation = row(-self.pos);
        translation[2] -= (near*scale) as f32;
        [row(V3::RIGHT),row(V3::UP),row(v3(0.,0.,1.)),translation]
    }
}

#[test]
fn moving_work_light_preserves_depth_and_fades_at_handoff() {
    let mut lamps = [[0.;4];8];
    let mut axes = [[0.;4];8];
    assert!(WorkShadow::nearest(V3::ZERO,&lamps,&axes).is_none());
    for (i,x) in [(0,-30.),(1,30.)] {
        lamps[i]=[x,40.,1200.,100.];
        axes[i]=[0.,-1.,0.,14800.];
    }
    let at = |x| WorkShadow::nearest(v3(x,0.,1200.),&lamps,&axes);
    assert!(at(0.).is_none());
    assert!(at(1.).unwrap().weight < 0.2);
    assert_eq!(at(30.).unwrap().lamp,1);
    let light=at(-30.).unwrap();
    assert_eq!(light.weight,1.);
    let matrix=light.projection();
    for (d,depth) in [(0.5,0.),(100.,1.)] {
        let p = light.pos+light.axis*d;
        let clip = |j:usize| matrix[0][j]*p.x as f32+matrix[1][j]*p.y as f32+matrix[2][j]*p.z as f32+matrix[3][j];
        assert!(clip(0).abs()<0.001 && clip(1).abs()<0.001);
        assert!((clip(2)/clip(3)-depth).abs()<0.001);
    }
    assert!(light.contains(light.pos+light.axis*20.+V3::RIGHT*21.,2.));
    assert!(!light.contains(light.pos-light.axis*20.,2.));
    assert!(!light.contains(light.pos+light.axis*20.+V3::RIGHT*40.,2.));
}

fn shadow_basis(sun:V3) -> (V3,V3,V3) {
    let fwd = -sun.unit();
    let hint = if fwd.y.abs()>0.9 { V3::RIGHT } else { V3::UP };
    let right = hint.cross(fwd).unit();
    (right,fwd.cross(right).unit(),fwd)
}

fn ortho_shadow(center: V3, sun: V3, half: f64, depth: f64) -> guns_models::affine::Mat4 {
    let (right,up,fwd) = shadow_basis(sun);
    let eye = center - fwd * depth;
    let inv_h = 1.0 / half;
    let inv_d = 1.0 / (2.0 * depth);
    let tx = -right.dot(eye) * inv_h;
    let ty = -up.dot(eye) * inv_h;
    let tz = -fwd.dot(eye) * inv_d;
    [
        [(right.x * inv_h) as f32, (up.x * inv_h) as f32, (fwd.x * inv_d) as f32, 0.0],
        [(right.y * inv_h) as f32, (up.y * inv_h) as f32, (fwd.y * inv_d) as f32, 0.0],
        [(right.z * inv_h) as f32, (up.z * inv_h) as f32, (fwd.z * inv_d) as f32, 0.0],
        [tx as f32, ty as f32, tz as f32, 1.0],
    ]
}

fn shadow_pipeline(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    vs: &str,
    buffers: &[Option<wgpu::VertexBufferLayout>],
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 1.5, clamp: 0.0 },
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

fn sky_pipeline(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    samples: u32,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("space sky"),
        bind_group_layouts: &[Some(frame_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("space sky"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_sky"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Equal),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_sky"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn star_pipeline(
    device: &wgpu::Device,
    frame_layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    samples: u32,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("space stars"),
        bind_group_layouts: &[Some(frame_layout)],
        immediate_size: 0,
    });
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<StarInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
    })];
    let additive = wgpu::BlendState {
        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("space stars"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_star"), compilation_options: Default::default(), buffers: &buffers },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Equal),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_star"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: Some(additive),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn finish_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    shown: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("space finish"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("space finish"),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_finish"),
            compilation_options: Default::default(),
            targets: &[Some(shown.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn add_dyn_quad(m: &mut Mesh<PropVertex>, a: V3, b: V3, c: V3, d: V3, n: V3, mat: ([f32; 3], [f32; 4])) {
    let base = m.vertices.len() as u32;
    let nf = n.to_f32();
    for p in [a, b, c, d] {
        m.vertices.push(PropVertex { pos: p.to_f32(), normal: nf, color: mat.0, pbr: mat.1 });
    }
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn add_dyn_box(m: &mut Mesh<PropVertex>, c: V3, ax: V3, ay: V3, az: V3, h: [f64; 3], mat: ([f32; 3], [f32; 4])) {
    let pt = |sx: f64, sy: f64, sz: f64| c + ax * (sx * h[0]) + ay * (sy * h[1]) + az * (sz * h[2]);
    add_dyn_quad(m, pt(1., -1., -1.), pt(1., 1., -1.), pt(1., 1., 1.), pt(1., -1., 1.), ax, mat);
    add_dyn_quad(m, pt(-1., -1., 1.), pt(-1., 1., 1.), pt(-1., 1., -1.), pt(-1., -1., -1.), -ax, mat);
    add_dyn_quad(m, pt(-1., 1., -1.), pt(-1., 1., 1.), pt(1., 1., 1.), pt(1., 1., -1.), ay, mat);
    add_dyn_quad(m, pt(-1., -1., 1.), pt(-1., -1., -1.), pt(1., -1., -1.), pt(1., -1., 1.), -ay, mat);
    add_dyn_quad(m, pt(-1., -1., 1.), pt(1., -1., 1.), pt(1., 1., 1.), pt(-1., 1., 1.), az, mat);
    add_dyn_quad(m, pt(1., -1., -1.), pt(-1., -1., -1.), pt(-1., 1., -1.), pt(1., 1., -1.), -az, mat);
}

fn add_octahedron(m: &mut Mesh<PropVertex>, c: V3, ax: V3, ay: V3, az: V3, r: [f64; 3], mat: ([f32; 3], [f32; 4])) {
    let px = c + ax * r[0];
    let nx = c - ax * r[0];
    let py = c + ay * r[1];
    let ny = c - ay * r[1];
    let pz = c + az * r[2];
    let nz = c - az * r[2];
    let tris = [
        (py, pz, px), (py, px, nz), (py, nz, nx), (py, nx, pz),
        (ny, px, pz), (ny, nz, px), (ny, nx, nz), (ny, pz, nx),
    ];
    for (a, b, d) in tris {
        let n = (b - a).cross(d - a).unit_or(ay).to_f32();
        let base = m.vertices.len() as u32;
        for p in [a, b, d] {
            m.vertices.push(PropVertex { pos: p.to_f32(), normal: n, color: mat.0, pbr: mat.1 });
        }
        m.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

fn vein_color(kind: u8) -> [f32; 3] {
    match kind {
        0 => [0.16, 0.58, 1.0],  // Cobalt sapphire
        1 => [1.0, 0.49, 0.085], // Native gold
        2 => [0.16, 0.94, 0.46], // Emerald
        3 => [0.84, 0.90, 1.0],  // Platinum frost
        _ => [1.0, 0.24, 0.62],  // Rare core iridium
    }
}

/// Sculpted tapered prism spire (used for crystal geode clusters, nose cones, thruster bells, wing blades).
#[allow(clippy::too_many_arguments)]
fn add_spire(
    m: &mut Mesh<PropVertex>,
    base_c: V3,
    ax: V3,
    ay: V3,
    az: V3,
    r_base: f64,
    r_tip: f64,
    len: f64,
    sides: usize,
    mat: ([f32; 3], [f32; 4]),
) {
    let tip_c = base_c + az * len;
    for i in 0..sides {
        let a0 = std::f64::consts::TAU * (i as f64 / sides as f64);
        let a1 = std::f64::consts::TAU * ((i + 1) as f64 / sides as f64);
        let d0 = ax * a0.cos() + ay * a0.sin();
        let d1 = ax * a1.cos() + ay * a1.sin();
        let p0 = base_c + d0 * r_base;
        let p1 = base_c + d1 * r_base;
        let p2 = tip_c + d1 * r_tip;
        let p3 = tip_c + d0 * r_tip;
        let nm = (p1 - p0).cross(p3 - p0).unit_or(d0 + d1);
        add_dyn_quad(m, p0, p1, p2, p3, nm, mat);
        // Pointed apex cap when r_tip is tiny.
        if r_tip <= 0.05 {
            let apex = tip_c + az * (r_base * 0.45);
            let n_cap = (p3 - p2).cross(apex - p2).unit_or(az);
            let base = m.vertices.len() as u32;
            for p in [p3, p2, apex] {
                m.vertices.push(PropVertex { pos: p.to_f32(), normal: n_cap.to_f32(), color: mat.0, pbr: mat.1 });
            }
            m.indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn add_ring(m: &mut Mesh<PropVertex>, c: V3, u: V3, v: V3, w: V3, radius: f64, thick: f64, segs: usize, mat: ([f32; 3], [f32; 4])) {
    let chord = std::f64::consts::PI * radius / segs as f64 * 1.12;
    for i in 0..segs {
        let a = std::f64::consts::TAU * (i as f64 / segs as f64);
        let rad = u * a.cos() + v * a.sin();
        let tan = -u * a.sin() + v * a.cos();
        add_dyn_box(m, c + rad * radius, tan, rad, w, [chord, thick, thick], mat);
    }
}

// A station-keeping work light. The paired lamp banks and the shaded cone share one gimbal axis.
fn light_tender(m: &mut Mesh<PropVertex>, p: V3, z: V3, normal: V3, detailed: bool, time: f64) {
    let x = normal.cross(z).unit_or(V3::RIGHT);
    let y = z.cross(x);
    let dark = ([0.045,0.052,0.060],[0.78,0.42,0.,1.]);
    let ceramic = ([0.48,0.46,0.39],[0.24,0.58,0.,1.]);
    let brass = ([0.48,0.20,0.045],[0.60,0.38,0.,1.]);
    let led = ([0.79,0.91,1.0],[0.09,0.22,18.,0.]);
    add_dyn_box(m,p,x,y,z,[1.1,0.73,0.94],dark);
    add_dyn_box(m,p-y*0.34,x,y,z,[2.98,0.15,0.22],brass);
    add_dyn_box(m,p+y*0.6,x,y,z,[0.98,0.26,0.86],ceramic);
    add_dyn_box(m,p+z*0.96,x,y,z,[0.90,0.50,0.075],ceramic);
    for i in -3..=3 {
        add_dyn_box(m,p+z*1.05+x*(i as f64*0.19),x,y,z,[0.055,0.33,0.046],dark);
    }
    let phase = time.rem_euclid(2.4);
    let pulse = if phase < 0.09 || (0.19..0.27).contains(&phase) { 12. } else { 0.12 };
    add_dyn_box(m,p+y*0.94,x,y,z,[0.15,0.10,0.14],([1.,0.12,0.015],[0.,0.3,pulse,0.]));
    for s in [-1.,1.] {
        let bank = p+x*(s*2.08);
        add_dyn_box(m,bank,x,y,z,[0.85,0.78,0.47],dark);
        add_dyn_box(m,bank+z*0.51,x,y,z,[0.81,0.74,0.105],ceramic);
        add_dyn_box(m,bank+z*0.63,x,y,z,[0.73,0.66,0.04],led);
        add_dyn_box(m,bank-z*0.52,x,y,z,[0.76,0.65,0.09],ceramic);
        for row in [-0.36,0.,0.36] {
            add_dyn_box(m,bank+z*0.69+y*row,x,y,z,[0.75,0.026,0.05],dark);
        }
        add_dyn_box(m,bank+y*0.78,x,y,z,[0.85,0.065,0.94],dark);
        let jet = p+x*(s*3.05)-y*0.32;
        add_spire(m,jet-y*0.76,z,x,y,0.33,0.25,1.48,8,ceramic);
        if detailed {
            for j in -2..=2 {
                add_dyn_box(m,bank+z*0.69+x*(j as f64*0.30),x,y,z,[0.024,0.68,0.055],dark);
                add_dyn_box(m,bank-z*0.58+y*(j as f64*0.27),x,y,z,[0.79,0.038,0.30],dark);
            }
            add_ring(m,jet-y*0.65,z,x,y,0.34,0.05,8,brass);
            add_dyn_box(m,p+x*(s*0.83)+y*1.34,x,y,z,[0.039,0.59,0.04],ceramic);
        }
    }
}

// Tool rails are sized in metres in the pod's frame. The muzzle and tractor line start at the end of each boom.
fn booms(view: &SpaceView, m: &mut Mesh<PropVertex>, tx: f64, ty: f64) -> [V3; 2] {
    let camera = &view.camera;
    let (x,y,z) = (camera.att.right(),camera.att.up(),camera.att.forward());
    let carbon = ([0.034,0.042,0.053],[0.68,0.48,0.0,4.]);
    let steel = ([0.27,0.32,0.34],[0.86,0.33,0.0,4.]);
    let white = ([0.26,0.27,0.24],[0.38,0.41,0.0,4.]);
    let copper = ([0.43,0.16,0.035],[0.78,0.36,0.0,4.]);
    let amber = ([1.0,0.50,0.09],[0.19,0.3,1.45,4.]);
    let ice = ([0.20,0.76,0.91],[0.15,0.2,1.2,4.]);
    [-1.,1.].map(|s| {
        let lamp = if s<0. { amber } else { ice };
        let p = camera.eye + z*1.13 + x*(s*tx*0.99) - y*(ty*0.99);
        let dx = x*s;
        let h = ty*0.16;
        add_dyn_box(m,p+dx*(h*1.3)-y*h, x,y,z,[h*2.1,h*1.55,0.28],carbon);
        add_dyn_box(m,p+dx*(h*1.25)-y*(h*0.3),x,y,z,[h*1.85,h*0.84,0.205],steel);
        // Continuous turned profile. The back face of every step is in
        // the pilot's line of sight, including the ends of the cooling fins.
        let rubber = ([0.012,0.016,0.023],[0.06,0.72,0.,4.]);
        let nickel = ([0.44,0.38,0.29],[0.87,0.243,0.,4.]);
        let section = |m:&mut Mesh<PropVertex>,a:f64,b:f64,u:f64,w:f64,mat| {
            const SIDES: usize=20;
            let delta=z*(b-a);
            let dr=h*(w-u);
            let radial=|i:usize| {
                let (sn,cs)=(std::f64::consts::TAU*(i as f64/SIDES as f64)).sin_cos();
                x*cs+y*sn
            };
            let normal=|d:V3| (d*(b-a)-z*dr).unit().to_f32();
            let mut first=radial(0);
            for i in 1..=SIDES {
                let last=radial(i);
                let base=p+z*a;
                let idx=m.vertices.len();
                add_dyn_quad(m,base+first*(h*u),base+last*(h*u),base+delta+last*(h*w),
                    base+delta+first*(h*w),first,mat);
                let (na,nb)=(normal(first),normal(last));
                for (v,n) in m.vertices[idx..].iter_mut().zip([na,nb,nb,na]) {v.normal=n;}
                first=last;
            }
        };
        let mut prev=(-0.42,0.97);
        let mut turn=|b:f64,w:f64,mat| {
            section(m,prev.0,b,prev.1,w,mat);
            prev=(b,w);
        };
        for (b,w,mat) in [(-0.242,0.97,carbon),(-0.222,1.179,nickel),(-0.186,1.179,steel),
            (-0.172,1.085,carbon),(-0.118,1.085,rubber),(-0.106,1.162,steel),
            (-0.077,1.162,nickel),(-0.073,1.103,carbon),(0.032,1.103,white),(0.042,1.154,steel),
            (0.057,1.154,copper),(0.066,1.103,nickel),(0.077,1.103,steel),(0.091,0.84,carbon)] {
            turn(b,w,mat);
        }
        for k in 0..6 {
            let t=0.101+f64::from(k)*0.034;
            turn(t,0.84,rubber);
            turn(t+0.003,1.037,steel);
            turn(t+0.013,1.037,if k==5 { lamp } else { carbon });
            turn(t+0.015,0.84,carbon);
        }
        for (b,w,mat) in [(0.315,0.84,rubber),(0.324,1.028,nickel),(0.339,1.028,steel),
            (0.356,0.97,carbon),(0.412,0.97,carbon),(0.421,0.953,steel),(0.435,0.83,nickel)] {
            turn(b,w,mat);
        }
        // Safety catches and insulated coolant line above the fixed cradle.
        for hand in [-1.,1.] {
            let normal=y*0.6+x*(hand*0.8);
            let side=z.cross(normal);
            let foot=p+normal*h*1.186-z*0.071;
            add_dyn_box(m,foot,side,normal,z,[h*0.159,h*0.061,0.105],carbon);
            add_dyn_box(m,foot+normal*h*0.076,side,normal,z,[h*0.113,h*0.031,0.077],steel);
            for offset in [-0.051,0.051] {
                let stud=foot+z*offset+normal*h*0.12;
                add_dyn_box(m,stud,side,normal,z,[0.004,0.003,0.005],nickel);
            }
        }
        for sign in [-1.,1.] {
            let pipe = p+x*(h*sign*0.75)+y*h*0.91;
            add_spire(m,pipe-z*0.32,x,y,z,0.009,0.009,0.54,8,copper);
            add_spire(m,pipe-z*0.23,x,y,z,0.012,0.012,0.172,8,rubber);
            for k in 0..3 {
                add_spire(m,pipe-z*(0.071+k as f64*0.021),x,y,z,0.013,0.013,0.006,8,nickel);
            }
            for t in [-0.17,-0.02,0.12] {
                add_dyn_box(m,pipe+z*t,x,y,z,[0.019,0.019,0.012],steel);
            }
        }
        let hood = p+y*(h*1.14);
        add_dyn_box(m,hood,x,y,z,[h*0.52,h*0.18,0.117],carbon);
        for i in -2..=2 {
            let at = hood-z*0.12 + x*(i as f64*h*0.18);
            add_dyn_box(m,at,x,y,z,[h*0.055,h*0.073,0.003],if i<1 { lamp } else { steel });
        }
        let tip = p+z*0.44;
        if s>0. {
            for sign in [-1.,1.] {
                let rail = tip+x*(h*sign);
                add_dyn_box(m,rail,x,y,z,[0.028,0.043,0.145],steel);
                add_dyn_box(m,rail+y*0.046,x,y,z,[0.010,0.006,0.095],ice);
            }
        }
        tip
    })
}

// Shuttle inspection camera above the pallet. The two slides close against
// a ribbed pressure cassette, leaving a clear sight line down the middle.
fn pallet(view:&SpaceView,m:&mut Mesh<PropVertex>,tx:f64,ty:f64,loaded:bool) {
    let camera=&view.camera;
    let (x,y,z)=(camera.att.right(),camera.att.up(),camera.att.forward());
    let dark=([0.045,0.053,0.061],[0.72,0.42,0.0,4.]);
    let alloy=([0.31,0.35,0.39],[0.83,0.31,0.0,4.]);
    let enamel=([0.61,0.32,0.058],[0.32,0.49,0.0,4.]);
    let lamp=if loaded {([0.16,0.95,0.56],[0.1,0.2,1.8,4.])}
        else {([0.96,0.50,0.1],[0.1,0.2,1.4,4.])};
    for s in [-1.,1.] {
        let out=x*s;
        let anchor=camera.eye+out*(tx*0.88)-y*(ty*0.88)+z*1.05;
        let rail=anchor-out*(if loaded {0.11} else {0.});
        add_dyn_box(m,anchor-y*0.09,x,y,z,[0.26,0.088,0.53],dark);
        add_dyn_box(m,rail,x,y,z,[0.092,0.082,0.48],enamel);
        for sign in [-1.,1.] {
            let shaft=rail+out*(sign*0.083)+y*0.075;
            add_spire(m,shaft-z*0.38,x,y,z,0.021,0.021,0.77,8,alloy);
            for i in 0..4 {
                add_dyn_box(m,shaft+z*(f64::from(i)*0.17-0.19),x,y,z,[0.026,0.031,0.012],dark);
            }
        }
        let jaw=rail+z*0.39+y*0.09;
        add_dyn_box(m,jaw,x,y,z,[0.122,0.128,0.087],dark);
        add_dyn_box(m,jaw-out*0.112+y*0.106,x,y,z,[0.091,0.03,0.083],alloy);
        for k in 0..3 {
            add_dyn_box(m,jaw+out*(f64::from(k)*0.052-0.05)-z*0.09,x,y,z,[0.017,0.014,0.01],lamp);
        }
        if loaded {
            let c=rail-out*0.28-y*0.08;
            add_spire(m,c-z*0.3,x,y,z,0.197,0.197,0.68,12,alloy);
            for t in [-0.13,-0.08,0.09,0.14,0.34] {
                add_spire(m,c+z*t,x,y,z,0.205,0.205,0.03,12,if t==0.14 {enamel} else {dark});
            }
            add_dyn_box(m,c+y*0.19,x,y,z,[0.063,0.023,0.065],enamel);
        }
    }
}

fn build_dynamic_mesh_into(view: &SpaceView, m: &mut Mesh<PropVertex>, tx: f64, ty: f64, high: bool, split: bool) {
    m.vertices.clear();
    m.indices.clear();
    let tools = if view.observing { [view.camera.eye;2] } else if let Some(loaded)=view.pallet {
        pallet(view,m,tx,ty,loaded);
        [view.camera.eye;2]
    } else { booms(view,m,tx,ty) };
    let time = view.time;
    let flash_white = ([0.48, 0.18, 0.052], [0.55, 0.33, 0.85, 0.0]);

    for p in &view.pods {
        vehicles::Craft { kind:0, pos:p.pos, att:p.att, paint:p.color.map(|v|v*0.56),
            flash:p.shield_flash, jets:p.jets }.draw(m,view.camera.eye,high);
    }
    let eye = view.camera.eye;
    let near_small = if split { 480.0 * 480.0 } else { 850.0 * 850.0 };
    let near_actor = if split { 900.0 * 900.0 } else { 1_500.0 * 1_500.0 };

    if let Some(arm)=view.transfer && (arm.base-eye).length_sq()<near_small {
        if let Some((pos,att))=arm.carrier {
            vehicles::Craft {kind:7,pos,att,paint:[0.3,0.27,0.16],flash:0.,jets:[0.;6]}.draw(m,eye,high);
        }
        let d=arm.tip-arm.base;
        if d.length()>0.05 {
            let az=d.unit();
            let ax=az.cross(if az.y.abs()<0.93 {V3::UP} else {V3::RIGHT}).unit();
            let ay=az.cross(ax);
            let n=if high {14} else {8};
            for i in 0..3 {
                let t=f64::from(i);
                let start=arm.base+d*(t/3.);
                let radius=0.45-0.10*t;
                let alloy=([0.22,0.25,0.29],[0.88,0.29,0.,1.]);
                let collar=([0.46,0.14,0.018],[0.62,0.39,0.,1.]);
                add_spire(m,start,ax,ay,az,radius,radius,d.length()/3.,n,alloy);
                add_spire(m,start+d/3.-az*0.13,ax,ay,az,radius+0.06,radius+0.06,0.14,n,collar);
                add_spire(m,start+d/3.,ax,ay,az,radius+0.06,radius-0.13,0.03,n,alloy);
            }
        }
    }

    // 2. Drones: Ore Hauler (0), Scout Dart (1), Heavy Enforcer (2), Drill Sentry (3).
    for d in &view.drones {
        if (d.pos - eye).length_sq() > near_actor {
            continue;
        }
        let (ax, ay, az) = (d.att.right(), d.att.up(), d.att.forward());
        let flash = d.hit_flash > 0.05;
        let pulse = (0.5 + 0.5 * (time * 8.0 + d.pos.x * 0.2).sin()) as f32;
        if d.class == 0 {
            vehicles::Craft {kind:if d.carrying_ore {4} else {3},pos:d.pos,att:d.att,
                paint:[0.61,0.26,0.034],flash:d.hit_flash,jets:d.jets}.draw(m,eye,high);
        } else if d.class == 5 {
            let active=d.carrying_ore;
            vehicles::Craft {kind:6,pos:d.pos,att:d.att,
                paint:if active {[0.64,0.21,0.016]} else {[0.31,0.33,0.28]},flash:0.,jets:[0.;6]}.draw(m,eye,high);
        } else if d.class == 4 {
            // Rack hardpoint with two water-cooled barrels, servo drums and a recessed ranging head.
            let coat=if flash { flash_white } else { ([0.30,0.34,0.36],[0.72,0.43,0.,4.]) };
            let steel=([0.095,0.11,0.14],[0.87,0.35,0.,4.]);
            let lamp=([0.15,0.79,0.95],[0.15,0.2,2.2,4.]);
            add_dyn_box(m,d.pos,ax,ay,az,[0.87,0.52,0.75],coat);
            add_dyn_box(m,d.pos+az*0.76,ax,ay,az,[0.31,0.22,0.05],steel);
            add_dyn_box(m,d.pos+az*0.82,ax,ay,az,[0.21,0.08,0.04],lamp);
            for side in [-1.,1.] {
                let a=d.pos+ax*(0.62*side);
                add_spire(m,a,ay,az,ax*side,0.52,0.46,0.49,10,steel);
                add_spire(m,a+az*0.58,ax,ay,az,0.23,0.17,1.52,10,steel);
                for i in 0..4 {
                    add_spire(m,a+az*(0.84+0.21*f64::from(i)),ax,ay,az,0.25,0.24,0.12,8,coat);
                }
                add_ring(m,a+az*2.06,ax,ay,az,0.17,0.043,8,coat);
            }
        } else if d.class == 3 {
            // Drill Sentry turret: rotating ring cage around glowing crimson targeting eye.
            let spin = time * 2.2 + d.pos.y * 0.1;
            let ru = ax * spin.cos() + ay * spin.sin();
            let rv = -ax * spin.sin() + ay * spin.cos();
            let hull = if flash { flash_white } else { ([0.24, 0.27, 0.31], [0.92, 0.24, 0.0, 1.0]) };
            let eye = (if d.hostile { [1.0, 0.14, 0.10] } else { [0.14,0.76,1.] }, [0.0, 0.2, 7.0 + 4.0 * pulse, 0.0]);
            add_octahedron(m, d.pos, ax, ay, az, [2.2, 2.2, 2.2], hull);
            add_ring(m, d.pos, ru, rv, az, 3.6, 0.35, 6, ([0.62, 0.14, 0.10], [0.6, 0.4, 0.0, 0.0]));
            add_dyn_box(m, d.pos + az * 2.2, ax, ay, az, [0.85, 0.85, 0.55], eye);
        } else {
            vehicles::Craft { kind:if d.class==2 {2} else {1}, pos:d.pos, att:d.att,
                paint:if d.hostile {[0.24,0.037,0.014]} else {[0.019,0.16,0.27]},
                flash:d.hit_flash, jets:d.jets }.draw(m,eye,high);
        }
    }

    // 3. Central Fusion Reactor Core (towering octagonal core + 4 pylons + 2 counter-rotating plasma rings).
    if let Some(r) = view.reactor {
        let hp = r.integrity.clamp(0.0, 1.0);
        let pulse = (0.5 + 0.5 * (time * f64::from(3.5 + (1.0 - hp) * 10.0)).sin()) as f32;
        let core_col = if r.locked {
            [0.10, 0.45, 0.98]
        } else if hp > 0.4 {
            [0.08, 0.68, 0.98]
        } else {
            [0.98, 0.24, 0.06]
        };
        let core_mat = (core_col, [0.22, 0.14, 0.95 + 0.65 * pulse, 3.0]);
        let ring_mat = (core_col, [0.28, 0.20, 1.05 + 0.55 * pulse, 3.0]);
        let armor = ([0.20, 0.23, 0.28], [0.92, 0.24, 0.0, 1.0]);
        let hazard = ([0.88, 0.58, 0.10], [0.28, 0.45, 0.0, 0.0]);
        let (ax, ay, az) = (V3::RIGHT, V3::UP, V3::FORWARD);

        add_octahedron(m, r.pos, ax, ay, az, [14.0, 18.0, 14.0], core_mat);
        // Dark steel equatorial band & vertical ribs framing the fusion plasma crystal so it reads in 3D, not flat white.
        add_ring(m, r.pos, ax, az, ay, 14.6, 0.9, 8, armor);
        let a1 = time * 1.1;
        let a2 = -time * 1.6;
        let u1 = ax * a1.cos() + az * a1.sin();
        let v1 = -ax * a1.sin() + az * a1.cos();
        let u2 = ax * a2.cos() + ay * a2.sin();
        let v2 = -ax * a2.sin() + ay * a2.cos();
        add_ring(m, r.pos, u1, v1, ay, 24.0, 1.4, 12, ring_mat);
        add_ring(m, r.pos, u2, v2, az, 29.0, 1.1, 12, if r.locked { ([0.28, 0.65, 1.0], [0.1, 0.24, 1.5, 0.0]) } else { hazard });
        for s in 0..4 {
            let ang = std::f64::consts::FRAC_PI_2 * s as f64 + 0.785;
            let rad = ax * ang.cos() + az * ang.sin();
            add_dyn_box(m, r.pos + rad * 22.0, rad, ay, rad.cross(ay), [2.6, 26.0, 2.6], armor);
            add_dyn_box(m, r.pos + rad * 22.0 + ay * 24.0, rad, ay, rad.cross(ay), [3.8, 3.0, 3.8], hazard);
            add_dyn_box(m, r.pos + rad * 22.0 - ay * 24.0, rad, ay, rad.cross(ay), [3.8, 3.0, 3.8], hazard);
        }
    }

    // 3b. Cavern 0 Orbital Mining Rig (ore drop-off & live upgrade tower) + drifting zero-G debris parallax.
    if let Some(rig) = view.rig
        && (rig.pos - eye).length_sq() < 1_200.0 * 1_200.0
    {
        let (ax, ay, az) = (V3::RIGHT, V3::UP, V3::FORWARD);
        let steel = ([0.045, 0.064, 0.085], [0.82, 0.54, 0.015, 0.0]);
        let plate = ([0.15, 0.17, 0.17], [0.75, 0.56, 0.016, 0.0]);
        let ochre = ([0.51, 0.091, 0.009], [0.55, 0.51, 0.024, 0.0]);
        let rubber = ([0.013, 0.019, 0.022], [0.58, 0.84, 0.009, 0.0]);
        let window = ([0.68, 0.32, 0.095], [0.40, 0.33, 0.29, 0.0]);
        let dock = ([0.024, 0.62, 0.42], [0.32, 0.31, 0.27 + rig.pulse.min(1.0), 0.0]);
        let steelwork = |m: &mut Mesh<PropVertex>, x, y, z, size, mat| {
            add_dyn_box(m, rig.pos + v3(x,y,z), ax, ay, az, size, mat);
        };
        // A through-bay stays open on both sides. A bridge runs across the
        // top of two ore silos, above a recessed receiving deck and hoppers.
        for h in [-1.0, 1.0] {
            steelwork(m, 0.0, h*10.0, 0.0, [18.5,1.0,5.8], steel);
            for side in [-1.0, 1.0] {
                steelwork(m, 0.0, h*10.0, side*5.9, [17.5,0.35,0.2], ochre);
                for k in -3..=3 {
                    steelwork(m, f64::from(k)*3.8, h*10.0, side*6.17, [1.23,0.17,0.12], if k%3 == 0 { dock } else { rubber });
                }
                let rail = rig.pos + ax*(h*12.0) + az*(side*5.0);
                add_dyn_box(m, rail, ax, ay, az, [0.74,9.5,0.7], steel);
                for k in -2..=2 {
                    let at = rail + ay*(f64::from(k)*3.75);
                    add_dyn_box(m, at, ax, ay, az, [0.87,1.52,0.78], if k%2 == 0 { plate } else { ochre });
                    add_dyn_box(m, at - ax*h, ax, ay, az, [0.16,0.86,0.86], dock);
                }
            }
            let silo = rig.pos + ax*(h*17.0);
            add_spire(m, silo-ay*11.0, ax, -az, ay, 3.8,3.8,22.0,10,plate);
            add_spire(m, silo-ay*16.0, ax, -az, ay, 1.3,3.8,5.0,10,ochre);
            for (r_idx, y) in [-11.0, -7.0, 3.0, 7.0, 11.0].into_iter().enumerate() {
                add_ring(
                    m,
                    silo + ay * y,
                    ax,
                    az,
                    ay,
                    3.84,
                    0.33,
                    10,
                    if r_idx < rig.level as usize { dock } else { steel },
                );
            }
            for side in [-1.0,1.0] {
                steelwork(m, h*17.0, 0.0, side*4.2, [0.55,9.0,0.43], ochre);
                for k in 0..5 {
                    steelwork(m,h*17.0,6.0-f64::from(k)*3.0,side*4.7,[1.5,0.46,0.24],
                        if k < rig.level { dock } else { rubber });
                }
            }
            // Hopper mouths underneath the collection deck.
            add_spire(m, rig.pos + ax*(h*6.0)-ay*16.0, ax,-az,ay,1.7,4.2,5.2,8,steel);
            steelwork(m,h*6.0,-16.1,0.0,[2.0,0.65,2.0],ochre);
        }
        steelwork(m, -4.0, 13.0, 0.0, [8.8,2.25,4.0], plate);
        steelwork(m, -4.0, 15.4, 0.0, [9.35,0.35,4.6], steel);
        for side in [-1.0,1.0] {
            steelwork(m, -4.0, 13.35, side*4.1, [8.85,1.12,0.18], rubber);
            for k in -4..=4 {
                steelwork(m, -4.0+f64::from(k)*1.9, 13.35, side*4.34, [0.74,0.57,0.14], window);
            }
        }
        for (x,height) in [(-10.0,7.0),(-8.0,3.4),(2.0,4.2)] {
            steelwork(m,x,15.5+height*0.5,0.0,[0.17,height*0.5,0.17],steel);
            steelwork(m,x,15.5+height,0.0,[0.25,0.42,0.25],([1.0,0.08,0.02],[0.1,0.2,1.5,0.0]));
        }
        // Subtle slow-drifting faceted boulders for crisp zero-G motion parallax inside the cavern.
        if !(split && !high) && (rig.pos - eye).length_sq() < 600.0 * 600.0 {
            let rock_mat = ([0.14, 0.135, 0.13], [0.22, 0.84, 0.0, 0.0]);
            for k in 0..10 {
                let fk = k as f64;
                let a = fk * (std::f64::consts::TAU / 10.0) + time * (0.04 + 0.01 * (k % 3) as f64);
                let rr = 48.0 + (k % 4) as f64 * 26.0;
                let hy = ((fk * 2.1).sin()) * 42.0;
                let bp = rig.pos + v3(a.cos() * rr, hy, a.sin() * rr);
                let sz = 1.6 + (k % 3) as f64 * 1.1;
                let sp = time * 0.25 + fk;
                let bu = V3::RIGHT * sp.cos() + V3::FORWARD * sp.sin();
                let bv = -V3::RIGHT * sp.sin() + V3::FORWARD * sp.cos();
                add_octahedron(m, bp, bu, V3::UP, bv, [sz * 1.2, sz * 0.85, sz], rock_mat);
            }
        }
    }

    // 3c. Pulsing docking bay halo beside the moored ship whenever the pod carries ore.
    if view.bay_beacon {
        let pulse = 0.78 + 0.22 * (time * 4.0).sin() as f32;
        let q = view.moored.1;
        let (ax, ay, az) = (q.right(), q.up(), q.forward());
        add_ring(m, view.moored.0 + ay * 6.0, ax, az, ay, 24.0, 0.9, 12, ([0.16, 0.96, 0.56], [0.25, 0.18, 1.35 * pulse, 0.0]));
    }

    let cap_steel = ([0.26, 0.29, 0.34], [0.92, 0.22, 0.0, 1.0]);
    // Survey buoys mark the 30 m unloading sphere without putting a solid
    // structure across the launch path. Approach lights sequence when a laden pilot returns.
    // Open centre leaves the shuttle's four metre capture sphere unobstructed.
    if let Some((rack,att,loaded))=view.rack && (rack-eye).length_sq()<400.*400. {
        vehicles::Craft {kind:5,pos:rack,att,paint:if loaded {[0.06,0.72,0.49]} else {[0.52,0.71,0.81]},
            flash:0.,jets:[0.;6]}.draw(m,eye,high);
    }

    if let Some((home, up, loaded)) = view.home
        && (loaded || (home - eye).length_sq() > 32.0 * 32.0)
        && (home - eye).length_sq() < 420.0 * 420.0
    {
        let u = up.cross(V3::RIGHT).unit_or(V3::FORWARD);
        let v = up.cross(u);
        let nickel = ([0.25, 0.30, 0.35], [0.87, 0.38, 0.0, 0.0]);
        let paint = ([0.96, 0.43, 0.065], [0.32, 0.45, 0.05, 0.0]);
        for k in 0..8 {
            let a = std::f64::consts::TAU * f64::from(k) / 8.0;
            let r = u * a.cos() + v * a.sin();
            let side = up.cross(r);
            let buoy = home + r * 30.0;
            add_dyn_box(m, buoy, r, side, up, [0.39, 0.57, 1.55], nickel);
            for sign in [-1.0, 1.0] {
                add_dyn_box(m, buoy + up * (1.4 * sign), r, side, up, [0.51, 0.63, 0.25], paint);
            }
            for j in 0..3 {
                let wave = (time * 1.5 - f64::from(j) / 3.0).rem_euclid(1.0);
                let lamp = if loaded { ([0.08, 0.98, 0.61], [0.08, 0.3, 0.9 + 4.0 * (1.0 - wave as f32).powi(3), 0.0]) }
                    else { ([0.35, 0.73, 0.98], [0.20, 0.3, 0.44, 0.0]) };
                let point = buoy + up * (0.76 - f64::from(j) * 0.76);
                add_dyn_box(m, point, r, side, up, [0.45, 0.61, 0.14], lamp);
            }
        }
    }

    if let Some((centre,axis,up)) = view.freight
        && (centre-eye).length_sq()<900.*900. {
        let side = axis.cross(up);
        let frame = ([0.083,0.098,0.11],[0.75,0.46,0.,0.]);
        let ceramic = ([0.54,0.51,0.43],[0.38,0.55,0.,0.]);
        let rust = ([0.49,0.124,0.031],[0.52,0.58,0.,0.]);
        let hazard = ([0.78,0.39,0.052],[0.42,0.45,0.,0.]);
        let close = (centre-eye).length_sq() < 165.*165.;
        // Two pressure hoops, recessed freight cassettes, armoured transfer
        // shoes and chase lights facing both incoming claim routes.
        for sign in [-1.,1.] {
            // Tension bands close the gaps between the cassette rails.
            add_ring(m,centre+axis*(sign*6.34),up,side,axis,31.95,0.61,32,frame);
            add_ring(m,centre+axis*(sign*6.95),up,side,axis,31.5,0.23,32,ceramic);
            add_ring(m,centre+axis*(sign*6.8),up,side,axis,24.,1.25,24,frame);
            add_ring(m,centre+axis*(sign*7.45),up,side,axis,22.55,0.38,24,ceramic);
        }
        for i in 0..16 {
            let a = f64::from(i)*std::f64::consts::TAU/16.;
            let r = up*a.cos()+side*a.sin();
            let t = axis.cross(r);
            let at = centre+r*27.4;
            let paint = match i%4 { 0 => hazard, 1|2 => rust, _ => ceramic };
            add_dyn_box(m,at,t,r,axis,[4.82,3.36,5.86],paint);
            add_dyn_box(m,at+r*3.55,t,r,axis,[4.13,0.41,5.52],frame);
            add_dyn_box(m,at-r*4.37,t,r,axis,[4.26,1.04,6.36],frame);
            for s in [-1.,1.] {
                let face = at+axis*(s*6.12);
                add_dyn_box(m,face,t,r,axis,[4.48,2.97,0.32],frame);
                add_dyn_box(m,face+axis*(s*0.43),t,r,axis,[3.88,2.36,0.21],paint);
                add_dyn_box(m,at+t*(s*4.95),t,r,axis,[0.33,4.1,7.04],frame);
                if i%4==0 {
                    let lock = face+r*2.43+axis*(s*0.94);
                    add_dyn_box(m,lock,t,r,axis,[2.45,0.73,0.54],ceramic);
                    add_dyn_box(m,lock+axis*(s*0.58),t,r,axis,[1.93,0.33,0.12],frame);
                }
                if close {
                    for k in -2..=2 {
                        add_dyn_box(m,face+axis*(s*0.72)+t*(k as f64*1.42),t,r,axis,[0.12,2.17,0.14],frame);
                    }
                    for h in [-1.,1.] {
                        add_dyn_box(m,face+r*(2.68*h)+axis*(s*0.47),t,r,axis,[3.95,0.12,0.16],ceramic);
                    }
                }
                let pulse = (time*1.2-f64::from(i%4)*0.25).rem_euclid(1.);
                let lamp = if view.bay_beacon {
                    ([0.12,0.91,0.54],[0.,0.25,2.+6.*(1.-pulse as f32).powi(3),0.])
                } else { ([0.78,0.86,0.96],[0.,0.22,1.8,0.]) };
                add_dyn_box(m,centre+r*23.85+axis*(s*8.12),t,r,axis,[2.65,0.30,0.14],lamp);
            }
            if close {
                for k in -2..=2 {
                    add_dyn_box(m,centre+r*21.94+axis*(k as f64*2.1),t,r,axis,[3.85,0.24,0.34],ceramic);
                }
            }
        }
    }

    // 4. Pickups, Keys, Stranded Miner Escape Pods & Quad Upgrade.
    for pk in &view.pickups {
        if (pk.pos - eye).length_sq() > near_small {
            continue;
        }
        let bob = (time * 2.4 + pk.pos.x * 0.1).sin() * 1.1;
        let spin = time * 1.8 + pk.pos.z * 0.1;
        let p = pk.pos + V3::UP * bob;
        let u = V3::RIGHT * spin.cos() + V3::FORWARD * spin.sin();
        let v = -V3::RIGHT * spin.sin() + V3::FORWARD * spin.cos();
        if pk.kind <= 2 {
            // Shield / Energy / Charge cell: machined end-caps + glowing crystal core + collar ring.
            let (rad, core_mat) = match pk.kind {
                0 => (2.4, ([0.14, 0.72, 1.0], [0.42, 0.10, 0.92, 3.0])),    // Shield cell
                1 => (2.4, ([1.0, 0.76, 0.16], [0.42, 0.10, 0.92, 3.0])),    // Energy core
                _ => (2.6, ([0.98, 0.40, 0.08], [0.42, 0.14, 0.88, 3.0])),   // Blasting charges
            };
            add_octahedron(m, p, u, V3::UP, v, [rad * 0.72, rad * 1.18, rad * 0.72], core_mat);
            for s in [-1.0_f64, 1.0] {
                add_spire(m, p + V3::UP * (s * rad * 0.72), u, v, V3::UP * s, rad * 0.82, rad * 0.48, rad * 0.56, 6, cap_steel);
            }
            add_ring(m, p, u, v, V3::UP, rad * 0.96, 0.22, 8, cap_steel);
        } else if pk.kind == 5 {
            // Stranded Miner Escape Pod: cylindrical cryo-capsule + viewport dome + 3 fins + distress ring.
            let pulse = (0.72 + 0.28 * (time * 4.5 + pk.pos.x).sin()) as f32;
            let beacon = ([0.14, 0.92, 0.42], [0.25, 0.12, 1.25 * pulse, 3.0]);
            let dome = ([0.42, 0.92, 1.0], [0.22, 0.08, 0.95, 3.0]);
            add_spire(m, p - V3::UP * 3.2, u, v, V3::UP, 2.35, 2.15, 5.2, 8, ([0.76, 0.80, 0.84], [0.78, 0.26, 0.0, 1.0]));
            add_spire(m, p + V3::UP * 2.0, u, v, V3::UP, 2.15, 0.35, 2.4, 8, dome);
            add_spire(m, p - V3::UP * 3.2, u, v, -V3::UP, 2.35, 1.15, 1.4, 8, cap_steel);
            for k in 0..3 {
                let fa = spin + (k as f64) * std::f64::consts::TAU / 3.0;
                let fr = V3::RIGHT * fa.cos() + V3::FORWARD * fa.sin();
                let ft = -V3::RIGHT * fa.sin() + V3::FORWARD * fa.cos();
                add_spire(m, p - V3::UP * 2.4 + fr * 1.9, ft, V3::UP, fr, 0.85, 0.12, 2.1, 4, cap_steel);
            }
            add_ring(m, p, u, v, V3::UP, 6.6, 0.36, 10, beacon);
        } else {
            // Blue / Gold Access Keys & Quad-Cannon Upgrade: collar + crystal core + counter-tilted gyro ring.
            let (rad, mat) = match pk.kind {
                3 => (4.0, ([0.12, 0.56, 1.0], [0.55, 0.08, 1.30, 3.0])),    // Blue Key
                4 => (4.0, ([1.0, 0.70, 0.12], [0.55, 0.08, 1.30, 3.0])),    // Gold Key
                _ => (3.5, ([0.80, 0.26, 1.0], [0.55, 0.10, 1.25, 3.0])),    // Quad-Cannon Upgrade
            };
            add_octahedron(m, p, u, V3::UP, v, [rad * 0.82, rad * 1.38, rad * 0.82], mat);
            add_ring(m, p, u, v, V3::UP, rad * 1.15, 0.28, 8, cap_steel);
            let gs = -time * 2.3;
            let gu = u * gs.cos() + V3::UP * gs.sin();
            let gv = -u * gs.sin() + V3::UP * gs.cos();
            add_ring(m, p, u, v, V3::UP, rad * 1.65, 0.34, 10, mat);
            add_ring(m, p, gu, gv, v, rad * 1.38, 0.22, 8, cap_steel);
        }
    }

    // 5. Sticky Glow Flares.
    for fl in &view.flares {
        if (fl.pos - eye).length_sq() > near_small {
            continue;
        }
        let pulse = 0.8 + 0.2 * (time * 12.0 + fl.pos.y).sin() as f32;
        add_octahedron(m, fl.pos, V3::RIGHT, V3::UP, V3::FORWARD, [0.95, 0.95, 0.95], ([1.0, 0.82, 0.42], [0.0, 0.2, 4.5 * pulse, 0.0]));
    }

    // 6. Live bolts & blasting charges.
    for b in &view.bolts {
        if (b.pos - eye).length_sq() > near_actor {
            continue;
        }
        let dir = b.vel.unit_or(V3::FORWARD);
        let ref_v = if dir.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
        let ax = dir.cross(ref_v).unit();
        let ay = ax.cross(dir).unit();
        // A streak with a point at both ends, as thin as a finger near the muzzle and never thinner than the eye can
        // follow: it must not cover what it is aimed at.
        let seen = 0.0016 * (b.pos - eye).length();
        let (wide, long, mat) = if b.hostile {
            (0.10, 2.6, ([1.0, 0.26, 0.08], [0.0, 0.2, 9.0, 0.0]))
        } else if b.heavy {
            (0.26, 0.8, ([1.0, 0.72, 0.20], [0.0, 0.2, 9.0, 0.0]))
        } else {
            (0.055, 2.3, ([0.40, 0.94, 1.0], [0.0, 0.2, 7.0, 0.0]))
        };
        let w = f64::max(wide, seen);
        add_octahedron(m, b.pos, ax, ay, dir, [w, w, long], mat);
    }

    // 6b. Embedded asymmetric multi-shard crystal geodes / mineral veins.
    for vn in &view.veins {
        if (vn.pos - eye).length_sq() > near_small {
            continue;
        }
        let up = vn.normal.unit_or(V3::UP);
        let hint = if up.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
        let u = up.cross(hint).unit();
        let v = up.cross(u).unit();
        let col = vein_color(vn.kind);
        let rich = vn.richness.clamp(0.30, 1.0) as f64;
        // Broken breccia with thin plates of metal following the vein, set low into the host rock.
        let phase = vn.pos.x*0.137 + vn.pos.z*0.173;
        let run = u*phase.cos() + v*phase.sin();
        let cross = up.cross(run);
        for k in -5..=5 {
            let t = f64::from(k);
            let w = (1.0-t.abs()*0.13)*rich;
            let bend = (phase+t*1.76).sin();
            let at = vn.pos + run*(t*0.89) + cross*(bend*0.64);
            let edge = (run+cross*(0.33*bend)+up*(0.32*(t+phase).cos())).unit();
            let across = up.cross(edge).unit();
            let normal = edge.cross(across);
            let matrix = ([0.066,0.059,0.053],[0.34,0.76,0.,0.]);
            add_octahedron(m,at-up*0.32,edge,across,normal,[1.16,1.72*w,1.36*w],matrix);
            for j in [-1.,1.] {
                let facet = (across+edge*(0.32*j)+normal*(j*0.5)).unit();
                let long = normal.cross(facet).unit();
                let metal = (col.map(|c| c*0.8),[0.78,0.29,0.13,1.]);
                add_octahedron(m,at+up*(w*0.83-0.34)+across*(0.34*j*w),long,facet,long.cross(facet),
                    [0.72+0.38*w,0.45*w,0.27*w],metal);
            }
        }
    }

    // 6c. Tumbling physical ore crystal gems drifting in zero-G.
    for ore in &view.ore {
        if (ore.pos - eye).length_sq() > near_small {
            continue;
        }
        let (ax, ay, az) = (ore.att.right(), ore.att.up(), ore.att.forward());
        let col = vein_color(ore.kind);
        // Closed fracture surfaces. The ejection tilt is conserved by the
        // spin about world up, so the shape stays stable when another pod
        // collects a neighbouring piece or the ore list is compacted.
        let phase = 3.7*ax.y + 1.9*az.y + f64::from(ore.kind);
        let ring = |i: usize, layer: usize| {
            let angle = std::f64::consts::TAU * (i%8) as f64/8.;
            let (sn,cs) = angle.sin_cos();
            let rough = (angle*3.+phase).sin();
            let r = 1.+0.23*rough+0.09*(5.*angle-phase).cos();
            let (h,w,skew) = match layer {
                0 => (-0.87,0.,-0.36),
                1 => (-0.51+0.13*sn,0.87,-0.24),
                2 => (-0.09+0.18*cs,1.,0.),
                3 => (0.43+0.15*rough,0.78,0.07),
                _ => (0.79,0.,0.32),
            };
            v3(cs*r*w*1.29+skew,h,sn*r*w*0.85)
        };
        let mut facet = |a:V3,b:V3,c:V3| {
            let rotate = |v:V3| ax*v.x+ay*v.y+az*v.z;
            let normal = rotate((b-a).cross(c-a).unit()).to_f32();
            let base = m.vertices.len() as u32;
            for q in [a,b,c] {
                // Material 5 uses these channels as body coordinates, avoiding
                // world-space texture swimming while the piece tumbles.
                let pbr = [q.x as f32,q.y as f32,q.z as f32,5.];
                m.vertices.push(PropVertex { pos:(ore.pos+rotate(q)).to_f32(),normal,color:col,pbr });
            }
            m.indices.extend_from_slice(&[base,base+1,base+2]);
        };
        for i in 0..8 {
            for layer in 0..4 {
                let a = ring(i,layer);
                let b = ring(i+1,layer);
                let c = ring(i+1,layer+1);
                let d = ring(i,layer+1);
                if layer != 3 { facet(a,d,c); }
                if layer != 0 { facet(a,c,b); }
            }
        }
    }

    // 6d. Sleek tapered glowing Mining Beams & slender cyan tractor-scoop tethers.
    for b in &view.beams {
        let own = !view.observing && view.pallet.is_none() && (b.start-eye).length_sq() < 3.6*3.6;
        let start = if own { tools[usize::from(b.width <= 0.14)] } else { b.start };
        let delta = b.end - start;
        let len = delta.length();
        if len < 0.25 {
            continue;
        }
        let dir = delta / len;
        let ref_v = if dir.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
        let ax = dir.cross(ref_v).unit();
        let ay = ax.cross(dir).unit();
        let is_mining = b.width > 0.14;
        let w = if is_mining { 0.048 } else { 0.028 };
        let core_mat = ([1.0, 0.98, 0.92], [0.0, 0.2, 10.5, 0.0]);
        let glow_mat = (b.color, [0.0, 0.2, 4.8, 0.0]);
        add_spire(m, start, ax, ay, dir, w * 0.42, w * 0.26, len, 6, core_mat);
        add_spire(m, start, ax, ay, dir, w * 0.95, w * 0.55, len, 6, glow_mat);
        // A moving observer can pass a cached impact during its ten-tick decay.
        // Limit its angular radius to avoid occluding the cockpit at close range.
        let distance=(b.end-eye).length();
        if b.contact && distance>1. {
            let size=(0.011*distance).min(0.42);
            add_octahedron(m,b.end,ax,ay,dir,[size,size,0.62*size],core_mat);
        }
    }

    // The smaller droplets travel faster and lose incandescence first. Stretch
    // them along velocity over a short shutter interval. Larger plates tumble.
    for chip in &view.spall {
        if (chip.pos-eye).length_sq() > 230.*230. { continue; }
        let age = f64::from(chip.age)*guns_core::DT;
        let fade = (f64::from(chip.lifetime.saturating_sub(chip.age))/23.).min(1.);
        let size = chip.size*fade;
        let dir = chip.vel.unit();
        let side = dir.cross(if dir.y.abs() > 0.9 { V3::RIGHT } else { V3::UP }).unit();
        let up = dir.cross(side);
        let spin = chip.phase + age*(3.4+2.1*chip.phase.sin());
        let (sn,cs) = spin.sin_cos();
        if chip.size > 0.12 {
            let a = side*cs+dir*sn;
            let b = up.cross(a);
            let heat = (1.-age*2.2).max(0.).powi(3) as f32;
            // An irregular wedge, with a sheared end and a sloping split face.
            // Eight triangles, the same cost as the small droplets.
            let skew = chip.phase.cos()*0.38;
            let points = [v3(-1.48,0.66,-0.34),v3(1.13,0.74,-0.28),v3(1.47,-0.59,0.04),
                v3(-0.62,-0.73,-0.45),v3(-0.92,0.28,0.54+skew),v3(0.86,0.12,0.36)];
            let base_pos = |q:V3| (a*q.x + b*q.y + up*q.z)*size;
            for face in [[0,1,2],[0,2,3],[0,4,5],[0,5,1],[1,5,2],[2,5,4],[2,4,3],[3,4,0]] {
                let [p,q,r] = face.map(|i| base_pos(points[i]));
                let normal = (q-p).cross(r-p).unit().to_f32();
                let base = m.vertices.len() as u32;
                for i in face {
                    let body = points[i];
                    let pos = (chip.pos+base_pos(body)).to_f32();
                    let pbr = [body.x as f32,body.y as f32,body.z as f32,6.];
                    m.vertices.push(PropVertex { pos,normal,color:[heat,0.,0.],pbr });
                }
                m.indices.extend_from_slice(&[base,base+1,base+2]);
            }
        } else {
            let heat = (1.-age*1.92).max(0.).powi(2) as f32;
            let slag = ([0.16+heat*0.84,0.10+heat*heat*0.62,0.05],[0.32,0.46,heat*9.,0.]);
            let streak = size+chip.vel.length()*0.009*fade;
            add_octahedron(m,chip.pos,side,up,dir,[size,size*0.68,streak],slag);
        }
    }

    // Each burst occupies a world-space volume. The shader integrates hot gas
    // through the box. The fragments keep their own inertial paths and spins.
    for e in &view.explosions {
        let age = f64::from(e.age.clamp(0.,1.));
        let size = f64::from(e.radius);
        let radius = size*(0.19+0.84*age.sqrt());
        if age < 0.74 {
            add_dyn_box(m,e.pos,V3::RIGHT,V3::UP,V3::FORWARD,[radius;3],
                (e.pos.to_f32(),[radius as f32,e.age,e.color[1],-7.]));
        }
        let seed = e.pos.x*0.48+e.pos.z*0.17;
        for i in 0..76 {
            let n = f64::from(i);
            let phi = seed+n*2.399963;
            let y = (n+0.5)/38.-1.;
            let side = (1.-y*y).sqrt();
            let dir = v3(phi.cos()*side,y,phi.sin()*side);
            let a = dir.cross(V3::UP).unit();
            let b = dir.cross(a);
            let speed = 0.8+1.35*(1.+(phi*7.27).sin());
            let pos = e.pos+dir*(size*(0.06+age*speed));
            if i%6 == 0 {
                let roll = phi+age*(9.+n*0.21);
                let u = a*roll.cos()+dir*roll.sin();
                let v = dir*roll.cos()-a*roll.sin();
                let extent = size*0.037*(1.-age*age);
                add_dyn_box(m,pos,u,b,v,[extent,extent*0.19,extent*1.81],
                    ([0.31,0.27,0.22],[0.76,0.33,0.16,0.]));
            } else {
                let life = 1.-age;
                let w = size*(0.004+0.004*(n*2.7).cos().abs())*life;
                add_octahedron(m,pos,a,b,dir,[w,w,size*speed*0.048*life],
                    ([1.,0.28+0.41*life as f32,0.07],[0.,0.25,24.*(life*life) as f32,0.]));
            }
        }
    }
}

#[cfg(all(test,any(target_vendor="apple",target_os="linux")))]
#[test]
fn space_shader_parses_and_validates_without_a_gpu() {
    use wgpu::naga::{front::wgsl,valid::{Capabilities,ValidationFlags,Validator}};
    let source=include_str!("shaders/space.wgsl");
    let module=wgsl::parse_str(source).unwrap_or_else(|e|panic!("{}",e.emit_to_string(source)));
    Validator::new(ValidationFlags::all(),Capabilities::empty()).validate(&module)
        .unwrap_or_else(|e|panic!("{}",e.emit_to_string(source)));
}
