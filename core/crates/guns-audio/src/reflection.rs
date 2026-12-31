//! A short, muffled return from each side of the valley. The leading edge of a crest
//! brings out the bottom of the jet's own roar, once, even on a long ridge.

use crate::dsp::{CHUNK, Filter, Follow, Gain, Rate, Stereo, soft};
use crate::{Heard, Place};

#[derive(Default)]
struct Envelope {
    level: [Follow; 2],
    wet: [Gain; 2],
    fast: Follow,
    slow: Follow,
    crest: Gain,
    tone: [[Filter; 2]; 2],
    bass: [[Filter; 2]; 2],
}

pub struct Reflect {
    // Separate paths keep a camera change from carrying the outside roar into the cockpit.
    line: Vec<[[f32; 2]; 2]>,
    at: usize,
    valid: usize,
    env: Envelope,
}

impl Reflect {
    pub fn new(rate: Rate) -> Self {
        let line = vec![[[0.0; 2]; 2]; (0.082 * rate.hz) as usize];
        Self { line, at: 0, valid: 0, env: Envelope::default() }
    }

    pub fn clear(&mut self) {
        if self.valid != 0 {
            self.valid = 0;
            self.env = Envelope::default();
        }
    }

    pub fn play(&mut self, cabin: &mut Stereo, beside: &mut Stereo, h: &Heard, rate: Rate) {
        if h.craft != 0.0 || h.place() != Place::Flight || h.far > 0.0 || h.alive == 0.0 {
            self.clear();
            return;
        }
        let near = if h.clearance > 0.0 { soft(1.0 - h.clearance / 400.0) } else { 0.0 };
        if near == 0.0 && self.valid == 0 {
            return;
        }
        let e = &mut self.env;
        let [left, right] = [0, 1].map(|side| {
            let bank = [h.bank_left, h.bank_right][side];
            let level = e.level[side].to(near * near * (0.09 + 0.19 * bank), 0.055, rate);
            e.wet[side].to(level)
        });
        let ridge = near * h.ridge;
        let rise = e.fast.to(ridge, 0.022, rate) - e.slow.to(ridge, 0.20, rate);
        let crest = e.crest.to(0.75 * rise.max(0.0));
        if near == 0.0 && left.is_silent() && right.is_silent() && crest.is_silent() {
            self.clear();
            return;
        }
        let n = self.line.len();
        for (view, channels) in [cabin, beside].into_iter().enumerate() {
            for (side, (channel, gain)) in channels.iter_mut().zip([left, right]).enumerate() {
                let tone = &mut e.tone[view][side];
                let bass = &mut e.bass[view][side];
                tone.tune(1100.0, 0.65, rate);
                bass.tune(115.0, 0.75, rate);
                let delay = if side == 0 { n * 4 / 5 } else { n };
                for (i, x) in channel.iter_mut().enumerate() {
                    let at = self.at + i;
                    let echo = if self.valid + i >= delay { self.line[(at + n - delay) % n][view][side] } else { 0.0 };
                    self.line[at % n][view][side] = *x;
                    *x += tone.low(echo) * gain.at(i) + bass.low(*x) * crest.at(i);
                }
            }
        }
        self.at = (self.at + CHUNK) % n;
        self.valid = (self.valid + CHUNK).min(n);
    }
}
