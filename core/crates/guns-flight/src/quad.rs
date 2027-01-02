//! A small quadcopter: four motors, four propellers in rings, and a computer that keeps it upright.
//!
//! It has nothing to steer with but the speed of its propellers. Two turn one way and two the other, so more of one pair
//! turns the nose; more of one side leans it, and where it leans it goes. Without a computer nobody could fly it, so the
//! computer here is part of the aircraft: it reads how fast the thing turns and shares out the thrust again at every tick.
//! Everything a player asks for goes through that. The scale of it, light and strong with motors that answer at once, is
//! what makes it quick; nothing of a big helicopter's rotor matters here, so that model is not used.
//!
//! It carries a camera and nothing else. The numbers are those of a small camera drone in general, and of no make.

use guns_core::math::{G0, approach, lag, sq};
use guns_core::{DT, Quat, V3, v3};

/// Kilograms, and metres from its middle to the outside of a ring.
pub const MASS: f64 = 0.42;
pub const ROUND: f64 = 0.13;
/// Height of its middle over its feet.
pub const FEET: f64 = 0.045;
/// Sideways and along from the middle to each motor.
const ARM: f64 = 0.075;
/// Newtons that one motor can give, which is four times its weight for all four.
const MOST: f64 = MASS * G0;
/// What a propeller drags round with it for each newton that it lifts, metres.
const TWIST: f64 = 0.016;
/// How it resists being turned about its three axes, kg m2.
const HEFT: V3 = v3(0.0011, 0.0019, 0.0011);
/// Seconds for a motor to get most of the way to a new speed.
const SPOOL: f64 = 0.028;
/// Drag, for each metre a second and for its square.
const DRAG: [f64; 2] = [0.11, 0.007];

/// The farthest that it leans by itself, radians, and how fast that sends it, m/s.
pub const LEAN: f64 = 0.72;
pub const FAST: f64 = 12.0;
const CLIMB: f64 = 4.5;
const SINK: f64 = 3.0;
/// How fast its nose goes round, radians a second.
const ROUND_IT: f64 = 3.4;
/// And how fast it rolls and pitches when it is flown by hand.
const FLICK: f64 = 8.5;

/// What a particular quadcopter weighs, how wide it is, and how hard its computer holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub mass: f64,
    pub round: f64,
    pub feet: f64,
    pub arm: f64,
    /// Newtons that one motor can give.
    pub most: f64,
    pub twist: f64,
    pub heft: V3,
    pub spool: f64,
    pub drag: [f64; 2],
    pub fast: f64,
    pub climb: f64,
    pub sink: f64,
    pub round_it: f64,
    pub flick: f64,
    /// Greatest sideways acceleration the level computer asks for, m/s^2.
    pub lean_accel: f64,
    pub vel_gain: f64,
    pub alt_gain: f64,
    pub att_gain: f64,
    pub rate_time: f64,
    /// Holds its place over the ground and leans into steady wind or a pull when hands are off.
    pub holds_spot: bool,
}

impl Spec {
    /// The small hangar drone.
    pub const SMALL: Spec = Spec {
        mass: MASS, round: ROUND, feet: FEET, arm: ARM, most: MOST, twist: TWIST, heft: HEFT, spool: SPOOL,
        drag: DRAG, fast: FAST, climb: CLIMB, sink: SINK, round_it: ROUND_IT, flick: FLICK,
        lean_accel: G0 * 0.88, vel_gain: 3.4, alt_gain: 6.0, att_gain: 11.0, rate_time: 0.040, holds_spot: false,
    };

    /// A 1.1 m, 14 kg firefighting drone: heavier and calmer, and holds its place in wind.
    pub const FIRE: Spec = Spec {
        mass: 14.0, round: 0.55, feet: 0.34, arm: 0.27, most: 14.0 * G0 * 0.85, twist: 0.045,
        heft: v3(0.48, 0.86, 0.48), spool: 0.065, drag: [1.1, 0.32], fast: 11.5, climb: 3.8, sink: 2.8,
        round_it: 2.2, flick: 4.5, lean_accel: G0 * 0.62, vel_gain: 2.4, alt_gain: 4.2, att_gain: 7.5,
        rate_time: 0.065, holds_spot: true,
    };

    /// The same fire drone carrying a lighter or heavier load, kilograms altogether.
    pub fn fire_mass(mass: f64) -> Spec {
        let ratio = (mass / Self::FIRE.mass).clamp(0.45, 2.2);
        Spec { mass: mass.max(4.0), heft: Self::FIRE.heft * (0.65 + 0.35 * ratio), ..Self::FIRE }
    }
}

/// What is asked of it for one tick: by a hand, a script or another computer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// It keeps itself level, its height and its place. Each of these is a share of its fastest, to its own right, ahead, up,
    /// and round to the right.
    Go { right: f64, ahead: f64, climb: f64, turn: f64 },
    /// It keeps nothing. How fast to roll right, pitch up and turn right, and how much thrust from none to all, 0..1.
    Rates { roll: f64, pitch: f64, turn: f64, thrust: f64 },
    /// Motors stopped.
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Right, up and ahead in its own axes, radians a second. Left-handed: positive about `right` puts the nose down.
    pub spin: V3,
    /// What each motor gives, newtons: front left, front right, back left, back right.
    pub lift: [f64; 4],
    /// Height that it keeps when nobody asks for another.
    keeps: Option<f64>,
    /// Spot over the ground that a heavier computer keeps when hands are off.
    spot: Option<V3>,
    /// Learned acceleration against steady wind or a water jet, m/s^2.
    trim: V3,
    /// How much it chokes in its own wash, 0..1.
    pub choke: f64,
    wobble: f64,
}

/// Where each motor is, right and ahead, and which way its propeller's drag turns the nose.
const MOTORS: [[f64; 3]; 4] = [[-1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, -1.0, -1.0], [1.0, -1.0, 1.0]];

impl Quad {
    /// Standing still here with its motors off.
    pub fn new(pos: V3, heading: f64) -> Quad {
        Quad { pos, vel: V3::ZERO, att: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), spin: V3::ZERO, lift: [0.0; 4], keeps: None, spot: None, trim: V3::ZERO, choke: 0.0, wobble: 0.0 }
    }
    /// The same, in the air and holding itself up.
    pub fn hovering(pos: V3, heading: f64) -> Quad {
        Self::hovering_with(&Spec::SMALL, pos, heading)
    }
    /// In the air and holding itself up, for any [`Spec`].
    pub fn hovering_with(spec: &Spec, pos: V3, heading: f64) -> Quad {
        Quad { lift: [spec.mass * G0 / 4.0; 4], ..Quad::new(pos, heading) }
    }

    pub fn heading(&self) -> f64 {
        self.att.forward().flat().unit_or(self.att.up() * -1.0).heading()
    }
    /// How fast each propeller turns, against the fastest.
    pub fn speeds(&self) -> [f64; 4] {
        self.speeds_with(&Spec::SMALL)
    }
    pub fn speeds_with(&self, spec: &Spec) -> [f64; 4] {
        self.lift.map(|f| (f / spec.most).max(0.0).sqrt())
    }

    /// One tick. `air` is how the air moves, and `under` how far below its middle there is something, metres.
    pub fn step(&mut self, ask: &Ask, air: V3, under: f64) {
        self.step_ext(&Spec::SMALL, ask, air, under, V3::ZERO, V3::ZERO);
    }

    /// One tick for any [`Spec`], with an outside force in world newtons (a hose, a water jet) and torque in body N m.
    pub fn step_ext(&mut self, spec: &Spec, ask: &Ask, air: V3, under: f64, force: V3, torque_ext: V3) {
        let weight = spec.mass * G0;
        // How fast it is wanted to turn, and how much thrust.
        let (spin, thrust) = match *ask {
            Ask::Off => {
                self.spot = None;
                self.trim = V3::ZERO;
                (V3::ZERO, 0.0)
            }
            Ask::Rates { roll, pitch, turn, thrust } => {
                (self.keeps, self.spot) = (None, None);
                // Half way holds it up when it is level.
                let share = if thrust < 0.5 { 2.0 * thrust } else { 1.0 + 6.0 * (thrust - 0.5) };
                (v3(-spec.flick * pitch, spec.round_it * 1.3 * turn, -spec.flick * roll), weight * share)
            }
            Ask::Go { right, ahead, climb, turn } => self.steady(spec, right, ahead, climb, turn),
        };
        // The computer: torque enough to turn as it is asked to, within a few ticks.
        let want = (spin - self.spin) * (1.0 / spec.rate_time);
        let torque = v3(want.x * spec.heft.x, want.y * spec.heft.y, want.z * spec.heft.z);
        let off = matches!(ask, Ask::Off);
        // Shared out over four motors. Leaning comes before turning the nose, and both before how much there is in all.
        let lean = MOTORS.map(|[right, ahead, _]| -(torque.z * right + torque.x * ahead) / (4.0 * spec.arm));
        let round = MOTORS.map(|[.., way]| torque.y * way / (4.0 * spec.twist));
        let widest = |f: &[f64; 4]| f.iter().fold(f64::MIN, |a, b| a.max(*b)) - f.iter().fold(f64::MAX, |a, b| a.min(*b));
        let fit = |f: [f64; 4], room: f64| { let k = (room / widest(&f).max(1e-9)).min(1.0); f.map(|v| v * k) };
        let lean = fit(lean, spec.most);
        let round = fit(round, (spec.most - widest(&lean)).max(0.15 * spec.most));
        let parts: [f64; 4] = std::array::from_fn(|k| lean[k] + round[k]);
        let (low, high) = (parts.iter().fold(f64::MAX, |a, b| a.min(*b)), parts.iter().fold(f64::MIN, |a, b| a.max(*b)));
        let each = (0.25 * thrust).max(-low).min(spec.most - high);
        for (lift, part) in self.lift.iter_mut().zip(parts) {
            let to = if off { 0.0 } else { (each + part).clamp(0.02 * spec.most, spec.most) };
            *lift += (to - *lift) * lag(DT, spec.spool);
        }

        // Near the ground the air has nowhere to go and holds it up. Sinking straight down it falls into its own wash.
        let near = 1.0 + 0.16 * sq((spec.round / under.max(0.5 * spec.round)).min(1.4));
        let wind = self.vel - air;
        let sinks = ((-wind.y - 2.4) / 2.5).clamp(0.0, 1.0) * (1.0 - wind.flat().length() / 3.5).clamp(0.0, 1.0);
        self.choke = approach(self.choke, sinks, 4.0 * DT);
        self.wobble += DT * 31.0;
        let up = self.att.up();
        let total: f64 = self.lift.iter().sum();
        let drag = wind * -(spec.drag[0] + spec.drag[1] * wind.length());
        let push = up * (total * near * (1.0 - 0.30 * self.choke)) + drag + force - V3::UP * weight;
        self.vel += push * (DT / spec.mass);
        self.pos += self.vel * DT;

        let sum = |axis: usize| self.lift.iter().zip(MOTORS).map(|(f, m)| f * m[axis]).sum::<f64>();
        let shake = 0.012 * (spec.heft.x / HEFT.x) * self.choke;
        let (s, c) = guns_core::math::sin_cos(self.wobble);
        let turned = v3(-spec.arm * sum(1) + shake * s, spec.twist * sum(2), -spec.arm * sum(0) + shake * c) + torque_ext;
        self.spin += v3(turned.x / spec.heft.x, turned.y / spec.heft.y, turned.z / spec.heft.z) * DT;
        // The rings and the air in them slow it.
        self.spin *= 1.0 - 0.6 * DT;
        let turn = self.att.rotate(self.spin);
        let rate = turn.length();
        if rate > 1e-9 {
            self.att = (Quat::from_axis_angle(turn * (1.0 / rate), rate * DT) * self.att).normalized();
        }
    }

    /// Lean toward the speed that is wanted, and give what holds that lean up.
    fn steady(&mut self, spec: &Spec, right: f64, ahead: f64, climb: f64, turn: f64) -> (V3, f64) {
        let heading = V3::from_heading(self.heading(), 0.0);
        let side = v3(heading.z, 0.0, -heading.x);
        let mut want = (side * right + heading * ahead).clamp_length(1.0) * spec.fast;
        if spec.holds_spot {
            if right.abs() < 0.01 && ahead.abs() < 0.01 {
                if self.spot.is_none() && self.vel.flat().length() < 0.8 {
                    self.spot = Some(self.pos);
                }
                if let Some(at) = self.spot {
                    want = ((at - self.pos).flat() * 1.3).clamp_length(spec.fast * 0.55);
                }
            } else {
                self.spot = None;
            }
        }
        let rise = if climb.abs() > 0.02 {
            self.keeps = None;
            climb * if climb > 0.0 { spec.climb } else { spec.sink }
        } else {
            // It stops first, and keeps the height that it stopped at.
            if self.keeps.is_none() && self.vel.y.abs() < 0.5 {
                self.keeps = Some(self.pos.y);
            }
            self.keeps.map_or(0.0, |at| (3.0 * (at - self.pos.y)).clamp(-spec.sink, spec.climb))
        };
        if spec.holds_spot {
            // Learn steady wind and hose pull slowly so sudden gusts still knock it about before it catches itself.
            let flat_err = want - self.vel.flat();
            let flat_trim = (self.trim.flat() + flat_err * (1.25 * DT)).clamp_length(G0 * 0.78);
            let y_trim = (self.trim.y + (rise - self.vel.y) * (1.1 * DT)).clamp(-0.55 * G0, 0.85 * G0);
            self.trim = v3(flat_trim.x, y_trim, flat_trim.z);
        }
        // Drag is known well enough to lean against it beforehand.
        let across = ((want - self.vel.flat()) * spec.vel_gain + want * (spec.drag[0] / spec.mass) + self.trim.flat()).clamp_length(if spec.holds_spot { G0 * 0.92 } else { spec.lean_accel });
        let lift = (G0 + (rise - self.vel.y) * spec.alt_gain + self.trim.y).clamp(0.35 * G0, 3.0 * G0);
        let push = across + V3::UP * lift;
        let to = push.unit();
        // Which way to turn to get its top there, and round to where the nose is wanted.
        let off = self.att.unrotate(self.att.up().cross(to));
        let spin = v3(off.x * spec.att_gain, turn * spec.round_it, off.z * spec.att_gain);
        (spin, spec.mass * push.dot(self.att.up()).max(0.0))
    }

    /// It lies against something: `out` is the way out of it, and `deep` how far it is in. How hard it hit, m/s.
    pub fn bump(&mut self, out: V3, deep: f64) -> f64 {
        self.pos += out * deep;
        let into = -self.vel.dot(out);
        if into <= 0.0 {
            return 0.0;
        }
        // The rings are springy, and rub.
        let along = self.vel.reject(out);
        self.vel = along * if into > 0.4 { 0.80 } else { 1.0 - 6.0 * DT } + out * if into > 0.4 { 0.35 * into } else { 0.0 };
        into
    }

    /// On its feet with the motors slowing, on something that is level.
    pub fn settle(&mut self) {
        let level = Quat::from_heading_pitch_bank(self.heading(), 0.0, 0.0);
        self.att = self.att.nlerp(level, 0.2);
        self.spin *= 0.8;
        self.vel = v3(self.vel.x * 0.85, self.vel.y, self.vel.z * 0.85);
        self.keeps = None;
        self.spot = None;
        self.trim = V3::ZERO;
    }
    /// Forget the height and spot that it was keeping.
    pub fn let_go(&mut self) {
        self.keeps = None;
        self.spot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: f64 = 9.0;
    fn go(right: f64, ahead: f64, climb: f64, turn: f64) -> Ask {
        Ask::Go { right, ahead, climb, turn }
    }
    fn fly(q: &mut Quad, ask: Ask, seconds: f64) {
        for _ in 0..(seconds / DT) as usize {
            q.step(&ask, V3::ZERO, HIGH);
        }
    }

    #[test]
    fn it_stays_where_it_is_left() {
        let mut q = Quad::hovering(v3(0.0, 10.0, 0.0), 0.7);
        fly(&mut q, go(0.0, 0.0, 0.0, 0.0), 10.0);
        assert!((q.pos - v3(0.0, 10.0, 0.0)).length() < 0.1 && (q.heading() - 0.7).abs() < 0.01, "{q:?}");
        for f in q.lift {
            assert!((f - 0.25 * MASS * G0).abs() < 0.02 * MASS * G0, "{:?}", q.lift);
        }
    }

    #[test]
    fn it_goes_where_it_is_sent_and_stops_when_let_go() {
        let mut q = Quad::hovering(v3(0.0, 10.0, 0.0), 0.0);
        fly(&mut q, go(0.0, 1.0, 0.0, 0.0), 0.5);
        assert!(q.vel.z > 2.0, "half a second gives {:.1} m/s", q.vel.z);
        fly(&mut q, go(0.0, 1.0, 0.0, 0.0), 3.0);
        assert!((q.vel.z - FAST).abs() < 1.6 && (q.pos.y - 10.0).abs() < 0.8, "{q:?}");
        let from = q.pos.z;
        fly(&mut q, go(0.0, 0.0, 0.0, 0.0), 2.5);
        assert!(q.vel.length() < 0.3 && q.pos.z - from < 12.0, "{:.1} m to stop, {q:?}", q.pos.z - from);
        fly(&mut q, go(1.0, 0.0, 0.0, 0.0), 1.0);
        assert!(q.vel.x > 4.0 && q.vel.z.abs() < 0.5, "{q:?}");
    }

    #[test]
    fn it_climbs_sinks_and_turns_as_asked() {
        let mut q = Quad::hovering(v3(0.0, 10.0, 0.0), 0.0);
        fly(&mut q, go(0.0, 0.0, 1.0, 0.0), 1.0);
        assert!((q.vel.y - CLIMB).abs() < 0.5, "{q:?}");
        fly(&mut q, go(0.0, 0.0, 0.0, 1.0), 0.5);
        assert!(q.heading() > 1.0 && q.heading() < 2.0, "{}", q.heading());
        fly(&mut q, go(0.0, 0.0, -1.0, 0.0), 1.0);
        assert!(q.vel.y < -2.0, "{q:?}");
    }

    #[test]
    fn by_hand_it_flips_over_and_half_thrust_holds_it_up() {
        let mut q = Quad::hovering(v3(0.0, 30.0, 0.0), 0.0);
        let hands = |roll: f64, pitch: f64| Ask::Rates { roll, pitch, turn: 0.0, thrust: 0.5 };
        fly(&mut q, hands(0.0, 0.0), 2.0);
        assert!((q.pos.y - 30.0).abs() < 0.5, "{q:?}");
        fly(&mut q, hands(1.0, 0.0), 0.15);
        assert!(q.att.right().y < -0.3, "right side down: {:?}", q.att.right());
        let mut over = Quad::hovering(v3(0.0, 30.0, 0.0), 0.0);
        fly(&mut over, hands(0.0, 1.0), 0.15);
        assert!(over.att.forward().y > 0.3, "nose up: {:?}", over.att.forward());
        fly(&mut over, hands(0.0, 1.0), 0.25);
        assert!(over.att.up().y < 0.0, "over: {:?}", over.att.up());
    }

    #[test]
    fn it_turns_right_with_the_two_that_drag_it_that_way() {
        let mut q = Quad::hovering(v3(0.0, 30.0, 0.0), 0.0);
        fly(&mut q, go(0.0, 0.0, 0.0, 1.0), 0.05);
        assert!(q.lift[0] + q.lift[3] > q.lift[1] + q.lift[2] && q.spin.y > 0.0, "{q:?}");
    }

    #[test]
    fn straight_down_too_fast_it_chokes() {
        let mut q = Quad::hovering(v3(0.0, 60.0, 0.0), 0.0);
        fly(&mut q, Ask::Rates { roll: 0.0, pitch: 0.0, turn: 0.0, thrust: 0.25 }, 1.5);
        assert!(q.choke > 0.5, "{q:?}");
        let mut slow = Quad::hovering(v3(0.0, 60.0, 0.0), 0.0);
        fly(&mut slow, go(0.0, 0.0, -0.6, 0.0), 1.5);
        assert_eq!(slow.choke, 0.0);
    }

    #[test]
    fn heavy_fire_drone_stands_still_in_wind_and_leans_against_push() {
        let start = v3(0.0, 12.0, 0.0);
        let mut q = Quad::hovering_with(&Spec::FIRE, start, 0.0);
        let wind = v3(7.5, 0.0, -4.0);
        for _ in 0..(8.0 / DT) as usize {
            q.step_ext(&Spec::FIRE, &go(0.0, 0.0, 0.0, 0.0), wind, HIGH, V3::ZERO, V3::ZERO);
        }
        assert!((q.pos - start).length() < 0.35 && q.vel.length() < 0.15, "drifted in wind: {q:?}");
        // Steady backward jet push: it leans forward against it and steadies.
        let mut h = Quad::hovering_with(&Spec::FIRE, start, 0.0);
        let push = v3(0.0, 20.0, -65.0);
        for _ in 0..(6.0 / DT) as usize {
            h.step_ext(&Spec::FIRE, &go(0.0, 0.0, 0.0, 0.0), V3::ZERO, HIGH, push, V3::ZERO);
        }
        assert!(h.att.forward().y < -0.12 && h.vel.length() < 0.3, "did not lean into jet push: {h:?}");
    }
}
