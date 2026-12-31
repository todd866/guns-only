//! The air behind a wing. Lift leaves two vortices trailing from near the tips, turning so that the air
//! between them goes down and the air outside them goes up. Whoever flies there is lifted, tilted, turned and
//! pushed by them, unevenly from one wing tip to the other.
//!
//! The shape is textbook: a pair of vortices whose strength follows from the lift, 0.785 of a span apart, with
//! a core that turns like a solid wheel, added up in strips across the wing that meets them. The size of the
//! core and how the pair dies away are surrogates. It is held against what NASA measured with two F/A-18s in
//! 2001 (NASA/TM-2002-210732 and 210723): the roll away from the leader is greatest when the wings overlap by
//! 13% of a span, turns over at 25%, and takes less than 15% of the stick; and drag falls by about a fifth.
//!
//! Left out: what the wing man does to the leader, which NASA found to be nothing worth measuring, the pitching
//! moment, and the hot air from the engines.

use crate::air::steady_wind;
use crate::f22::SIDE_FORCE;
use crate::jet::Jet;
use guns_core::math::{G0, PI, TAU, exp};
use guns_core::units::FT;
use guns_core::{DT, V3};
use std::collections::VecDeque;

/// Force and moment on a jet from outside itself: newtons, and newton metres to roll right, pitch up and yaw right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outside {
    pub force: V3,
    pub moment: V3,
    /// How unevenly the air meets the wing, radians of angle of attack: what shakes it.
    pub rough: f64,
}

impl Outside {
    pub fn and(self, o: Outside) -> Outside {
        Outside { force: self.force + o.force, moment: self.moment + o.moment, rough: self.rough.max(o.rough) }
    }
}

/// Wing tip to wing tip of the jet that leaves them, metres.
const SPAN: f64 = 42.8 * FT;
/// Distance between the two vortices once they have rolled up, for the lift of an ordinary wing.
const APART: f64 = 0.25 * PI * SPAN;
/// Radius of the core, metres, new. (surrogate: 5% of the span)
const CORE: f64 = 0.05 * SPAN;
/// How fast its square grows, m2/s, and how long until it has lost most of its strength, seconds. (surrogates)
const SPREADS: f64 = 0.02;
const LASTS: f64 = 45.0;
/// On the ground it is rubbed out sooner, seconds. (surrogate)
const GROUND_LASTS: f64 = 12.0;
/// Ticks between places remembered, and how many.
const EVERY: u32 = 8;
const KEPT: usize = 450;
/// Strips across the wing of whoever meets it.
const STRIPS: usize = 12;
/// Chord at the tip as a share of that at the root.
const TAPER: f64 = 0.17;
/// The share of a strip's own lift that is left once the rest of the wing has had its say. (surrogate)
const SHARE: f64 = 0.62;
/// The share of the push forward that is left after the tail and the ailerons have been held against the rest of
/// it. (fitted to the fifth less drag that was measured)
const FORWARD: f64 = 0.65;
/// Further from the pair than this nobody would notice it, metres.
const REACH: f64 = 45.0;

/// Where a wing was, how strong a pair it left there, and when.
#[derive(Clone, Copy, Debug)]
struct Shed {
    middle: V3,
    right: V3,
    strength: f64,
    /// The ground under it, metres above the sea.
    ground: f64,
    tick: u64,
}

impl Shed {
    /// How fast the two of them carry each other down.
    fn sinks(&self) -> f64 {
        self.strength / (TAU * APART)
    }
    /// How far down they can go before they are as near to the ground as to each other.
    fn room(&self) -> f64 {
        (self.middle.y - self.ground - 0.5 * APART).max(0.0)
    }
}

/// What one jet has left behind it.
#[derive(Clone, Debug, Default)]
pub struct Wake {
    shed: VecDeque<Shed>,
    tick: u64,
    /// The wing as it is now, where the newest of it begins.
    now: Option<Shed>,
}

/// Lift, as the strength of the pair it leaves: m2/s.
fn strength(jet: &Jet) -> f64 {
    jet.mass * G0 * jet.lift_g / (jet.air().density * jet.tas().max(40.0) * APART)
}

impl Wake {
    /// One tick of flying, over ground of this height.
    pub fn leave(&mut self, jet: &Jet, ground: f64) {
        self.tick += 1;
        let along = jet.along();
        let right = jet.att.right().reject(along).unit_or(jet.att.right());
        let now = Shed { middle: jet.pos, right, strength: strength(jet), ground, tick: self.tick };
        self.now = Some(now);
        if self.tick.is_multiple_of(u64::from(EVERY)) {
            self.shed.push_front(now);
            self.shed.truncate(KEPT);
        }
    }

    /// Where a piece of it has got to: blown along by the wind, and carried down by itself.
    fn place(&self, s: &Shed) -> V3 {
        let age = (self.tick - s.tick) as f64 * DT;
        let at = s.middle + steady_wind(s.middle) * age;
        at - V3::UP * (s.sinks() * age).min(s.room())
    }

    /// Half the distance between the two of them, and how long ago they met the ground, seconds. There they stop
    /// sinking and run out to the sides, each carried along by its own reflection.
    fn spread(&self, s: &Shed) -> (f64, f64) {
        let down = ((self.tick - s.tick) as f64 * DT - s.room() / s.sinks().max(0.1)).max(0.0);
        (0.5 * APART + s.sinks() * down, down)
    }

    /// What it does to somebody else.
    pub fn on(&self, me: &Jet) -> Outside {
        let Some((near, next)) = self.nearest(me.pos) else { return Outside::default() };
        let (at, to) = (self.place(&near), self.place(&next));
        // The way the pair lies, from old to new.
        let line = (at - to).unit_or(V3::FORWARD);
        let now = self.now.expect("something has been left");
        let age = (self.tick - near.tick) as f64 * DT;
        let (half, down) = self.spread(&near);
        let (core, left) = (CORE * CORE + SPREADS * age, near.strength * exp(-age / LASTS - down / GROUND_LASTS));
        let along = me.along();
        let speed = me.tas().max(40.0);
        let up = me.att.up().reject(along).unit_or(V3::UP);
        let wing = me.att.right();
        let force = me.dynamic_pressure() * me.frame.wing_area;
        let slope = (me.law.cl(me.alpha() + 0.01, me.shape.flap) - me.law.cl(me.alpha() - 0.01, me.shape.flap)) / 0.02;
        let own = me.mass * G0 * me.lift_g;
        let flow = |point: V3| {
            let mut air = across(&now, point, core);
            for side in [1.0, -1.0] {
                let from = (point - (at + near.right * (side * half))).reject(line);
                // Beside the wing that makes it there is half of it, and further back all.
                let behind = (now.middle - point).dot(line);
                let begun = 0.5 * (1.0 + behind / (behind * behind + from.length_sq() + core).sqrt());
                // On the right it turns so that the air inside goes down, and on the left the other way.
                air += line.cross(from) * (side * left * begun / (TAU * (from.length_sq() + core)));
            }
            air
        };
        let half_span = 0.5 * me.frame.span;
        let mut out = Outside::default();
        let mut mean = 0.0;
        let mut felt = [0.0; STRIPS];
        for (i, f) in felt.iter_mut().enumerate() {
            let eta = (2.0 * i as f64 + 1.0) / STRIPS as f64 - 1.0;
            let chord = (1.0 - (1.0 - TAPER) * eta.abs()) / (0.5 * (1.0 + TAPER)) / STRIPS as f64;
            let raised = flow(me.pos + wing * (eta * half_span)).dot(up) / speed;
            *f = raised;
            mean += raised * chord;
            let more = force * slope * SHARE * chord * raised;
            // Air that comes up tilts what the wing already carries forward, and that is a push.
            let pushed = FORWARD * (own * chord + more) * raised;
            out.force += up * more + along * pushed;
            out.moment.x -= eta * half_span * more;
            out.moment.z -= eta * half_span * pushed;
        }
        // Sideways air against the body and the fins.
        out.force += wing * (force * SIDE_FORCE * flow(me.pos).dot(wing) / speed);
        out.rough = felt.iter().map(|f| (f - mean).abs()).sum::<f64>() / STRIPS as f64;
        out
    }

    /// The two remembered places that somebody is beside, the newer first, when any of it is close enough to feel.
    fn nearest(&self, pos: V3) -> Option<(Shed, Shed)> {
        let now = self.now?;
        let far = |s: &Shed| (self.place(s) - pos).length_sq();
        let last = self.shed.len().checked_sub(1)?;
        // Coarsely, then finely: along a path that hardly bends the distance has one lowest place.
        const JUMP: usize = 12;
        let rough = (0..=last).step_by(JUMP).min_by(|a, b| far(&self.shed[*a]).total_cmp(&far(&self.shed[*b])))?;
        let best = (rough.saturating_sub(JUMP)..=(rough + JUMP).min(last))
            .min_by(|a, b| far(&self.shed[*a]).total_cmp(&far(&self.shed[*b])))?;
        let (newer, older) = if best == 0 { (now, self.shed[0]) } else { (self.shed[best - 1], self.shed[best]) };
        let (newer, older) = if newer.tick == older.tick { (newer, *self.shed.get(1)?) } else { (newer, older) };
        let line = (self.place(&newer) - self.place(&older)).unit_or(V3::FORWARD);
        ((pos - self.place(&newer)).reject(line).length() < REACH + self.spread(&newer).0 && (pos - self.place(&newer)).length() < 3.0 * REACH)
            .then_some((newer, older))
    }
}

/// The wing itself, which lifts the air ahead of it and presses it down behind: a straight piece of vortex from
/// tip to tip.
fn across(wing: &Shed, point: V3, core: f64) -> V3 {
    let (a, b) = (point - (wing.middle - wing.right * (0.5 * APART)), point - (wing.middle + wing.right * (0.5 * APART)));
    let turn = a.cross(b);
    let share = (a - b).dot(a.unit_or(V3::ZERO) - b.unit_or(V3::ZERO));
    turn * (-wing.strength * share / (2.0 * TAU * (turn.length_sq() + core * APART * APART)))
}
