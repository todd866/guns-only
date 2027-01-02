//! Textured vehicle cab interior: loaded like an aircraft cockpit, animated by car state,
//! with its own dial sheet drawn by `shaders/cab.wgsl`.

use crate::affine::Affine;
use crate::bindings::{group, picture, sampler};
use crate::gpu::{Gpu, Target};
use crate::jets::cockpit::{Cockpit, CockpitFiles};
use crate::jets::sunmap::SunMap;
use crate::jets::sunview::fit;
use crate::jets::{JetUniforms, Jets, View, vec4};
use crate::models::{ModelError, Part, compose};
use crate::wiring;
use guns_core::units::deg;
use guns_core::{Quat, V3, math};

/// Live driving state handed to the renderer when a pane sits inside a vehicle cab.
#[derive(Clone, Copy, Debug)]
pub struct CabPose {
    /// Car floor origin in world metres (same as `Pose::floor`).
    pub floor: V3,
    /// Car attitude in world axes (same as `Pose::att`).
    pub att: Quat,
    /// Driver design eye offset in car-floor axes (`(-0.40, 1.46, -0.22)` for the pickup).
    pub eye: V3,
    /// Steering wheel angle in radians (matches `HandWheel` lock: negative turns right).
    pub wheel_lock: f64,
    /// Forward speed magnitude in miles per hour (0..120).
    pub speed_mph: f64,
    /// Engine speed in revolutions per minute (0..5000).
    pub rpm: f64,
    /// Fuel tank share (0..1).
    pub fuel: f64,
    /// Coolant temperature share (0..1, normal ~0.48).
    pub temp: f64,
    /// Active gear: 0 = Reverse, 1..=5 = forward gears 1..5.
    pub gear: u8,
    /// 4WD transfer case engaged (`4HI`).
    pub four_wd: bool,
    /// Brake pedal travel (0..1).
    pub brake: f64,
    /// Accelerator pedal travel (0..1).
    pub gas: f64,
    /// Clutch pedal travel (0..1).
    pub clutch: f64,
    /// Parking brake pull (0..1).
    pub handbrake: f64,
    /// Turn signal stalk (-1 left, 0 neutral, +1 right).
    pub indicator: f64,
    /// Windscreen wipers active (rain or snowfall).
    pub wipers_on: bool,
    /// Wiper sweep phase (0..1, matching `rain_screen`).
    pub wiper_phase: f64,
    /// Lateral acceleration in g (+right) for subtle hanging-tag & cup sway.
    pub lateral_g: f64,
    /// Longitudinal acceleration in g (+forward) for subtle hanging-tag & cup sway.
    pub forward_g: f64,
    /// Odometer reading in miles.
    pub odometer_miles: f64,
    /// Radio station frequency * 10 (e.g. 985.0 for 98.5 FM).
    pub radio_freq10: f64,
    /// Simulation seconds for indicator blink and gentle idle hum.
    pub time: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct CabDialsUniform {
    gauges: [f32; 4],
    state: [f32; 4],
    extra: [f32; 4],
}

/// GPU resources for a loaded textured car cab and its procedural dial texture.
pub(crate) struct Cab {
    pub(crate) cockpit: Cockpit,
    pub(crate) scene_group: wgpu::BindGroup,
    screens: Target,
    uniforms: wgpu::Buffer,
    dials_group: wgpu::BindGroup,
    dials_pipe: wgpu::RenderPipeline,
    /// Pending dial uniform update for the active pane, rendered in `before_scene`.
    pub(crate) dirty: bool,
}

/// Active seated cab for the current pane.
pub(crate) struct SeatedCab {
    pub(crate) row: u32,
}

/// Dial atlas resolution: 1024 on Mac, 512 on TV (well under 0.05 ms).
fn atlas_size(gpu: &Gpu) -> (u32, u32) {
    if gpu.quality.detail > 0 { (1024, 1024) } else { (512, 512) }
}

const DIAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

impl Cab {
    pub(crate) fn load(gpu: &Gpu, jets: &Jets, files: &CockpitFiles<'_>) -> Result<Cab, ModelError> {
        let cockpit = Cockpit::load(gpu, &jets.pipelines, &jets.sheen, guns_core::JetKind::Car, files)?;
        let screens = gpu.target("cab dials", atlas_size(gpu), DIAL_FORMAT, 1);
        let scene_group = group(
            gpu,
            "cab scene",
            &jets.pipelines.scene_layout,
            &[
                jets.jets.buffer.as_entire_binding(),
                jets.parts.buffer.as_entire_binding(),
                picture(jets.sun_map.view()),
                sampler(&jets.edge),
                picture(&screens.view),
            ],
        );
        let uniforms = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cab dials"),
            size: size_of::<CabDialsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = gpu.shader("cab dials", &[include_str!("../shaders/cab.wgsl")]);
        let layout = wiring::layout(&gpu.device, "cab dials", wgpu::ShaderStages::FRAGMENT, &[wiring::Slot::Uniform]);
        let dials_group = wiring::group(&gpu.device, "cab dials", &layout, &[uniforms.as_entire_binding()]);
        let dials_pipe = wiring::full_screen(&gpu.device, "cab dials", &shader, "fs", &[&layout], &[DIAL_FORMAT], None);
        Ok(Cab { cockpit, scene_group, screens, uniforms, dials_group, dials_pipe, dirty: false })
    }

    pub(crate) fn render_dials(&self, encoder: &mut wgpu::CommandEncoder) {
        if !self.dirty {
            return;
        }
        wiring::cover(encoder, "cab dials", &self.dials_pipe, &[&self.dials_group], &[&self.screens.view]);
    }
}

/// Animate every moving part of the pickup cab in cab axes (origin at driver design eye).
pub fn pose_cab(parts: &[Part], cab: &CabPose) -> Vec<Affine> {
    compose(parts, |i| moved_part(&parts[i], cab))
}

fn moved_part(part: &Part, cab: &CabPose) -> Affine {
    match part.name.as_str() {
        // Steering wheel rotates in its tilted column plane matching `HandWheel` (`lock` < 0 turns right).
        "wheel" => Affine::about(V3::FORWARD, cab.wheel_lock),

        // Needles: 0 = -125 deg (+125 in CCW +Z), 1 = +125 deg (-125 in CCW +Z), matching `cab.wgsl`.
        "needle_speed" => dial_needle((cab.speed_mph / 120.0).clamp(0.0, 1.0)),
        "needle_rpm" => dial_needle((cab.rpm / 5000.0).clamp(0.0, 1.0)),
        "needle_fuel" => dial_needle(cab.fuel.clamp(0.0, 1.0)),
        "needle_temp" => dial_needle(cab.temp.clamp(0.0, 1.0)),

        // Windscreen wipers sweep smoothly back and forth when raining or snowing.
        "wiper_left" | "wiper_right" => {
            if cab.wipers_on {
                // Smooth sine-squared back-and-forth sweep synchronized with `rain_screen` phase (0..1).
                let sweep = 0.5 - 0.5 * math::cos(cab.wiper_phase * math::TAU);
                Affine::about(V3::FORWARD, -deg(76.0) * sweep)
            } else {
                Affine::IDENTITY
            }
        }

        // Left column stalk flicks up/down with turn indicator; right stalk nudges when wipers are on.
        "stalk_left" => Affine::about(V3::FORWARD, -deg(14.0) * cab.indicator.clamp(-1.0, 1.0)),
        "stalk_right" => Affine::about(V3::FORWARD, if cab.wipers_on { deg(10.0) } else { 0.0 }),

        // Suspended pedals swing forward (+Z) when pressed.
        "pedal_clutch" => Affine::about(V3::RIGHT, -deg(20.0) * cab.clutch.clamp(0.0, 1.0)),
        "pedal_brake" => Affine::about(V3::RIGHT, -deg(18.0) * cab.brake.clamp(0.0, 1.0)),
        "pedal_gas" => Affine::about(V3::RIGHT, -deg(22.0) * cab.gas.clamp(0.0, 1.0)),

        // 5-speed manual H-pattern floor lever (`1 2 3 4 5 R`).
        "gear_lever" => {
            let (fore_deg, side_deg) = match cab.gear {
                1 => (10.5, 8.5),
                2 => (-10.5, 8.5),
                3 => (10.5, 0.0),
                4 => (-10.5, 0.0),
                5 => (10.5, -8.5),
                _ => (-10.5, -8.5), // Reverse (0)
            };
            Affine::about(V3::FORWARD, deg(side_deg)).of(&Affine::about(V3::RIGHT, deg(fore_deg)))
        }

        // 4WD range lever shifts forward into 4HI.
        "range_lever" => Affine::about(V3::RIGHT, if cab.four_wd { deg(10.0) } else { -deg(6.0) }),

        // Console handbrake pulls up when applied.
        "hand_brake" => Affine::about(V3::RIGHT, -deg(24.0) * cab.handbrake.clamp(0.0, 1.0)),

        // Ignition key rotated to RUN position while engine turns.
        "ignition_key" => Affine::about(V3::FORWARD, if cab.rpm > 100.0 { -deg(36.0) } else { 0.0 }),

        // Hanging mirror fob swings gently with cornering, braking, and road rhythm.
        "hanging" => {
            let idle = math::sin(cab.time * 2.4) * 0.03;
            let roll = (-cab.lateral_g.clamp(-1.2, 1.2) * 0.32 + idle).clamp(-0.42, 0.42);
            let pitch = (cab.forward_g.clamp(-1.2, 1.2) * 0.24).clamp(-0.30, 0.30);
            Affine::about(V3::FORWARD, roll).of(&Affine::about(V3::RIGHT, pitch))
        }

        // Travel mug gives a tiny tilt in its cup well under hard cornering/braking.
        "cup" => {
            let roll = (-cab.lateral_g.clamp(-1.0, 1.0) * 0.06).clamp(-0.10, 0.10);
            let pitch = (cab.forward_g.clamp(-1.0, 1.0) * 0.06).clamp(-0.10, 0.10);
            Affine::about(V3::FORWARD, roll).of(&Affine::about(V3::RIGHT, pitch))
        }

        _ => Affine::IDENTITY,
    }
}

/// Needle pointing +Y at rest: +125 deg at 0.0 (lower-left), 0 deg at 0.5 (top), -125 deg at 1.0 (lower-right).
fn dial_needle(share: f64) -> Affine {
    Affine::about(V3::FORWARD, deg(125.0 - 250.0 * share.clamp(0.0, 1.0)))
}

impl Jets {
    /// Load (or replace) the textured vehicle cab model and its paired textures.
    pub fn load_cab(&mut self, gpu: &Gpu, files: &CockpitFiles<'_>) -> Result<(), ModelError> {
        self.cab = Some(Cab::load(gpu, self, files)?);
        Ok(())
    }

    /// Whether the textured pickup cab is already on the graphics card.
    pub fn has_cab(&self) -> bool {
        self.cab.is_some()
    }

    /// Hand over the active pickup cab pose for the pane about to be drawn (`None` outside or in another vehicle).
    pub fn set_cab(&mut self, pose: Option<CabPose>) {
        self.cab_pose = pose;
    }

    /// Seat the pickup cab in world depth (`view.clip`, camera near = 0.05 m) so hands, hood, and rain depth-test cleanly.
    pub(super) fn place_cab(&mut self, gpu: &Gpu, view: &View<'_>, pose: &CabPose) -> bool {
        let Some(cab) = &mut self.cab else { return false };
        let body = Affine::new(pose.att, pose.floor - view.camera.eye);
        let seat = Affine { origin: body.point(pose.eye), ..body };
        let sun_view = fit(pose.att.unrotate(view.sun), &cab.cockpit.shape.model.reach, 3.2);
        let posed = pose_cab(&cab.cockpit.shape.model.parts, pose);
        let Some(first_part) = self.parts.add(posed.iter().map(Affine::rows)) else { return false };

        // Update dial uniforms for `cab.wgsl` (rendered in `before_scene`).
        let night = math::smoothstep(view.sun.y, 0.14, -0.02) as f32;
        let blink = (pose.time * 1.65).fract() as f32;
        let u = CabDialsUniform {
            gauges: [pose.speed_mph as f32, pose.rpm as f32, pose.fuel as f32, pose.temp as f32],
            state: [f32::from(pose.gear), if pose.four_wd { 1.0 } else { 0.0 }, pose.indicator as f32, night],
            extra: [pose.odometer_miles as f32, pose.radio_freq10 as f32, blink, 0.0],
        };
        gpu.queue.write_buffer(&cab.uniforms, 0, bytemuck::bytes_of(&u));
        cab.dirty = true;

        // With `instruments.w` at nought the dials' faces show the picture that `cab.wgsl` drew.
        let row = JetUniforms {
            clip: seat.projected(&view.clip),
            world: seat.rows(),
            sun_view: sun_view.square.rows(),
            sun_rect: SunMap::rect(0),
            flame: [[0.0; 4]; 2],
            exhaust: [0.0; 4],
            glass: [0.95, 0.97, 0.97, 0.05],
            coat: [0.0; 4],
            up: vec4(seat.y),
            first_part,
            lift: self.sun_map.lift(0, &sun_view),
            outdoors: 0.85,
            channel: 0,
            instruments: [0.0; 4],
            air: [0.0; 4],
            readings: [0.0; 4],
            approach: [0.0; 4],
            motion: [0.0; 4],
            systems: [0.0; 4],
            paint_light: [0.0; 4],
        };
        let Some(row_idx) = self.jets.add(core::iter::once(row)) else { return false };
        self.seated_cab = Some(SeatedCab { row: row_idx });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cab_shader_validates() {
        let source = include_str!("../shaders/cab.wgsl");
        let module = wgpu::naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let mut validator = wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        );
        validator.validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
    }

    #[test]
    fn dial_needles_sweep_left_to_right_with_zero_at_lower_left_and_mid_at_top() {
        let tip = |share| dial_needle(share).point(V3::UP);
        assert!(tip(0.0).x < -0.7 && tip(0.0).y < -0.4);
        assert!(tip(0.5).x.abs() < 1e-12 && tip(0.5).y > 0.999);
        assert!(tip(1.0).x > 0.7 && tip(1.0).y < -0.4);
    }

    #[test]
    fn gear_lever_separates_all_five_forward_gears_and_reverse() {
        let part = Part {
            name: "gear_lever".into(),
            parent: None,
            rest: Affine::IDENTITY,
            hinge: None,
            second_hinge: None,
            middle: V3::ZERO,
        };
        let knob = |gear| {
            let pose = CabPose {
                floor: V3::ZERO,
                att: Quat::IDENTITY,
                eye: V3::ZERO,
                wheel_lock: 0.0,
                speed_mph: 0.0,
                rpm: 700.0,
                fuel: 0.75,
                temp: 0.45,
                gear,
                four_wd: true,
                brake: 0.0,
                gas: 0.0,
                clutch: 0.0,
                handbrake: 0.0,
                indicator: 0.0,
                wipers_on: false,
                wiper_phase: 0.0,
                lateral_g: 0.0,
                forward_g: 0.0,
                odometer_miles: 0.0,
                radio_freq10: 985.0,
                time: 0.0,
            };
            moved_part(&part, &pose).point(V3::UP)
        };
        // 1st is forward-left, 2nd is back-left, 3rd is forward-center, 4th is back-center, 5th is forward-right, R is back-right.
        assert!(knob(1).z > 0.1 && knob(1).x < -0.1);
        assert!(knob(2).z < -0.1 && knob(2).x < -0.1);
        assert!(knob(3).z > 0.1 && knob(3).x.abs() < 1e-9);
        assert!(knob(4).z < -0.1 && knob(4).x.abs() < 1e-9);
        assert!(knob(5).z > 0.1 && knob(5).x > 0.1);
        assert!(knob(0).z < -0.1 && knob(0).x > 0.1);
    }
}
