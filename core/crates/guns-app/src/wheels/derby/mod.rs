//! The drone race: whatever is in the shed, round a friend's big property.
pub mod cast;
pub mod course;
pub mod drones;
pub mod feel;
pub mod funny;
pub mod knocks;
pub mod page;
#[cfg(test)]
mod tests;

use crate::land::Land;
use crate::wheels::karting::pace;
use crate::wheels::save::DriveSave;
use crate::wheels::strip::{AMBER, GREEN, SHOWN, lamp};
use crate::wheels::under::Solid;
use crate::wheels::{Wheels, Which, car_solid, run_into};
use cast::{DriverAnim, rc_owner_bodies, rival_bodies};
use course::{Course, Part, SITE, YARD_HALF_WIDTH};
use drones::{DroneKind, Drones, MAX_RACERS, RacerInfo, TOW_EXTRA_SPEED};
use feel::SeatFeel;
use funny::Funny;
use knocks::{Knocks, derby_bump_car, level_knock_camera, step_knock};
use page::{CarSnap, ClipPlayer, PodiumEntry, PodiumPlayer, TapeBuffer};
use guns_core::math::{atan2, cos, sin, sq, wrap_pi};
use guns_core::{DT, Device, Quat, V3, v3};
use guns_flight::car::{Car, Footing, Pedals};
use guns_render::Camera;
use guns_render::guns_life::{Body, Puff, Shape};

/// Total laps in a drone race.
pub const LAPS: usize = 3;
/// Whoever comes from the menu stands this far short of the line, m: near enough for the lights to begin.
const BEHIND_THE_LINE: f64 = 2.0;

/// Shed machines parked in the wide yard for anyone to hop into with the usual parked-car press.
pub fn shed_machines() -> [(Which, [f64; 2], f64); 5] {
    let h = SITE.heading + 0.55;
    [
        (Which::Truck, SITE.world([-22.0, -13.5]), h),
        (Which::Snowmobile, SITE.world([-13.0, -13.5]), h),
        (Which::Buggy, SITE.world([-4.0, -13.5]), h),
        (Which::Kart, SITE.world([5.0, -13.5]), h),
        (Which::Odyssey, SITE.world([14.0, -13.5]), h),
    ]
}

/// The six shed rivals, each with its own cast machine, driver, physics, and driving manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RivalKind {
    Pickup,
    Snowmobile,
    QuadBike,
    GoKart,
    Buggy,
    TinyRc,
}

impl RivalKind {
    pub const ALL: [RivalKind; 6] = [
        RivalKind::Pickup,
        RivalKind::Snowmobile,
        RivalKind::QuadBike,
        RivalKind::GoKart,
        RivalKind::Buggy,
        RivalKind::TinyRc,
    ];

    pub fn which(self) -> Which {
        match self {
            RivalKind::Pickup => Which::Truck,
            RivalKind::Snowmobile => Which::Snowmobile,
            // The quad bike rides on buggy physics and displays the dedicated quad bike model.
            RivalKind::QuadBike => Which::Buggy,
            RivalKind::GoKart => Which::Kart,
            RivalKind::Buggy => Which::Buggy,
            // The tiny radio-controlled car runs kart physics with a true-size ~0.9 m RC body.
            RivalKind::TinyRc => Which::Kart,
        }
    }

    pub fn tiny(self) -> bool {
        self == RivalKind::TinyRc
    }

    pub fn paint(self) -> [f32; 3] {
        match self {
            RivalKind::Pickup => [0.04, 0.16, 0.28],
            RivalKind::Snowmobile => [0.68, 0.06, 0.04],
            RivalKind::QuadBike => [0.10, 0.24, 0.08],
            RivalKind::GoKart => [0.04, 0.22, 0.48],
            RivalKind::Buggy => [0.06, 0.34, 0.36],
            RivalKind::TinyRc => [0.78, 0.14, 0.03],
        }
    }

    /// Preferred lateral offset in metres on a given part & curvature, giving each machine its manner.
    fn line_offset(self, base: f64, part: Part, curv: f64, distance: f64) -> f64 {
        match self {
            // Cuts corners tightly on the inside of every bend.
            RivalKind::Snowmobile => {
                if part == Part::Barn { 0.0 }
                else if curv.abs() > 0.006 { curv.signum() * 3.8 }
                else { base * 0.6 }
            }
            // Tiny RC weaves cheekily between wheels.
            RivalKind::TinyRc => {
                let weave = 2.4 * sin(distance * 0.13);
                if part == Part::Barn { (weave * 0.55).clamp(-1.6, 1.6) } else { weave }
            }
            // Wild on the ramp, sometimes takes the outer barn bypass.
            RivalKind::QuadBike => {
                if part == Part::Barn { 6.2 }
                else if part == Part::Ramp { 0.0 }
                else { base }
            }
            // Careful and tidy straight through the barn.
            RivalKind::GoKart => {
                if part == Part::Barn || part == Part::Ramp { 0.0 } else { base * 0.5 }
            }
            // Buggy slides wide across the pond and charges straight through the barn & ramp.
            RivalKind::Buggy => {
                if part == Part::Barn || part == Part::Ramp { 0.0 }
                else if part == Part::Pond { -curv.signum() * 2.8 }
                else { base }
            }
            // Heavy pickup holds a confident wide line and charges straight through the yard and barn.
            RivalKind::Pickup => {
                if part == Part::Barn || part == Part::Ramp { 0.0 } else { base }
            }
        }
    }

    /// Speed adjustment in m/s for each part of the lap so every rival shines somewhere and none dominates.
    fn part_bonus(self, part: Part) -> f64 {
        match (self, part) {
            (RivalKind::Pickup, Part::Yard | Part::Pond) => 2.0,
            (RivalKind::Pickup, Part::Trail) => -1.4,
            (RivalKind::Snowmobile, Part::Trail) => 2.4,
            (RivalKind::Snowmobile, Part::Yard) => -1.0,
            (RivalKind::TinyRc, Part::Barn | Part::Trail) => 1.8,
            (RivalKind::TinyRc, Part::Pond) => -1.2,
            (RivalKind::QuadBike, Part::Ramp) => 3.2,
            (RivalKind::QuadBike, Part::Pond) => 1.2,
            (RivalKind::QuadBike, Part::Barn) => -1.4,
            (RivalKind::GoKart, Part::Yard | Part::Barn) => 2.0,
            (RivalKind::GoKart, Part::Ramp) => -1.2,
            (RivalKind::Buggy, Part::Pond | Part::Ramp) => 2.0,
            (RivalKind::Buggy, Part::Trail) => -0.8,
            _ => 0.0,
        }
    }
}

/// One rival racer driven with real `Car` physics on the derby course.
pub struct Rival {
    pub kind: RivalKind,
    pub which: Which,
    pub car: Car,
    pub before_pos: V3,
    pub before_att: Quat,
    pub shown_pos: V3,
    pub shown_att: Quat,
    pub distance: f64,
    pub home_d: f64,
    pub home_side: f64,
    pub base_side: f64,
    pub paint: [f32; 3],
    pub moving: bool,
    pub stuck_ticks: u16,
    pub back_ticks: u16,
    pub look_yaw: f64,
    pub hat_ticks: u16,
    pub winner: bool,
    pub prev_speed: f64,
    /// Grudge against whoever last hit or bumped this rival: `(target_racer_id, ticks_left)`.
    pub grudge: Option<(usize, u32)>,
    /// Visible driving mistake timer (wide slide on pond/trail that the player can spot and exploit).
    pub mistake_ticks: u16,
    pub mistake_dir: f64,
    pub mistake_cooldown: u16,
}

impl Rival {
    pub fn new(course: &Course, index: usize) -> Self {
        let kind = RivalKind::ALL[index % RivalKind::ALL.len()];
        let which = kind.which();
        let home_d = [6.5, 6.5, 13.0, 13.0, 19.5, 19.5][index % 6];
        let home_side = [-2.6, 2.6, -2.6, 2.6, -2.6, 2.6][index % 6];
        let base_side = [-2.0, 2.0, -1.4, 1.6, -0.7, 0.0][index % 6];
        let (at, h) = course.lane(home_d, home_side);
        let car = Car::new(which.make(), at, h, course.bed_y_at(course.grid_s + home_d) + 0.06);
        let (pos, att) = (car.pos, car.att);
        Self {
            kind,
            which,
            car,
            before_pos: pos,
            before_att: att,
            shown_pos: pos,
            shown_att: att,
            distance: home_d,
            home_d,
            home_side,
            base_side,
            paint: kind.paint(),
            moving: false,
            stuck_ticks: 0,
            back_ticks: 0,
            look_yaw: 0.0,
            hat_ticks: 0,
            winner: false,
            prev_speed: 0.0,
            grudge: None,
            mistake_ticks: 0,
            mistake_dir: 1.0,
            mistake_cooldown: (180 + index as u16 * 130),
        }
    }

    pub fn solid(&self) -> Solid {
        let mut s = car_solid(&self.car);
        if self.kind.tiny() {
            s.half = s.half.map(|v| v * 0.25);
            s.top = self.car.floor().y + 0.35;
        }
        Solid { vel: self.car.vel, ..s }
    }

    /// Whether `self` and another car with `other_which` should physically collide (Tiny RC fits under Pickup!).
    pub fn collides_with(&self, other_which: Which, other_tiny: bool) -> bool {
        if self.kind.tiny() && other_which == Which::Truck {
            return false;
        }
        if other_tiny && self.which == Which::Truck {
            return false;
        }
        true
    }

    /// Step one physics tick (1/120 s) on the derby course with real `Car::step_on` physics.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        course: &Course,
        racing: bool,
        staging: bool,
        ref_dist: Option<f64>,
        snow: f64,
        wobble: f64,
        final_lap: bool,
        grudge_pos: Option<V3>,
        mistake_roll: u32,
        land: &dyn Land,
        others: &[Solid],
    ) {
        self.before_pos = self.car.pos;
        self.before_att = self.car.att;

        let (s, off) = course.circuit.nearest([self.car.pos.x, self.car.pos.z], Some(course.grid_s + self.distance));
        let part = course.part_at(s);
        let curv = course.circuit.curvature(s);
        let speed = self.car.speed();

        // Occasional visible driving mistakes on slippery corners so players spot an opening and pass!
        if racing {
            if self.mistake_ticks > 0 {
                self.mistake_ticks -= 1;
            } else if self.mistake_cooldown > 0 {
                self.mistake_cooldown -= 1;
            } else if matches!(part, Part::Pond | Part::Trail) && curv.abs() > 0.006 && speed > 8.5 && mistake_roll.is_multiple_of(13) {
                self.mistake_ticks = 185; // ~1.5 s visible wide drift
                self.mistake_dir = -curv.signum(); // washes wide to the outside of the bend
                self.mistake_cooldown = 120 * 9; // at least 9 s before next mistake
            }
        }

        let pedals = if staging {
            // Roll up smoothly to the starting grid slot and hold for green.
            let (goal, gh) = course.lane(self.home_d, self.home_side);
            let dx = goal[0] - self.car.pos.x;
            let dz = goal[1] - self.car.pos.z;
            let dist = (dx * dx + dz * dz).sqrt();
            if dist < 0.7 && speed.abs() < 0.5 {
                let err = wrap_pi(gh - self.car.att.forward().heading());
                Pedals { steer: (err * 1.5).clamp(-0.5, 0.5), brake: 0.9, ..Default::default() }
            } else {
                let aim = atan2(dx, dz);
                let err = wrap_pi(aim - self.car.att.forward().heading());
                let want = (dist * 0.9).clamp(0.4, 8.0);
                Pedals {
                    steer: (err * 2.0).clamp(-1.0, 1.0),
                    go: ((want - speed) * 0.45).clamp(-0.7, 0.7),
                    ..Default::default()
                }
            }
        } else if racing {
            self.moving = true;
            // Target lateral offset based on rival's manner + visible mistakes + grudge blocking.
            let mut want_side = self.kind.line_offset(self.base_side, part, curv, self.distance);
            if self.mistake_ticks > 0 {
                // Visibly runs wide toward the outer snowbank!
                want_side = self.mistake_dir * (course.half_width_at(s) - 1.6);
            } else if let Some(gp) = grudge_pos && (gp - self.car.pos).flat().length_sq() < sq(12.0) && part != Part::Barn {
                let (_, g_off) = course.circuit.nearest([gp.x, gp.z], Some(s));
                want_side = (want_side * 0.55 + g_off * 0.45).clamp(-6.2, 6.2);
            }
            let look = (7.5 + 0.48 * speed.max(0.0)).min(22.0);
            let (target, _) = course.circuit.offset_at(s + look, want_side);
            let aim = atan2(target[0] - self.car.pos.x, target[1] - self.car.pos.z);
            let err = wrap_pi(aim - self.car.att.forward().heading());

            // Base speed + per-part strengths + faster final lap.
            let mut fast = 13.5 + self.kind.part_bonus(part) * 0.9;
            if final_lap {
                fast *= 1.08;
            }
            if self.mistake_ticks > 0 {
                fast *= 0.78;
            }
            // Slow naturally for sharp upcoming bends unless wild on the ramp.
            let ahead_curv = course.circuit.curvature(s + 16.0).abs().max(curv.abs());
            if ahead_curv > 0.012 {
                let corner_speed = (6.8 / ahead_curv).sqrt().clamp(10.5, 16.5);
                fast = fast.min(corner_speed);
            }
            if part == Part::Barn && self.kind != RivalKind::QuadBike {
                // Keep tidy speed entering the 5.5 m barn doorway.
                fast = fast.min(13.5);
            }
            if let Some(leader) = ref_dist {
                // Keep rivals right in the mix around the player so lead changes happen on every lap!
                fast += 6.0 * pace((leader - self.distance) * 1.8);
            }
            fast = fast.clamp(8.5, self.which.make().top_speed.min(if final_lap { 20.5 } else { 19.2 }));

            // Fast stuck recovery so no rival ever stays pinned for longer than ~1.5 s.
            if self.car.vel.flat().length() < 1.3 {
                self.stuck_ticks = self.stuck_ticks.saturating_add(1);
                if self.stuck_ticks > 130 {
                    // Gently set back onto the track centreline moving forward.
                    let (at, h) = course.circuit.at(s + 5.0);
                    self.car = Car::new(self.which.make(), at, h, course.bed_y_at(s + 5.0) + 0.08);
                    self.car.vel = self.car.att.forward() * 8.5;
                    self.stuck_ticks = 0;
                    self.back_ticks = 0;
                } else if self.stuck_ticks > 40 && self.back_ticks == 0 {
                    self.back_ticks = 36;
                }
            } else {
                self.stuck_ticks = 0;
            }
            if self.back_ticks > 0 {
                self.back_ticks -= 1;
                Pedals {
                    steer: (-err.signum()).clamp(-1.0, 1.0),
                    go: -0.65,
                    reverse: true,
                    ..Default::default()
                }
            } else {
                let go = ((fast - speed) * 0.42).clamp(-0.6, 1.0);
                let slide_wobble = if self.mistake_ticks > 0 {
                    0.35 * sin(f64::from(self.mistake_ticks) * 0.14)
                } else {
                    0.0
                };
                Pedals {
                    steer: (err * 2.1 + wobble + slide_wobble).clamp(-1.0, 1.0),
                    go: go.max(0.0),
                    brake: (-go).max(0.0),
                    handbrake: self.mistake_ticks > 125,
                    ..Default::default()
                }
            }
        } else {
            // Race ended: roll calmly back to the home grid spot and stop.
            let rem = course.circuit.wrap(self.home_d - self.distance);
            if rem < 1.2 || (course.circuit.delta(self.home_d - self.distance).abs() < 1.5 && speed.abs() < 1.2) {
                self.moving = false;
                self.distance = self.home_d;
                self.car.vel = V3::ZERO;
                self.car.spin = V3::ZERO;
                return;
            }
            let (target, _) = course.circuit.offset_at(s + 9.0, self.home_side);
            let aim = atan2(target[0] - self.car.pos.x, target[1] - self.car.pos.z);
            let err = wrap_pi(aim - self.car.att.forward().heading());
            let want = (rem * 0.6).clamp(1.5, 10.0);
            let go = ((want - speed) * 0.45).clamp(-0.6, 0.8);
            Pedals {
                steer: (err * 2.0).clamp(-1.0, 1.0),
                go: go.max(0.0),
                brake: (-go).max(0.0),
                ..Default::default()
            }
        };

        let ground_y = if off.abs() <= course.half_width_at(s) {
            course.bed_y_at(s)
        } else {
            land.height(self.car.pos.x, self.car.pos.z)
        };
        let base_foot = Footing { height: ground_y, normal: V3::UP, grip: 0.78, soft: 0.025, rough: 0.01 };
        let which = self.which;
        let flat_speed = self.car.vel.flat().length();
        self.car.step_on(&pedals, &|x, z| {
            let patch = course.patch_hint(x, z, Some(s), land, snow, (base_foot, 1.0));
            if which == Which::Snowmobile {
                guns_flight::car::sled::surface(patch, snow, flat_speed)
            } else {
                patch
            }
        });
        course.contain(&mut self.car);
        for solid in &course.solids {
            run_into(&mut self.car, solid);
        }
        for solid in others {
            run_into(&mut self.car, solid);
        }

        // Update lap progress along the circuit.
        let (ns, _) = course.circuit.nearest([self.car.pos.x, self.car.pos.z], Some(s));
        let step = course.circuit.delta(ns - s);
        if step.abs() < 6.0 {
            self.distance += step;
        }
        // Keep a stray rival from getting lost outside the yard.
        if off.abs() > course.half_width_at(s) + 12.0 {
            let (at, h) = course.circuit.at(s);
            self.car = Car::new(self.which.make(), at, h, course.bed_y_at(s) + 0.08);
        }
    }

    pub fn follow(&mut self, blend: f64) {
        self.shown_pos = self.before_pos.lerp(self.car.pos, blend);
        self.shown_att = self.before_att.nlerp(self.car.att, blend);
    }

    /// Put this rival cleanly onto its starting grid slot.
    pub fn reset_grid(&mut self, course: &Course, _land: &dyn Land) {
        let (at, h) = course.lane(self.home_d, self.home_side);
        self.car = Car::new(self.which.make(), at, h, course.bed_y_at(course.grid_s + self.home_d) + 0.06);
        self.before_pos = self.car.pos;
        self.before_att = self.car.att;
        self.shown_pos = self.car.pos;
        self.shown_att = self.car.att;
        self.distance = self.home_d;
        self.moving = false;
        self.stuck_ticks = 0;
        self.back_ticks = 0;
        self.look_yaw = 0.0;
        self.hat_ticks = 0;
        self.winner = false;
        self.prev_speed = 0.0;
        self.grudge = None;
        self.mistake_ticks = 0;
        self.mistake_cooldown = 240;
    }

    pub fn set_grudge(&mut self, attacker: usize) {
        self.grudge = Some((attacker, 120 * 25)); // 25 s grudge!
    }

    pub fn driver_anim(&self) -> DriverAnim {
        let accel = ((self.car.speed() - self.prev_speed) / DT).clamp(-8.0, 8.0);
        DriverAnim {
            look_yaw: self.look_yaw,
            hold_hat: self.hat_ticks > 0,
            winner: self.winner,
            fore_lean: (-accel * 0.04).clamp(-0.35, 0.35),
        }
    }
}

/// Active race progress for one human seat.
#[derive(Clone, Copy, Debug)]
pub struct Race {
    pub ticks: u32,
    pub distance: f64,
    pub still: u32,
    pub wrong_way: u16,
    pub which: Which,
    pub place: usize,
    /// `(elapsed_ticks, is_new_best)` once 3 laps are completed.
    pub result: Option<(u32, bool)>,
}

/// Active drone race state in Alaska Free Drive.
pub struct Derby {
    pub course: Course,
    pub rivals: Vec<Rival>,
    pub drones: Drones,
    pub knocks: Knocks,
    pub feel: [SeatFeel; 2],
    pub funny: Funny,
    pub tape: TapeBuffer,
    pub clip: Option<ClipPlayer>,
    pub pending_podium: Option<PodiumPlayer>,
    pub podium: Option<PodiumPlayer>,
    pub race: [Option<Race>; 2],
    pub finished: [bool; 2],
    pub armed: bool,
    pub best: Option<(u8, u32)>,
    pub cues: [bool; 2],
    pub pop_cue: bool,
    pub race_count: u32,
    pub fire_queued: [bool; 2],
    pub trick_queued: [bool; 2],
    pub remote_click_queued: [bool; 2],
    pub last_racers: [RacerInfo; MAX_RACERS],
}

impl Derby {
    pub fn lay(land: &dyn Land) -> Self {
        let course = Course::lay(SITE, land);
        let rivals = (0..6).map(|i| Rival::new(&course, i)).collect();
        let mut drones = Drones::lay(&course, 1);
        for p in &mut drones.pickups {
            p.pos.y = land.height(p.pos.x, p.pos.z) + drones::HOVER_HEIGHT;
        }
        let funny = Funny::lay(&course, land);
        Self {
            course,
            rivals,
            drones,
            knocks: Knocks::default(),
            feel: [SeatFeel::default(); 2],
            funny,
            tape: TapeBuffer::default(),
            clip: None,
            pending_podium: None,
            podium: None,
            race: [None, None],
            finished: [false; 2],
            armed: true,
            best: None,
            cues: [false; 2],
            pop_cue: false,
            race_count: 0,
            fire_queued: [false; 2],
            trick_queued: [false; 2],
            remote_click_queued: [false; 2],
            last_racers: [RacerInfo::default(); MAX_RACERS],
        }
    }

    pub fn clip_active(&self) -> bool {
        self.clip.is_some()
    }

    pub fn podium_active(&self) -> bool {
        self.podium.is_some()
    }

    pub fn ending_active(&self) -> bool {
        self.clip.is_some() || self.podium.is_some()
    }

    /// Skip the current post-finish stage on any button press:
    /// highlight clip -> 4 s hay-bale podium -> Free Drive at the exact same spot.
    pub fn advance_ending(&mut self) {
        if self.clip.take().is_some() {
            if let Some(podium) = self.pending_podium.take() {
                self.podium = Some(podium);
            } else {
                self.race = [None, None];
                self.finished = [false; 2];
            }
        } else if self.podium.take().is_some() {
            self.race = [None, None];
            self.finished = [false; 2];
        }
    }

    pub fn dismiss_clip(&mut self) {
        self.advance_ending();
    }

    pub fn knock_camera_behind(&self, seat: usize) -> bool {
        seat < 2 && (self.knocks.states[seat].active || self.knocks.states[seat].camera_behind > 0)
    }

    pub fn carrying(&self, seat: usize) -> bool {
        self.active() && self.drones.carried.get(seat).is_some_and(Option::is_some)
    }

    pub fn carried_kind(&self, seat: usize) -> Option<DroneKind> {
        self.drones.carried.get(seat)?.map(|c| c.kind)
    }

    pub fn carried_shown_kind(&self, seat: usize) -> Option<DroneKind> {
        self.drones.carried.get(seat)?.map(drones::Carried::shown_kind)
    }

    pub fn queue_fire(&mut self, seat: usize) {
        if seat < 2 {
            self.fire_queued[seat] = true;
        }
    }

    pub fn queue_trick(&mut self, seat: usize) {
        if seat < 2 {
            self.trick_queued[seat] = true;
        }
    }

    pub fn queue_remote_click(&mut self, seat: usize) {
        if seat < 2 {
            self.remote_click_queued[seat] = true;
        }
    }

    /// True while any active human or rival has entered the final lap (Lap 3).
    pub fn final_lap(&self) -> bool {
        if !self.active() {
            return false;
        }
        let lap3_start = (LAPS - 1) as f64 * self.course.circuit.length;
        self.race.iter().flatten().any(|r| r.result.is_none() && r.distance >= lap3_start)
            || self.rivals.iter().any(|rv| rv.distance >= lap3_start)
    }

    pub fn feel_puffs(&self, seat: usize, car: &Car, time: f64, out: &mut Vec<Puff>) {
        if self.active() && seat < 2 {
            self.feel[seat].puffs(car, time, out);
        }
    }

    pub fn active(&self) -> bool {
        self.race.iter().any(Option::is_some)
    }

    pub fn patch(&self, x: f64, z: f64, land: &dyn Land, snow: f64, patch: (Footing, f64)) -> (Footing, f64) {
        self.course.patch(x, z, land, snow, patch)
    }

    pub fn contain(&self, car: &mut Car) {
        self.course.contain(car);
    }

    pub fn nearby(&self, pos: V3, walker: bool) -> impl Iterator<Item = Solid> + '_ {
        self.course
            .solids
            .iter()
            .copied()
            .chain(
                self.rivals
                    .iter()
                    .filter(move |r| walker && !r.kind.tiny())
                    .map(Rival::solid),
            )
            .filter(move |s| sq(s.at[0] - pos.x) + sq(s.at[1] - pos.z) < sq(45.0))
    }

    pub fn splash(&self, car: &Car, time: f64, snowy: bool, out: &mut Vec<Puff>) {
        self.course.mud_splash(car, time, snowy, out);
    }

    pub fn ambient_puffs(&self, eye: V3, time: f64, out: &mut Vec<Puff>) {
        self.course.ambient_puffs(eye, time, out);
        self.funny.draw_puffs(eye, out);
    }

    /// World position of any racer currently flying through the air (knock or big-ramp jump)
    /// or recently crashed, so the crowd cheers and ALL phone-holders turn to film them.
    pub fn flying_focus(&self) -> Option<V3> {
        for (id, st) in self.knocks.states.iter().enumerate() {
            if st.active && self.last_racers[id].active {
                return Some(self.last_racers[id].pos);
            }
        }
        for seat in 0..2 {
            if self.knocks.ramp_jumps[seat].airborne() && self.last_racers[seat].active {
                return Some(self.last_racers[seat].pos);
            }
        }
        for rv in &self.rivals {
            if rv.car.wheels.iter().all(|w| w.load <= 0.0) && rv.car.vel.length() > 8.0 {
                return Some(rv.car.pos);
            }
        }
        self.funny.crash_focus.map(|(at, _)| at)
    }

    pub fn follow(&mut self, blend: f64) {
        for r in &mut self.rivals {
            r.follow(blend);
        }
    }

    /// Record a finish `(place, elapsed_ticks)`. Returns true if either best place or best time improved.
    pub fn record(&mut self, place: usize, elapsed: u32) -> bool {
        let p = (place.clamp(1, 8)) as u8;
        match self.best {
            None => {
                self.best = Some((p, elapsed));
                true
            }
            Some((best_p, best_t)) => {
                let np = best_p.min(p);
                let nt = best_t.min(elapsed);
                let better = np < best_p || nt < best_t;
                self.best = Some((np, nt));
                better
            }
        }
    }

    /// End any active race cleanly (e.g. player drove away or paused out).
    pub fn cancel(&mut self) {
        self.race = [None, None];
        self.finished = [false; 2];
        self.armed = true;
        self.fire_queued = [false; 2];
        self.trick_queued = [false; 2];
        self.remote_click_queued = [false; 2];
        self.drones.reset(u64::from(self.race_count) + 1);
        self.knocks.reset();
        self.feel = [SeatFeel::default(); 2];
        self.funny.reset();
        self.tape.reset();
        self.clip = None;
        self.pending_podium = None;
        self.podium = None;
    }
}

fn roof_height(which: Which, car: &Car, tiny: bool) -> f64 {
    let h = match which {
        Which::Truck => 1.95,
        Which::Buggy | Which::Flux => 1.85,
        Which::Kart => if tiny { 0.40 } else { 1.15 },
        Which::Snowmobile => 1.25,
        Which::Odyssey => 0.45,
        _ => 1.65,
    };
    car.floor().y + h
}

/// Apply Tow drone forward pull and gentle track-centering boost to a car.
fn apply_tow(car: &mut Car, pull_dir: V3) {
    let max_tow_speed = car.make.top_speed.min(22.0) + TOW_EXTRA_SPEED;
    let cur = car.vel.dot(pull_dir);
    if cur < max_tow_speed {
        let accel = ((max_tow_speed - cur) * 2.8).min(14.0);
        car.vel += pull_dir * (accel * DT);
    }
    // Steer gently toward the track line.
    let err = wrap_pi(atan2(pull_dir.x, pull_dir.z) - car.att.forward().heading());
    car.spin.y += (err * 2.2 - car.spin.y * 0.4) * DT;
}

/// Everything drawn for the drone race: course scenery, cast rivals with drivers, barn-roof
/// RC operator, drones, and flying crash debris.
pub fn scene(derby: &Derby, eye: V3, _land: &dyn Land, snowy: bool, lamps: f32) -> Vec<Body> {
    let mut out = Vec::new();
    if sq(eye.x - derby.course.center[0]) + sq(eye.z - derby.course.center[1]) > sq(850.0) {
        return out;
    }
    let flying_at = derby.flying_focus();
    derby.course.draw_static(eye, snowy, lamps, derby.drones.clock, flying_at, &mut out);
    let max_dist = derby
        .race
        .iter()
        .flatten()
        .map(|r| r.distance)
        .chain(derby.rivals.iter().map(|rv| rv.distance))
        .fold(0.0_f64, f64::max);
    let max_lap = ((max_dist / derby.course.circuit.length).max(0.0) as usize).min(LAPS - 1);
    derby.course.draw_lap_ruts(eye, snowy, max_lap, &mut out);

    // Old man in dressing gown standing on the barn roof, turning to watch the tiny RC car!
    let (rc_pos, rc_won) = derby
        .rivals
        .iter()
        .find(|r| r.kind == RivalKind::TinyRc)
        .map_or((v3(derby.course.center[0], derby.course.base_y, derby.course.center[1]), false), |r| {
            (r.car.pos, r.winner)
        });
    if sq(eye.x - derby.course.barn_at[0]) + sq(eye.z - derby.course.barn_at[1]) < sq(450.0) {
        out.extend(rc_owner_bodies(
            derby.course.barn_at,
            derby.course.barn_y,
            derby.course.barn_heading,
            rc_pos,
            rc_won,
        ));
    }

    // Starting light tree beside the start/finish line, using pre-baked ground position.
    let at = derby.course.tree_at;
    let th = derby.course.tree_heading;
    out.push(Body {
        shape: Shape::DragTree,
        at,
        turn: Quat::from_heading_pitch_bank(th, 0.0, 0.0),
        scale: 1.0,
        tint: [1.0; 3],
        pose: [0.0; 4],
        vel: V3::ZERO,
    });
    for side in [-0.42_f64, 0.42] {
        for (row, y) in [3.72, 3.44, 2.98, 2.54, 2.10, 1.66, 1.24].into_iter().enumerate() {
            let p = at
                + V3::UP * y
                + V3::from_heading(th, 0.0) * (-0.15)
                + v3(cos(th), 0.0, -sin(th)) * side;
            let lit = derby.race.iter().flatten().any(|r| lamp(r.ticks, row, false, r.ticks < GREEN));
            let tint = if !lit {
                [0.012; 3]
            } else if row == 5 {
                [0.06, 1.0, 0.14]
            } else {
                [1.0, 0.48, 0.02]
            };
            out.push(Body {
                shape: Shape::TreeBulb,
                at: p,
                turn: Quat::from_heading_pitch_bank(th, 0.0, 0.0),
                scale: 1.0,
                tint,
                pose: [0.0; 4],
                vel: V3::ZERO,
            });
        }
    }

    // During the post-finish highlight clip or hay-bale podium, draw those staged cast bodies cleanly.
    if let Some(clip) = &derby.clip {
        out.extend(clip.bodies(eye, lamps));
        return out;
    }
    if let Some(podium) = &derby.podium {
        out.extend(podium.bodies(&derby.course, eye, lamps));
        return out;
    }

    // All active rival vehicles with their own cast models, moving wheels/bars, and animated drivers.
    for rival in &derby.rivals {
        out.extend(rival_bodies(rival.kind, &rival.car, rival.driver_anim(), lamps, eye));
    }
    // Hovering pickup rows, roof-mounted drones, active flying drones, tow lines, and pops.
    derby.drones.draw(&derby.last_racers, eye, snowy, &mut out);
    // Flying debris knocked loose during the race and stubborn track geese.
    derby.knocks.draw_debris(eye, &mut out);
    derby.funny.draw_bodies(eye, snowy, derby.drones.clock, &mut out);
    out
}

impl Wheels {
    /// Free Drive from a little way behind the line of the race, in whatever was driven last. The lights begin at
    /// once, as they do for anybody who stops at it.
    pub fn derby_drive(land: &dyn Land, saved: Option<&DriveSave>, paired: bool) -> Wheels {
        let (at, heading) = course::Course::lay(course::SITE, land).lane(-BEHIND_THE_LINE, 0.0);
        let mut save = saved.cloned().unwrap_or_default();
        (save.has_saved, save.pacific, save.level, save.at, save.heading) = (true, false, None, at, heading);
        let mut w = Wheels::free_drive(land, Some(&save));
        // A saved drive goes on from the nearest road, and this is a field.
        w.stand(at, heading, land);
        if let Some(world) = &mut w.world {
            world.save_dirty = true;
            world.joined |= paired;
        }
        if paired { w.add_second_player(land); }
        w
    }

    pub fn derby_line(&self) -> Option<[f64; 2]> {
        Some(self.derby.as_ref()?.course.lane(0.0, 0.0).0)
    }

    pub fn derby_distance(&self) -> Option<f64> {
        Some(self.derby.as_ref()?.race[0].as_ref()?.distance)
    }

    pub fn derby_result(&self) -> Option<(usize, f64, bool)> {
        let r = self.derby.as_ref()?.race[0].as_ref()?;
        let (ticks, best) = r.result?;
        Some((r.place, f64::from(ticks) * DT, best))
    }

    pub(crate) fn derby_cues(&mut self) -> [bool; 2] {
        self.derby.as_mut().map_or([false; 2], |d| std::mem::take(&mut d.cues))
    }

    /// Proximity-weighted quadcopter whirr `[0..1]` for nearby hovering/flying derby drones.
    pub(crate) fn derby_whirr(&self) -> f32 {
        let Some(d) = &self.derby else { return 0.0 };
        let mut ears = vec![self.car.pos];
        if let Some(c) = self.companion() {
            ears.push(c.car.pos);
        }
        let mult = if d.final_lap() { 1.18 } else { 1.0 };
        (d.drones.whirr_for(&ears) * mult).clamp(0.0, 0.95)
    }

    /// Last lap is louder than the first (`1.16×` motor loudness while racing Lap 3).
    pub(crate) fn derby_loudness(&self) -> f32 {
        if self.derby.as_ref().is_some_and(|d| d.final_lap()) { 1.16 } else { 1.0 }
    }

    /// Crowd cheer ambience when someone flies, finishes (longest cheer for last place!), or pushes Lap 3.
    pub(crate) fn derby_crowd_cheer(&self) -> f32 {
        let Some(d) = &self.derby else { return 0.0 };
        if d.funny.last_cheer_ticks > 0 {
            return 0.95;
        }
        if !d.active() && !d.ending_active() {
            return 0.0;
        }
        if d.podium.is_some() {
            return 0.86;
        }
        if d.clip.is_some() || d.race.iter().flatten().any(|r| r.result.is_some()) {
            return 0.78;
        }
        if d.flying_focus().is_some() {
            return 0.58;
        }
        if d.final_lap() {
            return 0.32;
        }
        0.0
    }

    /// Returns a thump strength (`> 0.0`) on the tick a derby knock or umbrella pop happens.
    pub(crate) fn derby_thump(&mut self) -> f32 {
        let Some(d) = &mut self.derby else { return 0.0 };
        let pop = std::mem::take(&mut d.pop_cue);
        let hit0 = self.knock.1 < 0.025 && self.knock.0 > 1.2 && d.active();
        let hit1 = self.world.as_ref().and_then(|w| w.companion.as_ref()).is_some_and(|c| c.knock.1 < 0.025 && c.knock.0 > 1.2) && d.active();
        if hit0 || hit1 {
            (self.knock.0.max(1.5) / 3.2).clamp(0.35, 1.5) as f32
        } else if pop {
            0.45
        } else {
            0.0
        }
    }

    pub fn derby_jump_result(&self, seat: usize) -> Option<u32> {
        self.derby.as_ref()?.knocks.ramp_jumps.get(seat)?.result.map(|(m, _)| m)
    }

    pub(super) fn derby_knock_camera(&self, seat: usize, land: &dyn Land) -> Option<Camera> {
        let d = self.derby.as_ref()?;
        if !d.knock_camera_behind(seat) {
            return None;
        }
        let car = if seat == 0 { &self.car } else { &self.companion()?.car };
        Some(level_knock_camera(car, &d.knocks.states[seat], &|x, z| land.height(x, z)))
    }

    pub(super) fn derby_end_camera(&self) -> Option<Camera> {
        let d = self.derby.as_ref()?;
        if let Some(clip) = &d.clip {
            return Some(clip.camera(d.course.base_y));
        }
        if let Some(podium) = &d.podium {
            return Some(podium.camera(&d.course));
        }
        None
    }

    pub(super) fn derby_overlay(
        &self,
        seat: usize,
        o: &mut guns_render::overlay::Overlay,
        band: [f32; 4],
        k: f32,
    ) -> bool {
        let Some(d) = &self.derby else { return false };
        let car_pos = if seat == 0 {
            self.car.pos
        } else {
            self.companion().map_or(self.car.pos, |c| c.car.pos)
        };
        page::draw_pane(o, d, seat, band, k, car_pos, self.sky.snowy(), self.time)
    }

    /// Gentle steering assistance on straights/curves when Easy is on so a child holding
    /// the pedal and steering a bit stays competitive and finishes ~3rd.
    pub(super) fn derby_steady(&self, seat: usize) -> f64 {
        let Some(d) = &self.derby else { return 0.0 };
        let Some(r) = &d.race[seat] else { return 0.0 };
        if r.result.is_some() || r.ticks < GREEN {
            return 0.0;
        }
        let car = if seat == 0 {
            &self.car
        } else if let Some(c) = self.companion() {
            &c.car
        } else {
            return 0.0;
        };
        let (s, off) = d.course.circuit.nearest([car.pos.x, car.pos.z], Some(d.course.grid_s + r.distance));
        let part = d.course.part_at(s);
        let look = if part == Part::Barn { 8.0 } else { (10.0 + 0.45 * car.speed().max(0.0)).min(22.0) };
        let (ahead, _) = d.course.circuit.at(s + look);
        let aim = atan2(ahead[0] - car.pos.x, ahead[1] - car.pos.z);
        let err = wrap_pi(aim - car.att.forward().heading());
        let edge_pull = if part == Part::Barn && off.abs() > 1.8 && off.abs() < 4.5 {
            -off.signum() * 0.24
        } else if off.abs() > course::HALF_WIDTH - 2.5 {
            -off.signum() * 0.14
        } else {
            0.0
        };
        (1.45 * err + edge_pull).clamp(-0.62, 0.62)
    }

    /// Mild two-player rubber-banding in split screen, matching karts.
    pub(super) fn derby_help(&self) -> [f64; 2] {
        let Some(d) = &self.derby else { return [0.0; 2] };
        let [Some(a), Some(b)] = &d.race else { return [0.0; 2] };
        if a.result.is_some() || b.result.is_some() {
            return [0.0; 2];
        }
        let gap = pace(b.distance - a.distance);
        [gap, -gap]
    }

    pub(super) fn derby_step(&mut self, land: &dyn Land) {
        // Post-finish sequence: 5 s handheld crash clip -> 4 s hay-bale podium -> Free Drive at the same spot.
        if let Some(d) = self.derby.as_mut() {
            if let Some(clip) = &mut d.clip {
                if !clip.step() {
                    d.clip = None;
                    if let Some(podium) = d.pending_podium.take() {
                        d.podium = Some(podium);
                    } else {
                        d.race = [None, None];
                        d.finished = [false; 2];
                    }
                }
                return;
            }
            if let Some(podium) = &mut d.podium {
                if !podium.step() {
                    d.podium = None;
                    d.race = [None, None];
                    d.finished = [false; 2];
                }
                return;
            }
        }

        let Some(d) = &self.derby else { return };
        let guest = self.companion();
        let center = d.course.center;
        if !d.active()
            && d.rivals.iter().all(|r| !r.moving)
            && [Some(&self.car), guest.map(|c| &c.car)]
                .into_iter()
                .flatten()
                .all(|car| sq(car.pos.x - center[0]) + sq(car.pos.z - center[1]) > sq(260.0))
        {
            return;
        }

        let drivers = [
            self.can_guide_car().then_some((&self.car, self.which)),
            guest
                .filter(|c| c.person().is_none() && self.jet_for(1).is_none())
                .map(|c| (&c.car, c.which)),
        ];
        let n = 1 + usize::from(guest.is_some());
        let states: [_; 2] = std::array::from_fn(|seat| {
            drivers[seat].map(|(car, which)| {
                let hint = d.race[seat].map(|r| d.course.grid_s + r.distance);
                let (s, off) = d.course.circuit.nearest([car.pos.x, car.pos.z], hint);
                let dist_line = d.course.from_line(s);
                let face = car.att.forward().dot(V3::from_heading(d.course.circuit.at(s).1, 0.0));
                let hw = d.course.half_width_at(s);
                (which, dist_line, off.abs(), hw, face, car.vel.length())
            })
        });

        let snow = if self.sky.snowy() { 1.0 } else { 0.0 };
        let d = self.derby.as_mut().unwrap();
        let wanted = if n == 1 { 6 } else { 4 };
        if d.rivals.len() != wanted {
            d.cancel();
            d.rivals = (0..wanted).map(|i| Rival::new(&d.course, i)).collect();
        }

        // Stop or roll slowly (< 3.5 m/s) over/at the line to start the race.
        let ready = states[..n].iter().all(|st| {
            st.is_some_and(|(_, dist_line, off, _, face, speed)| {
                (-8.0..=2.5).contains(&dist_line)
                    && off < YARD_HALF_WIDTH - 1.5
                    && face > 0.85
                    && speed < 3.5
            })
        });
        if !ready {
            d.armed = true;
        }

        let mut save_dirty = false;
        if d.armed && !d.active() && ready {
            d.armed = false;
            d.finished = [false; 2];
            d.race_count = d.race_count.wrapping_add(1);
            d.drones.reset(u64::from(d.race_count) * 1009 + 7);
            d.knocks.reset();
            d.feel = [SeatFeel::default(); 2];
            d.funny.reset();
            d.tape.reset();
            d.clip = None;
            d.pending_podium = None;
            d.podium = None;
            d.fire_queued = [false; 2];
            d.trick_queued = [false; 2];
            d.remote_click_queued = [false; 2];
            for r in &mut d.rivals {
                if !r.moving {
                    r.reset_grid(&d.course, land);
                }
            }
            d.race = states.map(|st| {
                st.map(|(which, dist_line, ..)| Race {
                    ticks: 0,
                    distance: dist_line,
                    still: 0,
                    wrong_way: 0,
                    which,
                    place: n + d.rivals.len(),
                    result: None,
                })
            });
            d.cues[0] = true;
        } else if d.active() {
            let len = d.course.circuit.length;
            let total = LAPS as f64 * len;
            for (seat, (slot, st)) in d.race.iter_mut().zip(states).enumerate() {
                let Some(r) = slot else { continue };
                r.ticks = r.ticks.saturating_add(1);
                d.cues[0] |= matches!(r.ticks, AMBER | 126 | 186);
                d.cues[1] |= r.ticks == GREEN;
                if let Some((elapsed, _)) = r.result {
                    if r.ticks >= GREEN + elapsed + SHOWN {
                        *slot = None;
                    }
                    continue;
                }
                let Some((which, dist_line, off, hw, face, speed)) = st else {
                    *slot = None;
                    continue;
                };
                let step = d.course.circuit.delta(dist_line - r.distance);
                if step.abs() < 28.0 {
                    r.distance += step;
                }
                if speed < 0.25 && r.ticks >= GREEN {
                    r.still = r.still.saturating_add(1);
                } else {
                    r.still = 0;
                }
                if face < -0.50 && speed > 3.0 && r.ticks >= GREEN {
                    r.wrong_way = r.wrong_way.saturating_add(1);
                } else {
                    r.wrong_way = r.wrong_way.saturating_sub(2);
                }
                // Turning off the track, switching car, driving 5 s straight backward, or idling 15 s ends the race.
                // Never cancel on a spin-out, brief bounce, knock, or jump trick!
                let knocked = d.knocks.states[seat].active
                    || d.knocks.states[seat].camera_behind > 0
                    || d.feel[seat].trick_phase.is_some();
                if r.which != which
                    || (!knocked && (off > hw + 18.0 || r.wrong_way >= 600 || r.still >= 1800 || r.distance < -16.0))
                {
                    *slot = None;
                }
            }

            let distances = d.race.each_ref().map(|slot| slot.as_ref().map(|r| r.distance));
            for seat in 0..2 {
                let Some(dist) = d.race[seat].as_ref().filter(|r| r.result.is_none()).map(|r| r.distance) else { continue };
                let other = 1 - seat;
                let ahead = d.finished[other] || distances[other].is_some_and(|od| od > dist);
                let place = 1 + usize::from(ahead) + d.rivals.iter().filter(|v| v.distance > dist).count();
                let ticks = d.race[seat].as_ref().unwrap().ticks;
                if let Some(r) = d.race[seat].as_mut() {
                    r.place = place;
                }
                if dist >= total && ticks >= GREEN {
                    let elapsed = ticks - GREEN;
                    let best = d.record(place, elapsed);
                    if best {
                        save_dirty = true;
                    }
                    if let Some(r) = d.race[seat].as_mut() {
                        r.result = Some((elapsed, best));
                    }
                    d.finished[seat] = true;
                }
            }
            // Once all active human racers have finished, launch the 5 s handheld phone clip
            // followed by the 4 s hay-bale podium (then straight back to Free Drive at the same place!).
            let all_humans_done = d.race.iter().flatten().all(|r| r.result.is_some())
                && d.race.iter().any(|slot| slot.is_some_and(|r| r.result.is_some()));
            if all_humans_done && !d.ending_active() {
                let mut standings: Vec<(usize, f64, PodiumEntry)> = Vec::with_capacity(8);
                if let Some(r0) = d.race[0] {
                    standings.push((
                        r0.place,
                        r0.distance,
                        PodiumEntry {
                            place: r0.place,
                            seat: Some(0),
                            rival_kind: None,
                            which: r0.which,
                            paint: [0.02, 0.34, 0.68],
                            tiny: r0.which == Which::Odyssey,
                        },
                    ));
                }
                if let Some(r1) = d.race[1] {
                    standings.push((
                        r1.place,
                        r1.distance,
                        PodiumEntry {
                            place: r1.place,
                            seat: Some(1),
                            rival_kind: None,
                            which: r1.which,
                            paint: [0.92, 0.44, 0.08],
                            tiny: r1.which == Which::Odyssey,
                        },
                    ));
                }
                for rv in &d.rivals {
                    let place = 1
                        + d.race.iter().flatten().filter(|r| r.distance > rv.distance).count()
                        + d.rivals.iter().filter(|o| o.distance > rv.distance).count();
                    standings.push((
                        place,
                        rv.distance,
                        PodiumEntry {
                            place,
                            seat: None,
                            rival_kind: Some(rv.kind),
                            which: rv.which,
                            paint: rv.paint,
                            tiny: rv.kind.tiny(),
                        },
                    ));
                }
                standings.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)));
                if standings.len() >= 3 {
                    let entries = std::array::from_fn(|i| PodiumEntry {
                        place: i + 1,
                        ..standings[i].2
                    });
                    let podium = PodiumPlayer { entries, ticks: 0 };
                    if let Some(clip) = d.tape.make_clip(d.knocks.worst) {
                        d.clip = Some(clip);
                        d.pending_podium = Some(podium);
                    } else {
                        d.podium = Some(podium);
                    }
                } else if !d.tape.is_empty() {
                    d.clip = d.tape.make_clip(d.knocks.worst);
                }
            }
        }

        // Step timed start, 3-tier drift mini-boost, slipstream, jump tricks, and derby push forces for humans!
        let p1_in = self.hands.derby_inputs();
        let p1_easy = self.hands.gentle;
        let p1_remote_flag = self.device == Device::Remote;
        let p2_in = self.world.as_ref().and_then(|w| w.companion.as_ref()).map(|c| {
            (c.hands.derby_inputs(), c.hands.gentle, c.device == Device::Remote)
        });
        let final_lap = self.derby.as_ref().is_some_and(|d| d.final_lap());
        {
            let d = self.derby.as_mut().unwrap();
            let tricks = std::mem::take(&mut d.trick_queued);
            let rclicks = std::mem::take(&mut d.remote_click_queued);
            let racers_snap = d.last_racers;
            let course_snap = d.course.clone();
            if let Some(r0) = d.race[0] && r0.result.is_none() {
                d.feel[0].step_countdown(r0.ticks, p1_in.0, rclicks[0], p1_remote_flag);
                if r0.ticks >= GREEN {
                    let knocked0 = d.knocks.states[0].active;
                    d.feel[0].step_racing(
                        0,
                        &mut self.car,
                        &course_snap,
                        &racers_snap,
                        p1_in.0,
                        p1_in.1,
                        p1_in.2,
                        tricks[0],
                        p1_easy,
                        p1_remote_flag,
                        knocked0,
                        final_lap,
                    );
                    // Gentle barn/wall unstick & rollover righting for Easy drivers so a child never gets wedged or upside-down!
                    if !knocked0 && d.feel[0].trick_phase.is_none() && self.car.att.up().y < 0.35 {
                        let (s0, _) = course_snap.circuit.nearest([self.car.pos.x, self.car.pos.z], Some(course_snap.grid_s + r0.distance));
                        let (_, h0) = course_snap.circuit.at(s0);
                        self.car.att = Quat::from_heading_pitch_bank(h0, 0.0, 0.0);
                        self.car.spin = V3::ZERO;
                        self.car.pos.y += 0.4;
                    }
                    if p1_easy && !knocked0 && r0.ticks > GREEN + 180 {
                        let (s0, _) = course_snap.circuit.nearest([self.car.pos.x, self.car.pos.z], Some(course_snap.grid_s + r0.distance));
                        let (at0, h0) = course_snap.circuit.at(s0 + 4.0);
                        let err = wrap_pi(h0 - self.car.att.forward().heading());
                        if self.car.vel.flat().length() < 1.3 {
                            d.feel[0].stuck_ticks = d.feel[0].stuck_ticks.saturating_add(1);
                            if d.feel[0].stuck_ticks > 140 {
                                // Unstick from barn posts/snowbanks back onto the centreline facing forward!
                                self.car.pos = v3(at0[0], land.height(at0[0], at0[1]) + self.car.make.high + 0.12, at0[1]);
                                self.car.att = Quat::from_heading_pitch_bank(h0, 0.0, 0.0);
                                self.car.vel = self.car.att.forward() * 7.5;
                                self.car.spin = V3::ZERO;
                                d.feel[0].stuck_ticks = 0;
                            } else {
                                let to_mid = v3(at0[0] - self.car.pos.x, 0.0, at0[1] - self.car.pos.z).unit_or(V3::from_heading(h0, 0.0));
                                self.car.vel += to_mid * (10.0 * DT);
                                self.car.spin.y += (err * 2.5 - self.car.spin.y) * (DT * 4.0);
                            }
                        } else {
                            d.feel[0].stuck_ticks = 0;
                            if err.abs() > 1.35 {
                                // Spin-out recovery: help a spun car straighten smoothly back along the track!
                                self.car.spin.y += (err.signum() * 3.2 - self.car.spin.y) * (DT * 5.0);
                            }
                        }
                    }
                }
            }
            if let Some(r1) = d.race[1] && r1.result.is_none()
                && let Some(((t1, s1, hb1), easy1, rem1)) = p2_in
                && let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut())
            {
                d.feel[1].step_countdown(r1.ticks, t1, rclicks[1], rem1);
                if r1.ticks >= GREEN {
                    let knocked1 = d.knocks.states[1].active;
                    d.feel[1].step_racing(
                        1,
                        &mut c.car,
                        &course_snap,
                        &racers_snap,
                        t1,
                        s1,
                        hb1,
                        tricks[1],
                        easy1,
                        rem1,
                        knocked1,
                        final_lap,
                    );
                }
            }
        }

        // Step the rivals with real Car physics, visible mistakes, grudges, and car-to-car bumps.
        let d = self.derby.as_ref().unwrap();
        let staging = d.race.iter().flatten().any(|r| r.ticks < GREEN && r.result.is_none());
        let racing = d.race.iter().flatten().any(|r| r.ticks >= GREEN && r.result.is_none());
        let ref_dist = d
            .race
            .iter()
            .flatten()
            .filter(|r| r.ticks >= GREEN && r.result.is_none())
            .map(|r| r.distance)
            .max_by(f64::total_cmp);

        let d = self.derby.as_mut().unwrap();
        if staging || racing || d.rivals.iter().any(|r| r.moving) {
            let n_rivals = d.rivals.len();
            let racers_snap = d.last_racers;
            for i in 0..n_rivals {
                d.rivals[i].prev_speed = d.rivals[i].car.speed();
                d.rivals[i].hat_ticks = d.rivals[i].hat_ticks.saturating_sub(1);
                if let Some((tgt, rem)) = d.rivals[i].grudge {
                    d.rivals[i].grudge = if rem > 1 { Some((tgt, rem - 1)) } else { None };
                }
                let grudge_pos = d.rivals[i].grudge
                    .and_then(|(g, _)| racers_snap.get(g).filter(|r| r.active).map(|r| r.pos));
                let mistake_roll = d.drones.rng.next_u32();
                let wobble = if d.drones.splatter[2 + i].0 > 0 {
                    0.42 * sin(d.drones.clock * 9.5 + i as f64 * 1.7)
                } else {
                    0.0
                };
                d.rivals[i].step(
                    &d.course,
                    racing,
                    staging,
                    ref_dist,
                    snow,
                    wobble,
                    final_lap,
                    grudge_pos,
                    mistake_roll,
                    land,
                    &[],
                );
            }
            // Pairwise derby car-to-car bumps between rivals (harder push, heavy still wins;
            // TinyRc slips right under Pickup and flips it comically!).
            let race_tick_now = d.race[0].or(d.race[1]).map_or(0, |r| r.ticks);
            for i in 0..n_rivals {
                for j in (i + 1)..n_rivals {
                    let (a_slice, b_slice) = d.rivals.split_at_mut(j);
                    let (a, b) = (&mut a_slice[i], &mut b_slice[0]);
                    if a.collides_with(b.which, b.kind.tiny()) {
                        let (va, vb) = (a.car.vel, b.car.vel);
                        derby_bump_car(&mut a.car, &mut b.car);
                        let dva = (a.car.vel - va).length();
                        let dvb = (b.car.vel - vb).length();
                        if dva > 2.5 {
                            a.hat_ticks = a.hat_ticks.max(180);
                            a.set_grudge(2 + j);
                            if a.kind == RivalKind::Buggy {
                                let tub = a.car.floor() + a.car.att.up() * 2.55;
                                let seed = d.drones.rng.next_u32();
                                d.funny.launch_buggy_snowballs(2 + i, tub, a.car.att.forward(), a.car.att.right(), a.car.vel, seed);
                            }
                        }
                        if dvb > 2.5 {
                            b.hat_ticks = b.hat_ticks.max(180);
                            b.set_grudge(2 + i);
                            if b.kind == RivalKind::Buggy {
                                let tub = b.car.floor() + b.car.att.up() * 2.55;
                                let seed = d.drones.rng.next_u32();
                                d.funny.launch_buggy_snowballs(2 + j, tub, b.car.att.forward(), b.car.att.right(), b.car.vel, seed);
                            }
                        }
                    } else if racing {
                        // Tiny RC car drives right under a Pickup and flips the giant truck!
                        let (rc, truck, truck_id) = if a.kind.tiny() && b.which == Which::Truck {
                            (a, b, 2 + j)
                        } else if b.kind.tiny() && a.which == Which::Truck {
                            (b, a, 2 + i)
                        } else {
                            continue;
                        };
                        if d.funny.rc_flip_cooldown[truck_id] == 0
                            && funny::rc_under_truck(rc.car.pos, rc.car.vel, truck.car.pos, truck.car.vel)
                        {
                            let seed = d.drones.rng.next_u32() & !0x1_0000; // crisp single barrel roll
                            if d.knocks.trigger_for_place(truck_id, &mut truck.car, &d.course, seed, false, 3, race_tick_now) {
                                truck.hat_ticks = 260;
                                rc.car.vel += rc.car.att.forward().flat().unit_or(V3::FORWARD) * 2.4;
                                d.funny.rc_flip_cooldown[truck_id] = 360;
                                d.funny.rc_flips = d.funny.rc_flips.saturating_add(1);
                                d.funny.note_crash(truck.car.pos);
                            }
                        }
                    }
                }
            }
            // Car-to-car bumps between human player(s) and rivals (+ TinyRc flipping human Truck!).
            for (ri, r) in d.rivals.iter_mut().enumerate() {
                if r.collides_with(self.which, false) {
                    let vr = r.car.vel;
                    derby_bump_car(&mut self.car, &mut r.car);
                    if (r.car.vel - vr).length() > 2.5 {
                        r.hat_ticks = r.hat_ticks.max(180);
                        r.set_grudge(0);
                        if r.kind == RivalKind::Buggy {
                            let tub = r.car.floor() + r.car.att.up() * 2.55;
                            let seed = d.drones.rng.next_u32();
                            d.funny.launch_buggy_snowballs(2 + ri, tub, r.car.att.forward(), r.car.att.right(), r.car.vel, seed);
                        }
                    }
                } else if racing && r.kind.tiny() && self.which == Which::Truck
                    && d.funny.rc_flip_cooldown[0] == 0
                    && funny::rc_under_truck(r.car.pos, r.car.vel, self.car.pos, self.car.vel)
                {
                    let seed = d.drones.rng.next_u32() & !0x1_0000;
                    if d.knocks.trigger_for_place(0, &mut self.car, &d.course, seed, false, 3, race_tick_now) {
                        self.knock = (4.0, 0.0);
                        r.car.vel += r.car.att.forward().flat().unit_or(V3::FORWARD) * 2.4;
                        d.funny.rc_flip_cooldown[0] = 360;
                        d.funny.rc_flips = d.funny.rc_flips.saturating_add(1);
                        d.funny.note_crash(self.car.pos);
                    }
                }
                if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut())
                    && c.person().is_none()
                    && r.collides_with(c.which, false)
                {
                    let vr = r.car.vel;
                    derby_bump_car(&mut c.car, &mut r.car);
                    if (r.car.vel - vr).length() > 2.5 {
                        r.hat_ticks = r.hat_ticks.max(180);
                        r.set_grudge(1);
                        if r.kind == RivalKind::Buggy {
                            let tub = r.car.floor() + r.car.att.up() * 2.55;
                            let seed = d.drones.rng.next_u32();
                            d.funny.launch_buggy_snowballs(2 + ri, tub, r.car.att.forward(), r.car.att.right(), r.car.vel, seed);
                        }
                    }
                }
            }
            // Update driver head-look toward passing racers and winner fist-raise.
            let total = LAPS as f64 * d.course.circuit.length;
            let p1_at = (self.car.pos, self.car.vel);
            let p2_at = self.world.as_ref().and_then(|w| w.companion.as_ref()).map(|c| (c.car.pos, c.car.vel));
            let d = self.derby.as_mut().unwrap();
            let anyone_won = d.race.iter().flatten().any(|r| r.result.is_some() && r.place == 1)
                || d.rivals.iter().any(|r| r.winner);
            let rival_pos: Vec<(V3, V3)> = d.rivals.iter().map(|r| (r.car.pos, r.car.vel)).collect();
            for i in 0..d.rivals.len() {
                if !anyone_won && racing && d.rivals[i].distance >= total {
                    d.rivals[i].winner = true;
                }
                let my_pos = d.rivals[i].car.pos;
                let my_vel = d.rivals[i].car.vel;
                let my_h = d.rivals[i].car.att.forward().heading();
                let mut best_d2 = sq(14.0);
                let mut target_yaw = 0.0_f64;
                for &(op, ov) in std::iter::once(&p1_at).chain(p2_at.iter()).chain(rival_pos.iter()) {
                    let delta = (op - my_pos).flat();
                    let d2 = delta.length_sq();
                    if d2 < 0.25 || d2 >= best_d2 {
                        continue;
                    }
                    // Look at racers passing beside or just ahead.
                    let rel_v = (ov - my_vel).dot(V3::from_heading(my_h, 0.0));
                    let bearing = wrap_pi(atan2(delta.x, delta.z) - my_h);
                    if bearing.abs() < 1.85 && (rel_v > -1.0 || d2 < sq(7.0)) {
                        best_d2 = d2;
                        target_yaw = bearing.clamp(-0.95, 0.95);
                    }
                }
                d.rivals[i].look_yaw += (target_yaw - d.rivals[i].look_yaw) * (DT * 8.0).min(1.0);
            }
        }

        // Build unified racer table and step hovering/carried/active drones.
        let p2_info = self.world.as_ref().and_then(|w| w.companion.as_ref()).filter(|c| c.person().is_none()).map(|c| {
            (c.which, c.device == Device::Remote, c.car.pos, roof_height(c.which, &c.car, false), c.car.vel, c.car.att)
        });
        let p1_remote = self.device == Device::Remote;
        let p1_roof = roof_height(self.which, &self.car, false);
        let p1_pos = self.car.pos;
        let p1_vel = self.car.vel;
        let p1_att = self.car.att;
        let p1_which = self.which;
        let snowy = self.sky.snowy();

        let d = self.derby.as_mut().unwrap();
        let fire = std::mem::take(&mut d.fire_queued);
        let mut racers = [RacerInfo::default(); MAX_RACERS];
        if let Some(r0) = d.race[0] {
            racers[0] = RacerInfo {
                active: r0.result.is_none(),
                human: true,
                remote: p1_remote,
                tiny: p1_which == Which::Odyssey,
                pos: p1_pos,
                roof_y: p1_roof,
                vel: p1_vel,
                att: p1_att,
                distance: r0.distance,
                place: r0.place,
                fire_pressed: fire[0],
                boosting: d.feel[0].boosting() || d.drones.has_tow(0),
                grudge: None,
            };
        }
        if let Some(r1) = d.race[1] && let Some((w2, rem2, pos2, roof2, vel2, att2)) = p2_info {
            racers[1] = RacerInfo {
                active: r1.result.is_none(),
                human: true,
                remote: rem2,
                tiny: w2 == Which::Odyssey,
                pos: pos2,
                roof_y: roof2,
                vel: vel2,
                att: att2,
                distance: r1.distance,
                place: r1.place,
                fire_pressed: fire[1],
                boosting: d.feel[1].boosting() || d.drones.has_tow(1),
                grudge: None,
            };
        }
        // Compute current place for each rival as well (for place-weighted drone rolls).
        let mut all_dists: Vec<(usize, f64)> = Vec::with_capacity(MAX_RACERS);
        for (s, slot) in d.race.iter().enumerate() {
            if let Some(r) = slot { all_dists.push((s, r.distance)); }
        }
        for (i, rv) in d.rivals.iter().enumerate() {
            all_dists.push((2 + i, rv.distance));
        }
        for (i, rv) in d.rivals.iter().enumerate() {
            let place = 1 + all_dists.iter().filter(|&&(id, dist)| id != 2 + i && dist > rv.distance).count();
            racers[2 + i] = RacerInfo {
                active: racing,
                human: false,
                remote: false,
                tiny: rv.kind.tiny(),
                pos: rv.car.pos,
                roof_y: roof_height(rv.which, &rv.car, rv.kind.tiny()),
                vel: rv.car.vel,
                att: rv.car.att,
                distance: rv.distance,
                place,
                fire_pressed: false,
                boosting: d.drones.has_tow(2 + i),
                grudge: rv.grudge.map(|(t, _)| t),
            };
        }
        d.last_racers = racers;
        let dtick = d.drones.step(&d.course, &racers, racing, snowy);
        if dtick.popped {
            d.pop_cue = true;
        }
        if dtick.chaser_beep[0] || dtick.chaser_beep[1] {
            d.cues[0] = true;
        }
        let race_tick = d.race[0].or(d.race[1]).map_or(0, |r| r.ticks);
        let knock_seeds: [u32; MAX_RACERS] = std::array::from_fn(|_| d.drones.rng.next_u32());

        // Apply Tow boosts and place-scaled guided Chaser knocks (leader pays more than last place!).
        if let Some(pull) = dtick.tow_pull[0] {
            apply_tow(&mut self.car, pull);
        }
        if let Some(tiny_3x) = dtick.knocks[0]
            && d.knocks.trigger_for_place(0, &mut self.car, &d.course, knock_seeds[0], tiny_3x, racers[0].place, race_tick)
        {
            self.knock = (4.5, 0.0);
            d.funny.note_crash(self.car.pos);
        }
        if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) {
            if let Some(pull) = dtick.tow_pull[1] {
                apply_tow(&mut c.car, pull);
            }
            if let Some(tiny_3x) = dtick.knocks[1]
                && d.knocks.trigger_for_place(1, &mut c.car, &d.course, knock_seeds[1], tiny_3x, racers[1].place, race_tick)
            {
                c.knock = (4.5, 0.0);
                d.funny.note_crash(c.car.pos);
            }
        }
        let d = self.derby.as_mut().unwrap();
        for (i, rv) in d.rivals.iter_mut().enumerate() {
            if let Some(attacker) = dtick.hit_by[2 + i] {
                rv.set_grudge(attacker);
            }
            if let Some(pull) = dtick.tow_pull[2 + i] {
                apply_tow(&mut rv.car, pull);
            }
            if let Some(tiny_3x) = dtick.knocks[2 + i]
                && d.knocks.trigger_for_place(2 + i, &mut rv.car, &d.course, knock_seeds[2 + i], tiny_3x, racers[2 + i].place, race_tick)
            {
                rv.hat_ticks = 260;
                d.funny.note_crash(rv.car.pos);
                if rv.kind == RivalKind::Buggy {
                    let tub = rv.car.floor() + rv.car.att.up() * 2.55;
                    d.funny.launch_buggy_snowballs(2 + i, tub, rv.car.att.forward(), rv.car.att.right(), rv.car.vel, knock_seeds[2 + i]);
                }
            }
        }

        // Step snowballs, stubborn track geese, crash phone focus, and longest-cheer-for-last!
        let sb_hits = d.funny.step(&d.course, &racers, d.drones.clock);
        for (id, hit_seed) in sb_hits.into_iter().enumerate() {
            if let Some(seed) = hit_seed {
                let (cur, _) = d.drones.splatter[id];
                d.drones.splatter[id] = (cur.max(150), seed);
            }
        }
        let total_dist = LAPS as f64 * d.course.circuit.length;
        if !d.funny.last_cheer_fired && d.active() {
            let last_place = n + d.rivals.len();
            let human_last = d.race.iter().flatten().any(|r| r.result.is_some() && r.place >= last_place);
            let everyone_done = d.race.iter().flatten().all(|r| r.result.is_some())
                && d.rivals.iter().all(|rv| rv.distance >= total_dist);
            if human_last || everyone_done {
                d.funny.last_cheer_fired = true;
                d.funny.last_cheer_ticks = 6 * 120;
            }
        }

        // Step guided airborne knock rotations, landing separation, loose debris, and big-ramp jump metres.
        let p2_pos = self.world.as_ref().and_then(|w| w.companion.as_ref()).map(|c| c.car.pos);
        let all_pos: Vec<V3> = std::iter::once(self.car.pos)
            .chain(p2_pos)
            .chain(self.derby.as_ref().unwrap().rivals.iter().map(|r| r.car.pos))
            .collect();
        let time = self.time;
        let d = self.derby.as_mut().unwrap();
        step_knock(&mut self.car, &mut d.knocks.states[0], &d.course, &all_pos[1..]);
        if let Some(down) = d.knocks.ramp_jumps[0].tick(&d.course, &self.car, d.knocks.states[0].active, time) {
            let thump = (down * 0.45).clamp(0.8, 2.6);
            if self.knock.1 > 0.25 || thump > self.knock.0 {
                self.knock = (thump, 0.0);
            }
        }
        if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_mut()) && c.person().is_none() {
            let others: Vec<V3> = std::iter::once(self.car.pos)
                .chain(d.rivals.iter().map(|r| r.car.pos))
                .collect();
            step_knock(&mut c.car, &mut d.knocks.states[1], &d.course, &others);
            if let Some(down) = d.knocks.ramp_jumps[1].tick(&d.course, &c.car, d.knocks.states[1].active, time) {
                let thump = (down * 0.45).clamp(0.8, 2.6);
                if c.knock.1 > 0.25 || thump > c.knock.0 {
                    c.knock = (thump, 0.0);
                }
            }
        }
        let p1_pos_now = self.car.pos;
        let p2_pos_now = self.world.as_ref().and_then(|w| w.companion.as_ref()).map(|c| c.car.pos);
        let d = self.derby.as_mut().unwrap();
        let rival_pos: Vec<V3> = d.rivals.iter().map(|r| r.car.pos).collect();
        for i in 0..d.rivals.len() {
            let others: Vec<V3> = std::iter::once(p1_pos_now)
                .chain(p2_pos_now)
                .chain(rival_pos.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, &p)| p))
                .collect();
            step_knock(&mut d.rivals[i].car, &mut d.knocks.states[2 + i], &d.course, &others);
        }
        let base_y = d.course.base_y;
        d.knocks.step_debris(base_y);

        // Record the last 8 s of all racers at 15 Hz into the replay tape buffer while racing.
        if racing {
            let mut snaps = [CarSnap::default(); MAX_RACERS];
            if d.race[0].is_some() {
                snaps[0] = CarSnap {
                    active: true,
                    which: self.which,
                    rival_kind: None,
                    pos: self.car.pos,
                    att: self.car.att,
                    paint: [0.02, 0.34, 0.68],
                    tiny: self.which == Which::Odyssey,
                    steer: self.car.steer,
                    spin: self.car.wheels[0].rolled,
                };
            }
            if d.race[1].is_some() && let Some(c) = self.world.as_ref().and_then(|w| w.companion.as_ref()) {
                snaps[1] = CarSnap {
                    active: true,
                    which: c.which,
                    rival_kind: None,
                    pos: c.car.pos,
                    att: c.car.att,
                    paint: [0.92, 0.44, 0.08],
                    tiny: c.which == Which::Odyssey,
                    steer: c.car.steer,
                    spin: c.car.wheels[0].rolled,
                };
            }
            let d = self.derby.as_mut().unwrap();
            for (i, rv) in d.rivals.iter().enumerate() {
                snaps[2 + i] = CarSnap {
                    active: true,
                    which: rv.which,
                    rival_kind: Some(rv.kind),
                    pos: rv.car.pos,
                    att: rv.car.att,
                    paint: rv.paint,
                    tiny: rv.kind.tiny(),
                    steer: rv.car.steer,
                    spin: rv.car.wheels[0].rolled,
                };
            }
            let worst = d.knocks.worst;
            d.tape.record(race_tick, snaps, worst);
        }

        if save_dirty && let Some(w) = &mut self.world {
            w.save_dirty = true;
        }
    }
}
