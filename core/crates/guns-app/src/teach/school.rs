//! Joins the teacher, the first flight and the player's hands to the game, so that the game itself needs only a
//! line in each place.

use super::tuesday::Tuesday;
use super::{Caption, Item, Seen, Skill, Teacher, caption};
use crate::flight::{Flight, Intent};
use crate::hands::{Hands, Order};
use crate::help::{Lean, Ring};
use crate::hud::Learn;
use crate::land::Land;
use crate::settings::Settings;
use guns_core::math::{approach, ramp, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{Device, DeviceInput, Frame, JetFrame, V3};
use guns_flight::{Handling, Jet};

/// What the jet holds until the player asks for another.
const SPEED: f64 = 400.0 * KT;
const SLOWEST: f64 = 220.0 * KT;
const FASTEST: f64 = 620.0 * KT;
/// Let go near level and it is level. Let go in a climb and it stays for a moment, then eases off.
const NEARLY: f64 = 4.0;
const EASE_AFTER: f64 = 1.5;
const EASE: f64 = 8.0;
/// A beginner's hardest pull, and the steepest it takes them.
const FIRST_PULL: f64 = 0.35;
const STEEP: f64 = 16.0;
/// How far round the jet looks for the ring: less is a gentler turn.
const FIRST_ASIDE: f64 = 6.0;
/// How long the way out of the first flight is written up.
const WAY_OUT: f64 = 14.0;

pub struct School {
    pub teacher: Teacher,
    tuesday: Option<Tuesday>,
    speed: f64,
    /// What the hands are doing: right, pull, power, and how far the head is turned.
    lean: f64,
    pull: f64,
    power: f64,
    look: f64,
    free: bool,
    /// Seconds since the hands let go, and what is being held since.
    rested: f64,
    level: Option<(f64, f64)>,
    ring: Option<V3>,
    present: bool,
    can_look: bool,
    /// Seen from behind the jet, which moves the words.
    pub outside: bool,
    time: f64,
    in_flight: f64,
}

impl School {
    pub fn read(saved: &[u8]) -> School {
        School {
            teacher: Teacher::read(saved),
            tuesday: None,
            speed: SPEED,
            lean: 0.0,
            pull: 0.0,
            power: 0.0,
            look: 0.0,
            free: true,
            rested: 0.0,
            level: None,
            ring: None,
            present: false,
            can_look: true,
            outside: false,
            time: 0.0,
            in_flight: 0.0,
        }
    }

    /// Whether the first flight is being flown.
    pub fn first(&self) -> bool {
        self.tuesday.as_ref().is_some_and(|t| !t.over())
    }

    /// The jet for a flight that begins now: the first one, for somebody who has not had it. `fallen` is the
    /// jet of a crash, which does not send anybody back to the beginning.
    pub fn begin(&mut self, law: Handling, fallen: Option<&Jet>, land: &dyn Land) -> Option<Flight> {
        self.speed = SPEED;
        (self.level, self.rested, self.ring) = (None, 0.0, None);
        if let (Some(jet), Some(_)) = (fallen, &self.tuesday) {
            let mut at = jet.pos;
            at.y = land.height(at.x, at.z) + 450.0;
            return Some(Flight::begin(law, at, V3::from_heading(jet.vel.heading(), 0.0), SPEED));
        }
        self.teacher.clear();
        self.teacher.known.flights += 1;
        self.tuesday = None;
        if self.teacher.known.begun || self.teacher.known.pilot {
            return None;
        }
        self.in_flight = 0.0;
        let (tuesday, flight) = Tuesday::begin(law);
        self.tuesday = Some(tuesday);
        Some(flight)
    }

    /// The player would rather not. Everything is on the display from now on.
    pub fn skip(&mut self) {
        self.tuesday = None;
        self.teacher.clear();
        self.teacher.known.meet_all();
        self.teacher.known.begun = true;
    }

    /// Something else begins, with words of its own.
    pub fn dismiss(&mut self) {
        self.tuesday = None;
        self.ring = None;
        self.teacher.clear();
    }
    /// The first flight has ended and its last words have been read.
    pub fn finished(&self) -> bool {
        self.tuesday.as_ref().is_some_and(Tuesday::over) && !self.teacher.busy()
    }

    /// Fly the first flight again next time.
    pub fn enrol(&mut self) {
        let known = &mut self.teacher.known;
        let flights = known.flights;
        *known = super::Known::default();
        known.flights = flights;
    }

    /// A tap on what is being said asks for it again. True when that is what this tap was.
    pub fn takes_tap(&self, input: &DeviceInput) -> bool {
        let tap = Device::from_u32(input.device) == Device::Touch && input.pressed & guns_core::button::A != 0;
        tap && self.teacher.asking_something() && input.touch[0].abs() < 0.6 && if self.outside { (0.1..0.66).contains(&input.touch[1]) } else { input.touch[1] < -0.35 }
    }

    /// Whether helped hands suit the jet as it is. On the ground and with the wheels down it is flown by hand.
    pub fn suits(&self, settings: &Settings, jet: &JetFrame) -> bool {
        self.tuesday.is_some() || settings.help && !jet.on_ground && jet.surfaces.gear == 0.0
    }

    /// Turn the controls into what the jet is asked for, with whatever help is due.
    pub fn fly(&mut self, hands: &mut Hands, raw: &DeviceInput, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        let jet = &frame.player;
        let device = Device::from_u32(raw.device);
        self.present |= device != Device::None;
        self.can_look = device != Device::Remote;
        let eased = hands.easy(input, jet, dt, self.speed);
        let mut orders = eased.orders;
        if self.first() {
            // Nothing that has not been introduced can go wrong.
            orders.retain(|o| matches!(o, Order::Pause | Order::ChangeView));
        }
        if (caption::asks_again(raw) || self.takes_tap(raw)) && self.teacher.asking_something() {
            orders.retain(|o| *o != Order::Card);
            self.teacher.again(&self.seen(frame));
        }
        let gentle = self.teacher.gentle();
        let intent = match eased.intent {
            Intent::Lean(l) => {
                (self.lean, self.pull, self.power) = (l.right, l.pull, l.power);
                self.free = l.right == 0.0 && l.pull == 0.0;
                self.ring = None;
                let mut pull = l.pull * gentle;
                if self.tuesday.as_ref().is_some_and(Tuesday::easy_going) {
                    let climb = jet.vel.elevation();
                    pull = if pull > 0.0 { FIRST_PULL * pull } else { pull } * ramp(climb * pull.signum(), deg(STEEP), deg(STEEP - 6.0));
                }
                self.rest(Lean { right: l.right * gentle, pull, ..l }, jet, dt)
            }
            Intent::Ring(r) => {
                let aside = wrap_pi(r.heading - jet.vel.heading());
                let touching = input.touching != 0;
                (self.lean, self.power) = ((aside / deg(20.0)).clamp(-1.0, 1.0), r.power);
                self.pull = if r.climb.abs() > deg(3.0) { (r.climb / deg(12.0)).clamp(-1.0, 1.0) } else { 0.0 };
                self.free = !touching && aside.abs() < deg(4.0);
                self.ring = Some(r.direction());
                let (heading, climb) = if touching { (r.heading, r.climb) } else { self.teacher.settle(jet, r.heading, r.climb) };
                Intent::Ring(self.soft(Ring { heading, climb, ..r }, jet))
            }
            other => other,
        };
        self.look = hands.look.right;
        if self.power != 0.0 {
            // Whatever speed there is when the lever is let go is the speed that stays.
            self.speed = jet.cas.clamp(SLOWEST, FASTEST);
        }
        if self.teacher.showing() {
            // The hands are still read, because taking hold again ends it.
            let speed = self.speed;
            if let Some(shown) = self.teacher.hands(&self.seen(frame), speed) {
                hands.let_go();
                self.level = None;
                if let Intent::Ring(r) = shown {
                    let shown = Intent::Ring(self.soft(r, jet));
                    self.ring = self.ring.map(|_| r.direction());
                    if r.power != 0.0 {
                        self.speed = jet.cas.clamp(SLOWEST, FASTEST);
                    }
                    return (shown, orders);
                }
                return (shown, orders);
            }
        }
        (intent, orders)
    }

    /// Turn toward the ring at a couple of G and no more, while somebody is finding out what it does.
    fn soft(&self, ring: Ring, jet: &JetFrame) -> Ring {
        if !self.tuesday.as_ref().is_some_and(Tuesday::easy_going) {
            return ring;
        }
        let way = jet.vel.heading();
        let aside = wrap_pi(ring.heading - way).clamp(-deg(FIRST_ASIDE), deg(FIRST_ASIDE));
        Ring { heading: way + aside, climb: ring.climb.clamp(-deg(STEEP), deg(STEEP)), ..ring }
    }

    /// With nothing asked for, keep the way it is going, and become level.
    fn rest(&mut self, lean: Lean, jet: &JetFrame, dt: f64) -> Intent {
        if !self.free {
            (self.rested, self.level) = (0.0, None);
            return Intent::Lean(lean);
        }
        self.rested += dt;
        let climb = jet.vel.elevation();
        let upright = jet.att.heading_pitch_bank().2.abs() < deg(5.0);
        let near = self.teacher.settle(jet, jet.vel.heading(), 9.0).1 != 9.0;
        if self.level.is_none() && (upright && self.rested > 0.35 && (near || climb.abs() < deg(NEARLY)) || self.rested > EASE_AFTER) {
            self.level = Some((jet.vel.heading(), climb));
        }
        let Some((heading, now)) = &mut self.level else { return Intent::Lean(lean) };
        *now = approach(*now, 0.0, deg(EASE) * dt);
        let (heading, climb) = self.teacher.settle(jet, *heading, *now);
        Intent::Ring(Ring { heading, climb, power: lean.power, speed: lean.speed })
    }

    fn seen<'a>(&self, frame: &'a Frame) -> Seen<'a> {
        Seen {
            jet: &frame.player,
            lead: self.tuesday.as_ref().and(frame.others.first()),
            lean: self.lean,
            pull: self.pull,
            power: self.power,
            free: self.free,
            look: self.look,
            ring: self.ring,
            caught: frame.gcas.flying,
            present: self.present,
        }
    }

    /// One tick of whoever else is flying.
    pub fn step(&mut self, jet: &Jet, land: &dyn Land) {
        if let Some(t) = &mut self.tuesday {
            t.step(jet, land);
        }
    }
    /// Put them in the picture.
    pub fn join(&self, frame: &mut Frame, land: &dyn Land) {
        if let Some(t) = &self.tuesday {
            frame.others.push(t.halo(land));
        }
    }

    /// Once for each picture that is flown.
    pub fn think(&mut self, frame: &Frame, land: &dyn Land, dt: f64) {
        self.time += dt;
        self.in_flight += dt;
        let seen = self.seen(frame);
        self.teacher.watch(&seen, dt);
        if let Some(mut t) = self.tuesday.take() {
            t.direct(&mut self.teacher, &seen, land, self.can_look, dt);
            self.tuesday = (!t.gone(frame.player.pos)).then_some(t);
        }
    }

    pub fn lift(&mut self, land: &dyn Land, clear: f64) {
        if let Some(t) = &mut self.tuesday {
            t.lift(land, clear);
        }
    }

    pub fn learn(&self, frame: &Frame) -> Learn<'_> {
        Learn {
            teacher: &self.teacher,
            caption: if frame.player.alive { self.teacher.caption(&self.seen(frame)) } else { Caption::default() },
            desk: None,
            ring: self.ring,
            no_runway: self.tuesday.as_ref().is_some_and(|t| t.hides(Item::Runway)),
            way_out: self.first() && self.in_flight < WAY_OUT,
            time: self.time,
        }
    }

    /// For a tool or a test: what is being asked now, and whether it is the first flight.
    pub fn lesson(&self) -> Option<Skill> {
        self.teacher.skill()
    }
}
