//! Hands for the computer, and what helps a person's: it turns toward somebody, no better than a [`Level`] lets it. All it gives is a [`Stick`], which goes
//! through the same limits as anybody's, so it cannot do anything with a jet that a person could not.

use super::{Rules, Sight};
use crate::safety::roll_to;
use guns_core::math::{G0, atan2, cos, lerp, ramp, sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick, corner_speed, f22};
use std::collections::VecDeque;

/// How good he is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The hardest he pulls.
    pub g: f64,
    /// How old what he sees is, seconds. He takes it that you have flown straight on since.
    pub late: f64,
    /// How quickly he puts his nose where he wants it, 1/s.
    pub keen: f64,
    /// Out of every [`EVERY`] seconds he lets up for this many: he looks about, or thinks of something else.
    pub eases: f64,
}

/// How much faster than somebody he goes to catch him, m/s for each metre, and at most.
const CATCHES: f64 = 0.06;
const MOST: f64 = 110.0;
/// How often he lets up, seconds, and what is left of his pull then.
pub const EVERY: f64 = 13.0;
const EASED: f64 = 0.5;
/// He looks this often, seconds.
const LOOKS: f64 = 0.1;
/// He leads somebody who is far off by no more than this, seconds.
const LEADS: f64 = 2.5;
/// Coming at each other, he passes this far to one side, metres.
const PASS: f64 = 350.0;
/// That matters when it is as soon as this, seconds: slowly together, and nose to nose; and as fast as this, m/s.
const MEETS: (f64, f64) = (1.6, 7.5);
const RUNS: f64 = 60.0;
/// How far over the floor he begins to mind it, metres, and in how many seconds of going down; and the climb he
/// levels off to, m/s.
const MINDS: (f64, f64) = (250.0, 7.0);
const LEVELS: f64 = 5.0;
/// Further round than this is far round, degrees, and how fast he climbs or goes down meanwhile, m/s.
const ROUND: f64 = 60.0;
const CHANGES: f64 = 35.0;

/// Airspeed at which so many G are as much as the wing gives with ease: any faster and the turn is only wider.
pub fn turning_speed(jet: &Jet, g: f64) -> f64 {
    corner_speed(jet) * ((g + SPARE) / f22::G_LIMIT).min(1.0).sqrt()
}
const SPARE: f64 = 0.6;
/// A pull that costs little speed, G.
const KEEPS: f64 = 3.0;

/// The stick that swings the way a jet goes by this much, m/s², on top of holding itself up: it rolls first, and pulls when it is
/// nearly there. With nothing asked for it flies straight on with its wings level.
pub fn pull(jet: &Jet, turn: V3, most: f64) -> Stick {
    let along = jet.vel.unit_or(jet.att.forward());
    let up = V3::UP.reject(along);
    let lift = turn.reject(along) + up * G0;
    let up = up.unit_or(jet.att.up());
    let now = jet.lift_bank();
    let (right, high) = (lift.dot(up.cross(along)), lift.dot(up));
    // To go down a little he pushes, and does not roll over for it.
    let bank = atan2(right, if right.abs() < 0.6 * G0 { high.max(0.6 * G0) } else { high });
    let ready = cos(wrap_pi(bank - now)).max(0.15);
    Stick { g: Some((if high < 0.6 * G0 && right.abs() < 0.6 * G0 { high / G0 } else { lift.length() / G0 * ready }).clamp(-0.5, most)), roll: roll_to(jet, bank), ..Default::default() }
}

/// How fast the way to somebody swings round, as a pull that goes round with him, m/s².
pub fn going_round_with(jet: &Jet, him: &Sight) -> V3 {
    let to = him.pos - jet.pos;
    let far = to.length().max(1.0);
    (him.vel - jet.vel).reject(to * (1.0 / far)) * (jet.vel.length() / far)
}

#[derive(Clone, Debug)]
pub struct Mind {
    pub level: Level,
    seen: VecDeque<Sight>,
    since: f64,
    time: f64,
}

impl Mind {
    pub fn new(level: Level) -> Mind {
        Mind { level, seen: VecDeque::new(), since: LOOKS, time: 0.0 }
    }

    /// Where he thinks the other is.
    fn guess(&mut self, him: &Sight) -> Sight {
        self.since += DT;
        if self.since >= LOOKS {
            self.since -= LOOKS;
            self.seen.push_back(*him);
            while self.seen.len() as f64 * LOOKS > self.level.late + LOOKS {
                self.seen.pop_front();
            }
        }
        let old = (self.seen.len() - 1) as f64 * LOOKS + self.since;
        let seen = self.seen[0];
        Sight { pos: seen.pos + seen.vel * old, ..seen }
    }

    /// One tick. `spare` is how far over the lowest he may be he is, metres.
    pub fn stick(&mut self, jet: &Jet, him: &Sight, rules: &Rules, spare: f64) -> Stick {
        let him = self.guess(him);
        self.time += DT;
        // Not to begin with, when there is most to see.
        let eased = self.time % EVERY > EVERY - self.level.eases;
        let level = Level { g: if eased { 1.0 + (self.level.g - 1.0) * EASED } else { self.level.g }, ..self.level };
        let (along, nose, speed) = (jet.vel.unit_or(jet.att.forward()), jet.att.forward(), jet.vel.length().max(60.0));
        let to = him.pos - jet.pos;
        let far = to.length().max(1.0);
        let passing = him.vel - jet.vel;
        let reach = rules.circle.reach;
        // Far off he goes to where the other will be. Near, he points at him.
        let lead = ((far - reach) / (2.0 * speed)).clamp(0.0, LEADS);
        let mut wanted = to + him.vel * lead;
        // How near they come if neither does anything, and how soon.
        let soon = -to.dot(passing) / passing.length_sq().max(1.0);
        let meets = (0.0..lerp(MEETS.0, MEETS.1, ramp(passing.length(), 150.0, 400.0))).contains(&soon) && passing.length() > RUNS && (to + passing * soon).length() < PASS;
        if meets {
            // Each leaves the other to his left.
            wanted += V3::UP.cross(to).unit_or(V3::RIGHT) * PASS;
        }
        let mut wanted = wanted.unit_or(along);
        let corner = turning_speed(jet, level.g);
        let low = spare < MINDS.0 - MINDS.1 * jet.vel.y;
        let slow = ramp(jet.cas(), 0.55 * corner, 0.75 * corner);
        if slow < 1.0 && !low {
            // Too slow to turn: some height for speed.
            wanted = V3 { y: wanted.y.min(lerp(-0.2, 0.2, slow)), ..wanted }.unit();
        }
        // The nose is what he aims with, once it is nearly there.
        let from = if nose.angle_to(wanted) < deg(20.0) { nose } else { along };
        let off = from.angle_to(wanted);
        let side = wanted.reject(from).unit_or(jet.lift_up);
        let mut turn = side * (level.keen * off * speed);
        if off < deg(45.0) && !meets {
            // And it has to go round as fast as he goes by.
            turn += going_round_with(jet, &him);
        }
        // With him far round, and near the floor, he turns level and changes height slowly. Otherwise a turn that has to go right
        // round goes straight down.
        let round = low || off > deg(ROUND);
        let up = if round {
            let climb = if low { LEVELS } else { (0.1 * to.y).clamp(-CHANGES, lerp(-CHANGES, CHANGES, slow)) };
            ((climb - jet.vel.y) * 0.6).clamp(-0.6 * G0, 0.7 * (level.g - 1.0) * G0)
        } else {
            0.0
        };
        // What is left of his pull when he has held himself up.
        // Pulling harder than the engines can keep up leaves him slow, and then he turns worse than anybody.
        let most = lerp(level.g.min(KEEPS), level.g, ramp(jet.cas(), 0.72 * corner, 0.95 * corner));
        let left = (sq(most) - sq(1.0 + up / G0)).max(0.0).sqrt() * G0;
        let turn = if round { turn.flat().unit_or(V3::ZERO) * turn.length().min(left) + V3::UP * up } else { turn.clamp_length(left) }.reject(along);
        Stick { power: self.power(jet, &him, far, off, corner, reach), ..pull(jet, turn, level.g) }
    }

    /// The speed at which the jet turns best; and close behind somebody, his.
    fn power(&self, jet: &Jet, him: &Sight, far: f64, off: f64, corner: f64, reach: f64) -> Power {
        if far < 1.4 * reach && off < deg(40.0) && him.vel.dot(jet.vel) > 0.0 {
            let his = jet.cas() * him.vel.length() / jet.vel.length().max(1.0);
            return Power::Speed((his + 0.08 * (far - 0.5 * reach)).clamp(0.6 * corner, 1.2 * corner));
        }
        // Somebody who runs has to be caught.
        let his = jet.cas() * him.vel.length() / jet.vel.length().max(1.0);
        let corner = if off < deg(30.0) && him.vel.dot(jet.vel) > 0.0 { corner.max(his + (CATCHES * (far - 0.5 * reach)).min(MOST)) } else { corner };
        if jet.cas() < 0.97 * corner { Power::Lever(f22::LEVER_MAX) } else { Power::Speed(corner) }
    }
}
