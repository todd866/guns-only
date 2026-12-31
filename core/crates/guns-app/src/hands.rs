//! What the controls mean. A shell reports positions and presses; this decides what they do.
//!
//! The helicopter and the small aeroplane read a controller through [`Pad`]: left thumb on the stick, right thumb up and down
//! on the lever, and the triggers on the rudder (or wheel brakes in the helicopter, whose pedals are the right thumb across).
//! The F-22 keeps its own layout in [`Hands`]: right stick looks round, right trigger adds power (up into afterburner), left
//! trigger reduces power and then puts out the speed brake, RB fires the gun in open air and dogfights, and the jet sorts out
//! its own rudder. The Swift trainer keeps rudder on LB / RB.
//!
//! | On the controller | Helicopter | Small aeroplane | Jet (F-22) |
//! | --- | --- | --- | --- |
//! | Left stick | cyclic | elevator and aileron | roll, and pull or push |
//! | Right stick, up and down | collective, which stays where it is put | throttle, which stays where it is put | look round |
//! | Right stick, across | the pedals. Let go, and it springs back to where it was trimmed | nothing | look round |
//! | Left trigger | wheel brakes | rudder, with the right one | less power, then speed brake |
//! | Right trigger | nothing | rudder, with the left one | more power (into afterburner) |
//! | Both triggers | nothing | toe brakes | nothing |
//! | Left bumper | a tap trims: where the cyclic and the pedals are becomes their middle | held, the right stick looks round | speed brake in dogfight (left rudder in trainer) |
//! | Right bumper | held, the right stick looks round, and the lever and the pedals stay where they are | flaps down a notch | the gun in open air / dogfight (right rudder in trainer) |
//! | A | nothing | nothing | padlock view (tap to lock / let go); land again after landing |
//! | Y | a look at the boat or the landing spot | a look at the bar | look at photographer |
//! | X | nothing | flaps up a notch | held: past the limiter |
//! | D-pad, up and down | the hook | pitch trim (up: nose down, down: nose up) | up: cross under; down: gear |
//! | D-pad, left and right | left: stabilisation on or off | rudder trim | right: timing display |
//! | R3 | the outside view | the outside view | the outside view |
//!
//! A trigger that a controller can only report as on or off is brought in and let out over half a second, so that a rudder can
//! be held part of the way. The two ways of the helicopter's right stick each have a dead band of their own, so that a clean pull
//! on the collective turns nothing and a clean push across moves no lever.
//!
//! Keys spring back for everything but the helicopter, whose cyclic stays where it is put: see `helo_hands`.

use crate::flight::{Intent, throttle_rate};
use crate::help::Lean;
use crate::remote::{self, Boost};
use crate::taxi::Drive;
use crate::thumb::{SPEED_RANGE, SPEED_START, SPEED_STEP, Thumb};
use guns_core::frame::{Leg, StartStep, WingPhase};
use guns_core::math::{approach, lerp, smoothstep, sq};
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

/// A controller as everything that flies reads it. Keep one: it remembers the triggers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pad {
    /// Where each trigger has got to, 0..1.
    trigger: [f64; 2],
    /// A trigger that jumped from rest to all the way at once is only on or off, and is being brought in.
    ramped: [bool; 2],
    /// In the helicopter: the right bumper was let go with the stick off its middle, and nothing moves until it is back.
    waiting: bool,
}

/// What a controller is doing, once for each picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Held {
    /// The left stick: to the right and forward, -1..1.
    pub across: f64,
    pub ahead: f64,
    /// The right stick, up and down: the lever, -1..1. Nothing while a bumper has the stick looking round.
    pub lever: f64,
    /// The right stick across in the helicopter: the pedals, -1..1. Nowhere else.
    pub yaw: f64,
    /// The right trigger less the left: the rudder, -1..1, in everything but the helicopter.
    pub pedals: f64,
    /// Left and right triggers, 0..1, ramped if on/off: for differential toe brakes when both are held.
    pub triggers: [f64; 2],
    /// The wheel brakes, 0..1: both triggers together, and in the helicopter the left one alone.
    pub brakes: f64,
    /// The right stick while a bumper has it looking round: to the right and up, -1..1.
    pub look: (f64, f64),
    /// Buttons held now, and pressed since the last picture.
    pub held: u32,
    pub pressed: u32,
}

/// Nothing inside this of a stick counts.
pub const DEAD: f64 = 0.14;
const LOOKING: f64 = 0.18;
/// How fast a trigger that is only on or off is brought in and let out: all the way in half a second.
const SQUEEZE: f64 = 2.0;

impl Pad {
    /// Where the right stick has to be for the lever to be pushed `by`, -1..1, for somebody who is not there. The right
    /// stick across is left alone: it is nothing, or looking round.
    pub fn lever(by: f64, across: f32) -> [f32; 2] {
        [across, placed(by) as f32]
    }

    /// How far to the side the right stick has to be for the pedals to be pushed `by`, -1..1: for somebody who is not there.
    pub fn pedals(by: f64) -> f32 {
        placed(by) as f32
    }

    /// Where the left stick has to be for the cyclic to be at `pitch`, pulled back, and `roll`, to the right, -1..1: for
    /// somebody who is not there and pushes a controller.
    pub fn cyclic(pitch: f64, roll: f64) -> [f32; 2] {
        stick(roll, -pitch, DEAD)
    }

    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Held {
        let (across, ahead) = round_dead_zone(input.left, DEAD);
        let looking = input.buttons & button::LB != 0;
        let (lever, look) = if looking { (0.0, round_dead_zone(input.right, LOOKING)) } else { (round_dead_zone(input.right, DEAD).1, (0.0, 0.0)) };
        let [left, right] = self.triggers(input.triggers, dt);
        Held {
            across: soften(across),
            ahead: soften(ahead),
            lever: soften(lever),
            yaw: 0.0,
            pedals: right - left,
            triggers: [left, right],
            brakes: left.min(right),
            look,
            held: input.buttons,
            pressed: input.pressed,
        }
    }

    /// The same for the helicopter, whose right thumb has the lever up and down and the pedals across. Each way has a dead band
    /// of its own, so that a pull on the collective meant as straight turns nothing. The right bumper held has the stick looking
    /// round, with the lever and the pedals where they were; let go with the stick off its middle, nothing moves until the stick
    /// has been back in the middle. The left trigger holds the wheel brakes, and the right one is free.
    pub fn helo(&mut self, input: &DeviceInput, dt: f64) -> Held {
        let (across, ahead) = round_dead_zone(input.left, DEAD);
        let [left, _] = self.triggers(input.triggers, dt);
        let mut held = Held { across: soften(across), ahead: soften(ahead), triggers: [left, 0.0], brakes: left, held: input.buttons, pressed: input.pressed, ..Default::default() };
        let home = input.right.iter().all(|v| f64::from(*v).abs() <= DEAD);
        if input.buttons & button::RB != 0 {
            held.look = round_dead_zone(input.right, LOOKING);
            self.waiting = !home;
            return held;
        }
        self.waiting &= !home;
        if !self.waiting {
            (held.lever, held.yaw) = (soften(axis(input.right[1])), soften(axis(input.right[0])));
        }
        held
    }

    /// The triggers as pedals. One that reports how far it is pulled is followed exactly. One that is only on or off is
    /// followed at a walk, so that it can be let go part of the way there.
    fn triggers(&mut self, raw: [f32; 2], dt: f64) -> [f64; 2] {
        let mut out = [0.0; 2];
        for i in 0..2 {
            let (now, was) = (f64::from(raw[i]), self.trigger[i]);
            if now > 0.9 && was < 0.1 {
                self.ramped[i] = true;
            }
            if now > 0.05 && now < 0.95 {
                self.ramped[i] = false;
            }
            self.trigger[i] = if self.ramped[i] { approach(was, if now > 0.5 { 1.0 } else { 0.0 }, SQUEEZE * dt) } else { now };
            self.ramped[i] &= self.trigger[i] > 0.0;
            out[i] = self.trigger[i];
        }
        out
    }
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
    pending_arrows: u32,
    /// Half-G steps eased off this keyboard pull only.
    eased_g: f64,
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

fn lever_command(at: f64) -> f64 {
    if (at - 0.5).abs() < NOTCH { 1.0 } else if at < IDLE { 0.0 } else { 2.0 * at }
}

// Only the dogfight lever has a separate brake stop. The lower
// quarter goes from brake to idle. Preserve the full burner travel.
const FIGHT_IDLE: f64 = 0.25;
const DRY_START: f64 = FIGHT_IDLE + NOTCH;
const DRY_END: f64 = 0.5 - NOTCH;

fn fight_command(at: f64) -> f64 {
    if at < FIGHT_IDLE * 0.5 { return 0.0; }
    if at <= DRY_START { return SHORT; }
    if at < DRY_END { return SHORT + (1.0-SHORT) * (at-DRY_START) / (DRY_END-DRY_START); }
    if at <= 0.5+NOTCH { 1.0 } else { 2.0*at }
}

fn fight_position(throttle: f64) -> f64 {
    if throttle <= 0.0 { return 0.0; }
    if throttle <= SHORT { return FIGHT_IDLE; }
    if throttle < 1.0 { return DRY_START + (throttle-SHORT) * (DRY_END-DRY_START) / (1.0-SHORT); }
    0.5*throttle
}

/// Touching the handle keeps its setting. Give the idle mark a full
/// thumb width even though the two bottom gaps are only 42 points.
pub fn lever_tap(from: f64, down: f64, height: f64) -> f64 {
    let handle = (1.0 - from) * height;
    if (down - handle).abs() <= 13.0 { return from; }
    if (down - (1.0-FIGHT_IDLE)*height).abs() <= 22.0 { return FIGHT_IDLE; }
    if (down - height).abs() <= 28.0 { return 0.0; }
    if (down - 0.5*height).abs() <= 24.0 { return 0.5; }
    if down.abs() <= 31.0 { return 1.0; }
    from
}

/// The command under the thumb. The speed brake takes time to move.
pub fn lever_mark(at: f64) -> &'static core::ffi::CStr {
    let power = fight_command(at);
    if power > 1.0 { c"AB" } else if power == 1.0 { c"MIL" } else if power == 0.0 { c"BRAKE" }
    else if power == SHORT { c"IDLE" } else { c"DRY" }
}

/// How far a key moves the stick on the approach, for the nose and for the wings. A key is all or nothing,
/// and a full pull near the ground is far too much.
const GENTLE_KEYS: (f64, f64) = (0.28, 0.8);
/// It moves it sooner there: this much at once, and the rest of a pull in this many seconds. In 32 landings by a hand that looks four
/// times a second, 26 were graded 70 or more, against 10 with the keys as they are elsewhere.
const APPROACH_KEYS: (f64, f64) = (0.5, 0.3);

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
            pending_arrows: 0,
            eased_g: 0.0,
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
        self.fly_with(input, frame, dt, false)
    }

    pub(crate) fn fly_with(&mut self, input: &DeviceInput, frame: &Frame, dt: f64, fighting: bool) -> (Intent, Vec<Order>) {
        let jet = &frame.player;
        let device = Device::from_u32(input.device);
        if device != self.device {
            self.let_go();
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
            Device::Pad => self.pad(input, frame, dt, fighting),
            Device::Touch if self.tilted => self.tilt(input, frame, dt),
            Device::Touch if self.easy => self.glass(input, frame, dt),
            Device::Touch => self.stick_on_glass(input, frame, dt),
            Device::None | Device::Keyboard => self.keyboard(input, frame, dt, fighting),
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
                let (x, y) = round_dead_zone(input.left, DEAD);
                self.look.turn(round_dead_zone(input.right, LOOKING), dt);
                // A phone tilted is flown by the lever at the edge of its glass: see tilt.rs.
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
        self.pending_arrows = 0;
        self.eased_g = 0.0;
    }

    /// An arrow pressed and released between pictures must reach the stick
    /// once. Keep the edge through pictures with no physics step. A held
    /// axis always wins, including Down with an Up tap to ease the pull.
    pub(crate) fn arrows(&mut self, input: &mut DeviceInput, stepping: bool) {
        self.pending_arrows |= input.keys_pressed & (key::LEFT | key::RIGHT | key::UP | key::DOWN);
        if !stepping { return; }
        let taps = std::mem::take(&mut self.pending_arrows);
        for axis in [key::LEFT | key::RIGHT, key::UP | key::DOWN] {
            if input.keys & axis == 0 && (taps & axis).count_ones() == 1 {
                input.keys |= taps & axis;
            }
        }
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
                self.look.turn(round_dead_zone(input.right, LOOKING), dt);
                let (x, _) = round_dead_zone(input.left, DEAD);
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

    fn pad(&mut self, input: &DeviceInput, frame: &Frame, dt: f64, fighting: bool) -> (Intent, Vec<Order>) {
        let held = |b: u32| input.buttons & b != 0;
        let (x, y) = round_dead_zone(input.left, DEAD);
        self.look.turn(round_dead_zone(input.right, LOOKING), dt);
        self.push_lever(f64::from(input.triggers[1]) - f64::from(input.triggers[0]), frame, dt);
        // The F-22 sorts out its own rudder so RB is free for the gun and the triggers stay on power.
        let yaw = if frame.player.kind == guns_core::JetKind::F22 { 0.0 } else { held(button::RB) as i32 as f64 - held(button::LB) as i32 as f64 };
        let intent = Controls {
            pitch: if fighting { pad_pull(x, -y) } else { -soften(y) },
            roll: soften(x),
            yaw,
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

    /// A held Down takes the available pull. Tap Up to relax it by half a
    /// G without letting go of Down. This sets the ceiling for the key travel.
    pub(crate) fn break_pitch(&mut self, input: &DeviceInput, available: f64) -> f64 {
        if input.keys & key::DOWN == 0 {
            self.eased_g = 0.0;
            return if input.keys & key::UP != 0 { -1.0 } else { 0.0 };
        }
        if input.keys_pressed & key::DOWN != 0 || input.keys & key::X != 0 {
            self.eased_g = 0.0;
        } else if input.keys_pressed & key::UP != 0 {
            self.eased_g = (self.eased_g + 0.5).min((available - 1.0).max(0.0));
        }
        if available <= 1.0 { 1.0 } else { (1.0 - self.eased_g / (available - 1.0)).max(0.0) }
    }

    pub(crate) const ROLL_TRAVEL: f64 = 0.21;
    pub(crate) const PITCH_TRAVEL: f64 = 0.197;

    /// Return at the pitch ramp rate. Only the outer half of the
    /// travel carries over, for at most a tenth of a second.
    const KEY_RETURN: f64 = Self::PITCH_TRAVEL;

    /// Average the stick position over this sample, including the part past
    /// full travel. The integral of smoothstep gives a tap the same impulse
    /// at each frame rate. No command lingers after release.
    pub(crate) fn key_travel(progress: &mut f64, wanted: f64, dt: f64, travel: f64) -> f64 {
        if wanted == 0.0 {
            // Let a firm pull resume after a short lift. Separate
            // aiming taps and reversals each start from the centre.
            *progress = approach(*progress, 0.0, dt / Self::KEY_RETURN);
            // Round off the half-way point consistently across frame rates.
            if progress.abs() <= 0.5 + 1e-9 { *progress = 0.0; }
            return 0.0;
        }
        let start = (wanted * *progress).max(0.0);
        let end = start + dt / travel;
        *progress = wanted * end.min(1.0);
        let area = |t: f64| if t >= 1.0 { t - 0.5 } else { t*t*t*(1.0-0.5*t) };
        let mean = if end > start { (area(end) - area(start)) / (end - start) } else { start*start*(3.0-2.0*start) };
        0.10 + 0.90 * mean
    }

    pub(crate) fn fine_roll(travel: f64) -> f64 {
        travel * (0.65 + 0.35 * smoothstep(travel, 0.40, 0.65))
    }

    fn break_roll(&mut self, wanted: f64, rate: f64, dt: f64) -> f64 {
        if wanted == 0.0 {
            self.keyed[0] = 0.0;
            return 0.0;
        }
        if wanted * rate < -deg(30.0) || wanted * self.keyed[0] < -0.5 {
            // A reversal already has a large deflection to undo.
            // Keep the opposite key at full travel through zero rate.
            self.keyed[0] = wanted;
        }
        let travel = Self::key_travel(&mut self.keyed[0], wanted, dt, Self::ROLL_TRAVEL);
        // Brake an existing roll immediately. Blend back to the tap curve
        // as the rotation stops, without any command once the key is up.
        let brake = (-wanted * rate / deg(30.0)).clamp(0.0, 1.0);
        // The wings go on a little after a brief key.
        // Taper the first part of the travel while preserving full stick.
        let fine = Self::fine_roll(travel);
        wanted * fine.max(brake)
    }

    fn keyboard(&mut self, input: &DeviceInput, frame: &Frame, dt: f64, fighting: bool) -> (Intent, Vec<Order>) {
        let pair = |more: u32, less: u32| (input.keys & more != 0) as i32 as f64 - (input.keys & less != 0) as i32 as f64;
        self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
        // A tap sets the lever even between two pictures. Once selected,
        // W and S trim from that setting. The engine still has to spool.
        let preset = match input.keys_pressed & (key::ONE | key::TWO | key::THREE) {
            key::ONE => Some(SHORT),
            key::TWO => Some(1.0),
            key::THREE => Some(2.0),
            _ => None,
        };
        if fighting && let Some(at) = preset {
            self.throttle = at;
            self.power = Lever::default();
            self.stopped = false;
            self.resting = 0.0;
        } else {
            self.push_lever(pair(key::W, key::S), frame, dt);
        }
        let (nose, wings) = if frame.approach.active { GENTLE_KEYS } else { (1.0, 1.0) };
        let (at_once, back) = if frame.approach.active { APPROACH_KEYS } else { (KEY_AT_ONCE, KEY_BACK) };
        let ramp = |now: &mut f64, wanted: f64, all: f64| {
            let there = if wanted * *now < 0.0 { 0.0 } else { wanted };
            *now = approach(*now, there, dt / if there == 0.0 { KEY_GONE } else { all });
            if *now == 0.0 { 0.0 } else { now.signum() * (at_once + (1.0 - at_once) * now.abs()) }
        };
        let across = pair(key::RIGHT, key::LEFT);
        let roll = if fighting {
            self.break_roll(across, frame.player.rates.x, dt)
        } else {
            wings * KEY_MOST.0 * ramp(&mut self.keyed[0], across, KEY_ACROSS)
        };
        let pitch = if fighting {
            // Full aft travel commands four times the change in load of a
            // full push. Match short taps, then give the held key full pull.
            let back = f64::from(u8::from(input.keys & key::DOWN != 0));
            // Pushing forward ends the pull. Up with Down held only
            // eases it by half a G, as before.
            if back == 0.0 && input.keys & key::UP != 0 { self.keyed[1] = 0.0; }
            let travel = Self::key_travel(&mut self.keyed[1], back, dt, Self::PITCH_TRAVEL);
            if back > 0.0 { travel * (0.92 + 0.08 * travel) } else { pair(key::DOWN, key::UP) }
        } else {
            nose * KEY_MOST.1 * ramp(&mut self.keyed[1], pair(key::DOWN, key::UP), back)
        };
        let intent = Controls {
            pitch,
            roll,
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

    /// Gun, padlock and the momentary brake all leave the lever alone.
    /// The flight stick works the same way with either saved coaching setting.
    pub(crate) fn fight_touch(&mut self, input: &DeviceInput, dt: f64) -> (Intent, Vec<Order>) {
        self.device = Device::Touch;
        self.look.turn(round_dead_zone(input.right, 0.1), dt);
        if let Some(at) = self.slider {
            self.throttle = fight_command(at);
            self.power = Lever::default();
        }
        let [x, y] = input.left.map(|v| soften(f64::from(v).clamp(-1.0, 1.0)));
        let stick = Controls { pitch: -y, roll: x, throttle: self.throttle, power_free: false, wheels_free: true, unhelped: true, ..Default::default() };
        let orders = [(button::A | button::MENU, Order::Pause), (button::PLAY_PAUSE, Order::ChangeView)];
        (Intent::Hands(stick), pressed(input.pressed, &orders))
    }

    pub(crate) fn fight_handle(&self) -> f64 {
        self.slider.unwrap_or_else(|| fight_position(self.throttle))
    }

    fn slide_lever(&mut self) {
        let Some(at) = self.slider else { return };
        self.throttle = lever_command(at);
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
        // At the stop is at the stop: the last figure of a sum does not say which side of it he is on.
        let to = if (to - 1.0).abs() < 1e-9 { 1.0 } else { to };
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

/// Nothing inside the dead zone, and the rest of the one way's travel stretched back to full.
fn axis(raw: f32) -> f64 {
    let x = f64::from(raw);
    if x.abs() <= DEAD { 0.0 } else { ((x.abs() - DEAD) / (1.0 - DEAD)).min(1.0).copysign(x) }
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

/// Recover the pitch travel lost at the edge of a circular control.
pub(crate) fn round_pull(pitch: f64, roll: f64) -> f64 {
    let travel = 1.0 - 0.42 * smoothstep(roll.abs(), 0.0, 0.58) * smoothstep(pitch.abs(), 0.12, 0.58);
    (pitch / travel).clamp(-1.0, 1.0)
}

/// After the dead zone, a loaded roll follows an arc around the stick centre.
/// Keep the load request steady through 45 degrees either way. Blend into the
/// existing response near centre and towards pure roll so aiming stays fine.
fn pad_pull(across: f64, back: f64) -> f64 {
    let pitch = round_pull(soften(back), soften(across));
    let travel = (sq(across) + sq(back)).sqrt().min(1.0);
    if back <= 0.0 || travel <= 0.40 { return pitch; }
    let load = smoothstep(travel, 0.40, 0.65);
    let aft = smoothstep(back / travel, 0.5, std::f64::consts::FRAC_1_SQRT_2);
    lerp(pitch, soften(travel), load * aft)
}

/// [`soften`] the other way round: how far a control is pushed for the hands to read `wanted`.
fn straight(wanted: f64) -> f64 {
    let mut x = wanted.abs().min(1.0);
    for _ in 0..8 {
        x -= (0.65 * x + 0.35 * x * x * x - wanted.abs().min(1.0)) / (0.65 + 1.05 * x * x);
    }
    x.clamp(0.0, 1.0).copysign(wanted)
}

/// What a lever or a trigger that is one way only has to be pushed to for [`Pad::read`] to come out at `wanted`: past the dead
/// zone, and with the softening taken out. For whoever is not there and pushes a controller: tests, demonstrations and lessons.
pub(crate) fn placed(wanted: f64) -> f64 {
    // Nothing asked for is the middle exactly. The edge of the dead band is not, as a controller reports it in single precision:
    // a hair outside it, and so a whisper of a push.
    if wanted == 0.0 {
        return 0.0;
    }
    (straight(wanted).abs() * (1.0 - DEAD) + DEAD).min(1.0).copysign(wanted)
}

/// The same for a stick, whose dead zone is round: across, and up the stick. Glass has no dead zone.
pub(crate) fn stick(across: f64, up: f64, dead: f64) -> [f32; 2] {
    let (across, up) = (straight(across), straight(up));
    let long = (sq(across) + sq(up)).sqrt();
    let to = if long < 1e-3 { 0.0 } else { (long * (1.0 - dead) + dead) / long };
    [(across * to) as f32, (up * to) as f32]
}
/// Cleans up presses before anything reads them. A button held through a change of screen waits until
/// it has been let go, so that the press that chose "resume" does not also do something in the air. And
/// tvOS can report one press of Back by two routes: two within a quarter of a second are one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate {
    buttons: u32,
    keys: u32,
    since_back: [Option<f64>; crate::couch::PLACES],
}

impl Gate {
    #[cfg(test)]
    fn pass(&mut self, input: &DeviceInput, dt: f64) -> DeviceInput {
        self.pass_from(input, dt, 0)
    }

    pub fn pass_from(&mut self, input: &DeviceInput, dt: f64, seat: usize) -> DeviceInput {
        self.buttons &= input.buttons;
        self.keys &= input.keys;
        let mut out = DeviceInput {
            buttons: input.buttons & !self.buttons,
            pressed: input.pressed & !self.buttons,
            keys: input.keys & !self.keys,
            keys_pressed: input.keys_pressed & !self.keys,
            ..*input
        };
        for elapsed in &mut self.since_back {
            *elapsed = elapsed.map(|t| t + dt).filter(|t| *t < 0.25);
        }
        if out.pressed & button::MENU != 0 {
            if self.since_back[seat].is_some() {
                out.pressed &= !button::MENU;
            } else {
                self.since_back[seat] = Some(0.0);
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

    #[test]
    fn a_brief_roll_waits_for_one_step_but_never_follows_a_change_of_hands() {
        let mut hands = Hands::default();
        let mut tap = DeviceInput { keys_pressed: key::LEFT, ..Default::default() };
        hands.arrows(&mut tap, false);
        let mut pull = DeviceInput { keys: key::DOWN, ..Default::default() };
        hands.arrows(&mut pull, true);
        assert_eq!(pull.keys, key::LEFT | key::DOWN);
        let mut idle = DeviceInput::default();
        hands.arrows(&mut idle, true);
        assert_eq!(idle.keys, 0);
        hands.arrows(&mut tap, false);
        hands.let_go();
        hands.arrows(&mut idle, true);
        assert_eq!(idle.keys, 0);
        let mut ease = DeviceInput { keys: key::DOWN, keys_pressed: key::UP, ..Default::default() };
        hands.arrows(&mut ease, true);
        assert_eq!(ease.keys, key::DOWN);
    }

    #[test]
    fn roll_keys_brake_only_while_held_and_start_fresh_after_release() {
        let mut hands = Hands::default();
        let tap = hands.break_roll(1.0, 0.0, FRAME);
        assert!((0.06..0.07).contains(&tap), "{tap}");
        for _ in 0..30 { hands.break_roll(1.0, 0.0, FRAME); }
        assert_eq!(hands.break_roll(1.0, deg(180.0), FRAME), 1.0);
        assert_eq!(hands.break_roll(-1.0, deg(180.0), FRAME), -1.0);
        assert_eq!(hands.break_roll(0.0, deg(100.0), FRAME), 0.0);
        assert_eq!(hands.break_roll(-1.0, 0.0, FRAME), -tap);
    }

    #[test]
    fn letting_go_centres_the_command_and_returns_the_travel_over_time() {
        for hz in [30, 60, 120] {
            let dt = 1.0 / f64::from(hz);
            for (travel, key) in [(Hands::PITCH_TRAVEL, 1.0), (Hands::ROLL_TRAVEL, -1.0)] {
                let mut position = 0.0;
                let sample = |p: &mut f64, k| Hands::key_travel(p, k, dt, travel);
                let fine = sample(&mut position, key);
                for _ in 1..hz/10 { sample(&mut position, key); }
                assert_eq!(sample(&mut position, 0.0), 0.0);
                assert_eq!(sample(&mut position, key), fine, "separate 100 ms taps at {hz} Hz");
                for _ in 0..hz { sample(&mut position, key); }
                let mut opposite = position;
                assert_eq!(sample(&mut opposite, -key), fine);
                for _ in 0..hz/30 { assert_eq!(sample(&mut position, 0.0), 0.0); }
                assert!(sample(&mut position, key) > 0.90);
                for _ in 0..hz { sample(&mut position, key); }
                for _ in 0..hz/10 { assert_eq!(sample(&mut position, 0.0), 0.0); }
                assert_eq!(sample(&mut position, key), fine);
            }
        }
    }

    #[test]
    fn a_push_or_change_of_hands_ends_the_pull() {
        let mut hands = Hands::default();
        let pitch = |hands: &mut Hands, keys| {
            let input = DeviceInput { keys, ..Default::default() };
            match hands.keyboard(&input, &flying(), FRAME, true).0 {
                Intent::Hands(c) => c.pitch,
                _ => unreachable!(),
            }
        };
        let fine = pitch(&mut hands, key::DOWN);
        for _ in 0..30 { pitch(&mut hands, key::DOWN); }
        assert_eq!(pitch(&mut hands, key::UP), -1.0);
        assert_eq!(pitch(&mut hands, key::DOWN), fine);
        for _ in 0..30 { pitch(&mut hands, key::DOWN); }
        hands.let_go();
        assert_eq!(pitch(&mut hands, key::DOWN), fine);
    }

    #[test]
    fn easing_is_in_g_and_lasts_one_pull() {
        let mut hands = Hands::default();
        let held = DeviceInput { keys: key::DOWN, ..Default::default() };
        let tap = DeviceInput { keys: key::DOWN | key::UP, keys_pressed: key::UP, ..Default::default() };
        assert_eq!(hands.break_pitch(&held, 9.0), 1.0);
        assert_eq!(hands.break_pitch(&tap, 9.0), 7.5 / 8.0);
        assert_eq!(hands.break_pitch(&held, 5.0), 3.5 / 4.0);
        assert_eq!(hands.break_pitch(&tap, 5.0), 3.0 / 4.0);
        assert_eq!(hands.break_pitch(&DeviceInput::default(), 5.0), 0.0);
        assert_eq!(hands.break_pitch(&held, 5.0), 1.0);
    }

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

    fn trigger(up: f32) -> DeviceInput {
        DeviceInput { triggers: [(-up).max(0.0), up.max(0.0)], ..pad() }
    }

    #[test]
    fn every_fight_setting_has_the_same_power_when_the_thumb_returns() {
        let mut last = 0.0;
        for i in 0..=1000 {
            let at = f64::from(i)/1000.0;
            let command = fight_command(at);
            assert!(command >= last);
            assert!((fight_command(fight_position(command))-command).abs() < 1e-12);
            assert_eq!(lever_mark(at),lever_mark(fight_position(command)));
            last = command;
        }
        assert_eq!(last, 2.0);
        assert_eq!(fight_command(0.25), SHORT);
        assert_eq!(fight_command(0.0), 0.0);
        // Other aircraft and the free flight slider keep the old scale.
        assert_eq!(lever_command(0.25), 0.5);
        for offset in -22..=22 {
            assert_eq!(lever_tap(0.5,126.0+f64::from(offset),168.0), FIGHT_IDLE);
        }
    }

    #[test]
    fn the_lever_stops_before_the_burners_until_it_is_pushed_again() {
        let mut hands = Hands::default();
        let push = |hands: &mut Hands, n: u32, by: f32| (0..n).map(|_| controls(hands, trigger(by)).throttle).last().unwrap();
        assert_eq!(push(&mut hands, 200, 1.0), 1.0);
        push(&mut hands, 1, 0.0);
        assert!(push(&mut hands, 200, 1.0) > 1.5);
        assert!(push(&mut hands, 200, 0.0) > 1.5);
    }

    #[test]
    fn half_a_trigger_moves_the_lever_half_as_fast() {
        let moved = |trig: f32| {
            let mut hands = Hands::default();
            let before = controls(&mut hands, pad()).throttle;
            controls(&mut hands, trigger(trig)).throttle - before
        };
        assert!(moved(1.0) > 0.005 && (moved(0.5) / moved(1.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn pad_read_puts_the_lever_on_the_right_stick_and_the_rudder_on_the_triggers() {
        let mut reader = Pad::default();
        let up = reader.read(&DeviceInput { right: [0.0, 0.6], ..pad() }, FRAME);
        assert!(up.lever > 0.2 && up.look == (0.0, 0.0));
        assert_eq!(reader.read(&DeviceInput { right: [0.8, 0.0], ..pad() }, FRAME).lever, 0.0);
        assert_eq!(reader.read(&DeviceInput { right: [0.05, 0.05], ..pad() }, FRAME).lever, 0.0, "inside the dead zone");
        let looking = DeviceInput { buttons: button::LB, right: [0.6, 0.9], ..pad() };
        let l = reader.read(&looking, FRAME);
        assert_eq!(l.lever, 0.0);
        assert!(l.look.0 > 0.3 && l.look.1 > 0.5);
        for (triggers, yaw) in [([1.0, 0.0], -1.0), ([0.0, 1.0], 1.0), ([0.25, 0.75], 0.5), ([0.0, 0.0], 0.0)] {
            let h = (0..40).fold(reader.read(&DeviceInput { triggers, ..pad() }, FRAME), |_, _| reader.read(&DeviceInput { triggers, ..pad() }, FRAME));
            assert!((h.pedals - yaw).abs() < 1e-9, "{triggers:?}: {}", h.pedals);
        }
        let braking = (0..40).fold(reader.read(&DeviceInput { triggers: [1.0, 1.0], ..pad() }, FRAME), |_, _| reader.read(&DeviceInput { triggers: [1.0, 1.0], ..pad() }, FRAME));
        assert_eq!((braking.pedals, braking.brakes), (0.0, 1.0));
    }

    #[test]
    fn the_middle_is_nothing_in_single_precision_too() {
        assert_eq!(placed(0.0), 0.0);
        let mut reader = Pad::default();
        let zero = reader.helo(&DeviceInput { right: Pad::lever(0.0, Pad::pedals(0.0)), ..pad() }, FRAME);
        assert_eq!((zero.lever, zero.yaw), (0.0, 0.0));
        let mut hands = Hands::default();
        (0..200).for_each(|_| _ = controls(&mut hands, trigger(1.0)));
        // The lever all the way back until it goes through the notch to nothing, and then left: it stays there.
        (0..200).for_each(|_| _ = controls(&mut hands, trigger(-1.0)));
        assert_eq!(controls(&mut hands, pad()).throttle, 0.0);
        (0..200).for_each(|_| _ = controls(&mut hands, pad()));
        assert_eq!(controls(&mut hands, pad()).throttle, 0.0);
    }

    #[test]
    fn a_trigger_that_is_only_on_or_off_is_brought_in_at_a_walk() {
        let mut reader = Pad::default();
        let on = DeviceInput { triggers: [0.0, 1.0], ..pad() };
        let (first, tenth) = (reader.read(&on, FRAME).pedals, (0..5).fold(0.0, |_, _| reader.read(&on, FRAME).pedals));
        assert!(first < 0.05 && (0.1..0.25).contains(&tenth), "{first} {tenth}");
        let held = (0..60).fold(0.0, |_, _| reader.read(&on, FRAME).pedals);
        assert!(held > 0.99);
        // Let go, it comes back as slowly, so that it can be caught part of the way.
        let part = (0..24).fold(0.0, |_, _| reader.read(&pad(), FRAME).pedals);
        assert!((0.1..0.3).contains(&part), "{part}");
        (0..30).for_each(|_| _ = reader.read(&pad(), FRAME));
        let half = DeviceInput { triggers: [0.0, 0.5], ..pad() };
        assert_eq!(reader.read(&half, FRAME).pedals, 0.5, "one that says how far it is pulled is followed exactly");
        assert_eq!(reader.read(&on, FRAME).pedals, 1.0, "and once it has said how far it is pulled, all the way is at once");
    }

    #[test]
    fn the_jet_takes_the_power_on_the_approach_and_gives_it_back_at_a_touch() {
        let mut hands = Hands { easy: true, ..Default::default() };
        let mut free =
            |frame: &Frame, trig: f32| match fly(&mut hands, trigger(trig), frame) {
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
        (0..60).for_each(|_| _ = fly(faster));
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
    fn f22_sorts_out_its_own_rudder_while_trainer_keeps_bumpers() {
        let mut hands = Hands::default();
        let f22 = Frame { player: JetFrame { cas: 200.0, kind: guns_core::JetKind::F22, ..Default::default() }, ..Default::default() };
        let swift = Frame { player: JetFrame { cas: 200.0, kind: guns_core::JetKind::Swift, ..Default::default() }, ..Default::default() };
        let rb = DeviceInput { buttons: button::RB, ..pad() };
        let lb = DeviceInput { buttons: button::LB, ..pad() };
        if let Intent::Hands(c) = fly(&mut hands, rb, &f22) {
            assert_eq!(c.yaw, 0.0, "F-22 RB must not yaw (free for gun)");
        }
        if let Intent::Hands(c) = fly(&mut hands, lb, &f22) {
            assert_eq!(c.yaw, 0.0, "F-22 sorts out its own rudder");
        }
        if let Intent::Hands(c) = fly(&mut hands, rb, &swift) {
            assert_eq!(c.yaw, 1.0, "Swift trainer keeps right rudder on RB");
        }
        if let Intent::Hands(c) = fly(&mut hands, lb, &swift) {
            assert_eq!(c.yaw, -1.0, "Swift trainer keeps left rudder on LB");
        }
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
