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
            Part::Left => [-6.7, -3.6],
            Part::Right => [6.7, -3.6],
            Part::Tail => [0.0, -9.1],
            Part::Nose => [0.0, 10.5],
        }
    }
    fn lines(self) -> &'static [[[f64; 2]; 2]] {
        match self {
            Part::Left => &[[[-1.9, 1.2], [-6.65, -3.0]], [[-6.65, -3.0], [-6.65, -5.2]], [[-6.65, -5.2], [-4.42, -7.6]]],
            Part::Right => &[[[1.9, 1.2], [6.65, -3.0]], [[6.65, -3.0], [6.65, -5.2]], [[6.65, -5.2], [4.42, -7.6]]],
            Part::Tail => &[[[-4.42, -9.0], [4.42, -9.0]], [[-4.42, -9.0], [-4.42, -7.6]], [[4.42, -9.0], [4.42, -7.6]]],
            Part::Nose => &[[[0.0, 3.0], [0.0, 10.45]]],
        }
    }
}

/// How far the nearest thing is from a part, metres, and which it is.
pub fn room(jet: &Towed, load: &Load, part: Part, things: &[Thing]) -> (f64, &'static str) {
    let mine: Vec<_> = part.lines().iter().map(|line| line.map(|[r, a]| jet.place(load, r, a))).collect();
    let far = |t: &Thing| (t.lines.iter().flat_map(|(line, thick)| mine.iter().map(move |m| between(*m, *line) - thick)).fold(f64::MAX, f64::min).max(0.0), t.name);
    things.iter().map(far).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f64::MAX, ""))
}
