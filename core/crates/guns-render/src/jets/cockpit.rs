//! The cockpit around the pilot's eye.
//!
//! It is drawn at the same scale and in the same depth buffer as the world, but in a part of that
//! buffer kept for it, so nothing outside can poke through and nothing inside is cut off for being
//! too close.

use crate::affine::Affine;
use crate::camera::Mat4;
use crate::gpu::{Gpu, InAir};
use crate::jets::dials;
use crate::jets::hangar::{Shape, Texture};
use crate::jets::motion::Mover;
use crate::jets::pipelines::Pipelines;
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
    pub solid: InAir<wgpu::RenderPipeline>,
    /// For where this same cockpit is drawn again at the size of the display, on machines without power to spare.
    pub under: Option<InAir<wgpu::RenderPipeline>>,
    damping: dials::Damping,
}

/// Nearest thing in the cockpit that is drawn, metres. The camera's own limit is for the world.
const NEAR: f32 = 0.02;

/// Whose cockpit is drawn at the size of the display.
pub(super) fn has_deck(kind: JetKind) -> bool {
    matches!(kind, JetKind::F22 | JetKind::Swift)
}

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
    pub fn load(gpu: &Gpu, pipelines: &Pipelines, sheen: &wgpu::Sampler, kind: JetKind, files: &CockpitFiles<'_>) -> Result<Cockpit, ModelError> {
        let skin = Texture::new(gpu, files.detail, 0)?.skin(gpu, &pipelines.skin_layout, sheen, files.color, kind == JetKind::Swift)?;
        let under = (gpu.quality.detail == 0 && has_deck(kind)).then(|| InAir::open(|thick| pipelines.cockpit_under(gpu, kind, thick)));
        Ok(Cockpit { shape: Shape::load(gpu, "cockpit", files.model)?, skin, solid: InAir::open(|thick| pipelines.cockpit(gpu, kind, thick)), under, damping: dials::Damping::default() })
    }

    /// Every part in cockpit axes, which are body axes with the origin at the eye.
    pub fn pose(&self, jet: &JetFrame, variation: f64) -> Vec<Affine> {
        let parts = &self.shape.model.parts;
        let stick = parts.iter().find(|p| p.name == "stick").map(|p| (p.rest, moved(p, jet, variation)));
        let throttle = parts.iter().find(|p| p.name == "throttle").map(|p| (p.rest, moved(p, jet, variation)));
        let loc = |name: &str| self.shape.model.locator(name);
        compose(parts, |i| {
            let p = &parts[i];
            if jet.kind == JetKind::F15EX {
                if p.name == "forearm_stick"
                    && let (Some((rest, mv)), Some(elbow), Some(wrist)) = (stick, loc("loc_elbow_right"), loc("loc_wrist_stick"))
                {
                    return track_forearm(elbow, wrist, rest, mv);
                }
                if p.name == "forearm_throttle"
                    && let (Some((rest, mv)), Some(elbow), Some(wrist)) = (throttle, loc("loc_elbow_left"), loc("loc_wrist_throttle"))
                {
                    return track_forearm(elbow, wrist, rest, mv);
                }
            }
            moved(p, jet, variation)
        })
    }

    /// Like [`Self::pose`], with gentle needle inertia across real-time frames.
    pub fn pose_damped(&mut self, jet: &JetFrame, variation: f64, time: f64) -> Vec<Affine> {
        if !matches!(jet.kind, JetKind::Heron | JetKind::Gunship | JetKind::Swift | JetKind::Cub) {
            return self.pose(jet, variation);
        }
        let dt = self.damping.begin(jet, time);
        let parts = &self.shape.model.parts;
        let local: Vec<Affine> = parts
            .iter()
            .map(|p| self.damping.pose_part(&p.name, jet, variation, dt).unwrap_or(Affine::IDENTITY))
            .collect();
        compose(parts, |i| local[i])
    }
}

impl Jets {
    /// The cockpit, the canopy over it, and the shadows both throw inside. False if the models are
    /// not there, and the view is then of the world alone.
    pub(super) fn place_cockpit(&mut self, view: &View<'_>, frame: &Frame, variation: f64) -> bool {
        let jet = &frame.player;
        let Some(aircraft) = self.hangar.find(jet.kind) else { return false };
        let Some(cockpit) = self.cockpits.iter_mut().find(|c| c.0 == jet.kind).map(|c| &mut c.1) else { return false };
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
        let mut inside = cockpit.pose_damped(jet, variation, view.time);
        if jet.kind == JetKind::Gunship {
            let front = jet.att.unrotate(view.camera.eye - jet.pos).z > 2.4;
            for (part, pose) in cockpit.shape.model.parts.iter().zip(&mut inside) {
                if (front && part.name == "helmet") || (!front && part.name == "rear_head") {
                    *pose = Affine::HIDDEN;
                }
            }
        }
        let mut add = |pose: Vec<Affine>| self.parts.add(pose.iter().map(Affine::rows));
        let (Some(cockpit_parts), Some(canopy_parts), Some(shade_parts)) = (add(inside), add(shell(0)), add(shell(1))) else { return false };
        // The glass comes within a hand of the pilot's head, so it is drawn like the cockpit.
        let clip = close_up(&view.clip);
        let [instruments,readings,air,mut approach] = panel_values(frame,variation);
        if jet.kind == JetKind::Gunship {
            let aspect = view.size.0 as f32 / view.size.1.max(1) as f32;
            approach[3] = ((1.35 - aspect) / 0.45).clamp(0.0, 1.0);
        }
        // Bush plane uses natural window light & self-shadows by day, plus warm amber dial post-lighting at dusk/night when powered.
        // Attack helicopter uses the same slot to carry short flickering chin-gun muzzle flash light into the cockpit.
        let cockpit_glow = if jet.kind == JetKind::Cub && jet.running >= 0.05 {
            (0.34 * guns_core::math::smoothstep(view.sun.y, 0.14, -0.02)) as f32
        } else if jet.kind == JetKind::Gunship {
            jet.surfaces.rotors.flash.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let outdoors = if jet.kind == JetKind::Cub { 0.85 } else { 0.86 };
        let extra_w = match jet.kind {
            JetKind::Swift => 7.0,
            JetKind::Cub => 8.0,
            JetKind::Gunship => {
                let lb = helo_fuel_lb(jet);
                if lb < 0.0 { -1.0 } else { (lb / GUNSHIP_FUEL_LB).clamp(0.0, 1.0) }
            }
            _ => 0.0,
        };
        let panel_extra = [jet.pos.x as f32, jet.pos.z as f32, jet.ammo as f32, extra_w];
        let row = |place: &Affine, sun: &SunView, first_part: u32| JetUniforms {
            clip: place.projected(&clip),
            world: place.rows(),
            sun_view: sun.square.rows(),
            sun_rect: SunMap::rect(0),
            flame: [[0.0; 4]; 2],
            exhaust: [0.0, 0.0, 0.0, cockpit_glow],
            glass: glass(jet.kind),
            coat: [0.0; 4],
            up: vec4(place.y),
            first_part,
            lift: self.sun_map.lift(0, sun),
            outdoors,
            paint_light: panel_extra,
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

/// Main rotor 100 % speed for the rescue helicopter, rad/s (guns-flight/src/helo/data.rs).
pub const HERON_OMEGA: f32 = 27.0;
/// Main rotor 100 % speed for the attack helicopter, rad/s (289 rpm, guns-flight/src/helo/data.rs).
pub const GUNSHIP_OMEGA: f32 = 289.0 * core::f32::consts::PI / 30.0;
/// Full main tank capacity, lb (guns-flight/src/helo/data.rs).
pub const HERON_FUEL_LB: f32 = 2_340.0;
pub const GUNSHIP_FUEL_LB: f32 = 1_984.0;

/// Whether a helicopter's instrument bus has power (engines running, airborne on battery, or rotor spinning).
pub fn helo_powered(jet: &JetFrame) -> bool {
    jet.running >= 0.05 || !jet.on_ground || jet.surfaces.rotors.spin[0] > 2.0
}

/// Which engines are out on a twin-engine helicopter. Leaves default fixtures with no `dials` populated running.
pub fn helo_engines_out(jet: &JetFrame) -> [bool; 2] {
    [0, 1].map(|k| {
        jet.surfaces.engines_out[k]
            || (jet.dials.rpm[k] < 0.1 && (jet.dials.rpm[1 - k] >= 0.1 || jet.running < 0.05))
    })
}

/// Fuel quantity in pounds for a helicopter, or `-1.0` when unmetered by the caller.
pub fn helo_fuel_lb(jet: &JetFrame) -> f32 {
    if jet.dials.fuel < 0.0 {
        return -1.0;
    }
    if jet.dials.fuel == 0.0
        && jet.dials.rpm == [0.0, 0.0]
        && jet.surfaces.engines_out == [false, false]
        && jet.running >= 0.05
        && jet.power > 0.01
    {
        return -1.0;
    }
    jet.dials.fuel.max(0.0)
}

/// Rotor speed percentage (0..130 %) for the attack helicopter.
pub fn gunship_nr_pct(jet: &JetFrame) -> f32 {
    if !helo_powered(jet) && jet.surfaces.rotors.spin[0] <= 0.1 {
        return 0.0;
    }
    if jet.surfaces.rotors.spin[0] > 0.1 {
        ((jet.surfaces.rotors.spin[0] / GUNSHIP_OMEGA) * 100.0).clamp(0.0, 130.0)
    } else {
        (100.0 * jet.running).clamp(0.0, 130.0)
    }
}

/// Per-engine torque and gas generator speed `[trq1, trq2, ng1, ng2]` for twin-engine helicopters.
pub fn helo_engine_split(jet: &JetFrame) -> [f32; 4] {
    if !helo_powered(jet) {
        return [0.0; 4];
    }
    let [out1, out2] = helo_engines_out(jet);
    let total = jet.power.clamp(0.0, 1.4) as f32;
    let ng = |k: usize, trq: f32| {
        if jet.dials.rpm[k] > 0.05 { jet.dials.rpm[k].clamp(0.0, 1.15) } else { (0.62 + 0.36 * trq.clamp(0.0, 1.1)).clamp(0.0, 1.10) }
    };
    match (out1, out2) {
        (false, false) => [total, total, ng(0, total), ng(1, total)],
        (true, false) => {
            let load = (total * 1.5).min(1.30);
            [0.0, load, 0.0, ng(1, load)]
        }
        (false, true) => {
            let load = (total * 1.5).min(1.30);
            [load, 0.0, ng(0, load), 0.0]
        }
        (true, true) => [0.0; 4],
    }
}

/// Rescue helicopter 6-lamp eyebrow annunciator bitmask:
/// bit 0 WARN, bit 1 CAUT, bit 2 ENG 1, bit 3 ENG 2, bit 4 RPM, bit 5 FIRE.
pub fn heron_eyebrow_lamps(jet: &JetFrame) -> u32 {
    if !helo_powered(jet) {
        return 0;
    }
    let [out1, out2] = helo_engines_out(jet);
    let nr = (jet.surfaces.rotors.spin[0] / HERON_OMEGA).clamp(0.0, 1.5);
    let rpm_fault = !(0.95..=1.05).contains(&nr);
    let fire = jet.fire > 0.05;
    let fuel_lb = helo_fuel_lb(jet);
    let fuel_low = (0.0..400.0).contains(&fuel_lb);
    let trq_high = jet.power > 1.10;
    let warn = out1 || out2 || rpm_fault || fire;
    let caut = warn || fuel_low || trq_high;
    u32::from(warn)
        | (u32::from(caut) << 1)
        | (u32::from(out1) << 2)
        | (u32::from(out2) << 3)
        | (u32::from(rpm_fault) << 4)
        | (u32::from(fire) << 5)
}

/// Rescue helicopter 24-capsule Caution/Advisory Panel (4 cols x 6 rows) bitmask.
pub fn heron_cap_lamps(jet: &JetFrame) -> u32 {
    if !helo_powered(jet) {
        return 0;
    }
    let [out1, out2] = helo_engines_out(jet);
    let nr = (jet.surfaces.rotors.spin[0] / HERON_OMEGA).clamp(0.0, 1.5);
    let rotor_ok = nr >= 0.50;
    let any_gen = !out1 || !out2;
    let fuel_lb = helo_fuel_lb(jet);
    let fuel_low = (0.0..400.0).contains(&fuel_lb);
    let has_fuel = fuel_lb != 0.0;
    let doors_open = jet.surfaces.rotors.doors[0] > 0.05 || jet.surfaces.rotors.doors[1] > 0.05;
    let bits: [bool; 24] = [
        fuel_low,                                                        // 0  FUEL LOW
        out1 && out2,                                                    // 1  OIL PRESS
        jet.power > 1.15,                                                // 2  XMSN TEMP
        out1,                                                            // 3  GEN 1 (out)
        out2,                                                            // 4  GEN 2 (out)
        !out1 && rotor_ok,                                               // 5  HYD 1 OK
        !out2 && rotor_ok,                                               // 6  HYD 2 OK
        has_fuel && any_gen,                                             // 7  BOOST ON
        false,                                                           // 8  ANTI ICE
        any_gen,                                                         // 9  PITOT HT
        jet.running > 0.05 && jet.running < 0.95,                        // 10 APU ON
        jet.surfaces.rotors.sas && any_gen,                              // 11 SAS 1 ON
        jet.surfaces.rotors.sas && any_gen,                              // 12 SAS 2 ON
        jet.surfaces.rotors.sas && any_gen,                              // 13 TRIM ON
        jet.surfaces.rotors.hoist_armed,                                 // 14 HOIST ARM
        jet.on_ground && jet.surfaces.brake > 0.5,                       // 15 PARK BRK
        out1,                                                            // 16 ENG 1
        out2,                                                            // 17 ENG 2
        !jet.on_ground && jet.surfaces.rotors.spin[1] < 20.0,            // 18 TAIL RTR
        false,                                                           // 19 CHIP DET
        doors_open,                                                      // 20 CABIN DR
        jet.surfaces.rotors.rider.is_some(),                             // 21 CARGO HK
        any_gen,                                                         // 22 IFF
        out1 && out2,                                                    // 23 BATT LOW
    ];
    bits.iter().enumerate().fold(0u32, |m, (i, &on)| m | (u32::from(on) << i))
}

/// Attack helicopter 5-lamp eyebrow bitmask:
/// bit 0 MASTER WARN, bit 1 MASTER CAUT, bit 2 ENG 1 FIRE, bit 3 APU FIRE, bit 4 ENG 2 FIRE.
pub fn gunship_eyebrow_lamps(jet: &JetFrame) -> u32 {
    if !helo_powered(jet) {
        return 0;
    }
    let [out1, out2] = helo_engines_out(jet);
    let nr = gunship_nr_pct(jet);
    let rpm_fault = !(95.0..=105.0).contains(&nr);
    let fire = jet.fire > 0.05;
    let fuel_lb = helo_fuel_lb(jet);
    let fuel_low = (0.0..350.0).contains(&fuel_lb);
    let trq_high = jet.power > 1.00;
    let warn = out1 || out2 || rpm_fault || fire;
    let caut = warn || fuel_low || trq_high;
    u32::from(warn)
        | (u32::from(caut) << 1)
        | (u32::from(fire && (out1 || !out2)) << 2)
        | (u32::from(fire && out2) << 4)
}

/// Trainer gear lights (0 or 1) and 12-lamp caution bitmask (row-major:
/// MASTER, OIL L, OIL R, GEN L, GEN R, HYD U, HYD F, FUEL LO, CANOPY, ANTI ICE, XFEED, STAB AUG).
pub fn swift_lamps(jet: &JetFrame) -> (f32, u32) {
    let powered = jet.running >= 0.05 || !jet.on_ground || jet.dials.rpm[0] >= 0.1 || jet.dials.rpm[1] >= 0.1;
    if !powered {
        return (0.0, 0);
    }
    let gear = if jet.surfaces.gear >= 0.99 { 1.0 } else { 0.0 };
    let out1 = jet.surfaces.engines_out[0] || (jet.dials.rpm[0] < 0.25 && (jet.dials.rpm[1] >= 0.25 || jet.running < 0.05));
    let out2 = jet.surfaces.engines_out[1] || (jet.dials.rpm[1] < 0.25 && (jet.dials.rpm[0] >= 0.25 || jet.running < 0.05));
    let fuel_low = (0.0..400.0).contains(&jet.dials.fuel) && (jet.dials.fuel > 0.0 || out1 || out2 || !jet.on_ground);
    let mut mask = (u32::from(out1) << 1)
        | (u32::from(out2) << 2)
        | (u32::from(out1) << 3)
        | (u32::from(out2) << 4)
        | (u32::from(out1) << 5)
        | (u32::from(out2) << 6)
        | (u32::from(fuel_low) << 7);
    if mask != 0 {
        mask |= 1;
    }
    (gear, mask)
}

/// Mirror of the WGSL screen attitude-horizon transform: `(rx, h)` where `h < 0` is sky and `h > 0` is ground.
#[cfg(test)]
pub fn horizon_sample(x: f64, y: f64, pitch: f64, bank: f64, pitch_scale: f64) -> (f64, f64) {
    let (sb, cb) = guns_core::math::sin_cos(bank);
    let rx = x * cb - y * sb;
    let ry = x * sb + y * cb;
    (rx, ry - pitch * pitch_scale)
}

// The approach indexer uses 0.6 for on-speed and 0.02 per degree
// (guns-app flight frame). Keep the approach band in register with it
// for either wing model. Vertical speed is in world axes, even in a bank.
fn tape_values(jet: &JetFrame) -> [f32;4] {
    if matches!(jet.kind, JetKind::Heron | JetKind::Gunship) {
        return helo_engine_split(jet);
    }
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
    match jet.kind {
        JetKind::Heron => [
            helo_fuel_lb(jet),
            if helo_powered(jet) { 1.0 } else { 0.0 },
            heron_eyebrow_lamps(jet) as f32,
            heron_cap_lamps(jet) as f32,
        ],
        JetKind::Gunship => [
            helo_fuel_lb(jet),
            if helo_powered(jet) { 1.0 } else { 0.0 },
            jet.fire,
            gunship_eyebrow_lamps(jet) as f32,
        ],
        JetKind::Swift => {
            let (gear, caution) = swift_lamps(jet);
            let powered = jet.running >= 0.05 || !jet.on_ground || jet.dials.rpm[0] >= 0.1 || jet.dials.rpm[1] >= 0.1;
            [jet.dials.fuel, if powered { 1.0 } else { 0.0 }, gear, caution as f32]
        }
        JetKind::Cub => [jet.dials.fuel, if jet.running >= 0.05 { 1.0 } else { 0.0 }, 0.0, 0.0],
        _ => {
            let warn = if jet.surfaces.engines_out[0] || jet.surfaces.engines_out[1] {
                frame.start.warnings.max(1.0)
            } else {
                frame.start.warnings
            };
            [jet.dials.fuel, jet.running, jet.burner, warn]
        }
    }
}

fn panel_values(frame: &Frame, variation: f64) -> [[f32;4];4] {
    let jet = &frame.player;
    if jet.kind == JetKind::Gunship {
        let (heading, pitch, bank) = jet.att.heading_pitch_bank();
        let magnetic = (to_deg(heading) - variation).rem_euclid(360.0);
        return [
            [jet.power as f32, pitch as f32, bank as f32, 5.0],
            [to_kt(jet.cas) as f32, to_ft(jet.agl.max(0.0)) as f32, deg(magnetic) as f32, gunship_nr_pct(jet)],
            [jet.pos.x as f32, jet.pos.z as f32, (to_ft(jet.vel.y) * 60.0) as f32, jet.throttle as f32],
            [jet.vel.x as f32, jet.vel.z as f32, to_ft(jet.pos.y) as f32, 0.0],
        ];
    }
    if jet.kind == JetKind::Heron {
        let (heading, pitch, bank) = jet.att.heading_pitch_bank();
        let magnetic = (to_deg(heading) - variation).rem_euclid(360.0);
        let rotor_pct = (jet.surfaces.rotors.spin[0] / HERON_OMEGA).clamp(0.0, 1.3);
        let climb_fpm = (to_ft(jet.vel.y) * 60.0) as f32;
        let fuel_lb = helo_fuel_lb(jet);
        let fuel_frac = if fuel_lb < 0.0 { -1.0 } else { (fuel_lb / HERON_FUEL_LB).clamp(0.0, 1.0) };
        return [
            [jet.power as f32, pitch as f32, bank as f32, 6.0],
            [to_kt(jet.cas) as f32, to_ft(jet.agl.max(0.0)) as f32, deg(magnetic) as f32, to_ft(jet.pos.y) as f32],
            [jet.pos.x as f32, jet.pos.z as f32, rotor_pct, climb_fpm],
            [jet.vel.x as f32, jet.vel.z as f32, jet.throttle as f32, fuel_frac],
        ];
    }
    let nose = jet.att.forward().heading();
    let magnetic = (to_deg(nose)-variation).rem_euclid(360.0);
    let instruments = if jet.kind == JetKind::F15EX {
        // Keep electrical power separate from spool speed. A failed start
        // cuts the displays immediately while the engine still winds down.
        let parked_cold = frame.start.step == guns_core::frame::StartStep::None && jet.running < 0.05 && jet.on_ground;
        if !frame.start.step.displays_powered() || parked_cold {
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
    let extra = [jet.pos.x as f32, jet.pos.z as f32, jet.ammo as f32, 0.0];
    let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(name), usage: wgpu::BufferUsages::UNIFORM, contents: bytemuck::cast_slice(&[data,readings,air,up,approach,tape_values(jet),systems(frame),extra]),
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
        return dials::moved(&part.name, jet, variation).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Swift {
        return dials::in_the_trainer(&part.name, jet, variation).unwrap_or(Affine::IDENTITY);
    }
    if jet.kind == JetKind::Cub {
        return dials::in_the_cub(&part.name, jet, variation).unwrap_or(Affine::IDENTITY);
    }
    let s = &jet.surfaces;
    match part.name.as_str() {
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

/// Keep a sleeved forearm anchored at its elbow while tracking the moving wrist of a control hand.
fn track_forearm(elbow: V3, wrist: V3, control_rest: Affine, control_move: Affine) -> Affine {
    let v0 = wrist - elbow;
    let moved_wrist = control_rest.of(&control_move).point(control_rest.undone().point(wrist));
    let v1 = moved_wrist - elbow;
    let (l0, l1) = (v0.length(), v1.length());
    if l0 < 1e-6 || l1 < 1e-6 {
        return Affine::IDENTITY;
    }
    let axis = v0.cross(v1);
    let rot = if axis.length() > 1e-9 { Affine::about(axis.unit(), v0.angle_to(v1)) } else { Affine::IDENTITY };
    let stretch = l1 / l0;
    Affine { x: rot.x * stretch, y: rot.y * stretch, z: rot.z * stretch, origin: V3::ZERO }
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

    #[test]
    fn heron_panel_values_supply_live_flight_and_rotor_data() {
        let mut frame = Frame::default();
        frame.player.kind = JetKind::Heron;
        frame.player.power = 0.72;
        frame.player.cas = 45.0;
        frame.player.agl = 30.48;
        frame.player.surfaces.rotors.spin[0] = 27.0;
        let [inst, read, air, _] = panel_values(&frame, 0.0);
        assert_eq!(inst[3], 6.0);
        assert!((inst[0] - 0.72).abs() < 1e-5);
        assert!((read[1] - 100.0).abs() < 0.2);
        assert!((air[2] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn forearms_stay_joined_to_elbows_and_moving_wrists() {
        let model = crate::models::Model::read(include_bytes!("../../../../assets/models/cockpit.glb")).unwrap();
        let part = |name| model.parts.iter().find(|p| p.name == name).unwrap();
        for (elbow_name, wrist_name, ctrl_name, jet) in [
            ("loc_elbow_right", "loc_wrist_stick", "stick", JetFrame {
                surfaces: guns_core::frame::Surfaces { tail: [1.0, 1.0], aileron: [1.0, -1.0], ..Default::default() },
                ..Default::default()
            }),
            ("loc_elbow_left", "loc_wrist_throttle", "throttle", JetFrame { throttle: 2.0, ..Default::default() }),
            ("loc_elbow_left", "loc_wrist_throttle", "throttle", JetFrame { throttle: 0.0, ..Default::default() }),
        ] {
            let elbow = model.locator(elbow_name).unwrap();
            let wrist = model.locator(wrist_name).unwrap();
            let ctrl = part(ctrl_name);
            let mv = moved(ctrl, &jet, 0.0);
            let arm = track_forearm(elbow, wrist, ctrl.rest, mv);
            assert!(arm.point(V3::ZERO).length() < 1e-9, "elbow moved");
            let expected_wrist = ctrl.rest.of(&mv).point(ctrl.rest.undone().point(wrist));
            let actual_wrist = elbow + arm.point(wrist - elbow);
            assert!((actual_wrist - expected_wrist).length() < 1e-6, "wrist detached for {ctrl_name}");
        }
    }

    #[test]
    fn screen_horizons_roll_and_pitch_match_the_outside_world() {
        // Right wing down (+30 deg bank): right side of screen (+x) must show ground (h > 0), left (-x) sky (h < 0).
        let (_, h_right) = horizon_sample(0.4, 0.0, 0.0, deg(30.0), 1.35);
        let (_, h_left) = horizon_sample(-0.4, 0.0, 0.0, deg(30.0), 1.35);
        assert!(h_right > 0.15 && h_left < -0.15, "right bank wrong: r={h_right} l={h_left}");
        // Left wing down (-45 deg bank): left side (-x) ground (h > 0), right (+x) sky (h < 0).
        let (_, h_right) = horizon_sample(0.4, 0.0, 0.0, deg(-45.0), 1.35);
        let (_, h_left) = horizon_sample(-0.4, 0.0, 0.0, deg(-45.0), 1.35);
        assert!(h_left > 0.25 && h_right < -0.25, "left bank wrong: r={h_right} l={h_left}");
        // Nose up (+15 deg pitch): centre shows sky (h < 0). Nose down (-15 deg): centre shows ground (h > 0).
        assert!(horizon_sample(0.0, 0.0, deg(15.0), 0.0, 1.35).1 < -0.2);
        assert!(horizon_sample(0.0, 0.0, deg(-15.0), 0.0, 1.35).1 > 0.2);
    }

    #[test]
    fn heron_eyebrow_and_cap_lamps_follow_real_faults_and_go_dark_when_off() {
        let mut jet = JetFrame {
            kind: JetKind::Heron,
            power: 0.70,
            running: 1.0,
            dials: guns_core::frame::Dials { rpm: [0.85, 0.85], fuel: 1800.0, ..Default::default() },
            ..Default::default()
        };
        jet.surfaces.rotors.spin = [HERON_OMEGA, 124.6];
        jet.surfaces.rotors.sas = true;
        // Normal flight: ALL 6 eyebrow lamps dark!
        assert_eq!(heron_eyebrow_lamps(&jet), 0);
        let cap = heron_cap_lamps(&jet);
        // HYD 1 OK (5), HYD 2 OK (6), BOOST ON (7), PITOT HT (9), SAS 1/2/TRIM (11..13), IFF (22) lit;
        // APU ON (10), HOIST ARM (14), PARK BRK (15), FUEL LOW (0), ENG 1/2 (16,17) all dark.
        assert_ne!(cap & (1 << 5), 0);
        assert_ne!(cap & (1 << 6), 0);
        assert_eq!(cap & (1 << 0), 0);
        assert_eq!(cap & (1 << 10), 0);
        assert_eq!(cap & (1 << 14), 0);
        // Engine 1 out: ENG 1 (bit 2), WARN (0), CAUT (1) light; ENG 2, RPM, FIRE stay dark;
        // GEN 1 (3) and ENG 1 (16) light on CAP; HYD 1 OK (5) goes out while HYD 2 OK (6) stays green.
        jet.surfaces.engines_out[0] = true;
        jet.dials.rpm[0] = 0.0;
        assert_eq!(heron_eyebrow_lamps(&jet), (1 << 0) | (1 << 1) | (1 << 2));
        let cap1 = heron_cap_lamps(&jet);
        assert_eq!(cap1 & (1 << 5), 0, "HYD 1 OK must go out with ENG 1");
        assert_ne!(cap1 & (1 << 6), 0, "HYD 2 OK stays lit while ENG 2 and rotor run");
        assert_ne!(cap1 & (1 << 3), 0, "GEN 1 must warn when ENG 1 is out");
        assert_ne!(cap1 & (1 << 16), 0, "ENG 1 CAP lamp must light");
        // Low rotor RPM lights RPM (bit 4) + WARN + CAUT; stopped rotor drops both HYD 1 OK & HYD 2 OK.
        jet.surfaces.engines_out = [false, false];
        jet.dials.rpm = [0.85, 0.85];
        jet.surfaces.rotors.spin[0] = 0.85 * HERON_OMEGA;
        assert_eq!(heron_eyebrow_lamps(&jet), (1 << 0) | (1 << 1) | (1 << 4));
        jet.surfaces.rotors.spin[0] = 0.20 * HERON_OMEGA;
        assert_eq!(heron_cap_lamps(&jet) & ((1 << 5) | (1 << 6)), 0);
        // Fire lights FIRE (bit 5) + WARN + CAUT.
        jet.surfaces.rotors.spin[0] = HERON_OMEGA;
        jet.fire = 0.6;
        assert_eq!(heron_eyebrow_lamps(&jet), (1 << 0) | (1 << 1) | (1 << 5));
        // Switched off on the ground: every lamp dark.
        let off = JetFrame { kind: JetKind::Heron, on_ground: true, running: 0.0, ..Default::default() };
        assert_eq!(heron_eyebrow_lamps(&off), 0);
        assert_eq!(heron_cap_lamps(&off), 0);
    }

    #[test]
    fn gunship_nr_engine_split_and_eyebrow_lamps_tell_the_truth() {
        let mut jet = JetFrame {
            kind: JetKind::Gunship,
            power: 0.68,
            running: 1.0,
            dials: guns_core::frame::Dials { rpm: [0.86, 0.86], fuel: 1500.0, ..Default::default() },
            ..Default::default()
        };
        jet.surfaces.rotors.spin[0] = GUNSHIP_OMEGA;
        assert!((gunship_nr_pct(&jet) - 100.0).abs() < 0.1);
        assert_eq!(gunship_eyebrow_lamps(&jet), 0);
        let [t1, t2, n1, n2] = helo_engine_split(&jet);
        assert!((t1 - 0.68).abs() < 1e-4 && (t2 - 0.68).abs() < 1e-4 && n1 > 0.8 && n2 > 0.8);
        // Engine 1 out + low fuel: ENG 1 torque & Ng drop to 0, WARN & CAUT light.
        jet.surfaces.engines_out[0] = true;
        jet.dials.rpm[0] = 0.0;
        jet.dials.fuel = 250.0;
        let [t1, t2, n1, n2] = helo_engine_split(&jet);
        assert_eq!(t1, 0.0);
        assert_eq!(n1, 0.0);
        assert!(t2 > 0.9 && n2 > 0.8);
        assert_eq!(gunship_eyebrow_lamps(&jet), 0b00011);
        // Switched off on ground: all dark.
        let off = JetFrame { kind: JetKind::Gunship, on_ground: true, running: 0.0, ..Default::default() };
        assert_eq!(gunship_eyebrow_lamps(&off), 0);
        assert_eq!(gunship_nr_pct(&off), 0.0);
    }

    #[test]
    fn swift_lamps_follow_gear_engines_and_fuel() {
        let mut jet = JetFrame {
            kind: JetKind::Swift,
            running: 1.0,
            dials: guns_core::frame::Dials { rpm: [0.88, 0.88], fuel: 2200.0, ..Default::default() },
            ..Default::default()
        };
        assert_eq!(swift_lamps(&jet), (0.0, 0));
        jet.surfaces.gear = 1.0;
        assert_eq!(swift_lamps(&jet), (1.0, 0));
        jet.surfaces.engines_out[0] = true;
        jet.dials.rpm[0] = 0.0;
        jet.dials.fuel = 300.0;
        let (_, mask) = swift_lamps(&jet);
        assert_ne!(mask & 1, 0, "MASTER");
        assert_ne!(mask & (1 << 1), 0, "OIL L");
        assert_ne!(mask & (1 << 3), 0, "GEN L");
        assert_ne!(mask & (1 << 5), 0, "HYD U");
        assert_ne!(mask & (1 << 7), 0, "FUEL LO");
        assert_eq!(mask & (1 << 2), 0, "OIL R stays off");
        let off = JetFrame { kind: JetKind::Swift, on_ground: true, running: 0.0, ..Default::default() };
        assert_eq!(swift_lamps(&off), (0.0, 0));
    }

    /// What is painted on the face of the trainer's panel, by the place where the shader looks for its lamps.
    fn swift_panel() -> Vec<([f32; 2], [u8; 3])> {
        let model = crate::models::Model::read(include_bytes!("../../../../assets/models/swift_cockpit.glb")).unwrap();
        let pic = crate::models::textures::Picture::read(include_bytes!("../../../../assets/models/swift_cockpit_color.webp")).unwrap();
        let (wide, high) = (pic.width as f32, (pic.texels.len() / pic.width as usize) as f32);
        let mut seen = Vec::new();
        for face in model.indices[model.solid.start as usize..model.solid.end as usize].as_chunks::<3>().0 {
            let at = face.map(|i| model.places[i as usize].pos);
            if !at.iter().all(|p| (-0.13917 * p[1] + 0.99027 * p[2] - 0.6212).abs() < 0.002) { continue; }
            let px = at.map(|p| [530.0 + 1700.0 * p[0], -374.85 - 1716.74 * p[1]]);
            let uv = face.map(|i| model.looks[i as usize].uv.map(|v| f32::from(v) / 65535.0));
            let long = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
            let steps = (long(px[0], px[1]).max(long(px[0], px[2])).max(long(px[1], px[2])).ceil() as usize).max(1);
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let (s, r) = (i as f32 / steps as f32, j as f32 / steps as f32);
                    let mix = |c: [[f32; 2]; 3], k: usize| c[0][k] * (1.0 - s - r) + c[1][k] * s + c[2][k] * r;
                    let (x, y) = ((mix(uv, 0) * wide) as usize, (mix(uv, 1) * high) as usize);
                    let p = pic.texels[y.min(high as usize - 1) * pic.width as usize + x.min(wide as usize - 1)];
                    seen.push(([mix(px, 0), mix(px, 1)], [p[0], p[1], p[2]]));
                }
            }
        }
        seen
    }

    #[test]
    fn the_trainers_lamps_are_painted_where_the_shader_lights_them() {
        let panel = swift_panel();
        // The three circles of the landing gear, and nothing green beside them in that corner of the panel.
        let green: Vec<_> = panel.iter().filter(|(at, p)| at[0] < 190.0 && at[1] > 350.0 && at[1] < 460.0 && p[1] > p[0].saturating_add(15) && p[1] > 40).collect();
        assert!(green.len() > 50, "expected painted green gear circles, found {}", green.len());
        assert!(green.iter().all(|(at, _)| (62.0..=129.0).contains(&at[0]) && (374.0..=437.0).contains(&at[1])));
        // Twelve dark capsules with their letters, two rows of six.
        for row in [499.0, 556.0] {
            for col in 0..6 {
                let middle = 98.0 + 146.2 * col as f32 + 66.0;
                let inside: Vec<_> = panel.iter().filter(|(at, _)| (at[0] - middle).abs() < 58.0 && (at[1] - row).abs() < 18.0).collect();
                let dark = inside.iter().filter(|(_, p)| p.iter().all(|&c| c < 45)).count();
                assert!(inside.len() > 1_000 && 2 * dark > inside.len(), "{row} {middle}: {dark} dark of {}", inside.len());
                assert!(inside.iter().any(|(_, p)| p[0] > 70), "{row} {middle}: no letters");
            }
        }
    }

    #[cfg(any(target_vendor = "apple", target_os = "linux"))]
    #[test]
    fn instrument_and_jet_shaders_parse_and_validate() {
        use wgpu::naga::{front::wgsl, valid::{Capabilities, ValidationFlags, Validator}};
        let mats = crate::models::material_constants();
        let inst = include_str!("../shaders/instruments.wgsl");
        let check = |name: &str, parts: &[&str]| {
            let src = parts.concat();
            let module = wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}:\n{}", e.emit_to_string(&src)));
            Validator::new(ValidationFlags::all(), Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}:\n{}", e.emit_to_string(&src)));
        };
        check("sheet", &[&mats, inst, include_str!("../shaders/sheet.wgsl")]);
        check("jets", &[
            "const THICK: bool = false;\n",
            crate::FRAME_WGSL,
            crate::LIGHT_WGSL,
            include_str!("../shaders/near_air.wgsl"),
            include_str!("../shaders/shine.wgsl"),
            &mats,
            inst,
            include_str!("../shaders/jet.wgsl"),
            include_str!("../shaders/hud-optics.wgsl"),
            include_str!("../shaders/glass.wgsl"),
        ]);
    }

    #[test]
    fn cockpit_lamp_and_fire_handle_bounds_match_assets() {
        let px = |pic: &crate::models::textures::Picture, x: usize, y: usize| pic.texels[y * pic.width as usize + x];
        // Cub VHF radio digits sit inside x=394..758, y=1024..1116.
        let cub = &crate::models::textures::Picture::read(include_bytes!("../../../../assets/models/cub_color.webp")).unwrap();
        let amber = (1024..=1116).flat_map(|y| (394..=758).map(move |x| px(cub, x, y)))
            .filter(|p| p[0] > p[2].saturating_add(40) && p[0] > 80).count();
        assert!(amber > 500, "expected VHF amber digits inside box, found {amber}");
        // The rescue helicopter's lamps are told apart by where they stand: two bars of six, and a panel of four by six.
        let heron = crate::models::Model::read(include_bytes!("../../../../assets/models/heron_cockpit.glb")).unwrap();
        let (mut bars, mut panel) = ([[f32::MAX, f32::MIN]; 2], [[f32::MAX, f32::MIN]; 2]);
        let widen = |r: &mut [f32; 2], v: f32| *r = [r[0].min(v), r[1].max(v)];
        for p in &heron.places {
            let [x, y, z] = p.pos;
            if p.owner[1] == 6 {
                widen(&mut bars[usize::from(x > -0.6)], (x + if x > -0.6 { 0.1866 } else { 1.4466 }) / 0.06888);
            } else if p.owner[1] == 7 {
                widen(&mut panel[0], (x + 0.9618) / 0.1159);
                widen(&mut panel[1], (0.18656 - y - z) / 0.023099);
            }
        }
        for (span, many) in [(bars[0], 6.0), (bars[1], 6.0), (panel[0], 4.0), (panel[1], 6.0)] {
            assert!((0.0..0.06).contains(&span[0]) && (many - 0.06..many).contains(&span[1]), "{span:?} of {many}");
        }
    }
}
