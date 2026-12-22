//! Notices somebody for whom the stick is too much today, so that easy flying can be offered, once.

use std::collections::VecDeque;

/// Changes of direction with most of the stick inside this many seconds that make sawing.
const SAWS: (usize, f64) = (6, 4.0);
/// Trouble is forgotten after this long, seconds. And this much of it is enough.
const FORGOTTEN: f64 = 120.0;
const ENOUGH: u32 = 4;

#[derive(Debug, Default)]
pub struct Struggle {
    clock: f64,
    side: i8,
    turns: VecDeque<f64>,
    trouble: VecDeque<(f64, u32)>,
    caught: bool,
    crashed: bool,
}

impl Struggle {
    /// Once for each picture that is flown: how far across the stick is, and whether the jet is saving itself or
    /// is lost. True when it has been too much.
    pub fn watch(&mut self, across: f64, caught: bool, crashed: bool, dt: f64) -> bool {
        self.clock += dt;
        let side = if across > 0.4 { 1 } else if across < -0.4 { -1 } else { self.side };
        if side != self.side && self.side != 0 {
            self.turns.push_back(self.clock);
        }
        self.side = side;
        self.turns.retain(|t| self.clock - t < SAWS.1);
        if self.turns.len() >= SAWS.0 {
            self.turns.clear();
            self.trouble.push_back((self.clock, 1));
        }
        if caught && !self.caught {
            self.trouble.push_back((self.clock, 1));
        }
        if crashed && !self.crashed {
            self.trouble.push_back((self.clock, 2));
        }
        (self.caught, self.crashed) = (caught, crashed);
        self.trouble.retain(|(t, _)| self.clock - t < FORGOTTEN);
        self.trouble.iter().map(|(_, n)| n).sum::<u32>() >= ENOUGH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rough_minute_is_not_a_struggle_and_a_rough_flight_is() {
        let mut s = Struggle::default();
        let saw = |t: f64| if (t * 2.0).fract() < 0.5 { 1.0 } else { -1.0 };
        assert!((0..300).all(|i| !s.watch(saw(f64::from(i) / 60.0), false, false, 1.0 / 60.0)));
        assert!((0..60 * 60).any(|i| s.watch(saw(f64::from(i) / 60.0), i % 1_200 < 60, false, 1.0 / 60.0)));
        // Turning this way and that is flying.
        let mut s = Struggle::default();
        assert!((0..60 * 300).all(|i| !s.watch(if i / 180 % 2 == 0 { 0.8 } else { -0.8 }, false, false, 1.0 / 60.0)));
    }
}
