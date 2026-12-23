//! Something on four wheels: an engine with cylinders, tyres, and what they are on.
//!
//! An engine is heard as bangs, one for each cylinder in turn, and no two cylinders are quite alike. That is what makes it
//! an engine and not a note. Each bang is a push of air and a rattle, sent through a pipe and a block of iron. Under load
//! the push is harder; with no foot on it there is mostly the rattle. It is all made on the spot, so it costs no download.

use crate::dsp::{Chunk, Filter, Follow, Gain, Noise, Rate, Stereo, sine, soft};
use crate::heard::Heard;
use crate::synth::Hiss;

/// How loud each of eight is against the others.
const EACH: [f32; 8] = [1.0, 0.86, 1.09, 0.93, 1.04, 0.80, 0.97, 1.12];
/// Pitch of the fan and the gears against that of the engine.
const FAN: f32 = 11.0;

pub struct Motor {
    turn: f32,
    which: usize,
    /// The push and the rattle of the bang that is going on.
    push: f32,
    rattle: f32,
    /// Revs, work, diesel, shut in, skidding, loose ground and speed.
    now: [Follow; 7],
    luck: Noise,
    pipe: [Filter; 3],
    iron: [Filter; 2],
    fan: f32,
    engine: Gain,
    roar: [Filter; 2],
    roar_gain: Gain,
    squeal: [Filter; 2],
    squeal_gain: Gain,
    stones: Filter,
    stones_gain: Gain,
    horn: [f32; 2],
    horn_gain: Gain,
    dull: [Filter; 2],
}

impl Motor {
    pub fn new(rate: Rate) -> Motor {
        Motor {
            turn: 0.0,
            which: 0,
            push: 0.0,
            rattle: 0.0,
            now: Default::default(),
            luck: Noise::new(0x2b1d_77e1, rate),
            pipe: Default::default(),
            iron: Default::default(),
            fan: 0.0,
            engine: Gain::default(),
            roar: Default::default(),
            roar_gain: Gain::default(),
            squeal: Default::default(),
            squeal_gain: Gain::default(),
            stones: Filter::default(),
            stones_gain: Gain::default(),
            horn: [0.0; 2],
            horn_gain: Gain::default(),
            dull: Default::default(),
        }
    }

    pub fn is_silent(&self, h: &Heard) -> bool {
        h.revs == 0.0 && self.now[0].0 < 0.5
    }

    pub fn play(&mut self, h: &Heard, hiss: &Hiss, rate: Rate) -> Stereo {
        let speed = if h.revs > 0.0 { h.rolling } else { 0.0 };
        let want = [(h.revs, 0.03), (h.work, 0.06), (h.diesel, 0.2), (h.shut, 0.12), (h.skid, 0.05), (h.loose, 0.15), (speed, 0.08)];
        let mut now = [0.0; 7];
        for ((now, follow), (to, seconds)) in now.iter_mut().zip(&mut self.now).zip(want) {
            *now = follow.to(to, seconds, rate);
        }
        let [revs, work, diesel, shut, skid, loose, going] = now;
        let fast = (revs / 60.0).min(1.5);
        for (f, (hz, q)) in self.pipe.iter_mut().zip([(62.0 + 26.0 * fast, 1.3), (150.0 + 60.0 * fast, 1.6), (420.0 + 120.0 * work, 1.1)]) {
            f.tune(hz, q, rate);
        }
        self.iron[0].tune(1_150.0, 1.4, rate);
        self.iron[1].tune(2_700.0, 1.0, rate);
        // Four bangs in every turn.
        let step = 4.0 * revs * rate.sample;
        let (push_dies, rattle_dies) = (libm::expf(-rate.sample / 0.0075), libm::expf(-rate.sample / 0.0022));
        let whole = self.engine.to(0.42 * soft(revs / 6.0) * (0.70 + 0.30 * work + 0.55 * fast));
        let clatter = 0.05 + 0.32 * diesel;
        let engine: Chunk = std::array::from_fn(|i| {
            self.turn += step;
            if self.turn >= 1.0 {
                self.turn = self.turn.fract();
                self.which = (self.which + 1) % 8;
                let bang = EACH[self.which] * (0.90 + 0.20 * self.luck.chance());
                self.push += bang * (0.48 + 0.60 * work);
                self.rattle = bang * clatter * (1.0 - 0.35 * fast.min(1.0));
            }
            self.push *= push_dies;
            self.rattle *= rattle_dies;
            self.fan = (self.fan + FAN * revs * rate.sample).fract();
            let noise = self.luck.next();
            let air = self.pipe[0].low(self.push - 0.35 * (0.5 + work)) * 0.95 + self.pipe[1].band(self.push) * 0.55 + self.pipe[2].band(self.push * (1.0 + 0.30 * noise)) * (0.22 + 0.35 * work);
            let iron = self.iron[0].band(noise * self.rattle) * 1.5 + self.iron[1].band(noise * self.rattle) * 1.1;
            (air + iron + 0.012 * fast * sine(self.fan)) * whole.at(i) * (1.0 - 0.35 * shut)
        });
        // Tyres on the road: more of it and higher up the faster it goes. Stones are thrown up underneath.
        let quick = (going / 25.0).clamp(0.0, 1.6);
        self.roar.iter_mut().for_each(|f| f.tune(260.0 + 420.0 * quick, 0.8, rate));
        self.stones.tune(1_900.0, 0.9, rate);
        let roar = self.roar_gain.to(0.16 * libm::powf(quick, 1.2) * (1.0 + 0.8 * loose));
        let stones = self.stones_gain.to(0.20 * loose * soft(going / 9.0));
        // Rubber sings on concrete, and only scrapes on what is loose.
        self.squeal[0].tune(760.0 + 120.0 * quick, 14.0, rate);
        self.squeal[1].tune(1_130.0 + 160.0 * quick, 11.0, rate);
        let squeal = self.squeal_gain.to(1.15 * skid * skid * (1.0 - loose));
        let horn = self.horn_gain.to(0.10 * h.horn);
        let near: Chunk = std::array::from_fn(|i| {
            let noise = hiss.white[2][i];
            let song = self.squeal[0].band(noise) + 0.7 * self.squeal[1].band(noise);
            let grit = self.stones.band(noise) * (0.4 + 0.6 * self.luck.chance());
            // Two notes that do not quite agree.
            for (turn, hz) in self.horn.iter_mut().zip([415.0, 523.0]) {
                *turn = (*turn + hz * rate.sample).fract();
            }
            let hoot: f32 = self.horn.iter().map(|t| sine(*t) + 0.5 * sine(2.0 * *t) + 0.33 * sine(3.0 * *t)).sum();
            engine[i] + song * squeal.at(i) + grit * stones.at(i) + hoot * horn.at(i)
        });
        self.dull.iter_mut().for_each(|f| f.tune(6_500.0 - 5_000.0 * shut, 0.7, rate));
        std::array::from_fn(|side| std::array::from_fn(|i| self.dull[side].low(near[i] + self.roar[side].band(hiss.pink[side][i]) * roar.at(i))))
    }
}
