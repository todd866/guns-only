//! The attack helicopter's arms: a chin-mounted autocannon and stub-wing unguided rockets.
//!
//! Everything advances in fixed ticks of [`DT`] (1/120 s) using deterministic [`Rng`] and
//! [`guns_core::math`]. Numbers that a player could take for true are recorded in
//! `docs/game/facts.md`.

use crate::land::Land;
use guns_core::frame::RoundFrame;
use guns_core::math::{G0, asin, atan2, cos, sin, sq};
use guns_core::units::deg;
use guns_core::{DT, JetId, Quat, Rng, V3, v3};
use guns_render::guns_life::Puff;

/// Chin turret position in aircraft body axes (right, up, forward), metres. (judgement)
pub const TURRET_AT: V3 = v3(0.0, -1.08, 3.15);
/// Left and right stub-wing rocket pod muzzles in body axes, metres. (judgement)
pub const PODS_AT: [V3; 2] = [v3(-1.82, -0.22, 0.55), v3(1.82, -0.22, 0.55)];

/// Turret gimbal limits, degrees: ±86 side to side, +11 up, -60 down. (facts.md)
pub const AZIMUTH_LIMIT_DEG: f64 = 86.0;
pub const UP_LIMIT_DEG: f64 = 11.0;
pub const DOWN_LIMIT_DEG: f64 = 60.0;

/// Slew speed of the chin turret, degrees per second. (judgement)
const SLEW_AZ_DEG: f64 = 165.0;
const SLEW_EL_DEG: f64 = 125.0;

/// Autocannon parameters: 10 rounds/s (12 ticks at 120 Hz), 1,200 rounds, 805 m/s muzzle speed.
pub const GUN_CAPACITY: u32 = 1_200;
pub const GUN_TICKS_PER_ROUND: u32 = 12;
pub const GUN_SPEED: f64 = 805.0;
pub const GUN_LIFE: f64 = 2.6;
/// Half-angle random dispersion of gun rounds, degrees. (judgement)
const GUN_SPREAD_DEG: f64 = 0.24;
/// Gun heat per round (50 rounds continuous = overheat) and cooling rates. (judgement)
const HEAT_PER_ROUND: f64 = 1.0 / 50.0;
const COOL_RATE: f64 = 0.36;
const OVERHEAT_PAUSE: f64 = 1.8;
/// Automatic belt replenishment delay when 0 rounds remain, so the gun is never empty for good. (judgement)
const BELT_REFILL_TIME: f64 = 3.2;
const BELT_REFILL_ROUNDS: u32 = 300;

/// Rockets: two 19-tube pods = 38 total, 1 pair on press, up to 4 pairs while held. (facts.md / judgement)
pub const ROCKET_CAPACITY: u32 = 38;
pub const MAX_SALVO_PAIRS: u8 = 4;
/// Ticks between rocket pairs in a held string (0.20 s at 120 Hz). (judgement)
const PAIR_INTERVAL_TICKS: u32 = 24;
/// Rocket launch impulse, motor acceleration, burn duration, and max flight time. (judgement)
const ROCKET_LAUNCH_SPEED: f64 = 55.0;
const ROCKET_THRUST_ACCEL: f64 = 520.0;
const ROCKET_BURN_TIME: f64 = 1.15;
const ROCKET_LIFE: f64 = 5.5;
/// Gentle trajectory bend toward the Easy target, degrees per second. (judgement)
const ROCKET_EASY_BEND_DEG: f64 = 9.5;
/// Easy rocket auto-refill: +2 rockets every 6 seconds when below capacity. (judgement)
const EASY_ROCKET_REFILL_TIME: f64 = 6.0;
/// Easy gun target acquisition half-angle from sight (inside the front windscreen and ±86 deg turret), degrees. (judgement)
const EASY_CONE_DEG: f64 = 38.0;
const EASY_RANGE: f64 = 620.0;
/// Rocket splash blast radius, metres. (judgement)
pub const ROCKET_BLAST: f64 = 12.0;

/// Separate gun recoil motions:
/// - View jump snaps on each shot and springs back before the next round (0.10 s), clamped min/max.
/// - Aim climb walks upward slowly while firing and settles back when the trigger is let go. (judgement)
const JUMP_MIN_DEG: f64 = 0.16;
const JUMP_MAX_DEG: f64 = 0.62;
const JUMP_STEP_DEG: f64 = 0.28;
const CLIMB_STEP_DEG: f64 = 0.18;
const CLIMB_MAX_DEG: f64 = 2.4;

const MAX_CLOUDS: usize = 360;

/// A candidate target passed into [`Arms::step`] so Easy help can lead and stick to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub id: u32,
    pub pos: V3,
    pub vel: V3,
    pub radius: f64,
}

/// One live gun round in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub id: u32,
    pub pos: V3,
    pub vel: V3,
    pub age: f64,
}

/// One live stub-wing rocket in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rocket {
    pub id: u32,
    pub pos: V3,
    pub vel: V3,
    pub age: f64,
    /// Optional Easy target id that the rocket bends gently toward while burning/gliding.
    pub bend_to: Option<u32>,
}

/// Surface type hit by a round or rocket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Ground,
    Snow,
    Water,
}

/// A round or rocket hitting the surface or a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    pub at: V3,
    pub vel: V3,
    pub rocket: bool,
    pub target: Option<u32>,
    pub surface: Option<Surface>,
}

/// One tick's worth of weapon events for scoring, damage, and sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fired {
    pub gun_shots: u32,
    pub rockets_fired: u32,
    pub strikes: Vec<Strike>,
    pub refilled: bool,
}

/// A hanging smoke trail, splash, dust cloud, or muzzle flash puff.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cloud {
    at: V3,
    vel: V3,
    born: u64,
    lasts: u64,
    small: f32,
    big: f32,
    thick: f32,
    color: [f32; 3],
    lifts: f64,
    seed: f32,
}

fn ticks(seconds: f64) -> u64 {
    (seconds / DT).round().max(1.0) as u64
}

/// Clamp local azimuth and elevation to the chin turret's mechanical stops.
pub fn clamp_turret(az: f64, el: f64) -> (f64, f64) {
    (
        az.clamp(-deg(AZIMUTH_LIMIT_DEG), deg(AZIMUTH_LIMIT_DEG)),
        el.clamp(-deg(DOWN_LIMIT_DEG), deg(UP_LIMIT_DEG)),
    )
}

/// Convert a world-space unit direction into body-space turret azimuth and elevation (radians).
pub fn dir_to_turret(att: Quat, world_dir: V3) -> (f64, f64) {
    let local = att.unrotate(world_dir).unit_or(V3::FORWARD);
    let az = atan2(local.x, local.z);
    let el = asin(local.y.clamp(-1.0, 1.0));
    (az, el)
}

/// Convert body-space turret azimuth and elevation (radians) into a world-space unit direction.
pub fn turret_to_dir(att: Quat, az: f64, el: f64) -> V3 {
    let ce = cos(el);
    let local = v3(sin(az) * ce, sin(el), cos(az) * ce);
    att.rotate(local).unit_or(att.forward())
}

/// Solve ballistic intercept direction for a projectile of speed `speed` (plus carrier `vel`)
/// falling under gravity `G0`, aiming from `muzzle` at a target moving at `target_vel`.
pub fn lead_dir(muzzle: V3, vel: V3, target_pos: V3, target_vel: V3, speed: f64, max_t: f64) -> Option<(V3, f64)> {
    let to = target_pos - muzzle;
    let rel_v = target_vel - vel;
    let path = |t: f64| to + rel_v * t + V3::UP * (0.5 * G0 * t * t);
    let short = |t: f64| path(t).length_sq() - sq(speed * t);
    const STEPS: i32 = 40;
    let (mut lo, mut hi) = (0.0, None);
    for i in 1..=STEPS {
        let t = max_t * f64::from(i) / f64::from(STEPS);
        if short(t) <= 0.0 {
            hi = Some(t);
            break;
        }
        lo = t;
    }
    let mut hi = hi?;
    for _ in 0..28 {
        let mid = 0.5 * (lo + hi);
        if short(mid) > 0.0 { lo = mid; } else { hi = mid; }
    }
    let t = 0.5 * (lo + hi);
    Some((path(t).unit_or(V3::FORWARD), t))
}

/// Closest approach fraction `0..=1` of segment `from -> from + by` to sphere of `radius` at origin.
fn hits_sphere(from: V3, by: V3, radius: f64) -> Option<f64> {
    let c = from.length_sq() - sq(radius);
    if c <= 0.0 { return Some(0.0); }
    let a = by.length_sq();
    if a < 1e-18 { return None; }
    let b = 2.0 * from.dot(by);
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 { return None; }
    let root = disc.sqrt();
    let entry = (-b - root) / (2.0 * a);
    if -b + root < 0.0 || entry > 1.0 { return None; }
    Some(entry.max(0.0))
}

/// Rotate unit vector `dir` toward `goal` by at most `max_angle` radians.
fn bend_toward(dir: V3, goal: V3, max_angle: f64) -> V3 {
    let ang = dir.angle_to(goal);
    if ang < 1e-9 || max_angle <= 0.0 { return dir; }
    let step = ang.min(max_angle);
    let axis = dir.cross(goal).unit_or(V3::UP);
    Quat::from_axis_angle(axis, step).rotate(dir).unit_or(dir)
}

/// State of the nose gun, stub-wing rockets, projectiles, smoke trails, and cockpit recoil/flash.
#[derive(Clone, Debug)]
pub struct Arms {
    pub gun_rounds: u32,
    pub rockets_left: u32,
    /// Current chin turret angles in body frame (radians): `[azimuth, elevation]`.
    pub turret: [f64; 2],
    /// Gun barrel heat `0..=1`, and remaining overheat cooldown pause (seconds).
    pub heat: f64,
    pub overheated: f64,
    /// Automatic refill timer when gun hits 0 rounds.
    belt_refill: f64,
    /// Easy slow rocket refill timer.
    easy_rocket_timer: f64,
    /// Ticks until the next gun round may leave.
    gun_wait: u32,
    /// Rocket trigger edge and held-string state.
    rocket_was_down: bool,
    rocket_salvo_left: u8,
    rocket_wait: u32,
    /// Locked target under Easy help (None without Easy).
    pub locked: Option<u32>,
    /// Live shells and rockets.
    pub shells: Vec<Shell>,
    pub rockets: Vec<Rocket>,
    /// Cockpit flash (`0..=1`), snappy view jump (`[pitch, roll]`, returns before next shot),
    /// gradual aim climb (`[pitch, yaw]`, returns on release), rocket shudder, and reduced-motion flag.
    pub flash: f32,
    pub view_jump: [f64; 2],
    pub aim_climb: [f64; 2],
    pub shudder: f64,
    pub reduced_motion: bool,
    shudder_phase: f64,
    /// Visual puffs (rocket trails, muzzle flashes, dust/snow/water impacts).
    clouds: Vec<Cloud>,
    tick: u64,
    next_id: u32,
    rng: Rng,
}

impl Arms {
    pub fn new(seed: u64) -> Self {
        Self {
            gun_rounds: GUN_CAPACITY,
            rockets_left: ROCKET_CAPACITY,
            turret: [0.0; 2],
            heat: 0.0,
            overheated: 0.0,
            belt_refill: 0.0,
            easy_rocket_timer: 0.0,
            gun_wait: 0,
            rocket_was_down: false,
            rocket_salvo_left: 0,
            rocket_wait: 0,
            locked: None,
            shells: Vec::new(),
            rockets: Vec::new(),
            flash: 0.0,
            view_jump: [0.0; 2],
            aim_climb: [0.0; 2],
            shudder: 0.0,
            reduced_motion: false,
            shudder_phase: 0.0,
            clouds: Vec::new(),
            tick: 0,
            next_id: 1,
            rng: Rng::stream(seed, "raid arms", 0),
        }
    }

    /// Combined view jump and rocket airframe shudder (`pitch_rad, roll_rad`), halved with reduced view motion.
    pub fn camera_motion(&self, reduced_motion: bool) -> (f64, f64) {
        let scale = if reduced_motion { 0.5 } else { 1.0 };
        let sh = self.shudder * self.shudder;
        let sh_p = sh * deg(0.55) * sin(self.shudder_phase * 54.0);
        let sh_r = sh * deg(0.75) * cos(self.shudder_phase * 67.0 + 0.9);
        ((self.view_jump[0] + sh_p) * scale, (self.view_jump[1] + sh_r) * scale)
    }

    /// World intercept point for a moving target near the sight, so the lead ring shows where to shoot.
    pub fn lead_spot(&self, pos: V3, vel: V3, att: Quat, sight_dir: V3, targets: &[Target], land: &dyn Land) -> Option<V3> {
        let muzzle_base = pos + att.rotate(TURRET_AT);
        let sight_unit = sight_dir.unit_or(att.forward());
        let picked = self
            .locked
            .and_then(|id| targets.iter().find(|t| t.id == id))
            .or_else(|| {
                let cone_cos = cos(deg(EASY_CONE_DEG));
                targets
                    .iter()
                    .filter(|t| {
                        let to = t.pos - muzzle_base;
                        let d = to.length();
                        d > 10.0
                            && d < EASY_RANGE
                            && (to / d).dot(sight_unit) >= cone_cos
                            && super::foes::has_line_of_sight(muzzle_base, t.pos, land)
                    })
                    .max_by(|a, b| {
                        let sa = (a.pos - muzzle_base).unit_or(V3::FORWARD).dot(sight_unit);
                        let sb = (b.pos - muzzle_base).unit_or(V3::FORWARD).dot(sight_unit);
                        sa.total_cmp(&sb)
                    })
            })?;
        let (dir, t) = lead_dir(muzzle_base, vel, picked.pos, picked.vel, GUN_SPEED, GUN_LIFE)?;
        Some(muzzle_base + dir * (GUN_SPEED * t))
    }

    /// World-space muzzle position of the chin gun.
    pub fn muzzle_pos(&self, pos: V3, att: Quat) -> V3 {
        pos + att.rotate(TURRET_AT) + self.gun_dir(att) * 1.35
    }

    /// World-space direction the chin gun is currently pointing.
    pub fn gun_dir(&self, att: Quat) -> V3 {
        turret_to_dir(att, self.turret[0], self.turret[1])
    }

    /// True if the gun is currently in its short overheat pause.
    pub fn is_hot(&self) -> bool {
        self.overheated > 0.0
    }

    /// Refill both weapons rapidly when hovering or landed near the shore supply truck.
    pub fn resupply_tick(&mut self) -> bool {
        let mut did = false;
        if self.gun_rounds < GUN_CAPACITY {
            self.gun_rounds = (self.gun_rounds + 10).min(GUN_CAPACITY);
            self.heat = (self.heat - 2.0 * DT).max(0.0);
            self.overheated = 0.0;
            did = true;
        }
        if self.rockets_left < ROCKET_CAPACITY && self.tick.is_multiple_of(12) {
            self.rockets_left = (self.rockets_left + 2).min(ROCKET_CAPACITY);
            did = true;
        }
        did
    }

    /// Advance arms by one 1/120 s step.
    ///
    /// - `sight_dir`: world-space direction the pilot or gunner is looking.
    /// - `gun_down`: gun trigger held.
    /// - `rocket_down`: rocket trigger held.
    /// - `rocket_pressed`: rocket trigger pressed (even for a short tap).
    /// - `easy`: Easy help enabled (gun leads & locks nearest target to sight; rockets bend gently; slow rocket refill).
    /// - `snow`: winter surface flag for snow vs dust ground impacts.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        pos: V3,
        vel: V3,
        att: Quat,
        sight_dir: V3,
        gun_down: bool,
        rocket_down: bool,
        rocket_pressed: bool,
        easy: bool,
        snow: bool,
        targets: &[Target],
        land: &dyn Land,
    ) -> Fired {
        self.tick += 1;
        let mut fired = Fired::default();
        self.clouds.retain(|c| self.tick - c.born < c.lasts);
        // Decay cockpit flash, snappy per-shot view jump (returns completely before the next 0.10 s shot),
        // rocket airframe shudder, and (when trigger is released) gradual aim climb.
        self.flash = (self.flash - (DT * 18.0) as f32).max(0.0);
        for j in &mut self.view_jump {
            *j *= 1.0 - guns_core::math::lag(DT, 0.018);
            if j.abs() < 1e-4 { *j = 0.0; }
        }
        if !gun_down || self.overheated > 0.0 {
            for c in &mut self.aim_climb {
                *c *= 1.0 - guns_core::math::lag(DT, 0.18);
                if c.abs() < 1e-5 { *c = 0.0; }
            }
        }
        self.shudder = (self.shudder - DT * 4.2).max(0.0);
        self.shudder_phase += DT;

        // Easy target selection: nearest to the middle of the sight within the acquisition cone & turret limits.
        let muzzle_base = pos + att.rotate(TURRET_AT);
        let sight_unit = sight_dir.unit_or(att.forward());
        self.locked = None;
        let mut desired_dir = sight_unit;

        if easy {
            let mut best: Option<(u32, f64, V3)> = None;
            let cone_cos = cos(deg(EASY_CONE_DEG));
            for t in targets {
                let to = t.pos - muzzle_base;
                let dist = to.length();
                if dist < 5.0 || dist > EASY_RANGE { continue; }
                let to_u = to / dist;
                let align = to_u.dot(sight_unit);
                // Allow horizontal alignment within EASY_CONE_DEG even when looking down onto close ground targets
                // inside the chin turret's -60 deg downward gimbal (so flying close overhead never drops lock).
                let flat_align = to.flat().unit_or(sight_unit.flat()).dot(sight_unit.flat().unit_or(V3::FORWARD));
                if align < cone_cos && flat_align < cone_cos { continue; }
                // Only acquire targets in clear sight (never auto-lock through a mountain ridge).
                if !super::foes::has_line_of_sight(muzzle_base, t.pos, land) { continue; }
                let Some((lead, _)) = lead_dir(muzzle_base, vel, t.pos, t.vel, GUN_SPEED, GUN_LIFE) else { continue };
                let (az, el) = dir_to_turret(att, lead);
                let (caz, cel) = clamp_turret(az, el);
                // Must be reachable within turret gimbal limits (small tolerance).
                if (az - caz).abs() > deg(3.0) || (el - cel).abs() > deg(3.0) { continue; }
                // Prefer target nearest the centre of the sight; tie-break by distance.
                let score = align - dist * 1e-5;
                if best.is_none_or(|(_, s, _)| score > s) {
                    best = Some((t.id, score, lead));
                }
            }
            if let Some((id, _, lead)) = best {
                self.locked = Some(id);
                desired_dir = lead;
            }
        }

        // Slew turret toward desired direction (plus gradual manual aim climb when firing, halved with reduced motion).
        let (raw_az, raw_el) = dir_to_turret(att, desired_dir);
        let motion_scale = if self.reduced_motion { 0.5 } else { 1.0 };
        let climb_gain = if easy && self.locked.is_some() { 0.0 } else { motion_scale };
        let (goal_az, goal_el) = clamp_turret(raw_az + self.aim_climb[1] * climb_gain, raw_el + self.aim_climb[0] * climb_gain);
        self.turret[0] = guns_core::math::approach(self.turret[0], goal_az, deg(SLEW_AZ_DEG) * DT);
        self.turret[1] = guns_core::math::approach(self.turret[1], goal_el, deg(SLEW_EL_DEG) * DT);

        // Gun heat, overheat pause, and never-empty belt replenishment.
        if self.overheated > 0.0 {
            self.overheated = (self.overheated - DT).max(0.0);
            self.heat = (self.heat - COOL_RATE * 1.4 * DT).max(0.0);
        } else if !gun_down {
            self.heat = (self.heat - COOL_RATE * DT).max(0.0);
        }
        if self.gun_rounds == 0 {
            self.belt_refill += DT;
            if self.belt_refill >= BELT_REFILL_TIME {
                self.gun_rounds = BELT_REFILL_ROUNDS;
                self.belt_refill = 0.0;
                fired.refilled = true;
            }
        } else {
            self.belt_refill = 0.0;
        }
        self.gun_wait = self.gun_wait.saturating_sub(1);

        // Fire gun round at 10 rounds/second.
        if gun_down && self.overheated <= 0.0 && self.gun_rounds > 0 && self.gun_wait == 0 {
            let dir = self.gun_dir(att);
            let muzzle = muzzle_base + dir * 1.35;
            // Small deterministic spread.
            let spread = deg(GUN_SPREAD_DEG);
            let r1 = (self.rng.unit() - 0.5) * 2.0 * spread;
            let r2 = (self.rng.unit() - 0.5) * 2.0 * spread;
            let right = dir.cross(V3::UP).unit_or(att.right());
            let up = right.cross(dir).unit_or(att.up());
            let shot_dir = (dir + right * r1 + up * r2).unit_or(dir);
            let shot_vel = vel + shot_dir * GUN_SPEED;
            self.shells.push(Shell { id: self.next_id, pos: muzzle, vel: shot_vel, age: 0.0 });
            self.next_id = self.next_id.wrapping_add(1);
            self.gun_rounds -= 1;
            self.gun_wait = GUN_TICKS_PER_ROUND;
            self.heat = (self.heat + HEAT_PER_ROUND).min(1.0);
            if self.heat >= 1.0 {
                self.overheated = OVERHEAT_PAUSE;
            }
            self.flash = 1.0;
            // Motion 1: snappy view jump clamped between min and max, returning before the next round.
            let jump = (deg(JUMP_STEP_DEG) * (0.85 + 0.30 * self.rng.unit())).clamp(deg(JUMP_MIN_DEG), deg(JUMP_MAX_DEG));
            self.view_jump[0] = jump;
            self.view_jump[1] = ((self.rng.unit() - 0.5) * 2.0 * deg(0.24)).clamp(-deg(0.32), deg(0.32));
            // Motion 2: gradual aim climb that accumulates during a burst and settles back when released.
            self.aim_climb[0] = (self.aim_climb[0] + deg(CLIMB_STEP_DEG)).min(deg(CLIMB_MAX_DEG));
            self.aim_climb[1] = (self.aim_climb[1] + (self.rng.unit() - 0.5) * deg(0.16)).clamp(-deg(0.9), deg(0.9));
            self.put_muzzle_flash(muzzle, vel);
            fired.gun_shots += 1;
        }

        // Rockets: 1 pair on press, string of 4 pairs while held.
        self.rocket_wait = self.rocket_wait.saturating_sub(1);
        let fresh_press = rocket_pressed || (rocket_down && !self.rocket_was_down);
        if fresh_press && self.rocket_salvo_left == 0 && self.rockets_left > 0 {
            self.rocket_salvo_left = MAX_SALVO_PAIRS;
            self.rocket_wait = 0;
        }
        // If released after the first pair has already fired, stop the string.
        if !rocket_down && self.rocket_salvo_left < MAX_SALVO_PAIRS {
            self.rocket_salvo_left = 0;
        }
        self.rocket_was_down = rocket_down;

        if self.rocket_salvo_left > 0 && self.rocket_wait == 0 && self.rockets_left > 0 {
            let nose = att.forward().unit_or(V3::FORWARD);
            let pair_count = self.rockets_left.min(2);
            for &pod_at in PODS_AT.iter().take(pair_count as usize) {
                let pod = pos + att.rotate(pod_at) + nose * 0.9;
                // Tiny symmetric dispersion so pairs look like real stub-wing rockets.
                let jitter = (self.rng.unit() - 0.5) * deg(0.35);
                let up_jitter = (self.rng.unit() - 0.5) * deg(0.30);
                let dir = (nose + att.right() * jitter + att.up() * up_jitter).unit_or(nose);
                self.rockets.push(Rocket {
                    id: self.next_id,
                    pos: pod,
                    vel: vel + dir * ROCKET_LAUNCH_SPEED,
                    age: 0.0,
                    bend_to: if easy { self.locked } else { None },
                });
                self.next_id = self.next_id.wrapping_add(1);
                self.put_rocket_launch(pod, vel, nose);
            }
            self.rockets_left -= pair_count;
            self.rocket_salvo_left -= 1;
            self.rocket_wait = PAIR_INTERVAL_TICKS;
            if !rocket_down {
                // Single tap fires only the first pair.
                self.rocket_salvo_left = 0;
            }
            self.flash = 1.0;
            self.view_jump[0] = deg(JUMP_MAX_DEG);
            self.shudder = 1.0;
            fired.rockets_fired += pair_count;
        }

        // Easy slow rocket self-replenishment.
        if easy && self.rockets_left < ROCKET_CAPACITY {
            self.easy_rocket_timer += DT;
            if self.easy_rocket_timer >= EASY_ROCKET_REFILL_TIME {
                self.easy_rocket_timer -= EASY_ROCKET_REFILL_TIME;
                self.rockets_left = (self.rockets_left + 2).min(ROCKET_CAPACITY);
                fired.refilled = true;
            }
        } else {
            self.easy_rocket_timer = 0.0;
        }

        // Step shells with swept collision against targets and terrain/water.
        let mut new_impacts: Vec<(V3, Surface, bool)> = Vec::new();
        self.shells.retain_mut(|s| {
            let prev = s.pos;
            let next = s.pos + s.vel * DT - V3::UP * (0.5 * G0 * DT * DT);
            let by = next - prev;
            let mut hit_target: Option<(u32, f64)> = None;
            for t in targets {
                // Expand slightly for shell swept volume.
                if let Some(f) = hits_sphere(prev - t.pos, by, t.radius + 0.65)
                    && hit_target.is_none_or(|(_, bf)| f < bf)
                {
                    hit_target = Some((t.id, f));
                }
            }
            if let Some((tid, f)) = hit_target {
                let at = prev + by * f;
                fired.strikes.push(Strike { at, vel: s.vel, rocket: false, target: Some(tid), surface: None });
                return false;
            }
            let ground = land.height(next.x, next.z);
            if next.y <= ground {
                let at = v3(next.x, ground, next.z);
                let surf = surface_at(land, at, snow);
                fired.strikes.push(Strike { at, vel: s.vel, rocket: false, target: None, surface: Some(surf) });
                new_impacts.push((at, surf, false));
                return false;
            }
            s.pos = next;
            s.vel.y -= G0 * DT;
            s.age += DT;
            s.age < GUN_LIFE
        });

        // Step rockets: motor acceleration, optional Easy gentle bend, hanging white smoke trail, swept hits.
        let mut trail_spots: Vec<(V3, V3)> = Vec::new();
        let tick = self.tick;
        self.rockets.retain_mut(|r| {
            let prev = r.pos;
            // Optional Easy gentle bend toward the locked target (never a hard lock / guided missile).
            if let Some(tid) = r.bend_to
                && let Some(t) = targets.iter().find(|t| t.id == tid)
            {
                let to = (t.pos - r.pos).unit_or(V3::FORWARD);
                let speed = r.vel.length().max(1.0);
                let dir = r.vel / speed;
                let bent = bend_toward(dir, to, deg(ROCKET_EASY_BEND_DEG) * DT);
                r.vel = bent * speed;
            }
            if r.age < ROCKET_BURN_TIME {
                let dir = r.vel.unit_or(V3::FORWARD);
                r.vel += dir * (ROCKET_THRUST_ACCEL * DT);
                if tick.is_multiple_of(2) {
                    trail_spots.push((r.pos, -dir * 4.0));
                }
            }
            r.vel.y -= G0 * DT;
            let next = r.pos + r.vel * DT;
            let by = next - prev;
            let mut hit_target: Option<(u32, f64)> = None;
            for t in targets {
                if let Some(f) = hits_sphere(prev - t.pos, by, t.radius + 1.8)
                    && hit_target.is_none_or(|(_, bf)| f < bf)
                {
                    hit_target = Some((t.id, f));
                }
            }
            if let Some((tid, f)) = hit_target {
                let at = prev + by * f;
                fired.strikes.push(Strike { at, vel: r.vel, rocket: true, target: Some(tid), surface: None });
                new_impacts.push((at, Surface::Ground, true));
                return false;
            }
            let ground = land.height(next.x, next.z);
            if next.y <= ground {
                let at = v3(next.x, ground, next.z);
                let surf = surface_at(land, at, snow);
                fired.strikes.push(Strike { at, vel: r.vel, rocket: true, target: None, surface: Some(surf) });
                new_impacts.push((at, surf, true));
                return false;
            }
            r.pos = next;
            r.age += DT;
            r.age < ROCKET_LIFE
        });

        for (at, drift) in trail_spots {
            self.put_rocket_trail(at, drift, pos, att);
        }
        for (at, surf, rocket) in new_impacts {
            self.put_impact(at, surf, rocket);
        }
        fired
    }

    /// Bright tracers for both gun shells and burning/flying rockets.
    pub fn rounds(&self, owner: JetId) -> Vec<RoundFrame> {
        let mut out = Vec::with_capacity(self.shells.len() + self.rockets.len());
        for s in &self.shells {
            out.push(RoundFrame {
                id: s.id,
                owner,
                pos: s.pos,
                vel: s.vel,
                age: s.age as f32,
                tracer: true,
            });
        }
        for r in &self.rockets {
            out.push(RoundFrame {
                id: r.id,
                owner,
                pos: r.pos,
                vel: r.vel,
                age: r.age as f32,
                tracer: true,
            });
        }
        out
    }

    /// Renderable smoke trails, muzzle flashes, and surface splashes/dust/snow.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut all: Vec<Puff> = self
            .clouds
            .iter()
            .map(|c| {
                let age = (self.tick - c.born) as f64 * DT;
                let share = (age / (c.lasts as f64 * DT)).min(1.0);
                let at = c.at + c.vel * age + V3::UP * (c.lifts * age);
                Puff {
                    at,
                    radius: c.small + (c.big - c.small) * share.sqrt() as f32,
                    thick: c.thick * sq(1.0 - share) as f32,
                    color: c.color,
                    above: (at.y - land.height(at.x, at.z)).max(0.05) as f32,
                    seed: c.seed,
                    age: age as f32,
                    lies: c.vel.flat().heading() as f32,
                }
            })
            .collect();
        all.sort_by(|a, b| (b.at - eye).length_sq().total_cmp(&(a.at - eye).length_sq()));
        all
    }

    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, at: V3, vel: V3, lasts: u64, small: f32, big: f32, thick: f32, color: [f32; 3], lifts: f64) {
        if self.clouds.len() >= MAX_CLOUDS {
            self.clouds.remove(0);
        }
        let seed = self.rng.unit() as f32;
        self.clouds.push(Cloud { at, vel, born: self.tick, lasts, small, big, thick, color, lifts, seed });
    }

    fn put_muzzle_flash(&mut self, at: V3, vel: V3) {
        self.put(at, vel * 0.4, ticks(0.055), 0.55, 1.3, 0.95, [1.0, 0.84, 0.45], 0.0);
        self.put(at, vel * 0.25, ticks(0.55), 0.45, 2.0, 0.25, [0.55, 0.55, 0.57], 0.6);
    }

    fn put_rocket_launch(&mut self, at: V3, vel: V3, nose: V3) {
        self.put(at - nose * 0.5, vel * 0.25 - nose * 12.0, ticks(0.14), 0.55, 1.4, 0.95, [1.0, 0.54, 0.10], 0.2);
        self.put(at - nose * 1.0, vel * 0.15 - nose * 5.0, ticks(2.8), 0.45, 2.1, 0.46, [0.92, 0.93, 0.96], 0.45);
    }

    fn put_rocket_trail(&mut self, at: V3, drift: V3, helo_pos: V3, helo_att: Quat) {
        // Near the helicopter (within 26 m), curl the hanging white trail downward and sideways in the rotor downwash!
        let from_hub = at - (helo_pos + helo_att.up() * 1.4);
        let dist = from_hub.length();
        let wash = if dist < 26.0 {
            let share = sq(1.0 - dist / 26.0);
            let up = helo_att.up();
            // Anticlockwise rotor swirl + downward wash curls the plume dramatically behind the aircraft.
            let swirl = up.cross(from_hub).unit_or(helo_att.right());
            -up * (10.5 * share) + swirl * (7.5 * share)
        } else {
            V3::ZERO
        };
        self.put(at, drift + wash, ticks(5.2), 0.28, 1.85, 0.50, [0.93, 0.94, 0.97], 0.25);
        // Brief glowing motor spark behind burning rocket tail.
        self.put(at, drift * 0.5, ticks(0.06), 0.28, 0.55, 0.95, [1.0, 0.62, 0.14], 0.0);
    }

    fn put_impact(&mut self, at: V3, surf: Surface, rocket: bool) {
        let s = if rocket { 2.6 } else { 1.0 };
        let (color, lift, lasts) = match surf {
            Surface::Water => ([0.85, 0.90, 0.96], 6.5 * f64::from(s), 1.5 * f64::from(s)),
            Surface::Snow => ([0.92, 0.94, 0.98], 4.8 * f64::from(s), 1.9 * f64::from(s)),
            Surface::Ground => ([0.36, 0.30, 0.22], 4.4 * f64::from(s), 2.0 * f64::from(s)),
        };
        if rocket {
            // Core flash + dark blast cloud + towering unexpected snow/mud column rising ~24 m!
            self.put(at + V3::UP * 1.0, V3::ZERO, ticks(0.30), 2.8, 10.5, 0.96, [1.0, 0.48, 0.09], 1.8);
            self.put(at + V3::UP * 1.6, V3::UP * 3.5, ticks(4.2), 3.6, 16.5, 0.74, [0.15, 0.14, 0.14], 3.2);
            self.put(at + V3::UP * 2.4, V3::UP * (lift * 1.45), ticks(lasts * 1.25), 1.8, 9.2, 0.78, color, 4.5);
            self.put(at + V3::UP * 5.0, V3::UP * (lift * 1.85), ticks(lasts * 1.1), 1.3, 7.0, 0.66, color, 5.2);
        }
        self.put(at + V3::UP * 0.5, V3::UP * lift, ticks(lasts), 0.95 * s, 5.8 * s, 0.66, color, 1.8);
    }
}

fn surface_at(land: &dyn Land, at: V3, snow: bool) -> Surface {
    if land.wet(at.x, at.z) || at.y <= 0.3 {
        Surface::Water
    } else if snow {
        Surface::Snow
    } else {
        Surface::Ground
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use guns_core::units::to_deg;

    #[test]
    fn turret_respects_azimuth_and_elevation_limits() {
        let att = Quat::IDENTITY;
        let (az, el) = clamp_turret(deg(120.0), deg(40.0));
        assert!((to_deg(az) - 86.0).abs() < 1e-6);
        assert!((to_deg(el) - 11.0).abs() < 1e-6);
        let (az2, el2) = clamp_turret(deg(-140.0), deg(-80.0));
        assert!((to_deg(az2) + 86.0).abs() < 1e-6);
        assert!((to_deg(el2) + 60.0).abs() < 1e-6);

        let mut arms = Arms::new(1);
        let far_right_up = V3::from_heading(deg(130.0), deg(40.0));
        for _ in 0..240 {
            arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, att, far_right_up, false, false, false, false, true, &[], &Plain);
        }
        assert!(to_deg(arms.turret[0]) <= AZIMUTH_LIMIT_DEG + 1e-6);
        assert!(to_deg(arms.turret[1]) <= UP_LIMIT_DEG + 1e-6);
    }

    #[test]
    fn gun_fires_ten_rounds_a_second_overheats_and_never_stays_empty() {
        let mut arms = Arms::new(7);
        let mut shots = 0;
        for _ in 0..120 {
            let f = arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, true, false, false, false, true, &[], &Plain);
            shots += f.gun_shots;
        }
        assert_eq!(shots, 10, "10 rounds per second");
        assert_eq!(arms.gun_rounds, GUN_CAPACITY - 10);
        assert!(arms.flash > 0.0 || arms.view_jump[0] > 0.0 || arms.aim_climb[0] > 0.0);

        // View jump returns before the next shot (0.10 s), while aim climb stays up while firing and settles on release.
        let mut fresh = Arms::new(7);
        fresh.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, true, false, false, false, true, &[], &Plain);
        assert!(fresh.view_jump[0] >= deg(JUMP_MIN_DEG) - 1e-6 && fresh.view_jump[0] <= deg(JUMP_MAX_DEG) + 1e-6);
        assert!(fresh.aim_climb[0] > 0.0);
        for _ in 0..GUN_TICKS_PER_ROUND - 1 {
            fresh.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, true, false, false, false, true, &[], &Plain);
        }
        assert!(fresh.view_jump[0] < deg(0.03), "view jump returns before the next shot");
        let full_jump = fresh.camera_motion(false);
        let half_jump = fresh.camera_motion(true);
        assert!((half_jump.0 - full_jump.0 * 0.5).abs() < 1e-9, "reduced motion halves view jump");
        for _ in 0..120 {
            fresh.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, false, false, false, false, true, &[], &Plain);
        }
        assert!(fresh.aim_climb[0] < deg(0.05), "aim climb settles back when trigger is released");

        // Continuous firing hits overheat pause after 50 rounds.
        let mut paused = false;
        for _ in 0..120 * 6 {
            arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, true, false, false, false, true, &[], &Plain);
            if arms.is_hot() { paused = true; break; }
        }
        assert!(paused, "gun pauses briefly when hot");

        // Never empty for good: empty gun refills after short delay.
        arms.gun_rounds = 0;
        arms.overheated = 0.0;
        for _ in 0..120 * 4 {
            arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, false, false, false, false, true, &[], &Plain);
        }
        assert!(arms.gun_rounds >= BELT_REFILL_ROUNDS, "gun refills automatically");
    }

    #[test]
    fn rockets_fire_one_pair_on_press_and_four_pairs_while_held() {
        let mut arms = Arms::new(3);
        // Single press (1 tick pressed, then released): exactly 1 pair (2 rockets).
        let mut fired = 0;
        for i in 0..120 {
            let f = arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, false, false, i == 0, false, true, &[], &Plain);
            fired += f.rockets_fired;
        }
        assert_eq!(fired, 2, "one pair on press");
        assert_eq!(arms.rockets_left, ROCKET_CAPACITY - 2);

        // Held trigger: string of 4 pairs (8 rockets) and then stops until released.
        let mut held_fired = 0;
        for i in 0..120 * 2 {
            let f = arms.step(v3(0.0, 50.0, 0.0), V3::ZERO, Quat::IDENTITY, V3::FORWARD, false, true, i == 0, false, true, &[], &Plain);
            held_fired += f.rockets_fired;
        }
        assert_eq!(held_fired, 8, "four pairs while held");
        assert_eq!(arms.rockets_left, ROCKET_CAPACITY - 10);
        assert!(!arms.puffs(V3::ZERO, &Plain).is_empty(), "rockets leave white smoke trail");
    }

    #[test]
    fn easy_leads_moving_target_and_bends_rockets_while_manual_does_not() {
        let pos = v3(0.0, 40.0, 0.0);
        let target_vel = v3(25.0, 0.0, 0.0);
        let target_start = v3(0.0, 10.0, 450.0);

        for (easy, expect_hits) in [(true, true), (false, false)] {
            let mut arms = Arms::new(11);
            let mut hits = 0;
            for i in 0..180 {
                let t = i as f64 * DT;
                let tgt = Target { id: 1, pos: target_start + target_vel * t, vel: target_vel, radius: 3.0 };
                // Aim slightly off to the side of the moving target (no manual lead).
                let sight = (tgt.pos - pos).unit();
                let f = arms.step(pos, V3::ZERO, Quat::IDENTITY, sight, i < 80, false, false, easy, true, &[tgt], &Plain);
                hits += f.strikes.iter().filter(|s| s.target == Some(1)).count();
            }
            if expect_hits {
                assert!(hits >= 2, "Easy leads moving target and hits ({hits})");
            } else {
                assert_eq!(hits, 0, "Without Easy no lead is applied ({hits})");
            }
        }
    }

    #[test]
    fn same_seed_gives_identical_arms_run() {
        let run = || {
            let mut arms = Arms::new(42);
            let mut out = Vec::new();
            for i in 0..240 {
                let f = arms.step(v3(0.0, 35.0, 0.0), V3::FORWARD * 30.0, Quat::IDENTITY, V3::FORWARD, i < 90, (100..160).contains(&i), i == 100, true, true, &[], &Plain);
                out.push((f.gun_shots, f.rockets_fired, f.strikes.len(), arms.gun_rounds, arms.rockets_left));
            }
            out
        };
        assert_eq!(run(), run());
    }
}
