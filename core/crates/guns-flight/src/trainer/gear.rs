//! Wheels: a leg that springs, a tyre that holds sideways, brakes and a nose wheel that steers.

use super::data::Leg;
use super::{Hands, Touch};
use crate::helo::Below;
use guns_core::math::{sin_cos, smoothstep};
use guns_core::units::deg;
use guns_core::{Quat, V3};

/// Dry tarmac. Surrogates, all of them.
const GRIP: f64 = 0.75;
const BRAKED: f64 = 0.42;
const ROLLING: f64 = 0.02;
const TRAVEL: f64 = 0.34;
/// The nose wheel turns this far with the pedal at a walk, and hardly at all on the take-off.
const STEERS: (f64, f64) = (20.0, 1.2);

/// The force on one leg in world axes, and how it touched if it has only now.
pub fn leg(leg: &Leg, at: V3, moves: V3, att: &Quat, hands: &Hands, below: &dyn Below, squash: &mut f64) -> (V3, Option<Touch>) {
    let under = below.under(at);
    let depth = (under.height - at.y) * under.normal.y;
    if depth <= 0.0 || under.wet {
        *squash = 0.0;
        return (V3::ZERO, None);
    }
    let slip = moves - under.velocity;
    let closing = -slip.dot(under.normal);
    let drift = slip.reject(under.normal);
    let across_wing = att.right().reject(under.normal).unit_or(V3::RIGHT);
    let touch = (*squash == 0.0).then(|| Touch { sink: closing, drift: drift.dot(across_wing).abs() });
    *squash = depth.min(TRAVEL);
    let stop = (depth - TRAVEL).max(0.0) * 15.0 * leg.spring;
    let load = (leg.spring * depth + stop + leg.damping * closing).max(0.0);

    let speed = drift.length();
    let mut ahead = att.forward().reject(under.normal).unit_or(V3::FORWARD);
    if leg.steers {
        let most = deg(STEERS.0 + (STEERS.1 - STEERS.0) * smoothstep(speed, 5.0, 45.0));
        let (s, c) = sin_cos(most * hands.yaw.clamp(-1.0, 1.0));
        ahead = ahead * c + under.normal.cross(ahead) * s;
    }
    let across = under.normal.cross(ahead);
    let (v, u) = (slip.dot(across), slip.dot(ahead));
    // Grip comes up with the angle the tyre is dragged at, and is all there at about eight degrees.
    let sideways = -GRIP * load * (v / (0.14 * u.abs()).max(0.35)).clamp(-1.0, 1.0);
    let held = ROLLING + if leg.brakes { BRAKED * hands.brakes.clamp(0.0, 1.0) } else { 0.0 };
    let along = -held * load * (u / 0.3).clamp(-1.0, 1.0);
    (under.normal * load + across * sideways + ahead * along, touch)
}
