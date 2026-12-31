//! Joining another aircraft and staying beside it: the places there are, how fast to close, and the law by which a
//! friend flies himself into his place, with his own stick and throttle.
//!
//! The shape of it is the ordinary one: come from behind and outside, close more slowly the nearer you are,
//! and pass underneath if you have to change sides.

use super::friend::Spot;
use super::touch::Build;
use guns_core::math::{G0, atan2, smoothstep};
use guns_core::units::{FT, KT, deg};
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick};
use guns_flight::frame::{F22, Frame};

/// Somewhere beside another aircraft, metres from its middle: right, up and ahead of it. Closer than thirty
/// metres it leans with his wings, as if bolted on; further out it stays level while he turns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub right: f64,
    pub up: f64,
    pub ahead: f64,
}

/// Close, on his right: five feet between the wing tips, and back along a line at about 45 degrees. These are
/// ordinary figures for fighters and not from this jet's own rules.
pub const FINGERTIP: Place = Place { right: 14.8, up: -1.2, ahead: -14.8 };
/// The same for the trainer, which has its own published figures: three feet between the wing tips, with the pilot looking
/// down the leading edge of the leader's wing.
const TRAINERS: Place = Place { right: 8.7, up: -1.2, ahead: -7.5 };
/// The loose version, near enough to read his number and far enough to look out of the window.
pub const ROUTE: Place = Place { right: 48.0, up: -3.0, ahead: -38.0 };

/// Following: well back and to his right, for somebody who has never done it. Nothing here is close.
pub const FOLLOW: Place = Place { right: 45.0, up: -8.0, ahead: -150.0 };

/// What counts as being in a place: how near, metres, how steady, m/s, for how long, seconds, and how far
/// off it is no longer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub near: f64,
    pub steady: f64,
    pub seconds: f64,
    pub adrift: f64,
}

impl Place {
    /// This place for aircraft of another shape. Only the close one depends on it.
    pub fn of(self, build: Build) -> Place {
        match (build, self) {
            (Build::Swift, p) if p == FINGERTIP => TRAINERS,
            (Build::Swift, p) if p == FINGERTIP.left() => TRAINERS.left(),
            _ => self,
        }
    }

    /// The further out the place, the less exactly anybody could say he was in it.
    pub fn fit(&self) -> Fit {
        if self.loose() {
            Fit { near: 70.0, steady: 7.7, seconds: 5.0, adrift: 120.0 }
        } else {
            Fit { near: 7.0, steady: 2.5, seconds: 1.0, adrift: 16.0 }
        }
    }
    /// Following, where the player points and the jet does not steer for him.
    pub fn loose(&self) -> bool {
        self.right * self.right + self.ahead * self.ahead > 110.0 * 110.0
    }

    pub const fn left(self) -> Place {
        Place { right: -self.right, ..self }
    }

    /// How far it leans with his wings.
    fn lean(&self) -> f64 {
        1.0 - smoothstep(self.right.abs(), 30.0, 60.0)
    }

    pub fn at(&self, lead: &Spot) -> V3 {
        let [right, up, ahead] = lead.axes_leaning(self.lean());
        lead.pos + right * self.right + up * self.up + ahead * self.ahead
    }

    /// The same, and how fast it is moving: in a turn it swings round with him.
    pub fn moving(&self, lead: &Spot) -> (V3, V3) {
        let there = self.at(lead);
        // Close in it goes up and down with his wing as he rolls.
        let [right, up, _] = lead.axes_leaning(self.lean());
        let rolled = (right * self.up - up * self.right) * (lead.rolling * self.lean());
        (there, lead.vel + lead.swing().cross(there - lead.pos) + rolled)
    }

    /// Where to go first from a long way off. If he flies straight that is the place itself. If he is turning it is
    /// inside his turn, on the line that runs back at 45 degrees from him, and nearer along it all the time.
    pub fn on_the_way(&self, me: &Spot, lead: &Spot) -> (V3, V3) {
        let far = (lead.pos - me.pos).length();
        let turning = smoothstep(lead.bank.abs(), deg(12.0), deg(20.0)) * smoothstep(far, 150.0, 400.0);
        let (there, moving) = self.moving(lead);
        if turning <= 0.0 {
            return (there, moving);
        }
        let [right, _, ahead] = lead.axes();
        let out = 0.45 * far;
        let line = lead.pos + (right * lead.bank.signum() - ahead) * (out * 0.707);
        (there.lerp(line, turning), moving.lerp(lead.vel + lead.swing().cross(line - lead.pos), turning))
    }
}

/// Closing speed for a distance left to go, m/s: about thirty knots, as the US Air Force teaches for a T-38 (AETCMAN
/// 11-251, 6.20.3.1), up to fifty from more than a mile, and taken off again in time to arrive at a walk. How hard it
/// is taken off is chosen. Backward, gently: whoever is ahead slows down and lets him come.
pub fn overtake(far: f64) -> f64 {
    const SLOWING: f64 = 1.0;
    if far < 0.0 {
        return (0.028 * far + 1.6 * (far / 12.0).max(-1.0)).max(-22.0);
    }
    let most = 30.0 + 20.0 * smoothstep(far, 1_400.0, 2_600.0);
    ((SLOWING * far + 16.0).sqrt() - 4.0).min(most * KT)
}

/// Closing speed asked for, as a share of the distance left, each second. A slow join, and a brisk one.
pub const GENTLE: f64 = 0.075;
pub const BRISK: f64 = 0.15;
/// And never more than this, metres a second, unless somebody is being looked for.
const FASTEST: f64 = 55.0;
const SEARCHING: f64 = 140.0;
const BACKWARD: f64 = 30.0;
/// Hardest it turns to get there, m/s2, beyond what he is turning himself.
const HARDEST: f64 = 14.0;

/// Acceleration that takes `me` to a place beside `lead`.
pub fn toward(me: &Spot, lead: &Spot, place: &Place, haste: f64) -> V3 {
    let [right, up, ahead] = lead.axes_leaning(place.lean());
    let from = me.pos - lead.pos;
    let mut there = place.at(lead);
    // On the wrong side of him: go underneath, never across his nose or through him.
    let aside = from.dot(right) * place.right.signum();
    if aside < (0.3 * place.right.abs()).min(12.0) && from.dot(ahead) > -150.0 && from.length() < 400.0 {
        there = there - up * 28.0 - ahead * 22.0;
    }
    let to_go = there - me.pos;
    let far = to_go.length();
    let near = 1.0 - smoothstep(far, 8.0, 60.0);
    let fastest = if haste > GENTLE { SEARCHING.min(FASTEST + 0.02 * far) } else { FASTEST };
    let closing = to_go.unit_or(V3::ZERO) * (haste * far).min(fastest);
    // Close in it is holding still that matters. Sideways the wings answer at once; along, the engines do not.
    // And nobody turns round to go back to him: whoever is ahead slows down and lets him come.
    let along = ahead * closing.dot(ahead).max(-BACKWARD);
    // Speed first, height and distance after: a jet just off the runway has none to spare.
    let speed = me.vel.length();
    let across = closing.reject(ahead).clamp_length(0.3 * speed);
    let across = across + V3::UP * (across.y.clamp(-0.14 * speed, 0.14 * speed) - across.y);
    let closing = along * (1.0 + 1.2 * near) + across * (1.0 + 2.5 * near);
    // In a turn the place swings round with him, faster on the outside than he goes himself.
    let swing = lead.swing();
    let arm = there - lead.pos;
    let (vel, acc) = (place.moving(lead).1, lead.acc + swing.cross(swing.cross(arm)));
    let wish = (vel + closing - me.vel) * (0.9 + 0.5 * near);
    let push = ahead * wish.dot(ahead);
    push + wish.reject(ahead).clamp_length(HARDEST) + acc
}

/// Works the stick and lever that give a jet an acceleration.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    /// Lever it has learnt to add, because drag is never quite what was reckoned.
    trim: f64,
}

/// Lever for each metre a second squared, and how fast what is missing is learnt, in a jet that weighs as much for its engines as
/// the browser game's.
const LEVER: f64 = 0.085;
const LEARN: f64 = 0.018;

/// How much more lever the same push takes in this jet: more for a heavier one, less for stronger engines.
pub fn heavier(jet: &Jet) -> f64 {
    let weighs = |f: &Frame| f.fighting_kg() / f.thrust[0];
    if jet.worn.is_some() { 1.0 } else { weighs(jet.frame) / weighs(&F22) }
}

impl Hold {
    pub fn stick(&mut self, jet: &Jet, acc: V3, most_g: f64) -> Stick {
        let along = jet.vel.unit_or(jet.att.forward());
        let lift = (acc + V3::UP * G0).reject(along);
        let up = V3::UP.reject(along).unit_or(V3::UP);
        let right = up.cross(along);
        // Falling away from level is done with less lift, not by rolling over.
        let bank = atan2(lift.dot(right), lift.dot(up).max(0.35 * G0)).clamp(-deg(75.0), deg(75.0));
        Stick {
            g: Some((lift.length() / G0).clamp(0.2, most_g)),
            roll: crate::safety::roll_to(jet, bank),
            power: self.power(jet, acc.dot(along)),
            ..Default::default()
        }
    }

    /// Lever for so much acceleration along the way it is going.
    pub fn power(&mut self, jet: &Jet, push: f64) -> Power {
        if push.abs() < 4.0 {
            self.trim = (self.trim + push * LEARN * DT).clamp(-0.25, 0.25);
        }
        // Asking for a speed already allows for drag; so many metres a second more of it is a lever's worth.
        Power::Speed(jet.cas() + (self.trim + push * LEVER) * heavier(jet) / 0.026)
    }
}

/// Closing so fast that it will not stop in time without a fuss: half as much again as it should be, and a bit.
pub fn too_fast(distance: f64, closing: f64) -> bool {
    closing > 5.0 + 1.5 * overtake((distance - 60.0 * FT).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::Quat;

    /// The words on the display say what lines up, so it has to: from the pilot's eye in either close place, the
    /// leader's near wing tip is just under his canopy. Worked out from our own model of the jet.
    #[test]
    fn his_wing_tip_is_just_under_his_canopy_from_both_places() {
        use crate::shape::{EYE, WING_TIP as TIP};
        let lead = Spot { pos: V3::ZERO, vel: V3::FORWARD * 154.0, acc: V3::ZERO, bank: 0.0, rolling: 0.0, att: Quat::IDENTITY, cas: 154.0, build: Build::Eagle };
        for place in [FINGERTIP, ROUTE] {
            let eye = place.at(&lead) + EYE;
            let (tip, canopy) = ((TIP - eye).unit(), (EYE - eye).unit());
            let (aside, under) = ((tip.heading() - canopy.heading()).to_degrees(), (canopy.elevation() - tip.elevation()).to_degrees());
            println!("{place:?}: {aside:.1} aside, {under:.1} under");
            assert!(aside.abs() < 6.0 && (0.0..6.0).contains(&under), "{place:?} {aside} {under}");
        }
    }

    #[test]
    fn thirty_knots_until_it_is_time_to_slow_down() {
        assert!((overtake(900.0) / KT - 30.0).abs() < 0.1 && overtake(9_000.0) <= 50.0 * KT);
        assert!(overtake(0.0).abs() < 1e-9 && overtake(30.0) < 9.0 * KT && overtake(-100.0) < 0.0);
        assert!((0..400).all(|i| overtake(f64::from(i) * 10.0) <= overtake(f64::from(i + 1) * 10.0)));
    }
}
