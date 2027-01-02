//! Roadside snow and earth jump ramps in Free Drive.
use guns_core::math::{atan2, sin_cos, sq, wrap_pi};
use guns_core::{Quat, V3, v3};
use guns_flight::car::{Car, Footing, Pedals};
use guns_render::guns_life::leap::{self, HALF_LENGTH, HALF_WIDTH, TOP_HALF_LENGTH, TOP_HALF_WIDTH};
use guns_render::guns_life::{Body, Shape};

use super::{Which, under::Solid};
use crate::land::Land;

/// Star thresholds in metres: every road car can reach one star (Kart reaches 21 m),
/// while quick cars (Truck, Tourer, Rally, Coupe, Arc, Jade, Snowmobile) reach three (33+ m at 30 m/s).
pub const TARGETS: [u32; 3] = [8, 16, 26];
/// Minimum ground jump distance to display a result, metres.
pub const MINIMUM_METRES: f64 = 4.0;
/// Seconds a landed jump result stays on screen, matching speed boards.
pub const RESULT_SHOWN: f64 = 4.0;

pub fn stars(metres: u32) -> usize {
    TARGETS.into_iter().filter(|&t| metres >= t).count()
}

/// A surveyed Alaska roadside jump site chosen by the search helper.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub at: [f64; 2],
    pub heading: f64,
    /// Distance from ramp centre to road centreline, metres.
    pub road_dist: f64,
    /// Road width at the site, metres.
    pub road_width: f64,
    /// Which side of the ramp's local `+across` axis the road lies on (`+1.0` right, `-1.0` left).
    pub road_side: f64,
}

/// Four open, level roadside jump sites on the Alaska map:
/// 0: Within three minutes' drive of Free Drive start (Seward Hwy south of Rabbit Creek).
/// 1: On the way to Girdwood (Seward Hwy beside Turnagain Arm before Girdwood Junction).
/// 2: In the Girdwood valley (open flat meadow beside Girdwood road).
/// 3: Near the plough yard / South Anchorage (open flat meadow beside South Anchorage road).
pub const SITES: [Site; 4] = [
    Site { at: [-36_666.3, -25_817.8], heading: 2.9561, road_dist: 22.0, road_width: 11.0, road_side: 1.0 },
    Site { at: [-1_726.1, -40_971.7], heading: -1.0677, road_dist: 26.0, road_width: 14.5, road_side: 1.0 },
    Site { at: [1_813.8, -37_838.9], heading: -2.4368, road_dist: 22.0, road_width: 6.8, road_side: -1.0 },
    Site { at: [-36_013.9, -21_467.8], heading: -3.1209, road_dist: 22.0, road_width: 9.0, road_side: -1.0 },
];

/// A placed jump ramp whose drawn mesh and tyre patch both evaluate `guns_life::leap::height`.
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub at: [f64; 2],
    pub heading: f64,
    pub base: f64,
    pub turn: Quat,
}

impl Ramp {
    /// A level ramp at `at`, facing `heading`, standing on flat ground at `base`.
    pub fn level(at: [f64; 2], heading: f64, base: f64) -> Self {
        Self { at, heading, base, turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0) }
    }

    /// Fit the ramp's base plane to the local terrain so both feet sit flush on the land.
    pub fn on_land(at: [f64; 2], heading: f64, land: &dyn Land) -> Self {
        let (s, c) = sin_cos(heading);
        let sample = |along: f64, across: f64| land.height(at[0] + s * along + c * across, at[1] + c * along - s * across);
        let mid = sample(0.0, 0.0);
        let front = sample(HALF_LENGTH, 0.0);
        let back = sample(-HALF_LENGTH, 0.0);
        let right = sample(0.0, TOP_HALF_WIDTH);
        let left = sample(0.0, -TOP_HALF_WIDTH);
        let pitch = atan2(front - back, 2.0 * HALF_LENGTH);
        let bank = atan2(left - right, 2.0 * TOP_HALF_WIDTH);
        let base = 0.5 * mid + 0.25 * (front + back);
        Self { at, heading, base, turn: Quat::from_heading_pitch_bank(heading, pitch, bank) }
    }

    /// World `[x, z]` from local `(along, across)` metres.
    pub fn world_xz(&self, along: f64, across: f64) -> [f64; 2] {
        let (s, c) = sin_cos(self.heading);
        [self.at[0] + s * along + c * across, self.at[1] + c * along - s * across]
    }

    /// World surface elevation on this ramp at local `(along, across)` metres.
    pub fn surface_y(&self, along: f64, across: f64) -> f64 {
        let dh = leap::height(along, across);
        let f = self.turn.forward();
        let r = self.turn.right();
        let u = self.turn.up();
        self.base + along * f.y + across * r.y + dh * u.y
    }

    /// Local `(along, across)` coordinates in metres from the ramp centre.
    pub fn local(&self, x: f64, z: f64) -> (f64, f64) {
        let (s, c) = sin_cos(self.heading);
        let (dx, dz) = (x - self.at[0], z - self.at[1]);
        (dx * s + dz * c, dx * c - dz * s)
    }

    /// Apply this ramp's surface to a tyre footing patch if the ramp rises above the existing ground.
    pub fn apply(&self, x: f64, z: f64, snow: f64, patch: &mut (Footing, f64)) {
        let (along, across) = self.local(x, z);
        if along.abs() >= HALF_LENGTH || across.abs() >= HALF_WIDTH {
            return;
        }
        let dh = leap::height(along, across);
        if dh <= 0.0 {
            return;
        }
        let y = self.surface_y(along, across);
        if y <= patch.0.height {
            return;
        }
        let e = 0.06;
        let hx = (leap::height(along, across + e) - leap::height(along, across - e)) / (2.0 * e);
        let hz = (leap::height(along + e, across) - leap::height(along - e, across)) / (2.0 * e);
        let normal = self.turn.rotate(v3(-hx, 1.0, -hz).unit()).unit();
        let (grip, soft, rough) = if snow > 0.5 { (0.86, 0.018, 0.004) } else { (0.84, 0.022, 0.005) };
        patch.0 = Footing { height: y, normal, grip, soft, rough };
        patch.1 = 1.0;
    }

    pub fn body(&self, snowy: bool) -> Body {
        Body {
            shape: if snowy { Shape::JumpSnow } else { Shape::JumpEarth },
            at: v3(self.at[0], self.base, self.at[1]),
            turn: self.turn,
            scale: 1.0,
            tint: [1.0; 3],
            pose: [0.0; 4],
            vel: V3::ZERO,
        }
    }
}

/// Apply the four fixed Alaska ramps to a footing patch (used by `Near::driven_patch` for car swaps and walkers).
pub(super) fn alaska_patch(x: f64, z: f64, land: &dyn Land, snow: f64, patch: &mut (Footing, f64)) {
    for site in &SITES {
        if (x - site.at[0]).abs() < HALF_LENGTH + HALF_WIDTH && (z - site.at[1]).abs() < HALF_LENGTH + HALF_WIDTH {
            Ramp::on_land(site.at, site.heading, land).apply(x, z, snow, patch);
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Flight {
    ramp: usize,
    from: [f64; 2],
    from_along: f64,
    direction: f64,
    started: f64,
    /// Peak downward speed seen during flight, m/s, for the landing thump in `knock`.
    peak_down: f64,
}

/// Per-tick jump transitions for one driver, used to trigger wheel snow puffs and landing thump.
#[derive(Clone, Copy, Debug, Default)]
pub struct JumpStep {
    pub took_off: bool,
    /// Downward speed on landing (m/s) when a jump touches down.
    pub landed_down: Option<f64>,
    pub record: bool,
}

/// Per-driver airborne jump tracker (independent for each split-screen player).
#[derive(Clone, Copy, Debug, Default)]
pub struct JumpDriver {
    previous: Option<V3>,
    last_which: Option<Which>,
    on_ramp: Option<usize>,
    flight: Option<Flight>,
    /// `(ramp_id, metres, until_time)` held for 4 seconds after landing.
    pub result: Option<(usize, u32, f64)>,
}

impl JumpDriver {
    fn tick(&mut self, ramps: &[Ramp], car: Option<(&Car, Which)>, time: f64) -> (Option<(usize, u32)>, JumpStep) {
        let mut step = JumpStep::default();
        let Some((car, which)) = car else {
            *self = Self::default();
            return (None, step);
        };
        let pos = car.pos;
        let Some(last) = self.previous.replace(pos) else {
            self.last_which = Some(which);
            return (None, step);
        };
        let swapped = self.last_which.replace(which) != Some(which);
        if (pos - last).length_sq() > sq(2.5) {
            self.on_ramp = None;
            self.flight = None;
            self.result = None;
            return (None, step);
        }
        if swapped {
            self.on_ramp = None;
            self.flight = None;
        }
        if self.result.is_some_and(|(_, _, until)| time >= until) {
            self.result = None;
        }
        let touching = car.wheels.iter().filter(|w| w.load > 0.0).count();
        if let Some(mut f) = self.flight {
            if time - f.started > 8.0 {
                self.flight = None;
                return (None, step);
            }
            f.peak_down = f.peak_down.max(-car.vel.y);
            if touching >= 2 {
                self.flight = None;
                step.landed_down = Some(f.peak_down);
                let Some(ramp) = ramps.get(f.ramp) else { return (None, step); };
                let (end_along, _) = ramp.local(pos.x, pos.z);
                let progress = (end_along - f.from_along) * f.direction;
                let dist = (sq(pos.x - f.from[0]) + sq(pos.z - f.from[1])).sqrt();
                if dist >= MINIMUM_METRES && progress >= MINIMUM_METRES && car.att.up().y > 0.5 {
                    let metres = dist.round() as u32;
                    self.result = Some((f.ramp, metres, time + RESULT_SHOWN));
                    return (Some((f.ramp, metres)), step);
                }
            } else {
                self.flight = Some(f);
            }
            return (None, step);
        }
        let speed = car.vel.flat().length();
        if touching > 0 {
            let on = ramps.iter().enumerate().find_map(|(id, ramp)| {
                let (along, across) = ramp.local(pos.x, pos.z);
                (along.abs() < HALF_LENGTH && across.abs() < HALF_WIDTH && car.floor().y >= ramp.base - 0.5)
                    .then_some(id)
            });
            self.on_ramp = if speed > 3.0 { on } else { None };
        } else if let Some(id) = self.on_ramp.take() && let Some(ramp) = ramps.get(id) {
            let (along, across) = ramp.local(pos.x, pos.z);
            let axis = V3::from_heading(ramp.heading, 0.0);
            let v_along = car.vel.dot(axis);
            if speed > 4.0 && v_along.abs() > 3.0 && along.abs() < HALF_LENGTH + 2.0 && across.abs() < HALF_WIDTH + 2.0 {
                self.flight = Some(Flight {
                    ramp: id,
                    from: [pos.x, pos.z],
                    from_along: along,
                    direction: v_along.signum(),
                    started: time,
                    peak_down: (-car.vel.y).max(0.0),
                });
                step.took_off = true;
            }
        }
        (None, step)
    }
}

/// Active jump ramps, props, solids, per-driver tracking, and saved best distances.
#[derive(Clone, Debug, Default)]
pub struct Jumps {
    pub(crate) ramps: Vec<Ramp>,
    pub(crate) props: Vec<Body>,
    pub(crate) solids: Vec<Solid>,
    pub(crate) drivers: [JumpDriver; 2],
    pub(crate) records: [u32; 4],
}

fn prop(shape: Shape, at: V3, heading: f64, scale: f32, tint: [f32; 3]) -> Body {
    Body {
        shape,
        at,
        turn: Quat::from_heading_pitch_bank(heading, 0.0, 0.0),
        scale,
        tint,
        pose: [0.0; 4],
        vel: V3::ZERO,
    }
}

impl Jumps {
    /// Lay all four Alaska jump sites with their ramps, flags, lip boards, roadside signs, and solid hitboxes.
    pub fn lay(land: &dyn Land) -> Self {
        let mut out = Self::default();
        for site in &SITES {
            let ramp = Ramp::on_land(site.at, site.heading, land);
            out.ramps.push(ramp);
            let h = ramp.heading;
            // Two bright flags at each end, outside the 9 m driving lane.
            for end in [-1.0_f64, 1.0] {
                for side in [-1.0_f64, 1.0] {
                    let [x, z] = ramp.world_xz(end * (HALF_LENGTH + 1.5), side * (TOP_HALF_WIDTH + 1.6));
                    let y = land.height(x, z);
                    let yaw = h + if side > 0.0 { 0.0 } else { core::f64::consts::PI };
                    out.props.push(prop(Shape::StageFlag, v3(x, y, z), yaw, 0.78, [1.0, 0.36, 0.02]));
                    out.solids.push(Solid { heading: h, top: y + 3.6, ..Solid::post([x, z], 0.18) });
                }
            }
            // Low striped board at both sides of each lip, outside the 9 m driving top.
            for end in [-1.0_f64, 1.0] {
                for side in [-1.0_f64, 1.0] {
                    let along = end * TOP_HALF_LENGTH;
                    let across = side * (TOP_HALF_WIDTH + 1.25);
                    let [x, z] = ramp.world_xz(along, across);
                    let y = ramp.surface_y(along, across).max(land.height(x, z));
                    out.props.push(prop(Shape::JumpBoard, v3(x, y, z), h, 1.0, [1.0; 3]));
                    out.solids.push(Solid {
                        at: [x, z],
                        heading: h,
                        half: [0.56, 0.10],
                        top: y + 0.95,
                        vel: V3::ZERO,
                        who: 0,
                    });
                }
            }
            // One picture board beside the road showing a car in the air, visible from both directions.
            let sign_across = site.road_side * (site.road_dist - 0.5 * site.road_width - 3.6).max(HALF_WIDTH + 2.2);
            let [sx, sz] = ramp.world_xz(0.0, sign_across);
            let sy = land.height(sx, sz);
            out.props.push(prop(Shape::JumpSign, v3(sx, sy, sz), h, 1.0, [1.0; 3]));
            out.solids.push(Solid {
                at: [sx, sz],
                heading: h,
                half: [1.9, 0.15],
                top: sy + 3.6,
                vel: V3::ZERO,
                who: 0,
            });
        }
        out
    }

    pub fn nearby(&self, pos: V3) -> impl Iterator<Item = Solid> + '_ {
        self.solids.iter().copied().filter(move |s| sq(s.at[0] - pos.x) + sq(s.at[1] - pos.z) < sq(45.0))
    }

    /// Update jump flight state for both players. Returns per-seat takeoff/landing/record events.
    pub fn tick(&mut self, cars: [Option<(&Car, Which)>; 2], time: f64) -> [JumpStep; 2] {
        let mut steps = [JumpStep::default(); 2];
        for (seat, (driver, car)) in self.drivers.iter_mut().zip(cars).enumerate() {
            let (scored, mut step) = driver.tick(&self.ramps, car, time);
            if let Some((id, metres)) = scored
                && let Some(best) = self.records.get_mut(id)
                && metres > *best
            {
                *best = metres;
                step.record = true;
            }
            steps[seat] = step;
        }
        steps
    }

    pub fn patch(&self, x: f64, z: f64, snow: f64, mut patch: (Footing, f64)) -> (Footing, f64) {
        for ramp in &self.ramps {
            if (x - ramp.at[0]).abs() < HALF_LENGTH + HALF_WIDTH && (z - ramp.at[1]).abs() < HALF_LENGTH + HALF_WIDTH {
                ramp.apply(x, z, snow, &mut patch);
            }
        }
        patch
    }

    /// Gentle centring assistance when Easy is on and the driver lets go of the wheel.
    pub fn assist(&self, car: &Car, pedals: &mut Pedals, easy: bool) {
        if !easy || pedals.steer.abs() >= 0.05 || pedals.reverse {
            return;
        }
        let speed = car.speed();
        if speed < 3.0 {
            return;
        }
        let forward = car.att.forward();
        for ramp in &self.ramps {
            let (along, across) = ramp.local(car.pos.x, car.pos.z);
            if along.abs() > HALF_LENGTH + 35.0 || across.abs() > TOP_HALF_WIDTH + 2.5 {
                continue;
            }
            let axis = V3::from_heading(ramp.heading, 0.0);
            let dir = if forward.dot(axis) >= 0.0 { 1.0 } else { -1.0 };
            let target_heading = if dir > 0.0 { ramp.heading } else { wrap_pi(ramp.heading + core::f64::consts::PI) };
            let err = wrap_pi(target_heading - forward.heading());
            if err.abs() > 0.45 {
                continue;
            }
            let look = (speed * 0.65).max(8.0);
            let offset = -dir * across;
            pedals.steer = ((err + offset / look) * 1.4).clamp(-0.42, 0.42);
            return;
        }
    }

    pub fn draw(&self, eye: V3, snowy: bool, out: &mut Vec<Body>) {
        for ramp in &self.ramps {
            if sq(ramp.at[0] - eye.x) + sq(ramp.at[1] - eye.z) < sq(650.0) {
                out.push(ramp.body(snowy));
            }
        }
        for b in &self.props {
            if sq(b.at.x - eye.x) + sq(b.at.z - eye.z) < sq(450.0) {
                out.push(*b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use crate::wheels::{Wheels, Which, cars, guest::Guest, highway, navigation::Navigation, under::Near};
    use guns_core::{DT, Device, DeviceInput, units::deg};
    use guns_render::guns_world::{Ground, Pack, pack::{Layer, cover}, roads::{Kind, Roads}, towns::Towns};
    use std::sync::{Arc, LazyLock};

    static ALASKA: LazyLock<(crate::Terrain, Vec<u8>)> = LazyLock::new(|| {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/world/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let gwp = read("alaska.gwp");
        let pack = Pack::open(&gwp).unwrap();
        let cover_grid = pack.plain(Layer::Cover, 0, 8192).unwrap();
        let ground = Arc::new(Ground::read(&pack).unwrap());
        let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
        let roads = Arc::new(Roads::read(&read("alaska.gwr")).unwrap());
        let land = crate::Terrain::new(ground, Some(towns)).with_roads(Some(roads));
        (land, cover_grid)
    });

    fn run_jump(which: Which, dir: f64, target_speed: f64, easy: bool, snow_day: f64) -> (f64, f64, f64, f64, f64) {
        let heading = if dir > 0.0 { 0.0 } else { core::f64::consts::PI };
        let speed = target_speed.min(which.make().top_speed);
        let start_z = -dir * (HALF_LENGTH + 20.0);
        let mut w = Wheels::depart_from(&Plain, None, which, [0.0, start_z], heading);
        assert!(std::ptr::eq(w.car.make, which.make()), "wrong make for {which:?}");
        w.sky.day = snow_day;
        w.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        w.hands.gentle = easy;
        let forward = V3::from_heading(heading, 0.0);
        w.car.vel = forward * speed;
        let pedals = Pedals { go: 1.0, ..Default::default() };
        let mut min_up = 1.0_f64;
        let mut max_yaw = 0.0_f64;
        let mut air_ticks = 0u32;
        let mut max_air_ticks = 0u32;
        let mut takeoff: Option<[f64; 2]> = None;
        let mut best_dist = 0.0_f64;
        let mut landed_at: Option<u32> = None;
        let mut post_land_speed = 0.0_f64;
        for tick in 0..120 * 14 {
            let past_foot = dir * w.car.pos.z > -(HALF_LENGTH + 2.0);
            if !past_foot {
                let along = w.car.vel.dot(forward);
                w.car.vel += forward * (speed - along) * 0.2;
            }
            let mut p = pedals;
            w.jumps.assist(&w.car, &mut p, easy);
            w.go(&p, &Plain, None, &[]);
            min_up = min_up.min(w.car.att.up().y);
            let yaw = wrap_pi(w.car.att.forward().heading() - heading).abs();
            max_yaw = max_yaw.max(yaw);
            let all_off = w.car.wheels.iter().all(|wh| wh.load <= 0.0);
            let two_down = w.car.wheels.iter().filter(|wh| wh.load > 0.0).count() >= 2;
            if all_off && dir * w.car.pos.z > -HALF_LENGTH {
                if takeoff.is_none() {
                    takeoff = Some([w.car.pos.x, w.car.pos.z]);
                }
                air_ticks += 1;
                max_air_ticks = max_air_ticks.max(air_ticks);
            } else {
                if let Some(from) = takeoff && two_down {
                    let dist = (sq(w.car.pos.x - from[0]) + sq(w.car.pos.z - from[1])).sqrt();
                    best_dist = best_dist.max(dist);
                    if air_ticks >= 4 && landed_at.is_none() {
                        landed_at = Some(tick);
                    }
                    takeoff = None;
                }
                if !all_off {
                    air_ticks = 0;
                }
            }
            if landed_at.is_none() && dir * w.car.pos.z > HALF_LENGTH + 4.0 && two_down {
                landed_at = Some(tick);
            }
            if let Some(t) = landed_at && tick >= t + 360 {
                post_land_speed = w.car.speed();
                break;
            }
        }
        assert!(landed_at.is_some(), "{which:?} dir {dir} v={speed:.1} never cleared ramp (z={:.1})", w.car.pos.z);
        (min_up, max_yaw, f64::from(max_air_ticks) * DT, post_land_speed, best_dist)
    }

    #[test]
    fn every_vehicle_jumps_cleanly_from_both_ends_at_every_speed() {
        for which in cars::RING {
            for dir in [1.0, -1.0] {
                for target in [12.0_f64, 20.0, 30.0, 40.0] {
                    let speed = target.min(which.make().top_speed);
                    let (min_up, max_yaw, air_s, after_speed, dist) = run_jump(which, dir, target, false, 60.0);
                    if dir > 0.0 {
                        println!("{which:?} v={speed:.1} air={air_s:.2}s dist={dist:.1}m min_up={min_up:.3} yaw={:.1}deg after={after_speed:.1}m/s", max_yaw.to_degrees());
                    }
                    assert!(
                        min_up > 0.5,
                        "{which:?} dir={dir} v={speed:.1} rolled/pitched badly: min_up={min_up:.3}"
                    );
                    assert!(
                        max_yaw <= deg(15.0),
                        "{which:?} dir={dir} v={speed:.1} turned {:.1} deg (> 15)",
                        max_yaw.to_degrees()
                    );
                    assert!(
                        after_speed > 3.0,
                        "{which:?} dir={dir} v={speed:.1} stalled 3s after landing: {after_speed:.2} m/s"
                    );
                    if target == 30.0 && which.make().top_speed >= 30.0 {
                        assert!(
                            air_s >= 0.5,
                            "{which:?} dir={dir} at 30 m/s only airborne {air_s:.3} s (< 0.5 s)"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn easy_mode_and_second_player_jump_cleanly() {
        let mut w = Wheels::free_drive(&Plain, None);
        w.sky.day = 60.0;
        w.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        w.stand([1.2, -(HALF_LENGTH + 25.0)], 0.0, &Plain);
        w.hands.gentle = true;
        w.car.vel = V3::FORWARD * 30.0;
        w.add_second_player(&Plain);
        w.stand_second([-1.5, -(HALF_LENGTH + 35.0)], 0.0, &Plain);
        {
            let c = w.world.as_mut().unwrap().companion.as_mut().unwrap();
            c.hands.gentle = true;
            c.car.vel = V3::FORWARD * 30.0;
        }
        let pad = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 1.0], ..Default::default() };
        let mut party = [None; crate::couch::PLACES];
        party[0] = Some(pad);
        party[1] = Some(pad);
        let mut p1_air = 0u32;
        let mut p2_air = 0u32;
        for _ in 0..120 * 7 {
            w.read_all(&party, 1920.0, None, &Plain, DT);
            w.tick(&Plain, None, &[]);
            assert!(w.car.att.up().y > 0.5, "P1 rolled: {}", w.car.att.up().y);
            assert!(w.car.att.forward().heading().abs() <= deg(15.0), "P1 yaw: {}", w.car.att.forward().heading().to_degrees());
            if w.car.wheels.iter().all(|wh| wh.load <= 0.0) { p1_air += 1; }
            let c = w.companion().unwrap();
            assert!(c.car.att.up().y > 0.5, "P2 rolled: {}", c.car.att.up().y);
            assert!(c.car.att.forward().heading().abs() <= deg(15.0), "P2 yaw: {}", c.car.att.forward().heading().to_degrees());
            if c.car.wheels.iter().all(|wh| wh.load <= 0.0) { p2_air += 1; }
        }
        assert!(f64::from(p1_air) * DT >= 0.5, "P1 air {:.3}s", f64::from(p1_air) * DT);
        assert!(f64::from(p2_air) * DT >= 0.5, "P2 air {:.3}s", f64::from(p2_air) * DT);
        assert!(w.car.speed() > 10.0 && w.companion().unwrap().car.speed() > 10.0);
    }

    #[test]
    fn four_alaska_sites_are_open_level_and_driveable_both_ways_from_the_road() {
        let (land, cover_grid) = &*ALASKA;
        let roads = &land.built().unwrap().roads;
        let start = highway::departure_pose(land).0;
        let cover_at = |x: f64, z: f64| -> u8 {
            let ix = ((x + 61_440.0) / 15.0).floor() as usize;
            let iz = ((z + 61_440.0) / 15.0).floor() as usize;
            cover_grid[iz * 8192 + ix]
        };

        let jumps = Jumps::lay(land);
        assert_eq!(jumps.ramps.len(), 4);
        assert_eq!(jumps.props.len(), 4 * 9);
        assert_eq!(jumps.solids.len(), 4 * 9);

        // First site lies within 3 minutes' drive of Free Drive departure.
        let nav0 = Navigation::plan(roads, start, SITES[0].at).expect("route to site 0");
        let dist0: f64 = nav0.path.windows(2).map(|p| (sq(p[1][0] - p[0][0]) + sq(p[1][1] - p[0][1])).sqrt()).sum();
        assert!(dist0 < 4_500.0, "site 0 is {dist0:.0} m from departure (> 3 min at 25 m/s)");
        let stages = crate::wheels::stages::survey(land);
        for (idx, site) in SITES.iter().enumerate() {
            for st in stages.iter() {
                assert!(
                    sq(st.at[0] - site.at[0]) + sq(st.at[1] - site.at[1]) > sq(250.0),
                    "site {idx} too close to rally stage {}",
                    st.name
                );
            }
        }

        for (idx, (site, ramp)) in SITES.iter().zip(&jumps.ramps).enumerate() {
            assert!((12.0..=45.0).contains(&site.road_dist), "site {idx} road_dist");
            assert!(Navigation::plan(roads, start, site.at).is_some(), "site {idx} unreachable");
            // Verify >= 5 m from every lane edge for the full ramp footprint, and 90 m clear before & after.
            let near_ways = roads.near(site.at, HALF_LENGTH + 110.0);
            let mut al = -(HALF_LENGTH + 90.0);
            while al <= HALF_LENGTH + 90.0 {
                for ac in [-8.5_f64, 0.0, 8.5] {
                    let p = ramp.world_xz(al, ac);
                    assert!(!land.wet(p[0], p[1]), "site {idx} wet at ({al},{ac})");
                    assert_ne!(cover_at(p[0], p[1]), cover::FOREST, "site {idx} forest at ({al},{ac})");
                }
                let p = ramp.world_xz(al, 0.0);
                for &nw in &near_ways {
                    let w = &roads.ways[nw];
                    if w.tunnel { continue; }
                    let d = roads.away(nw, p) - 0.5 * w.width;
                    let need = if al.abs() <= HALF_LENGTH { HALF_WIDTH + 5.0 } else { 6.5 };
                    assert!(d >= need, "site {idx} too close to way {nw} at al={al}: {d:.1} < {need:.1}");
                }
                al += 10.0;
            }
            // Props sit solidly on the ground and outside the 9 m driving top & road lanes.
            for solid in &jumps.solids[idx * 9..(idx + 1) * 9] {
                let (sal, sac) = ramp.local(solid.at[0], solid.at[1]);
                assert!(sac.abs() >= TOP_HALF_WIDTH + 1.0, "site {idx} prop inside driving lane at ({sal:.1},{sac:.1})");
                for &nw in &near_ways {
                    let w = &roads.ways[nw];
                    if w.tunnel { continue; }
                    let d = roads.away(nw, solid.at) - 0.5 * w.width;
                    assert!(d >= 2.0, "site {idx} prop on road way {nw}: {d:.1} m");
                }
            }

            // Drive a car from the road onto and over the ramp, from BOTH directions, on the real Alaska land.
            for dir in [-1.0_f64, 1.0] {
                let road_start = ramp.world_xz(-dir * 115.0, site.road_side * site.road_dist);
                let approach = ramp.world_xz(-dir * 70.0, 0.0);
                let entry = ramp.world_xz(-dir * (HALF_LENGTH + 8.0), 0.0);
                let across = ramp.world_xz(dir * (HALF_LENGTH + 15.0), 0.0);
                let exit = ramp.world_xz(dir * 90.0, 0.0);
                let heading = if dir > 0.0 { ramp.heading } else { wrap_pi(ramp.heading + core::f64::consts::PI) };
                let mut w = Wheels::free_drive(land, None);
                w.sky.day = 60.0;
                w.stand(road_start, heading, land);
                w.hands.gentle = true;
                w.car.vel = V3::from_heading(heading, 0.0) * 18.0;
                let mut driver = Guest::new(Device::Pad, vec![road_start, approach, entry, across, exit], 26.0);
                let mut reached_top = false;
                let mut cleared = false;
                for _ in 0..120 * 16 {
                    let input = driver.input(&w);
                    w.read(&input, land);
                    w.tick(land, None, &[]);
                    assert!(w.car.att.up().y > 0.5, "site {idx} dir {dir} rolled over");
                    let (al, ac) = ramp.local(w.car.pos.x, w.car.pos.z);
                    if al.abs() < 8.0 && ac.abs() < TOP_HALF_WIDTH + 2.0 {
                        reached_top = true;
                    }
                    if reached_top && dir * al > HALF_LENGTH + 10.0 {
                        cleared = true;
                        break;
                    }
                }
                assert!(reached_top && cleared, "site {idx} dir {dir} failed to jump from road (pos={:?})", w.car.pos);
            }
        }
    }

    #[test]
    fn traffic_never_touches_any_jump_ramp_or_prop() {
        use guns_render::guns_life::{Country, Cover, Life};
        struct LandCountry(crate::Terrain);
        impl Country for LandCountry {
            fn height(&self, east: f64, north: f64) -> f64 { self.0.height(east, north) }
            fn cover(&self, east: f64, north: f64) -> Cover {
                if self.0.wet(east, north) { Cover { water: 1.0, ..Default::default() } }
                else { Cover { field: 1.0, ..Default::default() } }
            }
        }
        let (land, _) = &*ALASKA;
        let built = land.built().unwrap();
        let jumps = Jumps::lay(land);
        for (idx, ramp) in jumps.ramps.iter().enumerate() {
            let mut life = Life::new(7, Arc::new(LandCountry(land.clone())), V3::ZERO);
            life.use_roads(built.roads.clone());
            life.use_towns(built.towns.clone());
            let eye = v3(ramp.at[0], ramp.base + 5.0, ramp.at[1]);
            let jet = guns_core::JetFrame { pos: eye, ..Default::default() };
            for step in 0..30 {
                life.step(&jet, f64::from(step) * 4.0);
                for (_, pos, _) in life.traffic() {
                    let (al, ac) = ramp.local(pos.x, pos.z);
                    assert!(
                        al.abs() > HALF_LENGTH + 3.0 || ac.abs() > HALF_WIDTH + 3.0,
                        "site {idx} traffic at ({al:.1}, {ac:.1}) touched ramp"
                    );
                    for solid in &jumps.solids[idx * 9..(idx + 1) * 9] {
                        assert!(
                            solid.holds(pos).is_none(),
                            "site {idx} traffic hit jump prop at {:?}",
                            solid.at
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn jump_scoring_stars_save_compat_and_edge_cases() {
        use super::super::save::DriveSave;

        // 1. Star thresholds match vehicle capabilities.
        assert_eq!(stars(3), 0);
        assert_eq!(stars(7), 0);
        assert_eq!(stars(8), 1);
        assert_eq!(stars(15), 1);
        assert_eq!(stars(16), 2);
        assert_eq!(stars(25), 2);
        assert_eq!(stars(26), 3);

        // 2. Real jump scores ground metres, lasts 4 seconds, and saves cleanly.
        let mut w = Wheels::free_drive(&Plain, None);
        w.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        w.stand([0.0, -(HALF_LENGTH + 20.0)], 0.0, &Plain);
        w.car.vel = V3::FORWARD * 30.0;
        let pedals = Pedals { go: 1.0, ..Default::default() };
        let mut scored = None;
        for _ in 0..120 * 6 {
            w.go(&pedals, &Plain, None, &[]);
            if scored.is_none() && let Some((_, m, until)) = w.jumps.drivers[0].result {
                scored = Some((m, until));
            }
        }
        let (metres, until) = scored.expect("30 m/s truck jump must score");
        assert!(metres >= 26, "expected 3-star jump at 30 m/s, got {metres} m");
        assert_eq!(stars(metres), 3);
        assert_eq!(w.jumps.records[0], metres);
        // Result expires after 4 seconds.
        while w.time < until + 0.1 {
            w.go(&Pedals::default(), &Plain, None, &[]);
        }
        assert!(w.jumps.drivers[0].result.is_none(), "result should expire after 4 s");

        // 3. Save compatibility: old save without drive-jumps, new save round-trip, and ignoring drive-jumps.
        let old_save = DriveSave::read(b"drive-at 1 2 0.1\ndrive-car rally 0.9 0.0\n");
        assert_eq!(old_save.jumps, [0; 4]);
        let snap = w.snapshot();
        assert_eq!(snap.jumps[0], metres);
        let text = snap.write();
        assert!(text.contains(&format!("drive-jumps {metres} 0 0 0")));
        let restored = DriveSave::read(text.as_bytes());
        assert_eq!(restored.jumps, snap.jumps);
        let stripped: String = text.lines().filter(|l| !l.starts_with("drive-jumps")).collect::<Vec<_>>().join("\n");
        let prev_build = DriveSave::read(stripped.as_bytes());
        assert!(prev_build.has_saved && prev_build.which == snap.which && prev_build.jumps == [0; 4]);

        // 4. Under 4 m nothing is shown (slow Odyssey hop).
        let mut slow = Wheels::depart_from(&Plain, None, Which::Odyssey, [0.0, -(HALF_LENGTH + 12.0)], 0.0);
        slow.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        slow.car.vel = V3::FORWARD * 12.0;
        for _ in 0..120 * 5 {
            slow.go(&pedals, &Plain, None, &[]);
            assert!(slow.jumps.drivers[0].result.is_none(), "under 4 m should show nothing: {:?}", slow.jumps.drivers[0].result);
        }

        // 5. Two players each have their own result (P2 jumps while P1 parks on top).
        let mut pair = Wheels::free_drive(&Plain, None);
        pair.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        pair.stand([0.0, 0.0], 0.0, &Plain); // P1 parked on top of the ramp
        pair.add_second_player(&Plain);
        pair.stand_second([2.5, -(HALF_LENGTH + 20.0)], 0.0, &Plain);
        pair.world.as_mut().unwrap().companion.as_mut().unwrap().car.vel = V3::FORWARD * 28.0;
        let pad_go = DeviceInput { device: Device::Pad as u32, pads: 2, triggers: [0.0, 1.0], ..Default::default() };
        let pad_idle = DeviceInput { device: Device::Pad as u32, pads: 2, ..Default::default() };
        let mut p2_scored = false;
        for _ in 0..120 * 5 {
            let mut party = [None; crate::couch::PLACES];
            party[0] = Some(pad_idle);
            party[1] = Some(pad_go);
            pair.read_all(&party, 1920.0, None, &Plain, DT);
            pair.tick(&Plain, None, &[]);
            assert!(pair.jumps.drivers[0].result.is_none(), "parked P1 must not score");
            if pair.jumps.drivers[1].result.is_some() { p2_scored = true; }
        }
        assert!(p2_scored, "P2 should have scored its own jump");

        // 6. Rolling back down, recovering to road mid-jump, and swapping cars on the ramp count for nothing.
        let mut edge = Wheels::free_drive(&Plain, None);
        edge.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
        // Roll backward down the ramp from the lip.
        edge.stand([0.0, -TOP_HALF_LENGTH - 3.0], 0.0, &Plain);
        let rev = Pedals { go: -0.6, reverse: true, ..Default::default() };
        for _ in 0..120 * 4 {
            edge.go(&rev, &Plain, None, &[]);
            assert!(edge.jumps.drivers[0].result.is_none());
        }
        // Change car on top of the ramp.
        edge.stand([0.0, 0.0], 0.0, &Plain);
        edge.go(&Pedals::default(), &Plain, None, &[]);
        edge.change(&Plain);
        for _ in 0..60 {
            edge.go(&Pedals::default(), &Plain, None, &[]);
            assert!(edge.jumps.drivers[0].result.is_none());
        }
        // Launch into the air then recover back to the road mid-flight.
        edge.stand([0.0, -(HALF_LENGTH + 20.0)], 0.0, &Plain);
        edge.car.vel = V3::FORWARD * 30.0;
        let mut recovered = false;
        for _ in 0..120 * 4 {
            edge.go(&pedals, &Plain, None, &[]);
            if !recovered && edge.jumps.drivers[0].flight.is_some() {
                edge.stand([0.0, -80.0], 0.0, &Plain);
                recovered = true;
            }
            assert!(edge.jumps.drivers[0].result.is_none(), "recovered jump must not score");
        }
        assert!(recovered, "should have entered flight before recovery");
    }

    #[test]
    fn camera_stays_calm_puffs_fire_and_landing_thump_is_bounded() {
        // Compare against hitting a kerb/solid at speed (10 m/s).
        let mut kerb_car = Wheels::free_drive(&Plain, None);
        kerb_car.stand([0.0, -5.0], 0.0, &Plain);
        kerb_car.car.vel = V3::FORWARD * 10.0;
        let kerb = Solid { at: [0.0, 2.0], heading: 0.0, half: [2.0, 0.4], top: 1.5, vel: V3::ZERO, who: 0 };
        let mut kerb_knock = 0.0_f64;
        for _ in 0..120 {
            kerb_car.go(&Pedals::default(), &Plain, None, &[kerb]);
            if kerb_car.knock.1 < 0.02 {
                kerb_knock = kerb_knock.max(kerb_car.knock.0);
            }
        }
        assert!(kerb_knock > 2.5, "expected kerb hit > 2.5 m/s, got {kerb_knock:.2}");

        for inside in [false, true] {
            let mut w = Wheels::free_drive(&Plain, None);
            w.sky.day = 60.0;
            w.inside = inside;
            w.jumps.ramps.push(Ramp::level([0.0, 0.0], 0.0, 0.0));
            w.stand([0.0, -(HALF_LENGTH + 25.0)], 0.0, &Plain);
            w.car.vel = V3::FORWARD * 30.0;
            w.follow(1.0, 1.0 / 60.0);
            let pedals = Pedals { go: 1.0, ..Default::default() };
            let mut headings: Vec<f64> = Vec::new();
            let mut max_lean = 0.0_f64;
            let mut max_turn_tenth = 0.0_f64;
            let mut lip_puffs = 0usize;
            let mut land_puffs_before = 0usize;
            let mut land_puffs_after = 0usize;
            let mut land_knock = 0.0_f64;
            let mut was_flying = false;
            for tick in 0..120 * 5 {
                let prev_puffs = w.puffs(w.car.pos - V3::FORWARD * 8.0, &Plain).len();
                w.go(&pedals, &Plain, None, &[]);
                let flying = w.jumps.drivers[0].flight.is_some();
                if flying && !was_flying {
                    let puffs = w.puffs(w.car.pos - V3::FORWARD * 8.0, &Plain);
                    lip_puffs = puffs.iter().filter(|p| p.color[2] > p.color[0]).count();
                }
                if was_flying && !flying {
                    land_puffs_before = prev_puffs;
                    land_puffs_after = w.puffs(w.car.pos - V3::FORWARD * 8.0, &Plain).len();
                    if w.knock.1 < 0.02 {
                        land_knock = land_knock.max(w.knock.0);
                    }
                }
                was_flying = flying;
                if tick % 2 == 1 {
                    w.follow(1.0, 1.0 / 60.0);
                    let cam = w.camera(&Plain);
                    let (h, _, bank) = cam.att.heading_pitch_bank();
                    max_lean = max_lean.max(bank.abs());
                    if headings.len() >= 6 {
                        let turn = wrap_pi(h - headings[headings.len() - 6]).abs();
                        max_turn_tenth = max_turn_tenth.max(turn);
                    }
                    headings.push(h);
                }
            }
            println!(
                "inside={inside}: max_lean={:.2}deg max_turn_0.1s={:.2}deg lip_puffs={lip_puffs} land_puffs={land_puffs_before}->{land_puffs_after} land_knock={land_knock:.2} kerb={kerb_knock:.2}",
                max_lean.to_degrees(),
                max_turn_tenth.to_degrees()
            );
            assert!(max_lean <= deg(3.0), "inside={inside}: leaned {:.2} deg (> 3)", max_lean.to_degrees());
            assert!(max_turn_tenth <= deg(4.0), "inside={inside}: turned {:.2} deg in 0.1 s (> 4)", max_turn_tenth.to_degrees());
            assert!(lip_puffs >= 4, "inside={inside}: expected snow puffs at lip, got {lip_puffs}");
            assert!(land_puffs_after > land_puffs_before, "inside={inside}: expected landing puff burst ({land_puffs_before} -> {land_puffs_after})");
            assert!(land_knock > 0.6, "inside={inside}: expected landing thump in knock, got {land_knock:.2}");
            assert!(land_knock <= kerb_knock, "inside={inside}: landing thump {land_knock:.2} louder than kerb {kerb_knock:.2}");
        }
    }

    #[test]
    #[ignore = "site search helper to pick four open roadside jump spots on Alaska"]
    fn find_four_alaska_jump_sites() {
        let (land, cover_grid) = &*ALASKA;
        let roads = &land.built().unwrap().roads;
        let towns = &land.built().unwrap().towns;
        let cover_at = |x: f64, z: f64| -> u8 {
            let ix = ((x + 61_440.0) / 15.0).floor() as i32;
            let iz = ((z + 61_440.0) / 15.0).floor() as i32;
            if !(0..8192).contains(&ix) || !(0..8192).contains(&iz) {
                return cover::WATER;
            }
            cover_grid[(iz * 8192 + ix) as usize]
        };

        let start = highway::departure_pose(land).0;
        let plough_yard = [-36_709.0_f64, -24_668.5];
        let stages = crate::wheels::stages::survey(land);
        for st in stages.iter() {
            println!("Stage {}: at={:?}", st.name, st.at);
        }
        type Region = (&'static str, [f64; 2], f64, Box<dyn Fn([f64; 2]) -> bool>);
        struct Candidate {
            score: f64,
            at: [f64; 2],
            heading: f64,
            dist: f64,
            grade: f64,
            cross: f64,
            resid: f64,
            way: usize,
            side: f64,
        }
        let regions: [Region; 2] = [
            ("seward-near-plough", plough_yard, 2500.0, Box::new(move |p| {
                let d_yard = (sq(p[0] - plough_yard[0]) + sq(p[1] - plough_yard[1])).sqrt();
                (200.0..=2500.0).contains(&d_yard)
            })),
            ("south-anchorage-clean", start, 4200.0, Box::new(move |p| {
                let d_start = (sq(p[0] - start[0]) + sq(p[1] - start[1])).sqrt();
                let d_site3 = (sq(p[0] + 36_013.9) + sq(p[1] + 21_467.8)).sqrt();
                (400.0..=4000.0).contains(&d_start) && d_site3 > 1000.0
            })),
        ];

        for (rname, center_r, radius_r, in_region) in &regions {
            let mut best: Vec<Candidate> = Vec::new();
            for way_idx in roads.near(*center_r, *radius_r) {
                let way = &roads.ways[way_idx];
                if way.tunnel || way.bridge || matches!(way.kind, Kind::Rail | Kind::Taxiway | Kind::Track | Kind::Service) {
                    continue;
                }
                if way.length < 40.0 || way.width < 4.5 {
                    continue;
                }
                let mut along_w = 20.0_f64.min(way.length * 0.5);
                while along_w <= (way.length - 20.0).max(way.length * 0.5) {
                    let (road_pt, h) = roads.along(way_idx, along_w);
                    if !in_region(road_pt) {
                        along_w += 30.0;
                        continue;
                    }
                    let (s, c) = sin_cos(h);
                    for side in [-1.0_f64, 1.0] {
                        for dist in [14.0_f64, 18.0, 22.0, 26.0, 32.0, 38.0, 44.0] {
                            let centre = [road_pt[0] + c * side * dist, road_pt[1] - s * side * dist];
                            let ramp = Ramp::on_land(centre, h, land);
                            let f = ramp.turn.forward();
                            let r = ramp.turn.right();
                            let mut ok = true;
                            let (mut max_grade, mut max_cross, mut max_resid) = (0.0_f64, 0.0_f64, 0.0_f64);
                            let mut al = -(HALF_LENGTH + 90.0);
                            while al <= HALF_LENGTH + 90.0 && ok {
                                let p0 = ramp.world_xz(al, 0.0);
                                let p1 = ramp.world_xz(al + 6.0, 0.0);
                                let y0 = land.height(p0[0], p0[1]);
                                let y1 = land.height(p1[0], p1[1]);
                                max_grade = max_grade.max(((y1 - y0) / 6.0).abs());
                                if max_grade > 0.09 { ok = false; break; }
                                for ac in [-8.5_f64, -4.5, 0.0, 4.5, 8.5] {
                                    let p = ramp.world_xz(al, ac);
                                    let y = land.height(p[0], p[1]);
                                    if y < 1.0 || land.wet(p[0], p[1]) { ok = false; break; }
                                    if matches!(cover_at(p[0], p[1]), cover::FOREST | cover::WATER | cover::ICE | cover::MUD) {
                                        ok = false; break;
                                    }
                                    if ac.abs() <= 4.5 {
                                        max_cross = max_cross.max(((y - y0) / ac.abs().max(1.0)).abs());
                                        if max_cross > 0.09 { ok = false; break; }
                                    }
                                    if al.abs() <= HALF_LENGTH && ac.abs() <= HALF_WIDTH {
                                        max_resid = max_resid.max((y - (ramp.base + al * f.y + ac * r.y)).abs());
                                        if max_resid > 0.35 { ok = false; break; }
                                    }
                                }
                                al += 10.0;
                            }
                            if !ok { continue; }
                            let near_ways = roads.near(centre, HALF_LENGTH + 110.0);
                            for &nw in &near_ways {
                                let w = &roads.ways[nw];
                                if w.tunnel { continue; }
                                let mut al = -(HALF_LENGTH + 90.0);
                                while al <= HALF_LENGTH + 90.0 {
                                    let d = roads.away(nw, ramp.world_xz(al, 0.0)) - 0.5 * w.width;
                                    let need = if al.abs() <= HALF_LENGTH { HALF_WIDTH + 5.0 } else { 7.0 };
                                    if d < need { ok = false; break; }
                                    al += 10.0;
                                }
                                if !ok { break; }
                            }
                            if !ok { continue; }
                            for b in towns.near(centre, HALF_LENGTH + 125.0) {
                                let ba = b.at.map(f64::from);
                                let (bal, bac) = ramp.local(ba[0], ba[1]);
                                let reach = f64::from(b.width.max(b.length)) * 0.5 + 3.0;
                                let in_corridor = bac.abs() < 11.0 + reach;
                                let between = bac * (-side) > -reach && bac * (-side) < dist + reach;
                                if bal.abs() < HALF_LENGTH + 92.0 + reach && (in_corridor || between) {
                                    ok = false; break;
                                }
                            }
                            if !ok { continue; }
                            let mut near = Near::default();
                            for &al in &[-75.0_f64, 0.0, 75.0] {
                                let p = ramp.world_xz(al, 0.0);
                                near.look(v3(p[0], land.height(p[0], p[1]), p[1]), land);
                                if near.solids.iter().any(|s| {
                                    let (sal, sac) = ramp.local(s.at[0], s.at[1]);
                                    let r_s = s.half[0].max(s.half[1]) + 2.5;
                                    sal.abs() < HALF_LENGTH + 92.0 + r_s && sac.abs() < 10.5 + r_s
                                }) {
                                    ok = false; break;
                                }
                            }
                            if !ok || Navigation::plan(roads, start, road_pt).is_none() { continue; }
                            if stages.iter().any(|st| sq(st.at[0] - centre[0]) + sq(st.at[1] - centre[1]) < sq(350.0)) { continue; }
                            let cov = cover_at(centre[0], centre[1]);
                            let pen = if cov == cover::TOWN { 2.0 } else { 0.0 };
                            let score = pen + max_grade * 12.0 + max_cross * 12.0 + max_resid * 15.0 + (dist - 22.0).abs() * 0.04;
                            best.push(Candidate {
                                score, at: centre, heading: h, dist, grade: max_grade, cross: max_cross,
                                resid: max_resid, way: way_idx, side,
                            });
                        }
                    }
                    along_w += 30.0;
                }
            }
            best.sort_by(|a, b| a.score.total_cmp(&b.score));
            println!("=== Region {rname}: {} candidates ===", best.len());
            for c in best.into_iter().take(4) {
                println!(
                    "  score={:.3} at=[{:.1}, {:.1}] h={:.4} dist={:.0} side={:+.0} way={}({:?} w={:.1}) grade={:.3} cross={:.3} resid={:.3}",
                    c.score, c.at[0], c.at[1], c.heading, c.dist, c.side, c.way, roads.ways[c.way].kind, roads.ways[c.way].width, c.grade, c.cross, c.resid
                );
            }
        }
    }
}
