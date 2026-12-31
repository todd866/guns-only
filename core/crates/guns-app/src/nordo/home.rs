//! The flying: gentle, short and nearly by itself, because the fun is in the hands. First the one with no radio comes in
//! beside his leader; then they fly in a wide circle for as long as they talk; then down to the runway together, until
//! the leader shows that it is his, and goes round. What each of them has put down is what he thinks was said.

use super::Role;
use super::signs::Sign;
use super::talk::Said;
use crate::runway::{AIM, Runway};
use guns_core::math::{FRAC_PI_2, G0, PI, approach, atan2, cos, exp, lag, lerp, sin, smoothstep, sq, tan};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3, v3};
use guns_flight::trainer::STANDS;

/// Beside him, near enough to be read: right, up and ahead of the leader, metres. And where he begins, five hundred feet off.
pub const BESIDE: V3 = v3(9.8, -0.35, -2.6);
const OFF: f64 = 150.0;
/// The circle they talk in, its height over the runway, and how fast they go round it.
const ROUND: f64 = 14_000.0;
const HIGH: f64 = 1_150.0;
const TALKS_AT: f64 = 130.0;
/// Down the slope: how steeply, how fast, and how far out it begins, metres.
const SLOPE: f64 = 3.0;
const LANDS_AT: f64 = 68.0;
const OUT: f64 = 2_500.0;
/// The leader lets him go at about this height, or it is done for him: two hundred feet.
const LETS_GO: f64 = 62.0;
/// From the middle of the trainer to its belly.
const BELLY: f64 = 0.92;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leg {
    /// Coming in. He may not until the leader has rocked his wings.
    Joining(f64),
    Beside,
    /// Down the slope together.
    Down,
    /// The one with no radio goes on alone.
    Alone,
    /// On the ground, for so long.
    Rolled(f64),
}

/// What one jet has put down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Down {
    pub gear: f32,
    pub flaps: f32,
    pub brake: f32,
}

#[derive(Clone, Debug)]
pub struct Home {
    pub leg: Leg,
    runway: Runway,
    /// How far round the circle.
    round: f64,
    /// Metres past the threshold, for the leader and for the one who lands.
    pub along: [f64; 2],
    /// How far each of them has pushed himself to one side and up, and how fast, metres.
    push: [[f64; 2]; 2],
    going: [[f64; 2]; 2],
    bank: [f64; 2],
    pitch: f64,
    /// Height of the one who lands over the runway, his wheels or not, and his speed.
    height: f64,
    speed: f64,
    /// Seconds since the leader turned away.
    away: f64,
    down: [Down; 2],
    wants: [Down; 2],
    /// The leader has shown him the runway.
    shown: bool,
    pub time: f64,
}

impl Home {
    pub fn new(runway: Runway, seed: u64) -> Home {
        Home {
            leg: Leg::Joining(0.0),
            runway,
            round: (seed % 7) as f64 * 0.9,
            along: [-OUT; 2],
            push: [[0.0; 2]; 2],
            going: [[0.0; 2]; 2],
            bank: [0.0; 2],
            pitch: 0.0,
            height: 0.0,
            speed: LANDS_AT,
            away: 0.0,
            down: Default::default(),
            wants: Default::default(),
            shown: false,
            time: 0.0,
        }
    }

    /// How high the leader is over the runway, and the one who lands over what he will touch with.
    pub fn high(&self) -> f64 {
        self.slope(self.along[1])
    }
    pub fn high_of_him(&self) -> f64 {
        self.height - STANDS
    }
    pub fn speed_of(&self, who: Role) -> f64 {
        match self.leg {
            Leg::Joining(_) | Leg::Beside => TALKS_AT,
            Leg::Down => LANDS_AT,
            _ => [self.speed, 85.0][who],
        }
    }
    /// Back in the air, for a last look at what was said.
    pub fn beside_again(&mut self) {
        (self.leg, self.push, self.going, self.bank) = (Leg::Beside, Default::default(), Default::default(), Default::default());
    }
    /// He is on the ground, and it has gone on long enough.
    pub fn is_over(&self) -> bool {
        matches!(self.leg, Leg::Rolled(t) if t > 7.0 || self.speed < 6.0 && t > 3.0)
    }
    pub fn landed(&self) -> bool {
        matches!(self.leg, Leg::Rolled(_))
    }
    pub fn wheels(&self, who: Role) -> bool {
        self.wants[who].gear > 0.0
    }

    /// Each of them puts down what he thinks it was.
    pub fn both(&mut self, thinks: [Said; 2]) {
        for (who, said) in thinks.into_iter().enumerate() {
            let w = &mut self.wants[who];
            match said {
                Said::Sign(Sign::Gear) => w.gear = 1.0,
                Said::Sign(Sign::Flaps) => w.flaps = 1.0,
                Said::Sign(Sign::SpeedBrake) => w.brake = 1.0,
                _ => {}
            }
        }
    }

    /// They have said all there is to say.
    pub fn go_down(&mut self) {
        // Whoever was told of the wheels has done what he thought. If nobody was, both know that it is time.
        if !self.wants.iter().any(|w| w.gear > 0.0) {
            self.wants.iter_mut().for_each(|w| w.gear = 1.0);
        }
        // Some time has gone by.
        self.down = self.wants;
        (self.leg, self.along) = (Leg::Down, [-OUT; 2]);
        (self.push, self.going, self.bank) = ([[0.0; 2]; 2], [[0.0; 2]; 2], [0.0; 2]);
        // He comes down a little below his leader, and has to come up level before the end.
        self.push[0][1] = -2.4;
    }

    /// The leader shows him the runway, and turns away.
    pub fn show(&mut self) {
        self.shown |= self.leg == Leg::Down && self.slope(self.along[1]) < 120.0;
    }
    pub fn may_show(&self) -> bool {
        self.leg == Leg::Down && !self.shown && self.slope(self.along[1]) < 120.0
    }

    fn slope(&self, along: f64) -> f64 {
        ((AIM - along) * tan(deg(SLOPE))).max(0.0)
    }

    /// One tick, with each one's stick: right and up, -1..1.
    pub fn step(&mut self, sticks: [[f64; 2]; 2]) {
        self.time += DT;
        for (down, want) in self.down.iter_mut().zip(self.wants) {
            let go = |x: &mut f32, to: f32, seconds: f64| *x = approach((*x).into(), to.into(), DT / seconds) as f32;
            go(&mut down.gear, want.gear, 2.6);
            go(&mut down.flaps, want.flaps, 2.2);
            go(&mut down.brake, want.brake, 1.2);
        }
        let flying = !self.landed();
        for (who, stick) in sticks.iter().enumerate() {
            // The help brings him back to his place when he lets go.
            let home = if self.leg == Leg::Alone || self.landed() { 0.9 } else { 0.35 };
            for (k, &axis) in stick.iter().enumerate() {
                let reach = [6.0, 3.0][k];
                let to = (axis * 3.2 - self.push[who][k] * home).clamp(-3.0, 3.0);
                let to = if self.push[who][k].abs() > reach && to * self.push[who][k] > 0.0 { 0.0 } else { to };
                self.going[who][k] += (to - self.going[who][k]) * lag(DT, 0.45);
                self.push[who][k] += self.going[who][k] * DT;
            }
            let bank = if flying { deg(5.0) * self.going[who][0] } else { 0.0 };
            self.bank[who] += (bank - self.bank[who]) * lag(DT, 0.25);
        }
        match self.leg {
            Leg::Joining(off) => {
                self.round += TALKS_AT / ROUND * DT;
                // He waits for the wings, and then comes in, quicker if he pushes.
                let may = self.time > 4.2;
                let quick = lerp(26.0, 44.0, (-sticks[0][0]).clamp(0.0, 1.0)).min(1.5 + 0.75 * (OFF - off)) * smoothstep(self.time, 4.2, 6.0);
                let off = off + if may { quick * DT } else { 0.0 };
                self.leg = if OFF - off < 0.3 { Leg::Beside } else { Leg::Joining(off) };
            }
            Leg::Beside => self.round += TALKS_AT / ROUND * DT,
            Leg::Down => {
                self.along.iter_mut().for_each(|a| *a += LANDS_AT * DT);
                let high = self.slope(self.along[1]);
                self.shown |= high < LETS_GO;
                if self.shown && high < 105.0 {
                    self.height = self.slope(self.along[0] + BESIDE.z) + self.push[0][1] + BESIDE.y;
                    self.push[0][0] += BESIDE.x + self.push[1][0];
                    (self.leg, self.away) = (Leg::Alone, 0.0);
                }
            }
            Leg::Alone | Leg::Rolled(_) => self.alone(),
        }
    }

    fn alone(&mut self) {
        self.away += DT;
        self.along[1] += lerp(LANDS_AT, 105.0, smoothstep(self.away, 0.0, 14.0)) * DT;
        self.along[0] += self.speed * DT;
        let stands = lerp(BELLY, STANDS, f64::from(self.down[0].gear));
        if let Leg::Rolled(t) = &mut self.leg {
            *t += DT;
            // On its wheels it rolls. On its belly it does not roll.
            self.speed = approach(self.speed, 0.0, if self.wants[0].gear > 0.0 { 3.4 } else { 8.5 } * DT);
            self.pitch = approach(self.pitch, 0.0, 0.05 * DT);
            self.height = approach(self.height, stands, 1.2 * DT);
            return;
        }
        // Down the slope, and then rounded off just over the ground.
        let over = self.height - stands;
        let sink = LANDS_AT * tan(deg(SLOPE));
        let down = sink.min(0.45 + 0.42 * over);
        self.height -= down * DT;
        self.pitch += (deg(lerp(6.5, 1.5, smoothstep(over, 1.0, 14.0))) - self.pitch) * lag(DT, 0.8);
        self.speed = approach(self.speed, 58.0, if over < 12.0 { 1.6 * DT } else { 0.0 });
        if over < 0.03 {
            self.leg = Leg::Rolled(0.0);
        }
    }

    pub fn down(&self, who: Role) -> Down {
        self.down[who]
    }

    /// Where the two of them are: the one with no radio, and his leader. `land` says how high the ground is.
    pub fn places(&self) -> [(V3, Quat); 2] {
        let beside = |lead: (V3, Quat), more: V3| (lead.0 + lead.1.rotate(BESIDE + more), lead.1);
        match self.leg {
            Leg::Joining(_) | Leg::Beside => {
                let middle = self.runway.point(self.runway.length * 0.5, 0.0);
                let out = V3::from_heading(self.round, 0.0);
                let pos = middle + out * ROUND + V3::UP * HIGH;
                let turn = atan2(sq(TALKS_AT) / (G0 * ROUND), 1.0);
                // He rocks his wings, twice each way.
                let rocks = if (1.0..3.8).contains(&self.time) { deg(16.0) * sin((self.time - 1.0) / 2.8 * 4.0 * PI) } else { 0.0 };
                let heading = self.round + FRAC_PI_2;
                let level = Quat::from_heading_pitch_bank(heading, deg(2.5), turn);
                let lead = (pos, Quat::from_heading_pitch_bank(heading, deg(2.5), turn + rocks + self.bank[1]));
                let off = if let Leg::Joining(off) = self.leg { OFF - off } else { 0.0 };
                let (at, _) = beside((pos, level), v3(off, -0.06 * off, -0.55 * off));
                [(at, Quat::from_heading_pitch_bank(heading - 0.12 * smoothstep(off, 2.0, 40.0), deg(2.5), turn + self.bank[0] - deg(9.0) * smoothstep(off, 1.0, 60.0) * smoothstep(OFF - off, 0.5, 20.0))), lead]
            }
            Leg::Down => {
                let place = |who: Role, right: f64, up: f64, back: f64| {
                    let along = self.along[who] + back;
                    let pos = self.runway.point(along, right) + V3::UP * (self.slope(along) + up);
                    (pos, Quat::from_heading_pitch_bank(self.runway.heading, deg(3.0), self.bank[who]))
                };
                let [mine, his] = self.push;
                [place(0, BESIDE.x + mine[0] + his[0], BESIDE.y + mine[1], BESIDE.z), place(1, his[0], 0.0, 0.0)]
            }
            Leg::Alone | Leg::Rolled(_) => {
                let r = &self.runway;
                let me = (r.point(self.along[0] + BESIDE.z, self.push[0][0]) + V3::UP * self.height, Quat::from_heading_pitch_bank(r.heading, self.pitch + deg(1.5) * f64::from(u8::from(!self.landed())), self.bank[0]));
                // He goes up and away to the left, with whatever he has hanging out.
                let t = self.away;
                let turn = deg(24.0) * smoothstep(t, 0.4, 2.4) * smoothstep(t, 9.0, 6.5);
                let level = self.slope(self.along[1] - LANDS_AT * t);
                // Harder at first, and then straight on.
                let (bends, on) = ((t - 0.9).clamp(0.0, 7.0), (t - 7.9).max(0.0));
                let aside = self.push[1][0] - 1.9 * sq(bends) - 3.8 * 7.0 * on;
                let up = level.max(LETS_GO * 0.6) + 6.5 * (t - 1.2).max(0.0) - 3.0 * exp(-sq(t - 1.4)) * smoothstep(t, 0.0, 1.2);
                let heading = r.heading - atan2(3.8 * bends, LANDS_AT);
                [me, (r.point(self.along[1], aside) + V3::UP * up, Quat::from_heading_pitch_bank(heading, deg(6.0) * smoothstep(t, 0.8, 2.5) * cos(turn) + deg(2.0), -turn))]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Runway = Runway { threshold: V3::ZERO, heading: 0.6, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 };

    /// Flies it to the end with nobody's hands on anything. Returns the biggest step of the one who lands, metres a second.
    fn fly(wants: [Said; 2]) -> (Home, f64) {
        let mut h = Home::new(HOME, 1);
        while h.leg != Leg::Beside {
            h.step([[0.0; 2]; 2]);
            assert!(h.time < 30.0, "{:?}", h.leg);
        }
        h.both(wants);
        (0..600).for_each(|_| h.step([[0.0; 2]; 2]));
        h.go_down();
        let (from, mut last, mut most) = (h.time, h.places(), 0.0f64);
        while !h.is_over() {
            h.step([[0.0; 2]; 2]);
            let now = h.places();
            for who in 0..2 {
                most = most.max((now[who].0 - last[who].0).length() / DT);
            }
            assert!((now[0].0 - now[1].0).length() > 8.0, "{:?} {:?}", h.leg, now);
            last = now;
            assert!(h.time - from < 90.0, "{:?} {}", h.leg, h.height);
        }
        assert!((25.0..75.0).contains(&(h.time - from)), "{}", h.time - from);
        (h, most)
    }

    #[test]
    fn it_comes_down_on_its_wheels_or_on_its_belly_and_nothing_jumps() {
        let (gear, brake) = (Said::Sign(Sign::Gear), Said::Sign(Sign::SpeedBrake));
        let (h, most) = fly([gear, gear]);
        assert!((h.height - STANDS).abs() < 0.05 && most < 130.0, "{} {most}", h.height);
        let at = h.runway.place(h.places()[0].0);
        assert!((0.0..1_800.0).contains(&at.along) && at.cross.abs() < 12.0, "{at:?}");
        let (h, most) = fly([brake, gear]);
        assert!((h.height - BELLY).abs() < 0.05 && most < 130.0 && !h.wheels(0) && h.wheels(1));
        // Nobody spoke of the wheels, so both see to them.
        let (h, _) = fly([brake, brake]);
        assert!(h.wheels(0) && h.wheels(1));
    }
}
