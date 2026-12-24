//! Reads what a station says: `[id]`, headings, a blank line, and then lines with a speaker, and gaps. See `docs/game/radio.md`.

use crate::inbox::mail::{Fault, Need, heading, listed, needs};

/// What it comes out of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Set {
    /// In a truck.
    #[default]
    Radio,
    /// In a room.
    Tv,
}

/// As much of what is said as is written on the screen at a time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub who: String,
    pub words: String,
    /// Seconds from the beginning of the bulletin.
    pub from: f64,
    pub until: f64,
    /// Which line of the bulletin it is part of, from 1: a recording of that line is called `station-bulletin-1`.
    pub line: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bulletin {
    pub line: usize,
    pub id: String,
    /// The first and the last day of the campaign that it is sent on.
    pub days: [u32; 2],
    pub needs: Vec<Need>,
    pub gives: Vec<String>,
    pub about: Vec<String>,
    pub said: Vec<Said>,
}

impl Bulletin {
    /// Seconds.
    pub fn long(&self) -> f64 {
        self.said.last().map_or(0.0, |s| s.until)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Station {
    pub set: Set,
    pub id: String,
    pub name: String,
    pub bulletins: Vec<Bulletin>,
}

/// Letters that are on the screen together, and how many of them somebody reads aloud in a second.
const MOST: usize = 56;
const PACE: f64 = 15.0;
/// Seconds of a gap that does not say how long it is.
const GAP: f64 = 1.5;

/// `1-3`, `2-` or `5`.
pub fn days(value: &str) -> Option<[u32; 2]> {
    let (from, to) = value.split_once('-').unwrap_or((value, value));
    let from = from.trim().parse().ok()?;
    let to = if to.trim().is_empty() { u32::MAX } else { to.trim().parse().ok()? };
    (from <= to).then_some([from, to])
}

/// In parts of a length to read: short sentences together, and long ones in parts that are about as long as each other.
fn parts(words: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for sentence in words.split_inclusive(". ").flat_map(|s| s.split_inclusive("? ")).map(str::trim) {
        if let Some(last) = out.last_mut().filter(|l| l.len() + 1 + sentence.len() <= MOST) {
            *last += " ";
            *last += sentence;
            continue;
        }
        let share = sentence.len().div_ceil(sentence.len().div_ceil(MOST).max(1));
        let mut now = String::new();
        for word in sentence.split_ascii_whitespace() {
            let full = now.len() + word.len() / 2 >= share || now.len() + 1 + word.len() > MOST;
            if !now.is_empty() && full {
                out.push(std::mem::take(&mut now));
            }
            if !now.is_empty() {
                now.push(' ');
            }
            now += word;
        }
        out.push(now);
    }
    out
}

/// One station's file. `before` is how many lines came before it, in a pack.
pub fn station(set: Set, id: &str, text: &str, before: usize) -> Result<Station, Vec<Fault>> {
    let mut out = Station { set, id: id.into(), ..Default::default() };
    let mut faults = Vec::new();
    let (mut above, mut clock, mut lines) = (true, 0.0, 0);
    for (i, line) in text.lines().map(str::trim).enumerate() {
        let i = i + 1 + before;
        let mut wrong = |what: String| faults.push(Fault { line: i, what });
        if let Some((name, None)) = heading(line) {
            if out.bulletins.iter().any(|b| b.id == name) {
                wrong(format!("there are two bulletins called {name}"));
            }
            out.bulletins.push(Bulletin { line: i, id: name.into(), days: [0, u32::MAX], ..Default::default() });
            (above, clock, lines) = (true, 0.0, 0);
            continue;
        }
        let Some(b) = out.bulletins.last_mut() else {
            match line.split_once(':') {
                Some(("name", name)) => out.name = name.trim().into(),
                _ if line.is_empty() => {}
                _ => wrong("a station has a name, and then its bulletins".into()),
            }
            continue;
        };
        if line.is_empty() {
            above = false;
        } else if above {
            let (key, value) = line.split_once(':').map_or((line, ""), |(k, v)| (k, v.trim()));
            let read = match key {
                "days" => days(value).map(|d| b.days = d),
                "needs" => needs(value, 0).map(|n| b.needs = n),
                "gives" | "about" => {
                    *(if key == "gives" { &mut b.gives } else { &mut b.about }) = listed(value).map(Into::into).collect();
                    Some(())
                }
                _ => None,
            };
            if read.is_none() {
                wrong(format!("cannot read this: \"{line}\""));
            }
        } else if let Some(rest) = line.strip_prefix("...") {
            match rest.trim() {
                "" => clock += GAP,
                n => match n.parse::<f64>() {
                    Ok(n) if (0.0..=30.0).contains(&n) => clock += n,
                    _ => wrong("a gap is ... and seconds, 30 at most".into()),
                },
            }
        } else {
            let said = line.split_once(": ").filter(|(who, _)| !who.is_empty() && who.chars().all(|c| c.is_ascii_uppercase() || c == ' '));
            let (who, words) = match (said, b.said.last()) {
                (Some((who, words)), _) => (who.to_string(), words),
                (None, Some(last)) => (last.who.clone(), line),
                _ => {
                    wrong("nobody says this: it begins with a NAME and a colon".into());
                    continue;
                }
            };
            lines += 1;
            for words in parts(words) {
                let until = clock + 0.7 + words.len() as f64 / PACE;
                b.said.push(Said { who: who.clone(), words, from: clock, until, line: lines });
                clock = until;
            }
        }
    }
    if out.name.is_empty() {
        faults.push(Fault { line: before + 1, what: format!("the station {id} has no name") });
    }
    faults.extend(out.bulletins.iter().filter(|b| b.said.is_empty()).map(|b| Fault { line: b.line, what: format!("{} says nothing", b.id) }));
    if faults.is_empty() { Ok(out) } else { Err(faults) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "name: SOME RADIO\n\n[one]\ndays: 2-4\nneeds: kept, not heard:other/two\ngives: told\nabout: why, how\n\nDEE: It is ten past four: a fine day, with some cloud in the west and more of it to come tonight.\n... 3\nAnd that is all.\nA MAN: Good.\n";

    #[test]
    fn a_station_is_read() {
        let s = station(Set::Radio, "some", GOOD, 0).expect("it is sound");
        let b = &s.bulletins[0];
        assert_eq!((s.name.as_str(), b.days, b.gives.len(), b.about.len()), ("SOME RADIO", [2, 4], 1, 2));
        assert_eq!((b.needs[1].not, b.needs[1].what.as_str()), (true, "heard:other/two"));
        let who: Vec<_> = b.said.iter().map(|s| (s.who.as_str(), s.line)).collect();
        assert_eq!(who, [("DEE", 1), ("DEE", 1), ("DEE", 2), ("A MAN", 3)]);
        assert!(b.said.iter().all(|s| s.words.len() <= MOST && s.until - s.from > 0.9));
        assert!((b.said[2].from - b.said[1].until - 3.0).abs() < 1e-9 && b.long() > 9.0);
        assert_eq!(days("5"), Some([5, 5]));
        assert_eq!(days("5-3"), None);
    }

    #[test]
    fn what_is_wrong_is_said_with_its_line() {
        let lines = |text: &str| station(Set::Radio, "some", text, 10).expect_err("it is wrong").iter().map(|f| f.line - 10).collect::<Vec<_>>();
        assert_eq!(lines(&GOOD.replace("name: SOME RADIO", "")), [1]);
        assert_eq!(lines(&GOOD.replace("2-4", "four")), [4]);
        assert_eq!(lines(&GOOD.replace("needs: kept", "needs: ke pt")), [5]);
        assert_eq!(lines(&GOOD.replace("DEE: ", "")), [9, 11]);
        assert_eq!(lines(&GOOD.replace("... 3", "... long")), [10]);
        assert_eq!(lines(&format!("{GOOD}\n[one]\n\nDEE: Hm.\n")), [14]);
        assert_eq!(lines(&format!("{GOOD}\n[two]\ndays: 1\n")), [14]);
    }
}
