//! The page of everything there is to fly: groups on one side, and beside them what is in the one that is lit. The same
//! for both countries, because the game goes to the right one by itself. Each thing is in one place.
//!
//! A new thing to do is a [`Go`], and a line in the [`Group`] it belongs to.

use crate::career::Career;
use crate::craft::Craft;
use crate::crew::page::badge;
use crate::glass::{Glass, under};
use crate::hud::{CARD, GREEN, QUIET, SAFE, Shown, WHITE};
use crate::menu::{Go, Presses};
use crate::when::When;
use guns_core::{Device, DeviceInput};
use guns_render::guns_world::{Map, maps};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    /// The easiest first, and first of all for somebody new.
    #[default]
    Missions,
    /// Nothing to do: only what is flown, where from and on what day.
    About,
    ForTwo,
    School,
    Helicopter,
    Ground,
}

/// One line of a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Fly(Go),
    /// Which light the photographs are taken in.
    Light,
    /// Fly what the lines below it say.
    Here,
    In,
    Over,
    From,
    Day,
}

/// Lines that there is room for on a television.
const MOST: usize = 9;

/// A place to fly about from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Valley,
    Elmendorf,
    Palmer,
}

/// Every way to begin with nothing to do. What flies it is the [`Go`]'s own affair.
const STARTS: [(Go, Place, &str); 16] = [
    (Go::About, Place::Valley, "IN THE AIR"),
    (Go::TakeOff, Place::Valley, "THE RUNWAY"),
    (Go::Ramp, Place::Valley, "THE RAMP"),
    (Go::StraightIn, Place::Valley, "THE WAY IN TO LAND"),
    (Go::KnikArm, Place::Elmendorf, "IN THE AIR"),
    (Go::TakeOff24, Place::Elmendorf, "RUNWAY 24"),
    (Go::TakeOff06, Place::Elmendorf, "RUNWAY 06"),
    (Go::Ramp06, Place::Elmendorf, "THE RAMP"),
    (Go::Break24, Place::Elmendorf, "THE OVERHEAD, 24"),
    (Go::Break06, Place::Elmendorf, "THE OVERHEAD, 06"),
    (Go::Palmer, Place::Palmer, "THE WAY IN TO LAND"),
    (Go::SchoolAbout, Place::Valley, "IN THE AIR"),
    (Go::SchoolOff, Place::Valley, "THE RUNWAY"),
    (Go::SchoolOverhead, Place::Valley, "THE OVERHEAD"),
    (Go::SchoolStraightIn, Place::Valley, "THE WAY IN TO LAND"),
    (Go::Hover, Place::Valley, "BESIDE THE RUNWAY"),
];

impl Group {
    pub const ALL: [Group; 6] = [Group::Missions, Group::About, Group::ForTwo, Group::School, Group::Helicopter, Group::Ground];

    pub fn name(self) -> &'static str {
        match self {
            Group::Missions => "MISSIONS",
            Group::About => "FLY ABOUT",
            Group::ForTwo => "FOR TWO",
            Group::School => "SCHOOL",
            Group::Helicopter => "HELICOPTER",
            Group::Ground => "GROUND",
        }
    }
    fn does(self) -> &'static str {
        match self {
            Group::Missions => "ONE JOB EACH, AND HOW IT WENT AT THE END",
            Group::About => "PICK THE AIRCRAFT, THE PLACE AND WHERE YOU BEGIN",
            Group::ForTwo => "TWO PEOPLE AT ONE SCREEN",
            Group::School => "LAND, LOOP AND JOIN UP, A STEP AT A TIME",
            Group::Helicopter => "HOVER, LAND WHERE THERE IS NO RUNWAY, LIFT PEOPLE",
            Group::Ground => "ON FOOT AND ON WHEELS, AT ELMENDORF AND OUT OF ITS GATES",
        }
    }

    /// What is in it. A phone is held by one person, and two of the things for two need a screen for both.
    fn things(self, phone: bool) -> &'static [Go] {
        match self {
            Group::Missions => &[Go::Photographs, Go::Duel, Go::Low, Go::Flypast, Go::Gravel, Go::Push, Go::Trail],
            Group::About => &[],
            Group::ForTwo if phone => &[Go::Back, Go::NoRadio],
            Group::ForTwo => &[Go::Crew, Go::Back, Go::Pair, Go::NoRadio],
            Group::School => &[Go::Land, Go::SchoolFollow, Go::Follow, Go::Lead, Go::Loop, Go::Closed, Go::First],
            Group::Helicopter => &[Go::Still, Go::Clearing, Go::Ship, Go::Rescue, Go::Lift, Go::Dusk, Go::Snow, Go::Auto],
            Group::Ground => &[Go::Errand, Go::Drone, Go::Drive, Go::Tow],
        }
    }

    pub fn of(go: Go) -> Group {
        Group::ALL.into_iter().find(|g| g.things(false).contains(&go)).unwrap_or(Group::About)
    }
}

/// The page, while it is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chooser {
    pub group: Group,
    /// Among the things in it, and not yet among the groups.
    pub inside: bool,
    /// Which of them is lit.
    pub lit: usize,
    /// What the lines of [`Group::About`] say.
    start: Go,
    phone: bool,
    /// The country that is here now: anything in the other has to be fetched.
    here: &'static Map,
    /// How many people hold something.
    people: usize,
}

/// What a press on the page did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Nothing,
    Moved,
    /// Something is chosen or changed.
    Did(Line),
    Close,
}

/// Where everything is, in overlay units: left, top, right, bottom.
struct Places {
    groups: Vec<[f32; 4]>,
    lines: Vec<[f32; 4]>,
}

fn craft_name(craft: Craft) -> &'static str {
    match craft {
        Craft::Raptor => "F-22",
        Craft::Swift => "TRAINER",
        Craft::Heron => "HELICOPTER",
        Craft::Cub => "SMALL AEROPLANE",
    }
}
/// What the player is in. Not everything is an aircraft that somebody flies.
fn vehicle(go: Go) -> &'static str {
    match go {
        Go::Drive => "TUG OR TRUCK",
        Go::Tow => "TUG",
        Go::Back => "C-17",
        _ => craft_name(go.craft()),
    }
}
fn country(map: &Map) -> &'static str {
    if *map == maps::ALASKA { "ALASKA" } else { "THE VALLEY" }
}

impl Chooser {
    /// Open it where the player last was, or at the beginning.
    pub fn new(last: Option<Go>, here: &'static Map, phone: bool, people: usize) -> Chooser {
        let start = last.filter(|go| STARTS.iter().any(|s| s.0 == *go)).unwrap_or(if here.northern { Go::KnikArm } else { Go::About });
        let group = last.map_or(Group::default(), Group::of);
        let mut at = Chooser { group, inside: false, lit: 0, start, phone, here, people };
        at.lit = at.lines().iter().position(|l| last.is_some_and(|go| *l == Line::Fly(go))).unwrap_or(0);
        at
    }

    pub fn lines(&self) -> Vec<Line> {
        match self.group {
            Group::About => {
                let mut all = vec![Line::Here, Line::In, Line::Over, Line::From];
                if self.start.map().northern {
                    all.push(Line::Day);
                }
                all
            }
            group => {
                let mut all: Vec<Line> = group.things(self.phone).iter().map(|go| Line::Fly(*go)).collect();
                if group == Group::Missions {
                    all.insert(1, Line::Light);
                }
                all
            }
        }
    }

    /// What a line would fly, if it flies anything.
    pub fn flies(&self, line: Line) -> Option<Go> {
        match line {
            Line::Fly(go) => Some(go),
            Line::Here => Some(self.start),
            _ => None,
        }
    }

    fn at(&self) -> (Go, Place, &'static str) {
        STARTS.into_iter().find(|s| s.0 == self.start).unwrap_or(STARTS[0])
    }

    /// The next aircraft, place or beginning, with as much of the rest as there is for it.
    fn turn(&mut self, line: Line, by: i32) {
        let now = self.at();
        let craft = |s: &(Go, Place, &str)| s.0.craft();
        let next = |all: Vec<usize>, now: usize| all[(now as i32 + by).rem_euclid(all.len() as i32) as usize];
        // The first of each kind stands for it.
        let kinds = |same: &dyn Fn(usize, usize) -> bool, of: &dyn Fn(usize) -> bool| -> Vec<usize> {
            (0..STARTS.len()).filter(|i| of(*i) && !(0..*i).any(|j| of(j) && same(*i, j))).collect()
        };
        let (all, same): (Vec<usize>, Box<dyn Fn(usize) -> bool>) = match line {
            Line::In => (kinds(&|i, j| craft(&STARTS[i]) == craft(&STARTS[j]), &|_| true), Box::new(move |i| craft(&STARTS[i]) == craft(&now))),
            Line::Over => (kinds(&|i, j| STARTS[i].1 == STARTS[j].1, &|i| craft(&STARTS[i]) == craft(&now)), Box::new(move |i| STARTS[i].1 == now.1)),
            Line::From => (kinds(&|_, _| false, &|i| craft(&STARTS[i]) == craft(&now) && STARTS[i].1 == now.1), Box::new(move |i| STARTS[i].0 == now.0)),
            _ => return,
        };
        let which = all.iter().position(|i| same(*i)).unwrap_or(0);
        let to = STARTS[next(all, which)];
        let alike = |s: &&(Go, Place, &str)| craft(s) == craft(&to) && (line == Line::In || s.1 == to.1);
        let score = |s: &&(Go, Place, &str)| (s.1 == now.1) as u8 * 2 + (s.2 == now.2) as u8;
        self.start = match line {
            Line::From => to.0,
            // The first of the best.
            _ => STARTS.iter().filter(alike).rev().max_by_key(score).map_or(to.0, |s| s.0),
        };
        self.lit = self.lit.min(self.lines().len() - 1);
    }

    /// Move or choose, with buttons, keys or a stick.
    pub fn press(&mut self, p: Presses) -> Press {
        let count = if self.inside { self.lines().len() } else { Group::ALL.len() };
        let was = if self.inside { self.lit } else { self.group as usize };
        let mut at = was;
        if p.up {
            at = at.saturating_sub(1);
        }
        if p.down {
            at = (at + 1).min(count - 1);
        }
        if self.inside {
            self.lit = at;
        } else if at != was {
            (self.group, self.lit) = (Group::ALL[at], 0);
        }
        let turns = self.inside && matches!(self.lines()[self.lit], Line::In | Line::Over | Line::From | Line::Day | Line::Light);
        if self.inside && (p.back || p.left && !turns) {
            self.inside = false;
            return Press::Moved;
        }
        if p.back {
            return Press::Close;
        }
        if !self.inside && (p.choose || p.right) {
            self.inside = true;
            return Press::Moved;
        }
        if self.inside && (p.choose || turns && (p.left || p.right)) {
            let line = self.lines()[self.lit];
            self.turn(line, if p.left { -1 } else { 1 });
            return Press::Did(line);
        }
        if at == was { Press::Nothing } else { Press::Moved }
    }

    /// A finger came down on it.
    pub fn touch(&mut self, g: &Glass, wide: f32, input: &DeviceInput) -> Press {
        let places = on_glass(g, wide, Group::ALL.len(), self.lines().len());
        let on = |all: &[[f32; 4]]| all.iter().position(|a| under(a, wide, input));
        if let Some(i) = on(&places.groups) {
            (self.group, self.lit, self.inside) = (Group::ALL[i], 0, false);
            return Press::Moved;
        }
        let Some(i) = on(&places.lines) else { return Press::Close };
        self.lit = i;
        let line = self.lines()[i];
        self.turn(line, 1);
        Press::Did(line)
    }

    /// The same on a television or a computer. A narrow window has room for one of the two at a time.
    fn on_screen(&self, wide: f32) -> (Places, [f32; 4]) {
        const ROW: f32 = 62.0;
        const FOOT: f32 = 118.0;
        let (lines, groups) = (self.lines().len(), Group::ALL.len());
        let both = wide > 1_300.0;
        let across = if both { (wide - 2.0 * SAFE).min(1_240.0) } else { (wide - 40.0).min(760.0) };
        // As tall for one group as for another, so that nothing jumps about.
        let tall = MOST as f32 * ROW + 40.0 + FOOT;
        let (x, y) = ((wide - across) * 0.5, (HEIGHT - tall) * 0.5);
        let column = |x: f32, across: f32, count: usize| (0..count).map(|i| [x, y + 20.0 + ROW * i as f32, x + across, y + 20.0 + ROW * (i + 1) as f32]).collect();
        let side = if both { 360.0 } else { 0.0 };
        let places = Places {
            groups: if both || !self.inside { column(x, if both { side } else { across }, groups) } else { Vec::new() },
            lines: if both || self.inside { column(x + side, across - side, lines) } else { Vec::new() },
        };
        (places, [x, y, x + across, y + tall])
    }

    fn name(&self, line: Line, learner: bool, when: When, career: &Career) -> String {
        let (go, place, from) = self.at();
        let place = match place {
            Place::Valley => "THE VALLEY",
            Place::Elmendorf => "ELMENDORF",
            Place::Palmer => "PALMER",
        };
        match line {
            Line::Fly(go) => go.name(learner).into(),
            Line::Light => career.light_line(),
            Line::Here => "FLY".into(),
            Line::In => format!("IN: {}", craft_name(go.craft())),
            Line::Over => format!("OVER: {place}"),
            Line::From => format!("FROM: {from}"),
            Line::Day => when.name().into(),
        }
    }

    /// What the player does there, in one plain line.
    fn does(&self, line: Line) -> &'static str {
        match line {
            Line::Fly(go) => go.does(),
            Line::Light => "THE LIGHT THE PICTURES ARE TAKEN IN",
            Line::Here => "NOTHING TO DO BUT FLY",
            _ if self.phone => "TAP FOR ANOTHER",
            _ => "LEFT AND RIGHT CHANGE IT",
        }
    }

    fn wants_two(&self, line: Option<Line>) -> bool {
        match line {
            Some(Line::Fly(go)) => go.takes_two(),
            Some(_) => false,
            None => self.group == Group::ForTwo,
        }
    }

    /// Under that: what it is flown in and where, or who else is wanted.
    fn also(&self, line: Option<Line>) -> String {
        if self.wants_two(line) {
            return if self.phone {
                "THE COMPUTER IS THE OTHER ONE".into()
            } else if self.people > 1 {
                "PLAYER 2 IS HERE".into()
            } else if line == Some(Line::Fly(Go::Tow)) {
                "BETTER WITH A SECOND CONTROLLER: SOMEBODY TO WATCH THE WING".into()
            } else {
                "WANTS A SECOND CONTROLLER. WITHOUT ONE, THE COMPUTER IS THE OTHER".into()
            };
        }
        let Some(go) = line.and_then(|l| self.flies(l)) else { return String::new() };
        let fetched = if go.map() == self.here { "" } else { ". IT TAKES A MOMENT TO FETCH" };
        format!("{}, {}{fetched}", vehicle(go), country(go.map()))
    }

    fn is_new(&self, line: Line, career: &Career) -> bool {
        matches!(line, Line::Fly(go) if !career.has_tried(go))
    }

    /// What is on it by a plain name, for whoever tests the game by pressing on it: the name, what it says, where it is on
    /// glass, whether it is lit, and whether it is a group.
    pub fn told(&self, glass: Option<&Glass>, wide: f32, learner: bool, when: When, career: &Career) -> Vec<crate::app::Told> {
        let places = glass.map(|g| on_glass(g, wide, Group::ALL.len(), self.lines().len()));
        let of = |all: Option<&Vec<[f32; 4]>>, i: usize| all.and_then(|a| a.get(i)).copied();
        let groups = Group::ALL.into_iter().enumerate().map(|(i, g)| crate::app::Told {
            name: g.name().to_lowercase(),
            says: g.name().into(),
            area: of(places.as_ref().map(|p| &p.groups), i),
            lit: g == self.group,
            column: 0,
        });
        let lines = self.lines().into_iter().enumerate().map(|(i, l)| crate::app::Told {
            name: match l {
                Line::Fly(go) => go.word().unwrap_or_default().into(),
                l => format!("{l:?}").to_lowercase(),
            },
            says: if l == Line::Here { self.start.word().unwrap_or_default().into() } else { self.name(l, learner, when, career) },
            area: of(places.as_ref().map(|p| &p.lines), i),
            lit: i == self.lit,
            column: 1,
        });
        groups.chain(lines).collect()
    }
}

/// The groups down one side, or over the rest when the phone is held upright.
fn on_glass(g: &Glass, wide: f32, groups: usize, many: usize) -> Places {
    let u = g.unit();
    let [left, top, right, bottom] = g.clear(wide);
    let gap = 12.0 * u;
    let column = |x: f32, across: f32, top: f32, count: usize, tall: f32| -> Vec<[f32; 4]> { (0..count).map(|i| [x, top + tall * i as f32, x + across, top + tall * (i + 1) as f32]).collect() };
    if wide > HEIGHT {
        let across = (right - left).min(760.0 * u);
        let x = (left + right - across) * 0.5;
        let tall = |count: usize| (52.0 * u).min((bottom - top) / count as f32);
        let side = across * 0.27;
        let start = |count: usize| (top + bottom - tall(count) * count as f32) * 0.5;
        // Beside the groups from the top, and from higher up only when there are more of them.
        let first = start(groups);
        let lines = column(x + side + gap, across - side - gap, first.min(start(many)), many, tall(many));
        return Places { groups: column(x, side, first, groups, tall(groups)), lines };
    }
    let (rows, tall) = (groups.div_ceil(2), 48.0 * u);
    let across = (right - left - gap) * 0.5;
    let above = (0..groups).map(|i| [left + (across + gap) * (i % 2) as f32, top + tall * (i / 2) as f32]).map(|[x, y]| [x, y, x + across, y + tall]).collect();
    let first = top + tall * rows as f32 + 2.0 * gap;
    let high = (58.0 * u).min((bottom - first) / many as f32);
    Places { groups: above, lines: column(left, right - left, first, many, high) }
}

/// A small spot beside whatever has not been flown yet.
fn spot(o: &mut Overlay, [x, y]: [f32; 2], size: f32) {
    o.panel([x - size * 0.5, y - size * 0.5], [size; 2], size * 0.5, GREEN);
}

/// Two people, the second only a place while nobody has it.
fn two(o: &mut Overlay, [right, y]: [f32; 2], size: f32, here: bool) {
    badge(o, [right - size * 1.75, y], Some(0), false, size);
    badge(o, [right - size * 0.5, y], Some(1), !here, size);
}

pub fn draw(o: &mut Overlay, s: &Shown, at: &Chooser) {
    let (places, [l, t, r, b]) = at.on_screen(o.width);
    o.panel([l, t], [r - l, b - t], 16.0, [CARD[0], CARD[1], CARD[2], 0.86]);
    let career = s.album.0;
    let mark = |o: &mut Overlay, [l, t, _, b]: [f32; 4]| o.line([l + 20.0, t + 14.0], [l + 20.0, b - 14.0], 5.0, GREEN);
    let write = |o: &mut Overlay, words: &str, x: f32, y: f32, most: f32, size: f32, ink: Ink| {
        o.text(words, [x, y], Align::Left, size.min(most / Overlay::text_width(words, 1.0).max(1.0)), ink);
    };
    for (group, area) in Group::ALL.into_iter().zip(&places.groups) {
        let lit = group == at.group;
        if lit && !at.inside {
            mark(o, *area);
        }
        write(o, group.name(), area[0] + 44.0, area[3] - 20.0, area[2] - area[0] - 60.0, 27.0, if lit { WHITE } else { QUIET });
    }
    if let (Some(first), true) = (places.lines.first(), !places.groups.is_empty()) {
        o.line([first[0], t + 28.0], [first[0], b - 132.0], 2.0, [QUIET[0], QUIET[1], QUIET[2], 0.35]);
    }
    let lines = at.lines();
    for (i, (line, area)) in lines.iter().zip(&places.lines).enumerate() {
        let lit = at.inside && i == at.lit;
        if lit {
            mark(o, *area);
        }
        let y = (area[1] + area[3]) * 0.5;
        if at.is_new(*line, career) {
            spot(o, [area[0] + 46.0, y], 11.0);
        }
        let people = if at.wants_two(Some(*line)) { 90.0 } else { 0.0 };
        write(o, &at.name(*line, s.learn.learner, s.settings.when, career), area[0] + 68.0, area[3] - 20.0, area[2] - area[0] - 100.0 - people, 26.0, if lit { WHITE } else { QUIET });
        if people > 0.0 {
            two(o, [area[2] - 28.0, y], 34.0, at.people > 1);
        }
    }
    let line = at.inside.then(|| lines[at.lit]);
    let does = line.map_or(at.group.does(), |l| at.does(l));
    write(o, does, l + 44.0, b - 74.0, r - l - 88.0, 24.0, WHITE);
    let also = if line.is_none() && !at.wants_two(None) { "THE SPOT MARKS WHAT YOU HAVE NOT TRIED".to_string() } else { at.also(line) };
    if at.group != Group::About || at.inside {
        write(o, &also, l + 44.0, b - 34.0, r - l - 88.0, 22.0, QUIET);
    }
}

/// On a phone every line says what it is, because a finger lights nothing first.
pub fn draw_on_glass(o: &mut Overlay, s: &Shown, g: &Glass, at: &Chooser) {
    const PRESSED: Ink = [0.06, 0.16, 0.12, 0.95];
    let places = on_glass(g, o.width, Group::ALL.len(), at.lines().len());
    let (u, career, held) = (g.unit(), s.album.0, s.device != Device::Touch);
    let gap = 2.5 * u;
    let write = |o: &mut Overlay, words: &str, x: f32, y: f32, most: f32, size: f32, ink: Ink| {
        o.text(words, [x, y], Align::Left, size.min(most / Overlay::text_width(words, 1.0).max(1.0)), ink);
    };
    for (group, [l, t, r, b]) in Group::ALL.into_iter().zip(places.groups) {
        let open = group == at.group;
        o.panel([l, t + gap], [r - l, b - t - 2.0 * gap], 10.0 * u, if open { PRESSED } else { CARD });
        write(o, group.name(), l + 12.0 * u, (t + b + 11.0 * u) * 0.5, r - l - 20.0 * u, 11.0 * u, if held && open && !at.inside { GREEN } else if open { WHITE } else { QUIET });
    }
    if at.wants_two(None) && let Some([l, _, r, b]) = places.lines.last() {
        o.panel([*l, *b + gap], [r - l, 26.0 * u], 10.0 * u, CARD);
        write(o, &at.also(None), l + 24.0 * u, b + gap + 17.0 * u, r - l - 34.0 * u, 8.5 * u, QUIET);
    }
    for (i, (line, [l, t, r, b])) in at.lines().into_iter().zip(places.lines).enumerate() {
        o.panel([l, t + gap], [r - l, b - t - 2.0 * gap], 10.0 * u, CARD);
        let ink = if held && at.inside && i == at.lit { GREEN } else { WHITE };
        let (x, most, middle) = (l + 24.0 * u, r - l - 34.0 * u, (t + b) * 0.5);
        if at.is_new(line, career) {
            spot(o, [l + 13.0 * u, middle - 5.0 * u], 5.0 * u);
        }
        write(o, &at.name(line, s.learn.learner, s.settings.when, career), x, middle - 0.5 * u, most, 11.0 * u, ink);
        write(o, at.does(line), x, middle + 12.0 * u, most, 8.5 * u, QUIET);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(group: Group) -> Chooser {
        Chooser { group, ..Chooser::new(None, &maps::CANYON, false, 1) }
    }

    /// Each of them once, and nothing left out.
    #[test]
    fn everything_is_in_one_place() {
        for go in Go::all().filter(|g| *g != Go::Day) {
            let groups = Group::ALL.iter().filter(|g| g.things(false).contains(&go)).count();
            let starts = STARTS.iter().filter(|s| s.0 == go).count();
            assert_eq!(groups + starts, 1, "{go:?}");
        }
    }

    /// From any beginning every other can be had by turning the lines, and nothing is ever offered that is not there.
    #[test]
    fn every_beginning_can_be_reached() {
        let mut seen = vec![Go::About];
        let mut next = 0;
        while next < seen.len() {
            for line in [Line::In, Line::Over, Line::From] {
                for by in [-1, 1] {
                    let mut c = Chooser { start: seen[next], ..at(Group::About) };
                    c.turn(line, by);
                    if !seen.contains(&c.start) {
                        seen.push(c.start);
                    }
                }
            }
            next += 1;
        }
        assert_eq!(seen.len(), STARTS.len(), "{seen:?}");
        // The aircraft changes and the rest stays, where it can.
        let mut c = Chooser { start: Go::TakeOff, ..at(Group::About) };
        c.turn(Line::In, 1);
        assert_eq!(c.start, Go::SchoolOff);
        c.turn(Line::In, -1);
        assert_eq!(c.start, Go::TakeOff);
        c.turn(Line::Over, 1);
        assert_eq!(c.start, Go::KnikArm);
    }

    #[test]
    fn two_presses_fly_the_first_mission_and_back_goes_out_again() {
        let mut c = at(Group::Missions);
        let press = |what: fn(&mut Presses)| {
            let mut p = Presses::default();
            what(&mut p);
            p
        };
        assert_eq!(c.press(press(|p| p.choose = true)), Press::Moved);
        assert_eq!(c.press(press(|p| p.choose = true)), Press::Did(Line::Fly(Go::Photographs)));
        assert_eq!(c.press(press(|p| p.back = true)), Press::Moved);
        assert_eq!(c.press(press(|p| p.down = true)), Press::Moved);
        assert_eq!(c.group, Group::About);
        assert_eq!(c.press(press(|p| p.right = true)), Press::Moved);
        assert_eq!(c.press(press(|p| p.left = true)), Press::Moved);
        assert_eq!(c.press(press(|p| p.back = true)), Press::Close);
    }

    /// Every line large enough for a finger and inside the glass, whichever way it is held.
    #[test]
    fn a_finger_finds_every_line() {
        for (tall, wide, edges) in [(390.0, 844.0, [47.0, 0.0, 47.0, 21.0]), (844.0, 390.0, [0.0, 47.0, 0.0, 34.0]), (331.0, 667.0, [0.0; 4]), (553.0, 375.0, [0.0; 4])] {
            let g = Glass { tall, edges };
            let (u, across) = (g.unit(), HEIGHT * wide / tall);
            // What there is now, and room for one group more and for one thing more in the longest.
            let most = Group::ALL.iter().map(|g| at(*g).lines().len()).max().unwrap();
            for (groups, lines) in Group::ALL.iter().map(|g| (Group::ALL.len(), Chooser { phone: true, start: Go::KnikArm, ..at(*g) }.lines().len())).chain([(Group::ALL.len() + 1, most + 1)]) {
                let places = on_glass(&g, across, groups, lines);
                assert_eq!((places.groups.len(), places.lines.len()), (groups, lines));
                let all: Vec<_> = places.groups.iter().chain(&places.lines).collect();
                for (i, a) in all.iter().enumerate() {
                    assert!((a[3] - a[1]) / u > 33.0 && (a[2] - a[0]) / u > 90.0, "{wide} {lines} {:?}", a.map(|v| v / u));
                    assert!(a[0] >= 0.0 && a[1] >= 0.0 && a[2] <= across && a[3] <= HEIGHT + 0.1, "{wide} {lines}");
                    assert!(all[..i].iter().all(|b| a[0] >= b[2] - 0.1 || b[0] >= a[2] - 0.1 || a[1] >= b[3] - 0.1 || b[1] >= a[3] - 0.1), "{wide} {lines}");
                }
            }
        }
    }

    /// And on a television, over the line that says what it is.
    #[test]
    fn there_is_room_for_one_more_on_a_television() {
        assert!(Group::ALL.iter().all(|g| at(*g).lines().len() < MOST) && Group::ALL.len() < MOST);
    }

    /// At the size they are meant to be, and not squeezed, where there is most room.
    #[test]
    fn what_it_says_is_short_enough() {
        for go in Go::all() {
            assert!(Overlay::text_width(go.does(), 24.0) < 1_152.0, "{}", go.does());
            assert!(Overlay::text_width(go.name(true), 26.0) < 700.0, "{}", go.name(true));
        }
    }
}
