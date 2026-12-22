//! One flight: the jet, whoever is flying it, and the ground under it. It moves in steps of exactly
//! 1/120 s and never asks what time it is.

use crate::help::{Helper, Lean, Ring};
use crate::land::Land;
use crate::safety::Safety;
use crate::thumb::{Thumb, ThumbPilot};
use guns_core::frame::{GcasFrame, Phase, PilotFrame, SortieFrame, Surfaces};
use guns_core::math::smoothstep;
use guns_core::units::{KT, deg, to_deg};
use guns_core::{Controls, DT, Event, EventKind, Frame, JetFrame, JetId, V3, v3};
use guns_flight::{Atmosphere, Command, Handling, Jet, Pilot, Power, Roll, Start, Stick, calibrated, f22, steady_wind};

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
    events: Vec<Event>,
    /// Where the pilot is looking, for the picture only: see [`Surfaces::head`].
    pub head: [f32; 2],
    /// How damp the air is, 0 an ordinary day .. 1 an autumn evening over a river, when a pull of a few G
    /// brings cloud off the wings.
    pub damp: f64,
}

/// Where a flight begins: east, height and north, metres, and the compass heading.
const START: [f64; 3] = [18_000.0, 930.0, 42_000.0];
const START_HEADING: f64 = 225.0;
const START_SPEED: f64 = 400.0 * KT;

/// Height of the jet's middle above the ground when its belly touches.
const BELLY: f64 = 1.5;

impl Flight {
    /// In the air over the canyon at about 3,000 feet, with the evening sun ahead.
    pub fn new(law: Handling) -> Flight {
        Flight::from(v3(START[0], START[1], START[2]), deg(START_HEADING), START_SPEED, law)
    }

    /// In the air at `pos`, level, along a compass heading in radians, at a calibrated airspeed in m/s.
    pub fn from(pos: V3, heading: f64, cas: f64, law: Handling) -> Flight {
        let wind = steady_wind(pos);
        let air = Atmosphere::Temperate.at(pos.y);
        // Find the true speed that reads that here.
        let mut speed = cas;
        for _ in 0..30 {
            speed *= cas / calibrated(speed, &air);
        }
        // Moving with the air as well as through it, so that the nose starts straight into the flow.
        let vel = V3::from_heading(heading, 0.0) * speed + wind;
        let start = Start { pos, vel, bank: 0.0, mass: f22::FIGHTING_KG, lever: 0.8 };
        Flight {
            jet: Jet::new(start, wind, Atmosphere::Temperate, law),
            pilot: Pilot::default(),
            thumb: None,
            helper: None,
            safety: Safety::default(),
            command: Command { g: 1.0, bank: 0.0, lever: 0.8, rudder: 0.0, roll: Roll::Stick(0.0), alpha: None },
            tick: 0,
            crashed: None,
            events: Vec::new(),
            head: [0.0; 2],
            damp: 0.0,
        }
    }

    pub fn step(&mut self, intent: &Intent, land: &dyn Land) {
        self.events.clear();
        self.tick += 1;
        if let Some(t) = &mut self.crashed {
            *t += DT;
            return;
        }
        if !matches!(intent, Intent::Lean(_) | Intent::Ring(_)) {
            self.helper = None;
        }
        let mut stick = match intent {
            Intent::Hands(c) => {
                self.thumb = None;
                Stick {
                    pitch: c.pitch,
                    roll: c.roll,
                    yaw: c.yaw,
                    power: Power::Lever(lever(c.throttle)),
                    override_limit: c.override_limit,
                    ..Default::default()
                }
            }
            Intent::Thumb(t) => self.thumb.get_or_insert_with(|| ThumbPilot::new(&self.jet)).stick(t, &self.jet),
            Intent::Lean(want) => self.helper.get_or_insert_with(|| Helper::new(&self.jet)).lean(want, &self.jet),
            Intent::Ring(ring) => self.helper.get_or_insert_with(|| Helper::new(&self.jet)).follow(ring, &self.jet),
        };
        let was = self.safety.flying.is_some();
        self.safety.watch(&self.jet, land, stick.override_limit);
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
        self.jet.step(&self.command, steady_wind);
        self.jet.law = law;

        let ground = land.height(self.jet.pos.x, self.jet.pos.z);
        if self.jet.pos.y < ground + BELLY {
            self.jet.pos.y = ground + BELLY;
            self.crashed = Some(0.0);
            self.tell(EventKind::CrashedGround);
        }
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
            gcas: GcasFrame { time_to_go: None, flying: self.safety.flying.is_some() },
            sortie: SortieFrame { phase: Phase::Between, elapsed: self.tick as f64 * DT, ..Default::default() },
            events: self.events.clone(),
            ..Default::default()
        }
    }

    fn jet_frame(&self, land: &dyn Land) -> JetFrame {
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
            },
            alive: self.crashed.is_none(),
            ..Default::default()
        }
    }
}

const PLAYER: JetId = JetId(1);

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
