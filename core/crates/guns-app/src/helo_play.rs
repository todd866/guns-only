//! A flight in the helicopter as the game holds it: the sortie the player chose, their hands, the camera
//! behind it, and what to tell them.

use crate::couch::PLACES;
use crate::crew::Crew;
use crate::hands::Order;
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::helo_hands::HeloHands;
use crate::helo_view::HeloChase;
use crate::land::Land;
use crate::scene::{Kind, Outcome, Push, Scene};
use guns_core::{Device, DeviceInput, Frame, JetFrame, V3, button, key};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::{Broken, Help};
use guns_render::land::Visitor;

/// How long another go is offered in the air after someone has been brought aboard, seconds.
const OFFER: f64 = 12.0;
/// The first words stay until the player has moved something for this long.
const LEARNT: f64 = 2.5;

pub struct HeloPlay {
    pub flight: HeloFlight,
    pub hands: HeloHands,
    pub chase: HeloChase,
    /// Who waits on the ground.
    pub visitors: Vec<Visitor>,
    ask: Ask,
    /// Somebody talks the player through it.
    pub scene: Option<Scene>,
    /// Two people work it, or one and the computer.
    pub crew: Option<Crew>,
    push: Push,
    /// Seconds since the job was done.
    done: Option<f64>,
    /// Seconds that the player has been moving it.
    moved: f64,
}

impl HeloPlay {
    pub fn new(sortie: Sortie, help: Help, land: &dyn Land) -> HeloPlay {
        HeloPlay {
            visitors: sortie.visitors(),
            flight: HeloFlight::new(sortie, land),
            hands: HeloHands::with(help),
            chase: HeloChase::default(),
            ask: Ask::default(),
            scene: None,
            crew: None,
            push: Push::default(),
            done: None,
            moved: 0.0,
        }
    }

    /// A scene, with what came of the hover before it and the minutes of daylight already gone.
    pub fn scene(kind: Kind, before: Option<Outcome>, minutes: f64, help: Help, land: &dyn Land) -> HeloPlay {
        let scene = Scene::new(kind, before, minutes);
        HeloPlay { visitors: scene.company(), scene: Some(scene), flight: if matches!(kind, Kind::Snow | Kind::Auto) { HeloFlight::new(Scene::sortie(kind), land) } else { HeloFlight::settled(Scene::sortie(kind), land) }, ..HeloPlay::new(Scene::sortie(kind), help, land) }
    }

    /// For a crew of two.
    pub fn crew(help: Help, land: &dyn Land) -> HeloPlay {
        HeloPlay { crew: Some(Crew::new(help)), ..HeloPlay::new(Crew::sortie(), help, land) }
    }

    /// Somebody joins a rescue that one person began.
    pub fn becomes_a_crew(&mut self) {
        if self.crew.is_none() && self.takes_two() {
            self.crew = Some(Crew::new(self.hands.help));
            self.done = None;
        }
    }
    /// There is a winch to work, and nobody who talks as if they worked it.
    pub fn takes_two(&self) -> bool {
        self.crew.is_some() || self.scene.is_none() && matches!(self.flight.sortie().job, Job::Winch { .. }) && self.flight.stage() != Stage::Done
    }

    /// Everybody's controls, once for each picture.
    pub fn read_crew(&mut self, everybody: &[Option<DeviceInput>; PLACES], dt: f64) -> Vec<(usize, Order)> {
        let Some(crew) = &mut self.crew else { return Vec::new() };
        let orders = crew.read(everybody, &self.flight, dt);
        self.hands.look = crew.pilot.map(|i| crew.hands[i].look).unwrap_or_default();
        orders
    }

    /// The same from its beginning.
    pub fn again(&self, help: Help, land: &dyn Land) -> HeloPlay {
        if let Some(crew) = &self.crew {
            let (crew, flight) = crew.again(land);
            return HeloPlay { crew: Some(crew), flight, ..HeloPlay::new(Crew::sortie(), help, land) };
        }
        match &self.scene {
            Some(scene) => HeloPlay::scene(scene.kind(), None, 0.0, help, land),
            None => HeloPlay::new(*self.flight.sortie(), help, land),
        }
    }

    pub fn follow(&mut self, shown: &JetFrame, dt: f64) {
        self.chase.follow(shown, dt);
    }

    /// Read the controls, once for each picture.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Vec<Order> {
        if self.scene.is_some() {
            let (push, mut orders) = self.hands.push(input, dt);
            self.push = push;
            let press = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & key::ENTER != 0;
            if press && self.offers_another() {
                orders = vec![Order::Again];
            }
            return orders;
        }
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
        self.push = Push::default();
    }

    pub fn step(&mut self, land: &dyn Land) {
        if let Some(crew) = &mut self.crew {
            return crew.step(&mut self.flight, land);
        }
        if let Some(scene) = &mut self.scene {
            scene.step(&self.push, &mut self.flight, land);
            self.done = match self.done {
                Some(t) => Some(t + guns_core::DT),
                None => scene.outcome().map(|_| 0.0),
            };
            return;
        }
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
        self.flight.crashed.is_none() && self.done.is_some_and(|t| self.scene.is_some() || t < OFFER || self.flight.helo.on_ground())
    }

    /// How it went, once it is done.
    pub fn result(&self) -> Option<(&'static str, Option<u32>)> {
        if self.crew.is_some() {
            return None;
        }
        if let Some(scene) = &self.scene {
            return self.offers_another().then(|| match scene.kind() {
                Kind::Hover => ("SECONDS INSIDE", scene.outcome().map(|o| o.inside.round() as u32)),
                Kind::Snow => ("THREE CLEARINGS", None),
                Kind::Auto => ("DOWN FIVE TIMES", None),
                _ => ("ABOARD", None),
            });
        }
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
        let per = |pad: &'static str, remote: &'static str, touch: [&'static str; 2], keys: &'static str| match device {
            Device::Pad => pad,
            Device::Remote => remote,
            // With a thumb, and tilted.
            Device::Touch => touch[usize::from(self.hands.tilted)],
            _ => keys,
        };
        // Somebody else is talking.
        if f.crashed.is_some() || self.scene.is_some() || self.crew.is_some() {
            return None;
        }
        if f.helo.afloat > 0.0 {
            let words = per("ON THE WATER: HOLD RT TO CLIMB", "ON THE WATER: HOLD THE MIDDLE", ["ON THE WATER: HOLD +", "ON THE WATER: LEVER UP"], "ON THE WATER: HOLD W TO CLIMB");
            return Some((words, true));
        }
        if self.hands.help == Help::None {
            return None;
        }
        if self.moved < LEARNT && self.hands.help == Help::Easy {
            let words = if f.helo.on_ground() {
                per("HOLD RT TO LIFT OFF", "HOLD THE MIDDLE TO LIFT OFF", ["HOLD + TO LIFT OFF", "LEVER UP TO LIFT OFF"], "HOLD W TO LIFT OFF")
            } else {
                per("PUSH THE LEFT STICK TO GO, LET GO TO STOP", "RING: GO THAT WAY. LET GO: STOP", ["SLIDE TO GO, LIFT TO STOP", "TILT TO GO. IT LEVELS WITH THE PHONE"], "ARROWS TO GO, LET GO TO STOP")
            };
            return Some((words, false));
        }
        let goal = f.goal(land)?;
        let away = (goal - f.helo.pos).flat().length();
        let words = match (f.sortie().job, f.stage()) {
            (_, Stage::Done | Stage::Failed) | (Job::None, _) => return None,
            (Job::Winch { .. }, Stage::Working) => "ON THE HOOK: HOLD STILL",
            (Job::Winch { .. }, _) if away < 9.0 => {
                per("HOLD D-PAD DOWN: THE HOOK", "PLAY / PAUSE: LOWER THE HOOK", ["TAP TO LOWER THE HOOK"; 2], "HOLD G TO LOWER THE HOOK")
            }
            (Job::Winch { .. }, _) => "STOP OVER THE SWIMMER",
            (_, Stage::Working) => "DOWN: LET IT SETTLE",
            // The middle moves least, and the top of the swell is where the deck is stillest.
            (Job::Deck, _) if away < 6.0 && f.helo.height < 6.0 => "LAND AT THE TOP OF THE SWELL",
            (Job::Deck, _) if (6.0..25.0).contains(&away) => "LOOK AT THE MIDDLE OF THE SHIP",
            _ if away < 6.0 => per("HOLD LT TO COME DOWN", "HOLD PLAY / PAUSE TO COME DOWN", ["HOLD - TO COME DOWN", "LEVER DOWN TO COME DOWN"], "HOLD S TO COME DOWN"),
            _ => "STOP OVER THE CIRCLE",
        };
        Some((words, false))
    }
}
