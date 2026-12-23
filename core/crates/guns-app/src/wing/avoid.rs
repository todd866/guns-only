//! Getting out of somebody's way at the last moment, through the jet's own controls.
//!
//! It works as ground avoidance does, and as the automatic air collision avoidance that the US Air Force and
//! Sweden flew on F-16s does: every tick it imagines letting go now and flying away. While that still misses
//! there is nothing to do, however close he is. When it would only just miss, the way out is flown, and then the
//! jet is given back. The real one looked six seconds ahead and chose the best way out; this one looks three, and has
//! five to choose from. How late it acts and how hard it pulls are made for play.

use super::friend::Spot;
use super::touch::{self, Build};
use crate::safety::roll_to;
use guns_core::math::{G0, cos, sin};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3};
use guns_flight::{Jet, Power, Stick};

/// How far ahead it looks and how finely, seconds.
const SECONDS: f64 = 3.2;
const STEP: f64 = 0.1;
/// Room it means to leave, metres: a little, and more for every metre a second they are closing.
const LEAST: f64 = 0.6;
/// The trainers fly nearer to each other than that would allow.
const TRAINERS: f64 = 0.35;
const PER_SPEED: f64 = 0.20;
/// How the jet answers, seconds: nothing, and then most of the way in one of these.
const DELAY: f64 = 0.15;
const LAG: f64 = 0.35;
const ROLL: f64 = 3.0;
const ONSET: f64 = 16.0;
/// It gives the jet back when they are this far apart and not closing, metres, or after so many seconds.
const APART: f64 = 25.0;
const LONGEST: f64 = 6.0;
/// It thinks of levelling off after this long, seconds.
const EASES: f64 = 1.0;
/// Further apart than this there is no need to look, metres.
const NEAR: f64 = 700.0;

/// It looks once in so many ticks, which is quicker than anybody could act on it.
const EVERY: u32 = 3;

/// A way out: how far to bank away from him, degrees, and how hard to pull.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Out {
    bank: f64,
    g: f64,
    /// Toward him, over or under, instead of away.
    across: bool,
}
/// In the order they are wanted when they are about as good: out and down first, where he will not go.
const WAYS: [Out; 5] = [
    Out { bank: 100.0, g: 4.0, across: false },
    Out { bank: 70.0, g: 5.0, across: false },
    Out { bank: 0.0, g: -0.3, across: false },
    Out { bank: 0.0, g: 5.0, across: false },
    Out { bank: 80.0, g: 4.5, across: true },
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avoid {
    /// Seconds it has been flying the jet, and the way it chose, as a bank and a pull.
    pub flying: Option<f64>,
    /// Ticks until it looks again.
    rest: u32,
    way: (f64, f64),
    /// The worst is over: it is enough to level off.
    easing: bool,
}

impl Avoid {
    /// Decide whether to fly this tick, with whoever is about.
    /// `spare` is room to leave besides, metres: a wing man who keeps clear of somebody free to do as he likes wants some.
    pub fn watch(&mut self, jet: &Jet, others: &[Spot], spare: f64) {
        let me = Spot::of(jet);
        if let Some(t) = &mut self.flying {
            *t += DT;
            let clear = others.iter().all(|o| {
                let to = o.pos - me.pos;
                to.length() > APART && (o.vel - me.vel).dot(to) >= 0.0
            });
            if clear || *t > LONGEST {
                self.flying = None;
                return;
            }
            let t = &*t;
            // He may be getting out of the way as well, and the same way. Look again.
            self.rest = (self.rest + 1) % EVERY;
            if self.rest == 0
                && let Some(him) = others.iter().filter(|o| might_meet(&me, o)).min_by(|a, b| (a.pos - me.pos).length().total_cmp(&(b.pos - me.pos).length()))
            {
                let spare = spare + LEAST + PER_SPEED * (him.vel - me.vel).length();
                self.easing = *t > EASES && leaves(jet, him, self.eased()) > spare;
                let now = leaves(jet, him, self.way);
                if !self.easing && now < LEAST {
                    let ways = ways_out(&me, him, jet);
                    let room = ways.map(|w| leaves(jet, him, w));
                    let best = (0..ways.len()).max_by(|a, b| room[*a].total_cmp(&room[*b])).unwrap_or(0);
                    if room[best] > now + 2.0 {
                        self.way = ways[best];
                    }
                }
            }
            return;
        }
        self.rest = (self.rest + 1) % EVERY;
        if self.rest != 0 {
            return;
        }
        for him in others {
            if !might_meet(&me, him) {
                continue;
            }
            let to = him.pos - me.pos;
            let closing = -(him.vel - me.vel).dot(to.unit_or(V3::UP));
            // Nobody who is where he belongs is in the way: being near is not the trouble, coming nearer is.
            let now = touch::between_two((me.build, me.pos, me.att), (him.build, him.pos, him.att));
            let least = if me.build == Build::Swift && him.build == Build::Swift { TRAINERS } else { LEAST };
            let enough = spare.min(0.5 * now.max(0.0)) + least.min(0.7 * now.max(0.0)) + PER_SPEED * (closing - 1.0).max(0.0);
            let ways = ways_out(&me, him, jet);
            // Nearly always the first will do, and then there is nothing to choose.
            if leaves(jet, him, ways[0]) >= enough {
                continue;
            }
            let room = ways.map(|w| leaves(jet, him, w));
            let best = room.iter().copied().fold(f64::MIN, f64::max);
            if best < enough {
                let good = room.iter().position(|r| *r > best - 0.5).unwrap_or(0);
                (self.flying, self.way, self.easing) = (Some(0.0), ways[good], false);
                return;
            }
        }
    }

    /// First out, and then level again, not on down.
    fn eased(&self) -> (f64, f64) {
        (self.way.0.clamp(-deg(30.0), deg(30.0)), 1.3)
    }

    pub fn stick(&self, jet: &Jet) -> Stick {
        let (bank, g) = if self.easing { self.eased() } else { self.way };
        Stick { roll: roll_to(jet, bank), g: Some(g), power: Power::Speed(jet.cas() - 5.0), ..Default::default() }
    }
}

/// Every way out, as a bank and a pull.
fn ways_out(me: &Spot, him: &Spot, jet: &Jet) -> [(f64, f64); 5] {
    let away = if (him.pos - me.pos).dot(me.axes()[0]) > 0.0 { -1.0 } else { 1.0 };
    WAYS.map(|w| (away * if w.across { -1.0 } else { 1.0 } * deg(w.bank), w.g.min(jet.pull_available())))
}

/// Whether they could be near each other within the time it looks, if nobody did more than he is doing now or
/// a little.
fn might_meet(me: &Spot, him: &Spot) -> bool {
    let (from, drift) = (him.pos - me.pos, him.vel - me.vel);
    if from.length_sq() > NEAR * NEAR {
        return false;
    }
    // Going on as they are, turns and all, and either of them doing something about it.
    let bend = (him.acc - me.acc) * 0.5;
    (0..=8).map(|i| f64::from(i) * SECONDS / 8.0).any(|t| (from + drift * t + bend * (t * t)).length() < 24.0 + 4.0 * t * t)
}

/// Least room between them if this way out is begun now and he goes on with what he is doing.
fn leaves(jet: &Jet, him: &Spot, (to, g): (f64, f64)) -> f64 {
    let (mut pos, mut vel, mut up) = (jet.pos, jet.vel, jet.lift_up);
    let (mut bank, mut pull) = (jet.lift_bank(), jet.lift_g);
    let (mut his, mut going) = (him.pos, him.vel);
    // His turn goes on: the pull he has now swings round with him.
    // And if he is rolling, it is about to be another turn.
    let on = him.vel.unit_or(V3::FORWARD);
    let lift = (him.acc + V3::UP * G0).reject(on);
    let (s, c) = guns_core::math::sin_cos((him.rolling * 0.45).clamp(-0.9, 0.9));
    let acc = lift * c + on.cross(lift) * -s - (V3::UP * G0).reject(on);
    let swing = him.vel.cross(acc) * (1.0 / him.vel.length_sq().max(1.0));
    let alpha = jet.alpha();
    let build = Spot::of(jet).build;
    let mut least = f64::MAX;
    let mut t = 0.0;
    while t < SECONDS {
        let step = if t < 1.0 { 0.5 * STEP } else { STEP };
        let along = vel.unit_or(V3::FORWARD);
        up = up.reject(along).unit_or(up);
        if t > DELAY {
            bank += guns_core::math::wrap_pi(to - bank).clamp(-ROLL * LAG, ROLL * LAG) * step / LAG;
            pull += ((g - pull) * step / LAG).clamp(-ONSET * step, ONSET * step);
        }
        let lift = up * cos(bank) + up.cross(along) * sin(bank);
        vel += (lift * (G0 * pull) - V3::UP * G0) * step;
        pos += vel * step;
        going += swing.cross(going) * step;
        his += going * step;
        t += step;
        let nose = (vel.unit_or(along) * cos(alpha) + lift * sin(alpha)).unit();
        let att = Quat::look(nose, lift);
        let room = touch::between_two((build, pos, att), (him.build, his, him.att));
        least = least.min(room);
        if room > 30.0 && (his - pos).dot(going - vel) > 0.0 {
            break;
        }
    }
    least
}

/// Bank that would carry somebody straight away from here, for a leader who has had enough.
pub fn away_from(me: &Spot, him: &Spot) -> f64 {
    let to = him.pos - me.pos;
    -to.dot(me.axes()[0]).signum() * deg(60.0)
}
