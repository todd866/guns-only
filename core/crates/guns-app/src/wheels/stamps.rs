//! Short, untimed flag runs on the through road. Shared by the two cars.
use super::*;
use guns_core::math::{atan2, sin_cos, sq};

#[derive(Clone, Copy, Debug)]
struct Gate {
    at: [f64; 2],
    yaw: f64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Stamps {
    gates: [Option<Gate>; 9],
    pub bits: u16,
    flash: [Option<(usize, f64)>; 2],
}

pub(super) const ANCHORS: [usize;3] = [3,13,20];

impl Stamps {
    pub fn progress(&self, run: usize) -> u16 {
        (self.bits >> (run * 3)) & 7
    }

    // A completed strip remains visitable without erasing either driver's stamps.
    pub fn target(&self, run: usize) -> Option<[f64;2]> {
        let bits = self.progress(run);
        let next = (0..3).find(|i| bits & (1 << i) == 0).unwrap_or(0);
        Some(self.gates[run * 3 + next]?.at)
    }

    // Reuse the surveyed highway rather than drawing a chord across a bend.
    pub fn place(&mut self, anchor: usize, road: &[[f64; 2]]) {
        let Some(run) = ANCHORS.iter().position(|&n| n == anchor) else {
            return;
        };
        let targets = [230., 510., 860.];
        let mut distance = 0.;
        let mut gates = [None; 3];
        let mut i = 0;
        for pair in road.windows(2) {
            let ([a, b], [x, z]) = (pair[0], pair[1]);
            let length = (sq(x - a) + sq(z - b)).sqrt();
            if length < 0.01 {
                continue;
            }
            while distance + length >= targets[i] {
                let t = (targets[i] - distance) / length;
                gates[i] = Some(Gate {
                    at: [a + t * (x - a), b + t * (z - b)],
                    yaw: atan2(x - a, z - b),
                });
                i += 1;
                if i == 3 {
                    self.gates[run * 3..run * 3 + 3].copy_from_slice(&gates);
                    return;
                }
            }
            distance += length;
        }
    }

    pub fn collect(&mut self, seat: usize, car: &Car, time: f64) -> bool {
        if car.wheels.iter().filter(|w| w.load > 0.).count() < 2 {
            return false;
        }
        for (i, gate) in self.gates.iter().enumerate() {
            let Some(g) = gate else { continue };
            if self.bits & (1 << i) != 0 {
                continue;
            }
            let (dx, dz) = (car.pos.x - g.at[0], car.pos.z - g.at[1]);
            if dx.abs().max(dz.abs()) > 14. {
                continue;
            }
            let (s, c) = sin_cos(g.yaw);
            if (dx * c - dz * s).abs() <= 10. && (dx * s + dz * c).abs() < 5. {
                self.bits |= 1 << i;
                self.flash[seat] = Some((i, time + 2.5));
                return true;
            }
        }
        false
    }

    // Pick a nearby uncollected flag ahead, or celebrate the one just earned.
    pub fn cue(&self, seat: usize, pos: V3, yaw: f64, time: f64) -> Option<([f64; 2], u16, bool)> {
        let (s, c) = sin_cos(yaw);
        let recent = self.flash[seat].filter(|&(_, until)| time < until);
        let i = if let Some((i, _)) = recent {
            i
        } else {
            self.gates
                .iter()
                .enumerate()
                .filter_map(|(i, g)| {
                    let g = g.as_ref()?;
                    let (x, z) = (g.at[0] - pos.x, g.at[1] - pos.z);
                    let d = x * x + z * z;
                    (self.bits & (1 << i) == 0
                        && d < 420. * 420.
                        && x * s + z * c > 0.
                        && (x * c - z * s).abs() < 90.)
                        .then_some((i, d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))?
                .0
        };
        Some((
            self.gates[i]?.at,
            self.progress(i / 3),
            recent.is_some(),
        ))
    }

    pub fn markers(&self, eye: V3, land: &dyn Land, out: &mut Vec<Body>) {
        for (i, gate) in self.gates.iter().enumerate() {
            let Some(g) = gate else { continue };
            let [x, z] = g.at;
            if sq(x - eye.x) + sq(z - eye.z) > sq(420.) {
                continue;
            }
            let (s, c) = sin_cos(g.yaw);
            for side in [-1., 1.] {
                let (x, z) = (x + side * 10. * c, z - side * 10. * s);
                out.push(Body {
                    shape: Shape::StageFlag,
                    at: v3(x, land.height(x, z), z),
                    scale: 1.25,
                    turn: Quat::from_heading_pitch_bank(
                        g.yaw + if side > 0. { 0. } else { core::f64::consts::PI },
                        0.,
                        0.,
                    ),
                    pose: [0.; 4],
                    vel: V3::ZERO,
                    tint: if self.bits & (1 << i) == 0 {
                        [0.03, 0.52, 1.]
                    } else {
                        [1., 0.65, 0.04]
                    },
                });
            }
        }
    }
}

#[test]
fn flags_share_progress_and_never_require_a_restart() {
    let mut w = Wheels::free_drive(&crate::Plain, None);
    w.add_second_player(&crate::Plain);
    w.get_out(&crate::Plain);
    for _ in 0..120 {
        w.tick(&crate::Plain, None, &[]);
    }
    let car = &w.companion().unwrap().car;
    let (x, z) = (car.pos.x, car.pos.z);
    let mut run = Stamps::default();
    run.place(3, &[[x, z - 510.], [x, z + 400.]]);
    assert_eq!(run.target(0),Some([x,z-280.]));
    assert!(run.collect(1, car, 2.));
    assert_eq!(run.bits, 2);
    let mut resumed=run.clone();
    resumed.bits=3;
    assert_eq!(resumed.target(0),Some([x,z+350.]));
    resumed.bits=7;
    assert_eq!(resumed.target(0),run.target(0));
    assert!(!run.collect(0, car, 2.));
    assert_eq!(run.cue(1, car.pos, 0., 3.).unwrap().1, 2);
    assert!(run.cue(1, car.pos, 0., 3.).unwrap().2);
    assert_eq!(run.cue(0, car.pos, 0., 3.).unwrap().0, [x, z + 350.]);
    assert_eq!(
        run.cue(1, car.pos, core::f64::consts::PI, 6.).unwrap().0,
        [x, z - 280.]
    );
    let mut moving = car.clone();
    moving.pos.z += 350.;
    assert!(run.collect(0, &moving, 7.));
    moving.pos.z = z - 280.;
    assert!(run.collect(1, &moving, 8.));
    assert_eq!(run.bits, 7);
    assert!(run.cue(1, car.pos, 0., 11.).is_none());
}
