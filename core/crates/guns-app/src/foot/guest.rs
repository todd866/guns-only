//! Somebody by script who does an errand with the controls of any device; and the way on foot from one place to another,
//! which he takes and which `guns errands` looks for.

use super::{Foot, Outcome, Person, person};
use crate::glass::Glass;
use crate::land::Land;
use crate::wheels::guest as driver;
use crate::wheels::under::{Near, Solid};
use guns_core::math::{sin_cos, sq, wrap_pi};
use guns_core::{Device, DeviceInput, V3, button, key, v3};
use guns_render::guns_life::Country;
use std::collections::{BTreeMap, BTreeSet};

/// Metres from one step of the search to the next.
const CELL: f64 = 1.0;

/// Places to walk through, or nothing if there is no way of less than `most` metres.
pub fn on_foot(from: [f64; 2], to: [f64; 2], most: f64, solids: &[Solid], land: &dyn Land, country: Option<&dyn Country>) -> Option<Vec<[f64; 2]>> {
    let at = |c: [i32; 2]| [from[0] + f64::from(c[0]) * CELL, from[1] + f64::from(c[1]) * CELL];
    let far = |p: [f64; 2]| (sq(p[0] - to[0]) + sq(p[1] - to[1])).sqrt();
    let mut near = Near::default();
    let mut free = |p: [f64; 2]| {
        let here = v3(p[0], land.height(p[0], p[1]), p[1]);
        near.look(here, land);
        let blocked = |s: &Solid| s.top > here.y + 0.4 && Solid { half: s.half.map(|h| h + person::ROUND + 0.25), ..*s }.holds(here).is_some();
        !near.solids.iter().chain(solids).any(blocked) && (country.is_none_or(|c| c.cover(p[0], p[1]).water <= 0.5) || near.road(p).is_some())
    };
    let mut best: BTreeMap<[i32; 2], (f64, [i32; 2])> = BTreeMap::from([([0, 0], (0.0, [0, 0]))]);
    let mut next = BTreeSet::from([(0u64, [0, 0])]);
    while let Some((_, c)) = next.pop_first() {
        let gone = best[&c].0;
        if far(at(c)) < 1.6 {
            let (mut way, mut c) = (vec![to, at(c)], c);
            while c != [0, 0] {
                c = best[&c].1;
                way.push(at(c));
            }
            way.reverse();
            return Some(way);
        }
        for step in [[1, 0], [0, 1], [-1, 0], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1]] {
            let n = [c[0] + step[0], c[1] + step[1]];
            let long = gone + CELL * f64::from(sq(f64::from(step[0])) as f32 + sq(f64::from(step[1])) as f32).sqrt();
            if long + far(at(n)) > most || best.get(&n).is_some_and(|b| b.0 <= long) || !free(at(n)) {
                continue;
            }
            best.insert(n, (long, c));
            next.insert((((long + far(at(n))) * 100.0) as u64, n));
        }
    }
    None
}

pub struct Guest {
    pub device: Device,
    /// Width of the picture in the overlay's units, and the glass, for fingers.
    pub shape: (f32, Option<Glass>),
    driver: Option<driver::Guest>,
    /// Which leg, and to where.
    leg: (usize, String),
    way: Vec<[f64; 2]>,
    at: usize,
    stuck: f64,
    was: V3,
    /// Pictures since he last pressed.
    waits: u32,
    /// His thumb is on the pad.
    down: bool,
}

impl Guest {
    pub fn new(device: Device) -> Guest {
        Guest { device, shape: (1_920.0, None), driver: None, leg: (usize::MAX, String::new()), way: Vec::new(), at: 0, stuck: 0.0, was: V3::ZERO, waits: 0, down: false }
    }

    pub fn input(&mut self, f: &Foot, land: &dyn Land, country: Option<&dyn Country>) -> DeviceInput {
        let mut input = self.wants(f, land, country);
        // Where a thumb comes down is the middle.
        if input.touching != 0 && !std::mem::replace(&mut self.down, input.touching != 0) {
            input.touch = [0.0; 2];
        }
        self.down = input.touching != 0;
        input
    }

    fn wants(&mut self, f: &Foot, land: &dyn Land, country: Option<&dyn Country>) -> DeviceInput {
        self.waits += 1;
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let slow = f.here() == self.was || f.truck.car.vel.length() < 0.3;
        self.was = f.here();
        let leg = (f.leg, f.goal().name.clone());
        if f.drives {
            self.way.clear();
            if self.leg != leg {
                (self.driver, self.leg) = (None, leg);
            }
            let gate = f.gates.iter().map(|g| (g, g.place(f.truck.car.place(0.0, 0.0, f.truck.car.make.nose)))).find(|(g, [before, right])| (0.0..45.0).contains(before) && right.abs() < 9.0 && !g.is_up());
            if self.driver.is_none() {
                let ways = std::iter::once([f.here().x, f.here().z]).chain(f.way.iter().copied()).collect();
                self.driver = Some(driver::Guest::new(self.device, ways, 14.0));
            }
            let guest = self.driver.as_mut().expect("just made");
            guest.fast = gate.map_or(14.0, |(_, [before, _])| ((before - super::gate::LINE) * 0.6).clamp(0.0, 14.0));
            input = guest.input(&f.truck);
            if gate.is_some_and(|(_, [before, _])| before < super::gate::LINE + 1.0) {
                // The brake, and no more of it than it takes.
                input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
                if f.truck.car.speed() > 0.2 {
                    match self.device {
                        Device::Keyboard => input.keys = key::DOWN,
                        Device::Remote => (input.touching, input.touch) = (1, [0.0, -0.6]),
                        _ => input.triggers[0] = 0.7,
                    }
                }
                if slow && f.point().is_some_and(|p| matches!(p.outcome, Outcome::ShowCard(_))) {
                    self.press(&mut input);
                }
            } else if guest.is_there() && slow && f.point().is_some_and(|p| p.outcome == Outcome::GetOut) {
                self.press(&mut input);
            }
            return input;
        }
        self.driver = None;
        let to = if f.wants_the_truck() { [f.truck.car.place(-0.5 * f.truck.car.make.wide - 0.9, 0.0, 0.1)].map(|p| [p.x, p.z])[0] } else { f.goal_at() };
        let here = [f.person.pos.x, f.person.pos.z];
        if self.leg != leg || self.way.is_empty() || self.stuck > 3.0 {
            let mut solids = f.parked.clone();
            solids.push(f.truck_stands());
            solids.extend(f.gates.iter().flat_map(super::Gate::solids));
            (self.leg, self.at, self.stuck) = (leg, 0, 0.0);
            self.way = on_foot(here, to, 900.0, &solids, land, country).unwrap_or_else(|| vec![to]);
        }
        if f.point().is_some_and(|p| p.outcome == Outcome::Arrive || p.outcome == Outcome::GetIn && f.wants_the_truck() || matches!(p.outcome, Outcome::ShowCard(_))) {
            self.press(&mut input);
            return input;
        }
        let far = |p: &[f64; 2]| (sq(p[0] - here[0]) + sq(p[1] - here[1])).sqrt();
        while self.at + 1 < self.way.len() && far(&self.way[self.at]) < 1.5 {
            self.at += 1;
        }
        self.stuck = if f.person.vel.length() < 0.3 { self.stuck + 1.0 / 60.0 } else { 0.0 };
        let p = self.way[self.at.min(self.way.len() - 1)];
        let off = wrap_pi(v3(p[0] - here[0], 0.0, p[1] - here[1]).heading() - f.view.yaw);
        let (s, c) = sin_cos(off);
        // Through the eyes with one stick he turns first.
        let stick = if f.inside && f.hands.turns { [(1.6 * off).clamp(-1.0, 1.0), if off.abs() < 0.5 { 1.0 } else { 0.0 }] } else { [s, c] };
        match self.device {
            Device::Keyboard => {
                let on = |bit: u32, is: bool| if is { bit } else { 0 };
                input.keys = on(key::RIGHT, stick[0] > 0.38) | on(key::LEFT, stick[0] < -0.38) | on(key::UP, stick[1] > 0.38) | on(key::DOWN, stick[1] < -0.38);
            }
            Device::Remote => (input.touching, input.touch) = (1, stick.map(|v| 0.6 * v as f32)),
            _ => input.left = stick.map(|v| v as f32),
        }
        input
    }

    /// A tap: down for a few pictures, and then up.
    fn press(&mut self, input: &mut DeviceInput) {
        let k = self.waits % 40;
        let (down, first) = (k < 6, k == 0);
        match self.device {
            Device::Keyboard => (input.keys, input.keys_pressed) = (input.keys | if down { key::SPACE } else { 0 }, if first { key::SPACE } else { 0 }),
            Device::Touch => {
                if first {
                    let [l, t, r, b] = super::page::places(self.shape.0, self.shape.1)[0];
                    (input.pressed, input.touch) = (button::A, [(l + r) / self.shape.0 - 1.0, 1.0 - (t + b) / 1_080.0]);
                }
            }
            device => {
                let bit = if device == Device::Remote { button::CLICK } else { button::A };
                (input.buttons, input.pressed) = (if down { bit } else { 0 }, if first { bit } else { 0 });
            }
        }
    }
}

/// Whether somebody can stand here.
pub fn is_free(at: [f64; 2], land: &dyn Land, country: Option<&dyn Country>) -> bool {
    let mut near = Near::default();
    let p = Person::at(at, 0.0, land);
    near.look(p.pos, land);
    country.is_none_or(|c| c.cover(at[0], at[1]).water <= 0.5) && !near.solids.iter().any(|s| s.top > p.pos.y + 0.4 && Solid { half: s.half.map(|h| h + person::ROUND), ..*s }.holds(p.pos).is_some())
}
