//! What the tyres leave: smoke, dust, thrown snow or water, and black lines.

use guns_core::math::sq;
use guns_core::{Quat, Rng, V3};
use guns_flight::car::Car;
use guns_render::guns_life::{Body, Puff, Shape};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Cloud {
    at: V3,
    vel: V3,
    born: f64,
    big: f32,
    thick: f32,
    color: [f32; 3],
    lasts: f64,
    seed: f32,
}

const CLOUDS: usize = 160;
const LINES: usize = 420;
/// Metres of one piece of a black line.
const PIECE: f64 = 0.5;

pub struct Trail {
    clouds: VecDeque<Cloud>,
    lines: VecDeque<(V3, Quat)>,
    /// Where each wheel last left a piece, and how much is owed in clouds.
    last: [Option<V3>; 4],
    owed: [f64; 4],
    luck: Rng,
}

impl Default for Trail {
    fn default() -> Trail {
        Trail { clouds: VecDeque::new(), lines: VecDeque::new(), last: [None; 4], owed: [0.0; 4], luck: Rng::stream(11, "tyres", 0) }
    }
}

impl Trail {
    /// One tick. `loose` is what each wheel is on: 0 for concrete, 1 for gravel or grass.
    pub fn tick(&mut self, car: &Car, loose: [f64; 4], time: f64) {
        let up = car.att.up();
        for (i, w) in car.wheels.iter().enumerate() {
            let speed = car.vel.length();
            if w.load <= 0.0 {
                self.last[i] = None;
                continue;
            }
            let slides = (w.slips - 1.8).max(0.0);
            if loose[i] < 0.5 && slides > 0.6 {
                if self.last[i].is_none_or(|l| (l - w.at).length() > PIECE * 0.9) {
                    let way = self.last[i].map_or(car.vel, |l| w.at - l).unit_or(car.att.forward());
                    self.lines.push_back((w.at + up * 0.015, Quat::look(way, up)));
                    self.last[i] = Some(w.at);
                }
            } else {
                self.last[i] = None;
            }
            let rate = if loose[i] > 0.5 { 0.9 * (speed - 2.0).max(0.0) + 5.0 * slides } else { 7.0 * (slides - 1.2).max(0.0) };
            self.owed[i] += rate.min(26.0) * guns_core::DT;
            if self.owed[i] >= 1.0 {
                self.owed[i] -= 1.0;
                let any = [(); 4].map(|()| self.luck.unit());
                let dust = loose[i] > 0.5;
                self.clouds.push_back(Cloud {
                    at: w.at + up * 0.12,
                    vel: car.vel * 0.22 + V3 { x: any[0] - 0.5, y: 0.5 + 0.7 * any[1], z: any[2] - 0.5 },
                    born: time,
                    big: 0.28,
                    thick: if dust { 0.34 } else { 0.26 },
                    color: if dust { [0.36, 0.29, 0.20] } else { [0.62, 0.62, 0.63] },
                    lasts: if dust { 2.6 } else { 1.7 },
                    seed: any[3] as f32,
                });
            }
        }
        while self.clouds.len() > CLOUDS || self.clouds.front().is_some_and(|c| time - c.born > c.lasts) {
            self.clouds.pop_front();
        }
        while self.lines.len() > LINES {
            self.lines.pop_front();
        }
    }

    pub fn lines(&self) -> impl Iterator<Item = Body> + '_ {
        self.lines.iter().map(|(at, turn)| Body { shape: Shape::Skid, at: *at, turn: *turn, scale: 1.0, tint: [1.0; 3], pose: [0.0; 4], vel: V3::ZERO })
    }

    /// The farthest first, which is the order they are drawn in.
    pub fn puffs(&self, eye: V3, time: f64, height: &dyn Fn(f64, f64) -> f64) -> Vec<Puff> {
        // Few enough to be put in their places one by one.
        let mut all: Vec<Puff> = Vec::with_capacity(self.clouds.len());
        for c in &self.clouds {
            let age = (time - c.born).max(0.0);
            let share = (age / c.lasts).min(1.0);
            // The air stops it soon.
            let gone = c.vel * (0.45 * (1.0 - guns_core::math::exp(-age / 0.45)));
            let at = c.at + gone + V3::UP * (0.25 * age);
            let puff = Puff { at, radius: c.big + (1.5 * share.sqrt()) as f32, thick: c.thick * sq(1.0 - share) as f32, color: c.color, above: (at.y - height(at.x, at.z)).max(0.05) as f32, seed: c.seed, age: age as f32, lies: c.vel.heading() as f32 };
            let far = (at - eye).length_sq();
            let place = all.iter().position(|p| (p.at - eye).length_sq() < far).unwrap_or(all.len());
            all.insert(place, puff);
        }
        all
    }
}
