//! The aircraft's numbers. SI units and radians.
//!
//! Wing area, span, nozzle travel and the 9 G limit are published figures. Everything else is a
//! surrogate: invented, then adjusted until the jet behaved like the public one.

use guns_core::units::LB;

pub const EMPTY_KG: f64 = 19_535.0;
/// All the fuel it carries inside, from the Air Force's fact sheet, and what a flight here begins with.
pub const FULL_LB: f64 = 18_000.0;
pub const FUEL_LB: f64 = 12_000.0;
pub const FIGHTING_KG: f64 = EMPTY_KG + FUEL_LB * LB;
pub const WING_AREA: f64 = 78.04;
pub const SPAN: f64 = 13.56;
pub const CHORD: f64 = WING_AREA / SPAN;

/// Moments of inertia in roll, pitch and yaw, kg m2.
pub const IXX: f64 = 55_000.0;
pub const IYY: f64 = 280_000.0;
pub const IZZ: f64 = 315_000.0;

/// Furthest the power lever goes. 1 is full dry power; beyond it is afterburner.
pub const LEVER_MAX: f64 = 1.35;
pub const SPOOL_UP: f64 = 1.2;
pub const SPOOL_DOWN: f64 = 0.8;
/// Fuel flow at idle, full dry power and full afterburner, lb/min. A game clock, not an engine.
pub const FUEL_FLOW: [f64; 3] = [32.0, 250.0, 650.0];
/// The same worked out for the real engines at sea level, both together: standing at idle, and for each newton of
/// thrust, dry and with everything lit. Higher up they make less thrust and burn less.
pub const BURN_IDLE: f64 = 45.0;
pub const BURN_DRY: f64 = 600.0 / 221_920.0;
pub const BURN_WET: f64 = 2_250.0 / 295_830.0;
/// Share of full dry thrust that is left at idle, standing still: enough to roll. It goes with speed, as the air
/// taken in costs as much as the jet gives, and by this Mach number there is none.
pub const IDLE_THRUST: f64 = 0.045;
pub const IDLE_GONE: f64 = 0.4;

/// The pilot's limit, and the limit with the override held.
pub const G_LIMIT: f64 = 9.0;
pub const G_OVERRIDE: f64 = 12.0;
pub const G_MIN: f64 = -1.5;
/// Nose-high angle a slow jet may be asked for with the override held.
pub const ALPHA_OVERRIDE: f64 = 1.10;

/// Stiffness, damping and greatest moment of each control loop.
pub const PITCH: Loop = Loop { stiffness: 3.0e6, damping: 1.2e6, most: 3.4e6 };
pub const YAW: Loop = Loop { stiffness: 0.9e6, damping: 0.52e6, most: 1.2e6 };
pub const ROLL: Loop = Loop { stiffness: 1.2e6, damping: 0.36e6, most: 1.4e6 };
pub const PITCH_RATE_MAX: f64 = 0.85;
/// Fastest roll the bank-following autopilot asks for.
pub const BANK_FOLLOW_RATE: f64 = 3.8;
pub const YAW_PER_SIDESLIP: f64 = 0.8e6;
/// Damping that stops a roll when the stick is centred, and the stick travel over which it fades.
pub const ROLL_STOP: f64 = 2.5e6;
pub const ROLL_STOP_BAND: f64 = 0.005;

/// The reported bank is a separate follower, not the body's own bank.
pub const BANK_REPORT_TAU: f64 = 0.20;
pub const BANK_REPORT_RATE: f64 = 2.8;

pub const SIDE_FORCE: f64 = 0.65;
/// Rolling moment coefficients: sideslip, roll rate, yaw rate, aileron, rudder.
pub const CL_BETA: f64 = -0.055;
pub const CL_P: f64 = -0.48;
pub const CL_R: f64 = 0.10;
pub const CL_AILERON: f64 = 0.155;
pub const CL_RUDDER: f64 = 0.030;
pub const AILERON_MAX: f64 = 0.349065850398866;
pub const RUDDER_MAX: f64 = 0.436332312998582;

/// Thrust vectoring in pitch: travel, rate, and distance behind the centre of gravity.
pub const NOZZLE_MAX: f64 = 0.349065850398866;
pub const NOZZLE_RATE: f64 = core::f64::consts::FRAC_PI_3;
pub const NOZZLE_ARM: f64 = 6.5;

pub const BRAKE_DRAG: f64 = 0.022;
pub const GEAR_DRAG: f64 = 0.035;
/// Extra lift limit with the leading-edge flap fully down.
pub const FLAP_LIFT: f64 = 0.25;

#[derive(Debug)]
pub struct Loop {
    pub stiffness: f64,
    pub damping: f64,
    pub most: f64,
}
