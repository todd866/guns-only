//! The page of everything there is to fly: three groups on one side, and beside them what is in the one that is lit. The same
//! for both countries, because the game goes to the right one by itself.
//!
//! No list is longer than [`MOST`] lines. What would make one longer waits behind a line of its own, a [`Part`]: one press
//! further, with a way back at the top of it. And near duplicates are one line, an [`One`], that left and right turn.
//!
//! A new thing to do is a [`Go`], and a line in the list it belongs to.

use crate::sheet;
use crate::career::Career;
use crate::craft::Craft;
use crate::crew::page::badge;
use crate::glass::{Glass, under};
use crate::hud::{GREEN, QUIET, SAFE, Shown, WHITE};
use crate::menu::{Go, Presses};
use crate::when::When;
use guns_core::{Device, DeviceInput};
use guns_render::guns_world::{Map, maps};
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    /// What there is to do, what is flown and where from, in the helicopter and on the ground.
    #[default]
    Fly,
    /// With somebody teaching, or a sheet at the end.
    Learn,
    ForTwo,
}

/// One line of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Fly(Go),
    /// A shorter list is behind it: see [`Part`].
    Into(Part),
    /// Near duplicates, one of which is showing: see [`One`].
    One(One),
    /// The top of a shorter list: out of it, to the line that opened it.
    Back,
    Here,
    In,
    Over,
    From,
    Day,
    /// The website's own pages: the kart race, and the game as it was.
    Karts,
    Classic,
}

impl Line {
    /// Left and right change what it says.
    fn turns(self) -> bool {
        matches!(self, Line::In | Line::Over | Line::From | Line::Day | Line::One(_))
    }
}

/// The longest list there is, on a television or on a phone.
const MOST: usize = 8;

/// A shorter list behind a line of [`Group::Fly`], so that no list is long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Nothing to do: only what is flown, where from and on what day.
    About,
    Helicopter,
    Ground,
    Space,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::About, Part::Helicopter, Part::Ground, Part::Space];

    fn name(self) -> &'static str {
        match self {
            Part::About => "FREE FLIGHT",
            Part::Helicopter => "IN THE HELICOPTER",
            Part::Space => "SPACE FLIGHT",
            Part::Ground => "ON THE GROUND",
        }
    }
    /// What it is called by whoever tests the game by pressing on it.
    fn word(self) -> &'static str {
        match self {
            Part::About => "free flight",
            Part::Helicopter => "helicopter",
            Part::Space => "space flight",
            Part::Ground => "ground",
        }
    }
    fn does(self) -> &'static str {
        match self {
            Part::About => "GO WHERE YOU LIKE. CHOOSE THE AIRCRAFT AND THE PLACE",
            Part::Helicopter => "HOVER, LAND WHERE THERE IS NO RUNWAY, LIFT PEOPLE",
            Part::Space => "TRAIN IN ALASKA OR CHOOSE A WORLD TO VISIT",
            Part::Ground => "ON FOOT AND ON WHEELS, AT ELMENDORF AND BEYOND IT",
        }
    }
    /// `day`: over Alaska, where there is a line for the day.
    fn lines(self, day: bool) -> Vec<Line> {
        match self {
            Part::About => [Line::Here, Line::In, Line::Over, Line::From, Line::Fly(Go::Gravel)].into_iter().chain(day.then_some(Line::Day)).collect(),
            Part::Helicopter => vec![
                Line::Fly(Go::Still),
                Line::Fly(Go::Clearing),
                Line::Fly(Go::Ship),
                Line::One(One::Winch),
                Line::Fly(Go::Snow),
                Line::Fly(Go::Auto),
                if day { Line::One(One::Run) } else { Line::Fly(Go::Storm) },
            ],
            Part::Space => vec![Line::Fly(Go::Lunar),Line::Fly(Go::Mars),Line::Fly(Go::Venus),Line::Fly(Go::Astronaut)],
            Part::Ground => vec![Line::Fly(Go::Rally), Line::Fly(Go::Drive), Line::Fly(Go::Derby), Line::Fly(Go::Tow), Line::Fly(Go::Drone), Line::Fly(Go::Errand), Line::Fly(Go::Day)],
        }
    }
}

/// Near duplicates: one line, and left and right turn it to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum One {
    /// Up beside a leader who is turning: in the trainer, in the F-22, and with a person in each jet.
    Join,
    /// Lifting somebody with the winch: by voice, in the dark, and a swimmer.
    Winch,
    /// With other jets: lead somebody, a departure in trail, and the push.
    Formation,
    /// Low down with a job to do: the pylon race, down the river, the flypast at the fair, and past a photographer.
    Sortie,
    /// Once round the pattern at Elmendorf and down, in the F-15EX or the F-16.
    Circuit,
    Run,
}

impl One {
    const ALL: [One; 6] = [One::Join, One::Winch, One::Formation, One::Sortie, One::Circuit, One::Run];

    /// A phone is held by one person, and joining up with a person in each jet needs a screen for both.
    fn things(self, phone: bool) -> &'static [Go] {
        match self {
            One::Join if phone => &[Go::SchoolFollow, Go::Follow],
            One::Join => &[Go::SchoolFollow, Go::Follow, Go::Pair],
            One::Winch => &[Go::Lift, Go::Dusk, Go::Rescue],
            One::Formation => &[Go::Lead, Go::Trail, Go::Push],
            One::Sortie => &[Go::AirRace, Go::Low, Go::Flypast, Go::Photographs],
            One::Run => &[Go::Turnagain, Go::Storm],
            One::Circuit => &[Go::Eagle, Go::Viper],
        }
    }
}

/// A shorter list that is open: behind a line, or the near duplicates of one that a finger came down on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Part(Part),
    One(One),
}

impl List {
    fn name(self) -> &'static str {
        match self {
            List::Part(part) => part.name(),
            List::One(one) => match one {
                One::Join => "JOIN UP",
                One::Winch => "WINCH",
                One::Formation => "FORMATION",
                One::Sortie => "SORTIE",
                One::Circuit => "CIRCUIT",
                One::Run => crate::words::LOW_FLIGHT,
            },
        }
    }
}

/// A place to fly about from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Valley,
    Elmendorf,
    Palmer,
}

/// Every way to begin with nothing to do. What flies it is the [`Go`]'s own affair.
const STARTS: [(Go, Place, &str); 19] = [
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
    (Go::TandemRamp, Place::Elmendorf, "THE RAMP"),
    (Go::TandemArm, Place::Elmendorf, "IN THE AIR"),
    (Go::TandemValley, Place::Valley, "BESIDE THE RUNWAY"),
];

impl Group {
    pub const ALL: [Group; 3] = [Group::Fly, Group::Learn, Group::ForTwo];

    pub fn name(self) -> &'static str {
        match self {
            Group::Fly => "FLY",
            Group::Learn => "LEARN",
            Group::ForTwo => "TWO PLAYERS",
        }
    }
    fn does(self) -> &'static str {
        match self {
            Group::Fly => "FIGHT, FLY ABOUT OR TAKE A JOB",
            Group::Learn => "LAND, LOOP AND JOIN UP, A STEP AT A TIME",
            Group::ForTwo => "SHARE A SCREEN OR LINK MAC AND APPLE TV",
        }
    }

    /// Its own lines. A phone is held by one person, and two of the things for two need a screen for both.
    fn things(self, phone: bool) -> &'static [Line] {
        match self {
            Group::Fly if cfg!(target_arch = "wasm32") => &[
                Line::Fly(Go::Dogfight),
                Line::Into(Part::About),
                Line::One(One::Sortie),
                Line::Fly(Go::HillFire),
                Line::Into(Part::Helicopter),
                Line::Into(Part::Ground),
                Line::Karts,
                Line::Classic,
            ],
            Group::Fly => &[
                Line::Fly(Go::Dogfight),
                Line::Into(Part::About),
                Line::One(One::Sortie),
                Line::Fly(Go::HillFire),
                Line::Fly(Go::Space),
                Line::Into(Part::Helicopter),
                Line::Into(Part::Ground),
                Line::Into(Part::Space),
            ],
            Group::Learn => &[
                Line::Fly(Go::First),
                Line::Fly(Go::Land),
                Line::Fly(Go::Duel),
                Line::One(One::Join),
                Line::One(One::Formation),
                Line::Fly(Go::Loop),
                Line::One(One::Circuit),
                Line::Fly(Go::Closed),
            ],
            Group::ForTwo if phone => &[Line::Fly(Go::Back), Line::Fly(Go::NoRadio)],
            Group::ForTwo if cfg!(target_arch = "wasm32") => &[Line::Fly(Go::Crew), Line::Fly(Go::Back), Line::Fly(Go::NoRadio)],
            Group::ForTwo => &[Line::Fly(Go::MineLink), Line::Fly(Go::SpaceCoop), Line::Fly(Go::SpaceMatch), Line::Fly(Go::Hangar), Line::Fly(Go::Crew), Line::Fly(Go::Back), Line::Fly(Go::NoRadio)],
        }
    }

    /// Whether a line leads to a thing: it flies it, it turns to it, or the thing is behind it.
    fn holds(line: Line, go: Go, phone: bool) -> bool {
        match line {
            Line::Fly(that) => that == go,
            Line::One(one) => one.things(phone).contains(&go),
            Line::Into(part) => part.lines(true).iter().any(|l| match *l {
                Line::Fly(that) => that == go,
                Line::One(one) => one.things(phone).contains(&go),
                _ => false,
            }),
            Line::Here => STARTS.iter().any(|s| s.0 == go),
            _ => false,
        }
    }

    /// Whether one of a group's own lines is the way to a thing. Every way to begin with nothing to do is behind the first list.
    fn leads(line: Line, go: Go) -> bool {
        Group::holds(line, go, false) || line == Line::Into(Part::About) && STARTS.iter().any(|s| s.0 == go)
    }

    /// The group that a thing is reached through.
    pub fn of(go: Go) -> Group {
        Group::ALL.into_iter().find(|g| g.things(false).iter().any(|l| Group::holds(*l, go, false))).unwrap_or(Group::Fly)
    }
}

/// The page, while it is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chooser {
    pub group: Group,
    /// Among the lines of the group, and not yet among the groups.
    pub inside: bool,
    /// Which line is lit.
    pub lit: usize,
    /// A shorter list is open, and the line of the group that opened it.
    within: Option<(List, usize)>,
    /// Which of the near duplicates each line that turns is showing.
    picked: [usize; One::ALL.len()],
    /// What was last flown, so that the page opens at it.
    again: Option<Go>,
    /// What the lines of [`Part::About`] say.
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
        Craft::Raptor => "F-15EX",
        Craft::Swift => "TRAINER",
        Craft::Heron => "HELICOPTER",
        Craft::Gunship => crate::words::TANDEM,
        Craft::Cub => "SMALL AEROPLANE",
        Craft::Pickup => "PICKUP",
    }
}
/// What the player is in. Not everything is an aircraft that somebody flies.
fn vehicle(go: Go) -> &'static str {
    match go {
        Go::Rally => "RALLY CAR",
        Go::Drive => "FREE DRIVE",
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
        let first = if here.northern { Go::KnikArm } else { Go::About };
        let start = last.filter(|go| STARTS.iter().any(|s| s.0 == *go)).unwrap_or(first);
        let group = last.map_or(Group::default(), Group::of);
        let (within, picked) = (None, [0; One::ALL.len()]);
        let mut at = Chooser { group, inside: false, lit: 0, within, picked, again: last, start, phone, here, people };
        // The group's own line for it is lit: the one that flies it, that turns to it, or that has it behind.
        at.picked = std::array::from_fn(|i| One::ALL[i].things(phone).iter().position(|go| Some(*go) == last).unwrap_or(0));
        at.lit = at.lines().iter().position(|l| last.is_some_and(|go| Group::leads(*l, go))).unwrap_or(0);
        at
    }

    /// What is showing: the group's own lines, or the shorter list that is open, whose first line is [`Line::Back`].
    pub fn lines(&self) -> Vec<Line> {
        match self.within.map(|(list, _)| list) {
            Some(List::Part(part)) => std::iter::once(Line::Back).chain(part.lines(self.start.map().northern)).collect(),
            Some(List::One(one)) => {
                std::iter::once(Line::Back).chain(one.things(self.phone).iter().copied().map(Line::Fly)).collect()
            }
            None => self.group.things(self.phone).to_vec(),
        }
    }

    /// What a line would fly, if it flies anything.
    pub fn flies(&self, line: Line) -> Option<Go> {
        match line {
            Line::Fly(go) => Some(go),
            Line::Here => Some(self.start),
            Line::One(one) => Some(self.showing(one)),
            _ => None,
        }
    }

    /// Which of the near duplicates a line is showing.
    fn showing(&self, one: One) -> Go {
        one.things(self.phone)[self.picked[one as usize]]
    }

    fn at(&self) -> (Go, Place, &'static str) {
        STARTS.into_iter().find(|s| s.0 == self.start).unwrap_or(STARTS[0])
    }

    /// Turn a line: out of a shorter list, to the next of the near duplicates, or to another aircraft, place or beginning.
    fn turn(&mut self, line: Line, by: i32) {
        match line {
            Line::Back => {
                if let Some((_, door)) = self.within.take() {
                    self.lit = door;
                }
            }
            Line::One(one) => {
                let many = one.things(self.phone).len() as i32;
                self.picked[one as usize] = (self.picked[one as usize] as i32 + by).rem_euclid(many) as usize;
            }
            Line::In | Line::Over | Line::From => self.turn_start(line, by),
            // The day and the light are turned by whoever keeps them.
            _ => {}
        }
    }

    /// The next aircraft, place or beginning, with as much of the rest as there is for it.
    fn turn_start(&mut self, line: Line, by: i32) {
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

    /// Open a shorter list, with what was last flown lit if it is in there.
    fn open(&mut self, list: List) {
        self.within = Some((list, self.lit));
        let wanted = match list {
            List::One(one) => Some(self.showing(one)),
            List::Part(_) => self.again,
        };
        // What was flown last, if it is in there; and otherwise the first line after the way back.
        self.lit = wanted.and_then(|go| self.lines().iter().position(|l| self.flies(*l) == Some(go))).unwrap_or(1);
    }

    /// Move or choose, with buttons, keys or a stick.
    pub fn press(&mut self, p: Presses) -> Press {
        if !self.inside {
            let was = self.group as usize;
            let mut to = was;
            if p.up {
                to = to.saturating_sub(1);
            }
            if p.down {
                to = (to + 1).min(Group::ALL.len() - 1);
            }
            (self.group, self.lit) = (Group::ALL[to], 0);
            if p.back {
                return Press::Close;
            }
            if p.choose || p.right {
                self.inside = true;
                return Press::Moved;
            }
            return if to == was { Press::Nothing } else { Press::Moved };
        }
        let was = self.lit;
        if p.up {
            self.lit = self.lit.saturating_sub(1);
        }
        if p.down {
            self.lit = (self.lit + 1).min(self.lines().len() - 1);
        }
        let line = self.lines()[self.lit];
        // Out of a shorter list to the line that opened it, and out of the lines to the groups.
        if p.back || p.left && !line.turns() {
            if let Some((_, door)) = self.within.take() {
                self.lit = door;
            } else {
                self.inside = false;
            }
            return Press::Moved;
        }
        if let Line::Into(part) = line
            && (p.choose || p.right)
        {
            self.open(List::Part(part));
            return Press::Did(line);
        }
        if p.choose && line == Line::Back {
            self.turn(line, 1);
            return Press::Moved;
        }
        // What flies, flies as it is showing. Two lines are other pages of the website.
        if p.choose && (self.flies(line).is_some() || matches!(line, Line::Karts | Line::Classic)) {
            return Press::Did(line);
        }
        // What only turns, turns: left and right, or a press.
        if line.turns() && (p.left || p.right || p.choose) {
            self.turn(line, if p.left { -1 } else { 1 });
            // The day is the game's to turn, so it is told.
            return if line == Line::Day { Press::Did(line) } else { Press::Moved };
        }
        if self.lit == was { Press::Nothing } else { Press::Moved }
    }

    /// A finger came down on it.
    pub fn touch(&mut self, g: &Glass, wide: f32, input: &DeviceInput) -> Press {
        let places = on_glass(g, wide, Group::ALL.len(), self.lines().len());
        let on = |all: &[[f32; 4]]| all.iter().position(|a| under(a, wide, input));
        if let Some(i) = on(&places.groups) {
            (self.group, self.lit, self.inside, self.within) = (Group::ALL[i], 0, false, None);
            return Press::Moved;
        }
        let Some(i) = on(&places.lines) else { return Press::Close };
        self.lit = i;
        let line = self.lines()[i];
        match line {
            // A finger cannot turn a line. What is behind it is a list of its own, and so are the rest of the near duplicates.
            Line::Into(part) => {
                self.inside = true;
                self.open(List::Part(part));
                Press::Did(line)
            }
            Line::One(one) => {
                self.inside = true;
                self.open(List::One(one));
                Press::Moved
            }
            Line::Back => {
                self.turn(line, 1);
                Press::Moved
            }
            _ => {
                self.turn(line, 1);
                Press::Did(line)
            }
        }
    }

    /// The same on a television or a computer. A narrow window has room for one of the two at a time.
    fn on_screen(&self, wide: f32) -> (Places, [f32; 4]) {
        const ROW: f32 = 62.0;
        const FOOT: f32 = 118.0;
        let lines = self.lines().len();
        let both = wide > 1_300.0;
        let across = if both { (wide - 2.0 * SAFE).min(1_240.0) } else { (wide - 40.0).min(760.0) };
        // A line over the top says which list is open. As tall for one list as for another, so that nothing jumps about.
        let tall = (1 + MOST) as f32 * ROW + 40.0 + FOOT;
        let (x, y) = ((wide - across) * 0.5, (HEIGHT - tall) * 0.5);
        // Under a line of room for the title of the list.
        let column = |x: f32, across: f32, count: usize| {
            (0..count).map(|i| [x, y + 20.0 + ROW + ROW * i as f32, x + across, y + 20.0 + ROW * (i + 2) as f32]).collect()
        };
        let side = if both { 360.0 } else { 0.0 };
        let places = Places {
            groups: if both || !self.inside { column(x, if both { side } else { across }, Group::ALL.len()) } else { Vec::new() },
            lines: if both || self.inside { column(x + side, across - side, lines) } else { Vec::new() },
        };
        (places, [x, y, x + across, y + tall])
    }

    fn name(&self, line: Line, learner: bool, when: When, _career: &Career) -> String {
        let (go, place, from) = self.at();
        let place = match place {
            Place::Valley => "THE VALLEY",
            Place::Elmendorf => "ELMENDORF",
            Place::Palmer => "PALMER",
        };
        match line {
            Line::Fly(_) | Line::One(_) => self.flies(line).map_or_else(String::new, |go| go.name(learner).to_owned()),
            Line::Into(part) => part.name().into(),
            Line::Back => "BACK".into(),
            Line::Here => "FLY".into(),
            Line::In => format!("IN: {}", craft_name(go.craft())),
            Line::Over => format!("OVER: {place}"),
            Line::From => format!("FROM: {from}"),
            Line::Day => when.name().into(),
            Line::Karts => "KART RACE".into(),
            Line::Classic => "CLASSIC GAME".into(),
        }
    }

    /// What the player does there, in one plain line.
    fn does(&self, line: Line) -> &'static str {
        match line {
            Line::Fly(_) | Line::One(_) => self.flies(line).map_or("", |go| go.does()),
            Line::Into(part) => part.does(),
            Line::Back => match self.within.map(|(list, _)| list) {
                Some(List::Part(part)) => part.does(),
                _ => "",
            },
            Line::Here => "NOTHING TO DO BUT FLY",
            Line::Karts => "ROUND THE NORTH APRON, AGAINST THE OTHERS",
            Line::Classic => "THE GAME AS IT WAS",
            _ if self.phone => "TAP FOR ANOTHER",
            _ => "LEFT AND RIGHT CHANGE IT",
        }
    }

    fn wants_two(&self, line: Option<Line>) -> bool {
        match line {
            Some(l) => self.flies(l).is_some_and(|go| go.takes_two()),
            None => self.group == Group::ForTwo,
        }
    }

    /// Under that: what it is flown in and where, or who else is wanted.
    fn also(&self, line: Option<Line>) -> String {
        if line == Some(Line::Fly(Go::MineLink)) { return "SELECT MINE LINK ON BOTH SCREENS ON THE SAME NETWORK".into(); }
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
        self.flies(line).is_some_and(|go| !career.has_tried(go))
    }

    /// What is on it by a plain name, for whoever tests the game by pressing on it: the name, what it says, where it is on
    /// glass, whether it is lit, and whether it is a group. `rest` is what else a line leads to, by name: the other near
    /// duplicates, and what is behind it.
    pub fn told(&self, glass: Option<&Glass>, wide: f32, learner: bool, when: When, career: &Career) -> Vec<crate::app::Told> {
        let places = glass.map(|g| on_glass(g, wide, Group::ALL.len(), self.lines().len()));
        let of = |all: Option<&Vec<[f32; 4]>>, i: usize| all.and_then(|a| a.get(i)).copied();
        let groups = Group::ALL.into_iter().enumerate().map(|(i, g)| crate::app::Told {
            name: g.name().to_lowercase(),
            says: g.name().into(),
            area: of(places.as_ref().map(|p| &p.groups), i),
            lit: g == self.group,
            column: 0,
            rest: Vec::new(),
        });
        // By the word of what it flies, and of what it leads to.
        let word = |l: Line| match l {
            Line::Fly(_) | Line::One(_) => self.flies(l).and_then(Go::word).unwrap_or_default().to_owned(),
            Line::Into(part) => part.word().to_owned(),
            l => format!("{l:?}").to_lowercase(),
        };
        let lines = self.lines().into_iter().enumerate().map(|(i, l)| crate::app::Told {
            name: word(l),
            says: match l {
                Line::Here => self.start.word().unwrap_or_default().into(),
                _ => self.name(l, learner, when, career),
            },
            area: of(places.as_ref().map(|p| &p.lines), i),
            lit: i == self.lit,
            column: 1,
            rest: match l {
                Line::One(one) => one
                    .things(self.phone)
                    .iter()
                    .filter(|go| **go != self.showing(one))
                    .filter_map(|go| go.word())
                    .map(str::to_owned)
                    .collect(),
                Line::Into(part) => match part {
                    Part::About => part.lines(true).iter().map(|l| word(*l)).collect(),
                    Part::Helicopter | Part::Ground | Part::Space => part.lines(true).iter().flat_map(|l| match *l {
                        Line::One(one) => one.things(self.phone).iter().filter_map(|go| go.word()).map(str::to_owned).collect(),
                        _ => vec![word(*l)],
                    }).collect(),
                },
                _ => Vec::new(),
            },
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
    // As many to a row as leave each wide enough for a thumb and for its words.
    let (apart, tall, least) = (gap * 0.5, 48.0 * u, 100.0 * u);
    let row = (((right - left + apart) / (least + apart)) as usize).clamp(1, groups);
    let across = (right - left - apart * (row - 1) as f32) / row as f32;
    let above = (0..groups).map(|i| [left + (across + apart) * (i % row) as f32, top + tall * (i / row) as f32]).map(|[x, y]| [x, y, x + across, y + tall]).collect();
    let first = top + tall * groups.div_ceil(row) as f32 + gap;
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

/// A small angle, to say that there is more that way.
fn chevron(o: &mut Overlay, [x, y]: [f32; 2], right: bool, ink: Ink) {
    let way = if right { -5.0 } else { 5.0 };
    o.line([x + way, y - 7.0], [x, y], 2.5, ink);
    o.line([x, y], [x + way, y + 7.0], 2.5, ink);
}

pub fn draw(o: &mut Overlay, s: &Shown, at: &Chooser) {
    let (places, [l, t, r, b]) = at.on_screen(o.width);
    // The page covers the middle of the picture: the card is dark glass, and a row is plain or the one gold row.
    sheet::dim(o);
    sheet::card(o, [l, t], [r - l, b - t]);
    let career = s.album.0;
    let mark = |o: &mut Overlay, area: [f32; 4]| {
        sheet::row(o, [area[0] + 6.0, area[1] + 6.0, area[2] - 6.0, area[3] - 6.0], true);
    };
    let write = |o: &mut Overlay, words: &str, x: f32, y: f32, most: f32, size: f32, ink: Ink| {
        o.text(words, [x, y], Align::Left, size.min(most / Overlay::text_width(words, 1.0).max(1.0)), ink);
    };
    for (group, area) in Group::ALL.into_iter().zip(&places.groups) {
        let lit = group == at.group;
        if lit && !at.inside {
            mark(o, *area);
        }
        write(o, group.name(), area[0] + 44.0, area[3] - 20.0, area[2] - area[0] - 60.0, 27.0, if lit && !at.inside { sheet::DARK } else { sheet::WHITE });
    }
    if let (Some(first), true) = (places.lines.first(), !places.groups.is_empty()) {
        o.line([first[0], t + 28.0], [first[0], b - 132.0], 2.0, [QUIET[0], QUIET[1], QUIET[2], 0.35]);
    }
    // Over the list, when it is not the group's own: which one is open, and that there is a way back.
    if let (Some([x, top, _, _]), Some((list, _))) = (places.lines.first(), at.within) {
        chevron(o, [x + 32.0, top - 41.0], false, QUIET);
        write(o, list.name(), x + 50.0, top - 20.0, r - x - 80.0, 22.0, QUIET);
    }
    let lines = at.lines();
    for (i, (line, area)) in lines.iter().zip(&places.lines).enumerate() {
        let lit = at.inside && i == at.lit;
        if lit {
            mark(o, *area);
        }
        let ink = if lit { sheet::DARK } else { sheet::WHITE };
        let y = (area[1] + area[3]) * 0.5;
        if at.is_new(*line, career) {
            spot(o, [area[0] + 46.0, y], 11.0);
        }
        let people = if at.wants_two(Some(*line)) { 90.0 } else { 0.0 };
        write(o, &at.name(*line, s.learn.learner, s.settings.when, career), area[0] + 68.0, area[3] - 20.0, area[2] - area[0] - 100.0 - people, 26.0, ink);
        if people > 0.0 {
            two(o, [area[2] - 28.0, y], 34.0, at.people > 1);
        }
        match *line {
            Line::Into(_) => chevron(o, [area[2] - 32.0, y], true, ink),
            Line::One(_) => {
                chevron(o, [area[0] + 28.0, y], false, ink);
                chevron(o, [area[2] - if people > 0.0 { 112.0 } else { 32.0 }, y], true, ink);
            }
            _ => {}
        }
    }
    let line = at.inside.then(|| lines[at.lit]);
    write(o, line.map_or(at.group.does(), |l| at.does(l)), l + 44.0, b - 74.0, r - l - 88.0, 24.0, WHITE);
    let also = if line.is_none() && !at.wants_two(None) { "THE SPOT MARKS WHAT YOU HAVE NOT TRIED".to_string() } else { at.also(line) };
    write(o, &also, l + 44.0, b - 34.0, r - l - 88.0, 22.0, QUIET);
}

/// On a phone every line says what it is, because a finger lights nothing first.
pub fn draw_on_glass(o: &mut Overlay, s: &Shown, g: &Glass, at: &Chooser) {
    let places = on_glass(g, o.width, Group::ALL.len(), at.lines().len());
    let (u, career, held) = (g.unit(), s.album.0, s.device != Device::Touch);
    let gap = 2.5 * u;
    // One card behind the whole list, as on a pad, with room round it for a thumb and for the line under it.
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [l, t, r, b] in places.groups.iter().chain(&places.lines).copied() {
        all = [all[0].min(l), all[1].min(t), all[2].max(r), all[3].max(b)];
    }
    // It never leaves the picture: on a phone held on its side the list begins at the very top.
    let [l, t, r, b] = [(all[0] - 12.0 * u).max(0.0), (all[1] - 12.0 * u).max(0.0), (all[2] + 12.0 * u).min(o.width), (all[3] + 28.0 * u).min(guns_render::overlay::HEIGHT)];
    sheet::card(o, [l, t], [r - l, b - t]);
    let write = |o: &mut Overlay, words: &str, x: f32, y: f32, most: f32, size: f32, ink: Ink| {
        o.text(words, [x, y], Align::Left, size.min(most / Overlay::text_width(words, 1.0).max(1.0)), ink);
    };
    for (group, [l, t, r, b]) in Group::ALL.into_iter().zip(places.groups) {
        let open = group == at.group;
        // The group that is open is the one gold tab, as long as it is open.
        let area = [l, t + gap, r, b - gap];
        let ink = sheet::row(o, area, open);
        write(o, group.name(), l + 12.0 * u, sheet::middle(area, 11.0 * u), r - l - 20.0 * u, 11.0 * u, ink);
    }
    // One line for each thing, and no second line under it. Under the list, in one line: what the lit one is, or who
    // else a game for two wants.
    let lines = at.lines();
    let lit = if at.inside { Some(lines[at.lit]) } else { None };
    let foot = match lit {
        Some(line) => at.does(line).to_owned(),
        None if at.wants_two(None) => at.also(None),
        None => String::new(),
    };
    if let Some([l, _, r, _]) = places.lines.last() && !foot.is_empty() {
        write(o, &foot, l + 24.0 * u, all[3] + 17.0 * u, r - l - 34.0 * u, 9.0 * u, QUIET);
    }
    for (i, (line, [l, t, r, b])) in lines.iter().copied().zip(places.lines).enumerate() {
        let area = [l, t + gap, r, b - gap];
        sheet::touch(o, area);
        let ink = sheet::row(o, area, held && at.inside && i == at.lit);
        let (x, most) = (l + 24.0 * u, r - l - 34.0 * u);
        if at.is_new(line, career) {
            spot(o, [l + 13.0 * u, (area[1] + area[3]) * 0.5], 5.0 * u);
        }
        write(o, &at.name(line, s.learn.learner, s.settings.when, career), x, sheet::middle(area, 11.0 * u), most, 11.0 * u, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A press: one of up, down, left, right, choose or back.
    fn press(what: fn(&mut Presses)) -> Presses {
        let mut p = Presses::default();
        what(&mut p);
        p
    }
    macro_rules! pressed {
        ($($name:ident => $field:ident),*) => { $(fn $name() -> Presses { press(|p| p.$field = true) })* };
    }
    pressed!(down => down, up => up, left => left, right => right, yes => choose, out => back);

    fn at(group: Group) -> Chooser {
        Chooser { group, ..Chooser::new(None, &maps::CANYON, false, 1) }
    }
    /// In among a group's lines.
    fn among(group: Group) -> Chooser {
        Chooser { inside: true, ..at(group) }
    }
    /// Down to a line, and where it was.
    fn down_to(c: &mut Chooser, line: Line) -> usize {
        let at = c.lines().iter().position(|l| *l == line).expect("it is there");
        while c.lit != at {
            c.press(down());
        }
        at
    }

    /// Every list there is: each group's own, and what is behind its lines.
    fn lists(phone: bool, day: bool) -> Vec<Vec<Line>> {
        Group::ALL.iter().flat_map(|g| g.things(phone).iter().filter_map(|l| match *l {
            Line::Into(part) => Some(part.lines(day)),
            Line::One(one) => Some(one.things(phone).iter().copied().map(Line::Fly).collect()),
            _ => None,
        }).fold(vec![g.things(phone).to_vec()], |mut all, more| {
            all.push(more);
            all
        })).collect()
    }

    /// Each of them once, and nothing left out: everything that can be flown today is on one line of one list.
    #[test]
    fn everything_is_in_one_place() {
        for go in Go::all() {
            let starts = STARTS.iter().filter(|s| s.0 == go).count();
            for phone in [false, true] {
                // Not the line that flies whichever beginning is showing: each of those is a beginning of its own.
                let own = |g: &Group| g.things(phone).iter().filter(|l| **l != Line::Here && Group::holds(**l, go, phone)).count();
                let lines = Group::ALL.iter().map(own).sum::<usize>();
                // A phone is held by one person.
                let only_with_two = phone && matches!(go, Go::Pair | Go::Crew | Go::Hangar | Go::SpaceCoop | Go::SpaceMatch | Go::MineLink);
                assert_eq!(lines + starts, usize::from(!only_with_two), "{go:?} on a phone: {phone}");
            }
        }
    }

    /// Through the group it belongs to, whichever way a line leads to it.
    #[test]
    fn everything_comes_through_its_group() {
        for go in Go::all().filter(|g| !STARTS.iter().any(|s| s.0 == *g)) {
            let group = Group::ALL.into_iter().find(|g| g.things(false).iter().any(|l| Group::holds(*l, go, false)));
            assert_eq!(Group::of(go), group.unwrap(), "{go:?}");
        }
        assert_eq!(Group::of(Go::About), Group::Fly);
    }

    /// The groups, and every list on a television or a phone, with its way back.
    #[test]
    fn no_list_is_longer_than_eight_lines() {
        for phone in [false, true] {
            for day in [false, true] {
                assert!(Group::ALL.len() <= MOST);
                for list in lists(phone, day) {
                    assert!(list.len() <= MOST, "{phone} {day} {list:?}");
                }
                for part in Part::ALL {
                    assert!(part.lines(day).len() < MOST, "with its way back: {part:?}");
                }
            }
        }
    }

    /// From any beginning every other can be had by turning the lines, and nothing is ever offered that is not there.
    #[test]
    fn every_beginning_can_be_reached() {
        let open = |start| Chooser { start, within: Some((List::Part(Part::About), 5)), ..among(Group::Fly) };
        let mut seen = vec![Go::About];
        let mut next = 0;
        while next < seen.len() {
            for line in [Line::In, Line::Over, Line::From] {
                for by in [-1, 1] {
                    let mut c = open(seen[next]);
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
        let mut c = open(Go::TakeOff);
        c.turn(Line::In, 1);
        assert_eq!(c.start, Go::SchoolOff);
        c.turn(Line::In, -1);
        assert_eq!(c.start, Go::TakeOff);
        c.turn(Line::Over, 1);
        assert_eq!(c.start, Go::KnikArm);
        // FLY, and it is the beginning that is showing.
        assert_eq!(c.flies(Line::Here), Some(Go::KnikArm));
    }

    #[test]
    fn two_presses_fly_the_first_mission_and_back_goes_out_again() {
        let mut c = at(Group::Fly);
        assert_eq!(c.press(yes()), Press::Moved);
        // The first line of FLY is the dogfight with the gun; the practice with a camera is in LEARN.
        assert_eq!(c.press(yes()), Press::Did(Line::Fly(Go::Dogfight)));
        assert_eq!(c.press(out()), Press::Moved);
        assert_eq!(c.press(down()), Press::Moved);
        assert_eq!(c.group, Group::Learn);
        assert_eq!(c.press(right()), Press::Moved);
        assert_eq!(c.press(left()), Press::Moved);
        assert_eq!(c.press(out()), Press::Close);
    }

    /// One line for each set of near duplicates: what is showing is flown, and left and right turn it.
    #[test]
    fn near_duplicates_are_one_line_that_turns() {
        let mut c = among(Group::Learn);
        down_to(&mut c, Line::One(One::Join));
        assert_eq!(c.showing(One::Join), Go::SchoolFollow);
        assert_eq!(c.press(right()), Press::Moved);
        assert_eq!(c.press(yes()), Press::Did(Line::One(One::Join)));
        assert_eq!(c.flies(Line::One(One::Join)), Some(Go::Follow));
        assert_eq!(c.press(right()), Press::Moved);
        assert_eq!(c.showing(One::Join), Go::Pair);
        assert_eq!(c.press(right()), Press::Moved);
        assert_eq!(c.showing(One::Join), Go::SchoolFollow);
        assert_eq!(c.press(left()), Press::Moved);
        assert_eq!(c.showing(One::Join), Go::Pair);
        for (one, first, last) in [(One::Winch, Go::Lift, Go::Rescue), (One::Formation, Go::Lead, Go::Push)] {
            assert_eq!((one.things(false)[0], one.things(false)[2]), (first, last));
        }
        // A phone has nobody to put in the second jet.
        assert_eq!(One::Join.things(true), &[Go::SchoolFollow, Go::Follow][..]);
        assert_eq!(Group::ForTwo.things(true).len(), 2);
        // And it opens showing what was flown last.
        let last = Chooser::new(Some(Go::Trail), &maps::ALASKA, false, 1);
        assert_eq!((last.group, last.lit, last.showing(One::Formation)), (Group::Learn, 4, Go::Trail));
        assert_eq!(last.flies(last.lines()[last.lit]), Some(Go::Trail));
    }

    /// What would make a list too long is one press further, and there is a line at the top of it that comes back.
    #[test]
    fn behind_a_line_is_a_press_further_and_there_is_a_way_back() {
        let mut c = among(Group::Fly);
        let door = down_to(&mut c, Line::Into(Part::Helicopter));
        assert_eq!(c.press(yes()), Press::Did(Line::Into(Part::Helicopter)));
        let all = [
            Line::Back,
            Line::Fly(Go::Still),
            Line::Fly(Go::Clearing),
            Line::Fly(Go::Ship),
            Line::One(One::Winch),
            Line::Fly(Go::Snow),
            Line::Fly(Go::Auto),
            Line::Fly(Go::Storm),
        ];
        assert_eq!(c.lines(), all);
        // With what was flown last lit, where it is in there; and with the first line lit otherwise.
        assert_eq!(c.lit, 1);
        let mut again = Chooser { again: Some(Go::Auto), ..among(Group::Fly) };
        down_to(&mut again, Line::Into(Part::Helicopter));
        again.press(yes());
        assert_eq!((again.lit, again.flies(again.lines()[again.lit])), (6, Some(Go::Auto)));
        assert_eq!(c.press(out()), Press::Moved);
        assert_eq!((c.lit, c.within), (door, None));
        assert!(c.inside, "and once more, out to the groups");
        c.press(yes());
        for _ in 0..6 {
            c.press(up());
        }
        assert_eq!(c.press(yes()), Press::Moved);
        assert_eq!((c.lit, c.within), (door, None));
        assert_eq!(c.press(out()), Press::Moved);
        assert!(!c.inside);
        // The right of a line that goes nowhere does nothing; of one that opens a list, it opens it.
        let mut c = among(Group::Fly);
        assert_eq!(c.press(right()), Press::Nothing);
        down_to(&mut c, Line::Into(Part::About));
        assert_eq!(c.press(right()), Press::Did(Line::Into(Part::About)));
        assert_eq!(c.within.map(|(l, _)| l), Some(List::Part(Part::About)));
    }

    /// It opens at the group of what was flown last, with the line that leads to it lit.
    #[test]
    fn it_opens_where_the_player_was() {
        let new = |last, here, phone| Chooser::new(Some(last), here, phone, 1);
        let lit = |c: &Chooser| c.lines()[c.lit];
        assert_eq!(lit(&new(Go::Still, &maps::ALASKA, false)), Line::Into(Part::Helicopter));
        assert_eq!(lit(&new(Go::Tow, &maps::ALASKA, false)), Line::Into(Part::Ground));
        assert_eq!(lit(&new(Go::Land, &maps::CANYON, false)), Line::Fly(Go::Land));
        assert_eq!(lit(&new(Go::Back, &maps::ALASKA, true)), Line::Fly(Go::Back));
        // A way to begin with nothing to do is behind the first line, and is what that list then flies.
        let palmer = new(Go::Palmer, &maps::ALASKA, false);
        assert_eq!((lit(&palmer), palmer.start), (Line::Into(Part::About), Go::Palmer));
        assert_eq!(palmer.flies(Line::Here), Some(Go::Palmer));
        // Over Alaska the beginnings have a line for the day; over the valley they do not.
        for (last, here, day) in [(Go::Palmer, &maps::ALASKA, true), (Go::TakeOff, &maps::CANYON, false)] {
            let c = Chooser { within: Some((List::Part(Part::About), 5)), ..new(last, here, false) };
            assert_eq!(c.lines().contains(&Line::Day), day);
        }
    }

    /// Every line large enough for a finger and inside the glass, whichever way it is held: the groups, every list, and room
    /// for one group more and for one line more in the longest.
    #[test]
    fn a_finger_finds_every_line() {
        for (tall, wide, edges) in [(390.0, 844.0, [47.0, 0.0, 47.0, 21.0]), (844.0, 390.0, [0.0, 47.0, 0.0, 34.0]), (331.0, 667.0, [0.0; 4]), (553.0, 375.0, [0.0; 4])] {
            let g = Glass { tall, edges };
            let (u, across) = (g.unit(), HEIGHT * wide / tall);
            let most = lists(true, true).iter().map(|l| l.len()).max().unwrap();
            let own = Group::ALL.iter().map(|g| (Group::ALL.len(), Chooser { phone: true, ..at(*g) }.lines().len()));
            for (groups, lines) in own.chain([(Group::ALL.len() + 1, most + 1)]) {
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

    /// A finger cannot turn a line, so what it leads to is a list of its own, and the top line of that comes back.
    #[test]
    fn a_finger_opens_what_a_line_leads_to() {
        let g = Glass { tall: 844.0, edges: [0.0, 47.0, 0.0, 34.0] };
        let wide = HEIGHT * 390.0 / 844.0;
        let touch = |c: &Chooser, name: &str| {
            let all = c.told(Some(&g), wide, false, When::September, &Career::default());
            let [l, t, r, b] = all.iter().find(|t| t.name == name).and_then(|t| t.area).unwrap_or_else(|| panic!("{name} is not there: {all:?}"));
            DeviceInput { touch: [(l + r) / wide - 1.0, 1.0 - (t + b) / HEIGHT], ..Default::default() }
        };
        let names = |c: &Chooser| c.told(Some(&g), wide, false, When::September, &Career::default()).into_iter().filter(|t| t.column == 1).map(|t| t.name).collect::<Vec<_>>();
        // Near duplicates.
        let mut c = Chooser { phone: true, inside: true, ..at(Group::Learn) };
        assert!(names(&c).contains(&"canyon-school-follow".to_string()));
        assert_eq!(c.touch(&g, wide, &touch(&c, "canyon-school-follow")), Press::Moved);
        assert_eq!(names(&c), ["back", "canyon-school-follow", "canyon-follow"][..]);
        assert_eq!(c.touch(&g, wide, &touch(&c, "canyon-follow")), Press::Did(Line::Fly(Go::Follow)));
        assert_eq!(c.touch(&g, wide, &touch(&c, "back")), Press::Moved);
        assert_eq!(c.lines()[c.lit], Line::One(One::Join));
        // What is behind a line.
        let mut c = Chooser { phone: true, ..at(Group::Fly) };
        assert_eq!(c.touch(&g, wide, &touch(&c, "helicopter")), Press::Did(Line::Into(Part::Helicopter)));
        assert!(names(&c).contains(&"alaska-heli-snow".to_string()) && names(&c)[0] == "back");
        assert_eq!(c.touch(&g, wide, &touch(&c, "alaska-heli-snow")), Press::Did(Line::Fly(Go::Snow)));
        // And a group is still a finger's way to its own lines.
        assert_eq!(c.touch(&g, wide, &touch(&c, "fly")), Press::Moved);
        assert_eq!((c.within, c.inside, c.lit), (None, false, 0));
    }

    /// The longest list and its title stand on a television, and on a small window.
    #[test]
    fn the_longest_list_stands_on_a_television() {
        for wide in [1920.0, 1280.0, 960.0, 800.0] {
            let mut c = among(Group::Fly);
            let (places, [l, t, r, b]) = c.on_screen(wide);
            assert!(places.lines.len() <= MOST);
            assert!(l >= 0.0 && t >= 0.0 && r <= wide && b <= HEIGHT, "{wide} {l} {t} {r} {b}");
            down_to(&mut c, Line::Into(Part::Helicopter));
            c.press(yes());
            let (places, [_, _, _, b]) = c.on_screen(wide);
            assert!(places.lines.first().unwrap()[1] > t && b <= HEIGHT);
        }
    }

    /// At the size they are meant to be, and not squeezed, where there is most room.
    #[test]
    fn what_it_says_is_short_enough() {
        for go in Go::all() {
            assert!(Overlay::text_width(go.does(), 24.0) < 1_152.0, "{}", go.does());
            assert!(Overlay::text_width(go.name(true), 26.0) < 700.0, "{}", go.name(true));
        }
        for part in Part::ALL {
            assert!(Overlay::text_width(part.does(), 24.0) < 1_152.0, "{}", part.does());
        }
        let all = Chooser::new(Some(Go::KnikArm), &maps::ALASKA, false, 2);
        let career = Career::default();
        for line in lists(false, true).into_iter().flatten() {
            let name = all.name(line, true, When::September, &career);
            assert!(Overlay::text_width(&name, 26.0) < 700.0, "{line:?}");
        }
    }
}
