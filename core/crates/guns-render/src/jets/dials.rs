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

/// Mechanical stop range `(min_deg, max_deg)` for bounded needles, or `None` for continuous 360-degree dials.
fn stops(kind: guns_core::JetKind, dial: &str) -> Option<(f64, f64)> {
    use guns_core::JetKind::*;
    match (kind, dial) {
        (_, "height" | "thousands" | "compass") => None,
        (Heron | Gunship, "speed") => Some((0.0, 300.0)),
        (Heron | Gunship, "climb") => Some((-210.0, 30.0)),
        (Heron | Gunship, "radar") => Some((0.0, 300.0)),
        (Heron | Gunship, "torque") => Some((0.0, 280.0)),
        (Heron | Gunship, "rotor") => Some((0.0, 260.0)),
        (Swift, "speed") => Some((0.0, 330.0)),
        (Swift, "climb") => Some((-258.0, 78.0)),
        (Swift, "alpha") => Some((-135.0, 90.0)),
        (Swift, "load") => Some((-171.0, 99.0)),
        (Swift, "rpm_l" | "rpm_r") => Some((-135.0, 129.6)),
        (Swift, "fuel") => Some((-120.0, 120.0)),
        (Swift, "flaps") => Some((-90.0, 90.0)),
        (Cub, "speed") => Some((0.0, 280.0)),
        (Cub, "climb") => Some((-240.0, 60.0)),
        (Cub, "rpm") => Some((-135.0, 135.0)),
        (Cub, "oil") => Some((-120.0, 120.0)),
        (Cub, "fuel") => Some((-120.0, 120.0)),
        _ => None,
    }
}

/// Natural frequency (rad/s) for a critically damped needle: fast for air data, slower for fuel and oil.
fn omega_for(dial: &str) -> f64 {
    match dial {
        "fuel" | "oil" | "flaps" => 10.0,
        "climb" | "torque" | "rotor" | "rpm" | "rpm_l" | "rpm_r" => 16.0,
        _ => 22.0,
    }
}

/// Shortest signed angular error `from - to` in degrees (-180..=180) for continuous 360-degree dials.
fn wrap_deg(delta: f64) -> f64 {
    let mut r = delta - 360.0 * ((delta + 180.0) / 360.0).floor();
    if r <= -180.0 { r += 360.0; }
    r
}

/// Per-cockpit critically damped needle state: gives mechanical pointers gentle inertia so they never jump, shake, or pass a stop.
#[derive(Clone, Debug, Default)]
pub struct Damping {
    last_time: Option<f64>,
    last_id: Option<guns_core::JetId>,
    last_kind: Option<guns_core::JetKind>,
    needles: Vec<(String, f64, f64)>,
}

impl Damping {
    /// Advance or snap the cockpit clock for this frame, returning the step `dt` (or `None` to snap).
    pub fn begin(&mut self, jet: &JetFrame, time: f64) -> Option<f64> {
        let same = self.last_id == Some(jet.id) && self.last_kind == Some(jet.kind);
        let dt = self.last_time.map(|prev| time - prev);
        self.last_time = Some(time);
        self.last_id = Some(jet.id);
        self.last_kind = Some(jet.kind);
        if !same {
            self.needles.clear();
            return None;
        }
        dt.filter(|&d| d > 0.0 && d <= 0.5)
    }

    /// Filter one dial reading in degrees for this frame.
    pub fn step(&mut self, kind: guns_core::JetKind, dial: &str, target: f64, dt: Option<f64>) -> f64 {
        let base = dial.strip_prefix("live_").unwrap_or(dial).trim_end_matches(['_', '1', '2']);
        let limits = stops(kind, base);
        let target = limits.map_or(target, |(lo, hi)| target.clamp(lo, hi));
        let Some(entry) = self.needles.iter_mut().find(|e| e.0 == dial) else {
            self.needles.push((dial.to_string(), target, 0.0));
            return target;
        };
        let Some(dt) = dt else {
            entry.1 = target;
            entry.2 = 0.0;
            return target;
        };
        let omega = omega_for(base);
        let x = if limits.is_some() { entry.1 - target } else { wrap_deg(entry.1 - target) };
        let v = entry.2;
        let e = math::exp(-omega * dt);
        let c2 = v + omega * x;
        let new_x = (x + c2 * dt) * e;
        let mut new_v = (c2 - omega * (x + c2 * dt)) * e;
        let mut pos = target + new_x;
        if let Some((lo, hi)) = limits {
            if pos < lo {
                pos = lo;
                if new_v < 0.0 { new_v = 0.0; }
            } else if pos > hi {
                pos = hi;
                if new_v > 0.0 { new_v = 0.0; }
            }
        }
        entry.1 = pos;
        entry.2 = new_v;
        pos
    }

    /// Compute a damped movement for `name`, falling back to the direct mechanical pose for sticks, balls and levers.
    pub fn pose_part(&mut self, name: &str, jet: &JetFrame, variation: f64, dt: Option<f64>) -> Option<Affine> {
        use guns_core::JetKind::*;
        match jet.kind {
            Heron | Gunship => {
                if let Some(raw) = name.strip_prefix("live_") {
                    let dial = raw.trim_end_matches(['_', '1', '2']);
                    if dial != "ball"
                        && let Some(target) = reading(dial, jet, variation)
                    {
                        let angle = self.step(jet.kind, name, target, dt);
                        let (s, c) = math::sin_cos(deg(8.0));
                        let away = V3 { x: 0.0, y: -s, z: c };
                        return Some(Affine::about(away, -deg(angle)));
                    }
                }
                moved(name, jet, variation)
            }
            Swift => {
                if let Some(dial) = name.strip_prefix("live_")
                    && !matches!(dial, "ball" | "index_slow" | "index_right" | "index_fast")
                    && let Some(target) = trainer_reading(dial, jet, variation)
                {
                    let angle = self.step(jet.kind, name, target, dt);
                    let (s, c) = math::sin_cos(deg(8.0));
                    let away = V3 { x: 0.0, y: -s, z: c };
                    return Some(Affine::about(away, -deg(angle)));
                }
                in_the_trainer(name, jet, variation)
            }
            Cub => {
                if let Some(dial) = name.strip_prefix("live_")
                    && !matches!(dial, "ball" | "compass")
                    && let Some(target) = cub_reading(dial, jet)
                {
                    let angle = self.step(jet.kind, name, target, dt);
                    return Some(Affine::about(V3::FORWARD, -deg(angle)));
                }
                if name == "live_compass" {
                    let target = (jet.att.heading_pitch_bank().0 - deg(variation)).to_degrees();
                    let angle = self.step(jet.kind, name, target, dt);
                    return Some(Affine::about(V3::UP, deg(angle)));
                }
                in_the_cub(name, jet, variation)
            }
            _ => None,
        }
    }
}

/// Clockwise from the top, degrees, for each dial on the rescue helicopter's standby row.
pub(crate) fn reading(dial: &str, jet: &JetFrame, variation: f64) -> Option<f64> {
    let climb = jet.vel.y / FT * 60.0;
    Some(match dial {
        // 0..200 kt -> 0..300 deg (stops at 0 and 200 kt).
        "speed" => (jet.cas / KT * 1.5).clamp(0.0, 300.0),
        "height" => jet.pos.y / FT * 0.36,
        // -3000..+3000 fpm -> -210..+30 deg (0 at -90 deg = 9 o'clock).
        "climb" => -90.0 + (climb * 0.040).clamp(-120.0, 120.0),
        // 0..500 ft AGL -> 0..300 deg (stops at 0 and 500 ft).
        "radar" => ((jet.agl - STANDS) / FT * 0.6).clamp(0.0, 300.0),
        // 0..140 % torque -> 0..280 deg.
        "torque" => (jet.power * 200.0).clamp(0.0, 280.0),
        // 0..130 % rotor NR -> 0..260 deg.
        "rotor" => ((jet.surfaces.rotors.spin[0] / FULL) as f64 * 200.0).clamp(0.0, 260.0),
        // Magnetic heading on the rotating HSI card.
        "compass" => variation - jet.att.heading_pitch_bank().0.to_degrees(),
        _ => return None,
    })
}

/// Movement of a part of the cockpit in its own axes, or `None` for a part that this does not move.
pub fn moved(name: &str, jet: &JetFrame, variation: f64) -> Option<Affine> {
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
        // Align the roll axis with the 8 deg panel tilt so 0 deg pitch sits behind the fixed amber wings.
        let panel = Affine::about(V3::RIGHT, deg(8.0));
        return Some(panel.of(&Affine::about(V3::FORWARD, bank)).of(&Affine::about(V3::RIGHT, -pitch)));
    }
    // The panel leans away from the pilot at the top, by as much as in the model.
    let (s, c) = math::sin_cos(deg(8.0));
    let away = V3 { x: 0.0, y: -s, z: c };
    reading(dial, jet, variation).map(|angle| Affine::about(away, -deg(angle)))
}

/// The trainer's: clockwise from the top, degrees.
pub(crate) fn trainer_reading(dial: &str, jet: &JetFrame, variation: f64) -> Option<f64> {
    let d = &jet.dials;
    let feet = jet.pos.y / FT;
    Some(match dial {
        "speed" => (jet.cas / KT * 0.55).clamp(0.0, 330.0),
        // One turn for a thousand feet, and one for ten thousand.
        "height" => feet * 0.36,
        "thousands" => feet * 0.036,
        "climb" => -90.0 + (jet.vel.y / FT * 60.0 * 0.028).clamp(-168.0, 168.0),
        "alpha" => -135.0 + (d.gauge as f64).clamp(0.0, 1.0) * 225.0,
        "load" => -90.0 + (jet.g.clamp(-2.0, 8.0) - 1.0) * 27.0,
        "rpm_l" => -135.0 + d.rpm[0].clamp(0.0, 1.08) as f64 * 245.0,
        "rpm_r" => -135.0 + d.rpm[1].clamp(0.0, 1.08) as f64 * 245.0,
        "fuel" => -120.0 + (d.fuel as f64 * 0.06).clamp(0.0, 240.0),
        "flaps" => -90.0 + d.flaps.clamp(0.0, 1.0) as f64 * 180.0,
        "compass" => variation - jet.att.heading_pitch_bank().0.to_degrees(),
        _ => return None,
    })
}

/// Aim a trainer forearm from its fixed elbow to the moving control wrist.
fn trainer_arm(elbow: V3, wrist: V3, pivot: V3, ctrl: Affine) -> Affine {
    let v0 = wrist - elbow;
    let moved_wrist = pivot + ctrl.direction(wrist - pivot);
    let v1 = moved_wrist - elbow;
    let (l0, l1) = (v0.length(), v1.length());
    if l0 < 1e-6 || l1 < 1e-6 {
        return Affine::IDENTITY;
    }
    let axis = v0.cross(v1);
    let rot = if axis.length() > 1e-9 { Affine::about(axis.unit(), v0.angle_to(v1)) } else { Affine::IDENTITY };
    let stretch = l1 / l0;
    Affine { x: rot.x * stretch, y: rot.y * stretch, z: rot.z * stretch, origin: V3::ZERO }
}

/// The same as [`moved`], in the trainer.
pub fn in_the_trainer(name: &str, jet: &JetFrame, variation: f64) -> Option<Affine> {
    let d = &jet.dials;
    let lever = |k: usize| Affine::about(V3::RIGHT, deg(52.0 * (d.levers[k].clamp(0.0, 2.0) as f64 * 0.5) - 26.0));
    let stick_rot = || Affine::about(V3::RIGHT, -deg(11.0) * d.stick[1].clamp(-1.0, 1.0) as f64).of(&Affine::about(V3::FORWARD, -deg(11.0) * d.stick[0].clamp(-1.0, 1.0) as f64));
    match name {
        // Positive about X is forward, and about Z to the left.
        "stick" => return Some(stick_rot()),
        "forearm_stick" => return Some(trainer_arm(guns_core::v3(0.225, -0.575, -0.035), guns_core::v3(0.044, -0.548, 0.296), guns_core::v3(0.0, -1.100, 0.400), stick_rot())),
        "lever_l" => return Some(lever(0)),
        "lever_r" => return Some(lever(1)),
        "forearm_throttle" => return Some(trainer_arm(guns_core::v3(-0.275, -0.555, -0.255), guns_core::v3(-0.246, -0.476, -0.064), guns_core::v3(-0.222, -0.690, -0.020), lever(1))),
        "live_index_slow" => return Some(if jet.running >= 0.5 && !jet.on_ground && d.gauge > 0.65 { Affine::IDENTITY } else { Affine::HIDDEN }),
        "live_index_right" => return Some(if jet.running >= 0.5 && !jet.on_ground && (0.55..0.69).contains(&d.gauge) { Affine::IDENTITY } else { Affine::HIDDEN }),
        "live_index_fast" => return Some(if jet.running >= 0.5 && !jet.on_ground && (0.05..0.59).contains(&d.gauge) { Affine::IDENTITY } else { Affine::HIDDEN }),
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
pub(crate) fn cub_reading(dial: &str, jet: &JetFrame) -> Option<f64> {
    let feet = jet.pos.y / FT;
    let rpm = jet.dials.rpm[0].clamp(0.0, 1.111) as f64;
    // Oil pressure: 0 PSI when engine stopped, 25..75 PSI across idle..full RPM (scale -120..+120 deg = 0..120 PSI).
    let oil_psi = if rpm < 0.02 || jet.running < 0.05 { 0.0 } else { (25.0 + 50.0 * rpm).clamp(0.0, 120.0) };
    Some(match dial {
        // 30..160 mph -> 20..280 deg (rests at 0 deg peg below 20 mph, never passes 160 mph stop).
        "speed" => (2.0 * (jet.cas / MPH - 20.0)).clamp(0.0, 280.0),
        "height" => feet * 0.36,
        "thousands" => feet * 0.036,
        // -1500..+1500 fpm -> -240..+60 deg (0 at -90 deg = 9 o'clock, stops at +/-15).
        "climb" => -90.0 + (jet.vel.y / FT * 0.6 * 10.0).clamp(-150.0, 150.0),
        // 0..3000 rpm -> -135..+135 deg (FULL = 2700 rpm -> 243 deg).
        "rpm" => -135.0 + (rpm * 243.0).clamp(0.0, 270.0),
        // 0..120 PSI -> -120..+120 deg (2 deg/PSI).
        "oil" => -120.0 + oil_psi * 2.0,
        // 0..1 tank share -> -120..+120 deg (E..F).
        "fuel" => -120.0 + jet.dials.fuel.clamp(0.0, 1.0) as f64 * 240.0,
        _ => return None,
    })
}

/// The same as [`moved`], in the small aeroplane.
pub fn in_the_cub(name: &str, jet: &JetFrame, variation: f64) -> Option<Affine> {
    let d = &jet.dials;
    let stick_pose = || {
        Affine::about(V3::RIGHT, -deg(15.0) * d.stick[1].clamp(-1.0, 1.0) as f64)
            .of(&Affine::about(V3::FORWARD, -deg(15.0) * d.stick[0].clamp(-1.0, 1.0) as f64))
    };
    let th_angle = deg(56.0 * d.levers[0].clamp(0.0, 1.0) as f64 - 28.0);
    match name {
        // Positive about X is forward, and about Z to the left.
        "stick" | "stick_rear" | "hand_stick" => return Some(stick_pose()),
        "throttle" => return Some(Affine::about(V3::RIGHT, th_angle)),
        // Translate the left hand & forearm along the exact arc of the 135 mm throttle grip so nothing detaches or tilts awkwardly.
        "hand_throttle" => {
            let (s, c) = math::sin_cos(th_angle);
            let r = 0.135;
            return Some(Affine { origin: V3 { x: 0.0, y: r * (c - 1.0), z: r * s }, ..Affine::IDENTITY });
        }
        "flap_lever" => return Some(Affine::about(V3::RIGHT, -deg(38.0) * d.flaps.clamp(0.0, 1.0) as f64)),
        "trim_crank" => return Some(Affine::about(V3::RIGHT, deg(90.0) * jet.surfaces.tail[0].clamp(-1.0, 1.0) as f64)),
        "pedal_l" | "pedal_r" => {
            let sign = if name == "pedal_l" { 1.0 } else { -1.0 };
            let push = sign * jet.surfaces.rudder[0].clamp(-1.0, 1.0) as f64 * 0.032;
            return Some(Affine { origin: V3::FORWARD * push, ..Affine::IDENTITY });
        }
        "hatch_up" | "hatch_down" => {
            let r = &jet.surfaces.rotors;
            let open = math::smoothstep(r.doors[1].clamp(0.0, 1.0) as f64, 0.0, 1.0);
            let shake = 0.012 * open * math::sin(r.turn[0] as f64);
            let angle = if name == "hatch_up" { -1.62 * open + shake } else { 2.75 * open + shake };
            return Some(Affine::about(V3::FORWARD, angle));
        }
        // Overhead wet magnetic compass drum: E sits on +X (right) of drum, so +heading about +Y brings E to -Z (facing pilot).
        "live_compass" => return Some(Affine::about(V3::UP, jet.att.heading_pitch_bank().0 - deg(variation))),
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
        let tip = moved("live_speed_1", &jet, 0.0).unwrap().point(V3::UP);
        assert!(tip.x > 0.98, "{tip:?}");
    }

    #[test]
    fn the_ball_shows_more_sky_with_the_nose_up() {
        let level = moved("live_ball_1", &JetFrame::default(), 0.0).unwrap().point(-V3::FORWARD);
        let jet = JetFrame { att: Quat::from_heading_pitch_bank(0.0, 0.3, 0.0), ..Default::default() };
        // The place on the horizon that faced the pilot goes down relative to level.
        assert!(moved("live_ball_1", &jet, 0.0).unwrap().point(-V3::FORWARD).y < level.y - 0.2);
        let jet = JetFrame { att: Quat::from_heading_pitch_bank(0.0, 0.0, 0.3), ..Default::default() };
        // Right wing down: the horizon's right end goes up.
        assert!(moved("live_ball_1", &jet, 0.0).unwrap().point(V3::RIGHT).y > 0.2);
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
        let tip = |name: &str| in_the_cub(name, &jet, 0.0).unwrap().point(V3::UP);
        // Sixty-five on the right, fifteen hundred at the top, and level on the left.
        assert!(tip("live_speed").x > 0.99 && tip("live_rpm").y > 0.99 && tip("live_climb").x < -0.99);
    }

    #[test]
    fn cub_controls_hands_compass_and_folding_door_animate() {
        let mut jet = JetFrame {
            att: Quat::from_heading_pitch_bank(deg(90.0), 0.0, 0.0),
            dials: guns_core::frame::Dials { stick: [0.5, -0.4], levers: [1.0, 0.0], fuel: 0.5, ..Default::default() },
            ..Default::default()
        };
        jet.surfaces.rotors.doors[1] = 1.0;
        assert_eq!(in_the_cub("hand_stick", &jet, 0.0), in_the_cub("stick", &jet, 0.0));
        assert_eq!(in_the_cub("stick_rear", &jet, 0.0), in_the_cub("stick", &jet, 0.0));
        // Full throttle pushes grip and left hand forward (+Z).
        assert!(in_the_cub("hand_throttle", &jet, 0.0).unwrap().origin.z > 0.05);
        // Half fuel points straight up (0 deg).
        assert!(in_the_cub("live_fuel", &jet, 0.0).unwrap().point(V3::UP).y > 0.99);
        // Heading East (90 deg) brings E (+RIGHT on drum) to -FORWARD (facing the pilot).
        assert!(in_the_cub("live_compass", &jet, 0.0).unwrap().point(V3::RIGHT).z < -0.99);
        // Folding door: upper window swings up (-X), lower panel swings down (+X) on right side.
        assert!(in_the_cub("hatch_up", &jet, 0.0).unwrap().point(V3::UP).x > 0.5);
        assert!(in_the_cub("hatch_down", &jet, 0.0).unwrap().point(V3::UP).y < -0.5);
    }

    #[test]
    fn cub_cockpit_is_closed_front_facing_and_clear_over_the_nose() {
        use crate::models::{Model, at_rest};
        let ext = Model::read(include_bytes!("../../../../assets/models/cub.glb")).unwrap();
        let eye = ext.locator("loc_eye").expect("cub loc_eye");
        assert!((eye - v3(0.0, 0.445, 0.07)).length() < 0.001, "{eye:?}");

        let model = Model::read(include_bytes!("../../../../assets/models/cub_cockpit.glb")).unwrap();
        let tri_count = model.indices.len() / 3;
        assert!(tri_count <= 30_000, "TV ceiling exceeded: {tri_count} tris");

        let rest = at_rest(&model.parts);
        let glass_start = model.glass.start as usize;
        let mut tris = Vec::with_capacity(tri_count);
        for (ti, tri) in model.indices.as_chunks::<3>().0.iter().enumerate() {
            let p = |k: u32| {
                let pl = model.places[k as usize];
                let [x, y, z] = pl.pos.map(f64::from);
                rest[pl.owner[0] as usize].point(v3(x, y, z))
            };
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            // (b - a) x (c - a) points along the front-facing outward normal.
            let n = (b - a).cross(c - a);
            if n.length_sq() < 1e-14 { continue; }
            tris.push((a, b - a, c - a, n.unit(), ti * 3 >= glass_start));
        }

        let cast = |d: V3| -> Option<(f64, bool, bool)> {
            let mut best: Option<(f64, bool, bool)> = None;
            for &(a, e1, e2, n, is_glass) in &tris {
                let h = d.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-11 { continue; }
                let inv = 1.0 / det;
                let s = -a;
                let u = s.dot(h) * inv;
                if !(-1e-6..=1.0 + 1e-6).contains(&u) { continue; }
                let q = s.cross(e1);
                let v = d.dot(q) * inv;
                if v < -1e-6 || u + v > 1.0 + 1e-6 { continue; }
                let t = e2.dot(q) * inv;
                if t > 0.02 && best.is_none_or(|b| t < b.0) {
                    best = Some((t, d.dot(n) < 0.0, is_glass));
                }
            }
            best
        };

        let golden = math::PI * (3.0 - 5.0_f64.sqrt());
        let (mut misses, mut backfaces, mut solid, mut glass) = (0, 0, 0, 0);
        for k in 0..2000 {
            let y = 1.0 - 2.0 * (f64::from(k) + 0.5) / 2000.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let (s, c) = math::sin_cos(golden * f64::from(k));
            let d = v3(c * r, y, s * r);
            match cast(d) {
                None => misses += 1,
                Some((_, front, is_glass)) => {
                    if !front { backfaces += 1; }
                    if is_glass { glass += 1; } else { solid += 1; }
                }
            }
        }
        assert_eq!(misses, 0, "rays escaped cockpit (solid={solid}, glass={glass})");
        assert_eq!(backfaces, 0, "rays hit back-facing triangles (solid={solid}, glass={glass})");

        // Over-the-nose sightline: straight ahead from horizon (0 deg) down to cowling crest (-5.3 deg) must be clear glass.
        for pitch_deg in [0.0, -2.0, -4.0, -5.3] {
            let (s, c) = math::sin_cos(deg(pitch_deg));
            let hit = cast(v3(0.0, s, c)).expect("forward ray hits windscreen");
            assert!(hit.1 && hit.2, "forward sightline at {pitch_deg} deg blocked: {hit:?}");
        }
    }

    #[test]
    fn pulling_the_lever_raises_its_grip() {
        let grip = v3(0.0, 0.2, 0.4);
        let at = |throttle| moved("lever", &JetFrame { throttle, ..Default::default() }, 0.0).unwrap().point(grip).y;
        assert!(at(1.0) > at(0.0) + 0.1);
    }

    #[test]
    fn trainer_forearms_track_stick_and_throttle_wrists() {
        let jet = JetFrame {
            dials: guns_core::frame::Dials { stick: [0.8, -0.7], levers: [1.6, 1.6], ..Default::default() },
            ..Default::default()
        };
        for (arm_name, ctrl_name, elbow, wrist, pivot) in [
            ("forearm_stick", "stick", v3(0.225, -0.575, -0.035), v3(0.044, -0.548, 0.296), v3(0.0, -1.100, 0.400)),
            ("forearm_throttle", "lever_r", v3(-0.275, -0.555, -0.255), v3(-0.246, -0.476, -0.064), v3(-0.222, -0.690, -0.020)),
        ] {
            let arm = in_the_trainer(arm_name, &jet, 0.0).unwrap();
            let ctrl = in_the_trainer(ctrl_name, &jet, 0.0).unwrap();
            assert!(arm.point(V3::ZERO).length() < 1e-9);
            let actual = elbow + arm.point(wrist - elbow);
            let expected = pivot + ctrl.direction(wrist - pivot);
            assert!((actual - expected).length() < 1e-6, "{arm_name} detached");
        }
    }

    /// Angle clockwise from the top of a dial face (degrees, wrapped to -180..180).
    fn tip_cw_deg(t: Affine, panel_tilt_deg: f64) -> f64 {
        let up = Affine::about(V3::RIGHT, deg(panel_tilt_deg)).point(V3::UP);
        let tip = t.point(up);
        let along_up = tip.dot(up);
        let along_right = tip.dot(V3::RIGHT);
        math::atan2(along_right, along_up).to_degrees()
    }

    fn angle_err(a: f64, b: f64) -> f64 {
        wrap_deg(a - b).abs()
    }

    #[test]
    fn every_heron_needle_points_at_its_painted_mark_at_low_mid_high() {
        // Printed marks from tools/art/heron_cockpit.py:
        // speed: kt * 1.5 (0..200 kt); height: ft * 0.36; climb: -90 + fpm * 0.04;
        // radar: agl_ft * 0.6 (0..500 ft); torque: power * 200 (0..140%); rotor: nr * 200 (0..130%).
        for (kt, want) in [(0.0, 0.0), (80.0, 120.0), (160.0, 240.0)] {
            let jet = JetFrame { cas: kt * KT, ..Default::default() };
            let got = tip_cw_deg(moved("live_speed_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron speed {kt} kt: got {got} want {want}");
        }
        for (ft, want) in [(0.0, 0.0), (450.0, 162.0), (3900.0, 324.0)] {
            let jet = JetFrame { pos: v3(0.0, ft * FT, 0.0), ..Default::default() };
            let got = tip_cw_deg(moved("live_height_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron height {ft} ft: got {got} want {want}");
        }
        for (fpm, want) in [(-2000.0, -170.0), (0.0, -90.0), (2000.0, -10.0)] {
            let jet = JetFrame { vel: v3(0.0, fpm * FT / 60.0, 0.0), ..Default::default() };
            let got = tip_cw_deg(moved("live_climb_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron climb {fpm} fpm: got {got} want {want}");
        }
        for (agl_ft, want) in [(0.0, 0.0), (250.0, 150.0), (500.0, 300.0)] {
            let jet = JetFrame { agl: STANDS + agl_ft * FT, ..Default::default() };
            let got = tip_cw_deg(moved("live_radar_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron radar {agl_ft} ft: got {got} want {want}");
        }
        for (trq, want) in [(0.0, 0.0), (0.70, 140.0), (1.20, 240.0)] {
            let jet = JetFrame { power: trq, ..Default::default() };
            let got = tip_cw_deg(moved("live_torque_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron torque {trq}: got {got} want {want}");
        }
        for (nr, want) in [(0.0, 0.0), (0.80, 160.0), (1.00, 200.0)] {
            let mut jet = JetFrame::default();
            jet.surfaces.rotors.spin[0] = nr * FULL;
            let got = tip_cw_deg(moved("live_rotor_1", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron rotor {nr}: got {got} want {want}");
        }
        for (hdg, var, want) in [(0.0, 0.0, 0.0), (90.0, 0.0, -90.0), (130.0, 14.5, -115.5)] {
            let jet = JetFrame { att: Quat::from_heading_pitch_bank(deg(hdg), 0.0, 0.0), ..Default::default() };
            let got = tip_cw_deg(moved("live_compass_1", &jet, var).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "heron compass {hdg} var {var}: got {got} want {want}");
        }
    }

    #[test]
    fn every_trainer_needle_points_at_its_painted_mark_at_low_mid_high() {
        for (kt, want) in [(100.0, 55.0), (300.0, 165.0), (500.0, 275.0)] {
            let jet = JetFrame { cas: kt * KT, ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_speed", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift speed {kt}: got {got} want {want}");
        }
        for (ft, want_h, want_t) in [(0.0, 0.0, 0.0), (2500.0, 180.0, 90.0), (7750.0, 270.0, 279.0)] {
            let jet = JetFrame { pos: v3(0.0, ft * FT, 0.0), ..Default::default() };
            assert!(angle_err(tip_cw_deg(in_the_trainer("live_height", &jet, 0.0).unwrap(), 8.0), want_h) < 2.0);
            assert!(angle_err(tip_cw_deg(in_the_trainer("live_thousands", &jet, 0.0).unwrap(), 8.0), want_t) < 2.0);
        }
        for (fpm, want) in [(-4000.0, -202.0), (0.0, -90.0), (4000.0, 22.0)] {
            let jet = JetFrame { vel: v3(0.0, fpm * FT / 60.0, 0.0), ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_climb", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift climb {fpm}: got {got} want {want}");
        }
        for (aoa, want) in [(0.0, -135.0), (0.6, 0.0), (1.0, 90.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { gauge: aoa, ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_alpha", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift alpha {aoa}: got {got} want {want}");
        }
        for (g, want) in [(-2.0, -171.0), (1.0, -90.0), (6.0, 45.0)] {
            let jet = JetFrame { g, ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_load", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift load {g}: got {got} want {want}");
        }
        for (rpm, want) in [(0.0, -135.0), (0.5, -12.5), (1.0, 110.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { rpm: [rpm, rpm], ..Default::default() }, ..Default::default() };
            assert!(angle_err(tip_cw_deg(in_the_trainer("live_rpm_l", &jet, 0.0).unwrap(), 8.0), want) < 2.0);
            assert!(angle_err(tip_cw_deg(in_the_trainer("live_rpm_r", &jet, 0.0).unwrap(), 8.0), want) < 2.0);
        }
        for (fuel, want) in [(0.0, -120.0), (2000.0, 0.0), (4000.0, 120.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { fuel, ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_fuel", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift fuel {fuel}: got {got} want {want}");
        }
        for (flaps, want) in [(0.0, -90.0), (0.5, 0.0), (1.0, 90.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { flaps, ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_trainer("live_flaps", &jet, 0.0).unwrap(), 8.0);
            assert!(angle_err(got, want) < 2.0, "swift flaps {flaps}: got {got} want {want}");
        }
    }

    #[test]
    fn every_cub_needle_points_at_its_painted_mark_at_low_mid_high() {
        for (mph, want) in [(40.0, 40.0), (80.0, 120.0), (140.0, 240.0)] {
            let jet = JetFrame { cas: mph * MPH, ..Default::default() };
            let got = tip_cw_deg(in_the_cub("live_speed", &jet, 0.0).unwrap(), 0.0);
            assert!(angle_err(got, want) < 2.0, "cub speed {mph}: got {got} want {want}");
        }
        for (ft, want_h, want_t) in [(0.0, 0.0, 0.0), (1250.0, 90.0, 45.0), (4800.0, 288.0, 172.8)] {
            let jet = JetFrame { pos: v3(0.0, ft * FT, 0.0), ..Default::default() };
            assert!(angle_err(tip_cw_deg(in_the_cub("live_height", &jet, 0.0).unwrap(), 0.0), want_h) < 2.0);
            assert!(angle_err(tip_cw_deg(in_the_cub("live_thousands", &jet, 0.0).unwrap(), 0.0), want_t) < 2.0);
        }
        for (fpm, want) in [(-1000.0, -190.0), (0.0, -90.0), (1000.0, 10.0)] {
            let jet = JetFrame { vel: v3(0.0, fpm * FT / 60.0, 0.0), ..Default::default() };
            let got = tip_cw_deg(in_the_cub("live_climb", &jet, 0.0).unwrap(), 0.0);
            assert!(angle_err(got, want) < 2.0, "cub climb {fpm}: got {got} want {want}");
        }
        for (rpm_frac, want) in [(0.0, -135.0), (1500.0 / 2700.0, 0.0), (1.0, 108.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { rpm: [rpm_frac, 0.0], ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_cub("live_rpm", &jet, 0.0).unwrap(), 0.0);
            assert!(angle_err(got, want) < 2.0, "cub rpm {rpm_frac}: got {got} want {want}");
        }
        // Oil PSI: 0 when off (-120 deg), ~50 PSI at half RPM (-20 deg), 75 PSI at full RPM (+30 deg).
        for (running, rpm, want) in [(0.0, 0.0, -120.0), (1.0, 0.5, -20.0), (1.0, 1.0, 30.0)] {
            let jet = JetFrame { running, dials: guns_core::frame::Dials { rpm: [rpm, 0.0], ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_cub("live_oil", &jet, 0.0).unwrap(), 0.0);
            assert!(angle_err(got, want) < 2.0, "cub oil run={running} rpm={rpm}: got {got} want {want}");
        }
        for (fuel, want) in [(0.0, -120.0), (0.5, 0.0), (1.0, 120.0)] {
            let jet = JetFrame { dials: guns_core::frame::Dials { fuel, ..Default::default() }, ..Default::default() };
            let got = tip_cw_deg(in_the_cub("live_fuel", &jet, 0.0).unwrap(), 0.0);
            assert!(angle_err(got, want) < 2.0, "cub fuel {fuel}: got {got} want {want}");
        }
        // Overhead wet compass drum: N=0 (-Z), E=90 (+X), S=180 (+Z), W=270 (-X) must rotate to -Z (facing pilot).
        for (hdg, mark_dir) in [(0.0, -V3::FORWARD), (90.0, V3::RIGHT), (180.0, V3::FORWARD), (270.0, -V3::RIGHT)] {
            let jet = JetFrame { att: Quat::from_heading_pitch_bank(deg(hdg), 0.0, 0.0), ..Default::default() };
            let shown = in_the_cub("live_compass", &jet, 0.0).unwrap().point(mark_dir);
            assert!((shown - (-V3::FORWARD)).length() < 1e-6, "cub compass {hdg}: {shown:?}");
        }
    }

    #[test]
    fn damped_needles_have_inertia_resist_shake_wrap_and_respect_stops() {
        let mut damp = Damping::default();
        let mut jet = JetFrame { kind: guns_core::JetKind::Heron, cas: 40.0 * KT, ..Default::default() };
        let dt0 = damp.begin(&jet, 1.0);
        assert!(dt0.is_none());
        let start = damp.step(jet.kind, "live_speed_1", 60.0, dt0);
        assert!((start - 60.0).abs() < 1e-9);
        // Step jump from 60 deg to 180 deg: after 1/60 s needle moves partway, never jumps directly.
        jet.cas = 120.0 * KT;
        let dt1 = damp.begin(&jet, 1.0 + 1.0 / 60.0);
        let one_tick = damp.step(jet.kind, "live_speed_1", 180.0, dt1);
        assert!(one_tick > 60.5 && one_tick < 95.0, "step jump not damped: {one_tick}");
        let mut cur = one_tick;
        for k in 2..=60 {
            let dt = damp.begin(&jet, 1.0 + k as f64 / 60.0);
            cur = damp.step(jet.kind, "live_speed_1", 180.0, dt);
        }
        assert!((cur - 180.0).abs() < 0.2, "did not settle: {cur}");
        // High-frequency jitter (+/- 12 deg at 60 Hz) stays quiet.
        let mut peak = 0.0_f64;
        for k in 61..=120 {
            let dt = damp.begin(&jet, 1.0 + k as f64 / 60.0);
            let target = 180.0 + if k % 2 == 0 { 12.0 } else { -12.0 };
            let v = damp.step(jet.kind, "live_speed_1", target, dt);
            peak = peak.max((v - 180.0).abs());
        }
        assert!(peak < 2.0, "needle shook too much: {peak}");
        // Stop clamping: out-of-range value never turns past printed 300 deg stop.
        for k in 121..=180 {
            let dt = damp.begin(&jet, 1.0 + k as f64 / 60.0);
            let v = damp.step(jet.kind, "live_speed_1", 999.0, dt);
            assert!((0.0..=300.0 + 1e-9).contains(&v), "passed stop: {v}");
        }
        // Continuous 360-degree wrap across 0 on altimeter without whipping backwards.
        let mut wrap_d = Damping::default();
        let _ = wrap_d.step(jet.kind, "live_height_1", 355.0, None);
        for _ in 0..10 {
            let pos = wrap_d.step(jet.kind, "live_height_1", 5.0, Some(1.0 / 60.0));
            let err_from_360 = wrap_deg(pos - 0.0).abs();
            assert!(err_from_360 <= 10.0, "altimeter wrapped the long way: {pos}");
        }
    }
}
