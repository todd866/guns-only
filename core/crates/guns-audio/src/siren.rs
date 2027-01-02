//! Fire engine siren, station brass alarm bell, high-pressure water stream, and nearby fire crackle.
//! Zero allocations, deterministic, bounded, silent when inactive.

use crate::dsp::{Chunk, Filter, Follow, Gain, Noise, Rate, Stereo, sine};
use crate::heard::Heard;
use crate::synth::Hiss;

pub struct FireSound {
    siren_lfo: f32,
    siren_phase: f32,
    siren_gain: Gain,
    bell_strike: f32,
    bell_env: f32,
    bell_phases: [f32; 4],
    bell_gain: Gain,
    water_filter: [Filter; 2],
    water_gain: Gain,
    fire_low: Filter,
    fire_crackle: Filter,
    fire_gain: Gain,
    shut: Follow,
    dull: [Filter; 2],
    luck: Noise,
    active: bool,
}

impl FireSound {
    pub fn new(rate: Rate) -> FireSound {
        let mut fire_low = Filter::default();
        fire_low.tune(130.0, 0.9, rate);
        let mut fire_crackle = Filter::default();
        fire_crackle.tune(2_400.0, 2.2, rate);
        let mut water_filter = [Filter::default(); 2];
        water_filter[0].tune(1_350.0, 0.85, rate);
        water_filter[1].tune(2_750.0, 1.1, rate);
        FireSound {
            siren_lfo: 0.0,
            siren_phase: 0.0,
            siren_gain: Gain::default(),
            bell_strike: 0.0,
            bell_env: 0.0,
            bell_phases: [0.0; 4],
            bell_gain: Gain::default(),
            water_filter,
            water_gain: Gain::default(),
            fire_low,
            fire_crackle,
            fire_gain: Gain::default(),
            shut: Follow::default(),
            dull: Default::default(),
            luck: Noise::new(0xF1AE_9911, rate),
            active: false,
        }
    }

    pub fn is_silent(&self, h: &Heard) -> bool {
        !self.active
            && h.fire_siren < 1e-4
            && h.fire_bell < 1e-4
            && h.fire_water < 1e-4
            && h.fire_roar < 1e-4
    }

    pub fn play(&mut self, h: &Heard, hiss: &Hiss, rate: Rate) -> Stereo {
        let shut = self.shut.to(h.shut, 0.12, rate);
        let siren_g = self.siren_gain.to(0.11 * h.fire_siren * (1.0 - 0.45 * shut));
        let bell_g = self.bell_gain.to(0.14 * h.fire_bell);
        let water_g = self.water_gain.to(0.15 * h.fire_water);
        let fire_g = self.fire_gain.to(0.16 * h.fire_roar);
        self.active = !siren_g.is_silent() || !bell_g.is_silent() || !water_g.is_silent() || !fire_g.is_silent();

        let bell_decay = libm::expf(-rate.sample / 0.18);
        let partials: [f32; 4] = [520.0, 1_046.0, 1_510.0, 2_095.0];
        let weights: [f32; 4] = [0.50, 0.28, 0.14, 0.08];

        let mono: Chunk = std::array::from_fn(|i| {
            let mut sum = 0.0f32;
            // Mechanical wail fire siren: rises quickly, falls more slowly (~3.8 s cycle)
            if !siren_g.is_silent() {
                self.siren_lfo = (self.siren_lfo + 0.26 * rate.sample).fract();
                let sweep = 0.5 - 0.5 * sine(self.siren_lfo + 0.25);
                let hz = 640.0 + 780.0 * sweep * sweep;
                self.siren_phase = (self.siren_phase + hz * rate.sample).fract();
                let tone = sine(self.siren_phase)
                    + 0.34 * sine(2.0 * self.siren_phase)
                    + 0.22 * sine(3.0 * self.siren_phase);
                sum += tone * siren_g.at(i);
            }
            // Station bronze alarm bell: clapper strikes ~4.5 times a second
            if !bell_g.is_silent() {
                self.bell_strike += 4.5 * rate.sample;
                if self.bell_strike >= 1.0 {
                    self.bell_strike = self.bell_strike.fract();
                    self.bell_env = 1.0;
                }
                self.bell_env *= bell_decay;
                let mut ring = 0.0f32;
                for k in 0..4 {
                    self.bell_phases[k] = (self.bell_phases[k] + partials[k] * rate.sample).fract();
                    ring += weights[k] * sine(self.bell_phases[k]);
                }
                sum += ring * self.bell_env * bell_g.at(i);
            }
            // Pressurized water jet from cannon or hose
            if !water_g.is_silent() {
                let w = hiss.white[2][i];
                let jet = self.water_filter[0].band(w) * 0.72 + self.water_filter[1].band(w) * 0.48;
                sum += jet * water_g.at(i);
            }
            // Fire roar and intermittent timber crackle
            if !fire_g.is_silent() {
                let roar = self.fire_low.low(hiss.pink[2][i]) * 1.15;
                let pop = if self.luck.chance() > 0.996 { 1.0 } else { 0.0 };
                let snap = self.fire_crackle.band(hiss.white[2][i] * (0.12 + 2.4 * pop));
                sum += (roar + snap) * fire_g.at(i);
            }
            sum
        });

        self.dull.iter_mut().for_each(|f| f.tune(7_200.0 - 4_500.0 * shut, 0.7, rate));
        std::array::from_fn(|side| {
            std::array::from_fn(|i| self.dull[side].low(mono[i]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn siren_bell_water_and_fire_are_bounded_and_silent_when_off() {
        let rate = Rate::new(48_000.0);
        let mut sound = FireSound::new(rate);
        let mut noise = Noise::new(0x1234_5678, rate);
        let off = Heard::default();
        assert!(sound.is_silent(&off));

        for field in [0usize, 1, 2, 3] {
            let mut h = Heard::default();
            match field {
                0 => h.fire_siren = 1.0,
                1 => h.fire_bell = 1.0,
                2 => h.fire_water = 1.0,
                _ => h.fire_roar = 1.0,
            }
            assert!(!sound.is_silent(&h));
            let mut peak = 0.0f32;
            let mut energy = 0.0f32;
            for _ in 0..400 {
                let white = [noise.chunk(), noise.chunk(), noise.chunk()];
                let hiss = Hiss { white, pink: white };
                let out = sound.play(&h, &hiss, rate);
                for x in out[0] {
                    assert!(x.is_finite() && x.abs() < 0.8, "sample out of bounds: {x}");
                    peak = peak.max(x.abs());
                    energy += x * x;
                }
            }
            assert!(peak > 0.01 && energy > 0.01, "voice {field} was silent (peak={peak})");
        }
    }
}
