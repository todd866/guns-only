//! From the engine's roof: a flock of firefighting drones — one that sees heat through smoke,
//! one that pulls a 40 m light hose up to where no ladder reaches, and a line of up to six
//! carrying 20-litre water bags that follow like geese, drop on command, and swing back to
//! refill by themselves.
//!
//! Every drone flies through [`guns_flight::quad::Quad`] with [`Spec::FIRE`] (1.1 m, 14 kg)
//! and reads controls through [`crate::quad::hands::Hands`]. The engine (or any parked truck
//! within 60 m of the fire) calls [`Flock::launch`].

pub mod hose;
pub mod line;
#[allow(clippy::disallowed_methods)] // overlay drawing only
pub mod page;
#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use crate::hands::Order;
use crate::land::Land;
use crate::quad::hands::Hands;
use guns_core::math::{atan2, lag, sin, sin_cos, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::quad::{Ask, Quad, Spec};
use guns_render::Camera;
use guns_render::guns_life::{Body, Puff, Shape};
use guns_render::models::living::fire_drones::HUBS;

use super::Blaze;
use hose::HoseBird;
use line::BagBird;

/// Parked trucks within this distance of the fire can launch drones from their roof, metres.
pub const LAUNCH_RANGE: f64 = 60.0;
/// Cold-weather flight endurance on one battery, seconds.
pub const BATTERY_COLD: f64 = 90.0;
/// Seconds a drone sulks on the roof after overheating in the flames.
pub const SULK_TIME: f64 = 10.0;
/// Radiant heat above which thermal stress builds, kW/m^2.
const HEAT_WARN: f64 = 3.2;
/// Cruise height above open ground for one-thumb / remote flight, metres.
const CRUISE_AGL: f64 = 5.4;
/// Clearance kept automatically above any shed roof ridge, metres.
const ROOF_CLEAR: f64 = 3.4;
/// Breadcrumb spacing along the leader's path, metres.
const TRAIL_STEP: f64 = 0.45;
/// Maximum breadcrumbs remembered (covers > 80 m of flight path).
const TRAIL_LEN: usize = 200;

/// Role tint for each drone's top canopy shell.
const TINT_SCOUT: [f32; 3] = [0.76, 0.78, 0.80];
const TINT_HOSE: [f32; 3] = [0.84, 0.56, 0.04];
const TINT_BAG: [f32; 3] = [0.68, 0.045, 0.032];

/// Which part of the flock the player is flying right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The lead heat-seeing scout with the line of six bag carriers following behind it.
    Line,
    /// The tethered hose drone pulling a 40 m light line from the truck.
    Hose,
}

/// What happened to a single airframe while flying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BirdState {
    /// Parked on its roof slot, motors off.
    Parked,
    /// Airborne and flying (under player hands or autonomous mission).
    Airborne,
    /// Flying back to its roof slot by itself (recalled, low battery, or overheated).
    Returning,
    /// Cooling off on the roof for [`SULK_TIME`] seconds after getting too close to flames.
    Sulking,
}

/// One 1.1 m firefighting quadcopter, built directly on [`Quad`] with [`Spec::FIRE`].
#[derive(Clone, Debug)]
pub struct Bird {
    pub quad: Quad,
    pub before: Quad,
    pub state: BirdState,
    /// Roof slot offset in truck axes, metres.
    pub slot: V3,
    /// Remaining battery share, 1..0 (90 s in the cold).
    pub charge: f64,
    /// Accumulated radiant heat stress, 0..1. Above 0.35 lamps blink; at 1.0 it retreats home.
    pub heat_load: f64,
    /// True when the current return was forced by excessive heat (triggers 10 s sulk on landing).
    pub heat_retreat: bool,
    /// Seconds remaining sulking on the roof.
    pub sulk: f64,
    /// Rotor spin angles, radians.
    pub blades: [f64; 4],
    /// Smoothly lifted off the roof until above this world Y.
    rises: Option<f64>,
    /// Peak upward displacement and tilt observed in hot air (for telemetry & tests).
    pub last_updraught: V3,
}

impl Bird {
    pub fn on_roof(roof: V3, heading: f64, slot: V3) -> Bird {
        let pos = roof_world(roof, heading, slot);
        let quad = Quad::new(pos, heading);
        Bird {
            quad,
            before: quad,
            state: BirdState::Parked,
            slot,
            charge: 1.0,
            heat_load: 0.0,
            heat_retreat: false,
            sulk: 0.0,
            blades: [0.0; 4],
            rises: None,
            last_updraught: V3::ZERO,
        }
    }

    pub fn home(&self, roof: V3, heading: f64) -> V3 {
        roof_world(roof, heading, self.slot)
    }

    /// Lift off cleanly from the roof slot.
    pub fn lift_off(&mut self, roof: V3, heading: f64, spec: &Spec) {
        if self.state == BirdState::Sulking {
            return;
        }
        let home = self.home(roof, heading);
        if self.state == BirdState::Parked {
            self.quad = Quad::hovering_with(spec, home + V3::UP * 0.05, heading);
            self.before = self.quad;
            self.rises = Some(home.y + 3.0);
        }
        self.state = BirdState::Airborne;
        self.heat_retreat = false;
        self.quad.let_go();
    }

    /// Tell this bird to fly home to the roof and land by itself.
    pub fn send_home(&mut self, overheated: bool) {
        if self.state == BirdState::Airborne {
            self.state = BirdState::Returning;
            self.heat_retreat |= overheated;
            self.rises = None;
            self.quad.let_go();
        }
    }

    /// Whether the warning lamps should blink right now.
    pub fn lamps_blinking(&self) -> bool {
        self.heat_load > 0.35 || self.heat_retreat
    }

    /// Glowing tint for [`Shape::FireDroneRing`]: cool white -> warm amber with battery,
    /// or fast orange-red blink when overheating.
    pub fn lamp_tint(&self, time: f64) -> [f32; 3] {
        if self.state == BirdState::Sulking {
            let pulse = (0.25 + 0.20 * sin(time * 3.0)) as f32;
            return [0.95 * pulse, 0.36 * pulse, 0.04 * pulse];
        }
        if self.lamps_blinking() {
            let on = sin(time * 42.0) > 0.0;
            return if on { [1.0, 0.24, 0.03] } else { [0.08, 0.02, 0.01] };
        }
        if self.state == BirdState::Parked {
            return [0.55, 0.62, 0.70];
        }
        // Smooth white -> warm white -> rich amber as battery drops in the cold.
        let t = ((0.65 - self.charge) / 0.55).clamp(0.0, 1.0) as f32;
        let low_pulse = if self.charge < 0.16 { (0.65 + 0.35 * sin(time * 14.0)) as f32 } else { 1.0 };
        let r = (0.95 + 0.05 * t) * low_pulse;
        let g = (0.97 - 0.52 * t) * low_pulse;
        let b = (1.00 - 0.96 * t) * low_pulse;
        [r, g, b]
    }

    /// Interpolated pose for drawing between simulation ticks.
    pub fn shown(&self, blend: f64) -> Quad {
        let mut q = self.quad;
        q.pos = self.before.pos.lerp(q.pos, blend);
        q.att = self.before.att.nlerp(q.att, blend);
        q
    }

    /// Step physics, hot-air updraughts, radiant heat stress, battery drain, and roof landing.
    #[allow(clippy::too_many_arguments)]
    pub fn step_physics(
        &mut self,
        spec: &Spec,
        ask: Ask,
        roof: V3,
        roof_heading: f64,
        blaze: &Blaze,
        land: &dyn Land,
        extra_force: V3,
        time: f64,
        seed: f64,
    ) {
        self.before = self.quad;
        let home = self.home(roof, roof_heading);

        if self.state == BirdState::Sulking {
            self.quad.pos = home;
            self.quad.settle();
            self.heat_load = (self.heat_load - 0.25 * DT).max(0.0);
            self.charge = (self.charge + DT / 6.0).min(1.0);
            self.sulk = (self.sulk - DT).max(0.0);
            if self.sulk <= 0.0 {
                self.state = BirdState::Parked;
                self.heat_retreat = false;
            }
            self.spin_blades(spec);
            return;
        }

        if self.state == BirdState::Parked {
            self.quad.pos = home;
            self.quad.att = Quat::from_heading_pitch_bank(roof_heading, 0.0, 0.0);
            self.quad.vel = V3::ZERO;
            self.quad.lift = [0.0; 4];
            self.heat_load = (self.heat_load - 0.35 * DT).max(0.0);
            self.charge = (self.charge + DT / 5.0).min(1.0);
            self.last_updraught = V3::ZERO;
            return;
        }

        // Cold-weather battery drain (~90 s airborne).
        self.charge = (self.charge - DT / BATTERY_COLD).max(0.0);
        if self.charge <= 0.05 && self.state == BirdState::Airborne {
            self.send_home(false);
        }

        // Radiant heat from the fire: warns with blinking lamps, then turns away and goes home.
        let heat = blaze.fire.heat_at(self.quad.pos);
        if heat > HEAT_WARN {
            self.heat_load = (self.heat_load + (heat - 2.2) * 0.065 * DT).min(1.0);
        } else {
            self.heat_load = (self.heat_load - 0.20 * DT).max(0.0);
        }
        if self.heat_load >= 1.0 && self.state == BirdState::Airborne {
            self.send_home(true);
        }

        // Hot-air updraught over the fire: lifts the drone several metres and shakes/tips it.
        let up = blaze.fire.updraught(self.quad.pos);
        self.last_updraught = up;
        let air = blaze.fire.air.wind + up;
        let up_mag = up.y.max(0.0);
        // Buoyant plume lift hitting the four shrouded ducts + unsteady gust torque that tips it before the computer catches it.
        let plume_force = if up_mag > 0.3 {
            let lateral = v3(up.x, 0.0, up.z) * 2.2;
            V3::UP * (up_mag * 5.2).min(68.0) + lateral
        } else {
            V3::ZERO
        };
        let plume_torque = if up_mag > 0.3 {
            let s1 = sin(time * 5.7 + seed + self.quad.pos.x * 0.31);
            let s2 = sin(time * 7.3 + seed * 1.9 + self.quad.pos.z * 0.29);
            let s3 = sin(time * 3.9 + seed * 0.7);
            let strength = (up_mag * 0.42).min(4.2);
            v3(strength * s1, 0.25 * strength * s3, strength * s2)
        } else {
            V3::ZERO
        };

        let ground = land.height(self.quad.pos.x, self.quad.pos.z);
        let under = (self.quad.pos.y - ground).max(spec.feet);
        self.quad.step_ext(spec, &ask, air, under, extra_force + plume_force, plume_torque);

        // Keep out of the ground and out of solid shed walls/roofs.
        let min_y = ground + spec.feet;
        if self.quad.pos.y < min_y {
            self.quad.bump(V3::UP, min_y - self.quad.pos.y);
        }
        for h in blaze.fire.houses() {
            if h.holds(self.quad.pos) {
                let roof_y = h.at.y + h.height + spec.feet + 0.15;
                self.quad.bump(V3::UP, (roof_y - self.quad.pos.y).max(0.05));
            }
        }

        // Settle onto the roof slot once a returning bird arrives over it.
        if self.state == BirdState::Returning {
            let off = self.quad.pos - home;
            if off.flat().length() < 1.05 && off.y.abs() < 0.80 && self.quad.vel.length() < 2.2 {
                self.quad.pos = home;
                self.quad.vel = V3::ZERO;
                self.quad.att = Quat::from_heading_pitch_bank(roof_heading, 0.0, 0.0);
                self.quad.lift = [0.0; 4];
                self.quad.settle();
                if self.heat_retreat {
                    self.state = BirdState::Sulking;
                    self.sulk = SULK_TIME;
                } else {
                    self.state = BirdState::Parked;
                }
            }
        }
        self.spin_blades(spec);
    }

    fn spin_blades(&mut self, spec: &Spec) {
        for (angle, speed) in self.blades.iter_mut().zip(self.quad.speeds_with(spec)) {
            *angle += speed * 135.0 * DT;
        }
    }

    /// Emit airframe, four spinning rotors, and glowing battery/warning lamp ring.
    pub fn push_bodies(&self, out: &mut Vec<Body>, blend: f64, tint: [f32; 3], time: f64) {
        let q = self.shown(blend);
        out.push(Body {
            shape: Shape::FireDrone,
            at: q.pos,
            turn: q.att,
            scale: 1.0,
            tint,
            pose: [0.0; 4],
            vel: q.vel,
        });
        out.push(Body {
            shape: Shape::FireDroneRing,
            at: q.pos,
            turn: q.att,
            scale: 1.0,
            tint: self.lamp_tint(time),
            pose: [0.0; 4],
            vel: q.vel,
        });
        for (k, (&hub, &turn)) in HUBS.iter().zip(&self.blades).enumerate() {
            let way = if k == 0 || k == 3 { 1.0 } else { -1.0 };
            let at = q.pos + q.att.rotate(v3(f64::from(hub[0]), f64::from(hub[1]), f64::from(hub[2])));
            out.push(Body {
                shape: Shape::FireDroneBlades,
                at,
                turn: q.att * Quat::from_axis_angle(V3::UP, turn * way),
                scale: 1.0,
                tint: [1.0, 1.0, 1.0],
                pose: [0.0; 4],
                vel: q.vel,
            });
        }
    }
}

/// Steering helper: generate an [`Ask::Go`] that flies `quad` smoothly toward `target` and faces `face_heading`.
pub(crate) fn fly_toward(quad: &Quad, target: V3, face_heading: f64, max_share: f64) -> Ask {
    let to = target - quad.pos;
    let heading = quad.heading();
    let fwd = V3::from_heading(heading, 0.0);
    let right = v3(fwd.z, 0.0, -fwd.x);
    let flat_dist = to.flat().length();
    // Critically damped approach: fast cruise far out, gentle smooth braking to zero right over the target.
    let speed_gain = if flat_dist < 4.5 { 0.095 } else { 0.12 };
    let ahead = (to.dot(fwd) * speed_gain).clamp(-max_share, max_share);
    let side = (to.dot(right) * speed_gain).clamp(-max_share, max_share);
    let climb = (to.y * 0.55).clamp(-0.85, 0.95);
    let turn = (wrap_pi(face_heading - heading) * 1.6).clamp(-1.0, 1.0);
    Ask::Go { right: side, ahead, climb, turn }
}

/// Compute a smooth return-home ask that first turns away from the fire and clears the roof before descending.
pub(crate) fn return_home_ask(quad: &Quad, home: V3, roof_heading: f64, fire_at: Option<V3>, overheated: bool) -> Ask {
    let to_home = home - quad.pos;
    let dist = to_home.flat().length();
    let mut waypoint = if dist > 2.2 {
        v3(home.x, home.y + 3.5_f64.min(dist * 0.4 + 1.0), home.z)
    } else {
        home
    };
    // If retreating from heat and still very close to the fire, step slightly away before climbing home.
    if overheated && let Some(fire) = fire_at {
        let away = (quad.pos - fire).flat();
        if away.length() < 12.0 && dist > 3.0 {
            let push = away.unit_or(to_home.flat().unit_or(V3::FORWARD)) * 5.0;
            waypoint = v3(waypoint.x + push.x * 0.35, waypoint.y.max(quad.pos.y + 1.2), waypoint.z + push.z * 0.35);
        }
    }
    let face = if dist > 2.5 { atan2(to_home.x, to_home.z) } else { roof_heading };
    let mut ask = fly_toward(quad, waypoint, face, if dist > 4.0 { 0.90 } else { 0.35 });
    if dist <= 2.2 && let Ask::Go { climb, .. } = &mut ask {
        *climb = ((home.y - quad.pos.y) * 0.85).clamp(-0.90, 0.90);
    }
    ask
}

/// Minimum safe flight altitude at `(x, z)` above open ground and smoothly ramping over any shed roof.
pub fn safe_altitude(x: f64, z: f64, land: &dyn Land, blaze: &Blaze) -> f64 {
    let mut alt = land.height(x, z) + CRUISE_AGL;
    for h in blaze.fire.houses() {
        let d = v3(x, h.at.y, z) - h.at;
        let along = V3::from_heading(h.heading, 0.0);
        let across = v3(along.z, 0.0, -along.x);
        let ox = (d.dot(along).abs() - (h.length * 0.5 + 3.0)).max(0.0);
        let oz = (d.dot(across).abs() - (h.width * 0.5 + 3.0)).max(0.0);
        let edge_dist = (ox * ox + oz * oz).sqrt();
        if edge_dist < 10.0 {
            let blend = 1.0 - edge_dist / 10.0;
            let roof_alt = h.at.y + h.height + ROOF_CLEAR;
            alt = alt.max(alt + (roof_alt - alt).max(0.0) * blend);
        }
    }
    alt
}

/// World-space position of a slot offset on the truck's roof.
pub(crate) fn roof_world(roof: V3, heading: f64, slot: V3) -> V3 {
    let (s, c) = sin_cos(heading);
    let fwd = v3(s, 0.0, c);
    let right = v3(c, 0.0, -s);
    roof + right * slot.x + V3::UP * slot.y + fwd * slot.z
}

/// Follow camera state behind the active drone.
#[derive(Clone, Copy, Debug)]
struct Eye {
    quad: Quad,
    yaw: f64,
    pitch: f64,
}

/// Which one-time hints this player has already seen or performed.
/// Each control is taught once, as one small line, only at the moment it is needed, and never again.
#[derive(Clone, Copy, Debug, Default)]
pub struct SeenHints {
    pub drop: bool,
    pub heat: bool,
    pub hose: bool,
    pub back: bool,
    pub since: f64,
    /// Which hint is currently showing (`0 = none, 1 = drop/spray, 2 = heat, 3 = truck`).
    active: u8,
    /// Seconds remaining on the currently showing one-time hint.
    left: f64,
}

impl SeenHints {
    /// Dismiss the currently active hint if it matches `slot` and permanently mark it known.
    fn clear(&mut self, slot: u8) {
        if self.active == slot {
            self.active = 0;
            self.left = 0.0;
        }
    }
}

/// The whole firefighting drone flock operating off one parked fire engine or truck roof.
#[derive(Clone, Debug)]
pub struct Flock {
    /// Truck roof anchor and heading (updated while parked).
    pub roof: V3,
    pub roof_heading: f64,
    /// True while the player is flying a drone; false while in the truck (drones return home & land).
    pub flying: bool,
    /// Active focus: lead scout + line of 6 bag drones, or the tethered hose drone.
    pub focus: Focus,
    /// Thermal heat camera active: snow black, people/engines grey, fire white, coals glow through smoke.
    pub thermal: bool,
    /// First-person nose camera vs chase camera behind the drone.
    pub nose_cam: bool,
    /// The heat-seeing lead scout drone.
    pub scout: Bird,
    /// Warm spare on the roof that launches in the same breath when the scout runs low or retreats.
    pub reserve: Bird,
    /// Line of up to six 20-litre water-bag carriers following the leader like geese.
    pub line: [BagBird; 6],
    /// Tethered 40 m light-hose drone spraying 4 L/s into roof holes.
    pub hose: HoseBird,
    /// Breadcrumb trail of the leader for the six geese to follow along the same way.
    trail: VecDeque<V3>,
    /// Shared input adapter reused from `guns-app/src/quad/hands.rs`.
    pub hands: Hands,
    pub device: Device,
    /// How strongly thick smoke blinds the ordinary camera right now, 0..1.
    pub smoke_blind: f32,
    pub hints: SeenHints,
    pub time: f64,
    /// Counts how many bag drops have been ordered / completed (for tests and telemetry).
    pub drops_completed: u32,
    /// Counts how many battery hot-swaps happened seamlessly without waiting.
    pub swaps: u32,
    eye: Eye,
    cut: bool,
    /// Touch button hitboxes kept from the last frame's overlay.
    pub touch_boxes: std::cell::Cell<[[f32; 4]; 4]>,
}

/// Roof rack slots arranged neatly on top of the truck/engine roof (skid feet sit at `y = -0.34`, so center is `+0.34`).
const SLOT_SCOUT: V3 = v3(-0.42, 0.34, 0.55);
const SLOT_RESERVE: V3 = v3(0.42, 0.34, 0.55);
const SLOT_HOSE: V3 = v3(0.0, 0.34, -0.15);
const SLOTS_LINE: [V3; 6] = [
    v3(-0.48, 0.34, -0.82),
    v3(0.48, 0.34, -0.82),
    v3(-0.48, 0.34, -1.52),
    v3(0.48, 0.34, -1.52),
    v3(-0.48, 0.34, -2.22),
    v3(0.48, 0.34, -2.22),
];

impl Flock {
    /// Whether a parked truck at `truck_pos` moving at `speed` m/s can launch drones at this fire.
    pub fn can_launch(truck_pos: V3, speed: f64, blaze: &Blaze) -> bool {
        speed < 0.8 && (truck_pos - blaze.middle()).flat().length() <= LAUNCH_RANGE
    }

    /// Parked neatly on the roof, ready to take off at one press.
    pub fn parked(from: V3, heading: f64) -> Flock {
        let scout = Bird::on_roof(from, heading, SLOT_SCOUT);
        let reserve = Bird::on_roof(from, heading, SLOT_RESERVE);
        let hose = HoseBird::on_roof(from, heading, SLOT_HOSE);
        let line = std::array::from_fn(|i| BagBird::on_roof(from, heading, SLOTS_LINE[i], i));
        let eye = Eye { quad: scout.quad, yaw: heading, pitch: 0.0 };
        Flock {
            roof: from,
            roof_heading: heading,
            flying: false,
            focus: Focus::Line,
            thermal: false,
            nose_cam: false,
            scout,
            reserve,
            line,
            hose,
            trail: VecDeque::with_capacity(TRAIL_LEN),
            hands: Hands::default(),
            device: Device::None,
            smoke_blind: 0.0,
            hints: SeenHints::default(),
            time: 0.0,
            drops_completed: 0,
            swaps: 0,
            eye,
            cut: true,
            touch_boxes: std::cell::Cell::new([[0.0; 4]; 4]),
        }
    }

    /// Entry point called by `blaze/engine.rs` or any parked truck within 60 m of the fire:
    /// spawns the flock on the roof at `from` facing `heading` and immediately launches the lead drone and line.
    pub fn launch(from: V3, heading: f64) -> Flock {
        let mut flock = Flock::parked(from, heading);
        flock.take_control();
        flock
    }

    /// Keep roof coordinates synced with the parked truck.
    pub fn anchor(&mut self, roof: V3, heading: f64) {
        self.roof = roof;
        self.roof_heading = heading;
    }

    /// Switch from the truck into the drones (one press).
    pub fn take_control(&mut self) {
        self.flying = true;
        self.cut = true;
        if self.scout.state == BirdState::Parked {
            self.scout.lift_off(self.roof, self.roof_heading, &Spec::FIRE);
        }
        // Stagger the line of six bag drones off the roof right behind the leader.
        for (i, bag) in self.line.iter_mut().enumerate() {
            bag.begin_following(self.roof, self.roof_heading, i);
        }
        self.trail.clear();
        self.trail.push_front(self.scout.quad.pos);
    }

    /// Switch from the drones back to the truck (one press): the truck waits, drones come home and land on the roof.
    pub fn return_to_truck(&mut self) {
        self.flying = false;
        self.thermal = false;
        self.cut = true;
        self.hands.rest();
        self.scout.send_home(false);
        self.reserve.send_home(false);
        self.hose.bird.send_home(false);
        self.hose.spraying = false;
        for bag in &mut self.line {
            bag.recall();
        }
    }

    /// Switch between flying the lead scout + line and flying the tethered hose drone.
    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Line => {
                self.hints.hose = true;
                if self.hose.bird.state == BirdState::Parked {
                    self.hose.bird.lift_off(self.roof, self.roof_heading, &Spec::FIRE);
                }
                Focus::Hose
            }
            Focus::Hose => {
                if self.scout.state == BirdState::Parked {
                    self.scout.lift_off(self.roof, self.roof_heading, &Spec::FIRE);
                }
                Focus::Line
            }
        };
        self.cut = true;
    }

    /// Toggle thermal heat camera (one press).
    pub fn toggle_thermal(&mut self) {
        self.thermal = !self.thermal;
        self.hints.heat = true;
        self.hints.clear(2);
    }

    /// Order the line of bag drones to drop: over the same spot if hovering, or along a line if flying along the front.
    pub fn order_drop(&mut self, blaze: &Blaze) {
        self.hints.drop = true;
        self.hints.clear(1);
        let leader = &self.scout.quad;
        let vel = leader.vel.flat();
        let along_front = vel.length() >= 2.2;
        let dir = if along_front {
            vel.unit()
        } else {
            (blaze.middle() - leader.pos).flat().unit_or(V3::from_heading(leader.heading(), 0.0))
        };
        if along_front {
            let base_spot = v3(leader.pos.x, blaze.middle().y + 2.0, leader.pos.z) + dir * 1.5;
            line::assign_drop(&mut self.line, base_spot, dir, true);
            return;
        }
        // Hovering over a spot: aim at the hottest burning/glowing patches right below the leader,
        // passing each patch's outward face normal so vertical wall fires get an inward-arcing toss
        // straight into the foot of the flames while roof fires get dropped from directly above.
        let mut hot: Vec<(f64, V3, V3)> = blaze
            .fire
            .cells()
            .iter()
            .filter(|c| (c.flame > 0.01 || c.coals > 0.28) && (c.at - leader.pos).flat().length() < 12.0)
            .map(|c| (c.flame * 2.0 + c.coals, c.at, c.face))
            .collect();
        hot.sort_by(|a, b| b.0.total_cmp(&a.0));
        if hot.is_empty() {
            let base_spot = v3(leader.pos.x, blaze.middle().y + 2.0, leader.pos.z);
            line::assign_drop(&mut self.line, base_spot, dir, false);
        } else {
            let spots: Vec<(V3, V3)> = hot.into_iter().take(6).map(|(_, p, f)| (p, f)).collect();
            line::assign_drop_spots(&mut self.line, &spots, dir);
        }
    }

    /// The bird currently under player control (for camera, HUD, and frame).
    pub fn active(&self) -> &Bird {
        match self.focus {
            Focus::Line => &self.scout,
            Focus::Hose => &self.hose.bird,
        }
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Read controller / keyboard / remote / touch input once per rendered frame.
    /// Returns orders such as `Order::Pause`.
    pub fn read(&mut self, input: &DeviceInput, blaze: &Blaze, wide: f32, dt: f64) -> Vec<Order> {
        let device = Device::from_u32(input.device);
        if input.device != 0 {
            self.device = device;
        }
        if input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if !self.flying {
            return Vec::new();
        }
        let tap = device == Device::Touch && input.pressed & button::A != 0;
        let boxes = self.touch_boxes.get();
        let hit = |box_: [f32; 4]| tap && crate::glass::under(&box_, wide, input);

        // Return to truck (one press).
        let back = match device {
            Device::Pad => input.pressed & (button::RB | button::B) != 0,
            Device::Remote => input.pressed & button::DOWN != 0,
            Device::Touch => hit(boxes[0]),
            _ => input.keys_pressed & (key::B | key::G) != 0,
        };
        if back {
            self.hints.back = true;
            self.hints.clear(3);
            self.return_to_truck();
            return Vec::new();
        }

        // Toggle heat view (one press).
        let heat = match device {
            Device::Pad => input.pressed & button::Y != 0,
            Device::Remote => input.pressed & button::PLAY_PAUSE != 0,
            Device::Touch => hit(boxes[1]),
            _ => input.keys_pressed & key::H != 0,
        };
        if heat {
            self.toggle_thermal();
        }

        // Toggle between Line (Scout + 6 bags) and Hose drone.
        let swap_role = match device {
            Device::Pad => input.pressed & button::X != 0,
            Device::Remote => input.pressed & button::UP != 0,
            Device::Touch => hit(boxes[2]),
            _ => input.keys_pressed & (key::TAB | key::ONE | key::TWO) != 0,
        };
        if swap_role {
            self.toggle_focus();
        }

        // Toggle camera between chase and nose gimbal view.
        if input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0 {
            self.nose_cam = !self.nose_cam;
            self.cut = true;
        }

        // Action button: drop bags (Line) or hold to spray water (Hose).
        let action_pressed = match device {
            Device::Pad => input.pressed & button::A != 0 || input.triggers[1] > 0.45 && !self.hose.spraying,
            Device::Remote => input.pressed & button::CLICK != 0,
            Device::Touch => hit(boxes[3]),
            _ => input.keys_pressed & (key::SPACE | key::ENTER) != 0,
        };
        let action_held = match device {
            Device::Pad => input.buttons & button::A != 0 || input.triggers[1] > 0.35,
            Device::Remote => input.buttons & button::CLICK != 0,
            Device::Touch => hit(boxes[3]) || (input.touching != 0 && self.hose.spraying),
            _ => input.keys & (key::SPACE | key::ENTER) != 0,
        };
        match self.focus {
            Focus::Line => {
                self.hose.spraying = false;
                if action_pressed {
                    self.order_drop(blaze);
                }
            }
            Focus::Hose => {
                self.hose.spraying = action_held;
                if action_held {
                    self.hints.drop = true;
                    self.hints.clear(1);
                }
            }
        }

        // Reuse the quadcopter hand reader!
        self.hands.read(input, dt);
        Vec::new()
    }

    pub fn rest(&mut self) {
        self.hands.rest();
        self.hose.spraying = false;
    }

    /// Convert `self.hands` into an [`Ask`] for the player-flown drone, with automatic height
    /// over ground and roofs on Touch and Remote (and a safe floor on Pad/Keyboard).
    fn player_ask(&mut self, bird_pos: V3, bird_heading: f64, land: &dyn Land, blaze: &Blaze) -> Ask {
        let w = self.hands.wish;
        let floor = safe_altitude(bird_pos.x, bird_pos.z, land, blaze);
        if self.hands.thumb || matches!(self.device, Device::Touch | Device::Remote) {
            // Point where it should go and it goes; height is looked after over ground and roofs.
            let right = 0.25 * w.right;
            let ahead = 0.85 * w.ahead;
            let turn = 0.85 * w.right;
            // On one thumb, nose automatically eases gently toward the fire if idle so pointing feels effortless.
            let climb = ((floor - bird_pos.y) * 0.55).clamp(-0.75, 0.90);
            let _ = bird_heading;
            Ask::Go { right, ahead, climb, turn }
        } else {
            let mut climb = w.climb;
            if climb <= 0.0 && bird_pos.y < floor - 2.6 {
                climb = ((floor - 2.6 - bird_pos.y) * 0.5).clamp(0.0, 0.7);
            }
            Ask::Go { right: w.right, ahead: w.ahead, climb, turn: w.turn }
        }
    }

    /// Active one-time control hint `(key_cap, word)` when needed right now, or `None`.
    pub fn active_hint(&self) -> Option<(&'static str, &'static str)> {
        if !self.flying || self.hints.left <= 0.0 {
            return None;
        }
        match self.hints.active {
            1 => Some(match self.device {
                Device::Pad => ("A", match self.focus { Focus::Line => "DROP", Focus::Hose => "SPRAY" }),
                Device::Remote => ("CLICK", match self.focus { Focus::Line => "DROP", Focus::Hose => "SPRAY" }),
                _ => ("SPACE", match self.focus { Focus::Line => "DROP", Focus::Hose => "SPRAY" }),
            }),
            2 => Some(match self.device {
                Device::Pad => ("Y", "HEAT"),
                Device::Remote => ("PLAY", "HEAT"),
                _ => ("H", "HEAT"),
            }),
            3 => Some(match self.device {
                Device::Pad => ("RB", "TRUCK"),
                Device::Remote => ("DOWN", "TRUCK"),
                _ => ("B", "TRUCK"),
            }),
            _ => None,
        }
    }

    /// Advance the entire flock by one simulation tick (1/120 s).
    pub fn step(&mut self, blaze: &mut Blaze, land: &dyn Land) {
        self.time += DT;
        if self.flying {
            self.hints.since += DT;
            if self.hints.left > 0.0 {
                self.hints.left = (self.hints.left - DT).max(0.0);
                if self.hints.left == 0.0 {
                    self.hints.active = 0;
                }
            } else {
                let dist = (self.active().quad.pos - blaze.middle()).flat().length();
                if !self.hints.drop && dist < 14.0 && blaze.outcome().is_none() {
                    self.hints.drop = true;
                    self.hints.active = 1;
                    self.hints.left = 5.0;
                } else if !self.hints.heat && self.smoke_blind > 0.20 {
                    self.hints.heat = true;
                    self.hints.active = 2;
                    self.hints.left = 5.0;
                } else if !self.hints.back && (blaze.outcome().is_some() || self.scout.charge < 0.25) {
                    self.hints.back = true;
                    self.hints.active = 3;
                    self.hints.left = 5.0;
                }
            }
        } else {
            self.hints.active = 0;
            self.hints.left = 0.0;
        }

        // Instant hot-swap: if the flown scout goes home (low battery or heat retreat), launch the reserve
        // in the same breath so the player never waits!
        if self.flying && self.focus == Focus::Line && self.scout.state != BirdState::Airborne
            && self.reserve.state == BirdState::Parked
        {
            std::mem::swap(&mut self.scout, &mut self.reserve);
            self.scout.lift_off(self.roof, self.roof_heading, &Spec::FIRE);
            self.swaps += 1;
            self.cut = true;
        }

        let fire_at = Some(blaze.middle());

        // 1. Lead Scout drone.
        let scout_ask = if self.flying && self.focus == Focus::Line && self.scout.state == BirdState::Airborne {
            if let Some(to) = self.scout.rises {
                if self.scout.quad.pos.y >= to {
                    self.scout.rises = None;
                }
                Ask::Go { right: 0.0, ahead: 0.15, climb: 0.75, turn: 0.0 }
            } else {
                self.player_ask(self.scout.quad.pos, self.scout.quad.heading(), land, blaze)
            }
        } else if self.scout.state == BirdState::Returning {
            return_home_ask(&self.scout.quad, self.scout.home(self.roof, self.roof_heading), self.roof_heading, fire_at, self.scout.heat_retreat)
        } else if self.scout.state == BirdState::Airborne {
            // While player flies the hose drone, scout hovers calmly in place facing the fire.
            let to_fire = blaze.middle() - self.scout.quad.pos;
            let face = atan2(to_fire.x, to_fire.z);
            let turn = (wrap_pi(face - self.scout.quad.heading()) * 1.2).clamp(-0.6, 0.6);
            Ask::Go { right: 0.0, ahead: 0.0, climb: 0.0, turn }
        } else {
            Ask::Off
        };
        self.scout.step_physics(&Spec::FIRE, scout_ask, self.roof, self.roof_heading, blaze, land, V3::ZERO, self.time, 0.4);

        // 2. Reserve scout (returns and recharges on the roof after a swap).
        let reserve_ask = if self.reserve.state == BirdState::Returning {
            return_home_ask(&self.reserve.quad, self.reserve.home(self.roof, self.roof_heading), self.roof_heading, fire_at, self.reserve.heat_retreat)
        } else {
            Ask::Off
        };
        self.reserve.step_physics(&Spec::FIRE, reserve_ask, self.roof, self.roof_heading, blaze, land, V3::ZERO, self.time, 1.9);

        // Record smooth breadcrumb trail behind the lead scout for the 6 bag geese.
        if self.scout.state == BirdState::Airborne {
            let push = self.trail.front().is_none_or(|p| (self.scout.quad.pos - *p).length() >= TRAIL_STEP);
            if push {
                self.trail.push_front(self.scout.quad.pos);
                if self.trail.len() > TRAIL_LEN {
                    self.trail.pop_back();
                }
            }
        }

        // 3. The line of 6 water-bag drones.
        self.drops_completed += line::step_line(
            &mut self.line,
            &self.trail,
            &self.scout.quad,
            self.flying,
            self.roof,
            self.roof_heading,
            blaze,
            land,
            self.time,
        );

        // 4. The tethered 40 m hose drone.
        let hose_ask = if self.flying && self.focus == Focus::Hose && self.hose.bird.state == BirdState::Airborne {
            if let Some(to) = self.hose.bird.rises {
                if self.hose.bird.quad.pos.y >= to {
                    self.hose.bird.rises = None;
                }
                Ask::Go { right: 0.0, ahead: 0.1, climb: 0.75, turn: 0.0 }
            } else {
                self.player_ask(self.hose.bird.quad.pos, self.hose.bird.quad.heading(), land, blaze)
            }
        } else if self.hose.bird.state == BirdState::Returning {
            return_home_ask(&self.hose.bird.quad, self.hose.bird.home(self.roof, self.roof_heading), self.roof_heading, fire_at, self.hose.bird.heat_retreat)
        } else if self.hose.bird.state == BirdState::Airborne {
            Ask::Go { right: 0.0, ahead: 0.0, climb: 0.0, turn: 0.0 }
        } else {
            Ask::Off
        };
        self.hose.step(hose_ask, self.roof, self.roof_heading, blaze, land, self.time);

        // 5. Measure how thickly smoke blinds the ordinary camera right now.
        self.smoke_blind = if self.thermal {
            0.0
        } else {
            smoke_density_at(self.active().quad.pos, blaze, land)
        };
    }

    /// Update the follow camera smoothly between ticks.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        let q = self.active().shown(blend);
        self.eye.quad = q;
        let (_, pitch, _) = q.att.heading_pitch_bank();
        if self.cut {
            (self.eye.yaw, self.eye.pitch) = (q.heading(), 0.0);
        }
        self.eye.yaw = wrap_pi(self.eye.yaw + wrap_pi(q.heading() - self.eye.yaw) * lag(dt, 0.09));
        self.eye.pitch += (0.28 * pitch.clamp(-0.6, 0.6) - self.eye.pitch) * lag(dt, 0.14);
    }

    /// Camera for the active drone: chase camera behind & slightly above, or nose thermal/optical gimbal.
    pub fn camera(&self) -> Camera {
        let e = &self.eye;
        if self.nose_cam || self.thermal {
            // Gimbal hangs level in roll, pitched slightly downward (-18 deg) to inspect roofs and coals.
            let (heading, pitch, _) = e.quad.att.heading_pitch_bank();
            let att = Quat::from_heading_pitch_bank(heading, (0.20 * pitch - deg(20.0)).clamp(-deg(55.0), deg(10.0)), 0.0);
            return Camera {
                eye: e.quad.pos + e.quad.att.rotate(v3(0.0, -0.07, 0.28)),
                att,
                fov_y: deg(if self.thermal { 54.0 } else { 70.0 }),
                near: 0.08,
            };
        }
        let level = Quat::from_heading_pitch_bank(e.yaw, 0.0, 0.0);
        let behind = v3(0.0, 1.35, -3.6);
        Camera {
            eye: e.quad.pos + level.rotate(behind),
            att: Quat::from_heading_pitch_bank(e.yaw, e.pitch - deg(16.0), 0.0),
            fov_y: deg(62.0),
            near: 0.1,
        }
    }

    /// Synthetic player frame while flying a drone so sky/sound/traffic track the drone's position.
    pub fn frame(&self, land: &dyn Land) -> Frame {
        let q = &self.active().quad;
        let ground = land.height(q.pos.x, q.pos.z);
        let player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::Car,
            pos: q.pos,
            vel: q.vel,
            att: q.att,
            agl: (q.pos.y - ground).max(0.0),
            tas: q.vel.length(),
            on_ground: self.active().state == BirdState::Parked,
            ..Default::default()
        };
        Frame { time: self.time, player, ..Default::default() }
    }

    /// Every body in the flock: scout, reserve, hose drone + 40 m smooth sagging hose, and all 6 bag drones.
    pub fn bodies(&self, blend: f64) -> Vec<Body> {
        let mut out = Vec::with_capacity(96);
        let hide_active = self.flying && (self.nose_cam || self.thermal);
        if !(hide_active && self.focus == Focus::Line) {
            self.scout.push_bodies(&mut out, blend, TINT_SCOUT, self.time);
        }
        self.reserve.push_bodies(&mut out, blend, TINT_SCOUT, self.time);
        if !(hide_active && self.focus == Focus::Hose) {
            self.hose.bird.push_bodies(&mut out, blend, TINT_HOSE, self.time);
        }
        self.hose.push_hose_bodies(&mut out, blend);
        for bag in &self.line {
            bag.push_bodies(&mut out, blend, TINT_BAG, self.time);
        }
        out
    }

    /// Warm spots emitted by the active drones themselves for the thermal pass.
    pub fn warm_positions(&self) -> Vec<(V3, f32, f32)> {
        let mut out = Vec::with_capacity(9);
        let mut add = |b: &Bird| {
            let temp = if b.state == BirdState::Parked { 0.25 } else { 0.48 + 0.35 * b.heat_load as f32 };
            out.push((b.quad.pos, 0.55, temp));
        };
        add(&self.scout);
        add(&self.reserve);
        add(&self.hose.bird);
        for bag in &self.line {
            add(&bag.bird);
        }
        out
    }
}

/// How densely dark smoke obscures the ordinary camera at `at`, 0..0.92.
pub fn smoke_density_at(at: V3, blaze: &Blaze, land: &dyn Land) -> f32 {
    let mut puffs: Vec<Puff> = Vec::with_capacity(64);
    blaze.fire.puffs(64, |e, n| land.height(e, n), &mut puffs);
    let mut cover = 0.0_f64;
    for p in &puffs {
        // Dark smoke blinds strongly; light steam blinds gently.
        let darkness = (1.15 - f64::from(p.color[0])).clamp(0.25, 1.0);
        let d = (p.at - at).length();
        let r = f64::from(p.radius).max(0.5) * 1.45;
        if d < r {
            let share = (1.0 - d / r) * f64::from(p.thick) * darkness * 1.45;
            cover = 1.0 - (1.0 - cover) * (1.0 - share.clamp(0.0, 0.95));
        }
    }
    cover.clamp(0.0, 0.92) as f32
}

/// Whether the player just pressed the one-button launch switch from a parked truck near the fire.
pub fn wants_launch(input: &DeviceInput, device: Device) -> bool {
    match device {
        Device::Pad => input.pressed & button::RB != 0,
        Device::Remote => input.pressed & button::UP != 0,
        Device::Touch => input.pressed & button::RB != 0,
        _ => input.keys_pressed & key::B != 0,
    }
}

/// Collect camera-relative thermal emitters for the last pass from `Fire::cells` (heat, coals, flames).
/// Coals under a roof glow clearly even with zero visible flame.
pub fn thermal_spots(blaze: &Blaze, eye: V3) -> Vec<guns_render::ThermalSpot> {
    let mut ranked: Vec<(f32, guns_render::ThermalSpot)> = blaze
        .fire
        .cells()
        .iter()
        .filter(|c| c.flame > 0.01 || c.coals > 0.12 || c.heat > 0.12)
        .map(|c| {
            let rel = (c.at - eye).to_f32();
            // Coals under a roof glow bright silver-white (0.76..0.95); full flames blaze pure white (1.10..1.40).
            let temp = (0.42 * c.heat.min(1.0) + 0.88 * c.coals + 1.05 * c.flame).min(1.45) as f32;
            let rad = (c.half * if c.flame > 0.1 { 1.05 } else { 0.88 }) as f32;
            let stretch = if c.flame > 0.1 { 1.45 } else { 1.0 };
            let spot = guns_render::ThermalSpot {
                at: [rel[0], rel[1], rel[2], rad],
                info: [temp, 1.0, stretch, 0.0],
            };
            (temp, spot)
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    ranked.into_iter().take(96).map(|(_, s)| s).collect()
}
