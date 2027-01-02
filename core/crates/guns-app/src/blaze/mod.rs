//! Something burns somewhere in the country, and this is that fire with everything that is poured on it.
//!
//! The fire and the water themselves are [`guns_render::guns_life::fire`]. Here is where it burns, when it is over and what
//! came of it: the same for whoever fights it from the road ([`engine`]), with drones ([`drones`]) or from the air
//! ([`air`]), so that two people can fight the same one in two ways.

pub mod air;
pub mod drones;
pub mod engine;

use crate::land::Land;
use guns_core::{DT, V3, v3};
use guns_render::guns_life::fire::{Air, Fire, House, Spray, Tuning};

/// Where something can burn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// An old shed on open ground beside a road on the south side of town, near where a drive begins.
    Shed,
}

/// The shed's middle, which way its long side runs, and how long, wide and high it is, metres.
const SHED: ([f64; 2], f64, [f64; 3]) = ([-36_705.0, -25_576.2], -0.173, [11.0, 7.0, 5.2]);
/// It burns this long before anybody is called, ticks.
const SMELT: u32 = 20 * 120;
/// Seconds without anything that could flare up again before it counts as out.
const OUT: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// It is out, and this share of what stood there is still there.
    Saved(f64),
    /// There was nothing left to save.
    Lost,
}

#[derive(Clone)]
pub struct Blaze {
    pub site: Site,
    pub fire: Fire,
    pub spray: Spray,
}

impl Blaze {
    /// A fire that somebody has just noticed.
    pub fn begin(site: Site, seed: u32, land: &dyn Land, air: Air, tuning: Tuning) -> Blaze {
        let Site::Shed = site;
        let (at, heading, [length, width, height]) = SHED;
        let mut fire = Fire::new(seed, air, tuning);
        let house = House { at: v3(at[0], land.height(at[0], at[1]), at[1]), heading, length, width, height };
        fire.house(house);
        fire.ignite(house.place(length * 0.5, 0.0, 0.5), 1.2);
        let mut blaze = Blaze { site, fire, spray: Spray::new(seed) };
        for _ in 0..SMELT { blaze.step(land); }
        blaze
    }

    /// The middle of it, on the ground.
    pub fn middle(&self) -> V3 {
        self.fire.houses().first().map_or(V3::ZERO, |h| h.at)
    }

    /// One tick: what is in the air flies on and lands, and then it burns.
    pub fn step(&mut self, land: &dyn Land) {
        self.spray.step(&mut self.fire, |e, n| land.height(e, n));
        self.fire.step();
    }

    /// Seconds since somebody noticed it.
    pub fn going(&self) -> f64 {
        f64::from(u32::try_from(self.fire.age()).unwrap_or(u32::MAX).saturating_sub(SMELT)) * DT
    }

    pub fn outcome(&self) -> Option<Outcome> {
        let lost = self.fire.lost();
        if lost > 0.9 { return Some(Outcome::Lost); }
        (self.fire.quiet() > OUT).then_some(Outcome::Saved(1.0 - lost))
    }
}

#[cfg(test)]
mod tests;
