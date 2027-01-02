//! The game as a player meets it, with no idea what machine it is on. A shell reports time, size and
//! controls; this decides what they mean and what the picture shows.
//!
//! [`App`] is the game and [`Screen`] is somewhere to draw it. Tools draw an [`App`] with no screen.
#![forbid(unsafe_code)]

mod app;
mod assets;
pub mod back;
pub mod blaze;
pub mod bush;
mod body;
mod camera;
#[allow(clippy::disallowed_methods)] // it only draws
mod choose;
pub mod career;
pub mod circuit;
mod clock;
pub mod comfort;
pub mod couch;
mod craft;
pub mod crew;
mod demo;
#[allow(clippy::disallowed_methods)] // it only draws
mod desk;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod diagram;
pub mod duel;
pub mod dogfight;
pub mod flight;
pub mod foot;
#[allow(clippy::disallowed_methods)] // it only draws
mod gaze;
mod glass;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod front;
mod ground_marks;
pub mod hands;
mod head_pose;
pub mod helo;
pub mod helo_guest;
pub mod helo_hands;
pub mod helo_play;
mod storm;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod helo_view;
pub mod help;
pub mod home;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod hud;
pub mod sheet;
pub mod words;
pub mod inbox;
#[cfg(not(target_arch = "wasm32"))]
mod journey;
pub mod land;
mod menu;
pub mod mine;
#[cfg(not(target_arch = "wasm32"))]
pub mod lunar;
pub mod mission;
pub mod nordo;
mod opening;
pub mod own;
pub mod tow;
pub mod wheels;
mod pace;
pub mod pads;
pub mod pair;
pub mod props;
pub mod quad;
pub mod course;
pub mod race;
pub mod raid;
pub mod rally;
pub mod radio;
pub mod remote;
pub mod remote_art;
pub mod runway;
mod safety;
mod screen;
pub mod shape;
pub mod scene;
pub mod scripted;
/// The game on foot in the hangar: only where there is no page to fill first.
#[cfg(not(target_arch = "wasm32"))]
pub mod shootout;
mod settings;
mod struggle;
pub mod startup;
pub mod taxi;
mod sound;
pub mod teach;
pub mod thumb;
pub mod tilt;
mod timing;
pub mod observation;
pub mod when;
pub mod tower;
pub mod wing;

pub use app::{App, Exposing, Feedback, SKY, Told, Way, weather};
pub use choose::Group;
pub use guns_audio;
pub use assets::{Assets, FILES, RUNWAY_LAMPS, World, load_heavies_from};
#[cfg(not(target_arch = "wasm32"))]
pub use assets::load_heavies;
pub use craft::{Craft, CraftAssets};
pub use glass::{Buttons, Glass};
pub use land::{Floor, Land, Plain, Terrain, Watered, runways};
#[cfg(not(target_arch = "wasm32"))]
pub use journey::Traveller;
pub use menu::{Go, Page};
pub use settings::Settings;
pub use screen::{Outcome, Screen, develop_one, png};
