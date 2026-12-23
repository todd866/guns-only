//! Driving a jet about an airfield: the line to follow, and how twenty-five tonnes on three wheels answer.
//!
//! It is heavy and does everything late. A touch of power, and a while later it moves; the nose wheel turns
//! it, less the faster it goes; and the brakes work on the main wheels, so that a stamp on them puts the nose
//! down on its one leg.

use crate::runway::standing;
use guns_core::frame::TaxiFrame;
use guns_core::math::{G0, approach, atan2, sin, sq, tan, wrap_pi};
use guns_core::units::{KT, deg};
use guns_core::{DT, Quat, V3, v3};
use guns_flight::{Jet, steady_wind};
use std::sync::Arc;

/// A line on the ground to taxi along, with its corners rounded.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    points: Vec<[f64; 2]>,
    /// Metres along to each point.
    along: Vec<f64>,
    /// Metres from the beginning that are runway, where nobody dawdles.
    pub runway: f64,
}

/// Radius of the corners, metres.
const CORNER: f64 = 30.0;
/// Metres of tarmac each side of the line.
const HALF_WIDTH: f64 = 9.5;

fn between(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(b[0] - a[0]) + sq(b[1] - a[1])).sqrt()
}

impl Path {
    /// Through these places, east and north. The first `runway` metres are along a runway.
    pub fn new(corners: &[[f64; 2]], runway: f64) -> Path {
        let mut points = vec![corners[0]];
        for k in 1..corners.len() - 1 {
            let (before, here, after) = (corners[k - 1], corners[k], corners[k + 1]);
            let cut = CORNER.min(0.45 * apart(before, here)).min(0.45 * apart(here, after));
            let (from, to) = (between(here, before, cut / apart(here, before)), between(here, after, cut / apart(here, after)));
            // A curve that leaves one line and meets the other without a kink.
            points.extend((0..=8).map(|i| {
                let t = f64::from(i) / 8.0;
                between(between(from, here, t), between(here, to, t), t)
            }));
        }
        points.extend(corners.last());
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + apart(pair[0], pair[1]));
        }
        Path { points, along, runway }
    }

    pub fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// Place and compass heading, so many metres along.
    pub fn at(&self, along: f64) -> ([f64; 2], f64) {
        let k = self.along.partition_point(|a| *a <= along).clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let share = (along - self.along[k - 1]) / (self.along[k] - self.along[k - 1]).max(1e-9);
        (between(a, b, share), atan2(b[0] - a[0], b[1] - a[1]))
    }

    /// How far along the nearest place to this is, and how far right of the line this lies. Only places near
    /// `about` are looked at, because a line may come back past itself.
    pub fn nearest(&self, p: [f64; 2], about: Option<f64>) -> (f64, f64) {
        let mut best = (f64::MAX, 0.0, 0.0);
        for k in 1..self.points.len() {
            if about.is_some_and(|s| self.along[k] < s - 40.0 || self.along[k - 1] > s + 40.0) {
                continue;
            }
            let (a, b) = (self.points[k - 1], self.points[k]);
            let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let long = (sq(d[0]) + sq(d[1])).max(1e-9);
            let t = ((q[0] * d[0] + q[1] * d[1]) / long).clamp(0.0, 1.0);
            let away = apart(p, between(a, b, t));
            if away < best.0 {
                let right = (q[0] * d[1] - q[1] * d[0]) / long.sqrt();
                best = (away, self.along[k - 1] + t * long.sqrt(), right.signum() * away);
            }
        }
        (best.1, best.2)
    }

    /// Fastest anybody should go here, m/s: slowly round corners, in time for the next one, and briskly along a
    /// runway.
    pub fn pace(&self, along: f64) -> f64 {
        const CORNERING: f64 = 9.0 * KT;
        /// Slowing down that nobody notices, m/s2.
        const EASY: f64 = 0.7;
        let straight = if along < self.runway { 26.0 } else { 20.0 * KT };
        let far = sq(straight) / (2.0 * EASY);
        let mut ahead = 0.0;
        while ahead < far {
            let turn = wrap_pi(self.at(along + ahead + 8.0).1 - self.at((along + ahead - 4.0).max(0.0)).1).abs();
            if turn > deg(8.0) {
                return straight.min((sq(CORNERING) + 2.0 * EASY * ahead).sqrt());
            }
            ahead += if ahead < 60.0 { 6.0 } else { 25.0 };
        }
        straight
    }
}

/// Feet and hands on the ground: power and brakes 0..1, and steering -1 left..1 right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub go: f64,
    pub brake: f64,
    pub steer: f64,
    /// Keep to the line when nobody steers, and to a sensible speed.
    pub help: bool,
}

/// The player's jet on a taxiway.
#[derive(Clone, Debug, PartialEq)]
pub struct Taxi {
    pub path: Arc<Path>,
    pub along: f64,
    right: f64,
    speed: f64,
    heading: f64,
    wheel: f64,
    /// Nose down on its leg, radians, and how fast that changes.
    dip: f64,
    dipping: f64,
    deepest: f64,
    gap: Option<f64>,
    held: bool,
    /// The parking brake is on.
    parked: bool,
    /// Seconds on the grass.
    grass: f64,
    /// How often he has been pulled out of it.
    pulled_out: u32,
}

/// Share of full dry power that a hard push gives here. More would blow people over.
const PUSH: f64 = 0.14;
const ROLLING: f64 = 0.016;
const BRAKES: f64 = 0.36;
/// Nose wheel to main wheels, metres. From the model.
const WHEELBASE: f64 = 6.0;
/// Room left behind whoever is in front when both have stopped, metres between middles.
pub const ROOM: f64 = 34.0;

impl Taxi {
    /// Standing so far along a line, facing along it.
    pub fn standing(path: Arc<Path>, along: f64) -> Taxi {
        let heading = path.at(along).1;
        Taxi {
            path,
            along,
            right: 0.0,
            speed: 0.0,
            heading,
            wheel: 0.0,
            dip: 0.0,
            dipping: 0.0,
            deepest: 0.0,
            gap: None,
            held: false,
            parked: true,
            grass: 0.0,
            pulled_out: 0,
        }
    }

    /// Already moving, off a runway.
    pub fn rolling(path: Arc<Path>, along: f64, jet: &Jet) -> Taxi {
        let (heading, speed) = (jet.att.forward().heading(), jet.vel.length());
        Taxi { heading, speed, parked: false, ..Taxi::standing(path, along) }
    }

    /// At the end of the line and facing down it.
    pub fn arrived(&self) -> bool {
        self.path.length() - self.along < 6.0 && wrap_pi(self.path.at(self.along).1 - self.heading).abs() < deg(6.0)
    }

    /// One tick. `gap` is metres to whoever is ahead, middle to middle; `hold` that everybody has been told to
    /// stand still. Neither takes anybody's hands off the controls: the brakes come on by themselves only to
    /// keep the jet from running into something.
    pub fn step(&mut self, jet: &mut Jet, drive: &Drive, gap: Option<f64>, hold: bool, ground: f64) {
        (self.gap, self.held) = (gap, hold);
        let on_grass = self.right.abs() > HALF_WIDTH;
        jet.run_engines(drive.go.clamp(0.0, 1.0) * PUSH);

        // What has to be stopped for, and how hard that is by now.
        let left = gap.map_or(f64::MAX, |g| g - ROOM).min(self.path.length() - self.along);
        let room = left.max(0.1);
        let must = if room < 1e6 { sq(self.speed) / (2.0 * room) } else { 0.0 };
        // Idling engines are enough to roll. The parking brake comes off with the first push or the first tap on the
        // brakes, and with help it goes on again whenever he has stopped.
        if drive.go > 0.05 || drive.brake > 0.5 && !drive.help {
            self.parked = false;
        } else if drive.help && self.speed == 0.0 {
            self.parked = true;
        }
        let mut brake = if self.parked { 1.0 } else { drive.brake.clamp(0.0, 1.0) };
        if left < 1.0 {
            brake = 1.0;
        } else if must > 0.9 {
            brake = brake.max((must * 1.15 / (BRAKES * G0)).min(1.0));
        }
        if drive.help {
            let over = self.speed - self.path.pace(self.along);
            brake = brake.max((0.12 * over).clamp(0.0, 0.35));
        }
        let push = jet.thrust / jet.mass;
        let drag = G0 * (ROLLING + BRAKES * brake + if on_grass { 0.28 } else { 0.0 });
        let before = self.speed;
        self.speed = if before == 0.0 && push < drag { 0.0 } else { (before + (push - drag) * DT).max(0.0) };
        let slowing = (before - self.speed) / DT;

        // The nose on its leg: a weight on a spring, which a stamp sets swinging.
        let sink = deg(0.75) * slowing.max(0.0);
        self.dipping += ((sink - self.dip) * 38.0 - self.dipping * 5.0) * DT;
        self.dip += self.dipping * DT;
        self.deepest = self.deepest.max(self.dip);

        // The nose wheel, which goes less far over the faster it rolls.
        let most = atan2(WHEELBASE * 2.0, sq(self.speed).max(2.0)).min(deg(48.0));
        let wanted = if drive.steer.abs() > 0.05 {
            drive.steer * most
        } else if drive.help {
            let ahead = 7.0 + 0.8 * self.speed;
            let (to, _) = self.path.at((self.along + ahead).min(self.path.length() + 5.0));
            let round = wrap_pi(atan2(to[0] - jet.pos.x, to[1] - jet.pos.z) - self.heading);
            atan2(2.0 * WHEELBASE * sin(round), ahead).clamp(-most, most)
        } else {
            0.0
        };
        self.wheel = approach(self.wheel, wanted, deg(45.0) * DT);
        self.heading += self.speed * tan(self.wheel) / WHEELBASE * DT;

        let way = V3::from_heading(self.heading, 0.0);
        jet.vel = way * self.speed;
        jet.pos += jet.vel * DT;
        (self.along, self.right) = self.path.nearest([jet.pos.x, jet.pos.z], Some(self.along));

        // Off the edge it sinks in and stays, until somebody comes with a tractor.
        self.grass = if on_grass { self.grass + DT } else { 0.0 };
        if self.grass > 4.0 {
            let ([east, north], heading) = self.path.at(self.along);
            (jet.pos.x, jet.pos.z, self.heading) = (east, north, heading);
            (self.right, self.speed, self.wheel, self.grass) = (0.0, 0.0, 0.0, 0.0);
            self.pulled_out += 1;
        }
        jet.pos.y = ground + standing(0.0) - 0.4 * sin(self.dip);
        jet.att = Quat::from_heading_pitch_bank(self.heading, -self.dip, 0.0);
        jet.settle(steady_wind(jet.pos));
    }

    /// `ground` is the height under the wheels.
    pub fn frame(&self, ground: f64) -> TaxiFrame {
        let line = core::array::from_fn(|k| {
            let [east, north] = self.path.at((self.along + 14.0 + 7.0 * k as f64).min(self.path.length())).0;
            v3(east, ground, north)
        });
        TaxiFrame {
            on: true,
            left: self.path.length() - self.along,
            off_line: self.right,
            gap: self.gap,
            held: self.held,
            nose_down: self.dip,
            hardest: self.deepest,
            on_grass: self.right.abs() > HALF_WIDTH,
            pulled_out: self.pulled_out,
            line,
        }
    }
}

/// Speed of somebody who follows whoever is ahead at a decent distance: a well-worn law from the study of
/// road traffic, which starts late, bunches up and never touches. `gap` is metres between middles.
pub fn follow(speed: f64, pace: f64, gap: Option<(f64, f64)>) -> f64 {
    const PULL: f64 = 0.7;
    const EASE: f64 = 1.3;
    /// Seconds he likes to be behind.
    const BEHIND: f64 = 2.6;
    let free = 1.0 - if pace > 0.1 { sq(sq(speed / pace)) } else { sq(1.0 + speed) };
    let close = gap.map_or(0.0, |(gap, his)| {
        let wanted = ROOM + 8.0 + (speed * BEHIND + speed * (speed - his) / (2.0 * (PULL * EASE).sqrt())).max(0.0);
        sq(wanted / gap.max(1.0))
    });
    (speed + (PULL * (free - close)).max(-3.5) * DT).max(0.0)
}

/// Out from a stand to the beginning of the runway, and back to it from the far end.
#[derive(Clone, Debug)]
pub struct Ways {
    pub out: Arc<Path>,
    pub back: Arc<Path>,
    /// The same after a landing from the other end, where somebody has laid it out.
    pub other_back: Option<Arc<Path>>,
}

impl Ways {
    /// The way back for somebody on the runway here, facing this way, and how far along it he is. There is none
    /// from another runway.
    pub fn back_from(&self, at: V3, heading: f64) -> Option<(Arc<Path>, f64)> {
        [Some(&self.back), self.other_back.as_ref()].into_iter().flatten().find_map(|path| {
            let (along, aside) = path.nearest([at.x, at.z], None);
            let turn = wrap_pi(heading - path.at(along).1).abs();
            (aside.abs() < 60.0 && turn < deg(60.0)).then(|| (path.clone(), along))
        })
    }
}

/// Position on wheels, for something with nothing but a place on a line.
pub fn on_wheels([east, north]: [f64; 2], ground: f64, heading: f64, dip: f64) -> (V3, Quat) {
    (v3(east, ground + standing(0.0), north), Quat::from_heading_pitch_bank(heading, -dip, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::math::cos;

    fn bent() -> Path {
        Path::new(&[[0.0, 0.0], [0.0, 200.0], [100.0, 200.0]], 0.0)
    }

    #[test]
    fn a_line_knows_where_you_are_on_it_and_which_side() {
        let p = bent();
        assert!((p.at(50.0).0[1] - 50.0).abs() < 1e-9 && p.at(50.0).1.abs() < 1e-9);
        let (along, right) = p.nearest([3.0, 80.0], None);
        assert!((along - 80.0).abs() < 1e-9 && (right - 3.0).abs() < 1e-9);
        // East along the second leg, left of the line is north.
        assert!(p.nearest([70.0, 202.0], None).1 < 0.0);
        assert!(p.length() < 300.0 && p.length() > 285.0);
        assert!(p.pace(178.0) < 5.0 && p.pace(60.0) > 9.0 && cos(p.at(p.length()).1).abs() < 1e-6);
    }
}
