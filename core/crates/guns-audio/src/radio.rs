//! What a radio does to a voice. There are no voices yet: whoever has one gives it to the bank as
//! [`Clip::Voice`](crate::bank::Clip::Voice), and [`Cue::Voice`](crate::Cue::Voice) sends it.
//!
//! A set lets through a narrow band, squares off anything loud, and hisses more the weaker the signal. The
//! squelch opens with a click and shuts a moment late, on a scrap of bare noise. A far station fades and
//! flutters. Pressing one's own switch opens the side tone: one's own mask, suddenly close and bright.

use crate::dsp::{Chunk, Drift, Filter, Follow, Gain, Noise, Rate};

pub struct Radio {
    narrow: [Filter; 4],
    honk: Filter,
    hiss: [Filter; 2],
    voice: Gain,
    air: Gain,
    open: bool,
    /// The scrap of noise after a station stops.
    tail: f32,
    click: f32,
    fade: Drift,
    flutter: Drift,
    side: Follow,
    side_gain: Gain,
    side_band: Filter,
}

fn square_off(x: f32) -> f32 {
    x / (1.0 + x.abs())
}

impl Radio {
    pub fn new(rate: Rate) -> Radio {
        Radio {
            narrow: Default::default(),
            honk: Default::default(),
            hiss: Default::default(),
            voice: Gain::default(),
            air: Gain::default(),
            open: false,
            tail: 0.0,
            click: 0.0,
            fade: Drift::new(0x3141_5927, 0.5, rate),
            flutter: Drift::new(0x2718_2819, 7.0, rate),
            side: Follow(0.0),
            side_gain: Gain::default(),
            side_band: Filter::default(),
        }
    }

    /// `heard` is how well a station comes in, or 0 when nobody is sending; `key` is one's own switch, and
    /// `breath` what one's own microphone picks up.
    pub fn play(&mut self, voice: &Chunk, heard: f32, key: f32, breath: &Chunk, noise: &mut Noise, rate: Rate) -> Chunk {
        let open = heard > 0.01;
        if open != self.open {
            self.click = if open { 0.8 } else { 1.0 };
            if !open {
                self.tail = 1.0;
            }
        }
        self.open = open;
        let weak = (1.0 - heard).clamp(0.0, 1.0);
        let fading = (1.0 + weak * (0.45 * self.fade.next() + 0.35 * self.flutter.next())).clamp(0.05, 1.5);
        self.narrow[0].tune(420.0, 0.8, rate);
        self.narrow[1].tune(2_750.0 - 600.0 * weak, 0.8, rate);
        self.narrow[2].tune(380.0, 0.7, rate);
        self.narrow[3].tune(2_900.0, 0.7, rate);
        self.honk.tune(1_050.0, 1.6, rate);
        self.hiss[0].tune(1_700.0, 0.7, rate);
        self.hiss[1].tune(3_200.0, 0.6, rate);
        let voice_gain = self.voice.to(if open { fading } else { 0.0 });
        self.tail = (self.tail - rate.chunk / 0.11).max(0.0);
        let bare = if open {
            0.010 + 0.075 * weak * weak
        } else if self.tail > 0.0 {
            0.10
        } else {
            0.0
        };
        let air = self.air.to(bare);
        let side = self.side.to(key, 0.012, rate);
        let side = self.side_gain.to(1.6 * side);
        self.side_band.tune(1_500.0, 0.7, rate);
        let dies = libm::expf(-rate.sample / 0.0016);
        std::array::from_fn(|i| {
            let high = self.narrow[0].high(voice[i]);
            let x = self.narrow[1].low(high);
            let x = square_off(6.0 * (x + 0.7 * self.honk.band(x))) * 0.30;
            let n = noise.next();
            let y =
                x * voice_gain.at(i) + (self.hiss[0].band(n) + 0.4 * self.hiss[1].band(n)) * air.at(i) + self.click * n * 0.10;
            self.click *= dies;
            let high = self.narrow[2].high(y);
            self.narrow[3].low(high) + square_off(3.0 * self.side_band.band(breath[i])) * side.at(i) * 0.33
        })
    }
}
