//! The ground as the flight sees it.

use crate::runway::Runway;
use guns_core::units::{FT, deg};
use guns_render::guns_life::Country;
use guns_render::guns_world::runway as home;

/// Whatever lies below: heights in metres above sea level, at a place given east and north.
pub trait Land {
    fn height(&self, east: f64, north: f64) -> f64;
    /// Nothing within `reach` metres is higher than this. Asked first, because it is cheap.
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64;
    /// A lake or a river.
    fn wet(&self, _east: f64, _north: f64) -> bool {
        false
    }
    /// Where to land, if there is anywhere.
    fn runway(&self) -> Option<Runway> {
        None
    }
}

/// Land that knows its lakes and rivers, from the same map that colours them.
pub struct Watered<'a> {
    pub land: &'a dyn Land,
    pub country: Option<&'a dyn Country>,
}

impl Land for Watered<'_> {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.land.height(east, north)
    }
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        self.land.ceiling(east, north, reach)
    }
    fn wet(&self, east: f64, north: f64) -> bool {
        self.country.is_some_and(|c| c.cover(east, north).water > 0.5)
    }
    fn runway(&self) -> Option<Runway> {
        self.land.runway()
    }
}

/// A plain at sea level, for tests.
pub struct Plain;

impl Land for Plain {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
}

impl Land for std::sync::Arc<guns_render::guns_world::Ground> {
    fn height(&self, east: f64, north: f64) -> f64 {
        self.as_ref().height(east, north)
    }
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 {
        self.as_ref().ceiling(east, north, reach)
    }
    fn runway(&self) -> Option<Runway> {
        Some(Runway {
            threshold: home::THRESHOLD,
            heading: deg(home::HEADING_DEG),
            length: home::LENGTH,
            width: home::WIDTH,
            break_left: true,
            circuit: 1_500.0 * FT,
        })
    }
}

/// A rough map of how high the ground may be, for the first minute of a visit to the web page, before
/// the land itself has come. It is never lower than the land, so nothing is hit that cannot be seen.
pub struct Floor {
    heights: Vec<u8>,
}

impl Floor {
    pub const SIDE: usize = 256;
    const SPACING: f64 = 480.0;
    const HALF: f64 = 61_440.0;
    /// Metres in one step of a height.
    pub const STEP: f64 = 9.0;

    /// The file made by apps/web/pack.py: the highest land within one cell of each node, south row first.
    pub fn read(heights: Vec<u8>) -> Option<Floor> {
        (heights.len() == Self::SIDE * Self::SIDE).then_some(Floor { heights })
    }
}

impl Land for Floor {
    fn height(&self, east: f64, north: f64) -> f64 {
        let place = |v: f64| ((v + Self::HALF) / Self::SPACING).clamp(0.0, Self::SIDE as f64 - 1.001);
        let (x, y) = (place(east), place(north));
        let (i, j) = (x as usize, y as usize);
        let at = |i: usize, j: usize| self.heights[j * Self::SIDE + i] as f64 * Self::STEP;
        let (u, v) = (x - i as f64, y - j as f64);
        (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v) + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        255.0 * Self::STEP
    }
}
