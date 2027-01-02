//! A gravel bar in the Knik, and a small aeroplane on big tyres. Look it over three times, roll a wheel along it, make up
//! your mind, land, turn round and leave.
//!
//! The order of it and the rules are the FAA's guide to landing off airports (docs/game/facts.md): three passes at
//! different heights, one more with a wheel on the ground, down within an aeroplane's length of the place chosen or go
//! round, no brakes in the last few yards, turn while still rolling, and seven tenths of flying speed by half way.
//!
//! With a pad and with keys the aeroplane is flown by hand: the stick works the elevator and the ailerons, the feet and the
//! lever are the player's own, and nothing is held for them. Whoever sits in the right seat only talks: see page.rs. The
//! remote's ring and a thumb on glass point, and for those [`Guide`] has the rest, as it always had.

pub mod guest;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;

use crate::glass::Glass;
use crate::hands::{Look, Order, Pad, pressed, soften};
use crate::helo_hands::HeloHands;
use crate::land::Land;
use crate::menu::Reader;
use crate::scene::Push;
use guns_core::frame::{Dials, Rotors, Surfaces};
use guns_core::math::{approach, atan2, lag, sin, smoothstep, wrap_pi};
use guns_core::units::{FT, deg};
use guns_core::{DT, Device, DeviceInput, Event, EventKind, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, button, key, v3};
use guns_flight::Atmosphere;
use guns_flight::cub::{Arm, Broken, Cub, Hands, Start, Surface, data, stands};
use guns_flight::helo::Under;
use guns_render::Camera;
use guns_render::guns_world::bars::{BARS, Bar, footing};

pub const MPH: f64 = 0.44704;
/// An aeroplane's length: where to put it down, past the edge, and how far off that is still there.
pub const LENGTH: f64 = 22.5 * FT;
/// It leaves the ground at about this, through the air.
pub const LIFT_OFF: f64 = 42.0 * MPH;
/// What a take-off from firm gravel needs, measured in `tests/bush.rs`, and the rule: half as much again.
pub const NEED: f64 = 1.5 * 92.0;
/// Every pass is flown at this, so that a second is 88 feet.
pub const PASS: f64 = 60.0 * MPH;
/// A wheel has been on the ground for long enough to know.
const ROLLED: f64 = 6.0;
/// After something has broken, seconds until it is tried again.
const FALLEN: f64 = 2.4;
/// How far a held key takes the stick before it stops, as a share of the stick: aileron, elevator and rudder. A key let go is
/// a stick let go.
pub const KEY_MOST: [f64; 3] = [0.75, 0.65, 0.7];
/// Seconds for a held key to get there, and to let go when it is released.
pub const KEY_HELD: f64 = 0.3;
pub const KEY_GONE: f64 = 0.05;
/// How much of the way comes at once, so that a tap is felt.
pub const KEY_AT_ONCE: f64 = 0.2;
/// Degrees below the body's own forward that the top of the cowling lies, seen from the pilot's eye: where the model has the
/// eye, 7 cm ahead of the middle and 44.5 cm up, and the top of the firewall, 1.03 m on and 9.5 cm down from it. The eye line
/// runs along it.
const COWLING: f64 = 5.3;
/// How fast the pitch and rudder trim switches move the trim, share of full travel a second.
const TRIM_RATE: f64 = 0.28;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Stage {
    High,
    Middle,
    Low,
    Wheel,
    Decide,
    Final,
    /// On all its wheels and slowing down.
    Down,
    Away,
    Over,
}

/// What came of it, for the sheet at the end. Metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Notes {
    /// Length by the watch, one for each way it was flown.
    pub timed: [Option<f64>; 2],
    /// Where they said it goes soft, along it.
    pub soft: Option<f64>,
    pub rolled: f64,
    /// The wheel found it soft.
    pub dragged: bool,
    pub left: bool,
    pub around: u32,
    /// From the place chosen, past it.
    pub spot: Option<f64>,
    /// What was left of it at the furthest.
    pub room: Option<f64>,
    pub late_brakes: bool,
    /// It stood still before it was round.
    pub stood: bool,
    /// Share of flying speed half way.
    pub half: Option<f64>,
    pub run: Option<f64>,
    pub broken: u32,
}

impl Notes {
    /// The length by the watch: both ways, if there are both, because the wind lies.
    pub fn length(&self) -> Option<f64> {
        match self.timed {
            [Some(a), Some(b)] => Some(0.5 * (a + b)),
            [a, b] => a.or(b),
        }
    }
}

pub struct Bush {
    pub cub: Cub,
    /// Which bar.
    pub which: usize,
    pub stage: Stage,
    pub notes: Notes,
    pub device: Device,
    /// From the seat, as every go begins, until whoever flies asks for outside.
    pub inside: bool,
    pub time: f64,
    /// Seconds in this stage.
    pub age: f64,
    /// The watch, running since.
    pub watch: Option<f64>,
    pub lit: usize,
    /// Seconds since it broke.
    pub fallen: Option<f64>,
    /// Somebody has chosen to open the door, or shut it.
    door: Option<bool>,
    hands: HeloHands,
    pad: Pad,
    look: Look,
    /// Manual pitch and rudder trim switches held: +1 nose up / right rudder, -1 nose down / left rudder.
    trim_push: [f64; 2],
    /// Left and right toe brakes on a controller when both triggers are pulled, 0..1.
    toe_brakes: [f64; 2],
    /// Looking over at the bar (toggled by Y on a controller).
    glance_bar: bool,
    push: Push,
    press: bool,
    reader: Reader,
    guide: Guide,
    held: Hands,
    tries: u32,
    furthest: f64,
    from: Option<f64>,
    events: Vec<Event>,
    chase: Chase,
    head: [f64; 2],
    /// Which way the keys are held, and where they have got the stick: -1..1.
    wanted: [f64; 3],
    keyed: [f64; 3],
    cut: bool,
}

/// What somebody who can fly it does for a thumb that points: the thumb says which way, how high and whether to go, and this
/// does the rest with the same stick, pedals and lever a player has. It flies whoever points with the remote's ring or on
/// glass, and the scripted pilots of `tests/bush.rs` fly by it too, through the controls of a pad or of keys.
#[derive(Clone, Copy, Debug, Default)]
pub struct Guide {
    arm: Arm,
    /// What it keeps: how far right of the middle, how high, and on the ground which way.
    line: f64,
    high: f64,
    course: f64,
    going: bool,
}

/// Where the aeroplane is and what it is doing, for whoever flies it by the guide.
#[derive(Clone, Copy)]
pub struct At<'a> {
    pub cub: &'a Cub,
    pub stage: Stage,
    /// How far down the flaps are.
    pub flaps: f64,
    /// How far it is past the edge it comes to first, and to the right of the middle.
    pub place: [f64; 2],
    /// The way it lands on the bar.
    pub heading: f64,
}

impl Guide {
    /// The hands for the next tick. `up` is how high the wheels are, and `held` the hands as they were.
    pub fn hands(&mut self, p: Push, at: At, up: f64, held: Hands) -> Hands {
        let (c, stage) = (at.cub, at.stage);
        let b = at;
        let down = matches!(stage, Stage::Down | Stage::Away);
        let mut h = held;
        h.flaps = b.flaps;
        h.brakes = [0.0; 2];
        let speed = c.vel.flat().length();
        let slows = clamp01(-p.climb);
        if c.on_ground() && down {
            if stage == Stage::Away {
                self.going = self.going && slows < 0.3 || p.climb > 0.4;
            }
            // Rolling, he turns it with his feet; slowly, one brake helps.
            if p.right.abs() < 0.06 {
                // Back to the middle, little by little.
                let back = (-0.05 * b.place[1]).clamp(-0.22, 0.22) * smoothstep(speed, 3.0, 7.0);
                self.course = wrap_pi(self.course + wrap_pi(b.heading + back - self.course) * lag(DT, 0.8));
            }
            self.course = wrap_pi(self.course + p.right * lag(DT, 1.0) * smoothstep(speed, 2.0, 6.0) * 1.1);
            if self.going {
                // Not until it points the right way.
                let off = wrap_pi(c.att.heading_pitch_bank().0 - self.course).abs();
                h.throttle = if off < 0.16 && c.rates.z.abs() < 0.12 || off < 0.3 && held.throttle == 1.0 { 1.0 } else if speed < 4.0 { 0.55 } else { 0.0 };
                self.arm.roll_out(c, &mut h, self.course, 0.0);
                if h.throttle < 1.0 {
                    h.pull = 1.0;
                    return h;
                }
                if c.tas() < 17.0 {
                    self.arm = Arm::default();
                    h.pull = 0.0;
                }
                let nose = if c.tas() > 34.0 * MPH { deg(13.0) } else { deg(8.0) };
                self.arm.nose(c, &mut h, nose);
                return h;
            }
            // A little power turns it where it stands, as it does for everybody who has stopped too soon.
            h.throttle = if stage == Stage::Down { clamp01(p.climb) * if p.right.abs() > 0.5 { 0.80 } else { 0.45 } } else { 0.0 };
            self.arm.roll_out(c, &mut h, self.course, 0.50 * slows);
            h.pull = approach(held.pull, 1.0, 1.6 * DT);
            if speed < 9.0 && p.right.abs() > 0.15 {
                h.yaw = p.right;
                let one = 0.95 * (p.right.abs() - 0.15) * smoothstep(speed, 8.0, 5.0);
                h.brakes[usize::from(p.right > 0.0)] = h.brakes[usize::from(p.right > 0.0)].max(one);
                self.course = c.att.heading_pitch_bank().0;
            }
            return h;
        }
        let low = matches!(stage, Stage::Wheel | Stage::Final | Stage::Down | Stage::Away);
        let go = low && p.climb > 0.4 || stage == Stage::Away;

        // Sideways: he leans, or it keeps the line that he left it on.
        let ahead = V3::from_heading(b.heading, 0.0);
        let across = V3::from_heading(b.heading + deg(90.0), 0.0);
        let right = b.place[1];
        let drift = c.vel.dot(across);
        let bank = if p.right.abs() > 0.06 {
            self.line = right + 0.9 * drift;
            p.right * if up < 6.0 { 0.24 } else { 0.55 }
        } else {
            let off = wrap_pi(c.vel.heading() - ahead.heading());
            if off.abs() < 1.2 { ((0.30 * (self.line - right)).clamp(-3.5, 3.5) - drift).clamp(-6.0, 6.0) * 0.055 } else { (-off).signum() * 0.35 }
        };
        self.arm.bank(c, &mut h, bank);

        // Up and down.
        let wanted = -p.ahead * if p.ahead > 0.0 { 3.4 } else { 2.8 };
        let climb = if go {
            // It stays low until it has speed.
            if c.tas() > 52.0 * MPH || up > 8.0 { 3.6 } else { 0.5 }
        } else if stage == Stage::Final || stage == Stage::Down {
            // Straight at the place, less what it will float.
            let far = (LENGTH - FLOATS - b.place[0]).max(30.0);
            let glide = -(speed * up / far).clamp(0.5, 2.4);
            glide + wanted
        } else if wanted != 0.0 {
            self.high = up;
            wanted
        } else {
            (0.6 * (self.high - up)).clamp(-2.0, 2.0)
        };
        // He keeps it off the ground, or lets it down gently.
        let floor = match stage {
            Stage::Wheel if p.ahead > 0.25 => -(0.30 + 0.45 * up.max(0.0)),
            Stage::Final | Stage::Down => -(0.50 * (up - 0.45)).clamp(-0.20, 2.4) - 0.9 * clamp01(p.ahead) * smoothstep(up, 2.5, 0.5),
            _ => -(0.6 * (up - 1.0)).clamp(-1.5, 9.0),
        };
        self.arm.climb(c, &mut h, climb.max(floor));
        if go {
            h.throttle = 1.0;
        } else if slows > 0.4 || matches!(stage, Stage::Final | Stage::Down) && (up < 3.0 || c.on_ground()) {
            h.throttle = 0.0;
        } else {
            let speed = match stage {
                Stage::Wheel => 52.0 * MPH,
                Stage::Final | Stage::Down => 52.0 * MPH,
                _ => PASS,
            };
            self.arm.speed(c, &mut h, speed);
        }
        h
    }
}

/// The camera behind it, which takes its time.
#[derive(Clone, Copy, Debug, Default)]
struct Chase {
    heading: f64,
    nose: f64,
    begun: bool,
}

struct Ground<'a>(&'a dyn Land);

impl Ground<'_> {
    fn at(&self, at: V3) -> Surface {
        let under = Under::level(self.0.height(at.x, at.z));
        match footing(self.0.map(), [at.x, at.z]) {
            Some(f) => Surface { under, soft: f.soft, stones: f.stones },
            // Nobody has looked at the rest of the river bed.
            None => Surface { under: Under { wet: self.0.wet(at.x, at.z), ..under }, soft: 0.7, stones: 1.0 },
        }
    }
}

impl Bush {
    pub fn new(which: usize, land: &dyn Land) -> Bush {
        let still = Start { pos: V3::ZERO, heading: 0.0, speed: 0.0, climb: 0.0, flaps: 0.0 };
        let mut b = Bush {
            cub: Cub::new(still, V3::ZERO, Atmosphere::Temperate),
            which: which % BARS.len(),
            stage: Stage::High,
            notes: Notes::default(),
            device: Device::None,
            inside: true,
            time: 0.0,
            age: 0.0,
            watch: None,
            lit: 0,
            fallen: None,
            door: None,
            hands: HeloHands::default(),
            pad: Pad::default(),
            look: Look::default(),
            trim_push: [0.0; 2],
            toe_brakes: [0.0; 2],
            glance_bar: false,
            push: Push::default(),
            press: false,
            reader: Reader::default(),
            guide: Guide::default(),
            held: Hands::default(),
            tries: 0,
            furthest: 0.0,
            from: None,
            events: Vec::new(),
            chase: Chase::default(),
            head: [0.0; 2],
            wanted: [0.0; 3],
            keyed: [0.0; 3],
            cut: false,
        };
        b.begin(Stage::High, land);
        b
    }

    /// From the seat or from outside.
    pub fn inside(&self) -> bool {
        self.inside
    }

    /// The other one.
    pub fn turn_view(&mut self) {
        self.inside = !self.inside;
    }

    /// A thumb points and the guide has the rest: on the remote and on glass.
    fn pointed(&self) -> bool {
        matches!(self.device, Device::Remote | Device::Touch)
    }

    pub fn bar(&self) -> &'static Bar {
        &BARS[self.which]
    }
    /// How much of it is firm.
    pub fn firm(&self) -> f64 {
        self.bar().length * self.bar().soft_after
    }
    /// 1 for the way it is landed on, -1 the other way.
    pub fn way(&self) -> f64 {
        if matches!(self.stage, Stage::Middle | Stage::Away) { -1.0 } else { 1.0 }
    }
    pub fn heading(&self) -> f64 {
        wrap_pi(deg(self.bar().heading_deg) + if self.way() < 0.0 { guns_core::math::PI } else { 0.0 })
    }
    /// How far it is past the edge that it comes to first, and to the right of the middle as the pilot sees it.
    pub fn place(&self) -> [f64; 2] {
        let [along, right] = self.along();
        if self.way() > 0.0 { [along, right] } else { [self.bar().length - along, -right] }
    }
    fn along(&self) -> [f64; 2] {
        self.bar().place([self.cub.pos.x, self.cub.pos.z])
    }
    /// A breeze down the bar, a little across it, and never quite steady. Landing is into it.
    pub fn wind(&self) -> V3 {
        let ahead = V3::from_heading(deg(self.bar().heading_deg), 0.0);
        let across = V3::from_heading(deg(self.bar().heading_deg + 90.0), 0.0);
        let side = if self.which.is_multiple_of(2) { 0.7 } else { -0.9 };
        let gust = 1.0 + 0.16 * sin(self.time * 0.9) + 0.10 * sin(self.time * 2.3 + 1.0);
        ahead * (-2.4 * gust) + across * (side * gust)
    }
    fn point(&self, past: f64, right: f64, up: f64, land: &dyn Land) -> V3 {
        let (past, right) = if self.way() > 0.0 { (past, right) } else { (self.bar().length - past, -right) };
        let [x, z] = self.bar().point(past, right);
        // Over the bar, and not over whatever is short of it.
        let [ex, ez] = self.bar().point(0.5 * self.bar().length, 0.0);
        v3(x, land.height(x, z).max(land.height(ex, ez)) + up, z)
    }
    /// A place on the bar itself.
    pub fn on_it(&self, along: f64, right: f64, land: &dyn Land) -> V3 {
        let [x, z] = self.bar().point(along, right);
        v3(x, land.height(x, z), z)
    }

    /// From its beginning, lined up.
    pub fn begin(&mut self, stage: Stage, land: &dyn Land) {
        (self.stage, self.age, self.watch, self.fallen) = (stage, 0.0, None, None);
        (self.guide.going, self.press, self.furthest, self.from) = (false, false, 0.0, None);
        (self.wanted, self.keyed) = ([0.0; 3], [0.0; 3]);
        self.cut = true;
        let (back, right, up, speed, climb, flaps) = match stage {
            Stage::High => (260.0, -115.0, 74.0, PASS, 0.0, 0.0),
            Stage::Middle => (230.0, -62.0, 34.0, PASS, 0.0, 0.0),
            Stage::Low => (230.0, -24.0, 10.0, PASS, 0.0, 0.0),
            Stage::Wheel => (300.0, 0.0, 14.0, 54.0 * MPH, 0.0, 0.5),
            Stage::Final => (460.0, 0.0, 26.0, 54.0 * MPH, deg(-3.0), 1.0),
            Stage::Away => (6.0, 0.0, 0.0, 0.0, 0.0, 1.0),
            _ => return,
        };
        self.guide.course = self.heading();
        let pos = self.point(if stage == Stage::Away { back } else { -back }, right, up, land);
        self.cub = Cub::new(Start { pos, heading: self.guide.course, speed, climb, flaps }, self.wind(), Atmosphere::Temperate);
        self.held = Hands { throttle: self.cub.throttle, flaps, ..Default::default() };
        (self.guide.arm, self.guide.line, self.guide.high) = (Arm::default(), right, up);
        (self.chase, self.head, self.look, self.glance_bar) = (Chase::default(), [0.0; 2], Look::default(), false);
        (self.trim_push, self.toe_brakes) = ([0.0; 2], [0.0; 2]);
        if matches!(stage, Stage::Final) {
            (self.notes.spot, self.notes.room, self.notes.late_brakes, self.notes.stood) = (None, None, false, false);
        }
    }

    /// The same again: this stage, or the whole bar from the sheet at its end.
    pub fn again(&mut self, land: &dyn Land) {
        match self.stage {
            Stage::Over | Stage::Decide => *self = Bush { device: self.device, ..Bush::new(self.which, land) },
            Stage::Down => self.begin(Stage::Final, land),
            stage => self.begin(stage, land),
        }
    }

    pub fn next_bar(&mut self, land: &dyn Land) {
        *self = Bush { device: self.device, ..Bush::new(self.which + 1, land) };
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Everything that is pressed and pushed, once for each picture.
    pub fn read(&mut self, input: &DeviceInput, wide: f32, glass: Option<Glass>, land: &dyn Land, dt: f64) -> Vec<Order> {
        if input.device != 0 {
            self.device = Device::from_u32(input.device);
        }
        let touch = self.device == Device::Touch;
        let corner = touch && input.pressed & button::A != 0 && input.touch[0] < -0.72 && input.touch[1] > 0.70;
        if corner {
            return vec![Order::Pause];
        }
        if matches!(self.stage, Stage::Decide | Stage::Over) {
            let (_, mut orders) = self.hands.push(input, dt);
            orders.retain(|o| *o != Order::Pause || !touch || input.pressed & button::MENU != 0);
            (self.push, self.press, self.trim_push, self.toe_brakes) = (Push::default(), false, [0.0; 2], [0.0; 2]);
            self.choose(input, wide, glass, land);
            return orders;
        }
        let orders = match self.device {
            Device::Pad => {
                let held = self.pad.read(input, dt);
                self.look.turn(held.look, dt);
                let both = held.triggers[0] > 0.05 && held.triggers[1] > 0.05;
                self.toe_brakes = if both { held.triggers } else { [0.0; 2] };
                self.push = Push { right: held.across, ahead: held.ahead, climb: held.lever, turn: held.pedals };
                let bit = |more: u32, less: u32| f64::from(i8::from(held.held & more != 0) - i8::from(held.held & less != 0));
                // D-pad up is nose down, down is nose up; left and right trim the rudder.
                self.trim_push = [bit(button::DOWN, button::UP), bit(button::RIGHT, button::LEFT)];
                if held.pressed & button::RB != 0 {
                    self.held.flaps = (self.held.flaps + 0.5).min(1.0);
                }
                if held.pressed & button::X != 0 {
                    self.held.flaps = (self.held.flaps - 0.5).max(0.0);
                }
                if held.pressed & button::Y != 0 {
                    self.glance_bar = !self.glance_bar;
                }
                if held.pressed & button::B != 0 {
                    self.door = Some(!self.door.unwrap_or(self.door_is_open()));
                }
                pressed(held.pressed, &[(button::MENU, Order::Pause), (button::R3, Order::ChangeView)])
            }
            Device::Keyboard | Device::None => {
                let pair = |more: u32, less: u32| f64::from(i8::from(input.keys & more != 0) - i8::from(input.keys & less != 0));
                self.look.turn((pair(key::L, key::J), pair(key::I, key::K)), dt);
                let shift = input.keys & key::SHIFT != 0;
                self.toe_brakes = [0.0; 2];
                if shift {
                    // Shift + W/S or Up/Down trims pitch (up/W nose down, down/S nose up); Shift + A/D or Left/Right trims rudder.
                    let w_s = pair(key::S, key::W);
                    let a_d = pair(key::D, key::A);
                    let up_dn = pair(key::DOWN, key::UP);
                    let l_r = pair(key::RIGHT, key::LEFT);
                    self.trim_push = [
                        if w_s != 0.0 { w_s } else { up_dn },
                        if a_d != 0.0 { a_d } else { l_r },
                    ];
                    // If trimming with Shift + W/S/A/D, arrows stay free to fly the stick.
                    let arrows_trim = w_s == 0.0 && a_d == 0.0;
                    self.push = Push {
                        right: if arrows_trim { 0.0 } else { l_r },
                        ahead: if arrows_trim { 0.0 } else { -up_dn },
                        climb: 0.0,
                        turn: 0.0,
                    };
                } else {
                    self.trim_push = [0.0; 2];
                    self.push = Push { right: pair(key::RIGHT, key::LEFT), ahead: pair(key::UP, key::DOWN), climb: pair(key::W, key::S), turn: pair(key::D, key::A) };
                }
                if input.keys_pressed & key::G != 0 {
                    self.held.flaps = (self.held.flaps + 0.5).min(1.0);
                }
                if input.keys_pressed & key::T != 0 {
                    self.held.flaps = (self.held.flaps - 0.5).max(0.0);
                }
                if input.keys_pressed & key::X != 0 {
                    self.door = Some(!self.door.unwrap_or(self.door_is_open()));
                }
                pressed(input.keys_pressed, &[(key::ESCAPE, Order::Pause), (key::R, Order::Restart), (key::C, Order::ChangeView), (key::P, Order::Timing), (key::H, Order::Card)])
            }
            Device::Remote | Device::Touch => {
                let (push, mut orders) = self.hands.push(input, dt);
                orders.retain(|o| *o != Order::Pause || !touch || input.pressed & button::MENU != 0);
                self.look = self.hands.look;
                (self.trim_push, self.toe_brakes) = ([0.0; 2], [0.0; 2]);
                self.push = push;
                if self.device == Device::Remote {
                    // The middle is for the watch while there is one, and for power after that.
                    self.push.climb = if self.stage < Stage::Wheel { push.climb.min(0.0) } else { push.climb };
                }
                orders
            }
        };
        // A key is held or not. Where it has got the stick is worked out a tick at a time.
        if self.device == Device::Keyboard {
            self.wanted = [self.push.right, self.push.ahead, self.push.turn];
        } else {
            (self.wanted, self.keyed) = ([0.0; 3], [0.0; 3]);
        }
        let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::SPACE | key::ENTER) != 0;
        self.press |= press && !self.is_down();
        orders
    }

    fn choose(&mut self, input: &DeviceInput, wide: f32, glass: Option<Glass>, land: &dyn Land) {
        // The press that ended the last pass is not for the card.
        let p = self.reader.read(input);
        if self.age < 0.5 {
            return;
        }
        self.lit = if p.down || p.right { 1 } else if p.up || p.left { 0 } else { self.lit };
        let touch = self.device == Device::Touch;
        let finger = page::choices(wide, glass).iter().position(|a| touch && p.choose && crate::glass::under(a, wide, input));
        self.lit = finger.unwrap_or(self.lit);
        if !p.choose || touch && finger.is_none() {
            return;
        }
        match (self.stage, self.lit) {
            (Stage::Decide, 0) => self.begin(Stage::Final, land),
            (Stage::Decide, _) => {
                self.notes.left = true;
                (self.stage, self.age, self.lit) = (Stage::Over, 0.0, 0);
            }
            (_, 0) => self.next_bar(land),
            _ => self.again(land),
        }
    }

    /// Nobody has the controls.
    pub fn rest(&mut self) {
        (self.push, self.trim_push, self.toe_brakes) = (Push::default(), [0.0; 2], [0.0; 2]);
    }

    fn is_down(&self) -> bool {
        matches!(self.stage, Stage::Down | Stage::Away)
    }
    fn door_is_open(&self) -> bool {
        self.stage <= Stage::Low
    }

    /// Lowest of the two big tyres, above what is under it.
    pub fn wheels_up(&self, land: &dyn Land) -> f64 {
        data::LEGS[..2].iter().map(|l| self.cub.place(l.foot)).map(|p| p.y - land.height(p.x, p.z)).fold(f64::MAX, f64::min)
    }

    pub fn step(&mut self, land: &dyn Land) {
        self.time += DT;
        self.age += DT;
        self.events.clear();
        if matches!(self.stage, Stage::Decide | Stage::Over) {
            return;
        }
        let up = self.wheels_up(land);
        // Let go at once; held, over a moment. Broken, let go.
        let held = self.wanted.map(|wanted| if self.fallen.is_some() { 0.0 } else { wanted });
        for (now, wanted) in self.keyed.iter_mut().zip(held) {
            *now = approach(*now, wanted, DT / if wanted == 0.0 { KEY_GONE } else { KEY_HELD });
        }
        if let Some(t) = &mut self.fallen {
            *t += DT;
            if *t > FALLEN {
                return self.again(land);
            }
            self.held.throttle = 0.0;
        } else if self.pointed() {
            let (push, held) = (self.push, self.held);
            let at = At {
                cub: &self.cub,
                stage: self.stage,
                flaps: self.flaps(),
                place: self.place(),
                heading: self.heading(),
            };
            self.held = self.guide.hands(push, at, up, held);
        } else {
            self.held = self.by_hand(up);
        }
        self.held.door = self.door.unwrap_or(self.door_is_open());
        let wind = self.wind();
        let ground = Ground(land);
        self.cub.step(&self.held, |_| wind, &|at| ground.at(at));
        self.watch_it(up, land);
        self.press = false;
    }

    /// The stick and the pedals as the player has them, -1..1 across, forward and to the right pedal: a pad and a thumb as
    /// they are held, and a key part of the way there while it is held, back in the middle as soon as it is let go.
    pub fn stick(&self) -> [f64; 3] {
        if self.device != Device::Keyboard {
            return [self.push.right, self.push.ahead, self.push.turn];
        }
        std::array::from_fn(|i| {
            let k = self.keyed[i];
            k.signum() * KEY_MOST[i] * (KEY_AT_ONCE + (1.0 - KEY_AT_ONCE) * k.abs())
        })
    }

    /// Where the player left the lever, 0..1.
    pub fn lever(&self) -> f64 {
        self.held.throttle
    }

    /// Where the player left the flaps, 0..1.
    pub fn flaps_set(&self) -> f64 {
        self.held.flaps
    }

    /// Stick and pedals straight to where they go, and the lever where it is put. Nothing else: not the line, not the height,
    /// not the power, and not the trim. `up` is how high the wheels are, for the look at the bar.
    fn by_hand(&mut self, up: f64) -> Hands {
        let [right, ahead, turn] = self.stick();
        let p = self.push;
        let grounded = self.cub.on_ground();
        let mut h = self.held;
        // Pad::read already softens the stick; raw keyboard/other inputs are softened here.
        if self.device == Device::Pad {
            (h.pull, h.roll, h.yaw) = (-ahead, right, turn);
        } else {
            (h.pull, h.roll, h.yaw) = (soften(-ahead), soften(right), soften(turn));
        }
        h.throttle = clamp01(h.throttle + 0.8 * p.climb * DT);
        h.brakes = if self.device == Device::Pad {
            self.toe_brakes
        } else if grounded && p.climb < 0.0 {
            [-0.7 * p.climb * f64::from(u8::from(h.throttle < 0.02)); 2]
        } else {
            [0.0; 2]
        };
        // Manual pitch and rudder trim only: a change of speed, power or flaps leaves a push or pull to trim out.
        self.cub.trim = (self.cub.trim + TRIM_RATE * self.trim_push[0] * DT).clamp(-0.8, 0.8);
        self.cub.rudder_trim = (self.cub.rudder_trim + TRIM_RATE * self.trim_push[1] * DT).clamp(-0.6, 0.6);
        self.guide.high = up;
        h
    }

    fn flaps(&self) -> f64 {
        match self.stage {
            Stage::Wheel => 0.5,
            Stage::Final | Stage::Down => 1.0,
            // Up until it is nearly fast enough, and then all of it at once.
            Stage::Away if self.cub.on_ground() && self.cub.tas() < 31.0 * MPH => 0.0,
            Stage::Away => 1.0,
            _ => 0.0,
        }
    }

    fn tell(&mut self, kind: EventKind) {
        self.events.push(Event { tick: (self.time / DT) as u64, kind, jet: JetId(0), pos: self.cub.pos, vel: self.cub.vel, strength: 1.0 });
    }

    fn watch_it(&mut self, up: f64, land: &dyn Land) {
        // A building or something else that is tall, from one wing tip to the other. No roof is long enough to land on.
        if [-5.0, -2.5, 0.0, 2.5, 5.0].into_iter().any(|x| land.struck(self.cub.place(v3(x, 0.0, 0.0)), 0.6)) {
            self.cub.broken.get_or_insert(Broken::Wing);
        }
        let [past, _] = self.place();
        let [along, _] = self.along();
        let long = self.bar().length;
        let speed = self.cub.vel.flat().length();
        if self.cub.broken.is_some() && self.fallen.is_none() {
            self.fallen = Some(0.0);
            self.notes.broken += 1;
            self.tell(if self.cub.broken == Some(Broken::Water) { EventKind::CrashedWater } else { EventKind::CrashedGround });
        }
        if self.fallen.is_some() {
            return;
        }
        let touched = self.cub.touched.filter(|t| t.wheel < 2);
        if touched.is_some() {
            self.tell(EventKind::Touchdown);
        }
        if let Some(t) = &mut self.watch {
            *t += DT;
        }
        match self.stage {
            Stage::High | Stage::Middle => {
                if self.press {
                    match self.watch.take() {
                        None => self.watch = Some(0.0),
                        Some(t) => self.notes.timed[usize::from(self.stage == Stage::Middle)] = Some(t * PASS),
                    }
                }
                if past > long + 110.0 {
                    let next = if self.stage == Stage::High { Stage::Middle } else { Stage::Low };
                    self.begin(next, land);
                }
            }
            Stage::Low => {
                if self.press {
                    self.notes.soft = Some(along);
                }
                if past > long + 90.0 {
                    self.begin(Stage::Wheel, land);
                }
            }
            Stage::Wheel => {
                let on = self.cub.wheels[..2].iter().any(|w| w.load > 0.0);
                if on && (-5.0..long + 5.0).contains(&past) {
                    self.notes.rolled += speed * DT;
                    let soft = footing(land.map(), [self.cub.pos.x, self.cub.pos.z]).map_or(0.0, |f| f.soft);
                    self.notes.dragged |= soft > 0.4;
                }
                if on && speed < 9.0 {
                    (self.stage, self.age) = (Stage::Down, 0.0);
                } else if past > long + 60.0 {
                    if self.notes.rolled >= ROLLED || self.tries > 0 {
                        (self.stage, self.age, self.lit) = (Stage::Decide, 0.0, 0);
                    } else {
                        self.tries += 1;
                        self.begin(Stage::Wheel, land);
                    }
                }
            }
            Stage::Final => {
                if let Some(t) = touched.filter(|_| self.notes.spot.is_none()) {
                    self.notes.spot = Some(self.bar().place([t.at.x, t.at.z])[0] - LENGTH);
                }
                if self.cub.on_ground() && speed < 18.5 {
                    (self.stage, self.age) = (Stage::Down, 0.0);
                } else if past > long + 40.0 && up > 1.0 {
                    self.notes.around += 1;
                    self.begin(Stage::Final, land);
                }
            }
            Stage::Down => {
                self.furthest = self.furthest.max(along);
                self.notes.room = Some(long - self.furthest);
                let slowing = (1.0..6.0).contains(&speed) && (self.device == Device::Pad || self.push.climb < -0.3) && self.held.brakes[0].min(self.held.brakes[1]) > 0.1;
                let round = wrap_pi(self.cub.att.heading_pitch_bank().0 - self.heading()).abs();
                self.notes.late_brakes |= slowing && round < deg(40.0);
                self.notes.stood |= speed < 0.25 && round < deg(110.0);
                if round > deg(150.0) {
                    (self.stage, self.age, self.guide.going) = (Stage::Away, 0.0, false);
                    self.guide.course = self.heading();
                } else if past > long + 40.0 && up > 1.0 {
                    self.notes.around += 1;
                    self.begin(Stage::Final, land);
                }
            }
            Stage::Away => {
                if self.held.throttle > 0.8 && self.from.is_none() {
                    self.from = Some(past);
                }
                if let Some(from) = self.from {
                    if past > self.half_way() && self.notes.half.is_none() {
                        self.notes.half = Some(self.cub.tas() / LIFT_OFF);
                    }
                    if !self.cub.on_ground() && up > 0.5 && self.notes.run.is_none() {
                        self.notes.run = Some(past - from);
                    }
                }
                if up > 15.0 {
                    (self.stage, self.age, self.lit) = (Stage::Over, 0.0, 0);
                }
            }
            Stage::Decide | Stage::Over => {}
        }
    }

    /// Of what there is to run, past the edge it starts from.
    pub fn half_way(&self) -> f64 {
        let from = self.from.unwrap_or_else(|| self.place()[0]);
        0.5 * (from + self.bar().length)
    }

    /// No wheel is down, and the place is an aeroplane's length behind.
    pub fn missed(&self) -> bool {
        self.stage == Stage::Final && self.notes.spot.is_none() && self.place()[0] > 2.0 * LENGTH
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        let (c, s) = (&self.cub, &self.cub.surfaces);
        let roll = s.ailerons as f32;
        let player = JetFrame {
            id: JetId(0),
            kind: JetKind::Cub,
            livery: Livery::School,
            pos: c.pos,
            vel: c.vel,
            att: c.att,
            rates: c.rates,
            alpha: c.alpha(),
            beta: if c.tas() > 5.0 { c.beta() } else { 0.0 },
            g: c.g,
            tas: c.tas(),
            cas: c.tas() * (c.air().density / 1.225).sqrt(),
            mach: 0.0,
            agl: self.wheels_up(land).max(0.0) + stands().0,
            throttle: c.throttle,
            power: c.throttle,
            running: if c.spin > 10.0 { 1.0 } else { 0.0 },
            on_ground: c.on_ground(),
            surfaces: Surfaces {
                flaperon: [s.flaps as f32; 2],
                aileron: [roll, -roll],
                tail: [-(s.elevator + c.trim).clamp(-1.0, 1.0) as f32; 2],
                rudder: [-(s.rudder + c.rudder_trim).clamp(-1.0, 1.0) as f32; 2],
                rotors: Rotors {
                    turn: [c.turned as f32, 0.0],
                    spin: [c.spin as f32, 0.0],
                    squash: c.wheels.map(|w| w.squash as f32),
                    rolled: (0.5 * (c.wheels[0].rolled + c.wheels[1].rolled) * 0.81 % 1_000.0) as f32,
                    doors: [0.0, s.door as f32],
                    ..Default::default()
                },
                ..Default::default()
            },
            dials: Dials {
                rpm: [(c.spin / data::prop::FULL) as f32, 0.0],
                fuel: 0.75,
                flaps: s.flaps as f32,
                levers: [c.throttle as f32, 0.0],
                stick: [s.ailerons as f32, s.elevator as f32],
                ..Default::default()
            },
            ..Default::default()
        };
        Frame { time: self.time, player, events: self.events.clone(), ..Default::default() }
    }

    /// How hard the ground shakes it, 0..1.
    pub fn rough(&self) -> f64 {
        if !self.cub.on_ground() || self.fallen.is_some() {
            return 0.0;
        }
        (self.cub.vel.flat().length() / 18.0).min(1.0) * 0.55
    }

    pub fn follow(&mut self, seen: &JetFrame, dt: f64) {
        let (heading, nose, _) = seen.att.heading_pitch_bank();
        // Behind where it is going, not behind where its nose points: banked past upright the nose's heading turns over, and
        // the way it is going does not.
        let going = seen.vel.flat().length() > 3.0;
        let (heading, nose) = if going { (seen.vel.heading(), seen.vel.elevation()) } else { (heading, nose) };
        if !self.chase.begun {
            self.chase = Chase { heading, nose, begun: true };
        }
        self.chase.heading = wrap_pi(self.chase.heading + wrap_pi(heading - self.chase.heading) * lag(dt, 0.45));
        self.chase.nose += (nose - self.chase.nose) * lag(dt, 0.5);
        // Passing it, one looks out of the door at it (or whenever Y asks to look at the bar).
        let mut to = [0.0, 0.0];
        if (self.stage <= Stage::Low || self.glance_bar) && self.fallen.is_none() {
            let long = self.bar().length;
            let [past, right] = self.place();
            // A little ahead of abeam, and at the ends of it for as long as they can be seen.
            let near = (past + 0.55 * right.abs() + 8.0).clamp(0.0, long);
            let look = v3(-right, -self.guide.high, near - past);
            let share = smoothstep(past, -190.0, -70.0) * smoothstep(past, long + 45.0, long + 8.0);
            to = [atan2(look.x, look.z).clamp(-1.0, 1.35) * 0.92 * share, (look.elevation() * 0.80).clamp(-0.50, 0.0) * share];
        }
        for (now, to) in self.head.iter_mut().zip(to) {
            *now += (to - *now) * lag(dt, 0.45);
        }
    }

    pub fn camera(&self, seen: &JetFrame, inside: bool, floor: f64) -> Camera {
        let look = self.look;
        if inside {
            // The eye line runs along the top of the cowling and stays with the aeroplane: where that points, the
            // horizon says.
            let right = look.right + self.head[0];
            let up = look.up + self.head[1] - deg(COWLING);
            // He leans that way to see down past the tyre.
            let eye = seen.pos + seen.att.rotate(v3(0.17 * sin(right.clamp(-1.4, 1.4)), 0.445, 0.07));
            return Camera { eye, att: seen.att * Quat::from_heading_pitch_bank(right, up, 0.0), fov_y: deg(68.0), near: 0.05 };
        }
        // From behind, as low as the wing and level with the world: the bank is seen as it is, and it is not looked down on.
        let heading = self.chase.heading + look.right + 0.75 * self.head[0];
        let up = (0.35 * self.chase.nose + look.up + 0.45 * self.head[1]).clamp(-1.2, 0.6);
        let att = Quat::from_heading_pitch_bank(heading, up, 0.0);
        let mut eye = seen.pos + V3::UP * 0.4 - att.forward() * 12.5;
        eye.y = eye.y.max(floor + 1.0);
        Camera { eye, att, fov_y: deg(54.0), near: 0.1 }
    }
}

fn clamp01(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

/// How far short of the place the glide is aimed, metres. It is less than nothing: with a breeze ahead it comes down
/// sooner than it seems, and left alone it should be a little long. `tests/bush.rs` measures it.
const FLOATS: f64 = -5.0;
