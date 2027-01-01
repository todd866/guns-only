//! The rules of a push: be over a place at a second, with the rest of the sky.
//!
//! Everybody else is waiting in turns of their own, and has timed them, as people who do this for a living
//! do: whatever is said on the radio, they come out of the turn pointing the right way as the second hand
//! gets to the top. So their turns are worked out backwards from the picture they make at that moment.
//!
//! The player has a heading and a throttle. Time is distance: whoever is early has to go a longer way.

use crate::career::Career;
use crate::flight::{Flight, Intent, PLAYER};
use crate::help::Lean;
use crate::land::Land;
use crate::mission::held::{self, Held, LEAN};
use crate::mission::list::{Group, Rendezvous};
use crate::mission::run::{Base, Cue, Stage};
use crate::wing::{Body, Friend, Order, Place, Rail, Wing};
use guns_core::math::{G0, approach, acos, atan2, cos, lerp, ramp, sin, smoothstep, tan, wrap_pi, wrap_tau};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{DT, Frame, JetFrame, JetId, Quat, V3, v3};
use guns_flight::{Jet, Power, Stick};
use guns_render::{Camera, TrailPoint};
use std::collections::VecDeque;

/// Numbers of the three who fly with the player, and the first of everybody else.
const FLIGHT: [u32; 3] = [2, 3, 4];
const OTHERS: u32 = 10;

/// Their places beside him: his leader on the right, close enough to see him look across, and far enough out and back to
/// get out of the way when he turns hard.
const BESIDE: [Place; 3] =
    [Place { right: 31.0, up: -4.0, ahead: -22.0 }, Place { right: -31.0, up: -4.0, ahead: -22.0 }, Place { right: 60.0, up: -8.0, ahead: -44.0 }];

/// What the throttle spans, knots.
const PACE: (f64, f64) = (240.0, 390.0);
/// Bank of an ordinary turn made with a stick, degrees.
const BY_HAND: f64 = 61.0;
/// Bank of the turn that the flight makes as everybody goes.
const HARD: f64 = 70.0;
/// Lever of a leader in a hurry: lit, with something in hand for those who have
/// to stay with him. Seconds after everybody goes that he lights it: until then they go by.
const LEADING: f64 = 1.16;
const LIGHTS: f64 = 6.6;

/// Seconds after the beginning that anybody speaks, and that the player is told he is early.
const HOW: f64 = 7.0;
const TELL: f64 = 34.0;
/// Early by more than this at that time, he is told.
const EARLY: f64 = 14.0;
/// Seconds out that nobody will notice; that somebody else is moved for; and beyond that his leader takes it.
const NEAR_ENOUGH: f64 = 4.0;
const MOVABLE: f64 = 26.0;
/// Seconds before the time at which that is decided, and then at which the player is over the place again.
const DECIDE: f64 = 17.0;
const HIDDEN: f64 = 12.4;
const PLACED: f64 = 11.4;
/// How long everybody looks at it, and when it is over.
const LOOK: f64 = 9.5;
const OVER: f64 = 12.5;
/// When those behind him begin to come past, and how much quicker, knots.
const PAST: f64 = 2.9;
const PASSING: f64 = 260.0;

/// Seconds between points on a trail, how many it has, and where behind the aircraft it begins.
const APART: f64 = 0.8;
const POINTS: usize = 76;

/// Somebody else in the sky, and how he waits.
struct Waiting {
    id: JetId,
    group: usize,
    /// Middle of his turn, how far out he is, and where round it he is at the time.
    middle: V3,
    radius: f64,
    round: f64,
}

struct Trail {
    id: JetId,
    /// Where he was, the latest first, and when.
    points: VecDeque<(V3, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lead {
    Players,
    /// The leader has taken it, and is turning hard for the place.
    Taken,
    Given,
}

#[derive(Clone, Copy, Debug, Default)]
struct Told {
    how: bool,
    fine: bool,
    early: bool,
    turned: bool,
    back: bool,
    there: bool,
    watch: u8,
    breath: bool,
    moved: bool,
    after: bool,
}

pub struct Push {
    pub meeting: Rendezvous,
    place: V3,
    /// Seconds that the player's watch is ahead of everybody's. Behind when less than nothing.
    pub watch_error: f64,
    /// Seconds since the beginning.
    now: f64,
    held: Held,
    told: Told,
    lead: Lead,
    /// When the player was nearest to the place, and how near.
    nearest: (f64, f64),
    /// Seconds late, once it is known.
    pub late: Option<f64>,
    trails: Vec<Trail>,
    sampled: f64,
    camera: f64,
    /// Knots that everybody goes at.
    usual: f64,
    /// Bank of the player's turns, degrees: with a stick they are tighter than a lean, and he is told to come
    /// back that much later.
    turns: f64,
    /// The jet has been put somewhere else since anybody asked.
    jumped: bool,
}

/// How fast the word seems to run through the sky, metres a second.
const RIPPLE: f64 = 7_000.0;

impl Push {
    pub fn new(meeting: Rendezvous, land: &dyn Land) -> Push {
        let mut push = Push {
            place: V3::ZERO,
            watch_error: meeting.watch_error,
            now: 0.0,
            held: Held::new(300.0, PACE),
            told: Told::default(),
            lead: Lead::Players,
            nearest: (0.0, f64::MAX),
            late: None,
            trails: Vec::new(),
            sampled: 0.0,
            camera: 0.0,
            usual: 300.0,
            turns: LEAN,
            jumped: false,
            meeting,
        };
        push.stand(land);
        push
    }

    pub fn stand(&mut self, land: &dyn Land) {
        let [east, north] = self.meeting.over;
        self.place = v3(east, land.height(east, north), north);
    }

    /// The place on the ground.
    pub fn place(&self) -> V3 {
        self.place
    }

    /// Seconds until the time. Less than nothing afterwards.
    pub fn left(&self) -> f64 {
        self.meeting.wait - self.now
    }

    /// Seconds after midnight, really and by the player's watch.
    pub fn clock(&self) -> f64 {
        self.meeting.due - self.left()
    }
    pub fn watch(&self) -> f64 {
        self.clock() + self.watch_error
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        (self.now, self.lead, self.late, self.camera) = (0.0, Lead::Players, None, 0.0);
        (self.told, self.nearest) = (Told::default(), (0.0, f64::MAX));
        self.held = Held::new(b.mission.start.knots, PACE);
        self.usual = b.mission.start.knots;
        let mut friends = beside(&flight.jet);
        self.trails.clear();
        let mut id = OTHERS;
        for (g, group) in self.meeting.others.iter().enumerate() {
            for (k, w) in waiting(group, g, self.place, &self.meeting, &mut id).into_iter().enumerate() {
                friends.push(match group.follow {
                    Some(first) => follower(&flight.jet, w.id, first, k as u32),
                    None => self.friend(group, &w),
                });
                if group.trail {
                    let points = (0..POINTS).map(|i| i as f64 * APART).map(|t| (w.at(self.left() + t, group), -t)).collect();
                    self.trails.push(Trail { id: w.id, points });
                }
            }
        }
        self.sampled = 0.0;
        flight.wing = Wing::of(friends);
        if !self.told.how && !b.first_go {
            // They have heard the pleasantries.
            (self.told.how, self.told.fine) = (true, true);
        }
        b.cues.push(Cue::Pass(0));
    }

    fn friend(&self, group: &Group, w: &Waiting) -> Friend {
        let (pos, vel) = (w.at(self.left(), group), w.velocity(self.left(), group));
        let bank = atan2(vel.length_sq(), G0 * w.radius);
        let rail = Rail::circling(pos, vel, bank);
        let mut f = Friend::new(w.id, Body::Rail(rail), vec![Order::Turn { bank: to_deg(bank), knots: vel.length() / KT }]);
        f.kind = group.kind;
        debug_assert!(w.group < self.meeting.others.len());
        f
    }

    /// Seconds to the place at the speed the jet has now, by the shortest way from the way it is going.
    fn arrival(&self, pos: V3, vel: V3) -> f64 {
        let speed = vel.flat().length().max(50.0);
        let radius = speed * speed / (G0 * tan(deg(LEAN)));
        let ahead = vel.flat().unit_or(V3::FORWARD);
        let to = (self.place - pos).flat();
        // Round one side or the other until it points there, and then straight.
        let way = |side: f64| {
            let right = V3::UP.cross(ahead) * side;
            let from = to - right * radius;
            let far = from.length();
            if far <= radius {
                return f64::MAX;
            }
            let straight = (far * far - radius * radius).sqrt();
            // Angles about the middle of the turn, the way the turn goes.
            let to_place = wrap_tau(side * (from.heading() - (-right).heading()));
            let leaves = acos(radius / far);
            wrap_tau(to_place - leaves + 1e-9) * radius + straight
        };
        way(1.0).min(way(-1.0)).min(1e6) / speed
    }

    /// Seconds to the place in a straight line at this speed, which is what a clock on the glass can say.
    pub fn at_this_speed(&self, jet: &JetFrame) -> f64 {
        (self.place - jet.pos).flat().length() / jet.vel.flat().length().max(50.0)
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame) {
        let before = self.left();
        self.now += DT;
        let left = self.left();
        let jet = &flight.jet;
        b.record.lowest = b.record.lowest.min(frame.player.agl);
        let far = (self.place - jet.pos).flat().length();
        if far < self.nearest.1 && left > 0.0 {
            self.nearest = (self.now, far);
        }
        let crossed = |at: f64| before > at && left <= at;
        if crossed(DECIDE) && self.error(jet.pos, jet.vel).abs() > MOVABLE {
            self.lead = Lead::Taken;
            b.record.note("led");
        }
        if crossed(PLACED) && self.lead == Lead::Taken {
            self.put_there(flight, left);
            (self.lead, self.jumped) = (Lead::Given, true);
        }
        if crossed(1.1) {
            b.cues.push(Cue::Breath);
        }
        if crossed(0.0) {
            self.everyone_goes(b, flight);
        }
        if left > -OVER && self.now - self.sampled >= APART {
            self.sampled = self.now;
            for t in &mut self.trails {
                if let Some(f) = flight.wing.friend(t.id) {
                    t.points.pop_back();
                    t.points.push_front((f.spot().pos, self.now));
                }
            }
        }
        // The point at the aircraft itself moves with it.
        for t in &mut self.trails {
            if let (Some(f), Some(p)) = (flight.wing.friend(t.id), t.points.front_mut()) {
                *p = (f.spot().pos, self.now);
            }
        }
    }

    /// Seconds late if he goes there now. Early is less than nothing. Whoever has been there has been there.
    fn error(&self, pos: V3, vel: V3) -> f64 {
        let to = (self.place - pos).flat();
        if to.length() < 1_500.0 {
            // As good as over it: how far past or short.
            to.dot(vel.flat().unit_or(V3::FORWARD)) / vel.flat().length().max(50.0) - self.left()
        } else if self.nearest.1 < 900.0 {
            self.nearest.0 - self.meeting.wait
        } else {
            // Close to it he may no longer be able to turn onto it, and pass a little to one side. That will do.
            let aside = wrap_pi(to.heading() - vel.heading()).abs();
            let there = if aside < deg(40.0) && to.length() < 5_000.0 { to.length() / vel.flat().length().max(50.0) } else { self.arrival(pos, vel) };
            there - self.left()
        }
    }

    fn everyone_goes(&mut self, b: &mut Base, flight: &mut Flight) {
        let late = if self.lead == Lead::Given { 0.0 } else { self.error(flight.jet.pos, flight.jet.vel) };
        self.late = Some(late);
        b.record.late = Some(late);
        // His own three hold on to him harder than on the way in.
        for (id, place) in FLIGHT.iter().zip(BESIDE) {
            flight.wing.order(JetId(*id), Order::Find { place });
        }
        let heading = self.meeting.heading;
        let mut first = OTHERS;
        for group in self.meeting.others {
            let last = first + group.many;
            if let Some(place) = group.follow {
                // They come round with him, and then past.
                let order = Order::Go { heading, height: self.meeting.height + place.up, knots: flight.jet.vel.length() / KT + PASSING };
                let when = PAST - 0.006 * place.ahead;
                flight.wing.order_ripple(first..last, order, |_| when);
                first = last;
                continue;
            }
            let order = Order::Go { heading, height: self.meeting.height + group.high + 60.0, knots: group.speed / KT + if group.kind.is_heavy() { 25.0 } else { 130.0 } };
            // It runs out from the nearest, up through the layers, and the furthest have lit up within a second.
            let me = flight.jet.pos;
            flight.wing.order_ripple(first..last, order, |at| ((at - me).length() / RIPPLE).min(0.9));
            first = last;
        }
        if !b.record.notes.contains(&"led") {
            b.record.note(match (late.abs(), self.told.early) {
                (e, false) if e <= NEAR_ENOUGH => "alone",
                (e, _) if e <= NEAR_ENOUGH * 1.5 => "told",
                _ => "moved",
            });
        }
        b.cues.push(Cue::Everyone);
    }

    /// Four hard seconds later, and nobody says how.
    fn put_there(&self, flight: &mut Flight, left: f64) {
        let way = V3::from_heading(deg(self.meeting.way_in), 0.0);
        let speed = flight.jet.vel.flat().length();
        let pos = self.place - way * (speed * left);
        let pos = v3(pos.x, self.meeting.height, pos.z);
        let law = flight.jet.law;
        flight.jet = Flight::begin(law, pos, way, self.held.pace * KT).jet;
        let crowd = flight.wing.friends.split_off(FLIGHT.len());
        flight.wing.friends = beside(&flight.jet);
        flight.wing.friends.extend(crowd);
        for (group, first) in self.meeting.others.iter().zip(firsts(self.meeting.others)) {
            let Some(place) = group.follow else { continue };
            for f in flight.wing.friends.iter_mut().filter(|f| (first..first + group.many).contains(&f.id.0)) {
                *f = follower(&flight.jet, f.id, place, f.id.0 - first);
            }
        }
    }

    pub fn pass_time(&mut self, b: &mut Base, dt: f64, frame: &Frame, career: &mut Career) {
        let left = self.left();
        let jet = &frame.player;
        let aside = wrap_pi((self.place - jet.pos).heading() - jet.vel.heading()).abs();
        self.camera = if self.is_moment() { (self.camera + dt / 1.6).min(1.0) } else { 0.0 };
        if b.stage != Stage::Fly {
            return;
        }
        // What a clock says, and how long it takes from the way he is pointing.
        let early = left - self.at_this_speed(jet);
        let back = self.now + self.way_back(jet);
        let error = self.error(jet.pos, jet.vel);
        let words = &mut career.words;
        let t = &mut self.told;
        if self.lead == Lead::Taken {
            if !std::mem::replace(&mut t.moved, true) {
                b.speech.cut_in(words.say("push.lead", &[]));
            }
            return;
        }
        if !t.how && self.now > HOW {
            t.how = true;
            b.speech.say(words.say("push.how", &[]));
            b.speech.say(words.say("push.fine", &[]));
        }
        if aside > deg(30.0) && left > 25.0 && !t.turned {
            t.turned = true;
        }
        if !t.early && !t.turned && self.now > TELL && early > EARLY {
            t.early = true;
            b.speech.cut_in(words.say("push.early", &[]));
        }
        // Time to come back when the way back takes all that is left, less what a person takes to act on it.
        if t.turned && !t.back && aside > deg(25.0) && back > self.meeting.wait - 1.2 && left > 12.0 {
            t.back = true;
            // He needs telling only if he has not begun.
            if self.held.lean.abs() < 0.3 {
                t.early = true;
                b.speech.cut_in(words.say("push.back", &[]));
            }
        }
        if t.turned && !t.there && aside < deg(6.0) && left > 8.0 && (early.abs() < 12.0 || t.back) {
            t.there = true;
            if t.early {
                b.speech.cut_in(words.say("push.there", &[]));
            }
        }
        if self.watch_error < -4.0 && left < 48.0 && b.speech.is_quiet() && t.watch < 1 && left > 26.0 {
            t.watch = 1;
            for moment in ["push.watch", "push.watch-says", "push.watch-so"] {
                b.speech.say(words.say(moment, &[]));
            }
        }
        if !t.moved && (4.0..12.0).contains(&left) && aside < deg(30.0) && error.abs() > NEAR_ENOUGH * 1.6 && self.lead == Lead::Players {
            t.moved = true;
            b.speech.cut_in(words.say("push.moved", &[]));
        }
        if left <= 0.0 && !t.breath {
            t.breath = true;
            b.speech.cut_in(words.say("push.go", &[]));
        }
        if left < -LOOK && !t.after {
            t.after = true;
            let how = b.record.notes.iter().find(|n| matches!(**n, "alone" | "told" | "moved" | "led")).copied().unwrap_or("told");
            b.speech.say(words.say("push.after", &[how]));
        }
        if left < -OVER {
            self.finish(b, career);
        }
    }

    /// Seconds back to the place from where a picture shows the jet, turning as hard as two controls allow.
    fn way_back(&self, jet: &JetFrame) -> f64 {
        // The wind is not the same on the way back.
        let to = (self.place - jet.pos).flat().unit_or(V3::FORWARD);
        let speed = (jet.tas + guns_flight::steady_wind(jet.pos).dot(to)).max(50.0);
        let aside = wrap_pi((self.place - jet.pos).heading() - jet.vel.heading()).abs();
        let turn = G0 * tan(deg(self.turns)) / speed;
        // Rolling in and out takes time that a circle does not know about.
        let rolling = 2.2 * ramp(aside, 0.1, 0.8);
        let radius = speed / turn;
        let far = (self.place - jet.pos).flat().length();
        let around = radius * aside;
        let cut = radius * 2.0 * sin((aside * 0.5).min(1.5)) * cos(aside * 0.5);
        (around + (far - cut).max(0.0)) / speed + rolling
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let r = &mut b.record;
        let late = r.late.unwrap_or(0.0).abs();
        r.score = (100.0 - (late - 0.5).max(0.0) * 3.0).max(0.0) - if r.notes.contains(&"told") || self.told.early { 12.0 } else { 0.0 };
        if r.notes.contains(&"led") {
            r.score = 10.0;
        }
        r.score = r.score.clamp(0.0, 100.0);
        let hands = usize::from(b.remote);
        r.medal = b.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(b.mission.id, hands, r.score);
        b.to(Stage::Done);
    }

    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, dt: f64) -> Intent {
        let jet = &flight.jet;
        let height = self.meeting.height;
        self.turns = if helped { LEAN } else { BY_HAND };
        let level = |bank: f64, knots: f64| held::level(jet, height, bank, knots);
        let toward = |heading: f64, most: f64| held::toward(jet, heading, most);
        if self.lead == Lead::Taken {
            // Not a turn anybody would call gentle.
            let aside = wrap_pi((self.place - jet.pos).heading() - jet.vel.heading());
            return Intent::Lean(Lean { right: (4.0 * aside).clamp(-1.0, 1.0), pull: 0.55 * (4.0 * aside.abs()).min(1.0), power: 1.0, speed: self.held.pace * KT });
        }
        if self.is_moment() {
            // Steady until the word, and then round with everybody, as hard as it takes to be one of them.
            if !helped {
                // Everybody has timed it for the same speed.
                self.held.pace = approach(self.held.pace, self.usual, 22.0 * dt);
            }
            if self.left() > 0.0 {
                return Intent::Stick(level(0.0, self.held.pace));
            }
            let bank = toward(deg(self.meeting.heading), HARD);
            let up = cos(jet.lift_bank()).max(0.2);
            let climb = ((height - jet.pos.y) / 900.0).clamp(-0.05, 0.05) - jet.vel.elevation();
            let g = ((1.0 + climb * jet.tas() / G0 * 0.7) / up).clamp(0.5, 5.0);
            return Intent::Stick(Stick { g: Some(g), roll: crate::safety::roll_to(jet, bank).clamp(-0.4, 0.4), power: if -self.left() < LIGHTS { Power::Speed(self.held.pace * KT) } else { Power::Lever(LEADING) }, ..Default::default() });
        }
        if self.lead == Lead::Given {
            // Close to it, the way to it swings round, and there is nothing left to put right.
            let to = self.place - jet.pos;
            let way = if to.flat().length() < 1_500.0 { deg(self.meeting.way_in) } else { to.heading() };
            return Intent::Stick(level(toward(way, 30.0), self.held.pace));
        }
        if !helped {
            self.held.pace = jet.cas() / KT;
            return intent;
        }
        Intent::Stick(self.held.fly(&intent, jet, height, dt))
    }

    /// Speed asked for, knots.
    pub fn pace(&self) -> f64 {
        self.held.pace
    }
    pub fn is_moment(&self) -> bool {
        self.left() < 1.4
    }
    pub fn is_veiled(&self) -> bool {
        self.lead == Lead::Taken && self.left() < HIDDEN
    }
    /// Whether the jet has been put somewhere else, once.
    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jumped)
    }
    /// What has been said to him about being early: nothing, to turn away, or (true) to come back.
    pub fn is_told(&self) -> Option<bool> {
        self.told.early.then_some(self.told.back)
    }
    /// Which way he has been told to turn, -1 left or 1 right, while he is still to do it.
    pub fn turning(&self, jet: &JetFrame) -> Option<f64> {
        let to = wrap_pi((self.place - jet.pos).heading() - jet.vel.heading());
        match self.is_told()? {
            false if !self.told.turned => Some(-1.0),
            true if to.abs() > deg(8.0) && !self.told.there => Some(to.signum()),
            _ => None,
        }
    }
    pub fn is_led(&self) -> bool {
        self.lead != Lead::Players
    }

    pub fn rumble(&self) -> f32 {
        let since = -self.left();
        (smoothstep(since, 0.0, 0.5) * (1.0 - smoothstep(since, 4.5, 8.0))) as f32
    }

    /// From lower down and further back, looking up a little, with more of the sky in it.
    pub fn camera(&self, jet: &JetFrame, usual: Camera) -> Camera {
        let t = smoothstep(self.camera, 0.0, 1.0);
        if t <= 0.0 {
            return usual;
        }
        let since = (-self.left()).max(0.0);
        // Round to the way everybody goes, sooner than the jet can, so that it is seen turning in among them.
        let (from, to) = (jet.vel.heading(), deg(self.meeting.heading));
        let heading = from + wrap_pi(to - from) * smoothstep(since, 0.0, 2.6);
        let level = Quat::from_heading_pitch_bank(heading + deg(1.5) * t, deg(5.0), 0.0);
        let shake = f64::from(self.rumble()) * 0.0022;
        let shaken = level * Quat::from_heading_pitch_bank(shake * sin(since * 61.0), shake * sin(since * 83.0 + 1.0), 0.0);
        // Through a longer lens from further back, which stands everybody close behind one another.
        let back = smoothstep(since, 0.0, 3.4);
        let eye = jet.pos + level.rotate(v3(-4.0, -5.0, lerp(-36.0, -98.0, back)));
        Camera { eye: usual.eye.lerp(eye, t), att: usual.att.nlerp(shaken, t), fov_y: lerp(usual.fov_y, deg(lerp(60.0, 29.0, back)), t), near: usual.near }
    }

    pub fn trails(&self) -> impl Iterator<Item = TrailPoint> {
        let now = self.now;
        self.trails.iter().flat_map(move |t| {
            let last = t.points.len() - 1;
            t.points.iter().enumerate().map(move |(i, (at, when))| TrailPoint { at: *at, age: (now - when) as f32, thick: if i < last { 1.0 } else { 0.0 } })
        })
    }
}

/// The number of the first of each group.
fn firsts(groups: &[Group]) -> impl Iterator<Item = u32> {
    groups.iter().scan(OTHERS, |next, g| Some(std::mem::replace(next, *next + g.many)))
}

/// One of those who come in behind him.
fn follower(jet: &Jet, id: JetId, first: Place, k: u32) -> Friend {
    let way = jet.vel.flat().unit_or(V3::FORWARD);
    let s = seat(k, false);
    let place = Place { right: first.right + s.x, up: first.up + s.y, ahead: first.ahead + s.z };
    let pos = jet.pos + V3::UP.cross(way) * place.right + V3::UP * place.up + way * place.ahead;
    // They come close by, so they fly: only those whom nobody will ever be near go on rails.
    let flight = Flight::begin(jet.law, pos, jet.vel.unit_or(way), jet.cas());
    Friend::new(id, Body::Flight(Box::new(flight)), vec![Order::With { lead: PLAYER, place }])
}

/// The three who fly with him.
fn beside(jet: &Jet) -> Vec<Friend> {
    let way = jet.vel.flat().unit_or(V3::FORWARD);
    let right = V3::UP.cross(way);
    let place = |p: &Place| jet.pos + right * p.right + V3::UP * p.up + way * p.ahead;
    (FLIGHT.iter().zip(&BESIDE))
        .map(|(id, p)| {
            let flight = Flight::begin(jet.law, place(p), jet.vel.unit_or(way), jet.cas());
            Friend::new(JetId(*id), Body::Flight(Box::new(flight)), vec![Order::With { lead: PLAYER, place: *p }])
        })
        .collect()
}

/// Members of a group beside its first: two pairs, loosely, or one behind another for the big ones.
fn seat(k: u32, heavy: bool) -> V3 {
    if heavy {
        return v3(-130.0 * f64::from(k), 35.0 * f64::from(k), -420.0 * f64::from(k));
    }
    let pair = f64::from(k / 4);
    let [right, up, back] = [[0.0, 0.0, 0.0], [38.0, 4.0, 34.0], [-52.0, -6.0, 46.0], [-90.0, -2.0, 80.0]][(k % 4) as usize];
    v3(right + 260.0 * pair, up + 30.0 * pair, -back - 190.0 * pair)
}

/// Everyone in a group, from where they are to be when the time comes.
fn waiting(group: &Group, number: usize, place: V3, meeting: &Rendezvous, id: &mut u32) -> Vec<Waiting> {
    let north = deg(meeting.heading);
    let (ahead, right) = (V3::from_heading(north, 0.0), V3::UP.cross(V3::from_heading(north, 0.0)));
    let first = v3(place.x, meeting.height, place.z) + right * (group.right + meeting.among[0]) + ahead * (group.ahead + meeting.among[1]) + V3::UP * group.high;
    let radius = group.speed * group.speed / (G0 * tan(deg(group.bank)));
    let middle = first + right * radius;
    (0..group.many)
        .map(|k| {
            let s = seat(k, group.kind.is_heavy());
            let at = first + right * s.x + V3::UP * s.y + ahead * s.z;
            let out = (at - middle).flat();
            let w = Waiting { id: JetId(*id), group: number, middle: v3(middle.x, at.y, middle.z), radius: out.length(), round: out.heading() };
            *id += 1;
            w
        })
        .collect()
}

impl Waiting {
    /// How fast the whole group goes round, right-handed, rad/s.
    fn rate(group: &Group) -> f64 {
        G0 * tan(deg(group.bank)) / group.speed
    }
    /// Where he is so many seconds before the time.
    fn at(&self, before: f64, group: &Group) -> V3 {
        self.middle + V3::from_heading(self.round - Self::rate(group) * before, 0.0) * self.radius
    }
    fn velocity(&self, before: f64, group: &Group) -> V3 {
        let out = V3::from_heading(self.round - Self::rate(group) * before, 0.0);
        V3::UP.cross(out) * (Self::rate(group) * self.radius)
    }
}

/// A time of day in words, for somebody to say.
pub fn said(clock: f64) -> String {
    let all = clock.max(0.0).round() as u32;
    let (h, m, s) = (all / 3600 % 24, all / 60 % 60, all % 60);
    let hour = words(if h % 12 == 0 { 12 } else { h % 12 });
    let first = match m {
        0 => format!("{hour} o'clock"),
        1..=9 => format!("{hour} oh {}", words(m)),
        _ => format!("{hour} {}", words(m)),
    };
    let mut out = if s == 0 { first } else { format!("{first} and {} second{}", words(s), if s == 1 { "" } else { "s" }) };
    out[..1].make_ascii_uppercase();
    out
}

/// So many seconds, as somebody says it.
pub fn seconds(many: f64) -> String {
    let n = many.clamp(0.0, 59.0).round() as u32;
    format!("{} second{}", words(n), if n == 1 { "" } else { "s" })
}

/// A speed as it is said over the radio: "three fifty".
pub fn knots(speed: f64) -> String {
    let all = speed.max(0.0).round() as u32;
    let (hundreds, rest) = (all / 100, all % 100);
    let mut out = match rest {
        0 => format!("{} hundred", words(hundreds)),
        1..=9 => format!("{} oh {}", words(hundreds), words(rest)),
        _ => format!("{} {}", words(hundreds), words(rest)),
    };
    out[..1].make_ascii_uppercase();
    out
}

pub fn words(n: u32) -> String {
    const SMALL: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..=19 => SMALL[n as usize].into(),
        _ if n.is_multiple_of(10) => TENS[(n / 10) as usize % 10].into(),
        _ => format!("{}-{}", TENS[(n / 10) as usize % 10], SMALL[(n % 10) as usize]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::JetKind;

    const GROUP: Group = Group { kind: JetKind::F22, many: 4, right: -140.0, high: 6_000.0, ahead: 260.0, bank: 40.0, speed: 211.0, trail: false, follow: None };

    #[test]
    fn every_speed_can_be_said() {
        assert_eq!([350.0, 370.0, 300.0, 305.0, 299.0].map(knots), ["Three fifty", "Three seventy", "Three hundred", "Three oh five", "Two ninety-nine"]);
        for n in 0..100 {
            assert!(!words(n).is_empty() && !words(n).ends_with('-'), "{n}");
        }
    }

    #[test]
    fn they_come_out_of_the_turn_as_the_hand_gets_to_the_top() {
        let meeting = Rendezvous { heading: 350.0, ..*crate::mission::list::find("push").and_then(|m| m.task.meeting()).unwrap() };
        let mut id = 10;
        for w in waiting(&GROUP, 0, V3::ZERO, &meeting, &mut id) {
            let v = w.velocity(0.0, &GROUP);
            assert!(wrap_pi(v.heading() - deg(350.0)).abs() < deg(3.0), "{}", to_deg(v.heading()));
            assert!((w.at(1.0, &GROUP) + v - w.at(0.0, &GROUP)).length() < 5.0);
            // A quarter of a minute before, they were still far round.
            assert!(wrap_pi(w.velocity(15.0, &GROUP).heading() - deg(350.0)).abs() > deg(25.0));
        }
        assert_eq!(id, 14);
    }

    #[test]
    fn times_are_said_as_people_say_them() {
        assert_eq!(said(10.0 * 3600.0 + 59.0 * 60.0 + 10.0), "Ten fifty-nine and ten seconds");
        assert_eq!(said(11.0 * 3600.0), "Eleven o'clock");
        assert_eq!(said(11.0 * 3600.0 + 125.0), "Eleven oh two and five seconds");
    }
}
