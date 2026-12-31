//! One friend: what flies him, and what he has been told to do.

use super::join::{self, Hold, Place, heavier};
use super::avoid::{self, Avoid};
use super::touch::{self, Build};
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
    /// How fast he is rolling, right positive, radians a second.
    pub rolling: f64,
    pub att: Quat,
    /// Calibrated airspeed, or near enough.
    pub cas: f64,
    pub build: Build,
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
            rolling: jet.rates.x,
            att: jet.att,
            cas: jet.cas(),
            build: if jet.worn.is_some() { Build::Swift } else { Build::Eagle },
        }
    }

    /// How fast the way he is going swings round, radians a second about each axis.
    pub fn swing(&self) -> V3 {
        self.vel.cross(self.acc) * (1.0 / self.vel.length_sq().max(1.0))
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
    /// The player, for those who fly beside him or come in behind him.
    pub fn player(spot: Spot, leg: Leg, since: Option<f64>) -> Known {
        Known { id: PLAYER, spot, leg, since }
    }

    /// What somebody in the circuit has to know of him.
    pub fn in_the_circuit(&self) -> (V3, V3, Leg, Option<f64>) {
        (self.spot.pos, self.spot.vel, self.leg, self.since)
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
    /// The same, climbing out on instruments with others behind him: no more than 30 degrees of bank.
    Depart { heading: f64, height: f64, knots: f64 },
    /// Round and round, at this bank (right positive) and airspeed, at the height he is at.
    Turn { bank: f64, knots: f64 },
    /// To a place beside somebody, and stay there.
    With { lead: JetId, place: Place },
    /// To the player from wherever he is, as fast as is sensible, and settle beside him. Done when he is there.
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
    /// The player's leg of the circuit, and seconds since he broke.
    pub player: (Leg, Option<f64>),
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
    /// Somebody else at the same screen flies him. He is put where he is before every tick.
    Person(Box<Person>),
}

#[derive(Clone, Copy, Debug)]
pub struct Person {
    pub spot: Spot,
    pub frame: JetFrame,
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
    /// He keeps clear of the player himself, while he flies on him.
    avoid: Avoid,
    /// Seconds that somebody has been about to run into him, and seconds since he broke away because of it.
    alarm: f64,
    pub broke: Option<f64>,
    /// He has been hit.
    pub fallen: bool,
}

/// How fast a leader rolls with somebody on his wing: thirty degrees of bank by the time he has turned thirty, as the
/// Navy teaches it (T-34C formation, CNATRA), is about this at 300 knots.
const SMOOTH: f64 = 0.078;
/// How long a leader takes to believe that the one beside him is not going to stop, seconds; how far ahead he
/// sees it coming; and how long he goes on breaking away.
const BELIEVES: f64 = 0.7;
const SEES: f64 = 2.2;
const BREAKS: f64 = 4.0;
/// Going to find somebody, he goes this much faster than him, but no faster than this in all, knots, until he is this
/// near, metres.
const HURRIES: (f64, f64) = (90.0, 480.0);
const THERE: f64 = 2_500.0;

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
            avoid: Avoid::default(),
            alarm: 0.0,
            broke: None,
            fallen: false,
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
            Body::Person(p) => p.spot,
        }
    }

    /// He flies on the player, or is on his way to, and it is for him to keep clear and not for the player.
    pub fn follows_the_player(&self) -> bool {
        matches!(self.doing(), Order::With { lead: PLAYER, .. } | Order::Find { .. } | Order::Follow { lead: PLAYER, .. })
    }

    /// Near enough to somebody to be worth keeping clear of, without working out anything else about him.
    pub fn is_near(&self, pos: V3) -> bool {
        let at = match &self.body {
            Body::Flight(f) => f.jet.pos,
            Body::Rail(r) => r.pos,
            Body::Roll(_) => return false,
            Body::Person(p) => p.spot.pos,
        };
        (at - pos).length_sq() < 800.0 * 800.0
    }

    pub fn known(&self) -> Known {
        Known { id: self.id, spot: self.spot(), leg: self.leg, since: self.since }
    }

    pub fn doing(&self) -> Order {
        self.orders.first().copied().unwrap_or(DEFAULT)
    }

    pub fn step(&mut self, others: &[Known], player: &Spot, ground: &Ground, land: &dyn Land) {
        if let Body::Person(_) = self.body {
            return;
        }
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
        if self.fallen {
            match &mut self.body {
                Body::Rail(r) => r.fall(),
                Body::Flight(f) => f.step(&Intent::Stick(Stick::default()), land),
                Body::Roll(_) | Body::Person(_) => {}
            }
            return;
        }
        let him = self.spot();
        if let Order::Go { knots, .. } | Order::Depart { knots, .. } | Order::Turn { knots, .. } = order {
            self.knots = knots;
        }
        // On the ground, on final and in his own turn onto it he has his hands full, and is out of the way.
        let busy = matches!(self.leg, Leg::LineUp | Leg::Roll | Leg::Rotate | Leg::RollOut | Leg::Final);
        let follows = matches!(order, Order::With { lead: PLAYER, .. } | Order::Find { .. });
        self.watch_the_player(&him, player, busy || follows);
        let beside = |lead: JetId, place: &Place| {
            others.iter().find(|o| o.id == lead).map(|o| join::toward(&him, &o.spot, place, join::GENTLE))
        };
        let acc = match order {
            Order::With { lead, place } => beside(lead, &place),
            Order::Follow { lead, place, .. } if self.leg == Leg::None => beside(lead, &place),
            // From far off he goes and gets there first, and joins when he can see what he is joining.
            Order::Find { place } if !on_the_way(&him, player) => Some(join::toward(&him, player, &place, join::BRISK)),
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
            Body::Person(_) => None,
            Body::Rail(r) => {
                match (acc, order) {
                    (Some(acc), _) => r.push(acc),
                    (None, Order::Go { heading, height, knots }) => {
                        let climb = ((height - him.pos.y) / 1_200.0).clamp(-0.12, 0.16);
                        r.steer(bank_for(wrap_pi(deg(heading) - him.vel.heading())), climb, knots * KT);
                    }
                    (None, Order::Find { .. }) => {
                        let (bank, height, knots) = to_find(&him, player);
                        r.steer(bank, ((height - him.pos.y) / 1_200.0).clamp(-0.12, 0.16), knots * KT);
                    }
                    (None, Order::Turn { bank, knots }) => {
                        r.steer(deg(bank), ((self.level - him.pos.y) / 1_500.0).clamp(-0.1, 0.1), knots * KT);
                    }
                    _ => r.steer(0.0, 0.0, him.vel.length()),
                }
                None
            }
            Body::Flight(f) => {
                if self.leg == Leg::Downwind
                    && let Some(runway) = f.runway().or(ground.runway)
                {
                    let rest = others.iter().filter(|o| o.id != self.id).map(Known::in_the_circuit);
                    f.wait(circuit::has_to_wait((him.pos, him.vel, self.since), rest, &runway));
                }
                let wanted = match order {
                    Order::Turn { bank, .. } => deg(bank),
                    Order::Go { heading, .. } => {
                        (3.0 * wrap_pi(deg(heading) - him.vel.heading())).clamp(-deg(45.0), deg(45.0))
                    }
                    Order::Depart { heading, .. } => (2.0 * wrap_pi(deg(heading) - him.vel.heading())).clamp(-deg(29.0), deg(29.0)),
                    Order::Find { .. } => {
                        let (bank, height, knots) = to_find(&him, player);
                        (self.level, self.knots) = (height, knots);
                        bank
                    }
                    _ => 0.0,
                };
                let wanted = if self.broke.is_some_and(|t| t < BREAKS) { self.lean } else { wanted };
                self.lean = approach(self.lean, wanted, if matches!(order, Order::Find { .. }) { deg(30.0) } else { SMOOTH } * DT);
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
                let mut intent = fly(f, &mut self.hold, order, acc, (self.lean, self.level, self.knots), self.floor);
                if follows && !busy {
                    self.avoid.watch(&f.jet, std::slice::from_ref(player), 3.0);
                    if self.avoid.flying.is_some() {
                        intent = Intent::Stick(self.avoid.stick(&f.jet));
                    }
                } else if self.broke.is_some_and(|t| t < BREAKS) {
                    // Away and up, which is the way the one underneath is not going.
                    let stick = Stick { roll: crate::safety::roll_to(&f.jet, self.lean), g: Some(4.0), ..Default::default() };
                    intent = Intent::Stick(Stick { power: guns_flight::Power::Lever(1.0), ..stick });
                }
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

    /// A leader flies on as if he were alone, and expects the one beside him to keep clear. If he sees that he will not,
    /// he takes a moment to believe it, and then breaks away as hard as is needed. It may be too late.
    fn watch_the_player(&mut self, him: &Spot, player: &Spot, busy: bool) {
        self.broke = self.broke.map(|t| t + DT);
        let (from, drift) = (player.pos - him.pos, player.vel - him.vel);
        let closing = -from.unit_or(V3::ZERO).dot(drift);
        if busy || self.broke.is_some_and(|t| t < BREAKS) || closing < 4.0 || from.length() > 60.0 + SEES * closing {
            self.alarm = 0.0;
            return;
        }
        let will_hit = (1..=8).map(|i| f64::from(i) * SEES / 8.0).any(|t| {
            touch::between_two((him.build, him.pos, him.att), (player.build, player.pos + drift * t, player.att)) < 0.5
        });
        self.alarm = if will_hit { self.alarm + DT } else { 0.0 };
        if self.alarm > BELIEVES {
            (self.alarm, self.broke) = (0.0, Some(0.0));
            self.lean = avoid::away_from(him, player);
        }
    }

    /// He has been hit, and goes down.
    pub fn hit(&mut self) {
        self.fallen = true;
        if let Body::Flight(f) = &mut self.body {
            f.collide();
        }
    }

    pub fn frame(&self, land: &dyn Land) -> JetFrame {
        let frame = match &self.body {
            Body::Flight(f) => f.jet_frame(land),
            Body::Rail(r) => JetFrame { agl: r.pos.y, ..r.frame() },
            Body::Roll(r) => r.frame(),
            Body::Person(p) => p.frame,
        };
        // Whoever is in the trainer looks it.
        let (kind, livery) = if frame.kind == JetKind::Swift { (frame.kind, frame.livery) } else { (self.kind, self.livery) };
        JetFrame { id: self.id, side: Side::Friend, kind, livery, alive: frame.alive && !self.fallen, ..frame }
    }
}

/// What a whole flight does for an order.
fn fly(
    f: &mut Flight,
    hold: &mut Hold,
    order: Order,
    acc: Option<V3>,
    (bank, level, knots): (f64, f64, f64),
    floor: f64,
) -> Intent {
    let rest = Thumb { speed: 350.0 * KT, ..Default::default() };
    let jet = &f.jet;
    let steer = |bank: f64, height: f64, knots: f64| {
        let climb = ((height.max(floor) - jet.pos.y) / (7.0 * jet.vel.length())).clamp(-deg(8.0), deg(14.0));
        circuit::Guide { bank, climb, speed: knots * KT }.stick(jet, 0.0, 0.0)
    };
    match (acc, order) {
        (Some(acc), _) => Intent::Stick(hold.stick(jet, acc, 6.0)),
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
        // Climbing, the power that holds a speed is more than it is level.
        // Whoever comes behind has only dry power to keep his place with, so that is all he takes.
        (None, Order::Depart { height, .. }) => {
            let stick = steer(bank, height, knots + 115.0 * heavier(jet) * jet.vel.elevation().max(0.0));
            Intent::Stick(Stick { power: Power::Lever(jet.lever_for(stick.power, 1.0).clamp(0.0, 1.0)), ..stick })
        }
        (None, Order::Go { height, .. }) => Intent::Stick(steer(bank, height, knots)),
        (None, _) => Intent::Stick(steer(bank, level, knots)),
    }
}

/// Whether he is still too far off, or going too much another way, to think of joining.
fn on_the_way(him: &Spot, player: &Spot) -> bool {
    let to = player.pos - him.pos;
    let far = to.length();
    far > THERE || far > 500.0 && wrap_pi(him.vel.heading() - player.vel.heading()).abs() > deg(60.0)
}

/// Bank, height and airspeed, knots, to get to where the player will be by then.
fn to_find(him: &Spot, player: &Spot) -> (f64, f64, f64) {
    let to = player.pos - him.pos;
    let speed = him.vel.length().max(100.0);
    // Twice round is near enough: where he will be depends on how long it takes to get there.
    let when = (0..2).fold(to.length() / speed, |t, _| (to + player.vel * t).length() / speed);
    let aim = to + player.vel * when.min(60.0);
    let off = wrap_pi(aim.heading() - him.vel.heading());
    ((2.2 * off).clamp(-deg(60.0), deg(60.0)), player.pos.y + 60.0, (player.cas / KT + HURRIES.0).min(HURRIES.1))
}
