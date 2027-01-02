//! At the fire: roof deck cannon (within 45 m at walking pace, throttle = water),
//! Easy 12-degree flame-foot aim glide, 4,000 L tank & hydrant self-refill, and
//! handheld hose on foot with lean, 36 m throw, and ice pushback.

use super::Duty;
use crate::blaze::Blaze;
use crate::land::Land;
use crate::wheels::fire_engine::{CANNON_PIVOT, TANK_LITRES};
use crate::wheels::{Wheels, Which};
use guns_core::math::{atan2, cos, lag, sin, sin_cos, sq, wrap_pi};
use guns_core::{DT, Device, DeviceInput, Quat, V3, button, key, v3};
use guns_render::guns_life::fire::{Jet, Stream};
use guns_render::guns_life::{Body, Shape};

/// Distance from the fire middle within which the roof cannon takes over the throttle, metres.
pub const CANNON_RANGE: f64 = 45.0;
/// Slower than walking pace (walking is 1.7 m/s), m/s.
pub const CANNON_SPEED: f64 = 1.4;
/// Roof cannon consumption, litres a second.
pub const CANNON_LPS: f64 = 32.0;
/// Handheld hose consumption, litres a second.
pub const HOSE_LPS: f64 = 8.0;
/// Maximum throw distance of the handheld hose, metres.
pub const HOSE_THROW: f64 = 36.0;
/// Distance from the fire engine within which a walker carries the attack hose, metres.
pub const HOSE_REACH: f64 = 72.0;
/// Self-refill rate at a hydrant or the fire station, litres a second.
pub const REFILL_LPS: f64 = 400.0;
/// Cosine of 12 degrees for Easy aim assist onto the foot of the nearest strong flame.
const EASY_COS: f64 = 0.978_147_6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Cannon,
    Hose,
}

/// Per-seat firefighting inputs & state (seat 0 = P1, seat 1 = P2).
#[derive(Clone, Copy, Debug, Default)]
pub struct SeatFire {
    pub mode: Mode,
    /// Current 3D target point where the water is aimed to land.
    pub aim_at: Option<V3>,
    /// True while pouring water on this tick.
    pub spraying: bool,
    /// Throttle/water command `0..1`.
    pub cmd_spray: f64,
    /// Aim stick/ring `[right, up]` in `-1..1`.
    pub cmd_aim: [f64; 2],
    /// Player pressed reverse/brake to drive away from cannon mode.
    pub cmd_drive_off: bool,
    /// Remote toggle latch so a single Click opens/closes the water stream.
    remote_spray: bool,
    /// Forward body lean when bracing the handheld hose, radians.
    pub lean: f64,
    /// World `(nozzle_pos, aim_unit)` when holding the hose on foot (for rendering).
    pub hose_nozzle: Option<(V3, V3)>,
    /// Position of the supplying fire engine's pump panel (for rendering the hose line).
    pub hose_supply: Option<V3>,
    /// Whether the fire engine's tank is currently refilling at a hydrant or station.
    pub refilling: bool,
}

impl SeatFire {
    /// Sample firefighting controls for `seat` from raw controller input.
    /// Does not disturb normal driving or walking when not at a fire.
    pub fn read_input(&mut self, input: &DeviceInput, device: Device, walking: bool) {
        let pair = |more: u32, less: u32| {
            f64::from(u8::from(input.keys & more != 0)) - f64::from(u8::from(input.keys & less != 0))
        };
        let dead = |x: f32| f64::from(x.signum() * (x.abs() - 0.12).max(0.0) / 0.88);

        match device {
            Device::Pad => {
                // In cannon mode: RT = water, LT = reverse/drive off, either stick aims.
                // On foot with hose: RT or RB = water, right stick aims (left stick walks).
                self.cmd_spray = f64::from(input.triggers[1]).max(if walking && input.buttons & button::RB != 0 { 1.0 } else { 0.0 });
                self.cmd_drive_off = !walking && input.triggers[0] > 0.25;
                let rx = dead(input.right[0]);
                let ry = dead(input.right[1]);
                let lx = dead(input.left[0]);
                let ly = dead(input.left[1]);
                self.cmd_aim = if walking || rx.abs() + ry.abs() > lx.abs() + ly.abs() {
                    [rx, ry]
                } else {
                    [lx, ly]
                };
            }
            Device::Remote => {
                // One ring and two buttons: Click opens water (hold or tap toggle), Play brakes/drives off.
                // In cannon mode the ring aims; on foot the ring walks around the shed while the hose faces the fire.
                if input.pressed & button::CLICK != 0 && self.mode != Mode::Off {
                    self.remote_spray = !self.remote_spray;
                }
                if crate::remote::slows(input) {
                    self.remote_spray = false;
                }
                let held_click = input.buttons & button::CLICK != 0;
                self.cmd_spray = if held_click || self.remote_spray { 1.0 } else { 0.0 };
                self.cmd_drive_off = !walking && crate::remote::slows(input);
                self.cmd_aim = if walking {
                    [0.0, 0.0]
                } else {
                    [f64::from(input.left[0]), f64::from(input.left[1])]
                };
            }
            Device::Touch => {
                self.cmd_spray = f64::from(input.triggers[1]);
                self.cmd_drive_off = !walking && input.triggers[0] > 0.25;
                self.cmd_aim = if walking {
                    [dead(input.right[0]), dead(input.right[1])]
                } else {
                    [dead(input.left[0]), dead(input.left[1])]
                };
            }
            _ => {
                // Keyboard: W/Up/Space opens cannon; Space opens hose on foot; S/Down drives off.
                let spray_key = if walking {
                    input.keys & key::SPACE != 0
                } else {
                    input.keys & (key::W | key::UP | key::SPACE) != 0
                };
                self.cmd_spray = if spray_key { 1.0 } else { 0.0 };
                self.cmd_drive_off = !walking && input.keys & (key::S | key::DOWN) != 0;
                self.cmd_aim = if walking {
                    [pair(key::L | key::RIGHT, key::J | key::LEFT), pair(key::I | key::UP, key::K | key::DOWN)]
                } else {
                    [pair(key::D | key::RIGHT, key::A | key::LEFT), pair(key::I, key::K)]
                };
            }
        }
        if self.mode == Mode::Off {
            self.remote_spray = false;
        }
    }
}

/// Find the foot of the strongest/nearest burning patch inside `min_cos` of `aim_dir` from `from`.
/// Falls back to glowing coals that could relight if all visible flames inside the cone are down.
/// Returns a point slightly inside the burning surface (`c.at - c.face * 0.30`) so `Jet::aim` enters
/// `Fire::is_solid` cleanly at `c.at`.
fn easy_flame_foot(blaze: &Blaze, from: V3, aim_dir: V3, max_range: f64, min_cos: f64) -> Option<V3> {
    let mut best: Option<(f64, V3)> = None;
    for c in blaze.fire.cells() {
        let hot = if c.flame > 0.0 {
            c.flame + 0.35
        } else if c.left > 0.05 && c.coals > 0.32 {
            0.35 * c.coals
        } else {
            continue;
        };
        let d = c.at - from;
        let dist = d.length();
        if dist < 1.0 || dist > max_range {
            continue;
        }
        let cos_a = d.dot(aim_dir) / dist;
        if cos_a < min_cos {
            continue;
        }
        // Prefer the foot of strong visible flames (facing toward the nozzle, lower y, higher flame).
        let to_nozzle = (from - c.at) * (1.0 / dist);
        let facing = to_nozzle.dot(c.face);
        if facing < -0.15 && c.face.y <= 0.30 {
            continue;
        }
        let vis_bonus = if facing > 0.12 { 4.0 } else if c.face.y > 0.30 { 2.0 } else { -3.5 };
        let score = hot * 3.0 + vis_bonus - dist * 0.04 - (c.at.y - blaze.middle().y) * 0.25 + (cos_a - min_cos) * 4.0;
        let spot = if c.fuel.is_wild() {
            c.at
        } else if c.face.y > 0.5 {
            // Roof patches: stay right under the ridge/roof plane so falling arcs hit solid at the patch.
            c.at - c.face * 0.14
        } else {
            c.at - c.face * 0.28
        };
        if best.is_none_or(|(b, _)| score > b) {
            best = Some((score, spot));
        }
    }
    best.map(|(_, at)| at)
}

/// Trace an aim ray from `from` along `dir` to the nearest burning house wall/roof or ground surface.
/// If it hits a solid building face, returns a point 0.25 m inside so `Jet::aim` guarantees `solid = true`.
fn trace_surface(blaze: &Blaze, land: &dyn Land, from: V3, dir: V3, max_range: f64, fallback_dist: f64) -> V3 {
    let steps = (max_range / 0.30).ceil() as usize;
    for k in 3..=steps {
        let s = k as f64 * 0.30;
        let p = from + dir * s;
        if blaze.fire.is_solid(p) {
            return p + dir * 0.25;
        }
        let g = land.height(p.x, p.z);
        if p.y <= g + 0.05 {
            return v3(p.x, g + 0.05, p.z);
        }
    }
    let d = fallback_dist.clamp(6.0, max_range);
    let p = from + dir * d;
    let g = land.height(p.x, p.z);
    v3(p.x, p.y.max(g + 0.15), p.z)
}

/// Steer an aim ray by stick/ring `[right, up]` in yaw/pitch around `from`.
fn steer_dir(dir: V3, cmd_aim: [f64; 2], yaw_rate: f64, pitch_rate: f64) -> V3 {
    let yaw = atan2(dir.x, dir.z) + cmd_aim[0] * yaw_rate * DT;
    let flat = (dir.x * dir.x + dir.z * dir.z).sqrt().max(1e-4);
    let pitch = (atan2(dir.y, flat) + cmd_aim[1] * pitch_rate * DT).clamp(-0.55, 0.85);
    let (sy, cy) = sin_cos(yaw);
    let (sp, cp) = sin_cos(pitch);
    v3(sy * cp, sp, cy * cp)
}

/// Initial aim spot when arriving at a fire: foot of the nearest visible burning flame (or shed middle).
fn initial_target(blaze: &Blaze, from: V3) -> V3 {
    blaze
        .fire
        .cells()
        .iter()
        .filter(|c| c.flame > 0.0 || (c.left > 0.05 && c.coals > 0.32))
        .min_by(|a, b| {
            let vis = |c: &&guns_render::guns_life::fire::Cell| {
                let f = (from - c.at).unit_or(V3::UP).dot(c.face);
                if f > 0.12 || c.face.y > 0.30 { 0.0 } else { 30.0 }
            };
            let da = (a.at - from).length() + vis(a) + (a.at.y - blaze.middle().y) * 1.5 - a.flame * 4.0;
            let db = (b.at - from).length() + vis(b) + (b.at.y - blaze.middle().y) * 1.5 - b.flame * 4.0;
            da.total_cmp(&db)
        })
        .map_or_else(
            || blaze.middle() + V3::UP * 1.0,
            |c| {
                if c.fuel.is_wild() {
                    c.at
                } else if c.face.y > 0.5 {
                    c.at - c.face * 0.14
                } else {
                    c.at - c.face * 0.28
                }
            },
        )
}

/// Simulate a parcel with exact `guns_life::fire` drag and gravity to check whether
/// launching with `start_vel` from `from` reaches within 1.6 m of `target` before striking `is_solid`.
fn trajectory_reaches(blaze: &Blaze, from: V3, target: V3, start_vel: V3, wind: V3, drag: f64) -> bool {
    let mut at = from;
    let mut v = start_vel;
    for _ in 0..300 {
        let past = v - wind;
        v += (V3::UP * -guns_core::math::G0 - past * (drag * past.length())) * (1.0 / 60.0);
        let next = at + v * (1.0 / 60.0);
        if (next - target).length_sq() < sq(1.6) {
            return true;
        }
        if blaze.fire.is_solid(next) {
            return (at - target).length_sq() < sq(1.8);
        }
        if next.y < target.y - 6.0 {
            return false;
        }
        at = next;
    }
    false
}

/// High-branch lofted ballistic solver: arcs water up and over eaves/ridges so it falls steeply
/// down onto roof flames whenever the direct low-arc trajectory would clip the eaves below.
fn lob_aim(from: V3, target: V3, speed_mag: f64, carried: V3, wind: V3, drag: f64) -> Option<V3> {
    let flat_vec = (target - from).flat();
    let flat = flat_vec.length();
    if !(3.0..=55.0).contains(&flat) {
        return None;
    }
    let dir_flat = flat_vec * (1.0 / flat);
    // Simulate descending-branch horizontal landing distance for a given elevation angle `pitch`.
    let land_at = |pitch: f64| -> Option<V3> {
        let (sp, cp) = sin_cos(pitch);
        let mut at = from;
        let mut v = (dir_flat * cp + V3::UP * sp) * speed_mag + carried;
        for _ in 0..420 {
            let past = v - wind;
            v += (V3::UP * -guns_core::math::G0 - past * (drag * past.length())) * (1.0 / 60.0);
            let next = at + v * (1.0 / 60.0);
            if v.y < 0.0 && next.y <= target.y {
                let frac = ((at.y - target.y) / (at.y - next.y).max(1e-6)).clamp(0.0, 1.0);
                return Some(at.lerp(next, frac));
            }
            at = next;
        }
        None
    };
    // High branch: pitch 0.80 rad (46 deg, max range) up to 1.48 rad (85 deg, close drop).
    // As pitch increases, range strictly decreases. Bisect for range == flat!
    let mut lo = 0.78f64;
    let mut hi = 1.48f64;
    let r_lo = land_at(lo).map_or(0.0, |p| (p - from).flat().dot(dir_flat));
    if r_lo < flat {
        return None;
    }
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        let r_mid = land_at(mid).map_or(0.0, |p| (p - from).flat().dot(dir_flat));
        if r_mid > flat {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let pitch = 0.5 * (lo + hi);
    // Compensate sideways wind drift once using the landing miss.
    let miss = land_at(pitch).map_or(V3::ZERO, |p| (target - p).flat());
    let corr_dir = (flat_vec + miss).unit_or(dir_flat);
    let (sp, cp) = sin_cos(pitch);
    Some((corr_dir * cp + V3::UP * sp).unit_or(V3::UP))
}

/// Compute nozzle aim vector for the handheld hose up to 36 m throw (using `Jet::aim`, with
/// a gentle high-arc boost for the outer 28..36 m band where `Stream::Hose` drag drops off).
pub fn hose_jet(nozzle: V3, target: V3, carried: V3, wind: V3) -> Option<Jet> {
    let flat = (target - nozzle).flat().length();
    if flat > HOSE_THROW + 1.0 {
        return None;
    }
    if let Some(aim) = Jet::aim(nozzle, target, carried, wind, Stream::Hose) {
        return Some(Jet::from_nozzle(nozzle, aim, carried, Stream::Hose));
    }
    // Outer 28..36 m reach: slightly higher nozzle pressure (still Stream::Hose, 8 L/s)
    // so a firefighter on foot genuinely has a 36 m throw.
    let mut point = target + V3::UP * ((flat - 24.0).max(0.0) * 0.45);
    let speed_mag = 35.5;
    for _ in 0..6 {
        let mut at = nozzle;
        let mut v = (point - nozzle).unit_or(V3::FORWARD) * speed_mag + carried;
        let mut missed = None;
        for _ in 0..240 {
            let past = v - wind;
            v += (V3::UP * -guns_core::math::G0 - past * (0.026 * past.length())) * (1.0 / 60.0);
            let next = at + v * (1.0 / 60.0);
            let (a, b) = ((at - nozzle).flat().length(), (next - nozzle).flat().length());
            if b >= flat {
                missed = Some(target - at.lerp(next, ((flat - a) / (b - a).max(1e-6)).clamp(0.0, 1.0)));
                break;
            }
            at = next;
        }
        let m = missed?;
        if m.length() < 0.4 {
            return Some(Jet {
                at: nozzle,
                speed: (point - nozzle).unit_or(V3::FORWARD) * speed_mag + carried,
                litres: HOSE_LPS,
                stream: Stream::Hose,
            });
        }
        point += m;
    }
    None
}

/// Which seat owns the fire engine supplying the water tank (0 or 1), if any.
pub fn supply_seat(wheels: &Wheels) -> Option<usize> {
    if wheels.which == Which::FireEngine {
        Some(0)
    } else if wheels.companion().is_some_and(|c| c.which == Which::FireEngine) {
        Some(1)
    } else {
        None
    }
}

/// Position of the fire engine's midship pump panel (left side) for hose visuals & reach.
fn supply_pump(wheels: &Wheels, seat: usize) -> V3 {
    let car = if seat == 0 {
        &wheels.car
    } else {
        &wheels.companion().expect("supply companion").car
    };
    car.place(-1.25, 1.42, 0.78)
}

/// Step tank self-refilling, roof cannon, and handheld hose for both seats.
pub fn step_fight(wheels: &mut Wheels, blaze: &mut Option<Box<Blaze>>, land: &dyn Land, easy: bool) {
    // 1. Self-refill any fire engine stopped/slow near the station or any street hydrant.
    for seat in 0..2 {
        let info = if seat == 0 {
            (wheels.which == Which::FireEngine).then_some((wheels.car.pos, wheels.car.speed().abs()))
        } else {
            wheels
                .companion()
                .filter(|c| c.which == Which::FireEngine)
                .map(|c| (c.car.pos, c.car.speed().abs()))
        };
        let mut refilling = false;
        if let Some((pos, spd)) = info
            && spd < 3.0
            && wheels.fire_station.near_water([pos.x, pos.z])
            && wheels.fire_rig[seat].litres < TANK_LITRES
        {
            wheels.fire_rig[seat].litres = (wheels.fire_rig[seat].litres + REFILL_LPS * DT).min(TANK_LITRES);
            refilling = true;
        }
        wheels.fire_duty.seats[seat].refilling = refilling;
    }

    let Some(b) = blaze.as_mut() else {
        for seat in &mut wheels.fire_duty.seats {
            seat.mode = Mode::Off;
            seat.aim_at = None;
            seat.spraying = false;
            seat.hose_nozzle = None;
            seat.hose_supply = None;
            seat.lean = 0.0;
        }
        wheels.fire_duty.sound_water = 0.0;
        return;
    };

    let active = b.outcome().is_none();
    let fire_mid = b.middle();
    let wind = b.fire.air.wind;
    let supplier = supply_seat(wheels);
    let mut max_water_sound = 0.0f32;

    for seat in 0..2 {
        let is_seat_present = seat == 0 || wheels.companion().is_some();
        if !is_seat_present || !active {
            wheels.fire_duty.seats[seat].mode = Mode::Off;
            wheels.fire_duty.seats[seat].spraying = false;
            wheels.fire_duty.seats[seat].hose_nozzle = None;
            wheels.fire_duty.seats[seat].hose_supply = None;
            continue;
        }

        let walking = if seat == 0 {
            wheels.is_walking()
        } else {
            wheels.companion().is_some_and(|c| c.person().is_some())
        };
        let in_engine = !walking
            && wheels.jet_for(seat).is_none()
            && if seat == 0 {
                wheels.which == Which::FireEngine
            } else {
                wheels.companion().is_some_and(|c| c.which == Which::FireEngine)
            };

        if in_engine {
            let (car_floor, car_att, car_vel, car_pos, car_speed) = if seat == 0 {
                (wheels.car.floor(), wheels.car.att, wheels.car.vel, wheels.car.pos, wheels.car.speed().abs())
            } else {
                let c = wheels.companion().unwrap();
                (c.car.floor(), c.car.att, c.car.vel, c.car.pos, c.car.speed().abs())
            };
            let dist = (car_pos - fire_mid).flat().length();
            let drive_off = wheels.fire_duty.seats[seat].cmd_drive_off;
            let has_water = wheels.fire_rig[seat].litres > 0.0;
            if dist <= CANNON_RANGE && car_speed < CANNON_SPEED && !drive_off && has_water {
                wheels.fire_duty.was_at_fire = true;
                wheels.fire_duty.seats[seat].mode = Mode::Cannon;
                wheels.fire_duty.seats[seat].hose_nozzle = None;
                wheels.fire_duty.seats[seat].hose_supply = None;
                wheels.fire_duty.seats[seat].lean = 0.0;
                wheels.fire_rig[seat].lamps = true;

                let pivot = car_floor + car_att.rotate(v3(CANNON_PIVOT[0], CANNON_PIVOT[1], CANNON_PIVOT[2]));
                let to_fire = (fire_mid - pivot).flat().unit_or(car_att.forward().flat().unit_or(V3::FORWARD));
                let cur_aim = wheels.fire_duty.seats[seat]
                    .aim_at
                    .unwrap_or_else(|| initial_target(b, pivot));
                let mut dir = (cur_aim - pivot).unit_or(to_fire);

                // Steer landing point with stick/ring in yaw/pitch from the roof deck cannon.
                let cmd_aim = wheels.fire_duty.seats[seat].cmd_aim;
                let stick_mag = (cmd_aim[0] * cmd_aim[0] + cmd_aim[1] * cmd_aim[1]).sqrt();
                if stick_mag > 0.05 {
                    dir = steer_dir(dir, cmd_aim, 0.90, 0.58);
                }

                // Easy aim help: glide directly to the foot of the nearest strong flame inside 12 degrees and hold until pushed away.
                let aim_at = if easy
                    && stick_mag < 0.25
                    && let Some(foot) = easy_flame_foot(b, pivot, dir, 56.0, EASY_COS)
                {
                    cur_aim.lerp(foot, lag(DT, 0.20))
                } else if stick_mag > 0.05 {
                    trace_surface(b, land, pivot, dir, 56.0, dist)
                } else {
                    cur_aim
                };
                wheels.fire_duty.seats[seat].aim_at = Some(aim_at);

                // Compute ballistic angle via Jet::aim; if eaves/walls clip the flat shot to a roof flame,
                // arc the deck cannon stream high so it rains cleanly down onto the burning roof.
                let direct = Jet::aim(pivot, aim_at, car_vel, wind, Stream::Cannon)
                    .unwrap_or_else(|| (aim_at + V3::UP * 2.5 - pivot).unit_or(to_fire));
                let direct_vel = direct.unit_or(V3::FORWARD) * Stream::Cannon.leaves() + car_vel;
                let aim_dir = if !trajectory_reaches(b, pivot, aim_at, direct_vel, wind, 0.012)
                    && let Some(lob) = lob_aim(pivot, aim_at, Stream::Cannon.leaves(), car_vel, wind, 0.012)
                {
                    lob
                } else {
                    direct
                };
                let local = car_att.unrotate(aim_dir);
                let want_yaw = atan2(local.x, local.z);
                let want_pitch = atan2(local.y, (local.x * local.x + local.z * local.z).sqrt().max(1e-4)).clamp(-0.12, 1.48);
                let rig = &mut wheels.fire_rig[seat];
                rig.cannon_yaw = wrap_pi(rig.cannon_yaw + wrap_pi(want_yaw - rig.cannon_yaw) * lag(DT, 0.12));
                rig.cannon_pitch += (want_pitch - rig.cannon_pitch) * lag(DT, 0.12);

                let throttle = wheels.fire_duty.seats[seat].cmd_spray;
                if throttle > 0.05 && rig.litres > 0.0 {
                    let flow = CANNON_LPS * throttle.clamp(0.30, 1.0);
                    let used = (flow * DT).min(rig.litres);
                    rig.litres -= used;
                    let (nozzle, actual_aim) = rig.cannon_nozzle(car_floor, car_att);
                    let jet = Jet {
                        at: nozzle,
                        speed: actual_aim * Stream::Cannon.leaves() + car_vel,
                        litres: used / DT,
                        stream: Stream::Cannon,
                    };
                    b.spray.pour(&jet, seat as u8);
                    // Engine rocks back a little with the push of the roof cannon.
                    rig.recoil = jet.push(car_vel) * 2.6;
                    wheels.fire_duty.seats[seat].spraying = true;
                    wheels.fire_duty.taught_water = true;
                    max_water_sound = max_water_sound.max(throttle as f32);
                } else {
                    wheels.fire_duty.seats[seat].spraying = false;
                }
            } else {
                wheels.fire_duty.seats[seat].mode = Mode::Off;
                wheels.fire_duty.seats[seat].spraying = false;
                wheels.fire_duty.seats[seat].aim_at = None;
            }
        } else if walking && let Some(tank_seat) = supplier {
            // On foot near the fire with a fire engine supplying the attack line!
            let pump = supply_pump(wheels, tank_seat);
            let person_info = if seat == 0 {
                wheels.person().map(|p| (p.pos, p.vel, p.heading))
            } else {
                wheels.companion().and_then(|c| c.person()).map(|p| (p.pos, p.vel, p.heading))
            };
            if let Some((p_pos, p_vel, p_hdg)) = person_info
                && (p_pos - fire_mid).flat().length() <= 65.0
                && (p_pos - pump).flat().length() <= HOSE_REACH
            {
                wheels.fire_duty.was_at_fire = true;
                wheels.fire_duty.seats[seat].mode = Mode::Hose;
                wheels.fire_duty.seats[seat].hose_supply = Some(pump);

                let shoulder = p_pos + V3::UP * 1.28;
                let forward = (fire_mid - shoulder)
                    .flat()
                    .unit_or(V3::from_heading(p_hdg, 0.0));
                let fire_dist = (fire_mid - shoulder).flat().length();
                let cur_aim = wheels.fire_duty.seats[seat]
                    .aim_at
                    .unwrap_or_else(|| initial_target(b, shoulder));
                let mut dir = (cur_aim - shoulder).unit_or(forward);
                let cmd_aim = wheels.fire_duty.seats[seat].cmd_aim;
                let stick_mag = (cmd_aim[0] * cmd_aim[0] + cmd_aim[1] * cmd_aim[1]).sqrt();
                if stick_mag > 0.05 {
                    dir = steer_dir(dir, cmd_aim, 1.05, 0.65);
                }
                // Easy aim help on hose too: glides directly to foot of nearest visible flame inside 12 deg;
                // on one-thumb Remote/Touch while walking around the shed, turns the hose onto the visible flame/coal ahead.
                let one_thumb = matches!(wheels.device, Device::Remote | Device::Touch);
                let mut aim_at = if easy && stick_mag < 0.25 {
                    let foot = easy_flame_foot(b, shoulder, dir, HOSE_THROW, EASY_COS)
                        .or_else(|| one_thumb.then(|| initial_target(b, shoulder)));
                    match foot {
                        Some(spot) => cur_aim.lerp(spot, lag(DT, 0.20)),
                        None => cur_aim,
                    }
                } else if stick_mag > 0.05 {
                    trace_surface(b, land, shoulder, dir, HOSE_THROW, fire_dist)
                } else {
                    cur_aim
                };
                // Keep aim_at within hose throw distance of the firefighter.
                let delta_flat = (aim_at - shoulder).flat();
                if delta_flat.length() > HOSE_THROW {
                    let clamped = delta_flat.unit() * HOSE_THROW;
                    let g = land.height(shoulder.x + clamped.x, shoulder.z + clamped.z);
                    aim_at = v3(shoulder.x + clamped.x, aim_at.y.max(g + 0.2), shoulder.z + clamped.z);
                }
                wheels.fire_duty.seats[seat].aim_at = Some(aim_at);

                let throttle = wheels.fire_duty.seats[seat].cmd_spray;
                let litres_avail = wheels.fire_rig[tank_seat].litres;
                let nozzle_pos = shoulder + (aim_at - shoulder).flat().unit_or(forward) * 0.42;
                let maybe_jet = hose_jet(nozzle_pos, aim_at, p_vel, wind).map(|jet| {
                    let spd = (jet.speed - p_vel).length().max(Stream::Hose.leaves());
                    if !trajectory_reaches(b, nozzle_pos, aim_at, jet.speed, wind, 0.026)
                        && let Some(lob) = lob_aim(nozzle_pos, aim_at, spd, p_vel, wind, 0.026)
                    {
                        Jet { at: nozzle_pos, speed: lob * spd + p_vel, litres: jet.litres, stream: Stream::Hose }
                    } else {
                        jet
                    }
                });
                let aim_vis = maybe_jet
                    .map(|j| (j.speed - p_vel).unit_or(forward))
                    .unwrap_or_else(|| (aim_at - nozzle_pos).unit_or(forward));
                wheels.fire_duty.seats[seat].hose_nozzle = Some((nozzle_pos, aim_vis));

                if throttle > 0.05 && litres_avail > 0.0 && let Some(mut jet) = maybe_jet {
                    let flow = HOSE_LPS * throttle.clamp(0.35, 1.0);
                    let used = (flow * DT).min(litres_avail);
                    wheels.fire_rig[tank_seat].litres -= used;
                    jet.litres = used / DT;
                    b.spray.pour(&jet, (seat + 2) as u8);
                    wheels.fire_duty.seats[seat].spraying = true;
                    wheels.fire_duty.taught_water = true;
                    max_water_sound = max_water_sound.max((throttle * 0.78) as f32);

                    // Lean into the hose pushback, and slide backwards on frozen yard ice!
                    let push = jet.push(p_vel);
                    let slip = b.fire.slip(p_pos);
                    let target_lean = (0.30 * throttle).clamp(0.0, 0.34);
                    wheels.fire_duty.seats[seat].lean += (target_lean - wheels.fire_duty.seats[seat].lean) * lag(DT, 0.14);

                    // Apply real backward pushback velocity to the walker (mild brace on snow, strong slide on ice).
                    let push_flat = push.flat();
                    if push_flat.length_sq() > 1.0 {
                        let back_acc = push_flat * (1.0 / 78.0); // ~3.0 m/s^2 raw recoil for 78 kg person
                        let slide_factor = if slip > 0.12 { 0.85 + 3.4 * slip } else { 0.04 };
                        let dv = back_acc * (slide_factor * DT);
                        let face = aim_vis.flat().heading();
                        wheels.push_walker(seat, dv, face);
                    }
                } else {
                    wheels.fire_duty.seats[seat].spraying = false;
                    wheels.fire_duty.seats[seat].lean *= 1.0 - lag(DT, 0.18);
                }
            } else {
                wheels.fire_duty.seats[seat].mode = Mode::Off;
                wheels.fire_duty.seats[seat].spraying = false;
                wheels.fire_duty.seats[seat].aim_at = None;
                wheels.fire_duty.seats[seat].hose_nozzle = None;
                wheels.fire_duty.seats[seat].hose_supply = None;
                wheels.fire_duty.seats[seat].lean = 0.0;
            }
        } else {
            wheels.fire_duty.seats[seat].mode = Mode::Off;
            wheels.fire_duty.seats[seat].spraying = false;
            wheels.fire_duty.seats[seat].aim_at = None;
            wheels.fire_duty.seats[seat].hose_nozzle = None;
            wheels.fire_duty.seats[seat].hose_supply = None;
            wheels.fire_duty.seats[seat].lean = 0.0;
        }
    }

    wheels.fire_duty.sound_water = max_water_sound;

    // Driving off at any moment while the fire is active ends it quietly!
    if active && wheels.fire_duty.was_at_fire {
        let nearest = wheels
            .positions()
            .into_iter()
            .map(|p| (p - fire_mid).flat().length())
            .fold(f64::INFINITY, f64::min);
        if nearest > 85.0 {
            *blaze = None;
            wheels.fire_duty.active_at = None;
            wheels.fire_duty.called_out = false;
            wheels.fire_duty.was_at_fire = false;
            wheels.fire_duty.sound_water = 0.0;
        }
    }
}

/// Draw handheld fire hose nozzles and yellow hose lines for any walker fighting a fire on foot.
pub fn draw_hoses(duty: &Duty, land: &dyn Land, out: &mut Vec<Body>) {
    for seat in &duty.seats {
        if seat.mode != Mode::Hose {
            continue;
        }
        let Some((nozzle, aim)) = seat.hose_nozzle else { continue };
        let turn = Quat::look(aim, V3::UP);
        out.push(Body {
            shape: Shape::FireHose,
            at: nozzle,
            turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: V3::ZERO,
        });
        // Flexible yellow hose line lying on the ground back toward the fire engine pump panel.
        // `Shape::Line` is 0.18 m wide x 1.0 m long from z=0..1, so short 0.46 m links give a realistic ~8 cm hose.
        if let Some(supply) = seat.hose_supply {
            let start = nozzle - aim.flat().unit_or(V3::FORWARD) * 0.35;
            let dist = (supply - start).flat().length();
            let segs = (dist / 0.44).ceil().clamp(2.0, 64.0) as usize;
            let mut prev = start;
            for k in 1..=segs {
                let t = k as f64 / segs as f64;
                let mut p = start.lerp(supply, t);
                let g = land.height(p.x, p.z) + 0.07;
                // Drops cleanly to the snow between the hands and the pump panel.
                let sag = (4.0 * t * (1.0 - t)).sqrt();
                p.y = p.y * (1.0 - sag * 0.90) + g * (sag * 0.90);
                let delta = p - prev;
                let len = delta.length();
                if len > 0.04 {
                    out.push(Body {
                        shape: Shape::Line,
                        at: prev,
                        turn: Quat::look(delta * (1.0 / len), V3::UP),
                        scale: (len * 1.04).min(0.50) as f32,
                        tint: [0.92, 0.72, 0.05],
                        pose: [0.0; 4],
                        vel: V3::ZERO,
                    });
                }
                prev = p;
            }
        }
    }
}

/// Update one-shot water-control hint timer.
pub fn tick_hint(duty: &mut Duty) {
    let in_fire = duty.seats.iter().any(|s| s.mode != Mode::Off);
    if in_fire && !duty.taught_water {
        duty.hint_left = if duty.hint_left == 0.0 && !duty.hint_shown {
            duty.hint_shown = true;
            4.5
        } else {
            (duty.hint_left - DT).max(0.0)
        };
        if duty.hint_left == 0.0 && duty.hint_shown {
            duty.taught_water = true;
        }
    } else if !in_fire || duty.taught_water {
        duty.hint_left = 0.0;
    }
}

/// Short one-shot hint text shown once in a player's life at their first fire.
pub fn hint_line(device: Device) -> (&'static str, &'static str) {
    match device {
        Device::Pad => ("RT", "WATER"),
        Device::Remote => ("CLICK", "WATER"),
        Device::Touch => ("+", "WATER"),
        _ => ("W", "WATER"),
    }
}

/// Helper for small-angle sin/cos test checks (unused warning guard).
#[allow(dead_code)]
fn _keep() {
    let _ = (sin(0.0), cos(0.0), sin_cos(0.0), sq(0.0));
}
