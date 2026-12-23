//! A computer that flies one round by itself. It has no other way in than anybody has: once a tick it looks at where its drone is
//! and gives back an [`Ask`]. It keeps to a line through [`WAY`], as fast as it can and still turn at the next corner.

use super::course::{RESUME, WAY};
use super::room::Room;
use super::Flown;
use guns_core::math::wrap_pi;
use guns_core::{V3, v3};
use guns_flight::quad::{Ask, FAST};

/// How much of its speed it uses, and the seconds that it takes with that. The test keeps the two together.
pub const PACES: [(f64, f64); 5] = [(0.32, 41.6), (0.42, 33.2), (0.56, 26.9), (0.75, 22.2), (1.0, 20.7)];

#[derive(Clone, Copy, Debug)]
pub struct Racer {
    /// Which of the places on the way it is going to.
    to: usize,
    pace: f64,
}

impl Racer {
    pub fn new(pace: f64) -> Racer {
        Racer { to: 0, pace }
    }
    /// One that is a little quicker than somebody's best, or the slowest.
    pub fn against(best: Option<f64>) -> Racer {
        let (pace, _) = best.map_or(PACES[0], |best| PACES.into_iter().find(|(_, takes)| *takes < best).unwrap_or(PACES[PACES.len() - 1]));
        Racer::new(pace)
    }

    /// It has broken, and is back where this part begins.
    pub fn resume(&mut self, part: usize) {
        self.to = RESUME[part.min(3)];
    }

    /// `lands` is where it comes down, in the room's own metres.
    pub fn ask(&mut self, own: &Flown, room: &Room, lands: V3) -> Ask {
        let here = room.own(own.quad.pos);
        if self.to == 0 && here.y < lands.y + 0.4 {
            // Clear of the chest before anything else.
            return Ask::Go { right: 0.0, ahead: 0.0, climb: 0.8, turn: 0.0 };
        }
        let place = |k: usize| if k + 1 < WAY.len() { WAY[k] } else { lands + V3::UP * 0.8 };
        let last = self.to + 1 == WAY.len();
        let to = place(self.to) - here;
        let near = to.length();
        // Between the doors there is no room to be thrown wide.
        let gap = self.to < 2;
        if !last && near < if gap { 0.35 } else { 0.45 + 0.09 * own.quad.vel.length() } {
            self.to += 1;
        }
        // Slow enough at the corner to come round it, and to a stop at the end.
        let corner = if last { 0.0 } else {
            let next = (place(self.to + 1) - place(self.to)).unit();
            if gap { 1.5 } else { 1.6 + 6.0 * to.unit_or(next).dot(next).max(0.0) }
        };
        let fast = (corner * corner + 9.0 * near).sqrt().min(0.95 * FAST) * self.pace.max(if last { 0.6 } else { 0.0 });
        // Along the line from the last place to this one, and back to it if it has been thrown wide.
        let from = if self.to == 0 { here } else { place(self.to - 1) };
        let line = place(self.to) - from;
        let long = line.length().max(1e-6);
        let on = (here - from).dot(line) / long + 0.5 + 0.22 * own.quad.vel.length();
        let aim = from + line * (on / long).clamp(0.0, 1.0) - here;
        let mut want = aim.unit_or(V3::ZERO) * fast.min(2.6 * near + corner);
        let beside = to.flat().length();
        if last && beside < 0.25 {
            want.y = -0.7;
        }
        let q = &own.quad;
        let along = V3::from_heading(q.heading(), 0.0);
        let go = room.att.rotate(want) * (1.0 / FAST);
        let off = wrap_pi(go.heading() - q.heading());
        let turn = if beside > 0.8 { (1.6 * off).clamp(-1.0, 1.0) } else { 0.0 };
        // Over the chest what is asked for is down, and at no other time is that quite nothing.
        Ask::Go { right: go.dot(v3(along.z, 0.0, -along.x)), ahead: go.dot(along), climb: (0.30 * want.y).clamp(-1.0, 1.0), turn }
    }
}
