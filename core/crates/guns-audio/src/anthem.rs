//! One airman sings the anthem, a long way off, over loudspeakers.
//!
//! She is a real one: see SOURCES.md. Whoever tells the story says how far through she is, and may keep her
//! waiting between phrases but never hurries her: each phrase is played as she sang it. The last note is
//! held for as long as the story stands still in it.
//!
//! Then come the loudspeakers, thin and driven a little too hard, the echo off the grandstand, the wind that
//! carries them, the crowd, and at the end the jets.

use crate::bank::{Bank, Clip, MURMUR, ROAR, Take, Texture};
use crate::dsp::{CHUNK, Chunk, Drift, Filter, Follow, Gain, Rate, Stereo, soft};

/// Where each phrase begins and ends, in seconds of the recording, and its words.
pub const PHRASES: [(f64, f64, &str); 19] = [
    (0.26, 2.30, "O, say"),
    (2.84, 6.04, "can you see"),
    (7.16, 12.50, "by the dawn's early light"),
    (13.14, 18.58, "what so proudly we hailed"),
    (18.84, 23.96, "at the twilight's last gleaming"),
    (24.82, 26.84, "whose broad stripes"),
    (27.50, 30.64, "and bright stars"),
    (31.70, 37.38, "through the perilous fight"),
    (37.96, 43.22, "o'er the ramparts we watched"),
    (43.94, 48.90, "were so gallantly streaming"),
    (49.88, 55.12, "and the rockets' red glare"),
    (55.58, 63.12, "the bombs bursting in air, gave proof"),
    (63.44, 66.16, "through the night"),
    (66.78, 72.84, "that our flag was still there"),
    (73.26, 86.76, "O say does that star-spangled banner yet wave"),
    (87.48, 93.38, "o'er the land of the free"),
    (94.32, 96.78, "and the home"),
    (97.22, 99.38, "of the"),
    (99.84, 105.22, "brave"),
];
/// A little after she is done.
pub const LENGTH: f64 = 106.0;
/// Stand still here and she holds the last note.
pub const HELD: f64 = 102.0;

/// The held note goes round from here, back by one of these, which are the lengths at which it fits itself best.
const ROUND: f64 = 102.2;
const BACK: [f64; 2] = [0.788_187_5, 0.919_812_5];
const JOIN: f64 = 0.22;
/// She may be this far from where the story has her before she is moved.
const ADRIFT: f64 = 1.2;
/// A phrase is begun this much before its first sound.
const EARLY: f64 = 0.02;
/// Seconds that her voice takes to come back off the grandstand, and off whatever stands behind it.
const ECHOES: [f32; 2] = [0.23, 0.51];

#[derive(Clone, Copy, Debug, Default)]
struct Head {
    /// Seconds into the recording.
    at: f64,
    /// Seconds since it took over from the one before.
    age: f64,
}

pub struct Anthem {
    head: Head,
    /// Where it was before the last jump, still fading.
    old: Head,
    round: usize,
    here: Follow,
    over: Follow,
    voice: Gain,
    /// How loud she has been lately, for whoever minds the loudspeakers.
    loud: Follow,
    minded: Gain,
    narrow: [Filter; 4],
    honk: Filter,
    /// What the loudspeakers said lately.
    said: Vec<f32>,
    now: usize,
    far: [Filter; 2],
    carries: Drift,
    gust: Drift,
    crowd: [Texture; 2],
    crowd_gain: Gain,
    /// How near she is to the listener, whether he is in a crowd at all, and what the microphone there takes.
    near: Gain,
    there: Gain,
    sent: Gain,
    stands: Follow,
    people: [Filter; 2],
    wind: [Filter; 2],
    wind_gain: Gain,
    jets: [Texture; 2],
    jets_gain: Gain,
    low: Filter,
}

fn take_at(take: &Take, seconds: f64) -> f32 {
    if seconds <= 0.0 { 0.0 } else { take.at(seconds * take.rate as f64 + 1.0) }
}

impl Anthem {
    pub fn new(rate: Rate) -> Anthem {
        Anthem {
            head: Head { at: 0.0, age: 1.0 },
            old: Head { at: 0.0, age: 1.0 },
            round: 0,
            here: Follow(0.0),
            over: Follow(0.0),
            voice: Gain::default(),
            loud: Follow(0.1),
            minded: Gain::default(),
            narrow: Default::default(),
            honk: Filter::default(),
            said: vec![0.0; (rate.hz * (ECHOES[1] + 0.01)) as usize + CHUNK],
            now: 0,
            far: Default::default(),
            carries: Drift::new(0x1357_2468, 0.35, rate),
            gust: Drift::new(0x8642_7531, 0.22, rate),
            crowd: [51, 52].map(|seed| Texture::new(Clip::Stand, MURMUR, seed, rate)),
            crowd_gain: Gain::default(),
            near: Gain::default(),
            there: Gain::default(),
            sent: Gain::default(),
            stands: Follow(0.0),
            people: Default::default(),
            wind: Default::default(),
            wind_gain: Gain::default(),
            jets: [(Clip::Burner, 61), (Clip::BurnerNear, 62)].map(|(clip, seed)| Texture::new(clip, ROAR, seed, rate)),
            jets_gain: Gain::default(),
            low: Filter::default(),
        }
    }

    fn jump(&mut self, to: f64) {
        self.old = self.head;
        self.head = Head { at: to, age: 0.0 };
    }

    fn sings(&self) -> bool {
        PHRASES.iter().any(|p| (p.0 - EARLY..p.1).contains(&self.head.at))
    }

    /// Move her to where the story is, and give how loud she is: silent between phrases.
    fn follow(&mut self, song: f64) -> f32 {
        let at = self.head.at;
        let sung = |t: f64| PHRASES.iter().find(|p| (p.0..p.1).contains(&t));
        let holding = song > PHRASES[18].0 && song <= HELD + 0.1;
        if self.sings() {
            if holding && at >= ROUND && self.head.age >= JOIN {
                self.round = 1 - self.round;
                self.jump(at - BACK[self.round]);
            } else if song + ADRIFT < at || song > at + ADRIFT && sung(song).is_some() {
                // The story is somewhere else altogether, or begins again.
                self.jump(song);
            }
        } else if let Some(p) = sung(song) {
            // Time for the next, from its start unless that is long past. One that is done is not sung again.
            if at < p.0 - EARLY || at > song + ADRIFT {
                self.jump(if song - p.0 < 0.5 * ADRIFT { p.0 - EARLY } else { song });
            }
        }
        if self.sings() { 1.0 } else { 0.0 }
    }

    /// `song` is in seconds of the recording, `here` how much of a crowd there is, `stand` how near somebody stands
    /// to it, and `over` how near the jets are on top of him. Gives it as somebody hears it who stands there, and as a microphone does. `going` is
    /// false in a pause.
    pub fn play(&mut self, bank: &Bank, [song, here, stand, over]: [f32; 4], going: bool, pink: &[Chunk; 3], rate: Rate) -> (Stereo, Chunk) {
        let mut out = [[0.0; CHUNK]; 2];
        let here = self.here.to(here, 0.6, rate);
        let over = self.over.to(over, 0.25, rate);
        if here < 1e-4 {
            self.head.at = 0.0;
            return (out, [0.0; CHUNK]);
        }

        // Her.
        let mut dry = [0.0; CHUNK];
        if let Some(take) = bank.get(Clip::Anthem) {
            let singing = self.follow(song as f64) * if going { 1.0 } else { 0.0 };
            let gain = self.voice.to(singing);
            let step = if going { rate.sample as f64 } else { 0.0 };
            for (i, x) in dry.iter_mut().enumerate() {
                let to = soft((self.head.age / JOIN) as f32);
                let mut one = take_at(take, self.head.at) * to;
                if to < 1.0 {
                    one += take_at(take, self.old.at) * (1.0 - to);
                }
                *x = one * gain.at(i);
                for head in [&mut self.head, &mut self.old] {
                    // Between phrases she stands and waits, wherever she stopped.
                    if singing > 0.0 {
                        head.at += step;
                    }
                    head.age += step;
                }
            }
        }

        // Somebody minds them, and turns her up where she can hardly be heard and down where she can.
        let level = libm::sqrtf(dry.iter().map(|x| x * x).sum::<f32>() / CHUNK as f32);
        let loud = if level > 0.004 { self.loud.to(level, if level > self.loud.0 { 0.08 } else { 0.9 }, rate) } else { self.loud.0 };
        let minded = self.minded.to(libm::powf(0.12 / (loud + 0.015), 0.55));

        // The loudspeakers.
        self.narrow[0].tune(270.0, 0.8, rate);
        self.narrow[1].tune(220.0, 0.7, rate);
        self.narrow[2].tune(3_300.0, 0.8, rate);
        self.narrow[3].tune(4_200.0, 0.7, rate);
        self.honk.tune(1_150.0, 1.3, rate);
        let said: Chunk = std::array::from_fn(|i| {
            let low = self.narrow[0].high(dry[i] * minded.at(i));
            let x = self.narrow[1].high(low);
            let x = 2.0 * (x + 0.10 * self.honk.band(x));
            let x = x / (1.0 + x.abs());
            let x = self.narrow[2].low(x);
            self.narrow[3].low(x) * 0.28
        });
        // The wind carries them now more and now less, and the far echoes are duller.
        let carries = 1.0 + 0.22 * self.carries.next();
        self.far[0].tune(1_900.0, 0.6, rate);
        self.far[1].tune(1_100.0, 0.6, rate);
        let long = self.said.len();
        let heard: Stereo = {
            let mut both = [[0.0; CHUNK]; 2];
            for (i, x) in said.iter().enumerate() {
                self.said[self.now] = *x;
                let back = |s: f32| self.said[(self.now + long - (s * rate.hz) as usize) % long];
                let first = self.far[0].low(back(ECHOES[0]));
                let second = self.far[1].low(back(ECHOES[1]));
                both[0][i] = carries * (x + 0.38 * first + 0.10 * second);
                both[1][i] = carries * (x + 0.20 * first + 0.24 * second);
                self.now = (self.now + 1) % long;
            }
            both
        };

        let near = self.near.to(here * stand);
        let there = self.there.to(here * self.stands.to(if stand > 0.0 { 1.0 } else { 0.0 }, 0.05, rate));
        let sent = self.sent.to(here);
        // The crowd stands still and hushed, and shouts when the jets go.
        let crowd = self.crowd_gain.to(0.055 + 0.30 * soft(over * 1.3));
        let people: Stereo = std::array::from_fn(|side| self.crowd[side].play(bank, 1.0, rate));
        // Gusts over the grass, and over the microphone.
        let gust = (0.5 + 0.5 * self.gust.next()).clamp(0.05, 1.4);
        let wind = self.wind_gain.to(0.10 * gust);
        // Two of them, straight up, and nothing else can be heard.
        let jets = self.jets_gain.to(2.2 * over * over);
        let roar: Stereo = std::array::from_fn(|side| {
            if jets.is_silent() { [0.0; CHUNK] } else { self.jets[side].play(bank, [0.94, 1.03][side], rate) }
        });
        let mut one = [0.0; CHUNK];
        for (side, out) in out.iter_mut().enumerate() {
            self.people[side].tune(2_600.0, 0.6, rate);
            self.wind[side].tune(240.0 + 160.0 * gust, 0.7, rate);
            for (i, x) in out.iter_mut().enumerate() {
                let air = self.wind[side].low(pink[side][i]);
                let round = self.people[side].low(people[side][i]) * crowd.at(i)
                    + air * wind.at(i)
                    + (0.75 * roar[side][i] + 0.35 * roar[1 - side][i]) * jets.at(i);
                *x = heard[side][i] * near.at(i) + round * there.at(i);
                one[i] += 0.5 * (heard[side][i] + round) * sent.at(i);
            }
        }
        // A microphone in the crowd is one ear, and is swamped by what is near it.
        self.low.tune(140.0, 0.7, rate);
        let one = one.map(|x| {
            let x = 3.0 * self.low.high(x);
            x / (1.0 + x.abs())
        });
        (out, one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ: f32 = 48_000.0;

    /// A recording that says where it is: its level is the second it was made in.
    fn bank() -> Bank {
        let bank = Bank::default();
        bank.give(Clip::Anthem, Take { rate: 1_000.0, samples: (0..106_000).map(|i| (i / 4) as i16).collect() });
        bank
    }

    /// Run a story and keep where she was, thirty times a second.
    fn sung(seconds: f64, story: impl Fn(f64) -> f64) -> Vec<(f64, f64, bool)> {
        let (bank, rate) = (bank(), Rate::new(HZ));
        let mut anthem = Anthem::new(rate);
        let mut out = Vec::new();
        for i in 0..(seconds / rate.chunk as f64) as usize {
            let song = story(i as f64 * rate.chunk as f64);
            let singing = anthem.follow(song) > 0.0;
            anthem.play(&bank, [song as f32, 1.0, 1.0, 0.0], true, &[[0.0; CHUNK]; 3], rate);
            if i % 50 == 0 {
                out.push((song, anthem.head.at, singing));
            }
        }
        out
    }

    #[test]
    fn she_waits_between_phrases_and_never_repeats_or_skips_one() {
        // Two seconds after "O, say" and four after "gleaming".
        let story = |t: f64| {
            let t = t - 1.0;
            let u = if t < 2.5 { t } else { (t - 2.0).max(2.5) };
            (if u < 24.3 { u } else { (u - 4.0).max(24.3) }).max(0.0)
        };
        let heard = sung(60.0, story);
        for w in heard.windows(2) {
            assert!(w[1].1 >= w[0].1 - 1e-6 && w[1].1 - w[0].1 < 1.3, "from {:?} to {:?}", w[0], w[1]);
        }
        for (song, at, singing) in heard {
            if singing {
                assert!((song - at).abs() < 0.12, "{song} {at}");
            }
        }
    }

    #[test]
    fn she_holds_the_last_note_while_the_story_stands_in_it_and_then_lets_go() {
        let heard = sung(24.0, |t| {
            let u = 97.0 + t;
            if u < HELD { u } else { (u - 8.0).max(HELD).min(LENGTH) }
        });
        let holding: Vec<_> = heard.iter().filter(|h| h.0 == HELD).collect();
        assert!(holding.len() > 200 && holding.iter().all(|h| h.2 && h.1 > 101.0 && h.1 < 102.6));
        let last = heard.last().unwrap();
        assert!(last.0 == LENGTH && !last.2 && last.1 >= 105.2, "{last:?}");
    }
}
