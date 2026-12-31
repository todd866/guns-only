//! Unlimited single-seat aerobatic / pylon-race aeroplane of the Edge 540 class, kept apart from the standard
//! PA-18-150 bush plane (`Specs::BUSH`) so the gravel-bar model stays bit-for-bit untouched.
//!
//! Published Edge 540-class figures (cited in `docs/game/facts.md`):
//! - Empty mass 531 kg (1,170 lb); loaded aerobatic / race mass 703 kg (1,550 lb); MTOW 816 kg (1,800 lb).
//! - Wingspan 7.42 m (24 ft 4 in), wing area 9.1 m² (98 sq ft), aspect ratio 6.05, mean chord 1.23 m, length 6.27 m,
//!   symmetrical mid-wing airfoil (`C_m0 = 0`, `alpha_0 = 0`).
//! - 310 hp (231 kW) at 2,700 rpm six-cylinder naturally aspirated piston engine turning a 3-bladed 78 in (1.981 m)
//!   composite constant-speed propeller.
//! - Clean stall 51 kt at 703 kg, 75%-power cruise ~180-185 kt, full-power level speed ~200 kt, manoeuvring speed
//!   170 kt, V_NE 230 kt, climb rate 3,700 ft/min (18.8 m/s), roll rate 420 deg/s, structural limits ±12 G.
//! - Surrogates (not published by maker): Oswald efficiency (0.80), moments of inertia, tail/fin areas and control
//!   deflections, constant-speed blade efficiency curve, and zero-lift drag breakdown (`C_D0 ~ 0.030`).

use super::data::{self, Strip};
use guns_core::{V3, v3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CubKind {
    #[default]
    Bush,
    /// Single-seat 540-class aerobatic racer for the pylon air race.
    Racer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropMode {
    /// Fixed-pitch propeller with advance-ratio thrust/power tables (PA-18-150).
    Fixed { thrust: &'static [(f64, f64)], power: &'static [(f64, f64)] },
    /// Constant-speed governed propeller solved by actuator-disc momentum theory + blade efficiency table.
    ConstantSpeed {
        /// Rated sea-level shaft power at full throttle and rated RPM, watts.
        rated_power: f64,
        /// Blade profile efficiency vs advance ratio `J = V / (n * D)` (before induced-velocity loss).
        blade_eff: &'static [(f64, f64)],
        /// Idle governed RPM (rad/s) at zero throttle.
        idle_spin: f64,
    },
}

/// Complete airframe, aerodynamic and propulsion data for a `CubKind`.
#[derive(Clone, Copy, Debug)]
pub struct Specs {
    pub mass: f64,
    pub area: f64,
    pub span: f64,
    pub chord: f64,
    pub ixx: f64,
    pub iyy: f64,
    pub izz: f64,
    pub strips: [Strip; 4],
    pub wing_up: f64,
    pub wing_ahead: f64,
    pub wing_set: f64,
    pub wing_no_lift: f64,
    pub wing_slope: f64,
    pub wing_pitch: f64,
    pub wing_drag: f64,
    pub wing_induced: f64,
    pub wing_most: f64,
    pub symmetric: bool,
    pub aileron: f64,
    pub down: f64,
    /// Extra profile drag coefficient on a downward-deflected aileron (per radian).
    pub aileron_drag: f64,
    pub dihedral: f64,
    pub body_drag: f64,
    pub body_side: f64,
    pub body_belly: f64,
    pub tail_at: V3,
    pub tail_area: f64,
    pub tail_slope: f64,
    pub tail_downwash: f64,
    pub tail_blown: f64,
    pub tail_most: f64,
    pub elevator: f64,
    pub elevator_travel: (f64, f64),
    pub fin_at: V3,
    pub fin_area: f64,
    pub fin_slope: f64,
    pub fin_rudder: f64,
    pub fin_travel: f64,
    pub fin_blown: f64,
    pub fin_swirl: f64,
    pub hand: f64,
    pub throttle_lag: f64,
    pub prop_across: f64,
    pub prop_at: V3,
    pub prop_inertia: f64,
    pub prop_torque: f64,
    pub prop_full: f64,
    pub prop_mode: PropMode,
}

const fn deg(d: f64) -> f64 {
    d * core::f64::consts::PI / 180.0
}

/// 2,700 rpm rated speed for the 540-cubic-inch engine (published).
const RACER_FULL: f64 = 2_700.0 * core::f64::consts::TAU / 60.0;
/// 310 hp rated sea-level shaft power (published: 231.17 kW).
const RACER_POWER: f64 = 310.0 * crate::helo::data::HP;
const RACER_TORQUE: f64 = RACER_POWER / RACER_FULL;
/// Idle governed RPM (~950 rpm).
const RACER_IDLE: f64 = 950.0 * core::f64::consts::TAU / 60.0;

/// Blade profile efficiency vs advance ratio `J = V / (n * D)` for a 3-bladed 78 in composite constant-speed
/// propeller (surrogate fitted to published 3,700 ft/min climb, 180-185 kt 75% cruise and ~200 kt level top speed).
const RACER_BLADE_EFF: [(f64, f64); 7] = [
    (0.00, 0.54),
    (0.30, 0.65),
    (0.58, 0.73),
    (0.85, 0.82),
    (1.15, 0.84),
    (1.40, 0.78),
    (1.80, 0.62),
];

/// Four equal-width strips across the 3.71 m half-span of the 7.42 m wing, with full-span aerobatic ailerons.
const RACER_STRIPS: [Strip; 4] = [
    Strip { out: 0.464, blown: 0.85, flap: 0.0, aileron: 0.35 },
    Strip { out: 1.391, blown: 0.0, flap: 0.0, aileron: 1.0 },
    Strip { out: 2.319, blown: 0.0, flap: 0.0, aileron: 1.0 },
    Strip { out: 3.246, blown: 0.0, flap: 0.0, aileron: 1.0 },
];

/// Aspect ratio `7.42^2 / 9.1 = 6.0502`, Oswald efficiency `e = 0.80` (surrogate).
const RACER_AR: f64 = (7.42 * 7.42) / 9.1;
const RACER_INDUCED: f64 = 1.0 / (core::f64::consts::PI * RACER_AR * 0.80);

impl Specs {
    pub const BUSH: Specs = Specs {
        mass: data::GROSS_KG,
        area: data::AREA,
        span: data::SPAN,
        chord: data::CHORD,
        ixx: data::IXX,
        iyy: data::IYY,
        izz: data::IZZ,
        strips: data::STRIPS,
        wing_up: data::wing::UP,
        wing_ahead: data::wing::AHEAD,
        wing_set: data::wing::SET,
        wing_no_lift: data::wing::NO_LIFT,
        wing_slope: data::wing::SLOPE,
        wing_pitch: data::wing::PITCH,
        wing_drag: data::wing::DRAG,
        wing_induced: data::wing::INDUCED,
        wing_most: data::wing::MOST,
        symmetric: false,
        aileron: data::wing::AILERON,
        down: data::wing::DOWN,
        aileron_drag: 0.0,
        dihedral: data::wing::DIHEDRAL,
        body_drag: data::BODY_DRAG,
        body_side: data::BODY_SIDE,
        body_belly: 2.6,
        tail_at: data::tail::AT,
        tail_area: data::tail::AREA,
        tail_slope: data::tail::SLOPE,
        tail_downwash: data::tail::DOWNWASH,
        tail_blown: data::tail::BLOWN,
        tail_most: 1.25,
        elevator: data::tail::ELEVATOR,
        elevator_travel: data::tail::TRAVEL,
        fin_at: data::fin::AT,
        fin_area: data::fin::AREA,
        fin_slope: data::fin::SLOPE,
        fin_rudder: data::fin::RUDDER,
        fin_travel: data::fin::TRAVEL,
        fin_blown: data::fin::BLOWN,
        fin_swirl: data::fin::SWIRL,
        hand: data::HAND,
        throttle_lag: data::THROTTLE,
        prop_across: data::prop::ACROSS,
        prop_at: data::prop::AT,
        prop_inertia: data::prop::INERTIA,
        prop_torque: data::prop::TORQUE,
        prop_full: data::prop::FULL,
        prop_mode: PropMode::Fixed { thrust: &data::prop::THRUST, power: &data::prop::POWER },
    };

    pub const RACER: Specs = Specs {
        // Published Edge 540 max aerobatic weight: 1,550 lb = 703 kg.
        mass: 703.0,
        // Published wing area 9.1 m² (98 sq ft), wingspan 7.42 m (24 ft 4 in), mean chord 1.226 m.
        area: 9.1,
        span: 7.42,
        chord: 9.1 / 7.42,
        // Surrogate inertias for a 703 kg carbon-wing unlimited monoplane (6.27 m long, 7.42 m span).
        ixx: 380.0,
        iyy: 820.0,
        izz: 1_120.0,
        strips: RACER_STRIPS,
        // Mid-wing symmetrical airfoil: zero incidence, zero zero-lift angle, zero camber pitching moment.
        wing_up: 0.0,
        // Quarter-chord 0.18 m ahead of CG -> static margin ~11% MAC with the 1.65 m² tail at -3.45 m.
        wing_ahead: 0.18,
        wing_set: 0.0,
        wing_no_lift: 0.0,
        wing_slope: 4.65,
        wing_pitch: 0.0,
        // Wing profile drag 0.0085 + body 0.168/9.1 (0.0185) + tail/fin (~0.003) -> total C_D0 ~ 0.0300.
        wing_drag: 0.0085,
        wing_induced: RACER_INDUCED,
        // Clean stall at 703 kg: C_Lmax = 1.80 -> ~51 kt published V_s.
        wing_most: 1.80,
        symmetric: true,
        // Full-span symmetrical ailerons: ~420 deg/s roll rate at V_A (170 kt).
        aileron: deg(12.1),
        down: 1.0,
        // Downward-deflected aileron adds profile drag, producing honest adverse yaw on roll-in without rudder.
        aileron_drag: 0.045,
        dihedral: 0.0,
        // Sleek cowled fuselage + faired fixed gear: flat-plate drag area 0.168 m² (surrogate for C_D0 ~ 0.030).
        body_drag: 0.168,
        body_side: 2.3,
        body_belly: 1.4,
        // Horizontal tail at 3.45 m aft of CG (6.27 m overall length), large aerobatic elevator.
        tail_at: v3(0.0, 0.05, -3.45),
        tail_area: 1.65,
        tail_slope: 3.8,
        tail_downwash: 0.36,
        tail_blown: 0.50,
        tail_most: 1.38,
        elevator: 0.65,
        elevator_travel: (deg(26.0), deg(26.0)),
        // Vertical fin and tall aerobatic rudder.
        fin_at: v3(0.0, 0.42, -3.60),
        fin_area: 1.15,
        fin_slope: 3.2,
        fin_rudder: 0.65,
        fin_travel: deg(28.0),
        fin_blown: 0.60,
        // Strong propwash swirl from 310 hp engine striking the left side of the fin.
        fin_swirl: 0.12,
        // Crisp direct mechanical linkages (0.09 s full throw) and responsive injected engine (0.20 s).
        hand: 0.09,
        throttle_lag: 0.20,
        // Published 78 in (1.981 m) 3-blade composite constant-speed propeller.
        prop_across: 1.981,
        prop_at: v3(0.0, 0.0, 1.55),
        // Lightweight composite blades: ~1.0 kg·m² polar inertia.
        prop_inertia: 1.0,
        prop_torque: RACER_TORQUE,
        prop_full: RACER_FULL,
        prop_mode: PropMode::ConstantSpeed {
            rated_power: RACER_POWER,
            blade_eff: &RACER_BLADE_EFF,
            idle_spin: RACER_IDLE,
        },
    };

    pub const fn of(kind: CubKind) -> &'static Specs {
        match kind {
            CubKind::Bush => &Specs::BUSH,
            CubKind::Racer => &Specs::RACER,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Atmosphere;
    use crate::cub::{Cub, Hands, Start, Surface};
    use crate::helo::Under;
    use guns_core::units::{deg, to_deg, to_kt};
    use guns_core::{DT, V3, v3};

    fn water(_: V3) -> Surface {
        Surface { under: Under { wet: true, ..Under::level(0.0) }, soft: 0.0, stones: 0.0 }
    }

    #[test]
    fn racer_matches_edge_540_level_speed_roll_rate_and_bank_hold() {
        let start = Start { pos: v3(0.0, 200.0, 0.0), heading: 0.0, speed: 95.0, climb: 0.0, flaps: 0.0 };
        let mut racer = Cub::racer(start, V3::ZERO, Atmosphere::Temperate);
        let h = Hands { throttle: 1.0, ..Default::default() };
        for _ in 0..120 * 25 {
            let climb = racer.vel.elevation();
            let pull = (-climb * 1.4 - racer.rates.y * 0.4).clamp(-0.4, 0.4);
            let (_, _, bank) = racer.att.heading_pitch_bank();
            let roll = (-bank * 1.5 - racer.rates.x * 0.15).clamp(-0.5, 0.5);
            let yaw = (1.2 * racer.beta() - 0.8 * racer.rates.z).clamp(-0.5, 0.5);
            racer.step(&Hands { pull, roll, yaw, ..h }, |_| V3::ZERO, &water);
        }
        let kt = to_kt(racer.tas());
        assert!((185.0..=212.0).contains(&kt), "racer top speed {kt:.1} kt");

        // Roll rate at V_A (170 kt = 87.5 m/s): published 420 deg/s.
        let mut r = Cub::racer(Start { speed: 87.5, ..start }, V3::ZERO, Atmosphere::Temperate);
        let mut peak_roll_deg_s = 0.0f64;
        for _ in 0..90 {
            r.step(&Hands { roll: 1.0, throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
            peak_roll_deg_s = peak_roll_deg_s.max(to_deg(r.rates.x).abs());
        }
        assert!((350.0..=480.0).contains(&peak_roll_deg_s), "racer peak roll rate {peak_roll_deg_s:.1} deg/s");

        // Bank holds where stick leaves it (not on rails).
        let mut b = Cub::racer(Start { speed: 92.0, ..start }, V3::ZERO, Atmosphere::Temperate);
        while to_deg(b.att.heading_pitch_bank().2) < 42.0 {
            b.step(&Hands { roll: 0.4, throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
        }
        let left_at = to_deg(b.att.heading_pitch_bank().2);
        for _ in 0..90 {
            b.step(&Hands { throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
        }
        let after = to_deg(b.att.heading_pitch_bank().2);
        assert!(after > 20.0 && (after - left_at).abs() < 25.0, "bank drifted from {left_at:.1} to {after:.1}");
    }

    #[test]
    fn racer_bleeds_energy_under_g_stalls_when_overpulled_and_loses_speed_vertically() {
        // 1. Pulling hard G bleeds speed heavily through induced drag.
        let start = Start { pos: v3(0.0, 500.0, 0.0), heading: 0.0, speed: 95.0, climb: 0.0, flaps: 0.0 };
        let mut turn = Cub::racer(start, V3::ZERO, Atmosphere::Temperate);
        turn.att = guns_core::Quat::from_heading_pitch_bank(0.0, 0.0, deg(80.0));
        let v0 = turn.tas();
        let mut peak_g = 0.0f64;
        for _ in 0..120 * 3 {
            turn.step(&Hands { pull: 0.55, throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
            peak_g = peak_g.max(turn.g);
        }
        let lost_kt = to_kt(v0 - turn.tas());
        assert!(peak_g > 6.5, "expected high-G turn, peak {peak_g:.1} G");
        assert!(lost_kt > 20.0, "hard G turn must bleed speed heavily, only lost {lost_kt:.1} kt");

        // 2. Accelerated stall at 125 kt (64.3 m/s) when pulling full back stick.
        let mut accel = Cub::racer(Start { speed: 64.3, ..start }, V3::ZERO, Atmosphere::Temperate);
        let mut max_stall = 0.0f64;
        let mut stall_g = 0.0f64;
        for _ in 0..120 * 2 {
            accel.step(&Hands { pull: 1.0, throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
            max_stall = max_stall.max(0.5 * (accel.stalled[0] + accel.stalled[1]));
            stall_g = stall_g.max(accel.g);
        }
        assert!(max_stall > 0.5, "full back stick at 125 kt must cause an accelerated stall, got {max_stall:.2}");
        assert!(stall_g > 4.5 && stall_g < 7.5, "accelerated stall G at 125 kt should be ~5.5-6.5 G, got {stall_g:.1}");

        // 3. Vertical line from 180 kt (92.6 m/s) at zero alpha loses speed steadily.
        let mut vert = Cub::racer(Start { speed: 92.6, climb: 0.0, ..start }, V3::ZERO, Atmosphere::Temperate);
        vert.att = guns_core::Quat::from_heading_pitch_bank(0.0, deg(88.0), 0.0);
        vert.vel = vert.att.forward() * 92.6;
        vert.velocity_in_air = vert.vel;
        vert.trim = 0.0;
        vert.throttle = 1.0;
        vert.spin = vert.specs().prop_full;
        let y0 = vert.pos.y;
        let mut t_slow = 0.0;
        for i in 0..120 * 15 {
            let (_, pitch, _) = vert.att.heading_pitch_bank();
            let pull = ((deg(88.0) - pitch) * 1.0 - vert.rates.y * 0.4).clamp(-0.5, 0.5);
            vert.step(&Hands { pull, throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
            if vert.tas() < 30.0 {
                t_slow = f64::from(i) * DT;
                break;
            }
        }
        let gain_m = vert.pos.y - y0;
        assert!(t_slow > 6.0 && t_slow < 14.0, "vertical climb should bleed to <58 kt in ~8-12 s, got {t_slow:.1} s");
        assert!((350.0..=750.0).contains(&gain_m), "vertical height gain {gain_m:.0} m");
    }

    #[test]
    fn racer_has_adverse_yaw_and_torque_slipstream_effects() {
        // Adverse yaw: right aileron with zero rudder at 90 kt (46.3 m/s) produces positive sideslip / left yaw initially.
        let start = Start { pos: v3(0.0, 500.0, 0.0), heading: 0.0, speed: 46.3, climb: 0.0, flaps: 0.0 };
        let mut ay = Cub::racer(start, V3::ZERO, Atmosphere::Temperate);
        let mut max_beta = 0.0f64;
        let mut min_yaw_rate = 0.0f64;
        for _ in 0..90 {
            ay.step(&Hands { roll: 0.6, throttle: ay.throttle, ..Default::default() }, |_| V3::ZERO, &water);
            max_beta = max_beta.max(ay.beta());
            min_yaw_rate = min_yaw_rate.min(ay.rates.z);
        }
        assert!(min_yaw_rate < deg(-0.5) || max_beta > deg(1.0), "expected adverse yaw on right roll: min_r={:.2} deg/s, max_beta={:.2} deg", to_deg(min_yaw_rate), to_deg(max_beta));

        // Torque + slipstream: slamming from idle to full throttle at 60 kt rolls left and yaws left!
        let mut tq = Cub::racer(Start { speed: 35.0, ..start }, V3::ZERO, Atmosphere::Temperate);
        tq.rudder_trim = 0.0;
        for _ in 0..120 {
            tq.step(&Hands { throttle: 1.0, ..Default::default() }, |_| V3::ZERO, &water);
        }
        let (hdg, _, bank) = tq.att.heading_pitch_bank();
        assert!(bank < deg(-2.0), "full throttle torque should roll left, got {:.1} deg", to_deg(bank));
        assert!(guns_core::math::wrap_pi(hdg) < deg(-1.0), "full throttle slipstream/P-factor should yaw left, got {:.1} deg", to_deg(guns_core::math::wrap_pi(hdg)));
    }
}
