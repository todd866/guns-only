//! The rescue winch: a hook on a cable beside the right-hand door, and whatever hangs from it. The load is
//! free to swing, and pulls on the aircraft as it does.

use super::{Below, Helo};
use guns_core::math::{G0, approach, smoothstep};
use guns_core::units::FT;
use guns_core::{DT, V3, v3};

/// Where the cable leaves the boom, body axes.
pub const BOOM: V3 = v3(1.75, 0.98, 0.55);
/// Published for the winches of this class: 250 ft of cable, 600 lb, and up to about 250 ft a minute.
pub const CABLE: f64 = 250.0 * FT;
pub const MOST_LOAD: f64 = 272.0;
pub const REEL: f64 = 250.0 * FT / 60.0;
/// The hook with its weight, and the least cable that is ever out.
pub const HOOK_KG: f64 = 9.0;
pub const HOME: f64 = 0.7;
const SLOW: f64 = HOME + 10.0 * FT;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Winch {
    /// Cable out, metres.
    pub out: f64,
    reel: f64,
    pub hook: V3,
    pub speed: V3,
    /// What hangs from the hook, kg.
    pub load: f64,
    /// Pull in the cable, N.
    pub tension: f64,
    /// The hook or its load rests on something.
    pub down: bool,
    /// Where somebody in the door pushes the cable to, from where it would hang, body axes. A push against the swing stops it.
    pub hand: V3,
}

/// As far as an arm pushes the cable, metres, and how quickly.
pub const ARM: f64 = 0.4;
const PUSH: f64 = 1.2;

impl Winch {
    pub fn new(helo: &Helo) -> Winch {
        let hook = helo.place(BOOM) - V3::UP * HOME;
        Winch { out: HOME, reel: 0.0, hook, speed: helo.vel, load: 0.0, tension: 0.0, down: false, hand: V3::ZERO }
    }

    /// Move the hand on the cable toward a place, for one tick.
    pub fn push(&mut self, to: V3) {
        let to = to.clamp_length(ARM);
        self.hand += (to - self.hand).clamp_length(PUSH * DT);
    }
    /// Where the cable leaves the aircraft now, body axes.
    fn top(&self) -> V3 {
        BOOM + self.hand
    }

    pub fn stowed(&self) -> bool {
        self.out <= HOME + 0.02
    }
    /// How fast the reel turns, either way, 0..1: for its sound.
    pub fn running(&self) -> f64 {
        (self.reel / REEL).abs().min(1.0)
    }
    /// How far the cable leans from straight down, radians.
    pub fn swing(&self, helo: &Helo) -> f64 {
        (helo.place(self.top()) - self.hook).angle_to(V3::UP)
    }
    /// For [`Helo::step`]: where the cable pulls and how hard. A stowed hook is part of the aircraft.
    pub fn pull(&self, helo: &Helo) -> Option<(V3, V3)> {
        let along = (self.hook - helo.place(self.top())).unit_or(-V3::UP);
        (self.tension > 0.0).then_some((self.top(), along * self.tension))
    }

    /// One tick, after the helicopter's. `run` is -1 up .. 1 down.
    pub fn step(&mut self, run: f64, helo: &Helo, wind: impl Fn(V3) -> V3, below: &dyn Below) {
        const PARTS: usize = 4;
        let dt = DT / PARTS as f64;
        let (boom, boom_speed) = (helo.place(self.top()), helo.moves(self.top()));
        // Slower with someone on it, and slowly by itself over the first and last ten feet.
        let loaded = 1.0 - 0.35 * smoothstep(self.load, 0.0, 90.0);
        let end = self.out.min(CABLE - self.out + HOME);
        let near_end = 0.25 + 0.75 * smoothstep(end, HOME, SLOW);
        // Once it lies on something a little slack is enough, and the winchman takes back any more.
        let deep = below.under(self.hook).height - self.hook.y > 0.8;
        let slack = self.out - (boom - self.hook).length() + if deep { 1.6 } else { 0.0 };
        // Dragging behind through water or trees it has to come up.
        let dragging = self.down && self.swing(helo) > 0.45;
        let wanted = if run >= 0.0 && (slack > 3.0 || dragging) { -0.7 * REEL } else if run > 0.0 && slack > 1.5 { 0.0 } else { run.clamp(-1.0, 1.0) * REEL * loaded * near_end };
        self.reel = approach(self.reel, wanted, 1.5 * DT);
        let mass = HOOK_KG + self.load;
        // Square metres of drag: a hook, or a person.
        let area = 0.02 + 0.6 * smoothstep(self.load, 0.0, 80.0);
        let air = helo.air().density;
        let mut pulled = 0.0;
        self.down = false;
        for i in 0..PARTS {
            let end = self.out + self.reel * dt;
            if end <= HOME || end >= CABLE {
                self.reel = 0.0;
            }
            self.out = end.clamp(HOME, CABLE);
            let at = boom - boom_speed * ((PARTS - 1 - i) as f64 * dt);
            let wash = helo.rotor.inflow * 1.6 * (1.0 - smoothstep((at - self.hook).length(), 25.0, 70.0));
            let through = self.speed - wind(self.hook) + V3::UP * wash;
            self.speed += (-V3::UP * G0 - through * (0.5 * air * area * through.length() / mass)) * dt;
            // The crewman's hand steadies it by the door.
            let hand = 2.0 * (1.0 - smoothstep(self.out, 1.5, 4.0));
            self.speed += (boom_speed - self.speed) * (hand * dt);
            self.hook += self.speed * dt;

            let under = below.under(self.hook);
            if self.hook.y < under.height + 0.15 {
                self.down = true;
                if under.wet && self.load == 0.0 {
                    // A bare hook hangs in the water below the boom.
                    self.speed += (under.velocity - self.speed) * (1.2 * dt);
                } else if under.wet {
                    // A person floats, and the water drags on them.
                    self.speed += (under.velocity - self.speed) * (4.0 * dt).min(1.0);
                    self.speed.y += (under.height - self.hook.y) * 12.0 * dt + G0 * dt;
                } else {
                    self.hook.y = under.height + 0.15;
                    let slip = self.speed - under.velocity;
                    self.speed = under.velocity + slip.reject(under.normal) * (1.0 - (6.0 * dt).min(1.0)) + under.normal * slip.dot(under.normal).max(0.0);
                }
            }

            // The cable cannot stretch. Taking back what would stretch it is the pull on both ends.
            let line = self.hook - at;
            let far = line.length();
            if far > self.out {
                let away = line * (1.0 / far);
                let gone = (self.speed - boom_speed).dot(away) - self.reel;
                let back = (gone + 0.25 * (far - self.out) / dt).max(0.0);
                self.speed -= away * back;
                self.hook -= away * (far - self.out);
                pulled += back * mass;
            }
        }
        // Smoothed over a few ticks, as the boom's own give does.
        self.tension += ((pulled / DT).min(12_000.0) - self.tension) * 0.25;
        if self.stowed() && self.load == 0.0 {
            self.tension = 0.0;
        }
    }
}
