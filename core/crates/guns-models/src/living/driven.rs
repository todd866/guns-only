//! The two vehicles that a player drives, and what is in and on them. They are seen from very near, so they have more in
//! them than the traffic has. The wheels are apart, because each turns by itself. The middle of each is on the ground
//! under its centre of weight: see guns-flight/src/car/makes.rs for where the axles are.

use super::shape::{Ink, Joint, Solid, Stuff, ink, own};

const PAINT: Ink = own(1.0, Stuff::Paint);
const DARK: Ink = own(0.55, Stuff::Paint);
const RUBBER: Ink = ink([0.018, 0.018, 0.019], Stuff::Dull);
const IRON: Ink = ink([0.060, 0.058, 0.055], Stuff::Dull);
const STEEL: Ink = ink([0.36, 0.36, 0.35], Stuff::Paint);
const SEAT: Ink = ink([0.030, 0.030, 0.034], Stuff::Dull);
const PLASTIC: Ink = ink([0.050, 0.050, 0.054], Stuff::Dull);
const GLASS: Ink = ink([0.018, 0.022, 0.026], Stuff::Glass);
const LAMP: Ink = ink([0.75, 0.75, 0.72], Stuff::Lamp);
const TAIL: Ink = ink([0.30, 0.012, 0.010], Stuff::TailLamp);
const AMBER: Ink = ink([0.80, 0.28, 0.010], Stuff::Paint);
const WHITE: Ink = ink([0.62, 0.62, 0.60], Stuff::Paint);
const FACE: Ink = ink([0.46, 0.46, 0.42], Stuff::Dull);

/// The same on both sides.
fn both(mut make: impl FnMut(f32)) {
    make(-1.0);
    make(1.0);
}
/// A block that leans on its side of the middle: from `a` out to `b`.
fn side(s: &mut Solid, hand: f32, [a, b]: [f32; 2], [low, high]: [f32; 2], [back, front]: [f32; 2], ink: &Ink) {
    let (a, b) = (a * hand, b * hand);
    s.block([a.min(b), low, back], [a.max(b), high, front], ink);
}
/// Half a ring over a wheel.
fn arch(s: &mut Solid, hand: f32, z: f32, radius: f32, [inner, outer]: [f32; 2], ink: &Ink) {
    const PARTS: usize = 7;
    let rim = |k: usize, r: f32| {
        let (sin, cos) = (core::f32::consts::PI * k as f32 / PARTS as f32).sin_cos();
        [radius * 0.86 + r * sin, z - r * cos]
    };
    for k in 0..PARTS {
        let ([y0, z0], [y1, z1]) = (rim(k, radius), rim(k + 1, radius));
        s.face(&[[inner * hand, y0, z0], [inner * hand, y1, z1], [outer * hand, y1, z1], [outer * hand, y0, z0]], [0.0, 0.0, z], ink);
        let ([y2, z2], [y3, z3]) = (rim(k, radius + 0.07), rim(k + 1, radius + 0.07));
        s.face(&[[outer * hand, y0, z0], [outer * hand, y1, z1], [outer * hand, y3, z3], [outer * hand, y2, z2]], [0.0, y0, z], ink);
    }
}

/// A slab of yellow iron with a seat in it. Everything on it is there to be stood on, tied to or bumped into.
pub fn tug() -> Solid {
    let mut s = Solid::default();
    // The hull between the wheels, the deck behind and the bonnet in front, which slopes so that he can see the hook.
    s.block([-0.66, 0.26, -1.80], [0.66, 0.80, 1.80], &IRON.open(0.5));
    s.slab(&[[-1.88, 0.42, 0.98], [-1.88, 0.92, 0.98], [-0.66, 0.96, 0.98]], &PAINT, &PAINT.open(0.9));
    s.slab(&[[0.52, 0.42, 0.98], [0.52, 1.13, 0.94], [1.30, 1.09, 0.94], [1.76, 0.98, 0.96], [1.88, 0.82, 0.98], [1.88, 0.42, 0.98]], &PAINT, &PAINT.open(0.9));
    // Sills to step on, and the floor.
    both(|h| {
        side(&mut s, h, [0.60, 0.98], [0.40, 0.56], [-0.66, 0.52], &IRON);
        side(&mut s, h, [0.62, 0.96], [0.56, 0.585], [-0.62, 0.48], &STEEL);
        for z in [-1.05, 1.05] {
            arch(&mut s, h, z, 0.52, [0.70, 1.02], &DARK);
        }
        // Black and yellow at the corners.
        for k in 0..4 {
            let x = 0.30 + 0.17 * k as f32;
            s.face(&[[x * h, 0.46, 1.892], [(x + 0.085) * h, 0.46, 1.892], [(x + 0.165) * h, 0.76, 1.892], [(x + 0.08) * h, 0.76, 1.892]], [0.0; 3], &RUBBER);
            s.face(&[[x * h, 0.46, -1.892], [(x + 0.085) * h, 0.46, -1.892], [(x + 0.165) * h, 0.80, -1.892], [(x + 0.08) * h, 0.80, -1.892]], [0.0; 3], &RUBBER);
        }
        // Lamps in cages, and rings to tie it down by.
        s.block([0.74 * h - 0.10, 0.86, 1.74], [0.74 * h + 0.10, 1.04, 1.90], &RUBBER);
        s.block([0.74 * h - 0.075, 0.885, 1.895], [0.74 * h + 0.075, 1.015, 1.91], &LAMP);
        s.block([0.80 * h - 0.09, 0.80, -1.915], [0.80 * h + 0.09, 0.89, -1.885], &TAIL);
        s.limb([0.52 * h, 0.94, -1.55], [0.52 * h, 1.04, -1.55], [0.035, 0.035], &STEEL);
        // Four posts and the rail behind the seat.
        s.limb([0.84 * h, 0.95, -0.74], [0.76 * h, 2.02, -0.70], [0.032, 0.032], &RUBBER);
        s.limb([0.84 * h, 1.10, 0.62], [0.76 * h, 2.02, 0.40], [0.032, 0.032], &RUBBER);
        s.limb([0.80 * h, 1.38, -0.73], [0.0, 1.38, -0.73], [0.022, 0.022], &RUBBER);
        // The seat for whoever comes along is the same as his.
        s.slab(&[[-0.62, 0.62, 0.0], [-0.62, 0.92, 0.0]], &SEAT, &SEAT);
        s.block([0.40 * h - 0.25, 0.74, -0.58], [0.40 * h + 0.25, 0.86, -0.08], &SEAT);
        s.block([0.40 * h - 0.24, 0.86, -0.66], [0.40 * h + 0.24, 1.36, -0.55], &SEAT);
    });
    // The roof, with its lamp.
    s.slab(&[[-0.82, 2.02, 0.84], [-0.80, 2.07, 0.84], [-0.10, 2.10, 0.84], [0.52, 2.07, 0.84], [0.54, 2.02, 0.84]], &PAINT, &PAINT);
    s.face(&[[-0.84, 2.018, -0.82], [0.84, 2.018, -0.82], [0.84, 2.018, 0.54], [-0.84, 2.018, 0.54]], [0.0, 3.0, 0.0], &DARK.open(0.6));
    s.block([-0.10, 2.10, -0.52], [0.10, 2.14, -0.32], &RUBBER);
    s.limb([0.0, 2.14, -0.42], [0.0, 2.29, -0.42], [0.075, 0.055], &AMBER);
    // Thick rubber at both ends, the hook, and the slots in its nose.
    for (z0, z1) in [(1.88, 1.97), (-1.97, -1.88)] {
        s.block([-0.94, 0.30, z0], [0.94, 0.44, z1], &RUBBER);
    }
    for (z0, z1) in [(1.88, 2.10), (-2.10, -1.88)] {
        s.block([-0.14, 0.44, z0], [0.14, 0.50, z1], &STEEL);
        s.block([-0.14, 0.60, z0], [0.14, 0.66, z1], &STEEL);
        s.limb([0.0, 0.42, (z0 + z1) * 0.5 + 0.03 * z0.signum()], [0.0, 0.74, (z0 + z1) * 0.5 + 0.03 * z0.signum()], [0.026, 0.026], &IRON);
    }
    for k in 0..5 {
        let z = 0.70 + 0.11 * k as f32;
        s.face(&[[-0.40, 1.126 - 0.045 * (z - 0.52), z], [0.40, 1.126 - 0.045 * (z - 0.52), z], [0.40, 1.124 - 0.045 * (z - 0.46), z + 0.05], [-0.40, 1.124 - 0.045 * (z - 0.46), z + 0.05]], [0.0; 3], &RUBBER);
    }
    // What is in front of him: a board, three dials and a lever.
    s.slab(&[[0.40, 0.60, 0.80], [0.36, 1.16, 0.78], [0.54, 1.20, 0.78]], &PLASTIC, &PLASTIC);
    for x in [-0.62, -0.40, -0.18] {
        s.face(&[[x - 0.05, 1.04, 0.366], [x + 0.05, 1.04, 0.366], [x + 0.05, 1.13, 0.358], [x - 0.05, 1.13, 0.358]], [0.0, 1.1, 0.6], &FACE);
    }
    s.limb([-0.40, 0.98, 0.37], [-0.40, 1.10, 0.20], [0.025, 0.02], &IRON);
    s.limb([-0.02, 0.60, 0.10], [-0.02, 0.92, 0.02], [0.014, 0.012], &STEEL);
    s.block([-0.05, 0.92, -0.01], [0.01, 0.98, 0.05], &RUBBER);
    s
}

/// An ordinary working pick-up with a lamp on its roof and a chequered stripe.
pub fn truck() -> Solid {
    let mut s = Solid::default();
    let w = 0.98;
    // The nose, the doors, and what is under them.
    s.slab(&[[0.95, 0.46, w], [0.95, 1.14, w * 0.985], [1.30, 1.17, w * 0.97], [2.40, 1.08, w * 0.93], [2.58, 0.98, w * 0.91], [2.62, 0.62, w * 0.94], [2.60, 0.44, w * 0.94]], &PAINT, &PAINT.open(0.85));
    s.block([-0.86, 0.34, -3.0], [0.86, 0.52, 2.5], &IRON.open(0.35));
    both(|h| {
        side(&mut s, h, [0.90, w], [0.46, 1.14], [-0.72, 0.96], &PAINT.open(0.85));
        // The bed: its sides, and the wheel boxes in it.
        side(&mut s, h, [0.86, w], [0.52, 1.16], [-3.04, -0.80], &PAINT.open(0.85));
        side(&mut s, h, [0.84, 0.99], [1.15, 1.19], [-3.05, -0.79], &RUBBER);
        side(&mut s, h, [0.58, 0.88], [0.70, 0.92], [-2.46, -1.50], &IRON);
        for z in [1.62, -1.98] {
            arch(&mut s, h, z, 0.49, [0.70, 1.02], &RUBBER);
        }
        // Handles, a crease along it, and the mirrors on their arms.
        side(&mut s, h, [w, w + 0.025], [0.98, 1.015], [-0.52, -0.36], &RUBBER);
        side(&mut s, h, [w, w + 0.012], [0.60, 0.64], [-0.66, 1.05], &DARK);
        s.limb([0.93 * h, 1.18, 0.84], [1.12 * h, 1.26, 0.80], [0.022, 0.022], &RUBBER);
        s.block([1.17 * h - 0.10, 1.16, 0.74], [1.17 * h + 0.10, 1.42, 0.84], &RUBBER);
        s.face(&[[1.17 * h - 0.08, 1.18, 0.735], [1.17 * h + 0.08, 1.18, 0.735], [1.17 * h + 0.08, 1.40, 0.735], [1.17 * h - 0.08, 1.40, 0.735]], [1.17 * h, 1.3, 0.8], &GLASS);
        // Lamps before and behind.
        s.block([0.74 * h - 0.17, 0.78, 2.50], [0.74 * h + 0.17, 0.95, 2.63], &LAMP);
        s.block([0.90 * h - 0.075, 0.70, -3.075], [0.90 * h + 0.075, 1.10, -3.03], &TAIL);
        // The posts of the cab.
        s.limb([0.88 * h, 1.14, 1.02], [0.70 * h, 1.80, 0.36], [0.040, 0.034], &PAINT);
        s.limb([0.90 * h, 1.14, -0.02], [0.72 * h, 1.80, -0.02], [0.040, 0.034], &RUBBER);
        s.limb([0.89 * h, 1.14, -0.72], [0.71 * h, 1.80, -0.60], [0.060, 0.050], &PAINT);
        // Chequers.
        for k in 0..12 {
            let z = -0.68 + 0.136 * k as f32;
            let y = if k % 2 == 0 { 0.74 } else { 0.83 };
            s.face(&[[(w + 0.004) * h, y, z], [(w + 0.004) * h, y, z + 0.136], [(w + 0.004) * h, y + 0.09, z + 0.136], [(w + 0.004) * h, y + 0.09, z]], [0.0, y, z], &RUBBER);
            let y = if k % 2 == 0 { 0.83 } else { 0.74 };
            s.face(&[[(w + 0.004) * h, y, z], [(w + 0.004) * h, y, z + 0.136], [(w + 0.004) * h, y + 0.09, z + 0.136], [(w + 0.004) * h, y + 0.09, z]], [0.0, y, z], &AMBER);
        }
    });
    // Roof, back of the cab, tailgate, bed.
    s.slab(&[[-0.66, 1.78, 0.70], [-0.62, 1.845, 0.69], [-0.10, 1.875, 0.69], [0.32, 1.84, 0.69], [0.40, 1.79, 0.70]], &PAINT, &PAINT);
    s.block([-0.90, 0.52, -0.80], [0.90, 1.16, -0.72], &PAINT.open(0.8));
    s.block([-0.98, 0.56, -3.06], [0.98, 1.16, -2.98], &PAINT.open(0.85));
    s.face(&[[-0.86, 0.70, -2.98], [0.86, 0.70, -2.98], [0.86, 0.70, -0.80], [-0.86, 0.70, -0.80]], [0.0; 3], &IRON.open(0.55));
    // Bumpers, grille, plates.
    s.block([-0.96, 0.42, 2.56], [0.96, 0.62, 2.70], &STEEL);
    s.block([-0.96, 0.42, -3.16], [0.96, 0.58, -3.02], &STEEL);
    s.block([-0.55, 0.66, 2.60], [0.55, 0.95, 2.635], &RUBBER);
    for k in 0..3 {
        s.block([-0.54, 0.71 + 0.08 * k as f32, 2.63], [0.54, 0.735 + 0.08 * k as f32, 2.65], &STEEL);
    }
    s.block([-0.16, 0.44, 2.70], [0.16, 0.56, 2.71], &WHITE);
    s.block([-0.16, 0.62, -3.075], [0.16, 0.74, -3.06], &WHITE);
    // The lamp on the roof, a box of somebody's tools and a coil of rope in the back.
    s.block([-0.46, 1.86, -0.26], [0.46, 1.90, -0.06], &RUBBER);
    s.block([-0.44, 1.90, -0.25], [-0.08, 2.00, -0.07], &AMBER);
    s.block([0.08, 1.90, -0.25], [0.44, 2.00, -0.07], &AMBER);
    s.block([-0.80, 0.70, -1.28], [0.80, 1.10, -0.86], &STEEL);
    s.block([-0.30, 0.70, -2.60], [0.24, 0.90, -2.10], &ink([0.30, 0.16, 0.03], Stuff::Dull));
    s
}

/// Its windows, which somebody inside looks through.
pub fn glass() -> Solid {
    let mut s = Solid::default();
    s.face(&[[-0.86, 1.15, 1.00], [0.86, 1.15, 1.00], [0.69, 1.79, 0.38], [-0.69, 1.79, 0.38]], [0.0, 1.2, 0.0], &GLASS);
    s.face(&[[-0.86, 1.16, -0.73], [0.86, 1.16, -0.73], [0.69, 1.79, -0.63], [-0.69, 1.79, -0.63]], [0.0, 1.2, 0.0], &GLASS);
    both(|h| s.face(&[[0.90 * h, 1.14, -0.70], [0.90 * h, 1.14, 0.98], [0.71 * h, 1.79, 0.38], [0.71 * h, 1.79, -0.60]], [0.0, 1.2, 0.0], &GLASS));
    s
}

/// What somebody in the truck sees of it.
pub fn cab() -> Solid {
    let mut s = Solid::default();
    // The board in front, with a hood over the dials, and a radio with a wire.
    s.slab(&[[0.70, 0.60, 0.88], [0.60, 0.98, 0.88], [0.62, 1.09, 0.88], [1.02, 1.145, 0.88]], &PLASTIC, &PLASTIC);
    s.slab(&[[0.50, 1.06, 0.0], [0.52, 1.13, 0.0]], &PLASTIC, &PLASTIC);
    s.block([-0.62, 1.085, 0.50], [-0.18, 1.115, 0.80], &RUBBER);
    s.block([-0.60, 0.93, 0.575], [-0.20, 1.085, 0.60], &RUBBER);
    for x in [-0.50, -0.30] {
        let ring = |r: f32| (0..14).map(|k| { let (a, b) = (k as f32 / 14.0 * core::f32::consts::TAU).sin_cos(); [x + a * r, 1.01 + b * r, 0.572] }).collect::<Vec<_>>();
        s.face(&ring(0.062), [x, 1.0, 1.0], &FACE);
        let low = ring(0.054).into_iter().map(|[a, b, _]| [a, b, 0.570]).collect::<Vec<_>>();
        s.face(&low, [x, 1.0, 1.0], &RUBBER);
        // Its marks, from low on the left round to low on the right.
        for k in 0..11 {
            let turn = (-125.0 + 25.0 * k as f32).to_radians();
            let (sin, cos) = turn.sin_cos();
            let (r0, wide) = if k % 2 == 0 { (0.040, 0.0022) } else { (0.045, 0.0013) };
            let at = |r: f32, d: f32| [x + sin * r + cos * d, 1.01 + cos * r - sin * d, 0.5685];
            s.face(&[at(r0, -wide), at(r0, wide), at(0.052, wide), at(0.052, -wide)], [x, 1.0, 1.0], &WHITE);
        }
    }
    s.block([-0.10, 0.84, 0.56], [0.12, 0.98, 0.62], &RUBBER);
    s.block([-0.08, 0.90, 0.555], [0.06, 0.95, 0.562], &ink([0.05, 0.20, 0.10], Stuff::Paint));
    both(|h| {
        s.block([0.60 * h - 0.09, 0.98, 0.585], [0.60 * h + 0.09, 1.05, 0.60], &RUBBER);
        // Doors from inside, with a ledge for an elbow.
        s.face(&[[0.89 * h, 0.56, -0.72], [0.89 * h, 0.56, 0.98], [0.89 * h, 1.15, 0.98], [0.89 * h, 1.15, -0.72]], [2.0 * h, 1.0, 0.0], &PLASTIC);
        side(&mut s, h, [0.80, 0.90], [1.12, 1.155], [-0.70, 0.95], &PLASTIC);
        side(&mut s, h, [0.80, 0.90], [0.82, 0.88], [-0.40, 0.30], &SEAT);
        // Posts and the edge of the roof, darker inside.
        s.limb([0.865 * h, 1.14, 0.985], [0.685 * h, 1.79, 0.345], [0.038, 0.032], &PLASTIC);
        s.block([0.40 * h - 0.26, 0.60, -0.58], [0.40 * h + 0.26, 0.78, -0.04], &SEAT);
        s.block([0.40 * h - 0.24, 0.78, -0.70], [0.40 * h + 0.24, 1.34, -0.58], &SEAT);
        s.block([0.38 * h - 0.16, 1.70, 0.20], [0.38 * h + 0.16, 1.73, 0.36], &PLASTIC);
    });
    s.face(&[[-0.69, 1.775, -0.62], [0.69, 1.775, -0.62], [0.69, 1.775, 0.37], [-0.69, 1.775, 0.37]], [0.0, 3.0, 0.0], &ink([0.20, 0.20, 0.19], Stuff::Dull));
    s.block([-0.70, 1.74, 0.33], [0.70, 1.79, 0.38], &PLASTIC);
    s.block([-0.12, 1.62, 0.36], [0.12, 1.69, 0.39], &RUBBER);
    s.face(&[[-0.88, 0.56, -0.72], [0.88, 0.56, -0.72], [0.88, 0.56, 0.98], [-0.88, 0.56, 0.98]], [0.0; 3], &RUBBER);
    s.limb([-0.40, 0.92, 0.62], [-0.40, 1.02, 0.36], [0.03, 0.022], &RUBBER);
    s
}

/// A road wheel of a radius of one, with its outside to the right.
pub fn road_wheel() -> Solid {
    let mut s = Solid::default();
    const SIDES: u32 = 18;
    let rim = |k: u32, r: f32, x: f32| {
        let (sin, cos) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos();
        [x, cos * r, sin * r]
    };
    let band = |s: &mut Solid, [r0, x0]: [f32; 2], [r1, x1]: [f32; 2], inside: [f32; 3], ink: &Ink| {
        for k in 0..SIDES {
            s.face(&[rim(k, r0, x0), rim(k + 1, r0, x0), rim(k + 1, r1, x1), rim(k, r1, x1)], inside, ink);
        }
    };
    let middle = [0.0; 3];
    band(&mut s, [0.94, -0.30], [1.0, -0.22], middle, &RUBBER.open(0.5));
    band(&mut s, [1.0, -0.22], [1.0, 0.22], middle, &RUBBER.open(0.6));
    band(&mut s, [1.0, 0.22], [0.92, 0.31], middle, &RUBBER);
    band(&mut s, [0.92, 0.31], [0.62, 0.30], middle, &RUBBER);
    band(&mut s, [0.62, 0.30], [0.56, 0.20], [2.0, 0.0, 0.0], &STEEL.open(0.7));
    s.face(&(0..SIDES).map(|k| rim(k, 0.56, 0.20)).collect::<Vec<_>>(), middle, &STEEL.open(0.8));
    s.face(&(0..SIDES).map(|k| rim(k, 0.94, -0.30)).collect::<Vec<_>>(), middle, &IRON.open(0.4));
    // The tread, the holes and the nuts, by which one sees it turn.
    for k in 0..SIDES {
        let a = k as f32 + 0.5;
        let place = |r: f32, x: f32, d: f32| { let (sin, cos) = ((a + d) / SIDES as f32 * core::f32::consts::TAU).sin_cos(); [x, cos * r, sin * r] };
        s.face(&[place(1.004, -0.20, -0.2), place(1.004, 0.20, -0.05), place(1.004, 0.20, 0.15), place(1.004, -0.20, 0.0)], middle, &ink([0.006; 3], Stuff::Dull));
    }
    for k in 0..6 {
        let a = k as f32 / 6.0 * core::f32::consts::TAU;
        let at = |r: f32, d: f32, x: f32| { let (sin, cos) = (a + d).sin_cos(); [x, cos * r, sin * r] };
        s.face(&[at(0.36, -0.22, 0.206), at(0.50, -0.18, 0.206), at(0.50, 0.18, 0.206), at(0.36, 0.22, 0.206)], middle, &RUBBER);
        s.limb(at(0.20, 0.5, 0.20), at(0.20, 0.5, 0.25), [0.030, 0.026], &IRON);
    }
    s.limb([0.19, 0.0, 0.0], [0.28, 0.0, 0.0], [0.11, 0.09], &IRON);
    s
}

/// A bar with a fork at the wheel, an eye at the hook, and two small wheels to walk it about on.
pub fn tow_bar() -> Solid {
    let mut s = Solid::default();
    s.limb([0.0, 0.0, 0.45], [0.0, 0.06, 4.25], [0.055, 0.050], &PAINT);
    both(|h| s.limb([0.0, 0.0, 0.55], [0.19 * h, 0.0, 0.0], [0.040, 0.034], &PAINT));
    s.limb([-0.24, 0.0, 0.0], [0.24, 0.0, 0.0], [0.030, 0.030], &STEEL);
    s.limb([0.0, 0.06, 4.20], [0.0, 0.08, 4.42], [0.075, 0.060], &STEEL);
    both(|h| {
        s.limb([0.0, 0.0, 1.5], [0.30 * h, -0.20, 1.5], [0.025, 0.022], &STEEL);
        s.limb([0.27 * h, -0.24, 1.5], [0.36 * h, -0.24, 1.5], [0.13, 0.13], &RUBBER);
    });
    for z in [2.2, 2.7, 3.2] {
        s.block([-0.062, -0.03, z], [0.062, 0.095, z + 0.22], &RUBBER);
    }
    s
}

/// A block with a slope to it, facing back along z.
pub fn chock() -> Solid {
    let mut s = Solid::default();
    s.slab(&[[-0.12, 0.0, 0.26], [0.10, 0.19, 0.26], [0.13, 0.0, 0.26]], &PAINT, &PAINT);
    s
}

/// The arm of a gate, red and white, with a weight behind its post.
pub fn barrier() -> Solid {
    let mut s = Solid::default();
    const RED: Ink = ink([0.42, 0.020, 0.014], Stuff::Paint);
    for k in 0..9 {
        let (z, thin) = (0.10 + 0.58 * k as f32, 0.062 - 0.003 * k as f32);
        s.block([-0.028, -thin, z], [0.028, thin, z + 0.58], if k % 2 == 0 { &WHITE } else { &RED });
    }
    s.block([-0.10, -0.16, -0.62], [0.10, 0.12, -0.12], &IRON);
    s
}
/// What it turns on.
pub fn booth() -> Solid {
    let mut s = Solid::default();
    s.block([-0.20, 0.0, -0.22], [0.20, 1.02, 0.22], &STEEL);
    s.block([-0.23, 1.02, -0.25], [0.23, 1.10, 0.25], &AMBER);
    s
}

/// Paint on the ground, a metre of it along z.
pub fn line() -> Solid {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    s.sheet(&[[-0.09, 0.0, -0.02], [0.09, 0.0, -0.02], [0.09, 0.0, 1.02], [-0.09, 0.0, 1.02]], &own(1.0, Stuff::Dull));
    s
}

/// The hand of a dial.
pub fn needle() -> Solid {
    let mut s = Solid::default();
    s.face(&[[-0.0035, -0.010, 0.0], [0.0035, -0.010, 0.0], [0.0012, 0.047, 0.0], [-0.0012, 0.047, 0.0]], [0.0, 0.0, 1.0], &AMBER);
    s.block([-0.006, -0.006, -0.002], [0.006, 0.006, 0.001], &RUBBER);
    s
}

/// Rubber on the road, lengthwise.
pub fn skid() -> Solid {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    s.sheet(&[[-0.10, 0.0, -0.27], [0.10, 0.0, -0.27], [0.10, 0.0, 0.27], [-0.10, 0.0, 0.27]], &ink([0.030, 0.029, 0.028], Stuff::Dull));
    s
}

/// A steering wheel, facing back along z, of a radius of 0.19.
pub fn hand_wheel() -> Solid {
    let mut s = Solid::default();
    const SIDES: usize = 20;
    let at = |k: usize| { let (sin, cos) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos(); [sin * 0.19, cos * 0.19, 0.0] };
    for k in 0..SIDES {
        s.limb(at(k), at(k + 1), [0.014, 0.014], &RUBBER);
    }
    for k in [5, 10, 15] {
        s.limb([0.0, 0.0, 0.03], at(k), [0.016, 0.012], &PLASTIC);
    }
    s.block([-0.05, -0.05, -0.005], [0.05, 0.05, 0.05], &PLASTIC);
    s
}

/// Somebody who sits and holds a wheel, seen from outside. His seat is at the middle.
pub fn driver() -> Solid {
    let mut s = Solid::default();
    let (coat, cloth, skin) = (own(1.0, Stuff::Dull), ink([0.085, 0.095, 0.070], Stuff::Dull), ink([0.40, 0.23, 0.15], Stuff::Dull));
    both(|h| {
        s.limb([0.11 * h, 0.10, 0.02], [0.13 * h, 0.12, 0.46], [0.085, 0.066], &cloth);
        s.limb([0.13 * h, 0.14, 0.46], [0.13 * h, -0.24, 0.54], [0.060, 0.050], &cloth);
        s.block([0.13 * h - 0.05, -0.28, 0.48], [0.13 * h + 0.05, -0.20, 0.72], &RUBBER);
        s.limb([0.23 * h, 0.56, 0.0], [0.27 * h, 0.32, 0.16], [0.062, 0.050], &coat);
        s.limb([0.27 * h, 0.32, 0.16], [0.15 * h, 0.38, 0.46], [0.048, 0.036], &coat);
        s.limb([0.15 * h, 0.38, 0.46], [0.13 * h, 0.41, 0.53], [0.040, 0.034], &skin);
        // Cups over the ears.
        s.limb([0.075 * h, 0.80, 0.02], [0.125 * h, 0.80, 0.02], [0.050, 0.042], &RUBBER);
    });
    s.slab(&[[-0.13, 0.02, 0.16], [-0.15, 0.40, 0.21], [-0.10, 0.62, 0.17], [-0.03, 0.665, 0.09], [0.05, 0.655, 0.09], [0.10, 0.58, 0.17], [0.13, 0.36, 0.20], [0.14, 0.02, 0.17]], &coat, &coat);
    // Two bright bands over the coat.
    for y in [0.22, 0.44] {
        s.slab(&[[-0.152, y, 0.212], [-0.156, y + 0.05, 0.214]], &WHITE, &WHITE);
        s.slab(&[[0.142, y + 0.05, 0.206], [0.146, y, 0.204]], &WHITE, &WHITE);
    }
    s.limb([0.0, 0.62, 0.0], [0.0, 0.74, 0.02], [0.055, 0.052], &skin);
    s.tube(&[[-0.10, 0.80, 0.045, 0.06], [-0.05, 0.81, 0.082, 0.105], [0.04, 0.80, 0.084, 0.115], [0.095, 0.785, 0.058, 0.085], [0.115, 0.77, 0.02, 0.03]], 10, |_, up| if up > 0.35 { RUBBER } else { skin });
    // The peak of a cap, and the band that holds the cups.
    s.face(&[[-0.07, 0.862, 0.07], [0.07, 0.862, 0.07], [0.05, 0.845, 0.19], [-0.05, 0.845, 0.19]], [0.0, 0.0, 0.0], &RUBBER);
    s
}
