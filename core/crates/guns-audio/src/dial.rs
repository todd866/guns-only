//! A cheap radio in a truck, with nobody talking: the mains-like hum of a set that is on and a little air, and between two stations
//! the hiss of nothing at all. It comes out of one small loudspeaker, so there is no bottom and no top to it.
//!
//! A voice goes here when there is one: into [`Dial::play`], through the same loudspeaker.

use crate::dsp::{Chunk, Filter, Gain, Noise, Rate, sine};

/// How loud the hum and the air of a station are, and the hiss between two.
const HUM: f32 = 0.012;
const AIR: f32 = 0.010;
const HISS: f32 = 0.075;

pub struct Dial {
    was: f32,
    turn: f32,
    hum: Gain,
    air: Gain,
    noise: Noise,
    speaker: [Filter; 2],
}

impl Dial {
    pub fn new(rate: Rate) -> Dial {
        Dial { was: 0.0, turn: 0.0, hum: Gain::default(), air: Gain::default(), noise: Noise::new(0x51ab_90c3, rate), speaker: Default::default() }
    }

    /// `dial` is as in [`Heard`](crate::Heard), and `inside` how much the listener is shut in with it.
    pub fn play(&mut self, dial: f32, inside: f32, rate: Rate) -> Option<Chunk> {
        // It is let fade before it is let be.
        if core::mem::replace(&mut self.was, dial) == 0.0 && dial == 0.0 {
            return None;
        }
        let on = dial.min(1.0) * (0.45 + 0.55 * inside);
        let lost = (dial - 1.0).max(0.0);
        let (hum, air) = (self.hum.to(HUM * on * (1.0 - lost)), self.air.to(on * (AIR + (HISS - AIR) * lost)));
        self.speaker[0].tune(210.0, 0.7, rate);
        self.speaker[1].tune(3_400.0, 0.7, rate);
        Some(std::array::from_fn(|i| {
            self.turn = (self.turn + 120.0 * rate.sample).fract();
            let hum_now: f32 = (1..5).map(|k| sine((k as f32 * self.turn).fract()) / k as f32).sum();
            let high = self.speaker[0].high(hum_now * hum.at(i) + self.noise.next() * air.at(i));
            self.speaker[1].low(high)
        }))
    }
}
