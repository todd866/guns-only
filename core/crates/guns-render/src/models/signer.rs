//! The pilot who talks with his hands, made from sums when he is first needed: a helmet, two arms and two gloves with every
//! finger joint a part of its own, because the signs are the whole of what he is for. Sizes are an ordinary man's in thick
//! gloves. Each part is modelled about the joint it turns on; jets/signs.rs puts them where they go.

use super::textures::Picture;
use super::{Affine, Corner, MATERIALS, Model, ModelError, Part, flat};
use guns_core::math::{FRAC_PI_2, PI, TAU, cos, pow, sin};
use guns_core::{V3, v3};

/// Gloves in two colours, so that the palm and the back of a hand are never taken for each other.
#[derive(Clone, Copy, PartialEq)]
enum Paint {
    Palm,
    Back,
    Sleeve,
    Shell,
    Mask,
    Strap,
    Edge,
    Seam,
}
/// Display colour, then roughness, in the order of [`Paint`].
const PALETTE: [[u8; 4]; 8] = [
    [246, 232, 200, 175],
    [214, 164, 82, 185],
    [92, 104, 78, 200],
    [214, 216, 212, 80],
    [34, 36, 38, 150],
    [52, 56, 48, 180],
    [70, 72, 72, 120],
    [120, 84, 40, 190],
];
/// Texels to a side of one colour.
const CELL: u32 = 16;

/// Where each finger starts in the hand, from the thumb, how long its three pieces are, and how thick at each end. The thumb
/// of a right hand is at -x, the fingers point up y, and the palm faces z.
pub const FINGERS: [([f64; 3], [f64; 3], [f64; 2]); 5] = [
    ([-0.034, 0.030, 0.006], [0.050, 0.036, 0.0], [0.0150, 0.0135]),
    ([-0.036, 0.104, 0.0], [0.044, 0.028, 0.021], [0.0122, 0.0108]),
    ([-0.0125, 0.109, 0.0], [0.049, 0.032, 0.022], [0.0125, 0.0110]),
    ([0.0125, 0.106, 0.0], [0.045, 0.030, 0.021], [0.0120, 0.0106]),
    ([0.036, 0.097, 0.0], [0.035, 0.023, 0.019], [0.0112, 0.0100]),
];

/// The colours and the detail of his skin, as pictures already worked out.
pub fn skin() -> Result<[Vec<u8>; 2], ModelError> {
    let (width, height) = (CELL * PALETTE.len() as u32, CELL);
    let texels = (0..width * height).map(|i| PALETTE[(i % width / CELL) as usize]).collect();
    flat::flatten(Picture { width, height, texels }, Picture { width, height, texels: vec![[128, 128, 255, 0]; (width * height) as usize] })
}

struct Making {
    parts: Vec<Part>,
    corners: Vec<Corner>,
    indices: Vec<u32>,
    material: u8,
}

impl Making {
    fn part(&mut self, name: String) {
        self.parts.push(Part { name, parent: None, rest: Affine::IDENTITY, hinge: None, second_hinge: None, middle: V3::ZERO });
    }

    fn corner(&mut self, pos: V3, normal: V3, paint: Paint) -> u32 {
        let owner = [self.parts.len() as u8 - 1, self.material, 0, 0];
        self.corners.push(Corner { pos, normal: normal.unit_or(V3::UP), uv: [(paint as u32 as f32 + 0.5) / PALETTE.len() as f32, 0.5], owner });
        self.corners.len() as u32 - 1
    }

    /// Whichever way round has its outside where its corners face.
    fn triangle(&mut self, t: [u32; 3]) {
        let [a, b, c] = t.map(|i| self.corners[i as usize]);
        let out = (b.pos - a.pos).cross(c.pos - a.pos).dot(a.normal + b.normal + c.normal);
        self.indices.extend(if out >= 0.0 { t } else { [t[0], t[2], t[1]] });
    }

    /// Rows of as many corners each, joined to their neighbours.
    fn join(&mut self, rows: &[Vec<u32>]) {
        for pair in rows.windows(2) {
            for k in 0..pair[0].len() - 1 {
                self.triangle([pair[0][k], pair[1][k], pair[0][k + 1]]);
                self.triangle([pair[0][k + 1], pair[1][k], pair[1][k + 1]]);
            }
        }
    }

    /// Part of a ball: down from its top, and round from the front, radians.
    fn shell(&mut self, at: V3, r: V3, [top, foot]: [f64; 2], [from, to]: [f64; 2], [highs, rounds]: [u32; 2], paint: Paint) {
        let rows: Vec<Vec<u32>> = (0..=highs)
            .map(|i| {
                let u = top + (foot - top) * f64::from(i) / f64::from(highs);
                (0..=rounds)
                    .map(|k| {
                        let n = on_ball(u, from + (to - from) * f64::from(k) / f64::from(rounds));
                        self.corner(at + v3(n.x * r.x, n.y * r.y, n.z * r.z), v3(n.x / r.x, n.y / r.y, n.z / r.z), paint)
                    })
                    .collect()
            })
            .collect();
        self.join(&rows);
    }

    fn ball(&mut self, at: V3, r: V3, paint: Paint) {
        self.shell(at, r, [0.01, PI - 0.01], [0.0, TAU], [8, 14], paint);
    }

    /// A sausage from one place to another, round at both ends.
    fn rod(&mut self, a: V3, b: V3, [r0, r1]: [f64; 2], rounds: u32, ends: u32, paint: impl Fn(V3) -> Paint) {
        let way = (b - a).unit_or(V3::UP);
        let side = way.cross(if way.z.abs() < 0.9 { V3::FORWARD } else { V3::RIGHT }).unit();
        let (other, long) = (way.cross(side), (b - a).length());
        let step = |i: u32| FRAC_PI_2 * f64::from(i) / f64::from(ends);
        let near = (0..=ends).map(|i| (-r0 * cos(step(i).max(0.03)), r0 * sin(step(i).max(0.03)), -cos(step(i))));
        let far = (0..=ends).map(|i| (long + r1 * sin(step(i).min(1.54)), r1 * cos(step(i).min(1.54)), sin(step(i))));
        let rows: Vec<Vec<u32>> = near
            .chain(far)
            .map(|(along, r, tilt)| {
                (0..=rounds)
                    .map(|k| {
                        let turn = TAU * f64::from(k) / f64::from(rounds);
                        let out = side * cos(turn) + other * sin(turn);
                        let n = out * (1.0 - tilt * tilt).max(0.0).sqrt() + way * tilt;
                        self.corner(a + way * along + out * r, n, paint(n))
                    })
                    .collect()
            })
            .collect();
        self.join(&rows);
    }

    /// Rounded boxes one above another: height, half width, half depth, and how far ahead.
    fn slab(&mut self, rings: &[[f64; 4]], rounds: u32, square: f64, paint: impl Fn(V3, f64) -> Paint) {
        let bow = |x: f64, p: f64| pow(x.abs(), p).copysign(x);
        let p = 2.0 / square;
        let rows: Vec<Vec<u32>> = (0..rings.len())
            .map(|i| {
                let ([y, w, d, z], before, after) = (rings[i], rings[i.saturating_sub(1)], rings[(i + 1).min(rings.len() - 1)]);
                let slope = (((before[1] + before[2]) - (after[1] + after[2])) * 0.5 / (after[0] - before[0]).max(1e-9)).clamp(-6.0, 6.0);
                (0..=rounds)
                    .map(|k| {
                        let turn = TAU * f64::from(k) / f64::from(rounds);
                        let (c, s, least) = (cos(turn), sin(turn), w.min(d));
                        let n = v3(bow(c, 2.0 - p) / w * least, slope, bow(s, 2.0 - p) / d * least).unit_or(V3::UP);
                        self.corner(v3(w * bow(c, p), y, z + d * bow(s, p)), n, paint(n, y))
                    })
                    .collect()
            })
            .collect();
        self.join(&rows);
    }

    fn hand_and_arm(&mut self) {
        // Both pieces of the arm hang along y from the joint nearer the body.
        self.part("signer_upper_r".into());
        self.rod(V3::ZERO, V3::UP * 0.28, [0.062, 0.050], 14, 4, |_| Paint::Sleeve);
        self.part("signer_fore_r".into());
        self.rod(V3::ZERO, V3::UP * 0.20, [0.049, 0.038], 14, 4, |_| Paint::Sleeve);
        self.rod(V3::UP * 0.195, V3::UP * 0.205, [0.041; 2], 14, 4, |_| Paint::Strap);
        let glove = |n: V3| if n.z > 0.25 { Paint::Palm } else { Paint::Back };
        self.part("signer_palm_r".into());
        let palm = [
            [-0.086, 0.001, 0.001, 0.0],
            [-0.085, 0.041, 0.031, 0.0],
            [-0.040, 0.036, 0.028, 0.0],
            [-0.012, 0.033, 0.024, 0.0],
            [0.012, 0.037, 0.021, 0.001],
            [0.045, 0.046, 0.020, 0.001],
            [0.085, 0.049, 0.0175, 0.0],
            [0.104, 0.047, 0.0145, 0.0],
            [0.112, 0.040, 0.009, 0.0],
            [0.114, 0.001, 0.001, 0.0],
        ];
        self.slab(&palm, 20, 3.2, |n, y| if (-0.05..-0.03).contains(&y) { Paint::Seam } else { glove(n) });
        // The ball of the thumb.
        self.rod(v3(-0.022, 0.022, 0.009), v3(-0.034, 0.040, 0.010), [0.0195, 0.0170], 12, 4, glove);
        for (i, (_, long, [r0, r1])) in FINGERS.iter().enumerate() {
            for (j, piece) in long.iter().enumerate().filter(|(_, p)| **p > 0.0) {
                self.part(format!("signer_finger{i}{j}_r"));
                let thick = |j: usize| r0 + (r1 - r0) * j as f64 / 3.0;
                self.rod(V3::ZERO, V3::UP * *piece, [thick(j), thick(j + 1)], 12, 4, glove);
            }
        }
    }

    /// The other hand and arm, from the parts and corners that begin here.
    fn mirror(&mut self, [part, corner, index]: [usize; 3]) {
        let more = (self.parts.len() - part) as u8;
        for k in part..self.parts.len() {
            let name = self.parts[k].name.replace("_r", "_l");
            self.part(name);
        }
        let (corners, indices) = (self.corners[corner..].to_vec(), self.indices[index..].to_vec());
        let flip = |v: V3| V3 { x: -v.x, ..v };
        let shift = corners.len() as u32;
        self.corners.extend(corners.iter().map(|c| Corner { pos: flip(c.pos), normal: flip(c.normal), owner: [c.owner[0] + more, c.owner[1], 0, 0], ..*c }));
        self.indices.extend(indices.as_chunks::<3>().0.iter().flat_map(|t| [t[0], t[2], t[1]].map(|i| i + shift)));
    }

    /// About the neck.
    fn head(&mut self) {
        self.part("signer_head".into());
        let (at, r, brow, foot, open) = (v3(0.0, 0.165, 0.0), v3(0.128, 0.150, 0.160), 1.0, PI * 0.84, 0.62);
        // The shell is cut away in front, below the brow.
        self.shell(at, r, [0.02, brow], [0.0, TAU], [6, 28], Paint::Shell);
        self.shell(at, r, [brow, foot], [open, TAU - open], [10, 24], Paint::Shell);
        // The rolled edge round the face.
        let edge = |u: f64, v: f64| {
            let n = on_ball(u, v);
            at + v3(n.x * r.x, n.y * r.y, n.z * r.z)
        };
        let share = |i: u32| f64::from(i) / 8.0;
        for i in 0..8 {
            let (t0, t1) = (share(i), share(i + 1));
            self.rod(edge(brow, open * (2.0 * t0 - 1.0)), edge(brow, open * (2.0 * t1 - 1.0)), [0.0065; 2], 6, 2, |_| Paint::Edge);
            for side in [open, -open] {
                let down = |t: f64| edge(brow + (foot - brow) * t, side);
                self.rod(down(t0), down(t1), [0.0065; 2], 6, 2, |_| Paint::Edge);
            }
        }
        // An ear cup each side, which is what he taps.
        for s in [1.0, -1.0] {
            self.ball(v3(s * 0.112, 0.118, -0.012), v3(0.030, 0.046, 0.042), Paint::Shell);
            self.rod(v3(s * 0.108, 0.085, 0.03), v3(s * 0.060, 0.070, 0.118), [0.008; 2], 6, 2, |_| Paint::Strap);
        }
        self.rod(v3(0.0, -0.05, -0.015), v3(0.0, 0.06, -0.01), [0.056, 0.060], 12, 2, |_| Paint::Strap);
        // Mask and hose.
        self.ball(v3(0.0, 0.088, 0.118), v3(0.050, 0.052, 0.050), Paint::Mask);
        self.rod(v3(0.0, 0.080, 0.150), v3(0.0, 0.066, 0.166), [0.024, 0.020], 10, 2, |_| Paint::Edge);
        let hose = [v3(0.0, 0.050, 0.150), v3(0.004, 0.010, 0.150), v3(0.012, -0.035, 0.128), v3(0.024, -0.085, 0.105)];
        for pair in hose.windows(2) {
            self.rod(pair[0], pair[1], [0.0165; 2], 8, 2, |_| Paint::Mask);
        }
        // The visor is down. It is darker than anything else and says which way he is looking.
        self.material = MATERIALS.iter().position(|m| *m == "visor").unwrap_or(0) as u8;
        self.shell(at, v3(1.03 * r.x, 1.02 * r.y, 1.05 * r.z), [0.98, 1.76], [-0.98, 0.98], [8, 16], Paint::Mask);
        self.material = 0;
    }

    /// About the eye, with the seat he sits in.
    fn body(&mut self) {
        self.part("signer_body".into());
        for [low, high, wide, deep, z0, z1] in [[-0.90, -0.12, 0.23, 0.055, -0.20, -0.29], [-0.10, 0.10, 0.13, 0.05, -0.27, -0.29]] {
            let rings = [[low, 0.001, 0.001, z0], [low + 0.005, wide, deep, z0], [high - 0.005, wide, deep, z1], [high, 0.001, 0.001, z1]];
            self.slab(&rings, 16, 7.0, |_, _| Paint::Edge);
        }
        let trunk = [
            [-0.80, 0.001, 0.001, -0.05],
            [-0.79, 0.17, 0.13, -0.05],
            [-0.50, 0.19, 0.14, -0.06],
            [-0.30, 0.20, 0.13, -0.07],
            [-0.23, 0.16, 0.10, -0.075],
            [-0.185, 0.080, 0.070, -0.07],
            [-0.18, 0.001, 0.001, -0.07],
        ];
        self.slab(&trunk, 24, 2.6, |_, _| Paint::Sleeve);
        for s in [1.0, -1.0] {
            self.rod(v3(s * 0.10, -0.26, -0.07), v3(s * 0.19, -0.325, -0.07), [0.075, 0.072], 12, 4, |_| Paint::Sleeve);
            self.rod(v3(s * 0.085, -0.262, 0.015), v3(s * 0.07, -0.62, 0.10), [0.022; 2], 8, 2, |_| Paint::Strap);
        }
    }
}

fn on_ball(down: f64, round: f64) -> V3 {
    v3(sin(down) * sin(round), cos(down), sin(down) * cos(round))
}

pub fn model() -> Result<Model, ModelError> {
    let mut m = Making { parts: Vec::new(), corners: Vec::new(), indices: Vec::new(), material: 0 };
    m.body();
    m.head();
    let from = [m.parts.len(), m.corners.len(), m.indices.len()];
    m.hand_and_arm();
    m.mirror(from);
    Model::finish(m.parts, m.corners, m.indices, Vec::new(), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_is_a_man_with_ten_fingers() {
        let m = model().unwrap();
        let named = |end: &str| m.parts.iter().filter(|p| p.name.starts_with("signer_finger") && p.name.ends_with(end)).count();
        assert_eq!((named("_l"), named("_r"), m.parts.len()), (14, 14, 36));
        assert!(m.indices.len() / 3 < 16_000 && m.places.iter().all(|p| p.pos.iter().all(|x| x.is_finite() && x.abs() < 1.0)));
        assert!(skin().is_ok());
    }
}
