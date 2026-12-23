//! Afterburner flames: where each one is, and how big.

use crate::affine::Affine;
use crate::camera::Mat4;
use guns_core::{JetFrame, JetKind, V3, math};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FlameUniforms {
    clip: Mat4,
    world: [[f32; 4]; 3],
    /// The eye in flame axes, and seconds.
    eye: [f32; 4],
    /// Half width, half height, length, strength.
    size: [f32; 4],
    /// Rectangular 1 or round 0, a number that differs per flame, two spare.
    shape: [f32; 4],
}

/// Half width and half height of a nozzle's exit, and 1 when it is rectangular.
fn nozzle(kind: JetKind) -> (f64, f64, f32) {
    match kind {
        JetKind::F22 => (0.54, 0.26, 1.0),
        JetKind::Swift => (0.23, 0.23, 0.0),
        _ => (0.46, 0.46, 0.0),
    }
}

/// The box a flame is drawn in, in half widths and half heights of its nozzle. Keep in step with
/// ROOM in shaders/flame.wgsl.
const ROOM: (f32, f32) = (1.3, 1.8);

/// How far a full flame reaches behind its nozzle, metres.
pub const LENGTH: f64 = 6.5;

/// Flame axes in body axes: z the way the exhaust goes when the nozzle tips it up by `angle`, y up
/// and x to the left, which is the right-hand side of someone looking along z.
pub fn place(root: V3, angle: f64) -> Affine {
    let turn = Affine::about(V3::RIGHT, angle);
    Affine { x: -V3::RIGHT, y: turn.direction(V3::UP), z: turn.direction(-V3::FORWARD), origin: root }
}

impl FlameUniforms {
    /// Whether the eye is in the box the flame is drawn in, or so near it that the front of the box
    /// would be cut away. Then the back of the box has to be drawn instead.
    pub fn holds_the_eye(&self, near: f64) -> bool {
        // The nearest corner of the view stands out further than the nearest distance itself.
        let room = 2.5 * near as f32;
        let [x, y, z, _] = self.eye;
        let [wide, high, long, _] = self.size;
        x.abs() < wide * ROOM.0 + room && y.abs() < high * ROOM.1 + room && z > -room && z < long + room
    }
}

/// `to_world` is relative to the eye, and `clip` takes the same to the picture.
pub fn uniforms(jet: &JetFrame, engine: usize, flame: &Affine, to_world: &Affine, clip: &Mat4, time: f64) -> FlameUniforms {
    let (wide, high, square) = nozzle(jet.kind);
    // A small engine has a short flame.
    let long = if jet.kind == JetKind::Swift { 0.42 } else { 1.0 };
    let world = to_world.of(flame);
    // The axes are unit vectors at right angles, so going back is three dot products.
    let back = -world.origin;
    let burner = jet.burner.clamp(0.0, 1.0);
    FlameUniforms {
        clip: world.projected(clip),
        world: world.rows(),
        eye: [back.dot(world.x) as f32, back.dot(world.y) as f32, back.dot(world.z) as f32, (time % 600.0) as f32],
        size: [wide as f32, high as f32, (LENGTH * long * math::lerp(0.45, 1.0, burner as f64)) as f32, burner],
        shape: [square, (jet.id.0 * 2 + engine as u32) as f32 * 0.37, 0.0, 0.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    #[test]
    fn a_nozzle_tipped_up_sends_the_flame_up_and_back() {
        let level = place(v3(0.8, 0.0, -7.5), 0.0);
        assert!((level.point(v3(0.0, 0.0, 2.0)) - v3(0.8, 0.0, -9.5)).length() < 1e-12);
        let tipped = place(V3::ZERO, 0.3).point(v3(0.0, 0.0, 1.0));
        assert!(tipped.y > 0.29 && tipped.z < -0.9);
    }

    #[test]
    fn a_camera_in_the_exhaust_is_noticed() {
        let jet = JetFrame { burner: 1.0, ..Default::default() };
        let flame = place(v3(0.6, 0.0, -5.8), 0.0);
        let held = |eye: V3| {
            let to_world = Affine { origin: -eye, ..Affine::IDENTITY };
            uniforms(&jet, 0, &flame, &to_world, &[[0.0; 4]; 4], 0.0).holds_the_eye(0.1)
        };
        assert!(held(v3(0.6, 0.0, -9.3)) && held(v3(0.6, 0.3, -5.7)));
        assert!(!held(v3(0.6, 1.5, -9.3)) && !held(v3(0.6, 0.0, -16.0)) && !held(v3(0.6, 0.0, 5.0)));
    }

    #[test]
    fn the_eye_is_found_in_flame_axes() {
        let jet = JetFrame { burner: 1.0, ..Default::default() };
        let flame = place(v3(0.8, 0.0, -7.5), 0.1);
        let to_world = Affine::new(guns_core::Quat::from_heading_pitch_bank(1.0, 0.2, 0.5), v3(3.0, -4.0, 20.0));
        let u = uniforms(&jet, 0, &flame, &to_world, &[[0.0; 4]; 4], 0.0);
        let eye = to_world.of(&flame).point(v3(u.eye[0] as f64, u.eye[1] as f64, u.eye[2] as f64));
        assert!(eye.length() < 1e-5, "{eye:?}");
    }
}
