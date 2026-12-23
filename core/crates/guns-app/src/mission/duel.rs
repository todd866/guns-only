//! A training fight: one other in the air, no weapons, and a camera that decides. The parts are in [`crate::duel`]; this puts
//! them together as a mission, one round after another, each a little harder than the last one that was won.

use crate::career::Career;
use crate::duel::{Bring, Circle, End, Fighter, Level, Other, Place, Round, Rules, Sight, Start, going_round_with, pull, turning_speed};
use crate::flight::{Flight, Intent};
use crate::hands::Look;
use crate::land::Land;
use crate::mission::Mission;
use crate::mission::rejoin::LEADER;
use crate::mission::run::{Base, Stage};
use crate::wing::{Body, Friend, Wing};
use guns_core::math::{G0, approach, asin, atan2, lag, ramp};
use guns_core::units::{FT, KT, deg};
use guns_core::{Frame, V3};
use guns_flight::{Power, Stick, f22};

/// Everything there is to say about one opponent. OPPONENTS.md in `duel` says how to make another.
#[derive(Debug)]
pub struct Setup {
    /// What he is called on the glass.
    pub who: &'static str,
    pub rules: Rules,
    pub bring: Bring,
    /// Where he begins, and how good he is. A round that is won brings the next.
    pub rungs: &'static [Rung],
}

/// There is one of each.
impl PartialEq for Setup {
    fn eq(&self, other: &Setup) -> bool {
        std::ptr::eq(self, other)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rung {
    pub place: Place,
    pub level: usize,
    pub skill: Level,
}

/// The player behind him, beside him, and coming at him.
const AHEAD: Place = Place { ahead: 1_500.0, right: 250.0, above: 0.0, turned: 0.0, knots: 350.0 };
const BESIDE: Place = Place { ahead: 0.0, right: 2_200.0, above: 0.0, turned: 0.0, knots: 350.0 };
const HEAD_ON: Place = Place { ahead: 6_000.0, right: -500.0, above: 0.0, turned: 180.0, knots: 350.0 };

const LEVELS: [Level; 4] = [
    Level { g: 2.8, late: 1.2, keen: 0.6, eases: 6.0 },
    Level { g: 3.8, late: 0.8, keen: 0.9, eases: 4.0 },
    Level { g: 5.0, late: 0.45, keen: 1.3, eases: 2.0 },
    Level { g: 6.5, late: 0.2, keen: 1.8, eases: 0.0 },
];

const fn rung(place: Place, level: usize) -> Rung {
    Rung { place, level: level + 1, skill: LEVELS[level] }
}

/// The same jet as the player's.
pub static HALO: Setup = Setup {
    who: "HALO",
    rules: Rules {
        circle: Circle { half: 6.0, reach: 3_000.0 * FT, holds: 1.0, head_on: 45.0 },
        limit: 105.0,
        floor: 5_000.0 * FT,
        grace: 4.0,
        apart: 500.0 * FT,
    },
    bring: Fighter::bring,
    rungs: &[rung(AHEAD, 0), rung(BESIDE, 0), rung(HEAD_ON, 0), rung(BESIDE, 1), rung(HEAD_ON, 1), rung(BESIDE, 2), rung(HEAD_ON, 2), rung(HEAD_ON, 3)],
};

/// The player is the first of the two.
pub const YOU: usize = 0;
pub const HIM: usize = 1;

/// How far the picture turns toward him by itself, right and up, degrees: less than would lose the nose.
const TURNS: (f64, f64) = (15.0, 7.0);
/// The hardest that easy flying turns, G, and climbs or goes down. The speed it keeps is right for the first.
const PULLS: f64 = 6.0;
const CLIMBS: f64 = 2.5;
/// With the nose this near him it goes round with him, and further off than the second not at all, degrees. And how near him a
/// thumb's ring has to be to hold on to him.
const HELPS: (f64, f64) = (12.0, 25.0);
const HOLDS: f64 = 14.0;
/// It helps nobody whose hands have been still for this long, seconds.
const RESTS: f64 = 2.5;
/// Coming up behind him faster than this is too fast, m/s.
const RUSHES: f64 = 45.0;
/// A hint stays at least this long, seconds.
const STAYS: f64 = 1.2;
/// It is over and flown on a moment before the result is there, seconds.
const SEEN: f64 = 0.7;

/// One thing to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hint {
    #[default]
    None,
    TooLow,
    HeHasYou,
    /// He is behind, or off the side.
    Turn,
    SlowDown,
    /// He will be past him.
    TooFast,
    TooSlow,
    Closer,
    HeadOn,
    Circle,
    HoldIt,
}

pub struct Duel {
    pub setup: &'static Setup,
    /// How many rungs have been won, ever.
    pub won: usize,
    /// The one that this is.
    rung: usize,
    pub round: Round,
    other: Option<Box<dyn Other>>,
    pub hint: Hint,
    hinted: f64,
    over: f64,
    look: Look,
    /// How far over a stick or a key is by now: right, and back.
    lean: [f64; 2],
    /// What his hands last asked for, and how long they have been still.
    wish: [f64; 2],
    rested: f64,
    /// Where he is in the picture that is about to be drawn.
    seen: Option<V3>,
}

impl Duel {
    pub fn new(setup: &'static Setup, mission: &Mission, career: &Career) -> Duel {
        let won = (0..2).filter_map(|hands| career.best(mission.id, hands)).fold(0.0, f64::max) as usize;
        Duel { setup, won, rung: won.min(setup.rungs.len() - 1), round: Round::default(), other: None, hint: Hint::None, hinted: 0.0, over: 0.0, look: Look::default(), lean: [0.0; 2], wish: [0.0; 2], rested: 0.0, seen: None }
    }

    pub fn rung(&self) -> &'static Rung {
        &self.setup.rungs[self.rung]
    }
    pub fn is_last(&self) -> bool {
        self.rung + 1 == self.setup.rungs.len()
    }
    pub fn other(&self) -> Option<&dyn Other> {
        self.other.as_deref()
    }
    pub fn seen(&self) -> Option<V3> {
        self.seen
    }

    /// The other is not there until somebody has touched the controls: see [`Duel::step`].
    pub fn begin(&mut self, flight: &mut Flight) {
        self.rung = self.won.min(self.setup.rungs.len() - 1);
        (self.round, self.other, self.hint, self.hinted, self.over, self.look) = (Round::default(), None, Hint::None, 0.0, 0.0, Look::default());
        (self.seen, self.lean) = (None, [0.0; 2]);
        flight.wing = Wing::default();
    }

    fn arrive(&mut self, flight: &mut Flight, land: &dyn Land) {
        let Rung { place, skill, .. } = *self.rung();
        let (pos, way) = place.from(flight.jet.pos, flight.jet.vel);
        let other = (self.setup.bring)(&Start { pos, way, cas: place.knots * KT, level: skill, law: flight.jet.law });
        let mut friend = Friend::new(LEADER, Body::Person(Box::new(other.person(land))), Vec::new());
        friend.kind = other.kind();
        flight.wing = Wing::of(vec![friend]);
        self.other = Some(other);
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame, land: &dyn Land) {
        if self.other.is_none() {
            self.arrive(flight, land);
        }
        let Some(other) = &mut self.other else { return };
        let me = Sight::of(&frame.player);
        let friend = &mut flight.wing.friends[0];
        if std::mem::take(&mut friend.fallen) {
            other.hit();
        }
        other.step(&me, &self.setup.rules, land);
        let person = other.person(land);
        friend.body = Body::Person(Box::new(person));
        if !frame.player.alive || b.stage != Stage::Fly {
            return;
        }
        let him = Sight::of(&person.frame);
        let height = |s: &Sight| s.pos.y - land.height(s.pos.x, s.pos.z);
        self.round.step(&self.setup.rules, &[me, him], [height(&me), height(&him)]);
        self.think(&me, &him, height(&me), flight);
        if self.round.ended.is_some() {
            self.over += guns_core::DT;
            if self.over > SEEN {
                b.to(Stage::Done);
            }
        }
    }

    /// The one thing that would help most.
    fn think(&mut self, me: &Sight, him: &Sight, height: f64, flight: &Flight) {
        let (rules, jet) = (&self.setup.rules, &flight.jet);
        let c = &rules.circle;
        let to = him.pos - me.pos;
        let (far, off) = (to.length(), me.nose.angle_to(to));
        let corner = turning_speed(jet, PULLS);
        let hint = if height < rules.floor + 60.0 {
            Hint::TooLow
        } else if self.round.holds[HIM].on {
            Hint::HeHasYou
        } else if c.is_head_on(me, him) && off < deg(50.0) && far < 3.0 * c.reach {
            Hint::HeadOn
        } else if self.round.holds[YOU].on {
            Hint::HoldIt
        } else if jet.cas() < 0.5 * corner {
            Hint::TooSlow
        } else if off > deg(35.0) {
            if jet.cas() > 1.2 * corner { Hint::SlowDown } else { Hint::Turn }
        } else if c.is_near(me, him) && -to.dot(him.vel - me.vel) / far > RUSHES {
            Hint::TooFast
        } else if c.is_near(me, him) || off > deg(12.0) {
            Hint::Circle
        } else {
            Hint::Closer
        };
        self.hinted += guns_core::DT;
        let urgent = matches!(hint, Hint::TooLow | Hint::HeHasYou | Hint::HoldIt);
        if hint != self.hint && (urgent || self.hinted > STAYS || self.hint == Hint::None) {
            (self.hint, self.hinted) = (hint, 0.0);
        }
    }

    pub fn pass_time(&mut self, b: &mut Base, dt: f64, frame: &Frame, career: &mut Career) {
        // The picture leans toward him, as far as it can and keep the nose.
        let him = frame.jet(LEADER);
        self.seen = him.map(|h| h.pos);
        let to = him.map_or(V3::FORWARD, |h| frame.player.att.unrotate(h.pos - frame.player.pos).unit_or(V3::FORWARD));
        let wanted = Look { right: atan2(to.x, to.z).clamp(-deg(TURNS.0), deg(TURNS.0)), up: asin(to.y.clamp(-1.0, 1.0)).clamp(-0.4 * deg(TURNS.1), deg(TURNS.1)) };
        let share = lag(dt, 0.5);
        self.look.right += (wanted.right - self.look.right) * share;
        self.look.up += (wanted.up - self.look.up) * share;
        if b.stage == Stage::Done && self.round.ended.and_then(End::winner) == Some(YOU) && self.won == self.rung {
            self.won += 1;
            b.record.score = self.won as f64;
            b.record.new_best = career.better(b.mission.id, usize::from(b.remote), self.won as f64);
            b.cues.push(crate::mission::run::Cue::NewBest);
        }
    }

    /// How far the picture turns toward him, from either seat. A narrow one has less room to do it in and keep the nose.
    pub fn look(&self, shape: f64) -> Look {
        Look { right: self.look.right * (shape / 1.5).min(1.0), ..self.look }
    }

    /// Easy flying is another thing here than anywhere else: the stick says which way to turn, and how hard, and let go the jet flies
    /// straight on. Close behind him with the nose nearly on him it goes round as he does, and only the last of it is the player's.
    /// For a thumb, the ring is where the nose goes, and near him it holds on to him.
    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, dt: f64) -> Intent {
        if !helped {
            return intent;
        }
        let jet = &flight.jet;
        let nose = jet.att.forward();
        let him = flight.wing.friends.first().map(Friend::spot);
        let (mut speed, mut with, mut to) = (turning_speed(jet, PULLS), V3::ZERO, None);
        if let Some(him) = him.filter(|h| h.vel.dot(jet.vel) > 0.0) {
            let way = him.pos - jet.pos;
            let (far, reach, off) = (way.length(), self.setup.rules.circle.reach, nose.angle_to(way));
            if far < 1.5 * reach {
                let near = 1.0 - ramp(off, deg(HELPS.0), deg(HELPS.1));
                with = going_round_with(jet, &Sight { pos: him.pos, vel: him.vel, nose }) * near;
                to = Some(way);
                if off < deg(40.0) {
                    speed = (him.cas + 0.08 * (far - 0.5 * reach)).clamp(0.6 * speed, 1.2 * speed);
                }
            }
        }
        let power = |push: f64| match push {
            p if p > 0.5 => Power::Lever(f22::LEVER_MAX),
            p if p < -0.5 => Power::Lever(0.0),
            _ => Power::Speed(speed),
        };
        // Only for somebody who is trying.
        let wish = match intent {
            Intent::Lean(l) => [l.right, l.pull],
            Intent::Ring(r) => [r.heading, r.climb],
            _ => [0.0; 2],
        };
        let rests = matches!(intent, Intent::Ring(_)) && wish == self.wish || wish == [0.0; 2];
        self.rested = if rests { self.rested + dt } else { 0.0 };
        self.wish = wish;
        if self.rested > RESTS {
            (with, to) = (V3::ZERO, None);
        }
        let along = jet.vel.unit_or(nose);
        let (turn, power) = match intent {
            Intent::Lean(l) => {
                for (now, want) in self.lean.iter_mut().zip([l.right, l.pull]) {
                    // A key is all or nothing, and a tap is not.
                    *now = approach(*now, want.clamp(-1.0, 1.0), dt / if want.abs() > now.abs() { 0.35 } else { 0.15 });
                }
                let [right, up] = self.lean;
                let level = V3::UP.cross(along).unit_or(jet.att.right());
                // Let go, it comes back to level by itself.
                let back = if up == 0.0 && with == V3::ZERO { (-0.4 * along.y * jet.vel.length()).clamp(-0.6 * G0, G0) } else { 0.0 };
                (level * (right * PULLS * G0) + V3::UP * (up * CLIMBS * G0 + back) + with, power(l.power))
            }
            Intent::Ring(r) => {
                let ring = r.direction();
                // The way he goes is put on the ring; and on him, it is the nose.
                let held = to.filter(|to| ring.angle_to(*to) < deg(HOLDS));
                let to = held.map_or(ring, |to| to.unit_or(ring));
                let from = if held.is_some() && nose.angle_to(to) < deg(20.0) { nose } else { along };
                (to.reject(from).unit_or(V3::ZERO) * (1.6 * from.angle_to(to) * jet.vel.length()) + with, power(r.power))
            }
            other => return other,
        };
        Intent::Stick(Stick { power, ..pull(jet, turn.clamp_length(PULLS * G0), PULLS + 0.5) })
    }
}
