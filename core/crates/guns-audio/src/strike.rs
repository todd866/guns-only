//! Knocks, thumps and squeals: things that happen once and die away.

use crate::dsp::{CHUNK, Chunk, Stereo, Filter, Noise, Rate, Turn, soft};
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

/// A passing round has a short pressure front and a trailing rush of air.
/// No vibration through the mount and no knock on the airframe.
#[derive(Default)]
struct Passing {
    pending: usize,
    // Hold the bearing and level of each picture until its last round.
    queue: [[f32; 2]; 12],
    wait: f32,
    side: f32,
    level: f32,
    air: f32,
    snap: Filter,
    wake: Filter,
}

impl Passing {
    fn play(&mut self, out: &mut Stereo, luck: &mut Noise, outside: f32, rate: Rate) -> bool {
        if self.pending == 0 && self.air < 0.0001 {
            if self.air > 0.0 { *self = Self::default(); }
            return false;
        }
        let interval = rate.hz * 0.010;
        let fade = libm::expf(-rate.sample / 0.009);
        let gain = 0.52 + 0.32 * outside;
        self.snap.tune(2_600.0 + 1_600.0 * outside, 0.84, rate);
        self.wake.tune(900.0 + 2_500.0 * self.air, 0.95, rate);
        let [left, right] = out;
        for (l, r) in left.iter_mut().zip(right) {
            if self.pending > 0 && self.wait <= 0.0 {
                self.pending -= 1;
                self.wait += interval;
                let [side, level] = self.queue[0];
                self.queue.copy_within(1..=self.pending, 0);
                self.side = side;
                self.level = level * (0.88 + 0.24 * luck.chance());
                self.air = 1.0;
            }
            // Two opposing edges, followed by a fall in both level and pitch.
            let age = (interval - self.wait) * rate.sample;
            let pulse = if age < 0.00032 { 1.0 } else if age < 0.00072 { -0.8 } else { 0.0 };
            let front = self.snap.band(pulse);
            let wake = self.wake.band(luck.next() * self.air);
            let sample = gain * self.level * (1.6 * front + 0.8 * wake);
            *l += sample * (1.0 - 0.68 * self.side);
            *r += sample * (1.0 + 0.68 * self.side);
            self.wait = (self.wait - 1.0).max(-0.99);
            self.air *= fade;
        }
        true
    }
}

pub struct Strikes {
    passing: Passing,
    slip: Noise,
    cover: [Filter; 2],
    live: [Option<Live>; ROOM],
    left: bool,
}

/// Rising in no time at all would click.
const RISE: f32 = 0.002;

impl Strikes {
    pub fn new(rate: Rate) -> Strikes {
        Strikes {
            cover: Default::default(), passing: Passing::default(), slip: Noise::new(0x52_c3_7a_19, rate),
            live: [None; ROOM], left: false,
        }
    }

    pub fn clear(&mut self) {
        self.cover = Default::default();
        self.passing = Passing::default();
        self.live = [None; ROOM];
    }

    pub fn passing(&mut self, count: u32, side: f32, gain: f32) {
        let pass = &mut self.passing;
        let end = pass.pending + (count as usize).min(pass.queue.len() - pass.pending);
        pass.queue[pass.pending..end].fill([side, gain]);
        pass.pending = end;
    }

    pub fn stop_passes(&mut self) {
        self.passing.pending = 0;
    }

    pub fn passes(&mut self, outside: f32, rate: Rate) -> Stereo {
        let mut out = [[0.0; CHUNK]; 2];
        let firing = self.passing.play(&mut out, &mut self.slip, outside, rate);
        if firing {
            // Link the two ears so overlapping bursts can't pull the image
            // off centre or drive the limiter on a warning or the engines.
            for cover in &mut self.cover { cover.tune(3_200.0 + outside * 4_600.0, 0.62, rate); }
            let [left, right] = &mut out;
            for (l, r) in left.iter_mut().zip(right) {
                let peak = l.abs().max(r.abs());
                let trim = 1.0 / (1.0 + peak * peak).sqrt();
                *l = self.cover[0].low(*l * trim);
                *r = self.cover[1].low(*r * trim);
            }
        } else {
            self.cover = Default::default();
        }
        out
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
        // The grit under it is real, and is played beside this: here is only what the floor gives back.
        match floor {
            Floor::Concrete => {
                blow(0.0, [190.0, 0.7, 0.085, 0.010], none, 0.001);
                blow(roll, [2_300.0, 0.5, 0.030 * scuff, 0.030], none, 0.018);
            }
            Floor::Lino => {
                blow(0.0, [230.0, 0.8, 0.13, 0.013], none, 0.001);
                blow(0.0, [820.0, 0.9, 0.08, 0.007], none, 0.0);
                blow(roll, [560.0, 0.8, 0.06, 0.010], none, 0.002);
            }
            Floor::Grass => {
                blow(0.0, [150.0, 0.6, 0.22, 0.022], none, 0.006);
                blow(0.004, [1_900.0, 0.4, 0.10, 0.050], none, 0.022);
                blow(roll, [3_000.0, 0.4, 0.07 * scuff, 0.055], none, 0.030);
            }
            Floor::Metal => {
                // A tread rings, but it is bolted down and has a boot on it: dull, short, never the same twice.
                blow(0.0, [340.0, 1.6, 0.26, 0.018], none, 0.001);
                blow(0.0, [1_240.0, 3.0, 0.16, 0.024], none, 0.0);
                blow(0.001, [2_650.0, 3.5, 0.10, 0.018], none, 0.0);
                blow(0.001, [4_300.0, 1.0, 0.06, 0.004], [233.0, 229.0, 0.03, 0.05], 0.0);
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
                // The latch rings through the frame before the lower thud of the doors.
                self.add(1.0, Knock { noise: [1_650.0, 2.4, 0.95, 0.035], outside: 0.4, ..Default::default() });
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
                    self.add(level, Knock { after, noise: [hz * 3.4, 2.0, 0.58, 0.025], outside: 0.4, ..Default::default() });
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
            // The game on foot in the hangar. A shot near at hand is a crack with a snap under it; from across the hangar it
            // is mostly the hangar's own answer.
            Cue::Shot => {
                self.add(1.0, Knock { noise: [2_600.0, 0.8, 1.10, 0.012], note: [210.0, 90.0, 0.55, 0.030], outside: 1.0, ..Default::default() });
                self.add(0.9, Knock { after: 0.012, noise: [700.0, 0.9, 0.55, 0.045], outside: 1.0, ..Default::default() });
            }
            Cue::ShotFar => {
                self.add(0.5, Knock { noise: [900.0, 0.7, 0.90, 0.030], note: [150.0, 70.0, 0.45, 0.050], outside: 1.0, ..Default::default() });
                self.add(0.5, Knock { after: 0.05, noise: [420.0, 0.6, 0.50, 0.160], outside: 1.0, ..Default::default() });
            }
            Cue::GotThem => self.add(0.5, Knock { noise: [3_400.0, 6.0, 0.50, 0.006], note: [1_500.0, 1_480.0, 0.10, 0.012], outside: 1.0, ..Default::default() }),
            Cue::GotMe => self.add(
                0.9,
                Knock { noise: [160.0, 0.8, 0.90, 0.045], note: [64.0, 40.0, 0.60, 0.090], outside: 1.0, ..Default::default() },
            ),
            Cue::Fell => {
                self.add(0.8, Knock { noise: [150.0, 0.7, 0.70, 0.060], note: [70.0, 44.0, 0.50, 0.10], outside: 1.0, ..Default::default() });
                self.add(0.6, Knock { after: 0.16, noise: [2_100.0, 1.4, 0.20, 0.030], outside: 1.0, ..Default::default() });
            }
            Cue::Filled => {
                self.add(0.6, Knock { noise: [1_900.0, 2.6, 0.50, 0.008], note: [520.0, 510.0, 0.07, 0.010], outside: 1.0, ..Default::default() });
                self.add(0.7, Knock { after: 0.11, noise: [1_300.0, 3.0, 0.60, 0.009], note: [330.0, 320.0, 0.09, 0.012], outside: 1.0, ..Default::default() });
            }
            Cue::Ready => self.add(0.5, Knock { noise: [2_400.0, 3.0, 0.14, 0.030], note: [660.0, 990.0, 0.09, 0.060], rise: 0.03, outside: 1.0, ..Default::default() }),
            Cue::Crash => {
                self.add(
                    1.0,
                    Knock { noise: [700.0, 0.6, 1.3, 0.05], note: [90.0, 30.0, 0.8, 0.22], outside: 1.0, ..Default::default() },
                );
                self.add(1.0, Knock { after: 0.01, noise: [230.0, 0.6, 1.6, 0.22], outside: 1.0, ..Default::default() });
            }
            // Short discontinuity in the cutter drive, then a diminishing
            // rattle through the mount. No sound radiates from the rock.
            Cue::SeamBreak => {
                self.add(0.76, Knock { noise:[760.,1.1,0.86,0.026], note:[315.,107.,0.28,0.092], ..Default::default() });
                for (after,level,hz) in [(0.024,0.46,484.),(0.067,0.27,410.),(0.098,0.15,520.)] {
                    self.add(level,Knock { after,noise:[hz,2.7,0.75,0.019], ..Default::default() });
                }
            }
            Cue::OreLatch => {
                self.add(0.76, Knock { noise:[370.,1.2,0.71,0.021], note:[156.,92.,0.38,0.065], ..Default::default() });
                self.add(0.52, Knock { after:0.042, noise:[1420.,2.1,0.58,0.009], note:[562.,506.,0.19,0.023], ..Default::default() });
            }
            Cue::BayRelease => {
                self.add(0.63, Knock { noise:[530.,0.8,0.68,0.11], rise:0.015, ..Default::default() });
                self.add(0.82, Knock { after:0.134, noise:[280.,1.6,0.48,0.036], note:[117.,72.,0.42,0.115], ..Default::default() });
            }
            Cue::FreightReceipt => {
                // Single short transponder chirp, audible over a local release.
                self.add(0.52, Knock { after:0.19, note:[830.,1420.,0.33,0.072], rise:0.006, ..Default::default() });
            }
            // A knock on the pod's shell in vacuum: low hull thump and brief damped metallic ring, heard only inside.
            Cue::HullKnock => {
                let hard = 0.25 + 0.75 * firmness.min(2.5);
                self.add(
                    hard,
                    Knock { noise: [170.0, 0.9, 0.82, 0.055], note: [88.0, 50.0, 0.65, 0.13], outside: 0.0, ..Default::default() },
                );
                self.add(
                    hard,
                    Knock { after: 0.004, noise: [520.0, 2.2, 0.36, 0.042], note: [245.0, 232.0, 0.18, 0.075], outside: 0.0, ..Default::default() },
                );
            }
            // Fast metallic rivet bolt latch conducted through the hull in vacuum.
            Cue::RivetShot => {
                self.add(0.55, Knock { noise: [1_450.0, 2.4, 0.48, 0.014], note: [420.0, 210.0, 0.24, 0.028], outside: 0.0, ..Default::default() });
                self.add(0.35, Knock { after: 0.006, noise: [320.0, 1.3, 0.35, 0.022], note: [140.0, 95.0, 0.20, 0.036], outside: 0.0, ..Default::default() });
            }
            // Deep low recoil kick of a heavy blasting charge through the pod frame in vacuum.
            Cue::ChargeKick => {
                self.add(0.95, Knock { noise: [140.0, 0.8, 0.92, 0.085], note: [78.0, 34.0, 0.82, 0.18], outside: 0.0, ..Default::default() });
                self.add(0.55, Knock { after: 0.008, noise: [410.0, 1.6, 0.36, 0.055], note: [185.0, 120.0, 0.24, 0.095], outside: 0.0, ..Default::default() });
            }
            // Attack helicopter nose cannon: deep slow knock felt through the seat and airframe.
            Cue::Cannon => {
                self.add(1.0, Knock { noise: [105.0, 0.75, 1.05, 0.055], note: [68.0, 32.0, 0.88, 0.085], outside: 1.15, ..Default::default() });
                self.add(0.65, Knock { after: 0.005, noise: [980.0, 1.1, 0.42, 0.020], note: [240.0, 120.0, 0.22, 0.032], outside: 1.35, ..Default::default() });
            }
            // Stub-wing rocket ignition and departure: tearing broadband hiss.
            Cue::Rocket => {
                self.add(0.95, Knock { noise: [1_950.0, 0.45, 1.10, 0.38], note: [140.0, 72.0, 0.25, 0.24], rise: 0.014, outside: 1.25, ..Default::default() });
                self.add(0.70, Knock { after: 0.02, noise: [4_100.0, 0.65, 0.55, 0.32], rise: 0.025, outside: 1.35, ..Default::default() });
            }
            // Round striking a red machine: medium steel ring (walker).
            Cue::MetalHit => {
                self.add(0.75, Knock { noise: [2_100.0, 4.5, 0.65, 0.028], note: [1_180.0, 1_120.0, 0.32, 0.042], outside: 1.0, ..Default::default() });
                self.add(0.55, Knock { after: 0.004, noise: [760.0, 3.2, 0.48, 0.038], note: [420.0, 390.0, 0.22, 0.052], outside: 1.0, ..Default::default() });
            }
            // Round striking a light hovering drone: crisp thin-alloy ping.
            Cue::MetalHitLight => {
                self.add(0.72, Knock { noise: [3_400.0, 5.2, 0.58, 0.018], note: [1_760.0, 1_640.0, 0.38, 0.034], outside: 1.0, ..Default::default() });
                self.add(0.42, Knock { after: 0.003, noise: [1_650.0, 3.6, 0.32, 0.022], note: [880.0, 840.0, 0.18, 0.028], outside: 1.0, ..Default::default() });
            }
            // Round or rocket striking heavy hull, tower, or crane armour: deep resonant plate clang.
            Cue::MetalHitHeavy => {
                self.add(0.88, Knock { noise: [920.0, 3.4, 0.72, 0.048], note: [310.0, 268.0, 0.46, 0.085], outside: 1.0, ..Default::default() });
                self.add(0.78, Knock { after: 0.004, noise: [240.0, 1.2, 0.65, 0.065], note: [128.0, 84.0, 0.42, 0.095], outside: 1.0, ..Default::default() });
            }
            // Machine destroyed: deeper airframe boom plus a crisp knock that rises in pitch within 4 s.
            Cue::Kill1 | Cue::Kill2 | Cue::Kill3 | Cue::Kill4 => {
                let step = match cue {
                    Cue::Kill1 => 0.0_f32,
                    Cue::Kill2 => 1.0,
                    Cue::Kill3 => 2.0,
                    _ => 3.0,
                };
                let rise = libm::powf(1.22, step);
                self.add(1.0, Knock { noise: [120.0, 0.65, 1.15, 0.14], note: [66.0, 26.0, 0.92, 0.24], outside: 1.15, ..Default::default() });
                self.add(0.75, Knock { after: 0.014, noise: [520.0, 1.2, 0.58, 0.11], note: [195.0, 92.0, 0.32, 0.15], outside: 1.1, ..Default::default() });
                self.add(
                    0.82,
                    Knock {
                        after: 0.008,
                        noise: [1_800.0 * rise, 4.2, 0.32, 0.032],
                        note: [392.0 * rise, 466.0 * rise, 0.42, 0.095],
                        rise: 0.005,
                        outside: 1.0,
                    },
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_picture_cannot_move_an_earlier_pass_to_the_other_ear() {
        let rate = Rate::new(48_000.0);
        let mut strikes = Strikes::new(rate);
        strikes.passing(2, -1.0, 1.0);
        for i in 0..=30 {
            if i == 1 { strikes.passing(1, 1.0, 0.8); }
            let [left, right] = strikes.passes(0.0, rate);
            if i % 15 == 0 {
                let power = |ear: Chunk| ear.iter().map(|x| x * x).sum::<f32>();
                let (l, r) = (power(left), power(right));
                if i == 30 { assert!(r > 4.0 * l); } else { assert!(l > 4.0 * r); }
            }
        }
    }

    #[test]
    fn a_passing_burst_has_its_own_clock_and_a_short_tail() {
        let rate = Rate::new(48_000.0);
        let flight = |batch, outside, gain| {
            let mut strikes = Strikes::new(rate);
            let mut signal = Vec::new();
            for i in 0..300 {
                if batch && i == 0 { strikes.passing(3, -0.9, gain); }
                if !batch && [0, 15, 30].contains(&i) { strikes.passing(1, -0.9, gain); }
                let [left, right] = strikes.passes(outside, rate);
                signal.extend(left.into_iter().zip(right));
            }
            signal
        };
        let cabin = flight(true, 0.0, 1.0);
        assert_eq!(cabin, flight(false, 0.0, 1.0));
        let energy = |s: &[(f32, f32)]| s.iter().map(|(l, r)| l * l + r * r).sum::<f32>();
        for start in [0, 480, 960] {
            let front = &cabin[start..start + 96];
            let tail = &cabin[start + 384..start + 480];
            assert!(energy(front) > 3.0 * energy(tail));
            assert!(front.iter().all(|(l, r)| l.abs() >= r.abs()));
        }
        assert!(energy(&cabin[6_000..]) < 1e-8);
        assert!(energy(&flight(true, 1.0, 1.0)) > energy(&cabin));
        assert!(energy(&flight(true, 0.0, 0.2)) < 0.1 * energy(&cabin));
    }
}
