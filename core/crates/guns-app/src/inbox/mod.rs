//! The mail a campaign day starts with. A day is a text file, so a new one needs no code: see `docs/game/inbox.md`.
//! mail.rs reads the files, this keeps what has happened, office.rs is the page, and check.rs reads a whole campaign over.

#[cfg(not(target_arch = "wasm32"))]
pub mod check;
pub mod mail;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod office;

use crate::foot::day::{self, Step};
use crate::menu::Go;
use mail::{Day, Mail};

/// A message: which day, and which of that day's.
pub type Key = (usize, usize);

/// Every day there is, and what the player has done about them. What was done is kept as marks, each with the day it was
/// first true on, so mail from long ago still reads as it did then.
#[derive(Clone, Debug, Default)]
pub struct Inbox {
    pub days: Vec<Day>,
    /// They are the two that the game has built in, which have a record of their own.
    sample: bool,
    day: u32,
    did: Vec<(u32, String)>,
    /// Seconds since its flight began. Somebody who turns back in the first of them has the day still to come.
    away: Option<f64>,
    /// How often the week has come round. Only the week that the game comes with does.
    week: u32,
    /// Which of the day's steps he is at, once it has been begun.
    pub step: Option<usize>,
    /// The record of the other set of days, as it was read.
    other: String,
}

/// What a message has where the day's flight belongs.
const FLIGHT: &str = "{flight}";

/// Seconds after which a flight has been flown.
const FLOWN: f64 = 60.0;

impl Inbox {
    /// `bytes` is the save. A line that makes no sense is skipped.
    pub fn read(bytes: &[u8], days: Vec<Day>, sample: bool) -> Inbox {
        let mut out = Inbox { days, sample, ..Default::default() };
        for line in String::from_utf8_lossy(bytes).lines() {
            let mut words = line.split_ascii_whitespace();
            let (Some(kind @ ("inbox" | "inbox-did" | "sample" | "sample-did")), Some(Ok(day))) = (words.next(), words.next().map(str::parse)) else { continue };
            if kind.starts_with("sample") != sample {
                out.other += line;
                out.other += "\n";
            } else if !kind.ends_with("-did") {
                out.day = day;
                while let Some(word) = words.next() {
                    match word {
                        "week" => out.week = words.next().and_then(|n| n.parse().ok()).unwrap_or(0),
                        "away" => out.away = Some(0.0),
                        "step" => out.step = words.next().and_then(|n| n.parse().ok()),
                        _ => {}
                    }
                }
            } else {
                words.for_each(|w| out.did.push((day, w.into())));
            }
        }
        out
    }

    /// It is kept even while there are no days to show, for when there are again.
    pub fn write(&self) -> String {
        if self.day == 0 {
            return self.other.clone();
        }
        let name = if self.sample { "sample" } else { "inbox" };
        let mut out = format!("{}{name} {}", self.other, self.day);
        if self.away.is_some() {
            out += " away";
        }
        if self.week > 0 {
            out += &format!(" week {}", self.week);
        }
        if let Some(step) = self.step {
            out += &format!(" step {step}");
        }
        let mut last = 0;
        for (day, what) in &self.did {
            if *day != last {
                out += &format!("\n{name}-did {day}");
                last = *day;
            }
            out += " ";
            out += what;
        }
        out + "\n"
    }

    /// Somebody sits down at the desk: on the next day, if this one's flight has been flown.
    pub fn sit_down(&mut self) {
        // One with steps goes on after its flight, until it is ended.
        let over = |what: &str| self.did(&format!("{what}:{}", self.day), u32::MAX);
        let flown = over("ended") || self.steps().is_empty() && over("flew");
        let next = self.days.iter().map(|d| d.number).find(|n| *n >= self.day + u32::from(flown));
        self.day = next.or(self.days.last().map(|d| d.number)).unwrap_or(self.day);
    }

    pub fn day(&self) -> u32 {
        self.day
    }
    pub fn steps(&self) -> &[Step] {
        self.days.iter().find(|d| d.number == self.day || self.day == 0).map_or(&[], |d| &d.steps)
    }
    /// The day is over, however much of it was done. False when there is no other after it.
    pub fn end_the_day(&mut self) -> bool {
        let was = self.day;
        self.mark(format!("ended:{was}"));
        (self.step, self.away) = (None, None);
        if self.sample && self.days.last().is_some_and(|d| d.number == was) {
            // Round again, with nothing read and nothing heard.
            self.week += 1;
            self.did.clear();
            self.day = 0;
            self.sit_down();
            return true;
        }
        self.sit_down();
        self.day != was
    }

    /// The day it is for a station, which may be on before anybody has sat down.
    pub fn today_is(&self) -> u32 {
        self.day.max(1)
    }
    /// The day, and how much has been done by now. What depends on either is as it was while this is the same.
    pub fn stands_at(&self) -> (u32, usize) {
        (self.today_is(), self.did.len())
    }
    pub fn meets(&self, needs: &[mail::Need]) -> bool {
        needs.iter().all(|n| self.did(&n.what, u32::MAX) != n.not)
    }

    pub fn did(&self, what: &str, by: u32) -> bool {
        self.did.iter().any(|(day, w)| w == what && *day <= by)
    }

    pub fn mark(&mut self, what: String) {
        if self.day == 0 {
            self.sit_down();
        }
        if !self.did(&what, u32::MAX) {
            self.did.push((self.day, what));
        }
    }

    pub fn mail(&self, (day, i): Key) -> &Mail {
        &self.days[day].mail[i]
    }

    /// `verb` is `opened`, `answered` or `deleted`.
    pub fn has(&self, verb: &str, key: Key) -> bool {
        self.did(&self.token(verb, key), u32::MAX)
    }
    fn token(&self, verb: &str, key: Key) -> String {
        format!("{verb}:{}/{}", self.days[key.0].number, self.mail(key).id)
    }
    pub fn act(&mut self, verb: &str, key: Key) {
        self.mark(self.token(verb, key));
    }

    /// Everything that has come, today's first and the latest first in each day.
    fn come(&self) -> Vec<Key> {
        let mut out = Vec::new();
        for (d, day) in self.days.iter().enumerate().rev().filter(|(_, d)| d.number <= self.day) {
            let from = out.len();
            let here = |m: &Mail| m.needs.iter().all(|n| self.did(&n.what, day.number) != n.not);
            out.extend((0..day.mail.len()).filter(|i| here(&day.mail[*i])).map(|i| (d, i)));
            out[from..].sort_by_key(|k| core::cmp::Reverse(day.mail[k.1].at));
        }
        out
    }

    /// What is in the list: what has not been deleted, or everything with these words in it, deleted or not.
    pub fn list(&self, search: Option<&str>) -> Vec<Key> {
        let mut all = self.come();
        let words = search.map(str::to_ascii_lowercase);
        all.retain(|k| match &words {
            Some(words) => self.mail(*k).says(words),
            None => !self.has("deleted", *k),
        });
        all
    }

    fn today(&self) -> impl Iterator<Item = Key> {
        self.come().into_iter().filter(|k| self.days[k.0].number == self.day)
    }

    /// The day's flight, whether or not anybody has read about it.
    pub fn flight(&self) -> Option<Key> {
        self.today().filter(|k| self.goes(*k).is_some()).min()
    }
    /// What the day's flight is: what a step says, or what the mail gives.
    pub fn flies(&self) -> Option<Go> {
        let named = self.steps().iter().find_map(|s| if let Step::Fly(Some(go)) = s { Go::read(go) } else { None });
        named.or_else(|| self.flight().and_then(|k| self.goes(k)))
    }
    pub fn goes(&self, key: Key) -> Option<Go> {
        let first = self.mail(key).flight.as_deref()?;
        let later = &self.days[key.0].later;
        let word = if self.week == 0 || later.is_empty() { first } else { &later[(self.week as usize - 1) % later.len()] };
        Go::read(word)
    }
    /// What a message says, with the name of the day's flight where it says `{flight}`.
    pub fn filled(&self, day: usize, words: &str) -> String {
        if !words.contains(FLIGHT) {
            return words.into();
        }
        let of = (0..self.days[day].mail.len()).find_map(|i| self.goes((day, i)));
        words.replace(FLIGHT, of.map_or("", |go| go.name(false)))
    }

    /// Today's flight has been flown, however much of the day is left.
    pub fn is_flown(&self) -> bool {
        self.did(&format!("flew:{}", self.day), u32::MAX)
    }
    /// It has been, however short it was.
    pub fn has_flown(&mut self) {
        self.away = None;
        self.mark(format!("flew:{}", self.day));
    }
    /// The day of the week and the hour of today, if it says.
    fn when(&self) -> (&str, &str) {
        let when = self.days.iter().find(|d| d.number == self.day).map_or("", |d| &d.when);
        when.split_once(' ').unwrap_or((when, ""))
    }
    /// One plain line about today: `FRIDAY. THE LOW ROUTE, 0930.`
    pub fn line(&self, learner: bool) -> String {
        let (day, hour) = self.when();
        let day = if day.is_empty() { format!("DAY {}", self.day) } else { day.into() };
        let flight = self.flies().map_or("NOTHING TO FLY", |go| go.name(learner));
        if hour.is_empty() { format!("{day}. {flight}.") } else { format!("{day}. {flight}, {hour}.") }
    }
    /// The same when today's is flown: what comes after it.
    pub fn next_line(&self, learner: bool) -> Option<String> {
        let mut after = self.clone();
        let day = self.when().0;
        after.end_the_day().then(|| if day.is_empty() { after.line(learner) } else { format!("{day} IS FLOWN. {}", after.line(learner)) })
    }

    /// A chore that is to be done before anybody flies.
    pub fn chore(&self) -> Option<Key> {
        self.today().find(|k| {
            let m = self.mail(*k);
            m.must && !self.has(if m.replies.is_empty() { "opened" } else { "answered" }, *k)
        })
    }

    /// The day's flight begins, and somebody turns back from it.
    pub fn set_off(&mut self) {
        self.away = Some(0.0);
        self.step = day::flight(self.steps()).or(self.step);
    }
    pub fn is_away(&self) -> bool {
        self.away.is_some()
    }
    pub fn turn_back(&mut self) {
        self.away = None;
    }
    /// So much of it has been flown. True once, when that is enough for the day to be over.
    pub fn passes(&mut self, seconds: f64) -> bool {
        let Some(away) = &mut self.away else { return false };
        *away += seconds;
        if *away < FLOWN {
            return false;
        }
        self.away = None;
        self.mark(format!("flew:{}", self.day));
        true
    }
}

/// The sample with no steps in it, for tests of the mail alone.
#[cfg(test)]
pub fn stepless() -> String {
    TRIAL.lines().filter(|l| !l.starts_with("steps:")).map(|l| format!("{l}\n")).collect()
}

/// The first week, for a game that has been given no other. A web page fetches it.
#[cfg(not(target_arch = "wasm32"))]
pub const WEEK: &str = concat!("== sample\n== day 1\n", include_str!("../../week/day-001.txt"), "\n== day 2\n", include_str!("../../week/day-002.txt"),
    "\n== day 3\n", include_str!("../../week/day-003.txt"), "\n== day 4\n", include_str!("../../week/day-004.txt"), "\n== day 5\n", include_str!("../../week/day-005.txt"),
    "\n== day 6\n", include_str!("../../week/day-006.txt"), "\n== day 7\n", include_str!("../../week/day-007.txt"),
    "\n== radio harbor\n", include_str!("../../week/radio-harbor.txt"), "\n== radio road\n", include_str!("../../week/radio-road.txt"), "\n== props road\n", include_str!("../../week/props-road.txt"));

/// Three days with a chore in them, for tests of the parts.
#[cfg(not(target_arch = "wasm32"))]
pub const TRIAL: &str = concat!("== sample\n== day 1\n", include_str!("../../tests/inbox/day-001.txt"), "\n== day 2\n", include_str!("../../tests/inbox/day-002.txt"),
    "\n== radio harbor\n", include_str!("../../week/radio-harbor.txt"), "\n== radio road\n", include_str!("../../week/radio-road.txt"),
    "\n== day 3\n", include_str!("../../tests/inbox/day-003.txt"), "\n== props road\n", include_str!("../../week/props-road.txt"));

#[cfg(test)]
mod tests {
    use super::*;

    /// As it is without any steps.
    fn begin() -> Inbox {
        let mut inbox = Inbox { days: mail::pack(&stepless()).expect("the sample is sound").days, ..Default::default() };
        inbox.sit_down();
        inbox
    }
    fn fly(inbox: &mut Inbox) {
        inbox.set_off();
        assert!(!inbox.passes(59.0) && inbox.passes(2.0));
    }
    fn find(inbox: &Inbox, id: &str) -> Option<Key> {
        inbox.list(None).into_iter().find(|k| inbox.mail(*k).id == id)
    }

    #[test]
    fn a_day_passes_when_its_flight_is_flown() {
        let mut inbox = begin();
        assert_eq!(inbox.day(), 1);
        inbox.sit_down();
        assert_eq!(inbox.day(), 1, "sitting down again changes nothing");
        assert!(inbox.flight().is_some());
        fly(&mut inbox);
        inbox.sit_down();
        assert_eq!(inbox.day(), 2);
        fly(&mut inbox);
        inbox.sit_down();
        assert_eq!(inbox.day(), 3);
        fly(&mut inbox);
        inbox.sit_down();
        assert_eq!(inbox.day(), 3, "after the last day it stays");
    }

    #[test]
    fn what_was_done_changes_what_comes() {
        for claims in [true, false] {
            let mut inbox = begin();
            let fridge = find(&inbox, "fridge").expect("it came");
            if claims {
                inbox.act("answered", fridge);
                inbox.mark("claimed".into());
            }
            fly(&mut inbox);
            inbox.sit_down();
            assert_eq!(find(&inbox, "box-kept").is_some(), claims);
            assert_eq!(find(&inbox, "box-gone").is_some(), !claims);
            assert!(find(&inbox, "fridge").is_some(), "old mail stays");
        }
    }

    #[test]
    fn old_mail_stays_as_it_was() {
        let mut inbox = begin();
        fly(&mut inbox);
        inbox.sit_down();
        let before = inbox.list(None);
        inbox.mark("claimed".into());
        let old = |l: Vec<Key>| l.into_iter().filter(|k| k.0 == 0).collect::<Vec<_>>();
        assert_eq!(old(before), old(inbox.list(None)));
    }

    #[test]
    fn deleted_mail_can_still_be_found() {
        let mut inbox = begin();
        let fridge = find(&inbox, "fridge").expect("it came");
        inbox.act("deleted", fridge);
        assert!(find(&inbox, "fridge").is_none());
        assert_eq!(inbox.list(Some("BLUE")), [fridge]);
        assert!(!inbox.list(Some("mileage")).is_empty(), "the words of an attachment count");
        assert!(inbox.list(Some("zebra")).is_empty());
    }

    #[test]
    fn it_is_saved() {
        let mut inbox = begin();
        inbox.mark("claimed".into());
        fly(&mut inbox);
        inbox.sit_down();
        inbox.act("opened", (1, 0));
        let text = inbox.write();
        let again = Inbox::read(format!("begun yes\ninbox what\ninbox-did\nsample 2 away\nsample-did 1 flew:1\n{text}").as_bytes(), Vec::new(), false);
        assert_eq!((again.day, &again.did), (inbox.day, &inbox.did));
        assert_eq!(again.write(), format!("sample 2 away\nsample-did 1 flew:1\n{text}"), "the other days keep theirs");
        let other = Inbox::read(again.write().as_bytes(), Vec::new(), true);
        assert_eq!((other.day, other.away, other.did.len()), (2, Some(0.0), 1));
        assert_eq!(Inbox::read(b"begun yes\nover alaska-knik\n", Vec::new(), false).write(), "", "an old save has none and gets none");
    }

    #[test]
    fn somebody_who_turns_back_has_the_day_to_come() {
        let mut inbox = begin();
        inbox.set_off();
        assert!(!inbox.passes(30.0));
        inbox.turn_back();
        assert!(!inbox.passes(90.0));
        inbox.sit_down();
        assert_eq!(inbox.day(), 1);
    }
}
