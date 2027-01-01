//! The aircraft's numbers: a medium twin of the kind armies and navies fly. SI units and radians.
//!
//! [1] J. J. Howlett, "UH-60A Black Hawk Engineering Simulation Program, Volume I: Mathematical Model",
//!     NASA CR-166309, 1981: geometry, masses, wind-tunnel tables, control travel, landing gear.
//! [2] H. Yeo, W. G. Bousman, W. Johnson, "Performance Analysis of a Utility Helicopter with Standard and
//!     Advanced Rotors", J. American Helicopter Society 49(3), 2004: measured power and attitude in level
//!     flight, and drag.
//! [3] Limits and emergency procedures from the UH-60 operator's manual, as copied on a public study page.
//! [4] Published UH-60L figures on PBS Frontline's page for the aircraft.
//!
//! Anything marked surrogate is chosen, then adjusted until the aircraft matched [2] and [3].

use guns_core::math::PI;
use guns_core::units::LB;
use guns_core::{V3, v3};

const FT: f64 = 0.3048;
const FT2: f64 = FT * FT;
const SLUG_FT2: f64 = 1.355_817_948;
/// One horsepower, watts.
pub const HP: f64 = 745.699_872;

/// Where something is on the aircraft from its fuselage station, butt line and water line in inches,
/// measured from the centre of gravity of [1].
const fn station(aft: f64, right: f64, high: f64) -> V3 {
    const IN: f64 = 0.0254;
    v3(right * IN, (high - 248.2) * IN, (355.9 - aft) * IN)
}

/// Gross weight that the inertias belong to, 16,638 lb [1].
pub const REFERENCE_KG: f64 = 16_638.0 * LB;
pub const EMPTY_KG: f64 = 11_516.0 * LB; // [4]
pub const MOST_KG: f64 = 22_000.0 * LB; // [3]
/// Two pilots and two crew. Surrogate.
pub const CREW_KG: f64 = 420.0;
/// Full main tanks, 360 US gallons. Surrogate.
pub const FUEL_KG: f64 = 2_340.0 * LB;

pub const IXX: f64 = 4_659.0 * SLUG_FT2;
pub const IYY: f64 = 38_512.0 * SLUG_FT2;
pub const IZZ: f64 = 36_796.0 * SLUG_FT2;
pub const IXZ: f64 = 1_882.0 * SLUG_FT2;

/// The main rotor [1].
pub mod main {
    use super::*;
    pub const RADIUS: f64 = 26.83 * FT;
    pub const AREA: f64 = PI * RADIUS * RADIUS;
    pub const BLADES: f64 = 4.0;
    pub const CHORD: f64 = 1.73 * FT;
    /// Full speed, rad/s. It turns anticlockwise seen from above.
    pub const OMEGA: f64 = 27.0;
    pub const HINGE: f64 = 1.25 * FT;
    pub const HUB: V3 = station(341.2, 0.0, 315.0);
    /// The mast leans forward.
    pub const LEAN: f64 = 3.0 * PI / 180.0;
    /// Of one blade about its hinge, and its first moment there.
    pub const FLAP_INERTIA: f64 = 1_512.6 * SLUG_FT2;
    pub const FLAP_MOMENT: f64 = 86.7 * SLUG_FT2 / FT;
    /// Share of the radius that lifts.
    pub const TIP_LOSS: f64 = 0.97;
    /// Twist at each twentieth of the radius, degrees, read from figure 1.5.1 of [1].
    pub const TWIST: [f64; 21] = [
        0.0, 0.0, 0.0, 0.0, -0.15, -1.0, -1.85, -2.8, -3.6, -4.5, -5.4, -6.25, -7.2, -8.0, -8.9, -9.75, -10.45, -10.9, -12.5, -13.3, -11.1,
    ];
    /// Turning inertia of the rotor, tail rotor and gears together: four blades about the mast, and the
    /// rest of the drive from [1].
    pub const SPIN_INERTIA: f64 = (4.0 * (1_512.6 + 2.0 * 1.25 * 86.7 + 12.5) + 943.9) * SLUG_FT2;
    /// Collective, from stop to stop, at the root.
    pub const COLLECTIVE: (f64, f64) = (9.9, 25.9);
    /// Cyclic either way from the middle, degrees: (forward, aft) and to each side.
    pub const FORWARD: (f64, f64) = (16.3, 12.5);
    pub const SIDEWAYS: f64 = 8.0;
    /// The swashplate is turned by this much, so that pushing the stick forward does not also roll.
    pub const PHASE: f64 = 9.7 * PI / 180.0;
}

/// The tail rotor, tipped so that it lifts a little as well [1].
pub mod tail {
    use super::*;
    pub const RADIUS: f64 = 5.5 * FT;
    pub const AREA: f64 = PI * RADIUS * RADIUS;
    pub const OMEGA: f64 = 124.62;
    pub const SOLIDITY: f64 = 4.0 * 0.81 / (PI * 5.5);
    pub const HUB: V3 = station(732.0, 14.0, 324.7);
    pub const CANT: f64 = 20.0 * PI / 180.0;
    /// Right pedal, left pedal: degrees at three quarters of the radius, from the root travel and twist.
    pub const PITCH: (f64, f64) = (0.1 - 13.5, 29.9 - 13.5);
    /// The fin takes this share of the push away at the hover, and nothing from 30 knots. Surrogate: [1] has
    /// 0.20, for a tail rotor whose blades never stall.
    pub const BLOCKED: f64 = 0.12;
    /// Share of the collective's travel that also moves the pedals, as the mixing unit does. Surrogate.
    pub const FROM_COLLECTIVE: f64 = 0.45;
}

/// Tables from the wind tunnel for the body without its tail, in square and cubic feet, every 5 degrees
/// from -30 to 30, then every 10 to 90 where there is more [1].
pub mod body {
    use super::*;
    pub const AT: V3 = station(345.5, 0.0, 234.0);
    pub const DRAG: [f64; 13] = [45.0, 37.3, 31.6, 27.4, 25.0, 23.5, 23.5, 25.0, 27.5, 31.2, 36.5, 43.0, 51.0];
    pub const DRAG_WIDE: [f64; 19] =
        [150.0, 145.0, 133.0, 114.0, 88.0, 61.0, 45.0, 31.6, 25.0, 23.5, 27.5, 36.5, 51.0, 66.0, 84.0, 110.0, 132.0, 145.0, 150.0];
    pub const SLIP_DRAG: [f64; 7] = [0.0, 1.0, 4.2, 9.0, 16.3, 28.0, 38.5];
    pub const SLIP_DRAG_WIDE: [f64; 7] = [38.5, 76.5, 113.5, 141.5, 164.5, 169.5, 178.5];
    pub const SIDE: [f64; 7] = [0.0, 11.0, 23.0, 35.0, 50.0, 65.0, 72.0];
    pub const SIDE_WIDE: [f64; 7] = [72.0, 92.0, 103.0, 100.0, 84.0, 64.0, 37.0];
    pub const LIFT: [f64; 13] = [-70.0, -52.0, -35.0, -25.0, -13.0, -5.0, 1.0, 10.0, 20.0, 25.0, 30.0, 34.0, 37.0];
    pub const PITCH: [f64; 13] = [-740.0, -700.0, -630.0, -520.0, -380.0, -230.0, -90.0, 10.0, 100.0, 290.0, 450.0, 600.0, 750.0];
    pub const YAW: [f64; 7] = [0.0, 100.0, 180.0, 220.0, 240.0, 190.0, 140.0];
    /// Tail, its rotor's head and small fittings: brings the whole to about the 26 of [2].
    pub const REST: f64 = 2.5;
    /// Extra on the aircraft measured in [2], which carried test gear: 35.1 in all.
    pub const TEST_GEAR: f64 = 9.1;
    pub const M2: f64 = FT2;
    pub const M3: f64 = FT2 * FT;
}

/// The moving tailplane and the fin [1].
pub mod fins {
    use super::*;
    pub const PLANE: V3 = station(700.1, 0.0, 244.0);
    pub const PLANE_AREA: f64 = 45.0 * FT2;
    pub const PLANE_SLOPE: f64 = 3.6; // surrogate, for its aspect ratio
    pub const FIN: V3 = station(695.0, 0.0, 273.0);
    pub const FIN_AREA: f64 = 32.3 * FT2;
    pub const FIN_SLOPE: f64 = 2.4; // surrogate
    /// The fin is curved so that at speed it does part of the tail rotor's work. Surrogate.
    pub const FIN_BIAS: f64 = 0.10;
    /// Tailplane travel, degrees leading edge down of level is negative, and its speed.
    pub const TRAVEL: (f64, f64) = (-8.0, 39.0);
    pub const RATE: f64 = 7.0;
}

/// Engines and gearbox.
pub mod power {
    use super::*;
    /// Each engine's thirty-minute rating at sea level on a standard day: Sikorsky's archive gives 1,857 hp.
    pub const ENGINE: f64 = 1_857.0 * HP;
    /// 100 % torque for both engines together. With 120 % allowed up to 80 knots [3] that is the 3,400 hp
    /// often quoted for the gearbox.
    pub const FULL: f64 = 2_828.0 * HP;
    pub const SLOW_LIMIT: f64 = 1.20;
    /// Pumps, generators and gears. Surrogate, about 66 hp for pumps in [2].
    pub const EXTRAS: f64 = 66.0 * HP;
    pub const GEARS: f64 = 0.985;
    /// Fuel burnt at rest, kg/s, and for each watt. Surrogate.
    pub const IDLE_FLOW: f64 = 0.030;
    pub const FLOW: f64 = 0.42 * LB / HP / 3600.0;
}

/// Where the tyres touch with the legs hanging, how stiff each leg is (N/m), and how much it damps [1],
/// with the oil legs' curves replaced by straight lines (surrogate).
pub struct Leg {
    pub foot: V3,
    pub spring: f64,
    pub damping: f64,
    pub brakes: bool,
}
pub const LEGS: [Leg; 3] = [
    Leg { foot: station(297.43, -53.2, 184.8 - 12.65), spring: 230e3, damping: 34e3, brakes: true },
    Leg { foot: station(297.43, 53.2, 184.8 - 12.65), spring: 230e3, damping: 34e3, brakes: true },
    Leg { foot: station(644.62, 0.0, 180.4 - 7.5), spring: 100e3, damping: 15e3, brakes: false },
];

/// Hardest landing the legs are cleared for: 540 ft/min up to the reference weight, 300 above it [3].
pub fn hardest_landing(mass: f64) -> f64 {
    if mass <= 16_825.0 * LB { 540.0 * FT / 60.0 } else { 300.0 * FT / 60.0 }
}
/// Never faster than this [3], m/s indicated.
pub const NEVER_EXCEED: f64 = 193.0 * guns_core::units::KT;

/// SI except for the additive equivalent flat plate area (square feet, like the body tables).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Make {
    pub empty: f64,
    pub crew: f64,
    pub reference: f64,
    pub inertia: [f64; 4],
    pub engine: f64,
    pub full: f64,
    pub radius: f64,
    pub blades: f64,
    pub chord: f64,
    pub omega: f64,
    pub spin_inertia: f64,
    pub flap_inertia: f64,
    pub flap_moment: f64,
    pub tail_hub: V3,
    pub tail_radius: f64,
    pub tail_omega: f64,
    pub tail_cant: f64,
    pub tail_solidity: f64,
    pub plane: V3,
    pub plane_area: f64,
    pub drag: f64,
}

pub const UTILITY: Make = Make {
    empty: EMPTY_KG, crew: CREW_KG, reference: REFERENCE_KG, inertia: [IXX, IYY, IZZ, IXZ],
    engine: power::ENGINE, full: power::FULL,
    radius: main::RADIUS, blades: main::BLADES, chord: main::CHORD, omega: main::OMEGA,
    spin_inertia: main::SPIN_INERTIA, flap_inertia: main::FLAP_INERTIA, flap_moment: main::FLAP_MOMENT,
    tail_hub: tail::HUB, tail_radius: tail::RADIUS, tail_omega: tail::OMEGA, tail_cant: tail::CANT,
    tail_solidity: tail::SOLIDITY, plane: fins::PLANE, plane_area: fins::PLANE_AREA, drag: 0.0,
};

pub const GUNSHIP: Make = Make {
    empty: 5165.0, crew: 200.0, reference: 6838.0, inertia: [5400.0, 41000.0, 39500.0, 1550.0],
    engine: 1994.0 * HP, full: 2800.0 * HP,
    radius: 24.0 * FT, blades: 4.0, chord: 0.533, omega: 289.0 * PI / 30.0,
    spin_inertia: 8200.0, flap_inertia: 1550.0, flap_moment: 340.0,
    tail_hub: v3(-0.42, 1.76, -8.7), tail_radius: 1.4, tail_omega: 147.0, tail_cant: 0.0,
    tail_solidity: 0.20, plane: v3(0.0, -0.08, -8.1), plane_area: 3.2, drag: 11.0,
};

impl Default for &'static Make {
    fn default() -> Self {
        &UTILITY
    }
}
