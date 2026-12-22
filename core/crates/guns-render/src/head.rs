//! How the pilot's head moves under load. It only changes where the camera is, never the flying.

use crate::affine::Affine;
use guns_core::{JetFrame, V3, math, v3};

/// Where the head has been pushed to, from where it rests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeadMotion {
    /// Metres in body axes: X right, Y up, Z forward.
    pub offset: V3,
    /// Chin toward the chest, and right ear toward the right shoulder, radians.
    pub nod: f64,
    pub tilt: f64,
}

/// The furthest the head sinks into the shoulders, metres.
const SINK: f64 = 0.040;
/// The furthest it is thrown sideways, metres.
const SWAY: f64 = 0.022;

/// Everything levels off, because a neck and a seat only give so far.
pub fn motion(jet: &JetFrame) -> HeadMotion {
    let extra = math::tanh((jet.g - 1.0) / 4.5);
    let (roll, yaw) = (math::tanh(jet.rates.x / 3.0), math::tanh(jet.rates.z / 0.8));
    // The head lags behind the jet: it rolls and swings around the head, which stays put.
    let side = -(0.7 * roll + 0.3 * yaw);
    HeadMotion { offset: v3(SWAY * side, -SINK * extra, 0.35 * SINK * extra), nod: 0.028 * extra, tilt: 0.030 * side }
}

impl HeadMotion {
    /// Camera attitude relative to the jet for a pilot looking along `look`, which is relative to
    /// the jet too.
    pub fn applied(&self, look: guns_core::Quat) -> guns_core::Quat {
        // Positive about X is nose down and positive about Z is anticlockwise in these axes.
        look * guns_core::Quat::from_axis_angle(V3::RIGHT, self.nod) * guns_core::Quat::from_axis_angle(V3::FORWARD, -self.tilt)
    }

    /// The eye in the world for a jet whose design eye point is at `eye` in body axes.
    pub fn eye(&self, jet: &JetFrame, eye: V3) -> V3 {
        Affine::new(jet.att, jet.pos).point(eye + self.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::Quat;

    fn at(g: f64, rates: V3) -> HeadMotion {
        motion(&JetFrame { g, rates, ..Default::default() })
    }

    #[test]
    fn steady_flight_leaves_the_head_alone() {
        assert_eq!(at(1.0, V3::ZERO), HeadMotion::default());
    }

    #[test]
    fn pulling_sinks_the_head_and_pushing_lifts_it() {
        let (three, nine, minus) = (at(3.0, V3::ZERO), at(9.0, V3::ZERO), at(-2.0, V3::ZERO));
        assert!(nine.offset.y < three.offset.y && three.offset.y < 0.0 && minus.offset.y > 0.0);
        assert!(nine.nod > 0.0 && minus.nod < 0.0);
    }

    #[test]
    fn rolling_right_leaves_the_head_to_the_left() {
        let right = at(1.0, v3(3.5, 0.0, 0.0));
        assert!(right.offset.x < 0.0 && at(1.0, v3(-3.5, 0.0, 0.0)).offset.x == -right.offset.x);
    }

    #[test]
    fn it_never_leaves_the_seat_whatever_the_load() {
        let worst = at(40.0, v3(50.0, 9.0, -30.0));
        assert!(worst.offset.length() < 0.06 && worst.nod.abs() < 0.03 && worst.tilt.abs() < 0.03);
    }

    #[test]
    fn a_nod_lowers_the_view() {
        let nodded = HeadMotion { nod: 0.1, ..Default::default() }.applied(Quat::IDENTITY);
        assert!(nodded.forward().y < -0.09);
        let tilted = HeadMotion { tilt: 0.1, ..Default::default() }.applied(Quat::IDENTITY);
        assert!(tilted.right().y < -0.09, "a right tilt puts the right ear down");
    }
}
