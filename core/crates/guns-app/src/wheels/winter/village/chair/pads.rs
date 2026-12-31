use guns_core::V3;
use super::{Frame, Mesh, quad};

// Vinyl, red piping and enamel. Colours in linear RGB.
const VINYL_TOP: [f32; 3] = [0.018, 0.058, 0.088];
const VINYL_HI: [f32; 3] = [0.030, 0.082, 0.118];
const VINYL_MID: [f32; 3] = [0.014, 0.048, 0.074];
const VINYL_LO: [f32; 3] = [0.009, 0.032, 0.052];
const SEAM_DARK: [f32; 3] = [0.006, 0.018, 0.028];
const UNDERSIDE: [f32; 3] = [0.016, 0.020, 0.026];
const TRIM_RED: [f32; 3] = [0.56, 0.075, 0.032];
const SHELL_HI: [f32; 3] = [0.46, 0.036, 0.026];
const SHELL_MID: [f32; 3] = [0.34, 0.024, 0.018];
const SHELL_LO: [f32; 3] = [0.23, 0.016, 0.013];
const SHELL_DARK: [f32; 3] = [0.13, 0.010, 0.009];
const GRIP_RECESS: [f32; 3] = [0.022, 0.030, 0.038];

// Seat (y, z) profile: flat top at exact y = 0, curved bullnose to z = -0.26, rear at +0.235, bottom at -0.115.
const SEAT_BODY: [(f64, f64); 6] = [
    (0.000, 0.212),
    (0.000, -0.198),
    (-0.026, -0.246),
    (-0.068, -0.260),
    (-0.115, -0.222),
    (-0.115, 0.235),
];
const SEAT_BEVEL: [(f64, f64); 6] = [
    (-0.015, 0.198),
    (-0.015, -0.186),
    (-0.036, -0.232),
    (-0.072, -0.246),
    (-0.104, -0.204),
    (-0.104, 0.220),
];
const SEAT_BODY_COLS: [[f32; 3]; 6] = [
    VINYL_TOP, VINYL_HI, VINYL_MID, VINYL_LO, UNDERSIDE, SHELL_LO,
];
const SEAT_BEVEL_COLS: [[f32; 3]; 6] = [
    VINYL_HI, VINYL_HI, VINYL_MID, VINYL_LO, UNDERSIDE, SHELL_LO,
];

// Backrest (y, z) profile: y = 0.105..0.715, front reclines z = 0.209..0.260, rear shell z = 0.300..0.350.
const BACK_BODY: [(f64, f64); 5] = [
    (0.715, 0.350),
    (0.715, 0.276),
    (0.684, 0.260),
    (0.126, 0.209),
    (0.105, 0.300),
];
const BACK_BEVEL: [(f64, f64); 5] = [
    (0.696, 0.335),
    (0.696, 0.274),
    (0.672, 0.268),
    (0.138, 0.220),
    (0.122, 0.288),
];
const BACK_BODY_COLS: [[f32; 3]; 5] = [
    SHELL_HI, VINYL_HI, VINYL_TOP, UNDERSIDE, SHELL_MID,
];
const BACK_BEVEL_COLS: [[f32; 3]; 5] = [
    SHELL_HI, VINYL_HI, VINYL_HI, UNDERSIDE, SHELL_MID,
];

struct Pad<'a> {
    xs: [f64; 4],
    body: &'a [(f64, f64)],
    bevel: &'a [(f64, f64)],
    body_cols: &'a [[f32; 3]],
    bevel_cols: &'a [[f32; 3]],
    cap_col: [f32; 3],
    skip_body: u8,
}

#[inline]
fn span(side: f64, inner: f64, inner_b: f64, outer_b: f64, outer: f64) -> [f64; 4] {
    if side < 0.0 { [-outer, -outer_b, -inner_b, -inner] } else { [inner, inner_b, outer_b, outer] }
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
fn tinted_quad(m: &mut Mesh, v: [V3; 4], c0: [f32; 3], c1: [f32; 3]) {
    m.tinted_tri([v[0], v[1], v[2]], [c0, c0, c1]);
    m.tinted_tri([v[0], v[2], v[3]], [c0, c1, c1]);
}

// The inset panels replace selected quads between the two bevels.
fn extrude(m: &mut Mesh, f: &Frame, p: &Pad<'_>) {
    let n = p.body.len();
    let [x0, x1, x2, x3] = p.xs;
    for i in 0..n {
        let j = (i + 1) % n;
        let (ay, az) = p.body[i];
        let (by, bz) = p.body[j];
        let (cay, caz) = p.bevel[i];
        let (cby, cbz) = p.bevel[j];

        let (b1a, b1b) = (f.p(x1, ay, az), f.p(x1, by, bz));
        let (b2a, b2b) = (f.p(x2, ay, az), f.p(x2, by, bz));
        let (e0a, e0b) = (f.p(x0, cay, caz), f.p(x0, cby, cbz));
        let (e3a, e3b) = (f.p(x3, cay, caz), f.p(x3, cby, cbz));

        quad(m, e0a, b1a, b1b, e0b, p.bevel_cols[i]);
        if (p.skip_body & (1u8 << i)) == 0 {
            quad(m, b1a, b2a, b2b, b1b, p.body_cols[i]);
        }
        quad(m, b2a, e3a, e3b, b2b, p.bevel_cols[i]);
    }
    let (y0, z0) = p.bevel[0];
    let (l0, r0) = (f.p(x0, y0, z0), f.p(x3, y0, z0));
    for w in p.bevel[1..].windows(2) {
        let [(y1, z1), (y2, z2)] = [w[0], w[1]];
        m.tri(l0, f.p(x0, y1, z1), f.p(x0, y2, z2), p.cap_col);
        m.tri(r0, f.p(x3, y2, z2), f.p(x3, y1, z1), p.cap_col);
    }
}

// Inlay the piping at seat height to preserve thigh contact.
fn draw_seat_top(m: &mut Mesh, f: &Frame, x1: f64, x2: f64) {
    let (zb, zf) = (0.212, -0.198);
    let (ix1, ix2, izb, izf) = (x1 + 0.024, x2 - 0.024, zb - 0.024, zf + 0.022);
    let (o_lb, o_rb) = (f.p(x1, 0.0, zb), f.p(x2, 0.0, zb));
    let (o_lf, o_rf) = (f.p(x1, 0.0, zf), f.p(x2, 0.0, zf));
    let (i_lb, i_rb) = (f.p(ix1, 0.0, izb), f.p(ix2, 0.0, izb));
    let (i_lf, i_rf) = (f.p(ix1, 0.0, izf), f.p(ix2, 0.0, izf));

    quad(m, o_lb, i_lb, i_lf, o_lf, TRIM_RED);
    quad(m, i_rb, o_rb, o_rf, i_rf, TRIM_RED);
    quad(m, o_lb, o_rb, i_rb, i_lb, TRIM_RED);
    quad(m, i_lf, i_rf, o_rf, o_lf, VINYL_TOP);
    tinted_quad(m, [i_lb, i_rb, i_rf, i_lf], VINYL_MID, VINYL_TOP);
}

// Contoured backrest vinyl face with a recessed horizontal lumbar seam and red inset piping.
fn draw_back_front(m: &mut Mesh, f: &Frame, x1: f64, x2: f64) {
    let l0 = f.p(x1, 0.684, 0.2600);
    let r0 = f.p(x2, 0.684, 0.2600);
    let l1 = f.p(x1, 0.455, 0.2391);
    let r1 = f.p(x2, 0.455, 0.2391);
    let l2 = f.p(x1, 0.438, 0.2500);
    let r2 = f.p(x2, 0.438, 0.2500);
    let l3 = f.p(x1, 0.416, 0.2355);
    let r3 = f.p(x2, 0.416, 0.2355);
    let l4 = f.p(x1, 0.126, 0.2090);
    let r4 = f.p(x2, 0.126, 0.2090);

    tinted_quad(m, [l0, r0, r1, l1], VINYL_TOP, VINYL_MID);
    quad(m, l1, r1, r2, l2, SEAM_DARK);
    quad(m, l2, r2, r3, l3, TRIM_RED);
    tinted_quad(m, [l3, r3, r4, l4], VINYL_TOP, VINYL_LO);
    m.tri(l1, l2, l3, SEAM_DARK);
    m.tri(r1, r3, r2, SEAM_DARK);
}

// Recessed handhold in the shell.
fn draw_back_rear(m: &mut Mesh, f: &Frame, x1: f64, x2: f64) {
    let rpt = |x: f64, t: f64, depth: f64| f.p(x, 0.105 + 0.610 * t, 0.300 + 0.050 * t - depth);
    let xm = 0.5 * (x1 + x2);
    let (gx0, gx1, ix0, ix1) = (xm - 0.22, xm + 0.22, xm - 0.195, xm + 0.195);
    let (tb, tt, itb, itt, depth) = (0.62, 0.84, 0.656, 0.804, 0.022);

    let (o_lb, o_rb) = (rpt(x1, 0.0, 0.0), rpt(x2, 0.0, 0.0));
    let (o_lt, o_rt) = (rpt(x1, 1.0, 0.0), rpt(x2, 1.0, 0.0));
    let (g_lb, g_rb) = (rpt(gx0, tb, 0.0), rpt(gx1, tb, 0.0));
    let (g_lt, g_rt) = (rpt(gx0, tt, 0.0), rpt(gx1, tt, 0.0));
    let (i_lb, i_rb) = (rpt(ix0, itb, depth), rpt(ix1, itb, depth));
    let (i_lt, i_rt) = (rpt(ix0, itt, depth), rpt(ix1, itt, depth));

    let (c0, c1) = (SHELL_LO, SHELL_HI);
    let cb = lerp3(c0, c1, 0.62);
    let ct = lerp3(c0, c1, 0.84);

    tinted_quad(m, [o_lb, o_rb, g_rb, g_lb], c0, cb);
    tinted_quad(m, [g_lt, g_rt, o_rt, o_lt], ct, c1);
    m.tinted_tri([o_lb, g_lb, g_lt], [c0, cb, ct]);
    m.tinted_tri([o_lb, g_lt, o_lt], [c0, ct, c1]);
    m.tinted_tri([g_rb, o_rb, o_rt], [cb, c0, c1]);
    m.tinted_tri([g_rb, o_rt, g_rt], [cb, c1, ct]);

    quad(m, g_lb, g_rb, i_rb, i_lb, SHELL_HI);
    quad(m, i_lt, i_rt, g_rt, g_lt, SHELL_DARK);
    quad(m, g_lb, i_lb, i_lt, g_lt, SHELL_MID);
    quad(m, i_rb, g_rb, g_rt, i_rt, SHELL_MID);
    quad(m, i_lb, i_rb, i_rt, i_lt, GRIP_RECESS);
}

// Keep the two seat centrelines aligned with the riders.
pub(super) fn draw(m: &mut Mesh, f: &Frame) {
    for side in [-1.0, 1.0] {
        let sxs = span(side, 0.025, 0.058, 0.902, 0.945);
        extrude(m, f, &Pad {
            xs: sxs,
            body: &SEAT_BODY,
            bevel: &SEAT_BEVEL,
            body_cols: &SEAT_BODY_COLS,
            bevel_cols: &SEAT_BEVEL_COLS,
            cap_col: VINYL_LO,
            skip_body: 1,
        });
        draw_seat_top(m, f, sxs[1], sxs[2]);

        let bxs = span(side, 0.028, 0.062, 0.903, 0.945);
        extrude(m, f, &Pad {
            xs: bxs,
            body: &BACK_BODY,
            bevel: &BACK_BEVEL,
            body_cols: &BACK_BODY_COLS,
            bevel_cols: &BACK_BEVEL_COLS,
            cap_col: SHELL_MID,
            skip_body: (1 << 2) | (1 << 4),
        });
        draw_back_front(m, f, bxs[1], bxs[2]);
        draw_back_rear(m, f, bxs[1], bxs[2]);
    }
}
