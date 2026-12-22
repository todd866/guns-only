//! What the jet gives out, for somebody beside it.
//!
//! Real F-22s, idling, at full power and in afterburner, blended by power; over them the parts that a camera's
//! microphone flattens or that must follow the throttle: crackle, the fans' whine, the light of the burner.

use crate::bank::{Bank, Clip, ROAR};
use crate::cockpit::SHAFT;
use crate::dsp::{CHUNK, Chunk, Drift, Filter, Gain, Noise, Rate, Stereo, Turn, soft};
use crate::place::Bed;
use crate::synth::{Hiss, Now};

/// Blades on the first fan. Also an estimate.
const BLADES: f32 = 20.0;

/// What is made on the spot, against the recordings.
const MADE: f32 = 0.02;

#[derive(Clone, Copy, Debug)]
pub struct Outside {
    idle: Bed,
    dry: Bed,
    wet: [Bed; 2],
    deep: [Filter; 2],
    deep_gain: Gain,
    body: [Filter; 2],
    body_gain: Gain,
    edge: [Filter; 2],
    edge_gain: Gain,
    burn: [Filter; 2],
    burn_gain: Gain,
    crackle: Filter,
    crackle_gain: Gain,
    snap: f32,
    luck: Noise,
    fans: [Turn; 2],
    fan_gain: Gain,
    fan_air: Filter,
    fan_air_gain: Gain,
    air: Filter,
    air_gain: Gain,
    wheels: Filter,
    wheels_gain: Gain,
    waft: [Drift; 2],
}

impl Outside {
    pub fn new(rate: Rate) -> Outside {
        let bed = |clip, weave, seed| Bed::new(clip, weave, seed, rate);
        Outside {
            idle: bed(Clip::Idle, ROAR, 5),
            dry: bed(Clip::Dry, ROAR, 6),
            wet: [bed(Clip::Burner, ROAR, 7), bed(Clip::BurnerNear, ROAR, 8)],
            deep: Default::default(),
            deep_gain: Default::default(),
            body: Default::default(),
            body_gain: Default::default(),
            edge: Default::default(),
            edge_gain: Default::default(),
            burn: Default::default(),
            burn_gain: Default::default(),
            crackle: Default::default(),
            crackle_gain: Default::default(),
            snap: 0.0,
            luck: Noise::new(0x4567_1235, rate),
            fans: Default::default(),
            fan_gain: Default::default(),
            fan_air: Default::default(),
            fan_air_gain: Default::default(),
            air: Default::default(),
            air_gain: Default::default(),
            wheels: Default::default(),
            wheels_gain: Default::default(),
            waft: [Drift::new(0x5671_2347, 1.3, rate), Drift::new(0x6712_3459, 6.0, rate)],
        }
    }

    /// `bend` is how far its pitch is raised or lowered by its going past.
    pub fn play(&mut self, bank: &Bank, now: &Now, bend: f32, hiss: &Hiss, joints: &Chunk, rate: Rate) -> Stereo {
        let Now { power: p, burner: b, kick, wind, fast, .. } = *now;
        let [slow, quick] = [self.waft[0].next(), self.waft[1].next()];
        // Loudest off to the side of the tail, quietest from in front.
        let behind = 1.0 - 0.6 * soft(0.5 + 0.7 * now.ahead);
        let uneven = 1.0 + 0.10 * slow + 0.07 * quick;

        // Air tearing against air. It grows very fast with power, and is loudest near 200 Hz.
        for side in 0..2 {
            self.deep[side].tune(130.0 + 60.0 * p, 0.7, rate);
            self.body[side].tune(330.0 + 330.0 * p, 0.45, rate);
            self.edge[side].tune(1_700.0 + 900.0 * p, 0.5, rate);
            self.burn[side].tune(230.0 + 60.0 * b, 0.5, rate);
        }
        let push = p * p;
        let deep = self.deep_gain.to((0.05 + 0.24 * push + 0.18 * b) * behind * uneven);
        let body = self.body_gain.to((0.075 + 0.31 * push) * behind * uneven);
        let edge = self.edge_gain.to((0.030 + 0.16 * push) * behind * uneven);
        let burn = self.burn_gain.to((0.55 * b + 0.9 * kick) * behind * uneven);
        // Crackle: at high power the wave steepens into sudden rises, a sound like cloth being torn.
        let tearing = soft((p - 0.75) / 0.25) * (0.25 + 0.75 * b);
        self.crackle.tune(1_250.0, 0.6, rate);
        let crackle = self.crackle_gain.to(0.50 * tearing * behind);
        let often = (90.0 + 170.0 * b) * rate.sample;
        let dies = libm::expf(-rate.sample / 0.0016);

        // The fans, from in front. The roar covers them from anywhere else.
        let turn = bend * (SHAFT[0] + SHAFT[1] * now.spool);
        let front = 0.12 + 0.88 * soft(0.5 + 0.8 * now.ahead);
        let fan = self.fan_gain.to(front * (0.016 + 0.010 * p));
        self.fan_air.tune(turn * BLADES, 3.0, rate);
        let fan_air = self.fan_air_gain.to(front * 0.05);

        // A little of the air that the listener is flying through, or there would be no speed in it.
        self.air.tune(500.0 + 900.0 * fast, 0.5, rate);
        let air = self.air_gain.to(0.13 * wind * (1.0 + 0.5 * now.gear + 0.8 * now.torn) * uneven);
        self.wheels.tune(320.0, 0.6, rate);
        let wheels = self.wheels_gain.to(0.16 * now.rolling);

        let mut out = [[0.0; CHUNK]; 2];
        let root = libm::sqrtf;
        let (up, wet) = (soft((p - 0.12) / 0.60), soft(b * 1.6));
        // The roar is made in the air behind, which the jet has already left, so going past bends it less than the
        // whine of what flies along.
        let plume = libm::powf(bend, 0.5);
        // An idling jet is a whine and a hiss; its pitch follows the fans until the roar covers it.
        let turning = now.turning;
        let idle = 0.20 * root(1.0 - up) * libm::powf(turning, 1.4) * (0.7 + 0.3 * front);
        self.idle.add(
            &mut out,
            bank,
            idle,
            bend * (0.16 + 0.84 * turning) * (0.96 + 0.42 * now.spool),
            [30.0, 15_000.0],
            0.5,
            rate,
        );
        let dry = (0.18 + 0.28 * push) * root(up) * root(1.0 - 0.75 * wet) * behind;
        self.dry.add(&mut out, bank, dry, plume * (0.90 + 0.12 * p), [25.0, 6_000.0 + 9_000.0 * p], 0.5, rate);
        // The same burner twice, near and less near, so that neither is known again.
        let wet = (0.60 * wet + 0.40 * kick) * behind;
        self.wet[0].add(&mut out, bank, 0.80 * wet, plume * 0.97, [22.0, 15_000.0], 0.5, rate);
        self.wet[1].add(&mut out, bank, 0.75 * wet, plume * 1.03, [22.0, 15_000.0], 0.5, rate);
        for i in 0..CHUNK {
            if self.luck.chance() < often {
                self.snap = 0.4 + 0.6 * self.luck.chance();
            }
            let crack = self.crackle.band(self.snap * (1.0 + 0.6 * hiss.white[2][i])) * crackle.at(i);
            self.snap *= dies;
            let fans: f32 = self.fans.iter_mut().zip([1.0, 1.0045]).map(|(t, of)| t.sine(turn * BLADES * of, rate)).sum();
            let middle = crack
                + fans * fan.at(i)
                + self.fan_air.band(hiss.white[2][i]) * fan_air.at(i)
                + self.air.band(hiss.pink[2][i]) * air.at(i)
                + self.wheels.low(hiss.pink[2][i]) * wheels.at(i)
                + 0.4 * joints[i];
            for (side, out) in out.iter_mut().enumerate() {
                // Mostly the same in both ears, with enough between them to have width.
                let pink = 0.8 * hiss.pink[2][i] + 0.6 * hiss.pink[side][i];
                out[i] += MADE
                    * (middle
                        + self.deep[side].low(pink) * deep.at(i)
                        + self.body[side].band(pink) * body.at(i)
                        + self.edge[side].band(pink) * edge.at(i)
                        + self.burn[side].band(pink) * burn.at(i));
            }
        }
        out
    }
}
