//! Pilot controls (pad, keys, one thumb on glass, television remote) and computer wingmen for
//! fighting the hillside fire from the air.
//!
//! When playing alone, the other aircraft is flown by the computer slowly and a little clumsily:
//! wide circuits and modest accuracy keep the sky busy while the player's own loads decide the fire.

use super::{Blaze, HeloUnit, ScooperUnit};
use crate::blaze::hillside;
use crate::hands::Order;
use crate::helo_hands::HeloHands;
use crate::land::Land;
use guns_core::math::{atan2, smoothstep, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{DT, Device, DeviceInput, V3, button, key, v3};
use guns_flight::helo::{Ask as HeloAsk, Below, Help as HeloHelp};
use guns_flight::scooper::{Autopilot, Hands as ScooperHands, HULL_STEP};

/// Action requested by a player's controls on one picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Action {
    pub drop: bool,
    pub swap: bool,
    pub view: bool,
    pub pause: bool,
    pub again: bool,
    pub leave: bool,
}

/// Read controls for the helicopter (supports pad, keys, touch glass, and television remote).
pub fn read_helo(
    unit: &mut HeloUnit,
    input: &DeviceInput,
    easy: bool,
    dt: f64,
) -> (HeloAsk, Action) {
    let device = Device::from_u32(input.device);
    let mut action = common_buttons(input, device);
    let helped = easy || matches!(device, Device::Remote | Device::Touch);
    unit.hands.eased = helped;
    unit.hands.help = if helped { HeloHelp::Easy } else { HeloHelp::Steady };

    let mut ask = HeloAsk { help: unit.hands.help, ..Default::default() };
    match device {
        Device::Pad => {
            let lx = dead(f64::from(input.left[0]), 0.10);
            let ly = dead(f64::from(input.left[1]), 0.10);
            let rx = dead(f64::from(input.right[0]), 0.10);
            let ry = dead(f64::from(input.right[1]), 0.10);
            let climb = dead(f64::from(input.triggers[1] - input.triggers[0]), 0.08);
            if helped {
                ask.pitch = -ly;
                ask.roll = lx;
                ask.yaw = rx;
                ask.climb = if climb.abs() > 0.05 { climb } else { -ry };
            } else {
                ask.pitch = ly;
                ask.roll = lx;
                ask.yaw = rx;
                unit.lever = (unit.lever + (if climb.abs() > 0.05 { climb } else { -ry }) * 0.35 * dt).clamp(0.0, 1.0);
                ask.lever = unit.lever;
            }
            if input.pressed & button::A != 0 {
                action.drop = true;
            }
        }
        Device::Keyboard | Device::None => {
            let held = |k: u32| -> f64 { if input.keys & k != 0 { 1.0 } else { 0.0 } };
            let fwd = held(key::W) + held(key::UP) - held(key::S) - held(key::DOWN);
            let right = held(key::D) + held(key::RIGHT) - held(key::A) - held(key::LEFT);
            let up = held(key::R) + held(key::SHIFT) - held(key::C);
            let yaw = held(key::X) - held(key::Z);
            if helped {
                ask.pitch = -fwd.clamp(-1.0, 1.0);
                ask.roll = right.clamp(-1.0, 1.0);
                ask.yaw = yaw.clamp(-1.0, 1.0);
                ask.climb = up.clamp(-1.0, 1.0);
            } else {
                ask.pitch = -fwd.clamp(-1.0, 1.0) * 0.65;
                ask.roll = right.clamp(-1.0, 1.0) * 0.65;
                ask.yaw = yaw.clamp(-1.0, 1.0) * 0.65;
                unit.lever = (unit.lever + up * 0.38 * dt).clamp(0.0, 1.0);
                ask.lever = unit.lever;
            }
            if input.keys_pressed & key::SPACE != 0 {
                action.drop = true;
            }
        }
        Device::Remote => {
            // One ring and two buttons: ring steers horizontally; click drops water (dips automatically when hovering over lake).
            let sx = dead(f64::from(input.left[0]), 0.14);
            let sy = dead(f64::from(input.left[1]), 0.14);
            ask.pitch = sy;
            ask.roll = sx;
            ask.yaw = sx * 0.45;
            // Remote one-thumb height: descend automatically toward water when hovering slow over lake with empty bucket,
            // climb cleanly once full!
            ask.climb = if unit.bucket.over_water && unit.bucket.fill() < 0.96 && unit.helo.vel.flat().length() < 12.0 {
                if unit.bucket.in_water { 0.0 } else { -0.55 }
            } else if unit.bucket.fill() >= 0.96 && unit.helo.height < 48.0 {
                0.65
            } else if unit.helo.height < 36.0 && !unit.bucket.over_water {
                0.55
            } else {
                0.0
            };
            if input.pressed & (button::CLICK | button::A) != 0 {
                action.drop = true;
            }
        }
        Device::Touch => {
            let sx = dead(f64::from(input.left[0]), 0.08);
            let sy = dead(f64::from(input.left[1]), 0.08);
            ask.pitch = -sy;
            ask.roll = sx;
            ask.yaw = sx * 0.4;
            ask.climb = if unit.bucket.over_water && unit.bucket.fill() < 0.96 && unit.helo.vel.flat().length() < 12.0 {
                if unit.bucket.in_water { 0.0 } else { -0.55 }
            } else if unit.bucket.fill() >= 0.96 && unit.helo.height < 48.0 {
                0.65
            } else if unit.helo.height < 36.0 && !unit.bucket.over_water {
                0.55
            } else {
                0.0
            };
            if input.pressed & button::A != 0 {
                action.drop = true;
            }
        }
    }
    let _ = HeloHands::default();
    (ask, action)
}

/// Read controls for the scooping aeroplane (pad, keys, touch glass, television remote).
pub fn read_scooper(
    unit: &mut ScooperUnit,
    input: &DeviceInput,
    easy: bool,
    land: &dyn Land,
    dt: f64,
) -> (ScooperHands, Action) {
    let device = Device::from_u32(input.device);
    let mut action = common_buttons(input, device);
    let helped = easy || matches!(device, Device::Remote | Device::Touch);

    let (steer_x, steer_y, throttle_delta, yaw_in) = match device {
        Device::Pad => {
            if input.pressed & button::A != 0 {
                action.drop = true;
            }
            (
                dead(f64::from(input.left[0]), 0.08),
                dead(f64::from(input.left[1]), 0.08),
                dead(f64::from(input.triggers[1] - input.triggers[0]), 0.08),
                dead(f64::from(input.right[0]), 0.10),
            )
        }
        Device::Keyboard | Device::None => {
            let held = |k: u32| -> f64 { if input.keys & k != 0 { 1.0 } else { 0.0 } };
            if input.keys_pressed & key::SPACE != 0 {
                action.drop = true;
            }
            (
                (held(key::D) + held(key::RIGHT) - held(key::A) - held(key::LEFT)).clamp(-1.0, 1.0),
                (held(key::S) + held(key::DOWN) - held(key::W) - held(key::UP)).clamp(-1.0, 1.0),
                (held(key::R) + held(key::SHIFT) - held(key::C)).clamp(-1.0, 1.0),
                (held(key::X) - held(key::Z)).clamp(-1.0, 1.0),
            )
        }
        Device::Remote => {
            if input.pressed & (button::CLICK | button::A) != 0 {
                action.drop = true;
            }
            (dead(f64::from(input.left[0]), 0.12), dead(f64::from(input.left[1]), 0.12), 0.0, 0.0)
        }
        Device::Touch => {
            if input.pressed & button::A != 0 {
                action.drop = true;
            }
            (dead(f64::from(input.left[0]), 0.08), dead(f64::from(input.left[1]), 0.08), 0.0, 0.0)
        }
    };

    if helped {
        let s = &unit.scooper;
        let lake_y = land.height(hillside::LAKE_MID[0], hillside::LAKE_MID[1]);
        let (hdg, _, _) = s.att.heading_pitch_bank();
        // When low over water with room in the tank and not pulling up hard, hold it smoothly on the step!
        let wants_scoop = s.over_water && s.height < 14.0 && s.fill() < 0.99 && steer_y < 0.35;
        let hands = if wants_scoop {
            let mut h = unit.ap.scoop(s, wrap_pi(hdg + steer_x * 0.25), lake_y);
            // If player pulls back gently on the step, allow lifting off early.
            if steer_y > 0.15 {
                h.pull = (h.pull + steer_y * 0.5).clamp(-1.0, 1.0);
            }
            h
        } else {
            // Easy climb-out & cruise: pull back climbs strongly over trees (always possible with Easy!),
            // push forward descends toward the lake, release holds steady altitude and wings level.
            let bank_cmd = steer_x * deg(36.0);
            let mut climb_cmd = steer_y * 6.5;
            // Gentle ground/tree clearance assist under Easy when full over land (never crashes a child into shore trees).
            if !s.over_water && s.height < 26.0 && climb_cmd < 3.5 {
                climb_cmd = climb_cmd.max(4.5 * smoothstep(26.0 - s.height, 0.0, 16.0));
            }
            let speed_cmd = if s.fill() > 0.85 { 88.0 * KT } else { 94.0 * KT };
            unit.ap.fly(s, bank_cmd, climb_cmd, speed_cmd, 0.5)
        };
        (hands, action)
    } else {
        unit.throttle = (unit.throttle + throttle_delta * 0.55 * dt).clamp(0.05, 1.0);
        let hands = ScooperHands {
            pull: steer_y,
            roll: steer_x,
            yaw: yaw_in,
            throttle: unit.throttle,
            flaps: 0.5,
        };
        (hands, action)
    }
}

fn common_buttons(input: &DeviceInput, device: Device) -> Action {
    let mut a = Action::default();
    match device {
        Device::Pad => {
            a.view = input.pressed & button::Y != 0;
            a.swap = input.pressed & button::X != 0;
            a.pause = input.pressed & button::MENU != 0;
            a.again = input.pressed & button::A != 0;
            a.leave = input.pressed & button::B != 0;
        }
        Device::Keyboard | Device::None => {
            a.view = input.keys_pressed & key::V != 0;
            a.swap = input.keys_pressed & key::TAB != 0;
            a.pause = input.keys_pressed & key::ESCAPE != 0;
            a.again = input.keys_pressed & key::ENTER != 0;
            a.leave = input.keys_pressed & key::B != 0;
        }
        Device::Remote => {
            a.view = input.pressed & button::PLAY_PAUSE != 0;
            a.pause = input.pressed & button::MENU != 0;
            a.again = input.pressed & (button::CLICK | button::A) != 0;
            a.leave = input.pressed & button::DOWN != 0;
        }
        Device::Touch => {
            a.view = input.pressed & button::Y != 0;
            a.pause = input.pressed & button::MENU != 0;
            a.again = input.pressed & button::A != 0;
            a.leave = input.pressed & button::B != 0;
        }
    }
    a
}

fn dead(v: f64, zone: f64) -> f64 {
    if v.abs() <= zone {
        0.0
    } else {
        ((v.abs() - zone) / (1.0 - zone)).copysign(v)
    }
}

/// What a helicopter pilot (computer wingman or scripted test pilot) is currently doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeloPhase {
    ToLake,
    Dip,
    ClimbLake,
    ToFire,
    Drop,
}

/// Deterministic helicopter autopilot for the clumsy computer wingman and scripted playtests.
#[derive(Clone, Copy, Debug)]
pub struct HeloPilot {
    pub phase: HeloPhase,
    /// Cruise speed over ground, m/s (clumsy wingman ~16 m/s; nimble player ~28 m/s).
    pub cruise: f64,
    /// Aim ahead of the active front along the wind, metres (0 = straight on flames, 14 = wet strip ahead).
    pub lead_front: f64,
    /// Lateral aim wobble, metres (wingman is slightly clumsy; skilled pilot is crisp).
    pub wobble: f64,
    /// Pause timer at dip / drop, seconds.
    pub linger: f64,
    pub drops_done: u32,
    pub last_round_start: f64,
    wait: f64,
}

impl HeloPilot {
    /// Slow, slightly clumsy computer wingman so the sky is busy while the player decides the fire.
    pub fn wingman() -> HeloPilot {
        HeloPilot {
            phase: HeloPhase::ToLake,
            cruise: 16.0,
            lead_front: 0.0,
            wobble: 18.0,
            linger: 6.0,
            drops_done: 0,
            last_round_start: 0.0,
            wait: 0.0,
        }
    }

    /// Child pilot: dips in the lake, flies straight to the smoke/flames and presses drop over the flames.
    pub fn child() -> HeloPilot {
        HeloPilot {
            phase: HeloPhase::ToLake,
            cruise: 64.0,
            lead_front: 0.0,
            wobble: 5.0,
            linger: 0.10,
            drops_done: 0,
            last_round_start: 0.0,
            wait: 0.0,
        }
    }

    /// Skilled pilot: dips in the lake and wets the strip ahead of the advancing front.
    pub fn firebreak() -> HeloPilot {
        HeloPilot {
            phase: HeloPhase::ToLake,
            cruise: 60.0,
            lead_front: 14.0,
            wobble: 1.5,
            linger: 0.08,
            drops_done: 0,
            last_round_start: 0.0,
            wait: 0.0,
        }
    }

    /// Compute helicopter `Ask` and whether to press drop on this tick.
    pub fn step(
        &mut self,
        helo: &guns_flight::helo::Helo,
        bucket: &guns_flight::helo::bucket::Bucket,
        blaze: &Blaze,
        land: &dyn Land,
        time: f64,
    ) -> (HeloAsk, bool) {
        let pos = helo.pos;
        let lake = v3(hillside::DIP_AT[0], land.height(hillside::DIP_AT[0], hillside::DIP_AT[1]), hillside::DIP_AT[1]);

        // Choose target point on the fire: either hottest flames (child / clumsy wingman) or strip ahead (firebreak).
        let target_fire = if self.lead_front > 1.0 {
            let ahead = blaze.front_ahead(self.lead_front);
            let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
            // Sweep cleanly across the advancing front to build a wet firebreak ahead of the flames.
            let sweep = [-28.0, -14.0, 0.0, 14.0, 28.0][(self.drops_done as usize) % 5];
            let p = ahead + across * sweep;
            v3(p.x, land.height(p.x, p.z), p.z)
        } else {
            let hottest = blaze
                .fire
                .cells()
                .iter()
                .filter(|c| c.flame > 0.05)
                .max_by(|a, b| (a.flame + 0.3 * a.coals).total_cmp(&(b.flame + 0.3 * b.coals)))
                .map_or_else(|| blaze.middle(), |c| c.at);
            let jitter = guns_core::math::sin(f64::from(self.drops_done) * 2.1 + 0.7) * self.wobble;
            let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
            let p = hottest + across * jitter;
            v3(p.x, land.height(p.x, p.z), p.z)
        };

        let ground_here = land.height(pos.x, pos.z);
        let mut drop = false;
        let (goal_xz, want_y, max_spd) = match self.phase {
            HeloPhase::ToLake => {
                let d = (lake - pos).flat().length();
                if d < 42.0 && land.wet(pos.x, pos.z) {
                    self.phase = HeloPhase::Dip;
                    self.wait = 0.0;
                }
                let transit_y = if d < 260.0 {
                    (lake.y + 23.5 + (d / 260.0) * 16.0).max(ground_here + 31.5)
                } else {
                    ground_here.max(lake.y) + 38.0
                };
                (lake, transit_y, self.cruise)
            }
            HeloPhase::Dip => {
                if bucket.fill() >= 0.92 {
                    self.wait += DT;
                    if self.wait >= self.linger * 0.1 {
                        self.phase = HeloPhase::ToFire;
                    }
                }
                // Hold firmly at lake.y + 23.5 m over water so the 30 m line drops the bucket deep and fills in 3 s.
                // If slightly off the water, clear the shore until back over open water.
                let dip_y = if land.wet(pos.x, pos.z) { lake.y + 23.5 } else { ground_here.max(lake.y) + 34.0 };
                (lake, dip_y, if land.wet(pos.x, pos.z) { 8.0 } else { 24.0 })
            }
            HeloPhase::ClimbLake => {
                self.phase = HeloPhase::ToFire;
                (target_fire, ground_here.max(lake.y) + 38.0, self.cruise)
            }
            HeloPhase::ToFire => {
                let impact = bucket.impact(helo, blaze.fire.air.wind, |e, n| land.height(e, n));
                let d = (target_fire - impact).flat().length();
                let aim_tol = if self.lead_front > 1.0 { 32.0 } else { 48.0 + self.wobble * 0.5 };
                if d < aim_tol && bucket.litres > 200.0 {
                    self.phase = HeloPhase::Drop;
                    self.wait = 0.0;
                }
                (target_fire, ground_here.max(target_fire.y) + 36.0, self.cruise)
            }
            HeloPhase::Drop => {
                self.wait += DT;
                if self.wait >= self.linger * 0.05 && !bucket.dumping && bucket.litres > 100.0 {
                    drop = true;
                }
                if bucket.litres < 40.0 && !bucket.dumping {
                    self.drops_done += 1;
                    self.last_round_start = time;
                    self.phase = HeloPhase::ToLake;
                }
                // Running drop across the front at modest speed so we pivot straight back to the lake without orbiting.
                (target_fire, ground_here.max(target_fire.y) + 36.0, 14.0)
            }
        };

        let to = (goal_xz - pos).flat();
        let dist = to.length();
        let heading_now = helo.att.heading_pitch_bank().0;
        // While dipping in the lake, pre-turn the nose toward the fire so climb-out needs zero turnaround.
        // While dumping over the fire, pre-turn back toward the lake once water is pouring.
        let want_hdg = if matches!(self.phase, HeloPhase::Dip) && dist < 35.0 {
            let out = (target_fire - pos).flat();
            atan2(out.x, out.z)
        } else if matches!(self.phase, HeloPhase::Drop) && bucket.dumping {
            let back = (lake - pos).flat();
            atan2(back.x, back.z)
        } else if dist > 14.0 {
            atan2(to.x, to.z)
        } else {
            heading_now
        };
        let dh = wrap_pi(want_hdg - heading_now);
        // Brake smoothly by sqrt(2*a*d) into both lake and drop zone so we never fly wide 400 m orbits.
        let spd = match self.phase {
            HeloPhase::ToLake => (6.6 * dist).sqrt().min(max_spd),
            HeloPhase::Dip => (dist * 0.50).min(max_spd),
            HeloPhase::ToFire => (16.0 + (6.0 * dist).sqrt()).min(max_spd),
            _ => (dist * 0.65).min(max_spd),
        };
        let fast = smoothstep(helo.vel.flat().length(), 10.0, 20.0);
        let fwd = V3::from_heading(heading_now, 0.0);
        let right = v3(fwd.z, 0.0, -fwd.x);
        let want_vel = if dist > 1.0 { to * (spd / dist) } else { V3::ZERO };
        // When facing away (> 45 deg), slow down to pivot cleanly on the spot instead of swinging a huge arc.
        let aligned = 1.0 - smoothstep(dh.abs(), 0.25, 0.90);
        let pitch = if dist > 26.0 {
            -(spd * aligned / 72.0).clamp(0.0, 0.96)
        } else {
            let along = want_vel.dot(fwd);
            if along >= 0.0 { -(along / 72.0).clamp(0.0, 0.55) } else { (-along / 10.0).clamp(0.0, 0.4) }
        };
        let roll = if dist > 26.0 && fast > 0.25 && aligned > 0.2 {
            (dh * 1.6).clamp(-0.95, 0.95)
        } else {
            (want_vel.dot(right) / 10.0).clamp(-0.75, 0.75)
        };
        let climb = ((want_y - pos.y) * 0.45).clamp(-1.0, 1.0);
        let yaw = (dh * 2.5).clamp(-1.0, 1.0);

        (
            HeloAsk { help: HeloHelp::Easy, pitch, roll, yaw, climb, ..Default::default() },
            drop,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScooperPhase {
    LineUpLake,
    Scoop,
    ClimbOut,
    ToFire,
    ReturnDownwind,
}

/// Deterministic scooping aeroplane pilot for the slow computer wingman and automated playtests.
#[derive(Clone, Copy, Debug)]
pub struct ScooperPilot {
    pub phase: ScooperPhase,
    pub ap: Autopilot,
    /// Aim ahead of the front (metres) and lateral clumsiness (metres).
    pub lead_front: f64,
    pub wobble: f64,
    /// Extra downwind extension (metres) to pace the computer wingman slowly.
    pub extra_leg: f64,
    pub drops_done: u32,
}

impl ScooperPilot {
    pub fn wingman() -> ScooperPilot {
        ScooperPilot {
            phase: ScooperPhase::LineUpLake,
            ap: Autopilot::default(),
            lead_front: 0.0,
            wobble: 22.0,
            extra_leg: 750.0,
            drops_done: 0,
        }
    }

    pub fn skilled() -> ScooperPilot {
        ScooperPilot {
            phase: ScooperPhase::LineUpLake,
            ap: Autopilot::default(),
            lead_front: 16.0,
            wobble: 0.0,
            extra_leg: 0.0,
            drops_done: 0,
        }
    }

    pub fn step(&mut self, s: &guns_flight::scooper::Scooper, blaze: &Blaze, land: &dyn Land) -> (ScooperHands, bool) {
        let lake_y = land.height(hillside::LAKE_MID[0], hillside::LAKE_MID[1]);
        let ground_here = land.height(s.pos.x, s.pos.z);
        let lake_dir = V3::from_heading(hillside::LAKE_HEADING, 0.0);
        let lake_mid = v3(hillside::LAKE_MID[0], lake_y, hillside::LAKE_MID[1]);
        // Entry point 540 m NW of lake midpoint, heading 120 deg SE down the 1,350 m corridor.
        let entry = lake_mid - lake_dir * 540.0;
        let downwind = lake_mid - lake_dir * (680.0 + self.extra_leg) + v3(lake_dir.z, 0.0, -lake_dir.x) * 560.0;

        let target_fire = if self.lead_front > 1.0 {
            blaze.front_ahead(self.lead_front)
        } else {
            let m = blaze.middle();
            let across = V3::from_heading(hillside::HEADING + deg(90.0), 0.0);
            m + across * (guns_core::math::sin(f64::from(self.drops_done) * 1.9) * self.wobble)
        };
        let target_fire = v3(target_fire.x, land.height(target_fire.x, target_fire.z), target_fire.z);

        let mut drop = false;
        let hands = match self.phase {
            ScooperPhase::LineUpLake => {
                let to = entry - s.pos;
                let dist = to.flat().length();
                let track = atan2(to.x, to.z);
                let dh = wrap_pi(track - s.att.heading_pitch_bank().0);
                if dist < 340.0 && wrap_pi(hillside::LAKE_HEADING - s.att.heading_pitch_bank().0).abs() < deg(45.0) {
                    self.phase = ScooperPhase::Scoop;
                }
                let want_y = (lake_y + (16.0 + 0.04 * dist).min(80.0)).max(ground_here + 24.0);
                let climb = ((want_y - s.pos.y) * 0.30).clamp(-4.5, 5.2);
                self.ap.fly(s, (dh * 1.7).clamp(-deg(38.0), deg(38.0)), climb, 84.0 * KT, 0.5)
            }
            ScooperPhase::Scoop => {
                if s.fill() >= 0.99 && s.place(HULL_STEP).y > lake_y + 14.0 {
                    self.phase = ScooperPhase::ClimbOut;
                }
                let along_lake = (s.pos - lake_mid).flat().dot(lake_dir);
                if along_lake > 460.0 && s.fill() > 0.35 {
                    self.phase = ScooperPhase::ClimbOut;
                }
                self.ap.scoop(s, hillside::LAKE_HEADING, lake_y)
            }
            ScooperPhase::ClimbOut => {
                // Switch to drop run as soon as clear of the lakeside trees (38 m above water).
                if s.pos.y > lake_y + 38.0 {
                    self.phase = ScooperPhase::ToFire;
                }
                let to = target_fire - s.pos;
                let dh = wrap_pi(atan2(to.x, to.z) - s.att.heading_pitch_bank().0);
                self.ap.fly(s, (dh * 1.3).clamp(-deg(24.0), deg(24.0)), 6.8, 86.0 * KT, 0.5)
            }
            ScooperPhase::ToFire => {
                let impact = s.impact(blaze.fire.air.wind, |e, n| land.height(e, n));
                let dist_imp = (target_fire - impact).flat().length();
                if dist_imp < 65.0 + self.wobble * 0.5 && s.water > 500.0 && !s.dumping {
                    drop = true;
                }
                if s.water < 100.0 && !s.dumping {
                    self.drops_done += 1;
                    self.phase = ScooperPhase::ReturnDownwind;
                }
                let to = target_fire - s.pos;
                let dh = wrap_pi(atan2(to.x, to.z) - s.att.heading_pitch_bank().0);
                let want_y = ground_here.max(target_fire.y) + 52.0;
                let climb = ((want_y - s.pos.y) * 0.35).clamp(-2.5, 6.5);
                self.ap.fly(s, (dh * 1.7).clamp(-deg(34.0), deg(34.0)), climb, 92.0 * KT, 0.5)
            }
            ScooperPhase::ReturnDownwind => {
                let to = downwind - s.pos;
                let dist = to.flat().length();
                if dist < 360.0 {
                    self.phase = ScooperPhase::LineUpLake;
                }
                let dh = wrap_pi(atan2(to.x, to.z) - s.att.heading_pitch_bank().0);
                let want_y = (lake_y + 84.0).max(ground_here + 38.0);
                let climb = ((want_y - s.pos.y) * 0.25).clamp(-4.0, 5.5);
                self.ap.fly(s, (dh * 1.7).clamp(-deg(38.0), deg(38.0)), climb, 106.0 * KT, 0.0)
            }
        };
        (hands, drop)
    }
}

/// Convert a [`Below`] terrain wrapper used by both helicopter and scooper.
pub struct AirBelow<'a> {
    pub land: &'a dyn Land,
}

impl Below for AirBelow<'_> {
    fn under(&self, at: V3) -> guns_flight::helo::Under {
        let height = self.land.height(at.x, at.z);
        let wet = self.land.wet(at.x, at.z);
        if wet {
            return guns_flight::helo::Under { wet: true, ..guns_flight::helo::Under::level(height) };
        }
        let d = 2.0;
        let e = self.land.height(at.x + d, at.z) - height;
        let n = self.land.height(at.x, at.z + d) - height;
        guns_flight::helo::Under {
            normal: v3(-e / d, 1.0, -n / d).unit(),
            ..guns_flight::helo::Under::level(height)
        }
    }
}

#[allow(dead_code)]
fn _keep_order(_: Order) {}
