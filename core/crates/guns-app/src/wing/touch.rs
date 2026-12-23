//! Whether two aircraft touch, and how much air is left between them.
//!
//! Each is a few boxes: the body, the wing, the tailplanes and the two fins. Sizes come from the published span
//! and length, and the rest was measured off the game's own model.

use guns_core::math::{cos, sin};
use guns_core::{Quat, V3, v3};

struct Box {
    middle: V3,
    half: V3,
    /// Leaning out, radians, for a fin.
    lean: f64,
}

/// Which shape somebody is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Build {
    #[default]
    Raptor,
    /// The trainer, which is little more than half as wide.
    Swift,
}

impl Build {
    fn parts(self) -> &'static [Box; 5] {
        if self == Build::Swift { &SWIFT } else { &PARTS }
    }
}

const PARTS: [Box; 5] = [
    Box { middle: v3(0.0, 0.0, 0.0), half: v3(1.9, 0.95, 9.3), lean: 0.0 },
    Box { middle: v3(0.0, 0.1, -1.6), half: v3(6.78, 0.16, 2.7), lean: 0.0 },
    Box { middle: v3(0.0, 0.0, -7.6), half: v3(4.4, 0.14, 1.6), lean: 0.0 },
    Box { middle: v3(2.5, 1.8, -6.0), half: v3(0.12, 1.5, 1.7), lean: 0.49 },
    Box { middle: v3(-2.5, 1.8, -6.0), half: v3(0.12, 1.5, 1.7), lean: -0.49 },
];
const SWIFT: [Box; 5] = [
    Box { middle: v3(0.0, 0.0, 3.1), half: v3(0.5, 0.75, 4.0), lean: 0.0 },
    Box { middle: v3(0.0, -0.1, -3.8), half: v3(0.85, 0.65, 2.9), lean: 0.0 },
    Box { middle: v3(0.0, -0.4, -0.6), half: v3(3.88, 0.10, 1.3), lean: 0.0 },
    Box { middle: v3(0.0, -0.13, -5.6), half: v3(2.13, 0.08, 0.9), lean: 0.0 },
    Box { middle: v3(0.0, 1.4, -4.8), half: v3(0.08, 1.1, 1.3), lean: 0.0 },
];
/// Nothing sticks out further than this.
const REACH: f64 = 9.6;

struct Placed {
    middle: V3,
    axes: [V3; 3],
    half: [f64; 3],
}

fn placed(build: Build, pos: V3, att: Quat) -> [Placed; 5] {
    let (right, up, ahead) = (att.right(), att.up(), att.forward());
    build.parts().each_ref().map(|b| {
        let (s, c) = (sin(b.lean), cos(b.lean));
        Placed {
            middle: pos + right * b.middle.x + up * b.middle.y + ahead * b.middle.z,
            axes: [right * c - up * s, up * c + right * s, ahead],
            half: [b.half.x, b.half.y, b.half.z],
        }
    })
}

/// Room between two boxes: the widest gap that shows from any side. Less than nothing when they overlap.
fn between(a: &Placed, b: &Placed) -> f64 {
    let d = b.middle - a.middle;
    let gap = |n: V3| {
        let reach = |of: &Placed| (0..3).map(|i| of.axes[i].dot(n).abs() * of.half[i]).sum::<f64>();
        d.dot(n).abs() - reach(a) - reach(b)
    };
    let mut most = f64::MIN;
    for n in a.axes.iter().chain(&b.axes) {
        most = most.max(gap(*n));
    }
    for m in &a.axes {
        for n in &b.axes {
            let edge = m.cross(*n);
            if edge.length_sq() > 1e-4 {
                most = most.max(gap(edge.unit()));
            }
        }
    }
    most
}

/// Metres of air between two aircraft, never more than there is. Far apart it is only roughly right.
pub fn room(a: (V3, Quat), b: (V3, Quat)) -> f64 {
    between_two((Build::Raptor, a.0, a.1), (Build::Raptor, b.0, b.1))
}

/// The same for any two shapes.
pub fn between_two((one, at, att): (Build, V3, Quat), (other, there, his): (Build, V3, Quat)) -> f64 {
    let (a, b) = ((at, att), (there, his));
    let apart = (a.0 - b.0).length() - 2.0 * REACH;
    if apart > 4.0 {
        return apart;
    }
    let (a, b) = (placed(one, a.0, a.1), placed(other, b.0, b.1));
    let mut least = f64::MAX;
    for a in &a {
        for b in &b {
            // Two balls round them say soon enough that these are not the nearest.
            let round = |p: &Placed| (p.half[0] * p.half[0] + p.half[1] * p.half[1] + p.half[2] * p.half[2]).sqrt();
            if (a.middle - b.middle).length() - round(a) - round(b) < least {
                least = least.min(between(a, b));
            }
        }
    }
    least
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trainers_are_three_feet_apart_where_they_fly() {
        let (level, at) = (Quat::from_heading_pitch_bank(0.0, 0.0, 0.0), crate::wing::FINGERTIP.of(Build::Swift));
        let room = between_two((Build::Swift, V3::ZERO, level), (Build::Swift, v3(at.right, 0.0, 0.0), level));
        assert!((room - 0.91).abs() < 0.05, "{room}");
    }

    #[test]
    fn wing_tips_meet_where_they_should() {
        let level = Quat::from_heading_pitch_bank(0.0, 0.0, 0.0);
        let beside = |at: V3| room((V3::ZERO, level), (at, level));
        assert!((beside(v3(15.1, 0.0, 0.0)) - 1.54).abs() < 0.02);
        assert!(beside(v3(13.0, 0.0, 0.0)) < 0.0);
        // Under him, and tucked in behind his wing where a box round the whole jet would say they touch.
        assert!(beside(v3(0.0, -3.5, 0.0)) > 0.0 && beside(v3(9.0, -0.8, -12.0)) > 0.0);
        assert!(beside(v3(2.0, 0.2, -17.0)) < 0.0);
    }
}
