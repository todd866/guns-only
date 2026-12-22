//! Where the helicopter is seen from, and what is written over the picture.

use crate::hands::Look;
use crate::helo::{HeloFlight, Job};
use crate::land::Land;
use guns_core::math::{lag, lerp, smoothstep, wrap_pi};
use guns_core::units::{FT, KT, deg};
use guns_core::{JetFrame, Quat, V3, v3};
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

const INK: Ink = [0.92, 0.95, 1.0, 1.0];
const QUIET: Ink = [0.62, 0.70, 0.78, 0.95];
const GO: Ink = [0.20, 1.0, 0.40, 0.95];
const AMBER: Ink = [1.0, 0.45, 0.04, 1.0];
const EDGE: Ink = [0.0, 0.02, 0.03, 0.55];
const SAFE: f32 = 90.0;

/// Speed, height and torque; the place to go; the thumb's spot; and, low down, how it drifts.
pub fn overlay(flight: &HeloFlight, frame: &guns_core::Frame, camera: &Camera, land: &dyn Land, thumb: bool, display: (u32, u32)) -> Overlay {
    let mut o = Overlay::new(display);
    let aircraft = &frame.player;
    let wide = o.width;
    let from = o.mark();
    let on_screen = |p: V3| {
        let (x, y) = camera.project(wide as f64 / HEIGHT as f64, p)?;
        Some([(x as f32 + 1.0) * 0.5 * wide, (1.0 - y as f32) * 0.5 * HEIGHT])
    };
    // A ring lying on the ground or deck.
    let lying = |o: &mut Overlay, middle: V3, radius: f64, width: f32, ink: Ink| {
        let at = |i: usize| on_screen(middle + V3::from_heading(i as f64 / 24.0 * guns_core::math::TAU, 0.0) * radius);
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
            lying(&mut o, goal + V3::UP * 0.15, if matches!(flight.sortie().job, Job::Winch { .. }) { 1.8 } else { 4.0 }, 3.0, ink);
        }
        if let Some([x, y]) = on_screen(goal + V3::UP * (2.0 + 0.02 * away)) {
            let (x, y) = (x.clamp(SAFE, wide - SAFE), y.clamp(SAFE, HEIGHT - 2.0 * SAFE));
            for side in [-9.0, 9.0] {
                o.line([x + side, y - 14.0], [x, y], 3.0, ink);
            }
            let far = if away > 950.0 { format!("{:.1} KM", away / 1000.0) } else { format!("{:.0} M", away) };
            o.text(&far, [x, y - 38.0], Align::Middle, 17.0, ink);
        }
    }
    if thumb && aircraft.alive {
        let place = flight.spot.place(&flight.helo);
        let ground = if let Some(ship) = flight.sortie().ship { ship.from.y } else { land.height(place.x, place.z) };
        let shown = V3 { y: ground + 0.2, ..place };
        lying(&mut o, shown, 3.0 + 0.012 * (shown - camera.eye).length(), 3.5, if flight.spot.landing { GO } else { INK });
    }

    // Numbers, where a crew says them: speed left, height right, torque in the middle.
    let y = HEIGHT - SAFE;
    let number = |o: &mut Overlay, x: f32, align: Align, value: String, name: &str, ink: Ink| {
        o.text(&value, [x, y - 30.0], align, 30.0, ink);
        o.text(name, [x, y + 8.0], align, 13.0, QUIET);
    };
    let ground_speed = aircraft.vel.flat().length() / KT;
    number(&mut o, SAFE, Align::Left, format!("{ground_speed:.0}"), "KNOTS", INK);
    let feet = (flight.helo.height.max(0.0) / FT).round();
    let climb = aircraft.vel.y / FT * 60.0;
    number(&mut o, wide - SAFE, Align::Right, format!("{feet:.0}"), "FEET UP", if climb < -900.0 && feet < 300.0 { AMBER } else { INK });
    let torque = aircraft.power / flight.helo.torque_limit();
    let ink = if torque > 1.0 { AMBER } else { INK };
    let (middle, half) = (wide * 0.5, 90.0);
    o.line([middle - half, y - 14.0], [middle + half, y - 14.0], 2.0, QUIET);
    o.line([middle - half, y - 14.0], [middle - half + 2.0 * half * (torque as f32).clamp(0.0, 1.1), y - 14.0], 7.0, ink);
    o.text("TORQUE", [middle, y + 8.0], Align::Middle, 13.0, QUIET);
    // Close to the ground: a dot that moves as the aircraft drifts, against a ring that stands for still.
    if flight.helo.height < 25.0 && !aircraft.on_ground {
        let (heading, _, _) = aircraft.att.heading_pitch_bank();
        let still = flight.sortie().ship.map_or(V3::ZERO, |_| frame.others.first().map_or(V3::ZERO, |s| s.vel.flat()));
        let v = aircraft.vel.flat() - if flight.sortie().job == Job::Deck { still } else { V3::ZERO };
        let nose = V3::from_heading(heading, 0.0);
        let (across, ahead) = (v.dot(V3::UP.cross(nose)) as f32, v.dot(nose) as f32);
        let at = [middle, y - 78.0];
        o.ring(at, 26.0, 2.0, QUIET);
        let p = [at[0] + (across * 9.0).clamp(-26.0, 26.0), at[1] - (ahead * 9.0).clamp(-26.0, 26.0)];
        o.ring(p, 3.5, 5.0, if v.length() < 0.8 { GO } else { INK });
    }
    if done {
        let words = match flight.landing {
            Some(l) => format!("DOWN AND SAFE   {}", l.grade(&flight.helo)),
            None => "ABOARD".into(),
        };
        o.text(&words, [middle, 250.0], Align::Middle, 28.0, GO);
    }
    o.shade_since(from, EDGE);
    o
}
