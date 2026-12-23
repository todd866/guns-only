//! The trainer's numbers: a small twin-jet supersonic two-seater of the kind Western air forces have taught on since
//! the 1960s. SI units and radians unless a name says otherwise.
//!
//! [1] G. L. Teper, "Aircraft Stability and Control Data", NASA CR-96008, 1969. Section V: the T-38's geometry, masses,
//!     envelope, yaw and pitch dampers, and its lateral derivatives at eight flight conditions, from wind-tunnel tests.
//!     Section VI: the longitudinal derivatives, lift and drag of the F-5A, which has the same wing, tail and engines,
//!     at fourteen conditions, from tunnel tests corrected by flight.
//! [2] USAF Test Pilot School, "Performance Phase, Chapter 9: Energy", 1991, approved for public release. Figure 9.4a:
//!     T-38 thrust and drag at 10,000 lb on a standard day.
//! [3] A public accident board's report on a T-38C, 2011: a recorded final approach, with speed, height, pitch, load,
//!     gauge angle of attack and engine speed second by second, and what it quotes of the flight manual.
//! [4] AFMAN 11-251 volume 1, "T-38C Flying Fundamentals", 2008, no restrictions on its release: how it is flown,
//!     speeds, power settings, and what the wing does by the gauge. Limits and rudder travel are from a student's notes.
//! [5] The Air Force's fact sheet, and Air Force Magazine, March 1961.
//! [6] AETCMAN 11-251, the same book in its edition of 10 September 2024: 5.6 and 5.9.
//!
//! Anything marked surrogate is chosen, then adjusted until the aircraft matched one of these.

use guns_core::math::lerp;
use guns_core::units::LB;
use guns_core::{V3, v3};

pub const FT: f64 = 0.3048;
const SLUG_FT2: f64 = 1.355_817_948;
/// Pounds of force, and pounds to the square foot.
pub const LBF: f64 = 4.448_221_615;
pub const PSF: f64 = 47.880_259;

pub const AREA: f64 = 170.0 * FT * FT; // [1]
pub const SPAN: f64 = 25.25 * FT; // [1]
pub const CHORD: f64 = 7.73 * FT; // [1]

/// Ready to fly with two people and no fuel. The empty weight is 7,200 lb [5]; the rest is a surrogate.
pub const DRY_KG: f64 = 7_750.0 * LB;
pub const FULL_LB: f64 = 3_800.0; // [5], usable: surrogate
/// The weight the inertias belong to, 9,000 lb, and the inertias [1]. Its table uses a much larger one in roll for
/// another weight. The fuel is all in the body, so the small one is taken, a little raised.
pub const REFERENCE_KG: f64 = 9_000.0 * LB;
pub const IXX: f64 = 1_600.0 * SLUG_FT2;
pub const IYY: f64 = 25_874.0 * SLUG_FT2;
pub const IZZ: f64 = 26_779.0 * SLUG_FT2;

/// Straight lines between points, flat beyond the ends.
pub fn table(points: &[(f64, f64)], x: f64) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    points.windows(2).find(|w| x < w[1].0).map_or(last.1, |w| lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0)))
}

/// Lift, drag and pitch. Angles in degrees, derivatives per radian.
pub mod pitch {
    /// Body angle at which the clean wing carries nothing. From [1]: lift 0.27 at 4.4 degrees and 0.54 at 8.
    pub const NO_LIFT: f64 = 1.0;
    /// Lift against degrees above that, at low speed, of all but the tail, which pushes down. Up to 8 degrees [1]. The
    /// rounded top is set by [4], a full stall at about 140 knots, and by the buffet limit of [2].
    pub const LIFT: [(f64, f64); 15] = [
        (0.0, 0.0), (4.0, 0.340), (7.0, 0.590), (9.0, 0.735), (11.0, 0.870), (12.5, 0.955), (13.7, 0.985), (15.0, 0.96),
        (17.0, 0.93), (20.0, 0.93), (26.0, 0.93), (40.0, 0.95), (55.0, 0.80), (75.0, 0.40), (90.0, 0.0),
    ];
    /// Slope of the lift against Mach number, as a share of the low-speed one [1].
    pub const SLOPE: [(f64, f64); 8] = [(0.3, 1.0), (0.5, 1.03), (0.7, 1.06), (0.8, 1.10), (0.9, 1.20), (1.0, 1.22), (1.25, 1.18), (1.4, 0.95)];
    /// And of the most it gives. Surrogate.
    pub const MOST: [(f64, f64); 5] = [(0.5, 1.0), (0.7, 0.96), (0.9, 0.85), (1.0, 0.88), (1.3, 0.90)];
    /// What full flaps add at small angles, and near the stall: from [3].
    pub const FLAPS: (f64, f64) = (0.20, 0.15);
    pub const FROM_Q: f64 = 5.3; // [1]
    pub const FROM_TAIL: f64 = 0.83; // [1]

    /// Drag with no lift [2] up to Mach 0.98, then [1] less what its missiles add.
    pub const DRAG: [(f64, f64); 9] =
        [(0.0, 0.0140), (0.76, 0.0140), (0.85, 0.0150), (0.907, 0.0175), (0.937, 0.0265), (0.983, 0.0325), (1.05, 0.0345), (1.15, 0.0340), (1.4, 0.0310)];
    /// With the square of lift [2], and what the flow adds as it comes off, against lift: the slow end of [2], and between
    /// 350 and 435 knots the four dives that hold 4 to 5 G [4].
    pub const INDUCED: f64 = 0.111;
    pub const PARTED: [(f64, f64); 10] =
        [(0.20, 0.0), (0.29, 0.0012), (0.37, 0.0070), (0.46, 0.0125), (0.52, 0.0150), (0.60, 0.0240), (0.72, 0.071), (0.90, 0.13), (1.10, 0.22), (1.5, 0.40)];
    /// More once the wing has let go, between these degrees: what makes it sink 6,000 ft a minute with
    /// wheels and flaps down, and 10,000 when it is clean [6]. The last two are for those.
    pub const STALLED: (f64, f64, f64, f64) = (12.5, 16.5, 0.27, 0.55);
    /// Wheels, full flaps, and the two brakes under the belly. The first two are set by the engine speed that [3] and
    /// [4] give for the glide path; the last is a surrogate.
    pub const GEAR: f64 = 0.025;
    pub const FLAP_DRAG: f64 = 0.068;
    pub const BRAKES: f64 = 0.035;

    /// The sister ship's [1], for a centre of gravity at a fifth of the chord.
    pub const STABILITY: [(f64, f64); 6] = [(0.6, -0.50), (0.8, -0.44), (0.9, -0.52), (1.0, -1.0), (1.25, -1.46), (1.4, -1.47)];
    pub const DAMPING: [(f64, f64); 5] = [(0.5, -6.8), (0.7, -7.8), (0.875, -9.7), (1.25, -9.0), (1.4, -6.9)];
    pub const TAIL: [(f64, f64); 5] = [(0.7, -1.22), (0.875, -1.50), (1.0, -1.42), (1.25, -1.29), (1.4, -1.08)];
    /// Past this many degrees the nose is pushed down, harder and harder: surrogate, so that a stick held right back
    /// gives the gauge reading of [4].
    pub const BREAK: (f64, f64) = (12.5, -2.6);
}

/// Roll and yaw [1], in body axes and against Mach number, with the angle of attack's part drawn out of the pairs of
/// conditions that share a Mach number.
pub mod roll {
    pub const SIDE: f64 = -1.25;
    pub const SIDE_RUDDER: f64 = 0.16;
    /// Dihedral at no angle of attack, and for each degree of it.
    pub const DIHEDRAL: [(f64, f64); 5] = [(0.4, -0.050), (0.6, -0.051), (0.8, -0.058), (1.0, -0.082), (1.25, -0.045)];
    pub const DIHEDRAL_ALPHA: [(f64, f64); 3] = [(0.8, -0.0055), (1.0, 0.0), (1.25, -0.004)];
    pub const DAMPING: [(f64, f64); 5] = [(0.4, -0.28), (0.6, -0.32), (0.8, -0.333), (1.0, -0.37), (1.25, -0.295)];
    pub const FROM_YAW: [(f64, f64); 4] = [(0.6, 0.071), (0.8, 0.087), (1.0, 0.104), (1.25, 0.118)];
    pub const FROM_YAW_ALPHA: f64 = 0.010;
    /// Ailerons on a stiff wing. The wing twists against them, and they would do nothing at [`TWIST`]: 1,950 lb/sq ft.
    pub const AILERON: [(f64, f64); 7] = [(0.2, 0.040), (0.4, 0.042), (0.6, 0.0505), (0.8, 0.056), (0.9, 0.048), (1.0, 0.0357), (1.25, 0.024)];
    pub const TWIST: f64 = 1_950.0 * super::PSF;
    pub const FROM_RUDDER: f64 = 0.017;
}
pub mod yaw {
    pub const STABILITY: [(f64, f64); 5] = [(0.4, 0.240), (0.6, 0.262), (0.8, 0.300), (1.0, 0.336), (1.25, 0.310)];
    pub const DAMPING: [(f64, f64); 5] = [(0.4, -0.34), (0.6, -0.47), (0.8, -0.43), (1.0, -0.49), (1.25, -0.53)];
    pub const FROM_ROLL: f64 = 0.077;
    pub const AILERON: (f64, f64) = (0.0150, -0.0010);
    pub const RUDDER: [(f64, f64); 5] = [(0.4, -0.103), (0.6, -0.092), (0.8, -0.099), (1.0, -0.086), (1.25, -0.060)];
}

/// How far everything moves, degrees. The tail's and the ailerons' are surrogates near what is said of the type. The
/// rudder's two are from [4]: 6 with the wheels up and 30 with them down.
pub mod travel {
    /// Trailing edge up, for stick back, then down.
    pub const TAIL: (f64, f64) = (17.0, 6.0);
    /// Both sides together.
    pub const AILERONS: f64 = 60.0;
    pub const RUDDER: (f64, f64) = (6.0, 30.0);
    pub const TAIL_RATE: f64 = 40.0;
    pub const AILERON_RATE: f64 = 180.0;
    pub const RUDDER_RATE: f64 = 80.0;
    /// Seconds from one end to the other: wheels [4], the others surrogates.
    pub const GEAR: f64 = 6.0;
    pub const FLAPS: f64 = 8.0;
    pub const BRAKES: f64 = 1.8;
}

/// What the pilot's arm feels. A spring centred by the trim, and a weight on the stick that pulls it forward for every
/// G. The type has both; how strong they are is a surrogate, and gives about 5 lb a G at 500 knots and 9 at 300.
pub mod feel {
    pub const SPRING: f64 = 3.2; // lb a degree of tail
    pub const WEIGHT: f64 = 3.5; // lb a G
    /// Metres ahead of the centre of gravity. A nose that starts to swing up throws the weight down at once, before the
    /// load has come, which steadies it.
    pub const AHEAD: f64 = 3.0;
    /// As hard as a player can pull and push, lb.
    pub const PULL: f64 = 36.0;
    pub const PUSH: f64 = 22.0;
    pub const TRIM_RATE: f64 = 1.6; // degrees of tail a second
}

/// The two engines together at sea level against Mach number, lb [2]. The last of the burners' is for the top speed of [1].
pub mod engine {
    pub const DRY: [(f64, f64); 6] = [(0.0, 4_100.0), (0.15, 4_180.0), (0.30, 4_350.0), (0.60, 4_480.0), (0.76, 4_400.0), (0.95, 4_120.0)];
    pub const BURNING: [(f64, f64); 7] =
        [(0.0, 5_800.0), (0.15, 5_980.0), (0.30, 6_280.0), (0.60, 7_100.0), (0.76, 7_600.0), (0.91, 7_950.0), (1.2, 9_300.0)];
    /// Thrust falls with density to this power. Surrogate, for the ceilings of [1].
    pub const THIN: (f64, f64) = (0.95, 0.93);
    /// Share of full dry thrust against engine speed. It has to hold the approach of [3] at 85%, and with the wheels down
    /// level flight at 90% with half flaps and 94% with all of them [4].
    pub const SHARE: [(f64, f64); 10] =
        [(0.0, 0.0), (0.50, 0.035), (0.60, 0.07), (0.70, 0.125), (0.80, 0.215), (0.85, 0.35), (0.90, 0.46), (0.94, 0.575), (0.97, 0.76), (1.0, 1.0)];
    pub const IDLE: f64 = 0.50; // [3]
    /// How fast it speeds up at idle and near the top, share a second: about three seconds from idle to full, as the
    /// recorder of [3] shows. And how fast it slows.
    pub const UP: (f64, f64) = (0.11, 0.26);
    pub const DOWN: f64 = 0.16;
    /// Seconds for the burner to light and to come up. Surrogate.
    pub const LIGHTS: f64 = 1.2;
    /// Pounds an hour, both engines: idle, for each pound of dry thrust, and with the burners lit at rest [4].
    pub const IDLE_FLOW: f64 = 1_000.0;
    pub const FLOW: f64 = 0.95;
    pub const BURNER_FLOW: f64 = 14_600.0;
    /// Metres from the middle.
    pub const ARM: f64 = 0.42;
}

/// The yaw damper's gain against impact pressure in lb/sq ft, and the pitch damper's [1]. Later aircraft have no pitch
/// damper, so here it is part of the help.
pub mod damper {
    pub const YAW: [(f64, f64); 7] = [(0.0, 1.8), (100.0, 1.48), (200.0, 1.22), (400.0, 0.88), (600.0, 0.68), (800.0, 0.55), (1_000.0, 0.49)];
    pub const PITCH: [(f64, f64); 6] = [(0.0, 0.55), (200.0, 0.37), (400.0, 0.24), (600.0, 0.16), (800.0, 0.115), (1_000.0, 0.10)];
}

/// The angle-of-attack gauge: 0.6 is the approach, 1.0 the stall [4]. Degrees to units, clean and with full flaps.
/// The first reads 0.6 at the approach speed without flaps, and the second is fitted to [3].
pub fn gauge(alpha: f64, flaps: f64) -> f64 {
    lerp(0.069 * alpha + 0.055, 0.0745 * alpha + 0.15, flaps).clamp(0.0, 1.5)
}

pub struct Leg {
    pub foot: V3,
    pub spring: f64,
    pub damping: f64,
    pub brakes: bool,
    pub steers: bool,
}
/// Nose, left and right. Places are surrogates scaled from the drawing of [1].
pub const LEGS: [Leg; 3] = [
    Leg { foot: v3(0.0, -1.55, 5.15), spring: 90e3, damping: 7e3, brakes: false, steers: true },
    Leg { foot: v3(-1.64, -1.55, -0.62), spring: 210e3, damping: 21e3, brakes: true, steers: false },
    Leg { foot: v3(1.64, -1.55, -0.62), spring: 210e3, damping: 21e3, brakes: true, steers: false },
];
/// Harder than this is a hard landing, 590 ft/min [3]. Twice it breaks a leg. (judgement)
pub const HARD: f64 = 590.0 * FT / 60.0;
pub const BREAKS: f64 = 1_180.0 * FT / 60.0;
/// The load it is built for. The figure usually given; [5] says only "better than 7".
pub const MOST_G: f64 = 7.33;
