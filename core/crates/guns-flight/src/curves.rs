//! Lift, drag and thrust, for each of the two sets of laws the player can choose from.

use crate::air::{Air, SEA_LEVEL_DENSITY};
use crate::f22;
use crate::frame::{self, Frame};
use guns_core::math::{FRAC_PI_2, cos, exp, lerp, pow, sin, smoothstep, sq, tan};
use guns_core::units::{deg, to_deg};

/// Which set of laws the jet flies by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Handling {
    /// The browser game, exactly.
    #[default]
    Original,
    /// The same jet with its faults put right. Hard turns cost speed, a straight pull stays straight,
    /// rolling while pulling keeps the G, and the pedals no longer throw the nose sideways at speed.
    /// Two smaller ones follow from those: a jet too slow to hold itself up lets its nose fall, and a
    /// push with the override respects the G limit. The drag is provisional: fitted to a formula, not
    /// to F-22 data.
    Corrected,
}

/// Straight lines between knots at 18, 36, 45, 60 and 90 degrees either way; flat outside.
fn schedule(alpha: f64, k: [f64; 5]) -> f64 {
    const AT: [f64; 5] = [18.0, 36.0, 45.0, 60.0, 90.0];
    let d = to_deg(alpha.abs()).clamp(AT[0], AT[4]);
    let i = (1..4).find(|i| d <= AT[*i]).unwrap_or(4);
    lerp(k[i - 1], k[i], (d - AT[i - 1]) / (AT[i] - AT[i - 1]))
}

/// How well each control still works as the nose goes up.
pub fn aileron_effect(alpha: f64) -> f64 {
    schedule(alpha, [1.0, 0.58, 0.44, 0.28, 0.08])
}
pub fn rudder_effect(alpha: f64) -> f64 {
    schedule(alpha, [1.0, 0.85, 0.75, 0.60, 0.20])
}
/// Rudder the flight controls add to a roll, so that a nose-high roll goes round the flight path.
pub fn rudder_with_roll(alpha: f64) -> f64 {
    schedule(alpha, [0.0, 0.45, 0.65, 0.80, 0.40])
}
/// Greatest pitching and yawing moment coefficients.
pub fn pitch_power(alpha: f64) -> f64 {
    schedule(alpha, [0.55, 0.24, 0.18, 0.10, 0.025])
}
pub fn yaw_power(alpha: f64) -> f64 {
    schedule(alpha, [0.15, 0.12, 0.10, 0.07, 0.025])
}

/// Force across and along the body beyond the stall, up and aft positive.
pub fn body_force(alpha: f64) -> (f64, f64) {
    let a = alpha.abs().min(FRAC_PI_2);
    let across = schedule(a, [1.4720, 2.4500, 2.3500, 2.0000, 1.2500]);
    (if alpha >= 0.0 { across } else { -across }, schedule(a, [-0.3240, 0.1000, 0.3000, 0.2500, 0.0000]))
}
/// The same turned to lie across and along the airflow: lift and drag.
fn body_lift_drag(alpha: f64) -> (f64, f64) {
    let (across, along) = body_force(alpha);
    let (s, c) = (sin(alpha), cos(alpha));
    (across * c - along * s, across * s + along * c)
}

/// Angle past the stall over which the flow finishes separating.
const SEPARATING: f64 = 0.14;

impl Handling {
    /// The angle where lift stops growing. `flap` is the extra lift limit from the leading edge.
    pub fn alpha_max(self, flap: f64) -> f64 {
        match self {
            Handling::Original => (original::CL_MAX + flap) / original::SLOPE,
            Handling::Corrected => deg(corrected::PEAK_AT),
        }
    }
    pub fn alpha_min(self) -> f64 {
        CL_MIN / self.slope()
    }
    pub fn cl_max(self, flap: f64) -> f64 {
        match self {
            Handling::Original => original::CL_MAX + flap,
            Handling::Corrected => corrected::CL_MAX,
        }
    }
    /// Angle of attack to land at. The F-22's own is not public; an F-16 lands at 11 to 13 degrees. The
    /// corrected wing gives less lift for its angle, and needs a little more of it.
    pub fn on_speed(self) -> f64 {
        deg(match self {
            Handling::Original => 12.0,
            Handling::Corrected => 14.0,
        })
    }
    /// Lift at full aft stick without the override. Short of the peak in the corrected set, where the
    /// last of the lift costs more speed than anyone wants to spend by accident.
    pub fn cl_comfort(self, flap: f64) -> f64 {
        match self {
            Handling::Original => self.cl_max(flap),
            Handling::Corrected => corrected::CL_SHOULDER,
        }
    }
    /// The aircraft these laws fly.
    pub fn frame(self) -> &'static Frame {
        match self {
            Handling::Original => &frame::F22,
            Handling::Corrected => &frame::F15,
        }
    }
    fn slope(self) -> f64 {
        match self {
            Handling::Original => original::SLOPE,
            Handling::Corrected => corrected::SLOPE,
        }
    }

    /// The angle that gives this much lift, short of the stall.
    pub fn alpha_for(self, cl: f64, flap: f64) -> f64 {
        let alpha = match self {
            Handling::Corrected if cl > corrected::CL_SHOULDER => corrected::shoulder_angle(cl),
            _ => cl / self.slope(),
        };
        alpha.clamp(self.alpha_min(), self.alpha_max(flap))
    }

    pub fn cl(self, alpha: f64, flap: f64) -> f64 {
        if alpha < self.alpha_min() {
            // Nose-down stall: the lift dies away.
            let (stall, down) = (-self.alpha_min(), (-alpha).min(FRAC_PI_2));
            return CL_MIN * exp(-(down - stall) / 0.45) * cos(down).max(0.0) / cos(stall);
        }
        let peak = self.alpha_max(flap);
        match self {
            Handling::Original if alpha <= peak => original::SLOPE * alpha,
            // Without the flap the body curve starts where the wing's ends.
            Handling::Original if flap == 0.0 => body_lift_drag(alpha).0,
            Handling::Original => {
                lerp(original::CL_MAX + flap, body_lift_drag(alpha).0, smoothstep(alpha, peak, peak + SEPARATING))
            }
            Handling::Corrected => {
                let near = corrected::cl(alpha.min(peak));
                if alpha <= peak { near } else { lerp(near, body_lift_drag(alpha).0, corrected::past_peak(alpha)) }
            }
        }
    }

    pub fn cd(self, alpha: f64, mach: f64, flap: f64) -> f64 {
        match self {
            Handling::Original => original::cd(alpha, mach, flap, self.cl(alpha, flap)),
            Handling::Corrected => {
                let peak = self.alpha_max(flap);
                let near = corrected::cd(alpha.min(peak), mach, self.cl(alpha.min(peak), flap));
                if alpha <= peak { near } else { lerp(near, body_lift_drag(alpha).1, corrected::past_peak(alpha)) }
            }
        }
    }

    /// 0 with the flow attached .. 1 separated.
    pub fn separation(self, alpha: f64, flap: f64) -> f64 {
        let stall = if alpha >= 0.0 { self.alpha_max(flap) } else { -self.alpha_min() };
        smoothstep(alpha.abs(), stall, stall + SEPARATING)
    }

    /// Newtons at an engine setting: 0 idle, 1 full dry power, `LEVER_MAX` full afterburner.
    pub fn thrust(self, frame: &Frame, spool: f64, mach: f64, air: &Air) -> f64 {
        match self {
            Handling::Original => spool * original::dry_thrust(mach, air),
            Handling::Corrected => {
                let [dry, wet] = corrected::thrust(frame, mach, air);
                let idle = f22::IDLE_THRUST * (1.0 - mach / f22::IDLE_GONE).max(0.0);
                if spool <= 1.0 { spool.max(idle) * dry } else { lerp(dry, wet, (spool - 1.0) / (f22::LEVER_MAX - 1.0)) }
            }
        }
    }

    /// The setting that gives this thrust, as near as the engine can.
    pub fn spool_for(self, frame: &Frame, thrust: f64, mach: f64, air: &Air) -> f64 {
        let spool = match self {
            Handling::Original => thrust / original::dry_thrust(mach, air),
            Handling::Corrected => {
                let [dry, wet] = corrected::thrust(frame, mach, air);
                if thrust <= dry { thrust / dry } else { 1.0 + (f22::LEVER_MAX - 1.0) * (thrust - dry) / (wet - dry) }
            }
        };
        if spool.is_nan() { f22::LEVER_MAX } else { spool.clamp(0.0, f22::LEVER_MAX) }
    }
}

const CL_MIN: f64 = -0.75;

mod original {
    use super::*;

    pub const CL_MAX: f64 = 1.50;
    pub const SLOPE: f64 = 4.8;
    const CD0: f64 = 0.0175;
    const INDUCED: f64 = 0.045;

    /// Growth of the basic drag through the speed of sound.
    fn wave(mach: f64) -> f64 {
        const FROM: f64 = 0.95;
        if mach < FROM { 1.0 } else { 1.0 + 70.0 * sq(mach.min(1.11) - FROM) }
    }
    fn attached(cl: f64, peak: f64, mach: f64) -> f64 {
        CD0 * wave(mach) + INDUCED * cl * cl + 2.8 * sq((cl.abs() / peak - 0.90).max(0.0))
    }

    pub fn cd(alpha: f64, mach: f64, flap: f64, cl: f64) -> f64 {
        let law = Handling::Original;
        if alpha < 0.0 {
            let (stall, peak) = (-law.alpha_min(), -CL_MIN);
            if alpha >= -stall {
                return attached(cl, peak, mach);
            }
            let at_stall = attached(CL_MIN, peak, mach);
            let past = ((-alpha).min(FRAC_PI_2) - stall) / (FRAC_PI_2 - stall);
            return at_stall + (0.90f64.max(at_stall) - at_stall) * sq(sin(past * FRAC_PI_2));
        }
        let (stall, peak) = (law.alpha_max(flap), CL_MAX + flap);
        if alpha <= stall {
            return attached(cl, peak, mach);
        }
        let body = body_lift_drag(alpha).1.max(0.0) * wave(mach);
        if flap > 0.0 { lerp(attached(peak, peak, mach), body, smoothstep(alpha, stall, stall + SEPARATING)) } else { body }
    }

    pub fn dry_thrust(mach: f64, air: &Air) -> f64 {
        let thin = (air.density / SEA_LEVEL_DENSITY).sqrt();
        233_600.0 * (thin * (1.0 + 0.10 * mach.clamp(0.0, 1.5))).clamp(0.0, 1.05)
    }
}

/// Section 14 of the flight model specification, flown with the numbers of the F-15EX. With an F-15C's weight and engines the
/// formula gave 12.8 deg/s sustained at 10,000 ft against 13.0 published. This one has a quarter more thrust, and turns at 14.6.
mod corrected {
    use super::*;

    pub const SLOPE: f64 = 3.30;
    /// Lift is a straight line up to 20 degrees, then rounds off to its peak at 32. The leading-edge
    /// flap is already in these numbers.
    const SHOULDER_AT: f64 = 20.0;
    pub const PEAK_AT: f64 = 32.0;
    pub const CL_SHOULDER: f64 = SLOPE * SHOULDER_AT * (core::f64::consts::PI / 180.0);
    pub const CL_MAX: f64 = 1.62;
    const ROUNDING: f64 = 1.6;

    pub fn cl(alpha: f64) -> f64 {
        let a = to_deg(alpha);
        if a <= SHOULDER_AT {
            return SLOPE * alpha;
        }
        let left = (1.0 - (a - SHOULDER_AT) / (PEAK_AT - SHOULDER_AT)).max(0.0);
        lerp(CL_SHOULDER, CL_MAX, 1.0 - pow(left, ROUNDING))
    }
    pub fn shoulder_angle(cl: f64) -> f64 {
        let left = ((CL_MAX - cl) / (CL_MAX - CL_SHOULDER)).max(0.0);
        deg(lerp(PEAK_AT, SHOULDER_AT, pow(left, 1.0 / ROUNDING)))
    }
    /// How far the flow past the peak has gone over to the body's own curve.
    pub fn past_peak(alpha: f64) -> f64 {
        smoothstep(to_deg(alpha), PEAK_AT, 44.0)
    }

    pub fn cd(alpha: f64, mach: f64, cl: f64) -> f64 {
        let onset = 0.97 - 0.22 * cl.abs();
        let wave = (300.0 * sq((mach - onset).max(0.0))).min(1.3);
        // Suction round the leading edge gives back part of the drag of lift until the flow lets go.
        let suction = 0.60 * (1.0 - smoothstep(to_deg(alpha.abs()), 0.0, 24.0));
        0.0200 * (1.0 + wave) + cl.abs() * tan(alpha.abs().min(1.5)) * (1.0 - suction)
    }

    /// Newtons at full dry power and in full afterburner.
    pub fn thrust(frame: &Frame, mach: f64, air: &Air) -> [f64; 2] {
        const INSTALLED: f64 = 0.95;
        const HOT: f64 = 1.05;
        // Pressure and temperature of the air as the engine meets it, over a standard sea level.
        let ram = 1.0 + 0.2 * mach * mach;
        let (pressure, heat) = (air.pressure / 101_325.0 * pow(ram, 3.5), air.temperature / 288.15 * ram);
        let excess = ((heat - HOT) / heat).max(0.0);
        [(frame.thrust[0], 3.8), (frame.thrust[1], 3.5)].map(|(full, loss)| full * INSTALLED * pressure * (1.0 - loss * excess).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Atmosphere;

    #[test]
    fn lift_and_drag_have_no_steps() {
        for law in [Handling::Original, Handling::Corrected] {
            for flap in [0.0, 0.2] {
                let mut before = (law.cl(-1.6, flap), law.cd(-1.6, 0.6, flap));
                for i in -1599..1600 {
                    let a = i as f64 * 1e-3;
                    let now = (law.cl(a, flap), law.cd(a, 0.6, flap));
                    // The original drag has a small step at the stall, which the reference flights need.
                    let step = if law == Handling::Original { 0.05 } else { 0.02 };
                    assert!((now.0 - before.0).abs() < 0.02 && (now.1 - before.1).abs() < step, "{law:?} {flap} {a}");
                    before = now;
                }
            }
        }
    }

    #[test]
    fn the_angle_for_a_lift_gives_that_lift() {
        for law in [Handling::Original, Handling::Corrected] {
            for i in -7..15 {
                let cl = i as f64 * 0.1;
                assert!((law.cl(law.alpha_for(cl, 0.0), 0.0) - cl).abs() < 1e-9, "{law:?} {cl}");
            }
        }
    }

    #[test]
    fn a_setting_and_its_thrust_agree() {
        let air = Atmosphere::Standard.at(6000.0);
        for law in [Handling::Original, Handling::Corrected] {
            for spool in [0.1, 0.8, 1.0, 1.2, 1.35] {
                assert!((law.spool_for(law.frame(), law.thrust(law.frame(), spool, 0.8, &air), 0.8, &air) - spool).abs() < 1e-12);
            }
        }
    }

    /// Level turns at 10,000 ft with full afterburner, against the specification's own figures.
    #[test]
    fn a_hard_turn_costs_speed_only_in_the_corrected_set() {
        let air = Atmosphere::Standard.at(3048.0);
        let sustained = |law: Handling| {
            let mut best: f64 = 0.0;
            for m in 40..150 {
                let mach = m as f64 * 0.01;
                let v = mach * air.sound;
                let qs = 0.5 * air.density * v * v * law.frame().wing_area;
                for i in 1..320 {
                    let alpha = deg(i as f64 * 0.1);
                    let thrust = law.thrust(law.frame(), f22::LEVER_MAX, mach, &air);
                    let lift = qs * law.cl(alpha, 0.0) + thrust * sin(alpha);
                    let g = lift / (law.frame().fighting_kg() * 9.80665);
                    if (1.0..=9.0).contains(&g) && thrust * cos(alpha) >= qs * law.cd(alpha, mach, 0.0) {
                        best = best.max(to_deg((g * g - 1.0).sqrt() * 9.80665 / v));
                    }
                }
            }
            best
        };
        assert!(sustained(Handling::Original) > 24.0);
        let corrected = sustained(Handling::Corrected);
        assert!((corrected - 14.6).abs() < 0.4, "{corrected}");
    }
}
