//! Keeps the frame rate up by drawing the scene smaller when the graphics card falls behind. The
//! instruments are always drawn at full size. It never goes back up in the same visit: hunting back and
//! forth would be seen, and the machine that was too slow a minute ago still is.

/// Shares of the first size to try, in turn.
const STEPS: [f32; 5] = [1.0, 0.85, 0.72, 0.6, 0.5];
/// Nobody asks for more than this many pictures a second.
const ENOUGH: f64 = 60.0;
/// Seconds in a row that have to be bad. Loading and other apps cause single ones.
const PATIENCE: u32 = 3;

#[derive(Clone, Copy, Debug)]
pub struct Pace {
    step: usize,
    /// The shortest gap ever seen: the display's own, once the card has kept up for two pictures.
    shortest: f64,
    seconds: f64,
    pictures: u32,
    bad: u32,
}

impl Default for Pace {
    fn default() -> Self {
        Pace { step: 0, shortest: 1.0 / 30.0, seconds: 0.0, pictures: 0, bad: 0 }
    }
}

impl Pace {
    /// Count one picture, `gap` seconds after the last. Returns the share to draw at from now on, when
    /// that has changed.
    pub fn count(&mut self, gap: f64) -> Option<f32> {
        if gap > 0.25 {
            // The page was hidden or the machine was busy with something else.
            (self.seconds, self.pictures, self.bad) = (0.0, 0, 0);
            return None;
        }
        if gap > 0.001 {
            self.shortest = self.shortest.min(gap);
        }
        self.seconds += gap;
        self.pictures += 1;
        if self.seconds < 1.0 {
            return None;
        }
        let rate = self.pictures as f64 / self.seconds;
        (self.seconds, self.pictures) = (0.0, 0);
        self.bad = if rate < 0.92 * ENOUGH.min(1.0 / self.shortest) { self.bad + 1 } else { 0 };
        if self.bad < PATIENCE || self.step + 1 == STEPS.len() {
            return None;
        }
        self.bad = 0;
        self.step += 1;
        Some(STEPS[self.step])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(gaps: impl Iterator<Item = f64>) -> usize {
        let mut pace = Pace::default();
        gaps.filter(|g| pace.count(*g).is_some()).count()
    }

    #[test]
    fn a_display_that_is_kept_up_with_is_left_alone() {
        for rate in [50.0, 60.0, 75.0, 120.0, 144.0] {
            assert_eq!(changes((0..3000).map(|_| 1.0 / rate)), 0, "{rate}");
        }
    }

    #[test]
    fn a_card_that_misses_every_third_picture_gets_less_to_do() {
        assert!(changes((0..3000).map(|i| if i % 3 == 0 { 2.0 / 60.0 } else { 1.0 / 60.0 })) >= 1);
    }

    #[test]
    fn one_bad_second_or_a_hidden_page_changes_nothing() {
        assert_eq!(changes((0..600).map(|i| if (200..240).contains(&i) { 0.034 } else { 1.0 / 60.0 })), 0);
        assert_eq!(changes((0..600).map(|i| if i % 50 == 0 { 3.0 } else { 1.0 / 60.0 })), 0);
    }

    #[test]
    fn it_stops_at_half_size() {
        assert_eq!(changes((0..9000).map(|i| if i < 5 { 1.0 / 60.0 } else { 0.05 })), STEPS.len() - 1);
    }
}
