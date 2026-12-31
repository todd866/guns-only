//! The computer in a seat that nobody sits in. It walks between the marks, sees only what it could see from where it stands
//! and which way it looks, and misses a fair bit: its aim starts well off somebody and settles on them, by its grade. It
//! asks for what a hand would ask for, so that a script on a pad plays the same.

use super::arena::{Arena, EYES, step};
use super::hands::{Wish, unkeen};
use super::rules::{Grade, OfBot, Rule};
use super::{Fighter, bearing};
use guns_core::math::{cos, exp, sin, tan};
use guns_core::units::deg;
use guns_core::math::TAU;
use guns_core::{DT, Rng, V3, v3};

/// What it takes in either side of the middle of its picture, degrees, and how far off.
const SEES: f64 = 65.0;
const METRES: f64 = 45.0;
/// Seconds between one look round and the next.
const EVERY: f64 = 0.1;
/// It keeps this far from somebody it can see, metres.
const HOLD: f64 = 8.0;
/// It gives up on where somebody was after this, seconds.
const MEMORY: f64 = 4.0;
/// Within this many radians of somebody, either way, it fires.
const ON: f64 = 0.07;

pub struct Bot {
    pub grade: Grade,
    /// Who it last saw, where they stood, and how long ago: nothing once it has given up.
    seen: Option<(usize, V3, f64)>,
    /// Seconds that somebody has been in view.
    watched: f64,
    /// Seconds since its aim was last well off.
    settling: f64,
    /// How far off its aim was to begin with, across and up: radians.
    off: [f64; 2],
    phases: [f64; 2],
    /// The way it last chose to step, and when.
    stepping: Option<V3>,
    chose: f64,
    /// Seconds it has been firing, and seconds it rests before it fires again.
    firing: f64,
    rest: f64,
    /// The mark it is making for, and the marks to walk by.
    goal: Option<usize>,
    path: Vec<usize>,
    /// Seconds it has wanted to go and has not moved.
    stuck: f64,
    clock: f64,
    next: f64,
    rng: Rng,
}

impl Bot {
    pub fn new(grade: Grade, seed: u64) -> Bot {
        let mut rng = Rng::stream(seed, "bot", grade as u64);
        let phases = [TAU * rng.unit(), TAU * rng.unit()];
        Bot {
            grade,
            seen: None,
            watched: 0.0,
            settling: 0.0,
            off: [0.0; 2],
            phases,
            stepping: None,
            chose: 0.0,
            firing: 0.0,
            rest: 0.0,
            goal: None,
            path: Vec::new(),
            stuck: 0.0,
            clock: 0.0,
            next: 0.0,
            rng,
        }
    }

    fn rule(&self, of: OfBot) -> f64 {
        Rule::Bot(self.grade, of).value()
    }

    /// What it asks for in this step. `going` is while the game is on: before that it stands and looks.
    pub fn wish(&mut self, me: usize, all: &[Fighter; 4], arena: &Arena, going: bool) -> Wish {
        let mine = &all[me];
        self.clock += DT;
        if self.clock >= self.next {
            self.next = self.clock + EVERY;
            self.look_round(me, all, arena);
        }
        let in_view = self.seen.filter(|(_, _, ago)| *ago == 0.0);
        let mut wish = Wish::default();

        // Where to look: at somebody, once it has taken them in. And whether to fire.
        let (mut look_at, mut fire) = (None, false);
        if let Some((k, _, _)) = in_view {
            self.watched += DT;
            if self.watched >= self.rule(OfBot::SeesIn) {
                let chest = all[k].chest();
                let far = (chest - mine.eye()).length();
                // Its aim is off by what has not settled, and waves about while it is there.
                let settled = exp(-3.0 * self.settling / self.rule(OfBot::Settles));
                let wave = Rule::Bot(self.grade, OfBot::Waves).radians();
                let (t, p) = (self.clock, self.phases);
                let across = self.off[0] * settled + wave * sin(2.9 * t + p[0]);
                let up = self.off[1] * settled + 0.6 * wave * sin(4.3 * t + p[1]);
                let (right, upward, _) = mine.axes();
                look_at = Some(chest + (right * tan(across) + upward * tan(up)) * far);
                // It fires when it is nearly on them, in bursts with a rest between.
                if self.rest > 0.0 {
                    self.rest -= DT;
                } else if going && near(mine, chest) {
                    fire = true;
                    self.firing += DT;
                    if self.firing > 0.9 + 0.8 * self.rng.unit() {
                        (self.firing, self.rest) = (0.0, 0.3 + 0.6 * self.rng.unit());
                    }
                }
            }
            self.settling += DT;
        } else {
            (self.watched, self.settling, self.firing) = (0.0, 0.0, 0.0);
        }

        // Where to go: aside from somebody it can see; to where it last saw them; or between the marks.
        // Before the game is on it stands and looks, and so does whoever it stands for.
        let to: Option<V3> = if !going {
            None
        } else if let Some(k) = in_view.map(|(k, _, _)| k) {
            if self.clock >= self.chose || self.stepping.is_none() {
                self.chose = self.clock + 0.7;
                self.stepping = self.choose_step(mine.feet, all, arena, k);
            }
            self.stepping.map(|way| mine.feet + way)
        } else if let Some((_, at, _)) = self.seen {
            (self.goal, self.path) = (None, Vec::new());
            self.follow(mine.feet, arena, v3(at.x, at.y, at.z))
        } else {
            if self.goal.is_none() {
                (self.goal, self.path) = (Some(self.rng.below(arena.marks.len() as u32) as usize), Vec::new());
            }
            let next = self.follow(mine.feet, arena, arena.marks[self.goal.unwrap_or(0)]);
            // There, and nobody about: somewhere else next.
            if next.is_none() {
                self.goal = None;
            }
            next
        };
        if let Some(to) = to {
            let along = to - mine.feet;
            if along.flat().length() > 0.3 {
                // The stick walks by where it looks.
                let (right, _, ahead) = mine.axes();
                let way = along.flat().unit();
                wish.walk = [way.dot(right), way.dot(ahead)];
                // With nobody to look at, it looks along its way.
                look_at = look_at.or(Some(v3(to.x, to.y + EYES, to.z)));
            }
        }

        // How far round and up that is, as a share of how fast it can turn.
        if let Some(at) = look_at {
            let (across, up) = bearing(mine.eye(), at, mine.yaw, mine.pitch + mine.rise);
            wish.look = [unkeen(across / 0.25), unkeen(up / (0.25 * Rule::LookUp.value() / Rule::Look.value()))];
        }
        // Held up against something for long enough, it goes another way.
        let pushing = wish.walk[0].abs() + wish.walk[1].abs() > 0.5;
        self.stuck = if pushing && mine.vel.flat().length() < 0.4 { self.stuck + DT } else { 0.0 };
        if self.stuck > 0.6 {
            (self.stuck, self.goal, self.stepping, self.path) = (0.0, None, None, Vec::new());
        }
        wish.fire = fire && going;
        wish
    }

    /// Who it can see from where it stands: in front of it, near enough, and with nothing standing between.
    fn look_round(&mut self, me: usize, all: &[Fighter; 4], arena: &Arena) {
        let (eye, ahead) = (all[me].eye(), V3::from_heading(all[me].yaw, 0.0));
        let mut seen: Option<(usize, f64)> = None;
        for (k, other) in all.iter().enumerate() {
            if k == me || other.down.is_some() || other.safe > 0.0 {
                continue;
            }
            let to = other.chest() - eye;
            let far = to.length();
            if far > METRES || to.flat().unit_or(V3::FORWARD).dot(ahead) < cos(deg(SEES)) || !(arena.clear(eye, other.chest()) || arena.clear(eye, other.head())) {
                continue;
            }
            if seen.is_none_or(|(_, d)| far < d) {
                seen = Some((k, far));
            }
        }
        match seen {
            Some((k, _)) => {
                // Somebody new, or the same one again after a moment: its aim starts again, well off.
                if self.seen.is_none_or(|(was, _, ago)| was != k || ago > 0.5) {
                    let (across, round) = (self.rng.unit() * TAU, Rule::Bot(self.grade, OfBot::OffBy).radians() * (0.35 + 0.65 * self.rng.unit()));
                    self.off = [round * cos(across), round * sin(across)];
                    (self.settling, self.stepping) = (0.0, None);
                }
                self.seen = Some((k, all[k].feet, 0.0));
            }
            None => {
                if let Some((_, _, ago)) = &mut self.seen {
                    *ago += EVERY;
                    if *ago > MEMORY {
                        self.seen = None;
                    }
                }
            }
        }
    }

    /// Of the eight ways it could step, the one that keeps somebody at a distance, keeps them in sight, and stays on what it
    /// stands on. Nothing when nowhere is any good.
    fn choose_step(&mut self, from: V3, all: &[Fighter; 4], arena: &Arena, k: usize) -> Option<V3> {
        let other = all[k].feet;
        let to_other = (other.flat() - from.flat()).unit_or(V3::FORWARD);
        let mut best: Option<(f64, V3)> = None;
        for w in 0..8 {
            let way = V3::from_heading(f64::from(w) / 8.0 * TAU, 0.0);
            let to = from + way * 0.9;
            let ground = arena.floor(to.x, to.z, from.y + step());
            // Off the edge of what it stands on, or into something.
            if ground < from.y - 0.6 || !arena.free(v3(to.x, ground, to.z)) {
                continue;
            }
            let mut worth = 0.4 * self.rng.signed();
            worth -= 0.3 * ((to.flat() - other.flat()).length() - HOLD).abs();
            // Aside is better than straight at them or straight away.
            worth += 1.2 * way.cross(to_other).y.abs();
            if !arena.clear(v3(to.x, ground + EYES, to.z), all[k].chest()) {
                worth -= 3.0;
            }
            if best.is_none_or(|(w, _)| worth > w) {
                best = Some((worth, way));
            }
        }
        best.map(|(_, way)| way)
    }

    /// The next mark on the way to a place. Nothing when it is there.
    fn follow(&mut self, feet: V3, arena: &Arena, dest: V3) -> Option<V3> {
        while let Some(&next) = self.path.first() {
            let m = arena.marks[next];
            if (m - feet).flat().length() < 0.7 && (m.y - feet.y).abs() <= step() {
                self.path.remove(0);
            } else {
                break;
            }
        }
        if self.path.is_empty() {
            if (dest - feet).flat().length() < 0.9 && (dest.y - feet.y).abs() <= step() {
                return None;
            }
            self.path = arena.way(arena.mark_near(feet), arena.mark_near(dest));
            // No way is known from here: straight there, and see.
            if self.path.is_empty() {
                return Some(dest);
            }
        }
        Some(arena.marks[self.path[0]])
    }
}

/// Whether `at` is within [`ON`] radians of where somebody's aim is, either way.
fn near(who: &Fighter, at: V3) -> bool {
    let (across, up) = bearing(who.eye(), at, who.yaw, who.pitch + who.rise);
    across.abs() < ON && up.abs() < ON
}
