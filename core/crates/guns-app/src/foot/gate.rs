//! A barrier across a road, with somebody at it. Whoever comes stops, shows a card, and the arm goes up. It is made up, and
//! kept simple: one arm for each side of the road, and one for those who leave, which lifts by itself.

use super::errand::Place;
use crate::land::Land;
use crate::wheels::under::Solid;
use guns_core::math::{approach, smoothstep};
use guns_core::units::deg;
use guns_core::{DT, Quat, V3, v3};
use guns_render::guns_life::{Body, Shape};

/// Seconds that he looks at the card, and that the arm takes.
const LOOKS: f64 = 1.5;
const LIFTS: f64 = 1.3;
/// Half of the road, metres, which is one arm.
const HALF: f64 = 5.4;
/// Cars stop this far short of the arm.
pub const LINE: f64 = 3.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Shut,
    Looks(f64),
    /// Until he is through, or has gone away again.
    Open,
}

pub struct Gate {
    at: V3,
    heading: f64,
    /// Up, 0..1: the arm for those who come in, and for those who go out.
    arms: [f64; 2],
    state: State,
    /// Waves, for as long as this.
    waves: f64,
    /// He has seen a card from whoever is on the errand.
    pub seen: bool,
}

impl Gate {
    pub fn new(place: &Place, land: &dyn Land) -> Gate {
        let [x, z] = place.at;
        Gate { at: v3(x, land.height(x, z) + 0.08, z), heading: deg(place.heading_deg), arms: [0.0; 2], state: State::Shut, waves: 0.0, seen: false }
    }

    /// How far before it, and how far right of the middle of the road.
    pub fn place(&self, p: V3) -> [f64; 2] {
        let d = p - self.at;
        let ahead = V3::from_heading(self.heading, 0.0);
        [-d.flat().dot(ahead), d.x * ahead.z - d.z * ahead.x]
    }
    fn point(&self, before: f64, right: f64, up: f64) -> V3 {
        let ahead = V3::from_heading(self.heading, 0.0);
        self.at - ahead * before + v3(ahead.z, 0.0, -ahead.x) * right + V3::UP * up
    }
    /// Where whoever looks at cards stands.
    pub fn guard(&self) -> V3 {
        self.point(1.5, 0.15, 0.0)
    }

    pub fn wants_a_card(&self) -> bool {
        self.state == State::Shut
    }
    pub fn show(&mut self) {
        if self.state == State::Shut {
            self.state = State::Looks(0.0);
        }
    }
    pub fn is_up(&self) -> bool {
        self.arms[0] > 0.85
    }

    /// One tick, with whoever is on the errand here, and the traffic, who are known and go on through.
    pub fn tick(&mut self, who: V3, others: &[Solid]) {
        let [before, right] = self.place(who);
        self.waves = (self.waves - DT).max(0.0);
        self.state = match self.state {
            State::Looks(t) if t > LOOKS => {
                (self.waves, self.seen) = (2.2, true);
                State::Open
            }
            State::Looks(t) => State::Looks(t + DT),
            State::Open if before < -9.0 || before > 45.0 || right.abs() > 25.0 => State::Shut,
            state => state,
        };
        let comes = |way: f64| {
            others.iter().filter(|o| o.vel.length() > 0.5).any(|o| {
                let [before, right] = self.place(v3(o.at[0], 0.0, o.at[1]));
                right * way > -1.0 && right.abs() < HALF + 1.0 && (-7.0..32.0).contains(&(before * way)) && o.vel.dot(V3::from_heading(self.heading, 0.0)) * way > 0.0
            })
        };
        // He who leaves is let out by himself.
        let leaves = (-14.0..6.0).contains(&before) && before < 1.0 && right.abs() < HALF + 2.0;
        let up = [self.state == State::Open || comes(1.0), comes(-1.0) || leaves];
        // An arm does not come down on anybody.
        for (k, up) in up.into_iter().enumerate() {
            let under = before.abs() < 4.5 && right * [1.0, -1.0][k] > -1.0 && right.abs() < HALF + 1.0;
            if up || !under || self.arms[k] < 0.5 {
                self.arms[k] = approach(self.arms[k], f64::from(u8::from(up)), DT / LIFTS);
            }
        }
    }

    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        let post = [-1.0, 1.0].map(|side| { let p = self.point(0.0, side * (HALF + 0.35), 0.0); Solid { top: p.y + 1.2, ..Solid::post([p.x, p.z], 0.22) } });
        let arms = [1.0, -1.0].into_iter().zip(self.arms).filter(|(_, up)| *up < 0.75).map(|(side, _)| {
            let p = self.point(0.0, side * 0.5 * HALF, 0.0);
            Solid { at: [p.x, p.z], heading: self.heading, half: [0.5 * HALF, 0.12], top: p.y + 1.3, vel: V3::ZERO, who: 0 }
        });
        let g = self.guard();
        arms.chain(post).chain([Solid { top: g.y + 1.8, ..Solid::post([g.x, g.z], 0.25) }])
    }

    pub fn bodies(&self) -> Vec<Body> {
        let still = |shape, at, turn, tint| Body { shape, at, turn, scale: 1.0, tint, pose: [0.0; 4], vel: V3::ZERO };
        const WHITE: [f32; 3] = [0.62, 0.62, 0.60];
        let level = |heading: f64| Quat::from_heading_pitch_bank(heading, 0.0, 0.0);
        let mut all = Vec::with_capacity(12);
        for (side, up) in [1.0, -1.0].into_iter().zip(self.arms) {
            // Each hangs from the edge of the road and reaches to the middle.
            let turn = level(self.heading - deg(90.0) * side) * Quat::from_axis_angle(V3::RIGHT, -deg(82.0) * smoothstep(up, 0.0, 1.0));
            all.push(still(Shape::Barrier, self.point(0.0, side * (HALF + 0.2), 1.02), turn, WHITE));
            all.push(still(Shape::Booth, self.point(0.0, side * (HALF + 0.35), 0.0), level(self.heading), WHITE));
        }
        for k in 0..5 {
            all.push(Body { scale: 1.02, ..still(Shape::Line, self.point(LINE, 0.25 + f64::from(k), 0.03), level(self.heading + deg(90.0)), WHITE) });
        }
        // He holds a hand out for the card, and then sends one on with it.
        let arm = match self.state {
            State::Looks(t) => 1.25 * smoothstep(t, 0.0, 0.4),
            _ if self.waves > 0.0 => 1.7 + 0.45 * guns_core::math::sin(self.waves * 7.0),
            _ => 0.0,
        };
        all.push(Body { pose: [0.0, 0.0, arm as f32, 0.0], ..still(Shape::Person, self.guard(), level(self.heading + deg(150.0)), [0.10, 0.13, 0.21]) });
        all
    }
}
