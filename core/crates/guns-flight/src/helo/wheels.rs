//! Three wheels on whatever is below: ground, or a deck that moves.

use super::data::LEGS;
use guns_core::math::sq;
use guns_core::{V3, v3};

/// What lies straight under a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    /// Height of the surface there, metres above sea level.
    pub height: f64,
    pub normal: V3,
    /// How the surface itself moves there.
    pub velocity: V3,
    /// Water: wheels find nothing to stand on.
    pub wet: bool,
}

impl Under {
    pub fn level(height: f64) -> Under {
        Under { height, normal: V3::UP, velocity: V3::ZERO, wet: false }
    }
}

/// Anything a helicopter can fly over and stand on. The place's height matters where there is something
/// to be under: a deck is only under what is above it.
pub trait Below {
    fn under(&self, at: V3) -> Under;
}

impl<F: Fn(V3) -> Under> Below for F {
    fn under(&self, at: V3) -> Under {
        self(at)
    }
}

/// A leg as it was left by the last tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// How far it is pushed up, metres.
    pub squash: f64,
    /// The tyre's stretch along the ground, world axes.
    grip: V3,
    /// Load on it, N.
    pub load: f64,
}

/// Dry rubber on tarmac, or on a deck's rough paint. Surrogate, and so are the tyre's stiffness and drag.
const GRIP: f64 = 0.60;
const TYRE: f64 = 260e3;
const TYRE_DAMPING: f64 = 9e3;
const ROLLING: f64 = 0.025;
/// Beyond this the leg is at its stop.
const TRAVEL: f64 = 0.32;

/// Where a foot is and how it moves, world axes.
pub struct Foot {
    pub at: V3,
    pub velocity: V3,
    /// The way the wheel rolls.
    pub ahead: V3,
}

impl Wheel {
    /// Force on the leg, world axes. `brakes` 0..1.
    pub fn step(&mut self, leg: usize, foot: &Foot, below: &Under, brakes: f64, dt: f64) -> V3 {
        let depth = (below.height - foot.at.y) * below.normal.y;
        if depth <= 0.0 || below.wet {
            *self = Wheel::default();
            return V3::ZERO;
        }
        let leg = &LEGS[leg];
        let slip = foot.velocity - below.velocity;
        let closing = -slip.dot(below.normal);
        let stop = (depth - TRAVEL).max(0.0) * 12.0 * leg.spring;
        let load = (leg.spring * depth + stop + leg.damping * closing).clamp(0.0, 60.0 * leg.spring * TRAVEL);
        let along = foot.ahead.reject(below.normal).unit_or(V3::FORWARD);
        let across = below.normal.cross(along);
        let v = v3(slip.dot(across), 0.0, slip.dot(along));
        let held = if leg.brakes { brakes } else { 0.0 };
        let old = v3(self.grip.dot(across), 0.0, self.grip.dot(along));
        let mut stretch = v3(old.x + v.x * dt, 0.0, if held > 0.0 { old.z + v.z * dt } else { 0.0 });
        let mut push = v3(-TYRE * stretch.x - TYRE_DAMPING * v.x, 0.0, -held * (TYRE * stretch.z + TYRE_DAMPING * v.z) - ROLLING * load * (v.z / 0.2).clamp(-1.0, 1.0));
        let most = GRIP * load;
        push.z = push.z.clamp(-(held + ROLLING) * most, (held + ROLLING) * most);
        let asked = (sq(push.x) + sq(push.z)).sqrt();
        if asked > most {
            // Sliding: the tyre is stretched only as far as its grip can hold.
            push *= most / asked;
            stretch = v3((-push.x / TYRE).clamp(-0.1, 0.1), 0.0, if held > 0.0 { (-push.z / TYRE).clamp(-0.1, 0.1) } else { 0.0 });
        }
        *self = Wheel { squash: depth.min(TRAVEL), grip: across * stretch.x + along * stretch.z, load };
        below.normal * load + across * push.x + along * push.z
    }
}
