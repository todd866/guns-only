//! Laps of the landing pattern in the trainer: touch, power, pull up and round, back on final, and again. The next lap
//! begins at the last touchdown, so there is nothing to wait for and nothing to press.
//!
//! The numbers are the ones a school teaches: US Air Force AETCMAN 11-251, *T-38C Flying Fundamentals*, 10 September
//! 2024, 4.5 to 4.10, and AFMAN 11-2T-38 volume 3, 3.24 and 3.28. There is no published grade for a pattern, so there is
//! none here: what was flown stands beside what the book says. The pilot is the one who decides to go around, and a lap
//! that ends that way is as good as any other.

use crate::circuit::{self, PULL_UP};
use crate::flight::{Flight, Intent};
use crate::mission::list::Mission;
use crate::mission::run::{Base, Cue, Stage};
use crate::career::Career;
use crate::runway::{AIM, Runway, wheels_over};
use crate::thumb::Thumb;
use guns_core::frame::Leg;
use guns_core::math::{G0, cos, lag, tan};
use guns_core::units::{FT, KT, NM, deg, to_deg};
use guns_core::{Controls, DT, Device, EventKind, Frame, JetFrame};
use guns_flight::{Power, Stick};

/// How many times round before the one that is a full stop, that one included.
pub const LAPS: usize = 3;
/// Miles out going back, and from the end of the runway with the wings level again, and feet up there.
pub const GAP: [f64; 2] = guns_core::frame::swift_card::DOWNWIND_NM;
pub const ROLLED_OUT: [f64; 2] = [1.0, 1.3];
/// Degrees of bank in the last turn. Whoever needs more goes around: AETCMAN 11-248, 5.8.3.7.
pub const BANK: f64 = guns_core::frame::swift_card::MAX_BANK_DEG;
/// Feet past the end of the runway to touch down at. The flying manual allows 1,500.
pub const TOUCH: [f64; 2] = [150.0, 1_000.0];
/// Feet a minute downward at which it is not a poor turn any more but an emergency: 4.16.1.3.
pub const SINKS: f64 = 4_000.0;
/// Metres out at which it begins: near enough to be down in a quarter of a minute.
const BEGINS: f64 = 1_300.0;
/// Fuel on board when it begins, lb.
const FUEL: f64 = 1_500.0;
/// The straight part of the way back goes by this many times faster, until this many seconds before the turn.
const HURRY: u32 = 8;
const IN_HAND: f64 = 4.0;
/// Seconds in the last turn before the tower asks about the wheels.
const ASKS: f64 = 9.0;
/// A finger's worth of leaning that means it.
const MEANT: f64 = 0.35;
/// What a lazy hand turns with, degrees of bank, and how many more than the right ones a hard one does.
const LAZY: f64 = 30.0;
const HARD: f64 = 9.0;
/// Seconds between one mark of the way flown and the next.
const TRAIL: f64 = 0.5;

/// Once round, as it was flown. Speeds are in m/s and distances in metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lap {
    /// Speed at which he pulled up, and the least on the way round.
    pub pull: Option<f64>,
    pub slowest: Option<f64>,
    /// How far from the runway he was, abeam the place to touch down.
    pub gap: Option<f64>,
    /// Whether the wheels were down when he turned in.
    pub wheels: Option<bool>,
    /// Most bank in the last turn, held for a moment and not for an instant, degrees.
    pub bank: Option<f64>,
    /// Feet a minute downward, the most in the last turn.
    pub sink: f64,
    pub called: bool,
    /// From the end of the runway, and above it, with the wings level.
    pub out: Option<(f64, f64)>,
    /// Past the end of the runway.
    pub touch: Option<f64>,
    pub around: bool,
    /// Seconds it took.
    pub took: f64,
    /// The way he went: metres along the runway and out from it.
    pub way: Vec<[f32; 2]>,
}

impl Lap {
    /// The book lets nobody carry on from there.
    pub fn is_too_steep(&self) -> bool {
        self.bank.is_some_and(|b| b.round() > BANK)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Told {
    ask: bool,
    wheels: bool,
    cleared: bool,
}

/// What a helped hand is doing: toward the runway's side, back, and whether it asks for power.
#[derive(Clone, Copy, Debug, Default)]
struct Hand {
    toward: f64,
    pull: f64,
    /// Has been let go since this leg began.
    fresh: bool,
    helped: bool,
    idle: f64,
    /// Seconds of asking for all the power there is.
    pushed: f64,
}

pub struct Closed {
    pub runway: Option<Runway>,
    pub laps: Vec<Lap>,
    pub now: Lap,
    /// The first time down belongs to no lap.
    counting: bool,
    pub leg: Leg,
    /// Seconds on this leg.
    pub age: f64,
    hand: Hand,
    steady: f64,
    wheels_locked: bool,
    round: bool,
    /// Where he is, in runway terms: metres along, out to the side he turns to, and up.
    pub at: [f64; 3],
    pub hurried: bool,
    /// How far out he will be if he goes on turning like this, metres.
    pub coming: f64,
    told: Told,
    says: Vec<&'static str>,
    keep: bool,
    down: f64,
}

impl Closed {
    pub fn new(mission: &Mission) -> Closed {
        Closed {
            runway: mission.map.runways.first().map(Runway::from),
            laps: Vec::new(),
            now: Lap::default(),
            counting: false,
            leg: Leg::Final,
            age: 0.0,
            hand: Hand::default(),
            steady: 0.0,
            wheels_locked: false,
            round: false,
            at: [0.0; 3],
            hurried: false,
            coming: 0.0,
            told: Told::default(),
            says: Vec::new(),
            keep: false,
            down: 0.0,
        }
    }

    fn side(&self) -> f64 {
        if self.runway.is_some_and(|r| r.break_left) { -1.0 } else { 1.0 }
    }

    pub fn begin(&mut self, b: &mut Base, flight: &mut Flight) {
        let Some(runway) = self.runway else { return };
        let laps = if std::mem::take(&mut self.keep) { std::mem::take(&mut self.laps) } else { Vec::new() };
        *self = Closed { laps, ..Closed::new(b.mission) };
        *flight = Flight::coming_in(flight.jet.law, &runway, BEGINS, [0.0; 2]).in_the_trainer();
        if let Some(seat) = &mut flight.seat {
            seat.trainer.fuel_lb = FUEL;
        }
        flight.close(true);
        b.cues.push(Cue::Pass(self.laps.len()));
    }

    /// After a crash what was flown before it still counts.
    pub fn again(&mut self) {
        self.keep = true;
    }

    /// This time he stays down.
    pub fn is_last(&self) -> bool {
        self.laps.len() + 1 >= LAPS && self.counting
    }

    /// The last landing has been made, and he stays there.
    pub fn is_down(&self) -> bool {
        self.laps.len() >= LAPS && !self.counting
    }

    /// The call he has to make in the last turn, once he is in it.
    pub fn is_due(&self) -> bool {
        self.leg == Leg::Base && self.age > 1.0 && self.wheels_locked && !self.now.called
    }
    pub fn talk(&mut self) {
        if self.is_due() {
            self.now.called = true;
            self.says.push(if self.is_last() { "closed.base-stop" } else { "closed.base" });
        }
    }

    /// Not this time. Only on the way down is there anything to give up.
    pub fn go_around(&mut self) {
        self.round = matches!(self.leg, Leg::Base | Leg::Final);
    }

    /// Fast enough to pull up. The local procedure here lets him do that before the end of the runway, or he would have
    /// to go on that far: volume 3, 3.28.
    pub fn may_pull(&self, cas: f64) -> bool {
        self.leg == Leg::Away && cas >= PULL_UP && self.is_along_the_runway()
    }
    /// Somebody who has gone around half way through the turn has to get back to it first.
    fn is_along_the_runway(&self) -> bool {
        self.at[0] > 0.0 && self.at[1].abs() < 400.0
    }
    /// The end of the runway is behind his shoulder: turn in.
    pub fn is_at_the_perch(&self) -> bool {
        self.leg == Leg::Downwind && self.to_the_perch() <= 0.0
    }
    /// Metres still to go before that.
    fn to_the_perch(&self) -> f64 {
        self.at[0] - AIM + 0.95 * self.at[1]
    }

    /// Out to the side now, and what is left of the turn at this bank.
    fn coming(&self, speed: f64, bank: f64, turned: f64) -> f64 {
        self.at[1] + speed * speed / (G0 * tan(bank.max(deg(5.0)))) * (1.0 + cos(turned))
    }

    /// Close to the runway, and not going to be over it.
    pub fn is_off_the_line(&self, way: f64) -> bool {
        let left = AIM - self.at[0];
        let meets = self.at[1] + left * way * self.side();
        self.leg == Leg::Final && (150.0..900.0).contains(&left) && meets.abs() > 0.02 * left + 14.0
    }

    pub fn hurry(&self) -> u32 {
        if self.hurried { HURRY } else { 1 }
    }

    pub fn step(&mut self, b: &mut Base, flight: &mut Flight, frame: &Frame) {
        let Some(runway) = self.runway else { return };
        if b.stage != Stage::Fly || !frame.player.alive {
            self.hurried = false;
            return;
        }
        let side = self.side();
        let jet = &flight.jet;
        let (cas, bank) = (jet.cas(), jet.lift_bank().abs());
        let place = runway.place(jet.pos);
        self.at = [place.along, place.cross * side, wheels_over(jet, runway.threshold.y)];
        let was = std::mem::replace(&mut self.leg, flight.leg());
        self.age = if was == self.leg { self.age + DT } else { 0.0 };
        self.steady += (to_deg(bank) - self.steady) * lag(DT, 0.4);
        self.now.took += DT;
        b.record.lowest = b.record.lowest.min(frame.player.agl);
        if self.now.way.len() < (self.now.took / TRAIL) as usize + 1 {
            self.now.way.push([self.at[0] as f32, self.at[1] as f32]);
        }
        let locked = jet.gear_locked();
        self.wheels_locked = locked;
        let jet_way = runway.off_heading(jet.vel.heading());
        self.coming = self.coming(jet.vel.length(), jet.lift_bank().abs(), jet_way.abs());
        let sinking = -jet.vel.y / FT * 60.0;
        match self.leg {
            Leg::Break => {
                if was == Leg::Away {
                    self.now.pull = Some(cas);
                }
                self.now.slowest = Some(self.now.slowest.unwrap_or(cas).min(cas));
            }
            Leg::Downwind if self.at[0] < AIM && self.now.gap.is_none() => self.now.gap = Some(self.at[1]),
            Leg::Base => {
                if was == Leg::Downwind {
                    self.now.wheels = Some(locked);
                    self.now.gap = self.now.gap.or(Some(self.at[1]));
                    self.steady = to_deg(bank);
                }
                self.now.bank = Some(self.now.bank.unwrap_or(0.0).max(self.steady));
                self.now.sink = self.now.sink.max(sinking);
            }
            Leg::Final if self.now.out.is_none() && bank < deg(15.0) && self.counting => self.now.out = Some((-self.at[0], self.at[2])),
            _ => {}
        }
        if self.hand.helped {
            self.work_the_wheels(flight);
        }
        self.turn_when_asked(flight);
        // Nobody who is helped is let down beside the runway.
        self.round |= self.hand.helped && self.is_off_the_line(jet_way);
        // Whoever had it taken from him in the last turn has given it up.
        self.round |= matches!(self.leg, Leg::Base | Leg::Final) && frame.gcas.flying;
        // And nobody lands from beyond the end of it, or from the other side.
        self.round |= self.leg == Leg::Base && (self.at[0] > 0.0 || self.at[1] < -350.0) || self.leg == Leg::Final && self.at[0] > 900.0 && self.at[2] > 3.0;
        if std::mem::take(&mut self.round) {
            flight.go_around();
            self.leg = Leg::Away;
            self.now.around = true;
            self.says.push("closed.around");
            self.next_lap(b);
        }
        if frame.events.iter().any(|e| e.kind == EventKind::Touchdown) {
            let last = self.is_last();
            self.now.touch = Some(place.along);
            self.down = 0.0;
            self.next_lap(b);
            self.counting = !last;
            if last {
                b.record.note("well");
            }
        }
        self.down += DT;
        // Down for good: there is no need to watch it stop.
        if self.is_down() && flight.rollout.is_some() && self.down > 4.0 {
            b.to(Stage::Done);
        }
        // Nothing happens on the straight part of the way back, and nobody is made to sit through it.
        let jet_down = flight.jet.gear.down;
        let near = self.to_the_perch() < IN_HAND * frame.player.vel.length();
        self.hurried = self.leg == Leg::Downwind && (locked || self.hand.helped && jet_down) && !near && bank < deg(20.0) && self.hand.idle > 0.6;
    }

    /// What was flown is written down, and the next one has begun.
    fn next_lap(&mut self, b: &mut Base) {
        let lap = std::mem::take(&mut self.now);
        if self.counting {
            self.laps.push(lap);
        }
        self.counting = true;
        self.told = Told::default();
        b.cues.push(Cue::Pass(self.laps.len()));
    }

    /// For somebody who is helped they come up as it climbs away, and down when it is slow enough on the way back.
    fn work_the_wheels(&self, flight: &mut Flight) {
        match self.leg {
            Leg::Away if self.at[2] > circuit::CLEAR && flight.jet.vel.y > 0.5 => flight.jet.gear.down = false,
            Leg::Downwind if self.age > 1.0 && flight.jet.cas() < 235.0 * KT => flight.jet.gear.down = true,
            _ => {}
        }
    }

    /// A helped hand leans toward the runway's side to pull up, and to turn in. If it never does, the jet does in the end.
    fn turn_when_asked(&mut self, flight: &mut Flight) {
        if !self.hand.helped {
            return;
        }
        let meant = self.hand.fresh && self.hand.toward > MEANT;
        let far = self.runway.map_or(0.0, |r| r.length) + 2_500.0;
        match self.leg {
            Leg::Away if meant && self.is_along_the_runway() || self.at[0] > far => flight.turn(),
            Leg::Downwind if meant && self.at[0] < 0.0 && flight.jet.gear_locked() => flight.turn(),
            _ => {}
        }
    }

    pub fn hands(&mut self, intent: Intent, helped: bool, flight: &Flight, dt: f64) -> Intent {
        let stays = self.is_down();
        let (x, pull, power) = match &intent {
            Intent::Lean(l) => (l.right, l.pull, l.power > 0.5),
            Intent::Thumb(t) if t.touching => (t.x, -t.y, false),
            Intent::Hands(c) => (c.roll, c.pitch, !c.power_free && c.throttle > 0.95 && flight.jet.vel.y > 1.0),
            _ => (0.0, 0.0, false),
        };
        let h = &mut self.hand;
        h.helped = helped || !matches!(intent, Intent::Hands(_));
        (h.toward, h.pull) = (x * if self.runway.is_some_and(|r| r.break_left) { -1.0 } else { 1.0 }, pull);
        h.idle = if x.abs() < 0.05 && pull.abs() < 0.05 { h.idle + dt } else { 0.0 };
        // A hand that is still leaning from the last turn has not asked for the next.
        h.fresh = if self.age < 2.0 * DT { false } else { h.fresh || h.toward < 0.15 };
        // A push for a moment is only somebody who was slow. On the lever it has to stay there.
        h.pushed = if power { h.pushed + dt } else { 0.0 };
        if h.pushed > if h.helped { 0.0 } else { 1.0 } {
            self.go_around();
        }
        let rolling = flight.rollout.is_some();
        let climbs_away = self.leg == Leg::Away || self.leg == Leg::Break && self.at[2] < flight.runway().map_or(0.0, |r| r.circuit) - 120.0;
        if let Intent::Hands(c) = intent && self.hand.helped == helped && !helped {
            // Whoever leaves the lever alone has it pushed up for him when that is what it is for.
            let pushed = c.power_free && if rolling { !stays } else { climbs_away };
            return Intent::Hands(if pushed { Controls { power_free: false, throttle: 1.0, ..c } } else { c });
        }
        if rolling {
            let up = flight.leg() == Leg::Rotate && !stays;
            return Intent::Thumb(Thumb { touching: up, x: 0.0, y: if up { -0.7 } else { 0.0 }, speed: 0.0, go: !stays, lifts: false, faster: 0.0 });
        }
        let Some(mut guide) = flight.guide() else { return intent };
        let nudge = |k: f64| Intent::Thumb(Thumb { touching: true, x: k * x, y: -k * pull, speed: guide.speed, go: false, lifts: false, faster: 0.0 });
        let side = self.side();
        match self.leg {
            Leg::Final => return nudge(1.0),
            Leg::Base => return nudge(if self.hand.fresh { 0.5 } else { 0.0 }),
            // Whoever has let go of it altogether has it flown for him.
            Leg::Break if self.age > 0.5 && self.hand.idle < 3.0 => {
                // How hard he turns is his: a lean alone goes a little wide, and all of a pull with it is too tight.
                // A round stick in its corner is only seven tenths of the way over in each.
                let lean = (self.hand.toward / 0.55).clamp(0.0, 1.0);
                let right = to_deg(guide.bank.abs());
                guide.bank = side * deg(LAZY + (right - LAZY + HARD * (self.hand.pull / 0.55).clamp(0.0, 1.0)) * lean);
            }
            _ => {}
        }
        let stick = guide.stick(&flight.jet, 0.0, 0.0);
        // Enough to pull up with and no more, or the turn gets wider and wider.
        Intent::Stick(if climbs_away && flight.jet.cas() < PULL_UP + 15.0 * KT { Stick { power: Power::Lever(1.0), ..stick } } else { stick })
    }

    pub fn pass_time(&mut self, b: &mut Base, career: &mut Career) {
        if b.stage != Stage::Fly {
            return;
        }
        let words = &mut career.words;
        for moment in std::mem::take(&mut self.says) {
            let line = words.say(moment, &[]);
            if moment == "closed.around" { b.speech.cut_in(line) } else { b.speech.say(line) }
        }
        let last = self.is_last();
        let once = |told: &mut bool, is: bool| is && !std::mem::replace(told, true);
        let t = &mut self.told;
        match self.leg {
            Leg::Away => {
                if once(&mut t.ask, self.age > 1.5) {
                    b.speech.say(words.say("closed.ask", &[]));
                    b.speech.say(words.say("closed.approved", &[]));
                }
            }
            Leg::Base => {
                if once(&mut t.wheels, self.age > ASKS && !self.now.called) {
                    b.speech.say(words.say("closed.wheels", &[]));
                }
                if once(&mut t.cleared, self.now.called && self.wheels_locked && b.speech.is_quiet()) {
                    b.speech.say(words.say(if last { "closed.land" } else { "closed.cleared" }, &[]));
                    b.speech.say(words.say(if last { "closed.land-back" } else { "closed.cleared-back" }, &[]));
                }
            }
            _ => {}
        }
    }

    /// What to do now, in a few words, and whether it is urgent.
    pub fn advice(&self, jet: &JetFrame, device: Device, helped: bool) -> Option<(String, bool)> {
        let left = self.side() < 0.0;
        let way = if left { "LEFT" } else { "RIGHT" };
        let lean = match device {
            Device::Pad => format!("STICK {way}, AND BACK"),
            Device::Remote => format!("RING {way}, AND TOWARD YOU"),
            Device::Touch if helped => format!("THUMB {way}, AND HOLD"),
            Device::Touch => format!("THUMB {way}, AND BACK"),
            _ => format!("HOLD {way} AND DOWN"),
        };
        let turn = match device {
            Device::Pad => format!("STICK {way}"),
            Device::Remote => format!("RING {way}"),
            Device::Touch => format!("THUMB {way}"),
            _ => format!("HOLD {way}"),
        };
        let power = match device {
            Device::Pad => "HOLD RT",
            Device::Remote => "HOLD THE MIDDLE",
            Device::Touch => "HOLD +",
            _ => "HOLD W",
        };
        let wheels = match device {
            Device::Pad => "D-PAD DOWN",
            _ => "G",
        };
        let sinking = -jet.vel.y / FT * 60.0;
        // The height to fly round at, as the dial has it, which counts from the sea; and feet above that.
        let level = self.runway.map_or(0.0, |r| ((r.threshold.y + r.circuit) / FT / 100.0).round() * 100.0);
        let high = jet.pos.y / FT - level;
        let less = match device {
            Device::Pad => "HOLD LT",
            Device::Remote => "HOLD PLAY / PAUSE",
            Device::Touch => "HOLD -",
            _ => "HOLD S",
        };
        Some(match self.leg {
            _ if jet.on_ground && !helped && !self.is_down() && jet.throttle < 0.9 => (format!("FULL POWER: {power}"), false),
            _ if jet.on_ground && !helped && self.is_down() && jet.throttle > 0.1 => (format!("POWER OFF: {less}"), false),
            Leg::Away if self.may_pull(jet.cas) => (format!("PULL UP AND ROUND: {lean}"), false),
            Leg::Break if !helped && (-800.0..-60.0).contains(&high) => (format!("LEVEL OFF AT {level:.0} FEET"), false),
            Leg::Downwind if !helped && high.abs() > 250.0 => (format!("{} TO {level:.0} FEET", if high > 0.0 { "DOWN" } else { "UP" }), true),
            Leg::Downwind if !helped && jet.surfaces.gear == 0.0 && device != Device::Touch => (format!("WHEELS DOWN: {wheels}"), false),
            Leg::Downwind if self.is_at_the_perch() => (format!("TURN IN: {turn}"), false),
            Leg::Base if sinking > SINKS => (format!("SINKING TOO FAST. WINGS LEVEL, {power}"), true),
            Leg::Base | Leg::Final if !self.wheels_locked && jet.surfaces.gear > 0.0 => ("GEAR MOVING".into(), true),
            Leg::Base | Leg::Final if !self.wheels_locked => {
                let words = if helped || device == Device::Touch { "GEAR UP".into() } else { format!("LOWER GEAR  {wheels}") };
                (words, true)
            }
            Leg::Base if self.age > 3.0 && self.steady.round() > BANK => (format!("TOO STEEP. GO AROUND: {power}"), true),
            _ => return None,
        })
    }
}

/// Miles, for anybody who writes them.
pub fn miles(m: f64) -> String {
    format!("{:.1}", m / NM)
}
