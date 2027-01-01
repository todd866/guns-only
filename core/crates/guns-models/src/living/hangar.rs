//! A hangar that something small is flown in and out of, what stands in it, and the small thing. It is one of ours: no real
//! one was measured. Its middle is on the floor, and its doors are ahead.
//!
//! What can be flown into is given as boxes, and the walls are drawn from the same boxes, so what is seen is what is hit.

use super::shape::{Ink, Solid, Stuff, ink, own};

/// The lowest corner and the highest, metres.
pub type Box = [[f32; 3]; 2];

/// Half its width, how far back and ahead it goes, and how high its roof is, inside.
pub const HALF: f32 = 14.0;
pub const BACK: f32 = -16.0;
pub const FRONT: f32 = 14.0;
pub const HIGH: f32 = 8.0;
pub const THICK: f32 = 0.25;
/// Half the width of what is left open between the big doors, and its height.
pub const GAP: [f32; 2] = [0.85, 6.4];
/// The small door in its right side: where it begins and ends, and its height.
pub const DOOR: [f32; 3] = [-7.0, -3.8, 3.0];

pub const WALLS: [Box; 9] = [
    [[-HALF - THICK, 0.0, BACK - THICK], [HALF + THICK, HIGH, BACK]],
    [[-HALF - THICK, 0.0, BACK], [-HALF, HIGH, FRONT]],
    [[HALF, 0.0, BACK], [HALF + THICK, HIGH, DOOR[0]]],
    [[HALF, 0.0, DOOR[1]], [HALF + THICK, HIGH, FRONT]],
    [[HALF, DOOR[2], DOOR[0]], [HALF + THICK, HIGH, DOOR[1]]],
    [[-HALF - THICK, 0.0, FRONT], [-GAP[0], HIGH, FRONT + THICK]],
    [[GAP[0], 0.0, FRONT], [HALF + THICK, HIGH, FRONT + THICK]],
    [[-GAP[0], GAP[1], FRONT], [GAP[0], HIGH, FRONT + THICK]],
    [[-HALF - 0.5, HIGH, BACK - 0.5], [HALF + 0.5, HIGH + 0.55, FRONT + 0.5]],
];

/// How far its floor is over the ground outside.
pub const SLAB: f32 = 0.06;

/// Under the roof, from side to side.
const BEAMS: [f32; 5] = [-12.0, -6.0, 0.0, 6.0, 11.5];
const BEAM: [f32; 2] = [6.95, 0.12];
pub fn beams() -> impl Iterator<Item = Box> {
    BEAMS.into_iter().map(|z| [[-HALF, BEAM[0], z - BEAM[1]], [HALF, HIGH, z + BEAM[1]]])
}

/// A bench along the left side, a rack of shelves at the back, and boxes.
pub const THINGS: [Box; 6] = [
    [[-13.9, 0.0, -9.0], [-13.0, 0.95, -1.0]],
    [[-9.5, 0.0, -15.9], [-5.5, 2.6, -15.2]],
    [[6.6, 0.0, -15.7], [8.2, 1.2, -14.4]],
    [[8.4, 0.0, -15.6], [9.5, 0.9, -14.5]],
    [[6.8, 1.2, -15.6], [7.8, 1.9, -14.6]],
    [[-13.6, 0.0, 9.0], [-12.2, 1.5, 11.6]],
];

/// The chest of drawers that tools are kept in. Its middle is on the ground.
pub const TOOLBOX: Box = [[-0.62, 0.0, -0.34], [0.62, 1.0, 0.34]];

// Sheet that is brushed by the weather: a wall this wide that shone would mirror the horizon in a line.
const SKIN: Ink = ink([0.50, 0.51, 0.49], Stuff::Dull);
const RIB: Ink = ink([0.42, 0.43, 0.42], Stuff::Dull);
const DOORS: Ink = ink([0.33, 0.41, 0.46], Stuff::Dull);
const LINER: Ink = ink([0.60, 0.60, 0.57], Stuff::Inside);
const STEEL: Ink = ink([0.40, 0.42, 0.43], Stuff::Inside);
const YELLOW: Ink = ink([0.72, 0.42, 0.010], Stuff::Dull);
const BLACK: Ink = ink([0.018, 0.018, 0.019], Stuff::Dull);
const RED: Ink = ink([0.42, 0.022, 0.016], Stuff::Paint);
const METAL: Ink = ink([0.40, 0.40, 0.39], Stuff::Paint);

/// How light it is inside, against the open: near the doors more, and more under the lamps than in the corners.
fn light([x, y, z]: [f32; 3]) -> f32 {
    let from = |a: [f32; 3], wide: f32| { let d: f32 = [x - a[0], y - a[1], z - a[2]].iter().map(|d| d * d).sum(); 1.0 / (1.0 + d / (wide * wide)) };
    let corner = |v: f32, end: f32| ((end - v.abs()) / 2.5).clamp(0.0, 1.0);
    let walls = 0.70 + 0.30 * corner(x, HALF) * corner(z + 1.0, FRONT + 1.0);
    let tubes = 0.40 + 0.07 * (y / HIGH) + 0.04 * (x * 0.9).cos();
    (tubes * walls + 0.55 * from([0.0, 1.5, FRONT], 3.4) + 0.50 * from([HALF, 1.0, 0.5 * (DOOR[0] + DOOR[1])], 2.6)).min(1.0)
}
/// The jet keeps the light off the floor: along its body and under its wings.
fn under(x: f32, z: f32) -> f32 {
    let pad = |half: f32, back: f32, front: f32, soft: f32| {
        let off = (x.abs() - half).max(back - z).max(z - front);
        1.0 - ((off + 0.5 * soft) / soft).clamp(0.0, 1.0)
    };
    (0.75 * pad(1.6, -6.8, 8.5, 1.6)).max(0.55 * pad(5.2, -4.6, 1.6, 2.4))
}

/// One side of a wall, in pieces small enough for the light on it to change from one to the next.
fn lined(s: &mut Solid, from: [f32; 3], a: [f32; 3], b: [f32; 3], inside: [f32; 3], paint: &Ink) {
    let long = |v: [f32; 3]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let n = [a, b].map(|v| (long(v) / 2.5).ceil().max(1.0) as u32);
    let at = |i: u32, j: u32| -> [f32; 3] { core::array::from_fn(|k| from[k] + a[k] * i as f32 / n[0] as f32 + b[k] * j as f32 / n[1] as f32) };
    s.graded(n, at, inside, |p| paint.open(light(p)));
    // And one plain sheet close behind it, a little larger, so that no daylight comes through where two pieces meet.
    let thin = (0..3).find(|k| a[*k] == 0.0 && b[*k] == 0.0).unwrap_or(0);
    let behind = |i: f32, j: f32| -> [f32; 3] { core::array::from_fn(|k| if k == thin { from[k] + 0.04 * (from[k] - inside[k]).signum() } else { from[k] + a[k] * i + b[k] * j + 0.04 * (a[k] * (2.0 * i - 1.0) + b[k] * (2.0 * j - 1.0)).signum() }) };
    s.face(&[behind(0.0, 0.0), behind(1.0, 0.0), behind(1.0, 1.0), behind(0.0, 1.0)], core::array::from_fn(|k| if k == thin { 2.0 * from[k] - inside[k] } else { inside[k] }), &paint.open(0.4));
}

/// One side of the outside: the back, the left, the right or the front, and after those the roof. A side is only seen by
/// whoever is out on that side of it, so nothing is made but what faces him.
pub fn shell(side: usize) -> Solid {
    let mut s = Solid::default();
    // Which of the walls, which way they look, and their paint.
    let (walls, axis, high, ink) = match side {
        0 => (0..1, 2, false, &SKIN),
        1 => (1..2, 0, false, &SKIN),
        2 => (2..5, 0, true, &SKIN),
        3 => (5..8, 2, true, &DOORS),
        _ => {
            let [low, high] = WALLS[8];
            s.block(low, high, &RIB);
            return s;
        }
    };
    for [low, top] in &WALLS[walls] {
        let at = if high { top[axis] } else { low[axis] };
        let across = 2 - axis;
        let corner = |x: f32, y: f32| -> [f32; 3] { let mut p = [y; 3]; (p[axis], p[across]) = (at, x); p };
        s.face(&[corner(low[across], low[1]), corner(top[across], low[1]), corner(top[across], top[1]), corner(low[across], top[1])], [0.0, 4.0, 0.0], ink);
    }
    // Ribs up it, and the frames of the doors.
    if axis == 0 {
        let x = (HALF + THICK + 0.05) * if high { 1.0 } else { -1.0 };
        for z in (0..16).map(|k| BACK + 2.0 * k as f32).filter(|z| !high || !(DOOR[0] - 0.2..DOOR[1] + 0.2).contains(z)) {
            s.block([x - 0.06, 0.0, z - 0.10], [x + 0.06, HIGH, z + 0.10], &RIB);
        }
    } else if high {
        for side in [-1.0f32, 1.0] {
            for k in 0..6 {
                let x = side * (GAP[0] + 0.30 + 2.5 * k as f32);
                s.block([x - 0.09, 0.1, FRONT + THICK], [x + 0.09, HIGH - 0.1, FRONT + THICK + 0.12], &RIB);
            }
            for y in [2.7, 5.4] {
                let (a, b) = (side * GAP[0], side * (HALF + THICK));
                s.block([a.min(b), y - 0.07, FRONT + THICK], [a.max(b), y + 0.07, FRONT + THICK + 0.09], &RIB);
            }
        }
    }
    s
}

/// The inside, and the edges of the openings.
pub fn hangar() -> Solid {
    let mut s = Solid::default();
    for side in [-1.0f32, 1.0] {
        // Black and yellow down the edges that one goes between.
        for k in 0..16 {
            let (y, a, b) = (0.4 * k as f32, side * (GAP[0] - 0.01), side * (GAP[0] + 0.22));
            let ink = if k % 2 == 0 { &YELLOW } else { &BLACK };
            s.block([a.min(b), y, FRONT - 0.02], [a.max(b), y + 0.4, FRONT + THICK + 0.02], ink);
        }
        for (z, on) in [(DOOR[0], -0.16), (DOOR[1], 0.16)] {
            for k in 0..6 {
                if side > 0.0 {
                    let y = 0.5 * k as f32;
                    s.block([HALF - 0.02, y, z.min(z + on)], [HALF + THICK + 0.02, y + 0.5, z.max(z + on)], if k % 2 == 0 { &YELLOW } else { &BLACK });
                }
            }
        }
    }

    // The inside of it all.
    let middle = [0.0, 4.0, -1.0];
    let (long, x, back, front) = (FRONT - BACK, HALF, BACK, FRONT);
    lined(&mut s, [-x, 0.0, BACK], [0.0, 0.0, long], [0.0, HIGH, 0.0], middle, &LINER);
    lined(&mut s, [x, 0.0, BACK], [0.0, 0.0, DOOR[0] - BACK], [0.0, HIGH, 0.0], middle, &LINER);
    lined(&mut s, [x, 0.0, DOOR[1]], [0.0, 0.0, FRONT - DOOR[1]], [0.0, HIGH, 0.0], middle, &LINER);
    lined(&mut s, [x, DOOR[2], DOOR[0]], [0.0, 0.0, DOOR[1] - DOOR[0]], [0.0, HIGH - DOOR[2], 0.0], middle, &LINER);
    lined(&mut s, [-HALF, 0.0, back], [2.0 * HALF, 0.0, 0.0], [0.0, HIGH, 0.0], middle, &LINER);
    for side in [-1.0f32, 1.0] {
        lined(&mut s, [side * GAP[0], 0.0, front], [side * (HALF - GAP[0]), 0.0, 0.0], [0.0, HIGH, 0.0], middle, &LINER);
    }
    lined(&mut s, [-GAP[0], GAP[1], front], [2.0 * GAP[0], 0.0, 0.0], [0.0, HIGH - GAP[1], 0.0], middle, &LINER);
    lined(&mut s, [-HALF, HIGH, BACK], [2.0 * HALF, 0.0, 0.0], [0.0, 0.0, long], middle, &ink([0.42, 0.43, 0.42], Stuff::Inside));
    // Beams: a rail above, a rail below, and what goes to and fro between them. Tubes of light hang between those.
    for [low, high] in beams() {
        let z = 0.5 * (low[2] + high[2]);
        for y in [BEAM[0] + 0.07, HIGH - 0.09] {
            s.limb([-HALF, y, z], [HALF, y, z], [0.07, 0.07], &STEEL.open(0.35));
        }
        for k in 0..14 {
            let x = -HALF + 2.0 * k as f32;
            let (a, b) = (BEAM[0] + 0.07, HIGH - 0.09);
            s.limb([x, a, z], [x + 1.0, b, z], [0.035, 0.035], &STEEL.open(0.32));
            s.limb([x + 1.0, b, z], [x + 2.0, a, z], [0.035, 0.035], &STEEL.open(0.32));
        }
    }
    for x in [-9.0, -3.0, 3.0, 9.0] {
        for z in [-9.0, -3.0, 3.0, 8.7] {
            for end in [z - 1.25, z + 1.25] {
                s.limb([x, 7.4, end], [x, HIGH, end], [0.018; 2], &STEEL);
            }
            s.limb([x, 7.38, z - 1.5], [x, 7.38, z + 1.5], [0.08, 0.08], &ink([1.0, 0.98, 0.92], Stuff::Tube));
        }
    }
    for side in [-1.0, 1.0] {
        let x = side * (HALF - 0.12);
        for y in [4.8, 5.08] {
            s.limb([x, y, BACK], [x, y, FRONT], [0.07; 2], &STEEL.open(0.42));
            for z in BEAMS {
                s.limb([x, y, z], [side * HALF, y, z], [0.11, 0.055], &BLACK);
            }
        }
    }
    // The bench with a vice and tins on it, the shelves and what is on them, and boxes.
    let wood = ink([0.30, 0.19, 0.09], Stuff::Inside);
    let things: [Ink; 6] = [ink([0.10, 0.17, 0.26], Stuff::Inside), STEEL, wood, wood, ink([0.20, 0.21, 0.13], Stuff::Inside), ink([0.36, 0.05, 0.03], Stuff::Inside)];
    for ([low, high], ink) in THINGS.iter().zip(things) {
        let at = core::array::from_fn(|k| 0.5 * (low[k] + high[k]));
        s.block(*low, *high, &ink.open(light(at) + 0.10));
    }
    // A flush face vice, with the sliding jaw below the lip of the top.
    s.block([-13.91, 0.88, -9.01], [-12.99, 0.96, -0.99], &wood);
    s.block([-13.01, 0.73, -4.74], [-12.98, 0.92, -4.42], &BLACK);
    for z in [-4.73, -4.50] {
        s.block([-13.03, 0.84, z], [-12.96, 0.99, z + 0.07], &STEEL);
    }
    s.limb([-12.974, 0.79, -4.82], [-12.974, 0.79, -4.35], [0.018; 2], &STEEL);
    s.limb([-12.974, 0.67, -4.35], [-12.974, 0.87, -4.35], [0.012; 2], &STEEL);
    let tins = [[0.40, 0.03, 0.02], [0.03, 0.10, 0.28], [0.50, 0.34, 0.03], [0.10, 0.10, 0.10], [0.32, 0.32, 0.30]];
    for k in 0..14 {
        let (z, tall) = (-8.7 + 0.55 * k as f32, 0.14 + 0.06 * ((k * 5) % 4) as f32);
        s.block([-13.75, 0.95, z], [-13.55, 0.95 + tall, z + 0.18], &ink(tins[k % 5], Stuff::Inside).open(0.5));
        if k < 10 {
            let (x, y) = (-9.3 + 0.38 * k as f32, 2.6);
            s.block([x, y, -15.7], [x + 0.28, y + tall + 0.1, -15.35], &ink(tins[(k + 2) % 5], Stuff::Inside).open(0.45));
        }
    }
    // A board on the back wall, with where every tool belongs drawn round it.
    s.block([-3.0, 1.3, BACK + 0.04], [3.0, 2.9, BACK + 0.09], &ink([0.10, 0.20, 0.13], Stuff::Inside).open(0.45));
    for k in 0..12 {
        let (x, tall) = (-2.75 + 0.48 * k as f32, 0.35 + 0.12 * ((k * 7) % 5) as f32);
        s.block([x, 2.7 - tall, BACK + 0.09], [x + 0.10, 2.7, BACK + 0.13], &STEEL.open(0.7));
        s.block([x - 0.05, 2.58, BACK + 0.09], [x + 0.15, 2.7, BACK + 0.14], &STEEL.open(0.7));
    }
    s
}

/// Its floor, painted and swept, with a line for the nose wheel. It lies on the ground.
pub fn floor() -> Solid {
    let mut s = Solid::default();
    s.moves(super::shape::Joint::Flat);
    let grey = ink([0.36, 0.37, 0.37], Stuff::Inside);
    let n = [28, 30];
    let at = |i: u32, j: u32| [-HALF + i as f32, SLAB, BACK + j as f32];
    s.graded(n, at, [0.0, 5.0, 0.0], |[x, y, z]| {
        let line = x.abs() < 0.1 && z > -4.0 || (x.abs() - 9.0).abs() < 0.1;
        let l = (light([x, y, z]) + 0.06) * (1.0 - under(x, z));
        if line { ink([0.40, 0.36, 0.22], Stuff::Inside).open(l) } else { grey.open(l) }
    });
    // A skirting along the walls and round what stands there. The concrete outside is laid over the foot of anything that
    // stands on it, and in here that would show.
    let kerb = ink([0.12, 0.13, 0.14], Stuff::Inside).open(0.45);
    let mut skirt = |[x0, z0]: [f32; 2], [x1, z1]: [f32; 2], from: [f32; 2]| s.face(&[[x0, 0.0, z0], [x1, 0.0, z1], [x1, 0.24, z1], [x0, 0.24, z0]], [from[0], 0.1, from[1]], &kerb);
    let (x, b, f) = (HALF - 0.01, BACK + 0.01, FRONT - 0.01);
    skirt([-x, b], [-x, f], [-99.0, 0.0]);
    skirt([-x, b], [x, b], [0.0, -99.0]);
    skirt([x, b], [x, DOOR[0]], [99.0, 0.0]);
    skirt([x, DOOR[1]], [x, f], [99.0, 0.0]);
    skirt([-x, f], [-GAP[0], f], [0.0, 99.0]);
    skirt([GAP[0], f], [x, f], [0.0, 99.0]);
    for [low, high] in THINGS.iter().filter(|b| b[0][1] == 0.0) {
        let ([x0, _, z0], [x1, _, z1]) = (low.map(|v| v - 0.01), high.map(|v| v + 0.01));
        let middle = [0.5 * (x0 + x1), 0.5 * (z0 + z1)];
        for (a, b) in [([x0, z0], [x1, z0]), ([x1, z0], [x1, z1]), ([x1, z1], [x0, z1]), ([x0, z1], [x0, z0])] {
            skirt(a, b, middle);
        }
    }
    s
}

pub fn toolbox() -> Solid {
    let mut s = Solid::default();
    let [[x, _, z], [_, high, _]] = [TOOLBOX[0].map(f32::abs), TOOLBOX[1]];
    s.block([-x, 0.12, -z], [x, high - 0.03, z], &RED);
    s.block([-x, high - 0.03, -z], [x, high - 0.004, z], &BLACK);
    // White tape on the mat, for whoever has to come down on it.
    for (a, b) in [([-0.20, -0.02], [0.20, 0.02]), ([-0.02, -0.20], [0.02, 0.20])] {
        s.sheet(&[[a[0], high, a[1]], [b[0], high, a[1]], [b[0], high, b[1]], [a[0], high, b[1]]], &ink([0.75, 0.75, 0.72], Stuff::Dull));
    }
    // Drawers on both long sides, deeper towards the floor.
    for side in [-1.0f32, 1.0] {
        let mut y = 0.16;
        for tall in [0.24, 0.18, 0.13, 0.10, 0.08] {
            for half in [-1.0f32, 1.0] {
                let (a, b) = (half * 0.03, half * (x - 0.03));
                let (c, d) = (side * z, side * (z + 0.014));
                s.block([a.min(b), y, c.min(d)], [a.max(b), y + tall - 0.015, c.max(d)], &ink([0.48, 0.030, 0.022], Stuff::Paint));
                let e = side * (z + 0.03);
                s.block([a.min(b) + 0.06, y + tall - 0.045, c.min(e)], [a.max(b) - 0.06, y + tall - 0.025, c.max(e)], &METAL);
            }
            y += tall;
        }
    }
    for (cx, cz) in [(-x + 0.10, -z + 0.09), (x - 0.10, -z + 0.09), (-x + 0.10, z - 0.09), (x - 0.10, z - 0.09)] {
        s.block([cx - 0.025, 0.0, cz - 0.06], [cx + 0.025, 0.12, cz + 0.06], &BLACK);
    }
    s
}

/// The small thing itself: four rings, a flat body between them and one eye in front.
pub fn drone() -> Solid {
    let mut s = Solid::default();
    let shell = own(1.0, Stuff::Paint);
    s.slab(&[[-0.075, -0.012, 0.024], [-0.080, 0.012, 0.028], [-0.045, 0.030, 0.032], [0.040, 0.030, 0.032], [0.085, 0.014, 0.026], [0.088, -0.010, 0.024]], &shell, &shell);
    s.limb([0.0, -0.014, -0.074], [0.0, -0.014, 0.080], [0.026, 0.026], &BLACK);
    s.block([-0.020, -0.012, 0.082], [0.020, 0.024, 0.108], &BLACK);
    s.limb([0.0, 0.006, 0.106], [0.0, 0.006, 0.116], [0.012, 0.010], &ink([0.02, 0.03, 0.05], Stuff::Glass));
    // The charge that it flies on, with a strap over it.
    s.block([-0.022, 0.030, -0.066], [0.022, 0.050, 0.030], &ink([0.05, 0.05, 0.055], Stuff::Dull));
    s.block([-0.024, 0.030, -0.024], [0.024, 0.052, -0.010], &YELLOW);
    for (x, z) in [(-0.075f32, 0.075f32), (0.075, 0.075), (-0.075, -0.075), (0.075, -0.075)] {
        const SIDES: usize = 14;
        let rim = |k: usize, r: f32, y: f32| { let (s, c) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos(); [x + r * s, y, z + r * c] };
        for k in 0..SIDES {
            let (a, b) = (k, k + 1);
            s.face(&[rim(a, 0.054, -0.014), rim(b, 0.054, -0.014), rim(b, 0.054, 0.016), rim(a, 0.054, 0.016)], [x, 0.0, z], &BLACK);
            s.face(&[rim(a, 0.049, 0.018), rim(b, 0.049, 0.018), rim(b, 0.056, 0.014), rim(a, 0.056, 0.014)], [x, -1.0, z], &shell);
        }
        s.limb([x * 0.35, 0.004, z * 0.5], [x, -0.004, z], [0.008, 0.006], &BLACK);
        s.limb([x, -0.012, z], [x, 0.010, z], [0.011, 0.011], &METAL);
        s.block([x - 0.006, -0.042, z - 0.006], [x + 0.006, -0.012, z + 0.006], &BLACK);
    }
    // Which end is which: green lamps ahead and red behind.
    for side in [-1.0f32, 1.0] {
        let x = side * 0.113;
        s.block([x - 0.018, -0.008, 0.104], [x + 0.018, 0.008, 0.114], &ink([0.05, 0.80, 0.18], Stuff::Tube));
        s.block([x - 0.022, -0.009, -0.116], [x + 0.022, 0.009, -0.106], &ink([0.95, 0.05, 0.03], Stuff::Tube));
    }
    s
}
/// One of its propellers. The game turns it.
pub fn blades() -> Solid {
    let mut s = Solid::default();
    for k in 0..3 {
        let (sin, cos) = (k as f32 / 3.0 * core::f32::consts::TAU).sin_cos();
        let at = |r: f32, w: f32, y: f32| [r * sin + w * cos, y, r * cos - w * sin];
        s.sheet(&[at(0.006, -0.006, 0.004), at(0.006, 0.006, 0.008), at(0.047, 0.005, 0.006), at(0.047, -0.006, 0.003)], &ink([0.12, 0.13, 0.14], Stuff::Dull));
    }
    s
}
