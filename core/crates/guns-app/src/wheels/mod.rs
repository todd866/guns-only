//! Driving about on the ground, in whatever stands at the airfield with the key in it.

pub mod guest;
pub mod hands;
pub mod under;
#[allow(clippy::disallowed_methods)] // only what is seen
pub mod view;

use crate::hands::Order;
use crate::land::Land;
use guns_core::math::lerp;
use guns_core::units::deg;
use guns_core::{DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::car::makes::{PICKUP, TUG};
use guns_flight::car::{Car, Make};
use guns_render::Camera;
use guns_render::guns_life::{Body, Country, Life, Shape};
use guns_render::guns_world::base;
use under::{Near, Solid};
use view::{Follow, Ride};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Tug,
    Truck,
}

impl Which {
    pub fn make(self) -> &'static Make {
        match self {
            Which::Tug => &TUG,
            Which::Truck => &PICKUP,
        }
    }
    fn other(self) -> Which {
        match self {
            Which::Tug => Which::Truck,
            Which::Truck => Which::Tug,
        }
    }
}

/// Where they stand: on the long ramp, by the row of heavy aircraft. East, north and heading.
const STANDS: [([f64; 2], f64); 2] = [([-35_230.0, -6_440.0], 270.0), ([-35_222.0, -6_436.0], 270.0)];

/// A moment of a car, for a picture between two ticks.
#[derive(Clone, Copy, Debug, Default)]
struct Pose {
    floor: V3,
    att: Quat,
    vel: V3,
    /// Where each wheel's middle is, how it is turned and how far it has rolled.
    wheels: [(V3, f64, f64); 4],
    steer: f64,
}

impl Pose {
    fn of(car: &Car) -> Pose {
        let up = car.att.up();
        Pose { floor: car.floor(), att: car.att, vel: car.vel, wheels: car.wheels.map(|w| (w.at + up * car.make.radius, w.turned, w.rolled)), steer: car.steer }
    }
    fn between(a: &Pose, b: &Pose, t: f64) -> Pose {
        let turn = |x: f64, y: f64| x + guns_core::math::wrap_pi(y - x) * t;
        Pose {
            floor: a.floor.lerp(b.floor, t),
            att: a.att.nlerp(b.att, t),
            vel: a.vel.lerp(b.vel, t),
            wheels: std::array::from_fn(|i| (a.wheels[i].0.lerp(b.wheels[i].0, t), lerp(a.wheels[i].1, b.wheels[i].1, t), turn(a.wheels[i].2, b.wheels[i].2))),
            steer: lerp(a.steer, b.steer, t),
        }
    }
}

pub struct Wheels {
    pub which: Which,
    pub car: Car,
    pub hands: hands::Hands,
    pub near: Near,
    parked: Vec<Solid>,
    before: Pose,
    now: Pose,
    shown: Pose,
    follow: Follow,
    pub inside: bool,
    pub time: f64,
    /// How hard it last ran into something, m/s, and how long ago.
    pub knock: (f64, f64),
}

impl Wheels {
    pub fn new(which: Which, land: &dyn Land) -> Wheels {
        let (at, heading) = STANDS[which as usize];
        Wheels::at(which, at, deg(heading), land)
    }

    pub fn at(which: Which, at: [f64; 2], heading: f64, land: &dyn Land) -> Wheels {
        let car = Car::new(which.make(), at, heading, land.height(at[0], at[1]) + 0.05);
        let pose = Pose::of(&car);
        Wheels { which, car, hands: Default::default(), near: Near::default(), parked: if *land.map() == guns_render::guns_world::maps::ALASKA { parked() } else { Vec::new() }, before: pose, now: pose, shown: pose, follow: Follow::default(), inside: false, time: 0.0, knock: (0.0, 9.0) }
    }

    /// Back where it began, upright.
    pub fn again(&self, land: &dyn Land) -> Wheels {
        Wheels { inside: self.inside, ..Wheels::new(self.which, land) }
    }
    /// The other one.
    pub fn change(&mut self, land: &dyn Land) {
        let here = self.which.other();
        *self = Wheels { inside: self.inside, ..Wheels::new(here, land) };
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, land: &dyn Land) -> Vec<Order> {
        if input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if input.keys_pressed & key::R != 0 {
            return vec![Order::Restart];
        }
        self.hands.read(input);
        if input.pressed & (button::R3 | button::PLAY_PAUSE) != 0 || input.keys_pressed & key::C != 0 {
            return vec![Order::ChangeView];
        }
        if input.pressed & button::Y != 0 || input.keys_pressed & key::X != 0 {
            self.change(land);
        }
        Vec::new()
    }

    pub fn rest(&mut self) {
        self.hands.rest();
    }

    /// One tick, among these others that stand or go about on the ground.
    pub fn tick(&mut self, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) {
        self.time += guns_core::DT;
        self.knock.1 += guns_core::DT;
        self.near.look(self.car.pos, land);
        let pedals = self.hands.pedals(self.car.speed());
        let (near, high) = (&self.near, self.car.floor().y);
        self.car.step(&pedals, &|x, z| near.footing([x, z], high, land, country));
        for solid in self.near.solids.iter().chain(&self.parked).chain(others) {
            run_into(&mut self.car, solid);
        }
        if self.car.hit > 0.6 {
            self.knock = (self.car.hit, 0.0);
        }
        self.before = std::mem::replace(&mut self.now, Pose::of(&self.car));
    }

    /// Once for each picture: `blend` is how far on it is from one tick to the next.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.shown = Pose::between(&self.before, &self.now, blend);
        self.follow.follow(&self.ride(), self.hands.look, dt);
    }

    fn ride(&self) -> Ride {
        let (eye, back, up) = match self.which {
            Which::Tug => (v3(-0.40, 1.62, -0.34), 7.6, 3.0),
            Which::Truck => (v3(-0.40, 1.46, -0.22), 9.0, 3.1),
        };
        Ride { floor: self.shown.floor, att: self.shown.att, vel: self.shown.vel, eye, back, up }
    }

    pub fn camera(&self, land: &dyn Land) -> Camera {
        if self.inside { self.follow.inside(&self.ride()) } else { self.follow.behind(&self.ride(), &|x, z| land.height(x, z)) }
    }

    /// For everything in the game that asks where the player is.
    pub fn frame(&self) -> Frame {
        let car = &self.car;
        let player = JetFrame { id: JetId(0), side: Side::Player, kind: JetKind::Car, pos: car.pos, vel: car.vel, att: car.att, agl: car.make.high, tas: car.vel.length(), power: 0.0, on_ground: true, ..Default::default() };
        Frame { time: self.time, player, ..Default::default() }
    }

    /// What the hands feel: a knock, and rough ground.
    pub fn rumble(&self) -> [f32; 2] {
        let knock = (0.25 * self.knock.0 * (1.0 - 3.0 * self.knock.1).max(0.0)).min(1.0) as f32;
        let slides = self.car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max);
        [knock, knock.max((0.05 * (slides - 1.0)).clamp(0.0, 0.35) as f32)]
    }

    /// What of it is drawn.
    pub fn bodies(&self) -> Vec<Body> {
        let p = &self.shown;
        let body = |shape, at: V3, turn: Quat, tint| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: p.vel };
        let place = |right: f64, up: f64, ahead: f64| p.floor + p.att.rotate(v3(right, up, ahead));
        const YELLOW: [f32; 3] = [0.62, 0.36, 0.015];
        const WHITE: [f32; 3] = [0.60, 0.60, 0.57];
        const COAT: [f32; 3] = [0.40, 0.48, 0.05];
        let mut all = Vec::with_capacity(12);
        let (hand, tilt) = match self.which {
            Which::Tug => {
                all.push(body(Shape::OwnTug, p.floor, p.att, YELLOW));
                (place(-0.40, 1.13, 0.17), 38.0)
            }
            Which::Truck => {
                all.push(body(Shape::OwnTruck, p.floor, p.att, WHITE));
                all.push(body(if self.inside { Shape::TruckCab } else { Shape::TruckGlass }, p.floor, p.att, WHITE));
                (place(-0.40, 1.04, 0.34), 24.0)
            }
        };
        let lean = Quat::from_axis_angle(V3::RIGHT, deg(tilt));
        all.push(body(Shape::HandWheel, hand, p.att * lean * Quat::from_axis_angle(V3::FORWARD, -9.0 * p.steer), WHITE));
        if !self.inside {
            let seat = match self.which {
                Which::Tug => place(-0.40, 0.84, -0.36),
                Which::Truck => place(-0.40, 0.74, -0.34),
            };
            all.push(body(Shape::Driver, seat, p.att, COAT));
        }
        for (i, (at, turned, rolled)) in p.wheels.iter().enumerate() {
            // The outside of each is away from the car.
            let left = i % 2 == 0;
            let turn = p.att * Quat::from_axis_angle(V3::UP, *turned) * Quat::from_axis_angle(V3::RIGHT, *rolled);
            let turn = if left { turn * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { turn };
            all.push(Body { scale: self.car.make.radius as f32, ..body(Shape::RoadWheel, *at, turn, WHITE) });
        }
        all
    }
}

/// Its corners and the middles of its sides against a box, and the box's corners against it.
fn run_into(car: &mut Car, solid: &Solid) {
    let m = car.make;
    let far = solid.half[0] + solid.half[1] + m.nose + m.tail;
    if car.pos.y > solid.top + 0.5 || (car.pos.x - solid.at[0]).abs().max((car.pos.z - solid.at[1]).abs()) > far {
        return;
    }
    let corners = car.corners();
    for k in 0..4 {
        for t in [0.0, 0.5] {
            let p = corners[k].lerp(corners[(k + 1) % 4], t);
            if let Some((deep, out)) = solid.holds(p) {
                car.bump(p, out, deep, solid.vel);
            }
        }
    }
    let mine = Solid { at: { let p = car.place(0.0, 0.0, 0.5 * (m.nose - m.tail)); [p.x, p.z] }, heading: car.att.forward().heading(), half: [0.5 * m.wide, 0.5 * (m.nose + m.tail)], top: 0.0, vel: V3::ZERO, who: 0 };
    for p in solid.corners() {
        if let Some((deep, out)) = mine.holds(p) {
            car.bump(p, out * -1.0, deep, solid.vel);
        }
    }
}

/// Whoever else is on the move: jets on their way to the runway, and the traffic.
pub fn going_by(life: &Life, time: f64) -> Vec<Solid> {
    let jets = life.taxiing(time).flat_map(|j| aircraft(j.kind, j.pos, j.att.forward().heading(), j.vel, j.id.0));
    let cars = life.traffic().filter(|(shape, ..)| *shape as u8 <= Shape::Tug as u8).map(|(shape, at, vel)| {
        let long = match shape {
            Shape::Lorry | Shape::Bus | Shape::FuelTruck => 4.3,
            _ => 2.4,
        };
        let ahead = V3::from_heading(vel.heading(), 0.0) * (long * 0.55);
        Solid { at: [at.x + ahead.x, at.z + ahead.z], heading: vel.heading(), half: [1.0, long], top: at.y + 2.0, vel, who: 1 }
    });
    jets.chain(cars).collect()
}

/// Aircraft that stand about, as low walls: the wings of a big one are high over a car's roof.
pub fn aircraft(kind: JetKind, at: V3, heading: f64, vel: V3, who: u32) -> Vec<Solid> {
    let (s, c) = guns_core::math::sin_cos(heading);
    let part = |right: f64, ahead: f64, half: [f64; 2]| Solid { at: [at.x + s * ahead + c * right, at.z + c * ahead - s * right], heading, half, top: f64::MAX, vel, who };
    if kind.is_heavy() {
        vec![part(0.0, 0.0, [2.6, 18.0])]
    } else {
        vec![part(0.0, 0.0, [1.1, 9.0]), part(0.0, -2.0, [6.5, 1.9]), part(0.0, -7.6, [4.2, 1.0])]
    }
}

/// Those that stand about at home.
pub fn parked() -> Vec<Solid> {
    base::PARKED.iter().enumerate().flat_map(|(k, p)| aircraft(p.kind, v3(p.at[0], 0.0, p.at[1]), deg(p.heading_deg), V3::ZERO, 9_500 + k as u32)).collect()
}
