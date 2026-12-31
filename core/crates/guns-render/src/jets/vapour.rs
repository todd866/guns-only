//! Cloud that a hard pull tears out of damp air: over the wings, and in ropes from the shoulders and the
//! wingtips.
//!
//! It is drawn as a stack of slices that face the eye, farthest first, each tested against the depth of
//! the jet, so that wings and fins stand in it and hide what is behind them.

use crate::affine::Affine;
use guns_core::{JetFrame, V3, v3};

/// Keep in step with `Vapour` in shaders/vapour.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct VapourUniforms {
    /// The box in the world, relative to the eye: its middle, then half of each side. In w: cloud over the
    /// wings, ropes, speed of the air over the wing, and seconds.
    middle: [f32; 4],
    x: [f32; 4],
    y: [f32; 4],
    z: [f32; 4],
    /// From places relative to the eye back to body axes, in rows.
    body: [[f32; 4]; 3],
    /// The way the air goes past, in body axes, and one spare.
    stream: [f32; 4],
}

/// The box that holds all of it, in body axes. Keep in step with shaders/vapour.wgsl.
const MIDDLE: V3 = v3(0.0, 1.0, -6.0);
const HALF: V3 = v3(7.4, 2.4, 10.0);

pub fn uniforms(jet: &JetFrame, world: &Affine, time: f64, scale: f64) -> Option<VapourUniforms> {
    let (cloud, rope) = (jet.vapour.clamp(0.0, 1.0), jet.vortex.max(jet.vapour * 0.6).clamp(0.0, 1.0));
    if cloud.max(rope) < 0.02 || !jet.alive {
        return None;
    }
    let row = |v: V3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
    let stream = -jet.att.unrotate(jet.vel.unit_or(jet.att.forward()));
    Some(VapourUniforms {
        middle: row(world.point(MIDDLE * scale), cloud as f64),
        x: row(world.x * (HALF.x * scale), rope as f64),
        y: row(world.y * (HALF.y * scale), (jet.tas * 0.22).clamp(10.0, 60.0)),
        z: row(world.z * (HALF.z * scale), time % 100.0),
        // Sample the same body coordinates across the enlarged box.
        body: world.undone().rows().map(|r| r.map(|x| x / scale as f32)),
        stream: row(stream, 0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_condensation_starts_at_the_visible_wingtip() {
        let world = Affine::new(guns_core::Quat::from_heading_pitch_bank(1.0, -0.1, 0.7), v3(360.0, 120.0, 850.0));
        let jet = JetFrame { vortex: 0.8, ..Default::default() };
        let tip = v3(6.75, -0.05, -2.4);
        for scale in [1.0, 1.5, 1.85] {
            let fog = uniforms(&jet, &world, 0.0, scale).unwrap();
            let p = world.point(tip * scale);
            let [x,y,z] = fog.body.map(|[a,b,c,d]| a as f64*p.x + b as f64*p.y + c as f64*p.z + d as f64);
            assert!((v3(x,y,z) - tip).length() < 0.001);
        }
    }

    #[test]
    fn gentle_flight_draws_none() {
        let pulling = JetFrame { vapour: 0.5, tas: 220.0, ..Default::default() };
        assert!(uniforms(&JetFrame::default(), &Affine::IDENTITY, 0.0, 1.0).is_none());
        assert!(uniforms(&pulling, &Affine::IDENTITY, 0.0, 1.0).is_some());
    }
}
