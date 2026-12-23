//! Photographs. A picture is drawn many times over one opening of the shutter, from all over the glass of
//! the lens, and the average is kept. So whatever moved is smeared, whatever the lens did not focus on is
//! soft, and edges are clean, with nothing in the renderer that knows about any of it.
//!
//! One exposure goes with each picture on the display, at the cost of an ordinary one.

use crate::gpu::{Gpu, HDR_FORMAT, Target};
use crate::wiring::{self, Slot};
use crate::{Renderer, Scene};

/// A place on the display, in pixels: left, top, width and height.
pub type Rect = [f32; 4];

pub struct Darkroom {
    size: (u32, u32),
    /// The latest exposure.
    one: Target,
    /// The average so far.
    sum: Target,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    from_one: wgpu::BindGroup,
    from_sum: wgpu::BindGroup,
    add: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    print: wgpu::RenderPipeline,
    taken: u32,
}

/// Copies a photograph out of the graphics card while the game goes on.
pub struct Copying {
    buffer: wgpu::Buffer,
    size: (u32, u32),
    row: u32,
    ready: std::sync::Arc<std::sync::atomic::AtomicU8>,
}

/// Width, height, and rows of red, green, blue and alpha.
pub type Print = (u32, u32, Vec<u8>);

const PRINT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// The part of a picture that is the photograph, in pixels. On a display that is taller than it is wide it is
/// the middle, half as wide again as it is tall.
pub fn kept(size: (u32, u32)) -> (u32, u32) {
    if size.0 < size.1 { (size.0, ((size.0 as f32 / 1.5).round() as u32).max(1)) } else { size }
}

impl Darkroom {
    /// `format` and `size` are those that the renderer was made for.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Darkroom {
        let device = &gpu.device;
        let layout = wiring::layout(device, "darkroom", wgpu::ShaderStages::FRAGMENT, &[Slot::Sampler, Slot::Flat]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("darkroom"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shader = gpu.shader("darkroom", &[include_str!("shaders/darkroom.wgsl")]);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("darkroom"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label, format, blend, entry| pipeline(device, &pipeline_layout, &shader, label, format, blend, entry);
        let [one, sum] = targets(gpu, format, size);
        let [from_one, from_sum] = [&one, &sum].map(|t| group(gpu, &layout, &sampler, t));
        Darkroom {
            size,
            add: pipeline("expose", HDR_FORMAT, Some(MIXED), "fs"),
            show: pipeline("show photograph", format, None, "fs_middle"),
            print: pipeline("print photograph", PRINT_FORMAT, None, "fs_middle"),
            layout,
            sampler,
            one,
            sum,
            from_one,
            from_sum,
            taken: 0,
        }
    }

    pub fn resize(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) {
        if size != self.size {
            self.size = size;
            [self.one, self.sum] = targets(gpu, format, size);
            [self.from_one, self.from_sum] = [&self.one, &self.sum].map(|t| group(gpu, &self.layout, &self.sampler, t));
            self.taken = 0;
        }
    }

    /// Start a new photograph.
    pub fn clear(&mut self) {
        self.taken = 0;
    }

    /// Exposures in the photograph so far.
    pub fn taken(&self) -> u32 {
        self.taken
    }

    /// Where to draw the next exposure, for a caller with a scaler of its own. Then call [`Darkroom::keep`].
    pub fn film(&self) -> &wgpu::TextureView {
        &self.one.view
    }

    /// Draw one exposure and add it.
    pub fn expose(&mut self, renderer: &mut Renderer, scene: &Scene<'_>) {
        renderer.draw(scene, &self.one.view);
        self.keep(&renderer.gpu);
    }

    /// Add what is on the film to the photograph.
    pub fn keep(&mut self, gpu: &Gpu) {
        let share = 1.0 / f64::from(self.taken + 1);
        let load = if self.taken == 0 { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
        pass(gpu, &self.add, &self.from_one, &self.sum.view, load, None, share);
        self.taken += 1;
    }

    /// Put what is on the film, not yet a photograph, into a place on the display. The rest goes dark.
    pub fn show_film(&self, gpu: &Gpu, at: Rect, output: &wgpu::TextureView) {
        pass(gpu, &self.show, &self.from_one, output, wgpu::LoadOp::Clear(SURROUND), Some(at), 1.0);
    }

    /// Put the photograph into a place on the display. The rest goes dark.
    pub fn show(&self, gpu: &Gpu, at: Rect, output: &wgpu::TextureView) {
        pass(gpu, &self.show, &self.from_sum, output, wgpu::LoadOp::Clear(SURROUND), Some(at), 1.0);
    }

    /// Begin to copy the photograph out. Ask [`Copying::take`] for it with each picture after this.
    pub fn copy(&self, gpu: &Gpu) -> Copying {
        let size = kept(self.size);
        let print = gpu.target("print", size, PRINT_FORMAT, 1);
        pass(gpu, &self.print, &self.from_sum, &print.view, wgpu::LoadOp::Clear(wgpu::Color::BLACK), None, 1.0);
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("print"),
            size: u64::from(row) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        encoder.copy_texture_to_buffer(print.texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, print.texture.size());
        gpu.queue.submit([encoder.finish()]);
        let ready = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
        let tell = ready.clone();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| tell.store(if r.is_ok() { 1 } else { 2 }, std::sync::atomic::Ordering::Release));
        Copying { buffer, size, row, ready }
    }
}

/// One picture that gives way to those that come after it.
pub struct Dissolve {
    still: Target,
    from: wgpu::BindGroup,
    mix: wgpu::RenderPipeline,
}

impl Dissolve {
    /// `format` and `size` are those of the display.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> Dissolve {
        let device = &gpu.device;
        let layout = wiring::layout(device, "darkroom", wgpu::ShaderStages::FRAGMENT, &[Slot::Sampler, Slot::Flat]);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("dissolve"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let shader = gpu.shader("darkroom", &[include_str!("shaders/darkroom.wgsl")]);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("dissolve"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let still = gpu.target("still", size, format, 1);
        Dissolve { from: group(gpu, &layout, &sampler, &still), still, mix: pipeline(device, &pipeline_layout, &shader, "dissolve", format, Some(MIXED), "fs") }
    }

    /// Where to draw the picture that is to go.
    pub fn still(&self) -> &wgpu::TextureView {
        &self.still.view
    }

    /// Lay it over a newer one: 1 hides that, 0 shows it.
    pub fn over(&self, gpu: &Gpu, output: &wgpu::TextureView, share: f64) {
        pass(gpu, &self.mix, &self.from, output, wgpu::LoadOp::Load, None, share);
    }
}

const PART: wgpu::BlendComponent = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Constant, dst_factor: wgpu::BlendFactor::OneMinusConstant, operation: wgpu::BlendOperation::Add };
const MIXED: wgpu::BlendState = wgpu::BlendState { color: PART, alpha: PART };

fn pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule, label: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>, entry: &str) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn pass(gpu: &Gpu, pipeline: &wgpu::RenderPipeline, from: &wgpu::BindGroup, to: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, at: Option<Rect>, share: f64) {
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("darkroom") });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("darkroom"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        if let Some([left, top, width, height]) = at {
            pass.set_viewport(left, top, width.max(1.0), height.max(1.0), 0.0, 1.0);
        }
        pass.set_pipeline(pipeline);
        pass.set_blend_constant(wgpu::Color { r: share, g: share, b: share, a: share });
        pass.set_bind_group(0, from, &[]);
        pass.draw(0..3, 0..1);
    }
    gpu.queue.submit([encoder.finish()]);
}

const SURROUND: wgpu::Color = wgpu::Color { r: 0.0035, g: 0.0038, b: 0.0045, a: 1.0 };

impl Copying {
    /// Width, height and rows of red, green, blue and alpha, once they are here. An error when they never
    /// will be.
    pub fn take(&self, gpu: &Gpu) -> Option<Result<Print, String>> {
        // A browser sees to this by itself.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        match self.ready.load(std::sync::atomic::Ordering::Acquire) {
            0 => None,
            1 => Some(self.buffer.slice(..).get_mapped_range().map_err(|e| e.to_string()).map(|mapped| {
                let line = self.size.0 as usize * 4;
                (self.size.0, self.size.1, mapped.chunks(self.row as usize).flat_map(|r| &r[..line]).copied().collect())
            })),
            _ => Some(Err("the graphics card kept the photograph".into())),
        }
    }
}

fn targets(gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32)) -> [Target; 2] {
    [gpu.target("film", size, format, 1), gpu.target("photograph", size, HDR_FORMAT, 1)]
}

fn group(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, from: &Target) -> wgpu::BindGroup {
    wiring::group(&gpu.device, "darkroom", layout, &[wgpu::BindingResource::Sampler(sampler), wiring::seen(&from.view)])
}
