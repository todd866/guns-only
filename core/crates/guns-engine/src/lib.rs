//! Physically based piston-engine sound synthesis.
//!
//! Each engine is driven directly by the game's simulated vehicle physics through [`DriveState`]: crankshaft speed,
//! throttle position, signed engine load (drive torque vs engine-braking overrun), active gear, vehicle speed, and
//! listener enclosure. Nothing computed here feeds back into the vehicle simulation.
//!
//! Method credit: thermodynamic cylinder and acoustic waveguide synthesis inspired by Firing Order
//! (`https://github.com/Meenic/firing-order`, MIT License, Copyright (c) 2026 Meenic; read 25 December 2026),
//! implemented from scratch in Rust with Lean 4 passivity and firing-order proofs in `core/lean/EngineSound.lean`.
#![forbid(unsafe_code)]

pub mod cylinder;
pub mod engine;
pub mod pipe;
pub mod spec;

pub use engine::EngineSynth;
pub use spec::{CylSpec, EngineSpec, PipeSpec};

/// Which physical engine model to run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EngineId {
    /// 5.3-litre 90-degree cross-plane pushrod V8 (pickup truck).
    #[default]
    PickupV8,
}

/// Real-time vehicle physics inputs driving the engine synthesiser.
///
/// Every value comes from the simulated vehicle and gearbox; [`DriveState::sanitised`] clamps out-of-range or
/// non-finite values so the audio thread can never produce NaN or unbounded states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveState {
    /// Crankshaft speed in revolutions per minute (`0.0` when switched off).
    pub rpm: f32,
    /// Throttle opening, `0.0` (closed) .. `1.0` (wide open).
    pub throttle: f32,
    /// Signed engine load: `0.0..=1.0` under positive drive torque, `-1.0..0.0` under engine-braking overrun.
    pub load: f32,
    /// Active gear (`0` neutral / stopped, `1..=6` forward gears).
    pub gear: u8,
    /// Vehicle ground speed, m/s.
    pub speed_mps: f32,
    /// Listener enclosure: `0.0` outside, `1.0` inside cabin.
    pub cabin: f32,
}

impl DriveState {
    /// Build a [`DriveState`] from the raw numeric fields carried across `guns_audio::Heard`.
    pub fn from_heard(revs_per_sec: f32, throttle: f32, load: f32, gear: f32, speed_mps: f32, cabin: f32) -> DriveState {
        let gear_u8 = if gear.is_finite() && gear >= 0.5 { gear.clamp(0.0, 8.0) as u8 } else { 0 };
        DriveState { rpm: revs_per_sec * 60.0, throttle, load, gear: gear_u8, speed_mps, cabin }.sanitised()
    }

    /// Finite, bounded copy safe for the audio thread.
    pub fn sanitised(self) -> DriveState {
        let finite = |x: f32, lo: f32, hi: f32| if x.is_finite() { x.clamp(lo, hi) } else { 0.0 };
        DriveState {
            rpm: finite(self.rpm, 0.0, 12_000.0),
            throttle: finite(self.throttle, 0.0, 1.0),
            load: finite(self.load, -1.0, 1.0),
            gear: self.gear.min(8),
            speed_mps: finite(self.speed_mps, 0.0, 200.0),
            cabin: finite(self.cabin, 0.0, 1.0),
        }
    }

    /// True when the engine is being turned over by vehicle momentum with a closed throttle.
    pub fn is_overrun(&self, idle_rpm: f32) -> bool {
        self.throttle < 0.05 && self.load < -0.05 && self.rpm > idle_rpm * 1.15
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitised_clamps_non_finite_and_out_of_range() {
        let s = DriveState {
            rpm: f32::NAN,
            throttle: 5.0,
            load: -9.0,
            gear: 99,
            speed_mps: f32::INFINITY,
            cabin: -1.0,
        }
        .sanitised();
        assert_eq!(s.rpm, 0.0);
        assert_eq!(s.throttle, 1.0);
        assert_eq!(s.load, -1.0);
        assert_eq!(s.gear, 8);
        assert_eq!(s.speed_mps, 0.0);
        assert_eq!(s.cabin, 0.0);
    }

    #[test]
    fn overrun_triggers_only_on_closed_throttle_negative_load_above_idle() {
        let idle = DriveState { rpm: 700.0, throttle: 0.0, load: 0.08, gear: 1, speed_mps: 0.0, cabin: 0.0 };
        let pull = DriveState { rpm: 3_600.0, throttle: 1.0, load: 0.9, gear: 3, speed_mps: 24.0, cabin: 0.0 };
        let overrun = DriveState { rpm: 3_600.0, throttle: 0.0, load: -0.65, gear: 3, speed_mps: 24.0, cabin: 0.0 };
        assert!(!idle.is_overrun(690.0));
        assert!(!pull.is_overrun(690.0));
        assert!(overrun.is_overrun(690.0));
    }
}
