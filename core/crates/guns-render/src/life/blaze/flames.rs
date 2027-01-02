//! Volumetric 3D fire tongues and sheets raymarched inside tight bounding boxes (no X-cards,
//! no camera-facing turning billboards). Sorted back-to-front with premultiplied alpha so many
//! flames along a roof edge join into one roaring, curling 3D fire front.

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL};
use guns_core::V3;
use guns_life::fire::Fire;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FlameRow {
    foot: [f32; 4],
    up: [f32; 4],
    wind: [f32; 4],
    timing: [f32; 4],
    /// Normal of what it burns on, and how far its foot stands off it.
    solid: [f32; 4],
    /// Its foot in the world, wrapped so that f32 keeps centimetres, and 1 in w on open ground.
    anchor: [f32; 4],
}

const ROW_ATTRS: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
];

/// Samples along a ray through one flame. The television's may be at most 24 in a flame that fills half
/// the picture; there is no jitter to hide fewer, because no picture is blended with the next.
pub(super) fn steps(detail: u32) -> u32 {
    match detail {
        0 => 16,
        1 => 20,
        _ => 24,
    }
}

/// Wraps world metres so that the noise the flames are read from is the same for neighbours.
const WRAP: f64 = 512.0;

/// Hard caps on volumetric flame boxes by quality detail tier (0 = TV/Phone, 1 = Mac, 2 = Ultra).
pub(super) fn cap(detail: u32) -> usize {
    match detail {
        0 => 56,
        1 => 110,
        _ => 160,
    }
}

pub(super) struct FlamesPass {
    pipeline: wgpu::RenderPipeline,
    rows_cpu: Vec<(f64, FlameRow)>,
    sorted: Vec<FlameRow>,
    row_buf: Option<(wgpu::Buffer, usize)>,
    cap: usize,
}

impl FlamesPass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, _folds: &wgpu::BindGroupLayout) -> FlamesPass {
        let steps = f64::from(steps(gpu.quality.detail));
        let module = gpu.shader("fire flames", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/flame.wgsl")]);
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire flames"),
            bind_group_layouts: &[Some(frame)],
            immediate_size: 0,
        });
        let constants = [("STEPS", steps)];
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire flames"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<FlameRow>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ROW_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() },
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        FlamesPass {
            pipeline,
            rows_cpu: Vec::new(),
            sorted: Vec::new(),
            row_buf: None,
            cap: cap(gpu.quality.detail),
        }
    }

    pub(super) fn clear(&mut self) {
        self.rows_cpu.clear();
        self.sorted.clear();
    }

    pub(super) fn build(&mut self, fire: &Fire, eye: V3, ground: impl Fn(f64, f64) -> f64) {
        self.rows_cpu.clear();
        self.sorted.clear();
        // Beyond 400 m a house fire is one column of smoke and one glow — no individual flame volumes. A front on
        // open land is seen from the air as what it is.
        let reach = super::smoke::seen_whole(fire);
        let near_house = fire.houses().iter().any(|h| (h.at - eye).length_sq() < 400.0 * 400.0);
        let near_hearth = fire.hearths().iter().any(|h| (h.at - eye).length_sq() < reach * reach);
        if !near_house && !near_hearth { return; }

        let age = fire.age() as f32 / 120.0;
        let wind = fire.air.wind.flat().to_f32();

        let house_at = fire.houses().first().map(|h| h.at);

        for f in fire.flames(self.cap) {
            // Wall and roof flames stand a little out from the house, and fade against the plane they burn on.
            let push = if f.wild { V3::ZERO } else {
                house_at.map_or(V3::ZERO, |ha| {
                    let out = (f.at - ha).flat();
                    if out.length_sq() > 1.0 { out.unit() * 0.22 } else { V3::ZERO }
                })
            };
            let foot = f.at + push;
            let rel = foot - eye;
            let dist2 = rel.length_sq();
            if dist2 > (reach + 20.0) * (reach + 20.0) { continue; }
            let (normal, off) = if f.wild {
                let (x, z) = (foot.x, foot.z);
                let gx = ground(x + 1.5, z) - ground(x - 1.5, z);
                let gz = ground(x, z + 1.5) - ground(x, z - 1.5);
                let n = guns_core::v3(-gx / 3.0, 1.0, -gz / 3.0).unit();
                (n, (foot.y - ground(x, z)) * n.y)
            } else {
                (f.face, 0.25 + push.dot(f.face))
            };
            let [fx, fy, fz] = rel.to_f32();
            let [ux, uy, uz] = f.up.to_f32();
            let [nx, ny, nz] = normal.to_f32();
            let wrap = |m: f64| (m - (m / WRAP).floor() * WRAP) as f32;
            // Built flames are wider than their patch so that those beside each other join.
            let wide = if f.wild { f.wide * 1.15 } else { f.wide * 1.45 };
            let row = FlameRow {
                foot: [fx, fy, fz, wide],
                up: [ux, uy, uz, f.strength],
                wind: [wind[0], wind[1], wind[2], f.seed],
                timing: [age, 0.0, 0.0, 0.0],
                solid: [nx, ny, nz, off as f32],
                anchor: [wrap(foot.x), wrap(foot.y), wrap(foot.z), if f.wild { 1.0 } else { 0.0 }],
            };
            self.rows_cpu.push((dist2, row));
        }

        // Back-to-front sort for premultiplied alpha radiative transfer.
        self.rows_cpu.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.sorted.extend(self.rows_cpu.iter().map(|(_, r)| *r));
    }

    pub(super) fn upload(&mut self, gpu: &Gpu) {
        if self.sorted.is_empty() { return; }
        let bytes = bytemuck::cast_slice(&self.sorted);
        if self.row_buf.as_ref().is_none_or(|(_, cap)| *cap < bytes.len()) {
            let cap = (bytes.len() * 2).max(16_384);
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fire flame rows"),
                size: cap as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.row_buf = Some((buf, cap));
        }
        if let Some((rb, _)) = &self.row_buf {
            gpu.queue.write_buffer(rb, 0, bytes);
        }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, _folds: &wgpu::BindGroup) {
        if self.sorted.is_empty() { return; }
        let Some((rb, _)) = &self.row_buf else { return };
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, rb.slice(..));
        pass.draw(0..36, 0..self.sorted.len() as u32);
    }

    pub(super) fn count(&self) -> usize {
        self.sorted.len()
    }

    pub(super) fn triangles(&self) -> usize {
        self.sorted.len() * 12
    }

    pub(super) fn corners(&self) -> usize {
        self.sorted.len() * 8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flame_caps_scale_with_quality() {
        assert!(cap(0) < cap(1) && cap(1) < cap(2));
    }

    #[test]
    fn the_television_marches_at_most_24_steps() {
        assert!(steps(0) <= 24 && steps(0) <= steps(1) && steps(1) <= steps(2));
    }
}
