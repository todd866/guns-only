//! Keeps the frame rate up by drawing the scene smaller when the graphics card falls behind. The
//! instruments are always drawn at full size. It never goes back up in the same visit: hunting back and
//! forth would be seen, and the machine that was too slow a minute ago still is. The one exception is
//! when no smaller size made any difference. Then it is the display that shows few pictures, or something
//! other than the card that is slow, and the full size comes back for good.

/// Shares of the first size to try, in turn.
const STEPS: [f32; 5] = [1.0, 0.85, 0.72, 0.6, 0.5];
/// Pictures a second to aim for. Nobody asks for more, and a display that shows fewer finds itself in the
/// exception above.
const ENOUGH: f64 = 60.0;
/// Seconds in a row that have to be bad. Loading and other apps cause single ones, and one bad second can
/// fall across two that are counted.
const PATIENCE: u32 = 3;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    step: usize,
    /// Pictures a second just before the first step down.
    at_first: f64,
    settled: bool,
    seconds: f64,
    pictures: u32,
    bad: u32,
}

impl Pace {
    /// For several pictures on one display, which cost more than one: as small as the one had to be already, and smaller if it
    /// must. It is counted apart, so that somebody who flies alone afterwards has his own size back.
    pub fn for_more(&self) -> Pace {
        Pace { step: self.step, settled: self.settled, ..Pace::default() }
    }

    /// The share to draw at.
    pub fn share(&self) -> f32 {
        STEPS[self.step]
    }

    /// Count one picture, `gap` seconds after the last. Returns the share to draw at from now on, when
    /// that has changed.
    pub fn count(&mut self, gap: f64) -> Option<f32> {
        if self.settled {
            return None;
        }
        if gap > 0.25 {
            // The page was hidden or the machine was busy with something else.
            (self.seconds, self.pictures, self.bad) = (0.0, 0, 0);
            return None;
        }
        self.seconds += gap;
        self.pictures += 1;
        if self.seconds < 1.0 {
            return None;
        }
        let rate = self.pictures as f64 / self.seconds;
        (self.seconds, self.pictures) = (0.0, 0);
        self.bad = if rate < 0.92 * ENOUGH { self.bad + 1 } else { 0 };
        if self.bad < PATIENCE {
            return None;
        }
        self.bad = 0;
        if self.step == 0 {
            self.at_first = rate;
        }
        if self.step + 1 == STEPS.len() {
            self.settled = true;
            if rate >= 1.1 * self.at_first {
                return None;
            }
            self.step = 0;
            return Some(STEPS[0]);
        }
        self.step += 1;
        Some(STEPS[self.step])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every share asked for while a display that shows `rate` pictures a second is drawn on by a card that
    /// takes `cost` seconds at full size, and in proportion to the number of pixels otherwise.
    fn shares(rate: f64, cost: f64) -> Vec<f32> {
        let mut pace = Pace::default();
        let (mut share, mut out, mut owed) = (1.0, Vec::new(), 0.0);
        for _ in 0..3_000 {
            // A picture that is late waits for the display's next turn.
            owed += cost * (share * share) as f64 * rate;
            let turns = (owed - 1e-9).ceil().max(1.0);
            owed = (owed - turns).max(0.0);
            if let Some(s) = pace.count(turns / rate) {
                share = s;
                out.push(s);
            }
        }
        out
    }

    #[test]
    fn two_pictures_are_counted_apart_from_one() {
        let mut one = Pace::default();
        let slow = |p: &mut Pace| while p.count(1.0 / 30.0).is_none() {};
        slow(&mut one);
        let mut two = one.for_more();
        assert_eq!(two.share(), one.share());
        slow(&mut two);
        assert!(two.share() < one.share());
    }

    #[test]
    fn a_card_that_keeps_up_is_left_alone() {
        for rate in [60.0, 75.0, 120.0, 144.0] {
            assert!(shares(rate, 0.9 / rate).is_empty(), "{rate}");
        }
        // Half the turns of a fast display are still sixty.
        assert!(shares(120.0, 0.015).is_empty());
    }

    #[test]
    fn a_card_that_is_slow_from_the_first_picture_gets_less_to_do_until_it_keeps_up() {
        // Exactly thirty a second, with never a quicker picture to compare with.
        assert_eq!(shares(60.0, 0.030), [0.85, 0.72]);
        assert_eq!(shares(60.0, 0.018), [0.85]);
        assert_eq!(shares(60.0, 0.040), [0.85, 0.72, 0.6]);
    }

    #[test]
    fn a_hopeless_card_stops_at_half_size() {
        assert_eq!(shares(60.0, 0.2), STEPS[1..]);
    }

    #[test]
    fn a_slow_display_gets_its_full_size_back() {
        for rate in [24.0, 30.0, 50.0] {
            assert_eq!(shares(rate, 0.01).last(), Some(&1.0), "{rate}");
        }
    }

    #[test]
    fn one_bad_second_or_a_hidden_page_changes_nothing() {
        let changes = |gaps: &dyn Fn(u32) -> f64| {
            let mut pace = Pace::default();
            (0..600).filter(|i| pace.count(gaps(*i)).is_some()).count()
        };
        assert_eq!(changes(&|i| if (200..230).contains(&i) { 0.034 } else { 1.0 / 60.0 }), 0);
        assert_eq!(changes(&|i| if i % 50 == 0 { 3.0 } else { 1.0 / 60.0 }), 0);
    }
}
