//! The attack helicopter raid over Turnagain Arm.
//!
//! Four stages along the grey water and north shore of Turnagain Arm:
//! 1. Low run-in along the water with one hovering drone to test the chin gun on.
//! 2. First column coming ashore onto the Seward Highway and railway toward Indian.
//! 3. Gun towers standing on the mud flats beside Bird Point, with a ridge to duck behind.
//! 4. The landing at the town with the four-legged walking crane whose four knees must be shot.
//!
//! Then quiet, thanks on the radio, and home to the apron (or turn away at any time and fly).

pub mod arms;
pub mod foes;
pub mod hands;
pub mod page;
#[cfg(test)]
mod tests;

use crate::helo::{Ask, HeloFlight, Sortie};
use crate::land::Land;
use arms::{Arms, Target};
use foes::{Foes, Kind, PropKind};
use guns_audio::Cue;
use guns_core::frame::RoundFrame;
use guns_core::math::{G0, PI, sin_cos, sq};
use guns_core::units::deg;
use guns_core::{DT, DeviceInput, JetId, Quat, Rng, V3, v3};
use guns_flight::helo::{self, Help};
use guns_render::guns_life::{Body, Puff, Shape};

/// Turnagain Arm raid start: low over the grey water heading ENE along the shore toward Girdwood flats.
pub const START_AT: (f64, f64) = (-5_400.0, -42_100.0);
pub const START_HEADING_DEG: f64 = 76.0;
pub const START_HEIGHT_M: f64 = 35.0;

/// Shore resupply truck positions on open flat road pullouts between stages.
const TRUCK_SPOTS: [[f64; 2]; 2] = [[-3_422.0, -40_984.0], [-1_736.0, -40_936.0]];
/// Horizontal / vertical proximity to a shore resupply truck to mend and refill, metres.
const RESUPPLY_RADIUS: f64 = 60.0;
const RESUPPLY_AGL: f64 = 28.0;
/// Seconds beside a shore supply truck to mend all damage and top off gun & rockets.
pub const RESUPPLY_SECS: f64 = 5.0;

/// The stages of a Turnagain Arm raid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Low along the water with one drone ahead to test the chin gun on.
    RunIn = 0,
    /// First column coming ashore onto the open beach and Seward Highway.
    Road = 1,
    /// Gun towers standing on the open mud flats beside the coastal ridge.
    Flats = 2,
    /// Landing at the town flat with the 32 m four-legged walking crane straddling road and railway.
    Town = 3,
    /// Quiet after the town is clear; radio says thank you, home to the apron.
    Home = 4,
}

impl Stage {
    pub const ALL_PARTS: [Stage; 4] = [Stage::RunIn, Stage::Road, Stage::Flats, Stage::Town];

    pub fn from_index(idx: usize) -> Option<Stage> {
        Self::ALL_PARTS.get(idx).copied()
    }

    pub fn map_name(self) -> &'static str {
        match self {
            Stage::RunIn => "TURNAGAIN ARM",
            Stage::Road => "BEACH ROAD",
            Stage::Flats => "BIRD FLATS",
            Stage::Town | Stage::Home => "GIRDWOOD TOWN",
        }
    }

    pub fn checkpoint(self) -> ((f64, f64), f64) {
        match self {
            Stage::RunIn => (START_AT, START_HEADING_DEG),
            Stage::Road => ((-4_560.0, -41_520.0), 58.0),
            Stage::Flats => ((-3_180.0, -41_220.0), 98.0),
            Stage::Town => ((-1_450.0, -41_160.0), 90.0),
            Stage::Home => ((-1_200.0, -41_100.0), 310.0),
        }
    }

    /// World map location `[east, north]` where this raid part takes place (for map replay pins).
    pub fn map_at(self) -> [f64; 2] {
        match self {
            Stage::RunIn => [-5_020.0, -42_010.0],
            Stage::Road => [-4_212.0, -41_247.0],
            Stage::Flats => [-2_680.0, -41_300.0],
            Stage::Town => [-1_027.0, -41_153.0],
            Stage::Home => [-1_027.0, -41_153.0],
        }
    }
}

/// One short plain radio line (following `docs/game/voice.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioLine {
    pub text: &'static str,
    pub age: f64,
}

/// How the raid ended or stands, for saving best result with its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub seed: u64,
    pub score: u32,
    pub cleared: bool,
}

/// Sound cues emitted during one simulation step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioEvents {
    pub cues: Vec<Cue>,
}

/// Full raid simulation attached to the tandem attack helicopter (`HeloPlay`).
#[derive(Clone, Debug)]
pub struct Raid {
    pub seed: u64,
    pub stage: Stage,
    pub arms: Arms,
    pub foes: Foes,
    pub hands: hands::RaidHands,
    pub intent: hands::Intent,
    /// Current Easy help setting (true: Easy aim/lead/rocket bend, slow rocket refill, double hits).
    pub easy: bool,
    /// Winter snow flag for impact effects.
    pub snow: bool,
    /// Number of hits taken by the helicopter in the current life.
    pub hits_taken: u32,
    /// Engines stopped after taking enough hits: helicopter is gliding down by itself.
    pub gliding: bool,
    /// Rolled out to a stop on open ground; rescue car arrives and one press retries from checkpoint.
    pub downed: bool,
    /// Player asked to retry from the last quiet checkpoint.
    pub wants_retry: bool,
    /// Player asked to step out into the rescue car after gliding down.
    pub wants_car: bool,
    /// Seconds spent in the current stage and in total.
    pub elapsed: f64,
    pub stage_time: f64,
    /// Last quiet checkpoint stage (used for one-press retry after glide-down).
    pub checkpoint: Stage,
    /// Total machines destroyed across the raid.
    pub total_kills: u32,
    /// Best score computed on completion (higher for fewer hits & faster clear, max 100).
    pub completed: Option<Record>,
    /// Active radio sentence, fading out after ~4.8 s.
    pub radio: Option<RadioLine>,
    /// Friendly shore resupply truck locations (x, y, z) and headings.
    pub trucks: Vec<(V3, f64)>,
    /// Rescue pickup truck position once downed & gliding/rolled out.
    pub rescue_car: Option<(V3, f64)>,
    /// True when running on the Alaska Turnagain Arm map vs a flat synthetic test plain.
    alaska: bool,
    /// Number of foes originally spawned in the current stage (for top red marks).
    pub stage_total: usize,
    /// Active sound cues queued during ticks, drained by `App`.
    pub audio: AudioEvents,
    /// Engine smoke emission counter when damaged.
    smoke_puffs: Vec<(V3, V3, u64, f32)>,
    tick: u64,
    /// Stage transition quiet delay before spawning the next group.
    quiet_wait: f64,
    /// Previous hit flash on the helicopter (`0..=1`, gone in 0.4 s) and direction the hit came from.
    pub hit_flash: f32,
    pub hit_from: Option<V3>,
    /// Short white hit mark at the sight (`0..=1`, ~0.14 s) and distinct kill mark (`0..=1`, ~0.28 s).
    pub hit_mark: f32,
    pub kill_mark: f32,
    /// Rapid-kill streak within 4 seconds (1..=4, drives rising knock pitch on destroy).
    pub kill_streak: u8,
    kill_streak_timer: f64,
    /// Brief slow-motion hitstop remaining, seconds (`0.06 s` on kill, `0.22 s` on last foe of a group).
    pub slow_mo: f64,
    slow_mo_phase: u8,
    /// True when the player chose reduced view movement (halves gun jump and aim climb).
    pub reduced_motion: bool,
    /// World lead intercept point for the active/nearest target in sight (for the expanding lead ring).
    pub lead_spot: Option<V3>,
    /// Active when fighting on Turnagain Arm; standby when taking off from the apron until heading south.
    pub engaged: bool,
    /// Front-seat AI spotter target (nearest alive foe, for edge mark in 1P).
    pub spotted: Option<V3>,
    /// Seconds spent parked/low beside a shore supply truck (`0..=5.0` s -> mends and refills fully).
    pub repair_progress: f64,
    truck_hinted: bool,
    /// Losses at each stage (`RunIn..=Town`); >= 2 silently spawns one robot fewer, unannounced.
    pub stage_losses: [u8; 4],
    /// When `Some(stage)`, this sortie plays only that single part from the map, keeping its best time.
    pub solo_stage: Option<Stage>,
    /// Clear time in seconds once a single-part map run is finished.
    pub solo_done: Option<f64>,
    /// Best time in seconds for this single part (updated on clear).
    pub solo_best: Option<f64>,
    /// Set true when a single-part run beats `solo_best`, consumed by `App` to save & play `Cue::NewBest`.
    pub solo_new_best: bool,
}

impl Raid {
    /// Start a new Turnagain Arm raid from a deterministic seed number.
    pub fn new(seed: u64, easy: bool, known_lessons: u8, snow: bool, land: &dyn Land) -> Self {
        Self::create(seed, easy, known_lessons, snow, true, land)
    }

    /// Start in standby on the apron: keeps normal apron takeoff/landing until flying south to Turnagain Arm.
    pub fn standby(seed: u64, easy: bool, known_lessons: u8, snow: bool, land: &dyn Land) -> Self {
        Self::create(seed, easy, known_lessons, snow, false, land)
    }

    /// Play a single raid part alone from the map at the place where it happens, keeping the best time.
    pub fn solo(
        stage: Stage,
        seed: u64,
        easy: bool,
        known_lessons: u8,
        snow: bool,
        best: Option<f64>,
        land: &dyn Land,
    ) -> Self {
        let mut raid = Self::create(seed, easy, known_lessons, snow, false, land);
        raid.engaged = true;
        raid.stage = stage;
        raid.checkpoint = stage;
        raid.solo_stage = Some(stage);
        raid.solo_best = best;
        raid.spawn_stage(stage, land);
        raid
    }

    fn create(seed: u64, easy: bool, known_lessons: u8, snow: bool, engaged: bool, land: &dyn Land) -> Self {
        let alaska = land.map().northern;
        let trucks = if alaska {
            TRUCK_SPOTS
                .iter()
                .map(|&[x, z]| (v3(x, land.height(x, z), z), deg(108.0)))
                .collect()
        } else {
            vec![(v3(250.0, land.height(250.0, 1200.0), 1200.0), 0.0)]
        };

        let mut raid = Self {
            seed,
            stage: Stage::RunIn,
            arms: Arms::new(seed),
            foes: Foes::new(seed ^ 0x51a7_33d1),
            hands: hands::RaidHands::saved(known_lessons),
            intent: hands::Intent::default(),
            easy,
            snow,
            hits_taken: 0,
            gliding: false,
            downed: false,
            wants_retry: false,
            wants_car: false,
            elapsed: 0.0,
            stage_time: 0.0,
            checkpoint: Stage::RunIn,
            total_kills: 0,
            completed: None,
            radio: engaged.then_some(RadioLine { text: "Low along the water. One drone ahead on the arm.", age: 0.0 }),
            trucks,
            rescue_car: None,
            alaska,
            stage_total: 0,
            audio: AudioEvents::default(),
            smoke_puffs: Vec::new(),
            tick: 0,
            quiet_wait: 0.0,
            hit_flash: 0.0,
            hit_from: None,
            hit_mark: 0.0,
            kill_mark: 0.0,
            kill_streak: 0,
            kill_streak_timer: 0.0,
            slow_mo: 0.0,
            slow_mo_phase: 0,
            reduced_motion: false,
            lead_spot: None,
            engaged,
            spotted: None,
            repair_progress: 0.0,
            truck_hinted: false,
            stage_losses: [0; 4],
            solo_stage: None,
            solo_done: None,
            solo_best: None,
            solo_new_best: false,
        };
        if engaged {
            raid.spawn_stage(Stage::RunIn, land);
        }
        raid
    }

    /// Hits before the helicopter trails smoke (3 normal, 6 with Easy).
    pub fn smoke_hits(&self) -> u32 {
        if self.easy { 6 } else { 3 }
    }

    /// Hits before both engines stop and it glides down (5 normal, 10 with Easy).
    pub fn engine_out_hits(&self) -> u32 {
        if self.easy { 10 } else { 5 }
    }

    /// Current stage's primary focal point (for guidance / AI / tests).
    pub fn focus_point(&self) -> Option<V3> {
        self.foes
            .list
            .iter()
            .filter(|f| f.alive)
            .map(|f| f.pos)
            .next()
    }

    /// Restart from the last quiet checkpoint with whole engines and full arms.
    pub fn retry_checkpoint(&mut self, land: &dyn Land) -> Sortie {
        let stage = self.checkpoint;
        self.stage = stage;
        self.arms = Arms::new(self.seed.wrapping_add(stage as u64 * 17));
        self.foes = Foes::new((self.seed ^ 0x51a7_33d1).wrapping_add(stage as u64 * 31));
        self.hands.rest();
        self.intent = hands::Intent::default();
        self.hits_taken = 0;
        self.gliding = false;
        self.downed = false;
        self.wants_retry = false;
        self.wants_car = false;
        self.stage_time = 0.0;
        self.quiet_wait = 0.0;
        self.rescue_car = None;
        self.smoke_puffs.clear();
        self.hit_flash = 0.0;
        self.hit_from = None;
        self.hit_mark = 0.0;
        self.kill_mark = 0.0;
        self.kill_streak = 0;
        self.kill_streak_timer = 0.0;
        self.slow_mo = 0.0;
        self.slow_mo_phase = 0;
        self.lead_spot = None;
        self.repair_progress = 0.0;
        self.solo_done = None;
        self.solo_new_best = false;
        self.spawn_stage(stage, land);
        let (from, heading) = if self.alaska {
            stage.checkpoint()
        } else {
            ((0.0, (stage as usize as f64) * 1400.0), 0.0)
        };
        Sortie::gunship(from, heading, START_HEIGHT_M)
    }

    /// Speak a short plain radio sentence.
    pub fn say(&mut self, text: &'static str) {
        self.radio = Some(RadioLine { text, age: 0.0 });
    }

    /// Read single-player or two-player raid inputs, returning filtered pilot input for `HeloHands`.
    pub fn read(
        &mut self,
        pilot: &DeviceInput,
        gunner: Option<&DeviceInput>,
        flight: &HeloFlight,
        land: &dyn Land,
        dt: f64,
    ) -> DeviceInput {
        if !self.engaged {
            // In apron standby, only engage automatically once flying south toward Turnagain Arm.
            if flight.helo.pos.z < -26_000.0 && !flight.helo.on_ground() {
                self.engaged = true;
                self.say("Low along the water. One drone ahead on the arm.");
                self.spawn_stage(Stage::RunIn, land);
            } else {
                self.intent = hands::Intent::default();
                return *pilot;
            }
        }
        if self.downed || self.solo_done.is_some() {
            let press = pilot.pressed & (guns_core::button::A | guns_core::button::CLICK | guns_core::button::X) != 0
                || pilot.keys_pressed & (guns_core::key::ENTER | guns_core::key::SPACE) != 0
                || gunner.is_some_and(|g| g.pressed & (guns_core::button::A | guns_core::button::CLICK) != 0);
            if press {
                self.wants_retry = true;
            }
            let car = self.downed
                && (pilot.pressed & guns_core::button::B != 0 || pilot.keys_pressed & guns_core::key::R != 0);
            if car {
                self.wants_car = true;
            }
            self.intent = hands::Intent::default();
            return DeviceInput { device: pilot.device, pads: pilot.pads, ..Default::default() };
        }
        let pos = flight.helo.pos;
        let moment = hands::Moment {
            foe_in_range: self.foes.list.iter().any(|f| f.alive && (f.pos - pos).length() < 1_300.0),
            heavy_ahead: self.foes.list.iter().any(|f| {
                f.alive
                    && matches!(f.kind, Kind::Hull | Kind::Tower | Kind::Crane)
                    && (f.pos - pos).length() < 1_450.0
            }),
            distant_foe: self.foes.list.iter().any(|f| {
                f.alive && matches!(f.kind, Kind::Tower | Kind::Crane) && (f.pos - pos).length() < 1_600.0
            }),
            lit_by_foe: !self.foes.beams.is_empty(),
        };
        self.intent = self.hands.read(pilot, gunner, flight, moment, land, dt);
        hands::RaidHands::filter_flight(pilot)
    }

    /// Apply any Remote/Touch auto-height override or engine-out autorotation glide override to `Ask`.
    pub fn adjust_ask(&self, ask: &mut Ask, flight: &HeloFlight, land: &dyn Land) {
        if self.gliding {
            // Guide smoothly toward nearest dry flat ground during engine-out glide.
            let pos = flight.helo.pos;
            let best = dry_spot(pos, flight.helo.att.forward(), land);
            let to = (best - pos).flat();
            let heading = flight.helo.att.heading_pitch_bank().0;
            let turn = guns_core::math::wrap_pi(to.heading() - heading);
            *ask = Ask::Sticks(
                helo::Ask {
                    help: Help::Easy,
                    pitch: -0.35,
                    roll: (turn * 0.4).clamp(-0.35, 0.35),
                    yaw: (turn * 0.5).clamp(-0.4, 0.4),
                    ..Default::default()
                },
                0.0,
            );
            return;
        }
        if let Some(climb) = self.intent.auto_climb
            && let Ask::Sticks(a, _) = ask
        {
            a.climb = climb;
        }
    }

    /// Consume one real 1/120 s tick of slow-mo pacing: returns `true` when the sim should advance.
    /// During hitstop (`0.06 s` on kill, `0.22 s` on group finale), simulation advances at 1/4 speed.
    pub fn advance_slow_mo(&mut self) -> bool {
        if self.slow_mo <= 0.0 {
            self.slow_mo_phase = 0;
            return true;
        }
        self.slow_mo = (self.slow_mo - DT).max(0.0);
        self.slow_mo_phase = self.slow_mo_phase.wrapping_add(1);
        self.slow_mo_phase.is_multiple_of(4)
    }

    /// Advance the raid simulation by one fixed 1/120 s step.
    ///
    /// `sight_dir` is the world-space direction the pilot (1P) or front-seat gunner (2P) is looking.
    pub fn step(&mut self, flight: &mut HeloFlight, sight_dir: V3, land: &dyn Land) {
        if !self.engaged {
            return;
        }
        self.tick += 1;
        self.elapsed += DT;
        self.stage_time += DT;
        self.hit_flash = (self.hit_flash - DT as f32 * 2.5).max(0.0);
        self.hit_mark = (self.hit_mark - DT as f32 * 7.2).max(0.0);
        self.kill_mark = (self.kill_mark - DT as f32 * 3.6).max(0.0);
        if self.kill_streak_timer > 0.0 {
            self.kill_streak_timer = (self.kill_streak_timer - DT).max(0.0);
            if self.kill_streak_timer == 0.0 {
                self.kill_streak = 0;
            }
        }
        self.arms.reduced_motion = self.reduced_motion;

        if let Some(line) = &mut self.radio {
            line.age += DT;
            if line.age > 5.0 {
                self.radio = None;
            }
        }
        self.smoke_puffs.retain(|(_, _, born, _)| self.tick - *born < (3.0 / DT) as u64);

        let pos = flight.helo.pos;
        let vel = flight.helo.vel;
        let att = flight.helo.att;

        // If helicopter took 3+ hits (6+ Easy), trail smoke behind the rotor mast.
        if self.hits_taken >= self.smoke_hits() && self.tick.is_multiple_of(8) {
            self.smoke_puffs.push((pos + att.up() * 0.9 - att.forward() * 1.2, vel * 0.35 + V3::UP * 1.4, self.tick, 0.75));
        }

        // Check shore resupply truck proximity: 5 seconds beside a truck mends damage and refills arms.
        if !self.gliding && !self.downed {
            let needs_service = self.hits_taken > 0
                || self.arms.gun_rounds < arms::GUN_CAPACITY
                || self.arms.rockets_left < arms::ROCKET_CAPACITY;
            let by_truck = self.trucks.iter().any(|&(truck_pos, _)| {
                (truck_pos - pos).flat().length() < RESUPPLY_RADIUS && flight.helo.height < RESUPPLY_AGL
            });
            if by_truck && needs_service {
                self.repair_progress = (self.repair_progress + DT).min(RESUPPLY_SECS);
                if self.arms.resupply_tick() && self.tick.is_multiple_of(60) {
                    self.audio.cues.push(Cue::Filled);
                }
                if self.repair_progress >= RESUPPLY_SECS {
                    self.hits_taken = 0;
                    self.arms.gun_rounds = arms::GUN_CAPACITY;
                    self.arms.rockets_left = arms::ROCKET_CAPACITY;
                    self.arms.heat = 0.0;
                    self.arms.overheated = 0.0;
                    self.repair_progress = 0.0;
                    self.audio.cues.push(Cue::Filled);
                    self.say("Patched up and full. Back out there.");
                }
            } else {
                self.repair_progress = (self.repair_progress - DT * 0.5).max(0.0);
                if !self.truck_hinted
                    && self.stage >= Stage::Road
                    && self.stage < Stage::Home
                    && self.radio.is_none()
                    && (self.hits_taken >= 2 || self.arms.rockets_left <= 6)
                {
                    self.truck_hinted = true;
                    self.say("Supply truck on the road pullout. Land beside it to mend and refill.");
                }
            }
        }

        // Step player weapons against live targets.
        let targets: Vec<Target> = self.foes.targets();
        let can_fire = !self.gliding && !self.downed && flight.crashed.is_none();
        let fired = self.arms.step(
            pos,
            vel,
            att,
            sight_dir,
            can_fire && self.intent.gun_down,
            can_fire && self.intent.rocket_down,
            can_fire && self.intent.rocket_pressed,
            self.easy,
            self.snow,
            &targets,
            land,
        );
        // Clear one-shot tap press after first tick of the frame.
        self.intent.rocket_pressed = false;

        if fired.gun_shots > 0 {
            self.audio.cues.push(Cue::Cannon);
        }
        if fired.rockets_fired > 0 {
            self.audio.cues.push(Cue::Rocket);
        }
        if fired.refilled {
            self.audio.cues.push(Cue::Filled);
        }

        // Step enemy machines & apply player hits.
        let mut foe_out = self.foes.step(pos, vel, !self.gliding && !self.downed, self.easy, land);
        self.foes.apply_strikes(&fired.strikes, &mut foe_out);

        if foe_out.foe_hits > 0 {
            self.hit_mark = 1.0;
            // Distinct armour knock per kind of armour: light (drone), medium (walker), heavy (hull/tower/crane).
            if foe_out.hit_armour[2] {
                self.audio.cues.push(Cue::MetalHitHeavy);
            } else if foe_out.hit_armour[0] {
                self.audio.cues.push(Cue::MetalHitLight);
            } else {
                self.audio.cues.push(Cue::MetalHit);
            }
        }
        if foe_out.kills > 0 {
            self.total_kills += foe_out.kills;
            self.kill_mark = 1.0;
            let last_of_group = self.foes.alive_count() == 0;
            self.slow_mo = self.slow_mo.max(if last_of_group { 0.22 } else { 0.06 });
            for _ in 0..foe_out.kills {
                self.kill_streak = (self.kill_streak + 1).min(4);
                self.kill_streak_timer = 4.0;
                let kill_cue = match self.kill_streak {
                    1 => Cue::Kill1,
                    2 => Cue::Kill2,
                    3 => Cue::Kill3,
                    _ => Cue::Kill4,
                };
                self.audio.cues.push(kill_cue);
            }
        }
        if let Some(prop) = foe_out.prop_blown {
            self.audio.cues.push(Cue::Kill1);
            let line = match prop {
                PropKind::FuelDrums => "Fuel drums went up. Good shot.",
                PropKind::Crates => "Their crates are gone.",
                PropKind::Bridge => "Their bridge is down. That will slow them.",
            };
            self.say(line);
        }
        if foe_out.knee_broken && foe_out.kills == 0 {
            self.say("Knee is out. Hit the other legs.");
        }
        if foe_out.fence_broken {
            self.say("Fence down at the town edge. Hold them there.");
        }

        // Compute world lead intercept point for the expanding HUD lead ring.
        let live_targets = self.foes.targets();
        self.lead_spot = if can_fire && self.stage != Stage::Home {
            self.arms.lead_spot(pos, vel, att, sight_dir, &live_targets, land)
        } else {
            None
        };

        // Incoming enemy hits on the helicopter.
        if foe_out.player_hits > 0 && !self.gliding && !self.downed {
            self.hits_taken += foe_out.player_hits;
            self.hit_flash = 1.0;
            self.hit_from = foe_out.hit_from;
            self.audio.cues.push(Cue::GotMe);
            if self.hits_taken >= self.engine_out_hits() {
                self.gliding = true;
                flight.helo.engines = [false, false];
                let idx = self.stage as usize;
                if idx < self.stage_losses.len() {
                    self.stage_losses[idx] = self.stage_losses[idx].saturating_add(1);
                }
                self.say("Both engines stopped. Gliding down to open ground.");
            } else if self.hits_taken == self.smoke_hits() {
                self.say("Engine smoking. Duck behind the ridge.");
            }
        }

        // Handle engine-out glide down and rollout -> rescue car arrival.
        if self.gliding && !self.downed {
            // Keep helicopter gentle on touchdown so nobody dies in the autorotation rollout.
            if flight.helo.on_ground() || flight.helo.height < 0.8 {
                flight.helo.broken = None;
                flight.crashed = None;
                if flight.helo.vel.flat().length() < 2.0 {
                    self.downed = true;
                    let side = att.right().flat().unit_or(V3::RIGHT);
                    let car_pos = pos + side * 26.0;
                    let car_at = v3(car_pos.x, land.height(car_pos.x, car_pos.z), car_pos.z);
                    self.rescue_car = Some((car_at, (pos - car_at).flat().heading()));
                    self.say("Down safe. Truck is coming up for the crew.");
                }
            } else if flight.helo.afloat > 0.0 {
                // If forced onto shallow tidal flat, still bring crew safely down without death.
                flight.helo.broken = None;
                flight.crashed = None;
                self.downed = true;
                let shore = dry_spot(pos, att.forward(), land);
                self.rescue_car = Some((shore, (pos - shore).flat().heading()));
                self.say("Down on the flat. Truck is on the shore.");
            }
        } else if self.downed
            && let Some((car_pos, car_h)) = &mut self.rescue_car
        {
            // Drive the rescue pickup smoothly up to 11 m beside the helicopter.
            let to = (pos - *car_pos).flat();
            let dist = to.length();
            if dist > 11.0 {
                let dir = to / dist;
                *car_h = dir.heading();
                *car_pos += dir * (8.5 * DT);
                car_pos.y = land.height(car_pos.x, car_pos.z);
            }
        }

        // Update front-seat AI spotter mark (nearest alive foe).
        self.spotted = self
            .foes
            .list
            .iter()
            .filter(|f| f.alive)
            .min_by(|a, b| (a.pos - pos).length_sq().total_cmp(&(b.pos - pos).length_sq()))
            .map(|f| f.pos + V3::UP * (f.kind.eye_height() * 0.7));

        // Stage progression.
        self.advance_stage(pos, land);
    }

    fn advance_stage(&mut self, player_pos: V3, land: &dyn Land) {
        if self.stage == Stage::Home || self.gliding || self.downed || self.solo_done.is_some() {
            return;
        }
        let alive = self.foes.alive_count();
        if self.solo_stage.is_some() {
            if alive == 0 {
                self.quiet_wait += DT;
                if self.quiet_wait < 0.9 {
                    return;
                }
                self.quiet_wait = 0.0;
                let secs = self.stage_time;
                self.solo_done = Some(secs);
                if self.solo_best.is_none_or(|b| secs < b) {
                    self.solo_best = Some(secs);
                    self.solo_new_best = true;
                    self.say("New best time. Press again to fly this place once more.");
                } else {
                    self.say("Clear. Press again to fly this place once more.");
                }
                self.audio.cues.push(Cue::Won);
            } else {
                self.quiet_wait = 0.0;
            }
            return;
        }
        // Run-in also advances if the player flies past the intro drone toward the road landing.
        let passed_run_in = self.stage == Stage::RunIn
            && self.alaska
            && player_pos.x > -4_650.0;
        if alive == 0 || passed_run_in {
            self.quiet_wait += DT;
            if self.quiet_wait < 2.2 {
                return;
            }
            self.quiet_wait = 0.0;
            let next = match self.stage {
                Stage::RunIn => Stage::Road,
                Stage::Road => Stage::Flats,
                Stage::Flats => Stage::Town,
                Stage::Town => Stage::Home,
                Stage::Home => Stage::Home,
            };
            self.stage = next;
            self.checkpoint = next;
            self.stage_time = 0.0;
            if next == Stage::Home {
                let penalty = self.hits_taken * 5 + self.foes.broken_fences.len() as u32 * 4;
                let score = 100u32.saturating_sub(penalty).max(25);
                self.completed = Some(Record { seed: self.seed, score, cleared: true });
                self.audio.cues.push(Cue::Won);
                self.say("Thank you. Town is clear. Home to the apron.");
            } else {
                self.spawn_stage(next, land);
            }
        } else {
            self.quiet_wait = 0.0;
        }
    }

    /// Spawn a stage's enemy composition, deterministically varied by `self.seed`.
    /// Every machine is placed in open water, beach, road, or flat ground (never under trees)
    /// at 150 to 500 m engagement range along the approach.
    fn spawn_stage(&mut self, stage: Stage, land: &dyn Land) {
        let mut r = Rng::stream(self.seed, "raid stage", stage as u64);
        let jitter = |rng: &mut Rng, span: f64| (rng.unit() - 0.5) * 2.0 * span;
        let place = |x: f64, z: f64| open_spot(x, z, land);
        let before = self.foes.alive_count();
        // Losing twice at the same stage silently removes one robot, unannounced.
        let mercy = usize::from((stage as usize) < self.stage_losses.len() && self.stage_losses[stage as usize] >= 2);

        match stage {
            Stage::RunIn => {
                // One lone hovering drone ~380 m ahead over open Turnagain Arm water.
                let (x, z) = if self.alaska {
                    (-5_030.0 + jitter(&mut r, 45.0), -42_010.0 + jitter(&mut r, 45.0))
                } else {
                    (jitter(&mut r, 40.0), 360.0 + jitter(&mut r, 40.0))
                };
                let p = place(x, z);
                self.foes.spawn(Kind::Drone, p, vec![[p.x + 280.0, p.z + 70.0]], land);
            }
            Stage::Road => {
                // Amphibious column coming ashore onto the open beach and Seward Highway at 150–450 m.
                self.say("Red machines coming ashore on the road ahead.");
                let road_goal = if self.alaska {
                    vec![[-3_422.0, -40_984.0], [-1_843.0, -40_878.0]]
                } else {
                    vec![[0.0, 2_200.0]]
                };
                let extra = usize::from(r.unit() > 0.5);
                let hulls = if cfg!(target_arch = "wasm32") { 2 } else { 2 + extra };
                for i in 0..hulls {
                    let (x, z) = if self.alaska {
                        (-4_280.0 + i as f64 * 95.0 + jitter(&mut r, 22.0), -41_410.0 + i as f64 * 28.0 + jitter(&mut r, 20.0))
                    } else {
                        (-65.0 + i as f64 * 70.0, 680.0 + i as f64 * 55.0)
                    };
                    self.foes.spawn(Kind::Hull, place(x, z), road_goal.clone(), land);
                }
                let walkers = (if cfg!(target_arch = "wasm32") { 3 } else { 4 + extra }).saturating_sub(mercy).max(1);
                for i in 0..walkers {
                    let (x, z) = if self.alaska {
                        (-4_230.0 + i as f64 * 48.0 + jitter(&mut r, 16.0), -41_270.0 + jitter(&mut r, 18.0))
                    } else {
                        (-80.0 + i as f64 * 42.0, 740.0 + i as f64 * 35.0)
                    };
                    self.foes.spawn(Kind::Walker, place(x, z), road_goal.clone(), land);
                }
                // Helpful shore props: a stack of their crates beside the walkers & a bridge of their own across the road.
                let (crates_at, bridge_at, bridge_h) = if self.alaska {
                    (place(-4_205.0, -41_265.0), place(-4_060.0, -41_210.0), deg(68.0))
                } else {
                    (place(-35.0, 738.0), place(0.0, 810.0), 0.0)
                };
                self.foes.spawn_prop(PropKind::Crates, crates_at, deg(40.0), land);
                self.foes.spawn_prop(PropKind::Bridge, bridge_at, bridge_h, land);
                let d_at = if self.alaska { place(-4_160.0, -41_340.0) } else { place(0.0, 710.0) };
                self.foes.spawn_drone_trio(d_at, road_goal, land);
            }
            Stage::Flats => {
                // Gun towers standing out on the open mud flats beside the coastal ridge.
                self.say("Gun towers on the flats. Use the ridge.");
                let towers = (if cfg!(target_arch = "wasm32") { 3 } else { 4 + usize::from(r.unit() > 0.5) })
                    .saturating_sub(mercy)
                    .max(1);
                let mut first_towers = Vec::new();
                for i in 0..towers {
                    let (x, z) = if self.alaska {
                        (-2_840.0 + i as f64 * 115.0 + jitter(&mut r, 28.0), -41_340.0 + (i % 2) as f64 * 75.0 + jitter(&mut r, 26.0))
                    } else {
                        (-130.0 + i as f64 * 85.0, 1_450.0 + jitter(&mut r, 45.0))
                    };
                    let p = place(x, z);
                    self.foes.spawn(Kind::Tower, p, vec![], land);
                    if first_towers.len() < 2 {
                        first_towers.push(p);
                    }
                }
                // Fuel drums placed beside the first two gun towers: shooting them blasts the tower.
                for (i, tp) in first_towers.iter().enumerate() {
                    let dp = place(tp.x + if i == 0 { 11.0 } else { -11.0 }, tp.z + 7.0);
                    self.foes.spawn_prop(PropKind::FuelDrums, dp, deg(25.0 * i as f64), land);
                }
                let d_at = if self.alaska { place(-2_640.0, -41_260.0) } else { place(0.0, 1_420.0) };
                self.foes.spawn_drone_trio(d_at, vec![[d_at.x + 260.0, d_at.z + 40.0]], land);
            }
            Stage::Town => {
                // 32 m four-legged walking crane on the dead-flat town road & railway at Girdwood Junction.
                self.say("Walking crane at the town. Shoot its four knees.");
                let town_goal = if self.alaska {
                    vec![[-937.0, -41_052.0], [-780.0, -40_950.0]]
                } else {
                    vec![[0.0, 2_500.0]]
                };
                let crane_at = if self.alaska {
                    // Dead-flat (`span = 0.00 m`, `canopy = 0.0`) right over the Seward Hwy & railway by town.
                    place(-1_020.0 + jitter(&mut r, 14.0), -41_140.0 + jitter(&mut r, 14.0))
                } else {
                    place(0.0, 2_100.0)
                };
                if let Some(cid) = self.foes.spawn(Kind::Crane, crane_at, town_goal.clone(), land)
                    && let Some(c) = self.foes.list.iter_mut().find(|f| f.id == cid)
                    && self.alaska
                {
                    // Align crane portal squarely along the highway & railway corridor.
                    c.heading = deg(119.0);
                    c.plant_feet(land);
                }

                let escorts = (if cfg!(target_arch = "wasm32") { 2usize } else { 3usize }).saturating_sub(mercy).max(1);
                for i in 0..escorts {
                    let (s, c) = sin_cos(i as f64 * 2.1 + r.unit());
                    let at = place(crane_at.x - 55.0 + s * 65.0, crane_at.z - 40.0 + c * 55.0);
                    self.foes.spawn(if i == 0 { Kind::Hull } else { Kind::Walker }, at, town_goal.clone(), land);
                }
                // Fuel drums beside the crane's town approach.
                self.foes.spawn_prop(PropKind::FuelDrums, place(crane_at.x - 24.0, crane_at.z - 12.0), deg(119.0), land);
                self.foes.spawn_drone_trio(place(crane_at.x - 70.0, crane_at.z - 20.0), town_goal, land);
            }
            Stage::Home => {}
        }
        self.stage_total = self.foes.alive_count().saturating_sub(before).max(self.foes.alive_count());
    }

    /// Drain queued audio cues for `App::sound`.
    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.audio.cues)
    }

    /// All tracers (player gun rounds, rockets, and incoming enemy bolts).
    pub fn rounds(&self, player_id: JetId) -> Vec<RoundFrame> {
        let mut out = self.arms.rounds(player_id);
        out.extend(self.foes.rounds());
        out
    }

    /// All 3D bodies (enemy machines, wrecks, debris, fallen fences, friendly shore supply trucks, rescue car).
    pub fn bodies(&self) -> Vec<Body> {
        let mut out = self.foes.bodies();
        // Friendly shore resupply trucks (pale olive with amber beacon).
        for &(at, heading) in &self.trucks {
            let turn = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
            out.push(Body { shape: Shape::FuelTruck, at, turn, tint: [0.22, 0.28, 0.18], scale: 1.1, pose: [0.0; 4], vel: V3::ZERO });
            out.push(Body { shape: Shape::Beacon, at: at + V3::UP * 3.1, turn, tint: [0.98, 0.65, 0.10], scale: 1.4, pose: [0.0; 4], vel: V3::ZERO });
        }
        // Rescue pickup truck coming for the crew after an engine-out glide down.
        if let Some((at, heading)) = self.rescue_car {
            let turn = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
            out.push(Body { shape: Shape::Pickup, at, turn, tint: [0.16, 0.28, 0.42], scale: 1.0, pose: [0.0; 4], vel: V3::ZERO });
        }
        out
    }

    /// All smoke trails, splashes, hit sparks, burning wrecks, and damaged-engine smoke.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut out = self.arms.puffs(eye, land);
        out.extend(self.foes.puffs(eye, land));
        for &(at, vel, born, thick) in &self.smoke_puffs {
            let age = (self.tick - born) as f64 * DT;
            let share = (age / 3.0).min(1.0);
            let p = at + vel * age + V3::UP * (1.8 * age);
            out.push(Puff {
                at: p,
                radius: 0.9 + 5.5 * share.sqrt() as f32,
                thick: thick * sq(1.0 - share) as f32,
                color: [0.16, 0.16, 0.17],
                above: (p.y - land.height(p.x, p.z)).max(0.05) as f32,
                seed: (born % 97) as f32 * 0.01,
                age: age as f32,
                lies: 0.0,
            });
        }
        out
    }

    /// Small camera shake offset (`[pitch_rad, roll_rad]`) from per-shot view jump and rocket shudder,
    /// halved when reduced view motion is active.
    pub fn camera_shake(&self) -> (f64, f64) {
        self.arms.camera_motion(self.reduced_motion)
    }

    /// Helper: keep `G0` used without warning.
    pub const GRAVITY: f64 = G0;
}

/// Place a machine on open ground (never under trees): if `canopy > 0.1`, nudge onto the nearest clear flat spot.
fn open_spot(x: f64, z: f64, land: &dyn Land) -> V3 {
    if land.canopy(x, z) <= 0.1 {
        return v3(x, land.height(x, z), z);
    }
    for radius in [18.0, 36.0, 60.0, 95.0] {
        for i in 0..12 {
            let (s, c) = sin_cos(i as f64 * (2.0 * PI / 12.0));
            let cx = x + s * radius;
            let cz = z + c * radius;
            if land.canopy(cx, cz) <= 0.1 {
                return v3(cx, land.height(cx, cz), cz);
            }
        }
    }
    v3(x, land.height(x, z), z)
}

/// Find nearby dry flat ground ahead or beside the helicopter for an engine-out glide.
fn dry_spot(pos: V3, forward: V3, land: &dyn Land) -> V3 {
    let base_h = forward.flat().heading();
    let mut best = pos + forward.flat().unit_or(V3::FORWARD) * 280.0;
    let mut best_score = f64::MIN;
    for angle in [-1.2, -0.6, 0.0, 0.6, 1.2, PI] {
        for dist in [180.0, 350.0, 600.0] {
            let (s, c) = sin_cos(base_h + angle);
            let p = v3(pos.x + s * dist, 0.0, pos.z + c * dist);
            let h = land.height(p.x, p.z);
            let wet = land.wet(p.x, p.z) || h <= 0.4;
            let slope = (land.height(p.x + 12.0, p.z) - h).abs() + (land.height(p.x, p.z + 12.0) - h).abs();
            let score = if wet { -500.0 } else { 200.0 } - slope * 8.0 - angle.abs() * 35.0;
            if score > best_score {
                best_score = score;
                best = v3(p.x, h, p.z);
            }
        }
    }
    best
}
