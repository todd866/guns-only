//! What the controls mean. A shell reports positions and presses; this decides what they do.
//!
//! The controller layout is the owner's, from the browser game: left stick flies and pulling back
//! raises the nose, right stick looks, the triggers move a power lever that holds, and the bumpers are
//! the pedals. The triggers were switches there; here how far they are pulled is how fast the lever
//! moves.

use crate::flight::{Intent, throttle_rate};
use crate::help::Lean;
use crate::remote::{self, Boost};
use crate::taxi::Drive;
use crate::thumb::{SPEED_RANGE, SPEED_START, SPEED_STEP, Thumb};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::math::{approach, sq};
use guns_core::units::{KT, deg};
use guns_core::{Controls, Device, DeviceInput, Frame, JetFrame, button, key};

/// Something asked for once, by a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Pause,
    Restart,
    /// Another landing, after one.
    Again,
    ChangeView,
    ChangeHandling,
    Gear,
    /// Off the runway, after a landing. A gear lever does this as well.
    ToTheRamp,
    Card,
    Timing,
    /// The one button of a jet that is being started.
    Press,
    /// Nearer to the leader, and further from him.
    Closer,
    Looser,
    /// Under the leader to his other side.
    CrossUnder,
}

/// Where the player is looking, from straight ahead: right and up, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub right: f64,
    pub up: f64,
}

const LOOK_RIGHT: f64 = 165.0;
const LOOK_UP: f64 = 88.0;

impl Look {
    /// Swing with the stick; swing back, faster, when it is let go.
    pub(crate) fn turn(&mut self, (x, y): (f64, f64), dt: f64) {
        if x == 0.0 && y == 0.0 {
            self.right = approach(self.right, 0.0, deg(540.0) * dt);
            self.up = approach(self.up, 0.0, deg(420.0) * dt);
        } else {
            self.right = (self.right + 2.15 * x * dt).clamp(-deg(LOOK_RIGHT), deg(LOOK_RIGHT));
            self.up = (self.up + 1.7 * y * dt).clamp(-deg(LOOK_UP), deg(LOOK_UP));
        }
    }
}

/// Reads the controls while the jet is flying, once for each picture.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    pub look: Look,
    device: Device,
    /// 0 idle, 1 dry, 2 full afterburner.
    throttle: f64,
    power: Lever,
    /// The nose wheel follows the line on the ground.
    pub help: bool,
    /// The jet looks after the power near the runway, and a thumb on glass says where to go.
    pub easy: bool,
    /// How far a held key has got to, right and back, -1..1.
    keyed: [f64; 2],
    /// The lever has come up against the stop before the burners.
    stopped: bool,
    /// Seconds that it goes on resting in the notch just short of all the way back.
    resting: f64,
    /// A thumb has asked to take off.
    go: bool,
    /// Power, or brakes when less than nothing, on the ground.
    foot: f64,
    /// Speed the jet holds for a thumb.
    speed: f64,
    /// How long a finger has been on faster or slower.
    pushed: f64,
    /// The remote's two buttons as power, and whether a tap of them is a little: see remote.rs.
    pub boost: Boost,
    pub little: bool,
    /// The middle was held where it means going round again.
    pub around: bool,
    /// And that it has been held at all, where a tap is a little.
    pub holds: bool,
    /// The jet has stopped, and stays until it is told to go.
    stopped_here: bool,
    /// The phone itself is the stick: see tilt.rs.
    pub tilted: bool,
    /// Where a finger has the lever at the edge of the glass, 0..1, while it has it.
    pub slider: Option<f64>,
}

/// What helped hands ask for.
#[derive(Clone, Debug)]
pub struct Eased {
    pub intent: Intent,
    /// The pilot looks round at whoever is watching.
    pub look: bool,
    pub orders: Vec<Order>,
}

/// Who has the power while landing. Off the approach and off the ground it is always the player.
#[derive(Clone, Copy, Debug, Default)]
struct Lever {
    /// The jet holds the approach speed by itself, and slows down on the ground.
    free: bool,
    /// Seconds since the player last moved it.
    rested: f64,
}

/// On the approach the jet takes the power when it has been left alone this long.
const POWER_FREE: f64 = 1.5;

/// Seconds for a held key to bring the stick to where a key takes it: across, and back or forward. A key let go
/// is a stick let go.
const KEY_ACROSS: f64 = 0.33;
const KEY_BACK: f64 = 0.60;
const KEY_GONE: f64 = 0.02;
/// How much of that comes at once, so that a tap is felt.
const KEY_AT_ONCE: f64 = 0.25;
/// Where a key takes the stick: a useful roll of about a hundred degrees a second and not two hundred, and
/// most of a pull.
const KEY_MOST: (f64, f64) = (0.50, 0.72);
/// How far one tap on + or - moves the lever, 0..2, and seconds before a finger that stays goes on moving it.
const TAP: f64 = 0.10;
const STAYS: f64 = 0.35;

/// Idle without the brake: the lever rests here for a moment on its way back, and a push from all the way back
/// comes here at once.
pub const SHORT: f64 = 0.03;
const RESTS: f64 = 0.25;

/// Lower than this the lever at the edge of the glass is right down, and this near the middle it is in the notch.
const IDLE: f64 = 0.06;
const NOTCH: f64 = 0.03;

/// How far a key moves the stick on the approach, for the nose and for the wings. A key is all or nothing,
/// and a full pull near the ground is far too much.
const GENTLE_KEYS: (f64, f64) = (0.28, 0.8);

impl Default for Hands {
    fn default() -> Self {
        Hands {
            look: Look::default(),
            device: Device::None,
            throttle: 0.8,
            power: Lever::default(),
            help: true,
            easy: false,
            keyed: [0.0; 2],
            stopped: false,
            resting: 0.0,
            go: false,
            foot: 0.0,
            speed: SPEED_START,
            pushed: 0.0,
            boost: Boost::default(),
            little: false,
            around: false,
            holds: false,
            stopped_here: true,
            tilted: false,
            slider: None,
        }
    }
}

impl Hands {
    /// For a flight that begins with the power somewhere else.
    pub fn holding(throttle: f64, help: bool, easy: bool) -> Hands {
        Hands { throttle, help, easy, ..Default::default() }
    }

    /// The intent until the next picture, and anything asked for by a press.
    pub fn fly(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        let jet = &frame.player;
        let device = Device::from_u32(input.device);
        if device != self.device {
            // Pick up where the last device left off, so that changing hands never jolts the engine.
            let easy = self.easy;
            let one_thumb = |d: Device| d == Device::Remote || d == Device::Touch && easy;
            if one_thumb(self.device) {
                self.throttle = jet.throttle;
            }
            if one_thumb(device) && self.device != Device::None {
                self.speed = jet.cas.clamp(SPEED_RANGE.0, SPEED_RANGE.1);
            }
            self.device = device;
        }
        if frame.taxi.on {
            return self.drive(input, frame, dt);
        }
        match device {
            Device::Remote => self.remote(input, frame, dt),
            Device::Pad => self.pad(input, frame, dt),
            Device::Touch if self.tilted => self.tilt(input, frame, dt),
            Device::Touch if self.easy => self.glass(input, frame, dt),
            Device::Touch => self.stick_on_glass(input, frame, dt),
            Device::None | Device::Keyboard => self.keyboard(input, frame, dt),
        }
    }

    /// The aircraft's own stick, whatever has been chosen and whatever is in the hand. On a remote the thumb is the
    /// stick, and the top and the bottom of the ring move the lever.
    pub fn stick(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        if Device::from_u32(input.device) == Device::Remote {
            self.device = Device::Remote;
            self.look.turn((0.0, 0.0), dt);
            let asks = self.boost.read(input, self.little, 0.0, frame.player.cas, SPEED_RANGE, dt);
            if self.boost.all() {
                // All of it without the burner, which none of these want.
                self.throttle = 1.0;
            } else if asks.power < 0.0 || self.boost.little && remote::middle(input) && asks.step == 0.0 {
                self.push_lever(if asks.power < 0.0 { -1.0 } else { 1.0 }, frame, dt);
            } else if asks.step != 0.0 {
                self.throttle = (self.throttle.min(1.0) + 0.06 * asks.step).clamp(SHORT, 1.0);
            }
            let [x, y] = input.left.map(|v| soften(f64::from(v)));
            let intent = Controls { pitch: -y, roll: x, throttle: self.throttle, ..Default::default() };
            return (Intent::Hands(intent), pressed(input.pressed, &[(button::MENU, Order::Pause)]));
        }
        let easy = std::mem::take(&mut self.easy);
        let out = self.fly(input, frame, dt);
        self.easy = easy;
        out
    }

    /// The same controls for somebody who would rather point than fly: see help.rs. The jet comes back to
    /// `speed` whenever the power is left alone.
    pub fn easy(&mut self, input: &DeviceInput, jet: &JetFrame, dt: f64, speed: f64) -> Eased {
        self.device = Device::from_u32(input.device);
        self.throttle = jet.throttle;
        let held = |b: u32| input.buttons & b != 0;
        let pair = |more: u32, less: u32| f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0));
        match self.device {
            Device::Remote => {
                self.look.turn((0.0, 0.0), dt);
                let asks = self.boost.read(input, self.little, speed, jet.cas, SPEED_RANGE, dt);
                (self.around, self.holds) = (asks.around, asks.holds);
                let [x, y] = input.left.map(|v| soften(f64::from(v)));
                // Less than half of the lever is a small step, for whoever counts it: see mission/rejoin.rs.
                let power = if asks.power != 0.0 { asks.power } else { 0.45 * asks.nudge };
                let lean = Lean { right: x, pull: -y, power, speed: asks.speed };
                Eased { intent: Intent::Lean(lean), look: false, orders: pressed(input.pressed, &[(button::MENU, Order::Pause)]) }
            }
            Device::Pad => {
                let (x, y) = round_dead_zone(input.left, 0.14);
                self.look.turn(round_dead_zone(input.right, 0.18), dt);
                let power = self.pushed_to(jet).unwrap_or(f64::from(input.triggers[1]) - f64::from(input.triggers[0]));
                let orders = [
                    (button::MENU, Order::Pause),
                    (button::R3, Order::ChangeView),
                    (button::DOWN, Order::Gear),
                    (button::RIGHT, Order::Timing),
                ];
                let lean = Lean { right: soften(x), pull: -soften(y), power, speed };
                Eased { intent: Intent::Lean(lean), look: held(button::A | button::Y), orders: pressed(input.pressed, &orders) }
            }
            Device::None | Device::Keyboard | Device::Touch => {
                self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
                let orders = [
                    (key::ESCAPE, Order::Pause),
                    (key::R, Order::Restart),
                    (key::C, Order::ChangeView),
                    (key::G, Order::Gear),
                    (key::P, Order::Timing),
                    (key::H, Order::Card),
                ];
                let lean = Lean { right: pair(key::RIGHT, key::LEFT), pull: pair(key::DOWN, key::UP), power: pair(key::W, key::S), speed };
                Eased { intent: Intent::Lean(lean), look: input.keys & (key::SPACE | key::ENTER) != 0, orders: pressed(input.keys_pressed, &orders) }
            }
        }
    }

    /// How much of what these hands can ask for near the ground a pull is, -1..1.
    pub fn whole_pull(&self, pitch: f64) -> f64 {
        if matches!(self.device, Device::Keyboard | Device::None) { (pitch / (KEY_MOST.1 * GENTLE_KEYS.0)).clamp(-1.0, 1.0) } else { pitch }
    }

    /// Somebody else has moved the lever, and leaves it here.
    pub fn leave_lever(&mut self, throttle: f64) {
        self.throttle = throttle;
    }

    /// Which way the lever is being pushed.
    pub fn pushes(input: &DeviceInput) -> f64 {
        let key = |k: u32| f64::from(u8::from(input.keys & k != 0));
        f64::from(input.triggers[1] - input.triggers[0]) + key(key::W) - key(key::S)
    }

    /// Somebody else has been flying: start again from where the jet is going.
    pub fn let_go(&mut self) {
        self.keyed = [0.0; 2];
    }

    /// Whether the pilot is asked to look round while the player flies unhelped.
    pub fn wants_look(input: &DeviceInput) -> bool {
        input.keys & key::ENTER != 0 || Device::from_u32(input.device) == Device::Pad && input.buttons & (button::A | button::Y) != 0
    }

    /// On the ground, where forward is go, back is brake and the rest is steering, whatever is in the hand.
    fn drive(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        let device = Device::from_u32(input.device);
        let held = |b: u32| f64::from(u8::from(input.buttons & b != 0));
        let key = |k: u32| f64::from(u8::from(input.keys & k != 0));
        let (push, steer) = match device {
            Device::Pad => {
                self.look.turn(round_dead_zone(input.right, 0.18), dt);
                let (x, _) = round_dead_zone(input.left, 0.14);
                (f64::from(input.triggers[1]) - f64::from(input.triggers[0]), soften(x) + held(button::RB) - held(button::LB))
            }
            Device::Touch if self.tilted => {
                self.look.turn(round_dead_zone(input.right, 0.1), dt);
                self.slide_lever();
                // Pulled right down it is the brakes.
                let go = self.throttle * 0.5;
                (if go < IDLE { -0.6 } else { go }, soften(f64::from(input.left[0])))
            }
            Device::Touch => {
                self.look.turn((0.0, 0.0), dt);
                (f64::from(input.left[1]), soften(f64::from(input.left[0])))
            }
            Device::Remote => {
                self.look.turn((0.0, 0.0), dt);
                let fast = frame.player.vel.length();
                if remote::slows(input) {
                    self.stopped_here |= fast < 0.3;
                } else if input.pressed & button::CLICK != 0 {
                    self.stopped_here = false;
                }
                // It rolls by itself at a speed for a taxiway, and slower round a corner.
                let likes = TAXIES * (1.0 - 0.5 * f64::from(input.left[0].abs()));
                let push = if remote::slows(input) { -0.8 } else if self.stopped_here { 0.0 } else { (0.35 * (likes - fast)).clamp(-0.3, 0.6) };
                (push, soften(f64::from(input.left[0])))
            }
            Device::None | Device::Keyboard => {
                self.look.turn((key(key::L) - key(key::J), key(key::I) - key(key::K)), dt);
                // A key is all or nothing and a foot on the brake is not, so it comes on over a second.
                let wanted = key(key::W) + key(key::UP) - key(key::S) - key(key::DOWN) - key(key::SPACE);
                (wanted.clamp(-1.0, 1.0) * 0.8, key(key::RIGHT) + key(key::D) - key(key::LEFT) - key(key::A))
            }
        };
        let quick = if matches!(device, Device::None | Device::Keyboard) { 1.1 } else { 6.0 };
        // Letting go is always at once.
        let toward = if push.abs() < self.foot.abs() || push * self.foot < 0.0 { 8.0 } else { quick };
        self.foot = approach(self.foot, push, toward * dt);
        let drive = Drive { go: self.foot.max(0.0), brake: (-self.foot).max(0.0), steer: steer.clamp(-1.0, 1.0), help: self.help };
        let starting = !matches!(frame.start.step, StartStep::None | StartStep::Running);
        let mut orders = match device {
            Device::Keyboard | Device::None => pressed(
                input.keys_pressed,
                &[(key::ESCAPE, Order::Pause), (key::C, Order::ChangeView), (key::R, Order::Restart), (key::H, Order::Card)],
            ),
            Device::Remote => pressed(input.pressed, &[(button::MENU, Order::Pause)]),
            Device::Touch => pressed(input.pressed, &[(button::PLAY_PAUSE, Order::ChangeView), (button::MENU, Order::Pause)]),
            _ => pressed(input.pressed, &[(button::R3, Order::ChangeView), (button::MENU, Order::Pause)]),
        };
        // On a phone it is the one on the glass, which says it is down for as long as it is.
        let plus = device == Device::Touch && input.triggers[1] > 0.5;
        let tapped = plus && !self.go;
        self.go = plus;
        let a = if device == Device::Touch && !self.tilted { 0 } else { button::A };
        let button = tapped || input.pressed & (a | button::CLICK) != 0 || input.keys_pressed & (key::ENTER | key::SPACE) != 0;
        if starting && button {
            orders.push(Order::Press);
        }
        // Tilted, there is no + to start with and a tap does it. Any other tap is the menu, as in the air.
        if device == Device::Touch && input.pressed & button::A != 0 && !(starting && self.tilted) {
            orders.push(Order::Pause);
        }
        (Intent::Drive(drive), orders)
    }

    fn pad(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        let held = |b: u32| input.buttons & b != 0;
        let (x, y) = round_dead_zone(input.left, 0.14);
        self.look.turn(round_dead_zone(input.right, 0.18), dt);
        self.push_lever(input.triggers[1] as f64 - input.triggers[0] as f64, frame, dt);
        let intent = Controls {
            pitch: -soften(y),
            roll: soften(x),
            yaw: held(button::RB) as i32 as f64 - held(button::LB) as i32 as f64,
            throttle: self.throttle,
            power_free: self.power.free,
            unhelped: !self.help,
            override_limit: held(button::X),
            ..Default::default()
        };
        let orders = [
            (button::MENU, Order::Pause),
            (button::A, Order::Again),
            (button::R3, Order::ChangeView),
            (button::UP, Order::CrossUnder),
            (button::DOWN, Order::Gear),
            (button::RIGHT, Order::Timing),
        ];
        (Intent::Hands(intent), pressed(input.pressed, &orders))
    }

    fn keyboard(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
        self.push_lever(pair(key::W, key::S), frame, dt);
        let (nose, wings) = if frame.approach.active { GENTLE_KEYS } else { (1.0, 1.0) };
        let wanted = [pair(key::RIGHT, key::LEFT), pair(key::DOWN, key::UP)];
        for ((now, wanted), all) in self.keyed.iter_mut().zip(wanted).zip([KEY_ACROSS, KEY_BACK]) {
            // Let go or turned about, the stick is in the middle at once.
            let there = if wanted * *now < 0.0 { 0.0 } else { wanted };
            *now = approach(*now, there, dt / if there == 0.0 { KEY_GONE } else { all });
        }
        let [across, back] = self.keyed.map(|k| if k == 0.0 { 0.0 } else { k.signum() * (KEY_AT_ONCE + (1.0 - KEY_AT_ONCE) * k.abs()) });
        let intent = Controls {
            pitch: nose * KEY_MOST.1 * back,
            roll: wings * KEY_MOST.0 * across,
            yaw: pair(key::D, key::A),
            throttle: self.throttle,
            power_free: self.power.free,
            unhelped: !self.help,
            override_limit: input.keys & key::SPACE != 0,
            ..Default::default()
        };
        let orders = [
            (key::ESCAPE, Order::Pause),
            (key::R, Order::Restart),
            (key::ENTER, Order::Again),
            (key::C, Order::ChangeView),
            (key::G, Order::Gear),
            (key::P, Order::Timing),
            (key::H, Order::Card),
            (key::X, Order::CrossUnder),
        ];
        (Intent::Hands(intent), pressed(input.keys_pressed, &orders))
    }

    fn remote(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        self.look.turn((0.0, 0.0), dt);
        // Round the circuit each leg has a speed of its own, and he changes that by a little.
        let leg = !matches!(frame.approach.leg, Leg::None | Leg::Away);
        let offered = if leg { frame.approach.speed } else { self.speed };
        // A wing holds the jet up at a little less than it is asked to land at, and at no less than that.
        let range = if leg { (offered - 10.0 * KT, offered + 30.0 * KT) } else { SPEED_RANGE };
        let asks = self.boost.read(input, self.little, offered, frame.player.cas, range, dt);
        self.around = asks.around;
        if frame.player.on_ground {
            // That was for the take-off, and is over when it flies.
            self.boost = Boost::default();
        }
        let speed = if asks.power < 0.0 { range.0 } else { asks.speed };
        self.go = if frame.player.on_ground { self.goes(frame, asks.step as i32) } else { asks.around };
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
        let intent = Thumb { touching: input.left != [0.0; 2], x, y, speed, go: self.go, lifts: true, faster: if leg && self.boost.little { speed - offered } else { 0.0 } };
        let mut orders = pressed(input.pressed, &[(button::MENU, Order::Pause), (button::CLICK, Order::Again)]);
        if frame.approach.grade.is_some() && input.pressed & button::PLAY_PAUSE != 0 {
            // It has landed, and there is nothing left to slow.
            orders.push(Order::ToTheRamp);
        }
        (Intent::Thumb(intent), orders)
    }

    /// What faster and slower mean to a thumb near the runway: take off, or not after all; and on the way down
    /// to land, go round again.
    fn goes(&self, frame: &Frame, steps: i32) -> bool {
        if frame.player.on_ground {
            self.go && steps >= 0 || steps > 0
        } else {
            frame.approach.leg == Leg::Final && steps > 0
        }
    }

    /// A thumb on a phone flies the remote's law. The shell measures the slide in points, so that it is as
    /// long on every phone. Up is climb, because this thumb is on the picture and not beside it.
    fn glass(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        self.look.turn(round_dead_zone(input.right, 0.1), dt);
        let push = f64::from(input.triggers[1] - input.triggers[0]);
        self.go = self.goes(frame, push as i32);
        if push == 0.0 {
            self.pushed = 0.0;
        } else if frame.player.on_ground || frame.approach.leg != Leg::None {
            // On the runway and round the circuit the jet knows its speeds. The press means something else.
            self.pushed += dt;
        } else {
            // A tap is one step, as on the remote. A finger that stays goes on changing it.
            let by = if self.pushed == 0.0 {
                SPEED_STEP
            } else if self.pushed > 0.4 {
                3.0 * SPEED_STEP * dt
            } else {
                0.0
            };
            self.speed = (self.speed + push * by).clamp(SPEED_RANGE.0, SPEED_RANGE.1);
            self.pushed += dt;
        }
        let [x, y] = input.left.map(f64::from);
        let intent = Thumb { touching: input.touching != 0, x: soften(x), y: -soften(y), speed: self.speed, go: self.go, lifts: false, faster: 0.0 };
        let orders = [(button::A | button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)];
        (Intent::Thumb(intent), pressed(input.pressed, &orders))
    }

    /// A thumb on a phone is the stick: across is how fast it rolls, down the glass is back, and lifting lets go.
    /// The two round buttons move the lever, which stays where it is put.
    fn stick_on_glass(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        self.look.turn(round_dead_zone(input.right, 0.1), dt);
        let push = f64::from(input.triggers[1] - input.triggers[0]);
        let tap = push != 0.0 && self.pushed == 0.0;
        self.pushed = if push == 0.0 { 0.0 } else { self.pushed + dt };
        self.push_lever(if self.pushed > STAYS { push } else { 0.0 }, frame, dt);
        if tap {
            let to = (self.throttle + TAP * push).clamp(0.0, 2.0);
            self.throttle = if self.throttle > SHORT && to < SHORT { SHORT } else if to < SHORT { 0.0 } else if self.throttle < 1.0 { to.min(1.0) } else { to };
        }
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
        let intent = Controls { pitch: -y, roll: x, throttle: self.throttle, power_free: self.power.free, wheels_free: true, unhelped: !self.help, ..Default::default() };
        let orders = [(button::A | button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)];
        (Intent::Hands(intent), pressed(input.pressed, &orders))
    }

    /// The phone is the stick, and the lever is at the edge of the glass, where it stays as it was put. Any thumb
    /// elsewhere looks round.
    fn tilt(&mut self, input: &DeviceInput, frame: &Frame, dt: f64) -> (Intent, Vec<Order>) {
        self.look.turn(round_dead_zone(input.right, 0.1), dt);
        let jet = &frame.player;
        let orders = [
            (button::A | button::MENU, Order::Pause),
            (button::PLAY_PAUSE, Order::ChangeView),
            (button::DOWN, Order::Gear),
        ];
        let orders = pressed(input.pressed, &orders);
        let [x, y] = input.left.map(|v| soften(f64::from(v)));
        if self.easy && !jet.on_ground && jet.surfaces.gear == 0.0 && frame.approach.leg == Leg::None {
            let power = self.pushed_to(jet).unwrap_or(0.0);
            self.throttle = jet.throttle;
            if power != 0.0 {
                // Whatever speed there is when the lever is let go is the speed that stays.
                self.speed = jet.cas.clamp(SPEED_RANGE.0, SPEED_RANGE.1);
            }
            return (Intent::Lean(Lean { right: x, pull: -y, power, speed: self.speed }), orders);
        }
        self.push_lever(0.0, frame, dt);
        self.slide_lever();
        let intent = Controls { pitch: -y, roll: x, throttle: self.throttle, power_free: self.power.free, wheels_free: true, unhelped: !self.help, ..Default::default() };
        (Intent::Hands(intent), orders)
    }

    fn slide_lever(&mut self) {
        let Some(at) = self.slider else { return };
        // There is a notch at dry power, half way.
        self.throttle = if (at - 0.5).abs() < NOTCH { 1.0 } else if at < IDLE { 0.0 } else { 2.0 * at };
        self.power = Lever::default();
    }

    /// For hands that hold a speed and not a lever: which way the finger on it wants the power to go.
    fn pushed_to(&self, jet: &JetFrame) -> Option<f64> {
        self.slider.filter(|_| self.tilted).map(|at| (4.0 * (at - 0.5 * jet.throttle)).clamp(-1.0, 1.0))
    }

    /// Where the lever is, 0..1, for whoever draws it.
    pub fn lever(&self, jet: &JetFrame) -> f64 {
        self.slider.unwrap_or(0.5 * if self.power.free { jet.throttle } else { self.throttle })
    }

    fn push_lever(&mut self, by: f64, frame: &Frame, dt: f64) {
        let jet = &frame.player;
        self.power.rested = if by == 0.0 { self.power.rested + dt } else { 0.0 };
        // The parts of the circuit with a speed of their own to fly.
        let has_speed =
            matches!(frame.approach.leg, Leg::Home | Leg::Initial | Leg::Break | Leg::Downwind | Leg::Base | Leg::Final);
        let has_speed = has_speed || beside(frame);
        if !self.easy || !has_speed && !jet.on_ground {
            self.power.free = false;
        } else if by != 0.0 {
            if self.power.free {
                // Start from where the jet had it.
                self.throttle = jet.throttle;
            }
            self.power.free = false;
        } else if has_speed && self.power.rested > POWER_FREE {
            // Not on the ground: a lever pushed there is for taking off, and stays.
            self.power.free = true;
        }
        let was = self.throttle;
        let to = (self.throttle + by * throttle_rate(jet.cas, self.throttle) * dt).clamp(0.0, 2.0);
        // There is a stop before the burners. The lever goes past it on another push.
        self.stopped = by > 0.0 && (self.stopped || self.throttle < 1.0 && to >= 1.0);
        self.throttle = if self.stopped { to.min(1.0) } else { to };
        // And a notch before the brake, which holding on goes through.
        if by < 0.0 && self.throttle < SHORT {
            self.resting = if was > SHORT { RESTS } else { self.resting - dt };
            self.throttle = if self.resting > 0.0 { SHORT } else { 0.0 };
        } else if by > 0.0 {
            self.throttle = self.throttle.max(SHORT);
        }
        if by >= 0.0 {
            self.resting = 0.0;
        }
    }
}

/// How fast a jet rolls by itself on the ground, m/s: fifteen knots.
const TAXIES: f64 = 7.7;

/// Near enough to a leader that the speed to fly is his.
fn beside(frame: &Frame) -> bool {
    // On the runway and round the circuit the same press means something else.
    !frame.player.on_ground && frame.approach.leg == Leg::None && matches!(frame.wing.phase, WingPhase::Closing | WingPhase::Settled | WingPhase::Overshot)
}

pub(crate) fn pressed(bits: u32, orders: &[(u32, Order)]) -> Vec<Order> {
    orders.iter().filter(|(b, _)| bits & b != 0).map(|(_, o)| *o).collect()
}

/// Nothing inside the dead zone, and the rest of the travel stretched back to full.
pub(crate) fn round_dead_zone(stick: [f32; 2], dead: f64) -> (f64, f64) {
    let (x, y) = (stick[0] as f64, stick[1] as f64);
    let length = (sq(x) + sq(y)).sqrt();
    if length <= dead {
        return (0.0, 0.0);
    }
    let scale = (length.min(1.0) - dead) / (1.0 - dead) / length;
    (x * scale, y * scale)
}

/// Finer near the middle, full travel unchanged.
pub(crate) fn soften(x: f64) -> f64 {
    0.65 * x + 0.35 * x * x * x
}

/// Cleans up presses before anything reads them. A button held through a change of screen waits until
/// it has been let go, so that the press that chose "resume" does not also do something in the air. And
/// tvOS can report one press of Back by two routes: two within a quarter of a second are one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate {
    buttons: u32,
    keys: u32,
    since_back: Option<f64>,
}

impl Gate {
    pub fn pass(&mut self, input: &DeviceInput, dt: f64) -> DeviceInput {
        self.buttons &= input.buttons;
        self.keys &= input.keys;
        let mut out = DeviceInput {
            buttons: input.buttons & !self.buttons,
            pressed: input.pressed & !self.buttons,
            keys: input.keys & !self.keys,
            keys_pressed: input.keys_pressed & !self.keys,
            ..*input
        };
        self.since_back = self.since_back.map(|t| t + dt).filter(|t| *t < 0.25);
        if out.pressed & button::MENU != 0 {
            if self.since_back.is_some() {
                out.pressed &= !button::MENU;
            } else {
                self.since_back = Some(0.0);
            }
        }
        out
    }

    /// The screen changed while these were down.
    pub fn close(&mut self, input: &DeviceInput) {
        (self.buttons, self.keys) = (input.buttons, input.keys);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    fn controls(hands: &mut Hands, input: DeviceInput) -> Controls {
        match fly(hands, input, &flying()) {
            Intent::Hands(c) => c,
            other => panic!("{other:?}"),
        }
    }
    fn flying() -> Frame {
        Frame { player: JetFrame { cas: 200.0, ..Default::default() }, ..Default::default() }
    }
    fn fly(hands: &mut Hands, input: DeviceInput, frame: &Frame) -> Intent {
        hands.fly(&input, frame, FRAME).0
    }
    fn pad() -> DeviceInput {
        DeviceInput { device: Device::Pad as u32, ..Default::default() }
    }

    #[test]
    fn pulling_back_raises_the_nose_on_every_device() {
        let mut hands = Hands::default();
        assert_eq!(controls(&mut hands, DeviceInput { left: [0.0, -1.0], ..pad() }).pitch, 1.0);
        let keys = DeviceInput { device: Device::Keyboard as u32, keys: key::DOWN, ..Default::default() };
        // A key brings it back over a moment, and lets go at once.
        let first = controls(&mut hands, keys).pitch;
        (0..60).for_each(|_| _ = controls(&mut hands, keys));
        assert!(first > 0.1 && controls(&mut hands, keys).pitch > 1.5 * first);
        (0..3).for_each(|_| _ = controls(&mut hands, DeviceInput { keys: 0, ..keys }));
        assert_eq!(controls(&mut hands, DeviceInput { keys: 0, ..keys }).pitch, 0.0);
    }

    #[test]
    fn the_lever_stops_before_the_burners_until_it_is_pushed_again() {
        let mut hands = Hands::default();
        let push = |hands: &mut Hands, n: u32, by: f32| (0..n).map(|_| controls(hands, DeviceInput { triggers: [0.0, by], ..pad() }).throttle).last().unwrap();
        assert_eq!(push(&mut hands, 200, 1.0), 1.0);
        push(&mut hands, 1, 0.0);
        assert!(push(&mut hands, 200, 1.0) > 1.5);
        assert!(push(&mut hands, 200, 0.0) > 1.5);
    }

    #[test]
    fn half_a_trigger_moves_the_lever_half_as_fast() {
        let moved = |trigger: f32| {
            let mut hands = Hands::default();
            let before = controls(&mut hands, pad()).throttle;
            controls(&mut hands, DeviceInput { triggers: [0.0, trigger], ..pad() }).throttle - before
        };
        assert!(moved(1.0) > 0.005 && (moved(0.5) / moved(1.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_jet_takes_the_power_on_the_approach_and_gives_it_back_at_a_touch() {
        let mut hands = Hands { easy: true, ..Default::default() };
        let mut free =
            |frame: &Frame, trigger: f32| match fly(&mut hands, DeviceInput { triggers: [0.0, trigger], ..pad() }, frame) {
                Intent::Hands(c) => (c.power_free, c.throttle),
                other => panic!("{other:?}"),
            };
        let mut frame = flying();
        frame.player.throttle = 0.3;
        frame.approach.leg = Leg::Final;
        assert!(!free(&frame, 0.5).0);
        (0..100).for_each(|_| _ = free(&frame, 0.0));
        assert!(free(&frame, 0.0).0);
        // A touch takes over from where the jet had it, not from where the player left it.
        let (is_free, throttle) = free(&frame, 0.5);
        assert!(!is_free && (throttle - 0.3).abs() < 0.05, "{throttle}");
        (0..100).for_each(|_| _ = free(&frame, 0.0));
        // Down, it stays with the jet until the player pushes to leave, and then with the player.
        (frame.approach.leg, frame.player.on_ground) = (Leg::RollOut, true);
        assert!(free(&frame, 0.0).0);
        free(&frame, 1.0);
        (0..200).for_each(|_| assert!(!free(&frame, 0.0).0));
    }

    #[test]
    fn faster_takes_off_and_goes_round_again_and_slower_thinks_better_of_it() {
        for (device, faster, slower) in [
            (
                Device::Touch,
                DeviceInput { triggers: [0.0, 1.0], ..Default::default() },
                DeviceInput { triggers: [1.0, 0.0], ..Default::default() },
            ),
            (
                Device::Remote,
                DeviceInput { pressed: button::CLICK, ..Default::default() },
                DeviceInput { pressed: button::PLAY_PAUSE, ..Default::default() },
            ),
        ] {
            let mut hands = Hands { easy: true, ..Default::default() };
            hands.little = device == Device::Remote;
            let mut go = |input: DeviceInput, frame: &Frame| match fly(
                &mut hands,
                DeviceInput { device: device as u32, ..input },
                frame,
            ) {
                Intent::Thumb(t) => t.go,
                other => panic!("{other:?}"),
            };
            let (mut frame, rest) = (flying(), DeviceInput::default());
            assert!(!go(faster, &frame), "in the open air it is only speed");
            (frame.approach.leg, frame.player.on_ground) = (Leg::LineUp, true);
            assert!(!go(rest, &frame) && go(faster, &frame) && go(rest, &frame) && !go(slower, &frame) && !go(rest, &frame));
            (frame.approach.leg, frame.player.on_ground) = (Leg::Final, false);
            assert!(!go(rest, &frame));
            if device == Device::Remote {
                // There a tap is five knots, and going round is holding on.
                assert!(!go(faster, &frame));
                assert!((0..60).any(|_| go(DeviceInput { buttons: button::CLICK, ..rest }, &frame)) && !go(rest, &frame));
            } else {
                assert!(go(faster, &frame) && !go(rest, &frame));
            }
        }
    }

    #[test]
    fn on_the_ground_a_tilted_phone_steers_and_its_lever_goes_and_brakes() {
        let mut frame = Frame::default();
        frame.taxi.on = true;
        let mut hands = Hands { tilted: true, ..Hands::holding(0.0, true, false) };
        let mut drive = |lever: Option<f64>, left: [f32; 2], frame: &Frame, pressed: u32| {
            hands.slider = lever;
            let input = DeviceInput { device: Device::Touch as u32, left, pressed, ..Default::default() };
            let mut last = None;
            for i in 0..60 {
                let (intent, orders) = hands.fly(&DeviceInput { pressed: if i == 0 { pressed } else { 0 }, ..input }, frame, FRAME);
                last = Some((intent, if i == 0 { orders } else { last.map_or(vec![], |(_, o)| o) }));
            }
            match last {
                Some((Intent::Drive(d), orders)) => (d, orders),
                other => panic!("{other:?}"),
            }
        };
        assert!(drive(None, [0.0; 2], &frame, 0).0.brake > 0.5, "right down it brakes");
        let (d, _) = drive(Some(0.4), [0.5, 0.0], &frame, 0);
        assert!(d.go > 0.3 && d.brake == 0.0 && d.steer > 0.3, "{d:?}");
        assert!(drive(None, [0.0; 2], &frame, 0).0.go > 0.3, "and it stays");
        assert_eq!(drive(None, [0.0; 2], &frame, button::A).1, [Order::Pause]);
        frame.start.step = StartStep::Cold;
        assert_eq!(drive(None, [0.0; 2], &frame, button::A).1, [Order::Press]);
    }

    #[test]
    fn a_resting_stick_does_nothing() {
        let c = controls(&mut Hands::default(), DeviceInput { left: [0.1, -0.09], ..pad() });
        assert_eq!((c.pitch, c.roll), (0.0, 0.0));
    }

    #[test]
    fn faster_is_one_step_then_a_run_and_a_tap_is_the_menu() {
        let mut hands = Hands { easy: true, ..Default::default() };
        let mut fly =
            |input: DeviceInput| hands.fly(&DeviceInput { device: Device::Touch as u32, ..input }, &flying(), FRAME);
        let speed = |intent: Intent| if let Intent::Thumb(t) = intent { t.speed } else { panic!("{intent:?}") };
        let faster = DeviceInput { triggers: [0.0, 1.0], ..Default::default() };
        (0..10).for_each(|_| assert_eq!(speed(fly(faster).0), SPEED_START + SPEED_STEP));
        (0..60).for_each(|_| drop(fly(faster)));
        assert!(speed(fly(faster).0) > SPEED_START + 2.0 * SPEED_STEP);
        assert_eq!(fly(DeviceInput { pressed: button::A, ..Default::default() }).1, [Order::Pause]);
    }

    #[test]
    fn a_button_held_through_a_change_of_screen_waits_to_be_let_go() {
        let mut gate = Gate::default();
        let held = DeviceInput { buttons: button::X, ..pad() };
        gate.close(&held);
        assert_eq!(gate.pass(&held, FRAME).buttons, 0);
        gate.pass(&pad(), FRAME);
        assert_eq!(gate.pass(&held, FRAME).buttons, button::X);
    }

    #[test]
    fn back_heard_twice_counts_once() {
        let mut gate = Gate::default();
        let back = DeviceInput { pressed: button::MENU, ..pad() };
        assert_eq!(gate.pass(&back, FRAME).pressed, button::MENU);
        assert_eq!(gate.pass(&back, FRAME).pressed, 0);
        (0..20).for_each(|_| assert_eq!(gate.pass(&pad(), FRAME).pressed, 0));
        assert_eq!(gate.pass(&back, FRAME).pressed, button::MENU);
    }

    #[test]
    fn looking_springs_back() {
        let mut hands = Hands::default();
        for _ in 0..200 {
            controls(&mut hands, DeviceInput { right: [1.0, 1.0], ..pad() });
        }
        assert!((hands.look.right - deg(165.0)).abs() < 1e-9 && (hands.look.up - deg(88.0)).abs() < 1e-9);
        for _ in 0..20 {
            controls(&mut hands, pad());
        }
        assert_eq!(hands.look, Look::default());
    }
}
