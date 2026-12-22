//! Life under the jet: cars and their dust, birds, farms, animals, boats.
//!
//! Where everything is follows from a seed and the time of the flight, so a replay, a ghost and a
//! photograph all show the same. Only how things take fright depends on more, and that follows from
//! the path the jet flew. Nothing here can be hit or hurt.
#![forbid(unsafe_code)]

mod birds;
mod chance;
pub mod country;
mod dust;
mod ears;
pub mod fields;
mod life;
pub mod picture;
pub mod route;
mod traffic;

pub use country::{Country, Cover};
pub use life::{Happening, Life, What};
pub use picture::{Body, Picture, Puff, Shape, Sight};
