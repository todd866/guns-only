//! One round between two: a circle each, and what else ends it.

use super::{Circle, Hold, Sight};
use guns_core::DT;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    pub circle: Circle,
    /// Seconds.
    pub limit: f64,
    /// Least height over the ground, metres, and how long anybody may be under it.
    pub floor: f64,
    pub grace: f64,
    /// Nearer than this is too near, metres.
    pub apart: f64,
}

/// How it ended. Who is 0 or 1, in the order they are given to [`Round::step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Held(usize),
    /// The time ran out, and he had held it longer, all told.
    Longer(usize),
    /// It ran out, and there was nothing between them.
    Time,
    TooClose,
    TooLow(usize),
}

impl End {
    /// Whose it is, if it is anybody's.
    pub fn winner(self) -> Option<usize> {
        if let End::Held(who) | End::Longer(who) = self { Some(who) } else { None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Round {
    pub time: f64,
    pub holds: [Hold; 2],
    /// Seconds each has been under the floor.
    pub under: [f64; 2],
    pub ended: Option<End>,
}

impl Round {
    /// One tick, with how high each is over the ground. Nothing changes any more once it has ended.
    pub fn step(&mut self, rules: &Rules, both: &[Sight; 2], heights: [f64; 2]) -> Option<End> {
        if self.ended.is_some() {
            return self.ended;
        }
        self.time += DT;
        let done: [bool; 2] = std::array::from_fn(|i| self.holds[i].step(&rules.circle, &both[i], &both[1 - i]));
        for (under, height) in self.under.iter_mut().zip(heights) {
            *under = if height < rules.floor { *under + DT } else { 0.0 };
        }
        self.ended = if (both[0].pos - both[1].pos).length_sq() < rules.apart * rules.apart {
            Some(End::TooClose)
        } else if let Some(who) = self.under.iter().position(|t| *t > rules.grace) {
            Some(End::TooLow(who))
        } else if done == [true; 2] {
            // Both at once is nobody.
            Some(End::Time)
        } else if let Some(who) = done.iter().position(|d| *d) {
            Some(End::Held(who))
        } else if self.time >= rules.limit {
            let [a, b] = self.holds.map(|h| h.total);
            Some(if a == b { End::Time } else { End::Longer(usize::from(b > a)) })
        } else {
            None
        };
        self.ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{V3, v3};

    const RULES: Rules = Rules { circle: Circle { half: 5.0, reach: 900.0, holds: 1.0, head_on: 60.0 }, limit: 20.0, floor: 1_500.0, grace: 3.0, apart: 150.0 };

    fn played(a: Sight, b: Sight, heights: [f64; 2]) -> (End, f64) {
        let mut round = Round::default();
        let end = (0..10_000).find_map(|_| round.step(&RULES, &[a, b], heights)).unwrap();
        assert_eq!(round.step(&RULES, &[b, a], [0.0; 2]), Some(end), "it stays as it ended");
        (end, round.time)
    }

    #[test]
    fn every_way_it_can_end() {
        let at = |pos: V3, nose: V3| Sight { pos, vel: nose * 180.0, nose };
        let me = at(V3::ZERO, V3::FORWARD);
        let ahead = at(v3(0.0, 0.0, 600.0), V3::FORWARD);
        let high = [3_000.0; 2];
        assert_eq!(played(me, ahead, high).0, End::Held(0));
        assert_eq!(played(ahead, me, high).0, End::Held(1));
        assert_eq!(played(me, at(v3(0.0, 0.0, 100.0), V3::FORWARD), high).0, End::TooClose);
        let (end, took) = played(me, at(v3(500.0, 0.0, 0.0), V3::FORWARD), high);
        assert!(end == End::Time && (took - 20.0).abs() < 0.02, "{took}");
        let (end, took) = played(me, at(v3(500.0, 0.0, 0.0), V3::FORWARD), [3_000.0, 1_000.0]);
        assert!(end == End::TooLow(1) && (took - 3.0).abs() < 0.02, "{took}");
        // Half a second each way is not enough to end it, and is what counts when the time is up.
        for (mine, his, end) in [(60, 50, End::Longer(0)), (50, 60, End::Longer(1)), (60, 60, End::Time)] {
            let mut round = Round::default();
            let away = at(v3(500.0, 0.0, 0.0), V3::FORWARD);
            (0..mine).for_each(|_| _ = round.step(&RULES, &[me, ahead], high));
            (0..his).for_each(|_| _ = round.step(&RULES, &[ahead, me], high));
            assert_eq!((0..10_000).find_map(|_| round.step(&RULES, &[me, away], high)), Some(end));
            assert_eq!(end.winner(), if let End::Longer(who) = end { Some(who) } else { None });
        }
        // Nose to nose, nobody has it.
        assert_eq!(played(me, at(v3(0.0, 0.0, 600.0), -V3::FORWARD), high).0, End::Time);
    }
}
