//! A drone small enough to hold: four little motors, each with a three-bladed propeller in a ring.
//!
//! What is heard is the blades going by, some hundreds of times a second for each propeller, and no two of the four alike.
//! Hovering they beat slowly against each other. Every push of the stick pulls them apart, two up and two down, and that is
//! the snarl that it makes when it turns. Over it are the thin whine of the motors and air torn by the tips, and under a
//! roof all of it comes back off the walls. It is made on the spot.

use crate::dsp::{Chunk, Filter, Follow, Gain, Noise, Rate, Stereo, sine, soft};
use crate::heard::Heard;
use crate::synth::Hiss;

/// Blades passing in a second at full speed: 24,000 turns a minute of three blades.
const FULL: f32 = 1_200.0;
/// How each motor differs from the four together, how much it is thrown when they part, and how far to the right it is heard.
const EACH: [[f32; 3]; 4] = [[1.000, 0.16, -0.30], [1.011, -0.13, 0.30], [0.986, -0.17, -0.18], [1.021, 0.14, 0.18]];
/// The blades going by, and the sums of them above.
const PARTS: [f32; 6] = [1.0, 0.62, 0.40, 0.22, 0.13, 0.07];
/// The motor against its blades.
const WHINE: f32 = 4.67;
/// The walls answer after so long, seconds, one side a little later than the other.
const WALLS: [[f32; 3]; 2] = [[0.031, 0.067, 0.109], [0.037, 0.059, 0.121]];
const LONGEST: usize = 12_000;

pub struct Quad {
    turns: [f32; 4],
    whines: [f32; 4],
    now: [Follow; 4],
    luck: Noise,
    loud: Gain,
    air: [Filter; 2],
    air_gain: Gain,
    rush: [Filter; 2],
    rush_gain: Gain,
    body: Filter,
    dull: Filter,
    back: Vec<f32>,
    at: usize,
    roof: Gain,
}

impl Quad {
    pub fn new(rate: Rate) -> Quad {
        Quad {
            turns: [0.0, 0.31, 0.57, 0.83],
            whines: [0.0; 4],
            now: Default::default(),
            luck: Noise::new(0x51d3_0c0b, rate),
            loud: Gain::default(),
            air: Default::default(),
            air_gain: Gain::default(),
            rush: Default::default(),
            rush_gain: Gain::default(),
            body: Filter::default(),
            dull: Filter::default(),
            back: vec![0.0; LONGEST],
            at: 0,
            roof: Gain::default(),
        }
    }

    pub fn is_silent(&self, h: &Heard) -> bool {
        h.whirr == 0.0 && self.now[0].0 < 0.01
    }

    pub fn play(&mut self, h: &Heard, hiss: &Hiss, rate: Rate) -> Stereo {
        let mut now = [0.0; 4];
        for ((now, follow), (to, seconds)) in now.iter_mut().zip(&mut self.now).zip([(h.whirr, 0.018), (h.uneven, 0.022), (h.rush, 0.08), (h.roof, 0.20)]) {
            *now = follow.to(to, seconds, rate);
        }
        let [whirr, uneven, rush, roof] = now;
        let steps = EACH.map(|[own, thrown, _]| FULL * whirr * (own + 0.8 * thrown * uneven) * rate.sample);
        // The tips are louder far faster than they turn.
        let loud = self.loud.to(soft(whirr * 3.0) * 0.32 * (0.05 + 0.24 * whirr * whirr + 0.05 * uneven));
        let air = self.air_gain.to(0.14 * whirr * whirr * whirr + 0.02 * whirr);
        let wind = self.rush_gain.to(0.16 * rush * rush);
        self.air[0].tune(2_600.0 + 2_400.0 * whirr, 0.9, rate);
        self.air[1].tune(6_800.0, 0.8, rate);
        self.rush.iter_mut().for_each(|f| f.tune(420.0 + 700.0 * rush, 0.7, rate));
        self.body.tune(1_350.0, 1.1, rate);
        self.dull.tune(2_300.0, 0.7, rate);
        let roof = self.roof.to(0.62 * roof);
        let late = WALLS.map(|side| side.map(|s| ((s / rate.sample) as usize).clamp(1, LONGEST - 1)));
        let mut out: Stereo = [[0.0; crate::dsp::CHUNK]; 2];
        let torn: Chunk = std::array::from_fn(|i| {
            let n = hiss.white[2][i];
            self.air[0].band(n) + 0.45 * self.air[1].band(n)
        });
        for i in 0..crate::dsp::CHUNK {
            let mut sides = [0.0; 2];
            for (k, [_, _, right]) in EACH.iter().enumerate() {
                // No propeller turns quite evenly.
                let turn = (self.turns[k] + steps[k] * (1.0 + 0.012 * self.luck.next())).fract();
                self.turns[k] = turn;
                self.whines[k] = (self.whines[k] + steps[k] * WHINE).fract();
                let mut y = 0.0;
                for (n, part) in PARTS.iter().enumerate() {
                    let n = (n + 1) as f32;
                    // What is too high to be heard would only fold back down.
                    if n * steps[k] < 0.42 {
                        y += part * sine(turn * n);
                    }
                }
                y += 0.10 * sine(self.whines[k]);
                sides[0] += y * (0.5 - 0.5 * right);
                sides[1] += y * (0.5 + 0.5 * right);
            }
            let middle = 0.5 * (sides[0] + sides[1]);
            let shell = 0.5 * self.body.band(middle);
            let near = [0, 1].map(|side| (sides[side] + shell) * loud.at(i) + torn[i] * air.at(i) + self.rush[side].low(hiss.pink[side][i]) * wind.at(i));
            // Off the walls it is duller, and goes to and fro for a while.
            let heard = |late: usize| self.back[(self.at + LONGEST - late) % LONGEST];
            let echo = late.map(|l| heard(l[0]) + 0.7 * heard(l[1]) + 0.5 * heard(l[2]));
            self.back[self.at] = self.dull.low(0.5 * (near[0] + near[1]) + 0.20 * (echo[0] + echo[1]));
            self.at = (self.at + 1) % LONGEST;
            for side in 0..2 {
                out[side][i] = near[side] + echo[side] * roof.at(i);
            }
        }
        out
    }
}
