//! Knocks, thumps and squeals: things that happen once and die away.

use crate::dsp::{CHUNK, Chunk, Filter, Noise, Rate, Turn, soft};
use crate::heard::Cue;
use crate::place::Floor;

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
    /// Seconds it takes to rise, when it is not a blow.
    rise: f32,
}

#[derive(Clone, Copy, Debug)]
struct Live {
    knock: Knock,
    age: f32,
    level: f32,
    filter: Filter,
    turn: Turn,
}

const ROOM: usize = 24;

pub struct Strikes {
    live: [Option<Live>; ROOM],
    left: bool,
}

/// Rising in no time at all would click.
const RISE: f32 = 0.002;

impl Strikes {
    pub fn new() -> Strikes {
        Strikes { live: [None; ROOM], left: false }
    }

    pub fn clear(&mut self) {
        self.live = [None; ROOM];
    }

    /// One footfall: the heel strikes, the weight rolls over it, and the toe scuffs. No two are alike, and the
    /// left is not the right.
    fn step(&mut self, floor: Floor, luck: &mut Noise) {
        self.left = !self.left;
        let side = if self.left { 0.93 } else { 1.07 };
        let hard = (0.75 + 0.6 * luck.chance()) * side;
        let bend = side * (0.85 + 0.3 * luck.chance());
        let roll = 0.075 + 0.045 * luck.chance();
        let scuff = 0.4 + 1.2 * luck.chance();
        let mut blow = |after: f32, noise: [f32; 4], note: [f32; 4], rise: f32| {
            let noise = [noise[0] * bend, noise[1], noise[2], noise[3]];
            let note = [note[0] * bend, note[1] * bend, note[2], note[3]];
            self.add(hard, Knock { after, noise, note, outside: 1.0, rise });
        };
        let none = [0.0; 4];
        match floor {
            Floor::Concrete => {
                blow(0.0, [190.0, 0.7, 0.36, 0.013], none, 0.0);
                blow(0.0, [1_050.0, 0.8, 0.30, 0.007], none, 0.0);
                blow(0.001, [3_400.0, 0.6, 0.20, 0.004], none, 0.0);
                blow(roll, [2_300.0, 0.5, 0.11 * scuff, 0.032], none, 0.018);
                blow(roll + 0.02, [420.0, 0.7, 0.14, 0.012], none, 0.0);
            }
            Floor::Lino => {
                blow(0.0, [230.0, 0.8, 0.40, 0.016], none, 0.0);
                blow(0.0, [820.0, 0.9, 0.34, 0.009], none, 0.0);
                blow(0.001, [2_700.0, 0.7, 0.16, 0.004], none, 0.0);
                blow(roll, [560.0, 0.8, 0.20, 0.011], none, 0.0);
                blow(roll, [1_700.0, 0.6, 0.06 * scuff, 0.030], none, 0.016);
            }
            Floor::Grass => {
                blow(0.0, [150.0, 0.6, 0.22, 0.022], none, 0.006);
                blow(0.004, [1_900.0, 0.4, 0.10, 0.050], none, 0.022);
                blow(roll, [3_000.0, 0.4, 0.07 * scuff, 0.055], none, 0.030);
            }
            Floor::Metal => {
                // A tread rings, but it is bolted down and has a boot on it: dull, short, never the same twice.
                blow(0.0, [340.0, 1.6, 0.55, 0.020], none, 0.0);
                blow(0.0, [1_240.0, 3.0, 0.34, 0.024], none, 0.0);
                blow(0.001, [2_650.0, 3.5, 0.20, 0.018], none, 0.0);
                blow(0.001, [4_300.0, 1.0, 0.16, 0.004], [233.0, 229.0, 0.05, 0.05], 0.0);
                blow(roll, [760.0, 2.0, 0.22, 0.015], none, 0.0);
            }
            Floor::Deck => {
                blow(0.0, [230.0, 0.6, 0.10, 0.014], none, 0.004);
                blow(0.0, [640.0, 0.6, 0.075, 0.010], none, 0.003);
                blow(roll, [900.0, 0.5, 0.06 * scuff, 0.028], none, 0.014);
            }
        }
    }

    pub fn cue(&mut self, cue: Cue, firmness: f32, floor: Floor, luck: &mut Noise) {
        let blow = |after: f32, noise: [f32; 4], note: [f32; 4], rise: f32| Knock { after, noise, note, outside: 1.0, rise };
        let none = [0.0; 4];
        match cue {
            Cue::Step => self.step(floor, luck),
            Cue::StairStep => self.step(Floor::Metal, luck),
            // The recordings have the blow; these are what a small microphone misses under it.
            Cue::DoorOpens => self.add(1.0, blow(0.08, [380.0, 0.6, 0.10, 0.22], none, 0.12)),
            Cue::DoorShuts => self.add(1.0, blow(0.0, [110.0, 0.8, 0.50, 0.060], none, 0.004)),
            Cue::Chair => {
                self.add(1.0, blow(0.0, [390.0, 3.5, 0.42, 0.10], none, 0.07));
                self.add(1.0, blow(0.16, [180.0, 1.0, 0.30, 0.025], none, 0.0));
            }
            Cue::BagDown => {
                self.add(1.0, blow(0.0, [120.0, 0.7, 0.55, 0.050], none, 0.005));
                self.add(1.0, blow(0.02, [900.0, 0.5, 0.07, 0.070], none, 0.020));
            }
            Cue::HelmetOn => {
                // Foam dragged over the ears is mostly low, and very near.
                self.add(1.0, blow(0.0, [360.0, 0.6, 0.55, 0.14], none, 0.11));
                self.add(1.0, blow(0.22, [900.0, 0.6, 0.22, 0.10], none, 0.06));
                self.add(1.0, blow(0.62, [3_000.0, 1.3, 0.30, 0.006], [1_900.0, 1_880.0, 0.05, 0.014], 0.0));
            }
            Cue::CanopySealed => {
                self.add(1.0, blow(0.0, [105.0, 0.9, 0.55, 0.060], none, 0.004));
                // The seal fills: a hiss that tightens, and a push on the ears.
                self.add(1.0, blow(0.42, [1_700.0, 0.6, 0.30, 0.30], none, 0.10));
                self.add(1.0, blow(0.62, [3_600.0, 0.9, 0.20, 0.26], none, 0.22));
                self.add(1.0, blow(0.50, none, [46.0, 34.0, 0.45, 0.22], 0.09));
            }
            Cue::PowerOn => {
                self.add(1.0, blow(0.0, [110.0, 0.9, 0.50, 0.050], none, 0.003));
                for (after, hz, level) in
                    [(0.13, 1_500.0, 0.4), (0.21, 2_300.0, 0.3), (0.36, 1_800.0, 0.35), (0.80, 2_600.0, 0.25)]
                {
                    self.add(level, blow(after, [hz, 1.6, 0.25, 0.006], none, 0.0));
                }
                // Glass tubes shaking off their magnetism.
                for (after, level) in [(1.10, 1.0), (1.85, 0.8), (2.70, 0.9)] {
                    self.add(level, blow(after, [240.0, 6.0, 0.18, 0.18], [120.0, 119.0, 0.20, 0.20], 0.02));
                }
            }
            Cue::Toaster => {
                self.add(1.0, blow(0.0, [1_900.0, 0.8, 0.60, 0.008], [418.0, 410.0, 0.12, 0.10], 0.0));
                self.add(1.0, blow(0.001, [500.0, 1.2, 0.45, 0.012], [1_130.0, 1_120.0, 0.06, 0.07], 0.0));
                self.add(0.5, blow(0.055, [1_600.0, 1.0, 0.50, 0.007], [421.0, 415.0, 0.08, 0.06], 0.0));
            }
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
                    self.add(level, Knock { after, noise: [hz, 1.3, 0.95, 0.035], note, outside: 0.4, ..Default::default() });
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
                let rise_time = l.knock.rise.max(RISE);
                l.filter.tune(hz.max(20.0), q.max(0.3), rate);
                let (mut a, mut b) = (n * n_fade * level, s * s_fade * level);
                for (i, x) in out.iter_mut().enumerate() {
                    let rise = soft((l.age + i as f32 * rate.sample) / rise_time);
                    *x += rise * (l.filter.band(noise.next()) * a + l.turn.sine(pitch, rate) * b);
                    a *= n_step;
                    b *= s_step;
                }
            }
            l.age += rate.chunk;
            // Seven times over it is a thousandth of what it was.
            if l.age > 7.0 * n_dies.max(s_dies) + l.knock.rise {
                *slot = None;
            }
        }
        out
    }
}
