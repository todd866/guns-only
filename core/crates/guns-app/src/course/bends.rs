//! What comes next along a line, in words, and when to say it. Nobody writes these down: they are found in the line itself, so
//! that any road can be a course.
//!
//! A co-driver says how sharp a bend is, which way it goes, and what about it is not to be seen from here: that it is long, that
//! it closes up, that there is a crest before it. He says it early enough to be used, and no earlier than it can be kept in mind.

use super::Line;
use guns_core::math::sq;
use guns_core::units::to_deg;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sharp {
    Easy,
    Plain,
    Tight,
    Hairpin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Bend { right: bool, sharp: Sharp, long: bool, tightens: bool },
    /// The road falls away behind it, and a car at speed is light there.
    Crest,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub what: What,
    /// Metres along the line where it begins and ends.
    pub from: f64,
    pub to: f64,
    /// The least radius in it, metres.
    pub radius: f64,
}

/// Bends wider than this are only the road.
const STRAIGHT: f64 = 170.0;
/// Radians that it has to turn altogether to be worth a word.
const WORTH: f64 = 0.24;
/// Metres either way over which a bend is measured.
const OVER: f64 = 10.0;

impl Note {
    pub fn words(&self) -> String {
        let What::Bend { right, sharp, long, tightens } = self.what else { return "CREST".into() };
        let how = match sharp {
            Sharp::Easy => "EASY ",
            Sharp::Plain => "",
            Sharp::Tight => "TIGHT ",
            Sharp::Hairpin => "HAIRPIN ",
        };
        let more = if tightens { ", TIGHTENS" } else if long && sharp != Sharp::Hairpin { ", LONG" } else { "" };
        format!("{how}{}{more}", if right { "RIGHT" } else { "LEFT" })
    }
    /// How fast it can be gone round by whoever can pull so many m/s2 sideways.
    pub fn speed(&self, pull: f64) -> f64 {
        if self.what == What::Crest { f64::MAX } else { (pull * self.radius).sqrt() }
    }
}

impl core::fmt::Display for Note {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        write!(f, "{:>5.0} m  {:<22} radius {:>4.0} m, {:.0} m long", self.from, self.words(), self.radius, self.to - self.from)
    }
}

/// How sharply it turns there, one over metres, to the right.
pub fn bent(line: &Line, along: f64) -> f64 {
    let (a, b) = ((along - OVER).max(0.0), (along + OVER).min(line.length() - 0.01));
    line.turns(a, b) / (b - a).max(1.0)
}

/// Everything worth a word, in order.
pub fn of(line: &Line) -> Vec<Note> {
    const PIECE: f64 = 2.0;
    let count = (line.length() / PIECE) as usize;
    let bends: Vec<f64> = (0..count).map(|k| bent(line, k as f64 * PIECE)).collect();
    let mut notes = Vec::new();
    let mut k = 0;
    while k < count {
        let hand = bends[k].signum();
        if bends[k].abs() < 1.0 / STRAIGHT {
            k += 1;
            continue;
        }
        // On to where it is straight, or goes the other way. A short easing in the middle is the same bend.
        let mut end = k + 1;
        for (n, bend) in bends.iter().enumerate().skip(k + 1) {
            if bend * hand > 1.0 / STRAIGHT {
                end = n + 1;
            } else if n - end > 7 || bend * hand < -1.0 / STRAIGHT {
                break;
            }
        }
        let part = &bends[k..end];
        let turned = part.iter().map(|b| b * hand * PIECE).sum::<f64>();
        let most = |p: &[f64]| p.iter().map(|b| b * hand).fold(0.0, f64::max);
        let radius = 1.0 / most(part);
        let long = part.len() as f64 * PIECE;
        if turned > WORTH {
            let sharp = if radius < 26.0 && turned > 1.75 { Sharp::Hairpin } else if radius < 42.0 { Sharp::Tight } else if radius < 85.0 { Sharp::Plain } else { Sharp::Easy };
            // It goes on for a good while, and then closes up.
            let tightens = long > 50.0 && sharp > Sharp::Easy && most(&part[..part.len() * 2 / 5]) < 0.55 * most(part);
            notes.push(Note { what: What::Bend { right: hand > 0.0, sharp, long: long > 110.0, tightens }, from: k as f64 * PIECE, to: end as f64 * PIECE, radius });
        }
        k = end;
    }
    notes.extend(crests(line));
    notes.sort_by(|a, b| a.from.total_cmp(&b.from));
    notes
}

/// Where the road bends down so much that somebody at 25 m/s loses a third of his weight.
fn crests(line: &Line) -> Vec<Note> {
    const HALF: f64 = 12.0;
    let falls = |m: f64| (2.0 * line.height(m) - line.height(m - HALF) - line.height(m + HALF)) / sq(HALF);
    let mut out: Vec<Note> = Vec::new();
    let mut m = 2.0 * HALF;
    while m < line.length() - 2.0 * HALF {
        if falls(m) > 3.3 / sq(25.0) {
            let top = (0..12).map(|k| m + 2.0 * f64::from(k)).max_by(|a, b| falls(*a).total_cmp(&falls(*b))).unwrap_or(m);
            out.push(Note { what: What::Crest, from: top, to: top + 6.0, radius: 1.0 / falls(top) });
            m = top + 40.0;
        }
        m += 2.0;
    }
    out
}

/// How somebody goes along it.
#[derive(Clone, Copy, Debug)]
pub struct Going {
    /// What he can pull sideways and how hard he can slow down, m/s2: a careful guess, so that it is early rather than late.
    pub sideways: f64,
    pub slows: f64,
    /// Seconds to read it and move a foot.
    pub reads: f64,
}

impl Going {
    /// Metres before a note at which it has to be there for somebody at this speed.
    pub fn early(&self, note: &Note, speed: f64) -> f64 {
        speed * self.reads + ((sq(speed) - sq(note.speed(self.sideways))) / (2.0 * self.slows)).max(0.0)
    }
    /// The speed that all of the road ahead lets him have here, if he slows down as late as he can.
    pub fn fastest(&self, line: &Line, along: f64, speed: f64) -> f64 {
        let far = 20.0 + sq(speed) / (2.0 * self.slows);
        let mut fast = f64::MAX;
        let mut m = 0.0;
        while m < far && along + m < line.length() {
            let round = 1.0 / bent(line, along + m).abs().max(1e-4);
            fast = fast.min((self.sideways * round + 2.0 * self.slows * m).sqrt());
            m += 4.0;
        }
        fast
    }
}

/// Which notes are up. One goes up early enough for the speed he has, and stays until he is through it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caller {
    /// The first that he has not come through, and how many from there on have been said.
    pub first: usize,
    pub said: usize,
}

impl Caller {
    /// Once for each tick or picture. True when there is something new.
    pub fn follow(&mut self, notes: &[Note], going: &Going, along: f64, speed: f64) -> bool {
        // Put back, he hears it again.
        while self.first > 0 && notes[self.first - 1].to > along + 1.0 {
            self.first -= 1;
            self.said = 0;
        }
        while self.first < notes.len() && notes[self.first].to < along {
            self.first += 1;
            self.said = self.said.saturating_sub(1);
        }
        let was = self.said;
        // Never more than two that he has yet to come to, besides the one that he is in, unless he is about to need it.
        while let Some(next) = notes.get(self.first + self.said) {
            let up = &notes[self.first..self.first + self.said];
            let far = next.from - along;
            let waits = up.iter().filter(|n| n.from > along).count();
            // One that follows close on another is said with it.
            let close = up.last().is_some_and(|n| next.from - n.to < 30.0);
            let early = going.early(next, speed.max(8.0));
            if far > if waits >= 2 { early } else { early + if close { 25.0 } else { 0.4 * speed } } {
                break;
            }
            self.said += 1;
        }
        self.said > was
    }
    /// Those that are up now.
    pub fn up<'a>(&self, notes: &'a [Note]) -> &'a [Note] {
        &notes[self.first.min(notes.len())..(self.first + self.said).min(notes.len())]
    }
}

/// Degrees that a note turns, for whoever reads a list of them.
pub fn degrees(line: &Line, note: &Note) -> f64 {
    let parts = ((note.to - note.from) / 2.0) as usize;
    to_deg((0..parts).map(|k| bent(line, note.from + 2.0 * k as f64) * 2.0).sum())
}

#[cfg(test)]
mod tests {
    use super::super::lay::STEP;
    use super::*;
    use guns_core::math::sin_cos;

    /// Straight for so long, then round by so many radians with this radius; and straight again at the end.
    fn road(parts: &[(f64, f64, f64)]) -> Line {
        let (mut at, mut way, mut points) = ([0.0, 0.0], 0.0, vec![[0.0, 0.0]]);
        let bends = parts.iter().flat_map(|(straight, turn, radius)| [(*straight, 0.0), (turn.abs() * radius, turn.signum() / radius)]);
        for (long, bend) in bends.chain([(80.0, 0.0)]) {
            for _ in 0..(long / STEP) as usize {
                way += 0.5 * bend * STEP;
                let (s, c) = sin_cos(way);
                at = [at[0] + STEP * s, at[1] + STEP * c];
                way += 0.5 * bend * STEP;
                points.push(at);
            }
        }
        Line { heights: vec![0.0; points.len()], wide: vec![7.0; points.len()], points }
    }
    fn words(line: &Line) -> Vec<String> {
        of(line).iter().map(Note::words).collect()
    }

    #[test]
    fn bends_are_called_what_they_are() {
        let line = road(&[(100.0, 0.9, 120.0), (100.0, -1.2, 60.0), (100.0, 1.5, 32.0), (100.0, -2.9, 16.0), (120.0, 0.12, 100.0)]);
        assert_eq!(words(&line), ["EASY RIGHT", "LEFT", "TIGHT RIGHT", "HAIRPIN LEFT"]);
    }

    #[test]
    fn one_that_closes_up_is_said_to() {
        let line = road(&[(100.0, 0.5, 110.0), (0.0, 1.2, 35.0), (100.0, 2.2, 75.0)]);
        assert_eq!(words(&line), ["TIGHT RIGHT, TIGHTENS", "RIGHT, LONG"]);
    }

    #[test]
    fn a_crest_is_where_the_road_falls_away() {
        let mut line = road(&[(300.0, 0.0, 1.0)]);
        line.heights = line.points.iter().map(|p| if p[1] < 200.0 { 0.06 * p[1] } else { 12.0 - 0.06 * (p[1] - 200.0) }).collect();
        let notes = of(&line);
        assert!(notes.len() == 1 && (notes[0].from - 200.0).abs() < 8.0 && notes[0].what == What::Crest, "{notes:?}");
    }

    /// At any speed each of them is there before anything has to be done about it, and never too many at once.
    #[test]
    fn it_is_said_in_time() {
        let line = road(&[(100.0, 0.9, 120.0), (60.0, -1.2, 60.0), (10.0, 1.5, 32.0), (200.0, -2.9, 16.0)]);
        let notes = of(&line);
        let going = Going { sideways: 5.0, slows: 4.0, reads: 1.5 };
        for speed in [8.0, 20.0, 35.0] {
            let (mut caller, mut along) = (Caller::default(), 0.0);
            while along < line.length() {
                caller.follow(&notes, &going, along, speed);
                for n in &notes[caller.first + caller.said..] {
                    assert!(n.from - along > going.early(n, speed) - 1.0, "{speed}: {n} at {along}");
                }
                assert!(caller.up(&notes).len() <= 4);
                along += speed / 60.0;
            }
            assert_eq!(caller.first, notes.len());
        }
    }
}
