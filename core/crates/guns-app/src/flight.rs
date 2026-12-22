//! One flight: the jet, whoever is flying it, and the ground under it. It moves in steps of exactly
//! 1/120 s and never asks what time it is.

use crate::circuit::{self, Circuit};
use crate::help::{Helper, Lean, Ring};
use crate::land::Land;
use crate::runway::{self, Fault, Landing, Rolling, Rollout, Runway, Touchdown};
use crate::safety::Safety;
use crate::thumb::{Thumb, ThumbPilot};
use crate::wing::join;
use crate::startup::Startup;
use crate::taxi::{Drive, Path, Taxi, Ways};
use crate::wing::{self, Body, Friend, Ground, Help, Order, Place, Spot, Wing};
use guns_core::frame::{ApproachFrame, GcasFrame, Leg, Phase, PilotFrame, SortieFrame, Surfaces, WingPhase};
use guns_core::math::{self, smoothstep, wrap_pi};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{Controls, DT, Event, EventKind, Frame, JetFrame, JetId, Quat, V3, v3};
use std::sync::Arc;
use guns_flight::{Atmosphere, Command, Gear, Handling, Jet, Pilot, Power, Roll, Start, Stick, calibrated, f22, steady_wind};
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
}

pub struct Flight {
    pub jet: Jet,
    pilot: Pilot,
    thumb: Option<ThumbPilot>,
    helper: Option<Helper>,
    safety: Safety,
    command: Command,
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
    /// How far help has taken over from hands that have let go, beside a leader: 0..1.
    settling: f64,
    /// Seconds after the leader to break for the runway, when that is what the flight is doing.
    break_after: Option<f64>,
    hold: join::Hold,
    /// Where the pilot is looking, for the picture only: see [`Surfaces::head`].
    pub head: [f32; 2],
    /// How damp the air is, 0 an ordinary day .. 1 an autumn evening over a river, when a pull of a few G
    /// brings cloud off the wings.
    pub damp: f64,
}


/// Height of the jet's middle above the ground when its belly touches.
const BELLY: f64 = 1.2;

/// How far out landing practice begins, metres before the place to touch down, and how far off the right
/// path: there has to be something to put right.
const FINAL: f64 = 4_200.0;
const OFF_LINE: f64 = 55.0;
const OFF_PATH: f64 = 12.0;
/// Pointing within this of the way the leader goes is going with him.
const ALONG: f64 = 0.35;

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
        let easy = Order::LetCatch { heading: north, height: runway.threshold.y + 900.0 };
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
        let easy = Order::LetCatch { heading: map.start_heading_deg, height: him.jet.pos.y };
        let orders = vec![easy];
        flight.wing = Wing::of(vec![Friend::new(LEADER, Body::Flight(Box::new(him)), orders)]);
        flight.wing.join(LEADER, join::FOLLOW);
        flight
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
    pub fn on_initial(law: Handling, runway: &Runway) -> Flight {
        let mut pos = runway.point(-circuit::INITIAL_FROM, OFF_LINE);
        pos.y = runway.threshold.y + runway.circuit;
        let mut flight = Flight::begin(law, pos, V3::from_heading(runway.heading, 0.0), circuit::INITIAL_SPEED);
        flight.circuit.leg = Leg::Initial;
        flight
    }

    /// Coming straight in to land, wheels down, a little off the line.
    pub fn on_final(law: Handling, runway: &Runway) -> Flight {
        let slope = V3::from_heading(runway.heading, -deg(runway::GLIDE));
        let mut pos = runway.point(runway::AIM - FINAL, OFF_LINE);
        pos.y = runway.threshold.y + FINAL * math::tan(deg(runway::GLIDE)) + OFF_PATH;
        let mut flight = Flight::begin(law, pos, slope, 70.0);
        let speed = flight.jet.approach_speed();
        flight = Flight::begin(law, pos, slope, speed);
        flight.jet.gear = Gear { door: 0.0, leg: 1.0, down: true };
        // Going down needs less than keeping level.
        let lever = 0.55 * flight.jet.cruise_lever();
        (flight.jet.spool, flight.command.lever) = (lever, lever);
        flight
    }

    /// In the air, following a path over the ground at a calibrated airspeed.
    pub fn begin(law: Handling, pos: V3, path: V3, cas: f64) -> Flight {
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
        let start = Start { pos, vel: through_air, bank: 0.0, mass: f22::FIGHTING_KG, lever: 0.8 };
        let mut jet = Jet::new(start, V3::ZERO, Atmosphere::Temperate, law);
        jet.vel += wind;
        // The lever is where it keeps this speed, until somebody moves it.
        let lever = jet.cruise_lever();
        jet.spool = lever;
        Flight {
            jet,
            pilot: Pilot::default(),
            thumb: None,
            helper: None,
            safety: Safety::default(),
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
            wing: Wing::default(),
            taxi: None,
            startup: None,
            settling: 0.0,
            break_after: None,
            hold: join::Hold::default(),
        }
    }

    pub fn step(&mut self, intent: &Intent, land: &dyn Land) {
        if let Some(after) = self.break_after
            && self.circuit.leg == Leg::None
            && self.wing.lead().is_some_and(|l| l.known().breaking(after))
        {
            self.break_after = None;
            self.break_now();
        }
        let ways = land.ways();
        let rolling = self.wing.rolling();
        if self.taxi.is_some() && self.crashed.is_none() {
            self.drive(intent, &rolling, land);
        } else {
            self.advance(intent, land);
        }
        let flies = self.crashed.is_none() && self.rollout.is_none();
        let mut rolling = rolling;
        rolling.extend(self.taxi.as_ref().map(|t| (t.path.clone(), t.along, self.jet.vel.length())));
        let player_ready = self.startup.is_none_or(|s| s.running());
        let ground = Ground { rolling, held: self.wing.hold, player_ready, ways, runway: land.runway() };
        if let Some(kind) = self.wing.step(&self.jet, flies, ground, land) {
            self.tell(kind);
        }
    }

    fn advance(&mut self, intent: &Intent, land: &dyn Land) {
        self.events.clear();
        self.tick += 1;
        if let Some(t) = &mut self.crashed {
            *t += DT;
            return;
        }
        if !matches!(intent, Intent::Lean(_) | Intent::Ring(_)) {
            self.helper = None;
        }
        self.runway = self.which_runway(land);
        if let Some(runway) = self.runway {
            match &self.rollout {
                Some(on) => self.circuit.leg = on.leg(&self.jet, self.command.lever),
                None => self.circuit.watch(&self.jet, &runway),
            }
            if self.circuit.leg == Leg::Home {
                let here = Spot::of(&self.jet);
                self.circuit.floor = wing::floor_ahead(&here, OVER_HILLS, land);
            }
            if let Intent::Thumb(t) = intent {
                self.go_round(t.go);
            } else {
                self.round_again = false;
            }
            self.approach = self.circuit.frame(&self.jet, &runway);
        }
        if matches!(intent, Intent::Thumb(_)) || matches!(intent, Intent::Hands(c) if c.wheels_free) {
            self.work_the_gear();
        }
        let mut stick = self.wish(intent);
        if self.rollout.is_none() && self.circuit.leg == Leg::None {
            stick = self.keep_place(intent, stick);
        }
        if let (Some(rollout), Some(runway)) = (&mut self.rollout, &self.runway) {
            let lever = match stick.power {
                Power::Lever(x) => x,
                Power::Speed(_) => 0.0,
            };
            let ground = land.height(self.jet.pos.x, self.jet.pos.z);
            self.command.lever = lever;
            match rollout.step(&mut self.jet, &stick, lever, runway, ground) {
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
        self.safety.watch(&self.jet, land, stick.override_limit || at_the_runway);
        let is = self.safety.flying.is_some();
        if is {
            stick = self.safety.stick(&self.jet);
            // Whatever the thumb wanted before, it starts again from the climb it is handed.
            self.thumb = None;
            self.helper = None;
        }
        if is != was {
            self.tell(if is { EventKind::GcasOn } else { EventKind::GcasOff });
        }
        // With the browser game's laws a fast roll shoves the jet down as it goes, which is the last thing
        // wanted here. The escape is always flown with them put right.
        let law = self.jet.law;
        if is {
            self.jet.law = Handling::Corrected;
        }
        self.command = self.pilot.command(&stick, &self.jet);
        // Nobody uses the afterburner in the circuit, and power looked after by the jet does not either.
        if !is && self.circuit.leg != Leg::None && matches!(stick.power, Power::Speed(_)) {
            self.command.lever = self.command.lever.min(1.0);
        }
        self.jet.step(&self.command, steady_wind);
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
    fn go_round(&mut self, asked: bool) {
        match self.circuit.leg {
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
                if !self.jet.gear.down || self.rollout.is_some() || c.override_limit {
                    return stick;
                }
                // With the wheels down everything is gentler, and a centred stick keeps the path in a turn.
                let level = 1.0 / math::cos(self.jet.lift_bank()).max(0.6);
                Stick { g: Some(level + if c.pitch > 0.0 { 2.0 } else { 1.0 } * c.pitch), roll: 0.4 * c.roll, ..stick }
            }
            Intent::Stick(stick) => *stick,
            Intent::Drive(_) => Stick::default(),
            Intent::Lean(want) => self.helper.get_or_insert_with(|| Helper::new(&self.jet)).lean(want, &self.jet),
            Intent::Ring(ring) => self.helper.get_or_insert_with(|| Helper::new(&self.jet)).follow(ring, &self.jet),
            // On the ground a thumb steers, and holds the nose up by sliding down the pad as in flight. After a
            // landing the jet holds it up by itself for as long as that slows it.
            Intent::Thumb(t) if self.rollout.is_some() => {
                let slowing = self.circuit.leg == Leg::RollOut
                    && self.runway.is_some_and(|r| circuit::aerobrake(self.jet.cas(), &r, self.jet.pos));
                Stick {
                    yaw: if t.touching { t.x } else { 0.0 },
                    pitch: if slowing || self.round_again && self.circuit.leg == Leg::Rotate {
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
                runway::fly_approach(&self.jet, &self.approach, t.x, -t.y)
            }
            Intent::Thumb(t) => match guide {
                Some(guide) => {
                    self.thumb = None;
                    guide.stick(&self.jet, t.x, -t.y)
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
        }
        let running = self.startup.is_none_or(|s| s.running());
        let mut drive = if let Intent::Drive(d) = intent { *d } else { Drive { help: true, ..Default::default() } };
        if !running {
            drive.go = 0.0;
        }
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

    /// Beside a leader, help holds the player's place for him whenever his hands are off, and looks after the
    /// power. Hands that move the stick have it at once.
    fn keep_place(&mut self, intent: &Intent, stick: Stick) -> Stick {
        let near = matches!(self.wing.facts().phase, WingPhase::Closing | WingPhase::Settled | WingPhase::Overshot);
        let Some((lead, (_, place))) = self.wing.lead().map(Friend::spot).zip(self.wing.with).filter(|_| near) else {
            self.settling = 0.0;
            return stick;
        };
        // Who is flying, how eager he is, and where he would rather be.
        let (helped, off, haste, place) = match intent {
            Intent::Hands(c) => (c.power_free, c.pitch.abs() + c.roll.abs() < 0.03, join::GENTLE, place),
            Intent::Lean(l) => {
                let haste = if l.power > 0.5 { join::BRISK } else if l.power < -0.5 { 0.0 } else { join::GENTLE };
                (true, l.right.abs() + l.pull.abs() < 0.03, haste, place)
            }
            // A thumb moves the place itself, and never in under the leader.
            Intent::Thumb(t) if t.touching => {
                let out = (place.right + 16.0 * t.x) * place.right.signum();
                let right = out.max(place.right.abs().min(join::FINGERTIP.right)) * place.right.signum();
                (true, true, join::BRISK, Place { right, up: place.up - 9.0 * t.y, ..place })
            }
            // A ring says where to go, and is taken at its word while somebody moves it, or has left it
            // pointing away from the leader. One left alone the way he is going has no more to say.
            Intent::Ring(r) => {
                let along = wrap_pi(r.heading - lead.vel.heading()).abs() < ALONG;
                (true, !place.loose() || r.still > 1.0 && (along || self.settling > 0.0), join::GENTLE, place)
            }
            Intent::Thumb(_) => (true, true, join::BRISK, place),
            Intent::Stick(_) | Intent::Drive(_) => return stick,
        };
        if !helped {
            self.settling = 0.0;
            return stick;
        }
        let acc = join::toward(&Spot::of(&self.jet), &lead, &place, haste);
        let power = self.hold.stick(&self.jet, acc, 5.0).power;
        let facts = self.wing.facts();
        let passing = facts.phase == WingPhase::Overshot || join::too_fast(facts.distance, facts.closing);
        let all = self.wing.help == Help::All;
        if self.wing.help == Help::None || !all && !passing {
            self.settling = 0.0;
            return stick;
        }
        // In a close place it takes hold at once. Following, only when somebody has let go for a while and
        // seems not to know what to do.
        let wait = if place.loose() { -3.0 } else { 0.0 };
        self.settling = if off && all { (self.settling.max(wait) + DT / 0.8).min(1.0) } else { wait };
        if self.settling <= 0.0 {
            Stick { power, ..stick }
        } else {
            Stick { power, ..join::Hold::default().stick(&self.jet, acc * self.settling, 5.0) }
        }
    }

    /// Whether help is flying the player's place for him just now.
    pub fn is_kept(&self) -> bool {
        self.settling > 0.0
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

    /// Turn for home now, over the runway, whatever the usual place is.
    pub fn break_now(&mut self) {
        self.circuit.leg = Leg::Break;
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
            pilot: PilotFrame { strain: smoothstep(self.jet.g, 4.0, 8.5) as f32, ..Default::default() },
            approach: ApproachFrame { grade: self.rollout.and_then(|_| self.landing()).map(|l| l.grade), ..self.approach },
            gcas: GcasFrame { time_to_go: None, flying: self.safety.flying.is_some() },
            sortie: SortieFrame { phase: Phase::Between, elapsed: self.tick as f64 * DT, ..Default::default() },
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
        let roll = match self.command.roll {
            Roll::Stick(x) => x,
            Roll::ToBank => 0.0,
        };
        // The tail moves with the pitch it is asked for, and trims nose-up as the wing works harder.
        let tail = -(0.10 * (self.command.g - 1.0) - 0.8 * jet.rates.y).clamp(-0.8, 0.8);
        let pair = |both: f64, right: f64| [(both + right) as f32, (both - right) as f32];
        JetFrame {
            id: PLAYER,
            pos: jet.pos,
            vel: jet.vel,
            att: jet.att,
            rates: jet.rates,
            alpha,
            beta: jet.beta(),
            g: jet.g,
            tas: jet.tas(),
            cas: jet.cas(),
            mach: jet.mach(),
            agl: jet.pos.y - land.height(jet.pos.x, jet.pos.z),
            throttle: throttle(self.command.lever),
            power: throttle(jet.spool),
            burner: (throttle(jet.spool) - 1.0).clamp(0.0, 1.0) as f32,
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
                gun_door: 0.0,
                head: self.head,
                ..Default::default()
            },
            alive: self.crashed.is_none(),
            on_ground: self.rollout.is_some() || self.taxi.is_some(),
            running: self.startup.map_or(1.0, |s| s.frame().turning),
            ..Default::default()
        }
    }
}

/// The player's own number, for anybody who is to fly beside him.
pub const PLAYER: JetId = JetId(1);
/// Metres over the hills on the way home.
const OVER_HILLS: f64 = 200.0;
const LEADER: JetId = JetId(2);

/// Power is 0 idle, 1 dry, 2 full afterburner for everyone but the engine, which keeps the browser
/// game's scale.
fn lever(throttle: f64) -> f64 {
    if throttle <= 1.0 { throttle } else { 1.0 + (throttle - 1.0) * (f22::LEVER_MAX - 1.0) }
}
fn throttle(lever: f64) -> f64 {
    if lever <= 1.0 { lever } else { 1.0 + (lever - 1.0) / (f22::LEVER_MAX - 1.0) }
}
pub fn throttle_rate(cas: f64, now: f64) -> f64 {
    let rate = guns_flight::lever_rate(cas, lever(now));
    if now < 1.0 { rate } else { rate / (f22::LEVER_MAX - 1.0) }
}
