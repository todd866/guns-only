//! A helicopter's own moving parts, and its rotors once they turn too fast to be seen as blades.
//!
//! At full speed a blade goes a quarter of the way to the next one's place between two pictures. Drawn
//! sharp it would seem to jump about, so each rotor becomes one flat shape: at every place in it, the share
//! of the time since the last picture that a blade was there.

use crate::affine::Affine;
use crate::models::Part;
use guns_core::frame::Rotors;
use guns_core::{JetFrame, JetKind, V3, math};

/// Faster than this, rad/s, blades are drawn as a blur.
const BLUR: f32 = 3.5;

/// What a part of a helicopter does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turning {
    Hub,
    /// How far round from the one over the tail, in quarters.
    Blade(u8),
    Tail,
    Tailplane,
    Optics,
    Strut(usize),
    /// Left, right and tail.
    Wheel(u8),
    /// Left and right.
    Door(u8),
    Cable,
    Hook,
    Rider,
    /// A small aeroplane's, on its nose.
    Propeller,
    /// The two halves of its door: the window goes up under the wing, and the rest hangs down.
    Hatch(bool),
    /// A tandem crew member's helmeted head, turning with the sight.
    CrewHead,
}

impl Turning {
    pub fn of(name: &str) -> Option<Turning> {
        Some(match name {
            "rotor" => Turning::Hub,
            "blade_1" => Turning::Blade(0),
            "blade_2" => Turning::Blade(1),
            "blade_3" => Turning::Blade(2),
            "blade_4" => Turning::Blade(3),
            "tail_rotor" => Turning::Tail,
            "tailplane" => Turning::Tailplane,
            "optics" | "mount" => Turning::Optics,
            "head_front" | "head_rear" => Turning::CrewHead,
            "leg_main_l" => Turning::Strut(0),
            "leg_main_r" => Turning::Strut(1),
            "leg_tail" => Turning::Strut(2),
            "wheel_main_l" => Turning::Wheel(0),
            "wheel_main_r" => Turning::Wheel(1),
            "wheel_tail" => Turning::Wheel(2),
            "cabin_l" => Turning::Door(0),
            "cabin_r" => Turning::Door(1),
            "cable" => Turning::Cable,
            "hook" => Turning::Hook,
            "survivor" => Turning::Rider,
            "propeller" => Turning::Propeller,
            "hatch_up" => Turning::Hatch(true),
            "hatch_down" => Turning::Hatch(false),
            _ => return None,
        })
    }

    /// These are outside and can be seen from the seat too.
    pub fn hangs(self) -> bool {
        matches!(self, Turning::Cable | Turning::Hook | Turning::Rider)
    }

    pub fn shown(self, r: &Rotors) -> bool {
        match self {
            Turning::Blade(_) => r.spin[0] < BLUR,
            Turning::Propeller => r.spin[0] < 4.0 * BLUR,
            Turning::Tail => r.spin[1] < 4.0 * BLUR,
            Turning::Cable | Turning::Hook => r.hook.is_some(),
            Turning::Rider => r.rider.is_some(),
            _ => true,
        }
    }

    /// Its movement in its own axes, which at rest are the body's.
    pub fn place(self, part: &Part, r: &Rotors) -> Affine {
        let about = |angle: f64| part.hinge.map_or(Affine::IDENTITY, |h| Affine::about(h.axis, angle));
        match self {
            // Anticlockwise from above is backwards about "up" in these axes.
            Turning::Hub => about(-r.turn[0] as f64),
            Turning::Optics => Affine::about(V3::UP, r.look[0] as f64).of(&Affine::about(V3::RIGHT, -r.look[1] as f64)),
            Turning::CrewHead => {
                let yaw = (r.look[0] as f64).clamp(-0.95, 0.95);
                let pitch = (r.look[1] as f64).clamp(-0.45, 0.35);
                Affine::about(V3::UP, yaw).of(&Affine::about(V3::RIGHT, -pitch))
            }
            Turning::Strut(k) => {
                let length = if k == 2 { 1.36 } else { 1.061 };
                Affine { y: V3::UP * (1.0 - r.squash[k] as f64 / length), ..Affine::IDENTITY }
            }
            Turning::Tail => about(-r.turn[1] as f64),
            Turning::Blade(k) => {
                let round = r.turn[0] as f64 + k as f64 * math::FRAC_PI_2;
                let out = part.middle.unit_or(-V3::FORWARD);
                Affine::about(out.cross(V3::UP).unit_or(V3::RIGHT), rise(r, round))
            }
            // Leading edge up is nose up.
            Turning::Tailplane => Affine::about(V3::RIGHT, -r.tailplane as f64),
            Turning::Wheel(k) => Affine { origin: V3::UP * r.squash[k as usize] as f64, ..Affine::about(V3::RIGHT, r.rolled as f64 / if k == 2 { 0.19 } else { 0.32 }) },
            Turning::Door(k) => {
                // Out of its frame first, then back along the rail.
                let open = r.doors[k as usize].clamp(0.0, 1.0) as f64;
                let side = if k == 0 { -1.0 } else { 1.0 };
                let out = 0.075 * math::smoothstep(open, 0.0, 0.08);
                Affine { origin: V3 { x: side * out, y: 0.0, z: -1.86 * math::smoothstep(open, 0.04, 1.0) }, ..Affine::IDENTITY }
            }
            // Clockwise for whoever sits behind it.
            Turning::Propeller => Affine::about(V3::FORWARD, -r.turn[0] as f64),
            Turning::Hatch(up) => {
                let open = math::smoothstep(r.doors[1].clamp(0.0, 1.0) as f64, 0.0, 1.0);
                // It shakes a little in the wind.
                let shake = 0.012 * open * math::sin(r.turn[0] as f64);
                Affine::about(V3::FORWARD, if up { -1.62 * open + shake } else { 2.75 * open + shake })
            }
            Turning::Cable => {
                let line = hook(r) - BOOM;
                let down = line.unit_or(-V3::UP);
                let side = down.cross(V3::FORWARD).unit_or(V3::RIGHT);
                Affine { x: side, y: -line, z: side.cross(down).unit_or(V3::FORWARD), origin: BOOM }
            }
            Turning::Hook => hung(hook(r), BOOM - hook(r)),
            Turning::Rider => {
                let at = place(r.rider);
                // Until they are on the hook they stand or float upright.
                hung(at, if r.hook.is_some() && (at - hook(r)).length() < 0.3 { BOOM - at } else { V3::UP })
            }
        }
    }
}

/// Where the cable leaves the boom, as in guns_flight::helo::winch.
const BOOM: V3 = V3 { x: 1.75, y: 0.98, z: 0.55 };

fn place(at: Option<[f32; 3]>) -> V3 {
    let [x, y, z] = at.unwrap_or_default().map(f64::from);
    V3 { x, y, z }
}
fn hook(r: &Rotors) -> V3 {
    place(r.hook)
}

/// Something that hangs from a place, with this way up.
fn hung(at: V3, up: V3) -> Affine {
    let up = up.unit_or(V3::UP);
    let side = up.cross(V3::FORWARD).unit_or(V3::RIGHT);
    Affine { x: side, y: up, z: side.cross(up), origin: at }
}

/// How far up a blade points, `round` from over the tail.
fn rise(r: &Rotors, round: f64) -> f64 {
    let (s, c) = math::sin_cos(round);
    r.cone as f64 + r.forward as f64 * c + r.left as f64 * s
}

/// Keep in step with `Disc` in shaders/rotor.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DiscUniforms {
    /// Middle, relative to the eye; and the radius.
    middle: [f32; 4],
    /// Toward the first blade's place at rest, a quarter turn on from there, and along the axis. In w: where
    /// blades begin, how wide they are, and how much each has turned since the last picture.
    x: [f32; 4],
    y: [f32; 4],
    z: [f32; 4],
    /// Turn, cone, and lean toward x and toward y.
    lie: [f32; 4],
    /// Blade colour, and the share of the radius where the coloured tip begins.
    paint: [f32; 4],
    tip: [f32; 4],
}

/// Main rotor and tail rotor, in body axes, as built in the model: hub, axis, radius, root, chord.
const HUB: V3 = V3 { x: 0.0, y: 1.697, z: 0.373 };
const LEAN: f64 = 3.0 * math::PI / 180.0;
const TAIL_HUB: V3 = V3 { x: 0.356, y: 1.943, z: -9.553 };
/// The middle of the small aeroplane's propeller, as in models/cub.py.
const PROPELLER: V3 = V3 { x: 0.0, y: 0.02, z: 1.95 };
const CANT: f64 = 20.0 * math::PI / 180.0;

/// A picture lasts about this long, seconds.
const PICTURE: f64 = 1.0 / 60.0;

pub fn discs(jet: &JetFrame, world: &Affine) -> impl ExactSizeIterator<Item = DiscUniforms> {
    let r = &jet.surfaces.rotors;
    let mut out = Vec::with_capacity(2);
    let tandem = jet.kind == JetKind::Gunship;
    let row = |v: V3, w: f64| [v.x as f32, v.y as f32, v.z as f32, w as f32];
    if jet.kind == JetKind::Cub {
        if r.spin[0] >= 4.0 * BLUR {
            out.push(DiscUniforms {
                middle: row(world.point(PROPELLER), 0.94),
                x: row(world.y, 0.07),
                y: row(world.x, 0.055),
                z: row(world.z, r.spin[0] as f64 * PICTURE),
                lie: [r.turn[0], 0.0, 0.0, 0.0],
                paint: [0.030, 0.031, 0.033, 0.90],
                tip: [0.42, 0.28, 0.03, 0.96],
            });
        }
        return out.into_iter();
    }
    if r.spin[0] >= BLUR {
        let (s, c) = math::sin_cos(LEAN);
        let axis = V3 { x: 0.0, y: c, z: s };
        // Over the tail, and then to the right.
        let (back, right) = (V3 { x: 0.0, y: s, z: -c }, V3::RIGHT);
        out.push(DiscUniforms {
            middle: row(world.point(HUB), if tandem { 7.3152 } else { 8.178 }),
            x: row(world.direction(back), 1.4),
            y: row(world.direction(right), if tandem { 0.533 } else { 0.527 }),
            z: row(world.direction(axis), r.spin[0] as f64 * PICTURE),
            lie: [r.turn[0], r.cone, r.forward, r.left],
            paint: if tandem { [0.045, 0.047, 0.05, 0.975] } else { [0.022, 0.023, 0.024, 0.945] },
            tip: if tandem { [0.16, 0.165, 0.17, 0.992] } else { [0.47, 0.30, 0.025, 0.972] },
        });
    }
    if r.spin[1] >= 4.0 * BLUR {
        let (s, c) = math::sin_cos(if tandem { 0.0 } else { CANT });
        let axis = V3 { x: c, y: s, z: 0.0 };
        let (back, up) = (-V3::FORWARD, V3 { x: -s, y: c, z: 0.0 });
        out.push(DiscUniforms {
            middle: if tandem { row(world.point(guns_core::v3(-0.42, 1.76, -8.7)), 1.4) } else { row(world.point(TAIL_HUB), 1.676) },
            x: row(world.direction(back), 0.22),
            y: row(world.direction(up), if tandem { 0.20 } else { 0.25 }),
            z: row(world.direction(axis), r.spin[1] as f64 * PICTURE),
            lie: [r.turn[1], 0.0, 0.0, 0.0],
            paint: if tandem { [0.06, 0.062, 0.065, 0.965] } else { [0.024, 0.025, 0.026, 0.86] },
            tip: if tandem { [0.23, 0.235, 0.24, 0.988] } else { [0.26, 0.07, 0.04, 0.95] },
        });
    }
    out.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Hinge;
    use guns_core::v3;

    fn blade() -> Part {
        Part { name: "blade_1".into(), parent: None, rest: Affine::IDENTITY, hinge: Some(Hinge { axis: V3::RIGHT, min: 0.0, max: 0.0 }), second_hinge: None, middle: v3(0.0, 0.0, -4.0) }
    }

    #[test]
    fn seen_from_above_it_goes_from_the_tail_to_the_right() {
        let hub = Part { hinge: Some(Hinge { axis: V3::UP, min: 0.0, max: 0.0 }), ..blade() };
        let r = Rotors { turn: [0.3, 0.0], ..Default::default() };
        assert!(Turning::Hub.place(&hub, &r).point(-V3::FORWARD).x > 0.2);
    }

    #[test]
    fn a_disc_leaning_forward_is_high_at_the_tail() {
        let r = Rotors { cone: 0.05, forward: 0.1, ..Default::default() };
        let tip = Turning::Blade(0).place(&blade(), &r).point(v3(0.0, 0.0, -8.0));
        assert!((tip.y - 8.0 * 0.15).abs() < 0.02, "{tip:?}");
        // The one over the nose has to be low.
        assert!(rise(&r, math::PI) < 0.0);
    }

    #[test]
    fn the_cable_ends_at_the_hook() {
        let r = Rotors { hook: Some([3.0, -12.0, 1.5]), ..Default::default() };
        let end = Turning::Cable.place(&blade(), &r).point(v3(0.0, -1.0, 0.0));
        assert!((end - v3(3.0, -12.0, 1.5)).length() < 1e-6, "{end:?}");
    }

    #[test]
    fn blades_give_way_to_a_blur() {
        let still = Rotors::default();
        let fast = Rotors { spin: [27.0, 124.0], ..still };
        assert!(Turning::Blade(2).shown(&still) && !Turning::Blade(2).shown(&fast));
        let discs = |rotors| discs(&JetFrame { surfaces: guns_core::frame::Surfaces { rotors, ..Default::default() }, ..Default::default() }, &Affine::IDENTITY).len();
        assert_eq!((discs(still), discs(fast)), (0, 2));
    }
}
