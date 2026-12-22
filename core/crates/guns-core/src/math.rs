//! Deterministic double-precision maths for the simulation.
//!
//! World frame: X east, Y up, Z north. Body frame: X right, Y up, Z forward.
//! Both are left-handed, as in the C# simulator this replaces, so its reference traces compare
//! directly. With the ordinary determinant cross product that means:
//! `right = up.cross(forward)`, `up = forward.cross(right)`, `forward = right.cross(up)`.
//!
//! Every transcendental goes through the pure-Rust `libm`, never the platform's, so the same
//! input gives the same bits on every target.

use core::ops::{Add, AddAssign, Div, Mul, MulAssign, Neg, Sub, SubAssign};

pub use core::f64::consts::{FRAC_PI_2, PI, TAU};

/// Standard gravity, m/s2.
pub const G0: f64 = 9.80665;

macro_rules! via_libm {
    ($($name:ident($($arg:ident),*) => $f:path;)*) => {
        $(#[inline] pub fn $name($($arg: f64),*) -> f64 { $f($($arg),*) })*
    };
}
via_libm! {
    sin(x) => libm::sin;
    cos(x) => libm::cos;
    tan(x) => libm::tan;
    atan(x) => libm::atan;
    atan2(y, x) => libm::atan2;
    exp(x) => libm::exp;
    ln(x) => libm::log;
    pow(x, y) => libm::pow;
    tanh(x) => libm::tanh;
    remainder(x, y) => libm::remainder;
}

#[inline]
pub fn sin_cos(x: f64) -> (f64, f64) {
    (sin(x), cos(x))
}

/// Arcsine that tolerates an argument a rounding error outside -1..1.
#[inline]
pub fn asin(x: f64) -> f64 {
    libm::asin(x.clamp(-1.0, 1.0))
}

/// Arccosine that tolerates an argument a rounding error outside -1..1.
#[inline]
pub fn acos(x: f64) -> f64 {
    libm::acos(x.clamp(-1.0, 1.0))
}

#[inline]
pub fn sq(x: f64) -> f64 {
    x * x
}

#[inline]
pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Where `x` lies between `a` and `b`, clamped to 0..1.
#[inline]
pub fn ramp(x: f64, a: f64, b: f64) -> f64 {
    if a == b {
        return if x < a { 0.0 } else { 1.0 };
    }
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// Hermite 0..1 between `a` and `b`.
#[inline]
pub fn smoothstep(x: f64, a: f64, b: f64) -> f64 {
    let t = ramp(x, a, b);
    t * t * (3.0 - 2.0 * t)
}

/// Move `x` toward `target` by at most `step`.
#[inline]
pub fn approach(x: f64, target: f64, step: f64) -> f64 {
    x + (target - x).clamp(-step, step)
}

/// Fraction of a first-order lag covered in `dt`, exact for any step length.
#[inline]
pub fn lag(dt: f64, tau: f64) -> f64 {
    if tau <= 0.0 { 1.0 } else { 1.0 - exp(-dt / tau) }
}

/// Wrap an angle into -PI..=PI.
#[inline]
pub fn wrap_pi(a: f64) -> f64 {
    let r = a - TAU * ((a + PI) / TAU).floor();
    if r <= -PI { r + TAU } else { r }
}

/// Wrap an angle into 0..TAU.
#[inline]
pub fn wrap_tau(a: f64) -> f64 {
    let r = a - TAU * (a / TAU).floor();
    if r >= TAU { 0.0 } else { r }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[inline]
pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    /// World up, and the body's up axis in body coordinates.
    pub const UP: V3 = v3(0.0, 1.0, 0.0);
    /// World east, and the body's right axis in body coordinates.
    pub const RIGHT: V3 = v3(1.0, 0.0, 0.0);
    /// World north, and the body's nose axis in body coordinates.
    pub const FORWARD: V3 = v3(0.0, 0.0, 1.0);

    #[inline]
    pub fn dot(self, b: V3) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }
    /// The determinant cross product. In these left-handed frames `up.cross(forward) == right`.
    #[inline]
    pub fn cross(self, b: V3) -> V3 {
        v3(self.y * b.z - self.z * b.y, self.z * b.x - self.x * b.z, self.x * b.y - self.y * b.x)
    }
    #[inline]
    pub fn length_sq(self) -> f64 {
        self.dot(self)
    }
    #[inline]
    pub fn length(self) -> f64 {
        self.length_sq().sqrt()
    }
    /// Unit vector, or zero when there is no direction to speak of.
    #[inline]
    pub fn unit(self) -> V3 {
        let l = self.length();
        if l < 1e-12 { V3::ZERO } else { self * (1.0 / l) }
    }
    /// Unit vector, or `fallback` when there is no direction to speak of.
    #[inline]
    pub fn unit_or(self, fallback: V3) -> V3 {
        let l = self.length();
        if l < 1e-12 { fallback } else { self * (1.0 / l) }
    }
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    #[inline]
    pub fn lerp(self, b: V3, t: f64) -> V3 {
        self + (b - self) * t
    }
    /// The part of this vector at right angles to the unit vector `n`.
    #[inline]
    pub fn reject(self, n: V3) -> V3 {
        self - n * self.dot(n)
    }
    /// Horizontal part.
    #[inline]
    pub fn flat(self) -> V3 {
        v3(self.x, 0.0, self.z)
    }
    #[inline]
    pub fn clamp_length(self, max: f64) -> V3 {
        let l = self.length();
        if l > max && l > 0.0 { self * (max / l) } else { self }
    }
    /// Angle between two directions, radians, accurate near 0 and PI.
    #[inline]
    pub fn angle_to(self, b: V3) -> f64 {
        atan2(self.cross(b).length(), self.dot(b))
    }
    /// Compass heading of the horizontal part: 0 north, positive toward east.
    #[inline]
    pub fn heading(self) -> f64 {
        atan2(self.x, self.z)
    }
    /// Angle above the horizon.
    #[inline]
    pub fn elevation(self) -> f64 {
        atan2(self.y, (self.x * self.x + self.z * self.z).sqrt())
    }
    /// Unit vector from a compass heading and an elevation above the horizon.
    #[inline]
    pub fn from_heading(heading: f64, elevation: f64) -> V3 {
        let (sh, ch) = sin_cos(heading);
        let (se, ce) = sin_cos(elevation);
        v3(sh * ce, se, ch * ce)
    }
    #[inline]
    pub fn to_f32(self) -> [f32; 3] {
        [self.x as f32, self.y as f32, self.z as f32]
    }
}

impl Add for V3 {
    type Output = V3;
    #[inline]
    fn add(self, b: V3) -> V3 {
        v3(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    #[inline]
    fn sub(self, b: V3) -> V3 {
        v3(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    #[inline]
    fn mul(self, s: f64) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl Mul<V3> for f64 {
    type Output = V3;
    #[inline]
    fn mul(self, v: V3) -> V3 {
        v * self
    }
}
impl Div<f64> for V3 {
    type Output = V3;
    #[inline]
    fn div(self, s: f64) -> V3 {
        v3(self.x / s, self.y / s, self.z / s)
    }
}
impl Neg for V3 {
    type Output = V3;
    #[inline]
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}
impl AddAssign for V3 {
    #[inline]
    fn add_assign(&mut self, b: V3) {
        *self = *self + b;
    }
}
impl SubAssign for V3 {
    #[inline]
    fn sub_assign(&mut self, b: V3) {
        *self = *self - b;
    }
}
impl MulAssign<f64> for V3 {
    #[inline]
    fn mul_assign(&mut self, s: f64) {
        *self = *self * s;
    }
}

/// Unit quaternion taking body coordinates to world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for Quat {
    fn default() -> Self {
        Quat::IDENTITY
    }
}

impl Quat {
    pub const IDENTITY: Quat = Quat { w: 1.0, x: 0.0, y: 0.0, z: 0.0 };

    #[inline]
    pub const fn new(w: f64, x: f64, y: f64, z: f64) -> Quat {
        Quat { w, x, y, z }
    }
    #[inline]
    pub fn length_sq(self) -> f64 {
        self.w * self.w + self.x * self.x + self.y * self.y + self.z * self.z
    }
    #[inline]
    pub fn normalized(self) -> Quat {
        let n = self.length_sq().sqrt();
        if n < 1e-12 { Quat::IDENTITY } else { self.scale(1.0 / n) }
    }
    #[inline]
    pub fn scale(self, s: f64) -> Quat {
        Quat::new(self.w * s, self.x * s, self.y * s, self.z * s)
    }
    #[inline]
    pub fn plus(self, b: Quat) -> Quat {
        Quat::new(self.w + b.w, self.x + b.x, self.y + b.y, self.z + b.z)
    }
    #[inline]
    pub fn conjugate(self) -> Quat {
        Quat::new(self.w, -self.x, -self.y, -self.z)
    }
    #[inline]
    pub fn dot(self, b: Quat) -> f64 {
        self.w * b.w + self.x * b.x + self.y * b.y + self.z * b.z
    }
    #[inline]
    pub fn is_finite(self) -> bool {
        self.w.is_finite() && self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    /// Body vector to world vector. Assumes the quaternion is normalised.
    #[inline]
    pub fn rotate(self, v: V3) -> V3 {
        let u = v3(self.x, self.y, self.z);
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
    /// World vector to body vector.
    #[inline]
    pub fn unrotate(self, v: V3) -> V3 {
        self.conjugate().rotate(v)
    }
    #[inline]
    pub fn right(self) -> V3 {
        self.rotate(V3::RIGHT)
    }
    #[inline]
    pub fn up(self) -> V3 {
        self.rotate(V3::UP)
    }
    #[inline]
    pub fn forward(self) -> V3 {
        self.rotate(V3::FORWARD)
    }
    /// From three orthonormal world directions.
    pub fn from_axes(right: V3, up: V3, forward: V3) -> Quat {
        let (m00, m01, m02) = (right.x, up.x, forward.x);
        let (m10, m11, m12) = (right.y, up.y, forward.y);
        let (m20, m21, m22) = (right.z, up.z, forward.z);
        let trace = m00 + m11 + m22;
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            Quat::new(0.25 * s, (m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s)
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
            Quat::new((m21 - m12) / s, 0.25 * s, (m01 + m10) / s, (m02 + m20) / s)
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
            Quat::new((m02 - m20) / s, (m01 + m10) / s, 0.25 * s, (m12 + m21) / s)
        } else {
            let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
            Quat::new((m10 - m01) / s, (m02 + m20) / s, (m12 + m21) / s, 0.25 * s)
        };
        q.normalized()
    }
    /// Attitude with the nose along `forward` and the wings rolled so that `up_hint` lies in the
    /// plane of symmetry, on the canopy side.
    pub fn look(forward: V3, up_hint: V3) -> Quat {
        let f = forward.unit_or(V3::FORWARD);
        let mut r = up_hint.cross(f);
        if r.length_sq() < 1e-12 {
            let spare = if f.y.abs() < 0.9 { V3::UP } else { V3::RIGHT };
            r = spare.cross(f);
        }
        let r = r.unit();
        Quat::from_axes(r, f.cross(r), f)
    }
    /// Heading 0 north and positive to the east, pitch positive nose up, bank positive right wing
    /// down.
    pub fn from_heading_pitch_bank(heading: f64, pitch: f64, bank: f64) -> Quat {
        let f = V3::from_heading(heading, pitch);
        let level_right = V3::from_heading(heading + FRAC_PI_2, 0.0);
        let level_up = f.cross(level_right);
        let (sb, cb) = sin_cos(bank);
        let r = level_right * cb - level_up * sb;
        Quat::from_axes(r, f.cross(r), f)
    }
    /// Rotation by `angle` about the unit `axis`, in the sense of the determinant cross product.
    pub fn from_axis_angle(axis: V3, angle: f64) -> Quat {
        let (s, c) = sin_cos(angle * 0.5);
        Quat::new(c, axis.x * s, axis.y * s, axis.z * s)
    }
    /// (heading, pitch, bank) of this attitude. Bank is taken as zero when the nose is vertical.
    pub fn heading_pitch_bank(self) -> (f64, f64, f64) {
        let f = self.forward();
        let r = self.right();
        let u = self.up();
        let pitch = f.elevation();
        if f.x * f.x + f.z * f.z < 1e-12 {
            return (wrap_tau((u * -f.y.signum()).heading()), pitch, 0.0);
        }
        (wrap_tau(f.heading()), pitch, atan2(-r.y, u.y))
    }
    /// Shortest-arc blend, for drawing between two ticks.
    pub fn nlerp(self, b: Quat, t: f64) -> Quat {
        let b = if self.dot(b) < 0.0 { b.scale(-1.0) } else { b };
        self.scale(1.0 - t).plus(b.scale(t)).normalized()
    }
}

impl Mul for Quat {
    type Output = Quat;
    #[inline]
    fn mul(self, b: Quat) -> Quat {
        let a = self;
        Quat::new(
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V3, b: V3) {
        assert!((a - b).length() < 1e-12, "{a:?} != {b:?}");
    }

    #[test]
    fn frames_are_left_handed_and_consistent() {
        close(V3::UP.cross(V3::FORWARD), V3::RIGHT);
        close(V3::FORWARD.cross(V3::RIGHT), V3::UP);
        close(V3::RIGHT.cross(V3::UP), V3::FORWARD);
        // East is to the right of a jet heading north.
        close(Quat::from_heading_pitch_bank(0.0, 0.0, 0.0).right(), V3::RIGHT);
    }

    #[test]
    fn heading_pitch_bank_round_trip() {
        for h in [0.0, 0.7, 2.4, 3.9, 6.1] {
            for p in [-1.4, -0.3, 0.0, 0.9, 1.5] {
                for b in [-3.0, -1.2, 0.0, 0.4, 2.9] {
                    let (h2, p2, b2) = Quat::from_heading_pitch_bank(h, p, b).heading_pitch_bank();
                    assert!((wrap_pi(h - h2)).abs() < 1e-9 && (p - p2).abs() < 1e-9 && wrap_pi(b - b2).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn right_bank_puts_the_right_wing_down() {
        let q = Quat::from_heading_pitch_bank(0.0, 0.0, 0.5);
        assert!(q.right().y < 0.0);
        // Pulling in a right bank turns the jet toward the east.
        assert!(q.up().x > 0.0);
    }

    #[test]
    fn rotate_and_unrotate_are_inverse() {
        let q = Quat::from_heading_pitch_bank(1.0, 0.4, -2.0);
        let v = v3(3.0, -7.0, 11.0);
        close(q.unrotate(q.rotate(v)), v);
        assert!((q.rotate(v).length() - v.length()).abs() < 1e-12);
    }

    #[test]
    fn look_faces_forward_with_the_canopy_up() {
        let f = V3::from_heading(2.0, 0.3);
        let q = Quat::look(f, V3::UP);
        close(q.forward(), f);
        assert!(q.up().y > 0.0 && q.right().y.abs() < 1e-12);
        // Straight up has no natural "up": it must still give a proper frame.
        let v = Quat::look(V3::UP, V3::UP);
        close(v.forward(), V3::UP);
        assert!((v.length_sq() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn angles_wrap() {
        assert!((wrap_pi(3.0 * PI) - PI).abs() < 1e-12);
        assert!((wrap_pi(-0.1 - TAU) + 0.1).abs() < 1e-12);
        assert!((wrap_tau(-0.1) - (TAU - 0.1)).abs() < 1e-12);
    }
}
