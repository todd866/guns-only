//! The working instruments and controls in the cockpits of the helicopter, the trainer and the small aeroplane. Real needles on real dials, turned to
//! what the simulation says. The markings are in the cockpit's texture; the angles here agree with them.

use crate::affine::Affine;
use guns_core::units::{FT, KT, deg};
use guns_core::{JetFrame, V3, math};

/// Height of the middle of the aircraft over its wheels.
const STANDS: f64 = 1.93;
/// Rotor speed at 100 %, rad/s.
const FULL: f32 = 27.0;
/// One mile an hour, m/s.
const MPH: f64 = 0.44704;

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

/// The trainer's: clockwise from the top, degrees.
fn trainer_reading(dial: &str, jet: &JetFrame, variation: f64) -> Option<f64> {
    let d = &jet.dials;
    let feet = jet.pos.y / FT;
    Some(match dial {
        "speed" => (jet.cas / KT * 0.55).clamp(0.0, 335.0),
        // One turn for a thousand feet, and one for ten thousand.
        "height" => feet * 0.36,
        "thousands" => feet * 0.036,
        "climb" => -90.0 + (jet.vel.y / FT * 60.0 * 0.028).clamp(-172.0, 172.0),
        "alpha" => -135.0 + (d.gauge as f64).clamp(0.0, 1.15) * 225.0,
        "load" => -90.0 + (jet.g.clamp(-3.0, 8.5) - 1.0) * 27.0,
        "rpm_l" => -135.0 + d.rpm[0].clamp(0.0, 1.1) as f64 * 245.0,
        "rpm_r" => -135.0 + d.rpm[1].clamp(0.0, 1.1) as f64 * 245.0,
        "fuel" => -120.0 + (d.fuel as f64 * 0.06).clamp(0.0, 245.0),
        "flaps" => -90.0 + d.flaps.clamp(0.0, 1.0) as f64 * 180.0,
        "compass" => variation - jet.att.heading_pitch_bank().0.to_degrees(),
        _ => return None,
    })
}

/// The same as [`moved`], in the trainer.
pub fn in_the_trainer(name: &str, jet: &JetFrame, variation: f64) -> Option<Affine> {
    let d = &jet.dials;
    let lever = |k: usize| Affine::about(V3::RIGHT, deg(52.0 * (d.levers[k].clamp(0.0, 2.0) as f64 * 0.5) - 26.0));
    match name {
        // Positive about X is forward, and about Z to the left.
        "stick" => return Some(Affine::about(V3::RIGHT, -deg(11.0) * d.stick[1].clamp(-1.0, 1.0) as f64).of(&Affine::about(V3::FORWARD, -deg(11.0) * d.stick[0].clamp(-1.0, 1.0) as f64))),
        "lever_l" => return Some(lever(0)),
        "lever_r" => return Some(lever(1)),
        "live_index_slow" => return Some(if d.gauge > 0.65 { Affine::IDENTITY } else { Affine::HIDDEN }),
        "live_index_right" => return Some(if (0.55..0.69).contains(&d.gauge) { Affine::IDENTITY } else { Affine::HIDDEN }),
        "live_index_fast" => return Some(if (0.05..0.59).contains(&d.gauge) { Affine::IDENTITY } else { Affine::HIDDEN }),
        _ => {}
    }
    let dial = name.strip_prefix("live_")?;
    if dial == "ball" {
        let (_, pitch, bank) = jet.att.heading_pitch_bank();
        // Rotate in the plane facing the front eye. The ball centre is 314 mm below
        // and 603.4 mm ahead of it. Keep the roll axis through the fixed dot.
        let sight = Affine::about(V3::RIGHT, deg(27.493));
        return Some(sight.of(&Affine::about(V3::FORWARD, bank)).of(&Affine::about(V3::RIGHT, -pitch)));
    }
    let (s, c) = math::sin_cos(deg(8.0));
    let away = V3 { x: 0.0, y: -s, z: c };
    trainer_reading(dial, jet, variation).map(|angle| Affine::about(away, -deg(angle)))
}

/// The small aeroplane's: clockwise from the top, degrees, as models/cub.py prints them.
fn cub_reading(dial: &str, jet: &JetFrame) -> Option<f64> {
    let feet = jet.pos.y / FT;
    Some(match dial {
        "speed" => (2.0 * (jet.cas / MPH - 20.0)).clamp(4.0, 300.0),
        "height" => feet * 0.36,
        "thousands" => feet * 0.036,
        "climb" => -90.0 + (jet.vel.y / FT * 0.6 * 10.0).clamp(-165.0, 165.0),
        "rpm" => -135.0 + jet.dials.rpm[0].clamp(0.0, 1.08) as f64 * 243.0,
        "oil" => -22.0 + 40.0 * jet.dials.rpm[0].clamp(0.0, 1.0) as f64,
        _ => return None,
    })
}

/// The same as [`moved`], in the small aeroplane.
pub fn in_the_cub(name: &str, jet: &JetFrame) -> Option<Affine> {
    let d = &jet.dials;
    match name {
        // Positive about X is forward, and about Z to the left.
        "stick" => return Some(Affine::about(V3::RIGHT, -deg(15.0) * d.stick[1].clamp(-1.0, 1.0) as f64).of(&Affine::about(V3::FORWARD, -deg(15.0) * d.stick[0].clamp(-1.0, 1.0) as f64))),
        "throttle" => return Some(Affine::about(V3::RIGHT, deg(56.0 * d.levers[0].clamp(0.0, 1.0) as f64 - 28.0))),
        "flap_lever" => return Some(Affine::about(V3::RIGHT, -deg(38.0) * d.flaps.clamp(0.0, 1.0) as f64)),
        // The ball goes to the side that the aeroplane slides to.
        "live_ball" => return Some(Affine { origin: V3::RIGHT * (0.12 * jet.beta).clamp(-0.026, 0.026), ..Affine::IDENTITY }),
        _ => {}
    }
    cub_reading(name.strip_prefix("live_")?, jet).map(|angle| Affine::about(V3::FORWARD, -deg(angle)))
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
    fn trainer_marks_meet_the_fixed_dot_even_in_a_bank() {
        let eye = v3(0.,314.,-603.4).unit();
        for (pitch,bank) in [(0.,0.),(20.,0.),(-10.,45.),(10.,-60.)] {
            let att = Quat::from_heading_pitch_bank(deg(5.),deg(pitch),deg(bank));
            let jet = JetFrame { att, ..Default::default() };
            let mark = Affine::about(V3::RIGHT,deg(pitch)).point(-V3::FORWARD);
            let ball = in_the_trainer("live_ball",&jet,14.5).unwrap();
            assert!((ball.point(mark)-eye).length()<0.0002);
            let card = in_the_trainer("live_compass",&jet,14.5).unwrap();
            let top = Affine::about(V3::RIGHT,deg(8.)).point(V3::UP);
            let (s,c) = math::sin_cos(deg(-9.5));
            assert!((card.point(top*c+V3::RIGHT*s)-top).length()<1e-6);
        }
    }

    #[test]
    fn the_trainers_needles_point_where_its_dials_are_printed() {
        let jet = JetFrame { cas: 300.0 * KT, g: 1.0, dials: guns_core::frame::Dials { gauge: 0.6, ..Default::default() }, ..Default::default() };
        let tip = |name: &str| in_the_trainer(name, &jet, 0.).unwrap().point(V3::UP);
        // 300 knots a little short of straight down, one G to the left, and the approach at the top.
        assert!(tip("live_speed").y < -0.9 && tip("live_speed").x > 0.0);
        assert!(tip("live_load").x < -0.98 && tip("live_alpha").y > 0.98);
        // On speed the ring is lit and the other two are not.
        assert_eq!(in_the_trainer("live_index_right", &jet, 0.), Some(Affine::IDENTITY));
        assert_eq!(in_the_trainer("live_index_slow", &jet, 0.), Some(Affine::HIDDEN));
    }

    #[test]
    fn the_small_ones_needles_point_where_its_dials_are_printed() {
        let jet = JetFrame { cas: 65.0 * MPH, dials: guns_core::frame::Dials { rpm: [0.5556, 0.0], ..Default::default() }, ..Default::default() };
        let tip = |name: &str| in_the_cub(name, &jet).unwrap().point(V3::UP);
        // Sixty-five on the right, fifteen hundred at the top, and level on the left.
        assert!(tip("live_speed").x > 0.99 && tip("live_rpm").y > 0.99 && tip("live_climb").x < -0.99);
    }

    #[test]
    fn pulling_the_lever_raises_its_grip() {
        let grip = v3(0.0, 0.2, 0.4);
        let at = |throttle| moved("lever", &JetFrame { throttle, ..Default::default() }).unwrap().point(grip).y;
        assert!(at(1.0) > at(0.0) + 0.1);
    }
}
