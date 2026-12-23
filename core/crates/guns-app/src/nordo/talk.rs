//! A conversation with no words. One makes a sign and nods; the other says to himself what it was, and nods back. Nobody
//! finds out until the end whether they talked about the same thing.
//!
//! Nothing on the screen is a secret. What somebody wants to say is his own business, the hand is the first that anybody
//! sees of it, and of the answer it is only seen that there was one.

use super::hand::{Hand, Keys, Made};
use super::signs::Sign;
use guns_core::{DT, Rng};
use guns_flight::trainer::data::FULL_LB;

/// Something said, or taken to be said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Two figures, one after the other.
    Number(u8, u8),
    Sign(Sign),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    /// What he needs: the two fists are here.
    Need,
    /// Thousands and hundreds of pounds.
    Fuel,
    Runway,
    /// Something they then both do at once.
    Together,
}

/// 0 has no radio, and 1 has one and leads.
pub type Role = usize;

/// Who says something, about what, in the order that it comes.
pub const ORDER: [(Role, About); 4] = [(0, About::Need), (0, About::Fuel), (1, About::Runway), (1, About::Together)];

#[derive(Clone, Debug, PartialEq)]
pub enum Turn {
    /// He has the hand. What he has said so far, if it is anything yet.
    Signs(Option<Said>),
    /// The other one has these to choose from.
    Reads([Said; 4]),
    /// He has nodded. A moment to look at him, or at what they do.
    Nodded(f64),
    /// All said, and now they fly home. It waits here for [`Talk::read_back`].
    Flies,
    /// It is all gone through again: which line, and for how long.
    ReadBack(usize, f64),
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub by: Role,
    pub about: About,
    pub said: Said,
    pub took: Said,
    /// How often he had to do it again.
    pub again: u32,
    /// What was pressed to make it, and for how many ticks, so that the hand can be seen again.
    made: Vec<(Keys, u32)>,
}

impl Line {
    /// How long the hand takes over it, seconds.
    fn long(&self) -> f64 {
        self.made.iter().map(|(_, n)| f64::from(*n)).sum::<f64>() * DT
    }
    pub fn is_right(&self) -> bool {
        self.said == self.took
    }
}

#[derive(Clone, Debug)]
pub struct Talk {
    pub hands: [Hand; 2],
    /// The one whose hand is seen again.
    replay: Hand,
    made: Vec<(Keys, u32)>,
    pub step: usize,
    pub turn: Turn,
    pub lines: Vec<Line>,
    said: Option<Said>,
    again: u32,
    before: [Keys; 2],
    rng: Rng,
    pub time: f64,
    /// Seconds since anybody did anything.
    pub idle: f64,
}

/// How long a nod is looked at, and what they do together.
const LOOK: f64 = 1.5;
const TOGETHER: f64 = 4.0;
/// In the read-back: before the hand comes up, between what was said and what was taken, and after that.
const SETTLE: f64 = 0.5;
const BEAT: f64 = 1.1;
const REST: f64 = 2.2;

impl Talk {
    pub fn new(seed: u64) -> Talk {
        Talk { hands: Default::default(), replay: Hand::default(), made: Vec::new(), step: 0, turn: Turn::Signs(None), lines: Vec::new(), said: None, again: 0, before: Default::default(), rng: Rng::stream(seed, "nordo", 0), time: 0.0, idle: 0.0 }
    }

    /// Who is signing now, or was last.
    pub fn signer(&self) -> Role {
        ORDER[self.step.min(ORDER.len() - 1)].0
    }
    pub fn about(&self) -> About {
        ORDER[self.step.min(ORDER.len() - 1)].1
    }
    /// Whose turn it is, and so who is looked at.
    pub fn looked_at(&self) -> Role {
        match self.turn {
            Turn::Signs(_) => self.signer(),
            Turn::ReadBack(k, _) => self.lines[k].by,
            _ => 1 - self.signer(),
        }
    }
    /// They are doing something at once, and it is seen from outside: what each of them thinks it is.
    pub fn both(&self) -> Option<[Said; 2]> {
        let line = self.lines.last().filter(|l| l.about == About::Together && matches!(self.turn, Turn::Nodded(_) | Turn::Over))?;
        Some(if line.by == 0 { [line.said, line.took] } else { [line.took, line.said] })
    }

    /// One tick, with what each of them holds down.
    pub fn step(&mut self, keys: &[Keys; 2]) {
        self.time += DT;
        self.idle = if *keys == self.before { self.idle + DT } else { 0.0 };
        let signer = self.signer();
        let signing = matches!(self.turn, Turn::Signs(_));
        let mut made = [None; 2];
        for (who, hand) in self.hands.iter_mut().enumerate() {
            let on = if signing && who == signer { keys[who] } else { Keys::default() };
            let said = hand.step(&on);
            if signing && who == signer && (on != Keys::default() || !self.made.is_empty()) {
                match self.made.last_mut().filter(|(keys, _)| *keys == on) {
                    // Somebody who stops to think is not watched thinking twice.
                    Some((keys, n)) if *keys == Keys::default() && *n > 150 => {}
                    Some((_, n)) => *n += 1,
                    None => self.made.push((on, 1)),
                }
            }
            if who == signer {
                made = said;
            }
        }
        match self.turn.clone() {
            Turn::Signs(_) => {
                for made in made.into_iter().flatten() {
                    match (made, self.said) {
                        // The last two figures are the ones that count.
                        (Made::Sign(Sign::Digit(n)), Some(Said::Number(a, b))) => self.said = Some(if b == NONE { Said::Number(a, n) } else { Said::Number(n, NONE) }),
                        (Made::Sign(Sign::Digit(n)), _) => self.said = Some(Said::Number(n, NONE)),
                        (Made::Sign(sign), _) => self.said = Some(Said::Sign(sign)),
                        (Made::Nod, None) => {}
                        (Made::Nod, Some(said)) => {
                            let said = if let Said::Number(a, NONE) = said { Said::Number(a, 0) } else { said };
                            self.said = Some(said);
                            self.turn = Turn::Reads(self.options(said));
                        }
                    }
                }
                if let Turn::Signs(so_far) = &mut self.turn {
                    *so_far = self.said;
                }
            }
            Turn::Reads(options) => {
                let (now, was) = (&keys[1 - signer], &self.before[1 - signer]);
                let pressed = [(now.finger, was.finger), (now.thumb, was.thumb), (now.side, was.side), (now.flat, was.flat)].iter().position(|(now, was)| *now && !*was);
                if now.again && !was.again {
                    self.again += 1;
                    (self.turn, self.said) = (Turn::Signs(None), None);
                    self.made.clear();
                } else if let (Some(i), Some(said)) = (pressed, self.said) {
                    self.lines.push(Line { by: signer, about: self.about(), said, took: options[i], again: self.again, made: std::mem::take(&mut self.made) });
                    self.hands[1 - signer].nod();
                    self.turn = Turn::Nodded(0.0);
                }
            }
            Turn::Nodded(t) => {
                let long = if self.about() == About::Together { TOGETHER } else { LOOK };
                self.turn = Turn::Nodded(t + DT);
                if t > long {
                    self.step += 1;
                    (self.said, self.again) = (None, 0);
                    self.turn = if self.step < ORDER.len() { Turn::Signs(None) } else { Turn::Flies };
                }
            }
            Turn::ReadBack(k, t) => {
                let line = &self.lines[k];
                // The same buttons make the same hand.
                let (mut left, mut keys) = (((t - SETTLE) / DT).round(), Keys::default());
                for (held, n) in &line.made {
                    if left < 0.0 {
                        break;
                    }
                    keys = if left < f64::from(*n) { *held } else { Keys::default() };
                    left -= f64::from(*n);
                }
                let end = Talk::beats(line)[2];
                self.replay.step(&keys);
                self.turn = Turn::ReadBack(k, t + DT);
                if t > end {
                    self.replay = Hand::default();
                    self.turn = if k + 1 < self.lines.len() { Turn::ReadBack(k + 1, 0.0) } else { Turn::Over };
                }
            }
            Turn::Flies | Turn::Over => {}
        }
        self.before = *keys;
    }

    /// They are down. What was it all about?
    pub fn read_back(&mut self) {
        if self.turn == Turn::Flies {
            self.turn = Turn::ReadBack(0, 0.0);
        }
    }

    /// When what was said is written, when what it was taken for is, and when the next line comes, seconds from its beginning.
    pub fn beats(line: &Line) -> [f64; 3] {
        // It is written while the hand says it.
        let hand = SETTLE + line.long();
        [SETTLE + 0.4, hand + BEAT * 0.5, hand + BEAT * 0.5 + REST]
    }
    /// The hand to be drawn for each of them.
    pub fn hand(&self, who: Role) -> &Hand {
        match self.turn {
            Turn::ReadBack(k, _) if self.lines[k].by == who => &self.replay,
            _ => &self.hands[who],
        }
    }

    /// What it was, and three things that it could be taken for, in no order.
    fn options(&mut self, said: Said) -> [Said; 4] {
        let mut four = mistakes(said, self.about());
        for i in (1..4).rev() {
            four.swap(i, self.rng.below(i as u32 + 1) as usize);
        }
        four
    }

    /// What somebody who misread it would most easily take it for.
    pub fn slip(said: Said, about: About) -> Said {
        mistakes(said, about)[1]
    }
    pub fn said(&self) -> Option<Said> {
        self.said
    }
    pub fn times_again(&self) -> u32 {
        self.again
    }
}

/// The second figure has not come yet.
const NONE: u8 = 255;

/// Whether a pilot could believe it: a runway that there can be, and no more fuel than the jet holds.
pub fn could_be(said: Said, about: About) -> bool {
    match (said, about) {
        (Said::Number(a, b), About::Runway) => (1..=36).contains(&(a * 10 + b)),
        (Said::Number(a, b), About::Fuel) => a * 10 + b > 0 && f64::from(a) * 1_000.0 + f64::from(b) * 100.0 <= FULL_LB,
        _ => true,
    }
}

/// What it was, and then what it is most easily taken for, the likeliest first.
fn mistakes(said: Said, about: About) -> [Said; 4] {
    match said {
        Said::Number(a, b) => {
            // The wrong way round, a hand on its side that was not seen to be, or a finger more or less.
            let turned = |n: u8| if n > 5 { n - 5 } else if n > 0 && n < 5 { n + 5 } else { 5 - n };
            let (more, less) = (|n: u8| (n + 1).min(9), |n: u8| n.saturating_sub(1));
            let near = [(b, a), (a, turned(b)), (a, less(b)), (less(a), b), (a, more(b)), (more(a), b), (turned(a), b)];
            // For something nobody could have meant there may be too few of those: then whatever is nearest.
            let mut rest: Vec<(u8, u8)> = (0..100).map(|n| (n / 10, n % 10)).collect();
            rest.sort_by_key(|(x, y)| (x * 10 + y).abs_diff(a * 10 + b));
            let mut four = [said; 4];
            let mut n = 1;
            for one in near.into_iter().chain(rest).map(|(a, b)| Said::Number(a, b)) {
                if n < 4 && could_be(one, about) && !four[..n].contains(&one) {
                    four[n] = one;
                    n += 1;
                }
            }
            four
        }
        Said::Sign(sign) => {
            let others = match sign {
                Sign::Gear => [Sign::LandNow, Sign::Flaps, Sign::SpeedBrake],
                Sign::LandNow => [Sign::Gear, Sign::SpeedBrake, Sign::Flaps],
                Sign::Flaps => [Sign::SpeedBrake, Sign::Gear, Sign::LandNow],
                Sign::SpeedBrake => [Sign::Flaps, Sign::LandNow, Sign::Gear],
                Sign::Radio => [Sign::Deaf, Sign::Fuel, Sign::Broken],
                Sign::Fuel => [Sign::Radio, Sign::Gear, Sign::Broken],
                Sign::Away => [Sign::Digit(5), Sign::Flaps, Sign::Broken],
                _ => [Sign::Gear, Sign::Flaps, Sign::Fuel],
            };
            [said, Said::Sign(others[0]), Said::Sign(others[1]), Said::Sign(others[2])]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_always_four_things_it_could_be() {
        let numbers = (0..10).flat_map(|a| (0..10).map(move |b| Said::Number(a, b)));
        for said in numbers.chain(Sign::ALL.map(Said::Sign)) {
            for about in [About::Need, About::Fuel, About::Runway] {
                let four = mistakes(said, about);
                assert_eq!(four[0], said);
                assert!((1..4).all(|i| !four[..i].contains(&four[i])), "{four:?}");
                // Whatever he made of it himself, nobody is offered a runway or a load of fuel that there cannot be.
                assert!(four[1..].iter().all(|s| could_be(*s, about)), "{about:?} {four:?}");
            }
        }
        let n = Said::Number;
        assert_eq!(mistakes(n(1, 8), About::Runway), [n(1, 8), n(1, 3), n(1, 7), n(0, 8)]);
        assert_eq!(mistakes(n(2, 6), About::Fuel), [n(2, 6), n(2, 1), n(2, 5), n(1, 6)]);
        assert_eq!(Talk::slip(n(2, 3), About::Fuel), n(3, 2));
        assert_eq!(Talk::slip(Said::Sign(Sign::Gear), About::Need), Said::Sign(Sign::LandNow));
        assert!(!could_be(n(3, 9), About::Fuel) && !could_be(n(3, 7), About::Runway) && !could_be(n(0, 0), About::Runway));
    }
}
