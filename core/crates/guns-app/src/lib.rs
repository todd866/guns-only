//! The game as a player meets it, with no idea what machine it is on. A shell reports time, size and
//! controls; this decides what they mean and what the picture shows.
//!
//! [`App`] is the game and [`Screen`] is somewhere to draw it. Tools draw an [`App`] with no screen.
#![forbid(unsafe_code)]

mod app;
mod assets;
mod camera;
pub mod circuit;
mod clock;
mod demo;
pub mod flight;
#[allow(clippy::disallowed_methods)] // it only draws
mod glass;
mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
mod hud;
mod land;
mod menu;
mod pace;
pub mod runway;
mod safety;
mod screen;
mod settings;
mod sound;
pub mod thumb;
mod timing;

pub use app::{App, Feedback, SKY, weather};
pub use guns_audio;
pub use assets::{Assets, FILES, RUNWAY_LAMPS};
pub use glass::{Buttons, Glass};
pub use land::{Floor, Land, Plain, Terrain, runways};
pub use menu::Page;
pub use screen::{Outcome, Screen};
