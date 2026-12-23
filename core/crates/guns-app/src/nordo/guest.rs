//! Somebody by script, and the game itself when it is one of the two: it has a hand and buttons like anybody.

use super::hand::Keys;
use super::signs::Sign;
use super::talk::{Role, Said, Talk, Turn};
use guns_core::DT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manner {
    /// Makes each sign as the book has it, and reads it as it was.
    Clear,
    /// Wants the wheels down and is in a hurry, so his fist pumps. Does everything else well.
    Hurried,
    /// Takes the likeliest wrong thing for what he sees.
    Slips,
    /// Asks for it again, once each time, and then gets it right.
    Unsure,
    Asleep,
}

#[derive(Clone, Debug)]
pub struct Guest {
    role: Role,
    manner: Manner,
    /// What he means to say, in the order that he comes to say it.
    wants: Vec<Said>,
    step: Option<(usize, u32, bool)>,
    t: f64,
}

/// A press: when, for how long, and of what.
type Press = (f64, f64, fn(&mut Keys));

fn finger(k: &mut Keys) {
    k.finger = true;
}

/// The buttons that make it, beginning at `t`, and when that is done.
fn presses(said: Said, hurried: bool, out: &mut Vec<Press>, mut t: f64) -> f64 {
    let mut figure = |n: u8, mut t: f64| {
        let many = if n > 5 { n - 5 } else { n };
        if n == 0 {
            out.push((t, 0.7, finger));
            return t + 1.9;
        }
        for _ in 0..many {
            out.push((t, 0.10, finger));
            t += 0.30;
        }
        if n > 5 {
            out.push((t, 0.10, |k| k.side = true));
        }
        // Long enough to be read, and then out of sight.
        t + 1.35
    };
    match said {
        Said::Number(a, b) => {
            t = figure(a, t);
            figure(b, t) - 0.3
        }
        Said::Sign(sign) => {
            let list: &[Press] = match sign {
                Sign::Gear if hurried => &[(0.0, 0.14, |k| k.thumb = true), (0.30, 0.14, |k| k.thumb = true), (0.60, 0.14, |k| k.thumb = true), (0.9, 0.5, |k| k.thumb = true)],
                Sign::Gear => &[(0.0, 1.0, |k| k.thumb = true)],
                Sign::LandNow => &[(0.0, 0.14, |k| k.thumb = true), (0.28, 0.14, |k| k.thumb = true), (0.56, 0.14, |k| k.thumb = true), (0.84, 0.14, |k| k.thumb = true), (1.12, 0.14, |k| k.thumb = true)],
                Sign::Flaps => &[(0.0, 1.1, |k| k.flat = true)],
                Sign::SpeedBrake => &[(0.0, 0.2, |k| k.flat = true), (0.5, 0.2, |k| k.flat = true), (1.0, 0.2, |k| k.flat = true)],
                Sign::Fuel => &[(0.0, 1.0, |k| k.drink = true)],
                Sign::Away => &[(0.0, 0.3, |k| k.push = true), (0.6, 0.3, |k| k.push = true)],
                _ => &[(0.0, 1.0, |k| k.ear = true)],
            };
            out.extend(list.iter().map(|(at, long, key)| (t + at, *long, *key)));
            t + list.last().map_or(0.0, |l| l.0 + l.1) + 1.4
        }
    }
}

impl Guest {
    pub fn new(role: Role, manner: Manner, wants: &[Said]) -> Guest {
        Guest { role, manner, wants: wants.to_vec(), step: None, t: 0.0 }
    }

    /// What he holds down for the next tick.
    pub fn keys(&mut self, talk: &Talk) -> Keys {
        let mut keys = Keys::default();
        if self.manner == Manner::Asleep {
            return keys;
        }
        let signing = matches!(talk.turn, Turn::Signs(_));
        let now = (talk.step, talk.times_again(), signing);
        if self.step != Some(now) {
            (self.step, self.t) = (Some(now), 0.0);
        }
        self.t += DT;
        let mine = talk.signer() == self.role;
        match &talk.turn {
            Turn::Signs(_) if mine => {
                let nth = (0..talk.step).filter(|s| super::talk::ORDER[*s].0 == self.role).count();
                let Some(said) = self.wants.get(nth) else { return keys };
                let mut list = Vec::new();
                let end = presses(*said, self.manner == Manner::Hurried, &mut list, 0.9);
                list.push((end, 0.12, |k| k.nod = true));
                list.iter().filter(|(at, long, _)| (*at..at + long).contains(&self.t)).for_each(|(_, _, press)| press(&mut keys));
            }
            Turn::Reads(options) if !mine && (1.8..1.92).contains(&self.t) => {
                let Some(said) = talk.said() else { return keys };
                let took = if self.manner == Manner::Slips { Talk::slip(said) } else { said };
                if self.manner == Manner::Unsure && talk.times_again() == 0 {
                    keys.again = true;
                    return keys;
                }
                match options.iter().position(|o| *o == took) {
                    Some(0) => keys.finger = true,
                    Some(1) => keys.thumb = true,
                    Some(2) => keys.side = true,
                    _ => keys.flat = true,
                }
            }
            _ => {}
        }
        keys
    }
}
