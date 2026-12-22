//! The working instruments and controls in the helicopter's cockpit. Real needles on real dials, turned to
//! what the simulation says. The markings are in the cockpit's texture; the angles here agree with them.

use crate::affine::Affine;
use guns_core::units::{FT, KT, deg};
use guns_core::{JetFrame, V3, math};

/// Height of the middle of the aircraft over its wheels.
const STANDS: f64 = 1.93;
/// Rotor speed at 100 %, rad/s.
const FULL: f32 = 27.0;

/// Clockwise from the top, degrees, for each dial.
fn reading(dial: &str, jet: &JetFrame) -> Option<f64> {
    let climb = jet.vel.y / FT * 60.0;
    Some(match dial {
        "speed" => (jet.cas / KT * 1.5).clamp(0.0, 320.0),
        "height" => jet.pos.y / FT * 0.36,
        "climb" => -90.0 + (climb * 0.040).clamp(-125.0, 125.0),
        "radar" => ((jet.agl - STANDS) / FT * 0.6).clamp(0.0, 320.0),
        "torque" => (jet.power * 200.0).clamp(0.0, 300.0),
        "rotor" => ((jet.surfaces.rotors.spin[0] / FULL) as f64 * 200.0).clamp(0.0, 280.0),
        "compass" => -jet.att.heading_pitch_bank().0.to_degrees(),
        _ => return None,
    })
}

/// Movement of a part of the cockpit in its own axes, or `None` for a part that this does not move.
pub fn moved(name: &str, jet: &JetFrame) -> Option<Affine> {
    let s = &jet.surfaces;
    match name {
        "stick" => {
            // Tails trailing edge down push the nose down, and the stick is forward.
            let (push, side) = (s.tail[0] as f64, 0.5 * (s.aileron[0] - s.aileron[1]) as f64);
            // Positive about X is forward, and about Z to the left.
            return Some(Affine::about(V3::RIGHT, deg(14.0) * push.clamp(-1.0, 1.0)).of(&Affine::about(V3::FORWARD, -deg(11.6) * side.clamp(-1.0, 1.0))));
        }
        "lever" => return Some(Affine::about(V3::RIGHT, -deg(24.0) * jet.throttle.clamp(0.0, 1.0))),
        _ => {}
    }
    let dial = name.strip_prefix("live_")?.trim_end_matches(['_', '1', '2']);
    if dial == "ball" {
        let (_, pitch, bank) = jet.att.heading_pitch_bank();
        return Some(Affine::about(V3::FORWARD, bank).of(&Affine::about(V3::RIGHT, -pitch)));
    }
    // The panel leans away from the pilot at the top, by as much as in the model.
    let (s, c) = math::sin_cos(deg(8.0));
    let away = V3 { x: 0.0, y: -s, z: c };
    reading(dial, jet).map(|angle| Affine::about(away, -deg(angle)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::{Quat, v3};

    #[test]
    fn needles_go_clockwise_and_say_what_is_so() {
        let jet = JetFrame { cas: 60.0 * KT, ..Default::default() };
        // A quarter of the way round at 60 knots: the needle points to the pilot's right.
        let tip = moved("live_speed_1", &jet).unwrap().point(V3::UP);
        assert!(tip.x > 0.98, "{tip:?}");
    }

    #[test]
    fn the_ball_shows_more_sky_with_the_nose_up() {
        let jet = JetFrame { att: Quat::from_heading_pitch_bank(0.0, 0.3, 0.0), ..Default::default() };
        // The place on the horizon that faced the pilot goes down.
        assert!(moved("live_ball_1", &jet).unwrap().point(-V3::FORWARD).y < -0.2);
        let jet = JetFrame { att: Quat::from_heading_pitch_bank(0.0, 0.0, 0.3), ..Default::default() };
        // Right wing down: the horizon's right end goes up.
        assert!(moved("live_ball_1", &jet).unwrap().point(V3::RIGHT).y > 0.2);
    }

    #[test]
    fn pulling_the_lever_raises_its_grip() {
        let grip = v3(0.0, 0.2, 0.4);
        let at = |throttle| moved("lever", &JetFrame { throttle, ..Default::default() }).unwrap().point(grip).y;
        assert!(at(1.0) > at(0.0) + 0.1);
    }
}
