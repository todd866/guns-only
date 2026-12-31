//! People with a controller each, for tests and pictures. They look at the picture and act on it late and roughly, as people
//! do, and press only what a person could.

use super::{Crew, Role, Step};
use crate::App;
use crate::remote;
use guns_core::{Device, DeviceInput, Held, button, key};
use guns_flight::helo::jobs::Stage;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skill {
    /// Pushes gently and lets go in time.
    Careful,
    /// Has never held a controller: all or nothing, and late.
    Rough,
    /// Looks at the ceiling.
    Asleep,
    /// Flies with their eyes shut, by what the operator calls and nothing else.
    Listens,
}

pub struct Person {
    id: u32,
    device: Device,
    skill: Skill,
    pub connected: bool,
    /// What they saw a moment ago: the gap ahead and right and how it closes, the height, and how far off it is.
    seen: VecDeque<[f64; 5]>,
    pub pressing: u32,
    /// Pictures since he last pressed the ring, and what he said with it.
    said: (u32, u32),
    pictures: u32,
    doing: [f64; 2],
    heard: usize,
}

impl Person {
    pub fn new(id: u32, device: Device, skill: Skill) -> Person {
        let late = if skill == Skill::Rough { 26 } else { 14 };
        Person { id, device, skill, connected: true, seen: VecDeque::from(vec![[0.0, 0.0, 0.0, 0.0, 30.0]; late]), pressing: 0, said: (0, 0), pictures: 0, doing: [0.0; 2], heard: 0 }
    }

    pub fn held(&mut self, app: &App) -> Held {
        let base = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        self.pictures += 1;
        let pressed = std::mem::take(&mut self.pressing);
        let mut input = DeviceInput { pressed, buttons: pressed, ..base };
        let place = app.place_of(self.id);
        if let (Some(play), Some(place), 0) = (app.helicopter(), place, pressed)
            && let Some(crew) = &play.crew
        {
            let gap = Crew::gap(&play.flight);
            self.seen.push_back([gap.ahead, gap.right, gap.closing_ahead, gap.closing_right, play.flight.helo.height]);
            let seen = self.seen.pop_front().unwrap();
            let calls = self.skill != Skill::Asleep && self.pictures.is_multiple_of(50) && crew.role(place).is_some_and(|r| crew.due(r).is_some());
            if self.skill != Skill::Asleep {
                match crew.role(place) {
                    Some(Role::Pilot) => input = self.fly(base, seen, crew, play.flight.stage()),
                    Some(Role::Winch) => input = self.winch(base, seen, crew.step),
                    None => {}
                }
            }
            if calls {
                match self.device {
                    Device::Keyboard => (input.keys_pressed, input.keys) = (key::ENTER, input.keys | key::ENTER),
                    Device::Remote => (input.pressed, input.buttons) = (button::CLICK, button::CLICK),
                    _ => (input.pressed, input.buttons) = (button::A, button::A),
                }
            }
        }
        Held { id: self.id, model: 9, input }
    }

    fn fly(&mut self, base: DeviceInput, [ahead, right, closing, across, high]: [f64; 5], crew: &Crew, stage: Stage) -> DeviceInput {
        let far = (ahead * ahead + right * right).sqrt();
        if self.skill == Skill::Listens && crew.door && stage == Stage::Going {
            // Every word is heard once, and done until the next.
            let log = &crew.voice.log;
            for said in &log[self.heard.min(log.len())..] {
                for (word, way) in [("Stop", [0.0; 2]), ("Hold", [0.0; 2]), ("Forward ", [0.0, 0.7]), ("Aft ", [0.0, -0.7]), ("Left ", [-0.7, 0.0]), ("Right ", [0.7, 0.0])] {
                    if said.contains(word) {
                        self.doing = way;
                    }
                }
            }
            self.heard = log.len();
            let [x, y] = self.doing;
            return self.stick(base, [x, y], if high > 20.0 { -0.7 } else { 0.0 });
        }
        if stage != Stage::Going {
            return self.stick(base, [0.0; 2], if high < 9.0 { 0.5 } else { 0.0 });
        }
        let gain = if self.skill == Skill::Rough { 1.0 } else { 0.5 };
        // A push up is fast, and one to the side or back is slow: how far to push is learnt in the first minute.
        let want = |gap: f64, speed: f64, full: f64| {
            let to = (0.30 * gap).clamp(-full, full).clamp(-26.0, 26.0) * if far > 40.0 { 1.0 } else { 0.7 };
            let push = (to - 0.35 * speed) / full * (gain / 0.5);
            if gap.abs() < 0.9 { 0.0 } else { push.clamp(-1.0, 1.0) }
        };
        let full = if crew.door { [3.0 + 4.0 * ((far - 3.0) / 19.0).clamp(0.0, 1.0); 2] } else { [if ahead > 0.0 { 72.0 } else { 8.0 }, 11.0] };
        // A small push does next to nothing, so people push until something happens.
        let felt = |v: f64| if v == 0.0 { 0.0 } else { v.signum() * (0.16 + 0.84 * guns_core::math::pow(v.abs(), 0.6)).min(1.0) };
        let mut y = felt(want(ahead, closing, full[0]));
        let mut x = felt(want(right, across, full[1]));
        if self.skill == Skill::Rough {
            // On and off, and never less than a good push.
            let rough = |v: f64, least: f64| if v.abs() < 0.03 { 0.0 } else { v.signum() * v.abs().max(least) };
            (x, y) = (rough(x, 0.35), rough(y, 0.25));
        }
        let wanted = if far > 60.0 { 30.0 } else { 15.0 };
        let climb = if high > wanted + 4.0 { -0.8 } else if high < wanted - 4.0 { 0.6 } else { 0.0 };
        if far > 60.0 && ahead < far * 0.8 {
            // Turn toward it first.
            let turn = if right > 0.0 { 0.8 } else { -0.8 };
            if self.device == Device::Remote {
                return self.stick(base, [turn, 0.2], climb);
            }
            let mut out = DeviceInput { keys: if turn > 0.0 { key::D } else { key::A }, ..self.stick(base, [0.0; 2], climb) };
            out.right[0] = turn as f32;
            return out;
        }
        self.stick(base, [x, y], climb)
    }

    fn stick(&mut self, base: DeviceInput, [x, y]: [f64; 2], climb: f64) -> DeviceInput {
        match self.device {
            Device::Keyboard => {
                let of = |v: f64, more: u32, less: u32, least: f64| {
                    // Shorter taps for less of a push.
                    let on = f64::from(self.pictures % 48) < v.abs() * 48.0;
                    if on && v.abs() > least { if v > 0.0 { more } else { less } } else { 0 }
                };
                DeviceInput { keys: of(x, key::RIGHT, key::LEFT, 0.02) | of(y, key::UP, key::DOWN, 0.02) | of(climb, key::W, key::S, 0.1), ..base }
            }
            Device::Remote => {
                let buttons = if climb > 0.3 { button::CLICK } else if climb < -0.3 { button::PLAY_PAUSE } else { 0 };
                DeviceInput { left: [x as f32, y as f32], buttons, ..base }
            }
            // On a controller the lever is the right stick, pushed up for more.
            Device::Pad => DeviceInput { left: [x as f32, y as f32], right: crate::hands::Pad::lever(climb, 0.0), ..base },
            _ => DeviceInput { left: [x as f32, y as f32], triggers: [(-climb).max(0.0) as f32, climb.max(0.0) as f32], ..base },
        }
    }

    fn winch(&mut self, base: DeviceInput, [ahead, right, ..]: [f64; 5], step: Step) -> DeviceInput {
        let far = (ahead * ahead + right * right).sqrt();
        let run = match step {
            Step::Steer | Step::Hook if far < 3.5 => 1.0f32,
            Step::Steer | Step::Hook if far < 25.0 => 0.0,
            _ => -1.0,
        };
        // Tells the pilot the longer way first, until it is right.
        let call = if !matches!(step, Step::Steer | Step::Hook) || !(1.6..60.0).contains(&far) {
            [0.0f32; 2]
        } else if ahead.abs() > right.abs() {
            [0.0, ahead.signum() as f32]
        } else {
            [right.signum() as f32, 0.0]
        };
        match self.device {
            Device::Keyboard => {
                let mut keys = if run > 0.0 { key::S } else if run < 0.0 { key::W } else { 0 };
                keys |= if call[0] > 0.0 { key::L } else if call[0] < 0.0 { key::J } else { 0 };
                keys |= if call[1] > 0.0 { key::I } else if call[1] < 0.0 { key::K } else { 0 };
                DeviceInput { keys, ..base }
            }
            Device::Remote => {
                let buttons = if run > 0.0 { button::PLAY_PAUSE } else if run < 0.0 { button::CLICK } else { 0 };
                let word = if call[0] > 0.0 { button::RIGHT } else if call[0] < 0.0 { button::LEFT } else if call[1] > 0.0 { button::UP } else if call[1] < 0.0 { button::DOWN } else { 0 };
                // Once for each thing he has to say. The count goes on by itself.
                self.said.0 += 1;
                let pressed = if word != 0 && (word != self.said.1 || self.said.0 > 300) { word } else { 0 };
                if pressed != 0 {
                    self.said = (0, word);
                }
                DeviceInput { buttons: buttons | pressed, pressed, touching: if pressed != 0 { remote::TURNED } else { 0 }, ..base }
            }
            _ => DeviceInput { triggers: [run.max(0.0), (-run).max(0.0)], right: call, ..base },
        }
    }
}
