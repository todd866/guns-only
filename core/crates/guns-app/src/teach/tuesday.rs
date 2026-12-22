//! The first flight: behind Halo, from level flight over the plain to the bottom of a river gorge and a turn for
//! home. It can be left out. Each part teaches one thing, and he
//! flies whatever makes that thing worth doing.

use super::{Item, Seen, Skill, Teacher, Toward, Want};
use crate::flight::{Flight, Intent};
use crate::help::Ring;
use crate::land::Land;
use guns_core::frame::Side;

use guns_core::math::wrap_pi;
use guns_core::units::{FT, KT, deg, to_deg};
use guns_core::{DT, JetFrame, JetId, V3, v3};
use guns_flight::{Handling, Jet};

const HALO: JetId = JetId(2);

/// East, height and north of the start, over the plain with the gorge thirty-two kilometres ahead.
const START: V3 = v3(-1_500.0, 960.0, 55_200.0);
const SPEED: f64 = 400.0 * KT;

/// The middle of the river, from where the plain opens to where it is time to go home.
const GORGE: [[f64; 2]; 17] = [
    [24_375.0, 35_850.0],
    [25_200.0, 35_627.0],
    [26_386.0, 34_877.0],
    [26_864.0, 33_800.0],
    [26_359.0, 32_600.0],
    [26_455.0, 31_441.0],
    [27_450.0, 30_664.0],
    [28_582.0, 29_873.0],
    [29_577.0, 28_836.0],
    [30_750.0, 28_373.0],
    [31_950.0, 28_250.0],
    [33_150.0, 27_895.0],
    [34_323.0, 26_900.0],
    [35_345.0, 25_700.0],
    [36_450.0, 24_514.0],
    [37_650.0, 23_655.0],
    [38_850.0, 22_959.0],
];
const HOME: V3 = guns_render::guns_world::runway::THRESHOLD;

/// Height to be asked for. A thousand feet above where it begins, and a round number.
const HIGHER: f64 = 4_000.0 * FT;
/// Height above the ground on the way down the river.
const LOW: f64 = 500.0 * FT;
/// Lessons not begun by this far from the gorge are left for another day.
const NEAR: f64 = 8_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Open,
    Lean,
    LetGo,
    Roll,
    Hold,
    Turn,
    Level,
    Climb,
    Height,
    Look,
    Power,
    /// Wings level again after a turn.
    Settle,
    Point,
    Low,
    /// Nobody speaks.
    River,
    Compass,
    Over,
}
/// With the jet's own controls. A turn is a roll and then a pull, so that is what comes first.
const BY_HAND: &[Part] = &[
    Part::Open,
    Part::Roll,
    Part::Hold,
    Part::Turn,
    Part::Level,
    Part::Climb,
    Part::Height,
    Part::Power,
    Part::Settle,
    Part::Point,
    Part::Low,
    Part::River,
    Part::Compass,
    Part::Over,
];
/// With easy flying, or a remote.
const EASY: &[Part] = &[
    Part::Open,
    Part::Lean,
    Part::LetGo,
    Part::Climb,
    Part::Height,
    Part::Look,
    Part::Power,
    Part::Point,
    Part::Low,
    Part::River,
    Part::Compass,
    Part::Over,
];

pub struct Tuesday {
    parts: &'static [Part],
    part: usize,
    /// Seconds into this part.
    time: f64,
    halo: Flight,
    /// How long he has been out of touch.
    lost: f64,
    /// Next point of the river.
    next: usize,
    home: f64,
}

/// Where he is going: compass heading, height above the sea, how far ahead he likes to be, and whether he
/// is showing off.
struct Way {
    heading: f64,
    height: f64,
    ahead: f64,
    fast: bool,
}

fn toward(from: V3, to: [f64; 2]) -> V3 {
    v3(to[0] - from.x, 0.0, to[1] - from.z)
}

impl Tuesday {
    /// The flight, and the player's own jet at the start of it.
    pub fn begin(law: Handling) -> (Tuesday, Flight) {
        let path = V3::from_heading(toward(START, GORGE[0]).heading(), 0.0);
        let right = V3::UP.cross(path);
        let halo = Flight::begin(law, START + path * 115.0 + right * 24.0 + V3::UP * 6.0, path, SPEED);
        let tuesday = Tuesday { parts: BY_HAND, part: 0, time: 0.0, halo, lost: 0.0, next: 0, home: 0.0 };
        (tuesday, Flight::begin(law, START, path, SPEED))
    }

    fn now(&self) -> Part {
        self.parts[self.part]
    }
    /// Which controls are to be taught. It can be changed until the first of them has been.
    pub fn teach(&mut self, easy: bool) {
        if self.part <= 1 {
            let parts = if easy { EASY } else { BY_HAND };
            if self.part == 1 && !std::ptr::eq(parts, self.parts) {
                self.time = 0.0;
            }
            self.parts = parts;
        }
    }
    /// Before the good part.
    fn is_early(&self) -> bool {
        self.part < self.low()
    }
    fn low(&self) -> usize {
        self.parts.iter().position(|p| *p == Part::Low).unwrap_or(0)
    }
    /// Nothing is left to teach. He goes on home.
    pub fn over(&self) -> bool {
        self.now() == Part::Over
    }
    /// He has gone on ahead and need not be drawn.
    pub fn gone(&self, player: V3) -> bool {
        self.over() && (self.halo.jet.pos - player).length() > 3_000.0
    }
    /// The mouth of the gorge.
    fn gap(land: &dyn Land) -> V3 {
        v3(GORGE[0][0], land.height(GORGE[0][0], GORGE[0][1]) + 260.0, GORGE[0][1])
    }

    /// Once for each picture: ask for the next thing when the last is finished with. `can_look` is whether the
    /// thing in the player's hands can turn the pilot's head.
    pub fn direct(&mut self, teacher: &mut Teacher, seen: &Seen, land: &dyn Land, can_look: bool, dt: f64) {
        if self.over() && self.time > 0.0 || dt <= 0.0 {
            return;
        }
        let begins = self.time == 0.0;
        self.time += dt;
        let skipped = self.now() == Part::Look && !can_look;
        if begins && !skipped {
            self.ask(teacher, seen, land);
        }
        if self.now() == Part::River
            && !teacher.busy()
            && !teacher.asking_something()
            && let Some(halo) = seen.lead
        {
            // Nothing is said unless he is getting away.
            let to = halo.pos - seen.jet.pos;
            if wrap_pi(to.heading() - seen.jet.vel.heading()).abs() > deg(28.0) {
                teacher.want(Want::new(Skill::Follow));
            }
        }
        let left = toward(seen.jet.pos, GORGE[0]).length();
        let finished = match self.now() {
            Part::Open => !teacher.busy(),
            Part::River => self.next >= GORGE.len() - 1 || self.time > 60.0,
            Part::Look if skipped => true,
            Part::Over => false,
            _ => teacher.take_done().is_some(),
        };
        if finished {
            if self.now() == Part::River {
                teacher.clear();
            }
            self.go(self.part + 1);
        } else if self.now() != Part::Open && self.is_early() && left < NEAR && seen.present && !teacher.showing() {
            // A quick jet or a slow start: the good part does not wait.
            teacher.clear();
            self.go(self.low());
        }
    }

    fn go(&mut self, part: usize) {
        (self.part, self.time) = (part, 0.0);
        log::info!("first flight: {:?}", self.now());
    }

    fn ask(&mut self, teacher: &mut Teacher, seen: &Seen, land: &dyn Land) {
        while teacher.take_done().is_some() {}
        let want = |skill, to| Want::new(skill).toward(to).aloud();
        match self.now() {
            Part::Open => teacher.say("tuesday.open"),
            Part::Roll => teacher.want(want(Skill::Roll, Toward::Nothing)),
            Part::Hold => teacher.want(want(Skill::Hold, Toward::Nothing)),
            Part::Turn => teacher.want(want(Skill::Turn, Toward::Nothing)),
            Part::Level => teacher.want(want(Skill::Level, Toward::Nothing)),
            Part::Settle => teacher.want(Want::new(Skill::Level)),
            Part::Lean => teacher.want(want(Skill::Lean, Toward::Lead)),
            Part::LetGo => teacher.want(want(Skill::LetGo, Toward::Nothing)),
            Part::Climb => teacher.want(want(Skill::Climb, Toward::Nothing)),
            Part::Height => teacher.want(want(Skill::Height, Toward::Height(HIGHER))),
            Part::Look => teacher.want(want(Skill::Look, Toward::Nothing)),
            Part::Power if !teacher.easy => teacher.want(want(Skill::Power, Toward::Lead)),
            Part::Power => teacher.want(want(Skill::Power, Toward::Nothing)),
            Part::Point => teacher.want(want(Skill::Point, Toward::Place(Self::gap(land)))),
            Part::Low => {
                teacher.say("low.before");
                teacher.want(want(Skill::Low, Toward::Ground(LOW)));
            }
            Part::River => {}
            Part::Compass => {
                let home = to_deg((HOME - seen.jet.pos).heading()).rem_euclid(360.0);
                self.home = deg((home / 10.0).round() * 10.0);
                teacher.want(want(Skill::Compass, Toward::Heading(self.home)));
            }
            Part::Over => {
                teacher.say("tuesday.end");
                teacher.known.meet_all();
                teacher.known.begun = true;
                teacher.unsaved = true;
            }
        }
    }

    /// Halo's part of one tick.
    pub fn step(&mut self, player: &Jet, land: &dyn Land) {
        let way = self.way(player, land);
        let jet = &self.halo.jet;
        let along = player.vel.unit_or(V3::FORWARD);
        let apart = jet.pos - player.pos;
        // He keeps his place by his speed, a little ahead of whatever the player is doing.
        let short = way.ahead - apart.dot(along);
        let speed = if self.over() { 440.0 * KT } else { (player.cas() + (0.10 * short).clamp(-45.0, 70.0)).clamp(170.0 * KT, 640.0 * KT) };
        let climb = ((way.height - jet.pos.y) / 900.0).clamp(-deg(9.0), deg(9.0));
        let ring = Ring { heading: way.heading, climb, power: if way.fast && self.time < 7.0 { 1.0 } else { 0.0 }, speed, still: 0.0 };
        self.halo.step(&Intent::Ring(ring), land);
        // Lost him? He comes past again, from behind.
        let astray = apart.length() > 2_500.0 && !way.fast && !self.over() || self.halo.crashed.is_some();
        self.lost = if astray { self.lost + DT } else { 0.0 };
        if self.lost > 3.0 {
            self.lost = 0.0;
            let flat = V3::from_heading(player.vel.heading(), 0.0);
            let beside = player.pos - flat * 200.0 + V3::UP.cross(flat) * 70.0 + V3::UP * 25.0;
            let clear = v3(beside.x, beside.y.max(land.height(beside.x, beside.z) + 90.0), beside.z);
            self.halo = Flight::begin(self.halo.jet.law, clear, flat, player.cas() + 45.0 * KT);
        }
    }

    fn way(&mut self, player: &Jet, land: &dyn Land) -> Way {
        let at = self.halo.jet.pos;
        let direct = toward(at, GORGE[0]).heading();
        let far = toward(at, GORGE[0]).length() > NEAR;
        // To one side for the first turn, and round in a circle when he is there before anybody is ready.
        let heading = match self.now() {
            _ if !far && self.is_early() => direct - deg(100.0),
            Part::Lean | Part::Turn => direct + deg(42.0),
            // Away to the left, for them to come after.
            Part::Power if std::ptr::eq(self.parts, BY_HAND) => direct - deg(70.0),
            // Where they can see him, wherever they have got to.
            Part::LetGo | Part::Roll | Part::Hold | Part::Level | Part::Settle | Part::Climb | Part::Height | Part::Look | Part::Power => {
                let flat = V3::from_heading(player.vel.heading(), 0.0);
                (player.pos + flat * 1_500.0 + V3::UP.cross(flat) * 24.0 - at).heading()
            }
            _ => direct,
        };
        let plain = |height: f64| Way { heading, height, ahead: 120.0, fast: false };
        match self.now() {
            Part::Open | Part::Lean | Part::LetGo | Part::Roll | Part::Hold | Part::Turn | Part::Level => plain(START.y + 10.0),
            Part::Climb => plain(at.y.max(START.y) + 130.0),
            Part::Height | Part::Look => plain(HIGHER),
            Part::Power if std::ptr::eq(self.parts, BY_HAND) => Way { ahead: 260.0, ..plain(HIGHER) },
            Part::Settle => plain(HIGHER),
            Part::Power => Way { ahead: 900.0, fast: true, ..plain(HIGHER) },
            Part::Point => Way { ahead: 180.0, ..plain(HIGHER) },
            Part::Low | Part::River => self.down_the_river(land),
            Part::Compass | Part::Over => {
                let home = if self.over() { (HOME - at).heading() } else { self.home };
                Way { heading: home, height: 700.0, ahead: 140.0, fast: false }
            }
        }
    }

    fn down_the_river(&mut self, land: &dyn Land) -> Way {
        let at = self.halo.jet.pos;
        if self.next == 0 {
            // Wherever it is nearest, with room to turn into it.
            let near = |i: usize| toward(at, GORGE[i]).length();
            let first = (0..GORGE.len() - 4).min_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or(0);
            self.next = if near(first) < 2_500.0 { first + 1 } else if first > 0 { first } else { 0 };
        }
        while self.next < GORGE.len() - 1 && toward(at, GORGE[self.next]).length() < 1_150.0 {
            self.next += 1;
        }
        let heading = toward(at, GORGE[self.next]).heading();
        // Down to the water, but never lower than the banks he is about to cross.
        let banks = (1..=10).map(|i| at + self.halo.jet.vel * (0.35 * f64::from(i))).map(|p| land.height(p.x, p.z)).fold(0.0, f64::max);
        let under = land.height(at.x, at.z);
        Way { heading, height: (under + LOW).max(banks + 40.0), ahead: 130.0, fast: false }
    }

    /// Land has come that may be higher than what was there.
    pub fn lift(&mut self, land: &dyn Land, clear: f64) {
        let pos = &mut self.halo.jet.pos;
        pos.y = pos.y.max(land.height(pos.x, pos.z) + clear);
    }

    /// Halo, for the picture.
    pub fn halo(&self, land: &dyn Land) -> JetFrame {
        JetFrame { id: HALO, side: Side::Friend, ..self.halo.frame(land).player }
    }

    /// While somebody is finding out what the controls do, they do less of it: a key held down would otherwise
    /// be seven times the weight of the pilot.
    pub fn easy_going(&self) -> bool {
        self.part <= self.low()
    }

    /// Whether anything about the runway belongs on the display yet.
    pub fn hides(&self, item: Item) -> bool {
        item == Item::Runway && !self.over()
    }
}
