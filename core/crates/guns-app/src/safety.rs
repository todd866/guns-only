//! Automatic ground avoidance: it takes the jet at the last moment that a pull still clears the
//! ground, flies it just clear, and gives it back.
//!
//! Every tick it imagines the ways out, as hard as the jet can: roll upright and pull, and for somebody in a turn, pull as the wings
//! are, or go on round. While any of them clears the ground there is no need to act, however low the jet is. When none would for much
//! longer, it looks at what the pilot is doing. If that clears the ground as well, it is his: somebody turning hard up a valley, or already pulling, needs
//! nobody. Only when both are true is the jet taken, by the gentlest pull that does it, and it is his again as soon as his own
//! stick would do. In a fast dogfight dive it levels the flight path first unless he overrides it.
//! Over a wood the ground is the tops of the trees, so the margin is height above those.
//!
//! It can be too late for all of it, down a gorge with no way out or in a dive held too long. Then nothing helps.

use crate::land::Land;
use guns_core::math::{G0, atan2, cos, lerp, ramp, sin};
use guns_core::units::deg;
use guns_core::{DT, V3};
use guns_flight::{Jet, Power, Stick, corner_speed};

/// Least height above the ground the way out may pass before it has to be flown, metres, at the jet's middle.
const MARGIN: f64 = 7.0;
/// With the wheels down he means to be near it.
const WHEELS: f64 = 4.0;
/// What the pilot is doing clears the ground if it passes this far over it.
const OWN: f64 = 3.0;
/// Sooner by this, metres, with somebody new in it, or in the trainer, where the man behind has to see it and take hold.
pub const LEARNING: f64 = 6.0;
/// How steeply up a learner's is given back, degrees, and with how much of the speed it turns best at.
const BACK: (f64, f64) = (3.0, 0.5);
/// It gives the jet back once the way out would clear by this much more, whatever he is doing.
const RELIEF: f64 = 3.0;
/// A pull harder than this is somebody at work, G, and so is a roll until it has gone on for this long, seconds.
const BUSY: f64 = 2.5;
const ROLLED: f64 = 0.8;
/// The room he is left then, metres, and the doubt, seconds: less of both.
const NEARLY: (f64, f64) = (4.0, 0.10);
/// For so long after it has acted it is a little more careful, seconds, and each time that it has to act again meanwhile a little
/// more, up to so many times: that is nobody who is flying.
const WARY: f64 = 6.0;
const OFTEN: u8 = 5;
/// The pulls it may use, G: the first that clears is flown. The last moment is reckoned by the hardest.
const PULLS: [f64; 5] = [2.5, 3.5, 4.5, 5.5, 6.5];
const HARDEST: f64 = 7.5;
/// All the jet has, G, for when even that turns out not to be enough. It goes over by half a G as the pull comes on.
const ALL: f64 = 8.6;
/// In a fight it keeps hold for at least this long, seconds: it does not come and go.
const HOLDS: f64 = 0.6;
/// How fast it lets go of a pull that it turns out not to need, G a second.
const EASES: f64 = 2.0;
/// Room that a gentler pull has to have left, seconds of sinking for each G less.
const GENTLY: f64 = 0.10;
/// Steepness the way out is imagined to settle at. It is flown no steeper than the land asks.
const CLIMB: f64 = 35.0;
/// Least climb it hands the jet back in.
const AWAY: f64 = 1.0;
/// How far ahead the way out is imagined, and how much longer than it takes to reach its lowest he has to be clear for, seconds.
const SECONDS: f64 = 7.0;
/// A fast steep dive takes longer than that to come out of. It is looked at for so long after the path is level, and no further
/// ahead than this, seconds.
const AFTER: f64 = 3.5;
const FURTHEST: f64 = 13.0;
const LONGER: f64 = 0.8;
/// The instrument also tries starting the escape this much later.
/// Ten samples a second, independent of how often a picture is drawn.
const LOOK: f64 = 1.2;
const INTERVAL: u8 = 12;
/// In a fast dive, wait for seven clear samples before dropping the
/// caution. A key tapped repeatedly otherwise flashes it on and off.
const CLEAR: u8 = 7;
const DESCENT: f64 = 120.0;
const STEP: f64 = 0.1;
/// Bank inside which it pulls while it rolls upright, radians.
const UPRIGHT: f64 = 1.05;
/// It turns, or pulls with the wings as they are, for no longer than this, seconds, and then rolls upright. And how steep a turn, radians.
const LEANS: f64 = 2.5;
const STEEP: f64 = 1.36;
/// How the jet answers, seconds: nothing, then most of the way in one of these.
const DELAY: f64 = 0.14;
const LAG: f64 = 0.4;
const SLOW_LAG: f64 = 0.5;
/// Between these airspeeds the wing goes from giving less than was asked, and late, to giving it, m/s.
const SLOW: (f64, f64) = (95.0, 140.0);
/// How a pull builds, seconds.
const PULL_LAG: f64 = 0.25;
/// Fastest it rolls, radians a second, at the speed where the ailerons do all they can, m/s; slower, it is less.
/// How long a roll takes to begin or to turn round. And fastest a pull builds, g a second.
const ROLL: f64 = 3.6;
const ROLLS_BEST: f64 = 230.0;
const ROLL_LAG: f64 = 0.12;
const ONSET: f64 = 24.0;
/// A stick that is held over goes on rolling for a while, and nobody can tell how long. One of these will be about right, seconds.
const ROLLS_ON: [f64; 3] = [0.25, 0.6, 1.0];
/// How far round a building to keep, metres.
const WALL: f64 = 16.0;
/// How far out the imagined way may be, seconds: of closing with the land for this share of it, and of going down for the rest.
const DOUBT: f64 = 0.16;
const LAND: f64 = 0.6;
/// Faster than this there is more of it, m/s.
const BRISK: f64 = 240.0;
/// Fast, the air slows it in a pull even with the engines looked after: from this speed, m/s, by so much for each m/s over it, m/s2,
/// and by so much more for each G over six. The least that was measured at 1,500 and 3,500 m, from 2.5 to 7.5 G.
const DRAGS: (f64, f64, f64) = (245.0, 0.065, 1.3);

/// What the player has asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PullUp {
    /// At the last moment, and no sooner.
    #[default]
    Late,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Safety {
    /// Seconds it has been flying the jet.
    pub flying: Option<f64>,
    /// Estimated seconds left to begin the recovery.
    pub time_to_go: Option<f64>,
    check_in: u8,
    clear_samples: u8,
    /// Sooner than the last moment, for somebody who is only learning: metres more.
    pub sooner: f64,
    /// How long he has been rolling, seconds.
    rolled: f64,
    /// Seconds for which it goes on being careful, after it has had to act.
    wary: f64,
    /// How often it has had to act again while it was.
    again: u8,
    /// Which way out it has taken.
    how: How,
    pull: f64,
    /// Engaged in a fast dive. One tick of matching stick while the
    /// wings roll upright must not release the jet into the same dive.
    deep: bool,
    /// The climb that clears the land ahead, radians.
    climb: f64,
}

/// The ways out. Each pulls, with the wings somewhere else.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum How {
    #[default]
    Upright,
    /// As the wings are.
    Leaning,
    /// On round the way he turns already: the only way up a valley. 1 to the right.
    Round(f64),
}

/// What is done with the jet from now on.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// This way and this hard, and for so many seconds more before it rolls upright.
    Out(How, f64, f64),
    /// The stick as the pilot has it: how fast it rolls, radians a second, for how much longer, and the pull.
    His(f64, f64, f64),
}

/// The least height over the land that a way passes, and how long it takes to get there.
#[derive(Clone, Copy, Debug)]
struct Pass {
    least: f64,
    when: f64,
}

impl Safety {
    /// Decide whether to fly this tick. `his` is the stick as the pilot has it, and `held_off` is him insisting.
    pub fn watch(&mut self, jet: &Jet, his: &Stick, land: &dyn Land, held_off: bool, dogfight: bool) {
        if held_off || is_far_up(jet, land) {
            self.silence();
            self.deep = false;
            self.flying = None;
            return;
        }
        let margin = if jet.gear.down { WHEELS } else { MARGIN } + self.sooner + if self.wary > 0.0 { RELIEF * (1.0 + f64::from(self.again)) } else { 0.0 };
        let left = LEANS - self.flying.unwrap_or(0.0);
        self.wary = (self.wary - DT).max(0.0);
        if self.wary == 0.0 && self.flying.is_none() {
            self.again = 0;
        }
        // Somebody who pulls hard, or has just begun to roll, is at it already, and is given all there is. The rest is for
        // whoever has stopped flying.
        let (rolls, pulls) = meant(jet, his);
        self.rolled = if rolls.abs() > 0.8 { self.rolled + DT } else { 0.0 };
        let busy = self.sooner == 0.0 && self.wary == 0.0 && (pulls > BUSY || self.rolled > 0.0 && self.rolled < ROLLED);
        let (room, doubt) = if busy { (NEARLY.0, NEARLY.1) } else { (margin, DOUBT) };
        let ahead = ahead(jet);
        let hardest = |how| imagine(jet, land, Way::Out(how, HARDEST, left), ahead, DOUBT);
        let Some(since) = self.flying else {
            let deep = dogfight && jet.vel.y < -DESCENT && jet.vel.length() > BRISK;
            let mut best = Pass { least: f64::MIN, when: 0.0 };
            for how in ways_out(jet, his) {
                let pass = imagine(jet, land, Way::Out(how, HARDEST, left), ahead, doubt);
                if pass.least >= room {
                    if dogfight {
                        if self.check_in == 0 {
                            // In a fast dive a pull that only just clears by itself does not end a warning: he may let go of the key.
                            let left = self.warning(jet, his, land, pass, room, doubt)
                                .filter(|(_, own)| !own || deep && self.time_to_go.is_some()).map(|(left, _)| left);
                            self.indicate(left, deep);
                        } else {
                            self.count_down();
                        }
                    } else {
                        self.silence();
                    }
                    return;
                }
                if pass.least > best.least {
                    best = pass;
                }
            }
            // The way out has to be long over by the time he would get there.
            if !self.clears(jet, land, his, best.when + LONGER, if self.wary > 0.0 { margin } else { OWN + self.sooner }) {
                self.silence();
                self.flying = Some(0.0);
                // The dogfight permits sustained high speed pulls and reversals.
                // Keep the existing handback in free flight and the circuit.
                self.deep = deep;
                self.again = if self.wary > 0.0 { (self.again + 1).min(OFTEN) } else { 0 };
                self.choose(jet, land, ways_out(jet, his), margin);
            } else if deep && self.time_to_go.is_some() {
                // Only the pilot's own stronger pull still clears. Keep
                // the warning until there is room for a normal recovery.
                self.time_to_go = Some(0.0);
                self.clear_samples = 0;
                self.check_in = 0;
            } else {
                self.silence();
            }
            return;
        };
        let begun = hardest(self.how);
        // Pulling as hard as it would himself, he has it. In a fight only if there is room for that: otherwise it would be taken again at once.
        let more = (!dogfight || begun.least > margin + RELIEF) && pulls >= self.pull.min(jet.pull_available()) - 0.1 && rolls.abs() < 0.4 && (self.how != How::Upright || jet.lift_bank().abs() < 0.5);
        self.climb = self.lift(jet, land);
        let over = jet.vel.elevation() > self.climb - deg(1.0) && begun.least > margin + RELIEF;
        // Once he has had to be helped, his own stick has to do rather more than just clear.
        // Somebody new is given it back climbing, and with speed to do something with.
        let ready = (!dogfight || since > HOLDS) && (self.sooner == 0.0 || jet.vel.elevation() > deg(BACK.0) && jet.cas() > BACK.1 * corner_speed(jet));
        if ready && (!self.deep || jet.vel.y >= 0.0)
            && (more || over || self.clears(jet, land, his, begun.when + 2.0 * LONGER, margin + RELIEF))
        {
            self.deep = false;
            (self.flying, self.wary) = (None, WARY);
            return;
        }
        self.flying = Some(since + DT);
        let had = self.pull;
        // One that has been begun is gone on with, while it is any good.
        if begun.least > 0.0 { self.choose(jet, land, std::iter::once(self.how), margin) } else { self.choose(jet, land, ways_out(jet, his), margin) }
        // What it has is let go of slowly: a pull that comes and goes is no pull at all.
        self.pull = self.pull.max(had - EASES * DT);
    }

    fn silence(&mut self) {
        self.time_to_go = None;
        self.check_in = 0;
        self.clear_samples = 0;
    }

    fn count_down(&mut self) {
        self.time_to_go = self.time_to_go.map(|left| (left - DT).max(0.0));
        self.check_in -= 1;
    }

    fn indicate(&mut self, left: Option<f64>, deep: bool) {
        self.check_in = INTERVAL;
        if deep && left.is_none() && self.time_to_go.is_some() {
            self.clear_samples += 1;
            if self.clear_samples < CLEAR {
                self.count_down();
                return;
            }
        }
        self.clear_samples = 0;
        self.time_to_go = left;
        self.check_in -= 1;
    }

    // A clear route now can close before the pilot reacts. Fly his
    // stick first, then try the same escapes. A safe turn up a valley
    // takes precedence even if none of the rehearsed escapes works.
    // With the seconds left goes whether his own stick would clear.
    fn warning(&self, jet: &Jet, stick: &Stick, land: &dyn Land, now: Pass, room: f64, doubt: f64) -> Option<(f64, bool)> {
        let (roll, g) = meant(jet, stick);
        let pilot = Way::His(roll, if self.rolled > 2.0 * ROLLED { LOOK } else { ROLLS_ON[1] }, g);
        let mut best = Pass { least: f64::MIN, when: 0.0 };
        for how in ways_out(jet, stick) {
            let escape = Way::Out(how, HARDEST, LEANS + LOOK);
            let later = trajectory(jet, land, escape, ahead(jet) + LOOK, doubt, Some(pilot));
            if later.least >= room { return None; }
            if later.least > best.least { best = later; }
        }
        let own = if self.wary > 0.0 { room } else { OWN + self.sooner };
        // Interpolate the lost clearance. The instant of least height
        // comes later and cannot tell us when to start pulling.
        let left = LOOK * (now.least - room) / (now.least - best.least);
        Some((left, self.clears(jet, land, stick, best.when + LONGER, own)))
    }

    /// What he is doing keeps him this far off the ground for so many seconds.
    fn clears(&self, jet: &Jet, land: &dyn Land, stick: &Stick, until: f64, by: f64) -> bool {
        let (roll, g) = meant(jet, stick);
        let on = if roll.abs() < 0.3 {
            &ROLLS_ON[..1]
        } else if self.rolled > 2.0 * ROLLED {
            // He goes round and round, and will.
            &[f64::MAX]
        } else {
            &ROLLS_ON[..]
        };
        on.iter().any(|on| imagine(jet, land, Way::His(roll, *on, g), until, 0.0).least > by)
    }

    /// The climb to settle at.
    fn lift(&self, jet: &Jet, land: &dyn Land) -> f64 {
        climb_needed(jet, land).max(if self.sooner > 0.0 { deg(BACK.0 + 2.0) } else { 0.0 })
    }

    /// The gentlest that clears; or if nothing does, whatever comes nearest to it.
    fn choose(&mut self, jet: &Jet, land: &dyn Land, ways: impl Iterator<Item = How> + Clone, margin: f64) {
        self.climb = self.lift(jet, land);
        let left = LEANS - self.flying.unwrap_or(0.0);
        let (mut best, seconds) = (f64::MIN, ahead(jet));
        for g in PULLS.into_iter().chain([HARDEST, ALL]) {
            for how in ways.clone() {
                let least = imagine(jet, land, Way::Out(how, g, left), seconds, DOUBT).least;
                if least > best {
                    (best, self.how, self.pull) = (least, how, g);
                }
                // A gentle pull takes longer, and more can come of a small mistake.
                if least >= margin - 1.0 + GENTLY * (HARDEST - g).max(0.0) * (-jet.vel.y).max(0.0) {
                    return;
                }
            }
        }
    }

    /// The way out itself.
    pub fn stick(&self, jet: &Jet) -> Stick {
        // On the way to a runway it does not leave him with twice the speed he can land at.
        let power = Power::Speed(if jet.gear.down { 1.25 * jet.approach_speed() } else { corner_speed(jet) });
        if self.how != How::Upright && self.flying.is_some_and(|t| t < LEANS) {
            let bank = if let How::Round(side) = self.how { side * STEEP } else { jet.lift_bank() };
            return Stick { roll: roll_to(jet, bank), g: Some(self.pull), power, ..Default::default() };
        }
        let short = self.climb - jet.vel.elevation();
        let pull = if jet.lift_bank().abs() > UPRIGHT {
            // Until the canopy points up, a pull only makes things worse.
            0.7
        } else {
            // As the climb comes it eases off.
            (1.0 + short / deg(1.0)).clamp(0.7, self.pull)
        };
        Stick { roll: roll_to(jet, 0.0), g: Some(pull), power, ..Default::default() }
    }
}

/// Nothing within reach comes near: do not spend time on it. A dive needs a radius to pull out and the time to roll upright first.
fn is_far_up(jet: &Jet, land: &dyn Land) -> bool {
    let speed = jet.vel.length();
    let above = jet.pos.y - land.ceiling(jet.pos.x, jet.pos.z, speed * ahead(jet) * 1.3);
    above > speed * speed / (2.0 * G0) + 5.0 * speed
}

/// How far ahead to imagine the way out, seconds: until it is well past level.
fn ahead(jet: &Jet) -> f64 {
    let turns = G0 * (HARDEST - 0.7) / jet.vel.length().max(1.0);
    let rolls = jet.lift_bank().abs() / fastest(jet).max(0.5);
    ((-jet.vel.elevation()).max(0.0) / turns + rolls + AFTER).clamp(SECONDS, FURTHEST)
}

/// The ways there are. Only somebody who is turning, or beginning to, has turning on as one of them.
fn ways_out(jet: &Jet, stick: &Stick) -> impl Iterator<Item = How> + Clone {
    let bank = jet.lift_bank();
    let side = if stick.roll.abs() > 0.3 { stick.roll } else { bank };
    let turns = stick.roll.abs() > 0.3 || bank.abs() > 0.5;
    // On its back the jet pulls itself into the ground.
    let turns = turns && bank.abs() < STEEP + 0.3;
    [How::Upright, How::Leaning, How::Round(1f64.copysign(side))].into_iter().take(if turns { 3 } else { 1 })
}

/// What the stick means, before the jet has done it: how fast to roll, radians a second, and how hard to pull.
fn meant(jet: &Jet, stick: &Stick) -> (f64, f64) {
    let most = jet.pull_available();
    let level = if stick.hold_level { 1.0 / cos(jet.lift_bank()).max(0.74) } else { 1.0 };
    let g = match stick.g {
        Some(g) => g.min(most),
        None if stick.pitch >= 0.0 => level + (most - level) * stick.pitch,
        None => level + (level + 1.0) * stick.pitch,
    };
    (stick.roll.clamp(-1.0, 1.0) * fastest(jet), g)
}

fn fastest(jet: &Jet) -> f64 {
    ROLL * (jet.cas() / ROLLS_BEST).min(1.0)
}

/// The least climb that carries the jet over everything in the next few seconds.
fn climb_needed(jet: &Jet, land: &dyn Land) -> f64 {
    let mut steepest = deg(AWAY);
    let speed = jet.vel.flat().length();
    for i in 1..=60 {
        let ahead = jet.vel.flat() * (i as f64 * STEP);
        let (east, north) = (jet.pos.x + ahead.x, jet.pos.z + ahead.z);
        let over = |top: f64, least: f64| atan2(top + MARGIN + 2.0 * RELIEF - jet.pos.y, speed * (i as f64 * STEP).max(least));
        // A hill comes up slowly, and what stands on it does not.
        steepest = steepest.max(over(land.height(east, north), 1.0)).max(over(land.roof(east, north, WALL), 0.3));
    }
    steepest.min(deg(CLIMB))
}

/// Aileron that rolls to a bank about the flight path and stops there.
pub fn roll_to(jet: &Jet, bank: f64) -> f64 {
    let error = guns_core::math::wrap_pi(bank - jet.lift_bank());
    (1.5 * error - 0.25 * jet.rates.x).clamp(-1.0, 1.0)
}

/// Fly this in the mind, for so many seconds.
fn imagine(jet: &Jet, land: &dyn Land, way: Way, seconds: f64, doubt: f64) -> Pass {
    trajectory(jet, land, way, seconds, doubt, None)
}

fn trajectory(jet: &Jet, land: &dyn Land, way: Way, seconds: f64, doubt: f64, first: Option<Way>) -> Pass {
    let speed = jet.vel.length();
    let (mut pos, mut vel, mut up) = (jet.pos, jet.vel, jet.lift_up);
    // The wings and the pull start from what they are doing now, and take a moment to do as they are told.
    let (mut bank, mut pull) = (jet.lift_bank(), jet.lift_g);
    let (mut rate, fastest) = (jet.rates.x, fastest(jet));
    let lag = if jet.cas() < 130.0 { SLOW_LAG } else { LAG };
    // What a pull gives falls with the square of the speed. Count on most of it, and slowly flown on less, and later.
    let quick = ramp(jet.cas(), SLOW.0, SLOW.1);
    let pull_lag = lerp(0.5, PULL_LAG, quick);
    let pull_per_speed = lerp(0.78, 0.97, quick) * jet.pull_available() / (speed * speed).max(1.0);
    let mut before = pos.y - land.height(pos.x, pos.z);
    let mut out = Pass { least: before.min(pos.y - land.roof(pos.x, pos.z, WALL)), when: 0.0 };
    // The faster, the further out it can be.
    let doubt = doubt * (1.5 * (speed / BRISK).max(1.0) - 0.5);
    let (mut closing, mut sinking) = (0.0f64, 0.0f64);
    let mut t = 0.0;
    while t < seconds {
        let way = if t <= LOOK + DELAY { first.unwrap_or(way) } else { way };
        // Finely while it takes hold, which decides everything close to the ground.
        let step = if t < 1.5 { 0.5 * STEP } else { STEP };
        let v = vel.length().max(1.0);
        let along = vel * (1.0 / v);
        up = up.reject(along).unit_or(up);
        // Whatever roll there is goes on until the ailerons are over.
        let upright = matches!(way, Way::Out(how, _, left) if how == How::Upright || t > left);
        let wish = match way {
            _ if t <= DELAY => rate,
            Way::His(roll, on, _) => if t < on { roll } else { 0.0 },
            _ if upright => (-bank / lag).clamp(-fastest, fastest),
            Way::Out(How::Round(side), ..) => ((side * STEEP - bank) / lag).clamp(-fastest, fastest),
            Way::Out(..) => 0.0,
        };
        rate += (wish - rate) * (step / ROLL_LAG).min(1.0);
        bank += rate * step;
        if t > DELAY {
            let most = pull_per_speed * v * v;
            let wanted = match way {
                Way::His(.., g) => g.min(most),
                Way::Out(_, g, _) if !upright => g.min(most),
                Way::Out(..) if bank.abs() > UPRIGHT => 0.7,
                Way::Out(_, g, _) if along.y < sin(deg(CLIMB)) => g.min(most),
                _ => (1.0 - along.y * along.y).sqrt(),
            };
            pull += ((wanted - pull) * step / pull_lag).clamp(-ONSET * step, ONSET * step);
        }
        let lift = (up * cos(bank) + up.cross(along) * sin(bank)) * (G0 * pull);
        // The engines hold the speed in a climb; a dive adds to it.
        let gravity = if along.y > 0.0 { V3::UP.reject(along) } else { V3::UP };
        vel += (lift - gravity * G0) * step;
        if let Way::Out(..) = way && t > DELAY {
            let slows = DRAGS.1 * (v - DRAGS.0).max(0.0) + if v > DRAGS.0 { DRAGS.2 * (pull - 6.0).max(0.0) } else { 0.0 };
            vel -= along * (slows * step);
        }
        pos += vel * step;
        t += step;
        // The faster the land comes up, the more a moment's error costs. Flying level just above it,
        // however low, costs nothing.
        let above = pos.y - land.height(pos.x, pos.z);
        closing = closing.max((before - above) / step);
        sinking = sinking.max(-vel.y);
        before = above;
        // A wall comes up all at once and says nothing about how fast the ground does.
        let over = pos.y - land.roof(pos.x, pos.z, WALL);
        let least = (above - doubt * (LAND * closing + (1.0 - LAND) * sinking)).min(over);
        if least < out.least {
            out = Pass { least, when: t };
        }
        if least < -30.0 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flight::{Flight, Intent};
    use crate::land::Plain;
    use guns_core::{Quat, Rng, v3};
    use guns_flight::Handling;

    #[test]
    fn escape_warning_depends_on_the_path_and_releases_with_the_paddle() {
        let path = V3::from_heading(0.0, -deg(45.0));
        let mut jet = Flight::begin(Handling::Corrected, v3(0.0, 2_000.0, 0.0), path, 300.0).jet;
        let stick = Stick { g: Some(1.0), ..Default::default() };
        let mut guard = Safety::default();
        let mut warned = false;
        // Sample the same descent at successively lower heights. The
        // preview may never alter the point at which the jet is taken.
        let mut silent = Safety::default();
        for metres in (10..=2_000).rev().step_by(2) {
            jet.pos.y = f64::from(metres);
            guard.watch(&jet, &stick, &Plain, false, true);
            silent.watch(&jet, &stick, &Plain, false, false);
            assert_eq!(guard.flying, silent.flying);
            assert_eq!(silent.time_to_go, None);
            if guard.flying.is_some() { break; }
            if let Some(left) = guard.time_to_go {
                assert!((0.0..=LOOK).contains(&left));
                if !warned {
                    let mut held = guard;
                    held.watch(&jet, &stick, &Plain, true, true);
                    assert_eq!(held.time_to_go, None);
                    assert_eq!(held.flying, None);
                }
                warned = true;
            }
        }
        assert!(warned && guard.flying.is_some());
        assert_eq!(guard.time_to_go, None);
        // A harder pull for one tick cannot end a steep recovery.
        guard.watch(&jet, &Stick { g: Some(9.0), ..stick }, &Plain, false, true);
        assert!(guard.flying.is_some());
        guard.watch(&jet, &stick, &Plain, true, true);
        assert_eq!(guard.flying, None);
        assert_eq!(guard.time_to_go, None);
        // At the same speed, a low level pass over a clear plain is safe.
        let level = Flight::begin(Handling::Corrected, v3(0.0, 65.0, 0.0), V3::FORWARD, 300.0);
        guard.watch(&level.jet, &stick, &Plain, false, true);
        assert_eq!(guard.time_to_go, None);
        assert_eq!(guard.flying, None);
    }

    /// What is imagined is what the jet does. If it were not, all the rest would have to begin sooner.
    #[test]
    fn the_jet_does_what_is_imagined() {
        let mut worst = [0.0f64; 2];
        for law in [Handling::Corrected, Handling::Original] {
            for (seed, g) in (0..60).flat_map(|s| [6.5, 7.5].map(|g| (s, g))) {
                let mut random = Rng::stream(seed, "imagined", 0);
                let mut f = Flight::new(law);
                let along = V3::from_heading(0.4, -deg(random.range(3.0, 50.0)));
                let speed = random.range(150.0, 350.0);
                let bank = random.range(-1.8, 1.8);
                (f.jet.vel, f.jet.velocity_in_air) = (along * speed, along * speed);
                (f.jet.att, f.jet.lift_up) = (Quat::look(along, V3::UP) * Quat::from_heading_pitch_bank(0.0, 0.0, bank), V3::UP.reject(along).unit());
                f.jet.pos = v3(0.0, 5_000.0, 0.0);
                f.pull_up = PullUp::Off;
                // As if he had been flying like that.
                (0..60).for_each(|_| f.step(&Intent::Stick(Stick { g: Some(1.0), roll: roll_to(&f.jet, bank), ..Default::default() }), &Plain));
                let guess = imagine(&f.jet, &Plain, Way::Out(How::Upright, g, 0.0), SECONDS, DOUBT);
                let sink = -f.jet.vel.y;
                let mut s = Safety { flying: Some(0.0), pull: g, climb: deg(CLIMB), ..Default::default() };
                let mut least = f64::MAX;
                for _ in 0..120 * 8 {
                    s.flying = s.flying.map(|t| t + DT);
                    f.step(&Intent::Stick(s.stick(&f.jet)), &Plain);
                    least = least.min(f.jet.pos.y);
                }
                let off = (least - (guess.least + DOUBT * sink)) / sink;
                worst = [worst[0].min(off), worst[1].max(off)];
                if false { println!("{law:?} {g} G, {:.0} m/s, {:.0} down, bank {:.0}: {off:.2} s off", speed, guns_core::units::to_deg(-along.elevation()), guns_core::units::to_deg(bank)); }
            }
        }
        println!("off by {worst:?} seconds of sinking");
        assert!(worst[0] > -DOUBT, "{worst:?}");
    }
}
