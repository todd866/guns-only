//! The camera, and the numbers every shader is given.
//!
//! Vertices reach the graphics card relative to the eye, computed in double precision first, so a
//! rivet stays still sixty kilometres from the origin.

use guns_core::{Quat, V3, math};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: V3,
    pub att: Quat,
    /// Full vertical field of view, radians.
    pub fov_y: f64,
    /// Nearest visible distance, metres. There is no far limit.
    pub near: f64,
}

pub use guns_models::affine::Mat4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Unit vector toward the sun.
    pub sun: V3,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameUniforms {
    /// Eye-relative world position to clip space.
    pub view_proj: Mat4,
    /// Directions for the four corners of the screen are rebuilt from these three.
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub forward: [f32; 4],
    /// xyz eye position in the world, w height above sea level.
    pub eye: [f32; 4],
    /// xyz toward the sun, w seconds for animation.
    pub sun: [f32; 4],
    /// Scene size in pixels, then its inverse.
    pub size: [f32; 4],
    /// x tan(half width), y tan(half height), z near distance, w exposure.
    pub lens: [f32; 4],
    /// Hot air behind the player's nozzles, on the screen with y up: from xy to zw.
    pub plume: [f32; 4],
    /// Half its width at each end, as a share of the screen's half height, then its strength.
    pub plume_look: [f32; 4],
    /// How far the whole picture is shifted, in halves of the screen with y up. See upscale.rs.
    /// z: the snow that a rotor blows up is deep and light, 0..1.
    pub shift: [f32; 4],
    /// Snow blown up by a rotor: the ground under it, relative to the eye, and how much there is, 0..1.
    pub snow: [f32; 4],
    /// x: what each metre of falling snow or cloud hides. y: frost on the cockpit's glass, 0..1. z: December, 0..1. w: how
    /// far the pilot is inside the blown snow, 0..1.
    pub white: [f32; 4],
    /// Which way the player's aircraft is turned: x, y, z, w.
    pub craft: [f32; 4],
    /// Surface wetness, ground night lighting, reserved, reserved.
    pub road: [f32; 4],
    /// Visible headlight origins relative to this eye, enabled flag and body rotations.
    pub headlights: [[f32; 4]; 2],
    pub stops: [[f32; 4]; 2],
    pub floods: [[f32;4];5],
    pub lamp_turns: [[f32; 4]; 2],
    /// Fire glows relative to the eye: xyz position, w power in kW (0 when inactive).
    pub fires: [[f32; 4]; 4],
    /// The light they throw, as `life::blaze::hearth` gets it ready.
    pub hearths: [[f32; 4]; 4],
}

impl Camera {
    /// View then projection, for eye-relative positions, with reversed infinite depth.
    pub fn view_proj(&self, aspect: f64) -> Mat4 {
        let (r, u, f) = (self.att.right(), self.att.up(), self.att.forward());
        let ky = 1.0 / math::tan(self.fov_y * 0.5);
        let kx = ky / aspect;
        let col = |x: f64, y: f64, z: f64, w: f64| [x as f32, y as f32, z as f32, w as f32];
        [
            col(r.x * kx, u.x * ky, 0.0, f.x),
            col(r.y * kx, u.y * ky, 0.0, f.y),
            col(r.z * kx, u.z * ky, 0.0, f.z),
            col(0.0, 0.0, self.near, 0.0),
        ]
    }

    /// Where a world point lands on the screen: x and y in -1..1 with y up, or `None` behind the
    /// eye.
    pub fn project(&self, aspect: f64, point: V3) -> Option<(f64, f64)> {
        let v = self.att.unrotate(point - self.eye);
        if v.z <= 1e-6 {
            return None;
        }
        let ky = 1.0 / math::tan(self.fov_y * 0.5);
        Some((v.x * ky / aspect / v.z, v.y * ky / v.z))
    }

    pub fn uniforms(&self, light: &Light, size: (u32, u32), time: f64, exposure: f32) -> FrameUniforms {
        let aspect = size.0 as f64 / size.1.max(1) as f64;
        let v4 = |v: V3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
        let ty = math::tan(self.fov_y * 0.5);
        FrameUniforms {
            view_proj: self.view_proj(aspect),
            right: v4(self.att.right(), 0.0),
            up: v4(self.att.up(), 0.0),
            forward: v4(self.att.forward(), 0.0),
            eye: v4(self.eye, self.eye.y),
            sun: v4(light.sun, time),
            size: [size.0 as f32, size.1 as f32, 1.0 / size.0.max(1) as f32, 1.0 / size.1.max(1) as f32],
            lens: [(ty * aspect) as f32, ty as f32, self.near as f32, exposure],
            plume: [0.0; 4],
            plume_look: [0.0; 4],
            shift: [0.0; 4],
            snow: [0.0; 4],
            white: [0.0; 4],
            craft: [0.0, 0.0, 0.0, 1.0],
            road: [0.0; 4],
            headlights: [[0.0; 4]; 2],
            stops: [[0.0; 4]; 2],
            floods: [[0.;4];5],
            lamp_turns: [[0.0; 4]; 2],
            fires: [[0.0; 4]; 4],
            hearths: [[0.0; 4]; 4],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    fn camera() -> Camera {
        Camera { eye: v3(10.0, 2000.0, -50.0), att: Quat::from_heading_pitch_bank(0.8, -0.2, 0.6), fov_y: 1.0, near: 0.1 }
    }

    #[test]
    fn matrix_and_projection_agree() {
        let c = camera();
        let m = c.view_proj(16.0 / 9.0);
        let p = c.eye + c.att.rotate(v3(30.0, -12.0, 400.0));
        let r = (p - c.eye).to_f32();
        let clip: Vec<f32> = (0..4).map(|i| m[0][i] * r[0] + m[1][i] * r[1] + m[2][i] * r[2] + m[3][i]).collect();
        let (x, y) = c.project(16.0 / 9.0, p).unwrap();
        assert!((clip[0] / clip[3] - x as f32).abs() < 1e-4 && (clip[1] / clip[3] - y as f32).abs() < 1e-4);
        assert!(x > 0.0 && y < 0.0);
        // Depth runs from 1 at the near plane toward 0.
        assert!((clip[2] / clip[3] - (0.1 / 400.0)).abs() < 1e-6);
    }

    #[test]
    fn behind_the_eye_is_nowhere() {
        let c = camera();
        assert!(c.project(1.0, c.eye - c.att.forward() * 5.0).is_none());
    }
}
