//! A small aeroplane with four cylinders and two blades, from beside it and from its seat.
//!
//! Each cylinder that fires is a knock, and no two are quite alike, so it goes round lumpily when it idles and runs
//! together into a drone when it is opened. The blades pass twice a turn, which is as often as the cylinders fire: that
//! is why it sounds like one thing. All of it is made here from noise and sines; there is no recording.

use crate::dsp::{CHUNK, Filter, Gain, Noise, Rate, Stereo, Turn, soft};
use crate::synth::{Hiss, Now};

/// Knocks a second at full speed, 2,700 a minute.
const FULL: f32 = 2_700.0 / 60.0 * 2.0;
/// How loud each cylinder is.
const OWN: [f32; 4] = [1.0, 0.84, 1.10, 0.93];

pub struct Prop {
    /// Knocks so far.
    round: f64,
    knock: f32,
    push: f32,
    body: [Filter; 3],
    air: [Filter; 2],
    wind: [Filter; 2],
    stones: [Filter; 3],
    stone: f32,
    hum: [Turn; 3],
    luck: Noise,
    engine: Gain,
    blades: Gain,
    windy: Gain,
    gravel: Gain,
}

impl Prop {
    pub fn new(rate: Rate) -> Prop {
        Prop {
            round: 0.0,
            knock: 0.0,
            push: 0.0,
            body: Default::default(),
            air: Default::default(),
            wind: Default::default(),
            stones: Default::default(),
            stone: 0.0,
            hum: Default::default(),
            luck: Noise::new(0x2b2b_9191, rate),
            engine: Gain::default(),
            blades: Gain::default(),
            windy: Gain::default(),
            gravel: Gain::default(),
        }
    }

    /// What is heard with the ear `outside`, 0..1. `now.winch` is how far the door is open, `now.torque` the throttle.
    pub fn play(&mut self, now: &Now, outside: f32, bend: f32, rolling: f32, hiss: &Hiss, rate: Rate) -> Stereo {
        let mut out = [[0.0; CHUNK]; 2];
        let turning = now.rotor.max(0.0) * bend;
        let beat = turning * FULL;
        let step = (beat * rate.sample) as f64;
        let open = outside.max(0.62 * now.winch);
        // Shut in, it is low and dull. With the door open the top comes in.
        self.body[0].tune((beat * 1.0).clamp(30.0, 130.0), 1.1, rate);
        self.body[1].tune(185.0 + 90.0 * turning, 1.3, rate);
        self.body[2].tune(420.0 + 900.0 * open, 0.7, rate);
        self.air[0].tune(700.0 + 1_500.0 * turning, 0.8, rate);
        self.air[1].tune(260.0, 0.7, rate);
        self.wind[0].tune(320.0 + 0.35 * now.q, 0.6, rate);
        self.wind[1].tune(1_300.0, 0.6, rate);
        self.stones[0].tune(62.0, 1.0, rate);
        self.stones[1].tune(340.0, 0.9, rate);
        self.stones[2].tune(2_100.0, 1.4, rate);
        let running = soft(now.rotor * 5.0);
        let engine = self.engine.to(running * (0.34 + 0.40 * now.torque));
        let blades = self.blades.to(turning * turning * (0.16 + 0.20 * outside));
        let windy = self.windy.to(soft(now.q / 900.0) * (0.10 + 0.34 * now.winch * (1.0 - outside)) + 0.30 * now.stall);
        let gravel = self.gravel.to(0.50 * soft(rolling / 9.0));
        let dies = libm::expf(-rate.sample / 0.0045);
        let settles = libm::expf(-rate.sample / 0.0016);
        let falls = libm::expf(-rate.sample / 0.0009);
        // Stones thrown up against the skin, more of them the faster it rolls.
        let often = rolling * 2.4 * rate.sample;
        for i in 0..CHUNK {
            let before = self.round;
            self.round += step;
            if before.floor() != self.round.floor() {
                let which = (self.round as usize) % 4;
                // It misses a little when it idles.
                let even = 1.0 - (1.0 - turning).clamp(0.0, 1.0) * 0.45 * self.luck.chance();
                self.knock += OWN[which] * even;
            }
            self.push += (self.knock - self.push) * (1.0 - settles);
            self.knock *= dies;
            let (pink, white) = (hiss.pink[1][i], hiss.white[1][i]);
            let hit = self.push * (1.0 + 0.5 * white);
            let mut y = (0.95 * self.body[0].low(hit) + 0.80 * self.body[1].band(hit) + (0.16 + 0.42 * open) * self.body[2].band(hit)) * engine.at(i);
            // The drone: the beat itself and what stands on it.
            y += (0.55 * self.hum[0].sine(beat, rate) + 0.26 * self.hum[1].sine(2.0 * beat, rate) + 0.12 * self.hum[2].sine(4.0 * beat, rate)) * blades.at(i) * 0.5;
            // Each blade tears the air as it goes by.
            let near = 1.0 - 2.0 * ((self.round.fract() as f32) - 0.5).abs();
            y += self.air[0].band(white) * (0.35 + 0.65 * near * near) * blades.at(i) * (0.10 + 0.5 * open);
            y += (self.wind[0].low(pink) + 0.35 * self.wind[1].band(white)) * windy.at(i);
            if self.luck.chance() < often {
                self.stone = 0.3 + self.luck.chance();
            }
            self.stone *= falls;
            y += (1.5 * self.stones[0].low(pink) + 0.55 * self.stones[1].band(pink) + 0.50 * self.stones[2].band(self.stone * white)) * gravel.at(i);
            // The exhaust is on the right.
            out[0][i] = 0.92 * y;
            out[1][i] = y;
        }
        if self.round > 4.0e6 {
            self.round -= 4.0e6;
        }
        out
    }
}
