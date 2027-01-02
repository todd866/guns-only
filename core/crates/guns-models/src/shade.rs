//! Precomputed sky occlusion and one-bounce interior shade for glTF models and procedural solids.
//!
//! Sends deterministic cosine-weighted hemisphere rays from every corner against a bounding-volume
//! hierarchy of fixed triangles. Clear glass does not hide the sky, tinted glass attenuates it a
//! little, moving parts are shaded at rest without casting shade onto fixed parts behind them, and
//! light surfaces bounce part of their direct sky light back into crevices so interiors keep depth
//! without turning black.

use std::collections::HashMap;

use crate::affine::Affine;
use crate::glb::{Glb, ModelError, fault};
use crate::living::shape::{Corner as SolidCorner, Solid, Stuff};
use crate::textures::Picture;
use guns_core::{Quat, V3, math, v3};
use serde_json::{Map, Value, json};

pub const DEFAULT_RAYS: usize = 256;
pub const DEFAULT_REACH: f32 = 2.5;
pub const SUBDIV_THRESHOLD: f32 = 0.12;
pub const MAX_TRI_GROWTH: f64 = 0.15;
pub const TINTED_GLASS_OPACITY: f32 = 0.15;

pub mod daylight;

const ORIGIN_LIFT: f32 = 1.2e-3;
const BOUNDARY_INSET: f32 = 5.0e-3;
const T_MIN: f32 = 8.0e-4;
const BACKFACE_SKIP_T: f32 = 3.5e-3;
const MIN_SUBDIV_EDGE: f32 = 0.04;
const MAX_GLASS_STEPS: usize = 4;
const DEFAULT_ALBEDO: f32 = 0.25;

const MAGIC: u32 = 0x4654_6c67;
const JSON_CHUNK: u32 = 0x4e4f_534a;
const BIN_CHUNK: u32 = 0x004e_4942;
const I8: u32 = 5120;
const U8: u32 = 5121;
const I16: u32 = 5122;
const U16: u32 = 5123;
const U32: u32 = 5125;
const F32: u32 = 5126;

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub v0: [f32; 3],
    pub v1: [f32; 3],
    pub v2: [f32; 3],
    pub normal: [f32; 3],
    /// 1.0 opaque, 0.15 tinted glass; clear glass is omitted from the tree.
    pub opacity: f32,
    /// Linear diffuse reflectance for one-bounce sky return.
    pub albedo: f32,
}

impl Tri {
    pub fn new(v0: [f32; 3], v1: [f32; 3], v2: [f32; 3], opacity: f32, albedo: f32) -> Option<Tri> {
        let e1 = sub3(v1, v0);
        let e2 = sub3(v2, v0);
        let cr = cross3(e1, e2);
        let len_sq = dot3(cr, cr);
        if len_sq < 1e-18 {
            return None;
        }
        let inv = 1.0 / len_sq.sqrt();
        Some(Tri { v0, v1, v2, normal: [cr[0] * inv, cr[1] * inv, cr[2] * inv], opacity, albedo: albedo.clamp(0.04, 0.85) })
    }

    #[inline]
    fn bounds(&self) -> Aabb {
        let mut b = Aabb::from_point(self.v0);
        b.grow_point(self.v1);
        b.grow_point(self.v2);
        b
    }

    #[inline]
    fn centroid(&self) -> [f32; 3] {
        [
            (self.v0[0] + self.v1[0] + self.v2[0]) * (1.0 / 3.0),
            (self.v0[1] + self.v1[1] + self.v2[1]) * (1.0 / 3.0),
            (self.v0[2] + self.v1[2] + self.v2[2]) * (1.0 / 3.0),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Aabb {
    min: [f32; 3],
    max: [f32; 3],
}

impl Aabb {
    const EMPTY: Aabb = Aabb { min: [f32::INFINITY; 3], max: [f32::NEG_INFINITY; 3] };

    #[inline]
    fn from_point(p: [f32; 3]) -> Aabb {
        Aabb { min: p, max: p }
    }

    #[inline]
    fn grow_point(&mut self, p: [f32; 3]) {
        for k in 0..3 {
            if p[k] < self.min[k] {
                self.min[k] = p[k];
            }
            if p[k] > self.max[k] {
                self.max[k] = p[k];
            }
        }
    }

    #[inline]
    fn grow_box(&mut self, other: &Aabb) {
        for k in 0..3 {
            if other.min[k] < self.min[k] {
                self.min[k] = other.min[k];
            }
            if other.max[k] > self.max[k] {
                self.max[k] = other.max[k];
            }
        }
    }

    #[inline]
    fn area(&self) -> f32 {
        let e = [self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]];
        if e[0] < 0.0 || e[1] < 0.0 || e[2] < 0.0 {
            return 0.0;
        }
        e[0] * e[1] + e[1] * e[2] + e[2] * e[0]
    }

    #[inline]
    fn intersect(&self, origin: [f32; 3], inv_dir: [f32; 3], t_min: f32, t_max: f32) -> f32 {
        let mut lo = t_min;
        let mut hi = t_max;
        for k in 0..3 {
            let a = (self.min[k] - origin[k]) * inv_dir[k];
            let b = (self.max[k] - origin[k]) * inv_dir[k];
            let (n, f) = if a < b { (a, b) } else { (b, a) };
            if n > lo {
                lo = n;
            }
            if f < hi {
                hi = f;
            }
            if lo > hi {
                return f32::INFINITY;
            }
        }
        lo
    }
}

#[derive(Clone, Copy, Debug)]
struct BvhNode {
    bounds: Aabb,
    /// If `count > 0`, first triangle index in `tris`. If `count == 0`, right child index (left child is `node + 1`).
    right_or_first: u32,
    count: u32,
}

/// Flat bounding-volume hierarchy over triangles, with cached direct sky visibility per side for one-bounce light.
pub struct Bvh {
    nodes: Vec<BvhNode>,
    tris: Vec<Tri>,
    /// Direct sky visibility `[front, back]` of each triangle in `tris`.
    sky_vis: Vec<[f32; 2]>,
}

impl Bvh {
    pub fn build(mut tris: Vec<Tri>) -> Bvh {
        if tris.is_empty() {
            return Bvh { nodes: Vec::new(), tris, sky_vis: Vec::new() };
        }
        let n = tris.len();
        let mut nodes = Vec::with_capacity(n * 2);
        let mut centroids: Vec<[f32; 3]> = tris.iter().map(Tri::centroid).collect();
        let mut boxes: Vec<Aabb> = tris.iter().map(Tri::bounds).collect();
        let mut order: Vec<usize> = (0..n).collect();
        build_node(&mut nodes, &mut order, &boxes, &centroids, 0, n);
        let mut sorted = Vec::with_capacity(n);
        for idx in order {
            sorted.push(tris[idx]);
        }
        tris = sorted;
        centroids.clear();
        boxes.clear();
        let sky_vis = vec![[0.5, 0.5]; n];
        Bvh { nodes, tris, sky_vis }
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Compute direct sky visibility for both sides of every opaque triangle in the tree.
    pub fn compute_bounce(&mut self, reach: f32, ray_count: usize) {
        if self.tris.is_empty() || ray_count == 0 {
            return;
        }
        let rays = hemisphere_rays(ray_count);
        let n = self.tris.len();
        let compute_one = |i: usize| -> [f32; 2] {
            let tri = &self.tris[i];
            if tri.opacity < 0.99 {
                return [1.0, 1.0];
            }
            let c = tri.centroid();
            let front = self.direct_sky(c, tri.normal, reach, &rays);
            let back = self.direct_sky(c, neg3(tri.normal), reach, &rays);
            [front, back]
        };
        #[cfg(not(target_arch = "wasm32"))]
        {
            let threads = worker_count(n, 256);
            if threads > 1 {
                let mut out = vec![[0.0_f32; 2]; n];
                let chunk = n.div_ceil(threads);
                std::thread::scope(|s| {
                    for (t, slice) in out.chunks_mut(chunk).enumerate() {
                        let start = t * chunk;
                        let this = &*self;
                        let rays = &rays;
                        s.spawn(move || {
                            for (k, slot) in slice.iter_mut().enumerate() {
                                let tri = &this.tris[start + k];
                                if tri.opacity < 0.99 {
                                    *slot = [1.0, 1.0];
                                } else {
                                    let c = tri.centroid();
                                    *slot = [
                                        this.direct_sky(c, tri.normal, reach, rays),
                                        this.direct_sky(c, neg3(tri.normal), reach, rays),
                                    ];
                                }
                            }
                        });
                    }
                });
                self.sky_vis = out;
                return;
            }
        }
        let mut out = vec![[0.0_f32; 2]; n];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = compute_one(i);
        }
        self.sky_vis = out;
    }

    fn direct_sky(&self, pos: [f32; 3], normal: [f32; 3], reach: f32, rays: &[[f32; 3]]) -> f32 {
        let (t_ax, b_ax, n_ax) = basis(normal);
        let origin = add3(pos, scale3(n_ax, ORIGIN_LIFT));
        let mut sky = 0.0_f32;
        for &[lx, ly, lz] in rays {
            let dir = [
                t_ax[0] * lx + b_ax[0] * ly + n_ax[0] * lz,
                t_ax[1] * lx + b_ax[1] * ly + n_ax[1] * lz,
                t_ax[2] * lx + b_ax[2] * ly + n_ax[2] * lz,
            ];
            let mut trans = 1.0_f32;
            let mut t_start = T_MIN;
            for _ in 0..MAX_GLASS_STEPS {
                let Some(hit) = self.closest_hit(origin, dir, t_start, reach) else {
                    break;
                };
                let tri = &self.tris[hit.index];
                let w = falloff(hit.t, reach);
                if tri.opacity >= 0.99 {
                    sky += trans * (1.0 - w);
                    trans = 0.0;
                    break;
                }
                trans *= 1.0 - tri.opacity * w;
                t_start = hit.t + 1e-4;
                if trans < 0.01 || t_start >= reach {
                    break;
                }
            }
            sky += trans;
        }
        (sky / rays.len() as f32).clamp(0.0, 1.0)
    }

    /// Shade at a corner: `0.0` fully open to the sky, `1.0` completely hidden.
    /// `extra` holds the triangles of the corner's own moving part (if any) for self-crevice shading.
    pub fn shade_point(&self, pos: [f32; 3], normal: [f32; 3], reach: f32, rays: &[[f32; 3]], extra: Option<&Bvh>) -> f32 {
        if self.is_empty() && extra.is_none_or(Bvh::is_empty) {
            return 0.0;
        }
        let (t_ax, b_ax, n_ax) = basis(normal);
        let origin = add3(pos, scale3(n_ax, ORIGIN_LIFT));
        let mut sky_acc = 0.0_f32;
        let mut bounce_acc = 0.0_f32;
        for &[lx, ly, lz] in rays {
            let dir = [
                t_ax[0] * lx + b_ax[0] * ly + n_ax[0] * lz,
                t_ax[1] * lx + b_ax[1] * ly + n_ax[1] * lz,
                t_ax[2] * lx + b_ax[2] * ly + n_ax[2] * lz,
            ];
            let mut trans = 1.0_f32;
            let mut t_start = T_MIN;
            for _ in 0..MAX_GLASS_STEPS {
                let mut best: Option<(Hit, &Bvh)> = self.closest_hit(origin, dir, t_start, reach).map(|h| (h, self));
                if let Some(other) = extra {
                    let limit = best.map_or(reach, |(h, _)| h.t);
                    if let Some(h) = other.closest_hit(origin, dir, t_start, limit) {
                        best = Some((h, other));
                    }
                }
                let Some((hit, owner)) = best else {
                    break;
                };
                let tri = &owner.tris[hit.index];
                let w = falloff(hit.t, reach);
                if tri.opacity >= 0.99 {
                    sky_acc += trans * (1.0 - w);
                    let vis = owner.sky_vis[hit.index];
                    let hit_sky = if hit.front { vis[0] } else { vis[1] };
                    bounce_acc += trans * w * tri.albedo * hit_sky;
                    trans = 0.0;
                    break;
                }
                trans *= 1.0 - tri.opacity * w;
                t_start = hit.t + 1e-4;
                if trans < 0.01 || t_start >= reach {
                    break;
                }
            }
            sky_acc += trans;
        }
        let vis = ((sky_acc + bounce_acc) / rays.len() as f32).clamp(0.0, 1.0);
        (1.0 - vis).clamp(0.0, 1.0)
    }

    fn closest_hit(&self, origin: [f32; 3], dir: [f32; 3], t_min: f32, t_max: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_dir = [
            if dir[0].abs() > 1e-12 { 1.0 / dir[0] } else { 1e12_f32.copysign(dir[0]) },
            if dir[1].abs() > 1e-12 { 1.0 / dir[1] } else { 1e12_f32.copysign(dir[1]) },
            if dir[2].abs() > 1e-12 { 1.0 / dir[2] } else { 1e12_f32.copysign(dir[2]) },
        ];
        if self.nodes[0].bounds.intersect(origin, inv_dir, t_min, t_max) >= t_max {
            return None;
        }
        let mut stack = [0_u32; 64];
        let mut sp = 1_usize;
        let mut best_t = t_max;
        let mut best_idx = u32::MAX;
        let mut best_front = true;

        while sp > 0 {
            sp -= 1;
            let node_idx = stack[sp] as usize;
            let node = &self.nodes[node_idx];
            if node.count > 0 {
                let start = node.right_or_first as usize;
                let end = start + node.count as usize;
                for (offset, tri) in self.tris[start..end].iter().enumerate() {
                    if let Some((t, front)) = intersect_tri(origin, dir, tri, t_min, best_t) {
                        best_t = t;
                        best_idx = (start + offset) as u32;
                        best_front = front;
                    }
                }
            } else {
                let left = node_idx + 1;
                let right = node.right_or_first as usize;
                let tl = self.nodes[left].bounds.intersect(origin, inv_dir, t_min, best_t);
                let tr = self.nodes[right].bounds.intersect(origin, inv_dir, t_min, best_t);
                if tl < best_t && tr < best_t {
                    let (near, far) = if tl <= tr { (left, right) } else { (right, left) };
                    if sp + 2 <= stack.len() {
                        stack[sp] = far as u32;
                        stack[sp + 1] = near as u32;
                        sp += 2;
                    }
                } else if tl < best_t && sp < stack.len() {
                    stack[sp] = left as u32;
                    sp += 1;
                } else if tr < best_t && sp < stack.len() {
                    stack[sp] = right as u32;
                    sp += 1;
                }
            }
        }
        (best_idx != u32::MAX).then_some(Hit { t: best_t, index: best_idx as usize, front: best_front })
    }
}

#[derive(Clone, Copy)]
struct Hit {
    t: f32,
    index: usize,
    front: bool,
}

fn build_node(nodes: &mut Vec<BvhNode>, order: &mut [usize], boxes: &[Aabb], centroids: &[[f32; 3]], start: usize, end: usize) {
    let mut bounds = Aabb::EMPTY;
    let mut c_bounds = Aabb::EMPTY;
    for &idx in &order[start..end] {
        bounds.grow_box(&boxes[idx]);
        c_bounds.grow_point(centroids[idx]);
    }
    let count = end - start;
    let node_idx = nodes.len();
    nodes.push(BvhNode { bounds, right_or_first: start as u32, count: count as u32 });
    if count <= 4 {
        return;
    }

    // Binned SAH across all three axes (8 bins).
    const BINS: usize = 8;
    let mut best_cost = f32::INFINITY;
    let mut best_axis = 0_usize;
    let mut best_split = 0.0_f32;

    for axis in 0..3 {
        let extent = c_bounds.max[axis] - c_bounds.min[axis];
        if extent < 1e-6 {
            continue;
        }
        let mut bin_bounds = [Aabb::EMPTY; BINS];
        let mut bin_count = [0_u32; BINS];
        let scale = BINS as f32 / extent;
        for &idx in &order[start..end] {
            let b = (((centroids[idx][axis] - c_bounds.min[axis]) * scale) as usize).min(BINS - 1);
            bin_count[b] += 1;
            bin_bounds[b].grow_box(&boxes[idx]);
        }
        let mut left_area = [0.0_f32; BINS - 1];
        let mut left_cnt = [0_u32; BINS - 1];
        let mut cur_box = Aabb::EMPTY;
        let mut cur_cnt = 0_u32;
        for i in 0..BINS - 1 {
            cur_box.grow_box(&bin_bounds[i]);
            cur_cnt += bin_count[i];
            left_area[i] = cur_box.area();
            left_cnt[i] = cur_cnt;
        }
        cur_box = Aabb::EMPTY;
        cur_cnt = 0;
        for i in (1..BINS).rev() {
            cur_box.grow_box(&bin_bounds[i]);
            cur_cnt += bin_count[i];
            let cost = left_cnt[i - 1] as f32 * left_area[i - 1] + cur_cnt as f32 * cur_box.area();
            if cost < best_cost && left_cnt[i - 1] > 0 && cur_cnt > 0 {
                best_cost = cost;
                best_axis = axis;
                best_split = c_bounds.min[axis] + (i as f32) * (extent / BINS as f32);
            }
        }
    }

    let mid = if best_cost.is_finite() {
        let mut i = start;
        let mut j = end;
        while i < j {
            if centroids[order[i]][best_axis] < best_split {
                i += 1;
            } else {
                j -= 1;
                order.swap(i, j);
            }
        }
        if i == start || i == end { (start + end) / 2 } else { i }
    } else {
        (start + end) / 2
    };

    nodes[node_idx].count = 0;
    build_node(nodes, order, boxes, centroids, start, mid);
    let right_idx = nodes.len() as u32;
    nodes[node_idx].right_or_first = right_idx;
    build_node(nodes, order, boxes, centroids, mid, end);
}

#[inline]
fn intersect_tri(origin: [f32; 3], dir: [f32; 3], tri: &Tri, t_min: f32, t_max: f32) -> Option<(f32, bool)> {
    let e1 = sub3(tri.v1, tri.v0);
    let e2 = sub3(tri.v2, tri.v0);
    let p = cross3(dir, e2);
    let det = dot3(e1, p);
    if det.abs() < 1e-10 {
        return None;
    }
    let inv_det = 1.0 / det;
    let s = sub3(origin, tri.v0);
    let u = dot3(s, p) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross3(s, e1);
    let v = dot3(dir, q) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot3(e2, q) * inv_det;
    if t <= t_min || t >= t_max {
        return None;
    }
    let front = dot3(dir, tri.normal) < 0.0;
    // Skip very close backface hits to avoid self-shadowing on thin curved shells,
    // while still letting distant backfaces (like open-bottom blocks) block the sky.
    if !front && t < BACKFACE_SKIP_T {
        return None;
    }
    Some((t, front))
}

/// Smooth distance falloff: 1.0 at contact, ~0.40 at 1 metre, 0.0 at `reach`.
#[inline]
pub fn falloff(t: f32, reach: f32) -> f32 {
    if t >= reach {
        return 0.0;
    }
    let u = (t / reach).clamp(0.0, 1.0);
    (1.0 - u * u) / (1.0 + 1.1 * t)
}

/// Deterministic cosine-weighted hemisphere directions in local tangent space (`+Z` is the normal).
pub fn hemisphere_rays(count: usize) -> Vec<[f32; 3]> {
    let golden = math::PI * (3.0 - 5.0_f64.sqrt());
    (0..count)
        .map(|i| {
            let u = (i as f64 + 0.5) / count as f64;
            let r = u.sqrt();
            let z = (1.0 - u).max(0.0).sqrt();
            let (s, c) = math::sin_cos(golden * i as f64);
            [(r * c) as f32, (r * s) as f32, z as f32]
        })
        .collect()
}

/// Canonical orthonormal basis `(t, b, n)` for a unit normal (Duff et al. 2017).
#[inline]
fn basis(normal: [f32; 3]) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let n = unit3(normal);
    let sign = if n[2] >= 0.0 { 1.0_f32 } else { -1.0_f32 };
    let a = -1.0 / (sign + n[2]);
    let b = n[0] * n[1] * a;
    let t = [1.0 + sign * n[0] * n[0] * a, sign * b, -sign * n[0]];
    let bitan = [b, sign + n[1] * n[1] * a, -n[1]];
    (t, bitan, n)
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_count(items: usize, min_per_thread: usize) -> usize {
    if items < min_per_thread * 2 {
        return 1;
    }
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get()).min(12);
    (items / min_per_thread).clamp(1, cpus)
}

/// Whether a glTF node represents a moving part (shaded at rest, never darkens fixed surfaces behind it).
pub fn is_moving_part(name: &str, has_hinge: bool) -> bool {
    if has_hinge {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    let exact = [
        "stick", "throttle", "lever", "lever_l", "lever_r", "flap_lever", "grips",
        "canopy", "canopy_bow", "canopy_glass", "undercarriage_handle", "gear_handle",
        "pedals", "rudder_pedals", "hand_stick", "hand_throttle", "forearm_stick", "forearm_throttle",
        "propeller", "pilot", "head", "instructor", "instructor_head", "instructor_hose",
        "front_crew", "rear_crew",
    ];
    if exact.contains(&lower.as_str()) {
        return true;
    }
    let prefixes = [
        "live_", "pedal", "lever_", "hand_", "forearm_", "door_", "hatch_",
        "gear_", "wheel_", "aileron", "flaperon", "stab_", "rudder", "flap_",
        "airbrake", "nozzle", "petal_", "rotor", "blade",
    ];
    prefixes.iter().any(|p| lower.starts_with(p))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SurfaceKind {
    Solid,
    TintedGlass,
    ClearGlass,
    Screen,
}

fn surface_kind(node_name: &str, mat_name: &str) -> SurfaceKind {
    let base = mat_name.split('.').next().unwrap_or(mat_name);
    if node_name == "hud_glass" || base == "hud_glass" {
        return SurfaceKind::ClearGlass;
    }
    if node_name.starts_with("screen_") || base.starts_with("screen") {
        return SurfaceKind::Screen;
    }
    if base == "canopy_glass" {
        return SurfaceKind::TintedGlass;
    }
    SurfaceKind::Solid
}

/// Statistics returned after shading a `.glb`.
#[derive(Clone, Debug)]
pub struct ShadeStats {
    pub bytes_before: usize,
    pub bytes_after: usize,
    pub verts_before: usize,
    pub verts_after: usize,
    pub tris_before: usize,
    pub tris_after: usize,
    pub mean_shade: f32,
    pub max_shade: u8,
    pub fingerprint: String,
}

/// Verification report for an existing `.glb`.
#[derive(Clone, Debug)]
pub struct ShadeReport {
    pub has_shade: bool,
    pub max_shade: u8,
    pub stored_fingerprint: Option<String>,
    pub computed_fingerprint: String,
}

/// Deterministic 64-bit FNV-1a fingerprint over every corner's quantized position and normal.
pub fn corner_fingerprint(glb: &Glb<'_>) -> Result<String, ModelError> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mix = |h: &mut u64, v: i32| {
        for b in v.to_le_bytes() {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for node in &glb.scene.nodes {
        let Some(mesh) = node.mesh.and_then(|m| glb.scene.meshes.get(m)) else { continue };
        let scale = node.extras.size.unwrap_or(1.0);
        for prim in &mesh.primitives {
            let pos = glb.directions(prim.attributes.position)?;
            let nrm = glb.directions(prim.attributes.normal)?;
            mix(&mut h, pos.len() as i32);
            for (p, n) in pos.iter().zip(&nrm) {
                mix(&mut h, (p.x * scale * 2000.0).round() as i32);
                mix(&mut h, (p.y * scale * 2000.0).round() as i32);
                mix(&mut h, (p.z * scale * 2000.0).round() as i32);
                let u = n.unit_or(V3::UP);
                mix(&mut h, (u.x * 127.0).round() as i32);
                mix(&mut h, (u.y * 127.0).round() as i32);
                mix(&mut h, (u.z * 127.0).round() as i32);
            }
        }
    }
    Ok(format!("{h:016x}"))
}

/// Check that a `.glb` carries `_SHADE` on every primitive and its corner fingerprint matches.
pub fn verify_glb_shade(bytes: &[u8]) -> Result<ShadeReport, ModelError> {
    let glb = Glb::read(bytes)?;
    let mut has_shade = true;
    let mut max_shade = 0_u8;
    let mut any_prim = false;
    for node in &glb.scene.nodes {
        let Some(mesh) = node.mesh.and_then(|m| glb.scene.meshes.get(m)) else { continue };
        for prim in &mesh.primitives {
            any_prim = true;
            match prim.attributes.shade {
                Some(acc) => {
                    let data = glb.bytes(acc)?;
                    if let Some(&m) = data.iter().max() {
                        max_shade = max_shade.max(m);
                    }
                }
                None => has_shade = false,
            }
        }
    }
    let computed_fingerprint = corner_fingerprint(&glb)?;
    Ok(ShadeReport {
        has_shade: any_prim && has_shade,
        max_shade,
        stored_fingerprint: glb.scene.extras.shade_fingerprint.clone(),
        computed_fingerprint,
    })
}

#[derive(Clone)]
struct PrimData {
    node_idx: usize,
    mesh_idx: usize,
    prim_idx: usize,
    kind: SurfaceKind,
    moving: bool,
    keep_u16_uv: bool,
    has_uv: bool,
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    inward: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    order_key: Vec<(u32, u32)>,
    indices: Vec<u32>,
    shade: Vec<f32>,
    light: Vec<[[i8; 4]; 2]>,
}

/// Bake sky occlusion and one-bounce shade into a `.glb`, adaptively subdividing large flat faces
/// where shade varies by more than 0.12 (up to +15% triangles), and pack attributes compactly.
pub fn shade_glb(bytes: &[u8], color_texture: Option<&Picture>, ray_count: usize) -> Result<(Vec<u8>, ShadeStats), ModelError> {
    shade_glb_within(bytes, color_texture, ray_count, MAX_TRI_GROWTH)
}

/// The same, and no more than `growth` of its faces are added. None for a model whose faces the game picks out by
/// where their corners are: a new corner in the middle of a face would be taken for another.
pub fn shade_glb_within(bytes: &[u8], color_texture: Option<&Picture>, ray_count: usize, growth: f64) -> Result<(Vec<u8>, ShadeStats), ModelError> {
    let rays_n = ray_count.max(16);
    let glb = Glb::read(bytes)?;
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut root: Value = serde_json::from_slice(&bytes[20..20 + json_len]).map_err(|e| ModelError(format!("bad json: {e}")))?;

    let nodes = &glb.scene.nodes;
    let world_mats = gltf_world_transforms(nodes)?;

    // Ensure each node with a mesh owns a distinct mesh entry so per-node extras.size is unambiguous.
    let mut prims = Vec::new();
    let mut verts_before = 0_usize;
    let mut tris_before = 0_usize;

    for (ni, node) in nodes.iter().enumerate() {
        let Some(mi) = node.mesh else { continue };
        let Some(mesh) = glb.scene.meshes.get(mi) else { continue };
        let scale = node.extras.size.unwrap_or(1.0);
        let moving = is_moving_part(&node.name, node.extras.axis.is_some() || node.extras.axis2.is_some());
        for (pi, prim) in mesh.primitives.iter().enumerate() {
            let mat_name = prim.material.and_then(|m| glb.scene.materials.get(m)).map_or("", |m| m.name.as_str());
            let kind = surface_kind(&node.name, mat_name);
            let raw_pos = glb.directions(prim.attributes.position)?;
            let raw_nrm = glb.directions(prim.attributes.normal)?;
            let (uv, has_uv, keep_u16_uv) = match prim.attributes.uv {
                Some(acc) => (glb.floats::<2>(acc)?, true, glb.component_type(acc) == Some(U16)),
                None => (vec![[0.0; 2]; raw_pos.len()], false, false),
            };
            let indices = match prim.indices {
                Some(acc) => glb.indices(acc)?,
                None => (0..raw_pos.len() as u32).collect(),
            };
            let pos: Vec<[f32; 3]> = raw_pos.iter().map(|p| [(*p * scale).x as f32, (*p * scale).y as f32, (*p * scale).z as f32]).collect();
            let normal: Vec<[f32; 3]> = raw_nrm.iter().map(|n| {
                let u = n.unit_or(V3::UP);
                [u.x as f32, u.y as f32, u.z as f32]
            }).collect();
            let inward = compute_inward_offsets(&pos, &normal, &indices);
            let order_key: Vec<(u32, u32)> = (0..pos.len() as u32).map(|k| (k, 0)).collect();
            verts_before += pos.len();
            tris_before += indices.len() / 3;
            prims.push(PrimData {
                node_idx: ni,
                mesh_idx: mi,
                prim_idx: pi,
                kind,
                moving,
                keep_u16_uv,
                has_uv,
                pos,
                normal,
                inward,
                uv,
                order_key,
                indices,
                shade: vec![0.0; raw_pos.len()],
                light: Vec::new(),
            });
        }
    }

    // Build fixed occluder BVH (excluding clear glass and all moving parts).
    let mut fixed_tris = Vec::with_capacity(tris_before);
    let mut moving_part_tris: HashMap<usize, Vec<Tri>> = HashMap::new();

    for prim in &prims {
        let opacity = match prim.kind {
            SurfaceKind::ClearGlass => continue,
            SurfaceKind::TintedGlass => TINTED_GLASS_OPACITY,
            SurfaceKind::Solid | SurfaceKind::Screen => 1.0,
        };
        let xf = world_mats[prim.node_idx];
        let target = if prim.moving {
            moving_part_tris.entry(prim.node_idx).or_default()
        } else {
            &mut fixed_tris
        };
        for tri in prim.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|i| xf_point(&xf, prim.pos[i as usize]));
            let albedo = sample_tri_albedo(color_texture, prim, *tri);
            if let Some(t) = Tri::new(a, b, c, opacity, albedo) {
                target.push(t);
            }
        }
    }

    let mut fixed_bvh = Bvh::build(fixed_tris);
    fixed_bvh.compute_bounce(DEFAULT_REACH, 64.min(rays_n));

    let mut moving_bvhs: HashMap<usize, Bvh> = HashMap::new();
    for (ni, tris) in moving_part_tris {
        if !tris.is_empty() {
            let mut b = Bvh::build(tris);
            b.compute_bounce(DEFAULT_REACH, 32.min(rays_n));
            moving_bvhs.insert(ni, b);
        }
    }

    let rays = hemisphere_rays(rays_n);

    // Shade initial corners of every primitive.
    for prim in &mut prims {
        if matches!(prim.kind, SurfaceKind::ClearGlass | SurfaceKind::TintedGlass) {
            prim.shade.fill(0.0);
            continue;
        }
        let xf = world_mats[prim.node_idx];
        let extra = if prim.moving { moving_bvhs.get(&prim.node_idx) } else { None };
        prim.shade = shade_vertices(&fixed_bvh, extra, &xf, prim, DEFAULT_REACH, &rays);
    }

    // Adaptive red-green subdivision on large flat faces where midpoint shade differs by > 0.12.
    let max_added = ((tris_before as f64) * growth).floor() as usize;
    let mut remaining_budget = max_added;
    for _round in 0..3 {
        if remaining_budget == 0 {
            break;
        }
        let added = refine_prims(&mut prims, &world_mats, &fixed_bvh, DEFAULT_REACH, &rays, remaining_budget);
        if added == 0 {
            break;
        }
        remaining_budget = remaining_budget.saturating_sub(added);
    }

    // Keep subdivided midpoint vertices ordered alongside their parent vertices so index-range
    // splits stay intact.
    for prim in &mut prims {
        reorder_prim_by_key(prim);
    }

    // Daylight at every corner there is now, straight and off everything around it.
    let fixed = daylight::Lit::new(fixed_bvh, 64.min(rays_n), 3);
    let own: HashMap<usize, daylight::Lit> = moving_bvhs.into_iter().map(|(ni, b)| (ni, daylight::Lit::new(b, 32.min(rays_n), 2))).collect();
    for prim in &mut prims {
        let (xf, back) = (world_mats[prim.node_idx], world_mats[prim.node_idx].undone());
        let own = own.get(&prim.node_idx).filter(|_| prim.moving);
        let glass = matches!(prim.kind, SurfaceKind::ClearGlass | SurfaceKind::TintedGlass);
        prim.light = daylight::spread(prim.pos.len(), 128, |i| {
            if glass {
                return [[0; 4]; 2];
            }
            let mut d = fixed.at(xf_point(&xf, add3(prim.pos[i], prim.inward[i])), xf_normal(&xf, prim.normal[i]), &rays, own);
            // In the axes of its own part, which carries it along when it turns.
            let lean = len3(d.second.from);
            d.toward = xf_normal(&back, d.toward);
            if lean > 1e-6 {
                d.second.from = scale3(xf_normal(&back, d.second.from), lean);
            }
            d.packed()
        });
    }

    // Repack GLB compactly (I16 pos + extras.size, I16 normal, original UV type, U8 _SHADE, U16/U32 indices).
    let packed = pack_shaded_glb(&mut root, &prims)?;
    let bytes_after = packed.bytes.len();

    Ok((
        packed.bytes,
        ShadeStats {
            bytes_before: bytes.len(),
            bytes_after,
            verts_before,
            verts_after: packed.verts_after,
            tris_before,
            tris_after: packed.tris_after,
            mean_shade: packed.mean_shade,
            max_shade: packed.max_shade,
            fingerprint: packed.fingerprint,
        },
    ))
}

/// Pull boundary and sharp-crease sample points slightly inward onto their own face so rays
/// do not escape through zero-thickness corners into open space.
fn compute_inward_offsets(pos: &[[f32; 3]], normal: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let n = pos.len();
    let mut dir_sum = vec![[0.0_f32; 3]; n];
    let mut min_dist = vec![f32::INFINITY; n];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| pos[i as usize]);
        let cen = scale3(add3(add3(a, b), c), 1.0 / 3.0);
        for &idx in tri {
            let i = idx as usize;
            let to = sub3(cen, pos[i]);
            let d = len3(to);
            if d > 1e-6 {
                dir_sum[i] = add3(dir_sum[i], scale3(to, 1.0 / d));
                if d < min_dist[i] {
                    min_dist[i] = d;
                }
            }
        }
    }
    (0..n)
        .map(|i| {
            let nrm = unit3(normal[i]);
            let d = dir_sum[i];
            let tangent = sub3(d, scale3(nrm, dot3(d, nrm)));
            let tlen = len3(tangent);
            if tlen > 0.15 && min_dist[i].is_finite() {
                let inset = BOUNDARY_INSET.min(min_dist[i] * 0.25);
                scale3(tangent, inset / tlen)
            } else {
                [0.0; 3]
            }
        })
        .collect()
}

fn shade_vertices(bvh: &Bvh, extra: Option<&Bvh>, xf: &Affine, prim: &PrimData, reach: f32, rays: &[[f32; 3]]) -> Vec<f32> {
    let n = prim.pos.len();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = worker_count(n, 128);
        if threads > 1 {
            let mut out = vec![0.0_f32; n];
            let chunk = n.div_ceil(threads);
            std::thread::scope(|s| {
                for (t, slice) in out.chunks_mut(chunk).enumerate() {
                    let start = t * chunk;
                    s.spawn(move || {
                        for (k, slot) in slice.iter_mut().enumerate() {
                            let idx = start + k;
                            let wp = xf_point(xf, add3(prim.pos[idx], prim.inward[idx]));
                            let wn = xf_normal(xf, prim.normal[idx]);
                            *slot = bvh.shade_point(wp, wn, reach, rays, extra);
                        }
                    });
                }
            });
            return out;
        }
    }
    (0..n)
        .map(|i| {
            let wp = xf_point(xf, add3(prim.pos[i], prim.inward[i]));
            let wn = xf_normal(xf, prim.normal[i]);
            bvh.shade_point(wp, wn, reach, rays, extra)
        })
        .collect()
}

type EdgeJob = (usize, u32, u32, [f32; 3], [f32; 3], f32, f32);

struct EdgeCandidate {
    prim_i: usize,
    a: u32,
    b: u32,
    score: f32,
    mid_shade: f32,
}

fn refine_prims(prims: &mut [PrimData], world_mats: &[Affine], bvh: &Bvh, reach: f32, rays: &[[f32; 3]], budget: usize) -> usize {
    // Gather all unique candidate edges longer than MIN_SUBDIV_EDGE on fixed solid primitives.
    let mut edge_jobs: Vec<EdgeJob> = Vec::new();
    for (pi, prim) in prims.iter().enumerate() {
        if prim.moving || prim.kind != SurfaceKind::Solid {
            continue;
        }
        let xf = world_mats[prim.node_idx];
        let mut seen: HashMap<(u32, u32), ()> = HashMap::new();
        for tri in prim.indices.as_chunks::<3>().0 {
            for [u, v] in [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]] {
                let key = if u < v { (u, v) } else { (v, u) };
                if seen.insert(key, ()).is_some() {
                    continue;
                }
                let pa = xf_point(&xf, prim.pos[key.0 as usize]);
                let pb = xf_point(&xf, prim.pos[key.1 as usize]);
                let len = len3(sub3(pb, pa));
                if len < MIN_SUBDIV_EDGE {
                    continue;
                }
                let mid_local = scale3(add3(add3(prim.pos[key.0 as usize], prim.inward[key.0 as usize]), add3(prim.pos[key.1 as usize], prim.inward[key.1 as usize])), 0.5);
                let mid_p = xf_point(&xf, mid_local);
                let na = xf_normal(&xf, prim.normal[key.0 as usize]);
                let nb = xf_normal(&xf, prim.normal[key.1 as usize]);
                let mid_n = unit3(add3(na, nb));
                let avg_s = 0.5 * (prim.shade[key.0 as usize] + prim.shade[key.1 as usize]);
                edge_jobs.push((pi, key.0, key.1, mid_p, mid_n, len, avg_s));
            }
        }
    }
    if edge_jobs.is_empty() {
        return 0;
    }

    // Also check centroids of large triangles so interior shadows (e.g. a seat or binnacle in the
    // middle of a wide floor/dash quad) trigger subdivision along their longest edge.
    let mut extra_edges: HashMap<(usize, u32, u32), ()> = HashMap::new();
    for &(pi, a, b, ..) in &edge_jobs {
        extra_edges.insert((pi, a, b), ());
    }
    let mut centroid_jobs: Vec<EdgeJob> = Vec::new();
    for (pi, prim) in prims.iter().enumerate() {
        if prim.moving || prim.kind != SurfaceKind::Solid {
            continue;
        }
        let xf = world_mats[prim.node_idx];
        for tri in prim.indices.as_chunks::<3>().0 {
            let [a, b, c] = *tri;
            let pa = xf_point(&xf, prim.pos[a as usize]);
            let pb = xf_point(&xf, prim.pos[b as usize]);
            let pc = xf_point(&xf, prim.pos[c as usize]);
            let lens = [len3(sub3(pb, pa)), len3(sub3(pc, pb)), len3(sub3(pa, pc))];
            let (best_k, max_len) = if lens[0] >= lens[1] && lens[0] >= lens[2] {
                (0, lens[0])
            } else if lens[1] >= lens[2] {
                (1, lens[1])
            } else {
                (2, lens[2])
            };
            if max_len < 0.22 {
                continue;
            }
            let (u, v) = match best_k {
                0 => (a, b),
                1 => (b, c),
                _ => (c, a),
            };
            let key = if u < v { (u, v) } else { (v, u) };
            let cen = scale3(add3(add3(pa, pb), pc), 1.0 / 3.0);
            let n = unit3(add3(add3(xf_normal(&xf, prim.normal[a as usize]), xf_normal(&xf, prim.normal[b as usize])), xf_normal(&xf, prim.normal[c as usize])));
            let avg_s = (prim.shade[a as usize] + prim.shade[b as usize] + prim.shade[c as usize]) * (1.0 / 3.0);
            let mid_local = scale3(add3(add3(prim.pos[key.0 as usize], prim.inward[key.0 as usize]), add3(prim.pos[key.1 as usize], prim.inward[key.1 as usize])), 0.5);
            let mid_p = xf_point(&xf, mid_local);
            let mid_n = unit3(add3(xf_normal(&xf, prim.normal[key.0 as usize]), xf_normal(&xf, prim.normal[key.1 as usize])));
            let s_cen = bvh.shade_point(cen, n, reach, rays, None);
            if (s_cen - avg_s).abs() > SUBDIV_THRESHOLD {
                let s_mid = bvh.shade_point(mid_p, mid_n, reach, rays, None);
                centroid_jobs.push((pi, key.0, key.1, mid_p, mid_n, max_len * (s_cen - avg_s).abs(), s_mid));
            }
        }
    }
    let _ = extra_edges;

    // Evaluate midpoint shade for all candidate edges (in parallel when native).
    let eval_edge = |job: &(usize, u32, u32, [f32; 3], [f32; 3], f32, f32)| -> Option<EdgeCandidate> {
        let s_mid = bvh.shade_point(job.3, job.4, reach, rays, None);
        let err = (s_mid - job.6).abs();
        if err > SUBDIV_THRESHOLD {
            Some(EdgeCandidate { prim_i: job.0, a: job.1, b: job.2, score: err * job.5, mid_shade: s_mid })
        } else {
            None
        }
    };

    let mut candidates: Vec<EdgeCandidate> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let threads = worker_count(edge_jobs.len(), 128);
            if threads > 1 {
                let chunk = edge_jobs.len().div_ceil(threads);
                let mut buckets: Vec<Vec<EdgeCandidate>> = (0..threads).map(|_| Vec::new()).collect();
                std::thread::scope(|s| {
                    for (t, bucket) in buckets.iter_mut().enumerate() {
                        let start = t * chunk;
                        let end = (start + chunk).min(edge_jobs.len());
                        let slice = &edge_jobs[start..end];
                        s.spawn(move || {
                            for job in slice {
                                if let Some(c) = eval_edge(job) {
                                    bucket.push(c);
                                }
                            }
                        });
                    }
                });
                buckets.into_iter().flatten().collect()
            } else {
                edge_jobs.iter().filter_map(eval_edge).collect()
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            edge_jobs.iter().filter_map(eval_edge).collect()
        }
    };
    for (pi, a, b, _, _, score, mid_shade) in centroid_jobs {
        candidates.push(EdgeCandidate { prim_i: pi, a, b, score, mid_shade });
    }

    if candidates.is_empty() {
        return 0;
    }

    // Prioritize largest visible shading errors first (deterministic tie-break).
    candidates.sort_by(|x, y| {
        y.score.total_cmp(&x.score).then(x.prim_i.cmp(&y.prim_i)).then(x.a.cmp(&y.a)).then(x.b.cmp(&y.b))
    });

    // Greedily pick edges up to the triangle budget (each split edge adds ~2 triangles on average).
    let mut selected: HashMap<(usize, u32, u32), f32> = HashMap::new();
    let mut est_added = 0_usize;
    for c in candidates {
        if est_added + 2 > budget {
            break;
        }
        selected.insert((c.prim_i, c.a, c.b), c.mid_shade);
        est_added += 2;
    }
    if selected.is_empty() {
        return 0;
    }

    let mut total_added = 0_usize;
    for (pi, prim) in prims.iter_mut().enumerate() {
        if prim.moving || prim.kind != SurfaceKind::Solid {
            continue;
        }
        let mut mid_map: HashMap<(u32, u32), u32> = HashMap::new();
        let mut new_indices = Vec::with_capacity(prim.indices.len());
        let mut prim_added = 0_usize;
        for tri in prim.indices.as_chunks::<3>().0 {
            let [a, b, c] = *tri;
            let edges = [(a, b), (b, c), (c, a)];
            let mut mids = [None; 3];
            let mut split_count = 0_usize;
            for (k, &(u, v)) in edges.iter().enumerate() {
                let key = if u < v { (u, v) } else { (v, u) };
                if let Some(&s_mid) = selected.get(&(pi, key.0, key.1)) {
                    let idx = *mid_map.entry(key).or_insert_with(|| {
                        let id = prim.pos.len() as u32;
                        let p = scale3(add3(prim.pos[u as usize], prim.pos[v as usize]), 0.5);
                        let n = unit3(add3(prim.normal[u as usize], prim.normal[v as usize]));
                        let uv = [
                            0.5 * (prim.uv[u as usize][0] + prim.uv[v as usize][0]),
                            0.5 * (prim.uv[u as usize][1] + prim.uv[v as usize][1]),
                        ];
                        prim.pos.push(p);
                        prim.normal.push(n);
                        prim.inward.push(scale3(add3(prim.inward[u as usize], prim.inward[v as usize]), 0.5));
                        prim.uv.push(uv);
                        let parent = prim.order_key[u as usize].0.min(prim.order_key[v as usize].0);
                        prim.order_key.push((parent, id));
                        prim.shade.push(s_mid);
                        id
                    });
                    mids[k] = Some(idx);
                    split_count += 1;
                }
            }
            if split_count == 0 || total_added + prim_added + split_count > budget {
                new_indices.extend([a, b, c]);
                continue;
            }
            prim_added += split_count;
            emit_subdivided(&mut new_indices, [a, b, c], mids, &prim.pos);
        }
        prim.indices = new_indices;
        total_added += prim_added;
    }
    total_added
}

fn reorder_prim_by_key(prim: &mut PrimData) {
    let n = prim.pos.len();
    if n == 0 || prim.order_key.iter().all(|&(_, sub)| sub == 0) {
        return;
    }
    let mut perm: Vec<usize> = (0..n).collect();
    perm.sort_by_key(|&i| prim.order_key[i]);
    let mut inv = vec![0_u32; n];
    for (new_i, &old_i) in perm.iter().enumerate() {
        inv[old_i] = new_i as u32;
    }
    prim.pos = perm.iter().map(|&i| prim.pos[i]).collect();
    prim.normal = perm.iter().map(|&i| prim.normal[i]).collect();
    prim.inward = perm.iter().map(|&i| prim.inward[i]).collect();
    prim.uv = perm.iter().map(|&i| prim.uv[i]).collect();
    prim.shade = perm.iter().map(|&i| prim.shade[i]).collect();
    prim.order_key = perm.iter().map(|&i| prim.order_key[i]).collect();
    for idx in &mut prim.indices {
        *idx = inv[*idx as usize];
    }
}

/// Red-green crack-free triangle subdivision for 1, 2, or 3 split edges.
fn emit_subdivided(out: &mut Vec<u32>, [a, b, c]: [u32; 3], mids: [Option<u32>; 3], pos: &[[f32; 3]]) {
    match mids {
        [Some(mab), Some(mbc), Some(mca)] => {
            out.extend([a, mab, mca, mab, b, mbc, mca, mbc, c, mab, mbc, mca]);
        }
        [Some(m), None, None] => {
            out.extend([a, m, c, m, b, c]);
        }
        [None, Some(m), None] => {
            out.extend([a, b, m, a, m, c]);
        }
        [None, None, Some(m)] => {
            out.extend([a, b, m, m, b, c]);
        }
        [Some(mab), Some(mbc), None] => {
            emit_two_split(out, b, c, a, mbc, mab, pos);
        }
        [None, Some(mbc), Some(mca)] => {
            emit_two_split(out, c, a, b, mca, mbc, pos);
        }
        [Some(mab), None, Some(mca)] => {
            emit_two_split(out, a, b, c, mab, mca, pos);
        }
        [None, None, None] => out.extend([a, b, c]),
    }
}

/// Triangle `(tip, p, q)` with split midpoints `mp` on `(tip, p)` and `mq` on `(tip, q)`.
fn emit_two_split(out: &mut Vec<u32>, tip: u32, p: u32, q: u32, mp: u32, mq: u32, pos: &[[f32; 3]]) {
    out.extend([tip, mp, mq]);
    let d1 = dist_sq3(pos[mp as usize], pos[q as usize]);
    let d2 = dist_sq3(pos[mq as usize], pos[p as usize]);
    if d1 <= d2 {
        out.extend([mp, p, q, mp, q, mq]);
    } else {
        out.extend([mp, p, mq, mq, p, q]);
    }
}

struct PackedGlb {
    bytes: Vec<u8>,
    verts_after: usize,
    tris_after: usize,
    mean_shade: f32,
    max_shade: u8,
    fingerprint: String,
}

fn pack_shaded_glb(root: &mut Value, prims: &[PrimData]) -> Result<PackedGlb, ModelError> {
    // Group primitives by node so every mesh belongs to one node and gets a tight I16 scale.
    let mut node_meshes: HashMap<usize, Vec<&PrimData>> = HashMap::new();
    for p in prims {
        node_meshes.entry(p.node_idx).or_default().push(p);
    }

    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();

    let mut push_accessor = |data: &[u8], comp_type: u32, shape: &str, count: usize, min_max: Option<([f32; 3], [f32; 3])>| -> usize {
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let view_idx = views.len();
        views.push(json!({
            "buffer": 0,
            "byteOffset": bin.len(),
            "byteLength": data.len(),
        }));
        bin.extend_from_slice(data);
        let acc_idx = accessors.len();
        let mut acc = json!({
            "bufferView": view_idx,
            "componentType": comp_type,
            "count": count,
            "type": shape,
        });
        if let Some((mn, mx)) = min_max {
            acc["min"] = json!(mn);
            acc["max"] = json!(mx);
        }
        accessors.push(acc);
        acc_idx
    };

    // Preserve material index from original meshes before rebuilding meshes array.
    let orig_meshes = root.get("meshes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut new_meshes: Vec<Value> = Vec::new();

    let mut verts_after = 0_usize;
    let mut tris_after = 0_usize;
    let mut shade_sum = 0.0_f64;
    let mut max_shade = 0_u8;

    let nodes_val = root.get_mut("nodes").and_then(Value::as_array_mut).ok_or_else(|| ModelError("no nodes".into()))?;

    for (ni, node_val) in nodes_val.iter_mut().enumerate() {
        let Some(node_prims) = node_meshes.get(&ni) else { continue };
        let mut max_abs = 0.0_f32;
        for p in node_prims {
            for v in &p.pos {
                max_abs = max_abs.max(v[0].abs()).max(v[1].abs()).max(v[2].abs());
            }
        }
        let size = (max_abs as f64).max(1e-3);
        let inv_size = 1.0 / size;

        // Store tight quantization scale in node.extras.size.
        let extras = node_val.as_object_mut().unwrap().entry("extras").or_insert_with(|| Value::Object(Map::new()));
        if !extras.is_object() {
            *extras = Value::Object(Map::new());
        }
        extras.as_object_mut().unwrap().insert("size".into(), json!(size));

        let mut prim_vals = Vec::with_capacity(node_prims.len());
        for p in node_prims {
            let mut pos_bytes = Vec::with_capacity(p.pos.len() * 6);
            let mut nrm_bytes = Vec::with_capacity(p.normal.len() * 6);
            let mut shade_bytes = Vec::with_capacity(p.shade.len());
            let halves: [Vec<u8>; 2] = [0, 1].map(|k| p.light.iter().flat_map(|l| l[k]).map(|x| x as u8).collect());
            let mut p_min = [f32::INFINITY; 3];
            let mut p_max = [f32::NEG_INFINITY; 3];
            for (&pos, (&nrm, &sh)) in p.pos.iter().zip(p.normal.iter().zip(&p.shade)) {
                for k in 0..3 {
                    let q = ((pos[k] as f64 * inv_size) * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
                    pos_bytes.extend_from_slice(&q.to_le_bytes());
                    let qf = f32::from(q);
                    if qf < p_min[k] {
                        p_min[k] = qf;
                    }
                    if qf > p_max[k] {
                        p_max[k] = qf;
                    }
                }
                let u = unit3(nrm);
                for comp in u {
                    let q = (comp * 32_767.0).round().clamp(-32_767.0, 32_767.0) as i16;
                    nrm_bytes.extend_from_slice(&q.to_le_bytes());
                }
                let b = (sh.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                shade_bytes.push(b);
                shade_sum += f64::from(b) / 255.0;
                max_shade = max_shade.max(b);
            }

            let pos_acc = push_accessor(&pos_bytes, I16, "VEC3", p.pos.len(), Some((p_min, p_max)));
            let nrm_acc = push_accessor(&nrm_bytes, I16, "VEC3", p.normal.len(), None);
            let shade_acc = push_accessor(&shade_bytes, U8, "SCALAR", p.shade.len(), None);
            let [seen_acc, second_acc] = [&halves[0], &halves[1]].map(|half| push_accessor(half, I8, "VEC4", p.light.len(), None));

            let mut attrs = json!({
                "POSITION": pos_acc,
                "NORMAL": nrm_acc,
                "_SHADE": shade_acc,
                "_SEEN": seen_acc,
                "_SECOND": second_acc,
            });
            if p.has_uv {
                let uv_acc = if p.keep_u16_uv {
                    let mut uv_bytes = Vec::with_capacity(p.uv.len() * 4);
                    for &[u, v] in &p.uv {
                        let qu = (u.clamp(0.0, 1.0) * 65_535.0).round() as u16;
                        let qv = (v.clamp(0.0, 1.0) * 65_535.0).round() as u16;
                        uv_bytes.extend_from_slice(&qu.to_le_bytes());
                        uv_bytes.extend_from_slice(&qv.to_le_bytes());
                    }
                    push_accessor(&uv_bytes, U16, "VEC2", p.uv.len(), None)
                } else {
                    let mut uv_bytes = Vec::with_capacity(p.uv.len() * 8);
                    for &[u, v] in &p.uv {
                        uv_bytes.extend_from_slice(&u.to_le_bytes());
                        uv_bytes.extend_from_slice(&v.to_le_bytes());
                    }
                    push_accessor(&uv_bytes, F32, "VEC2", p.uv.len(), None)
                };
                attrs["TEXCOORD_0"] = json!(uv_acc);
            }

            let idx_acc = if p.pos.len() <= u16::MAX as usize {
                let mut idx_bytes = Vec::with_capacity(p.indices.len() * 2);
                for &i in &p.indices {
                    idx_bytes.extend_from_slice(&(i as u16).to_le_bytes());
                }
                push_accessor(&idx_bytes, U16, "SCALAR", p.indices.len(), None)
            } else {
                let mut idx_bytes = Vec::with_capacity(p.indices.len() * 4);
                for &i in &p.indices {
                    idx_bytes.extend_from_slice(&i.to_le_bytes());
                }
                push_accessor(&idx_bytes, U32, "SCALAR", p.indices.len(), None)
            };

            let mut prim_obj = Map::new();
            prim_obj.insert("attributes".into(), attrs);
            prim_obj.insert("indices".into(), json!(idx_acc));
            if let Some(orig_mat) = orig_meshes
                .get(p.mesh_idx)
                .and_then(|m| m.get("primitives"))
                .and_then(Value::as_array)
                .and_then(|a| a.get(p.prim_idx))
                .and_then(|pr| pr.get("material"))
            {
                prim_obj.insert("material".into(), orig_mat.clone());
            }
            prim_vals.push(Value::Object(prim_obj));
            verts_after += p.pos.len();
            tris_after += p.indices.len() / 3;
        }

        let new_mesh_idx = new_meshes.len();
        new_meshes.push(json!({ "primitives": prim_vals }));
        node_val.as_object_mut().unwrap().insert("mesh".into(), json!(new_mesh_idx));
    }

    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }

    root["meshes"] = Value::Array(new_meshes);
    root["accessors"] = Value::Array(accessors);
    root["bufferViews"] = Value::Array(views);
    root["buffers"] = json!([{ "byteLength": bin.len() }]);

    // First build without fingerprint to compute the exact fingerprint of the quantized corners.
    let probe = assemble_glb(root, &bin)?;
    let fp = corner_fingerprint(&Glb::read(&probe)?)?;
    let extras = root.as_object_mut().unwrap().entry("extras").or_insert_with(|| Value::Object(Map::new()));
    if !extras.is_object() {
        *extras = Value::Object(Map::new());
    }
    extras.as_object_mut().unwrap().insert("shadeFingerprint".into(), Value::String(fp.clone()));

    let out = assemble_glb(root, &bin)?;
    let mean = if verts_after > 0 { (shade_sum / verts_after as f64) as f32 } else { 0.0 };
    Ok(PackedGlb { bytes: out, verts_after, tris_after, mean_shade: mean, max_shade, fingerprint: fp })
}

fn assemble_glb(root: &Value, bin: &[u8]) -> Result<Vec<u8>, ModelError> {
    let mut json_bytes = serde_json::to_vec(root).map_err(|e| ModelError(format!("json encode: {e}")))?;
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&2_u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&JSON_CHUNK.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&BIN_CHUNK.to_le_bytes());
    out.extend_from_slice(bin);
    Ok(out)
}

fn gltf_world_transforms(nodes: &[crate::glb::Node]) -> Result<Vec<Affine>, ModelError> {
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        for &c in &n.children {
            if c >= nodes.len() {
                return fault("a missing child node");
            }
            parent[c] = Some(i);
        }
    }
    let own: Vec<Affine> = nodes
        .iter()
        .map(|n| {
            let [x, y, z, w] = n.rotation;
            let turn = Affine::new(Quat::new(w, x, y, z).normalized(), v3(n.translation[0], n.translation[1], n.translation[2]));
            Affine { x: turn.x * n.scale[0], y: turn.y * n.scale[1], z: turn.z * n.scale[2], origin: turn.origin }
        })
        .collect();
    Ok((0..nodes.len())
        .map(|i| {
            let (mut place, mut at) = (own[i], parent[i]);
            while let Some(up) = at {
                place = own[up].of(&place);
                at = parent[up];
            }
            place
        })
        .collect())
}

fn sample_tri_albedo(tex: Option<&Picture>, prim: &PrimData, tri: [u32; 3]) -> f32 {
    let Some(pic) = tex else { return DEFAULT_ALBEDO };
    if !prim.has_uv || pic.width == 0 || pic.height == 0 {
        return DEFAULT_ALBEDO;
    }
    let u = (prim.uv[tri[0] as usize][0] + prim.uv[tri[1] as usize][0] + prim.uv[tri[2] as usize][0]) * (1.0 / 3.0);
    let v = (prim.uv[tri[0] as usize][1] + prim.uv[tri[1] as usize][1] + prim.uv[tri[2] as usize][1]) * (1.0 / 3.0);
    let x = ((u.rem_euclid(1.0) * pic.width as f32) as u32).min(pic.width - 1);
    let y = ((v.rem_euclid(1.0) * pic.height as f32) as u32).min(pic.height - 1);
    let [r, g, b, _] = pic.texels[(y * pic.width + x) as usize];
    let lin = |c: u8| {
        let s = f32::from(c) / 255.0;
        s * s
    };
    (0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)).clamp(0.04, 0.85)
}

/// Options for shading a procedural `Solid` mesh.
#[derive(Clone, Copy, Debug)]
pub struct SolidShadeOpts {
    pub rays: usize,
    pub bounce_rays: usize,
    pub reach: f32,
    pub subdivide: bool,
    pub max_tri_growth: f64,
    /// Optional absolute ceiling on added triangles (for shapes near their triangle budget).
    pub max_added_tris: Option<usize>,
    /// When false, moving joints (`joint[0] != 0`) are excluded from the fixed occluder tree.
    pub include_limbs: bool,
}

impl Default for SolidShadeOpts {
    fn default() -> Self {
        SolidShadeOpts {
            rays: 64,
            bounce_rays: 16,
            reach: DEFAULT_REACH,
            subdivide: true,
            max_tri_growth: MAX_TRI_GROWTH,
            max_added_tris: None,
            include_limbs: false,
        }
    }
}

fn solid_stuff(c: &SolidCorner) -> i8 {
    c.normal[3]
}

fn is_solid_unshaded_stuff(s: i8) -> bool {
    s == Stuff::Glass as i8
        || s == Stuff::Silvered as i8
        || s == Stuff::Tube as i8
        || s == Stuff::Lamp as i8
        || s == Stuff::TailLamp as i8
        || s == Stuff::BackupLamp as i8
        || s == Stuff::StopStrip as i8
        || s == Stuff::RunningStrip as i8
        || s == Stuff::HeadLens as i8
        || s == Stuff::SpotLens as i8
        || s == Stuff::StopLens as i8
        || s == Stuff::ReverseLens as i8
        || s == Stuff::AmberLens as i8
}

fn is_solid_moving(c: &SolidCorner, include_limbs: bool) -> bool {
    let j = c.joint[0];
    // Optional street props on Person (`joint[0] == 23 && joint[2] != 0`) should never darken the torso.
    if j == 23 && c.joint[2] != 0 {
        return true;
    }
    if j == 0 || j == 12 || j == 23 {
        return false;
    }
    if include_limbs && matches!(j, 3 | 4 | 5 | 6 | 13 | 14 | 15) {
        return false;
    }
    true
}

fn solid_tri_albedo(a: &SolidCorner, b: &SolidCorner, c: &SolidCorner) -> f32 {
    let lum = |v: &SolidCorner| {
        if v.joint[1] > 128 {
            return 0.24_f32;
        }
        let f = |x: u8| {
            let s = f32::from(x) / 255.0;
            s * s
        };
        0.2126 * f(v.color[0]) + 0.7152 * f(v.color[1]) + 0.0722 * f(v.color[2])
    };
    ((lum(a) + lum(b) + lum(c)) * (1.0 / 3.0)).clamp(0.04, 0.85)
}

fn collect_solid_tris(solid: &Solid, shift: [f32; 3], include_limbs: bool, out: &mut Vec<Tri>) {
    for tri in solid.indices.as_chunks::<3>().0 {
        let [ca, cb, cc] = tri.map(|i| &solid.corners[i as usize]);
        if is_solid_moving(ca, include_limbs) {
            continue;
        }
        let s = solid_stuff(ca);
        let opacity = if s == Stuff::Glass as i8 { TINTED_GLASS_OPACITY } else { 1.0 };
        let a = add3(ca.at, shift);
        let b = add3(cb.at, shift);
        let c = add3(cc.at, shift);
        if let Some(t) = Tri::new(a, b, c, opacity, solid_tri_albedo(ca, cb, cc)) {
            out.push(t);
        }
    }
}

/// Precomputed shade and subdivision splits for one procedural `Solid`.
#[derive(Clone, Debug)]
pub struct BakedSolid {
    pub orig_fp: u64,
    pub rounds: Vec<(u16, Vec<(u16, u16)>)>,
    pub open: Vec<u8>,
}

/// Deterministic fingerprint of a `Solid`'s unsubdivided geometry (corners + indices).
pub fn solid_fingerprint(solid: &Solid) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    mix(&(solid.corners.len() as u32).to_le_bytes());
    mix(&(solid.indices.len() as u32).to_le_bytes());
    for c in &solid.corners {
        for &x in &c.at {
            mix(&((x * 1000.0).round() as i32).to_le_bytes());
        }
        for &n in &c.normal {
            mix(&[n as u8]);
        }
        mix(&c.joint);
    }
    for &idx in &solid.indices {
        mix(&idx.to_le_bytes());
    }
    h
}

/// Paint sky openness (`color[3]`: 255 open .. 0 occluded) onto a procedural `Solid`,
/// optionally surrounded by extra fixed occluder solids (each shifted into `solid`'s frame).
pub fn shade_solid(solid: &mut Solid, extra_occluders: &[(&Solid, [f32; 3])], opts: SolidShadeOpts) {
    let _ = bake_solid(solid, extra_occluders, opts);
}

/// Shade a procedural `Solid` and return its compact replayable [`BakedSolid`] record.
pub fn bake_solid(solid: &mut Solid, extra_occluders: &[(&Solid, [f32; 3])], opts: SolidShadeOpts) -> BakedSolid {
    let orig_fp = solid_fingerprint(solid);
    if solid.corners.is_empty() || solid.indices.is_empty() {
        return BakedSolid { orig_fp, rounds: Vec::new(), open: Vec::new() };
    }
    let mut tris = Vec::with_capacity(solid.indices.len() / 3);
    collect_solid_tris(solid, [0.0; 3], opts.include_limbs, &mut tris);
    for &(other, shift) in extra_occluders {
        collect_solid_tris(other, shift, opts.include_limbs, &mut tris);
    }
    let mut bvh = Bvh::build(tris);
    bvh.compute_bounce(opts.reach, opts.bounce_rays);
    let rays = hemisphere_rays(opts.rays);

    let positions: Vec<[f32; 3]> = solid.corners.iter().map(|c| c.at).collect();
    let normals: Vec<[f32; 3]> = solid.corners.iter().map(|c| unit3([f32::from(c.normal[0]), f32::from(c.normal[1]), f32::from(c.normal[2])])).collect();
    let mut inward = compute_inward_offsets(&positions, &normals, &solid.indices);

    let mut shades = shade_solid_corners(&solid.corners, &normals, &inward, &bvh, opts.reach, &rays);

    let mut rounds = Vec::new();
    if opts.subdivide {
        let orig_tris = solid.indices.len() / 3;
        let by_pct = ((orig_tris as f64) * opts.max_tri_growth).floor() as usize;
        let max_added = opts.max_added_tris.map_or(by_pct, |cap| by_pct.min(cap));
        let mut remaining = max_added;
        for _round in 0..3 {
            if remaining == 0 {
                break;
            }
            let budget = remaining.min(u16::MAX as usize);
            let (added, split_edges) = refine_solid(solid, &mut shades, &mut inward, &bvh, opts.reach, &rays, budget);
            if added == 0 || split_edges.is_empty() {
                break;
            }
            rounds.push((budget as u16, split_edges));
            remaining = remaining.saturating_sub(added);
        }
    }

    let mut open = Vec::with_capacity(solid.corners.len());
    for (c, &s) in solid.corners.iter_mut().zip(&shades) {
        if is_solid_unshaded_stuff(solid_stuff(c)) {
            open.push(c.color[3]);
            continue;
        }
        let v = ((1.0 - s).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        c.color[3] = v;
        open.push(v);
    }
    BakedSolid { orig_fp, rounds, open }
}

fn shade_solid_corners(corners: &[SolidCorner], normals: &[[f32; 3]], inward: &[[f32; 3]], bvh: &Bvh, reach: f32, rays: &[[f32; 3]]) -> Vec<f32> {
    let n = corners.len();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = worker_count(n, 64);
        if threads > 1 {
            let mut out = vec![0.0_f32; n];
            let chunk = n.div_ceil(threads);
            std::thread::scope(|s| {
                for (t, slice) in out.chunks_mut(chunk).enumerate() {
                    let start = t * chunk;
                    s.spawn(move || {
                        for (k, slot) in slice.iter_mut().enumerate() {
                            let i = start + k;
                            let c = &corners[i];
                            *slot = if is_solid_unshaded_stuff(solid_stuff(c)) {
                                1.0 - f32::from(c.color[3]) / 255.0
                            } else {
                                bvh.shade_point(add3(c.at, inward[i]), normals[i], reach, rays, None)
                            };
                        }
                    });
                }
            });
            return out;
        }
    }
    (0..n)
        .map(|i| {
            let c = &corners[i];
            if is_solid_unshaded_stuff(solid_stuff(c)) {
                1.0 - f32::from(c.color[3]) / 255.0
            } else {
                bvh.shade_point(add3(c.at, inward[i]), normals[i], reach, rays, None)
            }
        })
        .collect()
}

fn apply_solid_round(solid: &mut Solid, edges: &[(u16, u16)], budget: usize) -> usize {
    let mut selected: HashMap<(u32, u32), ()> = HashMap::with_capacity(edges.len());
    for &(a, b) in edges {
        let (u, v) = (u32::from(a), u32::from(b));
        let key = if u < v { (u, v) } else { (v, u) };
        selected.insert(key, ());
    }
    let mut positions: Vec<[f32; 3]> = solid.corners.iter().map(|c| c.at).collect();
    let mut mid_map: HashMap<(u32, u32), u32> = HashMap::new();
    let mut new_indices = Vec::with_capacity(solid.indices.len() + budget * 3);
    let mut added = 0_usize;

    for tri in solid.indices.as_chunks::<3>().0 {
        let [a, b, c] = *tri;
        let tri_edges = [(a, b), (b, c), (c, a)];
        let mut mids = [None; 3];
        let mut split_count = 0_usize;
        for (k, &(u, v)) in tri_edges.iter().enumerate() {
            let key = if u < v { (u, v) } else { (v, u) };
            if selected.contains_key(&key) {
                let idx = *mid_map.entry(key).or_insert_with(|| {
                    let id = solid.corners.len() as u32;
                    let (ca, cb) = (solid.corners[u as usize], solid.corners[v as usize]);
                    let na = [f32::from(ca.normal[0]), f32::from(ca.normal[1]), f32::from(ca.normal[2])];
                    let nb = [f32::from(cb.normal[0]), f32::from(cb.normal[1]), f32::from(cb.normal[2])];
                    let mn = unit3(add3(na, nb));
                    let avg_u8 = |x: u8, y: u8| (u16::from(x) + u16::from(y)).div_ceil(2) as u8;
                    let mid_at = scale3(add3(ca.at, cb.at), 0.5);
                    solid.corners.push(SolidCorner {
                        at: mid_at,
                        normal: [(mn[0] * 127.0) as i8, (mn[1] * 127.0) as i8, (mn[2] * 127.0) as i8, ca.normal[3]],
                        color: [avg_u8(ca.color[0], cb.color[0]), avg_u8(ca.color[1], cb.color[1]), avg_u8(ca.color[2], cb.color[2]), 255],
                        pivot: scale3(add3(ca.pivot, cb.pivot), 0.5),
                        joint: ca.joint,
                    });
                    positions.push(mid_at);
                    id
                });
                mids[k] = Some(idx);
                split_count += 1;
            }
        }
        if split_count == 0 || added + split_count > budget {
            new_indices.extend([a, b, c]);
            continue;
        }
        added += split_count;
        emit_subdivided(&mut new_indices, [a, b, c], mids, &positions);
    }
    solid.indices = new_indices;
    added
}

const TABLE_MAGIC: &[u8; 4] = b"GSHD";
const TABLE_VERSION: u32 = 1;
const ENTRY_SIZE: usize = 20;

/// Encode a sorted table of precomputed procedural [`BakedSolid`] records.
pub fn encode_living_table(entries: &[(u16, u8, u8, BakedSolid)]) -> Vec<u8> {
    let mut sorted: Vec<&(u16, u8, u8, BakedSolid)> = entries.iter().collect();
    sorted.sort_by_key(|(shape, detail, far, _)| (*shape, *detail, *far));

    let header_len = 12 + sorted.len() * ENTRY_SIZE;
    let mut payloads = Vec::new();
    let mut index = Vec::with_capacity(sorted.len() * ENTRY_SIZE);

    let count = sorted.len() as u32;
    for &(shape, detail, is_far, ref baked) in sorted {
        let offset = (header_len + payloads.len()) as u32;
        let start = payloads.len();
        payloads.push(baked.rounds.len() as u8);
        for (budget, edges) in &baked.rounds {
            payloads.extend_from_slice(&budget.to_le_bytes());
            payloads.extend_from_slice(&(edges.len() as u16).to_le_bytes());
            for &(u, v) in edges {
                payloads.extend_from_slice(&u.to_le_bytes());
                payloads.extend_from_slice(&v.to_le_bytes());
            }
        }
        payloads.extend_from_slice(&(baked.open.len() as u32).to_le_bytes());
        payloads.extend_from_slice(&baked.open);
        let len = (payloads.len() - start) as u32;

        index.extend_from_slice(&shape.to_le_bytes());
        index.push(detail);
        index.push(is_far);
        index.extend_from_slice(&baked.orig_fp.to_le_bytes());
        index.extend_from_slice(&offset.to_le_bytes());
        index.extend_from_slice(&len.to_le_bytes());
    }

    let mut out = Vec::with_capacity(header_len + payloads.len());
    out.extend_from_slice(TABLE_MAGIC);
    out.extend_from_slice(&TABLE_VERSION.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&payloads);
    out
}

fn lookup_living_entry(table: &[u8], shape_id: u16, detail: u8, is_far: bool) -> Option<(u64, &[u8])> {
    if table.len() < 12 || &table[0..4] != TABLE_MAGIC {
        return None;
    }
    let version = u32::from_le_bytes(table[4..8].try_into().ok()?);
    if version != TABLE_VERSION {
        return None;
    }
    let count = u32::from_le_bytes(table[8..12].try_into().ok()?) as usize;
    let index_end = 12 + count * ENTRY_SIZE;
    if table.len() < index_end {
        return None;
    }
    let far_u8 = u8::from(is_far);
    let key_of = |i: usize| -> (u16, u8, u8) {
        let base = 12 + i * ENTRY_SIZE;
        let s = u16::from_le_bytes([table[base], table[base + 1]]);
        (s, table[base + 2], table[base + 3])
    };
    let find = |target: (u16, u8, u8)| -> Option<usize> {
        let mut lo = 0_usize;
        let mut hi = count;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            match key_of(mid).cmp(&target) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return Some(mid),
            }
        }
        None
    };
    let idx = find((shape_id, detail, far_u8)).or_else(|| if detail > 0 { find((shape_id, 0, far_u8)) } else { None })?;
    let base = 12 + idx * ENTRY_SIZE;
    let fp = u64::from_le_bytes(table[base + 4..base + 12].try_into().ok()?);
    let offset = u32::from_le_bytes(table[base + 12..base + 16].try_into().ok()?) as usize;
    let len = u32::from_le_bytes(table[base + 16..base + 20].try_into().ok()?) as usize;
    let payload = table.get(offset..offset + len)?;
    Some((fp, payload))
}

/// Verify that `table` contains an entry matching `solid`'s unsubdivided geometry fingerprint.
pub fn verify_living_entry(table: &[u8], shape_id: u16, detail: u8, is_far: bool, solid: &Solid) -> bool {
    let Some((fp, _)) = lookup_living_entry(table, shape_id, detail, is_far) else {
        return false;
    };
    fp == solid_fingerprint(solid)
}

/// Apply precomputed subdivision and shade bytes from `table` to `solid` in microseconds.
/// Returns `false` if the entry is missing or its geometry fingerprint no longer matches.
pub fn apply_living_table(table: &[u8], shape_id: u16, detail: u8, is_far: bool, solid: &mut Solid) -> bool {
    if solid.corners.is_empty() || solid.indices.is_empty() {
        return true;
    }
    let Some((fp, payload)) = lookup_living_entry(table, shape_id, detail, is_far) else {
        return false;
    };
    if fp != solid_fingerprint(solid) {
        return false;
    }
    let mut pos = 0_usize;
    let Some(&round_count) = payload.get(pos) else { return false };
    pos += 1;
    let mut rounds = Vec::with_capacity(usize::from(round_count));
    for _ in 0..round_count {
        let Some(b_bytes) = payload.get(pos..pos + 2) else { return false };
        let budget = u16::from_le_bytes([b_bytes[0], b_bytes[1]]) as usize;
        pos += 2;
        let Some(e_bytes) = payload.get(pos..pos + 2) else { return false };
        let edge_count = u16::from_le_bytes([e_bytes[0], e_bytes[1]]) as usize;
        pos += 2;
        let end = pos + edge_count * 4;
        let Some(raw_edges) = payload.get(pos..end) else { return false };
        pos = end;
        let mut edges = Vec::with_capacity(edge_count);
        for &[a, b, c, d] in raw_edges.as_chunks::<4>().0 {
            edges.push((u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])));
        }
        rounds.push((budget, edges));
    }
    let Some(v_bytes) = payload.get(pos..pos + 4) else { return false };
    let vert_count = u32::from_le_bytes([v_bytes[0], v_bytes[1], v_bytes[2], v_bytes[3]]) as usize;
    pos += 4;
    let Some(open) = payload.get(pos..pos + vert_count) else { return false };

    for (budget, edges) in &rounds {
        apply_solid_round(solid, edges, *budget);
    }
    if solid.corners.len() != open.len() {
        return false;
    }
    for (c, &v) in solid.corners.iter_mut().zip(open) {
        if !is_solid_unshaded_stuff(solid_stuff(c)) {
            c.color[3] = v;
        }
    }
    true
}

fn refine_solid(solid: &mut Solid, shades: &mut Vec<f32>, inward: &mut Vec<[f32; 3]>, bvh: &Bvh, reach: f32, rays: &[[f32; 3]], budget: usize) -> (usize, Vec<(u16, u16)>) {
    let mut seen: HashMap<(u32, u32), ()> = HashMap::new();
    let mut candidates: Vec<(u32, u32, f32, f32)> = Vec::new();
    for tri in solid.indices.as_chunks::<3>().0 {
        let stuff = solid_stuff(&solid.corners[tri[0] as usize]);
        if is_solid_unshaded_stuff(stuff) || stuff == Stuff::Silvered as i8 {
            continue;
        }
        let [a, b, c] = *tri;
        let (ca, cb, cc) = (&solid.corners[a as usize], &solid.corners[b as usize], &solid.corners[c as usize]);
        if ca.joint == cb.joint && cb.joint == cc.joint && ca.normal[3] == cb.normal[3] && cb.normal[3] == cc.normal[3] {
            let lens = [len3(sub3(cb.at, ca.at)), len3(sub3(cc.at, cb.at)), len3(sub3(ca.at, cc.at))];
            let (best_k, max_len) = if lens[0] >= lens[1] && lens[0] >= lens[2] {
                (0, lens[0])
            } else if lens[1] >= lens[2] {
                (1, lens[1])
            } else {
                (2, lens[2])
            };
            if max_len >= 0.22 {
                let cen = scale3(add3(add3(ca.at, cb.at), cc.at), 1.0 / 3.0);
                let n = unit3(add3(
                    add3([f32::from(ca.normal[0]), f32::from(ca.normal[1]), f32::from(ca.normal[2])],
                         [f32::from(cb.normal[0]), f32::from(cb.normal[1]), f32::from(cb.normal[2])]),
                    [f32::from(cc.normal[0]), f32::from(cc.normal[1]), f32::from(cc.normal[2])],
                ));
                let avg_s = (shades[a as usize] + shades[b as usize] + shades[c as usize]) * (1.0 / 3.0);
                let s_cen = bvh.shade_point(cen, n, reach, rays, None);
                if (s_cen - avg_s).abs() > SUBDIV_THRESHOLD {
                    let (u, v) = match best_k { 0 => (a, b), 1 => (b, c), _ => (c, a) };
                    let key = if u < v { (u, v) } else { (v, u) };
                    let (cu, cv) = (&solid.corners[key.0 as usize], &solid.corners[key.1 as usize]);
                    let mid_p = scale3(add3(add3(cu.at, inward[key.0 as usize]), add3(cv.at, inward[key.1 as usize])), 0.5);
                    let nu = [f32::from(cu.normal[0]), f32::from(cu.normal[1]), f32::from(cu.normal[2])];
                    let nv = [f32::from(cv.normal[0]), f32::from(cv.normal[1]), f32::from(cv.normal[2])];
                    let s_mid = bvh.shade_point(mid_p, unit3(add3(nu, nv)), reach, rays, None);
                    candidates.push((key.0, key.1, (s_cen - avg_s).abs() * max_len, s_mid));
                }
            }
        }
        for [u, v] in [[a, b], [b, c], [c, a]] {
            let key = if u < v { (u, v) } else { (v, u) };
            if seen.insert(key, ()).is_some() {
                continue;
            }
            let (ca, cb) = (&solid.corners[key.0 as usize], &solid.corners[key.1 as usize]);
            if ca.joint != cb.joint || ca.normal[3] != cb.normal[3] {
                continue;
            }
            let len = len3(sub3(cb.at, ca.at));
            if len < MIN_SUBDIV_EDGE {
                continue;
            }
            let mid_p = scale3(add3(add3(ca.at, inward[key.0 as usize]), add3(cb.at, inward[key.1 as usize])), 0.5);
            let na = [f32::from(ca.normal[0]), f32::from(ca.normal[1]), f32::from(ca.normal[2])];
            let nb = [f32::from(cb.normal[0]), f32::from(cb.normal[1]), f32::from(cb.normal[2])];
            let mid_n = unit3(add3(na, nb));
            let avg_s = 0.5 * (shades[key.0 as usize] + shades[key.1 as usize]);
            let s_mid = bvh.shade_point(mid_p, mid_n, reach, rays, None);
            let err = (s_mid - avg_s).abs();
            if err > SUBDIV_THRESHOLD {
                candidates.push((key.0, key.1, err * len, s_mid));
            }
        }
    }
    if candidates.is_empty() {
        return (0, Vec::new());
    }
    candidates.sort_by(|x, y| y.2.total_cmp(&x.2).then(x.0.cmp(&y.0)).then(x.1.cmp(&y.1)));

    let mut selected: HashMap<(u32, u32), f32> = HashMap::new();
    let mut selected_edges: Vec<(u16, u16)> = Vec::new();
    let mut est = 0_usize;
    for (a, b, _, s_mid) in candidates {
        if est + 2 > budget {
            break;
        }
        if a <= u32::from(u16::MAX) && b <= u32::from(u16::MAX) && !selected.contains_key(&(a, b)) {
            selected.insert((a, b), s_mid);
            selected_edges.push((a as u16, b as u16));
            est += 2;
        }
    }
    if selected.is_empty() {
        return (0, Vec::new());
    }

    let mut positions: Vec<[f32; 3]> = solid.corners.iter().map(|c| c.at).collect();
    let mut mid_map: HashMap<(u32, u32), u32> = HashMap::new();
    let mut new_indices = Vec::with_capacity(solid.indices.len() + budget * 3);
    let mut added = 0_usize;

    for tri in solid.indices.as_chunks::<3>().0 {
        let [a, b, c] = *tri;
        let edges = [(a, b), (b, c), (c, a)];
        let mut mids = [None; 3];
        let mut split_count = 0_usize;
        for (k, &(u, v)) in edges.iter().enumerate() {
            let key = if u < v { (u, v) } else { (v, u) };
            if let Some(&s_mid) = selected.get(&key) {
                let idx = *mid_map.entry(key).or_insert_with(|| {
                    let id = solid.corners.len() as u32;
                    let (ca, cb) = (solid.corners[u as usize], solid.corners[v as usize]);
                    let na = [f32::from(ca.normal[0]), f32::from(ca.normal[1]), f32::from(ca.normal[2])];
                    let nb = [f32::from(cb.normal[0]), f32::from(cb.normal[1]), f32::from(cb.normal[2])];
                    let mn = unit3(add3(na, nb));
                    let avg_u8 = |x: u8, y: u8| (u16::from(x) + u16::from(y)).div_ceil(2) as u8;
                    let mid_at = scale3(add3(ca.at, cb.at), 0.5);
                    solid.corners.push(SolidCorner {
                        at: mid_at,
                        normal: [(mn[0] * 127.0) as i8, (mn[1] * 127.0) as i8, (mn[2] * 127.0) as i8, ca.normal[3]],
                        color: [avg_u8(ca.color[0], cb.color[0]), avg_u8(ca.color[1], cb.color[1]), avg_u8(ca.color[2], cb.color[2]), 255],
                        pivot: scale3(add3(ca.pivot, cb.pivot), 0.5),
                        joint: ca.joint,
                    });
                    positions.push(mid_at);
                    shades.push(s_mid);
                    inward.push(scale3(add3(inward[u as usize], inward[v as usize]), 0.5));
                    id
                });
                mids[k] = Some(idx);
                split_count += 1;
            }
        }
        if split_count == 0 || added + split_count > budget {
            new_indices.extend([a, b, c]);
            continue;
        }
        added += split_count;
        emit_subdivided(&mut new_indices, [a, b, c], mids, &positions);
    }
    solid.indices = new_indices;
    (added, selected_edges)
}

#[inline]
fn xf_point(xf: &Affine, p: [f32; 3]) -> [f32; 3] {
    let q = xf.point(v3(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])));
    [q.x as f32, q.y as f32, q.z as f32]
}

#[inline]
fn xf_normal(xf: &Affine, n: [f32; 3]) -> [f32; 3] {
    let d = xf.direction(v3(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]))).unit_or(V3::UP);
    [d.x as f32, d.y as f32, d.z as f32]
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn neg3(a: [f32; 3]) -> [f32; 3] {
    [-a[0], -a[1], -a[2]]
}

#[inline]
fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[inline]
fn dist_sq3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub3(a, b);
    dot3(d, d)
}

#[inline]
fn len3(a: [f32; 3]) -> f32 {
    dot3(a, a).sqrt()
}

#[inline]
fn unit3(a: [f32; 3]) -> [f32; 3] {
    let l = len3(a);
    if l < 1e-12 { [0.0, 1.0, 0.0] } else { [a[0] / l, a[1] / l, a[2] / l] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    type TestNode<'a> = (&'a str, Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>, Option<&'a str>);

    fn make_test_glb(nodes: &[TestNode<'_>]) -> Vec<u8> {
        let mut bin = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut meshes = Vec::new();
        let mut node_vals = Vec::new();
        let mut mats: Vec<String> = Vec::new();

        let mut push = |bytes: &[u8], comp: u32, shape: &str, count: usize| -> usize {
            while !bin.len().is_multiple_of(4) {
                bin.push(0);
            }
            let vi = views.len();
            views.push(json!({ "buffer": 0, "byteOffset": bin.len(), "byteLength": bytes.len() }));
            bin.extend_from_slice(bytes);
            let ai = accessors.len();
            accessors.push(json!({ "bufferView": vi, "componentType": comp, "count": count, "type": shape }));
            ai
        };

        for (name, pos, nrm, idx, mat) in nodes {
            let mut pb = Vec::new();
            for p in pos {
                for v in p {
                    pb.extend_from_slice(&v.to_le_bytes());
                }
            }
            let mut nb = Vec::new();
            for n in nrm {
                for v in n {
                    nb.extend_from_slice(&v.to_le_bytes());
                }
            }
            let mut ib = Vec::new();
            for &i in idx {
                ib.extend_from_slice(&(i as u16).to_le_bytes());
            }
            let pa = push(&pb, F32, "VEC3", pos.len());
            let na = push(&nb, F32, "VEC3", nrm.len());
            let ia = push(&ib, U16, "SCALAR", idx.len());
            let mut prim = json!({ "attributes": { "POSITION": pa, "NORMAL": na }, "indices": ia });
            if let Some(m) = mat {
                let mi = mats.iter().position(|x| x == m).unwrap_or_else(|| {
                    mats.push((*m).into());
                    mats.len() - 1
                });
                prim["material"] = json!(mi);
            }
            let mi = meshes.len();
            meshes.push(json!({ "primitives": [prim] }));
            node_vals.push(json!({ "name": name, "mesh": mi }));
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mat_vals: Vec<Value> = mats.iter().map(|m| json!({ "name": m })).collect();
        let root = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
            "nodes": node_vals,
            "meshes": meshes,
            "materials": mat_vals,
            "accessors": accessors,
            "bufferViews": views,
            "buffers": [{ "byteLength": bin.len() }],
        });
        assemble_glb(&root, &bin).unwrap()
    }

    #[test]
    fn plate_alone_in_the_open_is_not_darkened() {
        let pos = vec![[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]];
        let nrm = vec![[0.0, 1.0, 0.0]; 4];
        let idx = vec![0, 1, 2, 0, 2, 3];
        let raw = make_test_glb(&[("plate", pos, nrm, idx, Some("plain"))]);
        let (shaded, stats) = shade_glb(&raw, None, DEFAULT_RAYS).unwrap();
        assert_eq!(stats.max_shade, 0);
        let model = Model::read(&shaded).unwrap();
        assert!(model.places.iter().all(|p| p.owner[3] == 0));
    }

    #[test]
    fn box_open_at_the_top_is_lighter_at_the_top_than_at_the_bottom() {
        // Five inward-facing faces of a 1 m cube open at y = 1.
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        let mut idx = Vec::new();
        let mut add_quad = |pts: [[f32; 3]; 4], n: [f32; 3]| {
            let b = pos.len() as u32;
            pos.extend_from_slice(&pts);
            nrm.extend_from_slice(&[n; 4]);
            idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        };
        // Floor (y=0, +Y)
        add_quad([[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]], [0.0, 1.0, 0.0]);
        // Four walls facing inward.
        add_quad([[-0.5, 0.0, -0.5], [-0.5, 1.0, -0.5], [0.5, 1.0, -0.5], [0.5, 0.0, -0.5]], [0.0, 0.0, 1.0]);
        add_quad([[0.5, 0.0, 0.5], [0.5, 1.0, 0.5], [-0.5, 1.0, 0.5], [-0.5, 0.0, 0.5]], [0.0, 0.0, -1.0]);
        add_quad([[-0.5, 0.0, 0.5], [-0.5, 1.0, 0.5], [-0.5, 1.0, -0.5], [-0.5, 0.0, -0.5]], [1.0, 0.0, 0.0]);
        add_quad([[0.5, 0.0, -0.5], [0.5, 1.0, -0.5], [0.5, 1.0, 0.5], [0.5, 0.0, 0.5]], [-1.0, 0.0, 0.0]);

        let raw = make_test_glb(&[("box", pos, nrm, idx, Some("plain"))]);
        let (shaded, _) = shade_glb(&raw, None, DEFAULT_RAYS).unwrap();
        let model = Model::read(&shaded).unwrap();

        let (mut top_sum, mut top_n) = (0.0_f64, 0_usize);
        let (mut bot_sum, mut bot_n) = (0.0_f64, 0_usize);
        for p in &model.places {
            if p.pos[1] > 0.9 {
                top_sum += f64::from(p.owner[3]);
                top_n += 1;
            } else if p.pos[1] < 0.1 {
                bot_sum += f64::from(p.owner[3]);
                bot_n += 1;
            }
        }
        let top_avg = top_sum / top_n as f64;
        let bot_avg = bot_sum / bot_n as f64;
        assert!(bot_avg > top_avg + 30.0, "expected bottom ({bot_avg:.1}) darker than top ({top_avg:.1})");
    }

    #[test]
    fn same_model_gives_exact_same_bytes() {
        let pos = vec![
            [-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5],
            [-0.5, 0.0, -0.5], [-0.5, 0.6, -0.5], [0.5, 0.6, -0.5], [0.5, 0.0, -0.5],
        ];
        let nrm = vec![
            [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0],
        ];
        let idx = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
        let raw = make_test_glb(&[("corner", pos, nrm, idx, Some("plain"))]);
        let (a, _) = shade_glb(&raw, None, DEFAULT_RAYS).unwrap();
        let (b, _) = shade_glb(&raw, None, DEFAULT_RAYS).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn model_without_shade_attribute_reads_as_before() {
        let pos = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let nrm = vec![[0.0, 0.0, 1.0]; 3];
        let raw = make_test_glb(&[("tri", pos, nrm, vec![0, 1, 2], Some("plain"))]);
        let model = Model::read(&raw).unwrap();
        assert_eq!(model.places.len(), 3);
        assert!(model.places.iter().all(|p| p.owner[3] == 0));
    }

    #[test]
    fn moving_parts_do_not_darken_fixed_surfaces_behind_them() {
        let plate_pos = vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]];
        let plate_nrm = vec![[0.0, 1.0, 0.0]; 4];
        let stick_pos = vec![[-0.4, 0.05, -0.4], [0.4, 0.05, -0.4], [0.4, 0.05, 0.4], [-0.4, 0.05, 0.4]];
        let stick_nrm = vec![[0.0, -1.0, 0.0]; 4];
        let raw = make_test_glb(&[
            ("panel", plate_pos, plate_nrm, vec![0, 1, 2, 0, 2, 3], Some("plain")),
            ("stick", stick_pos, stick_nrm, vec![0, 1, 2, 0, 2, 3], Some("plain")),
        ]);
        let (shaded, _) = shade_glb(&raw, None, DEFAULT_RAYS).unwrap();
        let model = Model::read(&shaded).unwrap();
        let panel_id = model.parts.iter().position(|p| p.name == "panel").unwrap() as u8;
        let stick_id = model.parts.iter().position(|p| p.name == "stick").unwrap() as u8;
        // Fixed panel sees zero occlusion from moving stick.
        assert!(model.places.iter().filter(|p| p.owner[0] == panel_id).all(|p| p.owner[3] == 0));
        // Moving stick facing down towards the fixed panel IS shaded at rest.
        assert!(model.places.iter().filter(|p| p.owner[0] == stick_id).all(|p| p.owner[3] > 60));
    }

    #[test]
    fn clear_glass_does_not_hide_and_tinted_glass_hides_a_little() {
        let floor = (vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]], vec![[0.0, 1.0, 0.0]; 4]);
        let lid = (vec![[-1.0, 0.1, -1.0], [1.0, 0.1, -1.0], [1.0, 0.1, 1.0], [-1.0, 0.1, 1.0]], vec![[0.0, 1.0, 0.0]; 4]);
        let clear = make_test_glb(&[
            ("panel", floor.0.clone(), floor.1.clone(), vec![0, 1, 2, 0, 2, 3], Some("plain")),
            ("hud_glass", lid.0.clone(), lid.1.clone(), vec![0, 1, 2, 0, 2, 3], Some("hud_glass")),
        ]);
        let tinted = make_test_glb(&[
            ("panel", floor.0.clone(), floor.1.clone(), vec![0, 1, 2, 0, 2, 3], Some("plain")),
            ("glass_roof", lid.0.clone(), lid.1.clone(), vec![0, 1, 2, 0, 2, 3], Some("canopy_glass")),
        ]);
        let solid = make_test_glb(&[
            ("panel", floor.0, floor.1, vec![0, 1, 2, 0, 2, 3], Some("plain")),
            ("roof", lid.0, lid.1, vec![0, 1, 2, 0, 2, 3], Some("plain")),
        ]);
        let panel_shade = |raw: &[u8]| {
            let (s, _) = shade_glb(raw, None, DEFAULT_RAYS).unwrap();
            let m = Model::read(&s).unwrap();
            let id = m.parts.iter().position(|p| p.name == "panel").unwrap() as u8;
            let vals: Vec<u8> = m.places.iter().filter(|p| p.owner[0] == id).map(|p| p.owner[3]).collect();
            vals.iter().map(|&v| f64::from(v)).sum::<f64>() / vals.len() as f64
        };
        let s_clear = panel_shade(&clear);
        let s_tinted = panel_shade(&tinted);
        let s_solid = panel_shade(&solid);
        assert_eq!(s_clear, 0.0);
        assert!(s_tinted > 5.0 && s_tinted < s_solid * 0.4, "clear={s_clear} tinted={s_tinted} solid={s_solid}");
    }

    #[test]
    fn each_shipped_cockpit_has_verified_shade() {
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models"));
        for name in ["cockpit.glb", "cub_cockpit.glb", "gunship_cockpit.glb", "heron_cockpit.glb", "swift_cockpit.glb"] {
            let bytes = std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            let report = verify_glb_shade(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(report.has_shade, "{name} is missing _SHADE; run `guns shade`");
            assert!(report.max_shade > 40, "{name} shade is nearly empty (max={})", report.max_shade);
            assert_eq!(
                report.stored_fingerprint.as_deref(),
                Some(report.computed_fingerprint.as_str()),
                "{name} corners changed since `guns shade` was run"
            );
        }
    }
}
