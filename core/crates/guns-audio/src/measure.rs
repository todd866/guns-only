//! Judges sound without playing it, for tests and tools: loudness as broadcasters measure it
//! (ITU-R BS.1770), true peaks, and levels by band. Slow and plain, and no part of the game uses it.
#![allow(clippy::disallowed_methods)]

use std::f64::consts::PI;

pub type Sound = [Vec<f32>; 2];

/// A filter of the second order.
#[derive(Clone, Copy)]
struct Section {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

enum Shape {
    Low,
    High,
    Band,
}

impl Section {
    /// After Bristow-Johnson's collection.
    fn new(shape: Shape, hz: f64, q: f64, rate: f64) -> Section {
        let w = 2.0 * PI * (hz / rate).min(0.499);
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let (b, a) = match shape {
            Shape::Low => ([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            Shape::High => ([(1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            Shape::Band => ([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
        };
        Section { b: b.map(|x| x / a[0]), a: [a[1] / a[0], a[2] / a[0]], z: [0.0; 2] }
    }

    fn run(&mut self, sound: &mut [f64]) {
        for x in sound {
            let y = self.b[0] * *x + self.z[0];
            self.z[0] = self.b[1] * *x - self.a[0] * y + self.z[1];
            self.z[1] = self.b[2] * *x - self.a[1] * y;
            *x = y;
        }
    }
}

fn through(side: &[f32], sections: &[Section]) -> Vec<f64> {
    let mut out: Vec<f64> = side.iter().map(|x| *x as f64).collect();
    for s in sections {
        let mut s = *s;
        s.run(&mut out);
    }
    out
}

/// The standard gives numbers for 48 kHz alone; these are the shapes they came from.
fn k_weighting(rate: f64) -> [Section; 2] {
    let part = |hz: f64, q: f64| {
        let k = (PI * hz / rate).tan();
        let a0 = 1.0 + k / q + k * k;
        (k, a0, [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0])
    };
    let (q, top) = (0.707_175_2, 10f64.powf(3.999_84 / 20.0));
    let (k, a0, a) = part(1_681.974_45, q);
    let bend = top.powf(0.499_666_77) * k / q;
    let shelf = [(top + bend + k * k) / a0, 2.0 * (k * k - top) / a0, (top - bend + k * k) / a0];
    let (_, _, low) = part(38.135_47, 0.500_327);
    [Section { b: shelf, a, z: [0.0; 2] }, Section { b: [1.0, -2.0, 1.0], a: low, z: [0.0; 2] }]
}

/// Loudness in LUFS, leaving out silence and quiet stretches as the standard says.
pub fn loudness(sound: &Sound, rate: f64) -> f64 {
    let sides = [0, 1].map(|i| through(&sound[i], &k_weighting(rate)));
    let block = (0.4 * rate) as usize;
    let power = |from: usize, len: usize| -> f64 {
        sides.iter().map(|s| s[from..from + len].iter().map(|x| x * x).sum::<f64>() / len as f64).sum()
    };
    let all = sound[0].len();
    if all < block {
        return level(power(0, all.max(1)));
    }
    let blocks: Vec<f64> = (0..=(all - block) / (block / 4)).map(|i| power(i * (block / 4), block)).collect();
    let mean = |over: f64| {
        let kept: Vec<f64> = blocks.iter().copied().filter(|p| level(*p) > over).collect();
        kept.iter().sum::<f64>() / kept.len().max(1) as f64
    };
    level(mean(level(mean(-70.0)) - 10.0))
}

fn level(power: f64) -> f64 {
    -0.691 + 10.0 * power.max(1e-12).log10()
}

/// What a flat television's speakers leave of it. A guess at an ordinary set, from the audio notes: nothing
/// much below 150 Hz.
pub fn on_a_television(sound: &Sound, rate: f64) -> Sound {
    let set = [
        Section::new(Shape::High, 150.0, 0.541, rate),
        Section::new(Shape::High, 150.0, 1.307, rate),
        Section::new(Shape::Low, 14_000.0, 0.707, rate),
    ];
    [0, 1].map(|i| through(&sound[i], &set).iter().map(|x| *x as f32).collect())
}

/// Highest point of the wave in dB below full scale, between the samples as well as on them.
pub fn true_peak(sound: &Sound) -> f64 {
    const REACH: isize = 12;
    let mut most = 0.0f64;
    for side in sound {
        for i in 0..side.len() as isize {
            most = most.max(side[i as usize].abs() as f64);
            // A wave rises little between samples: only near the top is it worth a look.
            let near = |k: isize| side.get((i + k).max(0) as usize).map_or(0.0, |x| x.abs() as f64);
            if near(0).max(near(1)) < 0.6 * most {
                continue;
            }
            for quarter in 1..4 {
                let t = quarter as f64 / 4.0;
                let sum: f64 = (1 - REACH..=REACH)
                    .filter_map(|k| {
                        let x = *side.get(usize::try_from(i + k).ok()?)? as f64;
                        let d = t - k as f64;
                        let window = 0.5 + 0.5 * (PI * d / (REACH as f64 + 0.5)).cos();
                        Some(x * (PI * d).sin() / (PI * d) * window)
                    })
                    .sum();
                most = most.max(sum.abs());
            }
        }
    }
    20.0 * most.max(1e-9).log10()
}

/// Middles of the bands of [`bands`].
pub const BANDS: [f64; 9] = [31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 8_000.0];

/// Level in each octave, dB below full scale.
pub fn bands(sound: &Sound, rate: f64) -> [f64; 9] {
    BANDS.map(|hz| {
        let one = Section::new(Shape::Band, hz, 1.414, rate);
        let power: f64 = sound.iter().map(|s| through(s, &[one, one]).iter().map(|x| x * x).sum::<f64>()).sum();
        10.0 * (power / (2 * sound[0].len().max(1)) as f64).max(1e-12).log10()
    })
}

/// The largest jump that a steady sound of this kind does not explain: a click. Everything below 9 kHz is
/// taken away, and what is left is compared with its own usual level over the 10 ms around.
pub fn worst_click(sound: &Sound, rate: f64) -> f64 {
    let high = [Section::new(Shape::High, 9_000.0, 0.541, rate), Section::new(Shape::High, 9_000.0, 1.307, rate)];
    let near = (0.005 * rate) as usize;
    let mut worst = 0.0f64;
    for side in sound {
        let left = through(side, &high);
        let mut sums = vec![0.0; left.len() + 1];
        for (i, x) in left.iter().enumerate() {
            sums[i + 1] = sums[i] + x * x;
        }
        // Where it begins is a jump of its own.
        for (i, x) in left.iter().enumerate().skip(near) {
            let (from, to) = (i.saturating_sub(near), (i + near).min(left.len()));
            let usual = ((sums[to] - sums[from]) / (to - from).max(1) as f64).sqrt();
            // Quieter than this it cannot be heard whatever it stands out from.
            worst = worst.max(x.abs() / usual.max(1e-4));
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, level: f64, seconds: f64) -> Sound {
        let side: Vec<f32> = (0..(48_000.0 * seconds) as usize)
            .map(|i| (level * (2.0 * PI * hz * i as f64 / 48_000.0 + 0.3).sin()) as f32)
            .collect();
        [side.clone(), side]
    }

    /// The standard's own check: 997 Hz at full scale in one channel is -3.01, so in both it is 0.
    #[test]
    fn a_full_tone_is_as_loud_as_the_standard_says() {
        let got = loudness(&tone(997.0, 1.0, 3.0), 48_000.0);
        assert!(got.abs() < 0.1, "{got}");
        let got = loudness(&tone(997.0, 0.1, 3.0), 48_000.0);
        assert!((got + 20.0).abs() < 0.1, "{got}");
    }

    #[test]
    fn peaks_between_samples_are_seen() {
        // At a quarter of the sample rate, and an eighth of a turn off, every sample misses the peak.
        let side: Vec<f32> = (0..4_800).map(|i| (PI / 2.0 * i as f64 + PI / 4.0).sin() as f32).collect();
        let got = true_peak(&[side.clone(), side]);
        assert!(got.abs() < 0.15, "{got}");
    }

    #[test]
    fn a_click_stands_out() {
        let mut sound =
            tone(300.0, 0.3, 0.5).map(|s| s.iter().enumerate().map(|(i, x)| x * (i as f32 / 2_400.0).min(1.0)).collect());
        assert!(worst_click(&sound, 48_000.0) < 4.0);
        for x in &mut sound[0][12_000..] {
            *x += 0.05;
        }
        assert!(worst_click(&sound, 48_000.0) > 8.0);
    }
}
