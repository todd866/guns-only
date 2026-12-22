//! The ground as the flight sees it.

/// Whatever lies below: heights in metres above sea level, at a place given east and north.
pub trait Land {
    fn height(&self, east: f64, north: f64) -> f64;
    /// Nothing within `reach` metres is higher than this. Asked first, because it is cheap.
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64;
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
}
