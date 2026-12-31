//! Autonomous pilots for the mine and asteroid space: peaceful ore-hauling mining drones on fixed loops, and hostile
//! patrols / computer pilots in three grades from [`table::pilot::GRADES`].

use crate::mine::level::Level;
use crate::mine::ship::Input;
use crate::mine::table::pilot as n;
use guns_core::math::{atan2, cos};
use guns_core::{DT, Quat, Rng, V3};

/// How sharp a computer pilot is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Novice = 0,
    Regular = 1,
    Ace = 2,
}

/// Peaceful industrial mining drone hauling ore along a closed waypoint loop.
#[derive(Clone, Debug)]
pub struct MiningDrone {
    pub pos: V3,
    pub att: Quat,
    pub vel: V3,
    pub route: Vec<V3>,
    pub at: usize,
    pub speed: f64,
    pub carrying_ore: bool,
}

impl MiningDrone {
    pub fn new(route: Vec<V3>, start: usize, speed: f64) -> MiningDrone {
        let len = route.len().max(1);
        let at = start % len;
        let pos = route.get(at).copied().unwrap_or(V3::ZERO);
        let next = route.get((at + 1) % len).copied().unwrap_or(pos + V3::FORWARD);
        let fwd = (next - pos).unit_or(V3::FORWARD);
        let up = if fwd.y.abs() > 0.9 { V3::RIGHT } else { V3::UP };
        MiningDrone { pos, att: Quat::look(fwd, up), vel: V3::ZERO, route, at: (at + 1) % len, speed, carrying_ore: at.is_multiple_of(2) }
    }

    /// Advance one fixed tick along the closed route.
    pub fn step(&mut self) {
        if self.route.len() < 2 {
            return;
        }
        let target = self.route[self.at];
        let to = target - self.pos;
        let dist = to.length();
        if dist < 6.0 {
            self.at = (self.at + 1) % self.route.len();
            self.carrying_ore = self.at < self.route.len() / 2;
        }
        let dir = to.unit_or(self.att.forward());
        let want_vel = dir * self.speed;
        self.vel = self.vel.lerp(want_vel, (1.4 * DT).min(1.0));
        self.pos += self.vel * DT;
        let up = if dir.y.abs() > 0.92 { V3::RIGHT } else { V3::UP };
        let want_att = Quat::look(dir, up);
        self.att = self.att.nlerp(want_att, (2.0 * DT).min(1.0));
    }
}

/// Computer pilot state for a pod or hostile patrol drone.
#[derive(Clone, Debug)]
pub struct Pilot {
    pub grade: Grade,
    rng: Rng,
    noticed: f64,
    last_seen: Option<V3>,
    blind: f64,
}

impl Pilot {
    pub fn new(grade: Grade, seed: u64, seat: u64) -> Pilot {
        Pilot { grade, rng: Rng::stream(seed, "mine_pilot", seat), noticed: 0.0, last_seen: None, blind: n::REMEMBERS }
    }

    /// Steer and optionally fire in the room-graph [`Level`].
    #[allow(clippy::too_many_arguments)]
    pub fn steer_in_level(
        &mut self,
        level: &Level,
        own_cell: usize,
        own_pos: V3,
        own_att: Quat,
        target_cell: usize,
        target_pos: V3,
        target_vel: V3,
    ) -> Input {
        let spec = &n::GRADES[self.grade as usize];
        let to = target_pos - own_pos;
        let dist = to.length().max(0.01);
        let fwd = own_att.forward();
        let in_cone = to.dot(fwd) / dist >= cos(n::HALF_VIEW);
        let sees = in_cone && level.line_clear(own_pos, target_pos);
        if sees {
            self.noticed += DT;
            self.last_seen = Some(target_pos);
            self.blind = 0.0;
        } else {
            self.noticed = 0.0;
            self.blind += DT;
            if self.blind >= n::REMEMBERS {
                self.last_seen = None;
            }
        }
        let aim = if sees {
            let lead_t = (dist / 50.0).min(1.5) * spec.leads;
            target_pos + target_vel * lead_t
        } else if let Some(last) = self.last_seen {
            last
        } else {
            let next_room = level.step_toward(own_cell, target_cell);
            level.cells[next_room].centre()
        };
        let local = own_att.unrotate((aim - own_pos).unit_or(fwd));
        let yaw = atan2(local.x, local.z).clamp(-1.0, 1.0);
        let pitch = atan2(local.y, (local.x * local.x + local.z * local.z).sqrt().max(1e-4)).clamp(-1.0, 1.0);
        let err = self.rng.signed() * spec.wide * (core::f64::consts::PI / 180.0);
        let off = fwd.angle_to((aim - own_pos).unit_or(fwd));
        let fire = sees && self.noticed >= spec.notices && (off + err.abs()) <= n::WILL_FIRE && dist < 80.0;
        Input { thrust: spec.pace, yaw, pitch, fire, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mining_drone_loops_cleanly_and_pilots_lead_and_fire() {
        let mut drone = MiningDrone::new(vec![V3::ZERO, V3::FORWARD * 40.0, V3::RIGHT * 40.0], 0, 10.0);
        let p0 = drone.pos;
        for _ in 0..600 {
            drone.step();
        }
        assert!((drone.pos - p0).length() > 1.0 && drone.pos.length() < 60.0);

        let lvl = Level::standard();
        let mut p = Pilot::new(Grade::Ace, 9, 1);
        let mut fired = false;
        for _ in 0..120 {
            let inp = p.steer_in_level(&lvl, 0, lvl.cells[0].centre(), Quat::IDENTITY, 0, lvl.cells[0].centre() + V3::FORWARD * 8.0, V3::ZERO);
            fired |= inp.fire;
        }
        assert!(fired, "Ace pilot should notice and fire at a clear target ahead");
    }
}
