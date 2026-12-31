//! Flown scenes in the helicopter that somebody talks the player through. The scene has the aircraft: it decides what a
//! push of the controls means just then, moves it by the same sticks as ever, and says what happens. Same player, same
//! ticks, same flight.

pub mod auto;
pub mod hover;
pub mod lift;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod patter;
pub mod practice;
pub mod snow;
pub mod voice;
pub mod words;

use crate::helo::{HeloFlight, Sortie};
use guns_flight::helo::Holding;
use crate::land::Land;
use crate::when::Conditions;
use guns_core::{V3, v3};
use guns_render::guns_world::Map;
use guns_render::land::Visitor;
use auto::Auto;
use hover::{Hover, Practice};
use lift::Lift;
use snow::Snow;
use voice::Voice;

/// What the player's hands do, on whatever they hold: each -1..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Push {
    pub right: f64,
    pub ahead: f64,
    pub turn: f64,
    pub climb: f64,
}

impl Push {
    pub fn length(&self) -> f64 {
        v3(self.right, 0.0, self.ahead).length()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stay over a square.
    Hover,
    /// Winch somebody in without seeing them, and then again with less light.
    Lift,
    Dusk,
    /// Down into three clearings, ahead of the snow that the rotor blows up.
    Snow,
    /// Without the engines, five times.
    Auto,
}

/// What came of it, for whatever is next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Seconds inside the square, or how many tries it took.
    pub inside: f64,
    pub tries: u32,
    /// Minutes of daylight used.
    pub minutes: f64,
}

pub enum Scene {
    Hover(Hover),
    Lift(Lift),
    Snow(Snow),
    Auto(Auto),
}

impl Scene {
    pub fn sortie(kind: Kind) -> Sortie {
        match kind {
            Kind::Hover => hover::sortie(),
            Kind::Lift | Kind::Dusk => lift::sortie(),
            Kind::Snow => snow::first(),
            Kind::Auto => auto::first(),
        }
    }

    /// `before` is what came of the hover: how steady the hands are decides how small the numbers are.
    pub fn new(kind: Kind, before: Option<Outcome>, minutes: f64) -> Scene {
        match kind {
            Kind::Hover => Scene::Hover(Hover::new()),
            Kind::Lift => Scene::Lift(Lift::new(false, before, minutes)),
            Kind::Dusk => Scene::Lift(Lift::new(true, before, minutes)),
            Kind::Snow => Scene::Snow(Snow::new()),
            Kind::Auto => Scene::Auto(Auto::new()),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            Scene::Hover(_) => Kind::Hover,
            Scene::Lift(l) if l.dusk => Kind::Dusk,
            Scene::Lift(_) => Kind::Lift,
            Scene::Snow(_) => Kind::Snow,
            Scene::Auto(_) => Kind::Auto,
        }
    }

    /// The first hover as the practice, on a controller or on keys: see [`hover::Practice`].
    pub fn practice(lesson: usize, keys: bool) -> Scene {
        Scene::Hover(hover::Hover::practice(lesson, keys))
    }

    /// One tick of the flight and of the scene. `player` is where the player has the controls that are theirs, when the scene
    /// leaves them any.
    pub fn step(&mut self, push: &Push, player: Option<&guns_flight::helo::Ask>, flight: &mut HeloFlight, land: &dyn Land) {
        match self {
            Scene::Hover(h) => h.step(push, player, flight, land),
            Scene::Lift(l) => l.step(push, flight, land),
            Scene::Snow(s) => s.step(push, flight, land),
            Scene::Auto(s) => s.step(push, flight, land),
        }
    }

    /// The controls the player has: a lesson may keep the rest.
    pub fn holding(&self) -> Holding {
        match self {
            Scene::Hover(h) => h.holding(),
            _ => Holding::ALL,
        }
    }

    /// Whether the aircraft's stabilisation is on, where the scene decides it.
    pub fn steadied(&self) -> Option<bool> {
        match self {
            Scene::Hover(h) => h.practice.as_deref().map(Practice::steadied),
            _ => None,
        }
    }

    /// The lesson the hover practice is on, to begin again at after a crash: the one before landing.
    pub fn lesson(&self) -> Option<usize> {
        match self {
            Scene::Hover(h) => h.practice.as_ref().map(|p| if p.lesson == practice::DOWN { practice::ALL } else { p.lesson }),
            _ => None,
        }
    }

    pub fn voice(&self) -> &Voice {
        match self {
            Scene::Hover(h) => &h.voice,
            Scene::Lift(l) => &l.voice,
            Scene::Snow(s) => &s.voice,
            Scene::Auto(s) => &s.voice,
        }
    }

    pub fn outcome(&self) -> Option<Outcome> {
        match self {
            Scene::Hover(h) => h.outcome,
            Scene::Lift(l) => l.outcome,
            Scene::Snow(s) => s.outcome,
            Scene::Auto(s) => s.outcome,
        }
    }

    /// How much brighter than usual it is shown. Eyes get used to blue light sooner than the picture does.
    pub fn exposure(&self) -> f32 {
        match self {
            Scene::Hover(_) => 1.2,
            Scene::Lift(l) => l.exposure(),
            Scene::Snow(_) => 1.15,
            Scene::Auto(_) => 1.0,
        }
    }

    /// The day and the weather of it, which change as it goes on.
    pub fn conditions(&self, map: &Map) -> Conditions {
        match self {
            Scene::Hover(_) => Conditions::december(map, 10.33 + 1.0),
            Scene::Lift(l) => l.conditions(map),
            Scene::Snow(s) => s.conditions(map),
            Scene::Auto(s) => s.conditions(map),
        }
    }

    /// Who and what is on the ground.
    pub fn company(&self) -> Vec<Visitor> {
        match self {
            Scene::Hover(_) => hover::company(),
            Scene::Lift(_) => lift::company(),
            Scene::Snow(_) => snow::company(),
            Scene::Auto(_) => auto::company(),
        }
    }

    /// A light that somebody has left on the ground, and its colour.
    pub fn torch(&self) -> Option<(V3, [f32; 3])> {
        match self {
            Scene::Lift(l) => l.torch(),
            _ => None,
        }
    }

    /// White over everything, while the aircraft goes round for another try, 0..1.
    pub fn veil(&self) -> f64 {
        match self {
            Scene::Lift(l) => l.veil,
            Scene::Snow(s) => s.veil,
            Scene::Auto(s) => s.veil,
            _ => 0.0,
        }
    }
}
