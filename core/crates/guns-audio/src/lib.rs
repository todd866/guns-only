//! What the jet sounds like. Everything is worked out as it plays: there are no recordings.
//!
//! The game fills in a [`Heard`] for each picture and puts it on a [`Board`], which the audio thread reads
//! whenever the machine wants more sound. [`Synth::render`] never allocates, locks or waits, takes any
//! number of samples at a time, and gives the same samples for the same story on every machine.
//!
//! Two places are heard, and they differ as they do in life:
//!
//! - **In the cockpit**, under a helmet: air rushing over the canopy and the pressurisation fans first, the
//!   engines behind as a low rumble that comes through the frame. Buffet is a shake with a rattle on it.
//! - **Outside**, beside the jet: the tearing roar of the jets, the whine of the fans from in front, and
//!   little else.
//!
//! Nobody aboard hears a sonic boom, and neither does a camera flying along with the jet, so there is none.
//! Passing the speed of sound is a short roughness in the airflow.
//!
//! The numbers behind the engines' pitch are an estimate for a fan of this size; the real ones are not
//! published.
#![forbid(unsafe_code)]

mod cockpit;
mod dsp;
mod heard;
mod limit;
pub mod measure;
mod outside;
mod strike;
mod synth;
mod tone;

pub use heard::{Board, Cue, Heard};
pub use synth::Synth;
