//! One aircraft against another, as in training: nobody shoots, and a camera decides. The parts are kept apart, so that
//! each can be used without the rest:
//!
//! - [`Circle`]: hold something in a circle ahead of the nose for so long. It knows nothing of aircraft.
//! - [`Round`]: two of them, one circle each, and everything that ends a round.
//! - [`Mind`]: hands that fly a jet after somebody, as well as a [`Level`] says.
//! - [`Other`]: whatever is up there. [`Fighter`] is a jet with a mind; a drone or a person is another few lines.
//!
//! How to make a new one is in OPPONENTS.md beside this. `mission::duel` puts them together into something to play.

mod circle;
mod mind;
mod other;
mod round;

pub use circle::{Circle, Hold, Sight};
pub use mind::{Level, Mind, going_round_with, pull, turning_speed};
pub use other::{Bring, Fighter, Other, Place, Start};
pub use round::{End, Round, Rules};
