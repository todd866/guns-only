//! Somebody by script who drives the stage with the controls of any device, better or worse. He reads the road ahead as it is
//! laid down: where it goes is most of his steering, and how fast it lets him go is his pace. With keys or a cross he has only
//! left, right and nothing, so he keeps in mind how far the wheel has gone over, as anybody does who has driven like that for years.

use super::Rally;
use crate::wheels::hands::key_steer;
use super::hands::FULL;
use crate::course::bends::{Going, Sharp, What, bent};
use guns_core::math::{G0, asin, atan2, sin, sq, tan, wrap_pi};
use guns_core::{Device, DeviceInput, button, key};

/// Matched pad trace for physics checks and chase captures. Approach the
/// first hairpin normally, commit to a short burst, then read the exit again.
pub fn power_entry(input: &mut DeviceInput, along: f64, frame: usize, start: &mut Option<usize>) {
    input.buttons &= !button::A;
    if along>=805. { start.get_or_insert(frame); }
    if start.is_some_and(|at| frame-at<32) {
        input.left[0] = -0.9;
        input.triggers = [0.,0.84];
    }
}

/// How well he drives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    pub name: &'static str,
    /// What he dares to pull sideways and how hard he plans to slow, m/s2.
    pub sideways: f64,
    pub slows: f64,
    /// The most he goes, m/s.
    pub most: f64,
    /// Seconds behind the road that his hands are.
    pub late: f64,
    /// How far his hands wander on the wheel.
    pub wanders: f64,
    /// With only a ring, whose car goes by itself: how much faster than its own careful pace a straight has to let him go before he
    /// asks for full power, m/s.
    pub eager: f64,
    /// Whether he throws it round a hairpin.
    pub throws: bool,
    /// How hard he turns for each radian that the road ahead lies off his way: the steadier his hands, the more he dares.
    pub steadies: f64,
}

pub const NEW: Skill = Skill { name: "new", sideways: 3.0, slows: 2.4, most: 19.0, late: 0.22, wanders: 0.05, eager: 7.0, throws: false, steadies: 1.3 };
pub const USED: Skill = Skill { name: "used to it", sideways: 4.2, slows: 3.4, most: 26.0, late: 0.12, wanders: 0.02, eager: 3.5, throws: false, steadies: 1.7 };
pub const GOOD: Skill = Skill { name: "good", sideways: 5.0, slows: 4.2, most: 38.0, late: 0.05, wanders: 0.0, eager: 0.0, throws: true, steadies: 2.2 };
pub const SKILLS: [Skill; 3] = [NEW, USED, GOOD];

/// Pictures over which a wheel that is only pushed one way or the other is held, on average, where he wants it.
const WINDOW: usize = 6;
/// What a tyre on the loose rock of a stage can pull sideways at most, m/s2, for each of a car's own grip.
const SIDEWAYS: f64 = 0.68 * G0;

pub struct Guest {
    pub device: Device,
    pub skill: Skill,
    /// Triggers that are only on or off, and a cross in place of a stick.
    pub digital: bool,
    time: f64,
    /// What his hands were to do, and since when: they get there a little later.
    late: std::collections::VecDeque<(f64, f64)>,
    pressed: f64,
    /// How far the wheel has gone over with only left and right to press, as the game has it, picture by picture.
    wheel: f64,
    gone: std::collections::VecDeque<f64>,
}

impl Guest {
    pub fn new(device: Device, skill: Skill) -> Guest {
        Guest { device, skill, digital: false, time: 0.0, late: Default::default(), pressed: 9.0, wheel: 0.0, gone: Default::default() }
    }

    /// With only left, right and nothing: which of them to hold this picture, so that over the last few the wheel has been where
    /// he wants it.
    fn push(&mut self, wants: f64, speed: f64) -> f64 {
        let old: f64 = self.gone.iter().sum();
        let best = [-1.0, 0.0, 1.0].into_iter().min_by(|a, b| {
            let over = |way: f64| {
                let one = key_steer(self.wheel, way, speed);
                (old + one + key_steer(one, way, speed) - wants * (self.gone.len() + 2) as f64).abs()
            };
            over(*a).total_cmp(&over(*b)).then(b.total_cmp(a))
        }).unwrap_or(0.0);
        let one = key_steer(self.wheel, best, speed);
        let two = key_steer(one, best, speed);
        self.wheel = two;
        self.gone.push_back(0.5 * (one + two));
        if self.gone.len() > WINDOW {
            self.gone.pop_front();
        }
        best
    }

    /// Once for each picture, a sixtieth of a second.
    pub fn input(&mut self, r: &Rally) -> DeviceInput {
        const PICTURE: f64 = 1.0 / 60.0;
        self.time += PICTURE;
        self.pressed += PICTURE;
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let (line, car, s) = (&r.stage.course.line, &r.own.wheels.car, &self.skill);
        let speed = car.speed();
        let m = car.make;
        // The wheel has to be turned so far for the way the road goes a little ahead, and a little more for not heading at it.
        let look = 4.0 + 0.6 * speed.max(0.0);
        let ([x, z], _) = line.at(r.own.along + look);
        // He sees where he is going, not where his nose points: on a loose road the back of the car is always a little out.
        let going = if car.vel.length() > 3.0 { car.vel.heading() } else { car.att.forward().heading() };
        let off = wrap_pi(atan2(x - car.pos.x, z - car.pos.z) - going);
        // On a loose road the back of the car slides out of a turn, and the front wheels follow the slide of their own accord, so
        // the wheel is turned further into the turn for that too.
        let curve = 0.5 * (bent(line, r.own.along + look - 4.0) + bent(line, r.own.along + look + 4.0));
        let pull = (sq(speed) * curve).clamp(-0.92 * m.grip * m.digs * SIDEWAYS, 0.92 * m.grip * m.digs * SIDEWAYS);
        let slide = tan(asin(pull.abs() / (m.grip * m.digs * SIDEWAYS)) / 1.45) / m.keen;
        let round = ((m.front + m.back) * curve + m.catches * slide * curve.signum()) / (m.most_turn / (1.0 + sq(speed / m.calm)));
        let wants = (round + s.steadies * off + s.wanders * sin(1.9 * self.time)).clamp(-1.0, 1.0);
        // His pace from here on: he plans to slow sooner than he could, because slowing hard and turning do not go together.
        let plan = Going { sideways: 0.8 * s.sideways, slows: 0.75 * s.slows, reads: 0.0 };
        let fast = plan.fastest(line, r.own.along, speed).min(s.most);
        self.late.push_back((wants, ((fast - speed) * 0.3).clamp(-1.0, 1.0)));
        let (steer, go) = if self.late.len() as f64 * PICTURE > s.late { self.late.pop_front().unwrap_or_default() } else { (0.0, 0.0) };
        // Into a hairpin with the back wheels locked, until the nose is round.
        let hairpin = r.stage.notes.iter().any(|n| matches!(n.what, What::Bend { sharp: Sharp::Hairpin, .. }) && r.own.along > n.from + 2.0 && r.own.along < n.from + 26.0);
        let throws = s.throws && hairpin && off.abs() > 0.45 && (7.0..13.0).contains(&speed);
        match self.device {
            Device::Keyboard => {
                let way = self.push(steer, speed);
                input.keys |= if way > 0.0 { key::RIGHT } else if way < 0.0 { key::LEFT } else { 0 };
                input.keys |= if go > 0.1 { key::UP } else if go < -0.25 { key::DOWN } else { 0 };
                input.keys |= if throws { key::SPACE } else { 0 };
            }
            Device::Remote => {
                // One thumb: on the ring, or for a tenth of a second on the middle.
                if self.pressed < 0.10 {
                    input.buttons = button::CLICK;
                    return input;
                }
                // Further over than the ring goes, the ring's own foot is pressed.
                if steer.abs() > 0.70 {
                    input.buttons |= if steer > 0.0 { button::DOWN } else { button::UP };
                } else if steer.abs() > 0.02 {
                    (input.touching, input.touch) = (1, [0.0, -(steer.signum() * (0.35 + 0.65 * steer.abs() / 0.70)) as f32]);
                }
                if go < -0.35 || throws {
                    input.buttons |= button::PLAY_PAUSE;
                } else if fast > speed + s.eager && steer.abs() < 0.2 && r.hands.full < 0.3 * FULL && r.waits <= 0.0 && self.pressed > 1.0 {
                    self.pressed = 0.0;
                    (input.buttons, input.pressed) = (button::CLICK, button::CLICK);
                }
            }
            _ if self.digital => {
                let way = self.push(steer, speed);
                input.buttons |= if way > 0.0 { button::RIGHT } else if way < 0.0 { button::LEFT } else { 0 };
                input.triggers = if go > 0.1 { [0.0, 1.0] } else if go < -0.25 { [1.0, 0.0] } else { [0.0; 2] };
                input.buttons |= if throws { button::A } else { 0 };
            }
            Device::Touch => {
                input.left[0] = if throws { steer.signum() as f32 } else { (steer.signum() * (0.10 + 0.90 * steer.abs())) as f32 };
                input.triggers = if throws { [1.0, 0.0] } else { [((-go).max(0.0) * 0.90 + 0.10 * f64::from(go < -0.02)) as f32, (go.max(0.0) * 0.90 + 0.10 * f64::from(go > 0.02)) as f32] };
            }
            _ => {
                // The stick is further from its middle than the wheel is from the middle, and more so the further it goes.
                let x = (-0.35 + (0.1225 + 2.6 * steer.abs()).sqrt()) / 1.3;
                input.left[0] = ((0.10 + 0.90 * x) * steer.signum() * f64::from(steer.abs() > 0.004)) as f32;
                input.triggers = [(-go).max(0.0) as f32, go.max(0.0) as f32];
                input.buttons |= if throws { button::A } else { 0 };
            }
        }
        input
    }
}

/// A repeatable two-pad workload on the real display clock. Keep the normal
/// controller routing, terrain, cars, adaptive scaler and both camera paths.
pub struct Trial {
    step: u32,
    drivers: [Guest; 2],
}

impl Default for Trial {
    fn default() -> Self {
        Self { step: 0, drivers: [GOOD, GOOD].map(|skill| Guest::new(Device::Pad, skill)) }
    }
}

impl Trial {
    pub fn pads(&mut self, app: &mut crate::App) -> [guns_core::Held; 2] {
        let pad = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
        let mut inputs = [pad; 2];
        match self.step {
            0 => inputs[0].pressed = button::L3,
            3 => inputs[1].pressed = button::A,
            // No menu leads to the rally game any more: its own trial goes in by its own door.
            7 => app.start_old_rally(&pad),
            10 => inputs[1].pressed = button::R3,
            _ => {}
        }
        if let Some(r) = app.rally() && let Some(other) = r.rival.as_deref() && self.step > 10 {
            inputs[0] = self.drivers[0].input(r);
            if other.time > 5.0 { inputs[1] = self.drivers[1].input(other); }
        }
        self.step = self.step.saturating_add(1);
        [0,1].map(|i| guns_core::Held {
            id: i as u32 + 1, model: i as u32 + 3, input: DeviceInput { pads: 2, ..inputs[i] }
        })
    }
}
