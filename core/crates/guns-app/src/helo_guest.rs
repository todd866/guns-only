//! Someone who has never flown before, with the help on: pushes the stick toward the place, lets go when
//! over it, and holds the trigger to go down. For demonstrations, pictures and tests.

use crate::helo::{Ask, HeloFlight, Job};
use crate::land::Land;
use guns_core::math::wrap_pi;
use guns_core::V3;
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::winch::BOOM;
use guns_flight::helo::{self, STANDS, hands};

#[derive(Clone, Copy, Debug, Default)]
pub struct Guest {
    /// Over the place, and going down or winching.
    near: bool,
}

impl Guest {
    pub fn ask(&mut self, flight: &HeloFlight, land: &dyn Land) -> Ask {
        let Some(goal) = flight.goal(land) else { return Ask::Sticks(helo::Ask { cruise: Some(38.0), ..Default::default() }, 0.0) };
        let h = &flight.helo;
        let winching = matches!(flight.sortie().job, Job::Winch { .. });
        if flight.stage() == Stage::Done {
            return Ask::Sticks(helo::Ask { climb: if winching { 0.0 } else { -1.0 }, ..Default::default() }, -1.0);
        }
        let boom = if winching { h.att.rotate(BOOM).flat() } else { V3::ZERO };
        let ship = flight.sortie().ship.filter(|_| !winching).map_or(V3::ZERO, |s| s.at(flight.time()).vel.flat());
        let off = (goal - boom - h.pos).flat();
        let away = off.length();
        // A hook has to be put into someone's hands; wheels only have to be on the circle.
        let (stay, come) = if winching { (1.6, 0.8) } else { (2.8, 1.3) };
        let slow = (h.vel.flat() - ship).length() < 0.7;
        self.near = if self.near { away < stay } else { away < come && slow };
        let heading = h.att.heading_pitch_bank().0;
        let nose = V3::from_heading(heading, 0.0);
        let (ahead, right) = (off.dot(nose), off.dot(V3::UP.cross(nose)));
        // Fast while it is far, and slower all the way in.
        let speed = |x: f64| x.signum() * (0.16 * x.abs()).max((0.45 * x.abs()).min(0.9)).min((1.1 * x.abs()).sqrt()).min(32.0);
        let push = |x: f64, full: f64| if x.abs() < 0.3 { 0.0 } else { (speed(x) / full).clamp(-1.0, 1.0) };
        let turn = if away > 35.0 { wrap_pi(off.heading() - heading) * 1.2 } else if ship.length() > 1.0 { wrap_pi(ship.heading() - heading) } else { 0.0 };
        let high = if winching { 13.0 } else { (6.0 + 0.10 * away).clamp(9.0, 45.0) };
        // Never below the trees or the hangar on the way in.
        let over = (0..8).map(|i| { let p = h.pos + off * (i as f64 / 7.0); land.height(p.x, p.z) }).fold(f64::MIN, f64::max);
        let ground = if flight.sortie().ship.is_some() { goal.y } else if away > 12.0 { over } else { goal.y };
        let up = ground + STANDS + high - h.pos.y;
        let working = flight.stage() == Stage::Working;
        let (pitch, roll) = if self.near || working { (0.0, 0.0) } else { (-push(ahead, if ahead > 0.0 { hands::EASY_AHEAD } else { 8.0 }), push(right, 11.0)) };
        let climb = if winching && working { 0.0 } else if !winching && (self.near || working) { -1.0 } else if up.abs() < 0.8 { 0.0 } else { (up * 0.12).clamp(-1.0, 1.0) };
        let run = if working { -1.0 } else if winching && away < 4.0 && h.vel.length() < 2.5 { 1.0 } else { 0.0 };
        Ask::Sticks(helo::Ask { pitch, roll, yaw: turn.clamp(-1.0, 1.0), climb, ..Default::default() }, run)
    }
}
