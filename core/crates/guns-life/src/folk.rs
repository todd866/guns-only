//! People. They get on with things until they hear the jet, and then each does as he is made: waves,
//! shakes a fist, films it, or holds his ears.

use crate::chance::{pick, wander};
use crate::country::Country;
use crate::ears::Ears;
use crate::picture::{Body, Moment, Picture, Shape};
use guns_core::math::{TAU, sin, smoothstep};
use guns_core::{Quat, V3, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    Waves,
    ShakesFist,
    /// Holds up a camera, and has it ready.
    Films,
    CoversEars,
    /// Guides aircraft with two wands, jet or no jet.
    Marshals,
}

pub struct Person {
    pub at: V3,
    pub facing: f64,
    pub temper: Temper,
    pub seed: u32,
    pub ears: Ears,
}

const COATS: [[f32; 3]; 8] = [
    [0.05, 0.08, 0.17],
    [0.33, 0.035, 0.025],
    [0.42, 0.38, 0.30],
    [0.60, 0.26, 0.02],
    [0.06, 0.12, 0.07],
    [0.035, 0.035, 0.038],
    [0.52, 0.50, 0.46],
    [0.10, 0.28, 0.38],
];

impl Person {
    pub fn new(at: [f64; 2], facing: f64, temper: Temper, seed: u32, land: &dyn Country) -> Person {
        Person { at: v3(at[0], land.height(at[0], at[1]), at[1]), facing, temper, seed, ears: Ears::new(if temper == Temper::ShakesFist { 380.0 } else { 900.0 }, 14.0) }
    }

    pub fn anyone(at: [f64; 2], seed: u32, land: &dyn Country) -> Person {
        let temper = match pick(seed, 0, 1) {
            p if p < 0.45 => Temper::Waves,
            p if p < 0.68 => Temper::ShakesFist,
            p if p < 0.88 => Temper::Films,
            _ => Temper::CoversEars,
        };
        Person::new(at, pick(seed, 0, 2) * TAU, temper, seed, land)
    }

    pub fn show(&self, now: &Moment<'_>, jet: V3, out: &mut Picture) {
        let Moment { time, sight, .. } = *now;
        if !sight.shows(self.at + V3::UP, 1.0) {
            return;
        }
        let own = |what: i32| pick(self.seed, 0, what);
        let mut way = V3::from_heading(self.facing + 0.5 * wander(time / 11.0 + own(3) * 60.0, self.seed), 0.0);
        // At work: arms a little out, moving.
        let busy = 0.35 + 0.25 * sin(time * 1.7 + own(4) * TAU);
        let (mut right, mut left, mut hand) = (busy, 0.3, 0.0);
        if self.temper == Temper::Marshals {
            let beat = 0.5 + 0.5 * sin(time * 3.0);
            (right, left) = (2.0 + 0.8 * beat, 2.0 + 0.8 * beat);
        } else if let Some((t, _)) = self.ears.since(time) {
            // A moment to find it, then follow it round until it has gone.
            let held = smoothstep(t, 0.15 + 0.4 * own(5), 0.7 + 0.5 * own(5)) * (1.0 - smoothstep(t, 9.0 + 4.0 * own(6), 12.0 + 4.0 * own(6)));
            let to_jet = (jet - self.at).flat().unit_or(way);
            way = way.lerp(to_jet, held).unit_or(way);
            let (r, l) = match self.temper {
                Temper::Waves => (2.75, if own(7) < 0.4 { 2.7 } else { 0.1 }),
                Temper::ShakesFist => (2.25 + 0.45 * sin(time * 15.0), 0.6),
                Temper::Films => (1.75, 1.75),
                _ => (2.55, 2.55),
            };
            (right, left) = (right + (r - right) * held, left + (l - left) * held);
            hand = if self.temper == Temper::Waves { held * 0.55 } else { 0.0 };
        }
        out.add(Body {
            shape: Shape::Person,
            at: self.at,
            turn: Quat::look(way, V3::UP),
            scale: (0.94 + 0.12 * own(8)) as f32,
            tint: if self.temper == Temper::Marshals { [0.62, 0.55, 0.02] } else { COATS[(own(9) * 8.0) as usize % 8] },
            pose: [(time * 9.0 + own(10) * TAU).rem_euclid(TAU) as f32, hand as f32, right as f32, left as f32],
            vel: V3::ZERO,
        });
    }
}
