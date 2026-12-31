//! Players who are not there. They press the same buttons as anybody else, on any device, a little late,
//! and are how it is known that a mission can be flown and what its medals should ask for.

use crate::app::App;
use crate::dogfight::gun::{self, M61};
use crate::dogfight::Fight;
use crate::hands::Hands;
use crate::menu::Page;
use crate::mission::ride::{Part, Ride};
use crate::mission::{Closed, Duel, Flypast, Lead, Low, Push, Stage, Trail, figure};
use crate::teach::by_hand;
use crate::mission::rejoin;
use crate::mission::duel::Hint;
use crate::pair::{self, Pair};
use guns_core::math::{G0, atan2, cos, sin, wrap_pi};
use guns_core::units::{KT, deg, to_deg};
use guns_core::frame::Leg;
use guns_core::{Device, DeviceInput, Frame, JetFrame, JetKind, Quat, V3, button, key, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// Has just sat down: high, wide and late, and does one thing at a time.
    First,
    /// Has done it a few times.
    Regular,
    /// Knows what makes a photograph.
    Expert,
    /// Expert, and everything goes right.
    Perfect,
}

struct Habits {
    /// How long after something is asked it is done, seconds.
    late: f64,
    /// Metres above the camera to fly at, and how far off to pass it.
    above: f64,
    aside: f64,
    pull: f64,
    /// Does things nobody asked for because they look good.
    keen: bool,
    /// How far off course before it is put right, degrees.
    sloppy: f64,
    /// How far his aim wanders in a dogfight, degrees.
    wander: f64,
    /// How far round from his nose somebody is still in his picture in a dogfight, degrees. The newest sees no further than the
    /// screen in front of him; an old hand looks over his shoulder as well; nobody sees behind his own tail.
    picture: f64,
}

impl Skill {
    pub const ALL: [Skill; 4] = [Skill::First, Skill::Regular, Skill::Expert, Skill::Perfect];

    fn habits(self) -> Habits {
        match self {
            Skill::First => Habits { late: 0.9, above: 45.0, aside: 520.0, pull: 0.0, keen: false, sloppy: 5.0, wander: 2.2, picture: 60.0 },
            Skill::Regular => Habits { late: 0.45, above: -10.0, aside: 420.0, pull: 0.25, keen: false, sloppy: 2.5, wander: 0.9, picture: 110.0 },
            Skill::Expert => Habits { late: 0.2, above: -35.0, aside: 340.0, pull: 0.5, keen: true, sloppy: 1.2, wander: 0.25, picture: 160.0 },
            Skill::Perfect => Habits { late: 0.05, above: -42.0, aside: 300.0, pull: 0.6, keen: true, sloppy: 0.6, wander: 0.0, picture: 180.0 },
        }
    }
}

/// The way down the valley to the photographer, east and north.
const ROUTE: [[f64; 2]; 10] = [
    [-43_787.0, -17_965.0],
    [-43_251.0, -18_232.0],
    [-42_784.0, -18_607.0],
    [-42_274.0, -18_920.0],
    [-41_752.0, -19_214.0],
    [-41_242.0, -19_527.0],
    [-40_698.0, -19_780.0],
    [-40_242.0, -20_164.0],
    [-39_922.0, -20_671.0],
    [-39_622.0, -21_191.0],
];
/// The way it goes on after the last of them.
const ONWARD: f64 = 150.0;
/// In a dogfight he looks at the other one this often, seconds.
const LOOKING: f64 = 0.15;
/// Faster than this in a hard turn a good pilot takes power off.
const RUNS_AWAY: f64 = 470.0 * KT;

/// A scripted pilot can only hold or release a key. Compare the requested
/// stick travel with the travel already delivered, in full-stick seconds.
/// A small margin keeps a correction together instead of chattering.
#[derive(Clone, Copy, Default)]
struct Tap {
    progress: f64,
    remaining: f64,
    down: bool,
}

impl Tap {
    fn press(&mut self, amount: f64, dt: f64, travel: f64) -> bool {
        if amount * self.progress < 0.0 { *self = Self::default(); }
        self.remaining = if amount == 0.0 { 0.0 } else { self.remaining + amount * dt };
        let direction = amount.signum();
        let margin = if self.down { -0.008 } else { 0.008 };
        self.down = amount != 0.0 && self.remaining * direction > margin;
        // Measure the same travel on release as the keyboard. There is
        // no input during the gap, even if some travel remains.
        let key = if self.down { direction } else { 0.0 };
        let delivered = Hands::key_travel(&mut self.progress, key, dt, travel);
        let delivered = if travel == Hands::ROLL_TRAVEL { Hands::fine_roll(delivered) } else { delivered };
        self.remaining -= key * delivered * dt;
        self.down
    }
}

/// How long an old hand goes on easing a pull once his sight has begun to come back, seconds, and how far back he has the stick then.
const EASES: (f64, f32) = (1.0, 0.5);

pub struct Player {
    taps: [Tap; 2],
    device: Device,
    skill: Skill,
    time: f64,
    thumb: [f64; 2],
    viewed: f64,
    /// Seconds left of easing a pull, so as not to faint.
    eases: f64,
    was: u32,
    /// Seconds since what is being asked for was asked.
    asked: f64,
    /// Has turned away from where he is going.
    leaving: bool,
    /// Metres above the ground to keep on a low route, in place of what this skill would.
    pub height: Option<f64>,
    /// Has fallen for the biggest flag at the fair.
    pub other_tent: bool,
    /// Flies a manoeuvre with this one thing wrong: `slow`, `weak`, `hard`, `leaning` or `stops`. Behind a leader
    /// into cloud, `early` turns when he says he is turning, `fast` does that and hurries, and `silent` says nothing.
    pub wrong: &'static str,
    /// Whoever leads has said aloud that he is too fast, and he goes to pass behind.
    pub told: bool,
    /// Has asked for easy flying, which has to be set in the app as well.
    pub easy: bool,
    /// Speed he likes, m/s: what he had when he began.
    likes: Option<f64>,
    /// Metres left to his place beside a leader at the last look, and where that was.
    left_was: (f64, V3),
    /// Stick he has learnt to hold beside somebody: across, and back.
    trim: [f64; 2],
    /// Speed at his last look at it, and when; and what he is doing about it.
    looked: (f64, f64),
    power: f64,
    /// Height he was at, metres.
    began: Option<f64>,
    /// Where somebody was, at each of the last few looks.
    seen: std::collections::VecDeque<V3>,
    glanced: f64,
    /// The burners are lit, on the picture he has just seen.
    lit: bool,
    /// A remote's two buttons are the lever, and not a speed.
    by_hand: bool,
    /// He keeps his thumb on it.
    presses_on: bool,
    /// Seconds since his thumb last came down on one of them.
    since: f64,
    /// In a dogfight: where the other one was and how he was going when he last saw him, and when.
    watched: Option<(V3, V3, f64)>,
    /// Visible samples still inside this pilot's reaction time.
    pending: std::collections::VecDeque<(V3, V3, f64)>,
    /// Seconds the sight has been on him.
    squeezing: f64,
    /// Where his nose was going on the last picture, and when.
    going: Option<(V3, f64)>,
    /// Another player of the same kind: his aim in a dogfight wanders another way.
    seed: f64,
}

impl Player {
    pub fn new(device: Device, skill: Skill) -> Player {
        Player { taps: [Tap::default(); 2], device, skill, time: 0.0, thumb: [0.0; 2], viewed: 0.0, eases: 0.0, was: 0, asked: 0.0, leaving: false, height: None, other_tent: false, wrong: "", told: false, easy: false, likes: None, left_was: (0.0, V3::ZERO), trim: [0.0; 2], looked: (0.0, 0.0), power: 0.0, began: None, seen: Default::default(), glanced: 0.0, lit: false, by_hand: false, presses_on: false, since: 1.0, watched: None, pending: Default::default(), squeezing: 0.0, going: None, seed: 0.0 }
    }

    /// Another player of the same kind: his aim in a dogfight wanders another way.
    pub fn another(mut self, seed: u64) -> Player {
        self.seed = 1.7 * seed as f64;
        self
    }

    /// What this player's hands do for the next picture.
    pub fn input(&mut self, app: &App, dt: f64) -> DeviceInput {
        self.time += dt;
        let mut out = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        if app.page() != Page::Flying {
            // Look at the picture, then on to the next.
            self.viewed = if app.run().is_some_and(|r| r.stage == Stage::Print) { self.viewed + dt } else { 0.0 };
            let press = self.viewed % 2.0 > 1.9;
            out.touch = app.pressed_at(0).unwrap_or_default();
            self.push(&mut out, if press { button::A | button::CLICK } else { 0 }, if press { key::ENTER } else { 0 });
            return out;
        }
        self.viewed = 0.0;
        // In a fight, and after he has knocked it off: he turns back towards the other one to find him again.
        if app.dogfight().phase.is_on() || app.dogfight().phase == crate::dogfight::Phase::Left {
            let mut out = self.fight(app.dogfight(), &app.frame().player, out, dt);
            // An old hand eases his pull when his sight closes in, and keeps the turn.
            if matches!(self.skill, Skill::Expert | Skill::Perfect) {
                if app.dogfight().unload(app.frame()) { self.eases = EASES.0; }
                if self.eases > 0.0 {
                    if self.device == Device::Pad { out.left[1] = out.left[1].max(-EASES.1); }
                    // With the key held down, each tap of the other one takes half a G off it.
                    if self.device == Device::Keyboard && out.keys & key::DOWN != 0 && self.time % 0.2 < dt { out.keys_pressed |= key::UP; }
                }
                self.eases = (self.eases - dt).max(0.0);
            }
            return out;
        }
        let (Some(run), jet) = (app.run(), &app.frame().player) else { return out };
        self.lit = jet.throttle > 1.05;
        let h = self.skill.habits();
        if let Some(push) = run.push() {
            return self.meet(push, jet, out, dt);
        }
        if let Some(fly) = run.flypast() {
            return self.fly_over(fly, jet, out, dt);
        }
        if let Some(lead) = run.lead() {
            return self.go_round(lead, jet, out);
        }
        if let Some(trail) = run.trail() {
            self.by_hand = true;
            return self.go_behind(trail, jet, out, dt);
        }
        if let Some(ride) = run.ride() {
            self.by_hand = true;
            return self.go_over(ride, run.mission.start.heading, jet, out, dt);
        }
        if let Some(closed) = run.closed() {
            return self.go_round_again(app, closed, out, dt);
        }
        if let Some(duel) = run.duel() {
            return self.turn_after(duel, jet, out, dt);
        }
        if let Some(low) = run.low() {
            return self.follow_down(low, jet, out, dt);
        }
        if run.rejoin().is_some() {
            let past = app.run().and_then(|r| r.rejoin()).is_some_and(|r| r.part == rejoin::Part::Past);
            return self.come_up_beside(app.frame(), past, out, dt);
        }
        let Some(photographs) = run.photographs() else { return out };
        let (soon, _) = photographs.meeting(jet);
        self.asked = if photographs.calling().is_some() { self.asked + dt } else { 0.0 };

        let eye = photographs.eye();
        // Where to be in a few seconds.
        let ahead = jet.pos + jet.vel * 3.2;
        // A roll by hand takes a moment more than one that is asked for, and wants the room.
        let aim = on_route(ahead, eye, if self.stick() { h.aside.max(345.0) } else { h.aside });
        let aside = to_deg(wrap_pi((aim - jet.pos).heading() - jet.vel.heading()));
        let clear = jet.pos.y - jet.agl + 60.0;
        let far = ((aim - eye).length() / 5_000.0).min(1.0);
        // At the end of the day the light is only high up.
        let above = if run.mission.light[1] == "late" { h.above.max(4.0) } else { h.above };
        let level = (eye.y + above + far * 90.0).max(clear);
        let climb = to_deg(jet.vel.elevation());
        let wanted_climb = ((level - jet.pos.y) / 6.0).clamp(-7.0, 9.0);

        let showing = self.asked > h.late && soon > 0.5;
        let asked = photographs.ask().word();
        let burner = (showing || h.keen && (0.0..3.4).contains(&soon)) && (asked == "burner" || h.keen);
        let look = (showing || h.keen && (0.0..1.8).contains(&soon)) && (asked == "look" || h.keen) && soon < 2.0;
        // Banking too soon ends in the hillside: the last second and a half is enough.
        let bank = showing && soon < 1.9;
        let (mut right, mut pull) = (if aside.abs() > h.sloppy { (aside / 16.0).clamp(-1.0, 1.0) } else { 0.0 }, (wanted_climb - climb) / 14.0);
        if pull.abs() < 0.05 + h.sloppy * 0.02 {
            pull = 0.0;
        }
        if bank {
            let side = if (eye - jet.pos).dot(V3::UP.cross(jet.vel)) > 0.0 { 1.0 } else { -1.0 };
            (right, pull) = (side, h.pull);
        }
        self.work(&mut out, jet, [right, pull], [aside, wanted_climb - climb], bank);
        let mut buttons = 0;
        let mut keys = 0;
        if burner {
            // There is a stop before the burners, and another push takes the lever past it.
            let again = self.stick() && (0.99..1.001).contains(&jet.throttle) && ((self.time * 30.0) as u32).is_multiple_of(2);
            (buttons, keys) = if again { (0, 0) } else { (button::UP, key::W) };
            out.triggers[1] = if again { 0.0 } else { 1.0 };
        } else if self.stick() {
            self.mind_the_speed(&mut out, jet);
        }
        if look {
            (buttons, keys) = (buttons | button::CLICK | button::A, keys | key::ENTER);
        }
        match self.device {
            Device::Pad => buttons &= button::A,
            // The pilot looks round by himself.
            Device::Remote => {
                self.throttle(&mut out, if burner { 1.0 } else { 0.0 });
                return out;
            }
            // A second thumb looks, and a tap would be the menu.
            Device::Touch => (buttons, out.right[0]) = (0, if look { 1.0 } else { 0.0 }),
            _ => {}
        }
        let keys = keys | out.keys;
        self.push(&mut out, buttons, keys);
        out
    }

    /// Down the river at a height of his own choosing, round the hill, and a roll toward whoever is on it.
    fn follow_down(&mut self, low: &Low, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let to = low.goal().1 - jet.pos;
        let aside = to_deg(wrap_pi(to.heading() - jet.vel.heading()));
        let level = self.height.unwrap_or(match self.skill {
            Skill::First => 230.0,
            Skill::Regular => 170.0,
            _ => 158.0,
        });
        let climb = to_deg(jet.vel.elevation());
        let wanted = ((level - jet.agl) / 9.0).clamp(-9.0, 9.0);
        let (soon, _) = low.photographs.meeting(jet);
        self.asked = if low.photographs.calling().is_some() { self.asked + dt } else { 0.0 };
        let rolling = self.asked > h.late && (-0.9..2.0).contains(&soon);
        let (mut right, mut pull) = (if aside.abs() > h.sloppy { (aside / 16.0).clamp(-1.0, 1.0) } else { 0.0 }, (wanted - climb) / 14.0);
        if pull.abs() < 0.05 + h.sloppy * 0.02 {
            pull = 0.0;
        }
        if rolling {
            let side = if (low.photographs.eye() - jet.pos).dot(V3::UP.cross(jet.vel)) > 0.0 { 1.0 } else { -1.0 };
            (right, pull) = (side, h.pull * 0.6);
        }
        self.work(&mut out, jet, [right, pull], [aside, wanted - climb], rolling);
        if self.stick() {
            self.mind_the_speed(&mut out, jet);
        }
        let look = self.asked > h.late && soon > -0.8 && self.skill != Skill::First;
        let (buttons, keys) = if look { (button::CLICK | button::A, key::ENTER) } else { (0, 0) };
        let buttons = match self.device {
            Device::Pad => buttons & button::A,
            Device::Remote => 0,
            Device::Touch => {
                out.right[0] = if look { 1.0 } else { 0.0 };
                0
            }
            _ => buttons,
        };
        let keys = keys | out.keys;
        self.push(&mut out, buttons, keys);
        out
    }

    /// At the fair, at the speed that was asked for, and over the tent that was asked for if he was listening.
    fn fly_over(&mut self, fly: &Flypast, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let far = (fly.fair() - jet.pos).flat().length();
        let aim = if far > 5_000.0 { fly.fair() } else { fly.tents()[usize::from(self.other_tent)] };
        let aside = to_deg(wrap_pi((aim - jet.pos).heading() - jet.vel.heading()));
        let right = if aside.abs() > h.sloppy * 0.4 { (aside / 14.0).clamp(-1.0, 1.0) } else { 0.0 };
        // He looks at the numbers now and then.
        let slow = fly.asked() - fly.pace();
        self.asked = if slow.abs() > 3.0 + h.sloppy { self.asked + dt } else { 0.0 };
        let power = if self.asked > h.late * 1.5 { slow.signum() } else { 0.0 };
        if fly.over.is_none() {
            let began = *self.began.get_or_insert(jet.pos.y);
            let up = self.keep(jet, Some(fly.level(jet.pos, began)));
            self.work(&mut out, jet, [right, 0.0], [aside, up], false);
            if self.stick() {
                // Nearly the speed he was asked for is near enough for some.
                self.likes = Some((fly.asked() + if self.skill == Skill::First { 4.0 } else { 0.0 }) * KT);
                self.mind_the_speed(&mut out, jet);
            } else {
                self.throttle(&mut out, power);
            }
        }
        out
    }

    /// After somebody who turns: toward where he was a moment ago, and hard while he is far round.
    fn turn_after(&mut self, duel: &Duel, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let Some(him) = duel.seen() else {
            // Anything at all begins it. On glass a tap would be the menu.
            if self.device == Device::Touch {
                (out.touching, out.left[0]) = (1, 0.4);
            } else {
                let now = self.time % 0.5 < 0.1;
                self.push(&mut out, if now { button::A } else { 0 }, if now { key::ENTER } else { 0 });
            }
            return out;
        };
        // He sees it late, and not all the time; but his eyes are on nothing else, and that is half as late as doing what he is told.
        if self.seen.is_empty() || self.time - self.glanced > 0.15 {
            self.glanced = self.time;
            self.seen.push_back(him);
            while self.seen.len() as f64 * 0.15 > (0.5 * h.late).max(0.3) {
                self.seen.pop_front();
            }
        }
        let mut to = self.seen[0] - jet.pos;
        if duel.hint == Hint::HeadOn {
            // He does as he is told.
            to += V3::UP.cross(to).unit_or(V3::RIGHT) * 500.0;
        }
        let aside = to_deg(wrap_pi(to.heading() - jet.vel.heading()));
        // The nose is a little over the way the jet goes, and it is the nose that has to be on him.
        let over = to_deg(jet.att.forward().elevation() - jet.vel.elevation());
        let up = to_deg(to.elevation() - jet.vel.elevation()) - over;
        if self.stick() {
            let body = jet.att.unrotate(to).unit();
            let (roll, off) = (atan2(body.x, body.y), to_deg(jet.att.forward().angle_to(to)));
            let bank = to_deg(roll);
            let across = if off < 3.0 { 0.0 } else { (bank / 60.0).clamp(-1.0, 1.0) * (off / 12.0).min(1.0) };
            // He pulls until it is there, and goes on pulling what that took.
            self.trim[1] = (self.trim[1] + if bank.abs() < 50.0 { off * dt / 40.0 } else { -dt * off / 40.0 }).clamp(0.0, 0.6);
            let back = if bank.abs() < 50.0 { (self.trim[1] + off / 14.0).clamp(0.05, 0.75) } else { 0.1 };
            self.hold(&mut out, across, back);
            // As fast as him when he is close, and slower when he is told so.
            let likes = match duel.hint {
                Hint::TooFast | Hint::SlowDown => 230.0,
                _ if off < 40.0 && to.length() < 1_000.0 => 285.0,
                _ => 350.0,
            };
            self.likes = Some(likes * KT);
            self.mind_the_speed(&mut out, jet);
            return out;
        }
        let right = if aside.abs() > 0.5 { (aside / 14.0).clamp(-1.0, 1.0) } else { 0.0 };
        let pull = if up.abs() > 1.0 { (up / 12.0).clamp(-0.8, 0.8) } else { 0.0 };
        self.work(&mut out, jet, [right, pull], [aside.clamp(-46.0, 46.0), up + over], false);
        out
    }

    /// Only a visible aircraft can refresh the memory used to find it.
    fn observe(&mut self, eye: V3, nose: V3, pos: V3, vel: V3) -> bool {
        let h = self.skill.habits();
        let visible = nose.dot((pos - eye).unit_or(nose)) > cos(deg(h.picture));
        if visible && (self.watched.is_none() && self.pending.is_empty() || self.time - self.glanced > LOOKING) {
            self.glanced = self.time;
            self.pending.push_back((pos, vel, self.time));
        }
        while self.pending.front().is_some_and(|&(_, _, at)| self.time - at >= h.late) {
            self.watched = self.pending.pop_front();
        }
        visible
    }

    /// One aircraft against another with the gun: the nose to where a round would meet him, and the trigger while the sight is on
    /// him. As late, as sloppy and as impatient as he is at anything else.
    ///
    /// He sees what is in his picture, and the glass says which way the other one is when he is not: as it does for anybody. So
    /// out of the picture he uses the direction cue to find
    /// him; and nobody fires at what he cannot see. In the picture he aims as well as he can, and no better.
    fn fight(&mut self, fight: &Fight, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let in_sight = fight.other().is_some_and(|o| {
            let him = o.jet();
            self.observe(jet.pos, jet.att.forward(), him.pos, him.vel)
        });
        // Where a round would meet him, from what was last seen of him, and not quite: his aim wanders. Out of the picture, use the bearing alone.
        let way = if in_sight {
            self.watched.map(|(at, his, when)| {
                let him = at + his * (self.time - when);
                let way = gun::sight(jet.pos, jet.vel, jet.att.forward(), him, his, M61).map_or_else(|| (him - jet.pos).unit_or(jet.att.forward()), |(way, _)| way);
                // Read the live sight in range. A delayed straight-line
                // estimate trails a turning opponent by several jet lengths.
                let way = fight.aim.filter(|a| a.seen && a.in_range())
                    .and_then(|a| a.point).map_or(way, |(point, _)| point);
                let (across, up) = (deg(h.wander) * sin(1.3 * self.time + 0.7 + self.seed), deg(h.wander) * sin(0.9 * self.time + 2.1 + 2.0 * self.seed));
                (Quat::from_axis_angle(jet.att.up(), across) * Quat::from_axis_angle(jet.att.right(), -up)).rotate(way)
            })
        } else {
            // On joining a flight with the other jet already behind us,
            // turn back using the same direction cue available to the player.
            let bearing = fight.seen();
            bearing.map(|at| (at - jet.pos).unit_or(jet.att.forward()))
        };
        let ago = self.going.filter(|(_, at)| self.time > *at).map(|(was, at)| (was, self.time - at));
        let (roll, pull) = way.map_or((0.0, 0.0), |way| toward(jet, way, ago));
        // A bearing alone gives no reliable turn rate at a crossing.
        let pull = if in_sight { pull } else { pull.min(0.65) };
        self.going = way.map(|way| (way, self.time));
        // He pulls once the wings are roughly the right way up for it.
        let across = (roll / 1.1).clamp(-1.0, 1.0);
        let back = if cos(roll) > 0.3 { pull.clamp(0.0, 1.0) } else { 0.0 };
        if self.device == Device::Keyboard && fight.phase.is_on() {
            if self.taps[0].press(across, dt, Hands::ROLL_TRAVEL) {
                out.keys |= if across > 0.0 { key::RIGHT } else { key::LEFT };
            }
            if self.taps[1].press(back, dt, Hands::PITCH_TRAVEL) {
                out.keys |= key::DOWN;
            }
        } else {
            self.hold(&mut out, across, back);
        }
        // Prepare the trigger while tracking. A crossing can spend less
        // than a reaction time inside the firing cue.
        self.squeezing = if in_sight && fight.aim.is_some_and(|a| a.seen && a.off < deg(15.0)) {
            self.squeezing + dt
        } else { 0.0 };
        if self.squeezing > h.late && fight.aim.is_some_and(|a| a.ready() && a.far > gun::NEAR)
            && fight.phase == crate::dogfight::Phase::Fight {
            match self.device {
                Device::Pad => out.buttons |= button::RB,
                Device::Keyboard => out.keys |= key::SPACE,
                Device::Touch => out.triggers[1] = 1.0,
                _ => out.buttons |= button::CLICK,
            }
        }
        // He does not rush up the tail of somebody slower: closing fast from close in, he eases off, but not below a speed he can
        // still turn at. RT and W advance the lever again after he eases off.
        // A good pilot also takes power off in a hard turn before the jet runs away: with everything lit it gains speed while it pulls,
        // and too fast it only goes round wider.
        let mut slowing = h.keen && self.device != Device::Remote && back > 0.5 && jet.cas > RUNS_AWAY;
        if in_sight && let Some((at, his, when)) = self.watched {
            let to = at + his * (self.time - when) - jet.pos;
            let closing = (jet.vel - his).dot(to.unit_or(jet.att.forward()));
            slowing |= to.length() < 1_100.0 && closing > 50.0 && closing < 220.0 && jet.cas > 330.0 * KT;
        }
        if slowing {
            match self.device {
                Device::Pad => out.triggers[0] = 1.0,
                Device::Keyboard => out.keys |= key::S,
                Device::Remote => out.buttons |= button::PLAY_PAUSE,
                // The other round button locks the view. Only a finger on the lever can slow the jet.
                Device::Touch => {}
                Device::None => out.keys |= key::S,
            }
        }
        if self.device == Device::Pad && !slowing && jet.throttle < 1.95 {
            // Release for one tick at the military-power stop so the lever steps into afterburner.
            let detent = (0.99..1.001).contains(&jet.throttle) && ((self.time * 30.0) as u32).is_multiple_of(2);
            out.triggers[1] = if detent { 0.0 } else { 1.0 };
        }
        if self.device == Device::Keyboard {
            // Keep the key down to the stop. Only a push from below dry
            // power needs a release, then a fresh press for afterburner.
            let stopped = self.was & key::W != 0 && jet.throttle == 1.0;
            if !slowing && !stopped && jet.throttle < 2.0 {
                out.keys |= key::W;
            }
            out.keys_pressed = out.keys & !self.was;
            self.was = out.keys;
        }
        out
    }

    /// Round and round by the river: gently, or as somebody who has forgotten that he is not alone.
    fn go_round(&mut self, lead: &Lead, jet: &JetFrame, mut out: DeviceInput) -> DeviceInput {
        let gentle = self.skill != Skill::First;
        let out_by = (jet.pos - lead.middle()).flat();
        // To the left about the middle, a mile and a half out.
        let wanted = out_by.heading() - deg(90.0) - deg(((out_by.length() - 3_300.0) / 40.0).clamp(-50.0, 50.0));
        let aside = to_deg(wrap_pi(wanted - jet.vel.heading()));
        let right = if gentle { (aside / 30.0).clamp(-0.75, 0.75) } else if (self.time % 12.0) < 2.5 { 1.0 } else { -1.0 };
        let up = self.keep(jet, None);
        self.work(&mut out, jet, [right, 0.0], [if gentle { aside.clamp(-14.0, 14.0) } else { 25.0 * right }, up], false);
        if self.stick() {
            self.mind_the_speed(&mut out, jet);
        }
        out
    }

    /// Down the runway behind somebody, up, and round after him.
    fn go_behind(&mut self, trail: &Trail, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        if trail.due().is_some() {
            self.asked += dt;
            if self.asked > 0.6 + h.late && self.wrong != "silent" {
                self.asked = 0.0;
                match self.device {
                    Device::Pad => (out.buttons, out.pressed) = (button::A, button::A),
                    Device::Remote => (out.buttons, out.pressed) = (button::CLICK, button::CLICK),
                    Device::Touch => (out.pressed, out.touch) = (button::A, [0.0, -0.5]),
                    _ => (out.keys, out.keys_pressed) = (key::SPACE, key::SPACE),
                }
                return out;
            }
        } else {
            self.asked = 0.0;
        }
        let r = &trail.rules;
        if !trail.has_rolled() && trail.since_lead_rolled().is_none_or(|s| s < r.interval - 2.4) {
            return out;
        }
        let knots = jet.cas / KT;
        let likes = r.knots + if self.wrong == "fast" { 90.0 } else { 0.0 };
        let ought = if knots < likes - 25.0 { 1.0 } else { (0.50 + (likes - knots) / 60.0).clamp(0.0, 1.0) };
        let off = ought - jet.throttle;
        self.throttle(&mut out, if off.abs() > 0.05 { off.signum() } else { 0.0 });
        if jet.on_ground {
            let pull = if knots > 135.0 { 0.75 } else { 0.0 };
            self.hold(&mut out, 0.0, pull);
            return out;
        }
        let waits = if self.wrong.is_empty() || self.wrong == "silent" { r.interval - 0.5 } else { 1.0 };
        let turns = trail.since_lead_turned().is_some_and(|s| s > waits);
        let aside = if turns { wrap_pi(deg(r.radial + trail.variation) - jet.vel.heading()) } else { 0.0 };
        let bank = (3.2 * aside).clamp(-deg(27.0), deg(27.0));
        let (_, _, now) = jet.att.heading_pitch_bank();
        let roll = (1.1 * (bank - now)).clamp(-0.4, 0.4);
        let climb = match trail.levels {
            Some((level, _)) => ((f64::from(level) * 1_000.0 * guns_core::units::FT - jet.pos.y) / 1_400.0).clamp(-0.06, 0.16),
            None => 0.17,
        };
        let pitch = (2.2 * (climb - jet.vel.elevation())).clamp(-0.3, 0.3) + 0.16 * (1.0 / guns_core::math::cos(now).max(0.7) - 1.0);
        self.hold(&mut out, roll, pitch);
        out
    }

    /// For an instructor: speed, then the pull, and the wings kept where they were.
    fn go_over(&mut self, ride: &Ride, heading: f64, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let (h, f) = (self.skill.habits(), &ride.figure);
        let knots = jet.cas / guns_core::units::KT;
        // Once he has begun to pull, the speed that goes with it does not stop him.
        let enough = f.knots - if self.wrong == "slow" { 42.0 } else { 3.0 } - if self.asked > 0.0 { 20.0 } else { 0.0 };
        self.asked = if ride.part == Part::In || ride.part == Part::Before && knots > enough { self.asked + dt } else { 0.0 };
        if ride.part == Part::Hers {
            self.thumb = [0.0; 2];
            return out;
        }
        let (mut roll, mut pitch, mut wanted) = (0.0, 0.0, 1.0);
        if self.asked > h.late {
            let right = figure::pull(f, knots, jet.vel, ride.flown.turned, jet.pos.y - ride.height());
            let up = ride.flown.turned < 1.6;
            let g = match self.wrong {
                "weak" if up => 3.4,
                "hard" if up => 5.8,
                "stops" if ride.flown.turned > 1.2 => 0.0,
                _ => right * if self.skill == Skill::First { 0.85 } else { 1.0 },
            };
            // He feels for it, and never quite has it.
            let g = g + 0.25 * h.late * guns_core::math::sin(self.time * 2.1);
            // More until it is enough: nobody knows where the stick is, only what it does.
            self.thumb[1] = (self.thumb[1] + (g - jet.g).clamp(-2.0, 2.0) * 0.35 * dt * if g < 1.0 { 3.0 } else { 1.0 }).clamp(0.0, 0.6);
            pitch = ((g - 1.0) / (1.5 * f.g - 1.0) * 0.8 + self.thumb[1]).clamp(0.0, 1.0);
            wanted = g;
            let off = figure::out_of_plane(jet.vel, jet.att.up(), deg(heading));
            roll = if self.wrong == "leaning" { if (0.15..0.175).contains(&ride.flown.turned) { 0.35 } else { 0.0 } } else if to_deg(off).abs() > h.sloppy { off.clamp(-0.4, 0.4) } else { 0.0 };
        }
        match self.device {
            // A key comes back over most of a second and is let go when there is too much of it.
            Device::Keyboard | Device::None => {
                if self.asked > h.late && jet.g < wanted + 0.4 {
                    out.keys |= key::DOWN;
                }
                if roll.abs() > 0.05 && self.time % 0.4 < roll.abs() {
                    out.keys |= if roll > 0.0 { key::RIGHT } else { key::LEFT };
                }
            }
            _ => (out.left, out.touching) = ([roll as f32, -pitch as f32], 1),
        }
        let power = if jet.throttle < 0.98 { 1.0 } else { 0.0 };
        self.throttle(&mut out, power);
        out
    }

    /// Laps of the runway. `tight` pulls round as hard as he can the first time, `late` turns in late, `silent` says nothing, and `around`
    /// does the same as `tight` and then gives up a last turn that is too steep, where anybody else carries on.
    fn go_round_again(&mut self, app: &App, c: &Closed, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let (f, jet) = (app.frame(), &app.frame().player);
        let a = &f.approach;
        let side = if c.runway.is_some_and(|r| r.break_left) { -1.0 } else { 1.0 };
        // Once. After that he has learnt it.
        let tight = matches!(self.wrong, "tight" | "around") && c.laps.is_empty();
        let perch = c.is_at_the_perch() && (self.wrong != "late" || c.at[0] < -1.35 * c.at[1]);
        let ready = c.may_pull(jet.cas) || perch || c.is_due();
        self.asked = if ready { self.asked + dt } else { 0.0 };
        let now = self.asked > h.late + 0.3;
        if self.wrong == "around" && c.leg == Leg::Base && c.age > 3.0 && c.now.is_too_steep() {
            // Up, and round for another.
            self.throttle(&mut out, 1.0);
            self.hold(&mut out, 0.0, 0.2);
            return out;
        }
        if c.is_due() && now && self.wrong != "silent" {
            self.asked = 0.0;
            match self.device {
                Device::Pad => (out.buttons, out.pressed) = (button::A, button::A),
                Device::Remote => (out.buttons, out.pressed) = (button::CLICK, button::CLICK),
                Device::Touch => (out.pressed, out.touch) = (button::A, [0.0, -0.5]),
                _ => (out.keys, out.keys_pressed) = (key::SPACE, key::SPACE),
            }
        }
        if !self.stick() {
            let hard = if tight { [1.0, 1.0] } else { [0.9, 0.2] };
            let [x, y] = match c.leg {
                Leg::Away if now => hard,
                Leg::Break => hard,
                Leg::Downwind if perch && now => [0.8, 0.0],
                Leg::Final if a.flare && self.skill != Skill::First => [0.0, 0.6],
                _ => [0.0; 2],
            };
            match self.device {
                Device::Touch => (out.left, out.touching) = ([(side * x) as f32, y as f32], i32::from(x != 0.0 || y != 0.0) as _),
                Device::Pad | Device::Remote => out.left = [(side * x) as f32, -y as f32],
                _ => {
                    let tapping = |amount: f64, period: f64| amount > 0.02 && (self.time % period) / period < amount;
                    out.keys |= if tapping(x, 0.4) { if side < 0.0 { key::LEFT } else { key::RIGHT } } else { 0 };
                    out.keys |= if tapping(y, 0.5) { key::DOWN } else { 0 };
                }
            }
            return out;
        }
        // Dry power on the runway and up from it, none for the landing, and between them whatever keeps the speed to fly.
        let stays = c.is_down();
        let ought = match c.leg {
            _ if stays => 0.0,
            _ if jet.on_ground => 1.0,
            Leg::Away | Leg::Break => 1.0,
            Leg::Final if c.at[2] < 4.0 => 0.0,
            _ => {
                let short = a.speed - jet.cas;
                self.power = (self.power + 0.010 * short * dt).clamp(0.45, 0.9);
                (self.power + 0.05 * short).clamp(0.0, 1.0)
            }
        };
        if matches!(c.leg, Leg::Away | Leg::Break) || self.power == 0.0 {
            self.power = 0.7;
        }
        let off = ought - jet.throttle;
        let stays_put = off.abs() < 0.03;
        self.throttle(&mut out, if stays_put { 0.0 } else { off.signum() });
        if jet.on_ground {
            // Held up by the wing until it flies.
            self.hold(&mut out, 0.0, if jet.cas > 138.0 * KT && !c.is_down() { 0.35 } else { 0.0 });
            return out;
        }
        if self.device != Device::Touch {
            let gear = c.leg == Leg::Away && c.at[2] > 25.0 && jet.surfaces.gear > 0.99 || c.leg == Leg::Downwind && c.age > 3.0 && jet.surfaces.gear == 0.0 && jet.cas < 232.0 * KT;
            if gear && self.time % 3.0 < dt {
                match self.device {
                    Device::Pad => (out.buttons, out.pressed) = (out.buttons | button::DOWN, out.pressed | button::DOWN),
                    _ => (out.keys, out.keys_pressed) = (out.keys | key::G, out.keys_pressed | key::G),
                }
            }
        }
        let aside = wrap_pi(a.steer.heading() - jet.vel.heading());
        let mut bank = atan2(jet.tas * aside / 2.5, G0);
        if c.leg == Leg::Away && now || c.leg == Leg::Break && c.age < 2.0 {
            bank = side * deg(58.0);
        } else if c.leg == Leg::Break && tight {
            bank = side * deg(66.0);
        } else if perch && now {
            bank = side * deg(40.0);
        } else if perch {
            bank = 0.0;
        }
        let climb = if c.leg == Leg::Break && c.age < 2.0 { deg(12.0) } else { a.steer.elevation() };
        let (_, _, now) = jet.att.heading_pitch_bank();
        let roll = 0.8 * wrap_pi(bank - now) - 0.15 * jet.rates.x;
        let error = climb - jet.vel.elevation();
        let g = (1.0 + jet.tas / G0 * 0.7 * error).clamp(-0.2, 4.0) / cos(now).max(0.4);
        // What it takes to hold it there, without a computer to do it for him.
        self.trim[1] = (self.trim[1] + 0.35 * error * dt).clamp(-0.2, 0.45);
        if c.leg == Leg::Downwind && !perch && jet.surfaces.gear > 0.99 && (bank - now).abs() < deg(5.0) && now.abs() < deg(5.0) && error.abs() < deg(1.5) {
            return out;
        }
        let pitch = if g > 1.0 { (g - 1.0) / 7.0 } else { (g - 1.0) / 2.0 } + self.trim[1] - 0.6 * jet.rates.y;
        // Near the runway a key moves the stick less, so it is held for longer.
        let longer = if self.device == Device::Keyboard && a.active { 2.5 } else { 1.0 };
        // However tight, he feels the wing letting go and eases off.
        let pitch = if tight && c.leg == Leg::Break { pitch.min(0.10 * (13.0 - to_deg(jet.alpha))) } else { pitch };
        self.hold(&mut out, roll.clamp(-0.6, 0.6), longer * pitch);
        out
    }

    /// To the circle, and slower or faster as the display says. A beginner is late with the power, and somebody who will
    /// not be told never goes past.
    fn come_up_beside(&mut self, f: &Frame, past: bool, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let (jet, w) = (&f.player, &f.wing);
        let Some(lead) = w.lead.and_then(|id| f.jet(id)) else { return out };
        let far = w.distance;
        let cue = if self.told && !past {
            // Nothing on his display says so yet. He points behind the leader and a little low, and out past him.
            let ahead = lead.vel.unit_or(V3::FORWARD);
            let out = V3::UP.cross(ahead) * if lead.att.heading_pitch_bank().2 > 0.0 { -1.0 } else { 1.0 };
            let when = (far / (jet.vel - lead.vel).length().max(20.0)).min(12.0);
            lead.pos + lead.vel * when - ahead * 70.0 + out * 90.0 - V3::UP * 16.0 - jet.pos
        } else {
            w.cue
        };
        let past = past || self.told;
        let aside = to_deg(wrap_pi(cue.heading() - jet.vel.heading()));
        let climb = to_deg(cue.elevation() - jet.vel.elevation());
        // Knots on the dial against his, as anybody would.
        let faster = jet.cas - lead.cas;
        // Metres a second he would like to be faster than the leader.
        let left = -w.off.z;
        // Somebody new comes in at whatever speed he has until he is told.
        let eager = self.skill == Skill::First && far > 300.0 && left > 0.0 && faster > 0.0;
        let want = if past { -9.0 } else if eager { faster } else if far > 300.0 && left > 0.0 { 15.0 } else if left > 0.0 { w.overtake } else { (0.06 * left).max(-6.0) };
        // Near him it is the place that counts, which goes slower than he does on the inside of his turn.
        let shrinks = if self.left_was.1 == w.place { 0.0 } else { (self.left_was.0 - left) / dt.max(1e-3) };
        self.left_was = (left, w.place);
        let going = if far > 300.0 || past { faster } else { shrinks.clamp(-60.0, 60.0) };
        let short = want - going;
        if self.stick() {
            let close = far < 160.0;
            let his = if far < 700.0 { to_deg(lead.att.heading_pitch_bank().2) } else { 0.0 };
            let lean = to_deg(atan2(jet.tas * if close { 0.65 } else { 0.5 } * deg(aside), G0));
            let bank = if close { his + lean.clamp(-12.0, 12.0) } else { (his + lean).clamp(-62.0, 62.0) };
            let (_, _, now) = jet.att.heading_pitch_bank();
            let roll = 0.55 * wrap_pi(deg(bank) - now) - 0.1 * jet.rates.x;
            let g = (1.0 + jet.tas / G0 * 0.5 * deg(climb)) / cos(now).max(0.4);
            // What a turn needs and the leader's air takes, learnt after a while.
            let rates = [if close { 0.12 * wrap_pi(deg(bank) - now) } else { -0.5 * self.trim[0] }, 0.9 * deg(climb)];
            // Without a computer to help, a hand has to find more of it.
            let most = if jet.kind == JetKind::Swift { [0.10, 0.45] } else { [0.10; 2] };
            self.trim = [0, 1].map(|i| (self.trim[i] + rates[i] * dt).clamp(-most[i], most[i]));
            let pitch = if g > 1.0 { (g - 1.0) / 7.0 } else { (g - 1.0) / 2.0 };
            self.hold(&mut out, roll + self.trim[0], pitch + self.trim[1]);
            if self.power == 0.0 {
                // The lever as he found it.
                self.power = jet.throttle;
            }
            self.power = (self.power + 0.02 * short * dt).clamp(0.05, 0.9);
            let lever = (self.power + 0.055 * short).clamp(0.0, 1.0);
            let push = (lever - jet.throttle) * 8.0;
            let push = if self.device == Device::Keyboard { if push.abs() < 0.2 { 0.0 } else { push.signum() } } else { push.clamp(-1.0, 1.0) };
            self.throttle(&mut out, push);
            return out;
        }
        // Nobody pushes a stick by so little that nothing comes of it.
        let push = |off: f64| if off.abs() < 0.05 { 0.0 } else { (off + 0.14 * off.signum()).clamp(-1.0, 1.0) };
        // What it takes to go round with him he finds out, and goes on holding.
        self.trim[0] = (self.trim[0] + aside * dt / 25.0).clamp(-0.55, 0.55);
        let lean = [push(aside / 12.0 + self.trim[0]), push(climb / 6.0)];
        // A circle to point, or a lean: and slower and faster for as long as it is held.
        let push = if short.abs() < 1.2 || w.distance < 170.0 && short.abs() < 5.0 { 0.0 } else { short.signum() };
        self.work(&mut out, jet, lean, [aside, climb], false);
        // Too fast he does not tap: he holds it until it is right.
        self.presses_on = short < -1.2;
        // And five knots at a time are not worth it for less than that.
        let push = if self.device == Device::Remote && (0.0..3.0).contains(&short) { 0.0 } else { push };
        self.throttle(&mut out, push);
        out
    }

    /// What one of two people at the same screen does: leads, or comes up beside whoever leads. One who leads badly rocks
    /// about, and thinks of his speed now and then.
    pub fn of_two(&mut self, pair: &Pair, ship: usize, dt: f64) -> DeviceInput {
        self.time += dt;
        let mut out = DeviceInput { device: self.device as u32, pads: 1, ..Default::default() };
        let (f, r) = (&pair.ships[ship].shown, pair.rules());
        if ship == pair::WING {
            return self.come_up_beside(f, r.part == rejoin::Part::Past, out, dt);
        }
        let jet = &f.player;
        let side = if r.turns_right() { 1.0 } else { -1.0 };
        let wobble = if self.skill == Skill::First { 9.0 * sin(self.time * 0.5) } else { 0.0 };
        let bank = if self.time < 2.0 { 0.0 } else { side * (30.0 + wobble) };
        if self.stick() {
            let up = self.keep(jet, None);
            let c = by_hand::fly(jet, deg(bank), jet.vel.elevation() + deg(up.clamp(-4.0, 4.0)));
            self.hold(&mut out, c.roll, c.pitch);
            self.likes = Some(300.0 * KT);
            self.mind_the_speed(&mut out, jet);
        } else {
            // A key that is held is thirty degrees by itself.
            self.hold(&mut out, if self.device == Device::Keyboard { bank / 30.0 } else { bank / 45.0 }, 0.0);
        }
        out
    }

    /// Degrees of climb to add to keep a height, which is his business with a stick.
    fn keep(&mut self, jet: &JetFrame, height: Option<f64>) -> f64 {
        let began = *self.began.get_or_insert(jet.pos.y);
        if !self.stick() {
            return 0.0;
        }
        ((height.unwrap_or(began) - jet.pos.y) / 11.0).clamp(-7.0, 7.0) - to_deg(jet.vel.elevation())
    }

    /// Whether he has the jet's own stick.
    fn stick(&self) -> bool {
        !self.easy && self.device != Device::Remote
    }

    /// Put the stick there, with whatever is in his hands.
    fn hold(&mut self, out: &mut DeviceInput, roll: f64, pitch: f64) {
        // The other way through hands.rs, which is finer near the middle and has a middle that does nothing.
        match self.device {
            Device::Pad => (out.left, out.touching) = (crate::hands::stick(roll, -pitch, crate::hands::DEAD), 1),
            Device::Touch | Device::Remote => (out.left, out.touching) = (crate::hands::stick(roll, -pitch, 0.0), 1),
            _ => {
                // A key is on or off, so a little is a tap.
                for (amount, most, more, less, period) in [(roll, 0.40, key::RIGHT, key::LEFT, 0.30), (pitch, 0.50, key::DOWN, key::UP, 0.34)] {
                    let share = (amount.abs() / most).min(1.0);
                    if share > 0.07 && (self.time % period) / period < share {
                        out.keys |= if amount > 0.0 { more } else { less };
                    }
                }
            }
        }
    }

    /// Keep the speed he had to begin with. The lever stays where it is put.
    fn mind_the_speed(&mut self, out: &mut DeviceInput, jet: &JetFrame) {
        let likes = *self.likes.get_or_insert(jet.cas);
        // Where it will be in a few seconds, going by the last look at it.
        if self.time - self.looked.1 > 0.25 {
            let quicker = if self.looked.1 > 0.0 { (jet.cas - self.looked.0) / (self.time - self.looked.1) } else { 0.0 };
            self.looked = (jet.cas, self.time);
            let off = likes - jet.cas - 4.0 * quicker;
            self.power = if off.abs() < 1.2 || off > 0.0 && jet.throttle > 0.97 { 0.0 } else { off.signum() };
        }
        self.throttle(out, self.power);
    }

    /// More power or less, with whatever is in his hands.
    fn throttle(&mut self, out: &mut DeviceInput, power: f64) {
        match self.device {
            Device::Pad | Device::Touch => (out.triggers[1], out.triggers[0]) = (power.max(0.0) as f32, (-power).max(0.0) as f32),
            Device::Remote => {
                let button = if self.by_hand || self.presses_on {
                    // The lever goes for as long as he holds on.
                    if power > 0.0 { button::CLICK } else if power < 0.0 { button::PLAY_PAUSE } else { 0 }
                } else {
                    // Lit is lit until he takes it off. A thumb taps twice a second, and is down for a tenth of one.
                    let wants = if power > 0.0 && !self.lit { button::CLICK } else if power < 0.0 || power == 0.0 && self.lit { button::PLAY_PAUSE } else { 0 };
                    self.since = if self.since > 0.5 && wants != 0 { 0.0 } else { self.since + 1.0 / 60.0 };
                    if self.since == 0.0 { wants } else if self.since < 0.1 { self.was } else { 0 }
                };
                (out.buttons, out.pressed) = (button, button & !self.was);
                self.was = button;
            }
            _ => out.keys |= if power > 0.0 { key::W } else if power < 0.0 { key::S } else { 0 },
        }
    }

    /// Be over the place on time. Somebody new goes straight at it until told; the others see it coming.
    fn meet(&mut self, push: &Push, jet: &JetFrame, mut out: DeviceInput, dt: f64) -> DeviceInput {
        let h = self.skill.habits();
        let to = (push.place() - jet.pos).flat();
        let early = push.left() - push.at_this_speed(jet);
        let told = push.is_told();
        // How long it takes to come round again from here, and to notice that it is time to.
        let aside = to_deg(wrap_pi(to.heading() - jet.vel.heading()));
        let turning = 2.0 + aside.abs() / 3.4;
        let away = match self.skill {
            Skill::First => told.is_some_and(|back| !back),
            Skill::Regular => told.map_or(self.time > 45.0 && early > 12.0, |back| !back),
            Skill::Expert | Skill::Perfect => early > h.late * 3.0 + turning * 0.42 * (aside.abs() / 60.0).min(1.0),
        };
        self.asked = if away == self.leaving { 0.0 } else { self.asked + dt };
        if self.asked > h.late {
            self.leaving = away;
        }
        let wanted = to.heading() - if self.leaving { deg(75.0) } else { 0.0 };
        let off = to_deg(wrap_pi(wanted - jet.vel.heading()));
        // Over it, the way to it swings round, and nobody chases that with a stick.
        let off = if self.stick() && to.length() < 1_200.0 { 0.0 } else { off };
        let right = if off.abs() > h.sloppy * 0.5 { (off / 18.0).clamp(-1.0, 1.0) } else { 0.0 };
        let up = self.keep(jet, Some(push.meeting.height));
        self.work(&mut out, jet, [right, 0.0], [off, up], false);
        if self.stick() {
            self.mind_the_speed(&mut out, jet);
        }
        out
    }

    fn push(&mut self, out: &mut DeviceInput, buttons: u32, keys: u32) {
        match self.device {
            Device::Keyboard => (out.keys, out.keys_pressed, self.was) = (keys, keys & !self.was, keys),
            _ => (out.buttons, out.pressed, self.was) = (buttons, buttons & !self.was, buttons),
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Lean and pull, or for a thumb how many degrees across and up to send the jet.
    fn work(&mut self, out: &mut DeviceInput, jet: &JetFrame, [right, pull]: [f64; 2], off: [f64; 2], bank: bool) {
        if self.stick() {
            // Roll to where it should lean, stop, and pull.
            let to = if bank { right * deg(82.0) } else if right == 0.0 { 0.0 } else { deg((3.2 * off[0]).clamp(-64.0, 64.0)) };
            let mut c = by_hand::fly(jet, to, jet.vel.elevation() + deg(if bank { 0.0 } else { off[1].clamp(-9.0, 9.0) }));
            if bank {
                c.roll = (1.6 * c.roll).clamp(-1.0, 1.0);
                c.pitch = if wrap_pi(to - jet.att.heading_pitch_bank().2).abs() < deg(35.0) { 0.12 + 0.35 * pull } else { 0.0 };
            }
            return self.hold(out, c.roll, c.pitch);
        }
        match self.device {
            Device::Pad | Device::Remote => out.left = [right as f32, -pull as f32],
            // Up is up on glass.
            Device::Touch => (out.left, out.touching) = ([right as f32, pull as f32], 1),
            _ => {
                // A key is on or off, so a little is a tap.
                let tapping = |amount: f64, period: f64| amount.abs() > 0.02 && (self.time % period) / period < amount.abs();
                for (amount, more, less, period) in [(right, key::RIGHT, key::LEFT, 0.4), (pull, key::DOWN, key::UP, 0.5)] {
                    if tapping(amount, period) {
                        out.keys |= if amount > 0.0 { more } else { less };
                    }
                }
            }
        }
    }
}

/// How far over the wings have to go and how hard to pull, each -1..1, to bring the nose of `jet` round to `way`, which was
/// `was` `ago` seconds. The nose has to come round towards it at so much a second, and to go on round as `way` itself goes
/// round; it is already turning at something, and the difference is what the pull is for, in the direction it has to go. Less
/// of it while the aircraft is slow, and never so much that a pilot could not keep it up (body.rs).
fn toward(jet: &JetFrame, way: V3, was: Option<(V3, f64)>) -> (f64, f64) {
    let nose = jet.att.forward();
    let off = nose.angle_to(way);
    let round = was.map_or(V3::ZERO, |(was, ago)| was.cross(way) / ago.max(1e-3));
    let wanted = nose.cross(way).unit_or(V3::ZERO) * (off / 0.9) + round - gun::turn(jet.att, jet.rates);
    if off < deg(0.4) && round.length() < 0.01 {
        return (0.0, 0.0);
    }
    // Turning about `wanted` carries the nose towards `wanted` crossed with it.
    let over = jet.att.unrotate(wanted.cross(nose));
    // The load that turns it so: the pull over what holds it up, by how fast it is going.
    let turning = wanted.length() * jet.tas / G0;
    // He does not pull harder than he can keep up: a held 9 G puts a pilot out in body.rs.
    let load = (1.0 + 3.0 * turning * turning).sqrt().min(7.5);
    // The fighter stick requests load directly. The wing limits what it can deliver.
    (atan2(over.x, over.y), (load - 1.0) / 8.0)
}

/// The nearest point on the way that is a little ahead of `at`.
fn on_route(at: V3, eye: V3, aside: f64) -> V3 {
    let along = V3::from_heading(deg(ONWARD), 0.0);
    // She may be on either side of the way.
    let [east, north] = ROUTE[ROUTE.len() - 1];
    let side = if (eye - v3(east, 0.0, north)).dot(V3::UP.cross(along)) > 0.0 { -aside } else { aside };
    let abeam = eye + V3::UP.cross(along) * side;
    let mut way: Vec<V3> = ROUTE.iter().map(|p| v3(p[0], 0.0, p[1])).collect();
    way.extend([-250.0, 400.0, 2_500.0].map(|d| (abeam + along * d).flat()));
    let at = at.flat();
    way.windows(2)
        .map(|w| {
            let leg = w[1] - w[0];
            let t = ((at - w[0]).dot(leg) / leg.length_sq()).clamp(0.0, 1.0);
            w[0] + leg * t
        })
        .min_by(|a, b| (*a - at).length().total_cmp(&(*b - at).length()))
        .map_or(at, |p| v3(p.x, 0.0, p.z))
}

/// Fly the whole of the mission the app has begun. False if it was not over in `minutes`.
pub fn fly(app: &mut App, player: &mut Player, minutes: f64, mut each: impl FnMut(&App)) -> bool {
    const DT: f64 = 1.0 / 60.0;
    let mut time = 1.0;
    for _ in 0..(minutes * 60.0 / DT) as u32 {
        let input = player.input(app, DT);
        time += DT;
        app.advance(time, &input);
        each(app);
        if app.run().is_some_and(|r| r.stage == Stage::Done) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod picture_tests {
    use super::*;

    #[test]
    fn partial_stick_requests_remain_partial_on_keys() {
        for hz in [30, 60, 120] {
            let dt = 1.0 / f64::from(hz);
            for (travel, amount) in [(Hands::PITCH_TRAVEL, 0.5), (Hands::ROLL_TRAVEL, -0.4)] {
                let mut tap = Tap::default();
                let mut progress = 0.0;
                let mut total = 0.0;
                for _ in 0..5*hz {
                    let key = if tap.press(amount, dt, travel) { amount.signum() } else { 0.0 };
                    let delivered = Hands::key_travel(&mut progress, key, dt, travel);
                    let delivered = if travel == Hands::ROLL_TRAVEL { Hands::fine_roll(delivered) } else { delivered };
                    total += key * delivered * dt;
                }
                assert!((total / 5.0 - amount).abs() < 0.025, "{hz} Hz: {}", total / 5.0);
                assert!(!tap.press(0.0, dt, travel));
                assert_eq!(tap.remaining, 0.0);
            }
        }
    }

    #[test]
    fn hidden_motion_cannot_refresh_a_scripted_pilots_last_sighting() {
        for skill in Skill::ALL {
            let mut pilot = Player::new(Device::Pad, skill);
            let sees = |pilot: &mut Player, pos| pilot.observe(V3::ZERO, V3::FORWARD, pos, V3::RIGHT);
            assert!(sees(&mut pilot, V3::FORWARD));
            assert!(pilot.watched.is_none());
            pilot.time = 2.0;
            assert!(!sees(&mut pilot, -V3::FORWARD));
            assert_eq!(pilot.watched, Some((V3::FORWARD, V3::RIGHT, 0.0)));
            assert!(pilot.pending.is_empty());
            assert!(sees(&mut pilot, V3::FORWARD * 2.0));
            assert_eq!(pilot.watched, Some((V3::FORWARD, V3::RIGHT, 0.0)));
            pilot.time += skill.habits().late + 0.001;
            assert!(!sees(&mut pilot, -V3::FORWARD));
            assert_eq!(pilot.watched, Some((V3::FORWARD * 2.0, V3::RIGHT, 2.0)));
        }
    }
}
