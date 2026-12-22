//! Keeps the sound under its ceiling without ever bending a wave: it knows one chunk ahead.

use crate::dsp::{CHUNK, Rate, Stereo};

/// -1.5 dB, which leaves room for what a converter draws between the samples.
pub const CEILING: f32 = 0.841;
const RELEASE: f32 = 0.12;

#[derive(Clone, Copy, Debug)]
pub struct Limiter {
    waiting: Stereo,
    /// What the waiting chunk may be turned up to, and where its gain starts.
    room: f32,
    gain: f32,
    back: f32,
}

impl Limiter {
    pub fn new(rate: Rate) -> Limiter {
        Limiter { waiting: [[0.0; CHUNK]; 2], room: 1.0, gain: 1.0, back: 1.0 - libm::expf(-rate.chunk / RELEASE) }
    }

    /// Takes a chunk and gives back the one before it.
    pub fn pass(&mut self, next: Stereo) -> Stereo {
        let peak = next.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
        let room = if peak > CEILING { CEILING / peak } else { 1.0 };
        // The gain slides in a straight line, so it is low enough all along if it is at both ends.
        let end = (self.gain + (1.0 - self.gain) * self.back).min(self.room).min(room);
        let mut out = std::mem::replace(&mut self.waiting, next);
        for side in &mut out {
            for (i, x) in side.iter_mut().enumerate() {
                *x *= self.gain + (end - self.gain) * (i as f32 / CHUNK as f32);
            }
        }
        (self.room, self.gain) = (room, end);
        out
    }
}
