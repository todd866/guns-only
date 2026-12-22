//! Other aircraft that fly with the player, all of them friends: a leader to take off behind and join, the
//! rest of a flight, and a sky full of others.
//!
//! What each one does is a list of [`Order`]s, given as data and changed at any time with [`Wing::order`].
//! The few that matter are a whole [`Flight`] each, with the player's own flight model and nobody's hands;
//! a crowd is [`Rail`]s, which cost next to nothing. Everything goes by whole ticks and no chance, so the
//! same start and the same hands give the same flight.
//!
//! Friends keep clear of the player and never the other way round: see [`keep`].

mod friend;
pub mod join;
mod keep;
mod rail;

pub use friend::{Body, Friend, Known, Order, Spot};
pub use join::{FINGERTIP, Place, ROUTE};
pub use rail::Rail;

use crate::land::Land;
use guns_core::frame::{WingFrame, WingPhase};
use guns_core::{DT, EventKind, JetFrame, JetId, V3};
use guns_flight::Jet;

/// Everyone else in the air, and the player's place among them.
#[derive(Default)]
pub struct Wing {
    pub friends: Vec<Friend>,
    /// Who the player is to fly with, and where beside him.
    pub with: Option<(JetId, Place)>,
    facts: WingFrame,
    unseen: f64,
    overshot: bool,
}

/// Near enough to be on the way to a place on his wing: more than the room left between two take-offs.
const NEAR: f64 = 4_000.0;
/// Near enough to have gone past him, and too near to have lost him.
const BESIDE: f64 = 900.0;
/// Within this of the place, metres, and this much faster or slower, metres a second, for a second: settled.
const SETTLED: (f64, f64) = (7.0, 2.5);
/// It takes this much to come unsettled again.
const ADRIFT: f64 = 16.0;
/// Further than this he is a speck, and after a while nobody could say where he is. Nearer than [`BESIDE`] he is
/// only over your shoulder.
const SPECK: f64 = 4_500.0;
const LOST_AFTER: f64 = 8.0;

impl Wing {
    pub fn of(friends: Vec<Friend>) -> Wing {
        Wing { friends, ..Default::default() }
    }

    /// Fly with this one from now on, in this place beside him.
    pub fn join(&mut self, lead: JetId, place: Place) {
        let settled = if self.with == Some((lead, place)) { self.facts.settled } else { 0.0 };
        self.with = Some((lead, place));
        self.facts.settled = settled;
    }

    /// In close beside him, or out where there is room to look about. The player stays on the side he is on.
    pub fn close_up(&mut self, close: bool) {
        if let Some((_, place)) = &mut self.with {
            let to = if close { FINGERTIP } else { ROUTE };
            *place = if place.right < 0.0 { to.left() } else { to };
            self.facts.settled = 0.0;
        }
    }

    /// Drop what a friend was doing, and what he would have done next, for this.
    pub fn order(&mut self, id: JetId, order: Order) {
        if let Some(f) = self.friends.iter_mut().find(|f| f.id == id) {
            f.orders = vec![order];
            f.age = 0.0;
        }
    }

    pub fn friend(&self, id: JetId) -> Option<&Friend> {
        self.friends.iter().find(|f| f.id == id)
    }
    pub fn lead(&self) -> Option<&Friend> {
        self.with.and_then(|(id, _)| self.friend(id))
    }

    /// One tick for all of them. Returns what happened between the player and his leader.
    pub fn step(&mut self, player: &Jet, player_flies: bool, land: &dyn Land) -> Option<EventKind> {
        // Those who fly on somebody need where he was at the start of the tick, whatever the order in the list.
        let known: Vec<Known> = self.friends.iter().map(Friend::known).collect();
        let me = Spot::of(player);
        for f in &mut self.friends {
            f.step(&known, &me, land);
            if player_flies {
                keep::clear(f, &me);
            }
        }
        self.look(player, &me)
    }

    fn look(&mut self, player: &Jet, me: &Spot) -> Option<EventKind> {
        let Some((lead, (id, place))) = self.lead().map(Friend::spot).zip(self.with) else {
            self.facts = WingFrame::default();
            return None;
        };
        let since = self.friend(id).and_then(|f| f.since);
        let to = lead.pos - me.pos;
        let distance = to.length();
        let closing = -(lead.vel - me.vel).dot(to.unit_or(V3::FORWARD));
        let there = place.at(&lead);
        let axes = lead.axes();
        let off = me.pos - there;
        let off = V3 { x: off.dot(axes[0]), y: off.dot(axes[1]), z: off.dot(axes[2]) };
        let was = self.facts;

        // How far his nose is behind the player's.
        let ahead = -to.dot(axes[2]);
        let steady = off.length() < SETTLED.0 && (lead.vel - me.vel).length() < SETTLED.1;
        let still = was.phase == WingPhase::Settled && off.length() < ADRIFT;
        let arriving = if steady { was.arriving + DT } else { 0.0 };
        let in_view = distance < SPECK && to.unit_or(V3::FORWARD).dot(player.att.forward()) > -0.35;
        self.unseen = if in_view { 0.0 } else { self.unseen + DT };
        self.overshot = ahead > if self.overshot { -6.0 } else { 6.0 } && distance < BESIDE;
        let phase = if still || arriving > 1.0 {
            WingPhase::Settled
        } else if self.unseen > LOST_AFTER && distance > BESIDE {
            WingPhase::Lost
        } else if self.overshot {
            WingPhase::Overshot
        } else if distance < NEAR {
            WingPhase::Closing
        } else {
            WingPhase::Apart
        };
        let settled = if phase == WingPhase::Settled { was.settled + DT } else { 0.0 };
        self.facts = WingFrame { lead: Some(id), place: there, off, distance, closing, phase, settled, arriving, since };
        if phase == was.phase {
            return None;
        }
        match phase {
            WingPhase::Settled => Some(EventKind::Joined),
            WingPhase::Overshot => Some(EventKind::Overshot),
            WingPhase::Lost => Some(EventKind::LostLeader),
            _ if was.phase == WingPhase::Settled => Some(EventKind::Drifted),
            _ => None,
        }
    }

    pub fn facts(&self) -> WingFrame {
        self.facts
    }

    /// Everyone, for the picture and the sound.
    pub fn frames(&self, land: &dyn Land) -> Vec<JetFrame> {
        self.friends.iter().map(|f| f.frame(land)).collect()
    }
}
