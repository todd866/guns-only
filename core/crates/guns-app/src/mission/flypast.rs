//! The rules of a flypast: over the right tent, on the last note, with a singer who has not promised anybody
//! how long she will take.
//!
//! The speed that is asked for is worked out from the distance left and the time that she will really need, as
//! far as anybody can tell from her shoulders. Whatever happens, two jets go straight up over somebody.

use crate::career::Career;
use crate::flight::{Flight, Intent, PLAYER};
use crate::land::Land;
use crate::mission::held::Held;
use crate::mission::list::{Show, Take};
use crate::mission::run::{Base, Cue, Stage};
use crate::wing::{Body, Friend, Order, Place, Wing};
use guns_audio::anthem::{HELD as STEADY, LENGTH};
use guns_core::math::{G0, atan2, cos, sin, smoothstep};
use guns_core::units::{KT, deg};
use guns_core::{DT, Frame, JetFrame, JetId, Quat, V3, v3};
use guns_flight::{Power, Stick, f22};
use guns_render::Camera;

/// Which of the two tents it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Right,
    Wrong,
    /// Neither, by a long way.
    Nothing,
}

impl Over {
    pub fn word(self) -> &'static str {
        match self {
            Over::Right => "right-tent",
            Over::Wrong => "wrong-tent",
            Over::Nothing => "missed",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Told {
    go: bool,
    first: bool,
    little: bool,
    er: bool,
    up: bool,
    after: bool,
    lost: bool,
}

pub struct Flypast {
    pub show: Show,
    /// The two tents on the ground: ours, and the other.
    tents: [V3; 2],
    held: Held,
    /// Which of her performances this is.
    take: usize,
    /// Seconds since she began, and when the last note comes, as far as anybody knows.
    now: f64,
    ends: f64,
    /// Seconds of the recording that have been sung, and for how long she has stood still since.
    sung: f64,
    stood: f64,
    /// Seconds since the last note began, once it has, and whether she has let go of it.
    held_for: Option<f64>,
    let_go: Option<f64>,
    /// Seconds from the best of the note at which they came.
    off: f64,
    /// Speed asked for, knots, and how many times she has changed her mind.
    asked: f64,
    asked_at: f64,
    changed: usize,
    told: Told,
    /// Over what, when, going which way.
    pub over: Option<(Over, f64, V3)>,
}

/// Who flies on the right wing, and where.
const WING: JetId = JetId(2);
const BESIDE: Place = Place { right: 21.0, up: -1.0, ahead: -9.0 };
const SPAN: (f64, f64) = (270.0, 440.0);
/// Metres short of the tent at which the noses go up.
const PULL: f64 = 270.0;
/// Farther to one side than this it was not over anything.
const WIDE: f64 = 330.0;
/// Seconds before that at which he lights the burners.
const LIT: f64 = 1.8;
/// Below this over a crowd somebody writes a letter, metres.
const LETTER: f64 = 120.0;
/// How high they go over, above the ground there, and from how far off they begin to come down to it, metres.
const HEIGHT: f64 = 155.0;
const DOWN: (f64, f64) = (2_600.0, 7_500.0);
/// Seconds after that somebody finds words for it, and that it is over.
const WORDS: f64 = 3.4;
const OVER: f64 = 9.0;
/// Seconds after that between which the picture is of the flag, and how high eyes are, metres.
const FLAG: (f64, f64) = (1.7, 7.4);
const EYE: f64 = 1.7;
/// How long after the last note anybody waits.
const WAITS: f64 = 40.0;

impl Flypast {
    pub fn new(show: Show, land: &dyn Land) -> Flypast {
        let mut f = Flypast {
            show,
            tents: [V3::ZERO; 2],
            held: Held::new(350.0, SPAN),
            take: 0,
            now: 0.0,
            ends: 1.0,
            sung: 0.0,
            stood: 0.0,
            held_for: None,
            let_go: None,
            off: 0.0,
            asked: 350.0,
            asked_at: 0.0,
            changed: 0,
            told: Told::default(),
            over: None,
        };
        f.stand(land);
        f
    }

    pub fn stand(&mut self, land: &dyn Land) {
        self.tents = self.show.tents.map(|[east, north]| v3(east, land.height(east, north), north));
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        self.held = Held::new(b.mission.start.knots, SPAN);
        (self.now, self.sung, self.stood, self.changed) = (0.0, 0.0, 0.0, 0);
        (self.held_for, self.let_go) = (None, None);
        self.ends = self.take().changes[0].ends;
        (self.asked, self.asked_at) = (b.mission.start.knots, 0.0);
        (self.told, self.over) = (Told::default(), None);
        flight.wing = Wing::of(vec![beside(flight)]);
        b.cues.push(Cue::Pass(0));
    }

    /// She never does it the same way twice.
    pub fn another_take(&mut self) {
        self.take += 1;
    }
    fn take(&self) -> &'static Take {
        &self.show.takes[self.take % self.show.takes.len()]
    }

    /// How far through the recording she is, 0..1. It goes at the recording's own speed, stands still while she
    /// waits, never goes back, and stays at 1.
    pub fn song(&self) -> f64 {
        self.sung / LENGTH
    }
    /// The same against the last note, which is at 1.
    pub fn sung(&self) -> f64 {
        self.sung / LAST
    }
    /// Whether she is heard over a radio, 0, or by somebody who stands in front of her, 1.
    pub fn stands_near(&self) -> f32 {
        match self.over {
            Some((Over::Right, ..)) => 1.0,
            // A quarter of a mile away.
            Some((Over::Wrong, ..)) => 0.35,
            _ => 0.0,
        }
    }
    /// Seconds after midnight.
    pub fn clock(&self) -> f64 {
        self.show.begins + self.now
    }
    pub fn asked(&self) -> f64 {
        self.asked
    }
    pub fn pace(&self) -> f64 {
        self.held.pace
    }
    /// The middle of the fair, for as long as nobody can tell one tent from the other.
    pub fn fair(&self) -> V3 {
        (self.tents[0] + self.tents[1]) * 0.5
    }
    pub fn tents(&self) -> [V3; 2] {
        self.tents
    }
    /// Seconds to the fair at the speed the jet has now.
    pub fn at_this_speed(&self, jet: &JetFrame) -> f64 {
        (self.fair() - jet.pos).flat().length() / jet.vel.flat().length().max(50.0)
    }
    /// Where on the ribbon of the song the jets arrive if nothing changes: 1 is the last note.
    pub fn arrives(&self, jet: &JetFrame) -> f64 {
        let sung = self.sung();
        sung + (1.0 - sung).max(0.03) * self.at_this_speed(jet) / (self.ends - self.now).max(3.0)
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame) {
        self.now += DT;
        self.sing();
        let jet = &frame.player;
        if b.stage != Stage::Fly || self.over.is_some() || !jet.alive {
            return;
        }
        b.record.lowest = b.record.lowest.min(jet.agl);
        if let Some(change) = self.take().changes.get(self.changed + 1).filter(|c| self.now >= c.at) {
            self.changed += 1;
            self.ends = change.ends;
            (self.asked, self.asked_at) = (self.wanted(jet), self.now);
        } else if self.changed > 0 && self.now - self.asked_at > 6.0 {
            // Whoever asks for a speed watches what comes of it.
            (self.asked, self.asked_at) = (self.wanted(jet), self.now);
        }
        let way = jet.vel.flat().unit_or(V3::FORWARD);
        let passing = |tent: V3| {
            let to = (tent - jet.pos).flat();
            (to.dot(way), to.reject(way).length())
        };
        let [ours, other] = self.tents.map(passing);
        let (over, (ahead, aside)) = if ours.1 <= other.1 { (Over::Right, ours) } else { (Over::Wrong, other) };
        let near = (self.tents[usize::from(over == Over::Wrong)] - jet.pos).flat().length() < 1_500.0;
        // Against the note itself, which lasts as long as her breath: any of it is on time.
        let late = match (self.held_for, self.let_go) {
            (_, Some(since)) => since,
            (Some(_), None) => 0.0,
            (None, None) => self.now - self.last_note(),
        };
        if near && ahead < PULL || late > WAITS {
            let over = if near && aside < WIDE { over } else { Over::Nothing };
            self.over = Some((over, self.now, way));
            b.record.late = Some(late);
            self.off = (self.now - self.last_note() - SWEET).abs();
            b.record.note(over.word());
            if jet.agl < LETTER {
                b.record.note("letter");
            }
            // He goes up as well, as close as he can.
            flight.wing.order(WING, Order::Find { place: BESIDE });
            b.cues.push(Cue::Overhead);
        }
    }

    /// When the last note begins: where it is in the recording, and all the waiting before it.
    fn last_note(&self) -> f64 {
        LAST + self.take().waits.iter().map(|(_, long)| long).sum::<f64>()
    }

    fn sing(&mut self) {
        self.let_go = self.let_go.map(|t| t + DT);
        if self.sung >= LAST {
            let held = self.held_for.get_or_insert(0.0);
            *held += DT;
            // She holds it for them, if they are at all likely to come.
            let wait = self.over.is_none_or(|(_, when, _)| self.now - when < 1.6);
            if self.sung >= STEADY && wait && *held < BREATH {
                return;
            }
            self.let_go.get_or_insert(0.0);
        }
        if let Some((_, long)) = self.take().waits.iter().find(|(at, _)| (self.sung - at).abs() < DT * 0.5)
            && self.stood < *long
        {
            self.stood += DT;
            return;
        }
        self.stood = 0.0;
        self.sung = (self.sung + DT).min(LENGTH);
    }

    /// The speed that gets there on the last note, in tens of knots.
    fn wanted(&self, jet: &JetFrame) -> f64 {
        let over_ground = jet.vel.flat().length().max(50.0);
        let speed = (self.fair() - jet.pos).flat().length() / (self.ends - self.now).max(5.0);
        ((jet.cas / KT + (speed - over_ground) / KT * 0.98) / 10.0).round().clamp(SPAN.0 / 10.0, SPAN.1 / 10.0) * 10.0
    }

    pub fn pass_time(&mut self, b: &mut Base, frame: &Frame, career: &mut Career) {
        if b.stage != Stage::Fly {
            return;
        }
        let jet = &frame.player;
        let far = (self.fair() - jet.pos).flat().length();
        let words = &mut career.words;
        let who = b.facts.clone();
        let t = &mut self.told;
        let first = |done: &mut bool, now: bool| now && !std::mem::replace(done, true);
        if let Some((over, when, _)) = self.over {
            let since = self.now - when;
            if first(&mut t.up, over != Over::Nothing) {
                b.speech.cut_in(words.say("fly.up", &who));
            }
            if first(&mut t.after, since > WORDS) {
                let late = b.record.late.unwrap_or(0.0);
                let time = if late.abs() < CLOSE { "on-time" } else if late < 0.0 { "early" } else { "late" };
                b.speech.cut_in(words.say("fly.after", &[over.word(), time]));
            }
            if since > OVER {
                self.finish(b, career);
            }
            return;
        }
        if first(&mut t.go, self.now > 0.5) {
            b.speech.say(words.say("fly.go", &who));
        }
        if first(&mut t.first, self.now > 4.0) {
            b.speech.say(words.say("fly.speed", &who));
        }
        if self.changed > 0 && t.lost != (self.changed % 2 == 1) {
            // One of these for every time she changes.
            t.lost = self.changed % 2 == 1;
            let change = self.take().changes[self.changed];
            b.speech.cut_in(career.words.say(change.says, &who));
            return;
        }
        if first(&mut t.little, far < 6_800.0) {
            b.speech.say(words.say("fly.little", &who));
        }
        let off = |tent: V3| (tent - jet.pos).flat().unit_or(V3::FORWARD).angle_to(jet.vel.flat().unit_or(V3::FORWARD));
        if first(&mut t.er, far < 3_600.0 && off(self.tents[1]) < off(self.tents[0]) * 0.8) {
            b.speech.cut_in(words.say("fly.er", &who));
        }
    }

    fn finish(&mut self, b: &mut Base, career: &mut Career) {
        let time = 40.0 * (1.0 - smoothstep(self.off, 0.4, 7.0));
        let r = &mut b.record;
        r.score = match self.over {
            Some((Over::Right, ..)) => 60.0 + time,
            // The cabbage has a time of its own.
            Some((Over::Wrong, ..)) => 12.0 + 0.8 * time,
            _ => 5.0,
        };
        if r.notes.contains(&"letter") {
            r.score = (r.score - 12.0).max(0.0);
        }
        let hands = usize::from(b.remote);
        r.medal = b.mission.medals[hands].iter().filter(|m| r.score >= **m).count();
        r.new_best = career.better(b.mission.id, hands, r.score);
        b.cues.push(Cue::Medal(b.record.medal));
        b.to(Stage::Done);
    }

    /// Metres above the sea to be at here, on the way down from `height` to the fair.
    pub fn level(&self, at: V3, height: f64) -> f64 {
        let far = (self.fair() - at).flat().length();
        self.fair().y + HEIGHT + (height - self.fair().y - HEIGHT) * smoothstep(far, DOWN.0, DOWN.1)
    }

    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, height: f64, dt: f64) -> Intent {
        let jet = &flight.jet;
        let Some((over, when, _)) = self.over else {
            let far = (self.fair() - jet.pos).flat().length();
            let height = self.level(jet.pos, height);
            if !helped {
                self.held.pace = jet.cas() / guns_core::units::KT;
                return intent;
            }
            let stick = self.held.fly(&intent, jet, height, dt);
            // The burners take a moment, and should be there when the noses go up.
            let soon = far < PULL + LIT * jet.tas();
            return Intent::Stick(Stick { power: if soon { Power::Lever(1.2) } else { stick.power }, ..stick });
        };
        if over == Over::Nothing {
            return Intent::Stick(crate::mission::held::level(jet, height + 900.0, 0.0, self.held.pace));
        }
        // Straight up, and a good while later over the top of it and away.
        let since = self.now - when;
        if since > 14.0 {
            return Intent::Stick(crate::mission::held::level(jet, height + 2_500.0, 0.0, 350.0));
        }
        let up = jet.vel.elevation();
        let g = if up < deg(84.0) { 5.2 * smoothstep(since, 0.0, 0.5) + cos(up) * (1.0 - smoothstep(since, 0.0, 0.5)) } else { (deg(87.0) - up) * jet.tas() / G0 + cos(up) };
        let roll = if up < deg(60.0) { crate::safety::roll_to(jet, 0.0) } else { 0.0 };
        Intent::Stick(Stick { g: Some(g.clamp(-0.5, 5.5)), roll, power: Power::Lever(f22::LEVER_MAX), ..Default::default() })
    }

    /// It is seen from the ground, by somebody with a corn dog.
    pub fn is_watched(&self) -> bool {
        matches!(self.over, Some((Over::Right | Over::Wrong, ..)))
    }
    /// Where they stand: among the crowd, with the tent in front of them and the jets coming from behind.
    pub fn stand_at(&self, over: Over, way: V3) -> V3 {
        self.tents[usize::from(over == Over::Wrong)] - way * 76.0 + V3::UP.cross(way) * 16.0 + V3::UP * 2.5
    }

    /// From higher up behind the jet, so that it does not hide what it is flying at.
    pub fn chase(&self, jet: &JetFrame, usual: Camera) -> Camera {
        let near = 1.0 - smoothstep((self.fair() - jet.pos).flat().length(), 5_000.0, 11_000.0);
        let level = jet.vel.flat().unit_or(V3::FORWARD);
        let tilt = Quat::from_axis_angle(V3::UP.cross(level), deg(5.0) * near);
        Camera { eye: usual.eye + V3::UP * (6.5 * near) - level * (3.0 * near), att: (tilt * usual.att).normalized(), ..usual }
    }

    /// Three pictures: the tent and the people; the flag, with the two of them going up over it; the people again.
    pub fn shot(&self) -> usize {
        self.over.filter(|_| self.is_watched()).map_or(0, |(_, when, _)| match self.now - when {
            since if since < FLAG.0 => 1,
            since if since < FLAG.1 => 2,
            _ => 3,
        })
    }

    pub fn camera(&self, jet: &JetFrame, usual: Camera) -> Camera {
        let Some((over, when, way)) = self.over.filter(|_| self.is_watched()) else { return usual };
        let since = self.now - when;
        let (eye, look, fov_y) = if self.shot() == 2 {
            self.under_the_flag(over, way, jet.pos)
        } else {
            (self.stand_at(over, way), (way - V3::UP.cross(way) * 0.10 + V3::UP * 0.20).unit(), deg(60.0))
        };
        let shake = 0.0016 * f64::from(self.rumble()) * (fov_y / deg(60.0));
        let look = (look + V3::UP.cross(way) * (shake * sin(since * 57.0)) + V3::UP * (shake * sin(since * 71.0))).unit();
        Camera { eye, att: Quat::look(look, V3::UP), fov_y, ..usual }
    }

    /// Somebody at the foot of the pole, looking up past the flag, with a lens long enough for both jets. They
    /// step back or forward to keep the flag under them.
    fn under_the_flag(&self, over: Over, way: V3, jet: V3) -> (V3, V3, f64) {
        let which = usize::from(over == Over::Wrong);
        let [east, north, high] = self.show.flags[which];
        let flag = self.tents[which] + v3(east, high, north);
        let drop = high - EYE;
        let mut eye = flag - way * drop - V3::UP * drop;
        let mut fov_y = deg(30.0);
        // Where they stand depends on where the jets are seen from there. It settles at once.
        for _ in 0..4 {
            let to = jet - eye;
            fov_y = (2.0 * atan2(56.0, to.length().max(60.0))).clamp(deg(13.0), deg(40.0));
            let up = (to.elevation() - 0.42 * fov_y).clamp(deg(20.0), deg(80.0));
            let toward = to.flat().unit_or(way);
            eye = flag - V3::UP * drop - toward * (drop * cos(up) / sin(up));
        }
        let to = (jet - eye).unit_or(way);
        let right = V3::UP.cross(to).unit_or(V3::UP.cross(way));
        (eye, (to - to.cross(right) * (0.14 * fov_y)).unit(), fov_y)
    }

    pub fn rumble(&self) -> f32 {
        self.over.filter(|_| self.is_watched()).map_or(0.0, |(_, when, _)| {
            let since = self.now - when;
            (smoothstep(since, 0.9, 2.0) * (1.0 - smoothstep(since, 5.0, 9.0))) as f32
        })
    }
}

/// Near enough to the last note that nobody will ever know, seconds.
pub const CLOSE: f64 = 1.2;

fn beside(flight: &Flight) -> Friend {
    let jet = &flight.jet;
    let way = jet.vel.flat().unit_or(V3::FORWARD);
    let pos = jet.pos + V3::UP.cross(way) * BESIDE.right + V3::UP * BESIDE.up + way * BESIDE.ahead;
    let his = Flight::begin(jet.law, pos, jet.vel.unit_or(way), jet.cas());
    Friend::new(WING, Body::Flight(Box::new(his)), vec![Order::With { lead: PLAYER, place: BESIDE }])
}

/// Where in the recording the last note begins, seconds.
const LAST: f64 = 100.1;
/// How long she can hold it, seconds.
const BREATH: f64 = 6.0;
/// The best of it is this long after it begins: everybody has noticed, and nobody has breathed.
const SWEET: f64 = 2.4;

/// What she sings, one breath at a time, and when in the recording each begins and ends. By Francis Scott Key,
/// 1814.
const SONG: [(&str, f64, f64); 15] = [
    ("OH, SAY, CAN YOU SEE", 0.26, 6.04),
    ("BY THE DAWN'S EARLY LIGHT", 7.16, 12.50),
    ("WHAT SO PROUDLY WE HAILED", 13.14, 18.58),
    ("AT THE TWILIGHT'S LAST GLEAMING", 18.84, 23.96),
    ("WHOSE BROAD STRIPES AND BRIGHT STARS", 24.82, 30.64),
    ("THROUGH THE PERILOUS FIGHT", 31.70, 37.38),
    ("O'ER THE RAMPARTS WE WATCHED", 37.96, 43.22),
    ("WERE SO GALLANTLY STREAMING", 43.94, 48.90),
    ("AND THE ROCKETS' RED GLARE", 49.88, 55.12),
    ("THE BOMBS BURSTING IN AIR", 55.58, 60.40),
    ("GAVE PROOF THROUGH THE NIGHT", 60.40, 66.16),
    ("THAT OUR FLAG WAS STILL THERE", 66.78, 72.84),
    ("OH, SAY, DOES THAT STAR-SPANGLED BANNER YET WAVE", 73.26, 86.76),
    ("O'ER THE LAND OF THE FREE", 87.48, 93.38),
    ("AND THE HOME OF THE BRAVE", 94.32, 105.22),
];

/// The breath she is at so far through the recording, 0..1, and how much of it is sung.
pub fn singing(song: f64) -> (&'static str, f64) {
    let at = song * LENGTH;
    let (words, from, to) = SONG.iter().rev().find(|(_, from, _)| at >= *from - 0.6).unwrap_or(&SONG[0]);
    (words, ((at - from) / (to - from)).clamp(0.0, 1.0))
}
