//! Missions: a start in the air, something somebody wants, what people say about it, and a plain record
//! of what happened, for whatever comes next to use.
//!
//! [`list`] is the missions as data, words.txt is all the words, and [`Run`] is one going on.

pub mod camera_work;
pub mod judge;
pub mod list;
pub mod figure;
pub mod flypast;
#[allow(clippy::disallowed_methods)] // it only draws
mod flypast_page;
pub mod duel;
#[allow(clippy::disallowed_methods)] // it only draws
mod duel_page;
mod held;
pub mod closed;
#[allow(clippy::disallowed_methods)] // it only draws
mod closed_page;
mod lead;
#[allow(clippy::disallowed_methods)] // it only draws
mod lead_page;
pub mod rejoin;
pub(crate) mod rejoin_page;
mod low;
#[allow(clippy::disallowed_methods)] // it only draws
mod low_page;
pub mod page;
mod photographs;
pub mod push;
#[allow(clippy::disallowed_methods)] // it only draws
mod push_page;
pub mod ride;
#[allow(clippy::disallowed_methods)] // it only draws
mod ride_page;
mod run;
mod speech;
pub mod trail;
#[allow(clippy::disallowed_methods)] // it only draws
mod trail_page;
pub mod words;

pub use closed::Closed;
pub use list::{Ask, Mission, Start, Task};
pub use duel::Duel;
pub use flypast::Flypast;
pub use lead::Lead;
pub use low::Low;
pub use photographs::{Photo, Photographs};
pub use push::Push;
pub use ride::Ride;
pub use run::{Cue, Record, Run, Stage};
pub use speech::Speech;
pub use trail::Trail;
