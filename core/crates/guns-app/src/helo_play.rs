//! A flight in the helicopter as the game holds it: the sortie the player chose, their hands, the camera
//! behind it, and what to tell them.

use crate::hands::Order;
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::helo_hands::HeloHands;
use crate::helo_view::HeloChase;
use crate::land::Land;
use guns_core::{Device, DeviceInput, Frame, V3};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{Broken, Help};

/// What there is to do in it, as the pause menu lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trip {
    Clearing,
    Ship,
    Rescue,
    Free,
}

impl Trip {
    /// The next in the menu. `None` is the jet.
    pub fn after(now: Option<Trip>) -> Option<Trip> {
        match now {
            None => Some(Trip::Clearing),
            Some(Trip::Clearing) => Some(Trip::Ship),
            Some(Trip::Ship) => Some(Trip::Rescue),
            Some(Trip::Rescue) => Some(Trip::Free),
            Some(Trip::Free) => None,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Trip::Clearing => "CLEARING",
            Trip::Ship => "SHIP",
            Trip::Rescue => "RESCUE",
            Trip::Free => "FREE FLIGHT",
        }
    }

    pub fn sortie(self) -> Sortie {
        match self {
            Trip::Clearing => Sortie::clearing(),
            Trip::Ship => Sortie::deck(0.5),
            Trip::Rescue => Sortie::winch(),
            Trip::Free => Sortie::home(),
        }
    }
}

/// How long another go is offered in the air after someone has been brought aboard, seconds.
const OFFER: f64 = 12.0;
/// The first words stay until the player has moved something for this long.
const LEARNT: f64 = 2.5;

pub struct HeloPlay {
    pub flight: HeloFlight,
    pub hands: HeloHands,
    pub chase: HeloChase,
    ask: Ask,
    /// Seconds since the job was done.
    done: Option<f64>,
    /// Seconds that the player has been moving it.
    moved: f64,
}

impl HeloPlay {
    pub fn new(sortie: Sortie, help: Help, land: &dyn Land) -> HeloPlay {
        HeloPlay {
            flight: HeloFlight::new(sortie, land),
            hands: HeloHands::with(help),
            chase: HeloChase::default(),
            ask: Ask::default(),
            done: None,
            moved: 0.0,
        }
    }

    /// Read the controls, once for each picture.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Vec<Order> {
        let offered = self.offers_another();
        let (ask, orders) = self.hands.fly(input, &self.flight, offered, dt);
        if ask.moves() {
            self.moved += dt;
        }
        self.ask = ask;
        orders
    }

    /// Nobody is at the controls: it stays where it is.
    pub fn rest(&mut self) {
        self.ask = Ask::default();
    }

    pub fn step(&mut self, land: &dyn Land) {
        self.flight.step(&self.ask, land);
        HeloHands::after_first_tick(&mut self.ask);
        self.done = match self.done {
            Some(t) => Some(t + guns_core::DT),
            None => (self.flight.stage() == Stage::Done).then_some(0.0),
        };
    }

    pub fn frame(&self, land: &dyn Land) -> Frame {
        self.flight.frame(land)
    }

    #[cfg(test)]
    pub fn finish(&mut self) {
        self.done = Some(0.0);
    }

    /// The job is done, and a press begins it again.
    pub fn offers_another(&self) -> bool {
        self.flight.crashed.is_none() && self.done.is_some_and(|t| t < OFFER || self.flight.helo.on_ground())
    }

    /// How it went, once it is done.
    pub fn result(&self) -> Option<(&'static str, Option<u32>)> {
        self.offers_another().then(|| match self.flight.landing {
            Some(l) => ("DOWN AND SAFE", Some(l.grade(&self.flight.helo))),
            None => ("ABOARD", None),
        })
    }

    /// Height of the sea it flies over, if it is out at sea.
    pub fn sea(&self) -> Option<f64> {
        self.flight.sortie().ship.map(|s| s.from.y)
    }

    /// Where the ground or the sea is under a place.
    pub fn floor(&self, land: &dyn Land, at: V3) -> f64 {
        self.sea().unwrap_or_else(|| land.height(at.x, at.z))
    }

    /// What broke it.
    pub fn fault(&self) -> Option<&'static str> {
        Some(match self.flight.helo.broken? {
            Broken::Landing => "TOO HARD: THE WHEELS GAVE WAY",
            Broken::Rotor => "THE ROTOR HIT SOMETHING",
            Broken::Body => "IT ROLLED OVER",
            Broken::Water => "IT FILLED WITH WATER",
        })
    }

    /// The one thing to do next, and whether it is urgent.
    pub fn advice(&self, device: Device, land: &dyn Land) -> Option<(&'static str, bool)> {
        let f = &self.flight;
        let per = |pad: &'static str, remote: &'static str, touch: &'static str, keys: &'static str| match device {
            Device::Pad => pad,
            Device::Remote => remote,
            Device::Touch => touch,
            _ => keys,
        };
        if f.crashed.is_some() {
            return None;
        }
        if f.helo.afloat > 0.0 {
            let words = per("ON THE WATER: HOLD RT TO CLIMB", "ON THE WATER: SLIDE TO LEAVE", "ON THE WATER: HOLD +", "ON THE WATER: HOLD W TO CLIMB");
            return Some((words, true));
        }
        if self.hands.help == Help::None {
            return None;
        }
        if self.moved < LEARNT && self.hands.help == Help::Easy {
            let words = if f.helo.on_ground() {
                per("HOLD RT TO LIFT OFF", "SLIDE TO LIFT OFF", "HOLD + TO LIFT OFF", "HOLD W TO LIFT OFF")
            } else {
                per("PUSH THE LEFT STICK TO GO, LET GO TO STOP", "SLIDE THE CIRCLE WHERE YOU WANT TO BE", "SLIDE TO GO, LIFT TO STOP", "ARROWS TO GO, LET GO TO STOP")
            };
            return Some((words, false));
        }
        let goal = f.goal(land)?;
        let away = (goal - f.helo.pos).flat().length();
        let words = match (f.sortie().job, f.stage()) {
            (_, Stage::Done | Stage::Failed) | (Job::None, _) => return None,
            (Job::Winch { .. }, Stage::Working) => "ON THE HOOK: HOLD STILL",
            (Job::Winch { .. }, _) if away < 9.0 => {
                per("HOLD D-PAD DOWN: THE HOOK", "CLICK TO LOWER THE HOOK", "TAP TO LOWER THE HOOK", "HOLD G TO LOWER THE HOOK")
            }
            (Job::Winch { .. }, _) => "STOP OVER THE ONE IN THE WATER",
            (_, Stage::Working) => "DOWN: LET IT SETTLE",
            _ if away < 6.0 => per("HOLD LT TO COME DOWN", "CLICK TO LAND", "HOLD - TO COME DOWN", "HOLD S TO COME DOWN"),
            _ => "STOP OVER THE CIRCLE",
        };
        Some((words, false))
    }
}
