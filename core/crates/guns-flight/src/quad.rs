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
    /// How much it chokes in its own wash, 0..1.
    pub choke: f64,
    wobble: f64,
}

/// Where each motor is, right and ahead, and which way its propeller's drag turns the nose.
const MOTORS: [[f64; 3]; 4] = [[-1.0, 1.0, 1.0], [1.0, 1.0, -1.0], [-1.0, -1.0, -1.0], [1.0, -1.0, 1.0]];

impl Quad {
    /// Standing still here with its motors off.
    pub fn new(pos: V3, heading: f64) -> Quad {
        Quad { pos, vel: V3::ZERO, att: Quat::from_heading_pitch_bank(heading, 0.0, 0.0), spin: V3::ZERO, lift: [0.0; 4], keeps: None, choke: 0.0, wobble: 0.0 }
    }
    /// The same, in the air and holding itself up.
    pub fn hovering(pos: V3, heading: f64) -> Quad {
        Quad { lift: [MASS * G0 / 4.0; 4], ..Quad::new(pos, heading) }
    }

    pub fn heading(&self) -> f64 {
        self.att.forward().flat().unit_or(self.att.up() * -1.0).heading()
    }
    /// How fast each propeller turns, against the fastest.
    pub fn speeds(&self) -> [f64; 4] {
        self.lift.map(|f| (f / MOST).max(0.0).sqrt())
    }

    /// One tick. `air` is how the air moves, and `under` how far below its middle there is something, metres.
    pub fn step(&mut self, ask: &Ask, air: V3, under: f64) {
        let weight = MASS * G0;
        // How fast it is wanted to turn, and how much thrust.
        let (spin, thrust) = match *ask {
            Ask::Off => (V3::ZERO, 0.0),
            Ask::Rates { roll, pitch, turn, thrust } => {
                self.keeps = None;
                // Half way holds it up when it is level.
                let share = if thrust < 0.5 { 2.0 * thrust } else { 1.0 + 6.0 * (thrust - 0.5) };
                (v3(-FLICK * pitch, ROUND_IT * 1.3 * turn, -FLICK * roll), weight * share)
            }
            Ask::Go { right, ahead, climb, turn } => self.steady(right, ahead, climb, turn),
        };
        // The computer: torque enough to turn as it is asked to, within a few ticks.
        let want = (spin - self.spin) * (1.0 / 0.040);
        let torque = v3(want.x * HEFT.x, want.y * HEFT.y, want.z * HEFT.z);
        let off = matches!(ask, Ask::Off);
        // Shared out over four motors. Leaning comes before turning the nose, and both before how much there is in all.
        let lean = MOTORS.map(|[right, ahead, _]| -(torque.z * right + torque.x * ahead) / (4.0 * ARM));
        let round = MOTORS.map(|[.., way]| torque.y * way / (4.0 * TWIST));
        let widest = |f: &[f64; 4]| f.iter().fold(f64::MIN, |a, b| a.max(*b)) - f.iter().fold(f64::MAX, |a, b| a.min(*b));
        let fit = |f: [f64; 4], room: f64| { let k = (room / widest(&f).max(1e-9)).min(1.0); f.map(|v| v * k) };
        let lean = fit(lean, MOST);
        let round = fit(round, (MOST - widest(&lean)).max(0.15 * MOST));
        let parts: [f64; 4] = std::array::from_fn(|k| lean[k] + round[k]);
        let (low, high) = (parts.iter().fold(f64::MAX, |a, b| a.min(*b)), parts.iter().fold(f64::MIN, |a, b| a.max(*b)));
        let each = (0.25 * thrust).max(-low).min(MOST - high);
        for (lift, part) in self.lift.iter_mut().zip(parts) {
            let to = if off { 0.0 } else { (each + part).clamp(0.02 * MOST, MOST) };
            *lift += (to - *lift) * lag(DT, SPOOL);
        }

        // Near the ground the air has nowhere to go and holds it up. Sinking straight down it falls into its own wash.
        let near = 1.0 + 0.16 * sq((ROUND / under.max(0.5 * ROUND)).min(1.4));
        let wind = self.vel - air;
        let sinks = ((-wind.y - 2.4) / 2.5).clamp(0.0, 1.0) * (1.0 - wind.flat().length() / 3.5).clamp(0.0, 1.0);
        self.choke = approach(self.choke, sinks, 4.0 * DT);
        self.wobble += DT * 31.0;
        let up = self.att.up();
        let total: f64 = self.lift.iter().sum();
        let drag = wind * -(DRAG[0] + DRAG[1] * wind.length());
        let push = up * (total * near * (1.0 - 0.30 * self.choke)) + drag - V3::UP * weight;
        self.vel += push * (DT / MASS);
        self.pos += self.vel * DT;

        let sum = |axis: usize| self.lift.iter().zip(MOTORS).map(|(f, m)| f * m[axis]).sum::<f64>();
        let shake = 0.012 * self.choke;
        let (s, c) = guns_core::math::sin_cos(self.wobble);
        let turned = v3(-ARM * sum(1) + shake * s, TWIST * sum(2), -ARM * sum(0) + shake * c);
        self.spin += v3(turned.x / HEFT.x, turned.y / HEFT.y, turned.z / HEFT.z) * DT;
        // The rings and the air in them slow it.
        self.spin = self.spin * (1.0 - 0.6 * DT);
        let turn = self.att.rotate(self.spin);
        let rate = turn.length();
        if rate > 1e-9 {
            self.att = (Quat::from_axis_angle(turn * (1.0 / rate), rate * DT) * self.att).normalized();
        }
    }

    /// Lean toward the speed that is wanted, and give what holds that lean up.
    fn steady(&mut self, right: f64, ahead: f64, climb: f64, turn: f64) -> (V3, f64) {
        let heading = V3::from_heading(self.heading(), 0.0);
        let side = v3(heading.z, 0.0, -heading.x);
        let want = (side * right + heading * ahead).clamp_length(1.0) * FAST;
        let rise = if climb.abs() > 0.02 {
            self.keeps = None;
            climb * if climb > 0.0 { CLIMB } else { SINK }
        } else {
            // It stops first, and keeps the height that it stopped at.
            if self.keeps.is_none() && self.vel.y.abs() < 0.5 {
                self.keeps = Some(self.pos.y);
            }
            self.keeps.map_or(0.0, |at| (3.0 * (at - self.pos.y)).clamp(-SINK, CLIMB))
        };
        // Drag is known well enough to lean against it beforehand.
        let across = ((want - self.vel.flat()) * 3.4 + want * (DRAG[0] / MASS)).clamp_length(G0 * 0.88);
        let lift = (G0 + (rise - self.vel.y) * 6.0).clamp(0.35 * G0, 3.0 * G0);
        let push = across + V3::UP * lift;
        let to = push.unit();
        // Which way to turn to get its top there, and round to where the nose is wanted.
        let off = self.att.unrotate(self.att.up().cross(to));
        let spin = v3(off.x * 11.0, turn * ROUND_IT, off.z * 11.0);
        (spin, MASS * push.dot(self.att.up()).max(0.0))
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
        self.spin = self.spin * 0.8;
        self.vel = v3(self.vel.x * 0.85, self.vel.y, self.vel.z * 0.85);
        self.keeps = None;
    }
    /// Forget the height that it was keeping.
    pub fn let_go(&mut self) {
        self.keeps = None;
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
}
