//! Judging a manoeuvre the way somebody in the back seat does: how fast it was begun, how hard the pull was,
//! whether the wings stayed level, and what was left at the end of it.
//!
//! It watches nothing but the aircraft's own state, so it judges any aircraft. What is asked for at the top and
//! what the shape should be come from the same aircraft flown properly from the same place: see
//! [`Flown::properly`].

use crate::flight::{Flight, Intent};
use crate::land::Land;
use guns_core::math::{G0, asin, atan2, cos, wrap_pi};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, V3};
use std::f64::consts::PI;
use guns_flight::{Jet, Pilot, Power, Stick, steady_wind};

/// What is written against each thing on a grade sheet, best last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Unsatisfactory,
    Fair,
    Good,
    Excellent,
}

impl Grade {
    pub fn letter(self) -> &'static str {
        ["U", "F", "G", "E"][self as usize]
    }
    pub fn word(self) -> &'static str {
        ["UNSATISFACTORY", "FAIR", "GOOD", "EXCELLENT"][self as usize]
    }
    fn points(self) -> f64 {
        [20.0, 55.0, 80.0, 100.0][self as usize]
    }
}

/// What is looked at, in the order it is flown. A fault in one is often the reason for the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Knots when the pull begins.
    Entry,
    /// G in the first quarter.
    Pull,
    /// How far the path left the upright plane it began in, degrees.
    Wings,
    /// Knots at the top.
    Top,
    /// Knots at the end, and height and heading against those at the beginning.
    Speed,
    Height,
    Heading,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Entry => "ENTRY SPEED",
            Item::Pull => "PULL",
            Item::Wings => "WINGS LEVEL",
            Item::Top => "OVER THE TOP",
            Item::Speed => "SPEED OUT",
            Item::Height => "HEIGHT OUT",
            Item::Heading => "HEADING OUT",
        }
    }
    /// As it is in the names of moments in words.txt.
    pub fn word(self) -> &'static str {
        match self {
            Item::Entry => "entry",
            Item::Pull => "pull",
            Item::Wings => "wings",
            Item::Top => "top",
            Item::Speed => "speed",
            Item::Height => "height",
            Item::Heading => "heading",
        }
    }
}

/// How far off still earns excellent, good and fair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standard {
    pub item: Item,
    pub within: [f64; 3],
}

/// A manoeuvre as it is asked for. Speeds are calibrated, in knots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// What it is called on the glass, and in the names of moments in words.txt.
    pub name: &'static str,
    pub word: &'static str,
    pub knots: f64,
    pub g: f64,
    /// Below this the wing cannot give that much G, and what it gives falls with the square of the speed.
    pub corner: f64,
    /// Slower than this with the nose up, somebody else takes it.
    pub slowest: f64,
    pub standards: &'static [Standard],
}

/// One line of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub item: Item,
    pub asked: f64,
    pub flown: f64,
    pub grade: Grade,
}

/// A point of the way it went, seen from the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Metres along the way in and above where the pull began.
    pub at: [f32; 2],
    pub knots: f32,
    pub g: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Entry {
    pos: V3,
    knots: f64,
    heading: f64,
}

/// One go at it.
#[derive(Clone, Debug, Default)]
pub struct Flown {
    /// The last moment before the pull, and then the one it began at.
    level: Option<Entry>,
    begun: Option<Entry>,
    /// Seconds and radians of the path since.
    pub age: f64,
    pub turned: f64,
    /// Seconds since the path last went on turning.
    pub stuck: f64,
    was: V3,
    /// Sum and count of G over the first quarter.
    pulls: (f64, f64),
    /// Farthest out of the plane, radians, and to which side: right positive.
    pub lean: f64,
    top: Option<f64>,
    out: Option<Entry>,
    pub trace: Vec<Point>,
}

/// Metres a second of climb and G at which a pull has begun.
const BEGUN: (f64, f64) = (0.07, 1.6);
/// The first quarter, less its two ends, where the pull is still building and where it eases.
const QUARTER: (f64, f64) = (0.35, 1.45);
/// How often the way is written down, seconds.
const EVERY: f64 = 0.1;

impl Flown {
    pub fn is_begun(&self) -> bool {
        self.begun.is_some()
    }
    pub fn is_over(&self) -> bool {
        self.out.is_some()
    }

    pub fn watch(&mut self, jet: &Jet) {
        if self.is_over() {
            return;
        }
        let way = jet.vel.unit_or(V3::FORWARD);
        let here = Entry { pos: jet.pos, knots: jet.cas() / KT, heading: jet.vel.heading() };
        let Some(begun) = self.begun else {
            let climb = jet.vel.elevation();
            if climb > BEGUN.0 && jet.g > BEGUN.1 {
                self.begun = Some(self.level.unwrap_or(here));
                self.was = way;
            } else if jet.g < BEGUN.1 {
                self.level = Some(here);
            }
            return;
        };
        let right = V3::UP.cross(V3::from_heading(begun.heading, 0.0));
        self.age += DT;
        // Nose up about the wings is forward along the loop.
        let step = atan2(way.cross(self.was).dot(right), way.dot(self.was));
        self.was = way;
        self.turned += step;
        self.stuck = if step > deg(1.0) * DT { 0.0 } else { self.stuck + DT };
        let lean = asin(way.dot(right).clamp(-1.0, 1.0));
        if lean.abs() > self.lean.abs() {
            self.lean = lean;
        }
        if (QUARTER.0..QUARTER.1).contains(&self.turned) {
            self.pulls = (self.pulls.0 + jet.g, self.pulls.1 + 1.0);
        }
        if self.top.is_none() && self.turned >= PI {
            self.top = Some(here.knots);
        }
        let many = (self.age / EVERY) as usize;
        if many >= self.trace.len() {
            let off = jet.pos - begun.pos;
            let along = off.dot(V3::from_heading(begun.heading, 0.0));
            self.trace.push(Point { at: [along as f32, off.y as f32], knots: here.knots as f32, g: jet.g as f32 });
        }
        // The path is level again, having been all the way round.
        if self.turned > deg(300.0) && jet.vel.elevation() > -deg(1.5) {
            self.out = Some(here);
        }
    }

    /// The sheet, against the same thing flown properly.
    pub fn marks(&self, figure: &Figure, model: &Flown) -> Vec<Mark> {
        let (Some(begun), Some(out)) = (self.begun, self.out) else { return Vec::new() };
        let mean = |f: &Flown| f.pulls.0 / f.pulls.1.max(1.0);
        let mark = |s: &Standard| {
            let (asked, flown) = match s.item {
                Item::Entry => (figure.knots, begun.knots),
                Item::Pull => (figure.g, mean(self)),
                Item::Wings => (0.0, to_deg(self.lean)),
                Item::Top => (model.top.unwrap_or(0.0), self.top.unwrap_or(0.0)),
                Item::Speed => (model.out.map_or(begun.knots, |o| o.knots), out.knots),
                Item::Height => (0.0, out.pos.y - begun.pos.y),
                Item::Heading => (0.0, to_deg(wrap_pi(out.heading - begun.heading))),
            };
            let off = (flown - asked).abs();
            let [excellent, good, fair] = s.within;
            let grade = if off <= excellent { Grade::Excellent } else if off <= good { Grade::Good } else if off <= fair { Grade::Fair } else { Grade::Unsatisfactory };
            Mark { item: s.item, asked, flown, grade }
        };
        figure.standards.iter().map(mark).collect()
    }

    /// The same jet, begun at the same place and speed, by somebody who does it every day.
    pub fn properly(figure: &Figure, like: &Flight, heading: f64) -> Flown {
        let begun = Flight::begin(like.jet.law, like.jet.pos, V3::from_heading(heading, 0.0), figure.knots * KT);
        if like.seat.is_some() {
            return Flown::by_an_arm(figure, begun.in_the_trainer(), heading);
        }
        let (mut jet, like) = (begun.jet, &like.jet);
        let (mut pilot, mut flown) = (Pilot::default(), Flown::default());
        for _ in 0..(60.0 / DT) as u32 {
            let command = pilot.command(&round(figure, &jet, heading, flown.turned, jet.pos.y - like.pos.y), &jet);
            jet.step(&command, steady_wind);
            flown.watch(&jet);
            if flown.is_over() {
                break;
            }
        }
        flown
    }

    /// In an aircraft without a computer it is somebody's arm that does it.
    fn by_an_arm(figure: &Figure, mut flight: Flight, heading: f64) -> Flown {
        let (from, mut flown) = (flight.jet.pos.y, Flown::default());
        for _ in 0..(60.0 / DT) as u32 {
            let stick = round(figure, &flight.jet, heading, flown.turned, flight.jet.pos.y - from);
            flight.step(&Intent::Stick(stick), &Sky);
            flown.watch(&flight.jet);
            if flown.is_over() {
                break;
            }
        }
        flown
    }
}

/// Nothing below, for a manoeuvre that is only worked out.
struct Sky;

impl Land for Sky {
    fn height(&self, _: f64, _: f64) -> f64 {
        -20_000.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        -20_000.0
    }
}

/// What goes on the bottom line. One thing that will not do keeps the whole of it at fair, and so do two that are.
pub fn overall(marks: &[Mark]) -> Grade {
    let mean = score(marks);
    let worst = marks.iter().map(|m| m.grade).min().unwrap_or(Grade::Unsatisfactory);
    match mean {
        _ if worst == Grade::Unsatisfactory => if mean < 50.0 { Grade::Unsatisfactory } else { Grade::Fair },
        m if m >= 92.0 => Grade::Excellent,
        _ if marks.iter().filter(|m| m.grade == Grade::Fair).count() < 2 => Grade::Good,
        _ => Grade::Fair,
    }
}

/// Out of a hundred.
pub fn score(marks: &[Mark]) -> f64 {
    marks.iter().map(|m| m.grade.points()).sum::<f64>() / marks.len().max(1) as f64
}

/// The one thing to put right: the first that was not good, because what comes after it often follows from it.
/// None when all of it was.
pub fn fault(marks: &[Mark]) -> Option<Mark> {
    marks.iter().find(|m| m.grade < Grade::Good).copied()
}

/// How hard to pull now: what was asked for, eased as the speed goes, and after the top as much as brings the path
/// level again at the height it began at, which is `over` metres below.
pub fn pull(figure: &Figure, knots: f64, vel: V3, turned: f64, over: f64) -> f64 {
    let slow = (knots / figure.corner).min(1.0);
    let most = figure.g * slow * slow;
    // Past the top, on the inside of what is left of a circle.
    let past = turned - PI;
    if past < deg(25.0) {
        return most;
    }
    let left = 1.0 + cos(past);
    // It will be going faster by then, and the circle wider.
    let circle = (vel.length_sq() + G0 * over.max(0.0)) * left / (G0 * over.max(20.0));
    (circle - cos(past)).clamp(0.6 * most, 1.3 * most.max(1.0))
}

/// Flying a loop on this heading, with the wings kept in the plane of it.
pub fn round(figure: &Figure, jet: &Jet, heading: f64, turned: f64, over: f64) -> Stick {
    let g = pull(figure, jet.cas() / KT, jet.vel, turned, over);
    Stick { g: Some(g), roll: in_plane(jet, heading), power: Power::Lever(1.0), ..Default::default() }
}

/// The roll that keeps a pull in the upright plane along this heading, -1..1.
pub fn in_plane(jet: &Jet, heading: f64) -> f64 {
    (1.5 * out_of_plane(jet.vel, jet.att.up(), heading) - 0.25 * jet.rates.x).clamp(-1.0, 1.0)
}

/// How far right the wings must roll for that, radians.
pub fn out_of_plane(vel: V3, up: V3, heading: f64) -> f64 {
    let along = vel.unit_or(V3::FORWARD);
    let right = V3::UP.cross(V3::from_heading(heading, 0.0));
    let wanted = along.cross(right) - right * (2.0 * along.dot(right));
    let up = up.reject(along).unit_or(wanted);
    atan2(wanted.dot(up.cross(along)), wanted.dot(up))
}
