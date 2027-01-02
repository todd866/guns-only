//! Getting about on foot, and in and out of things: a person, his truck, and the places that something happens at. An errand
//! says which of them, and in what order. The errands are text files: see errand.rs.
//!
//! Something happens at a [`Point`]: there is a place, a line on the screen, and an outcome, and one button for all of them.

pub mod check;
pub mod day;
pub mod errand;
pub mod gate;
pub mod guest;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod person;
mod round;

use crate::glass::Glass;
use crate::hands::Order;
use crate::land::Land;
use crate::wheels::guest::by_road;
use crate::wheels::under::{Near, Solid};
use crate::wheels::{self, Wheels, Which};
use errand::{By, Errand, Gives, How, Place};
use gate::Gate;
use guns_core::math::{lag, sin, sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_render::Camera;
use guns_render::guns_life::{Body, Country, Puff};
use hands::{Hands, Press};
use person::Person;

/// What comes of the button here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    ShowCard(usize),
    GetOut,
    GetIn,
    /// This leg is done.
    Arrive,
}

/// Somewhere that something can be done, for whoever is near enough to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: V3,
    pub reach: f64,
    pub prompt: &'static str,
    pub outcome: Outcome,
}

/// What somebody has done with his own hands, for the first few hints.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tried {
    pub walked: bool,
    pub drove: bool,
}

pub struct Foot {
    pub errand: Errand,
    /// Which of its legs.
    pub leg: usize,
    pub truck: Wheels,
    pub drives: bool,
    pub person: Person,
    before: Person,
    shown: Person,
    pub hands: Hands,
    pub gates: Vec<Gate>,
    /// Those of them that are on the way there.
    asked: Vec<usize>,
    near: Near,
    parked: Vec<Solid>,
    /// Aircraft that wait where the flight will begin.
    waiting: Vec<JetFrame>,
    /// Places to go through on the way there by road, and the next of them.
    way: Vec<[f64; 2]>,
    next: usize,
    lost: f64,
    pub device: Device,
    pub inside: bool,
    pub time: f64,
    /// Seconds since this leg began.
    pub age: f64,
    pub tried: Tried,
    over: Option<Gives>,
    steps: i64,
    stepped: bool,
    cut: bool,
    view: View,
}

/// Where the eye is, and which way it looks.
#[derive(Clone, Copy, Debug, Default)]
struct View {
    yaw: f64,
    pitch: f64,
    /// Seconds since a hand was on it.
    left: f64,
    at: V3,
    /// How far behind him there is room.
    room: f64,
    stride: f64,
}

const BEHIND: f64 = 4.3;

fn flat(p: V3) -> [f64; 2] {
    [p.x, p.z]
}
fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

/// The aircraft that wait for him, and what else stands about.
fn stand(waiting: &[JetFrame], others: Vec<Solid>) -> Vec<Solid> {
    waiting.iter().flat_map(|j| wheels::aircraft(j.kind, j.pos, j.att.forward().heading(), V3::ZERO, j.id.0)).chain(others).collect()
}

impl Foot {
    /// `waiting` are the aircraft that stand where the errand ends.
    pub fn new(errand: Errand, waiting: Vec<JetFrame>, land: &dyn Land) -> Foot {
        let from = &errand.from;
        let mut truck = Wheels::at(Which::Truck, from.at, deg(from.heading_deg), land);
        let mut person = Person::at(from.at, deg(from.heading_deg), land);
        let drives = errand.legs[0].0 == By::Truck;
        if !drives {
            // It stands beside him, for whenever it is wanted.
            let ahead = V3::from_heading(person.heading, 0.0);
            let [x, z] = flat(person.pos + v3(ahead.z, 0.0, -ahead.x) * 2.6);
            truck = Wheels::at(Which::Truck, [x, z], person.heading, land);
        } else {
            person.pos = truck.car.pos;
        }
        let mut foot = Foot {
            gates: errand::all_places().iter().filter(|p| p.how == How::Gate).map(|p| Gate::new(p, land)).collect(),
            parked: stand(&waiting, wheels::parked()),
            view: View { yaw: person.heading, pitch: deg(-6.0), left: 9.0, at: person.pos, room: BEHIND, stride: 0.0 },
            before: person,
            shown: person,
            errand,
            leg: 0,
            truck,
            drives,
            person,
            hands: Hands::default(),
            asked: Vec::new(),
            near: Near::default(),
            waiting,
            way: Vec::new(),
            next: 0,
            lost: 0.0,
            device: Device::None,
            inside: false,
            time: 0.0,
            age: 0.0,
            tried: Tried::default(),
            over: None,
            steps: 0,
            stepped: false,
            cut: true,
        };
        foot.find_the_way(land);
        foot
    }

    /// The next thing to do, from wherever he and the truck are now.
    pub fn goes_on(&mut self, errand: Errand, land: &dyn Land) {
        (self.errand, self.leg, self.age, self.over) = (errand, 0, 0.0, None);
        self.asked.clear();
        self.gates.iter_mut().for_each(|g| g.seen = false);
        self.find_the_way(land);
    }
    /// The truck was left here.
    pub fn leave_the_truck(&mut self, at: &Place, land: &dyn Land) {
        if !self.drives {
            self.truck = Wheels::at(Which::Truck, at.at, deg(at.heading_deg), land);
        }
    }
    /// He is to drive, and has yet to get in.
    fn wants_the_truck(&self) -> bool {
        !self.drives && self.by() == By::Truck
    }

    /// These stand about today, and nothing else but the aircraft that wait for him.
    pub fn stand_among(&mut self, all: Vec<Solid>) {
        self.parked = stand(&self.waiting, all);
        // His truck hears of them from him.
        self.truck.stand_among(Vec::new());
    }

    /// From its beginning.
    pub fn again(self, land: &dyn Land) -> Foot {
        Foot { inside: self.inside, device: self.device, tried: self.tried, ..Foot::new(self.errand, self.waiting, land) }
    }

    /// Seconds that the words of it stay, and nobody talks over them.
    pub fn told_for(&self) -> f64 {
        if self.errand.gives == Gives::Step { 5.0 } else { 12.0 }
    }

    pub fn goal(&self) -> &Place {
        &self.errand.legs[self.leg.min(self.errand.legs.len() - 1)].1
    }
    fn by(&self) -> By {
        self.errand.legs[self.leg.min(self.errand.legs.len() - 1)].0
    }
    /// Where he is, on foot or at the wheel.
    pub fn here(&self) -> V3 {
        if self.drives { self.truck.car.pos } else { self.person.pos }
    }

    fn find_the_way(&mut self, land: &dyn Land) {
        self.next = 0;
        self.way = match land.built().filter(|_| self.by() == By::Truck) {
            Some(built) => by_road(&built.roads, flat(self.here()), self.goal().at),
            None => Vec::new(),
        };
        // The search begins where roads meet, which may be behind him.
        let here = flat(self.here());
        let nearest = (0..self.way.len().min(60)).min_by(|a, b| apart(self.way[*a], here).total_cmp(&apart(self.way[*b], here)));
        self.way.drain(..nearest.map_or(0, |k| (k + 1).min(self.way.len())));
        self.way.push(self.goal_at());
        let through = |g: &Gate| self.way.windows(2).any(|p| { let [a, b] = [0, 1].map(|k| g.place(v3(p[k][0], 0.0, p[k][1]))); a[0] >= 0.0 && b[0] < 0.0 && a[1].abs() < 12.0 });
        let on: Vec<usize> = (0..self.gates.len()).filter(|k| !self.asked.contains(k) && through(&self.gates[*k])).collect();
        self.asked.extend(on);
    }

    /// He has gone round a gate and not through it. Nobody stops him, and nothing is done until he has been back.
    pub fn slipped_by(&self) -> Option<&Gate> {
        self.asked.iter().map(|k| &self.gates[*k]).find(|g| !g.seen && g.place(self.here())[0] < -2.0)
    }

    /// Where to go next: a little way on along the road, or on foot straight there or round what is in between.
    pub fn ahead(&self) -> [f64; 2] {
        if let Some(gate) = self.slipped_by() {
            return flat(gate.guard());
        }
        if self.wants_the_truck() {
            return flat(self.truck.car.pos);
        }
        if !self.drives {
            let here = self.here();
            let stands = self.near.solids.iter().chain(&self.parked).copied().chain(std::iter::once(self.truck_stands()));
            return round::first(flat(here), self.goal_at(), stands.filter(|s| s.top > here.y + 0.4));
        }
        let far = 30.0 + 2.0 * self.truck.car.vel.length();
        let here = flat(self.here());
        let on = |p: &&[f64; 2]| apart(**p, here) > far;
        self.way[self.next.min(self.way.len() - 1)..].iter().find(on).copied().unwrap_or(self.goal_at())
    }
    /// Metres to the end of this leg.
    pub fn left(&self) -> f64 {
        if self.wants_the_truck() {
            return apart(flat(self.here()), flat(self.truck.car.pos));
        }
        let next = self.next.min(self.way.len() - 1);
        apart(flat(self.here()), self.way[next]) + self.way[next..].windows(2).map(|p| apart(p[0], p[1])).sum::<f64>()
    }

    /// Metres to a line where he is to stop and show his card, if there is one before him.
    pub fn line_ahead(&self) -> Option<f64> {
        let nose = if self.drives { self.truck.car.place(0.0, 0.0, self.truck.car.make.nose) } else { self.here() };
        self.gates.iter().filter(|g| g.wants_a_card()).map(|g| g.place(nose)).find(|[before, right]| (0.0..70.0).contains(before) && right.abs() < 12.0).map(|[before, _]| before)
    }
    /// How far to the right of where he faces the next bit of the way is, radians.
    pub fn aside(&self) -> f64 {
        let [x, z] = self.ahead();
        let faces = if self.drives { self.truck.car.att.forward().heading() } else { self.view.yaw };
        wrap_pi((v3(x, 0.0, z) - self.here()).heading() - faces)
    }
    /// What the button does now: at the wheel only once it stands.
    pub fn offered(&self) -> Option<Point> {
        self.point().filter(|_| !self.drives || self.truck.car.vel.length() < 0.6)
    }

    /// What can be done here and now.
    pub fn point(&self) -> Option<Point> {
        let here = self.here();
        for (k, gate) in self.gates.iter().enumerate() {
            let [before, right] = gate.place(if self.drives { self.truck.car.place(0.0, 0.0, self.truck.car.make.nose) } else { here });
            let near = right > -0.8 && right < 6.5 && if self.drives { (0.2..9.0).contains(&before) } else { (0.2..5.0).contains(&before) };
            let back = !gate.seen && self.asked.contains(&k) && (gate.guard() - here).flat().length() < 6.0;
            if (near || back) && gate.wants_a_card() {
                return Some(Point { at: gate.guard(), reach: 9.0, prompt: "SHOW YOUR ID", outcome: Outcome::ShowCard(k) });
            }
        }
        if self.drives {
            // At a gate that is about to open nobody gets out.
            let busy = self.gates.iter().any(|g| { let [before, right] = g.place(here); before.abs() < 14.0 && right.abs() < 7.0 && !g.wants_a_card() });
            return (!busy).then_some(Point { at: here, reach: 0.0, prompt: "GET OUT", outcome: Outcome::GetOut });
        }
        let goal = self.goal();
        let at = self.goal_at();
        if self.slipped_by().is_none() && self.by() == By::Foot && goal.how != How::Road && apart(flat(here), at) < 2.4 {
            let prompt = match goal.how {
                How::Jet => "CLIMB IN",
                How::Door => "GO IN",
                _ => "HERE",
            };
            return Some(Point { at: v3(at[0], here.y, at[1]), reach: 2.4, prompt, outcome: Outcome::Arrive });
        }
        let m = self.truck.car.make;
        let body = Solid { half: [0.5 * m.wide + 1.5, 0.5 * (m.nose + m.tail) + 0.6], ..self.truck_stands() };
        body.holds(here).map(|_| Point { at: self.truck.car.pos, reach: 1.5, prompt: "GET IN", outcome: Outcome::GetIn })
    }

    /// Where exactly one goes: to a jet it is the ladder, on the left of its nose.
    pub fn goal_at(&self) -> [f64; 2] {
        let goal = self.goal();
        if goal.how == How::Jet { flat(v3(goal.at[0], 0.0, goal.at[1]) + Quat::from_heading_pitch_bank(deg(goal.heading_deg), 0.0, 0.0).rotate(v3(-2.0, 0.0, 5.0))) } else { goal.at }
    }

    /// What is near enough to walk into, for tests.
    pub fn solids_near(&self) -> impl Iterator<Item = &Solid> {
        self.near.solids.iter().chain(&self.parked)
    }

    fn truck_stands(&self) -> Solid {
        let car = &self.truck.car;
        let p = car.place(0.0, 0.0, 0.5 * (car.make.nose - car.make.tail));
        Solid { at: flat(p), heading: car.att.forward().heading(), half: [0.5 * car.make.wide, 0.5 * (car.make.nose + car.make.tail)], top: car.floor().y + 1.9, vel: V3::ZERO, who: 0 }
    }

    fn do_it(&mut self, land: &dyn Land) {
        let Some(point) = self.point() else { return };
        match point.outcome {
            Outcome::ShowCard(k) => self.gates[k].show(),
            Outcome::GetOut => self.get_out(land),
            Outcome::GetIn => {
                (self.drives, self.stepped) = (true, true);
                self.truck.put(self.truck.car.clone());
                self.cut = true;
            }
            Outcome::Arrive => self.arrive(land),
        }
    }

    fn get_out(&mut self, land: &dyn Land) {
        let car = &self.truck.car;
        let heading = car.att.forward().heading();
        // By his own door, or by the other if there is something against it.
        let side = |k: f64| car.place(k * (0.5 * car.make.wide + 0.5), 0.0, 0.1);
        let free = |p: &V3| !self.near.solids.iter().chain(&self.parked).any(|s| s.top > p.y && Solid { half: s.half.map(|h| h + person::ROUND), ..*s }.holds(*p).is_some());
        let at = Some(side(-1.0)).filter(free).unwrap_or(side(1.0));
        let stride = self.person.stride;
        self.person = Person::at(flat(at), heading, land);
        self.person.stride = stride;
        self.person.pos.y = car.floor().y;
        self.before = self.person;
        self.shown = self.person;
        self.view = View { yaw: heading, pitch: deg(-6.0), left: 9.0, at: self.person.pos, room: BEHIND, stride: 0.0 };
        (self.drives, self.cut, self.stepped) = (false, true, true);
        self.truck.rest();
        // Near enough is there: nobody parks to the metre.
        if self.slipped_by().is_none() && self.by() == By::Truck && apart(flat(self.person.pos), self.goal().at) < 45.0 {
            self.arrive(land);
        }
    }

    fn arrive(&mut self, land: &dyn Land) {
        if self.leg + 1 < self.errand.legs.len() {
            self.leg += 1;
            self.age = 0.0;
            self.find_the_way(land);
        } else {
            self.over = Some(self.errand.gives);
        }
    }

    /// What comes of it, once, when it is over.
    pub fn take_over(&mut self) -> Option<Gives> {
        self.over.take()
    }
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }
    /// A foot has come down since the last picture, or a door has been shut.
    pub fn take_step(&mut self) -> [bool; 2] {
        let step = (self.person.stride / std::f64::consts::PI) as i64;
        let fell = step != std::mem::replace(&mut self.steps, step) && !self.drives;
        [fell, std::mem::take(&mut self.stepped)]
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, wide: f32, glass: Option<Glass>, land: &dyn Land, dt: f64) -> Vec<Order> {
        let corner = Device::from_u32(input.device) == Device::Touch && input.pressed & button::A != 0 && input.touch[0] < -0.72 && input.touch[1] > 0.70;
        if corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if input.keys_pressed & key::R != 0 {
            return vec![Order::Restart];
        }
        if input.device != 0 {
            self.device = Device::from_u32(input.device);
        }
        // In the truck that button of the remote is the brake.
        let view = if self.drives && self.device == Device::Remote { 0 } else { button::PLAY_PAUSE };
        if input.pressed & (button::R3 | view) != 0 || input.keys_pressed & key::C != 0 {
            return vec![Order::ChangeView];
        }
        let still = !self.drives || self.truck.car.vel.length() < 0.6;
        let mut press = self.hands.read(input, still, dt);
        if self.device == Device::Touch && input.pressed & button::A != 0 {
            let on = page::places(wide, glass).iter().position(|a| crate::glass::under(a, wide, input));
            press = match on {
                Some(0) if still => Some(Press::Tap),
                Some(1) => Some(Press::Held),
                _ => None,
            };
        }
        match press {
            Some(Press::Tap) => self.do_it(land),
            Some(Press::Held) => self.over = Some(if self.errand.gives == Gives::Step { Gives::Straight } else { self.errand.gives }),
            None => {}
        }
        if self.drives {
            // There is one truck, so the button for the other vehicle does nothing.
            // And on a remote one button does what the screen says and drives off, so while it says something it does not.
            let says = if self.point().is_some() { button::CLICK } else { 0 };
            self.truck.read(&DeviceInput { pressed: input.pressed & !(button::Y | says), keys_pressed: input.keys_pressed & !key::X, ..*input }, land)
        } else {
            Vec::new()
        }
    }

    pub fn rest(&mut self) {
        self.hands.rest();
        self.truck.rest();
    }

    pub fn tick(&mut self, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) {
        self.time += DT;
        self.age += DT;
        let here = self.here();
        self.near.look(here, land);
        for gate in &mut self.gates {
            gate.tick(here, others);
        }
        let mut solids: Vec<Solid> = others.to_vec();
        solids.extend(self.gates.iter().flat_map(Gate::solids));
        solids.extend(&self.parked);
        self.before = self.person;
        self.shown = self.person;
        if self.drives {
            self.truck.tick(land, country, &solids);
            // A place on the way is only gone by.
            let next = self.errand.legs.get(self.leg + 1);
            if self.by() == By::Truck && next.is_some_and(|l| l.0 == By::Truck) && self.slipped_by().is_none() && apart(flat(self.truck.car.pos), self.goal().at) < 25.0 {
                self.arrive(land);
            }
            self.tried.drove |= self.truck.car.vel.length() > 3.0;
            self.person.pos = self.truck.car.pos;
            self.before = self.person;
        self.shown = self.person;
        } else {
            solids.push(self.truck_stands());
            // Alone with one stick he turns with it, and with two he looks with the other.
            let wants = person::turned(self.hands.stick, self.view.yaw);
            let wants = if self.inside && self.hands.turns { person::turned([0.0, self.hands.stick[1]], self.view.yaw) } else { wants };
            self.person.tick(wants, &self.near, &solids, land, country);
            self.tried.walked |= self.person.gone > 6.0;
        }
        self.keep_to_the_way(land);
    }

    fn keep_to_the_way(&mut self, land: &dyn Land) {
        let here = flat(self.here());
        let to = (self.next + 12).min(self.way.len());
        if let Some(k) = (self.next..to).min_by(|a, b| apart(self.way[*a], here).total_cmp(&apart(self.way[*b], here))) {
            self.next = k;
        }
        // Somebody who goes his own way is shown another, now and then.
        let off = apart(self.way[self.next.min(self.way.len() - 1)], here);
        self.lost = if off > 60.0 && self.way.len() > 1 { self.lost + DT } else { 0.0 };
        if self.lost > 4.0 {
            self.lost = 0.0;
            self.find_the_way(land);
        }
    }

    /// Once for each picture: `blend` is how far on it is from one tick to the next.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.truck.inside = self.inside;
        if self.drives {
            return self.truck.follow(blend, dt);
        }
        let truck = self.truck_stands();
        let v = &mut self.view;
        v.at = self.before.pos.lerp(self.person.pos, blend);
        v.stride = self.before.stride + (self.person.stride - self.before.stride) * blend;
        self.shown = self.before.between(&self.person, blend);
        let [right, up] = self.hands.look;
        v.left = if right.abs() + up.abs() > 0.05 { 0.0 } else { v.left + dt };
        v.yaw = wrap_pi(v.yaw + 2.7 * right * dt);
        v.pitch = (v.pitch + 1.6 * up * dt).clamp(-1.1, 0.8);
        if self.inside {
            if self.hands.turns {
                v.yaw = wrap_pi(v.yaw + 2.1 * self.hands.stick[0] * dt);
            }
        } else if self.person.vel.length() > 0.4 && v.left > 0.8 {
            // It comes round behind him in its own time, and not when he walks towards it.
            let off = wrap_pi(self.person.heading - v.yaw);
            let away = off.abs() / std::f64::consts::PI;
            let toward = 1.0 - away * away * away;
            v.yaw = wrap_pi(v.yaw + off * toward * lag(dt, 0.9));
        }
        if v.left > 1.5 {
            v.pitch += (deg(if self.inside { -2.0 } else { -7.0 }) - v.pitch) * lag(dt, 1.2);
        }
        // No nearer to a wall than this.
        let back = V3::from_heading(v.yaw, 0.0) * -1.0;
        let walls = || self.near.solids.iter().chain(std::iter::once(&truck));
        let free = (1..=9).map(|k| f64::from(k) * BEHIND / 9.0).take_while(|d| { let p = v.at + back * (d + 0.3) + V3::UP * 1.6; !walls().any(|s| s.top > p.y && s.holds(p).is_some()) }).last().unwrap_or(0.5);
        v.room = if free < v.room { free } else { v.room + (free - v.room) * lag(dt, 0.5) };
    }

    pub fn camera(&self, land: &dyn Land) -> Camera {
        if self.drives {
            return self.truck.camera(land);
        }
        let v = &self.view;
        let att = Quat::from_heading_pitch_bank(v.yaw, v.pitch, 0.0);
        if self.inside {
            let bob = 0.022 * (self.person.vel.length() / person::RUN).min(1.0) * sin(2.0 * v.stride);
            return Camera { eye: v.at + V3::UP * (person::EYES + bob), att, fov_y: deg(64.0), near: 0.08 };
        }
        let side = att.right() * (0.42 * (v.room / BEHIND));
        let mut eye = v.at + V3::UP * 1.72 + side - att.forward() * v.room;
        eye.y = eye.y.max(land.height(eye.x, eye.z) + 0.35);
        Camera { eye, att, fov_y: deg(56.0), near: 0.12 }
    }

    pub fn frame(&self) -> Frame {
        if self.drives {
            return Frame { others: self.waiting.clone(), ..self.truck.frame() };
        }
        let p = &self.person;
        let player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::Car,
            pos: p.pos + V3::UP * 0.9,
            vel: p.vel,
            att: Quat::from_heading_pitch_bank(p.heading, 0.0, 0.0),
            agl: 0.9,
            tas: p.vel.length(),
            power: 0.0,
            on_ground: true,
            ..Default::default()
        };
        Frame { time: self.time, player, others: self.waiting.clone(), ..Default::default() }
    }

    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        self.truck.puffs(eye, land)
    }

    pub fn bodies(&self) -> Vec<Body> {
        self.bodies_with_cab(false)
    }

    pub(crate) fn bodies_with_cab(&self, textured_cab: bool) -> Vec<Body> {
        // Nobody sits in it while he walks.
        let mut all = self.truck.errand_truck_cab(self.drives, textured_cab);
        let here = self.here();
        all.extend(self.gates.iter().filter(|g| (g.guard() - here).length() < 900.0).flat_map(Gate::bodies));
        // With a wall at his back the eye is nearly in his head.
        if !self.drives && !self.inside && self.view.room > 1.3 {
            all.push(self.shown.body());
        }
        all
    }
}
