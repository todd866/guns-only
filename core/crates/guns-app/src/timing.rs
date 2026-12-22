//! How long the work of each picture takes, measured in the game itself.

/// Milliseconds spent on one picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
    /// Moving the world on, and deciding what to show.
    pub think: f32,
    /// Telling the graphics card what to draw.
    pub draw: f32,
    /// Waiting for the display to hand over somewhere to draw. Idle time, not work.
    pub wait: f32,
}

/// The last second, summed up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Second {
    pub pictures_per_second: f32,
    /// Longest gap between two pictures, ms.
    pub worst_gap: f32,
    /// Average cost, and the most that thinking and drawing took together.
    pub cost: Cost,
    pub worst_work: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub last: Second,
    sum: Cost,
    seconds: f32,
    pictures: u32,
    worst_gap: f32,
    worst_work: f32,
}

impl Timing {
    /// Count one picture, `gap` seconds after the one before. True when a second has been summed up.
    pub fn count(&mut self, gap: f64, cost: Cost) -> bool {
        self.seconds += gap as f32;
        self.pictures += 1;
        self.worst_gap = self.worst_gap.max(gap as f32 * 1e3);
        self.worst_work = self.worst_work.max(cost.think + cost.draw);
        self.sum = Cost { think: self.sum.think + cost.think, draw: self.sum.draw + cost.draw, wait: self.sum.wait + cost.wait };
        if self.seconds < 1.0 {
            return false;
        }
        let n = self.pictures as f32;
        let last = Second {
            pictures_per_second: n / self.seconds,
            worst_gap: self.worst_gap,
            cost: Cost { think: self.sum.think / n, draw: self.sum.draw / n, wait: self.sum.wait / n },
            worst_work: self.worst_work,
        };
        *self = Timing { last, ..Default::default() };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_is_summed_up() {
        let mut t = Timing::default();
        let mut done = 0;
        for i in 0..130 {
            let gap = if i == 20 { 0.05 } else { 1.0 / 60.0 };
            done += t.count(gap, Cost { think: 0.5, draw: 1.0, wait: 9.0 }) as u32;
        }
        assert_eq!(done, 2);
        assert!((t.last.pictures_per_second - 60.0).abs() < 1.0 && (t.last.cost.draw - 1.0).abs() < 1e-3);
        assert!((t.last.worst_work - 1.5).abs() < 1e-3 && t.last.worst_gap < 20.0);
    }
}
