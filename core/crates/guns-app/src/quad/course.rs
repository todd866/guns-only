//! Where to go with it: four places round one hangar, in its own metres.

use super::room::CHEST;
use guns_core::{V3, v3};
use guns_render::models::living::hangar::{BACK, DOOR, FRONT, GAP, HALF, HIGH, TOOLBOX};

/// A way round, in the hangar's own metres.
pub const WAY: [V3; 10] = [
    v3(0.0, 1.7, 17.6),
    v3(0.0, 1.7, 12.6),
    v3(-9.2, 2.8, 7.0),
    v3(-9.0, 2.9, -9.0),
    v3(-3.0, 2.9, -12.2),
    v3(4.0, 2.7, -12.2),
    v3(10.0, 1.6, -5.4),
    v3(17.0, 1.6, -5.4),
    v3(17.5, 2.0, 15.0),
    v3(CHEST.x, 1.9, CHEST.z),
];

/// Where on it whoever begins a part again goes to first.
pub const RESUME: [usize; 4] = [0, 2, 5, 8];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Gap,
    Tail,
    Door,
    Land,
}

pub const PARTS: [Part; 4] = [Part::Gap, Part::Tail, Part::Door, Part::Land];

impl Part {
    pub fn words(self) -> &'static str {
        match self {
            Part::Gap => "THROUGH THE GAP IN THE DOORS",
            Part::Tail => "ROUND THE TAIL",
            Part::Door => "OUT THE SIDE DOOR",
            Part::Land => "DOWN ON THE TOOLBOX",
        }
    }

    /// Where it is: what the mark on the screen stands over.
    pub fn at(self) -> V3 {
        match self {
            Part::Gap => v3(0.0, 1.7, FRONT.into()),
            Part::Tail => v3(0.0, 2.9, -12.3),
            Part::Door => v3(HALF.into(), 1.5, 0.5 * f64::from(DOOR[0] + DOOR[1])),
            Part::Land => CHEST + V3::UP * f64::from(TOOLBOX[1][1]),
        }
    }

    /// Whether going from one place to another went through it. The last is landed on.
    pub fn passed(self, from: V3, to: V3) -> bool {
        let across = |a: f64, b: f64, plane: f64| (a - plane) * (b - plane) <= 0.0 && a != b;
        let [half, back, high] = [HALF, BACK, HIGH].map(f64::from);
        match self {
            Part::Gap => from.z > to.z && across(from.z, to.z, FRONT.into()) && to.x.abs() < GAP[0].into() && to.y < GAP[1].into(),
            Part::Tail => across(from.x, to.x, 0.0) && to.z > back && to.z < -9.0 && to.y < high,
            Part::Door => to.x > from.x && across(from.x, to.x, half) && (f64::from(DOOR[0])..f64::from(DOOR[1])).contains(&to.z) && to.y < DOOR[2].into(),
            Part::Land => false,
        }
    }

    /// How high it is flown for somebody with one thumb.
    pub fn height(self) -> f64 {
        match self {
            Part::Land => 1.9,
            part => part.at().y,
        }
    }
}
