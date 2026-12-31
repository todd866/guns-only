//! What the hands did, tick by tick. A game that goes by nothing else can be played again from it to the last bit, and that is
//! the ghost: there is no other record of where it was. core/lean/Ghost.lean proves it from exactly that.
//!
//! What goes on the tape has to be what the game was given. So hands are rounded first, to [`Held`], and the player's own car
//! gets the rounded ones too.

/// The hands for one tick: up to three levers, each in hundredths, and eight switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub levers: [i8; 3],
    pub switches: u8,
}

/// A lever from -1 to 1, to the nearest fiftieth: nobody feels less, and a thumb that is almost still is still.
pub fn round(lever: f64) -> i8 {
    ((lever.clamp(-1.0, 1.0) * 50.0).round() * 2.0) as i8
}
pub fn lever(held: i8) -> f64 {
    f64::from(held) / 100.0
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tape {
    runs: Vec<(Held, u16)>,
    ticks: u32,
    /// At each gate, and at the finish: by these it is known whether it still goes as it went.
    pub splits: Vec<u32>,
}

/// More pieces than this are not kept: ten minutes of restless hands.
const LONGEST: usize = 12_000;

impl Tape {
    pub fn push(&mut self, held: Held) {
        self.ticks += 1;
        match self.runs.last_mut() {
            Some((last, times)) if *last == held && *times < u16::MAX => *times += 1,
            _ => self.runs.push((held, 1)),
        }
    }
    pub fn ticks(&self) -> u32 {
        self.ticks
    }
    pub fn is_too_long(&self) -> bool {
        self.runs.len() > LONGEST
    }

    /// As one word, for the record that a player keeps. Each piece is how long, and what is not as it was.
    pub fn write(&self) -> String {
        let mut bytes = Vec::with_capacity(self.runs.len() * 3);
        number(self.splits.len() as u32, &mut bytes);
        let mut was = 0;
        for s in &self.splits {
            number(s - was, &mut bytes);
            was = *s;
        }
        let mut last = Held::default();
        for (held, times) in &self.runs {
            let changed = (0..3).filter(|i| held.levers[*i] != last.levers[*i]).fold(0u8, |a, i| a | 1 << i) | if held.switches != last.switches { 8 } else { 0 };
            // Most are short, and go in with it.
            let short = if *times < 16 { *times as u8 } else { 0 };
            bytes.push(changed | short << 4);
            if short == 0 {
                number((*times).into(), &mut bytes);
            }
            bytes.extend((0..3).filter(|i| changed & 1 << i != 0).map(|i| held.levers[i] as u8));
            if changed & 8 != 0 {
                bytes.push(held.switches);
            }
            last = *held;
        }
        bytes.chunks(3).flat_map(|c| {
            let n = c.iter().fold(0u32, |a, b| a << 8 | u32::from(*b)) << (8 * (3 - c.len()));
            (0..=c.len()).map(move |i| LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char)
        }).collect()
    }

    pub fn read(word: &str) -> Option<Tape> {
        let letters: Vec<u32> = word.bytes().map(|b| LETTERS.iter().position(|l| *l == b).map(|p| p as u32)).collect::<Option<_>>()?;
        let mut bytes = letters.chunks(4).flat_map(|c| {
            let n = c.iter().fold(0u32, |a, b| a << 6 | b) << (6 * (4 - c.len()));
            (0..c.len().saturating_sub(1)).map(move |i| (n >> (16 - 8 * i)) as u8)
        });
        let mut tape = Tape::default();
        let mut was = 0u32;
        for _ in 0..read_number(&mut bytes)?.min(1_000) {
            was = was.checked_add(read_number(&mut bytes)?)?;
            tape.splits.push(was);
        }
        let mut last = Held::default();
        while let Some(head) = bytes.next() {
            let times = if head >> 4 == 0 { u16::try_from(read_number(&mut bytes)?).ok().filter(|t| *t > 0)? } else { u16::from(head >> 4) };
            for (i, lever) in last.levers.iter_mut().enumerate() {
                if head & 1 << i != 0 {
                    *lever = (bytes.next()? as i8).clamp(-100, 100);
                }
            }
            if head & 8 != 0 {
                last.switches = bytes.next()?;
            }
            tape.runs.push((last, times));
            tape.ticks = tape.ticks.checked_add(times.into())?;
            if tape.is_too_long() {
                return None;
            }
        }
        Some(tape).filter(|t| t.ticks > 0)
    }
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Seven bits at a time, the low ones first.
fn number(mut n: u32, out: &mut Vec<u8>) {
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
fn read_number(bytes: &mut impl Iterator<Item = u8>) -> Option<u32> {
    let mut n = 0u32;
    for k in 0..5 {
        let b = bytes.next()?;
        n |= u32::from(b & 127) << (7 * k);
        if b < 128 {
            return Some(n);
        }
    }
    None
}

/// A tape that is being played.
#[derive(Clone, Debug, Default)]
pub struct Reel {
    pub tape: Tape,
    run: usize,
    done: u16,
}

impl Reel {
    pub fn new(tape: Tape) -> Reel {
        Reel { tape, run: 0, done: 0 }
    }
}

impl Iterator for Reel {
    type Item = Held;
    fn next(&mut self) -> Option<Held> {
        let (held, times) = *self.tape.runs.get(self.run)?;
        self.done += 1;
        if self.done >= times {
            (self.run, self.done) = (self.run + 1, 0);
        }
        Some(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> (Tape, Vec<Held>) {
        let mut tape = Tape { splits: vec![40, 700, 70_500], ..Default::default() };
        let (mut n, mut all) = (7u32, Vec::new());
        for k in 0..70_500u32 {
            if k % 11 == 0 && k < 600 {
                n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            }
            all.push(Held { levers: [round(f64::from(n >> 16 & 255) / 127.5 - 1.0), round(f64::from(n >> 24 & 3) - 1.0), 0], switches: (n >> 28 & 1) as u8 });
            tape.push(all[k as usize]);
        }
        (tape, all)
    }

    #[test]
    fn it_comes_back_as_it_went() {
        let (tape, all) = some();
        let word = tape.write();
        assert!(word.bytes().all(|b| b.is_ascii_graphic()) && word.len() < 1_200, "{}", word.len());
        let back = Tape::read(&word).unwrap();
        assert_eq!(back, tape);
        assert!(Reel::new(back).eq(all));
    }

    #[test]
    fn what_is_not_one_is_refused() {
        let word = some().0.write();
        assert!(["", "A", "!!", "____", "AAAA="].iter().all(|w| Tape::read(w).is_none()));
        // Cut short or spoiled anywhere it may be another tape, but it is never a panic.
        for k in 0..word.len() {
            let _ = Tape::read(&word[..k]);
            let _ = Tape::read(&word.replacen(&word[k..=k], "_", 1));
        }
    }

    #[test]
    fn hands_are_rounded_and_stay_so() {
        for k in -100..=100 {
            let once = lever(round(f64::from(k) / 100.0));
            assert!((once - f64::from(k) / 100.0).abs() < 0.0101 && lever(round(once)) == once);
        }
        assert_eq!((lever(round(3.0)), lever(round(-1.0))), (1.0, -1.0));
    }
}
