//! What stands in a car park in winter besides the cars of the traffic: a taller one, and the snow that lies on each of them.

use super::shape::{Ink, Solid, Stuff, ink};
use super::{BLACK, BODY, GLASS, LAMP, TAIL};

const SNOW: Ink = ink([0.70, 0.76, 0.84], Stuff::Dull);

/// A family car with a long roof and a door at the back. It stands on the same axles as the car of the traffic.
pub fn wagon(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.30]);
    let w = 0.92;
    s.slab(&[[-2.16, 0.34, w * 0.96], [-2.24, 0.62, w], [-2.18, 1.04, w * 0.96], [0.98, 1.06, w * 0.95], [1.92, 0.94, w * 0.92], [2.18, 0.72, w * 0.88], [2.16, 0.32, w * 0.92]], &BODY, &BODY.open(0.8));
    s.slab(&[[-2.14, 1.04, 0.82], [-1.92, 1.62, 0.68], [0.26, 1.66, 0.67], [1.02, 1.06, 0.81]], &GLASS, &GLASS);
    s.face(&[[-0.67, 1.632, -1.94], [0.67, 1.632, -1.94], [0.65, 1.69, 0.24], [-0.65, 1.69, 0.24]], [0.0; 3], &BODY);
    if near {
        s.wheels(&[-1.30, 1.40], 0.36, 0.93, 0.24, 10);
        s.block([-0.80, 0.34, -2.23], [0.80, 0.50, -2.15], &BLACK);
        for hand in [-1.0, 1.0] {
            // The posts, a rail along the roof, the mirrors and the lamps.
            for (low, high) in [(-1.10, -1.06), (-0.10, -0.12)] {
                s.face(&[[0.835 * hand, 1.05, low], [0.835 * hand, 1.05, low + 0.12], [0.685 * hand, 1.64, high + 0.10], [0.685 * hand, 1.64, high]], [0.0, 1.3, -0.4], &BODY);
            }
            s.limb([0.80 * hand, 1.05, -2.10], [0.68 * hand, 1.63, -1.90], [0.05; 2], &BODY);
            s.limb([0.60 * hand, 1.71, -1.75], [0.60 * hand, 1.73, 0.02], [0.02; 2], &BLACK);
            s.block([0.93 * hand - 0.12, 1.07, 0.62], [0.93 * hand + 0.12, 1.21, 0.76], &BODY);
            s.block([0.64 * hand - 0.18, 0.72, 2.08], [0.64 * hand + 0.18, 0.87, 2.17], &LAMP);
            s.block([0.80 * hand - 0.07, 0.72, -2.245], [0.80 * hand + 0.07, 1.02, -2.19], &TAIL);
        }
        s.face(&[[-0.80, 0.60, 2.19], [0.80, 0.60, 2.19], [0.80, 0.36, 2.19], [-0.80, 0.36, 2.19]], [0.0; 3], &BLACK);
    } else {
        s.block([-0.82, 0.02, -1.65], [0.82, 0.34, 1.72], &BLACK.open(0.4));
    }
    s
}

/// A blanket of snow over a line of `[z, y, half width]`, so deep in the middle and down to nothing all round. It hangs a
/// little over each side.
fn blanket(s: &mut Solid, line: &[[f32; 3]], deep: f32, near: bool) {
    // How far out from the middle and how much of its depth is left there.
    const ACROSS: [[f32; 2]; 9] = [[-1.0, 0.0], [-0.985, 0.55], [-0.88, 0.93], [-0.45, 1.04], [0.0, 1.0], [0.45, 1.08], [0.88, 0.96], [0.985, 0.55], [1.0, 0.0]];
    const FEW: [usize; 5] = [0, 2, 4, 6, 8];
    let (first, last) = (line[0][0], line[line.len() - 1][0]);
    let mut at: Vec<[f32; 2]> = Vec::new();
    for (z, left) in [(0.0, 0.0), (0.03, 0.55), (0.14, 0.95)] {
        at.push([first + z, left]);
    }
    for p in line.windows(2) {
        let steps = if near { ((p[1][0] - p[0][0]) / 0.4).ceil().max(1.0) as usize } else { 1 };
        at.extend((0..steps).map(|k| p[0][0] + (p[1][0] - p[0][0]) * k as f32 / steps as f32).filter(|z| *z > first + 0.2 && *z < last - 0.2).map(|z| [z, 1.0]));
    }
    for (z, left) in [(0.14, 0.95), (0.03, 0.55), (0.0, 0.0)] {
        at.push([last - z, left]);
    }
    let on = |z: f32| {
        let p = line.windows(2).find(|p| z <= p[1][0]).unwrap_or(&line[line.len() - 2..]);
        let t = (z - p[0][0]) / (p[1][0] - p[0][0]);
        [1, 2].map(|k| p[0][k] + (p[1][k] - p[0][k]) * t)
    };
    let nx = if near { 8 } else { 4 };
    let point = |i: u32, j: u32| {
        let [u, side] = ACROSS[if near { i as usize } else { FEW[i as usize] }];
        let [z, end] = at[j as usize];
        let [y, half] = on(z);
        // Soft lumps, never the same from one end to the other.
        let lump = 1.0 + 0.16 * (3.1 * z + 1.7 * u).sin() + 0.09 * (6.7 * z - 2.9 * u).sin();
        [half * u, y + deep * side.min(end) * lump, z]
    };
    s.skin([nx, at.len() as u32 - 1], point, [0.0, -4.0, 0.5 * (first + last)], &SNOW);
}

pub fn car_snow(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.30]);
    blanket(&mut s, &[[-2.09, 0.94, 0.83], [-1.80, 0.99, 0.82], [-1.15, 1.43, 0.65], [-0.10, 1.475, 0.63], [0.02, 1.43, 0.64]], 0.125, near);
    blanket(&mut s, &[[0.88, 0.98, 0.83], [1.85, 0.80, 0.80], [2.10, 0.64, 0.76]], 0.095, near);
    s
}

pub fn wagon_snow(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.30]);
    blanket(&mut s, &[[-1.97, 1.62, 0.70], [0.26, 1.685, 0.68], [0.36, 1.62, 0.69]], 0.15, near);
    blanket(&mut s, &[[1.02, 1.05, 0.86], [1.92, 0.93, 0.83], [2.14, 0.76, 0.80]], 0.10, near);
    s
}

pub fn pickup_snow(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.65]);
    blanket(&mut s, &[[-2.76, 0.98, 0.89], [-0.64, 1.02, 0.89]], 0.13, near);
    blanket(&mut s, &[[-0.62, 1.86, 0.76], [0.78, 1.90, 0.75], [0.88, 1.84, 0.75]], 0.14, near);
    blanket(&mut s, &[[1.52, 1.17, 0.92], [2.72, 1.08, 0.90], [2.84, 0.94, 0.87]], 0.10, near);
    s
}
