//! A small drone, flown by hand in and round one hangar. Somebody lends it for a go: in through the gap in the doors, round
//! behind a parked jet, out by the side door and down on a toolbox. To fly it into something costs nothing.
//!
//! [`Flown`] is one of them with whoever flies it, and [`Practice`] is the hangar with one of those in it. Nothing here
//! minds who asks: a hand, a script and a computer all come down to one [`Ask`] a tick, and a second one would be a second
//! `Flown` in the same [`Room`]. There is one: the blue one, which a [`Racer`] flies round the same way. [`Room::clear`] tells what stands between two places, for an eye that follows and for a
//! picture that has to come by radio.

pub mod course;
pub mod guest;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod racer;
pub mod room;

use crate::hands::Order;
use crate::land::Land;
use course::{PARTS, Part, WAY};
use guns_core::math::{lag, sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::quad::{Ask, FEET, Quad, ROUND};
use guns_render::Camera;
use guns_render::guns_life::{Body, Shape};
use guns_render::models::living::hangar::{BACK, FRONT, HALF, TOOLBOX};
use hands::Hands;
use racer::Racer;
use room::{CHEST, JET, LENDER, Room};

/// The middle of the hangar's floor, on the long ramp between those who are parked there, and which way its doors are. There
/// is none in that place.
pub const STANDS: ([f64; 2], f64) = ([-35_230.0, -6_501.0], 270.0);

/// It breaks when it meets something faster than this, m/s. Slower, its rings take it.
const BREAKS: f64 = 3.4;
/// Seconds that a new one waits.
const FRESH: f64 = 0.35;
/// What is still the ground, on a slope.
const LEVEL: f64 = 0.8;

/// What happened in a tick, for the sound and for the hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Passed,
    Bumped(f64),
    Broke,
    Down,
}

/// One of them, and how far whoever flies it has come.
#[derive(Clone, Debug)]
pub struct Flown {
    pub quad: Quad,
    before: Quad,
    pub hands: Hands,
    /// He holds it up himself, and it keeps nothing level for him.
    pub by_hand: bool,
    /// Stands on something with its motors off.
    pub stands: bool,
    /// Going up from there to this height by itself.
    rises: Option<f64>,
    /// Which of the parts is next. After the last it is over.
    pub next: usize,
    /// Seconds since it left the chest, and what they were when the last part was done.
    pub clock: f64,
    /// It as it was then, to begin again from.
    kept: (Quad, f64),
    pub broke: u32,
    /// Seconds since that.
    pub since: f64,
    /// Seconds that it has stood where it was to land.
    down: f64,
    /// Metres higher than it would be for one thumb, while that is asked for.
    over: f64,
    pub events: Vec<Event>,
    /// How far round each propeller is.
    blades: [f64; 4],
}

impl Flown {
    /// On its chest, facing the doors.
    pub fn new(room: &Room) -> Flown {
        let quad = Quad::new(room.out(CHEST + V3::UP * (f64::from(TOOLBOX[1][1]) + FEET)), room.att.forward().heading() + deg(218.0));
        Flown { quad, before: quad, hands: Hands::default(), by_hand: false, stands: true, rises: None, next: 0, clock: 0.0, kept: (quad, 0.0), broke: 0, since: 99.0, down: 0.0, over: 0.0, events: Vec::new(), blades: [0.0; 4] }
    }
    /// The same again, with the same hands.
    fn anew(&mut self, room: &Room) {
        *self = Flown { hands: self.hands, by_hand: self.by_hand, broke: self.broke, ..Flown::new(room) };
    }

    pub fn part(&self) -> Option<Part> {
        PARTS.get(self.next).copied()
    }
    pub fn is_over(&self) -> bool {
        self.next >= PARTS.len()
    }

    /// What the hands come to.
    fn ask(&mut self, room: &Room) -> Ask {
        // A stick that is still held over from the last one does not send this one after it.
        let w = if self.since < FRESH { hands::Wish { thrust: if self.stands { 0.0 } else { 0.5 }, ..Default::default() } } else { self.hands.wish };
        if self.stands {
            // Any push is meant to fly, and one that only holds it down is not.
            let up = if self.by_hand { w.thrust > 0.15 } else { w.climb > 0.05 || w.climb == 0.0 && w.right.abs() + w.ahead.abs() + w.turn.abs() > 0.0 };
            if !up {
                return Ask::Off;
            }
            if self.is_over() {
                self.anew(room);
            }
            self.stands = false;
            self.rises = (!self.by_hand).then_some(self.quad.pos.y + 0.7);
            self.quad.let_go();
        }
        if self.by_hand {
            return Ask::Rates { roll: w.right, pitch: -w.ahead, turn: w.turn, thrust: w.thrust };
        }
        let (mut right, mut ahead, mut climb, mut turn) = (w.right, w.ahead, w.climb, w.turn);
        if self.hands.thumb {
            // The nose goes where the thumb points, and a little of it goes sideways at once.
            (right, ahead, turn) = (0.22 * w.right, 0.62 * w.ahead, 0.80 * w.right);
            self.over = (self.over + if climb > 0.0 { 3.0 } else { -1.6 } * DT).clamp(0.0, 5.0);
            climb = climb.min(0.0);
            // Let go beside the chest, it finds the middle of it by itself: one thumb has nothing to do that with.
            if self.part() == Some(Part::Land) && self.hands.idle() {
                let to = room.out(Part::Land.at()) - self.quad.pos;
                if to.flat().length() < 1.6 {
                    let along = V3::from_heading(self.quad.heading(), 0.0);
                    (right, ahead) = (0.13 * to.dot(v3(along.z, 0.0, -along.x)), 0.13 * to.dot(along));
                }
            }
            if climb == 0.0 {
                climb = (1.1 * (self.height(room) - self.quad.pos.y)).clamp(-0.55, 0.8);
            }
        }
        if let Some(to) = self.rises {
            climb = climb.max(0.5);
            if self.quad.pos.y > to {
                self.rises = None;
            }
        }
        Ask::Go { right, ahead, climb, turn }
    }

    /// How high it is kept for somebody with one thumb: as the next part wants it, and over the chest down to it.
    fn height(&self, room: &Room) -> f64 {
        let Some(part) = self.part() else { return self.quad.pos.y };
        let off = (room.own(self.quad.pos) - part.at()).flat().length();
        let lands = part == Part::Land && off < 0.30 && self.hands.idle();
        room.at.y + if lands { 0.6 } else { part.height() } + self.over
    }

    pub fn tick(&mut self, room: &Room, air: V3) {
        let ask = self.ask(room);
        self.go(room, air, ask);
    }
    /// The same for whoever has no hands. It leaves the ground on its first tick.
    fn go(&mut self, room: &Room, air: V3, ask: Ask) {
        self.before = self.quad;
        self.since += DT;
        if self.stands {
            self.quad.step(&Ask::Off, V3::ZERO, FEET);
        } else {
            let air = if room.indoors(self.quad.pos) { V3::ZERO } else { air };
            self.quad.step(&ask, air, room.under(self.quad.pos));
            if !self.is_over() {
                self.clock += DT;
            }
        }
        let mut rests = false;
        let mut hit: f64 = 0.0;
        for b in &room.blocks {
            // It is flatter than it is wide.
            let q = b.att.unrotate(self.quad.pos - b.mid);
            let level = q.y.abs() > b.half.y && b.att.up().y > LEVEL;
            if let Some((out, deep)) = b.touch(self.quad.pos, if level { FEET } else { ROUND }) {
                let into = self.quad.bump(out, deep);
                rests |= out.y > LEVEL;
                hit = hit.max(into);
            }
        }
        if hit > BREAKS || rests && self.quad.att.up().y < 0.35 {
            return self.begin_again();
        }
        if hit > 0.5 {
            self.events.push(Event::Bumped(hit));
        }
        // On its feet, and nobody asks it to go up: the motors stop.
        let w = &self.hands.wish;
        let down = if self.by_hand { w.thrust < 0.35 } else { matches!(ask, Ask::Go { climb, .. } if climb <= 0.0) };
        if rests && !self.stands && self.rises.is_none() && down && self.quad.vel.length() < 1.5 {
            self.stands = true;
        }
        if self.stands {
            self.quad.settle();
            if !rests {
                // Nothing under it after all.
                self.stands = self.quad.vel.y > -0.6;
            }
        }
        self.come_on(room);
        for (turn, speed) in self.blades.iter_mut().zip(self.quad.speeds()) {
            *turn += speed * 170.0 * DT;
        }
        if !self.quad.pos.is_finite() || (self.quad.pos - room.at).length() > 400.0 {
            self.begin_again();
        }
    }

    /// Whether the next part is done.
    fn come_on(&mut self, room: &Room) {
        let Some(part) = self.part() else { return };
        let done = if part == Part::Land {
            let off = room.own(self.quad.pos) - part.at();
            let on = self.stands && off.x.abs() < TOOLBOX[1][0].into() && off.z.abs() < TOOLBOX[1][2].into() && off.y.abs() < 0.12;
            self.down = if on { self.down + DT } else { 0.0 };
            self.down > 0.3
        } else {
            part.passed(room.own(self.before.pos), room.own(self.quad.pos))
        };
        if done {
            self.next += 1;
            self.events.push(if self.is_over() { Event::Down } else { Event::Passed });
            // Whoever begins again from here does it at a hover, a little way on.
            let on = self.quad.vel.flat().unit_or(self.quad.att.forward().flat().unit()) * 0.3;
            self.kept = (Quad::hovering(self.quad.pos + on, self.quad.heading()), self.clock);
        }
    }

    /// As it was when the last part was done, clock and all.
    fn begin_again(&mut self) {
        (self.quad, self.clock) = self.kept;
        self.before = self.quad;
        self.stands = self.next == 0;
        self.rises = None;
        self.over = 0.0;
        self.broke += 1;
        self.since = 0.0;
        self.hands.hold();
        self.events.push(Event::Broke);
    }

    /// It in a picture between two ticks.
    fn shown(&self, blend: f64) -> Quad {
        let mut quad = self.quad;
        (quad.pos, quad.att) = (self.before.pos.lerp(quad.pos, blend), self.before.att.nlerp(quad.att, blend));
        quad
    }
}

/// Where the eye is.
#[derive(Clone, Copy, Debug)]
struct Eye {
    quad: Quad,
    yaw: f64,
    pitch: f64,
    /// How much of the way back there is room for.
    room: f64,
}
const BEHIND: V3 = v3(0.0, 0.40, -1.30);

/// The blue one and what flies it. Neither meets the other in the air.
#[derive(Clone, Debug)]
pub struct Rival {
    pub own: Flown,
    racer: Racer,
}
/// How far to the right of the middle of the chest it stands.
const BESIDE: f64 = 0.42;

impl Rival {
    pub fn new(room: &Room, racer: Racer) -> Rival {
        let mut own = Flown::new(room);
        own.quad.pos += room.att.rotate(V3::RIGHT * BESIDE);
        own.before = own.quad;
        own.kept.0 = own.quad;
        Rival { own, racer }
    }
    pub fn tick(&mut self, room: &Room, air: V3) {
        let ask = if self.own.is_over() { Ask::Off } else { self.racer.ask(&self.own, room, Part::Land.at() + V3::RIGHT * BESIDE) };
        self.own.stands &= self.own.is_over() || self.own.next + 1 == PARTS.len() && self.own.clock > 1.0;
        let broke = self.own.broke;
        self.own.go(room, air, ask);
        if self.own.broke > broke {
            self.racer.resume(self.own.next);
        }
        self.own.events.clear();
    }
}

pub struct Practice {
    pub room: Room,
    pub own: Flown,
    pub inside: bool,
    pub device: Device,
    pub time: f64,
    /// The shortest that it has taken, and whether the last was that.
    pub best: Option<f64>,
    pub is_best: bool,
    /// The one that flies itself.
    pub rival: Rival,
    /// It as it was when the last part was done: when somebody begins again from there, so does it.
    kept: Rival,
    eye: Eye,
    /// The blue one, in this picture.
    beside: Quad,
    cut: bool,
    knock: f64,
}

impl Practice {
    pub fn new(land: &dyn Land) -> Practice {
        let ([x, z], heading) = STANDS;
        let room = Room::new(v3(x, land.height(x, z), z), deg(heading));
        let own = Flown::new(&room);
        let rival = Rival::new(&room, Racer::against(None));
        let eye = Eye { quad: own.quad, yaw: own.quad.heading(), pitch: 0.0, room: 1.0 };
        Practice { beside: rival.own.quad, room, own, inside: false, device: Device::None, time: 0.0, best: None, is_best: false, kept: rival.clone(), rival, eye, cut: true, knock: 0.0 }
    }

    pub fn again(self, land: &dyn Land) -> Practice {
        let mut new = Practice { inside: self.inside, device: self.device, ..Practice::new(land) }.with_best(self.best);
        (new.own.by_hand, new.own.hands) = (self.own.by_hand, self.own.hands);
        new
    }

    /// As quick as he has been so far, and against somebody who is a little quicker.
    pub fn with_best(mut self, best: Option<f64>) -> Practice {
        self.best = best;
        self.line_up();
        self
    }
    fn line_up(&mut self) {
        self.rival = Rival::new(&self.room, Racer::against(self.best));
        self.kept = self.rival.clone();
    }
    /// Where to go now, as his drone sees it: to its right, up and ahead, metres. For the page's test.
    pub fn toward(&self) -> V3 {
        let here = self.room.own(self.own.quad.pos);
        let to = match self.own.part() {
            Some(Part::Gap) => WAY[usize::from(here.x.abs() < 0.35)],
            Some(part) => part.at() + V3::UP * if part == Part::Land { 0.6 } else { 0.0 },
            None => here,
        };
        Quat::from_heading_pitch_bank(self.own.quad.heading(), 0.0, 0.0).unrotate(self.room.att.rotate(to - here))
    }
    /// Whether he is in front of the blue one: more parts done, or nearer to the same one.
    pub fn leads(&self) -> bool {
        let to = |f: &Flown| f.part().map_or(0.0, |p| (self.room.own(f.quad.pos) - p.at()).length());
        let (own, other) = (&self.own, &self.rival.own);
        if own.is_over() && other.is_over() { own.clock < other.clock } else { own.next > other.next || own.next == other.next && to(own) < to(other) }
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Vec<Order> {
        let device = Device::from_u32(input.device);
        // A finger's tap anywhere is the menu, as it is in the air.
        if device == Device::Touch && input.pressed & button::A != 0 || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if input.keys_pressed & key::R != 0 {
            return vec![Order::Restart];
        }
        if input.device != 0 {
            self.device = device;
        }
        if input.pressed & (button::R3 | if device == Device::Remote { 0 } else { button::PLAY_PAUSE }) != 0 || input.keys_pressed & key::C != 0 {
            return vec![Order::ChangeView];
        }
        if device == Device::Pad && input.pressed & button::LEFT != 0 || input.keys_pressed & key::T != 0 {
            self.own.by_hand = !self.own.by_hand;
            self.own.hands.hold();
        }
        self.own.hands.read(input, dt);
        if matches!(device, Device::Touch | Device::Remote) {
            self.own.by_hand = false;
        }
        Vec::new()
    }

    pub fn rest(&mut self) {
        self.own.hands.rest();
    }

    pub fn tick(&mut self, air: V3) {
        self.time += DT;
        let (was_over, told) = (self.own.is_over(), self.own.events.len());
        self.own.tick(&self.room, air);
        if was_over && !self.own.is_over() {
            self.line_up();
        }
        // It waits for him to go, and goes on to the end when he has got there.
        if self.own.clock > 0.0 {
            self.rival.tick(&self.room, air);
        }
        match self.own.events.get(told..).and_then(|new| new.last()) {
            Some(Event::Passed) => self.kept = self.rival.clone(),
            Some(Event::Broke) => self.rival = self.kept.clone(),
            _ => {}
        }
        self.knock = (self.knock - 6.0 * DT).max(0.0);
    }

    /// What happened since the last picture. It is told once.
    pub fn take_events(&mut self) -> Vec<Event> {
        let all = std::mem::take(&mut self.own.events);
        for event in &all {
            match *event {
                Event::Bumped(hard) => self.knock = self.knock.max(0.25 * hard),
                Event::Broke => (self.knock, self.cut) = (1.0, true),
                Event::Down => {
                    self.is_best = self.best.is_none_or(|b| self.own.clock < b);
                    self.best = Some(self.best.map_or(self.own.clock, |b| b.min(self.own.clock)));
                }
                Event::Passed => {}
            }
        }
        all
    }
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    pub fn follow(&mut self, blend: f64, dt: f64) {
        let quad = self.own.shown(blend);
        self.beside = self.rival.own.shown(blend);
        let e = &mut self.eye;
        e.quad = quad;
        let (_, pitch, _) = quad.att.heading_pitch_bank();
        if self.cut {
            (e.yaw, e.pitch, e.room) = (quad.heading(), 0.0, 1.0);
        }
        e.yaw = wrap_pi(e.yaw + wrap_pi(quad.heading() - e.yaw) * lag(dt, 0.07));
        e.pitch += (0.30 * pitch.clamp(-0.8, 0.8) - e.pitch) * lag(dt, 0.12);
        let back = quad.pos + Quat::from_heading_pitch_bank(e.yaw, 0.0, 0.0).rotate(BEHIND);
        let free = (self.room.clear(quad.pos, back) - 0.12).clamp(0.12, 1.0);
        e.room = if free < e.room { free } else { e.room + (free - e.room) * lag(dt, 0.25) };
    }

    pub fn camera(&self) -> Camera {
        let e = &self.eye;
        if self.inside {
            // Its own eye hangs level and only leans a little with it. Flown by hand it is screwed on, and looks up a little.
            let (heading, pitch, bank) = e.quad.att.heading_pitch_bank();
            let att = if self.own.by_hand { e.quad.att * Quat::from_axis_angle(V3::RIGHT, -deg(18.0)) } else { Quat::from_heading_pitch_bank(heading, 0.35 * pitch - deg(3.0), 0.45 * bank) };
            return Camera { eye: e.quad.pos + e.quad.att.rotate(v3(0.0, 0.012, 0.125)), att, fov_y: deg(80.0), near: 0.03 };
        }
        let level = Quat::from_heading_pitch_bank(e.yaw, 0.0, 0.0);
        Camera { eye: e.quad.pos + level.rotate(BEHIND) * e.room, att: Quat::from_heading_pitch_bank(e.yaw, e.pitch - deg(9.0), 0.0), fov_y: deg(62.0), near: 0.05 }
    }

    /// For everything in the game that asks where the player is.
    pub fn frame(&self) -> Frame {
        let q = &self.own.quad;
        let player = JetFrame { id: JetId(0), side: Side::Player, kind: JetKind::Car, pos: q.pos, vel: q.vel, att: q.att, agl: q.pos.y - self.room.at.y, tas: q.vel.length(), power: 0.0, on_ground: self.own.stands, ..Default::default() };
        let mut jet = JetFrame { id: JetId(8_901), kind: JetKind::F22, pos: self.room.out(JET), att: self.room.att, agl: JET.y, running: 0.0, on_ground: true, alive: true, indoors: 0.66, ..Default::default() };
        jet.surfaces.gear = 1.0;
        jet.surfaces.signs.apart = true;
        Frame { time: self.time, player, others: vec![jet], ..Default::default() }
    }

    /// What the hands feel.
    pub fn rumble(&self) -> [f32; 2] {
        let hard = self.knock.min(1.0) as f32;
        [hard, hard.max(0.25 * self.own.quad.choke as f32)]
    }

    pub fn bodies(&self) -> Vec<Body> {
        let still = |shape, at: V3, turn: Quat, tint| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO };
        let r = &self.room;
        const WHITE: [f32; 3] = [0.62, 0.62, 0.60];
        const COAT: [f32; 3] = [0.40, 0.48, 0.05];
        let mut all = vec![still(Shape::Hangar, r.at, r.att, WHITE), still(Shape::HangarFloor, r.at, r.att, WHITE), still(Shape::Toolbox, r.out(CHEST), r.att, WHITE)];
        // Of the outside only what faces the eye: what is behind the walls would show through in thin lines.
        let eye = r.own(self.camera().eye);
        if !r.indoors(self.camera().eye) {
            all.push(still(Shape::HangarRoof, r.at, r.att, WHITE));
            let [half, back, front] = [HALF, BACK, FRONT].map(f64::from);
            for (shape, faces) in [(Shape::HangarBack, eye.z < back), (Shape::HangarLeft, eye.x < -half), (Shape::HangarRight, eye.x > half), (Shape::HangarFront, eye.z > front)] {
                if faces {
                    all.push(still(shape, r.at, r.att, WHITE));
                }
            }
        }
        // He stands and turns to watch it, with both hands in front of him.
        let to = self.eye.quad.pos - r.out(LENDER);
        let turn = Quat::from_heading_pitch_bank(to.flat().unit_or(V3::FORWARD).heading(), 0.0, 0.0);
        let breath = (0.03 * sin(1.3 * self.time)) as f32;
        all.push(Body { pose: [0.0, 0.0, 0.75 + breath, 0.75 + breath], ..still(Shape::Person, r.out(LENDER), turn, COAT) });
        const BLUE: [f32; 3] = [0.02, 0.16, 0.62];
        let shown = [(&self.beside, &self.rival.own.blades, BLUE), (&self.eye.quad, &self.own.blades, WHITE)];
        for (q, blades, tint) in shown.into_iter().take(if self.inside { 1 } else { 2 }) {
            all.push(Body { vel: q.vel, ..still(Shape::Drone, q.pos, q.att, tint) });
            for (k, turn) in blades.iter().enumerate() {
                let way = if k == 0 || k == 3 { 1.0 } else { -1.0 };
                let at = q.pos + q.att.rotate(v3(if k % 2 == 0 { -0.075 } else { 0.075 }, 0.0, if k < 2 { 0.075 } else { -0.075 }));
                all.push(Body { vel: q.vel, ..still(Shape::Blades, at, q.att * Quat::from_axis_angle(V3::UP, turn * way), WHITE) });
            }
        }
        all
    }
}
