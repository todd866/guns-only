//! Whatever is in the air with the player.

use super::{Level, Mind, Rules, Sight};
use crate::flight::{Flight, Intent};
use crate::land::Land;
use crate::wing::{Person, Spot};
use guns_core::units::deg;
use guns_core::{JetKind, V3};
use guns_flight::Handling;

/// Anything that can be flown against: the computer's jet, a drone, somebody else on the sofa.
pub trait Other {
    /// One tick, with where the player is now.
    fn step(&mut self, player: &Sight, rules: &Rules, land: &dyn Land);
    /// Where it is, for the rules and the avoidance, and how it looks, for the picture.
    fn person(&self, land: &dyn Land) -> Person;
    /// It has hit something, and only falls from now on.
    fn hit(&mut self) {}
    fn kind(&self) -> JetKind {
        JetKind::F22
    }
}

/// Where one of them begins, seen from the other: metres ahead, to the right and above, turned so far to the right, degrees,
/// and how fast, knots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub ahead: f64,
    pub right: f64,
    pub above: f64,
    pub turned: f64,
    pub knots: f64,
}

impl Place {
    /// Where that is and which way it goes, from somebody here who goes that way.
    pub fn from(&self, pos: V3, way: V3) -> (V3, V3) {
        let way = way.flat().unit_or(V3::FORWARD);
        let at = pos + way * self.ahead + V3::UP.cross(way) * self.right + V3::UP * self.above;
        (at, V3::from_heading(way.heading() + deg(self.turned), 0.0))
    }
}

/// Where it is to be, going which way at how many m/s of airspeed, how good, and by which of the laws the player flies by.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub pos: V3,
    pub way: V3,
    pub cas: f64,
    pub level: Level,
    pub law: Handling,
}

/// What brings it.
pub type Bring = fn(&Start) -> Box<dyn Other>;

/// The player's own jet, by the same laws, with a [`Mind`] in the seat.
pub struct Fighter {
    pub flight: Flight,
    mind: Mind,
}

impl Fighter {
    pub fn bring(s: &Start) -> Box<dyn Other> {
        Box::new(Fighter { flight: Flight::begin(s.law, s.pos, s.way, s.cas).trimmed(s.cas), mind: Mind::new(s.level) })
    }
}

impl Other for Fighter {
    fn step(&mut self, player: &Sight, rules: &Rules, land: &dyn Land) {
        let jet = &self.flight.jet;
        let spare = jet.pos.y - land.height(jet.pos.x, jet.pos.z) - rules.floor;
        let stick = self.mind.stick(jet, player, rules, spare);
        self.flight.step(&Intent::Stick(stick), land);
    }
    fn person(&self, land: &dyn Land) -> Person {
        Person { spot: Spot::of(&self.flight.jet), frame: self.flight.jet_frame(land) }
    }
    fn hit(&mut self) {
        self.flight.collide();
    }
}
