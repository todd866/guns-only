//! Twin-turboprop amphibious scooping aeroplane: 17 tonnes empty, 6,000 litres in its belly tank.
//!
//! Built on the same strip-wing aerodynamics as [`crate::cub`] so stall, ground effect, asymmetric prop wash,
//! and the sudden upward leap when six tonnes of water leave the tank all come directly from the forces.
//! On the lake at 70 to 90 knots the boat hull planes on the step, scoops 600 litres a second with real
//! intake momentum drag (`m_dot * V`), and grows noticeably heavier before the pull-up over the trees.

use crate::air::{Air, Atmosphere, calibrated};
use crate::helo::{Below, Under};
use crate::trainer::data::table;
use guns_core::math::{G0, PI, approach, asin, atan2, cos, exp, lag, sin, sin_cos, smoothstep, sq};
use guns_core::units::{KT, deg};
use guns_core::{DT, Quat, V3, v3};

const fn cdeg(d: f64) -> f64 {
    d * core::f64::consts::PI / 180.0
}

/// Operating mass with crew and fuel, kg (17 tonnes). (judgement)
pub const EMPTY_KG: f64 = 17_000.0;
/// Water tank capacity, litres (1 L = 1 kg).
pub const CAPACITY: f64 = 6_000.0;
/// Seconds on the step to fill the tank completely.
pub const SCOOP_SECONDS: f64 = 10.0;
/// Seconds to dump the full tank once opened.
pub const DUMP_SECONDS: f64 = 2.0;

/// Wing geometry, metres and m^2 (sized for a 23-tonne twin-turboprop flying boat). (judgement)
pub const SPAN: f64 = 28.6;
pub const AREA: f64 = 100.3;
pub const CHORD: f64 = 3.51;
/// Moments of inertia at empty mass, kg*m^2 (scaled with current mass). (judgement)
const IXX_EMPTY: f64 = 185_000.0;
const IYY_EMPTY: f64 = 210_000.0;
const IZZ_EMPTY: f64 = 345_000.0;

const WING_UP: f64 = 1.65;
const WING_AHEAD: f64 = 0.08;
const WING_SET: f64 = cdeg(2.5);
const WING_NO_LIFT: f64 = cdeg(-4.2);
const WING_SLOPE: f64 = 4.95;
const WING_MOST: f64 = 1.88;
const FLAP_LIFT: f64 = 0.72;
const FLAP_MOST: f64 = 0.78;
const FLAP_DRAG: f64 = 0.055;
const WING_DRAG: f64 = 0.016;
const WING_INDUCED: f64 = 1.0 / (PI * (SPAN * SPAN / AREA) * 0.80);
const AILERON: f64 = cdeg(11.5);
const DIHEDRAL: f64 = cdeg(3.0);

/// Hull, nacelles, wingtip floats and struts drag area, m^2. (judgement)
const BODY_DRAG: f64 = 2.65;
const BODY_SIDE: f64 = 28.0;
const BODY_BELLY: f64 = 26.0;

const TAIL_AT: V3 = v3(0.0, 2.75, -11.4);
const TAIL_AREA: f64 = 22.0;
const TAIL_SLOPE: f64 = 3.7;
const ELEVATOR: f64 = 0.62;
const ELEVATOR_TRAVEL: (f64, f64) = (cdeg(24.0), cdeg(16.0));

const FIN_AT: V3 = v3(0.0, 2.55, -11.1);
const FIN_AREA: f64 = 14.5;
const FIN_SLOPE: f64 = 3.2;
const RUDDER: f64 = 0.65;
const RUDDER_TRAVEL: f64 = cdeg(26.0);

/// Twin high-mounted turboprops: two 3.97 m four-blade propellers, 1,775 kW each. (judgement)
pub const PROP_ACROSS: f64 = 3.97;
pub const PROP_AT: [V3; 2] = [v3(-3.85, 1.55, 2.55), v3(3.85, 1.55, 2.55)];
const ENGINE_POWER: f64 = 1_775_000.0;
const PROP_FULL: f64 = 1_212.0 * core::f64::consts::TAU / 60.0;
const PROP_IDLE: f64 = 780.0 * core::f64::consts::TAU / 60.0;
const PROP_EFF: [(f64, f64); 8] = [
    (0.0, 0.56), (0.3, 0.68), (0.6, 0.77), (0.9, 0.82), (1.2, 0.83), (1.6, 0.81), (2.2, 0.74), (3.0, 0.55),
];

/// Boat hull contact points (body axes, metres): keel step, upswept bow and afterbody stern, and wingtip floats.
pub const HULL_STEP: V3 = v3(0.0, -2.05, 0.35);
const HULL_BOW: V3 = v3(0.0, -1.25, 6.20);
const HULL_STERN: V3 = v3(0.0, -0.82, -5.80);
const FLOATS: [V3; 2] = [v3(-11.8, -0.35, 0.15), v3(11.8, -0.35, 0.15)];

/// Scooping speed window on the lake: 70 to 90 knots (with soft shoulders just outside).
pub const SCOOP_MIN_KT: f64 = 70.0;
pub const SCOOP_MAX_KT: f64 = 90.0;

#[derive(Clone, Copy, Debug)]
struct Strip {
    out: f64,
    blown: f64,
    flap: f64,
    aileron: f64,
}
const STRIPS: [Strip; 4] = [
    Strip { out: 2.0, blown: 0.35, flap: 1.0, aileron: 0.0 },
    Strip { out: 4.5, blown: 0.85, flap: 1.0, aileron: 0.0 },
    Strip { out: 8.6, blown: 0.0, flap: 0.4, aileron: 0.85 },
    Strip { out: 12.4, blown: 0.0, flap: 0.0, aileron: 1.0 },
];

/// Pilot controls for the scooping aeroplane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// Stick back (+) / forward (-), -1..1.
    pub pull: f64,
    /// Stick right (+), -1..1.
    pub roll: f64,
    /// Right pedal (+), -1..1.
    pub yaw: f64,
    /// Twin power levers, 0 idle .. 1 full take-off/scoop power.
    pub throttle: f64,
    /// Flaps: 0 cruise, 0.5 scoop/drop, 1.0 landing.
    pub flaps: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pos: V3,
    pub heading: f64,
    /// Airspeed, m/s.
    pub speed: f64,
    pub climb: f64,
    pub flaps: f64,
    /// Initial water in tank, litres.
    pub water: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Touched the water too steeply, too hard, or too banked.
    Water,
    /// Clipped trees or struck the hillside.
    Hill,
}

/// Water dumped from the belly doors on this tick, ready for `Spray::pour` as `Stream::Tank`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub at: V3,
    pub speed: V3,
    pub litres_per_sec: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surfaces {
    pub elevator: f64,
    pub ailerons: f64,
    pub rudder: f64,
    pub flaps: f64,
}

#[derive(Clone, Debug)]
pub struct Scooper {
    pub day: Atmosphere,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll right, pitch up, yaw right, rad/s.
    pub rates: V3,
    /// Water currently in the belly tank, litres (0..=CAPACITY).
    pub water: f64,
    /// Belly drop doors latched open until empty.
    pub dumping: bool,
    pub throttle: f64,
    /// Propeller angular speed (rad/s) and phase (rad).
    pub spin: f64,
    pub turned: f64,
    pub surfaces: Surfaces,
    pub trim: f64,
    pub velocity_in_air: V3,
    pub acceleration: V3,
    pub g: f64,
    /// Total thrust from both propellers, N.
    pub thrust: f64,
    pub stalled: [f64; 2],
    /// Hull is planing on the lake surface.
    pub on_step: bool,
    /// Actively taking water through the probes.
    pub scooping: bool,
    /// Spray strength, 0..1 (for visual water rooster-tail & sound growl).
    pub spray: f64,
    /// Height of the keel step above what is directly underneath, metres.
    pub height: f64,
    /// Whether the water directly beneath is wet.
    pub over_water: bool,
    /// Last touch sink rate (m/s) when hitting water or ground.
    pub last_sink: f64,
    pub broken: Option<Broken>,
}

const PARTS: usize = 4;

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

impl Scooper {
    pub fn new(start: Start, wind: V3, day: Atmosphere) -> Scooper {
        let mut s = Scooper {
            day,
            pos: start.pos,
            vel: V3::from_heading(start.heading, start.climb) * start.speed + wind,
            att: Quat::from_heading_pitch_bank(start.heading, start.climb, 0.0),
            rates: V3::ZERO,
            water: start.water.clamp(0.0, CAPACITY),
            dumping: false,
            throttle: 0.65,
            spin: PROP_FULL,
            turned: 0.0,
            surfaces: Surfaces { flaps: start.flaps.clamp(0.0, 1.0), ..Default::default() },
            trim: 0.0,
            velocity_in_air: V3::from_heading(start.heading, start.climb) * start.speed,
            acceleration: V3::ZERO,
            g: 1.0,
            thrust: 0.0,
            stalled: [0.0; 2],
            on_step: false,
            scooping: false,
            spray: 0.0,
            height: 40.0,
            over_water: false,
            last_sink: 0.0,
            broken: None,
        };
        s.settle(start);
        s
    }

    /// Solve initial nose pitch, throttle and elevator trim for steady flight.
    fn settle(&mut self, start: Start) {
        let (air, weight) = (self.air(), self.mass() * G0);
        let path = V3::from_heading(0.0, start.climb) * start.speed.max(30.0);
        let mut nose = start.climb + deg(3.0);
        for _ in 0..10 {
            let at = |n: f64| Quat::from_heading_pitch_bank(0.0, n, 0.0);
            let v = at(nose).unrotate(path);
            let along = at(nose).unrotate(path.unit());
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..20 {
                self.throttle = 0.5 * (lo + hi);
                let thrust = self.compute_thrust(v.z, &air);
                let drag = self.flow(v, start.speed, &air, thrust, 80.0).force.dot(along);
                if drag + thrust * along.z < weight * sin(start.climb) { lo = self.throttle } else { hi = self.throttle }
            }
            self.thrust = self.compute_thrust(v.z, &air);
            let (mut lo, mut hi) = (start.climb - deg(6.0), start.climb + deg(14.0));
            for _ in 0..20 {
                nose = 0.5 * (lo + hi);
                let a = at(nose);
                let lift = a.rotate(self.flow(a.unrotate(path), start.speed, &air, self.thrust, 80.0).force + v3(0.0, 0.0, self.thrust)).y;
                if lift < weight { lo = nose } else { hi = nose }
            }
            let v = at(nose).unrotate(path);
            let (mut lo, mut hi) = (-1.0, 1.0);
            for _ in 0..20 {
                self.trim = 0.5 * (lo + hi);
                let m = self.flow(v, start.speed, &air, self.thrust, 80.0).moment.y
                    + 0.5 * (arm(PROP_AT[0], v3(0.0, 0.0, self.thrust)).y + arm(PROP_AT[1], v3(0.0, 0.0, self.thrust)).y);
                if m < 0.0 { lo = self.trim } else { hi = self.trim }
            }
        }
        self.att = Quat::from_heading_pitch_bank(start.heading, nose, 0.0);
        self.velocity_in_air = V3::from_heading(start.heading, start.climb) * start.speed;
    }

    pub fn mass(&self) -> f64 {
        EMPTY_KG + self.water
    }
    pub fn fill(&self) -> f64 {
        (self.water / CAPACITY).clamp(0.0, 1.0)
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
    pub fn alpha(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        atan2(-v.y, v.z)
    }
    pub fn beta(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        asin((v.x / v.length().max(1.0)).clamp(-1.0, 1.0))
    }
    pub fn place(&self, at: V3) -> V3 {
        self.pos + self.att.rotate(at)
    }
    pub fn moves(&self, at: V3) -> V3 {
        self.vel + self.att.rotate(turning(self.rates, at))
    }

    /// Open the belly tank doors to drop the entire load over two seconds.
    pub fn release(&mut self) -> bool {
        if self.water > 50.0 && !self.dumping && self.broken.is_none() {
            self.dumping = true;
            return true;
        }
        false
    }

    /// One simulation tick (`DT`).
    /// `easy_touch` widens the safe water touch-down envelope slightly for children / Easy mode.
    /// Returns any water dropped on this tick.
    pub fn step(&mut self, h: &Hands, wind: impl Fn(V3) -> V3, below: &dyn Below, easy_touch: bool) -> Option<Drop> {
        if self.broken.is_some() {
            self.wreck(below);
            return None;
        }
        let before = self.vel;
        let s = &mut self.surfaces;
        s.elevator = approach(s.elevator, h.pull.clamp(-1.0, 1.0), DT / 0.32);
        s.ailerons = approach(s.ailerons, h.roll.clamp(-1.0, 1.0), DT / 0.34);
        s.rudder = approach(s.rudder, h.yaw.clamp(-1.0, 1.0), DT / 0.32);
        s.flaps = approach(s.flaps, h.flaps.clamp(0.0, 1.0), DT / 2.2);
        self.throttle = approach(self.throttle, h.throttle.clamp(0.0, 1.0), DT / 0.65);

        // Two-second belly tank release -> aeroplane leaps upward as 6 tonnes vanish.
        let mut dropped = None;
        if self.dumping {
            let rate = CAPACITY / DUMP_SECONDS;
            let took = (rate * DT).min(self.water);
            self.water = (self.water - took).max(0.0);
            if took > 0.0 {
                dropped = Some(Drop {
                    at: self.place(v3(0.0, -2.25, 0.2)),
                    speed: self.vel - self.att.up() * 3.5,
                    litres_per_sec: took / DT,
                });
            }
            if self.water <= 2.0 {
                self.water = 0.0;
                self.dumping = false;
            }
        }

        let was_on_step = self.on_step;
        let mut step_any = false;
        let mut scoop_any = false;
        let mut spray_peak = 0.0f64;

        for _ in 0..PARTS {
            let (on_step, scooping, spray) = self.part(&wind, below, easy_touch, was_on_step, DT / PARTS as f64);
            step_any |= on_step;
            scoop_any |= scooping;
            spray_peak = spray_peak.max(spray);
        }

        self.on_step = step_any;
        self.scooping = scoop_any;
        self.spray += (spray_peak - self.spray) * lag(DT, 0.08);

        self.acceleration = (self.vel - before) * (1.0 / DT);
        self.g += ((self.acceleration + V3::UP * G0).dot(self.att.up()) / G0 - self.g) * lag(DT, 0.04);

        let keel = self.place(HULL_STEP);
        let under = below.under(keel);
        self.height = (keel.y - under.height).max(0.0);
        self.over_water = under.wet;

        dropped
    }

    fn compute_thrust(&self, ahead: f64, air: &Air) -> f64 {
        let sigma = air.density / 1.225;
        // Turboprop lapse with altitude (~sigma^0.75).
        let lapse = guns_core::math::pow(sigma.max(0.1), 0.75);
        let shaft = 2.0 * ENGINE_POWER * lapse * (0.04 + 0.96 * self.throttle);
        let turns = (self.spin / (2.0 * PI)).max(4.0);
        let v_in = ahead.max(0.0);
        let advance = v_in / (turns * PROP_ACROSS);
        let eff_power = shaft * table(&PROP_EFF, advance);
        // Two propeller discs share the thrust.
        let disc = 2.0 * 0.25 * PI * sq(PROP_ACROSS);
        let rho_a = air.density * disc;
        let mut t = eff_power / (v_in + 12.0);
        for _ in 0..6 {
            let s = (v_in * v_in + 2.0 * t.max(0.0) / rho_a).sqrt().max(0.1);
            let f = 0.5 * t * (v_in + s) - eff_power;
            let df = 0.5 * (v_in + s) + 0.5 * t / (rho_a * s);
            t = (t - f / df).max(0.0);
        }
        // Reverse / disc-drag at idle in flight.
        let idle = ((0.18 - self.throttle) / 0.18).clamp(0.0, 1.0);
        let drag = 0.5 * air.density * v_in * v_in * disc * 0.04 * idle * idle * smoothstep(v_in, 20.0, 50.0);
        t - drag
    }

    fn part(&mut self, wind: &impl Fn(V3) -> V3, below: &dyn Below, easy_touch: bool, was_on_step: bool, dt: f64) -> (bool, bool, f64) {
        let air = self.air();
        self.velocity_in_air = self.vel - wind(self.pos);
        let v = self.att.unrotate(self.velocity_in_air);
        let target_spin = PROP_IDLE + (PROP_FULL - PROP_IDLE) * smoothstep(self.throttle, 0.0, 0.35);
        self.spin += (target_spin - self.spin) * lag(dt, 0.20);
        self.turned = (self.turned + self.spin * dt) % (2.0 * PI);
        self.thrust = self.compute_thrust(v.z, &air);

        let keel = self.place(HULL_STEP);
        let under = below.under(keel);
        let high = (self.pos.y + WING_UP - under.height).max(1.0);
        let mut f = self.flow(v, v.length(), &air, self.thrust, high);
        self.stalled = f.stalled;

        // Twin engines mounted symmetrically on the high wing (counter-balanced net torque).
        for prop_at in PROP_AT {
            f.add(prop_at, v3(0.0, 0.0, 0.5 * self.thrust));
        }

        // Boat hull & wingtip float water/ground interaction.
        let (on_step, scooping, spray) = self.hull_forces(&mut f, below, easy_touch, was_on_step, dt);

        self.vel += (self.att.rotate(f.force) * (1.0 / self.mass()) - V3::UP * G0) * dt;
        self.pos += self.vel * dt;
        self.turn(f.moment, dt);
        self.check_collisions(below);
        (on_step, scooping, spray)
    }

    fn hull_forces(&mut self, f: &mut Flow, below: &dyn Below, easy_touch: bool, was_on_step: bool, dt: f64) -> (bool, bool, f64) {
        let keel = self.place(HULL_STEP);
        let under = below.under(keel);
        let depth = under.height - keel.y;
        let speed_kt = self.vel.flat().length() / KT;
        let (_, pitch, bank) = self.att.heading_pitch_bank();

        if depth <= 0.0 {
            return (false, false, 0.0);
        }
        if !under.wet {
            // Landed on dry ground / trees instead of water.
            self.broken.get_or_insert(Broken::Hill);
            return (false, false, 0.0);
        }

        let sink = -(self.vel.y - under.velocity.y);
        if !was_on_step {
            self.last_sink = sink;
            // Bad angle or too hard on first water contact.
            let max_sink = if easy_touch { 8.0 } else { 5.2 };
            let max_bank = deg(if easy_touch { 24.0 } else { 15.0 });
            let min_pitch = deg(if easy_touch { -5.5 } else { -3.0 });
            if sink > max_sink || bank.abs() > max_bank || pitch < min_pitch || (speed_kt < 48.0 && sink > 2.8) {
                self.broken.get_or_insert(Broken::Water);
                return (false, false, 0.0);
            }
        } else if bank.abs() > deg(if easy_touch { 28.0 } else { 20.0 }) || pitch < deg(-7.0) {
            self.broken.get_or_insert(Broken::Water);
            return (false, false, 0.0);
        }

        // Hydrodynamic planing on the boat hull step + bow/stern pitch stability + wingtip floats.
        let mass = self.mass();
        let planing = smoothstep(speed_kt, 35.0, 68.0);
        let hull_pts = [(HULL_STEP, 0.65, 1.0), (HULL_BOW, 0.22, 0.7), (HULL_STERN, 0.18, 0.7)];
        let mut any_wet = false;
        for (pt, share, stiff) in hull_pts {
            let p = self.place(pt);
            let u: Under = below.under(p);
            let d = u.height - p.y;
            if u.wet && d > 0.0 {
                any_wet = true;
                let slip = self.moves(pt) - u.velocity;
                // Planing lift + hydrostatic buoyancy keeps the hull riding crisp on the step.
                let k = mass * G0 * stiff * (1.2 + 2.4 * planing) * share;
                let up = (k * d.min(1.6) - mass * share * (3.6 + 2.2 * planing) * slip.y).max(0.0);
                // Hull hydrodynamic skin + wave drag (higher at hump speed ~40 kt, cleaner on the step at 75-85 kt).
                let hump = 1.0 + 0.65 * exp(-sq((speed_kt - 42.0) / 16.0));
                let drag_coeff = (0.022 + 0.032 * d.min(1.0)) * hump;
                let flat_v = slip.flat();
                let water_drag = flat_v * (drag_coeff * mass * share * (0.25 + 0.75 * planing) * 1.1);
                // Keel directional stability resists sideslip on water.
                let side = self.att.right().flat().unit_or(V3::RIGHT);
                let keel_side = side * (-flat_v.dot(side) * mass * share * 2.2);
                let world_f = V3::UP * up - water_drag + keel_side;
                f.add(pt, self.att.unrotate(world_f));
            }
        }
        for fl in FLOATS {
            let p = self.place(fl);
            let u = below.under(p);
            let d = u.height - p.y;
            if u.wet && d > 0.0 {
                let slip = self.moves(fl) - u.velocity;
                let up = (mass * G0 * 0.25 * d.min(1.2) - mass * 0.25 * 3.0 * slip.y).max(0.0);
                let drag = slip.flat() * (mass * 0.06 * d.min(1.0));
                f.add(fl, self.att.unrotate(V3::UP * up - drag));
            }
        }

        // Scooping probes: open smoothly when planing at 70..90 kt (soft margin 63..96 kt).
        let in_speed = smoothstep(speed_kt, 63.0, SCOOP_MIN_KT) * (1.0 - smoothstep(speed_kt, SCOOP_MAX_KT, 97.0));
        let scooping = any_wet && in_speed > 0.25 && self.water < CAPACITY && !self.dumping;
        if scooping {
            let rate = (CAPACITY / SCOOP_SECONDS) * in_speed;
            let got = (rate * dt).min(CAPACITY - self.water);
            self.water += got;
            // Real ram-intake momentum drag: accelerating `m_dot` kg/s of lake water to aircraft velocity `V`.
            let v_mag = self.vel.flat().length();
            let ram_drag = (got / dt) * v_mag;
            // Acts slightly below CG at the scoop probes behind the step -> gentle nose-down pitch moment.
            f.add(HULL_STEP + v3(0.0, -0.15, -0.4), v3(0.0, 0.0, -ram_drag));
        }
        let spray = if any_wet {
            (smoothstep(speed_kt, 25.0, 75.0) * (0.45 + 0.55 * f64::from(u8::from(scooping)))).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (any_wet && speed_kt > 45.0, scooping, spray)
    }

    fn check_collisions(&mut self, below: &dyn Below) {
        let checks = [
            v3(0.0, -0.8, 7.6),          // nose
            v3(-SPAN * 0.48, WING_UP, 0.0), // left wingtip
            v3(SPAN * 0.48, WING_UP, 0.0),  // right wingtip
            v3(0.0, 0.8, -11.5),         // tail
        ];
        for p in checks {
            let at = self.place(p);
            let under = below.under(at);
            if at.y < under.height {
                self.broken.get_or_insert(if under.wet { Broken::Water } else { Broken::Hill });
            }
        }
        if !self.pos.is_finite() || !self.rates.is_finite() {
            self.broken = Some(Broken::Hill);
        }
    }

    fn wreck(&mut self, below: &dyn Below) {
        let under = below.under(self.pos);
        self.throttle = 0.0;
        self.spin *= 1.0 - lag(DT, 0.6);
        self.dumping = false;
        self.scooping = false;
        self.spray *= 1.0 - lag(DT, 0.4);
        self.rates *= 1.0 - lag(DT, 0.25);
        self.vel = (self.vel - under.velocity) * (1.0 - lag(DT, 0.35)) + under.velocity;
        self.vel.y -= G0 * DT;
        self.pos += self.vel * DT;
        let floor = under.height + if under.wet { 1.4 } else { 2.0 };
        if self.pos.y < floor {
            self.pos.y = floor;
            self.vel.y = self.vel.y.max(0.0);
        }
    }

    fn flow(&self, v: V3, speed: f64, air: &Air, thrust: f64, high: f64) -> Flow {
        let mut f = Flow::default();
        let half = 0.5 * air.density;
        let s = &self.surfaces;
        let disc = 2.0 * 0.25 * PI * sq(PROP_ACROSS);
        let through = v.z.max(0.0);
        let blown = (sq(through) + 2.0 * thrust.max(0.0) / (air.density * disc)).sqrt() - through;
        // Ground / water cushion reduces induced drag and boosts lift while skimming low.
        let near = 1.0 - smoothstep(high / SPAN, 0.06, 0.85);
        let induced = WING_INDUCED * (1.0 - 0.24 * near);

        let mut wing_alpha = 0.0;
        for (w, side) in [-1.0, 1.0].into_iter().enumerate() {
            for strip in &STRIPS {
                let at = v3(side * strip.out, WING_UP, WING_AHEAD);
                let mut u = v + turning(self.rates, at);
                u.z += strip.blown * 0.72 * blown;
                let area = AREA / 8.0;
                let flat = sq(u.y) + sq(u.z);
                let a = atan2(-u.y, u.z);
                let flap = s.flaps * strip.flap;
                let turned = a + WING_SET - WING_NO_LIFT + side * DIHEDRAL * (u.x / u.z.abs().max(8.0)).clamp(-1.0, 1.0);
                let aileron = -side * s.ailerons * strip.aileron * AILERON;
                let aileron = if aileron > 0.0 { 0.70 * aileron } else { aileron };
                let most = WING_MOST + FLAP_MOST * flap;
                let (lift, lost) = lifts(turned + aileron, FLAP_LIFT * flap, most);
                let lift = lift * (1.0 + 0.12 * near);
                let drag = WING_DRAG + induced * lift * lift + FLAP_DRAG * flap + lost * 1.15 * sq(sin(a)) + 0.03 * lost;
                let q = half * flat * area;
                let (sa, ca) = sin_cos(a);
                f.add(at, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);
                f.moment.y += (-0.055 - 0.09 * flap - 0.12 * lost * smoothstep(a, 0.0, 0.5)) * q * CHORD;
                f.stalled[w] += 0.25 * lost;
                wing_alpha += turned / 8.0;
            }
        }

        // Cruciform tailplane.
        let clean = 1.0 - 0.30 * 0.5 * (f.stalled[0] + f.stalled[1]);
        let mut u = v + turning(self.rates, TAIL_AT);
        u.z += 0.20 * blown;
        let down = 0.34 * wing_alpha.clamp(-0.3, 0.4) * (1.0 - 0.5 * near) * smoothstep(speed, 4.0, 15.0) + deg(2.5) * s.flaps;
        let e = (s.elevator + self.trim).clamp(-1.0, 1.0);
        let turned = if e > 0.0 { e * ELEVATOR_TRAVEL.0 } else { e * ELEVATOR_TRAVEL.1 };
        let a = atan2(-u.y, u.z);
        let (lift, lost) = plate(a - down - ELEVATOR * turned, TAIL_SLOPE, 1.15);
        let q = half * (sq(u.y) + sq(u.z)) * TAIL_AREA * clean;
        let (sa, ca) = sin_cos(a);
        let drag = 0.012 + 0.10 * lift * lift + lost * sq(sin(a));
        f.add(TAIL_AT, v3(0.0, lift * ca + drag * sa, lift * sa - drag * ca) * q);

        // Tall vertical fin.
        let u = v + turning(self.rates, FIN_AT);
        let b = atan2(u.x, u.z);
        let r = s.rudder.clamp(-1.0, 1.0);
        let (lift, lost) = plate(b + RUDDER * RUDDER_TRAVEL * r, FIN_SLOPE, 1.1);
        let q = half * (sq(u.x) + sq(u.z)) * FIN_AREA;
        f.add(FIN_AT, v3(-lift, 0.0, -(0.012 + 0.12 * lift * lift + lost * sq(sin(b)))) * q);

        // Boat hull, nacelles, wingtip floats.
        f.add(v3(0.0, -0.35, 0.0), v3(0.0, 0.0, -half * BODY_DRAG * v.z * v.z.abs()));
        f.add(v3(0.0, -0.15, 0.2), v3(-half * BODY_SIDE * v.x * v.length() * 0.9, -half * BODY_BELLY * v.y * v.y.abs(), 0.0));
        f
    }

    fn turn(&mut self, m: V3, dt: f64) {
        let scale = self.mass() / EMPTY_KG;
        let (ixx, iyy, izz) = (IXX_EMPTY * scale, IYY_EMPTY * scale, IZZ_EMPTY * scale);
        let V3 { x: p, y: q, z: r } = self.rates;
        self.rates += v3((m.x + (iyy - izz) * q * r) / ixx, (m.y + (izz - ixx) * p * r) / iyy, (m.z + (ixx - iyy) * p * q) / izz) * dt;
        let about = v3(-self.rates.y, self.rates.z, -self.rates.x);
        let spin = Quat::new(0.0, about.x, about.y, about.z);
        self.att = self.att.plus((self.att * spin).scale(0.5 * dt)).normalized();
    }

    /// Predict where the middle of a water drop released now would strike the ground.
    pub fn impact(&self, wind: V3, ground: impl Fn(f64, f64) -> f64) -> V3 {
        let mut at = self.place(v3(0.0, -2.25, 0.2));
        let mut vel = self.vel - self.att.up() * 3.5;
        let dt = 1.0 / 30.0;
        for _ in 0..240 {
            let past = vel - wind;
            // Matches Stream::Tank drag (0.030) in guns-life/src/fire/water.rs.
            vel += (V3::UP * -G0 - past * (0.030 * past.length())) * dt;
            let next = at + vel * dt;
            let y = ground(next.x, next.z);
            if next.y <= y {
                let t = ((at.y - y) / (at.y - next.y).max(1e-4)).clamp(0.0, 1.0);
                let hit = at.lerp(next, t);
                return v3(hit.x, ground(hit.x, hit.z), hit.z);
            }
            at = next;
        }
        v3(at.x, ground(at.x, at.z), at.z)
    }
}

/// Inner-loop attitude & speed autopilot used by Easy / one-thumb controls and the computer wingman.
/// Moves only the same [`Hands`] stick, rudder and power levers a pilot has.
#[derive(Clone, Copy, Debug, Default)]
pub struct Autopilot {
    pitch_i: f64,
    roll_i: f64,
    speed_i: f64,
}

impl Autopilot {
    /// Fly toward a commanded bank angle (rad), climb rate (m/s) or pitch target, and target airspeed (m/s).
    pub fn fly(&mut self, s: &Scooper, bank_cmd: f64, climb_cmd: f64, speed_cmd: f64, flaps: f64) -> Hands {
        let (_, pitch, bank) = s.att.heading_pitch_bank();
        let tas = s.tas().max(25.0);

        // Bank -> ailerons + coordinated rudder.
        let bank_err = bank_cmd.clamp(-deg(42.0), deg(42.0)) - bank;
        self.roll_i = (self.roll_i + bank_err * 0.25 * DT).clamp(-0.25, 0.25);
        let roll = (2.4 * bank_err - 0.85 * s.rates.x + self.roll_i).clamp(-1.0, 1.0);
        let yaw = (-2.2 * s.beta() - 0.75 * s.rates.z + 0.28 * bank_cmd).clamp(-1.0, 1.0);

        // Climb rate -> flight-path angle -> target pitch (compensated for AoA and bank).
        let gamma_cmd = asin((climb_cmd / tas).clamp(-0.35, 0.35));
        let alpha_trim = deg(3.5 + 3.2 * s.fill() - 1.8 * flaps) / cos(bank).max(0.5);
        let pitch_target = (gamma_cmd + alpha_trim).clamp(-deg(12.0), deg(17.0));
        let pitch_err = pitch_target - pitch;
        self.pitch_i = (self.pitch_i + pitch_err * 0.65 * DT).clamp(-0.45, 0.45);
        let pull = (3.4 * pitch_err - 1.35 * s.rates.y + self.pitch_i).clamp(-1.0, 1.0);

        // Airspeed -> twin power levers (full power during scooping or steep climb).
        let spd_err = speed_cmd - tas;
        self.speed_i = (self.speed_i + spd_err * 0.04 * DT).clamp(-0.25, 0.35);
        let base = if s.scooping || climb_cmd > 2.5 { 1.0 } else { 0.56 + 0.14 * s.fill() };
        let throttle = (base + 0.075 * spd_err + 0.045 * climb_cmd + self.speed_i).clamp(0.05, 1.0);

        Hands { pull, roll, yaw, throttle, flaps }
    }

    /// Hold the boat hull smoothly on the lake step at ~80 kt while scooping, then lift cleanly when full.
    pub fn scoop(&mut self, s: &Scooper, heading_cmd: f64, lake_y: f64) -> Hands {
        let (hdg, pitch, bank) = s.att.heading_pitch_bank();
        let dh = guns_core::math::wrap_pi(heading_cmd - hdg);
        let bank_cmd = if s.on_step || s.height < 4.0 { 0.0 } else { (dh * 1.4).clamp(-deg(18.0), deg(18.0)) };
        let yaw_steer = (dh * 1.8 - 0.6 * s.rates.z).clamp(-0.6, 0.6);
        let keel_h = s.place(HULL_STEP).y - lake_y;
        let climb = if s.fill() >= 0.99 {
            // Full: pull smoothly off the water and climb out over the trees.
            5.8
        } else if s.on_step {
            // Keep hull gently pressed onto the step (level ~1.5 deg pitch so it stays wet until full).
            let target_pitch = deg(1.5 + 1.5 * s.fill());
            let pull = (3.5 * (target_pitch - pitch) - 1.2 * s.rates.y).clamp(-0.6, 0.7);
            let roll = (-3.0 * bank - 0.9 * s.rates.x).clamp(-0.8, 0.8);
            return Hands { pull, roll, yaw: yaw_steer, throttle: 1.0, flaps: 0.5 };
        } else {
            // Gentle 1.5 m/s flare onto the water.
            (-0.35 * keel_h).clamp(-3.2, -1.0)
        };
        let mut h = self.fly(s, bank_cmd, climb, 81.0 * KT, 0.5);
        if s.on_step || keel_h < 5.0 {
            h.yaw = yaw_steer;
        }
        if s.fill() >= 0.99 {
            h.throttle = 1.0;
        }
        h
    }
}

fn lifts(angle: f64, more: f64, most: f64) -> (f64, f64) {
    let straight = WING_SLOPE * angle + more;
    let top = (most - more) / WING_SLOPE + deg(1.5);
    let lost = smoothstep(angle, top - deg(1.0), top + deg(9.0)) + smoothstep(-angle, deg(9.0), deg(18.0));
    let flat = 1.15 * sin(2.0 * (angle + WING_NO_LIFT));
    let round = if straight > 0.0 { most * soft(straight / most) } else { -soft(-straight) };
    (round + (flat - round) * lost, lost)
}

fn soft(x: f64) -> f64 {
    let from = 0.80;
    if x < from { x } else { from + (1.0 - from) * (1.0 - exp(-(x - from) / (1.0 - from))) }
}

fn plate(angle: f64, slope: f64, most: f64) -> (f64, f64) {
    let top = most / slope;
    let lost = smoothstep(angle.abs(), top, top + deg(10.0));
    let straight = (slope * angle).clamp(-most, most);
    (straight + (1.1 * sin(2.0 * angle) - straight) * lost, lost)
}

fn arm(at: V3, f: V3) -> V3 {
    v3(at.y * f.x - at.x * f.y, at.z * f.y - at.y * f.z, at.z * f.x - at.x * f.z)
}

fn turning(rates: V3, at: V3) -> V3 {
    v3(-rates.y, rates.z, -rates.x).cross(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FlatLake {
        wet: bool,
    }
    impl Below for FlatLake {
        fn under(&self, _: V3) -> Under {
            Under { wet: self.wet, ..Under::level(0.0) }
        }
    }

    #[test]
    fn scooper_skims_lake_fills_in_ten_seconds_climbs_out_and_leaps_on_drop() {
        let lake = FlatLake { wet: true };
        let mut s = Scooper::new(
            Start { pos: v3(0.0, 12.0, 0.0), heading: 0.0, speed: 82.0 * KT, climb: 0.0, flaps: 0.5, water: 0.0 },
            V3::ZERO,
            Atmosphere::Temperate,
        );
        let mut ap = Autopilot::default();
        let mut scoop_ticks = 0u32;
        let mut scoop_start = None;
        let mut full_at = None;
        for tick in 0..(120 * 28) {
            let h = ap.scoop(&s, 0.0, 0.0);
            s.step(&h, |_| V3::ZERO, &lake, false);
            assert!(s.broken.is_none(), "broke on good touch at tick {tick}: {:?} sink={:.2}", s.broken, s.last_sink);
            if s.scooping {
                scoop_start.get_or_insert(tick);
                scoop_ticks += 1;
            }
            if s.water >= CAPACITY - 10.0 && full_at.is_none() {
                full_at = Some(tick);
            }
        }
        let scoop_s = f64::from(scoop_ticks) * DT;
        assert!(full_at.is_some(), "did not fill: got {:.0} L, scoop_s={scoop_s:.1}, tas={:.1} kt, height={:.1} m", s.water, s.tas() / KT, s.height);
        assert!((8.5..=14.5).contains(&scoop_s), "scoop time {scoop_s:.1} s outside ~10 s");
        // After lifting off full, verify climb over trees at the end of the lake (should reach > 25 m AGL).
        assert!(s.height > 20.0, "did not climb out loaded: height {:.1} m, tas {:.1} kt", s.height, s.tas() / KT);

        // Now level off and drop the entire 6,000 L load in 2 s: aeroplane must leap upward (> 1.25 G).
        for _ in 0..(120 * 4) {
            let h = ap.fly(&s, 0.0, 0.0, 95.0 * KT, 0.5);
            s.step(&h, |_| V3::ZERO, &lake, false);
        }
        let hold = ap.fly(&s, 0.0, 0.0, 95.0 * KT, 0.5);
        assert!(s.release());
        let mut peak_g = 1.0f64;
        let mut dropped = 0.0;
        let y0 = s.pos.y;
        let vy0 = s.vel.y;
        for _ in 0..(120 * 3) {
            if let Some(d) = s.step(&hold, |_| V3::ZERO, &lake, false) {
                dropped += d.litres_per_sec * DT;
            }
            peak_g = peak_g.max(s.g);
        }
        let climb_gain = s.pos.y - (y0 + vy0 * 3.0);
        assert!(dropped > 5_900.0 && s.water == 0.0, "dropped {dropped:.0} L");
        assert!(peak_g > 1.25 && climb_gain > 4.0, "did not leap up: peak_g={peak_g:.2} gain={climb_gain:.1}");
    }

    #[test]
    fn bad_water_touch_breaks_the_hull() {
        let lake = FlatLake { wet: true };
        // Steep 25-degree bank diving into water.
        let mut s = Scooper::new(
            Start { pos: v3(0.0, 6.0, 0.0), heading: 0.0, speed: 80.0 * KT, climb: deg(-10.0), flaps: 0.5, water: 0.0 },
            V3::ZERO,
            Atmosphere::Temperate,
        );
        s.att = Quat::from_heading_pitch_bank(0.0, deg(-8.0), deg(25.0));
        let h = Hands { throttle: 0.5, flaps: 0.5, ..Default::default() };
        for _ in 0..(120 * 3) {
            s.step(&h, |_| V3::ZERO, &lake, false);
            if s.broken.is_some() { break; }
        }
        assert_eq!(s.broken, Some(Broken::Water), "expected Broken::Water, got {:?}", s.broken);
    }

    #[test]
    fn deg_sanity() {
        assert!((guns_core::units::to_deg(cdeg(15.0)) - 15.0).abs() < 1e-6);
    }
}
