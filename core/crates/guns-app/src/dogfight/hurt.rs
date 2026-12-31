//! What a strike does to an aircraft, by where it lands: smoke, a wounded engine or a control, and then down. Nothing here knows
//! about time. The fight says what struck, and this says what is the matter afterwards.

use super::gun::Hit;
use crate::shape::{BODY, TAILPLANE, WING};
use guns_core::math::v3;
use guns_core::V3;

/// How much of a beating brings one down. A round is worth one anywhere but in the nose, where one is worth two.
pub const DOWN: f64 = 4.0;

/// Which part of an aircraft a round landed on. True is the right one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Body,
    Nose,
    Engine(bool),
    Wing(bool),
    Tail(bool),
}

/// What a strike did, for the sound and the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    /// Holes, and smoke from them.
    Smoke,
    /// A control is wounded: it pulls to that side.
    Control,
    /// An engine is wounded, and burns.
    Engine,
    /// An engine is out.
    EngineOut,
    /// The nose: the jet's own brains.
    Heavy,
    /// That one brought it down.
    Down,
}

/// Where a line through `from`, going `way`, is inside a box of these half-sizes round the origin: from where to where along it.
fn through(from: V3, way: V3, half: V3) -> Option<(f64, f64)> {
    let (mut into, mut out) = (f64::MIN, f64::MAX);
    for (f, w, h) in [(from.x, way.x, half.x), (from.y, way.y, half.y), (from.z, way.z, half.z)] {
        if w.abs() < 1e-12 {
            if f.abs() > h {
                return None;
            }
            continue;
        }
        let (a, b) = ((-h - f) / w, (h - f) / w);
        into = into.max(a.min(b));
        out = out.min(a.max(b));
    }
    (into <= out).then_some((into, out))
}

/// Where a round landed, on what and at what point in the aircraft's own axes. Its way is taken to go straight over the tick it
/// struck in. A way that misses the aircraft but passes near enough to count lands on the nearest part of it.
pub fn lands(hit: &Hit) -> (Part, V3) {
    let near = hit.att.unrotate(hit.nearest);
    let way = hit.att.unrotate(hit.way);
    let boxes = [BODY, WING, TAILPLANE];
    let mut first: Option<(f64, usize, V3)> = None;
    let mut closest: Option<(f64, usize, V3)> = None;
    for (i, (middle, half)) in boxes.iter().enumerate() {
        let from = near - *middle;
        if let Some((into, _)) = through(from, way, *half)
            && first.is_none_or(|f| into < f.0)
        {
            first = Some((into, i, from + way * into + *middle));
        }
        let at = v3(from.x.clamp(-half.x, half.x), from.y.clamp(-half.y, half.y), from.z.clamp(-half.z, half.z));
        let off = (from - at).length_sq();
        if closest.is_none_or(|c| off < c.0) {
            closest = Some((off, i, at + *middle));
        }
    }
    let (which, at) = first.or(closest).map_or((0, near), |(_, i, at)| (i, at));
    let right = at.x > 0.0;
    // The box of the tailplanes runs across between them too, where the engines are.
    let which = if which == 2 && at.x.abs() < BODY.1.x { 0 } else { which };
    (
        match which {
            0 if at.z < -3.5 => Part::Engine(right),
            0 if at.z > 3.0 => Part::Nose,
            0 => Part::Body,
            1 => Part::Wing(right),
            _ => Part::Tail(right),
        },
        at,
    )
}

/// What is the matter with an aircraft. Nothing, until it is struck.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hurt {
    /// How much of a beating it has had: [`DOWN`] brings it down.
    pub done: f64,
    /// How much of its thrust each engine still gives: the left, then the right.
    pub engines: [f64; 2],
    /// How hard it rolls to a wounded side, as a share of the stick: right is positive.
    pub pulls: f64,
    /// What the holes add to the drag of the clean aircraft.
    pub drag: f64,
}

impl Hurt {
    pub fn whole() -> Hurt {
        Hurt { engines: [1.0; 2], ..Default::default() }
    }

    /// A round has landed on this part. Says what it did.
    pub fn strike(&mut self, part: Part) -> Blow {
        let blow = match part {
            Part::Body => Blow::Smoke,
            Part::Nose => Blow::Heavy,
            Part::Engine(right) => {
                let engine = &mut self.engines[usize::from(right)];
                // The first wound halves it, and the next puts it out.
                *engine = (*engine - 0.5).max(0.0);
                if *engine > 0.0 { Blow::Engine } else { Blow::EngineOut }
            }
            Part::Wing(right) | Part::Tail(right) => {
                self.pulls = (self.pulls + if right { 0.15 } else { -0.15 }).clamp(-0.3, 0.3);
                self.drag += 0.004;
                Blow::Control
            }
        };
        self.done += match part {
            Part::Nose => 2.0,
            _ => 1.0,
        };
        if self.gone() { Blow::Down } else { blow }
    }

    /// It will not fly again.
    pub fn gone(&self) -> bool {
        self.done >= DOWN || self.engines == [0.0; 2]
    }

    /// The share of its thrust the engines still give.
    pub fn thrust(&self) -> f64 {
        0.5 * (self.engines[0] + self.engines[1])
    }

    /// Smoke and fire, 0..1, for the picture.
    pub fn burning(&self) -> (f32, f32) {
        let smoke = if self.done >= 1.0 { (0.35 + 0.1 * self.done).min(0.8) } else { 0.0 };
        (smoke as f32, ((1.0 - self.thrust()) * 0.9).min(1.0) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::HALF_SPAN;
    use guns_core::{Quat, v3};

    /// A round whose way passes `nearest` from the middle of a level aircraft, going `way`.
    fn hit(nearest: V3, way: V3) -> Hit {
        Hit { mine: true, at: nearest, wide: nearest.length(), nearest, way: way.unit(), att: Quat::IDENTITY }
    }

    #[test]
    fn where_it_lands_is_what_it_lands_on() {
        // From behind: the engines through the nozzles, and the tailplanes either side of them.
        assert_eq!(lands(&hit(V3::ZERO, V3::FORWARD)).0, Part::Engine(false));
        assert_eq!(lands(&hit(v3(1.0, 0.0, 0.0), V3::FORWARD)).0, Part::Engine(true));
        assert_eq!(lands(&hit(v3(3.0, 0.0, 0.0), V3::FORWARD)).0, Part::Tail(true));
        // From below and from behind, out by the tip: the wing.
        assert_eq!(lands(&hit(v3(5.0, 0.0, 0.0), V3::UP)).0, Part::Wing(true));
        assert_eq!(lands(&hit(v3(5.0, 0.0, 0.0), V3::FORWARD)).0, Part::Wing(true));
        // Across: out along the wing first, then the body behind it; the nose ahead of the wing; a tailplane before the rest.
        assert_eq!(lands(&hit(v3(0.0, 0.35, 0.0), V3::RIGHT)).0, Part::Wing(false));
        assert_eq!(lands(&hit(v3(0.0, 0.0, 0.0), V3::UP)).0, Part::Body);
        assert_eq!(lands(&hit(v3(0.0, 0.0, 4.0), -V3::RIGHT)).0, Part::Nose);
        assert_eq!(lands(&hit(v3(0.0, 0.0, -6.0), -V3::RIGHT)).0, Part::Tail(true));
        // Near enough to count, and off the aircraft: it lands on the nearest part, at the tip or the skin.
        let (part, at) = lands(&hit(v3(10.0, 2.0, 0.0), V3::FORWARD));
        assert_eq!((part, at), (Part::Wing(true), v3(HALF_SPAN, 0.55, 0.0)));
        assert_eq!(lands(&hit(v3(0.0, 9.0, 0.0), V3::FORWARD)).0, Part::Body);
        assert_eq!(lands(&hit(v3(0.0, 9.0, 8.0), V3::FORWARD)).0, Part::Nose);
        // Slanting in from behind and above, it lands where it first comes to the aircraft: over the nozzles it is above
        // them, so it comes down through the spine behind the cockpit.
        let (part, at) = lands(&hit(v3(0.5, 0.2, 0.0), v3(0.0, -0.3, 1.0)));
        assert!(part == Part::Body && (at.z + 2.6667).abs() < 0.001 && at == v3(0.5, 1.0, at.z), "{part:?} {at:?}");
        let (part, at) = lands(&hit(v3(0.5, 0.2, 0.0), v3(0.0, -0.1, 1.0)));
        assert!(part == Part::Engine(true) && (at.z + 8.0).abs() < 0.001, "{part:?} {at:?}");
    }

    #[test]
    fn smoke_a_wounded_engine_or_control_and_then_down() {
        let mut hurt = Hurt::whole();
        assert_eq!((hurt.burning(), hurt.gone(), hurt.thrust()), ((0.0, 0.0), false, 1.0));
        assert_eq!(hurt.strike(Part::Body), Blow::Smoke);
        assert_eq!(hurt.burning(), (0.45, 0.0));
        assert_eq!(hurt.strike(Part::Wing(true)), Blow::Control);
        assert!(!hurt.gone() && hurt.pulls > 0.0 && hurt.drag > 0.0);
        assert_eq!(hurt.strike(Part::Wing(false)), Blow::Control);
        assert_eq!(hurt.strike(Part::Body), Blow::Down);
        assert!(hurt.gone());
        // An engine is wounded, and then out: he goes on for a moment on one.
        let mut hurt = Hurt::whole();
        assert_eq!(hurt.strike(Part::Engine(false)), Blow::Engine);
        assert!(!hurt.gone() && (hurt.thrust() - 0.75).abs() < 1e-12 && hurt.burning().1 > 0.2);
        assert_eq!(hurt.strike(Part::Engine(false)), Blow::EngineOut);
        assert!(!hurt.gone() && (hurt.thrust() - 0.5).abs() < 1e-12);
        assert_eq!(hurt.strike(Part::Engine(true)), Blow::Engine);
        assert_eq!(hurt.strike(Part::Engine(true)), Blow::Down);
        // In the nose, one round is worth two.
        let mut hurt = Hurt::whole();
        assert_eq!(hurt.strike(Part::Nose), Blow::Heavy);
        assert_eq!(hurt.strike(Part::Nose), Blow::Down);
    }
}
