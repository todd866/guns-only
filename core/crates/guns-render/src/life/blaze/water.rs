//! Water streams in flight (`Spray::parcels`) and impact bursts (`Spray::splashes`):
//! - Joins parcels of each hose/cannon `hand` into one smooth continuous rope that widens and
//!   breaks into sparkling droplets and mist at its far end.
//! - Thickens roof cannon streams; draws aerial dropped loads (Bag/Bucket/Tank) as spreading
//!   falling curtains.
//! - Adds cold-air mist hanging around streams when `Air::cold < 0`.

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL};
use guns_core::V3;
use guns_life::fire::{Fire, Parcel, Spray, Stream};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RopeVert {
    pos: [f32; 4],
    flow: [f32; 4],
    side: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DropRow {
    at: [f32; 4],
    axis: [f32; 4],
    extra: [f32; 4],
}

const ROPE_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
];

const DROP_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
];

pub(super) fn drop_cap(detail: u32) -> usize {
    match detail {
        0 => 96,
        1 => 180,
        _ => 260,
    }
}

pub(super) struct WaterPass {
    rope_pipe: wgpu::RenderPipeline,
    drop_pipe: wgpu::RenderPipeline,
    rope_verts: Vec<RopeVert>,
    rope_indices: Vec<u32>,
    drops_sort: Vec<(f64, DropRow)>,
    drops_cpu: Vec<DropRow>,
    rope_vb: Option<(wgpu::Buffer, usize)>,
    rope_ib: Option<(wgpu::Buffer, usize)>,
    drop_buf: Option<(wgpu::Buffer, usize)>,
    drop_cap: usize,
}

impl WaterPass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, folds: &wgpu::BindGroupLayout) -> WaterPass {
        let module = gpu.shader("fire water", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/water.wgsl")]);
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire water"),
            bind_group_layouts: &[Some(frame), Some(folds)],
            immediate_size: 0,
        });
        let depth = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        });

        let rope_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire water rope"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_rope"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<RopeVert>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ROPE_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
            depth_stencil: depth.clone(),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_rope"),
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

        let drop_pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire water drops"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_drop"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<DropRow>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &DROP_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, cull_mode: None, ..Default::default() },
            depth_stencil: depth,
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_drop"),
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

        WaterPass {
            rope_pipe,
            drop_pipe,
            rope_verts: Vec::new(),
            rope_indices: Vec::new(),
            drops_sort: Vec::new(),
            drops_cpu: Vec::new(),
            rope_vb: None,
            rope_ib: None,
            drop_buf: None,
            drop_cap: drop_cap(gpu.quality.detail),
        }
    }

    pub(super) fn clear(&mut self) {
        self.rope_verts.clear();
        self.rope_indices.clear();
        self.drops_sort.clear();
        self.drops_cpu.clear();
    }

    pub(super) fn build(&mut self, fire: &Fire, spray: &Spray, eye: V3) {
        self.clear();
        if spray.parcels().is_empty() && spray.splashes().is_empty() { return; }

        let cold_mist = ((-fire.air.cold) / 10.0).clamp(0.0, 1.0) as f32;
        let wind = fire.air.wind.flat();

        // Separate jet parcels by hand (0..7) so each nozzle becomes one coherent rope;
        // dropped loads (Bag/Bucket/Tank) become spreading falling curtains!
        let mut hands: [Vec<&Parcel>; 8] = Default::default();
        for (i, p) in spray.parcels().iter().enumerate() {
            let rel = p.at - eye;
            let d2 = rel.length_sq();
            if d2 > 420.0 * 420.0 { continue; }
            match p.stream {
                Stream::Hose | Stream::Cannon => hands[(p.hand & 7) as usize].push(p),
                Stream::Bag | Stream::Bucket | Stream::Tank => {
                    let base_r = match p.stream {
                        Stream::Bag => 0.42 + 0.65 * p.age as f32,
                        Stream::Bucket => 1.25 + 1.45 * p.age as f32,
                        _ => 1.55 + 1.85 * p.age as f32,
                    };
                    let [px, py, pz] = rel.to_f32();
                    let fall_dir = (-p.speed + V3::UP * 1.5).unit().to_f32();
                    let seed = ((i as u32).wrapping_mul(2654435761) & 0xFFFF) as f32 / 65535.0;
                    // Falling spreading curtain sheet.
                    self.drops_sort.push((
                        d2,
                        DropRow {
                            at: [px, py, pz, base_r],
                            axis: [fall_dir[0], fall_dir[1], fall_dir[2], 0.72],
                            extra: [2.0, seed, p.age as f32, 2.2],
                        },
                    ));
                    // Cold-air mist trailing behind the falling curtain.
                    if cold_mist > 0.05 {
                        let [mx, my, mz] = (rel + V3::UP * (base_r as f64 * 0.6)).to_f32();
                        self.drops_sort.push((
                            d2 + 0.5,
                            DropRow {
                                at: [mx, my, mz, base_r * 1.35],
                                axis: [0.0, 0.0, 0.0, 0.28 * cold_mist],
                                extra: [0.0, (seed + 0.37).fract(), p.age as f32, 1.0],
                            },
                        ));
                    }
                }
            }
        }

        // Build smooth continuous ropes for each active hose/cannon hand.
        for list in &mut hands {
            if list.is_empty() { continue; }
            // Sort newest (smallest age, near nozzle) to oldest (largest age, far end).
            list.sort_by(|a, b| a.age.total_cmp(&b.age));
            let mut chain: Vec<&Parcel> = Vec::new();
            for &p in list.iter() {
                let breaks = chain.last().is_some_and(|prev| {
                    prev.stream != p.stream || (p.age - prev.age) > 0.22 || (p.at - prev.at).length_sq() > 30.0
                });
                if breaks {
                    self.emit_rope(&chain, eye, cold_mist, wind);
                    chain.clear();
                }
                chain.push(p);
            }
            self.emit_rope(&chain, eye, cold_mist, wind);
        }

        // Impact splash bursts where water lands (`Spray::splashes`).
        for (i, s) in spray.splashes().iter().rev().take(28).enumerate() {
            let rel = s.at - eye;
            let d2 = rel.length_sq();
            if d2 > 420.0 * 420.0 { continue; }
            let frac = (s.age / 0.7).clamp(0.0, 1.0) as f32;
            let fade = (frac * 5.0).min(1.0) * (1.0 - frac);
            let r = (s.radius as f32) * (0.45 + 1.05 * frac);
            let seed = ((i as u32).wrapping_mul(0x9E37_79B1) & 0xFFFF) as f32 / 65535.0;
            let lift = V3::UP * (0.18 + 0.75 * frac as f64) + wind * (s.age * 0.25);
            let [px, py, pz] = (rel + lift).to_f32();
            // Crisp radial droplet burst.
            self.drops_sort.push((
                d2,
                DropRow {
                    at: [px, py, pz, r],
                    axis: [0.0, 0.0, 0.0, 0.76 * fade],
                    extra: [1.0, seed, s.age as f32, 1.0],
                },
            ));
            // Secondary mist/spray plume rising off the splash (extra visible in cold air!).
            let mist_op = (0.28 + 0.24 * cold_mist) * fade;
            let [mx, my, mz] = (rel + lift * 1.45).to_f32();
            self.drops_sort.push((
                d2 + 0.2,
                DropRow {
                    at: [mx, my, mz, r * 1.25],
                    axis: [0.0, 0.0, 0.0, mist_op],
                    extra: [0.0, (seed + 0.51).fract(), s.age as f32, 1.0],
                },
            ));
        }

        self.drops_sort.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.drops_sort.truncate(self.drop_cap);
        self.drops_cpu.extend(self.drops_sort.iter().map(|(_, r)| *r));
    }

    fn emit_rope(&mut self, chain: &[&Parcel], eye: V3, cold_mist: f32, wind: V3) {
        if chain.is_empty() { return; }
        let cannon = if chain[0].stream == Stream::Cannon { 1.0f32 } else { 0.0f32 };

        // Build smooth spine samples (with midpoint subdivision for a smooth parabolic arc).
        let mut pts: Vec<(V3, f64, V3)> = Vec::with_capacity(chain.len() * 2 + 1);
        // Extend slightly back toward the nozzle from the youngest parcel so there is no gap at the tip.
        let first = chain[0];
        if first.age > 0.002 && first.age < 0.12 {
            pts.push((first.at - first.speed * first.age, 0.0, first.speed));
        }
        for i in 0..chain.len() {
            let p = chain[i];
            pts.push((p.at, p.age, p.speed));
            if i + 1 < chain.len() {
                let q = chain[i + 1];
                let dt = (q.age - p.age).max(1e-4);
                // Hermite midpoint for a silky parabolic curve.
                let mid = (p.at + q.at) * 0.5 + (p.speed - q.speed) * (dt * 0.125);
                pts.push((mid, 0.5 * (p.age + q.age), (p.speed + q.speed) * 0.5));
            }
        }
        if pts.len() < 2 { return; }

        let base_v = self.rope_verts.len() as u32;
        let mut arc = 0.0f64;
        for i in 0..pts.len() {
            let (at, age, vel) = pts[i];
            if i > 0 { arc += (at - pts[i - 1].0).length(); }
            let tangent = if i + 1 < pts.len() {
                (pts[i + 1].0 - at).unit()
            } else {
                vel.unit()
            };
            let rel = at - eye;
            let view_d = rel.unit();
            let mut right = tangent.cross(view_d);
            if right.length_sq() < 1e-6 { right = tangent.cross(V3::UP); }
            right = right.unit();

            // Sleek translucent rope near the nozzle, widening as it breaks into droplets and mist.
            let r = if cannon > 0.5 {
                0.080 + 0.26 * age as f32 + 0.06 * cold_mist * (age as f32).min(1.0)
            } else {
                0.036 + 0.17 * age as f32 + 0.05 * cold_mist * (age as f32).min(1.0)
            };
            let [rx, ry, rz] = right.to_f32();
            for side_u in [-1.0f32, 1.0f32] {
                let p = rel + right * (side_u as f64 * r as f64);
                let [px, py, pz] = p.to_f32();
                self.rope_verts.push(RopeVert {
                    pos: [px, py, pz, side_u],
                    flow: [arc as f32, age as f32, r, cannon],
                    side: [rx, ry, rz, cold_mist],
                });
            }

            // Emit breaking-up droplets and cold-air mist puffs along the far end of the rope!
            if age > 0.28 && i % 2 == 0 {
                let breakup = ((age - 0.25) / 0.6).clamp(0.0, 1.0) as f32;
                let seed = ((i as u32).wrapping_mul(0x85EB_CA77) & 0xFFFF) as f32 / 65535.0;
                let [cx, cy, cz] = rel.to_f32();
                self.drops_sort.push((
                    rel.length_sq(),
                    DropRow {
                        at: [cx, cy, cz, r * (1.45 + 0.8 * breakup)],
                        axis: [0.0, 0.0, 0.0, 0.58 * breakup],
                        extra: [3.0, seed, age as f32, 1.0],
                    },
                ));
                if cold_mist > 0.05 && i % 4 == 0 {
                    let drift = wind * (age * 0.22);
                    let [mx, my, mz] = (rel + drift).to_f32();
                    self.drops_sort.push((
                        rel.length_sq() + 0.5,
                        DropRow {
                            at: [mx, my, mz, r * (2.2 + 1.4 * breakup)],
                            axis: [0.0, 0.0, 0.0, 0.26 * cold_mist * (0.4 + 0.6 * breakup)],
                            extra: [0.0, (seed + 0.43).fract(), age as f32, 1.0],
                        },
                    ));
                }
            }
        }

        for i in 0..(pts.len() as u32 - 1) {
            let a = base_v + i * 2;
            self.rope_indices.extend_from_slice(&[a, a + 1, a + 3, a, a + 3, a + 2]);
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
        upload_buf(&mut self.rope_vb, "fire water rope vb", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.rope_verts));
        upload_buf(&mut self.rope_ib, "fire water rope ib", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&self.rope_indices));
        upload_buf(&mut self.drop_buf, "fire water drops", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&self.drops_cpu));
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, folds: &wgpu::BindGroup) {
        if !self.rope_indices.is_empty()
            && let (Some((vb, _)), Some((ib, _))) = (&self.rope_vb, &self.rope_ib)
        {
            pass.set_pipeline(&self.rope_pipe);
            pass.set_bind_group(1, folds, &[]);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.rope_indices.len() as u32, 0, 0..1);
        }
        if !self.drops_cpu.is_empty()
            && let Some((db, _)) = &self.drop_buf
        {
            pass.set_pipeline(&self.drop_pipe);
            pass.set_bind_group(1, folds, &[]);
            pass.set_vertex_buffer(0, db.slice(..));
            pass.draw(0..4, 0..self.drops_cpu.len() as u32);
        }
    }

    pub(super) fn counts(&self) -> (usize, usize, usize) {
        let drops = self.drops_cpu.len();
        let rope_tris = self.rope_indices.len() / 3;
        let tris = rope_tris + drops * 2;
        let calls = usize::from(rope_tris > 0) + usize::from(drops > 0);
        (drops, tris, calls)
    }

    pub(super) fn corners(&self) -> usize {
        self.rope_verts.len() + self.drops_cpu.len() * 4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_drop_caps_scale_with_quality() {
        assert!(drop_cap(0) < drop_cap(1) && drop_cap(1) < drop_cap(2));
    }
}
