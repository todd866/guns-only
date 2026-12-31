//! Help for a player who flies beside somebody. It works his stick and his throttle and nothing else, so it can do
//! no more than he could, and no sooner: the engines take their time for it as they do for him.
//!
//! There are three parts. The power is worked for him while he leaves it alone, so that he closes at a sensible
//! speed. Close in, a little stick is added that takes the edge off drifting and bobbing. And a mark shows where to
//! point the jet. None of them knows how to stay in place: that is flying, and he does it. The stick part fades
//! as he spends time in place, and comes back slowly when he falls out of it.

use super::friend::Spot;
use super::join::{Hold, Place, overtake};
use guns_core::math::{G0, atan2, ramp, smoothstep, wrap_pi};
use guns_core::units::KT;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick};

/// The most stick it adds: roll as a share of all there is, and pull in G.
const ROLL: f64 = 0.20;
const PULL: f64 = 0.35;
/// The most it moves a lever that is in the player's own hand, of the lever's 0..1.
const LEVER: f64 = 0.10;
/// Within this of the leader the stick is helped, metres.
const CLOSE: f64 = 140.0;
/// Seconds in place after which it begins to fade, and is gone.
const FADES: (f64, f64) = (45.0, 240.0);
/// Faster and slower than the leader than it will ever ask for, m/s.
const FASTER: f64 = 60.0 * KT;
const SLOWER: f64 = 45.0 * KT;

/// How firmly speed is taken off or put on, m/s2 for each m/s. Softer than this and too many arrive too fast.
const FIRM: f64 = 0.8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Assist {
    hold: Hold,
    /// How much more lever than there is the last look asked for.
    pub wants: f64,
    /// Seconds he has kept a close place, less what he has forgotten.
    pub practised: f64,
}

impl Assist {
    /// How much of the help with the stick is left, 0..1.
    pub fn left(&self) -> f64 {
        1.0 - smoothstep(self.practised, FADES.0, FADES.1)
    }

    pub fn practise(&mut self, in_place: bool, place: &Place) {
        if !place.loose() {
            self.practised = (self.practised + if in_place { DT } else { -0.25 * DT }).clamp(0.0, FADES.1);
        }
    }

    /// Power that closes on the place as it should be closed on.
    pub fn power(&mut self, jet: &Jet, lead: &Spot, place: &Place) -> Power {
        let me = Spot::of(jet);
        let (there, moving) = place.moving(lead);
        let ahead = lead.vel.unit_or(V3::FORWARD);
        let to_go = there - me.pos;
        // From well back it is how far there is to fly that counts, and beside him only how far along.
        let along = to_go.dot(ahead);
        let far = if along > 0.0 { along + (to_go.reject(ahead).length() - 60.0).max(0.0) * 0.5 } else { along };
        let wanted = moving.dot(ahead) + overtake(far);
        let push = (FIRM * (wanted - me.vel.dot(ahead))).clamp(-5.0, 5.0) + lead.acc.dot(ahead);
        match self.hold.power(jet, push) {
            Power::Speed(cas) => Power::Speed(cas.clamp(lead.cas - SLOWER, lead.cas + FASTER)),
            other => other,
        }
    }

    /// The lever where he has put it, moved a little toward where it should be.
    pub fn nudge(&mut self, jet: &Jet, lead: &Spot, place: &Place, lever: f64, now: bool) -> f64 {
        let need = self.power(jet, lead, place);
        self.wants = jet.lever_for(need, jet.lift_g).clamp(0.0, 1.35) - lever;
        if now { (lever + self.wants.clamp(-LEVER, LEVER) * (0.4 + 0.6 * self.left())).max(0.0) } else { lever }
    }

    /// A little stick against drifting. `hand` is how far the player has moved his own, 0..1, which always wins.
    pub fn steady(&self, jet: &Jet, lead: &Spot, place: &Place, hand: f64, stick: Stick) -> Stick {
        let me = Spot::of(jet);
        let share = self.left() * ramp(hand, 0.7, 0.1) * ramp((lead.pos - me.pos).length(), CLOSE, 0.6 * CLOSE);
        if share <= 0.0 || place.loose() {
            return stick;
        }
        let drift = me.vel - place.moving(lead).1;
        let [right, up, _] = lead.axes();
        // The bank he would need to turn as the leader does, and a little more against the drift.
        let bank = lead.bank + atan2((-0.55 * drift.dot(right)).clamp(-1.6, 1.6), G0);
        let roll = (0.8 * wrap_pi(bank - me.bank) - 0.12 * jet.rates.x).clamp(-ROLL, ROLL) * share;
        let pull = (-0.10 * drift.dot(up)).clamp(-PULL, PULL) * share;
        let mut out = Stick { roll: (stick.roll + roll).clamp(-1.0, 1.0), ..stick };
        match &mut out.g {
            Some(g) => *g += pull,
            // Full stick is all the pull there is.
            None => out.pitch = (out.pitch + pull / (jet.pull_available() - 1.0).max(1.0)).clamp(-1.0, 1.0),
        }
        out
    }
}

/// Where to point the jet, as a direction for its flight path: at a place that moves, so as to be there in a while.
pub fn cue(me: &Spot, lead: &Spot, there: V3, moving: V3) -> V3 {
    let to_go = there - me.pos;
    let far = to_go.length();
    // Far off, enough to be there in a while. Close in, no faster than can be stopped.
    let across = |v: V3, most: f64| v.clamp_length(most);
    let ahead = lead.vel.unit_or(V3::FORWARD);
    let side = across(to_go.reject(ahead) * if far > 300.0 { 0.06 } else { 0.22 }, (0.30 * me.vel.length()).min(2.0 + 0.10 * far));
    let along = ahead * (moving.dot(ahead) + overtake(to_go.dot(ahead).max(0.0))).max(40.0);
    (along + moving.reject(ahead) + side).unit_or(ahead)
}
