//! Playful trackside comedy for the drone race:
//! 1. Tiny RC car flips a full-size truck by driving right underneath it.
//! 2. Buggy's roof bath tub showers snowballs backwards over followers when hit or landing hard.
//! 3. Stubborn geese waddle across the track and indignantly flap clear at the last second (never hurt).
//! 4. All crowd telephones track every crash, and the last racer to finish gets the longest cheer.
//!
//! (The calm newspaper-reading sofa passenger is mounted directly on the pickup bed sofa in `derby_machines.rs`.)
use super::course::Course;
use super::drones::{MAX_RACERS, RacerInfo};
use crate::land::Land;
use guns_core::math::{G0, TAU, atan2, cos, sin, sq};
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Puff, Shape};

/// One physical snowball thrown backwards from the Buggy's roof bath tub.
#[derive(Clone, Copy, Debug)]
pub struct Snowball {
    pub owner: usize,
    pub pos: V3,
    pub vel: V3,
    pub ticks_left: u16,
}

/// One stubborn goose waddling across the pond-to-barn track who only flaps out of the way at the last second.
#[derive(Clone, Copy, Debug)]
pub struct TrackGoose {
    pub track_s: f64,
    pub base_y: f64,
    pub off: f64,
    pub dir: f64,
    pub speed: f64,
    pub heading: f64,
    pub pos: V3,
    pub lift: f64,
    pub flap: f64,
    pub startled: u16,
    pub phase: f64,
}

/// State of all playful derby gags for one race.
#[derive(Clone, Debug, Default)]
pub struct Funny {
    pub snowballs: Vec<Snowball>,
    pub geese: Vec<TrackGoose>,
    /// Per-racer cooldown (ticks) before `TinyRc` can flip the same truck again.
    pub rc_flip_cooldown: [u16; MAX_RACERS],
    /// Count of hilarious RC-under-truck flips in this race.
    pub rc_flips: u32,
    /// Count of buggy bath-tub snowball volleys thrown in this race.
    pub snowball_volleys: u32,
    /// Count of snowball hits on following racers.
    pub snowball_hits: u32,
    /// Last crash/knock world position & remaining ticks so ALL crowd phones follow it!
    pub crash_focus: Option<(V3, u16)>,
    /// Remaining ticks of the extra-long cheer awarded to the very last racer to finish (6 s).
    pub last_cheer_ticks: u16,
    /// True once the last-place cheer has been triggered for this race.
    pub last_cheer_fired: bool,
    /// True on the tick a goose flaps indignantly out of a racer's path (triggers a gentle honk).
    pub goose_honk_cue: bool,
}

impl Funny {
    pub fn lay(course: &Course, land: &dyn Land) -> Self {
        let mut geese = Vec::with_capacity(4);
        // Four stubborn geese waddling single-file across the Pond-to-Barn stretch!
        for (i, &(d, off0, dir)) in [
            (154.0_f64, -3.5_f64, 1.0_f64),
            (158.0, -0.5, 1.0),
            (162.0, 2.5, -1.0),
            (166.0, 4.8, -1.0),
        ]
        .iter()
        .enumerate()
        {
            let s = course.circuit.wrap(course.grid_s + d);
            let ([x, z], h) = course.circuit.offset_at(s, off0);
            let y = land.height(x, z);
            geese.push(TrackGoose {
                track_s: s,
                base_y: y,
                off: off0,
                dir,
                speed: 0.72 + 0.08 * i as f64,
                heading: h + dir * core::f64::consts::FRAC_PI_2,
                pos: v3(x, y, z),
                lift: 0.0,
                flap: 0.0,
                startled: 0,
                phase: i as f64 * 1.37,
            });
        }
        Self { geese, ..Default::default() }
    }

    pub fn reset(&mut self) {
        self.snowballs.clear();
        self.rc_flip_cooldown = [0; MAX_RACERS];
        self.rc_flips = 0;
        self.snowball_volleys = 0;
        self.snowball_hits = 0;
        self.crash_focus = None;
        self.last_cheer_ticks = 0;
        self.last_cheer_fired = false;
        self.goose_honk_cue = false;
        for g in &mut self.geese {
            g.lift = 0.0;
            g.startled = 0;
        }
    }

    /// Record a visible crash/knock so all crowd phones turn toward it for 3.5 seconds!
    pub fn note_crash(&mut self, at: V3) {
        self.crash_focus = Some((at, 420));
    }

    /// Launch a 6-snowball volley backwards from the Buggy's roof bath tub when hit or landing hard!
    pub fn launch_buggy_snowballs(&mut self, owner: usize, tub_pos: V3, fwd: V3, right: V3, buggy_vel: V3, seed: u32) {
        self.snowball_volleys = self.snowball_volleys.saturating_add(1);
        for k in 0..6u32 {
            let h = seed.wrapping_mul(2_654_435_761).wrapping_add(k * 747_796_405);
            let spread = (k as f64 - 2.5) * 1.35 + (f64::from(h & 0xFF) / 255.0 - 0.5) * 0.6;
            let back = 7.5 + f64::from((h >> 8) & 0xFF) / 255.0 * 5.0;
            let up = 3.8 + f64::from((h >> 16) & 0xFF) / 255.0 * 2.6;
            let vel = buggy_vel * 0.35 - fwd * back + right * spread + V3::UP * up;
            self.snowballs.push(Snowball {
                owner,
                pos: tub_pos + right * (spread * 0.08) + V3::UP * 0.15,
                vel,
                ticks_left: 240,
            });
        }
        // Cap total live snowballs so bursts stay tidy.
        if self.snowballs.len() > 30 {
            let drop = self.snowballs.len() - 30;
            self.snowballs.drain(0..drop);
        }
    }

    /// Step snowballs, stubborn track geese, crash phone focus, and cooldowns.
    /// Returns per-racer snowball hit seeds (`Some(seed)`) to apply a brief frosty dusting!
    pub fn step(
        &mut self,
        course: &Course,
        racers: &[RacerInfo; MAX_RACERS],
        clock: f64,
    ) -> [Option<u32>; MAX_RACERS] {
        for cd in &mut self.rc_flip_cooldown {
            *cd = cd.saturating_sub(1);
        }
        if let Some((at, rem)) = self.crash_focus {
            self.crash_focus = if rem > 1 { Some((at, rem - 1)) } else { None };
        }
        self.last_cheer_ticks = self.last_cheer_ticks.saturating_sub(1);
        self.goose_honk_cue = false;

        // 1. Step airborne snowballs and check hits against following racers.
        let mut hits = [None; MAX_RACERS];
        let mut i = 0;
        while i < self.snowballs.len() {
            let sb = &mut self.snowballs[i];
            sb.ticks_left = sb.ticks_left.saturating_sub(1);
            sb.vel.y -= G0 * DT;
            sb.pos += sb.vel * DT;
            let mut remove = sb.ticks_left == 0 || sb.pos.y < course.base_y - 4.0;
            if !remove {
                for (id, r) in racers.iter().enumerate() {
                    if !r.active || id == sb.owner {
                        continue;
                    }
                    let d2 = (r.pos + V3::UP * 0.6 - sb.pos).length_sq();
                    if d2 < sq(2.35) {
                        hits[id] = Some((sb.ticks_left as u32).wrapping_mul(1009) ^ (id as u32 * 97));
                        self.snowball_hits = self.snowball_hits.saturating_add(1);
                        remove = true;
                        break;
                    }
                }
            }
            if remove {
                self.snowballs.swap_remove(i);
            } else {
                i += 1;
            }
        }

        // 2. Step stubborn track geese: waddle across the track, indignantly hop/flap clear right
        //    before any car arrives (never hurt!), then settle right back down onto the track.
        for g in &mut self.geese {
            let ([gx, gz], th) = course.circuit.offset_at(g.track_s, g.off);
            let mut closest_d2 = sq(8.5);
            let mut nearest_car: Option<V3> = None;
            for r in racers {
                if !r.active {
                    continue;
                }
                let d2 = sq(r.pos.x - gx) + sq(r.pos.z - gz);
                if d2 < closest_d2 {
                    closest_d2 = d2;
                    nearest_car = Some(r.pos);
                }
            }
            if let Some(cp) = nearest_car {
                if g.startled == 0 {
                    self.goose_honk_cue = true;
                }
                g.startled = 90; // 0.75 s indignant flutter
                let want_lift = 1.85 + 0.25 * sin(clock * 14.0 + g.phase);
                g.lift += (want_lift - g.lift) * (DT * 10.0).min(1.0);
                g.flap = (g.flap + DT * 18.0).rem_euclid(TAU);
                // Hop slightly out of the car's line without leaving the track area.
                let away = atan2(gx - cp.x, gz - cp.z);
                g.heading = away;
                g.off = (g.off + g.dir * 2.2 * DT).clamp(-6.8, 6.8);
            } else if g.startled > 0 {
                g.startled -= 1;
                g.lift = (g.lift - 2.4 * DT).max(0.0);
                g.flap = (g.flap + DT * 14.0).rem_euclid(TAU);
            } else {
                g.lift = (g.lift - 3.0 * DT).max(0.0);
                g.off += g.dir * g.speed * DT;
                if g.off > 6.2 {
                    g.off = 6.2;
                    g.dir = -1.0;
                } else if g.off < -6.2 {
                    g.off = -6.2;
                    g.dir = 1.0;
                }
                g.heading = th + g.dir * core::f64::consts::FRAC_PI_2;
            }
            let ([nx, nz], _) = course.circuit.offset_at(g.track_s, g.off);
            g.pos = v3(nx, g.base_y + g.lift, nz);
        }

        hits
    }

    /// Draw the stubborn track geese (`Shape::SnowGoose` in winter, `Shape::Goose` in summer).
    pub fn draw_bodies(&self, eye: V3, snowy: bool, clock: f64, out: &mut Vec<Body>) {
        let shape = if snowy { Shape::SnowGoose } else { Shape::Goose };
        for g in &self.geese {
            if (g.pos - eye).length_sq() > sq(260.0) {
                continue;
            }
            let waddle_bank = if g.lift < 0.1 { 0.12 * sin(clock * 7.5 + g.phase) } else { 0.0 };
            let pitch = if g.lift > 0.15 { 0.22 } else { 0.0 };
            out.push(Body {
                shape,
                at: g.pos,
                turn: Quat::from_heading_pitch_bank(g.heading, pitch, waddle_bank),
                scale: 1.15,
                tint: [1.0; 3],
                pose: [if g.lift > 0.1 { sin(g.flap) as f32 } else { 0.0 }, 0.0, 0.0, 0.0],
                vel: V3::ZERO,
            });
        }
    }

    /// Draw airborne white snowballs thrown from the Buggy's roof bath tub.
    pub fn draw_puffs(&self, eye: V3, out: &mut Vec<Puff>) {
        for (i, sb) in self.snowballs.iter().enumerate() {
            if (sb.pos - eye).length_sq() > sq(200.0) {
                continue;
            }
            // Crisp round snowball core
            out.push(Puff {
                at: sb.pos,
                radius: 0.22,
                thick: 0.96,
                color: [0.95, 0.98, 1.0],
                above: 0.6,
                seed: (i as f32 * 0.17).fract(),
                age: 0.05,
                lies: 0.0,
            });
            // Powder trail right behind the snowball
            out.push(Puff {
                at: sb.pos - sb.vel.unit_or(V3::FORWARD) * 0.28,
                radius: 0.16,
                thick: 0.55,
                color: [0.88, 0.93, 0.98],
                above: 0.5,
                seed: (i as f32 * 0.31 + 0.2).fract(),
                age: 0.25,
                lies: 0.0,
            });
        }
    }
}

/// Check if a tiny RC car is zipping directly underneath a full-size truck; if so, return `true`
/// so the truck gets a hilarious playful single-turn barrel roll while the RC shoots cleanly under!
pub fn rc_under_truck(rc_pos: V3, rc_vel: V3, truck_pos: V3, truck_vel: V3) -> bool {
    let flat_d2 = (rc_pos - truck_pos).flat().length_sq();
    let rel_speed = (rc_vel - truck_vel).flat().length();
    flat_d2 < sq(1.65) && rel_speed > 1.2
}

/// Check if a flying/splashing snow goose is currently visible near a position (useful for tests/camera).
pub fn goose_waddling_distance(g: &TrackGoose) -> f64 {
    cos(g.phase) * 0.0 + g.off.abs()
}
