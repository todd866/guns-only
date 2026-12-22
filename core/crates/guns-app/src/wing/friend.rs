//! One friend: what flies him, and what he has been told to do.

use super::join::{self, Hold, Place};
use super::keep;
use super::rail::{Rail, bank_for};
use super::roll::Roll;
use crate::circuit;
use crate::flight::{Flight, Intent, PLAYER};
use crate::land::Land;
use crate::runway::Runway;
use crate::taxi::{Path, Ways};
use crate::thumb::Thumb;
use guns_core::frame::Leg;
use guns_core::math::{G0, approach, cos, sin, tan, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{DT, JetFrame, JetId, JetKind, Livery, Quat, Side, V3};
use guns_flight::{Handling, Jet, Power, Stick};
use std::sync::Arc;

/// Where somebody is and how he is moving: all that anybody else needs of him.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub pos: V3,
    pub vel: V3,
    pub acc: V3,
    pub bank: f64,
    pub att: Quat,
    /// Calibrated airspeed, or near enough.
    pub cas: f64,
}

impl Spot {
    pub fn of(jet: &Jet) -> Spot {
        // Lift is what turns it, and speed changes slowly enough to leave out.
        let along = jet.vel.unit_or(jet.att.forward());
        let bank = jet.lift_bank();
        let up = V3::UP.reject(along).unit_or(jet.att.up());
        let lift = up * cos(bank) + up.cross(along) * sin(bank);
        Spot {
            pos: jet.pos,
            vel: jet.vel,
            acc: lift * (G0 * jet.lift_g) - up * (G0 * V3::UP.dot(up)),
            bank,
            att: jet.att,
            cas: jet.cas(),
        }
    }

    /// Right, up and ahead of the airframe itself.
    pub fn wings(&self) -> [V3; 3] {
        [self.att.right(), self.att.up(), self.att.forward()]
    }

    /// Right, up and ahead along the way he is going, with the wings level.
    pub fn axes(&self) -> [V3; 3] {
        self.axes_leaning(0.0)
    }
    /// The same, leaning with his wings: 0 not at all, 1 as far as they do.
    pub fn axes_leaning(&self, share: f64) -> [V3; 3] {
        let ahead = self.vel.unit_or(V3::FORWARD);
        let up = V3::UP.reject(ahead).unit_or(V3::UP);
        let right = up.cross(ahead);
        let (s, c) = (sin(self.bank * share), cos(self.bank * share));
        [right * c - up * s, up * c + right * s, ahead]
    }
}

/// What the others may know of somebody at the start of a tick.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub id: JetId,
    pub spot: Spot,
    leg: Leg,
    since: Option<f64>,
}

impl Known {
    /// The player, for those who fly beside him.
    pub fn player(spot: Spot) -> Known {
        Known { id: PLAYER, spot, leg: Leg::None, since: None }
    }

    /// Whether he broke this many seconds ago or more, and is still on his way round.
    pub fn breaking(&self, after: f64) -> bool {
        matches!(self.leg, Leg::Break | Leg::Downwind) && self.since.is_some_and(|t| t >= after)
    }
}

/// Something to do. The next begins when this one is done; the last goes on for ever.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Carry on as you are for some seconds. On the runway that is waiting.
    Wait(f64),
    /// Until the player has his engines running and is ready to follow.
    WaitForPlayer,
    /// Along the line he is on, behind whoever is ahead, and stand at the end of it.
    Taxi,
    /// Down the runway he stands on, and up. Done when he is clean and climbing.
    TakeOff,
    /// To this compass heading and height above the sea, at this calibrated airspeed: degrees, metres, knots.
    Go { heading: f64, height: f64, knots: f64 },
    /// Round and round, at this bank (right positive) and airspeed, at the height he is at.
    Turn { bank: f64, knots: f64 },
    /// To a place beside somebody, and stay there.
    With { lead: JetId, place: Place },
    /// Straight on at this height, slower than the player until he is near and then steady, so that
    /// somebody new to it catches him without knowing why it was easy. Degrees and metres.
    LetCatch { heading: f64, height: f64 },
    /// To the player, from behind him and past the window if he is nowhere to be seen, and settle on that side of him. Done when he is there.
    Find { place: Place },
    /// Bring the flight home: up the runway, break, and land.
    Overhead,
    /// Come home beside somebody who is doing that, break this many seconds after him, and land. The place
    /// belongs on the side away from the turn.
    Follow { lead: JetId, place: Place, after: f64 },
}

/// The orders as they go on for ever once run out of.
const DEFAULT: Order = Order::Turn { bank: 0.0, knots: 350.0 };

/// What those on the ground need to know of the airfield and each other.
#[derive(Default)]
pub struct Ground {
    /// Where on which line everybody is, and how fast.
    pub rolling: Vec<(Arc<Path>, f64, f64)>,
    /// Everybody has been told to stand still.
    pub held: bool,
    pub player_ready: bool,
    pub ways: Option<Ways>,
    pub runway: Option<Runway>,
}

impl Ground {
    /// Distance to the nearest ahead on the same line, and his speed.
    fn ahead(&self, r: &Roll) -> Option<(f64, f64)> {
        ahead_on(&self.rolling, &r.path, r.along)
    }
}

pub fn ahead_on(rolling: &[(Arc<Path>, f64, f64)], path: &Arc<Path>, along: f64) -> Option<(f64, f64)> {
    let mine = rolling.iter().filter(|o| Arc::ptr_eq(&o.0, path) && o.1 > along + 0.5);
    mine.map(|o| (o.1 - along, o.2)).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// What moves him.
pub enum Body {
    Flight(Box<Flight>),
    Rail(Rail),
    /// Driving about on the ground.
    Roll(Roll),
}

pub struct Friend {
    pub id: JetId,
    pub kind: JetKind,
    pub livery: Livery,
    pub body: Body,
    pub orders: Vec<Order>,
    /// An order he has heard and has yet to act on, and in how many seconds he will.
    pub(super) next: Option<(f64, Order)>,
    /// Seconds at the present order.
    pub age: f64,
    /// Seconds since he last began something the next in line must leave room after: his take-off, his break.
    pub since: Option<f64>,
    /// Height he is holding in a turn.
    level: f64,
    leg: Leg,
    hold: Hold,
    /// Bank he is asking for. It moves slowly, for the sake of whoever is on his wing.
    lean: f64,
    /// Airspeed he was last told to fly.
    knots: f64,
    /// The lowest he may be now and still go over what is ahead with somebody behind him, metres, and how
    /// many ticks until he looks again.
    floor: f64,
    look: u32,
}

/// Height over the ground that somebody leading keeps, how far ahead he looks, and the climb he plans on.
const CLEAR: f64 = 350.0;
const LOOK_AHEAD: f64 = 9_000.0;
const SLOPE: f64 = 0.06;

/// How high to be at `him` to pass this far over everything along the turn he is in by a steady gentle climb.
pub fn floor_ahead(him: &Spot, clear: f64, land: &dyn Land) -> f64 {
    if land.ceiling(him.pos.x, him.pos.z, LOOK_AHEAD) + clear < him.pos.y {
        return f64::MIN;
    }
    const STEP: f64 = 150.0;
    let speed = him.vel.flat().length().max(60.0);
    let round = G0 * tan(him.bank.clamp(-1.2, 1.2)) / (speed * speed) * STEP;
    let (mut at, mut way, mut floor) = (him.pos, him.vel.heading(), f64::MIN);
    for i in 0..(LOOK_AHEAD / STEP) as u32 {
        floor = floor.max(land.height(at.x, at.z) + clear - SLOPE * STEP * f64::from(i));
        way += round;
        at += V3::from_heading(way, 0.0) * STEP;
    }
    floor
}

impl Friend {
    pub fn new(id: JetId, body: Body, orders: Vec<Order>) -> Friend {
        let mut f = Friend {
            id,
            kind: JetKind::F22,
            livery: Livery::Raptor,
            body,
            orders,
            next: None,
            age: 0.0,
            since: None,
            level: 0.0,
            leg: Leg::None,
            hold: Hold::default(),
            lean: 0.0,
            knots: 350.0,
            floor: f64::MIN,
            look: 0,
        };
        f.level = f.spot().pos.y;
        if let Body::Flight(flight) = &f.body
            && flight.rollout.is_none()
        {
            f.knots = flight.jet.cas() / KT;
        }
        f
    }

    pub fn spot(&self) -> Spot {
        match &self.body {
            Body::Flight(f) => Spot::of(&f.jet),
            Body::Rail(r) => r.spot(),
            Body::Roll(r) => r.spot(),
        }
    }

    pub fn known(&self) -> Known {
        Known { id: self.id, spot: self.spot(), leg: self.leg, since: self.since }
    }

    pub fn doing(&self) -> Order {
        self.orders.first().copied().unwrap_or(DEFAULT)
    }

    pub fn step(&mut self, others: &[Known], player: &Spot, ground: &Ground, land: &dyn Land) {
        self.change_over(ground, land);
        if let Some((left, order)) = &mut self.next {
            *left -= DT;
            if *left <= 0.0 {
                (self.orders, self.age) = (vec![*order], 0.0);
                self.next = None;
            }
        }
        self.age += DT;
        self.since = self.since.map(|t| t + DT);
        let order = self.doing();
        if matches!(order, Order::Find { .. }) && self.age <= DT * 1.5 {
            self.come_from_behind(player);
        }
        let him = self.spot();
        match order {
            Order::Go { knots, .. } | Order::Turn { knots, .. } => self.knots = knots,
            Order::LetCatch { .. } => {
                // Forty knots slower than whoever is coming until he is close. Then steady, so that there is
                // something to match, and quicker only if he would otherwise go sailing past.
                let me = self.spot();
                let (away, faster) = (player.pos - me.pos, player.vel - me.vel);
                let (far, closing) = (away.length(), -away.unit_or(V3::ZERO).dot(faster));
                let wanted = if far > 420.0 {
                    // Never quicker: the player's own speed may be set by his.
                    self.knots.min(player.cas / KT - 40.0)
                } else if closing > 5.0 + 0.05 * far {
                    player.cas / KT
                } else {
                    self.knots
                };
                self.knots = approach(self.knots, wanted.clamp(250.0, 480.0), 12.0 * DT);
            }
            _ => {}
        }
        // On the ground, on final and in his own turn onto it he has his hands full, and is out of the way.
        let busy = matches!(self.leg, Leg::LineUp | Leg::Roll | Leg::Rotate | Leg::RollOut | Leg::Final);
        let dodge = if busy { V3::ZERO } else { keep::dodge(&him, player) };
        let beside = |lead: JetId, place: &Place| {
            others.iter().find(|o| o.id == lead).map(|o| join::toward(&him, &o.spot, place, join::GENTLE))
        };
        let acc = match order {
            Order::With { lead, place } => beside(lead, &place),
            Order::Follow { lead, place, .. } if self.leg == Leg::None => beside(lead, &place),
            Order::Find { place } => Some(join::toward(&him, player, &place, join::BRISK)),
            _ => None,
        };
        let done = match &mut self.body {
            Body::Roll(r) => {
                r.step(order != Order::WaitForPlayer && !matches!(order, Order::Wait(_)) && !ground.held, ground.ahead(r), land);
                match order {
                    Order::Taxi => Some(r.arrived()),
                    Order::WaitForPlayer => Some(ground.player_ready),
                    Order::Wait(_) => None,
                    _ => Some(false),
                }
            }
            Body::Rail(r) => {
                match (acc, order) {
                    (Some(acc), _) => r.push(acc + dodge),
                    (None, Order::Go { heading, height, knots }) => {
                        let climb = ((height - him.pos.y) / 1_200.0).clamp(-0.12, 0.16);
                        r.steer(bank_for(wrap_pi(deg(heading) - him.vel.heading())), climb, knots * KT);
                    }
                    (None, Order::LetCatch { heading, height }) => {
                        let climb = ((height - him.pos.y) / 1_200.0).clamp(-0.12, 0.16);
                        r.steer(bank_for(wrap_pi(deg(heading) - him.vel.heading())), climb, self.knots * KT);
                    }
                    (None, Order::Turn { bank, knots }) => {
                        r.steer(deg(bank), ((self.level - him.pos.y) / 1_500.0).clamp(-0.1, 0.1), knots * KT);
                    }
                    _ => r.steer(0.0, 0.0, him.vel.length()),
                }
                if acc.is_none() && dodge != V3::ZERO {
                    r.push(dodge);
                }
                None
            }
            Body::Flight(f) => {
                let wanted = match order {
                    Order::Turn { bank, .. } => deg(bank),
                    Order::Go { heading, .. } | Order::LetCatch { heading, .. } => {
                        (3.0 * wrap_pi(deg(heading) - him.vel.heading())).clamp(-deg(45.0), deg(45.0))
                    }
                    _ => 0.0,
                };
                self.lean = approach(self.lean, wanted, deg(9.0) * DT);
                if self.look == 0 {
                    (self.floor, self.look) = (floor_ahead(&him, CLEAR, land), 30);
                }
                self.look -= 1;
                if let Order::Follow { lead, after, .. } = order
                    && self.leg == Leg::None
                    && others.iter().any(|o| o.id == lead && o.breaking(after))
                {
                    f.break_now();
                    // From here he is on his own, and if he has to go round he goes round by himself.
                    self.orders = vec![Order::Overhead];
                }
                let intent = fly(f, &mut self.hold, order, acc, dodge, (self.lean, self.level, self.knots), self.floor);
                f.step(&intent, land);
                let leg = f.leg();
                let began = leg != self.leg && matches!(leg, Leg::Roll | Leg::Break);
                self.leg = leg;
                if began {
                    self.since = Some(0.0);
                }
                match order {
                    Order::TakeOff => Some(f.rollout.is_none() && leg == Leg::None && him.vel.y > 1.0),
                    Order::Overhead | Order::Follow { .. } => Some(false),
                    _ => None,
                }
            }
        };
        let done = done.unwrap_or(match order {
            Order::Wait(seconds) => self.age >= seconds,
            Order::Go { heading, height, .. } => {
                (him.pos.y - height).abs() < 40.0 && wrap_pi(deg(heading) - him.vel.heading()).abs() < deg(3.0)
            }
            Order::Find { place } => (place.at(player) - him.pos).length() < 12.0,
            _ => false,
        });
        if done && self.orders.len() > 1 {
            self.orders.remove(0);
            (self.age, self.level) = (0.0, self.spot().pos.y);
        }
    }

    /// From the taxiway onto the runway to take off, and off the runway onto the taxiway after a landing.
    fn change_over(&mut self, ground: &Ground, land: &dyn Land) {
        let next = match (&self.body, &ground.runway, &ground.ways) {
            (Body::Roll(r), Some(runway), _) if self.doing() == Order::TakeOff => {
                let mut flight = Flight::lined_up(Handling::Corrected, runway);
                let spot = r.spot();
                flight.jet.pos = V3 { y: flight.jet.pos.y, ..spot.pos };
                Body::Flight(Box::new(flight))
            }
            // Slow enough to be driven, and past him who comes next.
            (Body::Flight(f), _, Some(ways)) if f.leg() == Leg::RollOut && f.landing().is_some() && f.jet.vel.length() < 30.0 => {
                let usual = || (ways.back.clone(), ways.back.nearest([f.jet.pos.x, f.jet.pos.z], None).0);
                let (path, along) = ways.back_from(f.jet.pos, f.jet.att.forward().heading()).unwrap_or_else(usual);
                self.leg = Leg::None;
                Body::Roll(Roll::new(path, along, f.jet.vel.length(), land))
            }
            _ => return,
        };
        self.body = next;
        if matches!(self.body, Body::Roll(_)) {
            self.orders = vec![Order::Taxi];
        }
    }

    /// Somebody who comes looking does it from where nobody was looking. If the player can see him now he
    /// flies from where he is.
    fn come_from_behind(&mut self, player: &Spot) {
        let to = self.spot().pos - player.pos;
        let [right, _, ahead] = player.axes();
        let seen = to.length() < 4_500.0 && to.unit_or(V3::FORWARD).dot(ahead) > -0.2;
        if seen || to.length() < 600.0 {
            return;
        }
        let pos = player.pos - ahead * 900.0 + right * 160.0 + V3::UP * 25.0;
        match &mut self.body {
            Body::Flight(f) => {
                let knots = f.jet.cas().max(player.cas) + 15.0;
                **f = Flight::begin(f.jet.law, pos, player.vel.unit_or(ahead), knots);
            }
            Body::Rail(r) => *r = Rail::new(pos, player.vel * 1.1),
            Body::Roll(_) => {}
        }
    }

    /// Move him and change his speed, for [`keep::clear`].
    pub fn shift(&mut self, by: V3, faster: V3) {
        match &mut self.body {
            Body::Flight(f) => (f.jet.pos, f.jet.vel) = (f.jet.pos + by, f.jet.vel + faster),
            Body::Rail(r) => (r.pos, r.vel) = (r.pos + by, r.vel + faster),
            // On the ground there is nowhere to go but along the line, and [`crate::taxi::follow`] sees to that.
            Body::Roll(_) => {}
        }
    }

    pub fn frame(&self, land: &dyn Land) -> JetFrame {
        let frame = match &self.body {
            Body::Flight(f) => f.jet_frame(land),
            Body::Rail(r) => JetFrame { agl: r.pos.y, ..r.frame() },
            Body::Roll(r) => r.frame(),
        };
        JetFrame { id: self.id, side: Side::Friend, kind: self.kind, livery: self.livery, ..frame }
    }
}

/// What a whole flight does for an order.
fn fly(
    f: &mut Flight,
    hold: &mut Hold,
    order: Order,
    acc: Option<V3>,
    dodge: V3,
    (bank, level, knots): (f64, f64, f64),
    floor: f64,
) -> Intent {
    let rest = Thumb { speed: 350.0 * KT, ..Default::default() };
    let jet = &f.jet;
    let steer = |bank: f64, height: f64, knots: f64| {
        let climb = ((height.max(floor) - jet.pos.y) / (7.0 * jet.vel.length())).clamp(-deg(8.0), deg(14.0));
        let stick = circuit::Guide { bank, climb, speed: knots * KT }.stick(jet, 0.0, 0.0);
        if dodge == V3::ZERO { stick } else { give_way(jet, bank, dodge, stick.power) }
    };
    match (acc, order) {
        (Some(acc), _) => Intent::Stick(hold.stick(jet, acc + dodge, 6.0)),
        (None, Order::TakeOff) => {
            let lift = f.leg() == Leg::Rotate;
            Intent::Thumb(Thumb { go: true, touching: lift, y: if lift { -0.6 } else { 0.0 }, ..rest })
        }
        (None, Order::Overhead | Order::Follow { .. }) => {
            if matches!(order, Order::Overhead) && f.leg() == Leg::None && f.rollout.is_none() {
                f.go_home();
            }
            // One gentle pull at the end, as anybody would.
            let flare = f.flaring();
            Intent::Thumb(Thumb { touching: flare, y: if flare { -1.0 } else { 0.0 }, ..rest })
        }
        (None, _) if f.rollout.is_some() => Intent::Thumb(rest),
        (None, Order::Go { height, .. } | Order::LetCatch { height, .. }) => Intent::Stick(steer(bank, height, knots)),
        (None, _) => Intent::Stick(steer(bank, level, knots)),
    }
}

/// The turn he was in, and out of the way as well.
fn give_way(jet: &Jet, bank: f64, dodge: V3, power: Power) -> Stick {
    let along = jet.vel.unit_or(jet.att.forward());
    let up = V3::UP.reject(along).unit_or(V3::UP);
    let turning = up.cross(along) * (G0 * tan(bank.clamp(-1.2, 1.2)));
    Stick { power, ..Hold::default().stick(jet, turning + dodge, 5.0) }
}
