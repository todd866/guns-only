//! A long heavy thing on wheels: how it starts, stops, steers and rocks, and how much room it has.
//!
//! The length and the span are published. The wheels stand where the model has them. How hard it pushes and brakes is
//! not public, so those numbers are ours, chosen to give a walking pace with the engines idling in reverse.

use guns_core::math::{approach, lag, sin_cos, sq, tan};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3, v3};

/// From the model's middle to the main wheels and the nose wheel, and down to the ground, metres.
pub const MAIN: f64 = -0.3;
pub const NOSE: f64 = 19.5;
pub const STANDS: f64 = 4.35;
/// The furthest back anything reaches, from the main wheels.
pub const BEHIND: f64 = 27.4;
/// The furthest the nose wheel turns, and how fast.
pub const MOST_TURN: f64 = 40.0;
const TURNS: f64 = 17.0;
/// Speed it settles at with the engines idling in reverse, and what the lever adds, m/s: 3.3 knots, and 5.4.
pub const WALK: f64 = 1.7;
const MORE: f64 = 1.1;
/// Seconds to get near that. A hundred and sixty tonnes.
const HEAVY: f64 = 5.0;
/// All the brakes there are, m/s2, and the share of them that one press asks for.
const BRAKES: f64 = 2.3;
pub const GENTLY: f64 = 0.45;
/// How far it tips for each m/s2 of braking, degrees; how fast it rocks, rad/s, and how soon that dies away.
const TIPS: f64 = 1.45;
const ROCKS: f64 = 2.6;
const DIES: f64 = 0.34;
/// Tipped back this far, the end of the ramp is on the ground.
pub const TOUCHES: f64 = 4.0;

/// What the hands and feet ask for. Steering is -1 left to 1 right, as the wheel itself is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub steer: f64,
    pub more: f64,
    pub brake: f64,
    /// Stop if it goes, and go if it has stopped. True for one tick.
    pub press: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Between the main wheels, east and north.
    pub at: [f64; 2],
    pub heading: f64,
    /// Along the nose, m/s: backwards is less than nothing.
    pub speed: f64,
    /// The nose wheel, degrees, right of straight.
    pub wheel: f64,
    /// How far the reversers have come up, and the brakes on, 0..1.
    pub push: f64,
    pub brake: f64,
    /// Nose up, degrees, and how fast.
    pub tip: f64,
    tipping: f64,
}

impl Body {
    pub fn new(at: [f64; 2], heading: f64) -> Body {
        Body { at, heading, speed: 0.0, wheel: 0.0, push: 0.0, brake: 1.0, tip: 0.0, tipping: 0.0 }
    }

    /// `wheel` in degrees, `more` and `brake` 0..1.
    pub fn step(&mut self, wheel: f64, more: f64, brake: f64) {
        self.wheel = approach(self.wheel, wheel.clamp(-MOST_TURN, MOST_TURN), TURNS * DT);
        self.push += ((if brake > 0.0 { 0.0 } else { 1.0 }) - self.push) * lag(DT, 0.8);
        self.brake += (brake - self.brake) * lag(DT, 0.3);
        let settles = -(WALK + MORE * more) * self.push;
        let pull = (settles - self.speed) / HEAVY;
        let before = self.speed;
        self.speed = (self.speed + pull * DT).min(0.0);
        self.speed = approach(self.speed, 0.0, BRAKES * self.brake * DT);
        let slowing = (self.speed - before) / DT;
        // Stopping backwards lifts the nose, and it rocks when it lets go.
        self.tipping += ((TIPS * slowing.max(0.0) - self.tip) * sq(ROCKS) - 2.0 * DIES * ROCKS * self.tipping) * DT;
        self.tip += self.tipping * DT;
        self.heading += self.speed / (NOSE - MAIN) * tan(deg(self.wheel)) * DT;
        let (s, c) = sin_cos(self.heading);
        self.at[0] += s * self.speed * DT;
        self.at[1] += c * self.speed * DT;
    }

    /// Hit something.
    pub fn jolt(&mut self) {
        self.tipping += 3.0 * -self.speed;
        (self.speed, self.push, self.brake) = (0.0, 0.0, 1.0);
    }

    pub fn stopped(&self) -> bool {
        self.speed > -0.02
    }

    /// Where something on it is on the ground: right and ahead of the model's middle.
    pub fn place(&self, [right, ahead]: [f64; 2]) -> [f64; 2] {
        let (s, c) = sin_cos(self.heading);
        let ahead = ahead - MAIN;
        [self.at[0] + s * ahead + c * right, self.at[1] + c * ahead - s * right]
    }

    pub fn pose(&self, ground: f64) -> (V3, Quat) {
        let att = Quat::from_heading_pitch_bank(self.heading, deg(self.tip), 0.0);
        (v3(self.at[0], ground, self.at[1]) + att.rotate(v3(0.0, STANDS, -MAIN)), att)
    }
}

/// The parts that are watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Left,
    Tail,
    Right,
}

type Line = [[f64; 2]; 2];

/// Its outline by parts, from above: right and ahead of the model's middle.
fn outline(part: Part) -> [Line; 4] {
    const WING: [Line; 4] = [[[3.4, 8.2], [25.1, -3.5]], [[25.1, -3.5], [25.9, -6.5]], [[25.9, -6.5], [3.4, -3.0]], [[7.7, 9.3], [14.9, 5.4]]];
    match part {
        Part::Right => WING,
        Part::Left => WING.map(|line| line.map(|[x, z]| [-x, z])),
        Part::Tail => [[[-10.1, -25.3], [-10.1, -27.7]], [[-10.1, -27.7], [0.0, -26.2]], [[0.0, -26.2], [10.1, -27.7]], [[10.1, -27.7], [10.1, -25.3]]],
    }
}

/// Something to keep away from: lines on the ground, and how thick they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: &'static str,
    pub lines: Vec<(Line, f64)>,
}

fn from_line(p: [f64; 2], [a, b]: Line) -> f64 {
    let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let t = ((q[0] * d[0] + q[1] * d[1]) / (sq(d[0]) + sq(d[1])).max(1e-9)).clamp(0.0, 1.0);
    (sq(q[0] - d[0] * t) + sq(q[1] - d[1] * t)).sqrt()
}

pub(crate) fn between(a: Line, b: Line) -> f64 {
    let side = |[p, q]: Line, r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    if side(a, b[0]) * side(a, b[1]) < 0.0 && side(b, a[0]) * side(b, a[1]) < 0.0 {
        return 0.0;
    }
    from_line(a[0], b).min(from_line(a[1], b)).min(from_line(b[0], a)).min(from_line(b[1], a))
}

/// How far the nearest thing is from a part of it, metres, and which.
pub fn room(body: &Body, part: Part, things: &[Thing]) -> Option<(f64, &'static str)> {
    let mine = outline(part).map(|line| line.map(|p| body.place(p)));
    let far = |t: &Thing| {
        let all = t.lines.iter().flat_map(|(line, thick)| mine.iter().map(move |m| between(*m, *line) - thick));
        (all.fold(f64::MAX, f64::min).max(0.0), t.name)
    };
    things.iter().map(far).min_by(|a, b| a.0.total_cmp(&b.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(body: &mut Body, seconds: f64, wheel: f64, more: f64, brake: f64) -> f64 {
        let mut most = 0.0f64;
        for _ in 0..(seconds * 120.0) as usize {
            body.step(wheel, more, brake);
            most = most.max(body.tip);
        }
        most
    }

    #[test]
    fn it_goes_at_a_walk_and_takes_its_time() {
        let mut b = Body::new([0.0; 2], 0.0);
        run(&mut b, 2.0, 0.0, 0.0, 0.0);
        assert!((-0.8..-0.2).contains(&b.speed), "{}", b.speed);
        run(&mut b, 20.0, 0.0, 0.0, 0.0);
        assert!((-1.75..-1.6).contains(&b.speed), "{}", b.speed);
        let from = b.at[1];
        run(&mut b, 4.0, 0.0, 0.0, GENTLY);
        assert!(b.stopped() && (0.8..3.0).contains(&(from - b.at[1])), "{}", from - b.at[1]);
    }

    #[test]
    fn wheel_left_puts_the_tail_to_the_left_and_swings_the_nose_right() {
        let mut b = Body::new([0.0; 2], 0.0);
        let (tail, nose) = (b.place([0.0, -27.0]), b.place([0.0, 26.0]));
        run(&mut b, 25.0, -20.0, 0.0, 0.0);
        assert!(b.place([0.0, -27.0])[0] < tail[0] - 3.0 && b.place([0.0, 26.0])[0] > nose[0] + 3.0);
    }

    /// Only somebody in a hurry who stamps on everything sits it on its tail.
    #[test]
    fn it_sits_down_only_if_it_was_going_fast_and_stopped_hard() {
        let from = |more, brake| {
            let mut b = Body::new([0.0; 2], 0.0);
            run(&mut b, 25.0, 0.0, more, 0.0);
            run(&mut b, 5.0, 0.0, 0.0, brake)
        };
        let all = [from(0.0, GENTLY), from(0.0, 1.0), from(1.0, GENTLY), from(1.0, 1.0)];
        assert!(all[0] < 2.5 && all[1] < TOUCHES && all[2] < TOUCHES && all[3] > TOUCHES, "{all:?}");
    }

    #[test]
    fn room_is_measured_from_the_skin() {
        let b = Body::new([0.0; 2], 0.0);
        let post = |x: f64, z: f64| vec![Thing { name: "post", lines: vec![([[x, z]; 2], 0.5)] }];
        let left = room(&b, Part::Left, &post(-36.4, -6.2)).unwrap().0;
        assert!((left - 10.0).abs() < 0.1, "{left}");
        let tail = room(&b, Part::Tail, &post(0.0, -40.0)).unwrap().0;
        assert!((12.5..13.5).contains(&tail), "{tail}");
        assert_eq!(room(&b, Part::Right, &post(12.0, 3.5)).unwrap().0, 0.0);
        assert!(room(&b, Part::Right, &[]).is_none());
    }
}
