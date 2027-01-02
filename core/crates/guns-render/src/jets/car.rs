//! Textured exterior vehicle body: 3-LOD GLB mesh + shared WebP PBR skin, animated wheels/knuckles/wipers,
//! live lamps, automotive clear coat, winter dirt/salt haze, snow ledges, wetness, and damage scuffs.

use crate::affine::Affine;
use crate::gpu::Gpu;
use crate::jets::hangar::{Shape, Texture};
use crate::jets::sunmap::SunMap;
use crate::jets::sunview::fit;
use crate::jets::{JetUniforms, Jets, View};
use crate::models::{ModelError, Part, compose};
use guns_core::units::deg;
use guns_core::{Quat, V3, math};

/// Three-LOD exterior vehicle files (close for Mac/TV, 25 m mid, 80 m far) sharing one PBR texture pair.
pub struct CarBodyFiles<'a> {
    pub levels: [&'a [u8]; 3],
    pub color: &'a [u8],
    pub detail: &'a [u8],
}

/// Live per-vehicle exterior state handed to the renderer each frame for a textured pickup.
#[derive(Clone, Copy, Debug)]
pub struct CarBodyPose {
    /// Car floor origin in world metres (same as `Pose::floor`).
    pub floor: V3,
    /// Car attitude in world axes (same as `Pose::att`).
    pub att: Quat,
    /// Chosen linear RGB body paint colour (default Kodiak Pacific Blue `[0.016, 0.104, 0.178]`).
    pub paint: [f32; 3],
    /// Accumulated road dirt / winter salt haze (0..1).
    pub wear: f32,
    /// Active snowfall accumulation strength (0..1).
    pub snow: f32,
    /// Impact scuff / cosmetic wear (0..1).
    pub damage: f32,
    /// Brake / stop lamp brightness (0..1).
    pub brake: f32,
    /// Reverse lamp state (0..1).
    pub reverse: f32,
    /// Turn indicator (-1 left, 0 neutral, +1 right).
    pub indicator: f32,
    /// Occupied vehicle (headlights & running lamps active at dusk/night, subtle DRL by day).
    pub occupied: bool,
    /// Camera sits inside this specific truck's cab: hide exterior cab glazing & interior shell.
    pub inside: bool,
    /// Windscreen wipers active (rain or snowfall).
    pub wipers_on: bool,
    /// Windscreen wiper sweep phase (0..1).
    pub wiper_phase: f32,
    /// Steering wheel angle in radians (matches `CabPose::wheel_lock`).
    pub wheel_lock: f64,
    /// Simulation seconds (for turn signal blink).
    pub time: f64,
    /// Four wheels `(FL, FR, RL, RR)`: `(world_hub_centre, steer_rad, spin_rad, squash_m)`.
    pub wheels: [(V3, f64, f64, f64); 4],
    /// The body alone: whoever shows this pickup brings wheels of their own.
    pub bare: bool,
}

impl CarBodyPose {
    /// A pickup that is known only by its shell: a racer on giant tyres, or one in a filmed replay.
    pub fn bare(floor: V3, att: Quat, paint: [f32; 3], occupied: bool, snow: bool, time: f64) -> CarBodyPose {
        CarBodyPose {
            floor, att, paint, occupied, time,
            wear: 0.5,
            snow: f32::from(u8::from(snow)),
            damage: 0.3,
            brake: 0.0,
            reverse: 0.0,
            indicator: 0.0,
            inside: false,
            wipers_on: false,
            wiper_phase: 0.0,
            wheel_lock: 0.0,
            wheels: [(floor, 0.0, 0.0, 0.0); 4],
            bare: true,
        }
    }
}

/// Loaded 3-LOD exterior vehicle model & shared skin bind group on the graphics card.
pub(crate) struct CarBody {
    pub(crate) levels: [Shape; 3],
    pub(crate) skin: wgpu::BindGroup,
}

/// One placed textured vehicle to draw in the current pane.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CarBodyDraw {
    pub(crate) level: usize,
    pub(crate) row: u32,
    pub(crate) caster_slot: Option<usize>,
}

/// Distance thresholds matching the three LODs: close (< 25 m), 25 m mid (< 80 m), 80 m far (>= 80 m).
pub fn lod_for_distance(dist: f64) -> usize {
    if dist < 25.0 {
        0
    } else if dist < 80.0 {
        1
    } else {
        2
    }
}

/// Animate every moving exterior part (4 wheels, 2 steered front brake knuckles, 2 wipers, steering wheel)
/// and collapse exterior cab glass/interior when the camera is seated inside this vehicle.
pub fn pose_car_body(parts: &[Part], pose: &CarBodyPose) -> Vec<Affine> {
    let local_wheel = |idx: usize, rest_origin: V3| -> (V3, f64, f64) {
        let (world_hub, steer, spin, _squash) = pose.wheels[idx];
        let local_hub = pose.att.unrotate(world_hub - pose.floor);
        (local_hub - rest_origin, steer, spin)
    };
    let zero = Affine { x: V3::ZERO, y: V3::ZERO, z: V3::ZERO, origin: V3::ZERO };

    compose(parts, |i| {
        let p = &parts[i];
        match p.name.as_str() {
            "wheel_fl" | "wheel_fr" | "wheel_rl" | "wheel_rr" | "knuckle_fl" | "knuckle_fr" if pose.bare => zero,
            "wheel_fl" => wheel_motion(local_wheel(0, p.rest.origin)),
            "wheel_fr" => wheel_motion(local_wheel(1, p.rest.origin)),
            "wheel_rl" => wheel_motion(local_wheel(2, p.rest.origin)),
            "wheel_rr" => wheel_motion(local_wheel(3, p.rest.origin)),
            "knuckle_fl" => knuckle_motion(local_wheel(0, p.rest.origin)),
            "knuckle_fr" => knuckle_motion(local_wheel(1, p.rest.origin)),
            "wiper_l" | "wiper_r" => {
                if pose.wipers_on {
                    let sweep = 0.5 - 0.5 * math::cos(f64::from(pose.wiper_phase) * math::TAU);
                    // Sweep across the raked windscreen around an axis normal to the lower glass.
                    let axis = guns_core::v3(0.0, 0.52, 0.854).unit();
                    Affine::about(axis, -deg(74.0) * sweep)
                } else {
                    Affine::IDENTITY
                }
            }
            "steering_wheel" => {
                if pose.inside {
                    zero
                } else {
                    let axis = guns_core::v3(0.0, -math::sin(deg(24.0)), math::cos(deg(24.0)));
                    Affine::about(axis, pose.wheel_lock)
                }
            }
            "cab_glass" | "cab_interior" | "cab_seals" if pose.inside => zero,
            _ => Affine::IDENTITY,
        }
    })
}

fn wheel_motion((delta, steer, spin): (V3, f64, f64)) -> Affine {
    let q = Quat::from_axis_angle(V3::UP, steer) * Quat::from_axis_angle(V3::RIGHT, spin);
    Affine::new(q, delta)
}

fn knuckle_motion((delta, steer, _spin): (V3, f64, f64)) -> Affine {
    Affine::new(Quat::from_axis_angle(V3::UP, steer), delta)
}

impl CarBody {
    pub(crate) fn load(
        gpu: &Gpu,
        skin_layout: &wgpu::BindGroupLayout,
        sheen: &wgpu::Sampler,
        files: &CarBodyFiles<'_>,
    ) -> Result<CarBody, ModelError> {
        let levels = [
            Shape::load(gpu, "car body close", files.levels[0])?,
            Shape::load(gpu, "car body mid", files.levels[1])?,
            Shape::load(gpu, "car body far", files.levels[2])?,
        ];
        let skip = usize::from(gpu.quality.detail == 0);
        let tex = Texture::new(gpu, files.detail, skip)?;
        let skin = tex.skin(gpu, skin_layout, sheen, files.color, false)?;
        Ok(CarBody { levels, skin })
    }
}

impl Jets {
    /// Load (or replace) the textured exterior pickup body (3 LODs + shared WebP textures).
    pub fn load_car_body(&mut self, gpu: &Gpu, files: &CarBodyFiles<'_>) -> Result<(), ModelError> {
        let body = CarBody::load(gpu, &self.pipelines.skin_layout, &self.sheen, files)?;
        self.car_body = Some(body);
        Ok(())
    }

    /// Whether the textured pickup exterior is loaded on the graphics card.
    pub fn has_car_body(&self) -> bool {
        self.car_body.is_some()
    }

    /// Clear exterior vehicle poses before collecting the next pane's vehicles.
    pub fn clear_car_bodies(&mut self) {
        self.car_poses.clear();
    }

    /// Queue one textured pickup exterior to be drawn in the upcoming pane.
    pub fn add_car_body(&mut self, pose: CarBodyPose) {
        self.car_poses.push(pose);
    }

    /// Place all queued textured pickups into the shared `jets` / `parts` / `sun_map` buffers.
    pub(super) fn place_car_bodies(&mut self, view: &View<'_>) {
        self.car_draws.clear();
        if self.car_body.is_none() || self.car_poses.is_empty() {
            return;
        }
        // Sort closest first so the nearest truck gets a sun-shadow map slot if one is free.
        let mut order: Vec<(usize, f64)> = self
            .car_poses
            .iter()
            .enumerate()
            .map(|(i, p)| (i, (p.floor - view.camera.eye).length()))
            .filter(|&(_, dist)| dist < 450.0)
            .collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1));

        let mut next_slot = usize::from(self.inside.is_some() || self.seated_cab.is_some()) + self.casters.len();

        for (idx, dist) in order {
            let pose = self.car_poses[idx];
            let level = lod_for_distance(dist);
            let Some(car_body) = &self.car_body else { return };
            let shape = &car_body.levels[level];
            let world = Affine::new(pose.att, pose.floor - view.camera.eye);
            let posed = pose_car_body(&shape.model.parts, &pose);
            let Some(first_part) = self.parts.add(posed.iter().map(Affine::rows)) else { break };

            let sun_view = fit(pose.att.unrotate(view.sun), &shape.model.reach, 0.0);
            let caster_slot = if dist < 55.0 && SunMap::rect(next_slot)[2] > 0.0 {
                let s = next_slot;
                next_slot += 1;
                Some(s)
            } else {
                None
            };
            let sun_rect = caster_slot.map_or([0.0; 4], SunMap::rect);
            let lift = caster_slot.map_or(0.02, |s| self.sun_map.lift(s, &sun_view));

            // Turn signal blink at ~1.5 Hz (0.67 s cycle, crisp 50% duty).
            let blink = if (pose.time * 1.5).fract() < 0.52 { 1.0_f32 } else { 0.0_f32 };
            let turn_l = if pose.indicator < -0.1 { blink } else { 0.0 };
            let turn_r = if pose.indicator > 0.1 { blink } else { 0.0 };
            let night = math::smoothstep(view.sun.y, 0.12, -0.02) as f32;
            let tail_glow = if pose.occupied { (0.10 + 0.90 * night).clamp(0.0, 1.0) * night.max(0.0) } else { 0.0 };
            let head_glow = if pose.occupied { 0.16 + 0.84 * night } else { 0.0 };

            let row_u = JetUniforms {
                clip: world.projected(&view.clip),
                world: world.rows(),
                sun_view: sun_view.square.rows(),
                sun_rect,
                flame: [[0.0; 4]; 2],
                exhaust: [0.0; 4],
                // Automotive solar-tinted glazing: clear windscreen / darker privacy rear & sides modulated in car.wgsl.
                glass: [0.56, 0.62, 0.64, 0.085],
                // Clearcoat F0, clearcoat base roughness, metallic flake share, cosmetic scuff/damage (0..1).
                coat: [0.045, 0.055, 0.34, pose.damage.clamp(0.0, 1.0)],
                // World up + wear (road dirt / winter salt haze 0..1) in w.
                up: [world.y.x as f32, world.y.y as f32, world.y.z as f32, pose.wear.clamp(0.0, 1.0)],
                first_part,
                lift,
                outdoors: 1.0,
                channel: 0,
                instruments: [0.0; 4],
                // x: inside flag, y: occupied flag, z: snowfall cushion level (0..1), w: reserved
                air: [f32::from(u8::from(pose.inside)), f32::from(u8::from(pose.occupied)), pose.snow.clamp(0.0, 1.0), 0.0],
                // Live rear/turn lamps: brake, reverse, turn_left, turn_right.
                readings: [pose.brake.clamp(0.0, 1.0), pose.reverse.clamp(0.0, 1.0), turn_l, turn_r],
                approach: [0.0; 4],
                motion: [0.0; 4],
                // Live lighting & wipers: head_glow, tail_running_glow, wiper_phase, wipers_on.
                systems: [head_glow, tail_glow, pose.wiper_phase, f32::from(u8::from(pose.wipers_on))],
                // Chosen linear RGB body paint colour!
                paint_light: [pose.paint[0], pose.paint[1], pose.paint[2], 1.0],
            };
            let Some(row) = self.jets.add(core::iter::once(row_u)) else { break };
            self.car_draws.push(CarBodyDraw { level, row, caster_slot });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn car_shader_validates() {
        let materials = crate::models::material_constants();
        let source = format!(
            "diagnostic(off, derivative_uniformity);\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\nconst THICK = false;\n",
            crate::FRAME_WGSL,
            crate::LIGHT_WGSL,
            include_str!("../shaders/near_air.wgsl"),
            include_str!("../shaders/shine.wgsl"),
            materials,
            include_str!("../shaders/instruments.wgsl"),
            include_str!("../shaders/jet.wgsl"),
            include_str!("../shaders/car_grime.wgsl"),
            include_str!("../shaders/car.wgsl"),
        );
        let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        let mut validator = wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        );
        validator.validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    }

    #[test]
    fn lod_thresholds_match_close_25m_and_80m_spec() {
        assert_eq!(lod_for_distance(5.0), 0);
        assert_eq!(lod_for_distance(24.9), 0);
        assert_eq!(lod_for_distance(25.0), 1);
        assert_eq!(lod_for_distance(79.9), 1);
        assert_eq!(lod_for_distance(80.0), 2);
        assert_eq!(lod_for_distance(200.0), 2);
    }
}
