//! Tow a jet round the corner and into line. One drives the tug and has the jet behind him; one walks at a wing tip and may
//! say one word, which is stop.
//!
//! Twenty-five feet from everything, or ten at the wing where somebody walks; at a walk; stopped at once when anybody says
//! so; and chocks in before the bar comes off. See rules.rs for where the figures are from.

pub mod body;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod rules;
#[allow(clippy::disallowed_methods)] // the same places on every machine: worked out once, from whole numbers
pub mod spots;
pub mod walker;

use crate::couch::PLACES;
use crate::hands::Order;
use crate::land::Land;
use crate::runway::standing;
use crate::scene::voice::Voice;
use crate::scene::words::Words;
use crate::wheels::guest::Guest;
use crate::wheels::under::Solid;
use crate::wheels::{Wheels, Which, aircraft};
use body::{Part, Thing, room};
use guns_core::math::{sin_cos, sq, wrap_pi};
use guns_core::units::{deg, to_deg};
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::car::Car;
use guns_flight::car::tow::{RAPTOR, Towed, hook};
use guns_render::Camera;
use guns_render::guns_life::{Body, Country, Shape};
use guns_render::land::Visitor;
use rules::{BACK, BANG, NEAR, REACTS, ROOM, STRAIGHT, TURN, WALK, WATCHED};
use std::collections::VecDeque;
use walker::Walker;

/// How it went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Went {
    /// The nearest anything came with nobody at that wing, and with somebody: metres, what, and which part of it.
    pub nearest: (f64, &'static str, Part),
    pub watched: (f64, &'static str, Part),
    pub touches: u32,
    pub bangs: u32,
    /// Seconds faster than anybody walks.
    pub fast: f64,
    /// The nose wheel was turned past the red mark.
    pub turned: bool,
    /// The furthest it went on after "stop", metres.
    pub ran_on: f64,
    pub stops: u32,
    pub backs: u32,
    /// Of the nose wheel from the mark, metres, and of the nose from straight, degrees.
    pub off: (f64, f64),
    /// The bar came off before the chocks were in, and it rolled so far.
    pub rolled: f64,
}

impl Went {
    pub fn kept_the_rule(&self) -> bool {
        self.nearest.0 >= ROOM && self.watched.0 >= WATCHED && self.touches == 0 && !self.turned && self.rolled == 0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Towing,
    /// It stands on its mark: chocks and the bar.
    There,
    Over,
}

#[derive(Clone, Debug)]
struct Moment {
    car: Car,
    jet: Towed,
    far: f64,
}

pub struct Tow {
    pub wheels: Wheels,
    pub jet: Towed,
    before: Towed,
    shown: Towed,
    pub walker: Walker,
    pub driver: Option<usize>,
    pub by_the_wing: Option<usize>,
    people: [bool; PLACES],
    here: [bool; PLACES],
    pub devices: [Device; PLACES],
    pub stage: Stage,
    pub went: Went,
    pub voice: Voice,
    things: Vec<Thing>,
    solids: Vec<Solid>,
    line: Vec<[f64; 2]>,
    /// Somebody has said stop: how long ago, and how far it has gone since.
    pub stop: Option<(f64, f64)>,
    /// Seconds since it touched something.
    pub touch: Option<f64>,
    /// Going back ten feet: seconds of it that are left.
    back: f64,
    past: VecDeque<Moment>,
    far: f64,
    /// Where it last went wrong, and how often about there: each time it is put back further.
    wrong: (f64, f64),
    pub still: f64,
    pub chocks: bool,
    pub visitors: Vec<Visitor>,
    guest: Guest,
    /// Each part's room now, and what it is from: see [`Part::ALL`].
    pub rooms: [(f64, &'static str); 4],
    told_slow: f64,
    over: f64,
    round: [f64; 2],
}

fn fresh() -> Went {
    Went { nearest: (f64::MAX, "", Part::Nose), watched: (f64::MAX, "", Part::Nose), touches: 0, bangs: 0, fast: 0.0, turned: false, ran_on: 0.0, stops: 0, backs: 0, off: (0.0, 0.0), rolled: 0.0 }
}

impl Tow {
    pub fn new(land: &dyn Land) -> Tow {
        let heading = spots::heading(&spots::FROM);
        let main = spots::place(&spots::FROM);
        let (s, c) = sin_cos(heading);
        let ahead = RAPTOR.nose - RAPTOR.main + RAPTOR.bar + Which::Tug.make().tail + 0.12;
        let wheels = Wheels::at(Which::Tug, [main[0] + s * ahead, main[1] + c * ahead], heading, land);
        let jet = Towed::behind(&wheels.car, &RAPTOR);
        let things = spots::things();
        let solids = spots::others(land).iter().flat_map(|j| aircraft(j.kind, j.pos, j.att.forward().heading(), V3::ZERO, j.id.0)).chain(things.iter().filter(|t| t.name == "the light cart" || t.name == "the fire engine").flat_map(|t| t.lines.iter().map(|(line, thick)| {
            let d = [line[1][0] - line[0][0], line[1][1] - line[0][1]];
            Solid { heading: guns_core::math::atan2(d[0], d[1]), half: [*thick, thick + 0.5 * (sq(d[0]) + sq(d[1])).sqrt()], ..Solid::post([0.5 * (line[0][0] + line[1][0]), 0.5 * (line[0][1] + line[1][1])], *thick) }
        }))).collect();
        let line = spots::line();
        Tow {
            guest: Guest::new(Device::Pad, spots::beyond(), 1.7),
            wheels, before: jet, shown: jet, jet,
            walker: Walker::default(),
            driver: Some(0),
            by_the_wing: None,
            people: [true, false, false, false],
            here: [true, false, false, false],
            devices: [Device::None; PLACES],
            stage: Stage::Towing,
            went: fresh(),
            voice: Voice::with(Words::of(include_str!("words.txt"))),
            things, solids, line,
            stop: None, touch: None, back: 0.0, past: VecDeque::new(), far: 0.0, wrong: (-99.0, 0.0), still: 0.0, chocks: false,
            visitors: spots::visitors(false),
            rooms: [(f64::MAX, ""); 4],
            told_slow: 0.0, over: 0.0, round: [0.0; 2],
        }
    }

    pub fn again(&self, land: &dyn Land) -> Tow {
        let mut new = Tow::new(land);
        (new.driver, new.by_the_wing, new.people, new.here, new.devices) = (self.driver, self.by_the_wing, self.people, self.here, self.devices);
        new.wheels.inside = self.wheels.inside;
        new
    }

    /// Who is playing, and whose controller works. Whoever comes second walks at the wing.
    pub fn meet(&mut self, people: [bool; PLACES], here: [bool; PLACES]) {
        (self.people, self.here) = (people, here);
        for job in [&mut self.driver, &mut self.by_the_wing] {
            *job = job.filter(|i| people[*i]);
        }
        for i in (0..PLACES).filter(|i| people[*i]) {
            if self.driver == Some(i) || self.by_the_wing == Some(i) {
                continue;
            }
            if self.driver.is_none() {
                self.driver = Some(i);
            } else if self.by_the_wing.is_none() {
                self.by_the_wing = Some(i);
            }
        }
    }
    pub fn swap(&mut self) {
        (self.driver, self.by_the_wing) = (self.by_the_wing, self.driver);
    }
    pub fn many(&self) -> usize {
        self.people.iter().filter(|p| **p).count()
    }
    pub fn drives(&self) -> bool {
        self.driver.is_some_and(|i| self.here[i])
    }
    pub fn walks(&self) -> bool {
        self.by_the_wing.is_some_and(|i| self.here[i])
    }

    /// Everybody's controls, once for each picture.
    pub fn read(&mut self, all: &[Option<DeviceInput>; PLACES], land: &dyn Land) -> Vec<Order> {
        for (i, input) in all.iter().enumerate().filter_map(|(i, h)| Some((i, h.as_ref()?))) {
            if input.device != 0 {
                self.devices[i] = Device::from_u32(input.device);
            }
            let touch = self.devices[i] == Device::Touch;
            let corner = touch && input.pressed & button::A != 0 && input.touch[0] < -0.72 && input.touch[1] > 0.70;
            if i == 0 && (corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0) {
                return vec![Order::Pause];
            }
            let yes = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::ENTER | key::SPACE) != 0;
            let left = touch && input.touch[0] < 0.0;
            match self.stage {
                Stage::Over if self.over > 1.2 && yes => {
                    if self.many() > 1 {
                        self.swap();
                    }
                    *self = self.again(land);
                    return Vec::new();
                }
                Stage::There => {
                    let other = input.pressed & (button::X | button::B | button::PLAY_PAUSE) != 0 || input.keys_pressed & (key::X | key::H) != 0 || touch && yes && !left;
                    if yes && !(touch && !left) {
                        self.put_chocks();
                    } else if other {
                        self.take_the_bar_off();
                    }
                }
                _ => {}
            }
            if self.by_the_wing == Some(i) && self.stage == Stage::Towing {
                self.walker.read(input);
                if yes && self.touch.is_none() {
                    self.say_stop();
                }
            }
        }
        if self.stage != Stage::Towing {
            self.wheels.rest();
            return Vec::new();
        }
        if let Some(input) = self.driver.and_then(|i| all[i]) {
            self.wheels.device = Device::from_u32(input.device);
            self.wheels.hands.read(&input);
            self.round = self.wheels.hands.look;
            let remote = self.wheels.device == Device::Remote;
            if input.pressed & (button::R3 | if remote { 0 } else { button::PLAY_PAUSE }) != 0 || input.keys_pressed & key::C != 0 {
                return vec![Order::ChangeView];
            }
            if (input.pressed & if remote { button::PLAY_PAUSE } else { button::Y } != 0 || input.keys_pressed & key::R != 0) && self.can_go_back() {
                self.go_back();
            }
            self.wheels.hoots = input.buttons & button::X != 0 || input.keys & key::H != 0;
        }
        Vec::new()
    }

    pub fn rest(&mut self) {
        self.wheels.rest();
    }

    pub fn is_still(&self) -> bool {
        self.wheels.car.vel.length() < 0.06 && self.jet.speed.abs() < 0.06
    }
    /// Standing, with somewhere to go back to.
    pub fn can_go_back(&self) -> bool {
        self.stage == Stage::Towing && self.touch.is_none() && self.back <= 0.0 && self.is_still() && self.far > 1.0
    }
    fn go_back(&mut self) {
        self.went.backs += 1;
        self.back = 0.7;
        self.stop = None;
    }

    fn say_stop(&mut self) {
        if self.stop.is_some() || self.is_still() {
            return;
        }
        self.went.stops += 1;
        self.stop = Some((0.0, 0.0));
        self.walker.stops();
        self.voice.now("stop", &[], "", false);
    }

    fn put_chocks(&mut self) {
        if !self.chocks {
            self.chocks = true;
            self.jet.speed = 0.0;
            self.voice.now("chocks", &[], "", false);
            if !self.jet.hooked {
                self.finish();
            }
        }
    }
    fn take_the_bar_off(&mut self) {
        if self.jet.hooked {
            self.jet.hooked = false;
            if self.chocks {
                self.finish();
            } else {
                self.voice.now("rolls", &[], "", false);
            }
        }
    }
    fn finish(&mut self) {
        self.stage = Stage::Over;
        self.over = 0.0;
        let n = self.jet.place(&RAPTOR, 0.0, RAPTOR.nose);
        let mark = spots::place(&spots::MARK);
        self.went.off = ((sq(n[0] - mark[0]) + sq(n[1] - mark[1])).sqrt(), to_deg(wrap_pi(self.jet.heading - spots::heading(&spots::MARK))));
    }

    /// The nose wheel from its mark, metres, and the nose from straight, degrees.
    pub fn off(&self) -> (f64, f64) {
        let n = self.jet.place(&RAPTOR, 0.0, RAPTOR.nose);
        let mark = spots::place(&spots::MARK);
        ((sq(n[0] - mark[0]) + sq(n[1] - mark[1])).sqrt(), to_deg(wrap_pi(self.jet.heading - spots::heading(&spots::MARK))))
    }

    /// One tick.
    pub fn tick(&mut self, land: &dyn Land, country: Option<&dyn Country>) {
        self.voice.step(DT);
        self.over += DT;
        self.told_slow -= DT;
        self.before = self.jet;
        if let Some(t) = &mut self.touch {
            *t += DT;
            if *t > 1.6 {
                // Everybody has looked at it, and nobody has seen anything.
                self.touch = None;
                self.go_back();
            }
        }
        if self.back > 0.0 {
            self.back -= DT;
            if self.back <= 0.0 {
                self.put_back();
            }
            self.wheels.hands.rest();
        }
        if self.stage == Stage::Over {
            return;
        }
        if !self.drives() && self.stage == Stage::Towing {
            let mut input = self.guest.input(&self.wheels);
            if self.stop.is_some() {
                input.triggers = [0.6, 0.0];
            }
            // He has feet like anybody's.
            input.triggers[1] = input.triggers[1].min(0.24);
            self.wheels.hands.read(&input);
            if self.stop.is_some_and(|(t, _)| t > 4.0) {
                self.stop = None;
            }
        }
        let late = self.stop.is_some_and(|(t, _)| t > REACTS);
        if self.touch.is_some() || self.back > 0.0 || self.stage == Stage::There {
            self.wheels.hands.rest();
        }
        self.wheels.hands.gentle = true;
        let held = if late || self.touch.is_some() || self.stage == Stage::There && self.jet.hooked { 1.0 } else { 0.0 };
        let slope = if self.jet.hooked || self.chocks { 0.0 } else { -0.16 };
        self.wheels.car.pulled = self.jet.step(&RAPTOR, &self.wheels.car, held, slope);
        self.wheels.tick(land, country, &self.solids);
        if self.jet.bang > BANG {
            self.went.bangs += 1;
            self.wheels.knock = (1.6, 0.0);
        }
        self.went.rolled += if self.jet.hooked { 0.0 } else { self.jet.speed.abs() * DT };
        if !self.jet.hooked && self.went.rolled > 4.0 {
            // The man in the cockpit has found the pedal.
            self.jet.speed = 0.0;
            self.chocks = true;
            self.finish();
            return;
        }
        self.watch();
    }

    fn watch(&mut self) {
        self.rooms = Part::ALL.map(|p| room(&self.jet, &RAPTOR, p, &self.things));
        let speed = self.jet.speed.abs();
        if let Some((since, far)) = &mut self.stop {
            *since += DT;
            *far += speed * DT;
            self.went.ran_on = self.went.ran_on.max(*far);
            // It is over when it stands, and somebody means to go on.
            if speed < 0.05 && *since > 1.5 && self.wheels.hands.goes() {
                self.stop = None;
            }
        }
        self.walker.tick(self.walks(), &self.rooms, speed);
        for (k, part) in Part::ALL.into_iter().enumerate() {
            let (far, what) = self.rooms[k];
            let watched = self.walker.is_at(part);
            let least = if watched { &mut self.went.watched } else { &mut self.went.nearest };
            if far < least.0 {
                *least = (far, what, part);
            }
            // The game's own walker sees what is by him, and says it in time.
            if !self.walks() && watched && far < WATCHED + 0.35 + 0.45 * speed && speed > 0.1 && self.touch.is_none() && self.closes(part, k) {
                self.say_stop();
            }
            if far <= 0.0 && self.touch.is_none() && self.back <= 0.0 && self.stage == Stage::Towing {
                self.went.touches += 1;
                self.touch = Some(0.0);
                self.jet.speed = 0.0;
                self.wheels.car.vel = V3::ZERO;
                self.wheels.knock = (3.0, 0.0);
                self.voice.hush();
                self.visitors = spots::visitors(what == "the light cart");
            }
        }
        if self.wheels.car.hit > 0.5 && self.touch.is_none() && self.back <= 0.0 {
            // The tug itself has run into something.
            self.went.touches += 1;
            self.touch = Some(0.0);
            self.jet.speed = 0.0;
        }
        if speed > WALK * 1.15 && self.stage == Stage::Towing {
            self.went.fast += DT;
            if self.told_slow <= 0.0 {
                self.told_slow = 7.0;
                self.voice.now("slow", &[], "", false);
            }
        }
        let folded = to_deg(self.jet.wheel.abs());
        if folded > TURN {
            self.went.turned = true;
            self.say_stop();
        }
        if folded > TURN + 12.0 && self.touch.is_none() && self.back <= 0.0 && self.stage == Stage::Towing {
            // Any further and something breaks.
            self.touch = Some(0.8);
            self.jet.speed = 0.0;
            self.wheels.car.vel = V3::ZERO;
        }
        self.still = if self.is_still() { self.still + DT } else { 0.0 };
        self.far += speed * DT;
        if self.past.back().is_none_or(|m| (m.far - self.far).abs() > 0.2) && self.touch.is_none() {
            self.past.push_back(Moment { car: self.wheels.car.clone(), jet: self.jet, far: self.far });
            if self.past.len() > 400 {
                self.past.pop_front();
            }
        }
        let (far, turned) = self.off();
        if self.stage == Stage::Towing && self.still > 0.9 && far < NEAR && turned.abs() < STRAIGHT {
            self.stage = Stage::There;
            self.stop = None;
        }
    }

    /// The room there is getting less.
    fn closes(&self, part: Part, k: usize) -> bool {
        let mut soon = self.jet;
        let (s, c) = sin_cos(soon.heading);
        let ahead = soon.speed.signum() * 0.3;
        (soon.at[0], soon.at[1]) = (soon.at[0] + s * ahead, soon.at[1] + c * ahead);
        soon.heading += soon.wheel * ahead / (RAPTOR.nose - RAPTOR.main);
        room(&soon, &RAPTOR, part, &self.things).0 < self.rooms[k].0 - 0.02
    }

    /// Ten feet back along the way it came, everybody still in their seats.
    fn put_back(&mut self) {
        self.wrong = (self.far, if (self.far - self.wrong.0).abs() < 9.0 { self.wrong.1 + 1.0 } else { 1.0 });
        let to = self.far - BACK * self.wrong.1;
        while self.past.len() > 1 && self.past.back().is_some_and(|m| m.far > to) {
            self.past.pop_back();
        }
        if let Some(m) = self.past.back().cloned() {
            (self.jet, self.far) = (m.jet, m.far);
            self.jet.speed = 0.0;
            self.before = self.jet;
            self.wheels.put(m.car);
        }
        self.visitors = spots::visitors(false);
        self.touch = None;
    }

    /// Once for each picture.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.wheels.follow(blend, dt);
        let (a, b) = (&self.before, &self.jet);
        let mix = |x: f64, y: f64| x + (y - x) * blend;
        self.shown = *b;
        self.shown.at = [mix(a.at[0], b.at[0]), mix(a.at[1], b.at[1])];
        self.shown.heading = a.heading + wrap_pi(b.heading - a.heading) * blend;
        self.walker.follow(&self.shown, dt);
    }

    /// 1 while the picture is dark: it is being put back.
    pub fn veil(&self) -> f64 {
        if self.back > 0.0 { 1.0 - (self.back - 0.35).abs() / 0.35 } else { 0.0 }
    }

    /// From the seat, or from high up behind the jet with both its wing tips in the picture.
    pub fn camera(&self, land: &dyn Land) -> Camera {
        if self.wheels.inside && self.drives() {
            return self.wheels.camera(land);
        }
        let way = self.shown.heading + 0.55 * wrap_pi(self.wheels.car.att.forward().heading() - self.shown.heading) + 2.4 * self.round[0];
        let [x, z] = self.shown.place(&RAPTOR, 0.0, 3.2);
        let ground = land.height(x, z);
        let att = Quat::from_heading_pitch_bank(way, deg(-35.0), 0.0);
        let shake = self.touch.map_or(0.0, |t| 0.06 * guns_core::math::exp(-4.0 * t) * guns_core::math::sin(38.0 * t));
        Camera { eye: v3(x, ground + 1.0 + shake, z) - att.forward() * 27.0 + V3::UP * 1.0, att, fov_y: deg(52.0), near: 0.3 }
    }

    fn jet_frame(&self, jet: &Towed, land: &dyn Land) -> JetFrame {
        let [x, z] = jet.place(&RAPTOR, 0.0, 0.0);
        let mut frame = JetFrame { id: JetId(79), side: Side::Friend, kind: JetKind::F22, pos: v3(x, land.height(x, z) + standing(0.0), z), att: Quat::from_heading_pitch_bank(jet.heading, 0.0, 0.0), vel: V3::from_heading(jet.heading, 0.0) * jet.speed, on_ground: true, running: 0.0, ..Default::default() };
        frame.surfaces.gear = 1.0;
        frame
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        let mut frame = self.wheels.frame();
        frame.others = spots::others(land);
        frame.others.push(self.jet_frame(&self.jet, land));
        frame
    }

    pub fn bodies(&self, land: &dyn Land) -> Vec<Body> {
        let mut all = self.wheels.bodies();
        let flat = |shape, at: V3, turn: Quat, tint: [f32; 3]| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO };
        let ground = |p: [f64; 2], up: f64| v3(p[0], land.height(p[0], p[1]) + up, p[1]);
        const WHITE: [f32; 3] = [0.78, 0.78, 0.75];
        const YELLOW: [f32; 3] = [0.75, 0.46, 0.02];
        // White, because the airfield has yellow lines of its own.
        for pair in self.line.windows(2) {
            let way = V3 { x: pair[1][0] - pair[0][0], y: 0.0, z: pair[1][1] - pair[0][1] };
            all.push(flat(Shape::Line, ground(pair[0], 0.09), Quat::from_heading_pitch_bank(way.heading(), 0.0, 0.0), WHITE));
        }
        let [a, b] = spots::bar();
        for k in 0..4 {
            let p = a.lerp(b, f64::from(k) / 4.0);
            all.push(flat(Shape::Line, ground([p.x, p.z], 0.10), Quat::from_heading_pitch_bank((b - a).heading(), 0.0, 0.0), WHITE));
        }
        // The bar, from the hook to the nose wheel.
        let n = self.shown.place(&RAPTOR, 0.0, RAPTOR.nose);
        let nose = ground(n, 0.42);
        if self.shown.hooked {
            let from = self.wheels.shown_hook();
            all.push(flat(Shape::TowBar, nose, Quat::look((from - nose).unit_or(V3::FORWARD), V3::UP), [0.70, 0.42, 0.02]));
        }
        if self.chocks {
            for right in [-1.615, 1.615] {
                for (ahead, turn) in [(0.42, 0.0), (-0.42, 180.0)] {
                    let p = self.shown.place(&RAPTOR, right, RAPTOR.main + ahead);
                    all.push(flat(Shape::Chock, ground(p, 0.05), Quat::from_heading_pitch_bank(self.shown.heading + deg(turn), 0.0, 0.0), YELLOW));
                }
            }
        }
        all.extend(self.walker.body(land));
        all
    }

    pub fn hook(&self) -> V3 {
        hook(&self.wheels.car)
    }
    /// Where a part of the jet is, for a label beside it.
    pub fn tip(&self, part: Part, land: &dyn Land) -> V3 {
        let [r, a] = part.tip();
        let [x, z] = self.shown.place(&RAPTOR, r, a);
        v3(x, land.height(x, z) + 2.0, z)
    }
}
