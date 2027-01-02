//! Spend spare instance slots on the closest visible cars. Leave the
//! simulation picture untouched across cameras, shadows and repeated draws.
use super::{BODIES, Body, KINDS, Shape, TIERS, V3};
use guns_core::{Quat, v3};

#[derive(Default)]
pub(super) struct Traffic {
    candidates: Vec<(f64, usize)>,
    pub parts: Vec<Body>,
}

impl Traffic {
    /// `parked` are the cars in the car parks, which nobody simulates, and which of their models each is, if it can be seen.
    pub fn prepare(&mut self, bodies: &[Body], chosen: &mut Vec<u16>, counts: &mut [u32; KINDS * TIERS], eye: V3, rich: bool, parked: impl Iterator<Item = (Body, u16)>) {
        self.parts.clear();
        self.candidates.clear();
        let space = BODIES.saturating_sub(counts.iter().sum::<u32>() as usize);
        for (body, batch) in parked.take(space) {
            self.parts.push(body);
            chosen.push(batch);
            if batch != u16::MAX {
                counts[batch as usize] += 1;
            }
        }
        let stood = self.parts.len();
        let range = if rich { 82. } else { 54. };
        let room = BODIES.saturating_sub(counts.iter().sum::<u32>() as usize);
        let cap = (room / 6).min(if rich { 24 } else { 12 });
        if cap == 0 {
            return;
        }
        for (i, b) in bodies.iter().enumerate() {
            if b.shape != Shape::Car || chosen[i] == u16::MAX || b.scale < 0.1 {
                continue;
            }
            let d = (b.at - eye).length_sq();
            if d < range * range {
                self.candidates.push((d, i));
            }
        }
        self.candidates.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, i) in self.candidates.iter().take(cap) {
            let car = bodies[i];
            let occupied = car.pose[1] > 0.;
            if self.parts.len() - stood + 6 + usize::from(occupied) > room {
                break;
            }
            counts[chosen[i] as usize] -= 1;
            chosen[i] = (Shape::Saloon as u16) * TIERS as u16;
            counts[chosen[i] as usize] += 1;
            self.parts.push(Body { shape: Shape::SaloonTrim, ..car });
            self.parts.push(Body { shape: Shape::SaloonGlass, ..car });
            if occupied {
                self.parts.push(Body {
                    shape: Shape::Driver,
                    at: car.at + car.turn.rotate(v3(-0.372, 0.476, 1.037) * f64::from(car.scale)),
                    tint: [0.072, 0.098, 0.135],
                    scale: car.scale * 0.94,
                    pose: [0.; 4],
                    ..car
                });
            }
            for z in [2.70, 0.] {
                for h in [-1., 1.] {
                    let upright = if h < 0. { car.turn * Quat::from_axis_angle(V3::UP, std::f64::consts::PI) } else { car.turn };
                    let angle = h * f64::from(car.pose[0]);
                    self.parts.push(Body {
                        shape: Shape::SaloonWheel,
                        at: car.at + car.turn.rotate(v3(h * 0.768, 0.33, z) * f64::from(car.scale)),
                        turn: upright * Quat::from_axis_angle(V3::RIGHT, angle),
                        pose: [-angle as f32, 1., 0., 0.],
                        scale: 0.33 * car.scale,
                        ..car
                    });
                }
            }
        }
        for b in &self.parts[stood..] {
            let batch = b.shape as usize * TIERS;
            chosen.push(batch as u16);
            counts[batch] += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(z: f64) -> Body {
        Body {
            shape: Shape::Car,
            at: v3(0., 0., z),
            turn: Quat::IDENTITY,
            scale: 1.,
            vel: V3::FORWARD * 10.,
            tint: [0.4, 0.1, 0.2],
            pose: [0.72, 0., 0., 1.],
        }
    }

    #[test]
    fn near_cars_are_complete_or_keep_the_original_slot() {
        let mut traffic = Traffic::default();
        let cars = [car(20.), car(8.), car(1.), car(90.)];
        let base = Shape::Car as usize * TIERS;
        for room in [6, 5, 12, 0, 6] {
            let mut batches = [0; KINDS * TIERS];
            batches[base] = 3;
            batches[Shape::Bus as usize * TIERS] = (BODIES - 3 - room) as u32;
            let mut chosen = vec![base as u16; cars.len()];
            chosen[2] = u16::MAX;
            traffic.prepare(&cars, &mut chosen, &mut batches, V3::ZERO, true, core::iter::empty());
            let detailed = room / 6;
            assert_eq!(traffic.parts.len(), 6 * detailed);
            assert_eq!(chosen.len(), cars.len() + traffic.parts.len());
            assert_eq!(chosen[1] == Shape::Saloon as u16 * TIERS as u16, room >= 6);
            assert_eq!(chosen[0] == Shape::Saloon as u16 * TIERS as u16, room >= 12);
            assert_eq!(chosen[2], u16::MAX);
            assert_eq!(chosen[3], base as u16);
            assert_eq!(batches.iter().sum::<u32>() as usize, BODIES - room + 6 * detailed);
            assert_eq!(batches[Shape::SaloonWheel as usize * TIERS], 4 * detailed as u32);
        }
    }

    #[test]
    fn driver_and_glass_share_the_same_budget_as_the_wheels() {
        let mut b = car(0.);
        b.pose[1] = 1.;
        let mut traffic = Traffic::default();
        for room in [7, 6] {
            let mut batches = [0; KINDS * TIERS];
            let base = Shape::Car as usize * TIERS;
            batches[base] = 1;
            batches[Shape::Bus as usize * TIERS] = (BODIES - 1 - room) as u32;
            traffic.prepare(&[b], &mut vec![base as u16], &mut batches, V3::ZERO, true, core::iter::empty());
            if room == 6 {
                assert!(traffic.parts.is_empty());
                assert_eq!(batches[base], 1);
            } else {
                assert_eq!(traffic.parts.len(), 7);
                assert_eq!(traffic.parts[2].shape, Shape::Driver);
                assert_eq!(batches[base], 0);
            }
        }
    }

    #[test]
    fn traffic_wheels_roll_together_and_stay_on_the_axles_in_both_views() {
        let mut traffic = Traffic::default();
        let mut b = car(0.);
        b.turn = Quat::from_heading_pitch_bank(1.4, 0.08, -0.12);
        for eye in [V3::ZERO, V3::FORWARD * 80., V3::RIGHT * 5.] {
            let mut batches = [0; KINDS * TIERS];
            let base = Shape::Car as usize * TIERS;
            batches[base] = 1;
            traffic.prepare(&[b], &mut vec![base as u16], &mut batches, eye, false, core::iter::empty());
            if eye.z > 54. {
                assert!(traffic.parts.is_empty());
                continue;
            }
            assert_eq!(traffic.parts[0].pose[3], 1.);
            assert_eq!(traffic.parts[1].shape, Shape::SaloonGlass);
            for (i, w) in traffic.parts[2..].iter().enumerate() {
                let (foot, _) = super::super::road::patch(w);
                let on_car = b.turn.unrotate(foot - b.at);
                let expected = v3(if i % 2 == 0 { -0.768 } else { 0.768 }, 0., if i < 2 { 2.70 } else { 0. });
                assert!((on_car - expected).length() < 1e-6);
                assert!(w.turn.up().dot(b.turn.forward()) > 0.64);
                assert_eq!(w.vel, b.vel);
            }
        }
    }
}
