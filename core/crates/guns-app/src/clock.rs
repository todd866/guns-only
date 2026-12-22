//! Turns the display's idea of time into whole steps of the simulation.

use guns_core::DT;

/// After a stall, drop time instead of racing to catch up.
const MOST: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    last: Option<f64>,
    owed: f64,
}

/// What one picture needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advance {
    pub steps: u32,
    /// How far the picture lies from the step before last to the last, 0..1. At 50 pictures a second
    /// there are two or three steps in each, and without this motion would judder.
    pub blend: f64,
    /// Seconds since the last picture.
    pub elapsed: f64,
}

impl Clock {
    pub fn advance(&mut self, shown_at: f64) -> Advance {
        let elapsed = self.last.map_or(0.0, |last| (shown_at - last).clamp(0.0, MOST));
        self.last = Some(shown_at);
        self.owed += elapsed;
        let steps = (self.owed / DT + 1e-6).floor();
        self.owed = (self.owed - steps * DT).max(0.0);
        Advance { steps: steps as u32, blend: (self.owed / DT).min(1.0), elapsed }
    }

    /// Time stood still: do not charge the next picture for it.
    pub fn forget(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_display_gets_120_steps_a_second() {
        for rate in [50, 60, 75, 120, 144] {
            let mut clock = Clock::default();
            clock.advance(10.0);
            let steps: u32 = (1..=rate * 10).map(|i| clock.advance(10.0 + i as f64 / rate as f64).steps).sum();
            assert_eq!(steps, 1200, "{rate}");
        }
    }

    #[test]
    fn a_stall_drops_time() {
        let mut clock = Clock::default();
        clock.advance(1.0);
        assert_eq!(clock.advance(61.0).steps, 12);
        clock.forget();
        assert_eq!(clock.advance(500.0).steps, 0);
    }
}
