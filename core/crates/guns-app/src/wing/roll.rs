//! Somebody on a taxiway: a place on a line and a speed, and manners toward whoever is ahead.

use super::friend::Spot;
use super::touch::Build;
use crate::land::Land;
use crate::taxi::{Path, follow, on_wheels};
use guns_core::units::deg;
use guns_core::{DT, JetFrame, V3};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Roll {
    pub path: Arc<Path>,
    pub along: f64,
    pub speed: f64,
    /// Nose down on its leg from braking, and how fast that changes, radians.
    dip: f64,
    dipping: f64,
    pos: V3,
    att: guns_core::Quat,
    vel: V3,
}

impl Roll {
    pub fn new(path: Arc<Path>, along: f64, speed: f64, land: &dyn Land) -> Roll {
        let mut r =
            Roll { path, along, speed, dip: 0.0, dipping: 0.0, pos: V3::ZERO, att: guns_core::Quat::IDENTITY, vel: V3::ZERO };
        r.settle(land);
        r
    }

    /// At the end of the line, and stopped.
    pub fn arrived(&self) -> bool {
        self.path.length() - self.along < 3.0 && self.speed < 0.4
    }

    /// `go` is whether he has leave to move. `gap` is the distance to whoever is ahead and that one's speed.
    pub fn step(&mut self, go: bool, gap: Option<(f64, f64)>, land: &dyn Land) {
        let left = self.path.length() - self.along;
        // The end of the line is somebody standing there, as far as he is concerned.
        let end = (left + crate::taxi::ROOM + 8.0, 0.0);
        let gap = gap.filter(|g| g.0 < end.0).unwrap_or(end);
        let before = self.speed;
        self.speed = follow(before, if go { self.path.pace(self.along) } else { 0.0 }, Some(gap));
        if left < 2.5 {
            self.speed = (self.speed - 1.0 * DT).max(0.0);
        }
        let slowing = ((before - self.speed) / DT).max(0.0);
        self.dipping += ((deg(0.9) * slowing - self.dip) * 34.0 - self.dipping * 4.6) * DT;
        self.dip += self.dipping * DT;
        self.along = (self.along + self.speed * DT).min(self.path.length());
        self.settle(land);
    }

    fn settle(&mut self, land: &dyn Land) {
        let (at, heading) = self.path.at(self.along);
        (self.pos, self.att) = on_wheels(at, land.height(at[0], at[1]), heading, self.dip);
        self.vel = V3::from_heading(heading, 0.0) * self.speed;
    }

    pub fn spot(&self) -> Spot {
        Spot { pos: self.pos, vel: self.vel, acc: V3::ZERO, bank: 0.0, rolling: 0.0, att: self.att, cas: self.speed, build: Build::Raptor }
    }

    pub fn frame(&self) -> JetFrame {
        let mut frame = JetFrame {
            pos: self.pos,
            vel: self.vel,
            att: self.att,
            g: 1.0,
            tas: self.speed,
            cas: self.speed,
            power: 0.08,
            on_ground: true,
            health: 1.0,
            ..Default::default()
        };
        frame.surfaces.gear = 1.0;
        frame
    }
}
