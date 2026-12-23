//! Where the helicopter is seen from, and what is written over the picture.

use crate::hands::Look;
use crate::helo::{HeloFlight, Job};
use crate::land::Land;
use guns_core::math::{lag, lerp, smoothstep, wrap_pi};
use guns_core::units::{FT, KT, deg};
use guns_core::{Frame, JetFrame, Quat, V3, v3};
use guns_flight::helo::jobs::Stage;
use guns_render::overlay::{Align, HEIGHT, Ink, Overlay};
use guns_render::{Camera, Seat, head};

/// The right-hand seat, as in the model.
const EYE: V3 = v3(0.61, 0.2235, 3.20);
const COCKPIT_FOV: f64 = 62.0;
const CHASE_FOV: f64 = 52.0;

/// The outside camera. It stays level, turns after the helicopter in its own time, and comes in close and
/// low to help with the last few metres.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeloChase {
    heading: Option<f64>,
    back: f64,
    /// How far it has gone round to the side to watch the winch, 0..1.
    beside: f64,
}

impl HeloChase {
    pub fn follow(&mut self, aircraft: &JetFrame, dt: f64) {
        let nose = aircraft.att.heading_pitch_bank().0;
        // Moving, look the way it goes; hovering, the way it points.
        let flat = aircraft.vel.flat();
        let going = smoothstep(flat.length(), 8.0, 25.0);
        let wanted = nose + wrap_pi(if flat.length() > 1.0 { flat.heading() - nose } else { 0.0 }).clamp(-0.6, 0.6) * going;
        let now = self.heading.unwrap_or(wanted);
        self.heading = Some(now + wrap_pi(wanted - now) * lag(dt, 0.45));
        let far = lerp(19.0, 25.0, smoothstep(flat.length(), 15.0, 60.0));
        self.back = if self.back == 0.0 { far } else { lerp(self.back, far, lag(dt, 1.0)) };
        let winching = f64::from(u8::from(aircraft.surfaces.rotors.hook.is_some()));
        self.beside = lerp(self.beside, winching, lag(dt, 0.9));
    }

    pub fn camera(&self, aircraft: &JetFrame, look: Look, land: &dyn Fn(V3) -> f64) -> Camera {
        let hook = aircraft.surfaces.rotors.hook.map_or(0.0, |h| -h[1] as f64);
        let low = 1.0 - smoothstep(aircraft.agl, 3.0, 30.0);
        // Low down, look from a little to one side, past the tail at where the wheels will go.
        let heading = self.heading.unwrap_or(0.0) + look.right + 0.42 * low * (1.0 - self.beside) - 1.15 * self.beside;
        let back = self.back * lerp(1.0, 0.85, low) + 0.6 * hook * self.beside;
        let pitch = deg(lerp(-6.5, -11.0, low)) + look.up - deg(4.0) * self.beside;
        let att = Quat::from_heading_pitch_bank(heading, pitch.clamp(-1.4, 1.2), 0.0);
        let middle = aircraft.pos + v3(0.0, lerp(1.6, -0.35 * hook, self.beside), 0.0);
        let mut eye = middle - att.forward() * back;
        eye.y = eye.y.max(land(eye) + 1.5);
        Camera { eye, att, fov_y: deg(CHASE_FOV), near: 0.3 }
    }
}

pub fn cockpit(aircraft: &JetFrame, look: Look) -> (Camera, Seat) {
    let motion = head::motion(aircraft);
    let turned = Quat::from_heading_pitch_bank(look.right, look.up - deg(3.0), 0.0);
    (Camera { eye: motion.eye(aircraft, EYE), att: aircraft.att * motion.applied(turned), fov_y: deg(COCKPIT_FOV), near: 0.05 }, Seat::Cockpit)
}

/// The same seat, by somebody who leans forward to see the ground over the panel.
pub fn leaning(aircraft: &JetFrame, look: Look) -> (Camera, Seat) {
    let (mut camera, seat) = cockpit(aircraft, Look { right: look.right + deg(4.0), up: look.up - deg(14.0) });
    camera.eye += aircraft.att.rotate(v3(0.02, 0.17, 0.20));
    (camera, seat)
}

/// From the left, a little ahead: where the snow can be seen coming along the helicopter from the tail.
pub fn beside(aircraft: &JetFrame, look: Look, land: &dyn Fn(V3) -> f64) -> (Camera, Seat) {
    let nose = V3::from_heading(aircraft.att.heading_pitch_bank().0, 0.0);
    let middle = aircraft.pos + nose * 3.0 + V3::UP * 0.8;
    let round = V3::from_heading(nose.heading() + deg(-68.0) + look.right, 0.0);
    let mut eye = middle + round * 34.0 + V3::UP * (7.0 - 20.0 * look.up);
    eye.y = eye.y.max(land(eye) + 2.0);
    (Camera { eye, att: Quat::look(middle - eye, V3::UP), fov_y: deg(CHASE_FOV), near: 0.3 }, Seat::Outside)
}

const INK: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.70, 0.78, 0.95];
const GO: Ink = [0.20, 1.0, 0.40, 0.95];
const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.55];
const SAFE: f32 = 90.0;
/// Just above the instrument panel, from the seat, looking ahead.
const GLARESHIELD: f32 = 720.0;

/// What it takes to write over the picture.
pub struct Seen<'a> {
    pub flight: &'a HeloFlight,
    pub frame: &'a Frame,
    pub camera: &'a Camera,
    pub land: &'a dyn Land,
    /// From the seat, where the dials say most of it and must not be written over.
    pub inside: bool,
    /// Flown with one thumb, which moves a circle on the ground.
    pub thumb: bool,
    /// How far it is, in feet.
    pub feet: bool,
    /// Something else writes speed and height: a phone has no room for these.
    pub small: bool,
}

/// Speed, height and torque; the place to go; the thumb's spot; and, low down, how it drifts.
pub fn write(o: &mut Overlay, s: &Seen) {
    let Seen { flight, frame, camera, land, .. } = *s;
    let aircraft = &frame.player;
    let wide = o.width;
    let from = o.mark();
    let on_screen = |p: V3| {
        let (x, y) = camera.project(wide as f64 / HEIGHT as f64, p)?;
        Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
    };
    // A ring lying on the ground or deck.
    let lying = |o: &mut Overlay, middle: V3, radius: f64, width: f32, ink: Ink| {
        let inside = |p: &[f32; 2]| (4.0..wide - 4.0).contains(&p[0]) && (4.0..HEIGHT - 4.0).contains(&p[1]);
        let at = |i: usize| on_screen(middle + V3::from_heading(i as f64 / 24.0 * guns_core::math::TAU, 0.0) * radius).filter(inside);
        for i in 0..24 {
            if let (Some(a), Some(b)) = (at(i), at(i + 1)) {
                o.line(a, b, width, ink);
            }
        }
    };
    let goal = flight.goal(land);
    let done = flight.stage() == Stage::Done;
    // Once someone is on the hook there is nowhere to go, only to stay.
    let hoisting = flight.pickup.is_some_and(|p| p.stage == Stage::Working);
    if let Some(goal) = goal.filter(|_| !done && !hoisting) {
        let away = (goal - aircraft.pos).length();
        let ink = if flight.stage() == Stage::Working { GO } else { AMBER };
        if away < 220.0 {
            lying(o, goal + V3::UP * 0.15, if matches!(flight.sortie().job, Job::Winch { .. }) { 1.8 } else { 4.0 }, 3.0, ink);
        }
        if let Some([x, y]) = on_screen(goal + V3::UP * (2.0 + 0.02 * away)) {
            // Never over the instrument panel.
            let foot = if s.inside { GLARESHIELD } else { HEIGHT - 2.0 * SAFE };
            let (x, y) = (x.clamp(SAFE, wide - SAFE), y.clamp(SAFE + 40.0, foot));
            for side in [-9.0, 9.0] {
                o.line([x + side, y - 14.0], [x, y], 3.0, ink);
            }
            let far = if s.feet { format!("{:.0} FT", (away / FT / 50.0).round() * 50.0) } else if away > 950.0 { format!("{:.1} KM", away / 1000.0) } else { format!("{:.0} M", away) };
            o.text(&far, [x, y - 38.0], Align::Middle, if s.small { 32.0 } else { 17.0 }, ink);
        }
    }
    if s.thumb && aircraft.alive {
        let place = flight.spot.place(&flight.helo);
        let ground = if let Some(ship) = flight.sortie().ship { ship.from.y } else { land.height(place.x, place.z) };
        let shown = V3 { y: ground + 0.2, ..place };
        lying(o, shown, 3.0 + 0.012 * (shown - camera.eye).length(), 3.5, if flight.spot.landing { GO } else { INK });
    }

    let middle = wide * 0.5;
    if !s.small {
        numbers(o, s);
    }
    // Close to the ground: a dot that moves as the aircraft drifts, against a ring that stands for still.
    if flight.helo.height < 25.0 && !aircraft.on_ground {
        let (heading, _, _) = aircraft.att.heading_pitch_bank();
        let still = flight.sortie().ship.map_or(V3::ZERO, |_| frame.others.first().map_or(V3::ZERO, |s| s.vel.flat()));
        let v = aircraft.vel.flat() - if flight.sortie().job == Job::Deck { still } else { V3::ZERO };
        let nose = V3::from_heading(heading, 0.0);
        let (across, ahead) = (v.dot(V3::UP.cross(nose)) as f32, v.dot(nose) as f32);
        let at = [middle, if s.inside { GLARESHIELD - 20.0 } else { HEIGHT - SAFE - 40.0 }];
        o.ring(at, 26.0, 2.0, QUIET);
        let p = [at[0] + (across * 9.0).clamp(-26.0, 26.0), at[1] - (ahead * 9.0).clamp(-26.0, 26.0)];
        o.ring(p, 3.5, 5.0, if v.length() < 0.8 { GO } else { INK });
    }
    o.shade_since(from, EDGE);
}

/// Speed on the left with the torque under it, as the jet's power is, and height on the right. From outside they
/// stand along the foot of the picture. From the seat that is the instrument panel, so there they stand on
/// either side of the view ahead, where the jet has them.
fn numbers(o: &mut Overlay, s: &Seen) {
    let (aircraft, middle) = (&s.frame.player, o.width * 0.5);
    let (left, right, y) = if s.inside { (middle - 480.0, middle + 480.0, HEIGHT * 0.5) } else { (SAFE, o.width - SAFE, HEIGHT - SAFE - 44.0) };
    let feet = (s.flight.helo.height.max(0.0) / FT).round();
    let sinking = aircraft.vel.y / FT * 60.0 < -900.0 && feet < 300.0;
    let speed = format!("{:.0}", aircraft.vel.flat().length() / KT);
    for (x, align, value, name, ink) in [
        (left, Align::Left, speed, "KNOTS", INK),
        (right, Align::Right, format!("{feet:.0}"), "FEET UP", if sinking { AMBER } else { INK }),
    ] {
        o.text(&value, [x, y - 24.0], align, 32.0, ink);
        o.text(name, [x, y], align, 14.0, QUIET);
    }
    let torque = aircraft.power / s.flight.helo.torque_limit();
    let ink = if torque > 1.0 { AMBER } else { INK };
    let (long, foot) = (130.0, y + 18.0);
    o.line([left, foot], [left + long, foot], 2.0, QUIET);
    o.line([left, foot], [left + long * (torque as f32).clamp(0.0, 1.1), foot], 7.0, ink);
    o.text("TORQUE", [left, foot + 26.0], Align::Left, 14.0, QUIET);
}
