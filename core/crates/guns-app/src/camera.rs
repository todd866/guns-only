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
    /// How much more he sees up and down than whoever flies the F-22, degrees: his dials are part of what he reads.
    wider: f64,
    /// How far below straight ahead he looks, degrees: where there is no glass to read, the dials are down there.
    down: f64,
    /// The camera outside: metres behind and above.
    back: f64,
    up: f64,
}

pub(crate) const RAPTOR_EYE: V3 = guns_render::models::combiner::EYE;
const RAPTOR: Fit = Fit { eye: RAPTOR_EYE, wider: 0.0, down: 0.0, back: 23.0, up: 4.8 };
const SWIFT: Fit = Fit { eye: v3(0.0, 0.93, 3.62), wider: 4.0, down: 7.0, back: 19.5, up: 3.9 };

fn fit(jet: &JetFrame) -> &'static Fit {
    if jet.kind == JetKind::Swift { &SWIFT } else { &RAPTOR }
}
const CHASE_FOV: f64 = 52.0;

/// Bearings to nearby aircraft need the design eye, several metres ahead of the jet origin.
/// The trainer normally looks down at its dials. Cancel that through the gaze spring.
pub(crate) fn sight_line(jet: &JetFrame, target: V3, view: View) -> (V3, f64) {
    let to = jet.att.unrotate(target - jet.pos);
    match view {
        View::Cockpit => (to - fit(jet).eye - head::motion(jet).offset, deg(fit(jet).down)),
        View::Chase => (to, 0.0),
    }
}

/// How the pilot looks by himself, and how wide his picture is.
#[derive(Clone, Copy, Debug)]
pub struct Eyes {
    /// From straight ahead: see gaze.rs. And how far his head has gone up, 0..1.
    pub gaze: Look,
    pub up: f64,
    /// He watches somebody, and does not look where the turn goes.
    pub watches: bool,
    /// Of the cockpit's picture, up and down, degrees.
    pub width: f64,
}

/// Straight ahead, with about what fits on a screen across a room without bending the edges.
impl Eyes {
    pub(crate) fn field(&self, jet: &JetFrame) -> f64 {
        deg(self.width + fit(jet).wider + if self.watches { 0.0 } else { PULLED * self.up })
    }
}

impl Default for Eyes {
    fn default() -> Eyes {
        Eyes { gaze: Look::default(), up: 0.0, watches: false, width: 60.0 }
    }
}

/// How much wider it gets in a hard pull, degrees.
pub(crate) const PULLED: f64 = 5.0;
/// From behind, how much of the gaze the camera goes round the jet with, and how much more it turns than that, which puts the
/// jet lower and the place it is going to in the middle.
const BEHIND: (f64, f64) = (0.24, 0.15);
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

    fn camera(&self, jet: &JetFrame, look: Look, eyes: &Eyes) -> Camera {
        let base = self.att.unwrap_or(jet.att);
        // Two notes that never agree sound like a rough road.
        let rattle = |a: f64, b: f64| SHAKE * self.rush * self.rush * (sin(self.time * a) * 0.6 + sin(self.time * b) * 0.4);
        let (_, buffet) = self.buffet(jet);
        let calm = calm(eyes);
        let (round, more) = if eyes.watches { (1.0, 0.0) } else { BEHIND };
        let look = Look { right: look.right + round * eyes.gaze.right + rattle(43.0, 71.0) + 0.5 * calm * buffet.right, up: look.up + round * eyes.gaze.up + rattle(57.0, 89.0) + 0.5 * calm * buffet.up };
        let att = base * turned(look);
        Camera {
            eye: jet.pos - att.forward() * (fit(jet).back + self.pull) + att.up() * fit(jet).up,
            att: att * turned(Look { right: more * eyes.gaze.right, up: more * eyes.gaze.up }),
            fov_y: deg(CHASE_FOV + WIDER.0 * ramp(jet.tas, 170.0, 320.0) + WIDER.1 * self.rush),
            near: 0.5,
        }
    }
}

/// With his head up a wing that shakes does not shake the picture as well: he looks along with it.
fn calm(eyes: &Eyes) -> f64 {
    1.0 - 0.8 * eyes.up
}

/// `look` is where the player's own hand turns him, and has the last word.
pub fn camera(view: View, jet: &JetFrame, chase: &Chase, look: Look, eyes: &Eyes) -> (Camera, Seat) {
    match view {
        View::Cockpit => {
            let motion = head::motion(jet);
            let (fit, (moved, shaken)) = (fit(jet), chase.buffet(jet));
            let calm = calm(eyes);
            let look = Look { right: look.right + eyes.gaze.right + calm * shaken.right, up: look.up + eyes.gaze.up + calm * shaken.up - deg(fit.down) };
            let att = jet.att * motion.applied(turned(look));
            // Look past the side of the headrest when checking six. Ease forward toward the glass when looking ahead.
            let lean = if jet.kind == JetKind::F22 {
                let turn = ramp(look.right.abs(), deg(75.0), deg(145.0));
                let ahead = 1.0 - ramp(look.right.abs().max(look.up.abs()), deg(14.0), deg(65.0));
                // The eye cannot jump 43 cm between pictures as the lock crosses the
                // tail. Rise over the headrest while changing shoulders.
                let across = ramp(look.right.abs(), deg(170.0), deg(180.0));
                let across = across * across * (3.0 - 2.0 * across);
                // Brace while sighting forward. Keep a third of the vertical
                // seat travel so the lower tape clears the mounting in a pull.
                // The nod, roll and voluntary view angles remain independent.
                v3(0.0, -0.026-motion.offset.y*(2.0/3.0), 0.105) * (ahead * ahead * (3.0 - 2.0 * ahead))
                    + v3(0.215 * look.right.signum() * (1.0 - across), 0.038 + 0.075 * across, 0.025) * (turn * turn * (3.0 - 2.0 * turn))
            } else { V3::ZERO };
            (Camera { eye: motion.eye(jet, fit.eye + moved + lean), att, fov_y: eyes.field(jet), near: 0.05 }, Seat::Cockpit)
        }
        View::Chase => (chase.camera(jet, look, eyes), Seat::Outside),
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
        let (c, _) = camera(View::Cockpit, &jet, &Chase::default(), Look { right: 0.5, up: 0.0 }, &Eyes::default());
        assert!(c.att.forward().x > 0.4);
        let (c, _) = camera(View::Cockpit, &jet, &Chase::default(), Look { right: 0.0, up: 0.5 }, &Eyes::default());
        assert!(c.att.forward().y > 0.4);
    }

    #[test]
    fn the_forward_eye_stays_in_the_projector_box_under_load() {
        let forward = |g, right| {
            let jet = JetFrame { kind:JetKind::F22, att:Quat::IDENTITY, g, ..Default::default() };
            let look = Look { right, up:0.0 };
            camera(View::Cockpit,&jet,&Chase::default(),look,&Eyes::default()).0
        };
        let neutral = forward(1.0,0.0);
        let pull = forward(9.0,0.0);
        assert!((0.01..0.014).contains(&(neutral.eye.y-pull.eye.y)));
        assert!(pull.att.forward().y < -0.02);
        assert!(forward(-2.0,0.0).eye.y>neutral.eye.y);
        // Looking out of the side retains the full head displacement.
        let side = deg(90.0);
        assert!(forward(1.0,side).eye.y-forward(9.0,side).eye.y>0.035);
    }

    #[test]
    fn low_and_fast_is_wider_and_rougher_than_high() {
        let picture = |agl: f64| {
            let jet = JetFrame { agl, tas: 240.0, vel: V3::FORWARD * 240.0, ..Default::default() };
            let mut chase = Chase::default();
            let mut turned = 0.0f64;
            for _ in 0..240 {
                chase.follow(&jet, 1.0 / 60.0);
                turned = turned.max(chase.camera(&jet, Look::default(), &Eyes::default()).att.forward().angle_to(V3::FORWARD));
            }
            (chase.camera(&jet, Look::default(), &Eyes::default()).fov_y, turned)
        };
        let (low, high) = (picture(20.0), picture(900.0));
        assert!(low.0 > high.0 + deg(4.0) && low.1 > high.1 + 0.001 && low.1 < 0.03, "{low:?} {high:?}");
    }

    /// Looking up in a pull puts the jet lower in the picture and the place it is going to nearer the middle, and the picture is
    /// never rolled.
    #[test]
    fn the_space_it_turns_into_fills_the_picture() {
        let jet = JetFrame { vel: V3::FORWARD * 200.0, g: 8.0, tas: 200.0, ..Default::default() };
        let mut chase = Chase::default();
        chase.follow(&jet, 1.0);
        let eyes = |up: f64| Eyes { gaze: Look { right: 0.0, up: 0.7 * up }, up, ..Default::default() };
        for view in [View::Cockpit, View::Chase] {
            let of = |up: f64| camera(view, &jet, &chase, Look::default(), &eyes(up)).0;
            let place = V3::from_heading(0.0, deg(35.0)) * 2_000.0;
            let high = |c: &Camera, at: V3| c.project(1.6, at).map_or(9.0, |p| p.1);
            assert!(high(&of(1.0), place).abs() < high(&of(0.0), place).abs(), "{view:?}");
            assert!(of(1.0).att.right().y.abs() < 0.03, "{view:?}");
            if view == View::Chase {
                assert!(high(&of(1.0), jet.pos) < high(&of(0.0), jet.pos) - 0.15);
            }
        }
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
            for up in [0.0, 1.0] {
                let eyes = Eyes { gaze: Look { right: 0.3 * up, up: 0.75 * up }, up, ..Default::default() };
                let (c, _) = camera(View::Chase, &jet, &chase, Look::default(), &eyes);
                let (x, y) = c.project(16.0 / 9.0, jet.pos).expect("in front of the camera");
                assert!(x.abs() < 0.5 && y.abs() < 0.9, "{x} {y}");
            }
        }
    }

    #[test]
    fn aircraft_eye_matches_the_asset_and_the_chase_view_keeps_the_flight_path() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models");
        let swift = std::fs::read(root.join("swift_lod0.glb")).unwrap();
        let fighter = guns_render::models::Model::read(include_bytes!("../../../assets/models/f15_lod0.glb")).unwrap();
        let trainer = guns_render::models::Model::read(&swift).unwrap();
        for (kind, model) in [(JetKind::F22, fighter), (JetKind::Swift, trainer)] {
            let eye = model.locator("loc_eye").unwrap();
            for bank in [-60.0, 0.0, 60.0] {
                for climb in [-15.0, 0.0, 15.0] {
                    let att = Quat::from_heading_pitch_bank(0.0, deg(climb), deg(bank));
                    let jet = JetFrame { kind, att, vel: att.forward() * 170.0, agl: 250.0, tas: 170.0, g: 1.0, ..Default::default() };
                    assert!((fit(&jet).eye - eye).length() < 0.001, "{kind:?}: pilot eye and model disagree");
                    let mut chase = Chase::default();
                    chase.follow(&jet, 1.0);
                    for view in [View::Chase, View::Cockpit] {
                        let (cam, _) = camera(view, &jet, &chase, Look::default(), &Eyes::default());
                        let target = jet.pos + jet.vel * 4.0;
                        for aspect in [16.0 / 9.0, 8.0 / 9.0] {
                            let (x, y) = no_narrower(cam, aspect).project(aspect, target).unwrap();
                            assert!(x.abs() < 0.1 && y.abs() < 0.3, "{kind:?} {view:?} {bank} {climb} {x} {y}");
                        }
                    }
                }
            }
        }
    }
}
