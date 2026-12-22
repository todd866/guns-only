//! Hay that has been cut and left in rows to dry, and a jet.
//!
//! How much of it goes, and from how high a pass, is the story's choice and not a measurement.

use crate::chance::many;
use crate::country::Country;
use crate::picture::{PUFFS, Puff, Sight};
use guns_core::math::{cos, exp, sin, smoothstep};
use guns_core::{V3, v3};

/// A field of it.
#[derive(Clone, Copy, Debug)]
pub struct Hay {
    pub at: V3,
    /// The way the rows lie, and half its length along them and across, metres.
    pub heading: f64,
    pub half: [f64; 2],
    /// When a jet blew it about, the way it went, and how hard, 0..1.
    pub blown: Option<(f64, V3, f64)>,
}

/// A jet this near, metres, is too near for hay.
const REACH: f64 = 620.0;
const LASTS: f64 = 9.0;
/// Wisps in the air at once.
pub const COST: usize = 260;

impl Hay {
    pub fn new(at: [f64; 2], heading: f64, half: [f64; 2], land: &dyn Country) -> Hay {
        Hay { at: v3(at[0], land.height(at[0], at[1]), at[1]), heading, half, blown: None }
    }

    /// Whether the jet has just now blown it about.
    pub fn feel(&mut self, time: f64, jet: V3, vel: V3) -> bool {
        let to = jet - self.at;
        // Behind the jet, which is where the air is.
        if self.blown.is_some() || to.length() > REACH || to.dot(vel) < 0.0 {
            return false;
        }
        self.blown = Some((time, vel.flat().unit_or(V3::FORWARD), 1.0 - 0.6 * to.length() / REACH));
        true
    }

    pub fn raise(&self, time: f64, wind: V3, land: &dyn Country, sight: &Sight, out: &mut Vec<Puff>) {
        let Some((when, way, hard)) = self.blown else { return };
        let since = time - when;
        if !(0.0..LASTS + 2.0).contains(&since) || !sight.holds(self.at, self.half[0] + self.half[1] + 40.0) {
            return;
        }
        let (s, c) = (sin(self.heading), cos(self.heading));
        for k in 0..COST as u64 {
            let bits = many(k * 77 + 5);
            let pick = |what: u32| (bits >> (8 * what) & 0xff) as f64 * (1.0 / 255.0);
            let (along, across) = ((pick(0) * 2.0 - 1.0) * self.half[0], (pick(1) * 2.0 - 1.0) * self.half[1]);
            let from = v3(self.at.x + s * along + c * across, 0.0, self.at.z + c * along - s * across);
            // It runs down the field behind the jet.
            let age = since - 0.4 - ((from - self.at.flat()).dot(way) + self.half[0]) / 220.0 - 0.5 * pick(2);
            if age <= 0.0 || age > LASTS || out.len() == PUFFS {
                continue;
            }
            let up = (26.0 * hard * (0.3 + pick(3))) * (1.0 - exp(-age / 0.9)) * (1.0 - smoothstep(age, 2.0, LASTS));
            let at = from + way * (26.0 * hard * (1.0 - exp(-age / 1.4)) * (0.4 + pick(4))) + wind * (age * 0.8);
            let radius = (1.6 + 3.8 * (1.0 - exp(-age / 1.5))) * (0.6 + 0.9 * pick(5));
            let thick = 0.62 * hard * smoothstep(age, 0.0, 0.25) * (1.0 - smoothstep(age, LASTS * 0.35, LASTS));
            let at = v3(at.x, land.height(at.x, at.z) + up + 0.4 * radius, at.z);
            out.push(Puff { at, radius: radius as f32, thick: thick as f32, color: [0.86, 0.78, 0.50], above: (up + 0.4 * radius) as f32, seed: pick(6) as f32, age: age as f32, lies: way.heading() as f32 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::country::Prairie;

    #[test]
    fn it_goes_once_and_after_the_jet_has_passed() {
        let mut hay = Hay::new([0.0, 0.0], 0.0, [180.0, 170.0], &Prairie);
        let vel = V3::FORWARD * 216.0;
        let gone: Vec<f64> = (0..600).map(|k| f64::from(k) / 60.0).filter(|t| hay.feel(*t, v3(120.0, 250.0, -1_000.0 + 216.0 * t), vel)).collect();
        assert_eq!(gone.len(), 1);
        assert!((4.6..4.7).contains(&gone[0]), "{gone:?}");
        let mut out = Vec::new();
        hay.raise(gone[0] + 2.0, V3::ZERO, &Prairie, &Sight::all_round(v3(0.0, 100.0, -300.0)), &mut out);
        assert!(out.len() > 60 && out.iter().all(|p| p.at.y > 0.0), "{}", out.len());
        let mut high = Hay::new([0.0, 0.0], 0.0, [180.0, 170.0], &Prairie);
        assert!(!high.feel(0.0, v3(0.0, 900.0, 10.0), vel));
    }
}
