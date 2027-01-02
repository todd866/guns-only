//! Fire smoke with weight, white steam where water hits, the distant leaning smoke column
//! visible from 2 km, rising swirling sparks, and flying embers from [`Fire::embers`].

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL};
use guns_core::{DT, V3, math, v3};
use guns_life::fire::{Fire, Spray};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SmokeRow {
    at: [f32; 4],
    tint: [f32; 4],
    under: [f32; 4],
    extra: [f32; 4],
    /// How the ground rises under it, east and north (metres a metre), so that it thins out where the
    /// ground comes up into it on a slope instead of being cut off there.
    ground: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ColVert {
    pos: [f32; 4],
    span: [f32; 4],
    tint: [f32; 4],
    under: [f32; 4],
    side: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SparkRow {
    head: [f32; 4],
    tail: [f32; 4],
}

const SMOKE_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
];

const COL_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
];

const SPARK_ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
];

const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};

pub(super) fn puff_cap(detail: u32) -> usize {
    match detail {
        0 => 72,
        1 => 140,
        _ => 200,
    }
}

pub(super) fn spark_cap(detail: u32) -> usize {
    match detail {
        0 => 84,
        1 => 200,
        _ => 320,
    }
}

/// How the ground rises at a place, east and north.
fn slope(ground: impl Fn(f64, f64) -> f64, at: V3) -> [f32; 4] {
    let gx = (ground(at.x + 2.0, at.z) - ground(at.x - 2.0, at.z)) / 4.0;
    let gz = (ground(at.x, at.z + 2.0) - ground(at.x, at.z - 2.0)) / 4.0;
    [gx as f32, gz as f32, 0.0, 0.0]
}

/// A fire on open land is seen as such from this far; a house fire is one column and one glow past 400 m.
pub(super) fn seen_whole(fire: &Fire) -> f64 {
    if fire.cells().iter().any(|c| c.fuel.is_wild() && c.flame > 0.0) { 1_800.0 } else { 400.0 }
}

/// Stretches of a front on open land, across the wind: where each is, its share of the fire, and how wide it is.
/// Nothing for a fire that burns only in a house.
fn fronts(fire: &Fire, wind: V3) -> Vec<(V3, f64, f64)> {
    let across = {
        let w = wind.flat();
        if w.length_sq() > 0.04 { v3(w.z, 0.0, -w.x).unit() } else { v3(1.0, 0.0, 0.0) }
    };
    let mut burning: Vec<(f64, V3, f64)> = fire.cells().iter().filter(|c| c.fuel.is_wild() && c.flame > 0.05)
        .map(|c| (c.at.dot(across), c.at, c.flame * c.area)).collect();
    if burning.is_empty() { return Vec::new(); }
    burning.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = burning.iter().map(|b| b.2).sum();
    let n = (burning.len() / 12).clamp(1, 5);
    let each = burning.len().div_ceil(n);
    burning.chunks(each).map(|part| {
        let weight: f64 = part.iter().map(|b| b.2).sum();
        let at = part.iter().fold(V3::ZERO, |sum, b| sum + b.1 * b.2) * (1.0 / weight.max(1e-6));
        let spread = part.last().map_or(0.0, |l| l.0) - part.first().map_or(0.0, |f| f.0);
        (at, weight / total.max(1e-6), spread)
    }).collect()
}

fn hash01(mut h: u32) -> f64 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^= h >> 16;
    (h & 0xFFFF) as f64 / 65535.0
}

pub(super) struct SmokePass {
    puff_pipe: wgpu::RenderPipeline,
    col_pipe: wgpu::RenderPipeline,
    spark_pipe: wgpu::RenderPipeline,
    puffs_sort: Vec<(f64, SmokeRow)>,
    puffs_cpu: Vec<SmokeRow>,
    col_verts: Vec<ColVert>,
    sparks_cpu: Vec<SparkRow>,
    puff_buf: Option<(wgpu::Buffer, usize)>,
    col_buf: Option<(wgpu::Buffer, usize)>,
    spark_buf: Option<(wgpu::Buffer, usize)>,
    puff_cap: usize,
    spark_cap: usize,
}

impl SmokePass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, folds: &wgpu::BindGroupLayout) -> SmokePass {
        let smoke_mod = gpu.shader("fire smoke", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/smoke.wgsl")]);
        let spark_mod = gpu.shader("fire sparks", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/sparks.wgsl")]);

        let smoke_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire smoke"),
            bind_group_layouts: &[Some(frame), Some(folds)],
            immediate_size: 0,
        });
        let spark_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire sparks"),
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

        let puff_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire smoke puffs"),
            layout: Some(&smoke_layout),
            vertex: wgpu::VertexState {
                module: &smoke_mod,
                entry_point: Some("vs_puff"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<SmokeRow>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &SMOKE_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, cull_mode: None, ..Default::default() },
            depth_stencil: depth.clone(),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &smoke_mod,
                entry_point: Some("fs_puff"),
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

        let col_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire smoke column"),
            layout: Some(&smoke_layout),
            vertex: wgpu::VertexState {
                module: &smoke_mod,
                entry_point: Some("vs_col"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<ColVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &COL_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, cull_mode: None, ..Default::default() },
            depth_stencil: depth.clone(),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &smoke_mod,
                entry_point: Some("fs_col"),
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

        let spark_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire sparks"),
            layout: Some(&spark_layout),
            vertex: wgpu::VertexState {
                module: &spark_mod,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<SparkRow>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &SPARK_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, cull_mode: None, ..Default::default() },
            depth_stencil: depth,
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &spark_mod,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(ADD),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        SmokePass {
            puff_pipe,
            col_pipe,
            spark_pipe,
            puffs_sort: Vec::new(),
            puffs_cpu: Vec::new(),
            col_verts: Vec::new(),
            sparks_cpu: Vec::new(),
            puff_buf: None,
            col_buf: None,
            spark_buf: None,
            puff_cap: puff_cap(gpu.quality.detail),
            spark_cap: spark_cap(gpu.quality.detail),
        }
    }

    pub(super) fn clear(&mut self) {
        self.puffs_sort.clear();
        self.puffs_cpu.clear();
        self.col_verts.clear();
        self.sparks_cpu.clear();
    }

    pub(super) fn build(&mut self, fire: &Fire, spray: &Spray, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        self.clear();
        let total_power = fire.power();
        let t = fire.age() as f64 * DT;
        let wind = fire.air.wind.flat();
        let glows = fire.glows(4);

        // Anchor point of the fire (strongest hearth, or first house if smouldering on coals).
        let anchor = glows
            .first()
            .map(|g| g.at)
            .or_else(|| fire.houses().first().map(|h| h.at + V3::UP * 1.5));
        let Some(anchor) = anchor else { return };
        let dist = (anchor - eye).length();
        if dist > 4_000.0 { return; }

        // 1. Tall leaning smoke column (visible from 2 km cheaply, blends smoothly above near puffs!).
        if total_power > 20.0 || fire.cells().iter().any(|c| c.coals > 0.25) {
            let fronts = fronts(fire, wind);
            if fronts.is_empty() {
                self.build_column(anchor, total_power, wind, dist, t, eye, 0.0);
            } else {
                // A front on open land sends up a column from each stretch of it, of the same stuff as a house's.
                for (at, share, spread) in fronts {
                    let d = (at - eye).length();
                    self.build_column(at, total_power * share, wind, d, t, eye, spread);
                }
            }
        }

        // Beyond this a fire is only its columns and glow (hard LOD cut for TV/Phone & distant cost!).
        if dist > seen_whole(fire) {
            return;
        }

        // Helper: warm underlighting tightly localized to the foot of the column right above flames.
        let underlight = |at: V3, is_steam: bool| -> [f32; 4] {
            let mut strength = 0.0f32;
            for g in &glows {
                let d = at - g.at;
                let horiz2 = d.x * d.x + d.z * d.z;
                let above = d.y.max(0.0);
                let dist = (horiz2 + above * above * 1.15).sqrt();
                let reach = (g.power / 500.0).sqrt().clamp(3.0, 10.5) as f64;
                if dist > reach * 2.2 { continue; }
                let atten = math::exp(-dist / reach);
                let power_scale = (g.power / 2_000.0).powf(0.42).clamp(0.15, 1.85);
                strength += atten as f32 * power_scale;
            }
            let gain = if is_steam { 0.85 } else { 0.95 } * strength.min(2.1);
            [2.4, 0.56, 0.06, gain]
        };

        // 2. Simulated smoke & steam puffs from `fire.puffs`, enhanced with brown-black weight & fire underlighting.
        let mut raw = Vec::with_capacity(self.puff_cap);
        fire.puffs(self.puff_cap.saturating_sub(20), ground, &mut raw);
        let heavy = ((total_power - 400.0) / 4_000.0).clamp(0.0, 1.0) as f32;
        for p in raw {
            let rel = p.at - eye;
            let d2 = rel.length_sq();
            let is_steam = p.color[0] > 0.62;
            let (tint, steam_flag) = if is_steam {
                ([0.82, 0.86, 0.91, (p.thick * 0.78).min(0.42)], 1.0f32)
            } else {
                // Thick heavy charcoal brown-black soot over a strong fire; cooler grey over weak fire/brush.
                let base = p.color[0];
                let r = (base * (0.72 - 0.38 * heavy)).max(0.036);
                let g = (r * (0.90 - 0.10 * heavy)).max(0.030);
                let b = (r * (0.85 - 0.15 * heavy)).max(0.026);
                let op = (p.thick * (1.22 + 0.38 * heavy)).min(0.90);
                ([r, g, b, op], 0.0f32)
            };
            let under = underlight(p.at, is_steam);
            let [x, y, z] = rel.to_f32();
            self.puffs_sort.push((
                d2,
                SmokeRow {
                    at: [x, y, z, p.radius * if is_steam { 0.82 } else { 1.08 }],
                    tint,
                    under,
                    extra: [p.above, p.seed, p.age, steam_flag],
                    ground: slope(ground, p.at),
                },
            ));
        }

        // 3. Extra thin grey wisps lazily curling off glowing coals (even after flames die out!).
        let mut coal_count = 0usize;
        for (i, c) in fire.cells().iter().enumerate() {
            if c.coals < 0.18 || c.flame > 0.08 || coal_count >= 14 { continue; }
            if !i.is_multiple_of(3) { continue; }
            coal_count += 1;
            let seed = hash01((i as u32).wrapping_mul(2654435761) ^ 0xC0A1);
            let life = 4.5 + 3.0 * seed;
            let phase = ((t / life) + seed).fract();
            let age = phase * life;
            let rise = 0.75 + 0.55 * c.coals;
            let pos = c.at + V3::UP * (0.3 + rise * age) + wind * (age * 0.45);
            let fade = (phase * 4.0).min(1.0) * (1.0 - phase);
            let rel = pos - eye;
            let [x, y, z] = rel.to_f32();
            self.puffs_sort.push((
                rel.length_sq(),
                SmokeRow {
                    at: [x, y, z, (0.45 + 0.42 * age as f32)],
                    tint: [0.34, 0.36, 0.39, (0.30 * c.coals as f32 * fade as f32).min(0.32)],
                    under: [2.4, 0.55, 0.06, (0.55 * c.coals as f32 * (1.0 - phase as f32))],
                    extra: [(pos.y - ground(pos.x, pos.z)) as f32, seed as f32, age as f32, 0.25],
                    ground: slope(ground, pos),
                },
            ));
        }

        // 4. Extra immediate white steam billows right where water splashes onto hot surfaces!
        for (i, s) in spray.splashes().iter().rev().take(12).enumerate() {
            if !s.solid || s.age > 0.65 { continue; }
            // Only billow steam if there's heat near the splash.
            let near_hot = fire.cells().iter().any(|c| (c.heat > 0.25 || c.flame > 0.05 || c.coals > 0.2) && (c.at - s.at).length_sq() < 6.0);
            if !near_hot { continue; }
            let seed = hash01(i as u32 ^ 0x57EA);
            let age = s.age;
            let pos = s.at + V3::UP * (0.65 + 2.6 * age) + wind * (age * 0.45);
            let fade = (age * 6.0).min(1.0) * (1.0 - age / 0.7);
            let rel = pos - eye;
            let [x, y, z] = rel.to_f32();
            self.puffs_sort.push((
                rel.length_sq(),
                SmokeRow {
                    at: [x, y, z, (0.42 + 1.05 * age as f32) * (s.radius as f32 * 0.55).max(0.55)],
                    tint: [0.84, 0.88, 0.92, (0.34 * fade as f32).min(0.38)],
                    under: underlight(pos, true),
                    extra: [(pos.y - ground(pos.x, pos.z)) as f32, seed as f32, age as f32, 1.0],
                    ground: slope(ground, pos),
                },
            ));
        }

        self.puffs_sort.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.puffs_sort.truncate(self.puff_cap);
        self.puffs_cpu.extend(self.puffs_sort.iter().map(|(_, r)| *r));

        // 5. Sparks (rising, swirling, cooling) + flying embers from `Fire::embers()`.
        if dist < 210.0 {
            self.build_sparks(fire, eye, wind, t);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_column(&mut self, anchor: V3, power: f64, wind: V3, dist: f64, t: f64, eye: V3, spread: f64) {
        let strong = ((power - 200.0) / 5_000.0).clamp(0.0, 1.0);
        let tall = if power > 20.0 {
            (42.0 + 44.0 * math::pow(power / 1_000.0, 0.34)).clamp(38.0, 260.0)
        } else {
            28.0
        };
        let rise_speed = (4.0 + 5.5 * strong).max(3.5);
        let base_w = (2.4 + 2.6 * strong).clamp(2.0, 6.0).max(spread * 0.35);
        let top_w = base_w * (3.6 + 1.6 * strong);

        // Near camera (< 350 m): column begins smoothly higher up so near puffs own the bottom,
        // while still towering high into the Alaskan sky. Past 400 m: column owns the whole plume from ground up!
        let far_mix = math::smoothstep(dist, 220.0, 420.0);
        let start_y = math::lerp(10.0, 0.8, far_mix);

        let shade = if power > 20.0 { math::lerp(0.22, 0.050, strong) as f32 } else { 0.30f32 };
        let tint_col = [shade, shade * (0.92 - 0.08 * strong as f32), shade * (0.86 - 0.12 * strong as f32)];
        let base_opacity = if power > 20.0 {
            math::lerp(0.50, 0.86, strong) as f32 * (0.68 + 0.32 * far_mix as f32)
        } else {
            0.22f32
        };
        let under_gain = if power > 20.0 { (0.45 + 1.35 * strong) as f32 } else { 0.0 };
        let far_glow = if power > 20.0 { (far_mix * (0.35 + 0.55 * strong)) as f32 } else { 0.0 };

        let segs = 14usize;
        // Strips after the first are joined to it by two triangles of no size.
        let join = self.col_verts.last().copied();
        let first = self.col_verts.len();
        // Keep one consistent `right` axis per column so the strip never twists into a bowtie fold near the eye.
        let tangent = (V3::UP * tall + wind * (tall / rise_speed)).unit();
        let mid_rel = anchor + V3::UP * (tall * 0.25) - eye;
        let right = tangent.cross(mid_rel.unit_or(V3::FORWARD)).unit_or(V3::RIGHT);
        let sheet_n = right.cross(tangent).unit_or(V3::FORWARD);
        let [rx, ry, rz] = right.to_f32();
        for i in 0..=segs {
            let v = i as f64 / segs as f64;
            let h = start_y + (tall - start_y) * math::pow(v, 0.88);
            let drift_t = h / rise_speed;
            // Leans progressively downwind with Air::wind, bending over into a sheared tail high up!
            let centre = anchor + V3::UP * h + wind * (drift_t * (0.75 + 1.35 * v * v));
            let rel = centre - eye;
            let view_d = rel.unit_or(V3::FORWARD);
            let half_w = math::lerp(base_w, top_w, math::pow(v, 0.72));
            // A flat sheet seen from within or edge-on shows its folds as straight lines: it gives way to the
            // puffs wherever the eye comes near or looks along its plane.
            let facing = math::smoothstep(view_d.dot(sheet_n).abs(), 0.18, 0.48);
            let seen = (math::smoothstep(rel.length(), half_w * 1.6, half_w * 4.5) * facing * base_opacity as f64) as f32;
            for side_u in [-1.0f64, 1.0f64] {
                let p = rel + right * (side_u * half_w);
                let [px, py, pz] = p.to_f32();
                self.col_verts.push(ColVert {
                    pos: [px, py, pz, side_u as f32],
                    span: [v as f32, seen, t as f32, tall as f32],
                    tint: [tint_col[0], tint_col[1], tint_col[2], 0.37],
                    under: [3.2 * under_gain, 0.90 * under_gain, 0.14 * under_gain, far_glow],
                    side: [rx, ry, rz, 0.0],
                });
            }
        }
        if let Some(last) = join {
            let next = self.col_verts[first];
            self.col_verts.splice(first..first, [last, next]);
        }
    }

    fn build_sparks(&mut self, fire: &Fire, eye: V3, wind: V3, t: f64) {
        // First: real flying embers from `Fire::embers()` (larger bright glowing brands arcing across the sky).
        let tick = fire.age();
        for (i, e) in fire.embers().iter().enumerate() {
            let dur = e.lands.saturating_sub(e.left).max(1) as f64;
            let p = ((tick.saturating_sub(e.left)) as f64 / dur).clamp(0.0, 1.0);
            let arc_h = ((e.to - e.from).length() * 0.28).clamp(3.0, 20.0);
            let at = |s: f64| {
                let wobble = math::sin(s * 18.0 + i as f64 * 2.3) * 0.25;
                e.from.lerp(e.to, s) + V3::UP * (4.0 * arc_h * s * (1.0 - s)) + v3(wobble, 0.0, -wobble)
            };
            let head = at(p) - eye;
            let tail = at((p - 0.035).max(0.0)) - eye;
            let [hx, hy, hz] = head.to_f32();
            let [tx, ty, tz] = tail.to_f32();
            self.sparks_cpu.push(SparkRow {
                head: [hx, hy, hz, 2.2],
                tail: [tx, ty, tz, (1.0 - 0.35 * p) as f32],
            });
        }

        // Second: rising, swirling, fading sparks from active hearths.
        let total_power = fire.power();
        if total_power < 40.0 { return; }
        let want = ((total_power / 140.0) as usize).clamp(16, self.spark_cap.saturating_sub(self.sparks_cpu.len()));
        let hearths = fire.hearths();
        if hearths.is_empty() { return; }
        for i in 0..want {
            let h = &hearths[i % hearths.len()];
            if h.power < 15.0 { continue; }
            let s0 = hash01((i as u32).wrapping_mul(0x9E37_79B1) ^ 0x5A1C);
            let s1 = hash01((i as u32).wrapping_mul(0x85EB_CA77) ^ 0x13F9);
            let s2 = hash01((i as u32).wrapping_mul(0xC2B2_AE3D) ^ 0x7711);
            let life = 1.4 + 1.8 * s0;
            let phase = (t / life + s1).fract();
            let age = phase * life;
            let rise = 2.6 + 3.8 * s2 * (h.power / 2_500.0).clamp(0.45, 1.45);
            let swirl_r = (0.35 + 1.15 * phase) * (0.45 + 0.55 * s0);
            let omega = (3.8 + 3.5 * s2) * if i % 2 == 0 { 1.0 } else { -1.0 };
            let origin = h.at + v3((s0 - 0.5) * h.wide * 0.75, 0.35 + s2 * 1.1, (s1 - 0.5) * h.wide * 0.75);

            let pos_at = |a: f64| {
                let (sa, ca) = math::sin_cos(s1 * math::TAU + omega * a);
                origin + V3::UP * (rise * a * (1.0 - 0.12 * a)) + wind * (a * 0.72) + v3(ca * swirl_r, 0.0, sa * swirl_r)
            };
            let head = pos_at(age) - eye;
            let tail = pos_at((age - 0.045).max(0.0)) - eye;
            let [hx, hy, hz] = head.to_f32();
            let [tx, ty, tz] = tail.to_f32();
            let heat = ((1.0 - phase) * (1.0 - phase * 0.45)) as f32;
            let size = (0.85 + 0.75 * s2 as f32) * (0.55 + 0.45 * heat);
            self.sparks_cpu.push(SparkRow {
                head: [hx, hy, hz, size],
                tail: [tx, ty, tz, heat],
            });
        }
    }

    pub(super) fn upload(&mut self, gpu: &Gpu) {
        let upload_buf = |slot: &mut Option<(wgpu::Buffer, usize)>, label, bytes: &[u8]| {
            if bytes.is_empty() { return; }
            if slot.as_ref().is_none_or(|(_, cap)| *cap < bytes.len()) {
                let cap = (bytes.len() * 2).max(8_192);
                let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: cap as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                *slot = Some((buf, cap));
            }
            if let Some((b, _)) = slot { gpu.queue.write_buffer(b, 0, bytes); }
        };
        upload_buf(&mut self.puff_buf, "fire smoke puffs", bytemuck::cast_slice(&self.puffs_cpu));
        upload_buf(&mut self.col_buf, "fire smoke column", bytemuck::cast_slice(&self.col_verts));
        upload_buf(&mut self.spark_buf, "fire sparks", bytemuck::cast_slice(&self.sparks_cpu));
    }

    pub(super) fn draw_column(&self, pass: &mut wgpu::RenderPass<'_>, folds: &wgpu::BindGroup) {
        if self.col_verts.len() < 4 { return; }
        let Some((b, _)) = &self.col_buf else { return };
        pass.set_pipeline(&self.col_pipe);
        pass.set_bind_group(1, folds, &[]);
        pass.set_vertex_buffer(0, b.slice(..));
        pass.draw(0..self.col_verts.len() as u32, 0..1);
    }

    pub(super) fn draw_puffs(&self, pass: &mut wgpu::RenderPass<'_>, folds: &wgpu::BindGroup) {
        if self.puffs_cpu.is_empty() { return; }
        let Some((b, _)) = &self.puff_buf else { return };
        pass.set_pipeline(&self.puff_pipe);
        pass.set_bind_group(1, folds, &[]);
        pass.set_vertex_buffer(0, b.slice(..));
        pass.draw(0..4, 0..self.puffs_cpu.len() as u32);
    }

    pub(super) fn draw_sparks(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.sparks_cpu.is_empty() { return; }
        let Some((b, _)) = &self.spark_buf else { return };
        pass.set_pipeline(&self.spark_pipe);
        pass.set_vertex_buffer(0, b.slice(..));
        pass.draw(0..4, 0..self.sparks_cpu.len() as u32);
    }

    pub(super) fn counts(&self) -> (usize, usize, usize, usize) {
        let puffs = self.puffs_cpu.len();
        let sparks = self.sparks_cpu.len();
        let col_tris = self.col_verts.len().saturating_sub(2);
        let tris = puffs * 2 + sparks * 2 + col_tris;
        let calls = usize::from(puffs > 0) + usize::from(sparks > 0) + usize::from(col_tris > 0);
        (puffs, sparks, tris, calls)
    }

    pub(super) fn corners(&self) -> usize {
        self.puffs_cpu.len() * 4 + self.sparks_cpu.len() * 4 + self.col_verts.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_and_spark_caps_scale_with_quality() {
        assert!(puff_cap(0) < puff_cap(1) && puff_cap(1) < puff_cap(2));
        assert!(spark_cap(0) < spark_cap(1) && spark_cap(1) < spark_cap(2));
    }
}
