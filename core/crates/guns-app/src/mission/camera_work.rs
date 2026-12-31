//! Somebody on a hill following a jet through a long lens. They see it late, guess where it is going,
//! swing after it and zoom as well as hands can, and hold the shutter down. What they get is what a
//! flight deserves: nothing here knows whether the picture will be good.

use crate::land::Land;
use guns_core::math::{lag, lerp, tan};
use guns_core::{DT, JetFrame, Quat, V3};
use guns_render::Camera;
use std::collections::VecDeque;

/// The jet and the camera at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Snap {
    pub jet: JetFrame,
    /// Seconds since the flight began.
    pub time: f64,
    /// Where the camera points, and how it is swinging, rad/s about each axis of the world.
    pub aim: V3,
    pub spin: V3,
    /// Height of what the lens takes in, radians.
    pub fov: f64,
    /// The shutter went.
    pub taken: bool,
}

#[derive(Clone, Debug)]
pub struct Photographer {
    pub eye: V3,
    /// What they look at when there is no jet.
    other: V3,
    aim: V3,
    spin: V3,
    /// Their idea of how the jet is moving across the view, which lags behind the truth.
    guess: V3,
    fov: f64,
    /// Seconds the jet has been in plain sight.
    seen: f64,
    clear: bool,
    tick: u32,
    pub tape: VecDeque<Snap>,
    pub nearest: f64,
    /// Seconds since it was nearest.
    since: f64,
}

/// A 100 to 600 mm lens on film 24 mm high.
const WIDEST: f64 = 0.2389;
const LONGEST: f64 = 0.03999;
/// Width of a photograph against its height, as the photographer frames it.
pub const SHAPE: f64 = 1.5;
/// Length of the aircraft, and how much of the width of the picture they try to fill with it.
const LONG: f64 = crate::shape::LENGTH;
const FILL: f64 = 0.64;
/// How late the hands are, seconds.
const LATE: f64 = 0.17;
/// Seconds from first sight to the first picture.
const READY: f64 = 0.8;
/// The furthest that is worth a picture, metres.
const WORTH: f64 = 1_300.0;
/// Snaps a second, and how many of them to a picture.
const EVERY: u32 = 4;
const BURST: u32 = 3;
/// Half a minute.
const TAPE: usize = 900;

impl Photographer {
    pub fn new(eye: V3, other: V3) -> Photographer {
        let aim = (other - eye).unit_or(V3::FORWARD);
        Photographer {
            eye,
            other,
            aim,
            spin: V3::ZERO,
            guess: V3::ZERO,
            fov: 0.09,
            seen: 0.0,
            clear: false,
            tick: 0,
            tape: VecDeque::with_capacity(TAPE + 1),
            nearest: f64::MAX,
            since: 0.0,
        }
    }

    pub fn stand(&mut self, eye: V3, other: V3) {
        (self.eye, self.other) = (eye, other);
    }

    /// Ready for the next pass, in the same place.
    pub fn begin(&mut self) {
        *self = Photographer::new(self.eye, self.other);
    }

    pub fn step(&mut self, jet: &JetFrame, time: f64, land: &dyn Land) {
        self.tick += 1;
        let to = jet.pos - self.eye;
        let away = to.length().max(1.0);
        let way = to / away;
        if away < self.nearest {
            (self.nearest, self.since) = (away, 0.0);
        } else {
            self.since += DT;
        }
        if self.tick % 12 == 1 {
            self.clear = away < 5_000.0 && in_sight(self.eye, jet.pos, land);
        }
        self.seen = if self.clear { self.seen + DT } else { (self.seen - 2.0 * DT).max(0.0) };

        let following = self.seen > 0.35;
        let (target, rate, wide) = if following {
            // Metres across the view for each second, over metres away.
            (way, way.cross(jet.vel) / away, (LONG / away / FILL / SHAPE).clamp(LONGEST, WIDEST))
        } else {
            ((self.other - self.eye).unit_or(V3::FORWARD), V3::ZERO, 0.055)
        };
        self.guess = self.guess.lerp(rate, lag(DT, LATE));
        let off = self.aim.cross(target);
        let wanted = (self.guess + off * if following { 6.5 } else { 2.0 }).clamp_length(2.1);
        self.spin += (wanted - self.spin).clamp_length(9.0 * DT);
        // The cross product of two of our left-handed axes turns the first into the second.
        self.aim = (self.aim + self.spin.cross(self.aim) * DT).unit_or(self.aim);
        self.fov = lerp(self.fov, wide, lag(DT, 0.22));

        if away < 3_500.0 && self.tick.is_multiple_of(EVERY) {
            let taken = self.seen > READY && away < WORTH && off.length() < self.fov && self.tick.is_multiple_of(EVERY * BURST);
            if self.tape.len() == TAPE {
                self.tape.pop_front();
            }
            self.tape.push_back(Snap { jet: *jet, time, aim: self.aim, spin: self.spin, fov: self.fov, taken });
        }
    }

    /// The jet has been and gone.
    pub fn has_been(&self) -> bool {
        self.nearest < 2_500.0 && self.since > 2.6
    }

    /// A picture of whatever else there is, for when the jet was in none.
    pub fn instead(&self, jet: &JetFrame, time: f64) -> Snap {
        let to = self.other - self.eye;
        // Far enough to one side of the middle to look like an accident.
        let aim = Quat::look(to, V3::UP).rotate(V3 { x: 0.012, y: 0.010, z: 1.0 }).unit();
        Snap { jet: *jet, time, aim, spin: V3::ZERO, fov: (2.6 / to.length().max(8.0)).clamp(LONGEST, WIDEST), taken: true }
    }
}

/// Whether the land lets one see the other.
fn in_sight(eye: V3, jet: V3, land: &dyn Land) -> bool {
    // Closer together near the eye, where the edge of the hill is.
    (1..24).map(|i| i as f64 / 24.0).map(|t| eye.lerp(jet, t * t)).all(|p| land.height(p.x, p.z) < p.y + 0.5)
}

/// Share of a second that the shutter is open. Slow for a jet, and what a good panning shot is made of.
const SHUTTER: f64 = 1.0 / 250.0;
/// Radius of the front of the lens, metres.
const GLASS: f64 = 0.045;
/// Nothing nearer than this is drawn: the photographer and the tripod are there too.
const NEAR: f64 = 3.5;
/// Exposures in one photograph.
pub const EXPOSURES: u32 = 48;

impl Snap {
    /// The camera for an ordinary picture of this moment.
    pub fn camera(&self, eye: V3) -> Camera {
        Camera { eye, att: Quat::look(self.aim, V3::UP), fov_y: self.fov, near: NEAR }
    }

    /// One of the many instants and places on the lens that a photograph is made of: the camera, the jet and
    /// the time. `size` is that of the picture, in pixels.
    pub fn exposure(&self, eye: V3, number: u32, size: (u32, u32)) -> (Camera, JetFrame, f64) {
        // Evenly spread in every direction at once, however many there are: Roberts' sequence.
        let spread = |step: f64| ((f64::from(number) + 0.5) * step).fract();
        let (when, x, y) = (spread(0.754_877_666), spread(0.569_840_291), spread(0.819_172_513));
        let (round, out) = (spread(0.671_043_607) * core::f64::consts::TAU, spread(0.450_333_9).sqrt());
        let after = (when - 0.5) * SHUTTER;
        let mut jet = self.jet;
        jet.pos += jet.vel * after;
        let turn = jet.rates * after;
        // Roll is anticlockwise about Z in these axes, and pitch up is backwards about X.
        jet.att = (jet.att * Quat::from_axis_angle(V3::FORWARD, -turn.x) * Quat::from_axis_angle(V3::RIGHT, -turn.y) * Quat::from_axis_angle(V3::UP, turn.z)).normalized();

        let aim = (self.aim + self.spin.cross(self.aim) * after).unit();
        let level = Quat::look(aim, V3::UP);
        // Pixels' own width, so that edges come out clean.
        let pixel = 2.0 * tan(self.fov * 0.5) / f64::from(size.1.max(1));
        let aim = aim + level.right() * ((x - 0.5) * pixel) + level.up() * ((y - 0.5) * pixel);
        let (s, c) = guns_core::math::sin_cos(round);
        let glass = (level.right() * c + level.up() * s) * (out * GLASS);
        // Whatever is as far off as the jet stays where it is on the picture.
        let focus = if self.sharp_on_jet() { (jet.pos - eye).length() } else { 26.0 };
        let camera = Camera { eye: eye + glass, att: Quat::look(aim * focus - glass, V3::UP), fov_y: self.fov, near: NEAR };
        (camera, jet, self.time + after)
    }

    /// The lens is focused on the jet when it is anywhere near the picture.
    fn sharp_on_jet(&self) -> bool {
        self.spin != V3::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Plain;
    use guns_core::v3;

    fn pass(away: f64, speed: f64) -> Photographer {
        let mut p = Photographer::new(v3(0.0, 40.0, 0.0), v3(20.0, 38.0, 10.0));
        let att = Quat::look(V3::FORWARD, V3::UP);
        for i in 0..120 * 24 {
            let t = i as f64 * DT;
            let jet = JetFrame { pos: v3(away, 30.0, -12.0 * speed + speed * t), vel: V3::FORWARD * speed, att, ..Default::default() };
            p.step(&jet, t, &Plain);
        }
        p
    }

    #[test]
    fn a_fair_pass_stays_in_the_picture() {
        let p = pass(400.0, 220.0);
        assert!(p.has_been() && (p.nearest - 400.0).abs() < 2.0);
        let taken: Vec<_> = p.tape.iter().filter(|s| s.taken).collect();
        assert!(taken.len() > 40, "{}", taken.len());
        for s in taken.iter().filter(|s| (s.jet.pos - p.eye).length() < 600.0) {
            let (x, y) = s.camera(p.eye).project(SHAPE, s.jet.pos).unwrap();
            assert!(x.abs() < 0.35 && y.abs() < 0.35, "{x} {y}");
        }
    }

    #[test]
    fn very_close_and_fast_is_more_than_hands_can_follow() {
        let p = pass(45.0, 260.0);
        let near = p.tape.iter().filter(|s| (s.jet.pos - p.eye).length() < 60.0);
        assert!(near.clone().count() > 0);
        assert!(near.filter(|s| s.taken).all(|s| s.camera(p.eye).project(SHAPE, s.jet.pos).is_none_or(|(x, _)| x.abs() > 0.4)));
    }

    #[test]
    fn a_hill_in_the_way_means_no_picture() {
        struct Wall;
        impl Land for Wall {
            fn height(&self, east: f64, _: f64) -> f64 {
                if (100.0..200.0).contains(&east) { 90.0 } else { 0.0 }
            }
            fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
                90.0
            }
        }
        let mut p = Photographer::new(v3(0.0, 40.0, 0.0), v3(20.0, 38.0, 10.0));
        for i in 0..2400 {
            let jet = JetFrame { pos: v3(400.0, 30.0, i as f64 * 1.8 - 2200.0), vel: V3::FORWARD * 220.0, ..Default::default() };
            p.step(&jet, i as f64 * DT, &Wall);
        }
        assert!(p.tape.iter().all(|s| !s.taken));
    }

    #[test]
    fn exposures_keep_the_jet_still_and_smear_the_hill() {
        let p = pass(400.0, 220.0);
        let s = *p.tape.iter().filter(|s| s.taken).min_by(|a, b| (a.jet.pos - p.eye).length().total_cmp(&(b.jet.pos - p.eye).length())).unwrap();
        let size = (1920, 1280);
        let hill = p.eye + (s.jet.pos - p.eye) * 3.0;
        let (mut jets, mut hills) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
        for k in 0..EXPOSURES {
            let (camera, jet, _) = s.exposure(p.eye, k, size);
            let x = |at: V3| camera.project(SHAPE, at).unwrap().0 * 960.0;
            let grow = |r: (f64, f64), v: f64| (r.0.min(v), r.1.max(v));
            (jets, hills) = (grow(jets, x(jet.pos)), grow(hills, x(hill)));
        }
        assert!(jets.1 - jets.0 < 4.0, "the jet moves {} pixels", jets.1 - jets.0);
        assert!(hills.1 - hills.0 > 25.0, "the hill moves {} pixels", hills.1 - hills.0);
    }
}
