//! Big soft tyres and a tail wheel, on gravel.

use super::data::Leg;
use guns_core::math::{sin_cos, smoothstep};
use guns_core::{V3, v3};

use crate::helo::Under;

/// What a wheel stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub under: Under,
    /// 0 firm .. 1 so soft that wheels sink in.
    pub soft: f64,
    /// Size of the stones, 0 smooth .. 1 as big as a fist.
    pub stones: f64,
}

impl Surface {
    pub fn level(height: f64) -> Surface {
        Surface { under: Under::level(height), soft: 0.0, stones: 0.3 }
    }
}

/// Loose stones roll under a tyre: less than on tarmac. Surrogates, with the drag of firm and of soft gravel.
const GRIP: f64 = 0.58;
const ROLLING: (f64, f64) = (0.065, 0.36);
/// The tyre's stretch: how hard it holds for each metre, and its damping.
const TYRE: f64 = 45e3;
const TYRE_DAMPING: f64 = 2_600.0;
/// The tail wheel follows the pedals this far, the other way round, being behind. Pushed further than its spring holds, it lets go and swings free.
const STEERS: f64 = 24.0 * guns_core::math::PI / 180.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wheel {
    /// How far it is pushed up, metres.
    pub squash: f64,
    grip: V3,
    pub load: f64,
    /// How far it has rolled, for whoever draws it.
    pub rolled: f64,
    /// Seconds that the tail wheel stays free.
    free: f64,
}

/// How a wheel is held and moves: world axes.
pub struct Foot {
    pub at: V3,
    pub moves: V3,
    pub ahead: V3,
    /// Pedal, for the one that steers.
    pub steer: Option<f64>,
    /// 0..1.
    pub brake: f64,
}

/// How far stones lift a wheel here: the same place is always the same.
pub fn bumps(at: V3, stones: f64) -> f64 {
    let wave = guns_core::math::sin;
    let (x, z) = (at.x, at.z);
    let a = wave(x * 2.1 + z * 1.3) + wave(x * -1.7 + z * 2.9 + 1.0) + 0.7 * wave(x * 5.3 - z * 4.1) + 0.6 * wave(x * 7.9 + z * 8.7 + 2.0);
    0.013 * stones * a
}

impl Wheel {
    /// Force on the leg, world axes, and how fast it came down if it has only now touched.
    pub fn step(&mut self, leg: &Leg, foot: &Foot, s: &Surface, dt: f64) -> (V3, Option<f64>) {
        let normal = s.under.normal;
        let depth = (s.under.height + bumps(foot.at, s.stones) - foot.at.y) * normal.y;
        if depth <= 0.0 || s.under.wet {
            *self = Wheel { rolled: self.rolled, ..Default::default() };
            return (V3::ZERO, None);
        }
        let closing = -foot.moves.dot(normal);
        let touch = (self.squash == 0.0).then_some(closing);
        let stop = (depth - leg.travel).max(0.0) * 10.0 * leg.spring;
        self.load = (leg.spring * depth + stop + leg.damping * closing).max(0.0);
        self.squash = depth.min(leg.travel);

        let speed = foot.moves.reject(normal).length();
        let mut ahead = foot.ahead.reject(normal).unit_or(V3::FORWARD);
        self.free = (self.free - dt).max(0.0);
        let mut hold = 1.0;
        if let Some(pedal) = foot.steer {
            let (sin, cos) = sin_cos(-STEERS * pedal * (1.0 - 0.6 * smoothstep(speed, 4.0, 18.0)));
            ahead = ahead * cos + normal.cross(ahead) * sin;
            let slip = foot.moves.dot(normal.cross(ahead));
            // Full pedal lets it go too, at a walk: that is how one is turned in its own length.
            if slip.abs() > 0.75 * foot.moves.dot(ahead).abs() + 0.8 || pedal.abs() > 0.95 && speed < 5.0 {
                self.free = 0.6;
            }
            hold = if self.free > 0.0 { 0.01 } else { 1.0 };
        }
        let across = normal.cross(ahead);
        let v = v3(foot.moves.dot(across), 0.0, foot.moves.dot(ahead));
        self.rolled += v.z * dt * (1.0 - foot.brake);
        let old = v3(self.grip.dot(across), 0.0, self.grip.dot(ahead));
        let mut stretch = v3(old.x + v.x * dt, 0.0, if foot.brake > 0.0 { old.z + v.z * dt } else { 0.0 });
        let most = GRIP * self.load;
        // Fast over soft ground it rides on top; the last few yards are where it sinks.
        let sinks = s.soft * (1.0 - 0.45 * smoothstep(speed, 4.0, 16.0));
        let drags = (ROLLING.0 + (ROLLING.1 - ROLLING.0) * sinks + 0.02 * s.stones) * self.load * (v.z / 0.25).clamp(-1.0, 1.0);
        let braked = (foot.brake * (TYRE * stretch.z + TYRE_DAMPING * v.z)).clamp(-foot.brake * most, foot.brake * most);
        let mut push = v3((-TYRE * stretch.x - TYRE_DAMPING * v.x) * hold, 0.0, -braked - drags);
        let asked = push.length();
        if asked > most {
            push *= most / asked.max(1e-9);
            stretch = v3(stretch.x.clamp(-most / TYRE, most / TYRE), 0.0, stretch.z.clamp(-most / TYRE, most / TYRE));
        }
        self.grip = across * stretch.x + ahead * stretch.z;
        (normal * self.load + across * push.x + ahead * push.z, touch)
    }
}
