#![allow(clippy::too_many_arguments)] // local mesh primitives take bounds on three axes
use super::{Mesh, Frame, quad, beam, fbox};
use super::super::{Seat,height,motor::Saddle};
mod driver;
#[cfg(test)]
mod tests;
use driver::{Driver,handle};

pub(super) fn camera(s:&Seat,aspect:f64)->guns_render::Camera {driver::camera(s,aspect)}

const TAU: f64 = core::f64::consts::TAU;
type P3 = [f64; 3];
type Rgb = [f32; 3];

fn livery(s:&Seat)->Rgb {if s.offset>0. {[0.018,0.205,0.78]}else{[0.92,0.19,0.01]}}
const ORG_HI: Rgb = [1.00, 0.35, 0.03];
const BLK: Rgb = [0.024, 0.026, 0.032];
const RUB: Rgb = [0.012, 0.013, 0.016];
const CHAR: Rgb = [0.062, 0.068, 0.076];
const GUN: Rgb = [0.16, 0.18, 0.21];
const ALU: Rgb = [0.48, 0.51, 0.56];
const CHR: Rgb = [0.78, 0.81, 0.85];
const WHT: Rgb = [0.84, 0.86, 0.88];
const LED: Rgb = [0.96, 0.98, 1.00];
const TAIL: Rgb = [0.92, 0.03, 0.02];
const GLASS: Rgb = [0.03, 0.04, 0.06];
const CYAN: Rgb = [0.08, 0.56, 0.88];

fn add(a: P3, b: P3) -> P3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: P3, b: P3) -> P3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: P3, s: f64) -> P3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: P3, b: P3) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l > 1e-9 { mul(a, 1.0 / l) } else { [0.0, 1.0, 0.0] }
}
fn yaw_pt(p: P3, piv: P3, ang: f64) -> P3 {
    let (s, c) = (ang.sin(), ang.cos());
    let (dx, dz) = (p[0] - piv[0], p[2] - piv[2]);
    [piv[0] + dx * c + dz * s, p[1], piv[2] - dx * s + dz * c]
}
fn basis(yaw: f64, pitch: f64, roll: f64) -> (P3, P3, P3) {
    let (sy, cy) = (yaw.sin(), yaw.cos());
    let (sp, cp) = (pitch.sin(), pitch.cos());
    let (sr, cr) = (roll.sin(), roll.cos());
    let r0 = [cy, 0.0, -sy];
    let f0 = [sy, 0.0, cy];
    let u1 = add(mul([0.0, 1.0, 0.0], cp), mul(f0, sp));
    let f1 = sub(mul(f0, cp), mul([0.0, 1.0, 0.0], sp));
    let r2 = sub(mul(r0, cr), mul(u1, sr));
    let u2 = add(mul(u1, cr), mul(r0, sr));
    (r2, u2, f1)
}
fn lp(o: P3, r: P3, u: P3, fw: P3, x: f64, y: f64, z: f64) -> P3 {
    add(o, add(mul(r, x), add(mul(u, y), mul(fw, z))))
}
fn ik2(root: P3, tgt: P3, l1: f64, l2: f64, pole: P3) -> P3 {
    let d = sub(tgt, root);
    let dist = dot(d, d).sqrt().clamp((l1 - l2).abs() + 0.01, l1 + l2 - 0.005);
    let dir = norm(d);
    let ca = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let along = l1 * ca;
    let perp = (l1 * l1 - along * along).max(0.0).sqrt();
    let pv = norm(sub(pole, mul(dir, dot(pole, dir))));
    add(root, add(mul(dir, along), mul(pv, perp)))
}
fn q(m: &mut Mesh, f: &Frame, a: P3, b: P3, c: P3, d: P3, col: Rgb) {
    quad(m, f.p(a[0], a[1], a[2]), f.p(b[0], b[1], b[2]), f.p(c[0], c[1], c[2]), f.p(d[0], d[1], d[2]), col);
}
fn bm(m: &mut Mesh, f: &Frame, a: P3, b: P3, r: f64, col: Rgb) {
    beam(m, f.p(a[0], a[1], a[2]), f.p(b[0], b[1], b[2]), r, col);
}
fn loft(m: &mut Mesh, f: &Frame, rings: &[Vec<P3>], cap0: bool, cap1: bool, col: impl Fn(usize, usize) -> Rgb) {
    let (nr, n) = (rings.len(), rings[0].len());
    for k in 0..nr - 1 {
        for i in 0..n {
            let j = (i + 1) % n;
            q(m, f, rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i], col(k, i));
        }
    }
    let avg = |r: &[P3]| mul(r.iter().fold([0.0; 3], |a, &b| add(a, b)), 1.0 / n as f64);
    if cap0 {
        let c = avg(&rings[0]);
        for i in 0..n {
            let j = (i + 1) % n;
            m.tri(f.p(c[0], c[1], c[2]), f.p(rings[0][j][0], rings[0][j][1], rings[0][j][2]),
                  f.p(rings[0][i][0], rings[0][i][1], rings[0][i][2]), col(0, i));
        }
    }
    if cap1 {
        let last = &rings[nr - 1];
        let c = avg(last);
        for i in 0..n {
            let j = (i + 1) % n;
            m.tri(f.p(c[0], c[1], c[2]), f.p(last[i][0], last[i][1], last[i][2]),
                  f.p(last[j][0], last[j][1], last[j][2]), col(nr - 2, i));
        }
    }
}
fn tube(m: &mut Mesh, f: &Frame, pts: &[P3], rads: &[f64], sides: usize, cap: bool, col: impl Fn(usize, usize) -> Rgb) {
    let mut rings = Vec::with_capacity(pts.len());
    let mut prev_u = [0.0; 3];
    for k in 0..pts.len() {
        let t = if k == 0 { norm(sub(pts[1], pts[0])) }
            else if k + 1 == pts.len() { norm(sub(pts[k], pts[k - 1])) }
            else { norm(sub(pts[k + 1], pts[k - 1])) };
        let u = if k == 0 {
            let rf = if t[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            norm(cross(rf, t))
        } else {
            let p = sub(prev_u, mul(t, dot(prev_u, t)));
            if dot(p, p) > 1e-8 { norm(p) } else { prev_u }
        };
        prev_u = u;
        let v = cross(t, u);
        let r = rads[k];
        rings.push((0..sides).map(|i| {
            let a = i as f64 * TAU / sides as f64;
            add(pts[k], add(mul(u, r * a.cos()), mul(v, r * a.sin())))
        }).collect());
    }
    loft(m, f, &rings, cap, cap, col);
}
fn wheel(m: &mut Mesh, f: &Frame, c: P3, r: f64, w: f64, sides: usize, spin: f64, tire: Rgb, hub: Rgb) {
    let (hw, hi) = (w * 0.5, w * 0.58);
    let mk = |dx: f64, rad: f64| -> Vec<P3> {
        (0..sides).map(|i| {
            let a = i as f64 * TAU / sides as f64 + spin;
            [c[0] + dx, c[1] + rad * a.cos(), c[2] + rad * a.sin()]
        }).collect()
    };
    let rings = [mk(-hi, r * 0.58), mk(-hw, r), mk(hw, r), mk(hi, r * 0.58)];
    loft(m, f, &rings, true, true, |k, i| if k == 1 { tire } else if i % 2 == 0 { hub } else { BLK });
}
fn shock(m: &mut Mesh, f: &Frame, a: P3, b: P3, spring: Rgb) {
    let d = sub(b, a);
    let mid = add(a, mul(d, 0.42));
    bm(m, f, a, mid, 0.017, ALU);
    bm(m, f, mid, b, 0.0085, CHR);
    for i in 0..4 {
        let t0 = 0.28 + i as f64 * 0.135;
        bm(m, f, add(a, mul(d, t0)), add(a, mul(d, t0 + 0.065)), 0.025, spring);
    }
}

fn track_and_skid(m: &mut Mesh, f: &Frame, travel: f64, paint: Rgb) {
    let lp_yz: [(f64, f64); 13] = [
        (0.042, 0.18), (0.042, -0.50), (0.042, -1.16), (0.075, -1.235), (0.132, -1.255),
        (0.195, -1.225), (0.228, -1.16), (0.310, -0.35), (0.390, 0.46), (0.360, 0.535),
        (0.295, 0.555), (0.215, 0.515), (0.095, 0.34),
    ];
    let n = lp_yz.len();
    let mut cum = vec![0.0; n + 1];
    for i in 0..n {
        let (a, b) = (lp_yz[i], lp_yz[(i + 1) % n]);
        cum[i + 1] = cum[i] + ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    }
    let total = cum[n];
    let mut belt = Vec::with_capacity(n + 1);
    for idx in 0..=n {
        let i = idx % n;
        let (p, pv, nx) = (lp_yz[i], lp_yz[(i + n - 1) % n], lp_yz[(i + 1) % n]);
        let (ty, tz) = (nx.0 - pv.0, nx.1 - pv.1);
        let tl = (ty * ty + tz * tz).sqrt();
        let (ny, nz) = (tz / tl, -ty / tl);
        let (hw, th) = (0.19, 0.018);
        belt.push(vec![
            [-hw, p.0 - ny * th, p.1 - nz * th], [hw, p.0 - ny * th, p.1 - nz * th],
            [hw, p.0, p.1], [-hw, p.0, p.1],
        ]);
    }
    loft(m, f, &belt, false, false, |_, i| if i == 2 { RUB } else { BLK });
    let nlugs = 22;
    for k in 0..nlugs {
        let s = (k as f64 / nlugs as f64 * total + travel).rem_euclid(total);
        let mut seg = 0;
        while seg + 1 < n && cum[seg + 1] < s { seg += 1; }
        let (a, b) = (lp_yz[seg], lp_yz[(seg + 1) % n]);
        let seg_l = (cum[seg + 1] - cum[seg]).max(1e-6);
        let t = (s - cum[seg]) / seg_l;
        let (y, z) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (ty, tz) = ((b.0 - a.0) / seg_l, (b.1 - a.1) / seg_l);
        let (ny, nz) = (tz, -ty);
        let (h, hb, ht, hw) = (0.042, 0.015, 0.005, 0.185);
        let pt = |x: f64, along: f64, out: f64| [x, y + ty * along + ny * out, z + tz * along + nz * out];
        let col = if k % 4 == 0 { CHAR } else { RUB };
        q(m, f, pt(-hw, -hb, 0.0), pt(-hw, -ht, h), pt(hw, -ht, h), pt(hw, -hb, 0.0), col);
        q(m, f, pt(-hw, -ht, h), pt(-hw, ht, h), pt(hw, ht, h), pt(hw, -ht, h), col);
        q(m, f, pt(-hw, ht, h), pt(-hw, hb, 0.0), pt(hw, hb, 0.0), pt(hw, ht, h), col);
    }
    let spin_big = travel / 0.095;
    let spin_sm = travel / 0.062;
    for s in [-1.0, 1.0] {
        wheel(m, f, [s * 0.11, 0.295, 0.46], 0.092, 0.042, 10, spin_big, BLK, paint);
        wheel(m, f, [s * 0.145, 0.135, -1.16], 0.090, 0.032, 10, spin_big, RUB, paint);
        wheel(m, f, [s * 0.145, 0.105, -0.45], 0.060, 0.026, 8, spin_sm, RUB, ALU);
        let rail = [[s * 0.125, 0.078, -1.14], [s * 0.125, 0.078, -0.40],
            [s * 0.125, 0.085, 0.16], [s * 0.125, 0.19, 0.36]];
        tube(m, f, &rail, &[0.022, 0.022, 0.020, 0.018], 4, true, |_, _| ALU);
        bm(m, f, [s * 0.12, 0.10, 0.02], [s * 0.12, 0.31, 0.22], 0.015, paint);
        bm(m, f, [s * 0.12, 0.10, -0.78], [s * 0.12, 0.28, -0.58], 0.015, BLK);
        bm(m, f, [s * 0.12, 0.28, -0.58], [s * 0.12, 0.12, -0.35], 0.013, GUN);
    }
    bm(m, f, [-0.14, 0.135, -1.16], [0.14, 0.135, -1.16], 0.016, ALU);
    shock(m, f, [0.0, 0.31, 0.16], [0.0, 0.10, -0.14], paint);
    shock(m, f, [0.0, 0.27, -0.55], [0.0, 0.10, -0.88], ORG_HI);
}

fn chassis_and_body(m: &mut Mesh, f: &Frame, paint: Rgb) {
    let tun_spec: [(f64, f64, f64, f64); 5] = [
        (-1.36, 0.29, 0.43, 0.195), (-0.95, 0.29, 0.45, 0.205), (-0.35, 0.29, 0.47, 0.215),
        (0.15, 0.30, 0.49, 0.222), (0.38, 0.31, 0.51, 0.230),
    ];
    let tun: Vec<Vec<P3>> = tun_spec.iter().map(|&(z, y0, y1, w)| {
        let bv = 0.045;
        vec![[w, y0, z], [w, y1 - bv, z], [w - bv, y1, z], [0.0, y1 + 0.008, z],
             [-w + bv, y1, z], [-w, y1 - bv, z], [-w, y0, z], [0.0, y0 + 0.02, z]]
    }).collect();
    loft(m, f, &tun, true, true, |k, i| match i {
        0 | 5 => if k == 1 || k == 2 { paint } else { BLK },
        1 | 4 => if k == 2 { WHT } else { ALU },
        2 | 3 => ALU,
        _ => BLK,
    });
    for s in [-1.0, 1.0] {
        let rb = [[s * 0.205, 0.30, -0.88], [s * 0.34, 0.305, -0.45],
            [s * 0.345, 0.31, 0.24], [s * 0.24, 0.325, 0.44]];
        tube(m, f, &rb, &[0.017, 0.017, 0.017, 0.015], 5, true, |_, _| ALU);
        for j in 0..5 {
            let z = -0.66 + j as f64 * 0.205;
            let (x0, x1) = if s > 0.0 { (0.21, 0.335) } else { (-0.335, -0.21) };
            fbox(m, f, x0, x1, 0.295, 0.319, z - 0.018, z + 0.018, GUN, true);
        }
        let (tx0, tx1) = if s > 0.0 { (0.21, 0.34) } else { (-0.34, -0.21) };
        fbox(m, f, tx0, tx1, 0.32, 0.43, 0.32, 0.42, BLK, true);
    }
    let rbum = [[-0.20, 0.41, -1.26], [-0.21, 0.43, -1.45], [-0.09, 0.44, -1.48],
        [0.09, 0.44, -1.48], [0.21, 0.43, -1.45], [0.20, 0.41, -1.26]];
    tube(m, f, &rbum, &[0.016; 6], 6, true, |_, _| paint);
    q(m, f, [-0.18, 0.41, -1.36], [0.18, 0.41, -1.36], [0.16, 0.08, -1.53], [-0.16, 0.08, -1.53], RUB);
    q(m, f, [-0.16, 0.08, -1.53], [0.16, 0.08, -1.53], [0.18, 0.41, -1.36], [-0.18, 0.41, -1.36], RUB);
    fbox(m, f, -0.14, 0.14, 0.15, 0.20, -1.50, -1.46, paint, true);
    fbox(m, f, -0.09, 0.09, 0.425, 0.455, -1.385, -1.355, TAIL, true);
    fbox(m, f, -0.14, 0.14, 0.44, 0.56, -1.26, -0.94, paint, true);
    fbox(m, f, -0.145, 0.145, 0.45, 0.565, -1.13, -1.07, BLK, true);
    let oval_ring = |z: f64, yc: f64, rx: f64, ry: f64, n: usize, flat_b: f64| -> Vec<P3> {
        (0..n).map(|i| {
            let a = i as f64 * TAU / n as f64;
            let sy = a.sin();
            let y = yc + if sy < 0.0 { sy * ry * flat_b } else { sy * ry };
            [rx * a.cos(), y, z]
        }).collect()
    };
    let seat_s: [(f64, f64, f64, f64); 5] = [
        (-0.80, 0.52, 0.09, 0.11), (-0.60, 0.58, 0.145, 0.16), (-0.34, 0.58, 0.15, 0.155),
        (-0.12, 0.59, 0.125, 0.145), (0.04, 0.61, 0.11, 0.15),
    ];
    let seat: Vec<Vec<P3>> = seat_s.iter().map(|&(z, yc, rx, ry)| oval_ring(z, yc, rx, ry, 8, 0.72)).collect();
    loft(m, f, &seat, true, true, |_, i| if i == 1 || i == 2 { CHAR } else if i == 0 || i == 3 { paint } else { BLK });
    let tank_s: [(f64, f64, f64, f64); 4] = [
        (0.02, 0.61, 0.115, 0.15), (0.18, 0.63, 0.15, 0.175), (0.34, 0.65, 0.175, 0.19), (0.48, 0.66, 0.19, 0.19),
    ];
    let tank: Vec<Vec<P3>> = tank_s.iter().map(|&(z, yc, rx, ry)| oval_ring(z, yc, rx, ry, 8, 0.80)).collect();
    loft(m, f, &tank, true, true, |_, i| if i == 1 || i == 2 { BLK } else if i == 0 || i == 3 { paint } else { CHAR });
    let belly_s: [(f64, f64, f64, f64); 6] = [
        (0.36, 0.34, 0.23, 0.16), (0.58, 0.32, 0.28, 0.15), (0.80, 0.34, 0.25, 0.14),
        (1.00, 0.39, 0.19, 0.11), (1.16, 0.45, 0.13, 0.08), (1.28, 0.50, 0.07, 0.045),
    ];
    let belly: Vec<Vec<P3>> = belly_s.iter().map(|&(z, yc, rx, ry)| oval_ring(z, yc, rx, ry, 8, 0.90)).collect();
    loft(m, f, &belly, true, true, |_, i| if i == 5 || i == 6 { paint } else { BLK });
    let hood_s: [(f64, f64, f64, f64); 7] = [
        (0.44, 0.66, 0.21, 0.20), (0.58, 0.66, 0.26, 0.22), (0.74, 0.64, 0.24, 0.20),
        (0.90, 0.61, 0.20, 0.165), (1.06, 0.57, 0.155, 0.125), (1.19, 0.55, 0.11, 0.08), (1.28, 0.53, 0.055, 0.035),
    ];
    let hood: Vec<Vec<P3>> = hood_s.iter().map(|&(z, yc, rx, ry)| oval_ring(z, yc, rx, ry, 8, 0.65)).collect();
    loft(m, f, &hood, true, true, |k, i| match i {
        1 | 2 => if k >= 4 { paint } else { BLK },
        0 | 3 => if k == 2 { WHT } else { paint },
        4 | 7 => BLK,
        _ => CHAR,
    });
    for s in [-1.0, 1.0] {
        let cowl_s: [(f64, f64, f64, f64, f64); 5] = [
            (0.40, 0.25, 0.48, 0.06, 0.13), (0.56, 0.32, 0.47, 0.085, 0.175),
            (0.74, 0.30, 0.46, 0.08, 0.16), (0.90, 0.24, 0.46, 0.055, 0.12), (1.02, 0.18, 0.48, 0.035, 0.075),
        ];
        let cowl: Vec<Vec<P3>> = cowl_s.iter().map(|&(z, xo, yc, rx, ry)| {
            (0..6).map(|i| {
                let a = i as f64 * TAU / 6.0;
                [s * xo + rx * a.cos(), yc + ry * a.sin(), z]
            }).collect()
        }).collect();
        loft(m, f, &cowl, true, true, |k, i| if k == 1 && (i == 0 || i == 3) { WHT }
            else if i == 1 || i == 2 { paint } else { BLK });
        for j in 0..3 {
            let zv = 0.58 + j as f64 * 0.085;
            bm(m, f, [s * 0.38, 0.43, zv], [s * 0.35, 0.55, zv + 0.04], 0.011, GUN);
        }
        q(m, f, [s * 0.025, 0.56, 1.245], [s * 0.135, 0.585, 1.175],
          [s * 0.13, 0.625, 1.155], [s * 0.025, 0.595, 1.23], LED);
    }
    bm(m, f, [0.22, 0.24, 0.64], [0.31, 0.21, 0.58], 0.028, ALU);
    let ws: Vec<Vec<P3>> = [(0.58, 0.84, 0.15, 0.08), (0.72, 0.94, 0.14, 0.055), (0.84, 0.99, 0.10, 0.03)]
        .iter().map(|&(z, y, w, c)| vec![[-w, y - c, z], [-w * 0.5, y, z + 0.03],
            [w * 0.5, y, z + 0.03], [w, y - c, z]]).collect();
    for k in 0..2 {
        for i in 0..3 {
            q(m, f, ws[k][i], ws[k][i + 1], ws[k + 1][i + 1], ws[k + 1][i], GLASS);
            q(m, f, ws[k][i + 1], ws[k][i], ws[k + 1][i], ws[k + 1][i + 1], GLASS);
        }
    }
    fbox(m, f, -0.085, 0.085, 0.84, 0.91, 0.58, 0.64, BLK, true);
    let fbum = [[-0.25, 0.40, 1.06], [-0.21, 0.43, 1.27], [-0.09, 0.46, 1.36],
        [0.09, 0.46, 1.36], [0.21, 0.43, 1.27], [0.25, 0.40, 1.06]];
    tube(m, f, &fbum, &[0.017; 6], 6, true, |_, _| paint);
    for s in [-1.0, 1.0] { bm(m, f, [s * 0.13, 0.45, 1.32], [s * 0.11, 0.34, 1.12], 0.013, BLK); }
}

fn front_and_bars(m: &mut Mesh, f: &Frame, steer: f64, paint: Rgb) {
    let yaw = steer * 0.38;
    for s in [-1.0, 1.0] {
        // Resolve the height of each runner separately in the sprung
        // frame. The shocks bridge the two frames while the hull rocks.
        let lift=runner_height(f,s);
        let foot=Frame{o:f.o+f.ry*lift,..*f};
        let piv = [s * 0.46, 0.06, 0.96];
        let sp_top = [s * 0.43, 0.36+lift, 0.93];
        let sp_bot = [s * 0.45, 0.15+lift, 0.96];
        bm(m, f, [s * 0.17, 0.39, 1.04], sp_top, 0.013, BLK);
        bm(m, f, [s * 0.17, 0.39, 0.82], sp_top, 0.013, BLK);
        bm(m, f, [s * 0.16, 0.21, 1.06], sp_bot, 0.015, paint);
        bm(m, f, [s * 0.16, 0.21, 0.80], sp_bot, 0.015, paint);
        bm(m, f, [s * 0.45, 0.09+lift, 0.96], sp_top, 0.020, ALU);
        let tie_end = yaw_pt([s * 0.42, 0.24+lift, 0.89], piv, yaw);
        bm(m, f, [s * 0.11, 0.28, 0.86], tie_end, 0.009, GUN);
        shock(m, f, [s * 0.17, 0.59, 0.90], [s * 0.38, 0.21+lift, 0.95], paint);
        let f=&foot;
        bm(m, f, [s * 0.19, 0.56, 0.94], [s * 0.23, 0.48, 0.95], 0.015, CHR);
        let ski_s: [(f64, f64, f64, f64); 8] = [
            (-0.34, 0.055, 0.072, 0.014), (-0.12, 0.046, 0.088, 0.016), (0.12, 0.046, 0.090, 0.016),
            (0.32, 0.052, 0.088, 0.015), (0.46, 0.082, 0.082, 0.014), (0.58, 0.135, 0.070, 0.013),
            (0.67, 0.205, 0.052, 0.011), (0.72, 0.255, 0.032, 0.009),
        ];
        let ski: Vec<Vec<P3>> = ski_s.iter().map(|&(dz, y, w, h)| {
            let pts = [[w, y, dz], [w * 0.8, y + h, dz], [-w * 0.8, y + h, dz],
                [-w, y, dz], [-w * 0.25, y - 0.038, dz], [w * 0.25, y - 0.038, dz]];
            pts.iter().map(|&[dx, py, lz]| yaw_pt([piv[0] + dx, py, piv[2] + lz], piv, yaw)).collect()
        }).collect();
        loft(m, f, &ski, true, true, |_, i| if i == 0 || i == 2 { paint } else { RUB });
        bm(m, f, yaw_pt([piv[0], 0.006, piv[2] - 0.28], piv, yaw),
           yaw_pt([piv[0], 0.006, piv[2] + 0.34], piv, yaw), 0.007, CHR);
        bm(m, f, yaw_pt([piv[0], 0.06, piv[2] - 0.05], piv, yaw),
           yaw_pt([piv[0], 0.06, piv[2] + 0.05], piv, yaw), 0.024, GUN);
        let lp_pts: Vec<P3> = [(0.70, 0.25), (0.64, 0.31), (0.54, 0.30), (0.46, 0.20), (0.43, 0.09)]
            .iter().map(|&(dz, y)| yaw_pt([piv[0], y, piv[2] + dz], piv, yaw)).collect();
        tube(m, f, &lp_pts, &[0.013; 5], 5, true, |_, _| paint);
    }
    let bp = [0.0, 1.07, 0.42];
    bm(m, f, [0.0, 0.72, 0.47], [0.0, 0.86, 0.44], 0.022, BLK);
    bm(m, f, [0.0, 0.86, 0.44], bp, 0.024, ALU);
    let tr = |x,y,z| handle(steer,x,y,z);
    let bar = [tr(-0.39, -0.02, -0.03), tr(-0.34, 0.0, -0.07), tr(-0.14, 0.01, -0.01),
        tr(0.14, 0.01, -0.01), tr(0.34, 0.0, -0.07), tr(0.39, -0.02, -0.03)];
    tube(m, f, &bar, &[0.015, 0.016, 0.014, 0.014, 0.016, 0.015], 6, true, |k, _|
        if k == 0 || k == 4 { RUB } else { BLK });
    let strap = [tr(-0.11, 0.01, -0.01), tr(-0.07, 0.09, -0.01), tr(0.07, 0.09, -0.01), tr(0.11, 0.01, -0.01)];
    tube(m, f, &strap, &[0.010; 4], 5, true, |_, _| paint);
    for s in [-1.0, 1.0] {
        bm(m, f, tr(s * 0.24, 0.0, -0.04), tr(s * 0.30, -0.01, 0.02), 0.010, BLK);
        q(m, f, tr(s * 0.23, -0.03, 0.025), tr(s * 0.37, -0.02, 0.005),
          tr(s * 0.36, 0.055, 0.00), tr(s * 0.24, 0.05, 0.02), paint);
        q(m, f, tr(s * 0.37, -0.02, 0.005), tr(s * 0.23, -0.03, 0.025),
          tr(s * 0.24, 0.05, 0.02), tr(s * 0.36, 0.055, 0.00), BLK);
    }
}

fn arm(m:&mut Mesh,f:&Frame,seat:&Seat,driver:&Driver,s:f64,grip:P3,helmet:bool) {
    let paint=livery(seat);
    let shoulder=driver.point(s*0.205,0.41,0.01);
    let elbow=ik2(shoulder,grip,0.32,0.30,[s*0.9,-0.45,-0.35]);
    // The eye is stabilised just behind the actual head. Continue the
    // sleeve behind its near plane so the far elbow stays joined at lock.
    let seam=if helmet {[s*0.355,0.77,-0.56]}else{shoulder};
    let fold=add(mul(seam,0.25),mul(elbow,0.75));
    tube(m,f,&[seam,fold,elbow],&[0.078,0.065,0.057],9,true,|k,i|if k==1 && i<4 {CHAR}else{paint});
    let dir=norm(sub(elbow,grip));
    let back=|d|add(grip,mul(dir,d));
    let cuff=[elbow,back(0.244),back(0.147),back(0.133),back(0.088),back(0.072),back(0.032)];
    tube(m,f,&cuff,&[0.057,0.061,0.053,0.052,0.047,0.049,0.037],9,true,|k,i|match k {
        0|1 if (3..6).contains(&i)=>CHAR,
        0|1|3=>paint,
        2=>WHT,
        4=>GUN,
        _=>BLK,
    });
    let h=|x,y,z|handle(seat.motor.steer,s*x,y,z);
    // A ribbed gauntlet closes around the rubber. The left fingers
    // squeeze the lever and the right thumb rolls into the flipper.
    let hand=[h(0.252,0.018,-0.064),h(0.278,0.022,-0.066),h(0.326,0.018,-0.068),h(0.361,0.009,-0.070)];
    tube(m,f,&hand,&[0.026,0.045,0.043,0.027],9,true,|_,i|if i==1 || i==2 {paint}else{BLK});
    let a=&seat.motor.saddle;
    let lever=if s<0. {0.016-0.043*a.brake}else{-0.018};
    if s<0. {
        let blade=[h(0.203,0.,-0.026),h(0.234,0.008,lever+0.008),h(0.324,0.012,lever),h(0.379,0.018,lever-0.018)];
        tube(m,f,&blade,&[0.011,0.009,0.008,0.012],7,true,|_,_|ALU);
    }
    for i in 0..4 {
        let x=0.269+f64::from(i)*0.023;
        let tip=if i<2 {lever}else{-0.029};
        let finger=[h(x,0.043,-0.078),h(x,0.046,-0.042),h(x,0.018,tip+0.005),h(x,-0.012,tip)];
        tube(m,f,&finger,&[0.013,0.012,0.011,0.010],7,true,|k,_|match k {0=>paint,1=>CHAR,_=>RUB});
    }
    let push=if s>0. {a.gas*0.035}else{0.};
    if s>0. {
        bm(m,f,h(0.246,-0.014,-0.043),h(0.240,-0.049,-0.102+push),0.012,GUN);
        bm(m,f,h(0.226,-0.049,-0.102+push),h(0.255,-0.049,-0.102+push),0.009,paint);
    }
    let thumb=[h(0.28,0.004,-0.097),h(0.254,-0.02,-0.115),h(0.241,-0.049,-0.118+push)];
    tube(m,f,&thumb,&[0.022,0.019,0.014],8,true,|_,_|BLK);
}

fn rider(m:&mut Mesh,f:&Frame,seat:&Seat,helmet:bool) {
    let paint=livery(seat);
    let driver=Driver::new(seat);
    let load=&seat.motor.saddle;
    let tp=|x,y,z|driver.point(x,y,z);
    let tor_s: [(f64, f64, f64, f64); 6] = [
        (-0.04, 0.155, 0.115, 0.0), (0.06, 0.155, 0.115, 0.0), (0.19, 0.165, 0.125, 0.005),
        (0.33, 0.195, 0.135, 0.01), (0.44, 0.21, 0.12, 0.01), (0.50, 0.095, 0.085, 0.015),
    ];
    // Tall screens see down to the saddle. Keep both knees and the hem
    // in the helmet view, clear of the lens as the rider stands up.
    let body=if helmet {&tor_s[..2]}else{&tor_s[..]};
    let tor: Vec<Vec<P3>> = body.iter().map(|&(y, rx, rz, zo)| {
        (0..8).map(|i| {
            let a = i as f64 * TAU / 8.0;
            tp(rx * a.sin(), y, zo + rz * a.cos())
        }).collect()
    }).collect();
    loft(m, f, &tor, true, true, |k, i| match k {
        0 => CHAR,
        1 | 2 => if i == 3 || i == 4 { BLK } else if i == 2 || i == 5 { WHT } else { BLK },
        3 => paint,
        _ => if i == 0 || i == 7 { BLK } else { paint },
    });
    for s in [-1.0, 1.0] {
        let hip = tp(s * 0.11, 0.0, 0.0);
        let ank = [s * 0.28, 0.44, -0.05];
        let knee = ik2(hip, ank, 0.37, 0.36, [s * 0.45, 0.20, 1.0]);
        tube(m, f, &[hip, knee], &[0.088, 0.072], 7, true, |_, i| if i == 1 || i == 5 { paint } else { CHAR });
        tube(m, f, &[knee, ank], &[0.070, 0.056], 7, true, |_, _| CHAR);
        bm(m, f, add(knee, [0.0, -0.04, 0.025]), add(knee, [0.0, 0.04, 0.025]), 0.042, BLK);
        let bx = s * 0.282;
        let boot_s: [(f64, f64, f64, f64); 4] = [
            (-0.14, 0.38, 0.052, 0.062), (-0.05, 0.40, 0.055, 0.075),
            (0.06, 0.37, 0.052, 0.048), (0.15, 0.355, 0.040, 0.032),
        ];
        let boot: Vec<Vec<P3>> = boot_s.iter().map(|&(z, yc, rx, ry)| {
            (0..6).map(|i| {
                let a = i as f64 * TAU / 6.0;
                [bx + rx * a.cos(), yc + ry * a.sin(), z]
            }).collect()
        }).collect();
        loft(m, f, &boot, true, true, |k, i| if i == 4 { GUN } else if k == 1 && (i == 0 || i == 3) { paint } else { RUB });
        arm(m,f,seat,&driver,s,driver.grips[usize::from(s>0.)],helmet);
    }
    if helmet {return}
    let bp_s: [(f64, f64, f64, f64); 5] = [
        (0.07, 0.11, 0.045, -0.155), (0.14, 0.145, 0.075, -0.195), (0.28, 0.15, 0.080, -0.205),
        (0.41, 0.135, 0.070, -0.195), (0.47, 0.09, 0.040, -0.155),
    ];
    let pack: Vec<Vec<P3>> = bp_s.iter().map(|&(y, rx, rz, zc)| {
        (0..8).map(|i| {
            let a = i as f64 * TAU / 8.0;
            tp(rx * a.sin(), y, zc + rz * a.cos())
        }).collect()
    }).collect();
    loft(m, f, &pack, true, true, |k, i| if i == 3 || i == 4 { if k == 1 { WHT } else { paint } } else { CHAR });
    for s in [-1.0, 1.0] {
        let st = [tp(s * 0.11, 0.45, -0.11), tp(s * 0.13, 0.47, 0.02),
            tp(s * 0.13, 0.30, 0.14), tp(s * 0.12, 0.12, 0.12)];
        tube(m, f, &st, &[0.014; 4], 4, true, |_, _| BLK);
    }
    bm(m, f, tp(-0.08, 0.12, -0.265), tp(0.09, 0.49, -0.245), 0.013, ALU);
    bm(m, f, tp(0.04, 0.50, -0.245), tp(0.14, 0.48, -0.245), 0.015, paint);
    let head_o = tp(0.0, 0.61, 0.03);
    let (hr, hu, hf) = basis(load.gaze, 0.10+0.025*load.pitch, load.lean * 0.06);
    let hp = |x: f64, y: f64, z: f64| lp(head_o, hr, hu, hf, x, y, z);
    let helm_s: [(f64, f64, f64, f64); 7] = [
        (-0.09, 0.105, 0.135, 0.02), (-0.04, 0.125, 0.155, 0.025), (0.02, 0.132, 0.145, 0.005),
        (0.075, 0.130, 0.140, -0.005), (0.12, 0.112, 0.125, -0.01), (0.15, 0.078, 0.090, -0.01),
        (0.168, 0.035, 0.042, -0.01),
    ];
    let helm: Vec<Vec<P3>> = helm_s.iter().map(|&(y, rx, rz, zo)| {
        (0..10).map(|i| {
            let a = i as f64 * TAU / 10.0;
            hp(rx * a.sin(), y, zo + rz * a.cos())
        }).collect()
    }).collect();
    loft(m, f, &helm, true, true, |k, i| if i == 4 || i == 5 { paint }
        else if k == 2 && (i == 2 || i == 7) { WHT } else { BLK });
    let chin = [hp(-0.065, -0.055, 0.14), hp(0.0, -0.062, 0.215), hp(0.065, -0.055, 0.14)];
    tube(m, f, &chin, &[0.028, 0.032, 0.028], 5, true, |_, _| BLK);
    bm(m, f, hp(-0.03, -0.058, 0.22), hp(0.03, -0.058, 0.22), 0.014, GUN);
    q(m, f, hp(-0.095, 0.078, 0.12), hp(0.095, 0.078, 0.12), hp(0.065, 0.095, 0.27), hp(-0.065, 0.095, 0.27), paint);
    q(m, f, hp(0.095, 0.078, 0.12), hp(-0.095, 0.078, 0.12), hp(-0.065, 0.095, 0.27), hp(0.065, 0.095, 0.27), BLK);
    let gog: Vec<P3> = (0..=4).map(|i| {
        let a = -0.82 + i as f64 * 0.41;
        hp(0.125 * a.sin(), 0.032, 0.025 + 0.148 * a.cos())
    }).collect();
    for i in 0..4 {
        q(m, f, add(gog[i], mul(hu, -0.030)), add(gog[i + 1], mul(hu, -0.030)),
          add(gog[i + 1], mul(hu, 0.030)), add(gog[i], mul(hu, 0.030)), CYAN);
        bm(m, f, add(gog[i], mul(hu, 0.034)), add(gog[i + 1], mul(hu, 0.034)), 0.008, RUB);
        bm(m, f, add(gog[i], mul(hu, -0.034)), add(gog[i + 1], mul(hu, -0.034)), 0.008, RUB);
    }
    let gstrap: Vec<P3> = (0..=6).map(|i| {
        let a = 1.15 + i as f64 * (TAU - 2.30) / 6.0;
        hp(0.136 * a.sin(), 0.030, -0.005 + 0.148 * a.cos())
    }).collect();
    tube(m, f, &gstrap, &[0.017; 7], 4, false, |_, _| paint);
}

// Recess the dial into the top of the steering post, looking back
// towards the rider. Its needle follows belt speed in either gear.
fn dial(x:f64,y:f64,h:f64)->P3 {[x,1.012+0.75*y+0.66*h,0.307+0.66*y-0.75*h]}

fn instruments(m:&mut Mesh,f:&Frame,seat:&Seat) {
    let at=dial;
    let disc=|angle:f64,r:f64,h:f64|at(r*angle.sin(),r*angle.cos(),h);
    let mut ring=|inside:f64,outside:f64,low:f64,high:f64,color|{
        for i in 0..32 {
            let a=i as f64*TAU/32.;
            let b=a+TAU/32.;
            q(m,f,disc(a,inside,low),disc(b,inside,low),disc(b,outside,high),disc(a,outside,high),color);
        }
    };
    ring(0.,0.055,0.,0.,RUB);
    ring(0.055,0.058,0.,0.004,ALU);
    ring(0.058,0.066,0.004,-0.003,CHAR);
    ring(0.066,0.064,-0.003,-0.041,BLK);
    for i in 0..=20 {
        let a=-2.32+4.64*i as f64/20.;
        let color=if i>=17 {ORG_HI}else{WHT};
        let r=if i%2==0 {0.040}else{0.046};
        q(m,f,disc(a-0.028,r,0.001),disc(a+0.028,r,0.001),disc(a+0.021,0.052,0.001),disc(a-0.021,0.052,0.001),color);
    }
    let angle=-2.32+4.64*(seat.motor.speed.abs()*3.6/120.).min(1.);
    bm(m,f,disc(angle,-0.008,0.005),disc(angle,0.046,0.005),0.0023,ORG_HI);
    bm(m,f,at(0.,0.,0.005),at(0.,0.,0.008),0.005,ALU);
    bm(m,f,at(-0.009,-0.032,0.002),at(0.009,-0.032,0.002),0.003,if seat.motor.reverse {TAIL}else{CYAN});
    for side in [-1.,1.] {
        let post=handle(seat.motor.steer,side*0.095,0.008,-0.014);
        bm(m,f,post,at(side*0.037,0.,-0.035),0.012,GUN);
        bm(m,f,add(post,[0.,0.,-0.014]),add(post,[0.,0.,-0.021]),0.007,ALU);
        let hose=[handle(seat.motor.steer,side*0.24,-0.015,-0.042),
            handle(seat.motor.steer,side*0.18,-0.048,-0.052),at(side*0.080,-0.025,-0.01),[side*0.048,0.81,0.39]];
        tube(m,f,&hose,&[0.007,0.006,0.006,0.008],6,true,|_,_|RUB);
    }
}

fn runner_height(f:&Frame,side:f64)->f64 {
    let mut lift=0.;
    for _ in 0..2 {
        let foot=f.p(side*0.46,lift,0.96);
        lift+=(height(foot.x,foot.z)-foot.y)*f.ry.y;
    }
    lift
}

pub(super) fn sled(m:&mut Mesh,seat:&Seat,helmet:bool) {
    let paint=livery(seat);
    let belt=driver::belt(seat);
    let deck=driver::deck(&belt,&seat.motor.saddle);
    if !helmet {track_and_skid(m,&belt,seat.motor.distance,paint);}
    chassis_and_body(m,&deck,paint);
    front_and_bars(m,&deck,seat.motor.steer,paint);
    if helmet {instruments(m,&deck,seat);}
    rider(m,&deck,seat,helmet);
}
