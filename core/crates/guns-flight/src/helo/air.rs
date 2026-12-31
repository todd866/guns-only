//! Rough air low down. Dryden spectra, with the lengths and the strengths that belong near the ground, set by the height
//! above it and by the wind at twenty feet; frozen, and carried along by that wind. What the rotor meets is the average
//! over its disc, not what one point meets.
//!
//! Strengths: a tenth of the wind at twenty feet upward, twice that along the wind and one and a half times it across, as
//! the lowest hundred metres of a neutral day's are. Lengths: upward, the height itself; along and across, shorter than on
//! the MIL-F-8785C low-altitude curves by the same factor. (judgement, from those curves and from surface-layer ratios)

use guns_core::math::{PI, TAU, cos, pow, sin, smoothstep, sq};
use guns_core::units::FT;
use guns_core::{Rng, V3};

/// Frequencies at a fixed point, rad/s: from one wave in three minutes to one a second, eighteen of them, each 1.33 times
/// the last.
const LOW: f64 = 0.035;
const WAVES: usize = 18;
/// How far off the wind each wave runs, either way, radians.
const SPREAD: f64 = 1.05;
/// How much of the rotor's radius the four outer points of the disc stand out to.
const OUTER: f64 = 0.6;
/// Rougher in the wake of something tall: the most it is multiplied by, and how far downwind that is still felt, metres.
const WAKE: f64 = 1.6;
const DOWNWIND: f64 = 60.0;
/// Recirculation near a wall: how high above the ground it matters, and the equivalent breeze its own wash makes, m/s.
const WALL_HIGH: f64 = 25.0;
const WALL_WASH: f64 = 2.8;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Wave {
    /// 0 along the wind, 1 across, 2 up.
    way: usize,
    omega: f64,
    /// Its wave number along and across the wind, and where in its cycle it began.
    along: f64,
    across: f64,
    phase: f64,
    /// The band of frequencies it stands for, rad/s.
    band: f64,
}

/// The day's roughness. Make one for a flight; it is the same again for the same wind and seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Rough {
    waves: Vec<Wave>,
    /// The wind at twenty feet, m/s, and its way.
    speed: f64,
    along: V3,
    across: V3,
    /// How much rougher it is where something tall stands upwind, 1 when nothing does.
    pub wake: f64,
    /// Recirculation near a wall or cliff face at low height, 0..1.
    pub wall: f64,
}

impl Rough {
    pub fn new(seed: u64) -> Rough {
        let mut random = Rng::stream(seed, "rough air", 0);
        let step = pow(TAU / LOW, 1.0 / (WAVES as f64 - 1.0));
        let band = step.sqrt() - 1.0 / step.sqrt();
        let mut waves = Vec::with_capacity(3 * WAVES);
        for way in 0..3 {
            for i in 0..WAVES {
                let omega = LOW * pow(step, i as f64);
                let off = SPREAD * random.signed();
                waves.push(Wave { way, omega, along: cos(off), across: sin(off), phase: TAU * random.unit(), band: omega * band });
            }
        }
        Rough { waves, speed: 0.0, along: V3::FORWARD, across: V3::RIGHT, wake: 1.0, wall: 0.0 }
    }

    /// Still air that moves only with `mean`.
    pub fn calm() -> Rough {
        Rough { waves: Vec::new(), speed: 0.0, along: V3::FORWARD, across: V3::RIGHT, wake: 1.0, wall: 0.0 }
    }

    /// The mean wind now. Its speed is the wind at twenty feet.
    pub fn blowing(&mut self, mean: V3) {
        self.speed = mean.flat().length();
        if self.speed > 0.01 {
            self.along = mean.flat().unit();
            self.across = V3::UP.cross(self.along);
        }
    }

    /// In the wake of something taller than `height`: `upwind` says whether anything stands that high within reach of the
    /// point that many metres upwind.
    pub fn waked(&mut self, upwind: impl Fn(f64) -> bool) {
        self.wake = [10.0, 25.0, 40.0, 55.0].into_iter().find(|d| upwind(*d)).map_or(1.0, |d| 1.0 + WAKE * (1.0 - (d - 10.0) / DOWNWIND));
    }

    /// Near a wall or cliff at low height, the rotor's own wash turns back into the disc. `blocked` says whether something tall
    /// stands at that offset (east, north) from the hub, metres.
    pub fn walled(&mut self, above: f64, blocked: impl Fn(f64, f64) -> bool) {
        if above >= WALL_HIGH {
            self.wall = 0.0;
            return;
        }
        let close = [(12.0, 0.0), (-12.0, 0.0), (0.0, 12.0), (0.0, -12.0)].into_iter().any(|(x, z)| blocked(x, z));
        let near = !close && [(22.0, 0.0), (-22.0, 0.0), (0.0, 22.0), (0.0, -22.0)].into_iter().any(|(x, z)| blocked(x, z));
        let low = 1.0 - smoothstep(above, 3.0, WALL_HIGH);
        self.wall = if close { low } else if near { 0.45 * low } else { 0.0 };
    }

    fn strengths(&self, above: f64) -> [f64; 3] {
        let speed = self.speed.max(self.wall * WALL_WASH);
        let feet = (above / FT).clamp(10.0, 1_000.0);
        // Near the ground the day's lowest layer is stretched along the wind; higher up it is the same every way.
        let (along, across) = (lerp_ratio(feet, 2.0, 1.0), lerp_ratio(feet, 1.5, 1.0));
        [along, across, 1.0].map(|k| k * 0.1 * speed)
    }

    fn lengths(&self, above: f64) -> [f64; 3] {
        let feet = (above / FT).clamp(10.0, 1_000.0);
        let thin = 0.177 + 0.000_823 * feet;
        [feet / pow(thin, 1.2), feet / pow(thin, 1.2), feet].map(|f| f * FT)
    }

    /// What is rough in the air at one place, world axes: nothing of the mean wind.
    pub fn gust(&self, at: V3, time: f64, above: f64) -> V3 {
        let speed = self.speed.max(self.wall * WALL_WASH);
        if self.waves.is_empty() || speed < 0.2 {
            return V3::ZERO;
        }
        let (sigma, length) = (self.strengths(above), self.lengths(above));
        let (a, b) = (at.dot(self.along), at.dot(self.across));
        let scale = self.wake + 0.5 * self.wall;
        let mut out = V3::ZERO;
        for w in &self.waves {
            let along = w.way == 0;
            let x = length[w.way] * w.omega / speed;
            let shape = if along { 1.0 / (1.0 + x * x) } else { (1.0 + 3.0 * x * x) / sq(1.0 + x * x) };
            let power = sigma[w.way] * sigma[w.way] * (if along { 2.0 } else { 1.0 }) * length[w.way] / (PI * speed) * shape;
            let amplitude = (2.0 * power * w.band).sqrt() * scale;
            // A wave is frozen and goes with the wind, so a point sees it at `omega`.
            let k = w.omega / (speed * w.along);
            let value = amplitude * cos(k * (w.along * a + w.across * b) - w.omega * time + w.phase);
            out += match w.way {
                0 => self.along * value,
                1 => self.across * value,
                _ => V3::UP * value,
            };
        }
        out
    }

}

/// What a disc meets at `hub`: its middle and four points out toward its edge, in the plane it turns in. For air that is the
/// same everywhere this is exactly that air, to the last bit.
pub fn over_disc(wind: impl Fn(V3) -> V3, hub: V3, right: V3, forward: V3, radius: f64) -> V3 {
    let middle = wind(hub);
    let out = radius * OUTER;
    let sum = [right * out, -right * out, forward * out, -forward * out].into_iter().fold(V3::ZERO, |s, p| s + (wind(hub + p) - middle));
    middle + sum * 0.2
}

/// Between a value near the ground and one a thousand feet up.
fn lerp_ratio(feet: f64, low: f64, high: f64) -> f64 {
    low + (high - low) * smoothstep(feet, 600.0, 1_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::KT;
    use guns_core::v3;

    /// One component of a wind that blows along x: along it, across it, and up.
    fn part(v: V3, way: usize) -> f64 {
        match way {
            0 => v.x,
            1 => v.z,
            _ => v.y,
        }
    }

    /// What a point sees of one component over a long time, m/s.
    fn spread(rough: &Rough, way: usize, seconds: f64) -> f64 {
        let n = 120_000;
        let (mut sum, mut square) = (0.0, 0.0);
        for i in 0..n {
            let v = part(rough.gust(V3::ZERO, i as f64 * seconds / n as f64, 3.0), way);
            sum += v;
            square += v * v;
        }
        (square / n as f64 - sq(sum / n as f64)).sqrt()
    }

    #[test]
    fn it_is_as_strong_as_the_wind_at_twenty_feet_and_no_stronger() {
        let mut rough = Rough::new(3);
        rough.blowing(v3(12.0 * KT, 0.0, 0.0));
        let wanted = rough.strengths(3.0);
        for (way, wanted) in wanted.into_iter().enumerate() {
            let got = spread(&rough, way, 600.0);
            assert!((got / wanted - 1.0).abs() < 0.2, "{way}: {got:.3} against {wanted}");
        }
        rough.blowing(V3::ZERO);
        assert_eq!(rough.gust(V3::ZERO, 1.0, 3.0), V3::ZERO, "no wind, no roughness");
    }

    #[test]
    fn it_goes_with_the_wind_and_the_disc_takes_the_average() {
        let mut rough = Rough::new(5);
        rough.blowing(v3(6.0, 0.0, 0.0));
        let a = rough.gust(V3::ZERO, 10.0, 3.0);
        let b = rough.gust(v3(6.0, 0.0, 0.0), 11.0, 3.0);
        let c = rough.gust(v3(6.0, 0.0, 0.0), 10.0, 3.0);
        assert!((a - b).length() < 0.2 * a.length().max(0.1) && (a - c).length() > 0.5 * a.length().max(0.1), "{a:?} {b:?} {c:?}");
        let steady = V3::FORWARD * 6.0;
        let flat = over_disc(|_| steady, V3::ZERO, V3::RIGHT, V3::FORWARD, 8.0);
        assert_eq!((flat.x.to_bits(), flat.y.to_bits(), flat.z.to_bits()), (steady.x.to_bits(), steady.y.to_bits(), steady.z.to_bits()));
        let same = over_disc(|p| v3(0.1 * p.x, 0.0, 0.0), V3::ZERO, V3::RIGHT, V3::FORWARD, 10.0);
        assert!((same.x - 0.0).abs() < 1e-12, "{same:?}");
    }

    #[test]
    fn a_wake_makes_it_rougher() {
        let mut rough = Rough::new(9);
        rough.blowing(v3(8.0, 0.0, 0.0));
        let calm = spread(&rough, 2, 300.0);
        rough.waked(|d| d > 30.0);
        assert!(rough.wake > 1.2 && spread(&rough, 2, 300.0) > 1.2 * calm, "{} {}", rough.wake, spread(&rough, 2, 300.0) / calm);
    }

    #[test]
    fn recirculation_by_a_wall_shakes_even_in_calm_air() {
        let mut rough = Rough::new(11);
        rough.blowing(V3::ZERO);
        rough.walled(3.0, |x, _| x > 10.0);
        assert!(rough.wall > 0.9 && spread(&rough, 2, 300.0) > 0.25);
        rough.walled(30.0, |x, _| x > 10.0);
        assert_eq!(rough.wall, 0.0);
    }
}
