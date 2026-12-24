//! What the renderer is given: bodies to place and puffs of dust, smoke and spray, for one moment.

use crate::country::Country;
use guns_core::{Quat, V3, math};

/// The models. The renderer makes them; see guns-models/src/living.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Shape {
    Car,
    Pickup,
    Lorry,
    Bus,
    Tractor,
    /// A farm trailer, towed.
    Trailer,
    FuelTruck,
    Tug,
    /// The railway's.
    Engine,
    Hopper,
    Tanker,
    Boxcar,
    Boat,
    FloatPlane,
    Goose,
    SnowGoose,
    Gull,
    Crow,
    Eagle,
    Crane,
    Cow,
    Horse,
    Sheep,
    Moose,
    Bear,
    Person,
    /// On a line between two posts.
    Washing,
    // What stands about on some days and not on others: see guns-models/src/living/props.rs.
    /// The lowest one has the height of the whole mast, metres, in the first place of its pose, for its shadow.
    MastPiece,
    MastLamp,
    Sandbags,
    NettedTank,
    Boards,
    BoxTrailer,
    Cone,
    RoadBoard,
    Heap,
    SnowFence,
    // What a player drives, and its parts: see guns-models/src/living/driven.rs.
    OwnTug,
    OwnTruck,
    TruckGlass,
    TruckCab,
    /// Of a radius of one, with its outside to the right.
    RoadWheel,
    HandWheel,
    Driver,
    /// From the nose wheel of a jet to whatever pulls it, along z.
    TowBar,
    Chock,
    /// The arm of a gate, along z from its post, and what the post stands in.
    Barrier,
    Booth,
    /// A building that is flown into, its four outer sides and its roof, its floor, a chest for tools, a small drone and one of its propellers:
    /// see guns-models/src/living/hangar.rs.
    Hangar,
    HangarBack,
    HangarLeft,
    HangarRight,
    HangarFront,
    HangarRoof,
    HangarFloor,
    Toolbox,
    Drone,
    Blades,
    /// A metre of painted line.
    Line,
    /// The hand of a dial, pointing up.
    Needle,
    /// Half a metre of rubber left on the road.
    Skid,
    /// Four engines and an upper deck, two engines and two aisles, two engines and one, and two propellers.
    Jumbo,
    Widebody,
    Airliner,
    Commuter,
    /// A high wing on wheels, the same with fat tyres and a tail wheel, long wings and no engine, and a small helicopter.
    Lightplane,
    Cub,
    Glider,
    Rotorcraft,
}

impl Shape {
    pub const ALL: [Shape; 69] = [
        Shape::Car, Shape::Pickup, Shape::Lorry, Shape::Bus, Shape::Tractor, Shape::Trailer,
        Shape::FuelTruck, Shape::Tug, Shape::Engine, Shape::Hopper, Shape::Tanker, Shape::Boxcar,
        Shape::Boat, Shape::FloatPlane, Shape::Goose, Shape::SnowGoose, Shape::Gull, Shape::Crow, Shape::Eagle,
        Shape::Crane, Shape::Cow, Shape::Horse, Shape::Sheep, Shape::Moose, Shape::Bear,
        Shape::Person, Shape::Washing,
        Shape::MastPiece, Shape::MastLamp, Shape::Sandbags, Shape::NettedTank, Shape::Boards, Shape::BoxTrailer, Shape::Cone, Shape::RoadBoard, Shape::Heap, Shape::SnowFence,
        Shape::OwnTug, Shape::OwnTruck, Shape::TruckGlass, Shape::TruckCab, Shape::RoadWheel,
        Shape::HandWheel, Shape::Driver, Shape::TowBar, Shape::Chock, Shape::Barrier, Shape::Booth,
        Shape::Hangar, Shape::HangarBack, Shape::HangarLeft, Shape::HangarRight, Shape::HangarFront, Shape::HangarRoof, Shape::HangarFloor, Shape::Toolbox, Shape::Drone, Shape::Blades, Shape::Line, Shape::Needle, Shape::Skid,
        Shape::Jumbo, Shape::Widebody, Shape::Airliner, Shape::Commuter,
        Shape::Lightplane, Shape::Cub, Shape::Glider, Shape::Rotorcraft,
    ];

    pub fn is_bird(self) -> bool {
        matches!(self, Shape::Goose | Shape::SnowGoose | Shape::Gull | Shape::Crow | Shape::Eagle | Shape::Crane)
    }

    /// What a player drives and what belongs to it, which is only ever near.
    pub fn is_driven(self) -> bool {
        (Shape::OwnTug as u8..=Shape::Skid as u8).contains(&(self as u8))
    }

    /// Lies on the ground and is no thicker than paint.
    pub fn is_flat(self) -> bool {
        matches!(self, Shape::Line | Shape::Skid | Shape::HangarFloor)
    }

    /// Whether it has headlamps, for which the fourth number of a pose is kept.
    pub fn has_lamps(self) -> bool {
        (self as u8) <= Shape::Engine as u8 || self.is_aircraft()
    }

    pub fn is_aircraft(self) -> bool {
        (self as u8) >= Shape::Jumbo as u8 || self == Shape::FloatPlane
    }

    /// Metres from its middle to its farthest part, near enough to tell whether it can be seen.
    pub fn reach(self) -> f64 {
        match self {
            Shape::Jumbo => 37.0,
            Shape::Widebody => 32.0,
            Shape::Airliner => 20.0,
            Shape::Commuter => 14.0,
            Shape::Glider => 7.5,
            _ => 5.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub shape: Shape,
    /// Where its feet or wheels stand, or the middle of a bird.
    pub at: V3,
    pub turn: Quat,
    pub scale: f32,
    /// Paint, feathers or coat, in linear light.
    pub tint: [f32; 3],
    /// What its moving parts do, in radians. Birds: where the wingbeat is, how wide it is, how the wings are
    /// held between beats, and 0. Animals: where the stride is, how wide it is, and how far the head is down.
    /// People: the stride, or a waving hand when they stand, how wide it is, then how far the right and left
    /// arms are raised. Vehicles: 0, 0, 0 and how bright the lamps are, and
    /// aircraft the same, with how far the wheels are up in the second place, and 1 in the third while they fly. Washing: the flapping, and how much.
    pub pose: [f32; 4],
    /// Metres a second, so that a picture can be followed from the one before.
    pub vel: V3,
}

/// A soft ball of dust, smoke or spray.
#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub at: V3,
    pub radius: f32,
    /// Share of light it stops at its middle.
    pub thick: f32,
    pub color: [f32; 3],
    /// Its middle's height above the ground, below which nothing is drawn.
    pub above: f32,
    /// Decides its shape, 0..1.
    pub seed: f32,
    /// Seconds since it was raised. It boils slowly.
    pub age: f32,
    /// The compass heading it is drawn out along.
    pub lies: f32,
}

/// White water behind something that goes along the surface.
#[derive(Clone, Copy, Debug)]
pub struct Wake {
    pub at: V3,
    pub heading: f32,
    /// Metres.
    pub long: f32,
    pub strength: f32,
}

#[derive(Default)]
pub struct Picture {
    pub bodies: Vec<Body>,
    /// The farthest first.
    pub puffs: Vec<Puff>,
    pub wakes: Vec<Wake>,
    /// The wash of a low jet, as points along the line under it from the newest back: where on the ground,
    /// seconds since it came, and how strong it was, 0..1.
    pub wash: Vec<(V3, f32, f32)>,
}

/// The most of each in one picture.
pub const BODIES: usize = 2_048;
pub const PUFFS: usize = 3_072;
pub const WAKES: usize = 64;
pub const WASH: usize = 8;

impl Picture {
    pub fn roomy() -> Picture {
        Picture { bodies: Vec::with_capacity(BODIES), puffs: Vec::with_capacity(PUFFS), wakes: Vec::with_capacity(WAKES), wash: Vec::with_capacity(WASH) }
    }

    pub fn add(&mut self, body: Body) {
        if self.bodies.len() < BODIES {
            self.bodies.push(body);
        }
    }
}

/// The part of the world a camera sees.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub eye: V3,
    /// Inward normals of its four sides.
    sides: [V3; 4],
}

impl Sight {
    /// `tall` is the whole angle from bottom to top, and `aspect` width over height.
    pub fn new(eye: V3, att: Quat, tall: f64, aspect: f64) -> Sight {
        let ty = math::tan(tall * 0.5);
        let tx = ty * aspect;
        let (r, u, f) = (att.right(), att.up(), att.forward());
        Sight { eye, sides: [(f * tx - r).unit(), (f * tx + r).unit(), (f * ty - u).unit(), (f * ty + u).unit()] }
    }

    /// Everything there is, from one place.
    pub fn all_round(eye: V3) -> Sight {
        Sight { eye, sides: [V3::ZERO; 4] }
    }

    pub fn holds(&self, centre: V3, radius: f64) -> bool {
        self.sides.iter().all(|n| n.dot(centre - self.eye) > -radius)
    }

    /// Whether something of this size is in view and large enough to be made out.
    pub fn shows(&self, at: V3, radius: f64) -> bool {
        (at - self.eye).length_sq() < (radius * 1_500.0) * (radius * 1_500.0) && self.holds(at, radius)
    }
}

/// What a picture is taken of, and when.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub time: f64,
    pub sight: &'a Sight,
    pub land: &'a dyn Country,
    /// Share of drivers with their lamps on.
    pub lamps: f32,
}
