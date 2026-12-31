//! The dogfight: one aircraft against another with the gun. The parts are kept apart, so that each is of use on its own:
//!
//! - [`gun`]: rounds that fly, where they go if fired now, and what they strike. It knows nothing of aircraft.
//! - [`hurt`]: what a strike does to an aircraft, by where it lands.
//! - [`foe`]: the other one: as good as a level says, and with the same gun.
//! - [`smoke`]: the flash, the smoke and the fire of it, which are only a picture.
//! - [`fight`]: all of them together, one fight after another.
//!
//! `fight::Fight` is the game's standard mode. The fight with a camera is another thing, a practice: see [`crate::duel`].

pub mod fight;
pub mod foe;
pub mod gun;
pub mod hurt;
#[allow(clippy::disallowed_methods)] // it only draws
pub(crate) mod page;
pub mod smoke;
pub mod out;
pub mod site;

pub use fight::{Fight, Phase};
