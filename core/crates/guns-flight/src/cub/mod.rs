//! How a small, slow, high-wing aeroplane with a tail wheel flies.
//!
//! The wing is four strips a side, and the tail and fin one each. Every one meets its own air: what the aeroplane's
//! turning adds, and what the propeller blows. So a wing drops because it has met more air than it can turn, the ailerons
//! drag the nose the wrong way, the rudder works with power on before there is any speed, and full power swings it left,
//! without any of those being written down anywhere. `data.rs` says what the numbers are and are not, and `tests/cub.rs`
//! sets the result against the published figures.

mod arm;
pub mod data;
pub mod racer;
mod wheels;

pub use arm::Arm;
pub use racer::{CubKind, PropMode, Specs};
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
    pub kind: CubKind,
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
    /// Where the stabiliser and rudder tab are set, as elevator and rudder, -1..1.
    pub trim: f64,
    pub rudder_trim: f64,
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
        Cub::of(CubKind::Bush, start, wind, day)
    }

    /// The stripped, uprated racing conversion for the pylon air race.
    pub fn racer(start: Start, wind: V3, day: Atmosphere) -> Cub {
        Cub::of(CubKind::Racer, start, wind, day)
    }

    pub fn of(kind: CubKind, start: Start, wind: V3, day: Atmosphere) -> Cub {
        let standing = start.speed < 1.0;
        let specs = Specs::of(kind);
        let mut c = Cub {
            kind,
            day,
            pos: start.pos,
            vel: V3::from_heading(start.heading, start.climb) * start.speed + if standing { V3::ZERO } else { wind },
            att: Quat::from_heading_pitch_bank(start.heading, if standing { stands().1 } else { start.climb }, 0.0),
            rates: V3::ZERO,
            mass: specs.mass,
            spin: 75.0,
            turned: 0.0,
            throttle: 0.0,
            surfaces: Surfaces { flaps: start.flaps, ..Default::default() },
            trim: 0.0,
            rudder_trim: 0.0,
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

    pub fn specs(&self) -> &'static Specs {
        Specs::of(self.kind)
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
            let sp = self.specs();
            let (mut low, mut high) = (-1.0, 1.0);
            for _ in 0..24 {
                self.trim = 0.5 * (low + high);
                if self.flow(v, start.speed, &air, self.thrust, 99.0).moment.y + arm(sp.prop_at, v3(0.0, 0.0, self.thrust)).y < 0.0 { low = self.trim } else { high = self.trim }
            }
            let (mut low, mut high) = (-1.0, 1.0);
            for _ in 0..24 {
                self.rudder_trim = 0.5 * (low + high);
                if self.flow(v, start.speed, &air, self.thrust, 99.0).moment.z < 0.0 { low = self.rudder_trim } else { high = self.rudder_trim }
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
        let sp = self.specs();
        let s = &mut self.surfaces;
        s.elevator = approach(s.elevator, h.pull.clamp(-1.0, 1.0), DT / sp.hand);
        s.ailerons = approach(s.ailerons, h.roll.clamp(-1.0, 1.0), DT / sp.hand);
        s.rudder = approach(s.rudder, h.yaw.clamp(-1.0, 1.0), DT / sp.hand);
        s.flaps = approach(s.flaps, h.flaps.clamp(0.0, 1.0), DT / FLAPS);
        s.door = approach(s.door, f64::from(u8::from(h.door)), DT / 0.7);
        let lever = if matches!(self.broken, Some(Broken::Nose | Broken::Water)) { 0.0 } else { h.throttle.clamp(0.0, 1.0) };
        self.throttle = approach(self.throttle, lever, DT / sp.throttle_lag);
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
        let sp = self.specs();
        let stopped = matches!(self.broken, Some(Broken::Nose | Broken::Water));
        match sp.prop_mode {
            PropMode::Fixed { thrust, power } => {
                let turns = (self.spin / (2.0 * PI)).max(3.0);
                let advance = ahead.max(0.0) / (turns * sp.prop_across);
                let size = air.density * turns * turns * sq(sq(sp.prop_across));
                self.thrust = table(thrust, advance) * size;
                let taken = table(power, advance) * size * sp.prop_across / (2.0 * PI);
                // It idles at about 700.
                let mixture = if stopped { 0.0 } else { 0.13 + 0.97 * self.throttle };
                let given = sp.prop_torque * (air.density / 1.225) * mixture - sp.prop_torque * prop::FRICTION * (self.spin / sp.prop_full).min(1.5);
                self.spin = (self.spin + (given - taken) / sp.prop_inertia * dt).max(if stopped { 0.0 } else { 45.0 });
                if stopped {
                    self.spin = 0.0;
                    self.thrust = 0.0;
                }
                taken
            }
            PropMode::ConstantSpeed { rated_power, blade_eff, idle_spin } => {
                if stopped {
                    self.spin = 0.0;
                    self.thrust = 0.0;
                    return 0.0;
                }
                // Governor holds rated RPM above ~25% throttle and tapers smoothly toward idle at closed throttle.
                let target_spin = idle_spin + (sp.prop_full - idle_spin) * smoothstep(self.throttle, 0.0, 0.30);
                self.spin += (target_spin - self.spin) * lag(dt, 0.14);
                // Naturally aspirated piston altitude lapse (Gagg-Farrar: 1.0 at sea level, drops with density).
                let sigma = air.density / 1.225;
                let lapse = ((sigma - 0.12) / 0.88).max(0.0);
                let power_frac = 0.03 + 0.97 * self.throttle;
                let shaft_power = rated_power * lapse * power_frac;
                let turns = (self.spin / (2.0 * PI)).max(3.0);
                let v_in = ahead.max(0.0);
                let advance = v_in / (turns * sp.prop_across);
                let eff_power = shaft_power * table(blade_eff, advance);
                let disc = 0.25 * PI * sq(sp.prop_across);
                let rho_a = air.density * disc;
                // Solve actuator-disc momentum equation: 0.5 * T * (V + sqrt(V^2 + 2*T/(rho*A))) = eff_power.
                let mut t = eff_power / (v_in + 10.0);
                for _ in 0..6 {
                    let s = (v_in * v_in + 2.0 * t.max(0.0) / rho_a).sqrt().max(0.1);
                    let f = 0.5 * t * (v_in + s) - eff_power;
                    let df = 0.5 * (v_in + s) + 0.5 * t / (rho_a * s);
                    t = (t - f / df).max(0.0);
                }
                // Fine-pitch windmilling drag when throttle is pulled back to idle at speed.
                let idle_share = ((0.25 - self.throttle) / 0.25).clamp(0.0, 1.0);
                let windmill = 0.5 * air.density * v_in * v_in * disc * 0.045 * idle_share * idle_share * smoothstep(v_in, 25.0, 55.0);
                self.thrust = t - windmill;
                shaft_power / self.spin.max(10.0)
            }
        }
    }

    fn part(&mut self, h: &Hands, wind: &impl Fn(V3) -> V3, below: &dyn Fn(V3) -> Surface, ground: f64, dt: f64) {
        let air = self.air();
        let sp = self.specs();
        self.velocity_in_air = self.vel - wind(self.pos);
        let v = self.att.unrotate(self.velocity_in_air);
        let taken = self.turn_the_propeller(v.z, &air, dt);
        self.turned = (self.turned + self.spin * dt) % (2.0 * PI);
        let high = self.pos.y + sp.wing_up - ground;
        let mut f = self.flow(v, v.length(), &air, self.thrust, high);
        self.stalled = f.stalled;
        // The push moves across to the blade that meets the air harder, which is the right one with the nose up.
        let up = (-v.y).max(-10.0);
        let across = 0.22 * sp.prop_across * up / (v.length() + 25.0);
        f.add(sp.prop_at + v3(across, 0.0, 0.0), v3(0.0, 0.0, self.thrust));
        f.moment.x -= taken;
        // It is a top as well: a nose that goes down swings left.
        let held = sp.prop_inertia * self.spin;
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
        let (s, sp) = (&self.surfaces, self.specs());
        // What the propeller adds to the air behind it, which has all come by the time it is at the tail.
        let disc = 0.25 * PI * sq(sp.prop_across);
        let through = v.z.max(0.0);
        let blown = (sq(through) + 2.0 * thrust.max(0.0) / (air.density * disc)).sqrt() - through;
        // Close to the ground the air under the wing has nowhere to go.
        let near = 1.0 - smoothstep(high / sp.span, 0.05, 0.9);
        let induced = sp.wing_induced * (1.0 - 0.18 * near);

        let mut angle_of_wing = 0.0;
        for (w, side) in [-1.0, 1.0].into_iter().enumerate() {
            for strip in &sp.strips {
                let at = v3(side * strip.out, sp.wing_up, sp.wing_ahead);
                let mut u = v + turning(self.rates, at);
                u.z += strip.blown * 0.8 * blown;
                let area = sp.area / 8.0;
                let flat = sq(u.y) + sq(u.z);
                let a = atan2(-u.y, u.z);
                let flap = s.flaps * strip.flap;
                let turned = a + sp.wing_set - sp.wing_no_lift + side * sp.dihedral * (u.x / u.z.abs().max(5.0)).clamp(-1.0, 1.0);
                let aileron = -side * s.ailerons * strip.aileron * sp.aileron;
                let aileron = if aileron > 0.0 { sp.down * aileron } else { aileron };
                let most = sp.wing_most + wing::FLAP_MOST * flap;
                let (lift, lost) = if sp.symmetric {
                    lifts_sym(turned + aileron, sp.wing_slope, most)
                } else {
                    lifts(turned + aileron, wing::FLAP_LIFT * flap, most)
                };
                let lift = lift * (1.0 + 0.10 * near);
                let ail_drag = sp.aileron_drag * aileron.max(0.0);
                let drag = sp.wing_drag + induced * lift * lift + wing::FLAP_DRAG * flap + ail_drag + lost * 1.15 * sq(sin(a)) + 0.03 * lost;
                let q = half * flat * area;
                let (sa, ca) = sin_cos(a);
                f.add(at, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);
                f.moment.y += (sp.wing_pitch + wing::FLAP_PITCH * flap - 0.12 * lost * smoothstep(a, 0.0, 0.5)) * q * sp.chord;
                f.stalled[w] += 0.25 * lost;
                angle_of_wing += turned / 8.0;
            }
        }

        // The tail sits in what the wing and the propeller leave behind them.
        let clean = 1.0 - 0.35 * (f.stalled[0] + f.stalled[1]) * 0.5;
        let mut u = v + turning(self.rates, sp.tail_at);
        u.z += sp.tail_blown * blown;
        let down = sp.tail_downwash * angle_of_wing.clamp(-0.3, 0.4) * (1.0 - 0.5 * near) * smoothstep(speed, 2.0, 8.0) + tail::FLAP_DOWNWASH * s.flaps;
        let e = (s.elevator + self.trim).clamp(-1.0, 1.0);
        let turned = if e > 0.0 { e * sp.elevator_travel.0 } else { e * sp.elevator_travel.1 };
        let a = atan2(-u.y, u.z);
        let (lift, lost) = plate(a - down - sp.elevator * turned, sp.tail_slope, sp.tail_most);
        let q = half * (sq(u.y) + sq(u.z)) * sp.tail_area * clean;
        let (sa, ca) = sin_cos(a);
        let drag = 0.010 + 0.10 * lift * lift + lost * sq(sin(a));
        f.add(sp.tail_at, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);

        let mut u = v + turning(self.rates, sp.fin_at);
        u.z += sp.fin_blown * blown;
        // Wash that turns with the propeller beats on the left of the fin.
        u.x -= sp.fin_swirl * blown;
        let b = atan2(u.x, u.z);
        let r = (s.rudder + self.rudder_trim).clamp(-1.0, 1.0);
        let (lift, lost) = plate(b + sp.fin_rudder * sp.fin_travel * r, sp.fin_slope, 1.1);
        let q = half * (sq(u.x) + sq(u.z)) * sp.fin_area;
        f.add(sp.fin_at, v3(-lift, 0.0, -(0.010 + 0.12 * lift * lift + lost * sq(sin(b)))) * q);

        // Struts, legs and tyres; the side of the body, a little ahead of the middle; and the belly.
        let drag = sp.body_drag + DOOR_DRAG * s.door;
        f.add(v3(DOOR_DRAG * s.door, -0.25, 0.0), v3(0.0, 0.0, -half * drag * v.z * v.z.abs()));
        f.add(v3(0.0, -0.1, 0.10), v3(-half * sp.body_side * v.x * v.length() * 0.9, -half * sp.body_belly * v.y * v.y.abs(), 0.0));
        f
    }

    fn turn(&mut self, m: V3, dt: f64) {
        let sp = self.specs();
        let V3 { x: p, y: q, z: r } = self.rates;
        self.rates += v3((m.x + (sp.iyy - sp.izz) * q * r) / sp.ixx, (m.y + (sp.izz - sp.ixx) * p * r) / sp.iyy, (m.z + (sp.ixx - sp.iyy) * p * q) / sp.izz) * dt;
        let about = v3(-self.rates.y, self.rates.z, -self.rates.x);
        let spin = Quat::new(0.0, about.x, about.y, about.z);
        self.att = self.att.plus((self.att * spin).scale(0.5 * dt)).normalized();
    }

    fn look_for_damage(&mut self, below: &dyn Fn(V3) -> Surface) {
        if self.touched.is_some_and(|t| t.wheel < 2 && t.sink > BREAKS) {
            self.broken.get_or_insert(Broken::Legs);
        }
        let sp = self.specs();
        let r = 0.5 * sp.prop_across;
        let half_span = 0.5 * sp.span;
        // The propeller's lowest point, the wing tips, and the belly.
        let edges = [
            (v3(0.0, -r, sp.prop_at.z), Broken::Nose),
            (v3(-half_span, sp.wing_up, sp.wing_ahead), Broken::Wing),
            (v3(half_span, sp.wing_up, sp.wing_ahead), Broken::Wing),
            (v3(0.0, -0.62, 0.6), Broken::Legs),
        ];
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

/// Lift of a symmetrical aerobatic wing (`C_L(-a) = -C_L(a)`) with a crisp stall break upright or inverted.
fn lifts_sym(angle: f64, slope: f64, most: f64) -> (f64, f64) {
    let abs_a = angle.abs();
    let straight = slope * abs_a;
    let top = most / slope + deg(1.5);
    let lost = smoothstep(abs_a, top, top + deg(6.0));
    let flat = 1.10 * sin(2.0 * abs_a);
    let x = straight / most;
    let from = 0.86;
    let shaped = if x < from { x } else { from + (1.0 - from) * (1.0 - guns_core::math::exp(-(x - from) / (1.0 - from))) };
    let round = most * shaped;
    ((round + (flat - round) * lost).copysign(angle), lost)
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
