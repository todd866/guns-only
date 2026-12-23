//! Someone who has never flown before, with the help on: pushes the stick toward the place, lets go when
//! over it, and holds the trigger to go down. For demonstrations, pictures and tests.

use crate::helo::{Ask, HeloFlight, Job};
use crate::helo_play::HeloPlay;
use crate::land::Land;
use guns_core::math::wrap_pi;
use crate::scene::{Scene, auto};
use crate::scene::snow::{Part, Snow};
use guns_core::{Device, DeviceInput, V3, button, key};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::winch::BOOM;
use guns_flight::helo::{self, STANDS, hands};

#[derive(Clone, Copy, Debug, Default)]
pub struct Guest {
    /// Over the place, and going down or winching.
    near: bool,
}

impl Guest {
    pub fn ask(&mut self, flight: &HeloFlight, land: &dyn Land) -> Ask {
        let Some(goal) = flight.goal(land) else { return Ask::Sticks(helo::Ask { cruise: Some(38.0), ..Default::default() }, 0.0) };
        let h = &flight.helo;
        let winching = matches!(flight.sortie().job, Job::Winch { .. });
        if flight.stage() == Stage::Done {
            return Ask::Sticks(helo::Ask { climb: if winching { 0.0 } else { -1.0 }, ..Default::default() }, -1.0);
        }
        let boom = if winching { h.att.rotate(BOOM).flat() } else { V3::ZERO };
        let ship = flight.sortie().ship.filter(|_| !winching).map_or(V3::ZERO, |s| s.at(flight.time()).vel.flat());
        let off = (goal - boom - h.pos).flat();
        let away = off.length();
        // A hook has to be put into someone's hands; wheels only have to be on the circle.
        let (stay, come) = if winching { (1.6, 0.8) } else { (2.8, 1.3) };
        let slow = (h.vel.flat() - ship).length() < 0.7;
        self.near = if self.near { away < stay } else { away < come && slow };
        let heading = h.att.heading_pitch_bank().0;
        let nose = V3::from_heading(heading, 0.0);
        let (ahead, right) = (off.dot(nose), off.dot(V3::UP.cross(nose)));
        // Fast while it is far, and slower all the way in.
        let speed = |x: f64| x.signum() * (0.16 * x.abs()).max((0.45 * x.abs()).min(0.9)).min((1.1 * x.abs()).sqrt()).min(32.0);
        let push = |x: f64, full: f64| if x.abs() < 0.3 { 0.0 } else { (speed(x) / full).clamp(-1.0, 1.0) };
        let turn = if away > 35.0 { wrap_pi(off.heading() - heading) * 1.2 } else if ship.length() > 1.0 { wrap_pi(ship.heading() - heading) } else { 0.0 };
        let high = if winching { 13.0 } else { (6.0 + 0.10 * away).clamp(9.0, 45.0) };
        // Never below the trees or the hangar on the way in.
        let over = (0..8).map(|i| { let p = h.pos + off * (i as f64 / 7.0); land.height(p.x, p.z) }).fold(f64::MIN, f64::max);
        let ground = if flight.sortie().ship.is_some() { goal.y } else if away > 12.0 { over } else { goal.y };
        let up = ground + STANDS + high - h.pos.y;
        let working = flight.stage() == Stage::Working;
        let (pitch, roll) = if self.near || working { (0.0, 0.0) } else { (-push(ahead, if ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 }), push(right, 11.0)) };
        let climb = if winching && working { 0.0 } else if !winching && (self.near || working) { -1.0 } else if up.abs() < 0.8 { 0.0 } else { (up * 0.12).clamp(-1.0, 1.0) };
        let run = if working { -1.0 } else if winching && away < 4.0 && h.vel.length() < 2.5 { 1.0 } else { 0.0 };
        Ask::Sticks(helo::Ask { pitch, roll, yaw: turn.clamp(-1.0, 1.0), climb, ..Default::default() }, run)
    }
}

/// Somebody in a scene that is flown by voice. They do what they hear, a little late, and let go when it says stop. They know
/// nothing else: not where it is, nor what comes next.
#[derive(Clone, Debug)]
pub struct Listener {
    device: Device,
    /// How hard they push, 0..1.
    pub strength: f32,
    /// What they heard a moment ago.
    heard: std::collections::VecDeque<[f32; 2]>,
    doing: [f32; 2],
    pictures: u32,
}

impl Listener {
    /// `late` in sixtieths of a second.
    pub fn new(device: Device, strength: f32, late: usize) -> Listener {
        Listener { device, strength, heard: std::collections::VecDeque::from(vec![[0.0; 2]; late]), doing: [0.0; 2], pictures: 0 }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        let said = play.scene.as_ref().and_then(|s| s.voice().hers.last()).filter(|p| p.age < 0.02);
        if let Some(part) = said {
            let says = |w: &str| part.text.contains(w);
            if says("Stop") || says("Hold") {
                self.doing = [0.0; 2];
            }
            for (word, way) in [("Forward ", [0.0, 1.0]), ("Back ", [0.0, -1.0]), ("Left ", [-1.0, 0.0]), ("Right ", [1.0, 0.0])] {
                if says(word) {
                    self.doing = way;
                }
            }
        }
        self.heard.push_back(self.doing);
        let now = self.heard.pop_front().unwrap_or_default();
        self.pictures += 1;
        // The remote's thumb has to land before it can slide.
        if now == [0.0; 2] || self.device == Device::Remote && self.pictures % 600 == 1 {
            return DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        }
        push(self.device, now.map(|v| v * self.strength))
    }
}

/// Somebody coming down without engines, who has the stick for his hands and the rotor's note for the rest: he pulls when
/// it has gone up and come half way back, a little late, as people are.
pub struct Faller {
    device: Device,
    /// Seconds between hearing it and doing something about it.
    late: f64,
    /// Pulls as soon as the note begins to climb.
    pub hasty: bool,
    /// Never pulls at all.
    pub frozen: bool,
    notes: std::collections::VecDeque<f64>,
    highest: f64,
    down: f64,
}

impl Faller {
    pub fn new(device: Device, late: f64) -> Faller {
        Faller { device, late, hasty: false, frozen: false, notes: Default::default(), highest: 0.0, down: 0.0 }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        let nothing = DeviceInput { device: self.device as u32, pads: 1, touching: u32::from(self.device == Device::Remote), ..Default::default() };
        let Some(Scene::Auto(a)) = &play.scene else { return nothing };
        if matches!(a.part, auto::Part::Ready | auto::Part::Done) {
            (self.highest, self.down) = (0.0, self.down + 1.0 / 60.0);
            self.notes.clear();
        }
        // One button does for both: the first press puts the lever down, and the second pulls.
        let lever = |out: DeviceInput| match self.device {
            Device::Keyboard => DeviceInput { keys: out.keys | key::W, ..out },
            Device::Remote => DeviceInput { buttons: button::UP, ..out },
            _ => DeviceInput { triggers: [0.0, 1.0], ..out },
        };
        match a.part {
            auto::Part::Ready => {
                let press = self.down > 2.3 && self.down < 2.6;
                self.down = if self.down > 3.4 { 0.0 } else { self.down };
                if press { lever(nothing) } else { nothing }
            }
            auto::Part::Done => {
                self.down = 0.0;
                nothing
            }
            _ => {
                self.notes.push_back(play.flight.helo.rotor_speed());
                let heard = if self.notes.len() as f64 > self.late * 60.0 { self.notes.pop_front().unwrap_or(1.0) } else { 1.0 };
                let mut steer = a.well();
                if a.part == auto::Part::Flare {
                    self.highest = self.highest.max(heard);
                    steer.ahead = -1.0;
                }
                // A turn lifts the note a little as well. The flare lifts it a lot.
                let up = self.highest > 1.09;
                let pulls = a.part == auto::Part::Pull || if self.hasty { self.highest > 1.03 } else { up && self.highest - heard > 0.45 * (self.highest - 1.02) };
                // Nobody corrects a degree or two, and with keys he would only overdo it.
                steer.right = if steer.right.abs() < 0.6 { 0.0 } else { steer.right };
                let out = push(self.device, [steer.right as f32, steer.ahead as f32]);
                if pulls && !self.frozen { lever(out) } else { out }
            }
        }
    }
}

/// What pushing right and ahead is on each device.
pub fn push(device: Device, [right, ahead]: [f32; 2]) -> DeviceInput {
    let base = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    match device {
        Device::Keyboard => {
            let one = |v: f32, more: u32, less: u32| if v > 0.2 { more } else if v < -0.2 { less } else { 0 };
            DeviceInput { keys: one(right, key::RIGHT, key::LEFT) | one(ahead, key::UP, key::DOWN), ..base }
        }
        Device::Remote => DeviceInput { touching: 1, touch: [right * 0.7, ahead * 0.7], ..base },
        _ => DeviceInput { left: [right, ahead], touching: 1, ..base },
    }
}

/// Somebody who flies into a clearing by eye: he sees how far it is and how fast he is going, and slows down to suit.
pub struct Arriver {
    device: Device,
    /// How fast he thinks he ought to be, as a share of what is right: less than 1 slows down too soon.
    pub pace: f64,
    /// Goes round once, for no reason.
    pub thinks_again: bool,
    held: u32,
    pictures: u32,
}

impl Arriver {
    pub fn new(device: Device, pace: f64) -> Arriver {
        Arriver { device, pace, thinks_again: false, held: 0, pictures: 0 }
    }

    pub fn input(&mut self, play: &HeloPlay) -> DeviceInput {
        self.pictures += 1;
        let nothing = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let Some(Scene::Snow(s)) = &play.scene else { return nothing };
        // A thumb on the remote's pad lies in the middle, and slides from there.
        let nothing = DeviceInput { touching: u32::from(self.device == Device::Remote && self.pictures > 2), ..nothing };
        if s.part != Part::Final {
            return nothing;
        }
        if self.thinks_again && s.to_go < 120.0 {
            self.held += 1;
            self.thinks_again = self.held < 9;
            return match self.device {
                Device::Keyboard => DeviceInput { keys: key::W, ..nothing },
                Device::Remote => DeviceInput { buttons: button::UP, ..nothing },
                _ => DeviceInput { triggers: [0.0, 1.0], ..nothing },
            };
        }
        let speed = play.flight.helo.vel.flat().length();
        // He is a second or so ahead of it.
        let miss = Snow::well(s.to_go - 1.3 * speed) * self.pace - speed;
        let ahead = if miss.abs() < 1.2 { 0.0 } else { (miss / 3.0).clamp(-1.0, 1.0) };
        let right = if s.aside.abs() < 2.0 { 0.0 } else { (-s.aside / 10.0).clamp(-0.6, 0.6) };
        push(self.device, [right as f32, ahead as f32])
    }
}
