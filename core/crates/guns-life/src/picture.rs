//! What the renderer is given: bodies to place and puffs of dust, smoke and spray, for one moment.

use crate::country::Country;
use guns_core::{Quat, V3, math};

/// The models. The renderer makes them; see guns-render/src/life/models.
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
    Goose,
    Gull,
    Crow,
    Eagle,
    Crane,
}

impl Shape {
    pub const ALL: [Shape; 11] =
        [Shape::Car, Shape::Pickup, Shape::Lorry, Shape::Bus, Shape::Tractor, Shape::Trailer, Shape::Goose, Shape::Gull, Shape::Crow, Shape::Eagle, Shape::Crane];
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
    /// What its moving parts do. Birds: angle of the wingbeat, how wide it is, how the wings are held
    /// between beats, and 0. Vehicles: 0, 0, 0 and how bright the lamps are.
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

#[derive(Default)]
pub struct Picture {
    pub bodies: Vec<Body>,
    /// The farthest first.
    pub puffs: Vec<Puff>,
}

/// The most of each in one picture.
pub const BODIES: usize = 2_048;
pub const PUFFS: usize = 3_072;

impl Picture {
    pub fn roomy() -> Picture {
        Picture { bodies: Vec::with_capacity(BODIES), puffs: Vec::with_capacity(PUFFS) }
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
