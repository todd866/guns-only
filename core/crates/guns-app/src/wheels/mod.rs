//! Driving about on the ground, in whatever stands at the airfield with the key in it.

pub mod guest;
pub mod hands;
pub mod motor;
#[allow(clippy::disallowed_methods)]
pub mod page;
#[allow(clippy::disallowed_methods)]
pub mod trail;
pub mod under;
#[allow(clippy::disallowed_methods)] // only what is seen
pub mod view;

use crate::hands::Order;
use crate::land::Land;
use guns_core::math::lerp;
use guns_core::units::deg;
use guns_core::{Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::car::makes::{PICKUP, TUG};
use guns_flight::car::{Car, Make};
use guns_render::Camera;
use guns_render::guns_life::traffic::size;
use guns_render::guns_life::{Body, Country, Life, Puff, Shape};
use guns_render::guns_world::base;
use motor::Motor;
use trail::Trail;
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

/// What somebody has done with it so far, for whoever drives it for the first time.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tried {
    pub goes: bool,
    pub steers: bool,
    pub brakes: bool,
    pub backs: bool,
    pub slides: bool,
}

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
    pub motor: Motor,
    trail: Trail,
    /// How loose it is under each wheel.
    pub loose: [f64; 4],
    pub device: Device,
    pub hoots: bool,
    /// How near somebody is who hoots at him, metres.
    pub hooted: Option<f64>,
    pub tried: Tried,
    /// Metres that it has gone.
    pub gone: f64,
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
        Wheels { motor: Motor::new(gears(which)), trail: Trail::default(), loose: [0.0; 4], device: Device::None, hoots: false, hooted: None, tried: Tried::default(), gone: 0.0, which, car, hands: Default::default(), near: Near::default(), parked: if *land.map() == guns_render::guns_world::maps::ALASKA { parked() } else { Vec::new() }, before: pose, now: pose, shown: pose, follow: Follow::default(), inside: false, time: 0.0, knock: (0.0, 9.0) }
    }

    /// Back where it began, upright.
    pub fn again(&self, land: &dyn Land) -> Wheels {
        Wheels { inside: self.inside, ..Wheels::new(self.which, land) }
    }
    /// The other one.
    pub fn change(&mut self, land: &dyn Land) {
        let here = self.which.other();
        let parked = std::mem::take(&mut self.parked);
        *self = Wheels { inside: self.inside, parked, ..Wheels::new(here, land) };
    }
    /// These stand about today, and nothing else does.
    pub fn stand_among(&mut self, all: Vec<Solid>) {
        self.parked = all;
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, land: &dyn Land) -> Vec<Order> {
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
        self.hoots = input.buttons & button::X != 0 || input.keys & key::H != 0;
        self.hands.read(input);
        if input.pressed & (button::R3 | if self.device == Device::Remote { 0 } else { button::PLAY_PAUSE }) != 0 || input.keys_pressed & key::C != 0 {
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

    /// Put this one here as it was at another moment.
    pub fn put(&mut self, car: Car) {
        self.car = car;
        (self.car.vel, self.car.spin, self.car.pulled) = (V3::ZERO, V3::ZERO, None);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
    }
    /// Where the hook at its back is in the picture.
    pub fn shown_hook(&self) -> V3 {
        self.shown.floor + self.shown.att.rotate(v3(0.0, 0.55, -self.car.make.tail - 0.12))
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
        let high = self.car.floor().y;
        self.loose = self.car.wheels.map(|w| if self.near.footing([w.at.x, w.at.z], high, land, country).grip < 0.9 { 1.0 } else { 0.0 });
        self.trail.tick(&self.car, self.loose, self.time);
        let speed = self.car.speed();
        self.gone += speed.abs() * guns_core::DT;
        self.tried.goes |= speed > if self.hands.gentle { 0.8 } else { 2.5 } && pedals.go > 0.2;
        self.tried.steers |= speed.abs() > 0.8 && self.car.steer.abs() > 0.12;
        self.tried.brakes |= speed > 0.8 && pedals.go < -0.3;
        self.tried.backs |= speed < -0.6;
        self.tried.slides |= pedals.handbrake && speed > 3.0;
        if self.car.hit > 0.6 {
            self.knock = (self.car.hit, 0.0);
        }
        self.before = std::mem::replace(&mut self.now, Pose::of(&self.car));
    }

    /// Once for each picture: `blend` is how far on it is from one tick to the next.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.shown = Pose::between(&self.before, &self.now, blend);
        self.follow.follow(&self.ride(), self.hands.look, dt);
        self.motor.follow(gears(self.which), &self.car, dt);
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

    /// Smoke and dust, for an eye that is here.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        self.trail.puffs(eye, self.time, &|x, z| land.height(x, z))
    }

    /// What of it is drawn.
    pub fn bodies(&self) -> Vec<Body> {
        let p = &self.shown;
        let body = |shape, at: V3, turn: Quat, tint| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: p.vel };
        let place = |right: f64, up: f64, ahead: f64| p.floor + p.att.rotate(v3(right, up, ahead));
        const YELLOW: [f32; 3] = [0.62, 0.36, 0.015];
        const WHITE: [f32; 3] = [0.60, 0.60, 0.57];
        const COAT: [f32; 3] = [0.40, 0.48, 0.05];
        let mut all: Vec<Body> = self.trail.lines().collect();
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
        } else {
            // The dials: how fast it turns, and how fast it goes.
            let gears = gears(self.which);
            let (shares, middles, size) = match self.which {
                Which::Tug => ([self.motor.revs / gears.most, p.vel.length() / 13.4], [v3(-0.62, 1.085, 0.360), v3(-0.18, 1.085, 0.360)], 0.62),
                Which::Truck => ([self.motor.revs / gears.most, p.vel.length() / 44.7], [v3(-0.50, 1.01, 0.566), v3(-0.30, 1.01, 0.566)], 1.0),
            };
            for (share, at) in shares.into_iter().zip(middles) {
                let turn = Quat::from_axis_angle(V3::FORWARD, deg(125.0 - 250.0 * share.clamp(0.0, 1.0)));
                all.push(Body { scale: size, ..body(Shape::Needle, place(at.x, at.y, at.z), p.att * turn, WHITE) });
            }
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

fn gears(which: Which) -> &'static motor::Box {
    match which {
        Which::Tug => &motor::TUGS,
        Which::Truck => &motor::TRUCKS,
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
        let (front, long) = size(shape);
        let back = V3::from_heading(vel.heading(), 0.0) * (0.5 * long - front);
        Solid { at: [at.x - back.x, at.z - back.z], heading: vel.heading(), half: [1.0, 0.5 * long], top: at.y + 2.0, vel, who: 1 }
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
    parked_without(&[])
}
/// The same on a day when some of them are away.
pub fn parked_without(missing: &[usize]) -> Vec<Solid> {
    base::PARKED.iter().enumerate().filter(|(k, _)| !missing.contains(k)).flat_map(|(k, p)| aircraft(p.kind, v3(p.at[0], 0.0, p.at[1]), deg(p.heading_deg), V3::ZERO, 9_500 + k as u32)).collect()
}
