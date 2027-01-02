//! Ramp meshes built directly from `guns_life::leap::height`, in winter snow and summer earth.
use super::shape::{Ink, Joint, Solid, Stuff, ink, unit};
use guns_life::leap::{self, FOOT_START, HALF_LENGTH, HALF_WIDTH, LIP_END, TOP_HALF_LENGTH, TOP_HALF_WIDTH};

fn surface_normal(z: f64, x: f64) -> [f32; 3] {
    let e = 0.08;
    let hx = (leap::height(z, x + e) - leap::height(z, x - e)) / (2.0 * e);
    let hz = (leap::height(z + e, x) - leap::height(z - e, x)) / (2.0 * e);
    unit([-hx as f32, 1.0, -hz as f32])
}

/// Indexed surface mesh sampled directly from `leap::height(z, x)`, with per-vertex tinting
/// and an optional perimeter skirt that drops 0.22 m into the ground so no edge floats.
fn skin_ramp(s: &mut Solid, xs: &[f64], zs: &[f64], skirt: bool, paint: impl Fn(f64, f64) -> Ink) {
    let nx = xs.len();
    let nz = zs.len();
    let base = s.corners.len() as u32;
    for &z in zs {
        for &x in xs {
            let y = leap::height(z, x) as f32;
            let n = surface_normal(z, x);
            let k = paint(z, x);
            s.corner([x as f32, y, z as f32], n, &k, Joint::Fixed);
        }
    }
    let idx = |ix: usize, iz: usize| base + (iz * nx + ix) as u32;
    for iz in 0..nz - 1 {
        for ix in 0..nx - 1 {
            let a = idx(ix, iz);
            let b = idx(ix + 1, iz);
            let c = idx(ix + 1, iz + 1);
            let d = idx(ix, iz + 1);
            // Outward (+Y) winding for +X right, +Z forward.
            s.indices.extend([a, d, c, a, c, b]);
        }
    }
    if !skirt {
        return;
    }
    let mut drop_edge = |a: [f64; 2], b: [f64; 2], out: [f32; 3]| {
        let ya = leap::height(a[1], a[0]) as f32;
        let yb = leap::height(b[1], b[0]) as f32;
        let ka = paint(a[1], a[0]);
        let kb = paint(b[1], b[0]);
        let f = s.corners.len() as u32;
        s.corner([a[0] as f32, ya, a[1] as f32], out, &ka, Joint::Fixed);
        s.corner([b[0] as f32, yb, b[1] as f32], out, &kb, Joint::Fixed);
        s.corner([b[0] as f32, -0.22, b[1] as f32], out, &kb, Joint::Fixed);
        s.corner([a[0] as f32, -0.22, a[1] as f32], out, &ka, Joint::Fixed);
        s.indices.extend([f, f + 1, f + 2, f, f + 2, f + 3]);
    };
    for ix in 0..nx - 1 {
        drop_edge([xs[ix], zs[0]], [xs[ix + 1], zs[0]], [0.0, 0.0, -1.0]);
        drop_edge([xs[ix + 1], zs[nz - 1]], [xs[ix], zs[nz - 1]], [0.0, 0.0, 1.0]);
    }
    for iz in 0..nz - 1 {
        drop_edge([xs[0], zs[iz + 1]], [xs[0], zs[iz]], [-1.0, 0.0, 0.0]);
        drop_edge([xs[nx - 1], zs[iz]], [xs[nx - 1], zs[iz + 1]], [1.0, 0.0, 0.0]);
    }
}

/// The way up, painted on the straight of both faces: a line along either edge and two arrowheads, long enough to be read from
/// the seat of a car that is still forty metres off, where snow on snow is not.
fn way_up(s: &mut Solid, dye: &Ink) {
    let at = |x: f64, z: f64| [x as f32, leap::height(z, x) as f32 + 0.03, z as f32];
    for end in [-1.0_f64, 1.0] {
        for side in [-1.0_f64, 1.0] {
            let mut band = |corners: [[f64; 2]; 4]| {
                s.face(&corners.map(|[x, z]| at(side * x, end * z)), at(0.0, end * LIP_END).map(|v| v - 9.0), dye);
            };
            band([[3.95, LIP_END], [4.35, LIP_END], [4.35, FOOT_START], [3.95, FOOT_START]]);
            for tip in [LIP_END + 0.7, LIP_END + 4.6] {
                band([[0.0, tip], [2.3, tip + 2.2], [2.3, tip + 3.6], [0.0, tip + 1.4]]);
            }
        }
    }
}

/// Packed winter snow ramp with two lines of blue dye at each lip and ruts up the middle.
pub fn snow(near: bool) -> Solid {
    let mut s = Solid::default();
    let xs_near = [-HALF_WIDTH, -6.5, -TOP_HALF_WIDTH, -2.5, -1.25, -0.82, -0.40, 0.0, 0.40, 0.82, 1.25, 2.5, TOP_HALF_WIDTH, 6.5, HALF_WIDTH];
    let zs_near = [
        -HALF_LENGTH, -19.3, -FOOT_START, -11.9, -LIP_END, -6.2, -TOP_HALF_LENGTH, -2.2, 0.0,
        2.2, TOP_HALF_LENGTH, 6.2, LIP_END, 11.9, FOOT_START, 19.3, HALF_LENGTH,
    ];
    let xs_far = [-HALF_WIDTH, -6.2, -TOP_HALF_WIDTH, -1.0, 0.0, 1.0, TOP_HALF_WIDTH, 6.2, HALF_WIDTH];
    let zs_far = [-HALF_LENGTH, -FOOT_START, -11.9, -LIP_END, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, LIP_END, 11.9, FOOT_START, HALF_LENGTH];
    let (xs, zs): (&[f64], &[f64]) = if near { (&xs_near, &zs_near) } else { (&xs_far, &zs_far) };

    skin_ramp(&mut s, xs, zs, near, |z, x| {
        let ax = x.abs();
        let az = z.abs();
        // Wheel ruts packed darker up the middle along standard car track (±0.82 m).
        let rut = ((0.38 - (ax - 0.82).abs()) / 0.38).clamp(0.0, 1.0) * (1.0 - ((az - 18.0) / 4.5).clamp(0.0, 1.0));
        let flank = ((ax - TOP_HALF_WIDTH) / (HALF_WIDTH - TOP_HALF_WIDTH)).clamp(0.0, 1.0);
        // Packed snow base, cooler shaded flanks, and icy compressed ruts.
        let r = 0.85 - 0.13 * flank - 0.25 * rut;
        let g = 0.89 - 0.09 * flank - 0.20 * rut;
        let b = 0.96 - 0.04 * flank - 0.12 * rut;
        ink([r as f32, g as f32, b as f32], Stuff::Dull).open((1.0 - 0.14 * rut - 0.08 * flank) as f32)
    });

    // Two vivid blue dye lines across each lip (classic ski/snow jump takeoff markers).
    let dye = ink([0.025, 0.23, 0.84], Stuff::Dull);
    way_up(&mut s, &dye);
    let half_w = (TOP_HALF_WIDTH - 0.12) as f32;
    for end in [-1.0_f64, 1.0] {
        for centre in [TOP_HALF_LENGTH + 0.15, TOP_HALF_LENGTH + 1.05] {
            let z0 = end * (centre - 0.14);
            let z1 = end * (centre + 0.14);
            let (za, zb) = if z0 < z1 { (z0, z1) } else { (z1, z0) };
            let ya = leap::height(za, 0.0) as f32 + 0.018;
            let yb = leap::height(zb, 0.0) as f32 + 0.018;
            let na = surface_normal(za, 0.0);
            let nb = surface_normal(zb, 0.0);
            let f = s.corners.len() as u32;
            s.corner([-half_w, ya, za as f32], na, &dye, Joint::Fixed);
            s.corner([half_w, ya, za as f32], na, &dye, Joint::Fixed);
            s.corner([half_w, yb, zb as f32], nb, &dye, Joint::Fixed);
            s.corner([-half_w, yb, zb as f32], nb, &dye, Joint::Fixed);
            s.indices.extend([f, f + 3, f + 2, f, f + 2, f + 1]);
        }
    }
    s
}

/// Summer raked earth ramp with timber retaining edges along both sides of the flat top.
pub fn earth(near: bool) -> Solid {
    let mut s = Solid::default();
    let xs_near = [-HALF_WIDTH, -6.5, -TOP_HALF_WIDTH, -2.5, -1.20, -0.82, 0.0, 0.82, 1.20, 2.5, TOP_HALF_WIDTH, 6.5, HALF_WIDTH];
    let zs_near = [
        -HALF_LENGTH, -19.3, -FOOT_START, -11.9, -LIP_END, -6.2, -TOP_HALF_LENGTH, -2.2, 0.0,
        2.2, TOP_HALF_LENGTH, 6.2, LIP_END, 11.9, FOOT_START, 19.3, HALF_LENGTH,
    ];
    let xs_far = [-HALF_WIDTH, -6.2, -TOP_HALF_WIDTH, -1.0, 0.0, 1.0, TOP_HALF_WIDTH, 6.2, HALF_WIDTH];
    let zs_far = [-HALF_LENGTH, -FOOT_START, -11.9, -LIP_END, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, LIP_END, 11.9, FOOT_START, HALF_LENGTH];
    let (xs, zs): (&[f64], &[f64]) = if near { (&xs_near, &zs_near) } else { (&xs_far, &zs_far) };

    skin_ramp(&mut s, xs, zs, near, |z, x| {
        let ax = x.abs();
        let az = z.abs();
        let track = ((0.38 - (ax - 0.82).abs()) / 0.38).clamp(0.0, 1.0) * (1.0 - ((az - 18.0) / 4.5).clamp(0.0, 1.0));
        let flank = ((ax - TOP_HALF_WIDTH) / (HALF_WIDTH - TOP_HALF_WIDTH)).clamp(0.0, 1.0);
        // Warm raked earth on top, slightly darker packed wheel tracks, grassier/drier flanks.
        let r = 0.21 + 0.03 * flank - 0.055 * track;
        let g = 0.145 + 0.045 * flank - 0.040 * track;
        let b = 0.085 + 0.010 * flank - 0.025 * track;
        ink([r as f32, g as f32, b as f32], Stuff::Shingle).open((1.0 - 0.12 * track) as f32)
    });

    way_up(&mut s, &ink([0.62, 0.60, 0.54], Stuff::Dull));
    // Timber retaining beams running along both edges of the 9 m top.
    let timber = ink([0.23, 0.17, 0.105], Stuff::Driftwood);
    let end_timber = ink([0.17, 0.125, 0.075], Stuff::Driftwood);
    let rail_z = [-FOOT_START, -LIP_END, -TOP_HALF_LENGTH, TOP_HALF_LENGTH, LIP_END, FOOT_START];
    for side in [-1.0_f64, 1.0] {
        let inner = (side * (TOP_HALF_WIDTH + 0.02)) as f32;
        let outer = (side * (TOP_HALF_WIDTH + 0.28)) as f32;
        let (x0, x1) = if inner < outer { (inner, outer) } else { (outer, inner) };
        for pair in rail_z.windows(2) {
            let (za, zb) = (pair[0], pair[1]);
            let ya = leap::height(za, TOP_HALF_WIDTH) as f32;
            let yb = leap::height(zb, TOP_HALF_WIDTH) as f32;
            let low_a = (ya - 0.20).max(-0.22);
            let low_b = (yb - 0.20).max(-0.22);
            let top_a = ya + 0.035;
            let top_b = yb + 0.035;
            let inside = [0.5 * (x0 + x1), 0.5 * (low_a + low_b), 0.5 * (za + zb) as f32];
            // Top face
            s.face(&[[x0, top_a, za as f32], [x1, top_a, za as f32], [x1, top_b, zb as f32], [x0, top_b, zb as f32]], inside, &timber);
            // Outer face
            let ox = outer;
            s.face(&[[ox, low_a, za as f32], [ox, top_a, za as f32], [ox, top_b, zb as f32], [ox, low_b, zb as f32]], inside, &timber);
            // Inner face
            let ix = inner;
            s.face(&[[ix, low_a, za as f32], [ix, top_a, za as f32], [ix, top_b, zb as f32], [ix, low_b, zb as f32]], inside, &end_timber);
        }
        // Short timber stakes pinning the outside of the beam near both lips and the middle.
        if near {
            for &z in &[-LIP_END, -TOP_HALF_LENGTH, TOP_HALF_LENGTH, LIP_END] {
                let y = leap::height(z, TOP_HALF_WIDTH) as f32;
                let cx = (side * (TOP_HALF_WIDTH + 0.34)) as f32;
                s.block([cx - 0.055, (y - 0.22).max(-0.22), z as f32 - 0.055], [cx + 0.055, y + 0.06, z as f32 + 0.055], &end_timber);
            }
        }
    }
    s
}

/// Low striped marker board standing at both sides of each ramp lip, visible from either approach.
pub fn board() -> Solid {
    let mut s = Solid::default();
    let steel = ink([0.28, 0.29, 0.31], Stuff::Paint);
    let orange = ink([0.96, 0.28, 0.015], Stuff::Tube);
    let white = ink([0.94, 0.96, 1.0], Stuff::Tube);
    let frame = ink([0.05, 0.05, 0.055], Stuff::Dull);
    for side in [-0.42_f32, 0.42] {
        s.limb([side, -0.22, 0.0], [side, 0.94, 0.0], [0.042; 2], &steel);
    }
    // Backing board (1.16 m wide, 0.44 m tall, standing 0.46..0.90 m above its foot).
    s.block([-0.58, 0.46, -0.04], [0.58, 0.90, 0.04], &frame);
    // Bold vertical alternating stripes on both front and back faces so either direction reads it.
    for side in [-1.0_f32, 1.0] {
        let z0 = side * 0.042;
        let z1 = side * 0.054;
        let (za, zb) = if z0 < z1 { (z0, z1) } else { (z1, z0) };
        for i in 0..5 {
            let x0 = -0.55 + i as f32 * 0.22;
            let x1 = x0 + 0.22;
            let paint = if i % 2 == 0 { &orange } else { &white };
            s.block([x0, 0.49, za], [x1, 0.87, zb], paint);
        }
    }
    s
}

/// Roadside picture board (no words): a car launching off a ramp into the air, drawn on both sides.
pub fn sign() -> Solid {
    let mut s = Solid::default();
    let steel = ink([0.34, 0.34, 0.33], Stuff::Paint);
    let board = ink([0.024, 0.026, 0.032], Stuff::Dull);
    let lit = ink([0.95, 0.97, 1.0], Stuff::Tube);
    let gold = ink([1.0, 0.48, 0.015], Stuff::Tube);
    for x in [-1.42_f32, 1.42] {
        s.limb([x, -0.22, 0.0], [x, 2.0, 0.0], [0.085; 2], &steel);
    }
    s.block([-1.9, 1.35, -0.09], [1.9, 3.55, 0.09], &board);
    for side in [-1.0_f32, 1.0] {
        let z = side * 0.12;
        let mut bar = |x: f32, y: f32, w: f32, h: f32, paint: &Ink| {
            s.block([x, y, z - 0.01], [x + w, y + h, z + 0.01], paint);
        };
        // Gold top and bottom framing bars.
        bar(-1.78, 1.45, 3.56, 0.055, &gold);
        bar(-1.78, 3.40, 3.56, 0.055, &gold);
        // Ramp wedge along the lower left/middle.
        s.face(
            &[[-1.58, 1.62, z], [-0.08, 1.62, z], [-0.08, 2.26, z], [-0.42, 2.26, z]],
            [0.0, 2.0, 0.0],
            &gold,
        );
        // Car pitched nose-up in flight above and ahead of the ramp lip.
        // Local tilted basis: nose points (+cos 16deg, +sin 16deg) = (0.96, 0.28).
        let (ca, sa) = (0.96_f32, 0.28_f32);
        let cx = 0.56_f32;
        let cy = 2.66_f32;
        let pt = |u: f32, v: f32| [cx + u * ca - v * sa, cy + u * sa + v * ca, z];
        // Lower car body.
        s.face(&[pt(-0.88, -0.14), pt(0.92, -0.14), pt(0.88, 0.16), pt(-0.84, 0.18)], [0.0, 2.5, 0.0], &lit);
        // Cabin roof.
        s.face(&[pt(-0.46, 0.16), pt(0.40, 0.16), pt(0.18, 0.44), pt(-0.34, 0.44)], [0.0, 2.5, 0.0], &lit);
        // Two wheels below the airborne chassis.
        for wu in [-0.52_f32, 0.54] {
            let [wx, wy, _] = pt(wu, -0.22);
            let ring: Vec<_> = (0..10)
                .map(|k| {
                    let (sn, cs) = guns_core::math::sin_cos(k as f64 * core::f64::consts::TAU / 10.0);
                    [wx + 0.18 * sn as f32, wy + 0.18 * cs as f32, z + side * 0.025]
                })
                .collect();
            s.face(&ring, [0.0, 2.5, 0.0], &gold);
        }
        // Two short flight-arc trail dashes behind the car.
        for &(u, v, len) in &[(-1.12_f32, -0.12_f32, 0.24_f32), (-1.46, -0.28, 0.20)] {
            s.face(
                &[pt(u - len, v - 0.03), pt(u, v - 0.03), pt(u, v + 0.03), pt(u - len, v + 0.03)],
                [0.0, 2.5, 0.0],
                &gold,
            );
        }
    }
    s
}

