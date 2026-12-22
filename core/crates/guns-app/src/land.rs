//! The ground as the flight sees it.

use crate::runway::Runway;
use crate::taxi::{Path, Ways};
use guns_core::units::FT;
use guns_render::guns_world::{Map, maps};
use std::sync::{Arc, OnceLock};

/// Whatever lies below: heights in metres above sea level, at a place given east and north.
pub trait Land {
    fn height(&self, east: f64, north: f64) -> f64;
    /// Nothing within `reach` metres is higher than this. Asked first, because it is cheap.
    fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64;
    /// This is the land itself, and not a rough map to be going on with.
    fn is_whole(&self) -> bool {
        true
    }
    /// Where to land, if there is anywhere.
    fn runway(&self) -> Option<Runway> {
        None
    }
    /// Which country it is.
    fn map(&self) -> &'static Map {
        &maps::CANYON
    }
    /// How to drive from the ramp to the runway and back.
    fn ways(&self) -> Option<Ways> {
        None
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
        let home = self.map().home();
        Some(Runway { threshold: home.threshold, heading: home.heading(), length: home.length, width: home.width, break_left: true, circuit: 1_500.0 * FT })
    }
    fn map(&self) -> &'static Map {
        self.as_ref().map()
    }
    fn ways(&self) -> Option<Ways> {
        // The lines of the second country's field have yet to be laid out.
        if *self.map() != maps::CANYON {
            return None;
        }
        static WAYS: OnceLock<Ways> = OnceLock::new();
        let runway = self.runway()?;
        Some(WAYS.get_or_init(|| home_ways(&runway)).clone())
    }
}

/// The yellow lines of the first airfield, which pavement.wgsl paints: a taxiway beside the runway, 120 m to
/// the right of it, with a way across at each end, and the ramp half way along.
fn home_ways(runway: &Runway) -> Ways {
    let line = |places: &[(f64, f64)], on_runway: f64| {
        let corners: Vec<[f64; 2]> = places
            .iter()
            .map(|(along, right)| {
                let p = runway.point(*along, *right);
                [p.x, p.z]
            })
            .collect();
        Arc::new(Path::new(&corners, on_runway))
    };
    let far = runway.length - 12.0;
    Ways {
        out: line(&[(720.0, 215.0), (720.0, 120.0), (12.0, 120.0), (12.0, 0.0), (90.0, 0.0)], 0.0),
        back: line(&[(100.0, 0.0), (far, 0.0), (far, 120.0), (720.0, 120.0), (720.0, 215.0)], far - 100.0),
    }
}

/// A rough map of how high the ground may be, for the first minute of a visit to the web page, before
/// the land itself has come. It is never lower than the land, so nothing is hit that cannot be seen.
pub struct Floor {
    heights: Vec<u8>,
    map: &'static Map,
}

impl Floor {
    pub const SIDE: usize = 256;
    const SPACING: f64 = 480.0;
    const HALF: f64 = 61_440.0;

    /// The file made by apps/web/pack.py: the highest land within one cell of each node, south row first.
    pub fn read(heights: Vec<u8>, map: &'static Map) -> Option<Floor> {
        (heights.len() == Self::SIDE * Self::SIDE).then_some(Floor { heights, map })
    }
}

impl Land for Floor {
    fn is_whole(&self) -> bool {
        false
    }
    fn height(&self, east: f64, north: f64) -> f64 {
        let place = |v: f64| ((v + Self::HALF) / Self::SPACING).clamp(0.0, Self::SIDE as f64 - 1.001);
        let (x, y) = (place(east), place(north));
        let (i, j) = (x as usize, y as usize);
        let at = |i: usize, j: usize| self.heights[j * Self::SIDE + i] as f64 * self.map.floor_step;
        let (u, v) = (x - i as f64, y - j as f64);
        (at(i, j) * (1.0 - u) + at(i + 1, j) * u) * (1.0 - v) + (at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u) * v
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        255.0 * self.map.floor_step
    }
    fn map(&self) -> &'static Map {
        self.map
    }
}
