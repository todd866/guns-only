//! Real pylon air-race rules: clock from start to finish, +3 s for a pylon hit (which bursts and folds the pylon;
//! three hits disqualify), +2 s for flying a twin level gate banked past 10 degrees, +2 s for passing a twin gate
//! too high (above 25 m) or too low (below 15 m), +5 s for missing a gate laterally or cutting inside a turn pylon,
//! +2 s for exceeding 10 G for more than 0.6 s, and instant disqualification past 12 G (or hitting the water).
//!
//! Published pylon-racing rules and citations are recorded in `docs/game/facts.md`.

use super::course::{Course, GATE_MAX_HEIGHT, GATE_MIN_HEIGHT, Gate, GateKind, PYLON_HEIGHT, TURN_REACH};
use crate::land::Land;
use guns_core::math::{sq, wrap_pi};
use guns_core::units::deg;
use guns_core::{DT, Rng, V3, v3};
use guns_flight::cub::{Cub, Specs};
use guns_render::guns_life::Puff;

/// Penalty seconds added when a wing or fuselage hits a pylon (published rule: 3 s).
pub const PYLON_PENALTY: f64 = 3.0;
/// Penalty seconds added when flying a twin level gate banked beyond [`BANK_LIMIT_DEG`] (published rule: 2 s).
pub const BANK_PENALTY: f64 = 2.0;
/// Maximum bank angle allowed in a twin level gate, degrees (published rule: 10 deg).
pub const BANK_LIMIT_DEG: f64 = 10.0;
/// Penalty seconds added when passing a twin gate above 25 m or below 15 m (published rule: 2 s).
pub const HEIGHT_PENALTY: f64 = 2.0;
/// Penalty seconds added when missing a gate laterally or cutting inside a turn pylon.
pub const MISS_PENALTY: f64 = 5.0;
/// Sustained load factor threshold for an over-G time penalty, G (published rule: > 10 G for > 0.6 s).
pub const G_PENALTY_LIMIT: f64 = 10.0;
/// Continuous seconds above [`G_PENALTY_LIMIT`] before incurring [`G_PENALTY`] (published rule: 0.6 s).
pub const G_PENALTY_HOLD: f64 = 0.6;
/// Penalty seconds added for a sustained over-G violation (published rule: 2 s).
pub const G_PENALTY: f64 = 2.0;
/// Hard instantaneous load limit that disqualifies the run, G (published rule: > 12 G = DNF).
pub const G_DQ_LIMIT: f64 = 12.0;
/// Pylon hits that end the run as disqualified (published rule: 3 hits = DNF).
pub const MAX_HITS: u32 = 3;
/// Seconds for a burst pylon to collapse and fold down onto its pontoon.
pub const FOLD_TIME: f64 = 0.75;
/// Seconds after finishing or disqualifying before AGAIN accepts a press (prevents accidental double-tap).
pub const AGAIN_DELAY: f64 = 0.45;
/// Half wingspan of the 540-class race aeroplane for swept pylon collision, metres (7.42 m / 2).
const WING_HALF_SPAN: f64 = 0.5 * Specs::RACER.span;
/// Extra tolerance radius on pylon hit detection, metres.
const HIT_PAD: f64 = 0.35;
/// Maximum burst puff clouds kept at once.
const MAX_CLOUDS: usize = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TooManyHits,
    OverG,
    Crashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    LeadIn,
    Racing,
    Finished,
    Disqualified(Reason),
}

impl Phase {
    pub fn is_over(self) -> bool {
        matches!(self, Phase::Finished | Phase::Disqualified(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Clean,
    Banked,
    TooHigh,
    TooLow,
    OverG,
    Missed,
    PylonHit,
    TooManyHits,
    OverGDq,
    Crashed,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub age: f64,
    /// Seconds ahead (negative) or behind (positive) the best-lap split at this gate.
    pub delta: Option<f64>,
}

/// One happening during a tick, for sound and controller rumble.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RaceEvent {
    Started,
    GateClean,
    GateFault,
    PylonBurst(V3),
    Finished,
    Disqualified,
}

/// Visual state of one standing or burst pylon.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PylonState {
    /// `None` while standing intact; `Some(age)` seconds since it was burst.
    pub burst: Option<f64>,
}

impl PylonState {
    /// Fold progress 0..1 driven into `Joint::Folds`.
    pub fn fold(&self) -> f32 {
        self.burst.map_or(0.0, |age| (age / FOLD_TIME).clamp(0.0, 0.95) as f32)
    }
}

/// One fabric shred or air puff thrown off a bursting pylon.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BurstCloud {
    at: V3,
    vel: V3,
    age: f64,
    lasts: f64,
    small: f32,
    big: f32,
    thick: f32,
    color: [f32; 3],
    seed: f32,
}

/// Full scoring and pylon state for one racer on a [`Course`].
#[derive(Clone, Debug)]
pub struct RaceState {
    pub phase: Phase,
    pub next_gate: usize,
    /// Elapsed race time from crossing Start to crossing Finish, seconds.
    pub clock: f64,
    /// Accumulated penalty seconds.
    pub penalty: f64,
    pub hits: u32,
    pub banked_faults: u32,
    pub height_faults: u32,
    pub over_g_faults: u32,
    pub missed_gates: u32,
    /// Peak absolute load factor recorded during the race, G.
    pub peak_g: f64,
    /// Continuous seconds currently above [`G_PENALTY_LIMIT`].
    over_g_time: f64,
    over_g_penalized: bool,
    /// Seconds since the run ended.
    pub over_age: f64,
    /// Visual state of every pylon on the course.
    pub pylons: Vec<PylonState>,
    clouds: Vec<BurstCloud>,
    pub notice: Option<Notice>,
    /// Cumulative `total()` time recorded at each gate crossed so far.
    pub splits: Vec<f64>,
    pub events: Vec<RaceEvent>,
    rng: Rng,
}

impl RaceState {
    pub fn new(course: &'static Course, seed: u64) -> RaceState {
        let count = course.pylons().len();
        RaceState {
            phase: Phase::LeadIn,
            next_gate: 0,
            clock: 0.0,
            penalty: 0.0,
            hits: 0,
            banked_faults: 0,
            height_faults: 0,
            over_g_faults: 0,
            missed_gates: 0,
            peak_g: 1.0,
            over_g_time: 0.0,
            over_g_penalized: false,
            over_age: 0.0,
            pylons: vec![PylonState::default(); count],
            clouds: Vec::new(),
            notice: None,
            splits: Vec::with_capacity(course.gates.len()),
            events: Vec::new(),
            rng: Rng::stream(seed, "pylon burst", 0),
        }
    }

    /// Total time including penalties, seconds.
    pub fn total(&self) -> f64 {
        self.clock + self.penalty
    }

    /// Ready to accept a press on AGAIN.
    pub fn ready_for_again(&self) -> bool {
        self.phase.is_over() && self.over_age >= AGAIN_DELAY
    }

    /// Advance one 1/120 s tick given the aircraft's previous and current poses.
    pub fn step(&mut self, course: &'static Course, prev_pos: V3, cub: &Cub, land: &dyn Land, best_splits: Option<&[f64]>) {
        self.events.clear();
        for p in &mut self.pylons {
            if let Some(age) = &mut p.burst {
                *age += DT;
            }
        }
        self.clouds.retain_mut(|c| {
            c.age += DT;
            c.at += c.vel * DT;
            c.vel *= 1.0 - 2.2 * DT;
            c.vel.y -= 1.8 * DT;
            c.age < c.lasts
        });
        if let Some(n) = &mut self.notice {
            n.age += DT;
            if n.age > 2.4 && !self.phase.is_over() {
                self.notice = None;
            }
        }

        if self.phase.is_over() {
            self.over_age += DT;
            return;
        }
        if self.phase == Phase::Racing {
            self.clock += DT;
        }
        if cub.broken.is_some() {
            self.phase = Phase::Disqualified(Reason::Crashed);
            self.over_age = 0.0;
            self.notice = Some(Notice { kind: NoticeKind::Crashed, age: 0.0, delta: None });
            self.events.push(RaceEvent::Disqualified);
            return;
        }

        // 1. Check G-limits during Racing (> 10 G for > 0.6 s = +2 s; > 12 G = instant DNF).
        if self.phase == Phase::Racing {
            let load = cub.g.abs();
            self.peak_g = self.peak_g.max(load);
            if load > G_DQ_LIMIT {
                self.phase = Phase::Disqualified(Reason::OverG);
                self.over_age = 0.0;
                self.notice = Some(Notice { kind: NoticeKind::OverGDq, age: 0.0, delta: None });
                self.events.push(RaceEvent::Disqualified);
                return;
            }
            if load > G_PENALTY_LIMIT {
                self.over_g_time += DT;
                if self.over_g_time > G_PENALTY_HOLD && !self.over_g_penalized {
                    self.over_g_penalized = true;
                    self.over_g_faults += 1;
                    self.penalty += G_PENALTY;
                    self.notice = Some(Notice { kind: NoticeKind::OverG, age: 0.0, delta: None });
                    self.events.push(RaceEvent::GateFault);
                }
            } else {
                self.over_g_time = 0.0;
                self.over_g_penalized = false;
            }
        }

        // 2. Check swept wingspan + fuselage against every intact pylon.
        self.check_pylon_hits(course, prev_pos, cub, land);
        if self.phase.is_over() {
            return;
        }

        // 3. Check crossing of the current target gate.
        self.check_gate_crossing(course, prev_pos, cub, land, best_splits);
    }

    fn check_pylon_hits(&mut self, course: &'static Course, prev_pos: V3, cub: &Cub, land: &dyn Land) {
        let sp = cub.specs();
        let half_span = 0.5 * sp.span;
        let left_tip = cub.place(v3(-half_span, sp.wing_up, sp.wing_ahead));
        let right_tip = cub.place(v3(half_span, sp.wing_up, sp.wing_ahead));
        let delta = cub.pos - prev_pos;
        let prev_left = left_tip - delta;
        let prev_right = right_tip - delta;

        for spec in course.pylons() {
            if self.pylons[spec.index].burst.is_some() {
                continue;
            }
            let water_y = land.height(spec.at[0], spec.at[1]);
            // Quick horizontal reject.
            let dx = cub.pos.x - spec.at[0];
            let dz = cub.pos.z - spec.at[1];
            if dx * dx + dz * dz > sq(WING_HALF_SPAN + 8.0) {
                continue;
            }
            // Test mid-step and end-of-step wingspan segments.
            let mut hit_at: Option<V3> = None;
            for (a, b) in [(prev_left, prev_right), (left_tip, right_tip), (prev_pos, cub.pos)] {
                if let Some(p) = segment_hits_pylon(a, b, spec.at, water_y) {
                    hit_at = Some(p);
                    break;
                }
            }
            if let Some(at) = hit_at {
                self.pylons[spec.index].burst = Some(0.0);
                self.spawn_burst(at, cub.vel, spec.kind);
                self.hits += 1;
                self.penalty += PYLON_PENALTY;
                self.events.push(RaceEvent::PylonBurst(at));
                if self.hits >= MAX_HITS {
                    self.phase = Phase::Disqualified(Reason::TooManyHits);
                    self.over_age = 0.0;
                    self.notice = Some(Notice { kind: NoticeKind::TooManyHits, age: 0.0, delta: None });
                    self.events.push(RaceEvent::Disqualified);
                    return;
                } else {
                    self.notice = Some(Notice { kind: NoticeKind::PylonHit, age: 0.0, delta: None });
                }
            }
        }
    }

    fn spawn_burst(&mut self, at: V3, vel: V3, kind: GateKind) {
        let accent = match kind {
            GateKind::TurnLeft | GateKind::TurnRight => [0.10, 0.52, 0.90],
            GateKind::Start | GateKind::Finish => [0.95, 0.72, 0.08],
            GateKind::Level => [0.92, 0.34, 0.05],
        };
        let white = [0.88, 0.90, 0.92];
        for i in 0..14 {
            let rx = self.rng.signed();
            let ry = self.rng.unit();
            let rz = self.rng.signed();
            let burst_vel = vel * 0.22 + v3(rx * 18.0, 4.0 + ry * 14.0, rz * 18.0);
            let color = if i % 2 == 0 { accent } else { white };
            if self.clouds.len() >= MAX_CLOUDS {
                self.clouds.remove(0);
            }
            self.clouds.push(BurstCloud {
                at: at + v3(rx * 1.2, (ry - 0.5) * 2.5, rz * 1.2),
                vel: burst_vel,
                age: 0.0,
                lasts: 1.0 + 0.8 * self.rng.unit(),
                small: 1.4,
                big: 6.5 + 3.5 * self.rng.unit() as f32,
                thick: 0.85,
                color,
                seed: self.rng.unit() as f32,
            });
        }
    }

    fn check_gate_crossing(&mut self, course: &'static Course, prev_pos: V3, cub: &Cub, land: &dyn Land, best_splits: Option<&[f64]>) {
        let Some(gate) = course.gates.get(self.next_gate) else { return };
        let [a0, r0] = gate.local(prev_pos);
        let [a1, r1] = gate.local(cub.pos);
        // Crossed the gate plane going forward (`along` from < 0 to >= 0).
        if !(a0 < 0.0 && a1 >= 0.0) {
            return;
        }
        let f = (-a0 / (a1 - a0).max(1e-9)).clamp(0.0, 1.0);
        let r_cross = r0 + (r1 - r0) * f;
        let y_cross = prev_pos.y + (cub.pos.y - prev_pos.y) * f;
        let water_y = land.height(gate.at[0], gate.at[1]);
        let above = y_cross - water_y;

        // Ignore planes crossed on an unrelated far leg; otherwise a wide miss counts as MISSED +5s so nobody gets stuck.
        let corridor = if gate.kind.is_turn() { TURN_REACH } else { 420.0 };
        if r_cross.abs() > corridor {
            return;
        }

        // Sub-tick time adjustment so crossing Start / Finish is exact to a fraction of 1/120 s.
        if gate.kind == GateKind::Start {
            self.phase = Phase::Racing;
            self.clock = (1.0 - f) * DT;
            let between = r_cross.abs() <= 0.5 * gate.width + 0.5;
            if !between {
                self.penalty += MISS_PENALTY;
                self.missed_gates += 1;
                self.notice = Some(Notice { kind: NoticeKind::Missed, age: 0.0, delta: None });
                self.events.push(RaceEvent::GateFault);
            } else if above > GATE_MAX_HEIGHT {
                self.penalty += HEIGHT_PENALTY;
                self.height_faults += 1;
                self.notice = Some(Notice { kind: NoticeKind::TooHigh, age: 0.0, delta: None });
                self.events.push(RaceEvent::GateFault);
            } else if above < GATE_MIN_HEIGHT {
                self.penalty += HEIGHT_PENALTY;
                self.height_faults += 1;
                self.notice = Some(Notice { kind: NoticeKind::TooLow, age: 0.0, delta: None });
                self.events.push(RaceEvent::GateFault);
            } else {
                self.events.push(RaceEvent::Started);
            }
            self.splits.push(self.total());
            self.next_gate += 1;
            return;
        }

        let clean = match gate.kind {
            GateKind::Level | GateKind::Finish => {
                let between = r_cross.abs() <= 0.5 * gate.width + 0.5;
                if !between {
                    self.penalty += MISS_PENALTY;
                    self.missed_gates += 1;
                    Err(NoticeKind::Missed)
                } else {
                    let mut fault: Option<NoticeKind> = None;
                    if above > GATE_MAX_HEIGHT {
                        self.penalty += HEIGHT_PENALTY;
                        self.height_faults += 1;
                        fault = Some(NoticeKind::TooHigh);
                    } else if above < GATE_MIN_HEIGHT {
                        self.penalty += HEIGHT_PENALTY;
                        self.height_faults += 1;
                        fault = Some(NoticeKind::TooLow);
                    }
                    let (_, _, bank) = cub.att.heading_pitch_bank();
                    if wrap_pi(bank).abs() > deg(BANK_LIMIT_DEG) {
                        self.penalty += BANK_PENALTY;
                        self.banked_faults += 1;
                        fault.get_or_insert(NoticeKind::Banked);
                    }
                    fault.map_or(Ok(()), Err)
                }
            }
            GateKind::TurnLeft => {
                if r_cross > 0.0 {
                    Ok(())
                } else {
                    self.penalty += MISS_PENALTY;
                    self.missed_gates += 1;
                    Err(NoticeKind::Missed)
                }
            }
            GateKind::TurnRight => {
                if r_cross < 0.0 {
                    Ok(())
                } else {
                    self.penalty += MISS_PENALTY;
                    self.missed_gates += 1;
                    Err(NoticeKind::Missed)
                }
            }
            GateKind::Start => Ok(()),
        };

        if gate.kind == GateKind::Finish {
            self.clock -= (1.0 - f) * DT;
        }
        let idx = self.next_gate;
        let now_total = self.total();
        self.splits.push(now_total);
        let delta = best_splits.and_then(|s| s.get(idx)).map(|best| now_total - *best);
        self.next_gate += 1;

        if gate.kind == GateKind::Finish {
            self.phase = Phase::Finished;
            self.over_age = 0.0;
            self.notice = Some(Notice { kind: NoticeKind::Finished, age: 0.0, delta });
            self.events.push(RaceEvent::Finished);
            return;
        }

        match clean {
            Ok(()) => {
                // Keep a just-triggered pylon-hit notice visible if the wing clipped a pylon on this same gate.
                let just_hit = self.notice.is_some_and(|n| n.kind == NoticeKind::PylonHit && n.age < 0.8);
                if !just_hit {
                    self.notice = Some(Notice { kind: NoticeKind::Clean, age: 0.0, delta });
                }
                self.events.push(RaceEvent::GateClean);
            }
            Err(kind) => {
                self.notice = Some(Notice { kind, age: 0.0, delta });
                self.events.push(RaceEvent::GateFault);
            }
        }
    }

    /// Burst puffs for the renderer, farthest first.
    pub fn puffs(&self, eye: V3, land: &dyn Land) -> Vec<Puff> {
        let mut all: Vec<Puff> = self
            .clouds
            .iter()
            .map(|c| {
                let share = (c.age / c.lasts).clamp(0.0, 1.0);
                Puff {
                    at: c.at,
                    radius: c.small + (c.big - c.small) * share.sqrt() as f32,
                    thick: c.thick * sq(1.0 - share) as f32,
                    color: c.color,
                    above: (c.at.y - land.height(c.at.x, c.at.z)).max(0.05) as f32,
                    seed: c.seed,
                    age: c.age as f32,
                    lies: c.vel.flat().heading() as f32,
                }
            })
            .collect();
        all.sort_by(|a, b| (b.at - eye).length_sq().total_cmp(&(a.at - eye).length_sq()));
        all
    }
}

/// Closest point on segment `a..b` to the vertical pylon at `pylon`, returning `Some(hit)` if it strikes.
fn segment_hits_pylon(a: V3, b: V3, pylon: [f64; 2], water_y: f64) -> Option<V3> {
    let abx = b.x - a.x;
    let abz = b.z - a.z;
    let len_sq = abx * abx + abz * abz;
    let t = if len_sq > 1e-9 {
        (((pylon[0] - a.x) * abx + (pylon[1] - a.z) * abz) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let p = a.lerp(b, t);
    let above = p.y - water_y;
    if !(0.0..=PYLON_HEIGHT + 0.6).contains(&above) {
        return None;
    }
    let dx = p.x - pylon[0];
    let dz = p.z - pylon[1];
    let r = Gate::pylon_radius(above) + HIT_PAD;
    (dx * dx + dz * dz <= r * r).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use crate::race::course::KNIK_ARM;
    use guns_core::Quat;
    use guns_flight::Atmosphere;
    use guns_flight::cub::Start;

    fn racer_at(pos: V3, heading: f64, bank: f64) -> Cub {
        let mut c = Cub::racer(Start { pos, heading, speed: 92.0, climb: 0.0, flaps: 0.0 }, V3::ZERO, Atmosphere::Temperate);
        c.att = Quat::from_heading_pitch_bank(heading, 0.0, bank);
        c
    }

    #[test]
    fn clean_banked_height_missed_and_pylon_hit_penalties_work() {
        let mut state = RaceState::new(&KNIK_ARM, 1);
        // Cross Start cleanly inside 15-25 m window.
        let g0 = &KNIK_ARM.gates[0];
        let p0 = g0.aim(0.0) - g0.forward() * 5.0;
        let p1 = g0.aim(0.0) + g0.forward() * 5.0;
        let cub = racer_at(p1, g0.heading(), 0.0);
        state.step(&KNIK_ARM, p0, &cub, &Plain, None);
        assert_eq!(state.phase, Phase::Racing);
        assert_eq!(state.next_gate, 1);
        assert_eq!(state.penalty, 0.0);

        // Cross Gate 1 banked 15 deg (past real 10 deg limit) -> +2 s banked penalty.
        let g1 = &KNIK_ARM.gates[1];
        let p0 = g1.aim(0.0) - g1.forward() * 5.0;
        let p1 = g1.aim(0.0) + g1.forward() * 5.0;
        let cub = racer_at(p1, g1.heading(), deg(15.0));
        state.step(&KNIK_ARM, p0, &cub, &Plain, None);
        assert_eq!(state.next_gate, 2);
        assert_eq!(state.banked_faults, 1);
        assert!((state.penalty - BANK_PENALTY).abs() < 1e-9);

        // Cross Gate 2 too high (28 m > 25 m) -> +2 s height penalty.
        let g2 = &KNIK_ARM.gates[2];
        let high = v3(g2.at[0], 28.0, g2.at[1]);
        let p0 = high - g2.forward() * 5.0;
        let p1 = high + g2.forward() * 5.0;
        let cub = racer_at(p1, g2.heading(), 0.0);
        state.step(&KNIK_ARM, p0, &cub, &Plain, None);
        assert_eq!(state.next_gate, 3);
        assert_eq!(state.height_faults, 1);
        assert!((state.penalty - (BANK_PENALTY + HEIGHT_PENALTY)).abs() < 1e-9);

        // Cross Gate 3 too low (11 m < 15 m) -> +2 s height penalty.
        let g3 = &KNIK_ARM.gates[3];
        let low = v3(g3.at[0], 11.0, g3.at[1]);
        let p0 = low - g3.forward() * 5.0;
        let p1 = low + g3.forward() * 5.0;
        let cub = racer_at(p1, g3.heading(), 0.0);
        state.step(&KNIK_ARM, p0, &cub, &Plain, None);
        assert_eq!(state.next_gate, 4);
        assert_eq!(state.height_faults, 2);
        assert!((state.penalty - (BANK_PENALTY + 2.0 * HEIGHT_PENALTY)).abs() < 1e-9);

        // Clip a pylon on Gate 4 with the right wingtip -> +3 s, bursts and folds!
        let g4 = &KNIK_ARM.gates[4];
        let pylon_right = g4.pylon_positions()[1].1;
        let hit_pos = v3(pylon_right[0], 18.0, pylon_right[1]) - g4.right() * 2.5;
        let cub = racer_at(hit_pos, g4.heading(), 0.0);
        state.step(&KNIK_ARM, hit_pos - g4.forward() * 2.0, &cub, &Plain, None);
        assert_eq!(state.hits, 1);
        assert!(!state.puffs(V3::ZERO, &Plain).is_empty(), "burst should spawn puffs");
        assert!(state.pylons.iter().any(|p| p.burst.is_some()));
        for _ in 0..60 {
            state.step(&KNIK_ARM, hit_pos + g4.forward() * 20.0, &racer_at(hit_pos + g4.forward() * 25.0, g4.heading(), 0.0), &Plain, None);
        }
        assert!(state.pylons.iter().any(|p| p.fold() > 0.5));
    }

    #[test]
    fn g_limits_penalize_sustained_10g_and_disqualify_over_12g() {
        let mut state = RaceState::new(&KNIK_ARM, 3);
        state.phase = Phase::Racing;
        let pos = v3(0.0, 20.0, 0.0);
        let mut cub = racer_at(pos, 0.0, 0.0);
        // Brief spike over 10 G for 0.4 s (< 0.6 s): no penalty.
        cub.g = 10.8;
        for _ in 0..48 {
            state.step(&KNIK_ARM, pos, &cub, &Plain, None);
        }
        assert_eq!(state.over_g_faults, 0);
        assert_eq!(state.penalty, 0.0);
        // Hold past 0.6 s total (another 0.3 s): +2 s penalty.
        for _ in 0..36 {
            state.step(&KNIK_ARM, pos, &cub, &Plain, None);
        }
        assert_eq!(state.over_g_faults, 1);
        assert!((state.penalty - G_PENALTY).abs() < 1e-9);
        assert_eq!(state.phase, Phase::Racing);
        // Exceed 12 G instantaneously: immediate Disqualified(OverG).
        cub.g = 12.3;
        state.step(&KNIK_ARM, pos, &cub, &Plain, None);
        assert_eq!(state.phase, Phase::Disqualified(Reason::OverG));
    }

    #[test]
    fn three_pylon_hits_ends_the_run_quickly_with_again_ready() {
        let mut state = RaceState::new(&KNIK_ARM, 2);
        state.phase = Phase::Racing;
        let specs = KNIK_ARM.pylons();
        for &p in specs.iter().take(MAX_HITS as usize) {
            let at = v3(p.at[0], 18.0, p.at[1]);
            let cub = racer_at(at, p.heading, 0.0);
            state.step(&KNIK_ARM, at - v3(0.0, 0.0, 2.0), &cub, &Plain, None);
        }
        assert_eq!(state.phase, Phase::Disqualified(Reason::TooManyHits));
        assert!(!state.ready_for_again(), "brief grace delay before AGAIN");
        let far = v3(0.0, 50.0, 0.0);
        let cub = racer_at(far, 0.0, 0.0);
        for _ in 0..60 {
            state.step(&KNIK_ARM, far, &cub, &Plain, None);
        }
        assert!(state.ready_for_again());
    }
}
