//! A gravel bar in the Knik, and a small aeroplane on big tyres. Look it over three times, roll a wheel along it, make up
//! your mind, land, turn round and leave.
//!
//! The order of it and the rules are the FAA's guide to landing off airports (docs/game/facts.md): three passes at
//! different heights, one more with a wheel on the ground, down within an aeroplane's length of the place chosen or go
//! round, no brakes in the last few yards, turn while still rolling, and seven tenths of flying speed by half way.

pub mod guest;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;

use crate::glass::Glass;
use crate::hands::{Order, soften};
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
    /// The one who holds the controls points, and the helper's arm does the rest.
    pub helped: bool,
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
    push: Push,
    press: bool,
    reader: Reader,
    arm: Arm,
    held: Hands,
    /// What the helper keeps: how far right of the middle, how high, and on the ground which way.
    line: f64,
    high: f64,
    course: f64,
    going: bool,
    tries: u32,
    furthest: f64,
    from: Option<f64>,
    events: Vec<Event>,
    chase: Chase,
    head: [f64; 2],
    cut: bool,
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
    pub fn new(which: usize, helped: bool, land: &dyn Land) -> Bush {
        let still = Start { pos: V3::ZERO, heading: 0.0, speed: 0.0, climb: 0.0, flaps: 0.0 };
        let mut b = Bush {
            cub: Cub::new(still, V3::ZERO, Atmosphere::Temperate),
            which: which % BARS.len(),
            stage: Stage::High,
            notes: Notes::default(),
            device: Device::None,
            helped,
            time: 0.0,
            age: 0.0,
            watch: None,
            lit: 0,
            fallen: None,
            door: None,
            hands: HeloHands::default(),
            push: Push::default(),
            press: false,
            reader: Reader::default(),
            arm: Arm::default(),
            held: Hands::default(),
            line: 0.0,
            high: 0.0,
            course: 0.0,
            going: false,
            tries: 0,
            furthest: 0.0,
            from: None,
            events: Vec::new(),
            chase: Chase::default(),
            head: [0.0; 2],
            cut: false,
        };
        b.begin(Stage::High, land);
        b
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
        (self.going, self.press, self.furthest, self.from) = (false, false, 0.0, None);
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
        self.course = self.heading();
        let pos = self.point(if stage == Stage::Away { back } else { -back }, right, up, land);
        self.cub = Cub::new(Start { pos, heading: self.course, speed, climb, flaps }, self.wind(), Atmosphere::Temperate);
        self.held = Hands { throttle: self.cub.throttle, flaps, ..Default::default() };
        (self.arm, self.line, self.high) = (Arm::default(), right, up);
        (self.chase, self.head) = (Chase::default(), [0.0; 2]);
        if matches!(stage, Stage::Final) {
            (self.notes.spot, self.notes.room, self.notes.late_brakes, self.notes.stood) = (None, None, false, false);
        }
    }

    /// The same again: this stage, or the whole bar from the sheet at its end.
    pub fn again(&mut self, land: &dyn Land) {
        match self.stage {
            Stage::Over | Stage::Decide => *self = Bush { device: self.device, ..Bush::new(self.which, self.helped, land) },
            Stage::Down => self.begin(Stage::Final, land),
            stage => self.begin(stage, land),
        }
    }

    pub fn next_bar(&mut self, land: &dyn Land) {
        *self = Bush { device: self.device, ..Bush::new(self.which + 1, self.helped, land) };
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
        let (push, mut orders) = self.hands.push(input, dt);
        // A tap on glass is for the watch. The menu has its corner.
        orders.retain(|o| *o != Order::Pause || !touch || input.pressed & button::MENU != 0);
        if corner {
            return vec![Order::Pause];
        }
        if matches!(self.stage, Stage::Decide | Stage::Over) {
            (self.push, self.press) = (Push::default(), false);
            self.choose(input, wide, glass, land);
            return orders;
        }
        self.push = push;
        if self.device == Device::Remote {
            // One thumb: a click is for the watch while there is one, and for power after that. Pulled back on the
            // ground it is the brakes.
            self.push.climb = if self.stage < Stage::Wheel { 0.0 } else if self.is_down() && push.ahead < -0.4 { push.ahead } else { push.climb };
        }
        let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::SPACE | key::ENTER) != 0;
        self.press |= press && !self.is_down();
        if input.pressed & button::X != 0 {
            self.door = Some(!self.door.unwrap_or(self.door_is_open()));
        }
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
        self.push = Push::default();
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
        if let Some(t) = &mut self.fallen {
            *t += DT;
            if *t > FALLEN {
                return self.again(land);
            }
            self.held.throttle = 0.0;
        } else if self.helped {
            self.held = self.with_help(up);
        } else {
            self.held = self.by_hand();
        }
        self.held.door = self.door.unwrap_or(self.door_is_open());
        let wind = self.wind();
        let ground = Ground(land);
        self.cub.step(&self.held, |_| wind, &|at| ground.at(at));
        self.watch_it(up, land);
        self.press = false;
    }

    /// Stick and pedals straight to where they go. The throttle stays where it is put, and somebody has a hand on the trim.
    fn by_hand(&mut self) -> Hands {
        let p = self.push;
        let grounded = self.cub.on_ground();
        let mut h = self.held;
        (h.pull, h.roll, h.yaw) = (soften(-p.ahead), soften(p.right), soften(p.turn));
        h.throttle = clamp01(h.throttle + 0.8 * p.climb * DT);
        h.brakes = if grounded && p.climb < 0.0 { [-0.7 * p.climb * f64::from(u8::from(h.throttle < 0.02)); 2] } else { [0.0; 2] };
        h.flaps = self.flaps();
        if !grounded {
            self.cub.trim = (self.cub.trim + 0.10 * h.pull * DT).clamp(-0.6, 0.6);
        }
        // Keys are all or nothing, and pedals have none but these.
        if grounded && p.turn == 0.0 {
            h.yaw = h.roll;
        }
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

    /// The player says which way and how high, and whether to go. The arm has the rest.
    fn with_help(&mut self, up: f64) -> Hands {
        let (p, c) = (self.push, &self.cub);
        let mut h = self.held;
        h.flaps = self.flaps();
        h.brakes = [0.0; 2];
        let speed = c.vel.flat().length();
        let slows = clamp01(-p.climb);
        if c.on_ground() && self.is_down() {
            if self.stage == Stage::Away {
                self.going = self.going && slows < 0.3 || p.climb > 0.4;
            }
            // Rolling, he turns it with his feet; slowly, one brake helps.
            if p.right.abs() < 0.06 {
                // Back to the middle, little by little.
                let back = (-0.05 * self.place()[1]).clamp(-0.22, 0.22) * smoothstep(speed, 3.0, 7.0);
                self.course = wrap_pi(self.course + wrap_pi(self.heading() + back - self.course) * lag(DT, 0.8));
            }
            self.course = wrap_pi(self.course + p.right * lag(DT, 1.0) * smoothstep(speed, 2.0, 6.0) * 1.1);
            if self.going {
                // Not until it points the right way.
                let off = wrap_pi(c.att.heading_pitch_bank().0 - self.course).abs();
                h.throttle = if off < 0.16 && c.rates.z.abs() < 0.12 || off < 0.3 && self.held.throttle == 1.0 { 1.0 } else if speed < 4.0 { 0.55 } else { 0.0 };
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
            h.throttle = if self.stage == Stage::Down { clamp01(p.climb) * if p.right.abs() > 0.5 { 0.80 } else { 0.45 } } else { 0.0 };
            self.arm.roll_out(c, &mut h, self.course, 0.50 * slows);
            h.pull = approach(self.held.pull, 1.0, 1.6 * DT);
            if speed < 9.0 && p.right.abs() > 0.15 {
                h.yaw = p.right;
                let one = 0.95 * (p.right.abs() - 0.15) * smoothstep(speed, 8.0, 5.0);
                h.brakes[usize::from(p.right > 0.0)] = h.brakes[usize::from(p.right > 0.0)].max(one);
                self.course = c.att.heading_pitch_bank().0;
            }
            return h;
        }
        let low = matches!(self.stage, Stage::Wheel | Stage::Final | Stage::Down | Stage::Away);
        let go = low && p.climb > 0.4 || self.stage == Stage::Away;

        // Sideways: he leans, or it keeps the line that he left it on.
        let ahead = V3::from_heading(self.heading(), 0.0);
        let across = V3::from_heading(self.heading() + deg(90.0), 0.0);
        let right = self.place()[1];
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
        } else if self.stage == Stage::Final || self.stage == Stage::Down {
            // Straight at the place, less what it will float.
            let far = (LENGTH - FLOATS - self.place()[0]).max(30.0);
            let glide = -(speed * up / far).clamp(0.5, 2.4);
            glide + wanted
        } else if wanted != 0.0 {
            self.high = up;
            wanted
        } else {
            (0.6 * (self.high - up)).clamp(-2.0, 2.0)
        };
        // He keeps it off the ground, or lets it down gently.
        let floor = match self.stage {
            Stage::Wheel if p.ahead > 0.25 => -(0.30 + 0.45 * up.max(0.0)),
            Stage::Final | Stage::Down => -(0.50 * (up - 0.45)).clamp(-0.20, 2.4) - 0.9 * clamp01(p.ahead) * smoothstep(up, 2.5, 0.5),
            _ => -(0.6 * (up - 1.0)).clamp(-1.5, 9.0),
        };
        self.arm.climb(c, &mut h, climb.max(floor));
        if go {
            h.throttle = 1.0;
        } else if slows > 0.4 || matches!(self.stage, Stage::Final | Stage::Down) && (up < 3.0 || c.on_ground()) {
            h.throttle = 0.0;
        } else {
            let speed = match self.stage {
                Stage::Wheel => 52.0 * MPH,
                Stage::Final | Stage::Down => 52.0 * MPH,
                _ => PASS,
            };
            self.arm.speed(c, &mut h, speed);
        }
        h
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
                let slowing = (1.0..6.0).contains(&speed) && self.push.climb < -0.3 && self.held.brakes[0].min(self.held.brakes[1]) > 0.1;
                let round = wrap_pi(self.cub.att.heading_pitch_bank().0 - self.heading()).abs();
                self.notes.late_brakes |= slowing && round < deg(40.0);
                self.notes.stood |= speed < 0.25 && round < deg(110.0);
                if round > deg(150.0) {
                    (self.stage, self.age, self.going) = (Stage::Away, 0.0, false);
                    self.course = self.heading();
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
            on_ground: c.on_ground(),
            surfaces: Surfaces {
                flaperon: [s.flaps as f32; 2],
                aileron: [roll, -roll],
                tail: [-(s.elevator + c.trim).clamp(-1.0, 1.0) as f32; 2],
                rudder: [-s.rudder as f32; 2],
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
        if !self.chase.begun {
            self.chase = Chase { heading, nose, begun: true };
        }
        self.chase.heading = wrap_pi(self.chase.heading + wrap_pi(heading - self.chase.heading) * lag(dt, 0.45));
        self.chase.nose += (nose - self.chase.nose) * lag(dt, 0.5);
        // Passing it, one looks out of the door at it.
        let mut to = [0.0, 0.0];
        if self.stage <= Stage::Low && self.fallen.is_none() {
            let long = self.bar().length;
            let [past, right] = self.place();
            // A little ahead of abeam, and at the ends of it for as long as they can be seen.
            let near = (past + 0.55 * right.abs() + 8.0).clamp(0.0, long);
            let look = v3(-right, -self.high, near - past);
            let share = smoothstep(past, -190.0, -70.0) * smoothstep(past, long + 45.0, long + 8.0);
            to = [atan2(look.x, look.z).clamp(-1.0, 1.35) * 0.92 * share, (look.elevation() * 0.80).clamp(-0.50, 0.0) * share];
        }
        for (now, to) in self.head.iter_mut().zip(to) {
            *now += (to - *now) * lag(dt, 0.45);
        }
    }

    pub fn camera(&self, seen: &JetFrame, inside: bool, floor: f64) -> Camera {
        let look = self.hands.look;
        if inside {
            // With its tail down he looks along the ground and not at the sky.
            let nose = seen.att.heading_pitch_bank().1;
            let (right, up) = (look.right + self.head[0], look.up + self.head[1] - deg(1.0) - 0.45 * nose.clamp(0.0, 0.3));
            // He leans that way to see down past the tyre.
            let eye = seen.pos + seen.att.rotate(v3(0.17 * sin(right.clamp(-1.4, 1.4)), 0.445, 0.07));
            return Camera { eye, att: seen.att * Quat::from_heading_pitch_bank(right, up, 0.0), fov_y: deg(68.0), near: 0.05 };
        }
        // From behind, too, one looks over at it.
        let heading = self.chase.heading + look.right + 0.75 * self.head[0];
        let att = Quat::from_heading_pitch_bank(heading, (0.35 * self.chase.nose + look.up + 0.45 * self.head[1] - deg(9.0)).clamp(-1.2, 0.6), 0.0);
        let mut eye = seen.pos + V3::UP * 1.0 - att.forward() * 11.5;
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
