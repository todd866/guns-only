//! The cockpit around the pilot's eye.
//!
//! It is drawn at the same scale and in the same depth buffer as the world, but in a part of that
//! buffer kept for it, so nothing outside can poke through and nothing inside is cut off for being
//! too close.

use crate::affine::Affine;
use crate::camera::Mat4;
use crate::gpu::Gpu;
use crate::jets::hangar::{Shape, Texture};
use crate::models::{Hinge, ModelError, Part, compose};
use guns_core::JetFrame;

pub struct CockpitFiles<'a> {
    pub model: &'a [u8],
    pub color: &'a [u8],
    pub detail: &'a [u8],
}

pub struct Cockpit {
    pub shape: Shape,
    pub skin: wgpu::BindGroup,
}

/// Nearest thing in the cockpit that is drawn, metres. The camera's own limit is for the world.
const NEAR: f32 = 0.02;

impl Cockpit {
    pub fn load(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sheen: &wgpu::Sampler, files: &CockpitFiles<'_>) -> Result<Cockpit, ModelError> {
        let skin = Texture::new(gpu, files.detail, 0)?.skin(gpu, layout, sheen, files.color)?;
        Ok(Cockpit { shape: Shape::load(gpu, "cockpit", files.model)?, skin })
    }

    /// Every part in cockpit axes, which are body axes with the origin at the eye.
    pub fn pose(&self, jet: &JetFrame) -> Vec<Affine> {
        let parts = &self.shape.model.parts;
        compose(parts, |i| moved(&parts[i], jet))
    }
}

/// The hands follow what they hold. The stick of this jet senses force and hardly moves, so it
/// uses a quarter of the travel the model allows.
fn moved(part: &Part, jet: &JetFrame) -> Affine {
    let swing = |hinge: &Option<Hinge>, x: f64| {
        hinge.map_or(Affine::IDENTITY, |h| Affine::about(h.axis, if x >= 0.0 { x * h.min } else { -x * h.max }))
    };
    let s = &jet.surfaces;
    match part.name.as_str() {
        "stick" | "hand_stick" => {
            // Tails trailing edge down push the nose down, and the stick is forward.
            let push = 0.5 * (s.tail[0] + s.tail[1]) as f64;
            let roll = 0.5 * (s.aileron[0] - s.aileron[1]) as f64;
            swing(&part.hinge, 0.25 * push.clamp(-1.0, 1.0)).of(&swing(&part.second_hinge, 0.25 * roll.clamp(-1.0, 1.0)))
        }
        "throttle" | "hand_throttle" => swing(&part.hinge, jet.throttle.clamp(0.0, 2.0) - 1.0),
        _ => Affine::IDENTITY,
    }
}

/// A projection whose depth runs over the nearer half of the range. The world only comes that near
/// within twice the camera's nearest distance.
pub fn close_up(clip: &Mat4) -> Mat4 {
    let mut m = *clip;
    for column in &mut m {
        column[2] = 0.5 * column[3];
    }
    m[3][2] += 0.5 * NEAR;
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;
    use guns_core::{Quat, V3, v3};

    #[test]
    fn the_cockpit_is_always_nearer_than_the_world() {
        let c = Camera { eye: V3::ZERO, att: Quat::IDENTITY, fov_y: 1.0, near: 0.1 };
        let world = c.view_proj(1.0);
        let depth = |m: &Mat4, z: f32| (m[2][2] * z + m[3][2]) / (m[2][3] * z + m[3][3]);
        let close = close_up(&world);
        assert!(depth(&close, 0.021) <= 1.0 && depth(&close, 3.0) > 0.5);
        assert!(depth(&close, 0.3) > depth(&close, 0.6));
        assert!(depth(&world, 0.21) < 0.5);
    }

    #[test]
    fn full_throttle_pushes_the_lever_forward() {
        // As the model says it: about +X in glTF axes, positive forward, which the mirror reverses.
        let hinge = Some(Hinge { axis: -V3::RIGHT, min: -0.16, max: 0.17 });
        let part = Part { name: "throttle".into(), parent: None, rest: Affine::IDENTITY, hinge, second_hinge: None, middle: V3::ZERO };
        let grip = |throttle| moved(&part, &JetFrame { throttle, ..Default::default() }).point(v3(0.0, 0.1, 0.0)).z;
        assert!(grip(2.0) > 0.01 && grip(0.0) < -0.01 && grip(1.0).abs() < 1e-12);
    }
}
