//! One-stick, one-button fishing simulation at the wooden lake dock.
//!
//! Steps of 1/120 s, exact deterministic math through `guns_core::math`, generous and smooth so
//! a child with a television remote (one stick + one button) can cast, feel a bite, reel in, and
//! celebrate a real Alaskan fish — with zero punishing snaps or lost gear.

use crate::home::fish::{CaughtFish, FishBook, Rng, Season, roll_catch};
use crate::home::shop::{Lure, Rod, TackleBox};
use crate::home::sites::Placement;
use guns_core::math::{PI, atan2, cos, lag, sin, sin_cos, smoothstep};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Puff, Shape, Wake};
use guns_render::models::living::homestead::{DOCK_DECK_Y, DOCK_END_Z};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// Walking freely on the dock or shore.
    #[default]
    Idle,
    /// Standing at the dock rail with rod in hand, aiming out over the lake.
    Aiming,
    /// Holding the one button to charge cast distance (releases to cast, or auto-casts at peak).
    Charging,
    /// Bobber arcing smoothly out over the water.
    Casting,
    /// Bobber drifting on ripples; gentle stick nudges attract fish!
    Waiting,
    /// A fish is biting! Bobber plunges + bright icon pulse; press the button to hook.
    Biting,
    /// Hold the one button to reel in while steering the stick gently with the fish.
    Reeling,
    /// Fish landed and displayed in celebration! Press button to continue.
    Landed,
}

#[derive(Clone, Debug)]
pub struct Fishing {
    pub phase: Phase,
    pub season: Season,
    /// Aim angle relative to dock forward (+Z north), radians in `[-0.65, +0.65]`.
    pub aim_yaw: f64,
    /// Cast power 0..1 while charging.
    pub charge: f64,
    /// Charge sweep direction (+1 rising, -1 falling) so holding the button pulses smoothly.
    charge_dir: f64,
    /// Time in current phase, seconds.
    pub phase_time: f64,
    /// Target wait time before the next bite, seconds.
    wait_target: f64,
    /// Bobber local coordinates relative to dock placement (X across, Y above water, Z out over lake).
    pub bobber: V3,
    pub cast_start: V3,
    pub cast_end: V3,
    /// Distance of hooked fish from the dock tip, metres.
    pub fish_dist: f64,
    pub fish_lateral: f64,
    /// Side-to-side run direction of the hooked fish (-1 left .. +1 right).
    pub fish_pull: f64,
    /// Line tension 0..1 (green sweet spot < 0.72; gently gives slack near 1.0, never snaps gear!).
    pub tension: f64,
    /// Current hooked/landed fish.
    pub active_fish: Option<CaughtFish>,
    /// Whether the most recent catch was a brand-new species or personal best in the Fish Book.
    pub last_new_species: bool,
    pub last_new_record: bool,
    /// Smooth rod bend angle for 3D rendering, radians.
    pub rod_bend: f64,
    /// Total fishing clock for water ripples.
    pub time: f64,
    rng: Rng,
}

impl Default for Fishing {
    fn default() -> Fishing {
        Fishing::new(2026_0904)
    }
}

impl Fishing {
    pub fn new(seed: u64) -> Fishing {
        Fishing {
            phase: Phase::Idle,
            season: Season::Summer,
            aim_yaw: 0.0,
            charge: 0.0,
            charge_dir: 1.0,
            phase_time: 0.0,
            wait_target: 3.5,
            bobber: v3(0.0, 0.0, f64::from(DOCK_END_Z) + 8.0),
            cast_start: v3(0.0, 2.0, f64::from(DOCK_END_Z)),
            cast_end: v3(0.0, 0.0, f64::from(DOCK_END_Z) + 12.0),
            fish_dist: 12.0,
            fish_lateral: 0.0,
            fish_pull: 0.0,
            tension: 0.0,
            active_fish: None,
            last_new_species: false,
            last_new_record: false,
            rod_bend: 0.0,
            time: 0.0,
            rng: Rng::new(seed),
        }
    }

    pub fn is_active(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Where the player stands on the dock rail while fishing (dock-local coordinates).
    pub fn angler_local() -> V3 {
        v3(0.0, f64::from(DOCK_DECK_Y), f64::from(DOCK_END_Z) - 1.15)
    }

    /// Begin fishing at the end of the dock.
    pub fn begin(&mut self) {
        self.phase = Phase::Aiming;
        self.phase_time = 0.0;
        self.charge = 0.35;
        self.charge_dir = 1.0;
        self.tension = 0.0;
        self.active_fish = None;
    }

    /// Step back off the rail to walk freely again.
    pub fn stop(&mut self) {
        self.phase = Phase::Idle;
        self.phase_time = 0.0;
        self.tension = 0.0;
        self.active_fish = None;
        self.rod_bend = 0.0;
    }

    /// One exact 1/120 s step using strictly ONE stick (`[-1..1, -1..1]`) and ONE button (`down`, `pressed`, `released`).
    /// Returns `true` when a fish was just landed and saved into the book & bucket!
    pub fn step(
        &mut self,
        stick: [f64; 2],
        button_down: bool,
        button_pressed: bool,
        button_released: bool,
        tackle: &mut TackleBox,
        book: &mut FishBook,
    ) -> bool {
        self.time += DT;
        self.phase_time += DT;
        let rod = tackle.equipped_rod.spec();
        let lure = tackle.equipped_lure.spec();
        let mut landed_now = false;

        match self.phase {
            Phase::Idle => {
                self.rod_bend += (0.0 - self.rod_bend) * lag(DT, 0.12);
            }
            Phase::Aiming => {
                // Tilt stick left/right to aim across the lake; pull stick straight back (< -0.75 for 0.45s) to step away.
                self.aim_yaw = (self.aim_yaw + stick[0] * 1.15 * DT).clamp(-0.62, 0.62);
                self.rod_bend += (0.04 - self.rod_bend) * lag(DT, 0.12);
                if stick[1] < -0.75 && self.phase_time > 0.45 && !button_down {
                    self.stop();
                    return false;
                }
                if button_pressed {
                    self.phase = Phase::Charging;
                    self.phase_time = 0.0;
                    self.charge = 0.25;
                    self.charge_dir = 1.0;
                }
            }
            Phase::Charging => {
                self.aim_yaw = (self.aim_yaw + stick[0] * 0.65 * DT).clamp(-0.62, 0.62);
                self.charge += self.charge_dir * 0.95 * DT;
                if self.charge >= 1.0 {
                    self.charge = 1.0;
                    self.charge_dir = -1.0;
                } else if self.charge <= 0.20 {
                    self.charge = 0.20;
                    self.charge_dir = 1.0;
                }
                self.rod_bend += (-0.38 * self.charge - self.rod_bend) * lag(DT, 0.08);
                // Release button (or quick tap) casts smoothly out over the water!
                if button_released || !button_down {
                    let reach = (6.5 + (rod.reach_m - 6.5) * self.charge.max(0.35)).max(7.0);
                    let (s, c) = sin_cos(self.aim_yaw);
                    let start = Self::angler_local() + v3(0.15, 1.55, 1.65);
                    let end = v3(reach * s, 0.0, f64::from(DOCK_END_Z) + reach * c);
                    self.cast_start = start;
                    self.cast_end = end;
                    self.bobber = start;
                    self.phase = Phase::Casting;
                    self.phase_time = 0.0;
                }
            }
            Phase::Casting => {
                let dur = 0.85;
                let t = (self.phase_time / dur).clamp(0.0, 1.0);
                let arc = 3.2 * t * (1.0 - t);
                self.bobber = self.cast_start.lerp(self.cast_end, t) + V3::UP * arc;
                self.rod_bend += (0.28 * (1.0 - t) - self.rod_bend) * lag(DT, 0.08);
                if t >= 1.0 {
                    self.bobber = self.cast_end;
                    self.phase = Phase::Waiting;
                    self.phase_time = 0.0;
                    // Friendly wait time: 2.2 .. 4.6 seconds, shortened by better lures!
                    self.wait_target = (2.2 + 2.4 * self.rng.unit()) * lure.attract;
                }
            }
            Phase::Waiting => {
                // Gentle bobbing on lake waves; nudging the stick twitches the lure and calls fish faster!
                let twitch = (stick[0].abs() + stick[1].abs()).min(1.0);
                if twitch > 0.25 {
                    self.wait_target -= 0.45 * twitch * DT;
                }
                let nibble = if self.phase_time > self.wait_target - 0.65 {
                    -0.06 * sin(self.time * 16.0).abs()
                } else {
                    0.0
                };
                self.bobber = v3(
                    self.cast_end.x + 0.14 * sin(self.time * 1.1) + 0.22 * stick[0],
                    0.04 * sin(self.time * 3.4) + nibble,
                    self.cast_end.z + 0.10 * cos(self.time * 0.9),
                );
                self.rod_bend += ((0.06 + 0.10 * twitch) - self.rod_bend) * lag(DT, 0.10);
                // Early press reels back in gently to re-aim.
                if button_pressed && self.phase_time > 0.45 {
                    self.phase = Phase::Aiming;
                    self.phase_time = 0.0;
                    return false;
                }
                if self.phase_time >= self.wait_target {
                    let fish = roll_catch(self.season, tackle.equipped_lure, tackle.equipped_rod as usize, &mut self.rng);
                    self.active_fish = Some(fish);
                    self.phase = Phase::Biting;
                    self.phase_time = 0.0;
                }
            }
            Phase::Biting => {
                // Plunging bobber + energetic ripples; generous 2.8 s window for a child to press the button!
                self.bobber = v3(
                    self.cast_end.x + 0.22 * sin(self.time * 14.0),
                    -0.16 - 0.06 * sin(self.time * 18.0).abs(),
                    self.cast_end.z + 0.16 * cos(self.time * 11.0),
                );
                self.rod_bend += (0.28 - self.rod_bend) * lag(DT, 0.06);
                if button_pressed || button_down {
                    let rel = self.cast_end - v3(0.0, 0.0, f64::from(DOCK_END_Z));
                    self.fish_dist = rel.flat().length().max(5.5);
                    self.fish_lateral = rel.x;
                    self.fish_pull = 0.0;
                    self.tension = 0.22;
                    self.phase = Phase::Reeling;
                    self.phase_time = 0.0;
                } else if self.phase_time > 2.8 {
                    // Fish swam away gently — stay waiting for the next bite without penalty!
                    self.active_fish = None;
                    self.phase = Phase::Waiting;
                    self.phase_time = 0.0;
                    self.wait_target = (2.0 + 1.8 * self.rng.unit()) * lure.attract;
                }
            }
            Phase::Reeling => {
                let fight = self.active_fish.map_or(0.6, |f| f.species.info().fight);
                // Smooth side-to-side darting runs
                self.fish_pull = sin(self.phase_time * (1.8 + 0.9 * fight)) * fight;
                // Steering stick gently opposite/with the run calms tension (rewarding either smooth guiding!)
                let guide_bonus = 1.0 - 0.35 * (stick[0] * self.fish_pull).abs().min(1.0);
                let pulling_hard = button_down;
                if pulling_hard {
                    // Smooth reel-in! Faster when tension is in the happy green zone.
                    let efficiency = if self.tension > 0.85 { 0.45 } else { 1.0 };
                    let gain = (rod.reel_speed * efficiency - 0.55 * fight * self.fish_pull.abs()).max(0.75);
                    self.fish_dist = (self.fish_dist - gain * DT).max(0.0);
                    let rise = (0.34 + 0.32 * fight * self.fish_pull.abs()) * rod.tension_ease * guide_bonus;
                    self.tension = (self.tension + rise * DT).min(0.96);
                    // Gentle automatic drag slip near max tension so gear NEVER breaks!
                    if self.tension > 0.90 {
                        self.fish_dist += 0.45 * DT;
                    }
                } else {
                    // Letting go eases tension quickly while fish drifts out slightly.
                    self.tension = (self.tension - 0.65 * DT).max(0.10);
                    self.fish_dist = (self.fish_dist + 0.35 * fight * DT).min(rod.reach_m);
                }
                self.fish_lateral = (self.fish_lateral + (self.fish_pull * 2.2 - stick[0] * 1.8) * DT)
                    .clamp(-0.65 * self.fish_dist, 0.65 * self.fish_dist);
                // Smoothly pull lateral back toward dock centre as the fish comes close
                self.fish_lateral *= 1.0 - lag(DT, 1.4);
                let jump = if self.fish_dist < 4.5 && sin(self.phase_time * 5.0) > 0.72 { 0.32 } else { -0.05 };
                self.bobber = v3(
                    self.fish_lateral,
                    jump,
                    f64::from(DOCK_END_Z) + self.fish_dist.max(0.8),
                );
                let target_bend = 0.25 + 0.52 * self.tension;
                self.rod_bend += (target_bend - self.rod_bend) * lag(DT, 0.08);
                if self.fish_dist <= 0.65 {
                    if let Some(fish) = self.active_fish {
                        let (new_sp, new_rec) = book.record(&fish);
                        self.last_new_species = new_sp;
                        self.last_new_record = new_rec;
                        tackle.keep_fish(fish);
                        landed_now = true;
                    }
                    self.phase = Phase::Landed;
                    self.phase_time = 0.0;
                    self.tension = 0.0;
                }
            }
            Phase::Landed => {
                // Celebratory fish floating gently right in front of the angler at the dock!
                let t = smoothstep(self.phase_time, 0.0, 0.55);
                self.bobber = v3(0.0, 0.95 + 0.14 * sin(self.time * 4.5), f64::from(DOCK_END_Z) + 0.35 - 0.55 * t);
                self.rod_bend += (0.12 - self.rod_bend) * lag(DT, 0.12);
                if (button_pressed && self.phase_time > 0.35) || self.phase_time > 5.5 {
                    self.phase = Phase::Aiming;
                    self.phase_time = 0.0;
                }
            }
        }
        landed_now
    }

    /// 3D bodies for the dock, rod, fishing line, bobber, and active/landed fish!
    pub fn bodies(&self, dock: &Placement, rod: Rod, lure: Lure) -> Vec<Body> {
        let mut out = Vec::with_capacity(6);
        let body = |shape, at: V3, turn: Quat, scale: f32, tint: [f32; 3]| Body {
            shape,
            at,
            turn,
            scale,
            tint,
            pose: [0.0; 4],
            vel: V3::ZERO,
        };
        out.push(body(Shape::FishingDock, dock.origin, dock.att, 1.0, [1.0, 1.0, 1.0]));

        if !self.is_active() {
            return out;
        }

        // Angler's held fishing rod pointing toward aim / fish, bending smoothly under load!
        let look_yaw = match self.phase {
            Phase::Reeling | Phase::Casting | Phase::Waiting | Phase::Biting => {
                let rel = self.bobber - Self::angler_local();
                atan2(rel.x, rel.z.max(0.5))
            }
            _ => self.aim_yaw,
        };
        let hand = Self::angler_local() + v3(0.24, 1.05, 0.20);
        let rod_pitch = -0.32 + self.rod_bend;
        let rod_turn = dock.att * Quat::from_heading_pitch_bank(look_yaw, rod_pitch, 0.0);
        out.push(body(Shape::FishingRod, dock.world(hand), rod_turn, 1.0, rod.spec().tint));

        // Slender catenary fishing line from rod tip to bobber (segmented so uniform scale stays thin!)
        if matches!(self.phase, Phase::Casting | Phase::Waiting | Phase::Biting | Phase::Reeling) {
            let tip_world = dock.world(hand) + rod_turn.rotate(v3(0.0, 0.48, 2.02));
            let bob_world = dock.world(self.bobber + v3(0.0, 0.12, 0.0));
            let total_len = (bob_world - tip_world).length();
            if total_len > 0.25 {
                let segs = ((total_len / 1.35).ceil() as usize).clamp(4, 14);
                let sag = if self.phase == Phase::Reeling { 0.12 * (1.0 - self.tension) } else { 0.35 };
                for k in 0..segs {
                    let t0 = k as f64 / segs as f64;
                    let t1 = (k + 1) as f64 / segs as f64;
                    let p0 = tip_world.lerp(bob_world, t0) - V3::UP * (4.0 * sag * t0 * (1.0 - t0));
                    let p1 = tip_world.lerp(bob_world, t1) - V3::UP * (4.0 * sag * t1 * (1.0 - t1));
                    let span = p1 - p0;
                    let seg_len = span.length();
                    if seg_len > 0.05 {
                        let dir = span * (1.0 / seg_len);
                        let flat_len = (dir.x * dir.x + dir.z * dir.z).sqrt();
                        let yaw = atan2(dir.x, dir.z);
                        let tilt = atan2(flat_len, dir.y);
                        // Positive pitch rotates +Z toward +Y (and +Y toward -Z), so -tilt leans +Y forward along +Z!
                        let line_turn = Quat::from_heading_pitch_bank(yaw, -tilt, 0.0);
                        out.push(body(Shape::WaterJet, p0, line_turn, seg_len as f32, [0.85, 0.90, 0.96]));
                    }
                }
            }
            out.push(body(Shape::FishingBobber, dock.world(self.bobber), dock.att, 1.15, lure.spec().tint));
        }

        // Show the 3D fish while reeling near the surface OR celebrating a catch!
        if let Some(fish) = self.active_fish
            && matches!(self.phase, Phase::Reeling | Phase::Landed)
        {
            let wiggle = sin(self.time * 12.0) * 0.25;
            let yaw = if self.phase == Phase::Landed {
                0.5 * PI + wiggle * 0.6
            } else {
                atan2(self.fish_pull, -0.4) + wiggle
            };
            let pos = if self.phase == Phase::Landed {
                dock.world(self.bobber)
            } else {
                dock.world(self.bobber + v3(0.0, -0.05, 0.35))
            };
            let fish_turn = dock.att * Quat::from_heading_pitch_bank(yaw, 0.0, 0.18 * wiggle);
            let scale = fish.model_scale() * if self.phase == Phase::Landed { 1.45 } else { 1.2 };
            out.push(body(Shape::Fish, pos, fish_turn, scale, fish.species.info().tint));
        }
        out
    }

    /// Water splashes when casting, biting, or fighting a fish!
    pub fn puffs(&self, dock: &Placement) -> Vec<Puff> {
        let mut out = Vec::new();
        let splash = matches!(self.phase, Phase::Biting | Phase::Reeling)
            || (self.phase == Phase::Waiting && self.phase_time < 0.7);
        if splash {
            let strength = if self.phase == Phase::Biting { 0.85 } else { 0.55 };
            out.push(Puff {
                at: dock.world(v3(self.bobber.x, 0.14, self.bobber.z)),
                radius: 0.38 * strength,
                thick: 0.55 * strength,
                color: [0.86, 0.92, 0.98],
                above: 0.05,
                seed: 0.42,
                age: (self.time % 1.2) as f32,
                lies: 0.0,
            });
        }
        out
    }

    /// Expanding water wake rings around the floating bobber or fighting fish!
    pub fn wakes(&self, dock: &Placement) -> Vec<Wake> {
        if !matches!(self.phase, Phase::Waiting | Phase::Biting | Phase::Reeling) {
            return Vec::new();
        }
        let ring = (self.time * 0.9) % 1.0;
        let wide = if self.phase == Phase::Waiting { 0.5 + 1.4 * ring } else { 0.8 + 2.2 * ring };
        vec![Wake {
            at: dock.world(v3(self.bobber.x, 0.04, self.bobber.z)),
            heading: 0.0,
            long: wide as f32,
            strength: (0.45 * (1.0 - ring)) as f32,
        }]
    }
}
