//! Models for fighting a hillside fire from the air:
//! - collapsible firefighting bucket on a long line (`bucket`, `line`)
//! - twin-turboprop amphibious scooping aeroplane, its glazing, and its solid flight deck (`scooper`, `scooper_glass`, `scooper_cab`)
//! - soft ground aim mark and wet firebreak patch (`drop_mark`, `wet_patch`)

use super::Block;
use super::aircraft::Made;
use super::shape::{Ink, Joint, Solid, Stuff, ink};

const YELLOW: Ink = ink([0.84, 0.54, 0.02], Stuff::Clearcoat);
const RED: Ink = ink([0.62, 0.035, 0.02], Stuff::Clearcoat);
const BUCKET_RED: Ink = ink([0.80, 0.13, 0.02], Stuff::Paint);
const BUCKET_BAND: Ink = ink([0.88, 0.62, 0.02], Stuff::Paint);
const HULL_WHITE: Ink = ink([0.64, 0.65, 0.66], Stuff::Enamel);
const BELLY_GREY: Ink = ink([0.34, 0.36, 0.38], Stuff::Enamel);
const METAL: Ink = ink([0.46, 0.48, 0.50], Stuff::Brushed);
const DARK: Ink = ink([0.024, 0.025, 0.028], Stuff::Dull);
const ANTI_GLARE: Ink = ink([0.020, 0.022, 0.026], Stuff::Dull);
const FASCIA: Ink = ink([0.075, 0.080, 0.088], Stuff::Fascia);
const PANEL: Ink = ink([0.115, 0.122, 0.132], Stuff::Inside);
const CAB_WALL: Ink = ink([0.16, 0.165, 0.175], Stuff::Inside);
const SEAT_CLOTH: Ink = ink([0.045, 0.050, 0.058], Stuff::Dull);
const HARNESS: Ink = ink([0.26, 0.24, 0.18], Stuff::Dull);
const BEZEL: Ink = ink([0.24, 0.25, 0.26], Stuff::Bezel);
const DIAL: Ink = ink([0.045, 0.050, 0.058], Stuff::Dial);
const WATER_BLUE: Ink = ink([0.06, 0.28, 0.42], Stuff::Enamel);
const GLASS: Ink = ink([0.020, 0.028, 0.034], Stuff::Glass);
const LAMP_RED: Ink = ink([0.55, 0.03, 0.02], Stuff::TailLamp);
const LAMP_WHITE: Ink = ink([0.75, 0.76, 0.74], Stuff::Lamp);
const DROP_RING: Ink = ink([0.48, 0.72, 0.84], Stuff::Paint);
const WET_EARTH: Ink = ink([0.030, 0.036, 0.042], Stuff::Dull);

const NOTHING: Block = [0.0; 6];

/// Ring of N points in the XZ plane at height `y` with radius `r`, wound counter-clockwise from +Y
/// so `Solid::band(&lower, &upper, ..)` faces outward.
fn ring<const N: usize>(y: f32, r: f32) -> [[f32; 3]; N] {
    core::array::from_fn(|i| {
        let a = i as f32 * core::f32::consts::TAU / N as f32;
        let (s, c) = a.sin_cos();
        [r * s, y, r * c]
    })
}

/// Collapsible 1,200 L firefighting bucket hung beneath the helicopter.
/// Origin is at the bucket centre (`y = -0.60` valve bottom to `y = +0.72` rim, swivel at `y = +2.25`).
pub(super) fn bucket() -> Made {
    let make = |near: bool| {
        let mut s = Solid::default();
        if near {
            let r_bot = ring::<16>(-0.52, 0.34);
            let r_low = ring::<16>(-0.12, 0.56);
            let r_mid = ring::<16>(0.24, 0.67);
            let r_band = ring::<16>(0.44, 0.71);
            let r_top = ring::<16>(0.68, 0.73);
            let r_lip = ring::<16>(0.73, 0.76);
            let r_in_top = ring::<16>(0.68, 0.68);
            let r_in_water = ring::<16>(0.22, 0.54);
            s.band(&r_bot, &r_low, &BUCKET_RED);
            s.band(&r_low, &r_mid, &BUCKET_RED);
            s.band(&r_mid, &r_band, &BUCKET_BAND);
            s.band(&r_band, &r_top, &BUCKET_RED);
            s.band(&r_top, &r_lip, &DARK);
            s.band(&r_in_top, &r_lip, &DARK);
            s.band(&r_in_water, &r_in_top, &DARK.open(0.6));
            s.face(&r_in_water, [0.0, -2.0, 0.0], &WATER_BLUE.open(0.8));
            // Bottom dump valve sleeve & steel cinch ring.
            let r_valve = ring::<16>(-0.78, 0.25);
            s.band(&r_valve, &r_bot, &DARK);
            s.face(&r_valve, [0.0, 0.0, 0.0], &METAL);
            // 6 suspension straps rising from rim lugs to the overhead swivel head.
            let swivel = [0.0, 2.25, 0.0];
            for k in 0..6 {
                let a = k as f32 * core::f32::consts::TAU / 6.0;
                let (sn, cs) = a.sin_cos();
                let lug = [0.73 * cs, 0.70, 0.73 * sn];
                s.limb(lug, swivel, [0.018, 0.014], &METAL);
                // Vertical stiffening batten along the fabric side.
                s.limb([0.36 * cs, -0.48, 0.36 * sn], [0.73 * cs, 0.68, 0.73 * sn], [0.016, 0.018], &DARK);
            }
            // Control head & steel swivel shackle at top.
            s.block([-0.10, 2.15, -0.10], [0.10, 2.40, 0.10], &METAL);
            s.block([-0.13, 1.98, -0.13], [0.13, 2.16, 0.13], &BUCKET_BAND);
        } else {
            let r_bot = ring::<8>(-0.55, 0.34);
            let r_mid = ring::<8>(0.25, 0.68);
            let r_top = ring::<8>(0.72, 0.74);
            s.band(&r_bot, &r_mid, &BUCKET_RED);
            s.band(&r_mid, &r_top, &BUCKET_BAND);
            s.face(&r_top, [0.0, -1.0, 0.0], &WATER_BLUE);
            s.face(&r_bot, [0.0, 1.0, 0.0], &DARK);
        }
        s
    };
    (make(true), make(false), [[0.75, 0.75, 0.75, 0.1, 0.0, 0.85], NOTHING])
}

/// 10-metre braided steel long-line cable segment along +Y (0..10 m).
pub(super) fn line() -> Made {
    let mut s = Solid::default();
    s.limb([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.028, 0.028], &DARK);
    let mut far = Solid::default();
    far.limb([0.0, 0.0, 0.0], [0.0, 10.0, 0.0], [0.036, 0.036], &DARK);
    (s, far, [NOTHING; 2])
}

/// Soft translucent-looking aim ring on the ground showing where water dropped now will land.
/// Uses `Joint::Flat` so it drapes cleanly onto sloped hills. Nominal radius 7 m.
pub(super) fn drop_mark() -> Made {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    const N: usize = 32;
    let r_in = 6.72f32;
    let r_out = 7.10f32;
    for k in 0..N {
        let a0 = k as f32 * core::f32::consts::TAU / N as f32;
        let a1 = (k + 1) as f32 * core::f32::consts::TAU / N as f32;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        s.face(
            &[
                [r_in * c0, 0.06, r_in * s0],
                [r_out * c0, 0.06, r_out * s0],
                [r_out * c1, 0.06, r_out * s1],
                [r_in * c1, 0.06, r_in * s1],
            ],
            [0.0, -4.0, 0.0],
            &DROP_RING,
        );
    }
    // Four slender cardinal ticks pointing inward.
    for k in 0..4 {
        let a = k as f32 * core::f32::consts::FRAC_PI_2;
        let (sn, cs) = a.sin_cos();
        let (px, pz) = (-sn * 0.16, cs * 0.16);
        let p0 = [cs * 5.2, 0.06, sn * 5.2];
        let p1 = [cs * 6.72, 0.06, sn * 6.72];
        s.face(
            &[
                [p0[0] - px, 0.06, p0[2] - pz],
                [p0[0] + px, 0.06, p0[2] + pz],
                [p1[0] + px, 0.06, p1[2] + pz],
                [p1[0] - px, 0.06, p1[2] - pz],
            ],
            [0.0, -4.0, 0.0],
            &DROP_RING,
        );
    }
    s.moves(Joint::Fixed);
    let far = Solid::default();
    (s, far, [NOTHING; 2])
}

/// Dark wet ground patch (`7 m x 7 m`, `Joint::Flat`) marking a soaked firebreak square.
pub(super) fn wet_patch() -> Made {
    let mut s = Solid::default();
    s.moves(Joint::Flat);
    let h = 3.7f32;
    s.face(&[[-h, 0.04, -h], [h, 0.04, -h], [h, 0.04, h], [-h, 0.04, h]], [0.0, -4.0, 0.0], &WET_EARTH);
    s.moves(Joint::Fixed);
    let mut far = Solid::default();
    far.moves(Joint::Flat);
    far.face(&[[-h, 0.04, -h], [h, 0.04, -h], [h, 0.04, h], [-h, 0.04, h]], [0.0, -4.0, 0.0], &WET_EARTH);
    far.moves(Joint::Fixed);
    (s, far, [NOTHING; 2])
}

/// One wing on each side with a real section: a round leading edge, thickest a third of the way back, and a thin
/// trailing edge. `root` and `tip` are `[x, y, z at the front, z at the back]`; `thick` is at the root.
fn wing_panel(s: &mut Solid, root: [f32; 4], tip: [f32; 4], thick: f32, above: &Ink, below: &Ink) {
    // Chord shares and half thickness (a share of the largest) of a symmetrical section, with a little camber.
    const SECTION: [[f32; 2]; 8] = [
        [0.0, 0.0], [0.025, 0.55], [0.08, 0.82], [0.2, 0.98], [0.35, 1.0], [0.55, 0.86], [0.8, 0.5], [1.0, 0.06],
    ];
    let n = SECTION.len() as u32 - 1;
    for hand in [-1.0f32, 1.0] {
        let at = |c: [f32; 4], share: f32, half: f32, up: f32| {
            let t = thick * 0.5 * half * if c[0].abs() == root[0].abs() { 1.0 } else { 0.55 };
            let camber = 0.25 * thick * (1.0 - (2.0 * share - 1.0) * (2.0 * share - 1.0));
            [c[0] * hand, c[1] + camber + up * t, c[2] + (c[3] - c[2]) * share]
        };
        let inside = [0.5 * (root[0] + tip[0]) * hand, 0.5 * (root[1] + tip[1]), 0.5 * (root[2] + root[3])];
        for (up, ink) in [(1.0f32, above), (-1.0, below)] {
            s.skin([n, 1], |i, j| {
                let [share, half] = SECTION[i as usize];
                at(if j == 0 { root } else { tip }, share, half, up)
            }, inside, ink);
        }
        // The tip is closed.
        let mut cap: Vec<[f32; 3]> = SECTION.iter().map(|&[sh, h]| at(tip, sh, h, 1.0)).collect();
        cap.extend(SECTION.iter().rev().skip(1).take(SECTION.len() - 2).map(|&[sh, h]| at(tip, sh, h, -1.0)));
        s.face(&cap, inside, below);
    }
}

/// The hull's section at a station: keel, top and half width, from a table read between its stations. `fore`
/// says which side of the step: the keel drops 0.27 m there, as a planing hull's does.
fn hull_at(z: f32, fore: bool) -> (f32, f32, f32) {
    // z, keel, top, half width
    const AFT: [[f32; 4]; 7] = [
        [-11.6, 0.62, 1.22, 0.16], [-10.2, 0.28, 1.26, 0.38], [-8.0, -0.32, 1.36, 0.70], [-5.6, -0.92, 1.50, 1.02],
        [-3.0, -1.42, 1.62, 1.26], [-1.0, -1.66, 1.68, 1.32], [0.35, -1.78, 1.68, 1.33],
    ];
    const FORE: [[f32; 4]; 8] = [
        [0.38, -2.05, 1.68, 1.34], [2.4, -2.04, 1.68, 1.34], [4.2, -1.94, 1.64, 1.30], [5.5, -1.74, 1.34, 1.20],
        [6.5, -1.46, 0.92, 1.02], [7.4, -1.12, 0.52, 0.76], [8.1, -0.78, 0.16, 0.44], [8.5, -0.52, -0.06, 0.14],
    ];
    let table: &[[f32; 4]] = if fore { &FORE } else { &AFT };
    let k = table.iter().position(|r| r[0] >= z).unwrap_or(table.len() - 1).max(1);
    let (a, b) = (table[k - 1], table[k]);
    let t = ((z - a[0]) / (b[0] - a[0]).max(1e-3)).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t) * 0.35 + t * 0.65;
    (a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t)
}

/// A point on the hull's skin: `k` runs from the keel (0) through the chine (2) and up the side to the top (7),
/// and may be fractional; `hand` is the side.
fn hull_point(k: f32, z: f32, fore: bool, hand: f32) -> [f32; 3] {
    let (keel, top, w) = hull_at(z, fore);
    // A deep V below the chine, then a round side and a round back.
    const AROUND: [[f32; 2]; 8] = [
        [0.0, 0.0], [0.52, 0.19], [0.98, 0.34], [1.0, 0.52], [0.99, 0.70], [0.90, 0.86], [0.56, 0.975], [0.0, 1.0],
    ];
    let i = (k.floor() as usize).min(6);
    let f = k - i as f32;
    let (a, b) = (AROUND[i], AROUND[i + 1]);
    let (x, up) = (a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f);
    // The V is measured in metres of deadrise, the side in shares of the height above the chine.
    let chine = keel + 0.34 * w;
    let y = if up <= 0.34 { keel + up * w } else { chine + (up - 0.34) / 0.66 * (top - chine) };
    [x * w * hand, y, z]
}

/// Twin-turboprop amphibious scooping aeroplane exterior: a round boat hull with a step and a keel, a rounded nose,
/// framed windows, panel lines and doors as lines in the paint, and the stains of water and exhaust.
/// Origin at CG matching `guns_flight::scooper` (hull step at `y = -2.05, z = 0.35`, span `28.6 m`).
pub(super) fn scooper() -> Made {
    const LINE: Ink = ink([0.50, 0.32, 0.02], Stuff::Paint);
    const STAIN: Ink = ink([0.30, 0.27, 0.20], Stuff::Dull);
    const WATERLINE: Ink = ink([0.36, 0.34, 0.30], Stuff::Enamel);
    let make = |near: bool| {
        let mut s = Solid::default();
        let steps = if near { 16u32 } else { 6 };
        let around = if near { 2u32 } else { 1 };
        for (fore, from, to) in [(false, -11.6f32, 0.35f32), (true, 0.38, 8.5)] {
            let z = |j: u32| from + (to - from) * j as f32 / steps as f32;
            let inside = [0.0, 0.0, 0.5 * (from + to)];
            // The V bottom below each chine: hard at the keel and at the chine.
            for hand in [-1.0f32, 1.0] {
                s.skin([2 * around, steps], |i, j| hull_point(i as f32 / around as f32, z(j), fore, hand), inside, &HULL_WHITE);
            }
            // The side and the back, in one piece over the top so that the light runs round it.
            let n = 10 * around;
            s.skin([n, steps], |i, j| {
                let u = i as f32 / around as f32;
                if u <= 5.0 { hull_point(2.0 + u, z(j), fore, 1.0) } else { hull_point(12.0 - u, z(j), fore, -1.0) }
            }, inside, &YELLOW);
            // The stern and the bow are closed.
            let ring = |zz: f32| -> Vec<[f32; 3]> {
                let mut r: Vec<[f32; 3]> = (0..=7).map(|k| hull_point(k as f32, zz, fore, 1.0)).collect();
                r.extend((1..7).rev().map(|k| hull_point(k as f32, zz, fore, -1.0)));
                r
            };
            s.face(&ring(if fore { to } else { from }), inside, if fore { &RED } else { &YELLOW });
        }
        // The step: a riser under the keel between the two parts of the bottom.
        for hand in [-1.0f32, 1.0] {
            for k in 0..2 {
                let (a0, a1) = (hull_point(k as f32, 0.35, false, hand), hull_point(k as f32 + 1.0, 0.35, false, hand));
                let (b0, b1) = (hull_point(k as f32, 0.38, true, hand), hull_point(k as f32 + 1.0, 0.38, true, hand));
                s.face(&[a0, a1, b1, b0], [0.0, 0.0, 2.0], &BELLY_GREY);
            }
        }
        // A keel strip along the bottom, and a spray rail along each chine.
        s.limb(hull_point(0.0, -9.0, false, 1.0), hull_point(0.0, 0.35, false, 1.0), [0.05, 0.05], &BELLY_GREY);
        s.limb(hull_point(0.0, 0.38, true, 1.0), hull_point(0.0, 7.8, true, 1.0), [0.05, 0.05], &BELLY_GREY);
        for hand in [-1.0f32, 1.0] {
            s.limb(hull_point(2.0, 0.5, true, hand), hull_point(2.0, 7.2, true, hand), [0.035, 0.035], &BELLY_GREY);
        }
        // Red nose and tail, the black glare panel ahead of the windscreen.
        let patch = |s: &mut Solid, k0: f32, k1: f32, z0: f32, z1: f32, fore: bool, lift: f32, ink: &Ink| {
            for hand in [-1.0f32, 1.0] {
                let (ni, nj) = (((k1 - k0) * 2.0).ceil().max(1.0) as u32, ((z1 - z0) / 0.6).ceil().max(1.0) as u32);
                s.skin([ni, nj], |i, j| {
                    let k = k0 + (k1 - k0) * i as f32 / ni as f32;
                    let zz = z0 + (z1 - z0) * j as f32 / nj as f32;
                    let p = hull_point(k, zz, fore, hand);
                    let c = hull_point(k, zz, fore, 0.0);
                    let out = [p[0] - c[0], p[1] - c[1] + 0.001, 0.0];
                    let len = (out[0] * out[0] + out[1] * out[1]).sqrt().max(1e-3);
                    [p[0] + out[0] / len * lift, p[1] + out[1] / len * lift, p[2]]
                }, [0.0, 0.0, 0.5 * (z0 + z1)], ink);
            }
        };
        if near {
            patch(&mut s, 2.0, 7.0, 7.3, 8.45, true, 0.016, &RED);
            patch(&mut s, 5.6, 7.0, 5.9, 7.3, true, 0.016, &ANTI_GLARE);
            patch(&mut s, 2.0, 7.0, -11.55, -9.6, false, 0.016, &RED);
            // The cheatline along both sides.
            patch(&mut s, 3.55, 3.85, -9.4, 0.35, false, 0.016, &RED);
            patch(&mut s, 3.55, 3.85, 0.38, 6.2, true, 0.016, &RED);
            // Where the water runs along it: a worn band at the waterline, stained behind the step.
            patch(&mut s, 2.0, 2.45, -6.0, 0.35, false, 0.014, &WATERLINE);
            patch(&mut s, 2.0, 2.45, 0.38, 6.0, true, 0.014, &WATERLINE);
            patch(&mut s, 0.6, 1.4, -3.6, 0.3, false, 0.014, &STAIN);
            // Panel lines round the hull, rivet rows along it, and the doors, drawn in the paint.
            for zz in [-9.0f32, -6.9, -4.6, -2.2, 0.36, 2.2, 4.1] {
                let fore = zz > 0.35;
                patch(&mut s, 2.3, 7.0, zz, zz + 0.022, fore, 0.018, &LINE);
            }
            for k in [4.6f32, 6.3] {
                patch(&mut s, k, k + 0.03, -9.0, 0.34, false, 0.018, &LINE);
                patch(&mut s, k, k + 0.03, 0.39, 5.4, true, 0.018, &LINE);
            }
            for hand in [-1.0f32, 1.0] {
                // The crew door on the left and the cargo door on the right: an outline in the paint.
                let (z0, z1) = if hand < 0.0 { (2.6f32, 3.5f32) } else { (-4.2, -2.8) };
                let fore = z0 > 0.35;
                for (ka, kb, za, zb) in [(2.7, 5.2, z0, z0 + 0.025), (2.7, 5.2, z1 - 0.025, z1), (2.7, 2.73, z0, z1), (5.17, 5.2, z0, z1)] {
                    s.skin([1, 1], |i, j| {
                        let p = hull_point(ka + (kb - ka) * i as f32, za + (zb - za) * j as f32, fore, hand);
                        [p[0] * 1.004, p[1], p[2]]
                    }, [0.0, 0.0, z0], &LINE);
                }
            }
        }

        // Belly water-drop doors & the scoop probes behind the step.
        s.block([-0.55, -2.07, -0.25], [0.55, -1.94, 0.30], &BELLY_GREY);
        for hand in [-1.0f32, 1.0] {
            s.block([hand * 0.28 - 0.08, -2.14, -0.55], [hand * 0.28 + 0.08, -1.84, -0.10], &METAL);
        }

        // Tall fin and rudder with a hinge line, a yellow band at the top.
        for hand in [-1.0f32, 1.0] {
            let x = hand * 0.24;
            s.face(&[[x, 1.0, -7.8], [x * 0.5, 5.55, -10.5], [x * 0.5, 5.55, -11.5], [x, 1.0, -10.9]], [-hand * 8.0, 2.5, -10.0], &RED);
            s.face(&[[x * 0.7, 1.0, -10.95], [x * 0.5, 5.55, -11.55], [x * 0.5, 5.55, -12.1], [x * 0.7, 1.1, -11.7]], [-hand * 8.0, 2.5, -10.0], &RED);
        }
        s.limb([0.0, 1.0, -7.8], [0.0, 5.55, -10.5], [0.12, 0.05], &RED);
        s.block([-0.14, 5.35, -12.15], [0.14, 5.62, -10.45], &YELLOW);
        // Cruciform tailplane with elevators behind a gap.
        wing_panel(&mut s, [0.18, 2.75, -10.1, -11.5], [5.45, 2.82, -10.4, -11.45], 0.24, &YELLOW, &HULL_WHITE);
        wing_panel(&mut s, [0.18, 2.74, -11.56, -12.1], [5.45, 2.81, -11.5, -12.0], 0.10, &YELLOW, &HULL_WHITE);
        for hand in [-1.0f32, 1.0] {
            let fx = hand * 3.1;
            s.block([fx - 0.04, 2.15, -11.85], [fx + 0.04, 3.38, -10.55], &RED);
        }

        // Window frames round the windscreen and the cabin windows: the glass itself is drawn with the glazing.
        let frame = |s: &mut Solid, k: f32, z0: f32, z1: f32| {
            for hand in [-1.0f32, 1.0] {
                s.limb(hull_point(k, z0, true, hand), hull_point(k, z1, true, hand), [0.03, 0.03], &DARK);
            }
        };
        frame(&mut s, 5.15, 4.3, 5.8);
        frame(&mut s, 6.95, 4.3, 5.55);
        for zz in [4.35f32, 5.05, 5.75] {
            for hand in [-1.0f32, 1.0] {
                s.limb(hull_point(5.15, zz, true, hand), hull_point(6.95, zz.min(5.55), true, hand), [0.03, 0.03], &DARK);
            }
        }
        s
    };
    (
        make(true),
        make(false),
        [
            [1.4, 1.8, 9.6, -0.1, -1.0, 1.0],
            [13.8, 0.3, 1.7, 1.75, 0.1, 0.92],
        ],
    )
}

/// High wing, twin turboprop nacelles, spinning four-blade propellers, and stabilising tip floats.
pub(super) fn scooper_wings() -> Made {
    let make = |near: bool| {
        let mut s = Solid::default();
        // High straight wing (28.6 m span, 3.51 m chord) with red outer tips and endplates.
        wing_panel(&mut s, [0.9, 1.65, 1.85, -1.65], [11.6, 1.88, 1.75, -1.55], 0.56, &YELLOW, &HULL_WHITE);
        wing_panel(&mut s, [11.6, 1.88, 1.75, -1.55], [14.3, 1.94, 1.60, -1.40], 0.36, &RED, &RED);
        for hand in [-1.0f32, 1.0] {
            let x = hand * 14.32;
            s.block([x - 0.04, 1.72, -1.40], [x + 0.04, 2.22, 1.60], &RED);
            s.block(
                [x - 0.08, 1.86, 1.48],
                [x + 0.08, 2.02, 1.68],
                if hand < 0.0 { &LAMP_RED } else { &LAMP_WHITE },
            );
            // Under-wing stabilising floats at +/- 11.8 m on twin streamlined struts.
            let fx = hand * 11.8;
            s.shift = [fx, 0.0, 0.0];
            s.tube(
                &[
                    [-2.1, -0.18, 0.10, 0.12],
                    [-0.8, -0.32, 0.38, 0.36],
                    [0.8, -0.36, 0.42, 0.40],
                    [1.8, -0.24, 0.24, 0.22],
                    [2.3, -0.12, 0.06, 0.07],
                ],
                if near { 7 } else { 5 },
                |_, up| if up > 0.0 { RED } else { HULL_WHITE },
            );
            s.shift = [0.0; 3];
            s.limb([fx - 0.12, -0.05, 0.45], [fx - 0.25 * hand, 1.78, 0.55], [0.06, 0.07], &BELLY_GREY);
            s.limb([fx + 0.12, -0.05, -0.55], [fx + 0.25 * hand, 1.78, -0.45], [0.06, 0.07], &BELLY_GREY);
            s.limb([fx, 0.02, 0.0], [fx - 1.35 * hand, 1.76, 0.0], [0.045, 0.045], &BELLY_GREY);

            // Twin turboprop engine nacelles at +/- 3.85 m, y = 1.55 m.
            let ex = hand * 3.85;
            s.shift = [ex, 0.0, 0.0];
            s.tube(
                &[
                    [-1.75, 1.62, 0.22, 0.22],
                    [-0.55, 1.56, 0.62, 0.68],
                    [1.65, 1.56, 0.58, 0.66],
                    [2.28, 1.55, 0.38, 0.40],
                    [2.56, 1.55, 0.18, 0.18],
                ],
                if near { 8 } else { 5 },
                |along, up| {
                    if along > 0.88 {
                        RED
                    } else if up < -0.35 {
                        DARK
                    } else {
                        YELLOW
                    }
                },
            );
            s.block([-0.34, 0.94, 0.65], [0.34, 1.24, 2.02], &RED);
            s.block([-0.26, 0.98, 1.98], [0.26, 1.18, 2.08], &DARK);
            if near {
                s.block([0.48, 1.38, 0.35], [0.68, 1.54, 1.15], &METAL);
                s.block([-0.68, 1.38, 0.35], [-0.48, 1.54, 1.15], &METAL);
            }
            // Big four-blade propeller (3.97 m diameter -> 1.985 m blade reach).
            let hub = [0.0, 1.55, 2.55];
            s.moves(Joint::Propeller { hub });
            for k in 0..2 {
                let a = k as f32 * core::f32::consts::FRAC_PI_2;
                let (sn, cs) = a.sin_cos();
                let at = |r: f32, w: f32| [hub[0] + cs * r - sn * w, hub[1] + sn * r + cs * w, hub[2]];
                s.sheet(&[at(-1.98, -0.14), at(1.98, -0.14), at(1.98, 0.14), at(-1.98, 0.14)], &DARK);
                s.sheet(&[at(1.72, -0.145), at(1.98, -0.145), at(1.98, 0.145), at(1.72, 0.145)], &BUCKET_BAND);
                s.sheet(&[at(-1.98, -0.145), at(-1.72, -0.145), at(-1.72, 0.145), at(-1.98, 0.145)], &BUCKET_BAND);
            }
            s.moves(Joint::Fixed);
            s.shift = [0.0; 3];
        }
        s
    };
    (make(true), make(false), [NOTHING; 2])
}

/// Amphibious flight-deck glazing and the cabin windows (rendered in the alpha-blended glazing pass), laid on the
/// same skin as the hull, a hair proud of it, inside the frames the hull draws.
pub(super) fn scooper_glass() -> Made {
    let mut s = Solid::default();
    let pane = |s: &mut Solid, k0: f32, k1: f32, z0: f32, z1: f32, hand: f32| {
        s.skin([2, 2], |i, j| {
            let p = hull_point(k0 + (k1 - k0) * i as f32 / 2.0, z0 + (z1 - z0) * j as f32 / 2.0, true, hand);
            let c = hull_point(k0 + (k1 - k0) * i as f32 / 2.0, z0 + (z1 - z0) * j as f32 / 2.0, true, 0.0);
            let out = [p[0] - c[0], p[1] - c[1] + 0.001];
            let len = (out[0] * out[0] + out[1] * out[1]).sqrt().max(1e-3);
            [p[0] + out[0] / len * 0.012, p[1] + out[1] / len * 0.012, p[2]]
        }, [0.0, 0.0, 4.5], &GLASS);
    };
    for hand in [-1.0f32, 1.0] {
        // Side windows of the flight deck and the two panes of the windscreen over the nose.
        pane(&mut s, 5.2, 6.9, 4.38, 5.02, hand);
        pane(&mut s, 5.2, 6.9, 5.08, 5.52, hand);
        pane(&mut s, 6.0, 7.0, 5.6, 5.95, hand);
    }
    // Small round-cornered cabin windows along both sides, behind the wing.
    for hand in [-1.0f32, 1.0] {
        for zz in [-3.2f32, -1.9, -0.6] {
            s.skin([1, 1], |i, j| {
                let p = hull_point(4.75 + 0.5 * i as f32, zz + 0.42 * j as f32, false, hand);
                [p[0] * 1.006, p[1], p[2]]
            }, [0.0, 0.0, zz], &GLASS);
        }
    }
    let far = Solid::default();
    (s, far, [NOTHING; 2])
}

/// Solid cockpit interior of the scooping aeroplane, matching the exterior cabin coordinates.
/// Left pilot eye sits at `[-0.48, 0.78, 4.62]` looking forward over the glareshield and boat bow.
pub(super) fn scooper_cab() -> Made {
    let mut s = Solid::default();
    // Cabin floor, rear bulkhead (water tank wall behind seats), and ribbed side walls.
    s.block([-1.14, -0.46, 3.65], [1.14, -0.36, 5.75], &CAB_WALL.open(0.55));
    s.block([-1.18, -0.40, 3.58], [1.18, 1.32, 3.74], &CAB_WALL.open(0.65));
    for hand in [-1.0f32, 1.0] {
        let (x0, x1) = if hand < 0.0 { (-1.20, -1.04) } else { (1.04, 1.20) };
        s.block([x0, -0.40, 3.68], [x1, 0.38, 5.60], &CAB_WALL.open(0.75));
        // Side console ledge with trim switches & map pocket.
        let (cx0, cx1) = if hand < 0.0 { (-1.06, -0.84) } else { (0.84, 1.06) };
        s.block([cx0, -0.10, 4.25], [cx1, 0.24, 5.38], &PANEL.open(0.75));
        // Structural roof rail above side window.
        let (rx0, rx1) = if hand < 0.0 { (-0.98, -0.82) } else { (0.82, 0.98) };
        s.block([rx0, 1.24, 3.74], [rx1, 1.34, 5.10], &DARK);
    }

    // Overhead roof deck & iconic twin overhead engine/propeller power quadrant!
    s.block([-0.92, 1.26, 3.74], [0.92, 1.35, 5.12], &CAB_WALL.open(0.55));
    s.block([-0.24, 1.06, 4.65], [0.24, 1.28, 5.12], &FASCIA);
    // Twin overhead throttle levers (black knobs) and prop pitch levers (blue knobs).
    for (x, knob) in [(-0.10f32, &DARK), (-0.03, &DARK), (0.04, &WATER_BLUE), (0.11, &WATER_BLUE)] {
        s.limb([x, 1.12, 4.92], [x, 0.94, 4.86], [0.010, 0.010], &METAL);
        s.block([x - 0.022, 0.91, 4.83], [x + 0.022, 0.96, 4.89], knob);
    }
    // Overhead scoop-probe / water-system switch row.
    for k in 0..5 {
        let x = -0.16 + k as f32 * 0.08;
        s.limb([x, 1.10, 4.72], [x, 1.05, 4.70], [0.006, 0.006], &METAL);
    }

    // Center pedestal between seats (flaps, rudder trim wheel, water drop master).
    s.block([-0.18, -0.36, 4.35], [0.18, 0.04, 5.22], &PANEL.open(0.7));
    s.limb([0.0, 0.04, 4.88], [0.0, 0.14, 4.82], [0.014, 0.014], &METAL);
    s.block([-0.04, 0.13, 4.78], [0.04, 0.17, 4.86], &RED);

    // Dual control columns, curved pilot yokes, rudder pedals, and bolstered seats.
    for hand in [-1.0f32, 1.0] {
        let sx = hand * 0.48;
        s.limb([sx, -0.36, 5.08], [sx, 0.10, 4.96], [0.024, 0.024], &DARK);
        s.block([sx - 0.18, 0.06, 4.93], [sx + 0.18, 0.11, 4.98], &DARK);
        s.limb([sx - 0.18, 0.08, 4.95], [sx - 0.19, 0.24, 4.94], [0.020, 0.018], &DARK);
        s.limb([sx + 0.18, 0.08, 4.95], [sx + 0.19, 0.24, 4.94], [0.020, 0.018], &DARK);
        s.block([sx - 0.20, 0.23, 4.92], [sx - 0.17, 0.26, 4.96], &RED);
        for side_p in [-0.14f32, 0.14] {
            s.block([sx + side_p - 0.05, -0.30, 5.34], [sx + side_p + 0.05, -0.14, 5.38], &METAL);
        }
        s.block([sx - 0.26, -0.36, 4.18], [sx + 0.26, -0.04, 4.72], &SEAT_CLOTH);
        s.block([sx - 0.25, -0.04, 4.08], [sx + 0.25, 0.68, 4.24], &SEAT_CLOTH);
        s.block([sx - 0.15, 0.68, 4.10], [sx + 0.15, 0.86, 4.23], &SEAT_CLOTH);
        s.block([sx - 0.29, 0.06, 4.24], [sx - 0.24, 0.12, 4.64], &DARK);
        s.block([sx + 0.24, 0.06, 4.24], [sx + 0.29, 0.12, 4.64], &DARK);
        s.limb([sx - 0.10, 0.66, 4.25], [sx - 0.15, 0.02, 4.30], [0.018, 0.018], &HARNESS);
        s.limb([sx + 0.10, 0.66, 4.25], [sx + 0.15, 0.02, 4.30], [0.018, 0.018], &HARNESS);
    }

    let far = Solid::default();
    (s, far, [NOTHING; 2])
}

/// Glareshield, recessed flight dials, engine torque/RPM gauges, water tank bar, and standby compass.
pub(super) fn scooper_panel() -> Made {
    let mut s = Solid::default();
    // Glareshield spanning cleanly to the nose sill (z = 5.90) with zero gap below the windscreen.
    s.block([-1.06, 0.44, 5.36], [1.06, 0.50, 5.90], &FASCIA);
    s.block([-1.02, 0.45, 5.30], [1.02, 0.495, 5.38], &BEZEL);
    // Main instrument panel directly beneath the glareshield (clearly visible from eye [-0.48, 0.68, 4.54]).
    s.block([-1.04, -0.06, 5.42], [1.04, 0.45, 5.54], &PANEL.open(0.92));

    let mut dial = |x: f32, y: f32, r: f32, highlight: &Ink| {
        s.block([x - r - 0.010, y - r - 0.010, 5.402], [x + r + 0.010, y + r + 0.010, 5.425], &BEZEL);
        let back = [x, y, 6.0];
        s.face(&[[x - r, y - r, 5.398], [x + r, y - r, 5.398], [x + r, y + r, 5.398], [x - r, y + r, 5.398]], back, &DIAL);
        // Illuminated scale arc & pointer needle facing the pilot (-Z).
        s.face(
            &[
                [x - r * 0.65, y + r * 0.56, 5.393],
                [x + r * 0.65, y + r * 0.56, 5.393],
                [x + r * 0.65, y + r * 0.72, 5.393],
                [x - r * 0.65, y + r * 0.72, 5.393],
            ],
            back,
            &LAMP_WHITE,
        );
        s.face(
            &[
                [x - r * 0.14, y - r * 0.11, 5.390],
                [x + r * 0.76, y - r * 0.11, 5.390],
                [x + r * 0.76, y + r * 0.11, 5.390],
                [x - r * 0.14, y + r * 0.11, 5.390],
            ],
            back,
            highlight,
        );
    };
    // Six-pack primary flight instruments (pilot & copilot): airspeed, attitude, altimeter; turn, heading, VSI.
    for (x, y, hi) in [
        (-0.72, 0.34, &LAMP_WHITE),
        (-0.50, 0.34, &WATER_BLUE),
        (-0.28, 0.34, &LAMP_WHITE),
        (-0.72, 0.15, &LAMP_WHITE),
        (-0.50, 0.15, &BUCKET_BAND),
        (-0.28, 0.15, &LAMP_WHITE),
        (0.28, 0.34, &LAMP_WHITE),
        (0.50, 0.34, &WATER_BLUE),
        (0.72, 0.34, &LAMP_WHITE),
        (0.28, 0.15, &LAMP_WHITE),
        (0.50, 0.15, &BUCKET_BAND),
        (0.72, 0.15, &LAMP_WHITE),
    ] {
        dial(x, y, 0.068, hi);
    }
    // Center engine torque & prop RPM pair (left & right turboprops).
    for (x, y) in [(-0.08, 0.35), (0.08, 0.35), (-0.08, 0.21), (0.08, 0.21)] {
        dial(x, y, 0.048, &BUCKET_BAND);
    }
    // Illuminated 6,000 L water-tank quantity gauge & drop-arm lamp at center bottom.
    s.block([-0.14, 0.03, 5.398], [0.14, 0.13, 5.425], &BEZEL);
    s.block([-0.11, 0.055, 5.390], [0.11, 0.105, 5.400], &WATER_BLUE);
    s.block([-0.14, 0.45, 5.30], [-0.06, 0.48, 5.34], &LAMP_RED);
    s.block([0.06, 0.45, 5.30], [0.14, 0.48, 5.34], &LAMP_WHITE);
    s.block([-0.22, 0.36, 5.05], [-0.14, 0.39, 5.08], &LAMP_RED);
    s.block([0.14, 0.36, 5.05], [0.22, 0.39, 5.08], &BUCKET_BAND);
    s.block([-0.055, 0.88, 5.22], [0.055, 0.98, 5.34], &DARK);
    s.block([-0.038, 0.90, 5.21], [0.038, 0.96, 5.23], &DIAL);

    let far = Solid::default();
    (s, far, [NOTHING; 2])
}
