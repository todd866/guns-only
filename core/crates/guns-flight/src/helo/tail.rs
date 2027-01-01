//! The tail: its rotor, the moving tailplane, the fin, and the body in the wind.

use super::data::{body, fins, tail};
use guns_core::math::{asin, atan2, lag, lerp, sin, sin_cos, smoothstep, sq};
use guns_core::units::{KT, deg, to_deg};
use guns_core::{V3, v3};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TailRotor {
    pub inflow: f64,
    /// Push, N, to the right; and the power it takes, W.
    pub thrust: f64,
    pub power: f64,
}

impl TailRotor {
    /// `pedal` is -1 right pedal's end of its travel .. 1 left's. `v` is its velocity through the air in
    /// body axes. Returns the force on the hub.
    pub fn step(&mut self, make: &super::data::Make, pedal: f64, v: V3, density: f64, speed: f64, dt: f64) -> V3 {
        let (s, c) = sin_cos(make.tail_cant);
        let axis = v3(c, s, 0.0);
        let tip = (speed * make.tail_omega * make.tail_radius).max(5.0);
        let climb = v.dot(axis);
        let across = v.reject(axis).length();
        let mu2 = sq(across / tip);
        let pitch = deg(lerp(tail::PITCH.0, tail::PITCH.1, 0.5 + 0.5 * pedal.clamp(-1.0, 1.0)));
        const SLOPE: f64 = 5.73;
        let most = 0.12 * make.tail_solidity;
        let ct = (0.5 * make.tail_solidity * SLOPE * (pitch / 3.0 * (1.0 + 1.5 * mu2) - 0.5 * (climb + self.inflow) / tip)).clamp(-most, most);
        let q = density * (guns_core::math::PI * make.tail_radius * make.tail_radius) * tip * tip;
        self.thrust = ct * q;
        let through = (sq(across) + sq(climb + self.inflow)).sqrt().max(3.0);
        let target = 1.2 * self.thrust / (2.0 * density * (guns_core::math::PI * make.tail_radius * make.tail_radius) * through);
        self.inflow += (target - self.inflow) * lag(dt, 0.06);
        self.power = (self.thrust * (climb + self.inflow)).max(-0.5 * q * tip * 0.002) + make.tail_solidity * 0.011 / 8.0 * (1.0 + 4.7 * mu2) * q * tip;
        let free = 1.0 - tail::BLOCKED * (1.0 - smoothstep(across, 0.0, 30.0 * KT));
        axis * (self.thrust * free)
    }
}

/// Between equally spaced values, `x` in steps from the first.
fn table(values: &[f64], x: f64) -> f64 {
    let at = x.clamp(0.0, values.len() as f64 - 1.0);
    let i = (at as usize).min(values.len() - 2);
    lerp(values[i], values[i + 1], at - i as f64)
}

/// Force at `body::AT` and moment (roll right, pitch up, yaw right) of the wind on the body, for its
/// velocity through the air in body axes. `extra` is more flat-plate area, square feet.
pub fn body(v: V3, density: f64, extra: f64) -> (V3, V3) {
    let speed = v.length();
    if speed < 0.1 {
        return (V3::ZERO, V3::ZERO);
    }
    let q = 0.5 * density * speed * speed;
    let ahead = if v.z < 0.0 { -1.0 } else { 1.0 };
    let alpha = to_deg(atan2(-v.y, (sq(v.z) + sq(v.x)).sqrt()));
    let beta = to_deg(atan2(v.x, v.z.abs()));
    let turned = beta.abs();
    let narrow = |t: &[f64], a: f64| table(t, (a + 30.0) / 5.0);
    let two = |near: &[f64], wide: &[f64]| if turned < 30.0 { table(near, turned / 5.0) } else { table(wide, (turned - 30.0) / 10.0) };
    let steep = if alpha.abs() <= 30.0 { narrow(&body::DRAG, alpha) } else { table(&body::DRAG_WIDE, (alpha + 90.0) / 10.0) };
    let drag = steep + two(&body::SLIP_DRAG, &body::SLIP_DRAG_WIDE) + body::REST + extra;
    // Lift and the turning moments fade once the flow no longer comes from ahead.
    let clean = 1.0 - smoothstep(alpha.abs(), 30.0, 90.0);
    let lift = narrow(&body::LIFT, alpha) * clean;
    let side = two(&body::SIDE, &body::SIDE_WIDE) * beta.signum();
    let along = v * (1.0 / speed);
    let force = -along * drag - V3::RIGHT.reject(along) * side + V3::UP.reject(along) * lift;
    let pitch = narrow(&body::PITCH, alpha) * clean * ahead;
    // Left to itself the body would swap ends.
    let yaw = -two(&body::YAW, &[body::YAW[6], 59.0, -30.0, -125.0, -220.0, -320.0, -420.0]) * beta.signum() * ahead;
    (force * (q * body::M2), v3(0.0, pitch, yaw) * (q * body::M3))
}

/// Tailplane setting, degrees leading edge up, that the automatic system wants at an airspeed: down
/// behind the rotor's wash when slow, level when fast.
pub fn tailplane_target(indicated: f64) -> f64 {
    let kt = indicated / KT;
    (42.0 - 0.67 * (kt - 30.0).clamp(0.0, 50.0) - 0.112 * (kt - 80.0).clamp(0.0, 67.0)).clamp(fins::TRAVEL.0, fins::TRAVEL.1)
}

/// Lift of a small wing at any angle.
fn wing(alpha: f64, slope: f64) -> (f64, f64) {
    let past = smoothstep(alpha.abs(), 0.24, 0.42);
    let s = sin(alpha);
    let cl = lerp(slope * alpha, 1.1 * sin(2.0 * alpha), past);
    (cl, 0.012 + 0.07 * cl * cl * (1.0 - past) + 1.2 * s * s * past)
}

/// Force of the tailplane, set `up` radians leading edge up, at `fins::PLANE`.
pub fn plane(v: V3, up: f64, density: f64, area: f64) -> V3 {
    let flow = v3(0.0, v.y, v.z);
    let speed = flow.length();
    if speed < 0.5 {
        return V3::ZERO;
    }
    let along = flow * (1.0 / speed);
    let alpha = atan2(-v.y, v.z) + up;
    let (cl, cd) = wing(alpha, fins::PLANE_SLOPE);
    // The body ahead takes some of the wind.
    let q = 0.5 * density * speed * speed * area * 0.75;
    (along.cross(V3::RIGHT) * cl - along * cd) * q
}

/// Force of the fin at `fins::FIN`.
pub fn fin(v: V3, density: f64) -> V3 {
    let flow = v3(v.x, 0.0, v.z);
    let speed = flow.length();
    if speed < 0.5 {
        return V3::ZERO;
    }
    let along = flow * (1.0 / speed);
    let beta = if v.z >= 0.0 { asin(along.x) } else { atan2(v.x, v.z) };
    let bias = if v.z > 0.0 { fins::FIN_BIAS * along.z } else { 0.0 };
    let (cl, cd) = wing(bias - beta, fins::FIN_SLOPE);
    let q = 0.5 * density * speed * speed * fins::FIN_AREA * 0.8;
    (V3::UP.cross(along) * cl - along * cd) * q
}
