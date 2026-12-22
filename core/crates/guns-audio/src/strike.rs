//! Knocks, thumps and squeals: things that happen once and die away.

use crate::dsp::{CHUNK, Chunk, Filter, Noise, Rate, Turn};
use crate::heard::Cue;

/// Noise through one filter, and a falling note under it. Seconds, hertz.
#[derive(Clone, Copy, Debug, Default)]
struct Knock {
    after: f32,
    /// The noise: pitch, sharpness, level, and how fast it dies.
    noise: [f32; 4],
    /// The note: where it starts and ends, level, and how fast it dies.
    note: [f32; 4],
    /// How loud it is outside, against in the cockpit.
    outside: f32,
}

#[derive(Clone, Copy, Debug)]
struct Live {
    knock: Knock,
    age: f32,
    level: f32,
    filter: Filter,
    turn: Turn,
}

const ROOM: usize = 16;

pub struct Strikes {
    live: [Option<Live>; ROOM],
}

/// Rising in no time at all would click.
const RISE: f32 = 0.002;

impl Strikes {
    pub fn new() -> Strikes {
        Strikes { live: [None; ROOM] }
    }

    pub fn clear(&mut self) {
        self.live = [None; ROOM];
    }

    pub fn cue(&mut self, cue: Cue, firmness: f32) {
        match cue {
            // Uplocks let go, and the doors swing into the wind.
            Cue::GearUnlocked => {
                self.add(
                    1.0,
                    Knock {
                        noise: [420.0, 1.2, 0.32, 0.030],
                        note: [120.0, 80.0, 0.20, 0.07],
                        outside: 0.4,
                        ..Default::default()
                    },
                );
                self.add(1.0, Knock { after: 0.09, noise: [260.0, 0.9, 0.22, 0.05], outside: 0.4, ..Default::default() });
            }
            // Nose, then each side.
            Cue::GearLocked => {
                for (after, level, hz) in [(0.0, 0.8, 520.0), (0.16, 1.0, 430.0), (0.23, 0.9, 390.0)] {
                    let note = [95.0, 62.0, 0.30, 0.09];
                    self.add(level, Knock { after, noise: [hz, 1.3, 0.95, 0.035], note, outside: 0.4 });
                }
            }
            Cue::Touchdown => {
                let hard = 0.45 + 0.55 * firmness.min(2.0);
                // Struts, then what is loose in the cockpit, then rubber spinning up, one side a moment late.
                self.add(
                    hard,
                    Knock { noise: [150.0, 0.7, 0.75, 0.10], note: [72.0, 44.0, 0.55, 0.14], outside: 0.8, ..Default::default() },
                );
                self.add(hard, Knock { after: 0.012, noise: [560.0, 1.1, 0.55, 0.085], outside: 0.5, ..Default::default() });
                for after in [0.0, 0.055] {
                    self.add(1.0, Knock { after, noise: [1_450.0, 5.0, 0.55, 0.09], outside: 3.0, ..Default::default() });
                }
            }
            Cue::Crash => {
                self.add(
                    1.0,
                    Knock { noise: [700.0, 0.6, 1.3, 0.05], note: [90.0, 30.0, 0.8, 0.22], outside: 1.0, ..Default::default() },
                );
                self.add(1.0, Knock { after: 0.01, noise: [230.0, 0.6, 1.6, 0.22], outside: 1.0, ..Default::default() });
            }
            _ => {}
        }
    }

    fn add(&mut self, level: f32, knock: Knock) {
        let new = Live { knock, age: -knock.after, level, filter: Filter::default(), turn: Turn::default() };
        // When there is no room, the one that has gone on longest is the quietest.
        let left = |l: &Option<Live>| l.map_or(f32::INFINITY, |l| l.age);
        if let Some(at) = self.live.iter_mut().max_by(|a, b| left(a).total_cmp(&left(b))) {
            *at = Some(new);
        }
    }

    /// `place` is how loud the cockpit and the outside are.
    pub fn play(&mut self, noise: &mut Noise, place: [f32; 2], rate: Rate) -> Chunk {
        let mut out = [0.0; CHUNK];
        for slot in &mut self.live {
            let Some(l) = slot else { continue };
            let Knock { noise: [hz, q, n, n_dies], note: [from, to, s, s_dies], outside, .. } = l.knock;
            if l.age >= 0.0 {
                let level = l.level * (place[0] + place[1] * outside);
                let fade = |age: f32, dies: f32| if dies > 0.0 { libm::expf(-age / dies) } else { 0.0 };
                let (n_fade, s_fade) = (fade(l.age, n_dies), fade(l.age, s_dies));
                let (n_step, s_step) = (fade(rate.sample, n_dies), fade(rate.sample, s_dies));
                let pitch = to + (from - to) * s_fade * s_fade;
                l.filter.tune(hz, q, rate);
                let (mut a, mut b) = (n * n_fade * level, s * s_fade * level);
                for (i, x) in out.iter_mut().enumerate() {
                    let rise = ((l.age + i as f32 * rate.sample) / RISE).min(1.0);
                    *x += rise * (l.filter.band(noise.next()) * a + l.turn.sine(pitch, rate) * b);
                    a *= n_step;
                    b *= s_step;
                }
            }
            l.age += rate.chunk;
            // Seven times over it is a thousandth of what it was.
            if l.age > 7.0 * n_dies.max(s_dies) {
                *slot = None;
            }
        }
        out
    }
}
