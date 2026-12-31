//! A shared impact for two moving cars. Parked scenery still uses Car::bump.
use super::{Car, V3, sq};

struct Box2 {
    centre: V3,
    right: V3,
    ahead: V3,
    half: [f64; 2],
}

impl Box2 {
    fn of(car: &Car) -> Self {
        let m = car.make;
        let ahead = car.att.forward().flat().unit_or(V3::FORWARD);
        Self {
            centre: car.place(0., 0.5, 0.5 * (m.nose - m.tail)),
            right: V3::UP.cross(ahead),
            ahead,
            half: [0.5 * m.wide, 0.5 * (m.nose + m.tail)],
        }
    }

    fn radius(&self, axis: V3) -> f64 {
        self.half[0] * self.right.dot(axis).abs() + self.half[1] * self.ahead.dot(axis).abs()
    }
}

impl Car {
    pub fn bump_car(&mut self, other: &mut Car) {
        if (self.floor().y - other.floor().y).abs() >= 1.9 {
            return;
        }
        let a = Box2::of(self);
        let b = Box2::of(other);
        let delta = a.centre - b.centre;
        let mut normal = V3::ZERO;
        let mut depth = f64::INFINITY;
        for axis in [a.right, a.ahead, b.right, b.ahead] {
            let gap = delta.dot(axis);
            let overlap = a.radius(axis) + b.radius(axis) - gap.abs();
            if overlap <= 0. {
                return;
            }
            if overlap < depth {
                depth = overlap;
                normal = axis * if gap < 0. { -1. } else { 1. };
            }
        }

        // One contact at the middle of the overlapping bumper span. A centred
        // rear-end hit shouldn't twist either car just because a corner came first.
        let side = V3::UP.cross(normal);
        let offset = delta.dot(side);
        let lo = (offset - a.radius(side)).max(-b.radius(side));
        let hi = (offset + a.radius(side)).min(b.radius(side));
        let at = b.centre + side * (0.5 * (lo + hi)) + normal * (b.radius(normal) - 0.5 * depth);
        let ia = 1. / self.make.weight;
        let ib = 1. / other.make.weight;
        let separate = normal * (depth.min(0.25) * 0.6 / (ia + ib));
        self.pos += separate * ia;
        other.pos -= separate * ib;
        self.align_wheels();
        other.align_wheels();

        let lever = |car: &Car| (at - car.pos).cross(normal).y;
        let (ra, rb) = (lever(self), lever(other));
        let closing = (other.vel - self.vel).dot(normal) + other.spin.y * rb - self.spin.y * ra;
        if closing <= 0. {
            return;
        }
        let ya = ia / self.make.lazy[1];
        let yb = ib / other.make.lazy[1];
        let impulse = 1.15 * closing / (ia + ib + sq(ra) * ya + sq(rb) * yb);
        self.vel += normal * (impulse * ia);
        other.vel -= normal * (impulse * ib);
        self.spin.y += ra * impulse * ya;
        other.spin.y -= rb * impulse * yb;
        self.hit = self.hit.max(closing);
        other.hit = other.hit.max(closing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::makes::{BUGGY, RALLY};

    #[test]
    fn bumper_impulse_is_shared_once() {
        for make in [&BUGGY, &RALLY] {
            for offset in [0., 0.7] {
                let mut a = Car::new(&BUGGY, [0., 0.], 0., 0.);
                let mut b = Car::new(make, [offset, 0.1 - BUGGY.tail - make.nose], 0., 0.);
                b.vel = V3::FORWARD * 10.;
                let energy =
                    |c: &Car| c.make.weight * (c.vel.length_sq() + c.make.lazy[1] * sq(c.spin.y));
                let before = energy(&b);
                let momentum = b.vel * make.weight;
                a.bump_car(&mut b);
                assert!(a.speed() > 0. && b.speed() < 10.);
                assert!((a.vel * BUGGY.weight + b.vel * make.weight - momentum).length() < 1e-7);
                assert!(energy(&a) + energy(&b) < before);
                if offset == 0. {
                    assert!((a.speed() - b.speed() - 1.5).abs() < 1e-8);
                    assert!(a.spin.y.abs() + b.spin.y.abs() < 1e-10);
                }
                let after = [a.vel, b.vel];
                b.bump_car(&mut a);
                assert_eq!([a.vel, b.vel], after);
            }
        }
    }
}
