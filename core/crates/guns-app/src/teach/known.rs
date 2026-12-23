//! What a player has shown they can do, and which instruments they have met. Kept beside the settings, in the
//! same few lines of text. It is about what to say next, and never leaves the machine.

use super::play::{SEATS, Seat};

/// Something a player learns to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Lean,
    LetGo,
    Climb,
    Height,
    Look,
    Power,
    Point,
    Low,
    Compass,
    /// Stay with whoever is in front.
    Follow,
    /// The same things with the jet's own controls: roll; let go, and it stays; pull, and it turns; wings level.
    Roll,
    Hold,
    Turn,
    Level,
}
const SKILLS: [(&str, Skill); 14] = [
    ("lean", Skill::Lean),
    ("letgo", Skill::LetGo),
    ("climb", Skill::Climb),
    ("height", Skill::Height),
    ("look", Skill::Look),
    ("power", Skill::Power),
    ("point", Skill::Point),
    ("low", Skill::Low),
    ("compass", Skill::Compass),
    ("follow", Skill::Follow),
    ("roll", Skill::Roll),
    ("hold", Skill::Hold),
    ("turning", Skill::Turn),
    ("level", Skill::Level),
];

impl Skill {
    pub fn name(self) -> &'static str {
        SKILLS[self as usize].0
    }
    /// What has to be on the display to be asked for it.
    pub fn items(self) -> &'static [Item] {
        match self {
            Skill::Height => &[Item::Height],
            Skill::Power => &[Item::Speed, Item::Power],
            Skill::Point => &[Item::Ring],
            Skill::Low => &[Item::Ground],
            Skill::Compass => &[Item::Compass],
            _ => &[],
        }
    }
}

/// Something on the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// The flight-path marker, and with it the horizon.
    Ring,
    Height,
    /// Height above the ground.
    Ground,
    Speed,
    Power,
    Load,
    Compass,
    /// The way to the runway.
    Runway,
    /// Nose mark and climb ladder, which nobody is taught.
    Ladder,
}
const ITEMS: [(&str, Item); 9] = [
    ("ring", Item::Ring),
    ("height", Item::Height),
    ("ground", Item::Ground),
    ("speed", Item::Speed),
    ("power", Item::Power),
    ("load", Item::Load),
    ("compass", Item::Compass),
    ("runway", Item::Runway),
    ("ladder", Item::Ladder),
];

/// How much help a player gets with a skill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Help {
    /// A voice, the control drawn, and a demonstration if it comes to that.
    Full,
    /// The control drawn.
    Drawing,
    /// Nothing, until it goes wrong.
    None,
}

/// Uses of each control after which nobody needs to see it drawn, and how many are left after some days away or a rough
/// time.
const HANDY: u8 = 5;
const BACK_TO: u8 = 3;
const DAYS: u32 = 3;

/// Shown this often, a skill is known.
const SURE: u8 = 2;
const MOST: u8 = 4;
/// A skill nobody has used for this many flights is asked about once more.
const RUSTY: u32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shown {
    times: u8,
    /// The flight it was last seen in.
    flight: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    skills: [Shown; SKILLS.len()],
    items: [bool; ITEMS.len()],
    pub flights: u32,
    /// Good landings with help: see landing.rs.
    pub landings: u32,
    /// Times out from the ramp behind somebody, and times flown up beside him: see leader.rs.
    pub taxied: u32,
    pub joined: u32,
    /// Says that they already fly.
    pub pilot: bool,
    /// Easy flying has been offered.
    pub offered: bool,
    /// The first flight is over, or was not wanted.
    pub begun: bool,
    /// Seats that have been sat in: see play.rs.
    sat: [bool; SEATS.len()],
    /// Times that each control has been used: across, back, more power and less.
    used: [u8; 4],
    /// The last day of flying, counted from 1970.
    pub day: u32,
}

impl Known {
    pub fn read(bytes: &[u8]) -> Known {
        let mut out = Known::default();
        for line in String::from_utf8_lossy(bytes).lines() {
            let mut words = line.split_ascii_whitespace();
            match words.next() {
                Some("learned") => {
                    let skill = words.next().and_then(|w| SKILLS.iter().position(|(n, _)| *n == w));
                    let times = words.next().and_then(|w| w.parse::<u8>().ok());
                    let flight = words.next().and_then(|w| w.parse().ok());
                    if let (Some(i), Some(times), Some(flight)) = (skill, times, flight) {
                        out.skills[i] = Shown { times: times.min(MOST), flight };
                    }
                }
                Some("met") => words.for_each(|w| {
                    if let Some(i) = ITEMS.iter().position(|(n, _)| *n == w) {
                        out.items[i] = true;
                    }
                }),
                Some("flights") => out.flights = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
                Some("landings") => out.landings = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
                Some("taxied") => out.taxied = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
                Some("joined") => out.joined = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
                Some("pilot") => out.pilot = words.next() == Some("yes"),
                Some("offered") => out.offered = words.next() == Some("yes"),
                Some("sat") => words.for_each(|w| {
                    if let Some(i) = SEATS.iter().position(|(n, _)| *n == w) {
                        out.sat[i] = true;
                    }
                }),
                Some("used") => out.used.iter_mut().zip(words).for_each(|(u, w)| *u = w.parse().unwrap_or(0).min(HANDY)),
                Some("day") => out.day = words.next().and_then(|w| w.parse().ok()).unwrap_or(0),
                Some("begun") => out.begun = words.next() == Some("yes"),
                _ => {}
            }
        }
        out
    }

    pub fn write(&self) -> String {
        let yes = |b| if b { "yes" } else { "no" };
        let mut out = format!("pilot {}\nbegun {}\nflights {}\n", yes(self.pilot), yes(self.begun), self.flights);
        for (name, times) in [("landings", self.landings), ("taxied", self.taxied), ("joined", self.joined)] {
            if times > 0 {
                out += &format!("{name} {times}\n");
            }
        }
        if self.offered {
            out += "offered yes\n";
        }
        for ((name, _), s) in SKILLS.iter().zip(&self.skills).filter(|(_, s)| s.times > 0) {
            out += &format!("learned {name} {} {}\n", s.times, s.flight);
        }
        let sat: Vec<_> = SEATS.iter().zip(&self.sat).filter(|(_, s)| **s).map(|((n, _), _)| *n).collect();
        if !sat.is_empty() {
            out += &format!("sat {}\n", sat.join(" "));
        }
        if self.used != [0; 4] {
            let [a, b, c, d] = self.used;
            out += &format!("used {a} {b} {c} {d}\n");
        }
        if self.day > 0 {
            out += &format!("day {}\n", self.day);
        }
        let met: Vec<_> = ITEMS.iter().zip(&self.items).filter(|(_, m)| **m).map(|((n, _), _)| *n).collect();
        if !met.is_empty() {
            out += &format!("met {}\n", met.join(" "));
        }
        out
    }

    pub fn help(&self, skill: Skill) -> Help {
        let s = self.skills[skill as usize];
        let rusty = self.flights.saturating_sub(s.flight) > RUSTY;
        match s.times.saturating_sub(u8::from(rusty)) {
            _ if self.pilot => Help::None,
            0 => Help::Full,
            n if n < SURE => Help::Drawing,
            _ => Help::None,
        }
    }

    pub fn times(&self, skill: Skill) -> u8 {
        self.skills[skill as usize].times
    }

    /// They have just done it.
    pub fn did(&mut self, skill: Skill) {
        let s = &mut self.skills[skill as usize];
        *s = Shown { times: (s.times + 1).min(MOST), flight: self.flights };
    }
    /// They needed to be shown: next time, say more.
    pub fn struggled(&mut self, skill: Skill) {
        let s = &mut self.skills[skill as usize];
        s.times = s.times.saturating_sub(1);
    }

    /// Whether somebody has been in this seat before.
    pub fn sat_in(&self, seat: Seat) -> bool {
        self.sat[seat as usize]
    }
    pub fn sits_in(&mut self, seat: Seat) {
        self.sat[seat as usize] = true;
    }
    /// A control has been used, by its place in `used`. True when that is worth keeping.
    pub fn uses(&mut self, control: usize) -> bool {
        let more = self.used[control] < HANDY;
        self.used[control] += u8::from(more);
        more
    }
    /// They have used every control often enough to do without a drawing of them.
    pub fn is_handy(&self) -> bool {
        self.pilot || self.used.iter().all(|u| *u >= HANDY)
    }
    /// Today, counted from 1970. After some days away, or when it goes badly, the drawing is there again for a while.
    pub fn plays_on(&mut self, day: u32) -> bool {
        let away = self.day > 0 && day >= self.day + DAYS;
        if away {
            self.forgets();
        }
        std::mem::replace(&mut self.day, day) != day
    }
    pub fn forgets(&mut self) {
        self.used = self.used.map(|u| u.min(BACK_TO));
    }

    /// Whether this may be on the display.
    pub fn met(&self, item: Item) -> bool {
        self.pilot || self.items[item as usize]
    }
    /// True the first time.
    pub fn meet(&mut self, item: Item) -> bool {
        !std::mem::replace(&mut self.items[item as usize], true)
    }
    /// Everything an ordinary flight shows.
    pub fn meet_all(&mut self) {
        (0..ITEMS.len()).for_each(|i| self.items[i] = true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_back_and_nonsense_is_skipped() {
        let mut k = Known { flights: 7, landings: 2, begun: true, ..Default::default() };
        k.did(Skill::Lean);
        k.did(Skill::Lean);
        k.did(Skill::Low);
        k.meet(Item::Height);
        k.meet(Item::Ring);
        k.sits_in(Seat::Trainer);
        k.uses(2);
        k.plays_on(20_000);
        assert_eq!(Known::read(k.write().as_bytes()), k);
        let hurt = format!("learned lean many 3\nlearned juggling 2 2\nmet height soup\npilot perhaps\n{}learned lean 200 1", k.write());
        assert_eq!(Known::read(hurt.as_bytes()).times(Skill::Lean), MOST);
        assert_eq!(Known::read(b"\xff\x00view chase"), Known::default());
    }

    #[test]
    fn help_fades_and_comes_back() {
        let mut k = Known::default();
        assert_eq!(k.help(Skill::Climb), Help::Full);
        k.did(Skill::Climb);
        assert_eq!(k.help(Skill::Climb), Help::Drawing);
        k.did(Skill::Climb);
        assert_eq!(k.help(Skill::Climb), Help::None);
        k.struggled(Skill::Climb);
        assert_eq!(k.help(Skill::Climb), Help::Drawing);
        k.did(Skill::Climb);
        k.flights += RUSTY + 1;
        assert_eq!(k.help(Skill::Climb), Help::Drawing, "a long time ago");
        assert_eq!(Known { pilot: true, ..Default::default() }.help(Skill::Climb), Help::None);
    }

    #[test]
    fn the_drawing_goes_and_comes_back_after_some_days() {
        let mut k = Known::default();
        k.plays_on(20_000);
        for i in 0..4 * HANDY as usize {
            assert!(k.uses(i % 4));
        }
        assert!(k.is_handy() && !k.uses(0));
        k.plays_on(20_001);
        assert!(k.is_handy());
        k.plays_on(20_009);
        assert!(!k.is_handy());
        for i in 0..8 {
            assert!(k.uses(i % 4));
        }
        assert!(k.is_handy());
    }

    #[test]
    fn names_are_in_the_order_of_the_enums() {
        assert!(SKILLS.iter().enumerate().all(|(i, (_, s))| *s as usize == i));
        assert!(ITEMS.iter().enumerate().all(|(i, (_, s))| *s as usize == i));
    }
}
