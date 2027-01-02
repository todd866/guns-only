//! Hovering pickup drones, roof mounting, one-button launching, deterministic AI usage,
//! and the four party drone effects: Chaser, Splatter, Tow, and Umbrella.
use super::course::Course;
use guns_core::math::{G0, atan2, cos, sin, sq, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};

/// Height above track level where pickup drones hover, metres.
pub const HOVER_HEIGHT: f64 = 3.2;
/// Horizontal pickup radius under a hovering drone, metres.
pub const PICKUP_RADIUS: f64 = 2.5;
/// Respawn delay after a pickup drone is taken, ticks (6.0 s at 120 Hz).
pub const RESPAWN_TICKS: u32 = 6 * 120;
/// Auto-fire timeout on a television remote if nobody presses, ticks (8.0 s at 120 Hz).
pub const REMOTE_AUTO_TICKS: u32 = 8 * 120;
/// Chaser hover warning time over its target before dropping, ticks (1.0 s at 120 Hz).
pub const CHASER_HOVER_TICKS: u32 = 120;
/// Splatter duration on windscreen / AI wobble, ticks (2.0 s at 120 Hz; wind/wipers clear it).
pub const SPLATTER_TICKS: u32 = 2 * 120;
/// Tow pull duration, ticks (2.5 s at 120 Hz).
pub const TOW_TICKS: u32 = 300;
/// Tow extra speed boost over vehicle capability, m/s.
pub const TOW_EXTRA_SPEED: f64 = 8.0;
/// Umbrella shield maximum duration, ticks (12.0 s at 120 Hz).
pub const UMBRELLA_TICKS: u32 = 12 * 120;
/// Three rows across the track (arc distances past the start/finish line, metres).
pub const ROW_DISTANCES: [f64; 3] = [46.0, 252.0, 420.0];
/// Four drones across each row, metres right of centreline (all squarely inside the 10.8 m ploughed track).
pub const ROW_OFFSETS: [f64; 4] = [-4.2, -1.4, 1.4, 4.2];

/// Roulette spin time after picking up a drone before it settles (0.8 s = 96 ticks).
pub const ROULETTE_TICKS: u16 = 96;
/// Maximum number of racers in one derby (2 humans + up to 6 rivals = 8 slots; 7 active in solo, 6 in split).
pub const MAX_RACERS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DroneKind {
    Chaser,
    Splatter,
    Tow,
    Umbrella,
}

impl DroneKind {
    pub const ALL: [DroneKind; 4] = [
        DroneKind::Chaser,
        DroneKind::Splatter,
        DroneKind::Tow,
        DroneKind::Umbrella,
    ];

    pub fn shape(self) -> Shape {
        match self {
            DroneKind::Chaser => Shape::DerbyDroneChaser,
            DroneKind::Splatter => Shape::DerbyDroneSplatter,
            DroneKind::Tow => Shape::DerbyDroneTow,
            DroneKind::Umbrella => Shape::DerbyDroneUmbrella,
        }
    }

    pub fn tint(self, _snowy: bool) -> [f32; 3] {
        match self {
            DroneKind::Chaser => [0.96, 0.20, 0.06],
            DroneKind::Splatter => [0.96, 0.48, 0.08],
            DroneKind::Tow => [0.16, 0.54, 0.96],
            DroneKind::Umbrella => [0.10, 0.84, 0.36],
        }
    }

    /// Place-weighted deterministic selection: leaders mostly get Umbrella/Splatter,
    /// trailing racers mostly get Tow/Chaser.
    pub fn for_place(place: usize, roll: u32) -> Self {
        let p = roll % 100;
        let (u, s, c) = match place {
            1 => (45, 40, 10),     // 45% Umbrella, 40% Splatter, 10% Chaser,  5% Tow
            2 => (35, 40, 15),     // 35% Umbrella, 40% Splatter, 15% Chaser, 10% Tow
            3 => (20, 25, 30),     // 20% Umbrella, 25% Splatter, 30% Chaser, 25% Tow
            4 => (10, 15, 40),     // 10% Umbrella, 15% Splatter, 40% Chaser, 35% Tow
            _ => (5, 10, 40),      //  5% Umbrella, 10% Splatter, 40% Chaser, 45% Tow
        };
        if p < u {
            DroneKind::Umbrella
        } else if p < u + s {
            DroneKind::Splatter
        } else if p < u + s + c {
            DroneKind::Chaser
        } else {
            DroneKind::Tow
        }
    }
}

/// Deterministic xorshift64 PRNG seeded from the race's own numbers.
#[derive(Clone, Copy, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA076_1D64_78BD_642F)
    }

    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0.max(1);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 32) as u32
    }
}

/// One of the 12 hovering pickup drones arranged in 3 rows of 4.
#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub pos: V3,
    pub heading: f64,
    pub respawn: u32,
    pub phase: f64,
}

/// A drone snapped onto a racer's roof, waiting to be sent (and guarding from behind once settled).
#[derive(Clone, Copy, Debug)]
pub struct Carried {
    pub kind: DroneKind,
    /// Animation drop progress 0..1 from pickup hover height onto the roof.
    pub drop: f64,
    /// Remaining 0.8 s roulette spin ticks before the drone settles on `kind`.
    pub spin_ticks: u16,
    /// Ticks since picked up (for remote 8 s auto-fire and AI 2-6 s deterministic fire).
    pub held_ticks: u32,
    /// AI firing delay in ticks (240..=720 = 2..6 s); unused for human players.
    pub ai_delay: u32,
}

impl Carried {
    /// Currently displayed drone kind (cycles through all 4 during the 0.8 s pickup roulette).
    pub fn shown_kind(self) -> DroneKind {
        if self.spin_ticks > 0 {
            DroneKind::ALL[((self.spin_ticks / 8) as usize) % DroneKind::ALL.len()]
        } else {
            self.kind
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlightPhase {
    Chase,
    Hover(u32),
    Drop,
}

/// An active flying drone (Chaser, Splatter, Tow, or Umbrella).
#[derive(Clone, Copy, Debug)]
pub struct ActiveDrone {
    pub kind: DroneKind,
    pub owner: usize,
    pub target: usize,
    pub pos: V3,
    pub vel: V3,
    pub acc: V3,
    pub heading: f64,
    pub phase: FlightPhase,
    pub ticks_left: u32,
    pub track_s: f64,
}

/// Snapshot of a racer's position/state passed into `Drones::step` each physics tick.
#[derive(Clone, Copy, Debug)]
pub struct RacerInfo {
    pub active: bool,
    pub human: bool,
    pub remote: bool,
    pub tiny: bool,
    pub pos: V3,
    pub roof_y: f64,
    pub vel: V3,
    pub att: Quat,
    pub distance: f64,
    pub place: usize,
    pub fire_pressed: bool,
    /// True while this racer has an active push/boost (can dodge a Chaser at the last moment!).
    pub boosting: bool,
    /// Optional grudge target (racer id who recently hit this rival).
    pub grudge: Option<usize>,
}

impl Default for RacerInfo {
    fn default() -> Self {
        Self {
            active: false,
            human: false,
            remote: false,
            tiny: false,
            pos: V3::ZERO,
            roof_y: 1.4,
            vel: V3::ZERO,
            att: Quat::IDENTITY,
            distance: 0.0,
            place: 6,
            fire_pressed: false,
            boosting: false,
            grudge: None,
        }
    }
}

/// Events produced by drones on one tick for the race, knocks, HUD, and audio.
#[derive(Clone, Copy, Debug, Default)]
pub struct DroneTick {
    /// Knock requests `(racer_id, tiny_3x)` from Chaser impacts.
    pub knocks: [Option<bool>; MAX_RACERS],
    /// Who hit each racer this tick (Chaser or Splatter), so rivals can hold a grudge.
    pub hit_by: [Option<usize>; MAX_RACERS],
    /// Tow velocity boost & track-steer pull for each racer this tick.
    pub tow_pull: [Option<V3>; MAX_RACERS],
    /// Two warning beeps for a human seat when a Chaser hovers overhead.
    pub chaser_beep: [bool; 2],
    /// True if an Umbrella/roof-guard/boost-dodge popped or a Chaser bonked the barn roof.
    pub popped: bool,
}

/// Brief pop flash when an Umbrella intercepts a drone or a Chaser hits the barn roof.
#[derive(Clone, Copy, Debug)]
pub struct PopFx {
    pub pos: V3,
    pub tint: [f32; 3],
    pub ticks: u32,
}

/// All drone state for one derby course.
pub struct Drones {
    pub pickups: Vec<Pickup>,
    pub carried: [Option<Carried>; MAX_RACERS],
    pub active: Vec<ActiveDrone>,
    /// Remaining splatter ticks (3 s = 360) and deterministic blob seed per racer.
    pub splatter: [(u32, u32); MAX_RACERS],
    pub pops: Vec<PopFx>,
    pub rng: Rng,
    pub clock: f64,
}

impl Drones {
    pub fn lay(course: &Course, seed: u64) -> Self {
        let mut pickups = Vec::with_capacity(12);
        for (r, &dist) in ROW_DISTANCES.iter().enumerate() {
            for (c, &side) in ROW_OFFSETS.iter().enumerate() {
                let ([x, z], heading) = course.lane(dist, side);
                pickups.push(Pickup {
                    pos: v3(x, course.base_y + HOVER_HEIGHT, z),
                    heading,
                    respawn: 0,
                    phase: (r * 4 + c) as f64 * 0.63,
                });
            }
        }
        Self {
            pickups,
            carried: [None; MAX_RACERS],
            active: Vec::new(),
            splatter: [(0, 0); MAX_RACERS],
            pops: Vec::new(),
            rng: Rng::new(seed),
            clock: 0.0,
        }
    }

    pub fn reset(&mut self, seed: u64) {
        for p in &mut self.pickups {
            p.respawn = 0;
        }
        self.carried = [None; MAX_RACERS];
        self.active.clear();
        self.splatter = [(0, 0); MAX_RACERS];
        self.pops.clear();
        self.rng = Rng::new(seed);
    }

    /// True if racer `id` currently has an active Umbrella shield.
    pub fn has_umbrella(&self, id: usize) -> bool {
        self.active.iter().any(|d| d.kind == DroneKind::Umbrella && d.owner == id && d.ticks_left > 0)
    }

    /// True if racer `id` is currently being pulled by a Tow drone.
    pub fn has_tow(&self, id: usize) -> bool {
        self.active.iter().any(|d| d.kind == DroneKind::Tow && d.owner == id)
    }

    /// Remaining splatter fraction `0..=1` and blob seed for racer `id`.
    pub fn splatter_for(&self, id: usize) -> Option<(f32, u32)> {
        let (ticks, seed) = self.splatter[id];
        (ticks > 0).then_some((ticks as f32 / SPLATTER_TICKS as f32, seed))
    }

    /// Incoming hostile Chaser or Splatter warning for a human seat: `(kind, urgency 0..=1)`.
    /// Urgency grows as the drone closes in so the HUD icon blinks faster.
    pub fn incoming_for(&self, id: usize, pos: V3) -> Option<(DroneKind, f64)> {
        let mut best: Option<(DroneKind, f64)> = None;
        for d in &self.active {
            if d.target != id || !matches!(d.kind, DroneKind::Chaser | DroneKind::Splatter) {
                continue;
            }
            let dist = (d.pos - pos).flat().length();
            let urgency = match d.phase {
                FlightPhase::Drop => 1.0,
                FlightPhase::Hover(rem) => 0.72 + 0.28 * (1.0 - f64::from(rem) / f64::from(CHASER_HOVER_TICKS)),
                FlightPhase::Chase => (1.0 - dist / 140.0).clamp(0.1, 0.70),
            };
            if best.is_none_or(|(_, u)| urgency > u) {
                best = Some((d.kind, urgency));
            }
        }
        best
    }

    /// Proximity-weighted quadcopter whirr intensity `[0..1]` for the nearest active/hovering drone.
    pub fn whirr_for(&self, ears: &[V3]) -> f32 {
        let mut best = 0.0_f64;
        for &ear in ears {
            for d in &self.active {
                let dist = (d.pos - ear).length();
                let gain = 0.72 * (8.0 / (8.0 + dist * dist * 0.05));
                best = best.max(gain);
            }
            for p in &self.pickups {
                if p.respawn > 0 {
                    continue;
                }
                let dist = (p.pos - ear).length();
                if dist < 24.0 {
                    let gain = 0.32 * (1.0 - dist / 24.0);
                    best = best.max(gain);
                }
            }
        }
        best.clamp(0.0, 0.85) as f32
    }

    /// Manually grant a settled drone to a racer (useful for tests and picture staging).
    pub fn give(&mut self, id: usize, kind: DroneKind) {
        self.carried[id] = Some(Carried {
            kind,
            drop: 1.0,
            spin_ticks: 0,
            held_ticks: 0,
            ai_delay: 240,
        });
    }

    /// Step one physics tick (1/120 s) for all pickups, roof-mounted drones, and active drones.
    pub fn step(&mut self, course: &Course, racers: &[RacerInfo; MAX_RACERS], racing: bool, snowy: bool) -> DroneTick {
        self.clock += DT;
        let mut out = DroneTick::default();

        // Tick down pickup respawns and splatter timers.
        for p in &mut self.pickups {
            p.respawn = p.respawn.saturating_sub(1);
        }
        for (ticks, _) in &mut self.splatter {
            *ticks = ticks.saturating_sub(1);
        }
        for pop in &mut self.pops {
            pop.ticks = pop.ticks.saturating_sub(1);
        }
        self.pops.retain(|p| p.ticks > 0);

        // 1. Check pickups: any racer passing within 2.5 m horizontally with nothing aboard snaps it onto roof.
        if racing {
            for (id, r) in racers.iter().enumerate() {
                if !r.active || self.carried[id].is_some() {
                    continue;
                }
                for p in &mut self.pickups {
                    if p.respawn > 0 {
                        continue;
                    }
                    if sq(r.pos.x - p.pos.x) + sq(r.pos.z - p.pos.z) <= sq(PICKUP_RADIUS) {
                        p.respawn = RESPAWN_TICKS;
                        let roll = self.rng.next_u32();
                        let kind = DroneKind::for_place(r.place, roll);
                        let ai_delay = 150 + (self.rng.next_u32() % 171); // 1.25..=2.67 s
                        self.carried[id] = Some(Carried {
                            kind,
                            drop: 0.0,
                            spin_ticks: ROULETTE_TICKS,
                            held_ticks: 0,
                            ai_delay,
                        });
                        break;
                    }
                }
            }
        }

        // 2. Roof animation, 0.8 s roulette spin, and firing (manual horn, remote 8 s auto-fire, AI 2-6 s).
        for (id, r) in racers.iter().enumerate() {
            let Some(mut c) = self.carried[id] else { continue };
            if !r.active {
                self.carried[id] = None;
                continue;
            }
            c.drop = (c.drop + DT * 4.5).min(1.0);
            c.spin_ticks = c.spin_ticks.saturating_sub(1);
            c.held_ticks = c.held_ticks.saturating_add(1);
            let settled = c.spin_ticks == 0;
            let should_fire = if !racing || !settled {
                false
            } else if r.human {
                r.fire_pressed || (r.remote && c.held_ticks >= REMOTE_AUTO_TICKS)
            } else {
                c.held_ticks >= c.ai_delay
            };
            if should_fire {
                self.carried[id] = None;
                self.launch(course, racers, id, c.kind);
            } else {
                self.carried[id] = Some(c);
            }
        }

        // 3. Step active flying drones.
        let mut i = 0;
        while i < self.active.len() {
            let keep = self.step_active(i, course, racers, snowy, &mut out);
            if keep {
                i += 1;
            } else {
                self.active.swap_remove(i);
            }
        }

        out
    }

    /// Pick the target ahead of `owner` (or closest behind if `owner` is leading).
    fn target_ahead(racers: &[RacerInfo; MAX_RACERS], owner: usize) -> Option<usize> {
        let mine = racers[owner].distance;
        // Prefer the nearest active racer strictly ahead along the race.
        let ahead = racers
            .iter()
            .enumerate()
            .filter(|&(j, r)| j != owner && r.active && r.distance > mine)
            .min_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
            .map(|(j, _)| j);
        ahead.or_else(|| {
            // If owner is leading, send it back to whoever is closest behind so it is never wasted.
            racers
                .iter()
                .enumerate()
                .filter(|&(j, r)| j != owner && r.active)
                .max_by(|(_, a), (_, b)| a.distance.total_cmp(&b.distance))
                .map(|(j, _)| j)
        })
    }

    pub fn launch(&mut self, course: &Course, racers: &[RacerInfo; MAX_RACERS], owner: usize, kind: DroneKind) {
        let r = racers[owner];
        if !r.active {
            return;
        }
        let roof = v3(r.pos.x, r.roof_y + 0.35, r.pos.z);
        let heading = r.att.forward().heading();
        let (s, _) = course.circuit.nearest([r.pos.x, r.pos.z], None);
        match kind {
            DroneKind::Umbrella => {
                // Replace any existing umbrella on the same owner.
                self.active.retain(|d| !(d.kind == DroneKind::Umbrella && d.owner == owner));
                self.active.push(ActiveDrone {
                    kind,
                    owner,
                    target: owner,
                    pos: roof + V3::UP * 1.4,
                    vel: r.vel,
                    acc: V3::ZERO,
                    heading,
                    phase: FlightPhase::Hover(UMBRELLA_TICKS),
                    ticks_left: UMBRELLA_TICKS,
                    track_s: s,
                });
            }
            DroneKind::Tow => {
                self.active.retain(|d| !(d.kind == DroneKind::Tow && d.owner == owner));
                let ahead = r.att.forward().flat().unit_or(V3::FORWARD);
                self.active.push(ActiveDrone {
                    kind,
                    owner,
                    target: owner,
                    pos: roof + ahead * 3.8 + V3::UP * 1.2,
                    vel: r.vel,
                    acc: V3::ZERO,
                    heading,
                    phase: FlightPhase::Chase,
                    ticks_left: TOW_TICKS,
                    track_s: s,
                });
            }
            DroneKind::Chaser | DroneKind::Splatter => {
                // Grudge: whoever hit this racer recently gets looked for first!
                let grudge_tgt = r.grudge.filter(|&g| g != owner && g < MAX_RACERS && racers[g].active);
                let target = grudge_tgt.or_else(|| Self::target_ahead(racers, owner)).unwrap_or(owner);
                if target == owner {
                    return;
                }
                self.active.push(ActiveDrone {
                    kind,
                    owner,
                    target,
                    pos: roof + V3::UP * 0.8,
                    vel: r.vel + V3::UP * 6.0,
                    acc: V3::UP * 6.0,
                    heading,
                    phase: FlightPhase::Chase,
                    ticks_left: 120 * 18, // 18 s max flight safety timeout
                    track_s: s,
                });
            }
        }
    }

    /// Consume an active Umbrella OR a settled roof-mounted drone guarding from behind.
    fn consume_shield(&mut self, target: usize, target_pos: V3, snowy: bool) -> bool {
        if let Some(u) = self.active.iter_mut().find(|d| d.kind == DroneKind::Umbrella && d.owner == target && d.ticks_left > 0) {
            u.ticks_left = 0;
            self.pops.push(PopFx { pos: u.pos, tint: DroneKind::Umbrella.tint(snowy), ticks: 36 });
            return true;
        }
        // A settled drone sitting on the roof guards from one hit from behind, then is gone!
        if let Some(c) = self.carried[target].filter(|c| c.spin_ticks == 0) {
            self.carried[target] = None;
            self.pops.push(PopFx { pos: target_pos + V3::UP * 1.4, tint: c.kind.tint(snowy), ticks: 36 });
            return true;
        }
        false
    }

    fn step_active(
        &mut self,
        idx: usize,
        course: &Course,
        racers: &[RacerInfo; MAX_RACERS],
        snowy: bool,
        out: &mut DroneTick,
    ) -> bool {
        let mut d = self.active[idx];
        if d.ticks_left == 0 {
            return false;
        }
        d.ticks_left -= 1;

        match d.kind {
            DroneKind::Umbrella => {
                let owner = racers[d.owner];
                if !owner.active {
                    return false;
                }
                let orbit = v3(0.35 * sin(self.clock * 3.0), 2.1 + 0.12 * cos(self.clock * 4.5), 0.35 * cos(self.clock * 3.0));
                let want = v3(owner.pos.x, owner.roof_y, owner.pos.z) + orbit;
                let prev = d.vel;
                d.vel = owner.vel + (want - d.pos) * 9.0;
                d.acc = (d.vel - prev) * (1.0 / DT);
                d.pos += d.vel * DT;
                d.heading = owner.att.forward().heading();
                self.active[idx] = d;
                true
            }
            DroneKind::Tow => {
                let owner = racers[d.owner];
                if !owner.active {
                    return false;
                }
                let (s, _) = course.circuit.nearest([owner.pos.x, owner.pos.z], Some(d.track_s));
                d.track_s = s;
                let (ahead_pt, _) = course.circuit.at(s + 16.0);
                let to_track = v3(ahead_pt[0] - owner.pos.x, 0.0, ahead_pt[1] - owner.pos.z).unit_or(owner.att.forward().flat());
                // Blend forward nose with gentle pull toward the track centerline.
                let pull_dir = (owner.att.forward().flat().unit_or(to_track) * 0.65 + to_track * 0.35).unit_or(to_track);
                out.tow_pull[d.owner] = Some(pull_dir);

                let anchor = v3(owner.pos.x, owner.roof_y, owner.pos.z) + pull_dir * 4.4 + V3::UP * 1.4;
                let prev = d.vel;
                d.vel = owner.vel + (anchor - d.pos) * 10.0;
                d.acc = (d.vel - prev) * (1.0 / DT);
                d.pos += d.vel * DT;
                d.heading = atan2(pull_dir.x, pull_dir.z);
                self.active[idx] = d;
                true
            }
            DroneKind::Chaser => {
                let tgt = racers[d.target];
                if !tgt.active {
                    return false;
                }
                let tgt_roof = v3(tgt.pos.x, tgt.roof_y, tgt.pos.z);
                match d.phase {
                    FlightPhase::Chase => {
                        let (ds_cur, _) = course.circuit.nearest([d.pos.x, d.pos.z], Some(d.track_s));
                        d.track_s = ds_cur;
                        let gap = (tgt_roof - d.pos).flat().length();
                        let cruise_speed = (tgt.vel.flat().length() * 1.6).max(26.0);
                        // Follow the track forward when far away, home directly onto target when within 36 m.
                        let goal = if gap > 36.0 {
                            let dir_sign = if tgt.distance + 4.0 >= racers[d.owner].distance { 1.0 } else { -1.0 };
                            let ([gx, gz], _) = course.circuit.at(ds_cur + dir_sign * 22.0);
                            v3(gx, course.base_y + 5.2, gz)
                        } else {
                            tgt_roof + V3::UP * 3.8
                        };
                        let dir = (goal - d.pos).unit_or(V3::FORWARD);
                        let want_vel = dir * cruise_speed;
                        let prev = d.vel;
                        d.vel = d.vel + (want_vel - d.vel) * (DT * 6.5).min(1.0);
                        d.acc = (d.vel - prev) * (1.0 / DT);
                        d.pos += d.vel * DT;
                        if d.vel.flat().length() > 1.0 {
                            d.heading = atan2(d.vel.x, d.vel.z);
                        }
                        if gap < 3.5 {
                            d.phase = FlightPhase::Hover(CHASER_HOVER_TICKS);
                        }
                        self.active[idx] = d;
                        true
                    }
                    FlightPhase::Hover(rem) => {
                        // Two distinct warning beeps as the Chaser locks on overhead.
                        if d.target < 2 && (rem == 118 || rem == 72) {
                            out.chaser_beep[d.target] = true;
                        }
                        // Hang directly over the target for 1 second so they see it and can duck into the barn
                        // or fire a last-moment boost!
                        let want = tgt_roof + V3::UP * 3.6;
                        let prev = d.vel;
                        d.vel = tgt.vel + (want - d.pos) * 11.0;
                        d.acc = (d.vel - prev) * (1.0 / DT);
                        d.pos += d.vel * DT;
                        d.heading = tgt.att.forward().heading();
                        if rem <= 1 {
                            d.phase = FlightPhase::Drop;
                        } else {
                            d.phase = FlightPhase::Hover(rem - 1);
                        }
                        self.active[idx] = d;
                        true
                    }
                    FlightPhase::Drop => {
                        let want = tgt_roof + V3::UP * 0.2;
                        let prev = d.vel;
                        let dir = (want - d.pos).unit_or(V3::UP * -1.0);
                        d.vel = tgt.vel + dir * 24.0;
                        d.acc = (d.vel - prev) * (1.0 / DT);
                        d.pos += d.vel * DT;
                        let hit = (d.pos - want).length() < 1.35 || d.pos.y <= tgt.roof_y + 0.5;
                        if hit {
                            // Three ways out: 1) Barn roof, 2) Umbrella (or roof-guard), 3) Push at the last moment!
                            if course.under_barn(tgt.pos) {
                                self.pops.push(PopFx {
                                    pos: v3(tgt.pos.x, course.barn_y + super::course::BARN_ROOF_HEIGHT, tgt.pos.z),
                                    tint: DroneKind::Chaser.tint(snowy),
                                    ticks: 36,
                                });
                                out.popped = true;
                                return false;
                            }
                            if tgt.boosting {
                                // Last-moment boost surges cleanly out from under the boxing glove!
                                self.pops.push(PopFx {
                                    pos: tgt_roof - tgt.att.forward() * 2.5,
                                    tint: [0.16, 0.72, 1.0],
                                    ticks: 36,
                                });
                                out.popped = true;
                                return false;
                            }
                            if self.consume_shield(d.target, tgt.pos, snowy) {
                                out.popped = true;
                                return false;
                            }
                            out.knocks[d.target] = Some(tgt.tiny);
                            out.hit_by[d.target] = Some(d.owner);
                            self.pops.push(PopFx { pos: tgt_roof, tint: DroneKind::Chaser.tint(snowy), ticks: 32 });
                            return false;
                        }
                        self.active[idx] = d;
                        true
                    }
                }
            }
            DroneKind::Splatter => {
                let tgt = racers[d.target];
                if !tgt.active {
                    return false;
                }
                let goal = v3(tgt.pos.x, tgt.roof_y + 0.9, tgt.pos.z) + tgt.att.forward().flat() * 1.2;
                let dist = (goal - d.pos).length();
                let speed = (tgt.vel.flat().length() * 1.7).max(26.0);
                let dir = (goal - d.pos).unit_or(V3::FORWARD);
                let prev = d.vel;
                d.vel = d.vel + (dir * speed - d.vel) * (DT * 8.0).min(1.0);
                d.acc = (d.vel - prev) * (1.0 / DT);
                d.pos += d.vel * DT;
                if d.vel.flat().length() > 1.0 {
                    d.heading = atan2(d.vel.x, d.vel.z);
                }
                if dist < 2.2 {
                    if self.consume_shield(d.target, tgt.pos, snowy) {
                        out.popped = true;
                        return false;
                    }
                    let seed = self.rng.next_u32();
                    self.splatter[d.target] = (SPLATTER_TICKS, seed);
                    out.hit_by[d.target] = Some(d.owner);
                    self.pops.push(PopFx { pos: goal, tint: DroneKind::Splatter.tint(snowy), ticks: 28 });
                    return false;
                }
                self.active[idx] = d;
                true
            }
        }
    }

    /// Orientation quaternion leaning in the direction of horizontal acceleration, like `quad.rs`.
    fn tilt_quat(acc: V3, heading: f64) -> Quat {
        let push = acc.flat().clamp_length(G0 * 0.75) + V3::UP * G0;
        let up = push.unit();
        let fwd = V3::from_heading(heading, 0.0);
        let right = up.cross(fwd).unit_or(v3(cos(heading), 0.0, -sin(heading)));
        let forward = right.cross(up).unit_or(fwd);
        Quat::look(forward, up)
    }

    /// Draw all pickup drones, roof-mounted drones, active flying drones with moving parts,
    /// tow cables, and pop bursts.
    pub fn draw(&self, racers: &[RacerInfo; MAX_RACERS], eye: V3, _snowy: bool, out: &mut Vec<Body>) {
        let put_drone = |out: &mut Vec<Body>, kind: DroneKind, pos: V3, turn: Quat, scale: f32, action: f32| {
            if (pos - eye).length_sq() > sq(420.0) {
                return;
            }
            out.push(Body {
                shape: kind.shape(),
                at: pos,
                turn,
                scale,
                tint: [1.0; 3],
                pose: [action.clamp(0.0, 1.0), 0.0, 0.0, 1.0],
                vel: V3::ZERO,
            });
        };

        // 1. Hovering pickup rows (showing all four home-made drone types across each row).
        let kinds = [DroneKind::Chaser, DroneKind::Splatter, DroneKind::Tow, DroneKind::Umbrella];
        for (idx, p) in self.pickups.iter().enumerate() {
            if p.respawn > 0 {
                continue;
            }
            let kind = kinds[idx % kinds.len()];
            let bob = 0.16 * sin(self.clock * 3.0 + p.phase);
            let turn = Quat::from_heading_pitch_bank(p.heading + 0.25 * sin(self.clock + p.phase), 0.0, 0.0);
            let tease = (0.25 + 0.25 * sin(self.clock * 2.4 + p.phase)) as f32;
            put_drone(out, kind, p.pos + V3::UP * bob, turn, 1.15, tease);
        }

        // 2. Carried roof drones (cycling during the 0.8 s pickup roulette, then settled & guarding).
        for (id, slot) in self.carried.iter().enumerate() {
            let Some(c) = slot else { continue };
            let r = racers[id];
            if !r.active {
                continue;
            }
            let lift = (1.0 - c.drop) * 1.8;
            let scale = if r.tiny { 0.52 } else { 0.96 };
            let at = v3(r.pos.x, r.roof_y + 0.26 + lift, r.pos.z);
            put_drone(out, c.shown_kind(), at, r.att, scale, 0.0);
        }

        // 3. Active flying drones with live action channel (glove punches, bucket tips, hook drops, umbrella opens).
        for d in &self.active {
            let turn = Self::tilt_quat(d.acc, d.heading);
            let (scale, action) = match d.kind {
                DroneKind::Chaser => {
                    let act = match d.phase {
                        FlightPhase::Chase => 0.15,
                        FlightPhase::Hover(_) => (0.35 + 0.25 * sin(self.clock * 16.0)) as f32,
                        FlightPhase::Drop => 1.0,
                    };
                    (1.25, act)
                }
                DroneKind::Splatter => {
                    let tgt = racers[d.target];
                    let dist = (tgt.pos - d.pos).flat().length();
                    let tip = ((14.0 - dist) / 11.0).clamp(0.08, 1.0) as f32;
                    (1.22, tip)
                }
                DroneKind::Tow => (1.22, 0.85),
                DroneKind::Umbrella => {
                    let elapsed = UMBRELLA_TICKS.saturating_sub(d.ticks_left);
                    let open = (f64::from(elapsed) / 42.0).clamp(0.0, 1.0) as f32;
                    (1.30, open)
                }
            };
            put_drone(out, d.kind, d.pos, turn, scale, action);

            if d.kind == DroneKind::Tow {
                let owner = racers[d.owner];
                if owner.active {
                    let nose = owner.pos + owner.att.forward() * 1.8 + V3::UP * 0.25;
                    let hook = d.pos - V3::UP * (1.85 * f64::from(scale));
                    let delta = hook - nose;
                    if delta.length() > 0.2 {
                        let mut prev = nose;
                        for seg_i in 1..=6 {
                            let u = seg_i as f64 / 6.0;
                            let next = nose + delta * u - V3::UP * (0.35 * u * (1.0 - u));
                            let seg = next - prev;
                            let seg_len = seg.length();
                            if seg_len > 0.02 {
                                out.push(Body {
                                    shape: Shape::Hawser,
                                    at: prev,
                                    turn: Quat::from_heading_pitch_bank(
                                        seg.heading(),
                                        atan2(seg.y, seg.flat().length()),
                                        0.0,
                                    ),
                                    scale: seg_len as f32,
                                    tint: [0.98, 0.82, 0.20],
                                    pose: [0.0; 4],
                                    vel: V3::ZERO,
                                });
                            }
                            prev = next;
                        }
                    }
                }
            }
        }

        // 4. Umbrella/barn pop bursts.
        for pop in &self.pops {
            let expand = 1.0 - pop.ticks as f32 / 36.0;
            for k in 0..4 {
                let a = wrap_pi(k as f64 * core::f64::consts::FRAC_PI_2 + f64::from(expand) * 2.0);
                let off = v3(sin(a), 0.35, cos(a)) * f64::from(0.5 + 1.6 * expand);
                out.push(Body {
                    shape: Shape::Stone,
                    at: pop.pos + off,
                    turn: Quat::IDENTITY,
                    scale: (0.28 * (1.0 - 0.6 * expand)).max(0.08),
                    tint: pop.tint,
                    pose: [0.0; 4],
                    vel: V3::ZERO,
                });
            }
        }
    }
}
