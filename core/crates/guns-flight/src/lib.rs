//! How the jet flies: an F-15EX, and before it an F-22.
//!
//! This is the flight model of the browser game, carried over exactly: `tests/reference.rs` replays
//! flights recorded from it. [`Handling::Corrected`] is a second set of laws that puts right what a
//! pilot would notice first. The player can change between the two in flight.
//!
//! [`helo`] is a helicopter, built separately from its rotor blades up. [`trainer`] is a small two-seat jet from the
//! years before computers flew, built from published wind-tunnel tests: its stick moves its tail, and nothing else does.
//! [`car`] stays on the ground, and [`quad`] has four propellers and weighs less than a pound.
//!
//! Every aerodynamic number of the jet is a surrogate chosen to behave like the public aircraft. None is
//! manufacturer data.
#![forbid(unsafe_code)]

mod air;
pub mod car;
pub mod snow;
pub mod cub;
mod curves;
pub mod f16;
pub mod f22;
mod forces;
pub mod frame;
mod gear;
pub mod helo;
mod jet;
mod pilot;
pub mod quad;
pub mod scooper;
pub mod trainer;
mod wake;

pub use air::{Air, Atmosphere, calibrated, steady_wind};
pub use curves::Handling;
pub use forces::{Command, Roll};
pub use gear::Gear;
pub use jet::{Jet, Start, Worn, Wounds};
pub use pilot::{Pilot, Power, Stick, corner_speed, lever_rate};
pub use wake::{Outside, Wake};
