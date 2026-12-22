//! From scene light to the display: exposure, the glow around bright things, the pilot's eyesight,
//! the film response, and enlarging when the scene is drawn smaller than the display.

use guns_core::frame::PilotFrame;

use crate::film;
use crate::gpu::{Gpu, HDR_FORMAT, Target};
use crate::wiring::{self, Slot, seen};
use crate::{EYES_WGSL, FRAME_WGSL, LIGHT_WGSL, SHIMMER_WGSL};

const DISPLAY_WGSL: &str = include_str!("shaders/display.wgsl");
/// Holds square roots of display light between the two last passes. Ten bits, so stretching and
/// sharpening do not show steps in the sky.
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// Sizes of glow, each half the last, starting at a quarter of the scene.
const GLOWS: usize = 6;
/// A gap longer than this is a cut, not a slow frame: exposure starts afresh.
const CUT: f64 = 0.5;

const LOOK: usize = 0;
const SETTLE: usize = 1;
const PICK: usize = 2;
const SHRINK: usize = 3;
const SPREAD: usize = 4;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FinishUniforms {
    pilot: [f32; 4],
    since: f32,
    pad: [f32; 3],
}

struct Dispatch {
    pipeline: usize,
    group: wgpu::BindGroup,
    groups: (u32, u32),
}

/// Everything that depends on the size of the picture.
struct Sized {
    meter: wgpu::BindGroup,
    /// The glow, in order.
    dispatches: Vec<Dispatch>,
    develop: wgpu::BindGroup,
    /// The developed picture and the pass that stretches it, when the display is larger.
    enlarge: Option<(Target, wgpu::BindGroup)>,
}

/// Everything that does not.
struct Fixed {
    uniforms: wgpu::Buffer,
    meter: wgpu::Buffer,
    film: wgpu::TextureView,
    sampler: wgpu::Sampler,
    meter_layout: wgpu::BindGroupLayout,
    bloom_layout: wgpu::BindGroupLayout,
    develop_layout: wgpu::BindGroupLayout,
    enlarge_layout: wgpu::BindGroupLayout,
}

pub struct Finish {
    fixed: Fixed,
    /// Numbered by the constants LOOK to SPREAD.
    compute: [wgpu::ComputePipeline; 5],
    keep: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    enlarge: wgpu::RenderPipeline,
    sized: Sized,
    last: Option<f64>,
}

/// What the finish reads from the rest of the renderer.
pub struct Inputs<'a> {
    pub frame: &'a wgpu::Buffer,
    pub scene: &'a wgpu::TextureView,
    pub scene_size: (u32, u32),
    pub display_size: (u32, u32),
}

impl Finish {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, frame_layout: &wgpu::BindGroupLayout, inputs: &Inputs<'_>) -> Finish {
        let device = &gpu.device;
        let uniform = wgpu::BufferUsages::UNIFORM;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false })
        };
        let uniforms = buffer("finish", size_of::<FinishUniforms>() as u64, uniform | wgpu::BufferUsages::COPY_DST);
        let meter = buffer("meter", 16, uniform | wgpu::BufferUsages::STORAGE);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("finish"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let compute = wgpu::ShaderStages::COMPUTE;
        let fragment = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let meter_layout = wiring::layout(
            device,
            "meter",
            compute,
            &[Slot::Flat, Slot::Uniform, Slot::Storage],
        );
        let bloom_layout = wiring::layout(
            device,
            "bloom",
            compute,
            &[Slot::Sampler, Slot::Flat, Slot::Flat, Slot::WriteFlat(HDR_FORMAT), Slot::Uniform],
        );
        let develop_layout = wiring::layout(
            device,
            "develop",
            fragment,
            &[Slot::Uniform, Slot::Sampler, Slot::Flat, Slot::Flat, Slot::Solid, Slot::Uniform, Slot::Uniform],
        );
        let enlarge_layout = wiring::layout(device, "enlarge", fragment, &[Slot::Uniform, Slot::Sampler, Slot::Flat]);

        let metering = gpu.shader("meter", &[FRAME_WGSL, LIGHT_WGSL, include_str!("shaders/meter.wgsl")]);
        let blooming = gpu.shader("bloom", &[include_str!("shaders/bloom.wgsl")]);
        let develop = gpu.shader("develop", &[FRAME_WGSL, SHIMMER_WGSL, EYES_WGSL, DISPLAY_WGSL, include_str!("shaders/develop.wgsl")]);
        let enlarge = gpu.shader("enlarge", &[FRAME_WGSL, DISPLAY_WGSL, include_str!("shaders/enlarge.wgsl")]);
        let pipelines = [
            wiring::compute(device, "look", &metering, "look", &[frame_layout, &meter_layout]),
            wiring::compute(device, "settle", &metering, "settle", &[frame_layout, &meter_layout]),
            wiring::compute(device, "pick", &blooming, "pick", &[&bloom_layout]),
            wiring::compute(device, "shrink", &blooming, "shrink", &[&bloom_layout]),
            wiring::compute(device, "spread", &blooming, "spread", &[&bloom_layout]),
        ];
        let screen = |label, module, entry, layout, format| wiring::full_screen(device, label, module, entry, &[layout], &[format], None);
        let keep = screen("develop", &develop, "keep", &develop_layout, PICTURE_FORMAT);
        let show = screen("develop to display", &develop, "show", &develop_layout, format);
        let enlarge = screen("enlarge", &enlarge, "fs", &enlarge_layout, format);

        let fixed = Fixed { uniforms, meter, film: film_cube(gpu), sampler, meter_layout, bloom_layout, develop_layout, enlarge_layout };
        let sized = fixed.sized(gpu, inputs);
        Finish { fixed, compute: pipelines, keep, show, enlarge, sized, last: None }
    }

    pub fn resize(&mut self, gpu: &Gpu, inputs: &Inputs<'_>) {
        self.sized = self.fixed.sized(gpu, inputs);
    }

    /// `frame_group` is group 0 as the scene was drawn with it.
    pub fn run(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        frame_group: &wgpu::BindGroup,
        pilot: &PilotFrame,
        time: f64,
        output: &wgpu::TextureView,
    ) {
        let since = self.last.map_or(-1.0, |last| time - last);
        self.last = Some(time);
        let uniforms = FinishUniforms {
            pilot: [pilot.grey, pilot.tunnel, pilot.red, pilot.awake],
            since: if (0.0..CUT).contains(&since) { since as f32 } else { -1.0 },
            pad: [0.0; 3],
        };
        gpu.queue.write_buffer(&self.fixed.uniforms, 0, bytemuck::bytes_of(&uniforms));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("meter and glow"), ..Default::default() });
            pass.set_bind_group(0, frame_group, &[]);
            pass.set_bind_group(1, &self.sized.meter, &[]);
            for (pipeline, groups) in [(LOOK, (5, 3)), (SETTLE, (1, 1))] {
                pass.set_pipeline(&self.compute[pipeline]);
                pass.dispatch_workgroups(groups.0, groups.1, 1);
            }
            for d in &self.sized.dispatches {
                pass.set_pipeline(&self.compute[d.pipeline]);
                pass.set_bind_group(0, &d.group, &[]);
                pass.dispatch_workgroups(d.groups.0, d.groups.1, 1);
            }
        }
        match &self.sized.enlarge {
            None => wiring::cover(encoder, "develop", &self.show, &[&self.sized.develop], &[output]),
            Some((picture, group)) => {
                wiring::cover(encoder, "develop", &self.keep, &[&self.sized.develop], &[&picture.view]);
                wiring::cover(encoder, "enlarge", &self.enlarge, &[group], &[output]);
            }
        }
    }
}

impl Fixed {
    fn sized(&self, gpu: &Gpu, inputs: &Inputs<'_>) -> Sized {
        let device = &gpu.device;
        let sampler = || wgpu::BindingResource::Sampler(&self.sampler);
        let glow_size = |i: usize| ((inputs.scene_size.0 >> (i + 2)).max(1), (inputs.scene_size.1 >> (i + 2)).max(1));
        let glow = |label, i| gpu.canvas(label, glow_size(i), HDR_FORMAT).view;
        let shrunk: Vec<_> = (0..GLOWS).map(|i| glow("glow shrunk", i)).collect();
        let spread: Vec<_> = (0..GLOWS - 1).map(|i| glow("glow spread", i)).collect();

        let meter = wiring::group(
            device,
            "meter",
            &self.meter_layout,
            &[seen(inputs.scene), self.uniforms.as_entire_binding(), self.meter.as_entire_binding()],
        );
        let mut dispatches = Vec::new();
        let mut bloom = |pipeline, fine: &wgpu::TextureView, coarse: &wgpu::TextureView, out: &wgpu::TextureView, i| {
            let group = wiring::group(
                device,
                "bloom",
                &self.bloom_layout,
                &[sampler(), seen(fine), seen(coarse), seen(out), self.meter.as_entire_binding()],
            );
            let (w, h) = glow_size(i);
            dispatches.push(Dispatch { pipeline, group, groups: (w.div_ceil(8), h.div_ceil(8)) });
        };
        bloom(PICK, inputs.scene, inputs.scene, &shrunk[0], 0);
        for i in 1..GLOWS {
            bloom(SHRINK, &shrunk[i - 1], &shrunk[i - 1], &shrunk[i], i);
        }
        for i in (0..GLOWS - 1).rev() {
            let coarse = if i == GLOWS - 2 { &shrunk[i + 1] } else { &spread[i + 1] };
            bloom(SPREAD, &shrunk[i], coarse, &spread[i], i);
        }

        let develop = wiring::group(
            device,
            "develop",
            &self.develop_layout,
            &[
                inputs.frame.as_entire_binding(),
                sampler(),
                seen(inputs.scene),
                seen(&spread[0]),
                seen(&self.film),
                self.meter.as_entire_binding(),
                self.uniforms.as_entire_binding(),
            ],
        );
        let enlarge = (inputs.scene_size != inputs.display_size).then(|| {
            let picture = gpu.target("picture", inputs.scene_size, PICTURE_FORMAT, 1);
            let group =
                wiring::group(device, "enlarge", &self.enlarge_layout, &[inputs.frame.as_entire_binding(), sampler(), seen(&picture.view)]);
            (picture, group)
        });
        Sized { meter, dispatches, develop, enlarge }
    }
}

fn film_cube(gpu: &Gpu) -> wgpu::TextureView {
    let n = film::SIZE;
    let size = wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("film"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&film::cube()),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 8), rows_per_image: Some(n) },
        size,
    );
    texture.create_view(&Default::default())
}
