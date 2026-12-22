//! Distance. What is heard now left the jet a while ago, when it was somewhere else: so a fast one is seen
//! before it is heard, and its pitch falls as it goes past. Air keeps the top of it. The ground sends a second
//! copy a moment later, and where the two meet they cancel: the slow sweep under every jet that goes by.

use crate::dsp::{CHUNK, Chunk, Filter, Follow, Rate, soft};

const SOUND: f32 = 340.0;
/// As far away as it can be heard, metres.
const FAR: f32 = 2_000.0;
/// The camera that flies along with the jet is about this far off, and hears it at its full level.
pub const ALONGSIDE: f32 = 27.0;
/// A listener's ears above the ground.
const EARS: f32 = 1.6;

pub struct Away {
    /// How far off the jet was, a chunk at a time, back as far as sound can be on its way.
    was: Vec<f32>,
    at: usize,
    /// How many chunks ago what is heard now set out.
    ago: usize,
    bend: Follow,
    heard: f32,
    line: Vec<f32>,
    line_at: usize,
    second: f32,
    air: [Filter; 2],
}

impl Away {
    pub fn new(rate: Rate) -> Away {
        Away {
            was: vec![ALONGSIDE; ((FAR / SOUND + 0.12) / rate.chunk) as usize + 4],
            at: 0,
            ago: 0,
            bend: Follow(1.0),
            heard: ALONGSIDE,
            line: vec![0.0; (2.2 * EARS / SOUND * rate.hz) as usize + CHUNK],
            line_at: 0,
            second: 0.0,
            air: Default::default(),
        }
    }

    fn back(&self, ago: usize) -> f32 {
        self.was[(self.at + self.was.len() - ago) % self.was.len()]
    }

    /// Say where the jet is now, and learn how much its pitch is raised where the listener stands.
    pub fn hear(&mut self, far: f32, rate: Rate) -> f32 {
        let far = far.clamp(1.0, FAR);
        // No jet moves this far in a chunk: the picture has cut to another place, where it has always been.
        if (far - self.back(0)).abs() > 1_500.0 * rate.chunk.max(0.02) {
            self.was.fill(far);
            self.bend = Follow(1.0);
            self.ago = (far / SOUND / rate.chunk) as usize;
        }
        self.at = (self.at + 1) % self.was.len();
        self.was[self.at] = far;
        let most = self.was.len() - 2 - (0.1 / rate.chunk) as usize;
        let on_its_way = |s: &Away, ago: usize| s.back(ago) > ago as f32 * rate.chunk * SOUND;
        self.ago = (self.ago + 1).min(most);
        while self.ago < most && on_its_way(self, self.ago) {
            self.ago += 1;
        }
        while self.ago > 0 && !on_its_way(self, self.ago - 1) {
            self.ago -= 1;
        }
        self.heard = self.back(self.ago);
        // Pictures come only sixty times a second, so its speed is taken over several of them.
        let over = (0.1 / rate.chunk) as usize;
        let leaving = (self.heard - self.back(self.ago + over)) / (over as f32 * rate.chunk);
        let bend = 1.0 / (1.0 + leaving / SOUND).clamp(0.4, 2.5);
        self.bend.to(bend, 0.05, rate)
    }

    /// `up` is how high the jet is above the listener's ground, or 0 for a listener who is not standing on any.
    pub fn play(&mut self, sound: &Chunk, up: f32, rate: Rate) -> Chunk {
        let far = self.heard;
        // The way by the ground is longer by twice the two heights over the distance.
        let second = 2.0 * EARS * up.max(0.5) / (far.max(up).max(1.0) * SOUND);
        let was = std::mem::replace(&mut self.second, second);
        let top = 14_000.0 * libm::powf(60.0 / (60.0 + (far - ALONGSIDE).max(0.0)), 0.85);
        self.air.iter_mut().for_each(|f| f.tune(top, 0.6, rate));
        // Quieter with distance, but not by as much as in life: a set has less room than an ear. Near the limit
        // it fades into the day.
        let gone = soft((far - 0.55 * FAR) / (0.42 * FAR));
        let level = 1.9 * libm::powf(60.0 / far.max(60.0), 0.5) * (1.0 - gone);
        let ground = if up > 0.0 { 0.62 } else { 0.0 };
        let all = self.line.len();
        std::array::from_fn(|i| {
            self.line[self.line_at] = sound[i];
            let back = ((was + (second - was) * i as f32 / CHUNK as f32) * rate.hz).clamp(0.0, (all - 3) as f32);
            let whole = back as usize;
            let a = self.line[(self.line_at + all - whole) % all];
            let b = self.line[(self.line_at + all - whole - 1) % all];
            let echo = a + (b - a) * (back - whole as f32);
            self.line_at = (self.line_at + 1) % all;
            let y = self.air[0].low(sound[i] + ground * echo);
            self.air[1].low(y) * level
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 130 m/s straight past, sixty metres off, told of sixty times a second.
    #[test]
    fn a_jet_that_passes_is_late_and_falls_in_pitch() {
        let rate = Rate::new(48_000.0);
        let mut away = Away::new(rate);
        let far = |t: f32| ((130.0 * (t - 8.0)).powi(2) + 3_600.0).sqrt();
        let bends: Vec<(f32, f32, f32)> = (0..24_000)
            .map(|i| {
                let t = i as f32 * rate.chunk;
                let bend = away.hear(far((t * 60.0).floor() / 60.0), rate);
                (t, bend, away.heard)
            })
            .collect();
        let at = |when: f32| bends.iter().find(|b| b.0 >= when).unwrap();
        // Towards: 340 / (340 - 130). Away: 340 / (340 + 130).
        assert!((at(5.0).1 - 1.62).abs() < 0.05 && (at(12.0).1 - 0.723).abs() < 0.02, "{:?} {:?}", at(5.0), at(12.0));
        // What is heard four seconds after it has passed left it a good second before.
        assert!(far(12.0) - at(12.0).2 > 120.0, "{:?}", at(12.0));
    }

    /// A cut to a view from far off is heard at once, at its own pitch.
    #[test]
    fn a_cut_is_not_a_leap() {
        let rate = Rate::new(48_000.0);
        let mut away = Away::new(rate);
        (0..300).for_each(|_| assert!((away.hear(ALONGSIDE, rate) - 1.0).abs() < 1e-3));
        (0..300).for_each(|_| assert!((away.hear(900.0, rate) - 1.0).abs() < 1e-3));
        assert_eq!(away.heard, 900.0);
    }
}
