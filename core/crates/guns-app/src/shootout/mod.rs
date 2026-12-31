//! Two to four people on foot in one hangar, a quarter of the television each, making each other fall until somebody has
//! done it ten times or five minutes are up. It is an arcade game: nothing in it is taken from how anything real is used.
//!
//! [`Shootout`] is the whole of it and knows nothing of the machine. Controllers come in as [`DeviceInput`] by place on the
//! couch; a seat nobody sits in is taken by the computer; and everything moves in steps of 1/120 s from the same seed, so the
//! same hands give the same match. [`Show`](show::Show) says what to draw and [`Shootout::heard`] what to hear. Every number
//! that decides anything is in [`rules`], in one table.

pub mod arena;
pub mod bot;
pub mod guest;
pub mod hands;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod rules;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod show;

use arena::{Arena, BODY_ROUND, BODY_TOP, EYES, HEAD_ROUND, ROUND, step};
use bot::Bot;
use hands::{Hands, keen};
use rules::{Grade, Gun, OfGun, Rule, SETTLES};
use show::Show;
use crate::couch::PLACES;
use crate::hands::Order;
use guns_core::math::{G0, TAU, cos, exp, lag, sin, tan, wrap_pi};
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Quat, Rng, Side, V3, button, key, v3};

/// The colours people are seen in and known by: the same as their badges elsewhere in the game.
pub fn colours() -> [[f32; 3]; PLACES] {
    crate::crew::page::COLOURS.map(|c| [c[0], c[1], c[2]])
}

/// Where each seat begins, as a stand: across the hangar from each other.
const BEGIN: [usize; PLACES] = [0, 1, 4, 5];
/// What the computer is in each seat that nobody sits in.
pub(crate) const SEATS: [Grade; PLACES] = [Grade::Rookie, Grade::Hand, Grade::Ace, Grade::Hand];

/// How long a line of a shot, a spark, a flash, a mark and a line of the feed stay on the picture: seconds.
pub(crate) const TRACER: f64 = 0.09;
const SPARK: f64 = 0.35;
const FLASH: f64 = 0.05;
const MARK: f64 = 12.0;
const FED: f64 = 6.0;
/// Marks on the walls at most.
const MARKS: usize = 48;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub kills: u32,
    pub fell: u32,
    pub shots: u32,
    pub hits: u32,
    pub heads: u32,
}

/// One of the four, whoever is in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    pub feet: V3,
    pub vel: V3,
    pub yaw: f64,
    pub pitch: f64,
    pub health: f64,
    pub armour: f64,
    pub gun: Gun,
    pub shots: u32,
    /// Seconds until the next shot may go.
    pub wait: f64,
    /// Seconds until it is filled: nothing while it is.
    pub load: Option<f64>,
    /// Seconds still to lie where they fell: nothing while they are up.
    pub down: Option<f64>,
    /// Seconds that nothing hurts them.
    pub safe: f64,
    /// How far the last shots have thrown the aim, radians.
    pub rise: f64,
    /// How hard the picture was last kicked: 1 at the shot.
    pub jolt: f64,
    /// A mark of where they were hurt from: how long it stays, and how far right of their middle it was.
    pub hurt: Option<(f64, f64)>,
    /// A mark that they hurt somebody: how long it stays, and whether it was the head.
    pub hit: Option<(f64, bool)>,
    /// How far the legs have swung.
    pub stride: f64,
    /// 0 on their feet .. 1 flat on the floor.
    pub lying: f64,
    pub stats: Stats,
    pub hands: Hands,
    /// What they hold: nothing, when it is the computer.
    pub device: Device,
}

impl Default for Fighter {
    fn default() -> Fighter {
        Fighter {
            feet: V3::ZERO,
            vel: V3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            health: Rule::Health.value(),
            armour: 0.0,
            gun: Gun::Stock,
            shots: Rule::Gun(Gun::Stock, OfGun::Shots).value() as u32,
            wait: 0.0,
            load: None,
            down: None,
            safe: 0.0,
            rise: 0.0,
            jolt: 0.0,
            hurt: None,
            hit: None,
            stride: 0.0,
            lying: 0.0,
            stats: Stats::default(),
            hands: Hands::default(),
            device: Device::None,
        }
    }
}

impl Fighter {
    pub fn eye(&self) -> V3 {
        self.feet + V3::UP * EYES
    }
    pub fn head(&self) -> V3 {
        self.feet + V3::UP * arena::HEAD
    }
    pub fn chest(&self) -> V3 {
        self.feet + V3::UP * 1.15
    }
    /// Right, up and ahead, as they look: the kick counts.
    pub fn axes(&self) -> (V3, V3, V3) {
        let att = Quat::from_heading_pitch_bank(self.yaw, self.pitch + self.rise, 0.0);
        (att.right(), att.up(), att.forward())
    }
    pub fn up(&self) -> bool {
        self.down.is_none()
    }
    /// The share of their best speed they are going.
    pub fn speed(&self) -> f64 {
        self.vel.flat().length() / Rule::Run.value()
    }
}

/// What the game outside keeps of the last picture, for the line that says how the machine is keeping up.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drawn {
    pub cost: Option<guns_render::hall::Cost>,
    pub scene: (u32, u32),
    /// How far the last picture was between two steps.
    pub blend: f64,
}

/// Who got whom, and how long the line has been up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fell {
    pub who: usize,
    pub whom: usize,
    pub age: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Seconds before anybody may move.
    CountIn(f64),
    Play,
    /// Seconds since it was decided.
    Over(f64),
}

/// The line of a shot, for as long as it can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    pub from: V3,
    pub to: V3,
    pub age: f64,
}

/// One bright speck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub at: V3,
    pub vel: V3,
    pub age: f64,
    pub life: f64,
    pub size: f64,
    pub tint: [f32; 3],
    pub strong: f32,
}

/// A mark left where a shot stopped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: V3,
    pub way: V3,
    pub age: f64,
}

pub struct Shootout {
    pub arena: Arena,
    pub fighters: [Fighter; PLACES],
    pub bots: [Bot; PLACES],
    /// Who is a person, by place: the rest is the computer.
    pub people: [bool; PLACES],
    /// For timing a machine: this many pictures, whoever is there, with the computer in every place.
    pub shown: Option<usize>,
    /// Seconds of play.
    pub time: f64,
    pub stage: Stage,
    pub feed: Vec<Fell>,
    /// Who has won: nobody at all when it was drawn.
    pub won: Option<Option<usize>>,
    /// Where everybody was at the last step, for the picture between one step and the next: feet, yaw and pitch.
    /// Where everybody was at the last step: feet, yaw and pitch.
    pub was: [(V3, f64, f64); PLACES],
    pub tracers: Vec<Tracer>,
    pub sparks: Vec<Spark>,
    pub marks: Vec<Mark>,
    /// What there is to hear, and where it happened.
    cues: Vec<(guns_audio::Cue, V3)>,
    /// The picture is to be cut.
    cut: bool,
    /// Whether the hangar's boxes have been given to the renderer.
    pub furnished: bool,
    dice: [Rng; PLACES],
}

/// How far to the right and up `to` is from where `yaw` and `pitch` look: radians.
pub(crate) fn bearing(from: V3, to: V3, yaw: f64, pitch: f64) -> (f64, f64) {
    let to = to - from;
    (wrap_pi(to.flat().heading() - yaw), to.elevation() - pitch)
}

/// How far along a ray it meets somebody's body: a column from their feet to their shoulders.
fn body(from: V3, dir: V3, other: &Fighter) -> Option<f64> {
    let o = from - other.feet;
    let (a, b, c) = (dir.x * dir.x + dir.z * dir.z, 2.0 * (o.x * dir.x + o.z * dir.z), o.x * o.x + o.z * o.z - BODY_ROUND * BODY_ROUND);
    let under = b * b - 4.0 * a * c;
    if under < 0.0 {
        return None;
    }
    let root = under.sqrt();
    [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)].into_iter().find(|t| *t > 0.0 && (0.05..=BODY_TOP).contains(&(o.y + t * dir.y)))
}

/// How far along a ray it meets a ball.
fn ball(from: V3, dir: V3, mid: V3, round: f64) -> Option<f64> {
    let o = from - mid;
    let (b, c) = (2.0 * o.dot(dir), o.length_sq() - round * round);
    let under = b * b - 4.0 * c;
    if under < 0.0 {
        return None;
    }
    let t = 0.5 * (-b - under.sqrt());
    (t > 0.0).then_some(t)
}

impl Shootout {
    pub fn new(seed: u64) -> Shootout {
        let mut game = Shootout {
            arena: Arena::new(),
            fighters: std::array::from_fn(|_| Fighter::default()),
            bots: std::array::from_fn(|k| Bot::new(SEATS[k], seed + k as u64)),
            people: [true, false, false, false],
            shown: None,
            time: 0.0,
            stage: Stage::CountIn(0.0),
            feed: Vec::new(),
            won: None,
            was: [(V3::ZERO, 0.0, 0.0); PLACES],
            tracers: Vec::new(),
            sparks: Vec::new(),
            marks: Vec::new(),
            cues: Vec::new(),
            cut: true,
            furnished: false,
            dice: std::array::from_fn(|k| Rng::stream(seed, "shot", k as u64)),
        };
        game.begin();
        game
    }

    /// From the beginning, with the same people and the same computer.
    pub fn begin(&mut self) {
        for k in 0..PLACES {
            let (feet, yaw) = self.arena.stands[BEGIN[k]];
            self.fighters[k] = Fighter { feet, yaw, device: if self.people[k] { self.fighters[k].device } else { Device::None }, ..Fighter::default() };
            self.fighters[k].hands.close();
            self.bots[k] = Bot::new(SEATS[k], self.dice[k].next_u64());
            self.was[k] = (feet, yaw, 0.0);
        }
        (self.time, self.feed, self.won, self.tracers, self.sparks, self.marks, self.cues) = (0.0, Vec::new(), None, Vec::new(), Vec::new(), Vec::new(), Vec::new());
        self.stage = Stage::CountIn(Rule::Countdown.value());
        self.cut = true;
    }

    /// Who is in each seat, by place. Whoever comes or goes is heard of here.
    pub fn meet(&mut self, people: [bool; PLACES]) {
        let people = if self.shown.is_some() { [false; PLACES] } else { people };
        for (k, present) in people.into_iter().enumerate() {
            if self.people[k] != present {
                // Nothing that was asked for before is held to carry on asking.
                let hands = &mut self.fighters[k].hands;
                (hands.wish, self.fighters[k].device) = (hands::Wish::default(), Device::None);
                hands.close();
            }
        }
        self.people = people;
    }

    /// Once for each picture: what everybody asks for. Any order that comes of it is for the game around.
    pub fn read(&mut self, all: &[Option<DeviceInput>; PLACES]) -> Vec<Order> {
        let mut orders = Vec::new();
        let again = matches!(self.stage, Stage::Over(since) if since >= Rule::AgainAfter.value());
        for (k, &hand) in all.iter().enumerate() {
            let Some(input) = hand else { continue };
            self.fighters[k].hands.read(&input);
            self.fighters[k].device = Device::from_u32(input.device);
            if input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
                orders.push(Order::Pause);
            }
            if input.keys_pressed & key::R != 0 {
                orders.push(Order::Restart);
            }
            let chose = input.pressed & (button::A | button::CLICK | button::PLAY_PAUSE) != 0 || input.keys_pressed & (key::ENTER | key::SPACE) != 0;
            if again && chose {
                self.begin();
                self.cues.push((guns_audio::Cue::Choose, self.fighters[0].eye()));
            }
        }
        orders
    }

    /// Nobody pushes: for while the menu is up.
    pub fn rest(&mut self) {
        self.fighters.iter_mut().for_each(|f| f.hands.rest());
    }

    /// One step of 1/120 s.
    pub fn tick(&mut self) {
        self.was = std::array::from_fn(|k| {
            let f = &self.fighters[k];
            (f.feet, f.yaw, f.pitch)
        });
        for f in &mut self.fighters {
            (f.wait, f.safe) = ((f.wait - DT).max(0.0), (f.safe - DT).max(0.0));
            f.rise *= exp(-DT / SETTLES);
            f.jolt = (f.jolt - DT / 0.16).max(0.0);
            f.hurt = f.hurt.map(|(left, way)| (left - DT, way)).filter(|(left, _)| *left > 0.0);
            f.hit = f.hit.map(|(left, head)| (left - DT, head)).filter(|(left, _)| *left > 0.0);
            if let Some(left) = &mut f.load {
                *left -= DT;
                if *left <= 0.0 {
                    f.load = None;
                    f.shots = Rule::Gun(f.gun, OfGun::Shots).value() as u32;
                    self.cues.push((guns_audio::Cue::Filled, f.feet));
                }
            }
        }
        self.age();
        let going = match self.stage {
            Stage::CountIn(left) => {
                if left - DT <= 0.0 {
                    self.stage = Stage::Play;
                } else {
                    self.stage = Stage::CountIn(left - DT);
                }
                false
            }
            Stage::Play => {
                self.time += DT;
                if self.time >= Rule::Minutes.value() * 60.0 - 1e-9 {
                    self.end();
                }
                true
            }
            Stage::Over(since) => {
                self.stage = Stage::Over(since + DT);
                false
            }
        };
        // The computer in the seats nobody sits in.
        for k in 0..PLACES {
            if !self.people[k] {
                let wish = self.bots[k].wish(k, &self.fighters, &self.arena, going);
                self.fighters[k].hands.wish = wish;
            }
        }
        for k in 0..PLACES {
            self.look(k);
            self.walk(k);
        }
        self.apart();
        if going {
            for k in 0..PLACES {
                if self.fighters[k].hands.wish.fire {
                    self.fire(k);
                }
            }
        }
        for k in 0..PLACES {
            self.mind_the_fallen(k);
        }
    }

    /// What does not last: lines of shots, sparks, marks and the feed.
    fn age(&mut self) {
        self.tracers.retain_mut(|t| {
            t.age += DT;
            t.age < TRACER
        });
        self.sparks.retain_mut(|s| {
            (s.at, s.vel.y, s.age) = (s.at + s.vel * DT, s.vel.y - 0.6 * G0 * DT, s.age + DT);
            s.age < s.life
        });
        self.marks.retain_mut(|m| {
            m.age += DT;
            m.age < MARK
        });
        self.feed.retain_mut(|fell| {
            fell.age += DT;
            fell.age < FED
        });
    }

    /// Turn, as the stick asks, slower near somebody, and drawn a little towards them.
    fn look(&mut self, k: usize) {
        let (slow, pull) = self.aim_help(k);
        let f = &mut self.fighters[k];
        if !f.up() {
            return;
        }
        let stick = f.hands.wish.look;
        let turn = 1.0 - slow;
        let most = Rule::Pitch.radians();
        f.yaw = wrap_pi(f.yaw + Rule::Look.value() * keen(stick[0]) * turn * DT);
        f.pitch = (f.pitch + Rule::LookUp.value() * keen(stick[1]) * turn * DT).clamp(-most, most);
        if let Some((at, rate)) = pull {
            let (across, up) = bearing(f.eye(), at, f.yaw, f.pitch + f.rise);
            // Not for whoever is pushing away from them.
            let away = |push: f64, to: f64| push.abs() > 0.5 && to != 0.0 && push.signum() != to.signum();
            let most = rate * DT;
            if !away(stick[0], across) {
                f.yaw = wrap_pi(f.yaw + across.clamp(-most, most));
            }
            if !away(stick[1], up) {
                f.pitch = (f.pitch + up.clamp(-most, most)).clamp(-Rule::Pitch.radians(), Rule::Pitch.radians());
            }
        }
    }

    /// For whoever has a stick: how much slower it turns near somebody, and whether it is drawn to them.
    fn aim_help(&self, k: usize) -> (f64, Option<(V3, f64)>) {
        let (slow, cone, rate, near) = match self.fighters[k].device {
            Device::Pad | Device::Keyboard => (Rule::HelpSlow.value(), Rule::HelpCone.radians(), Rule::HelpPull.value(), Rule::HelpPullCone.radians()),
            Device::Remote => (Rule::RemoteSlow.value(), Rule::RemoteCone.radians(), Rule::RemotePull.value(), Rule::RemotePullCone.radians()),
            _ => return (0.0, None),
        };
        let mine = &self.fighters[k];
        let (eye, aim) = (mine.eye(), mine.axes().2);
        // The nearest to the middle of the picture, among those standing and not safe.
        let mut best: Option<(f64, V3)> = None;
        for (j, other) in self.fighters.iter().enumerate() {
            if j == k || !other.up() || other.safe > 0.0 {
                continue;
            }
            let chest = other.chest();
            let to = chest - eye;
            if to.length() > 0.5 && aim.angle_to(to) < cone && best.is_none_or(|(off, _)| aim.angle_to(to) < off) {
                best = Some((aim.angle_to(to), chest));
            }
        }
        let Some((off, chest)) = best.filter(|(_, chest)| self.arena.clear(eye, *chest)) else { return (0.0, None) };
        let share = 1.0 - off / cone;
        let pull = (off < near).then(|| (chest, rate * (1.0 - off / near)));
        (slow * share * share, pull)
    }

    /// Walk, as the stick asks, into nothing and up steps.
    fn walk(&mut self, k: usize) {
        let arena = &self.arena;
        let f = &mut self.fighters[k];
        if !f.up() {
            f.vel = V3::ZERO;
            return;
        }
        let stick = f.hands.wish.walk;
        let (right, _, ahead) = f.axes();
        // The stick walks by where they look, and looking down does not go faster.
        let to = (right * stick[0] + ahead * stick[1]).flat().clamp_length(1.0) * Rule::Run.value();
        let ease = lag(DT, 0.11);
        f.vel = v3(f.vel.x + (to.x - f.vel.x) * ease, f.vel.y, f.vel.z + (to.z - f.vel.z) * ease);
        let from = f.feet;
        let mut next = from + v3(f.vel.x, 0.0, f.vel.z) * DT;
        let into = |p: V3, above: f64| arena.room.blocks.iter().filter(|b| b.mid.y + b.half.y > above + step()).any(|b| arena::BALLS.iter().any(|h| b.touch(p + V3::UP * *h, ROUND).is_some()));
        // Up a step if there is one, and room to stand on it.
        let on = arena.floor(next.x, next.z, from.y + step());
        if on > from.y && into(v3(next.x, on, next.z), on) {
            next = from;
        } else if on <= from.y {
            // Out of what is in the way at their own height.
            for _ in 0..3 {
                let mut out = V3::ZERO;
                for b in arena.room.blocks.iter().filter(|b| b.mid.y + b.half.y > from.y + step()) {
                    for h in arena::BALLS {
                        if let Some((way, deep)) = b.touch(v3(next.x, on.max(from.y), next.z) + V3::UP * h, ROUND) {
                            out += way.flat() * deep;
                        }
                    }
                }
                if out.length_sq() < 1e-12 {
                    break;
                }
                next += out;
            }
            if into(v3(next.x, from.y, next.z), from.y) {
                next = from;
            }
        }
        let ground = arena.floor(next.x, next.z, from.y + step());
        if ground >= from.y - 1e-9 {
            (f.feet, f.vel.y) = (v3(next.x, ground, next.z), 0.0);
        } else {
            // Off an edge: down.
            let fall = f.vel.y - G0 * DT;
            let y = from.y + fall * DT;
            if y <= ground {
                (f.feet, f.vel.y) = (v3(next.x, ground, next.z), 0.0);
            } else {
                (f.feet, f.vel.y) = (v3(next.x, y, next.z), fall);
            }
        }
        f.stride += (f.feet - from).flat().length() * 2.9;
    }

    /// Nobody stands in anybody.
    fn apart(&mut self) {
        for b in 1..PLACES {
            for a in 0..b {
            let (left, right) = self.fighters.split_at_mut(b);
            let (x, y) = (&mut left[a], &mut right[0]);
            if !x.up() || !y.up() || (x.feet.y - y.feet.y).abs() > 1.5 {
                continue;
            }
            let between = y.feet - x.feet;
            let far = between.flat().length();
            if far >= 2.0 * ROUND || far < 1e-6 {
                continue;
            }
            let push = between.flat() * ((2.0 * ROUND - far) / far * 0.5);
            let (px, py) = (x.feet + push, y.feet - push);
            if self.arena.free(px) {
                x.feet = px;
            }
            if self.arena.free(py) {
                y.feet = py;
            }
            }
        }
    }

    /// One shot: a straight ray from the eye, stopped by whatever is solid.
    fn fire(&mut self, k: usize) {
        let f = &self.fighters[k];
        let gun = f.gun;
        if f.wait > 0.0 || f.load.is_some() || !f.up() {
            return;
        }
        let (eye, (right, up, ahead)) = (f.eye(), f.axes());
        // Where it goes: off the aim by a cone that is wider at a run.
        let still = Rule::Gun(gun, OfGun::Spread).radians();
        let spread = still + (Rule::Gun(gun, OfGun::Moving).radians() - still) * f.speed().min(1.0);
        let (off, way) = (spread * self.dice[k].unit().sqrt(), self.dice[k].unit() * TAU);
        let dir = (ahead + right * (tan(off) * cos(way)) + up * (tan(off) * sin(way))).unit();
        let reach = Rule::Reach.value();
        let mut far = self.arena.solid_before(eye, eye + dir * reach) * reach;
        let mut struck: Option<(usize, bool)> = None;
        for (j, other) in self.fighters.iter().enumerate() {
            if j == k || !other.up() || other.safe > 0.0 {
                continue;
            }
            if let Some(t) = body(eye, dir, other).filter(|t| *t < far) {
                (far, struck) = (t, Some((j, false)));
            }
            if let Some(t) = ball(eye, dir, other.head(), HEAD_ROUND).filter(|t| *t < far) {
                (far, struck) = (t, Some((j, true)));
            }
        }
        let hit = eye + dir * far;
        let muzzle = eye + right * 0.22 - up * 0.16 + ahead * 0.8;
        self.tracers.push(Tracer { from: muzzle, to: hit, age: 0.0 });
        self.sparks.push(Spark { at: muzzle, vel: V3::ZERO, age: 0.0, life: FLASH, size: 0.09, tint: [1.0, 0.85, 0.5], strong: 2.2 });
        if let Some((j, head)) = struck {
            self.sprinkle(k, hit, dir, [1.0, 0.9, 0.6], 3);
            self.hurt(k, j, head, gun, dir);
        } else if far < reach {
            // A mark on whatever stopped it.
            let wall = self.arena.room.blocks.iter().find(|b| b.before(eye, hit + dir * 0.01).is_some_and(|t| t * (far + 0.01) >= far - 0.05));
            let way = wall.map_or(-dir, |b| {
                let q = b.att.unrotate(hit - b.mid);
                let [sx, sy, sz] = [q.x.abs() / b.half.x, q.y.abs() / b.half.y, q.z.abs() / b.half.z];
                b.att.rotate(if sx > sy && sx > sz { v3(q.x.signum(), 0.0, 0.0) } else if sy > sz { v3(0.0, q.y.signum(), 0.0) } else { v3(0.0, 0.0, q.z.signum()) })
            });
            if self.marks.len() >= MARKS {
                self.marks.remove(0);
            }
            self.marks.push(Mark { at: hit + way * 0.012, way, age: 0.0 });
            self.sprinkle(k, hit, way, [1.0, 0.8, 0.45], 4);
        }
        let f = &mut self.fighters[k];
        (f.wait, f.shots, f.safe, f.jolt) = (Rule::Gun(gun, OfGun::Every).value(), f.shots - 1, 0.0, 1.0);
        f.stats.shots += 1;
        f.rise += Rule::Gun(gun, OfGun::Kick).radians();
        if f.shots == 0 {
            f.load = Some(Rule::Gun(gun, OfGun::Load).value());
        }
        self.cues.push((guns_audio::Cue::Shot, eye));
    }

    /// Bright specks from where something hit, thrown back off it.
    fn sprinkle(&mut self, k: usize, at: V3, off: V3, tint: [f32; 3], many: usize) {
        for _ in 0..many {
            let dice = &mut self.dice[k];
            let side = V3::from_heading(dice.unit() * TAU, dice.signed() * 0.5).flat().unit();
            let vel = (off.unit_or(V3::UP) * 2.5 + side * 2.0 * (0.4 + dice.unit())).clamp_length(4.5);
            let life = SPARK * (0.5 + 0.5 * dice.unit());
            self.sparks.push(Spark { at, vel, age: 0.0, life, size: 0.028, tint, strong: 1.8 });
        }
    }

    /// Somebody is hurt, and may fall.
    fn hurt(&mut self, k: usize, j: usize, head: bool, gun: Gun, dir: V3) {
        let mut how = Rule::Gun(gun, OfGun::Hurts).value() * if head { Rule::Head.value() } else { 1.0 };
        let (their_eye, fallen) = {
            let who = &mut self.fighters[j];
            let off = who.armour.min(how);
            (who.armour, how) = (who.armour - off, how - off);
            who.health -= how;
            // From where, as how far to the right of their picture it was.
            who.hurt = Some((1.4, wrap_pi((-dir).flat().heading() - who.yaw)));
            (who.eye(), who.health <= 0.0)
        };
        self.fighters[k].stats.hits += 1;
        self.fighters[k].hit = Some((0.3, head));
        self.cues.push((guns_audio::Cue::GotThem, self.fighters[k].eye()));
        self.cues.push((guns_audio::Cue::GotMe, their_eye));
        if fallen {
            self.fall(k, j);
        }
    }

    /// Somebody falls, and whoever did it is a fall nearer the end.
    fn fall(&mut self, k: usize, j: usize) {
        let their_eye = {
            let who = &mut self.fighters[j];
            (who.down, who.health, who.armour, who.load, who.hurt) = (Some(Rule::Down.value()), 0.0, 0.0, None, None);
            who.stats.fell += 1;
            who.eye()
        };
        let kills = {
            let me = &mut self.fighters[k];
            me.stats.kills += 1;
            me.stats.kills
        };
        self.feed.push(Fell { who: k, whom: j, age: 0.0 });
        if self.feed.len() > 4 {
            self.feed.remove(0);
        }
        self.cues.push((guns_audio::Cue::Fell, their_eye));
        if kills >= Rule::FirstTo.value() as u32 {
            self.end();
        }
    }

    /// It is over: whoever has made the most fall has won, and nobody has if two have the same.
    fn end(&mut self) {
        let most = self.fighters.iter().map(|f| f.stats.kills).max().unwrap_or(0);
        let top: Vec<usize> = (0..PLACES).filter(|&k| self.fighters[k].stats.kills == most).collect();
        self.won = Some((top.len() == 1).then(|| top[0]));
        self.stage = Stage::Over(0.0);
        self.fighters.iter_mut().for_each(|f| f.hands.wish.fire = false);
        self.cues.push((guns_audio::Cue::Won, self.fighters[0].eye()));
    }

    /// The fallen lie for as long as the table says, then come back.
    fn mind_the_fallen(&mut self, k: usize) {
        let Some(left) = self.fighters[k].down else { return };
        let f = &mut self.fighters[k];
        f.lying = (f.lying + DT / 0.35).min(1.0);
        if left - DT > 0.0 {
            f.down = Some(left - DT);
            return;
        }
        let (feet, yaw) = self.arena.stands[self.where_to(k)];
        let f = &mut self.fighters[k];
        (f.feet, f.yaw, f.pitch, f.vel) = (feet, yaw, 0.0, V3::ZERO);
        (f.health, f.gun, f.shots, f.safe) = (Rule::Health.value(), Gun::Stock, Rule::Gun(Gun::Stock, OfGun::Shots).value() as u32, Rule::Safe.value());
        (f.down, f.lying, f.load, f.wait, f.rise, f.jolt, f.armour, f.hurt) = (None, 0.0, None, 0.0, 0.0, 0.0, 0.0, None);
        // The trigger has to be let go before it fires again.
        f.hands.close();
        self.cues.push((guns_audio::Cue::Ready, f.eye()));
    }

    /// Where somebody comes back: the stand furthest from everybody else, and not in plain sight of anybody within six
    /// metres where any stand is clear of that.
    pub fn where_to(&self, k: usize) -> usize {
        let others: Vec<(V3, V3)> = self.fighters.iter().enumerate().filter(|(j, f)| *j != k && f.up()).map(|(_, f)| (f.eye(), f.feet)).collect();
        let seen = |eye: V3, feet: V3, at: V3| (feet - at).flat().length() < Rule::ClearOf.value() && self.arena.clear(eye, at + V3::UP * EYES);
        let mut best: Option<(bool, f64, usize)> = None;
        for (s, &(at, _)) in self.arena.stands.iter().enumerate() {
            let watched = others.iter().any(|(eye, feet)| seen(*eye, *feet, at));
            let nearest = others.iter().fold(f64::MAX, |far, (_, feet)| far.min((*feet - at).flat().length()));
            // Ties go round, so that it is not always the same corner.
            let turn = ((s + self.fighters[k].stats.fell as usize) % self.arena.stands.len()) as f64 * 1e-3;
            let worth = (!watched, nearest * 10.0 + turn);
            if best.is_none_or(|b| worth > (b.0, b.1)) {
                best = Some((worth.0, worth.1, s));
            }
        }
        best.map_or(0, |(_, _, s)| s)
    }

    /// What is heard once since the last picture, with where. `ear` is where it is listened from.
    pub fn take_cues(&mut self, ear: V3) -> Vec<guns_audio::Cue> {
        std::mem::take(&mut self.cues).into_iter().map(|(cue, at)| if cue == guns_audio::Cue::Shot && (at - ear).length() > 12.0 { guns_audio::Cue::ShotFar } else { cue }).collect()
    }

    /// The picture is to be cut, once.
    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    /// Whether the match is decided.
    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Over(_))
    }

    /// How many each has made fall.
    pub fn scores(&self) -> [u32; PLACES] {
        self.fighters.each_ref().map(|f| f.stats.kills)
    }

    /// The places that have a person in them, in order: one picture each.
    pub fn panes(&self) -> Vec<usize> {
        (0..PLACES).filter(|&k| self.shown.map_or(self.people[k], |n| k < n)).collect()
    }

    /// Where the first person's eye is, for whatever in the game asks where the player is.
    pub fn frame(&self) -> Frame {
        let first = &self.fighters[self.panes().first().copied().unwrap_or(0)];
        let player = JetFrame {
            id: JetId(0),
            side: Side::Player,
            kind: JetKind::Car,
            pos: first.eye(),
            vel: first.vel,
            att: Quat::from_heading_pitch_bank(first.yaw, first.pitch, 0.0),
            agl: EYES,
            tas: first.vel.length(),
            power: 0.0,
            on_ground: true,
            ..Default::default()
        };
        Frame { time: self.time, player, ..Default::default() }
    }

    /// What to draw, between the last step and this one: `blend` is how far.
    pub fn show(&self, blend: f64, display: (u32, u32)) -> Show {
        Show::of(self, blend, display)
    }

    /// The eye of whoever has the first picture, for whatever in the game asks where the player looks from.
    pub fn first_eye(&self) -> guns_render::Camera {
        let k = self.panes().first().copied().unwrap_or(0);
        let f = &self.fighters[k];
        show::camera(f, (f.feet, f.yaw, f.pitch), self.time, self.panes().len().max(1))
    }
}
