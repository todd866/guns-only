//! Low-level pylon air race over Alaskan water, against the clock, a best-lap ghost, or 2 to 4 players on one screen.
//!
//! Each racer flies the 540-class unlimited aerobatic race aeroplane directly (bank stays where the stick leaves it,
//! energy bleeds under G through induced drag), with real pylon-racing rules (15-25 m gate window, 10 deg level bank
//! limit, 10 G / 12 G limits, +3 s pylon hits) and a low-water ground pull-up tuned so 15-25 m gate passes are never
//! interrupted. Pylons burst into fabric puffs and fold when clipped; the next two gates are lit; the best lap's ghost
//! flies beside you.

pub mod course;
pub mod guest;
#[allow(clippy::disallowed_methods)] // it only draws
pub mod page;
pub mod pilot;
pub mod rules;

use crate::couch::PLACES;
use crate::hands::Order;
use crate::land::Land;
use crate::safety::PullUp;
use course::{Course, GateKind, KNIK_ARM};
use guns_audio::Cue;
use guns_core::frame::{Dials, Rotors, Surfaces};
use guns_core::math::{atan2, lag, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Device, DeviceInput, Frame, JetFrame, JetId, JetKind, Livery, Quat, V3, button, key, v3};
use guns_flight::Atmosphere;
use guns_flight::cub::{Cub, Start, stands};
use guns_render::Camera;
use guns_render::guns_life::{Body, Puff, Shape};
use pilot::{RaceHands, WaterPullUp, surface_at};
use rules::{Phase, RaceEvent, RaceState};

/// Interval in simulation ticks between ghost trajectory samples (0.10 s at 120 Hz).
const GHOST_EVERY: u32 = 12;

/// One timestamped pose of a recorded lap, for ghost playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostSample {
    pub clock: f64,
    pub pos: V3,
    pub att: Quat,
    pub vel: V3,
}

/// A recorded best lap that flies alongside the player as a non-colliding ghost.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub total: f64,
    pub samples: Vec<GhostSample>,
    pub splits: Vec<f64>,
}

impl Ghost {
    /// Interpolated pose at `clock` seconds into the lap.
    pub fn at(&self, clock: f64) -> Option<(V3, Quat, V3)> {
        if self.samples.is_empty() || clock < 0.0 {
            return None;
        }
        let last = self.samples.last()?;
        if clock >= last.clock {
            return Some((last.pos, last.att, last.vel));
        }
        let idx = self.samples.partition_point(|s| s.clock <= clock).saturating_sub(1);
        let a = self.samples[idx];
        let b = self.samples.get(idx + 1).copied().unwrap_or(a);
        let span = (b.clock - a.clock).max(1e-6);
        let t = ((clock - a.clock) / span).clamp(0.0, 1.0);
        Some((a.pos.lerp(b.pos, t), a.att.nlerp(b.att, t), a.vel.lerp(b.vel, t)))
    }
}

/// Smooth behind-the-aircraft chase camera that follows the flight path.
#[derive(Clone, Copy, Debug, Default)]
struct Chase {
    heading: f64,
    nose: f64,
    begun: bool,
}

/// One racer on the course (solo player or one seat of a 2-4 player split-screen race).
#[derive(Clone, Debug)]
pub struct Racer {
    pub seat: usize,
    pub cub: Cub,
    pub prev_pos: V3,
    pub hands: RaceHands,
    pub pull_up: WaterPullUp,
    pub state: RaceState,
    pub inside: bool,
    chase: Chase,
    recording: Vec<GhostSample>,
    record_tick: u32,
    hit_rumble: f64,
    pub before: Frame,
    pub now: Frame,
    pub shown: Frame,
}

impl Racer {
    fn new(seat: usize, course: &'static Course, land: &dyn Land, device: Device, inside: bool, seed: u64) -> Racer {
        let (mut pos, heading) = course.start_pose(land);
        // In multi-player, offset lateral start slightly by seat so planes are distinct at the start (they cannot collide).
        if seat > 0 {
            let side = match seat {
                1 => 14.0,
                2 => -14.0,
                _ => 28.0,
            };
            let right = course.gates[0].right();
            pos += right * side;
        }
        let cub = Cub::racer(Start { pos, heading, speed: course.speed, climb: 0.0, flaps: 0.0 }, V3::ZERO, Atmosphere::Temperate);
        let hands = RaceHands::for_device(device);
        let state = RaceState::new(course, seed + seat as u64);
        let now = cub_frame(&cub, land, 0.0, seat as u32);
        Racer {
            seat,
            cub,
            prev_pos: pos,
            hands,
            pull_up: WaterPullUp::default(),
            state,
            inside,
            chase: Chase::default(),
            recording: Vec::with_capacity(1_024),
            record_tick: 0,
            hit_rumble: 0.0,
            before: now.clone(),
            shown: now.clone(),
            now,
        }
    }

    pub fn agl(&self, land: &dyn Land) -> f64 {
        (self.cub.pos.y - land.height(self.cub.pos.x, self.cub.pos.z)).max(0.0)
    }

    /// Follow the shown pose for this racer's chase camera.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        self.shown = Frame::blend(&self.before, &self.now, blend);
        let seen = &self.shown.player;
        let (heading, nose, _) = seen.att.heading_pitch_bank();
        let going = seen.vel.flat().length() > 5.0;
        let (heading, nose) = if going { (seen.vel.heading(), seen.vel.elevation()) } else { (heading, nose) };
        if !self.chase.begun {
            self.chase = Chase { heading, nose, begun: true };
        }
        self.chase.heading = wrap_pi(self.chase.heading + wrap_pi(heading - self.chase.heading) * lag(dt, 0.28));
        self.chase.nose += (nose - self.chase.nose) * lag(dt, 0.35);
    }

    /// Camera from either the cockpit seat or the chase view behind the racing Cub.
    pub fn camera(&self, land: &dyn Land) -> Camera {
        let seen = &self.shown.player;
        if self.inside {
            let eye = seen.pos + seen.att.rotate(v3(0.0, 0.445, 0.07));
            let att = seen.att * Quat::from_heading_pitch_bank(0.0, deg(-4.0), 0.0);
            return Camera { eye, att, fov_y: deg(62.0), near: 0.05 };
        }
        let behind = Quat::from_heading_pitch_bank(self.chase.heading, self.chase.nose, 0.0);
        let mut eye = seen.pos + behind.rotate(v3(0.0, 3.2, -13.8));
        let floor = land.height(eye.x, eye.z) + 1.8;
        if eye.y < floor {
            eye.y = floor;
        }
        let target = seen.pos + seen.att.forward() * 14.0 + V3::UP * 1.1;
        let look = (target - eye).unit_or(behind.forward());
        let att = Quat::look(look, V3::UP);
        Camera { eye, att, fov_y: deg(56.0), near: 0.2 }
    }
}

/// The complete air race session (1 player solo against a ghost, or 2 to 4 players on one screen).
pub struct AirRace {
    pub course: &'static Course,
    pub racers: Vec<Racer>,
    /// Which couch seats have a live player.
    pub people: [bool; PLACES],
    /// For timing / multi-pane tests: force this many panes regardless of connected controllers.
    pub shown_panes: Option<usize>,
    pub best: Option<f64>,
    pub is_best: bool,
    pub ghost: Option<Ghost>,
    pub time: f64,
    pub pull_up_mode: PullUp,
    /// Beginner stick smoothing and visual gate lead-in line; never alters aircraft physics.
    pub help: bool,
    pub inside: bool,
    pub device: Device,
    /// Sound cues accumulated since the last picture.
    cues: Vec<Cue>,
    cut: bool,
    seed: u64,
}

impl AirRace {
    pub fn new(land: &dyn Land, best: Option<f64>, ghost: Option<Ghost>) -> AirRace {
        let course = &KNIK_ARM;
        let people = [true, false, false, false];
        let racers = vec![Racer::new(0, course, land, Device::None, false, 1)];
        AirRace {
            course,
            racers,
            people,
            shown_panes: None,
            best,
            is_best: false,
            ghost,
            time: 0.0,
            pull_up_mode: PullUp::Late,
            help: false,
            inside: false,
            device: Device::None,
            cues: Vec::new(),
            cut: true,
            seed: 1,
        }
    }

    /// Start another run on the same course, preserving best lap, ghost, seats, and view preference.
    pub fn again(&mut self, land: &dyn Land) {
        self.time = 0.0;
        self.is_best = false;
        self.cues.clear();
        self.cut = true;
        let devices: [Device; PLACES] = std::array::from_fn(|k| {
            self.racers.iter().find(|r| r.seat == k).map_or(if k == 0 { self.device } else { Device::None }, |r| r.hands.device)
        });
        let insides: [bool; PLACES] = std::array::from_fn(|k| {
            self.racers.iter().find(|r| r.seat == k).map_or(self.inside, |r| r.inside)
        });
        let seats = self.active_seats();
        self.racers = seats
            .into_iter()
            .map(|seat| Racer::new(seat, self.course, land, devices[seat], insides[seat], self.seed))
            .collect();
    }

    /// Which couch seats are racing right now (1 in solo, 2-4 in split-screen).
    fn active_seats(&self) -> Vec<usize> {
        if let Some(n) = self.shown_panes {
            return (0..n.clamp(1, PLACES)).collect();
        }
        let mut seats: Vec<usize> = (0..PLACES).filter(|&k| self.people[k]).collect();
        if seats.is_empty() {
            seats.push(0);
        }
        seats
    }

    /// Indices into `self.racers` that each get a pane on the display.
    pub fn panes(&self) -> Vec<usize> {
        (0..self.racers.len()).collect()
    }

    /// Update connected couch seats (adds/removes racers and restarts cleanly when the count changes).
    pub fn meet(&mut self, people: [bool; PLACES], land: &dyn Land) {
        if people == self.people || self.shown_panes.is_some() {
            return;
        }
        self.people = people;
        let want = self.active_seats();
        let current: Vec<usize> = self.racers.iter().map(|r| r.seat).collect();
        if want != current {
            self.again(land);
        }
    }

    /// Force 2-4 panes for split-screen mode / timing tests.
    pub fn set_panes(&mut self, count: usize, land: &dyn Land) {
        self.shown_panes = Some(count.clamp(1, PLACES));
        self.again(land);
    }

    pub fn first(&self) -> &Racer {
        &self.racers[0]
    }

    pub fn turn_view(&mut self, seat: usize) {
        if let Some(r) = self.racers.iter_mut().find(|r| r.seat == seat) {
            r.inside = !r.inside;
            if seat == 0 {
                self.inside = r.inside;
            }
            self.cut = true;
        }
    }

    pub fn take_cut(&mut self) -> bool {
        std::mem::take(&mut self.cut)
    }

    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }

    pub fn rest(&mut self) {
        for r in &mut self.racers {
            r.hands.rest();
        }
    }

    /// Read controls for every active seat, once per picture.
    pub fn read(&mut self, everybody: &[Option<DeviceInput>; PLACES], land: &dyn Land, dt: f64) -> Vec<Order> {
        let mut orders = Vec::new();
        let all_over = self.racers.iter().all(|r| r.state.ready_for_again());
        let help = self.help;
        for r in &mut self.racers {
            r.hands.help = help;
            let Some(input) = everybody[r.seat] else { continue };
            if r.seat == 0 && input.device != 0 {
                self.device = Device::from_u32(input.device);
            }
            let pressed_again = input.pressed & (button::A | button::CLICK) != 0 || input.keys_pressed & (key::ENTER | key::SPACE) != 0;
            if all_over && pressed_again {
                self.cues.push(Cue::Choose);
                self.again(land);
                return orders;
            }
            for order in r.hands.read(&input, dt) {
                if order == Order::ChangeView {
                    r.inside = !r.inside;
                    if r.seat == 0 {
                        self.inside = r.inside;
                    }
                    self.cut = true;
                } else {
                    orders.push(order);
                }
            }
        }
        orders
    }

    /// Advance the entire air race by one exact 1/120 s simulation tick.
    pub fn step(&mut self, land: &dyn Land) {
        self.time += DT;
        let course = self.course;
        let pull_up_mode = self.pull_up_mode;
        let help = self.help;
        let best_splits = self.ghost.as_ref().map(|g| g.splits.as_slice());
        let mut new_ghost: Option<Ghost> = None;

        for r in &mut self.racers {
            r.hands.help = help;
            r.prev_pos = r.cub.pos;
            r.hit_rumble = (r.hit_rumble - 4.0 * DT).max(0.0);

            if !r.state.phase.is_over() {
                let raw = r.hands.step();
                let filtered = r.pull_up.filter(&r.cub, raw, land, pull_up_mode);
                if r.pull_up.just_engaged && r.seat == 0 {
                    self.cues.push(Cue::FlyUp);
                }
                r.cub.step(&filtered, |_| V3::ZERO, &|at| surface_at(land, at));
            } else {
                // Keep flying gently on after finish (or coasting if disqualified) so the picture stays alive.
                let gentle = guns_flight::cub::Hands { throttle: if r.cub.broken.is_some() { 0.0 } else { 0.5 }, ..Default::default() };
                let filtered = r.pull_up.filter(&r.cub, gentle, land, pull_up_mode);
                r.cub.step(&filtered, |_| V3::ZERO, &|at| surface_at(land, at));
            }

            r.state.step(course, r.prev_pos, &r.cub, land, best_splits);

            // Record ghost samples during Racing.
            if r.state.phase == Phase::Racing {
                if r.record_tick.is_multiple_of(GHOST_EVERY) {
                    r.recording.push(GhostSample { clock: r.state.clock, pos: r.cub.pos, att: r.cub.att, vel: r.cub.vel });
                }
                r.record_tick += 1;
            }

            for ev in &r.state.events {
                match *ev {
                    RaceEvent::Started | RaceEvent::GateClean => {
                        if r.seat == 0 {
                            self.cues.push(Cue::GatePassed);
                        }
                    }
                    RaceEvent::GateFault => {
                        if r.seat == 0 {
                            self.cues.push(Cue::GateMissed);
                        }
                    }
                    RaceEvent::PylonBurst(_) => {
                        r.hit_rumble = 1.0;
                        if r.seat == 0 {
                            // Crisp pop + hollow fabric burst from what guns-audio already has.
                            self.cues.push(Cue::Shot);
                            self.cues.push(Cue::BagDown);
                        }
                    }
                    RaceEvent::Finished => {
                        r.recording.push(GhostSample { clock: r.state.clock, pos: r.cub.pos, att: r.cub.att, vel: r.cub.vel });
                        let total = r.state.total();
                        let beats = self.best.is_none_or(|b| total < b);
                        if beats {
                            self.best = Some(total);
                            self.is_best = true;
                            new_ghost = Some(Ghost { total, samples: r.recording.clone(), splits: r.state.splits.clone() });
                            self.cues.push(Cue::NewBest);
                        } else if r.seat == 0 {
                            self.cues.push(Cue::Medal);
                        }
                    }
                    RaceEvent::Disqualified => {
                        r.hit_rumble = 1.0;
                        if r.seat == 0 {
                            self.cues.push(if r.cub.broken.is_some() { Cue::Crash } else { Cue::GateMissed });
                        }
                    }
                }
            }

            let next = cub_frame(&r.cub, land, self.time, r.seat as u32);
            r.before = std::mem::replace(&mut r.now, next);
        }

        if let Some(g) = new_ghost {
            self.ghost = Some(g);
        }
    }

    /// Interpolate every racer's pose and follow cameras for one picture.
    pub fn follow(&mut self, blend: f64, dt: f64) {
        for r in &mut self.racers {
            r.follow(blend, dt);
        }
    }

    pub fn frame(&self) -> Frame {
        self.first().now.clone()
    }

    pub fn camera(&self, pane: usize, land: &dyn Land) -> Camera {
        self.racers.get(pane).unwrap_or_else(|| self.first()).camera(land)
    }

    pub fn rumble(&self, seat: usize) -> [f32; 2] {
        let Some(r) = self.racers.iter().find(|r| r.seat == seat) else { return [0.0; 2] };
        let hit = r.hit_rumble.min(1.0) as f32;
        let g_buzz = ((r.cub.g.abs() - 3.5).max(0.0) * 0.12).min(0.4) as f32;
        [hit, hit.max(g_buzz)]
    }

    /// All 3D bodies drawn for `pane`: every pylon (with its fold state), glowing beacons on the next two gates,
    /// and the best-lap ghost (solo) or other racers as non-colliding ghosts (multiplayer).
    pub fn bodies(&self, pane: usize, land: &dyn Land) -> Vec<Body> {
        let viewer = self.racers.get(pane).unwrap_or_else(|| self.first());
        let next = viewer.state.next_gate;
        let mut out = Vec::with_capacity(32);

        // Our own distinct colours: gold start/finish, bright orange level gates, Alaskan cerulean single turn pylons.
        const GOLD: [f32; 3] = [0.88, 0.64, 0.04];
        const ORANGE: [f32; 3] = [0.90, 0.26, 0.03];
        const CERULEAN: [f32; 3] = [0.05, 0.42, 0.86];
        const LIT_NEXT: [f32; 3] = [0.14, 1.0, 0.24];
        const LIT_AFTER: [f32; 3] = [1.0, 0.82, 0.14];

        for spec in self.course.pylons() {
            let water_y = land.height(spec.at[0], spec.at[1]);
            let at = v3(spec.at[0], water_y, spec.at[1]);
            let turn = Quat::from_heading_pitch_bank(spec.heading, 0.0, 0.0);
            let tint = match spec.kind {
                GateKind::Start | GateKind::Finish => GOLD,
                GateKind::Level => ORANGE,
                GateKind::TurnLeft | GateKind::TurnRight => CERULEAN,
            };
            let fold = viewer.state.pylons[spec.index].fold();
            out.push(Body { shape: Shape::Pylon, at, turn, scale: 1.0, tint, pose: [0.0, fold, 0.0, 0.0], vel: V3::ZERO });

            // Light up the next two gates so the route ahead is always unmistakable.
            if !viewer.state.phase.is_over() && (spec.gate == next || spec.gate == next + 1) {
                let light = if spec.gate == next { LIT_NEXT } else { LIT_AFTER };
                out.push(Body { shape: Shape::PylonLight, at, turn, scale: 1.0, tint: light, pose: [0.0, fold, 0.0, 0.0], vel: V3::ZERO });
            }
        }

        // In solo play: fly the best-lap ghost beside the player!
        let offset_down = stands().0;
        if self.racers.len() == 1 {
            if let Some(ghost) = &self.ghost {
                let clock = if viewer.state.phase == Phase::LeadIn { 0.0 } else { viewer.state.clock };
                if let Some((pos, att, vel)) = ghost.at(clock) {
                    let at = pos - att.up() * offset_down;
                    // Distinct ice-cyan tint so the ghost is clearly a ghost and never confused with terrain.
                    out.push(Body { shape: Shape::Cub, at, turn: att, scale: 1.0, tint: [0.22, 0.78, 0.96], pose: [0.0, 0.0, 1.0, 0.0], vel });
                }
            }
        } else {
            // In 2-4 player split-screen: every other racer appears as a non-colliding ghost in their player colour.
            for (i, other) in self.racers.iter().enumerate() {
                if i == pane {
                    continue;
                }
                let p = &other.shown.player;
                let at = p.pos - p.att.up() * offset_down;
                let c = crate::crew::page::COLOURS[other.seat % PLACES];
                out.push(Body { shape: Shape::Cub, at, turn: p.att, scale: 1.0, tint: [c[0], c[1], c[2]], pose: [0.0, 0.0, 1.0, 0.0], vel: p.vel });
            }
        }

        out
    }

    pub fn puffs(&self, pane: usize, eye: V3, land: &dyn Land) -> Vec<Puff> {
        self.racers.get(pane).unwrap_or_else(|| self.first()).state.puffs(eye, land)
    }

    /// Bearing and elevation from a racer to their next gate's aim point, for HUD/tests.
    pub fn to_next(&self, pane: usize, land: &dyn Land) -> Option<(V3, f64)> {
        let r = self.racers.get(pane)?;
        let gate = self.course.gates.get(r.state.next_gate)?;
        let water_y = land.height(gate.at[0], gate.at[1]);
        let aim = gate.aim(water_y);
        let dist = (aim - r.shown.player.pos).length();
        Some((aim, dist))
    }

    /// Leaderboard order of racer indices for multi-player display: finished racers by total time, then racing racers
    /// by gates passed and distance to next gate, then disqualified.
    pub fn standings(&self, land: &dyn Land) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.racers.len()).collect();
        order.sort_by(|&a, &b| {
            let (ra, rb) = (&self.racers[a], &self.racers[b]);
            let rank = |r: &Racer| match r.state.phase {
                Phase::Finished => (0u8, r.state.total()),
                Phase::Racing | Phase::LeadIn => {
                    let dist = self.course.gates.get(r.state.next_gate).map_or(0.0, |g| (g.aim(land.height(g.at[0], g.at[1])) - r.cub.pos).flat().length());
                    (1u8, -(r.state.next_gate as f64) * 10_000.0 + dist)
                }
                Phase::Disqualified(_) => (2u8, -(r.state.next_gate as f64)),
            };
            let (ka, va) = rank(ra);
            let (kb, vb) = rank(rb);
            ka.cmp(&kb).then_with(|| va.total_cmp(&vb))
        });
        order
    }
}

/// Build a renderable [`Frame`] for a racing Cub.
pub fn cub_frame(c: &Cub, land: &dyn Land, time: f64, id: u32) -> Frame {
    let s = &c.surfaces;
    let roll = s.ailerons as f32;
    let agl = (c.pos.y - land.height(c.pos.x, c.pos.z)).max(0.0);
    let player = JetFrame {
        id: JetId(id),
        kind: JetKind::Cub,
        livery: Livery::School,
        pos: c.pos,
        vel: c.vel,
        att: c.att,
        rates: c.rates,
        alpha: c.alpha(),
        beta: if c.tas() > 5.0 { c.beta() } else { 0.0 },
        g: c.g,
        tas: c.tas(),
        cas: c.tas() * (c.air().density / 1.225).sqrt(),
        mach: 0.0,
        agl,
        throttle: c.throttle,
        power: c.throttle,
        running: if c.spin > 10.0 { 1.0 } else { 0.0 },
        on_ground: c.on_ground(),
        surfaces: Surfaces {
            flaperon: [0.0; 2],
            aileron: [roll, -roll],
            tail: [-(s.elevator + c.trim).clamp(-1.0, 1.0) as f32; 2],
            rudder: [-s.rudder as f32; 2],
            rotors: Rotors {
                turn: [c.turned as f32, 0.0],
                spin: [c.spin as f32, 0.0],
                squash: c.wheels.map(|w| w.squash as f32),
                rolled: 0.0,
                doors: [0.0, 0.0],
                ..Default::default()
            },
            ..Default::default()
        },
        dials: Dials {
            rpm: [(c.spin / c.specs().prop_full) as f32, 0.0],
            fuel: 0.75,
            flaps: 0.0,
            levers: [c.throttle as f32, 0.0],
            stick: [s.ailerons as f32, s.elevator as f32],
            ..Default::default()
        },
        ..Default::default()
    };
    Frame { time, player, ..Default::default() }
}

/// Angle in radians from `camera` straight ahead to `target` projected into camera screen coordinates (x right, y up).
pub fn off_screen_dir(camera: &Camera, target: V3) -> [f32; 2] {
    let to = target - camera.eye;
    let rx = to.dot(camera.att.right());
    let uy = to.dot(camera.att.up());
    let len = (rx * rx + uy * uy).sqrt().max(1e-6);
    [(rx / len) as f32, (uy / len) as f32]
}

/// Helper to compute bearing error from velocity to a world point.
pub fn bearing_to(pos: V3, heading: f64, target: V3) -> f64 {
    let d = target - pos;
    wrap_pi(atan2(d.x, d.z) - heading)
}
