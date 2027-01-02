//! The burning shed or house built from [`guns_life::fire::House`] and [`Fire::cells`] / [`Fire::patches`].
//! Upright boards with gaps, ribbed corrugated roof on rafters, big ajar barn door, small window,
//! lean-to with stacked firewood, standing stovepipe chimney, melting roof snow, and roof collapse.

use crate::gpu::{DEPTH_COMPARE, DEPTH_FORMAT, HDR_FORMAT};
use crate::{FRAME_WGSL, Gpu, LIGHT_WGSL};
use guns_core::{V3, math, v3};
use guns_life::fire::{Fire, Fuel, House};

const KIND_WALL: f32 = 0.0;
const KIND_FRAME: f32 = 1.0;
const KIND_ROOF: f32 = 2.0;
const KIND_SNOW: f32 = 3.0;
const KIND_DOOR: f32 = 4.0;
const KIND_WINDOW: f32 = 5.0;
const KIND_FIREWOOD: f32 = 6.0;
const KIND_CHIMNEY: f32 = 7.0;
const KIND_FOUNDATION: f32 = 8.0;
const KIND_SIDING: f32 = 9.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct HouseVertex {
    pos: [f32; 3],
    kind: f32,
    norm: [f32; 3],
    seed: f32,
    uv: [f32; 2],
    state: [f32; 4],
    extra: [f32; 4],
}

const ATTRS: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3,
    1 => Float32,
    2 => Float32x3,
    3 => Float32,
    4 => Float32x2,
    5 => Float32x4,
    6 => Float32x4,
];

#[derive(Clone, Copy)]
struct Sample {
    at: V3,
    face: V3,
    is_roof: bool,
    char: f32,
    wet: f32,
    ice: f32,
    hot: f32,
    gone: f32,
    flame: f32,
    left: f32,
}

#[derive(Clone, Copy, Default)]
struct Burn {
    char: f32,
    wet: f32,
    ice: f32,
    hot: f32,
    gone: f32,
    flame: f32,
}

struct HouseBasis {
    at: V3,
    along: V3,
    across: V3,
    length: f64,
    width: f64,
    height: f64,
    eaves: f64,
    rise: f64,
    floor_drop: f64,
    two_story: bool,
    samples: Vec<Sample>,
    interior_glow: f32,
    roof_lost: f32,
}

impl HouseBasis {
    fn new(h: &House, fire: &Fire, ground: impl Fn(f64, f64) -> f64) -> HouseBasis {
        let along = V3::from_heading(h.heading, 0.0);
        let across = v3(along.z, 0.0, -along.x);
        let eaves = h.eaves();
        let rise = h.rise();
        let reach = (h.length.hypot(h.width) * 0.5 + 3.0).powi(2);

        let mut samples = Vec::new();
        let (mut roof_sum, mut roof_n) = (0.0f32, 0u32);
        let (mut glow_sum, mut glow_n) = (0.0f32, 0u32);
        for c in fire.cells() {
            if c.fuel.is_wild() { continue; }
            let d = c.at - h.at;
            if d.x * d.x + d.z * d.z > reach { continue; }
            let holds = if c.fuel == Fuel::Roof { 1.2 } else { 1.6 };
            let s = Sample {
                at: c.at,
                face: c.face,
                is_roof: c.fuel == Fuel::Roof,
                char: ((1.0 - c.left) * 2.5).min(1.0) as f32,
                wet: (c.wet / holds).min(1.0) as f32,
                ice: (c.ice / 8.0).min(1.0) as f32,
                hot: (0.45 * c.heat.min(1.0) + 0.25 * c.coals + 0.4 * c.flame).min(1.0) as f32,
                gone: if c.left <= 0.12 { 1.0 } else { ((0.24 - c.left) / 0.12).clamp(0.0, 1.0) as f32 },
                flame: c.flame as f32,
                left: c.left as f32,
            };
            if s.is_roof {
                roof_sum += 1.0 - s.left;
                roof_n += 1;
            }
            glow_sum += s.flame + 0.45 * s.hot;
            glow_n += 1;
            samples.push(s);
        }

        // Find the lowest terrain corner under the house so the foundation sill never floats on a slope.
        let (hl, hw) = (h.length * 0.5, h.width * 0.5);
        let mut lowest = h.at.y;
        for sx in [-hl - 2.6, 0.0, hl + 0.5] {
            for sz in [-hw - 0.5, hw + 0.5] {
                let p = h.at + along * sx + across * sz;
                lowest = lowest.min(ground(p.x, p.z));
            }
        }
        let floor_drop = (h.at.y - lowest + 0.45).clamp(0.55, 2.2);

        HouseBasis {
            at: h.at,
            along,
            across,
            length: h.length,
            width: h.width,
            height: h.height,
            eaves,
            rise,
            floor_drop,
            two_story: eaves >= 4.8,
            samples,
            interior_glow: if glow_n > 0 { (glow_sum / glow_n as f32 * 2.4).min(1.4) } else { 0.0 },
            roof_lost: if roof_n > 0 { roof_sum / roof_n as f32 } else { 0.0 },
        }
    }

    fn world(&self, x: f64, y: f64, z: f64) -> V3 {
        self.at + self.along * x + V3::UP * y + self.across * z
    }

    fn dir(&self, nx: f64, ny: f64, nz: f64) -> V3 {
        (self.along * nx + V3::UP * ny + self.across * nz).unit()
    }

    /// Interpolated burn state at a world point, preferring patches on the same face/fuel.
    fn burn_at(&self, w: V3, face: V3, is_roof: bool) -> Burn {
        let mut acc = [0.0f32; 6];
        let mut total = 0.0f32;
        for s in &self.samples {
            let d2 = (s.at - w).length_sq() as f32;
            if d2 > 14.0 { continue; }
            let kind_w = if s.is_roof == is_roof { 2.6 } else { 0.45 };
            let face_w = if face.length_sq() > 0.5 { 0.35 + 0.65 * (s.face.dot(face).max(0.0) as f32) } else { 1.0 };
            let weight = kind_w * face_w / (d2 + 0.38);
            acc[0] += s.char * weight;
            acc[1] += s.wet * weight;
            acc[2] += s.ice * weight;
            acc[3] += s.hot * weight;
            acc[4] += s.gone * weight;
            acc[5] += s.flame * weight;
            total += weight;
        }
        if total <= 1e-6 {
            return Burn::default();
        }
        let inv = 1.0 / total;
        Burn {
            char: (acc[0] * inv).min(1.0),
            wet: (acc[1] * inv).min(1.0),
            ice: (acc[2] * inv).min(1.0),
            hot: (acc[3] * inv).min(1.0),
            gone: (acc[4] * inv).min(1.0),
            flame: (acc[5] * inv).min(1.0),
        }
    }

    /// Melt progresses downward from the hottest spot on the roof.
    fn melt_at(&self, x: f64, y: f64, z: f64) -> f32 {
        let w = self.world(x, y, z);
        let local = self.burn_at(w, V3::UP, true);
        // Also check upslope toward the ridge at the same `x`, so melt drains downward from heat above.
        let up_z = z * 0.45;
        let up_y = self.eaves + self.rise * (1.0 - (up_z.abs() / (self.width * 0.5)).min(1.0));
        let above = self.burn_at(self.world(x, up_y, up_z), V3::UP, true);
        let direct = local.hot * 1.35 + local.flame * 1.5 + local.char * 1.2 + local.wet * 0.35;
        let runoff = (above.hot * 0.95 + above.flame * 1.15 + above.char * 0.85) * 0.82;
        direct.max(runoff).min(1.2)
    }

    /// Local roof integrity along one `x` slice, for sagging/collapsing rafters.
    fn bay_left(&self, x: f64) -> f32 {
        let mut sum = 0.0f32;
        let mut wsum = 0.0f32;
        for s in &self.samples {
            if !s.is_roof { continue; }
            let dx = ((s.at - self.at).dot(self.along) - x).abs() as f32;
            if dx < 2.2 {
                let w = 1.0 / (dx * dx + 0.3);
                sum += s.left * w;
                wsum += w;
            }
        }
        if wsum > 0.0 { sum / wsum } else { 1.0 }
    }
}

struct Builder<'a> {
    basis: &'a HouseBasis,
    eye: V3,
    verts: &'a mut Vec<HouseVertex>,
    indices: &'a mut Vec<u32>,
}

type BoxFace = ([f64; 3], [[f64; 3]; 4], [[f32; 2]; 4]);

#[derive(Clone, Copy)]
struct VertMat {
    kind: f32,
    seed: f32,
    gone: f32,
    extra_y: f32,
    open: f32,
}

impl Builder<'_> {
    fn vert(&mut self, w: V3, n: V3, uv: [f32; 2], burn: Burn, m: VertMat) -> u32 {
        let idx = self.verts.len() as u32;
        self.verts.push(HouseVertex {
            pos: (w - self.eye).to_f32(),
            kind: m.kind,
            norm: n.to_f32(),
            seed: m.seed,
            uv,
            state: [burn.char, burn.wet, burn.ice, burn.hot],
            extra: [m.gone, m.extra_y, m.open, burn.flame],
        });
        idx
    }

    fn quad_verts(&mut self, v: [u32; 4]) {
        self.indices.extend_from_slice(&[v[0], v[1], v[2], v[0], v[2], v[3]]);
    }

    /// Axis-aligned box in local house coordinates, lit and charred from nearby patches.
    fn local_box(&mut self, min: [f64; 3], max: [f64; 3], kind: f32, seed: f32, is_roof: bool, allow_gone: bool) {
        let b = self.basis;
        let faces: [BoxFace; 6] = [
            (
                [0.0, 0.0, 1.0],
                [[min[0], min[1], max[2]], [max[0], min[1], max[2]], [max[0], max[1], max[2]], [min[0], max[1], max[2]]],
                [[0.0, 0.0], [(max[0] - min[0]) as f32, 0.0], [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32], [0.0, (max[1] - min[1]) as f32]],
            ),
            (
                [0.0, 0.0, -1.0],
                [[max[0], min[1], min[2]], [min[0], min[1], min[2]], [min[0], max[1], min[2]], [max[0], max[1], min[2]]],
                [[0.0, 0.0], [(max[0] - min[0]) as f32, 0.0], [(max[0] - min[0]) as f32, (max[1] - min[1]) as f32], [0.0, (max[1] - min[1]) as f32]],
            ),
            (
                [1.0, 0.0, 0.0],
                [[max[0], min[1], max[2]], [max[0], min[1], min[2]], [max[0], max[1], min[2]], [max[0], max[1], max[2]]],
                [[0.0, 0.0], [(max[2] - min[2]) as f32, 0.0], [(max[2] - min[2]) as f32, (max[1] - min[1]) as f32], [0.0, (max[1] - min[1]) as f32]],
            ),
            (
                [-1.0, 0.0, 0.0],
                [[min[0], min[1], min[2]], [min[0], min[1], max[2]], [min[0], max[1], max[2]], [min[0], max[1], min[2]]],
                [[0.0, 0.0], [(max[2] - min[2]) as f32, 0.0], [(max[2] - min[2]) as f32, (max[1] - min[1]) as f32], [0.0, (max[1] - min[1]) as f32]],
            ),
            (
                [0.0, 1.0, 0.0],
                [[min[0], max[1], max[2]], [max[0], max[1], max[2]], [max[0], max[1], min[2]], [min[0], max[1], min[2]]],
                [[0.0, 0.0], [(max[0] - min[0]) as f32, 0.0], [(max[0] - min[0]) as f32, (max[2] - min[2]) as f32], [0.0, (max[2] - min[2]) as f32]],
            ),
            (
                [0.0, -1.0, 0.0],
                [[min[0], min[1], min[2]], [max[0], min[1], min[2]], [max[0], min[1], max[2]], [min[0], min[1], max[2]]],
                [[0.0, 0.0], [(max[0] - min[0]) as f32, 0.0], [(max[0] - min[0]) as f32, (max[2] - min[2]) as f32], [0.0, (max[2] - min[2]) as f32]],
            ),
        ];
        for (fnorm, pts, uvs) in faces {
            let n = b.dir(fnorm[0], fnorm[1], fnorm[2]);
            let open = if fnorm[1] < -0.5 { 0.42 } else if fnorm[1] > 0.5 { 0.96 } else { 0.78 };
            let mut idx = [0u32; 4];
            for k in 0..4 {
                let w = b.world(pts[k][0], pts[k][1], pts[k][2]);
                let burn = b.burn_at(w, n, is_roof);
                let g = if allow_gone { burn.gone } else { 0.0 };
                idx[k] = self.vert(w, n, uvs[k], burn, VertMat { kind, seed, gone: g, extra_y: b.interior_glow, open });
            }
            self.quad_verts(idx);
        }
    }

    /// Arbitrary beam from local `a` to local `c`, cross-section `half[0]` × `half[1]`.
    fn beam(&mut self, a: [f64; 3], c: [f64; 3], half: [f64; 2], kind: f32, seed: f32, is_roof: bool) {
        let basis = self.basis;
        let wa = basis.world(a[0], a[1], a[2]);
        let wc = basis.world(c[0], c[1], c[2]);
        let axis = wc - wa;
        let len = axis.length();
        if len < 1e-4 { return; }
        let dir = axis * (1.0 / len);
        let ref_up = if dir.y.abs() < 0.92 { V3::UP } else { basis.along };
        let side = dir.cross(ref_up).unit() * half[0];
        let up = side.unit().cross(dir).unit() * half[1];

        let ring = |p: V3| [p - side - up, p + side - up, p + side + up, p - side + up];
        let ra = ring(wa);
        let rc = ring(wc);
        let burn_a = basis.burn_at(wa, V3::ZERO, is_roof);
        let burn_c = basis.burn_at(wc, V3::ZERO, is_roof);
        let l = len as f32;
        let m = VertMat { kind, seed, gone: 0.0, extra_y: basis.interior_glow, open: 0.72 };
        for f in 0..4 {
            let fn_next = (f + 1) & 3;
            let n = (ra[fn_next] - ra[f]).cross(rc[f] - ra[f]).unit();
            let v0 = self.vert(ra[f], n, [0.0, 0.0], burn_a, m);
            let v1 = self.vert(ra[fn_next], n, [0.18, 0.0], burn_a, m);
            let v2 = self.vert(rc[fn_next], n, [0.18, l], burn_c, m);
            let v3 = self.vert(rc[f], n, [0.0, l], burn_c, m);
            self.quad_verts([v0, v1, v2, v3]);
        }
    }

    /// Subdivided rectangular wall panel with rectangular openings cut out (`[u0, u1, y0, y1]`).
    #[allow(clippy::too_many_arguments)]
    fn wall_panel(
        &mut self,
        fixed_axis_is_z: bool,
        fixed_val: f64,
        sign: f64,
        u_min: f64,
        u_max: f64,
        y_min: f64,
        y_max: f64,
        openings: &[[f64; 4]],
        kind: f32,
        seed: f32,
    ) {
        let b = self.basis;
        let span_u = u_max - u_min;
        let span_y = y_max - y_min;
        // Collect unique grid breakpoints along u and y so openings cut cleanly without T-junctions.
        let mut us = Vec::new();
        let nu = (span_u / 0.72).ceil().max(2.0) as usize;
        for i in 0..=nu { us.push(u_min + span_u * i as f64 / nu as f64); }
        let mut ys = Vec::new();
        let ny = (span_y / 0.72).ceil().max(2.0) as usize;
        for j in 0..=ny { ys.push(y_min + span_y * j as f64 / ny as f64); }
        for &[ou0, ou1, oy0, oy1] in openings {
            for u in [ou0, ou1] { if u > u_min + 0.02 && u < u_max - 0.02 { us.push(u); } }
            for y in [oy0, oy1] { if y > y_min + 0.02 && y < y_max - 0.02 { ys.push(y); } }
        }
        us.sort_by(f64::total_cmp);
        us.dedup_by(|a, b| (*a - *b).abs() < 0.02);
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.02);

        let n = if fixed_axis_is_z { b.dir(0.0, 0.0, sign) } else { b.dir(sign, 0.0, 0.0) };
        let place = |u: f64, y: f64| if fixed_axis_is_z { b.world(u, y, fixed_val) } else { b.world(fixed_val, y, u) };

        for j in 0..ys.len() - 1 {
            let (y0, y1) = (ys[j], ys[j + 1]);
            let ym = 0.5 * (y0 + y1);
            for i in 0..us.len() - 1 {
                let (u0, u1) = (us[i], us[i + 1]);
                let um = 0.5 * (u0 + u1);
                if openings.iter().any(|&[ou0, ou1, oy0, oy1]| um > ou0 && um < ou1 && ym > oy0 && ym < oy1) {
                    continue;
                }
                let pts = [(u0, y0), (u1, y0), (u1, y1), (u0, y1)];
                let order = if (fixed_axis_is_z && sign < 0.0) || (!fixed_axis_is_z && sign > 0.0) {
                    [0, 3, 2, 1]
                } else {
                    [0, 1, 2, 3]
                };
                let mut idx = [0u32; 4];
                for (slot, k) in order.into_iter().enumerate() {
                    let (u, y) = pts[k];
                    let w = place(u, y);
                    let burn = b.burn_at(w, n, false);
                    let open = (0.64 + 0.30 * (y / b.height).clamp(0.0, 1.0)) as f32;
                    idx[slot] = self.vert(w, n, [(u - u_min) as f32, y as f32], burn, VertMat { kind, seed, gone: burn.gone, extra_y: b.interior_glow, open });
                }
                self.quad_verts(idx);
            }
        }
    }

    /// Gable triangle wall above `eaves` at `x = ±hl`, optionally with a small loft window cutout.
    fn gable(&mut self, x: f64, sign: f64, kind: f32, seed: f32, vent: Option<[f64; 4]>) {
        let b = self.basis;
        let hw = b.width * 0.5;
        let n = b.dir(sign, 0.0, 0.0);
        let cols = 8usize;
        let rows = 4usize;
        for j in 0..rows {
            let t0 = j as f64 / rows as f64;
            let t1 = (j + 1) as f64 / rows as f64;
            let y0 = b.eaves + b.rise * t0;
            let y1 = b.eaves + b.rise * t1;
            let w0 = hw * (1.0 - t0);
            let w1 = hw * (1.0 - t1);
            for i in 0..cols {
                let s0 = i as f64 / cols as f64 * 2.0 - 1.0;
                let s1 = (i + 1) as f64 / cols as f64 * 2.0 - 1.0;
                let (z00, z10) = (s0 * w0, s1 * w0);
                let (z01, z11) = (s0 * w1, s1 * w1);
                let zm = 0.25 * (z00 + z10 + z01 + z11);
                let ym = 0.5 * (y0 + y1);
                if let Some([vz0, vz1, vy0, vy1]) = vent && zm > vz0 && zm < vz1 && ym > vy0 && ym < vy1 {
                    continue;
                }
                let pts = [(z00, y0), (z10, y0), (z11, y1), (z01, y1)];
                let order = if sign > 0.0 { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
                let mut idx = [0u32; 4];
                for (slot, k) in order.into_iter().enumerate() {
                    let (z, y) = pts[k];
                    let w = b.world(x, y, z);
                    let burn = b.burn_at(w, n, false);
                    idx[slot] = self.vert(w, n, [(z + hw) as f32, y as f32], burn, VertMat { kind, seed, gone: burn.gone, extra_y: b.interior_glow, open: 0.88 });
                }
                self.quad_verts(idx);
            }
        }
    }

    /// Framed window with protruding wooden sill, outer casing, and mullioned glass pane.
    fn window_on_z(&mut self, z: f64, sign: f64, rect: [f64; 4], seed: f32) {
        let [x0, x1, y0, y1] = rect;
        let b = self.basis;
        let t = 0.09;
        let out = z + sign * 0.05;
        let inn = z - sign * 0.07;
        let (za, zb) = (inn.min(out), inn.max(out));
        self.local_box([x0 - t, y0 - t, za - 0.02], [x1 + t, y0 + 0.02, zb + 0.04], KIND_FRAME, seed, false, false);
        self.local_box([x0 - t, y1 - 0.02, za], [x1 + t, y1 + t, zb], KIND_FRAME, seed, false, false);
        self.local_box([x0 - t, y0, za], [x0 + 0.02, y1, zb], KIND_FRAME, seed, false, false);
        self.local_box([x1 - 0.02, y0, za], [x1 + t, y1, zb], KIND_FRAME, seed, false, false);
        let gz = z - sign * 0.01;
        let n = b.dir(0.0, 0.0, sign);
        let center_w = b.world(0.5 * (x0 + x1), 0.5 * (y0 + y1), gz);
        let cb = b.burn_at(center_w, n, false);
        let w_glow = (b.interior_glow * 0.25 + cb.hot * 0.95 + cb.flame * 0.85).min(1.2);
        let pts = [(x0, y0, 0.0, 0.0), (x1, y0, 1.0, 0.0), (x1, y1, 1.0, 1.0), (x0, y1, 0.0, 1.0)];
        let order = if sign < 0.0 { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
        let mut idx = [0u32; 4];
        for (slot, k) in order.into_iter().enumerate() {
            let (x, y, u, v) = pts[k];
            let w = b.world(x, y, gz);
            let burn = b.burn_at(w, n, false);
            idx[slot] = self.vert(w, n, [u, v], burn, VertMat { kind: KIND_WINDOW, seed, gone: burn.gone, extra_y: w_glow, open: 0.85 });
        }
        self.quad_verts(idx);
    }

    fn window_on_x(&mut self, x: f64, sign: f64, rect: [f64; 4], seed: f32) {
        let [z0, z1, y0, y1] = rect;
        let b = self.basis;
        let t = 0.09;
        let out = x + sign * 0.05;
        let inn = x - sign * 0.07;
        let (xa, xb) = (inn.min(out), inn.max(out));
        self.local_box([xa - 0.02, y0 - t, z0 - t], [xb + 0.04, y0 + 0.02, z1 + t], KIND_FRAME, seed, false, false);
        self.local_box([xa, y1 - 0.02, z0 - t], [xb, y1 + t, z1 + t], KIND_FRAME, seed, false, false);
        self.local_box([xa, y0, z0 - t], [xb, y1, z0 + 0.02], KIND_FRAME, seed, false, false);
        self.local_box([xa, y0, z1 - 0.02], [xb, y1, z1 + t], KIND_FRAME, seed, false, false);
        let gx = x - sign * 0.01;
        let n = b.dir(sign, 0.0, 0.0);
        let center_w = b.world(gx, 0.5 * (y0 + y1), 0.5 * (z0 + z1));
        let cb = b.burn_at(center_w, n, false);
        let w_glow = (b.interior_glow * 0.25 + cb.hot * 0.95 + cb.flame * 0.85).min(1.2);
        let pts = [(z0, y0, 0.0, 0.0), (z1, y0, 1.0, 0.0), (z1, y1, 1.0, 1.0), (z0, y1, 0.0, 1.0)];
        let order = if sign > 0.0 { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
        let mut idx = [0u32; 4];
        for (slot, k) in order.into_iter().enumerate() {
            let (z, y, u, v) = pts[k];
            let w = b.world(gx, y, z);
            let burn = b.burn_at(w, n, false);
            idx[slot] = self.vert(w, n, [u, v], burn, VertMat { kind: KIND_WINDOW, seed, gone: burn.gone, extra_y: w_glow, open: 0.85 });
        }
        self.quad_verts(idx);
    }

    /// A hinged wooden door leaf pivoted about `hinge_x` at `z`, swung outward by `angle` radians.
    #[allow(clippy::too_many_arguments)]
    fn door_leaf(&mut self, hinge_x: f64, dir_x: f64, z: f64, sign: f64, wide: f64, y0: f64, y1: f64, angle: f64, seed: f32) {
        let b = self.basis;
        let (sa, ca) = math::sin_cos(angle);
        // Leaf runs along `(dir_x * ca, sign * sa)` in `(x, z)`, thickness `0.06 m`.
        let dx = dir_x * ca * wide;
        let dz = sign * sa * wide;
        let nx = -sign * dir_x * sa;
        let nz = sign * ca;
        let thick = 0.03;
        for side in [-1.0, 1.0] {
            let n = b.dir(nx * side, 0.0, nz * side);
            let off_x = nx * side * thick;
            let off_z = nz * side * thick;
            let pts = [
                (hinge_x + off_x, y0, z + off_z, 0.0f32, 0.0f32),
                (hinge_x + dx + off_x, y0, z + dz + off_z, 1.0, 0.0),
                (hinge_x + dx + off_x, y1, z + dz + off_z, 1.0, 1.0),
                (hinge_x + off_x, y1, z + off_z, 0.0, 1.0),
            ];
            let flip = (side * dir_x * sign) < 0.0;
            let order = if flip { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
            let mut idx = [0u32; 4];
            for (slot, k) in order.into_iter().enumerate() {
                let (x, y, pz, u, v) = pts[k];
                let w = b.world(x, y, pz);
                let burn = b.burn_at(w, n, false);
                idx[slot] = self.vert(w, n, [u, v], burn, VertMat { kind: KIND_DOOR, seed, gone: burn.gone, extra_y: b.interior_glow, open: 0.80 });
            }
            self.quad_verts(idx);
        }
        // Outer vertical edge strip so the open door has crisp 3D thickness.
        let n = b.dir(dir_x * ca, 0.0, sign * sa);
        let p0 = b.world(hinge_x + dx - nx * thick, y0, z + dz - nz * thick);
        let p1 = b.world(hinge_x + dx + nx * thick, y0, z + dz + nz * thick);
        let p2 = b.world(hinge_x + dx + nx * thick, y1, z + dz + nz * thick);
        let p3 = b.world(hinge_x + dx - nx * thick, y1, z + dz - nz * thick);
        let burn = b.burn_at(p0, n, false);
        let m = VertMat { kind: KIND_FRAME, seed, gone: 0.0, extra_y: b.interior_glow, open: 0.78 };
        let v0 = self.vert(p0, n, [0.0, 0.0], burn, m);
        let v1 = self.vert(p1, n, [0.06, 0.0], burn, m);
        let v2 = self.vert(p2, n, [0.06, (y1 - y0) as f32], burn, m);
        let v3 = self.vert(p3, n, [0.0, (y1 - y0) as f32], burn, m);
        self.quad_verts([v0, v1, v2, v3]);
    }

    /// Standing metal chimney stovepipe with roof collar and conical rain cap.
    fn chimney(&mut self, cx: f64, cz: f64, y_bot: f64, y_roof: f64, y_top: f64) {
        let b = self.basis;
        let sides = 12usize;
        let r = 0.13;
        // Main stovepipe cylinder.
        for i in 0..sides {
            let a0 = i as f64 / sides as f64 * math::TAU;
            let a1 = (i + 1) as f64 / sides as f64 * math::TAU;
            let (s0, c0) = math::sin_cos(a0);
            let (s1, c1) = math::sin_cos(a1);
            let n0 = b.dir(c0, 0.0, s0);
            let n1 = b.dir(c1, 0.0, s1);
            let w00 = b.world(cx + c0 * r, y_bot, cz + s0 * r);
            let w10 = b.world(cx + c1 * r, y_bot, cz + s1 * r);
            let w11 = b.world(cx + c1 * r, y_top, cz + s1 * r);
            let w01 = b.world(cx + c0 * r, y_top, cz + s0 * r);
            let burn_b = b.burn_at(w00, n0, true);
            let burn_t = b.burn_at(w01, n0, true);
            let mb = VertMat { kind: KIND_CHIMNEY, seed: 0.0, gone: 0.0, extra_y: 0.0, open: 0.90 };
            let mt = VertMat { open: 1.0, ..mb };
            let v0 = self.vert(w00, n0, [i as f32 / sides as f32, 0.0], burn_b, mb);
            let v1 = self.vert(w10, n1, [(i + 1) as f32 / sides as f32, 0.0], burn_b, mb);
            let v2 = self.vert(w11, n1, [(i + 1) as f32 / sides as f32, 1.0], burn_t, mt);
            let v3 = self.vert(w01, n0, [i as f32 / sides as f32, 1.0], burn_t, mt);
            self.quad_verts([v0, v1, v2, v3]);
        }
        // Flashing collar at the roof line.
        let r_col = 0.24;
        for i in 0..sides {
            let a0 = i as f64 / sides as f64 * math::TAU;
            let a1 = (i + 1) as f64 / sides as f64 * math::TAU;
            let (s0, c0) = math::sin_cos(a0);
            let (s1, c1) = math::sin_cos(a1);
            let n0 = b.dir(c0 * 0.7, 0.7, s0 * 0.7);
            let n1 = b.dir(c1 * 0.7, 0.7, s1 * 0.7);
            let w00 = b.world(cx + c0 * r_col, y_roof - 0.06, cz + s0 * r_col);
            let w10 = b.world(cx + c1 * r_col, y_roof - 0.06, cz + s1 * r_col);
            let w11 = b.world(cx + c1 * (r + 0.02), y_roof + 0.24, cz + s1 * (r + 0.02));
            let w01 = b.world(cx + c0 * (r + 0.02), y_roof + 0.24, cz + s0 * (r + 0.02));
            let burn = b.burn_at(w00, n0, true);
            let mc = VertMat { kind: KIND_CHIMNEY, seed: 0.1, gone: 0.0, extra_y: 0.0, open: 0.95 };
            let v0 = self.vert(w00, n0, [0.0, 0.3], burn, mc);
            let v1 = self.vert(w10, n1, [0.2, 0.3], burn, mc);
            let v2 = self.vert(w11, n1, [0.2, 0.5], burn, mc);
            let v3 = self.vert(w01, n0, [0.0, 0.5], burn, mc);
            self.quad_verts([v0, v1, v2, v3]);
        }
        // Conical rain cap above the pipe mouth.
        let cap_y = y_top + 0.14;
        let cap_r = 0.24;
        let tip = b.world(cx, cap_y + 0.16, cz);
        let burn_t = b.burn_at(tip, V3::UP, true);
        let mcap = VertMat { kind: KIND_CHIMNEY, seed: 0.2, gone: 0.0, extra_y: 0.0, open: 1.0 };
        let tip_v = self.vert(tip, V3::UP, [0.5, 1.0], burn_t, mcap);
        for i in 0..sides {
            let a0 = i as f64 / sides as f64 * math::TAU;
            let a1 = (i + 1) as f64 / sides as f64 * math::TAU;
            let (s0, c0) = math::sin_cos(a0);
            let (s1, c1) = math::sin_cos(a1);
            let n0 = b.dir(c0 * 0.6, 0.8, s0 * 0.6);
            let n1 = b.dir(c1 * 0.6, 0.8, s1 * 0.6);
            let w0 = b.world(cx + c0 * cap_r, cap_y, cz + s0 * cap_r);
            let w1 = b.world(cx + c1 * cap_r, cap_y, cz + s1 * cap_r);
            let v0 = self.vert(w0, n0, [0.0, 0.9], burn_t, mcap);
            let v1 = self.vert(w1, n1, [0.2, 0.9], burn_t, mcap);
            self.indices.extend_from_slice(&[v0, v1, tip_v]);
        }
        // 3 tiny cap standoff struts.
        for k in 0..3 {
            let a = k as f64 * math::TAU / 3.0;
            let (sa, ca) = math::sin_cos(a);
            self.beam(
                [cx + ca * r, y_top - 0.02, cz + sa * r],
                [cx + ca * (cap_r * 0.72), cap_y + 0.03, cz + sa * (cap_r * 0.72)],
                [0.015, 0.015], KIND_CHIMNEY, 0.3, true,
            );
        }
    }

    fn build(&mut self) {
        let b = self.basis;
        let (hl, hw) = (b.length * 0.5, b.width * 0.5);
        let eaves = b.eaves;
        let rise = b.rise;
        let height = b.height;
        let wall_kind = if b.two_story { KIND_SIDING } else { KIND_WALL };

        // 1. Foundation sill (reaches deep into any slope) + interior floor / ember bed.
        let sill_bot = -b.floor_drop;
        let sill_top = 0.16;
        let sill_t = 0.26;
        self.local_box([-hl - 0.06, sill_bot, hw - sill_t], [hl + 0.06, sill_top, hw + 0.06], KIND_FOUNDATION, 0.0, false, false);
        self.local_box([-hl - 0.06, sill_bot, -hw - 0.06], [hl + 0.06, sill_top, -hw + sill_t], KIND_FOUNDATION, 0.0, false, false);
        self.local_box([hl - sill_t, sill_bot, -hw], [hl + 0.06, sill_top, hw], KIND_FOUNDATION, 0.0, false, false);
        self.local_box([-hl - 0.06, sill_bot, -hw], [-hl + sill_t, sill_top, hw], KIND_FOUNDATION, 0.0, false, false);
        // Subdivided interior floor slab (shows glowing ash & coals through holes and open door!).
        let (fx, fz) = (6usize, 4usize);
        for j in 0..fz {
            let z0 = -hw + 0.15 + (b.width - 0.30) * j as f64 / fz as f64;
            let z1 = -hw + 0.15 + (b.width - 0.30) * (j + 1) as f64 / fz as f64;
            for i in 0..fx {
                let x0 = -hl + 0.15 + (b.length - 0.30) * i as f64 / fx as f64;
                let x1 = -hl + 0.15 + (b.length - 0.30) * (i + 1) as f64 / fx as f64;
                let pts = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)];
                let mut idx = [0u32; 4];
                for (k, (x, z)) in pts.into_iter().enumerate() {
                    let w = b.world(x, sill_top - 0.02, z);
                    let burn = b.burn_at(w, V3::UP, false);
                    idx[k] = self.vert(w, V3::UP, [x as f32, z as f32], burn, VertMat { kind: KIND_FOUNDATION, seed: 1.0, gone: 0.0, extra_y: b.interior_glow, open: 0.45 });
                }
                self.quad_verts(idx);
            }
        }

        // 2. Define openings (doors & windows) based on shed vs two-floor house.
        let mut front_open: Vec<[f64; 4]> = Vec::new();
        let mut back_open: Vec<[f64; 4]> = Vec::new();
        let mut north_open: Vec<[f64; 4]> = Vec::new();
        let mut south_open: Vec<[f64; 4]> = Vec::new();

        if !b.two_story {
            // Big double barn door on the road-facing (+across) wall.
            let door_w = (b.length * 0.24).clamp(2.2, 2.8);
            let door_h = (eaves - 0.72).clamp(2.1, 2.65);
            let dx0 = -hl * 0.42;
            let dx1 = dx0 + door_w;
            front_open.push([dx0, dx1, sill_top, sill_top + door_h]);
            // Heavy door frame & lintel.
            self.local_box([dx0 - 0.14, sill_top, hw - 0.16], [dx0 + 0.02, sill_top + door_h, hw + 0.08], KIND_FRAME, 0.2, false, false);
            self.local_box([dx1 - 0.02, sill_top, hw - 0.16], [dx1 + 0.14, sill_top + door_h, hw + 0.08], KIND_FRAME, 0.2, false, false);
            self.local_box([dx0 - 0.18, sill_top + door_h - 0.02, hw - 0.18], [dx1 + 0.18, sill_top + door_h + 0.18, hw + 0.10], KIND_FRAME, 0.2, false, false);
            // Two hinged leaves: left barely cracked (8°), right swung ajar (32°) so both leaf & interior read cleanly.
            let leaf_w = door_w * 0.49;
            self.door_leaf(dx0 + 0.02, 1.0, hw + 0.03, 1.0, leaf_w, sill_top + 0.02, sill_top + door_h - 0.02, 0.14, 0.1);
            self.door_leaf(dx1 - 0.02, -1.0, hw + 0.03, 1.0, leaf_w, sill_top + 0.02, sill_top + door_h - 0.02, 0.56, 0.6);

            // Small mullioned window on the road-facing wall (right of the barn door).
            let wx0 = (dx1 + 1.4).min(hl - 1.9);
            let wx1 = wx0 + 1.15;
            let (wy0, wy1) = (1.28, (eaves - 0.95).clamp(2.15, 2.35));
            front_open.push([wx0, wx1, wy0, wy1]);
            self.window_on_z(hw, 1.0, [wx0, wx1, wy0, wy1], 1.0);

            // Back-wall small window.
            let bwx0 = -0.6;
            let bwx1 = 0.6;
            back_open.push([bwx0, bwx1, wy0, wy1]);
            self.window_on_z(-hw, -1.0, [bwx0, bwx1, wy0, wy1], 2.0);

            // North gable-end window (+along, where the fire starts and faces the road approach!).
            north_open.push([-0.55, 0.55, 1.35, 2.28]);
            self.window_on_x(hl, 1.0, [-0.55, 0.55, 1.35, 2.28], 3.0);
        } else {
            // Two-floor house: front entry door + stoop + ground and upper floor windows on all sides.
            let door_w = 1.12;
            let door_h = 2.18;
            front_open.push([-0.5 * door_w, 0.5 * door_w, sill_top, sill_top + door_h]);
            self.local_box([-0.5 * door_w - 0.12, sill_top, hw - 0.14], [0.5 * door_w + 0.12, sill_top + door_h + 0.14, hw + 0.08], KIND_FRAME, 0.2, false, false);
            self.door_leaf(-0.5 * door_w + 0.02, 1.0, hw + 0.03, 1.0, door_w - 0.04, sill_top + 0.02, sill_top + door_h - 0.02, 0.22, 0.4);
            // Small porch roof & posts over the front door.
            let py = sill_top + door_h + 0.45;
            self.local_box([-1.3, sill_bot, hw], [1.3, sill_top, hw + 1.5], KIND_FOUNDATION, 0.0, false, false);
            for sx in [-1.1, 1.1] {
                self.local_box([sx - 0.08, sill_top, hw + 1.25], [sx + 0.08, py, hw + 1.41], KIND_FRAME, 0.3, false, false);
            }
            self.local_box([-1.35, py, hw], [1.35, py + 0.18, hw + 1.55], KIND_ROOF, 0.3, true, true);
            // Mid-floor belt trim band.
            let mid_y = eaves * 0.5;
            self.local_box([-hl - 0.05, mid_y - 0.08, hw - 0.02], [hl + 0.05, mid_y + 0.08, hw + 0.06], KIND_FRAME, 55.0, false, false);
            self.local_box([-hl - 0.05, mid_y - 0.08, -hw - 0.06], [hl + 0.05, mid_y + 0.08, -hw + 0.02], KIND_FRAME, 55.0, false, false);

            let cols = ((b.length / 3.2).round() as usize).clamp(2, 4);
            for floor_i in 0..2 {
                let y0 = if floor_i == 0 { 1.05 } else { mid_y + 0.85 };
                let y1 = y0 + 1.25;
                for c in 0..cols {
                    let cx = -hl + b.length * (c as f64 + 0.5) / cols as f64;
                    if floor_i == 0 && cx.abs() < 1.35 { continue; }
                    let (x0, x1) = (cx - 0.55, cx + 0.55);
                    front_open.push([x0, x1, y0, y1]);
                    self.window_on_z(hw, 1.0, [x0, x1, y0, y1], (floor_i * 8 + c) as f32);
                    back_open.push([x0, x1, y0, y1]);
                    self.window_on_z(-hw, -1.0, [x0, x1, y0, y1], (floor_i * 8 + c + 16) as f32);
                }
                for (end_sign, end_x, list) in [(1.0, hl, &mut north_open), (-1.0, -hl, &mut south_open)] {
                    for s in [-1.0, 1.0] {
                        let cz = s * hw * 0.45;
                        list.push([cz - 0.52, cz + 0.52, y0, y1]);
                        self.window_on_x(end_x, end_sign, [cz - 0.52, cz + 0.52, y0, y1], (floor_i * 4 + 32) as f32);
                    }
                }
            }
        }

        // 3. Structural timber skeleton (corner posts, wall studs, top plates, tie beams, gable king posts).
        let post_r = 0.11;
        let trim_seed = if b.two_story { 55.0 } else { 0.1 };
        for sx in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let (px, pz) = (sx * (hl - 0.06), sz * (hw - 0.06));
                self.local_box([px - post_r, 0.0, pz - post_r], [px + post_r, eaves + 0.05, pz + post_r], KIND_FRAME, trim_seed, false, false);
            }
        }
        // Intermediate interior wall studs along long walls (recessed 0.08 m inside wall boards so visible through holes!).
        let stud_bays = (b.length / 2.1).round().max(3.0) as usize;
        for i in 1..stud_bays {
            let x = -hl + b.length * i as f64 / stud_bays as f64;
            for (sz, opens) in [(1.0, &front_open), (-1.0, &back_open)] {
                if opens.iter().any(|&[u0, u1, _, _]| x > u0 - 0.18 && x < u1 + 0.18) { continue; }
                let pz = sz * (hw - 0.11);
                self.local_box([x - 0.065, sill_top, pz - 0.065], [x + 0.065, eaves, pz + 0.065], KIND_FRAME, i as f32, false, false);
            }
        }
        // End-wall studs & gable king posts.
        for (sx, opens) in [(1.0, &north_open), (-1.0, &south_open)] {
            let px = sx * (hl - 0.11);
            for sz in [-0.55, 0.55] {
                let z = sz * hw;
                if opens.iter().any(|&[u0, u1, _, _]| z > u0 - 0.18 && z < u1 + 0.18) { continue; }
                self.local_box([px - 0.065, sill_top, z - 0.065], [px + 0.065, eaves + rise * (1.0 - sz.abs()), z + 0.065], KIND_FRAME, 2.0, false, false);
            }
            // Gable king post (from tie beam up to ridge).
            self.local_box([px - 0.075, eaves - 0.10, -0.075], [px + 0.075, height - 0.05, 0.075], KIND_FRAME, 2.5, false, false);
        }
        // Top plates along eaves & end walls.
        self.local_box([-hl - 0.08, eaves - 0.16, hw - 0.20], [hl + 0.08, eaves + 0.02, hw + 0.02], KIND_FRAME, 0.3, false, false);
        self.local_box([-hl - 0.08, eaves - 0.16, -hw - 0.02], [hl + 0.08, eaves + 0.02, -hw + 0.20], KIND_FRAME, 0.3, false, false);
        self.local_box([hl - 0.20, eaves - 0.16, -hw], [hl + 0.02, eaves + 0.02, hw], KIND_FRAME, 0.3, false, false);
        self.local_box([-hl - 0.02, eaves - 0.16, -hw], [-hl + 0.20, eaves + 0.02, hw], KIND_FRAME, 0.3, false, false);
        // Cross tie beams spanning the interior at eaves height.
        let ties = (b.length / 2.6).round().max(3.0) as usize;
        for i in 0..=ties {
            let x = -hl + 0.12 + (b.length - 0.24) * i as f64 / ties as f64;
            self.local_box([x - 0.07, eaves - 0.18, -hw + 0.10], [x + 0.07, eaves - 0.02, hw - 0.10], KIND_FRAME, 3.0 + i as f32, false, false);
        }

        // 4. Walls (upright boards with gaps on shed; clapboard siding on two-floor house) + gables.
        self.wall_panel(true, hw, 1.0, -hl, hl, sill_top, eaves, &front_open, wall_kind, 0.1);
        self.wall_panel(true, -hw, -1.0, -hl, hl, sill_top, eaves, &back_open, wall_kind, 0.4);
        self.wall_panel(false, hl, 1.0, -hw, hw, sill_top, eaves, &north_open, wall_kind, 0.7);
        self.wall_panel(false, -hl, -1.0, -hw, hw, sill_top, eaves, &south_open, wall_kind, 0.9);
        let loft_vent = (!b.two_story).then_some([-0.42, 0.42, eaves + 0.25, eaves + 0.92]);
        self.gable(hl, 1.0, wall_kind, 0.7, loft_vent);
        if let Some(rect) = loft_vent {
            self.window_on_x(hl, 1.0, rect, 4.0);
        }
        self.gable(-hl, -1.0, wall_kind, 0.9, None);

        // 5. Roof rafters, ridge beam, purlins, fascia, corrugated roof sheets, and melting snow blanket.
        let eave_over = 0.48;
        let gable_over = 0.36;
        let slope_drop = rise * (eave_over / hw);
        let eave_z = hw + eave_over;
        let eave_y = eaves - slope_drop;
        let roof_x0 = -hl - gable_over;
        let roof_x1 = hl + gable_over;

        // Ridge beam (sags/breaks in bays where the roof is burnt through).
        let ridge_segs = 8usize;
        for i in 0..ridge_segs {
            let xa = roof_x0 + (roof_x1 - roof_x0) * i as f64 / ridge_segs as f64;
            let xb = roof_x0 + (roof_x1 - roof_x0) * (i + 1) as f64 / ridge_segs as f64;
            let left_m = b.bay_left(0.5 * (xa + xb));
            if left_m < 0.14 { continue; }
            let sag_a = (1.0 - (b.bay_left(xa) / 0.35).min(1.0)) as f64 * 0.45;
            let sag_b = (1.0 - (b.bay_left(xb) / 0.35).min(1.0)) as f64 * 0.45;
            self.beam([xa, height - 0.14 - sag_a, 0.0], [xb, height - 0.14 - sag_b, 0.0], [0.06, 0.11], KIND_FRAME, 5.0, true);
        }

        // Exposed rafters every ~1.25 m on both slopes — snap & angle inward when burnt through!
        let n_rafters = (b.length / 1.25).round().max(6.0) as usize;
        for i in 0..=n_rafters {
            let x = -hl + b.length * i as f64 / n_rafters as f64;
            let left = b.bay_left(x);
            let collapse = ((0.26 - left) / 0.16).clamp(0.0, 1.0) as f64;
            for side in [-1.0, 1.0] {
                if collapse < 0.55 {
                    let sag = collapse * 0.45;
                    self.beam(
                        [x, height - 0.08 - sag, 0.0],
                        [x, eave_y - 0.06, side * eave_z],
                        [0.045, 0.08], KIND_FRAME, 6.0 + i as f32 * 0.1, true,
                    );
                } else {
                    // Broken charred rafter stub at the eaves + fallen broken half angled down inside!
                    let stub_t = 0.28 + 0.14 * ((i * 7) % 3) as f64 * 0.5;
                    let mid_z = side * (eave_z - (eave_z * stub_t));
                    let mid_y = eave_y + (height - eave_y) * stub_t;
                    self.beam(
                        [x, eave_y - 0.06, side * eave_z],
                        [x, mid_y - 0.22, mid_z],
                        [0.045, 0.08], KIND_FRAME, 6.0 + i as f32 * 0.1, true,
                    );
                    // Fallen charred rafter leaning from floor up toward the broken wall!
                    self.beam(
                        [x + 0.15 * side, sill_top + 0.08, side * 0.35],
                        [x - 0.10 * side, eaves * 0.55, side * (hw - 0.22)],
                        [0.045, 0.075], KIND_FRAME, 6.5 + i as f32 * 0.1, true,
                    );
                }
            }
        }

        // Horizontal roof purlins (3 per slope, skipped where roof collapsed).
        for side in [-1.0, 1.0] {
            for pt in [0.22, 0.52, 0.82] {
                let pz = side * hw * (1.0 - pt);
                let py = eaves + rise * pt - 0.01;
                for seg in 0..6 {
                    let xa = roof_x0 + (roof_x1 - roof_x0) * seg as f64 / 6.0;
                    let xb = roof_x0 + (roof_x1 - roof_x0) * (seg + 1) as f64 / 6.0;
                    if b.bay_left(0.5 * (xa + xb)) < 0.20 { continue; }
                    self.beam([xa, py, pz], [xb, py, pz], [0.035, 0.035], KIND_FRAME, 7.0, true);
                }
            }
        }

        // Eave fascia boards along both sides.
        for side in [-1.0, 1.0] {
            let fz = side * (eave_z + 0.02);
            self.local_box([roof_x0, eave_y - 0.14, fz - 0.025], [roof_x1, eave_y + 0.04, fz + 0.025], KIND_FRAME, 7.5, true, false);
        }

        // Corrugated ribbed sheet-metal roof + melting snow blanket on both slopes.
        let (rc, rr) = (16usize, 6usize);
        for side in [-1.0, 1.0] {
            let slope_n = b.dir(0.0, hw, side * rise);
            for j in 0..rr {
                let t0 = j as f64 / rr as f64;
                let t1 = (j + 1) as f64 / rr as f64;
                for i in 0..rc {
                    let s0 = i as f64 / rc as f64;
                    let s1 = (i + 1) as f64 / rc as f64;
                    let x0 = roof_x0 + (roof_x1 - roof_x0) * s0;
                    let x1 = roof_x0 + (roof_x1 - roof_x0) * s1;
                    let corners = [(x0, t0), (x1, t0), (x1, t1), (x0, t1)];
                    let order = if side > 0.0 { [0, 1, 2, 3] } else { [0, 3, 2, 1] };

                    // Sheet metal panel (sags slightly as `gone` rises).
                    let mut idx = [0u32; 4];
                    for (slot, k) in order.into_iter().enumerate() {
                        let (x, t) = corners[k];
                        let z = side * eave_z * (1.0 - t);
                        let base_y = eave_y + (height - eave_y) * t + 0.03;
                        let w0 = b.world(x, base_y, z);
                        let burn = b.burn_at(w0, slope_n, true);
                        let sag = (burn.gone * burn.gone) as f64 * 0.42 * (1.0 - (t - 0.5).abs() * 1.4).max(0.1);
                        let w = w0 - V3::UP * sag;
                        let uv = [(x - roof_x0) as f32, (t * eave_z.hypot(height - eave_y)) as f32];
                        idx[slot] = self.vert(w, slope_n, uv, burn, VertMat { kind: KIND_ROOF, seed: side as f32, gone: burn.gone, extra_y: b.interior_glow, open: 0.96 });
                    }
                    self.quad_verts(idx);

                    // Snow blanket lying atop the metal roof — melts downward from heat!
                    let mut s_idx = [0u32; 4];
                    let mut any_snow = false;
                    for (slot, k) in order.into_iter().enumerate() {
                        let (x, t) = corners[k];
                        let z = side * (eave_z + 0.07) * (1.0 - t);
                        let melt = b.melt_at(x, eave_y + (height - eave_y) * t, z);
                        if melt < 0.95 { any_snow = true; }
                        let edge_lip = if t < 0.08 { 0.06 } else { 0.0 };
                        let thick = (0.19 * (1.0 - (melt as f64 * 0.7).min(0.85)) - edge_lip).max(0.03);
                        let y = eave_y + (height - eave_y) * t + 0.04 + thick;
                        let w = b.world(x, y, z);
                        let burn = b.burn_at(w, slope_n, true);
                        let uv = [(x - roof_x0) as f32, (t * eave_z.hypot(height - eave_y)) as f32];
                        s_idx[slot] = self.vert(w, slope_n, uv, burn, VertMat { kind: KIND_SNOW, seed: side as f32 * 0.5 + 0.5, gone: 0.0, extra_y: melt, open: 1.0 });
                    }
                    if any_snow {
                        self.quad_verts(s_idx);
                    }
                }
            }
        }

        // Fallen collapsed corrugated roof sheets lying tilted inside the ruin when roof_lost is high!
        if b.roof_lost > 0.35 {
            let pieces = ((b.roof_lost - 0.30) * 6.0).clamp(1.0, 4.0) as usize;
            for p in 0..pieces {
                let cx = -hl * 0.55 + p as f64 * (b.length * 0.30);
                let side = if p % 2 == 0 { 1.0 } else { -1.0 };
                let x0 = (cx - 1.4).max(-hl + 0.3);
                let x1 = (cx + 1.4).min(hl - 0.3);
                let (za, ya) = (side * 0.25, sill_top + 0.14);
                let (zb, yb) = (side * (hw - 0.35), sill_top + 1.35 + 0.3 * (p % 2) as f64);
                let n = b.dir(0.0, (zb - za).abs(), -side * (yb - ya));
                let corners = [(x0, ya, za, 0.0f32, 0.0f32), (x1, ya, za, (x1 - x0) as f32, 0.0), (x1, yb, zb, (x1 - x0) as f32, 2.4), (x0, yb, zb, 0.0, 2.4)];
                let mut idx = [0u32; 4];
                for (k, (x, y, z, u, v)) in corners.into_iter().enumerate() {
                    let w = b.world(x, y, z);
                    let mut burn = b.burn_at(w, n, true);
                    burn.char = burn.char.max(0.75);
                    idx[k] = self.vert(w, n, [u, v], burn, VertMat { kind: KIND_ROOF, seed: 4.0 + p as f32, gone: 0.0, extra_y: b.interior_glow, open: 0.72 });
                }
                self.quad_verts(idx);
            }
        }

        // 6. Lean-to with stacked firewood on the `-along` (South) gable end (for sheds).
        if !b.two_story {
            let lt_len = 2.55;
            let lt_x0 = -hl - lt_len;
            let lt_x1 = -hl;
            let lt_z0 = -hw + 0.35;
            let lt_z1 = hw - 0.35;
            let lt_y_high = eaves - 0.25;
            let lt_y_low = 2.08;
            // 3 outer timber posts + top header beam.
            for z in [lt_z0 + 0.12, 0.0, lt_z1 - 0.12] {
                self.local_box([lt_x0 + 0.08, -b.floor_drop * 0.5, z - 0.08], [lt_x0 + 0.24, lt_y_low + 0.04, z + 0.08], KIND_FRAME, 8.0, false, false);
            }
            self.local_box([lt_x0 + 0.06, lt_y_low - 0.08, lt_z0], [lt_x0 + 0.26, lt_y_low + 0.08, lt_z1], KIND_FRAME, 8.1, false, false);
            // 5 sloped lean-to rafters.
            for k in 0..5 {
                let z = lt_z0 + 0.15 + (lt_z1 - lt_z0 - 0.30) * k as f64 / 4.0;
                self.beam([lt_x1, lt_y_high, z], [lt_x0 - 0.25, lt_y_low - 0.06, z], [0.04, 0.065], KIND_FRAME, 8.2, true);
            }
            // Sloped corrugated roof + snow blanket on lean-to.
            let lt_n = b.dir(-(lt_y_high - lt_y_low), lt_len, 0.0);
            let (lt_xa, lt_xb) = (lt_x0 - 0.28, lt_x1 + 0.05);
            let lt_ya = lt_y_low - 0.05;
            let lt_yb = lt_y_high + 0.06;
            for j in 0..4 {
                let z0 = lt_z0 - 0.18 + (lt_z1 - lt_z0 + 0.36) * j as f64 / 4.0;
                let z1 = lt_z0 - 0.18 + (lt_z1 - lt_z0 + 0.36) * (j + 1) as f64 / 4.0;
                let pts = [(lt_xa, lt_ya, z0), (lt_xb, lt_yb, z0), (lt_xb, lt_yb, z1), (lt_xa, lt_ya, z1)];
                let mut idx = [0u32; 4];
                let mut s_idx = [0u32; 4];
                let mut any_snow = false;
                for (k, (x, y, z)) in pts.into_iter().enumerate() {
                    let w = b.world(x, y, z);
                    let burn = b.burn_at(w, lt_n, true);
                    let uv = [(z - lt_z0) as f32, (x - lt_xa) as f32];
                    idx[k] = self.vert(w, lt_n, uv, burn, VertMat { kind: KIND_ROOF, seed: 8.5, gone: burn.gone, extra_y: b.interior_glow, open: 0.92 });
                    let melt = b.melt_at(x, y, z);
                    if melt < 0.95 { any_snow = true; }
                    let sw = w + V3::UP * (0.16 * (1.0 - (melt as f64 * 0.65).min(0.8)));
                    s_idx[k] = self.vert(sw, lt_n, uv, burn, VertMat { kind: KIND_SNOW, seed: 0.75, gone: 0.0, extra_y: melt, open: 0.96 });
                }
                self.quad_verts(idx);
                if any_snow { self.quad_verts(s_idx); }
            }
            // Stacked split firewood under the lean-to (2 tiers on wooden skids, cut ends facing -along & +across).
            let fw_z0 = lt_z0 + 0.35;
            let fw_z1 = lt_z1 - 0.35;
            let fw_x0 = lt_x0 + 0.52;
            let fw_x1 = lt_x1 - 0.18;
            // Timber skids keeping logs off the snow.
            self.local_box([fw_x0, 0.0, fw_z0], [fw_x1, 0.12, fw_z0 + 0.16], KIND_FRAME, 8.6, false, false);
            self.local_box([fw_x0, 0.0, fw_z1 - 0.16], [fw_x1, 0.12, fw_z1], KIND_FRAME, 8.6, false, false);
            // Main stack (front face `-along` has cut log ends `seed = 0.0`, top/sides have bark `seed = 1.0`).
            let (fw_y0, fw_y1) = (0.12, 1.48);
            self.local_box([fw_x0, fw_y0, fw_z0], [fw_x1, fw_y1, fw_z1], KIND_FIREWOOD, 1.0, false, false);
            // Outer cut-log-end face at `x = fw_x0 - 0.01` facing `-along` (and `+across` side face too!).
            let end_n = b.dir(-1.0, 0.0, 0.0);
            let pts = [(fw_z0, fw_y0), (fw_z1, fw_y0), (fw_z1, fw_y1), (fw_z0, fw_y1)];
            let mut idx = [0u32; 4];
            for (k, (z, y)) in pts.into_iter().enumerate() {
                let w = b.world(fw_x0 - 0.01, y, z);
                let burn = b.burn_at(w, end_n, false);
                idx[k] = self.vert(w, end_n, [(z - fw_z0) as f32, (y - fw_y0) as f32], burn, VertMat { kind: KIND_FIREWOOD, seed: 0.0, gone: 0.0, extra_y: 0.0, open: 0.72 });
            }
            self.quad_verts(idx);
            // Side cut-end stack tucked beside it facing `+across` (road side!) so road view sees split log ends too!
            let side_n = b.dir(0.0, 0.0, 1.0);
            let s_pts = [(fw_x0, fw_y0), (fw_x1, fw_y0), (fw_x1, fw_y1), (fw_x0, fw_y1)];
            for (k, (x, y)) in s_pts.into_iter().enumerate() {
                let w = b.world(x, y, fw_z1 + 0.01);
                let burn = b.burn_at(w, side_n, false);
                idx[k] = self.vert(w, side_n, [(x - fw_x0) as f32, (y - fw_y0) as f32], burn, VertMat { kind: KIND_FIREWOOD, seed: 0.0, gone: 0.0, extra_y: 0.0, open: 0.78 });
            }
            self.quad_verts(idx);
        }

        // 7. Standing metal chimney pipe (never burns away — stands proudly after the roof falls in).
        let (cx, cz) = (hl * 0.24, -hw * 0.26);
        let y_roof = eaves + rise * (1.0 - cz.abs() / hw);
        self.chimney(cx, cz, sill_top + 0.4, y_roof, height + 1.55);
    }
}

pub(super) struct HousePass {
    pipeline: wgpu::RenderPipeline,
    verts_cpu: Vec<HouseVertex>,
    indices_cpu: Vec<u32>,
    vbuf: Option<(wgpu::Buffer, usize)>,
    ibuf: Option<(wgpu::Buffer, usize)>,
    index_count: u32,
}

impl HousePass {
    pub(super) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout) -> HousePass {
        let module = gpu.shader("fire house", &[FRAME_WGSL, LIGHT_WGSL, include_str!("../../shaders/fire/house.wgsl")]);
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fire house"),
            bind_group_layouts: &[Some(frame)],
            immediate_size: 0,
        });
        let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fire house"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<HouseVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: gpu.quality.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        HousePass {
            pipeline,
            verts_cpu: Vec::new(),
            indices_cpu: Vec::new(),
            vbuf: None,
            ibuf: None,
            index_count: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.verts_cpu.clear();
        self.indices_cpu.clear();
        self.index_count = 0;
    }

    pub(super) fn build(&mut self, fire: &Fire, eye: V3, ground: impl Fn(f64, f64) -> f64 + Copy) {
        self.verts_cpu.clear();
        self.indices_cpu.clear();
        for h in fire.houses() {
            // Beyond 400 m a fire is one smoke column and one glow — skip the detailed house mesh.
            if (h.at - eye).length_sq() > 400.0 * 400.0 { continue; }
            let basis = HouseBasis::new(h, fire, ground);
            let mut builder = Builder { basis: &basis, eye, verts: &mut self.verts_cpu, indices: &mut self.indices_cpu };
            builder.build();
        }
    }

    pub(super) fn upload(&mut self, gpu: &Gpu) {
        self.index_count = self.indices_cpu.len() as u32;
        if self.index_count == 0 { return; }
        let vbytes = bytemuck::cast_slice(&self.verts_cpu);
        let ibytes = bytemuck::cast_slice(&self.indices_cpu);
        if self.vbuf.as_ref().is_none_or(|(_, cap)| *cap < vbytes.len()) {
            let cap = (vbytes.len() * 2).max(65_536);
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fire house vertices"),
                size: cap as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.vbuf = Some((buf, cap));
        }
        if self.ibuf.as_ref().is_none_or(|(_, cap)| *cap < ibytes.len()) {
            let cap = (ibytes.len() * 2).max(32_768);
            let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fire house indices"),
                size: cap as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.ibuf = Some((buf, cap));
        }
        if let Some((vb, _)) = &self.vbuf { gpu.queue.write_buffer(vb, 0, vbytes); }
        if let Some((ib, _)) = &self.ibuf { gpu.queue.write_buffer(ib, 0, ibytes); }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.index_count == 0 { return; }
        let (Some((vb, _)), Some((ib, _))) = (&self.vbuf, &self.ibuf) else { return };
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }

    pub(super) fn triangles(&self) -> usize {
        self.index_count as usize / 3
    }

    pub(super) fn corners(&self) -> usize {
        if self.index_count == 0 { 0 } else { self.verts_cpu.len() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_life::fire::{Air, Tuning};

    #[test]
    fn shed_and_two_story_house_both_build_clean_geometry() {
        let air = Air { wind: v3(2.0, 0.0, 1.0), cold: -6.0, drought: 0.3 };
        for (length, width, height, expected_two) in [(11.0, 7.0, 5.2, false), (12.0, 9.0, 8.6, true)] {
            let mut fire = Fire::new(7, air, Tuning::default());
            let h = House { at: V3::ZERO, heading: -0.173, length, width, height };
            fire.house(h);
            fire.ignite(h.place(length * 0.5, 0.0, 0.5), 1.2);
            for _ in 0..240 { fire.step(); }
            let basis = HouseBasis::new(&h, &fire, |_, _| 0.0);
            assert_eq!(basis.two_story, expected_two);
            let (mut verts, mut indices) = (Vec::new(), Vec::new());
            let mut builder = Builder { basis: &basis, eye: v3(20.0, 3.0, 20.0), verts: &mut verts, indices: &mut indices };
            builder.build();
            assert!(verts.len() > 400 && indices.len() > 600, "too few triangles for {length}x{width}x{height}");
            assert!(indices.iter().all(|&i| (i as usize) < verts.len()));
            assert!(verts.iter().all(|v| v.pos.iter().all(|c| c.is_finite()) && v.norm.iter().all(|c| c.is_finite())));
        }
    }
}
