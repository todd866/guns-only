//! The hot air behind the player's nozzles, which bends the picture behind it.

use crate::jets::{Jets, nozzle};
use crate::{Scene, Seat};
use guns_core::{V3, math};

/// How far back the air still visibly shakes, metres.
const LONG: f64 = 14.0;
const NONE: ([f32; 4], [f32; 4]) = ([0.0; 4], [0.0; 4]);

impl Jets {
    /// For the last pass to bend the picture with: the two numbers of the same names in
    /// [`crate::FrameUniforms`].
    pub fn plume(&self, scene: &Scene<'_>, aspect: f64) -> ([f32; 4], [f32; 4]) {
        let (jet, camera) = (&scene.frame.player, &scene.camera);
        let Some(aircraft) = self.hangar.find(jet.kind) else { return NONE };
        if scene.seat == Seat::Cockpit || !jet.alive {
            return NONE;
        }
        let craft = &self.hangar.aircraft[aircraft];
        let start = jet.pos + jet.att.rotate((nozzle(craft, 0) + nozzle(craft, 1)) * 0.5);
        let away = |p: V3| (p - camera.eye).dot(camera.att.forward());
        let (near, back) = (away(start), -jet.att.forward());
        if near < 2.0 || near > 400.0 {
            return NONE;
        }
        // Stop well short of a camera that rides in the exhaust.
        let coming = -back.dot(camera.att.forward());
        let long = if coming > 0.0 { LONG.min(0.6 * near / coming) } else { LONG };
        let end = start + back * long;
        let (Some(a), Some(b)) = (camera.project(aspect, start), camera.project(aspect, end)) else { return NONE };
        let share = 1.0 / math::tan(camera.fov_y * 0.5);
        let half = |r: f64, p: V3| (r * share / away(p)) as f32;
        let strength = 0.35 + 0.65 * (jet.power * 0.5).clamp(0.0, 1.0);
        ([a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32], [half(1.5, start), half(2.2, end), strength as f32, 0.0])
    }
}
