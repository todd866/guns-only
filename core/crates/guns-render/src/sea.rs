//! The open sea, in place of the land, for flying from a ship. One sheet of water that reaches the horizon
//! and is finest below the eye.

use crate::camera::Camera;
use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, Gpu, HDR_FORMAT, InAir};
use crate::jets::ground_shadow_wgsl;
use crate::{FRAME_WGSL, LIGHT_WGSL};
use guns_core::{Frame, JetKind, V3};

/// Keep in step with `Sea` in shaders/sea.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct SeaUniforms {
    /// The eye's place in the pattern of waves, east and north, its height above the water, and seconds.
    eye: [f32; 4],
    /// Under a helicopter, relative to the eye: east, north, and how hard it blows, m/s.
    wash: [f32; 4],
    /// The ship's middle, relative to the eye: east, north; and the way it goes, times its speed.
    ship: [f32; 4],
}

/// The waves repeat after this many metres, so that no number in the shader grows large.
const REPEAT: f64 = 4096.0;
const RINGS: u32 = 44;
const ROUND: u32 = 96;

pub struct Sea {
    /// Height of the water above sea level. While there is one, the land is not drawn.
    pub level: Option<f64>,
    pipeline: InAir<wgpu::RenderPipeline>,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Sea {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, shadows: &wgpu::BindGroupLayout) -> Sea {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sea"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sea"),
            size: size_of::<SeaUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sea"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let pipeline = InAir::open(|thick| pipeline(gpu, frame, &layout, shadows, thick));
        Sea { level: None, pipeline, layout, uniforms, group }
    }

    /// See [`InAir`].
    pub(crate) fn suit(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, shadows: &wgpu::BindGroupLayout, thick: bool) {
        let layout = &self.layout;
        self.pipeline.suit(thick, |thick| pipeline(gpu, frame, layout, shadows, thick));
    }

    pub fn prepare(&self, gpu: &Gpu, camera: &Camera, frame: &Frame, time: f64) {
        let Some(level) = self.level else { return };
        let eye = camera.eye;
        let flat = |p: V3| [(p.x - eye.x) as f32, (p.z - eye.z) as f32];
        let p = &frame.player;
        let [x, z] = flat(p.pos);
        let ship = frame.others.iter().find(|o| o.kind == JetKind::Ship);
        let u = SeaUniforms {
            eye: [eye.x.rem_euclid(REPEAT) as f32, eye.z.rem_euclid(REPEAT) as f32, (eye.y - level).max(0.2) as f32, (time % 3600.0) as f32],
            wash: [x, z, p.surfaces.rotors.wash, 0.0],
            ship: ship.map_or([0.0; 4], |s| {
                let [x, z] = flat(s.pos);
                [x, z, s.vel.x as f32, s.vel.z as f32]
            }),
        };
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, shadows: &wgpu::BindGroup) {
        if self.level.is_some() {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(1, &self.group, &[]);
            pass.set_bind_group(2, shadows, &[]);
            pass.draw(0..RINGS * ROUND * 6, 0..1);
        }
    }
}

fn pipeline(gpu: &Gpu, frame: &wgpu::BindGroupLayout, layout: &wgpu::BindGroupLayout, shadows: &wgpu::BindGroupLayout, thick: bool) -> wgpu::RenderPipeline {
    let device = &gpu.device;
    let module = gpu.shader_in(thick, "sea", &[FRAME_WGSL, LIGHT_WGSL, &ground_shadow_wgsl(2), include_str!("shaders/sea.wgsl")]);
    let constants = [("RINGS", RINGS as f64), ("ROUND", ROUND as f64), ("RICH", f64::from(u8::from(gpu.quality.detail > 0)))];
    let options = || wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sea"),
        layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sea"),
            bind_group_layouts: &[Some(frame), Some(layout), Some(shadows)],
            immediate_size: 0,
        })),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: options(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: options(),
            targets: &[Some(wgpu::ColorTargetState { format: HDR_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
