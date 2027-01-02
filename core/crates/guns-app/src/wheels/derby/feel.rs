//! Arcade racing feel added strictly while the drone race is active:
//! timed start launch / wheelspin, 3-tier slide mini-boost with white-orange-blue snow sparks
//! (and Easy auto-drift), 1.5 s slipstream surge, and big-ramp jump tricks.
use super::course::Course;
use super::drones::{MAX_RACERS, RacerInfo};
use crate::wheels::strip::GREEN;
use guns_core::math::{TAU, sin, smoothstep};
use guns_core::{DT, Quat, V3};
use guns_flight::car::Car;
use guns_render::guns_life::Puff;

/// Second amber lamp lights at tick 126 (`AMBER + 60`). Pressing full throttle near it launches hard.
pub const SECOND_LAMP: u32 = 126;
pub const START_WINDOW_LO: u32 = 108;
pub const START_WINDOW_HI: u32 = 165;
/// Wheelspin penalty ticks for flooring the throttle before the second lamp (~0.85 s).
pub const WHEELSPIN_TICKS: u32 = 102;
/// Launch boost ticks for hitting the second-lamp window (~1.1 s).
pub const LAUNCH_BOOST_TICKS: u32 = 132;
/// Slipstream charge time required behind another racer (1.5 s = 180 ticks).
pub const SLIPSTREAM_CHARGE: u32 = 180;
/// Slipstream boost duration (1.2 s = 144 ticks).
pub const SLIPSTREAM_BOOST_TICKS: u32 = 144;
/// Jump trick landing boost duration (1.1 s = 132 ticks).
pub const TRICK_BOOST_TICKS: u32 = 132;

/// Three slide mini-boost tiers: White (0.6 s), Orange (1.1 s), Blue (1.7 s).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DriftTier {
    #[default]
    None,
    White,
    Orange,
    Blue,
}

impl DriftTier {
    pub fn from_secs(secs: f64) -> Self {
        if secs >= 2.15 {
            DriftTier::Blue
        } else if secs >= 1.25 {
            DriftTier::Orange
        } else if secs >= 0.55 {
            DriftTier::White
        } else {
            DriftTier::None
        }
    }

    pub fn boost_ticks(self) -> u32 {
        match self {
            DriftTier::None => 0,
            DriftTier::White => 72,   // 0.60 s
            DriftTier::Orange => 132, // 1.10 s
            DriftTier::Blue => 204,   // 1.70 s
        }
    }

    pub fn push_extra(self) -> f64 {
        match self {
            DriftTier::None => 0.0,
            DriftTier::White => 2.6,
            DriftTier::Orange => 3.8,
            DriftTier::Blue => 4.8,
        }
    }

    pub fn spark_color(self) -> [f32; 3] {
        match self {
            DriftTier::None => [0.85, 0.90, 0.95],
            DriftTier::White => [0.95, 0.97, 1.0],
            DriftTier::Orange => [1.0, 0.52, 0.06],
            DriftTier::Blue => [0.16, 0.66, 1.0],
        }
    }
}

/// Per-seat racing feel state (only active during a derby race; zero effect in Free Drive).
#[derive(Clone, Copy, Debug, Default)]
pub struct SeatFeel {
    /// First countdown tick where full throttle (or remote click) was seen before GREEN.
    pub throttle_since: Option<u32>,
    /// True once start evaluation has fired at GREEN.
    pub start_done: bool,
    /// Remaining ticks of early-throttle wheelspin bog.
    pub wheelspin_ticks: u32,
    /// Remaining ticks of active boost push (launch, drift, slipstream, or trick).
    pub boost_ticks: u32,
    /// Target speed bonus (m/s) for the current active boost.
    pub boost_strength: f64,
    /// True while charging a drift slide in a bend.
    pub drifting: bool,
    /// Sign of the current bend drift (`-1.0` left, `+1.0` right).
    pub drift_dir: f64,
    /// Accumulated slide seconds for the 3-tier spark meter.
    pub drift_secs: f64,
    /// Current visible spark tier.
    pub drift_tier: DriftTier,
    /// Accumulated slipstream ticks behind a leading car (180 = 1.5 s).
    pub draft_ticks: u32,
    /// True if the car was on the big ramp recently (window to trigger a jump trick).
    pub ramp_lip_ticks: u16,
    /// Active airborne jump trick progress (`0.0..=1.0`, `None` when not doing a trick).
    pub trick_phase: Option<f64>,
    /// Heading captured at trick start so the 360° roll finishes dead straight.
    pub trick_heading: f64,
    /// True once a trick was triggered in the air, awarding a push on touchdown.
    pub trick_boost_armed: bool,
    /// Counter of boosts triggered (useful for telemetry/tests).
    pub boost_count: u32,
    /// Counter of drift boosts triggered.
    pub drift_boosts: u32,
    /// Counter of slipstream boosts triggered.
    pub slipstream_boosts: u32,
    /// Counter of jump tricks landed.
    pub tricks_landed: u32,
    /// True if the player hit the timed start launch window.
    pub launched_good: bool,
    /// Ticks spent nearly stationary while racing (used for Easy unstick).
    pub stuck_ticks: u16,
}

impl SeatFeel {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn boosting(&self) -> bool {
        self.boost_ticks > 0
    }

    pub fn grant_boost(&mut self, ticks: u32, strength: f64) {
        if ticks > self.boost_ticks || strength > self.boost_strength {
            self.boost_ticks = self.boost_ticks.max(ticks);
            self.boost_strength = self.boost_strength.max(strength);
        }
        self.boost_count = self.boost_count.saturating_add(1);
    }

    /// Observe countdown throttle / remote click before GREEN to award launch push or wheelspin.
    pub fn step_countdown(&mut self, race_ticks: u32, throttle: f64, remote_click: bool, remote: bool) {
        if race_ticks < GREEN {
            if self.throttle_since.is_none() && (throttle > 0.72 || (remote && remote_click)) {
                self.throttle_since = Some(race_ticks);
            }
            if !remote && throttle < 0.25 && race_ticks < START_WINDOW_LO {
                // Player let off in time before the second lamp — forgive the early blip!
                self.throttle_since = None;
            }
        } else if !self.start_done {
            self.start_done = true;
            if let Some(since) = self.throttle_since {
                if (START_WINDOW_LO..=START_WINDOW_HI).contains(&since) && (throttle > 0.55 || remote) {
                    self.launched_good = true;
                    self.grant_boost(LAUNCH_BOOST_TICKS, 5.5);
                } else if since < START_WINDOW_LO && throttle > 0.55 && !remote {
                    self.wheelspin_ticks = WHEELSPIN_TICKS;
                }
            }
        }
    }

    /// Step drift charge/release, slipstream, jump trick, and apply active derby push forces.
    #[allow(clippy::too_many_arguments)]
    pub fn step_racing(
        &mut self,
        seat: usize,
        car: &mut Car,
        course: &Course,
        racers: &[RacerInfo; MAX_RACERS],
        throttle: f64,
        steer: f64,
        handbrake: bool,
        trick_press: bool,
        easy: bool,
        remote: bool,
        knocked: bool,
        final_lap: bool,
    ) {
        // 1. Wheelspin penalty from jumping the start too early.
        if self.wheelspin_ticks > 0 {
            self.wheelspin_ticks -= 1;
            let fwd = car.att.forward().flat().unit_or(V3::FORWARD);
            let fwd_v = car.vel.dot(fwd);
            if fwd_v > 6.0 {
                car.vel -= fwd * ((fwd_v - 6.0) * DT * 4.5);
            }
        }

        let grounded = car.wheels.iter().filter(|w| w.load > 0.0).count() >= 2;
        let speed = car.vel.flat().length();
        let fwd = car.att.forward().flat().unit_or(V3::FORWARD);
        let right = car.att.right().flat().unit_or(V3::RIGHT);
        let lat = car.vel.dot(right);
        let slip_ratio = if speed > 2.0 { lat.abs() / speed } else { 0.0 };

        // 2. Sliding / Drift 3-tier mini-boost (White 0.6s -> Orange 1.1s -> Blue 1.7s).
        if knocked || !grounded || speed < 5.5 {
            if self.drifting && self.drift_tier != DriftTier::None && !knocked {
                let tier = self.drift_tier;
                self.grant_boost(tier.boost_ticks(), tier.push_extra());
                self.drift_boosts = self.drift_boosts.saturating_add(1);
            }
            self.drifting = false;
            self.drift_secs = 0.0;
            self.drift_tier = DriftTier::None;
        } else {
            let (s_cur, _) = course.circuit.nearest([car.pos.x, car.pos.z], None);
            let bend = course.circuit.curvature(s_cur).abs() > 0.007;
            let wants_manual = (handbrake && steer.abs() > 0.25)
                || (throttle < 0.20 && steer.abs() > 0.38 && speed > 9.0)
                || (slip_ratio > 0.14 && steer.abs() > 0.30);
            let wants_easy = easy && steer.abs() > 0.56 && speed > 7.5 && (bend || steer.abs() > 0.78);

            if !self.drifting {
                if wants_manual || wants_easy {
                    self.drifting = true;
                    self.drift_dir = steer.signum();
                    self.drift_secs = 0.0;
                    self.drift_tier = DriftTier::None;
                }
            } else {
                // Keep drifting while steering into the bend, holding handbrake, or still sliding sideways.
                let still_turning = steer * self.drift_dir > 0.18 || (handbrake && steer.abs() > 0.12);
                let still_sliding = slip_ratio > 0.11 && steer * self.drift_dir > -0.25;
                if still_turning || still_sliding {
                    let rate = 1.0 + 0.45 * (steer.abs().max(slip_ratio * 2.0)).min(1.0);
                    self.drift_secs += DT * rate;
                    self.drift_tier = DriftTier::from_secs(self.drift_secs);
                    // Gentle controllable slide yaw assist so holding a bend feels playful and never spins out.
                    let want_yaw = self.drift_dir * (0.45 + 0.45 * steer.abs());
                    car.spin.y += (want_yaw - car.spin.y) * (DT * 3.2);
                    // Keep forward momentum alive through a slide so drifting is genuinely faster!
                    if throttle > 0.3 {
                        car.vel += fwd * (2.6 * DT);
                    }
                } else {
                    // Released out of the bend -> fire mini-boost if at least White tier!
                    let tier = self.drift_tier;
                    if tier != DriftTier::None {
                        self.grant_boost(tier.boost_ticks(), tier.push_extra());
                        self.drift_boosts = self.drift_boosts.saturating_add(1);
                    }
                    self.drifting = false;
                    self.drift_secs = 0.0;
                    self.drift_tier = DriftTier::None;
                }
            }
        }

        // 3. Slipstream: 1.5 s close behind another active racer gives a push past them.
        if !knocked && grounded && speed > 8.5 {
            let mut drafting = false;
            for (id, r) in racers.iter().enumerate() {
                if id == seat || !r.active {
                    continue;
                }
                let rel = (r.pos - car.pos).flat();
                let ahead = rel.dot(fwd);
                let across = rel.dot(right).abs();
                if (3.8..=26.0).contains(&ahead) && across < 3.0 && r.vel.dot(fwd) > 6.0 {
                    drafting = true;
                    break;
                }
            }
            if drafting {
                self.draft_ticks = self.draft_ticks.saturating_add(1);
                if self.draft_ticks >= SLIPSTREAM_CHARGE {
                    self.draft_ticks = 0;
                    self.grant_boost(SLIPSTREAM_BOOST_TICKS, 5.2);
                    self.slipstream_boosts = self.slipstream_boosts.saturating_add(1);
                }
            } else {
                self.draft_ticks = self.draft_ticks.saturating_sub(2);
            }
        } else {
            self.draft_ticks = self.draft_ticks.saturating_sub(3);
        }

        // 4. Jump trick on the big ramp: press at the lip -> 360° turn -> push on landing!
        let (along, across) = course.ramp_local(car.pos.x, car.pos.z);
        let near_lip = (-4.5..=7.5).contains(&along) && across.abs() < 7.5;
        if near_lip && speed > 9.0 {
            self.ramp_lip_ticks = 42; // 0.35 s grace window across lip & early takeoff
        } else {
            self.ramp_lip_ticks = self.ramp_lip_ticks.saturating_sub(1);
        }
        if !knocked && self.trick_phase.is_none() && self.ramp_lip_ticks > 0 && trick_press {
            self.trick_phase = Some(0.0);
            self.trick_heading = car.att.forward().heading();
            self.trick_boost_armed = true;
            // Small cheerful hop if pressed right on the lip.
            if car.vel.y < 3.5 {
                car.vel.y = (car.vel.y + 2.2).min(6.5);
            }
        }
        if let Some(mut phase) = self.trick_phase {
            if knocked {
                self.trick_phase = None;
                self.trick_boost_armed = false;
            } else {
                phase = (phase + DT / 0.72).min(1.0);
                let angle = TAU * smoothstep(phase, 0.0, 1.0);
                let level = Quat::from_heading_pitch_bank(self.trick_heading, 0.0, 0.0);
                car.att = (level * Quat::from_axis_angle(V3::FORWARD, angle)).normalized();
                car.spin = V3::ZERO;
                if phase >= 1.0 || (phase > 0.45 && grounded) {
                    car.att = Quat::from_heading_pitch_bank(self.trick_heading, 0.0, 0.0);
                    self.trick_phase = None;
                } else {
                    self.trick_phase = Some(phase);
                }
            }
        }
        if self.trick_boost_armed && self.trick_phase.is_none() && grounded && !knocked {
            self.trick_boost_armed = false;
            self.grant_boost(TRICK_BOOST_TICKS, 5.8);
            self.tricks_landed = self.tricks_landed.saturating_add(1);
        }

        // 5. Apply active derby boost push, pack speed band, remote cruise assist, and final-lap urgency
        //    (strictly as forces while the derby race is active; Free Drive physics stay untouched).
        let (s, _) = course.circuit.nearest([car.pos.x, car.pos.z], None);
        let curv = course.circuit.curvature(s).abs().max(course.circuit.curvature(s + 14.0).abs());
        let lap_mult = if final_lap { 1.08 } else { 1.0 };
        let base_cap = (if curv > 0.014 { 10.8 } else { 11.8 }) * lap_mult;

        if remote && grounded && !knocked && self.wheelspin_ticks == 0 {
            // Keep one-thumb remote racers right in the pack (even when Easy/gentle is enabled).
            let want = base_cap * (1.0 - 0.10 * steer.abs());
            let cur = car.vel.dot(fwd);
            if cur < want {
                let push = ((want - cur) * 2.8).clamp(1.2, 10.0);
                car.vel += fwd * (push * DT);
            }
        }

        if self.boost_ticks > 0 {
            self.boost_ticks -= 1;
            let cap = base_cap + self.boost_strength;
            let cur = car.vel.dot(fwd);
            if cur < cap && !knocked {
                let accel = ((cap - cur) * 3.4).clamp(2.5, 13.0);
                car.vel += fwd * (accel * DT);
            }
            if self.boost_ticks == 0 {
                self.boost_strength = 0.0;
            }
        } else if grounded && !knocked {
            // Gentle snow-pack speed band so highway vehicles stay in close pack battles with shed machines.
            let cur = car.vel.dot(fwd);
            if cur > base_cap {
                let drag = ((cur - base_cap) * 3.4).min(14.0);
                car.vel -= fwd * (drag * DT);
            } else if final_lap && throttle > 0.4 {
                car.vel += fwd * (2.2 * DT);
            }
        }
    }

    /// Emit wheel spark puffs (white -> orange -> blue) during drift, wheelspin smoke on bad start,
    /// and boost flames/snow plumes during a push!
    pub fn puffs(&self, car: &Car, time: f64, out: &mut Vec<Puff>) {
        // Drift sparks under rear wheels!
        if self.drifting && self.drift_tier != DriftTier::None {
            let color = self.drift_tier.spark_color();
            let radius = match self.drift_tier {
                DriftTier::White => 0.14_f32,
                DriftTier::Orange => 0.19,
                DriftTier::Blue => 0.24,
                DriftTier::None => 0.10,
            };
            for i in 2..4 {
                let w = car.wheels[i].at;
                for k in 0..3 {
                    let age = (time * 8.0 + k as f64 * 0.33 + i as f64 * 0.17).rem_euclid(1.0);
                    let t = age as f32;
                    let spread = car.att.right() * (self.drift_dir * (-0.35 - 0.6 * age))
                        - car.att.forward() * (0.4 + 1.4 * age)
                        + V3::UP * (0.12 + 0.55 * age * (1.0 - 0.5 * age));
                    out.push(Puff {
                        at: w + spread,
                        radius: radius * (1.0 - 0.4 * t),
                        thick: (0.92 * (1.0 - t)).max(0.15),
                        color,
                        above: 0.2,
                        seed: (k * 7 + i) as f32 * 0.13,
                        age: t * 0.4,
                        lies: 0.0,
                    });
                }
            }
        }

        // Wheelspin snow/smoke plumes when flooring throttle too early before green.
        if self.wheelspin_ticks > 0 {
            for i in 2..4 {
                let w = car.wheels[i].at;
                let age = (time * 6.0 + i as f64 * 0.4).rem_euclid(1.0) as f32;
                out.push(Puff {
                    at: w - car.att.forward() * (0.4 + f64::from(age) * 1.2) + V3::UP * (0.2 + f64::from(age) * 0.6),
                    radius: 0.28 + 0.35 * age,
                    thick: 0.65 * (1.0 - age),
                    color: [0.85, 0.88, 0.92],
                    above: 0.3,
                    seed: i as f32 * 0.27,
                    age: age * 0.8,
                    lies: 0.0,
                });
            }
        }

        // Boost plumes behind tailpipe while boosting!
        if self.boost_ticks > 0 {
            let tail = car.floor() - car.att.forward() * (car.make.tail + 0.3) + V3::UP * 0.35;
            for k in 0..3 {
                let age = (time * 10.0 + k as f64 * 0.33).rem_euclid(1.0) as f32;
                let side = 0.25 * sin(time * 18.0 + k as f64 * 2.1);
                out.push(Puff {
                    at: tail - car.att.forward() * (f64::from(age) * 1.8) + car.att.right() * side,
                    radius: 0.18 + 0.20 * age,
                    thick: 0.85 * (1.0 - age),
                    color: if age < 0.45 { [0.25, 0.72, 1.0] } else { [1.0, 0.68, 0.16] },
                    above: 0.3,
                    seed: k as f32 * 0.31,
                    age: age * 0.3,
                    lies: 0.0,
                });
            }
        }
    }
}
