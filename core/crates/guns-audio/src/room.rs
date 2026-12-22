//! The room around a sound: four long echoes that feed each other until they die away. After Jot.

use crate::dsp::{Filter, Follow, Rate, Stereo};

/// How long it rings, seconds; how much of it is heard; and how dull the walls are, hertz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walls {
    pub rings: f32,
    pub wet: f32,
    pub dull: f32,
    /// 1 for a hall of thirty metres.
    pub size: f32,
}

/// Out of doors.
pub const NONE: Walls = Walls { rings: 0.1, wet: 0.0, dull: 4_000.0, size: 0.3 };

const LONG: [f32; 4] = [0.0797, 0.0683, 0.0571, 0.0439];

pub struct Room {
    lines: [Vec<f32>; 4],
    at: usize,
    dull: [Filter; 4],
    wet: Follow,
    size: Follow,
    rings: Follow,
}

impl Room {
    pub fn new(rate: Rate) -> Room {
        let long = (LONG[0] * 1.05 * rate.hz) as usize + 8;
        Room {
            lines: std::array::from_fn(|_| vec![0.0; long]),
            at: 0,
            dull: Default::default(),
            wet: Follow(0.0),
            size: Follow(0.3),
            rings: Follow(0.1),
        }
    }

    /// Adds the room to a sound made in it.
    pub fn play(&mut self, sound: &mut Stereo, walls: Walls, rate: Rate) {
        let wet = self.wet.to(walls.wet, 0.10, rate);
        let size = self.size.to(walls.size.clamp(0.1, 1.0), 0.3, rate);
        let rings = self.rings.to(walls.rings, 0.2, rate);
        if wet == 0.0 {
            return;
        }
        let long: [usize; 4] = LONG.map(|s| (s * size * rate.hz) as usize + 1);
        let keep = LONG.map(|s| libm::powf(10.0, -3.0 * s * size / rings.max(0.05)));
        for f in &mut self.dull {
            f.tune(walls.dull, 0.6, rate);
        }
        let all = self.lines[0].len();
        for i in 0..sound[0].len() {
            let back = |k: usize| self.lines[k][(self.at + all - long[k]) % all];
            let y: Chunk4 = std::array::from_fn(back);
            let y: Chunk4 = std::array::from_fn(|k| self.dull[k].low(y[k]) * keep[k]);
            let half = 0.5 * y.iter().sum::<f32>();
            let into = [sound[0][i], sound[1][i], sound[0][i], sound[1][i]];
            for k in 0..4 {
                // A tiny steady push keeps it clear of numbers too small to be quick.
                self.lines[k][self.at] = y[k] - half + 0.5 * into[k] + 1e-15;
            }
            sound[0][i] += wet * (y[0] - y[2]);
            sound[1][i] += wet * (y[1] - y[3]);
            self.at = (self.at + 1) % all;
        }
    }
}

type Chunk4 = [f32; 4];
