//! One flight: the jet, whoever is flying it, and the ground under it. It moves in steps of exactly
//! 1/120 s and never asks what time it is.

use crate::body::Body as Person;
use crate::circuit::{self, Circuit};
use crate::dogfight::hurt::Hurt;
use crate::hands::SHORT;
use crate::help::{Helper, Lean, Ring};
use crate::land::Land;
use crate::own::{Hand, Own};
use crate::runway::{self, Fault, Landing, Rolling, Rollout, Runway, Touchdown};
use crate::safety::Safety;
pub use crate::safety::PullUp;
use crate::thumb::{Thumb, ThumbPilot};
use crate::wing::assist::Assist;
use crate::wing::join;
use crate::startup::Startup;
use crate::taxi::{Drive, Path, Taxi, Ways};
use crate::wing::{self, Avoid, Body, Friend, Ground, Help, Order, Spot, Wing};
use guns_core::frame::{ApproachFrame, GcasFrame, Leg, Phase, SortieFrame, Surfaces, WingPhase};
use guns_core::math::{self, smoothstep};
use guns_core::units::{KT, LB, deg, to_deg};
use guns_core::{Controls, DT, Event, EventKind, Frame, JetFrame, JetId, Quat, V3, v3};
use std::sync::Arc;
use guns_flight::{Atmosphere, Command, Gear, Handling, Jet, Pilot, Power, Roll, Start, Stick, Wake, Wounds, calibrated, f22, steady_wind};
use guns_render::guns_world::{Map, maps};

/// What the player asks for this tick. Enough, with the start, to fly the same flight again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent {
    /// Two sticks or keys: the pilot flies.
    Hands(Controls),
    /// One thumb: the pilot points, the jet flies.
    Thumb(Thumb),
    /// A stick or keys with help: how far to lean, and how hard to pull.
    Lean(Lean),
    /// One thumb: the jet flies to where it points.
    Ring(Ring),
    /// Hands and feet on the ground.
    Drive(Drive),
    /// Nobody's hands: a friend, flown by [`crate::wing`].
    Stick(Stick),
    /// The jet's own stick in any hand: a thumb rolls, pulls and pushes, and nothing else does anything. See [`crate::own`].
    Own(Own),
}

mod trainer;
mod viper;
pub use trainer::Seat;
use trainer::Worn as _;

pub struct Flight {
    /// What is flown; or, in the trainer, what stands for it to everybody else.
    pub jet: Jet,
    viper: Option<viper::Viper>,
    pub(crate) circuit_cues: Option<bool>,
    /// Flown against somebody: the screens in front of the pilot are set for it.
    pub combat: bool,
    /// The trainer and whoever has its controls, when that is what is flown.
    pub seat: Option<Box<Seat>>,
    pilot: Pilot,
    thumb: Option<ThumbPilot>,
    helper: Option<Helper>,
    own: Option<Hand>,
    safety: Safety,
    /// Whether anything keeps it off the ground at the last moment.
    pub pull_up: PullUp,
    command: Command,
    previous_g: f64,
    tick: u64,
    /// Seconds since it met the ground.
    pub crashed: Option<f64>,
    /// Why the last touchdown broke the jet, when it did.
    pub fault: Option<Fault>,
    /// On its wheels.
    pub rollout: Option<Rollout>,
    approach: ApproachFrame,
    circuit: Circuit,
    /// A thumb has given up this approach: climb away, and come round for another.
    round_again: bool,
    runway: Option<Runway>,
    events: Vec<Event>,
    /// Everyone else in the air.
    pub wing: Wing,
    /// On a taxiway, and starting the engines, when the flight begins as early as that.
    pub taxi: Option<Taxi>,
    pub startup: Option<Startup>,
    assist: Assist,
    /// Where his own hand has the lever, while help moves it a little from there.
    own_lever: Option<f64>,
    /// Gets out of the way of the others in time, unless it is told not to.
    avoid: Avoid,
    /// The air it leaves behind it.
    wake: Wake,
    /// Seconds since it broke for the runway.
    broke: Option<f64>,
    /// Seconds after the leader to break for the runway, when that is what the flight is doing.
    break_after: Option<f64>,
    /// Where the pilot is looking, for the picture only: see [`Surfaces::head`].
    pub head: [f32; 2],
    /// How damp the air is, 0 an ordinary day .. 1 an autumn evening over a river, when a pull of a few G
    /// brings cloud off the wings.
    pub damp: f64,
    /// Whoever is in the seat.
    pub body: Person,
    /// What battle damage has done to this aircraft.
    pub hurt: Hurt,
}


/// Height of the jet's middle above the ground when its belly touches.
const BELLY: f64 = 1.2;

/// Pounds of fuel for whoever begins on the way home: joker said, and bingo not yet.
const HOME_LB: f64 = 4_000.0;
/// How far out landing practice begins, metres before the place to touch down, and how far off the right
/// path: there has to be something to put right.
const FINAL: f64 = 4_200.0;
const OFF_LINE: f64 = 55.0;
const OFF_PATH: f64 = 12.0;
/// How far out somebody is put who is brought home, metres.
const HOME_FROM: f64 = 5_200.0;
/// Airspeed at which a leader waits to be joined, knots: AFMAN 11-2F-22A volume 3, 3.7.2.
const JOINING: f64 = 300.0;

/// Where a flight can begin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Begin {
    #[default]
    Air,
    Runway,
    Overhead,
    StraightIn,
    /// In the air, with somebody ahead to catch up and fly beside.
    Join,
    /// Cold on the ramp, with everything still to do.
    Ramp,
}

impl Flight {
    /// In the air where flights over the first map begin.
    pub fn new(law: Handling) -> Flight {
        Flight::over(&maps::CANYON, law)
    }

    /// In the air where flights over this map begin.
    pub fn over(map: &Map, law: Handling) -> Flight {
        Flight::begin(law, v3(map.start[0], map.start[1], map.start[2]), V3::from_heading(deg(map.start_heading_deg), 0.0), 400.0 * KT)
    }

    pub fn from(begin: Begin, law: Handling, runway: &Runway, map: &Map) -> Flight {
        let mut flight = match begin {
            Begin::Air => return Flight::over(map, law),
            Begin::Runway => Flight::lined_up(law, runway),
            Begin::Overhead => Flight::on_initial(law, runway),
            Begin::StraightIn => Flight::on_final(law, runway),
            Begin::Join | Begin::Ramp => return Flight::behind_a_leader(map, law),
        };
        flight.runway = Some(*runway);
        flight
    }

    /// Cold on the ramp, with a leader to follow out and up. `fails` is whether the first start goes dark.
    pub fn on_the_ramp(law: Handling, runway: &Runway, ways: &Ways, land: &dyn Land, fails: bool) -> Flight {
        let mut flight = Flight::lined_up(law, runway);
        let ([east, north], heading) = ways.out.at(0.0);
        flight.jet.pos = v3(east, land.height(east, north) + runway::standing(0.0), north);
        flight.jet.att = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        flight.rollout = None;
        flight.taxi = Some(Taxi::standing(ways.out.clone(), 0.0));
        flight.startup = Some(Startup::new(fails, false));
        // Two who were first in the queue, the leader, and room for the player behind him.
        let queued = |along: f64| Body::Roll(wing::Roll::new(ways.out.clone(), along, 0.0, land));
        let away = |heading: f64| Order::Go { heading, height: runway.threshold.y + 1_200.0, knots: 300.0 };
        let north = to_deg(runway.heading);
        let gone = |after: f64, turn: f64| vec![Order::WaitForPlayer, Order::Taxi, Order::Wait(after), Order::TakeOff, away(north + turn)];
        let easy = Order::Go { heading: north, height: runway.threshold.y + 900.0, knots: JOINING };
        flight.wing = Wing::of(vec![
            Friend::new(JetId(LEADER.0 + 1), queued(185.0), gone(6.0, 70.0)),
            Friend::new(LEADER, queued(70.0), vec![Order::WaitForPlayer, Order::Taxi, Order::Wait(20.0), Order::TakeOff, easy]),
        ]);
        flight.wing.join(LEADER, join::FOLLOW);
        flight
    }

    /// A mile behind a leader and a little to one side, who flies to be caught.
    pub fn behind_a_leader(map: &Map, law: Handling) -> Flight {
        let (pos, ahead) = (v3(map.start[0], map.start[1] + 250.0, map.start[2]), V3::from_heading(deg(map.start_heading_deg), 0.0));
        let him = Flight::begin(law, pos + ahead * 1_500.0 + V3::UP.cross(ahead) * -180.0, ahead, 300.0 * KT);
        let mut flight = Flight::begin(law, pos, ahead, 330.0 * KT);
        let easy = Order::Go { heading: map.start_heading_deg, height: him.jet.pos.y, knots: JOINING };
        let orders = vec![easy];
        flight.wing = Wing::of(vec![Friend::new(LEADER, Body::Flight(Box::new(him)), orders)]);
        flight.wing.join(LEADER, join::FOLLOW);
        // The lever is where it holds the speed he begins at, so that somebody who leaves it alone stays about.
        flight.trimmed(320.0 * KT)
    }

    /// The lever where it holds this airspeed, m/s, and the engines there already.
    pub fn trimmed(mut self, cas: f64) -> Flight {
        let lever = self.jet.lever_for(Power::Speed(cas), 1.0).clamp(0.0, 1.0);
        (self.command.lever, self.jet.spool) = (lever, lever);
        self
    }

    /// Standing at the beginning of the runway with the engines idling.
    pub fn lined_up(law: Handling, runway: &Runway) -> Flight {
        let mut flight = Flight::begin(law, runway.point(60.0, 0.0), V3::from_heading(runway.heading, 0.0), 100.0);
        let jet = &mut flight.jet;
        jet.gear = Gear { door: 0.0, leg: 1.0, down: true };
        jet.pos.y = runway.threshold.y + runway::standing(0.0);
        jet.att = Quat::from_heading_pitch_bank(runway.heading, 0.0, 0.0);
        (jet.vel, jet.spool) = (V3::ZERO, 0.0);
        jet.settle(steady_wind(jet.pos));
        flight.command.lever = 0.0;
        flight.rollout = Some(Rollout::new(&flight.jet, None));
        flight
    }

    /// Three miles out at the height of the circuit and 300 knots, along the runway's line, for the overhead break.
    pub(crate) fn eagle_initial(runway: &Runway) -> Flight {
        let mut flight = Self::circuit_initial(Handling::Corrected, runway);
        flight.fill(HOME_LB);
        flight
    }

    fn circuit_initial(law: Handling, runway: &Runway) -> Flight {
        let mut flight = Self::on_initial(law, runway);
        flight.runway = Some(*runway);
        flight.circuit_cues = Some(true);
        flight
    }

    pub fn guided(&self) -> bool { self.circuit_cues == Some(true) }
    pub fn guide_circuit(&mut self, on: bool) {
        if let Some(cues) = &mut self.circuit_cues { *cues = on; }
    }

    pub fn on_initial(law: Handling, runway: &Runway) -> Flight {
        let mut pos = runway.point(-circuit::INITIAL_FROM, OFF_LINE);
        pos.y = runway.threshold.y + runway.circuit;
        let mut flight = Flight::begin_at(law, pos, V3::from_heading(runway.heading, 0.0), circuit::INITIAL_SPEED, coming_home(law));
        flight.circuit.leg = Leg::Initial;
        flight
    }

    /// Coming straight in to land, wheels down, a little off the line.
    pub fn on_final(law: Handling, runway: &Runway) -> Flight {
        Flight::lined_up_to_land(law, runway, FINAL, [OFF_LINE, OFF_PATH])
    }

    /// The same for somebody who is brought home after a fight: on the line, and far enough out to look about.
    pub(crate) fn brought_home(law: Handling, runway: &Runway) -> Flight {
        let mut flight = Flight::lined_up_to_land(law, runway, HOME_FROM, [0.0; 2]);
        flight.runway = Some(*runway);
        flight
    }

    fn lined_up_to_land(law: Handling, runway: &Runway, far: f64, off: [f64; 2]) -> Flight {
        let mut flight = Flight::coming_in(law, runway, far, off);
        // The app routes the first input before the first physics tick. An
        // uninitialised leg selects free flight and latches full power on keys.
        flight.circuit.watch(&flight.jet, runway);
        flight.approach = flight.circuit.frame(&flight.jet, runway);
        flight
    }

    /// The same from this far out, and this far to the right and above.
    pub fn coming_in(law: Handling, runway: &Runway, far: f64, [aside, above]: [f64; 2]) -> Flight {
        let slope = V3::from_heading(runway.heading, -deg(runway::GLIDE));
        let mut pos = runway.point(runway::AIM - far, aside);
        pos.y = runway.threshold.y + far * math::tan(deg(runway::GLIDE)) + above;
        let mass = coming_home(law);
        let speed = Flight::begin_at(law, pos, slope, 70.0, mass).jet.approach_speed();
        let mut flight = Flight::begin_at(law, pos, slope, speed, mass);
        flight.jet.gear = Gear { door: 0.0, leg: 1.0, down: true };
        // Going down needs less than keeping level.
        let lever = 0.55 * flight.jet.cruise_lever();
        (flight.jet.spool, flight.command.lever) = (lever, lever);
        flight
    }

    /// The screens are set for a fight, with a full fight's fuel, and both engines give all they have without the afterburner.
    pub(crate) fn ready_to_fight(&mut self) {
        self.combat = true;
        self.fill(self.jet.frame.fuel_lb);
        (self.jet.spool, self.command.lever) = (1.0, 1.0);
    }

    /// In the air, following a path over the ground at a calibrated airspeed.
    pub fn begin(law: Handling, pos: V3, path: V3, cas: f64) -> Flight {
        Flight::begin_at(law, pos, path, cas, law.frame().fighting_kg())
    }

    /// The same with this much weight, kg.
    fn begin_at(law: Handling, pos: V3, path: V3, cas: f64, mass: f64) -> Flight {
        let wind = steady_wind(pos);
        let air = Atmosphere::Temperate.at(pos.y);
        let mut speed = cas;
        for _ in 0..30 {
            speed *= cas / calibrated(speed, &air);
        }
        // Point into the wind just enough that the path over the ground is the one asked for.
        let along = path.dot(wind);
        let over_ground = along + (along * along + speed * speed - wind.length_sq()).max(0.0).sqrt();
        let through_air = path * over_ground - wind;
        let start = Start { pos, vel: through_air, bank: 0.0, mass, lever: 0.8 };
        let mut jet = Jet::new(start, V3::ZERO, Atmosphere::Temperate, law);
        jet.vel += wind;
        // The lever is where it keeps this speed, until somebody moves it.
        let lever = jet.cruise_lever();
        jet.spool = lever;
        Flight {
            jet,
            seat: None,
            viper: None,
            circuit_cues: None,
            combat: false,
            pilot: Pilot::default(),
            thumb: None,
            helper: None,
            own: None,
            safety: Safety::default(),
            pull_up: PullUp::default(),
            previous_g: 1.0,
            command: Command { g: 1.0, bank: 0.0, lever, rudder: 0.0, roll: Roll::Stick(0.0), alpha: None },
            tick: 0,
            crashed: None,
            fault: None,
            rollout: None,
            approach: ApproachFrame::default(),
            circuit: Circuit::default(),
            round_again: false,
            runway: None,
            events: Vec::new(),
            head: [0.0; 2],
            damp: 0.0,
            body: Person::default(),
            hurt: Hurt::whole(),
            wing: Wing::default(),
            taxi: None,
            startup: None,
            assist: Assist::default(),
            own_lever: None,
            avoid: Avoid::default(),
            wake: Wake::default(),
            broke: None,
            break_after: None,
        }
    }

    pub fn step(&mut self, intent: &Intent, land: &dyn Land) {
        self.step_with(intent, land, false);
    }

    pub(crate) fn step_with(&mut self, intent: &Intent, land: &dyn Land, fighting: bool) {
        if let Some(after) = self.break_after
            && self.circuit.leg == Leg::None
            && self.wing.lead().is_some_and(|l| l.known().breaking(after))
        {
            self.break_after = None;
            self.break_now();
        }
        if !self.wing.friends.is_empty() {
            self.wing.disturb(&mut self.jet, &self.wake);
        }
        let ways = land.ways();
        let rolling = self.wing.rolling();
        if self.taxi.is_some() && self.crashed.is_none() {
            self.drive(intent, &rolling, land);
        } else {
            self.advance(intent, land, fighting);
        }
        let flies = self.crashed.is_none() && self.rollout.is_none();
        let mut rolling = rolling;
        rolling.extend(self.taxi.as_ref().map(|t| (t.path.clone(), t.along, self.jet.vel.length())));
        let player_ready = self.startup.is_none_or(|s| s.running());
        let ground = Ground { rolling, held: self.wing.hold, player_ready, ways, runway: land.runway(), player: (self.circuit.leg, self.broke) };
        let place = self.wing.with.map(|(_, place)| place);
        let settled = self.wing.facts().phase == WingPhase::Settled;
        if let Some(place) = &place {
            self.assist.practise(settled, place);
        }
        self.wing.note(self.avoid.flying.is_some(), self.assist.left(), self.assist.wants);
        match self.wing.step(&self.jet, flies, ground, land) {
            Some(EventKind::Collided) => self.collide(),
            Some(kind) => self.tell(kind),
            None => {}
        }
        if flies {
            self.wake.leave(&self.jet, land.height(self.jet.pos.x, self.jet.pos.z));
        }
    }

    fn advance(&mut self, intent: &Intent, land: &dyn Land, fighting: bool) {
        self.events.clear();
        self.tick += 1;
        if let Some(t) = &mut self.crashed {
            *t += DT;
            if self.fault == Some(Fault::Collided) {
                self.fall(land);
            }
            return;
        }
        if !matches!(intent, Intent::Lean(_) | Intent::Ring(_)) {
            self.helper = None;
        }
        if !matches!(intent, Intent::Own(_)) {
            self.own = None;
        }
        self.body.step(self.jet.g, self.rollout.is_none());
        // Nobody is flying. The stick is let go, and the lever is where it was.
        let limp = Intent::Hands(Controls { throttle: throttle(self.command.lever), ..Default::default() });
        let intent = if self.body.is_out() { &limp } else { intent };
        self.runway = self.which_runway(land);
        if let Some(runway) = self.runway {
            match &self.rollout {
                Some(on) => self.circuit.leg = on.leg(&self.jet, self.command.lever),
                None => {
                    let was = self.circuit.leg;
                    if was == Leg::Downwind && !self.wing.friends.is_empty() {
                        let rest: Vec<_> = self.wing.friends.iter().map(|f| f.known().in_the_circuit()).collect();
                        self.circuit.wait = circuit::has_to_wait((self.jet.pos, self.jet.vel, self.broke), rest.into_iter(), &runway);
                    }
                    self.circuit.watch(&self.jet, &runway);
                    self.broke = self.broke.map(|t| t + DT);
                    if self.circuit.leg == Leg::Break && was != Leg::Break {
                        self.broke = Some(0.0);
                    }
                }
            }
            if self.circuit.leg == Leg::Home {
                let here = Spot::of(&self.jet);
                self.circuit.floor = wing::floor_ahead(&here, OVER_HILLS, land);
            }
            if let Intent::Thumb(t) = intent {
                self.go_round(t.go, t.lifts);
            } else {
                self.round_again = false;
            }
            self.approach = self.circuit.frame(&self.jet, &runway);
        }
        if matches!(intent, Intent::Thumb(_)) || matches!(intent, Intent::Hands(c) if c.wheels_free) {
            self.work_the_gear();
        }
        // The back stop still brakes. The separate speed brake adds drag
        // in flight at the selected power, and never applies wheel brakes.
        let back = if let Intent::Hands(c) = intent {
            let drag = fighting && self.rollout.is_none() && c.speed_brake;
            (!c.power_free).then_some(c.throttle <= 0.0 || drag)
        } else { None };
        self.jet.brake_out = back;
        if self.viper.is_some() {
            return self.fly_viper(intent,land);
        }
        let mut stick = self.wish(intent);
        if self.rollout.is_none() && self.circuit.leg == Leg::None {
            stick = self.beside_somebody(intent, stick);
        }
        if self.seat.is_some() {
            return self.fly_the_trainer(intent, stick, land);
        }
        if let (Some(rollout), Some(runway)) = (&mut self.rollout, &self.runway) {
            let lever = match stick.power {
                Power::Lever(x) => x,
                Power::Speed(_) => 0.0,
            };
            let ground = land.height(self.jet.pos.x, self.jet.pos.z);
            self.command.lever = lever;
            let alone = back.filter(|_| matches!(intent, Intent::Hands(c) if c.unhelped));
            match rollout.step(&mut self.jet, &stick, lever, alone, runway, ground) {
                Rolling::On => {}
                Rolling::Stopped => self.tell(EventKind::Stopped),
                Rolling::Airborne => {
                    self.rollout = None;
                    self.circuit.leg = Leg::Away;
                    self.pilot = Pilot::default();
                }
                Rolling::OffTheRunway => self.crash(Some(Fault::OffTheRunway)),
            }
            return;
        }

        let was = self.safety.flying.is_some();
        // Just off the runway, or just short of it, being near the ground is the point. Anywhere else in the
        // circuit the avoidance keeps watch: it leaves a proper approach alone, and catches one that is not.
        let at_the_runway = match self.circuit.leg {
            Leg::Away => self.jet.pos.y - land.height(self.jet.pos.x, self.jet.pos.z) < 40.0,
            Leg::Final => self.runway.is_some_and(|r| runway::landing(&self.jet, &r)),
            _ => false,
        };
        let held_off = stick.override_limit || at_the_runway || self.pull_up == PullUp::Off;
        let dogfight = fighting && matches!(intent, Intent::Hands(_));
        self.safety.watch(&self.jet, &stick, land, held_off, dogfight);
        let is = self.safety.flying.is_some();
        if is {
            stick = self.safety.stick(&self.jet);
            // Whatever the thumb wanted before, it starts again from the climb it is handed.
            (self.thumb, self.helper, self.own) = (None, None, None);
        }
        if is != was {
            self.tell(if is { EventKind::GcasOn } else { EventKind::GcasOff });
        }
        let stick = self.keep_apart(stick, is);
        // With the browser game's laws a fast roll shoves the jet down as it goes, which is the last thing
        // wanted here. The escape is always flown with them put right.
        let law = self.jet.law;
        if is {
            self.jet.law = Handling::Corrected;
        }
        self.command = self.pilot.command(&stick, &self.jet);
        // A step to full stick can overshoot during a roll. Lead the measured
        // normal acceleration by the pitch response time, easing the lift
        // command only near the limit. Leave the forces and accelerometer alone.
        if fighting && !is && !stick.override_limit {
            let ahead = self.jet.g + 0.22 * (self.jet.g - self.previous_g) / DT;
            let trim = 1.2 * (ahead - (f22::G_LIMIT - 0.15)).clamp(0.0, 2.0);
            self.command.g = self.command.g.min(f22::G_LIMIT - trim);
        }
        self.previous_g = self.jet.g;
        // Nobody uses the afterburner in the circuit, and power looked after by the jet does not either.
        if !is && self.circuit.leg != Leg::None && matches!(stick.power, Power::Speed(_)) {
            self.command.lever = self.command.lever.min(1.0);
        }
        // Battle damage: what the engines still give, and how hard it rolls to a wounded side.
        self.jet.wounds = Wounds { lost: 1.0 - self.hurt.thrust(), drag: self.hurt.drag };
        if let Roll::Stick(roll) = self.command.roll {
            self.command.roll = Roll::Stick((roll + self.hurt.pulls).clamp(-1.0, 1.0));
        }
        self.jet.step_with_coordination(&self.command, steady_wind, fighting && !is);
        self.jet.law = law;
        self.meet_the_ground(land);
    }

    /// The runway this flight has to do with. Once it has begun a circuit it keeps to one; until then it is
    /// whichever it is lined up with, or was last.
    fn which_runway(&self, land: &dyn Land) -> Option<Runway> {
        let last = self.runway.or_else(|| land.runway());
        if self.rollout.is_some() || self.circuit.leg != Leg::None {
            return last;
        }
        let jet = &self.jet;
        let meant = |r: &&Runway| {
            let at = r.place(jet.pos);
            runway::approach(jet, r).active || r.beside(at) && r.off_heading(jet.vel.heading()).abs() < deg(60.0) && jet.pos.y < r.threshold.y + 60.0
        };
        land.runways().iter().find(meant).copied().or(last)
    }

    /// One thumb cannot fly the climb, raise the wheels and find the way back, so asking to go round does it.
    /// Before the last mile somebody with a remote is given the jet back instead.
    fn go_round(&mut self, asked: bool, frees: bool) {
        match self.circuit.leg {
            Leg::Home | Leg::Initial | Leg::Break | Leg::Downwind | Leg::Base if asked && frees => (self.circuit.leg, self.jet.gear.down) = (Leg::None, false),
            Leg::Final if asked => (self.circuit.leg, self.round_again) = (Leg::Away, true),
            Leg::None if self.round_again => (self.circuit.leg, self.round_again) = (Leg::Home, false),
            _ => {}
        }
    }

    /// One thumb has no finger for the gear, so the jet sees to it: up once it is climbing away, down abeam
    /// the place to land.
    fn work_the_gear(&mut self) {
        let Some(runway) = &self.runway else { return };
        let height = runway::wheels_over(&self.jet, runway.threshold.y);
        match self.circuit.leg {
            Leg::Away if height > circuit::CLEAR && self.jet.vel.y > 1.0 => self.jet.gear.down = false,
            // Abeam the place to land, or later if he was too fast until now.
            Leg::Downwind | Leg::Base | Leg::Final
                if self.jet.cas() < circuit::GEAR_LIMIT
                    && (self.circuit.leg != Leg::Downwind || runway.place(self.jet.pos).along < runway::AIM) =>
            {
                self.jet.gear.down = true;
            }
            _ => {}
        }
    }

    /// Whoever is about to touch somebody has it flown clear for him, unless the ground is what matters now.
    fn keep_apart(&mut self, stick: Stick, busy: bool) -> Stick {
        if busy || self.wing.help == Help::None || self.wing.friends.is_empty() || stick.override_limit {
            self.avoid = Avoid::default();
            return stick;
        }
        let was = self.avoid.flying.is_some();
        let near: Vec<Spot> = self.wing.friends.iter().filter(|f| !f.fallen && !f.follows_the_player() && f.is_near(self.jet.pos)).map(Friend::spot).collect();
        self.avoid.watch(&self.jet, &near, 0.0);
        let is = self.avoid.flying.is_some();
        if is != was {
            self.tell(if is { EventKind::AvoidOn } else { EventKind::AvoidOff });
        }
        if !is {
            return stick;
        }
        (self.thumb, self.helper, self.own) = (None, None, None);
        self.avoid.stick(&self.jet)
    }

    /// Turn what the player asks into a stick.
    fn wish(&mut self, intent: &Intent) -> Stick {
        let guide = self.runway.and_then(|r| self.circuit.guide(&self.jet, &r));
        let on_final = self.approach.active;
        match intent {
            Intent::Hands(c) => {
                self.thumb = None;
                let power = match (c.power_free, guide) {
                    (true, _) if self.rollout.is_some() => Power::Lever(0.0),
                    (true, _) if on_final => runway::approach_power(&self.jet, &self.approach),
                    (true, Some(guide)) => Power::Speed(guide.speed),
                    _ => Power::Lever(lever(c.throttle)),
                };
                let stick = Stick {
                    pitch: c.pitch,
                    roll: c.roll,
                    yaw: c.yaw,
                    power,
                    override_limit: c.override_limit,
                    ..Default::default()
                };
                if !self.jet.gear.down || self.rollout.is_some() || c.override_limit || self.seat.is_some() {
                    return stick;
                }
                // With the wheels down everything is gentler, and a centred stick keeps the path in a turn.
                let level = 1.0 / math::cos(self.jet.lift_bank()).max(0.6);
                Stick { g: Some(level + if c.pitch > 0.0 { 2.0 } else { 1.0 } * c.pitch), roll: 0.4 * c.roll, ..stick }
            }
            Intent::Stick(stick) => *stick,
            Intent::Drive(_) => Stick::default(),
            Intent::Own(own) => self.own.get_or_insert_with(|| Hand::new(&self.jet)).stick(own, &self.jet),
            Intent::Lean(want) => {
                let with = self.turns_with();
                self.helper.get_or_insert_with(|| Helper::new(&self.jet)).lean(want, &self.jet, with)
            }
            Intent::Ring(ring) => {
                let near = self.wing.facts().distance < 500.0 && self.wing.help == Help::All;
                let turning = self.wing.lead().filter(|_| near).map_or(0.0, |l| {
                    let him = l.spot();
                    math::G0 * math::tan(him.bank.clamp(-1.2, 1.2)) / him.vel.length().max(60.0)
                });
                self.helper.get_or_insert_with(|| Helper::new(&self.jet)).follow(ring, &self.jet, turning)
            }
            // On the ground a thumb steers, and holds the nose up by sliding down the pad as in flight. After a
            // landing the jet holds it up by itself for as long as that slows it.
            Intent::Thumb(t) if self.rollout.is_some() => {
                let slowing = self.circuit.leg == Leg::RollOut
                    && self.runway.is_some_and(|r| circuit::aerobrake(self.jet.cas(), &r, self.jet.pos));
                Stick {
                    yaw: if t.touching { t.x } else { 0.0 },
                    pitch: if slowing || (self.round_again || t.lifts && t.go) && self.circuit.leg == Leg::Rotate {
                        1.0
                    } else if t.touching {
                        (-1.6 * t.y).clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                    power: Power::Lever(if t.go || self.round_again { 1.0 } else { 0.0 }),
                    ..Default::default()
                }
            }
            Intent::Thumb(t) if on_final => {
                self.thumb = None;
                quicker(runway::fly_approach(&self.jet, &self.approach, t.x, -t.y), t.faster)
            }
            Intent::Thumb(t) => match guide {
                Some(guide) => {
                    self.thumb = None;
                    quicker(guide.stick(&self.jet, t.x, -t.y), t.faster)
                }
                None => self.thumb.get_or_insert_with(|| ThumbPilot::new(&self.jet)).stick(t, &self.jet),
            },
        }
    }

    /// One tick on a taxiway. At the end of the line, lined up, the flight goes on from the runway.
    fn drive(&mut self, intent: &Intent, rolling: &[(Arc<Path>, f64, f64)], land: &dyn Land) {
        self.events.clear();
        self.tick += 1;
        self.runway = land.runway();
        let Some(taxi) = &mut self.taxi else { return };
        if let Some(start) = &mut self.startup {
            start.step();
            if !start.running() {
                self.command.lever = 0.0;
                start.parked(&mut self.jet);
                return;
            }
        }
        let drive = if let Intent::Drive(d) = intent { *d } else { Drive { help: true, ..Default::default() } };
        self.command.lever = drive.go;
        let gap = wing::ahead_on(rolling, &taxi.path, taxi.along).map(|g| g.0);
        let ground = land.height(self.jet.pos.x, self.jet.pos.z);
        taxi.step(&mut self.jet, &drive, gap, self.wing.hold, ground);
        let on_runway = self.runway.is_some_and(|r| r.place(self.jet.pos).cross.abs() < 0.4 * r.width);
        if taxi.arrived() && on_runway {
            self.taxi = None;
            self.command.lever = 0.0;
            self.rollout = Some(Rollout::new(&self.jet, None));
        }
    }

    /// Beside a leader, help works the power while the player leaves it alone, and steadies the stick a little. It
    /// adds to what he does and never takes over: see [`Assist`].
    fn beside_somebody(&mut self, intent: &Intent, stick: Stick) -> Stick {
        self.own_lever = None;
        let facts = self.wing.facts();
        // Once he has said where he is there is somewhere to go again.
        let found = facts.blind.is_some_and(|t| t > wing::ANSWERED) && facts.distance < 15_000.0;
        let near = found || matches!(facts.phase, WingPhase::Closing | WingPhase::Settled | WingPhase::Overshot);
        let Some((lead, (_, place))) = self.wing.lead().map(Friend::spot).zip(self.wing.with).filter(|_| near) else {
            return stick;
        };
        // Whether the power is his own, and how far he has moved the stick.
        let (free, hand) = match intent {
            Intent::Hands(c) => (c.power_free, c.pitch.abs().max(c.roll.abs())),
            Intent::Lean(l) => (l.power.abs() < 0.5, l.right.abs().max(l.pull.abs())),
            Intent::Thumb(t) => (!t.go, if t.touching { t.x.abs().max(t.y.abs()) } else { 0.0 }),
            Intent::Ring(r) => (r.power.abs() < 0.5, 0.0),
            Intent::Stick(_) | Intent::Drive(_) | Intent::Own(_) => return stick,
        };
        let mut out = stick;
        if free && self.wing.keeps_the_power() {
            out.power = self.assist.power(&self.jet, &lead, &place);
            self.assist.wants = 0.0;
        } else if let Power::Lever(lever) = stick.power {
            // His own lever stays his. Help moves it a little way, never into the burners, and the display says the rest.
            let helps = self.wing.keeps_the_power() && lever <= 1.0;
            self.own_lever = Some(lever);
            if helps && !self.jet.brake_out.unwrap_or(false) {
                // Help that has the lever has what goes with it.
                self.jet.brake_out = None;
            }
            let to = self.assist.nudge(&self.jet, &lead, &place, lever, helps);
            out.power = Power::Lever(if helps { to.min(1.0) } else { lever });
        }
        if self.wing.help == Help::All {
            out = self.assist.steady(&self.jet, &lead, &place, hand, out);
        }
        out
    }

    /// The bank of whoever the player is beside, for hands that say only how much they would lean: all of it near him,
    /// and nothing from further off.
    fn turns_with(&self) -> f64 {
        let near = 1.0 - math::ramp(self.wing.facts().distance, 250.0, 450.0);
        let him = self.wing.lead().filter(|_| self.wing.help == Help::All && near > 0.0);
        him.map_or(0.0, |l| near * l.spot().bank.clamp(-1.0, 1.0))
    }

    fn meet_the_ground(&mut self, land: &dyn Land) {
        let (east, north) = (self.jet.pos.x, self.jet.pos.z);
        let (earth, roof) = (land.height(east, north), land.roof(east, north, 3.0));
        // Whatever has been built is as hard as the ground it stands on.
        if self.jet.pos.y < roof.min(earth + 300.0) {
            return self.crash(None);
        }
        let ground = earth;
        let wheels = self.jet.gear_locked();
        let touching = if wheels { runway::wheels_over(&self.jet, ground) <= 0.0 } else { self.jet.pos.y < ground + BELLY };
        if !touching || self.jet.vel.y >= 0.0 && wheels {
            return;
        }
        let near = self.runway.is_some_and(|r| r.beside(r.place(self.jet.pos)));
        match self.runway.and_then(|r| Touchdown::judge(&self.jet, &r)) {
            Some(t) if !t.fault.is_some_and(Fault::fatal) => {
                // A jet that settles back in the first moments of a take-off has not landed.
                let landed = self.circuit.leg != Leg::Away;
                self.rollout = Some(Rollout::new(&self.jet, landed.then_some(t)));
                if landed {
                    self.tell(EventKind::Touchdown);
                    if let Some(e) = self.events.last_mut() {
                        e.strength = (t.sink / 3.0) as f32;
                    }
                }
            }
            judged => {
                self.jet.pos.y = self.jet.pos.y.max(ground + BELLY);
                let missed = near.then_some(if wheels { Fault::OffTheRunway } else { Fault::WheelsUp });
                self.crash(judged.and_then(|t| t.fault).or(missed));
            }
        }
    }

    /// Somebody is only learning, and is helped a little sooner.
    pub fn mind_a_learner(&mut self, is: bool) {
        self.safety.sooner = if is { crate::safety::LEARNING } else { 0.0 };
    }

    /// The one it has to do with now.
    pub fn runway(&self) -> Option<Runway> {
        self.runway
    }

    pub fn leg(&self) -> Leg {
        self.circuit.leg
    }
    pub fn flaring(&self) -> bool {
        self.approach.flare
    }

    /// Round and round: see [`Circuit::closed`].
    pub fn close(&mut self, closed: bool) {
        self.circuit.closed = closed;
    }
    /// Turn now: see [`Circuit::turns`].
    pub fn turn(&mut self) {
        self.circuit.turns = true;
    }
    /// Not this time: off again, and round for another.
    pub fn go_around(&mut self) {
        self.circuit.leg = Leg::Away;
    }
    /// Where it should be going on this leg.
    pub fn guide(&self) -> Option<circuit::Guide> {
        self.circuit.guide(&self.jet, self.runway.as_ref()?)
    }

    /// Turn for home now, over the runway, whatever the usual place is.
    pub fn break_now(&mut self) {
        self.circuit.leg = Leg::Break;
    }

    /// Go on downwind for now: somebody is too near ahead.
    pub fn wait(&mut self, wait: bool) {
        self.circuit.wait = wait;
    }

    /// Come home beside the leader and break this many seconds after he does.
    pub fn follow_home(&mut self, after: f64) {
        self.break_after = Some(after);
    }

    /// Head for the start of the circuit, from anywhere. The player still flies, along the marks.
    pub fn go_home(&mut self) {
        self.circuit.leg = Leg::Home;
    }

    /// The way back to the ramp, once the jet is down and slow, if there is one from here.
    fn way_back(&self, land: &dyn Land) -> Option<(Arc<Path>, f64)> {
        self.rollout.as_ref().filter(|on| on.touchdown.is_some() && self.jet.vel.length() < 30.0)?;
        land.ways()?.back_from(self.jet.pos, self.jet.att.forward().heading())
    }
    pub fn can_drive_off(&self, land: &dyn Land) -> bool {
        self.way_back(land).is_some()
    }

    /// Off the runway by the way back to the ramp.
    pub fn drive_off(&mut self, land: &dyn Land) {
        if let Some((path, along)) = self.way_back(land) {
            self.taxi = Some(Taxi::rolling(path, along, &self.jet));
            self.rollout = None;
        }
    }

    /// The one button there is while nothing flies: see [`Startup::press`].
    pub fn press(&mut self) {
        if let Some(start) = &mut self.startup {
            start.press();
        }
    }

    /// How it ended: nothing until the jet is safely down, or lost.
    pub fn landing(&self) -> Option<Landing> {
        if self.crashed.is_some() {
            return Some(Landing { grade: 0, reason: self.fault.map_or("HIT THE GROUND", Fault::words) });
        }
        self.rollout.and_then(|on| on.landing(&self.runway?, self.jet.pos, self.command.lever))
    }

    /// It has met somebody else in the air, and what is left of it falls.
    pub fn collide(&mut self) {
        if self.crashed.is_none() {
            (self.crashed, self.fault) = (Some(0.0), Some(Fault::Collided));
            self.tell(EventKind::Collided);
        }
    }

    /// A jet that no longer flies: it goes on, slows, turns over and comes down.
    fn fall(&mut self, land: &dyn Land) {
        let jet = &mut self.jet;
        let ground = land.height(jet.pos.x, jet.pos.z) + BELLY;
        if jet.pos.y <= ground {
            (jet.pos.y, jet.vel) = (ground, V3::ZERO);
            return;
        }
        let slowing = jet.vel * (0.0006 * jet.vel.length() * DT);
        jet.vel -= V3::UP * (math::G0 * DT) + slowing;
        jet.pos += jet.vel * DT;
        jet.att = (jet.att * Quat::from_axis_angle(v3(0.25, 0.1, 0.96).unit(), 2.4 * DT)).normalized();
    }

    /// Begin with this much fuel, pounds, and burn it. The old laws have a clock of their own for that, and the trainer
    /// has fuel of its own.
    pub fn fill(&mut self, pounds: f64) {
        if self.jet.law == Handling::Corrected && self.seat.is_none() {
            self.jet.fuel = Some(pounds);
        }
    }

    /// Spawn already at military power. Keep the physical engine and the lever
    /// picked up by the first input device in sync.
    pub(crate) fn merge_power(mut self) -> Self {
        self.jet.spool = 1.0;
        self.command.lever = 1.0;
        self
    }

    pub fn wake(&self) -> &Wake {
        &self.wake
    }

    fn crash(&mut self, fault: Option<Fault>) {
        self.crashed = Some(0.0);
        self.fault = fault;
        self.tell(EventKind::CrashedGround);
    }

    fn tell(&mut self, kind: EventKind) {
        self.events.push(Event { tick: self.tick, kind, jet: PLAYER, pos: self.jet.pos, vel: self.jet.vel, strength: 1.0 });
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        Frame {
            tick: self.tick,
            time: self.tick as f64 * DT,
            time_scale: 1.0,
            player: self.jet_frame(land),
            pilot: self.body.frame(self.jet.g),
            approach: ApproachFrame { grade: self.rollout.and_then(|_| self.landing()).map(|l| l.grade), ..self.approach },
            gcas: GcasFrame { time_to_go: self.safety.time_to_go, flying: self.safety.flying.is_some() },
            sortie: SortieFrame { fuel: self.jet.fuel.unwrap_or(0.0), phase: Phase::Between, elapsed: self.tick as f64 * DT, ..Default::default() },
            fighter_map: if self.combat {
                let pos = self.jet.pos;
                land.runways().iter().min_by(|a,b| {
                    (a.threshold-pos).flat().length_sq().total_cmp(&(b.threshold-pos).flat().length_sq())
                }).map(|r| [r.threshold, self.wing.lead().map_or(pos, |f| f.spot().pos)])
            } else { None },
            others: self.wing.frames(land),
                        wing: self.wing.facts(),
            taxi: self.taxi.as_ref().map(|t| t.frame(self.jet.pos.y - runway::standing(0.0))).unwrap_or_default(),
            start: self.startup.map(|s| s.frame()).unwrap_or_default(),
            events: self.events.clone(),
            ..Default::default()
        }
    }

    pub fn jet_frame(&self, land: &dyn Land) -> JetFrame {
        let jet = &self.jet;
        let (alpha, density) = (jet.alpha(), jet.air().density);
        let power = indicated_power(jet);
        let roll = match self.command.roll {
            Roll::Stick(x) => x,
            Roll::ToBank => 0.0,
        };
        // The tail moves with the pitch it is asked for, and trims nose-up as the wing works harder.
        let tail = -(0.10 * (self.command.g - 1.0) - 0.8 * jet.rates.y).clamp(-0.8, 0.8);
        let pair = |both: f64, right: f64| [(both + right) as f32, (both - right) as f32];
        let dry = jet.fuel.is_some_and(|lb| lb <= 0.0);
        let eng_out = [dry || self.hurt.engines[0] <= 0.0, dry || self.hurt.engines[1] <= 0.0];
        let running = self.startup.map_or(1.0, |s| s.frame().turning);
        let spool = (power * 0.5).clamp(0.0, 1.0) as f32;
        let eng_rpm = |k: usize| if eng_out[k] || running < 0.05 { 0.0 } else { (0.62 + 0.38 * spool) * self.hurt.engines[k] as f32 * running };
        let mut frame = JetFrame {
            id: PLAYER,
            pos: jet.pos,
            vel: jet.vel,
            att: jet.att,
            rates: jet.rates,
            alpha,
            // Centre the approach index on this wing's reference incidence.
            dials: guns_core::frame::Dials {
                gauge: (0.6 + 0.02*to_deg(alpha-jet.on_speed())) as f32,
                rpm: [eng_rpm(0), eng_rpm(1)],
                // Zero is a dry tank. A training flight with unlimited fuel has no quantity to show.
                fuel: jet.fuel.unwrap_or(-1.0) as f32,
                ..Default::default()
            },
            beta: jet.beta(),
            g: jet.g,
            tas: jet.tas(),
            cas: jet.cas(),
            mach: jet.mach(),
            agl: jet.pos.y - land.height(jet.pos.x, jet.pos.z),
            throttle: if jet.brake_out == Some(true) && self.command.lever <= 0.0 { 0.0 } else { throttle(self.own_lever.unwrap_or(self.command.lever)) },
            power,
            burner: (power - 1.0).clamp(0.0, 1.0) as f32,
            vapour: (smoothstep(jet.lift_g, 5.0 - 2.0 * self.damp, 8.5 - 2.5 * self.damp) * smoothstep(density, 0.75, 1.1)) as f32,
            vortex: (smoothstep(to_deg(alpha), 11.0 - 5.0 * self.damp, 22.0 - 9.0 * self.damp) * smoothstep(density, 0.5, 0.9)) as f32,
            contrail: smoothstep(jet.pos.y, 8_500.0, 9_500.0) as f32,
            surfaces: Surfaces {
                leading_flap: jet.leading_flap as f32,
                // Left then right: rolling right puts the left ones down.
                flaperon: pair(0.4 * jet.leading_flap, 0.5 * roll),
                aileron: pair(0.0, roll),
                tail: pair(tail, 0.3 * roll),
                rudder: [-self.command.rudder as f32; 2],
                nozzle: [(-jet.nozzle / f22::NOZZLE_MAX) as f32; 2],
                brake: jet.brake as f32,
                gear: jet.gear.leg as f32,
                gear_indication: Some(jet.gear.indication()),
                engines_out: eng_out,
                gun_door: 0.0,
                head: self.head,
                ..Default::default()
            },
            alive: self.crashed.is_none(),
            health: (1.0 - self.hurt.done / crate::dogfight::hurt::DOWN).max(0.0),
            on_ground: self.rollout.is_some() || self.taxi.is_some(),
            running,
            ..Default::default()
        };
        if let Some(v) = &self.viper { v.surfaces(&mut frame); }
        // Smoke and fire, by what has been struck.
        let (smoke, fire) = self.hurt.burning();
        JetFrame { smoke, fire, ..frame }.worn(self.seat.as_deref())
    }
}

/// The player's own number, for anybody who is to fly beside him.
pub const PLAYER: JetId = JetId(1);
/// Metres over the hills on the way home.
const OVER_HILLS: f64 = 200.0;
const LEADER: JetId = JetId(2);

/// Power is 0 idle, 1 dry, 2 full afterburner for everyone but the engine, which keeps the browser
/// game's scale.
pub(crate) fn lever(throttle: f64) -> f64 {
    if throttle <= 1.0 { throttle } else { 1.0 + (throttle - 1.0) * (f22::LEVER_MAX - 1.0) }
}
/// Where the lever in the hand is for that. Whoever else has it leaves it just short of the brake.
fn throttle(lever: f64) -> f64 {
    share(lever).max(SHORT)
}
/// How hard the engines work, 0 idle, 1 dry and 2 with everything lit.
fn share(lever: f64) -> f64 {
    if lever <= 1.0 { lever } else { 1.0 + (lever - 1.0) / (f22::LEVER_MAX - 1.0) }
}
/// The shaft coasts after fuel exhaustion. Its speed no longer represents
/// delivered power and must not keep the burner lit.
fn indicated_power(jet: &Jet) -> f64 {
    if jet.fuel.is_some_and(|lb| lb <= 0.0) { 0.0 } else { share(jet.spool) }
}

/// What a jet weighs at the end of a flight, kg: with fuel between the two calls that send it home. The browser game's lands
/// as heavy as it fights.
fn coming_home(law: Handling) -> f64 {
    let frame = law.frame();
    if law == Handling::Original { frame.fighting_kg() } else { frame.empty_kg + HOME_LB * LB }
}

pub fn throttle_rate(cas: f64, now: f64) -> f64 {
    let rate = guns_flight::lever_rate(cas, lever(now));
    if now < 1.0 { rate } else { rate / (f22::LEVER_MAX - 1.0) }
}
/// The same, held so much faster.
fn quicker(stick: Stick, by: f64) -> Stick {
    let power = if let Power::Speed(v) = stick.power { Power::Speed(v + by) } else { stick.power };
    Stick { power, ..stick }
}


#[test]
fn fuel_exhaustion_extinguishes_the_burner_before_the_shaft_stops() {
    let mut flight = Flight::begin(Handling::Corrected,v3(0.,2000.,0.),V3::FORWARD,400.*KT);
    let land = &crate::land::Plain;
    flight.jet.spool = f22::LEVER_MAX;
    flight.command.lever = f22::LEVER_MAX;
    assert_eq!(flight.jet_frame(land).dials.fuel,-1.);
    flight.fill(0.001);
    let lit = flight.jet_frame(land);
    assert!(lit.burner > 0.99 && lit.dials.fuel > 0.);
    for _ in 0..2 { flight.jet.step(&flight.command, |_| V3::ZERO); }
    let out = flight.jet_frame(land);
    assert_eq!(out.dials.fuel,0.);
    assert!(flight.jet.spool > 1. && out.throttle > 1.);
    assert_eq!((flight.jet.thrust,out.power,out.burner),(0.,0.,0.));
}

/// Reverse the roll at full pull, then centre the ailerons while still
/// pulling. Check the measured load through the stop, where it used to spike.
#[test]
fn rolling_pull_trace() {
    for speed in [330.0, 420.0, 500.0] {
        for direction in [1.0, -1.0] {
            let mut f = Flight::begin(Handling::Corrected, v3(0.0, 2_000.0, 0.0), V3::FORWARD, speed * KT).merge_power();
            let (mut peak, mut slip, mut least) = (0.0_f64, 0.0_f64, f64::MAX);
            for i in 0..480 {
                let roll = match i { 60..144 => direction, 144..240 => -direction, _ => 0.0 };
                let pitch = if (60..360).contains(&i) { 1.0 } else { 0.0 };
                let stick = Controls { roll, pitch, throttle: 2.0, ..Default::default() };
                f.step_with(&Intent::Hands(stick), &crate::land::Plain, true);
                let j = &f.jet;
                peak = peak.max(j.g);
                slip = slip.max(to_deg(j.beta()).abs());
                if (180..300).contains(&i) { least = least.min(j.g); }
                if i == 239 || i == 287 {
                    println!("{speed} kt, roll {direction}, tick {}: {:.2} G, {:.2} available", i+1, j.g, j.pull_available());
                }
                assert!(j.g.is_finite() && j.beta().is_finite());
            }
            println!("{speed} kt, roll {direction}: min {least:.2} G in reversal, peak {peak:.2} G, slip {slip:.2} deg");
            assert!(peak <= f22::G_LIMIT + 0.25, "{speed} kt: {peak} G");
            if speed >= 420.0 {
                assert!(least > 8.0 && slip < 3.0, "{speed} kt: {least} G, {slip} degrees of slip");
            } else {
                assert!(peak < 8.0 && least > 4.0, "respect available lift at {speed} kt: {least} to {peak} G");
            }
            assert!(f.jet.g < 1.5, "release at {speed} kt");
        }
    }
}
