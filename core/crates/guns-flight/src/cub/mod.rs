//! How a small, slow, high-wing aeroplane with a tail wheel flies.
//!
//! The wing is four strips a side, and the tail and fin one each. Every one meets its own air: what the aeroplane's
//! turning adds, and what the propeller blows. So a wing drops because it has met more air than it can turn, the ailerons
//! drag the nose the wrong way, the rudder works with power on before there is any speed, and full power swings it left,
//! without any of those being written down anywhere. `data.rs` says what the numbers are and are not, and `tests/cub.rs`
//! sets the result against the published figures.

mod arm;
pub mod data;
mod wheels;

pub use arm::Arm;
pub use wheels::{Surface, Wheel, bumps};

use crate::air::{Air, Atmosphere};
use crate::trainer::data::table;
use data::*;
use guns_core::math::{G0, PI, approach, asin, atan2, lag, sin, sin_cos, smoothstep, sq};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3, v3};
use wheels::Foot;

/// What the pilot does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// Stick back and right, right pedal: -1..1.
    pub pull: f64,
    pub roll: f64,
    pub yaw: f64,
    /// 0 idle .. 1.
    pub throttle: f64,
    /// 0 up, 0.5 half, 1 full.
    pub flaps: f64,
    /// Left and right, 0..1.
    pub brakes: [f64; 2],
    pub door: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pos: V3,
    pub heading: f64,
    /// Through the air, m/s. 0 stands on its wheels.
    pub speed: f64,
    /// How steeply it goes up, radians.
    pub climb: f64,
    pub flaps: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Came down harder than its legs can take.
    Legs,
    /// The propeller has dug in: it is on its nose.
    Nose,
    Wing,
    Water,
}

/// How it touched.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub sink: f64,
    pub at: V3,
    /// 0 left, 1 right, 2 tail.
    pub wheel: usize,
}

/// Where the surfaces are, -1..1 of their travel, and 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surfaces {
    pub elevator: f64,
    pub ailerons: f64,
    pub rudder: f64,
    pub flaps: f64,
    pub door: f64,
}

#[derive(Clone, Debug)]
pub struct Cub {
    pub day: Atmosphere,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
    pub mass: f64,
    /// Propeller, rad/s, and how far round it is.
    pub spin: f64,
    pub turned: f64,
    pub throttle: f64,
    pub surfaces: Surfaces,
    /// Where the stabiliser is set, as elevator, -1..1.
    pub trim: f64,
    pub wheels: [Wheel; 3],
    pub velocity_in_air: V3,
    pub acceleration: V3,
    pub g: f64,
    pub thrust: f64,
    /// How much of the wing has stopped lifting as it should, 0..1, left and right.
    pub stalled: [f64; 2],
    pub touched: Option<Touch>,
    pub broken: Option<Broken>,
}

const PARTS: usize = 4;
/// Height of the middle over the ground on all three wheels, and how far up the nose is then, radians.
pub fn stands() -> (f64, f64) {
    let (main, tail) = (LEGS[0].foot, LEGS[2].foot);
    let nose = atan2(tail.y - main.y, main.z - tail.z);
    // How far each leg gives under its share.
    let give = 0.5 * GROSS_KG * G0 * 0.9 / LEGS[0].spring;
    let (s, c) = sin_cos(nose);
    (-(main.y * c + main.z * s) - give, nose)
}

/// What the air does, body axes, about the middle.
#[derive(Clone, Copy, Default)]
struct Flow {
    force: V3,
    moment: V3,
    stalled: [f64; 2],
}

impl Flow {
    fn add(&mut self, at: V3, force: V3) {
        self.force += force;
        self.moment += arm(at, force);
    }
}

impl Cub {
    pub fn new(start: Start, wind: V3, day: Atmosphere) -> Cub {
        let standing = start.speed < 1.0;
        let mut c = Cub {
            day,
            pos: start.pos,
            vel: V3::from_heading(start.heading, start.climb) * start.speed + if standing { V3::ZERO } else { wind },
            att: Quat::from_heading_pitch_bank(start.heading, if standing { stands().1 } else { start.climb }, 0.0),
            rates: V3::ZERO,
            mass: GROSS_KG,
            spin: 75.0,
            turned: 0.0,
            throttle: 0.0,
            surfaces: Surfaces { flaps: start.flaps, ..Default::default() },
            trim: 0.0,
            wheels: Default::default(),
            velocity_in_air: V3::ZERO,
            acceleration: V3::ZERO,
            g: 1.0,
            thrust: 0.0,
            stalled: [0.0; 2],
            touched: None,
            broken: None,
        };
        if standing {
            c.pos.y += stands().0;
        } else {
            c.settle(start);
        }
        c
    }

    /// Find the angle, trim and power that hold this path.
    fn settle(&mut self, start: Start) {
        let (air, weight) = (self.air(), self.mass * G0);
        let path = V3::from_heading(0.0, start.climb) * start.speed;
        let mut nose = start.climb + deg(3.0);
        for _ in 0..12 {
            let at = |nose: f64| Quat::from_heading_pitch_bank(0.0, nose, 0.0);
            // Power for the drag, then the angle for the lift, then the tail for the moment.
            let v = at(nose).unrotate(path);
            let along = at(nose).unrotate(path.unit());
            let bare = |c: &Cub| c.flow(v, start.speed, &air, 0.0, 99.0).force.dot(along);
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..24 {
                self.throttle = 0.5 * (low + high);
                for _ in 0..80 {
                    self.turn_the_propeller(v.z, &air, 0.02);
                }
                let push = self.thrust * along.z;
                if bare(self) + push < weight * sin(start.climb) { low = self.throttle } else { high = self.throttle }
            }
            let up = |c: &Cub, n: f64| {
                let a = at(n);
                a.rotate(c.flow(a.unrotate(path), start.speed, &air, c.thrust, 99.0).force + v3(0.0, 0.0, c.thrust)).y
            };
            let (mut low, mut high) = (start.climb - deg(8.0), start.climb + deg(15.0));
            for _ in 0..24 {
                nose = 0.5 * (low + high);
                if up(self, nose) < weight { low = nose } else { high = nose }
            }
            let v = at(nose).unrotate(path);
            let (mut low, mut high) = (-1.0, 1.0);
            for _ in 0..24 {
                self.trim = 0.5 * (low + high);
                if self.flow(v, start.speed, &air, self.thrust, 99.0).moment.y + arm(prop::AT, v3(0.0, 0.0, self.thrust)).y < 0.0 { low = self.trim } else { high = self.trim }
            }
        }
        self.att = Quat::from_heading_pitch_bank(start.heading, nose, 0.0);
        self.velocity_in_air = V3::from_heading(start.heading, start.climb) * start.speed;
    }

    pub fn air(&self) -> Air {
        self.day.at(self.pos.y)
    }
    pub fn tas(&self) -> f64 {
        self.velocity_in_air.length()
    }
    pub fn alpha(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        atan2(-v.y, v.z)
    }
    pub fn beta(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        asin((v.x / v.length().max(1.0)).clamp(-1.0, 1.0))
    }
    pub fn on_ground(&self) -> bool {
        self.wheels.iter().any(|w| w.squash > 0.0)
    }
    pub fn place(&self, at: V3) -> V3 {
        self.pos + self.att.rotate(at)
    }
    fn moves(&self, at: V3) -> V3 {
        self.vel + self.att.rotate(turning(self.rates, at))
    }
    /// Turns a minute.
    pub fn rpm(&self) -> f64 {
        self.spin * 60.0 / (2.0 * PI)
    }

    /// One tick of 1/120 s.
    pub fn step(&mut self, h: &Hands, wind: impl Fn(V3) -> V3, below: &dyn Fn(V3) -> Surface) {
        self.touched = None;
        let before = self.vel;
        let s = &mut self.surfaces;
        s.elevator = approach(s.elevator, h.pull.clamp(-1.0, 1.0), DT / HAND);
        s.ailerons = approach(s.ailerons, h.roll.clamp(-1.0, 1.0), DT / HAND);
        s.rudder = approach(s.rudder, h.yaw.clamp(-1.0, 1.0), DT / HAND);
        s.flaps = approach(s.flaps, h.flaps.clamp(0.0, 1.0), DT / FLAPS);
        s.door = approach(s.door, f64::from(u8::from(h.door)), DT / 0.7);
        let lever = if matches!(self.broken, Some(Broken::Nose | Broken::Water)) { 0.0 } else { h.throttle.clamp(0.0, 1.0) };
        self.throttle = approach(self.throttle, lever, DT / THROTTLE);
        let ground = below(self.pos).under.height;
        for _ in 0..PARTS {
            self.part(h, &wind, below, ground, DT / PARTS as f64);
        }
        self.acceleration = (self.vel - before) * (1.0 / DT);
        self.g += ((self.acceleration + V3::UP * G0).dot(self.att.up()) / G0 - self.g) * lag(DT, 0.04);
        self.look_for_damage(below);
    }

    /// The engine turns the propeller, and that pushes. `ahead` is how fast it goes into the air, m/s.
    fn turn_the_propeller(&mut self, ahead: f64, air: &Air, dt: f64) -> f64 {
        let turns = (self.spin / (2.0 * PI)).max(3.0);
        let advance = ahead.max(0.0) / (turns * prop::ACROSS);
        let size = air.density * turns * turns * sq(sq(prop::ACROSS));
        self.thrust = table(&prop::THRUST, advance) * size;
        let taken = table(&prop::POWER, advance) * size * prop::ACROSS / (2.0 * PI);
        let stopped = matches!(self.broken, Some(Broken::Nose | Broken::Water));
        // It idles at about 700.
        let mixture = if stopped { 0.0 } else { 0.13 + 0.97 * self.throttle };
        let given = prop::TORQUE * (air.density / 1.225) * mixture - prop::TORQUE * prop::FRICTION * (self.spin / prop::FULL).min(1.5);
        self.spin = (self.spin + (given - taken) / prop::INERTIA * dt).max(if stopped { 0.0 } else { 45.0 });
        if stopped {
            self.spin = 0.0;
            self.thrust = 0.0;
        }
        taken
    }

    fn part(&mut self, h: &Hands, wind: &impl Fn(V3) -> V3, below: &dyn Fn(V3) -> Surface, ground: f64, dt: f64) {
        let air = self.air();
        self.velocity_in_air = self.vel - wind(self.pos);
        let v = self.att.unrotate(self.velocity_in_air);
        let taken = self.turn_the_propeller(v.z, &air, dt);
        self.turned = (self.turned + self.spin * dt) % (2.0 * PI);
        let high = self.pos.y + wing::UP - ground;
        let mut f = self.flow(v, v.length(), &air, self.thrust, high);
        self.stalled = f.stalled;
        // The push moves across to the blade that meets the air harder, which is the right one with the nose up.
        let up = (-v.y).max(-10.0);
        let across = 0.22 * prop::ACROSS * up / (v.length() + 25.0);
        f.add(prop::AT + v3(across, 0.0, 0.0), v3(0.0, 0.0, self.thrust));
        f.moment.x -= taken;
        // It is a top as well: a nose that goes down swings left.
        let held = prop::INERTIA * self.spin;
        f.moment.z += held * self.rates.y;
        f.moment.y -= held * self.rates.z;

        for i in 0..LEGS.len() {
            let leg = &LEGS[i];
            let (at, moves) = (self.place(leg.foot), self.moves(leg.foot));
            let foot = Foot { at, moves, ahead: self.att.forward(), steer: (i == 2).then_some(self.surfaces.rudder), brake: if i < 2 { h.brakes[i].clamp(0.0, 1.0) } else { 0.0 } };
            let (push, touch) = self.wheels[i].step(leg, &foot, &below(at), dt);
            if let Some(sink) = touch && self.touched.is_none_or(|t| t.sink < sink) {
                self.touched = Some(Touch { sink, at, wheel: i });
            }
            f.add(leg.foot + v3(0.0, self.wheels[i].squash, 0.0), self.att.unrotate(push));
        }
        self.vel += (self.att.rotate(f.force) * (1.0 / self.mass) - V3::UP * G0) * dt;
        self.pos += self.vel * dt;
        self.turn(f.moment, dt);
    }

    /// `v` is the way through the air in body axes, and `high` how far the wing is above the ground, metres.
    fn flow(&self, v: V3, speed: f64, air: &Air, thrust: f64, high: f64) -> Flow {
        let mut f = Flow::default();
        let half = 0.5 * air.density;
        let s = &self.surfaces;
        // What the propeller adds to the air behind it, which has all come by the time it is at the tail.
        let disc = 0.25 * PI * sq(prop::ACROSS);
        let through = v.z.max(0.0);
        let blown = (sq(through) + 2.0 * thrust.max(0.0) / (air.density * disc)).sqrt() - through;
        // Close to the ground the air under the wing has nowhere to go.
        let near = 1.0 - smoothstep(high / SPAN, 0.05, 0.9);
        let induced = wing::INDUCED * (1.0 - 0.18 * near);

        let mut angle_of_wing = 0.0;
        for (w, side) in [-1.0, 1.0].into_iter().enumerate() {
            for strip in &STRIPS {
                let at = v3(side * strip.out, wing::UP, wing::AHEAD);
                let mut u = v + turning(self.rates, at);
                u.z += strip.blown * 0.8 * blown;
                let area = AREA / 8.0;
                let flat = sq(u.y) + sq(u.z);
                let a = atan2(-u.y, u.z);
                let flap = s.flaps * strip.flap;
                let turned = a + wing::SET - wing::NO_LIFT + side * wing::DIHEDRAL * (u.x / u.z.abs().max(5.0)).clamp(-1.0, 1.0);
                let aileron = -side * s.ailerons * strip.aileron * wing::AILERON;
                let aileron = if aileron > 0.0 { wing::DOWN * aileron } else { aileron };
                let most = wing::MOST + wing::FLAP_MOST * flap;
                let (lift, lost) = lifts(turned + aileron, wing::FLAP_LIFT * flap, most);
                let lift = lift * (1.0 + 0.10 * near);
                let drag = wing::DRAG + induced * lift * lift + wing::FLAP_DRAG * flap + lost * 1.15 * sq(sin(a)) + 0.03 * lost;
                let q = half * flat * area;
                let (sa, ca) = sin_cos(a);
                f.add(at, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);
                f.moment.y += (wing::PITCH + wing::FLAP_PITCH * flap - 0.12 * lost * smoothstep(a, 0.0, 0.5)) * q * CHORD;
                f.stalled[w] += 0.25 * lost;
                angle_of_wing += turned / 8.0;
            }
        }

        // The tail sits in what the wing and the propeller leave behind them.
        let clean = 1.0 - 0.35 * (f.stalled[0] + f.stalled[1]) * 0.5;
        let mut u = v + turning(self.rates, tail::AT);
        u.z += tail::BLOWN * blown;
        let down = tail::DOWNWASH * angle_of_wing.clamp(-0.3, 0.4) * (1.0 - 0.5 * near) * smoothstep(speed, 2.0, 8.0) + tail::FLAP_DOWNWASH * s.flaps;
        let e = (s.elevator + self.trim).clamp(-1.0, 1.0);
        let turned = if e > 0.0 { e * tail::TRAVEL.0 } else { e * tail::TRAVEL.1 };
        let a = atan2(-u.y, u.z);
        let (lift, lost) = plate(a - down - tail::ELEVATOR * turned, tail::SLOPE, 1.25);
        let q = half * (sq(u.y) + sq(u.z)) * tail::AREA * clean;
        let (sa, ca) = sin_cos(a);
        let drag = 0.010 + 0.10 * lift * lift + lost * sq(sin(a));
        f.add(tail::AT, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);

        let mut u = v + turning(self.rates, fin::AT);
        u.z += fin::BLOWN * blown;
        // Wash that turns with the propeller beats on the left of the fin.
        u.x -= fin::SWIRL * blown;
        let b = atan2(u.x, u.z);
        let (lift, lost) = plate(b + fin::RUDDER * fin::TRAVEL * s.rudder, fin::SLOPE, 1.1);
        let q = half * (sq(u.x) + sq(u.z)) * fin::AREA;
        f.add(fin::AT, v3(-lift, 0.0, -(0.010 + 0.12 * lift * lift + lost * sq(sin(b)))) * q);

        // Struts, legs and tyres; the side of the body, a little ahead of the middle; and the belly.
        let drag = BODY_DRAG + DOOR_DRAG * s.door;
        f.add(v3(DOOR_DRAG * s.door, -0.25, 0.0), v3(0.0, 0.0, -half * drag * v.z * v.z.abs()));
        f.add(v3(0.0, -0.1, 0.10), v3(-half * BODY_SIDE * v.x * v.length() * 0.9, -half * 2.6 * v.y * v.y.abs(), 0.0));
        f
    }

    fn turn(&mut self, m: V3, dt: f64) {
        let V3 { x: p, y: q, z: r } = self.rates;
        self.rates += v3((m.x + (IYY - IZZ) * q * r) / IXX, (m.y + (IZZ - IXX) * p * r) / IYY, (m.z + (IXX - IYY) * p * q) / IZZ) * dt;
        let about = v3(-self.rates.y, self.rates.z, -self.rates.x);
        let spin = Quat::new(0.0, about.x, about.y, about.z);
        self.att = self.att.plus((self.att * spin).scale(0.5 * dt)).normalized();
    }

    fn look_for_damage(&mut self, below: &dyn Fn(V3) -> Surface) {
        if self.touched.is_some_and(|t| t.wheel < 2 && t.sink > BREAKS) {
            self.broken.get_or_insert(Broken::Legs);
        }
        let r = 0.5 * prop::ACROSS;
        // The propeller's lowest point, the wing tips, and the belly.
        let edges = [(v3(0.0, -r, 2.0), Broken::Nose), (v3(-5.3, 0.62, 0.0), Broken::Wing), (v3(5.3, 0.62, 0.0), Broken::Wing), (v3(0.0, -0.62, 0.6), Broken::Legs)];
        for (p, how) in edges {
            let at = self.place(p);
            let under = below(at).under;
            if at.y < under.height {
                self.broken.get_or_insert(if under.wet { Broken::Water } else { how });
                // It lies on what it has hit.
                self.pos.y += 0.5 * (under.height - at.y);
                self.vel *= 1.0 - lag(DT, 0.35);
                self.rates *= 1.0 - lag(DT, 0.12);
            }
        }
        if LEGS[..2].iter().any(|l| {
            let at = self.place(l.foot);
            let under = below(at).under;
            under.wet && at.y < under.height - 0.45
        }) {
            self.broken.get_or_insert(Broken::Water);
            self.vel *= 1.0 - lag(DT, 0.5);
            self.vel.y = self.vel.y.max(-0.3);
            self.rates *= 1.0 - lag(DT, 0.2);
        }
        if !self.pos.is_finite() || !self.rates.is_finite() {
            self.broken = Some(Broken::Legs);
        }
    }
}

/// Lift of a thick wing at an angle above that of no lift, and how much of it has let go, 0..1. Its top is round and
/// what comes after is a slope and not a cliff.
fn lifts(angle: f64, more: f64, most: f64) -> (f64, f64) {
    let straight = wing::SLOPE * angle + more;
    // The angle at which it would be at its top if it went up straight, and a little further.
    let top = (most - more) / wing::SLOPE + deg(1.5);
    let lost = smoothstep(angle, top - deg(1.0), top + deg(9.0)) + smoothstep(-angle, deg(9.0), deg(18.0));
    let flat = 1.15 * sin(2.0 * (angle + wing::NO_LIFT));
    let round = if straight > 0.0 { most * soft(straight / most) } else { -soft(-straight) };
    (round + (flat - round) * lost, lost)
}

/// Straight at first, and 1 at the end of a round shoulder.
fn soft(x: f64) -> f64 {
    let from = 0.80;
    if x < from { x } else { from + (1.0 - from) * (1.0 - guns_core::math::exp(-(x - from) / (1.0 - from))) }
}

/// A thin tail the same way.
fn plate(angle: f64, slope: f64, most: f64) -> (f64, f64) {
    let top = most / slope;
    let lost = smoothstep(angle.abs(), top, top + deg(10.0));
    let straight = (slope * angle).clamp(-most, most);
    (straight + (1.1 * sin(2.0 * angle) - straight) * lost, lost)
}

/// Moment about the middle of a force at a place, both in body axes: roll right, pitch up and yaw right.
fn arm(at: V3, f: V3) -> V3 {
    v3(at.y * f.x - at.x * f.y, at.z * f.y - at.y * f.z, at.z * f.x - at.x * f.z)
}

/// How a place on the body moves because the body turns.
fn turning(rates: V3, at: V3) -> V3 {
    v3(-rates.y, rates.z, -rates.x).cross(at)
}

/// Bank that a level turn of this radius needs, for whoever flies circles.
pub fn bank_for(speed: f64, radius: f64) -> f64 {
    let x = speed * speed / (G0 * radius);
    asin(x / (1.0 + x * x).sqrt())
}
