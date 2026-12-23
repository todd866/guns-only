//! Two people in two jets on one screen, each with half of it: one leads a turn and the other joins him in it, and then they
//! change about. The rules of joining are those of `mission::rejoin`, whoever leads. The leader's job is out of the same
//! book: hold thirty degrees of bank and three hundred knots, be smooth, and watch the other (AETCMAN 11-251, 6.20.1.2-3).

#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;

use crate::camera::{self, Chase, View};
use crate::career::Career;
use crate::circuit::Guide;
use crate::couch::PLACES;
use crate::flight::{Flight, Intent};
use crate::hands::{Hands, Look, Order};
use crate::help::{self, Lean};
use crate::land::Land;
use crate::mission::list::{self, Mission};
use crate::mission::rejoin::{BANK, KNOTS, LEADER, Part, Rejoin};
use crate::mission::{Run, Stage};
use crate::wing::join::{self, Hold};
use crate::wing::{self, Body, FINGERTIP, Friend, Person, Place, ROUTE, Spot, Wing};
use guns_core::math::{approach, asin, atan2, lag, tan, wrap_pi};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, V3, button, key, v3};
use guns_flight::Handling;
use guns_render::{Camera, Light, Seat};

/// Ships by what they do. Which half of the screen each has goes by who flies it.
pub const LEAD: usize = 0;
pub const WING: usize = 1;

/// How fast the computer rolls into its turn when it leads, radians a second: smoothly, for whoever is on its wing.
const SMOOTH: f64 = 0.078;
/// How far a leader with easy flying leans with the stick right over, degrees: thirty is two thirds of it. A key is over
/// or it is not, so a key is thirty.
const LEANS: f64 = 45.0;
/// A person leading has begun to turn past this bank, degrees; and how long he may go the other way before that is the way.
const TURNING: f64 = 12.0;
const MEANS_IT: f64 = 1.0;
/// He has settled into the turn after this, seconds, and is measured from then on.
const SETTLES: f64 = 5.0;
/// How wide each half looks from side to side, degrees. It is three and a half times as wide as it is high.
const WIDE: f64 = 96.0;
/// The names of the controls stay up this long.
const READ: f64 = 14.0;
/// How long a crash is looked at.
const LOOK: f64 = 1.6;
/// Down for less than this, seconds, is a tap.
const TAP: f64 = 0.28;

/// One jet, and all that belongs to whoever is in it.
pub struct Ship {
    pub flight: Flight,
    hands: Hands,
    chase: Chase,
    intent: Intent,
    before: Frame,
    now: Frame,
    pub shown: Frame,
    /// Looking round at the other: how far, and whether he is asked to.
    glance: f64,
    turned: Look,
    watches: bool,
    /// How long the button that looks has been down, seconds. A tap of it is a call by whoever leads.
    down: f64,
    /// The computer's own hands.
    hold: Hold,
    lean: f64,
}

/// What the leader has held, from the time he was settled in it: least, most and the sum, of bank in degrees and knots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steady {
    pub bank: [f64; 2],
    pub knots: [f64; 2],
    since: f64,
    smooth: [f64; 2],
}

pub struct Pair {
    pub ships: [Ship; 2],
    /// The place on the couch of who leads and who joins. None is the computer.
    pub lead: Option<usize>,
    pub wing: Option<usize>,
    people: [bool; PLACES],
    here: [bool; PLACES],
    pub devices: [Device; PLACES],
    /// Everybody's own: hands that lean and let go to fly level, and where the picture is from.
    pub easy: [bool; PLACES],
    pub views: [View; PLACES],
    run: Run,
    mission: &'static Mission,
    pub steady: Steady,
    /// Seconds that he has turned the other way from the one he was told.
    other_way: f64,
    turning: bool,
    pub time: f64,
    /// Seconds since two of them touched, or one met the ground.
    pub crashed: Option<f64>,
    cut: bool,
}

impl Pair {
    pub fn new(land: &dyn Land, light: Light, career: &mut Career, easy: bool, view: View) -> Pair {
        let mission = list::find("pair").expect("it is in the list");
        let mut run = Run::new(mission, land, light, career);
        let ships = begin(mission, &mut run, land);
        Pair {
            ships,
            lead: Some(0),
            wing: None,
            people: [true, false, false, false],
            here: [true, false, false, false],
            devices: [Device::None; PLACES],
            // Somebody who has just sat down has everything done for them that can be.
            easy: std::array::from_fn(|i| if i == 0 { easy } else { true }),
            views: std::array::from_fn(|i| if i == 0 { view } else { View::Chase }),
            run,
            mission,
            steady: Steady::default(),
            other_way: 0.0,
            turning: false,
            time: 0.0,
            crashed: None,
            cut: true,
        }
    }

    pub fn rules(&self) -> &Rejoin {
        self.run.rejoin().expect("a rejoin")
    }
    pub fn run(&self) -> &Run {
        &self.run
    }
    pub fn is_done(&self) -> bool {
        self.run.stage != Stage::Fly
    }
    pub fn ship_of(&self, place: usize) -> Option<usize> {
        if self.lead == Some(place) { Some(LEAD) } else if self.wing == Some(place) { Some(WING) } else { None }
    }
    pub fn flown_by(&self, ship: usize) -> Option<usize> {
        if ship == LEAD { self.lead } else { self.wing }
    }
    fn by_computer(&self, ship: usize) -> bool {
        self.flown_by(ship).is_none_or(|i| !self.here[i])
    }
    pub fn many(&self) -> usize {
        self.people.iter().filter(|p| **p).count()
    }

    /// Which ships are on the screen, from the top. A person keeps his half whatever he flies, and one person has it all.
    pub fn panes(&self) -> Vec<usize> {
        let mut seated: Vec<(usize, usize)> = [LEAD, WING].into_iter().filter_map(|s| Some((self.flown_by(s)?, s))).collect();
        seated.sort_unstable();
        seated.into_iter().map(|(_, s)| s).collect()
    }

    /// The jet of whoever has the upper half, or the whole of it.
    pub fn first(&self) -> &Ship {
        &self.ships[self.panes().first().copied().unwrap_or(WING)]
    }

    /// Everybody who plays has a jet while there is one.
    pub fn meet(&mut self, people: [bool; PLACES]) {
        if people == self.people {
            return;
        }
        self.people = people;
        for seat in [&mut self.lead, &mut self.wing] {
            *seat = seat.filter(|i| people[*i]);
        }
        for i in (0..PLACES).filter(|i| people[*i]) {
            if self.ship_of(i).is_none() {
                // Joining is the one with more to do.
                let seat = if self.wing.is_none() { &mut self.wing } else if self.lead.is_none() { &mut self.lead } else { continue };
                *seat = Some(i);
            }
        }
        if self.lead.is_none() && self.wing.is_none() {
            self.wing = Some(0);
        }
        self.cut = true;
    }

    pub fn change_seats(&mut self) {
        (self.lead, self.wing) = (self.wing, self.lead);
    }

    /// The next one, from somewhere else and in the other jet. With more than two, whoever has waited gets in.
    fn next(&mut self, land: &dyn Land) {
        let all: Vec<usize> = (0..PLACES).filter(|i| self.people[*i]).collect();
        if all.len() > 2 {
            let at = all.iter().position(|i| self.lead == Some(*i)).unwrap_or(0);
            (self.lead, self.wing) = (Some(all[(at + 1) % all.len()]), Some(all[(at + 2) % all.len()]));
        } else {
            self.change_seats();
        }
        self.run.restart();
        self.begin(land);
    }

    /// The same one from its beginning.
    pub fn again(&mut self, land: &dyn Land) {
        self.run.again();
        self.begin(land);
    }

    fn begin(&mut self, land: &dyn Land) {
        self.ships = begin(self.mission, &mut self.run, land);
        (self.steady, self.other_way, self.turning, self.time, self.crashed, self.cut) = (Steady::default(), 0.0, false, 0.0, None, true);
    }

    /// Everybody's controls, once for each picture.
    pub fn read(&mut self, everybody: &[Option<DeviceInput>; PLACES], land: &dyn Land, dt: f64) -> Vec<(usize, Order)> {
        let (mut orders, mut called) = (Vec::new(), false);
        for (i, input) in everybody.iter().enumerate() {
            self.here[i] = input.is_some();
            let Some(input) = input else { continue };
            self.devices[i] = Device::from_u32(input.device);
            let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0;
            if self.is_done() && press && self.run.age > 1.0 {
                self.next(land);
                return orders;
            }
            let Some(s) = self.ship_of(i) else { continue };
            let ship = &mut self.ships[s];
            let helped = self.easy[i] || self.devices[i] == Device::Remote;
            let (intent, given, looks) = if helped {
                let eased = ship.hands.easy(input, &ship.now.player, dt, KNOTS * KT);
                (eased.intent, eased.orders, eased.look)
            } else {
                let (intent, orders) = ship.hands.fly(input, &ship.now, dt);
                (intent, orders, Hands::wants_look(input))
            };
            if s == LEAD {
                if !looks && ship.down > 0.0 && ship.down < TAP {
                    called = true;
                }
                ship.down = if looks { ship.down + dt } else { 0.0 };
            }
            ship.watches = looks && (s == WING || ship.down > TAP);
            // Whoever joins has a speed of his own to look after. Whoever leads is given the one he has to hold.
            ship.intent = if s == WING { self.run.hands(intent, helped, &ship.flight, dt) } else { gently(intent, self.devices[i]) };
            for order in given {
                match order {
                    Order::ChangeView => {
                        self.views[i] = if self.views[i] == View::Chase { View::Cockpit } else { View::Chase };
                        self.cut = true;
                    }
                    Order::Pause => orders.push((i, order)),
                    _ => {}
                }
            }
        }
        if called && let Some(r) = self.run.rejoin_mut() {
            r.he_calls();
        }
        orders
    }

    pub fn step(&mut self, land: &dyn Land) {
        self.time += DT;
        let person = !self.by_computer(LEAD);
        if let Some(r) = self.run.rejoin_mut() {
            r.led_by_a_person(person);
        }
        if let Some(t) = &mut self.crashed {
            *t += DT;
            if *t > LOOK {
                return self.again(land);
            }
        }
        // Where both of them are at the start of the tick, so that it does not matter who goes first.
        let seen: [Person; 2] = std::array::from_fn(|i| {
            let f = &self.ships[i].flight;
            Person { spot: Spot::of(&f.jet), frame: f.jet_frame(land) }
        });
        let air: [_; 2] = std::array::from_fn(|i| self.ships[1 - i].flight.wake().on(&self.ships[i].flight.jet));
        for i in [LEAD, WING] {
            // Whoever takes over from a hand begins with what the hand was doing.
            if !self.by_computer(i) {
                self.ships[i].lean = self.ships[i].flight.jet.lift_bank();
            }
            let intent = if self.by_computer(i) { Intent::Stick(self.computer(i, &seen)) } else { self.ships[i].intent };
            let flight = &mut self.ships[i].flight;
            for f in &mut flight.wing.friends {
                if let Body::Person(p) = &mut f.body {
                    **p = seen[1 - i];
                }
            }
            flight.wing.air = air[i];
            flight.step(&intent, land);
        }
        if self.ships.iter().any(|s| s.flight.crashed.is_some()) && self.crashed.is_none() {
            self.crashed = Some(0.0);
            // Those who touch go down together.
            if self.ships.iter().any(|s| s.flight.fault == Some(crate::runway::Fault::Collided)) {
                self.ships.iter_mut().for_each(|s| s.flight.collide());
            }
        }
        self.watch_the_leader();
        for s in &mut self.ships {
            let next = s.flight.frame(land);
            s.before = std::mem::replace(&mut s.now, next);
        }
        let ship = &mut self.ships[WING];
        self.run.step(&mut ship.flight, &ship.now, land);
    }

    /// The computer's stick: a leader who does what the book says, or somebody who comes up beside him.
    fn computer(&mut self, i: usize, seen: &[Person; 2]) -> guns_flight::Stick {
        let right = self.rules().turns_right();
        let part = self.rules().part;
        let height = self.mission.start.height;
        let ship = &mut self.ships[i];
        let jet = &ship.flight.jet;
        if i == LEAD {
            let bank = if self.time > 1.2 { deg(BANK) * if right { 1.0 } else { -1.0 } } else { 0.0 };
            ship.lean = approach(ship.lean, bank, SMOOTH * DT);
            let climb = ((height - jet.pos.y) / (7.0 * jet.vel.length())).clamp(-deg(5.0), deg(5.0));
            return Guide { bank: ship.lean, climb, speed: KNOTS * KT }.stick(jet, 0.0, 0.0);
        }
        if let (Part::Past, Some((there, moving))) = (part, ship.flight.wing.aim) {
            // Told to go past, he goes.
            let wanted = moving + ((there - jet.pos) * 0.12).clamp_length(24.0);
            return ship.hold.stick(jet, ((wanted - jet.vel) * 0.5).clamp_length(9.0), 5.0);
        }
        let place = if matches!(part, Part::Beside | Part::In) { FINGERTIP } else { ROUTE };
        let place: Place = if right { place } else { place.left() };
        let acc = join::toward(&seen[WING].spot, &seen[LEAD].spot, &place, join::GENTLE);
        ship.hold.stick(jet, acc, 5.0)
    }

    /// Which way he turns, and how steadily.
    fn watch_the_leader(&mut self) {
        let jet = &self.ships[LEAD].flight.jet;
        let (bank, knots) = (to_deg(jet.lift_bank()), jet.cas() / KT);
        self.turning |= bank.abs() > TURNING;
        let right = self.rules().turns_right();
        self.other_way = if bank.abs() > TURNING && (bank > 0.0) != right { self.other_way + DT } else { 0.0 };
        if self.other_way > MEANS_IT && !self.by_computer(LEAD) {
            self.other_way = 0.0;
            let ship = &mut self.ships[WING];
            if let Some(r) = self.run.rejoin_mut() {
                r.he_turns(!right, &mut ship.flight);
            }
        }
        if !self.turning || self.is_done() || self.crashed.is_some() {
            return;
        }
        let s = &mut self.steady;
        s.since += DT;
        let now = [bank.abs(), knots];
        if s.since < SETTLES {
            (s.smooth, s.bank, s.knots) = (now, [now[0]; 2], [now[1]; 2]);
            return;
        }
        // A bump is not a change of mind.
        for (smooth, now) in s.smooth.iter_mut().zip(now) {
            *smooth += (now - *smooth) * lag(DT, 0.5);
        }
        s.bank = [s.bank[0].min(s.smooth[0]), s.bank[1].max(s.smooth[0])];
        s.knots = [s.knots[0].min(s.smooth[1]), s.knots[1].max(s.smooth[1])];
    }

    /// Once a picture: talk, look round, and move everything to the moment it is seen.
    pub fn show(&mut self, blend: f64, dt: f64, career: &mut Career) {
        for s in &mut self.ships {
            s.shown = Frame::blend(&s.before, &s.now, blend);
            s.chase.follow(&s.shown.player, dt);
        }
        let others = [WING, LEAD].map(|i| self.ships[i].shown.player);
        for (i, s) in self.ships.iter_mut().enumerate() {
            let me = &s.shown.player;
            let to = others[i].pos - me.pos;
            let wanted = if s.watches {
                let far = to.length().max(1.0);
                Look { right: wrap_pi(to.heading() - me.vel.heading()).clamp(-2.7, 2.7), up: asin((to.y / far).clamp(-1.0, 1.0)) }
            } else {
                Look::default()
            };
            s.turned.right = approach(s.turned.right, wanted.right, 5.0 * dt);
            s.turned.up = approach(s.turned.up, wanted.up, 3.0 * dt);
            let glance = if i == WING && s.hands.look == Look::default() && !s.watches { wing::glance(&s.shown, false) } else { 0.0 };
            s.glance += (glance - s.glance) * lag(dt, 0.8);
        }
        let ship = &self.ships[WING];
        self.run.pass_time(dt, &ship.shown, career);
        let _ = self.run.take_cues();
    }

    /// Where a thumb has put its ring: compass heading and climb.
    pub fn ring(&self, ship: usize) -> Option<(f64, f64)> {
        if let Intent::Ring(r) = &self.ships[ship].intent { Some((r.heading, r.climb)) } else { None }
    }

    /// The names of the controls are still up.
    pub fn is_new(&self) -> bool {
        self.time < READ
    }
    pub fn is_turning(&self) -> bool {
        self.turning
    }
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Where this ship is seen from, in a part of the screen of this shape.
    pub fn camera(&self, ship: usize, shape: f64) -> (Camera, Seat) {
        let s = &self.ships[ship];
        let view = self.flown_by(ship).map_or(View::Chase, |i| self.views[i]);
        let look = s.hands.look;
        let look = Look { right: look.right + s.turned.right + s.glance, up: look.up + s.turned.up };
        let (camera, seat) = camera::camera(view, &s.shown.player, &s.chase, look);
        let most = 2.0 * atan2(tan(deg(0.5 * WIDE)) / shape, 1.0);
        (Camera { fov_y: camera.fov_y.min(most), ..camera }, seat)
    }

    /// What this person's motors do.
    pub fn rumble(&self, place: usize) -> [f32; 2] {
        let Some(s) = self.ship_of(place) else { return [0.0; 2] };
        match self.crashed {
            Some(t) => [(1.0 - 2.0 * t).max(0.0) as f32; 2],
            None => [0.0, (self.ships[s].flight.jet.outside.rough * 0.8).clamp(0.0, 0.8) as f32],
        }
    }
}

fn gently(intent: Intent, device: Device) -> Intent {
    let most = if matches!(device, Device::Keyboard | Device::None) { BANK } else { LEANS };
    match intent {
        Intent::Lean(l) => Intent::Lean(Lean { right: l.right * most / help::LEAN, ..l }),
        other => other,
    }
}

/// Both of them where the rules of a rejoin put them, each with the other in his sky.
fn begin(mission: &'static Mission, run: &mut Run, land: &dyn Land) -> [Ship; 2] {
    let start = mission.start;
    let pos = v3(start.at[0], start.height, start.at[1]);
    let mut wing = Flight::begin(Handling::Corrected, pos, V3::from_heading(deg(start.heading), 0.0), start.knots * KT);
    wing.damp = start.damp;
    if let Some(r) = run.rejoin_mut() {
        r.short = true;
    }
    run.begin(&mut wing);
    let here = |f: &Flight| Body::Person(Box::new(Person { spot: Spot::of(&f.jet), frame: f.jet_frame(land) }));
    let me = here(&wing);
    let him = &mut wing.wing.friends[0];
    let Body::Flight(lead) = std::mem::replace(&mut him.body, me) else { unreachable!("a leader who flies") };
    let mut lead = *lead;
    him.body = here(&lead);
    lead.damp = start.damp;
    lead.wing = Wing::of(vec![Friend::new(LEADER, here(&wing), Vec::new())]);
    // It is for the other to keep clear, and a leader who jumps about is what the book warns of.
    lead.wing.help = wing::Help::None;
    [lead, wing].map(|flight| Ship::new(flight, land))
}

impl Ship {
    fn new(flight: Flight, land: &dyn Land) -> Ship {
        let now = flight.frame(land);
        Ship {
            hands: Hands::holding(now.player.throttle, true, false),
            chase: Chase::default(),
            intent: Intent::Stick(guns_flight::Stick { g: Some(1.0), power: guns_flight::Power::Speed(flight.jet.cas()), ..Default::default() }),
            before: now.clone(),
            shown: now.clone(),
            now,
            flight,
            glance: 0.0,
            turned: Look::default(),
            watches: false,
            down: 0.0,
            hold: Hold::default(),
            lean: 0.0,
        }
    }
    pub fn player(&self) -> &JetFrame {
        &self.shown.player
    }
    pub fn frame(&self) -> &Frame {
        &self.now
    }
}
