//! A hangar drawn simply, for several eyes at once. Nothing outside the hangar is drawn: no land, no sky, no cloud and no
//! outdoor lighting. The floor reflects the lamps analytically.
//!
//! What does not depend on who is looking is made once, by [`Hall::furnish`]: the hangar's own faces and the boxes the game
//! puts into it, each with what light falls on it already in its colour. A picture is two passes. In the first every eye is
//! drawn in turn into its own corner of one target, through the same buffers: what stands, then what moves, then what is flat.
//! The second puts that on the display at its full size. [`Hall::draw`] counts what it asked for in [`Cost`]; how long the
//! card takes for it is not known here, and is read on the machine itself.

use crate::gpu::{DEPTH_CLEAR, DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::panes::Rect;
use crate::wiring::{self, Slot};
use crate::{Camera, Gpu, Target};
use guns_core::{Quat, V3, v3};
use guns_models::living::hangar;
use guns_models::living::shape::{Corner, Ink, Solid, Stuff};

/// How the display is cut for so many eyes: one whole, two side by side, and quarters for three and four, in the order of the
/// places on the couch. A line of the display is left dark between them.
pub fn cut((w, h): (u32, u32), many: usize) -> Vec<Rect> {
    let line = (h / 270).max(2) & !1;
    let (half_w, half_h) = ((w - line) / 2, (h - line) / 2);
    let (right, below) = (w - half_w, h - half_h);
    match many {
        0 | 1 => vec![[0, 0, w, h]],
        2 => vec![[0, 0, half_w, h], [right, 0, half_w, h]],
        _ => [[0, 0, half_w, half_h], [right, 0, half_w, half_h], [0, below, half_w, half_h], [right, below, half_w, half_h]].into_iter().take(many).collect(),
    }
}

/// A corner of the display in the smaller picture that is drawn for it. Both edges are rounded, not the width, so that it ends where the
/// picture does.
fn within([x, y, w, h]: Rect, display: (u32, u32), scene: (u32, u32)) -> Rect {
    let to = |n: u32, of: u32, by: u32| (f64::from(n) * f64::from(by) / f64::from(of.max(1))).round() as u32;
    let (left, top) = (to(x, display.0, scene.0), to(y, display.1, scene.1));
    [left, top, to(x + w, display.0, scene.0) - left, to(y + h, display.1, scene.1) - top]
}

/// The fittings carried by an upright block of cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fitting { Timber, Drawers, Sacks, Steel, Olive, Drums }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub mid: V3,
    pub half: V3,
    pub fitting: Fitting,
}

impl Part {
    fn solid(&self, s: &mut Solid) {
        let h = self.half;
        // The extra material numbers are local to hall.wgsl.
        let (kind, tint) = match self.fitting {
            Fitting::Timber => (20, [0.37, 0.21, 0.095]),
            Fitting::Drawers => (21, [0.10, 0.14, 0.16]),
            Fitting::Sacks => (22, [0.34, 0.29, 0.18]),
            Fitting::Steel => (23, [0.16, 0.19, 0.21]),
            Fitting::Olive => (23, [0.13, 0.16, 0.075]),
            Fitting::Drums => return drums(s, self.mid, h),
        };
        let start = s.corners.len();
        box_faces(s, self.mid, Quat::IDENTITY, h, &matt(tint));
        for corner in &mut s.corners[start..] {
            let mid = self.mid.to_f32();
            corner.pivot = core::array::from_fn(|k| (corner.at[k] - mid[k]) / h.to_f32()[k]);
            corner.normal[3] = kind;
        }
    }
}

/// Four drums held in a square transport frame. The rails keep the corners of the cover visible.
fn drums(s: &mut Solid, mid: V3, h: V3) {
    use guns_core::math::{TAU, sin_cos};
    let frame = matt([0.11, 0.13, 0.14]);
    for sign in [-1., 1.] {
        box_faces(s, mid + V3::UP * (sign * (h.y - 0.035)), Quat::IDENTITY, v3(h.x, 0.035, h.z), &frame);
        for side in [-1., 1.] {
            let at = mid + v3(sign * h.x, 0., side * h.z);
            box_faces(s, at - v3(sign, 0., side) * 0.03, Quat::IDENTITY, v3(0.03, h.y, 0.03), &frame);
            let centre = (at + mid) * 0.5;
            let paint = matt(if side + sign > 1. { [0.61, 0.33, 0.025] } else { [0.19, 0.23, 0.22] });
            for k in 0..12 {
                let point = |i: i32, y, r| {
                    let (a, b) = sin_cos(f64::from(i) * TAU / 12.);
                    (centre + v3(a*r, y, b*r)).to_f32()
                };
                for (y, t, r, ink) in [(0., h.y - 0.07, 0.33, &paint), (-0.31, 0.025, 0.34, &frame),
                                       (0.31, 0.025, 0.34, &frame)] {
                    s.face(&[point(k,y-t,r), point(k,y+t,r), point(k+1,y+t,r), point(k+1,y-t,r)], centre.to_f32(), ink);
                }
            }
        }
    }
}

/// Six faces of a box, at any angle.
fn box_faces(s: &mut Solid, mid: V3, att: Quat, half: V3, ink: &Ink) {
    let corner = |i: usize| {
        let sign = |k: usize| if i >> k & 1 == 0 { -1.0 } else { 1.0 };
        mid + att.rotate(v3(half.x * sign(0), half.y * sign(1), half.z * sign(2)))
    };
    for f in [[1, 3, 7, 5], [0, 2, 6, 4], [2, 3, 7, 6], [4, 5, 7, 6], [0, 1, 3, 2], [0, 1, 5, 4]] {
        s.face(&f.map(|i| corner(i).to_f32()), mid.to_f32(), ink);
    }
}

/// Its colour, as the hangar's own faces have theirs: the square root of its light, and open all through.
fn matt(tint: [f32; 3]) -> Ink {
    Ink { color: tint.map(f32::sqrt), stuff: Stuff::Inside, own: 0.0, open: 1.0 }
}

/// A box that moves, as it is in one picture. Places are in the hangar's own metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct One {
    /// Its middle; and in the last place the eye that does not see it, as its number and one more. 0: every eye sees it.
    pub at: [f32; 4],
    pub turn: [f32; 4],
    /// Half of it each way; and in the last place how many times its own colour it shows when it shines by itself.
    pub half: [f32; 4],
    /// Its colour; and how much of it there is, 1 altogether.
    pub tint: [f32; 4],
}

impl One {
    pub fn new(mid: V3, att: Quat, half: V3, tint: [f32; 3]) -> One {
        One {
            at: [mid.x as f32, mid.y as f32, mid.z as f32, 0.0],
            // The three of its axis first and then the one, as the shader has it.
            turn: [att.x as f32, att.y as f32, att.z as f32, att.w as f32],
            half: [half.x as f32, half.y as f32, half.z as f32, 0.0],
            tint: [tint[0], tint[1], tint[2], 1.0],
        }
    }
    /// The eye numbered `not`, from 0, does not see it.
    pub fn hidden_from(mut self, not: usize) -> One {
        self.at[3] = (not + 1) as f32;
        self
    }
    /// It shows `glow` times its own colour, whatever light it is in.
    pub fn shining(mut self, glow: f32) -> One {
        self.half[3] = glow;
        self
    }
    /// Only this much of it is there.
    pub fn faint(mut self, solid: f32) -> One {
        self.tint[3] = solid;
        self
    }
}

/// Something flat, as it is in one picture.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Flat {
    /// Its middle, then its size in metres.
    pub at: [f32; 4],
    /// The way it faces, then what it is: 0 a disc, 1 something that turns to face the eye, 2 a line.
    pub way: [f32; 4],
    /// A line's other end, then its half width.
    pub side: [f32; 4],
    /// Its colour, then how strong it is.
    pub tint: [f32; 4],
}

impl Flat {
    /// A disc on a surface, the way off it being `way`: a shadow or a mark.
    pub fn disc(at: V3, way: V3, size: f32, tint: [f32; 3], strong: f32) -> Flat {
        let n = way.unit_or(V3::UP).to_f32();
        Flat { at: [at.x as f32, at.y as f32, at.z as f32, size], way: [n[0], n[1], n[2], 0.0], side: [0.0; 4], tint: [tint[0], tint[1], tint[2], strong] }
    }
    /// Something that faces whoever sees it: a spark, a flash.
    pub fn facing(at: V3, size: f32, tint: [f32; 3], strong: f32) -> Flat {
        Flat { at: [at.x as f32, at.y as f32, at.z as f32, size], way: [0.0, 0.0, 0.0, 1.0], side: [0.0; 4], tint: [tint[0], tint[1], tint[2], strong] }
    }
    /// A line from one place to another, as wide as twice `half`.
    pub fn line(from: V3, to: V3, half: f32, tint: [f32; 3], strong: f32) -> Flat {
        Flat { at: [from.x as f32, from.y as f32, from.z as f32, 0.0], way: [0.0, 0.0, 0.0, 2.0], side: [to.x as f32, to.y as f32, to.z as f32, half], tint: [tint[0], tint[1], tint[2], strong] }
    }
}

/// Everything that is not there for good, as it is in one picture.
#[derive(Clone, Debug, Default)]
pub struct Things {
    /// Boxes that every eye sees.
    pub seen: Vec<One>,
    /// For each eye, the boxes that are fixed in front of it: its own gun.
    pub held: Vec<Vec<One>>,
    /// What takes light away: shadows and marks.
    pub dark: Vec<Flat>,
    /// What adds light: the lines of shots, sparks and flashes.
    pub bright: Vec<Flat>,
}

/// One eye: where it looks from, and where on the display its picture goes.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub camera: Camera,
    pub at: Rect,
}

/// What one picture asked of the graphics card: counted, not timed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
    /// Triangles, in all the corners of the display together.
    pub triangles: u32,
    /// Times something was told to draw.
    pub calls: u32,
    /// Passes: the hangar, and the one that puts it on the display. The words over it are one more, and not counted here.
    pub passes: u32,
    /// Pixels that were drawn into, at the size the hangar is drawn, all the corners together.
    pub pixels: u64,
}

/// Where one eye is and how it looks. Keep in step with `Eye` in hall.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Eye {
    view_proj: guns_models::affine::Mat4,
    /// The eye's right; and its own number and one more.
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    /// Where it is in the hangar.
    at: [f32; 4],
}

const EYES: usize = 4;
const EYE_BYTES: u64 = 256;

struct Targets {
    display: (u32, u32),
    scene: (u32, u32),
    light: Target,
    depth: Target,
    seen: Target,
}

pub struct Hall {
    targets: Option<Targets>,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    triangles: u32,
    cube: wgpu::Buffer,
    ones: wgpu::Buffer,
    flats: wgpu::Buffer,
    looks: wgpu::Buffer,
    look_groups: Vec<wgpu::BindGroup>,
    seen_layout: wgpu::BindGroupLayout,
    /// The display's size, for the pass that puts the hangar on it.
    screen: wgpu::Buffer,
    seen_group: Option<wgpu::BindGroup>,
    smooth: wgpu::Sampler,
    room: wgpu::RenderPipeline,
    boxes: wgpu::RenderPipeline,
    dark: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    /// What the last picture asked for.
    cost: Cost,
}

impl Hall {
    /// `shown` is what the display stores.
    pub fn new(gpu: &Gpu, shown: wgpu::TextureFormat) -> Hall {
        let device = &gpu.device;
        let empty = |label: &str, usage| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: 4, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let module = gpu.shader("hall", &[include_str!("shaders/hall.wgsl")]);
        let look_layout = wiring::layout(device, "hall eyes", wgpu::ShaderStages::VERTEX_FRAGMENT, &[Slot::Uniform]);
        let looks = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hall eyes"),
            size: EYE_BYTES * EYES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let look_groups = (0..EYES)
            .map(|i| {
                let at = wgpu::BufferBinding { buffer: &looks, offset: EYE_BYTES * i as u64, size: std::num::NonZeroU64::new(size_of::<Eye>() as u64) };
                device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("hall eye"), layout: &look_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(at) }] })
            })
            .collect();
        let seen_layout = wiring::layout(device, "hall seen", wgpu::ShaderStages::FRAGMENT, &[Slot::Flat, Slot::Sampler, Slot::Uniform]);
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hall screen"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("hall smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (samples, light) = (gpu.quality.samples, Some(HDR_FORMAT));
        let depth = |writes: bool| (Some((DEPTH_FORMAT, DEPTH_COMPARE)), writes);
        let room = pipeline(
            device,
            &look_layout,
            &module,
            "vs_room",
            "fs_room",
            &[Some(wgpu::VertexBufferLayout { array_stride: size_of::<Corner>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CORNER })],
            depth(true),
            light,
            samples,
            None,
        );
        let boxes = pipeline(device, &look_layout, &module, "vs_box", "fs_lit", &[each::<One>(), cube_layout()], depth(true), light, samples, None);
        let dark = pipeline(device, &look_layout, &module, "vs_flat", "fs_dark", &[each::<Flat>()], depth(false), light, samples, Some(DARKEN));
        let bright = pipeline(device, &look_layout, &module, "vs_flat", "fs_bright", &[each::<Flat>()], depth(false), light, samples, Some(ADD));
        let show = wiring::full_screen(
            device,
            "hall to the display",
            &gpu.shader("hall to the display", &[include_str!("shaders/hall_show.wgsl")]),
            "fs_show",
            &[&seen_layout],
            &[shown],
            None,
        );
        Hall {
            targets: None,
            corners: empty("hall corners", wgpu::BufferUsages::VERTEX),
            indices: empty("hall indices", wgpu::BufferUsages::INDEX),
            triangles: 0,
            cube: cube(gpu),
            ones: empty("hall boxes", wgpu::BufferUsages::VERTEX),
            flats: empty("hall flats", wgpu::BufferUsages::VERTEX),
            looks,
            look_groups,
            seen_layout,
            screen,
            seen_group: None,
            smooth,
            room,
            boxes,
            dark,
            bright,
            show,
            cost: Cost::default(),
        }
    }

    /// What the last picture asked for.
    pub fn cost(&self) -> Cost {
        self.cost
    }

    /// The size the hangar is drawn at, before it is put on the display.
    pub fn scene(&self) -> (u32, u32) {
        self.targets.as_ref().map_or((0, 0), |t| t.scene)
    }

    /// Triangles of what stands there, in one corner of the display.
    pub fn stands(&self) -> u32 {
        self.triangles
    }

    /// Put these into the hangar, beside its walls, floor and doors. It is done once, when a game begins in it.
    pub fn furnish(&mut self, gpu: &Gpu, parts: &[Part]) {
        let mut s = hangar::hangar();
        add(&mut s, hangar::floor());
        daylight(&mut s);
        let parked = eagle();
        let base = s.corners.len() as u32;
        s.corners.extend_from_slice(&parked.corners);
        s.indices.extend(parked.indices.iter().map(|i| i + base));
        for part in parts {
            part.solid(&mut s);
        }
        self.triangles = (s.indices.len() / 3) as u32;
        self.corners = buffer(gpu, "hall corners", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&s.corners));
        self.indices = buffer(gpu, "hall indices", wgpu::BufferUsages::INDEX, bytemuck::cast_slice(&s.indices));
    }

    /// The hangar as every eye sees it, each in its own corner of `output`, which is the size of the display.
    pub fn draw(&mut self, gpu: &Gpu, views: &[View], things: &Things, display: (u32, u32), output: &wgpu::TextureView) {
        self.fit(gpu, display);
        let Some(t) = &self.targets else { return };

        // Every eye, in its turn.
        let mut eyes: [Eye; EYES] = std::array::from_fn(|_| bytemuck::Zeroable::zeroed());
        for (k, (eye, view)) in eyes.iter_mut().zip(views.iter().take(EYES)).enumerate() {
            let c = &view.camera;
            let [_, _, w, h] = view.at;
            let v4 = |v: V3, last: f32| [v.x as f32, v.y as f32, v.z as f32, last];
            *eye = Eye { view_proj: c.view_proj(f64::from(w) / f64::from(h.max(1))), right: v4(c.att.right(), (k + 1) as f32), up: v4(c.att.up(), 0.0), forward: v4(c.att.forward(), 0.0), at: v4(c.eye, 0.0) };
        }
        for (k, eye) in eyes.iter().enumerate() {
            // Each in its own 256 bytes, where its bind group looks.
            gpu.queue.write_buffer(&self.looks, EYE_BYTES * k as u64, bytemuck::bytes_of(eye));
        }

        // What moves: what every eye sees, then each one's own in its turn.
        let mut ones = things.seen.clone();
        let mut own = [(0u32, 0u32); EYES];
        for (slot, held) in own.iter_mut().zip(things.held.iter().take(EYES)) {
            *slot = (ones.len() as u32, 0);
            ones.extend(held.iter().copied());
            slot.1 = ones.len() as u32;
        }
        let mut flats = things.dark.clone();
        flats.extend(things.bright.iter().copied());
        self.ones = filled(gpu, &self.ones, "hall boxes", bytemuck::cast_slice(&ones));
        self.flats = filled(gpu, &self.flats, "hall flats", bytemuck::cast_slice(&flats));

        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hall") });
        let mut cost = Cost::default();
        let smooth = gpu.quality.samples > 1;
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hall"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.light.view,
                    // With several samples a pixel the light is resolved into `seen`; with one it is drawn there to begin with.
                    resolve_target: smooth.then_some(&t.seen.view),
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: if smooth { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store } },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth.view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(DEPTH_CLEAR), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            let seen = 0..things.seen.len() as u32;
            let dark = 0..things.dark.len() as u32;
            let bright = things.dark.len() as u32..flats.len() as u32;
            for (k, view) in views.iter().enumerate().take(EYES) {
                let [x, y, w, h] = within(view.at, display, t.scene);
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, w, h);
                pass.set_bind_group(0, &self.look_groups[k], &[]);
                pass.set_pipeline(&self.room);
                pass.set_vertex_buffer(0, self.corners.slice(..));
                pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.triangles * 3, 0, 0..1);
                pass.set_pipeline(&self.boxes);
                pass.set_vertex_buffer(0, self.ones.slice(..));
                pass.set_vertex_buffer(1, self.cube.slice(..));
                pass.draw(0..36, seen.clone());
                pass.draw(0..36, own[k].0..own[k].1);
                pass.set_pipeline(&self.dark);
                pass.set_vertex_buffer(0, self.flats.slice(..));
                pass.draw(0..6, dark.clone());
                pass.set_pipeline(&self.bright);
                pass.draw(0..6, bright.clone());
                // Five calls: what stands, what everybody sees, its own, what is dark and what is bright.
                cost.triangles += self.triangles + 12 * (seen.len() as u32 + own[k].1 - own[k].0) + 2 * flats.len() as u32;
                cost.calls += 5;
                cost.pixels += u64::from(w) * u64::from(h);
            }
        }
        let group = self.seen_group.as_ref().expect("made with the targets");
        let (w, h) = (display.0.max(1) as f32, display.1.max(1) as f32);
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::bytes_of(&[w, h, 1.0 / w, 1.0 / h]));
        wiring::cover(&mut encoder, "hall to the display", &self.show, &[group], &[output]);
        cost.triangles += 1;
        cost.calls += 1;
        cost.passes += 2;
        gpu.queue.submit([encoder.finish()]);
        self.cost = cost;
    }

    /// Have somewhere to draw a display of this size at the share the machine can afford.
    fn fit(&mut self, gpu: &Gpu, display: (u32, u32)) {
        let share = f64::from(gpu.quality.scale);
        let shrink = |n: u32| (f64::from(n.max(1)) * share).round().max(1.0) as u32;
        let scene = (shrink(display.0), shrink(display.1));
        if self.targets.as_ref().is_some_and(|t| t.display == display && t.scene == scene) {
            return;
        }
        let (light, depth, seen) = (gpu.target("hall light", scene, HDR_FORMAT, gpu.quality.samples), gpu.target("hall depth", scene, DEPTH_FORMAT, gpu.quality.samples), gpu.target("hall seen", scene, HDR_FORMAT, 1));
        let shown = if gpu.quality.samples > 1 { &seen.view } else { &light.view };
        self.seen_group = Some(wiring::group(
            &gpu.device,
            "hall seen",
            &self.seen_layout,
            &[wiring::seen(shown), wgpu::BindingResource::Sampler(&self.smooth), self.screen.as_entire_binding()],
        ));
        self.targets = Some(Targets { display, scene, light, depth, seen });
    }
}

/// One face after another: the second's corners are added to the first's.
fn add(into: &mut Solid, from: Solid) {
    let base = into.corners.len() as u32;
    into.corners.extend(from.corners);
    into.indices.extend(from.indices.iter().map(|i| i + base));
}

/// One parked pose shared by the room mesh and the shot boxes. The main
/// struts compress under load, leaving the tyres round and on the slab.
pub fn eagle() -> &'static Solid {
    use crate::jets::pose::{Rig, Show};
    use guns_core::frame::Surfaces;
    static PARKED: std::sync::OnceLock<Solid> = std::sync::OnceLock::new();
    PARKED.get_or_init(|| {
        let model = guns_models::Model::read(include_bytes!("../../../assets/models/f15_lod2.glb")).expect("parked jet");
        let down = Surfaces { gear: 1.0, ..Default::default() };
        let pose = Rig::new(&model).pose(&model, &down, &Show::ALL, Quat::IDENTITY);
        let mut s = Solid::default();
        for (place, look) in model.places.iter().zip(&model.looks) {
            let part = place.owner[0] as usize;
            let name = &model.parts[part].name;
            let [x,y,z] = place.pos.map(f64::from);
            let mut p = pose[part].point(v3(x,y,z));
            let [x,y,z,_] = look.normal.map(f64::from);
            let n = pose[part].direction(v3(x,y,z)).unit_or(V3::UP);
            let gear = name.starts_with("gear_");
            let tint = match place.owner[1] {
                1 => [0.032, 0.075, 0.105],
                2 | 9 => [0.022, 0.024, 0.027],
                3 => [0.13, 0.12, 0.11],
                _ if gear && p.y < -1.32 => [0.035, 0.038, 0.041],
                _ if gear => [0.51, 0.53, 0.55],
                _ if name.starts_with("rudder") || p.z > 8.2 => [0.16, 0.19, 0.21],
                _ if name.starts_with("boom") && p.y > 3.2 => [0.52, 0.31, 0.03],
                _ => [0.24, 0.29, 0.34],
            };
            p.y += 1.98 + f64::from(hangar::SLAB) - 0.25 * ((p.y + 1.26) / 0.55).clamp(0.,1.);
            p.z -= 1.;
            let [a,b,c] = n.to_f32().map(|d| (127.*d) as i8);
            let [r,g,b1] = tint.map(|v: f32| (v.sqrt()*255.) as u8);
            s.corners.push(Corner { at: p.to_f32(), normal: [a,b,c,6], color: [r,g,b1,255], pivot: [0.;3], joint: [0;4] });
        }
        s.indices = model.indices;
        s
    })
}

/// Daylight where the doors stand open. Nobody goes out that way: the game's own boxes close them. `THICK` is made public
/// here because the daylight is laid just past it.
fn daylight(s: &mut Solid) {
    let day = Ink { color: [0.60, 0.62, 0.66], stuff: Stuff::Tube, own: 0.0, open: 1.0 };
    // A little past each opening on every side, so that from an angle nothing dark shows between it and the wall.
    let (gap, top, front) = (f64::from(hangar::GAP[0]) + 0.3, f64::from(hangar::GAP[1]) + 0.3, f64::from(hangar::FRONT + hangar::THICK) + 0.01);
    s.face(&[v3(-gap, -0.3, front), v3(gap, -0.3, front), v3(gap, top, front), v3(-gap, top, front)].map(|p| p.to_f32()), v3(0.0, 3.0, front - 1.0).to_f32(), &day);
    let [a, b, tall] = hangar::DOOR.map(f64::from);
    let (x, over) = (f64::from(hangar::HALF + hangar::THICK) + 0.01, 0.3);
    s.face(&[v3(x, -over, a - over), v3(x, -over, b + over), v3(x, tall + over, b + over), v3(x, tall + over, a - over)].map(|p| p.to_f32()), v3(x - 1.0, 1.5, 0.5 * (a + b)).to_f32(), &day);
}

/// A cube from -1 to 1 each way, for every box that moves: 36 corners, each with the way its face looks.
fn cube(gpu: &Gpu) -> wgpu::Buffer {
    let face = |n: V3, a: V3, b: V3| [n - a - b, n + a - b, n + a + b, n - a - b, n + a + b, n - a + b];
    let faces = [
        (V3::RIGHT, face(V3::RIGHT, V3::UP, V3::FORWARD)),
        (-V3::RIGHT, face(-V3::RIGHT, V3::FORWARD, V3::UP)),
        (V3::UP, face(V3::UP, V3::FORWARD, V3::RIGHT)),
        (-V3::UP, face(-V3::UP, V3::RIGHT, V3::FORWARD)),
        (V3::FORWARD, face(V3::FORWARD, V3::RIGHT, V3::UP)),
        (-V3::FORWARD, face(-V3::FORWARD, V3::UP, V3::RIGHT)),
    ];
    let corners: Vec<[f32; 6]> = faces
        .iter()
        .flat_map(|(n, f)| f.iter().map(move |c| [c.x as f32, c.y as f32, c.z as f32, n.x as f32, n.y as f32, n.z as f32]))
        .collect();
    buffer(gpu, "hall cube", wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&corners))
}

/// What is there is multiplied by what was there: a shadow or a mark.
const DARKEN: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};

/// What is there is added to: a spark, a flash, a line of light.
const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
    alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
};

const CORNER: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Float32x3];
const EACH: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
const CUBE: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3];

fn each<T>() -> Option<wgpu::VertexBufferLayout<'static>> {
    Some(wgpu::VertexBufferLayout { array_stride: size_of::<T>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &EACH })
}

fn cube_layout() -> Option<wgpu::VertexBufferLayout<'static>> {
    Some(wgpu::VertexBufferLayout { array_stride: 24, step_mode: wgpu::VertexStepMode::Vertex, attributes: &CUBE })
}

/// One way of drawing into the hall.
#[allow(clippy::too_many_arguments)]
fn pipeline(
    device: &wgpu::Device,
    looks: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    vertex: &str,
    fragment: &str,
    buffers: &[Option<wgpu::VertexBufferLayout>],
    depth: (Option<(wgpu::TextureFormat, wgpu::CompareFunction)>, bool),
    over: Option<wgpu::TextureFormat>,
    samples: u32,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("hall"), bind_group_layouts: &[Some(looks)], immediate_size: 0 });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hall"),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module, entry_point: Some(vertex), compilation_options: Default::default(), buffers },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: depth.0.map(|(format, compare)| wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(depth.1),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: over.expect("the hall is drawn in light"), blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Room for a frame's boxes or flats, made afresh when what there is does not fit.
fn filled(gpu: &Gpu, old: &wgpu::Buffer, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    if bytes.len() as u64 <= old.size() {
        gpu.queue.write_buffer(old, 0, bytes);
        return old.clone();
    }
    buffer(gpu, label, wgpu::BufferUsages::VERTEX, bytes)
}

fn buffer(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        // Twice what is wanted now, and a whole number of boxes, so that it is not made again for one more.
        size: ((bytes.len() as u64) * 2).max(4),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_reaches_each_face_without_overhang() {
        use Fitting::*;
        for fitting in [Timber, Drawers, Sacks, Steel, Olive, Drums] {
            let part = Part { mid: v3(3.4, 0.675, -10.), half: v3(0.7, 0.675, 0.7), fitting };
            let mut s = Solid::default();
            part.solid(&mut s);
            for k in 0..3 {
                for sign in [-1.,1.] {
                    let extent = s.corners.iter().map(|c| sign * (c.at[k] - part.mid.to_f32()[k]))
                        .fold(f32::NEG_INFINITY, f32::max);
                    assert!((extent - part.half.to_f32()[k]).abs() < 0.05, "{fitting:?}");
                }
            }
        }
    }

    #[test]
    fn corners_fit_and_never_touch() {
        for size in [(1920, 1080), (3840, 2160), (2560, 1664), (1281, 721)] {
            for many in 1..=4 {
                let all = cut(size, many);
                assert_eq!(all.len(), many);
                for (i, [x, y, w, h]) in all.iter().enumerate() {
                    assert!(x + w <= size.0 && y + h <= size.1 && *w > 0 && *h > 0);
                    for [a, b, c, d] in &all[i + 1..] {
                        assert!(x + w < *a || a + c < *x || y + h < *b || b + d < *y, "{all:?}");
                    }
                }
            }
        }
        // Two are side by side, each as tall as the display.
        let two = cut((1920, 1080), 2);
        assert_eq!((two[0][1], two[0][3], two[1][0] + two[1][2]), (0, 1080, 1920));
    }

    #[test]
    fn a_smaller_picture_holds_every_corner() {
        for size in [(1280, 720), (1920, 1080), (3840, 2160), (2560, 1664), (1281, 721), (2556, 1179)] {
            for share in [0.5, 0.6, 0.67, 0.75, 0.82, 1.0] {
                let small = |n: u32| (f64::from(n) * share).round() as u32;
                let scene = (small(size.0), small(size.1));
                assert_eq!(within([0, 0, size.0, size.1], size, scene), [0, 0, scene.0, scene.1]);
                for [x, y, w, h] in (1..=4).flat_map(|many| cut(size, many)).map(|at| within(at, size, scene)) {
                    assert!(w > 0 && h > 0 && x + w <= scene.0 && y + h <= scene.1, "{size:?} {share}: {:?}", [x, y, w, h]);
                }
            }
        }
    }

    #[test]
    fn every_way_of_seeing_is_in_its_own_bytes() {
        assert_eq!(size_of::<One>(), 64);
        assert_eq!(size_of::<Flat>(), 64);
        assert_eq!(size_of::<Eye>(), 128);
    }

    #[test]
    fn the_same_bytes_go_in_whatever_makes_them() {
        let mid = v3(1.0, 2.0, 3.0);
        let a = One::new(mid, Quat::IDENTITY, v3(0.5, 0.25, 1.0), [0.8, 0.1, 0.1]);
        assert_eq!(a.at, [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(a.hidden_from(2).at, [1.0, 2.0, 3.0, 3.0]);
        assert_eq!(a.half, [0.5, 0.25, 1.0, 0.0]);
        assert_eq!(a.shining(4.0).half, [0.5, 0.25, 1.0, 4.0]);
        assert_eq!(Flat::disc(mid, V3::UP, 0.3, [0.0; 3], 0.5), Flat { at: [1.0, 2.0, 3.0, 0.3], way: [0.0, 1.0, 0.0, 0.0], side: [0.0; 4], tint: [0.0, 0.0, 0.0, 0.5] });
    }
}
