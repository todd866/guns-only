//! When each creature hears the jet. Sound takes its time, so a cow a mile away looks up after the jet
//! has gone, and one in front of a supersonic jet has no warning at all.

use guns_core::{JetFrame, V3};

/// Metres a second, near the ground.
pub const SOUND: f64 = 338.0;
/// Seconds between one moment of the jet's path and the next that is listened to.
pub const EVERY: f64 = 0.05;
/// Farther off than this nobody minds.
pub const EARSHOT: f64 = 3_000.0;

/// The noise of the jet at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Noise {
    pub time: f64,
    pub at: V3,
    pub vel: V3,
    /// How loud 100 metres away. 1 is a fast pass at full dry power.
    pub loud: f64,
}

impl Noise {
    pub fn of(jet: &JetFrame, time: f64) -> Noise {
        let fast = (jet.tas / 250.0).min(2.0);
        let loud = 0.10 + 0.45 * jet.power.min(1.0) + 1.6 * jet.burner as f64 + 0.45 * fast * fast * fast * fast;
        Noise { time, at: jet.pos, vel: jet.vel, loud }
    }

    /// What of it reaches somebody, and when.
    pub fn reaching(&self, ear: V3) -> (f64, f64) {
        let way = ear - self.at;
        let far = way.length().max(1.0);
        // An engine is loudest behind and to the side.
        let ahead = way.dot(self.vel) / (far * self.vel.length().max(1.0));
        let toward = 1.0 - 0.45 * ahead.max(0.0);
        (self.time + far / SOUND, self.loud * toward * (100.0 / far) * (100.0 / far))
    }
}

/// What a jet did to somebody.
#[derive(Clone, Copy, Debug)]
pub struct Startle {
    /// When the sound came.
    pub time: f64,
    pub loud: f64,
    /// Where the jet was when it made it, and how it was moving.
    pub from: V3,
    pub vel: V3,
}

/// The ears of one group of creatures, which take fright together.
#[derive(Clone, Copy, Debug)]
pub struct Ears {
    /// Loudness that is too much.
    pub bears: f64,
    /// Seconds before they can be startled again.
    pub settles: f64,
    /// A creature with nothing to do but keep watch goes when a jet will be on it in this many seconds,
    /// heard or not. 0 for those that only listen.
    pub watches: f64,
    pub startle: Option<Startle>,
    coming: Option<Startle>,
}

impl Ears {
    /// `near` is how close a fast pass has to be to startle them, metres.
    pub fn new(near: f64, settles: f64) -> Ears {
        Ears { bears: (100.0 / near) * (100.0 / near), settles, watches: 0.0, startle: None, coming: None }
    }

    pub fn watching(self, seconds: f64) -> Ears {
        Ears { watches: seconds, ..self }
    }

    /// A sound sets out. Call for each moment of the jet's path.
    pub fn listen(&mut self, noise: &Noise, ear: V3) {
        let (mut time, loud) = noise.reaching(ear);
        let way = ear - noise.at;
        let speed = noise.vel.length().max(1.0);
        let ahead = way.dot(noise.vel) / speed;
        // Seen coming straight at them.
        let seen = ahead > 0.0 && ahead < speed * self.watches && way.reject(noise.vel * (1.0 / speed)).length() < 160.0;
        if seen {
            time = noise.time;
        }
        let calm = self.startle.is_none_or(|s| time > s.time + self.settles);
        if calm && (seen || loud > self.bears) && self.coming.is_none_or(|c| time < c.time) {
            self.coming = Some(Startle { time, loud, from: noise.at, vel: noise.vel });
        }
    }

    pub fn forget(&mut self) {
        (self.startle, self.coming) = (None, None);
    }

    /// Whether the sound has just arrived.
    pub fn hear(&mut self, now: f64) -> Option<Startle> {
        let s = self.coming.take_if(|c| c.time <= now)?;
        self.startle = Some(s);
        Some(s)
    }

    /// Seconds since the sound came, if it has.
    pub fn since(&self, now: f64) -> Option<(f64, &Startle)> {
        self.startle.as_ref().map(|s| (now - s.time, s)).filter(|(t, _)| *t >= 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    fn pass(speed: f64, ear: V3, near: f64) -> (f64, f64) {
        let mut ears = Ears::new(near, 10.0);
        for k in 0..2400 {
            let time = k as f64 * EVERY;
            let jet = JetFrame { pos: v3(0.0, 60.0, -10_000.0 + speed * time), vel: v3(0.0, 0.0, speed), tas: speed, power: 1.0, ..Default::default() };
            ears.listen(&Noise::of(&jet, time), ear);
            if let Some(s) = ears.hear(time) {
                return (time, 10_000.0 / speed - s.time);
            }
        }
        panic!("nothing was heard");
    }

    #[test]
    fn sound_comes_before_a_slow_jet_and_after_a_fast_one() {
        let (_, warning) = pass(230.0, V3::ZERO, 600.0);
        assert!((0.3..2.0).contains(&warning), "{warning}");
        let (_, warning) = pass(400.0, V3::ZERO, 600.0);
        assert!(warning < 0.0, "{warning}");
        // Half a mile to the side it comes well after.
        let (_, warning) = pass(230.0, v3(800.0, 0.0, 0.0), 1_000.0);
        assert!(warning < -0.5, "{warning}");
    }
}
