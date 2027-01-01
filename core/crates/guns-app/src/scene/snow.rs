//! Landing in loose snow. The rotor blows up a cloud, and the cloud stays behind for as long as the helicopter keeps
//! moving: see `helo.rs`. So there is no hover to come down from. Everything is one long slowing down that ends on the
//! ground a moment before the snow gets there.
//!
//! Three clearings, one after another, each looked at once from above and then flown into. Going round again is always
//! right: it costs nothing, nobody remarks on it, and the same clearing comes round at once. Whoever loses the ground and
//! does not go round has it done for him.

use super::voice::Voice;
use super::{Outcome, Push};
use crate::helo::{Ask, HeloFlight, Job, Sortie};
use crate::land::Land;
use crate::when::Conditions;
use guns_core::math::{TAU, approach, lerp, sin, smoothstep, wrap_pi};
use guns_core::units::{FT, KT, deg};
use guns_core::{DT, Livery, V3, v3};
use guns_flight::helo::{self, Help, STANDS, hands};
use guns_render::guns_world::Map;
use guns_render::land::Visitor;

/// Level places among trees, all within a few kilometres, and the way each is flown into: open behind, trees ahead.
pub struct Clearing {
    pub at: [f64; 2],
    pub course: f64,
    /// What is seen of it, for the words.
    seen: &'static str,
}
pub const CLEARINGS: [Clearing; 3] = [
    Clearing { at: [-22_800.0, 5_760.0], course: 0.0, seen: "one" },
    Clearing { at: [-25_260.0, 6_060.0], course: 225.0, seen: "two" },
    Clearing { at: [-26_100.0, 1_800.0], course: 157.5, seen: "three" },
];

/// The first look: no lower than 150 ft and no slower than 50 knots is the rule, so a little more of each.
const LOOK: (f64, f64) = (165.0 * FT, 60.0 * KT);
const LOOK_FROM: f64 = 310.0;
const LOOK_SLOWEST: f64 = 52.0 * KT;
/// The way in: where it begins, how high and how fast, and metres down for each metre ahead.
const FROM: f64 = 620.0;
const HIGH: f64 = 60.0;
const FAST: f64 = 60.0 * KT;
const SLOPE: f64 = 0.17;
/// How hard the stick slows it and speeds it up, m/s each second.
const BRAKES: f64 = 3.2;
/// The bush: this far ahead of where the wheels should go, and to the right, where the pilot sits.
const BUSH: [f64; 2] = [15.0, 4.5];
/// The snow has gone past the pilot.
const PAST_HIM: f64 = 6.0;
/// Seconds without the ground before somebody says so, and before it is taken round.
const LOST: (f64, f64) = (0.5, 2.8);
/// Past the place by this much and still flying: there are trees at the end.
const LONG: f64 = 26.0;

fn nose(clearing: &Clearing) -> V3 {
    V3::from_heading(deg(clearing.course), 0.0)
}
fn place(clearing: &Clearing) -> V3 {
    v3(clearing.at[0], 0.0, clearing.at[1])
}

fn sortie(clearing: usize, back: f64, height: f64, speed: f64) -> Sortie {
    let c = &CLEARINGS[clearing];
    let from = place(c) - nose(c) * back;
    Sortie { livery: Livery::Army, from: (from.x, from.z), height, heading: deg(c.course), speed, cargo: 500.0, job: Job::None, snow: true, deep: true, ..Sortie::home() }
}

pub fn first() -> Sortie {
    sortie(0, LOOK_FROM, LOOK.0, LOOK.1)
}

pub fn company() -> Vec<Visitor> {
    let mut out = Vec::new();
    for c in &CLEARINGS {
        let (ahead, right) = (nose(c), V3::UP.cross(nose(c)));
        let at = |a: f64, r: f64| { let p = place(c) + ahead * a + right * r; [p.x, p.z] };
        out.push(Visitor { name: "", at: [c.at[0], c.at[1]], heading: 0.0, room: 42.0 });
        out.push(Visitor { name: "bare willow", at: at(BUSH[0], BUSH[1]), heading: c.course, room: 6.0 });
        out.push(Visitor { name: "watchers", at: at(34.0, -26.0), heading: deg(c.course + 120.0), room: 5.0 });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Over it, to see what is there.
    Look,
    /// Down and slowing.
    Final,
    /// Off, and round to the same one again.
    Around,
    /// On the ground, until there is something to see.
    Settle,
    /// Up, and then away.
    Leave,
}

/// What sent it round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// He chose to.
    Asked,
    Caught,
    Long,
}

pub struct Snow {
    pub voice: Voice,
    pub outcome: Option<Outcome>,
    pub part: Part,
    pub clearing: usize,
    pub veil: f64,
    /// Metres still to go, and to the right of the line.
    pub to_go: f64,
    pub aside: f64,
    /// How far the front of the snow is ahead of the mast: see [`HeloFlight::front`].
    pub front: f64,
    pub height: f64,
    pub why: Option<Why>,
    /// Goes at this clearing, and at all of them.
    pub tries: u32,
    pub all: u32,
    pub(super) t: f64,
    clock: f64,
    said: u32,
    /// The speed that has been asked for.
    speed: f64,
    lost: f64,
    up: f64,
    /// How far the nose has to be off the way it goes, for the wind.
    crab: f64,
    /// How much the other pilot helps, 0..1, and whether he has yet.
    hand: f64,
    helped: bool,
    /// Where each landing stopped, metres past the place.
    pub landed: Vec<f64>,
}

impl Snow {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Snow {
        Snow {
            voice: Voice::default(), outcome: None, part: Part::Look, clearing: 0, veil: 0.0, to_go: LOOK_FROM, aside: 0.0, front: -30.0, height: LOOK.0, why: None,
            tries: 1, all: 0, t: 0.0, clock: 0.0, said: 0, speed: LOOK.1, lost: 0.0, up: 0.0, crab: 0.0, hand: 0.0, helped: false, landed: Vec::new(),
        }
    }

    pub fn conditions(&self, map: &Map) -> Conditions {
        // The sun is as high as it gets, which is not high.
        let mut out = Conditions::december(map, 12.4 + 1.0);
        out.frost = 0.25;
        out
    }

    /// Where it will be next, so that the land there is ready.
    pub fn next(&self) -> V3 {
        place(&CLEARINGS[if self.part == Part::Leave { (self.clearing + 1).min(2) } else { self.clearing }])
    }

    fn once(&mut self, bit: u32, moment: &str, facts: &[&str]) {
        if self.said & (1 << bit) == 0 {
            self.said |= 1 << bit;
            self.voice.say(moment, facts);
        }
    }
    /// The same for what cannot wait.
    fn now(&mut self, bit: u32, moment: &str) {
        if self.said & (1 << bit) == 0 {
            self.said |= 1 << bit;
            self.voice.cut_in(moment);
        }
    }

    fn is_helped(&self) -> bool {
        self.tries > if self.helped { 1 } else { 2 }
    }

    fn go(&mut self, part: Part) {
        (self.part, self.t, self.said, self.lost, self.up) = (part, 0.0, 0, 0.0, 0.0);
    }

    /// Begin a part somewhere else, behind the white.
    fn begin(&mut self, part: Part, flight: &mut HeloFlight, land: &dyn Land) {
        self.go(part);
        self.all += u32::from(part == Part::Final);
        let (back, high, speed) = if part == Part::Look { (LOOK_FROM, LOOK.0, LOOK.1) } else { (FROM, HIGH, FAST) };
        *flight = HeloFlight::new(sortie(self.clearing, back, high, speed), land);
        (self.speed, self.crab) = (speed, 0.0);
    }

    pub fn step(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) {
        self.t += DT;
        self.clock += DT;
        self.measure(flight, land);
        self.direct(push, flight, land);
        let ask = self.fly(push, flight);
        flight.step(&Ask::Sticks(ask, -1.0), land);
        self.voice.step(DT);
    }

    fn measure(&mut self, flight: &HeloFlight, land: &dyn Land) {
        let c = &CLEARINGS[self.clearing];
        let off = flight.helo.pos - place(c);
        self.to_go = -off.dot(nose(c));
        self.aside = off.dot(V3::UP.cross(nose(c)));
        self.front = flight.front();
        // Above the clearing's own ground: on the way in there are hollows and a few trees.
        self.height = flight.helo.pos.y - STANDS - land.height(c.at[0], c.at[1]);
    }

    /// The speed that somebody who does it well has here.
    pub fn well(to_go: f64) -> f64 {
        ((2.0 * 1.0 * (to_go - 7.0).max(0.0)).sqrt() + 2.6).min(FAST)
    }

    fn direct(&mut self, push: &Push, flight: &mut HeloFlight, land: &dyn Land) {
        let speed = flight.helo.vel.flat().length();
        let changing = |s: &Snow| match s.part {
            Part::Look => s.to_go < -45.0,
            Part::Around => s.t > 5.0,
            Part::Leave => s.t > 5.0 && s.height > 20.0 || s.t > 12.0,
            _ => false,
        };
        let last = self.part == Part::Leave && self.clearing + 1 == CLEARINGS.len();
        self.veil = approach(self.veil, f64::from(u8::from(changing(self) && !last)), DT / 0.7);
        // From the third go at one of them, the other pilot has a hand on.
        // Once he has had to, he is quicker to do it again.
        self.helped |= self.tries > 2;
        self.hand = approach(self.hand, if self.is_helped() { 0.9 } else { 0.0 }, DT / 2.0);
        match self.part {
            Part::Look => {
                self.once(0, "snow.look", &[CLEARINGS[self.clearing].seen]);
                if self.clearing == 0 {
                    self.once(1, "snow.rule", &[]);
                }
                if self.to_go < 150.0 {
                    self.once(2, "snow.bush", &[]);
                }
                if self.veil >= 1.0 {
                    self.voice.hush();
                    self.begin(Part::Final, flight, land);
                }
            }
            Part::Final => self.come_in(push, flight, speed),
            Part::Around => {
                if self.veil >= 1.0 {
                    self.tries += 1;
                    self.voice.hush();
                    self.begin(Part::Final, flight, land);
                }
            }
            Part::Settle => {
                if self.t > 1.2 && speed < 0.6 {
                    let past = -self.to_go;
                    if self.said & 1 == 0 {
                        self.landed.push(past);
                    }
                    self.once(0, "snow.where", &[if past < -12.0 { "short" } else if past > 12.0 { "long" } else { "there" }]);
                }
                // It thins once the weight is on the wheels.
                if self.t > 5.0 && self.said & 1 != 0 && flight.snow < 0.45 || self.t > 14.0 {
                    self.once(1, "snow.see", &[]);
                    if self.voice.is_quiet() || self.t > 17.0 {
                        self.go(Part::Leave);
                    }
                }
            }
            Part::Leave => {
                self.once(0, "snow.leave", &[]);
                if flight.snow > 0.3 && self.height > 14.0 {
                    self.once(1, "snow.clear", &[]);
                }
                if last && self.t > 5.0 && self.height > 20.0 && self.outcome.is_none() {
                    self.voice.say("snow.done", &[]);
                    self.outcome = Some(Outcome { inside: 0.0, tries: self.all, minutes: 0.0 });
                }
                if self.veil >= 1.0 {
                    self.voice.hush();
                    (self.clearing, self.tries) = (self.clearing + 1, 1);
                    self.begin(Part::Look, flight, land);
                }
            }
        }
    }

    fn come_in(&mut self, push: &Push, flight: &HeloFlight, speed: f64) {
        let first = self.clearing == 0 && self.tries == 1;
        self.once(0, "snow.final", &[if first { "first" } else { "" }, if self.is_helped() { "hand" } else { "" }]);
        if self.to_go < 330.0 {
            self.once(1, "snow.down", &[]);
        }
        // The snow, from the tail to the nose, as it really comes.
        if flight.snow > 0.10 && self.height > 0.4 {
            if self.front > -11.0 {
                self.now(2, "snow.tail");
            }
            if self.front > -1.0 {
                self.now(3, "snow.door");
            }
        }
        // Feet under the wheels, when they matter.
        for (bit, feet, moment) in [(4, 10.0, "snow.ten"), (5, 5.0, "snow.five"), (6, 2.5, "snow.two")] {
            if self.height < feet * FT && self.to_go < 80.0 {
                self.now(bit, moment);
            }
        }
        if flight.helo.standing() || flight.helo.on_ground() && self.height < 0.5 {
            self.voice.cut_in("snow.wheels");
            return self.go(Part::Settle);
        }
        let blind = flight.snow > 0.15 && self.front > PAST_HIM && self.height > 5.0 * FT;
        self.lost = if blind { self.lost + DT } else { (self.lost - 2.0 * DT).max(0.0) };
        if self.lost > LOST.0 {
            self.now(7, "snow.lost");
        }
        self.up = if push.climb > 0.5 { self.up + DT } else { 0.0 };
        // There has to be room left to climb over what stands at the end.
        let long = self.to_go < -LONG || self.to_go < 45.0 && speed > Snow::well(self.to_go) + 10.0;
        let why = if self.up > 0.08 { Why::Asked } else if self.lost > LOST.1 { Why::Caught } else if long { Why::Long } else { return };
        self.why = Some(why);
        self.go(Part::Around);
        self.voice.cut_in(if why == Why::Asked { "snow.round" } else { "snow.around" });
        self.voice.say("snow.why", &[match why {
            Why::Asked => "asked",
            Why::Caught => "caught",
            Why::Long => "long",
        }]);
    }

    /// The controls that all this comes to. The player has the speed, and which way it drifts. The way down is flown for
    /// him, along a line that ends where the wheels should.
    fn fly(&mut self, push: &Push, flight: &HeloFlight) -> helo::Ask {
        let h = &flight.helo;
        let c = &CLEARINGS[self.clearing];
        let along = h.vel.dot(nose(c));
        let soft = |x: f64| x * (0.35 + 0.65 * x.abs());
        let slope_height = |to_go: f64| (SLOPE * to_go).clamp(-1.0, HIGH);
        let quicker = if push.ahead > 0.0 { 0.6 } else { 1.0 };
        self.speed = (self.speed + soft(push.ahead) * (1.0 - self.hand) * BRAKES * quicker * DT).clamp((along - 5.0).max(0.0), along.max(0.0) + 5.0);
        let (mut aside, mut climb);
        match self.part {
            Part::Look => {
                self.speed = self.speed.clamp(LOOK_SLOWEST, 80.0 * KT);
                aside = 4.0 * soft(push.right) - 0.10 * self.aside;
                climb = 0.4 * (LOOK.0 - self.height);
            }
            Part::Final => {
                // Shoved about a little, first to one side and then to the other.
                let gust = 0.9 * sin(TAU * self.clock / 9.0 + self.clearing as f64 * 2.0) * smoothstep(self.height, 2.0, 12.0);
                let home = (-0.16 * self.aside).clamp(-2.5, 2.5) * lerp(0.35, 1.0, self.hand);
                aside = (5.0 * soft(push.right) * (1.0 - 0.8 * self.hand) + gust + home) * lerp(0.25, 1.0, smoothstep(self.height, 0.5, 2.5));
                let theirs = Snow::well(self.to_go - 1.3 * along) - self.speed;
                self.speed += theirs.clamp(-1.0, 1.0) * self.hand * 4.0 * DT;
                // Nobody is put down at a run: the faster, the higher it is kept.
                let (line, floor) = (slope_height(self.to_go), 0.45 * (along - 6.0).max(0.0));
                let goes_down = if line > floor && self.to_go < HIGH / SLOPE { SLOPE * along } else { 0.0 };
                climb = 0.55 * (line.max(floor) - self.height) - goes_down;
                // Stopped short, it comes down where it is.
                if along < 5.0 {
                    climb = climb.min(-0.9);
                }
            }
            Part::Around => {
                (aside, climb) = (0.0, 6.0);
                self.speed = approach(self.speed, if self.height > 14.0 { FAST } else { along.max(3.0) }, 3.0 * DT);
            }
            Part::Settle => {
                (aside, climb, self.speed) = (0.0, -2.0, 0.0);
            }
            Part::Leave => {
                // Height first. Nobody has to be told what the stick does: it does nothing yet.
                let waits = self.t < 1.6 && push.climb < 0.1 && push.length() < 0.2;
                aside = 3.0 * soft(push.right) * smoothstep(self.height, 8.0, 16.0);
                climb = if waits { -1.0 } else { 4.5 };
                self.speed = if self.height > 14.0 { approach(self.speed, FAST, 2.5 * DT) } else { 0.0 };
            }
        }
        // At speed it goes aside by turning a little, and slowly by leaning.
        let fast = smoothstep(along, 14.0, 24.0);
        let missing = aside - h.vel.dot(V3::UP.cross(nose(c)));
        self.crab = (self.crab + fast * 0.22 * missing / along.max(12.0) * DT).clamp(-0.4, 0.4) * (1.0 - 0.8 * (1.0 - fast) * DT);
        let way = deg(c.course) + fast * (self.crab + 0.9 * missing / along.max(12.0)).clamp(-0.4, 0.4);
        let turn = wrap_pi(way - h.att.heading_pitch_bank().0);
        aside *= 1.0 - fast;
        climb = climb.clamp(-7.5, 6.5);
        helo::Ask {
            help: Help::Easy,
            pitch: -self.speed / hands::EASY_AHEAD,
            roll: aside / 11.0,
            // With the tail wheel down it would only swing about that.
            yaw: if self.part == Part::Settle { 0.0 } else { (lerp(0.8, 1.6, fast) * turn).clamp(-1.0, 1.0) },
            climb: if climb > 0.0 { climb / 7.0 } else { climb / lerp(2.8, 8.0, smoothstep(h.tas(), 18.0, 30.0)) }.clamp(-1.0, 1.0),
            ..Default::default()
        }
    }
}
