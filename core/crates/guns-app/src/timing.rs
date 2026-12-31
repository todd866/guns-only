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

/// One homogeneous sample window. Zero Hz means the display is unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct View {
    pub activity: &'static str,
    pub panes: usize,
    pub hz: u32,
    pub percent: u32,
}

/// The last second, summed up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Second {
    pub pictures_per_second: f32,
    /// Longest gap between two pictures, ms.
    pub worst_gap: f32,
    pub missed: u32,
    pub late: u32,
    /// Average cost, and the most that thinking and drawing took together.
    pub cost: Cost,
    pub worst_work: f32,
    /// Work on the frame immediately before the longest gap.
    pub before_gap: Cost,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub last: Second,
    view: View,
    missed: u32,
    late: u32,
    sum: Cost,
    previous: Cost,
    before_gap: Cost,
    seconds: f32,
    pictures: u32,
    worst_gap: f32,
    worst_work: f32,
}

impl Timing {
    /// Count one picture, `gap` seconds after the one before. True when a second has been summed up.
    pub(crate) fn count(&mut self, gap: f64, cost: Cost, view: View) -> bool {
        if self.view != view || !gap.is_finite() || gap <= 0. {
            *self = Timing { last: self.last, view, previous: cost, ..Default::default() };
            return false;
        }
        // Estimate missed presentation slots, separately from the
        // number of hitches. One four-period gap loses three slots.
        let missed = ((gap * f64::from(view.hz)).round() as u32).saturating_sub(1);
        self.missed = self.missed.saturating_add(missed);
        self.late += u32::from(missed > 0);
        self.seconds += gap as f32;
        self.pictures += 1;
        if gap as f32 * 1e3 > self.worst_gap {
            self.worst_gap = gap as f32 * 1e3;
            self.before_gap = self.previous;
        }
        self.previous = cost;
        self.worst_work = self.worst_work.max(cost.think + cost.draw);
        self.sum = Cost { think: self.sum.think + cost.think, draw: self.sum.draw + cost.draw, wait: self.sum.wait + cost.wait };
        if self.seconds < 1.0 {
            return false;
        }
        let n = self.pictures as f32;
        let last = Second {
            pictures_per_second: n / self.seconds,
            worst_gap: self.worst_gap,
            missed: self.missed,
            late: self.late,
            cost: Cost { think: self.sum.think / n, draw: self.sum.draw / n, wait: self.sum.wait / n },
            worst_work: self.worst_work,
            before_gap: self.before_gap,
        };
        *self = Timing { last, view, previous: cost, ..Default::default() };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gap_uses_the_preceding_frame_even_across_sample_windows() {
        let mut t = Timing::default();
        let view = View { activity: "rally", panes: 2, hz: 50, percent: 70 };
        let slow = Cost { think: 1., draw: 5., wait: 34. };
        let fast = Cost::default();
        t.count(0., fast, view);
        while !t.count(0.02, slow, view) {}
        t.count(0.04, fast, view);
        while !t.count(0.02, fast, view) {}
        assert_eq!(t.last.before_gap, slow);
        assert_eq!(t.last.worst_work, 0.);
        let solo = View { panes: 1, ..view };
        t.count(0.02, fast, solo);
        t.count(0.04, slow, solo);
        while !t.count(0.02, slow, solo) {}
        assert_eq!(t.last.before_gap, fast);
    }

    #[test]
    fn report_missed_slots_only_within_the_same_view() {
        let mut t = Timing::default();
        let solo = View { activity:"rally", panes:1, hz:50, percent:100 };
        let pair = View { panes:2, ..solo };
        let c = Cost::default();
        t.count(0.,c,solo);
        t.count(0.4,c,solo);
        assert!(!t.count(0.8,c,pair));
        t.count(0.040,c,pair);
        t.count(0.080,c,pair);
        for _ in 0..46 { t.count(0.020,c,pair); }
        assert_eq!((t.last.late,t.last.missed),(2,4));
        assert_eq!(t.last.worst_gap,80.);
        t.count(0.,c,pair);
        for _ in 0..52 { t.count(0.020,c,pair); }
        assert_eq!((t.last.late,t.last.missed),(0,0));
    }

    #[test]
    fn a_second_is_summed_up() {
        let mut t = Timing::default();
        let mut done = 0;
        for i in 0..130 {
            let gap = if i == 20 { 0.05 } else { 1.0 / 60.0 };
            done += t.count(gap, Cost { think: 0.5, draw: 1.0, wait: 9.0 }, View::default()) as u32;
        }
        assert_eq!(done, 2);
        assert!((t.last.pictures_per_second - 60.0).abs() < 1.0 && (t.last.cost.draw - 1.0).abs() < 1e-3);
        assert!((t.last.worst_work - 1.5).abs() < 1e-3 && t.last.worst_gap < 20.0);
    }
}
