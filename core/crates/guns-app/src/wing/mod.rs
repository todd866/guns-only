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
pub(crate) mod marks;
mod rail;
mod roll;

pub use friend::{Body, Friend, Ground, Known, Order, Spot, ahead_on, floor_ahead};
pub use join::{FINGERTIP, FOLLOW, Place, ROUTE};
pub use rail::Rail;
pub use roll::Roll;

use crate::land::Land;
use crate::taxi::Path;
use guns_core::frame::{WingFrame, WingPhase};
use guns_core::{DT, EventKind, JetFrame, JetId, V3};
use guns_flight::Jet;
use std::sync::Arc;

/// What the jet does for a player who is to fly beside somebody, when help is on at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Help {
    /// Looks after the power, and in a close place holds it whenever the hands are off.
    #[default]
    All,
    /// Eases off if he is about to run past, and nothing else.
    Brake,
    None,
}

/// Everyone else in the air, and the player's place among them.
#[derive(Default)]
pub struct Wing {
    pub friends: Vec<Friend>,
    /// Who the player is to fly with, and where beside him.
    pub with: Option<(JetId, Place)>,
    pub help: Help,
    /// Everybody on a taxiway has been told to stand still.
    pub hold: bool,
    facts: WingFrame,
    unseen: f64,
    overshot: bool,
}

/// Near enough to be on the way to a place on his wing: more than the room left between two take-offs.
const NEAR: f64 = 4_000.0;
/// Near enough to have gone past him, and too near to have lost him.
const BESIDE: f64 = 900.0;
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

    /// A step nearer to him, or further out: following, then beside him with room to look about, then close.
    /// The player stays on the side he is on.
    pub fn close_up(&mut self, closer: bool) {
        const STEPS: [Place; 3] = [FOLLOW, ROUTE, FINGERTIP];
        if let Some((_, place)) = &mut self.with {
            let now = STEPS.iter().rposition(|p| place.right.abs() <= p.right).unwrap_or(0);
            let next = STEPS[if closer { (now + 1).min(2) } else { now.saturating_sub(1) }];
            *place = if place.right < 0.0 { next.left() } else { next };
            self.facts.settled = 0.0;
            self.facts.phase = WingPhase::Closing;
        }
    }

    /// Drop what a friend was doing, and what he would have done next, for this.
    pub fn order(&mut self, id: JetId, order: Order) {
        if let Some(f) = self.friends.iter_mut().find(|f| f.id == id) {
            f.orders = vec![order];
            f.next = None;
            f.age = 0.0;
        }
    }

    /// The same for everybody with a number in this range.
    pub fn order_all(&mut self, ids: core::ops::Range<u32>, order: Order) {
        self.order_ripple(ids, order, |_| 0.0);
    }

    /// The same, but each goes on with what he is doing until so many seconds from now, which depends on where
    /// he is. A word that everybody hears at once is not obeyed at once: hands move, one after another.
    pub fn order_ripple(&mut self, ids: core::ops::Range<u32>, order: Order, after: impl Fn(V3) -> f64) {
        for f in self.friends.iter_mut().filter(|f| ids.contains(&f.id.0)) {
            f.next = Some((after(f.spot().pos), order));
        }
    }

    pub fn friend(&self, id: JetId) -> Option<&Friend> {
        self.friends.iter().find(|f| f.id == id)
    }
    pub fn lead(&self) -> Option<&Friend> {
        self.with.and_then(|(id, _)| self.friend(id))
    }

    /// Where everybody is who is on a line on the ground.
    pub fn rolling(&self) -> Vec<(Arc<Path>, f64, f64)> {
        let on_a_line = |f: &Friend| match &f.body {
            Body::Roll(r) => Some((r.path.clone(), r.along, r.speed)),
            _ => None,
        };
        self.friends.iter().filter_map(on_a_line).collect()
    }

    /// One tick for all of them. Returns what happened between the player and his leader.
    pub fn step(&mut self, player: &Jet, player_flies: bool, ground: Ground, land: &dyn Land) -> Option<EventKind> {
        // Those who fly on somebody need where he was at the start of the tick, whatever the order in the list.
        let me = Spot::of(player);
        let known: Vec<Known> = [Known::player(me)].into_iter().chain(self.friends.iter().map(Friend::known)).collect();
        for f in &mut self.friends {
            f.step(&known, &me, &ground, land);
            if player_flies && !matches!(f.body, Body::Roll(_)) {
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
        let fit = place.fit();
        let steady = off.length() < fit.near && (lead.vel - me.vel).length() < fit.steady;
        let still = was.phase == WingPhase::Settled && off.length() < fit.adrift;
        let arriving = if steady { was.arriving + DT } else { 0.0 };
        let in_view = distance < SPECK && to.unit_or(V3::FORWARD).dot(player.att.forward()) > -0.35;
        self.unseen = if in_view { 0.0 } else { self.unseen + DT };
        self.overshot = ahead > if self.overshot { -6.0 } else { 6.0 } && distance < BESIDE;
        let phase = if still || arriving > fit.seconds {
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

/// How far round a pilot looks by himself, right of ahead, to keep the one beside him in the window. Only
/// close in: further off he is ahead anyway.
pub fn glance(frame: &guns_core::Frame) -> f64 {
    let w = &frame.wing;
    let Some(lead) = w.lead.and_then(|id| frame.jet(id)).filter(|_| w.distance < 220.0 && w.phase != WingPhase::Lost) else {
        return 0.0;
    };
    let me = &frame.player;
    // On the ground he is straight ahead, and so is where to look.
    if me.on_ground {
        return 0.0;
    }
    let round = guns_core::math::wrap_pi((lead.pos - me.pos).heading() - me.vel.heading());
    let near = 1.0 - guns_core::math::smoothstep(w.distance, 60.0, 220.0);
    // Half way: the way ahead stays in the picture too.
    (0.6 * round).clamp(-0.6, 0.6) * near
}

/// Many aircraft waiting for something: rings of them, ten to a layer and layers a thousand feet apart,
/// going round this place the same way. Their numbers begin at `first`.
pub fn stack(many: u32, middle: V3, first: u32) -> Vec<Friend> {
    use guns_core::math::{G0, atan2};
    use guns_core::units::{FT, KT, to_deg};
    const TO_A_LAYER: u32 = 10;
    (0..many)
        .map(|i| {
            let (layer, seat) = (i / TO_A_LAYER, i % TO_A_LAYER);
            // Pairs: every other one close behind the one before, and wider rings higher up.
            let round = f64::from(seat / 2) * guns_core::math::TAU / 5.0 + f64::from(seat % 2) * 0.03 + f64::from(layer) * 0.9;
            let radius = 2_200.0 + 260.0 * f64::from(layer);
            let speed = (300.0 + 6.0 * f64::from(layer)) * KT;
            let out = V3::from_heading(round, 0.0);
            let pos = middle + out * radius + V3::UP * (f64::from(layer) * 1_000.0 * FT);
            let bank = to_deg(atan2(speed * speed, G0 * radius));
            let rail = Rail::circling(pos, V3::UP.cross(out) * speed, guns_core::units::deg(bank));
            Friend::new(JetId(first + i), Body::Rail(rail), vec![Order::Turn { bank, knots: speed / KT }])
        })
        .collect()
}
