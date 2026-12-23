//! A turn, a stretch and a move: how one thing sits inside another.

use guns_core::{Quat, V3, math};

/// Four columns, as a shader has them.
pub type Mat4 = [[f32; 4]; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Where the three axes end up, and where the origin does.
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub origin: V3,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { x: V3::RIGHT, y: V3::UP, z: V3::FORWARD, origin: V3::ZERO };
    /// Squeezes everything to one point, so it is never drawn.
    pub const HIDDEN: Affine = Affine { x: V3::ZERO, y: V3::ZERO, z: V3::ZERO, origin: V3::ZERO };

    #[inline]
    pub fn new(att: Quat, origin: V3) -> Affine {
        Affine { x: att.right(), y: att.up(), z: att.forward(), origin }
    }

    /// Turn by `angle` about the unit `axis` through the origin.
    #[inline]
    pub fn about(axis: V3, angle: f64) -> Affine {
        let (s, c) = math::sin_cos(angle);
        let spin = |v: V3| v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1.0 - c));
        Affine { x: spin(V3::RIGHT), y: spin(V3::UP), z: spin(V3::FORWARD), origin: V3::ZERO }
    }

    #[inline]
    pub fn direction(&self, d: V3) -> V3 {
        self.x * d.x + self.y * d.y + self.z * d.z
    }
    #[inline]
    pub fn point(&self, p: V3) -> V3 {
        self.direction(p) + self.origin
    }
    /// This placement applied after `inner`.
    #[inline]
    pub fn of(&self, inner: &Affine) -> Affine {
        Affine { x: self.direction(inner.x), y: self.direction(inner.y), z: self.direction(inner.z), origin: self.point(inner.origin) }
    }
    /// Back again, for a placement that neither stretches nor squeezes.
    #[inline]
    pub fn undone(&self) -> Affine {
        let back = |v: V3| V3 { x: self.x.dot(v), y: self.y.dot(v), z: self.z.dot(v) };
        Affine { x: back(V3::RIGHT), y: back(V3::UP), z: back(V3::FORWARD), origin: -back(self.origin) }
    }
    /// The same placement seen in a mirror that swaps left and right.
    #[inline]
    pub fn mirrored(&self) -> Affine {
        let flip = |v: V3| V3 { x: -v.x, ..v };
        Affine { x: -flip(self.x), y: flip(self.y), z: flip(self.z), origin: flip(self.origin) }
    }

    /// Three rows, ready for `dot(row, vec4f(p, 1.0))` in a shader.
    #[inline]
    pub fn rows(&self) -> [[f32; 4]; 3] {
        let row = |a: f64, b: f64, c: f64, d: f64| [a as f32, b as f32, c as f32, d as f32];
        [
            row(self.x.x, self.y.x, self.z.x, self.origin.x),
            row(self.x.y, self.y.y, self.z.y, self.origin.y),
            row(self.x.z, self.y.z, self.z.z, self.origin.z),
        ]
    }

    /// This placement followed by a projection.
    #[inline]
    pub fn projected(&self, m: &Mat4) -> Mat4 {
        let column = |v: V3, w: f64| core::array::from_fn(|i| (m[0][i] as f64 * v.x + m[1][i] as f64 * v.y + m[2][i] as f64 * v.z + m[3][i] as f64 * w) as f32);
        [column(self.x, 0.0), column(self.y, 0.0), column(self.z, 0.0), column(self.origin, 1.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_core::v3;

    fn close(a: V3, b: V3) {
        assert!((a - b).length() < 1e-9, "{a:?} != {b:?}");
    }

    #[test]
    fn placements_combine_in_order() {
        let outer = Affine::new(Quat::from_heading_pitch_bank(0.4, 0.2, -0.9), v3(5.0, 1.0, 2.0));
        let inner = Affine { origin: v3(0.0, 0.0, 3.0), ..Affine::about(V3::UP, 0.7) };
        let p = v3(0.3, -0.2, 1.5);
        close(outer.of(&inner).point(p), outer.point(inner.point(p)));
    }

    #[test]
    fn undoing_a_placement_brings_a_point_back() {
        let a = Affine::new(Quat::from_heading_pitch_bank(0.4, 0.2, -0.9), v3(5.0, 1.0, 2.0));
        let p = v3(0.3, -0.2, 1.5);
        close(a.undone().point(a.point(p)), p);
    }

    #[test]
    fn a_turn_matches_the_quaternion() {
        let axis = v3(1.0, 2.0, -0.5).unit();
        let p = v3(0.3, -0.2, 1.5);
        close(Affine::about(axis, 1.1).point(p), Quat::from_axis_angle(axis, 1.1).rotate(p));
    }

    #[test]
    fn a_mirrored_placement_moves_mirrored_points_to_the_mirror_image() {
        let a = Affine { origin: v3(1.0, 2.0, 3.0), ..Affine::about(v3(0.2, 0.9, 0.1).unit(), 0.8) };
        let flip = |v: V3| v3(-v.x, v.y, v.z);
        let p = v3(0.4, -1.0, 2.0);
        close(a.mirrored().point(flip(p)), flip(a.point(p)));
    }
}
