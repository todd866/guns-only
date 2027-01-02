//! The land itself: the terrain pack, and the height and slope of the ground anywhere in it.
//!
//! The simulation and the picture both read this, so a wheel touches the ground exactly where the
//! ground is drawn. Heights include the tops of the trees: over a wood, the ground is the canopy.
#![forbid(unsafe_code)]

mod ground;
pub mod access;
pub mod bars;
pub mod base;
pub mod derby;
pub mod maps;
pub mod pack;
pub mod roads;
pub mod shoulder;
pub mod gravel;
pub mod water;
mod noise;
pub mod towns;
pub mod work;

pub use ground::Ground;
pub use maps::{Map, Pad, Paving, Runway};
pub use pack::{Layer, Pack, PackError};

/// The finest grid: nodes to a side, metres between them, and metres from the middle to the edge.
pub const NEAR_NODES: usize = 4096;
pub const NEAR_SPACING: f64 = 30.0;
pub const NEAR_HALF: f64 = 61_440.0;
/// The coarse grid that carries the land on to the horizon.
pub const FAR_NODES: usize = 1024;
pub const FAR_SPACING: f64 = 480.0;
pub const FAR_HALF: f64 = 245_760.0;

/// The runway of the first map, which is invented. Its land is level in the height data. Every runway of every map
/// is in [`maps`].
pub mod runway {
    /// East, height and north of the landing threshold on the centre line, metres.
    pub const THRESHOLD: guns_core::V3 = guns_core::v3(33_000.0, 335.8, 29_700.0);
    pub const HEADING_DEG: f64 = 340.0;
    pub const LENGTH: f64 = 2_800.0;
    pub const WIDTH: f64 = 45.0;
}
