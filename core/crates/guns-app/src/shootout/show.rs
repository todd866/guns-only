//! What the shootout draws, put in the renderer's own terms: a camera for each corner of the display, the figures, the guns,
//! the lines of shots and what they leave. It only draws: nothing here goes back into the game.

use super::arena::{EYES, HEAD};
use super::rules::{Gun, OfGun, Rule};
use super::{Fighter, Shootout, TRACER, colours};
use crate::couch::PLACES;
use guns_core::math::{FRAC_PI_2, PI, TAU, cos, sin, wrap_pi};
use guns_core::units::deg;
use guns_core::{Quat, V3, v3};
use guns_render::hall::{Flat, One, Things, View, cut};
use guns_render::panes::Rect;
use guns_render::Camera;

/// How wide each corner looks from top to bottom, degrees: a whole picture, two side by side, and quarters.
fn fov(many: usize) -> f64 {
    deg(match many {
        1 => 75.0,
        2 => 70.0,
        _ => 80.0,
    })
}

const DARK: [f32; 3] = [0.030, 0.030, 0.035];
const STEEL: [f32; 3] = [0.17, 0.175, 0.18];
const PALE: [f32; 3] = [0.34, 0.35, 0.36];
const GLOVE: [f32; 3] = [0.20, 0.16, 0.09];

pub struct Show {
    /// The places that have a person in them, and the corner of the display each has.
    pub panes: Vec<usize>,
    pub corners: Vec<Rect>,
    /// Each person's eye, as it is drawn.
    pub views: Vec<View>,
    /// Everybody as they are drawn: feet, yaw and pitch.
    pub drawn: [(V3, f64, f64); PLACES],
    pub things: Things,
}

impl Show {
    /// `blend` is how far it is from the last step to this one.
    pub fn of(game: &Shootout, blend: f64, display: (u32, u32)) -> Show {
        let panes = game.panes();
        let many = panes.len().max(1);
        let seconds = game.time;
        let mut drawn = [(V3::ZERO, 0.0, 0.0); PLACES];
        for (k, pose) in drawn.iter_mut().enumerate() {
            let f = &game.fighters[k];
            let (was, yaw, pitch) = game.was[k];
            // Back on their feet somewhere else, or just brought down, is a jump and not a slide across the hangar.
            *pose = if (f.feet - was).length() > 5.0 || f.down.is_some() {
                (f.feet, f.yaw, f.pitch)
            } else {
                (was.lerp(f.feet, blend), yaw + wrap_pi(f.yaw - yaw) * blend, pitch + (f.pitch - pitch) * blend)
            };
        }
        let corners = cut(display, many);
        let views = panes.iter().enumerate().map(|(p, &k)| View { camera: camera(&game.fighters[k], drawn[k], seconds, many), at: corners[p] }).collect();
        let mut show = Show { panes, corners, views, drawn, things: Things::default() };
        for (k, pose) in drawn.into_iter().enumerate() {
            // Whoever looks does not see their own body, only their gun.
            let hide = show.panes.iter().position(|&p| p == k);
            figure(&game.fighters[k], k, pose, hide, seconds, &mut show.things.seen);
        }
        for &k in &show.panes {
            let held = if game.fighters[k].up() { held(&game.fighters[k], k) } else { Vec::new() };
            show.things.held.push(held);
        }
        show.flat(game);
        show
    }

    /// Shadows, the lines of shots, sparks and marks.
    fn flat(&mut self, game: &Shootout) {
        let things = &mut self.things;
        for part in &game.arena.parts {
            if part.mid.y <= part.half.y && part.half.x < 1.0 {
                let p = v3(part.mid.x, 0.065, part.mid.z);
                things.dark.push(Flat::disc(p, V3::UP, part.half.x as f32 * 1.85, [1.0; 3], 0.55));
            }
        }
        for (k, at) in self.drawn.iter().enumerate() {
            let lying = game.fighters[k].lying > 0.5;
            // The shadow of somebody up on the gantry is on the gantry, and of somebody falling fades on the way down.
            let under = game.arena.floor(at.0.x, at.0.z, at.0.y + 0.01);
            let above = (at.0.y - under).min(3.0);
            let strong = 0.42 * (1.0 - above / 3.0);
            if strong > 0.02 {
                things.dark.push(Flat::disc(v3(at.0.x, under + 0.012, at.0.z), V3::UP, if lying { 0.75 } else { 0.42 }, [1.0; 3], strong as f32));
            }
        }
        for m in &game.marks {
            things.dark.push(Flat::disc(m.at, m.way, 0.05, [1.0; 3], 0.6));
        }
        for t in &game.tracers {
            things.bright.push(Flat::line(t.from, t.to, 0.013, [1.0, 0.86, 0.5], (2.2 * (1.0 - t.age / TRACER)) as f32));
        }
        for s in &game.sparks {
            things.bright.push(Flat::facing(s.at, s.size as f32, s.tint, s.strong * (1.0 - s.age / s.life) as f32));
        }
    }
}

/// One eye: where it looks from. It rises and falls a little with the steps, is thrown by a shot, shakes when hurt, and
/// goes down with whoever it belongs to. `at` is their feet, yaw and pitch; `many` is how many share the display.
pub fn camera(f: &Fighter, at: (V3, f64, f64), seconds: f64, many: usize) -> Camera {
    let bob = 0.012 * sin(2.0 * f.stride) * f.speed().min(1.0);
    let shake = f.hurt.map_or(0.0, |(left, _)| 0.016 * (left / 1.4) * sin(52.0 * seconds));
    let pitch = f.pitch + f.rise + 0.014 * f.jolt + shake;
    let down = EYES * 0.66 * f.lying;
    Camera { eye: v3(at.0.x, at.0.y + EYES + bob - down, at.0.z), att: Quat::from_heading_pitch_bank(at.1, pitch, 0.45 * f.lying), fov_y: fov(many), near: 0.05 }
}

/// A box from one place to another: a limb.
fn limb(from: V3, to: V3, wide: f64) -> (V3, Quat, V3) {
    let along = to - from;
    (0.5 * (from + to), Quat::look(along.unit_or(V3::UP), V3::UP), v3(wide, wide, 0.5 * along.length() + wide))
}

/// Somebody as boxes in their own colour, with a dark window where they look, so that which way that is can be seen.
fn figure(f: &Fighter, k: usize, at: (V3, f64, f64), hide: Option<usize>, seconds: f64, out: &mut Vec<One>) {
    let colour = colours()[k];
    let dim = colour.map(|c| c * 0.6);
    let pale = colour.map(|c| (c * 0.65 + 0.3).min(1.0));
    let whole = Quat::from_heading_pitch_bank(at.1, 0.0, 0.0) * Quat::from_axis_angle(V3::RIGHT, f.lying * FRAC_PI_2);
    // The fallen are half there, and so is somebody nothing can hurt yet: they blink.
    let blink = f.safe > 0.0 && sin(seconds * TAU * 4.0) < 0.0;
    let fade = if f.down.is_some() || blink { 0.45 } else { 1.0 };
    let mut put = |mid: V3, att: Quat, half: V3, tint: [f32; 3]| {
        let mut one = One::new(at.0 + whole.rotate(mid), whole * att, half, tint).faint(fade);
        if let Some(p) = hide {
            one = one.hidden_from(p);
        }
        out.push(one);
    };
    // Each leg swings from the hip, and its knee bends as it comes forward.
    let going = f.speed().min(1.0);
    let swing = 0.55 * going;
    for (side, phase) in [(1.0, 0.0), (-1.0, PI)] {
        let (a, bend) = (swing * sin(f.stride + phase), 1.3 * swing * cos(f.stride + phase).max(0.0));
        let hip = v3(0.10 * side, 0.92, 0.0);
        let knee = hip + v3(0.0, -0.42 * cos(a), 0.42 * sin(a));
        let ankle = knee + v3(0.0, -0.42 * cos(a - bend), 0.42 * sin(a - bend));
        let (mid, turn, half) = limb(hip, knee, 0.085);
        put(mid, turn, half, dim);
        let (mid, turn, half) = limb(knee, ankle, 0.075);
        put(mid, turn, half, dim);
        put(ankle + v3(0.0, -0.035, 0.06), Quat::from_axis_angle(V3::RIGHT, a - bend), v3(0.07, 0.035, 0.13), DARK);
    }
    // The body, and the head with its window.
    put(v3(0.0, 0.95, 0.0), Quat::IDENTITY, v3(0.17, 0.10, 0.11), dim);
    put(v3(0.0, 1.22, 0.0), Quat::IDENTITY, v3(0.21, 0.20, 0.12), colour);
    put(v3(0.0, HEAD, 0.0), Quat::IDENTITY, v3(0.13, 0.13, 0.13), pale);
    put(v3(0.0, HEAD + 0.02, 0.125), Quat::IDENTITY, v3(0.09, 0.045, 0.012), DARK);
    // Both hands on the gun, which is held out in front.
    let sway = 0.03 * sin(f.stride) * going;
    for (shoulder, elbow, hand) in [
        (v3(0.26, 1.40, 0.0), v3(0.30, 1.15, 0.14 + sway), v3(0.13, 1.22, 0.40 + sway)),
        (v3(-0.26, 1.40, 0.0), v3(-0.22, 1.14, 0.20 - sway), v3(-0.04, 1.25, 0.52 - sway)),
    ] {
        let (mid, turn, half) = limb(shoulder, elbow, 0.07);
        put(mid, turn, half, colour);
        let (mid, turn, half) = limb(elbow, hand, 0.06);
        put(mid, turn, half, colour);
        put(hand, Quat::IDENTITY, v3(0.055, 0.05, 0.055), GLOVE);
    }
    let long = match f.gun {
        Gun::Hammer => v3(0.05, 0.07, 0.34),
        Gun::Dart => v3(0.03, 0.04, 0.24),
        Gun::Stock => v3(0.035, 0.05, 0.30),
    };
    put(v3(0.06, 1.24, 0.64 + sway), Quat::IDENTITY, long, STEEL);
}

/// The gun in somebody's own hands, in front of their eye and clear of what is too near to be drawn: thrown back by a shot,
/// dipped while it is filled, and with a band in their own colour. A heavy one is broader and a light one slimmer.
fn held(f: &Fighter, k: usize) -> Vec<One> {
    let att = Quat::from_heading_pitch_bank(f.yaw, f.pitch + f.rise, 0.0);
    let broad = match f.gun {
        Gun::Hammer => v3(1.25, 1.2, 1.1),
        Gun::Dart => v3(0.85, 0.85, 0.9),
        Gun::Stock => v3(1.0, 1.0, 1.0),
    };
    let fill = Rule::Gun(f.gun, OfGun::Load).value();
    let dip = f.load.map_or(0.0, |left| 0.2 * sin(FRAC_PI_2 * 2.0 * (1.0 - left / fill)));
    let going = f.speed().min(1.0);
    let (sway, rise) = (0.004 * sin(f.stride) * going, 0.007 * sin(2.0 * f.stride) * going);
    // The middle of the body of it.
    let from = f.eye() + att.rotate(v3(0.19 + sway, -0.17 + rise - dip, 0.64 - 0.07 * f.jolt));
    let mut out = Vec::new();
    let mut put = |at: V3, half: V3, tint: [f32; 3], turned: Quat| out.push(One::new(from + att.rotate(at), att * turned, v3(half.x * broad.x, half.y * broad.y, half.z * broad.z), tint));
    put(v3(0.0, 0.0, 0.0), v3(0.032, 0.05, 0.20), PALE, Quat::IDENTITY);
    put(v3(0.0, 0.018, 0.40), v3(0.016, 0.016, 0.21), STEEL, Quat::IDENTITY);
    put(v3(0.0, -0.075, 0.16), v3(0.02, 0.055, 0.025), DARK, Quat::IDENTITY);
    put(v3(0.0, 0.068, -0.02), v3(0.01, 0.018, 0.04), DARK, Quat::IDENTITY);
    put(v3(0.0, 0.052, 0.20), v3(0.034, 0.006, 0.05), colours()[k], Quat::IDENTITY);
    put(v3(0.0, -0.11, -0.14), v3(0.024, 0.07, 0.035), DARK, Quat::from_axis_angle(V3::RIGHT, 0.35));
    put(v3(0.0, -0.14, -0.13), v3(0.048, 0.04, 0.05), GLOVE, Quat::IDENTITY);
    put(v3(0.0, -0.005, -0.32), v3(0.026, 0.04, 0.13), PALE, Quat::IDENTITY);
    out
}
