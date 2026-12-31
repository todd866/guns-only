//! Somebody who plays the gravel bar with one device or another, for tests and pictures.
//!
//! With the remote's ring or a thumb on glass he points, and the guide has the rest. With a pad or with keys the aeroplane is
//! his to fly, so he flies it as the guide would, through the same controls a player has. [`Guest::new`] is steady on them;
//! [`Guest::rusty`] is a quarter of a second late, aims a little long, and his hands are never still.

use super::{At, Bush, Guide, KEY_MOST, LENGTH, NEED, Stage};
use crate::glass::Glass;
use crate::hands::soften;
use crate::scene::Push;
use guns_core::math::{sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, button, key};
use guns_flight::cub::Hands;

/// How far past what is wanted a control that is only on or off goes before it is let go, and short of it before it is held.
const PLAY: f64 = 0.04;
/// How many pictures late the rusty one is.
const LATE: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// Aims at the mark, and is steady.
    Steady,
    /// A quarter of a second late, a little long, and never still.
    Rusty,
}

/// What there was to see, for when he is late.
#[derive(Clone, Copy, Debug)]
struct Seen {
    stage: Stage,
    past: f64,
    right: f64,
    up: f64,
    speed: f64,
    round: f64,
    watch: bool,
    soft: bool,
    room: bool,
    stood: bool,
    long: f64,
    firm: f64,
    soft_after: f64,
}

impl Seen {
    fn of(b: &Bush, up: f64) -> Seen {
        let [past, right] = b.place();
        Seen {
            stage: b.stage,
            past,
            right,
            up,
            speed: b.cub.vel.flat().length(),
            round: wrap_pi(b.cub.att.heading_pitch_bank().0 - b.heading()).abs(),
            watch: b.watch.is_some(),
            soft: b.notes.soft.is_some(),
            room: b.notes.room.is_some(),
            stood: b.notes.stood,
            long: b.bar().length,
            firm: b.firm(),
            soft_after: b.bar().soft_after,
        }
    }
}

pub struct Guest {
    pub device: Device,
    /// How far past the place chosen he aims, metres. Nought is right on it.
    pub aims: f64,
    /// Which line of the card he chooses, and whether he waits until it has stopped before he turns.
    pub leaves: bool,
    pub stops: bool,
    /// He touches nothing on the way down.
    pub rests: bool,
    pub skill: Skill,
    /// Width of the picture in the overlay's units, and the glass, for fingers.
    pub shape: (f32, Option<Glass>),
    pressed: bool,
    choosing: u32,
    /// When he flies by hand: the guide he flies by, the hands it asked for, and which way he holds what is only on or off.
    guide: Guide,
    held: Hands,
    holding: [i8; 4],
    seen: std::collections::VecDeque<Seen>,
    time: f64,
}

impl Guest {
    pub fn new(device: Device) -> Guest {
        Guest {
            device,
            aims: 0.0,
            leaves: false,
            stops: false,
            rests: false,
            skill: Skill::Steady,
            shape: (1_920.0, None),
            pressed: false,
            choosing: 0,
            guide: Guide::default(),
            held: Hands::default(),
            holding: [0; 4],
            seen: Default::default(),
            time: 0.0,
        }
    }

    /// The same pilot, a quarter of a second late with everything, aiming a little long, and never still.
    pub fn rusty(device: Device) -> Guest {
        Guest { skill: Skill::Rusty, aims: 3.0, ..Guest::new(device) }
    }

    /// `up` is how high the wheels are.
    pub fn input(&mut self, b: &Bush, up: f64) -> DeviceInput {
        self.time += 1.0 / 60.0;
        if matches!(b.stage, Stage::Decide | Stage::Over) {
            return self.choose(b);
        }
        // So that the card is taken from its first picture.
        self.choosing = 0;
        // Each stage begins where the aeroplane is put, and so does he.
        if b.age < 0.02 {
            self.guide = Guide::default();
            self.held = Hands { throttle: b.lever(), ..Default::default() };
        }
        self.seen.push_back(Seen::of(b, up));
        if self.seen.len() > LATE + 1 {
            self.seen.pop_front();
        }
        let seen = if self.skill == Skill::Rusty { self.seen.front() } else { self.seen.back() };
        let (x, y, go, slow, press) = self.wish(seen.expect("just seen"));
        if matches!(self.device, Device::Remote | Device::Touch) {
            return self.send(x, y, go, slow, press);
        }
        // Flown by hand: what the guide would do for a thumb that pointed so, done with his own hands.
        // `y` is up for up; a thumb pushed forward is ahead.
        let push = Push { right: x, ahead: -y, climb: f64::from(u8::from(go)) - f64::from(u8::from(slow)), turn: 0.0 };
        let at = At { cub: &b.cub, stage: b.stage, flaps: b.flaps(), place: b.place(), heading: b.heading() };
        // He sees a picture at a time, and his hands go on with it between pictures: two ticks of them for each.
        let mut hands = self.guide.hands(push, at, up, self.held);
        hands = self.guide.hands(push, at, up, hands);
        if self.skill == Skill::Rusty {
            hands = Hands {
                roll: hands.roll + 0.05 * sin(self.time * 1.7),
                pull: hands.pull + 0.04 * sin(self.time * 1.3 + 1.0),
                yaw: hands.yaw + 0.06 * sin(self.time * 0.9 + 2.0),
                ..hands
            };
        }
        self.held = hands;
        self.by_hand(b, hands, press)
    }

    /// What he would ask for, on what he saw: across, up, whether to go, whether to slow, and whether to press.
    fn wish(&self, s: &Seen) -> (f64, f64, bool, bool, bool) {
        let (mut x, mut y, mut go, mut slow, mut press) = (0.0, 0.0, false, false, false);
        let (past, right, speed) = (s.past, s.right, s.speed);
        match s.stage {
            Stage::High | Stage::Middle => press = !s.watch && past > 0.0 && past < 20.0 || s.watch && past > s.long,
            Stage::Low => press = s.soft_after < 1.0 && past > s.firm && !s.soft,
            Stage::Wheel => {
                y = if past > 10.0 && past < s.long - 70.0 { -1.0 } else if past > s.long - 60.0 { 0.8 } else { 0.0 };
                x = if s.up < 1.2 && past < s.long - 70.0 { 0.35 } else { 0.0 };
            }
            Stage::Final if self.rests => {}
            Stage::Final => {
                // Where it will come down if nothing is done, and a push one way or the other.
                let left = LENGTH + self.aims - past;
                let carries = 4.0 + 16.0 * s.up.clamp(0.0, 4.0);
                y = if s.up > 4.0 { 0.0 } else { ((left - carries) * 0.03).clamp(-1.0, 0.4) };
                if left < 6.0 {
                    y = -1.0;
                }
                x = (-0.05 * right).clamp(-0.4, 0.4);
            }
            Stage::Down => {
                // On to where there is room enough behind it, or as far as it is firm.
                let there = past > (NEED + 8.0).min(s.firm - 25.0);
                slow = speed > if past > NEED - 45.0 { 7.0 } else { 11.0 } && s.round < deg(30.0);
                if self.stops {
                    slow = s.room && speed > 0.2 && !s.stood;
                }
                if speed < 7.5 && there && !self.stops || s.stood || s.round > deg(30.0) {
                    x = 1.0;
                    go = speed < 4.0;
                } else {
                    go = speed < 6.5 && !self.stops;
                    x = (0.06 * -right).clamp(-0.5, 0.5);
                }
            }
            // It finds the middle by itself.
            Stage::Away => go = true,
            Stage::Decide | Stage::Over => {}
        }
        (x, y, go, slow, press)
    }

    fn choose(&mut self, b: &Bush) -> DeviceInput {
        self.choosing += 1;
        let (down, take) = (self.choosing == 50 && self.leaves && b.stage == Stage::Decide, self.choosing == 90);
        let mut input = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if self.device == Device::Keyboard {
            input.keys_pressed = if down { key::DOWN } else if take { key::ENTER } else { 0 };
        } else {
            input.pressed = if down { button::DOWN } else if take { button::A } else { 0 };
            // A finger goes to the line itself.
            let [l, t, r, b] = super::page::choices(self.shape.0, self.shape.1)[usize::from(self.leaves && b.stage == Stage::Decide)];
            if self.device == Device::Touch {
                input.touch = [(l + r) / self.shape.0 - 1.0, 1.0 - (t + b) / 1_080.0];
            }
        }
        input
    }

    /// `y` is up for up.
    fn send(&mut self, x: f64, y: f64, go: bool, slow: bool, press: bool) -> DeviceInput {
        let first = press && !self.pressed;
        self.pressed = press;
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let stick = [x as f32, -y as f32];
        match self.device {
            Device::Keyboard => {
                let on = |bit: u32, is: bool| if is { bit } else { 0 };
                i.keys = on(key::RIGHT, x > 0.3) | on(key::LEFT, x < -0.3) | on(key::UP, y < -0.3) | on(key::DOWN, y > 0.3) | on(key::W, go) | on(key::S, slow);
                i.keys_pressed = on(key::SPACE, first);
            }
            Device::Remote => {
                i.left = stick;
                (i.buttons, i.pressed) = (if go || press { button::CLICK } else { 0 } | if slow { button::PLAY_PAUSE } else { 0 }, if first { button::CLICK } else { 0 });
            }
            Device::Pad => {
                let lever = f64::from(i8::from(go) - i8::from(slow));
                (i.left, i.right) = (stick, crate::hands::Pad::lever(lever, 0.0));
                i.pressed = if first { button::A } else { 0 };
            }
            _ => {
                (i.left, i.triggers) = (stick, [f32::from(u8::from(slow)), f32::from(u8::from(go))]);
                i.pressed = if first { button::A } else { 0 };
            }
        }
        i
    }

    /// The same hands through the controls of a pad or of a keyboard. A pad's stick goes as far as it is pushed; the pedals
    /// on the bumpers, the keys and the lever are only on or off, and are held until what they move is past what is wanted.
    fn by_hand(&mut self, b: &Bush, h: Hands, press: bool) -> DeviceInput {
        let s = &b.cub.surfaces;
        let moves = [s.ailerons, s.elevator, s.rudder];
        let wanted = [h.roll, h.pull, h.yaw];
        for ((held, want), (now, most)) in self.holding[..3].iter_mut().zip(wanted).zip(moves.into_iter().zip(KEY_MOST)) {
            let short = want.clamp(-soften(most), soften(most)) - now;
            *held = if short.abs() > PLAY && short.signum() != f64::from(*held) {
                short.signum() as i8
            } else if *held != 0 && -short * f64::from(*held) > PLAY {
                0
            } else {
                *held
            };
        }
        let short = h.throttle - b.lever();
        self.holding[3] = if short.abs() > 0.01 { short.signum() as i8 } else { self.holding[3] };
        let on = |bit: u32, held: i8, way: i8| if held == way { bit } else { 0 };
        let first = press && !self.pressed;
        self.pressed = press;
        let mut i = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let [right, back, foot, lever] = self.holding;
        let flap_step = h.flaps - b.flaps_set();
        match self.device {
            Device::Keyboard => {
                i.keys = on(key::RIGHT, right, 1) | on(key::LEFT, right, -1) | on(key::DOWN, back, 1) | on(key::UP, back, -1);
                i.keys |= on(key::D, foot, 1) | on(key::A, foot, -1) | on(key::W, lever, 1) | on(key::S, lever, -1);
                let flap = if flap_step > 0.1 { key::G } else if flap_step < -0.1 { key::T } else { 0 };
                i.keys |= flap;
                i.keys_pressed = if first { key::SPACE } else { 0 } | flap;
            }
            _ => {
                // The stick that gets those hands: the pad's own curve, and its dead zone, undone.
                let [x, y]: [f64; 2] = [stiff(h.roll), -stiff(h.pull)];
                let far = (x * x + y * y).sqrt();
                let [x, y] = match far > 1.0e-9 {
                    true => [x / far * (0.14 + 0.86 * far), y / far * (0.14 + 0.86 * far)],
                    false => [0.0; 2],
                };
                i.left = [x as f32, y as f32];
                // The lever is the right stick up and down, moving a step a picture.
                let step = (h.throttle - b.lever()) / (0.8 * DT * 2.0);
                i.right = crate::hands::Pad::lever(step.clamp(-1.0, 1.0), 0.0);
                // The triggers are the rudder, and both together are differential toe brakes.
                let brakes = b.cub.on_ground() && h.brakes[0] > 0.05 && h.brakes[1] > 0.05;
                i.triggers = if brakes {
                    [h.brakes[0].clamp(0.06, 1.0) as f32, h.brakes[1].clamp(0.06, 1.0) as f32]
                } else if h.yaw > 0.0 {
                    [0.0, h.yaw.clamp(0.0, 1.0) as f32]
                } else {
                    [(-h.yaw).clamp(0.0, 1.0) as f32, 0.0]
                };
                let flap = if flap_step > 0.1 { button::RB } else if flap_step < -0.1 { button::X } else { 0 };
                i.buttons = flap;
                i.pressed = if first { button::A } else { 0 } | flap;
            }
        }
        i
    }
}

/// Where a stick has to be for the aeroplane to be asked for this: the stick's own curve, undone.
fn stiff(asked: f64) -> f64 {
    let mut x = asked / 0.65;
    for _ in 0..8 {
        x -= (0.65 * x + 0.35 * x * x * x - asked) / (0.65 + 1.05 * x * x);
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::round_dead_zone;

    #[test]
    fn the_stick_is_undone_as_far_as_it_is_pushed() {
        for asked in [-1.0, -0.7, -0.2, 0.0, 0.05, 0.5, 0.9, 1.0] {
            assert!((soften(stiff(asked)) - asked).abs() < 1.0e-9, "{asked}");
        }
        // And what is asked comes back out of the pad's dead zone whole.
        let asked: [[f64; 2]; 4] = [[0.0, 0.0], [0.3, -0.1], [-0.05, 0.02], [0.9, 0.3]];
        for [x, y] in asked {
            let far = (x * x + y * y).sqrt();
            let raw = if far > 1.0e-9 { [x / far * (0.14 + 0.86 * far), y / far * (0.14 + 0.86 * far)] } else { [0.0; 2] };
            let got = round_dead_zone([raw[0] as f32, raw[1] as f32], 0.14);
            assert!((got.0 - x).abs() < 1.0e-5 && (got.1 - y).abs() < 1.0e-5, "{x} {y}: {got:?}");
        }
    }
}
