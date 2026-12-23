//! A hand that somebody works with buttons, and what it turns out to have said.
//!
//! Nobody is told what a button means. A tap puts up a finger; a press takes a fist with its thumb down to the bottom,
//! slowly, and quick taps pump it at the top. The first is the wheels and the second is "I must land at once", and which of
//! them it was is what the hand really did.

use super::signs::{Held, Sign, signer};
use guns_core::DT;
use guns_core::frame::Signs;
use guns_core::math::{PI, approach, ramp, sin};

/// What is held down now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// One finger more. Held, a fist.
    pub finger: bool,
    /// The hand on its side, which makes it five more.
    pub side: bool,
    /// A fist with its thumb down.
    pub thumb: bool,
    /// A flat hand: held, it bends at the wrist, and tapped, it bites.
    pub flat: bool,
    pub ear: bool,
    pub drink: bool,
    pub push: bool,
    pub nod: bool,
    /// Not a sign: show me that again.
    pub again: bool,
}

impl Keys {
    fn list(&self) -> [(bool, Kind); 7] {
        [
            (self.finger, Kind::Fingers),
            (self.side, Kind::Fingers),
            (self.thumb, Kind::Thumb),
            (self.flat, Kind::Flat),
            (self.ear, Kind::Ear),
            (self.drink, Kind::Drink),
            (self.push, Kind::Push),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fingers,
    Thumb,
    Flat,
    Ear,
    Drink,
    Push,
}

/// What a hand has just finished saying.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Made {
    Sign(Sign),
    Nod,
}

/// A hand with nothing pressed for this long goes down, out of sight.
const DONE: f64 = 0.75;
/// How long a finger is held before it is a fist instead.
const FIST: f64 = 0.45;
/// Longer than this and a flat hand bends; shorter and it bites.
const BENDS: f64 = 0.35;
const NODS: f64 = 0.7;
/// Presses that begin closer together than this are pumping, seconds.
const PUMPS: f64 = 0.6;

#[derive(Clone, Debug, Default)]
pub struct Hand {
    kind: Option<Kind>,
    /// How far up from the lap, 0..1.
    up: f64,
    fingers: u8,
    side: bool,
    /// How far down the fist or the jaw is, and how far the wrist is bent, 0..1.
    down: f64,
    dip: f64,
    before: Keys,
    presses: u32,
    /// Two presses came close together.
    fast: bool,
    since: f64,
    held: f64,
    longest: f64,
    idle: f64,
    nodding: Option<f64>,
    shown: Option<Held>,
    turn: f64,
}

impl Hand {
    pub fn is_up(&self) -> bool {
        self.kind.is_some()
    }

    /// One tick. Usually nothing has been said.
    pub fn step(&mut self, keys: &Keys) -> [Option<Made>; 2] {
        self.turn += DT;
        let (now, was) = (keys.list(), self.before.list());
        let mut said = [None; 2];
        for (i, ((on, kind), (before, _))) in now.into_iter().zip(was).enumerate() {
            if !on || before {
                continue;
            }
            if self.kind.is_some_and(|k| k != kind) {
                said[0] = self.finish();
            }
            if self.kind.is_none() {
                *self = Hand { kind: Some(kind), up: self.up, nodding: self.nodding, turn: self.turn, ..Default::default() };
            }
            self.presses += 1;
            self.fast |= self.presses > 1 && self.since < PUMPS;
            self.since = 0.0;
            self.held = 0.0;
            match (kind, i) {
                (Kind::Fingers, 0) => self.fingers = (self.fingers + 1) % if self.side { 5 } else { 6 },
                (Kind::Fingers, _) => {
                    self.side = !self.side;
                    self.fingers = if self.presses == 1 { 1 } else { self.fingers.min(if self.side { 4 } else { 5 }) };
                }
                _ => {}
            }
        }
        self.since += DT;
        let any = now.iter().any(|(on, _)| *on);
        if any {
            (self.held, self.idle) = (self.held + DT, 0.0);
            self.longest = self.longest.max(self.held);
            if keys.finger && self.held > FIST {
                (self.fingers, self.side) = (0, false);
            }
        } else {
            self.idle += DT;
        }
        let speed = if self.kind == Some(Kind::Thumb) { [1.5, 4.5] } else { [5.0, 6.0] };
        self.down = approach(self.down, f64::from(u8::from(any)), speed[usize::from(!any)] * DT);
        let bends = any && self.kind == Some(Kind::Flat) && self.held > BENDS;
        self.dip = approach(self.dip, f64::from(u8::from(bends)), 2.2 * DT);
        if self.kind.is_some() && self.idle > DONE {
            said[0] = self.finish();
        }
        if keys.nod && !self.before.nod {
            said[0] = said[0].or(self.finish());
            self.nod();
            said[1] = Some(Made::Nod);
        }
        self.nodding = self.nodding.map(|t| t + DT).filter(|t| *t < NODS);
        self.up = approach(self.up, f64::from(u8::from(self.kind.is_some())), 4.5 * DT);
        if self.kind.is_some() {
            self.shown = Some(self.looks());
        }
        self.before = *keys;
        said
    }

    /// The hand is out of sight.
    pub fn is_away(&self) -> bool {
        self.up <= 0.0
    }

    pub fn nod(&mut self) {
        self.nodding = Some(0.0);
    }

    /// The hand goes down, and that is what it said.
    fn finish(&mut self) -> Option<Made> {
        let sign = match self.kind.take()? {
            Kind::Fingers => Sign::Digit(self.fingers + if self.side { 5 } else { 0 }),
            // Down twice and slowly is still down.
            Kind::Thumb if self.fast => Sign::LandNow,
            Kind::Thumb => Sign::Gear,
            Kind::Flat if self.longest > BENDS + 0.1 => Sign::Flaps,
            Kind::Flat => Sign::SpeedBrake,
            Kind::Ear => Sign::Radio,
            Kind::Drink => Sign::Fuel,
            Kind::Push => Sign::Away,
        };
        Some(Made::Sign(sign))
    }

    fn looks(&self) -> Held {
        match self.kind {
            Some(Kind::Thumb) => Held::Thumb(self.down),
            Some(Kind::Flat) if self.dip > 0.03 => Held::Flat(self.dip),
            Some(Kind::Flat) => Held::Mouth(1.0 - self.down),
            Some(Kind::Ear) => Held::Tap(0.5 + 0.5 * sin(self.turn * 2.2 * 2.0 * PI)),
            Some(Kind::Drink) => Held::Drink(ramp(self.held, 0.0, 0.4) * self.down),
            Some(Kind::Push) => Held::Push(self.down),
            _ => Held::Fingers(self.fingers, self.side),
        }
    }

    /// How he looks to somebody over there: right and up from ahead, radians.
    pub fn pose(&self, to: [f64; 2]) -> Signs {
        let nod = self.nodding.map_or(0.0, |t| sin(t / NODS * PI));
        signer(self.shown.unwrap_or(Held::Fist), self.up, to, nod)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Press = (f64, f64, fn(&mut Keys));
    /// Buttons, each with when it goes down and for how long, and everything that was said.
    fn says(presses: &[Press]) -> Vec<Made> {
        let mut hand = Hand::default();
        let mut out = Vec::new();
        for i in 0..120 * 8 {
            let t = f64::from(i) * DT;
            let mut keys = Keys::default();
            presses.iter().filter(|(at, long, _)| (*at..at + long).contains(&t)).for_each(|(_, _, press)| press(&mut keys));
            out.extend(hand.step(&keys).into_iter().flatten());
        }
        assert!(!hand.is_up() && hand.up == 0.0);
        out
    }

    #[test]
    fn six_thousand_three_hundred() {
        let (finger, side) = (|k: &mut Keys| k.finger = true, |k: &mut Keys| k.side = true);
        let said = says(&[(0.5, 0.1, side), (3.0, 0.1, finger), (3.3, 0.1, finger), (3.6, 0.1, finger), (5.5, 0.1, |k| k.nod = true)]);
        assert_eq!(said, [Made::Sign(Sign::Digit(6)), Made::Sign(Sign::Digit(3)), Made::Nod]);
        // Nought is a fist, and nine is four on their side.
        let four = [(0.5, 0.1), (0.8, 0.1), (1.1, 0.1), (1.4, 0.1)].map(|(t, l)| (t, l, finger as fn(&mut Keys)));
        assert_eq!(says(&[&four[..], &[(1.7, 0.1, side)]].concat()), [Made::Sign(Sign::Digit(9))]);
        assert_eq!(says(&[(0.5, 0.8, finger)]), [Made::Sign(Sign::Digit(0))]);
    }

    /// The trap that is in the book itself.
    #[test]
    fn the_same_fist_is_two_things() {
        let thumb = |k: &mut Keys| k.thumb = true;
        assert_eq!(says(&[(0.5, 0.9, thumb)]), [Made::Sign(Sign::Gear)]);
        assert_eq!(says(&[(0.5, 0.12, thumb), (0.75, 0.12, thumb), (1.0, 0.12, thumb)]), [Made::Sign(Sign::LandNow)]);
        // Somebody who wants to make sure, and does it once more.
        assert_eq!(says(&[(0.5, 0.7, thumb), (1.6, 0.7, thumb)]), [Made::Sign(Sign::Gear)]);
    }

    #[test]
    fn a_flat_hand_bends_or_bites() {
        let flat = |k: &mut Keys| k.flat = true;
        assert_eq!(says(&[(0.5, 0.9, flat)]), [Made::Sign(Sign::Flaps)]);
        assert_eq!(says(&[(0.5, 0.15, flat), (0.9, 0.15, flat)]), [Made::Sign(Sign::SpeedBrake)]);
    }
}
