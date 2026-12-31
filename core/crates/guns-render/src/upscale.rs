//! What a scaler outside this crate needs to enlarge the scene from several pictures at once, as
//! Apple's MetalFX does: each picture shifted by its own part of a pixel, its depth, and where
//! everything in it was one picture ago.
//!
//! Set [`crate::Quality::upscaler`], then for each picture call [`crate::Renderer::draw_scene`], run
//! the scaler on what it returns, and call [`crate::Renderer::finish`].

use guns_core::V3;

use crate::camera::Mat4;
use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT, Target};
use crate::jets::Jets;
use crate::life::Life;
use crate::wiring;
use crate::{FRAME_WGSL, FrameUniforms, Gpu, LIGHT_WGSL, Scene};

pub(crate) const MOTION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
/// A longer wait or jump than this between pictures is a cut, and the scaler should start afresh.
const CUT_SECONDS: f64 = 0.25;
const CUT_METRES: f64 = 200.0;

/// One picture, ready to be enlarged. All but the last are the size of the scene.
pub struct Upscale<'a> {
    pub gpu: &'a Gpu,
    /// Scene light, before any exposure.
    pub color: &'a wgpu::Texture,
    /// 32-bit, 1 at the nearest and 0 at infinity.
    pub depth: &'a wgpu::Texture,
    /// Two 16-bit floats: how many scene pixels right and down each pixel's subject has to go to get
    /// back to where it was in the picture before, not counting either picture's shift.
    pub motion: &'a wgpu::Texture,
    /// Write the result here. It is the size of the display.
    pub enlarged: &'a wgpu::Texture,
    /// How far this picture is shifted, in scene pixels right and down, each less than half.
    pub shift: [f32; 2],
    /// Nothing carries over from the picture before.
    pub fresh: bool,
}

/// Keep in step with `Before` in motion.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Before {
    view_proj: Mat4,
    /// The eye now less the eye then.
    moved: [f32; 4],
}

struct Last {
    view_proj: Mat4,
    eye: V3,
    time: f64,
}

struct Sized {
    motion: Target,
    enlarged: Target,
    /// Depth, for working out motion, and the scene, for enlarging it plainly.
    group: wgpu::BindGroup,
    plain_group: wgpu::BindGroup,
    /// Whether anything has been drawn into `enlarged`.
    begun: bool,
}

pub struct Upscaling {
    pub(crate) before: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    motion: wgpu::RenderPipeline,
    plain_layout: wgpu::BindGroupLayout,
    plain: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    sized: Sized,
    last: Option<Last>,
    count: u32,
    shift: [f32; 2],
    fresh: bool,
}

/// The textures of the scene that motion is worked out from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub light: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub scene: (u32, u32),
    pub display: (u32, u32),
}

impl Upscaling {
    pub fn new(gpu: &Gpu, frame_layout: &wgpu::BindGroupLayout, inputs: Inputs<'_>) -> Upscaling {
        let device = &gpu.device;
        let before = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("the picture before"),
            size: size_of::<Before>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture = |sample_type| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let layout = |label, kinds: [wgpu::BindingType; 2]| {
            let entries: Vec<_> = (0..).zip(kinds).map(|(binding, ty)| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None }).collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
        };
        let motion_layout = layout("motion", [uniform, texture(wgpu::TextureSampleType::Depth)]);
        let plain_layout = layout("enlarge plainly", [
            texture(wgpu::TextureSampleType::Float { filterable: true }),
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ]);
        let motion = gpu.shader("motion", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/motion.wgsl")]);
        let motion = wiring::full_screen(device, "motion", &motion, "fs", &[frame_layout, &motion_layout], &[MOTION_FORMAT], None);
        let plain = gpu.shader("enlarge plainly", &[include_str!("shaders/land/halve.wgsl")]);
        let plain = wiring::full_screen(device, "enlarge plainly", &plain, "fs", &[&plain_layout], &[HDR_FORMAT], None);
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("enlarge plainly"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sized = sized(gpu, [&motion_layout, &plain_layout], &before, &smooth, inputs);
        Upscaling { before, layout: motion_layout, motion, plain_layout, plain, smooth, sized, last: None, count: 0, shift: [0.0; 2], fresh: true }
    }

    pub fn resize(&mut self, gpu: &Gpu, inputs: Inputs<'_>) {
        self.sized = sized(gpu, [&self.layout, &self.plain_layout], &self.before, &self.smooth, inputs);
        self.last = None;
    }

    /// The next picture has nothing to do with the last.
    pub fn cut(&mut self) {
        self.last = None;
    }

    /// Shift this picture, and remember what it will take to follow it from the one before.
    pub fn prepare(&mut self, gpu: &Gpu, u: &mut FrameUniforms, scene: &Scene<'_>) {
        self.count = self.count.wrapping_add(1);
        // A sequence that covers a pixel evenly however long it runs.
        self.shift = [halton(self.count % 32 + 1, 2) - 0.5, halton(self.count % 32 + 1, 3) - 0.5];
        let shift = [2.0 * self.shift[0] * u.size[2], -2.0 * self.shift[1] * u.size[3]];
        let eye = scene.camera.eye;
        let last = self.last.take().filter(|l| (0.0..CUT_SECONDS).contains(&(scene.time - l.time)) && (eye - l.eye).length() < CUT_METRES);
        self.fresh = last.is_none();
        let moved = last.as_ref().map_or(V3::ZERO, |l| eye - l.eye).to_f32();
        let before = Before {
            view_proj: last.map_or(u.view_proj, |l| l.view_proj),
            moved: [moved[0], moved[1], moved[2], 0.0],
        };
        gpu.queue.write_buffer(&self.before, 0, bytemuck::bytes_of(&before));
        self.last = Some(Last { view_proj: u.view_proj, eye, time: scene.time });
        u.shift = [shift[0], shift[1], u.shift[2], u.shift[3]];
        for column in &mut u.view_proj {
            column[0] += shift[0] * column[3];
            column[1] += shift[1] * column[3];
        }
    }

    /// Work out motion once the scene is drawn: first as if all of it stood still, then what moves.
    pub fn draw(&mut self, encoder: &mut wgpu::CommandEncoder, frame_group: &wgpu::BindGroup, jets: &Jets, life: &Life, depth: &wgpu::TextureView) {
        // wgpu clears a texture it has never seen written before it is first read, and it cannot see what
        // a scaler writes. So write it once ourselves.
        if !self.sized.begun {
            self.sized.begun = true;
            self.enlarge_plainly(encoder);
        }
        wiring::cover(encoder, "motion", &self.motion, &[frame_group, &self.sized.group], &[&self.sized.motion.view]);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("motion of jets"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.sized.motion.view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: None, stencil_ops: None }),
            ..Default::default()
        });
        pass.set_bind_group(0, frame_group, &[]);
        life.draw_motion(&mut pass);
        jets.draw_motion(&mut pass);
    }

    pub fn ready<'a>(&'a self, gpu: &'a Gpu, color: &'a wgpu::Texture, depth: &'a wgpu::Texture) -> Upscale<'a> {
        Upscale { gpu, color, depth, motion: &self.sized.motion.texture, enlarged: &self.sized.enlarged.texture, shift: self.shift, fresh: self.fresh }
    }

    pub fn enlarged(&self) -> &wgpu::TextureView {
        &self.sized.enlarged.view
    }

    /// Stand in for the scaler where there is none, by stretching the picture.
    pub fn enlarge_plainly(&self, encoder: &mut wgpu::CommandEncoder) {
        wiring::cover(encoder, "enlarge plainly", &self.plain, &[&self.sized.plain_group], &[&self.sized.enlarged.view]);
    }
}

fn sized(gpu: &Gpu, layouts: [&wgpu::BindGroupLayout; 2], before: &wgpu::Buffer, smooth: &wgpu::Sampler, inputs: Inputs<'_>) -> Sized {
    let device = &gpu.device;
    // The scaler writes its result either as a shader or by drawing.
    let enlarged = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("enlarged"),
        size: wgpu::Extent3d { width: inputs.display.0, height: inputs.display.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Sized {
        motion: gpu.target("motion", inputs.scene, MOTION_FORMAT, 1),
        enlarged: Target { view: enlarged.create_view(&Default::default()), texture: enlarged },
        group: wiring::group(device, "motion", layouts[0], &[before.as_entire_binding(), wiring::seen(inputs.depth)]),
        plain_group: wiring::group(device, "enlarge plainly", layouts[1], &[wiring::seen(inputs.light), wgpu::BindingResource::Sampler(smooth)]),
        begun: false,
    }
}

/// Drawn over the finished scene, wherever it is not behind something.
pub fn jet_motion_pipeline(gpu: &Gpu, groups: &[Option<&wgpu::BindGroupLayout>], place: wgpu::VertexBufferLayout<'_>) -> wgpu::RenderPipeline {
    let module = gpu.shader("motion of jets", &[FRAME_WGSL, include_str!("shaders/jet_motion.wgsl")]);
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("motion of jets"),
        layout: Some(&gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("motion of jets"), bind_group_layouts: groups, immediate_size: 0 })),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(place)] },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(MOTION_FORMAT.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn halton(mut i: u32, base: u32) -> f32 {
    let (mut share, mut sum) = (1.0, 0.0);
    while i > 0 {
        share /= base as f32;
        sum += share * (i % base) as f32;
        i /= base;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_cover_the_pixel_evenly() {
        let all: Vec<[f32; 2]> = (1..=32).map(|i| [halton(i, 2) - 0.5, halton(i, 3) - 0.5]).collect();
        assert!(all.iter().flatten().all(|v| v.abs() <= 0.5));
        for axis in 0..2 {
            assert!((all.iter().map(|s| s[axis]).sum::<f32>() / 32.0).abs() < 0.03);
            let left = all.iter().filter(|s| s[axis] < 0.0).count();
            assert!((14..=18).contains(&left), "{left}");
        }
    }
}
