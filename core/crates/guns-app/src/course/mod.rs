//! A way from a start to a finish against the clock, whatever it is gone along in: a car, a drone, a kayak or a wing. Nothing
//! in here knows which. docs/game/courses.md says how to add a course, and how to add a game.
//!
//! - [`read`] turns a text file into a [`Plan`]; [`lay`] puts a plan on the map and gives a [`Course`]: a line, and gates across it.
//! - [`run::Run`] is the clock, which gate is next, and where whoever makes a mistake is put back.
//! - [`tape::Tape`] keeps what the hands did in every tick. Played again it is the ghost.
//! - [`bends`] finds the bends and the crests of a line, and when to say them.
//! - [`page`] draws the clock, one hint at a time, and the finish with "again" lit.
//! - [`check`] looks at every course on the real map: `guns courses`.

pub mod bends;
#[cfg(not(target_arch = "wasm32"))]
pub mod check;
pub mod lay;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod read;
pub mod run;
pub mod tape;

pub use lay::{Course, Line};
pub use read::Plan;
pub use run::Run;

use guns_core::math::{sin_cos, wrap_pi};
use guns_core::{V3, v3};

/// What is gone through: an upright opening. Metres, and heights above the sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// The middle of its foot.
    pub at: V3,
    /// The way that one goes through it, radians.
    pub heading: f64,
    /// Half of how wide it is, and how high.
    pub half: f64,
    pub high: f64,
    /// It counts from behind too.
    pub both: bool,
    /// Metres from the start, along the line.
    pub along: f64,
}

impl Gate {
    /// Whether going from one place to another went through it.
    pub fn passed(&self, from: V3, to: V3) -> bool {
        let (s, c) = sin_cos(self.heading);
        let (a, b) = (from - self.at, to - self.at);
        let ahead = |p: V3| p.x * s + p.z * c;
        let (before, after) = (ahead(a), ahead(b));
        if !(before < 0.0 && after >= 0.0 || self.both && before > 0.0 && after <= 0.0) {
            return false;
        }
        let there = a.lerp(b, before / (before - after));
        (there.x * c - there.z * s).abs() <= self.half && (0.0..=self.high).contains(&there.y)
    }
    /// Its two posts, at the foot.
    pub fn posts(&self) -> [V3; 2] {
        let (s, c) = sin_cos(self.heading);
        [-1.0, 1.0].map(|h| self.at + v3(c, 0.0, -s) * (h * self.half))
    }
    /// Whether somebody who goes this way goes through it forwards.
    pub fn faces(&self, heading: f64) -> bool {
        self.both || wrap_pi(heading - self.heading).abs() < core::f64::consts::FRAC_PI_2
    }
}

/// Every course that comes with the game, by the name of its file.
/// The rally stages come first, in the order that [`crate::wheels::stages`] has them.
pub const ALL: [(&str, &str); 7] = [
    ("potter-marsh", include_str!("all/potter-marsh.txt")),
    ("indian-valley", include_str!("all/indian-valley.txt")),
    ("bird-creek", include_str!("all/bird-creek.txt")),
    ("above-girdwood", include_str!("all/above-girdwood.txt")),
    ("portage", include_str!("all/portage.txt")),
    ("hatcher-pass", include_str!("all/hatcher-pass.txt")),
    ("hangar", include_str!("all/hangar.txt")),
];

pub fn find(name: &str) -> Option<Plan> {
    let (_, text) = ALL.iter().find(|(n, _)| *n == name)?;
    Plan::read(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gate_is_gone_through_and_not_round() {
        let gate = Gate { at: v3(10.0, 5.0, 0.0), heading: core::f64::consts::FRAC_PI_2, half: 4.0, high: 3.0, both: false, along: 0.0 };
        let go = |a: [f64; 3], b: [f64; 3]| gate.passed(v3(a[0], a[1], a[2]), v3(b[0], b[1], b[2]));
        assert!(go([9.0, 6.0, 0.0], [11.0, 6.0, 0.0]) && go([9.0, 6.0, 3.9], [10.0, 6.0, 3.9]));
        assert!(!go([11.0, 6.0, 0.0], [9.0, 6.0, 0.0]), "from behind");
        assert!(!go([9.0, 6.0, 4.2], [11.0, 6.0, 4.2]) && !go([9.0, 8.5, 0.0], [11.0, 8.5, 0.0]) && !go([9.0, 4.0, 0.0], [11.0, 4.0, 0.0]));
        assert!(!go([10.0, 6.0, 0.0], [11.0, 6.0, 0.0]), "it was through before");
        assert!(Gate { both: true, ..gate }.passed(v3(11.0, 6.0, 0.0), v3(9.0, 6.0, 0.0)));
    }

    #[test]
    fn every_course_can_be_read() {
        for (name, text) in ALL {
            Plan::read(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }
}
