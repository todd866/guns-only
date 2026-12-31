//! Learning to land, on the real circuit. The first time the player flies the two best moments, the hard turn
//! over the runway and the last pull before the wheels touch, and the jet does what lies between. Each good
//! landing hands over one thing more: the wheels, the turn down to the runway, the line, and then the speed.
//! After that it is an ordinary landing, and nobody says anything.
//!
//! Whatever the player leaves alone for too long the jet does for them. Then the next lesson is the same one.

use super::{Move, Prompt, by_hand};
use crate::circuit::{GEAR_LIMIT, INITIAL_SPEED};
use crate::flight::Intent;
use crate::hands::Order;
use crate::help::Ring;
use crate::thumb::Thumb;
use guns_core::{Controls, Frame};
use guns_core::frame::Leg;
use guns_core::math::{G0, PI, lerp, ramp, remainder, tan};
use guns_core::units::{KT, deg, to_kt};

/// Lessons before it is an ordinary landing.
pub const LESSONS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Wheels,
    Turn,
    Line,
    Speed,
}
/// What is handed over after each good landing.
const HANDED: [Part; 4] = [Part::Wheels, Part::Turn, Part::Line, Part::Speed];

/// Seconds the jet waits for the player: to begin the break, to put the wheels down, and before it takes back
/// what they have let go of.
const BREAK_WAITS: f64 = 5.0;
/// However it is going, it is round by then.
const BREAK_LASTS: f64 = 24.0;
const WHEELS_WAIT: f64 = 10.0;
const TURN_WAITS: f64 = 2.5;
const LINE_WAITS: f64 = 4.0;
const WRONG: f64 = 5.0;
/// How much of the turn over the runway comes of leaning, before any pull.
const LAZY: f64 = 0.45;
/// Metres from the runway at which the jet takes the line back, to have it straight for the flare.
const HANDS_BACK: f64 = 620.0;
/// How much of a wish gets through where the jet does the flying.
const NUDGE: f64 = 0.35;

/// What the hands ask for, each -1..1: right, pull and power.
#[derive(Clone, Copy, Debug, Default)]
pub struct Doing {
    pub lean: f64,
    pub pull: f64,
    pub power: f64,
    /// The jet's own stick and lever, when that is what is in the hands.
    pub own: Option<Controls>,
}

/// How far to turn to be on the runway's line well before the runway, by aiming a little to the far side of it.
fn to_line(frame: &Frame) -> f64 {
    let a = &frame.approach;
    let aside = (1.8 * a.lateral / a.distance.max(700.0)).clamp(-0.5, 0.5);
    remainder(a.heading - aside - frame.player.vel.heading(), 2.0 * PI)
}

pub struct Landing {
    /// How many good landings came before this one.
    lesson: u32,
    again: bool,
    /// -1 when the turn over the runway is to the left.
    side: f64,
    leg: Leg,
    /// Seconds on this leg, and those since the hands let go.
    time: f64,
    free: f64,
    /// Seconds of the break flown by the player, and since it began.
    broke: f64,
    turning: Option<f64>,
    /// The jet has taken this leg.
    taken: bool,
    /// Something that was the player's was done for them.
    rescued: bool,
    /// Seconds that the wheels have been asked for.
    wheels: f64,
    lowered: bool,
    pushing: bool,
    /// Seconds of turning the wrong way, or not at all, on the way down to the runway.
    wrong: f64,
    /// Climb held on the way down, and speed.
    climb: Option<f64>,
    speed: f64,
    pulled: f64,
    sink: f64,
    prompt: Prompt,
    asking: by_hand::Asking,
    over: bool,
    /// It came to nothing, and is to be flown again.
    pub wide: bool,
}

impl Landing {
    /// `again` when the last one had to be given up.
    pub fn new(lesson: u32, left: bool, again: bool) -> Landing {
        Landing {
            lesson,
            again,
            side: if left { -1.0 } else { 1.0 },
            leg: Leg::None,
            time: 0.0,
            free: 0.0,
            broke: 0.0,
            turning: None,
            taken: false,
            rescued: again,
            wheels: 0.0,
            lowered: false,
            pushing: false,
            wrong: 0.0,
            climb: None,
            speed: INITIAL_SPEED,
            pulled: 0.0,
            sink: 0.0,
            prompt: Prompt::default(),
            asking: Default::default(),
            over: false,
            wide: false,
        }
    }

    fn mine(&self, part: Part) -> bool {
        if self.again && matches!(part, Part::Turn | Part::Line | Part::Speed) {
            // Once is a lesson. After that somebody would like to be on the ground.
            return false;
        }
        HANDED.iter().take(self.lesson as usize).any(|p| *p == part)
    }
    /// The way to fly is worth marking: the player is flying it.
    pub fn marks(&self) -> bool {
        match self.leg {
            Leg::Base => self.mine(Part::Turn),
            // There the runway itself is the mark.
            _ => false,
        }
    }
    /// The speed to fly, and the angle that goes with it, are the player's business.
    pub fn speeds(&self) -> bool {
        self.mine(Part::Speed)
    }
    /// The lever itself is theirs, on the way down to the runway. Before that the jet slows down by itself.
    pub fn lever(&self) -> bool {
        self.mine(Part::Speed) && self.leg == Leg::Final && !self.taken
    }
    pub fn prompt(&self) -> &Prompt {
        &self.prompt
    }

    /// Once for each picture: what the jet is asked for, and perhaps the wheels.
    pub fn fly(&mut self, doing: Doing, frame: &Frame, dt: f64) -> (Intent, Option<Order>) {
        let (a, jet) = (&frame.approach, &frame.player);
        if a.leg != self.leg {
            (self.leg, self.time, self.taken, self.climb) = (a.leg, 0.0, false, None);
        }
        self.time += dt;
        let least = if doing.own.is_some() { 0.01 } else { 0.12 };
        let hands_off = doing.lean.abs() < least && doing.pull.abs() < least;
        self.free = if hands_off { self.free + dt } else { 0.0 };
        // The jet flies the whole circuit for one thumb, which may lean on it. Up is up here for everyone.
        let carried = |x: f64, pull: f64| Intent::Thumb(Thumb { touching: true, x, y: -pull, speed: INITIAL_SPEED, go: false, lifts: false, faster: 0.0 });
        let leaning = carried(NUDGE * doing.lean, if a.flare { doing.pull } else { NUDGE * doing.pull });
        let way = jet.vel.heading();
        // How far round to aim for a level turn at a bank: see help.rs.
        let round = |bank: f64| tan(bank) * G0 / (1.1 * jet.tas.max(60.0));
        let ring = |aside: f64, climb: f64, speed: f64| Intent::Ring(Ring { heading: way + aside, climb, power: 0.0, speed });
        // The turn that the marks ask for, as somewhere for the ring: see Guide::cue.
        let steer = remainder(a.steer.heading() - way, 2.0 * PI) / 2.75;
        // How far to one side this way leads by the time it is at the runway.
        let miss = a.lateral + a.distance.max(0.0) * remainder(way - a.heading, 2.0 * PI);
        let across = remainder(way - a.heading, 2.0 * PI);
        let wheels_up = jet.surfaces.gear == 0.0;

        // What is the player's to fly is flown with the stick itself. The lever is, too, once that is.
        let mine = |c: Controls| Intent::Hands(Controls { power_free: !self.lever(), wheels_free: false, ..c });
        let by_hand = doing.own.map(mine);

        if jet.on_ground {
            // Steering on the ground is another day's lesson. She keeps to the middle.
            return (carried(0.0, 0.0), None);
        }
        match a.leg {
            Leg::Break if !self.taken => {
                let toward = doing.lean * self.side;
                if self.turning.is_none() && toward > if doing.own.is_some() { 0.08 } else { 0.35 } {
                    self.turning = Some(0.0);
                }
                let Some(turning) = &mut self.turning else {
                    if self.time > BREAK_WAITS {
                        (self.taken, self.rescued) = (true, true);
                    }
                    return (Intent::Ring(Ring { heading: a.heading, climb: 0.0, power: 0.0, speed: INITIAL_SPEED }), None);
                };
                *turning += dt;
                if let Some(by_hand) = by_hand {
                    // Letting go keeps the bank, and only a pull turns it. Too high or too low, and she takes it.
                    let bank = jet.att.heading_pitch_bank().2 * self.side;
                    self.broke += if bank > deg(30.0) && doing.pull > 0.1 { dt } else { 0.0 };
                    let lost = !(-deg(14.0)..deg(18.0)).contains(&jet.vel.elevation()) || !(-deg(20.0)..deg(100.0)).contains(&bank);
                    self.taken = self.free > 3.0 || *turning > BREAK_LASTS || lost;
                    return (by_hand, None);
                }
                if self.free > 1.0 || *turning > BREAK_LASTS {
                    self.taken = true;
                } else if toward > 0.2 {
                    self.broke += dt;
                }
                // All of a lean and a pull is the turn that comes out the right distance from the runway.
                // A round stick pushed into its corner is only seven tenths of the way over in each.
                let share = (toward / 0.55).clamp(0.0, 1.0) * (LAZY + (1.0 - LAZY) * (doing.pull / 0.5).clamp(0.0, 1.0));
                (ring(share * steer, a.steer.elevation(), a.speed), None)
            }
            Leg::Downwind if self.mine(Part::Wheels) && wheels_up => {
                // Along the marks, but with the wheels left to the player.
                let ready = jet.cas < GEAR_LIMIT - 5.0 * KT;
                self.wheels += if ready { dt } else { 0.0 };
                let late = self.wheels > WHEELS_WAIT;
                self.rescued |= late;
                (ring(steer, a.steer.elevation(), a.speed), (late && !self.lowered).then_some(Order::Gear))
            }
            Leg::Base if self.mine(Part::Turn) && !self.taken && (self.free < TURN_WAITS || by_hand.is_some() && self.free < 2.0 * TURN_WAITS) => {
                if a.lateral * self.side < if by_hand.is_some() { -260.0 } else { -80.0 } {
                    // Gone through the line. The quickest way back is hers.
                    (self.taken, self.rescued) = (true, true);
                }
                // A stick in the middle keeps the bank there is.
                let toward = if by_hand.is_some() { jet.att.heading_pitch_bank().2 - deg(4.0) * steer.signum() } else { doing.lean };
                self.wrong += if toward * steer <= 0.0 && steer.abs() > round(deg(12.0)) { dt } else { 0.0 };
                if self.wrong > WRONG {
                    (self.taken, self.rescued) = (true, true);
                }
                if let Some(by_hand) = by_hand {
                    let far = jet.vel.elevation() - a.steer.elevation();
                    if far.abs() > deg(16.0) || jet.att.heading_pitch_bank().2.abs() > deg(75.0) {
                        (self.taken, self.rescued) = (true, true);
                    }
                    return (by_hand, None);
                }
                // All of a lean is a little more than the marks ask for, so that there is something in hand.
                let toward = if doing.lean * steer > 0.0 { (1.25 * steer.abs()).max(round(deg(25.0))) } else { round(deg(30.0)) };
                (ring((doing.lean / 0.55).clamp(-1.0, 1.0) * toward, a.steer.elevation() + deg(4.0) * doing.pull, a.speed), None)
            }
            Leg::Final if self.mine(Part::Line) && a.distance > HANDS_BACK && !a.flare && !self.taken && (self.free < LINE_WAITS || by_hand.is_some() && miss.abs() < 40.0) => {
                let (wide, late) = if by_hand.is_some() { (105.0, 800.0) } else { (60.0, 1_000.0) };
                if a.distance < late && (miss.abs() > wide && a.lateral.abs() > 0.75 * wide || a.vertical.abs() > 40.0) {
                    // She helps, and it does not count.
                    (self.taken, self.rescued) = (true, true);
                }
                if let Some(by_hand) = by_hand {
                    if a.vertical < -28.0 || a.vertical > 60.0 {
                        (self.taken, self.rescued) = (true, true);
                    }
                    return (by_hand, None);
                }
                let climb = (self.climb.unwrap_or(jet.vel.elevation()) + deg(3.0) * doing.pull * dt).clamp(-deg(7.0), deg(6.0));
                self.climb = Some(climb);
                if self.time < 2.0 * dt {
                    // Most of the slowing is done. The last twenty knots are for the player.
                    self.speed = jet.cas.min(a.speed + 20.0 * KT);
                }
                // Twenty knots for each second that the power is pushed.
                self.speed = (self.speed + 20.0 * KT * doing.power * dt).clamp(105.0 * KT, 250.0 * KT);
                let speed = if self.mine(Part::Speed) && a.fast.abs() < 45.0 * KT { self.speed } else { a.speed };
                let lean = (doing.lean / 0.6).clamp(-1.0, 1.0);
                // The nearer the ground, the flatter. And never under the way down by more than a few metres.
                let most = lerp(10.0, 30.0, ramp(a.distance, 450.0, 1_100.0));
                let climb = climb.max(a.steer.elevation() - deg(if a.vertical < -4.0 { 0.0 } else { 3.0 }));
                (ring(lean.signum() * round(deg(most) * lean.abs()), climb, speed), None)
            }
            Leg::Base if a.lateral * self.side < -20.0 => {
                let aside = to_line(frame).clamp(-round(deg(48.0)), round(deg(48.0)));
                (ring(aside, a.steer.elevation(), a.speed), None)
            }
            Leg::Final => {
                self.climb = None;
                if doing.own.is_some() && self.mine(Part::Turn) && (300.0..1_500.0).contains(&a.distance) && a.vertical > 0.045 * a.distance + 25.0 {
                    self.wide = true;
                    return (leaning, Some(Order::Restart));
                }
                if a.flare {
                    self.pulled += if doing.pull > 0.15 { dt } else { 0.0 };
                }
                // Too far out to be put right from here, however good the hands.
                if self.mine(Part::Line) && (0.0..250.0).contains(&a.distance) && (a.lateral.abs() > 19.0 || across.abs() > deg(4.5) || a.vertical > 30.0) {
                    self.wide = true;
                    return (leaning, Some(Order::Restart));
                }
                if !a.flare && a.lateral.abs() > 5.0 && a.distance > 330.0 {
                    // Back to the line sooner than the ordinary approach would be.
                    let aside = to_line(frame).clamp(-round(deg(30.0)), round(deg(30.0)));
                    return (ring(aside, a.steer.elevation(), a.speed), None);
                }
                // The jet keeps to the line by itself, until that is the player's.
                let x = if self.mine(Part::Line) { NUDGE * doing.lean } else { 0.0 };
                (carried(x, if a.flare { doing.pull } else { 0.0 }), None)
            }
            Leg::Break => (carried(0.0, 0.0), None),
            _ => (leaning, None),
        }
    }

    /// What somebody says about it, and what the hands should do. True when it was a landing that hands over
    /// the next thing.
    pub fn think(&mut self, doing: Doing, frame: &Frame) -> bool {
        let (a, jet) = (&frame.approach, &frame.player);
        let side = self.side as f32;
        let lean = |label| Some((Move::Fly([side, 0.0]), label));
        if jet.on_ground {
            if self.over {
                return false;
            }
            self.over = true;
            let pulled = self.pulled > 0.25;
            let moment = match self.sink {
                _ if !pulled => "down.self",
                s if s < 1.7 => "down.soft",
                _ => "down.firm",
            };
            self.prompt.show(moment, None);
            return pulled && !self.rescued && self.broke > 1.0;
        }
        self.sink = -jet.vel.y;
        let (moment, control) = match a.leg {
            Leg::Break if self.taken => (if self.broke > 1.0 { "" } else { "break.show" }, None),
            Leg::Break if doing.own.is_some() && self.turning.is_some() => {
                let next = by_hand::go(&self.asking, jet, self.side * deg(70.0), 0.0, false);
                ("break.pull", next)
            }
            Leg::Break => match self.turning {
                None => ("break.ask", lean(if side < 0.0 { "LEFT" } else { "RIGHT" })),
                Some(t) if t < 0.5 && doing.pull < 0.3 => return false,
                Some(_) => ("break.pull", Some((Move::Fly([side, 1.0]), "AND PULL"))),
            },
            Leg::Downwind if self.time < 5.0 && self.broke > 1.0 => ("break.got", None),
            Leg::Downwind if jet.surfaces.gear > 0.0 => (if self.mine(Part::Wheels) { "" } else { "wheels.auto" }, None),
            Leg::Downwind if self.mine(Part::Wheels) && self.wheels > 0.0 => {
                (if self.wheels > 5.0 { "wheels.again" } else { "wheels.ask" }, Some((Move::Wheels, "WHEELS")))
            }
            Leg::Downwind => ("", None),
            Leg::Base if self.taken => ("turn.auto", None),
            Leg::Base if self.mine(Part::Turn) => {
                let off = remainder(a.steer.heading() - jet.vel.heading(), 2.0 * PI);
                let want = if doing.own.is_some() { by_hand::go(&self.asking, jet, 1.9 * off, a.steer.elevation(), false) } else if off.abs() < deg(1.5) { None } else { Some((Move::Fly([(off / deg(14.0)).clamp(-1.0, 1.0) as f32, 0.0]), "")) };
                (if self.free > TURN_WAITS { "turn.again" } else { "turn.ask" }, want)
            }
            Leg::Base => ("turn.auto", None),
            Leg::Final if a.flare => ("flare.ask", Some((Move::Fly([0.0, 1.0]), "NOSE UP"))),
            // One thing at a time, and the line comes first.
            Leg::Final if self.mine(Part::Speed) && (to_line(frame).abs() < deg(4.0) || a.fast.abs() > 22.0 * KT && (doing.own.is_none() || super::bank(jet).abs() < deg(20.0))) && self.pushed(a.fast) => {
                let push = if a.fast > 6.0 * KT {
                    Some((Move::Power(-1.0), "SLOWER"))
                } else if a.fast < -6.0 * KT {
                    Some((Move::Power(1.0), "FASTER"))
                } else {
                    None
                };
                self.prompt.fill("speed", format!("{:.0}", (to_kt(a.speed) / 5.0).round() * 5.0));
                ("speed.ask", push)
            }
            Leg::Final if self.mine(Part::Line) => {
                let (off, short) = (to_line(frame), a.steer.elevation() - jet.vel.elevation());
                let gentle = |x: f64, full: f64| if x.abs() < full * 0.15 { 0.0 } else { (x / full).clamp(-1.0, 1.0) as f32 };
                let way = [gentle(off, deg(10.0)), gentle(short, deg(3.0))];
                let want = if doing.own.is_some() { by_hand::go(&self.asking, jet, off, a.steer.elevation(), true) } else { (way != [0.0; 2]).then_some((Move::Fly(way), "")) };
                (if self.free > LINE_WAITS && want.is_some() { "line.again" } else { "line.ask" }, want)
            }
            Leg::Final => ("final.auto", None),
            Leg::Initial if self.again && self.time < 6.0 => ("landing.again", None),
            Leg::Initial | Leg::Home => {
                self.prompt.fill("side", if side < 0.0 { "left" } else { "right" }.into());
                ("break.wait", None)
            }
            _ => ("", None),
        };
        self.prompt.show(moment, control);
        false
    }

    /// The wheels go down once and stay there, however often they are asked for.
    pub fn allows(&mut self, order: Order) -> bool {
        if order != Order::Gear {
            return order != Order::Restart || self.wide;
        }
        let now = !self.lowered && self.leg == Leg::Downwind && self.mine(Part::Wheels);
        self.lowered |= now;
        now
    }
    /// Whether the speed wants doing something about, not changing its mind at every knot.
    fn pushed(&mut self, fast: f64) -> bool {
        self.pushing = fast.abs() > if self.pushing { 4.0 * KT } else { 9.0 * KT };
        self.pushing
    }
    /// The wheels are being asked for, so that a hand with no key for them can answer.
    pub fn wants_wheels(&self) -> bool {
        self.leg == Leg::Downwind && self.wheels > 0.0 && !self.lowered
    }
}
