//! Sculpted freeride ski backpack bag (shell, folded lid welt, outer zip,
//! reflective accent, compression webbing, buckles, keepers, and dynamic tails).
use super::*;

#[derive(Clone, Copy)]
struct Station {
    y: f64,
    cz: f64,
    wx: f64,
    wy: f64,
    skew: f64,
}

#[derive(Clone, Copy)]
struct Section {
    cz: f64,
    wx: f64,
    #[cfg(test)]
    wy_front: f64,
    wy_rear: f64,
}

// 10-sided teardrop stations (y=0..0.40 m, rear is -z, body contact is +z).
// Encloses upper strap (+/-0.105, 0.35, -0.012) and hip (+/-0.116, 0.058, -0.027).
const STATIONS: [Station; 6] = [
    Station { y: 0.000, cz: -0.020, wx: 0.118, wy: 0.055, skew: -0.16 },
    Station { y: 0.060, cz: -0.039, wx: 0.154, wy: 0.082, skew: -0.20 },
    Station { y: 0.150, cz: -0.044, wx: 0.160, wy: 0.088, skew: -0.22 },
    Station { y: 0.258, cz: -0.038, wx: 0.146, wy: 0.077, skew: -0.20 },
    Station { y: 0.352, cz: -0.023, wx: 0.130, wy: 0.061, skew: -0.15 },
    Station { y: 0.398, cz: -0.012, wx: 0.074, wy: 0.034, skew: -0.10 },
];

// cos/sin of 36 deg and 72 deg for the 10-gon rear vertices (i = 5, 6, 7, 8, 9, 0).
const C36: f64 = 0.809_016_994_374_947_5;
const S36: f64 = 0.587_785_252_292_473_1;
const C72: f64 = 0.309_016_994_374_947_45;
const S72: f64 = 0.951_056_516_295_153_5;

const BUCKLE_X: f64 = 0.083;
const BUCKLE_Y: f64 = 0.238;
const BUCKLE_SLOT_Y: f64 = BUCKLE_Y - 0.013;
const BUCKLE_SLOT_OUT: f64 = 0.0072;

const TAIL_SEG: [f64; 5] = [0.022, 0.025, 0.025, 0.025, 0.025];
const TAIL_SWAY_W: [f64; 5] = [0.12, 0.46, 0.78, 1.02, 1.14];
const TAIL_LIFT_W: [f64; 5] = [0.16, 0.50, 0.82, 1.05, 1.18];
const TAIL_HW: [f64; 6] = [0.0100, 0.0096, 0.0092, 0.0086, 0.0080, 0.0064];

const REFL: [f32; 3] = [0.80, 0.86, 0.92];

fn section(y: f64) -> Section {
    let last = STATIONS.len() - 1;
    let yc = y.clamp(STATIONS[0].y, STATIONS[last].y);
    let mut k = 0;
    while k + 1 < last && yc > STATIONS[k + 1].y {
        k += 1;
    }
    let a = STATIONS[k];
    let b = STATIONS[k + 1];
    let t = ((yc - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
    let mix = |u: f64, v: f64| u + (v - u) * t;
    Section {
        cz: mix(a.cz, b.cz),
        wx: mix(a.wx, b.wx),
        #[cfg(test)]
        wy_front: mix(a.wy * (1.0 + a.skew), b.wy * (1.0 + b.skew)),
        wy_rear: mix(a.wy * (1.0 - a.skew), b.wy * (1.0 - b.skew)),
    }
}

// Exact rear-face z of the lofted 10-gon at (x, y), extended smoothly past +/-wx.
fn rear_z(x: f64, y: f64) -> f64 {
    let s = section(y);
    let ax = x.abs();
    let x7 = C72 * s.wx;
    let x6 = C36 * s.wx;
    if ax <= x7 {
        s.cz - S72 * s.wy_rear
    } else if ax <= x6 {
        let t = (ax - x7) / (x6 - x7);
        s.cz - (S72 + (S36 - S72) * t) * s.wy_rear
    } else if ax <= s.wx {
        let t = (ax - x6) / (s.wx - x6);
        s.cz - S36 * (1.0 - t) * s.wy_rear
    } else {
        s.cz + (ax - s.wx)
    }
}

// Outward unit normal in the (x, z) plane for the flat rear bevel hosting a buckle.
fn bevel_frame(side: f64, y: f64) -> (f64, f64, f64, f64) {
    let s = section(y);
    let dx = 0.5 * s.wx;
    let dz = (S72 - S36) * s.wy_rear;
    let inv = 1.0 / dx.hypot(dz);
    // Tangent from outer corner (v6/v9) toward inner corner (v7/v8) and outward normal.
    let tx = -side * dx * inv;
    let tz = -dz * inv;
    let nx = side * dz * inv;
    let nz = -dx * inv;
    (tx, tz, nx, nz)
}

// Point on one of the 6 rear 10-gon columns (0..=5 -> vertices 5, 6, 7, 8, 9, 0)
// shifted outward along the column normal by `out`.
fn rear_col(y: f64, col: usize, out: f64) -> P {
    const CX: [f64; 6] = [-1.0, -C36, -C72, C72, C36, 1.0];
    const SZ: [f64; 6] = [0.0, -S36, -S72, -S72, -S36, 0.0];
    let s = section(y);
    let x = CX[col] * s.wx;
    let z = s.cz + SZ[col] * s.wy_rear;
    let nx = CX[col] / s.wx;
    let nz = SZ[col] / s.wy_rear;
    let inv = 1.0 / nx.hypot(nz);
    P(x + nx * inv * out, y, z + nz * inv * out)
}

#[inline]
fn soft_min(a: f64, b: f64, k: f64) -> f64 {
    0.5 * (a + b - (a - b).hypot(k))
}

#[inline]
fn map_p(base: P, b: Basis, p: P) -> P {
    b.map(base, p.0, p.1, p.2)
}

fn buckle_root(side: f64) -> P {
    let (_, _, nx, nz) = bevel_frame(side, BUCKLE_Y);
    let bx = side * BUCKLE_X;
    let bz = rear_z(bx, BUCKLE_Y);
    P(bx + nx * BUCKLE_SLOT_OUT, BUCKLE_SLOT_Y, bz + nz * BUCKLE_SLOT_OUT)
}

// Compute local-space centerline and width axis for one hanging strap tail.
fn tail_curve(side: f64, sway_in: f64, lift_in: f64) -> ([P; 6], [P; 6]) {
    let sway = sway_in.clamp(-0.64, 0.64);
    let lift = lift_in.clamp(0.0, 1.1);
    let (_, _, nx, nz) = bevel_frame(side, BUCKLE_Y);
    let w_hint = P(-nz, 0.0, side * nx.abs()).norm();

    let mut pts = [P(0.0, 0.0, 0.0); 6];
    let mut widths = [w_hint; 6];
    pts[0] = buckle_root(side);

    for k in 0..5 {
        let ds = TAIL_SEG[k];
        let a = TAIL_SWAY_W[k] * sway;
        let l = TAIL_LIFT_W[k] * lift;
        let (sa, ca) = a.sin_cos();
        let (sl, cl) = l.sin_cos();
        let dir = P(sa, -ca * cl, -ca * sl);
        let prev = pts[k];
        let cand = prev.add(dir.mul(ds));

        let w = w_hint.sub(dir.mul(dir.dot(w_hint))).norm();
        let hw = TAIL_HW[k + 1];
        let e0 = cand.sub(w.mul(hw));
        let e1 = cand.add(w.mul(hw));
        let mid = prev.lerp(cand, 0.5);

        // Keep center, both ribbon edges, and segment midpoint strictly behind the bag
        // and lower compression strap (+3.5 mm), with C-infinity smooth lift-off.
        let z_c = rear_z(cand.0, cand.1) - 0.0078;
        let z_e0 = rear_z(e0.0, e0.1) - 0.0062 - (e0.2 - cand.2);
        let z_e1 = rear_z(e1.0, e1.1) - 0.0062 - (e1.2 - cand.2);
        let z_m = 2.0 * (rear_z(mid.0, mid.1) - 0.0068) - prev.2;
        let z_lim = z_c.min(z_e0).min(z_e1).min(z_m);

        let z_new = soft_min(cand.2, z_lim, 0.004);
        let dz = (z_new - prev.2).clamp(-ds * 0.94, ds * 0.94);
        let rem = (ds * ds - dz * dz).max(1e-8).sqrt();
        let xy = dir.0.hypot(dir.1).max(1e-8);
        let scale = rem / xy;
        pts[k + 1] = P(prev.0 + dir.0 * scale, prev.1 + dir.1 * scale, prev.2 + dz);
    }

    for k in 0..6 {
        let tan = if k == 0 {
            pts[1].sub(pts[0]).norm()
        } else if k == 5 {
            pts[5].sub(pts[4]).norm()
        } else {
            pts[k + 1].sub(pts[k - 1]).norm()
        };
        widths[k] = w_hint.sub(tan.mul(tan.dot(w_hint))).norm();
    }

    (pts, widths)
}

fn draw_shell(m: &mut Mesh, pal: &Palette, base: P, b: Basis) {
    let rings: [[P; 10]; 6] = std::array::from_fn(|k| {
        let st = STATIONS[k];
        make_ring::<10>(b.map(base, 0.0, st.y, st.cz), b.r, b.f, st.wx, st.wy, st.skew)
    });
    let main = pal.pack_main;
    let trim = pal.pack_trim;
    let base_col = tint(main, 0.62);
    let trim_crown = tint(trim, 0.80);

    surface::sew(m,&rings.each_ref(),false,|band,i|match (band,i) {
        (0,_)=>base_col,
        (1,5|9)|(2,5|7|9)|(3,6..=8)=>trim,
        (1|2,0..=4)=>base_col,
        (4,6..=8)=>trim_crown,
        _=>main,
    });
    cap_ring(m, &rings[0], base_col);
    cap_ring(m, &rings[5], main);
}

fn draw_lid_welt_and_handle(m: &mut Mesh, pal: &Palette, base: P, b: Basis) {
    // Folded alpine storm-welt lid lip wrapping cleanly across all 6 rear columns (20 tris).
    let top_col = pal.pack_trim;
    let under_col = tint(pal.pack_trim, 0.64);
    let u_vals: [f64; 6] = [-1.0, -C36, -C72, C72, C36, 1.0];
    let mut top = [P(0.0, 0.0, 0.0); 6];
    let mut crest = [P(0.0, 0.0, 0.0); 6];
    let mut under = [P(0.0, 0.0, 0.0); 6];
    for c in 0..6 {
        let u = u_vals[c];
        let arch = (1.0 - u * u).max(0.0);
        let y_fold = 0.258 + 0.012 * arch;
        let out = 0.0085 * arch.sqrt();
        top[c] = map_p(base, b, rear_col(y_fold + 0.018, c, 0.0005));
        crest[c] = map_p(base, b, rear_col(y_fold, c, out));
        under[c] = map_p(base, b, rear_col(y_fold - 0.011, c, 0.0005));
    }
    for c in 0..5 {
        quad(m, top[c], crest[c], crest[c + 1], top[c + 1], top_col);
        quad(m, crest[c], under[c], under[c + 1], crest[c + 1], under_col);
    }

    // Arched webbing top haul loop rooted strictly inside the crown dome (12 tris).
    let loop_pts = [
        P(-0.036, 0.376, -0.022), P(-0.024, 0.412, -0.025),
        P(0.024, 0.412, -0.025), P(0.036, 0.376, -0.022),
    ];
    let strip = |y,z|loop_pts.map(|p|map_p(base,b,p.add(P(0.,y,z))));
    let f_hi=strip(0.006,0.009);
    let r_hi=strip(0.006,-0.009);
    let r_lo=strip(0.,-0.009);
    for i in 0..3 {
        quad(m, r_hi[i], r_hi[i + 1], f_hi[i + 1], f_hi[i], pal.goggle_frame);
        quad(m, r_lo[i], r_lo[i + 1], r_hi[i + 1], r_hi[i], pal.dark_metal);
    }
}

fn draw_zip_and_reflective(m: &mut Mesh, pal: &Palette, base: P, b: Basis) {
    // Curved waterproof outer zip hugging x = 0 from lower pocket up to the folded lid (10 tris).
    const ZY: [f64; 4] = [0.122, 0.150, 0.205, 0.258];
    let hw = 0.011;
    let mut zl = [P(0.0, 0.0, 0.0); 4];
    let mut zr = [P(0.0, 0.0, 0.0); 4];
    for i in 0..4 {
        let y = ZY[i];
        let z = rear_z(0.0, y) - 0.0030;
        zl[i] = map_p(base, b, P(-hw, y, z));
        zr[i] = map_p(base, b, P(hw, y, z));
    }
    for i in 0..3 {
        quad(m, zl[i], zr[i], zr[i + 1], zl[i + 1], pal.goggle_frame);
    }

    // Metallic zip slider + pull tab seated near the top of the zip track.
    let y_sl = 0.236;
    let z_sl = rear_z(0.0, y_sl) - 0.0062;
    let sl_hw = 0.0075;
    quad(
        m,
        map_p(base, b, P(-sl_hw, y_sl - 0.008, z_sl)),
        map_p(base, b, P(sl_hw, y_sl - 0.008, z_sl)),
        map_p(base, b, P(sl_hw, y_sl + 0.008, z_sl)),
        map_p(base, b, P(-sl_hw, y_sl + 0.008, z_sl)),
        pal.metal,
    );
    quad(
        m,
        map_p(base, b, P(-0.0045, y_sl - 0.023, z_sl - 0.0018)),
        map_p(base, b, P(0.0045, y_sl - 0.023, z_sl - 0.0018)),
        map_p(base, b, P(0.0045, y_sl - 0.008, z_sl)),
        map_p(base, b, P(-0.0045, y_sl - 0.008, z_sl)),
        pal.dark_metal,
    );

    // Reflective chevron below the zip and a short bar on the lid.
    let y_v = 0.088;
    let y_w = 0.106;
    let h_bar = 0.011;
    let z_v0 = rear_z(0.0, y_v) - 0.0034;
    let z_v1 = rear_z(0.0, y_v + h_bar) - 0.0034;
    let z_w0 = rear_z(0.044, y_w) - 0.0034;
    let z_w1 = rear_z(0.044, y_w + h_bar) - 0.0034;
    for side in [-1.0, 1.0] {
        let a = map_p(base, b, P(0.0, y_v, z_v0));
        let c = map_p(base, b, P(side * 0.044, y_w, z_w0));
        let d = map_p(base, b, P(side * 0.044, y_w + h_bar, z_w1));
        let e = map_p(base, b, P(0.0, y_v + h_bar, z_v1));
        if side < 0.0 {
            quad(m, c, a, e, d, REFL);
        } else {
            quad(m, a, c, d, e, REFL);
        }
    }
    let y_lid = 0.328;
    let z_l0 = rear_z(0.0, y_lid) - 0.0032;
    let z_l1 = rear_z(0.0, y_lid + 0.010) - 0.0032;
    quad(
        m,
        map_p(base, b, P(-0.026, y_lid, z_l0)),
        map_p(base, b, P(0.026, y_lid, z_l0)),
        map_p(base, b, P(0.026, y_lid + 0.010, z_l1)),
        map_p(base, b, P(-0.026, y_lid + 0.010, z_l1)),
        REFL,
    );
}

fn draw_webbing_and_buckles(m: &mut Mesh, pal: &Palette, base: P, b: Basis) {
    for si in 0..2 {
        let side = if si == 0 { -1.0 } else { 1.0 };
        let col_side = if si == 0 { 0 } else { 5 };
        let col_flank = if si == 0 { 1 } else { 4 };
        let col_inner = if si == 0 { 2 } else { 3 };

        // Upper compression webbing: side seam -> rear flank -> buckle -> center seam (6 tris/side).
        let uy = BUCKLE_Y;
        let uh = 0.011;
        let (_, _, nx_u, nz_u) = bevel_frame(side, uy);
        let u_stations = |y: f64| -> [P; 4] {
            let bx = side * BUCKLE_X;
            let bz = rear_z(bx, y);
            [
                map_p(base, b, rear_col(y, col_side, -0.0020)),
                map_p(base, b, rear_col(y, col_flank, 0.0035)),
                map_p(base, b, P(bx + nx_u * 0.0035, y, bz + nz_u * 0.0035)),
                map_p(base, b, rear_col(y, col_inner, -0.0010)),
            ]
        };
        let u_lo = u_stations(uy - uh);
        let u_hi = u_stations(uy + uh);
        for k in 0..3 {
            if si == 0 {
                quad(m, u_lo[k], u_lo[k + 1], u_hi[k + 1], u_hi[k], pal.goggle_frame);
            } else {
                quad(m, u_lo[k + 1], u_lo[k], u_hi[k], u_hi[k + 1], pal.goggle_frame);
            }
        }

        // Lower compression webbing: side seam -> rear flank -> lower anchor (4 tris/side).
        let ly = 0.118;
        let lh = 0.010;
        let l_stations = |y: f64| -> [P; 3] {
            let ax = side * 0.068;
            let az = rear_z(ax, y);
            [
                map_p(base, b, rear_col(y, col_side, -0.0020)),
                map_p(base, b, rear_col(y, col_flank, 0.0035)),
                map_p(base, b, P(ax, y, az + 0.0010)),
            ]
        };
        let l_lo = l_stations(ly - lh);
        let l_hi = l_stations(ly + lh);
        for k in 0..2 {
            if si == 0 {
                quad(m, l_lo[k], l_lo[k + 1], l_hi[k + 1], l_hi[k], pal.goggle_frame);
            } else {
                quad(m, l_lo[k + 1], l_lo[k], l_hi[k], l_hi[k + 1], pal.goggle_frame);
            }
        }

        // Sculpted side-release buckle seated flat on the rear bevel facet (10 tris/side).
        let (tx, tz, nx, nz) = bevel_frame(side, BUCKLE_Y);
        let bcx = side * BUCKLE_X;
        let bcz = rear_z(bcx, BUCKLE_Y);
        let pt = |du: f64, dy: f64, dn: f64| -> P {
            map_p(
                base,
                b,
                P(bcx + tx * du + nx * dn, BUCKLE_Y + dy, bcz + tz * du + nz * dn),
            )
        };
        let bw = 0.0145;
        let bh = 0.0155;
        let d0 = 0.0020;
        let d1 = 0.0115;
        let (b00, b10, b11, b01) = (pt(-bw, -bh, d0), pt(bw, -bh, d0), pt(bw, bh, d0), pt(-bw, bh, d0));
        let (f00, f10, f11, f01) = (pt(-bw, -bh, d1), pt(bw, -bh, d1), pt(bw, bh, d1), pt(-bw, bh, d1));
        quad(m, f00, f10, f11, f01, pal.dark_metal);
        quad(m, b01, b11, f11, f01, pal.goggle_frame);
        quad(m, b00, f00, f10, b10, pal.goggle_frame);
        quad(m, b10, f10, f11, b11, pal.goggle_frame);
        quad(m, b00, b01, f01, f00, pal.goggle_frame);
    }
}

fn draw_tails_and_keepers(m: &mut Mesh, pal: &Palette, base: P, b: Basis, tails: [[f64; 2]; 2]) {
    let shades = [0.84_f32, 0.96, 1.00, 1.04, 0.76];
    for (si, [sway, lift]) in tails.into_iter().enumerate() {
        let side = if si == 0 { -1.0 } else { 1.0 };
        let (pts, widths) = tail_curve(side,sway,lift);

        // Flowing 5-segment strap tail ribbon (10 tris/side).
        let mut l_edge = [P(0.0, 0.0, 0.0); 6];
        let mut r_edge = [P(0.0, 0.0, 0.0); 6];
        for k in 0..6 {
            let off = widths[k].mul(TAIL_HW[k]);
            l_edge[k] = map_p(base, b, pts[k].sub(off));
            r_edge[k] = map_p(base, b, pts[k].add(off));
        }
        for k in 0..5 {
            let col = tint(pal.pack_trim, shades[k]);
            quad(m, l_edge[k], r_edge[k], r_edge[k + 1], l_edge[k + 1], col);
        }

        // Elastic keeper collar encircling the tail just below the buckle (6 tris/side).
        let center = pts[1];
        let tan = pts[2].sub(pts[0]).norm();
        let w_axis = widths[1];
        // Outward normal of the ribbon (w_axis ~ +x, tan ~ -y -> w x tan ~ -z).
        let n_out = w_axis.cross(tan).norm();
        let kh = 0.0060;
        let kw = TAIL_HW[1] + 0.0024;
        let ko = 0.0028;
        let ki = -0.0024;
        let kp = |s_w: f64, s_t: f64, s_n: f64| -> P {
            map_p(
                base,
                b,
                center.add(w_axis.mul(s_w)).add(tan.mul(s_t)).add(n_out.mul(s_n)),
            )
        };
        let (lo0, ro0, ro1, lo1) = (kp(-kw, -kh, ko), kp(kw, -kh, ko), kp(kw, kh, ko), kp(-kw, kh, ko));
        let (li0, ri0, ri1, li1) = (kp(-kw, -kh, ki), kp(kw, -kh, ki), kp(kw, kh, ki), kp(-kw, kh, ki));
        quad(m, lo0, ro0, ro1, lo1, pal.goggle_frame);
        quad(m, li0, lo0, lo1, li1, pal.goggle_frame);
        quad(m, ro0, ri0, ri1, ro1, pal.goggle_frame);
    }
}

pub(super) fn draw(m: &mut Mesh, pal: &Palette, base: P, b: Basis, tails: [[f64; 2]; 2]) {
    draw_shell(m, pal, base, b);
    draw_lid_welt_and_handle(m, pal, base, b);
    draw_zip_and_reflective(m, pal, base, b);
    draw_webbing_and_buckles(m, pal, base, b);
    draw_tails_and_keepers(m, pal, base, b, tails);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front_z(x: f64, y: f64) -> f64 {
        let s = section(y);
        let ax = x.abs();
        let x7 = C72 * s.wx;
        let x6 = C36 * s.wx;
        if ax <= x7 {
            s.cz + S72 * s.wy_front
        } else if ax <= x6 {
            let t = (ax - x7) / (x6 - x7);
            s.cz + (S72 + (S36 - S72) * t) * s.wy_front
        } else {
            let t = ((ax - x6) / (s.wx - x6)).clamp(0.0, 1.0);
            s.cz + S36 * (1.0 - t) * s.wy_front
        }
    }

    fn strictly_inside_shell(x: f64, y: f64, z: f64, margin: f64) -> bool {
        let s = section(y);
        y > STATIONS[0].y + margin
            && y < STATIONS[STATIONS.len() - 1].y - margin
            && x.abs() < s.wx - margin
            && z > rear_z(x, y) + margin
            && z < front_z(x, y) - margin
    }

    #[test]
    fn folded_hood_stays_outside_the_moving_pack_in_both_stances() {
        for second in [false,true] {
            for (sport,air) in [(Sport::Ski,false),(Sport::Board,false),(Sport::Board,true),(Sport::Wing,true)] {
                let mut r=Rider::new(sport,12.,48.,185.);
                r.vz=21.;
                r.grounded = !air;
                if sport==Sport::Wing {r.wing=1.;}
                let p=compute_pose(&r,second,[0.16,-0.32],0.4,Motion{reach:1.,compression:0.8,..Default::default()});
                let b=p.torso_b;
                for axis in [b.r,b.u,b.f,b.r.add(b.u).norm(),b.u.sub(b.f).norm()] {
                    for step in [-1.,-0.3,0.,0.3,1.] {
                        let kit=load::Load::displaced(axis.v()*(step*0.28),b.f.v()*step);
                        let fit=kit.fit(&p);
                        let rows=hood::folds(&p,Some(&fit));
                        let local=|v:P|{
                            let d=v.sub(fit.base);
                            [d.dot(fit.axes.r),d.dot(fit.axes.u),d.dot(fit.axes.f)]
                        };
                        // The centre hem should hang just behind the sloping lid.
                        let [x,y,z]=local(rows[rows.len()/2][9]);
                        assert!((0.003..0.034).contains(&(rear_z(x,y)-z)));
                        for (i,pair) in rows.windows(2).enumerate() {
                            for j in 0..pair[0].len() {
                                let next=(j+1)%pair[0].len();
                                let [a,b,c,d]=[pair[0][j],pair[1][j],pair[1][next],pair[0][next]];
                                for [u,v,w] in [[a,b,c],[a,c,d]] {
                                    assert!(v.sub(u).cross(w.sub(u)).len()>1e-7);
                                    // Include the inside of each triangle. A vertex-only
                                    // test missed when the cloth cut across the top edge.
                                    for k in 0..=4 {
                                        for l in 0..=4-k {
                                            let q=u.add(v.sub(u).mul(k as f64/4.)).add(w.sub(u).mul(l as f64/4.));
                                            let [x,y,z]=local(q);
                                            let handle=x.abs()<0.034 && (0.398..0.418).contains(&y) && (z+0.025).abs()<0.009;
                                            assert!(!strictly_inside_shell(x,y,z,0.) && !handle,
                                                "hood strip {i} fold {j} at {x} {y} {z}, impulse {step}");
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn mesh_budget_extents_and_harness_attachments_hold() {
        let id = Basis { r: P(1.0, 0.0, 0.0), u: P(0.0, 1.0, 0.0), f: P(0.0, 0.0, 1.0) };
        let rot = id.rot_u(0.73).rot_r(0.31).rot_f(-0.24);
        let origin = P(2.5, 4.0, -3.2);

        for second in [false, true] {
            let pal = palette(second);
            for tails in [[[0.0, 0.0], [0.0, 0.0]], [[-0.64, 1.1], [0.64, 0.0]], [[0.64, 0.5], [-0.64, 1.1]]] {
                let mut m_id = Mesh::default();
                draw(&mut m_id, &pal, P(0.0, 0.0, 0.0), id, tails);
                let [opaque, trans] = m_id.streams();
                assert!(trans.is_empty());
                assert_eq!(opaque.len() % 3, 0);
                let tris = opaque.len() / 3;
                assert!(tris > 120 && tris <= 260, "triangle count {tris} exceeds 260 cap");

                let mut m_rot = Mesh::default();
                draw(&mut m_rot, &pal, origin, rot, tails);
                let rot_v = m_rot.streams()[0];
                assert_eq!(rot_v.len(), opaque.len());

                for (vi, ([p0, _, _], [p1, _, _])) in opaque.iter().zip(rot_v.iter()).enumerate() {
                    let [x, y, z] = p0.map(f64::from);
                    assert!(x.abs() <= 0.175, "x out of bounds at {vi}: {x}");
                    assert!((-0.005..=0.430).contains(&y), "y out of bounds at {vi}: {y}");
                    assert!((-0.265..=0.045).contains(&z), "z out of bounds at {vi}: {z}");
                    let expected = rot.map(origin, x, y, z);
                    let [rx, ry, rz] = p1.map(f64::from);
                    let err = P(rx, ry, rz).sub(expected).len();
                    assert!(err < 1e-4, "rigid transform mismatch {err}");
                }
            }
        }

        // Upper shoulder strap & hip belt anchor points must sit strictly inside the bag shell.
        for side in [-1.0, 1.0] {
            assert!(
                strictly_inside_shell(side * 0.105, 0.350, -0.012, 0.008),
                "upper strap attachment not safely inside bag"
            );
            assert!(
                strictly_inside_shell(side * 0.116, 0.058, -0.027, 0.010),
                "hip belt attachment not safely inside bag"
            );
        }
    }

    #[test]
    fn tails_root_at_buckles_clear_bag_and_never_cross() {
        let mut left_max_x = f64::NEG_INFINITY;
        let mut right_min_x = f64::INFINITY;

        for si in 0..2 {
            let side = if si == 0 { -1.0 } else { 1.0 };
            let root = buckle_root(side);
            for i_sway in -8..=8 {
                let sway = 0.64 * (f64::from(i_sway) / 8.0);
                for i_lift in 0..=11 {
                    let lift = 1.1 * (f64::from(i_lift) / 11.0);
                    let (pts, widths) = tail_curve(side, sway, lift);

                    // Root stays locked inside its buckle slot.
                    assert!(pts[0].sub(root).len() < 1e-9);
                    assert!((pts[0].1 - BUCKLE_Y).abs() < 0.015);

                    // Total tail length stays ~0.12 m.
                    let mut arc = 0.0;
                    for k in 0..5 {
                        arc += pts[k + 1].sub(pts[k]).len();
                    }
                    assert!((0.118..=0.126).contains(&arc), "arc {arc}");

                    // Center, both ribbon edges, and midpoints clear the bag shell everywhere.
                    for k in 0..6 {
                        let hw = TAIL_HW[k];
                        let w = widths[k];
                        for s_e in [-1.0, 0.0, 1.0] {
                            let q = pts[k].add(w.mul(s_e * hw));
                            let clearance = rear_z(q.0, q.1) - q.2;
                            assert!(
                                clearance >= 0.0040,
                                "si={si} sway={sway:.2} lift={lift:.2} k={k} edge={s_e} clr={clearance:.5}"
                            );
                            if si == 0 {
                                left_max_x = left_max_x.max(q.0);
                            } else {
                                right_min_x = right_min_x.min(q.0);
                            }
                        }
                        if k < 5 {
                            let m_pt = pts[k].lerp(pts[k + 1], 0.5);
                            let clr = rear_z(m_pt.0, m_pt.1) - m_pt.2;
                            assert!(clr >= 0.0035, "segment midpoint clearance {clr:.5}");
                        }
                    }
                }
            }
        }

        // Even under opposing maximum sway (+0.64 left, -0.64 right), tails keep wide clearance.
        assert!(left_max_x < -0.015, "left tail drifted too close to centerline: {left_max_x}");
        assert!(right_min_x > 0.015, "right tail drifted too close to centerline: {right_min_x}");

        // Rest pose symmetry across x = 0.
        let (l_pts, _) = tail_curve(-1.0, 0.0, 0.0);
        let (r_pts, _) = tail_curve(1.0, 0.0, 0.0);
        for k in 0..6 {
            assert!((l_pts[k].0 + r_pts[k].0).abs() < 1e-9);
            assert!((l_pts[k].1 - r_pts[k].1).abs() < 1e-9);
            assert!((l_pts[k].2 - r_pts[k].2).abs() < 1e-9);
        }
    }

    #[test]
    fn tails_move_independently_and_flow_smoothly() {
        let id = Basis { r: P(1.0, 0.0, 0.0), u: P(0.0, 1.0, 0.0), f: P(0.0, 0.0, 1.0) };
        let pal = palette(false);

        // Directional response & Lipschitz stability across sway and lift sweeps.
        for si in 0..2 {
            let side = if si == 0 { -1.0 } else { 1.0 };
            for lift in [0.0, 0.45, 1.1] {
                let mut prev = tail_curve(side, -0.64, lift).0;
                let mut prev_tip_x = prev[5].0;
                for step in 1..=32 {
                    let sway = -0.64 + 1.28 * (f64::from(step) / 32.0);
                    let cur = tail_curve(side, sway, lift).0;
                    assert!(cur[5].0 > prev_tip_x, "tip x not monotonic in sway");
                    for k in 0..6 {
                        let jump = cur[k].sub(prev[k]).len();
                        assert!(jump < 0.008, "sway discontinuity {jump} at k={k}");
                    }
                    prev_tip_x = cur[5].0;
                    prev = cur;
                }
            }
            for sway in [-0.64, 0.0, 0.64] {
                let mut prev = tail_curve(side, sway, 0.0).0;
                let mut prev_tip_z = prev[5].2;
                for step in 1..=22 {
                    let lift = 1.1 * (f64::from(step) / 22.0);
                    let cur = tail_curve(side, sway, lift).0;
                    assert!(cur[5].2 < prev_tip_z, "tip z did not lift backward");
                    for k in 0..6 {
                        let jump = cur[k].sub(prev[k]).len();
                        assert!(jump < 0.009, "lift discontinuity {jump} at k={k}");
                    }
                    prev_tip_z = cur[5].2;
                    prev = cur;
                }
            }
        }

        // Independence in emitted mesh: changing tails[0] leaves right-side vertices untouched.
        let mut m_a = Mesh::default();
        let mut m_b = Mesh::default();
        draw(&mut m_a, &pal, P(0.0, 0.0, 0.0), id, [[-0.5, 0.1], [0.2, 0.6]]);
        draw(&mut m_b, &pal, P(0.0, 0.0, 0.0), id, [[0.5, 1.0], [0.2, 0.6]]);
        let va = m_a.streams()[0];
        let vb = m_b.streams()[0];
        let mut moved_left = 0usize;
        let mut moved_right = 0usize;
        for ([pa, _, _], [pb, _, _]) in va.iter().zip(vb.iter()) {
            let d = (pa[0] - pb[0]).abs() + (pa[1] - pb[1]).abs() + (pa[2] - pb[2]).abs();
            if d > 1e-6 {
                if pa[0] < 0.0 {
                    moved_left += 1;
                } else {
                    moved_right += 1;
                }
            }
        }
        assert!(moved_left >= 24 && moved_right == 0, "left={moved_left} right={moved_right}");
    }
}
