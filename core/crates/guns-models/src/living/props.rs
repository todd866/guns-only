//! Things that stand about on some days and not on others: see `props` in guns-app. Each is small, because there may be two hundred,
//! and stands on the ground at its middle unless it says otherwise. They run along z, which is the way they face.

use super::shape::{Ink, Joint, Solid, Stuff, ink, own};

const RED: Ink = ink([0.46, 0.022, 0.014], Stuff::Paint);
pub(super) const WHITE: Ink = ink([0.62, 0.62, 0.60], Stuff::Paint);
pub(super) const ORANGE: Ink = ink([0.72, 0.13, 0.010], Stuff::Dull);
pub(super) const STEEL: Ink = ink([0.34, 0.34, 0.33], Stuff::Paint);
pub(super) const BLACK: Ink = ink([0.022, 0.022, 0.023], Stuff::Dull);
const WOOD: Ink = ink([0.36, 0.23, 0.11], Stuff::Dull);
const SAND: Ink = ink([0.40, 0.33, 0.20], Stuff::Dull);
const NET: Ink = ink([0.055, 0.070, 0.034], Stuff::Dull);
const EARTH: Ink = ink([0.17, 0.105, 0.058], Stuff::Dull);

/// Metres of a mast in one piece.
pub const PIECE: f32 = 6.0;

/// One piece of a lattice mast, in the body's own paint.
pub fn mast(near: bool) -> Solid {
    let mut s = Solid::default();
    let (half, paint) = (0.42, own(1.0, Stuff::Paint));
    let posts = [[-half, -half], [half, -half], [half, half], [-half, half]];
    for k in 0..4 {
        let ([x, z], [a, b]) = (posts[k], posts[(k + 1) % 4]);
        s.limb([x, 0.0, z], [x, PIECE, z], [0.045, 0.045], &paint);
        let bays = if near { 4 } else { 1 };
        for n in 0..bays {
            let (low, high) = (PIECE * n as f32 / bays as f32, PIECE * (n + 1) as f32 / bays as f32);
            let (from, to) = if (n + k).is_multiple_of(2) { ([x, low, z], [a, high, b]) } else { ([a, low, b], [x, high, z]) };
            s.limb(from, to, [0.022, 0.022], &paint);
        }
    }
    s
}
/// Its top: the lamp that aircraft see it by, and a rod.
pub fn lamp() -> Solid {
    let mut s = Solid::default();
    s.block([-0.5, 0.0, -0.5], [0.5, 0.06, 0.5], &STEEL);
    s.limb([0.0, 0.06, 0.0], [0.0, 2.6, 0.0], [0.03, 0.015], &STEEL);
    s.limb([0.3, 0.06, 0.0], [0.3, 0.42, 0.0], [0.13, 0.13], &ink([1.0, 0.05, 0.03], Stuff::Tube));
    s
}

/// Two metres of bags, breast high.
pub fn sandbags(near: bool) -> Solid {
    let mut s = Solid::default();
    if !near {
        s.block([-0.34, 0.0, -1.0], [0.34, 1.05, 1.0], &SAND);
        return s;
    }
    for row in 0..5 {
        let (y, wide, late) = (0.21 * row as f32, 0.36 - 0.035 * row as f32, if row % 2 == 0 { 0.0 } else { 0.25 });
        for k in 0..4 {
            let z = -1.0 + 0.5 * k as f32 + late * 0.5;
            let shade = [0.94, 1.0, 0.86, 1.05][(k + 3 * row) % 4];
            s.block([-wide, y + 0.01, z + 0.015], [wide, y + 0.205, z + 0.485], &Ink { color: SAND.color.map(|c| c * shade), ..SAND });
        }
    }
    s
}

/// A round fuel tank of six metres' radius, with a net over it on poles.
pub fn netted_tank(near: bool) -> Solid {
    let mut s = Solid::default();
    const SIDES: usize = 12;
    let ring = |k: usize, r: f32, y: f32| { let (sin, cos) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos(); [r * sin, y, r * cos] };
    for k in 0..SIDES {
        s.face(&[ring(k, 6.0, 0.0), ring(k + 1, 6.0, 0.0), ring(k + 1, 6.0, 6.4), ring(k, 6.0, 6.4)], [0.0, 3.0, 0.0], &WHITE.open(0.55));
        // It hangs from pole to pole, lower between them, and nearly to the ground outside.
        let sag = |k: usize| if k.is_multiple_of(2) { 7.5 } else { 6.9 };
        s.face(&[[0.0, 8.6, 0.0], ring(k, 6.6, sag(k)), ring(k + 1, 6.6, sag(k + 1))], [0.0, 0.0, 0.0], &NET);
        s.face(&[ring(k, 6.6, sag(k)), ring(k + 1, 6.6, sag(k + 1)), ring(k + 1, 10.0, 1.3), ring(k, 10.0, 1.3)], [0.0, 0.0, 0.0], &Ink { color: NET.color.map(|c| c * if k % 3 == 0 { 0.8 } else { 1.0 }), ..NET });
        if near && k.is_multiple_of(2) {
            s.limb(ring(k, 6.6, 0.0), ring(k, 6.6, 7.6), [0.06, 0.05], &WOOD);
            s.limb(ring(k, 10.0, 1.3), ring(k, 11.0, 0.0), [0.03, 0.03], &BLACK);
        }
    }
    s
}

/// A board over a window. It leans on a wall that is behind it.
pub fn boards() -> Solid {
    let mut s = Solid::default();
    for k in 0..3 {
        let x = -0.75 + 0.5 * k as f32;
        s.block([x + 0.005, 0.85, 0.02], [x + 0.495, 2.15, 0.05], &Ink { color: WOOD.color.map(|c| c * [1.0, 0.88, 1.08][k]), ..WOOD });
    }
    for y in [1.05, 1.90] {
        s.block([-0.80, y - 0.05, 0.05], [0.80, y + 0.05, 0.085], &WOOD);
    }
    s
}

/// The back half of an articulated lorry, on its legs.
pub fn box_trailer(near: bool) -> Solid {
    let mut s = Solid::default();
    s.block([-1.25, 1.15, -4.4], [1.25, 3.85, 4.4], &own(1.0, Stuff::Paint));
    s.block([-0.9, 0.85, -4.2], [0.9, 1.15, 4.2], &BLACK.open(0.4));
    if near {
        s.wheels(&[-3.2, -1.95], 0.50, 1.22, 0.45, 10);
        for x in [-0.8, 0.8] {
            s.limb([x, 0.0, 2.6], [x, 0.95, 2.6], [0.07, 0.07], &STEEL);
            s.block([x - 0.12, 1.25, -4.44], [x + 0.12, 1.40, -4.40], &RED);
        }
        s.block([-0.02, 1.25, -4.43], [0.02, 3.75, -4.40], &BLACK);
    } else {
        s.block([-1.2, 0.0, -3.7], [1.2, 0.9, -1.45], &BLACK);
    }
    s
}

pub fn cone() -> Solid {
    let mut s = Solid::default();
    s.block([-0.20, 0.0, -0.20], [0.20, 0.035, 0.20], &BLACK);
    s.limb([0.0, 0.03, 0.0], [0.0, 0.34, 0.0], [0.13, 0.085], &ORANGE);
    s.limb([0.0, 0.34, 0.0], [0.0, 0.50, 0.0], [0.085, 0.062], &WHITE);
    s.limb([0.0, 0.50, 0.0], [0.0, 0.74, 0.0], [0.062, 0.025], &ORANGE);
    s
}

/// A striped board on two feet, across the way it faces.
pub fn road_board() -> Solid {
    let mut s = Solid::default();
    for x in [-1.0, 1.0] {
        s.limb([x, 0.0, -0.35], [x, 0.0, 0.35], [0.05, 0.05], &BLACK);
        s.limb([x, 0.0, 0.0], [x, 1.12, 0.0], [0.03, 0.03], &STEEL);
    }
    for k in 0..8 {
        let x = -1.2 + 0.3 * k as f32;
        s.block([x, 0.72, -0.02], [x + 0.3, 1.02, 0.02], if k % 2 == 0 { &RED } else { &WHITE });
    }
    s.limb([-1.0, 1.12, 0.0], [-1.0, 1.30, 0.0], [0.07, 0.07], &ink([1.0, 0.42, 0.03], Stuff::Tube));
    s
}

/// What came out of a hole in the road.
pub fn heap() -> Solid {
    let mut s = Solid::default();
    const SIDES: usize = 9;
    let ring = |k: usize| { let k = k % SIDES; let (sin, cos) = (k as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos(); let r = [1.5, 1.8, 1.6][k % 3]; [r * sin * 0.8, 0.0, r * cos * 1.2] };
    for k in 0..SIDES {
        s.face(&[ring(k), ring(k + 1), [0.15, 1.05, -0.2]], [0.0, 0.0, 0.0], &Ink { color: EARTH.color.map(|c| c * [1.0, 0.82, 1.15][k % 3]), ..EARTH });
    }
    s
}

/// Three metres of slats on wire, for snow to lie behind.
pub fn snow_fence(near: bool) -> Solid {
    let mut s = Solid::default();
    s.limb([0.0, 0.0, -1.5], [0.0, 1.45, -1.5], [0.035, 0.035], &STEEL);
    if near {
        for k in 0..14 {
            let z = -1.42 + 0.215 * k as f32;
            s.block([-0.012, 0.12, z - 0.05], [0.012, 1.30, z + 0.05], &ORANGE);
        }
        for y in [0.35, 1.05] {
            s.limb([0.02, y, -1.5], [0.02, y, 1.5], [0.012, 0.012], &STEEL);
        }
    } else {
        // As much of it as there is of the slats.
        for k in 0..4 {
            let y = 0.12 + 0.32 * k as f32;
            s.block([-0.012, y, -1.5], [0.012, y + 0.15, 1.5], &ORANGE);
        }
    }
    s
}

/// An inflatable 25 m race pylon on a dark floating pontoon. Its upper column uses `Joint::Folds` so a burst
/// pylon visibly collapses down onto the pontoon (`pose[1]` 0..1). Bold horizontal bands mark the 10-20 m
/// racing window in crisp white against the pylon's own tint colour.
pub fn pylon(near: bool) -> Solid {
    let mut s = Solid::default();
    // Floating barge/pontoon base (stays fixed on the water).
    s.block([-2.4, 0.0, -2.4], [2.4, 0.65, 2.4], &BLACK);
    s.block([-2.1, 0.65, -2.1], [2.1, 0.95, 2.1], &STEEL);

    // Tapered inflatable tower: collapses into `[0.0, 0.95, 0.0]` when burst.
    s.moves(super::shape::Joint::Folds { into: [0.0, 0.95, 0.0] });
    let sides = if near { 8usize } else { 5usize };
    // Height, radius, and whether this band is white (else pylon's own colour).
    let rings: [(f32, f32, bool); 8] = [
        (0.95, 1.85, false),
        (5.5, 1.68, false),
        (9.5, 1.52, true),
        (13.5, 1.32, false),
        (17.5, 1.10, true),
        (21.5, 0.88, false),
        (24.6, 0.68, false),
        (25.0, 0.12, true),
    ];
    let pt = |k: usize, y: f32, r: f32| -> [f32; 3] {
        let (sn, cs) = ((k % sides) as f32 / sides as f32 * core::f32::consts::TAU).sin_cos();
        [r * sn, y, r * cs]
    };
    let tint = own(1.0, Stuff::Paint);
    let band = ink([0.84, 0.85, 0.84], Stuff::Paint);
    for w in rings.windows(2) {
        let [(y0, r0, is_white), (y1, r1, _)] = [w[0], w[1]];
        let paint = if is_white { &band } else { &tint };
        let mid = [0.0, 0.5 * (y0 + y1), 0.0];
        for k in 0..sides {
            s.face(&[pt(k, y0, r0), pt(k + 1, y0, r0), pt(k + 1, y1, r1), pt(k, y1, r1)], mid, paint);
        }
    }
    s.moves(super::shape::Joint::Fixed);
    s
}

/// A bright glowing collar near the top of a pylon, placed on the next two gates so the route ahead stands out.
pub fn pylon_light() -> Solid {
    let mut s = Solid::default();
    s.moves(super::shape::Joint::Folds { into: [0.0, 0.95, 0.0] });
    const SIDES: usize = 8;
    let pt = |k: usize, y: f32, r: f32| -> [f32; 3] {
        let (sn, cs) = ((k % SIDES) as f32 / SIDES as f32 * core::f32::consts::TAU).sin_cos();
        [r * sn, y, r * cs]
    };
    let glow = own(1.0, Stuff::Tube);
    for (y0, r0, y1, r1) in [(22.0f32, 0.94f32, 24.7f32, 0.78f32), (10.0, 1.56, 11.4, 1.48)] {
        let mid = [0.0, 0.5 * (y0 + y1), 0.0];
        for k in 0..SIDES {
            s.face(&[pt(k, y0, r0), pt(k + 1, y0, r0), pt(k + 1, y1, r1), pt(k, y1, r1)], mid, &glow);
        }
    }
    // Top cap beacon.
    s.block([-0.55, 24.7, -0.55], [0.55, 25.5, 0.55], &glow);
    s.moves(super::shape::Joint::Fixed);
    s
}

/// A timber trail register with a folded metal roof and maps pinned on both faces.
pub fn kiosk(near: bool) -> Solid {
    let mut s = Solid::default();
    let paint = own(1.0, Stuff::Paint);
    for x in [-1.22, 1.22] {
        s.block([x - 0.10, -0.22, -0.11], [x + 0.10, 2.34, 0.11], &WOOD);
    }
    s.block([-1.14, 0.84, -0.08], [1.14, 2.24, 0.08], &paint);
    s.slab(&[[-0.70, 2.29, 1.58], [0.0, 2.64, 1.58], [0.70, 2.29, 1.58],
             [0.70, 2.20, 1.58], [0.0, 2.55, 1.58], [-0.70, 2.20, 1.58]], &NET, &WOOD);
    if near {
        s.block([-1.40, 0.76, -0.22], [1.40, 0.86, 0.22], &WOOD);
        for z in [-0.09, 0.09] {
            s.block([-0.96, 1.02, z - 0.01], [0.12, 1.92, z + 0.01], &WHITE);
            for y in [1.02, 1.48] {
                s.block([0.30, y, z - 0.01], [0.87, y + 0.38, z + 0.01], &SAND);
            }
            for (x, y, a, b) in [(-0.86, 1.12, -0.46, 1.50), (-0.46, 1.50, -0.30, 1.44), (-0.30, 1.44, 0.0, 1.84)] {
                s.limb([x, y, z * 1.2], [a, b, z * 1.2], [0.024; 2], &NET);
            }
        }
    }
    s
}

/// Two pumps under a striped canopy. Long axis follows the road.
pub fn island(near: bool) -> Solid {
    let mut s = Solid::default();
    let paint = own(1.0, Stuff::Paint);
    s.block([-3.1, 3.92, -4.5], [3.1, 4.06, 4.5], &WHITE);
    s.block([-3.1, 4.06, -4.5], [3.1, 4.42, 4.5], &paint);
    // Twin peaks mark the trail crew's stops, matching the patch on each pack.
    s.block([-3.12, 4.36, -4.52], [3.12, 4.46, 4.52], &ORANGE);
    for h in [-1.0, 1.0] {
        let z = h * 4.54;
        s.block([-1.18, 3.95, z - 0.09], [1.18, 4.96, z + 0.09], &paint);
        let front = z + h * 0.10;
        s.face(&[[-0.94, 4.10, front], [-0.30, 4.85, front], [0.34, 4.10, front]], [0.0; 3], &WHITE);
        let front = front + h * 0.01;
        s.face(&[[0.0, 4.10, front], [0.5, 4.67, front], [1.0, 4.10, front]], [0.0; 3], &WHITE);
        if near {
            // Reflective cuffs on the bollards facing the entrance.
            for x in [-0.65,0.65] {
                s.limb([x,0.80,h*3.5],[x,0.91,h*3.5],[0.073;2],&WHITE);
            }
        }
    }
    s.block([-0.84, -0.20, -3.9], [0.84, 0.17, 3.9], &STEEL);
    for h in [-1.0, 1.0] {
        let z = h * 2.0;
        s.block([-0.17, 0.17, z - 0.17], [0.17, 3.94, z + 0.17], &WHITE);
        s.block([-0.43, 0.17, z - 0.56], [0.43, 1.18, z + 0.56], &paint);
        s.block([-0.45, 1.18, z - 0.57], [0.45, 1.86, z + 0.57], &WHITE);
        if near {
            s.face(&[[-2.5,3.91,z-0.12],[2.5,3.91,z-0.12],[2.5,3.91,z+0.12],[-2.5,3.91,z+0.12]],
                [0.,4.,z],&ink([1.0,0.85,0.54],Stuff::Tube));
            for x in [-0.65, 0.65] {
                s.limb([x, 0.16, h * 3.5], [x, 1.04, h * 3.5], [0.065; 2], &ORANGE);
                super::pump::dispenser(&mut s,x.signum(),z);
            }
        }
    }
    s
}

/// A flexible roadside marker. Both faces point along the same local X axis.
/// Cut the arrow into the sheet so it stays legible at grazing angles.
pub fn chevron() -> Solid {
    let mut s = Solid::default();
    let yellow = ink([1.,0.60,0.012], Stuff::Paint);
    s.block([-0.048,-0.25,-0.04],[0.048,0.75,0.04],&STEEL);
    s.block([-0.060,0.08,-0.052],[0.060,0.23,0.052],&BLACK);
    s.block([-0.45,0.72,-0.022],[0.45,1.76,0.022],&BLACK);
    for z in [-0.026,0.026] {
        for end in [0.76,1.72] {
            let edges = [(-0.41,-0.41), (-0.06,-0.38), (0.38,0.06), (0.41,0.41)];
            for (pair, ink) in edges.windows(2).zip([&yellow,&BLACK,&yellow]) {
                let [(a,b),(c,d)] = [pair[0],pair[1]];
                s.face(&[[a,1.24,z],[b,end,z],[d,end,z],[c,1.24,z]], [0.,1.24,0.], ink);
            }
        }
    }
    s
}

/// Two-sided feather banner. The shoulder is on local +X and the road on -X.
pub fn stage_flag(near: bool) -> Solid {
    let mut s = Solid::default();
    let dye = own(1., Stuff::Banner);
    s.block([-0.32,-0.38,-0.32],[0.32,0.18,0.32],&BLACK);
    s.limb([0.,0.16,0.],[0.,4.8,0.],[0.06,0.035],&BLACK);
    if near {
        // Weighted rubber foot with moulded ribs and a bolted swivel plate.
        let rubber = ink([0.046,0.049,0.051],Stuff::Dull);
        for side in [-1.,1.] {
            let x=side*0.24;
            for j in -2..=2 {
                let z=j as f32*0.11;
                s.block([x-0.06,0.178,z-0.032],[x+0.06,0.198,z+0.032],&rubber);
            }
            for z in [-0.115,0.115] {
                s.block([side*0.115-0.019,0.2,z-0.019],[side*0.115+0.019,0.23,z+0.019],&BLACK);
            }
        }
        s.block([-0.16,0.18,-0.16],[0.16,0.205,0.16],&STEEL);
        s.limb([0.,0.205,0.],[0.,0.4,0.],[0.095,0.076],&rubber);
        s.tube(&[[-0.11,0.32,0.03,0.03],[0.11,0.32,0.03,0.03]],8,|_,_|STEEL);
        s.block([-0.078,0.4,-0.078],[0.078,0.44,0.078],&ORANGE);
        s.limb([0.07,0.42,0.],[0.23,0.76,0.],[0.019;2],&ORANGE);
        for y in [0.75,2.18,3.92] {
            s.block([-0.064,y,-0.064],[0.073,y+0.06,0.064],&rubber);
        }
    }
    // One two-sided print. Share the grid across distances so the
    // shoulder and the free edge stay in phase on a model switch.
    s.moves(Joint::Banner);
    s.skin([4,10], |i,j| {
        let x = [0.,0.36,0.72,0.885,1.05][i as usize];
        let low = 0.65+0.47*x/1.05;
        let high = if i <= 2 { 4.8-0.17*x/0.72 } else { 4.63-0.51*(x-0.72)/0.33 };
        [x,low+(high-low)*j as f32/10.,0.]
    },[0.,2.,-1.],&dye);
    s
}

#[test]
fn marker_fabric_keeps_the_same_anchors_at_both_distances() {
    let fabric = |near| stage_flag(near).corners.into_iter().filter_map(|c| {
        let cloth = c.normal[3] == Stuff::Banner as i8;
        assert_eq!(c.joint[0] == 22,cloth);
        cloth.then_some(c.at)
    }).collect::<Vec<_>>();
    let points = fabric(true);
    assert_eq!(points,fabric(false));
    assert_eq!(points.iter().filter(|p| p[0] == 0.).count(),11);
    assert!(points.iter().any(|p| p[0] == 1.05 && (p[1]-4.12).abs()<0.0001));
}
