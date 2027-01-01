//! Between a person and the sticks. Nothing here changes how the aircraft flies: it moves the same four controls a
//! pilot has, no further and hardly faster than a pilot could.
//!
//! - [`Help::None`]: the sticks go straight to the blades.
//! - [`Help::Steady`]: the aircraft's own stabilisation, and nothing else. The cyclic and the pedals go where the pilot
//!   has them, from a middle that the trim moves, and a rate damping opposed to turning is added, with a tenth of
//!   the control's travel and no more. It holds nothing: not an attitude, a height, a heading or a place.
//! - [`Help::Easy`]: the stick asks for a speed over the ground, and letting go of everything is a hover. For one thumb on
//!   glass, and for the lessons and the computer, which have the aircraft.
//! - `Ask::attitude`: a lesson holds an attitude it has worked out, on the lever it has worked out.
//! - [`Spot`]: one thumb drags a place about on the ground, and the helicopter goes there.
//!
//! Whoever flies with `Steady` and has the whole aircraft is in [`super::instructor`]: a hand that moves these sticks.

use super::data::NEVER_EXCEED;
use super::{Below, Helo, STANDS, Sticks};
use guns_core::math::{G0, approach, atan, cos, lag, lerp, smoothstep, tan, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, V3};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Help {
    None,
    Steady,
    #[default]
    Easy,
}

impl Help {
    /// The aircraft's own stabilisation is at work.
    pub fn damped(self) -> bool {
        self == Help::Steady
    }
}

/// The most the stabilisation may add to a control: a tenth of its travel, either way.
pub const AUTHORITY: f64 = 0.10;
/// How hard it opposes turning, in each control's travel for every radian a second. The most comes at about six degrees a
/// second of pitch, twelve of roll and five of yaw, which is where a helicopter that is only drifting about never gets.
/// Set by [`super::instructor`] and `tests/helo/law.rs`: a tenth more lever swings the nose a third as far in four seconds.
const PITCH: f64 = 0.95;
const ROLL: f64 = 0.48;
const YAW: f64 = 1.25;
/// After a trim press a control is followed again once it is this near its middle.
pub const BACK: f64 = 0.03;

/// One control's rate damping, within [`AUTHORITY`].
pub fn damping(rate: f64, gain: f64) -> f64 {
    (-gain * rate).clamp(-AUTHORITY, AUTHORITY)
}

/// What a person asks for this tick. Sticks are -1..1: pitch pulled back, roll and yaw to the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    pub help: Help,
    /// Where the pilot has the cyclic, from the middle it has been trimmed to.
    pub pitch: f64,
    pub roll: f64,
    /// Where the pilot has the pedals, from the middle they have been trimmed to.
    pub yaw: f64,
    /// The collective lever itself, 0..1, unless a lesson has it.
    pub lever: f64,
    /// The wheel brakes, 0..1.
    pub brakes: f64,
    /// The trim button, held or tapped. As it goes down, and again as it comes up, wherever the cyclic and the pedals are
    /// becomes their middle, and nothing moves until the thumb is back.
    pub trim: bool,
    /// Up or down, -1..1, for [`Help::Easy`]. Nothing holds the height.
    pub climb: f64,
    /// Keep this speed ahead while the stick is let go, m/s, instead of stopping.
    pub cruise: Option<f64>,
    /// A lesson holds just this attitude, nose up and bank right, radians, on the lever it asks for: somebody else's idea of
    /// what the stick means.
    pub attitude: Option<(f64, f64)>,
    /// What "standing still" means: how the ship moves, when working over one.
    pub carry: V3,
}

/// What the aircraft should be doing, whoever worked it out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Want {
    /// Over the ground, level.
    velocity: V3,
    /// Where the nose should be when slow.
    heading: f64,
    /// Upward, m/s.
    climb: f64,
}

/// The part that remembers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hands {
    /// The middle the cyclic and the pedals spring to: fore and aft, across, and right pedal.
    pub mark: [f64; 3],
    /// After a trim, a control whose stick has not come back to its middle yet.
    waiting: [bool; 3],
    /// The trim button was down on the last tick.
    trimming: bool,
    /// How much of the stabilisation is at work. It comes in and goes out over a second, so that switching it moves nothing.
    share: f64,
    /// What the stabilisation is adding to each control now, for the glass.
    pub added: [f64; 3],
    /// Slowly found positions that leave nothing to correct.
    pitch: f64,
    roll: f64,
    yaw: f64,
    collective: f64,
    /// The stick's middle, for a lesson.
    middle: (f64, f64),
    heading: f64,
    /// Where to stay, and at what height above sea level.
    place: Option<V3>,
    height: Option<f64>,
    /// Share of full acceleration there is power for, 0..1.
    eager: f64,
    /// Climb being asked for, eased like the rest.
    climb: f64,
    /// Lean that has been needed against wind and drag, m/s2, world axes.
    lean: V3,
    /// Speed ahead that is being asked for, eased so that nobody is thrown about.
    ahead: f64,
    aside: f64,
    before: Option<Help>,
    /// Highest the collective may go for now.
    ceiling: f64,
    /// Collective that holds the rotor's speed in a glide.
    glide: f64,
    /// Gliding without engines, and near enough to the ground to slow down.
    flare: bool,
}

/// Fastest that `Easy` goes with the stick right forward, backward and sideways, m/s.
pub const EASY_AHEAD: f64 = 72.0;
const EASY_BACK: f64 = 8.0;
const EASY_ASIDE: f64 = 11.0;
const EASY_CLIMB: f64 = 7.0;
/// Fastest descent with little speed: half of what begins to put a rotor into its own wake.
const SLOW_SINK: f64 = 2.8;

impl Hands {
    /// Whether the stabilisation is at work, in whole or in part.
    pub fn steadied(&self) -> bool {
        self.share > 0.0
    }

    /// Sticks for this tick.
    pub fn sticks(&mut self, ask: &Ask, helo: &Helo, below: &dyn Below) -> Sticks {
        if let Some(attitude) = ask.attitude {
            return self.lesson(attitude, ask, helo);
        }
        if self.before != Some(ask.help) {
            self.take_over(helo);
            self.before = Some(ask.help);
        }
        match ask.help {
            Help::None => self.plain(ask, helo, false),
            Help::Steady => self.plain(ask, helo, true),
            Help::Easy => {
                let want = self.easy(ask, helo, below);
                self.fly(&want, ask.carry, helo, below)
            }
        }
    }

    /// The pilot's own cyclic and pedals, from the middle they are trimmed to; the lever as it is asked for; and, while the
    /// stabilisation is on, its rate damping. A trim moves the middle to where the controls are, and holds each one there until
    /// its stick is back, so that nothing jumps.
    fn plain(&mut self, ask: &Ask, helo: &Helo, damped: bool) -> Sticks {
        let held = [ask.pitch, ask.roll, ask.yaw];
        // Going down and coming up, the trim does the same: where each control is becomes its middle, and a stick that is still
        // out leaves it there until the thumb is back. Between the two the sticks are live.
        if ask.trim != self.trimming {
            for i in 0..3 {
                if !self.waiting[i] {
                    self.mark[i] = (self.mark[i] + held[i]).clamp(-1.0, 1.0);
                    self.waiting[i] = held[i].abs() > BACK;
                }
            }
        }
        self.trimming = ask.trim;
        self.share = approach(self.share, f64::from(u8::from(damped)), DT);
        let r = helo.rates;
        let mut out = Sticks { collective: ask.lever.clamp(0.0, 1.0), brakes: ask.brakes.max(brakes(helo, ask.lever)), ..Default::default() };
        for (i, (now, rate, gain)) in [(&mut out.pitch, r.y, PITCH), (&mut out.roll, r.x, ROLL), (&mut out.yaw, r.z, YAW)].into_iter().enumerate() {
            // The stick is nearly back: from here it is followed again, from where it is, so that nothing jumps.
            if self.waiting[i] && held[i].abs() <= BACK {
                self.waiting[i] = false;
                self.mark[i] = (self.mark[i] - held[i]).clamp(-1.0, 1.0);
            }
            *now = if self.waiting[i] { self.mark[i] } else { (self.mark[i] + held[i]).clamp(-1.0, 1.0) };
            self.added[i] = damping(rate, gain) * self.share;
            *now = (*now + self.added[i]).clamp(-1.0, 1.0);
        }
        out
    }

    /// Start from where the sticks are, so that changing the help never jolts the aircraft. The trim and the stabilisation are
    /// the aircraft's own, and stay.
    fn take_over(&mut self, helo: &Helo) {
        let (heading, pitch, bank) = helo.att.heading_pitch_bank();
        let s = helo.servos;
        let (mark, waiting, share, added, before) = (self.mark, self.waiting, self.share, self.added, self.before);
        *self = Hands {
            pitch: s.pitch,
            roll: s.roll,
            yaw: s.yaw,
            collective: s.collective,
            ceiling: s.collective + 0.1,
            glide: 0.06,
            middle: (pitch.clamp(-deg(10.0), deg(10.0)), bank.clamp(-deg(4.0), deg(4.0))),
            heading,
            climb: helo.vel.y,
            eager: 1.0,
            ahead: helo.vel.dot(V3::from_heading(heading, 0.0)),
            mark,
            waiting,
            share,
            added,
            before,
            ..Default::default()
        };
    }

    /// A lesson has the aircraft: it holds the attitude it has worked out, keeps the nose where it was put while slow, and asks
    /// for the lever itself.
    fn lesson(&mut self, (pitch, bank): (f64, f64), ask: &Ask, helo: &Helo) -> Sticks {
        let (heading, _, _) = helo.att.heading_pitch_bank();
        let lifted = !helo.on_ground();
        if !lifted {
            // On the wheels the ground decides the attitude, and what was needed in the air comes off the stick: leaning on it
            // there is how helicopters are rolled over, the more so with the rotor slow.
            for found in [&mut self.pitch, &mut self.roll, &mut self.yaw] {
                *found *= 1.0 - lag(DT, 1.5);
            }
        }
        let speed = helo.vel.flat().length();
        let fast = smoothstep(speed, 18.0, 28.0);
        self.heading = if ask.yaw != 0.0 || fast > 0.5 { heading } else { self.heading };
        let hold = 1.2 * wrap_pi(self.heading - heading) * (1.0 - fast) + 0.7 * ask.yaw * (1.0 - 0.6 * fast);
        let spin = hold + fast * G0 * tan(bank.clamp(-1.0, 1.0)) / speed.max(15.0) + fast * 1.0 * slip(helo);
        let mut out = self.hold(pitch, bank, spin, lifted, helo);
        out.collective = ask.lever;
        out.brakes = ask.brakes.max(brakes(helo, ask.lever));
        out
    }

    /// Attitude and turning rate to cyclic and pedals.
    fn hold(&mut self, pitch: f64, bank: f64, spin: f64, learn: bool, helo: &Helo) -> Sticks {
        let (_, pitch_now, bank_now) = helo.att.heading_pitch_bank();
        let r = helo.rates;
        // Turning while banked needs the nose to come round and up together.
        let (sb, cb) = guns_core::math::sin_cos(bank_now);
        let want_q = (1.4 * (pitch - pitch_now)).clamp(-0.45, 0.45) * cb + spin * sb;
        let want_p = (2.0 * wrap_pi(bank - bank_now)).clamp(-0.9, 0.9);
        let want_r = (spin * cb).clamp(-0.8, 0.8);
        let (eq, ep, er) = (want_q - r.y, want_p - r.x, want_r - r.z);
        if learn {
            let near = |x: f64| x.clamp(-1.0, 1.0);
            self.pitch = near(self.pitch + 1.5 * eq * DT);
            self.roll = near(self.roll + 0.8 * ep * DT);
            self.yaw = near(self.yaw + 1.2 * er * DT);
        }
        let end = |x: f64| x.clamp(-1.0, 1.0);
        Sticks { collective: 0.0, pitch: end(self.pitch + 1.6 * eq), roll: end(self.roll + 0.42 * ep), yaw: end(self.yaw + 1.1 * er), brakes: 0.0 }
    }

    /// What the sticks mean in `Easy`.
    fn easy(&mut self, ask: &Ask, helo: &Helo, below: &dyn Below) -> Want {
        let heading = helo.att.heading_pitch_bank().0;
        let relative = (helo.vel - ask.carry).flat();
        let fast = smoothstep(relative.length(), 14.0, 24.0);
        let push = ask.pitch < -0.02 || ask.pitch > 0.02;
        let asked = match ask.cruise {
            Some(speed) if !push => speed,
            _ if ask.pitch < 0.0 => -ask.pitch * EASY_AHEAD,
            _ => -ask.pitch * EASY_BACK,
        };
        // Up to speed gently; slowing down may be quicker, as people let go when they want to stop.
        let quick = helo.rotor.make == &super::data::GUNSHIP;
        let brake = asked.abs() < self.ahead.abs();
        let rate = match (quick, brake) {
            (true, true) => 5.2,
            (true, false) => 4.0,
            (false, true) => 3.6,
            (false, false) => 3.0,
        };
        self.ahead = approach(self.ahead, asked, rate * DT);
        self.aside = approach(self.aside, ask.roll * EASY_ASIDE * (1.0 - fast), 3.0 * DT);
        let turn = ask.yaw * lerp(0.75, 0.25, fast) + ask.roll * fast * (G0 * if quick { 0.88 } else { 0.62 } / relative.length().max(20.0)).min(0.32);
        self.heading = wrap_pi(self.heading + turn * DT);
        // Never let the wish run far ahead of the nose.
        self.heading = wrap_pi(heading + wrap_pi(self.heading - heading).clamp(-0.6, 0.6));
        let nose = V3::from_heading(self.heading, 0.0);
        let mut velocity = nose * self.ahead + V3::UP.cross(nose) * self.aside;

        let still = asked == 0.0 && ask.roll == 0.0 && self.ahead.abs() < 0.3 && self.aside.abs() < 0.3 && relative.length() < 1.5;
        velocity += self.stay(still, ask.carry, helo);

        let climb = if ask.climb > 0.0 { ask.climb * EASY_CLIMB } else { -ask.climb * -lerp(SLOW_SINK, 8.0, smoothstep(helo.tas(), 18.0, 30.0)) };
        let climb = self.keep_height(climb, helo, below);
        Want { velocity: velocity + ask.carry.flat(), heading: self.heading, climb }
    }

    /// Stay over a place, which moves with `carry`.
    fn stay(&mut self, still: bool, carry: V3, helo: &Helo) -> V3 {
        if !still || helo.on_ground() {
            self.place = None;
            return V3::ZERO;
        }
        let place = self.place.get_or_insert(helo.pos.flat());
        *place += carry.flat() * DT;
        ((*place - helo.pos).flat() * 0.45).clamp_length(3.0)
    }

    /// Climb at `rate`, or stay at the height where that was let go.
    fn keep_height(&mut self, rate: f64, helo: &Helo, below: &dyn Below) -> f64 {
        if rate != 0.0 || helo.on_ground() {
            self.height = None;
            return rate;
        }
        let height = *self.height.get_or_insert(helo.pos.y + 1.5 * helo.vel.y);
        // Hold the height above sea level, but not into rising ground.
        let clear = highest_ahead(helo, below) + STANDS + lerp(1.5, 25.0, smoothstep(helo.vel.flat().length(), 5.0, 40.0));
        (0.7 * (height.max(clear) - helo.pos.y)).clamp(-3.0, 6.0)
    }

    /// Velocity, heading and climb to sticks.
    fn fly(&mut self, want: &Want, carry: V3, helo: &Helo, below: &dyn Below) -> Sticks {
        if helo.available <= 0.0 {
            return self.glide(want, helo, below);
        }
        let (heading, _, bank) = helo.att.heading_pitch_bank();
        let speed = helo.vel.flat().length();
        let fast = smoothstep((helo.vel - carry).flat().length(), 14.0, 24.0);
        let nose = V3::from_heading(heading, 0.0);
        let side = V3::UP.cross(nose);

        // Lean to change speed: a tenth of a g for every two metres a second that are missing.
        let missing = want.velocity - helo.vel.flat();
        if missing.length() < 4.0 && !helo.on_ground() {
            self.lean = (self.lean + missing * (0.06 * DT)).clamp_length(1.5);
        }
        let quick = helo.rotor.make == &super::data::GUNSHIP;
        let mut lean = (missing * lerp(0.55, 0.40, fast) + self.lean).clamp_length(lerp(2.4, if quick { 7.5 } else { 4.2 }, fast));
        // Height comes before speed: with no power to spare for both, stop pushing the nose down.
        let push = lean.dot(nose);
        lean -= nose * (push - push.min(lerp(-0.6, 3.0, self.eager)));
        // Drag has to be met too. This is about what it is at each speed.
        let air = helo.velocity_in_air.dot(nose);
        let drag = 0.0002 * air * air.abs();
        let near_ground = 1.0 - smoothstep(helo.height, 1.0, 6.0);
        let most = lerp(deg(if quick { 28.0 } else { 20.0 }), deg(8.0), near_ground);
        let want_pitch = (deg(HOVER_NOSE) * (1.0 - fast) - atan((lean.dot(nose) + drag) / G0)).clamp(-most, most);
        let want_bank = (atan(lean.dot(side) / G0) + deg(HOVER_BANK) * (1.0 - fast)).clamp(-lerp(most, deg(35.0), fast), lerp(most, deg(35.0), fast));

        let hold = (1.1 * wrap_pi(want.heading - heading)).clamp(-0.7, 0.7);
        let follow = G0 * tan(bank.clamp(-0.8, 0.8)) / speed.max(15.0) + 1.0 * slip(helo);
        // A main wheel is down and the wings are not level: it is on one wheel, and still flying. It is held level, as it is
        // pitched, with the rotor loaded, because about one wheel a helicopter rolls over.
        let (_, nose_now, bank_now) = helo.att.heading_pitch_bank();
        let on_one_wheel = helo.wheels[0].load + helo.wheels[1].load > 3e3 && bank_now.abs() >= ONE_WHEEL;
        let (want_pitch, want_bank) = if on_one_wheel { (nose_now, 0.0) } else { (want_pitch, want_bank) };
        // The tail wheel hangs lowest and comes down first. It is not a landing until the main wheels are, and level.
        let grounded = helo.wheels[0].load + helo.wheels[1].load > 3e3 && !on_one_wheel;
        let mut out = if grounded {
            // On the wheels the ground decides the attitude. Leaning on the stick there is how helicopters
            // are rolled over.
            self.pitch += (0.0 - self.pitch) * lag(DT, 1.5);
            self.roll += (0.0 - self.roll) * lag(DT, 1.5);
            let r = helo.rates;
            Sticks { pitch: self.pitch - 0.5 * r.y, roll: self.roll - 0.3 * r.x, yaw: self.yaw - 0.8 * r.z, ..Default::default() }
        } else {
            self.hold(want_pitch, want_bank, lerp(hold, follow, fast), true, helo)
        };

        out.collective = self.lift(want, grounded, helo, below);
        out.brakes = if grounded && (want.velocity - carry.flat()).length() < 1.0 { gently(helo, carry) } else { 0.0 };
        out
    }

    fn lift(&mut self, want: &Want, grounded: bool, helo: &Helo, below: &dyn Below) -> f64 {
        let under = below.under(helo.pos);
        // Come down more and more gently, so that the wheels arrive well inside what the legs can take.
        let near = helo.height.max(0.0);
        // Near a deck the deck's own rising and falling counts.
        let rising = under.velocity.y * (1.0 - smoothstep(near, 2.0, 7.0));
        let gentle = -(0.55 + 0.30 * near).min(9.0);
        self.climb = approach(self.climb, want.climb.max(gentle), 2.5 * DT).max(gentle);
        let climb = self.climb + rising;
        if grounded && want.climb <= 0.0 {
            // Down: take the weight off the rotor, firmly, so that no gust or deck can lift it again.
            self.collective = approach(self.collective, 0.0, 0.35 * DT);
            return self.collective;
        }
        let miss = (climb - helo.vel.y).clamp(-4.0, 4.0);
        let (_, pitch, bank) = helo.att.heading_pitch_bank();
        let leaning = 0.18 * (1.0 / (cos(pitch) * cos(bank)).max(0.6) - 1.0);
        let asked = self.collective + 0.085 * miss + leaning;
        // Mind the gearbox, the engines and the rotor's speed: a ceiling that comes down while any of them
        // is short, and waits a little above the lever otherwise.
        let now = helo.servos.collective;
        let room = (helo.torque_limit() * 0.97 - helo.torque()).min(12.0 * (helo.rotor_speed() - 0.95));
        self.ceiling = (self.ceiling + 1.0 * room * DT).clamp(now - 0.10, now + 0.12);
        let most = self.ceiling.max(0.0);
        // Learn only while the lever is free to do as it is told.
        let short = asked >= most && miss > 0.5;
        self.eager = (self.eager + if short { -0.8 } else { 0.35 } * DT).clamp(0.0, 1.0);
        if asked < most || miss < 0.0 {
            self.collective = (self.collective + 0.045 * miss * DT).clamp(0.0, 1.0);
        }
        asked.min(most).clamp(0.0, 1.0)
    }

    /// No engines: keep the rotor turning with the air coming up through it, fly at the speed that comes
    /// down slowest, then trade that speed for a gentle stop.
    fn glide(&mut self, want: &Want, helo: &Helo, below: &dyn Below) -> Sticks {
        let (heading, pitch, bank) = helo.att.heading_pitch_bank();
        let nose = V3::from_heading(heading, 0.0);
        let ahead = helo.velocity_in_air.dot(nose);
        let near = (helo.pos.y - STANDS - highest_ahead(helo, below)).min(helo.height);
        let (n, sink) = (helo.rotor_speed(), -helo.vel.y);
        let speed = helo.vel.flat().length();
        self.flare |= near < 14.0 + 1.0 * sink + 0.15 * speed;
        if helo.on_ground() {
            // Let the nose down onto the main wheels before the rotor has nothing left.
            let down = helo.wheels[0].load.min(helo.wheels[1].load) > 5e3;
            self.collective = approach(self.collective, 0.0, if down { 0.30 } else { 0.10 } * DT);
            let along = helo.att.unrotate(helo.vel);
            let steer = (along.x / along.z.max(6.0)).clamp(-0.4, 0.4);
            let mut out = self.hold(pitch - deg(4.0), 0.0, 0.8 * steer, false, helo);
            (out.collective, out.brakes) = (self.collective, gently(helo, V3::ZERO));
            return out;
        }
        let (want_pitch, collective) = if !self.flare {
            // At first the lever goes right down, to save the rotor; then it finds where the speed stays.
            self.glide = (self.glide + 0.05 * (n - 1.0) * DT).clamp(0.0, 0.3);
            let hold = self.glide + 1.6 * (n - 1.0);
            // Reaching for speed: nose down in proportion, but not so far that it dives.
            (deg(1.0) + (0.016 * (ahead - 41.0)).clamp(-deg(12.0), deg(14.0)), hold.clamp(0.0, 0.6))
        } else if near > 5.0 && speed > 11.0 {
            // The flare: the nose comes up, the descent stops and the rotor speeds up.
            let up = (deg(15.0) + deg(2.0) * (sink - 0.6 - 0.22 * near)).clamp(deg(10.0), deg(21.0));
            (up, (0.03 + 2.2 * (n - 1.02)).clamp(0.0, 0.4))
        } else {
            // Level it and spend what the rotor has stored.
            let gentle = 0.5 + 0.35 * near;
            let pull = helo.servos.collective + (0.6 * (sink - gentle)).clamp(-0.3, 1.4) * DT;
            (deg(6.0), pull.clamp(0.0, 1.0))
        };
        let turn = wrap_pi(want.velocity.heading() - heading);
        let want_bank = if self.flare || want.velocity.length() < 5.0 { 0.0 } else { (1.2 * turn).clamp(-deg(25.0), deg(25.0)) };
        let fast = smoothstep(speed, 8.0, 14.0);
        let follow = (G0 * tan(bank.clamp(-0.8, 0.8)) / speed.max(15.0) + slip(helo)) * fast;
        self.heading = heading;
        let mut out = self.hold(want_pitch, want_bank, follow, true, helo);
        self.collective = collective;
        out.collective = collective;
        out
    }
}

/// A main wheel down and banked further than this is one wheel, not a landing: the other is in the air.
const ONE_WHEEL: f64 = 0.1;

/// At the hover the mast's lean leaves the nose up, and the tail rotor's push leaves the left wheel low.
const HOVER_NOSE: f64 = 4.0;
const HOVER_BANK: f64 = -2.5;

/// How far the wind is off the nose, as something to turn toward, rad.
fn slip(helo: &Helo) -> f64 {
    let v = helo.att.unrotate(helo.velocity_in_air);
    (v.x / v.z.max(12.0)).clamp(-0.5, 0.5)
}

fn brakes(helo: &Helo, lever: f64) -> f64 {
    if helo.on_ground() && lever < 0.25 { gently(helo, V3::ZERO) } else { 0.0 }
}

/// The main wheels are ahead of the middle, so hard braking at speed would tip it onto its nose.
fn gently(helo: &Helo, carry: V3) -> f64 {
    lerp(1.0, 0.35, smoothstep((helo.vel - carry).flat().length(), 1.0, 3.0))
}

/// The highest thing in the next six seconds of flight, and to each side as far as the blades reach once it
/// is really going somewhere.
fn highest_ahead(helo: &Helo, below: &dyn Below) -> f64 {
    let going = helo.vel.flat();
    let side = V3::UP.cross(going.unit_or(V3::ZERO)) * 9.0;
    let sides: &[f64] = if going.length() > 6.0 { &[0.0, -1.0, 1.0] } else { &[0.0] };
    let place = |i: usize, s: &f64| below.under(helo.pos + going * (i as f64 * 1.2) + side * *s).height;
    (0..6).flat_map(|i| sides.iter().map(move |s| (i, s))).map(|(i, s)| place(i, s)).fold(f64::MIN, f64::max)
}

/// The same, and anything as near as the blades and tail reach, for flying with no eye on them.
fn highest_round(helo: &Helo, below: &dyn Below) -> f64 {
    let high = helo.pos + V3::UP * 60.0;
    let near = (0..8).map(|i| below.under(high + V3::from_heading(i as f64 * 0.785, 0.0) * 11.0).height);
    near.fold(highest_ahead(helo, below), f64::max)
}

/// What the one button does where the player is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Errand {
    /// Land, or take off.
    #[default]
    Wheels,
    /// Send the hook down, or bring it up.
    Winch,
}

/// Flying with one thumb. The thumb drags a place about on the ground and the helicopter goes there and
/// waits above it. Only movement of the thumb counts, so it may be lifted at any time and nothing changes.
/// Drag the place far enough ahead and it keeps its distance: that is cruising.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    /// From the helicopter to the place while cruising, or the place itself.
    offset: V3,
    fixed: Option<V3>,
    /// Which way was up the pad when the thumb landed.
    view: Option<f64>,
    /// Going down to land, or down already.
    pub landing: bool,
    /// The hook is wanted down.
    pub hook_down: bool,
    /// Height above the ground to work at, metres.
    pub work: f64,
    hands: Hands,
    ready: bool,
}

/// What a thumb did since the last tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide {
    pub touching: bool,
    /// Movement right and up the pad, in half-widths of it.
    pub x: f64,
    pub y: f64,
    pub press: bool,
    pub errand: Errand,
    pub carry: V3,
}

/// Beyond this the place travels with the helicopter, metres.
const CRUISING: f64 = 90.0;
const FURTHEST: f64 = 300.0;

impl Spot {
    /// Where the place is now, level with the helicopter, for drawing on the ground.
    pub fn place(&self, helo: &Helo) -> V3 {
        self.fixed.unwrap_or(helo.pos + self.offset)
    }
    pub fn cruising(&self) -> bool {
        self.fixed.is_none()
    }

    /// Forget what was asked and stay here.
    pub fn stop(&mut self, helo: &Helo) {
        self.fixed = Some(helo.pos.flat());
        self.offset = V3::ZERO;
    }

    pub fn sticks(&mut self, slide: &Slide, helo: &Helo, below: &dyn Below) -> Sticks {
        if !self.ready {
            self.hands.take_over(helo);
            self.landing = helo.on_ground() || helo.height < 0.3;
            self.work = if self.landing { WORK } else { helo.height.clamp(6.0, 60.0) };
            let going = helo.vel.flat();
            if going.length() > 15.0 {
                self.offset = going.unit() * reach(going.length());
            } else {
                self.stop(helo);
            }
            self.ready = true;
        }
        let heading = helo.att.heading_pitch_bank().0;
        self.drag(slide, heading, helo);
        if slide.press {
            match slide.errand {
                Errand::Wheels => self.landing = !self.landing,
                Errand::Winch => self.hook_down = !self.hook_down,
            }
        }
        let to = (self.place(helo) - helo.pos).flat();
        let away = to.length();
        // Standing, or lying in water, with the place somewhere else means leaving.
        if (helo.on_ground() || helo.afloat > 0.0) && away > 6.0 {
            self.landing = false;
        }
        let speed = if self.fixed.is_none() { lerp(16.0, EASY_AHEAD, smoothstep(away, CRUISING, FURTHEST)) } else { (0.45 * away).min((3.2 * away).sqrt()).min(20.0) };
        // Something tall in the way is climbed over before it is reached.
        let short = highest_round(helo, below) + STANDS + 5.0 - helo.pos.y;
        let mut velocity = to.unit_or(V3::ZERO) * speed * (if self.landing { 1.0 } else { (1.0 - short / 8.0).clamp(0.05, 1.0) });
        // While it is on the ground the place waits for the helicopter to lift.
        let low = helo.height < 2.5 && !self.landing;
        if helo.on_ground() || low {
            velocity = V3::ZERO;
        }
        // Turn toward somewhere far; for somewhere near, slide across to it with the nose where it is.
        if away > 25.0 {
            self.hands.heading = to.heading();
        }
        let climb = if self.landing {
            // Wait until it is over the place before going down.
            if away < 3.0 + 0.15 * helo.height { -SLOW_SINK } else { self.climb_to(self.work.min(helo.height), helo, below) }
        } else {
            let cruise = smoothstep(helo.vel.flat().length(), 15.0, 45.0);
            self.climb_to(lerp(self.work, 60.0, cruise), helo, below).max(if helo.on_ground() { 1.0 } else { -3.0 })
        };
        let want = Want { velocity: velocity + slide.carry.flat(), heading: self.hands.heading, climb };
        self.hands.fly(&want, slide.carry, helo, below)
    }

    fn drag(&mut self, slide: &Slide, heading: f64, helo: &Helo) {
        if let Some(place) = &mut self.fixed {
            *place += slide.carry.flat() * DT;
        }
        if !slide.touching {
            self.view = None;
            return;
        }
        // The pad keeps the direction it had when the thumb landed, or turning would swing the place round.
        let up = V3::from_heading(*self.view.get_or_insert(heading), 0.0);
        let by = V3::UP.cross(up) * slide.x + up * slide.y;
        if by == V3::ZERO {
            return;
        }
        let mut offset = (self.place(helo) - helo.pos).flat();
        // A quick thumb goes far and a slow one is exact.
        let quick = (by.length() / DT / 5.0).clamp(0.0, 1.0);
        let gain = lerp(9.0, 70.0, quick) + 0.35 * offset.length();
        offset = (offset + by * gain).clamp_length(FURTHEST);
        if offset.length() > CRUISING {
            (self.fixed, self.offset) = (None, offset);
        } else {
            self.fixed = Some((helo.pos + offset).flat());
        }
    }

    /// Toward a height above the ground here and ahead.
    fn climb_to(&self, height: f64, helo: &Helo, below: &dyn Below) -> f64 {
        let ground = highest_round(helo, below);
        (0.6 * (ground + STANDS + height - helo.pos.y)).clamp(-3.5, 7.0)
    }
}

const WORK: f64 = 12.0;

/// How far ahead the place has to be for a speed.
fn reach(speed: f64) -> f64 {
    let (mut low, mut high) = (CRUISING, FURTHEST);
    for _ in 0..30 {
        let middle = 0.5 * (low + high);
        if lerp(16.0, EASY_AHEAD, smoothstep(middle, CRUISING, FURTHEST)) < speed { low = middle } else { high = middle }
    }
    0.5 * (low + high)
}

// The help asks for nothing the aircraft is not cleared for.
const _: () = assert!(EASY_AHEAD < NEVER_EXCEED);
