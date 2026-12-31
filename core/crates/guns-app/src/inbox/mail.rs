//! Reads a day: `[id]`, headings, a blank line and what it says, then the next.

use crate::foot::day::{self, Step};
use crate::radio::programme::{self, Set, Station};

/// What has to have happened, or not, for a message to come.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    pub not: bool,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub word: String,
    /// Empty when nothing comes of it.
    pub mark: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    pub about: Vec<String>,
    pub body: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mail {
    /// The line it begins on.
    pub line: usize,
    pub id: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    /// Minutes after midnight.
    pub at: u32,
    pub needs: Vec<Need>,
    /// Marks for having opened it.
    pub gives: Vec<String>,
    /// The name in the record of something to fly.
    pub flight: Option<String>,
    pub must: bool,
    pub replies: Vec<Reply>,
    /// Questions it says something about. The player is never told.
    pub about: Vec<String>,
    pub body: String,
    pub attachments: Vec<Attachment>,
}

impl Mail {
    /// `words` are in small letters.
    pub fn says(&self, words: &str) -> bool {
        let has = |text: &str| text.to_ascii_lowercase().contains(words);
        [&self.from, &self.to, &self.subject, &self.body].into_iter().any(|t| has(t)) || self.attachments.iter().any(|a| has(&a.name) || has(&a.body))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub number: u32,
    /// From door to door, if it says so: see foot/day.rs.
    pub steps: Vec<Step>,
    /// What the front page says of it: a day of the week and an hour.
    pub when: String,
    /// What is flown instead when the week comes round again: the second time, the third, and so on.
    pub later: Vec<String>,
    pub mail: Vec<Mail>,
}

/// Something wrong with a file, and the line it is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub line: usize,
    pub what: String,
}

fn is_plain(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `[id]` or `[id/attachment]`, alone on its line. Anything else in brackets is only words.
pub fn heading(line: &str) -> Option<(&str, Option<&str>)> {
    let name = line.strip_prefix('[')?.trim_end().strip_suffix(']')?;
    let (id, part) = name.split_once('/').map_or((name, None), |(a, b)| (a, Some(b)));
    (is_plain(id) && part.is_none_or(is_plain)).then_some((id, part))
}

pub fn listed(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|w| !w.is_empty())
}

/// `trained`, or `opened:fridge` on this day, or `deleted:3/fridge` on another, or `heard:station/bulletin`.
fn mark(word: &str, day: u32) -> Option<String> {
    let Some((verb, of)) = word.split_once(':') else { return is_plain(word).then(|| word.into()) };
    let (on, id) = of.split_once('/').unwrap_or(("", of));
    if verb == "heard" {
        return (is_plain(on) && is_plain(id)).then(|| word.into());
    }
    let on = if on.is_empty() { day } else { on.parse().ok()? };
    (["opened", "answered", "deleted"].contains(&verb) && is_plain(id)).then(|| format!("{verb}:{on}/{id}"))
}

/// Marks that have to be there, with `not` before those that must not.
pub fn needs(value: &str, day: u32) -> Option<Vec<Need>> {
    let one = |word: &str| {
        let (not, word) = word.strip_prefix("not ").map_or((false, word), |w| (true, w.trim()));
        Some(Need { not, what: mark(word, day)? })
    };
    listed(value).map(one).collect()
}

fn read_heading(m: &mut Mail, day: u32, key: &str, value: &str) -> Result<(), String> {
    let bad = || Err(format!("cannot read this {key}: \"{value}\""));
    match key {
        "from" => m.from = value.into(),
        "to" => m.to = value.into(),
        "subject" => m.subject = value.into(),
        "about" => m.about = listed(value).map(Into::into).collect(),
        "at" => match value.split_once(':').map(|(h, s)| (h.parse(), s.parse())) {
            Some((Ok(h @ 0..24), Ok(s @ 0..60))) => m.at = h * 60 + s,
            _ => {
                m.at = 0;
                return bad();
            }
        },
        "must" if value == "yes" => m.must = true,
        "needs" => match needs(value, day) {
            Some(all) => m.needs = all,
            None => return bad(),
        },
        "gives" => {
            for word in listed(value) {
                match word.strip_prefix("flight ").map(str::trim) {
                    Some(to) if is_plain(to) && m.flight.is_none() => m.flight = Some(to.into()),
                    None if is_plain(word) => m.gives.push(word.into()),
                    _ => return bad(),
                }
            }
        }
        "replies" => {
            for choice in value.split(';') {
                let (word, mark) = choice.split_once('>').unwrap_or((choice, ""));
                let (word, mark) = (word.trim(), mark.trim());
                if word.is_empty() || !mark.is_empty() && !is_plain(mark) {
                    return bad();
                }
                m.replies.push(Reply { word: word.into(), mark: mark.into() });
            }
        }
        _ => return Err(format!("there is no such heading: \"{key}: {value}\"")),
    }
    Ok(())
}

/// One day's file. `before` is how many lines came before it, in a pack.
pub fn day(number: u32, text: &str, before: usize) -> Result<Day, Vec<Fault>> {
    let mut out = Day { number, ..Default::default() };
    let mut faults = Vec::new();
    // Between a heading and the blank line under it, and whether that is an attachment's.
    let (mut above, mut inside) = (false, false);
    for (i, line) in text.lines().enumerate() {
        let i = i + 1 + before;
        let mut wrong = |what: String| faults.push(Fault { line: i, what });
        if let Some((id, part)) = heading(line) {
            (above, inside) = (true, part.is_some());
            match (part, out.mail.iter().position(|m| m.id == id)) {
                (None, None) => out.mail.push(Mail { line: i, id: id.into(), at: u32::MAX, ..Default::default() }),
                (Some(part), Some(at)) if at + 1 == out.mail.len() && out.mail[at].attachments.iter().all(|a| a.id != part) => {
                    out.mail[at].attachments.push(Attachment { id: part.into(), name: part.into(), ..Default::default() });
                }
                (None, _) => wrong(format!("there are two messages called {id}")),
                _ => wrong(format!("an attachment goes under its own message, once: {id}")),
            }
            continue;
        }
        let Some(m) = out.mail.last_mut() else {
            match line.split_once(':').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("steps", v)) if out.steps.is_empty() => match day::read(v) {
                    Ok(steps) => out.steps = steps,
                    Err(why) => wrong(why),
                },
                Some(("when", v)) => out.when = v.into(),
                Some(("later", v)) => out.later = listed(v).map(Into::into).collect(),
                _ if line.trim().is_empty() => {}
                _ => wrong("a day begins with its when, steps and later, if it has any, and then [a name] for its first message".into()),
            }
            continue;
        };
        if above && line.trim().is_empty() {
            above = false;
        } else if above {
            let (key, value) = line.split_once(':').unwrap_or((line, ""));
            let (key, value) = (key.trim(), value.trim());
            let read = match (inside, m.attachments.last_mut()) {
                (true, Some(a)) => match key {
                    "name" => { a.name = value.into(); Ok(()) }
                    "about" => { a.about = listed(value).map(Into::into).collect(); Ok(()) }
                    _ => Err(format!("an attachment has a name and an about, and no {key}")),
                },
                _ => read_heading(m, number, key, value),
            };
            read.unwrap_or_else(wrong);
        } else {
            let body = if inside { m.attachments.last_mut().map_or(&mut m.body, |a| &mut a.body) } else { &mut m.body };
            body.push_str(line.trim_end());
            body.push('\n');
        }
    }
    for m in &mut out.mail {
        for text in core::iter::once(&mut m.body).chain(m.attachments.iter_mut().map(|a| &mut a.body)) {
            *text = text.trim_matches('\n').into();
        }
        for (what, missing) in [("from", m.from.is_empty()), ("to", m.to.is_empty()), ("subject", m.subject.is_empty()), ("at", m.at == u32::MAX)] {
            if missing {
                faults.push(Fault { line: m.line, what: format!("{} does not say {what}", m.id) });
            }
        }
    }
    if faults.is_empty() { Ok(out) } else { Err(faults) }
}

/// Everything somebody wrote for a campaign.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
    /// It is what the game comes with, and says so.
    pub sample: bool,
    pub days: Vec<Day>,
    pub stations: Vec<Station>,
    pub props: Vec<crate::props::Prop>,
}

/// Many files in one, each under a line like `== day 14`, `== radio harbor`, `== tv office` or `== props town`.
pub fn pack(text: &str) -> Result<Pack, Vec<Fault>> {
    let (mut out, mut faults) = (Pack::default(), Vec::new());
    let mut part: Option<(&str, usize, String)> = None;
    let mut close = |out: &mut Pack, part: Option<(&str, usize, String)>| {
        let Some((name, before, text)) = part else { return };
        let (kind, id) = name.split_once(' ').unwrap_or((name, ""));
        let set = if kind == "tv" { Set::Tv } else { Set::Radio };
        let read = match (kind, id.parse()) {
            ("day", Ok(number)) => self::day(number, &text, before).map(|d| out.days.push(d)),
            ("props", _) if is_plain(id) => crate::props::read::props(&text, before).and_then(|mut new| match new.iter().find(|n| out.props.iter().any(|p| p.id == n.id)) {
                Some(n) => Err(vec![Fault { line: n.line, what: format!("there is something called {} in another file", n.id) }]),
                None => { out.props.append(&mut new); Ok(()) }
            }),
            ("radio" | "tv", _) if is_plain(id) => programme::station(set, id, &text, before).map(|s| out.stations.push(s)),
            _ => Err(vec![Fault { line: before, what: format!("there is nothing called \"{name}\"") }]),
        };
        faults.extend(read.err().unwrap_or_default());
    };
    for (i, line) in text.lines().enumerate() {
        if line == "== sample" {
            out.sample = true;
        } else if let Some(name) = line.strip_prefix("== ") {
            close(&mut out, part.replace((name.trim(), i + 1, String::new())));
        } else if let Some((_, _, text)) = &mut part {
            text.push_str(line);
            text.push('\n');
        }
    }
    close(&mut out, part);
    out.days.sort_by_key(|d| d.number);
    if faults.is_empty() { Ok(out) } else { Err(faults) }
}

/// The files `day-014.txt`, `radio-harbor.txt` and so on of a folder as one pack. Nothing when there are none.
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(path: &std::path::Path) -> Option<String> {
    let mut found: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(path)
        .ok()?
        .filter_map(|e| {
            let path = e.ok()?.path();
            let (kind, id) = path.file_name()?.to_str()?.strip_suffix(".txt")?.split_once('-')?;
            let name = match kind {
                "day" => format!("day {}", id.parse::<u32>().ok()?),
                "radio" | "tv" | "props" => format!("{kind} {id}"),
                _ => return None,
            };
            Some((name, path))
        })
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    let text: Vec<String> = found.iter().filter_map(|(n, p)| Some(format!("== {n}\n{}\n", std::fs::read_to_string(p).ok()?))).collect();
    (!text.is_empty()).then(|| text.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "[a]\nfrom: One\nto: Two\nsubject: RE: a thing\nat: 06:05\nneeds: kept, not opened:3/b, deleted:b\ngives: flight alaska-low, seen\nmust: yes\nreplies: Yes > said-yes; No >\nabout: why\n\nFirst.\n\n[not a name]\nLast: line.\n\n[a/sheet]\nname: SHEET 1\n\nPage.\n";

    #[test]
    fn a_message_is_read() {
        let d = day(7, GOOD, 0).expect("it is sound");
        let m = &d.mail[0];
        assert_eq!((m.subject.as_str(), m.at, m.must), ("RE: a thing", 365, true));
        assert_eq!(m.body, "First.\n\n[not a name]\nLast: line.");
        let needs: Vec<_> = m.needs.iter().map(|n| (n.not, n.what.as_str())).collect();
        assert_eq!(needs, [(false, "kept"), (true, "opened:3/b"), (false, "deleted:7/b")]);
        assert_eq!((m.flight.as_deref(), &m.gives[..]), (Some("alaska-low"), &["seen".to_string()][..]));
        assert_eq!((m.replies[0].mark.as_str(), m.replies[1].word.as_str(), m.replies[1].mark.as_str()), ("said-yes", "No", ""));
        assert_eq!((m.attachments[0].name.as_str(), m.attachments[0].body.as_str()), ("SHEET 1", "Page."));
    }

    #[test]
    fn what_is_wrong_is_said_with_its_line() {
        let lines = |text: &str| day(1, text, 0).expect_err("it is wrong").iter().map(|f| f.line).collect::<Vec<_>>();
        assert_eq!(lines("hello\n"), [1]);
        assert_eq!(lines(&GOOD.replace("06:05", "26:05")), [5]);
        assert_eq!(lines(&GOOD.replace("must: yes", "must: maybe")), [8]);
        assert_eq!(lines(&GOOD.replace("Yes >", "Yes > two words")), [9]);
        assert_eq!(lines(&GOOD.replace("to: Two", "too: Two")), [1, 3].into_iter().rev().collect::<Vec<_>>());
        assert_eq!(lines(&GOOD.replace("[a/sheet]", "[b/sheet]"))[0], 17);
        let packed = pack(&format!("== day 1\n{GOOD}== day 2\n{}", GOOD.replace("06:05", "x"))).expect_err("the second is wrong");
        assert_eq!(packed[0].line, 1 + GOOD.lines().count() + 1 + 5);
    }
}
