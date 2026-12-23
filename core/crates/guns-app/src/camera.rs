//! Where the picture is taken from.

use crate::hands::Look;
use guns_core::math::{atan2, lag, lerp, ramp, sin, tan};
use guns_core::units::deg;
use guns_core::{JetFrame, JetKind, Quat, V3, v3};
use guns_render::{Camera, Seat, head};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Cockpit,
    Chase,
}

/// Where one looks from in one kind of jet.
struct Fit {
    /// The pilot's eye from the jet's middle, in body axes. The aircraft model has it at the same place.
    eye: V3,
    /// Up and down, degrees. About what fits on a screen across a room without bending the edges.
    fov: f64,
    /// How far below straight ahead he looks, degrees: where there is no glass to read, the dials are down there.
    down: f64,
    /// The camera outside: metres behind and above.
    back: f64,
    up: f64,
}

const RAPTOR: Fit = Fit { eye: v3(0.0, 1.057, 6.915), fov: 60.0, down: 0.0, back: 27.0, up: 5.5 };
const SWIFT: Fit = Fit { eye: v3(0.0, 0.93, 3.62), fov: 66.0, down: 7.0, back: 19.5, up: 3.9 };

fn fit(jet: &JetFrame) -> &'static Fit {
    if jet.kind == JetKind::Swift { &SWIFT } else { &RAPTOR }
}
const CHASE_FOV: f64 = 52.0;
/// The least from side to side, whatever the shape of the picture.
const NARROWEST: f64 = 44.0;

/// The camera behind the jet follows late, so that the jet is seen to move.
#[derive(Clone, Copy, Debug, Default)]
pub struct Chase {
    att: Option<Quat>,
    pull: f64,
    /// How fast the ground goes by, 0..1: what shakes the picture and widens it.
    rush: f64,
    time: f64,
}

/// How much wider the picture gets with speed alone, and with the ground close by, degrees.
const WIDER: (f64, f64) = (6.0, 7.0);
/// The most the picture shakes, radians.
const SHAKE: f64 = 0.0032;
/// The most a wing that is letting go shakes it, radians, and moves the head, metres.
const BUFFET: (f64, f64) = (0.0055, 0.004);

impl Chase {
    pub fn follow(&mut self, jet: &JetFrame, dt: f64) {
        // Behind the flight path, not the nose, so that the jet shows its angle of attack.
        let along = jet.vel.unit_or(jet.att.forward());
        let wanted = Quat::look((along * 0.7 + jet.att.forward() * 0.3).unit(), jet.att.up());
        self.att = Some(self.att.map_or(wanted, |a| a.nlerp(wanted, lag(dt, 0.16))));
        let near = 1.0 - ramp(jet.agl, 12.0, 130.0);
        self.rush = lerp(self.rush, near * ramp(jet.tas, 130.0, 250.0), lag(dt, 0.35));
        self.time += dt;
        // Speeding up leaves the camera behind a little; a hard pull does the same.
        self.pull = lerp(self.pull, (jet.burner as f64) * 2.0 + (jet.g - 1.0).clamp(0.0, 8.0) * 0.35, lag(dt, 0.5));
    }

    /// What the airframe does to whoever sits in it: up and down mostly, and never twice the same.
    fn buffet(&self, jet: &JetFrame) -> (V3, Look) {
        let much = f64::from(jet.dials.shake);
        let note = |a: f64, b: f64| much * (sin(self.time * a) * 0.55 + sin(self.time * b) * 0.45);
        (v3(0.3 * note(61.0, 97.0), note(73.0, 113.0), 0.0) * BUFFET.1, Look { right: 0.4 * BUFFET.0 * note(67.0, 103.0), up: BUFFET.0 * note(79.0, 109.0) })
    }

    fn camera(&self, jet: &JetFrame, look: Look) -> Camera {
        let base = self.att.unwrap_or(jet.att);
        // Two notes that never agree sound like a rough road.
        let rattle = |a: f64, b: f64| SHAKE * self.rush * self.rush * (sin(self.time * a) * 0.6 + sin(self.time * b) * 0.4);
        let (_, buffet) = self.buffet(jet);
        let look = Look { right: look.right + rattle(43.0, 71.0) + 0.5 * buffet.right, up: look.up + rattle(57.0, 89.0) + 0.5 * buffet.up };
        let att = base * turned(look);
        Camera {
            eye: jet.pos - att.forward() * (fit(jet).back + self.pull) + att.up() * fit(jet).up,
            att,
            fov_y: deg(CHASE_FOV + WIDER.0 * ramp(jet.tas, 170.0, 320.0) + WIDER.1 * self.rush),
            near: 0.5,
        }
    }
}

pub fn camera(view: View, jet: &JetFrame, chase: &Chase, look: Look) -> (Camera, Seat) {
    match view {
        View::Cockpit => {
            let motion = head::motion(jet);
            let (fit, (moved, shaken)) = (fit(jet), chase.buffet(jet));
            let look = Look { right: look.right + shaken.right, up: look.up + shaken.up - deg(fit.down) };
            let att = jet.att * motion.applied(turned(look));
            (Camera { eye: motion.eye(jet, fit.eye + moved), att, fov_y: deg(fit.fov), near: 0.05 }, Seat::Cockpit)
        }
        View::Chase => (chase.camera(jet, look), Seat::Outside),
    }
}

/// A tall picture sees higher and lower, not narrower: a phone held upright still has the wing tips in it.
pub fn no_narrower(camera: Camera, shape: f64) -> Camera {
    let least = tan(deg(NARROWEST * 0.5)) / shape;
    Camera { fov_y: camera.fov_y.max(2.0 * atan2(least, 1.0)), ..camera }
}

/// A photograph shows as much from side to side on a tall picture as on the paper it was meant for.
pub fn as_wide(camera: Camera, shape: f64) -> Camera {
    if shape >= 1.0 {
        return camera;
    }
    let half = tan(camera.fov_y * 0.5) * crate::mission::camera_work::SHAPE / shape;
    Camera { fov_y: 2.0 * atan2(half, 1.0), ..camera }
}

/// Around the title: slowly circling the jet.
pub fn showing(jet: &JetFrame, seconds: f64) -> (Camera, Seat) {
    let from = jet.vel.heading() + 2.5 + 0.12 * seconds;
    let eye = jet.pos + V3::from_heading(from, 0.12) * 30.0;
    (Camera { eye, att: Quat::look(jet.pos - eye, V3::UP), fov_y: deg(CHASE_FOV), near: 0.5 }, Seat::Outside)
}

fn turned(look: Look) -> Quat {
    // Positive about X is nose down in these axes.
    Quat::from_axis_angle(V3::UP, look.right) * Quat::from_axis_angle(V3::RIGHT, -look.up)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_right_and_up_goes_right_and_up() {
        let jet = JetFrame::default();
        let (c, _) = camera(View::Cockpit, &jet, &Chase::default(), Look { right: 0.5, up: 0.0 });
        assert!(c.att.forward().x > 0.4);
        let (c, _) = camera(View::Cockpit, &jet, &Chase::default(), Look { right: 0.0, up: 0.5 });
        assert!(c.att.forward().y > 0.4);
    }

    #[test]
    fn low_and_fast_is_wider_and_rougher_than_high() {
        let picture = |agl: f64| {
            let jet = JetFrame { agl, tas: 240.0, vel: V3::FORWARD * 240.0, ..Default::default() };
            let mut chase = Chase::default();
            let mut turned = 0.0f64;
            for _ in 0..240 {
                chase.follow(&jet, 1.0 / 60.0);
                turned = turned.max(chase.camera(&jet, Look::default()).att.forward().angle_to(V3::FORWARD));
            }
            (chase.camera(&jet, Look::default()).fov_y, turned)
        };
        let (low, high) = (picture(20.0), picture(900.0));
        assert!(low.0 > high.0 + deg(4.0) && low.1 > high.1 + 0.001 && low.1 < 0.03, "{low:?} {high:?}");
    }

    #[test]
    fn only_a_tall_picture_is_widened() {
        let c = Camera { eye: V3::ZERO, att: Quat::IDENTITY, fov_y: deg(CHASE_FOV), near: 0.5 };
        assert_eq!(no_narrower(c, 4.0 / 3.0).fov_y, c.fov_y);
        let (x, _) = no_narrower(c, 0.46).project(0.46, V3::from_heading(deg(22.0), 0.0)).expect("ahead");
        assert!((x - 1.0).abs() < 1e-6, "{x}");
    }

    #[test]
    fn the_chase_camera_sees_the_jet_even_while_it_turns() {
        let mut chase = Chase::default();
        for i in 0..300 {
            let att = Quat::from_heading_pitch_bank(i as f64 * 0.01, 0.2, i as f64 * 0.02);
            let jet = JetFrame { att, vel: att.forward() * 200.0, pos: v3(i as f64, 0.0, 0.0), ..Default::default() };
            chase.follow(&jet, 1.0 / 60.0);
            let (c, _) = camera(View::Chase, &jet, &chase, Look::default());
            let (x, y) = c.project(16.0 / 9.0, jet.pos).expect("in front of the camera");
            assert!(x.abs() < 0.5 && y.abs() < 0.9, "{x} {y}");
        }
    }
}
