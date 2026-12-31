//! What life needs to know of the land it lives on. Any map that can answer this can be lived in.

/// Shares of the ground at one spot, 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cover {
    pub forest: f64,
    pub field: f64,
    pub water: f64,
    pub gravel: f64,
}

pub trait Country: Send + Sync {
    /// Metres above sea level, at a place given east and north.
    fn height(&self, east: f64, north: f64) -> f64;
    fn cover(&self, east: f64, north: f64) -> Cover;

    /// Local fraction of the season's snow cover. Uniform on single-climate maps.
    fn winter_fraction(&self, _east: f64, _north: f64) -> f64 { 1.0 }

    /// Metres of climb for each metre along the ground, whichever way is steepest.
    fn steepness(&self, east: f64, north: f64) -> f64 {
        const STEP: f64 = 15.0;
        let across = |e: f64, n: f64| (self.height(east + e, north + n) - self.height(east - e, north - n)) / (2.0 * STEP);
        let (x, z) = (across(STEP, 0.0), across(0.0, STEP));
        (x * x + z * z).sqrt()
    }
}

/// Dry fields at one height, for tests.
pub struct Prairie;

impl Country for Prairie {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn cover(&self, _: f64, _: f64) -> Cover {
        Cover { field: 1.0, ..Default::default() }
    }
}
