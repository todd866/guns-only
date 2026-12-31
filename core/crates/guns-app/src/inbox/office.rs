//! The page the mail is read on: a list on the left and a message on the right, or one at a time on a phone held upright.
//! FLY is lit when it opens, so a day costs one press.

use super::{Inbox, Key};
use crate::glass::Glass;
use crate::menu::{Go, Presses};
use crate::mission::page::wrapped;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

/// Left, top, right and bottom, in overlay units.
type Area = [f32; 4];

const BACK: Ink = [0.30, 0.34, 0.35, 1.0];
const STRIP: Ink = [0.035, 0.085, 0.105, 1.0];
const PAPER: Ink = [0.72, 0.74, 0.72, 1.0];
const FACE: Ink = [0.47, 0.50, 0.50, 1.0];
const LIGHT: Ink = [0.80, 0.82, 0.81, 1.0];
const DARK: Ink = [0.10, 0.12, 0.13, 1.0];
const INK: Ink = [0.008, 0.012, 0.018, 1.0];
const FAINT: Ink = [0.045, 0.055, 0.065, 1.0];
const LIT: Ink = [0.025, 0.12, 0.22, 1.0];
const WHITE: Ink = [0.92, 0.95, 1.0, 1.0];

/// Overlay units in a point where there is no phone. Letters are then as large as the rest of the game's, for a sofa.
const SOFA: f32 = 2.4;
/// What a finger needs, in points.
const PRESS: f32 = 44.0;
const ROW: f32 = 46.0;
const LETTER: f32 = 9.5;
const PITCH: f32 = 15.0;

const BAR: [&str; 3] = ["FLY", "SEARCH", "LEAVE"];
const ACROSS: usize = 9;
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
const WIDE_KEYS: [&str; 3] = ["SPACE", "RUB OUT", "DONE"];
const DONE: usize = LETTERS.len() + 2;

/// What it is drawn on.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub glass: Option<Glass>,
    pub wide: f32,
}

impl Room {
    fn unit(&self) -> f32 {
        self.glass.map_or(SOFA, |g| g.unit())
    }
    fn clear(&self) -> Area {
        self.glass.map_or([48.0, 40.0, self.wide - 48.0, HEIGHT - 40.0], |g| g.clear(self.wide))
    }
    fn two(&self) -> bool {
        self.wide > HEIGHT
    }
    /// The buttons along the top.
    fn bar(&self) -> [Area; 3] {
        let ([l, t, ..], u) = (self.clear(), self.unit());
        [0.0, 72.0, 162.0].map(|x| x * u + l).into_iter().zip([66.0, 84.0, 78.0]).map(|(x, w)| [x, t, x + w * u, t + PRESS * u]).collect::<Vec<_>>().try_into().unwrap_or_default()
    }
    /// Under those.
    fn body(&self) -> Area {
        let ([l, t, r, b], u) = (self.clear(), self.unit());
        [l, t + (PRESS + 8.0) * u, r, b]
    }
    /// The message.
    fn page(&self) -> Area {
        let [l, t, r, b] = self.body();
        [if self.two() { l + (r - l) * 0.38 + 8.0 * self.unit() } else { l }, t, r, b]
    }
    fn keys(&self) -> (Area, Vec<Area>) {
        let ([l, t, r, b], u) = (self.page(), self.unit());
        let tall = PRESS * u;
        let first = (b - 5.0 * tall).max(t + 30.0 * u);
        let step = (r - l) / ACROSS as f32;
        let small = (0..LETTERS.len()).map(|i| {
            let (x, y) = (l + (i % ACROSS) as f32 * step, first + (i / ACROSS) as f32 * tall);
            [x, y, x + step, y + tall]
        });
        let large = (0..3).map(|i| {
            let (x, y) = (l + i as f32 * step * 3.0, first + 4.0 * tall);
            [x, y, x + step * 3.0, y + tall]
        });
        ([l, first - 30.0 * u, r, first], small.chain(large).collect())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum At {
    #[default]
    Bar,
    List,
    Page,
    Keys,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Reply(usize),
    /// Seen, with nothing to answer.
    Ok,
    Fly,
    Attachment(usize),
    Delete,
    Back,
}

/// What came of a press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Did {
    Nothing,
    Moved,
    Chose,
    Leave,
    Fly(Go),
}

#[derive(Clone, Debug, Default)]
pub struct Office {
    at: At,
    /// Which button along the top, line of the list, button of the message and key is lit.
    bar: usize,
    row: usize,
    button: usize,
    key: usize,
    list: Vec<Key>,
    open: Option<(Key, Option<usize>)>,
    /// The flight that waits for this chore.
    bound: Option<Go>,
    search: Option<String>,
}

impl Office {
    pub fn new(inbox: &mut Inbox) -> Office {
        inbox.sit_down();
        Office { list: inbox.list(None), ..Default::default() }
    }

    /// Straight to the day's flight, from wherever he is in it: away, or with a chore in front of him.
    pub fn straight(inbox: &mut Inbox) -> (Office, Did) {
        let mut office = Office { list: inbox.list(None), ..Default::default() };
        let did = office.press_bar(inbox);
        (office, did)
    }

    fn list_again(&mut self, inbox: &Inbox) {
        self.list = inbox.list(self.search.as_deref());
        self.row = self.row.min(self.list.len().saturating_sub(1));
    }

    /// Somebody writes on a real keyboard, and it is not for the game.
    pub fn writes(&self) -> bool {
        self.at == At::Keys
    }
    /// A letter from one. `\u{8}` takes one away.
    pub fn write(&mut self, letter: char, inbox: &Inbox) {
        let Some(words) = self.search.as_mut().filter(|_| self.at == At::Keys) else { return };
        if letter == '\u{8}' {
            words.pop();
        } else if (' '..='~').contains(&letter) && words.len() < 24 {
            words.push(letter.to_ascii_uppercase());
        }
        self.key = DONE;
        self.row = 0;
        self.list_again(inbox);
    }

    fn acts(&self, inbox: &Inbox) -> Vec<(String, Act)> {
        let mut out = Vec::new();
        let Some((key, part)) = self.open else { return out };
        let mail = inbox.mail(key);
        if part.is_none() {
            if !inbox.has("answered", key) {
                out.extend(mail.replies.iter().enumerate().map(|(i, r)| (r.word.to_ascii_uppercase(), Act::Reply(i))));
            }
            if mail.must && mail.replies.is_empty() && self.bound.is_some() {
                out.push(("OK".into(), Act::Ok));
            }
            if inbox.goes(key).is_some() {
                out.push(("FLY".into(), Act::Fly));
            }
            out.extend(mail.attachments.iter().enumerate().map(|(i, a)| (a.name.to_ascii_uppercase(), Act::Attachment(i))));
            let twice = mail.replies.iter().any(|r| r.word.eq_ignore_ascii_case("delete"));
            let held = mail.must && !mail.replies.is_empty() && !inbox.has("answered", key);
            if !twice && !held && !inbox.has("deleted", key) {
                out.push(("DELETE".into(), Act::Delete));
            }
        }
        out.push(("BACK".into(), Act::Back));
        out
    }

    /// Lines of the list to a page of it, and where they are; then the buttons to older and newer ones.
    fn rows(&self, room: &Room) -> (usize, Vec<Area>, Option<[Area; 2]>) {
        let ([l, t, r, mut b], u) = (room.body(), room.unit());
        if room.two() {
            return self.rows_in([l, t, l + (r - l) * 0.38, b], u);
        }
        if self.at == At::Keys {
            b = room.keys().0[1];
        }
        self.rows_in([l, t, r, b], u)
    }
    fn rows_in(&self, [l, t, r, b]: Area, u: f32) -> (usize, Vec<Area>, Option<[Area; 2]>) {
        let hold = |tall: f32| ((tall / (ROW * u)) as usize).max(1);
        let more = self.list.len() > hold(b - t);
        let per = if more { hold(b - t - PRESS * u) } else { hold(b - t) };
        let first = self.row / per * per;
        let areas = (0..per.min(self.list.len() - first.min(self.list.len()))).map(|i| [l, t + i as f32 * ROW * u, r, t + (i + 1) as f32 * ROW * u]).collect();
        let middle = (l + r) * 0.5;
        (first, areas, more.then_some([[l, b - PRESS * u, middle, b], [middle, b - PRESS * u, r, b]]))
    }
    fn per(&self, room: &Room) -> usize {
        // As many as fit, whatever is on this page of it.
        let probe = Office { row: 0, ..self.clone() };
        probe.rows(room).1.len().max(1)
    }

    /// Everything there is to press, by name and where it is: for whoever tests the page. A message is called by its own name.
    pub fn told(&self, inbox: &Inbox, room: &Room) -> Vec<(String, Area)> {
        let mut all: Vec<(String, Area)> = BAR.iter().map(|b| b.to_lowercase()).zip(room.bar()).collect();
        let (first, rows, _) = self.rows(room);
        if room.two() || self.at != At::Page {
            all.extend(rows.into_iter().enumerate().map(|(i, area)| (inbox.mail(self.list[first + i]).id.clone(), area)));
        }
        if self.at == At::Keys {
            all.extend(LETTERS.iter().map(|b| char::from(*b).to_lowercase().to_string()).chain(WIDE_KEYS.map(str::to_lowercase)).zip(room.keys().1));
        } else if room.two() || self.at == At::Page {
            let acts = self.acts(inbox);
            all.extend(acts.iter().map(|(words, _)| words.to_lowercase()).zip(Office::flow(&acts, room)));
        }
        all
    }

    /// `tap` is where a finger came down, in overlay units.
    pub fn obey(&mut self, inbox: &mut Inbox, mut p: Presses, tap: Option<[f32; 2]>, room: &Room) -> Did {
        if let Some(at) = tap {
            p = Presses::default();
            let on = |areas: &[Area]| areas.iter().position(|[l, t, r, b]| (*l..*r).contains(&at[0]) && (*t..*b).contains(&at[1]));
            if let Some(i) = on(&room.bar()) {
                (self.at, self.bar, p.choose) = (At::Bar, i, true);
            } else if let (At::Keys, Some(i)) = (self.at, on(&room.keys().1)) {
                (self.key, p.choose) = (i, true);
            } else if let (true, Some(i)) = (self.at == At::Page || room.two() && self.at != At::Keys, on(&Office::flow(&self.acts(inbox), room))) {
                (self.at, self.button, p.choose) = (At::Page, i, true);
            } else if room.two() || self.at != At::Page {
                let (first, rows, turn) = self.rows(room);
                if let Some(i) = on(&rows) {
                    (self.at, self.row, p.choose) = (At::List, first + i, true);
                } else if let Some(way) = turn.and_then(|t| on(&t)) {
                    let to = if way == 0 { first.saturating_sub(self.per(room)) } else { first + self.per(room) };
                    if to < self.list.len() {
                        self.row = to;
                        return Did::Moved;
                    }
                }
            }
        }
        let was = (self.at, self.bar, self.row, self.button, self.key);
        let step = |i: usize, less: bool, more: bool, count: usize| if less { i.saturating_sub(1) } else { (i + usize::from(more)).min(count.max(1) - 1) };
        match self.at {
            At::Bar => {
                self.bar = step(self.bar, p.left, p.right, BAR.len());
                if p.down && !self.list.is_empty() {
                    self.at = At::List;
                } else if p.choose {
                    return self.press_bar(inbox);
                } else if p.back {
                    return self.leave_search(inbox);
                }
            }
            At::List => {
                if p.up && self.row == 0 {
                    self.at = At::Bar;
                } else if p.choose || p.right {
                    if let Some(key) = self.list.get(self.row) {
                        self.read(*key, inbox);
                    }
                } else if p.back {
                    self.at = At::Bar;
                    self.row = 0;
                    return Did::Chose;
                }
                self.row = step(self.row, p.up, p.down, self.list.len());
            }
            At::Page => {
                let acts = self.acts(inbox);
                self.button = step(self.button, p.left || p.up, p.right || p.down, acts.len());
                if p.choose || p.back {
                    return self.act(if p.back { Act::Back } else { acts[self.button].1 }, inbox);
                }
            }
            At::Keys => {
                let (row, last) = (self.key / ACROSS, LETTERS.len());
                if self.key >= last {
                    self.key = last + step(self.key - last, p.left, p.right, 3);
                    if p.up {
                        self.key = last - ACROSS + (self.key - last) * 3 + 1;
                    }
                } else {
                    self.key = row * ACROSS + step(self.key % ACROSS, p.left, p.right, ACROSS);
                    if p.up && row == 0 {
                        self.at = At::Bar;
                    } else if p.up {
                        self.key -= ACROSS;
                    } else if p.down {
                        self.key = if self.key + ACROSS < last { self.key + ACROSS } else { last + self.key % ACROSS / 3 };
                    }
                }
                if p.choose && self.key != DONE {
                    let lit = self.key;
                    self.write(LETTERS.get(lit).map_or([' ', '\u{8}'][usize::from(lit > last)], |b| char::from(*b)), inbox);
                    self.key = lit;
                    return Did::Chose;
                }
                if p.choose || p.back {
                    self.row = 0;
                    self.at = if self.list.is_empty() { At::Bar } else { At::List };
                    if self.search.as_ref().is_none_or(String::is_empty) {
                        return self.leave_search(inbox);
                    }
                    return Did::Chose;
                }
            }
        }
        if p.choose {
            Did::Chose
        } else if was != (self.at, self.bar, self.row, self.button, self.key) {
            Did::Moved
        } else {
            Did::Nothing
        }
    }

    /// Back to all of the mail, or away from it.
    fn leave_search(&mut self, inbox: &Inbox) -> Did {
        if self.search.take().is_none() {
            return Did::Leave;
        }
        (self.at, self.row) = (At::Bar, 0);
        self.list_again(inbox);
        Did::Chose
    }

    fn press_bar(&mut self, inbox: &mut Inbox) -> Did {
        match self.bar {
            0 => inbox.flies().map_or(Did::Nothing, |go| self.fly(go, inbox)),
            1 => {
                (self.at, self.key, self.row) = (At::Keys, 0, 0);
                self.search.get_or_insert_default();
                self.list_again(inbox);
                Did::Chose
            }
            _ => self.leave_search(inbox),
        }
    }

    /// Away at once, unless there is a chore: that is put in front of them with its button lit.
    fn fly(&mut self, go: Go, inbox: &mut Inbox) -> Did {
        if let Some(chore) = inbox.chore() {
            self.bound = Some(go);
            (self.at, self.button, self.open) = (At::Page, 0, Some((chore, None)));
            self.row = self.list.iter().position(|k| *k == chore).unwrap_or(self.row);
            return Did::Chose;
        }
        Did::Fly(go)
    }

    fn read(&mut self, key: Key, inbox: &mut Inbox) {
        inbox.act("opened", key);
        for mark in inbox.mail(key).gives.clone() {
            inbox.mark(mark);
        }
        (self.at, self.open, self.bound) = (At::Page, Some((key, None)), None);
        self.button = self.acts(inbox).len() - 1;
    }

    fn act(&mut self, act: Act, inbox: &mut Inbox) -> Did {
        let Some((key, part)) = self.open else { return Did::Nothing };
        match act {
            Act::Reply(i) => {
                let reply = inbox.mail(key).replies[i].clone();
                // A chore was put in front of them, and not opened.
                inbox.act("opened", key);
                inbox.act("answered", key);
                if !reply.mark.is_empty() {
                    inbox.mark(reply.mark);
                }
                if reply.word.eq_ignore_ascii_case("delete") {
                    inbox.act("deleted", key);
                    (self.open, self.at) = (None, At::List);
                } else {
                    self.button = self.acts(inbox).len() - 1;
                }
            }
            Act::Ok => inbox.act("opened", key),
            Act::Delete => {
                inbox.act("deleted", key);
                (self.open, self.at) = (None, At::List);
            }
            Act::Fly => return inbox.goes(key).map_or(Did::Nothing, |go| self.fly(go, inbox)),
            Act::Attachment(i) => (self.open, self.button) = (Some((key, Some(i))), 0),
            Act::Back if part.is_some() => {
                self.open = Some((key, None));
                self.button = self.acts(inbox).len() - 1;
            }
            Act::Back => {
                self.at = At::List;
                self.bound = None;
            }
        }
        self.list_again(inbox);
        if self.list.is_empty() && self.at == At::List {
            self.at = At::Bar;
        }
        match self.bound.take_if(|_| matches!(act, Act::Reply(_) | Act::Ok)) {
            Some(go) => self.fly(go, inbox),
            None => Did::Chose,
        }
    }

    /// Where the buttons of a message go: along the foot of it, in as many rows as they need.
    fn flow(acts: &[(String, Act)], room: &Room) -> Vec<Area> {
        let ([l, _, r, b], u) = (room.page(), room.unit());
        let (l, r) = (l + 10.0 * u, r - 10.0 * u);
        let (mut x, mut row) = (l, 0);
        let mut out: Vec<Area> = Vec::new();
        for (words, _) in acts {
            let wide = (Overlay::text_width(words, LETTER * u) + 22.0 * u).clamp(PRESS * u, r - l);
            if x + wide > r && x > l {
                (x, row) = (l, row + 1);
            }
            out.push([x, row as f32 * PRESS * u, x + wide, (row as f32 * PRESS + PRESS - 6.0) * u]);
            x += wide + 6.0 * u;
        }
        let up = b - 4.0 * u - (row + 1) as f32 * PRESS * u;
        out.iter().map(|[l, t, r, b]| [*l, t + up, *r, b + up]).collect()
    }

    /// Everything about the open message: its headings, then its lines, how large they are, and where the first stands.
    fn text(&self, inbox: &Inbox, room: &Room) -> Option<Text> {
        let (key, part) = self.open?;
        let (mail, u, [l, t, r, _]) = (inbox.mail(key), room.unit(), room.page());
        let wide = r - l - 20.0 * u;
        let foot = Office::flow(&self.acts(inbox), room).iter().map(|a| a[1]).fold(HEIGHT, f32::min);
        let (title, body) = part.map_or((&mail.subject, &mail.body), |i| (&mail.attachments[i].name, &mail.attachments[i].body));
        let title = wrapped(title, 11.0 * u, wide);
        let (mut heads, mut sent) = (Vec::new(), String::new());
        if part.is_none() {
            let (days, minutes) = (inbox.days[key.0].number, mail.at);
            heads.push(format!("FROM: {}", mail.from));
            heads.push(format!("TO: {}", mail.to));
            sent = format!("DAY {days}, {:02}:{:02}", minutes / 60, minutes % 60);
        } else {
            heads.push(format!("ATTACHED TO: {}", mail.subject));
        }
        let top = t + (14.0 + title.len() as f32 * 17.0 + heads.len() as f32 * 13.0 + 16.0) * u;
        let body = inbox.filled(key.0, body);
        let mut size = 1.0;
        loop {
            let lines: Vec<String> = body.lines().flat_map(|line| wrapped(line, LETTER * u * size, wide)).collect();
            if lines.len() as f32 * PITCH * u * size <= foot - top - 4.0 * u || size < 0.4 {
                return Some(Text { title, heads, sent, lines, size, top });
            }
            size -= 0.05;
        }
    }

    pub fn draw(&self, o: &mut Overlay, inbox: &Inbox, room: &Room, touch: bool) {
        let (u, [_, t, r, _]) = (room.unit(), room.clear());
        o.panel([0.0, 0.0], [o.width, HEIGHT], 0.0, BACK);
        o.panel([0.0, 0.0], [o.width, t + (PRESS + 4.0) * u], 0.0, STRIP);
        for (i, area) in room.bar().into_iter().enumerate() {
            button(o, area, BAR[i], self.at == At::Bar && self.bar == i && !touch, u);
        }
        let day = format!("DAY {}", inbox.day());
        o.text(&day, [r, t + 27.0 * u], Align::Right, LETTER * u, WHITE);
        if room.two() {
            o.text("INTERNAL MAIL", [r - 80.0 * u, t + 27.0 * u], Align::Right, LETTER * u, FACE);
        }

        if room.two() || self.at != At::Page {
            self.draw_list(o, inbox, room, touch);
        }
        if self.at == At::Keys {
            return self.draw_keys(o, room, touch);
        }
        if room.two() {
            paper(o, room.page(), u);
        }
        if room.two() || self.at == At::Page {
            self.draw_page(o, inbox, room, touch);
        }
    }

    fn draw_list(&self, o: &mut Overlay, inbox: &Inbox, room: &Room, touch: bool) {
        let u = room.unit();
        let (first, rows, turn) = self.rows(room);
        if rows.is_empty() {
            let [l, t, ..] = room.body();
            o.text("NOTHING FOUND", [l + 10.0 * u, t + 28.0 * u], Align::Left, LETTER * u, INK);
        }
        for (i, [l, t, r, b]) in rows.into_iter().enumerate() {
            let key = self.list[first + i];
            let mail = inbox.mail(key);
            let lit = self.at == At::List && first + i == self.row && !touch;
            let open = self.open.is_some_and(|(k, _)| k == key) && self.at != At::Keys;
            o.panel([l, t], [r - l, b - t - 2.0 * u], 0.0, if lit { LIT } else if open { LIGHT } else { PAPER });
            let (ink, faint) = if lit { (WHITE, WHITE) } else { (INK, FAINT) };
            if !inbox.has("opened", key) {
                o.panel([l + 5.0 * u, t + 10.0 * u], [5.0 * u, 8.0 * u], 0.0, if lit { WHITE } else { LIT });
            }
            let when = if inbox.days[key.0].number == inbox.day() { format!("{:02}:{:02}", mail.at / 60, mail.at % 60) } else { format!("DAY {}", inbox.days[key.0].number) };
            let (from, end) = (l + 16.0 * u, r - 8.0 * u);
            o.text(&when, [end, t + 18.0 * u], Align::Right, 8.0 * u, faint);
            o.text(&cut(&mail.from, 9.0 * u, end - from - Overlay::text_width(&when, 8.0 * u) - 8.0 * u), [from, t + 18.0 * u], Align::Left, 9.0 * u, ink);
            o.text(&cut(&mail.subject, 8.5 * u, end - from), [from, t + 35.0 * u], Align::Left, 8.5 * u, faint);
        }
        for (area, words) in turn.into_iter().flatten().zip(["NEWER", "OLDER"]) {
            button(o, area, words, false, u);
        }
    }

    fn draw_page(&self, o: &mut Overlay, inbox: &Inbox, room: &Room, touch: bool) {
        let (u, [l, t, r, _]) = (room.unit(), room.page());
        let Some(text) = self.text(inbox, room) else { return };
        if !room.two() {
            paper(o, room.page(), u);
        }
        let (x, wide) = (l + 10.0 * u, r - l - 20.0 * u);
        let mut y = t + 20.0 * u;
        for line in &text.title {
            o.text(line, [x, y], Align::Left, 11.0 * u, INK);
            y += 17.0 * u;
        }
        for line in &text.heads {
            o.text(&cut(line, 8.0 * u, wide - 100.0 * u), [x, y], Align::Left, 8.0 * u, FAINT);
            y += 13.0 * u;
        }
        o.text(&text.sent, [r - 10.0 * u, y - 13.0 * u], Align::Right, 8.0 * u, FAINT);
        o.line([x, y - 4.0 * u], [r - 10.0 * u, y - 4.0 * u], u, FAINT);
        let (size, pitch) = (LETTER * u * text.size, PITCH * u * text.size);
        for (i, line) in text.lines.iter().enumerate() {
            o.text(line, [x, text.top + i as f32 * pitch + size], Align::Left, size, INK);
        }
        let acts = self.acts(inbox);
        for (i, (area, (words, _))) in Office::flow(&acts, room).into_iter().zip(&acts).enumerate() {
            button(o, area, words, self.at == At::Page && i == self.button && !touch, u);
        }
    }

    fn draw_keys(&self, o: &mut Overlay, room: &Room, touch: bool) {
        let u = room.unit();
        let ([l, t, r, b], keys) = room.keys();
        paper(o, [l, t, r, b - 2.0 * u], u);
        let words = format!("{}_", self.search.as_deref().unwrap_or(""));
        o.text(&words, [l + 10.0 * u, t + 19.0 * u], Align::Left, (LETTER * u).min((r - l - 20.0 * u) / Overlay::text_width(&words, 1.0)), INK);
        for (i, area) in keys.into_iter().enumerate() {
            let small = LETTERS.get(i).map(|b| char::from(*b).to_string());
            button(o, area, small.as_deref().unwrap_or_else(|| WIDE_KEYS[i - LETTERS.len()]), i == self.key && !touch, u);
        }
    }
}

struct Text {
    title: Vec<String>,
    heads: Vec<String>,
    /// When, beside the last of those.
    sent: String,
    lines: Vec<String>,
    /// 1 when all of it fits as large as it should be.
    size: f32,
    top: f32,
}

/// What of a message, or of its attachments, is too long for this, if anything is.
#[cfg(not(target_arch = "wasm32"))]
pub fn too_long(inbox: &Inbox, key: Key, room: &Room) -> Option<String> {
    let mail = inbox.mail(key);
    let parts = core::iter::once(None).chain((0..mail.attachments.len()).map(Some));
    // With as many buttons as it can have.
    parts
        .filter(|part| {
            let office = Office { open: Some((key, *part)), ..Default::default() };
            office.text(inbox, room).is_some_and(|t| t.size < 1.0)
        })
        .map(|part| part.map_or_else(|| mail.id.clone(), |i| format!("{}/{}", mail.id, mail.attachments[i].id)))
        .next()
}

fn cut(words: &str, size: f32, wide: f32) -> String {
    if Overlay::text_width(words, size) <= wide {
        return words.into();
    }
    let mut words: String = words.into();
    while !words.is_empty() && Overlay::text_width(&words, size) + 2.0 * size > wide {
        words.pop();
    }
    words.trim_end().to_string() + ".."
}

fn paper(o: &mut Overlay, [l, t, r, b]: Area, u: f32) {
    o.panel([l, t], [r - l, b - t], 0.0, DARK);
    o.panel([l + u, t + u], [r - l - 2.0 * u, b - t - 2.0 * u], 0.0, PAPER);
}

/// A grey one with a light edge above and a dark one below.
fn button(o: &mut Overlay, [l, t, r, b]: Area, words: &str, lit: bool, u: f32) {
    let (w, h) = (r - l - 2.0 * u, b - t - 2.0 * u);
    let (x, y) = (l + u, t + u);
    o.panel([x, y], [w, h], 0.0, DARK);
    o.panel([x, y], [w - u, h - u], 0.0, LIGHT);
    o.panel([x + u, y + u], [w - 2.0 * u, h - 2.0 * u], 0.0, if lit { LIT } else { FACE });
    let size = (LETTER * u).min((w - 6.0 * u) / Overlay::text_width(words, 1.0));
    o.text(words, [(l + r) * 0.5, (t + b + size) * 0.5], Align::Middle, size, if lit { WHITE } else { INK });
}

#[cfg(test)]
mod tests {
    use super::super::{mail::pack, stepless};
    use super::*;

    const SOFA_ROOM: Room = Room { glass: None, wide: 1920.0 };
    fn upright() -> Room {
        Room { glass: Some(Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] }), wide: 390.0 / 844.0 * HEIGHT }
    }
    fn lying() -> Room {
        Room { glass: Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }), wide: 844.0 / 390.0 * HEIGHT }
    }
    fn begin(without_chore: bool) -> (Inbox, Office) {
        let text = if without_chore { stepless().replace("must: yes\n", "") } else { stepless() };
        let mut inbox = Inbox { days: pack(&text).expect("it is sound").days, ..Default::default() };
        let office = Office::new(&mut inbox);
        (inbox, office)
    }
    const CHOOSE: Presses = Presses { up: false, down: false, left: false, right: false, choose: true, back: false };
    fn press(o: &mut Office, i: &mut Inbox, keys: &str) -> Did {
        let mut did = Did::Nothing;
        for k in keys.chars() {
            let p = Presses { up: k == 'u', down: k == 'd', left: k == 'l', right: k == 'r', choose: k == 'x', back: k == 'b' };
            did = o.obey(i, p, None, &SOFA_ROOM);
        }
        did
    }
    fn shown(o: &Office, i: &Inbox) -> String {
        o.open.map_or(String::new(), |(k, _)| i.mail(k).id.clone())
    }

    #[test]
    fn a_day_is_one_press() {
        let (mut inbox, mut office) = begin(true);
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Fly(Go::Low));
        assert!(inbox.list(None).iter().all(|k| !inbox.has("opened", *k)));
        inbox.set_off();
        inbox.passes(61.0);
        Office::new(&mut inbox);
        assert_eq!(inbox.day(), 2);
    }

    #[test]
    fn a_chore_is_one_more() {
        let (mut inbox, mut office) = begin(false);
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Chose);
        assert_eq!(shown(&office, &inbox), "training");
        // Away from it, and it comes again.
        press(&mut office, &mut inbox, "bb");
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Chose);
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Fly(Go::Low));
        inbox.set_off();
        inbox.passes(61.0);
        assert_eq!(press(&mut Office::new(&mut inbox), &mut inbox, "x"), Did::Fly(Go::Gravel));
    }

    #[test]
    fn a_chore_with_nothing_to_answer_is_one_more_too() {
        let text = stepless().replace("replies: Complete > trained-ladder\n", "");
        let mut inbox = Inbox { days: pack(&text).expect("it is sound").days, ..Default::default() };
        let mut office = Office::new(&mut inbox);
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Chose);
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Fly(Go::Low));
    }

    #[test]
    fn a_chore_done_from_the_list_is_done() {
        let (mut inbox, mut office) = begin(false);
        // It came first, so it is the last in the list.
        press(&mut office, &mut inbox, "ddddddx");
        assert_eq!(shown(&office, &inbox), "training");
        assert!(office.acts(&inbox).iter().all(|(_, a)| *a != Act::Delete), "it cannot be thrown away");
        press(&mut office, &mut inbox, "lx");
        press(&mut office, &mut inbox, "bb");
        assert_eq!(press(&mut office, &mut inbox, "x"), Did::Fly(Go::Low));
    }

    #[test]
    fn answering_and_deleting() {
        let (mut inbox, mut office) = begin(true);
        press(&mut office, &mut inbox, "dx");
        assert_eq!(shown(&office, &inbox), "fridge");
        let key = office.open.expect("open").0;
        press(&mut office, &mut inbox, "lllx");
        assert!(inbox.has("answered", key) && inbox.did("claimed", 1));
        assert_eq!(office.acts(&inbox).len(), 2, "only once");
        press(&mut office, &mut inbox, "lx");
        assert!(inbox.has("deleted", key) && !office.list.contains(&key));
        assert_eq!(office.at, At::List);
    }

    #[test]
    fn every_page_can_be_left_with_back() {
        let (mut inbox, mut office) = begin(true);
        for keys in ["", "d", "dx", "dddx", "rx", "rxx", "rxxb", "rx"] {
            press(&mut office, &mut inbox, keys);
            let leaves = (0..8).any(|_| press(&mut office, &mut inbox, "b") == Did::Leave);
            assert!(leaves, "{keys}");
        }
    }

    #[test]
    fn words_are_found() {
        let (mut inbox, mut office) = begin(true);
        press(&mut office, &mut inbox, "rx");
        for letter in "Lakx".chars().chain(['\u{8}', 'e']) {
            office.write(letter, &inbox);
        }
        assert_eq!(office.search.as_deref(), Some("LAKE"));
        assert_eq!(office.list.len(), 1, "it is in the attachment");
        // Enter is DONE after writing, and then the first one found.
        press(&mut office, &mut inbox, "xx");
        assert_eq!(shown(&office, &inbox), "van");
        assert!(!office.writes());
        // Every key can be got to from the first, and the lit one is what is written.
        press(&mut office, &mut inbox, "bbbx");
        press(&mut office, &mut inbox, "rrdxrxdddx");
        assert_eq!(office.search.as_deref(), Some("L"));
    }

    #[test]
    fn a_finger_does_all_of_it() {
        for room in [upright(), lying()] {
            let (mut inbox, mut office) = begin(false);
            let mid = |[l, t, r, b]: Area| [(l + r) * 0.5, (t + b) * 0.5];
            let tap = |o: &mut Office, i: &mut Inbox, a: Area| o.obey(i, CHOOSE, Some(mid(a)), &room);
            let fridge = office.rows(&room).1[0];
            tap(&mut office, &mut inbox, fridge);
            assert_eq!(shown(&office, &inbox), "fridge");
            let answer = Office::flow(&office.acts(&inbox), &room)[0];
            tap(&mut office, &mut inbox, answer);
            assert!(inbox.did("claimed", 1));
            tap(&mut office, &mut inbox, room.bar()[1]);
            for letter in b"KEY" {
                tap(&mut office, &mut inbox, room.keys().1[usize::from(letter - b'A')]);
            }
            tap(&mut office, &mut inbox, room.keys().1[DONE]);
            assert_eq!(office.list.len(), 1);
            tap(&mut office, &mut inbox, room.bar()[2]);
            assert_eq!(tap(&mut office, &mut inbox, room.bar()[0]), Did::Chose);
            let complete = Office::flow(&office.acts(&inbox), &room)[0];
            assert_eq!(tap(&mut office, &mut inbox, complete), Did::Fly(Go::Low));
        }
    }

    #[test]
    fn a_year_of_mail_is_turned_over() {
        let one = stepless().split("== day 2").next().expect("a day").trim_start_matches("== sample\n== day 1").replace("must: yes\n", "");
        let text: String = (1..=60).map(|d| format!("== day {d}{one}\n")).collect();
        for room in [SOFA_ROOM, upright(), lying()] {
            let mut inbox = Inbox { days: pack(&text).expect("sound").days, day: 60, ..Default::default() };
            let mut office = Office::new(&mut inbox);
            assert_eq!(office.list.len(), 240);
            let mut seen = std::collections::BTreeSet::new();
            loop {
                let (first, rows, turn) = office.rows(&room);
                seen.extend(first..first + rows.len());
                let [l, t, r, b] = turn.expect("there are more")[1];
                if office.obey(&mut inbox, CHOOSE, Some([(l + r) * 0.5, (t + b) * 0.5]), &room) != Did::Moved {
                    break;
                }
            }
            assert_eq!(seen.len(), 240);
        }
    }

    #[test]
    fn it_stays_on_the_screen() {
        for (display, room) in [((1920, 1080), SOFA_ROOM), ((1280, 960), Room { glass: None, wide: 1440.0 }), ((780, 1688), upright()), ((1688, 780), lying())] {
            for keys in ["", "x", "d", "dx", "dddx", "dddxlx", "dddxllx", "rx", "rxxxxxxxxxxxxxxxxxxxxxxxxxxxx"] {
                let (mut inbox, mut office) = begin(false);
                press(&mut office, &mut inbox, keys);
                let mut o = Overlay::new(display);
                office.draw(&mut o, &inbox, &room, false);
                let [l, t, r, b] = o.bounds();
                assert!(l >= -0.1 && t >= -0.1 && r <= display.0 as f32 + 0.1 && b <= display.1 as f32 + 0.1, "{display:?} {keys} {:?}", o.bounds());
            }
            // Fingers get what they need.
            if let Some(g) = room.glass {
                let (_, office) = begin(false);
                let all = room.bar().into_iter().chain(office.rows(&room).1).chain(room.keys().1);
                assert!(all.into_iter().all(|[l, t, r, b]| (r - l) / g.unit() >= 40.0 && (b - t) / g.unit() >= 43.9));
            }
        }
    }
}
