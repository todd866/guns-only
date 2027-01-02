//! Homemade shed-scrap ramp meshes built directly on `guns_life::leap::height`:
//! packed earth with a worn centre track and grassy flanks shored up by old tyres, wooden
//! pallets, and timber logs, with a plywood sheet on one lip and a tractor bucket on the other;
//! in winter, shovelled packed snow with weathered wooden boards tucked underneath.
//! The driving height profile (`guns_life::leap::height`) is completely unchanged.
use super::derby_machines::Lod;
use super::shape::{Ink, Joint, Solid, Stuff, ink, unit};
use guns_core::math::sin_cos;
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
    // Only drop side skirts (outer flanks) below ground so ends blend flush into the dirt/snow track without a dark crease.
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
    for iz in 0..nz - 1 {
        drop_edge([xs[0], zs[iz + 1]], [xs[0], zs[iz]], [-1.0, 0.0, 0.0]);
        drop_edge([xs[nx - 1], zs[iz]], [xs[nx - 1], zs[iz + 1]], [1.0, 0.0, 0.0]);
    }
}

/// Compact polygonal old tyre resting flat (or leaning slightly) against a ramp flank.
fn old_tyre(s: &mut Solid, [cx, cy, cz]: [f32; 3], radius: f32, thick: f32, tilt_x: f32, sides: usize) {
    let rubber = ink([0.024, 0.025, 0.027], Stuff::Tread);
    let sidewall = ink([0.044, 0.044, 0.042], Stuff::Dull);
    let (st, ct) = sin_cos(f64::from(tilt_x));
    let (st, ct) = (st as f32, ct as f32);
    let pt = |lx: f32, ly: f32, lz: f32| {
        let rx = lx * ct - ly * st;
        let ry = (lx * st + ly * ct + cy).max(-0.22);
        [cx + rx, ry, cz + lz]
    };
    let mut top = Vec::with_capacity(sides);
    let mut bot = Vec::with_capacity(sides);
    for i in 0..sides {
        let a = core::f64::consts::TAU * i as f64 / sides as f64;
        let (sn, cs) = sin_cos(a);
        let lx = radius * sn as f32;
        let lz = radius * cs as f32;
        top.push(pt(lx, thick, lz));
        bot.push(pt(lx, 0.0, lz));
    }
    let inside = pt(0.0, thick * 0.5, 0.0);
    for i in 0..sides {
        let j = (i + 1) % sides;
        s.face(&[bot[i], bot[j], top[j], top[i]], inside, &rubber);
    }
    s.face(&top, inside, &sidewall);
}

/// Lean a rough wooden shipping pallet (backing frame + slats) proudly against a ramp flank.
fn pallet_lean(s: &mut Solid, side: f32, z_center: f64, width_z: f32, height: f32, near: bool) {
    let pine = ink([0.52, 0.37, 0.17], Stuff::Driftwood);
    let dark_pine = ink([0.22, 0.15, 0.075], Stuff::Driftwood);
    let x_top = side * (TOP_HALF_WIDTH as f32 + 0.32);
    let x_bot = side * (TOP_HALF_WIDTH as f32 + 1.48);
    let y_top = (leap::height(z_center, TOP_HALF_WIDTH) as f32 + 0.28).max(0.70);
    let y_bot = (y_top - height).max(-0.20);
    let z0 = z_center as f32 - width_z * 0.5;
    let z1 = z_center as f32 + width_z * 0.5;
    let inside = [side * (TOP_HALF_WIDTH as f32 - 0.5), 0.5 * (y_top + y_bot), z_center as f32];
    // Darker pallet stringer backing frame (thick visible sides from front/back too!).
    let bx0 = x_top - side * 0.12;
    let bx1 = x_bot - side * 0.12;
    s.face(&[[bx0, y_top, z0], [bx0, y_top, z1], [bx1, y_bot, z1], [bx1, y_bot, z0]], inside, &dark_pine);
    s.face(&[[bx0, y_top, z0], [x_top, y_top, z0], [x_bot, y_bot, z0], [bx1, y_bot, z0]], inside, &dark_pine);
    s.face(&[[bx0, y_top, z1], [x_top, y_top, z1], [x_bot, y_bot, z1], [bx1, y_bot, z1]], inside, &dark_pine);
    // Horizontal pallet slats across the outer face.
    let slats = if near { 5 } else { 3 };
    for k in 0..slats {
        let t0 = (k as f32 + 0.05) / slats as f32;
        let t1 = (k as f32 + 0.76) / slats as f32;
        let xa = x_top + (x_bot - x_top) * t0;
        let ya = y_top + (y_bot - y_top) * t0;
        let xb = x_top + (x_bot - x_top) * t1;
        let yb = y_top + (y_bot - y_top) * t1;
        s.face(&[[xa, ya, z0], [xa, ya, z1], [xb, yb, z1], [xb, yb, z0]], inside, &pine);
    }
}

/// Lay a thin curved sheet of weathered plywood flush over the `-Z` takeoff lip.
fn plywood_lip(s: &mut Solid, near: bool) {
    let ply_a = ink([0.56, 0.40, 0.19], Stuff::Driftwood);
    let ply_b = ink([0.49, 0.34, 0.16], Stuff::Driftwood);
    let cleat = ink([0.26, 0.18, 0.09], Stuff::Driftwood);
    let zs: &[f64] = if near {
        &[-LIP_END - 1.1, -LIP_END - 0.1, -6.3, -TOP_HALF_LENGTH - 0.2, -TOP_HALF_LENGTH + 0.45]
    } else {
        &[-LIP_END - 1.0, -6.4, -TOP_HALF_LENGTH + 0.35]
    };
    // Two side-by-side 4x8-style sheets across the takeoff track (`-3.85..0.0` and `0.0..3.85`).
    for (sheet, (x0, x1)) in [(-3.85_f64, -0.04_f64), (0.04_f64, 3.85_f64)].into_iter().enumerate() {
        let paint = if sheet == 0 { &ply_a } else { &ply_b };
        for pair in zs.windows(2) {
            let (za, zb) = (pair[0], pair[1]);
            let ya = leap::height(za, 0.0) as f32 + 0.032;
            let yb = leap::height(zb, 0.0) as f32 + 0.032;
            let inside = [0.5 * (x0 + x1) as f32, ya - 2.0, 0.5 * (za + zb) as f32];
            s.face(
                &[
                    [x0 as f32, ya, za as f32],
                    [x1 as f32, ya, za as f32],
                    [x1 as f32, yb, zb as f32],
                    [x0 as f32, yb, zb as f32],
                ],
                inside,
                paint,
            );
        }
    }
    // Exposed timber cleat/edge under the outer `-Z` end of the plywood sheets.
    let z_lip = -LIP_END - 1.05;
    let y_lip = leap::height(z_lip, 0.0) as f32;
    s.block([-3.92, (y_lip - 0.12).max(-0.20), z_lip as f32 - 0.10], [3.92, y_lip + 0.038, z_lip as f32 + 0.08], &cleat);
}

/// Form the `+Z` lip with a big weathered yellow steel tractor bucket laid into the earth crest.
fn tractor_bucket_lip(s: &mut Solid, near: bool) {
    // Matte weathered heavy-equipment yellow (Stuff::Dull avoids sun-glare whiteout!) + rusty steel edge.
    let yellow = ink([0.74, 0.44, 0.014], Stuff::Dull);
    let worn_yellow = ink([0.52, 0.31, 0.018], Stuff::Dull);
    let rust_steel = ink([0.18, 0.12, 0.08], Stuff::Dull);
    let dark_steel = ink([0.075, 0.072, 0.070], Stuff::Dull);
    let half_w = 3.65_f32;
    let zs: &[f64] = if near {
        &[TOP_HALF_LENGTH - 0.45, TOP_HALF_LENGTH + 0.35, 6.4, LIP_END + 0.15, LIP_END + 0.85]
    } else {
        &[TOP_HALF_LENGTH - 0.4, 6.3, LIP_END + 0.75]
    };
    // Yellow steel scoop floor sitting flush on the `+Z` crest (worn darker metal in centre tyre path).
    for (zi, pair) in zs.windows(2).enumerate() {
        let (za, zb) = (pair[0], pair[1]);
        let ya = leap::height(za, 0.0) as f32 + 0.036;
        let yb = leap::height(zb, 0.0) as f32 + 0.036;
        let inside = [0.0, ya - 2.0, 0.5 * (za + zb) as f32];
        let floor_ink = if zi % 2 == 0 { &yellow } else { &worn_yellow };
        s.face(
            &[[-half_w, ya, za as f32], [half_w, ya, za as f32], [half_w, yb, zb as f32], [-half_w, yb, zb as f32]],
            inside,
            floor_ink,
        );
    }
    // Steel side cheeks rising along the bucket edges (`±3.65 m`, well clear of wheels).
    let z_a = zs[0] as f32;
    let z_b = *zs.last().unwrap() as f32;
    let y_a = leap::height(zs[0], 0.0) as f32;
    let y_b = leap::height(*zs.last().unwrap(), 0.0) as f32;
    for side in [-1.0_f32, 1.0] {
        let x0 = side * half_w;
        let x1 = side * (half_w + 0.16);
        let (xa, xb) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
        let inside = [0.5 * (xa + xb), y_b, 0.5 * (z_a + z_b)];
        for x in [xa, xb] {
            s.face(
                &[[x, y_a - 0.10, z_a], [x, y_a + 0.44, z_a + 0.25], [x, y_b + 0.24, z_b], [x, y_b - 0.12, z_b]],
                inside,
                &yellow,
            );
        }
        s.face(
            &[[xa, y_a + 0.44, z_a + 0.25], [xb, y_a + 0.44, z_a + 0.25], [xb, y_b + 0.24, z_b], [xa, y_b + 0.24, z_b]],
            inside,
            &dark_steel,
        );
    }
    // Heavy dark rusted cutting edge across the outer bucket lip + prominent steel digger teeth!
    s.block([-half_w - 0.16, (y_b - 0.10).max(-0.20), z_b - 0.12], [half_w + 0.16, y_b + 0.055, z_b + 0.24], &rust_steel);
    let teeth = if near { 7 } else { 4 };
    for t in 0..teeth {
        let u = -half_w + 0.35 + (2.0 * half_w - 0.70) * (t as f32 / (teeth - 1) as f32);
        s.block([u - 0.11, (y_b - 0.09).max(-0.20), z_b + 0.18], [u + 0.11, y_b + 0.05, z_b + 0.62], &dark_steel);
    }
}

/// Weathered wooden boards and planks tucked under the shovelled snow ramp's flanks and lips.
fn snow_boards(s: &mut Solid, near: bool) {
    let plank_a = ink([0.36, 0.25, 0.14], Stuff::Driftwood);
    let plank_b = ink([0.48, 0.37, 0.23], Stuff::Driftwood);
    let post = ink([0.22, 0.15, 0.08], Stuff::Driftwood);
    // Rough shoring planks poking out beneath both snow flanks.
    let flank_segs: &[(f64, f64)] = if near {
        &[(-12.5, -5.0), (-5.2, 5.2), (5.0, 12.5)]
    } else {
        &[(-11.5, -0.5), (0.5, 11.5)]
    };
    for side in [-1.0_f64, 1.0] {
        let ix = (side * (TOP_HALF_WIDTH + 0.18)) as f32;
        let ox = (side * (TOP_HALF_WIDTH + 0.52)) as f32;
        let (x0, x1) = if ix < ox { (ix, ox) } else { (ox, ix) };
        for (idx, &(za, zb)) in flank_segs.iter().enumerate() {
            let ya = (leap::height(za, TOP_HALF_WIDTH + 0.2) as f32 - 0.05).max(0.18);
            let yb = (leap::height(zb, TOP_HALF_WIDTH + 0.2) as f32 - 0.05).max(0.18);
            let low_a = (ya - 0.34).max(-0.20);
            let low_b = (yb - 0.34).max(-0.20);
            let paint = if idx % 2 == 0 { &plank_a } else { &plank_b };
            let inside = [0.5 * (x0 + x1), 0.5 * (low_a + low_b), 0.5 * (za + zb) as f32];
            s.face(&[[ox, low_a, za as f32], [ox, ya, za as f32], [ox, yb, zb as f32], [ox, low_b, zb as f32]], inside, paint);
            s.face(&[[x0, ya, za as f32], [x1, ya, za as f32], [x1, yb, zb as f32], [x0, yb, zb as f32]], inside, paint);
        }
        // Short weathered stakes bracing the snow boards.
        for &z in if near { &[-8.5_f64, -3.5, 3.5, 8.5][..] } else { &[-5.5_f64, 5.5][..] } {
            let y = (leap::height(z, TOP_HALF_WIDTH + 0.3) as f32).max(0.35);
            let cx = (side * (TOP_HALF_WIDTH + 0.58)) as f32;
            s.block([cx - 0.06, (y - 0.45).max(-0.20), z as f32 - 0.06], [cx + 0.06, y + 0.05, z as f32 + 0.06], &post);
        }
    }
    // Weathered boards laid flush across both snow lips so drivers read the takeoff cleanly.
    for end in [-1.0_f64, 1.0] {
        let z0 = end * (TOP_HALF_LENGTH + 0.10);
        let z1 = end * (TOP_HALF_LENGTH + 1.35);
        let (za, zb) = if z0 < z1 { (z0, z1) } else { (z1, z0) };
        let ya = leap::height(za, 0.0) as f32 + 0.026;
        let yb = leap::height(zb, 0.0) as f32 + 0.026;
        let inside = [0.0, ya - 2.0, 0.5 * (za + zb) as f32];
        let half_w = (TOP_HALF_WIDTH - 0.25) as f32;
        s.face(
            &[[-half_w, ya, za as f32], [half_w, ya, za as f32], [half_w, yb, zb as f32], [-half_w, yb, zb as f32]],
            inside,
            if end < 0.0 { &plank_b } else { &plank_a },
        );
    }
}

/// Shovelled winter snow ramp with worn darker wheel ruts up the middle, weathered wooden boards
/// tucked under the snow flanks and lips, and half-buried old tyres holding the pile.
pub fn snow(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let xs_near = [-HALF_WIDTH, -6.5, -TOP_HALF_WIDTH, -2.5, -1.25, -0.82, -0.40, 0.0, 0.40, 0.82, 1.25, 2.5, TOP_HALF_WIDTH, 6.5, HALF_WIDTH];
    let zs_near = [
        -HALF_LENGTH, -19.3, -FOOT_START, -11.9, -LIP_END, -6.2, -TOP_HALF_LENGTH, -2.2, 0.0,
        2.2, TOP_HALF_LENGTH, 6.2, LIP_END, 11.9, FOOT_START, 19.3, HALF_LENGTH,
    ];
    let xs_mid = [-HALF_WIDTH, -6.0, -TOP_HALF_WIDTH, -1.5, -0.82, 0.0, 0.82, 1.5, TOP_HALF_WIDTH, 6.0, HALF_WIDTH];
    let zs_mid = [-HALF_LENGTH, -FOOT_START, -11.9, -LIP_END, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, LIP_END, 11.9, FOOT_START, HALF_LENGTH];
    let xs_far = [-HALF_WIDTH, -TOP_HALF_WIDTH, 0.0, TOP_HALF_WIDTH, HALF_WIDTH];
    let zs_far = [-HALF_LENGTH, -FOOT_START, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, FOOT_START, HALF_LENGTH];
    let (xs, zs): (&[f64], &[f64]) = match lod {
        Lod::Near => (&xs_near, &zs_near),
        Lod::Middle => (&xs_mid, &zs_mid),
        Lod::Far => (&xs_far, &zs_far),
    };

    skin_ramp(&mut s, xs, zs, lod != Lod::Far, |z, x| {
        let ax = x.abs();
        let az = z.abs();
        // Worn darker packed-snow & slushy wheel ruts up the middle along car tracks (±0.82 m).
        let rut = ((0.52 - (ax - 0.82).abs()) / 0.52).clamp(0.0, 1.0)
            * (1.0 - ((az - 18.5) / 4.2).clamp(0.0, 1.0));
        let centre_wear = ((2.4 - ax) / 2.4).clamp(0.0, 1.0)
            * (1.0 - ((az - 19.0) / 3.8).clamp(0.0, 1.0));
        let flank = ((ax - TOP_HALF_WIDTH) / (HALF_WIDTH - TOP_HALF_WIDTH)).clamp(0.0, 1.0);
        // Bright shovelled snow on the flanks, cooler shaded snow edges, and worn slush-grey ruts up the middle.
        let r = 0.87 - 0.08 * flank - 0.14 * centre_wear - 0.28 * rut;
        let g = 0.90 - 0.05 * flank - 0.11 * centre_wear - 0.23 * rut;
        let b = 0.96 - 0.02 * flank - 0.07 * centre_wear - 0.15 * rut;
        ink([r as f32, g as f32, b as f32], Stuff::Dull).open((1.0 - 0.16 * rut - 0.06 * flank) as f32)
    });

    if lod != Lod::Far {
        let near = lod == Lod::Near;
        snow_boards(&mut s, near);
        // Half-buried old tyres poking out along both snow flanks.
        let sides = if near { 10 } else { 6 };
        for side in [-1.0_f32, 1.0] {
            for &z in if near { &[-7.0_f32, 0.0, 7.0][..] } else { &[-4.5_f32, 4.5][..] } {
                let cx = side * (TOP_HALF_WIDTH as f32 + 1.05);
                let cy = (leap::height(f64::from(z), TOP_HALF_WIDTH + 1.0) as f32 - 0.18).max(-0.14);
                old_tyre(&mut s, [cx, cy, z], 0.56, 0.30, -side * 0.28, sides);
            }
        }
    }
    s
}

/// Homemade summer packed-earth ramp with a worn dark track up the middle, green grass on its
/// flanks, shored up by timber logs, shipping pallets, and stacked old tyres, with a sheet of
/// weathered plywood on the `-Z` lip and a yellow steel tractor bucket on the `+Z` lip.
pub fn earth(lod: Lod) -> Solid {
    let mut s = Solid::default();
    let xs_near = [-HALF_WIDTH, -6.5, -TOP_HALF_WIDTH, -2.5, -1.20, -0.82, 0.0, 0.82, 1.20, 2.5, TOP_HALF_WIDTH, 6.5, HALF_WIDTH];
    let zs_near = [
        -HALF_LENGTH, -19.3, -FOOT_START, -11.9, -LIP_END, -6.2, -TOP_HALF_LENGTH, -2.2, 0.0,
        2.2, TOP_HALF_LENGTH, 6.2, LIP_END, 11.9, FOOT_START, 19.3, HALF_LENGTH,
    ];
    let xs_mid = [-HALF_WIDTH, -6.0, -TOP_HALF_WIDTH, -1.5, -0.82, 0.0, 0.82, 1.5, TOP_HALF_WIDTH, 6.0, HALF_WIDTH];
    let zs_mid = [-HALF_LENGTH, -FOOT_START, -11.9, -LIP_END, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, LIP_END, 11.9, FOOT_START, HALF_LENGTH];
    let xs_far = [-HALF_WIDTH, -TOP_HALF_WIDTH, 0.0, TOP_HALF_WIDTH, HALF_WIDTH];
    let zs_far = [-HALF_LENGTH, -FOOT_START, -TOP_HALF_LENGTH, 0.0, TOP_HALF_LENGTH, FOOT_START, HALF_LENGTH];
    let (xs, zs): (&[f64], &[f64]) = match lod {
        Lod::Near => (&xs_near, &zs_near),
        Lod::Middle => (&xs_mid, &zs_mid),
        Lod::Far => (&xs_far, &zs_far),
    };

    skin_ramp(&mut s, xs, zs, lod != Lod::Far, |z, x| {
        let ax = x.abs();
        let az = z.abs();
        // Dark worn wheel ruts up the middle and packed earth across the driving deck.
        let rut = ((0.52 - (ax - 0.82).abs()) / 0.52).clamp(0.0, 1.0)
            * (1.0 - ((az - 18.5) / 4.2).clamp(0.0, 1.0));
        let worn_mid = ((2.8 - ax) / 2.8).clamp(0.0, 1.0)
            * (1.0 - ((az - 19.0) / 3.8).clamp(0.0, 1.0));
        // Lush green grass covering the elevated outer flanks (fades to packed earth near the ends so no square green corner shows).
        let end_fade = 1.0 - ((az - 14.0) / 7.0).clamp(0.0, 1.0);
        let grass = ((ax - (TOP_HALF_WIDTH - 0.45)) / (HALF_WIDTH - TOP_HALF_WIDTH + 0.45)).clamp(0.0, 1.0) * end_fade;
        let er = 0.22 - 0.055 * worn_mid - 0.060 * rut;
        let eg = 0.15 - 0.042 * worn_mid - 0.045 * rut;
        let eb = 0.088 - 0.025 * worn_mid - 0.026 * rut;
        let gr = 0.085;
        let gg = 0.205;
        let gb = 0.048;
        let r = er + (gr - er) * grass;
        let g = eg + (gg - eg) * grass;
        let b = eb + (gb - eb) * grass;
        let stuff = if grass > 0.45 { Stuff::Dull } else { Stuff::Shingle };
        ink([r as f32, g as f32, b as f32], stuff).open((1.0 - 0.14 * rut) as f32)
    });

    if lod == Lod::Far {
        // Keep the bright yellow tractor bucket + plywood lip recognizable even at Far LOD.
        let yellow = ink([0.78, 0.50, 0.024], Stuff::Paint);
        let ply = ink([0.56, 0.40, 0.19], Stuff::Driftwood);
        let ya = leap::height(TOP_HALF_LENGTH, 0.0) as f32 + 0.04;
        let yb = leap::height(LIP_END, 0.0) as f32 + 0.04;
        s.face(&[[-3.6, ya, TOP_HALF_LENGTH as f32], [3.6, ya, TOP_HALF_LENGTH as f32], [3.6, yb, LIP_END as f32], [-3.6, yb, LIP_END as f32]], [0.0, 0.0, 6.0], &yellow);
        s.face(&[[-3.8, yb, -LIP_END as f32], [3.8, yb, -LIP_END as f32], [3.8, ya, -TOP_HALF_LENGTH as f32], [-3.8, ya, -TOP_HALF_LENGTH as f32]], [0.0, 0.0, -6.0], &ply);
        return s;
    }

    let near = lod == Lod::Near;

    // 1. Plywood sheet on the `-Z` takeoff lip + yellow steel tractor bucket on the `+Z` lip!
    plywood_lip(&mut s, near);
    tractor_bucket_lip(&mut s, near);

    // 2. Peeled timber logs holding back both earthen flanks (proud enough to see clearly on approach!).
    let log_bark = ink([0.21, 0.135, 0.072], Stuff::Driftwood);
    let log_end = ink([0.46, 0.34, 0.20], Stuff::Driftwood);
    let log_spans: &[(f64, f64)] = if near {
        &[(-12.5, -5.2), (-5.0, 5.0), (5.2, 12.5)]
    } else {
        &[(-11.0, -0.4), (0.4, 11.0)]
    };
    for side in [-1.0_f64, 1.0] {
        let cx = (side * (TOP_HALF_WIDTH + 0.30)) as f32;
        for &(za, zb) in log_spans {
            let ya = (leap::height(za, TOP_HALF_WIDTH) as f32 + 0.14).max(0.28);
            let yb = (leap::height(zb, TOP_HALF_WIDTH) as f32 + 0.14).max(0.28);
            let r = 0.24_f32;
            let inside = [cx, 0.5 * (ya + yb) - r, 0.5 * (za + zb) as f32];
            let x_in = cx - side as f32 * r;
            let x_out = cx + side as f32 * r;
            // Top and outer faces of the retaining log.
            s.face(&[[x_in, ya + 0.06, za as f32], [x_out, ya + 0.06, za as f32], [x_out, yb + 0.06, zb as f32], [x_in, yb + 0.06, zb as f32]], inside, &log_bark);
            s.face(&[[x_out, (ya - 0.38).max(-0.20), za as f32], [x_out, ya + 0.06, za as f32], [x_out, yb + 0.06, zb as f32], [x_out, (yb - 0.38).max(-0.20), zb as f32]], inside, &log_bark);
            // Pale cut log ends.
            s.face(&[[x_in, (ya - 0.34).max(-0.20), za as f32], [x_out, (ya - 0.34).max(-0.20), za as f32], [x_out, ya + 0.06, za as f32], [x_in, ya + 0.06, za as f32]], inside, &log_end);
            s.face(&[[x_in, (yb - 0.34).max(-0.20), zb as f32], [x_out, (yb - 0.34).max(-0.20), zb as f32], [x_out, yb + 0.06, zb as f32], [x_in, yb + 0.06, zb as f32]], inside, &log_end);
        }
    }

    // 3. Wooden shipping pallets leaning proudly against the steep earthen sides (visible from approach & sides!).
    let pallet_zs: &[f64] = if near { &[-6.8, 0.2, 6.8] } else { &[-5.2, 5.2] };
    for side in [-1.0_f32, 1.0] {
        for &pz in pallet_zs {
            pallet_lean(&mut s, side, pz, 1.65, 1.15, near);
        }
    }

    // 4. Stacked old tyres shoring up the grassy flanks.
    let tyre_sides = if near { 10 } else { 6 };
    let tyre_zs: &[f32] = if near { &[-10.0, -3.2, 3.2, 10.0] } else { &[-9.2, 0.0, 9.2] };
    for side in [-1.0_f32, 1.0] {
        for (ti, &tz) in tyre_zs.iter().enumerate() {
            let cx = side * (TOP_HALF_WIDTH as f32 + 1.02);
            let cy = (leap::height(f64::from(tz), TOP_HALF_WIDTH + 1.0) as f32 - 0.08).max(-0.12);
            old_tyre(&mut s, [cx, cy, tz], 0.60, 0.32, -side * 0.22, tyre_sides);
            if near && ti % 2 == 1 {
                old_tyre(&mut s, [cx - side * 0.14, cy + 0.30, tz + 0.10], 0.56, 0.30, -side * 0.18, tyre_sides);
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

