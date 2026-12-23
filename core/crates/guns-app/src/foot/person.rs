//! Somebody on foot: where he goes when a stick is pushed, and what stops him.

use crate::land::Land;
use crate::wheels::under::{Near, Solid};
use guns_core::math::{approach, lag, sin_cos, sq, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Country, Shape};

pub const WALK: f64 = 1.7;
pub const RUN: f64 = 5.2;
/// Whoever pushes all the way for this long is in a hurry, seconds.
const HURRY: f64 = 0.45;
/// How much room he takes, and how high his eyes are, metres.
pub const ROUND: f64 = 0.32;
pub const EYES: f64 = 1.68;
/// Steeper than this he does not go up, metres a metre.
const STEEP: f64 = 0.85;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Person {
    pub pos: V3,
    pub vel: V3,
    /// Which way he faces.
    pub heading: f64,
    pub stride: f64,
    /// Seconds that he has been asked for all of it.
    pushed: f64,
    pub gone: f64,
}

impl Person {
    pub fn at(at: [f64; 2], heading: f64, land: &dyn Land) -> Person {
        Person { pos: v3(at[0], land.height(at[0], at[1]), at[1]), heading, ..Default::default() }
    }

    /// One tick. `wants` is the way he is asked to go, east and north, as long as 1.
    pub fn tick(&mut self, wants: [f64; 2], near: &Near, solids: &[Solid], land: &dyn Land, country: Option<&dyn Country>) {
        let push = (sq(wants[0]) + sq(wants[1])).sqrt().min(1.0);
        self.pushed = if push > 0.92 { self.pushed + DT } else { 0.0 };
        let fast = if self.pushed > HURRY { RUN } else { WALK * push };
        let to = v3(wants[0], 0.0, wants[1]).unit_or(V3::ZERO) * fast;
        self.vel = self.vel + (to - self.vel) * lag(DT, if push > 0.0 { 0.14 } else { 0.07 });
        if self.vel.length() < 0.02 {
            self.vel = V3::ZERO;
        }
        let from = self.pos;
        let dry = |p: V3| country.is_none_or(|c| c.cover(p.x, p.z).water <= 0.5) || near.road([p.x, p.z]).is_some();
        // Into water or up a bank he does not go, but along the edge of it he does.
        let mut next = from;
        for step in [v3(self.vel.x, 0.0, self.vel.z), v3(self.vel.x, 0.0, 0.0), v3(0.0, 0.0, self.vel.z)] {
            let p = from + step * DT;
            let ahead = from + step.unit_or(V3::ZERO) * 0.6;
            let up = near.footing([ahead.x, ahead.z], from.y + 0.6, land, country).height - from.y;
            if (dry(p) || !dry(from)) && up < 0.6 * STEEP {
                next = p;
                break;
            }
        }
        for _ in 0..2 {
            for solid in near.solids.iter().chain(solids).filter(|s| s.top > from.y + 0.4) {
                let wide = Solid { half: solid.half.map(|h| h + ROUND), ..*solid };
                if let Some((deep, out)) = wide.holds(next) {
                    next += out * deep;
                    let into = self.vel.dot(out).min(0.0);
                    self.vel -= out * into;
                }
            }
        }
        let floor = near.footing([next.x, next.z], from.y + 0.6, land, country).height;
        next.y = from.y + (floor - from.y) * lag(DT, 0.05);
        self.pos = next;
        let went = (self.pos - from).flat().length();
        self.gone += went;
        self.stride += went * 2.9;
        if self.vel.length() > 0.2 {
            let off = wrap_pi(self.vel.heading() - self.heading);
            self.heading = wrap_pi(self.heading + approach(0.0, off, 9.0 * DT));
        }
    }

    pub fn body(&self) -> Body {
        let speed = self.vel.flat().length();
        let wide = if speed > 0.15 { (0.24 + 0.125 * speed).min(0.80) } else { 0.0 };
        Body {
            shape: Shape::Person,
            at: self.pos,
            turn: Quat::from_heading_pitch_bank(self.heading, 0.0, 0.0),
            scale: 1.0,
            tint: [0.115, 0.135, 0.075],
            pose: [self.stride as f32, wide as f32, 0.0, 0.0],
            vel: self.vel,
        }
    }
}

/// A stick, up and to the right, turned to the way that somebody looks.
pub fn turned(stick: [f64; 2], look: f64) -> [f64; 2] {
    let (s, c) = sin_cos(look);
    [stick[1] * s + stick[0] * c, stick[1] * c - stick[0] * s]
}
