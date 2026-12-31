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
#[derive(Clone, Debug, PartialEq)]
pub struct Overlay {
    strokes: Vec<Stroke>,
    /// One contiguous set of luminous strokes, between the outside view and the ordinary controls.
    projection: Option<(std::ops::Range<u32>, f32)>,
    scale: f32,
    pub width: f32,
    /// Draw the four buttons of a controller as they lie, and not by letters that may be printed elsewhere on this one.
    pub by_place: bool,
    /// How tall the smallest letters drawn so far are, in pixels, and where all of them are.
    smallest: f32,
    words: [f32; 4],
    /// Each thing that is written, and where: left, top, right and bottom, in the units of `width`.
    labels: Vec<(String, [f32; 4])>,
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
        Overlay { strokes: Vec::new(), projection: None, scale, width: display.0 as f32 / scale, by_place: false, smallest: 0.0, words: [0.0; 4], labels: Vec::new() }
    }

    /// Everything written so far and the box it fills: left, top, right and bottom, in the units of [`Overlay::width`].
    pub fn labels(&self) -> &[(String, [f32; 4])] {
        &self.labels
    }

    /// Nothing is written there yet: left, top, right and bottom.
    pub fn is_clear(&self, [l, t, r, b]: [f32; 4]) -> bool {
        self.labels.iter().all(|(_, [left, top, right, bottom])| *left >= r || *right <= l || *top >= b || *bottom <= t)
    }

    /// Keep this room for something drawn without words, so that nothing is written over it.
    pub fn keep(&mut self, room: [f32; 4]) {
        self.labels.push((String::new(), room));
    }

    /// Draw this if the room that its words take together is free, and leave all of it out if anything is written there.
    pub fn where_clear(&mut self, draw: impl FnOnce(&mut Overlay)) -> bool {
        let (strokes, labels, smallest, words) = (self.strokes.len(), self.labels.len(), self.smallest, self.words);
        draw(self);
        let new = self.labels.split_off(labels);
        let around = |[l, t, r, b]: [f32; 4], (_, at): &(String, [f32; 4])| [l.min(at[0]), t.min(at[1]), r.max(at[2]), b.max(at[3])];
        let clear = new.is_empty() || self.is_clear(new.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], around));
        if clear {
            self.labels.extend(new);
        } else {
            self.strokes.truncate(strokes);
            (self.smallest, self.words) = (smallest, words);
        }
        clear
    }

    /// How tall the smallest letters drawn are, in pixels: what there is to read at its least. 0 if there are none.
    pub fn smallest_text(&self) -> f32 {
        self.smallest
    }

    /// Where every letter drawn is, as [`Overlay::bounds`]: all 0 until there are any.
    pub fn text_bounds(&self) -> [f32; 4] {
        self.words
    }

    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Left, top, right and bottom of everything drawn, in pixels.
    pub fn bounds(&self) -> [f32; 4] {
        self.strokes.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, s| {
            let ([x0, y0, x1, y1], half) = (s.ends, s.width * 0.5);
            let past = if s.corner != 0.0 { 0.0 } else { half };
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

    /// Translucent instrument glass, drawn in the same pass as the markings.
    /// Negative radius distinguishes a lens without changing the stroke layout.
    pub fn lens(&mut self, at: [f32;2], size: [f32;2], radius:f32, tint: Ink) {
        self.panel(at,size,radius.min(size[0].min(size[1])*0.5),tint);
        self.strokes.last_mut().unwrap().corner *= -1.;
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
        self.labels.push((text.to_owned(), [left, at[1] - height, left + wide, at[1]]));
        self.record_text(height,[left,at[1]-height,left+wide,at[1]]);
        lettering::write(text, self.by_place, |a, b| {
            let place = |p: [f32; 2]| [left + p[0] * height, at[1] - p[1] * height];
            self.line(place(a), place(b), height * 0.11, ink);
        });
    }

    /// Stroke lettering on a plane seen from an angle. Map the pen and the
    /// four corners of the word through the same projection as its bezel.
    pub fn text_on_plane(&mut self, text: &str, centre: [f32;2], height: f32, ink: Ink, map: impl Fn([f32;2])->[f32;2]) {
        let half = Self::text_width(text,height)*0.5;
        let [x,y] = centre;
        let [a,b,c,d] = [[x-half,y-height*0.5],[x+half,y-height*0.5],[x-half,y+height*0.5],[x+half,y+height*0.5]].map(&map);
        let size = |p: [f32;2],q: [f32;2]| (p[0]-q[0]).hypot(p[1]-q[1]);
        let mut bounds = [a[0],a[1],a[0],a[1]];
        for [x,y] in [b,c,d] {
            let [l,t,r,b] = bounds;
            bounds = [l.min(x),t.min(y),r.max(x),b.max(y)];
        }
        self.labels.push((text.to_owned(), bounds));
        self.record_text(size(a,c).min(size(b,d)),bounds);
        let place = |p: [f32;2]| map([x-half+p[0]*height,y+(0.5-p[1])*height]);
        lettering::write(text,self.by_place,|a,b| self.line(place(a),place(b),height*0.11,ink));
    }

    fn record_text(&mut self, height: f32, bounds: [f32;4]) {
        let [x,y,u,v] = bounds.map(|p| p*self.scale);
        let h = height*self.scale;
        self.smallest = if self.smallest == 0.0 { h } else { self.smallest.min(h) };
        let [l,t,r,b] = self.words;
        self.words = [if l==0.0 { x } else { l.min(x) },if t==0.0 { y } else { t.min(y) },r.max(u),b.max(v)];
    }

    /// Clip projected strokes without changing their angular position. Keep round caps inside too.
    pub fn clip_lines_since(&mut self, from: usize, rect: [f32; 4]) {
        let [l,t,r,b] = rect.map(|v| v*self.scale);
        let mut i = 0;
        self.strokes.retain_mut(|s| {
            i += 1;
            if i <= from { return true; }
            let h = s.width*0.5;
            let [x,y,u,v] = s.ends;
            let (dx,dy) = (u-x,v-y);
            let (mut lo,mut hi) = (0.0f32,1.0f32);
            for (delta,room) in [(-dx,x-l-h),(dx,r-x-h),(-dy,y-t-h),(dy,b-y-h)] {
                if delta < 0.0 { lo = lo.max(room/delta); }
                else if delta > 0.0 { hi = hi.min(room/delta); }
                else if room < 0.0 { return false; }
            }
            if lo >= hi { return false; }
            s.ends = [x+lo*dx,y+lo*dy,x+hi*dx,y+hi*dy];
            true
        });
    }

    /// Leave a clear disc under a line symbol, allowing for round ends and
    /// the outline to come. Keep paired strokes (a corner or a dash) together.
    pub fn clear_disc_since(&mut self, from: usize, centre: [f32; 2], radius: f32, edge: f32, group: usize) {
        let [x, y] = centre.map(|v| v * self.scale);
        let gap = radius * self.scale + edge * 0.5;
        let outside = |s: &Stroke| {
            let [a, b, u, v] = s.ends;
            let (dx, dy) = (u - a, v - b);
            let along = ((x - a)*dx + (y - b)*dy) / (dx*dx + dy*dy).max(f32::EPSILON);
            let t = along.clamp(0.0, 1.0);
            (a + t*dx - x).powi(2) + (b + t*dy - y).powi(2) > (gap + s.width * 0.5).powi(2)
        };
        let mut keep = from;
        let end = self.strokes.len();
        for start in (from..end).step_by(group) {
            let next = (start + group).min(end);
            if self.strokes[start..next].iter().all(outside) {
                if keep != start { self.strokes.copy_within(start..next, keep); }
                keep += next - start;
            }
        }
        self.strokes.truncate(keep);
    }

    /// Put a dark edge under everything drawn since `from`, so that it reads against a bright sky.
    pub fn shade_since(&mut self, from: usize, ink: Ink) {
        self.outline_since(from, ink, 2.2 * self.scale);
    }

    /// At least one pixel of contrast on each side of a flight symbol.
    pub fn edge_width(&self, width: f32) -> f32 {
        (width * self.scale).max(2.0)
    }

    /// Keep the outline visible even on a small framebuffer in bright sun.
    pub fn outline_since(&mut self, from: usize, ink: Ink, edge: f32) {
        let under: Vec<Stroke> =
            self.strokes[from..].iter().filter(|s| s.corner >= 0.).map(|s| Stroke { width: s.width + edge, color: ink, ..*s }).collect();
        self.strokes.splice(from..from, under);
    }

    /// Draw this group as light from a single source. The caller assigns relative
    /// intensity to each symbol. Do not bake the dimmer into the 8-bit mask.
    pub fn project_since(&mut self, from: usize, drive: f32, intensity: impl Fn(Ink) -> f32) {
        let end = self.mark();
        if end == from { return; }
        assert!(self.projection.is_none());
        for stroke in &mut self.strokes[from..] {
            stroke.color[0] = intensity(stroke.color).clamp(0.0, 1.0);
        }
        self.projection = Some((from as u32..end as u32, drive.clamp(0.0, 1.0)));
    }

    /// Projector artwork for the modelling tools. Endpoints and diameter in display
    /// pixels, then intensity before the dimmer. Excludes unrelated controls and panels.
    pub fn projected_lines(&self) -> impl Iterator<Item = ([f32; 4], f32, f32)> + '_ {
        self.projection.iter().flat_map(|(range, _)| {
            self.strokes[range.start as usize..range.end as usize].iter()
                .filter(|s| s.corner == 0.0)
                .map(|s| (s.ends, s.width, s.color[0] * s.color[3]))
        })
    }

    /// Estimate the contrast of a full-coverage stroke and its edge over
    /// a uniform background. Uses linear light and the projector's peak
    /// response. This is a layout check, independent of GPU rasterisation.
    pub fn digit_contrast(&self, bounds: [f32;4], background: f32) -> Option<f32> {
        let [l,t,r,b] = bounds.map(|v| v*self.scale);
        let mut least = f32::INFINITY;
        let luminance = |[r,g,b,_]: Ink| 0.2126*r + 0.7152*g + 0.0722*b;
        for (i,stroke) in self.strokes.iter().enumerate() {
            let [x,y,u,v] = stroke.ends;
            if stroke.corner != 0.0 || x.min(u)<l || x.max(u)>r || y.min(v)<t || y.max(v)>b { continue; }
            let (core,edge) = if let Some((_,drive)) = self.projection.as_ref()
                .filter(|(range,_)| range.contains(&(i as u32)))
            {
                let light = 3.0738605 * drive * drive * stroke.color[0] * stroke.color[3];
                let weight = light / (1.0+light);
                let shade = (drive/0.3).min(1.0);
                let cover = 0.94*shade*shade*(3.0-2.0*shade);
                (weight + background*(1.0-cover),background*(1.0-cover))
            } else {
                if luminance(stroke.color)<0.4 { continue; }
                let Some(border) = self.strokes[..i].iter().rev().find(|s| s.ends == stroke.ends && s.width > stroke.width)
                    else { continue };
                let blend = |ink: Ink| luminance(ink)*ink[3] + background*(1.0-ink[3]);
                (blend(stroke.color),blend(border.color))
            };
            least = least.min((core+0.05)/(edge+0.05));
        }
        least.is_finite().then_some(least)
    }

    /// Where the next thing drawn will be, for [`Overlay::shade_since`].
    pub fn mark(&self) -> usize {
        self.strokes.len()
    }
}

pub struct OverlayPass {
    pipeline: wgpu::RenderPipeline,
    expose: wgpu::RenderPipeline,
    project: wgpu::RenderPipeline,
    plate: Option<Plate>,
    tiles: Tiles,
    screen: wgpu::Buffer,
    group: wgpu::BindGroup,
    strokes: wgpu::Buffer,
}

/// Reuse a single byte per pixel. There is no copy or readback of the scene.
struct Plate {
    size: (u32, u32),
    mask: crate::Target,
    group: wgpu::BindGroup,
}

/// Only run the compositor over tiles that contain projected lines. A tile
/// appears once even when several letters cross it. Reuse the lists each frame.
#[derive(Default)]
struct Tiles {
    used: Vec<bool>,
    rects: Vec<[f32; 4]>,
}

impl Tiles {
    fn cover(&mut self, (w,h): (u32,u32), lines: &[Stroke]) {
        const SIDE: u32 = 64;
        let (cols, rows) = (w.max(1).div_ceil(SIDE), h.max(1).div_ceil(SIDE));
        self.used.clear();
        self.used.resize((cols * rows) as usize, false);
        self.rects.clear();
        let tile = |p: f32| p as u32 / SIDE;
        for s in lines {
            let [x,y,u,v] = s.ends;
            let r = s.width * 0.5 + 1.0;
            // Reject the part of the last tile beyond the actual viewport as well.
            if x.max(u)+r <= 0.0 || y.max(v)+r <= 0.0 || x.min(u)-r >= w as f32 || y.min(v)-r >= h as f32 {
                continue;
            }
            for j in tile(y.min(v)-r)..=tile(y.max(v)+r).min(rows-1) {
                for i in tile(x.min(u)-r)..=tile(x.max(u)+r).min(cols-1) {
                    if !std::mem::replace(&mut self.used[(j*cols+i) as usize], true) {
                        self.rects.push([i*SIDE, j*SIDE, (i+1)*SIDE, (j+1)*SIDE].map(|x| x as f32));
                    }
                }
            }
        }
    }
}

impl OverlayPass {
    /// `format` is what the output stores.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> OverlayPass {
        let device = &gpu.device;
        let shader = gpu.shader("overlay", &[
            include_str!("shaders/hud-optics.wgsl"), include_str!("shaders/overlay.wgsl"),
        ]);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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
            size: 32,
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
        let strokes = |format, blend, entry| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipeline = strokes(format, wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING, "fs");
        // A line joint is part of a single projected shape. Summing the ends of
        // adjacent segments would leave bright dots on every ring and digit.
        let peak = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max,
        };
        let expose = strokes(wgpu::TextureFormat::R8Unorm, wgpu::BlendState { color: peak, alpha: peak }, "expose");
        let image = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HUD mask"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
                },
            }],
        });
        let optics = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HUD light"), bind_group_layouts: &[Some(&layout), Some(&image)], immediate_size: 0,
        });
        let project = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HUD light"), layout: Some(&optics),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("field"), compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<[f32; 4]>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("project"), compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None, cache: None,
        });
        OverlayPass { pipeline, expose, project, plate: None, tiles: Tiles::default(), screen, group,
            strokes: stroke_buffer(gpu, 64 << 10) }
    }

    fn expose(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, size: (u32,u32), lines: std::ops::Range<u32>) {
        if self.plate.as_ref().is_none_or(|p| p.size != size) {
            let mask = gpu.target("HUD mask", size, wgpu::TextureFormat::R8Unorm, 1);
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("HUD mask"), layout: &self.project.get_bind_group_layout(1),
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&mask.view) }],
            });
            self.plate = Some(Plate { size, mask, group });
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("HUD mask"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.plate.as_ref().unwrap().mask.view, resolve_target: None, depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.expose);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.strokes.slice(..));
        pass.draw(0..4, lines);
    }

    pub fn draw(&mut self, gpu: &Gpu, overlay: &Overlay, display: (u32, u32), output: &wgpu::TextureView) {
        if overlay.is_empty() {
            return;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&overlay.strokes);
        let offset = bytes.len() as u64;
        let rects = if let Some((lines, _)) = &overlay.projection {
            self.tiles.cover(display, &overlay.strokes[lines.start as usize..lines.end as usize]);
            bytemuck::cast_slice::<_,u8>(&self.tiles.rects)
        } else { &[] };
        let room = offset + rects.len() as u64;
        if room > self.strokes.size() {
            self.strokes = stroke_buffer(gpu, room.next_power_of_two());
        }
        if !rects.is_empty() { gpu.queue.write_buffer(&self.strokes, offset, rects); }
        let (w, h) = (display.0.max(1) as f32, display.1.max(1) as f32);
        let drive = overlay.projection.as_ref().map_or(0.0, |(_, drive)| *drive);
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::bytes_of(&[w, h, 1.0/w, 1.0/h, drive, 0.0, 0.0, 0.0]));
        gpu.queue.write_buffer(&self.strokes, 0, bytes);
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("overlay") });
        if let Some((lines, _)) = &overlay.projection {
            self.expose(gpu, &mut encoder, display, lines.clone());
        }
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
            let mut start = 0;
            if let Some((lines, _)) = &overlay.projection {
                if lines.start != 0 { pass.draw(0..4, 0..lines.start); }
                if !self.tiles.rects.is_empty() {
                    pass.set_pipeline(&self.project);
                    pass.set_bind_group(1, &self.plate.as_ref().unwrap().group, &[]);
                    pass.set_vertex_buffer(0, self.strokes.slice(offset..));
                    pass.draw(0..4, 0..self.tiles.rects.len() as u32);
                    pass.set_vertex_buffer(0, self.strokes.slice(..));
                    pass.set_pipeline(&self.pipeline);
                }
                start = lines.end;
            }
            if start < overlay.mark() as u32 { pass.draw(0..4, start..overlay.mark() as u32); }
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
    fn the_mask_includes_both_sides_of_a_tile_edge_and_never_adds_light_twice() {
        let mut o = Overlay::new((1920,1080));
        o.line([-3.0,64.0], [126.0,64.0], 3.0, [1.0;4]);
        o.line([66.0,64.0], [127.0,64.0], 2.0, [1.0;4]);
        let mut tiles = Tiles::default();
        tiles.cover((1920,1080), &o.strokes);
        assert_eq!(tiles.rects.len(), 6);
        tiles.cover((65,32), &o.strokes);
        assert!(tiles.rects.is_empty());
    }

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
    fn lens_preserves_bounds_and_does_not_get_an_opaque_underlay() {
        let mut o = Overlay::new((1920,1080));
        o.lens([12.,12.],[220.,60.],60.,[0.5;4]);
        o.shade_since(0,[0.,0.,0.,0.9]);
        assert_eq!(o.bounds(),[12.,12.,232.,72.]);
        assert_eq!(o.strokes.len(),1);
        assert_eq!(o.strokes[0].corner,-30.);
    }

    #[test]
    fn projected_digits_and_word_bounds_follow_the_same_rays() {
        let warp = |[x,y]: [f32;2]| {
            let z = 1.0+(x-900.0)*0.0007;
            [700.0+(x-900.0)/z,440.0+(y-500.0)/z]
        };
        for size in [(852,393),(1440,900),(1920,1080)] {
            let mut normal = Overlay::new(size);
            let mut tilted = Overlay::new(size);
            normal.text("416", [900.0,510.0], Align::Middle,20.0,[1.0;4]);
            tilted.text_on_plane("416",[900.0,500.0],20.0,[1.0;4],warp);
            let [l,t,r,b] = tilted.text_bounds();
            assert_eq!(normal.mark(),tilted.mark());
            assert!(tilted.mark()>5 && tilted.smallest_text()<20.0*tilted.scale);
            for (a,d) in normal.strokes.iter().zip(&tilted.strokes) {
                for i in [0,2] {
                    let [x,y] = warp([a.ends[i]/normal.scale,a.ends[i+1]/normal.scale]).map(|v| v*normal.scale);
                    assert!((x-d.ends[i]).hypot(y-d.ends[i+1])<0.001);
                    assert!(x>=l-0.001 && y>=t-0.001 && x<=r+0.001 && y<=b+0.001);
                }
            }
        }
    }

    #[test]
    fn an_edge_goes_underneath() {
        let mut o = Overlay::new((1920, 1080));
        o.line([0.0, 0.0], [9.0, 0.0], 2.0, [1.0; 4]);
        o.shade_since(0, [0.0, 0.0, 0.0, 0.5]);
        assert_eq!(o.strokes.len(), 2);
        assert!(o.strokes[0].width > o.strokes[1].width && o.strokes[0].color[0] == 0.0);
    }

    #[test]
    fn a_clear_disc_includes_the_caps_and_ink_under_a_whole_corner() {
        for size in [(852,393), (1366,768), (1920,1080), (3840,2160)] {
            let mut o = Overlay::new(size);
            let mut line = |a,b| o.line(a,b,4.0,[1.0;4]);
            line([0.0,0.0],[200.0,200.0]); // earlier symbol
            line([80.0,100.0],[120.0,100.0]); // both ends outside
            line([80.0,100.0],[80.0,125.0]);
            line([130.0,80.0],[130.0,105.0]); // clear pair
            line([130.0,80.0],[160.0,80.0]);
            line([87.0,100.0],[87.0,100.0]); // only the outline reaches the disc
            line([87.0,80.0],[80.0,80.0]);
            let before = o.strokes.clone();
            o.clear_disc_since(1,[100.0,100.0],10.0,o.edge_width(3.0),2);
            assert_eq!(o.strokes, [before[0],before[3],before[4]]);
        }
    }

    #[test]
    fn artwork_keeps_only_projected_strokes_in_pixel_units() {
        let mut o = Overlay::new((960,540));
        let line = |o: &mut Overlay| o.line([20.0,10.0],[40.0,50.0],3.0,[1.0,1.0,1.0,0.5]);
        line(&mut o);
        assert_eq!(o.projected_lines().count(),0);
        line(&mut o);
        o.panel([5.0,5.0],[50.0,50.0],3.0,[1.0;4]);
        o.project_since(1,0.6,|_| 0.25);
        line(&mut o);
        assert_eq!(o.projected_lines().collect::<Vec<_>>(),[([10.0,5.0,20.0,25.0],1.5,0.125)]);
    }

    #[test]
    fn a_combiner_cuts_crossing_lines_and_keeps_earlier_strokes() {
        let mut o = Overlay::new((1920,1080));
        let ink = [1.0;4];
        o.line([0.0,0.0],[10.0,0.0],2.0,ink);
        let from = o.mark();
        o.line([10.0,140.0],[230.0,140.0],4.0,ink);
        o.line([110.0,210.0],[110.0,20.0],4.0,ink);
        o.line([90.0,130.0],[90.0,170.0],4.0,ink);
        o.clip_lines_since(from,[100.0,100.0,200.0,200.0]);
        assert_eq!(o.mark(),3);
        assert_eq!(o.strokes[0].ends,[0.0,0.0,10.0,0.0]);
        assert_eq!(o.strokes[1].ends,[102.0,140.0,198.0,140.0]);
        assert_eq!(o.strokes[2].ends,[110.0,198.0,110.0,102.0]);
    }
}
