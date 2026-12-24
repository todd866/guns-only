//! Lines and lettering drawn over the finished picture, always at the display's full size.
//!
//! A separate pass with nothing shared, so that instruments stay sharp whatever size the scene is
//! drawn at, and nothing in the scene can cover them.

use crate::gpu::Gpu;
use crate::lettering;
use crate::wgpu;

/// One straight line with round ends, or a box when it has corners, in pixels from the top left. Colour is linear light.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Stroke {
    ends: [f32; 4],
    width: f32,
    color: [f32; 4],
    corner: f32,
}

/// Everything to draw this frame. Places are in units of which 1080 fill the height, from the top
/// left, whatever the display.
#[derive(Clone, Debug)]
pub struct Overlay {
    strokes: Vec<Stroke>,
    scale: f32,
    pub width: f32,
    /// Draw the four buttons of a controller as they lie, and not by letters that may be printed elsewhere on this one.
    pub by_place: bool,
}

pub const HEIGHT: f32 = 1080.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

/// Red, green and blue as linear light, then how solid.
pub type Ink = [f32; 4];

impl Overlay {
    pub fn new(display: (u32, u32)) -> Overlay {
        let scale = display.1.max(1) as f32 / HEIGHT;
        Overlay { strokes: Vec::new(), scale, width: display.0 as f32 / scale, by_place: false }
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Left, top, right and bottom of everything drawn, in pixels.
    pub fn bounds(&self) -> [f32; 4] {
        self.strokes.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, s| {
            let ([x0, y0, x1, y1], half) = (s.ends, s.width * 0.5);
            let past = if s.corner > 0.0 { 0.0 } else { half };
            [b[0].min(x0.min(x1) - past), b[1].min(y0.min(y1) - half), b[2].max(x0.max(x1) + past), b[3].max(y0.max(y1) + half)]
        })
    }

    pub fn line(&mut self, from: [f32; 2], to: [f32; 2], width: f32, ink: Ink) {
        let s = self.scale;
        // Thinner than a pixel would flicker, so it fades instead.
        let px = width * s;
        let color = [ink[0], ink[1], ink[2], ink[3] * px.min(1.0)];
        self.strokes.push(Stroke {
            ends: [from[0] * s, from[1] * s, to[0] * s, to[1] * s],
            width: px.max(1.0),
            color,
            corner: 0.0,
        });
    }

    pub fn ring(&mut self, middle: [f32; 2], radius: f32, width: f32, ink: Ink) {
        const SIDES: usize = 20;
        let at = |i: usize| {
            let (s, c) = (i as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos();
            [middle[0] + radius * s, middle[1] + radius * c]
        };
        for i in 0..SIDES {
            self.line(at(i), at(i + 1), width, ink);
        }
    }

    /// A filled box with rounded corners.
    pub fn panel(&mut self, top_left: [f32; 2], size: [f32; 2], corner: f32, ink: Ink) {
        let s = self.scale;
        let (left, middle, right) = (top_left[0] * s, (top_left[1] + size[1] * 0.5) * s, (top_left[0] + size[0]) * s);
        self.strokes.push(Stroke {
            ends: [left, middle, right, middle],
            width: size[1] * s,
            color: ink,
            corner: (corner * s).max(0.01),
        });
    }

    /// Whether [`Overlay::text`] has anything to draw for this letter.
    pub fn draws(letter: char) -> bool {
        lettering::draws(letter)
    }

    pub fn text_width(text: &str, height: f32) -> f32 {
        lettering::width(text) * height
    }

    /// Letters whose capitals are `height` tall, standing on `y`.
    pub fn text(&mut self, text: &str, at: [f32; 2], align: Align, height: f32, ink: Ink) {
        let wide = lettering::width(text) * height;
        let left = at[0] - wide * [0.0, 0.5, 1.0][align as usize];
        lettering::write(text, self.by_place, |a, b| {
            let place = |p: [f32; 2]| [left + p[0] * height, at[1] - p[1] * height];
            self.line(place(a), place(b), height * 0.11, ink);
        });
    }

    /// Put a dark edge under everything drawn since `from`, so that it reads against a bright sky.
    pub fn shade_since(&mut self, from: usize, ink: Ink) {
        let edge = 2.2 * self.scale;
        let under: Vec<Stroke> =
            self.strokes[from..].iter().map(|s| Stroke { width: s.width + edge, color: ink, ..*s }).collect();
        self.strokes.splice(from..from, under);
    }

    /// Where the next thing drawn will be, for [`Overlay::shade_since`].
    pub fn mark(&self) -> usize {
        self.strokes.len()
    }
}

pub struct OverlayPass {
    pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    group: wgpu::BindGroup,
    strokes: wgpu::Buffer,
}

impl OverlayPass {
    /// `format` is what the output stores.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> OverlayPass {
        let device = &gpu.device;
        let shader = gpu.shader("overlay", &[include_str!("shaders/overlay.wgsl")]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay size"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Stroke>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32, 2 => Float32x4, 3 => Float32],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        OverlayPass { pipeline, screen, group, strokes: stroke_buffer(gpu, 64 << 10) }
    }

    pub fn draw(&mut self, gpu: &Gpu, overlay: &Overlay, display: (u32, u32), output: &wgpu::TextureView) {
        if overlay.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&overlay.strokes);
        if bytes.len() as u64 > self.strokes.size() {
            self.strokes = stroke_buffer(gpu, (bytes.len() as u64).next_power_of_two());
        }
        let (w, h) = (display.0.max(1) as f32, display.1.max(1) as f32);
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::bytes_of(&[w, h, 1.0 / w, 1.0 / h]));
        gpu.queue.write_buffer(&self.strokes, 0, bytes);
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("overlay") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_vertex_buffer(0, self.strokes.slice(..));
            pass.draw(0..4, 0..overlay.strokes.len() as u32);
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

/// Room for a frame's strokes, which are written afresh every time.
fn stroke_buffer(gpu: &Gpu, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("overlay strokes"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_mean_the_same_on_every_display() {
        for size in [(1920, 1080), (3840, 2160), (2560, 1664)] {
            let mut o = Overlay::new(size);
            o.line([0.0, HEIGHT], [o.width, HEIGHT], 2.0, [1.0; 4]);
            let s = o.strokes[0];
            assert!((s.ends[2] - size.0 as f32).abs() < 0.01 && (s.ends[1] - size.1 as f32).abs() < 0.01);
        }
    }

    #[test]
    fn text_keeps_to_its_side() {
        let mut o = Overlay::new((1920, 1080));
        o.text("400 KT", [900.0, 500.0], Align::Right, 30.0, [1.0; 4]);
        assert!(!o.is_empty() && o.strokes.iter().all(|s| s.ends[0] <= 900.1 && s.ends[2] <= 900.1));
    }

    #[test]
    fn an_edge_goes_underneath() {
        let mut o = Overlay::new((1920, 1080));
        o.line([0.0, 0.0], [9.0, 0.0], 2.0, [1.0; 4]);
        o.shade_since(0, [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(o.strokes.len(), 2);
        assert!(o.strokes[0].width > o.strokes[1].width && o.strokes[0].color[0] == 0.0);
    }
}
