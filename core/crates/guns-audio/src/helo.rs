//! The helicopter, from beside it and from inside.
//!
//! A rotor is heard as beats, so nothing here may blur them. The recordings have been moved in time until every
//! blade passes exactly on the beat (see cut.py), and here they are read by how far the rotor has turned: scraps
//! from anywhere in one fit together, and all of it speeds up and slows down with the blades.
//!
//! The slap is a thing apart. A blade that runs into the air left churning by the one before it cracks like a
//! whip, and that happens most on the way down to land, when the rotor sinks at the pace of its own wake. So
//! single blows from a real Black Hawk's approach are laid on the blades one at a time, no two alike, as hard as
//! the flight says.
//!
//! Inside, the gearbox overhead sings at a thousand hertz and the blades are more felt than heard.

use crate::bank::{Bank, Beating, Clip, ROAR, Weave};
use crate::dsp::{CHUNK, Chunk, Filter, Follow, Gain, Noise, Rate, Stereo, Turn, soft};
use crate::place::Bed;
use crate::synth::{Hiss, Now};

/// The note of the gears when the air alone turns the rotor, at the speed it falls steadily with, and what the note does
/// with the rotor's speed. A real one goes up and down with it exactly; this goes three times as far, so that anybody
/// hears a twentieth more. In a flare it climbs some six semitones, and it is half way back when it is time to pull.
const SONG: f32 = 415.0;
const STEADY: f32 = 1.02;

pub fn song(rotor: f32) -> f32 {
    let r = rotor / STEADY;
    SONG * r * r * r
}

/// Blades a second at full speed: four, at 27 radians a second.
pub const BEAT: f32 = 4.0 * 27.0 / core::f32::consts::TAU;
/// A blow begins this much of a beat before the blade is on it, and is over after this much.
const BEFORE: f64 = 0.12;
const LASTS: f64 = 0.62;

/// One real blow being played.
#[derive(Clone, Copy, Debug)]
struct Blow {
    /// The beat of the recording it comes from, and how far into it.
    from: f64,
    into: f64,
    level: f32,
}

#[derive(Clone, Copy, Debug)]
struct Blows {
    now: [Option<Blow>; 2],
    blade: usize,
    luck: Noise,
}

impl Blows {
    /// A blade is about to pass.
    fn strike(&mut self, beats: usize, level: f32) {
        self.blade = (self.blade + 1) % 4;
        // No four blades are quite alike, and it is the same one that is loud each time round.
        let own = [1.0, 0.86, 1.08, 0.94][self.blade];
        let from = 1.0 + (self.luck.chance() * beats.saturating_sub(3) as f32) as i32 as f64;
        let blow = Blow { from, into: 0.0, level: level * own * (0.85 + 0.3 * self.luck.chance()) };
        let at = usize::from(self.now[0].is_some());
        self.now[at] = Some(blow);
    }
}

pub struct Helo {
    /// Blades that have gone by.
    beats: f64,
    ground: [Beating; 2],
    hover: [Beating; 2],
    ground_gain: Gain,
    hover_gain: Gain,
    blows: Blows,
    blow_gain: Gain,
    /// The push of air under each blade: low, and round.
    thump: Turn,
    thumped: f32,
    thump_gain: Gain,
    cabin: Bed,
    cruise: Bed,
    dull: [Filter; 2],
    throb: [Filter; 2],
    throb_gain: Gain,
    rattle: Filter,
    winch: [Turn; 2],
    winch_gain: Gain,
    water: [Filter; 2],
    water_gain: Gain,
    gulls: Bed,
    ship: [Filter; 2],
    ship_gain: Gain,
    song: [Turn; 3],
    song_gain: Gain,
}

impl Helo {
    pub fn new(rate: Rate) -> Helo {
        let pair = |clip, seed: u32| [Beating::new(clip, seed, rate), Beating::new(clip, seed ^ 0x3c3c_a5a5, rate)];
        Helo {
            beats: 0.0,
            ground: pair(Clip::HeloGround, 31),
            hover: pair(Clip::HeloHover, 32),
            ground_gain: Gain::default(),
            hover_gain: Gain::default(),
            blows: Blows { now: [None; 2], blade: 0, luck: Noise::new(0x5151_7373, rate) },
            blow_gain: Gain::default(),
            thump: Turn(0.0),
            thumped: 0.0,
            thump_gain: Gain::default(),
            cabin: Bed::new(Clip::HeloCabin, ROAR, 33, rate),
            cruise: Bed::new(Clip::HeloCruise, ROAR, 34, rate),
            dull: Default::default(),
            throb: Default::default(),
            throb_gain: Gain::default(),
            rattle: Filter::default(),
            winch: Default::default(),
            winch_gain: Gain::default(),
            water: Default::default(),
            water_gain: Gain::default(),
            gulls: Bed::new(Clip::Gulls, Weave { scrap: [1.4, 2.6], overlap: 0.10 }, 35, rate),
            ship: Default::default(),
            ship_gain: Gain::default(),
            song: [Turn(0.0); 3],
            song_gain: Gain::default(),
        }
    }

    /// Both sides of the door: how loud it is wanted `inside` and `outside`, and how far going past bends its pitch.
    pub fn play(
        &mut self,
        bank: &Bank,
        now: &Now,
        [inside, outside]: [bool; 2],
        bend: f32,
        hiss: &Hiss,
        rate: Rate,
    ) -> [Stereo; 2] {
        let mut out = [[0.0; CHUNK]; 2];
        let mut cabin = [[0.0; CHUNK]; 2];
        let turning = now.rotor;
        let step = (turning * bend * BEAT * rate.sample) as f64;
        let begun = self.beats;
        self.beats += step * CHUNK as f64;

        // The blows, and the push under them.
        let slapping = self.blow_gain.to(1.0);
        let hard = 0.10 * now.lift + 1.35 * now.slap;
        let length = bank.get(Clip::HeloSlap).map(|t| (t.seconds() * BEAT) as usize);
        let mut blows = [0.0; CHUNK];
        let mut thumps = [0.0; CHUNK];
        let push = self.thump_gain.to(turning * (0.07 * now.lift + 0.14 * now.slap + 0.14 * now.stall));
        let dies = libm::expf(-rate.sample / 0.014);
        for i in 0..CHUNK {
            let (before, after) = (begun + step * i as f64, begun + step * (i + 1) as f64);
            if let Some(length) = length
                && (before + BEFORE).floor() != (after + BEFORE).floor()
            {
                self.blows.strike(length, hard);
            }
            if before.floor() != after.floor() {
                (self.thumped, self.thump) = (1.0, Turn(0.0));
            }
            self.thumped *= dies;
            thumps[i] = self.thump.sine(64.0, rate) * self.thumped * push.at(i);
            for slot in &mut self.blows.now {
                let Some(b) = slot else { continue };
                let edge = (b.into / 0.03).min((LASTS - b.into) / 0.30).clamp(0.0, 1.0) as f32;
                if let Some(take) = bank.get(Clip::HeloSlap) {
                    let place = (b.from - BEFORE + b.into) / BEAT as f64 * take.rate as f64;
                    blows[i] += take.at(place) * edge * b.level * slapping.at(i);
                }
                b.into += step;
                if b.into >= LASTS {
                    *slot = None;
                }
            }
        }

        if outside {
            // On its wheels with the blades flat, or holding itself up.
            let up = soft((now.lift - 0.35) / 0.45);
            let level = turning * turning * (0.62 + 0.30 * now.torque);
            let ground = self.ground_gain.to(0.62 * level * libm::sqrtf(1.0 - up));
            let hover = self.hover_gain.to(0.80 * level * libm::sqrtf(up));
            for (beating, gain) in [(&mut self.ground, ground), (&mut self.hover, hover)] {
                if gain.is_silent() {
                    continue;
                }
                let [a, b] = beating.each_mut().map(|b| b.play(bank, begun, step, rate));
                for (side, x) in out.iter_mut().enumerate() {
                    let (mine, theirs) = if side == 0 { (&a, &b) } else { (&b, &a) };
                    for (i, x) in x.iter_mut().enumerate() {
                        *x += (0.8 * mine[i] + 0.6 * theirs[i]) * gain.at(i);
                    }
                }
            }
            for x in &mut out {
                for (i, x) in x.iter_mut().enumerate() {
                    *x += blows[i] + 0.8 * thumps[i];
                }
            }
        }

        // A ship: gulls round it, and the low breath of its fans and funnel.
        let ship = self.ship_gain.to(0.10 * now.ship);
        if outside && !ship.is_silent() {
            self.gulls.add(&mut out, bank, 0.05 * now.ship, 1.0, [500.0, 9_000.0], 0.8, rate);
            self.ship[0].tune(95.0, 1.5, rate);
            self.ship[1].tune(340.0, 0.7, rate);
            for i in 0..CHUNK {
                let pink = hiss.pink[2][i];
                let y = (self.ship[0].band(pink) + 0.4 * self.ship[1].band(pink)) * ship.at(i);
                out[0][i] += y;
                out[1][i] += y;
            }
        }

        if inside {
            let fast = soft((now.q - 150.0) / 800.0);
            let level = turning * (0.72 + 0.22 * now.torque);
            let all = [24.0, 9_000.0];
            self.cabin.add(&mut cabin, bank, 0.80 * level * libm::sqrtf(1.0 - fast), turning, all, 0.4, rate);
            self.cruise.add(&mut cabin, bank, 0.90 * level * libm::sqrtf(fast), turning, all, 0.4, rate);
            // Through the roof the blow has no edge left: a knock in the chest, and what is loose answers.
            self.dull.iter_mut().for_each(|f| f.tune(520.0, 0.7, rate));
            self.throb[0].tune(75.0, 0.8, rate);
            self.throb[1].tune(210.0, 0.9, rate);
            self.rattle.tune(1_150.0, 1.6, rate);
            let shaken = 0.10 * now.lift + 0.55 * now.slap + 0.90 * now.stall;
            let throb = self.throb_gain.to(shaken * turning);
            let winch = self.winch_gain.to(0.012 * now.winch);
            for i in 0..CHUNK {
                let beat = ((begun + step * i as f64).fract() as f32 - 0.0).min(1.0);
                // Hard at the blade and gone by half way to the next.
                let swell = libm::expf(-beat * 5.0);
                let pink = hiss.pink[2][i];
                let mut y = self.throb[0].low(pink) * swell * 1.6 + self.throb[1].band(pink) * swell * 0.7;
                y += self.rattle.band(hiss.white[2][i]) * swell * swell * 0.05;
                let blow = self.dull[0].low(blows[i]);
                y = y * throb.at(i) + 0.75 * self.dull[1].low(blow) + 2.0 * thumps[i];
                y += (self.winch[0].sine(388.0, rate) + 0.5 * self.winch[1].sine(1_166.0, rate)) * winch.at(i);
                cabin[0][i] += y;
                cabin[1][i] += y;
            }
        }

        // The engines have gone quiet, and what is left has a note of its own.
        let singing = self.song_gain.to(0.060 * now.free * turning.min(1.0));
        if !singing.is_silent() {
            let note = song(turning) * bend;
            for i in 0..CHUNK {
                let [low, second, third] = &mut self.song;
                let y = (low.sine(note, rate) + 0.42 * second.sine(2.0 * note, rate) + 0.16 * third.sine(3.0 * note, rate)) * singing.at(i);
                for side in cabin.iter_mut().chain(out.iter_mut()) {
                    side[i] += y;
                }
            }
        }

        // Water against the hull.
        let water = self.water_gain.to(0.20 * now.afloat);
        if !water.is_silent() {
            self.water[0].tune(420.0, 0.7, rate);
            self.water[1].tune(1_900.0, 0.5, rate);
            for (i, white) in hiss.white[1].iter().enumerate() {
                let y = (self.water[0].band(*white) + 0.5 * self.water[1].band(*white)) * water.at(i);
                for side in out.iter_mut().chain(cabin.iter_mut()) {
                    side[i] += y;
                }
            }
        }
        [cabin, out]
    }
}

/// Many jets going the same way at once, a long way up or off: felt through whatever one is sitting on well before
/// it is heard, then a roar with no front or back to it, that goes on after they have gone.
pub struct Many {
    low: [Filter; 3],
    low_gain: Gain,
    jets: [Bed; 5],
    sway: [crate::dsp::Drift; 5],
    loose: Filter,
    loose_gain: Gain,
    /// The air is behind the floor, however suddenly they go.
    late: Follow,
}

impl Many {
    pub fn new(rate: Rate) -> Many {
        let bed = |clip, seed| Bed::new(clip, ROAR, seed, rate);
        Many {
            low: Default::default(),
            low_gain: Gain::default(),
            jets: [bed(Clip::Dry, 41), bed(Clip::Burner, 42), bed(Clip::Dry, 43), bed(Clip::BurnerNear, 44), bed(Clip::Dry, 45)],
            sway: std::array::from_fn(|i| crate::dsp::Drift::new(0x6161_1111 + 97 * i as u32, 0.11 + 0.05 * i as f32, rate)),
            loose: Filter::default(),
            loose_gain: Gain::default(),
            late: Follow(0.0),
        }
    }

    /// `near` runs from 0, nothing yet, to 1, all of them at once. Gives what comes through the floor, which nothing on
    /// the ears keeps out, and what comes through the air.
    pub fn play(&mut self, bank: &Bank, near: f32, hiss: &Hiss, rate: Rate) -> (Chunk, Stereo) {
        let mut air = [[0.0; CHUNK]; 2];
        // The floor has it from the start; the ears only from about half way.
        let felt = libm::powf(near, 0.7);
        let heard = soft((self.late.to(near, 0.9, rate) - 0.30) / 0.70);
        self.low[0].tune(38.0, 0.8, rate);
        self.low[1].tune(82.0, 1.0, rate);
        // A floor carries little above this.
        self.low[2].tune(130.0, 0.7, rate);
        self.loose.tune(700.0, 2.0, rate);
        let roll = 1.0 + 0.12 * self.sway[0].next();
        let low = self.low_gain.to(0.95 * felt * roll);
        let loose = self.loose_gain.to(0.030 * soft((near - 0.45) / 0.4) * roll);
        let through: Chunk = std::array::from_fn(|i| {
            let pink = hiss.pink[2][i];
            let floor = self.low[0].low(pink) + 0.55 * self.low[1].band(pink);
            self.low[2].low(floor) * low.at(i) + self.loose.band(hiss.white[2][i]) * loose.at(i)
        });
        // Each a different way off, at its own pitch, and never in step.
        for (k, jet) in self.jets.iter_mut().enumerate() {
            let sway = 1.0 + 0.16 * self.sway[k].next();
            let speed = [0.72, 0.81, 0.93, 0.88, 1.04][k];
            let mut one = [[0.0; CHUNK]; 2];
            let top = 700.0 + 8_000.0 * heard;
            jet.add(&mut one, bank, 0.42 * heard * sway.max(0.2), speed, [30.0, top], 0.9, rate);
            let lean = [0.2, 0.85, 0.5, 0.35, 0.7][k];
            for (side, share) in [1.0 - lean, lean].into_iter().enumerate() {
                let share = libm::sqrtf(share);
                air[side].iter_mut().zip(&one[side]).for_each(|(x, y)| *x += y * share);
            }
        }
        (through, air)
    }
}
