//! Procedural geometry for space: the asteroid rock extracted from its distance function by surface nets, and the moored ship.
//!
//! Vertices are stored in world metres as `f32`, shifted relative to the eye in the vertex shader (and for high-precision
//! chunks, relative to a chunk origin). Everything is built in code so no asset budget is used.

use guns_core::{V3, v3};

/// What the renderer asks of the asteroid rock. Implemented by `guns_app::mine::rock::Rock`.
pub trait RockField: Send + Sync {
    fn seed(&self) -> u64;
    /// Signed distance from the surface in metres: positive in air, negative inside rock. `cell` is the mesh step size.
    fn field(&self, p: V3, cell: f64) -> f64;
    /// Outward unit normal at `p`.
    fn out(&self, p: V3) -> V3;
    /// Tunnel mouth position and outward normal.
    fn mouth(&self) -> (V3, V3);
    fn orbital_sites(&self) -> Option<[(V3, f64); 4]> { None }
    fn works(&self) -> Option<[V3; 8]> { None }
    /// Primary cavern centre and approximate radius.
    fn cavern(&self) -> (V3, f64);
    /// All caverns carved in the asteroid: `(centre, approximate_radius)`.
    fn caverns(&self) -> Vec<(V3, f64)> {
        vec![self.cavern()]
    }
    /// If `p` is near the tunnel bore: `(distance_along_tunnel, wall_gap, radial_out_dir)`.
    fn tunnel(&self, p: V3) -> Option<(f64, f64, V3)>;
    /// How deep `p` sits in a crater bowl, 0..1.
    fn bowl(&self, p: V3) -> f32;
    /// Work lamp positions and wall normals along the tunnel.
    fn lamps(&self) -> Vec<(V3, V3)>;
    /// Axis-aligned boxes invalidated by live rock carving since the last drain.
    fn drain_dirty_boxes(&self) -> Vec<(V3, V3)> {
        Vec::new()
    }
    /// How freshly carved `p` is (0..1), giving mined rock a bright exposed metallic sheen.
    fn carved(&self, _p: V3) -> f32 {
        0.0
    }
}

/// One vertex of the asteroid rock mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RockVertex {
    /// World position in metres.
    pub pos: [f32; 3],
    /// Material pack: x = bore cut (0 exterior .. 1 freshly bored), y = crater dust (0..1) or fragment height encoded as -1-height, z = cavern share (0..1),
    /// w = distance along tunnel in metres (for drill grooves).
    pub mat: [f32; 4],
    /// Outward unit normal.
    pub normal: [f32; 3],
    /// Padding / future seam weight.
    pub seam: f32,
}

/// One vertex of a solid procedural prop (the moored ship, mining machines, drifting chips).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PropVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Base linear colour.
    pub color: [f32; 3],
    /// x = metallic (0..1), y = roughness (0.04..1), z = emissive strength (0..N), w = tag.
    pub pbr: [f32; 4],
}

/// A finished mesh block ready for the graphics card.
#[derive(Clone, Debug)]
pub struct Mesh<V> {
    pub vertices: Vec<V>,
    pub indices: Vec<u32>,
}

impl<V> Default for Mesh<V> {
    fn default() -> Mesh<V> {
        Mesh { vertices: Vec::new(), indices: Vec::new() }
    }
}

/// Extract a crack-free LOD surface-nets chunk covering `[min, min + step * count]^3`.
///
/// Samples 1 extra cell on EVERY side (`-1..=count+1` -> `count + 3` corners, `count + 2` cells) and emits quads for edges
/// `1..=count+1` so every chunk overlaps its neighbours by a full half-cell on all six faces. This guarantees zero cracks
/// between different LOD levels without protruding skirts, and the outermost 1-cell overlap ring tucks gently inward along
/// `-normal` so it sits cleanly behind a finer neighbour.
pub fn extract_lod_chunk(rock: &dyn RockField, min: V3, step: f64, count: usize) -> Mesh<RockVertex> {
    // Grid corners: indices 0..=count+2 correspond to offsets -1..=count+1 in cell units.
    let n = count + 3;
    let total = n * n * n;
    let mut vals = vec![0.0_f64; total];
    let idx = |x: usize, y: usize, z: usize| (x * n + y) * n + z;

    let mut has_neg = false;
    let mut has_pos = false;
    for x in 0..n {
        let px = min.x + (x as f64 - 1.0) * step;
        for y in 0..n {
            let py = min.y + (y as f64 - 1.0) * step;
            for z in 0..n {
                let pz = min.z + (z as f64 - 1.0) * step;
                let d = rock.field(v3(px, py, pz), step);
                vals[idx(x, y, z)] = d;
                has_neg |= d <= 0.0;
                has_pos |= d > 0.0;
            }
        }
    }
    if !has_neg || !has_pos {
        return Mesh::default();
    }

    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];

    // Cell indices 0..count+2 correspond to offsets -1..=count.
    let cn = count + 2;
    let mut cell_vert = vec![u32::MAX; cn * cn * cn];
    let cidx = |x: usize, y: usize, z: usize| (x * cn + y) * cn + z;
    let mut vertices = Vec::new();
    let caverns = rock.caverns();

    let grad = |p: V3| -> V3 {
        let h = (step * 0.25).clamp(0.15, 6.0);
        let e1 = v3(h, -h, -h);
        let e2 = v3(-h, -h, h);
        let e3 = v3(-h, h, -h);
        let e4 = v3(h, h, h);
        let a = rock.field(p + e1, step);
        let b = rock.field(p + e2, step);
        let c = rock.field(p + e3, step);
        let d = rock.field(p + e4, step);
        (e1 * a + e2 * b + e3 * c + e4 * d).unit_or(rock.out(p))
    };

    for cx in 0..cn {
        for cy in 0..cn {
            for cz in 0..cn {
                let mut corners = [0.0_f64; 8];
                let mut mask = 0u8;
                for c in 0..8 {
                    let v = vals[idx(cx + (c & 1), cy + ((c >> 1) & 1), cz + ((c >> 2) & 1))];
                    corners[c] = v;
                    if v <= 0.0 {
                        mask |= 1 << c;
                    }
                }
                if mask == 0 || mask == 255 {
                    continue;
                }
                let mut sum = V3::ZERO;
                let mut hits = 0u32;
                for &(a, b) in &EDGES {
                    let (va, vb) = (corners[a], corners[b]);
                    if (va <= 0.0) == (vb <= 0.0) {
                        continue;
                    }
                    let t = (va / (va - vb)).clamp(0.0, 1.0);
                    let pa = v3((a & 1) as f64, ((a >> 1) & 1) as f64, ((a >> 2) & 1) as f64);
                    let pb = v3((b & 1) as f64, ((b >> 1) & 1) as f64, ((b >> 2) & 1) as f64);
                    sum += pa + (pb - pa) * t;
                    hits += 1;
                }
                if hits == 0 {
                    continue;
                }
                let local = sum * (1.0 / f64::from(hits));
                let mut p = v3(
                    min.x + (cx as f64 - 1.0 + local.x) * step,
                    min.y + (cy as f64 - 1.0 + local.y) * step,
                    min.z + (cz as f64 - 1.0 + local.z) * step,
                );
                // Estimate initial projection normal from the 8 already-sampled cell corners (0 extra SDF calls),
                // then evaluate the exact 4-tap gradient once at the projected surface point.
                let gx = (corners[1] + corners[3] + corners[5] + corners[7]) - (corners[0] + corners[2] + corners[4] + corners[6]);
                let gy = (corners[2] + corners[3] + corners[6] + corners[7]) - (corners[0] + corners[1] + corners[4] + corners[5]);
                let gz = (corners[4] + corners[5] + corners[6] + corners[7]) - (corners[0] + corners[1] + corners[2] + corners[3]);
                let init_nrm = v3(gx, gy, gz).unit_or(V3::UP);
                let d0 = rock.field(p, step);
                p -= init_nrm * d0.clamp(-step * 0.45, step * 0.45);
                let nrm = grad(p);

                // Tuck the outermost overlap ring slightly inward so coarser neighbours never poke through finer ones.
                let is_border = cx == 0 || cy == 0 || cz == 0 || cx == cn - 1 || cy == cn - 1 || cz == cn - 1;
                if is_border {
                    p -= nrm * (step * 0.06);
                }

                let (bore, far) = match rock.tunnel(p) {
                    Some((far, gap, _)) if gap < 14.0 => (((14.0 - gap) / 14.0).clamp(0.0, 1.0) as f32, far as f32),
                    _ => (0.0, 0.0),
                };
                let mut cavern = 0.0_f32;
                for &(cavern_at, cavern_r) in &caverns {
                    let cav_dist = (p - cavern_at).length();
                    let c = ((cavern_r * 1.35 - cav_dist) / (cavern_r * 0.35)).clamp(0.0, 1.0) as f32;
                    cavern = cavern.max(c);
                }
                let dust = rock.bowl(p);
                let cut = bore.max(cavern).max(rock.carved(p));

                cell_vert[cidx(cx, cy, cz)] = vertices.len() as u32;
                vertices.push(RockVertex {
                    pos: p.to_f32(),
                    mat: [cut, dust, cavern, far],
                    normal: nrm.to_f32(),
                    seam: if is_border { 1.0 } else { 0.0 },
                });
            }
        }
    }

    let mut indices = Vec::with_capacity(vertices.len() * 6);
    let mut emit_quad = |a: u32, b: u32, c: u32, d: u32, flip: bool| {
        if a == u32::MAX || b == u32::MAX || c == u32::MAX || d == u32::MAX {
            return;
        }
        if flip {
            indices.extend_from_slice(&[a, c, b, a, d, c]);
        } else {
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    };

    // Emit quads across all interior edges of the expanded (count+2)-cell box (edges in 1..=count+1)
    // so every chunk overlaps its neighbours across all six faces with zero LOD cracks.
    for x in 1..=count + 1 {
        for y in 1..=count + 1 {
            for z in 1..=count + 1 {
                if x < n - 1 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x + 1, y, z)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x, y - 1, z - 1)],
                            cell_vert[cidx(x, y, z - 1)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            a0,
                        );
                    }
                }
                if y < n - 1 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x, y + 1, z)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x - 1, y, z - 1)],
                            cell_vert[cidx(x - 1, y, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y, z - 1)],
                            a0,
                        );
                    }
                }
                if z < n - 1 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x, y, z + 1)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x - 1, y - 1, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x - 1, y, z)],
                            a0,
                        );
                    }
                }
            }
        }
    }

    // A fragment belongs to one triangle. Place it in that plane, including
    // on steep banks, so a cut takes the rubble with the supporting surface.
    if step <= 8. && (min-rock.mouth().0).length_sq() < 470.*470. {
        let count = indices.len();
        for i in (0..count).step_by(3) {
            let [a,b,c] = [0,1,2].map(|j| vertices[indices[i+j] as usize]);
            if [a,b,c].iter().any(|v| v.mat[0] > 0.25 || v.seam > 0.) { continue; }
            let point = |p: [f32;3]| v3(p[0] as f64,p[1] as f64,p[2] as f64);
            let [p,q,r] = [a,b,c].map(|v| point(v.pos));
            let center = (p+q+r)*(1./3.);
            let [sx,sy,sz] = center.to_f32().map(f32::to_bits);
            let mut seed = sx ^ sy.rotate_left(11) ^ sz.rotate_left(21);
            let mut draw = || {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                f64::from(seed) / 4294967296.
            };
            if draw() > (if step <= 4. { 0.22 } else { 0.052 }) { continue; }
            let plane = (q-p).cross(r-p);
            if plane.length_sq() < 0.01 { continue; }
            let mut normal = plane.unit_or(V3::UP);
            if normal.dot(point(a.normal)) < 0. { normal = -normal; }
            let x = (q-p).unit_or(V3::RIGHT);
            let y = normal.cross(x);
            let size = 0.22+draw().powi(2)*1.26;
            let chips = if step <= 4. { 4 } else { 2 };
            for j in 0..chips {
                // Barycentric sampling keeps even the satellite chips anchored.
                let t = draw().sqrt();
                let s = draw();
                let anchor = if j==0 { center } else { p*(1.-t)+(q*(1.-s)+r*s)*t };
                let scale = if j==0 { size } else { size*(0.13+draw()*0.38) };
                let (sn,cs) = (draw()*std::f64::consts::TAU).sin_cos();
                let u = (x*cs+y*sn)*scale;
                let v = (y*cs-x*sn)*(scale*(0.36+0.54*draw()));
                let base = anchor-normal*(scale*0.28);
                let h = normal*(scale*(0.25+0.67*draw()));
                let crown = anchor+h + u*(draw()*0.52-0.26);
                let mut facet = |a: V3,b: V3,c: V3| {
                    let n = (b-a).cross(c-a).unit_or(normal).to_f32();
                    let first = vertices.len() as u32;
                    for w in [a,b,c] {
                        // Negative dust identifies a detached face. Darken
                        // only the buried edge, leaving exposed tops intact.
                        let height = ((w-anchor).dot(normal)/scale).clamp(0.,0.55);
                        vertices.push(RockVertex { pos:w.to_f32(), normal:n,
                            mat:[0.,-1.-height as f32,0.,0.], seam:0. });
                    }
                    indices.extend_from_slice(&[first,first+1,first+2]);
                };
                let foot = [base+u,base+v,base-u,base-v];
                if j == 0 {
                    // A tilted broken slab with chipped shoulders.
                    let w = 0.38+0.42*draw();
                    let cap = [crown+u*w-h*0.36,crown+v*w,crown-u*w,crown-v*w-h*0.16];
                    for k in 0..4 {
                        let l = (k+1)%4;
                        facet(foot[k],foot[l],cap[k]);
                        facet(cap[k],foot[l],cap[l]);
                    }
                    facet(cap[0],cap[1],cap[2]);
                    facet(cap[0],cap[2],cap[3]);
                } else {
                    for k in 0..4 { facet(foot[k],foot[(k+1)%4],crown); }
                }
            }
        }
    }
    Mesh { vertices, indices }
}

/// Extract a watertight surface-nets mesh of `rock` inside the axis-aligned box `[min, min + step * count]` with `count`
/// cells on each axis. If `skip_inside` is given, cells whose centres lie inside that AABB are skipped so a finer block
/// can replace them without overlap.
pub fn extract_block(
    rock: &dyn RockField,
    min: V3,
    step: f64,
    count: usize,
    skip_inside: Option<(V3, V3)>,
) -> Mesh<RockVertex> {
    let n = count + 1;
    let total = n * n * n;
    let mut vals = vec![0.0_f64; total];
    let idx = |x: usize, y: usize, z: usize| (x * n + y) * n + z;

    // Sample the signed distance field on the grid corners.
    let mut has_neg = false;
    let mut has_pos = false;
    for x in 0..n {
        let px = min.x + x as f64 * step;
        for y in 0..n {
            let py = min.y + y as f64 * step;
            for z in 0..n {
                let pz = min.z + z as f64 * step;
                let d = rock.field(v3(px, py, pz), step);
                vals[idx(x, y, z)] = d;
                has_neg |= d <= 0.0;
                has_pos |= d > 0.0;
            }
        }
    }
    if !has_neg || !has_pos {
        return Mesh::default();
    }

    // 12 edges of a unit cube as corner index pairs (bit0=x, bit1=y, bit2=z).
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7),
        (0, 2), (1, 3), (4, 6), (5, 7),
        (0, 4), (1, 5), (2, 6), (3, 7),
    ];

    let mut cell_vert = vec![u32::MAX; count * count * count];
    let cidx = |x: usize, y: usize, z: usize| (x * count + y) * count + z;
    let mut vertices = Vec::new();
    let caverns = rock.caverns();

    let grad = |p: V3| -> V3 {
        let h = (step * 0.25).clamp(0.15, 6.0);
        let e1 = v3(h, -h, -h);
        let e2 = v3(-h, -h, h);
        let e3 = v3(-h, h, -h);
        let e4 = v3(h, h, h);
        let a = rock.field(p + e1, step);
        let b = rock.field(p + e2, step);
        let c = rock.field(p + e3, step);
        let d = rock.field(p + e4, step);
        (e1 * a + e2 * b + e3 * c + e4 * d).unit_or(rock.out(p))
    };

    for cx in 0..count {
        for cy in 0..count {
            for cz in 0..count {
                if let Some((lo, hi)) = skip_inside {
                    let mid = v3(
                        min.x + (cx as f64 + 0.5) * step,
                        min.y + (cy as f64 + 0.5) * step,
                        min.z + (cz as f64 + 0.5) * step,
                    );
                    if mid.x > lo.x && mid.x < hi.x && mid.y > lo.y && mid.y < hi.y && mid.z > lo.z && mid.z < hi.z {
                        continue;
                    }
                }
                let mut corners = [0.0_f64; 8];
                let mut mask = 0u8;
                for c in 0..8 {
                    let v = vals[idx(cx + (c & 1), cy + ((c >> 1) & 1), cz + ((c >> 2) & 1))];
                    corners[c] = v;
                    if v <= 0.0 {
                        mask |= 1 << c;
                    }
                }
                if mask == 0 || mask == 255 {
                    continue;
                }
                let mut sum = V3::ZERO;
                let mut hits = 0u32;
                for &(a, b) in &EDGES {
                    let (va, vb) = (corners[a], corners[b]);
                    if (va <= 0.0) == (vb <= 0.0) {
                        continue;
                    }
                    let t = (va / (va - vb)).clamp(0.0, 1.0);
                    let pa = v3((a & 1) as f64, ((a >> 1) & 1) as f64, ((a >> 2) & 1) as f64);
                    let pb = v3((b & 1) as f64, ((b >> 1) & 1) as f64, ((b >> 2) & 1) as f64);
                    sum += pa + (pb - pa) * t;
                    hits += 1;
                }
                if hits == 0 {
                    continue;
                }
                let local = sum * (1.0 / f64::from(hits));
                let mut p = v3(
                    min.x + (cx as f64 + local.x) * step,
                    min.y + (cy as f64 + local.y) * step,
                    min.z + (cz as f64 + local.z) * step,
                );
                // One Newton projection step onto the zero level set at this mesh scale.
                let nrm = grad(p);
                let d0 = rock.field(p, step);
                p -= nrm * d0.clamp(-step * 0.45, step * 0.45);
                let nrm = grad(p);

                let (bore, far) = match rock.tunnel(p) {
                    Some((far, gap, _)) if gap < 14.0 => (((14.0 - gap) / 14.0).clamp(0.0, 1.0) as f32, far as f32),
                    _ => (0.0, 0.0),
                };
                let mut cavern = 0.0_f32;
                for &(cavern_at, cavern_r) in &caverns {
                    let cav_dist = (p - cavern_at).length();
                    let c = ((cavern_r * 1.35 - cav_dist) / (cavern_r * 0.35)).clamp(0.0, 1.0) as f32;
                    cavern = cavern.max(c);
                }
                let dust = rock.bowl(p);
                let cut = bore.max(cavern).max(rock.carved(p));

                cell_vert[cidx(cx, cy, cz)] = vertices.len() as u32;
                vertices.push(RockVertex {
                    pos: p.to_f32(),
                    mat: [cut, dust, cavern, far],
                    normal: nrm.to_f32(),
                    seam: 0.0,
                });
            }
        }
    }

    let mut indices = Vec::with_capacity(vertices.len() * 6);
    let mut emit_quad = |a: u32, b: u32, c: u32, d: u32, flip: bool| {
        if a == u32::MAX || b == u32::MAX || c == u32::MAX || d == u32::MAX {
            return;
        }
        if flip {
            indices.extend_from_slice(&[a, c, b, a, d, c]);
        } else {
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    };

    // Emit quads for interior grid edges crossing the zero surface.
    for x in 0..count {
        for y in 0..count {
            for z in 0..count {
                // Edge along X: (x, y, z) -> (x+1, y, z), surrounded by 4 cells in YZ.
                if y > 0 && z > 0 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x + 1, y, z)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x, y - 1, z - 1)],
                            cell_vert[cidx(x, y, z - 1)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            a0,
                        );
                    }
                }
                // Edge along Y: (x, y, z) -> (x, y+1, z), surrounded by 4 cells in XZ.
                if x > 0 && z > 0 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x, y + 1, z)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x - 1, y, z - 1)],
                            cell_vert[cidx(x - 1, y, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y, z - 1)],
                            a0,
                        );
                    }
                }
                // Edge along Z: (x, y, z) -> (x, y, z+1), surrounded by 4 cells in XY.
                if x > 0 && y > 0 {
                    let a0 = vals[idx(x, y, z)] <= 0.0;
                    let a1 = vals[idx(x, y, z + 1)] <= 0.0;
                    if a0 != a1 {
                        emit_quad(
                            cell_vert[cidx(x - 1, y - 1, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x - 1, y, z)],
                            a0,
                        );
                    }
                }
            }
        }
    }

    Mesh { vertices, indices }
}

/// A plain cylinder+cone placeholder hull for the moored 9 m x 52 m ship in the first playable cut.
/// Replaced with the full detailed bare-steel ship in step 4f.
pub fn plain_ship() -> Mesh<PropVertex> {
    let mut mesh = Mesh::default();
    let segs = 24usize;
    let r = 4.5_f32;
    let aft = -26.0_f32;
    let nose_base = 10.0_f32;
    let tip = 26.0_f32;
    let steel = [0.68, 0.71, 0.75];
    let pbr = [0.85, 0.35, 0.0, 0.0];

    let push_ring = |m: &mut Mesh<PropVertex>, z: f32, rad: f32, nz: f32| -> u32 {
        let base = m.vertices.len() as u32;
        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin());
            let len = (1.0 + nz * nz).sqrt();
            m.vertices.push(PropVertex {
                pos: [ca * rad, sa * rad, z],
                normal: [ca / len, sa / len, nz / len],
                color: steel,
                pbr,
            });
        }
        base
    };

    let stitch = |m: &mut Mesh<PropVertex>, r0: u32, r1: u32| {
        for i in 0..segs as u32 {
            let (a, b, c, d) = (r0 + i, r0 + i + 1, r1 + i + 1, r1 + i);
            m.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    };

    // Cylindrical body from aft (-26) to nose base (+10).
    let b0 = push_ring(&mut mesh, aft, r, 0.0);
    let b1 = push_ring(&mut mesh, nose_base, r, 0.0);
    stitch(&mut mesh, b0, b1);

    // Ogive nosecone from +10 to +26.
    let mut prev = b1;
    for s in 1..=8 {
        let t = s as f32 / 8.0;
        let z = nose_base + (tip - nose_base) * t;
        let rad = r * (1.0 - t * t).max(0.0).sqrt();
        let ring = push_ring(&mut mesh, z, rad, 0.35 * t);
        stitch(&mut mesh, prev, ring);
        prev = ring;
    }

    // Aft cap.
    let cap_center = mesh.vertices.len() as u32;
    mesh.vertices.push(PropVertex { pos: [0.0, 0.0, aft], normal: [0.0, 0.0, -1.0], color: [0.22, 0.23, 0.25], pbr: [0.8, 0.5, 0.0, 0.0] });
    let cap_ring = mesh.vertices.len() as u32;
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        mesh.vertices.push(PropVertex { pos: [a.cos() * r, a.sin() * r, aft], normal: [0.0, 0.0, -1.0], color: [0.22, 0.23, 0.25], pbr: [0.8, 0.5, 0.0, 0.0] });
    }
    for i in 0..segs as u32 {
        mesh.indices.extend_from_slice(&[cap_center, cap_ring + i + 1, cap_ring + i]);
    }

    mesh
}

#[cfg(test)]
mod scree_tests {
    use super::*;

    struct Bank(f32);
    impl RockField for Bank {
        fn seed(&self) -> u64 { 1 }
        fn field(&self, p: V3, _: f64) -> f64 { (p.y - 0.73*p.x - 0.57)*0.808 }
        fn out(&self, _: V3) -> V3 { v3(-0.73,1.,0.).unit_or(V3::UP) }
        fn mouth(&self) -> (V3,V3) { (V3::ZERO,V3::UP) }
        fn cavern(&self) -> (V3,f64) { (V3::UP*500.,1.) }
        fn tunnel(&self, _: V3) -> Option<(f64,f64,V3)> { None }
        fn lamps(&self) -> Vec<(V3,V3)> { vec![] }
        fn bowl(&self, _: V3) -> f32 { 0. }
        fn carved(&self, _: V3) -> f32 { self.0 }
    }

    #[test]
    fn scree_straddles_steep_ground_and_leaves_with_the_cut() {
        for step in [4.,8.] {
            let chunk = |cut| extract_lod_chunk(&Bank(cut), v3(-32.,-32.,-32.),step,16);
            let first = chunk(0.);
            let fragments = |m: &Mesh<RockVertex>| m.vertices.iter()
                .filter(|v| v.mat[1]<0.).map(|v| v.pos).collect::<Vec<_>>();
            let points = fragments(&first);
            assert!(!points.is_empty());
            assert_eq!(points,fragments(&chunk(0.)));
            assert!(fragments(&chunk(1.)).is_empty());
            let mut group = points.as_slice();
            while !group.is_empty() {
                for facets in [10,4,4,4].into_iter().take(if step==4. { 4 } else { 2 }) {
                    let (chip,rest) = group.split_at(3*facets);
                    let distance = |p: &[f32;3]| Bank(0.).field(v3(p[0] as f64,p[1] as f64,p[2] as f64),step);
                    assert!(chip.iter().any(|p| distance(p)<0.));
                    assert!(chip.iter().any(|p| distance(p)>0.));
                    group = rest;
                }
            }
        }
    }
}
