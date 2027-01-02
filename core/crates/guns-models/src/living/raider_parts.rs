//! Shared industrial materials, geometry primitives, and loose debris parts for the red arctic machines.
//! Everything is built procedurally in metres (+X right, +Y up, +Z forward) with deterministic math.

use super::shape::{Ink, Joint, Solid, Stuff, cross, ink, sub, unit};

pub type P = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Near,
    Mid,
    Far,
}

// ---- Factory winter-worn palette (baked colours so callers may pass tint = [1.0; 3]) ----

/// Worn fire-engine red after ten arctic winters: dark crimson in shade, rich deep red in sun.
pub const RED: Ink = ink([0.23, 0.012, 0.009], Stuff::Paint);
/// Sun-faded weathered upper red for top decks and hoods so outlines read from 40 m above.
pub const RED_TOP: Ink = ink([0.32, 0.022, 0.014], Stuff::Paint);
/// Deep shaded oxide red for lower skirts, inner walls and recesses.
pub const RED_DARK: Ink = ink([0.125, 0.008, 0.006], Stuff::Dull);
/// Heavy structural grey steel for beams, turrets, joints and bulkheads.
pub const STEEL: Ink = ink([0.115, 0.122, 0.132], Stuff::Paint);
/// Brushed machined steel for bearing rings, gears and collars.
pub const BRUSHED: Ink = ink([0.22, 0.23, 0.25], Stuff::Brushed);
/// Bright hydraulic chrome for working piston rods.
pub const CHROME: Ink = ink([0.58, 0.61, 0.65], Stuff::Brushed);
/// Dark cast iron / gunmetal for barrels, underframes and inner engine bays.
pub const IRON: Ink = ink([0.036, 0.038, 0.042], Stuff::Dull);
/// Matte black rubber for hoses, bellows, track pads and bumper fenders.
pub const RUBBER: Ink = ink([0.014, 0.015, 0.016], Stuff::Dull);
/// Scorched soot/char for hit interiors and wrecks.
pub const CHAR: Ink = ink([0.016, 0.015, 0.014], Stuff::Dull);
/// Pale off-white weathered industrial stencil paint for numbers and hazard bars.
pub const STENCIL: Ink = ink([0.66, 0.63, 0.54], Stuff::Paint);
/// Wet/dried arctic mud on lower feet, claws, tracks and augers.
pub const MUD: Ink = ink([0.058, 0.044, 0.030], Stuff::Dull);
/// Packed winter snow resting on upward ledges and fenders.
pub const SNOW: Ink = ink([0.74, 0.80, 0.88], Stuff::Dull);
/// Hard rime ice along exposed lower edges and collars.
pub const ICE: Ink = ink([0.52, 0.70, 0.86], Stuff::Paint);
/// Dark armoured glazing for crane wheelhouse windows.
pub const GLASS: Ink = ink([0.014, 0.020, 0.026], Stuff::Glass);
/// Narrow pale red face-light outer glow.
pub const EYE_RED: Ink = ink([1.0, 0.16, 0.11], Stuff::Tube);
/// Bright pale-red hot core of the face-light slit.
pub const EYE_CORE: Ink = ink([1.0, 0.52, 0.40], Stuff::Tube);
/// Crane glowing knee joint — deep vivid furnace orange-red outer glow (unmistakable at 300 m).
pub const KNEE_GLOW: Ink = ink([1.0, 0.14, 0.025], Stuff::Tube);
/// Crane glowing knee joint — hot glowing ember core band.
pub const KNEE_CORE: Ink = ink([1.0, 0.46, 0.12], Stuff::Tube);
/// Crane damaged knee joint — dimmer crimson-amber flicker.
pub const KNEE_HIT: Ink = ink([0.46, 0.045, 0.012], Stuff::Tube);
/// Warm industrial work floodlight on the crane boom.
pub const WORK_LAMP: Ink = ink([1.0, 0.84, 0.56], Stuff::Tube);

#[inline]
pub fn sc(angle: f32) -> (f32, f32) {
    let (s, c) = guns_core::math::sin_cos(f64::from(angle));
    (s as f32, c as f32)
}

#[inline]
pub fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
pub fn scale(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}

#[inline]
pub fn lerp3(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Orthonormal basis `(u, v)` perpendicular to `axis`.
pub fn basis(axis: P) -> (P, P) {
    let d = unit(axis);
    let hint = if d[1].abs() < 0.85 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = unit(cross(d, hint));
    let v = cross(d, u);
    (u, v)
}

/// Six-sided closed box (unlike `Solid::block`, includes the underside for elevated decks & overhangs).
pub fn box_all(s: &mut Solid, low: P, high: P, ink: &Ink) {
    let mid: P = core::array::from_fn(|k| (low[k] + high[k]) * 0.5);
    let c = |i: usize| -> P { core::array::from_fn(|k| if (i >> k) & 1 == 0 { low[k] } else { high[k] }) };
    for f in [
        [1, 3, 7, 5],
        [0, 2, 6, 4],
        [2, 3, 7, 6],
        [0, 1, 5, 4],
        [4, 5, 7, 6],
        [0, 1, 3, 2],
    ] {
        s.face(&f.map(c), mid, ink);
    }
}

/// Closed box with distinct top, side, and underside inks for crisp aerial & ground readability.
pub fn layered_box(s: &mut Solid, low: P, high: P, top: &Ink, side: &Ink, bottom: &Ink) {
    let mid: P = core::array::from_fn(|k| (low[k] + high[k]) * 0.5);
    let c = |i: usize| -> P { core::array::from_fn(|k| if (i >> k) & 1 == 0 { low[k] } else { high[k] }) };
    for f in [[1, 3, 7, 5], [0, 2, 6, 4], [4, 5, 7, 6], [0, 1, 3, 2]] {
        s.face(&f.map(c), mid, side);
    }
    s.face(&[2, 3, 7, 6].map(c), mid, top);
    s.face(&[0, 1, 5, 4].map(c), mid, bottom);
}

/// Chamfered armour hull block extruded along Z: octagonal cross-section in XY with bevelled corners.
/// Catches specular sunlight along the 45-degree bevels so heavy housings never look like raw cubes.
pub fn chamfer_z(s: &mut Solid, lo: P, hi: P, bevel: f32, top: &Ink, side: &Ink, bottom: &Ink) {
    let bx = bevel.min((hi[0] - lo[0]) * 0.42);
    let by = bevel.min((hi[1] - lo[1]) * 0.42);
    let mid = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5, (lo[2] + hi[2]) * 0.5];
    let ring = |z: f32| -> [P; 8] {
        [
            [lo[0] + bx, lo[1], z],
            [hi[0] - bx, lo[1], z],
            [hi[0], lo[1] + by, z],
            [hi[0], hi[1] - by, z],
            [hi[0] - bx, hi[1], z],
            [lo[0] + bx, hi[1], z],
            [lo[0], hi[1] - by, z],
            [lo[0], lo[1] + by, z],
        ]
    };
    let a = ring(lo[2]);
    let b = ring(hi[2]);
    for i in 0..8 {
        let j = (i + 1) % 8;
        let face_ink = match i {
            0 => bottom,
            4 => top,
            3 | 5 => top,
            _ => side,
        };
        s.face(&[a[i], a[j], b[j], b[i]], mid, face_ink);
    }
    s.face(&a, mid, side);
    s.face(&b, mid, side);
}

/// Tapered prism connecting two rectangles in XY at `z0` and `z1`: ideal for sloped glacis, hoods and pods.
#[allow(clippy::too_many_arguments)]
pub fn taper_z(
    s: &mut Solid,
    z0: f32, y0_lo: f32, y0_hi: f32, x0_lo: f32, x0_hi: f32,
    z1: f32, y1_lo: f32, y1_hi: f32, x1_lo: f32, x1_hi: f32,
    top: &Ink, side: &Ink, bottom: &Ink,
) {
    let a = [
        [x0_lo, y0_lo, z0],
        [x0_hi, y0_lo, z0],
        [x0_hi, y0_hi, z0],
        [x0_lo, y0_hi, z0],
    ];
    let b = [
        [x1_lo, y1_lo, z1],
        [x1_hi, y1_lo, z1],
        [x1_hi, y1_hi, z1],
        [x1_lo, y1_hi, z1],
    ];
    let mid = [
        0.25 * (x0_lo + x0_hi + x1_lo + x1_hi),
        0.25 * (y0_lo + y0_hi + y1_lo + y1_hi),
        0.5 * (z0 + z1),
    ];
    s.face(&[a[0], a[1], b[1], b[0]], mid, bottom);
    s.face(&[a[1], a[2], b[2], b[1]], mid, side);
    s.face(&[a[2], a[3], b[3], b[2]], mid, top);
    s.face(&[a[3], a[0], b[0], b[3]], mid, side);
    s.face(&a, mid, side);
    s.face(&b, mid, side);
}

/// Oriented tapered cylinder / drum between `a` and `b`, radii `r0` and `r1`, with `sides` facets.
#[allow(clippy::too_many_arguments)]
pub fn cyl(s: &mut Solid, a: P, b: P, r0: f32, r1: f32, sides: u32, paint: &Ink, caps: bool) {
    let (u, v) = basis(sub(b, a));
    let mid = lerp3(a, b, 0.5);
    let pt = |end: P, r: f32, k: u32| -> P {
        let (sn, cs) = sc(k as f32 / sides as f32 * core::f32::consts::TAU);
        [
            end[0] + (u[0] * cs + v[0] * sn) * r,
            end[1] + (u[1] * cs + v[1] * sn) * r,
            end[2] + (u[2] * cs + v[2] * sn) * r,
        ]
    };
    for k in 0..sides {
        let p0 = pt(a, r0, k);
        let p1 = pt(a, r0, (k + 1) % sides);
        let q1 = pt(b, r1, (k + 1) % sides);
        let q0 = pt(b, r1, k);
        s.face(&[p0, p1, q1, q0], mid, paint);
    }
    if caps && sides >= 3 {
        let ra: Vec<P> = (0..sides).map(|k| pt(a, r0, k)).collect();
        let rb: Vec<P> = (0..sides).map(|k| pt(b, r1, k)).collect();
        s.face(&ra, mid, paint);
        s.face(&rb, mid, paint);
    }
}

/// Oriented rectangular steel beam from `a` to `b` with half-widths `(hw_u, hw_v)`.
pub fn beam(s: &mut Solid, a: P, b: P, hw_u: f32, hw_v: f32, paint: &Ink) {
    let (u, v) = basis(sub(b, a));
    let mid = lerp3(a, b, 0.5);
    let ring = |end: P| -> [P; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(su, sv)| {
            [
                end[0] + u[0] * (su * hw_u) + v[0] * (sv * hw_v),
                end[1] + u[1] * (su * hw_u) + v[1] * (sv * hw_v),
                end[2] + u[2] * (su * hw_u) + v[2] * (sv * hw_v),
            ]
        })
    };
    let ra = ring(a);
    let rb = ring(b);
    for k in 0..4 {
        let j = (k + 1) % 4;
        s.face(&[ra[k], ra[j], rb[j], rb[k]], mid, paint);
    }
    s.face(&ra, mid, paint);
    s.face(&rb, mid, paint);
}

/// Industrial hydraulic piston actuator: dark barrel, bolted seal collar, gleaming chrome piston rod.
pub fn hydraulic(s: &mut Solid, a: P, b: P, barrel_r: f32, rod_r: f32, lod: Lod) {
    let sides = match lod {
        Lod::Near => 8,
        Lod::Mid => 5,
        Lod::Far => return,
    };
    let split = lerp3(a, b, 0.56);
    let collar_hi = lerp3(a, b, 0.62);
    cyl(s, a, split, barrel_r, barrel_r, sides, &IRON, true);
    if lod == Lod::Near {
        cyl(s, split, collar_hi, barrel_r * 1.18, barrel_r * 1.18, sides, &STEEL, true);
    }
    cyl(s, split, b, rod_r, rod_r, sides.min(6), &CHROME, true);
}

/// Sagging black rubber hydraulic hose or power cable along a quadratic Bezier `a -> ctrl -> b`.
pub fn hose(s: &mut Solid, a: P, ctrl: P, b: P, radius: f32, segs: u32, sides: u32) {
    let eval = |t: f32| -> P {
        let u = 1.0 - t;
        [
            u * u * a[0] + 2.0 * u * t * ctrl[0] + t * t * b[0],
            u * u * a[1] + 2.0 * u * t * ctrl[1] + t * t * b[1],
            u * u * a[2] + 2.0 * u * t * ctrl[2] + t * t * b[2],
        ]
    };
    for i in 0..segs {
        let p0 = eval(i as f32 / segs as f32);
        let p1 = eval((i + 1) as f32 / segs as f32);
        cyl(s, p0, p1, radius, radius, sides, &RUBBER, false);
    }
}

/// Recessed industrial cooling louvre bank flush on an X-facing wall (`side = ±1.0`).
pub fn louvre_x(s: &mut Solid, x: f32, y: [f32; 2], z: [f32; 2], side: f32, slats: u32, lod: Lod) {
    let [y_lo, y_hi] = y;
    let [z_lo, z_hi] = z;
    let inset = 0.03 * side;
    let out = 0.055 * side;
    let (xa, xb) = if side > 0.0 { (x - 0.01, x + inset) } else { (x + inset, x + 0.01) };
    box_all(s, [xa, y_lo, z_lo], [xb, y_hi, z_hi], &IRON);
    if lod == Lod::Far {
        return;
    }
    let count = if lod == Lod::Near { slats } else { (slats / 2).max(2) };
    let (fx0, fx1) = if side > 0.0 { (x, x + out) } else { (x + out, x) };
    // Steel frame border
    box_all(s, [fx0, y_lo - 0.03, z_lo - 0.03], [fx1, y_lo + 0.02, z_hi + 0.03], &STEEL);
    box_all(s, [fx0, y_hi - 0.02, z_lo - 0.03], [fx1, y_hi + 0.03, z_hi + 0.03], &STEEL);
    for i in 0..count {
        let t = (i as f32 + 0.5) / count as f32;
        let y = y_lo + (y_hi - y_lo) * t;
        box_all(s, [fx0, y - 0.018, z_lo + 0.02], [fx1, y + 0.018, z_hi - 0.02], &STEEL);
    }
}

/// Crisp 7-segment pale industrial factory stencil digit (`0..=9`), placed on any plane defined by `right`, `up`, `normal`.
pub fn stencil_digit(s: &mut Solid, digit: u8, origin: P, right: P, up: P, normal: P, h: f32) {
    // Segments: 0=top, 1=top-left, 2=top-right, 3=mid, 4=bot-left, 5=bot-right, 6=bot
    const MASK: [u8; 10] = [
        0b111_0111, // 0
        0b010_0100, // 1
        0b101_1101, // 2
        0b110_1101, // 3
        0b010_1110, // 4
        0b110_1011, // 5
        0b111_1011, // 6
        0b010_0101, // 7
        0b111_1111, // 8
        0b110_1111, // 9
    ];
    let bits = MASK[(digit % 10) as usize];
    let w = h * 0.56;
    let th = h * 0.14;
    let mut bar = |u0: f32, v0: f32, u1: f32, v1: f32| {
        let pt = |u: f32, v: f32| -> P {
            [
                origin[0] + right[0] * u + up[0] * v + normal[0] * 0.012,
                origin[1] + right[1] * u + up[1] * v + normal[1] * 0.012,
                origin[2] + right[2] * u + up[2] * v + normal[2] * 0.012,
            ]
        };
        let inside = sub(origin, scale(normal, 0.5));
        s.face(&[pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1)], inside, &STENCIL);
    };
    if bits & 1 != 0 { bar(0.0, h - th, w, h); }
    if bits & 2 != 0 { bar(0.0, h * 0.5, th, h); }
    if bits & 4 != 0 { bar(w - th, h * 0.5, w, h); }
    if bits & 8 != 0 { bar(0.0, h * 0.5 - th * 0.5, w, h * 0.5 + th * 0.5); }
    if bits & 16 != 0 { bar(0.0, 0.0, th, h * 0.5); }
    if bits & 32 != 0 { bar(w - th, 0.0, w, h * 0.5); }
    if bits & 64 != 0 { bar(0.0, 0.0, w, th); }
}

/// Faceted glowing industrial lantern sphere/octahedron centred at `c` with radius `r` (360° visibility).
pub fn lantern_orb(s: &mut Solid, c: P, r: f32, sides: u32, paint: &Ink) {
    let rings: [(f32, f32); 5] = [(-1.0, 0.15), (-0.58, 0.82), (0.0, 1.0), (0.58, 0.82), (1.0, 0.15)];
    let pt = |ri: usize, k: u32| -> P {
        let (dy, rr) = rings[ri];
        let (sn, cs) = sc(k as f32 / sides as f32 * core::f32::consts::TAU);
        [c[0] + cs * r * rr, c[1] + dy * r, c[2] + sn * r * rr]
    };
    for ri in 0..rings.len() - 1 {
        for k in 0..sides {
            let k1 = (k + 1) % sides;
            s.face(&[pt(ri, k), pt(ri, k1), pt(ri + 1, k1), pt(ri + 1, k)], c, paint);
        }
    }
}

/// Two-digit industrial stencil number (e.g. `04`, `12`, `07`), centred horizontally on `centre`.
pub fn stencil_pair(s: &mut Solid, pair: [u8; 2], centre: P, right: P, up: P, normal: P, h: f32) {
    let [a, b] = pair;
    let w = h * 0.56;
    let gap = h * 0.16;
    let half_total = w + gap * 0.5;
    let o0 = add(sub(centre, scale(right, half_total)), scale(up, -h * 0.5));
    let o1 = add(o0, scale(right, w + gap));
    stencil_digit(s, a, o0, right, up, normal, h);
    stencil_digit(s, b, o1, right, up, normal, h);
}

/// Recessed dark visor housing with a narrow pale-red glowing slit (reads from 800 m and at dusk).
pub fn eye_visor(s: &mut Solid, centre: P, width: f32, height: f32, depth: f32, lod: Lod) {
    let hw = width * 0.5;
    let hh = height * 0.5;
    let [cx, cy, cz] = centre;
    // Dark recessed surround
    box_all(s, [cx - hw - 0.07, cy - hh - 0.06, cz - depth], [cx + hw + 0.07, cy + hh + 0.06, cz], &IRON);
    // Glowing outer narrow pale red bar protruding slightly so it never z-fights
    box_all(s, [cx - hw, cy - hh, cz - 0.02], [cx + hw, cy + hh, cz + 0.035], &EYE_RED);
    if lod != Lod::Far {
        // Hotter pale core centre strip
        box_all(s, [cx - hw * 0.86, cy - hh * 0.42, cz + 0.025], [cx + hw * 0.86, cy + hh * 0.42, cz + 0.052], &EYE_CORE);
        // Armoured eyebrow hood overhanging the slit
        box_all(s, [cx - hw - 0.10, cy + hh + 0.04, cz - depth], [cx + hw + 0.10, cy + hh + 0.14, cz + 0.12], &RED_DARK);
    }
}

/// Heavy industrial autocannon pod extending along `+Z` from `origin` (breech behind, barrel forward).
pub fn gun_pod(s: &mut Solid, origin: P, barrel_len: f32, bore_r: f32, lod: Lod) {
    let [x, y, z] = origin;
    let sides = match lod {
        Lod::Near => 8,
        Lod::Mid => 6,
        Lod::Far => 4,
    };
    // Armoured receiver housing
    chamfer_z(s, [x - 0.24, y - 0.22, z - 0.55], [x + 0.24, y + 0.24, z + 0.45], 0.06, &RED_TOP, &RED, &RED_DARK);
    // Heavy steel barrel shroud / cooling jacket
    cyl(s, [x, y, z + 0.40], [x, y, z + 0.40 + barrel_len * 0.45], bore_r * 1.65, bore_r * 1.45, sides, &STEEL, true);
    // Main gun barrel
    cyl(s, [x, y, z + 0.40], [x, y, z + 0.40 + barrel_len], bore_r, bore_r * 0.90, sides, &IRON, true);
    // Flared muzzle brake
    let tip = z + 0.40 + barrel_len;
    cyl(s, [x, y, tip - 0.18], [x, y, tip + 0.08], bore_r * 1.55, bore_r * 1.45, sides, &STEEL, true);
    if lod == Lod::Near {
        // Side ammunition box & feed chute
        box_all(s, [x - 0.30, y - 0.34, z - 0.32], [x + 0.30, y - 0.14, z + 0.16], &STEEL);
        // Cooling rings along the jacket
        for k in 0..3 {
            let rz = z + 0.56 + k as f32 * (barrel_len * 0.13);
            cyl(s, [x, y, rz], [x, y, rz + 0.06], bore_r * 1.92, bore_r * 1.92, 6, &IRON, true);
        }
        // Recoil buffer rod beneath barrel
        cyl(s, [x, y - bore_r * 1.8, z + 0.32], [x, y - bore_r * 1.8, z + 0.40 + barrel_len * 0.38], bore_r * 0.55, bore_r * 0.55, 5, &CHROME, true);
    }
}

/// Row of small steel hex rivets along a seam (near LOD only).
pub fn rivet_row(s: &mut Solid, a: P, b: P, normal: P, count: u32, size: f32) {
    let n = unit(normal);
    for i in 0..count {
        let t = if count <= 1 { 0.5 } else { i as f32 / (count - 1) as f32 };
        let c = add(lerp3(a, b, t), scale(n, size * 0.4));
        box_all(s, [c[0] - size, c[1] - size, c[2] - size], [c[0] + size, c[1] + size, c[2] + size], &BRUSHED);
    }
}

/// Four-chord industrial lattice girder from `a` to `b` (for masts, towers and crane booms).
#[allow(clippy::too_many_arguments)]
pub fn lattice_girder(
    s: &mut Solid,
    a: P,
    b: P,
    half_w0: f32,
    half_w1: f32,
    bays: u32,
    lod: Lod,
    chord_ink: &Ink,
    brace_ink: &Ink,
) {
    let (u, v) = basis(sub(b, a));
    let corner = |end: P, hw: f32, su: f32, sv: f32| -> P {
        [
            end[0] + (u[0] * su + v[0] * sv) * hw,
            end[1] + (u[1] * su + v[1] * sv) * hw,
            end[2] + (u[2] * su + v[2] * sv) * hw,
        ]
    };
    let signs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let chord_r = (half_w0.max(half_w1) * 0.14).clamp(0.05, 0.24);
    for &(su, sv) in &signs {
        let p0 = corner(a, half_w0, su, sv);
        let p1 = corner(b, half_w1, su, sv);
        beam(s, p0, p1, chord_r, chord_r, chord_ink);
    }
    let brace_bays = match lod {
        Lod::Near => bays,
        Lod::Mid => (bays / 2).max(2),
        Lod::Far => 1,
    };
    let brace_r = chord_r * 0.56;
    for bay in 0..brace_bays {
        let t0 = bay as f32 / brace_bays as f32;
        let t1 = (bay + 1) as f32 / brace_bays as f32;
        let c0 = lerp3(a, b, t0);
        let c1 = lerp3(a, b, t1);
        let w0 = half_w0 + (half_w1 - half_w0) * t0;
        let w1 = half_w0 + (half_w1 - half_w0) * t1;
        for k in 0..4 {
            let (su0, sv0) = signs[k];
            let (su1, sv1) = signs[(k + 1) % 4];
            let q00 = corner(c0, w0, su0, sv0);
            let q01 = corner(c0, w0, su1, sv1);
            let q10 = corner(c1, w1, su0, sv0);
            let q11 = corner(c1, w1, su1, sv1);
            if lod != Lod::Far {
                beam(s, q00, q01, brace_r, brace_r, brace_ink);
            }
            if (bay + k as u32).is_multiple_of(2) {
                beam(s, q00, q11, brace_r, brace_r, brace_ink);
            } else {
                beam(s, q01, q10, brace_r, brace_r, brace_ink);
            }
        }
    }
}

/// Circular ducted rotor shroud ring centred at `centre` in the XZ plane (outer/inner radii, height `h`).
#[allow(clippy::too_many_arguments)]
pub fn duct_ring(s: &mut Solid, centre: P, r_out: f32, r_in: f32, h: f32, sides: u32, outer_ink: &Ink, top_ink: &Ink, inner_ink: &Ink) {
    let [cx, cy, cz] = centre;
    let y0 = cy - h * 0.5;
    let y1 = cy + h * 0.5;
    let pt = |k: u32, r: f32, y: f32| -> P {
        let (sn, cs) = sc(k as f32 / sides as f32 * core::f32::consts::TAU);
        [cx + cs * r, y, cz + sn * r]
    };
    for k in 0..sides {
        let k1 = (k + 1) % sides;
        let o00 = pt(k, r_out, y0);
        let o10 = pt(k1, r_out, y0);
        let o11 = pt(k1, r_out, y1);
        let o01 = pt(k, r_out, y1);
        let i00 = pt(k, r_in, y0);
        let i10 = pt(k1, r_in, y0);
        let i11 = pt(k1, r_in, y1);
        let i01 = pt(k, r_in, y1);
        let seg_mid = [
            0.25 * (o00[0] + o10[0] + i00[0] + i10[0]),
            cy,
            0.25 * (o00[2] + o10[2] + i00[2] + i10[2]),
        ];
        // Outer shroud wall
        s.face(&[o00, o10, o11, o01], seg_mid, outer_ink);
        // Inner duct wall
        s.face(&[i00, i01, i11, i10], seg_mid, inner_ink);
        // Top intake lip
        s.face(&[o01, o11, i11, i01], seg_mid, top_ink);
        // Bottom exhaust lip
        s.face(&[o00, i00, i10, o10], seg_mid, inner_ink);
    }
}

/// Set the raider joint tag `(machine 0..4, part 0..255, pivot)` on a `Solid`.
#[inline]
pub fn part(s: &mut Solid, machine: u8, id: u8, pivot: P) {
    s.moves(Joint::Raider { machine, part: id, pivot });
}

// ============================================================================
// LOOSE FLYING PARTS (5 debris pieces: foot, plate, barrel, rotor ring, lit head)
// ============================================================================

/// Loose torn-off arctic walker ice foot with splayed claws, mud sole, and snapped ankle clevis.
pub fn part_foot(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let mid = lod == Lod::Mid;
    if lod == Lod::Far {
        layered_box(&mut s, [-0.55, 0.0, -0.82], [0.55, 0.48, 0.96], &RED, &STEEL, &MUD);
        return s;
    }
    chamfer_z(&mut s, [-0.44, 0.10, -0.38], [0.44, 0.48, 0.42], 0.08, &RED_TOP, &RED, &MUD);
    box_all(&mut s, [-0.48, 0.0, -0.44], [0.48, 0.13, 0.48], &MUD);
    cyl(&mut s, [-0.28, 0.52, 0.0], [0.28, 0.52, 0.0], 0.24, 0.24, if mid { 6 } else { 10 }, &STEEL, true);
    // Snapped shin stub & dangling hydraulic hose
    beam(&mut s, [0.0, 0.50, 0.0], [-0.08, 1.02, -0.28], 0.16, 0.18, &CHAR);
    for claw_s in [-1.0_f32, 1.0] {
        let root = [claw_s * 0.26, 0.22, 0.38];
        let tip = [claw_s * 0.54, 0.06, 1.06];
        beam(&mut s, root, tip, 0.14, 0.09, &STEEL);
    }
    beam(&mut s, [0.0, 0.24, -0.34], [0.0, 0.10, -0.88], 0.18, 0.11, &IRON);
    if !mid {
        box_all(&mut s, [-0.34, 0.46, -0.22], [0.34, 0.53, 0.28], &SNOW);
        hose(&mut s, [-0.18, 0.62, -0.15], [-0.36, 0.85, -0.48], [-0.22, 0.48, -0.70], 0.04, 4, 4);
    }
    s
}

/// Loose bent worn-red armoured hull plate with pale stencil stripe, rivets, and scorched backing.
pub fn part_plate(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        layered_box(&mut s, [-0.85, 0.0, -0.62], [0.85, 0.22, 0.62], &RED_TOP, &RED, &CHAR);
        return s;
    }
    // Slightly bent two-panel red armour sheet resting on y = 0.0
    layered_box(&mut s, [-0.90, 0.0, -0.64], [0.15, 0.14, 0.64], &RED_TOP, &RED, &CHAR);
    taper_z(
        &mut s,
        -0.62, 0.04, 0.20, 0.12, 0.96,
        0.62, 0.08, 0.26, 0.12, 0.92,
        &RED_TOP, &RED, &CHAR,
    );
    // Bold pale industrial stencil stripe & scorched edge frame
    box_all(&mut s, [-0.78, 0.13, -0.14], [0.76, 0.16, 0.14], &STENCIL);
    box_all(&mut s, [-0.92, 0.0, -0.66], [-0.78, 0.16, 0.66], &CHAR);
    if lod == Lod::Near {
        box_all(&mut s, [-0.60, 0.14, 0.30], [0.10, 0.19, 0.58], &SNOW);
        rivet_row(&mut s, [-0.72, 0.15, -0.52], [0.05, 0.15, -0.52], [0.0, 1.0, 0.0], 5, 0.025);
        rivet_row(&mut s, [-0.72, 0.15, 0.52], [0.05, 0.15, 0.52], [0.0, 1.0, 0.0], 5, 0.025);
    }
    s
}

/// Loose torn-off autocannon barrel with steel cooling jacket, recoil buffer rod, and slotted muzzle brake.
pub fn part_barrel(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        box_all(&mut s, [-0.22, 0.0, -1.25], [0.22, 0.36, 1.35], &IRON);
        return s;
    }
    let sides = if lod == Lod::Near { 10 } else { 6 };
    // Torn breech block resting on y = 0.0
    layered_box(&mut s, [-0.22, 0.0, -1.35], [0.22, 0.38, -0.58], &RED_DARK, &CHAR, &IRON);
    // Steel cooling jacket
    cyl(&mut s, [0.0, 0.20, -0.62], [0.0, 0.20, 0.48], 0.16, 0.14, sides, &STEEL, true);
    // Main heavy gun barrel
    cyl(&mut s, [0.0, 0.20, -0.60], [0.0, 0.20, 1.48], 0.095, 0.088, sides, &IRON, true);
    // Flared muzzle brake
    cyl(&mut s, [0.0, 0.20, 1.34], [0.0, 0.20, 1.62], 0.15, 0.14, sides, &STEEL, true);
    if lod == Lod::Near {
        cyl(&mut s, [0.0, 0.07, -0.60], [0.0, 0.07, 0.35], 0.048, 0.048, 6, &CHROME, true);
        for k in 0..3 {
            let rz = -0.35 + k as f32 * 0.26;
            cyl(&mut s, [0.0, 0.20, rz], [0.0, 0.20, rz + 0.06], 0.185, 0.185, 6, &IRON, true);
        }
    }
    s
}

/// Loose detached drone rotor duct ring with snapped boom stub, motor hub, and bent rotor blades.
pub fn part_ring(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let sides = match lod {
        Lod::Near => 14,
        Lod::Mid => 8,
        Lod::Far => 6,
    };
    duct_ring(&mut s, [0.0, 0.16, 0.0], 0.56, 0.43, 0.30, sides, &RED, &RED_TOP, &IRON);
    // Snapped steel boom stub & central motor hub
    beam(&mut s, [-0.46, 0.16, 0.0], [-0.94, 0.20, 0.08], 0.09, 0.08, &CHAR);
    cyl(&mut s, [0.0, 0.03, 0.0], [0.0, 0.28, 0.0], 0.11, 0.10, sides.min(8), &STEEL, true);
    if lod != Lod::Far {
        // Bent/snapped rotor blades inside the detached shroud
        beam(&mut s, [0.0, 0.18, 0.0], [0.36, 0.24, 0.12], 0.05, 0.015, &RUBBER);
        beam(&mut s, [0.0, 0.18, 0.0], [-0.28, 0.09, 0.26], 0.05, 0.015, &RUBBER);
        beam(&mut s, [0.0, 0.18, 0.0], [0.05, 0.22, -0.34], 0.04, 0.015, &IRON);
        if lod == Lod::Near {
            duct_ring(&mut s, [0.0, 0.30, 0.0], 0.565, 0.50, 0.035, 8, &ICE, &ICE, &RED_TOP);
        }
    }
    s
}

/// Loose detached raider sensor head with torn neck cables and its narrow pale red light STILL ON.
pub fn part_head(lod: Lod) -> Solid {
    let mut s = Solid::default();
    if lod == Lod::Far {
        layered_box(&mut s, [-0.62, 0.0, -0.48], [0.62, 0.62, 0.48], &RED_TOP, &RED, &CHAR);
        box_all(&mut s, [-0.46, 0.24, 0.46], [0.46, 0.40, 0.56], &EYE_RED);
        return s;
    }
    // Scorched neck ring resting at y = 0.0
    cyl(&mut s, [0.0, 0.0, -0.05], [0.0, 0.14, -0.05], 0.40, 0.38, if lod == Lod::Near { 10 } else { 6 }, &CHAR, true);
    // Heavy bevelled armoured sensor head shell
    chamfer_z(&mut s, [-0.62, 0.10, -0.48], [0.62, 0.72, 0.50], 0.12, &RED_TOP, &RED, &RED_DARK);
    // Narrow pale red glowing light — STILL ON!
    eye_visor(&mut s, [0.0, 0.40, 0.51], 0.86, 0.13, 0.10, lod);
    if lod == Lod::Near {
        box_all(&mut s, [-0.44, 0.70, -0.34], [0.44, 0.76, 0.34], &SNOW);
        cyl(&mut s, [0.58, 0.42, -0.05], [0.76, 0.42, -0.05], 0.15, 0.13, 6, &STEEL, true);
        // Torn black neck cables spilling out behind
        hose(&mut s, [-0.18, 0.16, -0.44], [-0.34, 0.04, -0.82], [-0.48, 0.03, -1.10], 0.038, 4, 4);
        hose(&mut s, [0.16, 0.18, -0.44], [0.30, 0.06, -0.78], [0.22, 0.03, -1.04], 0.035, 4, 4);
    }
    s
}
