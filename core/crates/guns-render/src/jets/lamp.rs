//! What makes a jet easy to find: steady red, green and white navigation lights, a white flash that carries
//! for miles, a lamp on the nose leg to land and taxi by, and the sun caught by a wing or the canopy.

use crate::affine::Affine;
use crate::jets::hangar::Aircraft;
use guns_core::{JetFrame, Side, V3, math, v3};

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

pub const LAMPS_EACH: usize = LAMPS.len() + 3;

/// Flat enough places to throw the sun like a mirror: the way each faces, body axes, and how much it throws.
const MIRRORS: [(V3, f64); 7] = [
    (v3(0.05, 0.998, 0.03), 1.0),
    (v3(-0.05, 0.998, 0.03), 1.0),
    (v3(0.0, -0.999, 0.02), 0.5),
    // The canopy's two sides and its bow.
    (v3(0.62, 0.78, 0.05), 0.9),
    (v3(-0.62, 0.78, 0.05), 0.9),
    // The tails, which lean out.
    (v3(0.88, -0.47, 0.03), 0.6),
    (v3(-0.88, -0.47, 0.03), 0.6),
];

/// `world` is relative to the eye, and `sun` points at the sun.
pub fn lamps(
    jet: &JetFrame, craft: &Aircraft, world: &Affine, sun: V3, time: f64, scale: f64, fighter: bool,
) -> [LampUniforms; LAMPS_EACH] {
    // Two quick flashes every second and a third, each jet in its own time.
    let beat = (time + jet.id.0 as f64 * 0.41).rem_euclid(1.33);
    let flashing = beat < 0.10 || (0.22..0.32).contains(&beat);
    let flash = if flashing { 7.0 } else { 0.5 };
    let [red, green, white] = LAMPS.map(|lamp| {
        let at = craft.levels[0].model.locator(lamp.locator);
        let p = world.point(at.unwrap_or(V3::ZERO) * scale);
        let on = if at.is_none() || !jet.alive {
            0.0
        } else if lamp.toward == V3::ZERO {
            flash
        } else {
            facing(world.direction(lamp.toward), -p.unit())
        };
        lit(p, lamp.color.map(|c| c * on), 0.0)
    });
    // On top of the back, where the real one is. Close by it is a small lamp and a flash; what carries is its
    // strength, so with distance it is let grow to what the eye makes of it.
    let back = world.point(v3(0.0, 1.0, -2.5) * scale);
    let strobe = if flashing && jet.alive && jet.side != Side::Player { STROBE } else { 0.0 };
    let tandem = jet.kind == guns_core::JetKind::Gunship;
    let nose = world.point(if tandem { v3(0.0, -1.08, 3.15) } else { v3(0.0, -1.1, 5.4) } * scale);
    let ahead = math::smoothstep(world.direction(V3::FORWARD).dot(-nose.unit_or(V3::UP)), 0.80, 0.995);
    let landing = if jet.surfaces.gear > 0.98 && jet.running > 0.9 && jet.alive { LANDING * ahead } else { 0.0 };
    let landing = if tandem { landing * (0.13 - 0.12 * math::smoothstep(sun.y, -0.02, 0.16)) } else { landing };
    // The painted surfaces already reflect the sun. In the clear sight
    // keep the extra glint as compact as the daytime strobe.
    let radius = if fighter { strobe_radius(world.origin, sun.y) } else { carries(world.origin) };
    let glint = lit(world.origin, [1.0, 0.93, 0.80].map(|c| c * glint(world, sun)), radius);
    [red, green, white, lit(back, [strobe; 3], strobe_radius(back, sun.y)), lit(nose, [landing, landing, 0.92 * landing], carries(nose)), glint]
}

/// Light of the flash and of the landing lamp, scene units.
const STROBE: f64 = 34.0;
const LANDING: f64 = 26.0;
const GLINT: f64 = 90.0;

fn lit(p: V3, color: [f64; 3], radius: f64) -> LampUniforms {
    let [r, g, b] = color.map(|c| c as f32);
    LampUniforms { at: [p.x as f32, p.y as f32, p.z as f32, radius as f32], color: [r, g, b, 0.0] }
}

/// Radius a strong light seems to have from here, metres: the eye makes a disc of it, about a tenth of a
/// degree across, until haze has the better of it some miles off.
fn carries(p: V3) -> f64 {
    (p.length() * 0.000_8).clamp(0.03, 2.4)
}

/// Daylight reduces the apparent spread of the flash. A full night-time
/// disc can otherwise cover both wings of a fighter during a padlocked pass.
fn strobe_radius(p: V3, sun_height: f64) -> f64 {
    let daylight = math::smoothstep(sun_height, -0.05, 0.18);
    (carries(p) * (1.0 - 0.70 * daylight)).max(0.03)
}

/// How brightly some part of the jet throws the sun at the eye. The sun is half a degree wide and no wing is
/// quite flat, so it is a flash of a few degrees as the jet turns through it.
fn glint(world: &Affine, sun: V3) -> f64 {
    let to_eye = -world.point(V3::ZERO).unit_or(V3::UP);
    let half = (sun + to_eye).unit_or(V3::UP);
    let thrown = MIRRORS.iter().map(|(way, share)| {
        let n = world.direction(*way);
        if n.dot(sun) <= 0.0 || n.dot(to_eye) <= 0.0 { 0.0 } else { share * math::exp(-(1.0 - n.dot(half)) / 0.0011) }
    });
    GLINT * thrown.fold(0.0, f64::max)
}

/// A coloured lamp shines ahead and out to its own side. From elsewhere only its glass glows.
fn facing(toward: V3, eye: V3) -> f64 {
    0.12 + 0.88 * math::smoothstep(toward.dot(eye), -0.4, 0.3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_reduces_the_flash_but_keeps_the_lamp() {
        for distance in [10.0, 350.0, 900.0, 2_000.0] {
            let p = V3::FORWARD * distance;
            assert_eq!(strobe_radius(p, -0.2), carries(p));
            let noon = strobe_radius(p, 0.8);
            assert!(noon >= 0.03 && noon <= strobe_radius(p, 0.05));
            if distance > 100.0 { assert!(noon < carries(p)*0.4); }
        }
    }

    /// A jet with the sun ahead of it, looked at from behind and below, flashes as it rolls through one angle.
    #[test]
    fn a_turn_catches_the_sun_for_a_moment() {
        let sun = V3::from_heading(0.0, 0.3);
        let eye = V3::from_heading(0.0, -0.1) * -900.0;
        let seen: Vec<f64> = (0..360)
            .map(|i| {
                let att = guns_core::Quat::from_heading_pitch_bank(0.0, 0.1, f64::from(i - 180) * 0.01745);
                glint(&Affine::new(att, -eye), sun)
            })
            .collect();
        let bright = seen.iter().filter(|g| **g > 0.3 * GLINT).count();
        let most = seen.iter().fold(0.0, |a: f64, b| a.max(*b));
        assert!(most > 0.2 * GLINT && (1..40).contains(&bright), "{most} {bright}");
    }

    #[test]
    fn a_wingtip_light_is_bright_ahead_and_to_its_side_only() {
        let red = LAMPS[0].toward;
        assert!(facing(red, V3::FORWARD) > 0.95 && facing(red, -V3::RIGHT) > 0.95);
        assert!(facing(red, V3::RIGHT) < 0.2 && facing(red, -V3::FORWARD) < 0.2);
    }
}
