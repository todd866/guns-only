//! Where the helicopter is seen from, and what is written over the picture.

use crate::hands::Look;
use crate::helo::{HeloFlight, Job};
use crate::land::Land;
use guns_core::math::{lag, lerp, smoothstep, wrap_pi};
use guns_core::units::{FT, KT, deg};
use guns_core::{Frame, JetFrame, Quat, V3, v3};
use guns_flight::helo::jobs::Stage;
use guns_flight::helo::Holding;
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
    if aircraft.kind == guns_core::JetKind::Gunship {
        return tandem(aircraft, look, false);
    }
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
    /// How far it is, in feet.
    pub feet: bool,
    /// Something else writes speed and height: a phone has no room for these.
    pub small: bool,
    /// Where the cyclic and the pedals spring to on keys, which is nowhere until they are told: see [`HeloHands::middle`].
    pub middle: [f64; 3],
}

/// A small cross on the glass: where the cyclic is, as a stick seen from above, with the lever up its left and the pedals
/// underneath. The solid mark in each is the control as the servos have it; the hollow one is the middle the cyclic springs to;
/// the amber beyond it is what the stabilisation is adding. A control somebody else has is amber, and he says so above it.
pub fn cross(o: &mut Overlay, at: [f32; 2], k: f32, flight: &HeloFlight, middle: [f64; 3], whose: Option<(&'static str, Holding)>) {
    let from = o.mark();
    let (x, y) = (at[0], at[1]);
    let (r, reach) = (24.0 * k, 19.0 * k);
    let ((added, on), servos) = (flight.steadying(), flight.helo.servos);
    let mark = flight.trim();
    let (cyclic, lever, pedals) = whose.map_or((false, false, false), |(_, h)| (h.cyclic, h.lever, h.pedals));
    let ink = |theirs: bool, ink: Ink| if theirs { AMBER } else { ink };
    for (a, b) in [([x - r, y], [x + r, y]), ([x, y - r], [x, y + r])] {
        o.line(a, b, 1.5 * k, QUIET);
    }
    o.ring(at, r, 2.0 * k, ink(false, INK));
    // The cyclic: back is down in the picture.
    let stick = |pitch: f64, roll: f64| [x + roll as f32 * reach, y + pitch as f32 * reach];
    let mark = if middle != [0.0; 3] { middle } else { mark };
    if mark[0] != 0.0 || mark[1] != 0.0 {
        o.ring(stick(mark[0], mark[1]), 3.5 * k, 1.5 * k, QUIET);
    }
    let (own, now) = (stick(servos.pitch - added[0], servos.roll - added[1]), stick(servos.pitch, servos.roll));
    o.line([x, y], own, 2.5 * k, ink(cyclic, INK));
    o.ring(own, 4.0 * k, 4.0 * k, ink(cyclic, INK));
    if (now[0] - own[0]).abs() + (now[1] - own[1]).abs() > 0.5 {
        o.line(own, now, 2.0 * k, AMBER);
        o.ring(now, 3.0 * k, 3.0 * k, AMBER);
    }
    // The lever, up its left: up is up.
    let lx = x - r - 24.0 * k;
    o.line([lx, y - r], [lx, y + r], 2.0 * k, QUIET);
    let ly = y + r - 2.0 * r * servos.collective as f32;
    o.line([lx - 7.0 * k, ly], [lx + 7.0 * k, ly], 5.0 * k, ink(lever, INK));
    // The pedals, underneath: the right pedal goes right.
    let py = y + r + 11.0 * k;
    o.line([x - r, py], [x + r, py], 2.0 * k, QUIET);
    if mark[2] != 0.0 {
        o.ring([x + mark[2] as f32 * r, py], 3.5 * k, 1.5 * k, QUIET);
    }
    let px = x + servos.yaw as f32 * r;
    o.line([px, py - 5.0 * k], [px, py + 5.0 * k], 5.0 * k, ink(pedals, INK));
    // Stabilisation is worth a word only when it is off. Under it, whose the controls are.
    if !on {
        o.figures("STAB OFF", [x + r + 10.0 * k, y - r + 8.0 * k], Align::Left, 15.0 * k, AMBER);
    }
    if let Some((words, _)) = whose {
        o.figures(words, [x + r + 10.0 * k, y + 14.0 * k], Align::Left, 15.0 * k, AMBER);
    }
    o.shade_since(from, EDGE);
}

/// Where the cross goes: low on the left, clear of the numbers and of the ring that shows a drift.
fn crossed(s: &Seen) -> [f32; 2] {
    if s.small { [SAFE + 70.0, SAFE + 168.0] } else { [SAFE + 200.0, HEIGHT - SAFE - 52.0] }
}

/// Speed, height and torque; the place to go; and, low down, how it drifts.
pub fn write(o: &mut Overlay, s: &Seen) {
    let Seen { flight, frame, camera, land, .. } = *s;
    let aircraft = &frame.player;
    if s.inside && aircraft.kind == guns_core::JetKind::Gunship {
        return helmet(o, aircraft, camera);
    }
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
            crate::sheet::reading(o, [x,y-48.], if s.small { 1.2 } else { 1. }, &far, false);
        }
    }
    // The controls, for every device.
    if aircraft.alive {
        cross(o, crossed(s), 1.0, flight, s.middle, None);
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
        o.figures(&value, [x, y - 24.0], align, 32.0, ink);
        o.figures(name, [x, y], align, 14.0, QUIET);
    }
    let torque = aircraft.power / s.flight.helo.torque_limit();
    let ink = if torque > 1.0 { AMBER } else { INK };
    let (long, foot) = (130.0, y + 18.0);
    o.line([left, foot], [left + long, foot], 2.0, QUIET);
    o.line([left, foot], [left + long * (torque as f32).clamp(0.0, 1.1), foot], 7.0, ink);
    o.figures("TORQUE", [left, foot + 26.0], Align::Left, 14.0, QUIET);
}

pub fn tandem(jet: &JetFrame, look: Look, front: bool) -> (Camera, Seat) {
    let eye = if front { v3(0.0,0.37,2.98) } else { v3(0.0,0.79,1.47) };
    let att = jet.att * Quat::from_heading_pitch_bank(look.right, look.up - deg(9.0), 0.0);
    (Camera { eye: jet.pos + jet.att.rotate(eye), att, fov_y: deg(79.0), near: 0.04 }, Seat::Cockpit)
}

pub fn helmet(o: &mut Overlay, jet: &JetFrame, camera: &Camera) {
    let mark = o.mark();
    helmet_in(o, jet, camera, [0.0,0.0,o.width,HEIGHT]);
    o.project_since(mark, 0.8, |_| 1.0);
}

pub fn helmet_in(o: &mut Overlay, jet: &JetFrame, camera: &Camera, [left,top,w,h]: [f32;4]) {
    let ink = [0.25,1.0,0.45,0.94];
    let (x,y) = (left+w*0.5, top+h*0.5);
    // Keep speed, torque, heading, and height inside the clear upper canopy glass, off the side pillars and glare shield.
    let span = (w*0.21).min(300.0);
    let heading = guns_core::units::to_deg(camera.att.forward().heading()).round().rem_euclid(360.0) as u16 as f64;
    for (value,at) in [(heading,[x,y-h*0.28]), (jet.cas/KT,[x-span,y-h*0.18]),
                       (jet.agl.max(0.0)/FT,[x+span,y-h*0.18]), (jet.power*100.0,[x-span,y-h*0.115])] {
        o.figures(&format!("{value:.0}"),at,Align::Middle,28.0,ink);
        o.line([at[0]-37.0,at[1]+6.0],[at[0]+37.0,at[1]+6.0],2.0,ink);
    }
    if let Some((u,v)) = camera.project((w/h) as f64, jet.pos + jet.att.forward()*1000.0) {
        let (a,b) = (x+w*0.5*u as f32, y-h*0.5*v as f32);
        if a>left+28.0 && a<left+w-28.0 && b>top+15.0 && b<top+h-15.0 {
            for sign in [-1.0,1.0] {
                o.line([a+sign*25.0,b],[a+sign*8.0,b],2.0,ink);
                o.line([a+sign*8.0,b],[a,b+8.0],2.0,ink);
            }
        }
    }
    if jet.vel.flat().length()<14.0 {
        let v = camera.att.unrotate(jet.vel.flat());
        o.ring([x,y],16.0,2.0,ink);
        o.line([x,y],[x+v.x as f32*11.0,y-v.z as f32*11.0],2.0,ink);
    }

}
