//! Joining another aircraft and staying beside it. One law, worked out in accelerations, flies every friend
//! into his place, does what help does for the player, and says where the marks on the display go.
//!
//! The shape of it is the ordinary one: come from behind and outside, close more slowly the nearer you are,
//! and pass underneath if you have to change sides.

use super::friend::Spot;
use guns_core::math::{G0, atan2, smoothstep};
use guns_core::units::{FT, deg};
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick};

/// Somewhere beside another aircraft, metres from its middle: right, up and ahead of it. Closer than thirty
/// metres it leans with his wings, as if bolted on; further out it stays level while he turns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub right: f64,
    pub up: f64,
    pub ahead: f64,
}

/// Close, on his right: five feet between the wing tips, and back along a line at about 45 degrees. These are
/// ordinary figures for fighters and not from the F-22's own rules, which are not public.
pub const FINGERTIP: Place = Place { right: 15.1, up: -1.2, ahead: -13.0 };
/// The loose version, near enough to read his number and far enough to look out of the window.
pub const ROUTE: Place = Place { right: 48.0, up: -3.0, ahead: -38.0 };

/// Following: well back and to his right, for somebody who has never done it. Nothing here is close.
pub const FOLLOW: Place = Place { right: 75.0, up: -6.0, ahead: -130.0 };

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
    /// The further out the place, the less exactly anybody could say he was in it.
    pub fn fit(&self) -> Fit {
        if self.loose() {
            Fit { near: 60.0, steady: 7.7, seconds: 5.0, adrift: 110.0 }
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
    let swing = lead.vel.cross(lead.acc) * (1.0 / lead.vel.length_sq().max(1.0));
    let arm = there - lead.pos;
    let (vel, acc) = (lead.vel + swing.cross(arm), lead.acc + swing.cross(swing.cross(arm)));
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

/// Lever for each metre a second squared, and how fast what is missing is learnt.
const LEVER: f64 = 0.085;
const LEARN: f64 = 0.018;

impl Hold {
    pub fn stick(&mut self, jet: &Jet, acc: V3, most_g: f64) -> Stick {
        let along = jet.vel.unit_or(jet.att.forward());
        let lift = (acc + V3::UP * G0).reject(along);
        let up = V3::UP.reject(along).unit_or(V3::UP);
        let right = up.cross(along);
        // Falling away from level is done with less lift, not by rolling over.
        let bank = atan2(lift.dot(right), lift.dot(up).max(0.35 * G0)).clamp(-deg(75.0), deg(75.0));
        let push = acc.dot(along);
        if push.abs() < 4.0 {
            self.trim = (self.trim + push * LEARN * DT).clamp(-0.25, 0.25);
        }
        // Asking for a speed already allows for drag; so many metres a second more of it is a lever's worth.
        let more = (self.trim + push * LEVER) / 0.026;
        Stick {
            g: Some((lift.length() / G0).clamp(0.2, most_g)),
            roll: crate::safety::roll_to(jet, bank),
            power: Power::Speed(jet.cas() + more),
            ..Default::default()
        }
    }
}

/// Closing faster than this at this distance will not stop in time without a fuss.
pub fn too_fast(distance: f64, closing: f64) -> bool {
    closing > 8.0 + 0.16 * (distance - 60.0 * FT).max(0.0)
}
