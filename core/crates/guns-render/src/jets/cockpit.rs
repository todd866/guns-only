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
use guns_core::units::{deg, to_deg, to_ft, to_kt};
use guns_core::{Frame, JetFrame, JetKind, V3};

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
    pub fn load(gpu: &Gpu, layout: &wgpu::BindGroupLayout, sheen: &wgpu::Sampler, kind: JetKind, files: &CockpitFiles<'_>) -> Result<Cockpit, ModelError> {
        let skin = Texture::new(gpu, files.detail, 0)?.skin(gpu, layout, sheen, files.color, kind == JetKind::Swift)?;
        Ok(Cockpit { shape: Shape::load(gpu, "cockpit", files.model)?, skin })
    }

    /// Every part in cockpit axes, which are body axes with the origin at the eye.
    pub fn pose(&self, jet: &JetFrame, variation: f64) -> Vec<Affine> {
        let parts = &self.shape.model.parts;
        compose(parts, |i| moved(&parts[i], jet, variation))
    }
}

impl Jets {
    /// The cockpit, the canopy over it, and the shadows both throw inside. False if the models are
    /// not there, and the view is then of the world alone.
    pub(super) fn place_cockpit(&mut self, view: &View<'_>, frame: &Frame, variation: f64) -> bool {
        let jet = &frame.player;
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
        let has_shell = !matches!(jet.kind, JetKind::Gunship | JetKind::Heron | JetKind::Cub);
        // The trainer's cockpit has rails of its own, and needs nothing in between.
        let seal = if jet.kind == JetKind::Swift { 0.0 } else { SEAL };
        let shell = |level: usize| craft.levels[level].rig.pose(&craft.levels[level].model, &jet.surfaces, &show, jet.att);
        let mut inside = cockpit.pose(jet, variation);
        if jet.kind == JetKind::Gunship && jet.att.unrotate(view.camera.eye - jet.pos).z > 2.4 {
            for (part, pose) in cockpit.shape.model.parts.iter().zip(&mut inside) {
                if !matches!(part.name.as_str(), "frame" | "grips" | "screen_right" | "sill") {
                    *pose = Affine::HIDDEN;
                }
            }
        }
        let mut add = |pose: Vec<Affine>| self.parts.add(pose.iter().map(Affine::rows));
        let (Some(cockpit_parts), Some(canopy_parts), Some(shade_parts)) = (add(inside), add(shell(0)), add(shell(1))) else { return false };
        // The glass comes within a hand of the pilot's head, so it is drawn like the cockpit.
        let clip = close_up(&view.clip);
        let [instruments,readings,air,approach] = panel_values(frame,variation);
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
            paint_light: [1.0; 4],
            channel: 0,
            air,
            readings,
            approach,
            motion: tape_values(jet),
            systems: systems(frame),
            instruments,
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

// The approach indexer uses 0.6 for on-speed and 0.02 per degree
// (guns-app flight frame). Keep the approach band in register with it
// for either wing model. Vertical speed is in world axes, even in a bank.
fn tape_values(jet: &JetFrame) -> [f32;4] {
    let alpha = to_deg(jet.alpha) as f32;
    let target = alpha - (jet.dials.gauge - 0.6)*50.0;
    use guns_core::frame::GearIndication::*;
    // One shared undercarriage in the flight model. A positive value
    // powers all three green lenses, a negative one the red handle.
    let lamps = match jet.surfaces.gear_status() {
        _ if jet.running < 0.99 => 0.0,
        Down => 1.0,
        Lowering | Raising => -1.0,
        Up => 0.0,
    };
    [alpha, (to_ft(jet.vel.y)*60.0) as f32, target, lamps]
}

// Shared by the real-time cockpit and saved instrument sheets. Engine start
// progress is independent of thrust. Neither is a measured turbine RPM.
fn systems(frame: &Frame) -> [f32;4] {
    let jet = &frame.player;
    [jet.dials.fuel, jet.running, jet.burner, frame.start.warnings]
}

fn panel_values(frame: &Frame, variation: f64) -> [[f32;4];4] {
    let jet = &frame.player;
    if jet.kind == JetKind::Gunship {
        let (heading, pitch, bank) = jet.att.heading_pitch_bank();
        return [
            [jet.power as f32, pitch as f32, bank as f32, 5.0],
            [to_kt(jet.cas) as f32, to_ft(jet.agl) as f32, heading as f32, 0.0],
            [jet.pos.x as f32, jet.pos.z as f32, 0.0, 0.0],
            [0.0;4],
        ];
    }
    let nose = jet.att.forward().heading();
    let magnetic = (to_deg(nose)-variation).rem_euclid(360.0);
    let instruments = if jet.kind == JetKind::F15EX {
        // Keep electrical power separate from spool speed. A failed start
        // cuts the displays immediately while the engine still winds down.
        if !frame.start.step.displays_powered() {
            return [[0.,0.,0.,-2.], [0.;4], [0.;4], [0.;4]];
        }
        // 1 selects the powered panel with a dark indexer. 2..4 select
        // the slow, on-speed or fast lens. One degree either side of centre.
        let index = if frame.fighter_map.is_some() { -1.0 } else if jet.surfaces.gear_status() != guns_core::frame::GearIndication::Down || jet.on_ground || jet.running < 0.99 { 1.0 }
            else if jet.dials.gauge > 0.62 { 2.0 }
            else if jet.dials.gauge < 0.58 { 4.0 }
            else { 3.0 };
        [jet.power as f32, jet.throttle as f32, deg(magnetic) as f32, index]
    } else { [0.0;4] };
    let heading = (magnetic.round() as u32 % 360) as f32;
    let readings = [to_kt(jet.cas) as f32, to_ft(jet.pos.y) as f32, heading, jet.mach as f32];
    // The existing lower display reads the simulation's mixed aileron travel.
    let mut surfaces = jet.surfaces;
    if jet.kind == JetKind::F15EX && !jet.on_ground && surfaces.gear == 0.0 && surfaces.brake > 0.0 {
        let [left, right] = surfaces.aileron;
        let travel = (1.0 + left.min(right)).clamp(0.0, 1.0) * surfaces.brake;
        surfaces.aileron = [left - travel, right - travel];
    }
    let air = [surfaces.aileron[0], surfaces.aileron[1], surfaces.tail[0], surfaces.tail[1]];
    // The runway and nose are both in true axes. Their difference stays
    // the same when magnetic variation is applied to the compass card.
    let a = &frame.approach;
    let approach = a.pointers().map_or([0.0;4], |[course,glide]| {
        let (s,c) = guns_core::math::sin_cos(a.heading-nose);
        [s as f32, c as f32, course, glide]
    });
    let approach = frame.fighter_map.map_or(approach, |points| {
        let marker = |point: guns_core::V3| {
            let delta = (point-jet.pos).flat();
            let (s,c) = guns_core::math::sin_cos(delta.heading()-nose);
            let radius = (delta.length()/10000.0).min(1.0)*0.63;
            [(s*radius) as f32, (-c*radius) as f32]
        };
        let [x,y] = marker(points[0]);
        let [u,v] = marker(points[1]);
        [x,y,u,v]
    });
    [instruments,readings,air,approach]
}

/// Bake the emitted light of the six displays for an offline view. Only the
/// picture tool needs a separate texture. In flight we shade the faces directly.
#[cfg(not(target_arch = "wasm32"))]
pub fn instrument_sheet(gpu: &Gpu, frame: &Frame, variation: f64, format: wgpu::TextureFormat, output: &wgpu::TextureView) {
    use crate::{models, wiring};
    use wgpu::util::DeviceExt;
    let name = "flight instruments";
    let device = &gpu.device;
    let [data,readings,air,approach] = panel_values(frame,variation);
    let jet = &frame.player;
    let up = Affine::new(jet.att,V3::ZERO).rows()[1];
    let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(name), usage: wgpu::BufferUsages::UNIFORM, contents: bytemuck::cast_slice(&[data,readings,air,up,approach,tape_values(jet),systems(frame)]),
    });
    let shader = gpu.shader(name,&[&models::material_constants(),include_str!("../shaders/instruments.wgsl"),
                                    include_str!("../shaders/sheet.wgsl")]);
    let layout = wiring::layout(device,name,wgpu::ShaderStages::FRAGMENT,&[wiring::Slot::Uniform]);
    let group = wiring::group(device,name,&layout,&[params.as_entire_binding()]);
    let pipe = wiring::full_screen(device,name,&shader,"fs",&[&layout],&[format],None);
    let mut encoder = device.create_command_encoder(&Default::default());
    wiring::cover(&mut encoder,name,&pipe,&[&group],&[output]);
    gpu.queue.submit([encoder.finish()]);
}

/// The hands follow what they hold. The stick of this jet senses force and hardly moves, so it
/// uses a quarter of the travel the model allows.
fn moved(part: &Part, jet: &JetFrame, variation: f64) -> Affine {
    let swing = |hinge: &Option<Hinge>, x: f64| {
        hinge.map_or(Affine::IDENTITY, |h| Affine::about(h.axis, if x >= 0.0 { x * h.min } else { -x * h.max }))
    };
    if matches!(jet.kind, JetKind::Heron | JetKind::Gunship) {
        return dials::moved(&part.name, jet).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Swift {
        return dials::in_the_trainer(&part.name, jet, variation).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Cub {
        return dials::in_the_cub(&part.name, jet).unwrap_or(Affine::IDENTITY);
    }
    let s = &jet.surfaces;
    match part.name.as_str() {
        "eagle_stack" if s.viper_panel => Affine::HIDDEN,
        "viper_stack" if !s.viper_panel => Affine::HIDDEN,
        "icp" if !s.viper_panel => Affine {
            y: V3::UP * 0.56,
            origin: guns_core::v3(0., -0.074, 0.027),
            ..Affine::IDENTITY
        },
        "stick" | "hand_stick" => {
            // Tails trailing edge down push the nose down, and the stick is forward.
            let push = 0.5 * (s.tail[0] + s.tail[1]) as f64;
            let roll = 0.5 * (s.aileron[0] - s.aileron[1]) as f64;
            swing(&part.hinge, 0.25 * push.clamp(-1.0, 1.0)).of(&swing(&part.second_hinge, 0.25 * roll.clamp(-1.0, 1.0)))
        }
        "undercarriage_handle" => {
            // Travel 62 mm along the gate, following both panel inclinations.
            let travel = if s.gear_status().selected_down() { 0.062 } else { 0.0 };
            Affine { origin: -(V3::UP*0.93 + V3::FORWARD*0.70)*travel, ..Affine::IDENTITY }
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
    fn the_panel_distinguishes_unlimited_and_empty_fuel_and_tracks_start_and_burner() {
        let mut frame = Frame::default();
        for fuel in [-1.,0.,2950.,12420.] {
            frame.player.dials.fuel = fuel;
            frame.player.running = 0.25;
            frame.start.warnings = 0.75;
            assert_eq!(systems(&frame),[fuel,0.25,0.,0.75]);
            frame.player.running = 1.;
            frame.start.warnings = 0.;
            frame.player.burner = 0.6;
            assert_eq!(systems(&frame),[fuel,1.,0.6,0.]);
            frame.player.burner = 0.;
        }
    }

    #[test]
    fn screens_follow_start_power_even_when_the_engine_is_coasting_or_the_map_is_selected() {
        use guns_core::frame::StartStep::*;
        let mut frame = Frame::default();
        frame.player.kind = JetKind::F15EX;
        frame.fighter_map = Some([V3::ZERO;2]);
        for (step,turning,powered) in [(Cold,0.,false),(Signed,0.,false),(Clear,0.,false),
            (Turning,0.1,true),(Dark,0.4,false),(Counting,0.,false),(Turning,0.,true),(Running,1.,true),(None,1.,true)] {
            frame.start.step = step;
            frame.player.running = turning;
            let mode = panel_values(&frame,0.)[0][3];
            assert_eq!(mode, if powered { -1. } else { -2. }, "{step:?}");
        }
    }

    #[test]
    fn the_approach_index_follows_the_wing_and_goes_dark_on_touchdown() {
        let mut f = Frame::default();
        f.player.kind = JetKind::F22;
        f.player.running = 1.;
        f.player.surfaces.gear = 1.;
        for (gauge, lens) in [(0.55,4.),(0.58,3.),(0.62,3.),(0.65,2.)] {
            f.player.dials.gauge = gauge;
            assert_eq!(panel_values(&f,0.)[0][3],lens);
        }
        f.player.surfaces.gear = 0.;
        assert_eq!(panel_values(&f,0.)[0][3],1.);
        f.player.surfaces.gear = 1.;
        f.player.on_ground = true;
        assert_eq!(panel_values(&f,0.)[0][3],1.);
    }

    #[test]
    fn compass_and_course_share_the_hud_reference() {
        let mut f = Frame::default();
        f.player.kind = JetKind::F22;
        f.player.att = Quat::from_heading_pitch_bank(deg(5.2),deg(4.0),deg(-37.0));
        let [card,display,_,inactive] = panel_values(&f,14.5);
        assert!((card[2]-deg(350.7) as f32).abs()<1e-5);
        assert_eq!(display[2],351.0);
        assert_eq!(inactive,[0.0;4]);
        f.approach = guns_core::frame::ApproachFrame {
            active:true, heading:deg(15.2), distance:3200.0, lateral:60.0, vertical:40.0, ..Default::default()
        };
        let [s,c,course,glide] = panel_values(&f,14.5)[3];
        assert!((s-0.173648).abs()<1e-5 && (c-0.984808).abs()<1e-5);
        assert_eq!([course,glide],[-0.5,0.5]);
        assert_eq!(panel_values(&f,0.0)[3],[s,c,course,glide]);
        assert_eq!(panel_values(&f,5.4)[1][2],0.0);
        f.approach.flare = true;
        assert_eq!(panel_values(&f,14.5)[3],[0.0;4]);
        f.approach.flare = false;
        f.approach.distance = 0.0;
        assert_eq!(panel_values(&f,14.5)[3],[0.0;4]);
    }

    #[test]
    fn lower_page_follows_the_brake_mix_and_retains_roll_authority() {
        let mut frame = Frame::default();
        let jet = &mut frame.player;
        jet.kind = JetKind::F22;
        jet.on_ground = false;
        jet.surfaces.aileron = [0.5,-0.25];
        jet.surfaces.tail = [-0.125,0.25];
        jet.surfaces.gear = 0.0;
        jet.surfaces.brake = 1.0;
        assert_eq!(panel_values(&frame,0.0)[2],[-0.25,-1.0,-0.125,0.25]);
        frame.player.surfaces.gear = 1.0;
        assert_eq!(panel_values(&frame,0.0)[2],[0.5,-0.25,-0.125,0.25]);
        frame.player.surfaces.gear = 0.0;
        frame.player.on_ground = true;
        assert_eq!(panel_values(&frame,0.0)[2],[0.5,-0.25,-0.125,0.25]);
    }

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
    fn tapes_use_angle_of_attack_and_world_climb() {
        let mut jet = JetFrame { alpha: deg(11.5), vel: v3(150.0,-5.08,300.0), ..Default::default() };
        for target in [12.0,14.0] {
            jet.dials.gauge = 0.6 + (11.5-target)*0.02;
            let [alpha,climb,centre,_] = tape_values(&jet);
            assert_eq!(alpha,11.5);
            assert_eq!(climb,-1000.0);
            assert!((centre-target).abs()<1e-4);
        }
    }

    #[test]
    fn wheel_handle_follows_the_sloping_gate() {
        let part = Part { name: "undercarriage_handle".into(), parent: None, rest: Affine::IDENTITY,
            hinge: None, second_hinge: None, middle: V3::ZERO };
        let mut jet = JetFrame { kind: JetKind::F22, ..Default::default() };
        use guns_core::frame::GearIndication::*;
        for (status,leg,handle,light) in [(Up,0.,0.,0.),(Lowering,0.,1.,-1.),
            (Lowering,0.5,1.,-1.),(Raising,0.5,0.,-1.),(Down,1.,1.,1.),(Raising,1.,0.,-1.)] {
            jet.surfaces.gear = leg;
            jet.surfaces.gear_indication = Some(status);
            let pos = moved(&part,&jet,0.0).origin;
            assert!((pos - v3(0.0,-0.05766,-0.0434)*handle).length() < 1e-7);
            assert_eq!(tape_values(&jet)[3],light);
        }
        jet.running = 0.0;
        assert_eq!(tape_values(&jet)[3],0.0);
    }

    #[test]
    fn full_throttle_pushes_the_lever_forward() {
        // As the model says it: about +X in glTF axes, positive forward, which the mirror reverses.
        let hinge = Some(Hinge { axis: -V3::RIGHT, min: -0.16, max: 0.17 });
        let part = Part { name: "throttle".into(), parent: None, rest: Affine::IDENTITY, hinge, second_hinge: None, middle: V3::ZERO };
        let grip = |throttle| moved(&part, &JetFrame { throttle, ..Default::default() }, 0.0).point(v3(0.0, 0.1, 0.0)).z;
        assert!(grip(2.0) > 0.01 && grip(0.0) < -0.01 && grip(1.0).abs() < 1e-12);
    }
}
