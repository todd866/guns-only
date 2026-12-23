//! A manoeuvre measured against the manual it is taught from: how fast it was begun, how hard the pull was, whether
//! the wings were level, and what was left at the end of it. The numbers are set side by side and nobody gives a mark.
//!
//! It watches nothing but the aircraft's own state, so it measures any aircraft. What the shape should be comes from the same aircraft flown properly from the same place: see
//! [`Flown::properly`].

use crate::flight::{Flight, Intent};
use crate::land::Land;
use guns_core::math::{G0, asin, atan2, cos};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, V3};
use std::f64::consts::PI;
use guns_flight::{Jet, Pilot, Power, Stick, steady_wind};

/// What is looked at, in the order it is flown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Knots when the pull begins.
    Entry,
    /// Most G in the first quarter.
    Pull,
    /// How far from level the wings are as the nose goes down through the horizon, degrees, right positive.
    Wings,
    /// Knots at the top.
    Top,
    /// Most G on the way round the bottom.
    Bottom,
    /// Metres from the lowest of it to the top.
    Room,
    /// Knots at the end, and height against that at the beginning.
    Speed,
    Height,
    /// Least height above the ground, metres.
    Floor,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Entry => "ENTRY SPEED",
            Item::Pull => "FIRST PULL",
            Item::Wings => "WINGS AT THE TOP",
            Item::Top => "SPEED AT THE TOP",
            Item::Bottom => "PULL AT THE BOTTOM",
            Item::Room => "HEIGHT USED",
            Item::Speed => "SPEED OUT",
            Item::Height => "HEIGHT OUT",
            Item::Floor => "ABOVE THE GROUND",
        }
    }
    /// As it is in the names of moments in words.txt.
    pub fn word(self) -> &'static str {
        match self {
            Item::Entry => "entry",
            Item::Pull => "pull",
            Item::Wings => "wings",
            Item::Top => "top",
            Item::Bottom => "bottom",
            Item::Room => "room",
            Item::Speed => "speed",
            Item::Height => "height",
            Item::Floor => "floor",
        }
    }
}

/// What the manual says about one of them. Nothing here is ours: where the manual gives one number and does not say
/// how far off it may be, neither does the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    About(f64),
    Between(f64, f64),
    AtLeast(f64),
    /// The same as when it began.
    AsBegun,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standard {
    pub item: Item,
    pub rule: Rule,
}

/// A manoeuvre as the manual has it. Speeds are calibrated, in knots.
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
    /// Where the numbers are from, as it is written at the foot of the sheet.
    pub source: &'static str,
    pub standards: &'static [Standard],
}

/// One line of the sheet: what the manual says, and what was flown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub item: Item,
    pub rule: Rule,
    pub flown: f64,
}

impl Mark {
    /// Under a limit that the manual sets. A number to aim for is not one, and it says nowhere how far off is too far.
    pub fn is_broken(&self) -> bool {
        matches!(self.rule, Rule::AtLeast(least) if self.flown < least)
    }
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
    /// The load as a needle shows it, and the most over the first quarter and over the last.
    felt: f64,
    first: f64,
    bottom: f64,
    /// Least height above the ground, metres.
    floor: Option<f64>,
    /// Bank as the nose goes down through the horizon, upside down, radians.
    level_at_top: Option<f64>,
    /// Lowest and highest, metres above the sea.
    room: (f64, f64),
    /// Farthest out of the plane, radians, and to which side: right positive.
    pub lean: f64,
    top: Option<f64>,
    out: Option<Entry>,
    pub trace: Vec<Point>,
}

/// Metres a second of climb and G at which a pull has begun.
const BEGUN: (f64, f64) = (0.07, 1.6);
/// Where the first quarter ends and the last begins, radians.
const QUARTER: (f64, f64) = (0.5 * PI, 1.5 * PI);
/// How often the way is written down, seconds.
const EVERY: f64 = 0.1;

impl Flown {
    pub fn is_begun(&self) -> bool {
        self.begun.is_some()
    }
    pub fn is_over(&self) -> bool {
        self.out.is_some()
    }

    /// `above` is its height over the ground, metres.
    pub fn watch(&mut self, jet: &Jet, above: f64) {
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
                self.room = (jet.pos.y, jet.pos.y);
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
        self.felt += (jet.g - self.felt) * (DT / 0.25);
        if self.turned < QUARTER.0 {
            self.first = self.first.max(self.felt);
        } else if self.turned > QUARTER.1 {
            self.bottom = self.bottom.max(self.felt);
        }
        self.floor = Some(self.floor.unwrap_or(f64::MAX).min(above));
        self.room = (self.room.0.min(jet.pos.y), self.room.1.max(jet.pos.y));
        if self.top.is_none() && self.turned >= PI {
            self.top = Some(here.knots);
            // Upside down, the wings are level when the canopy points straight at the ground.
            let up = jet.att.up();
            self.level_at_top = Some(atan2(up.dot(right), -up.y));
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

    /// The sheet.
    pub fn marks(&self, figure: &Figure) -> Vec<Mark> {
        let (Some(begun), Some(out)) = (self.begun, self.out) else { return Vec::new() };
        let flown = |item: Item| match item {
            Item::Entry => begun.knots,
            Item::Pull => self.first,
            Item::Wings => to_deg(self.level_at_top.unwrap_or(0.0)),
            Item::Top => self.top.unwrap_or(0.0),
            Item::Bottom => self.bottom,
            Item::Room => self.room.1 - self.room.0,
            Item::Speed => out.knots,
            Item::Height => out.pos.y - begun.pos.y,
            Item::Floor => self.floor.unwrap_or(0.0),
        };
        figure.standards.iter().map(|s| Mark { item: s.item, rule: s.rule, flown: flown(s.item) }).collect()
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
            flown.watch(&jet, f64::MAX);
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
            flown.watch(&flight.jet, f64::MAX);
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

/// The first limit that was broken.
pub fn broken(marks: &[Mark]) -> Option<Item> {
    marks.iter().find(|m| m.is_broken()).map(|m| m.item)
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
