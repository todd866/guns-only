//! The other one: a jet like the player's, with a mind and a gun. It is flown by [`Flight::step`] with a stick, as the player is,
//! so it does nothing that the jet cannot. It knows only what it could see, it has to point and wait before it fires as anybody
//! must, and the lower its level the more it misses.
//!
//! He flies as anybody would who means to get behind somebody with a gun and stay there:
//!
//! - The engines are at everything from the first. He pulls no harder than keeps him at the speed at which his turn is best,
//!   and when he has less than that he lets up until it comes back. He spends speed to shoot or to come round after a climbing break.
//! - He goes for a place behind the other one, and not after the other one: whoever goes round is met sooner inside his circle
//!   than on it. See [`against_the_tide`].
//! - He fires when his nose has been a moment where he thinks a round would meet the other one. What he thinks is off by as
//!   much as his level says, so at the lowest levels most of what he fires goes by: it is seen and heard.

use super::gun::{self, M61, Trigger};
use crate::duel::{Level, Sight, going_round_with, pull, turning_speed};
use crate::flight::{Flight, Intent};
use crate::land::Land;
use crate::safety::roll_to;
use guns_core::math::{FRAC_PI_2, G0, TAU, atan2, cos, lag, lerp, ramp, sin, sq, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{DT, Quat, V3};
use guns_flight::{Handling, Jet, Power, Stick, f22};
use std::collections::VecDeque;

/// How he sets about a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Stays and turns with him.
    Turn,
    /// Runs level when somebody is behind him, and comes back head on.
    Run,
    /// Rolls out of the way when somebody is behind him.
    Roll,
}

impl Sort {
    pub const ALL: [Sort; 3] = [Sort::Turn, Sort::Run, Sort::Roll];

    /// What he is called on the glass.
    pub fn name(self) -> &'static str {
        match self {
            Sort::Turn => "TURNER",
            Sort::Run => "RUNNER",
            Sort::Roll => "ROLLER",
        }
    }
}

/// What he is about, which the fight says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terms {
    /// Head on. He holds his fire, and at the merge he breaks: each sort in its own way.
    Merge,
    /// The fight is on.
    Fight,
    /// The other one has had enough. He breaks off, and flies about where he is until he is found again.
    Break,
}

/// How good he is, as a rung from nothing: 0 is the first level and nothing is higher than the last of [`WIDE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub sort: Sort,
    pub skill: u8,
}

/// One look this often, seconds.
const LOOKS: f64 = 0.1;
/// This many looks older than the one he flies by go to say how the other one is turning.
const WAS: usize = 6;
/// Sight range in metres.
const EYES: f64 = 9_000.0;
/// Maximum angle from the nose in degrees, to either side.
const LOOK_BACK: [f64; 4] = [110.0, 110.0, 140.0, 160.0];
/// The last group of three before the aces.
const DUELLIST: u8 = 2;
/// At the repeating top of the ladder he looks over his shoulder as
/// far as the scripted expert. Both still have a blind cone aft.
pub(super) const ACE: u8 = 3;

/// How good he is at each level, from the first: the hardest he pulls, how old what he sees is, and how quickly he puts his
/// nose where he wants it. Harder than in the fight with a camera, where the point is to hold a circle on him.
const SKILLS: [Level; 4] = [
    Level { g: 6.5, late: 1.0, keen: 1.0, eases: 0.0 },
    Level { g: 7.25, late: 0.6, keen: 1.4, eases: 0.0 },
    Level { g: 8.5, late: 0.3, keen: 2.1, eases: 0.0 },
    Level { g: 9.0, late: 0.15, keen: 2.6, eases: 0.0 },
];
fn level(step: Step) -> Level {
    let level = SKILLS[usize::from(step.skill)];
    if step.sort == Sort::Turn && step.skill == 0 { Level { g: FIRST_PULL, ..level } } else { level }
}
/// He goes on from what he last saw for this long without seeing it, seconds, and then has lost it. A good one keeps at it
/// longer.
const BLIND: [f64; 4] = [9.0, 11.0, 13.0, 16.0];
/// How far his aim is off, degrees, at each level from the first. A round strikes from within 7 m of the middle of a fighter,
/// which is half a degree at 800 m: so the first level, off by seven tenths of a degree, misses half of what it fires at that
/// range, and the last, off by a quarter, little; and what misses goes by close enough to be heard. How long his nose
/// has to be where he thinks a round would meet the other one before he fires, seconds. And how near it has to be for him to
/// believe it is there, degrees: a new one is sure he is on when he is three degrees off it.
pub const WIDE: [f64; 4] = [0.7, 0.5, 0.35, 0.25];
pub const WAIT: [f64; 4] = [0.6, 0.4, 0.25, 0.15];
const ON: [f64; 4] = [3.0, 1.8, 1.0, 0.6];
/// How long he holds the trigger, and how long he leaves it before he holds it again, seconds. A new one rattles it off, and
/// thinks between.
const BURST: [f64; 4] = [0.5, 1.0, 1.6, 2.2];
const PAUSE: [f64; 4] = [2.0, 1.0, 0.5, 0.25];
/// Firing, he goes on until his nose is this many times [`ON`] from where he thinks it should be, and only while the other one
/// is this much further off than he fires from.
const OFF: f64 = 2.0;
const WIDENS: f64 = 1.1;
/// His aim is off, and it wanders this quickly about the truth, radians a second, each way: slowly, as a hand drifts and not
/// as a wing shakes. What it wanders by is [`WIDE`].
const DRIFTS: (f64, f64) = (0.31, 0.23);
/// He fires at nothing further than this, metres.
const RANGE: f64 = 900.0;

/// He goes for a place this far behind the other one, metres, pulled in towards the middle of the other one's turn by as much
/// of the way as he is round behind him: see [`inside`]. He never quite comes up to it, so it is nearer than a gun needs.
const TRAIL: f64 = 300.0;
/// Within reach of his rounds his nose goes for the shot, and he pulls all he has for it; from this far off none of it. Metres.
const SET: f64 = 1_700.0;
/// He trusts the other one to go on turning as he is for this long, seconds. Beyond the time it would take him to come up
/// with him, he trusts it less and less.
const TRUST: f64 = 10.0;
/// What has to be made good of the course, as a share of his speed, for it to be worth pointing across the sky for. Less
/// than a tenth of it is all but standing still, round after the other one.
const LEAST_MADE: f64 = 0.1;
/// No quicker a turn of the other one's is allowed for than this, radians a second. A turn he has lost sight of is not
/// allowed for at all.
const STEADIEST: f64 = 0.35;
/// His idea of how the other one is turning settles over so many seconds, so that a wobble is not taken for a turn.
const SETTLES: f64 = 1.0;
/// How quickly he takes in how fast the place he fires at is going round, seconds: it comes a step at a time, with each look.
/// And no more of a step is taken for one than this, radians, for it can jump.
const SWIFTLY: f64 = 0.25;
const A_STEP: f64 = 0.05;
/// Over this much of the speed at which his turn is best he pulls all he has.
const SWIFT: f64 = 1.25;
/// He closes from far back and eases off from close in, so that he stays where his rounds reach: how much faster he closes
/// for each metre over this far off, metres a second, and the most and least of it.
const TRAILING: f64 = 500.0;
const GENTLY: (f64, f64, f64) = (0.07, -30.0, 60.0);
/// The least he pulls while he takes his speed back, G.
const LEAST: f64 = 2.0;

/// Somebody is behind him from this near, more than this round from his nose, with their nose within this of him, and for this
/// long: a trouble. It is as far as a round goes and a little more: further off a nose on him is nothing to turn from. Round a
/// circle together the other one is behind him half the time, and is no trouble while their nose is not on him. Metres,
/// degrees and seconds.
const PRESSED: (f64, f64, f64, f64) = (1_200.0, 100.0, 15.0, 1.0);
/// The runner goes until he is this far off, or for this long, and then comes back head on. Metres and seconds.
const RUNS: (f64, f64) = (2_600.0, 9.0);
/// The roller banks this far, the other way this often. Degrees and seconds.
const ROLLS: (f64, f64) = (75.0, 2.2);
/// With somebody behind him the turner reverses: he rolls through for this long, this often. Seconds.
const REVERSES: (f64, f64) = (1.1, 4.0);
/// At the merge the turner breaks this hard, from this near, and the roller with this much of his pull. The runner does not break at
/// all: it goes through, and comes back. Degrees and metres.
const BREAKS: (f64, f64, f64) = (80.0, 1_000.0, 0.6);
/// The very first one pulls less than the others of his level, so that somebody new can stay behind him. G.
const FIRST_PULL: f64 = 4.75;
/// The first turner waits until the pass is close before banking, metres.
const FIRST_BREAK: f64 = 900.0;
/// Seconds to allow the turn to finish after losing contact,
/// then seconds to extend straight before turning back across the pass.
const SEARCH_AFTER: f64 = 7.0;
const LEVEL_SEARCH: f64 = 3.0;
/// Seconds to sweep back. If a pursuer stays in the blind cone through
/// the sweep, open the circle again before they overtake.
const SWEEP: f64 = 18.0;
/// Head on, he means to pass this far from the other one, metres; once past the turner holds his break for this long, and the
/// roller his jink, seconds.
const CLEARS: f64 = 450.0;
const HOLDS: f64 = 2.5;
/// A reversal includes the roll through level and the new break. Leave
/// at least as much time for pursuit before considering another one.
const REVERSAL: f64 = 2.0 * HOLDS;
const JINKS: f64 = 1.2;
/// Seconds to stay in the bank after entering below the best turn speed.
const SLOW_BREAK: f64 = 4.5;
/// Broken off, he comes back towards where he was once he is this far from it, and holds this speed, knots and degrees of bank.
const LOITERS: (f64, f64, f64) = (7_000.0, 330.0, 40.0);
/// How steeply up a good turner pulls at the merge before letting it go into a turn, and from how hard a pull. Degrees and G.
const RISES: (f64, f64) = (40.0, 7.0);

// How he flies, as the mind of the camera fight flies: see duel/mind.rs.
const EVERY: f64 = 13.0;
/// Out of every [`EVERY`] seconds he lets up for this many, at each level from the first, and what is left of his pull then.
const EASES: [f64; 4] = [2.5, 1.5, 0.7, 0.0];
const EASED: f64 = 0.5;
const PASS: f64 = 350.0;
const MEETS: (f64, f64) = (1.6, 7.5);
const RUNS_PAST: f64 = 60.0;
const MINDS: (f64, f64) = (250.0, 7.0);
const LEVELS: f64 = 5.0;
const ROUND: f64 = 60.0;
const CHANGES: f64 = 35.0;

/// What he makes of the other one.
struct Known {
    /// Where he is now, as he thinks: what he last saw, gone straight on since.
    pos: V3,
    vel: V3,
    /// Where his nose was.
    nose: V3,
    /// How he is turning, m/s².
    turn: V3,
}

/// The middle of the turn of something at `pos`, going at `vel` and turning at `turn`: nothing if it is going straight.
pub fn middle(pos: V3, vel: V3, turn: V3) -> Option<V3> {
    // Only the acceleration across the flight path bends it. Thrust or
    // drag along the path cannot move the centre forward or aft.
    let normal = turn.reject(vel.unit_or(V3::ZERO));
    let bend = normal.length_sq();
    (vel.length_sq() * bend > 1e-6).then(|| pos + normal * (vel.length_sq() / bend))
}

/// The place to go for, which is behind the other one at `trail`, pulled in towards `about`, the middle of his turn, by as much
/// of the way as he is round ahead of me about it: `axis` is the way he turns. The further behind, the further in. There the sky
/// turns more slowly than I go, and I am round with him the sooner.
pub fn inside(me: V3, trail: V3, about: V3, axis: V3) -> V3 {
    let out = (me - about).reject(axis);
    let his = (trail - about).reject(axis);
    let ahead = atan2(axis.dot(out.cross(his)), out.dot(his));
    trail - his * (ahead.clamp(0.0, FRAC_PI_2) / 2.0).sqrt()
}

/// A slow reversal in the horizontal plane keeps crossing the same
/// circle. Roll past vertical with height in hand, then bring the lift
/// back up as the jet recovers speed or reaches its descent rate.
fn reversal_bank(spare: f64, climb: f64, deficit: f64, bank: f64, pull: f64) -> f64 {
    let room = ramp(spare + MINDS.1 * climb.min(0.0), 2.0 * MINDS.0, 3.0 * MINDS.0);
    let sink = deficit.clamp(0.0, CHANGES) * room;
    // As the wings roll through level, blend into the bank that gives
    // the required vertical component of the available lift.
    let vertical = ((-sink - climb) * 0.6 / G0).clamp(-1.5, 1.0);
    let hold = guns_core::math::acos(((1.0 + vertical) / pull).clamp(-1.0, 1.0));
    let steady = lerp(deg(BREAKS.0), hold, ramp(bank, 0.0, deg(30.0)));
    let dive = room * ramp(deficit, 0.0, 10.0) * ramp(climb, -CHANGES, -0.7 * CHANGES);
    lerp(steady, deg(120.0), dive)
}

pub struct Foe {
    pub flight: Flight,
    pub gun: Trigger,
    pub step: Step,
    /// The last few looks at the other one, the oldest first, and only those he could see.
    seen: VecDeque<(f64, Sight)>,
    since: f64,
    /// Seconds since he saw him.
    pub blind: f64,
    time: f64,
    /// How long his nose has been where he thinks a round would meet him.
    on: f64,
    /// His trigger is back.
    pub firing: bool,
    /// How long he has held it, and how long before he holds it again. Seconds.
    burst: f64,
    pause: f64,
    /// Where his aim is off to, radians: two phases of its own.
    wayward: [f64; 2],
    /// How the other one is turning, m/s²: what the last looks say, settled.
    his_turn: V3,
    /// Where he thought a round would meet the other one last, and how fast that goes round as he flies: settled, and radians
    /// a second.
    pointed: Option<V3>,
    point_goes: V3,
    /// How long he has been running, if he is.
    running: Option<f64>,
    /// Where he was when he broke off, once he has.
    home: Option<V3>,
    /// How long somebody has been behind him with their nose on him, seconds.
    pressed_for: f64,
    /// How long he has been turning one way with somebody behind him, and which way: seconds, and 1 right.
    turning: Option<(f64, f64)>,
    /// Where he went for last, the middle of the other one's turn and the turn of it he allowed for: for whoever watches.
    pub going: Option<(V3, V3, V3)>,
    /// How far round his nose was, last, from where he thinks a round would meet the other one.
    pub thinks: Option<f64>,
    /// Which way he broke at the merge, once he has: 1 right.
    breaking: Option<f64>,
    /// How much longer he holds that break once the merge is past, and which way.
    committed: Option<(f64, f64)>,
    /// Only a crossing reversal can trade height for speed this way.
    descending_reversal: bool,
    /// Finish rolling out and climbing even if the closing jet slips behind the tail.
    climb_until: f64,
}

/// Which way to go to come from `me` to `to`, going at `speed`, while everything goes on turning about `axis` through `about`.
/// The other one is turning, and whoever is turning with him is carried the same way: as a boat is carried by a tide, and has
/// to point across it to make the far shore. So pointed, he comes to the place he goes for and does not go round after the
/// other one. With no turn it is straight there; and where nothing is to be made of the course in spite of the sky, straight
/// for it is the most of it there is.
pub fn against_the_tide(me: V3, speed: f64, to: V3, about: V3, axis: V3) -> V3 {
    let tide = axis.cross((me - about).reject(axis));
    let course = (to - me).unit_or(V3::FORWARD);
    let across = tide.reject(course);
    // Even a closing target cannot supply the sideways speed needed to
    // stay on this course. There is no intercept in the rotating frame.
    let remaining = sq(speed) - across.length_sq();
    if remaining < 0.0 {
        return course;
    }
    let made = remaining.sqrt();
    // What is made good along the course is this less what the tide carries along it.
    if made - tide.dot(course) > LEAST_MADE * speed { (course * made + across).unit() } else { course }
}

/// Leave the other jet to the left. Offset a point at the other jet's
/// distance by metres. Offsetting a unit direction would turn nearly 90°
/// even at the far end of a pass.
fn pass_to_right(wanted: V3, to: V3, far: f64) -> V3 {
    (wanted * far + V3::UP.cross(to).unit_or(V3::RIGHT) * PASS).unit_or(wanted)
}

impl Foe {
    pub fn new(law: Handling, pos: V3, way: V3, cas: f64, step: Step, seed: u64) -> Foe {
        let mut wayward = guns_core::Rng::stream(seed, "his aim", u64::from(step.skill) * 3 + step.sort as u64);
        Foe {
            flight: Flight::begin(law, pos, way, cas).trimmed(cas),
            gun: Trigger::full(M61),
            step,
            seen: VecDeque::new(),
            since: LOOKS,
            blind: 0.0,
            time: 0.0,
            on: 0.0,
            firing: false,
            burst: 0.0,
            pause: 0.0,
            wayward: [wayward.range(0.0, TAU), wayward.range(0.0, TAU)],
            his_turn: V3::ZERO,
            pointed: None,
            point_goes: V3::ZERO,
            going: None,
            thinks: None,
            running: None,
            home: None,
            pressed_for: 0.0,
            turning: None,
            breaking: None,
            committed: None,
            descending_reversal: false,
            climb_until: 0.0,
        }
    }

    /// The other one has had enough. From where he is now he goes, and comes back to it.
    pub fn break_off(&mut self) {
        self.home = Some(self.flight.jet.pos);
        (self.firing, self.on, self.running) = (false, 0.0, None);
    }

    pub fn jet(&self) -> &Jet {
        &self.flight.jet
    }

    /// His trigger is down. Nobody may fire until `cease` is false.
    pub fn wants(&self, cease: bool) -> bool {
        self.firing && !cease
    }

    /// Seconds his nose has been where he thinks a round would meet the other one.
    pub fn on_for(&self) -> f64 {
        self.on
    }

    /// Where his aim is off now, degrees: across, and up.
    fn error(&self) -> (f64, f64) {
        let wide = WIDE[usize::from(self.step.skill)];
        (wide * sin(DRIFTS.0 * self.time + self.wayward[0]), wide * sin(DRIFTS.1 * self.time + self.wayward[1]))
    }

    fn skill(&self) -> Level {
        level(self.step)
    }

    /// How many looks he keeps: the one he flies by, and enough older ones to say how the other one was turning.
    fn looks(&self) -> usize {
        (self.skill().late / LOOKS).round() as usize + 1 + WAS
    }

    /// What he makes of the other one now: the look that is as old as he is late, counted from the newest back, gone on since
    /// as it was going. The oldest look of all, with the one he flies by, says how it was turning.
    fn known(&mut self) -> Known {
        // Steer from the same delayed observation as the sight. On initial
        // acquisition keep the first bearing until the next look is usable.
        let Some((index, at, saw)) = self.observation() else {
            return Known { pos: V3::ZERO, vel: V3::ZERO, nose: V3::FORWARD, turn: V3::ZERO };
        };
        let turn = self.acceleration(index, at, saw);
        self.his_turn += (turn - self.his_turn) * lag(DT, SETTLES);
        // Once contact is lost, extrapolate straight after one missed look.
        let age = self.time - at;
        let turned = age.min(self.skill().late + LOOKS);
        let straight = age - turned;
        let vel = saw.vel + self.his_turn * turned;
        Known { pos: saw.pos + saw.vel * turned + self.his_turn * (0.5 * turned * turned) + vel * straight, vel, nose: saw.nose, turn: if straight > 0.0 { V3::ZERO } else { self.his_turn } }
    }

    fn observation(&self) -> Option<(usize, f64, Sight)> {
        let ready = self.time - self.skill().late;
        let index = self.seen.iter().rposition(|(when, _)| *when <= ready).unwrap_or(0);
        let &(at, saw) = self.seen.get(index)?;
        Some((index, at, saw))
    }

    fn acceleration(&self, index: usize, at: f64, saw: Sight) -> V3 {
        let (then, was) = self.seen[index.saturating_sub(WAS)];
        (saw.vel - was.vel) / (at - then).max(DT)
    }

    /// The sight needs the unsmoothed turn at the time of the shot.
    fn gun_track(&self) -> Option<Known> {
        let (index, at, saw) = self.observation()?;
        if at > self.time - self.skill().late { return None; }
        let age = self.time - at;
        let turn = self.acceleration(index, at, saw);
        Some(Known { pos: saw.pos + saw.vel * age + turn * (0.5 * age * age), vel: saw.vel + turn * age, turn, nose: saw.nose })
    }

    /// One tick. `player` is where the player is; `spare` is how far he is over the lowest he may be, metres.
    pub fn step(&mut self, player: &Sight, spare: f64, land: &dyn Land, terms: Terms) {
        self.time += DT;
        self.since += DT;
        let jet = &self.flight.jet;
        let to = player.pos - jet.pos;
        let far = to.length().max(1.0);
        let look = LOOK_BACK[usize::from(self.step.skill)];
        let sees = far < EYES && jet.att.forward().dot(to / far) > cos(deg(look));
        self.blind = if sees { 0.0 } else { self.blind + DT };
        // Only what he could see is remembered. What he saw goes on by itself in his mind until he sees it again.
        if self.since >= LOOKS && (sees || self.seen.is_empty()) {
            // A broken track is not a sequence of looks spaced a tenth of a second apart.
            if self.since > LOOKS + DT {
                self.seen.clear();
                self.his_turn = V3::ZERO;
                self.pointed = None;
                self.point_goes = V3::ZERO;
            }
            self.since = 0.0;
            self.seen.push_back((self.time, *player));
            while self.seen.len() > self.looks() {
                self.seen.pop_front();
            }
        }
        let him = self.known();
        let (stick, off) = self.seek(&him, sees, spare, terms);
        self.thinks = off;
        self.trigger(off, terms);
        self.flight.step_with(&Intent::Stick(stick), land, terms != Terms::Break);
        self.gun.pull(self.wants(terms != Terms::Fight));
    }

    /// His trigger. `off` is how far round his nose is from where he thinks a round would meet the other one, if he can see him
    /// to fire at all. He has to point and wait as anybody must, and once firing he holds it for a burst.
    fn trigger(&mut self, off: Option<f64>, terms: Terms) {
        let skill = usize::from(self.step.skill);
        let on = |near: f64| off.is_some_and(|off| off < deg(near));
        self.pause = (self.pause - DT).max(0.0);
        self.firing = if terms != Terms::Fight {
            false
        } else if self.firing {
            // A burst, and then a moment before the next. A nose gone well off stops it at once.
            self.burst += DT;
            if self.burst < BURST[skill] && on(ON[skill] * OFF) {
                true
            } else {
                self.pause = PAUSE[skill];
                false
            }
        } else if self.pause == 0.0 && on(ON[skill]) && self.on >= WAIT[skill] {
            self.burst = 0.0;
            true
        } else {
            false
        };
        self.on = if terms == Terms::Fight && !self.firing && on(ON[skill]) { self.on + DT } else { 0.0 };
    }

    /// The stick for this tick, and how far round his nose is from where he thinks a round would meet the other one, when he
    /// could see him and is near enough to fire.
    fn seek(&mut self, him: &Known, sees: bool, spare: f64, terms: Terms) -> (Stick, Option<f64>) {
        let jet = &self.flight.jet;
        let skill = usize::from(self.step.skill);
        let own = level(self.step);
        let first_turner = self.step.sort == Sort::Turn && skill == 0;
        let (along, nose, speed) = (jet.vel.unit_or(jet.att.forward()), jet.att.forward(), jet.vel.length().max(60.0));
        let to = him.pos - jet.pos;
        if terms == Terms::Break {
            // Wings near level at a cruise, and back towards where he was before he is far from it.
            let to = self.home.unwrap_or(jet.pos) - jet.pos;
            let bank = if to.length() > LOITERS.0 { (2.0 * wrap_pi(to.flat().heading() - jet.vel.heading())).clamp(-deg(LOITERS.2), deg(LOITERS.2)) } else { 0.0 };
            return (Stick { g: Some(1.0), roll: roll_to(jet, bank), power: Power::Speed(LOITERS.1 * KT), ..Default::default() }, None);
        }
        // Not to begin with, when there is most to see: now and then he lets up. Less than in the fight with a camera, where
        // nobody is shooting.
        let eased = self.time % EVERY > EVERY - EASES[skill];
        let level = Level { g: if eased { 1.0 + (own.g - 1.0) * EASED } else { own.g }, ..own };
        // The speed at which his turn is best at the pull he has. Nothing is worth going slower for, and what he takes back when
        // he has. A quarter more than it and over, he pulls all he has. Under that, less and less: a hard pull is not kept up
        // there, and what is spent on it is gone. All of it is spent only in place to shoot.
        let keep = turning_speed(jet, level.g);
        let kept = lerp(LEAST, level.g, ramp(jet.cas(), 0.8 * keep, SWIFT * keep));
        let low = spare < MINDS.0 - MINDS.1 * jet.vel.y;
        if terms == Terms::Merge {
            self.descending_reversal = false;
            // Head on. He goes for the other one, with everything on, each leaving the other to his left, until it is time to break.
            // Then he breaks the way his sort does, and holds it: a nose held on him head on has nothing left to hold on to.
            let passing = him.vel - jet.vel;
            let soon = (-to.dot(passing) / passing.length_sq().max(1.0)).clamp(0.0, 8.0);
            let far = to.length();
            // Trade height for an early turn across the pass. The runner
            // pulls less to keep speed in reserve for his extension.
            // The last roller before the aces also takes the low route,
            // with less bank and his usual reaction time and load limit.
            let dives = self.step.skill == ACE || self.step.skill == DUELLIST && self.step.sort == Sort::Roll;
            if dives && !low && self.time >= own.late {
                let side = *self.breaking.get_or_insert_with(|| if to.dot(jet.att.right()) < 0.0 { -1.0 } else { 1.0 });
                let (bank, load) = match self.step.sort {
                    Sort::Roll if self.step.skill == ACE => (140.0, level.g),
                    Sort::Turn | Sort::Roll => (120.0, level.g),
                    Sort::Run => (160.0, 8.0),
                };
                self.committed = Some((HOLDS, side));
                return (Stick { g: Some(load), roll: roll_to(jet, deg(bank) * side),
                    power: Power::Lever(f22::LEVER_MAX), ..Default::default() }, None);
            }
            // An experienced turner can see an early break. Follow it into
            // the turn instead of continuing the prearranged climb.
            let early = self.step.sort == Sort::Turn && skill >= 2
                && (him.turn.length() > 2.5 * G0 || self.breaking.is_some() && jet.lift_bank().abs() > deg(30.0));
            let break_at = if first_turner { FIRST_BREAK } else { BREAKS.1 };
            if far > break_at && !early {
                self.breaking = None;
                self.committed = None;
                // To where the other one will be, leaving them the length of a runway on his left.
                let wanted = (to + him.vel * soon + V3::UP.cross(to).unit_or(V3::RIGHT) * CLEARS).unit_or(along);
                return (Stick { power: Power::Lever(f22::LEVER_MAX), ..pull(jet, (wanted.reject(along) * speed).clamp_length(0.8 * G0), 1.5) }, None);
            }
            // The turner breaks into the pass, the roller banks away from it,
            // and the runner carries straight on.
            let side = *self.breaking.get_or_insert_with(|| if to.dot(jet.att.right()) < 0.0 { -1.0 } else { 1.0 });
            // Below turning speed the Roller pulls less, so carry the turn
            // longer before chasing the last sighting. Choose on entry, as
            // the jet can accelerate through that speed before the pass.
            self.committed.get_or_insert(match self.step.sort {
                Sort::Roll if jet.cas() < keep => (SLOW_BREAK, -side),
                Sort::Roll => (JINKS, -side),
                _ => (HOLDS, side),
            });
            let stick = match self.step.sort {
                Sort::Run => Stick { g: Some(1.0), roll: roll_to(jet, 0.0), power: Power::Lever(f22::LEVER_MAX), ..Default::default() },
                // A good one goes up as well, and lets the other one go underneath.
                Sort::Turn if early && !low => Stick { g: Some(level.g), roll: roll_to(jet, deg(BREAKS.0) * side), power: Power::Lever(f22::LEVER_MAX), ..Default::default() },
                Sort::Turn if own.g >= RISES.1 && jet.vel.elevation() < deg(RISES.0) => Stick { g: Some(level.g.min(kept)), roll: roll_to(jet, 0.0), power: Power::Lever(f22::LEVER_MAX), ..Default::default() },
                Sort::Turn => Stick { g: Some(level.g.min(kept)), roll: roll_to(jet, deg(BREAKS.0) * side), power: Power::Lever(f22::LEVER_MAX), ..Default::default() },
                Sort::Roll => Stick { g: Some(level.g.min(kept) * BREAKS.2), roll: roll_to(jet, -deg(ROLLS.0) * side), power: Power::Lever(f22::LEVER_MAX), ..Default::default() },
            };
            return (stick, None);
        }
        self.committed = self.committed.map(|(left, side)| (left - DT, side));
        if self.committed.is_none_or(|(left, _)| left <= 0.0) {
            self.descending_reversal = false;
        }
        let far = to.length().max(1.0);
        let passing = him.vel - jet.vel;
        // How near they come if neither does anything, and how soon.
        let soon = -to.dot(passing) / passing.length_sq().max(1.0);
        let meets = (0.0..lerp(MEETS.0, MEETS.1, ramp(passing.length(), 150.0, 400.0))).contains(&soon) && passing.length() > RUNS_PAST && (to + passing * soon).length() < PASS;
        // Somebody behind him, near, with their nose on him for a moment: he cannot see them, and they are a trouble. It is the
        // way he is going that says who is behind, and not his nose, which is still coming round after a pass of his own.
        let behind = far < PRESSED.0 && along.dot(to / far) < cos(deg(PRESSED.1)) && him.nose.dot(-to / far) > cos(deg(PRESSED.2));
        self.pressed_for = if behind { self.pressed_for + DT } else { 0.0 };
        // And somebody he has lost sight of, near enough to be about, he must suppose is there, turning to bring them into view
        // again. The runner does not run from what he cannot see.
        let lost = !sees && self.blind > BLIND[skill];
        let pressed = self.pressed_for > PRESSED.3 && sees;
        let everything = Power::Lever(f22::LEVER_MAX);
        // A slow crossing just behind the wing can become a collision
        // before the normal passing speed threshold is reached. Roll
        // out and climb clear of a jet closing from below at any height.
        if sees && far < 200.0 && to.y < 0.0
            && passing.dot(to / far) < -10.0 && nose.dot(to / far) < 0.0
        {
            self.climb_until = self.time + 2.0;
        }
        if self.time < self.climb_until {
            return (Stick { g: Some(level.g.min(5.0)), roll: roll_to(jet, 0.0), power: everything, ..Default::default() }, None);
        }
        // The pull can finish while the two aircraft are still almost
        // alongside. Unload and extend before rolling back down across
        // the pursuer. Limit the extension if contact has gone stale.
        if self.climb_until > 0.0 {
            if far < PASS && self.time - self.climb_until < MEETS.1 {
                return (Stick { g: Some(1.0), roll: roll_to(jet, 0.0), power: everything, ..Default::default() }, None);
            }
            self.climb_until = 0.0;
        }
        // The last sighting can stay inside the turn indefinitely. Fly
        // straight out of the circle before looking back across it. A new
        // sighting, a close pass or the ground always interrupts the search.
        if !low && !meets && self.blind > SEARCH_AFTER {
            let elapsed = (self.blind - SEARCH_AFTER) % (LEVEL_SEARCH + SWEEP);
            if elapsed < LEVEL_SEARCH {
                self.breaking = None;
                return (Stick { g: Some(1.0), roll: roll_to(jet, 0.0), power: Power::Speed(keep), ..Default::default() }, None);
            }
            // Short reversals can keep the pursuer behind him forever.
            // Turn towards the last sighting, holding the chosen side
            // through the sweep even when the bearing crosses the tail.
            let side = *self.breaking.get_or_insert_with(|| {
                if to.dot(jet.att.right()) < 0.0 { -1.0 } else { 1.0 }
            });
            let load = level.g;
            let bank = reversal_bank(spare, jet.vel.y, keep - jet.cas(), jet.lift_bank() * side, load);
            return (Stick { g: Some(load), roll: roll_to(jet, bank * side),
                power: everything, ..Default::default() }, None);
        }
        // Run until clear and fast enough for full pull. More speed than
        // that widens the return turn and keeps the pursuer out of sight.
        if self.step.sort == Sort::Run {
            let reserve = SWIFT * keep;
            self.running = if let Some(elapsed) = self.running {
                let clear = !low && far > PRESSED.0 && jet.cas() >= reserve;
                if clear || far > RUNS.0 || elapsed > RUNS.1 { None } else { Some(elapsed + DT) }
            } else if pressed && !meets {
                Some(0.0)
            } else {
                None
            };
            if self.running.is_some() {
                // A climb away from the floor still gets full power.
                let power = if low { everything } else { Power::Speed(reserve) };
                return (Stick { g: Some(if low { 4.0 } else { 1.0 }), roll: roll_to(jet, 0.0), power, ..Default::default() }, None);
            }
        }
        // The roller: over on a wingtip and pulling, the other way every so often, so that a nose on him will not stay there.
        if self.step.sort == Sort::Roll && pressed {
            let side = if sin(self.time * TAU / ROLLS.1) > 0.0 { 1.0 } else { -1.0 };
            return (Stick { g: Some(level.g.min(kept).min(5.0)), roll: roll_to(jet, deg(ROLLS.0) * side), power: everything, ..Default::default() }, None);
        }
        // Allow time to reverse the bank while the other jet is still
        // visible. Waiting for the range to open leaves a slow turner
        // circling after the last pass. An imminent close pass takes priority.
        if self.step.sort == Sort::Turn && own.g >= RISES.1 && !low && !meets
            && self.committed.is_some_and(|(left, _)| left < -REVERSAL)
            && sees && far < 600.0 && nose.dot(to / far) < cos(deg(60.0))
            && jet.cas() < keep && jet.lift_bank().abs() > deg(45.0)
        {
            // The two most experienced pilots can bank past vertical
            // and recover. The intermediate pilot reverses through level.
            self.descending_reversal = skill >= 2;
            self.committed = Some((REVERSAL, -jet.lift_bank().signum()));
        }
        // Just past the merge he holds the break he began, so that he comes round the way he set out to.
        if let Some((left, side)) = self.committed
            && left > 0.0 && !low && !meets
            && self.step.sort != Sort::Run
        {
            let pull = if self.step.skill == ACE && !self.descending_reversal { level.g } else { level.g.min(kept) };
            let bank = if self.descending_reversal {
                reversal_bank(spare, jet.vel.y, keep - jet.cas(), jet.lift_bank() * side, pull)
            } else {
                deg(BREAKS.0)
            };
            return (Stick { g: Some(pull), roll: roll_to(jet, bank * side), power: everything, ..Default::default() }, None);
        }
        // The turner: hard into them, and before they can settle he rolls through, unloading as he goes, and pulls the other way.
        self.turning = if pressed && self.step.sort == Sort::Turn {
            self.turning.map_or(Some((0.0, 1.0)), |(for_, side)| {
                let for_ = for_ + DT;
                (for_ > REVERSES.1).then_some((0.0, -side)).or(Some((for_, side)))
            })
        } else {
            None
        };
        if let Some((_, side)) = self.turning.filter(|&(for_, _)| for_ < REVERSES.0) {
            return (Stick { g: Some(level.g.min(kept)), roll: roll_to(jet, -deg(ROLLS.0) * side), power: everything, ..Default::default() }, None);
        }
        // Within reach of the rounds, his nose goes where a round would have to, as he thinks it: that is the shot, from behind
        // him or from under him at the top of a loop. Out of reach he goes for a place behind the other one, allowing for the turn
        // the other one is in, and the one gives way to the other quickly, over the last 800 m of coming into reach: in between
        // the two is nothing to point at.
        let his_way = him.vel.unit_or(along);
        let shot = if self.firing { 1.0 } else { 1.0 - ramp(far, RANGE, SET) };
        // And the other one turning as he goes: a round is half a second out of a gun at this range, and in it a fighter pulling
        // two G is carried the width of itself off the straight way that [`gun::lead`] takes.
        let track = if sees { self.gun_track() } else { None };
        let aim = track.as_ref().unwrap_or(him);
        let lead = gun::sight(jet.pos, jet.vel, nose, aim.pos, aim.vel, M61).map(|(way, out)| (way * (M61.speed * out) + aim.turn * (0.5 * out * out)).unit());
        // But not quite: his aim wanders, most at the first level.
        let (across, up) = self.error();
        let believed = lead.map(|way| (Quat::from_axis_angle(jet.att.up(), deg(across)) * Quat::from_axis_angle(jet.att.right(), -deg(up))).rotate(way));
        // The other one's turn, as he allows for it: no quicker than [`STEADIEST`], and trusted less the longer it would take to
        // come up with him. A turn he has lost sight of is not allowed for at all.
        let allowed = if sees || self.blind < BLIND[skill] { (him.vel.cross(him.turn) / him.vel.length_sq().max(1.0)).clamp_length(STEADIEST) * (TRUST * speed / far).min(1.0) } else { V3::ZERO };
        let trail = him.pos - his_way * TRAIL;
        let middle = middle(him.pos, him.vel, him.turn);
        let place = middle.filter(|_| allowed.length() > 1e-4).map_or(trail, |about| inside(jet.pos, trail, about, allowed.unit()));
        self.going = Some((place, middle.unwrap_or(him.pos), allowed));
        let there = against_the_tide(jet.pos, speed.max(keep), place, middle.unwrap_or(him.pos), allowed) * (1.0 - shot);
        let mut wanted = (there + believed.unwrap_or_else(|| there.unit()) * shot).unit_or(along);
        // A wide arc needs an intercept, not a chase after the
        // stale trail point. Allow for the measured acceleration
        // over a short look ahead, even when the target is climbing.
        if sees && far > RANGE && !meets && nose.dot(to / far) > 0.4 {
            let time = (far / speed.max(keep)).min(4.0);
            let intercept = to + him.vel * time + him.turn * (0.5 * time * time);
            let lead = intercept.unit_or(wanted);
            let cut = ramp(far, RANGE, SET);
            wanted = (wanted * (1.0 - cut) + lead * cut).unit_or(wanted);
        }
        // Past visual memory, return to the last known position at turning
        // speed. Extrapolating straight on indefinitely sends him away.
        if lost && let Some((_, last)) = self.seen.back() {
            wanted = (last.pos - jet.pos).unit_or(along);
        }
        if meets {
            // Preserve the passing offset against the projected collision
            // course. A lead solution can point back across the other jet.
            wanted = pass_to_right(along, to, far);
        }
        let slow = ramp(jet.cas(), 0.55 * keep, 0.75 * keep);
        if slow < 1.0 && !low {
            // Too slow to turn: some height for speed.
            wanted = V3 { y: wanted.y.min(lerp(-0.2, 0.2, slow)), ..wanted }.unit();
        }
        // The nose is what he aims with, once it is nearly there.
        let from = if nose.angle_to(wanted) < deg(20.0) { nose } else { along };
        let off = from.angle_to(wanted);
        let side = wanted.reject(from).unit_or(jet.lift_up);
        let mut turn = side * (level.keen * off * speed);
        if off < deg(45.0) && !meets {
            // The moving sight below already includes the line-of-sight rate.
            // Blend between the two estimates as the sight comes into use.
            turn += going_round_with(jet, &Sight { pos: him.pos, vel: him.vel, nose: his_way }) * (1.0 - shot);
        }
        // Where a round would meet him goes round as he flies, and fastest when he is close and crossing. A nose that only put
        // right the error it could already see would be for ever a degree or two behind it, which at 800 m is a miss. So in
        // place to shoot he goes round with it as well, as anybody does who tracks something: the way of the jet is turned
        // about the axis it turns on.
        let goes = match (self.pointed, believed) {
            (Some(was), Some(now)) => was.cross(now).clamp_length(A_STEP) / DT,
            _ => V3::ZERO,
        };
        (self.pointed, self.point_goes) = (believed, self.point_goes + (goes - self.point_goes) * lag(DT, SWIFTLY));
        if !meets {
            turn += self.point_goes.cross(along) * speed * shot;
        }
        // Both steering laws use the same delayed view and trigger gate.
        let reach = if self.firing { RANGE * WIDENS } else { RANGE };
        let sight_error = if track.is_some() && far < reach { believed.map(|way| nose.angle_to(way)) } else { None };
        // The duellist follows the sight on the first turn. Once the
        // engagement settles, go back to pursuit outside gun range.
        // Staying on the sight indefinitely can trap both in an orbit.
        let follow = match self.step.skill {
            ACE => 3_500.0,
            DUELLIST if self.time < 20.0 => 2_500.0,
            DUELLIST => RANGE,
            _ => 0.0,
        };
        if !low && !meets && sees && far < follow && let Some(goal) = believed {
            let error = nose.angle_to(goal);
            let desired = nose.cross(goal).unit_or(V3::ZERO) * (error / 0.9) + self.point_goes - gun::turn(jet.att, jet.rates);
            let body = jet.att.unrotate(desired.cross(nose));
            let roll = atan2(body.x, body.y);
            // As in the scripted pilot, keep the load through a rolling
            // correction once the lift vector points into the turn.
            let load = (1.0 + 3.0 * sq(desired.length() * speed / G0)).sqrt().min(level.g);
            let pull = if cos(roll) > 0.3 { load } else { 1.0 };
            let brake = far < 1_100.0 && -passing.dot(to / far) > 50.0 && jet.cas() > 330.0 * KT;
            let power = if brake { Power::Speed(300.0 * KT) } else { everything };
            let stick = Stick { power, roll: (roll / 1.1).clamp(-1.0, 1.0), g: Some(pull), ..Default::default() };
            return (stick, sight_error);
        }
        // With him far round, and near the floor, he turns level and changes height slowly. Otherwise a turn that has to go right
        // round goes straight down.
        let level_out = low || off > deg(ROUND);
        // After a climbing break, a shallow descent command can leave him
        // climbing for most of the turn. Bank past vertical to bring the
        // nose down. Leave the floor and passing clearance alone.
        let recover = if !low && !meets && self.step.sort == Sort::Turn && own.g >= RISES.1 {
            ramp(off, deg(ROUND * 0.5), deg(ROUND))
        } else {
            0.0
        };
        let up = if level_out {
            let climb = if low { LEVELS } else { (0.1 * to.y).clamp(-CHANGES, lerp(-CHANGES, CHANGES, slow)) };
            let down = lerp(0.6, 0.5 * level.g, recover);
            ((climb - jet.vel.y) * 0.6).clamp(-down * G0, 0.7 * (level.g - 1.0) * G0)
        } else {
            0.0
        };
        // What is left of his pull when he has held himself up.
        // Spend the reserve while following a hard break. Otherwise the
        // speed controller can leave a slower jet turning inside us forever.
        let pressure = if skill >= 2 && sees && !low {
            ramp(him.turn.length(), 2.5 * G0, 4.5 * G0) * ramp(jet.cas(), 0.7 * keep, keep)
        } else { 0.0 };
        let most = lerp(kept, level.g, shot.max(recover).max(pressure));
        let left = (sq(most) - sq(1.0 + up / G0)).max(0.0).sqrt() * G0;
        let turn = if level_out { turn.flat().unit_or(V3::ZERO) * turn.length().min(left) + V3::UP * up } else { turn.clamp_length(left) }.reject(along);
        // As fast as the other one, and no slower than turns best at his pull, closing a little. Close behind them he eases off,
        // so that he stays where their rounds reach. Faster than the other one by much is no use: a jet that goes 400 knots
        // against one that goes 260 is never in the same fight, and at 700 knots a pull of four and a half G turns at five
        // degrees a second.
        let his = jet.cas() * him.vel.length() / jet.vel.length().max(1.0);
        let closing = (GENTLY.0 * (far - TRAILING)).clamp(GENTLY.1, GENTLY.2);
        let chase = match self.step.sort {
            _ if lost => keep,
            // The runner keeps speed in reserve for the next extension.
            Sort::Run => his.max(keep) + closing,
            // In a sustained turn, extra speed past full pull only widens
            // the circle. Do not chase an extrapolated position that fast.
            Sort::Turn if !sees => (his + closing).clamp(keep, SWIFT * keep),
            // A turning fight needs only enough speed to close. Adding the
            // same surplus on top of corner speed carries him past a slow jet.
            Sort::Turn | Sort::Roll => (his + closing).max(keep),
        };
        // Matching the other jet's speed only makes sense once we point
        // the same way. Spend excess speed while turning back after a pass.
        let across = ramp(off, deg(20.0), deg(75.0));
        let mut demand = lerp(chase, chase.min(SWIFT * keep), across);
        // Slow down in trail before passing a slow target. A speed floor
        // appropriate for a hard turn guarantees an overshoot in this case.
        if sees && !low && !meets && his_way.dot(along) > 0.5 {
            let closing_rate = -passing.dot(to / far);
            let brake = ramp(closing_rate, 15.0, 60.0) * (1.0 - ramp(far, RANGE, SET));
            demand = lerp(demand, demand.min((his + closing).max(0.72 * keep)), brake);
        }
        // Long, straight departures need full power. A speed hold that
        // tracks the departing jet indefinitely prevents disengagement.
        let departing = sees && far > SET && off < deg(20.0) && his_way.dot(along) > 0.9
            && him.turn.length() < 0.5 * G0;
        let power = if departing { Power::Speed(keep) }
            else if sees && far > SET && off < deg(50.0) { everything }
            else { Power::Speed(demand) };

        (Stick { power, ..pull(jet, turn, most) }, sight_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    #[test]
    fn a_slow_reversal_needs_height_and_eases_out_of_the_dive() {
        let bank = |height, climb, deficit| reversal_bank(height, climb, deficit, deg(75.0), 3.0);
        assert!(bank(1_000.0, 0.0, 40.0) > FRAC_PI_2);
        assert!(bank(1_000.0, 0.0, 0.0) < FRAC_PI_2);
        assert!(bank(1_000.0, -CHANGES, 40.0) < FRAC_PI_2);
        assert!(bank(600.0, -18.0, 40.0) < FRAC_PI_2, "allow for height already being lost");
        for i in 0..1_000 {
            let x = i as f64 * 0.05;
            let command = |t: f64| [
                bank(1_000.0, -t, 40.0),
                bank(1_000.0, 0.0, t),
                bank(400.0 + 10.0 * t, 0.0, 40.0),
                reversal_bank(600.0, 0.0, 20.0, deg(t - 5.0), 2.0),
            ];
            for (a, b) in command(x).into_iter().zip(command(x + 0.05)) {
                assert!((a - b).abs() < deg(1.0), "abrupt bank change at {x}");
            }
        }
    }

    #[test]
    fn the_sight_times_the_turn_and_ignores_looks_too_recent_to_use() {
        for skill in 0..4 {
            let mut foe = Foe::new(Handling::Corrected, V3::UP * 3_000.0, V3::FORWARD, 350.0 * KT, Step { sort: Sort::Roll, skill }, 0);
            foe.time = 3.0;
            let ready = foe.time - foe.skill().late;
            let sight = |t: f64| Sight {
                pos: V3::FORWARD * (150.0 * t) + V3::RIGHT * (10.0 * t * t),
                vel: V3::FORWARD * 150.0 + V3::RIGHT * (20.0 * t),
                nose: V3::FORWARD,
            };
            assert!(foe.gun_track().is_none());
            for at in [ready - 0.39, ready - 0.28, ready - 0.17, ready - 0.06] {
                foe.seen.push_back((at, sight(at)));
            }
            foe.seen.push_back((ready + 0.05, sight(100.0)));
            foe.his_turn = V3::RIGHT * 20.0;
            let steering = foe.known();
            let aim = foe.gun_track().unwrap();
            assert!((steering.pos - aim.pos).length() < 1e-6);
            assert!((steering.vel - aim.vel).length() < 1e-6);
            let now = sight(foe.time);
            assert!((aim.pos - now.pos).length() < 1e-6);
            assert!((aim.vel - now.vel).length() < 1e-6);
            assert!((aim.turn - V3::RIGHT * 20.0).length() < 1e-6);
        }
    }


    #[test]
    fn a_look_over_the_shoulder_still_has_a_blind_spot() {
        let pos = V3::UP * 3_000.0;
        for (skill, sort, limit) in [
            (0, Sort::Roll, 110.0), (1, Sort::Run, 110.0), (DUELLIST, Sort::Turn, 140.0),
            (DUELLIST, Sort::Run, 140.0), (DUELLIST, Sort::Roll, 140.0), (ACE, Sort::Turn, 160.0),
        ] {
            for side in [-1.0, 1.0] {
                for offset in [-1.0, 1.0] {
                    let step = Step { sort, skill };
                    let mut foe = Foe::new(Handling::Corrected, pos, V3::FORWARD, 350.0 * KT, step, 0);
                    let angle = deg((limit + offset) * side);
                    let att = foe.jet().att;
                    let to = att.forward() * cos(angle) + att.right() * sin(angle);
                    let other = Sight { pos: pos + to * 2_000.0, vel: V3::FORWARD * 180.0, nose: V3::FORWARD };
                    foe.step(&other, 3_000.0, &crate::land::Plain, Terms::Fight);
                    assert_eq!(foe.blind == 0.0, offset < 0.0, "{skill} {side} {offset}");
                }
            }
        }
    }

    #[test]
    fn a_fresh_sighting_does_not_measure_a_turn_across_a_blind_gap() {
        let pos = V3::UP * 3_000.0;
        let mut foe = Foe::new(Handling::Corrected, pos, V3::FORWARD, 350.0 * KT, Step { sort: Sort::Turn, skill: 0 }, 0);
        let seen = Sight { pos: pos + V3::FORWARD * 2_000.0, vel: V3::FORWARD * 180.0, nose: V3::FORWARD };
        let hidden = Sight { pos: pos - V3::FORWARD * 2_000.0, ..seen };
        for _ in 0..120 {
            foe.step(&seen, 3_000.0, &crate::land::Plain, Terms::Fight);
        }
        for _ in 0..120 {
            foe.step(&hidden, 3_000.0, &crate::land::Plain, Terms::Fight);
        }
        assert!(foe.blind > 0.9);
        let back = Sight { vel: V3::RIGHT * 180.0, nose: V3::RIGHT, ..seen };
        foe.step(&back, 3_000.0, &crate::land::Plain, Terms::Fight);
        let estimate = foe.known();
        assert!((estimate.vel - back.vel).length() < 1e-6);
        assert!(estimate.turn.length() < 1e-6);
    }

    #[test]
    fn a_passing_offset_is_in_metres_at_every_range() {
        for far in [500.0, 1_000.0, 2_000.0] {
            let way = pass_to_right(V3::FORWARD, V3::FORWARD * far, far);
            assert!(way.z > 0.0 && (far * way.x / way.z - PASS).abs() < 1e-6);
        }
    }

    #[test]
    fn closing_passes_clear_the_other_aircraft() {
        for sort in Sort::ALL {
            for skill in 0..4 {
                for knots in [240.0, 420.0] {
                    for (course, climb) in [(-45.0, 0.0), (0.0, 0.0), (45.0, 0.0), (0.0, 30.0), (0.0, -30.0)] {
                        let pos = V3::UP * 3_000.0;
                        let mut foe = Foe::new(Handling::Corrected, pos, V3::FORWARD, knots * KT, Step { sort, skill }, 0);
                        let nose = -V3::from_heading(deg(course), deg(climb));
                        let vel = nose * foe.jet().vel.length();
                        let start = pos + (foe.jet().vel - vel) * 5.0;
                        let mut closest = f64::INFINITY;
                        for tick in 0..840 {
                            let other = Sight { pos: start + vel * (f64::from(tick) * DT), vel, nose };
                            closest = closest.min((other.pos - foe.jet().pos).length());
                            foe.step(&other, 3_000.0, &crate::land::Plain, Terms::Fight);
                        }
                        // Wing::touching only tests for contact within 20 m.
                        assert!(closest > 20.0, "{sort:?} {skill} {knots} kt at {course}/{climb} degrees: {closest} m");
                    }
                }
            }
        }
    }

    #[test]
    fn behind_depends_on_direction_even_at_high_speed() {
        for speed in [250.0, 500.0] {
            let mut foe = Foe::new(Handling::Corrected, V3::UP * 3_000.0, V3::FORWARD, speed * KT, Step { sort: Sort::Run, skill: 0 }, 1);
            for (angle, behind) in [(95.0, false), (105.0, true)] {
                let way = V3::from_heading(deg(angle), 0.0);
                let other = Known { pos: foe.jet().pos + way * 800.0, vel: -way * 150.0, nose: -way, turn: V3::ZERO };
                foe.seek(&other, true, 2_000.0, Terms::Fight);
                assert_eq!(foe.pressed_for > 0.0, behind, "{speed} kt at {angle} degrees");
            }
        }
    }

    #[test]
    fn adding_or_losing_speed_does_not_shift_the_turn_centre() {
        let (pos, vel, _) = left_round();
        for change in [-5.0, 0.0, 5.0] {
            let acceleration = -V3::RIGHT * 10.0 + vel.unit() * change;
            assert!(middle(pos, vel, acceleration).unwrap().length() < 1e-6);
        }
    }

    /// The tide where I am, going round about `axis` through `about`.
    fn tide(me: V3, about: V3, axis: V3) -> V3 {
        axis.cross((me - about).reject(axis))
    }

    /// What I make good over the turning ground when I point `way` at `speed`: my going less the tide's.
    fn made_good(way: V3, speed: f64, me: V3, about: V3, axis: V3) -> V3 {
        way * speed - tide(me, about, axis)
    }

    /// I am where the sky goes east at 100 m/s.
    fn east() -> (V3, V3) {
        (V3::FORWARD * 500.0, -V3::UP * 0.2)
    }

    #[test]
    fn with_nothing_turning_it_is_straight_there() {
        let there = V3::FORWARD * 1_000.0 + V3::RIGHT * 500.0;
        let way = against_the_tide(V3::ZERO, 200.0, there, V3::ZERO, V3::ZERO);
        assert!((way - there.unit()).length() < 1e-9, "{way:?}");
        // Nor does a turn whose middle is where I am carry me anywhere.
        assert!((against_the_tide(V3::ZERO, 200.0, there, V3::ZERO, V3::UP) - there.unit()).length() < 1e-9);
    }

    #[test]
    fn closing_speed_does_not_make_an_impossible_crossing_possible() {
        let me = V3::ZERO;
        let there = V3::FORWARD * 2_700.0;
        let axis = V3::UP * 0.2;
        let about = -V3::RIGHT * 150.0 - V3::FORWARD * 1_975.0;
        let moving = tide(me, about, axis);
        assert!(moving.z < -20.0 && moving.x > 200.0);
        assert_eq!(against_the_tide(me, 200.0, there, about, axis), V3::FORWARD);
    }

    #[test]
    fn a_tide_across_the_way_is_pointed_into() {
        let me = V3::ZERO;
        assert!((tide(me, east().0, east().1) - V3::RIGHT * 100.0).length() < 1e-9);
        // Going 200, I point 30 degrees into it and make good due north at 173: the whole of what is left of me.
        let way = against_the_tide(me, 200.0, V3::FORWARD * 1_000.0, east().0, east().1);
        assert!((way - (V3::RIGHT * 0.5 + V3::FORWARD * 0.866_025).unit()).length() < 1e-6, "{way:?}");
        assert!((made_good(way, 200.0, me, east().0, east().1) - V3::FORWARD * 173.2).length() < 0.1, "{:?}", made_good(way, 200.0, me, east().0, east().1));
        // No quicker than it goes, nothing is to be made due north: straight north is the most of it, which is in at all I have.
        for speed in [100.0, 70.0] {
            let way = against_the_tide(me, speed, V3::FORWARD * 1_000.0, east().0, east().1);
            let good = made_good(way, speed, me, east().0, east().1);
            assert!((way - V3::FORWARD).length() < 1e-9 && (good - (V3::FORWARD * speed - V3::RIGHT * 100.0)).length() < 1e-9, "{speed}: {way:?}, made good {good:?}");
        }
        // The sky going south while the place I make for is fixed in it brings it to meet me: the course is made however slow I
        // am. Going my way, it carries the place from me: I make it going 200, and going 50 I am carried back with it.
        let meets = (V3::RIGHT * 500.0, -V3::UP * 0.2);
        assert!((tide(me, meets.0, meets.1) + V3::FORWARD * 100.0).length() < 1e-9, "{:?}", tide(me, meets.0, meets.1));
        let way = against_the_tide(me, 50.0, V3::FORWARD * 1_000.0, meets.0, meets.1);
        assert!((way - V3::FORWARD).length() < 1e-9 && (made_good(way, 50.0, me, meets.0, meets.1) - V3::FORWARD * 150.0).length() < 1e-9);
        let away = (V3::RIGHT * -500.0, -V3::UP * 0.2);
        assert!((tide(me, away.0, away.1) - V3::FORWARD * 100.0).length() < 1e-9, "{:?}", tide(me, away.0, away.1));
        assert!((against_the_tide(me, 200.0, V3::FORWARD * 1_000.0, away.0, away.1) - V3::FORWARD).length() < 1e-9);
        let way = against_the_tide(me, 50.0, V3::FORWARD * 1_000.0, away.0, away.1);
        assert!((way - V3::FORWARD).length() < 1e-9 && (made_good(way, 50.0, me, away.0, away.1) + V3::FORWARD * 50.0).length() < 1e-9, "{way:?}");
    }

    /// Somebody goes left round a circle of a kilometre at 100 m/s, a tenth of a radian a second, about the origin.
    fn left_round() -> (V3, V3, V3) {
        (V3::RIGHT * 1_000.0, V3::FORWARD * 100.0, -V3::UP * 0.1)
    }

    /// Where I am, and which way I am going, so many radians behind him.
    fn behind_by(round: f64) -> (V3, V3) {
        let turn = Quat::from_axis_angle(V3::UP, round);
        (turn.rotate(V3::RIGHT * 1_000.0), turn.rotate(V3::FORWARD))
    }

    #[test]
    fn the_place_behind_him_is_pulled_in_by_as_much_as_i_am_behind() {
        let (him, his, turn) = left_round();
        // Round a kilometre at 100 m/s is 10 m/s² of turn, towards the middle.
        let Some(about) = middle(him, his, -V3::RIGHT * 10.0) else { panic!("he is turning") };
        assert!((about - V3::ZERO).length() < 1e-6, "{about:?}");
        assert!(middle(him, his, his).is_none() && middle(him, V3::ZERO, V3::RIGHT * 10.0).is_none(), "a quickening is no turn, and no way is no turn");
        // The place itself is 300 m behind him. Level with it, or round ahead of it, I go for it as it is.
        let trail = him - his.unit() * 300.0;
        for round in [0.0, 0.5] {
            let me = Quat::from_axis_angle(-V3::UP, round).rotate(trail) * 1.0;
            assert!((inside(me, trail, about, turn.unit()) - trail).length() < 1e-9, "{round}");
        }
        // Half a radian behind it, half the way in towards the middle of his turn; a quarter of a turn behind, which is as far
        // as is looked to, 89 per cent of it.
        for (round, pull) in [(0.5, 0.5), (FRAC_PI_2, (FRAC_PI_2 / 2.0).sqrt())] {
            let me = Quat::from_axis_angle(-V3::UP, -round).rotate(trail);
            let place = inside(me, trail, about, turn.unit());
            let his = (trail - about).reject(turn);
            assert!(((place - trail) + his * pull).length() < 1e-6, "{round}: {place:?}");
        }
    }

    #[test]
    fn round_after_him_at_his_speed_nothing_is_made_and_in_i_go() {
        let (him, _, turn) = left_round();
        let about = V3::ZERO;
        let (me, my_way) = behind_by(TAU / 3.0);
        assert!((tide(me, about, turn) - my_way * 100.0).length() < 1e-3, "the sky I am in goes my way at his speed: {:?} against {:?}", tide(me, about, turn), my_way * 100.0);
        // A third of a turn behind him. At his speed, and slower, nothing is to be made of the course to him: I point at him,
        // and what I make good is in towards the middle of his circle, at his speed exactly so, and slower a little way back.
        for (speed, good) in [(100.0, v3(0.0, 0.0, 100.0)), (90.0, v3(-8.66, 0.0, 95.0)), (70.0, v3(-26.0, 0.0, 85.0))] {
            let way = against_the_tide(me, speed, him, about, turn);
            let made = made_good(way, speed, me, about, turn);
            assert!((way - (him - me).unit()).length() < 1e-9 && (made - good).length() < 0.05 && made.dot(-me) > 0.0 && made.dot(my_way) <= 1e-9, "{speed}: {way:?}, made good {made:?}");
        }
        // Going 160 from where I am, the course is made: 85 along it, for the sky across it has the rest.
        let way = against_the_tide(me, 160.0, him, about, turn);
        let good = made_good(way, 160.0, me, about, turn);
        assert!((good.unit() - (him - me).unit()).length() < 1e-6 && (good.length() - 84.5).abs() < 0.1 && way.dot(my_way) > 0.5, "{way:?}, made good {good:?}");
        // In from where he is, at 600 m from the middle, the sky goes 60: going his speed I cross it and make good the whole
        // of my course to the place behind him, and better than my own speed, for there the sky goes my way.
        let inner = (-me).unit() * 600.0;
        let behind = him - V3::FORWARD * 300.0;
        let course = (behind - inner).unit();
        let way = against_the_tide(inner, 100.0, behind, about, turn);
        let good = made_good(way, 100.0, inner, about, turn);
        assert!((tide(inner, about, turn).length() - 60.0).abs() < 1e-3 && (good - course * 154.4).length() < 0.5 && good.dot(course) > 100.0, "{way:?}, made good {good:?}");
    }
}
