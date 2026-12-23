//! The cockpit around the pilot's eye.
//!
//! It is drawn at the same scale and in the same depth buffer as the world, but in a part of that
//! buffer kept for it, so nothing outside can poke through and nothing inside is cut off for being
//! too close.

use crate::affine::Affine;
use crate::camera::Mat4;
use crate::gpu::Gpu;
use crate::jets::dials;
use crate::jets::hangar::{Shape, Texture};
use crate::jets::motion::Mover;
use crate::jets::pose::Show;
use crate::jets::sunmap::SunMap;
use crate::jets::sunview::{SunView, fit};
use crate::jets::{Draw, JetUniforms, Jets, View, glass, vec4};
use crate::models::{Hinge, ModelError, Part, compose};
use guns_core::{JetFrame, JetKind, V3};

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

/// How far below the canopy frame its seal reaches, metres.
const SEAL: f64 = 0.06;

/// What surrounds the pilot when the camera is in his seat.
pub struct Inside {
    /// The cockpit's place in the table of [`JetUniforms`].
    pub cockpit: u32,
    pub kind: JetKind,
    /// A jet's canopy. A helicopter's cockpit has its own windows.
    pub shell: Option<Shell>,
}

pub struct Shell {
    pub canopy: Draw,
    /// The canopy's frame again, a little lower. The frame and the cockpit's sill are different
    /// models and leave a slot between them; this fills it, as the rubber seal does.
    pub seal: Draw,
}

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

impl Jets {
    /// The cockpit, the canopy over it, and the shadows both throw inside. False if the models are
    /// not there, and the view is then of the world alone.
    pub(super) fn place_cockpit(&mut self, view: &View<'_>, jet: &JetFrame) -> bool {
        let found = self.cockpits.iter().find(|c| c.0 == jet.kind).map(|c| &c.1);
        let (Some(cockpit), Some(aircraft)) = (found, self.hangar.find(jet.kind)) else { return false };
        let craft = &self.hangar.aircraft[aircraft];
        let Some(eye) = craft.levels[0].model.locator("loc_eye") else { return false };
        let body = Affine::new(jet.att, jet.pos - view.camera.eye);
        let seat = Affine { origin: body.point(eye), ..body };
        // The jet around the pilot shades him from below, so its whole depth counts.
        let sun_view = fit(jet.att.unrotate(view.sun), &cockpit.shape.model.reach, 2.0 * craft.radius);
        let around = SunView { square: sun_view.square.of(&Affine { origin: -eye, ..Affine::IDENTITY }), ..sun_view };
        let show = Show { canopy: true, ..Show::FROM_INSIDE };
        // The canopy and its frame are near enough for the finest model. Their shadows are not.
        let has_shell = !matches!(jet.kind, JetKind::Heron | JetKind::Cub);
        // The trainer's cockpit has rails of its own, and needs nothing in between.
        let seal = if jet.kind == JetKind::Swift { 0.0 } else { SEAL };
        let shell = |level: usize| craft.levels[level].rig.pose(&craft.levels[level].model, &jet.surfaces, &show);
        let mut add = |pose: Vec<Affine>| self.parts.add(pose.iter().map(Affine::rows));
        let (Some(cockpit_parts), Some(canopy_parts), Some(shade_parts)) = (add(cockpit.pose(jet)), add(shell(0)), add(shell(1))) else { return false };
        // The glass comes within a hand of the pilot's head, so it is drawn like the cockpit.
        let clip = close_up(&view.clip);
        let row = |place: &Affine, sun: &SunView, first_part: u32| JetUniforms {
            clip: place.projected(&clip),
            world: place.rows(),
            sun_view: sun.square.rows(),
            sun_rect: SunMap::rect(0),
            flame: [[0.0; 4]; 2],
            exhaust: [0.0; 4],
            glass: glass(jet.kind),
            coat: [0.0; 4],
            up: vec4(place.y),
            first_part,
            lift: self.sun_map.lift(0, sun),
            outdoors: 0.86,
            channel: 0,
        };
        let rows = [
            row(&seat, &sun_view, cockpit_parts),
            row(&body, &around, canopy_parts),
            row(&Affine { origin: body.point(-V3::UP * seal), ..body }, &around, canopy_parts),
            row(&body, &around, shade_parts),
        ];
        let Some(first) = self.jets.add(rows.into_iter()) else { return false };
        let canopy = Draw { aircraft, level: 0, livery: jet.livery, row: first + 1, shadow: first + 1, flames: 0..0, engulfed: [false; 2] };
        if has_shell {
            self.casters.push((0, Draw { level: 1, row: first + 3, ..canopy.clone() }));
        }
        if let Some(m) = &mut self.motion {
            let mover = |in_jet: Affine, clip: &Mat4, first_part, is_cockpit| Mover { draw: canopy.clone(), jet: jet.id, in_jet, drawn: body.of(&in_jet).projected(clip), first_part, swell: 1.0, is_cockpit };
            m.movers.push(mover(Affine { origin: eye, ..Affine::IDENTITY }, &clip, cockpit_parts, true));
        }
        let shell = has_shell.then(|| Shell { seal: Draw { row: first + 2, ..canopy.clone() }, canopy });
        self.inside = Some(Inside { cockpit: first, kind: jet.kind, shell });
        true
    }
}

/// The hands follow what they hold. The stick of this jet senses force and hardly moves, so it
/// uses a quarter of the travel the model allows.
fn moved(part: &Part, jet: &JetFrame) -> Affine {
    let swing = |hinge: &Option<Hinge>, x: f64| {
        hinge.map_or(Affine::IDENTITY, |h| Affine::about(h.axis, if x >= 0.0 { x * h.min } else { -x * h.max }))
    };
    if jet.kind == JetKind::Heron {
        return dials::moved(&part.name, jet).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Swift {
        return dials::in_the_trainer(&part.name, jet).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Cub {
        return dials::in_the_cub(&part.name, jet).unwrap_or(Affine::IDENTITY);
    }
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
    use guns_core::{Quat, v3};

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
