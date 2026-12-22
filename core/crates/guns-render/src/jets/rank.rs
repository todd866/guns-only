//! Which jets go first when there is not enough of something for all of them.
//!
//! The shadow maps differ in size and run out, and only a few jets can throw a shadow on the
//! ground. Handing these out by distance alone has two traps: a jet nobody can see must not take
//! what a visible one needs, and two jets at nearly the same distance must not keep swapping.

use guns_core::JetId;

/// A jet has to be this much nearer than another before it goes ahead of it.
const CLEARLY: f64 = 0.85;

/// The other jets that could be seen in the last picture, the most important first.
#[derive(Default)]
pub struct Ranks {
    order: Vec<(JetId, f64)>,
}

impl Ranks {
    /// Give the distance of every jet that can be seen now, apart from the player's.
    pub fn update(&mut self, seen: &[(JetId, f64)]) {
        let now = |id: JetId| seen.iter().find(|s| s.0 == id).copied();
        let mut waiting: Vec<_> = self.order.iter().filter_map(|&(id, _)| now(id)).collect();
        let mut fresh: Vec<_> = seen.iter().filter(|s| !waiting.iter().any(|w| w.0 == s.0)).copied().collect();
        fresh.sort_by(|a, b| a.1.total_cmp(&b.1));
        waiting.extend(fresh);
        self.order.clear();
        for jet in waiting {
            let ahead = self.order.iter().position(|other| jet.1 < CLEARLY * other.1).unwrap_or(self.order.len());
            self.order.insert(ahead, jet);
        }
    }

    /// 0 for the first. Jets that cannot be seen come last.
    pub fn of(&self, id: JetId) -> usize {
        self.order.iter().position(|o| o.0 == id).unwrap_or(usize::MAX)
    }
}

/// The positions in `distances` of the nearest few, leaving out those with none.
pub fn nearest(distances: &[Option<f64>], few: usize) -> Vec<usize> {
    let mut all: Vec<_> = distances.iter().enumerate().filter_map(|(i, d)| Some((i, (*d)?))).collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all.into_iter().take(few).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ranks: &Ranks, of: &[u32]) -> Vec<usize> {
        of.iter().map(|i| ranks.of(JetId(*i))).collect()
    }

    #[test]
    fn the_nearest_goes_first_and_the_unseen_last() {
        let mut r = Ranks::default();
        r.update(&[(JetId(7), 900.0), (JetId(8), 200.0), (JetId(9), 500.0)]);
        assert_eq!(ids(&r, &[8, 9, 7, 3]), [0, 1, 2, usize::MAX]);
    }

    #[test]
    fn two_jets_side_by_side_do_not_keep_swapping() {
        let mut r = Ranks::default();
        r.update(&[(JetId(1), 300.0), (JetId(2), 310.0)]);
        for i in 0..50 {
            let sway = if i % 2 == 0 { 20.0 } else { -20.0 };
            r.update(&[(JetId(1), 300.0 + sway), (JetId(2), 300.0 - sway)]);
            assert_eq!(ids(&r, &[1, 2]), [0, 1]);
        }
        r.update(&[(JetId(1), 300.0), (JetId(2), 200.0)]);
        assert_eq!(ids(&r, &[1, 2]), [1, 0]);
    }

    #[test]
    fn a_jet_that_leaves_the_picture_gives_up_its_place() {
        let mut r = Ranks::default();
        r.update(&[(JetId(1), 100.0), (JetId(2), 200.0)]);
        r.update(&[(JetId(2), 200.0)]);
        assert_eq!(ids(&r, &[2, 1]), [0, usize::MAX]);
    }

    #[test]
    fn only_the_nearest_few_are_picked() {
        assert_eq!(nearest(&[Some(5.0), None, Some(1.0), Some(9.0), Some(3.0)], 3), [2, 4, 0]);
    }
}
