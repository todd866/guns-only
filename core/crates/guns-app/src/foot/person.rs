//! Somebody on foot: where he goes when a stick is pushed, and what stops him.

use crate::land::Land;
use crate::wheels::skibase;
use crate::wheels::under::{Near, Solid};
use guns_core::math::{PI, cos, lag, sin, sin_cos, smoothstep, sq, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Country, Shape};

pub const WALK: f64 = 1.7;
pub const RUN: f64 = 5.2;
/// Whoever pushes all the way for this long is in a hurry, seconds.
const HURRY: f64 = 0.45;
/// How much room he takes, and how high his eyes are, metres.
pub const ROUND: f64 = 0.32;
pub const EYES: f64 = 1.68;
/// Hip height of the walking figure, metres (matches `person()` in guns-models).
const LEG: f64 = 0.88;
/// Steeper than this he does not go up, metres a metre.
const STEEP: f64 = 0.85;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Person {
    pub pos: V3,
    pub vel: V3,
    /// Which way he faces.
    pub heading: f64,
    pub stride: f64,
    /// Smoothed leg swing amplitude, radians, so starts and stops never snap.
    gait: f64,
    /// Smoothed 0..1 blend from walk to run.
    run_blend: f64,
    /// Smoothed turn rate, rad/s, for gentle lean into turns.
    yaw_rate: f64,
    /// Seconds that he has been asked for all of it.
    pushed: f64,
    pub gone: f64,
    /// Ground ice slip under his boots from frozen fire runoff, 0..1.
    pub slip: f64,
}

impl Person {
    pub fn at(at: [f64; 2], heading: f64, land: &dyn Land) -> Person {
        Person { pos: v3(at[0], land.height(at[0], at[1]), at[1]), heading, ..Default::default() }
    }

    /// One tick. `wants` is the way he is asked to go, east and north, as long as 1.
    pub fn tick(&mut self, wants: [f64; 2], near: &Near, solids: &[Solid], land: &dyn Land, country: Option<&dyn Country>) {
        let push = (sq(wants[0]) + sq(wants[1])).sqrt().min(1.0);
        self.pushed = if push > 0.92 { self.pushed + DT } else { 0.0 };
        // Smooth transition between walking and running rather than an abrupt jump at HURRY.
        let wants_run = smoothstep(self.pushed, HURRY, HURRY + 0.35);
        self.run_blend += (wants_run - self.run_blend) * lag(DT, if wants_run > self.run_blend { 0.18 } else { 0.14 });
        let fast = (WALK + (RUN - WALK) * self.run_blend) * push;
        let to = v3(wants[0], 0.0, wants[1]).unit_or(V3::ZERO) * fast;
        let slip = self.slip.clamp(0.0, 1.0);
        let tau = if push > 0.0 {
            0.16 + 1.20 * slip
        } else {
            0.10 + 1.75 * slip
        };
        self.vel = self.vel + (to - self.vel) * lag(DT, tau);
        // A push so slight that a step of it is less than this moves nobody, and a worn stick gives one all the time. On ice
        // every start is as slow as that.
        if (push == 0.0 || slip == 0.0) && self.vel.length() < 0.02 {
            self.vel = V3::ZERO;
        }
        let from = self.pos;
        let dry = |p: V3| country.is_none_or(|c| c.cover(p.x, p.z).water <= 0.5) || near.road([p.x, p.z]).is_some();
        // Into water or up a bank he does not go, but along the edge of it he does.
        let mut next = from;
        for step in [v3(self.vel.x, 0.0, self.vel.z), v3(self.vel.x, 0.0, 0.0), v3(0.0, 0.0, self.vel.z)] {
            let p = from + step * DT;
            let ahead = from + step.unit_or(V3::ZERO) * 0.6;
            let up = near.footing([ahead.x, ahead.z], from.y + 0.6, land, country).height - from.y;
            if (dry(p) || !dry(from)) && up < 0.6 * STEEP {
                next = p;
                break;
            }
        }
        for _ in 0..2 {
            for solid in near.rails_at(from.y).chain(&near.solids).chain(solids).filter(|s| s.top > from.y + 0.4
                && !matches!(s.who,skibase::DECK|skibase::STAIRS)) {
                let wide = Solid { half: solid.half.map(|h| h + ROUND), ..*solid };
                if let Some((deep, out)) = wide.holds(next) {
                    next += out * deep;
                    let into = self.vel.dot(out).min(0.0);
                    self.vel -= out * into;
                }
            }
        }
        let floor = near.footing([next.x, next.z], from.y + 0.6, land, country).height;
        let floor = skibase::floor(solids,next,floor);
        // Finish settling on a slope. A stationary walker must keep the same
        // world position across invitations, pauses and returns from a game.
        next.y = if (floor - from.y).abs() < 0.00001 { floor } else { from.y + (floor - from.y) * lag(DT, 0.05) };
        self.pos = next;
        let went = (self.pos - from).flat().length();
        self.gone += went;

        // Smooth gait amplitude from standing (0) through walking (~0.44 rad) to running (~0.72 rad).
        let speed = self.vel.flat().length();
        let move_blend = smoothstep(speed, 0.04, 0.65);
        let target_gait = move_blend * (0.28 + 0.095 * speed).min(0.74);
        self.gait += (target_gait - self.gait) * lag(DT, if target_gait > self.gait { 0.11 } else { 0.09 });
        if self.gait < 0.002 && speed < 0.04 {
            self.gait = 0.0;
        }

        // Match stride phase to actual ground distance covered so planted feet do not slide.
        // One half-cycle (PI) sweeps the foot 2 * LEG * sin(wide) across the ground, plus flight when running.
        if went > 1e-6 {
            let eff_wide = self.gait.max(0.28);
            let step_len = (2.0 * LEG * sin(eff_wide) * (1.0 + 0.30 * self.run_blend)).max(0.45);
            self.stride += went * PI / step_len;
        }

        // Smooth proportional turning instead of snapping at constant angular speed.
        let prev_heading = self.heading;
        if speed > 0.12 {
            let off = wrap_pi(self.vel.heading() - self.heading);
            let step_turn = (off * lag(DT, 0.12)).clamp(-6.5 * DT, 6.5 * DT);
            self.heading = wrap_pi(self.heading + step_turn);
        }
        let raw_rate = wrap_pi(self.heading - prev_heading) / DT;
        self.yaw_rate += (raw_rate - self.yaw_rate) * lag(DT, 0.12);
    }

    pub fn between(&self, to: &Person, t: f64) -> Person {
        Person {
            pos: self.pos.lerp(to.pos, t),
            vel: self.vel.lerp(to.vel, t),
            heading: wrap_pi(self.heading + wrap_pi(to.heading - self.heading) * t),
            stride: self.stride + (to.stride - self.stride) * t,
            gait: self.gait + (to.gait - self.gait) * t,
            run_blend: self.run_blend + (to.run_blend - self.run_blend) * t,
            yaw_rate: self.yaw_rate + (to.yaw_rate - self.yaw_rate) * t,
            ..*to
        }
    }

    /// Trail crew bend from the waist. Rotating the entire walker would move
    /// a planted boot sideways and lift the heel when leaning into a turn.
    pub(crate) fn explorer(&self, tint: [f32; 3]) -> Body {
        let bank = (self.yaw_rate * 0.032 * smoothstep(self.vel.flat().length(), 0.4, RUN)).clamp(-0.13, 0.13);
        Body {
            shape: Shape::Explorer, at: self.pos, vel: self.vel, scale: 1.0, tint,
            turn: Quat::from_heading_pitch_bank(self.heading, 0., 0.),
            pose: [wrap_pi(self.stride) as f32, self.gait as f32, self.run_blend as f32, bank as f32],
        }
    }

    pub fn body(&self) -> Body {
        let speed = self.vel.flat().length();
        let wide = self.gait;
        let phase = sin(self.stride);
        // Opposite-phase arm swing: right arm swings forward when left leg (phase < 0) swings forward.
        let arm_amp = wide * (0.64 + 0.14 * self.run_blend);
        let arm_bias = 0.06 * smoothstep(speed, 0.2, 2.0) + 0.10 * self.run_blend;
        let right_arm = (-arm_amp * phase + arm_bias).clamp(-0.65, 0.95);
        let left_arm = (arm_amp * phase + arm_bias).clamp(-0.65, 0.95);

        // Living upper body: vertical stride bob, forward lean into speed, subtle hip sway and turn bank.
        let bob = 0.042 * wide * (1.0 + cos(2.0 * self.stride)) * 0.5;
        let lean_fwd = -(0.045 * smoothstep(speed, 0.2, WALK) + 0.13 * self.run_blend);
        let turn_bank = (self.yaw_rate * 0.032 * smoothstep(speed, 0.4, RUN)).clamp(-0.13, 0.13);
        let sway = 0.028 * wide * phase;
        Body {
            shape: Shape::Person,
            at: self.pos + V3::UP * bob,
            turn: Quat::from_heading_pitch_bank(self.heading, lean_fwd, turn_bank + sway),
            scale: 1.0,
            tint: [0.115, 0.135, 0.075],
            pose: [self.stride as f32, wide as f32, right_arm as f32, left_arm as f32],
            vel: self.vel,
        }
    }
}

/// A stick, up and to the right, turned to the way that somebody looks.
pub fn turned(stick: [f64; 2], look: f64) -> [f64; 2] {
    let (s, c) = sin_cos(look);
    [stick[1] * s + stick[0] * c, stick[1] * c - stick[0] * s]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    #[test]
    fn gait_ramps_smoothly_arms_swing_in_counterphase_and_stride_matches_ground_speed() {
        let near = Near::default();
        let mut p = Person::at([0.0, 0.0], 0.0, &Plain);
        let mut max_gait_jump = 0.0f64;
        let mut prev_gait = 0.0f64;
        // Walk forward at half stick for 2 seconds.
        for _ in 0..240 {
            p.tick([0.0, 0.7], &near, &[], &Plain, None);
            max_gait_jump = max_gait_jump.max((p.gait - prev_gait).abs());
            prev_gait = p.gait;
        }
        // No abrupt jump in gait amplitude on start.
        assert!(max_gait_jump < 0.05, "gait snapped by {max_gait_jump}");
        // Arms swing in opposite phase while walking.
        let mut max_arm_diff = 0.0f32;
        let start_gone = p.gone;
        let start_stride = p.stride;
        for _ in 0..120 {
            p.tick([0.0, 0.7], &near, &[], &Plain, None);
            let b = p.body();
            max_arm_diff = max_arm_diff.max((b.pose[2] - b.pose[3]).abs());
        }
        assert!(max_arm_diff > 0.35, "arms barely swung: {max_arm_diff}");
        // Stride length matches 2 * LEG * sin(gait) within 15% at walking speed (no foot sliding).
        let dist = p.gone - start_gone;
        let half_cycles = (p.stride - start_stride) / PI;
        let actual_step = dist / half_cycles;
        let geom_step = 2.0 * LEG * sin(p.gait);
        assert!((actual_step - geom_step).abs() / geom_step < 0.15, "step {actual_step:.3} vs geom {geom_step:.3}");

        // Come to a stop: gait decays smoothly to zero with no discontinuity.
        for _ in 0..120 {
            p.tick([0.0, 0.0], &near, &[], &Plain, None);
            max_gait_jump = max_gait_jump.max((p.gait - prev_gait).abs());
            prev_gait = p.gait;
        }
        assert!(max_gait_jump < 0.05, "gait snapped on stop by {max_gait_jump}");
        assert!(p.gait < 0.01, "gait did not settle to standing: {}", p.gait);
    }
}
