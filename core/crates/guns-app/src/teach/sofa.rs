//! The first few things to try for each of two people who share a screen, in the shape of the first mission: one at a
//! time, large, with their own control drawn, and ticked as it is done and in any order. See play.rs.
//!
//! The first person's seats are kept with what they know. Of the others nothing is known but what they have done since
//! they sat down. A new scene for two needs a name for each seat, a list for each, and what counts as doing each thing.

use super::grip::{self, Grip};
use super::play::{Deed, Play, SEATS, Seat};
use super::{Known, Move};
use crate::comfort::Comfort;
use crate::couch::PLACES;
use crate::crew::{Crew, Role};
use crate::pair::{LEAD, Pair};
use crate::teach::caption::Hold;
use guns_core::units::to_deg;
use guns_core::Device;
use guns_render::overlay::Overlay;

const PILOT: &[Deed] = &[Deed::Say, Deed::Go, Deed::Lift, Deed::Turn];
/// One thumb and a circle, and it keeps its own height.
const PILOT_BY_THUMB: &[Deed] = &[Deed::Say, Deed::Go];
const HOIST: &[Deed] = &[Deed::Say, Deed::Tell, Deed::Cable, Deed::Steady];
const HOIST_BY_THUMB: &[Deed] = &[Deed::Say, Deed::Tell, Deed::Cable];
/// With easy flying his speed is held for him.
const LEADS_EASY: &[Deed] = &[Deed::Say, Deed::Roll, Deed::Watch];
const LEADS: &[Deed] = &[Deed::Say, Deed::Roll, Deed::Speed, Deed::Watch];
/// A slide moves a ring, up and down as well as across.
const JOINS_BY_THUMB: &[Deed] = &[Deed::Roll, Deed::Speed, Deed::Watch];
const JOINS: &[Deed] = &[Deed::Roll, Deed::Pull, Deed::Speed, Deed::Watch];

/// No broader than the heading it hangs under.
const BROAD: f32 = 540.0;
/// How much of each is enough, seconds.
const TRIED: f64 = 0.3;

/// What one person has in their hands, and what they are doing with it now.
pub struct Doing {
    pub seat: Seat,
    pub deeds: &'static [Deed],
    /// Whether they are doing each of them at this moment.
    pub now: Vec<(Deed, bool)>,
}

#[derive(Clone, Debug, Default)]
pub struct Sofa {
    plays: [Option<Play>; PLACES],
    sat: [[bool; SEATS.len()]; PLACES],
}

impl Sofa {
    pub fn play(&self, place: usize) -> Option<&Play> {
        self.plays[place].as_ref()
    }
    /// Nobody shares the screen any more, and whoever sits down next may be somebody else.
    pub fn leave(&mut self) {
        *self = Sofa::default();
    }

    /// Once a picture for each place. True when something has just been ticked.
    pub fn step(&mut self, place: usize, doing: Option<Doing>, known: &mut Known, dt: f64) -> bool {
        let play = &mut self.plays[place];
        // Away for a moment, or looking at how it went. It waits.
        let Some(doing) = doing else { return false };
        let sat = |sat: &[bool; SEATS.len()], known: &Known| sat[doing.seat as usize] || place == 0 && known.sat_in(doing.seat);
        if play.as_ref().is_none_or(|p| p.seat != doing.seat) {
            *play = (!sat(&self.sat[place], known)).then(|| Play::new(doing.seat, doing.deeds));
        }
        let Some(p) = play else { return false };
        p.with(doing.deeds);
        p.pass(dt);
        for (deed, on) in doing.now {
            p.also(deed, on, if deed == Deed::Say { 0.0 } else { TRIED }, dt);
        }
        let news = p.take_news();
        if p.over() {
            self.sat[place][doing.seat as usize] = true;
            if place == 0 {
                known.sits_in(doing.seat);
            }
            *play = None;
        }
        news
    }
}

/// In the helicopter. Its crew keep count of what each of them does.
pub fn crewed(crew: &Crew, place: usize) -> Option<Doing> {
    let role = crew.role(place).filter(|_| !crew.is_done())?;
    let ([first, second, third], said) = crew.doing(place);
    let thumb = crew.devices[place] == Device::Remote;
    Some(match role {
        Role::Pilot => Doing {
            seat: Seat::Pilot,
            deeds: if thumb { PILOT_BY_THUMB } else { PILOT },
            now: vec![(Deed::Say, said), (Deed::Go, first), (Deed::Lift, second), (Deed::Turn, third)],
        },
        Role::Winch => Doing {
            seat: Seat::Hoist,
            deeds: if thumb { HOIST_BY_THUMB } else { HOIST },
            now: vec![(Deed::Say, said), (Deed::Cable, first), (Deed::Tell, second), (Deed::Steady, third)],
        },
    })
}

/// In one of two jets.
pub fn paired(pair: &Pair, place: usize, grip: &Grip) -> Option<Doing> {
    let ship = pair.ship_of(place).filter(|_| !pair.is_done() && pair.crashed.is_none())?;
    let easy = pair.easy[place] || pair.devices[place] == Device::Remote;
    let bank = to_deg(pair.ships[ship].player().att.heading_pitch_bank().2).abs();
    let said = pair.rules().caller.is_some_and(|c| c.begun);
    let now = vec![
        (Deed::Say, said),
        (Deed::Roll, grip.right.abs() > 0.12 && bank > 12.0),
        (Deed::Pull, grip.pull.abs() > 0.12),
        (Deed::Speed, grip.push.abs() > 0.1),
        (Deed::Watch, pair.watches(ship)),
    ];
    Some(match ship {
        LEAD => Doing { seat: Seat::Lead, deeds: if easy { LEADS_EASY } else { LEADS }, now },
        _ => Doing { seat: Seat::Two, deeds: if pair.devices[place] == Device::Remote { JOINS_BY_THUMB } else { JOINS }, now },
    })
}

/// The control for it, what to call it, and what is worth knowing.
fn asked(seat: Seat, deed: Deed, device: Device, plain: bool) -> (Move, [&'static str; 2]) {
    let thumb = device == Device::Remote;
    let keys = matches!(device, Device::Keyboard | Device::None);
    match (deed, seat) {
        (Deed::Say, Seat::Pilot) => (Move::Press, ["CALL IT", "YOU ARE ON FINAL APPROACH"]),
        (Deed::Say, Seat::Hoist) => (Move::Press, ["ANSWER", "WHEN THE PILOT HAS CALLED"]),
        (Deed::Say, _) => (Move::Press, ["CALL IT", "THEN THE TURN BEGINS"]),
        (Deed::Go, _) if thumb => (Move::Fly([0.0, 1.0]), ["SLIDE THE CIRCLE", "THE AIRCRAFT GOES TO IT"]),
        (Deed::Go, _) if plain => (Move::Fly([0.0, -1.0]), ["GO", "LET GO AND IT STOPS"]),
        (Deed::Go, _) => (Move::Fly([0.0, -1.0]), ["LEAN", "IT GOES THE WAY IT LEANS"]),
        (Deed::Lift, _) => (Move::Power(1.0), ["UP OR DOWN", ""]),
        (Deed::Turn, _) => (Move::Turn(1.0), ["TURN", ""]),
        (Deed::Tell, _) if thumb => (Move::Power(1.0), ["TELL THE PILOT", "THE EDGE THAT IS THE WAY TO GO"]),
        (Deed::Tell, _) => (if keys { Move::Look(1.0) } else { Move::Turn(1.0) }, ["TELL THE PILOT", "WHICH WAY TO GO"]),
        (Deed::Cable, _) => (if thumb { Move::Fly([0.0, -1.0]) } else { Move::Power(-1.0) }, ["HOOK DOWN OR UP", ""]),
        (Deed::Steady, _) => (Move::Fly([1.0, 0.0]), ["PUSH THE CABLE", "AGAINST ANY SWING"]),
        (Deed::Roll, Seat::Lead) if thumb => (Move::Fly([1.0, 0.0]), ["SLIDE THAT WAY", "UNTIL IT LEANS 30 DEGREES"]),
        (Deed::Roll, _) if thumb => (Move::Fly([1.0, 0.0]), ["SLIDE", "TOWARD THE GREEN RING"]),
        (Deed::Roll, Seat::Lead) => (Move::Fly([1.0, 0.0]), [if plain { "LEAN" } else { "ROLL" }, "TO 30 DEGREES, AND HOLD IT"]),
        (Deed::Roll, _) => (Move::Fly([1.0, 0.0]), [if plain { "LEAN" } else { "ROLL" }, "WHITE MARK INTO THE GREEN RING"]),
        (Deed::Pull, _) => (Move::Fly([0.0, 1.0]), [if plain { "CLIMB OR DIVE" } else { "PULL" }, ""]),
        (Deed::Speed, _) => (Move::Power(-1.0), ["FASTER OR SLOWER", ""]),
        (_, Seat::Lead) => (Move::Press, ["HOLD: LOOK AT TWO", "A TAP IS YOUR NEXT CALL"]),
        _ => (Move::Press, ["HOLD: LOOK AT LEAD", ""]),
    }
}

/// Which one of them, what they hold, and whether they have the easy way of flying.
pub struct Who<'a> {
    pub place: usize,
    pub device: Device,
    pub plain: bool,
    pub comfort: &'a Comfort,
}

/// Under their own heading, whose lower edge and middle these are. Nobody doing anything about it, it is smaller.
pub fn draw(o: &mut Overlay, sofa: &Sofa, who: &Who, time: f64, [middle, top]: [f32; 2]) {
    let Some(play) = sofa.play(who.place) else { return };
    let others = Comfort::default();
    let mut hold = Hold::new(who.device, if who.place == 0 { who.comfort } else { &others }, None, o.width, time, false);
    hold.scale = if play.waits() { 0.5 } else { 0.8 };
    let tall = 137.0 * hold.scale;
    let asked = |deed| asked(play.seat, deed, who.device, who.plain);
    let ticked = play.ticked().map_or("", |(deed, _)| asked(deed).1[0]);
    let place = grip::Place { tall, middle: [middle, top + 36.0 + tall * 0.5], most: BROAD };
    grip::asks_at(o, play, play.now().map(asked), ticked, &hold, place);
}
