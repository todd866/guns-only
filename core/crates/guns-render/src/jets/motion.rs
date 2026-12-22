//! How each jet has moved since the last picture, for [`crate::upscale`].

use guns_core::{JetId, Quat, V3};

use crate::affine::Affine;
use crate::bindings::{ROWS, group, layout};
use crate::camera::Mat4;
use crate::gpu::Gpu;
use crate::jets::hangar::PLACE;
use crate::jets::{Draw, Jets, MOST_JETS};
use crate::table::Table;
use crate::upscale::jet_motion_pipeline;

/// Keep in step with `Moved` in shaders/jet_motion.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Moved {
    drawn: Mat4,
    now: Mat4,
    then: Mat4,
    first_part: u32,
    swell: f32,
    pad: [u32; 2],
}

/// A jet or the cockpit in this picture.
pub struct Mover {
    pub draw: Draw,
    /// The jet it belongs to, and how it sits in that jet's axes.
    pub jet: JetId,
    pub in_jet: Affine,
    pub drawn: Mat4,
    pub first_part: u32,
    pub swell: f32,
    pub is_cockpit: bool,
}

/// The camera of the last picture and every jet in it.
struct Last {
    clip: Mat4,
    eye: V3,
    places: Vec<(JetId, Quat, V3)>,
}

pub struct Motion {
    pipeline: wgpu::RenderPipeline,
    rows: Table<Moved>,
    group: wgpu::BindGroup,
    pub movers: Vec<Mover>,
    last: Option<Last>,
}

impl Motion {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, parts: &wgpu::Buffer) -> Motion {
        let vertex = wgpu::ShaderStages::VERTEX;
        let kinds = layout(gpu, "motion of jets", &[(vertex, ROWS), (vertex, ROWS)]);
        let rows = Table::new(gpu, "motion of jets", 2 * MOST_JETS);
        let group = group(gpu, "motion of jets", &kinds, &[rows.buffer.as_entire_binding(), parts.as_entire_binding()]);
        Motion { pipeline: jet_motion_pipeline(gpu, &[Some(frame), Some(&kinds)], PLACE), rows, group, movers: Vec::new(), last: None }
    }

    /// `clip` is this picture's projection without its shift, and `places` where every jet is.
    pub fn send(&mut self, gpu: &Gpu, clip: Mat4, eye: V3, places: Vec<(JetId, Quat, V3)>) {
        self.rows.clear();
        self.movers.retain(|m| {
            let sits = |places: &[(JetId, Quat, V3)], eye: V3| {
                let (_, att, pos) = places.iter().find(|p| p.0 == m.jet)?;
                Some(Affine::new(*att, *pos - eye).of(&m.in_jet))
            };
            let Some(place) = sits(&places, eye).map(|p| p.projected(&clip)) else { return false };
            let then = self.last.as_ref().and_then(|l| Some(sits(&l.places, l.eye)?.projected(&l.clip)));
            self.rows.add([Moved { drawn: m.drawn, now: place, then: then.unwrap_or(place), first_part: m.first_part, swell: m.swell, pad: [0; 2] }].into_iter()).is_some()
        });
        self.rows.send(gpu);
        self.last = Some(Last { clip, eye, places });
    }
}

impl Jets {
    pub fn draw_motion(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(motion) = &self.motion else { return };
        pass.set_pipeline(&motion.pipeline);
        pass.set_bind_group(1, &motion.group, &[]);
        for (row, m) in (0..).zip(&motion.movers) {
            let shape = match self.seated() {
                Some((_, cockpit)) if m.is_cockpit => &cockpit.shape,
                _ => self.shape(&m.draw),
            };
            shape.bind(pass);
            pass.draw_indexed(shape.model.solid.clone(), 0, row..row + 1);
        }
    }
}
