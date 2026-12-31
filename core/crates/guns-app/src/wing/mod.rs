//! Other aircraft that fly with the player, all of them friends: a leader to take off behind and join, the
//! rest of a flight, and a sky full of others.
//!
//! What each one does is a list of [`Order`]s, given as data and changed at any time with [`Wing::order`].
//! The few that matter are a whole [`Flight`] each, with the player's own flight model and nobody's hands;
//! a crowd is [`Rail`]s, which cost next to nothing. Everything goes by whole ticks and no chance, so the
//! same start and the same hands give the same flight.
//!
//! Nobody is moved out of anybody's way. Whoever flies on somebody keeps clear of him with his own stick, the player
//! included, and those who touch have collided: see [`avoid`] and [`touch`].

pub mod assist;
mod avoid;
mod friend;
pub mod join;
pub(crate) mod marks;
mod rail;
mod roll;
pub mod touch;

pub use avoid::Avoid;
pub use friend::{Body, Friend, Ground, Known, Order, Person, Spot, ahead_on, floor_ahead};
pub use join::{FINGERTIP, FOLLOW, Place, ROUTE, heavier};
pub use marks::where_he_is;
pub use rail::Rail;
pub use roll::Roll;

use crate::land::Land;
use crate::taxi::Path;
use guns_core::frame::{WingFrame, WingPhase};
use guns_core::{DT, EventKind, JetFrame, JetId, V3};
use guns_flight::{Jet, Outside, Wake};
use std::sync::Arc;

/// What the jet does for a player who is to fly beside somebody, when help is on at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Help {
    /// Looks after the power, steadies the stick a little close in, and gets out of the way by itself in time.
    #[default]
    All,
    None,
}

/// Everyone else in the air, and the player's place among them.
#[derive(Default)]
pub struct Wing {
    pub friends: Vec<Friend>,
    /// Who the player is to fly with, and where beside him.
    pub with: Option<(JetId, Place)>,
    pub help: Help,
    /// What the player flies.
    pub build: touch::Build,
    /// Everybody on a taxiway has been told to stand still.
    pub hold: bool,
    /// The power is the player's to work even with help on, until he is beside the leader and nearly still.
    pub own_power: bool,
    /// Somewhere to lead him to instead of straight to his place, and how fast it is moving.
    pub aim: Option<(V3, V3)>,
    /// What the air behind somebody at the same screen does to him this tick.
    pub air: Outside,
    /// On the way under the leader to his other side.
    cross: Option<Cross>,
    facts: WingFrame,
    unseen: f64,
    /// Which way to turn from where he was last.
    away: V3,
    overshot: bool,
}

/// Going under him: how much lower than in place, how far back so that his tail and the player's nose are never one above
/// the other, metres, and how fast. The Navy teaches 20 ft down, 20 ft from nose to tail, and no faster than a walk
/// (T-34C formation, CNATRA).
const UNDER: f64 = 20.0 * guns_core::units::FT;
const BEHIND: f64 = crate::shape::LENGTH + 20.0 * guns_core::units::FT;
const WALK: f64 = 1.5;

#[derive(Clone, Copy, Debug)]
struct Cross {
    step: u8,
    from: Place,
    waited: f64,
}

/// Near enough to be on the way to a place on his wing: more than the room left between two take-offs.
const NEAR: f64 = 4_000.0;
/// Near enough to have gone past him, and too near to have lost him.
const BESIDE: f64 = 900.0;
/// Further than this he is a speck, and after a while nobody could say where he is. Nearer than [`BESIDE`] he is
/// only over your shoulder.
const SPECK: f64 = 4_500.0;
const LOST_AFTER: f64 = 8.0;
/// How long the leader takes to answer "blind" with where he is, seconds, and how far to turn away meanwhile, radians.
pub const ANSWERED: f64 = 5.0;
const AWAY: f64 = 0.6;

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
        let steps = [FOLLOW, ROUTE, FINGERTIP.of(self.build)];
        if let Some((_, place)) = &mut self.with {
            // Whichever of them he is in, by how far out it is.
            let out = |p: &Place| (p.right * p.right + p.ahead * p.ahead).sqrt();
            let now = (0..steps.len()).min_by(|a, b| (out(&steps[*a]) - out(place)).abs().total_cmp(&(out(&steps[*b]) - out(place)).abs())).unwrap_or(0);
            self.cross = None;
            let next = steps[if closer { (now + 1).min(2) } else { now.saturating_sub(1) }];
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
        let known: Vec<Known> = [Known::player(me, ground.player.0, ground.player.1)].into_iter().chain(self.friends.iter().map(Friend::known)).collect();
        for f in &mut self.friends {
            f.step(&known, &me, &ground, land);
        }
        let hit = player_flies && self.touching(&Spot::of(player));
        let happened = self.look(player, &me);
        if hit { Some(EventKind::Collided) } else { happened }
    }

    /// Whether the player has run into somebody. Whoever it is goes down as well.
    fn touching(&mut self, me: &Spot) -> bool {
        let mut hit = false;
        for f in self.friends.iter_mut().filter(|f| !f.fallen && !matches!(f.body, Body::Roll(_))) {
            let him = f.spot();
            if (him.pos - me.pos).length_sq() < 400.0 && touch::between_two((me.build, me.pos, me.att), (him.build, him.pos, him.att)) < 0.0 {
                f.hit();
                hit = true;
            }
        }
        hit
    }

    /// What the air behind everybody does to the player, and to each other.
    pub fn disturb(&mut self, player: &mut Jet, his: &Wake) {
        // It is only felt behind somebody or beside him, and only a few hundred metres back is it strong.
        let feels = |jet: &Jet, of: &Jet| {
            let from = jet.pos - of.pos;
            let ahead = of.vel.unit_or(V3::FORWARD);
            let along = from.dot(ahead);
            (-900.0..25.0).contains(&along) && from.reject(ahead).length() < 50.0 + 0.3 * along.abs()
        };
        let mut on_him = Outside::default();
        for f in &self.friends {
            if let Body::Flight(f) = &f.body
                && feels(player, &f.jet)
            {
                on_him = on_him.and(f.wake().on(player));
            }
        }
        let on: Vec<(usize, Outside)> = (self.friends.iter().enumerate())
            .filter_map(|(i, f)| Some((i, if let Body::Flight(f) = &f.body { &f.jet } else { return None })))
            .map(|(i, jet)| {
                let mut all = if feels(jet, player) { his.on(jet) } else { Outside::default() };
                for (j, o) in self.friends.iter().enumerate() {
                    if let Body::Flight(o) = &o.body
                        && i != j
                        && feels(jet, &o.jet)
                    {
                        all = all.and(o.wake().on(jet));
                    }
                }
                (i, all)
            })
            .collect();
        for (i, all) in on {
            if let Body::Flight(f) = &mut self.friends[i].body {
                f.jet.outside = all;
            }
        }
        player.outside = on_him.and(self.air);
    }

    /// Go under the leader to his other side, in three moves: down and back until there is nothing of him above but his
    /// tail, across, and up. The place to be goes first, at a walk, and waits at every corner.
    pub fn cross_under(&mut self) {
        if let Some((_, place)) = self.with
            && self.cross.is_none()
            && !place.loose()
        {
            self.cross = Some(Cross { step: 1, from: place, waited: 0.0 });
        }
    }
    /// One button for somebody who has only one: in to his wing by the usual steps, and then across.
    pub fn closer_or_across(&mut self) {
        match self.with {
            Some((_, p)) if p.right.abs() > FINGERTIP.of(self.build).right + 1.0 => self.close_up(true),
            _ => self.cross_under(),
        }
    }
    pub fn crossing(&self) -> u8 {
        self.cross.map_or(0, |c| c.step)
    }

    fn walk_the_place(&mut self) {
        let (Some(c), Some((_, place))) = (&mut self.cross, &mut self.with) else { return };
        let (depth, back) = (c.from.up - UNDER, (c.from.ahead).min(-BEHIND));
        let to = match c.step {
            1 => Place { up: depth, ahead: back, ..c.from },
            2 => Place { right: -c.from.right, up: depth, ahead: back },
            _ => Place { right: -c.from.right, ..c.from },
        };
        let go = |now: &mut f64, to: f64| *now = guns_core::math::approach(*now, to, WALK * DT);
        let (off, w) = (self.facts.off.length(), &self.facts);
        // It does not run away from him.
        if off < 9.0 {
            go(&mut place.right, to.right);
            go(&mut place.up, to.up);
            go(&mut place.ahead, to.ahead);
        }
        let there = *place == to && off < 4.5 && w.closing.abs() < 2.5;
        c.waited = if there { c.waited + DT } else { 0.0 };
        if c.waited > 0.8 {
            c.waited = 0.0;
            c.step += 1;
            if c.step > 3 {
                self.cross = None;
            }
        }
    }

    fn look(&mut self, player: &Jet, me: &Spot) -> Option<EventKind> {
        self.walk_the_place();
        let Some((lead, (id, place))) = self.lead().map(Friend::spot).zip(self.with) else {
            self.facts = WingFrame { avoiding: self.facts.avoiding, ..Default::default() };
            return None;
        };
        let since = self.friend(id).and_then(|f| f.since);
        let broke = self.friend(id).and_then(|f| f.broke);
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
        // Holding still beside him, which in a turn is going slower on the inside and faster outside.
        // Two who stand on the runway are not following yet, however near.
        let steady = off.length() < fit.near && (place.moving(&lead).1 - me.vel).length() < fit.steady && lead.vel.length() > 20.0;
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
        let blind = (phase == WingPhase::Lost).then(|| was.blind.map_or(0.0, |t| t + DT));
        // Whoever has lost him turns away from where he was, says so, and hears where he is.
        let cue = if blind.is_some_and(|t| t < ANSWERED) { self.away_from(player, to, blind == Some(0.0)) } else {
            let (there, moving) = self.aim.unwrap_or_else(|| place.on_the_way(me, &lead));
            assist::cue(me, &lead, there, moving)
        };
        self.facts = WingFrame { lead: Some(id), place: there, off, distance, closing, phase, settled, arriving, since, cue, blind, detour: self.aim.is_some() && distance < 600.0, overtake: join::overtake(-off.z), broke, crossing: self.crossing(), ..self.facts };
        if broke == Some(0.0) {
            return Some(EventKind::BrokeAway);
        }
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

    /// What [`crate::flight`] knows and nobody else: whether the jet is keeping clear by itself, and how much help is left.
    pub fn note(&mut self, avoiding: bool, help: f64, power: f64) {
        (self.facts.avoiding, self.facts.help, self.facts.power) = (avoiding, help as f32, power);
    }

    /// The way that is safest when nobody knows where he is: off to the other side, and held.
    fn away_from(&mut self, player: &Jet, to: V3, now: bool) -> V3 {
        if now {
            let side = to.dot(V3::UP.cross(player.vel.flat().unit_or(V3::FORWARD)));
            let way = player.vel.heading() - side.signum() * AWAY;
            self.away = V3::from_heading(way, 0.0);
        }
        self.away
    }

    /// Whether help works the power for him now.
    pub fn keeps_the_power(&self) -> bool {
        self.help == Help::All && (!self.own_power || self.facts.distance < 170.0 && self.facts.closing.abs() < 7.0)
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
/// `tall` is a picture taller than it is wide, which has no room for him at the side: there the head goes all the way.
pub fn glance(frame: &guns_core::Frame, tall: bool) -> f64 {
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
    // Somebody who has fallen behind is not looked for over the shoulder.
    let beside = 1.0 - guns_core::math::smoothstep(round.abs(), 1.4, 1.9);
    // Half way: the way ahead stays in the picture too.
    let share = if tall { 0.85 } else { 0.6 };
    (share * round).clamp(-share, share) * near * beside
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
