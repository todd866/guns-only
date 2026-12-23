//! An aircraft with no flight model: it goes where it is steered, no faster than aircraft do, and looks as
//! if it flew there. For a crowd.

use super::friend::Spot;
use super::touch::Build;
use guns_core::math::{G0, approach, atan2, cos, lag, sin, tan};
use guns_core::units::deg;
use guns_core::{DT, JetFrame, Quat, V3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub pos: V3,
    pub vel: V3,
    acc: V3,
    bank: f64,
    /// How far the burners are lit, 0..1. They are, for whoever is asked for a lot more speed.
    lit: f64,
}

/// How briskly it changes its bank and speed: a second to believe it, and what engines and brakes can do.
const ROLL: f64 = 0.9;
const PUSH: f64 = 3.5;
/// More speed than this, m/s, is worth the burners, which push harder.
const HURRY: f64 = 22.0;
const BURNING: f64 = 6.5;

impl Rail {
    pub fn new(pos: V3, vel: V3) -> Rail {
        Rail { pos, vel, acc: V3::ZERO, bank: 0.0, lit: 0.0 }
    }

    /// One who is already in his turn.
    pub fn circling(pos: V3, vel: V3, bank: f64) -> Rail {
        Rail { bank, ..Rail::new(pos, vel) }
    }

    pub fn spot(&self) -> Spot {
        Spot { pos: self.pos, vel: self.vel, acc: self.acc, bank: self.bank, rolling: 0.0, att: self.pose().2, cas: self.vel.length(), build: Build::Raptor }
    }

    /// Bank, climb and speed over the ground.
    pub fn steer(&mut self, bank: f64, climb: f64, speed: f64) {
        self.bank += (bank - self.bank).clamp(-ROLL, ROLL) * lag(DT, 0.6);
        let (now, was) = (self.vel.length(), self.vel);
        self.lit = approach(self.lit, f64::from(u8::from(speed - now > HURRY)), DT / 0.35);
        let speed = approach(now, speed, (PUSH + (BURNING - PUSH) * self.lit) * DT);
        let turn = G0 * tan(self.bank) / now.max(40.0);
        let climb = self.vel.elevation() + (climb - self.vel.elevation()).clamp(-0.12, 0.12) * lag(DT, 1.2);
        self.vel = V3::from_heading(self.vel.heading() + turn * DT, climb) * speed;
        self.go(was);
    }

    /// Something is broken, and it falls.
    pub fn fall(&mut self) {
        let was = self.vel;
        self.vel += V3::UP * (-G0 * DT) - self.vel * (0.05 * DT);
        self.bank += 1.7 * DT;
        self.go(was);
    }

    /// Follow an acceleration.
    pub fn push(&mut self, acc: V3) {
        let was = self.vel;
        self.vel += acc.clamp_length(30.0) * DT;
        let along = self.vel.unit_or(V3::FORWARD);
        let lift = (acc + V3::UP * G0).reject(along);
        let bank = atan2(lift.dot(V3::UP.cross(along)), lift.y.max(0.35 * G0));
        self.bank += (bank - self.bank) * lag(DT, 0.35);
        self.go(was);
    }

    fn go(&mut self, was: V3) {
        self.acc = (self.vel - was) * (1.0 / DT);
        self.pos += (self.vel + was) * (0.5 * DT);
    }

    /// Load, angle of attack and attitude: as much nose above its path as an ordinary wing needs.
    fn pose(&self) -> (f64, f64, Quat) {
        let g = 1.0 / cos(self.bank).max(0.2);
        let alpha = (g * 1_700.0 / self.vel.length_sq().max(3_000.0)).clamp(0.0, 0.3);
        let along = self.vel.unit_or(V3::FORWARD);
        let level = V3::UP.reject(along).unit_or(V3::UP);
        let lift = level * cos(self.bank) + level.cross(along) * sin(self.bank);
        let forward = along * cos(alpha) + lift * sin(alpha);
        let up = lift * cos(alpha) - along * sin(alpha);
        (g, alpha, Quat::from_axes(up.cross(forward).unit(), up, forward))
    }

    pub fn frame(&self) -> JetFrame {
        let (g, alpha, att) = self.pose();
        let speed = self.vel.length();
        JetFrame {
            pos: self.pos,
            vel: self.vel,
            att,
            alpha,
            g,
            tas: speed,
            cas: speed,
            throttle: 0.6 + 0.4 * self.lit,
            power: 0.6 + 0.4 * self.lit,
            burner: self.lit as f32,
            health: 1.0,
            ..Default::default()
        }
    }
}

/// Bank that brings a course round.
pub fn bank_for(off: f64) -> f64 {
    (3.0 * off).clamp(-deg(40.0), deg(40.0))
}
