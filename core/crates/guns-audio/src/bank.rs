//! Real recordings, and ways to play a few seconds of one for ever.
//!
//! A pack holds clips squeezed as Vorbis; see core/assets/sound/cut.py, which makes them, and SOURCES.md
//! beside it, which says whose they are. They are opened once, away from the audio thread.

use crate::dsp::{CHUNK, Chunk, Noise, Rate, sine};
use std::sync::{Arc, OnceLock};

macro_rules! clips {
    ($($(#[$doc:meta])* $name:ident = $file:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Clip { $($(#[$doc])* $name,)* }
        impl Clip {
            pub const ALL: [Clip; [$($file),*].len()] = [$(Clip::$name),*];
            pub const fn file(self) -> &'static str {
                match self { $(Clip::$name => $file,)* }
            }
        }
    };
}

clips! {
    Cabin = "cabin",
    CabinCalm = "cabin-calm",
    CabinHard = "cabin-hard",
    CabinPull = "cabin-pull",
    Idle = "idle",
    Dry = "dry",
    Burner = "burner",
    BurnerNear = "burner-near",
    Moan1 = "moan-1",
    Moan2 = "moan-2",
    Moan3 = "moan-3",
    /// The small turbine that starts the engines.
    Apu = "apu",
    Breath1 = "breath-1",
    Breath2 = "breath-2",
    Breath3 = "breath-3",
    Breath4 = "breath-4",
    HeloHover = "helo-hover",
    HeloGround = "helo-ground",
    /// Blow after blow of a rotor running into its own wake, each on its beat.
    HeloSlap = "helo-slap",
    HeloCabin = "helo-cabin",
    HeloCruise = "helo-cruise",
    Geese = "geese",
    Cranes = "cranes",
    Gulls = "gulls",
    Dawn = "dawn",
    Building = "building",
    Crowd = "crowd",
    Kit = "kit",
    Cart = "cart",
    Line = "line",
    Racks = "racks",
    Crew = "crew",
    OldJet = "old-jet",
    DoorShut = "door-shut",
    DoorBar = "door-bar",
    Latch = "latch",
    Buckle1 = "buckle-1",
    Buckle2 = "buckle-2",
    Buckle3 = "buckle-3",
    Clink = "clink",
    SetDown = "set-down",
    Step1 = "step-1",
    Step2 = "step-2",
    Step3 = "step-3",
    Step4 = "step-4",
    Step5 = "step-5",
    Step6 = "step-6",
    Grit1 = "grit-1",
    Grit2 = "grit-2",
    /// An airman sings, from beginning to end: see [`crate::anthem`]. And a stadium full of people.
    Anthem = "anthem",
    Stand = "stand",
    /// Somebody on the radio. No pack has one yet.
    Voice = "voice",
}

const CLIPS: usize = Clip::ALL.len();

/// One clip as plain samples.
#[derive(Debug)]
pub struct Take {
    pub rate: f32,
    pub samples: Vec<i16>,
}

/// Clips as they arrive. Whoever opens them and whoever plays them never wait for each other: a clip that
/// has not come yet is silent.
#[derive(Debug)]
pub struct Bank([OnceLock<Take>; CLIPS]);

impl Default for Bank {
    fn default() -> Bank {
        Bank(std::array::from_fn(|_| OnceLock::new()))
    }
}

impl Bank {
    pub fn give(&self, clip: Clip, take: Take) {
        // A clip given twice stays as it was.
        let _ = self.0[clip as usize].set(take);
    }

    pub fn get(&self, clip: Clip) -> Option<&Take> {
        self.0[clip as usize].get().filter(|t| t.samples.len() > 1_000)
    }

    /// Open every clip in a pack. Slow: a second of sound takes about a millisecond.
    pub fn open(&self, pack: &[u8]) -> Result<(), String> {
        for (clip, bytes) in clips_in(pack)? {
            self.give(clip, unsqueeze(bytes)?);
        }
        Ok(())
    }
}

/// The clips in a pack, still squeezed. A name this build does not know is passed over.
pub fn clips_in(pack: &[u8]) -> Result<Vec<(Clip, &[u8])>, String> {
    let damaged = || "the sound pack is damaged".to_string();
    let word = |at: usize| {
        let bytes = pack.get(at..at + 4).ok_or_else(damaged)?;
        Ok::<usize, String>(u32::from_le_bytes(bytes.try_into().map_err(|_| damaged())?) as usize)
    };
    if pack.get(..4) != Some(b"GSND") {
        return Err(damaged());
    }
    let mut out = Vec::new();
    for i in 0..word(4)? {
        let entry = 8 + 24 * i;
        let name = pack.get(entry..entry + 16).ok_or_else(damaged)?;
        let (at, long) = (word(entry + 16)?, word(entry + 20)?);
        let bytes = at.checked_add(long).and_then(|end| pack.get(at..end)).ok_or_else(damaged)?;
        let known = |c: &Clip| name.strip_prefix(c.file().as_bytes()).is_some_and(|rest| rest.iter().all(|b| *b == 0));
        out.extend(Clip::ALL.into_iter().find(known).map(|clip| (clip, bytes)));
    }
    Ok(out)
}

/// One squeezed clip as samples.
pub fn unsqueeze(bytes: &[u8]) -> Result<Take, String> {
    let failed = |e: lewton::VorbisError| e.to_string();
    let mut reader = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes)).map_err(failed)?;
    let mut samples = Vec::new();
    while let Some(more) = reader.read_dec_packet_itl().map_err(failed)? {
        samples.extend(more);
    }
    Ok(Take { rate: reader.ident_hdr.audio_sample_rate as f32, samples })
}

impl Take {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.rate
    }

    /// The wave between samples, through four of them.
    pub(crate) fn at(&self, place: f64) -> f32 {
        let i = place as usize;
        let t = (place - i as f64) as f32;
        let s = |k: usize| self.samples.get((i + k).wrapping_sub(1)).copied().unwrap_or(0) as f32;
        let (a, b, c, d) = (s(0), s(1), s(2), s(3));
        let bend = 0.5 * (c - a) + t * (a - 2.5 * b + 2.0 * c - 0.5 * d + t * (1.5 * (b - c) + 0.5 * (d - a)));
        (b + t * bend) / 32_768.0
    }
}

/// How a texture is cut up: seconds that a scrap lasts, at least and at most, and that two of them overlap.
#[derive(Clone, Copy, Debug)]
pub struct Weave {
    pub scrap: [f32; 2],
    pub overlap: f32,
}

/// Long scraps for a steady roar, whose slow life is worth keeping.
pub const ROAR: Weave = Weave { scrap: [1.6, 3.4], overlap: 0.45 };
/// Short ones for people, so that no word survives.
pub const MURMUR: Weave = Weave { scrap: [0.24, 0.55], overlap: 0.11 };

#[derive(Clone, Copy, Debug, Default)]
struct Scrap {
    /// In samples of the clip.
    place: f64,
    age: f32,
    long: f32,
}

/// A few seconds of a clip made to last for ever. Scraps from random places are laid over each other, and no
/// scrap starts near where one of the last few did, so the ear finds no loop to follow.
#[derive(Clone, Copy, Debug)]
pub struct Texture {
    clip: Clip,
    weave: Weave,
    scraps: [Scrap; 2],
    turn: usize,
    lately: [f32; 3],
    luck: Noise,
    begun: bool,
}

impl Texture {
    pub fn new(clip: Clip, weave: Weave, seed: u32, rate: Rate) -> Texture {
        let luck = Noise::new(seed ^ (clip as u32 + 1).wrapping_mul(0x9e37_79b9), rate);
        Texture { clip, weave, scraps: Default::default(), turn: 0, lately: [-9.0; 3], luck, begun: false }
    }

    fn next_scrap(&mut self, take: &Take, speed: f32) -> Scrap {
        let [least, most] = self.weave.scrap;
        let all = take.seconds();
        let long = (least + (most - least) * self.luck.chance()).min(all / speed * 0.6).max(2.0 * self.weave.overlap + 0.01);
        let last_start = (all - long * speed - 0.02).max(0.0);
        // The best of a few throws: the farthest from where the last ones began.
        let mut best = (0.0, -1.0);
        for _ in 0..5 {
            let start = self.luck.chance() * last_start;
            let apart = self.lately.iter().fold(f32::INFINITY, |m, was| m.min((start - was).abs()));
            if apart > best.1 {
                best = (start, apart);
            }
        }
        self.lately.rotate_right(1);
        self.lately[0] = best.0;
        Scrap { place: (best.0 * take.rate) as f64 + 1.0, age: 0.0, long }
    }

    /// The next chunk, at a speed that also moves its pitch. Silent until the clip has come.
    pub fn play(&mut self, bank: &Bank, speed: f32, rate: Rate) -> Chunk {
        let mut out = [0.0; CHUNK];
        let Some(take) = bank.get(self.clip) else { return out };
        let speed = speed.clamp(0.05, 4.0);
        if !std::mem::replace(&mut self.begun, true) {
            // As if it had been going for a while.
            self.scraps[0] = self.next_scrap(take, speed);
            self.scraps[0].age = self.weave.overlap;
        }
        let step = (take.rate * speed * rate.sample) as f64;
        let overlap = self.weave.overlap;
        for scrap in &mut self.scraps {
            if scrap.long == 0.0 {
                continue;
            }
            let fade = |age: f32| {
                sine(0.25 * (age / overlap).clamp(0.0, 1.0)) * sine(0.25 * ((scrap.long - age) / overlap).clamp(0.0, 1.0))
            };
            let (from, to) = (fade(scrap.age), fade(scrap.age + rate.chunk));
            for (i, x) in out.iter_mut().enumerate() {
                *x += take.at(scrap.place) * (from + (to - from) * i as f32 / CHUNK as f32);
                scrap.place += step;
            }
            scrap.age += rate.chunk;
        }
        if self.scraps[self.turn].age >= self.scraps[self.turn].long - overlap {
            self.turn = 1 - self.turn;
            self.scraps[self.turn] = self.next_scrap(take, speed);
        }
        out
    }
}

/// A clip with a beat, made to last for ever without losing it. It is told how many beats have gone by, and
/// every scrap it takes starts on a whole beat of the recording, so that all of them strike together.
#[derive(Clone, Copy, Debug)]
pub struct Beating {
    clip: Clip,
    scraps: [Beats; 2],
    turn: usize,
    lately: [f32; 3],
    luck: Noise,
    begun: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Beats {
    /// What to take from the count of beats to have a place in the recording.
    less: f64,
    age: f32,
    long: f32,
}

const JOIN: f32 = 0.30;

impl Beating {
    pub fn new(clip: Clip, seed: u32, rate: Rate) -> Beating {
        let luck = Noise::new(seed ^ (clip as u32 + 1).wrapping_mul(0x9e37_79b9), rate);
        Beating { clip, scraps: Default::default(), turn: 0, lately: [-99.0; 3], luck, begun: false }
    }

    fn next_scrap(&mut self, all: f32, beats: f64) -> Beats {
        let long = (1.4 + 1.8 * self.luck.chance()).min(0.4 * all / crate::helo::BEAT);
        // Room for a rotor at a little over full speed.
        let last = (all - (long * 1.15) * crate::helo::BEAT - 2.0).max(1.0);
        let mut best = (1.0, -1.0);
        for _ in 0..5 {
            let start = 1.0 + (self.luck.chance() * last).floor();
            let apart = self.lately.iter().fold(f32::INFINITY, |m, was| m.min((start - was).abs()));
            if apart > best.1 {
                best = (start, apart);
            }
        }
        self.lately.rotate_right(1);
        self.lately[0] = best.0;
        Beats { less: beats.floor() - best.0 as f64, age: 0.0, long }
    }

    /// The next chunk, from a count of beats on, `step` of a beat for each sample.
    pub fn play(&mut self, bank: &Bank, beats: f64, step: f64, rate: Rate) -> Chunk {
        let mut out = [0.0; CHUNK];
        let Some(take) = bank.get(self.clip) else { return out };
        let all = take.seconds() * crate::helo::BEAT;
        if !std::mem::replace(&mut self.begun, true) {
            self.scraps[0] = self.next_scrap(all, beats);
            self.scraps[0].age = JOIN;
        }
        let each = take.rate as f64 / crate::helo::BEAT as f64;
        for s in &self.scraps {
            if s.long == 0.0 {
                continue;
            }
            // They beat together, so they add up as one sound does and not as two.
            let fade = |age: f32| (age / JOIN).clamp(0.0, 1.0) * ((s.long - age) / JOIN).clamp(0.0, 1.0);
            let (from, to) = (fade(s.age), fade(s.age + rate.chunk));
            for (i, x) in out.iter_mut().enumerate() {
                let place = (beats + step * i as f64 - s.less) * each + 1.0;
                *x += take.at(place) * (from + (to - from) * i as f32 / CHUNK as f32);
            }
        }
        self.scraps.iter_mut().for_each(|s| s.age += rate.chunk);
        if self.scraps[self.turn].age >= self.scraps[self.turn].long - JOIN {
            self.turn = 1 - self.turn;
            self.scraps[self.turn] = self.next_scrap(all, beats);
        }
        out
    }
}

/// A clip played through once.
#[derive(Clone, Copy, Debug)]
pub struct Once {
    pub clip: Clip,
    place: f64,
    speed: f32,
    pub level: f32,
    /// Seconds to come and to go: a clip is cut out of something longer.
    pub edges: [f32; 2],
    /// Seconds before it begins.
    pub wait: f32,
}

impl Once {
    pub fn new(clip: Clip, speed: f32, level: f32) -> Once {
        Once { clip, place: 1.0, speed, level, edges: [0.06, 0.06], wait: 0.0 }
    }

    /// One blow, which has to start at once.
    pub fn blow(clip: Clip, speed: f32, level: f32) -> Once {
        Once { edges: [0.002, 0.12], ..Once::new(clip, speed, level) }
    }

    /// Adds the next chunk. False once it is over.
    pub fn play(&mut self, bank: &Bank, out: &mut Chunk, rate: Rate) -> bool {
        if self.wait > 0.0 {
            self.wait -= rate.chunk;
            return true;
        }
        let Some(take) = bank.get(self.clip) else { return false };
        let step = (take.rate * self.speed * rate.sample) as f64;
        let all = take.samples.len() as f64;
        let [come, go] = self.edges.map(|e| (e * take.rate).max(1.0) as f64);
        for x in out.iter_mut() {
            let edge = (self.place / come).min((all - self.place) / go).clamp(0.0, 1.0) as f32;
            *x += take.at(self.place) * edge * edge * (3.0 - 2.0 * edge) * self.level;
            self.place += step;
        }
        self.place < all
    }
}

/// Shared by whoever opens packs and whoever plays them.
pub type Shared = Arc<Bank>;

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    #[test]
    fn a_damaged_pack_is_refused() {
        assert!(clips_in(b"").is_err() && clips_in(b"GSNX\x01\0\0\0").is_err() && clips_in(b"GSND\x05\0\0\0abc").is_err());
        assert!(clips_in(b"GSND\0\0\0\0").unwrap().is_empty());
    }

    /// A clip whose samples say where they are: a texture may not come back to a place too soon, and must
    /// stay as loud as the clip.
    #[test]
    fn a_texture_is_steady_and_does_not_circle() {
        let bank = Bank::default();
        let mut noise = Noise::new(5, Rate::new(RATE));
        let samples: Vec<i16> = (0..320_000).map(|_| (noise.next() * 8_000.0) as i16).collect();
        bank.give(Clip::Cabin, Take { rate: 32_000.0, samples });
        let mut texture = Texture::new(Clip::Cabin, ROAR, 1, Rate::new(RATE));
        let mut starts = Vec::new();
        let mut levels = Vec::new();
        for i in 0..(120.0 * RATE) as usize / CHUNK {
            let turn = texture.turn;
            let chunk = texture.play(&bank, 1.0, Rate::new(RATE));
            if i % 150 == 0 {
                levels.push(0.0f32);
            }
            *levels.last_mut().unwrap() += chunk.iter().map(|x| x * x).sum::<f32>();
            if texture.turn != turn {
                starts.push(texture.lately[0]);
            }
        }
        assert!(starts.len() > 30);
        for w in starts.windows(4) {
            assert!(w[..3].iter().all(|was| (was - w[3]).abs() > 0.15), "{w:?}");
        }
        let (least, most) = levels.iter().fold((f32::MAX, 0.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(most / least < 1.8, "{least} {most}");
    }
}
