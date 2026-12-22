//! Navigation lights: steady red, green and white, and a white flash at the tail.

use crate::affine::Affine;
use crate::jets::hangar::Aircraft;
use guns_core::{JetFrame, V3};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LampUniforms {
    at: [f32; 4],
    color: [f32; 4],
}

/// Radius of the glow, metres.
const GLOW: f32 = 0.26;
/// Real lamps are lost in daylight. These are bright enough to notice.
const LAMPS: [(&str, [f32; 3]); 3] =
    [("loc_light_red", [5.0, 0.35, 0.2]), ("loc_light_green", [0.3, 3.6, 1.3]), ("loc_light_white", [1.6, 1.6, 1.5])];

/// `world` is relative to the eye.
pub fn lamps(jet: &JetFrame, craft: &Aircraft, world: &Affine, time: f64) -> [LampUniforms; 3] {
    // Two quick flashes every second and a third, each jet in its own time.
    let beat = (time + jet.id.0 as f64 * 0.41).rem_euclid(1.33);
    let flash = if beat < 0.06 || (0.18..0.24).contains(&beat) { 7.0 } else { 0.5 };
    LAMPS.map(|(name, color)| {
        let on = if name == "loc_light_white" { flash } else { 1.0 };
        let at = craft.levels[0].model.locator(name);
        let p = world.point(at.unwrap_or(V3::ZERO));
        let [r, g, b] = color.map(|c| if at.is_some() && jet.alive { c * on } else { 0.0 });
        LampUniforms { at: [p.x as f32, p.y as f32, p.z as f32, GLOW], color: [r, g, b, 0.0] }
    })
}
