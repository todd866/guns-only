//! Driving about on the ground, in whatever stands at the airfield or on the Seward Highway with the key in it.

mod pickup;
mod together;
mod fences;
mod marines;
use together::{Walk, action, walker_frame};
mod atlas;
pub mod cars;
pub mod lessons;
pub mod stuck;
mod odyssey;
pub mod doors;
mod events;
pub(crate) mod winter;
mod sea;
pub use sea::Craft;
mod wingman;
mod tandem;
mod navigation;
mod places;
pub mod fire_engine;
mod plough;
mod yard;
pub(crate) mod skibase;
mod sled;
mod bowl;
pub mod explore;
pub mod guest;
pub mod hands;
pub mod highway;
pub mod coast;
pub mod motor;
#[allow(clippy::disallowed_methods)]
pub mod page;
pub mod radio;
pub mod save;
mod stamps;
pub mod stages;
pub mod strip;
pub mod karting;
pub mod derby;
pub mod jumps;
pub mod rough;
pub mod supplies;
#[allow(clippy::disallowed_methods)]
pub mod trail;
pub mod under;
#[allow(clippy::disallowed_methods)] // only what is seen
pub mod view;

use crate::couch::PLACES;
use crate::foot::hands::Hands as FootHands;
use crate::foot::person::{self, Person};
use crate::glass::Glass;
use crate::hands::Order;
use crate::land::Land;
use crate::when::{Conditions, DriveSky};
use explore::Exploration;
use guns_core::math::{lag, lerp, sin_cos, sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Side, V3, button, key, v3};
use guns_flight::car::makes::{ARC, BUGGY, COUPE, FIRE_ENGINE, FLUX, JADE, KART, ODYSSEY, PLOUGH, PICKUP, RALLY, TOURER, TUG};
use guns_flight::car::{Car, Footing, Make, Pedals};
use guns_render::Camera;
use guns_render::guns_life::traffic::size;
use guns_render::guns_life::{Body, Country, Life, Puff, Shape};
use guns_render::guns_world::{base, maps};
use motor::Motor;
use radio::DriveRadio;
use lessons::Lesson;
use save::DriveSave;
use trail::Trail;
use stuck::Stuck;
use under::{Near, Solid};
use view::{Follow, Ride};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Tug,
    Truck,
    Rally,
    Tourer,
    Buggy,
    Coupe,
    Kart,
    Arc,
    Flux,
    Jade,
    Odyssey,
    Plough,
    FireEngine,
    Snowmobile,
}

impl Which {
    pub fn make(self) -> &'static Make {
        match self {
            Which::Tug => &TUG,
            Which::Truck => &PICKUP,
            Which::Rally => &RALLY,
            Which::Tourer => &TOURER,
            Which::Buggy => &BUGGY,
            Which::Coupe => &COUPE,
            Which::Kart => &KART,
            Which::Plough => &PLOUGH,
            Which::FireEngine => &FIRE_ENGINE,
            Which::Snowmobile => &guns_flight::car::makes::SNOWMOBILE,
            Which::Odyssey => &ODYSSEY,
            Which::Arc => &ARC, Which::Flux => &FLUX, Which::Jade => &JADE,
        }
    }
    pub fn next(self) -> Which {
        match self {
            Which::Truck => Which::Tourer,
            Which::Tourer => Which::Rally,
            Which::Rally => Which::Buggy,
            Which::Buggy => Which::Coupe,
            Which::Coupe => Which::Kart,
            Which::Kart => Which::Arc,
            Which::Arc => Which::Flux,
            Which::Flux => Which::Jade,
            Which::Jade => Which::Odyssey,
            Which::Odyssey => Which::Tug,
            Which::Plough | Which::FireEngine | Which::Tug => Which::Snowmobile,
            Which::Snowmobile => Which::Truck,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Which::Tug => "tug",
            Which::Truck => "truck",
            Which::Rally => "rally",
            Which::Tourer => "tourer",
            Which::Buggy => "buggy",
            Which::Coupe => "coupe",
            Which::Kart => "kart",
            Which::Plough => "plough",
            Which::FireEngine => "fire-engine",
            Which::Snowmobile => "snowmobile",
            Which::Odyssey => "odyssey",
            Which::Arc => "arc", Which::Flux => "flux", Which::Jade => "jade",
        }
    }
    pub fn from_id(word: &str) -> Option<Which> {
        match word {
            "tug" => Some(Which::Tug),
            "truck" => Some(Which::Truck),
            "rally" => Some(Which::Rally),
            "buggy" => Some(Which::Buggy),
            "kart" => Some(Which::Kart),
            "plough" => Some(Which::Plough),
            "fire-engine" => Some(Which::FireEngine),
            "snowmobile" => Some(Which::Snowmobile),
            "odyssey" => Some(Which::Odyssey),
            "arc" => Some(Which::Arc), "flux" => Some(Which::Flux), "jade" => Some(Which::Jade),
            "coupe" => Some(Which::Coupe),
            "tourer" => Some(Which::Tourer),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Which::Tug => "RAMP TUG",
            Which::Truck => "KODIAK PICKUP",
            Which::Rally => "CHUGACH RALLY",
            Which::Tourer => "TURNAGAIN TOURER",
            Which::Buggy => BUGGY.name,
            Which::Coupe => COUPE.name,
            Which::Kart => KART.name,
            Which::Plough => PLOUGH.name,
            Which::FireEngine => FIRE_ENGINE.name,
            Which::Snowmobile => crate::words::SLED,
            Which::Odyssey => ODYSSEY.name,
            Which::Arc => ARC.name, Which::Flux => FLUX.name, Which::Jade => JADE.name,
        }
    }
    pub fn drive_prompt(self) -> &'static str {
        match self {
            Which::Tug => "DRIVE TUG",
            Which::Truck => "DRIVE TRUCK",
            Which::Rally => "DRIVE RALLY CAR",
            Which::Tourer => "DRIVE TOURER",
            Which::Buggy => "DRIVE BUGGY",
            Which::Coupe => "DRIVE FASTBACK",
            Which::Kart => "DRIVE KART",
            Which::Plough => "DRIVE PLOUGH",
            Which::FireEngine => "DRIVE FIRE ENGINE",
            Which::Snowmobile => crate::words::RIDE_SLED,
            Which::Odyssey => "DRIVE RC",
            Which::Arc => "DRIVE ARC", Which::Flux => "DRIVE FLUX", Which::Jade => "DRIVE JADE",
        }
    }
}

/// Another car standing in the open world, waiting to be walked up to and driven.
#[derive(Clone, Debug)]
struct Parked {
    which: Which,
    car: Car,
}

impl Parked {
    fn at(which: Which, at: [f64; 2], heading: f64, land: &dyn Land) -> Parked {
        let mut near = Near::default();
        near.look(v3(at[0], 0.0, at[1]), land);
        let car = Car::new(which.make(), at, heading, near.footing(at, land.height(at[0], at[1]), land, None).height + 0.05);
        Parked { which, car }
    }
    fn solid(&self) -> Solid {
        car_solid(&self.car)
    }
}

/// Whether a thumb came down on the word MENU, or in the corner round it.
pub(crate) fn menu_tapped(d: &DeviceInput, wide: f32, glass: Option<Glass>) -> bool {
    Device::from_u32(d.device) == Device::Touch && d.pressed & button::A != 0
        && glass.map_or(d.touch[0] < -0.72 && d.touch[1] > 0.70, |g| crate::glass::under(&page::menu_box(wide, &g), wide, d))
}

/// Keep what was done this picture, for the lessons: a view or a car asked for, the horn, and whether anything at all was pressed.
fn note(doing: &mut [bool; 7], pressed: &mut bool, input: &DeviceInput, view: bool, car: bool, map: bool, horn: bool) {
    doing[Lesson::View as usize] |= view;
    doing[Lesson::Car as usize] |= car;
    doing[Lesson::Map as usize] |= map;
    doing[Lesson::Horn as usize] |= horn;
    // A thumb that only rests on the remote has pressed nothing.
    *pressed |= input.pressed | input.keys_pressed | input.buttons | input.keys != 0 || input.triggers[0] > 0.1 || input.triggers[1] > 0.1
        || input.left[0].abs() > 0.2 || input.left[1].abs() > 0.2;
}

/// A second player driving alongside in split screen.
pub struct Companion {
    walk: Walk,
    pub which: Which,
    pub car: Car,
    pub hands: hands::Hands,
    pub near: Near,
    before: Pose,
    now: Pose,
    shown: Pose,
    follow: Follow,
    pub motor: Motor,
    trail: Trail,
    pub loose: [f64; 4],
    pub inside: bool,
    pub device: Device,
    pub hoots: bool,
    pub knock: (f64, f64),
    /// Strictly cosmetic road grime and bump patina, 0..=1. Washed clean at fuel stops.
    pub wear: f32,
    pub scuffs: u32,
    /// The strip of cars, what this one has learned at the wheel, and how long it has been stuck.
    pub cars: cars::Strip,
    pub lessons: lessons::Lessons,
    pub stuck: Stuck,
    /// What was done since the last tick, for the lessons, and whether anything was pressed.
    doing: [bool; 7],
    pressed: bool,
    /// The car asked for this picture, to be put down at the next tick.
    wanted: Option<Which>,
    cut: bool,
}

fn wheel_feedback(car: &Car, hit: (f64, f64)) -> [f32; 2] {
    let knock = (0.25 * hit.0 * (1.0 - 3.0 * hit.1).max(0.0)).min(1.0) as f32;
    let slides = car.wheels.iter().map(|w| w.slips).fold(0.0, f64::max);
    let buzz = car.wheels.iter().map(|w| w.vibration).fold(0.0, f64::max) as f32;
    // A sustained texture on all four wheels masks the changes at the
    // shoulder, especially when both channels share a single motor.
    let quiet = car.wheels.iter().map(|w| w.vibration).fold(buzz as f64, f64::min) as f32;
    let road = 0.10 * quiet + 0.26 * (buzz - quiet);
    [knock, knock.max(road).max((0.05 * (slides - 1.0)).clamp(0.0, 0.35) as f32)]
}

// Wet tarmac still behaves like tarmac. A small drop below LOOSE would
// incorrectly engage the off-road tread bonus and start throwing stones.
fn contact((mut foot, loose): (Footing, f64), wet: f64, speed: f64, point: [f64; 2]) -> (Footing, f64) {
    use guns_render::guns_world::water;
    if wet <= 0. { return (foot, loose); }
    let depth = if loose < 1. && speed > 12. { water::pool(point) } else { 0. };
    let (grip, drag) = water::response(wet, loose, depth, speed);
    foot.grip *= grip;
    foot.soft = foot.soft * (1. + 0.26 * wet * loose) + drag;
    (foot, loose)
}

impl Companion {
    fn at(which: Which, at: [f64; 2], heading: f64, land: &dyn Land) -> Companion {
        Self::at_level(which, at, heading, land, None)
    }

    fn at_level(which: Which, at: [f64; 2], heading: f64, land: &dyn Land, level: Option<f64>) -> Companion {
        let high = level.unwrap_or_else(|| land.height(at[0], at[1]));
        let mut near = Near::default();
        near.look(v3(at[0], 0.0, at[1]), land);
        let y = near.footing(at, high, land, None).height + 0.08;
        let car = Car::new(which.make(), at, heading, y);
        let pose = Pose::of(&car);
        Companion {
            walk: Walk::default(),
            which,
            car,
            hands: hands::Hands::default(),
            near,
            before: pose,
            now: pose,
            shown: pose,
            follow: Follow::default(),
            motor: Motor::new(gears(which)),
            trail: Trail::default(),
            loose: [0.0; 4],
            inside: false,
            device: Device::Pad,
            hoots: false,
            knock: (0.0, 9.0),
            wear: 0.0,
            scuffs: 0,
            cars: cars::Strip::default(),
            lessons: lessons::Lessons::default(),
            stuck: Stuck::default(),
            doing: [false; 7],
            pressed: false,
            wanted: None,
            cut: true,
        }
    }

    fn ride(&self) -> Ride {
        ride_of(self.which, &self.shown)
    }

    pub fn person(&self) -> Option<&Person> { self.walk.person.as_ref() }
    pub fn position(&self) -> V3 { self.person().map_or(self.car.pos, |p| p.pos) }
    pub fn near_car(&self) -> bool {
        self.person().is_some_and(|p| reach_box(car_solid(&self.car)).holds(p.pos).is_some())
    }

    pub fn camera(&self, land: &dyn Land) -> Camera {
        if self.person().is_some() { return self.walk.camera(self.inside, land); }
        if self.inside {
            cab_view(&self.follow,self.which,&self.ride())
        } else {
            self.follow.chase(&self.ride(), self.which.make(), &|x, z| land.height(x, z))
        }
    }

    pub fn frame(&self, time: f64) -> Frame {
        if let Some(p) = self.person() {
            return walker_frame(p, 1, time);
        }
        let player = JetFrame {
            id: JetId(1),
            side: Side::Player,
            kind: JetKind::Car,
            pos: self.car.pos,
            vel: self.car.vel,
            att: self.car.att,
            agl: self.car.make.high,
            tas: self.car.vel.length(),
            power: 0.0,
            on_ground: true,
            ..Default::default()
        };
        Frame { time, player, ..Default::default() }
    }

    pub fn rumble(&self) -> [f32; 2] {
        wheel_feedback(&self.car, self.knock)
    }

    /// One press puts Player 2 back onto the right-hand lane of the nearest road facing the right way.
    pub fn recover_to_road(&mut self, land: &dyn Land) {
        self.stuck.clear();
        let heading = self.car.att.forward().heading();
        let (at, new_heading, y) = rough::reset(&self.car,land)
            .or_else(|| highway::snap_to_road([self.car.pos.x, self.car.pos.z], heading, land))
            .unwrap_or(([self.car.pos.x, self.car.pos.z], heading, land.height(self.car.pos.x, self.car.pos.z) + 0.12));
        let charge = self.car.charge;
        self.car = Car::new(self.which.make(), at, new_heading, y);
        self.car.charge = charge;
        self.near = Near::default();
        self.near.look(self.car.pos, land);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
        self.hands.rest();
        self.cut = true;
    }

    /// That car where this one stands, at the speed it had, and never inside what stands about there.
    pub fn pick(&mut self, to: Which, land: &dyn Land, stands: &[Solid], taken: &[[f64; 2]]) {
        if to == self.which { return }
        let (speed, charge) = (self.car.speed(), self.car.charge);
        self.car = cars::set_down(&self.car, to, land, stands, taken);
        (self.car.charge, self.which) = (charge, to);
        self.settled(land, speed);
        self.cars.left = cars::STAYS;
        self.doing[Lesson::Car as usize] = true;
        self.cut = true;
    }

    /// After the car has been put down by something else than driving, look at it from behind again.
    fn settled(&mut self, land: &dyn Land, speed: f64) {
        self.car.vel = self.car.att.forward() * speed.clamp(-self.which.make().back_speed, self.which.make().top_speed);
        self.motor = Motor::new(gears(self.which));
        self.near = Near::default();
        self.near.look(self.car.pos, land);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
    }

    /// Swap Player 2's vehicle in place on the road, in the old order of the stands.
    pub fn switch_vehicle(&mut self, land: &dyn Land) {
        let speed = self.car.speed();
        self.which = self.which.next();
        let heading = self.car.att.forward().heading();
        let at = [self.car.pos.x, self.car.pos.z];
        let y = self.near.footing(at, self.car.floor().y, land, None).height + 0.08;
        let charge = self.car.charge;
        self.car = Car::new(self.which.make(), at, heading, y);
        self.car.charge = charge;
        self.car.vel = self.car.att.forward() * speed.clamp(-self.which.make().back_speed, self.which.make().top_speed);
        self.motor = Motor::new(gears(self.which));
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
        self.cut = true;
    }

    fn read(&mut self, input: &DeviceInput, land: &dyn Land, dt: f64, invited: bool) {
        if input.device != 0 {
            self.device = Device::from_u32(input.device);
        }
        if self.person().is_some() {
            self.walk.foot_hands.read(input, true, dt);
            return;
        }
        let leave = if self.device == Device::Remote { input.pressed & button::UP != 0 } else { action(input) };
        if leave && self.car.vel.length() < 0.6 {
            self.walk.leave(&self.car, &self.near, &[], land);
            self.hands.rest();
            self.hoots = false;
            self.inside = false;
            self.cut = true;
            return;
        }
        if input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0 {
            self.inside = !self.inside;
            self.cut = true;
        }
        if input.pressed & button::LB != 0
            || input.keys_pressed & key::R != 0
            || (self.device == Device::Remote && input.pressed & button::DOWN != 0)
        {
            self.recover_to_road(land);
        }
        // One button is always the car. While the strip shows, the cross goes back and forth through them.
        if let Some(way) = cars::asked(self.device, input, self.cars.shown()) {
            // It is put down at the next tick, when what stands about it is known.
            self.wanted = Some(self.cars.next(self.which, way));
        }
        self.hoots = input.buttons & button::X != 0 || input.keys & key::H != 0;
        note(&mut self.doing, &mut self.pressed, input, input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0,
            input.pressed & button::Y != 0, input.pressed & button::UP != 0 || input.keys_pressed & key::TAB != 0, self.hoots);
        self.hands.read_road(input,invited,self.car.speed());
    }

    #[cfg(test)]
    fn tick(&mut self, land:&dyn Land, country:Option<&dyn Country>, solids:&[Solid], taken:&[[f64;2]],
            (time,lead):(f64,&Trail), sky:DriveSky) {
        self.drive(land,country,solids,taken,(time,lead,&plough::Snow::default(),&jumps::Jumps::default(),&crate::blaze::engine::Duty::default(),None),sky);
    }

    fn drive(&mut self, land:&dyn Land, country:Option<&dyn Country>, solids:&[Solid], taken:&[[f64;2]],
             (time,lead,job,jumps,fire_duty,derby):(f64,&Trail,&plough::Snow,&jumps::Jumps,&crate::blaze::engine::Duty,Option<&derby::Derby>), sky:DriveSky) {
        let (snow,wet) = road_weather(sky, self.car.pos, country);
        if let Some(mut person) = self.walk.person {
            self.near.look(person.pos, land);
            self.near.remove_taken(taken);
            let mut obstacles = solids.to_vec();
            if sky.snowy() { obstacles.extend(job.traffic()); }
            obstacles.push(car_solid(&self.car));
            person.slip = fire_duty.ice_at(person.pos.x, person.pos.z);
            self.walk.step(&mut person, false, &self.near, &obstacles, land, country);
            self.walk.person = Some(person);
            return;
        }
        self.knock.1 += DT;
        self.hands.cruise = true;
        // What stands about it, without its own box: parked cars, the first driver's when he is on foot, and the roadside.
        let stands: Vec<Solid> = solids.iter().copied().chain(self.near.solids.iter().copied()).collect();
        if let Some(to) = self.wanted.take() {
            self.pick(to, land, &stands, taken);
        }
        let mut pedals = self.hands.driving(&self.car,self.device,self.which);
        if *land.map() == maps::ALASKA { rough::assist(&self.car,&mut pedals,self.hands.gentle); }
        jumps.assist(&self.car, &mut pedals, self.hands.gentle);
        self.learn(&pedals, country, self.near.paved_here([self.car.pos.x, self.car.pos.z], land), DT);
        self.near.look(self.car.pos, land);
        let (near, high) = (&self.near, self.car.floor().y);
        let speed = (sq(self.car.vel.x) + sq(self.car.vel.z)).sqrt();
        let packed = |p| self.trail.packed(p,time).max(lead.packed(p,time));
        if self.which != Which::FireEngine {
            self.car.extra_mass = 0.0;
        }
        self.car.step_on(&pedals, &|x, z| {
            let patch = jumps.patch(x, z, snow, near.driven_patch([x, z], high, land, country, packed, snow));
            let patch = derby.map_or(patch, |d| d.patch(x, z, land, snow, patch));
            if self.which==Which::Snowmobile {
                return contact(guns_flight::car::sled::surface(patch,snow,speed),wet,speed,[x,z])
            }
            let (mut foot, loose) = if sky.snowy() { job.patch(x, z, patch) } else { patch };
            fire_duty.apply_wheel_ice(1, x, z, &mut foot);
            contact((foot, loose), wet, speed, [x, z])
        });
        if let Some(d) = derby { d.contain(&mut self.car); }
        for solid in self.near.rails_at(self.car.floor().y).chain(&self.near.solids).filter(|s| s.who != under::FENCE).filter(|s| s.who != 2 || !taken.iter().any(|t| sq(t[0] - s.at[0]) + sq(t[1] - s.at[1]) < 1.0)).chain(solids) {
            run_into(&mut self.car, solid);
        }
        if self.car.electrified() && self.car.speed().abs()<4.5 &&
            explore::FUEL_STOPS.iter().any(|s| s.in_bay([self.car.pos.x,self.car.pos.z])) {
            self.car.charge = (self.car.charge+DT*0.18).min(1.);
        }
        self.loose = self.car.wheels.map(|w| w.loose);
        self.trail.raise(&self.car, self.loose, time, wet, snow, sky.wind());
        if self.car.hit > 0.6 {
            self.knock = (self.car.hit, 0.0);
        }
        if self.car.hit > 1.2 {
            self.scuffs = self.scuffs.saturating_add(1);
            self.wear = (self.wear + (0.04 * (self.car.hit - 1.2).min(5.0)) as f32).min(1.0);
        }
        let at = [self.car.pos.x, self.car.pos.z];
        let wash = self.wear > 0. && explore::FUEL_STOPS.iter().any(|s| s.in_bay(at) && self.car.speed().abs() < 4.5);
        road_film(&self.car, &mut self.wear, snow, wash);
        self.before = std::mem::replace(&mut self.now, Pose::of(&self.car));
        if rough::stalled(&self.car,&self.stuck,land) || self.stuck.by_itself() {
            // On its roof or in water for eight seconds: back on the road by itself, at a stop.
            self.recover_to_road(land);
        }
    }

    /// Once for each tick: what is learned by doing, and how long it has been stuck.
    fn learn(&mut self, pedals: &Pedals, country: Option<&dyn Country>, on_road: bool, dt: f64) {
        self.cars.wind(dt);
        let speed = (sq(self.car.vel.x) + sq(self.car.vel.z)).sqrt();
        let steer = self.hands.turning().abs() > 0.3 && speed > 0.8;
        // The brake counts while the car is moving or only just beginning to go back: a car brought to a stop has been braked.
        let [go, brake] = [pedals.go > 0.2, speed > -0.5 && (pedals.go < -0.2 || pedals.brake > 0.3)];
        let doing = [go, brake, steer, self.doing[3], self.doing[4], self.doing[5], self.doing[6]];
        // Nobody is told about a pedal in the middle of a jump.
        let busy = self.cars.shown() || self.stuck.line() || self.car.wheels.iter().all(|w| w.load <= 0.0);
        self.lessons.watch(&lessons::Doing { what: doing, pressed: self.pressed, speed, busy }, self.device, dt);
        (self.doing, self.pressed) = ([false; 7], false);
        let cover = country.map(|c| c.cover(self.car.pos.x, self.car.pos.z));
        self.stuck.watch(
            stuck::Now { power: pedals.go > 0.2, made: speed, at: [self.car.pos.x, self.car.pos.z], on_road, roof: self.car.att.up().y < 0.25,
                water: cover.is_some_and(|c| c.water > 0.5) && self.loose.iter().any(|l| *l > 0.4),
                trees: cover.is_some_and(|c| c.forest > 0.5) },
            dt,
        );
    }

    fn follow_view(&mut self, blend: f64, dt: f64) {
        if let Some(p) = self.walk.person { return self.walk.follow(&p, blend, dt); }
        self.shown = Pose::between(&self.before, &self.now, blend);
        self.follow.drive(&self.ride(), self.hands.look, None, self.hands.back, dt);
        self.motor.follow(gears(self.which), &self.car, dt);
    }
}

/// What a person walking up to a car in the open world finds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    /// A fighter that stands about: he climbs in and flies.
    Jet([f64; 2]),
    Current,
    Fleet(usize),
    Lot([f64; 2], f64),
    /// Officer's second seat in Player 1's fire engine.
    SecondSeat,
}

/// Open-world walking, parked vehicles, and optional second split-screen driver in [`Wheels`].
struct OpenWorld {
    bowl:bowl::Bowl,
    games: together::Invitations,
    pads: [crate::couch::LocalPad; 2],
    walk: Walk,
    roads: Option<std::sync::Arc<guns_render::guns_world::roads::Roads>>,
    air: [Option<Box<wingman::Wingman>>; 2],
    stand: Option<tandem::Stand>,
    vessel: Option<sea::Vessel>,
    joined: bool,
    easy_jet: bool,
    parked_choice: Option<Which>,
    pilot_car: Option<Box<Companion>>,
    relief: atlas::Relief,
    fleet: Vec<Parked>,
    /// Parking-lot cars (`who == 2`) that have been driven away, so their static box does not block us.
    taken: Vec<[f64; 2]>,
    steps: i64,
    stepped: bool,
    cut: bool,
    /// Optional second player driving along in split screen.
    companion: Option<Box<Companion>>,
    /// Position last written to save, so movement triggers periodic auto-save.
    saved_at: [f64; 2],
    save_dirty: bool,
    /// What had been learned when it was last written.
    saved_lessons: u8,
}

impl OpenWorld {
    fn parked_pilot(&self) -> Option<&Companion> {
        if self.games.base || self.games.pass != together::Pass::Off { self.pilot_car.as_deref() } else { None }
    }
}

#[cfg(test)]
mod reach_vectors;

fn elbow_offset(bone: f64, span: f64) -> f64 {
    (sq(bone)-sq(span*0.5)).max(0.).sqrt()
}

// Show small corrections promptly but reserve part of the wrist arc for
// catching a slide. Both terms follow actual rack position, including
// when interpolating a replay between opposite locks.
fn competition_grip(steer: f64, stop: f64) -> f64 {
    let travel = (steer / stop).clamp(-1.,1.);
    let quick = steer * 8.;
    -(0.68 * quick / (1. + sq(quick)).sqrt() + 0.52 * travel)
}

#[test]
fn countersteer_remains_visible_past_half_lock() {
    for stop in [0.49,0.56,0.62,0.66] {
        let grip = |x| competition_grip(x,stop);
        assert!(grip(0.02) < -0.11);
        assert!(grip(stop*0.5)-grip(stop) > deg(15.));
        assert!(grip(stop).abs() < deg(69.));
        for i in 0..100 {
            let a = stop*f64::from(i)/100.;
            assert_eq!(grip(a),-grip(-a));
            assert!(grip(a) > grip(a+stop/100.));
        }
    }
}

// A road wheel can turn several times. Let the returning glove slide on
// the rim while the other pulls. Both track it near centre. Use rotation
// alone so rewinding or drawing the second camera never advances a pose.
fn pickup_grip(angle: f64, side: f64) -> f64 {
    let start = if side * angle > 0. { 0.28 } else { 1.08 };
    let travel = angle.abs() - start;
    if travel <= 0. { return angle; }
    let phase = travel % 1.6;
    let t = (phase / 0.64).min(1.);
    angle.signum() * (start + phase - 1.6 * t*t * (3. - 2.*t))
}

#[cfg(test)]
fn check_pickup_grip(turn: f64, leading: f64, trailing: f64) {
    for dir in [-1., 1.] {
        for (side, wanted) in [(dir, leading), (-dir, trailing)] {
            let angle = pickup_grip(dir*turn/1000., side);
            assert!((angle*1000. - dir*wanted).abs() < 1e-8);
        }
    }
}

#[test]
fn pickup_hands_never_cross_or_slide_together() {
    for i in -6500..6500 {
        let angle = f64::from(i) / 1000.;
        let mut holding = false;
        for side in [-1., 1.] {
            let a = pickup_grip(angle, side);
            let delta = pickup_grip(angle + 0.001, side) - a;
            assert!(a.abs() < 1.12 && delta.abs() < 0.003);
            holding |= (delta - 0.001).abs() < 1e-10;
        }
        assert!(holding, "both hands slipped at {angle}");
    }
}

pub(super) fn car_solid(car: &Car) -> Solid {
    let m = car.make;
    let p = car.place(0.0, 0.0, 0.5 * (m.nose - m.tail));
    Solid { at: [p.x, p.z], heading: car.att.forward().heading(), half: [0.5 * m.wide, 0.5 * (m.nose + m.tail)], top: car.floor().y + 1.9, vel: V3::ZERO, who: 0 }
}

fn reach_box(s: Solid) -> Solid {
    Solid { half: [s.half[0] + 1.6, s.half[1] + 0.9], ..s }
}

fn road_weather(sky: DriveSky, pos: V3, country: Option<&dyn Country>) -> (f64,f64) {
    let (snow, wet) = sky.road_weather(pos);
    if snow == 0. { return (snow, wet); }
    let cold = country.map_or(1., |c| c.winter_fraction(pos.x,pos.z));
    (snow * cold, wet)
}

// Keep the saved finish independent of the handling. At cruising speed
// dust builds as before. Sliding or spinning digs up extra material.
fn road_film(car: &Car, wear: &mut f32, snow: f64, washing: bool) {
    if washing {
        *wear = (*wear - (0.5 * DT) as f32).max(0.);
        return;
    }
    let rolling = if car.vel.flat().length_sq() > 9. { 1. } else { 0. };
    let dust = car.wheels.iter().filter(|w| w.load > 0.).map(|w| {
        let scrub = (w.slips - 1.8).clamp(0., 8.) * 0.35;
        // Like the spray trail, ploughed pavement sheds less than powder.
        // A clean tyre in the air cannot deposit salt on the body.
        let powder = w.loose.max((1. - w.surface_grip).clamp(0., 0.4) * 2.);
        (w.loose + snow * (2.4 * powder - w.loose)) * (rolling + scrub)
    }).sum::<f64>() * 0.25;
    *wear = (*wear + (0.0018 * dust * DT) as f32).min(1.);
}

#[test]
fn a_lifted_wheel_stays_clean_and_only_the_car_at_the_pump_is_washed() {
    let mut car = Car::new(&RALLY, [0.;2], 0., 0.);
    let mut wear = 0.;
    car.wheels[0].slips = 9.;
    car.wheels[0].loose = 1.;
    road_film(&car, &mut wear, 0., false);
    assert_eq!(wear, 0.);
    car.wheels[0].load = 3000.;
    road_film(&car, &mut wear, 0., false);
    assert!(wear > 0.);
    let land = &crate::land::Plain;
    let mut second = Companion::at(Which::Rally, explore::FUEL_STOPS[0].point(13.,0.), 0., land);
    second.wear = 0.75;
    let lead = Trail::default();
    for i in 0..240 { second.tick(land,None,&[],&[],(i as f64 * DT,&lead),DriveSky::default()); }
    assert_eq!(second.wear,0.);
    assert!(wear > 0.);
}

#[test]
fn road_film_follows_loaded_tyres_and_stays_off_the_glass() {
    let pickup = |grip, load, snow| {
        let mut amount = 0.;
        let mut car = Car::new(&RALLY, [0.;2], 0., 0.);
        car.vel = v3(0., 0., 14.);
        for w in &mut car.wheels { w.load = load; w.surface_grip = grip; w.loose = 0.; }
        road_film(&car, &mut amount, snow, false);
        amount
    };
    assert_eq!(pickup(0.55, 0., 1.), 0.);
    assert_eq!(pickup(0.55, 3000., 0.), 0.);
    assert!(pickup(0.55, 3000., 1.) > pickup(0.94, 3000., 1.));
    for (which, tail) in [
        (Which::Truck, Shape::TruckBed), (Which::Rally, Shape::RallyCab),
        (Which::Coupe, Shape::NorthTail), (Which::Arc, Shape::ArcTrim),
        (Which::Tourer, Shape::TourTail), (Which::Jade, Shape::JadeTail),
        (Which::Buggy, Shape::HarePanels), (Which::Flux, Shape::HarePanels),
    ] {
        let car = Car::new(which.make(), [0.;2], 0., 0.);
        let shell = |wear| car_bodies(which, &Pose::of(&car), false, true, None, &car, Finish { wear, buggy: SUNSET, textured_cab: false, fire: Default::default(), time: 0. });
        let dirty = shell(0.7);
        assert!(dirty.iter().any(|b| b.shape == tail && b.pose[1] == 0.7));
        for (a, b) in dirty.iter().zip(shell(0.)) {
            assert_eq!(a.tint, b.tint);
            let mut expected = b.pose;
            if a.shape.carries_road_film() { expected[1] = 0.7; }
            assert_eq!(a.pose, expected);
        }
    }
}

#[test]
fn pickup_tyres_keep_the_patch_under_load_and_release_in_flight() {
    let which = Which::Truck;
    let car = Car::new(which.make(), [0.;2], 0., 0.);
    let mut p = Pose::of(&car);
    p.loads = [0., 2750., 5500., 50_000.];
    let parts = car_bodies(which, &p, false, true, None, &car, Finish { wear: 0., buggy: SUNSET, textured_cab: false, fire: Default::default(), time: 0. });
    let wheels: Vec<_> = parts.iter().filter(|part| part.shape == Shape::TrailWheel).collect();
    assert_eq!(wheels.len(),4);
    for (i, wheel) in wheels.iter().enumerate() {
        let give = f64::from(wheel.pose[2]);
        assert!((give - [0.,0.025,0.050,0.095][i]).abs() < 1e-6);
        assert_eq!(wheel.pose[1] > 0., i != 0);
        let patch = wheel.at - p.att.up() * (f64::from(wheel.scale) * (1.-give));
        assert!((patch - car.wheels[i].at).length_sq() < 1e-12);
    }
}

#[test]
fn pickup_reverse_is_independent_of_dirt_and_the_brake_pedal() {
    let which = Which::Truck;
    let motor = Motor::new(gears(which));
    let mut car = Car::new(which.make(), [0.;2], 0., 0.);
    for (occupied, reverse, brake) in [(true,false,1.), (true,true,0.), (true,true,1.), (false,true,0.)] {
        car.pressure = brake;
        let parts = car_bodies(which, &Pose::of(&car), false, occupied, Some((&motor, reverse)), &car,
            Finish { wear: 0.4, buggy: SUNSET, textured_cab: false, fire: Default::default(), time: 0. });
        let bed = parts.iter().find(|part| part.shape == Shape::TruckBed).unwrap();
        assert_eq!(bed.pose[0] > 0., occupied && reverse);
        assert_eq!(bed.pose[1], 0.4);
        assert_eq!(bed.pose[2] < 0., occupied && brake > 0.);
    }
}

fn weathered(base: [f32; 3], wear: f32) -> [f32; 3] {
    const DUST: [f32; 3] = [0.34, 0.29, 0.22];
    let w = (wear * 0.42).clamp(0.0, 0.42);
    [0, 1, 2].map(|i| base[i] * (1.0 - w) + DUST[i] * w)
}

fn cab_view(follow:&Follow,which:Which,ride:&Ride) -> Camera {
    let mut camera=follow.inside(ride);
    if which==Which::Snowmobile {
        camera.fov_y+=deg(16.);
        camera.att=camera.att*Quat::from_axis_angle(V3::RIGHT,deg(8.));
    }
    if which==Which::Plough {
        // Keep the near lip, cluster and right-hand throw in a single view.
        camera.att=camera.att*Quat::from_axis_angle(V3::UP,deg(5.))*Quat::from_axis_angle(V3::RIGHT,deg(4.));
        camera.fov_y+=deg(12.);
    }
    if which == Which::FireEngine {
        // High panoramic cab view showing the dashboard, switches, wheel, mirrors and road ahead.
        camera.att = camera.att * Quat::from_axis_angle(V3::RIGHT, deg(3.0));
        camera.fov_y += deg(10.0);
    }
    camera
}

fn ride_of(which: Which, shown: &Pose) -> Ride {
    let (eye, back, up) = match which {
        Which::Plough => (v3(-0.52,2.39,1.25),11.,4.4),
        Which::FireEngine => (v3(-0.58, 2.40, 2.26), 14.2, 5.2),
        Which::Snowmobile => (v3(0.,1.51,-0.61),5.4,2.12),
        Which::Tug => (v3(-0.40, 1.62, -0.34), 7.6, 3.0),
        Which::Truck => (v3(-0.40, 1.46, -0.22), 9.0, 3.1),
        Which::Rally => (v3(-0.36, 1.10, -0.18), 6.6, 2.5),
        Which::Tourer | Which::Jade => (v3(-0.36, 1.16, -0.18), 7.2, 2.6),
        Which::Buggy | Which::Flux => (v3(-0.36, 1.46, -0.18), 6.3, 2.5),
        Which::Coupe | Which::Arc => (v3(-0.36, 1.10, -0.18), 7.4, 2.4),
        Which::Odyssey => (v3(0.,0.42,0.18), 1.65, 0.69),
        Which::Kart => (v3(0.0, 0.94, -0.40), 4.1, 1.55),
    };
    // The wheel of a kart is in the lap. Looking along the road alone one sees neither it nor one's hands.
    let down = if which == Which::Kart { deg(7.) } else { 0. };
    Ride { floor: shown.floor, att: shown.att, vel: shown.vel, eye, down, back, up }
}

// Look from the actual chase eye to the low, camera-facing edge of
// our car. Measure clearance in the partner's oriented body dimensions,
// so a kart on the next lane or a car on a bridge stays fully visible.
fn chase_visibility(eye: V3, local: &Ride, which: Which, other: &Ride, theirs: Which) -> f32 {
    let m = which.make();
    let toward = local.att.unrotate(eye-local.floor).flat().unit_or(-V3::FORWARD);
    let end = if toward.z < 0. { m.tail } else { m.nose };
    let reach = 1. / (toward.z.abs()/end).max(2.*toward.x.abs()/m.wide);
    let target = local.floor + local.att.rotate(toward*reach + V3::UP*(0.5*m.high));
    let car = theirs.make();
    let height = other.eye.y * 0.70;
    let relative = |point| {
        let p = other.att.unrotate(point-other.floor);
        v3(p.x/(0.5*car.wide), (p.y-height)/height, (2.*p.z-car.nose+car.tail)/(car.nose+car.tail))
    };
    let start = relative(eye);
    let line = relative(target)-start;
    let t = (-start.dot(line)/line.length_sq().max(1e-8)).clamp(0.,1.);
    let distance = (start+line*t).length();
    (0.22 + 0.78*guns_core::math::smoothstep(distance,0.72,1.48)) as f32
}

#[test]
fn chase_visibility_only_softens_the_car_across_the_sightline() {
    let truck = Wheels::at(Which::Truck,[0.,0.],0.,&crate::Plain).ride();
    let eye = truck.floor + v3(0.,3.7,-9.);
    let mut partner = Wheels::at(Which::Tourer,[0.,0.],0.,&crate::Plain).ride();
    let mut opacity = |x,y,z| {
        partner.floor = truck.floor + v3(x,y,z);
        chase_visibility(eye,&truck,Which::Truck,&partner,Which::Tourer)
    };
    let centre = opacity(0.,0.,-5.5);
    assert!(centre < 0.5);
    assert!(opacity(1.,0.,-5.5) > centre);
    assert_eq!(opacity(3.,0.,-5.5),1.);
    assert_eq!(opacity(0.,5.,-5.5),1.);
    assert_eq!(opacity(0.,0.,5.5),1.);
    assert_eq!(opacity(0.,0.,-15.),1.);
}

#[test]
fn chase_visibility_is_local_to_the_obstructed_pane() {
    let mut w = Wheels::depart_from(&crate::Plain, None, Which::Truck, [0.,0.], 0.);
    w.add_second_player(&crate::Plain);
    w.inside = false;
    let c = w.world.as_mut().unwrap().companion.as_mut().unwrap();
    c.inside = false;
    c.shown.floor = w.shown.floor - V3::FORWARD*5.5;
    let eye = w.shown.floor + v3(0.,3.7,-9.);
    let (local, partner) = w.split_cars(0,eye);
    let (parts, opacity) = partner.unwrap();
    assert!(opacity > 0. && opacity < 1.);
    assert!(local.iter().any(|b| b.shape == Shape::OwnTruck));
    assert!(parts.iter().any(|b| b.shape == Shape::Estate));
    assert_eq!(local.len()+parts.len(),w.bodies_for(0).len());
    assert!(w.split_cars(1,eye - V3::FORWARD*5.5).1.is_none());
    w.inside = true;
    assert!(w.split_cars(0,eye).1.is_none());
}

#[test]
fn road_car_clock_faces_clear_the_rim_and_hub_from_the_drivers_eye() {
    for which in [Which::Tourer,Which::Jade,Which::Coupe,Which::Arc] {
        let mut w = Wheels::at(which,[0.,0.],0.,&crate::Plain);
        w.inside = true;
        let eye = w.camera(&crate::Plain).eye;
        let parts = w.bodies_for(0);
        let get = |shape| parts.iter().find(|b| b.shape == shape).unwrap();
        let rim = get(Shape::WorksRim);
        let clocks = get(Shape::WorksBinnacle);
        let normal = rim.turn.forward();
        for x in [-0.456,-0.264] {
            for i in 0..64 {
                let (s,c) = sin_cos(i as f64*std::f64::consts::TAU/64.);
                let mark = clocks.at + clocks.turn.rotate(v3(x+0.060*c,0.805+0.060*s,0.477));
                let ray = mark-eye;
                let t = (rim.at-eye).dot(normal)/ray.dot(normal);
                let hit = eye+ray*t-rim.at;
                // The ring is 186 mm in radius with a 16 mm grip.
                // Allow clearance for the 55 mm boss and the horizontal spokes.
                assert!((0.0..1.).contains(&t));
                assert!((0.060..0.166).contains(&hit.length()) && hit.dot(rim.turn.up())>0.030,
                    "{which:?} tick {i} at {hit:?}");
            }
        }
    }
}

struct Finish { wear: f32, buggy: [f32; 3], textured_cab: bool, fire: fire_engine::Rig, time: f64 }

const SUNSET: [f32; 3] = [0.94, 0.19, 0.019];
const GLACIER: [f32; 3] = [0.012, 0.42, 0.83];

// The exterior uses ordinary glazing. Only the occupied camera gets a
// transparent rain layer. Negative pose.x encodes its periodic sweep.
fn rain_screen(which: Which, p: &Pose, inside: bool, rain: f64, time: f64) -> Option<Body> {
    if !inside || rain <= 0.001 { return None; }
    let shape = match which {
        Which::Truck => Shape::TruckGlass,
        Which::Rally => Shape::RallyGlass,
        Which::Tourer | Which::Jade => Shape::TourGlass,
        Which::Coupe | Which::Arc => Shape::NorthGlass,
        _ => return None,
    };
    let mut glass = Body { shape, at: p.floor, turn: p.att, scale: 1.,
        tint: [1.; 3], pose: [0.; 4], vel: p.vel };
    glass.pose[0] = -2. - (time * 0.8).fract() as f32;
    Some(glass)
}

#[test]
fn rain_screen_only_for_the_wet_driver_and_wraps_on_simulation_time() {
    let pane = |inside, rain, time| rain_screen(Which::Rally, &Pose::default(), inside, rain, time);
    assert!(pane(false, 1., 0.).is_none() && pane(true, 0., 0.).is_none());
    assert!(rain_screen(Which::Buggy, &Pose::default(), true, 1., 0.).is_none());
    for (which,shape) in [(Which::Truck,Shape::TruckGlass),(Which::Tourer,Shape::TourGlass),(Which::Jade,Shape::TourGlass),
                          (Which::Coupe,Shape::NorthGlass),(Which::Arc,Shape::NorthGlass)] {
        assert!(rain_screen(which,&Pose::default(),false,1.,0.).is_none());
        assert!(rain_screen(which,&Pose::default(),true,0.,0.).is_none());
        let wet = rain_screen(which,&Pose::default(),true,1.,0.625).unwrap();
        assert_eq!((wet.shape,wet.pose[0]),(shape,-2.5));
    }
    let mid = pane(true, 1., 0.625).unwrap();
    assert_eq!(mid.shape, Shape::RallyGlass);
    assert_eq!(mid.pose[0], -2.5);
    assert_eq!(pane(true, 1., 1.25).unwrap().pose[0], -2.);
}

/// Render any vehicle in `cars::RING` with a custom paint tint and optional body scale (used by derby rivals).
pub(super) fn vehicle_bodies(which: Which, car: &Car, paint: [f32; 3], scale: f32) -> Vec<Body> {
    vehicle_bodies_seated(which, car, paint, scale, true)
}

pub(super) fn parked_vehicle_bodies(which: Which, car: &Car, paint: [f32; 3], scale: f32) -> Vec<Body> {
    vehicle_bodies_seated(which, car, paint, scale, false)
}

fn vehicle_bodies_seated(which: Which, car: &Car, paint: [f32; 3], scale: f32, occupied: bool) -> Vec<Body> {
    let pose = Pose::of(car);
    let mut parts = car_bodies(which, &pose, false, occupied, None, car, Finish { wear: 0.0, buggy: paint, textured_cab: false, fire: fire_engine::Rig::default(), time: 0.0 });
    for b in &mut parts {
        if matches!(
            b.shape,
            Shape::OwnTruck | Shape::TruckFenders | Shape::TruckBed | Shape::TruckNose
            | Shape::Buggy | Shape::HarePanels | Shape::HareCooler
            | Shape::Kart | Shape::KartTail | Shape::SledHull
        ) {
            b.tint = paint;
        }
        if (scale - 1.0).abs() > 1e-4 {
            let rel = b.at - pose.floor;
            b.at = pose.floor + rel * f64::from(scale);
            b.scale *= scale;
        }
    }
    parts
}

fn car_bodies(which: Which, p: &Pose, inside: bool, occupied: bool, motor: Option<(&Motor, bool)>, car: &Car, finish: Finish) -> Vec<Body> {
    let Finish { wear, buggy, textured_cab, fire, time } = finish;
    let truck_glb_inside = which == Which::Truck && inside && textured_cab;
    if which==Which::Snowmobile { return sled::bodies(p,car,inside,occupied,buggy) }
    let body = |shape, at: V3, turn: Quat, tint| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: p.vel };
    let place = |right: f64, up: f64, ahead: f64| p.floor + p.att.rotate(v3(right, up, ahead));
    const YELLOW: [f32; 3] = [0.62, 0.36, 0.015];
    const WHITE: [f32; 3] = [0.60, 0.60, 0.57];
    const TEAL: [f32; 3] = [0.06, 0.22, 0.21];
    const COAT: [f32; 3] = [0.40, 0.48, 0.05];
    let mut all = Vec::new();
    if which == Which::Odyssey {
        // The radio car carries a roof camera and no full-size driver.
        let mut shell = body(Shape::Odyssey,p.floor,p.att,weathered(buggy,wear));
        if occupied { shell.pose[2] = -(car.stop_lamps() as f32); }
        all.push(shell);
        for (i, &(at,steer,spin)) in p.wheels.iter().enumerate() {
            let left = i % 2 == 0;
            let hub = p.att * Quat::from_axis_angle(V3::UP,steer + if left { deg(180.) } else { 0. });
            let roll = if left { spin } else { -spin };
            let pose = [roll as f32,(p.loads[i]/28.).clamp(0.,1.) as f32,0.,p.clearance[i] as f32];
            let turn = hub * Quat::from_axis_angle(V3::RIGHT,-roll);
            all.push(Body { scale: car.make.radius as f32, pose, ..body(Shape::OdysseyWheel,at,turn,[1.;3]) });
        }
        return all;
    }
    let (hand, tilt) = match which {
        Which::Odyssey | Which::Snowmobile => unreachable!(),
        Which::Plough => {
            let paint = weathered([0.94,0.50,0.012],wear);
            for shape in [Shape::Plough,Shape::GritBin,Shape::PloughTrim,Shape::PloughGear,Shape::PloughGlass] {
                all.push(body(shape,p.floor,p.att,paint));
            }
            all.push(body(Shape::Blade,place(0.,0.18,0.),p.att,paint));
            for x in [-0.86,0.86] { all.push(body(Shape::Beacon,place(x,2.98,1.22),p.att,WHITE)); }
            (place(-0.52,1.99,1.82),26.)
        }
        Which::FireEngine => {
            let paint = weathered(fire_engine::LIME_YELLOW, wear);
            for shape in [Shape::FireEngine, Shape::FireEngineTrim, Shape::FireEngineGear, Shape::FireEngineGlass] {
                all.push(body(shape, p.floor, p.att, paint));
            }
            fire_engine::draw_parts(&mut all, p, car.make.radius, &fire, time);
            (place(-0.58, 2.02, 2.74), 26.0)
        }
        Which::Tug => {
            all.push(body(Shape::OwnTug, p.floor, p.att, weathered(YELLOW, wear)));
            (place(-0.40, 1.13, 0.17), 38.0)
        }
        Which::Truck => {
            let finish = [0.016,0.104,0.178];
            for panel in [Shape::OwnTruck, Shape::TruckFenders, Shape::TruckBed, Shape::TruckNose] {
                let mut part = body(panel, p.floor, p.att, finish);
                if panel == Shape::TruckBed && occupied && motor.is_some_and(|(_, back)| back) {
                    part.pose[0] = 1.;
                }
                all.push(part);
            }
            if !inside { all.push(body(Shape::TruckFittings, p.floor, p.att, WHITE)); }
            let within = if truck_glb_inside { Shape::TruckMirror } else if inside { Shape::TruckCab } else { Shape::TruckGlass };
            all.push(body(within, p.floor, p.att, WHITE));
            (place(-0.40, 1.122, 0.34), 24.0)
        }
        Which::Rally => {
            for piece in [Shape::RallyCar, Shape::RallySkins, Shape::RallyKit] {
                let mut panel = body(piece, p.floor, p.att, [0.81,0.795,0.72]);
                if piece == Shape::RallySkins {
                    // Dynamic pressure bends the flaps back. Loose material
                    // adds a smaller kick at the loaded axle under power.
                    let speed = p.vel.dot(p.att.forward()).max(0.);
                    let air = 0.48*speed*speed/(speed*speed+420.);
                    let bend = |axle: usize| {
                        let spray = (axle..axle+2).map(|i| {
                            let w = &car.wheels[i];
                            w.loose*(p.loads[i]/3200.).clamp(0.,1.)*(w.rim_speed/24.).clamp(0.,1.)
                        }).sum::<f64>();
                        (air+0.06*spray) as f32
                    };
                    panel.pose[0] = bend(0);
                    panel.pose[2] = bend(2);
                }
                all.push(panel);
            }
            // The reversing switch follows the same selector as the binnacle, even at rest.
            if occupied && motor.is_some_and(|(_, back)| back) { all[0].pose[0] = 1.; }
            all.push(body(Shape::RallyCab, p.floor, p.att, WHITE));
            if !inside { all.push(body(Shape::RallyGlass, p.floor, p.att, WHITE)); }
            (place(-0.36, 0.80, 0.30), 20.0)
        }
        Which::Buggy | Which::Flux => {
            let buggy = if which==Which::Flux { [0.81,0.87,0.19] } else { buggy };
            for piece in [Shape::Buggy, Shape::HarePanels, Shape::HareCooler] {
                let mut panel=body(piece,p.floor,p.att,buggy);
                if piece==Shape::HareCooler && occupied { panel.pose[0]=1.; }
                all.push(panel);
            }
            (place(-0.36, 1.17, 0.21), 20.0)
        }
        Which::Kart => {
            all.push(body(Shape::Kart, p.floor, p.att, weathered(buggy, wear)));
            all.push(body(Shape::KartTail, p.floor, p.att, weathered(buggy, wear)));
            (place(0.0, 0.51, 0.21), 29.0)
        }
        Which::Coupe | Which::Arc => {
            let finish=if which==Which::Arc { [0.32,0.67,0.74] } else { [0.41,0.013,0.024] };
            let trim = if which==Which::Arc { Shape::ArcTrim } else { Shape::NorthTrim };
            for piece in [Shape::Fastback,Shape::NorthSides,Shape::NorthNose,Shape::NorthTail,trim,Shape::NorthCab] {
                let mut panel=body(piece,p.floor,p.att,finish);
                if occupied && piece==Shape::NorthTail {
                    panel.pose[2] = -(car.stop_lamps() as f32);
                    if motor.is_some_and(|(_,back)|back) { panel.pose[0]=1.; }
                }
                all.push(panel);
            }
            if !inside { all.push(body(Shape::NorthGlass,p.floor,p.att,WHITE)); }
            (place(-0.36, 0.817, 0.24), 20.0)
        }
        Which::Tourer | Which::Jade => {
            let finish=if which==Which::Jade { [0.012,0.156,0.103] } else { TEAL };
            let (nose,tail,trim)=if which==Which::Jade {
                (Shape::JadeNose,Shape::JadeTail,Shape::JadeTrim)
            } else {
                (Shape::TourNose,Shape::TourTail,Shape::TourTrim)
            };
            for piece in [Shape::Estate,Shape::TourSides,Shape::TourArches,nose,tail,trim,Shape::TourCab] {
                let mut panel=body(piece,p.floor,p.att,finish);
                if occupied && piece==tail {
                    panel.pose[2] = -(car.stop_lamps() as f32);
                    if motor.is_some_and(|(_,back)|back) { panel.pose[0]=1.; }
                }
                all.push(panel);
            }
            if !inside { all.push(body(Shape::TourGlass,p.floor,p.att,WHITE)); }
            (place(-0.36, 0.868, 0.24), 20.0)
        }
    };
    for part in &mut all {
        if part.shape.carries_road_film() {
            let film = if part.shape == Shape::FireEngine { wear.max(0.54) } else { wear };
            part.pose[1] = film.clamp(0., 1.);
        }
    }
    // Reserve negative pose.z on the shell for stop lamps. Keep the driver,
    // running gear and stationary vehicles independent of the pedal.
    if occupied {
        all[0].pose[2] = -(car.stop_lamps() as f32);
        if let Some(tail) = all.iter_mut().find(|b| matches!(b.shape,Shape::TruckBed | Shape::KartTail | Shape::RallyGlass | Shape::NorthGlass)) {
            tail.pose[2] = -(car.stop_lamps() as f32);
        }
    }
    let radius = car.make.radius;
    let lean = Quat::from_axis_angle(V3::RIGHT, deg(tilt));
    let works = matches!(which,Which::Rally | Which::Buggy | Which::Flux | Which::Coupe | Which::Arc | Which::Tourer | Which::Jade) && occupied && inside;
    let rim = if works { Shape::WorksRim } else { Shape::HandWheel };
    // Quick rack on the competition cars. Ease into the wrist limit
    // without changing road wheel angles or the steering input.
    let racer = matches!(which, Which::Kart | Which::Buggy | Which::Flux | Which::Rally);
    let lock = if racer { competition_grip(p.steer,car.make.most_turn) } else { -9.0 * p.steer };
    let grip = p.att * lean * Quat::from_axis_angle(V3::FORWARD, lock);
    let mut wheel = body(rim, hand, grip, WHITE);
    if which == Which::Kart { wheel.scale = 0.72; }
    let reach = if works { 0.186 } else { 0.19 } * f64::from(wheel.scale);
    if !truck_glb_inside { all.push(wheel); }
    if occupied {
        let seat = match which {
            Which::Plough => place(-0.52,1.61,1.14),
            Which::FireEngine => place(-0.58, 1.66, 2.26),
            Which::Tug => place(-0.40, 0.84, -0.36),
            Which::Truck => place(-0.40, 0.78, -0.34),
            Which::Buggy | Which::Flux => place(-0.36, 0.76, -0.30),
            Which::Coupe | Which::Arc => place(-0.36, 0.428, -0.30),
            Which::Odyssey | Which::Snowmobile => unreachable!(),
            Which::Kart => place(0.0, 0.23, -0.265),
            Which::Tourer | Which::Jade => place(-0.36, 0.477, -0.30),
            Which::Rally => place(-0.36, 0.40, -0.30),
        };
        let pickup = matches!(which,Which::Truck|Which::Plough|Which::FireEngine);
        if racer || pickup {
            let suit = if pickup { COAT } else { [0.021, 0.037, 0.065] };
            if !inside {
                let trim = if which == Which::Kart { buggy } else { [0.78,0.044,0.01] };
                all.push(if pickup { body(Shape::PickupDriver, seat, p.att, COAT) }
                         else { body(Shape::Racer, seat, p.att, trim) });
            }
            for (h, glove) in [(-1., Shape::LeftGlove), (1., Shape::RightGlove)] {
                let grip = if pickup {
                    p.att * lean * Quat::from_axis_angle(V3::FORWARD, pickup_grip(lock, h))
                } else { grip };
                let palm = hand + grip.right() * (h * reach);
                let offset = if pickup { v3(h*0.18, 0.55, 0.015) } else { v3(h*0.175, 0.49, 0.015) };
                let shoulder = seat + p.att.rotate(offset);
                // Equal length bones. Pick the point on the elbow circle
                // below and outboard of the shoulder-to-wrist line.
                let bone = match which { Which::Kart => 0.27, Which::Truck => 0.365, _ => 0.315 };
                let joints = |turn: Quat| {
                    let wrist = palm - turn.forward()*0.064;
                    let span = wrist - shoulder;
                    let down = (p.att.right()*(h*0.38)-p.att.up()).reject(span.unit()).unit();
                    let elbow = shoulder + span*0.5 + down*elbow_offset(bone,span.length());
                    (wrist,elbow)
                };
                // Roll around the tangent to the grip. The centre of the
                // palm stays fixed. Re-solve the arm after rotating the wrist.
                let grip = if racer {
                    let (wrist,elbow) = joints(grip);
                    let arm = (wrist-elbow).unit();
                    let radial = arm.dot(grip.right());
                    grip*Quat::from_axis_angle(V3::UP,0.46*radial)
                } else { grip };
                let (wrist,elbow) = joints(grip);
                for (shape, a, b) in [(Shape::RaceSleeve, shoulder, elbow), (Shape::RaceCuff, elbow, wrist)] {
                    if inside && shape == Shape::RaceSleeve { continue; }
                    let axis = b - a;
                    let mut arm = body(shape, a, Quat::look(axis.unit(), p.att.up()), suit);
                    arm.scale = axis.length() as f32;
                    all.push(arm);
                }
                all.push(body(glove, palm, grip, if pickup { [0.095, 0.049, 0.024] } else { suit }));
            }
        } else if !inside {
            let mut driver=body(Shape::Driver,seat,p.att,COAT);
            if matches!(which,Which::Coupe | Which::Arc) { driver.scale=0.91; driver.tint=[0.06,0.08,0.11]; }
            if matches!(which,Which::Tourer | Which::Jade) { driver.scale=0.94; driver.tint=[0.058,0.073,0.091]; }
            all.push(driver);
        }
    }
    if occupied && inside && !truck_glb_inside && let Some((motor, reverse)) = motor {
        let gears = gears(which);
        let dash = match which {
            Which::Plough => v3(-0.16,1.17,1.57),
            Which::FireEngine => v3(-0.22, 1.18, 2.48),
            Which::Truck => v3(-0.04,0.30,0.09),
            Which::Buggy | Which::Flux => v3(0.,0.348,-0.09),
            Which::Tourer | Which::Jade => v3(0.,0.055,0.),
            _ => V3::ZERO,
        };
        if works || matches!(which,Which::Truck|Which::Plough|Which::FireEngine) {
            let cluster = if matches!(which,Which::Truck|Which::Plough|Which::FireEngine) { Shape::TruckInstruments } else { Shape::WorksBinnacle };
            all.push(body(cluster, p.floor+p.att.rotate(dash), p.att, WHITE));
            if which==Which::Rally { all.push(body(Shape::WorksTrim, p.floor, p.att, WHITE)); }
            let mut led = |x, y, angle, size, color| {
                let turn = p.att * Quat::from_axis_angle(V3::FORWARD, deg(angle));
                all.push(Body { scale: size, ..body(Shape::WorksSegment, place(x+dash.x,y+dash.y,0.471+dash.z), turn, color) });
            };
            // Clockwise from the top, then the middle bar. A lower-case r marks reverse.
            let electric = car.electrified();
            let mask = if reverse { 0x50 } else if electric { 0x5e } else { [0x06,0x5b,0x4f,0x66,0x6d,0x7d][motor.gear] };
            for (i,(x,y)) in [(0,2),(1,1),(1,-1),(0,-2),(-1,-1),(-1,1),(0,0)].into_iter().enumerate() {
                if mask & (1 << i) != 0 {
                    led(-0.36+0.013*x as f64,0.816+0.013*y as f64,if x == 0 { 0. } else { 90. },1.,if electric { [0.02,0.54,0.72] } else { [0.55,0.185,0.012] });
                }
            }
            for (i, threshold) in [0.58,0.69,0.79,0.87,0.94].into_iter().enumerate() {
                if electric {
                    if car.charge > i as f64 * 0.2 {
                        let color = if car.combustion>0.1 { [0.8,0.32,0.04] } else { [0.035,0.48,0.54] };
                        led(-0.36+(i as f64-2.)*0.020,0.876,0.,0.73,color);
                    }
                } else if motor.revs >= threshold * gears.most {
                    let color = match i { 0|1 => [0.035,0.4,0.1], 2 => [0.64,0.26,0.01], _ => [0.75,0.016,0.003] };
                    led(-0.36+(i as f64-2.)*0.020,0.876,0.,0.73,color);
                }
            }
        }
        let (shares, middles, size) = match which {
            Which::Tug => ([motor.revs / gears.most, p.vel.length() / 13.4], [v3(-0.62, 1.085, 0.360), v3(-0.18, 1.085, 0.360)], 0.62),
            // Read along the truck's longitudinal axis, including reverse. Suspension
            // movement while settling on the ramp should not move the speed needle.
            Which::Plough | Which::FireEngine | Which::Truck => ([motor.revs * 60. / 5000., p.vel.dot(p.att.forward()).abs() / (100. * 0.44704)],
                [v3(-0.456,0.805,0.473),v3(-0.264,0.805,0.473)], 1.12),
            Which::Odyssey | Which::Snowmobile => unreachable!(),
            Which::Kart => ([motor.revs / gears.most, p.vel.length() / 27.5], [v3(-0.059, 0.425, 0.372), v3(0.059, 0.425, 0.372)], 0.52),
            Which::Rally | Which::Buggy | Which::Flux | Which::Coupe | Which::Arc | Which::Tourer | Which::Jade => ([motor.revs * 60. / 8000., p.vel.length() / (140. * 0.44704)],
                [v3(-0.456,0.805,0.473),v3(-0.264,0.805,0.473)], 1.0),
        };
        for (share, at) in shares.into_iter().zip(middles) {
            let turn = Quat::from_axis_angle(V3::FORWARD, deg(125.0 - 250.0 * share.clamp(0.0, 1.0)));
            all.push(Body { scale: size, ..body(if works { Shape::WorksPointer } else { Shape::Needle }, place(at.x+dash.x, at.y+dash.y, at.z+dash.z), p.att * turn, WHITE) });
        }
    }
    // The fire engine draws its own three-axle wheels (front + tandem rear) in `fire_engine::draw_parts`.
    if which == Which::FireEngine {
        return all;
    }
    // Keep the suspension ray beyond droop for projection only. An
    // unloaded wheel still makes no contact mark and carries no force.
    for (i, (at, turned, rolled)) in p.wheels.iter().enumerate() {
        let left = i % 2 == 0;
        let hub = p.att * Quat::from_axis_angle(V3::UP, *turned);
        let outer = if left { hub * Quat::from_axis_angle(V3::UP, deg(180.0)) } else { hub };
        // The suspension supplies the patch. Lower the rigid hub by the same
        // amount the casing gives at the bottom, with no deflection in flight.
        let load = p.loads[i];
        let squash = match which {
            // About 20 mm of static give for a 2.25 tonne pickup. Keep the
            // rim clear of the road even on the outside wheel in a landing.
            Which::Truck => (load / (275_000. * radius)).clamp(0.,0.095),
            Which::Rally => (load / (215_000. * radius)).clamp(0.,0.085),
            Which::Tourer | Which::Jade => (load / (228_000. * radius)).clamp(0.,0.079),
            Which::Coupe | Which::Arc => (load / (255_000. * radius)).clamp(0.,0.072),
            Which::Buggy | Which::Flux => (load / (126_000. * radius)).clamp(0.,0.11),
            _ => 0.,
        };
        let centre = *at - p.att.up() * (radius * squash);
        let tyre = match which {
            Which::Plough | Which::Truck => Shape::TrailWheel,
            Which::Buggy | Which::Flux => {
                let axle = if i<2 { car.make.front } else { -car.make.back };
                let root = place(0.,0.,axle);
                let frame = if left { p.att * Quat::from_axis_angle(V3::UP,deg(180.)) } else { p.att };
                // Move the ball joint with the inner face of the steered hub.
                let pin = centre - outer.right()*0.105;
                let [x,y,z] = (frame.unrotate(pin-root)-v3(0.765,0.40,0.)).to_f32();
                all.push(Body { pose:[x,y,z,0.], ..body(Shape::HareCorner,root,frame,WHITE) });
                Shape::HareWheel
            }
            Which::Rally | Which::Coupe | Which::Arc | Which::Tourer | Which::Jade => {
                // The caliper follows the upright. Only the disc, rim and tyre spin.
                all.push(Body { scale: radius as f32, ..body(Shape::RallyCaliper, centre, outer, WHITE) });
                if matches!(which,Which::Coupe | Which::Arc) { Shape::NorthWheel } else if matches!(which,Which::Tourer | Which::Jade) { Shape::TourWheel } else { Shape::GravelWheel }
            }
            _ => Shape::RoadWheel,
        };
        // Undo spin for the tyre footprint, preserving the steering and camber.
        let unroll = if left { *rolled } else { -*rolled };
        let turn = outer * Quat::from_axis_angle(V3::RIGHT, -unroll);
        let weight = (load / 450.).clamp(0., 1.);
        let pose = [unroll as f32, weight as f32, squash as f32, p.clearance[i] as f32];
        if which==Which::Plough {
            all.push(Body { scale:radius as f32, ..body(Shape::Chains,centre,turn,WHITE) });
        }
        all.push(Body { scale: radius as f32, pose, ..body(tyre, centre, turn, WHITE) });
    }
    all
}

/// Where they stand: on the long ramp, by the row of heavy aircraft. East, north and heading.
const STANDS: [([f64; 2], f64); 14] = [
    ([-35_230.0, -6_440.0], 270.0),
    ([-35_222.0, -6_436.0], 270.0),
    ([-35_214.0, -6_440.0], 270.0),
    ([-35_222.0, -6_450.0], 270.0),
    ([-35_206.0, -6_450.0], 270.0),
    ([-35_206.0, -6_440.0], 270.0),
    ([-35_214.0, -6_450.0], 270.0),
    ([-35_206.0, -6_440.0], 270.0),
    ([-35_206.0, -6_450.0], 270.0),
    ([-35_222.0, -6_450.0], 270.0),
    ([-35_218.0, -6_445.0], 270.0),
    ([-35_218., -6_456.],270.),
    ([-35_228., -6_456.], 270.),
    ([-35_211., -6_456.],270.),
];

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
    loads: [f64;4],
    clearance: [f64;4],
    steer: f64,
}

impl Pose {
    fn of(car: &Car) -> Pose {
        let up = car.att.up();
        Pose { floor: car.floor(), att: car.att, vel: car.vel, loads: car.wheels.map(|w| w.load),
            clearance: car.wheels.map(|w| w.clearance),
            wheels: car.wheels.map(|w| (w.at + up * car.make.radius, w.turned, w.rolled)), steer: car.steer }
    }
    fn between(a: &Pose, b: &Pose, t: f64) -> Pose {
        let turn = |x: f64, y: f64| x + guns_core::math::wrap_pi(y - x) * t;
        Pose {
            floor: a.floor.lerp(b.floor, t),
            att: a.att.nlerp(b.att, t),
            vel: a.vel.lerp(b.vel, t),
            wheels: std::array::from_fn(|i| (a.wheels[i].0.lerp(b.wheels[i].0, t), lerp(a.wheels[i].1, b.wheels[i].1, t), turn(a.wheels[i].2, b.wheels[i].2))),
            clearance: std::array::from_fn(|i| lerp(a.clearance[i],b.clearance[i],t)),
            loads: std::array::from_fn(|i| lerp(a.loads[i],b.loads[i],t)),
            steer: lerp(a.steer, b.steer, t),
        }
    }
}

pub struct Wheels {
    pub fire_rig: [fire_engine::Rig; 2],
    pub fire_station: crate::blaze::engine::Station,
    pub fire_duty: crate::blaze::engine::Duty,
    snow_job: plough::Snow,
    fences: fences::Fences,
    marines: Option<Box<marines::Landing>>,
    pub(crate) winter: Option<Box<winter::Resort>>,
    snow_offer: Option<(usize, Device)>,
    pub which: Which,
    pub car: Car,
    pub hands: hands::Hands,
    pub near: Near,
    parked: Vec<Solid>,
    roadside: Vec<Solid>,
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
    /// The strip of cars, what this one has learned at the wheel, and how long it has been stuck.
    pub cars: cars::Strip,
    pub lessons: lessons::Lessons,
    pub stuck: Stuck,
    /// What was done since the last tick, for the lessons, and whether anything was pressed.
    doing: [bool; 7],
    pressed: bool,
    /// Where the strip and the cap of the car were last drawn, for a thumb on glass.
    strip_at: std::cell::Cell<Option<cars::Layout>>,
    car_cap: std::cell::Cell<[f32; 4]>,
    /// Where BACK ON THE ROAD was last drawn, for a thumb on glass.
    road_cap: std::cell::Cell<[f32; 4]>,
    /// Metres that it has gone.
    pub gone: f64,
    /// How hard it last ran into something, m/s, and how long ago.
    pub knock: (f64, f64),
    /// Strictly cosmetic wear (dust and bump patina), 0..=1. Never degrades handling or fails the drive.
    pub wear: f32,
    pub scuffs: u32,
    /// Dynamic weather and light progression along the drive.
    pub sky: DriveSky,
    /// Lookouts, towns, fuel stops, roadside finds, and fog-of-war discovery map.
    pub explore: Exploration,
    /// In-vehicle music & highway weather radio.
    pub radio: DriveRadio,
    /// Open-world walking, parked vehicles, and optional split-screen companion when driving freely.
    world: Option<OpenWorld>,
    /// The rally stages as places, and who is in one.
    pub(crate) stages: stages::Stages,
    pub(crate) jumps: jumps::Jumps,
    /// What whoever joins as the second driver has learned on other days.
    pub(crate) second_knows: u8,
    strip: strip::Strip,
    ski_bases: Vec<skibase::Stop>,
    track: Option<Box<karting::Track>>,
    pub(crate) derby: Option<Box<derby::Derby>>,
    pickup: Option<pickup::Pickup>,
    /// The jet he came in, where it was parked.
    own_jet: Option<JetFrame>,
    /// He has climbed into a jet: see [`Wheels::take_jet`].
    climbed_in: bool,
}

impl Wheels {
    pub fn new(which: Which, land: &dyn Land) -> Wheels {
        let (at, heading) = STANDS[which as usize];
        Wheels::at(which, at, deg(heading), land)
    }

    /// Open-world driving at Elmendorf ramp (kept compatible with existing walking/fleet tests).
    pub fn open_world(land: &dyn Land) -> Wheels {
        let mut w = Wheels::new(Which::Truck, land);
        let fleet = [
            (Which::Rally, [-35_222.0, -6_443.0], 270.0),
            (Which::Tug, [-35_222.0, -6_429.0], 270.0),
            (Which::Tourer, [-35_214.0, -6_443.0], 270.0),
        ]
        .into_iter()
        .map(|(which, at, heading)| Parked::at(which, at, deg(heading), land))
        .collect();
        w.explore.events.survey(land);
        w.explore.map.reveal([w.car.pos.x, w.car.pos.z]);
        w.world = Some(OpenWorld {
            bowl:Default::default(),
            games: Default::default(),
            pads: Default::default(),
            walk: Walk::default(),
            air: [None, None],
            stand: tandem::Stand::new(land),
            vessel: None,
            joined: false,
            easy_jet: false,
            parked_choice: None,
            pilot_car: None,
            roads: land.built().map(|b| b.roads.clone()),
            relief: atlas::Relief::survey(land),
            fleet,
            taken: Vec::new(),
            steps: 0,
            stepped: false,
            cut: false,
            companion: None,
            saved_at: [w.car.pos.x, w.car.pos.z],
            save_dirty: false,
            saved_lessons: 0,
        });
        w
    }

    /// Resume on the same map, including off-road. Only a fresh departure snaps to a lane.
    pub fn free_drive(land: &dyn Land, saved: Option<&DriveSave>) -> Wheels {
        let pacific = *land.map() == maps::PACIFIC;
        let saved = saved.filter(|s| s.pacific == pacific);
        let (which, at, heading) = match saved.filter(|s| s.has_saved) {
            Some(s) => (s.which, s.at, s.heading),
            None => {
                let (at, h) = highway::departure_pose(land);
                (Which::Truck, at, h)
            }
        };
        Self::depart_from(land, saved, which, at, heading)
    }

    fn depart_from(land: &dyn Land, saved: Option<&DriveSave>, which: Which, at: [f64;2], heading: f64) -> Wheels {
        let pacific = *land.map() == maps::PACIFIC;
        let level = saved.filter(|s| s.has_saved && s.at == at).and_then(|s| s.level);
        let mut w = Wheels::at_level(which, at, heading, land, level);
        if let Some(s) = saved.filter(|s| s.has_saved) {
            w.cars.plough = s.plough;
            w.cars.engine = s.engine;
            w.fire_duty.best_saved = s.fire_best;
            w.wear = s.wear;
            w.sky = s.sky;
            w.radio = DriveRadio::from_id(&s.radio);
            w.explore.fuel = s.fuel;
            w.car.charge = s.charge;
            w.explore.lookouts = s.lookouts;
            w.explore.towns = s.towns;
            w.explore.fuel_stops = s.fuel_stops;
            w.explore.finds = s.finds;
            w.explore.map = s.map.clone();
            w.explore.manifest = s.manifest;
            w.explore.best = s.best;
            w.explore.events.times=s.event_times;
            w.explore.events.records=s.roadside;
            w.explore.events.stamps.bits=s.stamps;
            w.lessons = lessons::Lessons::saved(s.lessons);
            w.second_knows = s.second_lessons;
        }
        // The pictures of the cars are made before anybody asks for them.
        cars::keep_all();
        if let Some(s) = saved.filter(|s| s.has_saved) {
            w.stages.records = s.stages.clone();
        }
        w.stages.survey = Some(stages::survey(land));
        if !pacific && *land.map() == maps::ALASKA {
            w.strip = strip::Strip::lay(land);
            w.track = Some(Box::new(karting::Track::lay(land)));
            let mut derby = derby::Derby::lay(land);
            if let Some(s) = saved.filter(|s| s.has_saved) {
                derby.best = s.derby_best;
            }
            w.derby = Some(Box::new(derby));
            w.jumps = jumps::Jumps::lay(land);
            if let Some(s) = saved.filter(|s| s.has_saved) {
                w.jumps.records = s.jumps;
            }
            w.snow_job=plough::Snow::lay(land);
            if let Some(s)=saved {
                w.snow_job.star=s.plough_star;
                w.snow_job.resume(&s.snow_cuts);
            }
            w.fire_station = crate::blaze::engine::Station::lay(land);
         }
        if pacific { w.explore.coast_stops = coast::arrivals(land); }
        else { w.explore.events.survey(land); }
        w.explore.map.reveal(at);
        if *land.map() == maps::ALASKA {
            // Use the same placements for drawing and collision. Only the narrow pump plinth
            // blocks the vehicle, leaving both sides under the canopy open for loading.
            for site in supplies::clearings().iter().map(|s| s.at).chain(doors::DOORS.iter().map(|d| d.at)) {
                let eye = v3(site[0], 0.0, site[1]);
                for b in w.explore.bodies(eye, land).into_iter().chain(doors::bodies(eye, land)) {
                    let mut centre = b.at;
                    let half = match b.shape {
                        Shape::FuelTruck => {
                            use guns_render::guns_world::access::{TRUCK_HALF, TRUCK_REAR, TRUCK_FRONT};
                            centre = b.at + b.turn.forward() * (0.5 * (TRUCK_FRONT + TRUCK_REAR));
                            [TRUCK_HALF, 0.5 * (TRUCK_FRONT - TRUCK_REAR)]
                        }
                        Shape::FuelIsland => [0.84, 3.9],
                        Shape::TrailKiosk => [1.34, 0.22],
                        Shape::Car | Shape::Pickup | Shape::Bus => [1.0, size(b.shape).1 * 0.5],
                        Shape::Person => [0.26; 2],
                        _ => continue,
                    };
                    w.roadside.push(Solid {
                        at: [centre.x, centre.z], heading: b.turn.forward().heading(), half,
                        top: b.at.y + 2.0, vel: V3::ZERO, who: 0,
                    });
                }
            }
            w.roadside.extend(bowl::furniture());
            w.roadside.extend(w.fire_station.solids.iter().copied());
            w.ski_bases = skibase::furniture(land,&mut w.roadside);
            w.parked.extend_from_slice(&w.roadside);
        }
        // Park alternative vehicles at the Elmendorf ramp so walking up to them there always works too.
        let fleet = [
            (Which::Rally, [-35_222.0, -6_443.0], 270.0),
            (Which::Tourer, [-35_214.0, -6_443.0], 270.0),
            (Which::Tug, [-35_222.0, -6_429.0], 270.0),
        ]
        .into_iter()
        .chain([(-36712.,-24653.),(-36706.,-24653.)].into_iter()
            .filter(|_| w.sky.snowy() && *land.map()==maps::ALASKA)
            .filter(|&(x,z)| sq(at[0]-x)+sq(at[1]-z)>24.)
            .map(|(x,z)| (Which::Plough,[x,z],180.)))
        .chain(w.fire_station.present.then_some((
            Which::FireEngine,
            w.fire_station.engine_at,
            guns_core::units::to_deg(w.fire_station.engine_heading),
        )).into_iter().filter(|&(_, p, _)| sq(at[0] - p[0]) + sq(at[1] - p[1]) > 36.0 && which != Which::FireEngine))
        .chain(bowl::PARK.into_iter().filter(|p| *land.map()==maps::ALASKA &&
            sq(at[0]-p[0])+sq(at[1]-p[1])>25.).map(|p|(Which::Snowmobile,p,270.)))
        .chain(derby::shed_machines().into_iter().filter(|(_, p, _)| *land.map()==maps::ALASKA &&
            sq(at[0]-p[0])+sq(at[1]-p[1])>25.).map(|(v, p, h)| (v, p, h.to_degrees())))
        .filter(|_| !pacific)
        .filter(|(v, _, _)| *v != which || sq(at[0] + 35_222.0) + sq(at[1] + 6_436.0) > 400.0)
        .map(|(v, p, h)| Parked::at(v, p, deg(h), land))
        .collect();
        w.world = Some(OpenWorld {
            bowl:bowl::Bowl::resume(saved.map_or([false;2],|s|s.sled_stars)),
            games: Default::default(),
            pads: Default::default(),
            walk: Walk::default(),
            air: [None, None],
            stand: tandem::Stand::new(land),
            vessel: None,
            joined: false,
            easy_jet: false,
            parked_choice: None,
            pilot_car: None,
            roads: land.built().map(|b| b.roads.clone()),
            relief: atlas::Relief::survey(land),
            fleet,
            taken: Vec::new(),
            steps: 0,
            stepped: false,
            cut: true,
            companion: None,
            saved_at: at,
            save_dirty: saved.is_none_or(|s| !s.has_saved),
            saved_lessons: w.lessons.done,
        });
        w
    }

    /// On whatever is under it there: the ground, or a road that stands over it.
    pub fn at(which: Which, at: [f64; 2], heading: f64, land: &dyn Land) -> Wheels {
        Self::at_level(which, at, heading, land, None)
    }

    fn at_level(which: Which, at: [f64; 2], heading: f64, land: &dyn Land, level: Option<f64>) -> Wheels {
        let high = level.unwrap_or_else(|| land.height(at[0], at[1]));
        let mut near = Near::default();
        near.look(v3(at[0], 0.0, at[1]), land);
        let car = Car::new(which.make(), at, heading, near.footing(at, high, land, None).height + 0.05);
        let pose = Pose::of(&car);
        Wheels {
            fire_rig: [fire_engine::Rig::default(); 2],
            fire_station: Default::default(),
            fire_duty: Default::default(),
            snow_job: Default::default(),
            fences: Default::default(),
            marines: None,
            winter: None,
            snow_offer: None,
            motor: Motor::new(gears(which)),
            trail: Trail::default(),
            loose: [0.0; 4],
            device: Device::None,
            hoots: false,
            hooted: None,
            tried: Tried::default(),
            cars: cars::Strip::default(),
            lessons: lessons::Lessons::default(),
            stuck: Stuck::default(),
            doing: [false; 7],
            pressed: false,
            strip_at: std::cell::Cell::new(None),
            car_cap: std::cell::Cell::new([0.0; 4]),
            road_cap: std::cell::Cell::new([0.0; 4]),
            gone: 0.0,
            which,
            car,
            hands: Default::default(),
            near,
            roadside: Vec::new(),
            parked: if *land.map() == maps::ALASKA { parked() } else { Vec::new() },
            before: pose,
            now: pose,
            shown: pose,
            follow: Follow::default(),
            inside: false,
            time: 0.0,
            knock: (0.0, 9.0),
            wear: 0.0,
            scuffs: 0,
            sky: DriveSky::default(),
            pickup: None,
            own_jet: None,
            climbed_in: false,
            explore: {
                let mut ex = Exploration::default();
                ex.region = land.map();
                ex
            },
            radio: DriveRadio::default(),
            world: None,
            stages: stages::Stages::default(),
            jumps: jumps::Jumps::default(),
            second_knows: 0,
            strip: strip::Strip::default(),
            ski_bases:Vec::new(),
            track: None,
            derby: None,
        }
    }

    /// Back onto the road upright (in Free Drive, recovers to the nearest road facing the right way without losing progress).
    pub fn again(&self, land: &dyn Land) -> Wheels {
        if let Some(m) = &self.marines { return Self::landing(land,m.pair); }
        if let Some(world) = &self.world {
            // The disk save describes just the lead car. Rebuild both seats before
            // the first render, with fresh controls and each driver's own camera.
            let guest = world.companion.as_deref().or(world.pilot_car.as_deref());
            let heat = self.explore.kart.as_ref().and_then(|_| self.kart_sprint(land));
            let mut w = heat.unwrap_or_else(|| {
                let mut drive = Wheels::free_drive(land, Some(&self.snapshot()));
                drive.snow_job=self.snow_job.clone();
                drive.recover_to_road(land);
                if let Some(next) = &mut drive.world {
                    next.parked_choice = guest.map(|c| c.which).or(world.parked_choice);
                }
                if guest.is_some() { drive.add_second_player(land); }
                drive.explore.navigation = self.explore.navigation.clone();
                drive.explore.second_route = self.explore.second_route.clone();
                drive.explore.pass_arrivals = self.explore.pass_arrivals;
                drive
            });
            w.inside = self.inside;
            w.device = self.device;
            w.scuffs = self.scuffs;
            if let Some(next) = &mut w.world {
                next.joined = world.joined;
                next.pads = world.pads;
                next.games.base = world.games.base;
                next.games.pass = world.games.pass;
                if let (Some(old), Some(new)) = (guest, next.companion.as_mut()) {
                    new.inside = old.inside;
                    new.device = old.device;
                    new.wear = old.wear;
                    new.scuffs = old.scuffs;
                }
            }
            w
        } else {
            Wheels { inside: self.inside, ..Wheels::new(self.which, land) }
        }
    }

    /// Switch to the next vehicle. In open-world Free Drive, swaps right where you are on the road;
    /// in fixed ramp modes, respawns at that vehicle's stand.
    pub fn change(&mut self, land: &dyn Land) {
        if self.world.is_some() {
            self.switch_vehicle_in_place(land);
            return;
        }
        let here = self.which.next();
        let parked = std::mem::take(&mut self.parked);
        *self = Wheels { inside: self.inside, parked, ..Wheels::new(here, land) };
    }

    /// Pick the next vehicle right where you are on the road, keeping place, fuel, discoveries, weather, and Player 2.
    pub fn switch_vehicle_in_place(&mut self, land: &dyn Land) {
        let speed = self.car.speed();
        self.which = self.which.next();
        let heading = self.car.att.forward().heading();
        let at = [self.car.pos.x, self.car.pos.z];
        self.near.look(self.car.pos, land);
        let y = self.near.footing(at, self.car.floor().y, land, None).height + 0.08;
        let charge = self.car.charge;
        self.car = Car::new(self.which.make(), at, heading, y);
        self.car.charge = charge;
        self.car.vel = self.car.att.forward() * speed.clamp(-self.which.make().back_speed, self.which.make().top_speed);
        self.motor = Motor::new(gears(self.which));
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
        self.explore.notice = Some(explore::Notice {
            title: self.which.label().into(),
            detail: match self.which {
                Which::Buggy => "LONG TRAVEL - CROSS COUNTRY",
                Which::Coupe => "REAR DRIVE - ROAD SPRINTS",
                Which::Plough => "FOUR WHEEL DRIVE",
                Which::FireEngine => "ALL WHEEL DRIVE",
                Which::Snowmobile => crate::words::SLED,
                Which::Odyssey => "ELECTRIC RC",
                Which::Kart => "SINGLE SPEED - TIGHT TURNS",
                Which::Arc => "418 KW  /  AWD",
                Which::Flux => "192 KW  /  AWD",
                Which::Jade => "545 KW  /  AWD",
                Which::Tourer => "ALL WHEEL DRIVE - TOURING",
                Which::Truck => "HIGH CLEARANCE - TRAILS",
                Which::Rally => "ALL WHEEL DRIVE - GRAVEL",
                Which::Tug => "LOW GEARS - AIRFIELD",
            }.into(),
            left: 3.0,
        });
        if let Some(w) = &mut self.world {
            w.cut = true;
            w.save_dirty = true;
        }
    }

    /// One press back onto the right-hand lane of the nearest drivable road, upright and facing the right way.
    pub fn recover_to_road(&mut self, land: &dyn Land) {
        let heading = self.car.att.forward().heading();
        let (at, new_heading, y) = rough::reset(&self.car,land)
            .or_else(|| highway::snap_to_road([self.car.pos.x, self.car.pos.z], heading, land))
            .unwrap_or(([self.car.pos.x, self.car.pos.z], heading, land.height(self.car.pos.x, self.car.pos.z) + 0.12));
        let charge = self.car.charge;
        self.car = Car::new(self.which.make(), at, new_heading, y);
        self.car.charge = charge;
        self.near = Near::default();
        self.near.look(self.car.pos, land);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
        self.hands.rest();
        self.stuck.clear();
        if let Some(w) = &mut self.world {
            w.cut = true;
            w.save_dirty = true;
        }
    }

    /// The next car in the strip, or the one before, where you are.
    pub fn step_car(&mut self, way: cars::Way, land: &dyn Land) {
        self.pick_car(self.cars.next(self.which, way), land);
    }

    /// The car of whoever sits at `seat`, one step through the strip, from the pause page. The second driver's is put down
    /// at its next tick, when what stands about it is known.
    pub fn step_car_at(&mut self, seat: usize, way: cars::Way, land: &dyn Land) {
        if seat == 0 {
            self.step_car(way, land);
        } else if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) && c.person().is_none() {
            c.wanted = Some(c.cars.next(c.which, way));
        }
    }

    /// The complete road book under Settings.
    pub fn all_trips(&mut self, land: &dyn Land) {
        self.cancel_planner(explore::MapView::Full);
        self.preview_route(land);
        self.hands.rest();
    }

    /// The next weather over the drive, and the truck's radio turned: what the pause page does.
    pub fn next_weather(&mut self) {
        self.sky.cycle();
        if let Some(w) = &mut self.world {
            w.save_dirty = true;
        }
    }

    pub fn turn_radio(&mut self) {
        self.radio.turn();
        if let Some(w) = &mut self.world {
            w.save_dirty = true;
        }
    }

    /// Whether something begun from the drive is going on: a resort, a sprint, the karts, a race, a route, the base. The
    /// pause page then offers the way back to plain driving where its line of the rally is.
    pub fn in_a_game(&self) -> bool {
        self.winter.is_some()
            || self.explore.sprint.is_some()
            || self.explore.kart.is_some()
            || self.explore.rival.is_some()
            || self.explore.navigation.is_some()
            || self.explore.second_route.is_some()
            || self.explore.pass_arrivals.is_some()
            || self.explore.finish.iter().any(Option::is_some)
            || self.world.as_ref().is_some_and(|w| w.games.base || w.games.pass != together::Pass::Off || w.games.open())
    }

    /// That car where you stand, at the speed you had: on the spot, and never inside anything or under the ground.
    pub fn pick_car(&mut self, to: Which, land: &dyn Land) {
        if self.is_walking() || self.craft().is_some() || self.jet_for(0).is_some() || to == self.which {
            return;
        }
        let (speed, charge) = (self.car.speed(), self.car.charge);
        let taken: Vec<[f64; 2]> = self.world.as_ref().map(|w| w.taken.clone()).unwrap_or_default();
        let about = self.about();
        self.car = cars::set_down(&self.car, to, land, &about, &taken);
        (self.car.charge, self.which) = (charge, to);
        // At the speed it had, as near as the new car can go.
        self.car.vel = self.car.att.forward() * speed.clamp(-self.which.make().back_speed, self.which.make().top_speed);
        self.motor = Motor::new(gears(self.which));
        self.near = Near::default();
        self.near.look(self.car.pos, land);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
        self.follow = Follow::default();
        self.trail.lift();
        self.stuck.clear();
        // The strip says what it is, so nothing else does.
        self.explore.notice = None;
        self.cars.left = cars::STAYS;
        self.doing[Lesson::Car as usize] = true;
        if let Some(w) = &mut self.world {
            w.cut = true;
            w.save_dirty = true;
        }
    }

    /// Which way the hand asks the wheel to turn, -1 to 1, whatever the car makes of it.
    pub fn wheel(&self) -> f64 {
        self.hands.turning()
    }

    /// Whether a guide line is laid from here to somewhere.
    pub fn guided(&self) -> bool {
        self.explore.navigation.is_some()
    }

    /// The box the car in hand fills on the ground, and what stands about it that another car must not be put inside.
    pub fn car_box(&self) -> Solid {
        car_solid(&self.car)
    }

    pub fn stands(&self) -> &[Solid] {
        &self.parked
    }

    /// Where the strip of cars was last drawn, if it is showing.
    pub fn strip(&self) -> Option<cars::Layout> {
        self.strip_at.get().filter(|_| self.cars.shown())
    }

    /// Where the cap of the car and BACK ON THE ROAD were last drawn, for a thumb on glass.
    pub fn car_cap(&self) -> [f32; 4] {
        self.car_cap.get()
    }

    pub fn road_cap(&self) -> [f32; 4] {
        self.road_cap.get()
    }

    /// What stands about the car that another car must not be put inside.
    fn about(&self) -> Vec<Solid> {
        let mut about: Vec<Solid> = self.parked.clone();
        if let Some(w) = &self.world {
            about.extend(w.fleet.iter().map(Parked::solid));
            if let Some(c) = &w.companion {
                about.push(car_solid(&c.car));
            }
            if let Some(c) = w.parked_pilot() {
                about.push(car_solid(&c.car));
            }
        }
        about
    }

    /// Whether a thumb on glass asked for a car: on the cap of the car in the corner, which goes one on, or on another car
    /// in the strip while it shows. `wide` is the picture's width in the units of the overlay.
    fn glass_car(&self, input: &DeviceInput, wide: f32) -> Option<Which> {
        if self.device != Device::Touch || input.pressed & button::A == 0 || self.is_walking() || self.craft().is_some() {
            return None;
        }
        let at = [(input.touch[0] + 1.0) * 0.5 * wide, (1.0 - input.touch[1]) * 0.5 * guns_render::overlay::HEIGHT];
        let cap = self.car_cap.get();
        if (cap[0]..cap[2]).contains(&at[0]) && (cap[1]..cap[3]).contains(&at[1]) {
            return Some(self.cars.next(self.which, cars::Way::On));
        }
        if !self.cars.shown() {
            return None;
        }
        // A strip that was drawn for another width is no guide.
        self.strip_at.get().filter(|strip| strip.box_[2] <= wide + 0.5).and_then(|strip| cars::picked(&strip, at)).map(|n| self.cars.offset(self.which, n))
    }

    /// Snapshot the current open-world place, vehicle, fuel, wear, weather, radio, and discovery map for saving.
    pub fn snapshot(&self) -> DriveSave {
        let (at, heading) = match self.person() {
            Some(p) => ([p.pos.x, p.pos.z], p.heading),
            None => ([self.car.pos.x, self.car.pos.z], self.car.att.forward().heading()),
        };
        let level = Some(self.person().map_or_else(|| self.car.floor().y, |p| p.pos.y));
        DriveSave {
            sled_stars:[self.sled_star(0),self.sled_star(1)],
            plough:self.cars.plough, plough_star:self.snow_job.star, engine:self.cars.engine, fire_best:self.fire_duty.best_saved, snow_cuts:self.snow_job.cuts(),
            jumps:self.jumps.records,
            derby_best:self.derby.as_ref().and_then(|d| d.best),
            charge:self.car.charge, level, lessons:self.lessons.done, stages:self.stages.records.clone(),
            second_lessons:self.second_knows | self.companion().map_or(0, |c| c.lessons.done),
            ..DriveSave::capture(at,heading,self.which,self.wear,self.sky,&self.radio,&self.explore)
        }
    }

    /// Returns a fresh save snapshot whenever place, vehicle, discoveries, or settings changed.
    pub fn take_save(&mut self) -> Option<DriveSave> {
        let Some(w) = &mut self.world else { return None };
        let cur = match &w.walk.person {
            Some(p) => [p.pos.x, p.pos.z],
            None => [self.car.pos.x, self.car.pos.z],
        };
        let moved = sq(cur[0] - w.saved_at[0]) + sq(cur[1] - w.saved_at[1]) > 20.0 * 20.0;
        let second = self.second_knows | w.companion.as_ref().map_or(0, |c| c.lessons.done);
        if !(w.save_dirty || self.explore.dirty || moved || self.lessons.learned(w.saved_lessons) || second != self.second_knows) {
            return None;
        }
        self.second_knows = second;
        w.saved_lessons = self.lessons.done;
        w.saved_at = cur;
        w.save_dirty = false;
        self.explore.dirty = false;
        Some(self.snapshot())
    }

    /// These stand about today, and nothing else does.
    pub fn stand_among(&mut self, all: Vec<Solid>) {
        self.parked = all;
        self.parked.extend_from_slice(&self.roadside);
        self.parked.extend(self.own_jet.iter().flat_map(|jet| aircraft(jet.kind, jet.pos, jet.att.forward().heading(), V3::ZERO, OWN_JET)));
        self.stand_tandem();
    }

    /// Whether he has climbed into a jet since anybody asked.
    pub(crate) fn take_jet(&mut self) -> bool {
        std::mem::take(&mut self.climbed_in)
    }

    /// The car stays where it is while he flies, and he is beside it when he comes again.
    pub(crate) fn left_for_the_jet(&self) -> DriveSave {
        DriveSave { at: [self.car.pos.x, self.car.pos.z], heading: self.car.att.forward().heading(), level: Some(self.car.floor().y), ..self.snapshot() }
    }

    pub(crate) fn jet_help(&mut self, easy: bool) {
        if let Some(world) = &mut self.world { world.easy_jet = easy; }
    }

    pub fn is_open_world(&self) -> bool {
        self.world.is_some()
    }

    /// Number of split-screen panes (1 solo, 2 when a second player joins in Free Drive).
    pub fn panes(&self) -> usize {
        if let Some(m) = &self.marines { return if m.pair { 2 } else { 1 }; }
        if self.companion().is_some() || self.wingman().is_some() { 2 } else { 1 }
    }

    pub fn companion(&self) -> Option<&Companion> {
        self.world.as_ref().and_then(|w| w.companion.as_deref())
    }

    pub fn companion_mut(&mut self) -> Option<&mut Companion> {
        self.world.as_mut().and_then(|w| w.companion.as_deref_mut())
    }

    pub fn derby(&self) -> Option<&derby::Derby> {
        self.derby.as_deref()
    }

    pub fn derby_mut(&mut self) -> Option<&mut derby::Derby> {
        self.derby.as_deref_mut()
    }

    pub fn jumps_result(&self, pane: usize) -> Option<(usize, u32)> {
        self.jumps.drivers.get(pane)?.result.map(|(id, m, _)| (id, m))
    }

    pub(crate) fn set_pads(&mut self, pads: [crate::couch::LocalPad; 2]) {
        if let Some(m) = &mut self.marines { m.pads = pads; }
        if let Some(world) = &mut self.world { world.pads = pads; }
    }

    pub(crate) fn timing_activity(&self) -> &'static str {
        if self.marines.is_some() { return "marines"; }
        if self.winter.is_some() { return "resort"; }
        if self.explore.kart.is_some() { return "karts"; }
        if self.wingman().is_some() {
            return if self.jet_for(0).is_some() && self.jet_for(1).is_some() { "jets" } else { "mixed" };
        }
        if self.craft().is_some() { return "water"; }
        if self.companion().is_some_and(|c| c.person().is_some() != self.is_walking()) {
            return "walk_drive";
        }
        if self.is_walking() { "walk" } else { "drive" }
    }

    pub fn pad_hint(&self, seat: usize) -> Option<&'static str> {
        if let Some(m) = &self.marines { return m.pads.get(seat)?.hint(); }
        let world = self.world.as_ref()?;
        world.pads.get(seat)?.hint().or_else(|| world.games.release_pedals[seat].then_some("RELEASE TRIGGERS"))
    }

    /// Let a second controller join in split screen whenever one appears on the couch.
    pub fn meet(&mut self, people: [bool; PLACES], land: &dyn Land) {
        if let Some(m) = &mut self.marines { m.pair = people[1]; return; }
        let Some(world) = &mut self.world else { return };
        if people[1] {
            world.joined = true;
            self.add_second_player(land);
        } else if world.joined {
            // A pad losing its connection still owns the seat. Only a deliberate
            // departure from the couch removes its vehicle and second viewport.
            world.joined = false;
            world.companion = None;
            world.air = [None, None];
            world.parked_choice = None;
            world.pilot_car = None;
            world.cut = true;
            self.explore.rival = None;
            self.explore.second_route = None;
            self.explore.pass_arrivals = None;
            self.explore.finish[1] = None;
        }
    }

    /// Join on foot beside the parked pair, or follow the driver on the road.
    pub fn add_second_player(&mut self, land: &dyn Land) {
        if self.world.is_none() || self.panes() > 1 {
            return;
        }
        let h = self.car.att.forward().heading();
        let (s, c) = sin_cos(h);
        // Fall back to following with room to accelerate on single-lane roads.
        let behind = [self.car.pos.x - s * 16.0, self.car.pos.z - c * 16.0];
        let (at, heading) = if self.is_walking() {
            // Keep the second door and its forward path clear of the ramp fleet.
            let side = [self.car.pos.x - 4.8 * c, self.car.pos.z + 4.8 * s];
            let crowded = self.world.as_ref().is_some_and(|w| w.fleet.iter().any(|p| {
                sq(p.car.pos.x - side[0]) + sq(p.car.pos.z - side[1]) < sq(5.0)
            }));
            let stagger = if crowded { 6.5 } else { -2.0 };
            ([side[0] + stagger * s, side[1] + stagger * c], h)
        } else {
            // A road recovery can cross the entire airfield. Joining must stay within sight
            // even on an apron or trail with no mapped lanes. Check the actual lane point
            // because the road index can return a distant segment from a nearby cell.
            let clear = |at: [f64; 2]| {
                let p = v3(at[0], self.car.pos.y, at[1]);
                let fleet = self.world.iter().flat_map(|w| w.fleet.iter().map(Parked::solid));
                !self.near.solids.iter().chain(&self.parked).copied().chain(fleet).chain(self.snow_job.traffic().filter(|_| self.sky.snowy())).any(|solid| {
                    solid.top > p.y && Solid { half: solid.half.map(|r| r + 3.), ..solid }.holds(p).is_some()
                })
            };
            highway::adjacent_lane(self.car.pos, h, land).filter(|(p, _)| clear(*p)).or_else(|| {
                let lane = land.built()?.roads.nearest_drivable(behind, h, 6.)?;
                (sq(lane.at[0] - behind[0]) + sq(lane.at[1] - behind[1]) <= sq(6.) && clear(lane.at))
                    .then_some((lane.at, lane.heading))
            }).unwrap_or_else(|| {
                let at = [16., 10., 22.].map(|d| [self.car.pos.x - s*d, self.car.pos.z - c*d]);
                (at.into_iter().find(|p| clear(*p)).unwrap_or(behind), h)
            })
        };
        let p2_which = self.world.as_mut().and_then(|w| w.parked_choice.take()).unwrap_or(match self.which {
            Which::Tourer => Which::Truck,
            _ => Which::Tourer,
        });
        self.explore.second_route = self.explore.navigation.clone();
        let mut comp = Companion::at_level(p2_which, at, heading, land, Some(self.car.floor().y));
        if let Some(heat) = self.explore.sprint.as_ref().filter(|race| race.odyssey()) {
            comp = Companion::at(p2_which,odyssey::point(self.explore.rc_start(), [2.,0.]),0.,land);
            self.explore.rival = Some(heat.restart());
        }
        if self.is_walking() {
            // A late join can put the guest beside another row of parked cars.
            // Include the actual fleet and host when choosing the clear doorway.
            let obstacles: Vec<_> = self.parked.iter().copied().chain([car_solid(&self.car)])
                .chain(self.world.iter().flat_map(|world| world.fleet.iter().map(Parked::solid))).collect();
            comp.walk.leave(&comp.car, &comp.near, &obstacles, land);
        }
        comp.lessons = lessons::Lessons::saved(self.second_knows);
        if let Some(w) = &mut self.world {
            w.companion = Some(Box::new(comp));
            w.cut = true;
        }
    }

    /// All active player car positions (for traffic give-way and horn checks).
    pub fn positions(&self) -> Vec<V3> {
        let mut out = vec![self.frame().player.pos];
        if let Some(p2) = self.companion() {
            out.push(p2.position());
        }
        out
    }

    /// Dynamic driving sky & coastal weather for open-world Alaska drives.
    pub fn conditions(&self, land: &dyn Land) -> Option<Conditions> {
        self.conditions_at(land, self.frame().player.pos)
    }

    /// Both travellers share the same clock, but fog and snowfall depend on their location.
    pub fn conditions_at(&self, land: &dyn Land, pos: V3) -> Option<Conditions> {
        if self.world.is_none() || (!land.map().northern && *land.map() != maps::PACIFIC) {
            return None;
        }
        let coastal = guns_core::math::smoothstep(-pos.z, 22_000.0, 32_000.0);
        let mut c = self.sky.conditions(land.map(), pos.y, coastal);
        // Add extinction, so the transition stays smooth even on a clear day.
        let fog = self.sky.fog(pos,coastal) as f32;
        if fog > 0. { c.weather.visibility = (c.weather.visibility.recip() + fog/820.).recip(); }
        Some(c)
    }

    fn trackside(&self, b: Body) -> [Option<Body>;2] {
        if matches!(b.shape,Shape::Car | Shape::Wagon | Shape::Pickup) {
            let (car,snow) = guns_render::land::parked_pair(b);
            return [Some(car),self.sky.snowy().then_some(snow)]
        }
        if b.shape == Shape::StageArch {
            let glow = 0.08*self.sky.lamps(&maps::ALASKA);
            return [Some(Body { pose: [0.,0.,0.,glow], ..b }),None]
        }
        if b.shape != Shape::Person { return [Some(b),None] }
        let passing = |car: &Car| {
            let near = ((26.-(car.pos-b.at).length())/12.).clamp(0.,1.);
            near*(car.speed().abs()/5.).min(1.)
        };
        let mut wave = passing(&self.car);
        if let Some(other) = self.companion() { wave = wave.max(passing(&other.car)); }
        let index = b.tint[0] as usize;
        [Some(guns_render::guns_life::spectator(b.at,b.turn.forward().heading(),index,self.time,self.sky.snowy(),wave)),None]
    }

    /// Roadside highway mileposts, turnaround warning boards, lookouts, fuel stops, and finds near `eye`.
    pub fn corridor_bodies(&self, eye: V3, land: &dyn Land) -> Vec<Body> {
        if self.world.is_none() { return Vec::new(); }
        let mut out = Vec::new();
        if *land.map() == maps::ALASKA {
            out = highway::roadside_bodies(eye, land);
            out.extend(self.explore.bodies(eye, land));
            out.extend(doors::bodies(eye, land));
            for stop in &self.ski_bases { stop.draw(self,eye,land,&mut out); }
            self.explore.events.markers(eye,land,&mut out);
        } else if *land.map() != maps::PACIFIC { return out; }
        else if let Some(built) = land.built() {
            out.extend(built.curbside.iter().filter_map(|(body,_)|
                ((body.at-eye).length_sq() < sq(360.)).then_some(*body)));
        }
        odyssey::course(eye,land,self.time,&mut out);
        // The stages: arches from far off, flags and signs from near, and paper at a finish just gone through.
        if *land.map() == maps::ALASKA {
            out.extend(stages::scene(self, eye));
            self.strip.draw(self,eye,&mut out);
            self.kart_scene(eye,&mut out);
            if let Some(d) = &self.derby {
                out.extend(derby::scene(d, eye, land, self.sky.snowy(), self.sky.lamps(&maps::ALASKA)));
            }
            if self.sky.snowy() {
                let drivers=[self.car.pos,self.companion().map_or(self.car.pos,|c| c.car.pos)];
                self.snow_job.draw(eye,land,&drivers,&mut out);
            }
            self.bowl_scene(eye,land,&mut out);
            self.fire_station.draw(eye, self.time, self.fire_duty.bell_left > 0.0, self.sky.lamps(land.map()).max(0.20), &mut out);
            crate::blaze::engine::fight::draw_hoses(&self.fire_duty, land, &mut out);
            self.jumps.draw(eye,self.sky.snowy(),&mut out);
            rough::draw(eye,land,self.sky.road_weather(eye).0 as f32,&mut out);
            out.extend(stages::confetti(self, eye));
        }
        let races = [&self.explore.sprint, &self.explore.rival];
        let mut arch = |([x,z], h): ([f64;2], f64), tint| {
            if sq(x - eye.x) + sq(z - eye.z) < sq(700.0) {
                out.push(Body {
                    shape: Shape::StageArch, at: v3(x, land.height(x, z) + 0.10, z),
                    turn: Quat::from_heading_pitch_bank(h, 0.0, 0.0), scale: 1.25,
                    // Backlight the chequered board above the dipped beams.
                    tint, pose: [0., 0., 0., 0.08 * self.sky.lamps(land.map())], vel: V3::ZERO,
                });
            }
        };
        // Keep the gantries standing as the camera passes under them. Both
        // drivers see the same course even when they are a gate apart.
        let active = [0.96, 0.54, 0.06];
        let rc = races.into_iter().flatten().any(|r| r.odyssey());
        if rc || (self.which == Which::Odyssey && self.explore.finish.iter().any(Option::is_some)) {
            for offset in &odyssey::GATES[1..] {
                let gate = (odyssey::point(self.explore.rc_start(), *offset), 0.);
                let next = races.into_iter().flatten().any(|r| r.odyssey() && r.gate() == gate);
                arch(gate, if next { active } else { [0.04, 0.16, 0.21] });
            }
        }
        let mut previous = None;
        for race in races.into_iter().flatten().filter(|r| !r.odyssey()) {
            let gate = race.gate();
            if previous != Some(gate) { arch(gate, active); }
            previous = Some(gate);
        }
        out
    }

    pub(crate) fn taken(&self) -> &[[f64;2]] {
        self.world.as_ref().map_or(&[],|w| &w.taken)
    }

    pub fn is_walking(&self) -> bool {
        self.world.as_ref().is_some_and(|w| w.walk.person.is_some())
    }
    pub fn person(&self) -> Option<&Person> {
        self.world.as_ref().and_then(|w| w.walk.person.as_ref())
    }
    pub fn take_cut(&mut self) -> bool {
        let Some(w) = &mut self.world else { return false };
        let c1 = std::mem::take(&mut w.cut);
        let c2 = w.companion.as_mut().is_some_and(|c| std::mem::take(&mut c.cut));
        c1 || c2
    }
    pub fn take_step(&mut self) -> [bool; 2] {
        let Some(w) = &mut self.world else { return [false, false] };
        let fell = if let Some(p) = &w.walk.person {
            let step = (p.stride / std::f64::consts::PI) as i64;
            step != std::mem::replace(&mut w.steps, step)
        } else {
            false
        };
        [fell, std::mem::take(&mut w.stepped)]
    }

    /// The closest car the player is standing beside when walking in the open world.
    fn nearby_car(&self, seat: usize) -> Option<(Target, &'static str)> {
        let w = self.world.as_ref()?;
        // Each parked personal car stays reserved. Both walkers can take
        // anything in the common fleet or an unclaimed parking space.
        let (p,car,which,near) = if seat == 0 {
            (w.walk.person.as_ref()?, &self.car,self.which,&self.near)
        } else {
            let c = w.companion.as_ref()?;
            (c.person()?, &c.car,c.which,&c.near)
        };
        let mut best: Option<(f64, Target, &'static str)> = None;
        let mut offer = |s: Solid, target: Target, label: &'static str| {
            if reach_box(s).holds(p.pos).is_some() {
                let d = sq(p.pos.x - s.at[0]) + sq(p.pos.z - s.at[1]);
                if best.is_none_or(|b| d < b.0) {
                    best = Some((d, target, label));
                }
            }
        };
        offer(car_solid(car), Target::Current, which.drive_prompt());
        if seat == 1 && self.which == Which::FireEngine && !self.is_walking() {
            offer(car_solid(&self.car), Target::SecondSeat, "RIDE FIRE ENGINE");
        }
        for (i, parked) in w.fleet.iter().enumerate() {
            offer(parked.solid(), Target::Fleet(i), parked.which.drive_prompt());
        }
        // One seat, and only for somebody who is here alone.
        if seat == 0 && w.companion.is_none() {
            for s in self.parked.iter().filter(|s| is_a_fighter(s.who)) {
                // Anywhere beside it will do: nobody looks for the ladder.
                offer(Solid { half: s.half.map(|h| h + 1.5), ..*s }, Target::Jet(s.at), "FLY");
            }
        }
        for s in near.solids.iter().filter(|s| s.who == 2) {
            if w.taken.iter().any(|t| sq(t[0] - s.at[0]) + sq(t[1] - s.at[1]) < 1.0) {
                continue;
            }
            offer(*s, Target::Lot(s.at, s.heading), "DRIVE CAR");
        }
        best.map(|(_, t, l)| (t, l))
    }

    // The slot index alone cannot identify a car after another driver swaps
    // theirs into that slot. The anchor also distinguishes parking spaces.
    fn second_offer(&self) -> Option<(Target,[f64;2])> {
        let (target,_) = self.nearby_car(1)?;
        let at = match target {
            Target::Current => car_solid(&self.companion()?.car).at,
            Target::Fleet(i) => self.world.as_ref()?.fleet[i].solid().at,
            Target::Lot(at,_) | Target::Jet(at) => at,
            Target::SecondSeat => car_solid(&self.car).at,
        };
        Some((target,at))
    }

    /// The action offered right now: getting out when stopped, or getting into a nearby car while on foot.
    pub fn prompt(&self) -> Option<&'static str> {
        if self.at_tandem(0) { return Some(crate::words::TANDEM); }
        self.world.as_ref()?;
        if self.is_walking() {
            self.walking_action(0)
        } else if self.car.vel.length() < 0.6 {
            self.craft().is_none().then(|| self.way_out(0))
        } else {
            None
        }
    }

    pub fn get_out(&mut self, land: &dyn Land) {
        let Some(w) = &mut self.world else { return };
        w.walk.leave(&self.car, &self.near, &self.parked, land);
        w.cut = true;
        w.stepped = true;
        w.save_dirty = true;
        self.hands.rest();
    }

    fn get_in(&mut self, land: &dyn Land, input: &DeviceInput) {
        if self.pickup.is_some() {
            if self.pickup_ready() {
                self.pickup = None;
                self.board(0, Target::Current, land, input);
            }
            return;
        }
        if let Some((target,_)) = self.nearby_car(0) { self.board(0,target,land,input); }
    }

    fn board(&mut self, seat: usize, target: Target, land: &dyn Land, input: &DeviceInput) {
        if let Target::Jet(_) = target {
            self.climbed_in = true;
            return;
        }
        if target == Target::SecondSeat && seat == 1 {
            if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
                c.walk = Walk::default();
                c.hands.rest();
                c.inside = true;
                c.cut = true;
                self.fire_duty.passenger = true;
            }
            return;
        }
        let split = self.panes() == 2;
        let Some(w) = &mut self.world else { return };
        let (car,which,near) = if seat == 0 { (&self.car,self.which,&self.near) } else {
            let Some(c) = w.companion.as_ref() else { return };
            (&c.car,c.which,&c.near)
        };
        let mut old = Parked { which, car: car.clone() };
        (old.car.vel,old.car.spin,old.car.pulled) = (V3::ZERO,V3::ZERO,None);
        let chosen = match target {
            Target::Current => old,
            Target::Fleet(i) => std::mem::replace(&mut w.fleet[i],old),
            Target::Jet(_) | Target::SecondSeat => old,
            Target::Lot(at, heading) => {
                w.fleet.push(old);
                w.taken.push(at);
                let y = near.footing(at,land.height(at[0],at[1]),land,None).height + 0.05;
                Parked { which: Which::Tourer, car: Car::new(Which::Tourer.make(),at,heading,y) }
            }
        };
        if matches!(target,Target::Lot(..)) {
            self.near.remove_taken(&w.taken);
            if let Some(c) = &mut w.companion { c.near.remove_taken(&w.taken); }
        }
        // Only a successful boarding can arm the pedal guard. A partner
        // already driving keeps their throttle even if both pads are held.
        if split && input.device == Device::Pad as u32 {
            w.games.release_pedals[seat] = together::pedals_held(input);
        }
        if seat == 0 {
            w.walk.person = None;
            w.cut = true;
            w.stepped = true;
            w.save_dirty = true;
            w.walk.foot_hands.rest();
            self.which = chosen.which;
            if target != Target::Current { self.motor = Motor::new(gears(self.which)); }
            self.follow = Follow::default();
            self.put(chosen.car);
            self.hands.rest();
            self.trail.lift();
        } else if let Some(c) = &mut w.companion {
            c.walk = Walk::default();
            c.which = chosen.which;
            c.car = chosen.car;
            if target != Target::Current { c.motor = Motor::new(gears(c.which)); }
            let pose = Pose::of(&c.car);
            (c.before,c.now,c.shown) = (pose,pose,pose);
            c.follow = Follow::default();
            c.hands.rest();
            c.trail.lift();
            c.cut = true;
        }
    }

    /// Read inputs for both Player 1 and optional split-screen Player 2.
    pub fn read_all(&mut self, party: &[Option<DeviceInput>; PLACES], wide: f32, glass: Option<Glass>, land: &dyn Land, dt: f64) -> Vec<Order> {
        if self.marines.is_some() { return self.read_tank(party,land); }
        if self.winter.is_some() { return self.read_snow_at(party,wide,glass); }
        // Any button press advances the post-finish derby sequence (clip -> hay-bale podium -> Free Drive) in either pane.
        if self.derby.as_ref().is_some_and(|d| d.ending_active()) {
            if party.iter().flatten().any(|d| d.pressed != 0 || d.keys_pressed != 0)
                && let Some(d) = &mut self.derby
            {
                d.advance_ending();
            }
            return Vec::new();
        }
        // Keep both karts on the course. The up button normally opens the map
        // or starts a jet, and changing cars would invalidate the shared start.
        let mut driving;
        let party = if let Some(heat) = &mut self.explore.kart {
            if party.iter().flatten().any(|d| d.pressed & button::MENU != 0 || d.keys_pressed & key::ESCAPE != 0) {
                return vec![Order::Pause];
            }
            driving = *party;
            heat.gate_inputs(&mut driving);
            if self.replay_karts(&driving, land) { return Vec::new(); }
            self.recover_karts(&driving,land);
            for hand in driving.iter_mut().flatten() {
                hand.pressed &= button::MENU | button::R3 | button::X | button::CLICK;
                hand.keys_pressed &= key::ESCAPE | key::C;
            }
            &driving
        } else { party };
        if let Some((gear, _)) = self.snow_offer {
            // The planner owns both hands. Only a fresh reply after the invitation counts.
            let [Some(owner), Some(guest), ..] = *party else {
                self.cancel_planner(explore::MapView::Mini);
                return Vec::new();
            };
            if owner.pressed & button::MENU != 0 { return vec![Order::Pause]; }
            let cancel = |hand: DeviceInput| hand.pressed & (button::B | button::X | button::PLAY_PAUSE) != 0
                || hand.keys_pressed & (key::ESCAPE | key::G | key::TAB) != 0;
            // In the full-screen planner neither person is operating a vehicle.
            match together::reply(true, cancel(owner), cancel(guest), together::action(&guest)) {
                together::Reply::Pass => self.cancel_planner(explore::MapView::Mini),
                together::Reply::Join => self.begin_snow(land, gear),
                together::Reply::Wait => {}
            }
            return Vec::new();
        }
        // The full map owns the entire input frame, including the press that closes it.
        let planning = self.explore.map_view == explore::MapView::Full && !self.is_walking();
        if planning && self.explore.places.is_some() && party[0].is_some() {
            if party[0].is_some_and(|d| menu_tapped(&d, wide, glass)) {
                self.cancel_planner(explore::MapView::Mini);
                return vec![Order::Pause];
            }
            let partner = party[1].filter(|_| self.companion().is_some_and(|c| c.person().is_none()));
            self.place_input([party[0],partner],wide,land);
            return Vec::new();
        }
        if self.jet_for(0).is_some() && party[0].is_some_and(|h| h.pressed & button::MENU != 0 || h.keys_pressed & key::ESCAPE != 0) {
            return vec![Order::Pause];
        }
        let mut hands = *party;
        // A thumb on the cap of the car or on the strip asks for a car before anything else can read the press: not the
        // door, not a game.
        if !planning && let Some(mut mine) = hands[0] && Device::from_u32(mine.device) == Device::Touch && mine.pressed & button::A != 0 {
            let car = self.glass_car(&mine, wide);
            if let Some(to) = car {
                mine.pressed &= !button::A;
                hands[0] = Some(mine);
                self.pick_car(to, land);
            }
        }
        let flying = !planning && self.parked_flight(&mut hands, land, dt);
        let party = &hands;
        // Compare the offers before anyone swaps a car into the shared slot.
        // A simultaneous press cannot put P2 into an unseen replacement.
        let choosing = self.companion().is_some_and(|c| c.person().is_some()) && party[1].as_ref().is_some_and(action);
        let offered = if choosing { self.second_offer() } else { None };
        let orders = if flying { Vec::new() } else if let Some(p1) = party[0] {
            self.read_with(&p1, wide, glass, land, dt)
        } else {
            self.hands.rest();
            self.hoots = false;
            if let Some(w) = &mut self.world { w.walk.foot_hands.rest() }
            Vec::new()
        };
        let open = self.explore.map_view == explore::MapView::Full && !self.is_walking();
        let (dismiss, play) = atlas::planner_frame(planning, open, party[0].is_some(), party[1].is_some());
        if dismiss { self.cancel_planner(explore::MapView::Mini); }
        if self.panes() == 2 && (!open || dismiss) {
            if let Some(mut hand) = party[1].filter(|_| play) {
                if choosing && !together::can_board(choosing,offered.is_some(),offered == self.second_offer()) {
                    hand.pressed &= !(button::A | button::CLICK);
                    hand.keys_pressed &= !key::ENTER;
                }
                self.read_second(&hand, land, dt);
            } else if let Some(comp) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
                comp.hands.rest();
                comp.walk.foot_hands.rest();
            }
            // With no pilot input, retain the current view and stick filters.
            // Feeding an artificial frame here would move the chase camera.
        }
        orders
    }

    /// Once for each picture, with screen geometry for touch buttons.
    pub fn read_with(&mut self, input: &DeviceInput, wide: f32, glass: Option<Glass>, land: &dyn Land, dt: f64) -> Vec<Order> {
        if self.winter.is_some() {
            let mut party = [None; PLACES];
            party[0] = Some(*input);
            return self.read_snow_at(&party,wide,glass);
        }
        if self.derby.as_ref().is_some_and(|d| d.ending_active()) {
            if (input.pressed != 0 || input.keys_pressed != 0) && let Some(d) = &mut self.derby {
                d.advance_ending();
            }
            return Vec::new();
        }
        if self.explore.places.is_some() {
            self.place_input([Some(*input),None],wide,land);
            return Vec::new();
        }
        let corner = menu_tapped(input, wide, glass);
        if input.device != 0 { self.device = Device::from_u32(input.device) }
        let view_btn = if self.device == Device::Remote && !self.is_walking() { 0 } else { button::PLAY_PAUSE };
        let tap = self.device == Device::Touch && input.pressed & button::A != 0;
        let asked_car = if tap { self.glass_car(input, wide).is_some() } else { input.pressed & button::Y != 0 || input.keys_pressed & key::X != 0 };
        let asked_map = if tap { glass.is_some_and(|g| crate::glass::under(&page::routes_box(wide, Some(g)), wide, input)) }
            else { input.pressed & (button::UP | button::RIGHT) != 0 || input.keys_pressed & key::TAB != 0 };
        note(&mut self.doing, &mut self.pressed, input, input.pressed & (button::R3 | view_btn) != 0 || input.keys_pressed & key::C != 0,
            asked_car, asked_map, input.buttons & button::X != 0 || input.keys & key::H != 0);
        // The remote has one side of its ring for the map, going or stopped. While the strip of cars shows, that side goes back
        // through the cars instead.
        let shown = self.cars.shown();
        let remote = self.device == Device::Remote && Device::from_u32(input.device) == Device::Remote;
        let map = remote && input.pressed & button::RIGHT != 0 && !shown && self.explore.map_view != explore::MapView::Full;
        if map && !self.is_walking() && self.craft().is_none() && self.jet_for(0).is_none() {
            self.open_map(land);
            return Vec::new();
        }
        let rest = if remote && input.pressed & button::RIGHT != 0 && (shown || map) { DeviceInput { pressed: input.pressed & !button::RIGHT, ..*input } } else { *input };
        if !corner && input.pressed & button::MENU == 0 && self.atlas_input(&rest, wide, glass, land, dt) {
            return Vec::new();
        }
        // A thumb on BACK ON THE ROAD puts the car back.
        if self.device == Device::Touch && input.pressed & button::A != 0 && self.stuck.line() && self.world.is_some() && !self.is_walking()
            && crate::glass::under(&self.road_cap.get(), wide, input) {
            self.recover_to_road(land);
            return Vec::new();
        }
        // On the map's page, one more lens lays the guide line to the nearest rally start and goes on driving.
        let rally = self.explore.map_view == explore::MapView::Full
            && (input.keys_pressed & key::R != 0 || self.device == Device::Pad && input.pressed & button::R3 != 0
                || self.device == Device::Touch && input.pressed & button::A != 0 && crate::glass::under(&page::rally_box(wide), wide, input));
        if rally && self.guide_to_rally(land) {
            self.cancel_planner(explore::MapView::Mini);
            return Vec::new();
        }
        if corner || input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            return vec![Order::Pause];
        }
        if let Some(kind) = self.craft() {
            let ashore = match self.device {
                Device::Touch => input.pressed & button::A != 0
                    && crate::glass::under(&page::action_box(wide,glass),wide,input),
                Device::Pad => input.pressed & button::Y != 0,
                Device::Remote => input.pressed & button::UP != 0,
                _ => input.keys_pressed & key::X != 0,
            };
            if ashore {
                if let Some(world) = &mut self.world {
                    world.vessel = None;
                    world.cut = true;
                }
                self.hands = Default::default();
                self.inside = false;
                if self.wingman().is_some() { self.bring_party(land); }
            } else if input.pressed & button::LB != 0 || input.keys_pressed & key::R != 0 {
                self.embark(kind,land);
            } else if input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0 {
                self.inside = !self.inside;
            } else {
                let mut helm=*input;
                if kind.sub() {
                    let action=if self.device==Device::Touch {
                        (0..3).find(|&i|input.pressed & button::A != 0 && crate::glass::under(&page::dive_box(wide,i),wide,input))
                    } else if input.pressed & button::DOWN!=0 || input.keys_pressed & key::G!=0 {Some(0)}
                    else if input.pressed & (button::X|button::LEFT)!=0 || input.keys_pressed & key::H!=0 {Some(1)}
                    else if input.pressed & (button::A|button::PLAY_PAUSE)!=0 || input.keys_pressed & key::SPACE!=0 {Some(2)}
                    else {None};
                    if let Some(i)=action && let Some(v)=self.world.as_mut().and_then(|w|w.vessel.as_mut()){v.control(i);}
                    helm.keys &= !key::SPACE;
                    helm.buttons &= !(button::A|button::PLAY_PAUSE);
                }
                self.hands.read(&helm);
            }
            return Vec::new();
        }
        // A thumb on the cap of the car or on the strip has asked for a car, and for nothing else: not to get out.
        let picked = self.glass_car(input, wide);
        if let Some(to) = picked {
            self.pick_car(to, land);
        }
        if self.is_walking() && self.panes()==2 && together::recall(input) {
            self.board(0,Target::Current,land,input);
            return Vec::new();
        }
        // In open-world Free Drive, R / LB / Remote-DOWN puts you back onto the nearest road facing the right way.
        if self.world.is_some() && !self.is_walking() {
            let recover = input.keys_pressed & key::R != 0
                || (self.device == Device::Pad && input.pressed & button::LB != 0)
                || (self.device == Device::Remote && input.pressed & button::DOWN != 0);
            if recover {
                if !self.recover_pass(0,land) { self.recover_to_road(land); }
                return Vec::new();
            }
        } else if input.keys_pressed & key::R != 0 {
            return vec![Order::Restart];
        }
        if input.pressed & (button::R3 | view_btn) != 0 || input.keys_pressed & key::C != 0 {
            return vec![Order::ChangeView];
        }
        let touched = picked.is_none() && self.device == Device::Touch
            && input.pressed & button::A != 0
            // Beside a truck that waits for him there is nothing else to tap.
            && (self.pickup_ready() || crate::glass::under(&page::action_box(wide, glass), wide, input));
        if self.is_walking() {
            self.hoots = false;
            self.fire_duty.seats[0].read_input(input, self.device, true);
            if let Some(w) = &mut self.world {
                let _ = w.walk.foot_hands.read(input, true, dt);
            }
            // The split walker has no full-screen map. Do not hide the
            // partner's route or leave a planner waiting underneath the car.
            if self.panes() == 1 && (input.keys_pressed & key::TAB != 0
                || (self.device == Device::Pad && input.pressed & button::UP != 0)) {
                self.explore.map_view = self.explore.map_view.next();
            }
            let hose_remote = self.device == Device::Remote
                && self.fire_duty.seats[0].mode == crate::blaze::engine::Mode::Hose
                && self.nearby_car(0).is_none();
            let act = match self.device {
                Device::Pad => input.pressed & button::A != 0,
                Device::Remote => !hose_remote && input.pressed & button::CLICK != 0,
                Device::Touch => touched,
                _ => input.keys_pressed & (key::ENTER | key::SPACE) != 0 && self.fire_duty.seats[0].mode != crate::blaze::engine::Mode::Hose
                    || input.keys_pressed & key::ENTER != 0,
            };
            if act && !self.go_in(land) {
                self.get_in(land,input);
            }
            return Vec::new();
        }
        self.fire_duty.seats[0].read_input(input, self.device, false);
        if self.world.is_some() && self.car.vel.length() < 0.6 {
            let out = match self.device {
                Device::Pad => input.pressed & button::A != 0,
                Device::Remote => input.pressed & button::UP != 0,
                Device::Touch => touched,
                _ => input.keys_pressed & key::ENTER != 0,
            };
            if out && (self.swap_sled(0,land,input) || self.take_plough(0,land,input) || self.take_fire_engine(0, land, input)) { return Vec::new(); }
            if out && self.go_in(land) { return Vec::new(); }
            if out {
                // Leave an untimed route waiting at the parked car.
                // Walking away still retires a solo driver from a sprint.
                if self.panes() == 1 {
                    if self.explore.sprint.take().is_some() {
                        self.explore.navigation = None;
                    }
                    self.explore.finish[0] = None;
                }
                self.get_out(land);
                return Vec::new();
            }
        }
        let carrying = self.derby.as_ref().is_some_and(|d| d.carrying(0));
        let fire_drone = match self.device {
            Device::Pad => input.pressed & button::X != 0,
            Device::Remote => input.pressed & button::CLICK != 0,
            _ => input.keys_pressed & key::H != 0,
        };
        if fire_drone && carrying && let Some(d) = &mut self.derby {
            d.queue_fire(0);
        }
        let trick_btn = match self.device {
            Device::Pad => input.pressed & (button::A | button::RB) != 0 || (!carrying && input.pressed & button::X != 0),
            Device::Remote => input.pressed & button::CLICK != 0,
            _ => input.keys_pressed & key::SPACE != 0 || (!carrying && input.keys_pressed & key::H != 0),
        };
        if let Some(d) = &mut self.derby && d.active() {
            if trick_btn { d.queue_trick(0); }
            if self.device == Device::Remote && input.pressed & button::CLICK != 0 {
                d.queue_remote_click(0);
            }
        }
        self.hoots = if self.which == Which::FireEngine {
            self.fire_rig[0].read_horn(input, dt)
        } else {
            !carrying && (input.buttons & button::X != 0 || input.keys & key::H != 0)
        };
        if self.is_open_world() {
            self.hands.read_road(input,self.invitation().is_some_and(|(host,_)| host == 1),self.car.speed());
        } else { self.hands.read(input); }
        if self.world.is_some() {
            if input.keys_pressed & key::TAB != 0 || (self.device == Device::Pad && input.pressed & button::UP != 0) {
                self.explore.map_view = self.explore.map_view.next();
            }
            // While the strip of cars shows, the cross goes back and forth through them instead.
            let cross = self.device == Device::Pad && self.cars.shown();
            if input.keys_pressed & key::T != 0 || (self.device == Device::Pad && input.pressed & button::RIGHT != 0 && !cross) {
                self.radio.turn();
                if let Some(w) = &mut self.world {
                    w.save_dirty = true;
                }
            }
            if input.keys_pressed & key::G != 0 || (self.device == Device::Pad && input.pressed & button::LEFT != 0 && !cross) {
                self.sky.cycle();
                if let Some(w) = &mut self.world {
                    w.save_dirty = true;
                }
            }
        }
        // On glass a thumb has the cap of the car in the corner and the strip itself; elsewhere one button is always the car,
        // and while the strip shows the cross, Z or the ring goes back and forth through them.
        if picked.is_none() && let Some(way) = cars::asked(self.device, input, self.cars.shown()) {
            self.step_car(way, land);
        }
        Vec::new()
    }

    /// Once for each picture.
    pub fn read(&mut self, input: &DeviceInput, land: &dyn Land) -> Vec<Order> {
        self.read_with(input, 1_920.0, None, land, 1.0 / 60.0)
    }

    pub fn rest(&mut self) {
        self.clear_controls(hands::Hands::rest);
    }

    pub(crate) fn begin_frame(&mut self) {
        self.clear_controls(hands::Hands::begin_frame);
    }

    fn clear_controls(&mut self, clear:fn(&mut hands::Hands)) {
        if let Some(m) = &mut self.marines { m.rest(); }
        clear(&mut self.hands);
        if let Some(w) = &mut self.world {
            w.walk.foot_hands.rest();
            if let Some(c) = &mut w.companion {
                clear(&mut c.hands);
                c.walk.foot_hands.rest();
            }
        }
    }

    /// Put this one here as it was at another moment.
    pub fn put(&mut self, car: Car) {
        self.car = car;
        (self.car.vel, self.car.spin, self.car.pulled) = (V3::ZERO, V3::ZERO, None);
        self.fire_rig[0].reset_motion(V3::ZERO);
        let pose = Pose::of(&self.car);
        (self.before, self.now, self.shown) = (pose, pose, pose);
    }
    /// Set it down here, standing still, and look at it from behind again.
    pub fn stand(&mut self, at: [f64; 2], heading: f64, land: &dyn Land) {
        let mut near = Near::default();
        near.look(v3(at[0], 0.0, at[1]), land);
        let mut car = Car::new(self.car.make, at, heading, near.footing(at, land.height(at[0], at[1]), land, None).height + 0.10);
        car.charge = self.car.charge;
        self.put(car);
        self.near = near;
        (self.follow, self.knock) = (Follow::default(), (0.0, 9.0));
        self.trail.lift();
    }
    /// Where the hook at its back is in the picture.
    pub fn shown_hook(&self) -> V3 {
        self.shown.floor + self.shown.att.rotate(v3(0.0, 0.55, -self.car.make.tail - 0.12))
    }

    /// One tick, among these others that stand or go about on the ground.
    pub fn tick(&mut self, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) {
        if !self.cars.plough && (self.which==Which::Plough || self.companion().is_some_and(|c| c.which==Which::Plough)) {
            self.cars.plough = true;
            self.explore.dirty = true;
        }
        let at_station = self.fire_station.visited([self.car.pos.x, self.car.pos.z])
            || self.companion().is_some_and(|c| self.fire_station.visited([c.car.pos.x, c.car.pos.z]));
        if !self.cars.engine && (self.which == Which::FireEngine || at_station || self.companion().is_some_and(|c| c.which == Which::FireEngine)) {
            self.cars.engine = true;
            self.explore.dirty = true;
        }
        self.hands.strip_lane = self.strip.steering(0);
        let help = self.kart_help();
        let d_help = self.derby_help();
        let k0 = self.kart_steady(0);
        let k1 = self.kart_steady(1);
        let d0 = self.derby_steady(0);
        let d1 = self.derby_steady(1);
        self.hands.kart_steady = if k0 != 0. { k0 } else { d0 };
        let second = if k1 != 0. { k1 } else { d1 };
        self.hands.kart_help = if help[0] != 0. { help[0] } else { d_help[0] };
        if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
            c.cars.plough = self.cars.plough;
            c.cars.engine = self.cars.engine;
            c.hands.strip_lane = self.strip.steering(1);
            c.hands.kart_help = if help[1] != 0. { help[1] } else { d_help[1] };
            c.hands.kart_steady = second;
        }
        self.drive_tick(land,country,others);
        if *land.map()==maps::ALASKA {self.visit_bowl();}
        if self.sky.snowy() {
            self.snow_job.pass(0,self.which,&self.car,self.time);
            if let Some(c)=self.world.as_ref().and_then(|w| w.companion.as_ref()) {
                self.snow_job.pass(1,c.which,&c.car,self.time);
            }
            self.convoy();
            if !self.snow_job.star && self.snow_job.finished() {
                self.snow_job.star=true;
                self.explore.dirty=true;
                self.stages.heard.push(stages::Heard::Finish {best:true});
            }
        }
        if self.explore.map_view != explore::MapView::Full {
            self.strip_step();
            self.kart_step(land,country);
            self.derby_step(land);
            self.strip_rival(land,country);
        }
    }

    fn drive_tick(&mut self, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) {
        if self.marines.is_some() { return self.tank_tick(land,country,others); }
        let seats = self.panes();
        if let Some(snow) = &mut self.winter { return snow.tick(seats); }
        if let Some(heat) = &mut self.explore.kart && heat.start > 0 {
            heat.start -= 1;
            return;
        }
        if self.derby.as_ref().is_some_and(|d| d.ending_active()) {
            return;
        }
        // A stage is left at once by the full map, a walk, a boat or a flight: the plate goes, and that is all.
        if self.in_stage(0) {
            if self.explore.map_view == explore::MapView::Full {
                self.leave_stage(0);
            }
            if self.is_walking() || self.craft().is_some() || self.jet_for(0).is_some() {
                self.drop_stage(0);
            }
        }
        if self.is_open_world() && !self.is_walking() && self.explore.map_view == explore::MapView::Full { return }
        // An aircraft cannot use the parked car's handbrake. Suspend just
        // its flight until the same release guard as the other vehicles clears.
        if self.wingman().is_some() {
            // Snapshot both before stepping so a respawn sees the same instant in either seat.
            let peers = [self.traveller(1).player, self.traveller(0).player];
            let world = self.world.as_mut().unwrap();
            for (seat, peer) in peers.iter().enumerate() {
                if world.pads[seat] == crate::couch::LocalPad::Ready && let Some(pilot) = &mut world.air[seat] {
                    pilot.tick(peer, land);
                }
            }
        }
        // The companion still drives when the first player walks or sails.
        let stop = |lane: usize| self.world.as_ref().is_some_and(|w| w.pads[lane] != crate::couch::LocalPad::Ready) ||
            self.explore.kart.as_ref().is_some_and(|heat| {
                heat.release[lane] || self.explore.finish[lane].is_some()
            });
        let [lead, guest] = [stop(0), stop(1)];
        self.hands.stopping = lead;
        if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
            let p2_cannon = self.fire_duty.in_cannon(1) && !self.fire_duty.seats[1].cmd_drive_off;
            c.hands.stopping = guest || p2_cannon || self.fire_duty.passenger;
        }
        // A guest can still drive while the host is away from the car.
        if self.is_walking() || self.jet_for(0).is_some() || self.afloat().is_some() { self.break_fences(); }
        if self.sailing(land,country,others) { self.events_tick(); return }
        if self.jet_for(0).is_some() {
            // Keep the launch vehicle fixed, solid and available for the return.
            self.time += DT;
            let w = self.world.as_mut().unwrap();
            let solids: Vec<_> = self.parked.iter().chain(others).copied().chain(w.fleet.iter().map(Parked::solid))
                .chain([car_solid(&self.car)]).collect();
            if let Some(c) = &mut w.companion {
                c.drive(land, country, &solids, &w.taken, (self.time,&self.trail,&self.snow_job,&self.jumps,&self.fire_duty,self.derby.as_deref()), self.sky);
            }
            self.sky.step(DT);
            self.events_tick();
            self.radio.step(DT);
            if self.explore.pass_arrivals.is_some() { self.race_tick(); }
            return;
        }
        if self.is_walking() {
            self.time += DT;
            self.collect(land);
            let time = self.time;
            let Some(w) = &mut self.world else { return };
            let Some(mut person) = w.walk.person else { return };
            self.near.look(person.pos, land);
            self.near.remove_taken(&w.taken);
            let mut solids: Vec<Solid> = self.parked.iter().chain(others).copied().collect();
            if self.sky.snowy() { solids.extend(self.snow_job.traffic()); }
            solids.extend(self.strip.nearby(person.pos));
            solids.extend(karting::nearby(&self.track,person.pos));
            if self.strip.present() { solids.extend(rough::furniture(person.pos)); }
            solids.extend(self.jumps.nearby(person.pos));
            if let Some(d) = &self.derby { solids.extend(d.nearby(person.pos, true)); }
            solids.push(car_solid(&self.car));
            solids.extend(w.fleet.iter().map(Parked::solid));
            if let Some(c) = w.companion.as_deref().or_else(|| w.parked_pilot()) {
                solids.push(car_solid(&c.car));
            }
            person.slip = self.fire_duty.ice_at(person.pos.x, person.pos.z);
            w.walk.step(&mut person, self.inside, &self.near, &solids, land, country);
            let p_at = [person.pos.x, person.pos.z];
            let p_speed = person.vel.length();
            let p_y = person.pos.y;
            w.walk.person = Some(person);
            let p2_at = if let Some(c) = &mut w.companion {
                let p2_solids: Vec<Solid> = self.parked.iter().chain(others).copied().chain(w.fleet.iter().map(Parked::solid)).chain([car_solid(&self.car)])
                    .chain(self.strip.nearby(c.position()).chain(karting::nearby(&self.track,c.position())))
                    .chain(rough::furniture(c.position()).filter(|_| self.strip.present()))
                    .chain(self.jumps.nearby(c.position()))
                    .chain(self.derby.iter().flat_map(|d| d.nearby(c.position(), c.person().is_some()))).collect();
                c.drive(land, country, &p2_solids, &w.taken, (time,&self.trail,&self.snow_job,&self.jumps,&self.fire_duty,self.derby.as_deref()), self.sky);
                Some([c.position().x, c.position().z])
            } else {
                None
            };
            self.sky.step(DT);
            self.radio.step(DT);
            self.explore.tick(p_at, p_speed, 0.0, p_y, p2_at, DT);
            if *land.map() != maps::PACIFIC {
                self.explore.supply_tick(p_at, p_speed, true);
                self.events_tick();
            }
            if self.panes() == 2 { self.race_tick(); }
            return;
        }
        self.hands.cruise = self.is_open_world();
        let hold_fire = (self.fire_duty.in_cannon(0) && !self.fire_duty.seats[0].cmd_drive_off)
            || (self.fire_duty.end_left > 0.0 && self.fire_duty.was_at_fire);
        let mut pedals = if hold_fire {
            Pedals { brake: 0.85, handbrake: true, ..Default::default() }
        } else {
            self.hands.driving(&self.car, self.device, self.which)
        };
        if *land.map() == maps::ALASKA { rough::assist(&self.car,&mut pedals,self.hands.gentle); }
        self.jumps.assist(&self.car, &mut pedals, self.hands.gentle);
        self.learn(&pedals, country, self.near.paved_here([self.car.pos.x, self.car.pos.z], land), DT);
        self.go(&pedals, land, country, others);
    }

    /// Once for each tick while driving: what is learned by doing, and how long it has been stuck.
    fn learn(&mut self, pedals: &Pedals, country: Option<&dyn Country>, on_road: bool, dt: f64) {
        if !self.is_open_world() {
            return;
        }
        self.cars.wind(dt);
        let speed = (sq(self.car.vel.x) + sq(self.car.vel.z)).sqrt();
        let steer = self.hands.turning().abs() > 0.3 && speed > 0.8;
        // The brake counts while the car is moving or only just beginning to go back: a car brought to a stop has been braked.
        let [go, brake] = [pedals.go > 0.2, speed > -0.5 && (pedals.go < -0.2 || pedals.brake > 0.3)];
        let doing = [go, brake, steer, self.doing[3], self.doing[4], self.doing[5], self.doing[6]];
        // Nobody is told about a pedal in the middle of a jump.
        let busy = self.cars.shown() || self.stuck.line() || self.car.wheels.iter().all(|w| w.load <= 0.0);
        self.lessons.watch(&lessons::Doing { what: doing, pressed: self.pressed, speed, busy }, self.device, dt);
        (self.doing, self.pressed) = ([false; 7], false);
        let cover = country.map(|c| c.cover(self.car.pos.x, self.car.pos.z));
        self.stuck.watch(
            stuck::Now { power: pedals.go > 0.2, made: speed, at: [self.car.pos.x, self.car.pos.z], on_road, roof: self.car.att.up().y < 0.25,
                water: cover.is_some_and(|c| c.water > 0.5) && self.loose.iter().any(|l| *l > 0.4),
                trees: cover.is_some_and(|c| c.forest > 0.5) },
            dt,
        );
    }

    /// The same for whoever has other hands.
    pub fn go(&mut self, pedals: &Pedals, land: &dyn Land, country: Option<&dyn Country>, others: &[Solid]) {
        self.time += guns_core::DT;
        self.knock.1 += guns_core::DT;
        // Gentle reserve-fuel power limit: never strands or fails the player.
        let mut pedals = *pedals;
        if self.world.is_some() && !self.car.electrified() && self.explore.on_reserve() && pedals.go > 0.0 && self.car.speed() > 14.0 {
            pedals.go *= 0.25;
        }
        let was = self.car.pos;
        // What stands at the stages near the car: the feet of their arches, the cars and people at their starts.
        let mut standing = if self.world.is_some() { self.stage_solids(was) } else { Vec::new() };
        standing.extend(self.strip.nearby(was));
        standing.extend(karting::nearby(&self.track,was));
        if self.strip.present() { standing.extend(rough::furniture(was)); }
        standing.extend(self.jumps.nearby(was));
        if let Some(d) = &self.derby { standing.extend(d.nearby(was, false)); }
        let joined: Vec<Solid> = if standing.is_empty() { Vec::new() } else { others.iter().copied().chain(standing).collect() };
        let others = if joined.is_empty() { others } else { &joined[..] };
        self.near.look(self.car.pos, land);
        let (near, high) = (&self.near, self.car.floor().y);
        let (snow,wet) = if (self.is_open_world() || self.strip.guest) && self.marines.is_none() {
            road_weather(self.sky, self.car.pos, country)
        } else { (0.,0.) };
        let speed = (sq(self.car.vel.x) + sq(self.car.vel.z)).sqrt();
        // Both cars read the previous tick's tracks. The companion writes
        // after this step, and the driver writes after the companion.
        let guest = self.world.as_ref().and_then(|w| w.companion.as_ref());
        let packed = |p| self.trail.packed(p,self.time).max(guest.map_or(0.,|c| c.trail.packed(p,self.time)));
        let landing = self.marines.is_some();
        if self.which == Which::FireEngine {
            self.fire_rig[0].step(&mut self.car);
        } else {
            self.car.extra_mass = 0.0;
        }
        self.car.step_on(&pedals, &|x, z| {
            let patch = self.jumps.patch(x, z, snow, near.driven_patch([x, z], high, land, country, packed, snow));
            let patch = self.derby.as_ref().map_or(patch, |d| d.patch(x, z, land, snow, patch));
            if self.which==Which::Snowmobile {
                return contact(guns_flight::car::sled::surface(patch,snow,speed),wet,speed,[x,z])
            }
            let (mut foot,loose)=if self.sky.snowy() { self.snow_job.patch(x,z,patch) } else { patch };
            self.fire_duty.apply_wheel_ice(0, x, z, &mut foot);
            // Tidal mud is marked as water in the broad cover map. The
            // tracked vehicle can wade across the beach on its own power.
            if landing && foot.soft>=0.5 && (x-marines::X).abs()<130. && z<=marines::BEACH+15. {
                foot.grip=0.66;
                foot.soft=0.09;
            }
            contact((foot,loose),wet,speed,[x,z])
        });
        if let Some(d) = &self.derby { d.contain(&mut self.car); }
        let taken = self.world.as_ref().map(|w| &w.taken[..]).unwrap_or(&[]);
        for solid in self.near.rails_at(self.car.floor().y).chain(&self.near.solids).filter(|s| s.who != under::FENCE).filter(|s| s.who != 2 || !taken.iter().any(|t| sq(t[0] - s.at[0]) + sq(t[1] - s.at[1]) < 1.0)).chain(&self.parked).chain(others) {
            run_into(&mut self.car, solid);
        }
        if let Some(w) = &self.world {
            if let Some(c) = w.parked_pilot() { run_into(&mut self.car, &car_solid(&c.car)); }
            for p in &w.fleet {
                run_into(&mut self.car, &p.solid());
            }
        }
        let p2_at = if let Some(w) = &mut self.world && let Some(c) = &mut w.companion {
            if c.which == Which::FireEngine && c.person().is_none() && !self.fire_duty.passenger {
                self.fire_rig[1].step(&mut c.car);
            }
            let p2_solids: Vec<Solid> = self.parked.iter().chain(others).copied().chain(w.fleet.iter().map(Parked::solid))
                .chain(self.strip.nearby(c.position()).chain(karting::nearby(&self.track,c.position())).chain(rough::furniture(c.position()).filter(|_| self.strip.present())).chain(self.jumps.nearby(c.position())).chain(self.derby.iter().flat_map(|d| d.nearby(c.position(), c.person().is_some())))
                    .filter(|s| sq(s.at[0]-was.x)+sq(s.at[1]-was.z) >= sq(30.))).collect();
            c.drive(land, country, &p2_solids, &w.taken, (self.time,&self.trail,&self.snow_job,&self.jumps,&self.fire_duty,self.derby.as_deref()), self.sky);
            if c.person().is_some() {
                run_into(&mut self.car, &car_solid(&c.car));
            } else if self.derby.as_ref().is_some_and(|d| d.active()) {
                derby::knocks::derby_bump_car(&mut self.car, &mut c.car);
            } else {
                self.car.bump_car(&mut c.car);
            }
            Some([c.position().x, c.position().z])
        } else {
            None
        };
        if p2_at.is_some() {
            self.stage_step(1, crate::course::tape::Held::default(), land);
        } else {
            self.drop_stage(1);
        }
        self.loose = self.car.wheels.map(|w| w.loose);
        let wind = if self.is_open_world() { self.sky.wind() } else { crate::when::weather_over(land.map()).wind };
        self.trail.raise(&self.car, self.loose, self.time, wet, snow, wind);
        let speed = self.car.speed();
        self.gone += speed.abs() * guns_core::DT;
        self.tried.goes |= speed > if self.hands.gentle { 0.8 } else { 2.5 } && pedals.go > 0.2;
        self.tried.steers |= speed.abs() > 0.8 && self.car.steer.abs() > 0.12;
        self.tried.brakes |= speed > 0.8 && (pedals.go < -0.3 || pedals.brake > 0.3);
        self.tried.backs |= speed < -0.6;
        self.tried.slides |= pedals.handbrake && speed > 3.0;
        if self.car.hit > 0.6 {
            self.knock = (self.car.hit, 0.0);
        }
        if self.car.hit > 1.2 {
            self.scuffs = self.scuffs.saturating_add(1);
            self.wear = (self.wear + (0.04 * (self.car.hit - 1.2).min(5.0)) as f32).min(1.0);
        }
        let mut washed = false;
        if self.world.is_some() {
            self.sky.step(DT);
            self.radio.step(DT);
            let fuel = self.explore.fuel;
            washed = self.explore.tick([self.car.pos.x, self.car.pos.z], self.car.speed(), self.car.push, self.car.pos.y, p2_at, DT);
            if self.car.electrified() {
                if washed {
                    self.explore.refuelling |= self.car.charge < 0.999;
                    self.explore.dirty |= self.car.charge < 0.999;
                    self.car.charge = (self.car.charge+DT*0.18).min(1.);
                } else {
                    self.explore.fuel = fuel + (self.explore.fuel-fuel)*self.car.combustion;
                }
            }
            if *land.map() != maps::PACIFIC {
                self.explore.supply_tick([self.car.pos.x, self.car.pos.z], self.car.vel.length(), false);
                self.events_tick();
            }
            self.race_tick();
            self.stage_step(0, crate::rally::hands::held(pedals), land);
        }
        self.break_fences();
        road_film(&self.car, &mut self.wear, snow, washed);
        self.before = std::mem::replace(&mut self.now, Pose::of(&self.car));
        if rough::stalled(&self.car,&self.stuck,land) || self.stuck.by_itself() && self.panes() == 1 {
            // On its roof or in water for eight seconds: back on the nearest road by itself, at a stop.
            self.recover_to_road(land);
        }
    }

    /// Once for each picture: `blend` is how far on it is from one tick to the next.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.strip.follow(blend,dt);
        if let Some(t) = &mut self.track { t.follow(blend,dt); }
        if let Some(d) = &mut self.derby { d.follow(blend); }
        if self.explore.fade_in > 0. { self.explore.fade_in -= dt; }
        if let Some(w) = &mut self.world && let Some(c) = &mut w.companion {
            c.follow_view(blend, dt);
        }
        if let Some(w) = &mut self.world && let Some(p) = w.walk.person {
            w.walk.follow(&p, blend, dt);
            if self.pickup.is_some() {
                self.shown = Pose::between(&self.before, &self.now, blend);
                let to = self.car.pos - p.pos;
                if w.walk.left_idle > 1.0 && p.vel.length() < 0.2 {
                    let change = guns_core::math::wrap_pi(to.heading() - w.walk.yaw);
                    w.walk.yaw += change.clamp(-dt, dt);
                }
            }
            return;
        }
        self.shown = Pose::between(&self.before, &self.now, blend);
        let scenic = if self.world.is_some() && self.explore.lookout_dwell > 0.6 {
            self.explore.at_lookout.map(|i| deg(explore::LOOKOUTS[i].view_deg))
        } else {
            None
        };
        self.follow.drive(&self.ride(), self.hands.look, scenic, self.world.is_some() && self.hands.back, dt);
        self.motor.follow(gears(self.which), &self.car, dt);
        self.stages_follow(blend, dt);
    }

    pub(crate) fn follow_stage(&mut self, blend: f64, dt: f64, look: [f64;2], bend: f64) {
        self.hands.look = look;
        self.follow(blend,dt);
        // The stage glance never moves the chase boom. Unwind it on
        // a manual glance with the same response as the right stick.
        if !self.inside {
            self.follow.bend = Some(0.);
        } else if dt > 0. {
            let tau = if look == [0.;2] { 0.22 } else { 0.12 };
            let yaw = self.follow.bend.get_or_insert(0.);
            *yaw += (bend-*yaw)*guns_core::math::lag(dt,tau);
        }
    }

    fn ride(&self) -> Ride {
        ride_of(self.which, &self.shown)
    }

    pub fn camera(&self, land: &dyn Land) -> Camera {
        if let Some(m) = &self.marines { return m.camera(&self.shown,0,land); }
        if let Some(boat) = self.world.as_ref().and_then(|w| w.vessel.as_ref()) { return boat.camera(self.inside) }
        if let Some(w) = &self.world && w.walk.person.is_some() {
            return w.walk.camera(self.inside, land);
        }
        if let Some(cam) = self.derby_end_camera() {
            return cam;
        }
        if let Some(cam) = self.derby_knock_camera(0, land) {
            return cam;
        }
        if self.inside { cab_view(&self.follow,self.which,&self.ride()) } else { self.follow.chase(&self.ride(), self.which.make(), &|x, z| land.height(x, z)) }
    }

    /// Camera for split-screen pane `pane` (0 = Player 1, 1 = Player 2).
    pub fn camera_for(&self, pane: usize, land: &dyn Land) -> Camera {
        if let Some(m) = &self.marines { return m.camera(&self.shown,pane,land); }
        if let Some(air) = self.world.as_ref().and_then(|w| w.air.get(pane)?.as_ref()) { return air.camera() }
        if let Some(cam) = self.derby_end_camera() {
            return cam;
        }
        if pane == 1 && let Some(cam) = self.derby_knock_camera(1, land) {
            return cam;
        }
        if pane == 1 && let Some(c) = self.companion() {
            if self.fire_duty.passenger && self.which == Which::FireEngine {
                let mut ride = self.ride();
                ride.eye = v3(0.58, 2.40, 2.26);
                return if c.inside {
                    cab_view(&self.follow, Which::FireEngine, &ride)
                } else {
                    self.follow.chase(&ride, Which::FireEngine.make(), &|x, z| land.height(x, z))
                };
            }
            return c.camera(land);
        }
        self.camera(land)
    }

    /// For everything in the game that asks where the player is.
    pub fn frame(&self) -> Frame {
        let mut frame = self.driver_frame();
        self.fences.show(&mut frame,self.time);
        frame
    }

    fn driver_frame(&self) -> Frame {
        if let Some(player) = self.afloat() { return Frame { player,time:self.time,..Default::default() } }
        if let Some(w) = &self.world && let Some(p) = &w.walk.person {
            return walker_frame(p, 0, self.time);
        }
        let car = &self.car;
        let player = JetFrame { id: JetId(0), side: Side::Player, kind: JetKind::Car, pos: car.pos, vel: car.vel, att: car.att, agl: car.make.high, tas: car.vel.length(), power: 0.0, on_ground: true, ..Default::default() };
        Frame { time: self.time, player, ..Default::default() }
    }

    pub fn frame_for(&self, pane: usize) -> Frame {
        let mut frame = self.traveller(pane);
        self.fences.show(&mut frame,self.time);
        if pane < 2 && let Some(jet) = self.jet_for(1-pane) {
            frame.others.push(JetFrame { id: JetId((1-pane) as u32), side: Side::Friend, ..*jet });
        }
        frame
    }

    fn traveller(&self, pane: usize) -> Frame {
        if let Some(jet) = self.jet_for(pane) {
            let player = JetFrame { id: JetId(pane as u32), ..*jet };
            return Frame { player, time: self.time, ..Default::default() };
        }
        if pane == 1 && let Some(c) = self.companion() {
            return c.frame(self.time);
        }
        self.driver_frame()
    }

    /// What the hands feel: a knock, and rough ground.
    pub fn rumble(&self) -> [f32; 2] {
        if let Some(m) = &self.marines {
            let [lo,hi] = m.feedback(0);
            let [a,b] = wheel_feedback(&self.car,self.knock);
            return [lo.max(a),hi.max(b)];
        }
        if let Some(snow)=&self.winter {
            let edge=snow.feedback(0)[1];
            return [edge*0.19,edge*0.34];
        }
        if self.is_walking() {
            return [0.0; 2];
        }
        wheel_feedback(&self.car, self.knock)
    }

    pub fn rumble_for(&self, pane: usize) -> [f32; 2] {
        if pane==1 && let Some(m) = &self.marines { return m.feedback(1); }
        if self.jet_for(pane).is_some() { return [0.; 2]; }
        if let Some(snow)=&self.winter {
            let edge=snow.feedback(pane)[1];
            return [edge*0.19,edge*0.34];
        }
        if pane == 1 {
            self.companion().map_or([0.0; 2], Companion::rumble)
        } else {
            self.rumble()
        }
    }

    /// Supply the road and falling snow for this driver's camera only.
    pub(crate) fn road_view(&self, life: &mut guns_render::life::Life, pane: usize, camera: Camera, weather: Conditions) {
        if self.jet_for(pane).is_some() { return; }
        let (near, inside, which, velocity) = if pane == 1 && let Some(c) = self.companion() {
            if c.person().is_some() { return; }
            (&c.near, c.inside, c.which, c.car.vel)
        } else {
            if self.is_walking() || self.craft().is_some() { return; }
            (&self.near, self.inside, self.which, self.car.vel)
        };
        if which == Which::Truck || inside && matches!(which, Which::Rally | Which::Tourer | Which::Jade | Which::Coupe | Which::Arc) {
            near.mirror(&mut life.mirror_road, camera.eye, camera.att.forward());
        }
        if self.is_open_world() && chase_snow(self.sky.snowy(), inside, weather.white) {
            life.flakes(camera, self.time, weather.weather.wind, velocity, weather.white);
        }
    }

    /// Smoke and dust, for an eye that is here.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut puffs = self.trail.together(self.companion().map(|c| &c.trail), eye, self.time, &|x, z| land.height(x, z));
        if *land.map()==maps::ALASKA {
            if self.sky.snowy() {
                self.snow_job.wave(0,&self.car,self.time,&mut puffs);
                self.snow_job.spindrift(0,&self.car,self.time,&mut puffs);
                if let Some(c)=self.companion() {
                    self.snow_job.wave(1,&c.car,self.time,&mut puffs);
                    self.snow_job.spindrift(1,&c.car,self.time,&mut puffs);
                }
            }
            rough::splash(&self.car,self.time,land,&mut puffs);
            if let Some(c)=self.companion() { rough::splash(&c.car,self.time,land,&mut puffs); }
            if let Some(d)=&self.derby {
                d.splash(&self.car,self.time,self.sky.snowy(),&mut puffs);
                d.feel_puffs(0, &self.car, self.time, &mut puffs);
                if let Some(c)=self.companion() {
                    d.splash(&c.car,self.time,self.sky.snowy(),&mut puffs);
                    d.feel_puffs(1, &c.car, self.time, &mut puffs);
                }
                d.ambient_puffs(eye, self.time, &mut puffs);
            }
        }
        if let Some(m) = &self.marines { m.smoke(&mut puffs); }
        self.fire_duty.end_puffs(&mut puffs);
        self.front_cloud(eye,land,&mut puffs);
        puffs
    }

    // A live stage rival runs on a separate clock. Draw its marks without
    // adding them to the local tyre contact model or the recorded drive.
    pub(crate) fn stage_trails(&self, other: &Self, camera: Camera, land: &dyn Land, bodies: &mut Vec<Body>) -> Vec<Puff> {
        use guns_core::math::smoothstep;
        let height = |x,z| land.height(x,z);
        let (eye,forward) = (camera.eye,camera.att.forward());
        let mut clouds = Vec::new();
        self.trail.append(&mut clouds,self.time,&height,None);
        let own = clouds.len();
        other.trail.append(&mut clouds,other.time,&height,Some((eye,forward)));
        // Fade each billow by its own position. The leading car may have
        // left the picture by the time the following driver reaches it.
        for puff in &mut clouds[own..] {
            let d = (puff.at-eye).length();
            puff.thick *= (smoothstep(d,2.,9.) * (1.-smoothstep(d,145.,200.))) as f32;
        }
        // Looking down the track can stack over a hundred billboards
        // on the same tail lamps. Limit the whole plume as well as each
        // billow, preserving the relative density of fresh and old dust.
        let depth: f32 = clouds[own..].iter().map(|p| p.thick).sum();
        let transmission = 1.25 / depth.max(10.);
        for puff in &mut clouds[own..] { puff.thick *= transmission; }
        clouds.retain(|p| p.thick > 0.);
        Trail::sort(&mut clouds,eye);
        bodies.extend(other.trail.lines(other.time).filter_map(|mut mark| {
            if (mark.at-eye).dot(forward) < -1. { return None; }
            let range = (mark.at-eye).length_sq();
            mark.pose[2] *= (1.-smoothstep(range,65.*65.,95.*95.)) as f32;
            (mark.pose[2]>0.).then_some(mark)
        }));
        bodies.extend(other.trail.stones(other.time).filter(|s| (s.at-eye).dot(forward)>-0.1 && (s.at-eye).length_sq()<45.*45.));
        clouds
    }

    /// Keep both eyes on the same lights. Use the interpolated bodies, not the
    /// rigid bodies a fraction of a tick ahead or the direction a player looks.
    pub(crate) fn road_lights(&self) -> [Option<guns_render::life::RoadLight>; 2] {
        let lamps = |pose: &Pose, which: Which, car: &Car| {
            // Centres of the two stop lenses in the shell's local frame.
            let (x,y,z) = match which {
                Which::Truck => (0.905,0.92,-3.08),
                Which::Rally => (0.47,0.78,-1.94),
                Which::Tourer | Which::Jade => (0.78,0.85,-2.14),
                Which::Coupe | Which::Arc => (0.64,0.81,-2.20),
                Which::Buggy | Which::Flux => (0.36,0.96,-1.69),
                Which::Snowmobile => (0.12,0.45,-1.5),
                Which::Plough => (0.96,0.86,-3.19),
                Which::FireEngine => (1.04, 0.83, -4.60),
                Which::Odyssey => (0.15,0.19,-0.39),
                Which::Kart => (0.375,0.175,-0.78),
                Which::Tug => (0.,0.,0.),
            };
            let high=if matches!(which, Which::Plough | Which::FireEngine) {1.89} else {0.72};
            (pose.floor + pose.att.up()*high, pose.att, [x,y-high as f32,z,car.stop_lamps() as f32],which==Which::Plough)
        };
        let first = (self.jet_for(0).is_none() && !self.is_walking() && self.craft().is_none())
            .then(|| lamps(&self.shown,self.which,&self.car));
        let second = self.companion().filter(|c| c.person().is_none()).map(|c| lamps(&c.shown,c.which,&c.car));
        [first, second]
    }

    /// What of it is drawn for pane `pane` (0 = Player 1's view, 1 = Player 2's view).
    /// A second driver sees the occupied car, never the dashboard camera or its trails.
    pub fn exterior(&self) -> Vec<Body> {
        car_bodies(self.which, &self.shown, false, true, Some((&self.motor, self.hands.back)), &self.car,
            Finish { wear: self.wear, buggy: SUNSET, textured_cab: false, fire: self.fire_rig[0], time: self.time })
    }

    /// Live pickup cab state for `pane` when seated inside `Which::Truck`.
    pub(crate) fn cab_pose(&self, pane: usize, walking: bool, radio_freq10: f64, rain: f64, snow: bool) -> Option<guns_render::jets::CabPose> {
        if self.marines.is_some() || self.jet_for(pane).is_some() || self.race_is_ending() {
            return None;
        }
        let (which, inside, shown, car, motor, hands) = if pane == 1 {
            let c = self.companion()?;
            if c.person().is_some() {
                return None;
            }
            (c.which, c.inside, &c.shown, &c.car, &c.motor, &c.hands)
        } else {
            if walking || self.craft().is_some() {
                return None;
            }
            (self.which, self.inside, &self.shown, &self.car, &self.motor, &self.hands)
        };
        if which != Which::Truck || !inside {
            return None;
        }
        let speed_mps = shown.vel.dot(shown.att.forward()).abs();
        let mut h = *hands;
        let pedals = h.pedals(car.speed());
        let inv_mg = 1.0 / (car.make.weight * guns_core::math::G0).max(1.0);
        let lateral_g = car.wheels.iter().map(|w| w.push.dot(car.att.right())).sum::<f64>() * inv_mg;
        let forward_g = car.wheels.iter().map(|w| w.push.dot(car.att.forward())).sum::<f64>() * inv_mg;
        let indicator = if shown.steer.abs() > 0.14 { shown.steer.signum() } else { 0.0 };
        let wipers_on = rain > 0.001 || snow;
        Some(guns_render::jets::CabPose {
            floor: shown.floor,
            att: shown.att,
            eye: v3(-0.40, 1.46, -0.22),
            wheel_lock: -9.0 * shown.steer,
            speed_mph: (speed_mps / 0.44704).min(120.0),
            rpm: (motor.revs * 60.0).clamp(0.0, 5000.0),
            fuel: 0.78,
            temp: 0.48,
            gear: if hands.back { 0 } else { (motor.gear() as u8).clamp(1, 5) },
            four_wd: true,
            brake: pedals.brake.max(car.stop_lamps()).clamp(0.0, 1.0),
            gas: car.push.clamp(0.0, 1.0),
            clutch: motor.shift_clutch(),
            handbrake: if pedals.handbrake { 1.0 } else { 0.0 },
            indicator,
            wipers_on,
            wiper_phase: (self.time * 0.8).fract(),
            lateral_g,
            forward_g,
            odometer_miles: 148_293.0 + shown.floor.flat().length() * 0.000_621_371,
            radio_freq10,
            time: self.time,
        })
    }

    /// The drone race shows its filmed clip or its winners, and nobody's own car.
    fn race_is_ending(&self) -> bool {
        self.derby.as_ref().is_some_and(|d| d.ending_active())
    }

    /// Collect exterior poses for every pickup (`Which::Truck`) visible from `pane` when textured
    /// exterior models (`pickup_body*`) are loaded on the graphics card.
    pub(crate) fn car_body_poses(&self, pane: usize, walking: bool, rain: f64, snow: bool) -> Vec<guns_render::jets::CarBodyPose> {
        if self.marines.is_some() || self.race_is_ending() {
            return Vec::new();
        }
        const KODIAK_BLUE: [f32; 3] = [0.016, 0.104, 0.178];
        let wipers_on = rain > 0.001 || snow;
        let wiper_phase = (self.time * 0.8).fract() as f32;
        let build = |p: &Pose, car: &Car, wear: f32, scuffs: u32, occupied: bool, inside: bool, reverse: bool| -> guns_render::jets::CarBodyPose {
            let radius = car.make.radius;
            const VISUAL_RADIUS: f64 = 0.415;
            let wheels = core::array::from_fn(|i| {
                let (at, steer, spin) = p.wheels[i];
                let squash = (p.loads[i] / (360_000.0 * radius)).clamp(0.0, 0.055);
                let centre = at + p.att.up() * (VISUAL_RADIUS - radius - VISUAL_RADIUS * squash);
                (centre, steer, spin, VISUAL_RADIUS * squash)
            });
            let indicator = if occupied && p.steer.abs() > 0.14 { p.steer.signum() as f32 } else { 0.0 };
            guns_render::jets::CarBodyPose {
                floor: p.floor,
                att: p.att,
                paint: KODIAK_BLUE,
                wear: wear.clamp(0.0, 1.0),
                snow: if snow { 1.0 } else { 0.0 },
                damage: (scuffs as f32 / 8.0).clamp(0.0, 1.0),
                brake: if occupied { car.stop_lamps() as f32 } else { 0.0 },
                reverse: if occupied && reverse { 1.0 } else { 0.0 },
                indicator,
                occupied,
                inside,
                wipers_on: occupied && wipers_on,
                wiper_phase,
                wheel_lock: -9.0 * p.steer,
                time: self.time,
                wheels,
                bare: false,
            }
        };

        let mut out = Vec::new();
        let driving = self.jet_for(0).is_none() && !walking && self.craft().is_none();
        let p1_inside = driving && pane == 0 && self.inside;
        if self.which == Which::Truck {
            out.push(build(&self.shown, &self.car, self.wear, self.scuffs, driving || self.is_fetched(), p1_inside, self.hands.back));
        }
        if let Some(w) = &self.world {
            if let Some(c) = &w.companion && c.which == Which::Truck {
                let p2_inside = pane == 1 && c.inside && c.person().is_none();
                out.push(build(&c.shown, &c.car, c.wear, c.scuffs, c.person().is_none(), p2_inside, c.hands.back));
            }
            if let Some(c) = w.parked_pilot() && c.which == Which::Truck {
                out.push(build(&c.shown, &c.car, c.wear, c.scuffs, false, false, false));
            }
            for p in &w.fleet {
                if p.which == Which::Truck {
                    out.push(build(&Pose::of(&p.car), &p.car, 0.0, 0, false, false, false));
                }
            }
        }
        out
    }

    pub fn bodies_for(&self, pane: usize) -> Vec<Body> {
        self.bodies_for_cab(pane, false)
    }

    pub(crate) fn bodies_for_cab(&self, pane: usize, textured_cab: bool) -> Vec<Body> {
        if let Some(m) = &self.marines { return m.bodies(&self.shown,self.time,pane); }
        self.draw_cars(pane, self.is_walking(), None, textured_cab)
    }

    // The errand game keeps its own walker outside the open world.
    pub(crate) fn errand_truck_cab(&self, driving: bool, textured_cab: bool) -> Vec<Body> {
        self.draw_cars(0, !driving, None, textured_cab)
    }

    // Only split off the partner when the chase sightline needs it.
    // Leave trails, rain, walkers and parked fleet in their usual passes.
    #[cfg(test)]
    pub(crate) fn split_cars(&self, pane: usize, eye: V3) -> (Vec<Body>, Option<(Vec<Body>, f32)>) {
        self.split_cars_cab(pane, eye, false)
    }

    pub(crate) fn split_cars_cab(&self, pane: usize, eye: V3, textured_cab: bool) -> (Vec<Body>, Option<(Vec<Body>, f32)>) {
        if let Some(c) = self.companion()
            && self.marines.is_none() && self.craft().is_none()
            && self.jet_for(0).is_none() && self.jet_for(1).is_none()
            && !self.is_walking() && c.person().is_none()
            && ![self.inside, c.inside][pane] {
            let opacity = if pane == 0 {
                chase_visibility(eye, &self.ride(), self.which, &c.ride(), c.which)
            } else {
                chase_visibility(eye, &c.ride(), c.which, &self.ride(), self.which)
            };
            if opacity < 1. {
                let mut partner = Vec::new();
                let bodies = self.draw_cars(pane, false, Some(&mut partner), textured_cab);
                return (bodies, Some((partner, opacity)));
            }
        }
        (self.bodies_for_cab(pane, textured_cab), None)
    }

    fn draw_cars(&self, pane: usize, walking: bool, mut partner: Option<&mut Vec<Body>>, textured_cab: bool) -> Vec<Body> {
        if self.derby.as_ref().is_some_and(|d| d.ending_active()) {
            return Vec::new();
        }
        let mut all: Vec<Body> = self.trail.lines(self.time).chain(self.trail.stones(self.time)).collect();
        if let Some(stand) = self.world.as_ref().and_then(|w| w.stand) { all.push(stand.body()); }
        if let Some(v) = self.world.as_ref().and_then(|w| w.vessel.as_ref()) { v.bodies(&mut all); }
        let driving = self.jet_for(0).is_none() && !walking && self.craft().is_none();
        let knock_out0 = self.derby.as_ref().is_some_and(|d| d.knock_camera_behind(0));
        let knock_out1 = self.derby.as_ref().is_some_and(|d| d.knock_camera_behind(1));
        let p1_inside = driving && pane == 0 && self.inside && !knock_out0;
        let mut add = |all: &mut Vec<Body>, seat, mut parts:Vec<Body>| {
            if self.sky.snowy() && let Some(hull)=parts.first().filter(|b| b.shape==Shape::SledHull).copied() {
                if self.seated(seat) {sled::sit(&mut parts,hull);}
                parts.push(Body{shape:Shape::SledSnow,..hull});
            }
            if let Some(cab)=parts.first().filter(|b| b.shape==Shape::Plough).copied() {
                let elapsed=self.snow_job.lowered(seat,self.time);
                let pressure=self.snow_job.load(seat,self.time);
                let drop=if self.sky.snowy() && cab.vel.length()>0.1 { (elapsed*4.).min(1.) } else {0.};
                let dip=drop*(1.-elapsed).max(0.)*0.036;
                let rock=pressure*0.011*guns_core::math::sin_cos(self.time*8.).0;
                let lean=Quat::from_axis_angle(V3::RIGHT,dip)*Quat::from_axis_angle(V3::FORWARD,rock);
                for b in &mut parts {
                    match b.shape {
                        Shape::Plough | Shape::PloughTrim | Shape::GritBin | Shape::PloughGlass | Shape::PloughGear => {
                            if pane!=seat || !(if seat==0 { p1_inside } else { self.companion().is_some_and(|c| c.inside) }) { b.turn=b.turn*lean; }
                            if b.shape==Shape::PloughTrim && (self.sky.snowy() || self.sky.lamps(&maps::ALASKA)>0.) {
                                b.pose[3]=0.42;
                            }
                        }
                        Shape::Blade => b.at-=b.turn.up()*(0.18*drop),
                        Shape::Beacon => {
                            b.turn=b.turn*Quat::from_axis_angle(V3::UP,self.time*7.);
                            b.pose[3]=0.7;
                        }
                        _=>{}
                    }
                }
            }
            let inside_seat = pane == seat && if seat == 0 { p1_inside } else { self.companion().is_some_and(|c| c.inside && !knock_out1) };
            if !inside_seat && self.derby.as_ref().is_some_and(|d| d.active()) {
                let (which, p) = if seat == 0 { (self.which, &self.shown) }
                    else if let Some(c) = self.companion() { (c.which, &c.shown) }
                    else { (self.which, &self.shown) };
                parts.extend(derby::cast::player_plates(which, p.floor, p.att, p.vel));
            }
            if seat != pane && let Some(out) = partner.take() {
                *out = parts;
            } else {
                all.extend(parts);
            }
        };
        add(&mut all, 0, car_bodies(self.which, &self.shown, p1_inside, driving || self.is_fetched(), Some((&self.motor, self.hands.back)), &self.car,
            Finish { wear: self.wear, buggy: if self.panes() == 2 { GLACIER } else { SUNSET }, textured_cab: textured_cab && pane == 0, fire: self.fire_rig[0], time: self.time }));
        if self.fire_duty.passenger && self.which == Which::FireEngine {
            let p2_cab = pane == 1 && self.companion().is_some_and(|c| c.inside);
            if !p2_cab {
                let seat2 = self.shown.floor + self.shown.att.rotate(v3(0.58, 1.66, 2.26));
                all.push(Body {
                    shape: Shape::PickupDriver,
                    at: seat2,
                    turn: self.shown.att,
                    scale: 1.0,
                    tint: [0.85, 0.22, 0.025],
                    pose: [0.0; 4],
                    vel: self.shown.vel,
                });
            }
        }
        if let Some(w) = &self.world {
            let rain = if self.is_open_world() { self.sky.road_weather(self.car.pos).1 } else { 0. };
            all.extend(rain_screen(self.which, &self.shown, p1_inside, rain, self.time));
            if let Some(c) = &w.companion {
                all.extend(c.trail.lines(self.time).chain(c.trail.stones(self.time)));
                let p2_inside = pane == 1 && c.inside && c.person().is_none() && !knock_out1;
                all.extend(rain_screen(c.which, &c.shown, p2_inside, self.sky.road_weather(c.car.pos).1, self.time));
                if c.person().is_some() { all.push(c.walk.shown.explorer([0.85, 0.22, 0.025])); }
                add(&mut all, 1, car_bodies(c.which, &c.shown, p2_inside, c.person().is_none(), Some((&c.motor, c.hands.back)), &c.car,
                    Finish { wear: c.wear, buggy: SUNSET, textured_cab: textured_cab && pane == 1, fire: self.fire_rig[1], time: self.time }));
            }
            if let Some(c) = w.parked_pilot() {
                all.extend(car_bodies(c.which, &c.shown, false, false, None, &c.car,
                    Finish { wear: c.wear, buggy: SUNSET, textured_cab: false, fire: fire_engine::Rig::default(), time: self.time }));
            }
            for p in &w.fleet {
                // A big one is seen from further off.
                let far = if matches!(p.which, Which::Plough|Which::FireEngine) { 450. } else { 350. };
                if matches!(p.which,Which::Plough|Which::FireEngine|Which::Snowmobile|Which::Buggy|Which::Kart|Which::Odyssey) && (p.car.pos-self.car.pos).length()>far
                    && !w.companion.as_ref().is_some_and(|c| (c.car.pos-p.car.pos).length()<far) { continue }
                let buggy=if p.which==Which::Snowmobile && p.car.pos.z>51660. {GLACIER}else{SUNSET};
                all.extend(car_bodies(p.which, &Pose::of(&p.car), false, false, None, &p.car, Finish { wear:0.,buggy, textured_cab: false, fire: fire_engine::Rig::default(), time: self.time }));
            }
            if walking && (pane != 0 || !self.inside) {
                all.push(w.walk.shown.explorer([0.012, 0.19, 0.45]));
            }
        }
        if self.snow_job.star {
            for i in 0..all.len() {
                if all[i].shape==Shape::Plough { all.push(Body {shape:Shape::ServiceStar,..all[i]}); }
            }
        }
        all
    }

    pub(crate) fn plough_sound(&self) -> (f32,bool) {
        let load=self.snow_job.load(0,self.time).max(self.snow_job.load(1,self.time));
        (load as f32,self.snow_job.horn(self.time))
    }

    /// True when the player is in a side activity (kart heat, ski resort, tank landing) where roadside fires pause.
    pub(crate) fn is_side_activity(&self) -> bool {
        self.explore.kart.is_some() || self.winter.is_some() || self.marines.is_some()
    }

    /// Apply hose recoil pushback to a walking firefighter and turn them smoothly toward their nozzle aim.
    pub(crate) fn push_walker(&mut self, seat: usize, dv: V3, face_heading: f64) {
        let Some(w) = &mut self.world else { return };
        let person = if seat == 0 {
            w.walk.person.as_mut()
        } else {
            w.companion.as_mut().and_then(|c| c.walk.person.as_mut())
        };
        if let Some(p) = person {
            p.vel += dv;
            p.heading = wrap_pi(p.heading + wrap_pi(face_heading - p.heading) * lag(DT, 0.10));
        }
    }

    #[cfg(test)]
    pub(crate) fn place_walker_for_test(&mut self, seat: usize, at: [f64; 2], land: &dyn Land) {
        let Some(w) = &mut self.world else { return };
        let walk = if seat == 0 {
            &mut w.walk
        } else if let Some(c) = w.companion.as_mut() {
            &mut c.walk
        } else {
            return;
        };
        walk.arrive(Person::at(at, 0.0, land));
    }

    /// World positions of any active fire-engine sirens (for extended-range traffic pull-over).
    pub(crate) fn siren_positions(&self) -> Vec<V3> {
        let mut out = Vec::new();
        if self.which == Which::FireEngine && self.fire_rig[0].siren {
            out.push(self.car.pos);
        }
        if let Some(c) = self.companion() && c.which == Which::FireEngine && self.fire_rig[1].siren {
            out.push(c.car.pos);
        }
        out
    }

    /// Fire engine audio mix levels: `(siren, bell, water, fire_roar)`.
    pub(crate) fn fire_sound(&self) -> (f32, f32, f32, f32) {
        let siren_on = (self.which == Which::FireEngine && self.fire_rig[0].siren)
            || self.companion().is_some_and(|c| c.which == Which::FireEngine && self.fire_rig[1].siren);
        (
            if siren_on { 1.0 } else { 0.0 },
            self.fire_duty.sound_bell,
            self.fire_duty.sound_water,
            self.fire_duty.sound_roar,
        )
    }

    /// What of it is drawn (single-pane view).
    pub fn bodies(&self) -> Vec<Body> {
        self.bodies_for(0)
    }
}

fn gears(which: Which) -> &'static motor::Box {
    match which {
        Which::Tug => &motor::TUGS,
        Which::Truck => &motor::TRUCKS,
        Which::Rally => &motor::RALLYS,
        Which::Tourer => &motor::TOURERS,
        Which::Buggy => &motor::BUGGYS,
        Which::Coupe => &motor::COUPES,
        Which::Plough => &motor::PLOUGHS,
        Which::FireEngine => &motor::FIRE_ENGINES,
        Which::Snowmobile => &motor::KARTS,
        Which::Odyssey => &motor::RC,
        Which::Kart => &motor::KARTS,
        Which::Arc => &motor::ARCS,
        Which::Flux => &motor::FLUXES,
        Which::Jade => &motor::JADES,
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
    moving_solids(life,time,life.traffic())
}

impl Wheels {
    pub(crate) fn moving_obstacles(&self, life: &Life, time: f64) -> Vec<Solid> {
        let guest = self.companion();
        if self.marines.is_some() || self.is_walking() || self.afloat().is_some() || self.wingman().is_some()
            || guest.is_some_and(|c| c.person().is_some()) {
            return going_by(life,time);
        }
        // Use the physics positions, not the interpolated cameras. Even a bus
        // extends less than 11 m from its axle. Leave ample room for a tick
        // of motion and contact corrections before the exact run_into test.
        let cars = [self.car.pos,guest.map_or(self.car.pos,|c| c.car.pos)];
        let drivers = &cars[..if guest.is_some() { 2 } else { 1 }];
        moving_solids(life,time,life.traffic_near(drivers,128.))
    }
}

fn moving_solids(life: &Life, time: f64, traffic: impl Iterator<Item = (Shape,V3,V3)>) -> Vec<Solid> {
    let jets = life.taxiing(time).flat_map(|j| aircraft(j.kind, j.pos, j.att.forward().heading(), j.vel, j.id.0));
    let cars = traffic.filter(|(shape, ..)| *shape as u16 <= Shape::Tug as u16).map(|(shape, at, vel)| {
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

/// The jet he came in, and the first of those that stand about.
const OWN_JET: u32 = 9_499;
/// Whether this is a fighter on the ramp, and not one of the big ones.
fn is_a_fighter(who: u32) -> bool {
    who == OWN_JET || who.checked_sub(OWN_JET + 1).and_then(|k| base::PARKED.get(k as usize)).is_some_and(|p| !p.kind.is_heavy())
}

/// Those that stand about at home.
pub fn parked() -> Vec<Solid> {
    parked_without(&[])
}
/// The same on a day when some of them are away.
pub fn parked_without(missing: &[usize]) -> Vec<Solid> {
    base::PARKED.iter().enumerate().filter(|(k, _)| !missing.contains(k)).flat_map(|(k, p)| aircraft(p.kind, v3(p.at[0], 0.0, p.at[1]), deg(p.heading_deg), V3::ZERO, 9_500 + k as u32)).collect()
}

fn chase_snow(winter: bool, inside: bool, white: f64) -> bool {
    winter && !inside && white > 0.
}

#[test]
fn only_an_exterior_camera_in_falling_snow_gets_flakes() {
    assert!(chase_snow(true, false, 0.001));
    assert!(!chase_snow(true, true, 0.001));
    assert!(!chase_snow(true, false, 0.));
    assert!(!chase_snow(false, false, 0.001));
}
