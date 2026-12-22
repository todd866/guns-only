//! What everything looks like: near, and from afar. Each is right in outline first; from two hundred
//! feet up at four hundred knots that is what one sees.
//!
//! A vehicle's middle is on the ground under its back axle.

use super::shape::{Ink, Solid, Stuff, ink, own};
use guns_life::Shape;

const GLASS: Ink = ink([0.018, 0.022, 0.026], Stuff::Glass);
const BLACK: Ink = ink([0.020, 0.020, 0.021], Stuff::Dull);
const IRON: Ink = ink([0.055, 0.053, 0.050], Stuff::Dull);
const BODY: Ink = own(1.0, Stuff::Paint);
const LAMP: Ink = ink([0.75, 0.75, 0.72], Stuff::Lamp);
const TAIL: Ink = ink([0.30, 0.012, 0.010], Stuff::TailLamp);
const STEEL: Ink = ink([0.34, 0.34, 0.33], Stuff::Paint);

/// The boxes that stand for something when it throws its shadow: half width, half height and half
/// length, then the middle's height and how far forward it is, and how solid it is.
pub type Block = [f32; 6];

pub struct Model {
    pub near: Solid,
    pub far: Solid,
    /// Metres to the farthest corner.
    pub reach: f32,
    /// Two, the second empty where one will do.
    pub shade: [Block; 2],
}

const NOTHING: Block = [0.0; 6];

pub fn model(shape: Shape) -> Model {
    let (near, far, shade) = match shape {
        Shape::Car => (car(true), car(false), [[0.88, 0.34, 2.2, 0.64, 1.30, 1.0], [0.70, 0.25, 1.1, 1.20, 0.95, 1.0]]),
        Shape::Pickup => (pickup(true), pickup(false), [[0.98, 0.40, 2.85, 0.78, 1.65, 1.0], [0.82, 0.38, 1.0, 1.55, 2.0, 1.0]]),
        Shape::Lorry => (lorry(true), lorry(false), [[1.2, 1.30, 2.9, 2.15, 1.2, 1.0], [1.15, 1.05, 0.95, 1.75, 5.15, 1.0]]),
        Shape::Bus => (bus(true), bus(false), [[1.2, 1.15, 4.6, 1.85, 2.2, 1.0], [1.0, 0.5, 0.75, 1.1, 7.5, 1.0]]),
        Shape::Tractor => (tractor(true), tractor(false), [[0.85, 0.75, 1.3, 0.95, 0.9, 0.9], [0.62, 0.60, 0.62, 2.1, 0.25, 0.9]]),
        Shape::Trailer => (trailer(true), trailer(false), [[1.15, 0.55, 2.6, 1.35, 0.9, 1.0], NOTHING]),
        Shape::Goose => (goose(true), goose(false), [[0.10, 0.09, 0.42, 0.0, 0.05, 1.0], [0.55, 0.02, 0.11, 0.0, 0.0, 0.7]]),
        Shape::Gull => (gull(true), gull(false), [[0.07, 0.06, 0.24, 0.0, 0.0, 1.0], [0.45, 0.02, 0.08, 0.0, 0.0, 0.7]]),
        Shape::Crow => (crow(true), crow(false), [[0.07, 0.06, 0.24, 0.0, 0.0, 1.0], [0.40, 0.02, 0.10, 0.0, 0.0, 0.7]]),
        Shape::Crane => (crane(true), crane(false), [[0.10, 0.09, 0.5, 0.0, 0.1, 1.0], [0.85, 0.02, 0.18, 0.0, 0.0, 0.7]]),
        Shape::Eagle => (eagle(true), eagle(false), [[0.10, 0.09, 0.40, 0.0, 0.0, 1.0], [0.95, 0.02, 0.22, 0.0, 0.0, 0.8]]),
    };
    let reach = near.corners.iter().map(|c| (c.at[0] * c.at[0] + c.at[1] * c.at[1] + c.at[2] * c.at[2]).sqrt()).fold(0.0, f32::max);
    Model { near, far, reach, shade }
}

fn car(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.30]);
    let w = 0.89;
    s.slab(&[[-2.10, 0.28, w * 0.95], [-2.20, 0.58, w], [-2.12, 0.94, w * 0.95], [-1.62, 1.00, w * 0.94], [0.80, 0.98, w * 0.94], [1.85, 0.80, w * 0.90], [2.14, 0.60, w * 0.86], [2.12, 0.26, w * 0.90]], &BODY, &BODY.open(0.8));
    s.slab(&[[-1.80, 0.98, 0.78], [-1.15, 1.42, 0.61], [-0.10, 1.45, 0.60], [0.86, 0.98, 0.77]], &GLASS, &GLASS);
    s.face(&[[-0.60, 1.462, -1.16], [0.60, 1.462, -1.16], [0.58, 1.482, -0.12], [-0.58, 1.482, -0.12]], [0.0; 3], &BODY);
    if near {
        s.wheels(&[-1.30, 1.40], 0.33, 0.90, 0.22, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.62 * hand - 0.17, 0.60, 2.02], [0.62 * hand + 0.17, 0.74, 2.10], &LAMP);
            s.block([0.64 * hand - 0.16, 0.66, -2.21], [0.64 * hand + 0.16, 0.82, -2.16], &TAIL);
            // The posts between the windows.
            s.face(&[[0.785 * hand, 0.98, -0.42], [0.785 * hand, 0.98, -0.30], [0.612 * hand, 1.46, -0.30], [0.612 * hand, 1.46, -0.42]], [0.0, 1.2, -0.4], &BODY);
        }
        s.face(&[[-0.8, 0.5, 2.15], [0.8, 0.5, 2.15], [0.8, 0.28, 2.15], [-0.8, 0.28, 2.15]], [0.0; 3], &BLACK);
    } else {
        s.block([-0.80, 0.02, -1.65], [0.80, 0.30, 1.72], &BLACK.open(0.4));
    }
    s
}

fn pickup(near: bool) -> Solid {
    let mut s = Solid::at([0.0, 0.0, 1.65]);
    let w = 0.98;
    // Bonnet and doors, then the sides of the bed.
    s.slab(&[[-0.62, 0.42, w], [-0.62, 1.16, w], [1.45, 1.18, w], [2.72, 1.08, w * 0.95], [2.86, 0.70, w * 0.95], [2.84, 0.40, w * 0.95]], &BODY, &BODY.open(0.85));
    s.slab(&[[-0.72, 1.16, 0.90], [-0.58, 1.86, 0.74], [0.78, 1.88, 0.73], [1.55, 1.16, 0.88]], &GLASS, &GLASS);
    s.face(&[[-0.74, 1.89, -0.60], [0.74, 1.89, -0.60], [0.71, 1.91, 0.76], [-0.71, 1.91, 0.76]], [0.0; 3], &BODY);
    for hand in [-1.0, 1.0] {
        let (a, b) = (w * hand, (w - 0.10) * hand);
        s.block([a.min(b), 0.46, -2.80], [a.max(b), 1.18, -0.62], &BODY.open(0.85));
        if near {
            s.face(&[[0.895 * hand, 1.16, 0.12], [0.895 * hand, 1.16, 0.28], [0.735 * hand, 1.89, 0.24], [0.735 * hand, 1.89, 0.10]], [0.0, 1.5, 0.2], &BODY);
        }
    }
    s.block([-w, 0.46, -2.86], [w, 1.16, -2.76], &BODY.open(0.85));
    s.face(&[[-0.88, 0.66, -2.76], [0.88, 0.66, -2.76], [0.88, 0.66, -0.62], [-0.88, 0.66, -0.62]], [0.0; 3], &IRON.open(0.45));
    if near {
        s.wheels(&[-1.65, 1.95], 0.40, 0.99, 0.26, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.76 * hand - 0.16, 0.80, 2.78], [0.76 * hand + 0.16, 1.02, 2.87], &LAMP);
            s.block([0.90 * hand - 0.07, 0.72, -2.89], [0.90 * hand + 0.07, 1.08, -2.85], &TAIL);
        }
        s.face(&[[-0.6, 1.0, 2.88], [0.6, 1.0, 2.88], [0.6, 0.66, 2.88], [-0.6, 0.66, 2.88]], [0.0; 3], &BLACK);
        s.block([-0.95, 0.42, 2.80], [0.95, 0.60, 2.98], &STEEL);
        s.block([-0.95, 0.42, -2.98], [0.95, 0.58, -2.84], &STEEL);
    } else {
        s.block([-0.90, 0.02, -2.05], [0.90, 0.46, 2.35], &BLACK.open(0.4));
    }
    s
}

fn lorry(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.45, 0.55, -1.9], [0.45, 0.95, 6.0], &IRON.open(0.4));
    // The box, ribbed, and the cab.
    s.block([-1.22, 0.95, -1.7], [1.22, 3.42, 4.05], &ink([0.60, 0.60, 0.57], Stuff::Paint));
    s.slab(&[[4.2, 0.70, 1.13], [4.2, 2.70, 1.08], [5.55, 2.72, 1.06], [6.05, 1.85, 1.10], [6.15, 0.62, 1.12]], &BODY, &BODY.open(0.85));
    s.face(&[[-0.98, 2.60, 5.66], [0.98, 2.60, 5.66], [1.02, 1.88, 6.07], [-1.02, 1.88, 6.07]], [0.0, 1.5, 4.5], &GLASS);
    for hand in [-1.0, 1.0] {
        s.face(&[[1.115 * hand, 1.85, 4.75], [1.115 * hand, 1.85, 5.85], [1.09 * hand, 2.5, 5.55], [1.09 * hand, 2.5, 4.75]], [0.0, 2.0, 5.2], &GLASS);
    }
    if near {
        s.wheels(&[0.0, 1.35, 4.9], 0.50, 1.18, 0.34, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.85 * hand - 0.18, 0.80, 6.12], [0.85 * hand + 0.18, 1.02, 6.19], &LAMP);
            s.block([0.95 * hand - 0.16, 0.76, -1.76], [0.95 * hand + 0.16, 0.92, -1.70], &TAIL);
            for k in 0..6 {
                let z = -1.3 + k as f32 * 0.98;
                let (a, b) = (1.22 * hand, 1.26 * hand);
                s.block([a.min(b), 1.0, z], [a.max(b), 3.4, z + 0.09], &STEEL);
            }
        }
        s.block([-0.08, 0.6, 4.08], [0.10, 3.25, 4.2], &IRON);
    } else {
        s.block([-1.0, 0.02, -0.5], [1.0, 0.95, 5.4], &BLACK.open(0.4));
    }
    s
}

fn bus(near: bool) -> Solid {
    let mut s = Solid::default();
    let w = 1.2;
    s.slab(&[[-2.55, 0.62, w], [-2.55, 2.75, w * 0.97], [-2.35, 3.02, w * 0.80], [6.35, 3.02, w * 0.80], [6.62, 2.70, w * 0.97], [6.70, 0.62, w]], &BODY, &BODY.open(0.9));
    s.slab(&[[6.62, 0.60, 1.05], [6.66, 1.72, 0.98], [8.05, 1.52, 0.92], [8.22, 0.60, 1.0]], &BODY, &BODY.open(0.85));
    // Black hood, window bands and rub rails.
    for hand in [-1.0, 1.0] {
        let x = w * 0.985 * hand;
        s.face(&[[x + 0.012 * hand, 1.95, -2.2], [x + 0.012 * hand, 1.95, 6.2], [x + 0.004 * hand, 2.62, 6.2], [x + 0.004 * hand, 2.62, -2.2]], [0.0, 2.0, 2.0], &GLASS);
        for y in [1.22, 1.72] {
            let x = w * hand;
            s.face(&[[x + 0.02 * hand, y, -2.5], [x + 0.02 * hand, y, 6.6], [x + 0.02 * hand, y + 0.09, 6.6], [x + 0.02 * hand, y + 0.09, -2.5]], [0.0, y, 2.0], &BLACK);
        }
    }
    s.face(&[[-1.0, 1.85, 6.71], [1.0, 1.85, 6.71], [0.98, 2.62, 6.67], [-0.98, 2.62, 6.67]], [0.0; 3], &GLASS);
    s.face(&[[-0.8, 1.35, -2.57], [0.8, 1.35, -2.57], [0.8, 2.5, -2.57], [-0.8, 2.5, -2.57]], [0.0, 1.5, 2.0], &GLASS);
    if near {
        s.wheels(&[0.0, 6.0], 0.50, 1.17, 0.32, 10);
        for hand in [-1.0, 1.0] {
            s.block([0.78 * hand - 0.15, 0.90, 8.18], [0.78 * hand + 0.15, 1.16, 8.24], &LAMP);
            s.block([0.95 * hand - 0.12, 0.95, -2.60], [0.95 * hand + 0.12, 1.20, -2.55], &TAIL);
            // Posts between the windows.
            for k in 0..8 {
                let z = -1.35 + k as f32 * 1.05;
                let x = w * 0.985 * hand + 0.02 * hand;
                s.face(&[[x, 1.95, z], [x, 1.95, z + 0.12], [x, 2.62, z + 0.12], [x, 2.62, z]], [0.0, 2.2, z], &BODY);
            }
        }
    } else {
        s.block([-1.0, 0.02, -0.6], [1.0, 0.62, 6.6], &BLACK.open(0.4));
    }
    s
}

fn tractor(near: bool) -> Solid {
    let mut s = Solid::default();
    // Bonnet, nose and the box under the cab.
    s.slab(&[[0.55, 0.62, 0.36], [0.55, 1.52, 0.36], [2.55, 1.36, 0.33], [2.90, 1.10, 0.31], [2.88, 0.62, 0.32]], &BODY, &BODY.open(0.85));
    s.block([-0.45, 0.6, -0.55], [0.45, 1.2, 0.6], &IRON.open(0.5));
    s.slab(&[[-0.55, 1.15, 0.70], [-0.42, 2.48, 0.62], [0.62, 2.48, 0.60], [0.92, 1.20, 0.66]], &GLASS, &GLASS);
    s.block([-0.72, 2.48, -0.60], [0.72, 2.66, 0.78], &BODY);
    for hand in [-1.0, 1.0] {
        // Mudguards over the great back wheels.
        let (a, b) = (0.62 * hand, 1.08 * hand);
        s.face(&[[a, 1.72, -0.55], [b, 1.68, -0.55], [b, 1.72, 0.5], [a, 1.76, 0.5]], [0.0, 0.5, 0.0], &BODY);
        s.face(&[[a, 1.72, -0.55], [b, 1.68, -0.55], [b, 1.05, -0.98], [a, 1.05, -0.98]], [0.0, 0.5, 0.0], &BODY);
        if near {
            for (z, half) in [(-0.50, 0.65), (0.75, 0.64)] {
                let x = half * hand;
                s.block([x - 0.035, 1.18, z - 0.04], [x + 0.035, 2.5, z + 0.04], &BLACK);
            }
            s.block([0.25 * hand - 0.07, 1.02, 2.88], [0.25 * hand + 0.07, 1.16, 2.93], &LAMP);
        }
    }
    s.wheels(&[0.0], 0.88, 1.06, 0.46, if near { 14 } else { 6 });
    s.wheels(&[2.35], 0.55, 0.92, 0.32, if near { 12 } else { 6 });
    if near {
        s.block([0.20, 1.45, 1.5], [0.29, 2.35, 1.6], &IRON);
    }
    s
}

fn trailer(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-1.18, 0.95, -1.75], [1.18, 1.75, 3.45], &BODY);
    // Grain, a little heaped.
    let grain = ink([0.46, 0.33, 0.12], Stuff::Dull);
    s.face(&[[-1.1, 1.76, -1.65], [1.1, 1.76, -1.65], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[1.1, 1.76, -1.65], [1.1, 1.76, 3.35], [0.0, 2.05, 1.4], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[-1.1, 1.76, -1.65], [-1.1, 1.76, 3.35], [0.0, 2.05, 1.4], [0.0, 2.05, 0.2]], [0.0; 3], &grain);
    s.face(&[[-1.1, 1.76, 3.35], [1.1, 1.76, 3.35], [0.0, 2.05, 1.4]], [0.0; 3], &grain);
    s.block([-0.08, 0.72, 3.4], [0.08, 0.88, 4.6], &IRON);
    s.block([-0.9, 0.7, -1.5], [0.9, 0.95, 3.3], &IRON.open(0.4));
    s.wheels(&[-0.5, 0.65], 0.48, 1.12, 0.32, if near { 10 } else { 6 });
    s
}

const DARK: Ink = ink([0.016, 0.015, 0.015], Stuff::Dull);

fn goose(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 6 } else { 4 };
    let coat = |along: f32, up: f32| if along < 0.16 { ink([0.62, 0.60, 0.56], Stuff::Dull) } else if up < -0.3 { own(1.0, Stuff::Dull) } else { own(0.52, Stuff::Dull) };
    s.tube(&[[-0.40, 0.03, 0.02, 0.015], [-0.26, 0.01, 0.085, 0.07], [-0.02, 0.0, 0.125, 0.115], [0.20, 0.005, 0.09, 0.085], [0.32, 0.02, 0.04, 0.045]], sides, coat);
    // The long black neck stretched out in front, a white chin, and the bill.
    let neck = |along: f32, _: f32| if (0.55..0.85).contains(&along) && near { ink([0.66, 0.64, 0.60], Stuff::Dull) } else { DARK };
    s.tube(&[[0.28, 0.02, 0.045, 0.05], [0.50, 0.045, 0.028, 0.030], [0.62, 0.055, 0.036, 0.042], [0.70, 0.050, 0.030, 0.034], [0.80, 0.042, 0.008, 0.008]], sides, neck);
    s.sheet(&[[-0.04, 0.03, -0.36], [0.04, 0.03, -0.36], [0.085, 0.025, -0.54], [-0.085, 0.025, -0.54]], &DARK);
    let wing = |share: f32, front: bool| if share > 0.6 || !front { own(0.20, Stuff::Feather) } else { own(0.50, Stuff::Feather) };
    if near {
        s.wings(0.06, &[[0.06, 0.17, -0.15], [0.24, 0.21, -0.15], [0.42, 0.20, -0.13], [0.62, 0.12, -0.13], [0.78, -0.02, -0.14], [0.86, -0.12, -0.17]], 2, wing);
    } else {
        s.wings(0.06, &[[0.05, 0.17, -0.15], [0.42, 0.20, -0.13], [0.84, -0.06, -0.16]], 1, wing);
    }
    s
}

/// A sandhill crane: neck out in front, legs trailing far behind, broad fingered wings.
fn crane(near: bool) -> Solid {
    let mut s = Solid::default();
    let sides = if near { 6 } else { 4 };
    s.tube(&[[-0.36, 0.02, 0.03, 0.02], [-0.18, 0.0, 0.10, 0.085], [0.06, 0.0, 0.12, 0.11], [0.26, 0.01, 0.06, 0.06]], sides, |_, _| own(1.0, Stuff::Dull));
    let neck = |along: f32, up: f32| if along > 0.70 && up > 0.0 { ink([0.30, 0.03, 0.02], Stuff::Dull) } else if along > 0.9 { DARK } else { own(1.0, Stuff::Dull) };
    s.tube(&[[0.24, 0.01, 0.045, 0.045], [0.52, 0.02, 0.024, 0.026], [0.68, 0.025, 0.032, 0.034], [0.76, 0.02, 0.015, 0.018], [0.90, 0.01, 0.005, 0.006]], sides, neck);
    for hand in [-1.0, 1.0] {
        s.sheet(&[[0.03 * hand, 0.0, -0.30], [0.055 * hand, 0.0, -0.30], [0.045 * hand, 0.01, -0.86], [0.02 * hand, 0.01, -0.86]], &DARK);
    }
    let wing = |share: f32, front: bool| if share > 0.75 || !front { own(0.32, Stuff::Feather) } else { own(0.9, Stuff::Feather) };
    s.wings(0.06, &[[0.07, 0.16, -0.17], [0.38, 0.20, -0.18], [0.68, 0.17, -0.17], [0.90, 0.06, -0.16], [0.99, -0.03, -0.15]], 2, wing);
    s
}

fn gull(near: bool) -> Solid {
    let mut s = Solid::default();
    let white = |_: f32, up: f32| if up > 0.4 { own(0.75, Stuff::Dull) } else { own(1.0, Stuff::Dull) };
    s.tube(&[[-0.24, 0.02, 0.02, 0.01], [-0.10, 0.0, 0.055, 0.05], [0.06, 0.0, 0.07, 0.065], [0.18, 0.015, 0.045, 0.045], [0.28, 0.01, 0.008, 0.008]], if near { 6 } else { 4 }, white);
    s.sheet(&[[-0.03, 0.02, -0.20], [0.03, 0.02, -0.20], [0.08, 0.02, -0.34], [-0.08, 0.02, -0.34]], &own(1.0, Stuff::Feather));
    let wing = |share: f32, front: bool| if share > 0.93 { ink([0.02, 0.02, 0.02], Stuff::Feather) } else if front { own(0.55, Stuff::Feather) } else { own(0.95, Stuff::Feather) };
    s.wings(0.03, &[[0.04, 0.10, -0.07], [0.26, 0.15, -0.03], [0.48, 0.07, -0.05], [0.66, -0.08, -0.12]], 1, wing);
    s
}

fn crow(near: bool) -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-0.18, 0.01, 0.02, 0.012], [-0.06, 0.0, 0.06, 0.05], [0.08, 0.0, 0.065, 0.06], [0.18, 0.02, 0.045, 0.045], [0.29, 0.01, 0.008, 0.01]], if near { 6 } else { 4 }, |_, _| own(1.0, Stuff::Paint));
    s.sheet(&[[-0.03, 0.01, -0.15], [0.03, 0.01, -0.15], [0.09, 0.01, -0.35], [-0.09, 0.01, -0.35]], &own(1.0, Stuff::Feather));
    s.wings(0.03, &[[0.04, 0.10, -0.11], [0.22, 0.13, -0.11], [0.38, 0.08, -0.13], [0.48, -0.04, -0.13]], 1, |_, _| own(1.0, Stuff::Feather));
    s
}

fn eagle(near: bool) -> Solid {
    let mut s = Solid::default();
    let white = ink([0.72, 0.70, 0.64], Stuff::Dull);
    s.tube(&[[-0.30, 0.02, 0.03, 0.02], [-0.08, 0.0, 0.10, 0.09], [0.16, 0.0, 0.11, 0.10], [0.30, 0.02, 0.07, 0.07], [0.42, 0.025, 0.05, 0.05], [0.52, 0.0, 0.01, 0.015]], if near { 6 } else { 4 }, |along, _| if along > 0.62 { white } else { own(1.0, Stuff::Dull) });
    s.sheet(&[[-0.05, 0.02, -0.24], [0.05, 0.02, -0.24], [0.17, 0.02, -0.52], [-0.17, 0.02, -0.52]], &ink([0.72, 0.70, 0.64], Stuff::Feather));
    // Broad, straight wings like planks, with fingers at the ends.
    s.wings(0.05, &[[0.08, 0.20, -0.22], [0.45, 0.24, -0.24], [0.80, 0.22, -0.22], [1.02, 0.12, -0.18], [1.10, 0.02, -0.12]], 2, |share, _| own(if share > 0.7 { 0.6 } else { 1.0 }, Stuff::Feather));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_stand_on_the_ground_and_are_light() {
        for shape in Shape::ALL {
            let m = model(shape);
            let (near, far) = (m.near.indices.len() / 3, m.far.indices.len() / 3);
            println!("{shape:?}: {near} triangles near, {far} far, reach {:.2} m", m.reach);
            assert!(near <= 700 && far <= near && far <= 230, "{shape:?}");
            assert!(m.near.indices.iter().all(|i| (*i as usize) < m.near.corners.len()));
            if m.reach > 2.0 {
                let low = m.near.corners.iter().map(|c| c.at[1]).fold(f32::MAX, f32::min);
                assert!(low.abs() < 0.05, "{shape:?} stands at {low}");
            }
        }
    }
}
