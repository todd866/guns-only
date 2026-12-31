//! Forces, moments and the control laws that ask for them, at one instant.

use crate::Handling;
use crate::air::Air;
use crate::curves::{aileron_effect, body_force, pitch_power, rudder_effect, rudder_with_roll, yaw_power};
use crate::f22::*;
use crate::frame::Frame;
use crate::wake::Outside;
use guns_core::math::{FRAC_PI_2, G0, TAU, asin, atan2, cos, remainder, sin, sin_cos, smoothstep, sq, tan};
use guns_core::{Quat, V3};

/// How much of what the fins can do the ailerons may count on; the rest is for keeping the nose straight.
const FINS_FOLLOW: f64 = 0.8;

/// What the airframe is told to do. The pilot layer writes this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub g: f64,
    /// Angle of the wanted lift, right of straight up, seen along the flight path.
    pub bank: f64,
    pub lever: f64,
    /// -1 left .. 1 right.
    pub rudder: f64,
    pub roll: Roll,
    /// Asks for an angle of attack instead of a G.
    pub alpha: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roll {
    /// Straight to the ailerons, -1 left .. 1 right.
    Stick(f64),
    /// Roll to `Command::bank` and stay there.
    ToBank,
}

impl Roll {
    fn stick(self) -> f64 {
        match self {
            Roll::Stick(x) => x.clamp(-1.0, 1.0),
            Roll::ToBank => 0.0,
        }
    }
}

/// What the controls have done to the shape of the jet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape {
    pub drag: f64,
    /// Extra lift limit from the leading-edge flap.
    pub flap: f64,
}

/// Everything held still while the motion is worked out across one tick.
pub struct Held<'a> {
    pub coordinate: bool,
    pub law: Handling,
    pub frame: &'static Frame,
    pub command: &'a Command,
    pub lift_up: V3,
    pub wind: V3,
    pub thrust: f64,
    pub shape: Shape,
    pub nozzle: f64,
    pub mass: f64,
    /// The air behind somebody else, and nothing else so far.
    pub outside: Outside,
}

/// The state that is integrated.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub pos: V3,
    pub vel: V3,
    pub bank: f64,
    pub att: Quat,
    /// Roll right, pitch up and yaw right, rad/s.
    pub rates: V3,
}

/// How fast each part of [`Motion`] changes.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub pos: V3,
    pub vel: V3,
    pub bank: f64,
    pub att: Quat,
    pub rates: V3,
}

/// The airflow over the jet.
pub struct Flow {
    pub right: V3,
    pub up: V3,
    pub forward: V3,
    pub velocity: V3,
    pub along: V3,
    pub speed: f64,
    pub alpha: f64,
    /// Positive when the air comes from the right of the nose.
    pub beta: f64,
    /// Dynamic pressure.
    pub q: f64,
    pub mach: f64,
}

impl Flow {
    pub fn new(m: &Motion, wind: V3, air: &Air) -> Flow {
        let att = m.att.normalized();
        let (right, up, forward) = (att.right(), att.up(), att.forward());
        let velocity = m.vel - wind;
        let speed = velocity.length();
        let along = if speed < 1e-9 { forward } else { velocity * (1.0 / speed) };
        Flow {
            right,
            up,
            forward,
            velocity,
            along,
            speed,
            alpha: atan2(-along.dot(up), along.dot(forward)),
            beta: asin(along.dot(right)),
            q: 0.5 * air.density * speed * speed,
            mach: speed / air.sound,
        }
    }
}

pub struct Forces {
    pub acceleration: V3,
    /// Lift over weight.
    pub lift_g: f64,
}

/// Greatest and least load factor the wing and the structure allow.
pub fn g_window(law: Handling, frame: &Frame, mass: f64, q: f64, flap: f64) -> (f64, f64) {
    let per_cl = q * frame.wing_area / (mass * G0);
    ((per_cl * law.cl_max(flap)).min(G_OVERRIDE), (-0.75 * per_cl).max(G_MIN))
}

impl Held<'_> {
    fn weight(&self) -> f64 {
        self.mass * G0
    }

    /// Return to the ordinary rudder schedule as the wing separates or the
    /// aircraft departs sideways, well before the velocity angles are singular.
    fn coordination(&self, f: &Flow) -> f64 {
        if !self.coordinate { return 0.0; }
        (1.0 - self.law.separation(f.alpha, self.shape.flap)) * (1.0 - smoothstep(f.beta.abs(), 0.3, 0.5))
    }

    fn rudder(&self, f: &Flow) -> f64 {
        let assist = (1.0 - self.coordination(f)) * rudder_with_roll(f.alpha) * self.command.roll.stick();
        (self.command.rudder + assist).clamp(-1.0, 1.0)
    }

    pub fn forces(&self, f: &Flow) -> Forces {
        let (law, flap) = (self.law, self.shape.flap);
        let cl = law.cl(f.alpha, flap);
        let rudder = self.rudder(f);
        let extra_drag = self.shape.drag + rudder.abs() * 0.15 * 0.0175 + sq(f.beta) * 0.08;
        let per_c = f.q * self.frame.wing_area / self.mass;
        let lift_dir = f.up.reject(f.along).unit_or(f.up);
        let side_dir = f.right.reject(f.along).unit_or(f.right);
        // The browser game let the rudder push the whole jet sideways, whatever the air was doing.
        let push_aside = match law {
            Handling::Original => rudder * rudder_effect(f.alpha) * 0.06 * f.speed,
            Handling::Corrected => 0.0,
        };
        let side = push_aside - per_c * SIDE_FORCE * f.beta;
        let (sn, cn) = sin_cos(self.nozzle);
        let thrust = (f.forward * cn - f.up * sn) * (self.thrust / self.mass);
        let air = if law == Handling::Original && f.alpha > law.alpha_max(flap) {
            // Past the stall the force is known across and along the body, not the airflow.
            let (across, aft) = body_force(f.alpha);
            let (sa, ca) = sin_cos(f.alpha);
            let blend = if flap > 0.0 { cl - (across * ca - aft * sa) } else { 0.0 };
            f.up * (per_c * across) - f.forward * (per_c * aft) + lift_dir * (per_c * blend) - f.along * (per_c * extra_drag)
        } else {
            lift_dir * (per_c * cl) - f.along * (per_c * (law.cd(f.alpha, f.mach, flap) + extra_drag))
        };
        Forces { acceleration: thrust + air + side_dir * side - V3::UP * G0 + self.outside.force * (1.0 / self.mass), lift_g: per_c * cl / G0 }
    }

    /// The load factor being asked for, within what the jet can do.
    fn wanted_g(&self, q: f64) -> f64 {
        let (most, least) = g_window(self.law, self.frame, self.mass, q, self.shape.flap);
        self.command.g.clamp(least, most)
    }

    fn wanted_alpha(&self, q: f64) -> f64 {
        match self.command.alpha {
            Some(a) => a.clamp(-FRAC_PI_2, FRAC_PI_2),
            None => self.law.alpha_for(self.wanted_g(q) * self.weight() / (q * self.frame.wing_area).max(1e-6), self.shape.flap),
        }
    }

    /// The attitude the pitch and yaw loops steer to: nose at the wanted angle above the flight path,
    /// in the plane of the wanted lift.
    fn wanted_attitude(&self, f: &Flow, alpha: f64) -> Quat {
        let up = self.lift_up.reject(f.along).unit_or(V3::UP);
        let right = up.cross(f.along).unit();
        let (sb, cb) = sin_cos(self.command.bank);
        let lift = (up * cb + right * sb).unit();
        let (sa, ca) = sin_cos(alpha);
        let forward = (f.along * ca + lift * sa).unit();
        let up = (lift * ca - f.along * sa).unit();
        Quat::from_axes(up.cross(forward).unit(), up, forward)
    }

    /// The moment the pitch loop asks for, before anything limits it, and the error in yaw.
    fn pitch_demand(&self, m: &Motion, f: &Flow) -> (f64, f64, Quat) {
        let alpha = self.wanted_alpha(f.q);
        let target = self.wanted_attitude(f, alpha);
        let mut e = m.att.normalized().conjugate() * target;
        if e.w < 0.0 {
            e = e.scale(-1.0);
        }
        let turn = (e.x * e.x + e.y * e.y + e.z * e.z).sqrt();
        let per = if turn < 1e-10 { 2.0 } else { 2.0 * atan2(turn, e.w) / turn };
        let lift_up = target.up().reject(f.along).unit_or(target.up());
        let mut rate = ((self.wanted_g(f.q) - lift_up.y) * G0 / f.speed.max(1e-6)).clamp(-PITCH_RATE_MAX, PITCH_RATE_MAX);
        let mut lead = 0.0;
        if self.law == Handling::Corrected {
            // Rolling with sideslip turns one into angle of attack, and a fast roll throws the ends of
            // the jet outward. Ask for the pitch that cancels both, or the G collapses.
            let round_path = m.rates.x * cos(f.alpha) + m.rates.z * sin(f.alpha);
            rate += round_path * tan(f.beta);
            lead = -(self.frame.izz - self.frame.ixx) * m.rates.z * m.rates.x;
        }
        let moment = self.frame.pitch.stiffness * (alpha - f.alpha) - self.frame.pitch.damping * (m.rates.y - rate) + lead;
        (moment.clamp(-self.frame.pitch.most, self.frame.pitch.most), e.y * per, target)
    }

    /// Share a pitching moment between the tail and the nozzles. Returns the tail's part and the
    /// nozzle angle that would supply the rest.
    fn share_pitch(&self, demand: f64, f: &Flow) -> (f64, f64) {
        let most = f.q * self.frame.wing_area * self.frame.chord * pitch_power(f.alpha);
        let tail = demand.clamp(-most, most);
        let arm = self.thrust * NOZZLE_ARM;
        let angle = if arm > 1e-9 { asin((demand - tail) / arm) } else { 0.0 };
        (tail, angle.clamp(-self.frame.nozzle, self.frame.nozzle))
    }

    /// Where the nozzles should go for the pitch now wanted.
    pub fn nozzle_target(&self, m: &Motion, f: &Flow) -> f64 {
        self.share_pitch(self.pitch_demand(m, f).0, f).1
    }

    pub fn change(&self, m: &Motion, air: &Air) -> Change {
        let f = &Flow::new(m, self.wind, air);
        let w = m.rates;
        let (demand, yaw_error, target) = self.pitch_demand(m, f);
        let pitch = self.share_pitch(demand, f).0 + self.thrust * NOZZLE_ARM * sin(self.nozzle);
        let rudder = self.rudder(f);
        let roll = self.rolling_moment(m, f, rudder, target);

        let acceleration = self.forces(f).acceleration;
        let roll_accel = (roll + self.outside.moment.x + (self.frame.iyy - self.frame.izz) * w.y * w.z) / self.frame.ixx;
        let damped = w.z * cos(f.alpha) - w.x * sin(f.alpha);
        let straighten = self.frame.yaw_per_sideslip * f.beta * (1.0 - rudder.abs());
        let mut yaw = self.frame.yaw.stiffness * yaw_error - self.frame.yaw.damping * damped + straighten;
        match self.law {
            Handling::Original => yaw += rudder * self.frame.yaw.most,
            Handling::Corrected => {
                let blend = self.coordination(f);
                if blend > 0.0 {
                    // A roll about the velocity vector needs yaw rate p*tan(alpha).
                    // Follow its derivative as the wings accelerate or stop. The
                    // existing damper takes care of residual error and the tail
                    // still has only the moment the airflow can supply.
                    let (sa, ca) = sin_cos(f.alpha);
                    let path_pitch = acceleration.dot(f.up*ca + f.forward*sa) / (f.speed.max(20.0) * cos(f.beta));
                    let alpha_rate = w.y - (w.x*ca + w.z*sa)*tan(f.beta) - path_pitch;
                    yaw += blend * self.frame.izz * (roll_accel * sa/ca + w.x * alpha_rate/(ca*ca));
                }
                yaw += rudder * self.frame.yaw.most * (8_000.0 / f.q.max(1.0)).clamp(0.05, 0.40);
                yaw -= (self.frame.ixx - self.frame.iyy) * w.x * w.y;
                // Gravity bends the path of a banked jet sideways; without this the nose trails it.
                let side = f.right.reject(f.along).unit();
                yaw -= self.frame.yaw.damping * G0 * side.y / f.speed.max(20.0);
            }
        }
        let most = f.q * self.frame.wing_area * self.frame.span * yaw_power(f.alpha);
        let yaw = yaw.clamp(-most, most);

        // Not wrap_pi: half a turn either way must keep its sign, or the follower goes round the other side.
        let bank_error = remainder(self.command.bank - m.bank, TAU);
        Change {
            pos: m.vel,
            vel: acceleration,
            bank: (bank_error / BANK_REPORT_TAU).clamp(-BANK_REPORT_RATE, BANK_REPORT_RATE),
            att: (m.att.normalized() * Quat::new(0.0, -w.y, w.z, -w.x)).scale(0.5),
            rates: V3 {
                x: roll_accel,
                y: (pitch + self.outside.moment.y + (self.frame.izz - self.frame.ixx) * w.z * w.x) / self.frame.iyy,
                z: (yaw + self.outside.moment.z + (self.frame.ixx - self.frame.iyy) * w.x * w.y) / self.frame.izz,
            },
        }
    }

    fn rolling_moment(&self, m: &Motion, f: &Flow, rudder: f64, target: Quat) -> f64 {
        let (law, flap, w) = (self.law, self.shape.flap, m.rates);
        let apart = law.separation(f.alpha, flap);
        let stick = match self.command.roll {
            Roll::ToBank => {
                let up = target.up().reject(f.forward);
                let error = atan2(up.dot(f.right), up.dot(f.up));
                let rate = (self.frame.roll.stiffness * error / self.frame.roll.damping).clamp(-BANK_FOLLOW_RATE, BANK_FOLLOW_RATE);
                return (self.frame.roll.damping * (rate - w.x)).clamp(-self.frame.roll.most, self.frame.roll.most) * (1.0 - 0.92 * apart);
            }
            Roll::Stick(x) => x.clamp(-1.0, 1.0),
        };
        let per_rate = |x: f64| (x * self.frame.span / (2.0 * f.speed.max(1e-6))).clamp(-2.0, 2.0);
        let (aileron, tail) = (aileron_effect(f.alpha), rudder_effect(f.alpha));
        let moment = CL_BETA * f.beta * tail
            + CL_P * per_rate(w.x) * aileron
            + CL_R * per_rate(w.z) * tail
            + CL_AILERON * stick * AILERON_MAX * aileron
            + CL_RUDDER * rudder * RUDDER_MAX * tail;
        let centred = 1.0 - (stick.abs() / ROLL_STOP_BAND).clamp(0.0, 1.0);
        let stop = if centred > 0.0 {
            // One wing can stall before the other; whatever has let go cannot help to stop the roll.
            let half = 0.5 * self.frame.span / f.speed.max(1e-6);
            let uneven =
                (w.x * half + 0.35 * w.z * half - 0.08 * f.beta + 0.065 * self.command.rudder + 0.035 * stick).clamp(-0.20, 0.20);
            let worst = law.separation(f.alpha - uneven, flap).max(law.separation(f.alpha + uneven, flap));
            (-self.frame.roll_stop * w.x).clamp(-self.frame.roll.most, self.frame.roll.most) * centred * (1.0 - (0.75 * apart + 0.25 * worst))
        } else {
            0.0
        };
        let air = f.q * self.frame.wing_area * self.frame.span;
        let blend = self.coordination(f);
        if law == Handling::Original || blend <= 0.0 { return air * moment + stop; }
        // With the nose up, a roll about the way it goes needs yaw with it, and the fins have only so much. The ailerons
        // are washed out to what the fins can follow, as the real jet's are with the stick back, or the nose slides off.
        let asked = air * CL_AILERON * stick * AILERON_MAX * aileron + stop;
        let follows = air * yaw_power(f.alpha) * self.frame.ixx / (self.frame.izz * blend * tan(f.alpha.abs().clamp(0.05, 1.2)));
        air * moment + stop - asked + asked.clamp(-FINS_FOLLOW * follows, FINS_FOLLOW * follows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Atmosphere;
    use flate2::read::GzDecoder;
    use guns_core::v3;
    use std::collections::HashMap;
    use std::io::Read;

    /// Single moments in the air, thrown together at random, evaluated by the browser game. They reach
    /// attitudes and speeds that no recorded flight does.
    #[test]
    fn forces_match_the_browser_game_at_random_moments() {
        let mut text = String::new();
        GzDecoder::new(&include_bytes!("../tests/data/moments.csv.gz")[..]).read_to_string(&mut text).unwrap();
        let mut lines = text.lines();
        let names: Vec<&str> = lines.next().unwrap().split(',').collect();
        let mut rows = 0;
        for line in lines {
            let row: HashMap<&str, f64> = names
                .iter()
                .copied()
                .zip(line.split(','))
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k, v.parse().unwrap()))
                .collect();
            let g = |k: &str| row.get(k).copied().unwrap_or(0.0);
            let motion = Motion {
                pos: v3(0.0, g("y"), 0.0),
                vel: v3(g("vx"), g("vy"), g("vz")),
                bank: g("bank"),
                att: Quat::new(g("qw"), g("qx"), g("qy"), g("qz")),
                rates: v3(g("p"), g("q"), g("r")),
            };
            let command = Command {
                g: g("cmd_g"),
                bank: g("cmd_bank"),
                lever: 1.0,
                rudder: g("cmd_rudder"),
                roll: if g("cmd_direct") == 1.0 { Roll::Stick(g("cmd_roll")) } else { Roll::ToBank },
                alpha: row.get("cmd_alpha").copied(),
            };
            let held = Held {
                coordinate: false,
                law: Handling::Original,
                frame: Handling::Original.frame(),
                command: &command,
                lift_up: v3(g("liftref_x"), g("liftref_y"), g("liftref_z")),
                wind: v3(g("wind_x"), g("wind_y"), g("wind_z")),
                thrust: g("thrust_n"),
                shape: Shape { drag: g("cfg_dcd"), flap: g("cfg_dcl_limit") },
                nozzle: g("nozzle_rad"),
                mass: g("mass"),
                outside: Outside::default(),
            };
            let air = Atmosphere::Standard.at(motion.pos.y);
            let flow = Flow::new(&motion, held.wind, &air);
            let d = held.change(&motion, &air);
            for (what, ours, theirs, size) in [
                ("acceleration", d.vel, v3(g("ax"), g("ay"), g("az")), 1.0),
                ("angular acceleration", d.rates, v3(g("dp"), g("dq"), g("dr")), 0.1),
                ("bank", v3(d.bank, 0.0, 0.0), v3(g("dbank"), 0.0, 0.0), 0.1),
                ("nozzle", v3(held.nozzle_target(&motion, &flow), 0.0, 0.0), v3(g("nozzle_target_rad"), 0.0, 0.0), 0.01),
                ("lift", v3(held.forces(&flow).lift_g, 0.0, 0.0), v3(g("nz_lift"), 0.0, 0.0), 0.1),
            ] {
                let error = (ours - theirs).length() / theirs.length().max(size);
                assert!(error < 1e-11, "row {rows}, {what}: {ours:?} against {theirs:?}");
            }
            rows += 1;
        }
        assert_eq!(rows, 310);
    }
}
