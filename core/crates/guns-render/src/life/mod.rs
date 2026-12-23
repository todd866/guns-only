//! Draws what [`guns_life`] says is there: vehicles, birds, animals and people, their shadows, and
//! dust, smoke and spray.

mod folds;

use guns_core::V3;
use guns_life::picture::{BODIES, PUFFS, WAKES, WASH};
use guns_life::{Body, Picture, Puff, Shape, Sight, Wake};

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::upscale::MOTION_FORMAT;
use crate::wiring::{self, Slot};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL, Scene};
use guns_models::living::shape::Corner;
use guns_models::living::{self as models, Block};

/// Keep in step with `One` in pose.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct One {
    at: [f32; 4],
    turn: [f32; 4],
    tint: [f32; 4],
    pose: [f32; 4],
    moved: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shade {
    at: [f32; 4],
    turn: [f32; 4],
    blocks: [[f32; 8]; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ball {
    at: [f32; 4],
    color: [f32; 4],
    /// Height above the ground, seed, age, and the way it lies.
    more: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Glow {
    at: [f32; 4],
    light: [f32; 4],
}

const SHADES: usize = 512;
const GLOWS: usize = 256;
/// Shadows of small things farther off than this are not seen.
const SHADE_SIGHT: f64 = 900.0;

/// One model, near or far.
#[derive(Clone, Copy, Default)]
struct Span {
    first: u32,
    count: u32,
}

struct Kind {
    /// Near, then far.
    spans: [Span; 2],
    reach: f32,
    shade: [Block; 2],
}

const KINDS: usize = Shape::ALL.len();

pub struct Life {
    kinds: Vec<Kind>,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    ones: wgpu::Buffer,
    shades: wgpu::Buffer,
    balls: wgpu::Buffer,
    glows: wgpu::Buffer,
    wakes: wgpu::Buffer,
    body: wgpu::RenderPipeline,
    shade: wgpu::RenderPipeline,
    puff: wgpu::RenderPipeline,
    blot: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    wake: wgpu::RenderPipeline,
    folds: wgpu::BindGroup,
    motion_layout: wgpu::BindGroupLayout,
    motion: Option<(wgpu::RenderPipeline, wgpu::BindGroup)>,

    /// What to draw next, as it was given.
    bodies: Vec<Body>,
    puffs: Vec<Puff>,
    churned: Vec<Wake>,
    wash: Vec<(V3, f32, f32)>,
    /// Which model each body is drawn with, or none.
    chosen: Vec<u16>,
    /// Rows of each model in `ones`.
    batches: [(u32, u32); KINDS * 2],
    rows: Vec<One>,
    shade_rows: Vec<Shade>,
    ball_rows: Vec<Ball>,
    glow_rows: Vec<Glow>,
    wake_rows: Vec<Glow>,
    last_time: f64,
}

impl Life {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> Life {
        let mut corners: Vec<Corner> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let kinds = Shape::ALL
            .map(|shape| {
                let m = models::model(shape);
                let spans = [&m.near, &m.far].map(|solid| {
                    let (base, first) = (corners.len() as u32, indices.len() as u32);
                    corners.extend_from_slice(&solid.corners);
                    indices.extend(solid.indices.iter().map(|i| i + base));
                    Span { first, count: solid.indices.len() as u32 }
                });
                Kind { spans, reach: m.reach, shade: m.shade }
            })
            .into();
        let room = |label, size: usize| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let full = |label, usage, bytes: &[u8]| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let folds_layout = wiring::layout(&gpu.device, "folds", wgpu::ShaderStages::FRAGMENT, &[Slot::Flat, Slot::Sampler]);
        let again = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("folds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let folds = wiring::group(&gpu.device, "folds", &folds_layout, &[wiring::seen(&folds::texture(gpu)), wgpu::BindingResource::Sampler(&again)]);
        let pipes = Pipes { gpu, frame };
        Life {
            kinds,
            corners: full("life corners", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&corners)),
            indices: full("life indices", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&indices)),
            ones: room("life", BODIES * size_of::<One>()),
            shades: room("life shadows", SHADES * size_of::<Shade>()),
            balls: room("dust", PUFFS * size_of::<Ball>()),
            glows: room("headlamps", GLOWS * size_of::<Glow>()),
            wakes: room("wakes", WAKES * size_of::<Glow>()),
            body: pipes.body(),
            shade: pipes.shade(),
            puff: pipes.puff(&folds_layout, false),
            blot: pipes.puff(&folds_layout, true),
            glow: pipes.glow(),
            wake: pipes.wake(&folds_layout),
            folds,
            motion_layout: wiring::layout(&gpu.device, "motion of life", wgpu::ShaderStages::VERTEX, &[Slot::Uniform]),
            motion: None,
            bodies: Vec::with_capacity(BODIES),
            puffs: Vec::with_capacity(PUFFS),
            churned: Vec::with_capacity(WAKES),
            wash: Vec::with_capacity(WASH),
            chosen: Vec::with_capacity(BODIES),
            batches: [(0, 0); KINDS * 2],
            rows: Vec::with_capacity(BODIES),
            shade_rows: Vec::with_capacity(SHADES),
            ball_rows: Vec::with_capacity(PUFFS),
            glow_rows: Vec::with_capacity(GLOWS),
            wake_rows: Vec::with_capacity(WAKES),
            last_time: f64::MIN,
        }
    }

    /// Have this in the next pictures, until something else is shown.
    pub fn show(&mut self, picture: &Picture) {
        self.bodies.clear();
        self.bodies.extend_from_slice(&picture.bodies);
        self.puffs.clear();
        self.puffs.extend_from_slice(&picture.puffs);
        self.churned.clear();
        self.churned.extend_from_slice(&picture.wakes);
        self.wash.clear();
        self.wash.extend_from_slice(&picture.wash);
    }

    /// And these as well, the farthest puff first.
    pub fn show_also(&mut self, bodies: impl IntoIterator<Item = Body>, puffs: impl IntoIterator<Item = Puff>) {
        let left = PUFFS - self.puffs.len().min(PUFFS);
        self.puffs.extend(puffs.into_iter().take(left));
        let room = BODIES - self.bodies.len().min(BODIES);
        self.bodies.extend(bodies.into_iter().take(room));
    }

    /// Be able to say how it all moves, for a scaler. `before` is [`crate::upscale`]'s account of the last camera.
    pub(crate) fn follow(&mut self, gpu: &Gpu, frame: &wgpu::BindGroupLayout, before: &wgpu::Buffer) {
        let group = wiring::group(&gpu.device, "motion of life", &self.motion_layout, &[before.as_entire_binding()]);
        self.motion = Some((Pipes { gpu, frame }.motion(&self.motion_layout), group));
    }

    /// For the land, which bends with it.
    pub(crate) fn wash(&self) -> &[(V3, f32, f32)] {
        &self.wash
    }

    pub fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>, aspect: f64) {
        let eye = scene.camera.eye;
        let gap = scene.time - self.last_time;
        self.last_time = scene.time;
        let gap = if (0.0..0.25).contains(&gap) { gap } else { 0.0 };
        let sight = Sight::new(eye, scene.camera.att, scene.camera.fov_y, aspect);
        let rich = gpu.quality.detail > 0;

        // Count the bodies of each model, then lay them out side by side.
        self.chosen.clear();
        let mut counts = [0u32; KINDS * 2];
        for b in &self.bodies {
            let kind = &self.kinds[b.shape as usize];
            let away = (b.at - eye).length();
            let which = b.shape as usize * 2 + (away as f32 > kind.reach * b.scale * if rich { 60.0 } else { 35.0 }) as usize;
            let seen = sight.shows(b.at, (kind.reach * b.scale) as f64);
            self.chosen.push(if seen { which as u16 } else { u16::MAX });
            counts[which] += seen as u32;
        }
        let mut first = 0;
        for (batch, count) in self.batches.iter_mut().zip(counts) {
            *batch = (first, first);
            first += count;
        }
        self.rows.clear();
        self.rows.resize(first as usize, bytemuck::Zeroable::zeroed());
        self.shade_rows.clear();
        self.glow_rows.clear();
        for (b, which) in self.bodies.iter().zip(&self.chosen) {
            let kind = &self.kinds[b.shape as usize];
            let from_eye = b.at - eye;
            let turn = [b.turn.x as f32, b.turn.y as f32, b.turn.z as f32, b.turn.w as f32];
            let [x, y, z] = from_eye.to_f32();
            if *which != u16::MAX {
                let batch = &mut self.batches[*which as usize];
                let moved = (b.vel * gap).to_f32();
                self.rows[batch.1 as usize] = One {
                    at: [x, y, z, b.scale],
                    turn,
                    tint: [b.tint[0].sqrt(), b.tint[1].sqrt(), b.tint[2].sqrt(), 1.0],
                    pose: b.pose,
                    moved: [moved[0], moved[1], moved[2], (18.0 * gap) as f32],
                };
                batch.1 += 1;
            }
            // A bird is never on the ground, and an aircraft says when it is not.
            let on_ground = !b.shape.is_bird() && !(b.shape.is_aircraft() && b.pose[2] > 0.5);
            // However many pieces a mast is in, its shadow is one, from its foot.
            let mast = b.shape == Shape::MastPiece;
            let (shade, reach, on_ground) = if mast { ([[0.42, 0.5 * b.pose[0], 0.42, 0.5 * b.pose[0], 0.0, 0.5], [0.0; 6]], b.pose[0], b.pose[0] > 0.0) } else { (kind.shade, kind.reach, on_ground) };
            let shade_sight = SHADE_SIGHT * f64::from(reach * b.scale / 6.0).max(1.0);
            // A shadow can be in view when what throws it is not.
            if on_ground && self.shade_rows.len() < SHADES && from_eye.length_sq() < shade_sight * shade_sight && sight.holds(b.at, 5.0 * (reach * b.scale) as f64) {
                self.shade_rows.push(Shade { at: [x, y, z, b.scale], turn, blocks: shade.map(|[w, h, l, up, ahead, thick]| [w, h, l, up, ahead, thick, f32::from(u8::from(mast)), 0.0]) });
            }
            if b.shape.has_lamps() && b.pose[3] > 0.0 && self.glow_rows.len() < GLOWS {
                self.glow_rows.extend(lamps(b, from_eye, kind.reach));
            }
        }
        self.ball_rows.clear();
        self.ball_rows.extend(self.puffs.iter().map(|p| {
            let [x, y, z] = (p.at - eye).to_f32();
            Ball { at: [x, y, z, p.radius], color: [p.color[0], p.color[1], p.color[2], p.thick], more: [p.above, p.seed, p.age, p.lies] }
        }));
        self.wake_rows.clear();
        self.wake_rows.extend(self.churned.iter().map(|w| {
            let [x, y, z] = (w.at - eye).to_f32();
            Glow { at: [x, y, z, w.long], light: [w.heading, w.strength, 0.0, 0.0] }
        }));
        gpu.queue.write_buffer(&self.wakes, 0, bytemuck::cast_slice(&self.wake_rows));
        gpu.queue.write_buffer(&self.ones, 0, bytemuck::cast_slice(&self.rows));
        gpu.queue.write_buffer(&self.shades, 0, bytemuck::cast_slice(&self.shade_rows));
        gpu.queue.write_buffer(&self.balls, 0, bytemuck::cast_slice(&self.ball_rows));
        gpu.queue.write_buffer(&self.glows, 0, bytemuck::cast_slice(&self.glow_rows));
    }

    /// Those that stand, or those that lie flat on the ground.
    fn draw_bodies(&self, pass: &mut wgpu::RenderPass<'_>, flat: bool) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.ones.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (k, (first, end)) in self.batches.iter().enumerate().filter(|(k, _)| Shape::ALL[k / 2].is_flat() == flat) {
            let span = self.kinds[k / 2].spans[k % 2];
            if end > first {
                pass.draw_indexed(span.first..span.first + span.count, 0, *first..*end);
            }
        }
    }

    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.rows.is_empty() {
            pass.set_pipeline(&self.body);
            self.draw_bodies(pass, false);
        }
    }

    /// Shadows, dust and lamps, once the land and the sky are there.
    pub fn draw_clear(&self, pass: &mut wgpu::RenderPass<'_>) {
        // Paving is laid over the ground after everything solid, so paint and rubber on it come later still.
        if !self.rows.is_empty() {
            pass.set_pipeline(&self.body);
            self.draw_bodies(pass, true);
        }
        if !self.wake_rows.is_empty() {
            pass.set_pipeline(&self.wake);
            pass.set_bind_group(1, &self.folds, &[]);
            pass.set_vertex_buffer(0, self.wakes.slice(..));
            pass.draw(0..4, 0..self.wake_rows.len() as u32);
        }
        if !self.shade_rows.is_empty() {
            pass.set_pipeline(&self.shade);
            pass.set_vertex_buffer(0, self.shades.slice(..));
            pass.draw(0..4, 0..self.shade_rows.len() as u32);
        }
        if !self.ball_rows.is_empty() {
            pass.set_bind_group(1, &self.folds, &[]);
            pass.set_vertex_buffer(0, self.balls.slice(..));
            for pipeline in [&self.blot, &self.puff] {
                pass.set_pipeline(pipeline);
                pass.draw(0..4, 0..self.ball_rows.len() as u32);
            }
        }
        if !self.glow_rows.is_empty() {
            pass.set_pipeline(&self.glow);
            pass.set_vertex_buffer(0, self.glows.slice(..));
            pass.draw(0..3, 0..self.glow_rows.len() as u32);
        }
    }

    pub(crate) fn draw_motion(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((pipeline, group)) = self.motion.as_ref().filter(|_| !self.rows.is_empty()) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, group, &[]);
            self.draw_bodies(pass, false);
        }
    }
}

/// The glare of headlamps, seen from in front, and of tail lamps from behind.
fn lamps(b: &Body, from_eye: V3, reach: f32) -> Option<Glow> {
    let ahead = b.turn.forward();
    let facing = -ahead.dot(from_eye) / from_eye.length().max(1.0);
    if b.shape.is_aircraft() {
        // Landing lights, in the wings and as bright as anything there is. From behind there is nothing to see.
        let share = ((facing - 0.35) / 0.65).max(0.0) as f32;
        let [x, y, z] = (from_eye + ahead * (0.15 * reach) as f64 + b.turn.up() * (0.09 * reach) as f64).to_f32();
        return (share > 0.0).then_some(Glow { at: [x, y, z, 0.20 + 0.025 * reach], light: [1.0, 0.95, 0.86, b.pose[3] * (20.0 + 6.0 * reach) * share * share] });
    }
    if facing.abs() < 0.25 {
        return None;
    }
    let share = ((facing.abs() - 0.25) / 0.75) as f32;
    let (along, light) = if facing > 0.0 { (reach * 0.92, [1.0, 0.93, 0.78, 34.0 * share * share * share]) } else { (-reach * 0.35, [1.0, 0.05, 0.03, 3.5 * share]) };
    let [x, y, z] = (from_eye + ahead * along as f64 + b.turn.up() * 0.8).to_f32();
    Some(Glow { at: [x, y, z, 0.42], light })
}

const CORNER: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Float32x3, 4 => Uint8x4];
const ONE: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];

const BOTH: [&str; 2] = ["vs", "fs"];

/// What is there times what is drawn.
const DARKEN: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};

/// Makes the pipelines.
struct Pipes<'a> {
    gpu: &'a Gpu,
    frame: &'a wgpu::BindGroupLayout,
}

struct Plan<'a> {
    label: &'a str,
    module: wgpu::ShaderModule,
    entries: [&'a str; 2],
    group: Option<&'a wgpu::BindGroupLayout>,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: Option<wgpu::BlendState>,
    strip: bool,
    motion: bool,
}

impl Pipes<'_> {
    fn make(&self, plan: &Plan<'_>) -> wgpu::RenderPipeline {
        let groups: Vec<_> = core::iter::once(Some(self.frame)).chain(plan.group.map(Some)).collect();
        let layout = self.gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(plan.label), bind_group_layouts: &groups, immediate_size: 0 });
        self.gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(plan.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &plan.module, entry_point: Some(plan.entries[0]), compilation_options: Default::default(), buffers: plan.buffers },
            primitive: wgpu::PrimitiveState { topology: if plan.strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(plan.blend.is_none() && !plan.motion),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: if plan.motion { 1 } else { self.gpu.quality.samples }, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &plan.module,
                entry_point: Some(plan.entries[1]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: if plan.motion { MOTION_FORMAT } else { HDR_FORMAT }, blend: plan.blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    fn body(&self) -> wgpu::RenderPipeline {
        let module = self.gpu.shader("life", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/pose.wgsl"), include_str!("../shaders/life/body.wgsl")]);
        self.make(&Plan { label: "life", module, entries: BOTH, group: None, buffers: &bodies(), blend: None, strip: false, motion: false })
    }

    fn motion(&self, before: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        let module = self.gpu.shader("motion of life", &[FRAME_WGSL, include_str!("../shaders/life/pose.wgsl"), include_str!("../shaders/life/moved.wgsl")]);
        self.make(&Plan { label: "motion of life", module, entries: BOTH, group: Some(before), buffers: &bodies(), blend: None, strip: false, motion: true })
    }

    fn shade(&self) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
        let module = self.gpu.shader("life shadows", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/shade.wgsl")]);
        self.make(&Plan { label: "life shadows", module, entries: BOTH, group: None, buffers: &[each::<Shade>(&ROW)], blend: Some(DARKEN), strip: true, motion: false })
    }

    /// Dust itself, or the shade it throws.
    fn puff(&self, folds: &wgpu::BindGroupLayout, blot: bool) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let module = self.gpu.shader("dust", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/puff.wgsl")]);
        let (entries, blend) = if blot { (["vs_blot", "fs_blot"], DARKEN) } else { (["vs", "fs"], wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING) };
        self.make(&Plan { label: "dust", module, entries, group: Some(folds), buffers: &[each::<Ball>(&ROW)], blend: Some(blend), strip: true, motion: false })
    }

    fn wake(&self, folds: &wgpu::BindGroupLayout) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let module = self.gpu.shader("wakes", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/wake.wgsl")]);
        self.make(&Plan { label: "wakes", module, entries: BOTH, group: Some(folds), buffers: &[each::<Glow>(&ROW)], blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), strip: true, motion: false })
    }

    fn glow(&self) -> wgpu::RenderPipeline {
        const ROW: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let module = self.gpu.shader("headlamps", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/land/lamps.wgsl")]);
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        self.make(&Plan { label: "headlamps", module, entries: BOTH, group: None, buffers: &[each::<Glow>(&ROW)], blend: Some(wgpu::BlendState { color: add, alpha: add }), strip: false, motion: false })
    }
}

fn each<T>(attributes: &[wgpu::VertexAttribute]) -> Option<wgpu::VertexBufferLayout<'_>> {
    Some(wgpu::VertexBufferLayout { array_stride: size_of::<T>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes })
}

fn bodies() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    [Some(wgpu::VertexBufferLayout { array_stride: size_of::<Corner>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CORNER }), each::<One>(&ONE)]
}
