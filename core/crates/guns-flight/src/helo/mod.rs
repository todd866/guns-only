//! How a medium twin-engined helicopter flies: the kind armies use to carry people and navies fly from
//! small decks.
//!
//! The rotor is worked out from its blades, so what a pilot has to know comes out of it without being put
//! in: the extra lift from moving forward, the cushion near the ground, sinking into one's own wake, the
//! stalled blade at high speed, and the descent with no engines. `data.rs` says where the numbers are from
//! and `tests/helo.rs` sets the result against published figures.
//!
//! [`Helo`] takes stick positions and nothing else. All help is in [`hands`], which moves the same sticks.

pub mod air;
pub mod bucket;
pub mod data;
pub mod deck;
pub mod hands;
pub mod instructor;
pub mod jobs;
mod rotor;
mod tail;
mod wheels;
pub mod winch;

pub use hands::{AUTHORITY, Ask, BACK, Errand, Hands, Help, Slide, Spot};
pub use instructor::{Aim, Hand, Holding, Sight};
pub use rotor::Rotor;
pub use wheels::{Below, Under, Wheel};

use crate::air::{Air, Atmosphere, calibrated};
use data::*;
use guns_core::math::{G0, approach, lag, lerp, sin_cos, smoothstep};
use guns_core::units::{KT, deg};
use guns_core::{DT, Quat, V3, v3};
use rotor::{Meets, Swash};
use tail::TailRotor;
use wheels::Foot;

/// Where the pilot's controls are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    /// 0 down .. 1 up.
    pub collective: f64,
    /// Cyclic, -1..1: pulled back, as in [`crate::Stick`], and right.
    pub pitch: f64,
    pub roll: f64,
    /// Right pedal, -1..1.
    pub yaw: f64,
    /// Wheel brakes, 0..1.
    pub brakes: f64,
}

/// How a flight begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pos: V3,
    pub vel: V3,
    pub heading: f64,
    /// Everything it carries, people and freight, but not fuel or crew.
    pub cargo: f64,
    pub fuel: f64,
    /// Standing with the rotor turning and the collective down, instead of flying.
    pub parked: bool,
}

/// What went wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Came down harder than the legs can take.
    Landing,
    /// The rotor touched something.
    Rotor,
    /// The body did, or it rolled over.
    Body,
    Water,
}

/// Wheels met something this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// How fast it came down against the surface, m/s, and how fast it slid over it.
    pub sink: f64,
    pub drift: f64,
}

#[derive(Clone, Debug)]
pub struct Helo {
    pub day: Atmosphere,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
    pub cargo: f64,
    pub fuel: f64,
    /// Each engine works.
    pub engines: [bool; 2],
    /// More flat-plate area for doors open or things hung outside, square feet.
    pub extra_drag: f64,

    pub rotor: Rotor,
    pub tail_rotor: TailRotor,
    /// Shaft power now, W, and its part of the most there is.
    pub power: f64,
    pub available: f64,
    governor: f64,
    needed: f64,
    /// Tailplane setting, radians leading edge up.
    pub tailplane: f64,
    pub wheels: [Wheel; 3],
    /// Angle the main and tail wheels have rolled.
    pub rolled: f64,
    /// Sticks as the servos have them.
    pub servos: Sticks,

    pub velocity_in_air: V3,
    /// Load felt by the pilot, head to foot.
    pub g: f64,
    pub acceleration: V3,
    /// Height of the wheels above what is below.
    pub height: f64,
    pub touched: Option<Touch>,
    /// Seconds since its belly came into the water. It floats for [`FLOATS`], lower all the time.
    pub afloat: f64,
    pub broken: Option<Broken>,
    ticks: u64,
}

/// How long it stays up on water before it fills and rolls over. The real one has no floats and goes in
/// moments; this is long enough to understand what happened and lift off again. (invented)
pub const FLOATS: f64 = 9.0;
/// Coming down on water faster than this breaks it, m/s. (judgement)
const SPLASH: f64 = 6.0;
/// Where the hull holds water away: under the cabin's four corners, body axes.
const HULL: [V3; 4] = [v3(-1.0, -1.15, 3.4), v3(1.0, -1.15, 3.4), v3(-1.0, -1.15, -2.6), v3(1.0, -1.15, -2.6)];

/// The rotor needs smaller steps than a jet does.
const PARTS: usize = 2;

/// Lowest point of the wheels below the centre of gravity.
pub const STANDS: f64 = -LEGS[0].foot.y;

impl Helo {
    pub fn new(start: Start, wind: V3, day: Atmosphere) -> Helo {
        Self::of(&UTILITY, start, wind, day)
    }

    pub fn of(make: &'static Make, start: Start, wind: V3, day: Atmosphere) -> Helo {
        let mass = make.empty + make.crew + start.cargo + start.fuel;
        let density = day.at(start.pos.y).density;
        let mut rotor = Rotor::for_make(make, mass * G0, density);
        if start.parked {
            (rotor.inflow, rotor.thrust, rotor.cone) = (0.0, 0.0, 0.0);
        }
        Helo {
            day,
            pos: start.pos,
            vel: start.vel,
            att: Quat::from_heading_pitch_bank(start.heading, 0.0, 0.0),
            rates: V3::ZERO,
            cargo: start.cargo,
            fuel: start.fuel,
            engines: [true; 2],
            extra_drag: 0.0,
            rotor,
            tail_rotor: TailRotor::default(),
            power: if start.parked { 3e5 } else { 1.3e6 },
            available: 2.0 * make.engine,
            governor: 0.0,
            needed: if start.parked { 3e5 } else { 1.3e6 },
            tailplane: deg(tail::tailplane_target((start.vel - wind).length())),
            wheels: Default::default(),
            rolled: 0.0,
            // In the air it begins as every pilot would have it: most of the left pedal in at the hover and almost none at speed,
            // the stick forward as it goes fast. (judgement, from the trim in tests/helo/law.rs)
            servos: if start.parked { Sticks::default() } else { known(known_speed(start.vel.length())) },
            velocity_in_air: start.vel - wind,
            g: 1.0,
            acceleration: V3::ZERO,
            // Not known until the first tick, which works it out.
            height: if start.parked { 0.0 } else { 100.0 },
            touched: None,
            afloat: 0.0,
            broken: None,
            ticks: 0,
        }
    }

    pub fn mass(&self) -> f64 {
        self.rotor.make.empty + self.rotor.make.crew + self.cargo + self.fuel
    }
    pub fn air(&self) -> Air {
        self.day.at(self.pos.y)
    }
    pub fn tas(&self) -> f64 {
        self.velocity_in_air.length()
    }
    pub fn cas(&self) -> f64 {
        calibrated(self.tas(), &self.air())
    }
    /// Rotor speed as the pilot reads it, 1 for all of it.
    pub fn rotor_speed(&self) -> f64 {
        self.rotor.omega / self.rotor.make.omega
    }
    /// Torque as the pilot reads it, both engines together.
    pub fn torque(&self) -> f64 {
        self.power / self.rotor.make.full / self.rotor_speed().max(0.3)
    }
    /// The most torque the gearbox is cleared for at this speed.
    pub fn torque_limit(&self) -> f64 {
        lerp(power::SLOW_LIMIT, 1.0, smoothstep(self.cas(), 75.0 * guns_core::units::KT, 85.0 * guns_core::units::KT))
    }
    pub fn on_ground(&self) -> bool {
        self.wheels.iter().any(|w| w.load > 0.0)
    }
    /// All three wheels carry weight.
    pub fn standing(&self) -> bool {
        self.wheels.iter().all(|w| w.load > 500.0)
    }
    /// A place on the aircraft, given in body axes, in the world.
    pub fn place(&self, at: V3) -> V3 {
        self.pos + self.att.rotate(at)
    }
    /// And how that place moves.
    pub fn moves(&self, at: V3) -> V3 {
        self.vel + self.att.rotate(turning(self.rates, at))
    }

    /// One tick of 1/120 s. `wind` gives the moving air at a place and `pull` is a force on some point of
    /// the aircraft from outside, such as a load on its winch: body position, world force.
    pub fn step(&mut self, sticks: &Sticks, wind: impl Fn(V3) -> V3, below: &dyn Below, pull: Option<(V3, V3)>) {
        self.ticks += 1;
        self.touched = None;
        if self.broken.is_some() {
            self.wreck(below);
            return;
        }
        self.servo(sticks);
        let before = self.vel;
        for _ in 0..PARTS {
            self.part(&wind, below, pull, DT / PARTS as f64);
        }
        self.acceleration = (self.vel - before) * (1.0 / DT);
        self.g += ((self.acceleration + V3::UP * G0).dot(self.att.up()) / G0 - self.g) * lag(DT, 0.03);
        self.burn();
        self.look_for_damage(below);
    }

    /// Hydraulics take the sticks to the blades in a few hundredths of a second.
    fn servo(&mut self, s: &Sticks) {
        let f = |now: f64, to: f64, low: f64| approach(now, now + (to.clamp(low, 1.0) - now) * lag(DT, 0.03), 4.0 * DT);
        let old = self.servos;
        self.servos = Sticks {
            collective: f(old.collective, s.collective, 0.0),
            pitch: f(old.pitch, s.pitch, -1.0),
            roll: f(old.roll, s.roll, -1.0),
            yaw: f(old.yaw, s.yaw, -1.0),
            brakes: s.brakes.clamp(0.0, 1.0),
        };
        let target = tail::tailplane_target(calibrated(self.att.unrotate(self.velocity_in_air).z.max(0.0), &self.air()));
        self.tailplane = approach(self.tailplane, deg(target), deg(fins::RATE) * DT);
    }

    fn part(&mut self, wind: &impl Fn(V3) -> V3, below: &dyn Below, pull: Option<(V3, V3)>, dt: f64) {
        let air = self.air();
        let hub = self.place(main::HUB);
        // The rotor meets what is over its whole disc, not what one point of it meets.
        let felt = air::over_disc(wind, hub, self.att.right(), self.att.forward(), self.rotor.make.radius);
        self.velocity_in_air = self.vel - felt;
        let body_v = self.att.unrotate(self.velocity_in_air);
        let above = (hub.y - below.under(hub).height).max(1.0);

        // The mast leans forward of the body's own up.
        let (s, c) = sin_cos(main::LEAN);
        let to_mast = |v: V3| v3(v.x, v.y * c + v.z * s, v.z * c - v.y * s);
        let from_mast = |v: V3| v3(v.x, v.y * c - v.z * s, v.z * c + v.y * s);
        let hub_v = body_v + turning(self.rates, main::HUB);
        let meets = Meets {
            velocity: to_mast(hub_v),
            rates: v3(self.rates.x * c + self.rates.z * s, self.rates.y, self.rates.z * c - self.rates.x * s),
            density: air.density,
            sound: air.sound,
            above,
        };
        let mut load = self.rotor.step(&self.swash(), &meets, dt);
        self.shudder(&mut load);
        let mut force = from_mast(load.force);
        let m = load.moment;
        let mut moment = v3(m.x * c - m.z * s, m.y, m.z * c + m.x * s) + arm(main::HUB, force);

        // The rotor blows down on the body and tail, until the wake trails away behind them.
        let across = (meets.velocity.x * meets.velocity.x + meets.velocity.z * meets.velocity.z).sqrt();
        let back = across / (self.rotor.inflow.abs() + 1.0);
        let wash = from_mast(-V3::UP * self.rotor.inflow);
        let mut add = |at: V3, f: V3| {
            force += f;
            moment += arm(at, f);
        };

        let (f, turn) = tail::body(body_v - wash * (1.0 - 0.6 * smoothstep(back, 1.5, 6.0)), air.density, self.extra_drag + self.rotor.make.drag);
        add(body::AT, f);
        let there = |at: V3, share: f64| body_v + turning(self.rates, at) - wash * share;
        // The tailplane comes into the wake between about 15 and 30 knots, and lifts the nose.
        let bathed = 1.5 * smoothstep(back, 0.4, 1.0) * (1.0 - 0.55 * smoothstep(back, 2.0, 7.0));
        add(self.rotor.make.plane, tail::plane(there(self.rotor.make.plane, bathed), self.tailplane, air.density, self.rotor.make.plane_area));
        add(fins::FIN, tail::fin(there(fins::FIN, 0.0), air.density));
        let pedal = (-self.servos.yaw + tail_mix() * (self.servos.collective - 0.5) * 2.0).clamp(-1.0, 1.0);
        let push = self.tail_rotor.step(self.rotor.make, pedal, there(self.rotor.make.tail_hub, 0.0), air.density, self.rotor_speed(), dt);
        add(self.rotor.make.tail_hub, push);
        if let Some((at, f)) = pull {
            add(at, self.att.unrotate(f));
        }
        for i in 0..LEGS.len() {
            let at = LEGS[i].foot;
            let foot = Foot { at: self.place(at), velocity: self.moves(at), ahead: if i < 2 { self.att.forward() } else { self.castor() } };
            let under = below.under(foot.at);
            let was = self.wheels[i].load;
            let f = self.wheels[i].step(i, &foot, &under, self.servos.brakes, dt);
            if was == 0.0 && self.wheels[i].load > 0.0 {
                let slip = foot.velocity - under.velocity;
                let sink = -slip.dot(under.normal);
                if self.touched.is_none_or(|t| t.sink < sink) {
                    self.touched = Some(Touch { sink, drift: slip.reject(under.normal).length() });
                }
            }
            add(at, self.att.unrotate(f));
        }

        for at in HULL {
            let f = self.buoyed(at, below);
            add(at, self.att.unrotate(f));
        }

        moment += turn;

        self.engine(dt, air);
        self.vel += (self.att.rotate(force) * (1.0 / self.mass()) - V3::UP * G0) * dt;
        self.pos += self.vel * dt;
        self.turn(moment, dt);
        let ground = below.under(self.pos);
        self.rolled += (self.vel - ground.velocity).dot(self.att.forward()) * if self.on_ground() { dt } else { 0.0 };
    }

    /// Water pushes the hull up, less and less as it fills, and drags at it.
    fn buoyed(&self, at: V3, below: &dyn Below) -> V3 {
        let place = self.place(at);
        let under = below.under(place);
        let depth = under.height - place.y;
        if !under.wet || depth <= 0.0 {
            return V3::ZERO;
        }
        let corner = self.mass() / HULL.len() as f64;
        let slip = self.moves(at) - under.velocity;
        // It lies half a metre deep when it is dry inside, and at the sills when it is nearly full.
        let up = corner * G0 * depth.min(1.4) / (0.45 + 0.07 * self.afloat);
        let wetted = depth.min(1.0);
        V3::UP * (up - 2.6 * corner * wetted * slip.y) - slip.flat() * (1.1 * corner * wetted)
    }

    fn swash(&self) -> Swash {
        let s = &self.servos;
        let forward = deg(if s.pitch < 0.0 { -s.pitch * main::FORWARD.0 } else { -s.pitch * main::FORWARD.1 });
        let right = deg(s.roll * main::SIDEWAYS);
        let (sp, cp) = sin_cos(main::PHASE);
        Swash { collective: deg(lerp(main::COLLECTIVE.0, if self.rotor.make == &GUNSHIP { 30.0 } else { main::COLLECTIVE.1 }, s.collective)), forward: forward * cp + right * sp, right: right * cp - forward * sp }
    }

    /// A stalled blade or a rotor in its own wake shakes the whole aircraft.
    fn shudder(&self, load: &mut rotor::Load) {
        let t = self.ticks as f64;
        let (ring, stall) = (self.rotor.ring, smoothstep(self.rotor.stall, 0.08, 0.5));
        load.force.y *= 1.0 + 0.10 * ring * rotor::shake(t * 0.4, 0.0);
        load.moment.x += 9e3 * ring * rotor::shake(t * 0.3, 1.0) - 2.0e4 * stall * (1.0 + 0.4 * rotor::shake(t, 3.0));
        load.moment.y += 1.4e4 * ring * rotor::shake(t * 0.3, 2.0) + 4.5e4 * stall * (1.0 + 0.4 * rotor::shake(t, 4.0));
    }

    /// The tail wheel swings to follow when moving slowly. For a landing at speed it is locked, as crews do.
    fn castor(&self) -> V3 {
        let v = self.moves(LEGS[2].foot);
        let ahead = self.att.forward();
        let slow = v.reject(self.att.up());
        if (0.3..8.0).contains(&slow.length()) { if slow.dot(ahead) >= 0.0 { slow.unit() } else { -slow.unit() } } else { ahead }
    }

    /// The governor holds the rotor's speed for as long as the engines can.
    fn engine(&mut self, dt: f64, air: Air) {
        let omega = self.rotor.omega;
        let working = self.engines.iter().filter(|e| **e).count() as f64 * f64::from(u8::from(self.fuel > 0.0));
        // Thin or hot air feeds an engine less: surrogate, near the published hover ceilings.
        self.available = working * self.rotor.make.engine * (air.pressure / 101_325.0) * (1.0 - 0.0065 * (air.temperature - 288.15));
        let turning = self.rotor.torque * omega + self.tail_rotor.power.max(0.0);
        let needed = turning.max(0.0) / power::GEARS + power::EXTRAS * f64::from(u8::from(omega > 5.0));
        self.needed += (needed - self.needed) * lag(dt, 0.12);
        let slow = 1.0 - omega / self.rotor.make.omega;
        self.governor = (self.governor + slow * 6e6 * dt).clamp(-4e5, 4e5);
        let asked = (self.needed + self.governor + slow * 1.2e7).clamp(0.0, self.available);
        let tau = if asked > self.power { 0.28 } else { 0.22 };
        self.power += (asked - self.power) * lag(dt, tau);
        if working == 0.0 {
            self.power -= self.power * lag(dt, 0.15);
        }
        let through = (self.power - power::EXTRAS).max(0.0) * power::GEARS - turning;
        // Gears and pumps slow it once it is off the engines and standing still.
        self.rotor.omega = (omega + through / (omega.max(3.0) * self.rotor.make.spin_inertia) * dt - 0.02 * dt).max(0.0);
    }

    fn turn(&mut self, m: V3, dt: f64) {
        let size = self.mass() / self.rotor.make.reference;
        let [ix, iy, iz, ixz] = self.rotor.make.inertia.map(|i| i * size);
        let V3 { x: p, y: q, z: r } = self.rates;
        let l = m.x + (iy - iz) * q * r + ixz * p * q;
        let n = m.z + (ix - iy) * p * q - ixz * q * r;
        let det = ix * iz - ixz * ixz;
        self.rates += v3((iz * l + ixz * n) / det, (m.y + (iz - ix) * p * r + ixz * (r * r - p * p)) / iy, (ix * n + ixz * l) / det) * dt;
        let about = v3(-self.rates.y, self.rates.z, -self.rates.x);
        let spin = Quat::new(0.0, about.x, about.y, about.z);
        self.att = self.att.plus((self.att * spin).scale(0.5 * dt)).normalized();
    }

    fn burn(&mut self) {
        let working = self.engines.iter().filter(|e| **e).count() as f64 * 0.5;
        self.fuel = (self.fuel - (power::IDLE_FLOW * working + power::FLOW * self.power) * DT).max(0.0);
    }

    fn look_for_damage(&mut self, below: &dyn Below) {
        let under = below.under(self.pos);
        self.height = (LEGS.iter().map(|l| self.place(l.foot)).map(|p| p.y - below.under(p).height)).fold(f64::MAX, f64::min);
        // Twice the cleared sink rate bends the legs; the crash legs' own limit is about 11 m/s.
        if self.touched.is_some_and(|t| t.sink > 2.0 * hardest_landing(self.mass()).max(1.9)) {
            self.broken = Some(Broken::Landing);
        }
        let in_water = HULL.iter().any(|h| { let p = self.place(*h); let u = below.under(p); u.wet && p.y < u.height });
        if in_water && self.afloat == 0.0 && under.velocity.y - self.vel.y > SPLASH {
            self.broken = Some(Broken::Water);
        }
        self.afloat = if in_water { self.afloat + DT } else { 0.0 };
        if self.afloat > FLOATS {
            self.broken = Some(Broken::Water);
        }
        const NOSE: [V3; 4] = [v3(0.0, -1.2, 5.0), v3(0.0, -1.3, 0.0), v3(0.0, -0.2, -9.0), v3(0.0, 1.2, 1.5)];
        for (i, p) in NOSE.iter().enumerate() {
            let at = self.place(*p);
            let under = below.under(at);
            // The belly may lie in water; the tail and the roof may not.
            if at.y < under.height && (!under.wet || i >= 2) {
                self.broken.get_or_insert(if under.wet { Broken::Water } else { Broken::Body });
            }
        }
        if self.height < 25.0 && self.rotor_speed() > 0.2 {
            let hub = self.place(main::HUB);
            for k in 0..8 {
                let (s, c) = sin_cos(k as f64 * core::f64::consts::FRAC_PI_4);
                let tip = hub + self.att.rotate(v3(s, self.rotor.cone + self.rotor.left * s - self.rotor.forward * c, c)) * self.rotor.make.radius;
                if tip.y < below.under(tip).height {
                    self.broken.get_or_insert(Broken::Rotor);
                }
            }
        }
        if !self.pos.is_finite() || !self.rates.is_finite() {
            self.broken = Some(Broken::Body);
        }
    }

    /// Lies where it fell.
    fn wreck(&mut self, below: &dyn Below) {
        let under = below.under(self.pos);
        self.rotor.omega -= self.rotor.omega * lag(DT, 0.5);
        self.power = 0.0;
        self.rates *= 1.0 - lag(DT, 0.2);
        self.vel = (self.vel - under.velocity) * (1.0 - lag(DT, 0.25)) + under.velocity;
        self.vel.y -= G0 * DT;
        self.pos += self.vel * DT;
        let rest = under.height + if under.wet { -3.5 } else { 1.3 };
        if under.wet && self.pos.y < under.height + 0.8 {
            // It goes down slowly.
            self.vel.y = self.vel.y.max(-0.9);
        }
        if self.pos.y < rest {
            self.pos.y = rest;
            self.vel.y = under.velocity.y;
        }
    }
}

fn known_speed(metres: f64) -> f64 {
    metres / KT
}

/// Where a pilot who knows the aircraft has the controls to begin with, at a speed in knots: most of the left pedal in at the
/// hover and almost none going fast, the stick forward as it goes fast. A first guess, from what is trimmed in `tests/helo/law.rs`.
fn known(knots: f64) -> Sticks {
    let (lift, speed) = (smoothstep(knots, 0.0, 60.0), smoothstep(knots, 10.0, 140.0));
    Sticks { collective: lerp(lerp(0.51, 0.33, lift), 0.59, speed), pitch: lerp(-0.04, -0.43, speed), roll: -0.14, yaw: lerp(-0.67, -0.08, smoothstep(knots, 0.0, 140.0)), brakes: 0.0 }
}

const fn tail_mix() -> f64 {
    data::tail::FROM_COLLECTIVE
}

/// Moment about the centre of gravity of a force at a place, both in body axes: roll right, pitch up and
/// yaw right.
fn arm(at: V3, f: V3) -> V3 {
    v3(at.y * f.x - at.x * f.y, at.z * f.y - at.y * f.z, at.z * f.x - at.x * f.z)
}

/// How a place on the body moves because the body turns.
fn turning(rates: V3, at: V3) -> V3 {
    v3(-rates.y, rates.z, -rates.x).cross(at)
}
