//! How a small two-seat jet trainer of about 1960 flies.
//!
//! There is no computer between the stick and the tail. A pull of the same strength does more the faster it goes; the
//! stick has to be trimmed for each speed; the wing shakes long before it gives up, and when it does the aircraft sinks
//! with its nose up instead of dropping it. Power comes seconds after it is asked for. All of that follows from forces
//! and moments worked out from published wind-tunnel tests: `data.rs` names them, and `tests/trainer.rs` sets the result
//! against published figures.
//!
//! [`Trainer`] takes the pilot's hands and feet as forces and lever positions. [`Help`] adds what a kinder aircraft
//! would have, dampers and a trim that follows by itself, through the same tail and nothing else.

pub mod data;
mod gear;
mod power;

pub use power::Engine;

use crate::air::{Air, Atmosphere, calibrated};
use crate::jet::{Jet, Worn};
use crate::wake::Outside;
use crate::helo::Below;
use data::*;
use guns_core::math::{G0, approach, asin, atan2, lag, lerp, sin_cos, smoothstep};
use guns_core::units::{deg, to_deg};
use guns_core::{DT, Quat, V3, v3};

/// What the pilot does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hands {
    /// How hard the stick is pulled back, -1..1 of what an arm can do, and moved right.
    pub pull: f64,
    pub roll: f64,
    /// Right pedal, -1..1.
    pub yaw: f64,
    /// Both throttles: 0 idle, 1 full dry power, above that the burners, up to 2.
    pub levers: [f64; 2],
    /// Trim switch held back or forward, -1..1.
    pub trim: f64,
    /// 0 up, 0.6 half, 1 full.
    pub flaps: f64,
    pub gear: bool,
    pub airbrake: bool,
    /// Wheel brakes, 0..1.
    pub brakes: f64,
}

impl Default for Hands {
    fn default() -> Hands {
        Hands { pull: 0.0, roll: 0.0, yaw: 0.0, levers: [0.6; 2], trim: 0.0, flaps: 0.0, gear: false, airbrake: false, brakes: 0.0 }
    }
}

/// Help that moves only the tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Help {
    /// Quietens the nose when it bobs.
    pub damp: bool,
    /// Trims whenever the stick is let go, for the path it is on.
    pub trim: bool,
}

/// How a flight begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub pos: V3,
    /// Over the ground.
    pub vel: V3,
    pub bank: f64,
    pub fuel_lb: f64,
    pub flaps: f64,
    pub gear: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Came down harder than its legs can take.
    Landing,
    /// Something other than its wheels touched.
    Body,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// How fast it came down against the surface, and slid across it, m/s.
    pub sink: f64,
    pub drift: f64,
}

/// The surfaces as they are, degrees: tail trailing edge up, right roll, trailing edge right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surfaces {
    pub tail: f64,
    pub ailerons: f64,
    pub rudder: f64,
    /// 0..1.
    pub flaps: f64,
    pub gear: f64,
    pub airbrake: f64,
}

#[derive(Clone, Debug)]
pub struct Trainer {
    pub day: Atmosphere,
    pub help: Help,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
    pub fuel_lb: f64,
    pub engines: [Engine; 2],
    pub surfaces: Surfaces,
    /// Where the tail rests with nobody on the stick at 1 G, degrees trailing edge up.
    pub trim: f64,
    /// How hard the stick pulls back at the hand, lb. The other way when it is pushed.
    pub stick_force: f64,

    pub velocity_in_air: V3,
    pub acceleration: V3,
    /// Load felt by the pilots, head to foot, and the most and least since the start.
    pub g: f64,
    pub g_range: [f64; 2],
    pub lift: f64,
    pub drag: f64,
    /// 0 smooth .. 1 as hard as it shakes.
    pub buffet: f64,
    pub squash: [f64; 3],
    pub touched: Option<Touch>,
    pub broken: Option<Broken>,
    /// The air behind somebody else, set before each tick by whoever knows who is near.
    pub outside: Outside,
    washed_pitch: f64,
    /// Seconds since there was a hand on the stick.
    let_go: f64,
    washed_yaw: f64,
    /// The load at the stick, which is ahead of the middle.
    at_the_stick: f64,
    ticks: u64,
}

/// Enough for the wheels and for the quick roll at speed.
const PARTS: usize = 2;
/// Lowest point of the wheels below the centre of gravity.
pub const STANDS: f64 = -LEGS[1].foot.y;

impl Trainer {
    /// Flying, trimmed for level flight at 1 G along the path given, or standing if it does not move.
    pub fn new(start: Start, wind: V3, day: Atmosphere, help: Help) -> Trainer {
        let through = start.vel - wind;
        let parked = start.vel.length() < 1.0;
        let mut t = Trainer {
            day,
            help,
            pos: start.pos,
            vel: start.vel,
            att: Quat::from_heading_pitch_bank(0.0, 0.0, 0.0),
            rates: V3::ZERO,
            fuel_lb: start.fuel_lb,
            engines: [Engine::idling(); 2],
            surfaces: Surfaces { flaps: start.flaps, gear: f64::from(u8::from(start.gear || parked)), ..Default::default() },
            trim: 1.5,
            stick_force: 0.0,
            velocity_in_air: through,
            acceleration: V3::ZERO,
            g: 1.0,
            g_range: [1.0; 2],
            lift: 0.0,
            drag: 0.0,
            buffet: 0.0,
            squash: [0.0; 3],
            touched: None,
            broken: None,
            outside: Outside::default(),
            washed_pitch: 0.0,
            let_go: 1.0,
            washed_yaw: 0.0,
            at_the_stick: 1.0,
            ticks: 0,
        };
        if !parked {
            t.settle(through, start.bank);
        }
        t
    }

    /// Find the angle, tail and power that hold this path.
    fn settle(&mut self, through: V3, bank: f64) {
        let (air, speed) = (self.air(), through.length());
        let mach = speed / air.sound;
        let press = 0.5 * air.density * speed * speed;
        let climb = asin((through.y / speed).clamp(-1.0, 1.0));
        let wanted = self.mass() * G0 * guns_core::math::cos(climb) / guns_core::math::cos(bank).max(0.2) / (press * AREA);
        let (mut low, mut high) = (-5.0, 16.0);
        for _ in 0..40 {
            let middle = 0.5 * (low + high);
            let tail = self.balance(middle, mach);
            if self.lift_at(middle, mach) - pitch::FROM_TAIL * deg(tail) < wanted { low = middle } else { high = middle }
        }
        let alpha = 0.5 * (low + high);
        self.trim = self.balance(alpha, mach);
        self.surfaces.tail = self.trim;
        self.att = Quat::from_heading_pitch_bank(through.heading(), climb, bank) * Quat::from_heading_pitch_bank(0.0, deg(alpha), 0.0);
        let needed = press * AREA * self.drag_at(self.lift_at(alpha, mach), mach) + self.mass() * G0 * guns_core::math::sin(climb);
        for e in &mut self.engines {
            e.settle(0.5 * needed / LBF, mach, air.density);
        }
    }

    /// The lever that keeps the engines where they are now.
    pub fn lever(&self) -> f64 {
        self.engines[0].lever()
    }

    pub fn mass(&self) -> f64 {
        DRY_KG + self.fuel_lb * guns_core::units::LB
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
    pub fn mach(&self) -> f64 {
        self.tas() / self.air().sound
    }
    /// Body angle to the air, radians, and the wind's from the right.
    pub fn alpha(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        atan2(-v.y, v.z)
    }
    pub fn beta(&self) -> f64 {
        let v = self.att.unrotate(self.velocity_in_air);
        asin((v.x / v.length().max(1.0)).clamp(-1.0, 1.0))
    }
    /// What the angle-of-attack gauge says: 0.6 for the approach, 1.0 at the stall.
    pub fn gauge(&self) -> f64 {
        if self.tas() < 25.0 { 0.0 } else { gauge(to_deg(self.alpha()), self.surfaces.flaps) }
    }
    pub fn on_ground(&self) -> bool {
        self.squash.iter().any(|s| *s > 0.0)
    }
    /// 155 knots with 1,000 lb of fuel and a knot for each hundred more, 15 faster without flaps [3, 4], m/s.
    pub fn approach_speed(&self) -> f64 {
        (155.0 + (self.fuel_lb - 1_000.0) / 100.0 + 15.0 * (1.0 - self.surfaces.flaps / 0.6).clamp(0.0, 1.0)) * guns_core::units::KT
    }
    pub fn place(&self, at: V3) -> V3 {
        self.pos + self.att.rotate(at)
    }
    fn moves(&self, at: V3) -> V3 {
        self.vel + self.att.rotate(turning(self.rates, at))
    }

    /// One tick of 1/120 s. `wind` gives the moving air at a place.
    pub fn step(&mut self, hands: &Hands, wind: impl Fn(V3) -> V3, below: &dyn Below) {
        self.ticks += 1;
        self.touched = None;
        if self.broken.is_some() {
            return self.wreck(below);
        }
        let (before, turned) = (self.vel, self.rates.y);
        let air = self.air();
        self.move_the_surfaces(hands, &air);
        let mach = self.mach();
        for (e, lever) in self.engines.iter_mut().zip(hands.levers) {
            e.step(if self.fuel_lb > 0.0 { lever } else { -1.0 }, DT);
        }
        self.fuel_lb = (self.fuel_lb - self.engines.iter().map(|e| e.flow(mach, air.density)).sum::<f64>() * DT / 3_600.0).max(0.0);
        for _ in 0..PARTS {
            self.part(hands, &wind, below, DT / PARTS as f64);
        }
        self.acceleration = (self.vel - before) * (1.0 / DT);
        self.g += ((self.acceleration + V3::UP * G0).dot(self.att.up()) / G0 - self.g) * lag(DT, 0.03);
        let felt = (self.acceleration + V3::UP * G0).dot(self.att.up()) / G0;
        self.at_the_stick = felt + (self.rates.y - turned) / DT * feel::AHEAD / G0;
        self.g_range = [self.g_range[0].min(self.g), self.g_range[1].max(self.g)];
        self.buffet = self.shakes();
        self.look_for_damage(below);
    }

    /// The stick is a spring that the trim moves, with a weight on it. The hand's force settles where they balance it.
    fn move_the_surfaces(&mut self, h: &Hands, air: &Air) {
        let s = &mut self.surfaces;
        s.gear = approach(s.gear, f64::from(u8::from(h.gear)), DT / travel::GEAR);
        s.flaps = approach(s.flaps, h.flaps.clamp(0.0, 1.0), DT / travel::FLAPS);
        s.airbrake = approach(s.airbrake, f64::from(u8::from(h.airbrake)), DT / travel::BRAKES);

        let impact = 0.5 * air.density * self.velocity_in_air.length_sq() / PSF;
        let pull = h.pull.clamp(-1.0, 1.0);
        self.stick_force = if pull >= 0.0 { pull * feel::PULL } else { pull * feel::PUSH };
        self.trim += h.trim.clamp(-1.0, 1.0) * feel::TRIM_RATE * DT;
        let grounded = self.squash.iter().any(|s| *s > 0.0);
        // Nobody trims on his back, or between two pulls.
        let upright = smoothstep(self.att.up().y, -0.2, 0.2);
        self.let_go = if pull.abs() < 0.04 { self.let_go + DT } else { 0.0 };
        if self.help.trim && self.let_go > 0.5 && !grounded && upright > 0.0 {
            // What the path would need, less what it gets: the tail is trimmed a little that way.
            let short = self.att.up().y.max(0.0) - self.g.clamp(-1.0, 4.0);
            let gentle = 60.0 / impact.max(40.0);
            self.trim += (short * 2.4 * gentle - to_deg(self.rates.y) * 0.05).clamp(-1.0, 1.0) * upright * feel::TRIM_RATE * DT;
        }
        self.trim = self.trim.clamp(-travel::TAIL.1, 0.8 * travel::TAIL.0);
        let weight = if grounded { 0.0 } else { feel::WEIGHT * (self.at_the_stick - 1.0) };
        let mut tail = self.trim + (self.stick_force - weight) / feel::SPRING;
        // Rates that come and go, such as a bobbing nose; a steady turn is let through.
        self.washed_pitch += (self.rates.y - self.washed_pitch) * lag(DT, 0.5);
        self.washed_yaw += (self.rates.z - self.washed_yaw) * lag(DT, 1.0);
        if self.help.damp {
            tail -= to_deg(self.rates.y - self.washed_pitch) * table(&damper::PITCH, impact);
        }
        let s = &mut self.surfaces;
        let tail = tail.clamp(-travel::TAIL.1, travel::TAIL.0);
        s.tail = approach(s.tail, s.tail + (tail - s.tail) * lag(DT, 0.03), travel::TAIL_RATE * DT);
        s.ailerons = approach(s.ailerons, s.ailerons + (h.roll.clamp(-1.0, 1.0) * travel::AILERONS - s.ailerons) * lag(DT, 0.03), travel::AILERON_RATE * DT);
        let most = lerp(travel::RUDDER.0, travel::RUDDER.1, smoothstep(s.gear, 0.6, 0.9));
        let damped = -to_deg(self.rates.z - self.washed_yaw) * table(&damper::YAW, impact) * 0.5;
        let rudder = (h.yaw.clamp(-1.0, 1.0) * most + damped.clamp(-4.0, 4.0)).clamp(-travel::RUDDER.1, travel::RUDDER.1);
        s.rudder = approach(s.rudder, s.rudder + (rudder - s.rudder) * lag(DT, 0.04), travel::RUDDER_RATE * DT);
    }

    /// Lift of wing and body at an angle in degrees, without the tail's part.
    fn lift_at(&self, alpha: f64, mach: f64) -> f64 {
        let most = table(&pitch::MOST, mach);
        let x = (alpha - pitch::NO_LIFT) * table(&pitch::SLOPE, mach) / most;
        let clean = if x >= 0.0 { table(&pitch::LIFT, x) } else { -0.85 * table(&pitch::LIFT, -x) };
        let (near, far) = pitch::FLAPS;
        clean * most + self.surfaces.flaps * lerp(near, far, smoothstep(alpha, 7.0, 15.0)) * smoothstep(alpha, -20.0, -4.0)
            // Past the stall they have nothing left to work with.
            * (1.0 - smoothstep(alpha, 13.0, 17.0))
    }

    fn drag_at(&self, lift: f64, mach: f64) -> f64 {
        let s = &self.surfaces;
        // Lift from the flaps does not strain the wing in the same way.
        let strain = lift.abs() - 0.20 * s.flaps;
        table(&pitch::DRAG, mach) + pitch::INDUCED * lift * lift + table(&pitch::PARTED, strain)
            + pitch::GEAR * s.gear + pitch::FLAP_DRAG * s.flaps * s.flaps * s.flaps + pitch::BRAKES * s.airbrake
    }

    /// Pitching moment without the tail's setting, at an angle in degrees.
    fn steadies(alpha: f64, mach: f64) -> f64 {
        let (from, hard) = pitch::BREAK;
        table(&pitch::STABILITY, mach) * deg(alpha - pitch::NO_LIFT) + hard * deg((alpha - from).clamp(0.0, 12.0)) + 0.6 * deg((-alpha - 10.0).clamp(0.0, 15.0))
    }

    /// Tail setting that holds an angle, degrees trailing edge up.
    fn balance(&self, alpha: f64, mach: f64) -> f64 {
        to_deg(Self::steadies(alpha, mach) / table(&pitch::TAIL, mach))
    }

    fn part(&mut self, hands: &Hands, wind: &impl Fn(V3) -> V3, below: &dyn Below, dt: f64) {
        let air = self.air();
        self.velocity_in_air = self.vel - wind(self.pos);
        let v = self.att.unrotate(self.velocity_in_air);
        let speed = v.length();
        let (mut force, mut moment) = (V3::ZERO, V3::ZERO);
        if speed > 3.0 {
            (force, moment) = self.flow(v, speed, &air, below);
        }
        let mach = speed / air.sound;
        for (e, side) in self.engines.iter().zip([-1.0, 1.0]) {
            let push = v3(0.0, 0.0, e.thrust(mach, air.density) * LBF);
            force += push;
            moment += arm(v3(side * engine::ARM, 0.0, -4.5), push);
        }
        if self.surfaces.gear > 0.98 {
            for i in 0..LEGS.len() {
                let at = LEGS[i].foot;
                let (f, touch) = gear::leg(&LEGS[i], self.place(at), self.moves(at), &self.att, hands, below, &mut self.squash[i]);
                if let Some(t) = touch
                    && self.touched.is_none_or(|old| old.sink < t.sink)
                {
                    self.touched = Some(t);
                }
                let f = self.att.unrotate(f);
                force += f;
                moment += arm(at, f);
            }
        } else {
            self.squash = [0.0; 3];
        }
        self.vel += ((self.att.rotate(force) + self.outside.force) * (1.0 / self.mass()) - V3::UP * G0) * dt;
        self.pos += self.vel * dt;
        self.turn(moment + self.outside.moment, dt);
    }

    /// Roll rate that full aileron comes to at this speed, rad/s.
    pub fn quickest_roll(&self) -> f64 {
        let (mach, press) = (self.mach(), 0.5 * self.air().density * self.velocity_in_air.length_sq());
        let bites = (table(&roll::AILERON, mach) * (1.0 - press / roll::TWIST)).max(0.004);
        bites / -table(&roll::DAMPING, mach) * deg(travel::AILERONS) * self.tas().max(30.0) / (0.5 * SPAN)
    }

    /// Most G before the gauge says so much, or before something bends.
    pub fn most_g(&self, reading: f64) -> f64 {
        let press = 0.5 * self.air().density * self.velocity_in_air.length_sq();
        // The gauge undone.
        let alpha = lerp((reading - 0.055) / 0.069, (reading - 0.15) / 0.0745, self.surfaces.flaps);
        (0.95 * self.lift_at(alpha, self.mach()) * press * AREA / (self.mass() * G0)).min(MOST_G)
    }

    /// Both throttles, 0 to 2, for this much push from the two engines together, lb.
    pub fn lever_for(&self, push: f64) -> f64 {
        let (mach, density) = (self.mach(), self.air().density);
        let mut e = self.engines[0];
        e.settle(0.5 * push, mach, density);
        let dry = Engine { speed: 1.0, burner: 0.0, ..e }.thrust(mach, density);
        let lit = Engine { speed: 1.0, burner: 1.0, ..e }.thrust(mach, density);
        if 0.5 * push <= dry { (Engine { burner: 0.0, ..e }).lever() } else { 1.0 + ((0.5 * push - dry) / (lit - dry).max(1.0)).clamp(0.0, 1.0) }
    }

    /// Put this aircraft in a jet's place, for everybody who knows only jets: where it is, how it moves, what it can do.
    pub fn stand_in(&self, jet: &mut Jet) {
        jet.worn = Some(Worn {
            approach: self.approach_speed(),
            corner: 330.0 * guns_core::units::KT,
            rotate: 145.0 * guns_core::units::KT,
            // As hard as an instructor pulls with a student in front of him.
            pull: self.most_g(0.70).min(4.2),
            on_speed: deg(lerp(7.9, 6.0, self.surfaces.flaps)),
            stands: [STANDS, -LEGS[1].foot.z],
        });
        jet.take_after(self.pos, self.vel, self.att, self.rates, self.velocity_in_air);
        jet.mass = self.mass();
        (jet.g, jet.lift_g) = (self.g, self.lift / (self.mass() * G0));
        jet.gear.leg = self.surfaces.gear;
        jet.gear.door = 0.0;
        jet.brake = self.surfaces.airbrake;
        (jet.leading_flap, jet.nozzle) = (0.0, 0.0);
        jet.spool = 0.5 * (self.engines[0].lever() + self.engines[1].lever());
        jet.buffet = self.buffet > 0.3;
    }

    /// What the air does to it: force and moment in body axes.
    fn flow(&mut self, v: V3, speed: f64, air: &Air, below: &dyn Below) -> (V3, V3) {
        let press = 0.5 * air.density * speed * speed;
        let mach = speed / air.sound;
        let (a, b) = (atan2(-v.y, v.z), asin((v.x / speed).clamp(-1.0, 1.0)));
        let alpha = to_deg(a);
        let V3 { x: p, y: q, z: r } = self.rates;
        let (over_c, over_b) = (0.5 * CHORD / speed, 0.5 * SPAN / speed);
        let s = self.surfaces;
        let (tail, ailerons, rudder) = (deg(s.tail), deg(s.ailerons), deg(s.rudder));

        // Within a span of the ground the air under the wing has nowhere to go.
        let high = (self.pos.y - STANDS - below.under(self.pos).height).max(0.0) / SPAN;
        let near = 1.0 - smoothstep(high, 0.0, 0.9);
        let lift = self.lift_at(alpha, mach) * (1.0 + 0.10 * near) + pitch::FROM_Q * q * over_c - pitch::FROM_TAIL * tail;
        let drag = self.drag_at(lift, mach) - 0.45 * near * pitch::INDUCED * lift * lift + 0.10 * b.abs() + lerp(pitch::STALLED.3, pitch::STALLED.2, self.surfaces.flaps) * smoothstep(alpha, pitch::STALLED.0, pitch::STALLED.1) + smoothstep(alpha.abs(), 18.0, 70.0) * 0.9;
        let side = roll::SIDE * b - roll::SIDE_RUDDER * rudder;
        (self.lift, self.drag) = (lift * press * AREA, drag * press * AREA);

        // Past the buffet the wing no longer steadies the roll, and the aileron and fin lose their hold. A big roll
        // still damps itself, so it rocks and does not run away.
        let lost = smoothstep(alpha, 11.5, 16.5);
        let hold = 1.0 - 0.75 * smoothstep(alpha.abs(), 11.0, 20.0);
        let blind = 1.0 - 0.75 * smoothstep(alpha.abs(), 15.0, 26.0);
        let (spin, swing) = (p * over_b, r * over_b);
        let damped = table(&roll::DAMPING, mach) * (1.0 - 2.2 * lost) * spin - 9.0 * lost * spin * spin.abs();
        let l = (table(&roll::DIHEDRAL, mach) + table(&roll::DIHEDRAL_ALPHA, mach) * alpha.clamp(-5.0, 13.0)) * b
            + damped
            + (table(&roll::FROM_YAW, mach) + roll::FROM_YAW_ALPHA * alpha.clamp(-5.0, 14.0)) * swing
            + table(&roll::AILERON, mach) * (1.0 - press / roll::TWIST).max(-0.2) * hold * ailerons
            - roll::FROM_RUDDER * rudder * blind;
        let n = table(&yaw::STABILITY, mach) * blind * b + table(&yaw::DAMPING, mach) * swing + yaw::FROM_ROLL * spin * (1.0 - lost)
            + (yaw::AILERON.0 + yaw::AILERON.1 * alpha.clamp(0.0, 20.0)) * ailerons
            - table(&yaw::RUDDER, mach) * blind * rudder;
        // The tail stalls too.
        let bites = 1.0 - 0.35 * smoothstep(alpha.abs(), 16.0, 30.0);
        let m = Self::steadies(alpha, mach) - table(&pitch::TAIL, mach) * tail * bites + table(&pitch::DAMPING, mach) * q * over_c;

        // Air that has come off the wing beats on one side and then the other.
        let beat = |rate: f64| guns_core::math::sin(self.ticks as f64 * DT * rate);
        let l = l + 0.005 * smoothstep(alpha, 10.0, 14.0) * (beat(9.7) + beat(15.1) + beat(23.9));

        let (sa, ca) = sin_cos(a);
        let force = v3(side, lift * ca + drag * sa, lift * sa - drag * ca) * (press * AREA);
        (force, v3(l * SPAN, m * CHORD, n * SPAN) * (press * AREA))
    }

    fn turn(&mut self, m: V3, dt: f64) {
        let size = self.mass() / REFERENCE_KG;
        // Fuel lies along the body, near the middle.
        let (ix, iy, iz) = (IXX * size, IYY * lerp(1.0, size, 0.5), IZZ * lerp(1.0, size, 0.5));
        let V3 { x: p, y: q, z: r } = self.rates;
        self.rates += v3((m.x + (iy - iz) * q * r) / ix, (m.y + (iz - ix) * p * r) / iy, (m.z + (ix - iy) * p * q) / iz) * dt;
        let about = v3(-self.rates.y, self.rates.z, -self.rates.x);
        let spin = Quat::new(0.0, about.x, about.y, about.z);
        self.att = self.att.plus((self.att * spin).scale(0.5 * dt)).normalized();
    }

    /// The gauge says when: a tremble from 0.55 slowly and from 0.4 at 400 knots, plain at 0.7, and a jump at 0.8 to a
    /// heavy slow beat [4].
    fn shakes(&self) -> f64 {
        let (u, cas) = (self.gauge(), self.cas());
        let from = lerp(0.55, 0.40, smoothstep(cas, 80.0, 206.0));
        (0.12 * smoothstep(u, from, from + 0.10) + 0.22 * smoothstep(u, from + 0.10, 0.76) + 0.66 * smoothstep(u, 0.77, 0.98)) * smoothstep(cas, 35.0, 60.0)
    }

    fn look_for_damage(&mut self, below: &dyn Below) {
        if self.touched.is_some_and(|t| t.sink > BREAKS) {
            self.broken = Some(Broken::Landing);
        }
        const EDGES: [V3; 6] =
            [v3(0.0, -0.2, 7.2), v3(0.0, -0.75, 0.0), v3(0.0, -0.10, -6.3), v3(0.0, 3.1, -5.8), v3(-3.85, -0.35, -0.6), v3(3.85, -0.35, -0.6)];
        for p in EDGES {
            let at = self.place(p);
            let under = below.under(at);
            if at.y < under.height {
                self.broken.get_or_insert(if under.wet { Broken::Water } else { Broken::Body });
            }
        }
        if !self.pos.is_finite() || !self.rates.is_finite() {
            self.broken = Some(Broken::Body);
        }
    }

    /// Slides to a stop where it fell.
    fn wreck(&mut self, below: &dyn Below) {
        self.vel *= 1.0 - lag(DT, 0.8);
        self.vel.y -= G0 * DT;
        self.rates *= 1.0 - lag(DT, 0.2);
        self.pos += self.vel * DT;
        let rest = below.under(self.pos).height + 0.8;
        if self.pos.y < rest {
            (self.pos.y, self.vel.y) = (rest, 0.0);
        }
    }
}

/// Moment about the centre of gravity of a force at a place, both in body axes: roll right, pitch up and yaw right.
fn arm(at: V3, f: V3) -> V3 {
    v3(at.y * f.x - at.x * f.y, at.z * f.y - at.y * f.z, at.z * f.x - at.x * f.z)
}

/// How a place on the body moves because the body turns.
fn turning(rates: V3, at: V3) -> V3 {
    v3(-rates.y, rates.z, -rates.x).cross(at)
}
