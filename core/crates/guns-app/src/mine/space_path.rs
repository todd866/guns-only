//! What flies a pod by itself along a set path: for timing a machine nobody is at, and for pictures. It is a line of places
//! to aim for, each with a speed, and a steady hand that points the nose at the next of them and keeps to the speed. It leans
//! away from the rock when that is near or in the way, so that it comes through the tunnel and round the cavern without a
//! touch. It asks the pod only what a hand on a pad could.

use crate::mine::rock::Rock;
use crate::mine::ship::{Input, Ship};
use crate::mine::table::space as n;
use guns_core::math::atan2;
use guns_core::{DT, V3};

/// A place to aim for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub at: V3,
    /// How fast to go as it comes up to it, easing toward the next leg's speed, m/s.
    pub speed: f64,
    /// How far short of it to be slowing down, metres. The last place on a path is arrived at; so is one that waits.
    pub slow: f64,
    /// Which way to keep over the nose. There is no up, but a path looks better the right way round.
    pub over: V3,
    /// It comes to a stop here and looks on toward the next place for so many seconds. Nothing, to pass straight through.
    pub wait: f64,
    /// What the place is called, for whoever keeps a picture of each of them. Nothing, for the ones in between.
    pub name: &'static str,
}

/// The rock nearer than this begins to be leaned away from, metres.
const NEAR: f64 = 60.0;
/// How hard it leans: as a share of how far the next place is.
const LEAN: f64 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub struct Pilot {
    pub way: Vec<Way>,
    /// Which place it is aiming for.
    pub at: usize,
    /// Seconds to sit still at the beginning and look.
    pub look: f64,
    /// Seconds still to wait where it has come to a stop.
    resting: f64,
    /// Where it set out from toward the place it is aiming for.
    from: V3,
}

impl Pilot {
    /// The path: round the great ship, out far to see the whole rock, back low over the ground to the mouth of the tunnel,
    /// down it, round the cavern, out again the same way, and home beside the ship. The places with names are the ones a
    /// picture is kept of.
    pub fn path(rock: &Rock, moored: V3, begin: V3, look: V3) -> Pilot {
        let (mouth, out) = (rock.mouth, rock.mouth_out);
        let level = look.reject(out).unit_or(V3::FORWARD);
        let (on, side) = (-level, out.cross(level));
        // Over the rock's surface, wherever the ground is there: `high` metres above it.
        let over = |at: V3, high: f64| at.unit() * (rock.surface(at.unit()) + high);
        let down = |far: f64| rock.bores.iter().rev().find(|b| b.far <= far).map_or(mouth, |b| b.at + b.along * (far - b.far));
        let (hub, wide) = (rock.cavern, rock.field(rock.cavern, 0.0).min(250.0));
        let there = (hub - mouth).unit();
        let round = there.cross(V3::UP).unit_or(V3::RIGHT);
        let through = |far: f64, speed: f64| Way { at: down(far), speed, slow: 40.0, over: out, wait: 0.0, name: "" };
        let stop = |at: V3, speed: f64, slow: f64, name: &'static str| Way { at, speed, slow, over: out, wait: n::LOOK_ROUND, name };
        let pass = |at: V3, speed: f64, slow: f64| Way { at, speed, slow, over: out, wait: 0.0, name: "" };
        // Down the tunnel and back: a place to aim for every few bends' worth of its own length, so that the way from one to
        // the next is always in its air.
        let mut way = vec![
            // Round the great ship.
            pass(moored + look * 90.0 + out * 50.0, 25.0, 60.0),
            pass(moored - look * 110.0 + out * 30.0, 30.0, 60.0),
            pass(moored + side * 130.0, 30.0, 60.0),
            // Far off, to look back at the whole rock.
            stop(moored.unit() * n::FAR_OFF, n::OPEN, 2_500.0, "far"),
            // Back down, and low over the ground to the mouth.
            pass(over(moored - out * 400.0, 500.0), 300.0, 1_500.0),
            stop(over(mouth - on * n::LOW_BACK, n::LOW_OVER), 110.0, 260.0, "low"),
            // At the mouth, and in.
            stop(mouth + out * n::MOUTH_OFF, n::HAULAGE * 0.8, 200.0, "mouth"),
            pass(mouth - out * 30.0, 30.0, 60.0),
        ];
        way.extend([120.0, 200.0, 280.0, 350.0].map(|far| through(far, n::HAULAGE * 0.8)));
        way.push(stop(down(n::TUNNEL_AT), n::HAULAGE * 0.8, 90.0, "tunnel"));
        way.extend([470.0, 540.0, 610.0, 680.0].map(|far| through(far, n::HAULAGE * 0.8)));
        // Into the cavern, and round it.
        way.push(stop(hub - there * (wide * 0.55), n::CAVERN * 0.3, 150.0, "cavern"));
        way.extend([
            pass(hub + round * (wide * 0.45) - there * (wide * 0.1), 120.0, 150.0),
            pass(hub + round * (wide * 0.2) + there * (wide * 0.45), 120.0, 150.0),
            pass(hub - round * (wide * 0.45) + there * (wide * 0.2), 120.0, 150.0),
            pass(down(740.0), 60.0, 120.0),
        ]);
        // Out again.
        way.extend([670.0, 600.0, 530.0, 460.0, 390.0, 320.0, 250.0, 180.0, 110.0].map(|far| through(far, n::HAULAGE * 0.8)));
        way.extend([
            pass(mouth + out * 130.0, 50.0, 80.0),
            pass(mouth + out * 420.0, 70.0, 150.0),
            pass(moored + out * 90.0 + look * 60.0, 30.0, 80.0),
            // Home: where he began, looking at the ship.
            Way { at: begin, speed: 0.0, slow: 150.0, over: out, wait: 0.0, name: "home" },
        ]);
        Pilot { look: n::LOOK_FIRST, resting: 0.0, from: moored, at: 0, way }
    }

    /// What it asks of the pod this tick. Each place is passed through, not arrived at: the speed eases toward the next
    /// leg's as it comes up, and no faster is asked than the rock ahead allows.
    pub fn steer(&mut self, rock: &Rock, ship: &Ship) -> Input {
        if self.look > 0.0 {
            return Input::default();
        }
        let last_one = self.way.len() - 1;
        let speed = ship.vel.length();
        if self.resting > 0.0 {
            // Standing at a place, looking on to the next.
            self.resting -= DT;
            if self.resting <= 0.0 {
                (self.from, self.at) = (self.way[self.at].at, (self.at + 1).min(last_one));
            }
            let here = self.way[self.at];
            let (yaw, pitch, roll) = self.aim(rock, ship, self.way[(self.at + 1).min(last_one)].at, here.over);
            return Input { yaw, pitch, roll, brake: f64::from(speed > 0.3), ..Default::default() };
        }
        let mut here = self.way[self.at];
        if here.wait > 0.0 && (here.at - ship.pos).length() < n::ARRIVE {
            self.resting = here.wait;
            return Input { brake: 1.0, ..Default::default() };
        }
        // Reached, or gone past the plane it set out toward it across and most of the way there: on to the next. One place
        // at a time, so that a line of them is never stepped over at once.
        let leg = (here.at - self.from).length();
        let reach = if here.wait > 0.0 { n::ARRIVE } else { (speed * 0.8).max(n::ARRIVE) };
        if self.at < last_one {
            let to = here.at - ship.pos;
            let far = to.length();
            let past = (ship.pos - here.at).dot(here.at - self.from) > 0.0 && far < 0.6 * leg;
            if far < reach || past {
                (self.from, self.at) = (here.at, self.at + 1);
                here = self.way[self.at];
            }
        }
        let (yaw, pitch, roll) = self.aim(rock, ship, here.at, here.over);
        let far = (here.at - ship.pos).length();
        let stop = (2.0 * crate::mine::table::ship::AHEAD_PUSH * (far - n::ARRIVE).max(0.0)).sqrt();
        let last = self.at == last_one;
        let want = if last {
            stop
        } else {
            let next = self.way[self.at + 1].speed;
            here.speed.min(next + 60.0 * (far / 150.0).min(1.0)).min(stop.max(next))
        };
        Input {
            // Never all of a trigger: the computer's own hold on what is ahead is left to do its work.
            thrust: if speed < want - 3.0 { n::SELF_THRUST } else { 0.0 },
            // At the end of the path it comes to a full stop, and does not drift the last few metres for ever.
            brake: if speed > want + 6.0 || last && far < 2.0 * n::ARRIVE && speed > 0.2 { 1.0 } else { 0.0 },
            yaw,
            pitch,
            roll,
            ..Default::default()
        }
    }

    /// The nose toward `to`: where it is in the pod's own right, up and ahead, leaned away from the rock where that is near
    /// or in the way. And rolled so that `over` is above the nose.
    fn aim(&self, rock: &Rock, ship: &Ship, to: V3, over: V3) -> (f64, f64, f64) {
        let there = to - ship.pos;
        let far = there.length();
        let mut want = there;
        if far > 1e-6 {
            // Near the surface it is pushed off it, all the more the nearer it is.
            let gap = rock.field(ship.pos, 0.0);
            if gap < NEAR {
                let share = (1.0 - gap / NEAR).max(0.0);
                want += rock.out(ship.pos) * (far * LEAN * share * share);
            }
            // And if the straight way is blocked, toward whatever is open.
            if let Some(clear) = rock.ahead(ship.pos, there * (1.0 / far)).filter(|clear| *clear < (0.45 * far).min(n::BLOCKED)) {
                let share = 1.0 - clear / (0.45 * far).min(n::BLOCKED);
                want += rock.out(ship.pos + ship.att.forward() * clear * 0.5) * (far * 2.0 * share * share);
            }
        }
        let own = ship.att.unrotate(want);
        let (yaw, pitch) = (atan2(own.x, own.z), atan2(own.y, (own.x * own.x + own.z * own.z).sqrt()));
        let (fwd, up) = (ship.att.forward(), ship.att.up());
        let keep = over.reject(fwd);
        let roll = if keep.length_sq() > 1e-6 { atan2(up.cross(keep).dot(fwd), up.dot(keep)) } else { 0.0 };
        ((yaw * n::STEADY).clamp(-1.0, 1.0), (pitch * n::STEADY).clamp(-1.0, 1.0), (-roll * 1.5).clamp(-1.0, 1.0))
    }

    /// Once a tick: the moment of looking first.
    pub fn tick(&mut self) {
        self.look = (self.look - DT).max(0.0);
    }

    /// How far along the path it is, 0..1.
    pub fn gone(&self) -> f64 {
        self.at as f64 / (self.way.len() - 1).max(1) as f64
    }

    /// The next place with a name that it has not yet come to: what it is called, how far off it is, and whether it is
    /// standing there now. Nothing, once the last of them has been passed.
    pub fn coming(&self, at: V3) -> Option<(&'static str, f64, bool)> {
        let here = self.way[self.at.min(self.way.len() - 1)];
        (!here.name.is_empty()).then(|| (here.name, (here.at - at).length(), self.resting > 0.0))
    }

    /// Plain-word label for the leg currently being flown, for timing reports.
    pub fn zone(&self) -> &'static str {
        if self.look > 0.0 {
            return "start";
        }
        if self.at + 1 >= self.way.len() {
            return "home";
        }
        match self.at {
            0..=2 => "ship",
            3 => "far",
            4..=5 => "low",
            6..=7 => "mouth",
            8..=16 => "tunnel",
            17..=21 => "cavern",
            _ => "return",
        }
    }

    /// True once the pod has returned to `home` and come to rest.
    pub fn finished(&self, pos: V3, speed: f64) -> bool {
        self.at + 1 >= self.way.len() && (self.way[self.way.len() - 1].at - pos).length() < 20.0 && speed < 1.0
    }
}
