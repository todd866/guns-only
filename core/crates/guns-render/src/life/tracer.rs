//! Light from the game's existing rounds. Nothing here chooses a shot or a hit.

use super::{BOTH, FRAME_WGSL, Gpu, LIGHT_WGSL, Pipes, Plan, Scene, V3, each};
use guns_core::{frame::RoundFrame, math::G0};

// The two guns together can have 400 rounds aloft. Every third one glows.
const MOST: usize = 160;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Trace {
    head: [f32; 3],
    tail: [f32; 3],
}

/// Work back one short exposure in the translating pilot's frame. Stop
/// at birth, even when the first picture catches a round leaving the jet.
fn trace(round: &RoundFrame, eye: V3, forward: V3, velocity: V3) -> Option<Trace> {
    if !round.tracer || round.vel.length_sq() < 1.0 || round.age <= 0.0 { return None; }
    let dt = f64::from(round.age).min(1.0 / 60.0);
    let head = round.pos - eye;
    let tail = head - (round.vel - velocity) * dt - V3::UP * (0.5 * G0 * dt * dt);
    // Both ends must project. Do not stretch a near pass across the eye.
    if head.dot(forward) < 1.0 || tail.dot(forward) < 1.0 || tail.length_sq() < 64.0 { return None; }
    Some(Trace { head: head.to_f32(), tail: tail.to_f32() })
}

pub(super) struct Tracers {
    rows: Vec<Trace>,
    buffer: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
}

impl Tracers {
    pub(super) fn new(pipes: &Pipes<'_>) -> Self {
        const ROW: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let gpu = pipes.gpu;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tracers"),
            size: (MOST * size_of::<Trace>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = gpu.shader("tracers", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../shaders/life/tracer.wgsl")]);
        let pipeline = pipes.make(&Plan {
            constants: &[],
            label: "tracers", module, entries: BOTH, group: None, buffers: &[each::<Trace>(&ROW)],
            blend: Some(super::ADD), strip: true, motion: false,
        });
        Self { rows: Vec::with_capacity(MOST), buffer, pipeline }
    }

    pub(super) fn prepare(&mut self, gpu: &Gpu, scene: &Scene<'_>) {
        self.rows.clear();
        if scene.frame.rounds.is_empty() { return; }
        let camera = &scene.camera;
        let forward = camera.att.forward();
        let row = |r| trace(r, camera.eye, forward, scene.frame.player.vel);
        self.rows.extend(scene.frame.rounds.iter().filter_map(row).take(MOST));
        if !self.rows.is_empty() { gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.rows)); }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.rows.is_empty() { return; }
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.rows.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    #[test]
    fn the_streak_moves_with_the_eye_and_stops_at_birth() {
        let eye = v3(1000.0,2500.0,-1800.0);
        let jet = v3(125.0,0.0,200.0);
        let round = RoundFrame {
            tracer: true, pos: eye + V3::FORWARD*200.0, vel: jet + V3::FORWARD*1000.0, age: 0.005, ..Default::default()
        };
        let draw = |r| trace(&r,eye,V3::FORWARD,jet);
        let young = draw(round).unwrap();
        assert_eq!(young.head,[0.0,0.0,200.0]);
        assert_eq!(young.tail[0],0.0);
        assert!((young.tail[2]-195.0).abs() < 1e-4);
        assert!((young.tail[1]+0.5*G0 as f32*0.005*0.005).abs() < 1e-6);
        let old = draw(RoundFrame { age: 0.8, ..round }).unwrap();
        assert!((old.tail[2]-(200.0-1000.0/60.0)).abs() < 1e-4);
        assert!(draw(RoundFrame { tracer: false, ..round }).is_none());
        assert!(draw(RoundFrame { pos: eye - V3::FORWARD*10.0, ..round }).is_none());
        assert!(draw(RoundFrame { pos: eye + V3::FORWARD*10.0, age: 0.1, ..round }).is_none());
    }
}
