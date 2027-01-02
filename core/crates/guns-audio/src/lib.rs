//! What there is to hear: the jet from inside and out, and the places of the story.
//!
//! The game fills in a [`Heard`] for each picture and puts it on a [`Board`], which the audio thread reads
//! whenever the machine wants more sound. [`Synth::render`] never allocates, locks or waits, takes any
//! number of samples at a time, and gives the same samples for the same story on every machine.
//!
//! The base is real: a few seconds each of public recordings in a [`Bank`], woven into textures that never
//! repeat. What has to follow the controls at once is made on the spot and laid over them. Until the
//! recordings have come, that is all there is.
//!
//! Between the world and the listener come distance, a canopy, and whatever he is [`Wearing`].
//!
//! Nobody aboard hears a sonic boom, and neither does a camera flying along with the jet, so there is none.
//! The numbers behind the engines' pitch are an estimate for a fan of this size; the real ones are not
//! published.
#![forbid(unsafe_code)]

pub mod anthem;
mod away;
pub mod bank;
mod cockpit;
mod dial;
mod dsp;
mod ear;
mod heard;
mod helo;
mod limit;
mod motor;
pub mod measure;
mod outside;
mod place;
mod pod;
mod prop;
mod quad;
mod radio;
mod reflection;
mod room;
mod siren;
mod snow;
mod strike;
mod synth;
mod tone;

pub use bank::Bank;
pub use ear::Wearing;
pub use heard::{Board, Cue, Heard};
pub use place::Place;
pub use snow::{ROLLER_INTERVAL, tower_approach};
pub use synth::Synth;
