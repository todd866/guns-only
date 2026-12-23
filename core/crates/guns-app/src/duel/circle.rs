//! Something held in a circle ahead of the nose for long enough.

use guns_core::math::cos;
use guns_core::units::deg;
use guns_core::{DT, JetFrame, V3};

/// What anybody can see of somebody else: where he is, where he is going, and where he points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub pos: V3,
    pub vel: V3,
    pub nose: V3,
}

impl Sight {
    pub fn of(jet: &JetFrame) -> Sight {
        Sight { pos: jet.pos, vel: jet.vel, nose: jet.att.forward() }
    }
}

/// The rule: how wide the circle is, from how near, and for how long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    /// Half its width, degrees.
    pub half: f64,
    /// It counts from this near, metres.
    pub reach: f64,
    /// For so long, seconds.
    pub holds: f64,
    /// It does not count when the two point at each other more nearly than this, degrees from nose to nose. Nothing means
    /// it counts from anywhere.
    pub head_on: f64,
}

impl Circle {
    /// He is inside it, near or far.
    pub fn is_on(&self, me: &Sight, him: &Sight) -> bool {
        (him.pos - me.pos).unit_or(me.nose).dot(me.nose) > cos(deg(self.half))
    }
    pub fn is_near(&self, me: &Sight, him: &Sight) -> bool {
        (him.pos - me.pos).length_sq() < self.reach * self.reach
    }
    /// They come at each other.
    pub fn is_head_on(&self, me: &Sight, him: &Sight) -> bool {
        self.head_on > 0.0 && me.nose.dot(him.nose) < -cos(deg(self.head_on))
    }
    pub fn counts(&self, me: &Sight, him: &Sight) -> bool {
        self.is_on(me, him) && self.is_near(me, him) && !self.is_head_on(me, him)
    }
}

/// How much of it somebody has. A slip costs some of it and not all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    /// 0..1.
    pub share: f64,
    /// It counted this tick.
    pub on: bool,
    /// How long it has counted, all told, seconds.
    pub total: f64,
}

impl Hold {
    /// One tick. True when it is done.
    pub fn step(&mut self, circle: &Circle, me: &Sight, him: &Sight) -> bool {
        self.on = circle.counts(me, him);
        self.total += if self.on { DT } else { 0.0 };
        self.share = (self.share + if self.on { DT } else { -0.5 * DT } / circle.holds).clamp(0.0, 1.0);
        self.share > 1.0 - 1e-9
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    const CIRCLE: Circle = Circle { half: 5.0, reach: 900.0, holds: 1.0, head_on: 60.0 };
    fn at(pos: V3, nose: V3) -> Sight {
        Sight { pos, vel: nose * 180.0, nose }
    }

    #[test]
    fn on_him_and_near_and_not_from_the_front() {
        let me = at(V3::ZERO, V3::FORWARD);
        assert!(CIRCLE.counts(&me, &at(v3(30.0, 0.0, 800.0), V3::FORWARD)));
        assert!(!CIRCLE.counts(&me, &at(v3(90.0, 0.0, 800.0), V3::FORWARD)), "beside it");
        assert!(!CIRCLE.counts(&me, &at(v3(0.0, 0.0, 950.0), V3::FORWARD)), "too far");
        assert!(!CIRCLE.counts(&me, &at(v3(0.0, 0.0, 800.0), -V3::FORWARD)), "from the front");
        assert!(Circle { head_on: 0.0, ..CIRCLE }.counts(&me, &at(v3(0.0, 0.0, 800.0), -V3::FORWARD)));
    }

    #[test]
    fn it_takes_as_long_as_it_says_and_a_slip_costs_some() {
        let (me, on, off) = (at(V3::ZERO, V3::FORWARD), at(V3::FORWARD * 500.0, V3::FORWARD), at(V3::RIGHT * 500.0, V3::FORWARD));
        let ticks = |hold: &mut Hold| (1..1_000).find(|_| hold.step(&CIRCLE, &me, &on)).unwrap();
        assert_eq!(ticks(&mut Hold::default()), 120);
        let mut hold = Hold::default();
        (0..60).for_each(|_| _ = hold.step(&CIRCLE, &me, &on));
        (0..60).for_each(|_| _ = hold.step(&CIRCLE, &me, &off));
        assert_eq!(ticks(&mut hold), 90);
    }
}
