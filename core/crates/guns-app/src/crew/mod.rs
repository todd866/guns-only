//! A crew of two in the helicopter picks its rescuer up out of the water: one flies, and one works the hoist and says which
//! way. Both look at one picture, which is what the operator sees. Whoever is not there is played by the computer.
//!
//! What is said, by whom and in which order is out of a public hoist manual, and so are the stop at ten feet, the question
//! about the power, the second signal and what to do about a swing: docs/game/facts.md. Nothing else is simulated.

pub mod guests;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;

use crate::couch::PLACES;
use crate::hands::Order;
use crate::helo::{Ask, FLOATING, HeloFlight, Job, SEA, Sortie};
use crate::helo_guest::Guest;
use crate::helo_hands::{self, HeloHands};
use crate::land::Land;
use crate::scene::patter::{Call, Gap, Patter, Way};
use crate::scene::voice::Voice;
use guns_core::math::{lerp, smoothstep};
use guns_core::units::{FT, deg, to_deg};
use guns_core::{DT, Device, DeviceInput, JetFrame, Livery, Quat, V3, button, key, v3};
use guns_flight::helo::deck::Ship;
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::winch::{ARM, BOOM};
use guns_flight::helo::{self, Help};
use guns_render::{Camera, Seat};
use hands::{Line, wants_to_change};

/// The rescuer, in the water where he was put down.
pub const RESCUER: Job = Job::Winch { at: v3(SEA.x - 420.0, 0.0, 260.0), mass: 88.0, drift: v3(0.25, 0.0, 0.1) };

/// Nearer than this the picture is the one from the door, and farther than that it is not.
const DOOR: [f64; 2] = [30.0, 60.0];
/// The picture from the door is no use from higher than this.
const HIGH: f64 = 75.0;
/// The height that a thumb on the remote works at, which has nothing to say how high, metres. As low as does the job.
const THUMB: f64 = 14.0;
/// The most that the stick asks for in the picture from the door, m/s: right over him, and some way off.
const JOG: [f64; 2] = [3.0, 7.0];
/// He is lifted this far, and no farther until the power is good and he has signalled again.
pub const TEN_FEET: f64 = 10.0 * FT;
/// A swing past this can damage the aircraft, degrees. It is spoken of before.
pub const SWING: [f64; 2] = [5.0, 10.0];
/// An operator who has not touched anything for this long gets help until they do.
const RESTING: f64 = 45.0;
/// How long an offered seat stays open.
const OFFER: f64 = 8.0;
/// The name of a control goes once it has been used for this long, and all of them after so long in a seat.
const LEARNT: f64 = 1.6;
const READ: f64 = 40.0;

/// Something about the people playing, in the middle of the picture for a few seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Banner {
    Joined(usize),
    Lost(usize),
    Back(usize),
    /// Joined, with both seats taken.
    Waits(usize),
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Pilot,
    Winch,
}

/// The controls of a seat, by how much they matter in it. For the pilot: where to, how high, and turning. For the operator: the
/// hook, telling the pilot, and the cable. Then changing seats, whose time is the time in the seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    First,
    Second,
    Third,
    Seats,
}

/// How far the pick-up has come. Some wait for a call, which one person makes with a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// The pilot says that they are on final, and the operator copies.
    Final,
    Copy,
    /// The operator brings the pilot over him, and the hook goes down.
    Steer,
    Hook,
    /// He has it and puts himself on, and then signals.
    Hand,
    Signal,
    /// The slack comes in and he leaves the water, by ten feet at most.
    Lift,
    /// "How's your power?" has been asked, and then answered.
    Asked,
    Power,
    /// He has checked himself and signals a second time.
    Second,
    Up,
    Door,
    Done,
}

/// The calls that a person makes with a press: who, when, and what.
pub const CALLS: [(Step, Role, &str); 7] = [
    (Step::Final, Role::Pilot, "crew.final"),
    (Step::Copy, Role::Winch, "crew.copy"),
    (Step::Signal, Role::Winch, "crew.tension"),
    (Step::Lift, Role::Winch, "crew.load"),
    (Step::Asked, Role::Pilot, "crew.power"),
    (Step::Power, Role::Winch, "crew.second"),
    (Step::Door, Role::Winch, "crew.safety"),
];

pub struct Crew {
    /// The place on the couch of who flies and who works the hoist. None is the computer.
    pub pilot: Option<usize>,
    pub winch: Option<usize>,
    /// Everybody playing, and who of them has a controller that works.
    people: [bool; PLACES],
    here: [bool; PLACES],
    pub devices: [Device; PLACES],
    pub hands: [HeloHands; PLACES],
    pub lines: [Line; PLACES],
    idle: [f64; PLACES],
    ask: Ask,
    guest: Guest,

    pub step: Step,
    /// Seconds in this step.
    age: f64,
    /// Which of [`CALLS`] were made in their place, a bit each, by a person or the computer.
    pub made: u32,
    /// Whoever has pressed for a call since the last tick.
    pressed: [bool; 2],
    /// Height of the hook when he just leaves the water.
    water: f64,
    /// Went on past ten feet before the power was good.
    pub hasty: bool,

    pub voice: Voice,
    patter: Patter,
    /// Which way the operator is sending the pilot now.
    pub going: Option<Way>,
    /// The end of a count, for a remote whose ring began it.
    ended: bool,
    /// Seconds since a person at the hoist last called.
    silent: f64,
    /// The last number said of the hook on its way.
    told: u32,
    warned: bool,

    /// Whoever holds out their seat to the other, and for how long yet.
    pub offer: Option<(usize, f64)>,
    pub banner: Option<(Banner, f64)>,
    /// How long each has used the controls of the seat they are in: see [`Use`].
    used: [[f64; 4]; PLACES],
    uses: [[bool; 3]; PLACES],
    /// The picture is the one from the door, and how closely it looks: 0 for the sea all round, 1 for him.
    pub door: bool,
    close: f64,
    cut: bool,

    pub time: f64,
    /// The widest swing with him on the cable, degrees.
    pub swing: f64,
    /// Somebody has just been hooked or brought in: for the motors.
    jolt: f64,
}

impl Crew {
    pub fn sortie() -> Sortie {
        let ship = Ship { from: SEA, heading: deg(75.0), speed: 2.0, sea: 0.5 };
        let Job::Winch { at, .. } = RESCUER else { unreachable!() };
        let from = at - V3::from_heading(deg(75.0), 0.0) * 330.0;
        Sortie { livery: Livery::Navy, from: (from.x, from.z), height: 32.0, heading: deg(75.0), speed: 22.0, cargo: 300.0, deep: false, calm: false, ship: Some(ship), job: RESCUER, snow: false }
    }

    /// `help` is how much the first person has chosen.
    pub fn new(help: Help) -> Crew {
        Crew {
            pilot: Some(0),
            winch: None,
            people: [true, false, false, false],
            here: [true, false, false, false],
            devices: [Device::None; PLACES],
            hands: std::array::from_fn(|i| HeloHands::eased(if i == 0 { help } else { Help::Easy })),
            lines: Default::default(),
            idle: [0.0; PLACES],
            ask: Ask::default(),
            guest: Guest::default(),
            step: Step::Final,
            age: 0.0,
            made: 0,
            pressed: [false; 2],
            water: 0.0,
            hasty: false,
            voice: Voice::in_manner("crew."),
            patter: Patter::from_afar(),
            going: None,
            ended: false,
            silent: 99.0,
            told: 0,
            warned: false,
            offer: None,
            banner: None,
            used: [[0.0; 4]; PLACES],
            uses: [[false; 3]; PLACES],
            door: false,
            close: 0.0,
            cut: false,
            time: 0.0,
            swing: 0.0,
            jolt: 0.0,
        }
    }

    /// Once more from the start. When it went to its end the seats change, and with more than two whoever has waited gets in.
    pub fn again(&self, land: &dyn Land) -> (Crew, HeloFlight) {
        let mut out = Crew::new(self.hands[0].help);
        for (new, old) in out.hands.iter_mut().zip(&self.hands) {
            new.help = old.help;
        }
        (out.people, out.here, out.devices, out.used) = (self.people, self.here, self.devices, self.used);
        (out.pilot, out.winch) = (self.pilot, self.winch);
        if self.is_done() {
            if self.many() > 2 { out.go_round() } else { out.change_seats() }
        }
        (out, HeloFlight::new(Crew::sortie(), land))
    }

    pub fn is_done(&self) -> bool {
        self.step == Step::Done
    }
    pub fn role(&self, place: usize) -> Option<Role> {
        if self.pilot == Some(place) { Some(Role::Pilot) } else if self.winch == Some(place) { Some(Role::Winch) } else { None }
    }
    /// The person in this seat, if one is there with something to hold.
    fn person(&self, seat: Option<usize>) -> Option<usize> {
        seat.filter(|i| self.here[*i])
    }
    pub fn flown_by_computer(&self) -> bool {
        self.person(self.pilot).is_none()
    }
    pub fn winched_by_computer(&self) -> bool {
        self.person(self.winch).is_none_or(|i| self.idle[i] > RESTING)
    }
    fn by_computer(&self, role: Role) -> bool {
        if role == Role::Pilot { self.flown_by_computer() } else { self.winched_by_computer() }
    }
    /// How many people are playing.
    pub fn many(&self) -> usize {
        self.people.iter().filter(|p| **p).count()
    }
    /// How plainly the name of a control has to stand there still, 1 to 0.
    pub fn forgets(&self, place: usize, what: Use) -> f64 {
        let used = &self.used[place];
        let over = |t: f64, most: f64| 1.0 - smoothstep(t, most, most + 0.7);
        let rest = [Use::First, Use::Second].iter().all(|u| used[*u as usize] > LEARNT);
        // Nobody can try changing seats to find out what it does, so that goes with the others.
        let done = if what == Use::Seats { if rest { 1.0 } else { 0.0 } } else { 0.0 };
        over(used[what as usize], if what == Use::Seats { READ } else { LEARNT }).min(over(used[Use::Seats as usize], READ)).min(1.0 - done)
    }
    /// The call that waits for a press from this seat now.
    pub fn due(&self, role: Role) -> Option<&'static str> {
        let (step, who, moment) = *CALLS.iter().find(|(step, ..)| *step == self.step)?;
        // It is asked with him out of the water, and he is on safety once the winch has stopped.
        let waits = matches!(step, Step::Lift | Step::Door) && self.age < 0.8 || step == Step::Lift && !self.lifted();
        (who == role && !waits && !self.voice.has_more()).then_some(moment)
    }
    fn lifted(&self) -> bool {
        self.told == LIFTED
    }

    /// Everybody who plays has a seat while there is one.
    fn arrange(&mut self) {
        let people = self.people;
        for seat in [&mut self.pilot, &mut self.winch] {
            *seat = seat.filter(|i| people[*i]);
        }
        for i in (0..PLACES).filter(|i| people[*i]) {
            if self.role(i).is_none() {
                if self.pilot.is_none() && (self.winch.is_some() || self.many() == 1) {
                    self.pilot = Some(i);
                } else if self.winch.is_none() {
                    self.winch = Some(i);
                } else {
                    continue;
                }
                self.used[i] = [0.0; 4];
            }
        }
    }

    pub fn tell(&mut self, banner: Banner) {
        if let Banner::Lost(_) = banner {
            // There is nobody to say yes.
            self.offer = None;
        }
        self.banner = Some((banner, 4.5));
    }

    /// Somebody new, or somebody gone.
    pub fn meet(&mut self, people: [bool; PLACES]) {
        let before = self.people;
        self.people = people;
        self.arrange();
        for i in 0..PLACES {
            if people[i] && !before[i] {
                self.tell(if self.role(i).is_some() { Banner::Joined(i) } else { Banner::Waits(i) });
            }
        }
    }

    pub fn change_seats(&mut self) {
        (self.pilot, self.winch) = (self.winch, self.pilot);
        self.settle();
    }
    fn go_round(&mut self) {
        let all: Vec<usize> = (0..PLACES).filter(|i| self.people[*i]).collect();
        let at = all.iter().position(|i| self.pilot == Some(*i)).unwrap_or(0);
        self.pilot = Some(all[(at + 1) % all.len()]);
        self.winch = Some(all[(at + 2) % all.len()]);
        self.settle();
    }
    fn settle(&mut self) {
        self.offer = None;
        self.used = [[0.0; 4]; PLACES];
        self.lines.iter_mut().for_each(Line::rest);
        self.guest = Guest::default();
        self.patter.hush(1.0);
        self.going = None;
        self.tell(Banner::Changed);
    }

    /// Two people on a sofa: one asks and the other says yes. An operator never takes the controls in the air, so nobody
    /// says that they do. The computer never minds.
    pub(crate) fn asks_to_change(&mut self, place: usize, hands: &[Option<DeviceInput>; PLACES]) {
        let Some(role) = self.role(place) else { return };
        let other = if role == Role::Pilot { self.winch } else { self.pilot };
        // An absent human still owns the seat. Read the whole current frame,
        // even if the other controller has not been visited in the input loop.
        if hands[place].is_none() || other.is_some_and(|i| hands[i].is_none()) {
            self.offer = None;
        } else if other.is_none() || self.offer.is_some_and(|(who, _)| Some(who) == other) {
            self.change_seats();
        } else if self.offer.is_some() {
            self.offer = None;
        } else {
            self.offer = Some((place, OFFER));
        }
    }

    /// Everybody's controls, once for each picture.
    pub fn read(&mut self, everybody: &[Option<DeviceInput>; PLACES], flight: &HeloFlight, dt: f64) -> Vec<(usize, Order)> {
        let mut orders = Vec::new();
        self.ask = Ask::default();
        for (i, input) in everybody.iter().enumerate() {
            self.here[i] = input.is_some();
            let Some(input) = input else {
                self.lines[i].rest();
                continue;
            };
            self.devices[i] = Device::from_u32(input.device);
            self.idle[i] = if crate::couch::in_use(input) { 0.0 } else { self.idle[i] + dt };
            let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::ENTER | key::SPACE) != 0;
            if self.is_done() {
                if press && self.age > 1.0 {
                    orders.push((i, Order::Again));
                }
            } else if wants_to_change(input) {
                self.asks_to_change(i, everybody);
                continue;
            }
            let Some(role) = self.role(i) else { continue };
            self.used[i][Use::Seats as usize] += dt;
            // A press makes the call that is due, and is nothing else then.
            let mut input = *input;
            if press && self.due(role).is_some() {
                self.pressed[role as usize] = true;
                input.pressed &= !(button::A | button::CLICK);
                input.keys_pressed &= !(key::ENTER | key::SPACE);
            }
            match role {
                Role::Pilot => {
                    let (mut ask, given) = self.hands[i].fly(&input, flight, false, dt);
                    if let Ask::Sticks(ask, _) = &mut ask {
                        self.ease(ask, flight);
                    }
                    self.ask = ask;
                    let (first, second, third) = match &ask {
                        Ask::Sticks(a, _) => (a.pitch != 0.0 || a.roll != 0.0, a.climb != 0.0, a.yaw != 0.0),
                        Ask::Thumb(_) => (ask.moves(), ask.moves(), false),
                    };
                    self.note([first, second, third], i, dt);
                    // There is one picture, and it chooses itself.
                    orders.extend(given.into_iter().filter(|o| *o != Order::ChangeView && *o != Order::Restart).map(|o| (i, o)));
                }
                Role::Winch => {
                    self.lines[i].read(&input, self.ended);
                    let l = &self.lines[i];
                    self.note([l.run != 0.0, l.call.is_some(), l.arm != [0.0; 2]], i, dt);
                }
            }
        }
        self.ended = false;
        orders
    }

    /// What somebody is doing with the three controls of their seat, and whether they have made a call that is this seat's.
    pub fn doing(&self, place: usize) -> ([bool; 3], bool) {
        let role = self.role(place);
        (self.uses[place], CALLS.iter().enumerate().any(|(i, (_, who, _))| Some(*who) == role && self.made & (1 << i) != 0))
    }

    fn note(&mut self, uses: [bool; 3], place: usize, dt: f64) {
        self.uses[place] = uses;
        for (t, on) in self.used[place].iter_mut().zip(uses) {
            *t += if on { dt } else { 0.0 };
        }
    }

    /// Out in the open all of the stick is seventy metres a second. Over somebody's head it is a walk, the same every way, and
    /// between the two it is no more than can still be stopped in time. Only for somebody who wants all the help.
    fn ease(&self, ask: &mut helo::Ask, flight: &HeloFlight) {
        if ask.help != Help::Easy || flight.stage() == Stage::Done {
            return;
        }
        let away = Crew::gap(flight).away();
        if self.door {
            let most = lerp(JOG[0], JOG[1], smoothstep(away, 3.0, 22.0));
            ask.pitch *= most / if ask.pitch < 0.0 { helo::hands::EASY_AHEAD } else { 8.0 };
            ask.roll *= most / 11.0;
            ask.cruise = None;
        } else {
            let most = 2.0 + (3.0 * away).sqrt();
            ask.pitch = ask.pitch.max(-most / helo::hands::EASY_AHEAD);
            ask.cruise = ask.cruise.map(|c| c.min(most));
        }
    }

    /// Where he is from the place under the hoist, by the nose, metres.
    pub fn gap(flight: &HeloFlight) -> Gap {
        let h = &flight.helo;
        let nose = V3::from_heading(h.att.heading_pitch_bank().0, 0.0);
        let right = V3::UP.cross(nose);
        let Some(p) = flight.pickup else { return Gap::default() };
        let off = (p.at - h.place(BOOM)).flat();
        let drift = if let Job::Winch { drift, .. } = flight.sortie().job { drift } else { V3::ZERO };
        let v = h.vel - drift;
        Gap { ahead: off.dot(nose), right: off.dot(right), closing_ahead: v.dot(nose), closing_right: v.dot(right) }
    }

    pub fn step(&mut self, flight: &mut HeloFlight, land: &dyn Land) {
        self.time += if self.is_done() { 0.0 } else { DT };
        self.age += DT;
        self.silent += DT;
        self.jolt = (self.jolt - 2.5 * DT).max(0.0);
        self.banner = self.banner.map(|(b, left)| (b, left - DT)).filter(|(_, left)| *left > 0.0);
        self.offer = self.offer.map(|(who, left)| (who, left - DT)).filter(|(_, left)| *left > 0.0);

        let gap = Crew::gap(flight);
        let ask = self.fly(flight, land);
        let (run, arm) = self.winch(flight, &gap);
        flight.winchman = Some(run);
        if self.door && matches!(ask, Ask::Thumb(_)) {
            flight.spot.work = THUMB;
        }
        flight.winch.push(arm);
        flight.step(&ask, land);
        helo_hands::HeloHands::after_first_tick(&mut self.ask);
        self.look(flight, &gap);
        self.steer(&gap);
        self.go_on(flight, &gap);
        self.lines.iter_mut().for_each(|l| l.hold = false);
        self.voice.step(DT);
    }

    /// The pilot, or the computer, which goes where it is told and otherwise where it has to be.
    fn fly(&mut self, flight: &HeloFlight, land: &dyn Land) -> Ask {
        if !self.flown_by_computer() {
            return self.ask;
        }
        let stay = helo::Ask::default();
        // Once he is on the cable it holds. Somebody who has just called has reasons to want it here.
        if self.step >= Step::Hand || self.door && self.going.is_none() && self.silent < 4.0 {
            return Ask::Sticks(stay, 0.0);
        }
        let pace = 1.1;
        let told = |way| match way {
            Way::Forward => helo::Ask { pitch: -pace / helo::hands::EASY_AHEAD, ..stay },
            Way::Back => helo::Ask { pitch: pace / 8.0, ..stay },
            Way::Right => helo::Ask { roll: pace / 11.0, ..stay },
            Way::Left => helo::Ask { roll: -pace / 11.0, ..stay },
        };
        match self.going.filter(|_| self.door && !self.winched_by_computer()) {
            Some(way) => Ask::Sticks(told(way), 0.0),
            None => self.guest.ask(flight, land),
        }
    }

    /// What the hoist does, and where the arm pushes, body axes.
    fn winch(&mut self, flight: &HeloFlight, gap: &Gap) -> (f64, V3) {
        let h = &flight.helo;
        let swinging = h.att.unrotate(flight.winch.speed - h.moves(BOOM));
        // Against the swing: that is what stops it.
        let steady = v3(swinging.x, 0.0, swinging.z) * -0.6;
        let wide = to_deg(flight.winch.swing(h));
        // Winding in does nothing for a swing, and everybody stops for a wide one.
        let calm = if self.step >= Step::Lift && wide > SWING[1] { 0.0 } else { -1.0 };
        if self.winched_by_computer() {
            let near = gap.away() < if flight.winch.out > 2.0 { 7.0 } else { 3.5 } && h.vel.flat().length() < 4.0;
            let run = match self.step {
                Step::Final | Step::Copy | Step::Steer | Step::Hook => if near { 1.0 } else { -1.0 },
                Step::Hand | Step::Signal | Step::Asked | Step::Power | Step::Second => 0.0,
                Step::Lift => if self.lifted() { 0.0 } else { calm },
                _ => calm,
            };
            return (run, steady);
        }
        let place = self.winch.unwrap_or(0);
        let line = &self.lines[place];
        let mut arm = v3(line.arm[0], 0.0, line.arm[1]) * ARM;
        let mut run = line.run;
        if self.hands[place].help == Help::Easy {
            // Half of what is needed is done for them. And it stops by itself where the book says stop.
            arm += steady * 0.5;
            let waits = matches!(self.step, Step::Hand | Step::Signal | Step::Asked | Step::Power | Step::Second) || self.step == Step::Lift && self.lifted();
            run = run.max(if waits { 0.0 } else { calm });
        }
        (run, arm)
    }

    /// The operator brings the pilot over him, by the count.
    fn steer(&mut self, gap: &Gap) {
        let ready = matches!(self.step, Step::Steer | Step::Hook);
        let call = if !self.winched_by_computer() {
            let line = self.lines[self.winch.unwrap_or(0)];
            if line.hold {
                self.going = None;
                self.patter.hush(0.5);
                self.silent = 0.0;
                return self.voice.call(Call::Hold);
            }
            self.patter.follow(line.call.filter(|_| self.step < Step::Hand), gap, DT)
        } else if ready && gap.away() < 95.0 && !self.voice.has_more() {
            self.patter.step(gap, DT)
        } else {
            None
        };
        let Some(call) = call else { return };
        self.silent = if self.winched_by_computer() { 99.0 } else { 0.0 };
        match call {
            Call::Go(way, _) => self.going = Some(way),
            Call::Stop(_) | Call::Hold => (self.going, self.ended) = (None, true),
            Call::Count(_) => {}
        }
        self.voice.call(call);
    }

    fn to(&mut self, step: Step) {
        (self.step, self.age, self.told) = (step, 0.0, 0);
    }

    /// Somebody has made the call that was due: say it, and go on.
    fn made(&mut self, next: Step) {
        if let Some(i) = CALLS.iter().position(|(step, ..)| *step == self.step) {
            self.made |= 1 << i;
            self.voice.say(CALLS[i].2, &[]);
        }
        self.to(next);
    }

    /// From one step to the next, by what is said and what happens.
    fn go_on(&mut self, flight: &HeloFlight, gap: &Gap) {
        let pressed = std::mem::take(&mut self.pressed);
        // The computer makes its own calls, when there has been time to breathe.
        let quiet = self.voice.is_quiet() && self.age > 1.2;
        let call = [Role::Pilot, Role::Winch].into_iter().any(|role| self.due(role).is_some() && (pressed[role as usize] || self.by_computer(role) && quiet));
        let (stage, w) = (flight.stage(), &flight.winch);
        let up = w.hook.y - self.water;
        let reach = (gap.away() < 60.0 && self.door) || w.out > 4.0;
        match self.step {
            Step::Final if call => self.made(Step::Copy),
            Step::Copy if call => self.made(Step::Steer),
            // Nobody has to be polite: over him already, it goes on without.
            Step::Final | Step::Copy if reach => self.to(Step::Steer),
            Step::Steer if w.out > 4.0 => {
                self.voice.count("crew.hook", 0, true, false);
                self.to(Step::Hook);
            }
            Step::Hook => {
                if w.out < 2.0 {
                    self.to(Step::Steer);
                } else if !self.patter.is_calling() && !self.voice.has_more() {
                    // The last ten feet are counted.
                    let left = (w.hook.y - flight.pickup.map_or(0.0, |p| p.at.y)) / FT;
                    let next = [10, 5, 4, 3, 2, 1].into_iter().find(|n| left <= f64::from(*n) + 0.4 && (self.told == 0 || *n < self.told)).filter(|_| left > 0.4 && w.running() > 0.2);
                    if let Some(n) = next {
                        self.told = n;
                        self.voice.count("crew.count", n, false, false);
                    }
                }
            }
            Step::Hand if self.age > 3.5 => {
                self.voice.say("crew.signal", &[]);
                self.to(Step::Signal);
            }
            Step::Signal if call => self.made(Step::Lift),
            Step::Lift => {
                if up > 0.5 * TEN_FEET {
                    self.told = LIFTED;
                }
                if call {
                    self.made(Step::Asked);
                }
            }
            Step::Asked if call => self.made(Step::Power),
            Step::Power if call => {
                self.made(Step::Second);
                self.voice.say("crew.signal", &[]);
            }
            Step::Second if self.age > 3.0 && self.voice.is_quiet() => {
                self.voice.say("crew.up", &[]);
                self.to(Step::Up);
            }
            Step::Door if call => self.made(Step::Done),
            _ => {}
        }
        if matches!(stage, Stage::Working) && self.step < Step::Hand {
            self.jolt = 1.0;
            // He is out of the water once the hook is this far above it.
            self.water = sea(flight) + FLOATING;
            self.patter.hush(1.0);
            self.going = None;
            self.voice.hush();
            self.voice.say("crew.hand", &[]);
            self.to(Step::Hand);
        }
        if stage == Stage::Working && self.step < Step::Up && up > 1.1 * TEN_FEET {
            self.hasty = true;
        }
        if stage == Stage::Done && self.step < Step::Door {
            self.jolt = 0.6;
            self.voice.hush();
            self.voice.say("crew.door", &[]);
            self.to(Step::Door);
        }
        if stage == Stage::Working && self.step >= Step::Lift {
            let wide = to_deg(w.swing(&flight.helo));
            self.swing = self.swing.max(wide);
            if wide > SWING[0] + 2.0 && !self.warned && w.out > 3.0 {
                self.voice.say("crew.swing", &[]);
            }
            self.warned = if wide > SWING[0] + 2.0 { true } else { self.warned && wide > SWING[0] - 2.0 };
        }
    }

    fn look(&mut self, flight: &HeloFlight, gap: &Gap) {
        let door = if flight.crashed.is_some() {
            false
        } else {
            self.step >= Step::Hand || flight.helo.height < HIGH && gap.away() < if self.door { DOOR[1] } else { DOOR[0] }
        };
        let wanted = if self.step >= Step::Hand { 1.0 } else { 1.0 - smoothstep(gap.away(), 3.0, 14.0) };
        self.close = if door && !self.door { wanted } else { self.close + (wanted - self.close) * (DT / 0.8) };
        self.cut |= door != self.door;
        self.door = door;
    }
    /// The picture has just jumped, once.
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// From behind the open door, looking down past the hook with the nose at the top. A head stays level while the
    /// aircraft moves about under it.
    pub fn camera(&self, aircraft: &JetFrame) -> (Camera, Seat) {
        let heading = aircraft.att.heading_pitch_bank().0;
        let eye = aircraft.pos + aircraft.att.rotate(EYE);
        // Somebody in the water is small from fifty feet, and has to be seen from a sofa. The higher, the closer it looks.
        let high = smoothstep(aircraft.agl, 14.0, 45.0);
        let fov = lerp(lerp(66.0, 50.0, high), lerp(38.0, 26.0, high), self.close);
        let down = lerp(66.0, 81.0, self.close);
        (Camera { eye, att: Quat::from_heading_pitch_bank(heading, -deg(down), 0.0), fov_y: deg(fov), near: 0.1 }, Seat::Outside)
    }

    /// What this person's motors do: heavy and light.
    pub fn rumble(&self, place: usize, flight: &HeloFlight) -> [f32; 2] {
        let swing = to_deg(flight.winch.swing(&flight.helo));
        let feels = match self.role(place) {
            // The cable shakes in the hand of whoever holds it.
            Some(Role::Winch) if flight.winch.out > 2.0 => 0.35 * smoothstep(swing, SWING[0], 15.0),
            _ => 0.0,
        };
        [(0.7 * self.jolt) as f32, feels as f32]
    }
}

/// The sea is level here, and he was floating on it a moment ago.
fn sea(flight: &HeloFlight) -> f64 {
    flight.sortie().ship.map_or(0.0, |s| s.from.y)
}

/// Said of the hook once he is out of the water.
const LIFTED: u32 = 99;

/// Where the operator's eyes are, body axes.
const EYE: V3 = v3(2.35, 0.95, -1.15);
