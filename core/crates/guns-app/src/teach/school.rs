//! Joins the teacher, the first flight and the player's hands to the game, so that the game itself needs only a
//! line in each place.

use super::landing::{Doing, LESSONS, Landing};
use super::grip::{Grip, Practice};
use super::leader::{Leader, Learned};
use super::play::{self, Deed, Did, Play, Seat};
use super::tuesday::Tuesday;
use super::{Caption, Item, Seen, Teacher, caption};
use crate::flight::{Flight, Intent};
use crate::hands::{Hands, Order};
use crate::help::{Lean, Ring};
use crate::hud::Learn;
use crate::land::Land;
use crate::runway::Runway;
use crate::thumb::Thumb;
use crate::settings::Settings;
use guns_core::math::{approach, ramp, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::frame::Leg;
use guns_core::{button, Controls, Device, DeviceInput, Frame, JetFrame, V3};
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
/// About where the lever is on the way down to land, so that it is not handed over in the middle of a push.
const AN_APPROACH: f64 = 0.22;
/// How far round the jet looks for the ring: less is a gentler turn.
const FIRST_ASIDE: f64 = 6.0;
/// How long the way out of the first flight is written up.
const WAY_OUT: f64 = 20.0;

pub struct School {
    pub teacher: Teacher,
    tuesday: Option<Tuesday>,
    /// What the player is asked to try, in the first mission or in a seat they have not sat in.
    play: Option<Play>,
    pub grip: Grip,
    practice: Practice,
    landing: Option<Landing>,
    leader: Option<Leader>,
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
    pushing: f64,
    present: bool,
    can_look: bool,
    time: f64,
    in_flight: f64,
    doing: Doing,
}

impl School {
    pub fn read(saved: &[u8]) -> School {
        School {
            teacher: Teacher::read(saved),
            tuesday: None,
            play: None,
            grip: Grip::default(),
            practice: Practice::default(),
            landing: None,
            leader: None,
            speed: SPEED,
            lean: 0.0,
            pull: 0.0,
            power: 0.0,
            look: 0.0,
            free: true,
            rested: 0.0,
            level: None,
            ring: None,
            pushing: 0.0,
            present: false,
            can_look: true,
            time: 0.0,
            in_flight: 0.0,
            doing: Doing::default(),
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
        self.dismiss();
        self.teacher.known.flights += 1;
        if self.teacher.known.begun || self.teacher.known.pilot {
            return None;
        }
        self.in_flight = 0.0;
        let (tuesday, flight) = Tuesday::begin(law);
        self.tuesday = Some(tuesday);
        self.play = Some(Play::new(Seat::Jet, play::JET));
        Some(flight)
    }

    /// The player would rather not. Everything is on the display from now on.
    pub fn skip(&mut self) {
        self.dismiss();
        self.teacher.known.meet_all();
        self.teacher.known.begun = true;
        self.teacher.known.sits_in(Seat::Jet);
    }

    /// Something else begins, with words of its own.
    pub fn dismiss(&mut self) {
        (self.tuesday, self.landing, self.leader, self.play) = (None, None, None, None);
        self.ring = None;
        self.teacher.prompt(None, 0.0);
        self.teacher.clear();
    }

    /// A flight that begins three miles out, to be landed. It is a lesson until they have done it all.
    pub fn begin_landing(&mut self, settings: &Settings, runway: &Runway) {
        let again = self.landing.as_ref().is_some_and(|l| l.wide);
        self.dismiss();
        let known = &mut self.teacher.known;
        if settings.help && !known.pilot && known.landings < LESSONS {
            known.meet_all();
            self.landing = Some(Landing::new(known.landings, runway.break_left, again));
        }
    }
    /// A flight behind somebody. It is a lesson until they have done it twice.
    pub fn begin_behind(&mut self, settings: &Settings) {
        self.dismiss();
        let known = &mut self.teacher.known;
        if settings.help && !known.pilot {
            known.meet_all();
            self.leader = Leader::new(known.taxied, known.joined);
        }
    }
    /// A seat they may never have sat in: a few things to try, if so.
    pub fn sit(&mut self, seat: Seat, deeds: &'static [Deed]) {
        self.play = (!self.teacher.known.sat_in(seat)).then(|| Play::new(seat, deeds));
    }
    /// Once for each picture, in any seat. True when something has just been ticked.
    pub fn practise(&mut self, did: &Did, deeds: Option<&'static [Deed]>, dt: f64) -> bool {
        let Some(play) = &mut self.play else { return false };
        if let Some(deeds) = deeds {
            play.with(deeds);
        }
        play.step(did, dt);
        let news = play.take_news();
        if play.over() && play.seat != Seat::Jet {
            self.teacher.known.sits_in(play.seat);
            self.teacher.unsaved = true;
            self.play = None;
        }
        news
    }
    /// They have gone to sit somewhere else.
    pub fn sit_out(&mut self) {
        self.play = None;
    }
    pub fn play(&self) -> Option<&Play> {
        self.play.as_ref()
    }
    /// Keep count of what the hands do, for the live drawing of it.
    pub fn hold(&mut self, grip: Grip, dt: f64) {
        self.grip = grip;
        for (i, used) in self.practice.uses(&grip, dt).into_iter().enumerate() {
            self.teacher.unsaved |= used && self.teacher.known.uses(i);
        }
    }
    /// The controls are drawn as they are used: while somebody is new to them, and while there is something to try.
    pub fn draws_hands(&self) -> bool {
        self.play.is_some() || !self.teacher.known.is_handy()
    }

    /// Landing is still being learned.
    pub fn learns_to_land(&self, settings: &Settings) -> bool {
        settings.help && !self.teacher.known.pilot && self.teacher.known.landings < LESSONS
    }
    /// Show the marks to fly along, and the angle to land at.
    pub fn landing(&self) -> Option<&Landing> {
        self.landing.as_ref()
    }

    /// Somebody who flies says so in the first moments, with one press. See caption.rs for which.
    /// `tapped` is a finger on the offer itself.
    pub fn declares(&self, input: &DeviceInput, tapped: bool) -> bool {
        self.first() && self.in_flight < WAY_OUT && (tapped || caption::already_flies(input))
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

    /// Whether a tap on the words, or on what is drawn with them, means anything.
    pub fn listens(&self) -> bool {
        self.tuesday.is_some() || self.landing.is_some()
    }
    /// Faster and slower are wanted, or have been learned.
    pub fn wants_speed(&self) -> bool {
        match &self.landing {
            Some(l) => l.speeds(),
            // Power is one of the first things there is to try, and has to be there to be tried.
            None => true,
        }
    }
    /// Somebody is teaching, and says all there is to say.
    pub fn speaking(&self) -> bool {
        self.listens() || self.leader.as_ref().is_some_and(Leader::is_speaking)
    }

    /// Whether helped hands suit the jet as it is. On the ground and with the wheels down it is flown by hand.
    pub fn suits(&self, settings: &Settings, device: Device, frame: &Frame) -> bool {
        let jet = &frame.player;
        // Round the circuit the jet flies for a remote, which leans on that.
        if device == Device::Remote && !self.listens() && !matches!(frame.approach.leg, Leg::None | Leg::Away) {
            return false;
        }
        // A thumb on glass has a way of its own, which is as easy: see hands.rs.
        self.listens() || (settings.easy || device == Device::Remote) && device != Device::Touch && !jet.on_ground && jet.surfaces.gear == 0.0
    }

    /// Turn the controls into what the jet is asked for, with whatever help is due.
    /// `tapped` is a finger on what is being said.
    #[allow(clippy::too_many_arguments)]
    pub fn fly(&mut self, hands: &mut Hands, raw: &DeviceInput, input: &DeviceInput, frame: &Frame, dt: f64, tapped: bool, easy: bool) -> (Intent, Vec<Order>) {
        let jet = &frame.player;
        let device = Device::from_u32(raw.device);
        self.present |= device != Device::None;
        self.can_look = device != Device::Remote;
        if self.landing.is_some() {
            return self.fly_landing(hands, raw, input, frame, dt, tapped, easy);
        }
        let easy = easy || device == Device::Remote;
        self.teacher.easy = easy;
        let (flown, mut orders) = if !easy {
            self.pushing = Hands::pushes(input);
            hands.fly(input, frame, dt)
        } else if device == Device::Touch {
            hands.fly(raw, frame, dt)
        } else {
            let eased = hands.easy(input, jet, dt, self.speed);
            (eased.intent, eased.orders)
        };
        if tapped {
            orders.retain(|o| *o != Order::Pause);
        }
        if self.first() {
            // Nothing that has not been introduced can go wrong.
            orders.retain(|o| matches!(o, Order::Pause | Order::ChangeView | Order::Card));
        }
        if (caption::asks_again(raw) || tapped) && self.teacher.asking_something() {
            orders.retain(|o| *o != Order::Card);
            self.teacher.again(&self.seen(frame));
        }
        let gentle = self.teacher.gentle();
        let intent = match flown {
            Intent::Lean(l) => {
                (self.lean, self.pull, self.power) = (l.right, l.pull, l.power);
                self.free = l.right == 0.0 && l.pull == 0.0;
                self.ring = None;
                let mut pull = l.pull * gentle;
                if self.first() {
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
            Intent::Thumb(t) => {
                (self.lean, self.pull) = (t.x, -t.y);
                self.power = f64::from(raw.triggers[1] - raw.triggers[0]);
                self.free = !t.touching;
                self.ring = None;
                self.speed = t.speed;
                self.thumb(t, jet, gentle)
            }
            Intent::Hands(c) => {
                (self.lean, self.pull, self.power) = (c.roll, c.pitch, self.pushing);
                self.free = c.roll == 0.0 && c.pitch == 0.0;
                (self.ring, self.level) = (None, None);
                Intent::Hands(Controls { roll: c.roll * gentle, pitch: c.pitch * gentle, ..c })
            }
            other => other,
        };
        self.look = hands.look.right;
        if self.power != 0.0 && device != Device::Touch {
            // Whatever speed there is when the lever is let go is the speed that stays.
            self.speed = jet.cas.clamp(SLOWEST, FASTEST);
        }
        if self.teacher.showing() {
            // The hands are still read, because taking hold again ends it.
            let speed = self.speed;
            if let Some(shown) = self.teacher.hands(&self.seen(frame), speed) {
                hands.let_go();
                self.level = None;
                if let Intent::Hands(c) = &shown {
                    hands.leave_lever(c.throttle);
                }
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

    #[allow(clippy::too_many_arguments)]
    fn fly_landing(&mut self, hands: &mut Hands, raw: &DeviceInput, input: &DeviceInput, frame: &Frame, dt: f64, taps: bool, easy: bool) -> (Intent, Vec<Order>) {
        let remote = Device::from_u32(raw.device) == Device::Remote;
        let (doing, mut orders) = if !easy && !remote {
            if !self.landing.as_ref().is_some_and(Landing::lever) {
                // Until it is theirs the lever goes where the jet has it.
                hands.leave_lever(frame.player.throttle.min(AN_APPROACH));
            }
            let (intent, orders) = hands.fly(input, frame, dt);
            let Intent::Hands(c) = intent else { return (intent, orders) };
            // Near the ground a key is a small part of a pull, and still all that there is of a key.
            let pull = if frame.approach.active { hands.whole_pull(c.pitch) } else { c.pitch };
            (Doing { lean: c.roll, pull, power: Hands::pushes(input), own: Some(c) }, orders)
        } else if Device::from_u32(raw.device) == Device::Touch {
            let (intent, orders) = hands.fly(raw, frame, dt);
            let Intent::Thumb(t) = intent else { return (intent, orders) };
            (Doing { lean: t.x, pull: -t.y, power: f64::from(raw.triggers[1] - raw.triggers[0]), own: None }, orders)
        } else if remote {
            let (intent, orders) = hands.fly(input, frame, dt);
            let Intent::Thumb(t) = intent else { return (intent, orders) };
            let clicks = |b: u32| input.pressed & b != 0;
            let power = f64::from(u8::from(clicks(button::CLICK))) - f64::from(u8::from(clicks(button::PLAY_PAUSE)));
            // One tap is five knots.
            (Doing { lean: t.x, pull: -t.y, power: power * 0.25 / dt.max(1e-3), own: None }, orders)
        } else {
            let eased = hands.easy(input, &frame.player, dt, self.speed);
            let Intent::Lean(l) = eased.intent else { return (eased.intent, eased.orders) };
            (Doing { lean: l.right, pull: l.pull, power: l.power, own: None }, eased.orders)
        };
        let Some(landing) = &mut self.landing else { return (Intent::Lean(Lean::default()), orders) };
        self.look = hands.look.right;
        self.ring = None;
        self.doing = doing;
        let (intent, wheels) = landing.fly(doing, frame, dt);
        let asked = landing.wants_wheels() && (taps || remote);
        if taps {
            orders.retain(|o| *o != Order::Pause);
        }
        orders.extend(wheels.or(asked.then_some(Order::Gear)));
        orders.retain(|o| landing.allows(*o));
        if frame.approach.grade.is_some() && raw.pressed & (button::A | button::CLICK) != 0 && !orders.contains(&Order::Again) {
            orders.push(Order::Again);
        }
        (intent, orders)
    }

    /// A thumb on glass leans and climbs, and lifting it levels off. A beginner's leans less, and is not taken as
    /// steeply up or down.
    fn thumb(&self, mut t: Thumb, jet: &JetFrame, gentle: f64) -> Intent {
        let climb = jet.vel.elevation();
        if !t.touching {
            let (way, up) = (jet.vel.heading(), 9.0);
            let (heading, climb) = self.teacher.settle(jet, way, up);
            if (heading, climb) != (way, up) {
                let climb = if climb == up { 0.0 } else { climb };
                return Intent::Ring(self.soft(Ring { heading, climb, power: 0.0, speed: t.speed }, jet));
            }
            return Intent::Thumb(t);
        }
        (t.x, t.y) = (t.x * gentle, t.y * gentle);
        if let Some(tuesday) = &self.tuesday {
            let (lean, steep) = if tuesday.over() { (1.0, 1.6 * STEEP) } else { (0.9, STEEP) };
            t.x *= lean;
            t.y *= ramp(-climb * t.y.signum(), deg(steep), deg(steep - 6.0));
        }
        Intent::Thumb(t)
    }

    /// Turn toward the ring at a couple of G and no more, while somebody is finding out what it does.
    fn soft(&self, ring: Ring, jet: &JetFrame) -> Ring {
        if !self.first() {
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

    /// What is said, and what is asked for.
    fn caption(&self, frame: &Frame) -> Caption {
        let seen = self.seen(frame);
        let said = self.teacher.caption(&seen);
        match &self.play {
            Some(play) if play.ticked().is_none() => {
                let (control, label) = play.control(&seen, self.teacher.easy).map_or((None, ""), |(m, l)| (Some(m), l));
                Caption { control, label, ..said }
            }
            _ => said,
        }
    }
    /// What the hands and the jet have done, for whatever is being tried.
    pub fn did<'a>(&self, frame: &'a Frame) -> Did<'a> {
        Did { right: self.lean, pull: self.pull, push: self.power, turn: 0.0, jet: &frame.player, lead: self.tuesday.as_ref().and(frame.others.first()) }
    }
    pub fn deeds(&self) -> &'static [Deed] {
        match self.play.as_ref().map(|p| p.seat) {
            Some(Seat::Trainer) => play::TRAINER,
            _ if self.teacher.easy => play::EASY,
            _ => play::JET,
        }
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
    pub fn think(&mut self, frame: &Frame, device: Device, dt: f64) {
        self.time += dt;
        self.in_flight += dt;
        if let Some(landing) = &mut self.landing {
            if landing.think(self.doing, frame) {
                self.teacher.known.landings += 1;
                self.teacher.unsaved = true;
            }
            let prompt = landing.prompt().clone();
            self.teacher.prompt(Some(&prompt), dt);
            return;
        }
        if let Some(leader) = &mut self.leader {
            let known = &mut self.teacher.known;
            match leader.think(frame, device, self.teacher.easy || device == Device::Remote, self.ring, dt) {
                Some(Learned::Taxied) => known.taxied += 1,
                Some(Learned::Joined) => known.joined += 1,
                None => {
                    let prompt = leader.prompt().clone();
                    return self.teacher.prompt(Some(&prompt), dt);
                }
            }
            self.teacher.unsaved = true;
            return;
        }
        let seen = self.seen(frame);
        self.teacher.watch(&seen, dt);
        if let Some(mut t) = self.tuesday.take() {
            if let Some(play) = &self.play {
                t.direct(&mut self.teacher, play, dt);
            }
            if t.over() && self.play.take_if(|p| p.over()).is_some() {
                self.teacher.known.sits_in(Seat::Jet);
            }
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
            caption: if frame.player.alive { self.caption(frame) } else { Caption::default() },
            play: self.play.as_ref(),
            grip: self.grip,
            hands: self.draws_hands(),
            desk: None,
            office: None,
            elsewhere: None,
            radio: (None, false),
            ring: self.ring,
            no_runway: self.tuesday.as_ref().is_some_and(|t| t.hides(Item::Runway)),
            learner: self.teacher.known.landings < LESSONS && !self.teacher.known.pilot,
            way_out: self.first() && self.in_flight < WAY_OUT,
            landing: self.landing.as_ref().map(|l| (l.marks(), l.speeds())),
            time: self.time,
        }
    }
}
