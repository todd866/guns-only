//! Scripted air race pilots of three skills (Beginner, Regular, Expert), flying through the exact same
//! [`DeviceInput`] controls as a human player on Pad, Keyboard or Television Remote.

use super::course::{GateKind, RACE_HEIGHT};
use super::{AirRace, Racer};
use crate::land::Land;
use guns_core::math::{G0, atan2, cos, sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, button, key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// Cautious power, wider lines, gentler bank.
    Beginner,
    /// Solid pace, clean level gates, moderate turn anticipation.
    Regular,
    /// Full race pace, crisp energy management, level within 10 deg through every twin gate.
    Expert,
}

impl Skill {
    pub const ALL: [Skill; 3] = [Skill::Beginner, Skill::Regular, Skill::Expert];

    fn throttle(self) -> f64 {
        match self {
            Skill::Beginner => 0.66,
            Skill::Regular => 0.84,
            Skill::Expert => 1.0,
        }
    }

    fn max_bank_deg(self) -> f64 {
        match self {
            Skill::Beginner => 72.0,
            Skill::Regular => 75.5,
            Skill::Expert => 77.5,
        }
    }

    fn max_g(self) -> f64 {
        match self {
            Skill::Beginner => 4.2,
            Skill::Regular => 5.0,
            Skill::Expert => 5.6,
        }
    }

    /// Lateral offset outside a single turn pylon, metres.
    fn turn_clearance(self) -> f64 {
        match self {
            Skill::Beginner => 58.0,
            Skill::Regular => 42.0,
            Skill::Expert => 28.0,
        }
    }
}

pub struct Guest {
    pub device: Device,
    pub skill: Skill,
    /// If set, deliberately clips this gate index's right pylon (for burst tests and pictures).
    pub clip_gate: Option<usize>,
    /// If true, pulls as hard as possible (up to 9.8 G / stall buffet) in every turn to demonstrate energy bleed.
    pub max_pull: bool,
    time: f64,
    /// Remembered pitch and roll trim integrators (compensates for 310 hp prop torque and trim speed).
    pitch_trim: f64,
    roll_trim: f64,
}

impl Guest {
    pub fn new(device: Device, skill: Skill) -> Guest {
        Guest { device, skill, clip_gate: None, max_pull: false, time: 0.0, pitch_trim: 0.0, roll_trim: 0.0 }
    }

    /// Compute the next picture's [`DeviceInput`] for racer `pane`.
    pub fn input(&mut self, race: &AirRace, pane: usize, land: &dyn Land, dt: f64) -> DeviceInput {
        self.time += dt;
        let mut out = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let Some(racer) = race.racers.get(pane) else { return out };
        if racer.state.phase.is_over() {
            return out;
        }
        let (roll, pull, want_throttle) = self.control(race, racer, land, dt);
        self.encode(&mut out, roll, pull, want_throttle, racer.hands.throttle);
        out
    }

    fn control(&mut self, race: &AirRace, racer: &Racer, land: &dyn Land, dt: f64) -> (f64, f64, f64) {
        let cub = &racer.cub;
        let gates = race.course.gates;
        let idx = racer.state.next_gate.min(gates.len() - 1);
        let gate = &gates[idx];
        let water_y = land.height(gate.at[0], gate.at[1]);
        let speed = cub.tas().max(40.0);
        let vel_hdg = if cub.vel.flat().length() > 5.0 { cub.vel.heading() } else { cub.att.heading_pitch_bank().0 };

        let [along, right] = gate.local(cub.pos);
        let hdg_err = if self.clip_gate == Some(idx) && gate.kind.is_twin() {
            // Deliberately steer the right wingtip through the right pylon (for burst tests and pictures).
            let p = gate.pylon_positions()[1].1;
            let hit = guns_core::v3(p[0], water_y + 18.0, p[1]) - gate.right() * 2.5;
            wrap_pi((hit - cub.pos).heading() - vel_hdg)
        } else if gate.kind.is_turn() {
            let side = if gate.kind == GateKind::TurnLeft { 1.0 } else { -1.0 };
            let clear = if self.max_pull { 18.0 } else { self.skill.turn_clearance() };
            let base = guns_core::v3(gate.at[0], water_y + RACE_HEIGHT, gate.at[1]) + gate.right() * (side * clear);
            let target = if along < -120.0 {
                base - gate.forward() * 20.0 + gate.right() * (side * 25.0)
            } else {
                base + gate.forward() * 35.0
            };
            wrap_pi((target - cub.pos).heading() - vel_hdg)
        } else if along > 10.0 {
            let back = gate.aim(water_y) - gate.forward() * 240.0;
            wrap_pi((back - cub.pos).heading() - vel_hdg)
        } else {
            // Twin gate: smooth asymptotic centreline intercept aiming straight through `aim` (`right -> 0`).
            let aim = gate.aim(water_y);
            let direct = (aim - cub.pos).heading();
            let off = wrap_pi(direct - gate.heading()).clamp(-deg(34.0), deg(34.0));
            let lead_scale = if self.max_pull {
                0.85
            } else {
                match self.skill {
                    Skill::Beginner => 0.72,
                    Skill::Regular => 0.82,
                    Skill::Expert => 0.88,
                }
            };
            let want_hdg = wrap_pi(direct + lead_scale * off);
            wrap_pi(want_hdg - vel_hdg)
        };

        let time_to_gate = (-along).max(0.0) / speed;
        let max_bank = deg(if self.max_pull { 84.5 } else { self.skill.max_bank_deg() });
        let gain = if self.max_pull {
            2.4
        } else {
            match self.skill {
                Skill::Beginner => 1.55,
                Skill::Regular => 1.80,
                Skill::Expert => 2.05,
            }
        };
        let mut want_bank = atan2(speed * (gain * hdg_err), G0).clamp(-max_bank, max_bank);
        if gate.kind.is_twin()
            && self.clip_gate != Some(idx)
            && along < 0.0
            && time_to_gate < 0.40
            && right.abs() < 4.5
        {
            // Inside the twin gate corridor: roll wings level inside the real 10 deg gate tolerance.
            // At 420 deg/s, 0.40 s levels cleanly from alignment bank without drifting wide of the 18 m slot.
            want_bank = 0.0;
        }

        let (_, _, bank) = cub.att.heading_pitch_bank();
        let bank_err = wrap_pi(want_bank - bank);
        self.roll_trim = (self.roll_trim + 0.25 * bank_err * dt).clamp(-0.10, 0.10);
        // Crisp roll tracking against 310 hp engine torque without oscillation at 420 deg/s.
        let roll = (1.50 * bank_err - 0.24 * cub.rates.x + self.roll_trim).clamp(-1.0, 1.0);

        // Maintain RACE_HEIGHT (20 m, centre of 15-25 m window) and track level-turn G (`1 / cos(bank)`).
        let alt_err = (water_y + RACE_HEIGHT) - cub.pos.y;
        let want_vy = (0.95 * alt_err).clamp(-7.0, 9.0);
        let vy_err = want_vy - cub.vel.y;
        let bank_cos = cos(bank).clamp(if self.max_pull { 0.10 } else { 0.17 }, 1.0);
        // Aerodynamic stall ceiling `(V / V_s)^2` so max-pull rides right at the accelerated-stall buffet without splashing.
        let vs = 26.2;
        let aero_g = (0.85 * (speed / vs) * (speed / vs)).clamp(2.5, 10.2);
        let g_cap = if self.max_pull { aero_g } else { self.skill.max_g().min(aero_g) };
        let mut want_g = ((1.0 + 0.20 * vy_err) / bank_cos).clamp(-0.5, g_cap);
        // In max-pull mode, pull aggressively near the aerodynamic / 10 G limit in steep turns to bleed energy.
        if self.max_pull && bank.abs() > deg(60.0) {
            want_g = want_g.max(0.90 * aero_g).min(10.4);
        }
        let g_err = want_g - cub.g;
        // Steady turn pitch rate `q = (n - cos(bank)) * g / V` so pitch damping does not fight sustained G.
        let turn_q = ((want_g - cos(bank)).max(0.0) * G0) / speed;
        let q_err = cub.rates.y - turn_q;
        self.pitch_trim = (self.pitch_trim + 0.05 * vy_err * dt).clamp(-0.15, 0.22);
        let pull = (0.14 * g_err + 0.03 * vy_err - 0.24 * q_err + self.pitch_trim).clamp(-0.55, 0.95);

        let flat_dist = (gate.aim(water_y) - cub.pos).flat().length();
        let mut want_throttle = if self.max_pull { 1.0 } else { self.skill.throttle() };
        if gate.kind.is_turn() && flat_dist < 220.0 && self.skill != Skill::Expert && !self.max_pull {
            want_throttle *= 0.90;
        }
        let wobble = if self.skill == Skill::Beginner && !self.max_pull { 0.012 * sin(self.time * 1.9) } else { 0.0 };
        ((roll + wobble).clamp(-1.0, 1.0), pull, want_throttle)
    }

    fn encode(&self, out: &mut DeviceInput, roll: f64, pull: f64, want_throttle: f64, cur_throttle: f64) {
        let th_err = want_throttle - cur_throttle;
        match self.device {
            Device::Keyboard | Device::None => {
                let duty = |v: f64, period: f64| v.abs() > 0.04 && (self.time % period) / period < (v.abs() / 0.65).min(1.0);
                if duty(roll, 0.10) {
                    out.keys |= if roll > 0.0 { key::RIGHT } else { key::LEFT };
                }
                if duty(pull, 0.10) {
                    out.keys |= if pull > 0.0 { key::DOWN } else { key::UP };
                }
                if th_err > 0.03 {
                    out.keys |= key::W;
                } else if th_err < -0.03 {
                    out.keys |= key::S;
                }
            }
            Device::Remote => {
                out.left = [unsoften(roll) as f32, -unsoften(pull) as f32];
                out.touching = crate::remote::TURNED;
                if th_err > 0.05 {
                    out.buttons |= button::CLICK;
                    if cur_throttle < 0.95 && want_throttle > 0.95 {
                        out.pressed |= button::CLICK;
                    }
                } else if th_err < -0.05 {
                    out.buttons |= button::PLAY_PAUSE;
                }
            }
            Device::Pad | Device::Touch => {
                let (x, y) = (unsoften(roll), -unsoften(pull));
                let mag = (x * x + y * y).sqrt();
                let dead = if self.device == Device::Pad { 0.12 } else { 0.0 };
                let [sx, sy] = if mag > 1e-6 {
                    let s = (dead + (1.0 - dead) * mag.min(1.0)) / mag;
                    [x * s, y * s]
                } else {
                    [0.0, 0.0]
                };
                out.left = [sx as f32, sy as f32];
                if th_err > 0.02 {
                    out.triggers[1] = (th_err * 8.0).clamp(0.0, 1.0) as f32;
                } else if th_err < -0.02 {
                    out.triggers[0] = (-th_err * 8.0).clamp(0.0, 1.0) as f32;
                }
            }
        }
    }
}

/// Invert `hands::soften` (`0.65 * x + 0.35 * x^3`) so the scripted pilot's stick command lands cleanly.
fn unsoften(y: f64) -> f64 {
    let target = y.abs().min(1.0);
    let mut x = target;
    for _ in 0..8 {
        x -= (0.65 * x + 0.35 * x * x * x - target) / (0.65 + 1.05 * x * x);
    }
    x.clamp(0.0, 1.0).copysign(y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;

    #[test]
    fn scripted_pilots_of_three_skills_finish_and_better_is_faster() {
        let mut times = Vec::new();
        for skill in Skill::ALL {
            let mut race = AirRace::new(&Plain, None, None);
            let mut pilot = Guest::new(Device::Pad, skill);
            let mut step = 0usize;
            while !race.first().state.phase.is_over() && step < 120 * 150 {
                if step.is_multiple_of(2) {
                    let input = pilot.input(&race, 0, &Plain, 1.0 / 60.0);
                    race.read(&[Some(input), None, None, None], &Plain, 1.0 / 60.0);
                }
                race.step(&Plain);
                step += 1;
            }
            let st = &race.first().state;
            assert_eq!(
                st.phase,
                super::super::rules::Phase::Finished,
                "{skill:?} did not finish: {:?} at gate {}, hits={}, banked={}, height={}, over_g={}, missed={}",
                st.phase,
                st.next_gate,
                st.hits,
                st.banked_faults,
                st.height_faults,
                st.over_g_faults,
                st.missed_gates
            );
            println!(
                "{skill:?}: lap {:.2}s, penalty +{:.0}s, total {:.2}s (hits={}, banked={}, height={}, over_g={}, missed={}, peak_g={:.1})",
                st.clock, st.penalty, st.total(), st.hits, st.banked_faults, st.height_faults, st.over_g_faults, st.missed_gates, st.peak_g
            );
            times.push(st.total());
        }
        assert!(times[2] < times[1] && times[1] < times[0], "expected Expert < Regular < Beginner, got {times:?}");
        assert!((60.0..=90.0).contains(&times[2]), "Expert lap {:.1} s outside 60..90 s", times[2]);
    }

    #[test]
    fn energy_management_beats_max_pull_all_the_way_round() {
        let fly = |max_pull: bool| {
            let mut race = AirRace::new(&Plain, None, None);
            let mut pilot = Guest::new(Device::Pad, Skill::Expert);
            pilot.max_pull = max_pull;
            let mut step = 0usize;
            let mut min_kt = f64::MAX;
            while !race.first().state.phase.is_over() && step < 120 * 150 {
                if step.is_multiple_of(2) {
                    let input = pilot.input(&race, 0, &Plain, 1.0 / 60.0);
                    race.read(&[Some(input), None, None, None], &Plain, 1.0 / 60.0);
                }
                race.step(&Plain);
                min_kt = min_kt.min(guns_core::units::to_kt(race.first().cub.tas()));
                step += 1;
            }
            let st = &race.first().state;
            (st.phase, st.clock, st.penalty, st.total(), st.peak_g, min_kt)
        };
        let sensible = fly(false);
        let hard = fly(true);
        println!("Sensible energy line: {sensible:?}");
        println!("Max-pull line:        {hard:?}");
        assert_eq!(sensible.0, super::super::rules::Phase::Finished);
        assert_eq!(hard.0, super::super::rules::Phase::Finished, "max-pull pilot should finish (slower) rather than crash");
        assert!(
            sensible.1 < hard.1,
            "sensible energy-managing line ({:.2}s raw) must beat max-pull line ({:.2}s raw)",
            sensible.1,
            hard.1
        );
        assert!(hard.5 < sensible.5 - 10.0, "max-pull should bleed far more airspeed: min {:.1} kt vs {:.1} kt", hard.5, sensible.5);
    }
}
