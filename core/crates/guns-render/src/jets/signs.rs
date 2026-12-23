//! A pilot who talks with his hands, as somebody sees him from the next aircraft: where each part of assets/models/signer.py
//! goes. His own middle is his eye. The numbers here are the joints of that model.

use crate::affine::Affine;
use guns_core::frame::Signs;
use guns_core::math::{sq, wrap_pi};
use guns_core::{V3, v3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limb {
    Body,
    Head,
    /// These have a side: 0 left, 1 right.
    Upper(usize),
    Fore(usize),
    Palm(usize),
    /// Which finger, from the thumb, and which piece of it.
    Finger(usize, usize, usize),
}

/// Where each finger starts, and how long its first two pieces are.
const FINGERS: [([f64; 3], [f64; 2]); 5] = [
    ([-0.034, 0.030, 0.006], [0.050, 0.036]),
    ([-0.036, 0.104, 0.0], [0.044, 0.028]),
    ([-0.0125, 0.109, 0.0], [0.049, 0.032]),
    ([0.0125, 0.106, 0.0], [0.045, 0.030]),
    ([0.036, 0.097, 0.0], [0.035, 0.023]),
];
/// How far each piece of a finger turns when it is shut, radians.
const SHUT: [f64; 3] = [1.50, 1.75, 1.05];
/// Side by side, each leans a little away from the middle one.
const FAN: [f64; 5] = [0.0, 1.0, 0.1, -0.8, -1.8];

const NECK: V3 = v3(0.0, -0.165, -0.085);
const SHOULDER: V3 = v3(0.19, -0.325, -0.07);
const UPPER: f64 = 0.28;
const FORE: f64 = 0.285;

fn v(a: [f32; 3]) -> V3 {
    let [x, y, z] = a.map(f64::from);
    v3(x, y, z)
}

impl Limb {
    pub fn of(name: &str) -> Option<Limb> {
        let name = name.strip_prefix("signer_")?;
        let side = usize::from(name.ends_with("_r"));
        let digit = |k: usize| name.as_bytes().get(k).map_or(0, |b| b.saturating_sub(b'0') as usize);
        Some(match name.split('_').next()? {
            "body" => Limb::Body,
            "head" => Limb::Head,
            "upper" => Limb::Upper(side),
            "fore" => Limb::Fore(side),
            "palm" => Limb::Palm(side),
            f if f.starts_with("finger") => Limb::Finger(side, digit(6).min(4), digit(7).min(2)),
            _ => return None,
        })
    }

    fn side(self) -> Option<usize> {
        match self {
            Limb::Body | Limb::Head => None,
            Limb::Upper(s) | Limb::Fore(s) | Limb::Palm(s) | Limb::Finger(s, _, _) => Some(s),
        }
    }

    pub fn place(self, s: &Signs) -> Affine {
        let mine = s.hand.map(usize::from);
        if self.side().is_some_and(|side| Some(side) != mine) {
            return Affine::HIDDEN;
        }
        let out = if mine == Some(0) { -1.0 } else { 1.0 };
        match self {
            // Somebody who looks to one side turns his shoulders after his head.
            Limb::Body => Affine::about(V3::UP, 0.25 * wrap_pi(f64::from(s.look[0]))),
            Limb::Head => {
                let [right, up] = s.look.map(f64::from);
                Affine { origin: NECK, ..Affine::about(V3::UP, right).of(&Affine::about(V3::RIGHT, -up)) }
            }
            Limb::Upper(_) | Limb::Fore(_) => {
                let [shoulder, elbow] = arm(s, out);
                let (from, to) = if matches!(self, Limb::Upper(_)) { (shoulder, elbow) } else { (elbow, v(s.wrist)) };
                along(from, to)
            }
            Limb::Palm(_) => palm(s),
            Limb::Finger(_, k, piece) => {
                let ([x, y, z], long) = FINGERS[k];
                let mut at = palm(s).of(&Affine { origin: v3(x * out, y, z), ..root(s, k, out) });
                let curl = f64::from(s.curl[k]);
                for (j, step) in long.iter().take(piece).enumerate() {
                    at = at.of(&Affine { origin: V3::UP * *step, ..bend(k, j + 1, curl, out) });
                }
                at
            }
        }
    }
}

/// The first joint of a finger, in the hand.
fn root(s: &Signs, k: usize, out: f64) -> Affine {
    if k > 0 {
        return Affine::about(V3::FORWARD, FAN[k] * f64::from(s.fan) * out).of(&bend(k, 0, f64::from(s.curl[k]), out));
    }
    // The thumb goes out to the side, and from there round in front of the palm.
    let [aside, across] = s.thumb.map(f64::from);
    Affine::about(V3::UP, across * out).of(&Affine::about(V3::FORWARD, aside * out))
}

fn bend(k: usize, joint: usize, curl: f64, out: f64) -> Affine {
    if k == 0 {
        // Towards the fingers, in its own plane.
        return Affine::about(V3::FORWARD, -curl * [0.0, 0.9, 1.1][joint] * out);
    }
    Affine::about(V3::RIGHT, curl * SHUT[joint])
}

fn palm(s: &Signs) -> Affine {
    let y = v(s.fingers).unit_or(V3::UP);
    let z = v(s.palm).reject(y).unit_or(V3::RIGHT.reject(y).unit_or(V3::FORWARD));
    Affine { x: y.cross(z), y, z, origin: v(s.wrist) }
}

/// Where the shoulder and the elbow are. An arm that is too short brings its shoulder along.
fn arm(s: &Signs, out: f64) -> [V3; 2] {
    let (shoulder, wrist) = (v3(SHOULDER.x * out, SHOULDER.y, SHOULDER.z), v(s.wrist));
    let line = wrist - shoulder;
    let (long, way) = (line.length(), line.unit_or(V3::FORWARD));
    if long >= UPPER + FORE - 1e-3 {
        return [wrist - way * (UPPER + FORE), wrist - way * FORE];
    }
    let along = (sq(long) + sq(UPPER) - sq(FORE)) / (2.0 * long.max(1e-3));
    let aside = (sq(UPPER) - sq(along)).max(0.0).sqrt();
    // The elbow hangs down, and is behind the hand, so that the wrist is nearly straight.
    let hang = (v3(0.25 * out, -0.7, 0.0) - v(s.fingers).unit_or(V3::UP) * 0.9).reject(way).unit_or(V3::RIGHT);
    [shoulder, shoulder + way * along + hang * aside]
}

/// Something modelled up y, from one place towards another.
fn along(from: V3, to: V3) -> Affine {
    let y = (to - from).unit_or(V3::UP);
    let x = y.cross(V3::FORWARD).unit_or(V3::RIGHT);
    Affine { x, y, z: x.cross(y), origin: from }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> Signs {
        Signs { hand: Some(1), wrist: [0.2, 0.0, 0.2], fingers: [0.0, 1.0, 0.0], palm: [1.0, 0.0, 0.0], ..Default::default() }
    }

    #[test]
    fn a_finger_points_where_it_should_and_shuts_on_the_palm() {
        let tip = |s: &Signs, k| Limb::Finger(1, k, 2).place(s).point(V3::UP * 0.02);
        let (open, shut) = (flat(), Signs { curl: [1.0; 5], ..flat() });
        for k in 1..5 {
            assert!(tip(&open, k).y > 0.17 && tip(&open, k).x.abs() < 0.23, "{:?}", tip(&open, k));
            // Shut, it is back near the palm, on the palm's side of it.
            assert!(tip(&shut, k).y < 0.11 && tip(&shut, k).x > 0.21, "{:?}", tip(&shut, k));
        }
    }

    /// The right hand with its palm to somebody on the right has its thumb behind, and the left hand the other way.
    #[test]
    fn the_thumb_is_on_the_right_side_of_each_hand() {
        let thumb = |hand, palm: f32| {
            let s = Signs { hand: Some(hand), palm: [palm, 0.0, 0.0], thumb: [1.4, 0.0], ..flat() };
            Limb::Finger(hand.into(), 0, 1).place(&s).point(V3::UP * 0.03) - v(s.wrist)
        };
        // Held up with the palm away from the body on that side, the thumb is in front.
        assert!(thumb(1, 1.0).z > 0.04 && thumb(0, -1.0).z > 0.04, "{:?} {:?}", thumb(1, 1.0), thumb(0, -1.0));
    }

    #[test]
    fn an_arm_reaches_the_hand() {
        for wrist in [[0.2, 0.0, 0.3], [0.1, -0.3, 0.2], [0.4, 0.3, 0.6]] {
            let s = Signs { wrist, ..flat() };
            let [_, elbow] = arm(&s, 1.0);
            assert!(((v(wrist) - elbow).length() - FORE).abs() < 1e-6);
        }
    }
}
