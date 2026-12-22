//! Hands that make the jet easy, without touching how it flies. They work the same stick and lever as
//! anybody else, and the jet answers as it always does.
//!
//! With help on, a stick or a key says how far to lean; the jet turns level, holds the climb it was left
//! in, keeps its own speed, and rolls upright when let go. On the television remote the thumb slides a
//! ring over the landscape and the jet flies to it. Lifting the thumb leaves the ring where it is.

use crate::safety::roll_to;
use guns_core::math::{G0, approach, atan2, cos, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick, f22};

/// What a helped pilot asks for: right, pull, and power, each -1..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    pub right: f64,
    pub pull: f64,
    /// 1 full afterburner, -1 idle, and between them the jet holds `speed`.
    pub power: f64,
    /// Calibrated airspeed to come back to, m/s.
    pub speed: f64,
}

/// Where a thumb has put the ring: compass heading and climb, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ring {
    pub heading: f64,
    pub climb: f64,
    pub power: f64,
    pub speed: f64,
    /// Seconds since anybody moved it, for whoever would like to know that a pilot is content.
    pub still: f64,
}

impl Ring {
    pub fn direction(&self) -> V3 {
        V3::from_heading(self.heading, self.climb)
    }
}

const STEEPEST: f64 = 50.0;
/// Bank for a full lean, and with a full pull as well.
const LEAN: f64 = 62.0;
const HARD: f64 = 84.0;
/// The most G that help ever asks for.
const MOST: f64 = 7.5;

/// What help remembers from tick to tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helper {
    right: f64,
    pull: f64,
    climb: f64,
}

impl Helper {
    pub fn new(jet: &Jet) -> Helper {
        Helper { right: 0.0, pull: 0.0, climb: jet.vel.elevation().clamp(-deg(STEEPEST), deg(STEEPEST)) }
    }

    pub fn lean(&mut self, want: &Lean, jet: &Jet) -> Stick {
        // A key is all or nothing. Taking a moment over it leaves room for a tap.
        let ease = |now: f64, want: f64, on: f64, off: f64| approach(now, want, DT / if want.abs() > now.abs() { on } else { off });
        self.right = ease(self.right, want.right.clamp(-1.0, 1.0), 0.35, 0.18);
        self.pull = ease(self.pull, want.pull.clamp(-1.0, 1.0), 0.45, 0.15);
        let climb = jet.vel.elevation();
        if self.pull.abs() > 0.05 {
            self.climb = climb.clamp(-deg(STEEPEST), deg(STEEPEST));
        }
        let bank = deg(self.right * (LEAN + (HARD - LEAN) * self.pull.max(0.0)));
        let level = holding(jet, self.climb);
        let g = if self.pull >= 0.0 {
            level + self.pull * (jet.pull_available().min(MOST) - level).max(0.0)
        } else {
            level + self.pull * (level + 0.6)
        };
        Stick { g: Some(g), roll: roll_to(jet, bank), power: power(want.power, want.speed), ..Default::default() }
    }

    /// Turn and climb toward the ring, hard when it is far and gently when it is near.
    pub fn follow(&mut self, ring: &Ring, jet: &Jet) -> Stick {
        let aside = wrap_pi(ring.heading - jet.vel.heading());
        // Slowly enough into the last few degrees to arrive with the wings level.
        let turn = 1.1 * aside;
        let bank = atan2(jet.tas() * turn * cos(ring.climb), G0).clamp(-deg(HARD), deg(HARD));
        self.climb = ring.climb.clamp(-deg(STEEPEST), deg(STEEPEST));
        Stick { g: Some(holding(jet, self.climb).min(MOST)), roll: roll_to(jet, bank), power: power(ring.power, ring.speed), ..Default::default() }
    }
}

/// Load that holds a climb at the bank the jet has now, and corrects what is left of the error in about a
/// second. On its side the jet has nothing to hold itself up with, and only so much is spent on trying.
fn holding(jet: &Jet, climb: f64) -> f64 {
    let bank = jet.lift_bank();
    let now = jet.vel.elevation();
    let correction = (1.2 * jet.tas() / G0 * (climb - now)).clamp(-1.0, 3.0);
    if cos(bank) <= 0.0 { 1.0 } else { ((cos(now) + correction) / cos(bank).max(0.16)).clamp(-0.5, 6.5) }
}

fn power(push: f64, speed: f64) -> Power {
    if push > 0.5 {
        Power::Lever(f22::LEVER_MAX)
    } else if push < -0.5 {
        Power::Lever(0.0)
    } else {
        Power::Speed(speed)
    }
}

/// A thumb on the remote's pad, sliding the ring about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide {
    last: Option<(f64, f64)>,
    ring: Option<(f64, f64)>,
    /// Degrees slid since the ring last counted as moved, and seconds since then.
    slid: (f64, f64),
    pub still: f64,
}

/// A thumb that slides the ring less than this is resting.
const RESTING: f64 = 1.5;

/// How far the ring goes for a slide of half the pad, degrees.
const ACROSS: f64 = 30.0;
const UPWARD: f64 = 14.0;
/// The furthest the ring may lie from where the jet is going, degrees.
const ASIDE: f64 = 48.0;
const ABOVE: f64 = 26.0;

impl Slide {
    /// Where the ring is now. `at` is the thumb on the pad, -1..1, when there is one.
    pub fn ring(&mut self, at: Option<[f32; 2]>, vel: V3) -> (f64, f64) {
        let (heading, climb) = (vel.heading(), vel.elevation());
        let (mut h, mut c) = self.ring.unwrap_or((heading, climb.clamp(-0.2, 0.2)));
        let now = at.map(|[x, y]| (x as f64, y as f64));
        if let (Some((x, y)), Some((was_x, was_y))) = (now, self.last) {
            let (right, up) = (ACROSS * (x - was_x), UPWARD * (y - was_y));
            h += deg(right);
            c += deg(up);
            self.slid = (self.slid.0 + right, self.slid.1 + up);
            if self.slid.0.abs() + self.slid.1.abs() > RESTING {
                (self.slid, self.still) = ((0.0, 0.0), 0.0);
            }
        }
        self.last = now;
        h = heading + wrap_pi(h - heading).clamp(-deg(ASIDE), deg(ASIDE));
        c = c.clamp(climb - deg(ABOVE), climb + deg(ABOVE)).clamp(-deg(40.0), deg(STEEPEST));
        self.ring = Some((h, c));
        (h, c)
    }

    /// Somebody else is flying: the ring lies wherever the jet is going until the thumb slides it from there.
    pub fn carried(&mut self) {
        self.ring = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{Flight, Intent};
    use crate::land::Plain;
    use guns_core::units::KT;
    use guns_flight::Handling;

    const SPEED: f64 = 420.0 * KT;

    fn fly(flight: &mut Flight, seconds: f64, intent: Intent) {
        (0..(seconds * 120.0) as u32).for_each(|_| flight.step(&intent, &Plain));
    }

    #[test]
    fn a_lean_turns_level_and_letting_go_rolls_upright() {
        for law in [Handling::Original, Handling::Corrected] {
            let mut f = Flight::new(law);
            let (high, way) = (f.jet.pos.y, f.jet.vel.heading());
            fly(&mut f, 8.0, Intent::Lean(Lean { right: 1.0, speed: SPEED, ..Default::default() }));
            assert!((f.jet.lift_bank() - deg(LEAN)).abs() < deg(5.0), "{law:?} {}", f.jet.lift_bank());
            assert!(wrap_pi(f.jet.vel.heading() - way) > deg(28.0) && (f.jet.pos.y - high).abs() < 40.0, "{law:?} {}", f.jet.pos.y - high);
            fly(&mut f, 3.0, Intent::Lean(Lean { speed: SPEED, ..Default::default() }));
            assert!(f.jet.lift_bank().abs() < deg(2.0) && f.jet.vel.elevation().abs() < deg(2.0), "{law:?}");
        }
    }

    #[test]
    fn a_pull_climbs_and_the_climb_stays() {
        let mut f = Flight::new(Handling::Original);
        fly(&mut f, 1.5, Intent::Lean(Lean { pull: 0.5, speed: SPEED, ..Default::default() }));
        let climb = f.jet.vel.elevation();
        fly(&mut f, 3.0, Intent::Lean(Lean { speed: SPEED, ..Default::default() }));
        assert!(climb > deg(8.0) && (f.jet.vel.elevation() - climb).abs() < deg(4.0), "{climb} {}", f.jet.vel.elevation());
    }

    #[test]
    fn the_jet_goes_to_the_ring_and_stays_there() {
        for law in [Handling::Original, Handling::Corrected] {
            for (aside, climb) in [(40.0, 0.0), (-40.0, 8.0), (10.0, -4.0)] {
                let mut f = Flight::new(law);
                let ring = Ring { heading: f.jet.vel.heading() + deg(aside), climb: deg(climb), power: 0.0, speed: SPEED, still: 0.0 };
                fly(&mut f, 8.0, Intent::Ring(ring));
                let off = f.jet.vel.angle_to(ring.direction());
                assert!(off < deg(1.5), "{law:?} {aside} {climb}: {} degrees off", guns_core::units::to_deg(off));
                assert!(f.jet.lift_bank().abs() < deg(8.0));
            }
        }
    }

    #[test]
    fn lifting_the_thumb_leaves_the_ring() {
        let mut s = Slide::default();
        let way = V3::from_heading(1.0, 0.0) * 200.0;
        s.ring(Some([0.0, 0.0]), way);
        let there = s.ring(Some([0.5, 0.2]), way);
        assert!((there.0 - 1.0 - deg(15.0)).abs() < 1e-6 && there.1 > 0.04);
        assert_eq!(s.ring(None, way), there);
        // Coming down somewhere else moves nothing.
        assert_eq!(s.ring(Some([-0.8, -0.8]), way), there);
        // And it cannot be lost off the side of the picture.
        (0..40).for_each(|i| _ = s.ring(Some([if i % 2 == 0 { -1.0 } else { 1.0 }, 0.0]).filter(|a| a[0] > 0.0 || i % 4 == 0), way));
        assert!(wrap_pi(s.ring(None, way).0 - 1.0).abs() <= deg(ASIDE) + 1e-9);
    }
}
