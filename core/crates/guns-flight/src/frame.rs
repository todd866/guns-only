//! One aircraft's numbers, for whichever set of laws flies it. SI units and radians.

use crate::f22::{self, Loop};
use guns_core::units::{FT, LB, LBF};

#[derive(Debug)]
pub struct Frame {
    pub empty_kg: f64,
    /// All the fuel it carries inside, and what a flight here begins with, lb.
    pub full_lb: f64,
    pub fuel_lb: f64,
    pub wing_area: f64,
    pub span: f64,
    pub chord: f64,
    /// Moments of inertia in roll, pitch and yaw, kg m2.
    pub ixx: f64,
    pub iyy: f64,
    pub izz: f64,
    /// Both engines standing at sea level before the inlets take their share: dry, and with everything lit, newtons.
    pub thrust: [f64; 2],
    /// Furthest the nozzles swing in pitch. Nothing for an aircraft that steers with its tail alone.
    pub nozzle: f64,
    /// Nose-high angle a slow jet may be asked for with the override held.
    pub alpha_override: f64,
    /// Calibrated airspeed to raise the nose at, at the weight a flight begins with, m/s.
    pub rotate: f64,
    pub pitch: Loop,
    pub yaw: Loop,
    pub roll: Loop,
    pub yaw_per_sideslip: f64,
    pub roll_stop: f64,
}

impl Frame {
    pub const fn fighting_kg(&self) -> f64 {
        self.empty_kg + self.fuel_lb * LB
    }
}

const KNOT: f64 = 1852.0 / 3600.0;

/// The jet of the browser game, whose recorded flights its own laws repeat.
pub static F22: Frame = Frame {
    empty_kg: f22::EMPTY_KG,
    full_lb: f22::FULL_LB,
    fuel_lb: f22::FUEL_LB,
    wing_area: f22::WING_AREA,
    span: f22::SPAN,
    chord: f22::CHORD,
    ixx: f22::IXX,
    iyy: f22::IYY,
    izz: f22::IZZ,
    thrust: [233_600.0, 311_400.0],
    nozzle: f22::NOZZLE_MAX,
    alpha_override: f22::ALPHA_OVERRIDE,
    rotate: 136.0 * KNOT,
    pitch: f22::PITCH,
    yaw: f22::YAW,
    roll: f22::ROLL,
    yaw_per_sideslip: f22::YAW_PER_SIDESLIP,
    roll_stop: f22::ROLL_STOP,
};

/// The F-15EX, clean and without its conformal tanks. Size, weight, fuel, thrust and the 9 G limit are published: see facts.md.
/// The moments of inertia are estimates, and the control loops are the older jet's in proportion to them.
pub static F15: Frame = Frame {
    empty_kg: 35_500.0 * LB,
    full_lb: 13_550.0,
    fuel_lb: 9_000.0,
    wing_area: 608.0 * FT * FT,
    span: 42.8 * FT,
    chord: 608.0 * FT / 42.8,
    ixx: 41_000.0,
    iyy: 265_000.0,
    izz: 298_000.0,
    thrust: [2.0 * 17_155.0 * LBF, 2.0 * 29_500.0 * LBF],
    nozzle: 0.0,
    alpha_override: 0.70,
    rotate: 145.0 * KNOT,
    pitch: scaled(f22::PITCH, 265_000.0 / f22::IYY),
    yaw: scaled(f22::YAW, 298_000.0 / f22::IZZ),
    roll: scaled(f22::ROLL, 41_000.0 / f22::IXX),
    yaw_per_sideslip: f22::YAW_PER_SIDESLIP * 298_000.0 / f22::IZZ,
    roll_stop: f22::ROLL_STOP * 41_000.0 / f22::IXX,
};

const fn scaled(of: Loop, by: f64) -> Loop {
    Loop { stiffness: of.stiffness * by, damping: of.damping * by, most: of.most * by }
}
