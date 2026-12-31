//! Between the pilot's hand and the airframe: what each stick position asks for.

use crate::air::{KT_PER_MPS, SEA_LEVEL_DENSITY, calibrated};
use crate::curves::Handling;
use crate::f22::*;
use crate::forces::{Command, Roll};
use crate::frame::Frame;
use crate::jet::Jet;
use guns_core::math::{G0, atan2, cos, lerp, sin, smoothstep, wrap_pi};
use guns_core::{DT, V3};

/// Sticks, -1..1: pitch back, roll right, yaw right. What the pilot wants this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    pub pitch: f64,
    /// Load factor asked for outright, in place of `pitch`. For anything but a hand that flies the jet.
    pub g: Option<f64>,
    pub roll: f64,
    pub yaw: f64,
    pub power: Power,
    /// Ask for more than the comfortable limit.
    pub override_limit: bool,
    /// Hold level flight in a turn when the stick is centred, instead of 1 G.
    pub hold_level: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    /// The lever itself, 0..`LEVER_MAX`.
    Lever(f64),
    /// Work the lever to hold this calibrated airspeed, m/s.
    Speed(f64),
}

impl Default for Power {
    fn default() -> Self {
        Power::Lever(0.0)
    }
}

/// The part of the flight controls that remembers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pilot {
    /// Load factor asked for, after a short lag.
    g: f64,
    overriding: bool,
    /// The override was let go with the jet stalled: fly it out before obeying a pull again.
    recovering: bool,
}

/// Stick travel that counts as a request.
const TOUCHED: f64 = 0.001;
const G_LAG: f64 = 0.07;
const PEDAL: f64 = 0.6;

impl Default for Pilot {
    fn default() -> Self {
        Pilot { g: 1.0, overriding: false, recovering: false }
    }
}

impl Pilot {
    pub fn command(&mut self, stick: &Stick, jet: &Jet) -> Command {
        let flap = jet.shape.flap;
        let per_cl = jet.dynamic_pressure() * jet.frame.wing_area / (jet.mass * G0);
        let peak = per_cl * jet.law.cl_max(flap);
        let comfort = per_cl * jet.law.cl_comfort(flap);
        let floor = (-0.75 * per_cl).max(if stick.override_limit { G_MIN } else { -1.0 });
        let limit = if stick.override_limit { peak.min(G_OVERRIDE) } else { easy_limit(peak, comfort) };

        self.watch_recovery(stick, jet, flap);
        let level = if stick.hold_level { level_turn_g(jet.bank) } else { 1.0 };
        // The nose is a little above the way it goes, so the engines hold up some of the jet. Left out, a jet nobody touches
        // drifts up and slows down until it stalls.
        let level = if jet.law == Handling::Corrected { level - jet.held_up_by_engines() } else { level };
        let target = if self.recovering {
            1.0 + (1.0 - floor) * stick.pitch.min(0.0)
        } else if let Some(g) = stick.g {
            g.min(limit).max(floor)
        } else if stick.pitch >= 0.0 {
            level + (limit - level) * stick.pitch
        } else {
            level + (level - floor) * stick.pitch
        };
        // Below stalling speed the wing cannot hold the jet up. Asking it to would hang it on its engines
        // at the stall; easing off lets the nose fall and the speed come back.
        let target = if jet.law == Handling::Corrected && !stick.override_limit { target.min(comfort) } else { target };
        self.g += (target - self.g) * (DT / G_LAG);

        let alpha = if !stick.override_limit || stick.pitch.abs() <= TOUCHED {
            None
        } else if stick.pitch > 0.0 {
            override_alpha(jet.law, jet.frame, peak, flap).map(|a| a * stick.pitch)
        } else if jet.law == Handling::Corrected && floor <= G_MIN {
            // The wing can give the whole push. The browser game asked for 44 degrees nose-down at any
            // speed, which at 500 knots is minus 35 G.
            None
        } else {
            Some(0.70 * jet.frame.alpha_override * stick.pitch)
        };
        let lever = jet.lever_for(stick.power, self.g);
        Command {
            g: self.g,
            bank: commanded_bank(jet),
            lever: lever.clamp(0.0, LEVER_MAX),
            rudder: stick.yaw * PEDAL,
            roll: Roll::Stick(stick.roll),
            alpha,
        }
    }

    fn watch_recovery(&mut self, stick: &Stick, jet: &Jet, flap: f64) {
        let alpha = jet.alpha();
        let stall = if alpha >= 0.0 { jet.law.alpha_max(flap) } else { -jet.law.alpha_min() };
        let touched = stick.pitch.abs() > TOUCHED;
        if stick.override_limit {
            self.recovering = false;
        } else if self.overriding && alpha.abs() > stall + 0.035 {
            self.recovering = true;
        } else if self.recovering && !touched && alpha.abs() <= 0.70 * stall {
            self.recovering = false;
        }
        self.overriding = stick.override_limit && touched;
    }
}

/// Load factor at full aft stick without the override.
fn easy_limit(peak: f64, comfort: f64) -> f64 {
    comfort.max(1.2).min(peak.min(G_LIMIT))
}

impl Jet {
    /// How much of its weight the engines hold up, because the nose is above the way it goes, in G.
    fn held_up_by_engines(&self) -> f64 {
        if self.worn.is_some() { 0.0 } else { (self.thrust * sin(self.alpha()) / (self.mass * G0)).clamp(0.0, 0.3) }
    }

    /// Lever that keeps this speed in level flight.
    pub fn cruise_lever(&self) -> f64 {
        level_lever(self, 1.0).clamp(0.0, 1.0)
    }

    /// Most G a pull can give now, without the override.
    pub fn pull_available(&self) -> f64 {
        if let Some(w) = &self.worn {
            return w.pull;
        }
        let per_cl = self.dynamic_pressure() * self.frame.wing_area / (self.mass * G0);
        let flap = self.shape.flap;
        easy_limit(per_cl * self.law.cl_max(flap), per_cl * self.law.cl_comfort(flap))
    }

    /// Where the lever has to be for this, at so many G.
    pub fn lever_for(&self, power: Power, g: f64) -> f64 {
        match power {
            Power::Lever(x) => x,
            Power::Speed(cas) => level_lever(self, g) + 0.026 * (cas - self.cas()),
        }
    }

    /// Bank of the wings about the flight path, right positive. It never jumps, even straight up.
    pub fn lift_bank(&self) -> f64 {
        let (up, along) = (self.att.up(), self.along());
        atan2(up.dot(self.lift_up.cross(along).unit()), up.dot(self.lift_up))
    }
}

/// The bank the wings already have, so that a pull goes where the canopy points.
fn commanded_bank(jet: &Jet) -> f64 {
    if jet.law == Handling::Corrected {
        return jet.lift_bank();
    }
    let up = jet.att.up();
    // The browser game measured it about the nose. In a pull through the vertical that turns over
    // before the flight path does, and the jet departs.
    let nose = jet.att.forward();
    let level = V3::UP.reject(nose);
    if jet.vel.unit().y.abs() >= 0.94 || level.length() < 1e-6 {
        return wrap_pi(jet.bank);
    }
    let level = level.unit();
    atan2(up.dot(level.cross(nose).unit()), up.dot(level))
}

fn level_turn_g(bank: f64) -> f64 {
    (1.0 / cos(bank).max(0.5)).clamp(1.0, 1.35)
}

/// Nose angle a full pull with the override asks for. `None` while the wing can still make the
/// comfortable limit; below that speed the nose may come up past the stall.
fn override_alpha(law: Handling, frame: &Frame, peak_g: f64, flap: f64) -> Option<f64> {
    let available = if flap > 0.0 { peak_g.min(G_OVERRIDE) } else { peak_g };
    let short = ((G_LIMIT - available) / (G_LIMIT - 1.0)).clamp(0.0, 1.0);
    let stall = law.alpha_max(flap);
    (short > 0.0).then(|| lerp(stall, frame.alpha_override, smoothstep(short, 0.0, 1.0)))
}

/// How fast a held power key moves the lever, per second: quick in a fight, fine when slow and low
/// on power.
pub fn lever_rate(cas: f64, lever: f64) -> f64 {
    let slow = 1.0 - smoothstep(cas * KT_PER_MPS, 180.0, 300.0);
    let low = 1.0 - smoothstep(lever, 0.20, 0.35);
    lerp(0.70, 0.16, slow.min(low))
}

/// Lever that balances drag in level flight at this load factor.
fn level_lever(jet: &Jet, g: f64) -> f64 {
    let air = jet.air();
    let v = jet.tas().max(20.0);
    let qs = 0.5 * air.density * v * v * jet.frame.wing_area;
    let cl = (g.max(0.0) * jet.mass * G0 / qs).min(jet.law.cl_max(0.0));
    let mach = v / air.sound;
    let cd = jet.law.cd(jet.law.alpha_for(cl, 0.0), mach, 0.0) + jet.shape.drag;
    jet.law.spool_for(jet.frame, qs * cd, mach, &air)
}

/// Lowest calibrated airspeed at which full aft stick gives the G limit: where the jet turns best.
pub fn corner_speed(jet: &Jet) -> f64 {
    if let Some(w) = &jet.worn {
        return w.corner;
    }
    let air = jet.air();
    let lift = jet.law.cl_comfort(jet.shape.flap);
    let equivalent = (2.0 * jet.mass * G0 * G_LIMIT / (SEA_LEVEL_DENSITY * jet.frame.wing_area * lift)).sqrt();
    calibrated(equivalent * (SEA_LEVEL_DENSITY / air.density).sqrt(), &air)
}
