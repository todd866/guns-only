//! The F-22's gun: rounds that fly, where they go if fired now, and what they strike.
//!
//! Nothing here asks what time it is. Everything is moved on by whole ticks of [`DT`], and the same aircraft and the same
//! triggers give the same rounds. Every number is the old game's own; facts.md in docs/game says where each came from and how
//! sure it is.

use guns_core::math::{G0, Quat, V3, atan2, cos, sin, sq, v3};
use guns_core::units::deg;
use guns_core::DT;

/// The M61A2 as the game has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    /// Metres a second, besides the speed of the aircraft that fires it.
    pub speed: f64,
    /// Rounds a second.
    pub rate: f64,
    /// A round is followed for this long, seconds.
    pub life: f64,
    pub rounds: u32,
}

/// The F-22's own.
pub const M61: Gun = Gun { speed: 1_030.0, rate: 100.0, life: 2.0, rounds: 480 };

/// Rounds leave from this far ahead of the middle of the aircraft, metres.
pub const MUZZLE: f64 = 4.0;

/// A round is a strike if it passes this near the middle of the other aircraft, metres: the fighter's silhouette, and the spread
/// of the gun and of whoever aims it. Ours on him first, then his on us.
pub const SPREAD: [f64; 2] = [14.0, 7.0];
/// His from behind, where there is no crossing speed to speak of: how near it counts from, from no further than this, and when he
/// is no more than this far round from straight behind. Metres and degrees.
pub const TAIL: (f64, f64, f64) = (12.0, 650.0, 30.0);

/// The sight counts on rounds out to here, and draws the funnel from this near, metres.
pub const FAR: f64 = 900.0;
pub const NEAR: f64 = 150.0;
/// A round of his that passes this near the player without striking is heard, metres.
pub const PAST: f64 = 30.0;

/// Time is counted in this many parts to a tick, so that the gun's rhythm never drifts: 600 makes a second 72,000.
const PARTS: i64 = 600;
const SECOND: f64 = PARTS as f64 / DT;

/// One gun's trigger: what is left of it, and when the next round leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trigger {
    pub left: u32,
    held: bool,
    /// In parts of a tick from the start of the tick that comes. Less than nothing is overdue.
    due: i64,
}

impl Trigger {
    pub fn full(gun: Gun) -> Trigger {
        Trigger { left: gun.rounds, held: false, due: 0 }
    }
    /// Held down, or let go. A press fires at once, and a held trigger keeps its rhythm.
    pub fn pull(&mut self, held: bool) {
        if held && !self.held {
            self.due = 0;
        }
        self.held = held;
    }
}

/// One round in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub id: u32,
    /// The player's, and not the other one's.
    pub mine: bool,
    pub pos: V3,
    pub vel: V3,
    /// Seconds since it left.
    pub age: f64,
    /// It counts as a strike from this far, fixed when it left.
    pub reach: f64,
}

/// One trajectory for both the moving rounds and the pilot's sight.
fn travel(pos: V3, vel: V3, seconds: f64) -> V3 {
    pos + vel * seconds - V3 { y: 0.5 * G0 * seconds * seconds, ..V3::ZERO }
}

/// Unassisted round at intercept time, translated back using the target's mean velocity.
/// A pilot who centres this on the current target needs no additional lead.
fn impact(pos: V3, vel: V3, nose: V3, his: V3, seconds: f64, gun: Gun) -> V3 {
    travel(pos + nose * MUZZLE, vel + nose * gun.speed, seconds) - his * seconds
}

/// Every round in the air.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sky {
    pub all: Vec<Round>,
    next: u32,
}

/// One aircraft as the guns see it over one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shooter {
    /// At the start of the tick.
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    /// Where it is at the end less where it was, and how it stands at the end.
    pub went: V3,
    pub stands: Quat,
    /// Still flying, so that it fires and can be struck.
    pub flying: bool,
}

impl Shooter {
    pub fn new(pos: V3, vel: V3, att: Quat, flying: bool) -> Shooter {
        Shooter { pos, vel, att, went: V3::ZERO, stands: att, flying }
    }
}

/// A round striking an aircraft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The player's round.
    pub mine: bool,
    /// Where, in the world.
    pub at: V3,
    /// The nearest its way comes to the middle of the aircraft it struck, metres, where on the way that is, and which way it was
    /// going: both from the middle of the aircraft.
    pub wide: f64,
    pub nearest: V3,
    pub way: V3,
    /// The aircraft, at the end of the tick.
    pub att: Quat,
}

/// What one tick did, for the smoke, the sound and the damage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Struck {
    /// In the order they struck.
    pub hits: Vec<Hit>,
    /// Nearest point of each passing round, relative to the moving player.
    pub past: Vec<V3>,
    /// Rounds that reached the ground, and whether they were the player's.
    pub ground: Vec<(V3, bool)>,
    /// Rounds that left a gun: the player's, and from where.
    pub left: Vec<(bool, V3)>,
}

/// A spread for whoever's round it is: his is wider from close behind, where there is nothing to lead.
fn spread(mine: bool, jets: &[Shooter; 2]) -> f64 {
    if mine {
        return SPREAD[0];
    }
    let to = jets[0].pos - jets[1].pos;
    let far = to.length();
    let behind = far <= TAIL.1 && jets[0].att.forward().dot(to / far.max(1.0)) > cos(deg(TAIL.2));
    if behind { TAIL.0 } else { SPREAD[1] }
}

/// Where something moving from `from` by `by` first comes within `reach` of the middle: how far along, 0..1. Nothing if it never does.
fn enters(from: V3, by: V3, reach: f64) -> Option<f64> {
    let c = from.length_sq() - sq(reach);
    if c <= 0.0 {
        return Some(0.0);
    }
    let a = by.length_sq();
    if a < 1e-18 {
        return None;
    }
    let b = 2.0 * from.dot(by);
    let under = b * b - 4.0 * a * c;
    if under < 0.0 {
        return None;
    }
    let root = under.sqrt();
    let entry = (-b - root) / (2.0 * a);
    // It is already on its way out, or would not get there in this piece.
    if -b + root < 0.0 || entry > 1.0 {
        return None;
    }
    Some(entry.max(0.0))
}

impl Sky {
    pub fn clear(&mut self) {
        self.all.clear();
    }

    /// One tick. The player's aircraft is the first of `jets`, and `hold` says whether each trigger is down. A round leaves a
    /// gun where the aircraft is at that moment of the tick, and goes on with the aircraft's speed and the gun's. Each piece of
    /// the tick is swept, so that no round passes through an aircraft between two steps.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, guns: &mut [Trigger; 2], hold: [bool; 2], jets: &[Shooter; 2], gun: Gun, help: Option<(V3, f64)>, ground: &dyn Fn(V3) -> f64, out: &mut Struck) {
        let every = (SECOND / gun.rate).round() as i64;
        let mut leaving: Vec<(i64, usize)> = Vec::new();
        for (who, g) in guns.iter_mut().enumerate() {
            g.pull(hold[who]);
            if jets[who].flying && g.held {
                while g.due < PARTS && g.left > 0 {
                    leaving.push((g.due.max(0), who));
                    g.left -= 1;
                    g.due += every;
                }
            }
        }
        leaving.sort_unstable();
        let mut now = 0;
        for (at, who) in leaving {
            self.advance(now, at, jets, ground, gun, out);
            now = at;
            let jet = &jets[who];
            let nose = jet.att.forward();
            let pos = jet.pos + jet.went * (at as f64 / PARTS as f64) + nose * MUZZLE;
            let gone = jet.vel + nose * gun.speed;
            // The player's rounds are bent a little towards where they would meet him: see `Help`. It is the way they go through
            // the air that is turned, and they keep the gun's speed and the aircraft's own.
            let gone = match help.filter(|_| who == 0) {
                Some((way, share)) => jet.vel + bent(nose, way, share) * gun.speed,
                None => gone,
            };
            self.all.push(Round { id: self.next, mine: who == 0, pos, vel: gone, age: 0.0, reach: spread(who == 0, jets) });
            self.next += 1;
            out.left.push((who == 0, pos));
        }
        self.advance(now, PARTS, jets, ground, gun, out);
        for g in guns {
            g.due -= PARTS;
        }
    }

    /// Every round over one piece of a tick, from part `from` to part `to`.
    fn advance(&mut self, from: i64, to: i64, jets: &[Shooter; 2], ground: &dyn Fn(V3) -> f64, gun: Gun, out: &mut Struck) {
        let dt = (to - from) as f64 / SECOND;
        if dt <= 0.0 {
            return;
        }
        // Where each aircraft is at a moment of the tick. It is taken to go straight across the tick.
        let at = |who: usize, part: i64| jets[who].pos + jets[who].went * (part as f64 / PARTS as f64);
        self.all.retain_mut(|r| {
            let next = travel(r.pos, r.vel, dt);
            // His rounds strike the player's, and the player's his.
            let him = usize::from(r.mine);
            if jets[him].flying {
                let start = r.pos - at(him, from);
                let by = next - at(him, to) - start;
                if let Some(f) = enters(start, by, r.reach) {
                    // It is taken to go straight over the tick, so its nearest approach can be said at once.
                    let along = by.unit_or(V3::ZERO);
                    let nearest = start - along * start.dot(along);
                    out.hits.push(Hit { mine: r.mine, at: r.pos + (next - r.pos) * f, wide: nearest.length(), nearest, way: along, att: jets[him].stands });
                    return false;
                }
                if !r.mine {
                    // Sound it once, on the piece where it stops closing.
                    // The end belongs to this piece and the start to the last.
                    let closing = -start.dot(by);
                    if closing > 0.0 && closing <= by.length_sq() {
                        let nearest = start + by * (closing / by.length_sq());
                        if nearest.length_sq() < sq(PAST) { out.past.push(nearest); }
                    }
                }
            }
            let age = r.age + dt;
            if age >= gun.life || next.y < ground(next) {
                out.ground.push((next, r.mine));
                return false;
            }
            (r.pos, r.vel, r.age) = (next, r.vel - V3 { y: G0 * dt, ..V3::ZERO }, age);
            true
        });
    }
}

/// Motion at the last flight step. Hold the measured acceleration only for the round's time of flight.
#[derive(Clone, Copy)]
pub(super) struct Track {
    pub pos: V3,
    pub vel: V3,
    pub accel: V3,
}

impl Track {
    fn straight(pos: V3, vel: V3) -> Track {
        Track { pos, vel, accel: V3::ZERO }
    }

    fn lead(self, muzzle: V3, vel: V3, gun: Gun) -> Option<(V3, f64)> {
        let to = self.pos - muzzle;
        let through = self.vel - vel;
        let path = |t: f64| to + through * t + self.accel * (0.5 * t * t) + V3 { y: 0.5 * G0 * t * t, ..V3::ZERO };
        let short = |t: f64| path(t).length_sq() - sq(gun.speed * t);
        // The first moment the round's way is as long as his.
        const STEPS: i32 = 64;
        let (mut lo, mut found) = (0.0, None);
        for i in 1..=STEPS {
            let hi = gun.life * f64::from(i) / f64::from(STEPS);
            if short(hi) <= 0.0 {
                found = Some(hi);
                break;
            }
            lo = hi;
        }
        let t = found.map(|mut hi| {
            (0..40).for_each(|_| {
                let mid = 0.5 * (lo + hi);
                if short(mid) > 0.0 { lo = mid } else { hi = mid }
            });
            0.5 * (lo + hi)
        });
        t.map(|t| (path(t).unit(), t))
    }

    fn sight(self, pos: V3, vel: V3, nose: V3, gun: Gun) -> Option<(V3, f64)> {
        // Twice over is enough for a gun that is near it; a third makes it so for one that is far off.
        let way = (0..3).try_fold(nose, |way, _| Some(self.lead(pos + way * MUZZLE, vel, gun)?.0))?;
        self.lead(pos + way * MUZZLE, vel, gun)
    }

    pub(super) fn aim(self, pos: V3, vel: V3, nose: V3, reach: f64, gun: Gun) -> Aim {
        let far = (self.pos - pos).length();
        let point = self.sight(pos, vel, nose, gun);
        let off = point.map_or(f64::MAX, |(way, _)| nose.angle_to(way));
        let mark = point.map(|(_, t)| impact(pos, vel, nose, self.vel + self.accel * (0.5 * t), t, gun));
        Aim { far, point, mark, off, seen: off <= deg(GLASS), shoot: off <= atan2(reach, far.max(1.0)) }
    }
}

/// Lead a straight track from the muzzle. Nothing if the round cannot reach it in time.
pub fn lead(muzzle: V3, vel: V3, him: V3, his: V3, gun: Gun) -> Option<(V3, f64)> {
    Track::straight(him, his).lead(muzzle, vel, gun)
}

/// Lead a straight track allowing for the muzzle moving as the gun comes on.
pub fn sight(pos: V3, vel: V3, nose: V3, him: V3, his: V3, gun: Gun) -> Option<(V3, f64)> {
    Track::straight(him, his).sight(pos, vel, nose, gun)
}

/// How much of the sky the sight is drawn over, each way from the nose, degrees.
pub const GLASS: f64 = 28.0;

/// What the sight knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    /// Metres to him.
    pub far: f64,
    /// Where the gun has to point, and how long a round takes.
    pub point: Option<(V3, f64)>,
    /// Centre of the unassisted circle in the world, from the same target motion as the firing cue.
    pub(super) mark: Option<V3>,
    /// How far round the gun line is from that, radians.
    pub off: f64,
    /// It is on the glass, so the sight can be on him.
    pub seen: bool,
    /// A burst now strikes him, if he goes on as he is.
    pub shoot: bool,
}

impl Aim {
    /// The range used to recommend a shot. A well aimed round can still hit farther out.
    pub fn in_range(self) -> bool { self.far <= FAR }

    pub fn ready(self) -> bool { self.shoot && self.in_range() }
}

/// The sight's answer for a gun on an aircraft at `pos`, going at `vel`, pointing `nose`, against something at `him` going at `his`.
/// `reach` is what a round counts from.
pub fn aim(pos: V3, vel: V3, nose: V3, him: V3, his: V3, reach: f64, gun: Gun) -> Aim {
    Track::straight(him, his).aim(pos, vel, nose, reach, gun)
}

/// Out to here the sight says a burst strikes when the gun line is anywhere inside the cone of the help: the error that is
/// left is less than a fighter, and he has not the time to get out of the way of a round. Beyond it the sight says so only when
/// the gun line itself is on him. The old game's own range for the gun. Metres.
pub const HELP_FAR: f64 = 900.0;

/// The sight's answer with the help the player's aim is given: a burst now strikes if the rounds as they leave will be on him.
pub fn aimed(at: Aim, help: Help) -> Aim {
    let bent = at.point.is_some_and(|(way, _)| help.for_now(at.off, way).is_some());
    Aim { shoot: at.shoot || bent && at.far <= HELP_FAR, ..at }
}

/// A way turned from `way` towards `towards` by so much of the angle between them: 1 is all of it.
fn bent(way: V3, towards: V3, share: f64) -> V3 {
    let between = way.angle_to(towards);
    if between < 1e-9 {
        return way;
    }
    let axis = way.cross(towards).unit_or(V3::UP);
    Quat::from_axis_angle(axis, between * share.clamp(0.0, 1.0)).rotate(way).unit()
}

/// The help the player's aim is given, on each kind of device. The jet is never steered: with the gun line this near (`close`,
/// degrees) to where the rounds would meet him, each is turned that much of the way towards it as it leaves (`bend`, a share of
/// what is left), so that what is left of the error is small. A remote has the most, as it has the least to aim with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Help {
    pub close: f64,
    pub bend: f64,
}

impl Help {
    pub const NONE: Help = Help { close: 0.0, bend: 0.0 };

    /// For whatever is in the player's hands.
    pub fn on(device: guns_core::Device) -> Help {
        match device {
            guns_core::Device::Remote | guns_core::Device::Touch => Help { close: 3.0, bend: 0.92 },
            _ => Help { close: 2.5, bend: 0.9 },
        }
    }

    /// Whether a round that leaves now is bent, with the gun line `off` from where the rounds would meet him: the way to bend
    /// it towards, and how much of what is left of the error is taken, 0..1.
    pub fn for_now(&self, off: f64, way: V3) -> Option<(V3, f64)> {
        (self.close > 0.0 && off < deg(self.close)).then_some((way, self.bend))
    }
}

/// One gun and the rounds it has in the air: the player's, wherever the jet is. Nobody fires it but the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Guns {
    pub sky: Sky,
    pub gun: Trigger,
    /// Rounds that have left it, and how many of them struck.
    pub shots: u32,
    pub hits: u32,
}

impl Default for Guns {
    /// Full, with nothing in the air.
    fn default() -> Guns {
        Guns { sky: Sky::default(), gun: Trigger::full(M61), shots: 0, hits: 0 }
    }
}

impl Guns {
    /// Full, with nothing in the air.
    pub fn full() -> Guns {
        Guns::default()
    }
}

/// How fast an aircraft is turning, as one vector in the world: about it, by its length in radians a second.
pub fn turn(att: Quat, rates: V3) -> V3 {
    att.rotate(v3(-rates.y, rates.z, -rates.x))
}

/// Where a round is now that left `age` seconds ago, from an aircraft that has turned steadily as it is turning: from where the
/// aircraft is now. On a straight path the rounds lie along the gun line and fall; in a turn they curve away behind the nose.
pub fn locus(vel: V3, nose: V3, turn: V3, gun: Gun, age: f64) -> V3 {
    let speed = turn.length();
    let (fired, gone, flown) = if speed > 1e-9 {
        let axis = turn / speed;
        let back = Quat::from_axis_angle(axis, -speed * age);
        let axial = axis * axis.dot(vel);
        let planar = vel - axial;
        (back.rotate(nose), back.rotate(vel), planar * (sin(speed * age) / speed) + axis.cross(planar) * ((cos(speed * age) - 1.0) / speed) + axial * age)
    } else {
        (nose, vel, vel * age)
    };
    fired * MUZZLE - flown + (gone + fired * gun.speed) * age - V3 { y: 0.5 * G0 * age * age, ..V3::ZERO }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::units::to_deg;
    use guns_flight::{Atmosphere, Handling, Jet, Pilot, Start, Stick, f22};

    const STILL: fn(V3) -> f64 = |_| f64::MIN;
    fn level(way: V3) -> Quat {
        Quat::look(way, V3::UP)
    }

    /// Straight on at `speed`, and a trigger for each.
    fn pair(mine: (V3, V3, f64), his: (V3, V3, f64)) -> ([Shooter; 2], [Trigger; 2]) {
        let one = |(pos, vel, speed)| Shooter::new(pos, vel * speed, level(vel), true);
        ([one(mine), one(his)], [Trigger::full(M61), Trigger::full(M61)])
    }

    #[test]
    fn the_turn_is_how_the_attitude_moves() {
        for stick in [Stick { roll: 1.0, ..Default::default() }, Stick { g: Some(4.0), ..Default::default() }, Stick { yaw: 1.0, ..Default::default() }] {
            let mut jet = Jet::new(Start { pos: V3::ZERO, vel: V3::FORWARD * 200.0, bank: 0.0, mass: f22::FIGHTING_KG, lever: 0.8 }, V3::ZERO, Atmosphere::Temperate, Handling::Corrected);
            let mut pilot = Pilot::default();
            // Let it settle into the turn, so that one tick is like the next.
            for _ in 0..360 {
                jet.step(&pilot.command(&stick, &jet), |_| V3::ZERO);
            }
            let was = jet.att;
            jet.step(&pilot.command(&stick, &jet), |_| V3::ZERO);
            let turn = turn(was, jet.rates);
            assert!(turn.length() > 0.05, "{:?}: it is not turning", jet.rates);
            let turned = Quat::from_axis_angle(turn.unit(), turn.length() * DT) * was;
            let miss = |att: Quat| (att.forward() - jet.att.forward()).length() + (att.up() - jet.att.up()).length();
            assert!(miss(turned) < 0.1 * turn.length() * DT, "{:?}: {} for {turn:?}", jet.rates, to_deg(miss(turned)));
            // And not the other way, nor by the axes as they are named.
            let back = Quat::from_axis_angle(turn.unit(), -turn.length() * DT) * was;
            let plain = Quat::from_axis_angle(was.rotate(jet.rates).unit(), jet.rates.length() * DT) * was;
            assert!(miss(turned) < 0.2 * miss(back) && miss(turned) < 0.2 * miss(plain), "{:?}", jet.rates);
        }
    }

    #[test]
    fn a_close_pass_belongs_to_one_piece_of_one_tick() {
        // The player crosses the round's path. The nearest point falls
        // exactly on a piece boundary, while several pieces lie in range.
        let mut jets = [Shooter::default(); 2];
        jets[0].flying = true;
        jets[0].went = V3::FORWARD * 2.0;
        for (side, mine, passes, hits) in [
            (-12.0, false, 1, 0), (29.0, false, 1, 0), (31.0, false, 0, 0),
            (2.0, false, 0, 1), (-12.0, true, 0, 0),
        ] {
            let mut sky = Sky::default();
            let pos = v3(side, 0.0, -4.0);
            let vel = v3(0.0, G0 * DT * 0.25, 10.0 / DT);
            sky.all.push(Round { id: 0, mine, pos, vel, age: 0.0, reach: SPREAD[1] });
            let mut out = Struck::default();
            for (from, to) in [(0, PARTS / 2), (PARTS / 2, PARTS)] {
                sky.advance(from, to, &jets, &STILL, M61, &mut out);
            }
            assert_eq!((out.past.len(), out.hits.len()), (passes, hits));
            if passes > 0 { assert!((out.past[0] - V3::RIGHT * side).length() < 1e-9); }
        }
    }

    #[test]
    fn a_round_flies_as_the_old_game_s_did() {
        let (jets, mut guns) = pair((V3::ZERO, V3::FORWARD, 200.0), (V3::FORWARD * 9_000.0, V3::FORWARD, 0.0));
        let mut sky = Sky::default();
        let mut out = Struck::default();
        sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
        assert_eq!(sky.all.len(), 1);
        let round = sky.all[0];
        // From four metres ahead, with the aircraft's own speed and the gun's.
        assert!((out.left[0].1 - V3::FORWARD * MUZZLE).length() < 1e-9 && (round.vel + V3::UP * (G0 * DT) - V3::FORWARD * 1_230.0).length() < 1e-9, "{round:?}");
        // A second on, the tick it left counted: as far as its own speed and the aircraft's carry it, and fallen half of gravity's.
        for _ in 0..119 {
            sky.tick(&mut guns, [false, false], &jets, M61, None, &STILL, &mut out);
        }
        assert!((sky.all[0].pos.z - 1_234.0).abs() < 1e-3 && (sky.all[0].pos.y + 0.5 * G0).abs() < 1e-6, "{:?}", sky.all[0]);
        for _ in 0..200 {
            sky.tick(&mut guns, [false, false], &jets, M61, None, &STILL, &mut out);
        }
        assert!(sky.all.is_empty(), "a round counts for two seconds");
    }

    #[test]
    fn the_gun_fires_a_hundred_rounds_a_second_and_then_is_empty() {
        let (jets, mut guns) = pair((V3::ZERO, V3::FORWARD, 200.0), (V3::FORWARD * 9_000.0, -V3::FORWARD, 200.0));
        let mut sky = Sky::default();
        let mut out = Struck::default();
        let mut left = 0;
        for i in 0..240 {
            sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
            left += out.left.len();
            out.left.clear();
            if i == 119 {
                assert_eq!(left, 100, "a hundred in a second");
            }
        }
        assert_eq!((left, guns[0].left), (200, 280));
        // The whole magazine is 4.8 seconds of it, and then nothing leaves.
        (0..400).for_each(|_| sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out));
        assert_eq!((guns[0].left, out.left.len()), (0, 280));
    }

    #[test]
    fn none_passes_through_an_aircraft_between_two_steps() {
        // Still in the air, 300 m along the rounds' way: each step carries a round 8.6 m.
        let (jets, mut guns) = pair((V3::ZERO, V3::FORWARD, 0.0), (V3::FORWARD * 300.0, V3::FORWARD, 0.0));
        let mut sky = Sky::default();
        let mut out = Struck::default();
        let ticks = (0..60).find(|_| {
            sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
            !out.hits.is_empty()
        }).unwrap();
        // It is struck where the round comes within reach, and not a step later.
        assert!((out.hits[0].at.z - 286.0).abs() < 0.01 && ticks > 20, "{:?} {ticks}", out.hits[0]);
        // And one that crosses in front, faster than any step could see.
        // It reaches that line in 0.287 seconds; he crosses it at 1,200 metres a second, and is there as it comes.
        let (mut jets, mut guns) = pair((V3::ZERO, V3::FORWARD, 0.0), (V3::RIGHT * -344.85 + V3::FORWARD * 300.0, V3::RIGHT, 1_200.0));
        let (mut sky, mut out) = (Sky::default(), Struck::default());
        let far = (0..80).find_map(|_| {
            jets[1] = Shooter { went: V3::RIGHT * 10.0, stands: level(V3::RIGHT), ..jets[1] };
            jets[1].pos += jets[1].went;
            sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
            out.hits.first().map(|h| (h.at - V3::FORWARD * 300.0).length())
        });
        assert!(far.is_some_and(|far| far < 14.0), "the round met him crossing: {far:?}");
    }

    #[test]
    fn what_the_sight_shows_is_struck() {
        let (mut struck, mut most) = (0, 0.0f64);
        for (him, his) in [
            (V3::FORWARD * 600.0, V3::FORWARD * 200.0),
            (V3::FORWARD * 400.0 + V3::UP * 50.0, V3::FORWARD * 200.0 + V3::UP * 20.0),
            (V3::FORWARD * 500.0 + V3::RIGHT * 300.0, V3::RIGHT * 150.0),
            (V3::FORWARD * 900.0, -V3::FORWARD * 200.0),
            (V3::FORWARD * 800.0 + V3::UP * -200.0, V3::FORWARD * 250.0 + V3::RIGHT * 60.0 + V3::UP * 30.0),
        ] {
            let vel = V3::FORWARD * 200.0;
            // The sight, with the gun line nowhere near him yet.
            let before = aim(V3::ZERO, vel, level(vel).forward(), him, his, SPREAD[0], M61);
            let Some(way) = before.point.map(|(way, _)| way) else { panic!("nothing to show") };
            let sight = aim(V3::ZERO, vel, way, him, his, SPREAD[0], M61);
            assert!(sight.shoot && sight.seen && sight.off < 1e-4, "{:?}", to_deg(sight.off));
            let mark = impact(V3::ZERO, vel, way, his, sight.point.unwrap().1, M61);
            assert!((mark - him).length() < 0.1, "the moving circle misses by {} m", (mark - him).length());
            // Point the gun where it says, fire one round, and let both go straight.
            let mut sky = Sky::default();
            // The gun is pointed where it says; the aircraft goes on as it was.
            let going = |pos: V3, vel: V3, att: Quat| Shooter { went: vel * DT, ..Shooter::new(pos, vel, att, true) };
            let (mut jets, mut guns) = ([going(V3::ZERO, vel, Quat::look(way, V3::UP)), going(him, his, level(his))], [Trigger::full(M61), Trigger::full(M61)]);
            let mut out = Struck::default();
            let went = std::array::from_fn::<V3, 2, _>(|k| jets[k].vel * DT);
            sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
            let left = out.left.len();
            let at = (0..400).find(|_| {
                for (jet, went) in jets.iter_mut().zip(went) {
                    jet.pos += went;
                }
                sky.tick(&mut guns, [false, false], &jets, M61, None, &STILL, &mut out);
                !out.hits.is_empty()
            });
            assert_eq!(left, 1, "one round left");
            let hit = at.map(|_| out.hits[0]);
            assert!(hit.is_some(), "{him:?} {his:?}: the sight said {:.2} s and {:?} m off, from {:?} round", before.point.unwrap().1, to_deg(before.off), to_deg(sight.off));
            most = most.max(hit.unwrap().wide);
            struck += 1;
        }
        assert_eq!(struck, 5);
        // It is the strike the sight promises: the round's way passes within a hand's width of him, from wherever the gun line was.
        assert!(most < 0.1, "{most}");
    }

    #[test]
    fn the_circle_leads_a_hard_turn_in_either_direction() {
        let vel = V3::FORWARD * 200.0;
        let him = V3::FORWARD * 860.0;
        for side in [V3::RIGHT, -V3::RIGHT, V3::UP] {
            // A circular path, independent of the sight's estimate. 200 m/s around a 600 m radius.
            let at = |t: f64| him + (side * (1.0 - cos(t / 3.0)) + V3::FORWARD * sin(t / 3.0)) * 600.0;
            let fire = |way| {
                let mut sky = Sky::default();
                let mut out = Struck::default();
                let mut guns = [Trigger::full(M61); 2];
                let mine = Shooter::new(V3::ZERO, vel, level(way), true);
                for tick in 0..120 {
                    let t = f64::from(tick) * DT;
                    let mut other = Shooter::new(at(t), vel, level(vel), true);
                    other.went = at(t + DT) - at(t);
                    sky.tick(&mut guns, [tick == 0, false], &[mine, other], M61, None, &STILL, &mut out);
                    if let Some(hit) = out.hits.first() { return Some(hit.wide); }
                }
                None
            };
            let straight = sight(V3::ZERO, vel, V3::FORWARD, him, vel, M61).unwrap().0;
            let track = Track { pos: him, vel, accel: side * (200.0 / 3.0) };
            let before = track.aim(V3::ZERO, vel, straight, SPREAD[0], M61);
            assert!(!before.ready() && fire(straight).is_none());
            let way = before.point.unwrap().0;
            let on = track.aim(V3::ZERO, vel, way, SPREAD[0], M61);
            assert!(on.ready() && (on.mark.unwrap() - him).length() < 0.1);
            assert!(fire(way).is_some_and(|wide| wide < 3.0), "{side:?}");
        }
    }

    /// An aircraft going round a steady turn: where it is, which way, and where its nose points, `t` seconds from the start.
    fn turning(t: f64) -> (V3, V3) {
        const W: f64 = 0.25;
        const V: f64 = 200.0;
        let (s, c) = sin_cos(W * t);
        (v3(V * s / W, 0.0, V * c / W), v3(V * c, 0.0, -V * s))
    }
    fn sin_cos(x: f64) -> (f64, f64) {
        (sin(x), cos(x))
    }

    #[test]
    fn the_funnel_is_where_the_rounds_are() {
        const W: f64 = 0.25;
        let turn = V3::UP * W;
        let (here, vel) = turning(0.0);
        let mut worst = 0.0f64;
        for age in [0.1, 0.3, 0.5, 0.8] {
            let (then, went) = turning(-age);
            let nose = went.unit();
            let round = then + nose * MUZZLE + (went + nose * M61.speed) * age - V3 { y: 0.5 * G0 * age * age, ..V3::ZERO };
            let shown = here + locus(vel, vel.unit(), turn, M61, age);
            worst = worst.max((round - shown).length());
        }
        assert!(worst < 0.01, "{worst}");
    }

    #[test]
    fn the_funnel_holds_what_turns_with_it() {
        const W: f64 = 0.25;
        let turn = V3::UP * W;
        let (_, vel) = turning(0.0);
        // Him, with his wings filling the funnel 500 m along it.
        let age = 500.0 / (M61.speed + 200.0);
        let beside = locus(vel, vel.unit(), turn, M61, age);
        let (mut sky, mut out) = (Sky::default(), Struck::default());
        let mut guns = [Trigger::full(M61), Trigger::full(M61)];
        for k in 0..360 {
            let (from, went) = turning(f64::from(k) * DT);
            let (to, going) = turning(f64::from(k + 1) * DT);
            let turned = Quat::from_axis_angle(V3::UP, W * f64::from(k) * DT);
            let him = from + turned.rotate(beside);
            let his = went + turn.cross(turned.rotate(beside));
            let next = to + Quat::from_axis_angle(V3::UP, W * DT).rotate(turned.rotate(beside));
            let jets = [
                Shooter { pos: from, vel: went, att: Quat::look(went, V3::UP), went: to - from, stands: Quat::look(going, V3::UP), flying: true },
                Shooter { pos: him, vel: his, att: Quat::look(went, V3::UP), went: next - him, stands: Quat::look(going, V3::UP), flying: true },
            ];
            sky.tick(&mut guns, [true, false], &jets, M61, None, &STILL, &mut out);
        }
        // The first rounds take 0.4 seconds to get there, and after that the stream does not miss.
        assert!(out.hits.len() >= 200, "{} in the funnel", out.hits.len());
    }

    #[test]
    fn nothing_is_shown_beyond_a_round_s_reach_and_his_is_wider_from_behind() {
        let (vel, his) = (V3::FORWARD * 200.0, V3::FORWARD * 200.0);
        assert!(lead(V3::FORWARD * MUZZLE, vel, V3::FORWARD * 400.0, his, M61).is_some());
        assert!(lead(V3::FORWARD * MUZZLE, vel, V3::FORWARD * 2_600.0, his, M61).is_none());
        // Behind the gun there is a way to meet him, but it is not on the glass, and nothing would strike.
        let behind = aim(V3::ZERO, vel, V3::FORWARD, -V3::FORWARD * 500.0, his, SPREAD[0], M61);
        assert!(behind.point.is_some() && !behind.seen && !behind.shoot);
        assert!(aim(V3::ZERO, vel, V3::FORWARD, V3::FORWARD * 400.0 + V3::RIGHT * 150.0, his, SPREAD[0], M61).seen);
        let behind = [Shooter::new(V3::FORWARD * 400.0, vel, level(vel), true), Shooter::new(V3::ZERO, vel, level(vel), true)];
        assert_eq!((spread(true, &behind), spread(false, &behind)), (14.0, TAIL.0));
        let crossing = [Shooter::new(V3::RIGHT * 400.0, V3::FORWARD * 200.0, level(V3::FORWARD), true), Shooter::new(V3::ZERO, vel, level(vel), true)];
        assert_eq!(spread(false, &crossing), SPREAD[1]);
    }

    /// The gun line two degrees off where the rounds would meet him, which is nothing to see at 800 m. With the help the
    /// sight says a burst now strikes, and a round does; without it it says nothing, and a round misses.
    #[test]
    fn what_the_helped_sight_says_is_struck() {
        let help = Help::on(guns_core::Device::Pad);
        let (him, his) = (V3::FORWARD * 800.0, V3::FORWARD * 250.0);
        let vel = V3::FORWARD * 350.0;
        // Straight on him the sight says so with no help at all.
        let straight = aim(V3::ZERO, vel, V3::FORWARD, him, his, SPREAD[0], M61);
        assert!(straight.shoot && to_deg(straight.off) < 0.3, "{} off", to_deg(straight.off));
        let going = |pos: V3, vel: V3, att: Quat| Shooter { went: vel * DT, ..Shooter::new(pos, vel, att, true) };
        // Each way round the lead point: across, up, and both.
        for (across, up) in [(2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0), (1.4, 1.4), (-1.4, -1.4)] {
            let att = Quat::from_axis_angle(V3::UP, deg(across)) * Quat::from_axis_angle(V3::RIGHT, -deg(up));
            let plain = aim(V3::ZERO, vel, att.forward(), him, his, SPREAD[0], M61);
            let shown = aimed(plain, help);
            assert!(!plain.shoot && shown.shoot && shown.off > deg(1.5) && shown.off < deg(2.6), "{across} {up}: {} off", to_deg(shown.off));
            let mut struck = [false; 2];
            for (k, bend) in [help.for_now(shown.off, V3::FORWARD), None].into_iter().enumerate() {
                let (mut jets, mut guns) = ([going(V3::ZERO, vel, att), going(him, his, level(V3::FORWARD))], [Trigger::full(M61), Trigger::full(M61)]);
                let (mut sky, mut out) = (Sky::default(), Struck::default());
                sky.tick(&mut guns, [true, false], &jets, M61, bend, &STILL, &mut out);
                assert_eq!(out.left.len(), 1, "one round");
                // A second and a half is as long as a round is over the ground.
                for _ in 0..180 {
                    for (jet, went) in jets.iter_mut().zip([vel * DT, his * DT]) {
                        jet.pos += went;
                    }
                    sky.tick(&mut guns, [false, false], &jets, M61, None, &STILL, &mut out);
                }
                struck[k] = !out.hits.is_empty();
            }
            assert_eq!(struck, [true, false], "{across} {up}: with the help, then without");
        }
        // Further than the help's range the sight says nothing for the same two degrees: a round takes too long to get there.
        let off_two = Quat::from_axis_angle(V3::UP, deg(2.0));
        let far = aimed(aim(V3::ZERO, vel, off_two.forward(), him * 2.0, his, SPREAD[0], M61), help);
        assert!(!far.shoot && far.off > deg(1.5), "{} m off", to_deg(far.off));
    }

    #[test]
    fn a_close_sight_is_helped_and_a_far_one_is_left_alone() {
        let help = Help::on(guns_core::Device::Remote);
        // The gun line two degrees off where the rounds would meet him: each round is turned most of that way, and what is
        // left, a third of a kilometre out, is a metre. On a pad or with keys, which can aim finer, a little less of it.
        let way = (V3::FORWARD + V3::RIGHT * guns_core::math::tan(deg(2.0))).unit();
        let (towards, share) = help.for_now(way.angle_to(V3::FORWARD), way).unwrap();
        let straight = V3::FORWARD * M61.speed;
        let gone = bent(straight, towards, share);
        let left = gone.angle_to(towards);
        assert!((deg(2.0) * share - gone.angle_to(straight)).abs() < deg(0.01) && (deg(2.0) * (1.0 - share) - left).abs() < deg(0.01), "{} then {}", to_deg(gone.angle_to(straight)), to_deg(left));
        assert!((guns_core::math::tan(left) * 350.0 - 1.0).abs() < 0.1, "{} m left", guns_core::math::tan(left) * 350.0);
        let finer = Help::on(guns_core::Device::Pad);
        assert!(finer.close < help.close && finer.bend < help.bend && finer.for_now(deg(help.close), way).is_none());
        // Further off than `close`, nothing happens; and with no help at all, nothing anywhere.
        assert!(help.for_now(deg(help.close), way).is_none());
        assert!(Help::NONE.for_now(deg(0.1), way).is_none());
        // All of it is the way it is turned towards, and what is opposite comes out opposite.
        assert!((bent(straight, way, 1.0) - way).length() < 1e-9 && (bent(straight, -straight, 1.0) + straight.unit()).length() < 1e-9);
    }

    /// What a tick costs with every round there can be in the air. Printed, and bounded well inside a tick's share of a picture.
    #[test]
    fn every_round_in_the_air_costs_little() {
        let (jets, _) = pair((V3::ZERO, V3::FORWARD, 200.0), (V3::FORWARD * 9_000.0, -V3::FORWARD, 200.0));
        let (mut most, mut best, mut whole) = (0, f64::MAX, Vec::new());
        for _ in 0..12 {
            let mut guns = [Trigger::full(M61), Trigger::full(M61)];
            let mut sky = Sky::default();
            let mut out = Struck::default();
            let start = std::time::Instant::now();
            for _ in 0..236 {
                sky.tick(&mut guns, [true, true], &jets, M61, None, &STILL, &mut out);
            }
            // The most there can be, tick after tick.
            let full = start.elapsed();
            let again = std::time::Instant::now();
            for _ in 0..3 {
                most = most.max(sky.all.len());
                whole.push(sky.all.len());
                sky.tick(&mut guns, [true, true], &jets, M61, None, &STILL, &mut out);
            }
            best = best.min(again.elapsed().as_secs_f64() / 3.0);
            let _ = full;
        }
        println!("{} rounds in the air: {:.1} us for the guns and the rounds in one tick", most, best * 1e6);
        assert!(most >= 396, "{most}: {whole:?}");
        assert!(best < 0.001, "{:.1} us", best * 1e6);
    }
}
