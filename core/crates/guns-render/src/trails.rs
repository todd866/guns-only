//! White lines behind aircraft that fly high in cold air. Whoever knows where they have been says so with
//! [`Trails::show`]; this makes ribbons of it that face the eye.

use crate::bindings::{ROWS, group, layout};
use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, Gpu, HDR_FORMAT};
use crate::table::Table;
use crate::{FRAME_WGSL, LIGHT_WGSL};
use guns_core::V3;
use wgpu::ShaderStages as Stages;

/// One place on a trail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrailPoint {
    pub at: V3,
    /// Seconds since the aircraft was here. A trail begins thin, spreads, and fades.
    pub age: f32,
    /// How thick the cloud is, 0..1. Nought ends one trail, and the next may begin.
    pub thick: f32,
}

/// Keep in step with `Point` in shaders/trails.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Row {
    at: [f32; 3],
    age: f32,
    thick: f32,
    pad: [f32; 3],
}

/// Points on all trails together.
pub const MOST: usize = 4_096;

pub struct Trails {
    points: Vec<TrailPoint>,
    rows: Table<Row>,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

impl Trails {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> Trails {
        let own = layout(gpu, "trails", &[(Stages::VERTEX, ROWS)]);
        let rows = Table::new(gpu, "trails", MOST);
        let group = group(gpu, "trails", &own, &[rows.buffer.as_entire_binding()]);
        let shader = gpu.shader("trails", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/trails.wgsl")]);
        let pipeline_layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("trails"),
            bind_group_layouts: &[Some(frame), Some(&own)],
            immediate_size: 0,
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("trails"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Trails { points: Vec::with_capacity(MOST), rows, group, pipeline }
    }

    /// Every trail there is, one after another, each from the aircraft backwards. They stay until the next
    /// call. What there is no room for is left out.
    pub fn show(&mut self, points: impl Iterator<Item = TrailPoint>) {
        self.points.clear();
        self.points.extend(points.take(MOST));
    }

    pub fn prepare(&mut self, gpu: &Gpu, eye: V3) {
        self.rows.clear();
        let row = |p: &TrailPoint| Row { at: (p.at - eye).to_f32(), age: p.age, thick: p.thick, pad: [0.0; 3] };
        self.rows.add(self.points.iter().map(row));
        self.rows.send(gpu);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.rows.len() > 1 {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..4, 0..self.rows.len() - 1);
        }
    }
}
