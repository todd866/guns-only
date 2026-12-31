//! The aeroplane's numbers: a two-seat, high-wing taildragger of the kind that has worked in Alaska since 1950. SI units.
//!
//! [1] Piper, *Super Cub 150 Information Manual*, PA-18-150 standard at 1,750 lb, sea level: size, weights, engine and
//!     propeller, stall, runs and climb.
//! [2] FAA Alaskan Region, *Off Airport Ops Guide*, 2024: how one is landed on gravel.
//!
//! No lift, drag, thrust or control tables for it were found. Every one here is a surrogate with an ordinary shape, moved
//! until the aeroplane matched [1]: `tests/cub.rs` prints both. Inertias, tyres and gravel are surrogates too.

use guns_core::units::LB;
use guns_core::{V3, v3};

/// In a constant, where `units::deg` cannot be.
const fn deg(d: f64) -> f64 {
    d * core::f64::consts::PI / 180.0
}

/// 1,750 lb, with two people and fuel [1].
pub const GROSS_KG: f64 = 1_750.0 * LB;
pub const AREA: f64 = 16.6; // [1]
pub const SPAN: f64 = 10.8; // [1]
pub const CHORD: f64 = 1.6;
pub const IXX: f64 = 1_150.0;
pub const IYY: f64 = 1_300.0;
pub const IZZ: f64 = 2_150.0;

/// Half the wing is cut into strips: where each has its middle, and what it carries.
#[derive(Clone, Copy, Debug)]
pub struct Strip {
    pub out: f64,
    /// Share of it that the propeller blows on.
    pub blown: f64,
    pub flap: f64,
    pub aileron: f64,
}
pub const STRIPS: [Strip; 4] = [
    Strip { out: 0.70, blown: 0.50, flap: 1.0, aileron: 0.0 },
    Strip { out: 2.05, blown: 0.0, flap: 1.0, aileron: 0.0 },
    Strip { out: 3.35, blown: 0.0, flap: 0.0, aileron: 0.9 },
    Strip { out: 4.65, blown: 0.0, flap: 0.0, aileron: 1.0 },
];

pub mod wing {
    use super::*;
    /// Quarter chord: above the middle, and a little ahead of it.
    pub const UP: f64 = 0.62;
    pub const AHEAD: f64 = 0.03;
    /// The wing is set at this angle on the body, and lifts nothing at that one, radians.
    pub const SET: f64 = deg(1.5);
    pub const NO_LIFT: f64 = deg(-4.0);
    /// Lift for each radian, for this wing's length.
    pub const SLOPE: f64 = 4.65;
    /// Most lift of a strip, and how much more with full flap.
    pub const MOST: f64 = 2.02;
    pub const FLAP_MOST: f64 = 0.90;
    /// Lift that full flap adds at the same angle.
    pub const FLAP_LIFT: f64 = 0.85;
    pub const FLAP_DRAG: f64 = 0.080;
    pub const DRAG: f64 = 0.011;
    /// Drag for lift squared.
    pub const INDUCED: f64 = 1.0 / (core::f64::consts::PI * 7.0 * 0.84);
    /// How far full aileron changes the angle of its strip, radians.
    pub const AILERON: f64 = deg(10.5);
    /// The one that goes down goes less far, so as to drag less.
    pub const DOWN: f64 = 0.65;
    /// What slipping does, as dihedral: the wing is high.
    pub const DIHEDRAL: f64 = deg(4.0);
    /// Nose down with flap.
    pub const FLAP_PITCH: f64 = -0.10;
    pub const PITCH: f64 = -0.045;
}

/// Everything that is not wing: struts, legs, big tyres. Drag area, m2, and side area.
pub const BODY_DRAG: f64 = 0.49;
pub const BODY_SIDE: f64 = 3.2;
/// The open door catches the air, m2, on the right.
pub const DOOR_DRAG: f64 = 0.10;

pub mod tail {
    use super::*;
    pub const AT: V3 = v3(0.0, 0.10, -4.35);
    pub const AREA: f64 = 2.45;
    pub const SLOPE: f64 = 3.6;
    /// Share of the wing's angle that its downwash takes away here, and more with flap, radians.
    pub const DOWNWASH: f64 = 0.36;
    pub const FLAP_DOWNWASH: f64 = deg(3.0);
    /// How much a turned elevator counts, and how far it goes up and down, radians.
    pub const ELEVATOR: f64 = 0.55;
    pub const TRAVEL: (f64, f64) = (deg(26.0), deg(16.0));
    pub const BLOWN: f64 = 0.45;
}
pub mod fin {
    use super::*;
    pub const AT: V3 = v3(0.0, 0.45, -4.55);
    pub const AREA: f64 = 1.25;
    pub const SLOPE: f64 = 3.0;
    pub const RUDDER: f64 = 0.62;
    pub const TRAVEL: f64 = deg(25.0);
    pub const BLOWN: f64 = 0.55;
    /// How far round the wash still turns when it gets here, as a share of its own speed. It comes from the left.
    pub const SWIRL: f64 = 0.11;
}

pub mod prop {
    use super::*;
    /// 74 inches across [1].
    pub const ACROSS: f64 = 1.880;
    pub const AT: V3 = v3(0.0, 0.02, 1.95);
    /// 150 hp at 2,700 a minute [1], as torque.
    pub const TORQUE: f64 = 150.0 * crate::helo::data::HP / FULL;
    pub const FULL: f64 = 2_700.0 * core::f64::consts::TAU / 60.0;
    pub const INERTIA: f64 = 1.3;
    /// The engine's own friction at full speed, as a share of its torque.
    pub const FRICTION: f64 = 0.10;
    /// Push and torque against the advance ratio.
    pub const THRUST: [(f64, f64); 8] = [(0.0, 0.142), (0.2, 0.131), (0.4, 0.079), (0.6, 0.0560), (0.7, 0.0480), (0.8, 0.032), (0.95, 0.0), (1.4, -0.085)];
    pub const POWER: [(f64, f64); 8] = [(0.0, 0.0560), (0.2, 0.0560), (0.4, 0.0540), (0.6, 0.0475), (0.7, 0.0415), (0.8, 0.0325), (1.0, 0.005), (1.4, -0.050)];
}

/// How fast hands move things, a second for all of it.
pub const HAND: f64 = 0.28;
/// The flap lever is pulled by hand, notch by notch.
pub const FLAPS: f64 = 0.9;
pub const THROTTLE: f64 = 0.5;

pub struct Leg {
    /// The bottom of the tyre with no weight on it, body axes from the centre of gravity.
    pub foot: V3,
    pub spring: f64,
    pub damping: f64,
    pub travel: f64,
}
/// Left and right on 31-inch tyres, well ahead of the weight, and the little one at the tail that steers.
pub const LEGS: [Leg; 3] = [
    Leg { foot: v3(-0.98, -1.36, 0.36), spring: 38e3, damping: 3_600.0, travel: 0.30 },
    Leg { foot: v3(0.98, -1.36, 0.36), spring: 38e3, damping: 3_600.0, travel: 0.30 },
    Leg { foot: v3(0.0, -0.27, -4.80), spring: 14e3, damping: 700.0, travel: 0.16 },
];
/// A leg gives way when it comes down faster than this, m/s.
pub const BREAKS: f64 = 4.2;
