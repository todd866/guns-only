//! The two people, when the game is one of them. The loadmaster knows where everything is and says it; the pilot knows
//! nothing and does as he is told.

use super::body::{Body, NOSE, MAIN, Part};
use super::{Ask, Look, Word};
use guns_core::math::{atan2, cos, sin, sq};
use guns_core::units::to_deg;
use guns_core::DT;

/// Nearer than this to anything he says stop, metres: twenty-five feet, and a little because nothing stops at once.
const ENOUGH: f64 = 8.0;
/// He finds a cart that was not there last time when he looks at that wing and it is this near.
const FINDS: f64 = 11.4;
/// How far behind the wheels he aims.
const AIMS: f64 = 25.0;

/// What the loadmaster can see.
pub struct Seen<'a> {
    pub body: &'a Body,
    /// The main wheels from the mark, ahead and right, and the nose off to the right.
    pub off: ([f64; 2], f64),
    /// It has not been cleared to move.
    pub held: bool,
    /// How much room each wing and the tail have.
    pub room: [f64; 3],
    pub cart: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Caller {
    wait: f64,
    look: Option<(Look, f64)>,
    /// Seconds until he looks at a wing again.
    glance: f64,
    counted: u32,
    chats: u32,
    found: bool,
    said: bool,
}

/// The turn of the nose wheel that brings it onto its line, degrees, right of straight.
pub fn wanted(off: ([f64; 2], f64)) -> f64 {
    let ([_, right], nose) = off;
    let across = right * cos(nose) - AIMS * sin(nose);
    -to_deg(atan2(2.0 * across / sq(AIMS) * (NOSE - MAIN), 1.0))
}

/// So far off the line that there is nothing to be done but begin again.
pub fn is_lost(([_, right], nose): ([f64; 2], f64)) -> bool {
    right.abs() > 17.0 || nose.abs() > 1.0
}

impl Caller {
    pub fn step(&mut self, s: &Seen) -> Ask {
        self.wait -= DT;
        self.glance -= DT;
        if let Some((_, left)) = &mut self.look {
            *left -= DT;
        }
        self.look = self.look.filter(|l| l.1 > 0.0);
        let look = self.look.map_or(Look::Back, |l| l.0);
        let quiet = Ask { look, ..Default::default() };
        let say = |me: &mut Caller, word: Word, wait: f64| {
            me.wait = wait;
            Ask { look, say: Some(word), ..Default::default() }
        };
        let going = -s.body.speed;
        if s.held {
            if self.found && !self.said && self.wait <= 0.0 {
                self.said = true;
                return say(self, Word::Cart, 3.0);
            }
            return if self.found || self.counted > 5 || self.wait > 0.0 { quiet } else { say(self, Word::Straight, 1.5) };
        }
        let ahead = s.off.0[0];
        // He is ahead of the aircraft by as long as it takes to say it and to stop.
        let runs_on = 0.9 * going + sq(going) / 1.9;
        self.found |= s.cart && look == Look::Left && s.room[Part::Left as usize] < FINDS;
        if going > 0.1 && (self.found || s.room.iter().any(|r| *r < ENOUGH)) || ahead < runs_on || is_lost(s.off) {
            self.counted = 9;
            return say(self, Word::Stop, 1.6);
        }
        let left = (ahead - runs_on) / going.max(0.8) / 0.8;
        let next = 5 - self.counted.min(5);
        if next > 0 && left < f64::from(next) {
            self.counted += 1;
            self.look = None;
            return say(self, Word::Count(next), 0.3);
        }
        if s.cart && s.room[Part::Left as usize] < FINDS + 5.0 && look != Look::Left {
            // That was not there last time. He goes over to look, and does not take his eyes off it.
            (self.look, self.wait) = (Some((Look::Left, 20.0)), 2.2);
            return Ask { look: Look::Left, ..Default::default() };
        }
        if self.wait > 0.0 || self.counted > 0 {
            return quiet;
        }
        if going < 0.05 {
            // Nothing is getting nearer. After a while he says it again.
            return if self.wait < -6.0 { say(self, Word::Straight, 1.5) } else { quiet };
        }
        // He goes by what the wheel does and not by what he said, and says it again to somebody who turned it the other way.
        let (want, is) = (wanted(s.off).clamp(-32.0, 32.0), s.body.wheel);
        // The closer it is, the less is worth saying.
        let near = if ahead < 12.0 { 7.0 } else { 4.5 };
        let word = if want.abs() < near {
            (is.abs() > 4.0).then_some(Word::Straight)
        } else if want.abs() < near + 1.0 {
            None
        } else if is.abs() < 4.0 || is * want < 0.0 {
            Some(if want < 0.0 { Word::One } else { Word::Four })
        } else if want.abs() > is.abs() + 6.0 {
            Some(Word::More)
        } else if want.abs() < is.abs() - 6.0 {
            Some(Word::Less)
        } else {
            None
        };
        if let Some(word) = word {
            return say(self, word, 2.0);
        }
        if ahead > 14.0 && self.chats == 2 || look != Look::Back {
            (self.chats, self.wait) = (0, 2.3);
            return Ask { look, tell: true, ..Default::default() };
        }
        self.chats += 1;
        let tight = if s.room[Part::Left as usize] < s.room[Part::Right as usize] { Look::Left } else { Look::Right };
        if self.glance <= 0.0 && ahead > 14.0 && s.room[if tight == Look::Left { 0 } else { 2 }] < 26.0 {
            self.glance = 7.5;
            self.look = Some((tight, 2.6));
            self.wait = 2.4;
            return Ask { look: tight, ..Default::default() };
        }
        say(self, Word::Feet, 2.1)
    }
}
