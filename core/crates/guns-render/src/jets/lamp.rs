//! Navigation lights: steady red, green and white, and a white flash at the tail.

use crate::affine::Affine;
use crate::jets::hangar::Aircraft;
use guns_core::{JetFrame, V3, math, v3};

/// Keep in step with `Lamp` in shaders/lamp.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LampUniforms {
    at: [f32; 4],
    color: [f32; 4],
}

struct Lamp {
    locator: &'static str,
    color: [f64; 3],
    /// The middle of the directions it shines in, body axes. Zero shines everywhere.
    toward: V3,
}

const LAMPS: [Lamp; 3] = [
    Lamp { locator: "loc_light_red", color: [5.0, 0.35, 0.2], toward: v3(-0.9, 0.0, 0.44) },
    Lamp { locator: "loc_light_green", color: [0.3, 3.6, 1.3], toward: v3(0.9, 0.0, 0.44) },
    Lamp { locator: "loc_light_white", color: [1.6, 1.6, 1.5], toward: V3::ZERO },
];

/// `world` is relative to the eye.
pub fn lamps(jet: &JetFrame, craft: &Aircraft, world: &Affine, time: f64) -> [LampUniforms; 3] {
    // Two quick flashes every second and a third, each jet in its own time.
    let beat = (time + jet.id.0 as f64 * 0.41).rem_euclid(1.33);
    let flash = if beat < 0.06 || (0.18..0.24).contains(&beat) { 7.0 } else { 0.5 };
    LAMPS.map(|lamp| {
        let at = craft.levels[0].model.locator(lamp.locator);
        let p = world.point(at.unwrap_or(V3::ZERO));
        let on = if at.is_none() || !jet.alive {
            0.0
        } else if lamp.toward == V3::ZERO {
            flash
        } else {
            facing(world.direction(lamp.toward), -p.unit())
        };
        let [r, g, b] = lamp.color.map(|c| (c * on) as f32);
        LampUniforms { at: [p.x as f32, p.y as f32, p.z as f32, 0.0], color: [r, g, b, 0.0] }
    })
}

/// A coloured lamp shines ahead and out to its own side. From elsewhere only its glass glows.
fn facing(toward: V3, eye: V3) -> f64 {
    0.12 + 0.88 * math::smoothstep(toward.dot(eye), -0.4, 0.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wingtip_light_is_bright_ahead_and_to_its_side_only() {
        let red = LAMPS[0].toward;
        assert!(facing(red, V3::FORWARD) > 0.95 && facing(red, -V3::RIGHT) > 0.95);
        assert!(facing(red, V3::RIGHT) < 0.2 && facing(red, -V3::FORWARD) < 0.2);
    }
}
