//! The outline of the jet from above, and how much room each part of it has.

pub use crate::back::body::Thing;
use crate::back::body::between;
use guns_flight::car::tow::{Load, Towed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Left,
    Right,
    Tail,
    Nose,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Left, Part::Right, Part::Tail, Part::Nose];
    pub fn name(self) -> &'static str {
        match self {
            Part::Left => "left wing",
            Part::Right => "right wing",
            Part::Tail => "tail",
            Part::Nose => "nose",
        }
    }
    /// Where a label for it goes, right and ahead of the middle.
    pub fn tip(self) -> [f64; 2] {
        match self {
            Part::Left => [-6.8, -2.6],
            Part::Right => [6.8, -2.6],
            Part::Tail => [0.0, -8.4],
            Part::Nose => [0.0, 10.4],
        }
    }
    fn lines(self) -> &'static [[[f64; 2]; 2]] {
        match self {
            Part::Left => &[[[-2.4, 1.5], [-6.78, -2.2]], [[-6.78, -2.2], [-6.78, -3.8]], [[-6.78, -3.8], [-4.4, -6.0]]],
            Part::Right => &[[[2.4, 1.5], [6.78, -2.2]], [[6.78, -2.2], [6.78, -3.8]], [[6.78, -3.8], [4.4, -6.0]]],
            Part::Tail => &[[[-4.4, -8.2], [4.4, -8.2]], [[-4.4, -8.2], [-4.4, -6.0]], [[4.4, -8.2], [4.4, -6.0]]],
            Part::Nose => &[[[0.0, 3.0], [0.0, 10.3]]],
        }
    }
}

/// How far the nearest thing is from a part, metres, and which it is.
pub fn room(jet: &Towed, load: &Load, part: Part, things: &[Thing]) -> (f64, &'static str) {
    let mine: Vec<_> = part.lines().iter().map(|line| line.map(|[r, a]| jet.place(load, r, a))).collect();
    let far = |t: &Thing| (t.lines.iter().flat_map(|(line, thick)| mine.iter().map(move |m| between(*m, *line) - thick)).fold(f64::MAX, f64::min).max(0.0), t.name);
    things.iter().map(far).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f64::MAX, ""))
}
