//! Life under the jet: cars and their dust, birds, farms, animals, boats.
//!
//! Where everything is follows from a seed and the time of the flight, so a replay, a ghost and a
//! photograph all show the same. Only how things take fright depends on more, and that follows from
//! the path the jet flew. Nothing here can be hit or hurt.
#![forbid(unsafe_code)]

mod airway;
mod asks;
mod birds;
mod chance;
pub mod country;
mod dust;
mod ears;
pub mod fields;
pub mod fire;
mod folk;
mod hay;
mod herds;
pub mod leap;
mod life;
pub mod picture;
pub mod route;
pub mod rough;
mod sky;
mod smoke;
pub mod streets;
pub mod traffic;
mod townsfolk;
mod trips;
mod water;

pub use asks::{Ask, Home};
pub use country::{Country, Cover};
pub use folk::Temper;
pub use life::{Happening, Life, What};
pub use picture::{Body, Picture, Puff, Shape, Sight, TrafficMotion, Wake};
pub use sky::Sky;
pub use townsfolk::spectator;
