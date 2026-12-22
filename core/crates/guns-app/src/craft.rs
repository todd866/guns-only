//! Which aircraft the player is in. The game holds one of these and need not care which.

use crate::flight::{Flight, Intent};
use crate::helo::{Ask, HeloFlight, Sortie};
use crate::helo_hands::HeloHands;
use crate::land::Land;
use guns_core::{DeviceInput, Frame, JetKind};
use guns_flight::Handling;

pub enum Craft {
    Jet(Box<Flight>),
    Helo(Box<HeloFlight>, HeloHands),
}

/// What to fly next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Jet(Handling),
    Helo(Sortie),
}

/// A tick's worth of wishes, for whichever aircraft it is. A replay stores these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Jet(Intent),
    Helo(Ask),
}

impl Craft {
    pub fn new(choice: Choice, land: &dyn Land) -> Craft {
        match choice {
            Choice::Jet(law) => Craft::Jet(Box::new(Flight::new(law))),
            Choice::Helo(sortie) => Craft::Helo(Box::new(HeloFlight::new(sortie, land)), HeloHands::default()),
        }
    }

    pub fn kind(&self) -> JetKind {
        match self {
            Craft::Jet(_) => JetKind::F22,
            Craft::Helo(..) => JetKind::Heron,
        }
    }

    /// The helicopter's controls, read once for each picture. `None` in the jet, whose own hands do it.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Option<(Wish, crate::helo_hands::Orders)> {
        match self {
            Craft::Jet(_) => None,
            Craft::Helo(flight, hands) => {
                let (ask, orders) = hands.fly(input, flight, dt);
                Some((Wish::Helo(ask), orders))
            }
        }
    }

    /// One tick. A wish meant for the other aircraft leaves the controls where they are.
    pub fn step(&mut self, wish: &Wish, land: &dyn Land) {
        match (self, wish) {
            (Craft::Jet(flight), Wish::Jet(intent)) => flight.step(intent, land),
            (Craft::Jet(flight), _) => flight.step(&Intent::Hands(Default::default()), land),
            (Craft::Helo(flight, _), Wish::Helo(ask)) => flight.step(ask, land),
            (Craft::Helo(flight, _), _) => flight.step(&Ask::default(), land),
        }
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        match self {
            Craft::Jet(flight) => flight.frame(land),
            Craft::Helo(flight, _) => flight.frame(land),
        }
    }

    /// Seconds since it was lost.
    pub fn crashed(&self) -> Option<f64> {
        match self {
            Craft::Jet(flight) => flight.crashed,
            Craft::Helo(flight, _) => flight.crashed,
        }
    }

    /// Over the sea there is no land to draw: hand this to `renderer.sea.level`.
    pub fn sea(&self) -> Option<f64> {
        match self {
            Craft::Helo(flight, _) => flight.sortie().ship.map(|s| s.from.y),
            Craft::Jet(_) => None,
        }
    }
}
