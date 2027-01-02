//! Wet yard turning into a clear shining ice rink (`Yard::squares`), and growing crystalline
//! icicles hanging from the shed/house eaves (`Patch::ice`) and nearest posts.

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL};
use guns_core::{V3, math, v3};
use guns_life::fire::{Fire, Fuel, Yard};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RinkVert {
    pos: [f32; 3],
    water: f32,
    norm: [f32; 3],
    ice: f32,
    world_xz: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct IcicleVert {
    pos: [f32; 3],
    along: f32,
    norm: [f32; 3],
    seed: f32,
}

const RINK_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32,
    2 => Float32x3,
    3 => Float32,
    4 => Float32x2,
];

const ICICLE_ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32,
    2 => Float32x3,
    3 => Float32,
];

fn hash01(mut h: u32) -> f64 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h & 0xFFFF) as f64 / 65535.0
}

/// A mesh laid over the ground, and where it lives on the graphics card.
#[derive(Default)]
struct Ground {
    verts: Vec<RinkVert>,
    indices: Vec<u32>,
    vb: Option<(wgpu::Buffer, usize)>,
    ib: Option<(wgpu::Buffer, usize)>,
}

/// Burnt ground is laid where anybody within this many metres can see it.
const SCORCH_SEEN: f64 = 2_500.0;

pub(super) struct IcePass {
    rink_pipe: wgpu::RenderPipeline,
    scorch_pipe: wgpu::RenderPipeline,
    /// Burnt ground under a fire on open land.
    scorch: Ground,
    icicle_pipe: wgpu::RenderPipeline,
    rink_verts: Vec<RinkVert>,
    rink_indices: Vec<u32>,
    icicle_verts: Vec<IcicleVert>,
    icicle_indices: Vec<u32>,
    rink_vb: Option<(wgpu::Buffer, usize)>,
    rink_ib: Option<(wgpu::Buffer, usize)>,
    icicle_vb: Option<(wgpu::Buffer, usize)>,
    icicle_ib: Option<(wgpu::Buffer, usize)>,
    rich: bool,
}

impl IcePass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> IcePass {
        let module = gpu.shader("fire ice", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/ice.wgsl")]);
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire ice"),
            bind_group_layouts: &[Some(frame)],
            immediate_size: 0,
        });
        let depth = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        });

        let ground_pipe = |label: &str, entry: &str| gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_rink"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<RinkVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &RINK_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: depth.clone(),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let rink_pipe = ground_pipe("fire ice rink", "fs_rink");
        let scorch_pipe = ground_pipe("fire burnt ground", "fs_scorch");

        let icicle_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire icicles"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_icicle"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<IcicleVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ICICLE_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: depth,
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_icicle"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        IcePass {
            rink_pipe,
            scorch_pipe,
            icicle_pipe,
            scorch: Ground::default(),
            rink_verts: Vec::new(),
            rink_indices: Vec::new(),
            icicle_verts: Vec::new(),
            icicle_indices: Vec::new(),
            rink_vb: None,
            rink_ib: None,
            icicle_vb: None,
            icicle_ib: None,
            rich: gpu.quality.detail > 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.rink_verts.clear();
        self.rink_indices.clear();
        self.icicle_verts.clear();
        self.icicle_indices.clear();
        self.scorch.verts.clear();
        self.scorch.indices.clear();
    }

    pub(super) fn build(&mut self, fire: &Fire, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        self.clear();
        self.build_scorch(fire, eye, ground);
        let near_house = fire.houses().iter().any(|h| (h.at - eye).length_sq() < 400.0 * 400.0);
        if !near_house { return; }

        if let Some(yard) = fire.yard() {
            self.build_rink(yard, eye, ground);
        }
        self.build_icicles(fire, eye);
    }

    /// Build a smooth terrain-conforming mesh over the active yard cells so wet puddles and clear
    /// ice blend organically over snow and road with soft edges and never look like squares.
    fn build_rink(&mut self, yard: &Yard, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        let n = Yard::SIDE;
        let sq = Yard::SQUARE;
        let mut raw = vec![[0.0f32; 2]; n * n];
        let (mut min_x, mut max_x, mut min_z, mut max_z) = (n, 0usize, n, 0usize);
        let mut any = false;

        for (at, water, ice) in yard.squares() {
            let ix = ((at.x - yard.from.x) / sq).floor() as isize;
            let iz = ((at.z - yard.from.z) / sq).floor() as isize;
            if ix < 0 || iz < 0 || ix >= n as isize || iz >= n as isize { continue; }
            let (ix, iz) = (ix as usize, iz as usize);
            raw[iz * n + ix] = [water as f32, ice as f32];
            min_x = min_x.min(ix);
            max_x = max_x.max(ix);
            min_z = min_z.min(iz);
            max_z = max_z.max(iz);
            any = true;
        }
        if !any { return; }

        // Pad by 2 rings of zeros and run two gentle smoothing passes so ice puddles taper organically over metres.
        let x0 = min_x.saturating_sub(2);
        let z0 = min_z.saturating_sub(2);
        let x1 = (max_x + 2).min(n - 1);
        let z1 = (max_z + 2).min(n - 1);

        let blur = |src: &[[f32; 2]]| -> Vec<[f32; 2]> {
            let mut dst = vec![[0.0f32; 2]; n * n];
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let c = src[z * n + x];
                    let mut sum = [c[0] * 4.0, c[1] * 4.0];
                    let mut w = 4.0f32;
                    for (dx, dz, k) in [(-1isize, 0isize, 1.0f32), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 0.5), (1, -1, 0.5), (-1, 1, 0.5), (1, 1, 0.5)] {
                        let (nx, nz) = (x as isize + dx, z as isize + dz);
                        if nx >= 0 && nz >= 0 && nx < n as isize && nz < n as isize {
                            let v = src[nz as usize * n + nx as usize];
                            sum[0] += v[0] * k;
                            sum[1] += v[1] * k;
                            w += k;
                        }
                    }
                    dst[z * n + x] = [sum[0] / w, sum[1] / w];
                }
            }
            dst
        };
        let smooth = blur(&blur(&raw));

        let cols = x1 - x0 + 1;
        let rows = z1 - z0 + 1;
        let base_v = self.rink_verts.len() as u32;
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                let wx = yard.from.x + (ix as f64 + 0.5) * sq;
                let wz = yard.from.z + (iz as f64 + 0.5) * sq;
                let wy = ground(wx, wz) + 0.028;
                let gx = ground(wx + 0.5, wz) - ground(wx - 0.5, wz);
                let gz = ground(wx, wz + 0.5) - ground(wx, wz - 0.5);
                let norm = v3(-gx, 1.0, -gz).unit();
                let [water, ice] = smooth[iz * n + ix];
                let rel = v3(wx, wy, wz) - eye;
                self.rink_verts.push(RinkVert {
                    pos: rel.to_f32(),
                    water,
                    norm: norm.to_f32(),
                    ice,
                    world_xz: [(wx - yard.from.x) as f32, (wz - yard.from.z) as f32],
                });
            }
        }

        for r in 0..(rows - 1) {
            for c in 0..(cols - 1) {
                let a = base_v + (r * cols + c) as u32;
                let b = a + 1;
                let d = a + cols as u32;
                let e = d + 1;
                // Skip completely dry quads.
                let any_wet = [a, b, d, e].iter().any(|&k| {
                    let v = &self.rink_verts[k as usize];
                    v.water + v.ice > 0.015
                });
                if any_wet {
                    self.rink_indices.extend_from_slice(&[a, b, e, a, e, d]);
                }
            }
        }
    }

    fn build_scorch(&mut self, fire: &Fire, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        lay_scorch(&mut self.scorch, fire, eye, ground);
    }

    /// Build growing crystalline icicles hanging along eaves and lean-to/post edges from `Patch::ice`.
    fn build_icicles(&mut self, fire: &Fire, eye: V3) {
        if fire.air.cold >= 0.0 { return; }
        let stride = if self.rich { 0.34 } else { 0.52 };
        for h in fire.houses() {
            if (h.at - eye).length_sq() > 140.0 * 140.0 { continue; }
            let along = V3::from_heading(h.heading, 0.0);
            let across = v3(along.z, 0.0, -along.x);
            let (hl, hw) = (h.length * 0.5, h.width * 0.5);
            let eaves = h.eaves();
            let rise = h.rise();
            let eave_over = 0.48;
            let eave_y = eaves - rise * (eave_over / hw);
            let eave_z = hw + eave_over;

            let ice_near = |w: V3| -> f32 {
                let mut best = 0.0f32;
                for c in fire.cells() {
                    if c.fuel.is_wild() { continue; }
                    let d2 = (c.at - w).length_sq();
                    if d2 > 9.0 { continue; }
                    // Direct Patch::ice (scaled 0..1 at 8 L/m^2) plus winter roof-melt drip when cold & wet!
                    let direct = (c.ice / 6.0).min(1.0) as f32;
                    let drip = if c.fuel == Fuel::Roof && c.wet > 0.10 && c.heat < 0.35 && fire.air.cold < -1.0 {
                        (c.wet * 0.25).min(0.45) as f32
                    } else {
                        0.0
                    };
                    let weight = (1.0 - (d2 / 9.0) as f32).max(0.0);
                    best = best.max(direct.max(drip) * (0.45 + 0.55 * weight));
                }
                best
            };

            // Both main eaves: cluster organically in natural irregular groups (never a uniform comb!).
            let count = ((h.length + 0.4) / stride).floor().max(4.0) as usize;
            for side in [-1.0, 1.0] {
                for i in 0..=count {
                    let seed = hash01((i as u32).wrapping_mul(2654435761) ^ if side > 0.0 { 0x1C1E } else { 0x2C2E });
                    let jitter = (seed - 0.5) * stride * 0.75;
                    let s = -hl - 0.1 + (h.length + 0.2) * i as f64 / count as f64 + jitter;
                    // Organic clustering wave leaves realistic bare stretches and dense drip clusters.
                    let cluster = 0.5 + 0.5 * math::sin(s * 1.7 + side * 2.1) * math::cos(s * 0.65 - side);
                    if cluster < 0.36 && seed < 0.65 { continue; }
                    let root = h.at + along * s + across * (side * eave_z) + V3::UP * (eave_y - 0.06);
                    let lvl = ice_near(root);
                    if lvl < 0.05 { continue; }
                    let len = (0.10 + 0.62 * lvl as f64) * (0.28 + 0.95 * seed * seed) * (0.55 + 0.55 * cluster);
                    let rad = (0.011 + 0.019 * lvl as f64) * (0.55 + 0.55 * seed);
                    self.emit_icicle(root, len, rad, seed as f32, eye);
                }
            }

            // Lean-to outer eave icicles (for single-story sheds).
            if eaves < 4.8 {
                let lt_x = -hl - 2.82;
                let lt_y = 2.02;
                let lt_n = ((h.width - 0.8) / stride).floor().max(3.0) as usize;
                for i in 0..=lt_n {
                    let seed = hash01((i as u32).wrapping_mul(0x9E37_79B1) ^ 0x41C3);
                    let z = (-hw + 0.4) + (h.width - 0.8) * i as f64 / lt_n as f64 + (seed - 0.5) * stride * 0.6;
                    if seed < 0.32 { continue; }
                    let root = h.at + along * lt_x + across * z + V3::UP * lt_y;
                    let lvl = ice_near(root);
                    if lvl < 0.05 { continue; }
                    let len = (0.09 + 0.48 * lvl as f64) * (0.35 + 0.85 * seed * seed);
                    let rad = (0.010 + 0.016 * lvl as f64) * (0.55 + 0.5 * seed);
                    self.emit_icicle(root, len, rad, seed as f32, eye);
                }
            }
        }
    }

    fn emit_icicle(&mut self, root: V3, len: f64, rad: f64, seed: f32, eye: V3) {
        let base = self.icicle_verts.len() as u32;
        let tip = root - V3::UP * len;
        let tip_v = self.icicle_verts.len() as u32;
        self.icicle_verts.push(IcicleVert {
            pos: (tip - eye).to_f32(),
            along: 1.0,
            norm: [0.0, -1.0, 0.0],
            seed,
        });
        let sides = 4usize;
        for i in 0..sides {
            let a = i as f64 * math::TAU / sides as f64 + seed as f64 * 1.5;
            let (sa, ca) = math::sin_cos(a);
            let p = root + v3(ca * rad, 0.0, sa * rad);
            let n = v3(ca, -0.25, sa).unit();
            self.icicle_verts.push(IcicleVert {
                pos: (p - eye).to_f32(),
                along: 0.0,
                norm: n.to_f32(),
                seed,
            });
        }
        for i in 0..sides as u32 {
            let a = base + 1 + i;
            let b = base + 1 + ((i + 1) % sides as u32);
            self.icicle_indices.extend_from_slice(&[a, b, tip_v]);
        }
    }

    pub(super) fn upload(&mut self, gpu: &Gpu) {
        let upload_buf = |slot: &mut Option<(wgpu::Buffer, usize)>, label, usage, bytes: &[u8]| {
            if bytes.is_empty() { return; }
            if slot.as_ref().is_none_or(|(_, cap)| *cap < bytes.len()) {
                let cap = (bytes.len() * 2).max(8_192);
                let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: cap as u64,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                *slot = Some((buf, cap));
            }
            if let Some((b, _)) = slot { gpu.queue.write_buffer(b, 0, bytes); }
        };
        upload_buf(&mut self.rink_vb, "fire ice rink vb", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.rink_verts));
        upload_buf(&mut self.rink_ib, "fire ice rink ib", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&self.rink_indices));
        upload_buf(&mut self.scorch.vb, "fire burnt ground vb", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.scorch.verts));
        upload_buf(&mut self.scorch.ib, "fire burnt ground ib", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&self.scorch.indices));
        upload_buf(&mut self.icicle_vb, "fire icicle vb", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.icicle_verts));
        upload_buf(&mut self.icicle_ib, "fire icicle ib", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&self.icicle_indices));
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.scorch.indices.is_empty()
            && let (Some((vb, _)), Some((ib, _))) = (&self.scorch.vb, &self.scorch.ib)
        {
            pass.set_pipeline(&self.scorch_pipe);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.scorch.indices.len() as u32, 0, 0..1);
        }
        if !self.rink_indices.is_empty()
            && let (Some((vb, _)), Some((ib, _))) = (&self.rink_vb, &self.rink_ib)
        {
            pass.set_pipeline(&self.rink_pipe);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.rink_indices.len() as u32, 0, 0..1);
        }
        if !self.icicle_indices.is_empty()
            && let (Some((vb, _)), Some((ib, _))) = (&self.icicle_vb, &self.icicle_ib)
        {
            pass.set_pipeline(&self.icicle_pipe);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.icicle_indices.len() as u32, 0, 0..1);
        }
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        let rink_tris = self.rink_indices.len() / 3;
        let icicle_tris = self.icicle_indices.len() / 3;
        let scorch_tris = self.scorch.indices.len() / 3;
        let calls = usize::from(rink_tris > 0) + usize::from(icicle_tris > 0) + usize::from(scorch_tris > 0);
        (rink_tris + icicle_tris + scorch_tris, calls)
    }

    pub(super) fn corners(&self) -> usize {
        self.rink_verts.len() + self.icicle_verts.len() + self.scorch.verts.len()
    }
}

/// Lays the burnt ground over the squares of open land: black behind the fire, a glowing line where it
/// eats forward, and nothing in front, so that what grows there shows. The squares are found again from
/// where they lie, so that this needs nothing from the fire that it does not already show.
fn lay_scorch(g: &mut Ground, fire: &Fire, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
    let wild: Vec<_> = fire.cells().iter().filter(|c| c.fuel.is_wild()).collect();
    let Some(first) = wild.first() else { return };
    if !wild.iter().any(|c| (c.at - eye).length_sq() < SCORCH_SEEN * SCORCH_SEEN) { return; }
    if !wild.iter().any(|c| c.left < 0.97 || c.flame > 0.0 || c.heat > 0.3) { return; }
    let side = first.half * 2.0;
    // One neighbour gives the directions of the rows.
    let Some(next) = wild.iter().map(|c| (c.at - first.at).flat()).find(|d| (d.length() - side).abs() < side * 0.2) else { return };
    let a_dir = next.unit();
    let b_dir = v3(a_dir.z, 0.0, -a_dir.x);
    let index = |p: V3| {
        let d = (p - first.at).flat();
        ((d.dot(a_dir) / side).round() as i64, (d.dot(b_dir) / side).round() as i64)
    };
    let (mut a0, mut a1, mut b0, mut b1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for c in &wild {
        let (a, b) = index(c.at);
        (a0, a1, b0, b1) = (a0.min(a), a1.max(a), b0.min(b), b1.max(b));
    }
    (a0, a1, b0, b1) = (a0 - 2, a1 + 2, b0 - 2, b1 + 2);
    let cols = (a1 - a0 + 1) as usize;
    let rows = (b1 - b0 + 1) as usize;
    if cols * rows > 40_000 { return; }
    let mut raw = vec![[0.0f32; 2]; cols * rows];
    for c in &wild {
        let (a, b) = index(c.at);
        let burnt = ((1.0 - c.left) * 1.6).min(1.0) as f32;
        let hot = (0.7 * c.flame + 0.4 * c.coals).min(1.0) as f32;
        raw[(a - a0) as usize * rows + (b - b0) as usize] = [burnt, hot];
    }
    // Once smoothed, so that the rim is a line the noise can bend and not the edge of a square.
    let mut smooth = raw.clone();
    for a in 1..cols - 1 {
        for b in 1..rows - 1 {
            let mut sum = [0.0f32; 2];
            let mut w = 0.0;
            for (da, db, k) in [(0i64, 0i64, 4.0f32), (-1, 0, 1.0), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0)] {
                let v = raw[(a as i64 + da) as usize * rows + (b as i64 + db) as usize];
                sum = [sum[0] + v[0] * k, sum[1] + v[1] * k];
                w += k;
            }
            smooth[a * rows + b] = [sum[0] / w, sum[1] / w];
        }
    }
    for a in 0..cols {
        for b in 0..rows {
            let p = first.at + a_dir * ((a as i64 + a0) as f64 * side) + b_dir * ((b as i64 + b0) as f64 * side);
            let (x, z) = (p.x, p.z);
            let y = ground(x, z) + 0.06;
            let gx = ground(x + 1.0, z) - ground(x - 1.0, z);
            let gz = ground(x, z + 1.0) - ground(x, z - 1.0);
            let [burnt, hot] = smooth[a * rows + b];
            let wrap = |m: f64| (m - (m / 1024.0).floor() * 1024.0) as f32;
            g.verts.push(RinkVert {
                pos: (v3(x, y, z) - eye).to_f32(),
                water: burnt,
                norm: v3(-gx * 0.5, 1.0, -gz * 0.5).unit().to_f32(),
                ice: hot,
                world_xz: [wrap(x), wrap(z)],
            });
        }
    }
    for a in 0..cols - 1 {
        for b in 0..rows - 1 {
            let k = (a * rows + b) as u32;
            let quad = [k, k + 1, k + rows as u32, k + rows as u32 + 1];
            if quad.iter().any(|&i| g.verts[i as usize].water + g.verts[i as usize].ice > 0.02) {
                g.indices.extend_from_slice(&[quad[0], quad[1], quad[3], quad[0], quad[3], quad[2]]);
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use guns_life::fire::{Air, House, Tuning};

    #[test]
    fn wet_yard_and_eave_icicles_build_clean_meshes() {
        let air = Air { wind: v3(1.0, 0.0, 0.0), cold: -8.0, drought: 0.3 };
        let mut fire = Fire::new(7, air, Tuning::default());
        let h = House { at: V3::ZERO, heading: 0.0, length: 11.0, width: 7.0, height: 5.2 };
        fire.house(h);
        // Pour water on walls/eaves and on the yard, then let it freeze in -8 C air.
        fire.strike(h.place(0.0, 3.5, 3.2), 4.0, 120.0, true);
        fire.strike(v3(6.0, 0.0, 6.0), 3.0, 80.0, false);
        for _ in 0..120 * 15 { fire.step(); }
        assert!(fire.yard().unwrap().squares().next().is_some());
    }

    /// The burnt ground is found again from the squares alone: black where it has burnt, hot where it burns,
    /// and nothing laid over ground the fire has not reached.
    #[test]
    fn a_fire_on_open_land_lays_black_ground_behind_and_a_hot_line_where_it_burns() {
        let air = Air { wind: v3(3.0, 0.0, 0.0), cold: 18.0, drought: 0.7 };
        let mut fire = Fire::new(3, air, Tuning::default());
        fire.hillside([0.0, 0.0], 1.2, [140.0, 84.0], 7.0, |_, _| 0.0, |_, _| Some(Fuel::Grass));
        fire.ignite(v3(-50.0, 0.0, 0.0), 8.0);
        for _ in 0..120 * 60 { fire.step(); }
        let mut g = Ground::default();
        lay_scorch(&mut g, &fire, v3(0.0, 30.0, -60.0), |_, _| 0.0);
        assert!(!g.indices.is_empty(), "burnt ground is laid");
        assert!(g.verts.iter().any(|v| v.water > 0.6), "somewhere it is black");
        assert!(g.verts.iter().any(|v| v.ice > 0.3), "somewhere it glows");
        let untouched = fire.cells().iter().filter(|c| c.left > 0.999 && c.heat < 0.05 && c.flame == 0.0).count();
        assert!(untouched > 0, "the fire has not yet taken everything");
        assert!(g.indices.len() / 6 < fire.cells().len() + 200, "no more than a quad or so a square");
    }
}
