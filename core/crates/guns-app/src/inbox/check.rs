//! Reads a whole campaign's mail over, for whoever writes it. What each line of it is about is in `docs/game/inbox.md`.

use super::mail::Day;
use super::office::{Room, too_long};
use super::{Inbox, Key};
use crate::glass::Glass;
use crate::menu::Go;
use guns_render::overlay::Overlay;
use std::collections::BTreeSet;

/// Days of a campaign that may put a chore in front of the flight.
const CHORES: usize = 3;
/// Pieces that a question needs, and kinds of them.
const PIECES: usize = 3;
const KINDS: usize = 2;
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

/// Everything that is wrong with these days, in the order of the days, then with the questions. `beyond` is what there is outside the mail.
pub fn check(days: &[Day], questions: Option<&[(String, String)]>, beyond: &[Piece]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut had: BTreeSet<String> = BTreeSet::new();
    let mut chores = Vec::new();
    let mut pieces: Vec<(&str, &str)> = beyond.iter().map(|p| (p.question.as_str(), p.kind)).collect();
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
        // What this day can give, round and round until nothing more comes of it.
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
            if had.len() == size {
                break;
            }
        }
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
            let undrawn: BTreeSet<char> = [&m.from, &m.to, &m.subject, &m.body]
                .into_iter()
                .chain(m.replies.iter().map(|r| &r.word))
                .chain(parts().flat_map(|(n, b, _)| [n, b]))
                .flat_map(|t| t.chars())
                .filter(|c| !c.is_whitespace() && !Overlay::draws(*c))
                .collect();
            if !undrawn.is_empty() {
                say(format!("{} has letters the game cannot draw: {}", m.id, undrawn.iter().collect::<String>()));
            }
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
        match day.mail.iter().filter(|m| m.must).count() {
            0 => {}
            1 => chores.push(day.number.to_string()),
            _ => say("there is more than one chore before the flight".into()),
        }
        if let Some(why) = grounded(day, &before) {
            say(why);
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
    use super::super::{SAMPLE, mail::pack};
    use super::*;

    const HEAD: &str = "from: A\nto: B\nsubject: C\nat: 06:00\n";
    const FLY: &str = "[fly]\nfrom: A\nto: B\nsubject: C\nat: 06:00\ngives: flight alaska-low\n\nGo.\n";

    fn told(text: &str, questions: Option<&[(String, String)]>) -> String {
        check(&pack(text).expect("it reads"), questions, &[]).join("\n")
    }

    #[test]
    fn the_sample_is_sound() {
        assert_eq!(told(SAMPLE, None), "");
        let list = questions(include_str!("../../tests/inbox/questions.tsv"));
        assert_eq!(list.len(), 1);
        assert_eq!(told(SAMPLE, Some(&list)), "");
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
        assert!(told(&format!("== day 1\n{FLY}[a]\n{HEAD}\nñ\n"), None).contains("cannot draw: ñ"));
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
