//! What to do next with a stick: roll, stop, pull, and level the wings again. A turn is never one movement, so
//! where to go is taken apart into the one thing that comes next.

use super::{Move, Seen, Skill, Toward, Want, bank};
use guns_core::math::{G0, cos, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{Controls, JetFrame};
use std::cell::Cell;

/// Bank of an ordinary turn, and the most of a hard one, degrees.
const TURN: f64 = 60.0;
/// Wings within this of where they should be are near enough, degrees.
const NEAR: f64 = 13.0;
/// Too fast to follow anybody down a river.
const FAST: f64 = 445.0 * KT;
const SLOW: f64 = 330.0 * KT;
/// The same with the lever right back, where it is only slowing down.
const IDLING: f64 = 400.0 * KT;
/// Steepest that anybody is asked to climb or go down, degrees.
const STEEP: f64 = 11.0;

/// Where to go: how far round, right positive, and how steeply up. Radians.
#[derive(Clone, Copy, Debug)]
struct Way {
    aside: f64,
    climb: f64,
}

fn way(want: &Want, seen: &Seen) -> Way {
    let jet = seen.jet;
    let aside = |heading: f64| wrap_pi(heading - jet.vel.heading());
    let up = |metres: f64| (metres / 900.0).clamp(-deg(STEEP), deg(STEEP));
    let lead = seen.lead.map_or(0.0, |l| aside((l.pos - jet.pos).heading()));
    match (want.skill, want.toward) {
        (Skill::Climb, _) => Way { aside: 0.0, climb: deg(9.0) },
        (_, Toward::Height(h)) => Way { aside: 0.0, climb: up(h - jet.pos.y) },
        (_, Toward::Ground(h)) => Way { aside: lead, climb: up(1.6 * (h - jet.agl)) },
        (_, Toward::Place(p)) => {
            let to = p - jet.pos;
            Way { aside: aside(to.heading()), climb: to.elevation().clamp(-deg(STEEP), deg(STEEP)) }
        }
        (_, Toward::Heading(h)) => Way { aside: aside(h), climb: 0.0 },
        // Round the way it is leaning already. Otherwise toward him.
        (Skill::Turn | Skill::Power, _) => {
            let side = if bank(jet).abs() > deg(20.0) { bank(jet) } else { lead };
            Way { aside: deg(60.0).copysign(side), climb: 0.0 }
        }
        (_, Toward::Lead) | (Skill::Follow | Skill::Low, _) => Way { aside: lead, climb: seen.lead.map_or(0.0, |l| up(l.pos.y - jet.pos.y)) },
        _ => Way { aside: 0.0, climb: 0.0 },
    }
}

/// Bank that goes there: steep when it is far round, and out of it again in time.
fn lean(way: &Way) -> f64 {
    if way.aside.abs() < deg(3.5) { 0.0 } else { (2.4 * way.aside).clamp(-deg(TURN), deg(TURN)) }
}

/// What was asked for last. One thing is finished before the next is asked for, or the drawing would go from one
/// to the other many times a second.
#[derive(Clone, Debug, Default)]
pub struct Asking {
    rolling: Cell<bool>,
    pulling: Cell<bool>,
}

/// The next movement, and what to call it. Nothing while there is nothing to do.
pub fn next(asking: &Asking, want: &Want, seen: &Seen) -> Option<(Move, &'static str)> {
    let jet = seen.jet;
    let now = bank(jet);
    let roll = rolls;
    let pull = |up: f32| Some((Move::Fly([0.0, up]), if up > 0.0 { "PULL" } else { "PUSH" }));
    match want.skill {
        Skill::Roll => return if now.abs() < deg(48.0) { roll(1.0, deg(TURN)) } else { None },
        Skill::Hold | Skill::LetGo => return Some((Move::LetGo, "LET GO")),
        Skill::Look => return Some((Move::Look(1.0), "LOOK")),
        Skill::Level if now.abs() > deg(7.0) => return roll(-now, 0.0),
        Skill::Level => return Some((Move::LetGo, "LET GO")),
        // The wings are over. What he is told to do now is pull.
        Skill::Turn if (deg(30.0)..deg(80.0)).contains(&now.abs()) => {
            asking.rolling.set(false);
            let low = jet.vel.elevation() < deg(if asking.pulling.get() { 7.0 } else { 4.0 });
            asking.pulling.set(low);
            return if low { pull(1.0) } else { None };
        }
        Skill::Power if want.toward == Toward::Nothing || jet.throttle < 0.95 => return Some((Move::Power(1.0), "MORE POWER")),
        Skill::Low | Skill::Follow | Skill::Point | Skill::Compass if jet.cas > FAST && jet.throttle > 0.35 => return Some((Move::Power(-1.0), "LESS POWER")),
        Skill::Low | Skill::Follow | Skill::Point | Skill::Compass if jet.cas < SLOW && jet.throttle < 0.4 || jet.cas < IDLING && jet.throttle < 0.1 => return Some((Move::Power(1.0), "MORE POWER")),
        _ => {}
    }
    let way = way(want, seen);
    go(asking, jet, way.aside, way.climb, false)
}

/// The next movement on the way somewhere: how far round, right positive, and how steeply up, radians. `fine` is
/// for a line to be kept, with little of everything.
pub fn go(asking: &Asking, jet: &JetFrame, aside: f64, climb: f64, fine: bool) -> Option<(Move, &'static str)> {
    let now = bank(jet);
    let to = if fine { (2.0 * aside).clamp(-deg(22.0), deg(22.0)) } else { lean(&Way { aside, climb }) };
    let to = if fine && to.abs() < deg(2.5) { 0.0 } else { to };
    let off = wrap_pi(to - now);
    // With the wheels down the bank alone is the turn, and there is a runway to come out on.
    let near = if fine { 5.0 } else if jet.surfaces.gear > 0.0 { 7.0 } else { NEAR } * if asking.rolling.get() { 0.4 } else { 1.0 };
    let upright = to == 0.0 && now.abs() > deg(if fine { 4.0 } else { 7.0 } * if asking.rolling.get() { 0.6 } else { 1.0 });
    asking.rolling.set(off.abs() > deg(near) || upright);
    if asking.rolling.get() {
        return rolls(off, to);
    }
    let pull = |up: f32| Some((Move::Fly([0.0, up]), if up > 0.0 { "PULL" } else { "PUSH" }));
    let short = climb - jet.vel.elevation();
    let more = if asking.pulling.get() { 1.0 } else { 0.0 };
    // With the wheels down a stick in the middle keeps the path in a turn, so a turn needs no pull.
    if to.abs() > deg(24.0) && jet.surfaces.gear == 0.0 {
        // Round it goes while it is pulled, for as long as the nose is not too high.
        let ask = if short > -deg(4.0 + 3.0 * more) { 1.0 } else if short < -deg(9.0 - 1.0 * more) { -1.0 } else { 0.0 };
        asking.pulling.set(ask != 0.0);
        return if ask == 0.0 { None } else { pull(ask) };
    }
    asking.pulling.set(short.abs() > deg(if fine { 0.8 } else { 2.0 } * (1.0 - 0.5 * more)));
    if !asking.pulling.get() {
        None
    } else {
        pull(if fine { (short / deg(3.0)).clamp(-1.0, 1.0).abs().max(0.3).copysign(short) } else { short.signum() } as f32)
    }
}

fn rolls(by: f64, to: f64) -> Option<(Move, &'static str)> {
    let name = if to.abs() < deg(8.0) { "WINGS LEVEL" } else if by > 0.0 { "ROLL RIGHT" } else { "ROLL LEFT" };
    // As far as the drawing shows is as far as it takes.
    Some((Move::Fly([(by / deg(40.0)).clamp(-1.0, 1.0).abs().max(0.4).copysign(by) as f32, 0.0]), name))
}

/// The hands of the jet itself, while it shows how: the same movements, well made.
pub fn shows(want: &Want, seen: &Seen, time: f64) -> Controls {
    let jet = seen.jet;
    let way = way(want, seen);
    // And then back to level, so that whoever only watches is not left in a turn.
    let over = time > 3.4;
    let to = match want.skill {
        _ if over => 0.0,
        Skill::Roll => deg(TURN),
        Skill::Level => 0.0,
        _ => lean(&way),
    };
    // Roll first, and then pull.
    let there = want.skill != Skill::Roll && wrap_pi(to - bank(jet)).abs() < deg(15.0);
    let climb = if over { 0.0 } else { way.climb };
    let throttle = if want.skill == Skill::Power { (jet.throttle + 0.02).min(1.0) } else { jet.throttle };
    Controls { throttle, wheels_free: true, ..fly(jet, to, if there || over { climb } else { jet.vel.elevation() }) }
}

/// The stick that holds a bank and a climb.
pub fn fly(jet: &JetFrame, to: f64, climb: f64) -> Controls {
    let now = bank(jet);
    let roll = (1.1 * wrap_pi(to - now) - 0.22 * jet.rates.x).clamp(-0.55, 0.55);
    let level = (cos(jet.vel.elevation()) + (1.0 * jet.tas / G0 * (climb - jet.vel.elevation())).clamp(-1.2, 2.5)) / cos(now).max(0.35);
    // The stick in the middle is one G, and all the way back about nine at these speeds.
    let g = level.clamp(-0.5, 5.5);
    let pitch = if g > 1.0 { (g - 1.0) / 7.5 } else { (g - 1.0) / 2.0 };
    Controls { roll, pitch, ..Default::default() }
}

