//! Everybody else in the air over Alaska: airliners and freighters on the way down to Anchorage International, float
//! planes at Lake Hood, light aircraft at Merrill and Palmer and along the highway, and a Cub and a tour helicopter up
//! the Knik. How many, where and how high is from published counts and charts: see docs/game/facts.md.
//!
//! Where each of them is follows from the time alone. What the player does moves them a little: they see him, and give
//! way as the rules of the air say, to the right when they meet nose to nose. None of them can be hit, none of them
//! speaks, and nobody but the eye knows that they are there.

use crate::airway::{Airway, Fix, circles, fix};
use crate::chance::{hash, pick};
use crate::country::Country;
use crate::picture::{Body, Moment, Picture, Shape, Wake};
use guns_core::math::{G0, atan2, smoothstep};
use guns_core::units::{FT, deg};
use guns_core::{JetFrame, Quat, V3};
use std::sync::Arc;

/// Who flies a way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fleet {
    /// Wide ones, most of them freighters.
    Heavy,
    /// What comes from the other towns.
    Regional,
    Light,
    Float,
    Cub,
    Glider,
    Tours,
}

struct Craft {
    fleet: Fleet,
    way: Arc<Airway>,
    /// Seconds ahead of the clock, and from one time that he sets out to the next.
    ahead: f64,
    every: f64,
    /// How much quicker than it is written down he goes, to be back in that time.
    hurry: f64,
    seed: u32,
    /// Sets out only when nobody is near this place, east and north, below this height: the tower would have him wait.
    held: Option<([f64; 2], f64, f64)>,
    /// Goes round over this runway at this height, while somebody else has the use of it.
    keeps_up: Option<([f64; 2], f64)>,
    now: Now,
}

/// What the player has made him do.
#[derive(Clone, Copy, Debug, Default)]
struct Now {
    /// Beside his way, metres, and how fast that changes.
    aside: V3,
    moves: V3,
    /// How far he leans for it.
    leans: f64,
    /// 0 as it is flown, 1 up at the height of the circuit.
    up: f64,
    /// Which time round this is, and whether he stays at home for it.
    round: i64,
    home: bool,
}

/// Seconds from one look round to the next.
const EVERY: f64 = 0.05;
/// How far off he sees somebody, and how long before they would meet he does something about it.
const SEES: f64 = 7_000.0;
const SOON: f64 = 22.0;
/// The least there should be between them, metres, on the level and in height.
const APART: [f64; 2] = [420.0, 160.0];
/// How fast he gets out of the way, sideways and up or down, m/s, and how far he goes for it.
const QUICK: [f64; 2] = [24.0, 9.0];
const FAR: [f64; 2] = [650.0, 180.0];
/// How fast he comes back.
const BACK: f64 = 9.0;
/// Below this over the ground he is landing or taking off, and stays on his line.
const LOW: f64 = 45.0;
/// Nobody appears nearer than this.
const BIRTH: f64 = 3_000.0;

pub struct Sky {
    craft: Vec<Craft>,
    /// Aircraft that stand about on the airfields and float at the docks.
    parked: Vec<Body>,
    /// Places where nobody flies while a mission is on, and how far round. The big ones are too high to mind.
    pub closed: Vec<([f64; 2], f64)>,
    /// No lakes to land on, and nobody up for fun.
    pub winter: bool,
    /// Only those with a licence for the dark.
    pub dark: bool,
    /// Metres above the sea to the bottom of a layer of cloud. Whoever flies by eye stays under it.
    pub ceiling: f64,
    looked: f64,
    from: Option<V3>,
}

fn is_heavy(fleet: Fleet) -> bool {
    matches!(fleet, Fleet::Heavy | Fleet::Regional)
}

impl Craft {
    /// Which time round, and how long into it.
    fn clock(&self, time: f64) -> (i64, f64) {
        let t = time + self.ahead;
        ((t / self.every).floor() as i64, t.rem_euclid(self.every) * self.hurry)
    }

    fn shape(&self) -> (Shape, [f32; 3]) {
        // Whoever goes round and round is always the same one.
        let round = if self.way.ring { 0 } else { self.now.round as i32 };
        let own = |what: i32| pick(self.seed, round, what);
        let shape = match self.fleet {
            Fleet::Heavy => match own(1) {
                p if p < 0.60 => Shape::Jumbo,
                _ => Shape::Widebody,
            },
            Fleet::Regional => match own(1) {
                p if p < 0.50 => Shape::Airliner,
                _ => Shape::Commuter,
            },
            Fleet::Light => Shape::Lightplane,
            Fleet::Float => Shape::FloatPlane,
            Fleet::Cub => Shape::Cub,
            Fleet::Glider => Shape::Glider,
            Fleet::Tours => Shape::Rotorcraft,
        };
        (shape, paint(shape, own(2)))
    }

    /// Where he is and how he moves, turns included, or nothing when he is not up.
    fn spot(&self, time: f64) -> Option<(crate::airway::Spot, V3)> {
        let (_, t) = self.clock(time);
        if self.now.home || t > self.way.lasts() && !self.way.ring {
            return None;
        }
        // Back before his time, he stands where he began.
        let mut s = self.way.spot(t.min(self.way.lasts()));
        s.vel *= self.hurry;
        if let Some((_, high)) = self.keeps_up {
            s.at.y += (high - s.at.y).max(0.0) * self.now.up;
        }
        Some((s, self.now.aside))
    }
}

/// What it is painted, in linear light.
fn paint(shape: Shape, chance: f64) -> [f32; 3] {
    let one = |of: &[[f32; 3]]| of[(chance * of.len() as f64) as usize % of.len()];
    match shape {
        Shape::Jumbo | Shape::Widebody | Shape::Airliner => one(&[[0.03, 0.05, 0.20], [0.34, 0.05, 0.03], [0.05, 0.05, 0.06], [0.30, 0.19, 0.03], [0.55, 0.56, 0.58], [0.03, 0.16, 0.13]]),
        Shape::Commuter => one(&[[0.55, 0.06, 0.03], [0.04, 0.09, 0.25], [0.55, 0.55, 0.53]]),
        Shape::Cub => one(&[[0.72, 0.42, 0.02], [0.72, 0.42, 0.02], [0.60, 0.05, 0.02], [0.66, 0.66, 0.63]]),
        Shape::Glider => [0.80, 0.80, 0.79],
        Shape::Rotorcraft => one(&[[0.50, 0.03, 0.02], [0.03, 0.07, 0.22], [0.04, 0.04, 0.04]]),
        _ => one(&[[0.50, 0.04, 0.02], [0.03, 0.10, 0.32], [0.55, 0.38, 0.03], [0.03, 0.20, 0.09], [0.30, 0.31, 0.33], [0.62, 0.20, 0.02]]),
    }
}

/// How each looks before it is lit: `lamp` is the landing lights, 0..1.
fn body(shape: Shape, tint: [f32; 3], at: V3, turn: Quat, vel: V3, flies: bool, wheels_up: f32, lamp: f32) -> Body {
    Body { shape, at, turn, scale: 1.0, tint, pose: [0.0, wheels_up, if flies { 1.0 } else { 0.0 }, lamp], vel }
}

impl Sky {
    /// Over Anchorage and the country round it.
    pub fn alaska(land: &dyn Country, seed: u32) -> Sky {
        let lake = land.height(0.5 * (HOOD[0][0] + HOOD[1][0]), 0.5 * (HOOD[0][1] + HOOD[1][1]));
        let on_lake = |fixes: &[Fix]| -> Vec<Fix> { fixes.iter().map(|f| if f.height == LAKE { Fix { height: lake, ..*f } } else { *f }).collect() };
        let glides = [fix(4_600.0, 27_000.0, 820.0, 30.0, 250.0), fix(4_400.0, 32_600.0, 740.0, 30.0, 300.0), fix(6_300.0, 32_900.0, 670.0, 28.0, 300.0), fix(7_300.0, 31_000.0, 610.0, 27.0, 300.0)];
        let soaring: Vec<Fix> = circles(THERMAL, 190.0, 7, [560.0, 900.0], 25.0).into_iter().chain(glides).collect();
        // The jets' own way in and out of Elmendorf lies across that of whoever leaves Anchorage to the north.
        let elmendorf = Some(([-42_000.0, -7_500.0], 13_000.0, 2_200.0));
        let over = |east, north, height| Some(([east, north], height));
        let plans = [
            Plan { fleet: Fleet::Heavy, way: Airway::new(&SEVEN_RIGHT, false, land), many: 7, every: Some(1_200.0), held: None, keeps_up: None },
            Plan { fleet: Fleet::Regional, way: Airway::new(&SEVEN_LEFT, false, land), many: 4, every: Some(1_200.0), held: None, keeps_up: None },
            Plan { fleet: Fleet::Heavy, way: Airway::new(&THREE_THREE, false, land), many: 4, every: Some(900.0), held: elmendorf, keeps_up: None },
            Plan { fleet: Fleet::Regional, way: Airway::new(&THREE_THREE_SHORT, false, land), many: 2, every: Some(900.0), held: elmendorf, keeps_up: None },
            Plan::round(Fleet::Float, Airway::new(&on_lake(&HOOD_CIRCUIT), true, land), 1),
            Plan::round(Fleet::Light, Airway::new(&MERRILL_CIRCUIT, true, land), 2).up(over(-37_200.0, -10_290.0, 274.0)),
            Plan::round(Fleet::Light, Airway::new(&PALMER_CIRCUIT, true, land), 1).up(over(3_320.0, 31_850.0, 380.0)),
            Plan::round(Fleet::Cub, Airway::new(&KNIK_BAR, true, land), 1),
            Plan::round(Fleet::Float, Airway::new(&on_lake(&HOOD_EAST), true, land), 2),
            Plan::round(Fleet::Float, Airway::new(&on_lake(&HOOD_NORTH), true, land), 1),
            Plan::round(Fleet::Light, Airway::new(&HIGHWAY, true, land), 3),
            Plan::round(Fleet::Cub, Airway::new(&KNIK, true, land), 1),
            Plan::round(Fleet::Tours, Airway::new(&GLACIER, true, land), 1),
            Plan::round(Fleet::Glider, Airway::new(&soaring, true, land), 1),
        ];
        let craft = timetable(plans, seed);
        Sky { craft, parked: parked(land, seed), closed: Vec::new(), winter: false, dark: false, ceiling: f64::MAX, looked: f64::MIN, from: None }
    }

    /// Another flight begins.
    pub fn restart(&mut self) {
        (self.looked, self.from) = (f64::MIN, None);
        for c in &mut self.craft {
            c.now = Now { round: i64::MIN, ..Default::default() };
        }
    }

    fn is_out(&self, fleet: Fleet) -> bool {
        match fleet {
            Fleet::Heavy | Fleet::Regional => true,
            Fleet::Float | Fleet::Glider | Fleet::Tours => !self.winter && !self.dark,
            Fleet::Light | Fleet::Cub => !self.dark,
        }
    }

    fn is_closed(&self, fleet: Fleet, at: V3) -> bool {
        !is_heavy(fleet) && (at.y > self.ceiling - 100.0 || self.closed.iter().any(|([e, n], reach)| (at.x - e) * (at.x - e) + (at.z - n) * (at.z - n) < reach * reach))
    }

    /// Everybody looks out for the player. Once for each tick.
    pub fn step(&mut self, jet: &JetFrame, time: f64, land: &dyn Country) {
        if time - self.looked < EVERY - 1e-6 && time >= self.looked {
            return;
        }
        let dt = (time - self.looked).clamp(0.0, 0.2);
        self.looked = time;
        // The first moment of a flight, or he has been put somewhere else.
        let fresh = self.from.is_none_or(|p| (p - jet.pos).length() > 1_500.0);
        self.from = Some(jet.pos);
        for c in &mut self.craft {
            let (round, _) = c.clock(time);
            if round != c.now.round || fresh {
                let again = c.now.round != i64::MIN && c.way.ring && !fresh;
                c.now.round = round;
                if !again {
                    c.now.home = false;
                    let near = c.held.is_some_and(|([e, n], reach, high)| (V3 { x: e, y: jet.pos.y, z: n } - jet.pos).length() < reach && jet.pos.y < high);
                    // In the middle of it already, he goes on, but nobody is there all of a sudden.
                    let born = c.spot(time).is_some_and(|(s, _)| (s.at - jet.pos).length() < BIRTH);
                    c.now = Now { round, home: near && !fresh || born && fresh, ..Default::default() };
                }
            }
            if let Some(([e, n], high)) = c.keeps_up {
                let above = jet.pos.y - land.height(e, n);
                let wants = jet.alive && (jet.pos.x - e).abs().max((jet.pos.z - n).abs()) < 7_000.0 && above < high + 250.0;
                // As fast as he can climb.
                let rate = 4.5 / 250.0 * dt;
                c.now.up = (c.now.up + if wants { rate } else { -rate }).clamp(0.0, 1.0);
            }
            let Some((s, aside)) = c.spot(time) else { continue };
            let at = s.at + aside;
            let t = c.clock(time).1;
            // From where he really is: his way may be lower than he is flying.
            let off = at - c.way.place(t);
            let meets = |soon: f64| c.way.place(t + soon) + off;
            let miss = if jet.alive && (at - jet.pos).length_sq() < SEES * SEES { nearest(meets, jet) } else { None };
            give_way(&mut c.now, at, s.vel, s.heading, miss, jet, dt, land);
        }
    }

    pub fn show(&self, now: &Moment<'_>, out: &mut Picture) {
        let Moment { time, sight, land, lamps } = *now;
        for c in self.craft.iter().filter(|c| self.is_out(c.fleet)) {
            let Some((s, aside)) = c.spot(time) else { continue };
            let at = s.at + aside + c.now.moves * (time - self.looked).clamp(0.0, EVERY);
            if self.is_closed(c.fleet, at) {
                continue;
            }
            let (shape, tint) = c.shape();
            if !sight.shows(at, shape.reach()) {
                continue;
            }
            let speed = s.vel.length();
            let over = at.y - ground(land, at);
            let flies = over > 1.0 && speed > 12.0;
            // Up soon after he has left the ground, and down a few miles out.
            let wheels_up = if s.vel.y > 1.0 { smoothstep(over, 50.0, 130.0) } else { smoothstep(over, 520.0, 600.0) };
            let afloat = shape == Shape::FloatPlane && !flies;
            // The nose is a little higher than the way he goes, and more so the slower he is.
            let nose = if flies && shape != Shape::Rotorcraft { atan2(s.vel.y, speed) + deg(if is_heavy(c.fleet) { 3.5 } else { 2.0 }) } else if shape == Shape::Rotorcraft && speed > 5.0 { -deg(4.0) } else { 0.0 };
            let lean = if flies { s.bank + c.now.leans } else { 0.0 };
            // The big ones show their landing lights the whole way down. The rest when it is getting dark.
            let lamp = if speed < 0.5 { 0.0 } else if is_heavy(c.fleet) { if at.y < 3_000.0 { 1.0 } else { 0.0 } } else { lamps };
            out.add(body(shape, tint, at, Quat::from_heading_pitch_bank(s.heading, nose, lean), s.vel + c.now.moves, flies, wheels_up as f32, lamp));
            if afloat && speed > 0.8 && out.wakes.len() < out.wakes.capacity() {
                out.wakes.push(Wake { at: at + V3::UP * 0.05, heading: s.heading as f32, long: (14.0 + 5.0 * speed) as f32, strength: (speed / 7.0).min(1.0) as f32 });
            }
        }
        for b in &self.parked {
            if (self.winter && b.shape == Shape::FloatPlane) || !sight.shows(b.at, b.shape.reach()) {
                continue;
            }
            out.add(*b);
        }
    }

    /// Who is up, where, and how he moves.
    pub fn airborne(&self, time: f64) -> impl Iterator<Item = (Shape, V3, V3)> {
        self.craft.iter().filter(|c| self.is_out(c.fleet)).filter_map(move |c| {
            let (s, aside) = c.spot(time)?;
            (!self.is_closed(c.fleet, s.at)).then(|| (c.shape().0, s.at + aside, s.vel))
        })
    }

    pub fn standing(&self) -> &[Body] {
        &self.parked
    }
}

fn ground(land: &dyn Country, at: V3) -> f64 {
    land.height(at.x, at.z)
}

/// The nearest that they will come to each other in the next while, if the player goes on as he does: from him to the
/// other, and in how many seconds. Nothing while there is room enough.
fn nearest(meets: impl Fn(f64) -> V3, jet: &JetFrame) -> Option<(V3, f64)> {
    let mut best: Option<(V3, f64, f64)> = None;
    for k in 0..=SOON as i32 {
        let soon = f64::from(k);
        let miss = meets(soon) - (jet.pos + jet.vel * soon);
        // How much of the room there should be is left.
        let share = (miss.flat().length() / APART[0]).max(miss.y.abs() / APART[1]);
        // A fast jet goes a long way in a second, so whatever is on the way from here to there counts as well.
        let margin = 0.5 * jet.vel.length() / APART[0];
        if share < 1.0 + margin && best.is_none_or(|b| share < b.2) {
            best = Some((miss, soon, share));
        }
    }
    best.map(|(miss, soon, _)| (miss, soon))
}

/// By the rules: nose to nose each turns to the right, whoever is overtaken goes on, and nobody passes over, under or
/// ahead of another close by. The player may do as he likes, so all of the giving way is theirs.
#[allow(clippy::too_many_arguments)]
fn give_way(now: &mut Now, at: V3, vel: V3, heading: f64, miss: Option<(V3, f64)>, jet: &JetFrame, dt: f64, land: &dyn Country) {
    let to = at - jet.pos;
    let mut wants = V3::ZERO;
    let over = at.y - ground(land, at);
    let low = over < LOW;
    if let Some((miss, soon)) = miss.filter(|_| !low && vel.length() > 12.0) {
        let right = V3::from_heading(heading + deg(90.0), 0.0);
        // Nose to nose it is to the right. Otherwise the side that he will pass on anyway, and no change of mind.
        // Across the line along which they come together: along it there is nothing to gain.
        let line = (vel - jet.vel).flat().unit_or(V3::FORWARD);
        let across = V3::UP.cross(line);
        let (beside, going) = (miss.dot(across), now.moves.dot(across));
        let side = if beside.abs() > 60.0 { beside } else if going.abs() > 4.0 { going } else { right.dot(across) };
        let away = across * if side < 0.0 { -1.0 } else { 1.0 };
        // Early and gently, or late and hard.
        let hurry = if soon < 12.0 { 1.0 } else { 0.6 };
        let up = miss.y > 30.0 || over < 200.0;
        wants = away * (QUICK[0] * hurry) + V3::UP * (QUICK[1] * hurry * if up { 1.0 } else { -1.0 });
    }
    let asked = wants.length_sq() > 0.0;
    if !asked {
        // Back to where he was going, gently.
        let far = now.aside.length();
        wants = if far > 0.5 && !(jet.alive && to.length() < 1_200.0) { now.aside * (-(0.12 * far).min(BACK) / far) } else { V3::ZERO };
        if low {
            wants *= 2.0;
        }
    }
    let was = now.moves;
    let gain = wants - now.moves;
    let most = if asked { 7.0 } else { 2.5 } * dt;
    now.moves += gain * (most / gain.length().max(1e-6)).min(1.0);
    now.aside += now.moves * dt;
    let level = now.aside.flat();
    if level.length() > FAR[0] {
        now.aside = level * (FAR[0] / level.length()) + V3::UP * now.aside.y;
    }
    // Down only as far as there is air under him.
    let floor = (ground(land, at) + 60.0 - (at.y - now.aside.y)).min(0.0).max(-FAR[1]);
    now.aside.y = now.aside.y.clamp(floor, FAR[1]);
    let right = V3::from_heading(heading + deg(90.0), 0.0);
    let pushed = if dt > 0.0 { (now.moves - was).dot(right) / dt } else { 0.0 };
    now.leans += (atan2(pushed, G0) - now.leans) * (dt / 0.5).min(1.0);
}

/// Stands for the height of the lake until that is known.
const LAKE: f64 = -1.0;

/// So many who go the same way one behind the other, and how long it takes until it is the first one's turn again.
struct Plan {
    fleet: Fleet,
    way: Airway,
    many: i32,
    /// Seconds, or nothing for a ring, which is as long as it is.
    every: Option<f64>,
    held: Option<([f64; 2], f64, f64)>,
    keeps_up: Option<([f64; 2], f64)>,
}

impl Plan {
    fn round(fleet: Fleet, way: Airway, many: i32) -> Plan {
        Plan { fleet, way, many, every: None, held: None, keeps_up: None }
    }
    fn up(self, keeps_up: Option<([f64; 2], f64)>) -> Plan {
        Plan { keeps_up, ..self }
    }
}

/// After this many seconds everything is where it was: every way round takes a whole share of it.
const DAY: f64 = 7_200.0;
/// How far apart they are to be at the least, metres, with height counted three times.
const ROOM: f32 = 900.0;

fn bounds(steps: &[Option<[f32; 3]>]) -> [[f32; 3]; 2] {
    steps.iter().flatten().fold([[f32::MAX; 3], [f32::MIN; 3]], |[low, high], p| [core::array::from_fn(|k| low[k].min(p[k])), core::array::from_fn(|k| high[k].max(p[k]))])
}

/// Say who begins when, so that no two ever come near each other.
fn timetable(plans: impl IntoIterator<Item = Plan>, seed: u32) -> Vec<Craft> {
    const LOOK: f64 = 4.0;
    let looks = (DAY / LOOK) as usize;
    let mut craft: Vec<Craft> = Vec::new();
    // Where each is at every look, height counted three times, and whether he is moving.
    let mut taken: Vec<([[f32; 3]; 2], Vec<Option<[f32; 3]>>)> = Vec::new();
    for (n, plan) in plans.into_iter().enumerate() {
        let own = hash(n as i32, 31, seed);
        let lasts = plan.way.lasts();
        let every = plan.every.unwrap_or_else(|| {
            // A little quicker or slower than he would, or a longer wait where he waits anyway.
            let least = lasts * 0.94;
            (1..=60).rev().map(|parts| DAY / f64::from(parts)).find(|t| *t >= least).unwrap_or(DAY)
        });
        let hurry = if plan.every.is_some() || plan.way.waits() && every > lasts { 1.0 } else { lasts / every };
        let steps: Vec<Option<[f32; 3]>> = (0..looks)
            .map(|k| {
                let t = (k as f64 * LOOK).rem_euclid(every) * hurry;
                let (here, soon) = (plan.way.place(t.min(lasts)), plan.way.place((t + 1.0).min(lasts)));
                let gone = t > lasts;
                (!gone && (here - soon).length() > 6.0).then_some([here.x as f32, 3.0 * here.y as f32, here.z as f32])
            })
            .collect();
        let apart = every / f64::from(plan.many);
        // Most of them never come anywhere near each other, and no small one crosses the way of the big ones.
        let mine = bounds(&steps);
        let near: Vec<&Vec<Option<[f32; 3]>>> = taken.iter().zip(&craft).filter(|((b, _), c)| is_heavy(c.fleet) == is_heavy(plan.fleet) && (0..3).all(|k| mine[0][k] < b[1][k] + ROOM && b[0][k] < mine[1][k] + ROOM)).map(|((_, way), _)| way).collect();
        // The least room anybody would have, or anything less than `best` once it is known to be that.
        let room = |shift: usize, best: f32| {
            let mut least = f32::MAX;
            for (k, other) in (0..plan.many).flat_map(|k| near.iter().map(move |other| (k, other))) {
                let from = shift + (apart * f64::from(k) / LOOK) as usize;
                // Not in order: moments next to each other tell the same story.
                for i in (0..looks).map(|i| i * 77 % looks) {
                    if let (Some(a), Some(b)) = (steps[(i + from) % looks], other[i]) {
                        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                        least = least.min(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
                        if least <= best {
                            return least;
                        }
                    }
                }
            }
            least
        };
        let first = pick(own, 0, 6);
        let mut best = (0.0, -1.0);
        let tries = (apart / (2.0 * LOOK)) as i32;
        for t in 0..tries {
            let ahead = ((first + f64::from(t) / f64::from(tries)).fract() * apart / LOOK).floor() * LOOK;
            let room = room((ahead / LOOK) as usize, best.1);
            if room > best.1 {
                best = (ahead, room);
            }
            if room > ROOM * ROOM {
                break;
            }
        }
        let way = Arc::new(plan.way);
        for k in 0..plan.many {
            let ahead = best.0 + (apart * f64::from(k) / LOOK).floor() * LOOK;
            let from = (ahead / LOOK) as usize;
            taken.push((mine, (0..looks).map(|i| steps[(i + from) % looks]).collect()));
            craft.push(Craft { fleet: plan.fleet, way: way.clone(), ahead, every, hurry, seed: hash(k, 7, own), held: plan.held, keeps_up: plan.keeps_up, now: Now { round: i64::MIN, ..Default::default() } });
        }
    }
    craft
}
/// The long way across Lake Hood, west end and east end.
const HOOD: [[f64; 2]; 2] = [[-44_440.0, -14_110.0], [-43_600.0, -14_175.0]];
/// Where the air goes up in the afternoon, on the sunny side of the valley.
const THERMAL: [f64; 2] = [7_600.0, 29_300.0];

/// Height of the runways at Anchorage.
const ANC: f64 = 32.4;
/// The instrument approach to runway 7R, from over the inlet, three degrees down: touch, roll out, and off to the south.
const SEVEN_RIGHT: [Fix; 11] = [
    fix(-70_000.0, -92_000.0, 4_200.0, 150.0, 4_000.0),
    fix(-86_000.0, -52_000.0, 2_500.0, 130.0, 5_000.0),
    fix(-86_000.0, -15_090.0, 1_600.0, 105.0, 5_000.0),
    fix(-66_000.0, -15_312.0, ANC + 957.0, 80.0, 0.0),
    fix(-47_660.0, -15_520.0, ANC, 73.0, 0.0),
    fix(-45_900.0, -15_540.0, ANC, 26.0, 0.0),
    fix(-45_330.0, -15_547.0, ANC, 9.0, 40.0),
    fix(-45_300.0, -15_760.0, ANC, 8.0, 40.0),
    fix(-44_980.0, -15_800.0, ANC, 7.0, 40.0),
    fix(-44_960.0, -16_000.0, ANC, 4.0, 0.0),
    fix(-44_960.0, -16_020.0, ANC, 1.0, 0.0),
];
/// 7L, for the smaller ones: a little behind and to the side, and off to the north.
const SEVEN_LEFT: [Fix; 9] = [
    fix(-90_000.0, -40_000.0, 2_600.0, 130.0, 4_000.0),
    fix(-84_000.0, -14_905.0, 1_500.0, 100.0, 4_000.0),
    fix(-62_000.0, -15_149.0, ANC + 806.0, 74.0, 0.0),
    fix(-45_800.0, -15_328.0, ANC, 64.0, 0.0),
    fix(-44_560.0, -15_342.0, ANC, 16.0, 0.0),
    fix(-44_030.0, -15_348.0, ANC, 9.0, 30.0),
    fix(-44_030.0, -15_198.0, ANC, 8.0, 30.0),
    fix(-43_905.0, -15_199.0, ANC, 7.0, 30.0),
    fix(-43_900.0, -15_065.0, ANC, 1.0, 0.0),
];
/// Off runway 33, over the water, and away to the west.
const THREE_THREE: [Fix; 8] = [
    fix(-45_712.0, -14_990.0, ANC, 0.0, 0.0).waits(35.0),
    fix(-46_270.0, -12_800.0, ANC, 82.0, 0.0),
    fix(-46_700.0, -11_100.0, ANC + 120.0, 85.0, 0.0),
    fix(-47_900.0, -6_500.0, 520.0, 95.0, 5_000.0),
    fix(-60_000.0, 4_000.0, 1_500.0, 125.0, 6_000.0),
    fix(-80_000.0, 9_000.0, 2_900.0, 150.0, 6_000.0),
    fix(-105_000.0, 11_000.0, 4_600.0, 170.0, 0.0),
    fix(-125_000.0, 12_000.0, 5_800.0, 190.0, 0.0),
];
const THREE_THREE_SHORT: [Fix; 7] = [
    fix(-45_712.0, -14_990.0, ANC, 0.0, 0.0).waits(25.0),
    fix(-46_100.0, -13_460.0, ANC, 66.0, 0.0),
    fix(-46_550.0, -11_700.0, ANC + 170.0, 75.0, 0.0),
    fix(-48_600.0, -8_500.0, 600.0, 95.0, 3_500.0),
    fix(-62_000.0, -14_000.0, 1_700.0, 115.0, 5_000.0),
    fix(-74_000.0, -40_000.0, 3_400.0, 140.0, 5_000.0),
    fix(-80_000.0, -95_000.0, 5_600.0, 150.0, 0.0),
];
/// To the north of the lake at 673 ft, which is lower than anybody else.
const HOOD_CIRCUIT: [Fix; 8] = [
    fix(-43_680.0, -14_169.0, LAKE, 23.0, 0.0),
    fix(-43_880.0, -14_153.0, LAKE, 20.0, 0.0),
    fix(-44_330.0, -14_119.0, LAKE, 29.0, 0.0),
    fix(-45_250.0, -14_048.0, 110.0, 34.0, 260.0),
    fix(-45_150.0, -12_750.0, 673.0 * FT, 40.0, 260.0),
    fix(-41_700.0, -13_015.0, 673.0 * FT, 42.0, 260.0),
    fix(-41_800.0, -14_314.0, 130.0, 34.0, 260.0),
    fix(-43_580.0, -14_177.0, LAKE, 26.0, 0.0),
];
/// Out along Tudor Road below 900 ft, up the highway, up the Knik to the glacier and the lake behind it, and home at 1,500.
const HOOD_EAST: [Fix; 34] = [
    fix(-44_420.0, -14_112.0, LAKE, 0.0, 0.0).waits(70.0),
    fix(-43_650.0, -14_171.0, LAKE, 29.0, 0.0),
    fix(-41_900.0, -14_330.0, 160.0, 40.0, 900.0),
    fix(-38_400.0, -14_880.0, 265.0, 50.0, 700.0),
    fix(-31_600.0, -14_700.0, 265.0, 52.0, 700.0),
    fix(-28_300.0, -7_000.0, 640.0, 52.0, 900.0),
    fix(-23_000.0, -300.0, 762.0, 54.0, 900.0),
    fix(-18_300.0, 12_000.0, 762.0, 54.0, 900.0),
    fix(-7_000.0, 20_200.0, 700.0, 54.0, 900.0),
    fix(3_500.0, 23_300.0, 540.0, 54.0, 900.0),
    fix(11_500.0, 21_900.0, 500.0, 54.0, 900.0),
    fix(19_500.0, 17_700.0, 480.0, 54.0, 900.0),
    fix(28_300.0, 12_300.0, 480.0, 52.0, 700.0),
    fix(29_900.0, 9_600.0, 360.0, 50.0, 500.0),
    fix(30_950.0, 5_600.0, 330.0, 50.0, 600.0),
    fix(30_600.0, 1_300.0, 330.0, 50.0, 600.0),
    fix(33_200.0, -2_200.0, 360.0, 48.0, 500.0),
    fix(32_300.0, -4_200.0, 420.0, 48.0, 500.0),
    fix(30_600.0, -2_400.0, 480.0, 48.0, 500.0),
    fix(30_500.0, 1_200.0, 520.0, 50.0, 600.0),
    fix(30_900.0, 5_600.0, 540.0, 50.0, 600.0),
    fix(29_300.0, 10_600.0, 560.0, 52.0, 600.0),
    fix(27_500.0, 14_200.0, 620.0, 54.0, 700.0),
    fix(20_500.0, 19_600.0, 700.0, 54.0, 900.0),
    fix(6_000.0, 23_300.0, 900.0, 54.0, 900.0),
    fix(-7_800.0, 21_700.0, 1_067.0, 54.0, 900.0),
    fix(-19_600.0, 12_600.0, 1_067.0, 54.0, 900.0),
    fix(-24_300.0, 300.0, 1_000.0, 54.0, 900.0),
    fix(-29_600.0, -7_200.0, 700.0, 52.0, 900.0),
    fix(-32_000.0, -15_300.0, 457.0, 52.0, 900.0),
    fix(-39_800.0, -15_100.0, 300.0, 46.0, 700.0),
    fix(-41_700.0, -14_322.0, 150.0, 36.0, 900.0),
    fix(-43_580.0, -14_177.0, LAKE, 26.0, 0.0),
    fix(-44_250.0, -14_125.0, LAKE, 4.0, 0.0),
];
/// North across the water at 600 ft, over the farms at Point MacKenzie to Big Lake, and back.
const HOOD_NORTH: [Fix; 20] = [
    fix(-43_640.0, -14_172.0, LAKE, 0.0, 0.0).waits(55.0),
    fix(-44_380.0, -14_115.0, LAKE, 29.0, 0.0),
    fix(-45_250.0, -14_048.0, 100.0, 36.0, 300.0),
    fix(-44_700.0, -11_800.0, 183.0, 48.0, 600.0),
    fix(-44_500.0, -4_000.0, 183.0, 52.0, 700.0),
    fix(-46_500.0, 2_000.0, 260.0, 53.0, 900.0),
    fix(-47_500.0, 10_000.0, 320.0, 53.0, 900.0),
    fix(-37_000.0, 25_500.0, 300.0, 52.0, 900.0),
    fix(-33_500.0, 27_500.0, 330.0, 52.0, 700.0),
    fix(-34_000.0, 22_500.0, 360.0, 53.0, 700.0),
    fix(-43_500.0, 8_000.0, 330.0, 53.0, 900.0),
    fix(-42_800.0, -4_500.0, 190.0, 52.0, 900.0),
    fix(-42_900.0, -11_500.0, 200.0, 46.0, 700.0),
    fix(-41_000.0, -13_500.0, 190.0, 42.0, 500.0),
    fix(-41_300.0, -14_352.0, 140.0, 34.0, 420.0),
    fix(-43_580.0, -14_177.0, LAKE, 26.0, 0.0),
    fix(-43_980.0, -14_146.0, LAKE, 6.0, 0.0),
    fix(-44_060.0, -14_140.0, LAKE, 5.0, 14.0),
    fix(-44_055.0, -14_085.0, LAKE, 5.0, 14.0),
    fix(-43_700.0, -14_112.0, LAKE, 5.0, 14.0),
];
/// Round to the south of Merrill, where the city is. The jets have the air to the north.
const MERRILL: f64 = 39.6;
const MERRILL_CIRCUIT: [Fix; 7] = [
    fix(-36_780.0, -10_293.0, MERRILL, 28.0, 0.0),
    fix(-37_050.0, -10_290.0, MERRILL, 26.0, 0.0),
    fix(-37_380.0, -10_286.0, MERRILL, 31.0, 0.0),
    fix(-38_750.0, -10_270.0, 160.0, 37.0, 280.0),
    fix(-38_740.0, -11_500.0, 260.0, 42.0, 280.0),
    fix(-35_100.0, -11_540.0, 274.0, 44.0, 280.0),
    fix(-35_110.0, -10_312.0, 150.0, 35.0, 280.0),
];
/// Up the Glenn Highway at 3,500 ft, round over Palmer and Wasilla, and back at 2,500.
const HIGHWAY: [Fix; 24] = [
    fix(-36_640.0, -10_294.0, MERRILL, 0.0, 0.0).waits(45.0),
    fix(-37_150.0, -10_288.0, MERRILL, 31.0, 0.0),
    fix(-39_600.0, -10_258.0, 230.0, 42.0, 600.0),
    fix(-39_570.0, -12_600.0, 330.0, 48.0, 600.0),
    fix(-33_600.0, -12_700.0, 450.0, 50.0, 900.0),
    fix(-30_700.0, -11_300.0, 560.0, 52.0, 900.0),
    fix(-27_700.0, -6_000.0, 800.0, 54.0, 900.0),
    fix(-22_600.0, -100.0, 1_067.0, 58.0, 900.0),
    fix(-18_100.0, 11_900.0, 1_067.0, 60.0, 900.0),
    fix(-7_300.0, 19_600.0, 1_067.0, 60.0, 900.0),
    fix(1_400.0, 29_000.0, 1_067.0, 60.0, 900.0),
    fix(6_000.0, 36_500.0, 1_067.0, 60.0, 900.0),
    fix(200.0, 38_500.0, 1_000.0, 60.0, 900.0),
    fix(-14_500.0, 30_500.0, 800.0, 60.0, 900.0),
    fix(-12_500.0, 19_600.0, 762.0, 60.0, 900.0),
    fix(-20_400.0, 11_800.0, 762.0, 60.0, 900.0),
    fix(-24_900.0, -500.0, 762.0, 60.0, 900.0),
    fix(-29_800.0, -7_500.0, 560.0, 54.0, 900.0),
    fix(-32_400.0, -10_340.0, 330.0, 44.0, 700.0),
    fix(-36_700.0, -10_294.0, MERRILL, 29.0, 0.0),
    fix(-37_180.0, -10_288.0, MERRILL, 9.0, 0.0),
    fix(-37_300.0, -10_287.0, MERRILL, 6.0, 20.0),
    fix(-37_310.0, -10_345.0, MERRILL, 6.0, 20.0),
    fix(-36_640.0, -10_352.0, MERRILL, 5.0, 20.0),
];
/// Left round to the west of runway 34 at Palmer, a thousand feet up.
const PALMER: f64 = 75.9;
const PALMER_CIRCUIT: [Fix; 7] = [
    fix(3_322.0, 31_150.0, PALMER, 28.0, 0.0),
    fix(3_321.0, 31_450.0, PALMER, 25.0, 0.0),
    fix(3_320.0, 31_820.0, PALMER, 31.0, 0.0),
    fix(3_313.0, 33_500.0, 215.0, 37.0, 280.0),
    fix(2_000.0, 33_500.0, 330.0, 42.0, 280.0),
    fix(2_000.0, 29_350.0, 380.0, 44.0, 280.0),
    fix(3_328.0, 29_350.0, 215.0, 35.0, 280.0),
];
/// A Cub going to look at the river, two hundred feet over it, up one side and down the other.
const KNIK: [Fix; 14] = [
    fix(7_000.0, 23_900.0, 75.0, 36.0, 300.0).over(),
    fix(10_300.0, 21_700.0, 65.0, 37.0, 300.0).over(),
    fix(15_500.0, 20_300.0, 60.0, 38.0, 400.0).over(),
    fix(20_300.0, 18_600.0, 55.0, 38.0, 400.0).over(),
    fix(24_500.0, 15_600.0, 60.0, 38.0, 400.0).over(),
    fix(28_300.0, 12_500.0, 70.0, 37.0, 300.0).over(),
    fix(30_800.0, 12_600.0, 90.0, 35.0, 260.0).over(),
    fix(30_300.0, 13_800.0, 90.0, 35.0, 260.0).over(),
    fix(27_800.0, 13_900.0, 65.0, 37.0, 300.0).over(),
    fix(24_800.0, 16_900.0, 60.0, 38.0, 400.0).over(),
    fix(20_600.0, 19_900.0, 60.0, 38.0, 400.0).over(),
    fix(15_500.0, 21_300.0, 60.0, 38.0, 400.0).over(),
    fix(10_600.0, 22_900.0, 70.0, 37.0, 300.0).over(),
    fix(7_600.0, 25_100.0, 90.0, 36.0, 300.0).over(),
];
/// And one that lands on a gravel bar, stops to look at it, and goes round to do it again.
const KNIK_BAR: [Fix; 8] = [
    fix(25_060.0, 14_800.0, 0.0, 21.0, 0.0).over(),
    fix(25_150.0, 14_800.0, 0.0, 2.0, 0.0).over().waits(75.0),
    fix(25_290.0, 14_800.0, 0.0, 22.0, 0.0).over(),
    fix(26_350.0, 14_800.0, 70.0, 30.0, 240.0).over(),
    fix(26_350.0, 16_000.0, 105.0, 33.0, 240.0).over(),
    fix(23_900.0, 16_000.0, 105.0, 33.0, 240.0).over(),
    fix(23_900.0, 14_800.0, 85.0, 27.0, 240.0).over(),
    fix(24_850.0, 14_800.0, 6.0, 23.0, 0.0).over(),
];
/// From the lodge up the river to the ice, twenty minutes there, and back.
const GLACIER: [Fix; 10] = [
    fix(20_501.0, 13_963.0, 0.0, 0.0, 0.0).over().waits(240.0),
    fix(20_640.0, 14_120.0, 25.0, 18.0, 60.0).over(),
    fix(22_300.0, 15_600.0, 110.0, 46.0, 500.0).over(),
    fix(28_600.0, 13_000.0, 130.0, 52.0, 700.0).over(),
    fix(34_500.0, 11_600.0, 150.0, 50.0, 700.0).over(),
    fix(41_700.0, 9_560.0, 25.0, 16.0, 0.0).over(),
    fix(42_000.0, 9_500.0, 0.0, 0.5, 0.0).over().waits(300.0),
    fix(40_500.0, 10_600.0, 90.0, 40.0, 400.0).over(),
    fix(29_000.0, 14_000.0, 140.0, 54.0, 700.0).over(),
    fix(21_300.0, 14_500.0, 60.0, 30.0, 300.0).over(),
];

/// A piece of an apron with aircraft standing on it in rows: two corners, which way they face, how far apart they stand
/// along a row and from one row to the next, how many of the places are taken, and by whom.
struct Lot {
    from: [f64; 2],
    to: [f64; 2],
    faces: f64,
    apart: [f64; 2],
    full: f64,
    of: &'static [Shape],
}

const LOTS: [Lot; 12] = [
    // Merrill: the big aprons to the south of the long runway, and the strip along the short one.
    Lot { from: [-37_590.0, -10_640.0], to: [-37_150.0, -10_790.0], faces: 0.0, apart: [15.0, 24.0], full: 0.62, of: &[Shape::Lightplane] },
    Lot { from: [-37_040.0, -10_520.0], to: [-36_520.0, -10_630.0], faces: 0.0, apart: [15.0, 24.0], full: 0.62, of: &[Shape::Lightplane] },
    Lot { from: [-37_690.0, -10_780.0], to: [-37_650.0, -11_080.0], faces: 90.0, apart: [15.0, 24.0], full: 0.5, of: &[Shape::Lightplane, Shape::Lightplane, Shape::Cub] },
    // Palmer.
    Lot { from: [3_080.0, 31_100.0], to: [3_130.0, 31_390.0], faces: 90.0, apart: [15.0, 24.0], full: 0.5, of: &[Shape::Lightplane, Shape::Lightplane, Shape::Cub] },
    Lot { from: [3_070.0, 31_960.0], to: [3_120.0, 32_280.0], faces: 90.0, apart: [15.0, 24.0], full: 0.4, of: &[Shape::Lightplane, Shape::Cub] },
    // Anchorage: freighters to the north and to the south, and what comes from the other towns.
    Lot { from: [-46_100.0, -12_250.0], to: [-46_000.0, -12_370.0], faces: 255.0, apart: [82.0, 95.0], full: 0.75, of: &[Shape::Jumbo, Shape::Widebody] },
    Lot { from: [-46_030.0, -12_670.0], to: [-45_930.0, -12_840.0], faces: 255.0, apart: [82.0, 95.0], full: 0.75, of: &[Shape::Jumbo, Shape::Widebody] },
    Lot { from: [-45_800.0, -13_010.0], to: [-45_790.0, -13_270.0], faces: 255.0, apart: [82.0, 95.0], full: 0.9, of: &[Shape::Widebody, Shape::Jumbo] },
    Lot { from: [-44_560.0, -15_850.0], to: [-44_460.0, -16_030.0], faces: 270.0, apart: [82.0, 95.0], full: 0.8, of: &[Shape::Jumbo, Shape::Widebody] },
    Lot { from: [-44_540.0, -15_066.0], to: [-44_080.0, -15_062.0], faces: 180.0, apart: [52.0, 95.0], full: 0.6, of: &[Shape::Airliner, Shape::Airliner, Shape::Commuter] },
    Lot { from: [-43_480.0, -15_066.0], to: [-43_370.0, -15_062.0], faces: 180.0, apart: [52.0, 95.0], full: 0.8, of: &[Shape::Airliner, Shape::Commuter] },
    // Beside the gravel strip at the lake.
    Lot { from: [-43_960.0, -13_560.0], to: [-43_880.0, -13_760.0], faces: 90.0, apart: [15.0, 24.0], full: 0.5, of: &[Shape::Lightplane, Shape::Cub] },
];

fn parked(land: &dyn Country, seed: u32) -> Vec<Body> {
    let mut out: Vec<Body> = Vec::new();
    for (n, lot) in LOTS.iter().enumerate() {
        let own = hash(n as i32, 41, seed);
        let faces = deg(lot.faces);
        // Side by side across the way they face.
        let sideways = (lot.faces / 90.0).round() as i64 % 2 == 0;
        let step = if sideways { lot.apart } else { [lot.apart[1], lot.apart[0]] };
        let parts = [0, 1].map(|k| ((lot.to[k] - lot.from[k]).abs() / step[k]).floor() as i32);
        for (i, j) in (0..=parts[1]).flat_map(|j| (0..=parts[0]).map(move |i| (i, j))) {
            let k = j * 64 + i;
            if pick(own, k, 1) > lot.full {
                continue;
            }
            let at = [(0, i), (1, j)].map(|(a, n)| lot.from[a] + (lot.to[a] - lot.from[a]).signum() * step[a] * f64::from(n));
            let shape = lot.of[(pick(own, k, 2) * lot.of.len() as f64) as usize % lot.of.len()];
            let turn = Quat::from_heading_pitch_bank(faces + 0.10 * (pick(own, k, 3) - 0.5), 0.0, 0.0);
            out.push(body(shape, paint(shape, pick(own, k, 4)), V3 { x: at[0], y: land.height(at[0], at[1]), z: at[1] }, turn, V3::ZERO, false, 0.0, 0.0));
        }
    }
    // Along the shores of the lake, nose out, wherever there is water in front and land behind.
    let wet = |e: f64, n: f64| land.cover(e, n).water > 0.6;
    let mut docks: Vec<[f64; 2]> = Vec::new();
    for k in 0..90 * 70 {
        let at = [-44_750.0 + 24.0 * f64::from(k % 90), -14_800.0 + 24.0 * f64::from(k / 90)];
        if !wet(at[0], at[1]) || pick(seed, k, 51) > 0.8 || docks.iter().any(|d| (d[0] - at[0]).abs().max((d[1] - at[1]).abs()) < 20.0) {
            continue;
        }
        let toward = |h: i32, far: f64| {
            let way = V3::from_heading(deg(45.0 * f64::from(h)), 0.0) * far;
            wet(at[0] + way.x, at[1] + way.z)
        };
        let Some(out_to) = (0..8).find(|h| toward(*h, 14.0) && toward(*h, 60.0) && !toward(*h + 4, 14.0)) else { continue };
        // Nobody ties up in the way of those who land.
        let along = [HOOD[1][0] - HOOD[0][0], HOOD[1][1] - HOOD[0][1]];
        let long = (along[0] * along[0] + along[1] * along[1]).sqrt();
        let off = ((at[0] - HOOD[0][0]) * along[1] - (at[1] - HOOD[0][1]) * along[0]) / long;
        if off.abs() < 45.0 {
            continue;
        }
        docks.push(at);
        let turn = Quat::from_heading_pitch_bank(deg(45.0 * f64::from(out_to)), 0.0, 0.0);
        out.push(body(Shape::FloatPlane, paint(Shape::FloatPlane, pick(seed, k, 52)), V3 { x: at[0], y: land.height(at[0], at[1]), z: at[1] }, turn, V3::ZERO, false, 0.0, 0.0));
    }
    out
}
