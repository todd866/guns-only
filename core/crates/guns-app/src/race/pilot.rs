//! Direct controls for the racing aeroplane (not on rails: bank stays where the stick leaves it, nothing steers)
//! and a low-water ground pull-up tuned so a race flown at 15-20 m over flat water is never ruined.

use crate::hands::{Order, round_dead_zone, soften};
use crate::land::Land;
use crate::safety::PullUp;
use guns_core::math::{G0, approach, wrap_pi};
use guns_core::{DT, Device, DeviceInput, V3, button, key};
use guns_flight::cub::{Cub, Hands};

/// Keyboard stick travel limits (roll, pitch, yaw) and ramp times, seconds.
pub const KEY_MOST: [f64; 3] = [0.85, 0.78, 0.70];
const KEY_HELD: f64 = 0.20;
const KEY_GONE: f64 = 0.04;
const KEY_AT_ONCE: f64 = 0.25;

/// Minimum height above flat water that the late pull-up protects, metres.
/// Flying level at 10-20 m never trips it; only a dive that would splash inside this floor does.
pub const WATER_MARGIN: f64 = 3.0;
/// Minimum height over rising land/hills near the shore, metres.
pub const LAND_MARGIN: f64 = 6.0;
/// Conservative pull-out acceleration used to estimate height lost while recovering, m/s2 (~5.0 G net pull).
const PULL_ACCEL: f64 = 5.0 * G0;
/// Conservative roll rate used when rolling upright from a steep bank, rad/s.
const ROLL_UPRIGHT: f64 = 4.5;
/// Response lag before the pull builds, seconds.
const PULL_LAG: f64 = 0.12;
/// Minimum throttle when slowing on a remote or pad so the engine keeps pulling through tight turns.
const MIN_THROTTLE: f64 = 0.22;

/// Time constant for beginner stick smoothing when help is on, seconds.
const HELP_SMOOTH_TAU: f64 = 0.08;

/// Gentler progressive stick curve for beginners (`0.35 x + 0.65 x^3`): finer control around centre at 420 deg/s,
/// identical `[-1, 1]` endpoints so the aeroplane's capability is never increased.
pub fn gentle_curve(x: f64) -> f64 {
    let x = x.clamp(-1.0, 1.0);
    0.35 * x + 0.65 * x * x * x
}

/// What the player's hands ask for in one picture, before the tick loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaceHands {
    pub device: Device,
    /// Beginner stick help: gentler expo curve and 0.08 s input smoothing. Never alters aircraft physics.
    pub help: bool,
    /// Direct stick/ring deflection: right (-1..1), pull-back (-1..1), right pedal (-1..1).
    pub stick: [f64; 3],
    /// Smoothed stick output when `help` is on.
    smoothed: [f64; 3],
    /// Keyboard held directions (-1, 0, 1) and ramped stick values.
    wanted: [f64; 3],
    keyed: [f64; 3],
    /// Throttle setting, 0..1 (begins at full power).
    pub throttle: f64,
    /// Throttle rate asked for by pad triggers / keys / remote hold, -1..1.
    power_rate: f64,
    /// Seconds Play/Pause has been held on a remote.
    remote_slow: f64,
}

impl Default for RaceHands {
    fn default() -> RaceHands {
        RaceHands {
            device: Device::None,
            help: false,
            stick: [0.0; 3],
            smoothed: [0.0; 3],
            wanted: [0.0; 3],
            keyed: [0.0; 3],
            throttle: 1.0,
            power_rate: 0.0,
            remote_slow: 0.0,
        }
    }
}

impl RaceHands {
    pub fn for_device(device: Device) -> RaceHands {
        RaceHands { device, ..RaceHands::default() }
    }

    pub fn reset(&mut self) {
        *self = RaceHands { device: self.device, help: self.help, ..RaceHands::default() };
    }

    pub fn rest(&mut self) {
        self.stick = [0.0; 3];
        self.smoothed = [0.0; 3];
        self.wanted = [0.0; 3];
        self.power_rate = 0.0;
        self.remote_slow = 0.0;
    }

    /// Read one picture's controls for pad, keyboard, television remote or touch glass.
    pub fn read(&mut self, input: &DeviceInput, dt: f64) -> Vec<Order> {
        let mut orders = Vec::new();
        if input.device != 0 {
            self.device = Device::from_u32(input.device);
        }
        let dev = self.device;
        if input.pressed & button::MENU != 0 || input.keys_pressed & key::ESCAPE != 0 {
            orders.push(Order::Pause);
        }
        if input.keys_pressed & key::R != 0 {
            orders.push(Order::Restart);
        }
        if input.pressed & button::R3 != 0 || input.keys_pressed & key::C != 0 {
            orders.push(Order::ChangeView);
        }

        let curve = |v: f64| if self.help { gentle_curve(v) } else { soften(v) };
        match dev {
            Device::Keyboard | Device::None => {
                let k = input.keys;
                let axis = |pos: u32, neg: u32| f64::from(u8::from(k & pos != 0)) - f64::from(u8::from(k & neg != 0));
                // Right rolls right, Down pulls nose up (standard flight keys), D right rudder.
                self.wanted = [axis(key::RIGHT, key::LEFT), axis(key::DOWN, key::UP), axis(key::D, key::A)];
                self.power_rate = axis(key::W, key::S);
            }
            Device::Remote => {
                // docs/game/remote.md: ring steers directly (bank stays where thumb lifts, near side pulls up, far pushes down);
                // Middle = faster (full power / ramp up), Play/Pause = slower (step down / hold slows further).
                self.wanted = [0.0; 3];
                self.keyed = [0.0; 3];
                let x = f64::from(input.left[0]).clamp(-1.0, 1.0);
                // On sideways remote: `left[1] > 0` is far side (nose down / push), `left[1] < 0` is near side (pull up).
                let pull = f64::from(-input.left[1]).clamp(-1.0, 1.0);
                self.stick = [curve(x), curve(pull), 0.0];
                if input.pressed & button::CLICK != 0 {
                    self.throttle = 1.0;
                    self.remote_slow = 0.0;
                }
                if input.pressed & button::PLAY_PAUSE != 0 {
                    self.throttle = (self.throttle - 0.18).max(MIN_THROTTLE);
                }
                let faster = input.buttons & button::CLICK != 0;
                let slower = input.buttons & button::PLAY_PAUSE != 0;
                if slower {
                    self.remote_slow += dt;
                } else {
                    self.remote_slow = 0.0;
                }
                self.power_rate = if faster {
                    1.0
                } else if slower && self.remote_slow > 0.25 {
                    -0.85
                } else {
                    0.0
                };
            }
            Device::Touch => {
                self.wanted = [0.0; 3];
                self.keyed = [0.0; 3];
                let x = f64::from(input.left[0]).clamp(-1.0, 1.0);
                let pull = f64::from(-input.left[1]).clamp(-1.0, 1.0);
                self.stick = [curve(x), curve(pull), 0.0];
                self.power_rate = f64::from(input.triggers[1] - input.triggers[0]);
            }
            Device::Pad => {
                self.wanted = [0.0; 3];
                self.keyed = [0.0; 3];
                let (x, y) = round_dead_zone(input.left, 0.12);
                let rudder = f64::from(u8::from(input.buttons & button::RB != 0)) - f64::from(u8::from(input.buttons & button::LB != 0));
                self.stick = [curve(x), curve(-y), curve(rudder)];
                self.power_rate = f64::from(input.triggers[1] - input.triggers[0]);
            }
        }
        orders
    }

    /// Advance one simulation tick (1/120 s) and return direct `Cub` controls. Nothing levels or steers;
    /// when `help` is enabled, stick commands are smoothed (`HELP_SMOOTH_TAU`) without changing aircraft capability.
    pub fn step(&mut self) -> Hands {
        let curve = |v: f64| if self.help { gentle_curve(v) } else { soften(v) };
        if matches!(self.device, Device::Keyboard | Device::None) {
            for (i, limit) in KEY_MOST.into_iter().enumerate() {
                let w = self.wanted[i];
                let rate = if w == 0.0 { KEY_GONE } else { KEY_HELD };
                self.keyed[i] = approach(self.keyed[i], w, DT / rate);
                let k = self.keyed[i];
                let curved = k.signum() * limit * (KEY_AT_ONCE + (1.0 - KEY_AT_ONCE) * k.abs());
                self.stick[i] = curve(curved);
            }
        }
        let out = if self.help {
            let alpha = guns_core::math::lag(DT, HELP_SMOOTH_TAU);
            for i in 0..3 {
                self.smoothed[i] += (self.stick[i] - self.smoothed[i]) * alpha;
            }
            self.smoothed
        } else {
            self.smoothed = self.stick;
            self.stick
        };
        self.throttle = (self.throttle + 0.9 * self.power_rate * DT).clamp(MIN_THROTTLE, 1.0);
        Hands {
            roll: out[0].clamp(-1.0, 1.0),
            pull: out[1].clamp(-1.0, 1.0),
            yaw: out[2].clamp(-1.0, 1.0),
            throttle: self.throttle,
            flaps: 0.0,
            brakes: [0.0; 2],
            door: false,
        }
    }
}

/// Low-water ground pull-up tuned for air racing at 15-20 m over flat water.
///
/// Over open water, flying level or turning at 10-20 m never triggers it: only a genuine sink rate that
/// would carry the aircraft below [`WATER_MARGIN`] (3 m) before it can roll upright and pull out engages it.
/// Over rising shoreline hills it keeps [`LAND_MARGIN`] (6 m). It releases as soon as the sink stops.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterPullUp {
    pub active: bool,
    pub just_engaged: bool,
}

impl WaterPullUp {
    /// Inspect the aircraft state and, if needed and enabled, override the pilot's stick just enough to miss the water.
    pub fn filter(&mut self, cub: &Cub, pilot: Hands, land: &dyn Land, mode: PullUp) -> Hands {
        self.just_engaged = false;
        if mode == PullUp::Off || cub.broken.is_some() {
            self.active = false;
            return pilot;
        }
        let ground_here = land.height(cub.pos.x, cub.pos.z);
        // Look up to 2.2 seconds ahead along horizontal velocity for rising hills near shore.
        let flat = cub.vel.flat();
        let mut ahead_max = ground_here;
        for step in 1..=6 {
            let p = cub.pos + flat * (f64::from(step) * 0.35);
            ahead_max = ahead_max.max(land.height(p.x, p.z));
        }
        let over_hill = ahead_max > ground_here + 2.5;
        let margin = if over_hill { LAND_MARGIN } else { WATER_MARGIN };
        let agl = cub.pos.y - ahead_max;

        let (_, _, bank) = cub.att.heading_pitch_bank();
        let sink = (-cub.vel.y).max(0.0);
        let t_roll = (bank.abs() - 0.55).max(0.0) / ROLL_UPRIGHT;
        let drop_needed = sink * (t_roll + PULL_LAG) + (sink * sink) / (2.0 * PULL_ACCEL);
        // Only intervene when sinking toward the surface, or heading straight into a rising bluff.
        let danger = (sink > 1.2 || agl < margin + 1.5 && sink > 0.25 || over_hill && agl < margin + 4.0)
            && (agl - drop_needed < margin);

        if !self.active {
            if danger {
                self.active = true;
                self.just_engaged = true;
            } else {
                return pilot;
            }
        } else if cub.vel.y >= 0.8 && agl >= margin + 1.5 && !danger {
            self.active = false;
            return pilot;
        }

        // Roll wings gently upright and pull out cleanly — staying well inside the 10 G race limit.
        let roll_cmd = (-1.1 * wrap_pi(bank) - 0.18 * cub.rates.x).clamp(-1.0, 1.0);
        let upright = bank.abs() < 0.85;
        let pull_cmd = if upright {
            let want_climb = if over_hill { 5.0 } else { 2.5 };
            let cap = if cub.g > 7.5 { 0.0 } else { 0.42 };
            ((want_climb - cub.vel.y) * 0.08 - 0.25 * cub.rates.y).clamp(0.0, cap)
        } else {
            0.0
        };
        Hands {
            roll: roll_cmd,
            pull: pull_cmd,
            yaw: 0.0,
            throttle: pilot.throttle.max(0.85),
            flaps: 0.0,
            brakes: [0.0; 2],
            door: false,
        }
    }
}

/// Helper for `Cub` ground contact in the air race.
pub fn surface_at(land: &dyn Land, at: V3) -> guns_flight::cub::Surface {
    let h = land.height(at.x, at.z);
    let wet = land.wet(at.x, at.z) || h <= 0.25;
    guns_flight::cub::Surface {
        under: guns_flight::helo::Under { wet, ..guns_flight::helo::Under::level(h) },
        soft: 0.0,
        stones: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use guns_core::units::deg;
    use guns_core::v3;
    use guns_flight::Atmosphere;
    use guns_flight::cub::Start;

    #[test]
    fn water_pull_up_does_not_ruin_low_level_race_at_20m() {
        let mut cub = Cub::racer(Start { pos: v3(0.0, 20.0, 0.0), heading: 0.0, speed: 92.0, climb: 0.0, flaps: 0.0 }, V3::ZERO, Atmosphere::Temperate);
        let mut guard = WaterPullUp::default();
        // Level flight and a 50 deg banked turn at 20 m over water must never trip the pull-up.
        for i in 0..120 * 3 {
            let roll = if i < 14 { 0.35 } else { 0.0 };
            let pull = if i >= 14 { 0.06 } else { 0.0 };
            let h = Hands { roll, pull, throttle: 1.0, ..Default::default() };
            let out = guard.filter(&cub, h, &Plain, PullUp::Late);
            assert!(!guard.active, "pull-up tripped during normal 20m racing at tick {i}, agl={:.1}, vy={:.2}", cub.pos.y, cub.vel.y);
            cub.step(&out, |_| V3::ZERO, &|at| surface_at(&Plain, at));
        }
    }

    #[test]
    fn water_pull_up_saves_a_dive_toward_the_water() {
        // Steep 18 deg dive from 40 m at 92 m/s with hands off: pull-up must engage and save the plane dry!
        let mut cub = Cub::racer(Start { pos: v3(0.0, 40.0, 0.0), heading: 0.0, speed: 92.0, climb: deg(-18.0), flaps: 0.0 }, V3::ZERO, Atmosphere::Temperate);
        let mut guard = WaterPullUp::default();
        let mut engaged = false;
        let mut min_y = f64::MAX;
        for _ in 0..120 * 4 {
            let h = Hands { throttle: 1.0, ..Default::default() };
            let out = guard.filter(&cub, h, &Plain, PullUp::Late);
            engaged |= guard.active;
            cub.step(&out, |_| V3::ZERO, &|at| surface_at(&Plain, at));
            min_y = min_y.min(cub.pos.y);
        }
        assert!(engaged, "pull-up should have engaged in an 18 deg dive");
        assert!(cub.broken.is_none(), "aircraft should not crash: {:?}", cub.broken);
        assert!(min_y > 1.5, "lowest height was {min_y:.1} m");
        assert!(!guard.active, "pull-up should release once clear");
    }

    #[test]
    fn remote_middle_goes_faster_and_play_pause_slows() {
        let mut hands = RaceHands::default();
        let tap_slow = DeviceInput { device: Device::Remote as u32, buttons: button::PLAY_PAUSE, pressed: button::PLAY_PAUSE, ..Default::default() };
        hands.read(&tap_slow, 1.0 / 60.0);
        let slow = hands.step().throttle;
        assert!(slow < 0.9, "Play/Pause should slow throttle, got {slow:.2}");
        let tap_fast = DeviceInput { device: Device::Remote as u32, buttons: button::CLICK, pressed: button::CLICK, ..Default::default() };
        hands.read(&tap_fast, 1.0 / 60.0);
        let fast = hands.step().throttle;
        assert!(fast > 0.99, "Middle should restore full power, got {fast:.2}");
    }

    #[test]
    fn help_smooths_stick_without_changing_aircraft_capability() {
        let mut raw = RaceHands { device: Device::Touch, help: false, ..RaceHands::default() };
        let mut helped = RaceHands { device: Device::Touch, help: true, ..RaceHands::default() };
        // Small stick nudge (0.35): help is gentler and smooths the step input.
        let nudge = DeviceInput { device: Device::Touch as u32, left: [0.35, 0.0], ..Default::default() };
        raw.read(&nudge, 1.0 / 60.0);
        helped.read(&nudge, 1.0 / 60.0);
        let r0 = raw.step().roll;
        let h0 = helped.step().roll;
        assert!(h0 < r0 && h0 > 0.0, "help should smooth and soften small stick input: h0={h0:.4}, r0={r0:.4}");
        for _ in 0..60 {
            let _ = helped.step();
        }
        let h_settled = helped.step().roll;
        assert!(h_settled < r0, "gentle curve stays finer near centre: {h_settled:.4} vs {r0:.4}");

        // Full stick (1.0): once settled, both deliver the exact same 1.0 deflection -> identical aircraft performance!
        let full = DeviceInput { device: Device::Touch as u32, left: [1.0, 0.0], ..Default::default() };
        raw.read(&full, 1.0 / 60.0);
        helped.read(&full, 1.0 / 60.0);
        for _ in 0..120 {
            let _ = raw.step();
            let _ = helped.step();
        }
        let r_full = raw.step();
        let h_full = helped.step();
        assert!((r_full.roll - 1.0).abs() < 1e-6 && (h_full.roll - 1.0).abs() < 1e-3, "full deflection unchanged: {r_full:?} vs {h_full:?}");

        // Fly two identical racers at full right aileron after settling: peak roll rate and energy bleed match!
        let start = Start { pos: v3(0.0, 300.0, 0.0), heading: 0.0, speed: 87.5, climb: 0.0, flaps: 0.0 };
        let mut a = Cub::racer(start, V3::ZERO, Atmosphere::Temperate);
        let mut b = Cub::racer(start, V3::ZERO, Atmosphere::Temperate);
        for _ in 0..90 {
            a.step(&r_full, |_| V3::ZERO, &|at| surface_at(&Plain, at));
            b.step(&h_full, |_| V3::ZERO, &|at| surface_at(&Plain, at));
        }
        assert!((a.rates.x - b.rates.x).abs() < 0.02, "roll rate identical at full stick: {:.3} vs {:.3}", a.rates.x, b.rates.x);
        assert!((a.tas() - b.tas()).abs() < 0.05, "airspeed / energy identical: {:.2} vs {:.2}", a.tas(), b.tas());
    }
}
