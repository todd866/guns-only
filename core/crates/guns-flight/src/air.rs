//! Air: its density with height, the wind, and what an airspeed indicator makes of it.

use guns_core::math::{G0, exp, lerp, ln, pow};
use guns_core::{V3, v3};

pub const SEA_LEVEL_DENSITY: f64 = 1.2250;
/// Rounded as the reference flights have it. Displays use `guns_core::units`.
pub const KT_PER_MPS: f64 = 1.94384;
const GAS: f64 = 287.05287;
const GAMMA: f64 = 1.4;
const SEA_LEVEL_PRESSURE: f64 = 101_325.0;
const SEA_LEVEL_SOUND: f64 = 340.294;

#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub temperature: f64,
    pub pressure: f64,
    pub density: f64,
    /// Speed of sound.
    pub sound: f64,
}

impl Air {
    fn new(temperature: f64, pressure: f64) -> Air {
        let sound = (GAMMA * GAS * temperature).sqrt();
        Air { temperature, pressure, density: pressure / (GAS * temperature), sound }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Atmosphere {
    /// The US standard atmosphere of 1976.
    #[default]
    Standard,
    /// The warm day over the game's landscape. Invented weather.
    Temperate,
}

impl Atmosphere {
    pub fn at(self, height: f64) -> Air {
        match self {
            Atmosphere::Standard => standard(height),
            Atmosphere::Temperate => temperate(height),
        }
    }
}

/// Height in the constant-gravity sense, temperature and pressure at the foot of each layer, and how
/// temperature changes above it.
const LAYERS: [(f64, f64, f64, f64); 7] = [
    (0.0, 288.15, 101325.0, -0.0065),
    (11_000.0, 216.65, 22632.06, 0.0),
    (20_000.0, 216.65, 5474.889, 0.0010),
    (32_000.0, 228.65, 868.0187, 0.0028),
    (47_000.0, 270.65, 110.9063, 0.0),
    (51_000.0, 270.65, 66.93887, -0.0028),
    (71_000.0, 214.65, 3.956420, -0.0020),
];

fn standard(height: f64) -> Air {
    const EARTH: f64 = 6_356_766.0;
    let h = EARTH * height / (EARTH + height);
    let (base, t0, p0, lapse) = LAYERS.into_iter().rev().find(|l| h >= l.0).unwrap_or(LAYERS[0]);
    let t = t0 + lapse * (h - base);
    let p = if lapse == 0.0 { p0 * exp(-G0 * (h - base) / (GAS * t0)) } else { p0 * pow(t0 / t, G0 / (GAS * lapse)) };
    Air::new(t, p)
}

/// Height and temperature, straight lines between.
const SOUNDING: [(f64, f64); 6] =
    [(-1_000.0, 297.8), (0.0, 291.4), (3_000.0, 271.2), (10_000.0, 224.2), (20_000.0, 216.6), (32_000.0, 228.2)];

fn temperate(height: f64) -> Air {
    const SEA_LEVEL: f64 = 100_920.0;
    let top = SOUNDING[SOUNDING.len() - 1].0;
    let z = height.min(top);
    // Pressure falls by exactly the weight of the air passed on the way up from sea level.
    let mut weight = 0.0;
    let mut t = SOUNDING[1].1;
    if z < 0.0 {
        let (low, sea) = (SOUNDING[0], SOUNDING[1]);
        t = lerp(low.1, sea.1, (z - low.0) / (sea.0 - low.0));
        weight = -inverse_temperature(z, t, sea.0, sea.1);
    }
    for w in SOUNDING[1..].windows(2) {
        let ((z0, t0), (z1, t1)) = (w[0], w[1]);
        if z <= z0 {
            break;
        }
        let end = z.min(z1);
        t = t0 + (t1 - t0) * ((end - z0) / (z1 - z0));
        weight += inverse_temperature(z0, t0, end, t);
    }
    let here = Air::new(t, SEA_LEVEL * exp(-G0 / GAS * weight));
    if height <= top {
        return here;
    }
    // Above the sounding, the standard day scaled to meet it.
    let (at_top, now) = (standard(top), standard(height));
    Air::new(now.temperature * (here.temperature / at_top.temperature), now.pressure * (here.pressure / at_top.pressure))
}

/// The integral of dz/T between two heights with temperature changing evenly between them.
fn inverse_temperature(z0: f64, t0: f64, z1: f64, t1: f64) -> f64 {
    let (dz, dt) = (z1 - z0, t1 - t0);
    if dt.abs() <= 1e-12 * t0.max(t1) { dz / t0 } else { dz * ln(t1 / t0) / dt }
}

/// Pressure rise in a pitot tube over the still air's, as a share of the still air's.
fn impact_ratio(mach: f64) -> f64 {
    let mm = mach * mach;
    if mach <= 1.0 {
        return pow(1.0 + 0.2 * mm, 3.5) - 1.0;
    }
    // Behind the shock in front of the tube (Rayleigh).
    let first = (GAMMA + 1.0) * (GAMMA + 1.0) * mm / (4.0 * GAMMA * mm - 2.0 * (GAMMA - 1.0));
    let second = (1.0 - GAMMA + 2.0 * GAMMA * mm) / (GAMMA + 1.0);
    pow(first, 3.5) * second - 1.0
}

/// Calibrated airspeed, m/s: what the pilot reads, from the true airspeed.
pub fn calibrated(tas: f64, air: &Air) -> f64 {
    let ratio = air.pressure * impact_ratio(tas / air.sound) / SEA_LEVEL_PRESSURE;
    let mach = if ratio <= impact_ratio(1.0) {
        (5.0 * (pow(ratio + 1.0, 1.0 / 3.5) - 1.0)).sqrt()
    } else {
        // No closed form. Halving 1..8 fifty-five times leaves less than one rounding error.
        let (mut low, mut high) = (1.0, 8.0);
        for _ in 0..55 {
            let middle = 0.5 * (low + high);
            if impact_ratio(middle) < ratio { low = middle } else { high = middle }
        }
        0.5 * (low + high)
    };
    mach * SEA_LEVEL_SOUND
}

/// The wind over the game's landscape, stronger with height. It blows from the south-west.
pub fn steady_wind(at: V3) -> V3 {
    const LEVELS: [(f64, V3); 4] = [
        (-1_000.0, v3(3.0, 0.0, 2.0)),
        (4_000.0, v3(12.0, 0.0, 6.0)),
        (12_000.0, v3(24.0, 0.0, 12.0)),
        (32_000.0, v3(24.0 * 1.35, 0.0, 12.0 * 1.35)),
    ];
    if at.y <= LEVELS[0].0 {
        return LEVELS[0].1;
    }
    for w in LEVELS.windows(2) {
        if at.y < w[1].0 {
            return w[0].1.lerp(w[1].1, (at.y - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    LEVELS[3].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_of_the_standard_day() {
        for (height, t, p) in [(0.0, 288.15, 101325.0), (5000.0, 255.676, 54048.3), (15000.0, 216.65, 12111.8)] {
            let a = Atmosphere::Standard.at(height);
            assert!((a.temperature - t).abs() < 0.01 && (a.pressure / p - 1.0).abs() < 1e-4, "{height} {a:?}");
        }
    }

    #[test]
    fn no_steps_between_layers() {
        for day in [Atmosphere::Standard, Atmosphere::Temperate] {
            for height in [-1000.0, 0.0, 3000.0, 10_000.0, 11_019.0, 20_000.0, 32_000.0] {
                let (a, b) = (day.at(height - 0.01), day.at(height + 0.01));
                assert!((a.density / b.density - 1.0).abs() < 1e-5, "{day:?} {height}");
            }
        }
    }

    #[test]
    fn calibrated_equals_true_at_sea_level_on_a_standard_day() {
        let air = Atmosphere::Standard.at(0.0);
        for v in [60.0, 200.0, 339.0, 345.0, 600.0] {
            assert!((calibrated(v, &air) - v).abs() < 0.01, "{v}");
        }
    }
}
