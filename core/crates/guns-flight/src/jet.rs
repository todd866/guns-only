//! The jet, moved on by one tick at a time.

use crate::air::{Air, Atmosphere, KT_PER_MPS, SEA_LEVEL_DENSITY, calibrated};
use crate::f22::*;
use crate::forces::{Change, Command, Flow, Held, Motion, Shape, g_window};
use crate::frame::Frame;
use crate::gear::LOCKED;
use crate::wake::Outside;
use crate::{Gear, Handling};
use guns_core::math::{G0, approach, asin, atan2, lag, sin_cos, smoothstep, wrap_pi};
use guns_core::units::{LB, to_deg};
use guns_core::{DT, Quat, V3};

/// How a flight begins. The attitude is worked out: level flight at 1 G, banked as given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pos: V3,
    /// Over the ground.
    pub vel: V3,
    pub bank: f64,
    pub mass: f64,
    /// Power lever, with the engines already settled at it.
    pub lever: f64,
}

#[derive(Clone, Debug)]
pub struct Jet {
    pub law: Handling,
    /// The aircraft itself. The laws may be changed for a moment, as when the jet pulls itself out; the aircraft stays.
    pub frame: &'static Frame,
    pub day: Atmosphere,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
    pub mass: f64,
    /// Pounds left, or `None` for a tank that never empties.
    pub fuel: Option<f64>,
    pub gear: Gear,

    /// Bank as reported to the pilot. Its own follower, re-measured from the horizon every tick.
    pub bank: f64,
    /// Straight up as seen along the flight path; carried along when that points up or down.
    pub lift_up: V3,
    /// What the engines are giving, in lever units.
    pub spool: f64,
    pub nozzle: f64,
    pub brake: f64,
    /// The pilot has the speed brake, out or in. Otherwise it comes out by itself at idle.
    pub brake_out: Option<bool>,
    pub leading_flap: f64,
    /// The wind as the jet feels it, with gusts shorter than itself averaged away.
    wind: Option<V3>,

    /// Through the air, not over the ground.
    pub velocity_in_air: V3,
    pub shape: Shape,
    pub thrust: f64,
    /// Load felt by the pilot, head to foot.
    pub g: f64,
    /// Load carried by the wing alone.
    pub lift_g: f64,
    /// Close enough to a limit to shake.
    pub buffet: bool,
    buffet_for: f64,
    /// What the air behind somebody else is doing to it. Whoever knows who is near sets it before each tick.
    pub outside: Outside,
    /// Another aircraft is flown in this one's place, and these are its figures: see [`crate::trainer::Trainer::stand_in`].
    pub worn: Option<Worn>,
    /// What battle damage has done to it. Nothing, until something strikes it.
    pub wounds: Wounds,
}

/// Battle damage, as the engines and the air feel it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wounds {
    /// The share of its thrust the engines no longer give, 0 none .. 1 all of it.
    pub lost: f64,
    /// What the holes add to the drag of the whole aircraft.
    pub drag: f64,
}

/// What another aircraft can do, for whoever asks the jet. Speeds are calibrated, m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub approach: f64,
    /// Where it turns best, and where its nose comes up on the take-off.
    pub corner: f64,
    pub rotate: f64,
    /// Most G a pull gives now.
    pub pull: f64,
    /// Angle to land at, radians.
    pub on_speed: f64,
    /// Height of its middle over its main wheels, and how far behind the middle they are.
    pub stands: [f64; 2],
}

/// Steeper than this the horizon no longer says which way is up.
const NEAR_VERTICAL: f64 = 0.94;

impl Jet {
    pub fn new(start: Start, wind: V3, day: Atmosphere, law: Handling) -> Jet {
        let Start { pos, vel, bank, mass, lever } = start;
        let along = vel.unit_or(V3::FORWARD);
        let lift_up = V3::UP.reject(along).unit_or(-V3::FORWARD);
        let right = lift_up.cross(along).unit();
        let (sb, cb) = sin_cos(bank);
        let lift = (lift_up * cb + right * sb).unit();
        let q = 0.5 * day.at(pos.y).density * vel.length_sq();
        let alpha = law.alpha_for(mass * G0 / (q * law.frame().wing_area).max(1e-6), 0.0);
        let (sa, ca) = sin_cos(alpha);
        let forward = (along * ca + lift * sa).unit();
        let up = (lift * ca - along * sa).unit();
        let mut jet = Jet {
            law,
            frame: law.frame(),
            day,
            pos,
            vel,
            att: Quat::from_axes(up.cross(forward).unit(), up, forward),
            rates: V3::ZERO,
            mass,
            fuel: None,
            gear: Gear::default(),
            bank,
            lift_up,
            spool: lever.clamp(0.0, LEVER_MAX),
            nozzle: 0.0,
            brake: 0.0,
            brake_out: None,
            leading_flap: 0.0,
            wind: None,
            velocity_in_air: vel - wind,
            shape: Shape::default(),
            thrust: 0.0,
            g: 1.0,
            lift_g: 1.0,
            buffet: false,
            buffet_for: 0.0,
            outside: Outside::default(),
            worn: None,
            wounds: Wounds::default(),
        };
        jet.thrust = law.thrust(jet.frame, jet.spool, jet.mach(), &jet.air());
        jet
    }

    pub fn air(&self) -> Air {
        self.day.at(self.pos.y)
    }
    pub fn tas(&self) -> f64 {
        self.velocity_in_air.length()
    }
    pub fn mach(&self) -> f64 {
        self.tas() / self.air().sound
    }
    /// Calibrated airspeed, m/s.
    pub fn cas(&self) -> f64 {
        calibrated(self.tas(), &self.air())
    }
    pub fn dynamic_pressure(&self) -> f64 {
        0.5 * self.air().density * self.velocity_in_air.length_sq()
    }
    /// Direction of travel through the air.
    pub fn along(&self) -> V3 {
        self.velocity_in_air.unit_or(self.vel.unit_or(self.att.forward()))
    }
    pub fn alpha(&self) -> f64 {
        let v = self.along();
        atan2(-v.dot(self.att.up()), v.dot(self.att.forward()))
    }
    pub fn beta(&self) -> f64 {
        asin(self.along().dot(self.att.right()))
    }

    /// Legs down and locked.
    pub fn gear_locked(&self) -> bool {
        self.gear.indication() == guns_core::frame::GearIndication::Down
    }

    /// Calibrated airspeed, m/s, at which the wing carries the jet at the angle of attack it lands at. It
    /// falls with the jet's weight, which is why the angle is what a pilot flies.
    pub fn approach_speed(&self) -> f64 {
        if let Some(w) = &self.worn {
            return w.approach;
        }
        (2.0 * self.mass * G0 / (SEA_LEVEL_DENSITY * self.frame.wing_area * self.law.cl(self.law.on_speed(), 0.0))).sqrt()
    }

    /// Angle of attack to land at, radians.
    pub fn on_speed(&self) -> f64 {
        self.worn.map_or_else(|| self.law.on_speed(), |w| w.on_speed)
    }

    /// Lift and drag of the jet with its nose raised by `pitch` and rolling along level ground, newtons.
    pub fn lift_and_drag_on_wheels(&self, pitch: f64) -> (f64, f64) {
        let force = self.dynamic_pressure() * self.frame.wing_area;
        (force * self.law.cl(pitch, 0.0), force * (self.law.cd(pitch, self.mach(), 0.0) + self.shape.drag))
    }

    /// The engines, brake and flaps alone, for a jet whose wheels carry it.
    pub fn run_engines(&mut self, lever: f64) {
        self.engine(lever);
        self.automatic_surfaces(lever);
        self.burn();
        // Idling engines still drive the pumps.
        self.gear.step(self.running());
    }

    /// Take up a place, speed and attitude that something else has worked out, at rest in turn and 1 G.
    pub fn settle(&mut self, wind: V3) {
        self.rates = V3::ZERO;
        self.velocity_in_air = self.vel - wind;
        self.wind = Some(wind);
        self.lift_up = V3::UP.reject(self.vel.unit_or(self.att.forward())).unit_or(V3::UP);
        self.bank = 0.0;
        (self.g, self.lift_g, self.nozzle) = (1.0, 1.0, 0.0);
        (self.buffet, self.buffet_for) = (false, 0.0);
    }

    /// Be where another aircraft is that is flown in this one's place, and move as it does.
    pub(crate) fn take_after(&mut self, pos: V3, vel: V3, att: Quat, rates: V3, through: V3) {
        let motion = |j: &Jet| Motion { pos: j.pos, vel: j.vel, bank: j.bank, att: j.att, rates: j.rates };
        let start = motion(self);
        (self.pos, self.vel, self.att, self.rates, self.velocity_in_air) = (pos, vel, att, rates, through);
        self.wind = Some(vel - through);
        self.carry_lift_up(&start, &motion(self));
        // The bank follows the wings and not a sum of its own.
        self.bank = self.lift_bank();
    }

    fn running(&self) -> bool {
        self.fuel.is_none_or(|lb| lb > 0.0)
    }

    /// From now on by these laws, and in the aircraft that goes with them. The fuel stays what it was.
    pub fn fly_by(&mut self, law: Handling) {
        self.mass += law.frame().empty_kg - self.frame.empty_kg;
        (self.law, self.frame) = (law, law.frame());
    }

    /// One tick of 1/120 s. `wind` gives the moving air at a place.
    pub fn step(&mut self, command: &Command, wind: impl Fn(V3) -> V3) {
        self.step_with_coordination(command, wind, false);
    }

    /// Use roll coordination in a manoeuvring fight, including for the other pilot.
    pub fn step_with_coordination(&mut self, command: &Command, wind: impl Fn(V3) -> V3, coordinate: bool) {
        if let Some(lb) = self.fuel {
            self.mass = self.frame.empty_kg + lb * LB;
        }
        self.engine(command.lever);
        self.automatic_surfaces(command.lever);

        let felt = match self.wind {
            None => wind(self.pos),
            Some(before) => before.lerp(wind(self.pos), lag(DT, 12.0 / self.vel.length().max(20.0))),
        };
        self.wind = Some(felt);

        let start = Motion { pos: self.pos, vel: self.vel, bank: self.bank, att: self.att, rates: self.rates };
        let day = self.day;
        let mut held = Held {
            coordinate: coordinate && self.law == Handling::Corrected && command.alpha.is_none(),
            law: self.law,
            frame: self.frame,
            command,
            lift_up: self.lift_up,
            wind: felt,
            thrust: self.thrust,
            shape: self.shape,
            nozzle: self.nozzle,
            mass: self.mass,
            outside: self.outside,
        };
        let target = held.nozzle_target(&start, &Flow::new(&start, felt, &day.at(start.pos.y)));
        self.nozzle = approach(self.nozzle, target, NOZZLE_RATE * DT);
        held.nozzle = self.nozzle;

        let end = runge_kutta(&start, |m| held.change(m, &day.at(m.pos.y)));
        self.carry_lift_up(&start, &end);
        (self.pos, self.vel, self.att, self.rates) = (end.pos, end.vel, end.att, end.rates);

        held.lift_up = self.lift_up;
        let air = self.air();
        let flow = Flow::new(&end, felt, &air);
        let forces = held.forces(&flow);
        self.velocity_in_air = flow.velocity;
        self.lift_g = forces.lift_g;
        self.g = (forces.acceleration + V3::UP * G0).dot(end.att.up()) / G0;
        self.feel_buffet(command.g, flow.q);

        self.burn();
        // Idling engines still drive the pumps.
        self.gear.step(self.running());
    }

    fn engine(&mut self, lever: f64) {
        if !self.running() {
            // A flame-out takes the thrust at once; the fans then run down.
            self.spool -= self.spool * lag(DT, SPOOL_DOWN);
            self.thrust = 0.0;
            return;
        }
        let lever = lever.clamp(0.0, LEVER_MAX);
        self.spool += (lever - self.spool) * lag(DT, if lever > self.spool { SPOOL_UP } else { SPOOL_DOWN });
        self.thrust = self.law.thrust(self.frame, self.spool, self.mach(), &self.air()) * (1.0 - self.wounds.lost);
    }

    /// The speed brake comes out when it is asked for, or by itself at idle for somebody with no hand for it. And the leading edge droops when slow and nose-high.
    fn automatic_surfaces(&mut self, lever: f64) {
        let out = self.brake_out.unwrap_or(lever < 0.08) && self.gear.leg <= LOCKED;
        let (target, tau) = if out { (1.0, 0.50) } else { (0.0, 0.30) };
        self.brake = (self.brake + (target - self.brake) * lag(DT, tau)).clamp(0.0, 1.0);
        let slow = 1.0 - smoothstep(self.cas() * KT_PER_MPS, 250.0, 300.0);
        self.leading_flap = slow * smoothstep(to_deg(self.alpha()), 4.0, 12.0);
        self.shape = Shape {
            drag: GEAR_DRAG * self.gear.leg + BRAKE_DRAG * self.brake + self.wounds.drag,
            // The corrected lift curve already has the flap in it.
            flap: if self.law == Handling::Original { FLAP_LIFT * self.leading_flap } else { 0.0 },
        };
    }

    /// Keep "straight up" at right angles to the flight path, and measure the bank from it.
    fn carry_lift_up(&mut self, start: &Motion, end: &Motion) {
        let along = end.vel.unit_or(start.vel.unit_or(V3::FORWARD));
        let carried = self.lift_up.reject(along);
        self.lift_up = if carried.length() < 1e-6 { V3::FORWARD.reject(along).unit_or(V3::RIGHT) } else { carried.unit() };
        let right = self.lift_up.cross(along).unit();
        if along.y.abs() < NEAR_VERTICAL {
            let up = V3::UP.reject(along).unit();
            let (sb, cb) = sin_cos(end.bank);
            let lift = self.lift_up * cb + right * sb;
            self.bank = atan2(lift.dot(up.cross(along).unit()), lift.dot(up));
            self.lift_up = up;
        } else {
            let lift = end.att.up().reject(along);
            self.bank = if lift.length() < 1e-9 { end.bank } else { atan2(lift.dot(right), lift.dot(self.lift_up)) };
        }
    }

    /// Shaking starts near the limit of what is asked for, and is slow to stop.
    fn feel_buffet(&mut self, g: f64, q: f64) {
        let (most, least) = g_window(self.law, self.frame, self.mass, q, self.shape.flap);
        let share = |limit: f64| if limit.abs() > 1e-6 { g / limit } else { 0.0 };
        let near = share(most).max(share(least));
        let want = if self.buffet { near > 0.80 } else { near >= 0.86 };
        self.buffet_for = if want == self.buffet { 0.0 } else { self.buffet_for + DT };
        if self.buffet_for >= if want { 0.075 } else { 0.18 } {
            self.buffet = want;
            self.buffet_for = 0.0;
        }
    }

    fn burn(&mut self) {
        let Some(lb) = &mut self.fuel else { return };
        if *lb > 0.0 {
            let burner = ((self.spool - 1.0) / (LEVER_MAX - 1.0)).clamp(0.0, 1.0);
            let per_minute = match self.law {
                Handling::Original => {
                    let [idle, dry, wet] = FUEL_FLOW;
                    idle + (dry - idle) * self.spool.clamp(0.0, 1.0) + (wet - dry) * burner
                }
                Handling::Corrected => BURN_IDLE.max((BURN_DRY + (BURN_WET - BURN_DRY) * burner) * self.thrust),
            };
            *lb = (*lb - per_minute * DT / 60.0).max(0.0);
        }
        self.mass = self.frame.empty_kg + *lb * LB;
    }
}

/// Classical fourth-order Runge-Kutta over one tick.
fn runge_kutta(start: &Motion, change: impl Fn(&Motion) -> Change) -> Motion {
    let after = |c: &Change, h: f64| Motion {
        pos: start.pos + c.pos * h,
        vel: start.vel + c.vel * h,
        bank: start.bank + c.bank * h,
        att: start.att.plus(c.att.scale(h)),
        rates: start.rates + c.rates * h,
    };
    let a = change(start);
    let b = change(&after(&a, DT / 2.0));
    let c = change(&after(&b, DT / 2.0));
    let d = change(&after(&c, DT));
    let end = after(
        &Change {
            pos: a.pos + (b.pos + c.pos) * 2.0 + d.pos,
            vel: a.vel + (b.vel + c.vel) * 2.0 + d.vel,
            bank: a.bank + 2.0 * (b.bank + c.bank) + d.bank,
            att: a.att.plus(b.att.plus(c.att).scale(2.0)).plus(d.att),
            rates: a.rates + (b.rates + c.rates) * 2.0 + d.rates,
        },
        DT / 6.0,
    );
    Motion { bank: wrap_pi(end.bank), att: end.att.normalized(), ..end }
}
