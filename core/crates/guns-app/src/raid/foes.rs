//! Unmanned red machines of the Turnagain Arm raid.
//!
//! Five kinds, all red with pale markings and readable silhouettes from 1 km against snow:
//! walkers on two legs, tracked amphibious hulls, hovering drone trios, mud-flat gun towers,
//! and the four-legged walking crane whose four knees must be shot.
//!
//! Every foe checks terrain and tree/barn line of sight before aiming: a thin red light
//! tracks the player for two full seconds before any shot can leave, and ducking behind a
//! ridge, barn, or treeline breaks lock immediately.

use super::arms::{ROCKET_BLAST, Strike, Target};
use crate::land::Land;
use guns_core::frame::RoundFrame;
use guns_core::math::{G0, PI, asin, cos, lag, sin, sin_cos, smoothstep, sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, JetId, Quat, Rng, V3, v3};
use guns_render::guns_life::{Body, Puff, Shape};
use guns_render::models::living::raiders::{
    CRANE_KNEES_AT, CRANE_SPARK_AT, DRONE_SPARK_AT, HULL_RUNOFF, HULL_SPARK_AT, TOWER_SPARK_AT,
    WALKER_SPARK_AT, crane_knees,
};

/// Active foe limits per budgets.md: at most 24 on TV/Mac, 12 on Web.
pub const MAX_FOES_TV: usize = 24;
pub const MAX_FOES_WEB: usize = 12;
pub const MAX_FOES: usize = if cfg!(target_arch = "wasm32") { MAX_FOES_WEB } else { MAX_FOES_TV };

/// Base reaction seconds after clear line of sight before a machine opens fire (up to 1.25x for wide turret slew). (judgement)
pub const REACT_SECONDS: f64 = 0.60;
/// Starting aim offset beside the player on fresh sight, degrees; walks in toward `AIM_FLOOR_DEG`. (judgement)
pub const WALK_IN_START_DEG: f64 = 6.5;
/// Tightest aim offset once a machine has tracked the player in the open, degrees. (judgement)
pub const AIM_FLOOR_DEG: f64 = 0.5;
/// Maximum range at which machines spot and aim at the helicopter, metres. (judgement)
pub const SIGHT_RANGE: f64 = 650.0;
/// Speed of incoming machine fire so it can be clearly seen coming, m/s. (judgement)
pub const FOE_SHOT_SPEED: f64 = 165.0;
/// Hit radius of the player's helicopter against incoming enemy fire, metres. (judgement: tandem fuselage cross-section)
const PLAYER_HIT_RADIUS: f64 = 2.6;
const PLAYER_HIT_RADIUS_EASY: f64 = 1.9;

/// High-contrast red paint with pale markings, readable at 1 km against snow.
pub const RED: [f32; 3] = [0.68, 0.055, 0.025];
pub const RED_DARK: [f32; 3] = [0.36, 0.030, 0.015];
pub const PALE: [f32; 3] = [0.90, 0.87, 0.78];
pub const KNEE_LIT: [f32; 3] = [0.96, 0.74, 0.18];
pub const FLASH: [f32; 3] = [1.0, 0.34, 0.08];
pub const WRECK: [f32; 3] = [0.065, 0.050, 0.045];

const MAX_PUFFS: usize = 260;
const MAX_DEBRIS: usize = 48;

/// The five unmanned machine classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Two-legged striding robot.
    Walker,
    /// Tracked amphibious carrier hull that brings walkers ashore.
    Hull,
    /// Hovering quad/twin-rotor drone, deployed in groups of three.
    Drone,
    /// Tall gun tower standing on the mud flats.
    Tower,
    /// Huge four-legged walking crane; requires all four knees to be shot.
    Crane,
}

impl Kind {
    pub fn hp(self) -> u16 {
        match self {
            Kind::Drone => 2,
            Kind::Walker => 3,
            Kind::Hull => 7,
            Kind::Tower => 10,
            Kind::Crane => 16,
        }
    }

    pub fn radius(self) -> f64 {
        match self {
            Kind::Drone => 3.2,
            Kind::Walker => 3.2,
            Kind::Hull => 5.5,
            Kind::Tower => 4.8,
            Kind::Crane => 7.0,
        }
    }

    pub fn eye_height(self) -> f64 {
        match self {
            Kind::Drone => 0.6,
            Kind::Walker => 5.6,
            Kind::Hull => 4.0,
            Kind::Tower => 12.9,
            Kind::Crane => 21.0,
        }
    }

    pub fn speed(self) -> f64 {
        match self {
            Kind::Walker => 4.8,
            Kind::Hull => 6.2,
            Kind::Drone => 18.0,
            Kind::Tower => 0.0,
            Kind::Crane => 3.0,
        }
    }

    /// Aim walk-in time constant from 6.5 deg down to 0.5 deg, seconds (0.3 to 0.9 s). (judgement)
    pub fn aim_tau(self) -> f64 {
        match self {
            Kind::Tower => 0.35,
            Kind::Crane => 0.45,
            Kind::Hull => 0.70,
            Kind::Drone => 0.80,
            Kind::Walker => 0.90,
        }
    }

    /// Interval between individual rounds inside a burst, seconds. (judgement)
    pub fn burst_step(self) -> f64 {
        match self {
            Kind::Tower => 0.22,
            Kind::Crane => 0.20,
            Kind::Hull => 0.26,
            Kind::Drone => 0.28,
            Kind::Walker => 0.32,
        }
    }
}

/// Knee offsets for the 32 m four-legged walking crane in body axes, matching `CRANE_KNEES_AT`.
pub const CRANE_KNEES: [V3; 4] = [
    v3(CRANE_KNEES_AT[0][0] as f64, CRANE_KNEES_AT[0][1] as f64, CRANE_KNEES_AT[0][2] as f64),
    v3(CRANE_KNEES_AT[1][0] as f64, CRANE_KNEES_AT[1][1] as f64, CRANE_KNEES_AT[1][2] as f64),
    v3(CRANE_KNEES_AT[2][0] as f64, CRANE_KNEES_AT[2][1] as f64, CRANE_KNEES_AT[2][2] as f64),
    v3(CRANE_KNEES_AT[3][0] as f64, CRANE_KNEES_AT[3][1] as f64, CRANE_KNEES_AT[3][2] as f64),
];
/// HP of each of the crane's four knees (gun hits = 1, rocket hits = 4).
pub const KNEE_HP: u16 = 4;

/// Encode a target ID for [`super::arms::Target`].
/// Crane knees get `foe_id * 8 + 1 + knee_idx`; normal foes get `foe_id * 8`; shore props get `prop_id * 8 + 7`.
pub fn foe_target_id(foe_id: u32) -> u32 {
    foe_id * 8
}
pub fn knee_target_id(foe_id: u32, knee: usize) -> u32 {
    foe_id * 8 + 1 + knee as u32
}
pub fn prop_target_id(prop_id: u32) -> u32 {
    prop_id * 8 + 7
}
pub fn decode_target_id(tid: u32) -> (u32, Option<usize>) {
    let rem = (tid % 8) as usize;
    (tid / 8, if rem == 0 || rem == 7 { None } else { Some(rem - 1) })
}
pub fn is_prop_target_id(tid: u32) -> bool {
    tid % 8 == 7
}

/// Destructible shore props placed beside enemy groups that reward sharp shooting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    /// Red fuel drums beside the gun towers: blasts nearby towers when shot.
    FuelDrums,
    /// Stack of enemy supply crates on the landing beach: blasts nearby walkers/hulls.
    Crates,
    /// Enemy red pontoon/assault bridge: collapses and slows advancing ground units.
    Bridge,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub id: u32,
    pub kind: PropKind,
    pub pos: V3,
    pub heading: f64,
    pub hp: u16,
    pub alive: bool,
}

impl Prop {
    pub fn blast(&self) -> (f64, u16) {
        match self.kind {
            PropKind::FuelDrums => (30.0, 9),
            PropKind::Crates => (25.0, 6),
            PropKind::Bridge => (24.0, 4),
        }
    }

    pub fn radius(&self) -> f64 {
        match self.kind {
            PropKind::FuelDrums => 3.5,
            PropKind::Crates => 3.8,
            PropKind::Bridge => 5.5,
        }
    }
}

/// One enemy machine (alive or lying fallen as a smoking wreck).
#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub number: u16,
    pub kind: Kind,
    pub pos: V3,
    pub vel: V3,
    pub heading: f64,
    pub turret_yaw: f64,
    pub hp: u16,
    /// Only used by [`Kind::Crane`]: HP remaining on each of the 4 knees.
    pub knees: [u16; 4],
    /// Ground elevation beneath each of the crane's four feet so legs never float on slopes.
    pub foot_y: [f64; 4],
    pub alive: bool,
    /// Waypoints along shore/road/railway toward the town.
    pub route: Vec<[f64; 2]>,
    pub waypoint: usize,
    /// Hover offset for drones (height AGL & orbit phase).
    pub hover_agl: f64,
    pub phase: f64,
    /// Continuous seconds with clear LOS to the player (must exceed `react_time` before firing).
    pub seen_time: f64,
    /// Required reaction delay for this sighting (`0.60..=0.75 s` based on gun slew angle).
    pub react_time: f64,
    /// Current walk-in aim offset in radians (starts at 6.5 deg, decays toward 0.5 deg).
    pub aim_error: f64,
    /// Azimuth/elevation unit direction of the walk-in miss offset for this engagement.
    pub aim_side: [f64; 2],
    /// Shots fired in the current burst, and total shots fired in this clear-sight engagement.
    pub burst_shots: u8,
    pub engaged_shots: u32,
    /// True only when LOS was confirmed on the most recent tick.
    pub has_los: bool,
    /// Whether this foe has previously spotted the player and may suppress their last seen spot.
    pub had_sight: bool,
    /// Last seen player position and velocity (used for blind suppression after losing LOS).
    pub last_seen_pos: V3,
    pub last_seen_vel: V3,
    /// Remaining blind suppression time (`0.7..=1.6 s`) and elapsed suppression time.
    pub suppress_left: f64,
    pub suppress_elapsed: f64,
    /// True on ticks when this machine holds one of the 2 (or 3 non-Easy) earnest shooter slots.
    pub earnest: bool,
    /// Cooldown until next shot or end of burst rest, seconds.
    pub fire_cd: f64,
    /// Flash timer when hit, seconds.
    pub flash: f64,
    /// Fall animation progress `0..=1` after destruction, and fall direction.
    pub fall: f64,
    pub fall_roll: f64,
    pub fall_pitch: f64,
    /// Whether a Hull has already deployed its shore walkers.
    pub deployed: bool,
    /// Whether this unit has reached town and knocked over a fence.
    pub reached_town: bool,
    /// Distance travelled in metres (drives Hull track cleats, Walker stride, Crane 4-beat crawl).
    pub track_dist: f64,
    /// Hull front bow ramp deployment (`0` upright in water, `1` folded flat ashore).
    pub ramp: f64,
    /// Tower telescoping mast lift (`0` stowed 6.2 m, `1` raised 14.4 m).
    pub lift: f64,
    /// Tower barrel pitch elevation, radians.
    pub barrel_elev: f64,
    /// Walker hit stagger (`0..=1`, decays smoothly) and whether hit armour plate has blown off.
    pub hit_stagger: f64,
    pub damaged: bool,
    /// Drone lean pitch and bank roll, radians.
    pub pitch: f64,
    pub bank: f64,
}

impl Foe {
    pub fn new(id: u32, number: u16, kind: Kind, pos: V3, route: Vec<[f64; 2]>, phase: f64) -> Self {
        let heading = route
            .first()
            .map_or(0.0, |&[rx, rz]| v3(rx - pos.x, 0.0, rz - pos.z).heading());
        Self {
            id,
            number,
            kind,
            pos,
            vel: V3::ZERO,
            heading,
            turret_yaw: heading,
            hp: kind.hp(),
            knees: if kind == Kind::Crane { [KNEE_HP; 4] } else { [0; 4] },
            foot_y: [pos.y; 4],
            alive: true,
            route,
            waypoint: 0,
            hover_agl: if kind == Kind::Drone { 14.0 + (id % 3) as f64 * 3.5 } else { 0.0 },
            phase,
            seen_time: 0.0,
            react_time: REACT_SECONDS,
            aim_error: deg(WALK_IN_START_DEG),
            aim_side: [if id.is_multiple_of(2) { 1.0 } else { -1.0 }, if id.is_multiple_of(3) { 0.35 } else { -0.25 }],
            burst_shots: 0,
            engaged_shots: 0,
            has_los: false,
            had_sight: false,
            last_seen_pos: V3::ZERO,
            last_seen_vel: V3::ZERO,
            suppress_left: 0.0,
            suppress_elapsed: 0.0,
            earnest: false,
            fire_cd: 0.0,
            flash: 0.0,
            fall: 0.0,
            fall_roll: if id.is_multiple_of(2) { 1.0 } else { -1.0 },
            fall_pitch: if id.is_multiple_of(3) { 0.6 } else { -0.4 },
            deployed: false,
            reached_town: false,
            track_dist: 0.0,
            ramp: 0.0,
            lift: if kind == Kind::Tower { 1.0 } else { 0.0 },
            barrel_elev: 0.12,
            hit_stagger: 0.0,
            damaged: false,
            pitch: 0.12,
            bank: 0.0,
        }
    }

    /// World position of the machine's targeting sensor / weapon muzzle.
    pub fn eye(&self) -> V3 {
        let h = match self.kind {
            Kind::Tower => 5.75 + 7.20 * self.lift,
            Kind::Crane => if self.intact_knees() <= 2 { 14.5 } else { 21.0 },
            _ => self.kind.eye_height(),
        };
        self.pos + V3::UP * h
    }

    /// World position of one of the crane's four feet, planted onto the ground elevation.
    pub fn foot_pos(&self, idx: usize) -> V3 {
        let yaw_rot = Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        let sx = if (idx & 1) != 0 { 7.8 } else { -7.8 };
        let sz = if idx >= 2 { -7.8 } else { 7.8 };
        let p = self.pos + yaw_rot.rotate(v3(sx, 0.0, sz));
        v3(p.x, self.foot_y[idx], p.z)
    }

    /// World position of one of the crane's four glowing knee cores, matching `pose.wgsl`.
    pub fn knee_pos(&self, idx: usize) -> V3 {
        let rot = Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        let kneeling = self.intact_knees() <= 2;
        let drop = if kneeling { 3.8 } else { 0.0 };
        let local = v3(CRANE_KNEES[idx].x, CRANE_KNEES[idx].y - drop, CRANE_KNEES[idx].z);
        self.pos + rot.rotate(local)
    }

    /// Refresh all four foot elevations from terrain so feet stay grounded on slopes.
    pub fn plant_feet(&mut self, land: &dyn Land) {
        if self.kind != Kind::Crane { return; }
        let yaw_rot = Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        for k in 0..4 {
            let sx = if (k & 1) != 0 { 7.8 } else { -7.8 };
            let sz = if k >= 2 { -7.8 } else { 7.8 };
            let p = self.pos + yaw_rot.rotate(v3(sx, 0.0, sz));
            self.foot_y[k] = land.height(p.x, p.z);
        }
    }

    /// Local-space spark origin for damaged machinery, transformed to world space.
    pub fn spark_pos(&self) -> V3 {
        let p = match self.kind {
            Kind::Walker => WALKER_SPARK_AT,
            Kind::Hull => HULL_SPARK_AT,
            Kind::Drone => DRONE_SPARK_AT,
            Kind::Tower => TOWER_SPARK_AT,
            Kind::Crane => CRANE_SPARK_AT,
        };
        let rot = Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0);
        self.pos + rot.rotate(v3(p[0] as f64, p[1] as f64, p[2] as f64))
    }

    /// Number of intact knees on a crane.
    pub fn intact_knees(&self) -> usize {
        self.knees.iter().filter(|&&h| h > 0).count()
    }
}

/// A visible incoming bolt fired by a machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnemyShot {
    pub id: u32,
    pub from_foe: u32,
    pub pos: V3,
    pub vel: V3,
    pub age: f64,
}

/// A thin red targeting light from a machine that has spotted the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub from: V3,
    pub to: V3,
    /// 0..=1 lock progress; at 1.0 the machine is ready to shoot.
    pub strength: f32,
    /// How loudly it is drawn, 0 to 1: rising until the first shot, and then out of the way of the picture.
    pub warns: f32,
}

/// A flying piece of debris knocked off a machine when hit or destroyed.
#[derive(Clone, Copy, Debug)]
struct Debris {
    shape: Shape,
    pos: V3,
    vel: V3,
    rot: Quat,
    spin: V3,
    tint: [f32; 3],
    scale: f32,
    age: f64,
}

#[derive(Clone, Copy, Debug)]
struct SmokePuff {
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

/// One tick's outcomes from stepping all foes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepOut {
    /// Player was struck by enemy fire this tick.
    pub player_hits: u32,
    /// Unit world direction from the player toward the incoming shot that struck this tick.
    pub hit_from: Option<V3>,
    /// Number of enemy machines destroyed this tick.
    pub kills: u32,
    /// Number of enemy machines (or crane knees) hit this tick.
    pub foe_hits: u32,
    /// Armour classes struck this tick: `[light (drone), medium (walker), heavy (hull/tower/crane)]`.
    pub hit_armour: [bool; 3],
    /// World position of the last machine destroyed this tick (for group-finale debris burst).
    pub last_kill_at: Option<(V3, Kind)>,
    /// A crane knee was knocked out this tick.
    pub knee_broken: bool,
    /// A town fence was knocked down this tick.
    pub fence_broken: bool,
    /// A helpful shore prop (fuel drums, crates, or enemy bridge) was blown up this tick.
    pub prop_blown: Option<PropKind>,
    /// Enemy shot fired this tick.
    pub foe_shots: u32,
}

/// Clear line of sight between `from` and `to` over exact terrain/ridges, barns (`roof`), and treelines (`canopy`).
pub fn has_line_of_sight(from: V3, to: V3, land: &dyn Land) -> bool {
    let delta = to - from;
    let dist = delta.length();
    if dist < 20.0 {
        return true;
    }
    let samples = ((dist / 28.0).ceil() as usize).clamp(4, 48);
    for i in 1..samples {
        let t = i as f64 / samples as f64;
        // Skip immediate neighbourhood of endpoints so terrain/base at the machine doesn't self-block.
        if t * dist < 14.0 || (1.0 - t) * dist < 14.0 {
            continue;
        }
        let p = from + delta * t;
        let ground = land.height(p.x, p.z);
        if p.y <= ground + 0.6 {
            return false;
        }
        // Barns, buildings, and solid structures block sight.
        if p.y <= land.roof(p.x, p.z, 5.0) {
            return false;
        }
        // Dense rows of spruce / birch trees block sight.
        let tree = land.canopy(p.x, p.z);
        if tree > 0.0 && p.y <= ground + tree {
            return false;
        }
    }
    true
}

/// Collection of active machines, fallen wrecks, enemy fire, targeting beams, debris, and broken fences.
#[derive(Clone, Debug)]
pub struct Foes {
    pub list: Vec<Foe>,
    /// Destructible shore helpers (fuel drums, crate stacks, enemy bridges).
    pub props: Vec<Prop>,
    /// True once an enemy bridge has been blown up, slowing advancing ground machines.
    pub bridge_broken: bool,
    pub shots: Vec<EnemyShot>,
    pub beams: Vec<Beam>,
    debris: Vec<Debris>,
    puffs: Vec<SmokePuff>,
    /// Fallen fence positions at the edge of town (never permanent destruction).
    pub broken_fences: Vec<(V3, f64)>,
    tick: u64,
    next_id: u32,
    next_prop_id: u32,
    next_shot_id: u32,
    rng: Rng,
}

impl Foes {
    pub fn new(seed: u64) -> Self {
        Self {
            list: Vec::new(),
            props: Vec::new(),
            bridge_broken: false,
            shots: Vec::new(),
            beams: Vec::new(),
            debris: Vec::new(),
            puffs: Vec::new(),
            broken_fences: Vec::new(),
            tick: 0,
            next_id: 1,
            next_prop_id: 1,
            next_shot_id: 100_000,
            rng: Rng::stream(seed, "raid foes", 0),
        }
    }

    /// Spawn a destructible shore prop (fuel drums, crates, or enemy bridge).
    pub fn spawn_prop(&mut self, kind: PropKind, pos: V3, heading: f64, land: &dyn Land) -> u32 {
        let id = self.next_prop_id;
        self.next_prop_id += 1;
        let hp = match kind {
            PropKind::FuelDrums => 2,
            PropKind::Crates => 2,
            PropKind::Bridge => 4,
        };
        let at = v3(pos.x, land.height(pos.x, pos.z), pos.z);
        self.props.push(Prop { id, kind, pos: at, heading, hp, alive: true });
        id
    }

    /// Count of currently alive machines.
    pub fn alive_count(&self) -> usize {
        self.list.iter().filter(|f| f.alive).count()
    }

    /// Spawn a machine if within the platform cap (`MAX_FOES`). Returns its id.
    pub fn spawn(&mut self, kind: Kind, pos: V3, route: Vec<[f64; 2]>, land: &dyn Land) -> Option<u32> {
        if self.alive_count() >= MAX_FOES {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        let ground = land.height(pos.x, pos.z);
        let at = if kind == Kind::Drone {
            v3(pos.x, ground + 14.0 + (id % 3) as f64 * 3.5, pos.z)
        } else {
            v3(pos.x, ground, pos.z)
        };
        let phase = self.rng.unit() * (2.0 * PI);
        let number = ((id * 7 + 11) % 90 + 10) as u16;
        let mut foe = Foe::new(id, number, kind, at, route, phase);
        foe.plant_feet(land);
        self.list.push(foe);
        Some(id)
    }

    /// Spawn a hovering trio of 3 drones in triangular formation.
    pub fn spawn_drone_trio(&mut self, center: V3, route: Vec<[f64; 2]>, land: &dyn Land) {
        let offsets = [v3(0.0, 0.0, 14.0), v3(-16.0, 4.0, -10.0), v3(16.0, -2.0, -10.0)];
        for off in offsets {
            self.spawn(Kind::Drone, center + off, route.clone(), land);
        }
    }

    /// Build the list of live weapon targets (crane exposes its 4 intact knees; shore props are also shootable).
    pub fn targets(&self) -> Vec<Target> {
        let mut out = Vec::with_capacity(self.list.len() + self.props.len() + 4);
        for f in &self.list {
            if !f.alive { continue; }
            if f.kind == Kind::Crane {
                for i in 0..4 {
                    if f.knees[i] > 0 {
                        out.push(Target {
                            id: knee_target_id(f.id, i),
                            pos: f.knee_pos(i),
                            vel: f.vel,
                            radius: 3.0,
                        });
                    }
                }
            } else {
                out.push(Target {
                    id: foe_target_id(f.id),
                    pos: f.pos + V3::UP * (f.kind.eye_height() * 0.65),
                    vel: f.vel,
                    radius: f.kind.radius(),
                });
            }
        }
        for p in &self.props {
            if !p.alive { continue; }
            out.push(Target {
                id: prop_target_id(p.id),
                pos: p.pos + V3::UP * 1.6,
                vel: V3::ZERO,
                radius: p.radius(),
            });
        }
        out
    }

    /// Apply player weapon strikes (gun & rocket impacts + rocket splash damage).
    pub fn apply_strikes(&mut self, strikes: &[Strike], out: &mut StepOut) {
        let mut events: Vec<(V3, Kind, bool, bool)> = Vec::new();
        let armour_slot = |k: Kind| match k {
            Kind::Drone => 0,
            Kind::Walker => 1,
            Kind::Hull | Kind::Tower | Kind::Crane => 2,
        };
        let mut blasts: Vec<(V3, f64, u16)> = Vec::new();
        for s in strikes {
            let dmg: u16 = if s.rocket { 5 } else { 1 };
            if let Some(tid) = s.target {
                if is_prop_target_id(tid) {
                    let pid = tid / 8;
                    if let Some(p) = self.props.iter_mut().find(|p| p.id == pid && p.alive) {
                        p.hp = p.hp.saturating_sub(dmg);
                        out.foe_hits += 1;
                        out.hit_armour[2] = true;
                        if p.hp == 0 {
                            p.alive = false;
                            let (rad, bdmg) = p.blast();
                            blasts.push((p.pos + V3::UP * 1.5, rad, bdmg));
                            out.prop_blown = Some(p.kind);
                            if p.kind == PropKind::Bridge {
                                self.bridge_broken = true;
                            }
                        }
                    }
                } else {
                    let (fid, knee) = decode_target_id(tid);
                    if let Some(f) = self.list.iter_mut().find(|f| f.id == fid && f.alive) {
                        f.flash = 0.16;
                        f.damaged = true;
                        f.hit_stagger = 1.0;
                        out.foe_hits += 1;
                        out.hit_armour[armour_slot(f.kind)] = true;
                        if let Some(k) = knee {
                            if f.knees[k] > 0 {
                                f.knees[k] = f.knees[k].saturating_sub(dmg);
                                let broke = f.knees[k] == 0;
                                if broke { out.knee_broken = true; }
                                let killed = f.knees.iter().all(|&h| h == 0);
                                if killed {
                                    f.alive = false;
                                    out.kills += 1;
                                    out.last_kill_at = Some((s.at, f.kind));
                                }
                                events.push((s.at, f.kind, killed || broke, killed));
                            }
                        } else {
                            f.hp = f.hp.saturating_sub(dmg);
                            let killed = f.hp == 0;
                            if killed {
                                f.alive = false;
                                out.kills += 1;
                                out.last_kill_at = Some((s.at, f.kind));
                            }
                            events.push((s.at, f.kind, killed, killed));
                        }
                    }
                }
            }
            // Rocket splash also detonates nearby shore props and damages foes & crane knees.
            if s.rocket {
                for p in &mut self.props {
                    if p.alive && (p.pos - s.at).length() < ROCKET_BLAST {
                        p.hp = 0;
                        p.alive = false;
                        let (rad, bdmg) = p.blast();
                        blasts.push((p.pos + V3::UP * 1.5, rad, bdmg));
                        out.prop_blown = Some(p.kind);
                        if p.kind == PropKind::Bridge {
                            self.bridge_broken = true;
                        }
                    }
                }
                for f in &mut self.list {
                    if !f.alive { continue; }
                    if f.kind == Kind::Crane {
                        for k in 0..4 {
                            if f.knees[k] > 0 && (f.knee_pos(k) - s.at).length() < ROCKET_BLAST {
                                f.knees[k] = f.knees[k].saturating_sub(3);
                                f.flash = 0.16;
                                f.damaged = true;
                                out.foe_hits += 1;
                                out.hit_armour[2] = true;
                                if f.knees[k] == 0 { out.knee_broken = true; }
                                if f.knees.iter().all(|&h| h == 0) {
                                    f.alive = false;
                                    out.kills += 1;
                                    out.last_kill_at = Some((f.knee_pos(k), f.kind));
                                    events.push((f.knee_pos(k), f.kind, true, true));
                                }
                            }
                        }
                    } else {
                        let center = f.pos + V3::UP * (f.kind.eye_height() * 0.6);
                        if (center - s.at).length() < ROCKET_BLAST && s.target != Some(foe_target_id(f.id)) {
                            f.hp = f.hp.saturating_sub(4);
                            f.flash = 0.16;
                            f.damaged = true;
                            f.hit_stagger = 1.0;
                            out.foe_hits += 1;
                            out.hit_armour[armour_slot(f.kind)] = true;
                            let killed = f.hp == 0;
                            if killed {
                                f.alive = false;
                                out.kills += 1;
                                out.last_kill_at = Some((center, f.kind));
                            }
                            events.push((center, f.kind, killed, killed));
                        }
                    }
                }
            }
        }
        // Apply secondary blasts from blown-up fuel drums, crate stacks, and bridges!
        for (center, radius, bdmg) in blasts {
            self.put_puff(center, V3::UP * 4.0, (0.55 / DT) as u64, 3.8, 16.0, 0.98, [1.0, 0.44, 0.08], 3.5);
            self.put_puff(center + V3::UP * 2.0, V3::UP * 5.0, (4.8 / DT) as u64, 4.0, 21.0, 0.78, [0.12, 0.11, 0.11], 4.0);
            for f in &mut self.list {
                if !f.alive { continue; }
                if f.kind == Kind::Crane {
                    for k in 0..4 {
                        if f.knees[k] > 0 && (f.knee_pos(k) - center).length() < radius {
                            f.knees[k] = f.knees[k].saturating_sub(bdmg);
                            f.flash = 0.22;
                            f.damaged = true;
                            out.foe_hits += 1;
                            if f.knees[k] == 0 { out.knee_broken = true; }
                            if f.knees.iter().all(|&h| h == 0) {
                                f.alive = false;
                                out.kills += 1;
                                out.last_kill_at = Some((f.knee_pos(k), f.kind));
                                events.push((f.knee_pos(k), f.kind, true, true));
                            }
                        }
                    }
                } else if (f.pos - center).length() < radius {
                    f.hp = f.hp.saturating_sub(bdmg);
                    f.flash = 0.22;
                    f.damaged = true;
                    f.hit_stagger = 1.0;
                    out.foe_hits += 1;
                    out.hit_armour[armour_slot(f.kind)] = true;
                    let killed = f.hp == 0;
                    if killed {
                        f.alive = false;
                        out.kills += 1;
                        out.last_kill_at = Some((f.pos, f.kind));
                    }
                    events.push((f.pos + V3::UP * 2.0, f.kind, true, killed));
                }
            }
        }
        for (at, kind, big, killed) in events {
            self.spark_and_debris(at, kind, big, killed);
        }
        // Last foe of a group: extra big Raider parts fly high and come tumbling down around it!
        if out.kills > 0 && self.alive_count() == 0 && let Some((at, kind)) = out.last_kill_at {
            self.group_finale_burst(at, kind);
        }
    }

    /// Advance every machine, LOS check, targeting beam, walk-in burst fire, crest suppression,
    /// earnest-shooter cap (2 with Easy, 3 without), debris, and smoke by 1/120 s.
    pub fn step(&mut self, player_pos: V3, player_vel: V3, player_alive: bool, easy: bool, land: &dyn Land) -> StepOut {
        self.tick += 1;
        let mut out = StepOut::default();
        self.beams.clear();
        self.puffs.retain(|p| self.tick - p.born < p.lasts);

        let mut new_walkers: Vec<(V3, Vec<[f64; 2]>)> = Vec::new();
        let mut smoke_spots: Vec<(V3, bool)> = Vec::new();
        let mut spark_spots: Vec<V3> = Vec::new();
        let mut runoff_spots: Vec<V3> = Vec::new();
        let mut new_fences: Vec<(V3, f64)> = Vec::new();
        // (foe_idx, kind, base_pos, muzzle, raw_dir, dist, blind_suppress)
        let mut shot_requests: Vec<(usize, Kind, V3, V3, V3, f64, bool)> = Vec::new();
        let tick = self.tick;

        // First pass: movement, terrain grounding, LOS update, reaction & suppression state.
        let mut ready_los: Vec<(usize, f64)> = Vec::new();
        for (idx, f) in self.list.iter_mut().enumerate() {
            f.flash = (f.flash - DT).max(0.0);
            f.hit_stagger = (f.hit_stagger - DT * 2.4).max(0.0);
            f.earnest = false;
            if !f.alive {
                // Fall over in a fun tumbling/toppling motion and stay lying there smoking.
                let fall_rate = match f.kind {
                    Kind::Crane => 0.45,
                    Kind::Tower => 0.72,
                    Kind::Drone => 1.0,
                    _ => 0.95,
                };
                if f.kind == Kind::Drone {
                    let g = land.height(f.pos.x, f.pos.z);
                    if f.pos.y > g + 0.6 {
                        f.vel.y -= G0 * DT;
                        f.pos += f.vel * DT;
                        f.pos.y = f.pos.y.max(g + 0.5);
                        f.fall = (f.fall + DT * 2.2).min(1.0);
                    } else {
                        f.vel = V3::ZERO;
                        f.fall = 1.0;
                    }
                } else {
                    f.fall = (f.fall + fall_rate * DT).min(1.0);
                    f.vel = V3::ZERO;
                }
                if tick.is_multiple_of(18) {
                    smoke_spots.push((f.pos + V3::UP * 1.4, f.kind == Kind::Crane));
                }
                continue;
            }

            f.phase += DT;
            // Movement along route toward the town.
            let spd = f.kind.speed();
            if spd > 0.0 && f.waypoint < f.route.len() {
                let [tx, tz] = f.route[f.waypoint];
                let to = v3(tx - f.pos.x, 0.0, tz - f.pos.z);
                let dist = to.length();
                if dist < 14.0 {
                    f.waypoint += 1;
                    if f.waypoint >= f.route.len() && !f.reached_town && f.kind != Kind::Drone {
                        f.reached_town = true;
                        new_fences.push((f.pos + V3::from_heading(f.heading, 0.0) * 4.0, f.heading));
                    }
                } else {
                    let dir = to / dist;
                    let goal_h = dir.heading();
                    let turn_delta = wrap_pi(goal_h - f.heading);
                    f.heading = wrap_pi(f.heading + turn_delta * lag(DT, 0.8));
                    let move_speed = if f.kind == Kind::Crane {
                        spd * (0.25 + 0.75 * (f.intact_knees() as f64 / 4.0))
                    } else if self.bridge_broken && matches!(f.kind, Kind::Walker | Kind::Hull) {
                        spd * 0.45
                    } else {
                        spd
                    };
                    f.vel = V3::from_heading(f.heading, 0.0) * move_speed;
                    f.pos += f.vel * DT;
                    f.track_dist += move_speed * DT;
                    if f.kind == Kind::Drone {
                        f.pitch = (move_speed / 24.0 * 0.34).clamp(0.0, 0.45);
                        f.bank = (turn_delta * 0.9).clamp(-0.48, 0.48);
                    }
                }
            } else if f.kind == Kind::Drone {
                // Patrol drones orbit gently once on station instead of freezing motionless.
                f.heading = wrap_pi(f.heading + 0.32 * DT);
                f.vel = V3::from_heading(f.heading, 0.0) * 7.5;
                f.pos += f.vel * DT;
                f.pitch = 0.14;
                f.bank = 0.18;
            } else {
                f.vel = V3::ZERO;
            }

            // Keep grounded units on terrain/shallow water and drones hovering smoothly.
            let ground = land.height(f.pos.x, f.pos.z);
            if f.kind == Kind::Drone {
                let bob = sin(f.phase * 1.6) * 2.2;
                let sway = cos(f.phase * 1.1) * 3.5;
                let side = V3::from_heading(f.heading + PI * 0.5, 0.0);
                f.pos += side * (sway * DT);
                let want_y = ground + f.hover_agl + bob;
                f.pos.y += (want_y - f.pos.y) * lag(DT, 0.6);
            } else {
                f.pos.y = ground;
                if f.kind == Kind::Crane {
                    f.plant_feet(land);
                }
                if f.kind == Kind::Hull {
                    let ashore = ground > 1.2 && !land.wet(f.pos.x, f.pos.z);
                    let want_ramp = if ashore { 1.0 } else { 0.0 };
                    f.ramp += (want_ramp - f.ramp) * lag(DT, 0.65);
                    if ground > 0.1 && ground < 3.5 && tick.is_multiple_of(14) {
                        let rot = Quat::from_heading_pitch_bank(f.heading, 0.0, 0.0);
                        let scupper = HULL_RUNOFF[(tick as usize / 14 + f.id as usize) % HULL_RUNOFF.len()];
                        runoff_spots.push(f.pos + rot.rotate(v3(scupper[0] as f64, scupper[1] as f64, scupper[2] as f64)));
                    }
                    if !f.deployed && ashore && f.ramp > 0.75 {
                        f.deployed = true;
                        let rest = f.route[f.waypoint.min(f.route.len())..].to_vec();
                        let fwd = V3::from_heading(f.heading, 0.0);
                        let right = V3::from_heading(f.heading + PI * 0.5, 0.0);
                        new_walkers.push((f.pos + fwd * 8.5 + right * 4.5, rest.clone()));
                        new_walkers.push((f.pos + fwd * 8.5 - right * 4.5, rest));
                    }
                }
            }

            if f.damaged && tick.is_multiple_of(22) {
                spark_spots.push(f.spark_pos());
            }
            if f.kind == Kind::Crane && tick.is_multiple_of(16) {
                for k in 0..4 {
                    if f.knees[k] == 0 {
                        smoke_spots.push((f.knee_pos(k), false));
                    }
                }
            }
            if f.kind == Kind::Tower {
                let d_flat = (player_pos - f.pos).flat().length();
                let want_lift = if player_alive && d_flat < 900.0 { 1.0 } else { 0.35 };
                f.lift += (want_lift - f.lift) * lag(DT, 1.4);
            }

            // Line-of-sight check over exact terrain, barns, and treelines.
            let eye = f.eye();
            let to_player = player_pos - eye;
            let dist = to_player.length();
            let had_los = f.has_los;
            if player_alive && dist < SIGHT_RANGE && dist > 18.0 {
                f.has_los = has_line_of_sight(eye, player_pos, land);
            } else {
                f.has_los = false;
            }

            if f.has_los {
                let aim_yaw = to_player.flat().heading();
                if !had_los {
                    // Fresh sighting: 0.6 s reaction, up to 1.25x longer the further the gun must turn.
                    let slew_frac = (wrap_pi(aim_yaw - f.turret_yaw).abs() / PI).min(1.0);
                    f.react_time = REACT_SECONDS * (1.0 + 0.25 * slew_frac);
                    f.seen_time = 0.0;
                    f.aim_error = deg(WALK_IN_START_DEG);
                    let ang = self.rng.unit() * (2.0 * PI);
                    let (sa, ca) = sin_cos(ang);
                    let sy = sa * 0.45;
                    let len = (ca * ca + sy * sy).sqrt().max(1e-6);
                    f.aim_side = [ca / len, sy / len];
                    f.burst_shots = 0;
                    f.engaged_shots = 0;
                    f.fire_cd = 0.0;
                    f.suppress_left = 0.0;
                    f.suppress_elapsed = 0.0;
                }
                f.seen_time += DT;
                f.last_seen_pos = player_pos;
                f.last_seen_vel = player_vel;
                if f.seen_time >= f.react_time * 0.65 {
                    f.had_sight = true;
                }
                f.turret_yaw = wrap_pi(f.turret_yaw + wrap_pi(aim_yaw - f.turret_yaw) * lag(DT, 0.30));
                if f.kind == Kind::Tower {
                    let want_el = asin((to_player.y / dist.max(1.0)).clamp(-0.25, 0.92)).clamp(-0.20, 1.15);
                    f.barrel_elev += (want_el - f.barrel_elev) * lag(DT, 0.30);
                }
                let strength = (f.seen_time / f.react_time.max(0.1)).clamp(0.0, 1.0) as f32;
                let since = (f.seen_time - f.react_time).max(0.0) as f32;
                let warns = (strength * strength * (1.15 - since).clamp(0.0, 1.0)).max(0.12);
                self.beams.push(Beam { from: eye, to: player_pos, strength, warns });
                if f.seen_time >= f.react_time {
                    // Walk-in aim error from 6.5 deg down to 0.5 deg while actively firing a burst (not during burst rest);
                    // moving across the foe's line of sight opens it back up so lateral movement always saves you.
                    if f.burst_shots > 0 || f.fire_cd <= 0.0 {
                        let los_u = to_player / dist.max(1.0);
                        let cross_v = (player_vel - los_u * player_vel.dot(los_u)).length();
                        let cross_rate = cross_v / dist.max(40.0); // rad/s across sight
                        let floor = (deg(AIM_FLOOR_DEG) + cross_rate * if easy { 1.4 } else { 0.65 }).min(deg(WALK_IN_START_DEG));
                        f.aim_error += (floor - f.aim_error) * lag(DT, f.kind.aim_tau());
                    }
                    ready_los.push((idx, dist));
                }
            } else {
                // Lost sight behind ridge, barn, or treeline!
                if had_los && f.had_sight && player_alive {
                    // Blind suppression for 0.7 to 1.6 s at where the player must be by their last velocity.
                    f.suppress_left = 0.7 + self.rng.unit() * 0.9;
                    f.suppress_elapsed = 0.0;
                    f.burst_shots = 0;
                    f.fire_cd = f.fire_cd.min(0.18);
                }
                f.seen_time = 0.0;
                f.aim_error = deg(WALK_IN_START_DEG);
                f.engaged_shots = 0;

                if f.suppress_left > 0.0 && player_alive {
                    f.suppress_left = (f.suppress_left - DT).max(0.0);
                    f.suppress_elapsed += DT;
                    let est = f.last_seen_pos + f.last_seen_vel * f.suppress_elapsed;
                    let to_est = est - eye;
                    let est_dist = to_est.length().max(20.0);
                    let base_dir = to_est / est_dist;
                    f.turret_yaw = wrap_pi(f.turret_yaw + wrap_pi(to_est.flat().heading() - f.turret_yaw) * lag(DT, 0.35));
                    f.fire_cd -= DT;
                    if f.fire_cd <= 0.0 {
                        // Sweep side-to-side across the vanished spot: sprays snow off the crest!
                        let sweep = sin(f.suppress_elapsed * 5.4 + f.id as f64) * deg(5.2);
                        let right = base_dir.cross(V3::UP).unit_or(V3::RIGHT);
                        let dir = (base_dir + right * sweep).unit_or(base_dir);
                        shot_requests.push((idx, f.kind, f.pos, eye + dir * 2.5, dir, est_dist, true));
                    }
                } else {
                    f.had_sight = false;
                }
            }
        }

        // Assign active earnest shooter slots: at most 2 with Easy, 3 without Easy.
        ready_los.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| self.list[a.0].id.cmp(&self.list[b.0].id)));
        let earnest_cap = if easy { 2 } else { 3 };
        // Never more bright lines than machines that shoot in earnest: the rest stay hairs.
        let mut loud: Vec<usize> = (0..self.beams.len()).collect();
        loud.sort_by(|&a, &b| self.beams[b].warns.total_cmp(&self.beams[a].warns).then(a.cmp(&b)));
        for &i in loud.iter().skip(earnest_cap) {
            self.beams[i].warns = self.beams[i].warns.min(0.12);
        }
        for (rank, &(idx, dist)) in ready_los.iter().enumerate() {
            let f = &mut self.list[idx];
            let earnest = rank < earnest_cap;
            f.earnest = earnest;
            f.fire_cd -= DT;
            if f.fire_cd <= 0.0 {
                let eye = f.eye();
                let t_flight = (dist / FOE_SHOT_SPEED).min(2.2);
                let aim_pt = player_pos + player_vel * (t_flight * 0.55);
                let base_dir = (aim_pt - eye).unit_or(V3::FORWARD);
                let right = base_dir.cross(V3::UP).unit_or(V3::RIGHT);
                let up = right.cross(base_dir).unit_or(V3::UP);

                // First shot(s) of any engagement never hit; non-earnest shooters purposefully miss nearby.
                let offset = if !earnest {
                    deg(5.2 + self.rng.unit() * 2.6)
                } else if f.engaged_shots == 0 {
                    f.aim_error.max(deg(WALK_IN_START_DEG * 0.85))
                } else {
                    f.aim_error
                };
                let jitter = (self.rng.unit() - 0.5) * deg(0.55);
                let off_r = offset * f.aim_side[0] + jitter;
                let off_u = offset * f.aim_side[1] + (self.rng.unit() - 0.5) * deg(0.45);
                let dir = (base_dir + right * off_r + up * off_u).unit_or(base_dir);
                shot_requests.push((idx, f.kind, f.pos, eye + dir * 2.5, dir, dist, false));
            }
        }

        // Fulfil shot requests and schedule burst continuation vs burst rest.
        for (idx, kind, base_pos, muzzle, dir, dist, blind) in shot_requests {
            let f = &mut self.list[idx];
            f.burst_shots = f.burst_shots.saturating_add(1);
            if !blind {
                f.engaged_shots = f.engaged_shots.saturating_add(1);
            }
            // Continuation probability: 0.85 near (<=220 m), 0.70 far (>=480 m).
            let far_share = ((dist - 220.0) / 260.0).clamp(0.0, 1.0);
            let keep_prob = 0.85 - 0.15 * far_share;
            let max_burst = if blind { 6 } else if easy { 5 } else { 9 };
            // On Easy, once a burst walks all the way onto target, finish the burst cleanly instead of stacking 4 in-flight hits.
            let tight_easy = easy && !blind && f.earnest && f.aim_error < deg(1.4);
            if !tight_easy && f.burst_shots < max_burst && self.rng.unit() < keep_prob {
                f.fire_cd = kind.burst_step() * if easy { 1.35 } else { 1.0 };
            } else {
                // Rest: 0.35 s after <=3 shots, up to 0.80 s after long bursts, each varied by +-50%.
                let long_share = ((f64::from(f.burst_shots) - 3.0) / 4.0).clamp(0.0, 1.0);
                let base_rest = 0.35 + (0.80 - 0.35) * long_share;
                let vary = 0.5 + self.rng.unit(); // 0.5 .. 1.5
                f.fire_cd = base_rest * vary * if easy { 1.5 } else { 1.0 };
                f.burst_shots = 0;
                // Re-open aim between bursts so each new burst walks back in visibly.
                f.aim_error = f.aim_error.max(deg(if easy { WALK_IN_START_DEG } else { 2.4 }));
            }
            let vel = dir * FOE_SHOT_SPEED;
            self.shots.push(EnemyShot { id: self.next_shot_id, from_foe: f.id, pos: muzzle, vel, age: 0.0 });
            self.next_shot_id = self.next_shot_id.wrapping_add(1);
            out.foe_shots += 1;
            // Bright muzzle light/flash + snow/dust thrown up around ground foes so shooting foes are spotted at once.
            self.put_puff(muzzle, vel * 0.03, (0.18 / DT) as u64, 1.8, 4.8, 0.98, [1.0, 0.62, 0.16], 0.5);
            if kind != Kind::Drone {
                let kick = v3((self.rng.unit() - 0.5) * 7.5, 4.2, (self.rng.unit() - 0.5) * 7.5);
                self.put_puff(base_pos + V3::UP * 0.7, kick, (1.7 / DT) as u64, 2.2, 9.0, 0.72, [0.92, 0.95, 0.98], 1.5);
            }
        }

        for (at, route) in new_walkers {
            self.spawn(Kind::Walker, at, route, land);
        }
        for (at, heading) in new_fences {
            if self.broken_fences.len() < 16 {
                self.broken_fences.push((at, heading));
                out.fence_broken = true;
            }
        }
        for at in spark_spots {
            let v = v3((self.rng.unit() - 0.5) * 8.0, 2.0 + self.rng.unit() * 5.0, (self.rng.unit() - 0.5) * 8.0);
            self.put_puff(at, v, (0.24 / DT) as u64, 0.35, 1.35, 0.92, [1.0, 0.62, 0.16], 0.2);
        }
        for at in runoff_spots {
            self.put_puff(at, v3(0.0, -2.5, 0.0), (0.55 / DT) as u64, 0.35, 1.3, 0.48, [0.80, 0.88, 0.96], -1.0);
        }
        for (at, big) in smoke_spots {
            self.put_puff(
                at,
                V3::UP * 1.6,
                (if big { 3.6 } else { 2.4 } / DT) as u64,
                if big { 1.4 } else { 0.7 },
                if big { 7.5 } else { 4.2 },
                0.55,
                [0.14, 0.14, 0.15],
                2.0,
            );
        }

        // Advance incoming enemy shots (swept against player and terrain/ridges/trees; crest impacts throw snow!).
        let mut crest_splashes: Vec<V3> = Vec::new();
        let hit_radius = if easy { PLAYER_HIT_RADIUS_EASY } else { PLAYER_HIT_RADIUS };
        let mut easy_hit = false;
        self.shots.retain_mut(|s| {
            let prev = s.pos;
            let next = s.pos + s.vel * DT;
            s.age += DT;
            if s.age > 8.5 { return false; }
            let ground = land.height(next.x, next.z);
            if next.y <= ground + 0.3 || land.struck(next, 1.5) {
                crest_splashes.push(v3(next.x, next.y.max(ground + 0.4), next.z));
                return false;
            }
            if player_alive {
                let by = next - prev;
                let from = prev - player_pos;
                let c = from.length_sq() - sq(hit_radius);
                let hit = if c <= 0.0 {
                    true
                } else {
                    let a = by.length_sq();
                    if a < 1e-12 {
                        false
                    } else {
                        let t = (-from.dot(by) / a).clamp(0.0, 1.0);
                        (from + by * t).length_sq() <= sq(hit_radius)
                    }
                };
                if hit {
                    out.player_hits += 1;
                    out.hit_from = Some((-s.vel).unit_or(V3::FORWARD));
                    easy_hit = true;
                    return false;
                }
            }
            s.pos = next;
            true
        });
        if easy && easy_hit {
            // On Easy, after a hit lands, shooters re-open their aim and pause briefly instead of stacking burst hits.
            for f in &mut self.list {
                if f.earnest {
                    f.aim_error = deg(WALK_IN_START_DEG);
                    f.burst_shots = 0;
                    f.fire_cd = f.fire_cd.max(1.1);
                }
            }
        }
        for at in crest_splashes {
            let lift = v3((self.rng.unit() - 0.5) * 4.5, 5.2, (self.rng.unit() - 0.5) * 4.5);
            self.put_puff(at, lift, (1.5 / DT) as u64, 1.2, 5.4, 0.68, [0.92, 0.95, 0.99], 1.8);
        }

        // Advance flying debris parts.
        self.debris.retain_mut(|d| {
            d.age += DT;
            d.vel.y -= G0 * DT;
            d.pos += d.vel * DT;
            let g = land.height(d.pos.x, d.pos.z) + 0.25;
            if d.pos.y < g {
                d.pos.y = g;
                d.vel.y = d.vel.y.abs() * 0.32;
                d.vel.x *= 0.65;
                d.vel.z *= 0.65;
                d.spin *= 0.5;
            }
            let spin_speed = d.spin.length();
            if spin_speed > 1e-4 {
                d.rot = (Quat::from_axis_angle(d.spin / spin_speed, spin_speed * DT) * d.rot).normalized();
            }
            d.age < 9.0
        });

        out
    }

    fn spark_and_debris(&mut self, at: V3, kind: Kind, big: bool, killed: bool) {
        let sparks = if killed { 6 } else if big { 4 } else { 2 };
        for _ in 0..sparks {
            let v = v3(
                (self.rng.unit() - 0.5) * 24.0,
                4.0 + self.rng.unit() * 14.0,
                (self.rng.unit() - 0.5) * 24.0,
            );
            self.put_puff(at, v, (0.28 / DT) as u64, 0.7, if big { 3.6 } else { 2.0 }, 0.95, [1.0, 0.54, 0.12], 0.5);
        }
        self.put_puff(
            at + V3::UP * 0.8,
            V3::UP * 2.5,
            ((if killed { 4.4 } else { 2.0 }) / DT) as u64,
            if killed { 2.4 } else { 1.0 },
            if killed { 14.0 } else { 5.5 },
            0.78,
            if killed { [0.10, 0.09, 0.09] } else { [0.26, 0.25, 0.24] },
            2.4,
        );
        let pieces = if killed { 5 } else if big { 2 } else { 1 };
        let pool: [Shape; 5] = match kind {
            Kind::Walker => [Shape::RaiderPartFoot, Shape::RaiderPartPlate, Shape::RaiderPartBarrel, Shape::RaiderPartHead, Shape::RaiderPartPlate],
            Kind::Hull => [Shape::RaiderPartPlate, Shape::RaiderPartBarrel, Shape::RaiderPartFoot, Shape::RaiderPartPlate, Shape::RaiderPartHead],
            Kind::Drone => [Shape::RaiderPartRing, Shape::RaiderPartPlate, Shape::RaiderPartBarrel, Shape::RaiderPartRing, Shape::RaiderPartHead],
            Kind::Tower => [Shape::RaiderPartBarrel, Shape::RaiderPartPlate, Shape::RaiderPartHead, Shape::RaiderPartPlate, Shape::RaiderPartBarrel],
            Kind::Crane => [Shape::RaiderPartPlate, Shape::RaiderPartFoot, Shape::RaiderPartBarrel, Shape::RaiderPartHead, Shape::RaiderPartRing],
        };
        for i in 0..pieces {
            if self.debris.len() >= MAX_DEBRIS {
                self.debris.remove(0);
            }
            let spread = if kind == Kind::Crane { 34.0 } else { 24.0 };
            let vel = v3(
                (self.rng.unit() - 0.5) * spread,
                9.0 + self.rng.unit() * 17.0,
                (self.rng.unit() - 0.5) * spread,
            );
            let spin = v3(self.rng.unit() * 7.0, self.rng.unit() * 7.0, self.rng.unit() * 7.0);
            self.debris.push(Debris {
                shape: pool[i % pool.len()],
                pos: at + V3::UP * 1.4,
                vel,
                rot: Quat::IDENTITY,
                spin,
                tint: [1.0, 1.0, 1.0],
                scale: if kind == Kind::Crane && killed { 1.35 } else { 1.0 },
                age: 0.0,
            });
        }
    }

    /// Extra dramatic shower of large Raider parts tumbling down when the last machine of a group falls.
    fn group_finale_burst(&mut self, at: V3, kind: Kind) {
        let parts = [
            Shape::RaiderPartHead,
            Shape::RaiderPartPlate,
            Shape::RaiderPartBarrel,
            Shape::RaiderPartFoot,
            Shape::RaiderPartRing,
            Shape::RaiderPartPlate,
        ];
        for &shape in &parts {
            if self.debris.len() >= MAX_DEBRIS {
                self.debris.remove(0);
            }
            let spread = if kind == Kind::Crane { 42.0 } else { 30.0 };
            let vel = v3(
                (self.rng.unit() - 0.5) * spread,
                16.0 + self.rng.unit() * 18.0,
                (self.rng.unit() - 0.5) * spread,
            );
            let spin = v3(self.rng.unit() * 6.0, self.rng.unit() * 6.0, self.rng.unit() * 6.0);
            self.debris.push(Debris {
                shape,
                pos: at + V3::UP * 2.2,
                vel,
                rot: Quat::IDENTITY,
                spin,
                tint: [1.0, 1.0, 1.0],
                scale: 1.35,
                age: 0.0,
            });
        }
        self.put_puff(at + V3::UP * 1.5, V3::UP * 4.5, (0.45 / DT) as u64, 3.0, 13.0, 0.96, [1.0, 0.52, 0.12], 3.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn put_puff(&mut self, at: V3, vel: V3, lasts: u64, small: f32, big: f32, thick: f32, color: [f32; 3], lifts: f64) {
        if self.puffs.len() >= MAX_PUFFS {
            self.puffs.remove(0);
        }
        let seed = self.rng.unit() as f32;
        self.puffs.push(SmokePuff { at, vel, born: self.tick, lasts: lasts.max(1), small, big, thick, color, lifts, seed });
    }

    /// Enemy shots as bright tracers for the renderer.
    pub fn rounds(&self) -> Vec<RoundFrame> {
        self.shots
            .iter()
            .map(|s| RoundFrame {
                id: s.id,
                owner: JetId(500),
                pos: s.pos,
                vel: s.vel,
                age: s.age as f32,
                tracer: true,
            })
            .collect()
    }

    /// Renderable 3D bodies for all live Raider machines, wrecks, flying loose parts, and fallen town fences.
    pub fn bodies(&self) -> Vec<Body> {
        let mut out = Vec::with_capacity(self.list.len() + self.debris.len() + self.broken_fences.len());
        let mk = |shape, at, turn, tint, scale, pose| Body { shape, at, turn, tint, scale, pose, vel: V3::ZERO };

        for f in &self.list {
            let tint = if f.flash > 0.0 { [1.35, 1.12, 0.92] } else { [1.0, 1.0, 1.0] };
            let rel_yaw = wrap_pi(f.turret_yaw - f.heading) as f32;
            let flat_rot = Quat::from_heading_pitch_bank(f.heading, 0.0, 0.0);
            let dmg_flag = if f.damaged || !f.alive { 1.0 } else { 0.0 };
            match f.kind {
                Kind::Walker => {
                    if !f.alive && f.fall >= 0.99 {
                        out.push(mk(Shape::RaiderWalkerWreck, f.pos, flat_rot, [1.0; 3], 1.0, [0.0; 4]));
                    } else {
                        let moving = f.alive && f.vel.length() > 0.3;
                        let walk_amp = if moving { 0.95 } else if f.has_los { -0.35 } else { 0.0 };
                        let phase = (f.track_dist * 1.96) as f32;
                        let w_dmg = if !f.alive {
                            (f.fall_roll * (1.0 + f.fall)) as f32
                        } else if f.damaged {
                            (f.fall_roll * (0.06 + 0.44 * f.hit_stagger)) as f32
                        } else {
                            0.0
                        };
                        out.push(mk(Shape::RaiderWalker, f.pos, flat_rot, tint, 1.0, [phase, walk_amp, rel_yaw, w_dmg]));
                    }
                }
                Kind::Hull => {
                    if !f.alive && f.fall >= 0.65 {
                        out.push(mk(Shape::RaiderHullWreck, f.pos, flat_rot, [1.0; 3], 1.0, [0.0; 4]));
                    } else {
                        let tip = smoothstep(f.fall, 0.0, 1.0);
                        let rot = Quat::from_heading_pitch_bank(f.heading, tip * deg(-10.0), tip * deg(14.0) * f.fall_roll);
                        out.push(mk(Shape::RaiderHull, f.pos, rot, tint, 1.0, [f.track_dist as f32, f.ramp as f32, rel_yaw, dmg_flag]));
                    }
                }
                Kind::Drone => {
                    if !f.alive && f.fall >= 0.95 {
                        out.push(mk(Shape::RaiderDroneWreck, f.pos, flat_rot, [1.0; 3], 1.0, [0.0; 4]));
                    } else {
                        let rot = if f.alive {
                            flat_rot
                        } else {
                            Quat::from_heading_pitch_bank(f.heading, f.fall * 1.2, f.fall * 2.5 * f.fall_roll)
                        };
                        out.push(mk(Shape::RaiderDrone, f.pos, rot, tint, 1.0, [f.pitch as f32, f.bank as f32, rel_yaw, dmg_flag]));
                    }
                }
                Kind::Tower => {
                    if !f.alive && f.fall >= 0.85 {
                        out.push(mk(Shape::RaiderTowerWreck, f.pos, flat_rot, [1.0; 3], 1.0, [0.0; 4]));
                    } else {
                        let tip = smoothstep(f.fall, 0.0, 1.0);
                        let rot = Quat::from_heading_pitch_bank(f.heading, tip * deg(64.0) * f.fall_pitch, tip * deg(68.0) * f.fall_roll);
                        out.push(mk(Shape::RaiderTower, f.pos, rot, tint, 1.0, [f.lift as f32, rel_yaw, f.barrel_elev as f32, dmg_flag]));
                    }
                }
                Kind::Crane => {
                    if !f.alive && f.fall >= 0.99 {
                        out.push(mk(Shape::RaiderCraneWreck, f.pos, flat_rot, [1.0; 3], 1.0, [0.0; 4]));
                    } else {
                        let st = |hp: u16| if hp == 0 { 2 } else if hp < KNEE_HP { 1 } else { 0 };
                        let knees = crane_knees(st(f.knees[0]), st(f.knees[1]), st(f.knees[2]), st(f.knees[3]));
                        out.push(mk(Shape::RaiderCrane, f.pos, flat_rot, tint, 1.0, [(f.track_dist * 0.45) as f32, knees, rel_yaw, f.fall as f32]));
                    }
                }
            }
        }

        // Destructible shore helpers (fuel drums beside towers, crate stacks, enemy bridges).
        for p in &self.props {
            let rot = Quat::from_heading_pitch_bank(p.heading, 0.0, 0.0);
            if p.alive {
                match p.kind {
                    PropKind::FuelDrums => {
                        for (dx, dz, tint) in [
                            (-1.3, -1.0, [0.92, 0.14, 0.05]),
                            (1.3, -0.9, [0.96, 0.52, 0.08]),
                            (-0.9, 1.2, [0.88, 0.12, 0.05]),
                            (1.1, 1.1, [0.92, 0.18, 0.06]),
                        ] {
                            let off = rot.right() * dx + rot.forward() * dz;
                            out.push(mk(Shape::DerbyFireDrum, p.pos + off, rot, tint, 1.55, [0.0; 4]));
                        }
                    }
                    PropKind::Crates => {
                        out.push(mk(Shape::Boards, p.pos, rot, [0.85, 0.28, 0.12], 1.4, [0.0; 4]));
                        out.push(mk(Shape::Boards, p.pos + V3::UP * 1.2 + rot.right() * 1.5, rot, PALE, 1.15, [0.0; 4]));
                    }
                    PropKind::Bridge => {
                        out.push(mk(Shape::TimberBridge, p.pos, rot, [0.68, 0.10, 0.06], 1.35, [0.0; 4]));
                    }
                }
            } else {
                // Collapsed charred remains after detonation.
                let flat = Quat::from_heading_pitch_bank(p.heading, deg(74.0), deg(18.0));
                out.push(mk(Shape::Boards, p.pos + V3::UP * 0.2, flat, WRECK, 1.2, [0.0; 4]));
            }
        }

        // Flying loose Raider parts.
        for d in &self.debris {
            out.push(mk(d.shape, d.pos, d.rot, d.tint, d.scale, [0.0; 4]));
        }

        // Broken town fences (nothing in town is destroyed for good).
        for &(at, heading) in &self.broken_fences {
            let flat = Quat::from_heading_pitch_bank(heading, deg(78.0), 0.0);
            out.push(mk(Shape::SnowFence, at + V3::UP * 0.2, flat, PALE, 1.2, [0.0; 4]));
        }

        out
    }

    /// Smoke & spark puffs from hits, broken crane knees, and burning wrecks.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut all: Vec<Puff> = self
            .puffs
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

    /// Small helper for clean circular formations (keeps sin_cos used).
    pub fn ring_offset(index: usize, count: usize, radius: f64) -> V3 {
        let (s, c) = sin_cos(index as f64 * 2.0 * PI / count.max(1) as f64);
        v3(s * radius, 0.0, c * radius)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    struct Ridge;
    impl Land for Ridge {
        fn height(&self, _x: f64, z: f64) -> f64 {
            // A 60 m ridge along z = 250 m.
            let d = (z - 250.0).abs();
            if d < 50.0 { 60.0 * (1.0 - d / 50.0) } else { 0.0 }
        }
        fn ceiling(&self, x: f64, z: f64, _radius: f64) -> f64 {
            self.height(x, z)
        }
    }

    #[test]
    fn ridge_blocks_sight_reaction_walk_in_suppression_and_earnest_cap() {
        let mut foes = Foes::new(5);
        foes.spawn(Kind::Tower, v3(0.0, 0.0, 500.0), vec![], &Ridge);

        // Helicopter hiding behind the 60 m ridge at y = 20 m -> never seen, never shot!
        for _ in 0..120 * 5 {
            let out = foes.step(v3(0.0, 20.0, 0.0), V3::ZERO, true, true, &Ridge);
            assert_eq!(out.foe_shots, 0, "hidden behind ridge must never be shot");
            assert!(foes.beams.is_empty(), "hidden behind ridge has no red light");
        }

        // Pop up above the ridge: 0.6..0.75 s reaction delay with ZERO shots before reacting.
        for i in 0..70 {
            let out = foes.step(v3(0.0, 125.0, 0.0), V3::ZERO, true, true, &Ridge);
            assert_eq!(out.foe_shots, 0, "no shots before 0.6 s reaction (tick {i})");
            assert!(!foes.beams.is_empty(), "thin red light finds player first");
        }

        // First shot opens wide (~6.5 deg off) and walks in toward 0.5 deg; first shots never hit!
        let mut first_shot_angle = None;
        let mut min_aim_error = f64::MAX;
        let mut hits = 0;
        for _ in 0..120 * 2 {
            let out = foes.step(v3(0.0, 125.0, 0.0), V3::ZERO, true, false, &Ridge);
            hits += out.player_hits;
            min_aim_error = min_aim_error.min(foes.list[0].aim_error);
            if first_shot_angle.is_none() && let Some(s) = foes.shots.first() {
                let exact = (v3(0.0, 125.0, 0.0) - foes.list[0].eye()).unit();
                first_shot_angle = Some(guns_core::units::to_deg(s.vel.unit().angle_to(exact)));
            }
        }
        let ang = first_shot_angle.expect("tower fires after reaction delay");
        assert!(ang >= 4.0, "first shot opens wide (~6.5 deg off), got {ang:.2} deg");
        assert_eq!(hits, 0, "first shots walk in and never hit immediately");
        assert!(min_aim_error < deg(2.0), "aim error walks down toward 0.5 deg (min {:.2} deg)", guns_core::units::to_deg(min_aim_error));

        // Duck back behind ridge -> red beam vanishes immediately, tower suppresses crest blindly for 0.7..1.6 s!
        let mut sup_shots = 0;
        let mut sup_hits = 0;
        for _ in 0..120 * 2 {
            let out = foes.step(v3(0.0, 18.0, 0.0), V3::ZERO, true, true, &Ridge);
            assert!(foes.beams.is_empty(), "no targeting light behind cover");
            sup_shots += out.foe_shots;
            sup_hits += out.player_hits;
        }
        assert!(sup_shots > 0, "suppresses last seen spot / crest after losing sight");
        assert_eq!(sup_hits, 0, "blind suppression never hits hidden helicopter");
        assert_eq!(foes.list[0].suppress_left, 0.0, "suppression ends within 1.6 s");

        // Earnest shooter cap: spawn 5 towers in the open -> only 2 earnest with Easy, 3 without!
        let mut open = Foes::new(12);
        for i in 0..5 {
            open.spawn(Kind::Tower, v3((i as f64 - 2.0) * 45.0, 0.0, 320.0), vec![], &Plain);
        }
        for _ in 0..100 {
            open.step(v3(0.0, 50.0, 0.0), V3::ZERO, true, true, &Plain);
        }
        assert_eq!(open.list.iter().filter(|f| f.earnest).count(), 2, "at most 2 earnest shooters with Easy");
        open.step(v3(0.0, 50.0, 0.0), V3::ZERO, true, false, &Plain);
        assert_eq!(open.list.iter().filter(|f| f.earnest).count(), 3, "at most 3 earnest shooters without Easy");
    }

    #[test]
    fn barns_and_treelines_also_block_enemy_sight() {
        struct BarnAndTrees;
        impl Land for BarnAndTrees {
            fn height(&self, _x: f64, _z: f64) -> f64 { 0.0 }
            fn ceiling(&self, _x: f64, _z: f64, _r: f64) -> f64 { 500.0 } // coarse tile ceiling must NOT falsely block!
            fn roof(&self, _x: f64, z: f64, _m: f64) -> f64 {
                if (z - 200.0).abs() < 15.0 { 14.0 } else { f64::MIN }
            }
            fn canopy(&self, _x: f64, z: f64) -> f64 {
                if (z - 320.0).abs() < 20.0 { 15.0 } else { 0.0 }
            }
        }
        // High over the barn & trees (y = 35 m) -> clear sight even though coarse ceiling is 500 m!
        assert!(has_line_of_sight(v3(0.0, 8.8, 500.0), v3(0.0, 35.0, 0.0), &BarnAndTrees));
        // Tucked low behind the barn & treeline (y = 8 m) -> blocked!
        assert!(!has_line_of_sight(v3(0.0, 8.8, 500.0), v3(0.0, 8.0, 0.0), &BarnAndTrees));
    }

    #[test]
    fn walking_crane_falls_only_when_all_four_knees_are_shot() {
        let mut foes = Foes::new(9);
        let id = foes.spawn(Kind::Crane, v3(0.0, 0.0, 400.0), vec![], &Plain).unwrap();
        assert_eq!(foes.targets().len(), 4, "crane exposes 4 knees");
        for k in 0..3 {
            let mut out = StepOut::default();
            foes.apply_strikes(&[Strike { at: foes.list[0].knee_pos(k), vel: V3::FORWARD, rocket: true, target: Some(knee_target_id(id, k)), surface: None }], &mut out);
            assert!(out.knee_broken && foes.list[0].alive, "still standing with {} knees left", 3 - k);
        }
        let mut out = StepOut::default();
        foes.apply_strikes(&[Strike { at: foes.list[0].knee_pos(3), vel: V3::FORWARD, rocket: true, target: Some(knee_target_id(id, 3)), surface: None }], &mut out);
        assert!(out.kills == 1 && !foes.list[0].alive, "collapses once all 4 knees are shot");
        assert!(foes.list[0].fall == 0.0);
        for _ in 0..300 {
            foes.step(v3(0.0, 40.0, 0.0), V3::ZERO, true, true, &Plain);
        }
        assert!(foes.list[0].fall >= 0.99, "lies fallen after collapsing");
        assert!(!foes.bodies().is_empty(), "wreck stays lying there");
    }

    #[test]
    fn step_cost_of_24_tv_and_12_web_foes_is_well_under_budget() {
        for (label, count) in [("tv-24", MAX_FOES_TV), ("web-12", MAX_FOES_WEB)] {
            let mut foes = Foes::new(77);
            for i in 0..count {
                let kind = match i % 5 {
                    0 => Kind::Walker,
                    1 => Kind::Hull,
                    2 => Kind::Drone,
                    3 => Kind::Tower,
                    _ => if i == count - 1 { Kind::Crane } else { Kind::Walker },
                };
                let off = Foes::ring_offset(i, count, 350.0 + (i as f64) * 15.0);
                foes.spawn(kind, v3(off.x, 0.0, 600.0 + off.z), vec![[0.0, 1200.0]], &Plain);
            }
            assert_eq!(foes.alive_count(), count.min(MAX_FOES));
            let steps = 240;
            let start = std::time::Instant::now();
            for _ in 0..steps {
                foes.step(v3(0.0, 35.0, 0.0), V3::FORWARD * 35.0, true, true, &Plain);
            }
            let us_per_step = start.elapsed().as_secs_f64() * 1e6 / f64::from(steps);
            println!("raid foes step cost ({label}): {us_per_step:.1} us/step (budget < 1000 us)");
            assert!(us_per_step < 1_000.0, "{label} step cost {us_per_step:.1} us exceeds 1 ms budget");
        }
    }
}
