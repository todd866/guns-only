//! Reads a whole campaign's mail over, for whoever writes it. What each line of it is about is in `docs/game/inbox.md`.

use super::mail::{Day, Pack};
use super::office::{Did, Office, Room, too_long};
use super::{Inbox, Key};
use crate::glass::Glass;
use crate::foot::day;
use crate::menu::{Go, Presses};
use guns_render::overlay::Overlay;
use crate::radio::programme::{Set, Station};
use std::collections::{BTreeMap, BTreeSet};

/// Days of a campaign that may put a chore in front of the flight.
const CHORES: usize = 3;
/// Pieces that a question needs, and kinds of them.
const PIECES: usize = 3;
const KINDS: usize = 2;
/// The longest that anybody on the radio goes on for, seconds.
const LONGEST: f64 = 60.0;
/// Marks that one day's flights may hang on. Every mixture of them is tried.
const TANGLE: usize = 10;

type Held = (&'static str, [f32; 2], Option<[f32; 4]>);
/// What it is read on: two phones held both ways, a television and an old square screen. A name, points or pixels, and
/// for a phone what its edges need.
const SCREENS: [Held; 6] = [
    ("a phone held upright", [390.0, 844.0], Some([0.0, 47.0, 0.0, 34.0])),
    ("a phone on its side", [844.0, 390.0], Some([47.0, 0.0, 47.0, 21.0])),
    ("a small phone held upright", [375.0, 553.0], Some([0.0; 4])),
    ("a small phone on its side", [667.0, 331.0], Some([0.0; 4])),
    ("a television", [1920.0, 1080.0], None),
    ("a square screen", [1280.0, 960.0], None),
];

fn rooms() -> impl Iterator<Item = (&'static str, Room)> {
    SCREENS.into_iter().map(|(name, [w, h], edges)| (name, Room { glass: edges.map(|edges| Glass { tall: h, edges }), wide: w / h * 1080.0 }))
}

/// The questions of a list, one to a line with its name first and a tab after it. The first line is what the columns are.
pub fn questions(text: &str) -> Vec<(String, String)> {
    text.lines().skip(1).filter_map(|l| l.split_once('\t')).map(|(id, rest)| (id.trim().into(), rest.split('\t').next().unwrap_or("").trim().into())).collect()
}

/// Places outside the mail where somebody can find a piece of an answer.
const PLACES: [&str; 4] = ["radio", "tv", "board", "sight"];

/// One of those: the question, the kind of place, where, and what is there.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub question: String,
    pub kind: &'static str,
}

/// The pieces of a list, one to a line under a line of headings, with tabs between its four columns. What is wrong with it is
/// said with the line.
pub fn pieces(text: &str) -> Result<Vec<Piece>, Vec<String>> {
    let (mut out, mut wrong) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate().skip(1).filter(|(_, l)| !l.trim().is_empty()) {
        let columns: Vec<&str> = line.split('\t').map(str::trim).collect();
        let kind = columns.get(1).and_then(|k| PLACES.iter().find(|p| *p == k));
        match kind {
            _ if columns.len() != 4 || columns.iter().any(|c| c.is_empty()) => wrong.push(format!("pieces, line {}: it needs a question, a kind, where and what", i + 1)),
            None => wrong.push(format!("pieces, line {}: {} is none of {}", i + 1, columns[1], PLACES.join(", "))),
            Some(kind) => out.push(Piece { question: columns[0].into(), kind }),
        }
    }
    if wrong.is_empty() { Ok(out) } else { Err(wrong) }
}

/// What this day can give, round and round until nothing more comes of it. `first` is told the first day on which each bulletin can
/// be heard.
fn give(day: &Day, stations: &[Station], had: &mut BTreeSet<String>, first: &mut BTreeMap<String, u32>) {
    loop {
        let size = had.len();
        for m in day.mail.iter().filter(|m| m.needs.iter().all(|n| n.not || had.contains(&n.what))).collect::<Vec<_>>() {
            had.extend(m.gives.iter().cloned());
            had.extend(m.replies.iter().filter(|r| !r.mark.is_empty()).map(|r| r.mark.clone()));
            had.insert(format!("opened:{}/{}", day.number, m.id));
            if !m.replies.is_empty() {
                had.insert(format!("answered:{}/{}", day.number, m.id));
            }
            had.insert(format!("deleted:{}/{}", day.number, m.id));
        }
        for (s, b) in stations.iter().flat_map(|s| s.bulletins.iter().map(move |b| (s, b))) {
            if (b.days[0]..=b.days[1]).contains(&day.number) && b.needs.iter().all(|n| n.not || had.contains(&n.what)) {
                had.extend(b.gives.iter().cloned());
                had.insert(format!("heard:{}/{}", s.id, b.id));
                first.entry(format!("{}/{}", s.id, b.id)).or_insert(day.number);
            }
        }
        if had.len() == size {
            return;
        }
    }
}

/// Everything that is wrong with these days, in the order of the days, then with the questions. `beyond` is what there is outside the mail.
pub fn check(pack: &Pack, questions: Option<&[(String, String)]>, beyond: &[Piece]) -> Vec<String> {
    let days = &pack.days;
    let mut first = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut had: BTreeSet<String> = BTreeSet::new();
    let mut chores = Vec::new();
    let mut pieces: Vec<(&str, &str)> = Vec::new();
    // A programme says for itself what it is about, so a list of those is only for as long as there are none.
    let written = |kind: &str| pack.stations.iter().any(|s| of_set(s.set) == kind);
    let (twice, beyond): (Vec<&Piece>, Vec<&Piece>) = beyond.iter().partition(|p| written(p.kind));
    pieces.extend(beyond.iter().map(|p| (p.question.as_str(), p.kind)));
    wrong.extend(twice.iter().map(|p| format!("pieces: {} has a line for the {}, which is counted from its programmes", p.question, p.kind)));
    let inbox = Inbox { days: days.to_vec(), ..Default::default() };
    if days.is_empty() {
        wrong.push("there are no days".into());
    }
    for (d, day) in days.iter().enumerate() {
        let mut say = |what: String| wrong.push(format!("day {}: {what}", day.number));
        if d > 0 && days[d - 1].number == day.number {
            say("there are two of it".into());
        }
        let before = had.clone();
        give(day, &pack.stations, &mut had, &mut first);
        for (i, m) in day.mail.iter().enumerate() {
            for need in &m.needs {
                if !had.contains(&need.what) {
                    say(format!("{} needs {}, and nothing before it gives that", m.id, need.what));
                } else if need.not && !before.contains(&need.what) {
                    say(format!("{} would vanish while the player has the list open, when {} comes", m.id, need.what));
                }
            }
            if let Some(to) = m.flight.as_deref().filter(|to| Go::read(to).is_none()) {
                say(format!("{} gives a flight called {to}, and there is none", m.id));
            }
            let parts = || m.attachments.iter().map(|a| (&a.name, &a.body, &a.about));
            let all = [&m.from, &m.to, &m.subject, &m.body].into_iter().chain(m.replies.iter().map(|r| &r.word)).chain(parts().flat_map(|(n, b, _)| [n, b]));
            undrawn(all).into_iter().for_each(|c| say(format!("{} has letters the game cannot draw: {c}", m.id)));
            for (screen, room) in rooms() {
                let key: Key = (d, i);
                if let Some(which) = too_long(&inbox, key, &room) {
                    say(format!("{which} is too long for {screen}"));
                }
            }
            if m.must && (!m.about.is_empty() || parts().any(|(_, _, about)| !about.is_empty())) {
                say(format!("{} has to be seen, and is a piece of {}", m.id, m.about.iter().chain(parts().flat_map(|p| p.2)).cloned().collect::<Vec<_>>().join(", ")));
            }
            pieces.extend(m.about.iter().map(|q| (q.as_str(), "mail")));
            pieces.extend(m.attachments.iter().flat_map(|a| &a.about).map(|q| (q.as_str(), "attachment")));
        }
        day::faults(day.number, &day.steps).into_iter().for_each(&mut say);
        day.later.iter().filter(|to| Go::read(to).is_none_or(|g| g == Go::Day)).for_each(|to| say(format!("there is no flight called {to}")));
        for step in 0..day.steps.len() {
            if let Err(why) = way_out(day, step) {
                say(format!("step {}: {why}", step + 1));
            }
        }
        match day.mail.iter().filter(|m| m.must).count() {
            0 => {}
            1 => chores.push(day.number.to_string()),
            _ => say("there is more than one chore before the flight".into()),
        }
        if let Some(why) = grounded(day, &before) {
            say(why);
        }
    }
    for s in &pack.stations {
        let mut say = |what: String| wrong.push(format!("{} {}: {what}", of_set(s.set), s.id));
        undrawn([&s.name]).into_iter().for_each(|c| say(format!("its name has letters the game cannot draw: {c}")));
        for b in &s.bulletins {
            if !first.contains_key(&format!("{}/{}", s.id, b.id)) {
                match b.needs.iter().find(|n| !n.not && !had.contains(&n.what)) {
                    Some(n) => say(format!("{} needs {}, and nothing gives that", b.id, n.what)),
                    None => say(format!("{} is never sent: no day is one of its days once it has what it needs", b.id)),
                }
            }
            b.needs.iter().filter(|n| n.not && !had.contains(&n.what)).for_each(|n| say(format!("{} is for somebody without {}, and nothing gives that", b.id, n.what)));
            if b.long() > LONGEST {
                say(format!("{} goes on for {:.0} seconds, and {LONGEST:.0} is the most", b.id, b.long()));
            }
            undrawn(b.said.iter().map(|s| &s.words)).into_iter().for_each(|c| say(format!("{} has letters the game cannot draw: {c}", b.id)));
            pieces.extend(b.about.iter().map(|q| (q.as_str(), of_set(s.set))));
        }
    }
    for p in &pack.props {
        let mut say = |what: String| wrong.push(format!("props: {what}"));
        p.needs.iter().filter(|n| !had.contains(&n.what)).for_each(|n| say(format!("{} needs {}, and nothing gives that", p.id, n.what)));
        if days.iter().all(|d| !(p.days[0]..=p.days[1]).contains(&d.number)) {
            say(format!("{} is never there: no file has one of its days", p.id));
        }
    }
    if chores.len() > CHORES {
        wrong.push(format!("{} days have a chore before the flight, and {CHORES} may: {}", chores.len(), chores.join(", ")));
    }
    if let Some(questions) = questions {
        for (id, question) in questions {
            let of: Vec<&str> = pieces.iter().filter(|(q, _)| q == id).map(|(_, kind)| *kind).collect();
            let kinds = of.iter().collect::<BTreeSet<_>>().len();
            if of.len() < PIECES || kinds < KINDS {
                wrong.push(format!("{id} ({question}) has {} of {PIECES} pieces, of {kinds} of {KINDS} kinds", of.len()));
            }
        }
        for q in pieces.iter().map(|(q, _)| *q).collect::<BTreeSet<_>>() {
            if questions.iter().all(|(id, _)| id != q) {
                wrong.push(format!("something is about {q}, which is not in the list of questions"));
            }
        }
    }
    wrong
}

/// The most presses from any step of a day to its flight.
const PRESSES: usize = 2;

/// Tries both ways out of a step, as the game does: straight to the flight, and the end of the day.
fn way_out(day: &Day, step: usize) -> Result<(), String> {
    let after = Day { number: day.number + 1, ..day.clone() };
    let mut inbox = Inbox { days: vec![day.clone(), after], ..Default::default() };
    inbox.sit_down();
    inbox.step = Some(step);
    let mut last = inbox.clone();
    if !last.end_the_day() || last.step.is_some() {
        return Err("the day cannot be ended".into());
    }
    let room = Room { glass: None, wide: 1_920.0 };
    let (mut office, mut did) = Office::straight(&mut inbox);
    let mut presses = 1;
    while !matches!(did, Did::Fly(_)) {
        if presses == PRESSES || did == Did::Nothing {
            return Err(format!("the flight is more than {PRESSES} presses away"));
        }
        did = office.obey(&mut inbox, Presses { choose: true, ..Default::default() }, None, &room);
        presses += 1;
    }
    Ok(())
}

fn of_set(set: Set) -> &'static str {
    if set == Set::Tv { "tv" } else { "radio" }
}

/// The letters of these that the game has no lines for, if there are any.
fn undrawn<'a>(texts: impl IntoIterator<Item = &'a String>) -> Option<String> {
    let all: BTreeSet<char> = texts.into_iter().flat_map(|t| t.replace(super::FLIGHT, "").chars().collect::<Vec<_>>()).filter(|c| !c.is_whitespace() && !Overlay::draws(*c)).collect();
    (!all.is_empty()).then(|| all.into_iter().collect())
}

/// What is wrong with the list of events: a line of headings, then for each its day, its name, what is true, and the channels that show
/// it, with tabs between. A channel is `mail:14/fridge`, `mail:14/van/log`, `radio:harbor/morning`, `tv:office/news`, or
/// `sight:20/mast-2` and `board:20/the hall` with the day it is first there. What is seen is one of the props, by its name.
pub fn timeline(pack: &Pack, text: &str) -> Vec<String> {
    let (mut had, mut first) = (BTreeSet::new(), BTreeMap::new());
    pack.days.iter().for_each(|d| give(d, &pack.stations, &mut had, &mut first));
    // The first day on which this channel says anything, or why it never does.
    let speaks = |channel: &str| -> Result<u32, String> {
        let (kind, what) = channel.split_once(':').ok_or_else(|| format!("cannot read the channel \"{channel}\""))?;
        let (place, id) = what.split_once('/').ok_or_else(|| format!("cannot read the channel \"{channel}\""))?;
        let missing = || format!("there is no {channel}");
        match kind {
            "mail" => {
                let day = pack.days.iter().find(|d| place.parse() == Ok(d.number)).ok_or_else(missing)?;
                let (id, part) = id.split_once('/').map_or((id, None), |(a, b)| (a, Some(b)));
                let mail = day.mail.iter().find(|m| m.id == id).ok_or_else(missing)?;
                part.is_none_or(|p| mail.attachments.iter().any(|a| a.id == p)).then_some(day.number).ok_or_else(missing)
            }
            "radio" | "tv" => {
                pack.stations.iter().find(|s| s.id == place && of_set(s.set) == kind).and_then(|s| s.bulletins.iter().find(|b| b.id == id)).ok_or_else(missing)?;
                first.get(what).copied().ok_or_else(|| format!("{channel} is never sent"))
            }
            "sight" | "board" => {
                let day: u32 = place.parse().map_err(|_| format!("{channel} does not begin with the day it is there from"))?;
                pack.days.iter().any(|d| d.number == day).then_some(day).ok_or_else(|| format!("{channel} is there from day {day}, and no file has that day"))?;
                if kind == "sight" {
                    let prop = pack.props.iter().find(|p| p.id == id).ok_or_else(|| format!("{channel}: nothing in a props file is called {id}"))?;
                    if !(prop.days[0]..=prop.days[1]).contains(&day) {
                        return Err(format!("{channel}: {id} is not there on day {day}"));
                    }
                }
                Ok(day)
            }
            _ => Err(format!("{channel} is none of mail, radio, tv, sight and board")),
        }
    };
    let (mut wrong, mut names) = (Vec::new(), BTreeSet::new());
    for (i, line) in text.lines().enumerate().skip(1).filter(|(_, l)| !l.trim().is_empty()) {
        let columns: Vec<&str> = line.split('\t').map(str::trim).collect();
        let mut say = |what: String| wrong.push(format!("timeline, line {}: {what}", i + 1));
        let (Some(Ok(day)), Some(event)) = (columns.first().map(|d| d.parse::<u32>()), columns.get(1).filter(|_| columns.len() >= 3)) else {
            say("it needs a day, a name, what is true, and channels".into());
            continue;
        };
        if !names.insert(*event) {
            say(format!("there are two events called {event}"));
        }
        let channels: Vec<&str> = columns.get(3).map_or("", |c| c).split(',').map(str::trim).filter(|c| !c.is_empty() && *c != "-").collect();
        if channels.is_empty() {
            say(format!("{event} is shown nowhere"));
        }
        for channel in channels {
            match speaks(channel) {
                Ok(on) if on < day => say(format!("{channel} speaks of {event} on day {on}, and it happens on day {day}")),
                Ok(_) => {}
                Err(why) => say(why),
            }
        }
    }
    wrong
}

/// Why there may be nothing to fly on this day. Every mixture of what may have been done before it is tried, even one that
/// nobody could reach, so a day that passes is safe.
fn grounded(day: &Day, before: &BTreeSet<String>) -> Option<String> {
    let flights: Vec<_> = day.mail.iter().filter(|m| m.flight.is_some()).collect();
    let hangs: BTreeSet<&String> = flights.iter().flat_map(|m| &m.needs).map(|n| &n.what).filter(|w| before.contains(*w)).collect();
    if hangs.len() > TANGLE {
        return Some(format!("its flights hang on {} marks, and {TANGLE} may be tried", hangs.len()));
    }
    (0..1u32 << hangs.len()).find_map(|mix| {
        let has: BTreeSet<&String> = hangs.iter().enumerate().filter(|(i, _)| mix >> i & 1 != 0).map(|(_, w)| *w).collect();
        let any = flights.iter().any(|m| m.needs.iter().all(|n| has.contains(&n.what) != n.not));
        (!any).then(|| match (flights.is_empty(), hangs.is_empty()) {
            (true, _) => "there is nothing to fly".into(),
            (_, true) => "its flight cannot be had from the start of the day".into(),
            _ => format!("there is nothing to fly for somebody with {}", if has.is_empty() { "none of the marks".into() } else { has.into_iter().cloned().collect::<Vec<_>>().join(" and ") }),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::super::{TRIAL, mail::pack};
    use super::*;

    const HEAD: &str = "from: A\nto: B\nsubject: C\nat: 06:00\n";
    const FLY: &str = "[fly]\nfrom: A\nto: B\nsubject: C\nat: 06:00\ngives: flight alaska-low\n\nGo.\n";

    fn told(text: &str, questions: Option<&[(String, String)]>) -> String {
        check(&pack(text).expect("it reads"), questions, &[]).join("\n")
    }

    #[test]
    fn the_sample_is_sound() {
        assert_eq!(told(super::super::WEEK, None), "");
        let week = pack(super::super::WEEK).expect("it reads").days;
        assert!(week.len() == 7 && week.iter().all(|d| !d.when.is_empty() && !d.later.is_empty() && !d.steps.is_empty() && d.mail.iter().all(|m| !m.must)));
        assert_eq!(told(TRIAL, None), "");
        let list = questions(include_str!("../../tests/inbox/questions.tsv"));
        assert_eq!(list.len(), 1);
        assert_eq!(told(TRIAL, Some(&list)), "");
    }

    #[test]
    fn a_mark_that_nothing_gives_is_found() {
        let later = |needs: &str| format!("== day 1\n{FLY}[a]\n{HEAD}replies: Yes > said-yes\n\nx\n== day 2\n{FLY}[b]\n{HEAD}needs: {needs}\n\nx\n");
        for good in ["said-yes", "not said-yes", "opened:1/a", "not deleted:1/fly", "answered:1/a"] {
            assert_eq!(told(&later(good), None), "", "{good}");
        }
        assert!(told(&later("said-no"), None).contains("day 2: b needs said-no"));
        assert!(told(&later("answered:1/fly"), None).contains("needs answered:1/fly"));
        assert!(told(&later("not opened:fly"), None).contains("vanish"));
    }

    #[test]
    fn a_day_without_a_flight_is_found() {
        assert!(told(&format!("== day 1\n[a]\n{HEAD}\nx\n"), None).contains("nothing to fly"));
        assert!(told(&FLY.replace("[fly]", "== day 1\n[fly]").replace("alaska-low", "moon"), None).contains("flight called moon"));
        let same_day = format!("== day 1\n[a]\n{HEAD}gives: seen\n\nx\n{}", FLY.replace("at:", "needs: seen\nat:"));
        assert!(told(&same_day, None).contains("from the start"));
        let split = |second: &str| {
            let one = FLY.replace("at:", "needs: seen\nat:");
            let two = FLY.replace("[fly]", "[two]").replace("at:", &format!("needs: {second}\nat:"));
            told(&format!("== day 1\n{FLY}[a]\n{HEAD}gives: seen, other\n\nx\n== day 2\n{one}{two}"), None)
        };
        assert_eq!(split("not seen"), "");
        assert!(split("other").contains("none of the marks"));
    }

    #[test]
    fn chores_are_few_and_say_nothing_else() {
        let chore = |more: &str| format!("[c]\n{HEAD}must: yes\n{more}\nx\n");
        let days = |n: usize| (1..=n).map(|d| format!("== day {d}\n{FLY}{}", chore(""))).collect::<String>();
        assert_eq!(told(&days(3), None), "");
        assert!(told(&days(4), None).contains("4 days have a chore"));
        assert!(told(&format!("== day 1\n{FLY}{}", chore("about: why\n")), None).contains("piece of why"));
        assert!(told(&format!("== day 1\n{FLY}{}[c/p]\nabout: why\n\nx\n", chore("")), None).contains("piece of why"));
        assert!(told(&format!("== day 1\n{FLY}{}{}", chore(""), chore("").replace("[c]", "[d]")), None).contains("more than one"));
    }

    #[test]
    fn long_and_undrawable_ones_are_found() {
        let long = told(&format!("== day 1\n{FLY}[a]\n{HEAD}\n{}\n[a/p]\n\nshort\n", "word ".repeat(400)), None);
        assert!(long.contains("a is too long for a phone held upright") && long.contains("a phone on its side"), "{long}");
        assert!(told(&format!("== day 1\n{FLY}[a]\n{HEAD}\nЖ\n"), None).contains("cannot draw: Ж"));
    }

    #[test]
    fn stations_are_read_over_too() {
        let on = |more: &str| format!("== day 1\n{FLY}== day 2\n{FLY}[a]\n{HEAD}needs: heard:s/one\n\nx\n== radio s\nname: S\n[one]\nabout: why\ngives: told\n\nDEE: Hm.\n{more}");
        assert_eq!(told(&on(""), None), "");
        assert_eq!(told(&on("[two]\ndays: 2\nneeds: told, opened:2/a\n\nDEE: Hm.\n"), None), "");
        assert!(told(&on("[two]\nneeds: lost\n\nDEE: Hm.\n"), None).contains("radio s: two needs lost"));
        assert!(told(&on("[two]\ndays: 1\nneeds: opened:2/a\n\nDEE: Hm.\n"), None).contains("two is never sent"));
        assert!(told(&on(&format!("[two]\n\nDEE: {}\n", "word ".repeat(250))), None).contains("60 is the most"));
        assert!(told(&on("[two]\n\nDEE: Ж\n"), None).contains("cannot draw: Ж"));
        let list = [("why".to_string(), "Why?".to_string())];
        assert!(told(&on(""), Some(&list)).contains("has 1 of 3 pieces"), "a programme counts itself");
        let twice = [Piece { question: "why".into(), kind: "radio" }];
        assert!(check(&pack(&on("")).expect("it reads"), Some(&list), &twice)[0].contains("counted from its programmes"));
    }

    #[test]
    fn a_day_of_steps_is_gone_through() {
        let of = |steps: &str, more: &str| told(&format!("== day 1\nsteps: {steps}\n{FLY}{more}"), None);
        assert_eq!(of("drive gate-road desk; mail; walk own-jet; fly; drive home", ""), "");
        assert_eq!(of("mail; fly", &format!("[c]\n{HEAD}must: yes\n\nx\n")), "", "a chore is one press more");
        let two = of("mail; fly", &format!("[c]\n{HEAD}must: yes\n\nx\n[d]\n{HEAD}must: yes\n\nx\n"));
        assert!(two.contains("step 1: the flight is more than 2 presses away"), "{two}");
        assert!(of("drive moon; fly", "").contains("no place called moon"));
        assert!(of("mail; drive home", "").contains("0 flights"));
        let none = told(&format!("== day 1\nsteps: mail; fly\n[a]\n{HEAD}\nx\n"), None);
        assert!(none.contains("more than 2 presses"), "{none}");
    }

    #[test]
    fn events_are_shown_and_not_too_soon() {
        let p = pack(&format!("== day 1\n{FLY}== day 3\n{FLY}[a]\n{HEAD}\nx\n[a/log]\n\nx\n== radio s\nname: S\n[one]\ndays: 2-\n\nDEE: Hm.\n== tv t\nname: T\n[n]\nneeds: opened:3/a\n\nDEE: Hm.\n== props p\n[mast]\nkind: mast\nat: 0 0\ndays: 3-\n")).expect("it reads");
        let of = |rows: &str| timeline(&p, &format!("day\tevent\twhat\tchannels\n{rows}")).join("\n");
        assert_eq!(of("3\tstorm\tThere is a storm\tmail:3/a, mail:3/a/log, radio:s/one, tv:t/n, sight:3/mast\n"), "");
        assert!(of("3\tstorm\tThere is one\t-\n").contains("line 2: storm is shown nowhere"));
        assert!(of("3\tstorm\tThere is one\n").contains("shown nowhere"));
        assert!(of("4\tstorm\tThere is one\tradio:s/one, sight:3/mast\n").contains("radio:s/one speaks of storm on day 3, and it happens on day 4"));
        for (bad, why) in [("mail:2/a", "there is no mail:2/a"), ("mail:3/a/b", "there is no"), ("tv:s/one", "there is no"), ("radio:one", "cannot read"), ("sight:mast/x", "does not begin"), ("sight:2/mast", "no file has that day"), ("sight:1/mast", "is not there on day 1"), ("sight:3/a mast", "nothing in a props file"), ("board:9/a note", "no file has that day"), ("web:1/a", "none of mail")] {
            assert!(of(&format!("1\tstorm\tThere is one\t{bad}\n")).contains(why), "{bad}");
        }
        assert!(of("x\tstorm\n").contains("it needs a day") && of("3\ts\ta\tmail:3/a\n3\ts\ta\tmail:3/a\n").contains("two events"));
        assert_eq!(timeline(&pack(TRIAL).expect("it reads"), include_str!("../../tests/inbox/timeline.tsv")), Vec::<String>::new());
    }

    #[test]
    fn thin_questions_are_found() {
        let list = [("why".to_string(), "Why?".to_string()), ("how".to_string(), "How?".to_string())];
        let text = format!("== day 1\n{FLY}[a]\n{HEAD}about: why\n\nx\n[b]\n{HEAD}about: why, who\n\nx\n[c]\n{HEAD}about: why\n\nx\n");
        let said = told(&text, Some(&list));
        assert!(said.contains("why (Why?) has 3 of 3 pieces, of 1 of 2 kinds") && said.contains("how (How?) has 0 of 3") && said.contains("about who"), "{said}");
    }

    #[test]
    fn pieces_outside_the_mail_count() {
        let list = [("why".to_string(), "Why?".to_string())];
        let days = pack(&format!("== day 1\n{FLY}")).expect("it reads");
        let read = |rows: &str| pieces(&format!("question\tkind\twhere\twhat\n{rows}"));
        let three = read("why\tradio\tthe van\ta song\nwhy\ttv\tthe bar\tthe news\n\nwhy\tsight\tthe lake\ta boat\n").expect("it reads");
        assert_eq!(check(&days, Some(&list), &three), Vec::<String>::new());
        assert!(check(&days, Some(&list), &three[..2])[0].contains("2 of 3 pieces, of 2 of 2 kinds"));
        let stray = read("who\tboard\tthe hall\ta note\n").expect("it reads");
        assert!(check(&days, Some(&list), &stray).iter().any(|w| w.contains("about who")));
        assert_eq!(read("why\tradio\tx\ty\nwhy\tpaper\tx\ty\nwhy\ttv\tx\n").expect_err("two are wrong").len(), 2);
        assert!(read("why\tpaper\tx\ty\n").expect_err("it is wrong")[0].contains("line 2: paper"));
    }
}
