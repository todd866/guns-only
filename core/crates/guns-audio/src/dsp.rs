//! Small parts that the voices are built from.
//!
//! Sound is made [`CHUNK`] samples at a time. Pitches and filters are set once for each chunk, and gains
//! slide from one to the next, so nothing that costs much runs for every sample.

use core::f32::consts::PI;

pub const CHUNK: usize = 32;
pub type Chunk = [f32; CHUNK];
pub type Stereo = [Chunk; 2];

/// What every voice needs to know about time.
#[derive(Clone, Copy, Debug)]
pub struct Rate {
    pub hz: f32,
    /// Seconds in one sample, and in one chunk.
    pub sample: f32,
    pub chunk: f32,
}

impl Rate {
    pub fn new(hz: f32) -> Rate {
        Rate { hz, sample: 1.0 / hz, chunk: CHUNK as f32 / hz }
    }
}

/// White noise, equally loud in any band whatever the sample rate.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    state: u32,
    level: f32,
}

impl Noise {
    pub fn new(seed: u32, rate: Rate) -> Noise {
        Noise { state: seed | 1, level: (rate.hz / 48_000.0).sqrt() / 2_147_483_648.0 }
    }
    pub fn next(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state as i32 as f32 * self.level
    }
    /// 0..1, evenly.
    pub fn chance(&mut self) -> f32 {
        self.next();
        (self.state >> 8) as f32 / 16_777_216.0
    }
    pub fn chunk(&mut self) -> Chunk {
        std::array::from_fn(|_| self.next())
    }
}

/// Turns white noise into noise that is equally loud in every octave. After Paul Kellet, whose numbers are
/// for 48 kHz.
#[derive(Clone, Copy, Debug)]
pub struct Pink {
    keep: [f32; 3],
    take: [f32; 3],
    held: [f32; 3],
}

impl Pink {
    pub fn new(rate: Rate) -> Pink {
        let kellet: [(f32, f32); 3] = [(0.99765, 0.099_046), (0.963, 0.296_516_4), (0.57, 1.052_691_3)];
        let keep = kellet.map(|(keep, _)| libm::powf(keep, 48_000.0 * rate.sample));
        let take = std::array::from_fn(|i| kellet[i].1 * (1.0 - keep[i]) / (1.0 - kellet[i].0));
        Pink { keep, take, held: [0.0; 3] }
    }

    pub fn chunk(&mut self, white: &Chunk) -> Chunk {
        white.map(|w| {
            for ((held, keep), take) in self.held.iter_mut().zip(self.keep).zip(self.take) {
                *held = keep * *held + take * w;
            }
            (self.held.iter().sum::<f32>() + w * 0.1848) * 0.3
        })
    }
}

/// A filter that may be moved while it runs without a click: Zavalishin's state variable filter.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter {
    a: f32,
    b: f32,
    g: f32,
    k: f32,
    a1: f32,
}

impl Filter {
    pub fn tune(&mut self, hz: f32, q: f32, rate: Rate) {
        self.g = libm::tanf(PI * (hz * rate.sample).min(0.45));
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
    }
    fn run(&mut self, x: f32) -> (f32, f32) {
        let v3 = x - self.b;
        let v1 = self.a1 * (self.a + self.g * v3);
        let v2 = self.b + self.g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v1, v2)
    }
    pub fn low(&mut self, x: f32) -> f32 {
        self.run(x).1
    }
    /// As loud in the middle as what goes in.
    pub fn band(&mut self, x: f32) -> f32 {
        self.run(x).0 * self.k
    }
    pub fn high(&mut self, x: f32) -> f32 {
        let (v1, v2) = self.run(x);
        x - self.k * v1 - v2
    }
}

/// A number on its way to another, a chunk at a time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Follow(pub f32);

impl Follow {
    pub fn to(&mut self, target: f32, seconds: f32, rate: Rate) -> f32 {
        self.0 += (target - self.0) * (1.0 - libm::expf(-rate.chunk / seconds));
        if (self.0 - target).abs() < 1e-6 {
            self.0 = target;
        }
        self.0
    }
}

/// A gain that slides from where the last chunk left it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gain(f32);

impl Gain {
    pub fn to(&mut self, target: f32) -> Slide {
        let from = std::mem::replace(&mut self.0, target);
        Slide { from, step: (target - from) / CHUNK as f32 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Slide {
    from: f32,
    step: f32,
}

impl Slide {
    pub fn at(&self, i: usize) -> f32 {
        self.from + self.step * i as f32
    }
    pub fn is_silent(&self) -> bool {
        self.from == 0.0 && self.step == 0.0
    }
}

/// A steady turn, for pitches. Counts whole turns.
#[derive(Clone, Copy, Debug, Default)]
pub struct Turn(pub f32);

impl Turn {
    /// Move on by one sample at a pitch and return the sine.
    pub fn sine(&mut self, hz: f32, rate: Rate) -> f32 {
        self.0 += hz * rate.sample;
        self.0 -= self.0.floor();
        sine(self.0)
    }
}

/// The sine of a number of turns, within 0.0002.
pub fn sine(turns: f32) -> f32 {
    let x = turns + 0.75;
    let t = 4.0 * (x - x.floor() - 0.5).abs() - 1.0;
    let s = t * t;
    t * (1.570_631_8 + s * (-0.643_221_5 + s * 0.072_710_8))
}

/// 0..1 with soft ends.
pub fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Fades of equal power between two places.
pub fn between(t: f32) -> [f32; 2] {
    [sine(0.25 * (1.0 - t)), sine(0.25 * t)]
}

/// Slow, uneven wandering about 0, mostly within -1..1.
#[derive(Clone, Copy, Debug)]
pub struct Drift {
    noise: Noise,
    filter: Filter,
}

impl Drift {
    pub fn new(seed: u32, hz: f32, rate: Rate) -> Drift {
        // Runs once a chunk.
        let slow = Rate::new(1.0 / rate.chunk);
        let mut filter = Filter::default();
        filter.tune(hz, 0.7, slow);
        // So that it wanders equally far whatever the pitch.
        let level = 0.9 / (hz * slow.sample).sqrt() / 2_147_483_648.0;
        Drift { noise: Noise { state: seed | 1, level }, filter }
    }
    pub fn next(&mut self) -> f32 {
        self.filter.low(self.noise.next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_is_a_sine() {
        for i in -1000..1000 {
            let x = i as f32 / 300.0;
            assert!((sine(x) - libm::sinf(x * 2.0 * PI)).abs() < 3e-4, "{x}");
        }
    }

    #[test]
    fn drift_wanders_about_as_far_at_any_pitch() {
        for hz in [0.3, 3.0, 12.0] {
            let mut d = Drift::new(9, hz, Rate::new(48_000.0));
            let n = 200_000;
            let mean = (0..n).map(|_| d.next().powi(2)).sum::<f32>() / n as f32;
            assert!((0.2..1.0).contains(&mean.sqrt()), "{hz} Hz: {}", mean.sqrt());
        }
    }
}
