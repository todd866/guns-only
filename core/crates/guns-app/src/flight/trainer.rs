//! The trainer in a jet's place. Lessons, missions, the runway, friends and the ways to help a player all know the jet
//! and its [`Stick`]. This turns what they ask into what a pilot's arm would do in an aircraft with no computer, flies
//! that, and shows the result as a jet again. A player's own hands go straight through.

use super::{Flight, Intent};
use crate::wing::{Body, Order};
use crate::wing::touch::Build;
use crate::land::Land;
use crate::runway::{Fault, Rollout, Touchdown};
use guns_core::frame::{Dials, Leg, Surfaces};
use guns_core::math::{G0, approach, cos, lag};
use guns_core::units::{KT, deg};
use guns_core::{DT, EventKind, JetFrame, JetKind, Livery, V3};
use guns_flight::frame::F22;
use guns_flight::helo::Under;
use guns_flight::trainer::{Broken, Hands, Help, Start, Trainer, data};
use guns_flight::{Power, Stick, steady_wind};

/// The flaps come up above this and the wheels may not come down, m/s.
const LIMIT: f64 = 240.0 * KT;
/// Fastest roll that help asks for, rad/s: a share of what `Stick::roll` gives in the jet.
const HELPED_ROLL: f64 = 2.6;
/// Seconds for an arm to put all of its weight on the stick or take it off. A key is quicker than that.
const HAUL: f64 = 0.60;
/// Fuel for a lesson, lb.
const FUEL: f64 = 2_200.0;

pub struct Seat {
    pub trainer: Trainer,
    hands: Hands,
    arm: Arm,
    /// How fast it speeds up, for whoever works the throttles.
    speeding: f64,
    /// Held up on two wheels at this angle after a landing, which rises slowly.
    held: f64,
}

/// An instructor's arm: he knows how hard to pull for a load at this speed, sees what he gets, and puts the rest right.
#[derive(Default)]
struct Arm {
    pull: f64,
    felt: f64,
    asked: f64,
}

impl Arm {
    fn load(&mut self, t: &Trainer, g: f64, most: f64) -> f64 {
        self.felt += (t.g - self.felt) * lag(DT, 0.12);
        let press = 0.5 * t.air().density * t.tas() * t.tas() * data::AREA;
        let each = data::feel::WEIGHT + 6.5 * data::feel::SPRING * t.mass() * G0 / press.max(1.0);
        let over = (t.gauge() - most).max(0.0);
        self.pull = (self.pull + ((g - self.felt) * 0.35 * each - 60.0 * over) * DT).clamp(-20.0, 30.0);
        let turning = t.rates.y - G0 * (self.felt - 1.0) / t.vel.length().max(40.0);
        // Slow, the nose answers late: he moves the stick further at first and takes it off again.
        let sluggish = (each - 5.0).max(0.0);
        // Whatever was in the trim, he feels it before anything bends.
        let hard = 4.0 * each * (t.g - 5.9).max(0.0);
        let force = (g - 1.0) * each + self.pull + 1.1 * sluggish * (g - self.felt) - (9.0 + 3.2 * sluggish) * turning - 30.0 * over - hard;
        (force / if force > 0.0 { data::feel::PULL } else { data::feel::PUSH }).clamp(-1.0, 1.0)
    }
}

impl Seat {
    /// What the round dials show.
    fn dials(&self) -> Dials {
        let t = &self.trainer;
        let shown = |e: &guns_flight::trainer::Engine| (e.lever() as f32).clamp(0.0, 2.0);
        Dials {
            // Its needle goes no further.
            gauge: t.gauge().min(1.1) as f32,
            rpm: [t.engines[0].speed as f32, t.engines[1].speed as f32],
            fuel: t.fuel_lb as f32,
            flaps: t.surfaces.flaps as f32,
            levers: [shown(&t.engines[0]), shown(&t.engines[1])],
            stick: [(t.surfaces.ailerons / data::travel::AILERONS) as f32, (t.surfaces.tail / data::travel::TAIL.0) as f32],
            shake: t.buffet as f32,
        }
    }

    fn surfaces(&self, head: [f32; 2]) -> Surfaces {
        let s = &self.trainer.surfaces;
        let roll = (s.ailerons / data::travel::AILERONS) as f32;
        let flaps = s.flaps as f32;
        Surfaces {
            flaperon: [flaps; 2],
            aileron: [roll, -roll],
            // Trailing edge up for a pull.
            tail: [-(s.tail / data::travel::TAIL.0) as f32; 2],
            rudder: [-(s.rudder / data::travel::RUDDER.1) as f32; 2],
            brake: s.airbrake as f32,
            gear: s.gear as f32,
            engines_out: [self.trainer.engines[0].speed < 0.25, self.trainer.engines[1].speed < 0.25],
            head,
            ..Default::default()
        }
    }
}

/// A jet's picture with the trainer in it.
pub(super) trait Worn {
    fn worn(self, seat: Option<&Seat>) -> Self;
}
impl Worn for JetFrame {
    fn worn(self, seat: Option<&Seat>) -> JetFrame {
        let Some(seat) = seat else { return self };
        let t = &seat.trainer;
        let head = self.surfaces.head;
        JetFrame {
            kind: JetKind::Swift,
            livery: Livery::School,
            alpha: t.alpha(),
            beta: t.beta(),
            surfaces: seat.surfaces(head),
            dials: seat.dials(),
            throttle: if self.throttle == 0.0 { 0.0 } else { (0.5 * (seat.hands.levers[0] + seat.hands.levers[1])).max(crate::hands::SHORT) },
            running: if t.engines[0].speed >= 0.25 || t.engines[1].speed >= 0.25 { 1.0 } else { 0.0 },
            burner: (0.5 * (t.engines[0].burner + t.engines[1].burner)) as f32,
            // A small wing makes small clouds.
            vapour: 0.35 * self.vapour,
            vortex: 0.0,
            ..self
        }
    }
}

impl Flight {
    /// The same flight from the same beginning, in the trainer.
    pub fn in_the_trainer(mut self) -> Flight {
        let jet = &self.jet;
        let standing = self.rollout.is_some();
        let landing = !standing && jet.gear.down;
        let flaps = if standing { 0.6 } else if landing { 1.0 } else { 0.0 };
        let wind = steady_wind(jet.pos);
        let (_, _, bank) = jet.att.heading_pitch_bank();
        let mut start = Start { pos: jet.pos, vel: jet.vel, bank, fuel_lb: if landing { 1_200.0 } else { FUEL }, flaps, gear: jet.gear.down };
        if landing {
            // Down the same path over the ground at this one's own speed, whatever the jet's was.
            let own = (155.0 + (start.fuel_lb - 1_000.0) / 100.0) * KT;
            let through = jet.tas() * own / jet.cas().max(1.0);
            let path = jet.vel.unit_or(V3::FORWARD);
            let along = path.dot(wind);
            start.vel = path * (along + (along * along + through * through - wind.length_sq()).max(0.0).sqrt());
        }
        let mut trainer = Trainer::new(start, if standing { V3::ZERO } else { wind }, jet.day, Help { damp: true, trim: true });
        if standing {
            trainer.att = jet.att;
            trainer.pos.y = jet.pos.y - crate::runway::standing(0.0) + guns_flight::trainer::STANDS;
            self.jet.gear.down = true;
        }
        let levers = [if standing { 0.0 } else { trainer.lever() }; 2];
        let hands = Hands { levers, flaps, gear: self.jet.gear.down, ..Default::default() };
        trainer.stand_in(&mut self.jet);
        self.command.lever = levers[0];
        self.seat = Some(Box::new(Seat { trainer, hands, arm: Arm::default(), speeding: 0.0, held: 0.0 }));
        if standing {
            self.rollout = Some(Rollout::new(&self.jet, None));
        }
        // Whoever he is to fly with learns in one too.
        self.wing.build = Build::Swift;
        if let Some((_, place)) = &mut self.wing.with {
            *place = place.of(Build::Swift);
        }
        for friend in &mut self.wing.friends {
            for order in &mut friend.orders {
                if let Order::With { place, .. } | Order::Find { place } | Order::Follow { place, .. } = order {
                    *place = place.of(Build::Swift);
                }
            }
            if let Body::Flight(theirs) = &mut friend.body {
                let law = theirs.jet.law;
                let taken = std::mem::replace(&mut **theirs, Flight::new(law));
                **theirs = taken.in_the_trainer();
            }
        }
        self
    }

    /// One tick. `asked` is the player's stick, or that of whatever is helping him.
    pub(super) fn fly_the_trainer(&mut self, intent: &Intent, asked: Stick, land: &dyn Land) {
        let Some(mut seat) = self.seat.take() else { return };
        let grounded = self.rollout.is_some();
        let mut stick = asked;

        // The aircraft has nothing that saves it. The man behind does, a little sooner than a machine would, and gives
        // it back in a climb.
        let was = self.safety.flying.is_some();
        let at_the_runway = match self.circuit.leg {
            Leg::Away => self.jet.pos.y - land.height(self.jet.pos.x, self.jet.pos.z) < 60.0,
            // He lets a student come in a little low or to one side, and not a lot.
            Leg::Final => {
                let a = &self.approach;
                self.runway.is_some_and(|r| crate::runway::landing(&self.jet, &r)) || a.active && a.vertical > -14.0 && a.lateral.abs() < 260.0 && self.jet.vel.y > -11.0
            }
            _ => grounded,
        };
        self.safety.watch(&self.jet, &asked, land, at_the_runway || self.pull_up == crate::safety::PullUp::Off, false);
        let is = self.safety.flying.is_some();
        if is {
            stick = self.safety.stick(&self.jet);
            (self.thumb, self.helper) = (None, None);
        }
        if is != was {
            self.tell(if is { EventKind::GcasOn } else { EventKind::GcasOff });
        }

        let stick = if grounded { stick } else { self.keep_apart(stick, is) };

        let own = matches!(intent, Intent::Hands(_)) && !is && self.avoid.flying.is_none() && stick.g.is_none();
        self.take_the_controls(&mut seat, intent, &stick, own);
        let t = &mut seat.trainer;
        // The wake was worked out for the jet's wing. This one is a fifth of the F-22's area and little more than half as wide.
        let mut felt = self.jet.outside;
        let smaller = F22.wing_area / self.jet.frame.wing_area;
        (felt.force, felt.moment) = (felt.force * (0.20 * smaller), felt.moment * (0.115 * smaller * F22.span / self.jet.frame.span));
        t.outside = felt;
        let before = t.vel.length();
        let below = |at: V3| Under::level(land.height(at.x, at.z));
        t.step(&seat.hands, steady_wind, &below);
        seat.speeding += ((t.vel.length() - before) / DT - seat.speeding) * lag(DT, 0.5);
        t.stand_in(&mut self.jet);
        self.command.lever = 0.5 * (seat.hands.levers[0] + seat.hands.levers[1]);
        self.command.g = t.g;
        let (touched, broken, on_wheels) = (t.touched, t.broken, t.on_ground());
        self.seat = Some(seat);
        self.meet_the_runway(touched.map(|t| t.sink), broken, on_wheels, land);
    }

    /// Turn a stick into what an arm, two feet and a hand on the throttles do.
    fn take_the_controls(&mut self, seat: &mut Seat, intent: &Intent, stick: &Stick, own: bool) {
        let Seat { trainer: t, hands: h, arm, speeding, held } = seat;
        let grounded = self.rollout.is_some();
        let cas = t.cas();
        let (_, nose, _) = t.att.heading_pitch_bank();

        // The throttles.
        let lever = match stick.power {
            Power::Lever(x) => super::share(x),
            Power::Speed(wanted) => {
                // What holds it here, and what brings the speed: he looks at how fast it is changing.
                let climbing = t.mass() * G0 * t.vel.unit_or(V3::FORWARD).y;
                let quicker = (0.35 * (wanted - cas)).clamp(-2.5, 2.5) - 0.8 * *speeding;
                let push = t.drag + climbing + t.mass() * quicker;
                t.lever_for((push / data::LBF).max(0.0)).min(if self.circuit.leg == Leg::None { 2.0 } else { 1.0 })
            }
        };
        // Idle as the nose comes up, and not later: it carries twenty knots that it has to lose.
        let lever = if !own && self.approach.flare && self.approach.active && !grounded && matches!(stick.power, Power::Speed(_)) { 0.0 } else { lever };
        h.levers = [lever; 2];

        // Wheels, and the flaps that go with them.
        h.gear = self.jet.gear.down;
        let quick = cas > LIMIT;
        let slow = self.jet.gear.down && !quick;
        h.flaps = if !slow { 0.0 } else if matches!(self.circuit.leg, Leg::Final | Leg::RollOut) { 1.0 } else { 0.6 };
        // After the wheels are up they stay half down until it is fast enough to do without.
        if !self.jet.gear.down && self.circuit.leg == Leg::Away && cas < 190.0 * KT {
            h.flaps = 0.6;
        }
        // His own when he has it in his hand: see `Jet::brake_out`.
        h.airbrake = self.jet.brake_out.unwrap_or(lever < 0.03 && !grounded && !self.jet.gear.down && cas > 250.0 * KT);
        let alone = matches!(intent, Intent::Hands(c) if c.unhelped);

        if grounded {
            let helped = !alone && (stick.yaw + stick.roll).abs() < 0.02;
            let line = self.runway.map_or(0.0, |r| (-0.008 * r.place(t.pos).cross).clamp(-0.05, 0.05) - r.off_heading(t.att.forward().heading()));
            h.yaw = if helped { (6.0 * line - 1.5 * t.rates.z).clamp(-1.0, 1.0) } else { (stick.yaw + stick.roll).clamp(-1.0, 1.0) };
            h.roll = (-2.0 * t.att.heading_pitch_bank().2).clamp(-1.0, 1.0);
            let landed = self.rollout.is_some_and(|r| r.touchdown.is_some()) && lever < 0.5;
            // The nose comes up smoothly: snatched, a light one leaps back into the air.
            *held = match landed {
                true if cas < t.approach_speed() - 24.0 * KT => (*held + deg(1.0) * DT).min(deg(11.0)),
                true => *held,
                false => deg(7.5),
            };
            let up = own && stick.pitch.abs() > 0.03;
            h.pull = if up {
                stick.pitch
            } else if landed && cas > 100.0 * KT || !landed && stick.pitch > 0.0 {
                (0.26 + 4.0 * (*held - nose) - 2.5 * t.rates.y).clamp(0.0, 1.0)
            } else {
                0.0
            };
            h.brakes = if self.jet.brake_out.filter(|_| alone).unwrap_or(lever < 0.08) && cas < 105.0 * KT && nose < deg(3.0) { 1.0 } else { 0.0 };
            *arm = Arm::default();
            return;
        }
        (h.brakes, *held) = (0.0, nose);
        h.yaw = stick.yaw;
        if own {
            if !t.help.trim {
                // He is handed it in trim.
                t.trim += arm.pull / data::feel::SPRING;
                t.help.trim = true;
            }
            (h.pull, h.roll) = (approach(h.pull, stick.pitch, DT / HAUL), stick.roll);
            *arm = Arm { pull: 0.0, felt: t.g, asked: t.g };
            return;
        }
        // One hand on the stick is enough: the trim would only pull against it.
        t.help.trim = false;
        let level = 1.0 / cos(self.jet.lift_bank()).max(0.5);
        let g = stick.g.unwrap_or(if stick.pitch >= 0.0 { level + stick.pitch * (t.most_g(0.75) - level).max(0.0) } else { level + 1.6 * stick.pitch });
        // He pulls smoothly, and no harder than the wing has to give or the aircraft is built for.
        let most = t.most_g(0.75).min(5.5);
        arm.asked += (g.clamp(-1.0, most.max(1.0)) - arm.asked).clamp(-5.0 * DT, 5.0 * DT);
        let asked = arm.asked;
        h.pull = arm.load(t, asked, 0.80);
        let wanted = stick.roll * HELPED_ROLL;
        h.roll = (wanted / t.quickest_roll() + 0.10 * (wanted - t.rates.x)).clamp(-1.0, 1.0);
    }

    fn meet_the_runway(&mut self, sink: Option<f64>, broken: Option<Broken>, on_wheels: bool, land: &dyn Land) {
        let at = self.jet.pos;
        let earth = land.height(at.x, at.z);
        if at.y < land.roof(at.x, at.z, 3.0).min(earth + 300.0) {
            return self.crash(None);
        }
        let judged = self.runway.and_then(|r| Touchdown::judge(&self.jet, &r));
        if let Some(why) = broken {
            let fault = match why {
                Broken::Landing => Some(Fault::TooHard),
                _ if !self.jet.gear_locked() && self.runway.is_some_and(|r| r.beside(r.place(at))) => Some(Fault::WheelsUp),
                _ => judged.and_then(|t| t.fault),
            };
            return self.crash(fault);
        }
        let lever = self.command.lever;
        if on_wheels && self.rollout.is_none() {
            let Some(mut touch) = judged else { return self.crash(Some(Fault::OffTheRunway)) };
            touch.sink = sink.unwrap_or(touch.sink);
            if touch.fault.is_some_and(Fault::fatal) {
                return self.crash(touch.fault);
            }
            // One that settles back in the first moments of a take-off has not landed.
            let landed = self.circuit.leg != Leg::Away;
            self.rollout = Some(Rollout::new(&self.jet, landed.then_some(touch)));
            if landed {
                self.tell(EventKind::Touchdown);
                if let Some(e) = self.events.last_mut() {
                    e.strength = (touch.sink / 3.0) as f32;
                }
            }
        } else if let Some(on) = &mut self.rollout {
            let stopped = on.follow(&self.jet, lever);
            let paved = self.runway.is_some_and(|r| r.beside(r.place(at)) && r.place(at).cross.abs() < 0.5 * r.width + 4.0);
            if !on_wheels && crate::runway::wheels_over(&self.jet, earth) > 0.6 {
                // Off again: after a landing it comes back to that one if it only skipped.
                let leaves = lever > 0.6 || on.touchdown.is_none();
                self.rollout = None;
                self.circuit.leg = if leaves { Leg::Away } else { Leg::Final };
            } else if !paved && self.jet.vel.length() > 3.0 {
                self.crash(Some(Fault::OffTheRunway));
            } else if stopped {
                self.tell(EventKind::Stopped);
            }
        }
    }
}
