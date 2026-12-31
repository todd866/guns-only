//! Procedural 9 m x 52 m bare stainless-steel ship mesh, built entirely in code (no external assets, no names or logos).
//!
//! Local coordinates: `+Z` toward nose (`-26.0` aft skirt .. `+26.0` nose tip), `+Y` dorsal (open payload bay & viewport
//! windows), `-Y` windward belly (black thermal tiles), `±X` port/starboard (forward and aft flaps).

use crate::space_mesh::{Mesh, PropVertex};
use std::f32::consts::{PI, TAU};

const RADIUS: f32 = 4.5;
const AFT_Z: f32 = -26.0;
const NOSE_BASE_Z: f32 = 11.2;
const TIP_Z: f32 = 26.0;

// Bay aperture cleanly inside the cylindrical barrel on the dorsal (+Y) side.
const BAY_Z0: f32 = -1.8;
const BAY_Z1: f32 = 10.6;
const BAY_HALF_ANG: f32 = 0.84; // ~48 degrees either side of +Y

// Materials: (linear rgb, [metallic, roughness, emissive, tag])
// tag 1.0 = bare stainless steel barrel (enables subtle weld-ring shader modulation).
const STEEL: ([f32; 3], [f32; 4]) = ([0.82, 0.85, 0.89], [0.96, 0.14, 0.0, 1.0]);
const STEEL_FLAT: ([f32; 3], [f32; 4]) = ([0.76, 0.79, 0.83], [0.95, 0.20, 0.0, 0.0]);
const STEEL_DARK: ([f32; 3], [f32; 4]) = ([0.34, 0.37, 0.41], [0.90, 0.30, 0.0, 0.0]);
const TILES: ([f32; 3], [f32; 4]) = ([0.020, 0.021, 0.024], [0.06, 0.86, 0.0, 0.0]);
const BAY_WALL: ([f32; 3], [f32; 4]) = ([0.14, 0.16, 0.19], [0.72, 0.48, 0.0, 0.0]);
const BAY_TRUSS: ([f32; 3], [f32; 4]) = ([0.42, 0.45, 0.49], [0.85, 0.34, 0.0, 0.0]);
const NOZZLE: ([f32; 3], [f32; 4]) = ([0.24, 0.22, 0.21], [0.92, 0.32, 0.0, 0.0]);
const NOZZLE_IN: ([f32; 3], [f32; 4]) = ([0.04, 0.04, 0.05], [0.40, 0.70, 0.0, 0.0]);
const WINDOW: ([f32; 3], [f32; 4]) = ([0.95, 0.80, 0.52], [0.15, 0.12, 1.15, 0.0]);
const BAY_LAMP: ([f32; 3], [f32; 4]) = ([1.0, 0.94, 0.82], [0.0, 0.2, 6.5, 0.0]);
const BEACON_W: ([f32; 3], [f32; 4]) = ([0.95, 0.98, 1.0], [0.0, 0.2, 5.0, 0.0]);

/// Build the complete 9 m x 52 m moored ship mesh.
pub fn build_ship() -> Mesh<PropVertex> {
    let mut m = Mesh::default();
    hull_and_bay(&mut m);
    bay_interior(&mut m);
    bay_doors(&mut m);
    viewports(&mut m);
    aft_flaps(&mut m);
    forward_flaps(&mut m);
    engine_bay(&mut m);
    beacons(&mut m);
    m
}

/// Radius of the outer hull at axial station `z` in `[-26, +26]`.
fn hull_radius(z: f32) -> f32 {
    if z <= NOSE_BASE_Z {
        return RADIUS;
    }
    let t = ((z - NOSE_BASE_Z) / (TIP_Z - NOSE_BASE_Z)).clamp(0.0, 1.0);
    // Sleek tangent ogive: smooth curve from cylinder into an iconic pointed-rounded nosecone.
    let len = TIP_Z - NOSE_BASE_Z;
    let rho = (RADIUS * RADIUS + len * len) / (2.0 * RADIUS);
    let x = t * len;
    let r = (rho * rho - x * x).max(0.0).sqrt() + RADIUS - rho;
    // Slight spherical rounding over the final 0.7 m tip.
    r.max(0.0)
}

/// Outward radial normal Z-slope `dr/dz` at axial station `z`.
fn hull_nz(z: f32) -> f32 {
    if z <= NOSE_BASE_Z {
        return 0.0;
    }
    let dz = 0.2;
    let r0 = hull_radius((z - dz).max(NOSE_BASE_Z));
    let r1 = hull_radius((z + dz).min(TIP_Z));
    (-(r1 - r0) / (2.0 * dz)).clamp(0.0, 4.0)
}

/// Angle `a` measured from `+Y` (0 = dorsal `+Y`, `PI` = ventral `-Y` heatshield, `±PI/2` = `±X`).
fn hull_mat(a: f32, z: f32) -> ([f32; 3], [f32; 4]) {
    let ventral = (a.abs() - PI).abs();
    // Black ceramic heatshield covers the windward belly (~156 degrees around -Y) all the way to the nose tip.
    if ventral < 1.36 {
        return TILES;
    }
    // Subtle ring-to-ring stainless variation every 1.8 m barrel section.
    let ring = ((z - AFT_Z) / 1.8).floor() as i32;
    let shade = if ring % 2 == 0 { 1.0 } else { 0.94 };
    let rough = if ring % 3 == 0 { 0.14 } else { 0.18 };
    ([STEEL.0[0] * shade, STEEL.0[1] * shade, STEEL.0[2] * shade], [0.96, rough, 0.0, 1.0])
}

/// Main cylindrical body + ogive nosecone, with the open payload bay cut cleanly out of the dorsal side.
fn hull_and_bay(m: &mut Mesh<PropVertex>) {
    let segs = 48usize;
    let mut zs = Vec::new();
    // Cylindrical barrel rings every ~1.8 m, snapping cleanly to bay edges.
    let mut z = AFT_Z;
    while z < BAY_Z0 - 0.1 {
        zs.push(z);
        z += 2.125;
    }
    zs.push(BAY_Z0);
    for i in 1..=6 {
        zs.push(BAY_Z0 + (BAY_Z1 - BAY_Z0) * (i as f32 / 6.0));
    }
    // Ogive nose stations.
    for i in 1..=11 {
        let t = i as f32 / 11.0;
        let nz = BAY_Z1 + (TIP_Z - BAY_Z1) * t;
        zs.push(nz);
    }

    for w in zs.windows(2) {
        let (z0, z1) = (w[0], w[1]);
        let zmid = 0.5 * (z0 + z1);
        let in_bay_z = zmid > BAY_Z0 && zmid < BAY_Z1;
        let (r0, r1) = (hull_radius(z0), hull_radius(z1));
        let (nz0, nz1) = (hull_nz(z0), hull_nz(z1));

        for i in 0..segs {
            let a0 = -PI + TAU * (i as f32 / segs as f32);
            let a1 = -PI + TAU * ((i + 1) as f32 / segs as f32);
            let amid = 0.5 * (a0 + a1);
            // Leave the dorsal payload bay aperture completely open!
            if in_bay_z && amid.abs() < BAY_HALF_ANG {
                continue;
            }
            let (col, pbr) = hull_mat(amid, zmid);
            let pt = |a: f32, r: f32, zv: f32, nz: f32| -> PropVertex {
                let (sa, ca) = (a.sin(), a.cos()); // a=0 -> +Y, a=PI/2 -> +X
                let len = (1.0 + nz * nz).sqrt();
                PropVertex {
                    pos: [sa * r, ca * r, zv],
                    normal: [sa / len, ca / len, nz / len],
                    color: col,
                    pbr,
                }
            };
            let base = m.vertices.len() as u32;
            m.vertices.push(pt(a0, r0, z0, nz0));
            m.vertices.push(pt(a1, r0, z0, nz0));
            m.vertices.push(pt(a1, r1, z1, nz1));
            m.vertices.push(pt(a0, r1, z1, nz1));
            m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    // Rounded nose tip cap so the apex is watertight.
    let tip_r = hull_radius(TIP_Z - 0.15);
    let apex = m.vertices.len() as u32;
    m.vertices.push(PropVertex { pos: [0.0, 0.0, TIP_Z + 0.08], normal: [0.0, 0.0, 1.0], color: STEEL.0, pbr: STEEL.1 });
    let ring = m.vertices.len() as u32;
    for i in 0..=segs {
        let a = -PI + TAU * (i as f32 / segs as f32);
        let (sa, ca) = (a.sin(), a.cos());
        m.vertices.push(PropVertex {
            pos: [sa * tip_r, ca * tip_r, TIP_Z - 0.15],
            normal: [sa * 0.5, ca * 0.5, 0.866],
            color: STEEL.0,
            pbr: STEEL.1,
        });
    }
    for i in 0..segs as u32 {
        m.indices.extend_from_slice(&[apex, ring + i, ring + i + 1]);
    }
}

/// Recessed interior payload bay cavity, structural ribs, pod docking rails and bright bay work lamps.
fn bay_interior(m: &mut Mesh<PropVertex>) {
    let half_w = RADIUS * BAY_HALF_ANG.sin() * 0.94;
    let top_y = RADIUS * BAY_HALF_ANG.cos();
    let floor_y = -0.5;

    // Flat bay floor + left/right interior side walls + fore/aft pressure bulkheads.
    add_box(m, [0.0, floor_y - 0.2, 0.5 * (BAY_Z0 + BAY_Z1)], [half_w + 0.4, 0.2, 0.5 * (BAY_Z1 - BAY_Z0)], BAY_WALL);
    for s in [-1.0_f32, 1.0] {
        // Inner vertical side bulkhead.
        add_box(
            m,
            [s * (half_w + 0.18), 0.5 * (floor_y + top_y), 0.5 * (BAY_Z0 + BAY_Z1)],
            [0.22, 0.5 * (top_y - floor_y) + 0.25, 0.5 * (BAY_Z1 - BAY_Z0)],
            BAY_WALL,
        );
        // Longitudinal docking guide rail along the bay floor.
        add_box(m, [s * 1.45, floor_y + 0.22, 0.5 * (BAY_Z0 + BAY_Z1)], [0.16, 0.22, 0.5 * (BAY_Z1 - BAY_Z0) - 0.6], BAY_TRUSS);
        // Recessed warm-white bay work lamps along the upper coaming (4 per side).
        for k in 0..4 {
            let lz = BAY_Z0 + 1.6 + k as f32 * 3.1;
            add_box(m, [s * (half_w - 0.08), top_y - 0.35, lz], [0.10, 0.14, 0.55], BAY_LAMP);
        }
    }
    // Fore and aft bay bulkheads closing the cavity cleanly.
    for z in [BAY_Z0, BAY_Z1] {
        let r = hull_radius(z);
        add_box(m, [0.0, 0.5 * (floor_y + r * 0.92), z], [r * 0.86, 0.5 * (r * 0.92 - floor_y), 0.28], BAY_WALL);
    }
    // Transverse structural ring ribs across the bay floor and walls.
    for k in 0..5 {
        let rz = BAY_Z0 + 1.2 + k as f32 * 2.55;
        add_box(m, [0.0, floor_y + 0.10, rz], [half_w, 0.12, 0.14], BAY_TRUSS);
        for s in [-1.0_f32, 1.0] {
            add_box(m, [s * (half_w - 0.05), 0.5 * (floor_y + top_y), rz], [0.12, 0.5 * (top_y - floor_y), 0.14], BAY_TRUSS);
        }
    }
    // Pod mooring cradle ring near the bay center.
    add_box(m, [0.0, floor_y + 0.38, 0.5 * (BAY_Z0 + BAY_Z1)], [0.85, 0.28, 1.35], STEEL_DARK);
}

/// Clamshell payload bay doors swung wide open along both sides of the aperture.
fn bay_doors(m: &mut Mesh<PropVertex>) {
    let hinge_x = RADIUS * BAY_HALF_ANG.sin();
    let hinge_y = RADIUS * BAY_HALF_ANG.cos();
    let door_len = 0.5 * (BAY_Z1 - BAY_Z0) - 0.15;
    let zmid = 0.5 * (BAY_Z0 + BAY_Z1);
    let door_w = 2.6;
    let thick = 0.14;

    for s in [-1.0_f32, 1.0] {
        // Open outward cleanly so the bay interior is clear from every angle.
        let dir = [s * 0.50, 0.866];
        let nrm = [-s * 0.866, 0.50];
        let cx = s * hinge_x + dir[0] * (door_w * 0.5);
        let cy = hinge_y + dir[1] * (door_w * 0.5);
        add_oriented_box(
            m,
            [cx, cy, zmid],
            [dir[0], dir[1], 0.0],
            [nrm[0], nrm[1], 0.0],
            [0.0, 0.0, 1.0],
            [door_w * 0.5, thick, door_len],
            STEEL_FLAT,
        );
        // Interior stiffener ribs along the inside face of each open door.
        for k in 0..4 {
            let rz = BAY_Z0 + 1.5 + k as f32 * 3.1;
            add_oriented_box(
                m,
                [cx - nrm[0] * 0.16, cy - nrm[1] * 0.16, rz],
                [dir[0], dir[1], 0.0],
                [nrm[0], nrm[1], 0.0],
                [0.0, 0.0, 1.0],
                [door_w * 0.45, 0.09, 0.12],
                BAY_TRUSS,
            );
        }
    }
}

/// Forward panoramic viewport window row on the dorsal (+Y) side of the nosecone, with warm cabin glow.
fn viewports(m: &mut Mesh<PropVertex>) {
    let z0 = 14.4;
    let z1 = 16.8;
    let panes = 7i32;
    for p in -3..=3 {
        let a0 = (p as f32 - 0.38) * 0.175;
        let a1 = (p as f32 + 0.38) * 0.175;
        let r0 = hull_radius(z0) + 0.06;
        let r1 = hull_radius(z1) + 0.06;
        let nz = hull_nz(0.5 * (z0 + z1));
        let pt = |a: f32, r: f32, z: f32| -> PropVertex {
            let (sa, ca) = (a.sin(), a.cos());
            let len = (1.0 + nz * nz).sqrt();
            PropVertex {
                pos: [sa * r, ca * r, z],
                normal: [sa / len, ca / len, nz / len],
                color: WINDOW.0,
                pbr: WINDOW.1,
            }
        };
        let base = m.vertices.len() as u32;
        m.vertices.push(pt(a0, r0, z0));
        m.vertices.push(pt(a1, r0, z0));
        m.vertices.push(pt(a1, r1, z1));
        m.vertices.push(pt(a0, r1, z1));
        m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    // Smaller upper observation window strip above the main panoramic band.
    let _ = panes;
    for p in -1..=1 {
        let a0 = (p as f32 - 0.36) * 0.22;
        let a1 = (p as f32 + 0.36) * 0.22;
        let (zu0, zu1) = (17.5, 18.6);
        let (r0, r1) = (hull_radius(zu0) + 0.06, hull_radius(zu1) + 0.06);
        let nz = hull_nz(18.0);
        let pt = |a: f32, r: f32, z: f32| -> PropVertex {
            let (sa, ca) = (a.sin(), a.cos());
            let len = (1.0 + nz * nz).sqrt();
            PropVertex { pos: [sa * r, ca * r, z], normal: [sa / len, ca / len, nz / len], color: WINDOW.0, pbr: WINDOW.1 }
        };
        let base = m.vertices.len() as u32;
        m.vertices.push(pt(a0, r0, zu0));
        m.vertices.push(pt(a1, r0, zu0));
        m.vertices.push(pt(a1, r1, zu1));
        m.vertices.push(pt(a0, r1, zu1));
        m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// Two large swept aft aerodynamic flaps with aero-hinge fairings, stainless dorsal skin and black tiled belly.
fn aft_flaps(m: &mut Mesh<PropVertex>) {
    for s in [-1.0_f32, 1.0] {
        // Planform vertices (root at x = s*4.3, tip at x = s*9.4).
        let root_x = s * 4.25;
        let tip_x = s * 9.35;
        let y_mid = -0.35;
        add_flap(m, s, root_x, tip_x, y_mid, -25.6, -10.2, -25.2, -16.8, 0.42, 0.16);
        // Tapered aero-hinge fairing housing along the hull junction.
        add_box(m, [s * 4.45, y_mid, -17.9], [0.55, 0.58, 7.8], STEEL_DARK);
    }
}

/// Two smaller canted forward flaps on the ogive nosecone with hinge fairings.
fn forward_flaps(m: &mut Mesh<PropVertex>) {
    for s in [-1.0_f32, 1.0] {
        let root_x = s * 2.55;
        let tip_x = s * 6.35;
        let y_mid = 0.65;
        add_flap(m, s, root_x, tip_x, y_mid, 14.4, 22.8, 15.2, 20.6, 0.30, 0.12);
        add_box(m, [s * 3.15, y_mid, 18.2], [0.42, 0.44, 3.6], STEEL_DARK);
    }
}

/// Emit a beveled trapezoidal aerodynamic flap (bare steel top, black thermal-tile underside, dark steel edges).
#[allow(clippy::too_many_arguments)]
fn add_flap(
    m: &mut Mesh<PropVertex>,
    side: f32,
    rx: f32,
    tx: f32,
    ym: f32,
    r_aft: f32,
    r_fwd: f32,
    t_aft: f32,
    t_fwd: f32,
    r_thick: f32,
    t_thick: f32,
) {
    let top = [
        [rx, ym + r_thick, r_aft],
        [rx, ym + r_thick, r_fwd],
        [tx, ym + t_thick, t_fwd],
        [tx, ym + t_thick, t_aft],
    ];
    let bot = [
        [rx, ym - r_thick, r_aft],
        [rx, ym - r_thick, r_fwd],
        [tx, ym - t_thick, t_fwd],
        [tx, ym - t_thick, t_aft],
    ];
    // Dorsal bare steel face.
    if side > 0.0 {
        add_quad(m, top[0], top[1], top[2], top[3], [0.0, 1.0, 0.0], STEEL_FLAT);
        add_quad(m, bot[0], bot[3], bot[2], bot[1], [0.0, -1.0, 0.0], TILES);
    } else {
        add_quad(m, top[0], top[3], top[2], top[1], [0.0, 1.0, 0.0], STEEL_FLAT);
        add_quad(m, bot[0], bot[1], bot[2], bot[3], [0.0, -1.0, 0.0], TILES);
    }
    // Leading, tip, and trailing beveled edges.
    for (i, j) in [(1, 2), (2, 3), (3, 0)] {
        let p0 = bot[i];
        let p1 = bot[j];
        let p2 = top[j];
        let p3 = top[i];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p3[0] - p0[0], p3[1] - p0[1], p3[2] - p0[2]];
        let mut n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        if side < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-5);
        let n = [n[0] / len, n[1] / len, n[2] / len];
        add_quad(m, p0, p1, p2, p3, n, STEEL_DARK);
    }
}

/// Recessed aft engine skirt + 3 central sea-level nozzles + 3 outer high-expansion vacuum nozzles.
fn engine_bay(m: &mut Mesh<PropVertex>) {
    let segs = 32usize;
    let skirt_r = RADIUS - 0.12;
    let bulkhead_z = AFT_Z + 2.4;

    // Inner cylindrical wall of the aft skirt.
    for i in 0..segs {
        let a0 = TAU * (i as f32 / segs as f32);
        let a1 = TAU * ((i + 1) as f32 / segs as f32);
        let (s0, c0, s1, c1) = (a0.sin(), a0.cos(), a1.sin(), a1.cos());
        let nm = [-0.5 * (s0 + s1), -0.5 * (c0 + c1), 0.0];
        add_quad(
            m,
            [s0 * skirt_r, c0 * skirt_r, AFT_Z],
            [s0 * skirt_r, c0 * skirt_r, bulkhead_z],
            [s1 * skirt_r, c1 * skirt_r, bulkhead_z],
            [s1 * skirt_r, c1 * skirt_r, AFT_Z],
            nm,
            STEEL_DARK,
        );
    }
    // Aft thrust bulkhead disc.
    let center = m.vertices.len() as u32;
    m.vertices.push(PropVertex { pos: [0.0, 0.0, bulkhead_z], normal: [0.0, 0.0, -1.0], color: TILES.0, pbr: TILES.1 });
    let ring = m.vertices.len() as u32;
    for i in 0..=segs {
        let a = TAU * (i as f32 / segs as f32);
        m.vertices.push(PropVertex {
            pos: [a.sin() * skirt_r, a.cos() * skirt_r, bulkhead_z],
            normal: [0.0, 0.0, -1.0],
            color: TILES.0,
            pbr: TILES.1,
        });
    }
    for i in 0..segs as u32 {
        m.indices.extend_from_slice(&[center, ring + i + 1, ring + i]);
    }

    // 3 central sea-level nozzles (radius 0.65 m, 1.85 m long).
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.52;
        add_bell(m, [a.cos() * 1.05, a.sin() * 1.05, bulkhead_z], 0.24, 0.65, 1.85);
    }
    // 3 outer vacuum bells (radius 1.18 m, 2.55 m long).
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 - 0.52;
        add_bell(m, [a.cos() * 2.55, a.sin() * 2.55, bulkhead_z], 0.34, 1.18, 2.55);
    }
}

/// Parabolic rocket nozzle bell opening toward `-Z`.
fn add_bell(m: &mut Mesh<PropVertex>, throat: [f32; 3], r_throat: f32, r_exit: f32, len: f32) {
    let segs = 16usize;
    let rings = 5usize;
    for r in 0..rings {
        let t0 = r as f32 / rings as f32;
        let t1 = (r + 1) as f32 / rings as f32;
        // Parabolic bell contour: flares rapidly near throat, straightens toward exit.
        let rad = |t: f32| r_throat + (r_exit - r_throat) * t.sqrt();
        let (rad0, rad1) = (rad(t0), rad(t1));
        let (z0, z1) = (throat[2] - len * t0, throat[2] - len * t1);
        for i in 0..segs {
            let a0 = TAU * (i as f32 / segs as f32);
            let a1 = TAU * ((i + 1) as f32 / segs as f32);
            let (s0, c0, s1, c1) = (a0.sin(), a0.cos(), a1.sin(), a1.cos());
            let nx = 0.5 * (s0 + s1);
            let ny = 0.5 * (c0 + c1);
            // Outer metallic bell wall.
            add_quad(
                m,
                [throat[0] + s0 * rad0, throat[1] + c0 * rad0, z0],
                [throat[0] + s1 * rad0, throat[1] + c1 * rad0, z0],
                [throat[0] + s1 * rad1, throat[1] + c1 * rad1, z1],
                [throat[0] + s0 * rad1, throat[1] + c0 * rad1, z1],
                [nx, ny, -0.25],
                NOZZLE,
            );
            // Dark inner nozzle throat cavity.
            add_quad(
                m,
                [throat[0] + s0 * (rad0 - 0.05), throat[1] + c0 * (rad0 - 0.05), z0],
                [throat[0] + s0 * (rad1 - 0.05), throat[1] + c0 * (rad1 - 0.05), z1],
                [throat[0] + s1 * (rad1 - 0.05), throat[1] + c1 * (rad1 - 0.05), z1],
                [throat[0] + s1 * (rad0 - 0.05), throat[1] + c1 * (rad0 - 0.05), z0],
                [-nx, -ny, 0.2],
                NOZZLE_IN,
            );
        }
    }
}

/// Small crisp mooring & flap-tip marker beacons.
fn beacons(m: &mut Mesh<PropVertex>) {
    // Nose dorsal & aft marker lights.
    add_box(m, [0.0, hull_radius(23.5) + 0.14, 23.5], [0.16, 0.14, 0.24], BEACON_W);
    add_box(m, [0.0, RADIUS + 0.14, AFT_Z + 1.4], [0.18, 0.14, 0.26], BEACON_W);
    // Flap-tip navigation lights (port red, starboard green).
    add_box(m, [-9.35, -0.35, -24.8], [0.14, 0.14, 0.28], ([1.0, 0.18, 0.12], [0.0, 0.2, 5.5, 0.0]));
    add_box(m, [9.35, -0.35, -24.8], [0.14, 0.14, 0.28], ([0.18, 1.0, 0.32], [0.0, 0.2, 5.5, 0.0]));
}

fn add_quad(m: &mut Mesh<PropVertex>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], n: [f32; 3], mat: ([f32; 3], [f32; 4])) {
    let base = m.vertices.len() as u32;
    for p in [a, b, c, d] {
        m.vertices.push(PropVertex { pos: p, normal: n, color: mat.0, pbr: mat.1 });
    }
    m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn add_box(m: &mut Mesh<PropVertex>, c: [f32; 3], h: [f32; 3], mat: ([f32; 3], [f32; 4])) {
    add_oriented_box(m, c, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], h, mat);
}

fn add_oriented_box(
    m: &mut Mesh<PropVertex>,
    c: [f32; 3],
    ax: [f32; 3],
    ay: [f32; 3],
    az: [f32; 3],
    h: [f32; 3],
    mat: ([f32; 3], [f32; 4]),
) {
    let pt = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        [
            c[0] + ax[0] * (sx * h[0]) + ay[0] * (sy * h[1]) + az[0] * (sz * h[2]),
            c[1] + ax[1] * (sx * h[0]) + ay[1] * (sy * h[1]) + az[1] * (sz * h[2]),
            c[2] + ax[2] * (sx * h[0]) + ay[2] * (sy * h[1]) + az[2] * (sz * h[2]),
        ]
    };
    let neg = |v: [f32; 3]| [-v[0], -v[1], -v[2]];
    add_quad(m, pt(1., -1., -1.), pt(1., 1., -1.), pt(1., 1., 1.), pt(1., -1., 1.), ax, mat);
    add_quad(m, pt(-1., -1., 1.), pt(-1., 1., 1.), pt(-1., 1., -1.), pt(-1., -1., -1.), neg(ax), mat);
    add_quad(m, pt(-1., 1., -1.), pt(-1., 1., 1.), pt(1., 1., 1.), pt(1., 1., -1.), ay, mat);
    add_quad(m, pt(-1., -1., 1.), pt(-1., -1., -1.), pt(1., -1., -1.), pt(1., -1., 1.), neg(ay), mat);
    add_quad(m, pt(-1., -1., 1.), pt(1., -1., 1.), pt(1., 1., 1.), pt(-1., 1., 1.), az, mat);
    add_quad(m, pt(1., -1., -1.), pt(-1., -1., -1.), pt(-1., 1., -1.), pt(1., 1., -1.), neg(az), mat);
}
