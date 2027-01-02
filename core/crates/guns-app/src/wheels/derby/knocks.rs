//! Playful big knocks with guided upright landing, 4 s immunity, level chase camera,
//! flying loose debris hooks, punchier mass-respecting car bumps, and big-ramp jump metres.
use super::course::Course;
use super::drones::MAX_RACERS;
use crate::wheels::jumps::{MINIMUM_METRES, RESULT_SHOWN};
use guns_core::math::{G0, TAU, atan2, cos, sin, smoothstep, sq, wrap_pi};
use guns_core::{DT, Quat, V3, v3};
use guns_flight::car::Car;
use guns_render::Camera;
use guns_render::guns_life::{Body, Shape};

/// Immunity window after a knock begins: a second knock within 4 s does nothing.
pub const COOLDOWN_TICKS: u32 = 4 * 120;
/// Duration a cockpit driver is pulled behind their car on a level camera (2.0 s).
pub const CAMERA_BEHIND_TICKS: u32 = 2 * 120;
/// Square root of 3: multiplying vertical launch speed by sqrt(3) yields 3× peak height.
const SQRT_3: f64 = 1.732_050_807_568_877_2;

/// Axis about which a knocked car turns in the air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpinAxis {
    /// Roll about the car's length.
    #[default]
    Roll,
    /// Pitch about the car's middle.
    Pitch,
}

/// Active guided knock state for one car.
#[derive(Clone, Copy, Debug, Default)]
pub struct KnockState {
    pub active: bool,
    /// Remaining ticks of 4 s immunity cooldown.
    pub cooldown: u32,
    /// Remaining ticks to hold the level behind-car camera for cockpit drivers.
    pub camera_behind: u32,
    /// Fixed horizontal camera heading while viewing the knock from behind.
    pub camera_heading: f64,
    /// Elapsed airborne seconds since knock launch.
    pub elapsed: f64,
    /// Planned flight duration in seconds (always <= 2.35 s so control is back within 2.5 s).
    pub duration: f64,
    /// Starting heading at launch and target track heading on touchdown.
    pub start_heading: f64,
    pub target_heading: f64,
    /// 1 or 2 whole turns in the air.
    pub turns: u8,
    pub sign: f64,
    pub axis: SpinAxis,
    /// Peak height above track achieved during this knock (metres), for the worst-knock clip.
    pub peak_height: f64,
    /// Starting ground elevation (metres).
    pub base_y: f64,
}

/// Summary of a knock used to select the worst knock of the race for the post-finish clip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KnockScore {
    pub racer: usize,
    pub turns: u8,
    pub peak_height: f64,
    pub race_tick: u32,
}

impl KnockScore {
    /// Worst knock ordering: most whole turns first, then highest peak altitude.
    pub fn worse_than(&self, other: &Self) -> bool {
        self.turns > other.turns || (self.turns == other.turns && self.peak_height > other.peak_height)
    }
}

/// Loose props knocked off cars using the dedicated derby loose crash models.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebrisKind {
    FurHat,
    Cap,
    HubCap,
    Bumper,
    Door,
    Chair,
    Bale,
}

impl DebrisKind {
    pub const ALL: [DebrisKind; 7] = [
        DebrisKind::FurHat,
        DebrisKind::Cap,
        DebrisKind::HubCap,
        DebrisKind::Bumper,
        DebrisKind::Door,
        DebrisKind::Chair,
        DebrisKind::Bale,
    ];

    pub fn shape(self) -> Shape {
        match self {
            DebrisKind::FurHat => Shape::DerbyLooseFurHat,
            DebrisKind::Cap => Shape::DerbyLooseCap,
            DebrisKind::HubCap => Shape::DerbyLooseHubCap,
            DebrisKind::Bumper => Shape::DerbyLooseBumper,
            DebrisKind::Door => Shape::DerbyLooseDoor,
            DebrisKind::Chair => Shape::DerbyLooseChair,
            DebrisKind::Bale => Shape::DerbyLooseBale,
        }
    }

    pub fn tint(self) -> [f32; 3] {
        [1.0; 3]
    }

    pub fn scale(self) -> f32 {
        1.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Debris {
    pub kind: DebrisKind,
    pub pos: V3,
    pub vel: V3,
    pub att: Quat,
    pub spin: V3,
    pub ticks_left: u32,
}

impl Debris {
    fn spawn_burst(origin: V3, car_vel: V3, seed: u32, out: &mut Vec<Debris>) {
        // Pick three playful cast parts (always a hat/cap, a body/chair part, and a hub cap/bale).
        let hat = if seed.is_multiple_of(2) { DebrisKind::FurHat } else { DebrisKind::Cap };
        let big = match (seed / 2) % 3 {
            0 => DebrisKind::Door,
            1 => DebrisKind::Chair,
            _ => DebrisKind::Bumper,
        };
        let extra = if (seed / 6).is_multiple_of(2) { DebrisKind::HubCap } else { DebrisKind::Bale };
        let kinds = [hat, big, extra];
        for (i, kind) in kinds.into_iter().enumerate() {
            let h = seed.wrapping_mul(2_654_435_761).wrapping_add(i as u32 * 1_013_904_223);
            let angle = f64::from(h & 0xFF) / 256.0 * TAU;
            let out_speed = 3.0 + f64::from((h >> 8) & 0xFF) / 256.0 * 4.5;
            let up_speed = 4.5 + f64::from((h >> 16) & 0xFF) / 256.0 * 3.5;
            let vel = car_vel * 0.45 + v3(sin(angle) * out_speed, up_speed, cos(angle) * out_speed);
            let spin = v3(
                4.0 + f64::from((h >> 20) & 0xF) * 0.4,
                3.0 + f64::from((h >> 24) & 0xF) * 0.3,
                5.0,
            );
            out.push(Debris {
                kind,
                pos: origin + V3::UP * (0.8 + 0.25 * i as f64),
                vel,
                att: Quat::IDENTITY,
                spin,
                ticks_left: 420,
            });
        }
    }

    pub fn step(&mut self, floor_y: f64) -> bool {
        if self.ticks_left == 0 {
            return false;
        }
        self.ticks_left -= 1;
        self.vel.y -= G0 * DT;
        self.pos += self.vel * DT;
        if self.pos.y < floor_y + 0.16 {
            self.pos.y = floor_y + 0.16;
            if self.vel.y < -1.0 {
                self.vel.y = -self.vel.y * 0.42;
                self.vel.x *= 0.72;
                self.vel.z *= 0.72;
                self.spin *= 0.65;
            } else {
                self.vel.y = 0.0;
                self.vel.x *= 0.90;
                self.vel.z *= 0.90;
                self.spin *= 0.85;
            }
        }
        let rate = self.spin.length();
        if rate > 1e-4 {
            self.att = (Quat::from_axis_angle(self.spin * (1.0 / rate), rate * DT) * self.att).normalized();
        }
        self.ticks_left > 0
    }

    pub fn body(&self) -> Body {
        Body {
            shape: self.kind.shape(),
            at: self.pos,
            turn: self.att,
            scale: self.kind.scale(),
            tint: self.kind.tint(),
            pose: [0.0; 4],
            vel: self.vel,
        }
    }
}

/// Apply one playful knock to `car`: launches up at 4..7 m/s (or sqrt(3)× for 3× height on tiny RC),
/// retains more speed for trailing places than for the leader (hits cost the leader more than the last!),
/// sets 1 or 2 guided airborne turns, and spawns flying cast debris.
/// Returns `false` if the car is within its 4 s knock immunity window.
pub fn apply_knock_for_place(
    car: &mut Car,
    state: &mut KnockState,
    course: &Course,
    seed: u32,
    tiny_3x: bool,
    place: usize,
    debris: &mut Vec<Debris>,
) -> bool {
    if state.cooldown > 0 || state.active {
        return false;
    }
    let (keep_speed, height_scale, max_dur) = match place {
        1 => (0.48, 1.18, 2.30),       // Leader feels the hit most
        2..=4 => (0.60, 1.00, 2.25),   // Middle pack
        _ => (0.78, 0.76, 1.55),       // Last places bounce right back quickly!
    };
    let u0 = f64::from(seed & 0xFFFF) / 65_535.0;
    let base_up = (4.0 + 3.0 * u0) * height_scale;
    let up_speed = if tiny_3x {
        (base_up * SQRT_3).min(11.6) // 3× peak height while staying under 2.4 s flight time
    } else {
        base_up
    };
    let turns = if (seed >> 16) & 1 == 0 { 1 } else { 2 };
    let axis = if (seed >> 17) & 1 == 0 { SpinAxis::Roll } else { SpinAxis::Pitch };
    let sign = if (seed >> 18) & 1 == 0 { 1.0 } else { -1.0 };

    let ground_y = car.floor().y;
    car.vel.x *= keep_speed;
    car.vel.z *= keep_speed;
    car.vel.y = up_speed;
    car.spin = V3::ZERO;
    car.pos.y = car.pos.y.max(ground_y + car.make.high + 0.15);

    let duration = (2.0 * up_speed / G0).clamp(0.55, max_dur);
    let start_heading = car.att.forward().heading();
    let (s, _) = course.circuit.nearest([car.pos.x, car.pos.z], None);
    let travel = car.vel.flat().length() * duration;
    let (_, target_heading) = course.circuit.at(s + travel);

    *state = KnockState {
        active: true,
        cooldown: COOLDOWN_TICKS,
        camera_behind: CAMERA_BEHIND_TICKS,
        camera_heading: start_heading,
        elapsed: 0.0,
        duration,
        start_heading,
        target_heading,
        turns,
        sign,
        axis,
        peak_height: up_speed * up_speed / (2.0 * G0),
        base_y: ground_y,
    };

    Debris::spawn_burst(car.pos, car.vel, seed, debris);
    true
}

/// Apply a standard middle-pack knock (60% horizontal speed kept).
pub fn apply_knock(
    car: &mut Car,
    state: &mut KnockState,
    course: &Course,
    seed: u32,
    tiny_3x: bool,
    debris: &mut Vec<Debris>,
) -> bool {
    apply_knock_for_place(car, state, course, seed, tiny_3x, 3, debris)
}

/// Advance a car's knock state by one physics tick (1/120 s). Guides the airborne rotation so it
/// completes 1 or 2 full turns and ALWAYS lands squarely on four wheels pointing along the track,
/// inside the banks, and separated from other cars.
pub fn step_knock(
    car: &mut Car,
    state: &mut KnockState,
    course: &Course,
    other_positions: &[V3],
) {
    state.cooldown = state.cooldown.saturating_sub(1);
    state.camera_behind = state.camera_behind.saturating_sub(1);

    if !state.active {
        return;
    }

    state.elapsed += DT;
    let t = (state.elapsed / state.duration).clamp(0.0, 1.0);
    let agl = (car.floor().y - state.base_y).max(0.0);
    state.peak_height = state.peak_height.max(agl);

    // Smoothly steer horizontal heading toward the track heading while completing 1-2 full turns.
    let heading_t = smoothstep(t, 0.0, 0.90);
    let heading = wrap_pi(state.start_heading + wrap_pi(state.target_heading - state.start_heading) * heading_t);
    let spin_t = smoothstep(t, 0.0, 0.88);
    let angle = state.sign * TAU * f64::from(state.turns) * spin_t;
    let local_axis = match state.axis {
        SpinAxis::Roll => V3::FORWARD,
        SpinAxis::Pitch => V3::RIGHT,
    };
    let level = Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
    car.att = (level * Quat::from_axis_angle(local_axis, angle)).normalized();
    car.spin = V3::ZERO;

    // Keep airborne trajectory strictly inside the course banks and clear of barn walls.
    let (s, off) = course.circuit.nearest([car.pos.x, car.pos.z], None);
    let limit = (course.half_width_at(s) - 1.2).max(3.5);
    if off.abs() > limit {
        let ([cx, cz], ch) = course.circuit.offset_at(s, off.signum() * limit);
        let (sn, cs) = (sin(ch), cos(ch));
        let inward = v3(-cs, 0.0, sn) * off.signum();
        car.pos.x = cx;
        car.pos.z = cz;
        let out_v = -car.vel.dot(inward);
        if out_v > 0.0 {
            car.vel += inward * (out_v * 1.1);
        }
    }

    // Nudge laterally away from any other car right before touchdown so cars never land inside each other.
    if t > 0.65 {
        for &other in other_positions {
            let d = (car.pos - other).flat();
            let dist = d.length();
            let min_gap = (car.make.wide + 2.2).max(3.6);
            if dist < min_gap {
                let push = if dist > 1e-4 { d * (1.0 / dist) } else { V3::from_heading(heading + 1.57, 0.0) };
                car.pos += push * (min_gap - dist).min(0.6);
            }
        }
    }

    // Touchdown or end of planned duration: settle cleanly upright on four wheels!
    let landed = state.elapsed >= 0.35
        && car.vel.y <= 0.5
        && (car.floor().y <= state.base_y + course.ramp_height(car.pos.x, car.pos.z) + 0.25
            || car.wheels.iter().filter(|w| w.load > 0.0).count() >= 2);
    if t >= 1.0 || landed || state.elapsed >= 2.38 {
        let final_s = course.circuit.nearest([car.pos.x, car.pos.z], Some(s)).0;
        let (_, track_h) = course.circuit.at(final_s);
        // Ensure clean horizontal separation from any other car right at touchdown.
        let min_gap = (car.make.wide + 2.2).max(3.6);
        for &other in other_positions {
            let d = (car.pos - other).flat();
            let dist = d.length();
            if dist < min_gap {
                let push = if dist > 1e-4 {
                    d * (1.0 / dist)
                } else {
                    V3::from_heading(track_h + core::f64::consts::FRAC_PI_2, 0.0)
                };
                car.pos += push * (min_gap - dist);
            }
        }
        // Re-clamp inside the banks if separation nudged near an edge.
        let (clamped_s, clamped_off) = course.circuit.nearest([car.pos.x, car.pos.z], Some(final_s));
        let limit = (course.half_width_at(clamped_s) - 1.2).max(3.5);
        if clamped_off.abs() > limit {
            let ([cx, cz], _) = course.circuit.offset_at(clamped_s, clamped_off.signum() * limit);
            car.pos.x = cx;
            car.pos.z = cz;
        }
        let ground_y = state.base_y + course.ramp_height(car.pos.x, car.pos.z);
        car.att = Quat::from_heading_pitch_bank(track_h, 0.0, 0.0);
        car.spin = V3::ZERO;
        car.pos.y = car.pos.y.max(ground_y + car.make.high + 0.04);
        car.vel.y = car.vel.y.min(0.0);
        // Align horizontal velocity gently with track direction so the driver accelerates straight away.
        let spd = car.vel.flat().length();
        let fwd = V3::from_heading(track_h, 0.0);
        car.vel.x = fwd.x * spd;
        car.vel.z = fwd.z * spd;
        state.active = false;
    }
}

/// Level behind-car chase camera during a knock (the car tumbles, the horizon stays dead level).
pub fn level_knock_camera(car: &Car, state: &KnockState, ground: &dyn Fn(f64, f64) -> f64) -> Camera {
    let way = state.camera_heading;
    let pitch = guns_core::units::deg(-12.0);
    let att = Quat::from_heading_pitch_bank(way, pitch, 0.0);
    let floor = v3(car.pos.x, state.base_y.max(car.pos.y - car.make.high), car.pos.z);
    let back = (car.make.nose + car.make.tail + 4.8).max(7.2);
    let aim = floor + V3::UP * 1.55;
    let mut eye = aim - att.forward() * back + V3::UP * 0.6;
    eye.y = eye.y.max(ground(eye.x, eye.z) + 1.1);
    let line = aim - eye;
    let look_pitch = atan2(line.y, line.flat().length().max(0.1));
    Camera {
        eye,
        att: Quat::from_heading_pitch_bank(way, look_pitch, 0.0),
        fov_y: guns_core::units::deg(58.0),
        near: 0.3,
    }
}

/// Derby car-to-car bump: pushes a little harder than Free Drive while conserving momentum so
/// heavier vehicles (e.g. Pickup vs Kart) still win cleanly.
pub fn derby_bump_car(a: &mut Car, b: &mut Car) {
    let va_before = a.vel;
    let vb_before = b.vel;
    a.bump_car(b);
    let dva = a.vel - va_before;
    let dvb = b.vel - vb_before;
    if dva.length_sq() + dvb.length_sq() < 1e-6 {
        return;
    }
    // Amplify the already mass-weighted Free Drive impulse by +35% for lively party bumps.
    a.vel += dva * 0.35;
    b.vel += dvb * 0.35;
    // Clamp bump delta so two fast cars never launch into orbit on a glancing tap.
    let cap = 14.0;
    if (a.vel - va_before).length() > cap {
        a.vel = va_before + (a.vel - va_before).unit() * cap;
    }
    if (b.vel - vb_before).length() > cap {
        b.vel = vb_before + (b.vel - vb_before).unit() * cap;
    }
}

/// Tracks big-ramp airborne distance (metres) per human player so the derby ramp shows its metres
/// on screen just like the roadside jumps do.
#[derive(Clone, Copy, Debug, Default)]
pub struct RampJump {
    on_ramp: bool,
    flight: Option<([f64; 2], f64, f64)>, // (from_xz, started_time, peak_down)
    /// `(metres, until_time)` held for 4 s after landing.
    pub result: Option<(u32, f64)>,
}

impl RampJump {
    pub fn airborne(&self) -> bool {
        self.flight.is_some()
    }

    /// Returns `Some(peak_down_m_s)` on the tick a ramp jump touches down (for landing thump).
    pub fn tick(&mut self, course: &Course, car: &Car, knocked: bool, time: f64) -> Option<f64> {
        if self.result.is_some_and(|(_, until)| time >= until) {
            self.result = None;
        }
        if knocked {
            self.on_ramp = false;
            self.flight = None;
            return None;
        }
        let touching = car.wheels.iter().filter(|w| w.load > 0.0).count();
        if let Some((from, started, mut peak_down)) = self.flight {
            if time - started > 6.0 {
                self.flight = None;
                return None;
            }
            peak_down = peak_down.max(-car.vel.y);
            if touching >= 2 {
                self.flight = None;
                let dist = (sq(car.pos.x - from[0]) + sq(car.pos.z - from[1])).sqrt();
                if dist >= MINIMUM_METRES && car.att.up().y > 0.5 {
                    self.result = Some((dist.round() as u32, time + RESULT_SHOWN));
                }
                return Some(peak_down);
            }
            self.flight = Some((from, started, peak_down));
            return None;
        }
        let (along, across) = course.ramp_local(car.pos.x, car.pos.z);
        let half_len = guns_render::guns_life::leap::HALF_LENGTH * super::course::RAMP_LENGTH_SCALE;
        let half_w = guns_render::guns_life::leap::HALF_WIDTH;
        if touching > 0 {
            self.on_ramp = car.vel.flat().length() > 4.0 && along.abs() < half_len && across.abs() < half_w;
        } else if self.on_ramp {
            self.on_ramp = false;
            if car.vel.flat().length() > 5.0 && along.abs() < half_len + 3.0 {
                self.flight = Some(([car.pos.x, car.pos.z], time, (-car.vel.y).max(0.0)));
            }
        }
        None
    }
}

/// Container holding all per-racer knock states, loose debris, ramp jump meters, and worst knock.
#[derive(Default)]
pub struct Knocks {
    pub states: [KnockState; MAX_RACERS],
    pub debris: Vec<Debris>,
    pub ramp_jumps: [RampJump; 2],
    pub worst: Option<KnockScore>,
}

impl Knocks {
    pub fn reset(&mut self) {
        self.states = [KnockState::default(); MAX_RACERS];
        self.debris.clear();
        self.ramp_jumps = [RampJump::default(); 2];
        self.worst = None;
    }

    /// Record a knock scaled by current `place` and update the worst-knock tracker.
    #[allow(clippy::too_many_arguments)]
    pub fn trigger_for_place(
        &mut self,
        racer: usize,
        car: &mut Car,
        course: &Course,
        seed: u32,
        tiny_3x: bool,
        place: usize,
        race_tick: u32,
    ) -> bool {
        if apply_knock_for_place(car, &mut self.states[racer], course, seed, tiny_3x, place, &mut self.debris) {
            let st = self.states[racer];
            let cand = KnockScore { racer, turns: st.turns, peak_height: st.peak_height, race_tick };
            if self.worst.is_none_or(|w| cand.worse_than(&w)) {
                self.worst = Some(cand);
            }
            true
        } else {
            false
        }
    }

    /// Record a knock and update the worst-knock tracker for the post-finish clip.
    pub fn trigger(
        &mut self,
        racer: usize,
        car: &mut Car,
        course: &Course,
        seed: u32,
        tiny_3x: bool,
        race_tick: u32,
    ) -> bool {
        self.trigger_for_place(racer, car, course, seed, tiny_3x, 3, race_tick)
    }

    pub fn step_debris(&mut self, floor_y: f64) {
        let mut i = 0;
        while i < self.debris.len() {
            if self.debris[i].step(floor_y) {
                i += 1;
            } else {
                self.debris.swap_remove(i);
            }
        }
    }

    pub fn draw_debris(&self, eye: V3, out: &mut Vec<Body>) {
        for d in &self.debris {
            if (d.pos - eye).length_sq() < sq(260.0) {
                out.push(d.body());
            }
        }
    }
}
