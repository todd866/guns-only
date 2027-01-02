//! A collapsible fire-fighting bucket on a 30 m long line beneath the helicopter.
//!
//! Built on the same inextensible-cable dynamics as [`super::winch`], scaled to a 90 kg bucket carrying up to
//! 1,200 litres of water. The helicopter feels all of its weight and swing through [`Bucket::pull`]. Lowering
//! the bucket into water tips and fills it in three seconds; lifting out drains the rim; one press opens the
//! bottom valve and releases the full load in three seconds as a curtain pushed by rotor wash and wind.

use super::{Below, Helo};
use guns_core::math::{G0, approach, lag, smoothstep};
use guns_core::{DT, V3, v3};

/// Cargo-hook attachment under the helicopter's belly, body axes (metres). (judgement)
pub const HOOK: V3 = v3(0.0, -1.15, 0.10);
/// Long-line length, metres.
pub const LINE: f64 = 30.0;
/// Empty bucket and suspension harness, kg.
pub const EMPTY_KG: f64 = 90.0;
/// Full water capacity, litres (1 litre = 1 kg).
pub const CAPACITY: f64 = 1_200.0;
/// Seconds to fill when dipped in water.
pub const FILL_SECONDS: f64 = 3.0;
/// Seconds to dump a full bucket once the valve opens.
pub const DUMP_SECONDS: f64 = 3.0;
/// Maximum cable tension passed to the helicopter, N (allows >3 G pull-up at full weight).
const MAX_TENSION: f64 = 45_000.0;

/// Water released by the bucket on this tick, ready to pour into `Spray` as `Stream::Bucket`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pour {
    pub at: V3,
    pub speed: V3,
    /// Litres per second leaving the bottom valve.
    pub litres_per_sec: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bucket {
    /// Bucket centre in world space, metres.
    pub pos: V3,
    /// Bucket velocity in world space, m/s.
    pub vel: V3,
    /// Water currently in the bucket, litres (0..=CAPACITY).
    pub litres: f64,
    /// Pull in the long line, N.
    pub tension: f64,
    /// 0 upright .. 1 tipped on its side in the water while filling.
    pub tip: f64,
    /// The bottom valve is latched open until empty.
    pub dumping: bool,
    /// Remaining seconds of runoff dripping after lifting out of the lake.
    pub runoff: f64,
    /// Bucket is currently submerged in water.
    pub in_water: bool,
    /// Bucket is brushing the ground or trees.
    pub on_ground: bool,
    /// Height of the bucket bottom above the surface directly beneath it, metres.
    pub height_below: f64,
    /// Whether the surface directly beneath the bucket is water.
    pub over_water: bool,
}

impl Bucket {
    /// A bucket hanging quietly below `helo` at full line length.
    pub fn new(helo: &Helo, litres: f64) -> Bucket {
        let top = helo.place(HOOK);
        Bucket {
            pos: top - V3::UP * LINE,
            vel: helo.vel,
            litres: litres.clamp(0.0, CAPACITY),
            tension: (EMPTY_KG + litres.clamp(0.0, CAPACITY)) * G0,
            tip: 0.0,
            dumping: false,
            runoff: 0.0,
            in_water: false,
            on_ground: false,
            height_below: 30.0,
            over_water: false,
        }
    }

    /// Total suspended mass, kg.
    pub fn mass(&self) -> f64 {
        EMPTY_KG + self.litres
    }

    /// Fill fraction, 0..1.
    pub fn fill(&self) -> f64 {
        (self.litres / CAPACITY).clamp(0.0, 1.0)
    }

    /// Angle of the long line from straight down, radians.
    pub fn swing(&self, helo: &Helo) -> f64 {
        (helo.place(HOOK) - self.pos).angle_to(V3::UP)
    }

    /// Horizontal offset of the bucket relative to the cargo hook, world axes.
    pub fn offset(&self, helo: &Helo) -> V3 {
        (self.pos - helo.place(HOOK)).flat()
    }

    /// Force on the helicopter for [`Helo::step`]: attachment point in body axes and world force vector.
    pub fn pull(&self, helo: &Helo) -> Option<(V3, V3)> {
        let along = (self.pos - helo.place(HOOK)).unit_or(-V3::UP);
        (self.tension > 0.0).then_some((HOOK, along * self.tension))
    }

    /// Trigger a drop if there is water in the bucket.
    pub fn release(&mut self) -> bool {
        if self.litres > 15.0 && !self.dumping {
            self.dumping = true;
            return true;
        }
        false
    }

    /// Suggested horizontal velocity correction (m/s, world axes) that calms the swing under Easy.
    /// Moving the hook gently toward the swinging bucket takes energy out of the pendulum.
    pub fn calm_swing(&self, helo: &Helo) -> V3 {
        let off = self.offset(helo);
        let rel = (self.vel - helo.vel).flat();
        // Proportional + derivative nudge in the direction of the bucket's swing.
        (off * 0.22 + rel * 0.35).clamp_length(6.0)
    }

    /// One simulation tick (`DT`), called after [`Helo::step`].
    /// `easy_calm` engages gentle aerodynamic swing damping to mirror the stability computer.
    /// Returns any water pouring out of the valve on this tick.
    pub fn step(&mut self, helo: &Helo, wind: impl Fn(V3) -> V3, below: &dyn Below, easy_calm: bool) -> Option<Pour> {
        const PARTS: usize = 4;
        let dt = DT / PARTS as f64;
        let (hook_world, hook_vel) = (helo.place(HOOK), helo.moves(HOOK));
        let air = helo.air().density;
        let was_in_water = self.in_water;

        // Open valve pours at a steady rate until empty (full load in 3 seconds).
        let mut pour = None;
        if self.dumping {
            let rate = CAPACITY / DUMP_SECONDS;
            let took = (rate * DT).min(self.litres);
            self.litres = (self.litres - took).max(0.0);
            if took > 0.0 {
                // Curtain exits downward into rotor wash and carries the bucket's momentum.
                let wash = helo.rotor.inflow * 1.15 * (1.0 - smoothstep((hook_world - self.pos).length(), 18.0, 55.0));
                pour = Some(Pour {
                    at: self.pos - V3::UP * 0.85,
                    speed: self.vel - V3::UP * (3.2 + wash),
                    litres_per_sec: took / DT,
                });
            }
            if self.litres <= 1.0 {
                self.litres = 0.0;
                self.dumping = false;
            }
        }

        let mass = self.mass();
        // Drag area: ~1.3 m^2 empty fabric cone, ~1.8 m^2 full round bucket.
        let area = 1.3 + 0.5 * self.fill();
        let mut pulled = 0.0;
        self.in_water = false;
        self.on_ground = false;

        for i in 0..PARTS {
            let at = hook_world - hook_vel * ((PARTS - 1 - i) as f64 * dt);
            let line_len = (at - self.pos).length();
            let wash = helo.rotor.inflow * 1.45 * (1.0 - smoothstep(line_len, 22.0, 62.0));
            let through = self.vel - wind(self.pos) + V3::UP * wash;
            self.vel += (-V3::UP * G0 - through * (0.5 * air * area * through.length() / mass)) * dt;

            // Under Easy, the helicopter's active load-stabilisation law bleeds pendulum swing smoothly.
            if easy_calm {
                let rel_flat = (self.vel - hook_vel).flat();
                self.vel -= rel_flat * (0.85 * dt);
            }

            self.pos += self.vel * dt;
            let under = below.under(self.pos);
            let clearance = self.pos.y - under.height;

            if under.wet && clearance < 0.65 {
                self.in_water = true;
                // Bucket tips onto its side and sinks slightly into the lake to scoop water.
                let sub = (0.65 - clearance).clamp(0.0, 1.4);
                let buoy = (mass * G0 * (0.55 + 0.75 * sub)).min(mass * G0 * 1.45);
                self.vel.y += (buoy / mass - 5.0 * self.vel.y * sub) * dt;
                // Strong water drag resists dragging the bucket at speed.
                let slip = (self.vel - under.velocity).flat();
                self.vel -= slip * (4.5 * dt).min(0.6);
                if self.pos.y < under.height - 0.85 {
                    self.pos.y = under.height - 0.85;
                    self.vel.y = self.vel.y.max(0.0);
                }
            } else if !under.wet && clearance < 0.55 {
                self.on_ground = true;
                self.pos.y = under.height + 0.55;
                let slip = self.vel - under.velocity;
                self.vel = under.velocity
                    + slip.reject(under.normal) * (1.0 - (5.5 * dt).min(0.6))
                    + under.normal * slip.dot(under.normal).max(0.0);
            }

            // Inextensible 30 m long line constraint.
            let line = self.pos - at;
            let far = line.length();
            if far > LINE {
                let away = line * (1.0 / far);
                let gone = (self.vel - hook_vel).dot(away);
                let back = (gone + 0.25 * (far - LINE) / dt).max(0.0);
                self.vel -= away * back;
                self.pos -= away * (far - LINE);
                pulled += back * mass;
            }
        }

        // Filling while submerged in water (3 seconds empty -> full), and closing any open valve.
        if self.in_water {
            self.dumping = false;
            self.tip = approach(self.tip, 1.0, DT / 0.55);
            // Faster filling once tipped into the water, slightly slower if dragged fast.
            let slow = 1.0 - 0.5 * smoothstep(self.vel.flat().length(), 5.0, 14.0);
            let fill_rate = (CAPACITY / FILL_SECONDS) * (0.4 + 0.6 * self.tip) * slow;
            self.litres = (self.litres + fill_rate * DT).min(CAPACITY);
        } else {
            self.tip = approach(self.tip, 0.0, DT / 0.70);
        }

        // Lifting out of water leaves runoff streaming off the outside of the bucket for ~2.5 s.
        if was_in_water && !self.in_water && self.litres > 80.0 {
            self.runoff = 2.6;
        } else if self.runoff > 0.0 {
            self.runoff = (self.runoff - DT).max(0.0);
            // Slight rim drainage while runoff streams off (about 20 L total).
            self.litres = (self.litres - 8.0 * DT).max(0.0);
        }

        // Smoothed cable tension felt by the helicopter.
        let instant = (pulled / DT).min(MAX_TENSION);
        self.tension += (instant - self.tension) * lag(DT, 0.035);

        let under = below.under(self.pos);
        self.height_below = (self.pos.y - 0.55 - under.height).max(0.0);
        self.over_water = under.wet;

        pour
    }

    /// Predict where water released now would strike the ground, given wind and a height function.
    /// Used for the soft aim mark on the ground.
    pub fn impact(&self, helo: &Helo, wind: V3, ground: impl Fn(f64, f64) -> f64) -> V3 {
        let wash = helo.rotor.inflow * 1.15 * (1.0 - smoothstep((helo.place(HOOK) - self.pos).length(), 18.0, 55.0));
        let mut at = self.pos - V3::UP * 0.85;
        let mut vel = self.vel - V3::UP * (3.2 + wash);
        let dt = 1.0 / 30.0;
        for _ in 0..240 {
            let past = vel - wind;
            // Matches Stream::Bucket drag (0.022) in guns-life/src/fire/water.rs.
            vel += (V3::UP * -G0 - past * (0.022 * past.length())) * dt;
            let next = at + vel * dt;
            let y = ground(next.x, next.z);
            if next.y <= y {
                let t = ((at.y - y) / (at.y - next.y).max(1e-4)).clamp(0.0, 1.0);
                let hit = at.lerp(next, t);
                return v3(hit.x, ground(hit.x, hit.z), hit.z);
            }
            at = next;
        }
        v3(at.x, ground(at.x, at.z), at.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Atmosphere;
    use crate::helo::{Start, Under};

    struct Pond {
        wet: bool,
    }
    impl Below for Pond {
        fn under(&self, _: V3) -> Under {
            Under { wet: self.wet, ..Under::level(0.0) }
        }
    }

    #[test]
    fn bucket_fills_in_three_seconds_and_pulls_heavier_when_full() {
        let helo = Helo::new(Start { pos: v3(0.0, 29.8, 0.0), vel: V3::ZERO, heading: 0.0, cargo: 0.0, fuel: 800.0, parked: false }, V3::ZERO, Atmosphere::Temperate);
        let mut b = Bucket::new(&helo, 0.0);
        let empty_pull = b.tension;
        let lake = Pond { wet: true };
        for _ in 0..(120 * 4) {
            b.step(&helo, |_| V3::ZERO, &lake, true);
        }
        assert!(b.in_water && b.tip > 0.8 && b.litres > 1_150.0, "filled {} L, tip {}", b.litres, b.tip);
        // Lift the helicopter up so the full bucket hangs free above the water.
        let high = Helo::new(Start { pos: v3(0.0, 60.0, 0.0), vel: V3::ZERO, heading: 0.0, cargo: 0.0, fuel: 800.0, parked: false }, V3::ZERO, Atmosphere::Temperate);
        b.pos = high.place(HOOK) - V3::UP * LINE;
        for _ in 0..120 {
            b.step(&high, |_| V3::ZERO, &lake, true);
        }
        assert!(!b.in_water && b.tension > empty_pull * 10.0, "full tension {} vs empty {}", b.tension, empty_pull);
        assert!(b.release());
        let mut poured = 0.0;
        for _ in 0..(120 * 4) {
            if let Some(p) = b.step(&high, |_| V3::ZERO, &lake, true) {
                poured += p.litres_per_sec * DT;
            }
        }
        assert!(b.litres == 0.0 && !b.dumping && poured > 1_100.0, "poured {poured} L");
    }
}
