#![allow(clippy::too_many_arguments)] // local mesh primitives take bounds on three axes
use super::{Mesh, Frame, quad, beam, fbox};

type P3 = (f64, f64, f64);
type Rgb = [f32; 3];

const TAU: f64 = core::f64::consts::TAU;
const RED: Rgb = [0.66, 0.016, 0.014];
const RED_DK: Rgb = [0.36, 0.010, 0.009];
const SAFFRON: Rgb = [0.88, 0.44, 0.016];
const SAFFRON_DK: Rgb = [0.54, 0.24, 0.009];
const WHITE: Rgb = [0.82, 0.84, 0.86];
const CHARCOAL: Rgb = [0.036, 0.039, 0.044];
const RUBBER: Rgb = [0.016, 0.017, 0.019];
const STEEL: Rgb = [0.16, 0.17, 0.19];
const ALLOY: Rgb = [0.44, 0.47, 0.52];
const CHROME: Rgb = [0.74, 0.78, 0.82];
const GLASS: Rgb = [0.024, 0.052, 0.082];
const LED_W: Rgb = [0.96, 0.95, 0.88];
const TAIL_R: Rgb = [0.92, 0.03, 0.015];
const AMBER: Rgb = [0.82, 0.26, 0.012];

fn q(m: &mut Mesh, f: &Frame, a: P3, b: P3, c: P3, d: P3, rgb: Rgb) {
    quad(m, f.p(a.0, a.1, a.2), f.p(b.0, b.1, b.2), f.p(c.0, c.1, c.2), f.p(d.0, d.1, d.2), rgb);
}

fn seg(m: &mut Mesh, f: &Frame, a: P3, b: P3, r: f64, rgb: Rgb) {
    beam(m, f.p(a.0, a.1, a.2), f.p(b.0, b.1, b.2), r, rgb);
}

fn hose(m: &mut Mesh, f: &Frame, p0: P3, p1: P3, p2: P3, r: f64) {
    let mut prev = p0;
    for i in 1..=3 {
        let t = i as f64 / 3.0;
        let u = 1.0 - t;
        let cur = (
            u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
            u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
            u * u * p0.2 + 2.0 * u * t * p1.2 + t * t * p2.2,
        );
        seg(m, f, prev, cur, r, RUBBER);
        prev = cur;
    }
}

fn oct_ring(z: f64, yb: f64, ym: f64, yt: f64, yr: f64, xb: f64, xm: f64, xr: f64) -> [P3; 8] {
    [
        (-xb, yb, z), (-xm, ym, z), (-xm, yt, z), (-xr, yr, z),
        ( xr, yr, z), ( xm, yt, z), ( xm, ym, z), ( xb, yb, z),
    ]
}

fn loft<const N: usize>(m: &mut Mesh, f: &Frame, rings: &[[P3; N]], cap0: bool, cap1: bool, rgb: Rgb) {
    for r in 0..rings.len() - 1 {
        for i in 0..N {
            let j = (i + 1) % N;
            q(m, f, rings[r][i], rings[r + 1][i], rings[r + 1][j], rings[r][j], rgb);
        }
    }
    let cap = |m: &mut Mesh, ring: &[P3; N], flip: bool| {
        let inv = 1.0 / N as f64;
        let (mut cx, mut cy, mut cz) = (0.0, 0.0, 0.0);
        for p in ring { cx += p.0 * inv; cy += p.1 * inv; cz += p.2 * inv; }
        let c = f.p(cx, cy, cz);
        for i in 0..N {
            let (a, b) = (ring[i], ring[(i + 1) % N]);
            let (va, vb) = (f.p(a.0, a.1, a.2), f.p(b.0, b.1, b.2));
            if flip { m.tri(c, vb, va, rgb); } else { m.tri(c, va, vb, rgb); }
        }
    };
    if cap0 { cap(m, &rings[0], false); }
    if cap1 { cap(m, &rings[rings.len() - 1], true); }
}

fn cyl_x(
    m: &mut Mesh, f: &Frame, x0: f64, x1: f64, cy: f64, cz: f64, r: f64,
    n: usize, phase: f64, tire: Rgb, hub: Rgb, spoke: bool,
) {
    let (c0, c1) = (f.p(x0, cy, cz), f.p(x1, cy, cz));
    for i in 0..n {
        let a0 = phase + TAU * i as f64 / n as f64;
        let a1 = phase + TAU * (i + 1) as f64 / n as f64;
        let (y0, z0) = (cy + r * a0.sin(), cz + r * a0.cos());
        let (y1, z1) = (cy + r * a1.sin(), cz + r * a1.cos());
        q(m, f, (x0, y0, z0), (x1, y0, z0), (x1, y1, z1), (x0, y1, z1), tire);
        let col = if spoke && i % 2 == 0 { ALLOY } else { hub };
        m.tri(c0, f.p(x0, y0, z0), f.p(x0, y1, z1), col);
        m.tri(c1, f.p(x1, y1, z1), f.p(x1, y0, z0), col);
    }
    if spoke {
        let (s, c) = (phase.sin() * r * 0.72, phase.cos() * r * 0.72);
        let xh = if x0.abs() > x1.abs() { x0 - 0.012 } else { x1 + 0.012 };
        seg(m, f, (xh, cy - s, cz - c), (xh, cy + s, cz + c), 0.022, STEEL);
    }
}

fn cyl_y(m: &mut Mesh, f: &Frame, cx: f64, cz: f64, y0: f64, y1: f64, r0: f64, r1: f64, n: usize, rgb: Rgb) {
    let ct = f.p(cx, y1, cz);
    for i in 0..n {
        let a0 = TAU * i as f64 / n as f64;
        let a1 = TAU * (i + 1) as f64 / n as f64;
        let (ca0, sa0, ca1, sa1) = (a0.cos(), a0.sin(), a1.cos(), a1.sin());
        q(
            m, f,
            (cx + r0 * ca0, y0, cz + r0 * sa0), (cx + r1 * ca0, y1, cz + r1 * sa0),
            (cx + r1 * ca1, y1, cz + r1 * sa1), (cx + r0 * ca1, y0, cz + r0 * sa1),
            rgb,
        );
        m.tri(ct, f.p(cx + r1 * ca1, y1, cz + r1 * sa1), f.p(cx + r1 * ca0, y1, cz + r1 * sa0), rgb);
    }
}

fn side_quad(m: &mut Mesh, f: &Frame, s: f64, xb: f64, yb: f64, xt: f64, yt: f64, z0: f64, z1: f64, rgb: Rgb) {
    if s > 0.0 {
        q(m, f, (xb, yb, z1), (xb, yb, z0), (xt, yt, z0), (xt, yt, z1), rgb);
    } else {
        q(m, f, (-xb, yb, z0), (-xb, yb, z1), (-xt, yt, z1), (-xt, yt, z0), rgb);
    }
}

fn tracks_and_chassis(m: &mut Mesh, f: &Frame, travel: f64, accent: Rgb) {
    const N: usize = 19;
    let mut pts = [(0.0_f64, 0.0_f64); N];
    pts[0] = (-2.10, 0.89); pts[1] = (0.0, 0.89); pts[2] = (2.06, 0.89);
    for (k, &deg) in [62.0_f64, 30.0, 0.0, -30.0, -56.0, -76.0].iter().enumerate() {
        let a = deg.to_radians();
        pts[3 + k] = (2.06 + 0.34 * a.cos(), 0.55 + 0.34 * a.sin());
    }
    pts[9] = (1.42, 0.048); pts[10] = (0.48, 0.048); pts[11] = (-0.48, 0.048); pts[12] = (-1.42, 0.048);
    for (k, &deg) in [-104.0_f64, -124.0, -150.0, -180.0, -210.0, -242.0].iter().enumerate() {
        let a = deg.to_radians();
        pts[13 + k] = (-2.10 + 0.35 * a.cos(), 0.54 + 0.35 * a.sin());
    }
    let mut cum = [0.0_f64; N + 1];
    let mut nrm = [(0.0_f64, 0.0_f64); N];
    for k in 0..N {
        let (p0, p1) = (pts[k], pts[(k + 1) % N]);
        let (dz, dy) = (p1.0 - p0.0, p1.1 - p0.1);
        let len = (dz * dz + dy * dy).sqrt();
        cum[k + 1] = cum[k] + len;
        let (nz, ny) = (-dy / len, dz / len);
        nrm[k].0 += nz; nrm[k].1 += ny;
        nrm[(k + 1) % N].0 += nz; nrm[(k + 1) % N].1 += ny;
    }
    for v in &mut nrm {
        let l = (v.0 * v.0 + v.1 * v.1).sqrt().max(1e-9);
        v.0 /= l; v.1 /= l;
    }
    let perim = cum[N];

    for side in [-1.0_f64, 1.0] {
        let xc = side * 1.18;
        let (tx0, tx1) = ((side * 0.62).min(side * 1.74), (side * 0.62).max(side * 1.74));
        for &(bo, bi) in &[(-0.44, -0.20), (0.20, 0.44)] {
            let (xa, xb) = (xc + bo, xc + bi);
            for k in 0..N {
                let k1 = (k + 1) % N;
                let o0 = (pts[k].0 + nrm[k].0 * 0.013, pts[k].1 + nrm[k].1 * 0.013);
                let o1 = (pts[k1].0 + nrm[k1].0 * 0.013, pts[k1].1 + nrm[k1].1 * 0.013);
                let i0 = (pts[k].0 - nrm[k].0 * 0.013, pts[k].1 - nrm[k].1 * 0.013);
                let i1 = (pts[k1].0 - nrm[k1].0 * 0.013, pts[k1].1 - nrm[k1].1 * 0.013);
                q(m, f, (xa, o1.1, o1.0), (xb, o1.1, o1.0), (xb, o0.1, o0.0), (xa, o0.1, o0.0), RUBBER);
                q(m, f, (xa, i0.1, i0.0), (xb, i0.1, i0.0), (xb, i1.1, i1.0), (xa, i1.1, i1.0), RUBBER);
            }
        }
        let step = perim / 30.0;
        for i in 0..30 {
            let s = (i as f64 * step + travel).rem_euclid(perim);
            let mut k = N - 1;
            for j in 0..N { if s >= cum[j] && s <= cum[j + 1] { k = j; break; } }
            let (p0, p1) = (pts[k], pts[(k + 1) % N]);
            let (dz, dy) = (p1.0 - p0.0, p1.1 - p0.1);
            let len = (cum[k + 1] - cum[k]).max(1e-9);
            let t = (s - cum[k]) / len;
            let (cz, cy) = (p0.0 + dz * t, p0.1 + dy * t);
            let (tz, ty) = (dz / len, dy / len);
            let (nz, ny) = (-ty, tz);
            let (pf, pb) = ((cz + tz * 0.036, cy + ty * 0.036), (cz - tz * 0.036, cy - ty * 0.036));
            let pt = (cz + nz * 0.046, cy + ny * 0.046);
            let c_a = if i % 5 == 0 { CHROME } else { ALLOY };
            let c_b = if i % 5 == 0 { ALLOY } else { STEEL };
            q(m, f, (tx0, pf.1, pf.0), (tx1, pf.1, pf.0), (tx1, pt.1, pt.0), (tx0, pt.1, pt.0), c_a);
            q(m, f, (tx0, pt.1, pt.0), (tx1, pt.1, pt.0), (tx1, pb.1, pb.0), (tx0, pb.1, pb.0), c_b);
            m.tri(f.p(tx1, pf.1, pf.0), f.p(tx1, pb.1, pb.0), f.p(tx1, pt.1, pt.0), STEEL);
            m.tri(f.p(tx0, pf.1, pf.0), f.p(tx0, pt.1, pt.0), f.p(tx0, pb.1, pb.0), STEEL);
        }
        for &wz in &[-1.35, -0.45, 0.45, 1.35] {
            cyl_x(m, f, xc - 0.14, xc + 0.14, 0.36, wz, 0.30, 10, -travel / 0.30, RUBBER, accent, true);
            seg(m, f, (xc, 0.56, wz + 0.14), (xc, 0.36, wz), 0.045, STEEL);
        }
        cyl_x(m, f, xc - 0.15, xc + 0.15, 0.55, 2.06, 0.32, 10, -travel / 0.32, RUBBER, accent, true);
        cyl_x(m, f, xc - 0.17, xc + 0.17, 0.54, -2.10, 0.33, 10, -travel / 0.33, STEEL, CHARCOAL, true);
        for &rz in &[-0.82, 0.82] {
            cyl_x(m, f, xc - 0.12, xc + 0.12, 0.77, rz, 0.10, 8, -travel / 0.10, RUBBER, STEEL, false);
        }
        fbox(m, f, xc - 0.09, xc + 0.09, 0.49, 0.65, -1.95, 1.88, CHARCOAL, true);
        seg(m, f, (side * 0.56, 0.58, -1.55), (xc, 0.58, -1.55), 0.06, STEEL);
        seg(m, f, (side * 0.56, 0.58, 1.55), (xc, 0.58, 1.55), 0.06, STEEL);
    }
    let tub = [
        oct_ring(-2.22, 0.62, 0.72, 0.94, 0.97, 0.48, 0.58, 0.58),
        oct_ring(-1.82, 0.42, 0.52, 0.94, 0.97, 0.54, 0.60, 0.60),
        oct_ring( 1.78, 0.42, 0.52, 0.94, 0.97, 0.54, 0.60, 0.60),
        oct_ring( 2.18, 0.64, 0.74, 0.94, 0.97, 0.48, 0.58, 0.58),
    ];
    loft(m, f, &tub, true, true, CHARCOAL);
}

fn cab(m: &mut Mesh, f: &Frame, main: Rgb, dark: Rgb, w_mid: f64, beacon_z: f64, time: f64) {
    let w_top = w_mid - 0.18;
    let body = [
        oct_ring(0.28, 0.97, 1.50, 2.38, 2.54, w_mid - 0.08, w_mid, w_top),
        oct_ring(1.56, 0.97, 1.50, 2.38, 2.54, w_mid - 0.08, w_mid, w_top),
        oct_ring(1.94, 0.97, 1.44, 1.46, 1.48, w_mid - 0.16, w_mid - 0.08, w_mid - 0.14),
        oct_ring(2.18, 1.00, 1.16, 1.32, 1.38, w_mid - 0.28, w_mid - 0.20, w_mid - 0.28),
    ];
    loft(m, f, &body, true, true, main);
    let wr = w_mid - 0.16;
    q(m, f, (-wr, 1.52, 1.93), (wr, 1.52, 1.93), (w_top - 0.04, 2.36, 1.60), (-w_top + 0.04, 2.36, 1.60), GLASS);
    for s in [-1.0_f64, 1.0] {
        side_quad(m, f, s, w_mid + 0.008, 1.54, w_top + 0.014, 2.34, 0.56, 1.46, GLASS);
        side_quad(m, f, s, w_mid + 0.006, 1.36, w_mid + 0.006, 1.47, 0.34, 1.80, WHITE);
        side_quad(m, f, s, w_mid + 0.007, 1.27, w_mid + 0.007, 1.36, 0.34, 1.80, CHARCOAL);
        seg(m, f, (s * (w_mid - 0.02), 2.26, 1.50), (s * (w_mid + 0.22), 2.18, 1.56), 0.016, CHARCOAL);
        seg(m, f, (s * (w_mid - 0.02), 1.62, 1.54), (s * (w_mid + 0.22), 1.84, 1.56), 0.016, CHARCOAL);
        fbox(m, f, s * (w_mid + 0.22) - 0.025, s * (w_mid + 0.22) + 0.025, 1.82, 2.20, 1.52, 1.59, CHARCOAL, true);
        fbox(m, f, s * 0.56 - 0.13, s * 0.56 + 0.13, 1.16, 1.28, 2.15, 2.20, LED_W, true);
        seg(m, f, (s * (w_mid - 0.06), 1.52, 1.94), (s * (w_mid - 0.18), 2.38, 1.60), 0.020, CHARCOAL);
    }
    fbox(m, f, -0.34, 0.34, 1.06, 1.28, 2.16, 2.20, CHARCOAL, true);
    fbox(m, f, -w_top, w_top, 2.44, 2.55, 1.56, 1.76, dark, true);
    for &lx in &[-0.62, -0.22, 0.22, 0.62] {
        fbox(m, f, lx - 0.11, lx + 0.11, 2.46, 2.53, 1.74, 1.79, LED_W, true);
    }
    seg(m, f, (-0.32, 1.52, 1.94), (-0.08, 2.02, 1.74), 0.012, CHARCOAL);
    seg(m, f, ( 0.32, 1.52, 1.94), ( 0.52, 2.02, 1.74), 0.012, CHARCOAL);
    let cyc = time * 1.8 - (time * 1.8).floor();
    let flash = if cyc < 0.12 || (cyc > 0.22 && cyc < 0.34) { 1.0_f32 } else { 0.0 };
    let bcol = [0.28 + 0.72 * flash, 0.08 + 0.36 * flash, 0.005 + 0.03 * flash];
    cyl_y(m, f, 0.0, beacon_z, 2.54, 2.61, 0.085, 0.08, 8, CHARCOAL);
    cyl_y(m, f, 0.0, beacon_z, 2.61, 2.80, 0.075, 0.058, 10, bcol);
    let ba = time * 9.0;
    let (bs, bc) = (ba.sin() * 0.082, ba.cos() * 0.082);
    q(m, f, (-bc, 2.63, beacon_z - bs), (bc, 2.63, beacon_z + bs), (bc, 2.77, beacon_z + bs), (-bc, 2.77, beacon_z - bs), LED_W);
    for s in [-1.0_f64, 1.0] {
        seg(m, f, (s * 0.13, 2.54, beacon_z), (s * 0.11, 2.85, beacon_z), 0.012, CHARCOAL);
    }
    seg(m, f, (-0.11, 2.85, beacon_z), (0.11, 2.85, beacon_z), 0.012, CHARCOAL);
}

fn front_blade(m: &mut Mesh, f: &Frame, time: f64) {
    let lift = 0.012 * (time * 1.4).sin();
    let stations = [(-2.25, 0.30), (-1.35, 0.04), (0.0, 0.0), (1.35, 0.04), (2.25, 0.30)];
    let mut rings = [[(0.0, 0.0, 0.0); 6]; 5];
    let y0 = 0.03 + lift;
    for (i, &(x, zo)) in stations.iter().enumerate() {
        rings[i] = [
            (x, y0,        3.38 + zo), (x, y0 + 0.42, 3.145 + zo), (x, y0 + 0.96, 3.34 + zo),
            (x, y0 + 1.00, 3.24 + zo), (x, y0 + 0.44, 3.02 + zo), (x, y0 + 0.04, 3.26 + zo),
        ];
    }
    loft(m, f, &rings, true, true, RED);
    for i in 0..4 {
        let (x0, z0) = stations[i];
        let (x1, z1) = stations[i + 1];
        q(m, f, (x0, y0, 3.39 + z0), (x1, y0, 3.39 + z1), (x1, y0 + 0.12, 3.33 + z1), (x0, y0 + 0.12, 3.33 + z0), STEEL);
        seg(m, f, (x0, y0 + 1.24, 3.30 + z0), (x1, y0 + 1.24, 3.30 + z1), 0.022, CHARCOAL);
    }
    for &gx in &[-1.95_f64, -1.35, -0.68, 0.0, 0.68, 1.35, 1.95] {
        let zo = if gx.abs() > 1.35 { 0.20 } else { 0.02 };
        seg(m, f, (gx, y0 + 0.98, 3.29 + zo), (gx, y0 + 1.24, 3.30 + zo), 0.015, CHARCOAL);
    }
    fbox(m, f, -0.32, 0.32, 0.36 + lift, 0.78 + lift, 2.74, 3.04, CHARCOAL, true);
    for s in [-1.0_f64, 1.0] {
        seg(m, f, (s * 0.46, 0.56, 2.02), (s * 0.24, 0.52 + lift, 2.86), 0.052, CHARCOAL);
        seg(m, f, (s * 0.42, 1.06, 2.12), (s * 0.24, 0.88 + lift, 2.52), 0.042, CHARCOAL);
        seg(m, f, (s * 0.24, 0.88 + lift, 2.52), (s * 0.24, 0.70 + lift, 2.94), 0.026, CHROME);
        seg(m, f, (s * 0.30, 0.56 + lift, 2.88), (s * 1.45, 0.54 + lift, 3.06), 0.036, CHARCOAL);
        hose(m, f, (s * 0.22, 1.00, 2.16), (s * 0.26, 1.28, 2.58), (s * 0.18, 0.74 + lift, 2.88), 0.018);
    }
}

fn groomer_rear_and_tiller(m: &mut Mesh, f: &Frame, travel: f64, time: f64) {
    let deck = [
        oct_ring(-1.98, 0.97, 1.12, 1.62, 1.72, 0.76, 0.82, 0.66),
        oct_ring(-1.35, 0.97, 1.12, 1.76, 1.88, 0.82, 0.88, 0.72),
        oct_ring( 0.28, 0.97, 1.12, 1.78, 1.90, 0.84, 0.90, 0.74),
    ];
    loft(m, f, &deck, true, true, RED);
    fbox(m, f, -1.16, 1.16, 0.97, 1.03, -2.02, 0.28, CHARCOAL, true);
    for s in [-1.0_f64, 1.0] {
        side_quad(m, f, s, 0.89, 1.22, 0.89, 1.34, -1.86, 0.12, WHITE);
        for k in 0..4 {
            let lz = -1.62 + k as f64 * 0.42;
            side_quad(m, f, s, 0.895, 1.40, 0.895, 1.68, lz, lz + 0.26, CHARCOAL);
        }
        seg(m, f, (s * 0.86, 1.88, 0.22), (s * 0.86, 2.48, 0.22), 0.028, CHARCOAL);
        fbox(m, f, s * 0.64 - 0.09, s * 0.64 + 0.09, 2.40, 2.48, 0.14, 0.20, LED_W, true);
        fbox(m, f, s * 0.78 - 0.14, s * 0.78 + 0.14, 1.06, 1.18, -2.04, -1.98, TAIL_R, true);
    }
    seg(m, f, (-0.86, 2.48, 0.22), (0.86, 2.48, 0.22), 0.028, CHARCOAL);
    cyl_y(m, f, -0.58, 0.02, 1.86, 2.66, 0.068, 0.062, 8, STEEL);
    seg(m, f, (-0.58, 2.64, 0.02), (-0.64, 2.76, -0.10), 0.055, CHROME);
    cyl_y(m, f,  0.58, 0.04, 1.86, 2.44, 0.075, 0.095, 8, CHARCOAL);
    fbox(m, f, -0.34, 0.34, 1.16, 1.40, -2.10, -1.96, STEEL, true);

    let t_stations = [-2.16, -1.52, 1.52, 2.16];
    let mut trings = [[(0.0, 0.0, 0.0); 6]; 4];
    for (i, &x) in t_stations.iter().enumerate() {
        let h = if i == 0 || i == 3 { 0.56 } else { 0.68 };
        trings[i] = [
            (x, 0.24, -2.66), (x, h, -2.74), (x, h, -3.145),
            (x, 0.34, -3.32), (x, 0.24, -3.26), (x, 0.24, -2.72),
        ];
    }
    loft(m, f, &trings, true, true, RED);
    for k in 0..6 {
        let x0 = -1.92 + k as f64 * 0.66;
        q(m, f, (x0 + 0.34, 0.42, -3.28), (x0, 0.42, -3.28), (x0 + 0.06, 0.60, -3.19), (x0 + 0.40, 0.60, -3.19), WHITE);
    }
    let spin = -(time * 14.0 + travel * 4.0);
    cyl_x(m, f, -2.08, 2.08, 0.21, -2.96, 0.13, 8, spin, CHARCOAL, STEEL, false);
    for i in 0..12 {
        let x = -1.90 + i as f64 * 0.345;
        let a = spin + i as f64 * 0.8;
        let (dy, dz) = (a.sin() * 0.18, a.cos() * 0.18);
        seg(m, f, (x, 0.21 - dy, -2.96 - dz), (x, 0.21 + dy, -2.96 + dz), 0.022, ALLOY);
    }
    q(m, f, (2.12, 0.03, -3.72), (-2.12, 0.03, -3.72), (-2.12, 0.30, -3.30), (2.12, 0.30, -3.30), RUBBER);
    for &rx in &[-1.65, 0.0, 1.65] {
        fbox(m, f, rx - 0.07, rx + 0.07, 0.14, 0.34, -3.62, -3.26, RED_DK, true);
    }
    for s in [-1.0_f64, 1.0] {
        fbox(m, f, s * 2.26 - 0.10, s * 2.26 + 0.10, 0.04, 0.38, -3.56, -2.76, CHARCOAL, true);
        seg(m, f, (s * 0.44, 0.68, -2.02), (s * 0.56, 0.46, -2.74), 0.048, CHARCOAL);
        seg(m, f, (s * 0.36, 1.18, -2.04), (s * 0.44, 0.86, -2.42), 0.040, CHARCOAL);
        seg(m, f, (s * 0.44, 0.86, -2.42), (s * 0.52, 0.58, -2.76), 0.024, CHROME);
        hose(m, f, (s * 0.20, 1.28, -2.08), (s * 0.34, 1.38, -2.54), (s * 0.48, 0.64, -2.84), 0.018);
        hose(m, f, (s * 0.10, 1.22, -2.08), (s * 0.88, 1.12, -2.48), (s * 1.12, 0.64, -2.86), 0.017);
    }
}

fn passenger_bus_body(m: &mut Mesh, f: &Frame) {
    let hull = [
        oct_ring(-2.24, 0.97, 1.56, 2.38, 2.56, 1.12, 1.24, 1.00),
        oct_ring(-1.90, 0.97, 1.56, 2.38, 2.56, 1.16, 1.26, 1.02),
        oct_ring( 0.34, 0.97, 1.56, 2.38, 2.56, 1.14, 1.24, 1.00),
    ];
    loft(m, f, &hull, true, true, SAFFRON);
    fbox(m, f, -1.04, 1.04, 0.97, 1.16, 2.14, 2.32, CHARCOAL, true);
    for s in [-1.0_f64, 1.0] {
        fbox(m, f, s * 0.72 - 0.08, s * 0.72 + 0.08, 1.02, 1.12, 2.30, 2.35, AMBER, true);
        side_quad(m, f, s, 1.18, 0.98, 1.255, 1.20, -2.18, 0.32, CHARCOAL);
        side_quad(m, f, s, 1.266, 1.38, 1.266, 1.49, -2.20, 0.32, WHITE);
        side_quad(m, f, s, 1.267, 1.29, 1.267, 1.38, -2.20, 0.32, CHARCOAL);
        for k in 0..4 {
            let z0 = -2.06 + k as f64 * 0.58;
            side_quad(m, f, s, 1.258, 1.62, 1.045, 2.30, z0, z0 + 0.46, GLASS);
            side_quad(m, f, s, 1.252, 1.58, 1.036, 2.33, z0 - 0.02, z0 + 0.48, CHARCOAL);
        }
        seg(m, f, (s * 0.94, 2.64, -2.14), (s * 0.94, 2.64, 0.24), 0.022, CHARCOAL);
        for &pz in &[-2.04, -0.95, 0.14] {
            seg(m, f, (s * 0.94, 2.55, pz), (s * 0.94, 2.64, pz), 0.020, CHARCOAL);
        }
        fbox(m, f, s * 0.92 - 0.16, s * 0.92 + 0.16, 1.02, 1.14, -2.28, -2.22, TAIL_R, true);
        fbox(m, f, s * 0.64 - 0.10, s * 0.64 + 0.10, 2.42, 2.50, -2.29, -2.23, LED_W, true);
    }
    side_quad(m, f, 1.0, 1.268, 1.00, 1.268, 1.56, -0.32, 0.24, SAFFRON_DK);
    fbox(m, f, -0.94, 0.94, 2.55, 2.60, -2.18, 0.30, WHITE, true);
    fbox(m, f, -0.58, 0.58, 2.58, 2.74, -1.24, -0.26, CHARCOAL, true);
    q(m, f, ( 0.42, 1.02, -2.25), (-0.42, 1.02, -2.25), (-0.42, 2.34, -2.25), ( 0.42, 2.34, -2.25), CHARCOAL);
    q(m, f, ( 0.38, 1.06, -2.26), (-0.38, 1.06, -2.26), (-0.38, 2.30, -2.26), ( 0.38, 2.30, -2.26), SAFFRON_DK);
    q(m, f, ( 0.30, 1.62, -2.27), (-0.30, 1.62, -2.27), (-0.30, 2.20, -2.27), ( 0.30, 2.20, -2.27), GLASS);
    fbox(m, f, -0.34, 0.34, 0.48, 0.54, -2.44, -2.24, STEEL, true);
    fbox(m, f, -0.34, 0.34, 0.76, 0.82, -2.44, -2.24, STEEL, true);
    for s in [-1.0_f64, 1.0] {
        seg(m, f, (s * 0.34, 0.48, -2.38), (s * 0.34, 0.98, -2.26), 0.018, CHARCOAL);
        let (rx0, rx1) = ((s * 0.48).min(s * 1.14), (s * 0.48).max(s * 1.14));
        fbox(m, f, rx0, rx1, 1.00, 1.18, -2.56, -2.26, CHARCOAL, true);
        seg(m, f, (rx0, 1.92, -2.54), (rx1, 1.92, -2.54), 0.022, STEEL);
        seg(m, f, (rx0, 1.92, -2.24), (rx0, 1.92, -2.54), 0.020, STEEL);
        seg(m, f, (rx1, 1.92, -2.24), (rx1, 1.92, -2.54), 0.020, STEEL);
        let palette: [Rgb; 6] = [
            [0.04, 0.18, 0.74], RED, [0.03, 0.50, 0.34], [0.88, 0.24, 0.01], [0.22, 0.64, 0.04], WHITE,
        ];
        for (i, &scol) in palette.iter().enumerate() {
            let sx = rx0 + 0.065 + i as f64 * 0.106;
            let w = 0.036;
            q(m, f, (sx + w, 1.08, -2.44), (sx - w, 1.08, -2.44), (sx - w, 2.48, -2.49), (sx + w, 2.48, -2.49), scol);
            q(m, f, (sx - w, 1.08, -2.41), (sx + w, 1.08, -2.41), (sx + w, 2.48, -2.46), (sx - w, 2.48, -2.46), CHARCOAL);
            q(m, f, (sx + w, 2.48, -2.49), (sx - w, 2.48, -2.49), (sx - w * 0.6, 2.70, -2.58), (sx + w * 0.6, 2.70, -2.58), scol);
            q(m, f, (sx - w, 2.48, -2.46), (sx + w, 2.48, -2.46), (sx + w * 0.6, 2.70, -2.55), (sx - w * 0.6, 2.70, -2.55), CHARCOAL);
            q(m, f, (sx + w, 1.62, -2.47), (sx - w, 1.62, -2.47), (sx - w, 1.86, -2.48), (sx + w, 1.86, -2.48), CHARCOAL);
        }
    }
}

pub(super) fn cat(m: &mut Mesh, f: &Frame, bus: bool, blade: bool, travel: f64, time: f64) {
    let (main, dark) = if bus { (SAFFRON, SAFFRON_DK) } else { (RED, RED_DK) };
    tracks_and_chassis(m, f, travel, main);
    cab(m, f, main, dark, if bus { 1.18 } else { 1.08 }, if bus { 1.38 } else { 0.96 }, time);
    if bus {
        passenger_bus_body(m, f);
    } else {
        groomer_rear_and_tiller(m, f, travel, time);
        if blade { front_blade(m, f, time); }
    }
}
