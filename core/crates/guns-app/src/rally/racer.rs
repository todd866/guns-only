//! A car on the stage, and the rule for one tick of it. The rule knows only the car, the road and what the hands hold: not who
//! holds them, not what time it is and nobody else. So the same hands give the same drive, and that is all that a ghost is.

use super::hands::{HELP, pedals};
use crate::course::bends::{Going, Note};
use crate::course::tape::Held;
use crate::course::{Course, Run, bends};
use crate::land::Land;
use crate::wheels::under::Solid;
use crate::wheels::{Wheels, Which};
use guns_core::DT;
use guns_core::math::{cos, sin_cos, wrap_pi};

/// A road, and what there is to say about it.
#[derive(Clone, Debug)]
pub struct Stage {
    pub course: Course,
    pub notes: Vec<Note>,
    /// The feet of the two arches, over the start and over the finish.
    feet: Vec<Solid>,
    pub(super) boards: Vec<super::Body>,
    /// Where the start and finish arches stand (x, y, z) on the levelled road, and their heading.
    arches: [([f64; 3], f64); 2],
}

/// Metres along the line of the arch over the start.
pub(super) const ARCH: f64 = BEGINS + 4.0;
/// How far out from the middle of the road its feet are.
const FEET: f64 = 5.2;

impl Stage {
    pub fn new(course: Course, land: &dyn Land) -> Stage {
        let mut near = crate::wheels::under::Near::default();
        let arches = [ARCH, course.line.length() - 0.5].map(|m| {
            let ([x, z], heading) = course.line.at(m);
            let ground = land.height(x, z);
            near.look(guns_core::v3(x, ground, z), land);
            let y = near.footing([x, z], ground, land, None).height;
            ([x, y, z], heading)
        });
        let feet = arches.into_iter().flat_map(|([x, _, z], heading)| {
            let (s, c) = sin_cos(heading);
            [-FEET, FEET].map(|r| Solid { heading, ..Solid::post([x + c * r, z - s * r], 0.55) })
        }).collect();
        let notes = bends::of(&course.line);
        let boards = super::boards::place(&course.line, &notes, land, &mut near);
        Stage { notes, boards, feet, arches, course }
    }
    /// Where the two arches stand, and which way one goes through them.
    pub fn arches(&self) -> [([f64; 3], f64); 2] {
        self.arches
    }
    /// Metres along the line of the arch over the start.
    pub fn begins(&self) -> f64 {
        ARCH
    }
    /// The feet of the arches, which a car runs into.
    pub fn feet(&self) -> &[Solid] {
        &self.feet
    }
    /// The chevrons and the flags beside the road. They are scenery: they stop nothing.
    pub fn boards(&self) -> &[super::Body] {
        &self.boards
    }
}

/// How a careful guess says that a rally car goes: the notes are read out for it, and whoever has only a ring is driven by it.
pub const CARE: Going = Going { sideways: 5.0, slows: 4.2, reads: 1.6 };
/// Metres from the edge of the road at which he is off it for good, and seconds that he may be off it by less.
const LOST: f64 = 8.0;
const LONG: f64 = 2.5;
/// Seconds after he is put back in which the car stands.
const STANDS: f64 = 0.4;
/// Where the car waits, metres along the line.
pub const BEGINS: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Gate,
    Finish,
    PutBack,
}

pub struct Racer {
    pub wheels: Wheels,
    /// Where he would begin again is so many metres along the line.
    pub run: Run<f64>,
    /// How far along it he is, and how far to the right of its middle.
    pub along: f64,
    pub off: f64,
    /// Seconds that he has been off the road, or stuck, or on his roof.
    wrong: f64,
}

impl Racer {
    pub fn new(stage: &Stage, land: &dyn Land) -> Racer {
        let ([x, z], heading) = stage.course.line.at(BEGINS);
        let mut wheels = Wheels::at(Which::Rally, [x, z], heading, land);
        // It has stood there for a while when anybody looks.
        for _ in 0..90 {
            wheels.go(&pedals(Held { levers: [0, -100, 0], switches: 0 }), land, None, &[]);
        }
        wheels.gone = 0.0;
        Racer { wheels, run: Run::new(stage.course.gates.len(), BEGINS, false), along: BEGINS, off: 0.0, wrong: 0.0 }
    }

    /// One tick, by these hands.
    pub fn tick(&mut self, held: Held, stage: &Stage, land: &dyn Land) -> Option<Event> {
        let line = &stage.course.line;
        self.run.tick(true);
        // Over the line the car stops itself.
        let held = if self.run.is_over() { Held { levers: [held.levers[0], if self.wheels.car.speed() > 0.5 { -60 } else { 0 }, 0], switches: 0 } } else if self.run.since < STANDS { Held::default() } else { held };
        let before = self.wheels.car.pos;
        self.wheels.go(&pedals(held), land, None, &stage.feet);
        let car = &self.wheels.car;
        (self.along, self.off) = line.nearest([car.pos.x, car.pos.z], self.along, 30.0);
        if self.run.is_over() {
            return None;
        }

        let beyond = self.off.abs() - 0.5 * line.wide(self.along);
        let up = car.att.up().y > 0.4;
        let ahead = cos(wrap_pi(car.att.forward().heading() - line.at(self.along).1)) > 0.5;
        let stuck = held.levers[1].abs() > 30 && car.vel.length() < 0.8;
        self.wrong = if beyond > 0.3 || !up || stuck { self.wrong + DT } else { 0.0 };
        let gate = stage.course.gates.get(self.run.next).copied();
        let missed = gate.is_some_and(|g| self.along > g.along + 6.0);
        if gate.is_some_and(|g| g.passed(before, car.pos)) {
            self.run.pass_on();
            return Some(if self.run.is_over() { Event::Finish } else { Event::Gate });
        }
        if beyond > LOST || self.wrong > LONG || missed || held.switches & HELP != 0 {
            self.put_back(stage, land);
            return Some(Event::PutBack);
        }
        if beyond < -0.5 && up && ahead && self.along > *self.run.kept() {
            let along = self.along;
            self.run.good(|| along);
        }
        None
    }

    fn put_back(&mut self, stage: &Stage, land: &dyn Land) {
        let along = self.run.put_back();
        let (at, heading) = stage.course.line.at(along);
        self.wheels.stand(at, heading, land);
        (self.along, self.off, self.wrong) = (along, 0.0, 0.0);
    }

    /// Everything that the next tick goes by.
    #[cfg(test)]
    pub fn state(&self) -> (guns_flight::car::Car, Run<f64>, [f64; 3]) {
        (self.wheels.car.clone(), self.run.clone(), [self.along, self.off, self.wrong])
    }
}
