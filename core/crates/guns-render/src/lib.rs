//! One renderer for every platform. It draws straight through Metal on Apple devices and WebGPU in
//! a browser. A shell hands it a surface; tools hand it a texture.
//!
//! Order of work each frame: passes prepare their buffers, the scene is drawn in light units at
//! the scene resolution, and `finish` turns light into display colour at full size.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // nothing here feeds back into the simulation

pub mod affine;
mod bindings;
pub mod camera;
pub mod gpu;
pub mod head;
pub mod jets;
pub mod models;
mod table;

pub use camera::{Camera, FrameUniforms, Light};
pub use gpu::{Gpu, GpuError, Quality, Target};
pub use wgpu;

use guns_core::Frame;

use gpu::{DEPTH_CLEAR, DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use jets::Jets;

/// Prepend these to a shader, in this order.
pub const FRAME_WGSL: &str = include_str!("shaders/frame.wgsl");
pub const LIGHT_WGSL: &str = include_str!("shaders/light.wgsl");

/// Bends the picture behind the player's nozzles. For the pass that reads the finished scene.
pub const SHIMMER_WGSL: &str = include_str!("shaders/shimmer.wgsl");

/// Where the camera sits, which decides what to draw of the player's own jet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seat {
    /// In the cockpit: draw the cockpit, and of the jet around it only what the pilot can see.
    Cockpit,
    /// Outside: draw the whole jet.
    #[default]
    Outside,
}

/// Everything that decides one picture.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub camera: Camera,
    pub seat: Seat,
    pub light: Light,
    /// Seconds, for motion that belongs to the picture only.
    pub time: f64,
    pub exposure: f32,
    /// The world as the simulation left it, already blended to the moment of this picture.
    pub frame: &'a Frame,
}

struct Targets {
    display: (u32, u32),
    scene: (u32, u32),
    /// Multisampled light, or the light itself when there is only one sample.
    light: Target,
    resolved: Option<Target>,
    depth: Target,
    finish: wgpu::BindGroup,
}

pub struct Renderer {
    pub gpu: Gpu,
    uniforms: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    sky: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    finish_layout: wgpu::BindGroupLayout,
    smooth_clamp: wgpu::Sampler,
    targets: Targets,
    pub jets: Jets,
}

impl Renderer {
    /// `format` is what the caller's surface or texture stores.
    pub fn new(gpu: Gpu, format: wgpu::TextureFormat, display: (u32, u32)) -> Renderer {
        let device = &gpu.device;
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let finish_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let smooth_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let jets = Jets::new(&gpu, &frame_layout);
        let sky = full_screen_pipeline(
            &gpu,
            "sky",
            &gpu.shader("sky", &[FRAME_WGSL, &jets::ground_shadow_wgsl(1), include_str!("shaders/sky.wgsl")]),
            &[Some(&frame_layout), Some(&jets.ground.layout)],
            HDR_FORMAT,
            Some(gpu.quality.samples),
        );
        let finish = full_screen_pipeline(
            &gpu,
            "finish",
            &gpu.shader("finish", &[FRAME_WGSL, SHIMMER_WGSL, include_str!("shaders/finish.wgsl")]),
            &[Some(&frame_layout), Some(&finish_layout)],
            format,
            None,
        );
        let targets = make_targets(&gpu, &finish_layout, &smooth_clamp, display);
        Renderer { gpu, uniforms, frame_group, sky, finish, finish_layout, smooth_clamp, targets, jets }
    }

    pub fn resize(&mut self, display: (u32, u32)) {
        if display != self.targets.display {
            self.targets = make_targets(&self.gpu, &self.finish_layout, &self.smooth_clamp, display);
        }
    }

    /// Draw one picture into `output`, which must have the display size and format given earlier.
    pub fn draw(&mut self, scene: &Scene<'_>, output: &wgpu::TextureView) {
        let t = &self.targets;
        let mut u = scene.camera.uniforms(&scene.light, t.scene, scene.time, scene.exposure);
        (u.plume, u.plume_look) = self.jets.plume(scene, t.scene.0 as f64 / t.scene.1.max(1) as f64);
        self.gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&u));
        self.jets.prepare(&self.gpu, scene, t.scene);
        let mut encoder = self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.jets.before_scene(&mut encoder, &self.frame_group);
        {
            let store = if t.resolved.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.light.view,
                    resolve_target: t.resolved.as_ref().map(|r| &r.view),
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth.view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(DEPTH_CLEAR), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            // Solid things go here, nearest first; the sky fills whatever they leave.
            self.jets.draw_solid(&mut pass);
            pass.set_pipeline(&self.sky);
            pass.set_bind_group(1, &self.jets.ground.group, &[]);
            pass.draw(0..3, 0..1);
            // Things that let light through, once all that can show through them is there.
            self.jets.draw_clear(&mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.finish);
            pass.set_bind_group(0, &self.frame_group, &[]);
            pass.set_bind_group(1, &t.finish, &[]);
            pass.draw(0..3, 0..1);
        }
        self.gpu.queue.submit([encoder.finish()]);
    }
}

fn make_targets(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, display: (u32, u32)) -> Targets {
    let q = gpu.quality;
    let scaled = |n: u32| ((n as f32 * q.scale).round() as u32).max(1);
    let scene = (scaled(display.0), scaled(display.1));
    let light = gpu.target("light", scene, HDR_FORMAT, q.samples);
    let resolved = (q.samples > 1).then(|| gpu.target("resolved", scene, HDR_FORMAT, 1));
    let depth = gpu.target("depth", scene, DEPTH_FORMAT, q.samples);
    let finish = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("finish"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&resolved.as_ref().unwrap_or(&light).view),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    });
    Targets { display, scene, light, resolved, depth, finish }
}

/// A pipeline that covers the screen with one triangle. `scene_samples` is set for passes drawn
/// inside the scene, behind everything already there.
fn full_screen_pipeline(
    gpu: &Gpu,
    label: &str,
    module: &wgpu::ShaderModule,
    groups: &[Option<&wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    scene_samples: Option<u32>,
) -> wgpu::RenderPipeline {
    let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: groups,
        immediate_size: 0,
    });
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: scene_samples.map(|_| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: scene_samples.unwrap_or(1), ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
