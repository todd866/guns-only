//! Two jets into cloud, one behind the other, by the rules for it: Air Force Manual 11-2F-22A volume 3, 4.3, with the
//! wait before the turn from AETC Manual 11-248, 9.32.3.3.7. Every number is in [`Trail`] and is one of theirs.
//!
//! The heart of it is one rule. With nothing to see him by, the leader says when he turns, and the one behind waits as
//! long as he waited on the runway and turns over the same place. Nobody stops the player from turning at once. Then he
//! is somewhere else, and the distances that both of them read out are how he finds out.

use crate::career::Career;
use crate::flight::{Begin, Flight, Intent};
use crate::mission::list::{Mission, Trail as Rules};
use crate::mission::push::words;
use crate::mission::run::{Base, Cue, Stage};
use crate::runway::{Rollout, Runway};
use crate::wing::{Body, Friend, Order, Wing};
use guns_core::math::wrap_pi;
use guns_core::units::{FT, KT, NM, deg, to_deg};
use guns_core::{Controls, DT, Frame, JetId, V3};

const LEAD: JetId = JetId(2);
/// Metres between them on the runway, and to one side: 500 feet, as they stand.
const APART: f64 = 152.0;
const ASIDE: f64 = 9.0;
/// He is already on his way when it begins: seconds since he let the brakes off, how fast he is going by then, m/s, and
/// how far he has got.
const GONE: (f64, f64, f64) = (8.0, 62.0, 255.0);
/// Begun again from just before his turn: how far short of it he is, metres, and how high, metres above the runway.
const SHORT: f64 = 1_100.0;
const CLIMBED: f64 = 1_250.0;
/// How steeply they climb out, metres up for each along.
const CLIMB: f64 = 0.19;
/// Height and distance from the field at which he turns: the rule is above a thousand feet, and here the departure asks
/// for no more than a left turn. Metres above the runway, and miles.
const TURNS: (f64, f64) = (1_000.0 * FT, 2.5);
/// How long something that ought to be said now goes on being worth saying, seconds.
const WAITS: f64 = 12.0;
/// How long it goes on after they have seen each other, and in any case, seconds.
const AFTER: f64 = 8.0;
const LONGEST: f64 = 260.0;
/// Seconds to look for him on top before giving up.
const LOOKS: f64 = 28.0;
/// How often the way of each is written down, seconds.
const EVERY: f64 = 0.5;

/// What the one behind has to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Negative,
    Turning,
    Five,
    Ten,
    /// He is in front of the man he is following.
    Ahead,
    Tied,
    Visual,
}

impl Call {
    fn moment(self) -> &'static str {
        match self {
            Call::Negative => "trail.negative",
            Call::Turning => "trail.turning",
            Call::Five | Call::Ten => "trail.height",
            Call::Ahead => "trail.ahead",
            Call::Tied => "trail.tied",
            Call::Visual => "trail.visual",
        }
    }
    /// On the glass, before it is said.
    pub fn name(self) -> &'static str {
        match self {
            Call::Negative => "NEGATIVE CONTACT",
            Call::Turning => "TURNING",
            Call::Five | Call::Ten => "HEIGHT AND DISTANCE",
            Call::Ahead => "YOU ARE AHEAD OF HIM",
            Call::Tied => "TIED",
            Call::Visual => "VISUAL",
        }
    }
}

/// The numbers in a line: thousands of feet, and miles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Numbers {
    height: u32,
    /// By the compass, to the nearest ten degrees.
    heading: u32,
    miles: u32,
    level: u32,
    other: u32,
}

/// Where it begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum From {
    #[default]
    Runway,
    /// Behind him in the climb, a few seconds before he turns.
    HisTurn,
}

/// What the player did, to be put beside the rules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flown {
    /// Seconds behind him down the runway, and behind him into the turn.
    pub interval: Option<f64>,
    pub turned: Option<f64>,
    /// Knots, least and most, once he had got to it, until he was told to do something else.
    pub knots: Option<(f64, f64)>,
    /// Most bank, degrees.
    pub bank: f64,
    /// When both were on the way out: metres behind him, less than nothing in front, and to his left.
    pub behind: Option<(f64, f64)>,
    /// Least height between them before they could see each other, metres.
    pub apart: Option<f64>,
    /// Things said, of those there were to say.
    pub calls: (u32, u32),
}

#[derive(Clone, Copy, Debug, Default)]
struct Done {
    cleared: bool,
    lead_turned: bool,
    lead_five: bool,
    lead_ten: bool,
    negative: bool,
    turning: bool,
    five: bool,
    ten: bool,
    ahead: bool,
    tied: bool,
    visual: bool,
}

pub struct Trail {
    pub rules: Rules,
    pub from: From,
    runway: Option<Runway>,
    /// How far east the compass points here, degrees.
    pub variation: f64,
    now: f64,
    lead_rolls: Option<f64>,
    rolls: Option<f64>,
    lead_turns: Option<f64>,
    turns: Option<f64>,
    fast: bool,
    /// When these wings were last level, and which point of the way that was.
    level: (f64, usize),
    /// Seconds in front of the other's nose, near enough and on the same way.
    seen: f64,
    /// Seconds on top, both of them.
    on_top: f64,
    over: Option<f64>,
    done: Done,
    due: Option<(Call, f64)>,
    /// Moments in words.txt to be spoken, by whoever's they are.
    says: Vec<&'static str>,
    /// Their heights in feet and miles from the field now: the player's, and his leader's.
    now_at: [(f64, f64); 2],
    pointing: [f64; 2],
    /// Which moment each line belongs to, and the one being said.
    asked: Vec<(&'static str, &'static str)>,
    speaking: Option<&'static str>,
    /// What the numbers in each line were when it was said.
    spoken: Vec<(&'static str, Numbers)>,
    written: f64,
    /// Thousands of feet he stays at, and his leader, once that is arranged.
    pub levels: Option<(u32, u32)>,
    /// Miles that his leader last read out.
    pub lead_said: Option<u32>,
    pub flown: Flown,
    /// Where his leader is now.
    pub lead: V3,
    pub ways: [Vec<[f32; 2]>; 2],
    /// Where on them each began to turn.
    pub turned_at: [Option<usize>; 2],
}

impl Trail {
    pub fn new(rules: Rules, mission: &Mission) -> Trail {
        let runway = mission.map.runways.iter().flat_map(|r| [*r, r.other_way()]).find(|r| r.field == rules.runway[0] && r.names[0] == rules.runway[1]).map(|r| Runway::from(&r));
        Trail {
            rules,
            from: From::default(),
            runway,
            variation: mission.map.variation,
            now: 0.0,
            lead_rolls: None,
            rolls: None,
            lead_turns: None,
            turns: None,
            fast: false,
            level: (0.0, 0),
            seen: 0.0,
            on_top: 0.0,
            over: None,
            done: Done::default(),
            due: None,
            says: Vec::new(),
            now_at: [(0.0, 0.0); 2],
            pointing: [0.0; 2],
            asked: Vec::new(),
            speaking: None,
            spoken: Vec::new(),
            written: 0.0,
            levels: None,
            lead_said: None,
            flown: Flown::default(),
            lead: V3::ZERO,
            ways: Default::default(),
            turned_at: [None; 2],
        }
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        let Some(runway) = self.runway else { return };
        let (law, map) = (flight.jet.law, b.mission.map);
        *self = Trail { from: self.from, ..Trail::new(self.rules, b.mission) };
        b.speech.hush();
        b.cues.push(Cue::Pass(0));
        if self.from == From::HisTurn {
            return self.begin_in_the_climb(flight, &runway);
        }
        let stand = |along: f64, cross: f64| {
            let mut f = Flight::from(Begin::Runway, law, &runway, map);
            let to = runway.point(60.0 + along, cross);
            (f.jet.pos.x, f.jet.pos.z) = (to.x, to.z);
            f
        };
        let mut him = stand(APART + GONE.2, -ASIDE);
        him.jet.vel = runway.forward() * GONE.1;
        him.rollout = Some(Rollout::new(&him.jet, None));
        self.lead_rolls = Some(-GONE.0);
        let out = Order::Depart { heading: to_deg(runway.heading), height: 20_000.0 * FT, knots: self.rules.knots };
        *flight = stand(0.0, ASIDE);
        flight.damp = b.mission.start.damp;
        flight.wing = Wing::of(vec![Friend::new(LEAD, Body::Flight(Box::new(him)), vec![Order::TakeOff, out])]);
    }

    /// The leader is about to turn, and the player is where he would be if he had gone when he should have.
    fn begin_in_the_climb(&mut self, flight: &mut Flight, runway: &Runway) {
        let (law, way) = (flight.jet.law, V3::from_heading(runway.heading, guns_core::math::atan2(CLIMB, 1.0)));
        let along = 0.5 * runway.length + TURNS.1 * NM - SHORT;
        let apart = self.rules.interval * self.rules.knots * KT * 1.05;
        let put = |along: f64, up: f64| Flight::begin(law, runway.point(along, 0.0) + V3::UP * up, way, self.rules.knots * KT);
        let him = put(along, CLIMBED);
        let damp = flight.damp;
        *flight = put(along - apart, CLIMBED - apart * CLIMB);
        flight.damp = damp;
        let on = Order::Depart { heading: to_deg(runway.heading), height: 20_000.0 * FT, knots: self.rules.knots };
        flight.wing = Wing::of(vec![Friend::new(LEAD, Body::Flight(Box::new(him)), vec![on])]);
        (self.lead_rolls, self.rolls) = (Some(-60.0), Some(-60.0 + self.rules.interval));
        // He has been cleared, and it was a while ago.
        self.done.cleared = true;
    }

    /// Again, from as near as makes sense: before the turn, once that has been seen.
    pub fn again(&mut self) {
        self.from = if self.lead_turns.is_some() { From::HisTurn } else { self.from };
    }

    /// Once a picture: say what there is to say.
    pub fn pass_time(&mut self, b: &mut Base, career: &mut Career) {
        // The numbers are read off as the line begins, which may be a while after it was asked for.
        let begun = b.speech.showing().map(|(line, _)| line.text);
        if begun != self.speaking {
            self.speaking = begun;
            if let Some((moment, text)) = begun.and_then(|text| self.asked.iter().find(|(_, t)| *t == text)).copied() {
                self.read_off(moment, text);
            }
        }
        for moment in std::mem::take(&mut self.says) {
            let Some(line) = career.words.say(moment, &[]) else { continue };
            self.asked.retain(|(m, _)| *m != moment);
            self.asked.push((moment, line.text));
            b.speech.say(Some(line));
        }
        if b.stage == Stage::Fly && self.over.is_some_and(|t| self.now - t > AFTER) && b.speech.is_quiet() {
            b.to(Stage::Done);
        }
    }

    fn read_off(&mut self, moment: &'static str, text: &'static str) {
        let theirs = moment.starts_with("trail.lead");
        let (height, miles) = self.now_at[usize::from(theirs)];
        let (level, other) = self.levels.unwrap_or_default();
        // Whoever is turning says what he is turning to.
        let turning = matches!(moment, "trail.lead-turning" | "trail.turning");
        let heading = if turning { self.rules.radial } else { self.compass(self.pointing[usize::from(theirs)]) };
        let heading = (heading / 10.0).round() as u32 * 10;
        // The five thousand that he has just gone through.
        let height = (height / 5_000.0).floor() as u32 * 5;
        let numbers = Numbers { heading: if heading == 0 { 360 } else { heading }, height, miles: miles.round() as u32, level, other };
        if matches!(moment, "trail.lead-turning" | "trail.lead-height") {
            self.lead_said = Some(numbers.miles);
        }
        self.spoken.retain(|(t, _)| *t != text);
        self.spoken.push((text, numbers));
    }

    /// A line with its numbers in it, as they were when it was said.
    pub fn filled(&self, text: &'static str) -> String {
        let n = self.spoken.iter().find(|(t, _)| *t == text).map(|(_, n)| *n).unwrap_or_default();
        text.replace("{height}", &thousands(n.height))
            .replace("{miles} miles", &if n.miles == 1 { "one mile".into() } else { format!("{} miles", words(n.miles)) })
            .replace("{heading}", &[100, 10, 1].map(|of| words(n.heading / of % 10)).join(" "))
            .replace("{level}", &thousands(n.level))
            .replace("{other}", &thousands(n.other))
            .replace("{low}", &thousands(n.level.min(n.other)))
            .replace("{high}", &thousands(n.level.max(n.other)))
    }

    /// The player's own stick. The wheels are looked after, and nothing goes past the limits.
    pub fn hands(&self, intent: Intent, flight: &Flight) -> Intent {
        if self.over.is_some_and(|t| self.now - t > AFTER) {
            let jet = &flight.jet;
            return Intent::Stick(crate::mission::held::level(jet, jet.pos.y, crate::mission::held::toward(jet, self.out(), 30.0), self.rules.knots));
        }
        match intent {
            Intent::Hands(c) => Intent::Hands(Controls { wheels_free: true, override_limit: false, power_free: false, ..c }),
            other => other,
        }
    }

    fn field(&self) -> V3 {
        self.runway.map_or(V3::ZERO, |r| r.point(0.5 * r.length, 0.0))
    }
    fn miles(&self, at: V3) -> f64 {
        (at - self.field()).flat().length() / NM
    }
    /// True heading of the way out, radians.
    fn out(&self) -> f64 {
        deg(self.rules.radial + self.variation)
    }
    /// A true heading as the compass has it, degrees.
    pub fn compass(&self, heading: f64) -> f64 {
        (to_deg(heading) - self.variation).rem_euclid(360.0)
    }

    /// Seconds since his leader went, and since he turned.
    pub fn since_lead_rolled(&self) -> Option<f64> {
        self.lead_rolls.map(|t| self.now - t)
    }
    pub fn since_lead_turned(&self) -> Option<f64> {
        self.lead_turns.map(|t| self.now - t)
    }
    pub fn has_rolled(&self) -> bool {
        self.rolls.is_some()
    }
    pub fn has_turned(&self) -> bool {
        self.turns.is_some()
    }
    pub fn is_tied(&self) -> bool {
        self.done.tied || self.done.visual
    }
    /// What there is to say now.
    pub fn due(&self) -> Option<Call> {
        self.due.map(|(call, _)| call)
    }
    /// On the way out, or near enough.
    pub fn is_out(&self, heading: f64) -> bool {
        wrap_pi(heading - self.out()).abs() < deg(6.0)
    }
    /// They have seen each other, or it is over: how long ago.
    pub fn seen_him(&self) -> Option<f64> {
        self.over.map(|t| self.now - t)
    }
    pub fn miles_out(&self, at: V3) -> f64 {
        self.miles(at)
    }

    /// The player presses to talk. Nothing is said when there is nothing to say.
    pub fn talk(&mut self) {
        let Some((call, _)) = self.due.take() else { return };
        self.flown.calls.0 += 1;
        self.says.push(call.moment());
        match call {
            Call::Ahead => {
                self.done.ahead = true;
                self.levels = Some(arranged(self.now_at[0].0, self.now_at[1].0));
                self.says.extend(["trail.lead-ahead", "trail.block"]);
            }
            Call::Visual => {
                // He is in front, and may as well stay there.
                self.says.push(if self.done.ahead { "trail.press" } else { "trail.rejoin" });
                self.over = Some(self.now);
            }
            _ => {}
        }
    }

    fn ask(&mut self, call: Call) {
        self.flown.calls.1 += 1;
        self.due = Some((call, 0.0));
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame) {
        if b.stage != Stage::Fly || !frame.player.alive {
            return;
        }
        self.now += DT;
        let Some(runway) = self.runway else { return };
        let me = &flight.jet;
        let (my_pos, my_vel, my_bank, knots) = (me.pos, me.vel, me.lift_bank(), me.cas() / KT);
        // What the compass says, which in a wind is not quite the way he goes.
        let me_nose = me.att.forward().heading();
        let on_wheels = flight.rollout.is_some();
        let Some(him) = flight.wing.friends.iter_mut().find(|f| f.id == LEAD) else { return };
        let lead = him.spot();
        let (ground, field) = (runway.threshold.y, runway.point(0.5 * runway.length, 0.0));

        // The runway.
        if self.lead_rolls.is_none() && lead.vel.length() > 2.0 {
            self.lead_rolls = Some(self.now);
        }
        if self.rolls.is_none() && my_vel.length() > 2.0 {
            self.rolls = Some(self.now);
            self.flown.interval = self.lead_rolls.map(|t| self.now - t);
        }

        // He turns, and goes up to where he said.
        let out = to_deg(self.out());
        if self.lead_turns.is_none() && lead.pos.y > ground + TURNS.0 && (lead.pos - field).flat().length() > TURNS.1 * NM {
            self.lead_turns = Some(self.now);
            self.turned_at[0] = Some(self.ways[0].len());
            him.orders = vec![Order::Depart { heading: out, height: 20_000.0 * FT, knots: self.rules.knots }];
        }
        if let (Some((_, other)), true) = (self.levels, matches!(him.doing(), Order::Depart { height, .. } if height > 19_000.0 * FT)) {
            him.orders = vec![Order::Depart { heading: out, height: f64::from(other) * 1_000.0 * FT, knots: self.rules.knots }];
        }

        // The player, against the rules.
        let bank = to_deg(my_bank);
        let up = !on_wheels && my_pos.y > ground + 60.0;
        if up {
            self.flown.bank = self.flown.bank.max(bank.abs());
        }
        let turned = wrap_pi(my_vel.heading() - runway.heading);
        if bank.abs() < 8.0 {
            self.level = (self.now, self.ways[1].len());
        }
        if self.turns.is_none() && up && turned.abs() > deg(3.0) && bank.abs() > 8.0 {
            self.turns = Some(self.level.0);
            self.turned_at[1] = Some(self.level.1);
        }
        if let (Some(his), Some(mine), None) = (self.lead_turns, self.turns, self.flown.turned) {
            self.flown.turned = Some(mine - his);
        }
        self.fast |= up && knots > self.rules.knots - 8.0;
        if self.fast && self.levels.is_none() && self.over.is_none() {
            let (least, most) = self.flown.knots.unwrap_or((knots, knots));
            self.flown.knots = Some((least.min(knots), most.max(knots)));
        }

        let way = V3::from_heading(self.out(), 0.0);
        let to_him = lead.pos - my_pos;
        let (behind, left) = (to_him.dot(way), to_him.dot(V3::UP.cross(way)));
        let both_out = self.is_out(my_vel.heading()) && self.is_out(lead.vel.heading()) && self.turns.is_some();
        if (both_out || self.done.visual) && self.flown.behind.is_none() {
            self.flown.behind = Some((behind, left));
        }
        if up && my_pos.y > ground + 500.0 * FT && !self.is_tied() {
            let height = to_him.y.abs();
            self.flown.apart = Some(self.flown.apart.map_or(height, |a| a.min(height)));
        }

        // His sensors have him when he is in front, near enough, and going the same way.
        let nose = my_vel.unit_or(way);
        let shows = both_out && to_him.unit_or(way).dot(nose) > guns_core::math::cos(deg(30.0)) && to_him.length() < 6.0 * NM;
        self.seen = if shows { self.seen + DT } else { 0.0 };
        let top = self.rules.cloud[1] + 20.0;
        self.on_top = if my_pos.y > top && lead.pos.y > top { self.on_top + DT } else { 0.0 };
        let in_sight = self.on_top > 2.5 && to_him.unit_or(way).dot(nose) > guns_core::math::cos(deg(110.0)) && to_him.length() < 9.0 * NM;
        let in_front = self.turns.is_some() && self.is_out(lead.vel.heading()) && wrap_pi(my_vel.heading() - self.out()).abs() < deg(45.0) && behind < -150.0;

        // What each of them has to say about it.
        let feet = |y: f64| y / FT;
        if let Some((_, age)) = &mut self.due {
            *age += DT;
            // He can see him, whether he says so or not.
            if *age > WAITS && self.due.take().is_some_and(|(call, _)| call == Call::Visual) {
                self.over = Some(self.now);
            }
        }
        let quiet = self.done.tied || self.done.visual;
        let first = |done: &mut bool, now: bool| now && !std::mem::replace(done, true);
        let d = &mut self.done;
        if first(&mut d.cleared, self.now > 0.8) {
            self.says.push("trail.cleared");
        }
        if first(&mut d.lead_turned, self.lead_turns.is_some()) {
            self.says.push("trail.lead-turning");
        }
        let passes = first(&mut d.lead_five, feet(lead.pos.y) > 5_000.0) || first(&mut d.lead_ten, feet(lead.pos.y) > 10_000.0);
        if passes && !quiet && self.levels.is_none() {
            self.says.push("trail.lead-height");
        }
        let ahead = in_front && !d.ahead;
        let mut call = None;
        if first(&mut d.negative, up && my_pos.y > ground + 120.0) {
            call = Some(Call::Negative);
        }
        if first(&mut d.turning, self.turns.is_some()) {
            call = Some(Call::Turning);
        }
        if first(&mut d.five, feet(my_pos.y) > 5_000.0) {
            call = Some(if ahead { Call::Ahead } else { Call::Five });
        }
        if first(&mut d.ten, feet(my_pos.y) > 10_000.0) && self.levels.is_none() {
            call = Some(if ahead { Call::Ahead } else { Call::Ten });
        }
        call = call.filter(|_| !quiet);
        if first(&mut d.tied, self.seen > 4.0 && !quiet && self.due.is_none() && call.is_none() && self.levels.is_none()) {
            call = Some(Call::Tied);
        }
        if first(&mut d.visual, in_sight && self.due.is_none() && call.is_none()) {
            call = Some(Call::Visual);
        }
        if let Some(call) = call {
            self.ask(call);
        }
        self.lead = lead.pos;
        self.pointing = [me_nose, lead.att.forward().heading()];
        self.now_at = [my_pos, lead.pos].map(|at| (feet(at.y), self.miles(at)));
        if self.now - self.written > EVERY {
            self.written = self.now;
            for (way, at) in self.ways.iter_mut().zip([lead.pos, my_pos]) {
                way.push([at.x as f32, at.z as f32]);
            }
        }
        if self.over.is_none() && self.due.is_none() && (self.on_top > LOOKS || self.now > LONGEST) {
            self.over = Some(self.now - AFTER);
        }
        if up {
            b.record.lowest = b.record.lowest.min(frame.player.agl);
        }
    }
}

/// Thousands of feet for the one behind to stay at and for his leader, a thousand apart, so that neither goes through
/// the other's height: from theirs now, in feet.
fn arranged(mine: f64, his: f64) -> (u32, u32) {
    let level = ((mine / 1_000.0).ceil() as u32).max(11);
    (level, if his >= mine { level.max((his / 1_000.0).ceil() as u32 - 1) + 1 } else { level - 1 })
}

/// A height over the radio: "five thousand", "one two thousand".
fn thousands(n: u32) -> String {
    let digit = |d: u32| words(d);
    if n < 10 { format!("{} thousand", digit(n)) } else { format!("{} {} thousand", digit(n / 10), digit(n % 10)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neither_goes_through_the_others_height() {
        for (mine, his) in [(9_900.0, 12_300.0), (9_900.0, 8_000.0), (6_000.0, 7_500.0), (12_400.0, 13_900.0), (12_400.0, 9_000.0)] {
            let (level, other) = arranged(mine, his);
            assert!(level.abs_diff(other) >= 1 && f64::from(level) * 1_000.0 >= mine, "{mine} {his}: {level} {other}");
            assert_eq!(his >= mine, other > level);
        }
        assert_eq!((thousands(11), thousands(5), thousands(20)), ("one one thousand".into(), "five thousand".into(), "two zero thousand".into()));
    }
}
