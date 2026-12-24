//! Shared vocabulary of the Guns Only core. No crate below the platform shells knows about
//! windows, files, clocks or devices; they meet through the types here.
#![forbid(unsafe_code)]

pub mod frame;
pub mod input;
pub mod math;
pub mod rng;
pub mod units;

pub use frame::{Event, EventKind, Frame, JetFrame, JetId, JetKind, Livery, Side};
pub use input::{Controls, Device, DeviceInput, HANDS, Held, UNSURE, button, key};
pub use math::{Quat, V3, v3};
pub use rng::Rng;

/// The simulation advances in steps of exactly this length, whatever the display does.
pub const TICK_HZ: u32 = 120;
pub const DT: f64 = 1.0 / TICK_HZ as f64;
