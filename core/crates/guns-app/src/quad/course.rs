//! Where to go with it: four places round one hangar, in its own metres.

use super::room::CHEST;
use guns_core::{V3, v3};
use guns_render::models::living::hangar::{DOOR, FRONT, HALF, TOOLBOX};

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

    /// How high it is flown for somebody with one thumb.
    pub fn height(self) -> f64 {
        match self {
            Part::Land => 1.9,
            part => part.at().y,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_render::models::living::hangar::{BACK, GAP, TOOLBOX};

    /// The gates in course/all/hangar.txt are the holes in the walls that are drawn.
    #[test]
    fn the_gates_are_where_the_openings_are() {
        let plan = crate::course::find("hangar").unwrap();
        let close = |a: f64, b: f32| (a - f64::from(b)).abs() < 1e-3;
        let [gap, tail, door, lid] = plan.gates[..] else { panic!("four of them") };
        assert!(close(gap.wide, 2.0 * GAP[0]) && close(gap.high, GAP[1]) && close(gap.at[2], FRONT));
        assert!(close(tail.at[2] - 0.5 * tail.wide, BACK) && tail.at[0] == 0.0 && tail.both);
        assert!(close(door.wide, DOOR[1] - DOOR[0]) && close(door.high, DOOR[2]) && close(door.at[0], HALF) && close(door.at[2], 0.5 * (DOOR[0] + DOOR[1])));
        assert!((v3(lid.at[0], lid.at[1], lid.at[2]) - Part::Land.at()).length() < 1e-6 && close(lid.wide, TOOLBOX[1][0] - TOOLBOX[0][0]));
        assert_eq!(plan.at, [super::super::STANDS.0[0], super::super::STANDS.0[1], super::super::STANDS.1]);
    }
}
