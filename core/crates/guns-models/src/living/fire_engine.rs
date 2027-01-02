//! Lime-yellow three-axle Alaskan fire engine, roof deck cannon, turning red/blue lamps,
//! handheld hose nozzle, and the two-bay fire station with its hose-drying tower and bell.
//!
//! Coordinates follow `shape.rs`: metres, x right, y up, z forward, origin on the ground under
//! the vehicle centre of weight (front axle z = +2.45, tandem rear axles z = -1.35 and -2.70).

use super::shape::{Ink, Solid, Stuff, ink, own};

const PAINT: Ink = own(1.0, Stuff::Clearcoat);
const DARK_PAINT: Ink = own(0.62, Stuff::Paint);
const CHROME: Ink = ink([0.76, 0.79, 0.82], Stuff::Brushed);
const ALUMINIUM: Ink = ink([0.52, 0.55, 0.58], Stuff::Brushed);
const SHUTTER: Ink = ink([0.42, 0.45, 0.48], Stuff::Brushed);
const BRASS: Ink = ink([0.62, 0.44, 0.08], Stuff::Brushed);
const IRON: Ink = ink([0.055, 0.056, 0.060], Stuff::Dull);
const RUBBER: Ink = ink([0.018, 0.018, 0.020], Stuff::Dull);
const PLASTIC: Ink = ink([0.042, 0.044, 0.048], Stuff::Dull);
const FASCIA: Ink = ink([0.048, 0.054, 0.064], Stuff::Fascia);
const SEAT: Ink = ink([0.036, 0.034, 0.038], Stuff::Dull);
const GLASS: Ink = ink([0.018, 0.024, 0.030], Stuff::Glass);
const LAMP: Ink = ink([0.92, 0.90, 0.82], Stuff::Lamp);
const HEAD_LENS: Ink = ink([0.90, 0.90, 0.86], Stuff::HeadLens);
const AMBER: Ink = ink([0.85, 0.34, 0.02], Stuff::AmberLens);
const TAIL: Ink = ink([0.42, 0.015, 0.012], Stuff::TailLamp);
const RED_STRIP: Ink = ink([0.68, 0.025, 0.018], Stuff::Paint);
const WHITE_STRIP: Ink = ink([0.86, 0.88, 0.86], Stuff::Paint);
const HOSE_RED: Ink = ink([0.58, 0.04, 0.025], Stuff::Dull);
const HOSE_YELLOW: Ink = ink([0.78, 0.58, 0.03], Stuff::Dull);

// Rounded rectangular lofted shell between z0..z1, y0..y1, -w..w with smooth 16-point corners
// and subtle vertical barrel crown (`bulge`) so upper panels mirror sky and lower panels mirror snow.
fn rounded_shell(
    s: &mut Solid,
    [w, y0, y1, z0, z1]: [f32; 5],
    r: f32,
    crown: f32,
    bulge: f32,
    near: bool,
    material: &Ink,
) {
    let corners = if near { 4u32 } else { 3u32 };
    let n_ring = corners * 4;
    let ring_xz = |i: u32| -> [f32; 2] {
        let idx = i % n_ring;
        let q = idx / corners;
        let t = (idx % corners) as f32 / (corners - 1) as f32;
        let a = t * core::f32::consts::FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        match q {
            0 => [w - r + r * sa, z1 - r + r * ca],
            1 => [w - r + r * ca, z0 + r - r * sa],
            2 => [-(w - r) - r * sa, z0 + r - r * ca],
            _ => [-(w - r) - r * ca, z1 - r + r * sa],
        }
    };
    let zc = 0.5 * (z0 + z1);
    let yc = 0.5 * (y0 + y1);
    let centre = [0.0, yc, zc];
    let prof_near: [(f32, f32, f32); 7] = [
        (y0, 0.945, 0.0),
        (y0 + r * 0.42, 1.0, 0.0),
        (y0 + 0.30 * (y1 - y0), 1.0, bulge * 0.80),
        (y0 + 0.55 * (y1 - y0), 1.0, bulge),
        (y1 - r * 0.72, 1.0, bulge * 0.32),
        (y1 - r * 0.16, 0.968, 0.0),
        (y1 + crown, 0.905, 0.0),
    ];
    let prof_far: [(f32, f32, f32); 5] = [
        (y0, 0.945, 0.0),
        (y0 + r * 0.45, 1.0, 0.0),
        (y0 + 0.52 * (y1 - y0), 1.0, bulge),
        (y1 - r * 0.18, 0.968, 0.0),
        (y1 + crown, 0.905, 0.0),
    ];
    let profiles: &[(f32, f32, f32)] = if near { &prof_near } else { &prof_far };
    let ny = (profiles.len() - 1) as u32;
    let at = |i: u32, j: u32| {
        let [x, z] = ring_xz(i);
        let (y, k, bx) = profiles[j as usize];
        let arch = if j == ny { crown * (1.0 - (x / w).powi(2)) * 0.4 } else { 0.0 };
        let nx = (x / w).clamp(-1.0, 1.0);
        let nz = ((z - zc) / (0.5 * (z1 - z0)).max(0.01)).clamp(-1.0, 1.0);
        [x * k + bx * nx, y + arch, zc + (z - zc) * k + bx * 0.32 * nz]
    };
    s.skin([n_ring, ny], at, centre, material);
    let top: Vec<[f32; 3]> = (0..n_ring).map(|i| at(i, ny)).collect();
    let bot: Vec<[f32; 3]> = (0..n_ring).map(|i| at(i, 0)).collect();
    s.face(&top, centre, material);
    s.face(&bot, centre, material);
}

/// Exact outer side X of `rounded_shell` at height `y`, so stripes, lettering, seams, and
/// shutter rails hug the curved surface cleanly without clipping or z-fighting.
fn shell_side_x(w: f32, y0: f32, y1: f32, r: f32, bulge: f32, y: f32) -> f32 {
    let pts: [(f32, f32); 7] = [
        (y0, w * 0.945),
        (y0 + r * 0.42, w),
        (y0 + 0.30 * (y1 - y0), w + bulge * 0.80),
        (y0 + 0.55 * (y1 - y0), w + bulge),
        (y1 - r * 0.72, w + bulge * 0.32),
        (y1 - r * 0.16, w * 0.968),
        (y1, w * 0.905),
    ];
    for p in pts.windows(2) {
        if y <= p[1].0 {
            let t = ((y - p[0].0) / (p[1].0 - p[0].0).max(1e-4)).clamp(0.0, 1.0);
            return p[0].1 + (p[1].1 - p[0].1) * t;
        }
    }
    w
}

/// Strokes of the few letters painted on the engine, in a cell 4 wide and 6 high: `[x0, y0, x1, y1]`.
fn strokes(c: char) -> &'static [[f32; 4]] {
    match c {
        'F' => &[[0.0, 0.0, 0.0, 6.0], [0.0, 6.0, 3.6, 6.0], [0.0, 3.2, 2.8, 3.2]],
        'I' => &[[1.8, 0.0, 1.8, 6.0], [0.6, 0.0, 3.0, 0.0], [0.6, 6.0, 3.0, 6.0]],
        'R' => &[
            [0.0, 0.0, 0.0, 6.0],
            [0.0, 6.0, 3.2, 6.0],
            [3.2, 6.0, 3.5, 5.2],
            [3.5, 5.2, 3.5, 4.0],
            [3.5, 4.0, 3.2, 3.2],
            [0.0, 3.2, 3.2, 3.2],
            [1.6, 3.2, 3.6, 0.0],
        ],
        'E' => &[[0.0, 0.0, 0.0, 6.0], [0.0, 6.0, 3.6, 6.0], [0.0, 3.1, 3.0, 3.1], [0.0, 0.0, 3.6, 0.0]],
        '7' => &[[0.0, 6.0, 3.6, 6.0], [3.6, 6.0, 1.2, 0.0]],
        _ => &[],
    }
}

/// Paints `text` on a curved side of the engine (`x_at(v)` gives the outward X at height `v`),
/// reading left-to-right for whoever stands beside that side.
#[allow(clippy::too_many_arguments)]
fn letter_on(
    s: &mut Solid,
    text: &str,
    hand: f32,
    x_at: impl Fn(f32) -> f32,
    y: f32,
    z: f32,
    tall: f32,
    ink: &Ink,
) {
    let unit = tall / 6.0;
    let width = unit * 0.96;
    let long = unit * (5.2 * text.chars().count() as f32 - 1.6);
    let z = z - hand * long * 0.5;
    let mut at = 0.0f32;
    for c in text.chars() {
        for &[x0, y0, x1, y1] in strokes(c) {
            let (a, b) = ([at + x0 * unit, y + y0 * unit], [at + x1 * unit, y + y1 * unit]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt().max(1e-4);
            let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
            let (ex, ey) = (dx / len * width * 0.45, dy / len * width * 0.45);
            let p = |u: f32, v: f32| [hand * x_at(v), v, z + hand * u];
            s.face(
                &[
                    p(a[0] - ex + nx, a[1] - ey + ny),
                    p(b[0] + ex + nx, b[1] + ey + ny),
                    p(b[0] + ex - nx, b[1] + ey - ny),
                    p(a[0] - ex - nx, a[1] - ey - ny),
                ],
                [0.0, y + 0.5 * tall, z],
                ink,
            );
        }
        at += unit * 5.2;
    }
}

/// Paints `text` on the rear face (`z`), reading left-to-right when standing behind the engine (`-X` to `+X`).
fn letter_back(s: &mut Solid, text: &str, x: f32, y: f32, z: f32, tall: f32, ink: &Ink) {
    let unit = tall / 6.0;
    let width = unit * 0.96;
    let long = unit * (5.2 * text.chars().count() as f32 - 1.6);
    let x0_start = x - long * 0.5;
    let mut at = 0.0f32;
    for c in text.chars() {
        for &[u0, v0, u1, v1] in strokes(c) {
            let (a, b) = ([at + u0 * unit, y + v0 * unit], [at + u1 * unit, y + v1 * unit]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt().max(1e-4);
            let (nx, ny) = (-dy / len * width * 0.5, dx / len * width * 0.5);
            let (ex, ey) = (dx / len * width * 0.45, dy / len * width * 0.45);
            let p = |u: f32, v: f32| [x0_start + u, v, z];
            s.face(
                &[
                    p(a[0] - ex + nx, a[1] - ey + ny),
                    p(b[0] + ex + nx, b[1] + ey + ny),
                    p(b[0] + ex - nx, b[1] + ey - ny),
                    p(a[0] - ex - nx, a[1] - ey - ny),
                ],
                [x, y + 0.5 * tall, z + 0.6],
                ink,
            );
        }
        at += unit * 5.2;
    }
}

/// Smooth lofted pill/stadium shell (for rounded mirrors, headlamp pods, and bezels) —
/// smooth specular wrap on all edges with no stepped box corners.
fn smooth_pod(s: &mut Solid, centre: [f32; 3], half: [f32; 3], near: bool, ink: &Ink) {
    let [cx, cy, cz] = centre;
    let [hx, hy, hz] = half;
    let nu = if near { 10u32 } else { 6u32 };
    let nv = if near { 5u32 } else { 3u32 };
    let sgn_pow = |v: f32, p: f32| v.signum() * v.abs().powf(p);
    let at = |i: u32, j: u32| {
        let a = (i % nu) as f32 / nu as f32 * core::f32::consts::TAU;
        let phi = (j as f32 / nv as f32 - 0.5) * core::f32::consts::PI;
        let (sp, cp) = phi.sin_cos();
        let (sa, ca) = a.sin_cos();
        let rx = sgn_pow(cp, 0.55) * sgn_pow(ca, 0.55);
        let ry = sgn_pow(sp, 0.55);
        let rz = sgn_pow(cp, 0.55) * sgn_pow(sa, 0.55);
        [cx + hx * rx, cy + hy * ry, cz + hz * rz]
    };
    s.skin([nu, nv], at, centre, ink);
}

/// Smooth wrap-around chrome front bumper with rounded nose, side return corners, and clean top/bottom radii.
fn wrap_bumper(s: &mut Solid, near: bool, ink: &Ink) {
    let nu = if near { 18u32 } else { 8u32 };
    let nv = if near { 6u32 } else { 3u32 };
    let prof_near: [(f32, f32); 7] = [
        (0.565, -0.22),
        (0.575, -0.025),
        (0.625, 0.020),
        (0.750, 0.036),
        (0.875, 0.020),
        (0.925, -0.025),
        (0.935, -0.22),
    ];
    let prof_far: [(f32, f32); 4] = [
        (0.565, -0.20),
        (0.625, 0.025),
        (0.875, 0.025),
        (0.935, -0.20),
    ];
    let prof: &[(f32, f32)] = if near { &prof_near } else { &prof_far };
    let centre = [0.0, 0.75, 3.20];
    let at = |i: u32, j: u32| {
        let u = i as f32 / nu as f32 * 2.0 - 1.0; // -1..1 left to right
        let au = u.abs();
        let (x, z_base, nx, nz) = if au <= 0.80 {
            let t = u / 0.80;
            let z_curve = 3.74 - 0.035 * t * t;
            (1.14 * t, z_curve, 0.06 * t, 1.0)
        } else {
            // Smooth 90-degree wrap around each front corner
            let k = (au - 0.80) / 0.20;
            let ang = k * core::f32::consts::FRAC_PI_2;
            let (sa, ca) = ang.sin_cos();
            let sgn = u.signum();
            let r = 0.165;
            (sgn * (1.14 + r * sa), 3.705 - r * (1.0 - ca) - 0.12 * k * k, sgn * sa, ca)
        };
        let (y, dz) = prof[j as usize];
        let len = (nx * nx + nz * nz).sqrt().max(1e-4);
        [x + (nx / len) * dz, y, z_base + (nz / len) * dz]
    };
    s.skin([nu, nv], at, centre, ink);
    // Cap left & right rear bumper ends cleanly
    for i in [0u32, nu] {
        let end: Vec<[f32; 3]> = (0..=nv).map(|j| at(i, j)).collect();
        s.face(&end, centre, ink);
    }
}

/// Smooth rounded-corner chrome grille surround (continuous torus-like rectangular ring) + bevelled louvres.
fn rounded_grille(trim: &mut Solid, gear: &mut Solid, near: bool) {
    // Dark recessed radiator cavity
    gear.block([-0.64, 1.06, 3.47], [0.64, 1.79, 3.53], &RUBBER);
    // Subtle dark vertical radiator support struts behind the chrome bars
    for x in [-0.30f32, 0.0, 0.30] {
        gear.block([x - 0.014, 1.08, 3.52], [x + 0.014, 1.77, 3.545], &IRON);
    }
    // Continuous rounded-corner rectangular chrome surround
    let corners = if near { 4u32 } else { 2u32 };
    let n_loop = corners * 4;
    let nv = if near { 6u32 } else { 3u32 };
    let (hw, y0, y1, rc) = (0.675f32, 1.045f32, 1.805f32, 0.095f32);
    let ring_pt = |i: u32| -> ([f32; 2], [f32; 2]) {
        let idx = i % n_loop;
        let q = idx / corners;
        let t = (idx % corners) as f32 / (corners - 1).max(1) as f32;
        let a = t * core::f32::consts::FRAC_PI_2;
        let (sa, ca) = a.sin_cos();
        match q {
            0 => ([hw - rc + rc * sa, y1 - rc + rc * ca], [sa, ca]),
            1 => ([hw - rc + rc * ca, y0 + rc - rc * sa], [ca, -sa]),
            2 => ([-(hw - rc) - rc * sa, y0 + rc - rc * ca], [-sa, -ca]),
            _ => ([-(hw - rc) - rc * ca, y1 - rc + rc * sa], [-ca, sa]),
        }
    };
    let z_face = 3.545f32;
    let tube_r = 0.028f32;
    let centre = [0.0, 0.5 * (y0 + y1), 3.35];
    let at = |i: u32, j: u32| {
        let ([px, py], [ox, oy]) = ring_pt(i);
        // Smooth rounded D-section wrapping from inner back to proud front to outer back
        let phi = (j as f32 / nv as f32 - 0.5) * core::f32::consts::PI * 1.15;
        let (sp, cp) = phi.sin_cos();
        let rad = tube_r * sp;
        let fwd = tube_r * 1.15 * cp - 0.008;
        [px + ox * rad, py + oy * rad, z_face + fwd]
    };
    trim.skin([n_loop, nv], at, centre, &CHROME);

    // 7 smooth rounded horizontal chrome louvre bars catching sky above and shadow beneath
    let bars = if near { 7 } else { 4 };
    for k in 0..bars {
        let t = (k as f32 + 0.5) / bars as f32;
        let y = 1.10 + t * 0.65;
        let half_w = if k == 0 || k == bars - 1 { 0.58 } else { 0.625 };
        if near {
            let ny = 4u32;
            trim.skin(
                [2, ny],
                |i, j| {
                    let x = (i as f32 - 1.0) * half_w;
                    let ang = (j as f32 / ny as f32 - 0.5) * core::f32::consts::PI;
                    let (sa, ca) = ang.sin_cos();
                    [x, y + 0.015 * sa, 3.542 + 0.026 * ca]
                },
                [0.0, y, 3.45],
                &CHROME,
            );
        } else {
            trim.face(
                &[[-half_w, y - 0.012, 3.562], [half_w, y - 0.012, 3.562], [half_w, y + 0.012, 3.562], [-half_w, y + 0.012, 3.562]],
                [0.0, y, 3.0],
                &CHROME,
            );
        }
    }
}

/// Smooth curved rubber + chrome wheel arch flare following the tyre curve cleanly below the belt stripe.
#[allow(clippy::too_many_arguments)]
fn curved_arch(gear: &mut Solid, trim: &mut Solid, h: f32, z0: f32, z1: f32, y_base: f32, y_top: f32, r_end: f32, x_wall: f32, near: bool) {
    let segs = if near { 10u32 } else { 4u32 };
    let zc = 0.5 * (z0 + z1);
    let half_z = 0.5 * (z1 - z0);
    let flat = (half_z - r_end).max(0.0);
    let arch_pt = |i: u32| -> (f32, f32, f32, f32) {
        let t = i as f32 / segs as f32;
        // Trace rear-to-front: quarter circle up -> straight flat top (for tandem) -> quarter circle down
        if flat < 0.02 {
            let ang = t * core::f32::consts::PI;
            let (sa, ca) = ang.sin_cos();
            let z = zc - half_z * ca;
            let y = y_base + (y_top - y_base) * sa;
            (z, y, -ca, sa)
        } else {
            let arc = core::f32::consts::FRAC_PI_2 * r_end;
            let total = 2.0 * arc + 2.0 * flat;
            let s = t * total;
            if s < arc {
                let a = s / r_end;
                let (sa, ca) = a.sin_cos();
                (z0 + r_end * (1.0 - ca), y_base + (y_top - y_base) * sa, -ca, sa)
            } else if s <= arc + 2.0 * flat {
                let u = (s - arc) / (2.0 * flat);
                (z0 + r_end + u * 2.0 * flat, y_top, 0.0, 1.0)
            } else {
                let a = (s - arc - 2.0 * flat) / r_end;
                let (sa, ca) = a.sin_cos();
                (z1 - r_end + r_end * sa, y_base + (y_top - y_base) * ca, sa, ca)
            }
        }
    };
    let lip_w = 0.068f32;
    let out_x = x_wall + 0.042;
    let in_x = x_wall - 0.14;
    let centre = [0.0, y_base, zc];
    // Rubber flare arch (3-station rounded cross-section)
    let prof: [(f32, f32); 4] = [
        (in_x, 0.0),
        (out_x - 0.015, 0.0),
        (out_x, lip_w * 0.55),
        (x_wall - 0.01, lip_w),
    ];
    gear.skin(
        [segs, 3],
        |i, j| {
            let (z, y, nz, ny) = arch_pt(i);
            let (px, dr) = prof[j as usize];
            [h * px, y + ny * dr, z + nz * dr]
        },
        centre,
        &RUBBER,
    );
    // Crisp brushed chrome outer arch trim accent
    if near {
        trim.skin(
            [segs, 1],
            |i, j| {
                let (z, y, nz, ny) = arch_pt(i);
                let dr = if j == 0 { lip_w * 0.28 } else { lip_w * 0.68 };
                [h * (out_x + 0.005), y + ny * dr, z + nz * dr]
            },
            centre,
            &CHROME,
        );
    }
}

/// Circular 12-sided brushed-chrome reel flange disc facing along X or Z.
#[allow(clippy::too_many_arguments)]
fn reel_disc_z(s: &mut Solid, cx: f32, cy: f32, z: f32, radius: f32, thick: f32, sides: u32, ink: &Ink) {
    let mut front = Vec::with_capacity(sides as usize);
    let mut back = Vec::with_capacity(sides as usize);
    for k in 0..sides {
        let a = k as f32 / sides as f32 * core::f32::consts::TAU;
        let (sa, ca) = a.sin_cos();
        front.push([cx + radius * ca, cy + radius * sa, z + thick * 0.5]);
        back.push([cx + radius * ca, cy + radius * sa, z - thick * 0.5]);
    }
    s.face(&front, [cx, cy, z - 0.5], ink);
    s.face(&back, [cx, cy, z + 0.5], ink);
}

#[allow(clippy::too_many_arguments)]
fn reel_disc_x(s: &mut Solid, x: f32, cy: f32, cz: f32, radius: f32, thick: f32, sides: u32, ink: &Ink) {
    let mut pos = Vec::with_capacity(sides as usize);
    let mut neg = Vec::with_capacity(sides as usize);
    for k in 0..sides {
        let a = k as f32 / sides as f32 * core::f32::consts::TAU;
        let (sa, ca) = a.sin_cos();
        pos.push([x + thick * 0.5, cy + radius * sa, cz + radius * ca]);
        neg.push([x - thick * 0.5, cy + radius * sa, cz + radius * ca]);
    }
    s.face(&pos, [x - 0.5, cy, cz], ink);
    s.face(&neg, [x + 0.5, cy, cz], ink);
}

fn road_pane(s: &mut Solid, grid: [u32; 2], kind: f32, at: impl Fn(u32, u32) -> [f32; 3], inside: [f32; 3]) {
    let first = s.corners.len();
    s.skin(grid, at, inside, &GLASS);
    let [nx, ny] = grid;
    for (i, c) in s.corners[first..].iter_mut().enumerate() {
        let i = i as u32;
        c.pivot = [(i % (nx + 1)) as f32 / nx as f32, (i / (nx + 1)) as f32 / ny as f32, kind];
    }
}

/// Glazing for the panoramic front windscreen and gently bowed crew-cab side windows.
/// Curved normals catch sky reflections above and snow/horizon reflections below.
pub fn glass() -> Solid {
    let mut s = Solid::default();
    // Curved panoramic front windscreen (12 deg rake, smooth horizontal wrap + gentle vertical bow)
    road_pane(&mut s, [12, 4], 8.0, |i, j| {
        let u = i as f32 / 6.0 - 1.0;
        let t = j as f32 / 4.0;
        let bow = 0.018 * 4.0 * t * (1.0 - t);
        [1.15 * u, 1.94 + t * 0.89, 3.505 - 0.145 * t - 0.055 * u * u + bow]
    }, [0.0, 2.25, 2.2]);
    // Gently bowed front & rear crew door windows on both sides
    for h in [-1.0f32, 1.0] {
        // Front door window
        road_pane(&mut s, [4, 3], 6.0, |i, j| {
            let u = i as f32 / 4.0;
            let t = j as f32 / 3.0;
            let bow = 0.020 * 4.0 * t * (1.0 - t) + 0.006 * 4.0 * u * (1.0 - u);
            let z0 = 2.38;
            let z1 = 3.36 - 0.14 * t;
            [h * (1.224 + bow), 1.95 + t * 0.85, z0 + u * (z1 - z0)]
        }, [0.0, 2.25, 2.6]);
        // Crew rear door window
        road_pane(&mut s, [4, 3], 6.0, |i, j| {
            let u = i as f32 / 4.0;
            let t = j as f32 / 3.0;
            let bow = 0.020 * 4.0 * t * (1.0 - t) + 0.005 * 4.0 * u * (1.0 - u);
            [h * (1.224 + bow), 1.97 + t * 0.81, 1.45 + u * 0.77]
        }, [0.0, 2.25, 1.8]);
    }
    s
}

/// Returns `[body, trim, gear]` where `body` is painted lime-yellow, `trim` holds chrome/shutters/ladder/stripes,
/// and `gear` holds chassis, arches, hose reels, and the full sit-in cab interior.
pub fn engine(near: bool) -> [Solid; 3] {
    let mut body = Solid::default();
    let mut trim = Solid::default();
    let mut gear = Solid::default();

    const CAB_W: f32 = 1.24;
    const CAB_BULGE: f32 = 0.028;
    const BODY_BULGE: f32 = 0.032;
    let cab_x = |y: f32| shell_side_x(CAB_W, 1.08, 1.94, 0.12, CAB_BULGE, y);
    let body_x = |y: f32| shell_side_x(CAB_W, 1.22, 2.86, 0.11, BODY_BULGE, y);

    // ---- 1. Rolled-edge crew cab (z = 1.28..3.52) with crowned panels mirroring sky & snow ----
    rounded_shell(&mut body, [CAB_W, 1.08, 1.94, 1.28, 3.52], 0.12, 0.0, CAB_BULGE, near, &PAINT);
    rounded_shell(&mut body, [1.22, 2.82, 3.00, 1.26, 3.36], 0.12, 0.05, 0.010, near, &PAINT);
    // Rear cab bulkhead (painted outside; charcoal-lined inside cab below)
    body.block([-1.23, 1.92, 1.28], [1.23, 2.84, 1.40], &PAINT);
    // Dark charcoal cab interior lining (ceiling headliner, inner bulkhead, inner door cards) so
    // the dark cabin makes the mirroring exterior glazing pop and reads cleanly from the driver's seat.
    gear.block([-1.16, 2.77, 1.41], [1.16, 2.835, 3.35], &SEAT);
    gear.block([-1.18, 1.24, 1.39], [1.18, 2.80, 1.43], &SEAT);
    for h in [-1.0f32, 1.0] {
        // Dark inner door panels below window sill
        gear.block([h * 1.17 - 0.03, 1.24, 1.43], [h * 1.17 + 0.03, 1.94, 3.36], &PLASTIC);
        // Slanted A-pillar (painted outer shell + dark inner cabin trim)
        body.limb([h * 1.19, 1.92, 3.46], [h * 1.16, 2.85, 3.31], [0.056, 0.052], &PAINT);
        gear.limb([h * 1.14, 1.94, 3.41], [h * 1.11, 2.80, 3.27], [0.034, 0.032], &PLASTIC);
        // B-pillar between front and crew doors (painted outside, dark inside)
        body.block([h * 1.205 - 0.030, 1.92, 2.23], [h * 1.205 + 0.030, 2.84, 2.37], &PAINT);
        gear.block([h * 1.165 - 0.020, 1.94, 2.24], [h * 1.165 + 0.020, 2.80, 2.36], &PLASTIC);
        // Side roof rail + rubber window perimeter gaskets
        body.block([h * 1.17 - 0.04, 2.78, 1.38], [h * 1.17 + 0.04, 2.88, 3.34], &PAINT);
        gear.block([h * 1.215 - 0.014, 1.925, 1.43], [h * 1.215 + 0.014, 1.965, 3.39], &RUBBER);
        gear.block([h * 1.210 - 0.014, 2.775, 1.43], [h * 1.210 + 0.014, 2.815, 3.28], &RUBBER);

        // Crisp dark door & panel gaps hugging the curved cab side
        for z_gap in [1.41f32, 2.30, 3.37] {
            let y_lo = if z_gap > 3.0 { 1.24 } else { 1.14 };
            let segs = 4u32;
            for k in 0..segs {
                let ya = y_lo + (1.92 - y_lo) * (k as f32 / segs as f32);
                let yb = y_lo + (1.92 - y_lo) * ((k + 1) as f32 / segs as f32);
                let xa = cab_x(ya) + 0.004;
                let xb = cab_x(yb) + 0.004;
                gear.face(
                    &[[h * xa, ya, z_gap - 0.009], [h * xa, ya, z_gap + 0.009], [h * xb, yb, z_gap + 0.009], [h * xb, yb, z_gap - 0.009]],
                    [0.0, 0.5 * (ya + yb), z_gap],
                    &RUBBER,
                );
            }
        }
        // Horizontal lower door sill panel gap & cab-to-pumphouse parting gap
        let x_sill = cab_x(1.17) + 0.004;
        gear.face(
            &[[h * x_sill, 1.155, 1.41], [h * x_sill, 1.155, 2.30], [h * x_sill, 1.175, 2.30], [h * x_sill, 1.175, 1.41]],
            [0.0, 1.165, 1.85],
            &RUBBER,
        );
        gear.block([h * 1.225 - 0.014, 1.10, 1.225], [h * 1.225 + 0.014, 2.86, 1.275], &RUBBER);

        // Recessed cab entry step well cleanly behind front wheel arch (under crew door) & chrome treads
        gear.block([h * 1.11 - 0.11, 0.56, 1.36], [h * 1.11 + 0.11, 1.08, 1.84], &IRON);
        for y in [0.59f32, 0.85] {
            trim.block([h * 1.16 - 0.08, y, 1.40], [h * 1.16 + 0.08, y + 0.035, 1.80], &CHROME);
        }

        // Chrome door handles (cleanly above lettering at y = 1.77..1.83) & vertical crew grab rails
        let x_hdl = cab_x(1.80) + 0.014;
        for z in [2.44f32, 1.55] {
            trim.block([h * (x_hdl - 0.008) - 0.010, 1.775, z - 0.085], [h * (x_hdl - 0.008) + 0.010, 1.830, z + 0.085], &CHROME);
        }
        let x_rail = cab_x(1.75) + 0.020;
        for z in [2.25f32, 1.38] {
            trim.limb([h * x_rail, 1.40, z], [h * x_rail, 2.16, z], [0.014; 2], &CHROME);
        }

        // Aerodynamic rounded wing mirrors on twin tubular chrome C-bracket arms
        trim.limb([h * 1.19, 2.58, 3.26], [h * 1.45, 2.58, 3.25], [0.015; 2], &CHROME);
        trim.limb([h * 1.21, 1.98, 3.28], [h * 1.45, 1.98, 3.25], [0.015; 2], &CHROME);
        trim.limb([h * 1.45, 1.98, 3.25], [h * 1.45, 2.58, 3.25], [0.014; 2], &CHROME);
        // Smooth rounded main mirror head + inset silvered mirror glass
        smooth_pod(&mut trim, [h * 1.46, 2.34, 3.245], [0.095, 0.245, 0.044], near, &PLASTIC);
        trim.face(
            &[
                [h * 1.46 - 0.072, 2.13, 3.198],
                [h * 1.46 + 0.072, 2.13, 3.198],
                [h * 1.46 + 0.072, 2.55, 3.198],
                [h * 1.46 - 0.072, 2.55, 3.198],
            ],
            [h * 1.46, 2.34, 3.60],
            &ink([1.0; 3], Stuff::Silvered),
        );
        // Smooth rounded lower convex spotter mirror
        smooth_pod(&mut trim, [h * 1.46, 1.99, 3.245], [0.076, 0.068, 0.038], near, &RUBBER);
        trim.face(
            &[
                [h * 1.46 - 0.056, 1.94, 3.204],
                [h * 1.46 + 0.056, 1.94, 3.204],
                [h * 1.46 + 0.056, 2.04, 3.204],
                [h * 1.46 - 0.056, 2.04, 3.204],
            ],
            [h * 1.46, 1.99, 3.60],
            &ink([1.0; 3], Stuff::Silvered),
        );

        // Sleek low-profile windscreen wiper arm & thin rubber blade parked at base of glass
        gear.limb([h * 0.56, 1.945, 3.512], [h * 0.14, 1.985, 3.516], [0.008; 2], &RUBBER);
        gear.limb([h * 0.10, 1.985, 3.518], [h * 0.68, 1.982, 3.510], [0.009; 2], &RUBBER);
    }

    // ---- 2. Front fascia: smooth wrap bumper, rounded chrome grille, bevelled quad lamps ----
    wrap_bumper(&mut trim, near, &CHROME);
    // Curved full-width black rubber impact rub-strip along the bumper nose
    if near {
        gear.skin(
            [12, 2],
            |i, j| {
                let t = i as f32 / 6.0 - 1.0;
                let y = 0.705 + j as f32 * 0.045;
                let z = 3.782 - 0.036 * t * t;
                [1.10 * t, y, z]
            },
            [0.0, 0.75, 3.40],
            &RUBBER,
        );
    } else {
        gear.block([-1.08, 0.70, 3.74], [1.08, 0.79, 3.78], &RUBBER);
    }
    for h in [-1.0f32, 1.0] {
        // Heavy front tow shackles
        gear.limb([h * 0.56, 0.63, 3.74], [h * 0.56, 0.63, 3.85], [0.028; 2], &IRON);
        // Smooth rounded chrome headlamp bezel pod + recessed bright quad lenses & amber markers
        smooth_pod(&mut trim, [h * 0.94, 1.30, 3.515], [0.225, 0.125, 0.052], near, &CHROME);
        trim.face(
            &[
                [h * 0.94 - 0.175, 1.22, 3.570],
                [h * 0.94 + 0.175, 1.22, 3.570],
                [h * 0.94 + 0.175, 1.38, 3.570],
                [h * 0.94 - 0.175, 1.38, 3.570],
            ],
            [h * 0.94, 1.30, 3.0],
            &HEAD_LENS,
        );
        // Recessed amber turn/marker lamp above headlamps
        smooth_pod(&mut trim, [h * 1.05, 1.49, 3.520], [0.115, 0.055, 0.035], near, &CHROME);
        trim.face(
            &[
                [h * 1.05 - 0.088, 1.452, 3.558],
                [h * 1.05 + 0.088, 1.452, 3.558],
                [h * 1.05 + 0.088, 1.528, 3.558],
                [h * 1.05 - 0.088, 1.528, 3.558],
            ],
            [h * 1.05, 1.49, 3.0],
            &AMBER,
        );
        // Front brow red warning flashers
        trim.face(
            &[
                [h * 0.88 - 0.12, 2.86, 3.40],
                [h * 0.88 + 0.12, 2.86, 3.40],
                [h * 0.88 + 0.12, 2.95, 3.40],
                [h * 0.88 - 0.12, 2.95, 3.40],
            ],
            [h * 0.88, 2.90, 3.0],
            &RED_STRIP,
        );
    }
    rounded_grille(&mut trim, &mut gear, near);
    // Front brow cab clearance lights
    for x in [-0.36f32, 0.0, 0.36] {
        trim.face(
            &[[x - 0.04, 2.95, 3.38], [x + 0.04, 2.95, 3.38], [x + 0.04, 3.01, 3.38], [x - 0.04, 3.01, 3.38]],
            [x, 2.98, 3.0],
            &AMBER,
        );
    }

    // ---- 3. Full sit-in cab interior (dashboard, compact switches, console, seats, crew bench) ----
    gear.block([-1.16, 1.12, 1.38], [1.16, 1.24, 3.44], &IRON);
    gear.block([-1.16, 1.91, 3.40], [1.16, 1.96, 3.50], &RUBBER);
    let first_dash = gear.corners.len();
    gear.skin([6, 2], |i, j| {
        let x = i as f32 * (2.20 / 6.0) - 1.10;
        let t = j as f32 / 2.0;
        [x, 1.965 + 0.05 * t - 0.018 * x * x, 2.98 + 0.42 * t]
    }, [0.0, 1.65, 3.15], &FASCIA);
    for c in &mut gear.corners[first_dash..] {
        let [x, y, z] = c.at;
        let depth = (z - 2.98) / 0.42;
        c.pivot = [x, y - 1.96 + 0.844, 0.52 + 0.39 * depth];
        c.color[3] = (255.0 * (0.58 + 0.36 * depth).clamp(0.35, 1.0)) as u8;
    }
    gear.block([-1.18, 1.44, 2.98], [1.18, 1.965, 3.42], &PLASTIC);
    gear.block([-1.16, 1.72, 2.74], [1.16, 1.965, 3.00], &PLASTIC);
    // Centre engine doghouse & compact angled rocker-switch console
    gear.block([-0.22, 1.24, 1.98], [0.22, 1.82, 3.02], &PLASTIC);
    gear.block([-0.18, 1.82, 2.74], [0.18, 1.93, 3.00], &IRON);
    let switches: [(f32, [f32; 3]); 6] = [
        (-0.125, [0.90, 0.08, 0.05]), // Master red beacons
        (-0.075, [0.08, 0.32, 0.92]), // Blue beacons
        (-0.025, [0.92, 0.52, 0.04]), // Siren
        (0.025, [0.12, 0.78, 0.22]),  // Water pump engage
        (0.075, [0.10, 0.65, 0.90]),  // Roof cannon
        (0.125, [0.90, 0.84, 0.58]),  // Scene floodlights
    ];
    for (sx, col) in switches {
        gear.block([sx - 0.012, 1.925, 2.815], [sx + 0.012, 1.946, 2.860], &ink(col, Stuff::Tube));
    }
    gear.block([-0.07, 1.82, 2.48], [0.07, 1.88, 2.65], &RUBBER);
    trim.limb([0.38, 1.90, 2.94], [0.96, 1.90, 2.94], [0.016; 2], &CHROME);
    // Driver seat (left, x = -0.58) and officer seat (right, x = +0.58)
    for h in [-1.0f32, 1.0] {
        gear.block([h * 0.58 - 0.14, 1.24, 2.18], [h * 0.58 + 0.14, 1.54, 2.42], &IRON);
        gear.block([h * 0.58 - 0.26, 1.54, 2.12], [h * 0.58 + 0.26, 1.66, 2.62], &SEAT);
        gear.block([h * 0.58 - 0.25, 1.64, 2.04], [h * 0.58 + 0.25, 2.34, 2.18], &SEAT);
        gear.block([h * 0.58 - 0.14, 2.34, 2.05], [h * 0.58 + 0.14, 2.52, 2.16], &SEAT);
        gear.block([h * 0.58 + h * 0.22 - 0.02, 1.68, 2.16], [h * 0.58 + h * 0.22 + 0.02, 2.28, 2.20], &RED_STRIP);
    }
    // Rear crew bench seat & steering column shaft
    gear.block([-1.04, 1.50, 1.44], [1.04, 1.64, 1.88], &SEAT);
    gear.block([-1.04, 1.64, 1.42], [1.04, 2.26, 1.54], &SEAT);
    gear.limb([-0.58, 1.62, 3.04], [-0.58, 2.01, 2.74], [0.036; 2], &IRON);

    // ---- 4. Chassis frame rails & curved 3-axle wheel arches ----
    gear.block([-0.58, 0.58, -4.52], [0.58, 1.04, 3.45], &IRON);
    for h in [-1.0f32, 1.0] {
        // Curved front wheel arch (z = +2.45, cleanly below y = 1.21 so door stripes & FIRE stay whole!)
        curved_arch(&mut gear, &mut trim, h, 1.88, 3.02, 0.62, 1.16, 0.55, CAB_W, near);
        gear.block([h * 1.08 - 0.16, 0.54, 1.82], [h * 1.08 + 0.16, 1.02, 1.88], &RUBBER);
        // Curved tandem rear dual arch (z = -1.35 and -2.70 => span -3.38..-0.68)
        curved_arch(&mut gear, &mut trim, h, -3.38, -0.68, 0.62, 1.20, 0.58, CAB_W, near);
        gear.block([h * 1.10 - 0.18, 0.42, -3.44], [h * 1.10 + 0.18, 1.10, -3.38], &RUBBER);
        gear.block([h * 1.10 - 0.18, 0.42, -0.70], [h * 1.10 + 0.18, 1.10, -0.64], &RUBBER);
    }

    // ---- 5. Midship pump house (z = 0.36..1.22) ----
    trim.block([-1.21, 1.04, 0.36], [1.21, 2.74, 1.22], &ALUMINIUM);
    for h in [-1.0f32, 1.0] {
        gear.face(
            &[[h * 1.228, 1.22, 0.44], [h * 1.228, 1.22, 1.14], [h * 1.228, 2.24, 1.14], [h * 1.228, 2.24, 0.44]],
            [0.0, 1.73, 0.79],
            &IRON,
        );
        for j in 0..4 {
            let z = 0.56 + j as f32 * 0.16;
            trim.face(
                &[[h * 1.242, 2.02, z - 0.055], [h * 1.242, 2.02, z + 0.055], [h * 1.242, 2.13, z + 0.055], [h * 1.242, 2.13, z - 0.055]],
                [0.0, 2.07, z],
                &ink([0.92, 0.92, 0.90], Stuff::Dial),
            );
            trim.face(
                &[[h * 1.258, 1.78, z - 0.032], [h * 1.258, 1.78, z + 0.032], [h * 1.258, 1.85, z + 0.032], [h * 1.258, 1.85, z - 0.032]],
                [0.0, 1.81, z],
                &RED_STRIP,
            );
        }
        trim.block([h * 1.24 - 0.04, 1.34, 0.68], [h * 1.24 + 0.04, 1.56, 0.90], &BRASS);
        trim.face(
            &[[h * 1.285, 1.38, 0.72], [h * 1.285, 1.38, 0.86], [h * 1.285, 1.52, 0.86], [h * 1.285, 1.52, 0.72]],
            [0.0, 1.45, 0.79],
            &CHROME,
        );
        trim.face(
            &[[h * 1.255, 1.38, 0.48], [h * 1.255, 1.38, 0.62], [h * 1.255, 1.52, 0.62], [h * 1.255, 1.52, 0.48]],
            [0.0, 1.45, 0.55],
            &BRASS,
        );
        gear.block([h * 0.92 - 0.24, 2.38, 0.50], [h * 0.92 + 0.24, 2.66, 1.08], &HOSE_YELLOW);
        // Pump-house to rear-body vertical panel gap
        gear.block([h * 1.230 - 0.012, 0.72, 0.355], [h * 1.230 + 0.012, 2.84, 0.385], &RUBBER);
    }
    // Cylindrical vertical chrome exhaust stack behind cab right side
    trim.limb([1.14, 1.05, 1.22], [1.14, 3.24, 1.22], [0.052, 0.052], &CHROME);

    // ---- 6. Crowned apparatus body, water tank, real-slat roller shutters & whole lettering ----
    rounded_shell(&mut body, [CAB_W, 1.22, 2.86, -4.55, 0.38], 0.11, 0.03, BODY_BULGE, near, &PAINT);
    // Lower skirt compartments ahead of and behind tandem wheels (darker lower half via open & shader)
    let lower_paint = PAINT.open(0.84);
    rounded_shell(&mut body, [CAB_W, 0.68, 1.28, -0.66, 0.36], 0.06, 0.0, 0.012, near, &lower_paint);
    rounded_shell(&mut body, [CAB_W, 0.68, 1.28, -4.55, -3.40], 0.06, 0.0, 0.012, near, &lower_paint);
    // Recessed open hose bed on top with folded red & yellow hose lines
    gear.block([-0.74, 2.74, -4.42], [0.74, 2.88, -0.10], &IRON);
    for (x0, x1, col) in [(-0.66, -0.24, HOSE_RED), (-0.20, 0.20, HOSE_YELLOW), (0.24, 0.66, HOSE_RED)] {
        gear.block([x0, 2.84, -4.34], [x1, 2.98, -0.22], &col);
    }
    // Roof chrome safety hand rails along both top edges
    for h in [-1.0f32, 1.0] {
        trim.limb([h * 1.08, 2.97, -4.40], [h * 1.08, 2.97, 0.28], [0.016; 2], &CHROME);
        for z in [-4.36f32, -2.06, 0.24] {
            trim.limb([h * 1.08, 2.84, z], [h * 1.08, 2.97, z], [0.014; 2], &CHROME);
        }
    }

    // Side lockers with real 3D stepped corrugated roller shutters + guide tracks + tubular lift bar
    let shutters: [(f32, f32, f32, f32); 3] = [
        (-0.56, 0.24, 0.78, 2.50),  // Tall front locker
        (-3.26, -0.82, 1.32, 2.50), // Long high locker above tandem wheels
        (-4.42, -3.52, 0.78, 2.50), // Tall rear locker (left rear rolled halfway up to frame the red hose reel)
    ];
    for h in [-1.0f32, 1.0] {
        // High-visibility white + red reflective stripe cleanly above the curved front wheel arch,
        // split at the door parting gap (z = 2.30) so panel gaps read sharply through the livery!
        let (x_w0, x_w1, x_r1) = (cab_x(1.27) + 0.008, cab_x(1.37) + 0.008, cab_x(1.42) + 0.008);
        for (za, zb) in [(1.43f32, 2.28f32), (2.32, 3.35)] {
            trim.face(
                &[[h * x_w0, 1.27, za], [h * x_w0, 1.27, zb], [h * x_w1, 1.37, zb], [h * x_w1, 1.37, za]],
                [0.0, 1.32, 0.5 * (za + zb)],
                &WHITE_STRIP,
            );
            trim.face(
                &[[h * x_w1, 1.37, za], [h * x_w1, 1.37, zb], [h * x_r1, 1.42, zb], [h * x_r1, 1.42, za]],
                [0.0, 1.395, 0.5 * (za + zb)],
                &RED_STRIP,
            );
        }
        // Whole, unobstructed FIRE on the front door (z = 2.86, y = 1.49..1.71) and 7 on the crew door
        // (z = 1.85, y = 1.49..1.72), well above the stripe/wheel arch and cleanly clear of handles & seams.
        letter_on(&mut trim, "FIRE", h, |v| cab_x(v) + 0.014, 1.49, 2.87, 0.22, &RED_STRIP);
        letter_on(&mut trim, "7", h, |v| cab_x(v) + 0.014, 1.49, 1.86, 0.23, &RED_STRIP);
        // Lower skirt reflective safety strips
        for (z0, z1) in [(-0.62f32, 0.32f32), (-4.50, -3.44)] {
            trim.face(
                &[[h * 1.258, 0.70, z0], [h * 1.258, 0.70, z1], [h * 1.258, 0.75, z1], [h * 1.258, 0.75, z0]],
                [0.0, 0.725, 0.5 * (z0 + z1)],
                &WHITE_STRIP,
            );
        }

        // Shutter compartments with dark perimeter frame, side guide rails, real 3D stepped slats & tubular bar
        for (idx, &(z0, z1, y0, y1)) in shutters.iter().enumerate() {
            let bay_x = |y: f32| if y < 1.24 { 1.252 } else { body_x(y) };
            // Dark recessed locker frame / panel gap around each shutter opening
            let x_bot = bay_x(y0) + 0.004;
            let x_mid = bay_x(0.5 * (y0 + y1)) + 0.004;
            let x_top = bay_x(y1) + 0.004;
            let x_back = x_bot.max(x_mid).max(x_top);
            gear.face(
                &[
                    [h * x_back, y0 - 0.025, z0 - 0.032],
                    [h * x_back, y0 - 0.025, z1 + 0.032],
                    [h * x_back, y1 + 0.028, z1 + 0.032],
                    [h * x_back, y1 + 0.028, z0 - 0.032],
                ],
                [0.0, 0.5 * (y0 + y1), 0.5 * (z0 + z1)],
                &IRON,
            );
            // Vertical brushed-aluminium shutter guide channels & top drip rail
            let x_rail = x_back + 0.012;
            for zg in [z0 - 0.018, z1 + 0.018] {
                trim.face(
                    &[
                        [h * x_rail, y0 - 0.015, zg - 0.016],
                        [h * x_rail, y0 - 0.015, zg + 0.016],
                        [h * x_rail, y1 + 0.022, zg + 0.016],
                        [h * x_rail, y1 + 0.022, zg - 0.016],
                    ],
                    [0.0, 0.5 * (y0 + y1), zg],
                    &ALUMINIUM,
                );
            }
            trim.face(
                &[
                    [h * (x_rail + 0.004), y1 + 0.004, z0 - 0.032],
                    [h * (x_rail + 0.004), y1 + 0.004, z1 + 0.032],
                    [h * (x_rail + 0.004), y1 + 0.030, z1 + 0.032],
                    [h * (x_rail + 0.004), y1 + 0.030, z0 - 0.032],
                ],
                [0.0, y1 + 0.017, 0.5 * (z0 + z1)],
                &CHROME,
            );

            // Left rear locker shutter is rolled halfway up to reveal the recessed red hose reel cleanly
            let open_reel = h < 0.0 && idx == 2;
            let slat_y0 = if open_reel { 1.68 } else { y0 };
            let slats = if near { ((y1 - slat_y0) / 0.072).round().max(4.0) as usize } else { 4 };
            let dy = (y1 - slat_y0) / slats as f32;
            for k in 0..slats {
                let sy0 = slat_y0 + k as f32 * dy;
                let sy1 = sy0 + dy * 0.84;
                let foot = x_back + 0.006;
                let lip = x_back + 0.023;
                // Angled brushed-aluminium slat face catching sky light
                trim.face(
                    &[[h * foot, sy0, z0], [h * foot, sy0, z1], [h * lip, sy1, z1], [h * lip, sy1, z0]],
                    [0.0, 0.5 * (sy0 + sy1), 0.5 * (z0 + z1)],
                    &SHUTTER,
                );
                // Real 3D shadow return groove between slats (near) so each slat reads individually
                if near {
                    gear.face(
                        &[[h * lip, sy1, z0], [h * lip, sy1, z1], [h * foot, sy0 + dy, z1], [h * foot, sy0 + dy, z0]],
                        [0.0, sy1 - 0.05, 0.5 * (z0 + z1)],
                        &IRON,
                    );
                }
            }
            // Tubular chrome bottom lift handle bar
            let bar_y = slat_y0 + 0.048;
            trim.limb([h * (x_back + 0.032), bar_y, z0 + 0.12], [h * (x_back + 0.032), bar_y, z1 - 0.12], [0.014; 2], &CHROME);
        }

        // Scene flood lamps on upper body sides
        let x_lamp = body_x(2.67) + 0.010;
        for z in [-3.95f32, -0.15] {
            trim.face(
                &[[h * x_lamp, 2.61, z - 0.15], [h * x_lamp, 2.61, z + 0.15], [h * x_lamp, 2.73, z + 0.15], [h * x_lamp, 2.73, z - 0.15]],
                [0.0, 2.67, z],
                &LAMP,
            );
        }
    }
    // Bold whole FIRE header along the unobstructed left upper body (above middle shutter)
    letter_on(&mut trim, "FIRE", -1.0, |v| body_x(v) + 0.012, 2.57, -2.04, 0.19, &RED_STRIP);

    // ---- 7. Hose reels (left rear recessed open bay + rear deck twin-bracket reel) ----
    {
        let (x, y, z) = (-1.14f32, 1.22f32, -3.97f32);
        let disc_sides = if near { 12 } else { 6 };
        for dz in [-0.25f32, 0.25] {
            reel_disc_z(&mut trim, x - 0.01, y, z + dz, 0.22, 0.028, disc_sides, &CHROME);
        }
        let rings: [[f32; 4]; 3] = [[z - 0.21, y, 0.18, 0.18], [z, y, 0.20, 0.20], [z + 0.21, y, 0.18, 0.18]];
        gear.shift = [x - 0.01, 0.0, 0.0];
        gear.tube(&rings, if near { 12 } else { 6 }, |_, _| HOSE_RED);
        gear.shift = [0.0; 3];
        trim.limb([x - 0.12, y - 0.27, z - 0.23], [x - 0.12, y - 0.27, z + 0.23], [0.015; 2], &CHROME);
        trim.limb([x - 0.11, y - 0.20, z + 0.14], [x - 0.11, y - 0.20, z + 0.34], [0.022; 2], &BRASS);
    }
    // Rear deck yellow hose reel with round chrome flanges & smooth cylindrical hose drum
    {
        let (x, y, z) = (0.64f32, 1.44f32, -4.74f32);
        let sides = if near { 12u32 } else { 6u32 };
        for dx in [-0.24f32, 0.24] {
            reel_disc_x(&mut trim, x + dx, y, z, 0.23, 0.028, sides, &CHROME);
            trim.limb([x + dx, y, z], [x + dx, y, -4.55], [0.020; 2], &IRON);
        }
        gear.skin(
            [sides, 2],
            |i, j| {
                let a = (i % sides) as f32 / sides as f32 * core::f32::consts::TAU;
                let (sa, ca) = a.sin_cos();
                let (rx, r) = match j {
                    0 => (x - 0.22, 0.185),
                    1 => (x, 0.205),
                    _ => (x + 0.22, 0.185),
                };
                [rx, y + r * sa, z + r * ca]
            },
            [x, y, z],
            &HOSE_YELLOW,
        );
        trim.limb([x + 0.18, y - 0.22, z - 0.10], [x + 0.18, y - 0.04, z - 0.10], [0.022; 2], &BRASS);
    }

    // ---- 8. Extension ladder on right upper rack (x = +1.30, y = 2.18..2.74, z = -4.50..+0.95) ----
    for y in [2.22f32, 2.70] {
        trim.block([1.28, y - 0.030, -4.52], [1.35, y + 0.030, 0.96], &ALUMINIUM);
    }
    let rungs = if near { 11 } else { 6 };
    for k in 0..rungs {
        let z = -4.32 + k as f32 * (5.08 / (rungs - 1) as f32);
        trim.face(
            &[[1.33, 2.22, z - 0.018], [1.33, 2.22, z + 0.018], [1.33, 2.70, z + 0.018], [1.33, 2.70, z - 0.018]],
            [0.0, 2.46, z],
            &CHROME,
        );
    }
    for z in [-3.40f32, 0.10] {
        gear.block([1.23, 2.12, z - 0.05], [1.39, 2.20, z + 0.05], &IRON);
        gear.block([1.23, 2.72, z - 0.05], [1.39, 2.78, z + 0.05], &IRON);
    }

    // ---- 9. Rear tailboard, chevrons, whole rear FIRE lettering, tail lamps & rear ladder ----
    trim.block([-1.26, 0.56, -4.94], [1.26, 0.72, -4.50], &CHROME);
    // Whole FIRE lettering on upper rear bulkhead, cleanly right of rear access ladder
    letter_back(&mut trim, "FIRE", 0.34, 2.52, -4.576, 0.21, &RED_STRIP);
    // Rear safety chevron bars (alternating red & white)
    for k in 0..5 {
        let y = 0.86 + k as f32 * 0.22;
        for h in [-1.0f32, 1.0] {
            let ink_c = if k % 2 == 0 { RED_STRIP } else { WHITE_STRIP };
            trim.face(
                &[
                    [h * 0.34, y, -4.572],
                    [h * 1.12, y - 0.14, -4.572],
                    [h * 1.12, y - 0.03, -4.572],
                    [h * 0.34, y + 0.11, -4.572],
                ],
                [0.0, y, -4.0],
                &ink_c,
            );
        }
    }
    // Rear tail lamps, amber turn lamps & vertical chrome grab rails
    for h in [-1.0f32, 1.0] {
        trim.face(
            &[[h * 1.04 - 0.12, 0.76, -4.580], [h * 1.04 + 0.12, 0.76, -4.580], [h * 1.04 + 0.12, 0.90, -4.580], [h * 1.04 - 0.12, 0.90, -4.580]],
            [h * 1.04, 0.83, -4.0],
            &TAIL,
        );
        trim.face(
            &[[h * 1.04 - 0.10, 0.94, -4.580], [h * 1.04 + 0.10, 0.94, -4.580], [h * 1.04 + 0.10, 1.04, -4.580], [h * 1.04 - 0.10, 1.04, -4.580]],
            [h * 1.04, 0.99, -4.0],
            &AMBER,
        );
        trim.limb([h * 1.16, 0.92, -4.64], [h * 1.16, 2.24, -4.64], [0.016; 2], &CHROME);
    }
    // Rear access ladder on left side of back face
    for x in [-0.74f32, -0.34] {
        trim.limb([x, 0.76, -4.68], [x, 2.94, -4.68], [0.016; 2], &CHROME);
    }
    for k in 0..7 {
        let y = 0.98 + k as f32 * 0.30;
        trim.limb([-0.74, y, -4.68], [-0.34, y, -4.68], [0.014; 2], &CHROME);
    }

    // ---- 10. Roof lightbar bridge frame (supports the turning red/blue lamps) ----
    trim.block([-1.06, 3.00, 2.94], [1.06, 3.07, 3.16], &CHROME);
    trim.block([-0.38, 3.07, 2.97], [0.38, 3.21, 3.13], &WHITE_STRIP);
    gear.block([-0.64, 2.86, 0.24], [0.64, 2.92, 0.92], &DARK_PAINT);

    [body, trim, gear]
}

/// Rotating roof warning beacon — cylindrical chrome base, smooth domed lens, and sweeping bright reflector.
pub fn beacon(red: bool) -> Solid {
    let mut s = Solid::default();
    let (dome, glow) = if red {
        (ink([0.82, 0.03, 0.02], Stuff::Clearcoat), ink([1.0, 0.14, 0.06], Stuff::Tube))
    } else {
        (ink([0.03, 0.16, 0.92], Stuff::Clearcoat), ink([0.12, 0.50, 1.0], Stuff::Tube))
    };
    let sides = 12u32;
    // Smooth cylindrical chrome pedestal + domed lens profile
    let rings: [(f32, f32, Ink); 6] = [
        (-0.04, 0.155, CHROME),
        (0.03, 0.145, CHROME),
        (0.04, 0.130, dome),
        (0.18, 0.124, dome),
        (0.24, 0.092, dome),
        (0.275, 0.020, dome),
    ];
    let first = s.corners.len() as u32;
    for &(y, r, col) in &rings {
        for k in 0..sides {
            let (sn, cs) = (k as f32 / sides as f32 * core::f32::consts::TAU).sin_cos();
            s.corner([sn * r, y, cs * r], [sn, 0.25, cs], &col, super::shape::Joint::Fixed);
        }
    }
    for j in 0..rings.len() as u32 - 1 {
        for k in 0..sides {
            let a = first + j * sides + k;
            let b = first + j * sides + (k + 1) % sides;
            s.indices.extend([a, b, a + sides, b, b + sides, a + sides]);
        }
    }
    // Sweeping bright rotating reflector bands (front & back so the flash sweeps 360 deg as it turns)
    for sz in [-1.0f32, 1.0] {
        s.skin(
            [4, 2],
            |i, j| {
                let a = (i as f32 / 2.0 - 1.0) * 0.55;
                let (sa, ca) = a.sin_cos();
                let y = 0.06 + j as f32 * 0.07;
                [0.138 * sa, y, sz * 0.138 * ca]
            },
            [0.0, 0.13, 0.0],
            &glow,
        );
    }
    s.skin(
        [2, 2],
        |i, j| {
            let a = (i as f32 - 1.0) * 0.28;
            let (sa, ca) = a.sin_cos();
            [0.146 * sa, 0.08 + j as f32 * 0.045, 0.146 * ca]
        },
        [0.0, 0.13, 0.0],
        &LAMP,
    );
    s
}

/// Roof deck cannon rotating base (turns in yaw around local origin on the upper deck).
pub fn cannon_base() -> Solid {
    let mut s = Solid::default();
    // Bolted deck flange & vertical riser pipe
    s.block([-0.22, -0.04, -0.22], [0.22, 0.04, 0.22], &IRON);
    s.tube(
        &[[0.0, 0.02, 0.11, 0.11], [0.0, 0.34, 0.095, 0.095]],
        10,
        |_, _| CHROME,
    );
    // Swivel collar & twin yoke arms holding the trunnion at y = 0.42
    s.block([-0.13, 0.28, -0.13], [0.13, 0.38, 0.13], &RED_STRIP);
    for h in [-1.0f32, 1.0] {
        s.limb([h * 0.11, 0.34, 0.0], [h * 0.14, 0.46, 0.0], [0.028; 2], &CHROME);
    }
    // Elevation handwheel on the right side
    s.limb([0.14, 0.44, 0.0], [0.24, 0.44, 0.0], [0.016; 2], &CHROME);
    s.block([0.23, 0.36, -0.08], [0.26, 0.52, 0.08], &RED_STRIP);
    s
}

/// Roof deck cannon elevating barrel & nozzle (pivots in pitch around local origin `[0, 0, 0]`, points along +Z).
pub fn cannon_barrel() -> Solid {
    let mut s = Solid::default();
    // Curved gooseneck waterway behind trunnion into forward barrel
    s.tube(
        &[
            [-0.24, -0.04, 0.075, 0.075],
            [-0.12, 0.04, 0.085, 0.085],
            [0.05, 0.04, 0.080, 0.080],
            [0.42, 0.04, 0.068, 0.068],
            [0.82, 0.04, 0.055, 0.055],
            [1.06, 0.04, 0.062, 0.062],
            [1.18, 0.04, 0.048, 0.048],
        ],
        10,
        |t, _| if t < 0.25 { RED_STRIP } else if t < 0.78 { CHROME } else { BRASS },
    );
    // Red fog-pattern bumper ring at nozzle tip
    s.block([-0.085, -0.045, 0.98], [0.085, 0.125, 1.07], &RED_STRIP);
    // Stream-shaper ribs
    for h in [-1.0f32, 1.0] {
        s.limb([h * 0.065, 0.04, 0.20], [h * 0.055, 0.04, 0.95], [0.012; 2], &IRON);
    }
    s
}

/// Handheld attack hose nozzle held by a firefighter on foot (origin at rear grip, nozzle points +Z).
pub fn hose() -> Solid {
    let mut s = Solid::default();
    // Trailing hose collar
    s.tube(
        &[
            [-0.36, -0.03, 0.040, 0.040],
            [-0.12, -0.01, 0.042, 0.042],
            [0.0, 0.0, 0.046, 0.046],
            [0.24, 0.0, 0.044, 0.044],
            [0.44, 0.0, 0.056, 0.056],
            [0.52, 0.0, 0.046, 0.046],
        ],
        10,
        |t, _| if t < 0.35 { HOSE_YELLOW } else if t < 0.75 { BRASS } else { RUBBER },
    );
    // Pistol grip below nozzle
    s.limb([0.08, -0.02, 0.08], [0.05, -0.18, 0.04], [0.024; 2], &RUBBER);
    // Shutoff bail handle on top
    s.limb([-0.04, 0.06, 0.16], [0.04, 0.06, 0.16], [0.014; 2], &RED_STRIP);
    s.limb([0.0, 0.03, 0.18], [0.0, 0.12, 0.06], [0.012; 2], &CHROME);
    s
}

/// Alaskan two-bay fire station with two tall apparatus doors, pitched timber/brick roof,
/// side hose-drying tower with louver vents, and front belfry frame.
/// Origin is on the ground at the centre of the building; front doors face +Z.
pub fn station(near: bool) -> Solid {
    let mut s = Solid::default();
    let brick = ink([0.36, 0.10, 0.07], Stuff::Dull);
    let cream = ink([0.74, 0.71, 0.64], Stuff::Paint);
    let stone = ink([0.56, 0.54, 0.50], Stuff::Dull);
    let roof = ink([0.09, 0.11, 0.13], Stuff::Dull);
    let snow_cap = ink([0.86, 0.90, 0.94], Stuff::Dull);
    let door_red = ink([0.52, 0.045, 0.032], Stuff::Paint);
    let concrete = ink([0.35, 0.36, 0.37], Stuff::Dull);
    let kerb = ink([0.46, 0.47, 0.48], Stuff::Dull);
    let warm_glass = ink([0.86, 0.68, 0.34], Stuff::Lamp);
    let lamp_bulb = ink([1.0, 0.88, 0.60], Stuff::Lamp);

    // Concrete foundation slab under the hall ([-9.2..9.2, -7.8..7.0], top +0.08) and gently sloped
    // front apron (z = 7.0..12.2, draining from +0.08 at the doors down to -0.06 at the street edge so
    // parked tyres ride flush on top of the concrete), resting on a 3.2 m embankment skirt so no corner hangs.
    let apron_y = |z: f32| -> f32 {
        if z <= 7.0 { 0.08 } else { 0.08 - 0.14 * ((z - 7.0) / 5.2).clamp(0.0, 1.0) }
    };
    s.block([-9.2, -0.24, -7.8], [9.2, 0.08, 7.0], &concrete);
    // Gently sloped front apron deck + front vertical edge
    s.face(&[[-9.2, 0.08, 7.0], [9.2, 0.08, 7.0], [9.2, -0.06, 12.2], [-9.2, -0.06, 12.2]], [0.0, -2.0, 9.6], &concrete);
    s.face(&[[-9.2, -0.32, 12.2], [9.2, -0.32, 12.2], [9.2, -0.06, 12.2], [-9.2, -0.06, 12.2]], [0.0, -0.2, 9.6], &concrete);
    // Crisp bevelled concrete apron kerb along left, right, and rear edges (following the gentle apron slope)
    for h in [-1.0f32, 1.0] {
        s.block([h * 9.18 - 0.10, -0.06, -7.82], [h * 9.18 + 0.10, 0.11, 7.0], &kerb);
        s.face(&[[h * 9.08, 0.11, 7.0], [h * 9.28, 0.11, 7.0], [h * 9.28, -0.03, 12.22], [h * 9.08, -0.03, 12.22]], [h * 9.18, -1.0, 9.6], &kerb);
        s.face(&[[h * 9.28, -0.10, 7.0], [h * 9.28, 0.11, 7.0], [h * 9.28, -0.03, 12.22], [h * 9.28, -0.24, 12.22]], [0.0, 0.0, 9.6], &kerb);
    }
    s.block([-9.28, -0.06, -7.90], [9.28, 0.11, -7.72], &kerb);
    // Packed embankment skirt from concrete rim down to y = -3.2 m
    let bank = ink([0.32, 0.33, 0.35], Stuff::Dull);
    let (x0, x1, z0, z1, out, low) = (-9.20f32, 9.20f32, -7.80f32, 12.20f32, 1.80f32, -3.20f32);
    let rim = [[x0, 0.05, z0], [x1, 0.05, z0], [x1, -0.08, z1], [x0, -0.08, z1]];
    let foot = [[x0 - out, low, z0 - out], [x1 + out, low, z0 - out], [x1 + out, low, z1 + out], [x0 - out, low, z1 + out]];
    for k in 0..4 {
        let j = (k + 1) % 4;
        s.face(&[rim[k], rim[j], foot[j], foot[k]], [0.0, 2.0, 2.2], &bank);
    }
    // Concrete apron expansion joints following the apron slope
    if near {
        let exp = ink([0.22, 0.23, 0.24], Stuff::Dull);
        let yz = apron_y(9.6) + 0.005;
        s.face(&[[-9.0, yz, 9.575], [9.0, yz, 9.575], [9.0, yz, 9.625], [-9.0, yz, 9.625]], [0.0, -1.0, 9.6], &exp);
        let (ya, yb) = (apron_y(7.02) + 0.005, apron_y(12.18) + 0.005);
        for x in [-4.6f32, 0.0, 4.6] {
            s.face(&[[x - 0.025, ya, 7.02], [x + 0.025, ya, 7.02], [x + 0.025, yb, 12.18], [x - 0.025, yb, 12.18]], [x, -1.0, 9.6], &exp);
        }
    }

    // Main firehouse hall: 15.6 m wide (-7.8..7.8), 14.0 m deep (-7.0..7.0), eaves 6.0 m.
    // The right bay stands open: its walls wrap around the opening, warmly lit inside.
    let inside = ink([0.34, 0.33, 0.31], Stuff::Inside).open(0.62);
    let floor = ink([0.25, 0.25, 0.25], Stuff::Inside).open(0.48);
    let (bay0, bay1, bay_top) = (1.15f32, 5.85f32, 4.76f32);
    s.block([-7.8, 0.08, -7.0], [bay0, 2.2, 7.0], &brick);
    s.block([-7.8, 2.2, -7.0], [bay0, 6.0, 7.0], &cream);
    s.block([bay1, 0.08, -7.0], [7.8, 2.2, 7.0], &brick);
    s.block([bay1, 2.2, -7.0], [7.8, 6.0, 7.0], &cream);
    s.block([bay0, bay_top, -7.0], [bay1, 6.0, 7.0], &cream);
    s.block([bay0, 0.08, -7.0], [bay1, bay_top, -6.7], &cream);
    // Stone water-table coping ledge separating the lower brick plinth from the upper cream walls
    s.block([-7.88, 2.16, -7.08], [bay0 + 0.04, 2.26, 7.08], &stone);
    s.block([bay1 - 0.04, 2.16, -7.08], [7.88, 2.26, 7.08], &stone);
    s.block([bay0, 2.16, -7.08], [bay1, 2.26, -6.68], &stone);

    // Open right bay interior: walls, ceiling, floor, strip lamp, gear racks, hose bench, doorway bollards
    s.face(&[[bay0 + 0.01, 0.08, -6.7], [bay0 + 0.01, 0.08, 7.0], [bay0 + 0.01, bay_top, 7.0], [bay0 + 0.01, bay_top, -6.7]], [3.5, 2.4, 0.0], &inside);
    s.face(&[[bay1 - 0.01, 0.08, -6.7], [bay1 - 0.01, 0.08, 7.0], [bay1 - 0.01, bay_top, 7.0], [bay1 - 0.01, bay_top, -6.7]], [3.5, 2.4, 0.0], &inside);
    s.face(&[[bay0, 0.09, -6.7], [bay1, 0.09, -6.7], [bay1, 0.09, 7.0], [bay0, 0.09, 7.0]], [3.5, 2.4, 0.0], &floor);
    s.face(&[[bay0, bay_top - 0.01, -6.7], [bay1, bay_top - 0.01, -6.7], [bay1, bay_top - 0.01, 7.0], [bay0, bay_top - 0.01, 7.0]], [3.5, 2.4, 0.0], &inside);
    s.face(&[[bay0, 0.08, -6.69], [bay1, 0.08, -6.69], [bay1, bay_top, -6.69], [bay0, bay_top, -6.69]], [3.5, 2.4, 0.0], &inside);
    s.face(&[[3.25, bay_top - 0.03, -5.5], [3.75, bay_top - 0.03, -5.5], [3.75, bay_top - 0.03, 5.5], [3.25, bay_top - 0.03, 5.5]], [3.5, 2.0, 0.0], &ink([0.96, 0.94, 0.86], Stuff::Tube));
    for k in 0..6 {
        let z = -5.6 + k as f32 * 1.1;
        s.block([bay1 - 0.36, 1.0, z - 0.22], [bay1 - 0.02, 1.9, z + 0.22], &ink([0.52, 0.40, 0.10], Stuff::Dull));
        s.block([bay1 - 0.30, 1.95, z - 0.14], [bay1 - 0.04, 2.15, z + 0.14], &RED_STRIP);
    }
    s.block([bay0 + 0.02, 0.5, -3.0], [bay0 + 0.45, 1.3, 2.0], &ink([0.62, 0.46, 0.04], Stuff::Dull));
    // Yellow safety bollards flanking the bay doorways
    for bx in [-6.05f32, -0.95, 0.95, 6.05] {
        s.limb([bx, 0.08, 7.22], [bx, 1.05, 7.22], [0.09, 0.085], &HOSE_YELLOW);
    }

    // Running-bond brick mortar joints (horizontal + staggered vertical head joints) and upper panel seams
    // on ALL walls (front, left, right, rear, gables, and hose tower), near only.
    if near {
        let joint = ink([0.54, 0.50, 0.46], Stuff::Dull);
        let seam = ink([0.56, 0.54, 0.49], Stuff::Paint);
        let courses = 8usize;
        let dy = 2.08 / courses as f32;
        for k in 0..courses {
            let y = 0.08 + (k as f32 + 1.0) * dy;
            // Horizontal bed joints across front, rear, and both side walls
            for (xa, xb) in [(-7.8f32, bay0), (bay1, 7.8)] {
                s.face(&[[xa, y, 7.008], [xb, y, 7.008], [xb, y + 0.018, 7.008], [xa, y + 0.018, 7.008]], [0.0, y, 0.0], &joint);
            }
            s.face(&[[-7.8, y, -7.008], [7.8, y, -7.008], [7.8, y + 0.018, -7.008], [-7.8, y + 0.018, -7.008]], [0.0, y, 0.0], &joint);
            for x in [-7.808f32, 7.808] {
                s.face(&[[x, y, -7.0], [x, y, 7.0], [x, y + 0.018, 7.0], [x, y + 0.018, -7.0]], [0.0, y, 0.0], &joint);
            }
            // Staggered vertical running-bond head joints on every course (front + sides)
            let y0 = 0.08 + k as f32 * dy;
            let stag = if k % 2 == 0 { 0.0f32 } else { 0.42 };
            for (xa, xb) in [(-7.8f32, -5.85f32), (-1.15, bay0), (bay1, 7.8)] {
                let mut vx = xa + 0.25 + stag;
                while vx < xb - 0.12 {
                    s.face(&[[vx, y0, 7.008], [vx + 0.018, y0, 7.008], [vx + 0.018, y, 7.008], [vx, y, 7.008]], [0.0, y0, 0.0], &joint);
                    vx += 0.84;
                }
            }
            for x in [-7.808f32, 7.808] {
                let mut vz = -6.75 + stag;
                while vz < 6.85 {
                    s.face(&[[x, y0, vz], [x, y0, vz + 0.018], [x, y, vz + 0.018], [x, y, vz]], [0.0, y0, vz], &joint);
                    vz += 0.84;
                }
            }
        }
        // Vertical standing-seam / board-and-batten panel joints on upper cream walls (sides, front, rear & gables)
        for k in 0..24 {
            let z = -6.7 + k as f32 * 0.58;
            for x in [-7.808f32, 7.808] {
                s.face(&[[x, 2.26, z], [x, 2.26, z + 0.032], [x, 5.95, z + 0.032], [x, 5.95, z]], [0.0, 4.0, z], &seam);
            }
        }
        // Front wall & front/rear gable vertical siding seams
        for k in 0..25 {
            let x = -7.45 + k as f32 * 0.62;
            let gable_top = 8.48 - (x.abs() / 7.8) * 2.50;
            // Front gable above red fascia band (y = 5.72..gable_top)
            if gable_top > 5.82 {
                s.face(&[[x, 5.72, 7.005], [x + 0.030, 5.72, 7.005], [x + 0.030, gable_top, 7.005], [x, gable_top, 7.005]], [x, 6.2, 0.0], &seam);
            }
            // Front piers outside bay doors (y = 2.26..5.15)
            if x < -5.88 || (-1.12..1.12).contains(&x) || x > 5.88 {
                s.face(&[[x, 2.26, 7.006], [x + 0.030, 2.26, 7.006], [x + 0.030, 5.15, 7.006], [x, 5.15, 7.006]], [x, 3.6, 0.0], &seam);
            }
            // Rear wall + rear gable (y = 2.26..gable_top)
            if gable_top > 2.40 {
                s.face(&[[x, 2.26, -7.006], [x + 0.030, 2.26, -7.006], [x + 0.030, gable_top, -7.006], [x, gable_top, -7.006]], [x, 4.2, 0.0], &seam);
            }
        }
    }

    // Eave gutters along both eaves, with angled return elbows tucking cleanly into all 4 hall corners
    // and clamped vertical downpipes discharging onto concrete splash blocks (never hanging in mid-air!).
    for h in [-1.0f32, 1.0] {
        // Horizontal U-profile eave gutter trough
        s.block([h * 8.34 - 0.09, 5.68, -7.62], [h * 8.34 + 0.09, 5.84, 7.62], &ALUMINIUM);
        // Front corner elbow + wall-clamped vertical downpipe + bottom splash shoe
        s.limb([h * 8.30, 5.70, 7.36], [h * 7.86, 5.32, 7.04], [0.055; 2], &ALUMINIUM);
        s.limb([h * 7.86, 5.34, 7.04], [h * 7.86, 0.24, 7.04], [0.052; 2], &ALUMINIUM);
        s.limb([h * 7.86, 0.24, 7.04], [h * 8.12, 0.14, 7.22], [0.050; 2], &ALUMINIUM);
        s.block([h * 8.14 - 0.18, 0.08, 7.06], [h * 8.14 + 0.18, 0.13, 7.52], &kerb);
        // Wall pipe straps
        if near {
            for sy in [1.4f32, 3.0, 4.6] {
                s.block([h * 7.85 - 0.08, sy - 0.025, 6.97], [h * 7.85 + 0.08, sy + 0.025, 7.11], &IRON);
            }
        }
        // Rear corner elbow + wall-clamped downpipe (left rear corner; right rear meets hose tower)
        if h < 0.0 {
            s.limb([h * 8.30, 5.70, -7.36], [h * 7.86, 5.32, -7.04], [0.055; 2], &ALUMINIUM);
            s.limb([h * 7.86, 5.34, -7.04], [h * 7.86, 0.20, -7.04], [0.052; 2], &ALUMINIUM);
        }
    }

    // Weathered curving dual-wheel slushy tyre tracks from each bay out toward the street (hugging apron slope)
    let slush = ink([0.23, 0.24, 0.25], Stuff::Dull);
    let tyre = ink([0.13, 0.135, 0.145], Stuff::Dull);
    let track_segs = if near { 5usize } else { 2usize };
    for (bay_i, cx) in [-3.5f32, 3.5].into_iter().enumerate() {
        let curve = if bay_i == 0 { -0.42f32 } else { 0.34f32 };
        for dx in [-0.98f32, 0.98] {
            for k in 0..track_segs {
                let t0 = k as f32 / track_segs as f32;
                let t1 = (k + 1) as f32 / track_segs as f32;
                let za = 7.05 + t0 * 5.05;
                let zb = 7.05 + t1 * 5.05;
                let ya = apron_y(za);
                let yb = apron_y(zb);
                let xa = cx + dx + curve * t0 * t0;
                let xb = cx + dx + curve * t1 * t1;
                // Soft wider wet-slush wash underneath
                s.face(
                    &[[xa - 0.30, ya + 0.005, za], [xa + 0.30, ya + 0.005, za], [xb + 0.34, yb + 0.005, zb], [xb - 0.34, yb + 0.005, zb]],
                    [xa, -1.0, za],
                    &slush,
                );
                // Crisp dual-tyre dark tread tracks on top
                for dt in [-0.11f32, 0.11] {
                    s.face(
                        &[[xa + dt - 0.075, ya + 0.008, za], [xa + dt + 0.075, ya + 0.008, za], [xb + dt + 0.080, yb + 0.008, zb], [xb + dt - 0.080, yb + 0.008, zb]],
                        [xa + dt, -1.0, za],
                        &tyre,
                    );
                }
            }
        }
    }
    // Coiled yellow hose left out to dry neatly on the far-left edge of the apron (clear of the parked engine!)
    let mut hose_at = [-8.4f32, apron_y(8.8) + 0.035, 8.8];
    for k in 0..12 {
        let a = k as f32 * 0.62;
        let nz = 9.0 + 0.85 * a.sin();
        let next = [-7.6 + 0.72 * a.cos(), apron_y(nz) + 0.035, nz];
        s.limb(hose_at, next, [0.042, 0.035], &HOSE_YELLOW);
        hose_at = next;
    }

    // Decorative red fascia band across front above the tall doors
    s.block([-8.0, 5.15, 6.95], [8.0, 5.72, 7.12], &door_red);
    s.face(&[[-7.8, 5.26, 7.13], [7.8, 5.26, 7.13], [7.8, 5.34, 7.13], [-7.8, 5.34, 7.13]], [0.0, 5.3, 6.0], &WHITE_STRIP);

    // Two tall apparatus bay doors on front face (each 4.6 m wide, 4.7 m tall) + real gooseneck barn lamps
    for cx in [-3.5f32, 3.5] {
        // Outer white frame
        if cx > 0.0 {
            for (a, b) in [(cx - 2.35, cx - 2.2), (cx + 2.2, cx + 2.35)] {
                s.face(&[[a, 0.08, 7.01], [b, 0.08, 7.01], [b, 4.76, 7.01], [a, 4.76, 7.01]], [cx, 2.4, 5.0], &WHITE_STRIP);
            }
        } else {
            s.face(&[[cx - 2.35, 0.08, 7.01], [cx + 2.35, 0.08, 7.01], [cx + 2.35, 4.76, 7.01], [cx - 2.35, 4.76, 7.01]], [cx, 2.4, 5.0], &WHITE_STRIP);
        }
        // Sectional red door panels (right bay door rolled up)
        if cx > 0.0 {
            s.face(&[[cx - 2.20, 4.50, 7.03], [cx + 2.20, 4.50, 7.03], [cx + 2.20, 4.74, 7.03], [cx - 2.20, 4.74, 7.03]], [cx, 4.6, 5.0], &door_red);
        } else {
            let panels = if near { 5 } else { 2 };
            let step_y = 3.40 / panels as f32;
            for k in 0..panels {
                let y0 = 0.14 + k as f32 * step_y;
                s.face(&[[cx - 2.20, y0, 7.025], [cx + 2.20, y0, 7.025], [cx + 2.20, y0 + step_y - 0.06, 7.025], [cx - 2.20, y0 + step_y - 0.06, 7.025]], [cx, y0, 5.0], &door_red);
            }
            let panes = if near { 4 } else { 1 };
            let step_x = 4.16 / panes as f32;
            for p in 0..panes {
                let px0 = cx - 2.04 + p as f32 * step_x;
                s.face(&[[px0, 3.62, 7.03], [px0 + step_x - 0.14, 3.62, 7.03], [px0 + step_x - 0.14, 4.46, 7.03], [px0, 4.46, 7.03]], [cx, 4.0, 5.0], &warm_glass);
            }
        }
        // Red bay header warning signal lamp above each door
        s.face(&[[cx - 0.20, 4.82, 7.04], [cx + 0.20, 4.82, 7.04], [cx + 0.20, 5.02, 7.04], [cx - 0.20, 5.02, 7.04]], [cx, 4.92, 5.0], &ink([0.95, 0.12, 0.05], Stuff::Tube));
        // Real gooseneck barn-hood apron lamp over each bay door (lights up warm at dusk & night!)
        s.block([cx - 0.10, 5.18, 7.08], [cx + 0.10, 5.38, 7.16], &IRON);
        s.limb([cx, 5.28, 7.14], [cx, 5.44, 7.46], [0.024; 2], &IRON);
        s.limb([cx, 5.44, 7.46], [cx, 5.32, 7.64], [0.022; 2], &IRON);
        // Flared dark-iron conical barn shade + glowing warm frosted globe underneath
        let shade_sides = if near { 10u32 } else { 6u32 };
        s.skin(
            [shade_sides, 2],
            |i, j| {
                let a = (i % shade_sides) as f32 / shade_sides as f32 * core::f32::consts::TAU;
                let (sa, ca) = a.sin_cos();
                let (y, r) = match j {
                    0 => (5.34, 0.06),
                    1 => (5.26, 0.18),
                    _ => (5.16, 0.28),
                };
                [cx + r * ca, y, 7.64 + r * sa]
            },
            [cx, 5.12, 7.64],
            &IRON,
        );
        // Bright glowing warm globe & reflector face (Stuff::Lamp driven by pose[3] at dusk & night)
        s.skin(
            [shade_sides, 2],
            |i, j| {
                let a = (i % shade_sides) as f32 / shade_sides as f32 * core::f32::consts::TAU;
                let (sa, ca) = a.sin_cos();
                let (y, r) = match j {
                    0 => (5.22, 0.15),
                    1 => (5.12, 0.16),
                    _ => (5.05, 0.06),
                };
                [cx + r * ca, y, 7.64 + r * sa]
            },
            [cx, 5.20, 7.64],
            &lamp_bulb,
        );
    }

    // Pitched roof over the main hall (ridge along Z from -7.6..7.6, height 6.0..8.6)
    // with a thick sculpted rounded snow blanket (0.36 m) curling softly over the eaves and gables.
    let roof_side: [[f32; 3]; 3] = [[-8.3, 5.85, 0.0], [0.0, 8.65, 0.0], [8.3, 5.85, 0.0]];
    for w in roof_side.windows(2) {
        let ([x0, y0, _], [x1, y1, _]) = (w[0], w[1]);
        s.face(&[[x0, y0, -7.6], [x1, y1, -7.6], [x1, y1, 7.6], [x0, y0, 7.6]], [0.0, 5.0, 0.0], &roof);
    }
    // Smooth sculpted snow pillow spanning both roof pitches with soft rounded eave overhangs
    let snow_nx = if near { 10u32 } else { 4u32 };
    let snow_nz = if near { 4u32 } else { 1u32 };
    let roof_snow_pt = |u: f32, v: f32| -> [f32; 3] {
        // u in -1..1 across roof width; |u| <= 0.92 lies on the roof slope, 0.92..1.0 curls softly over the eave!
        let au = u.abs();
        let sgn = u.signum();
        let z = -7.62 + v * 15.24;
        let drift = 0.04 * (v * core::f32::consts::PI).sin();
        if au <= 0.90 {
            let k = au / 0.90;
            let x = sgn * k * 8.32;
            let y_roof = 8.65 - k * 2.80;
            let depth = 0.36 + drift - 0.04 * k;
            [x, y_roof + depth, z]
        } else {
            let k = (au - 0.90) / 0.10;
            let ang = k * core::f32::consts::FRAC_PI_2;
            let (sa, ca) = ang.sin_cos();
            let x = sgn * (8.32 + 0.18 * sa);
            let y = 5.85 + 0.32 * ca - 0.06 * sa;
            [x, y, z]
        }
    };
    s.skin(
        [snow_nx, snow_nz],
        |i, j| roof_snow_pt(i as f32 / snow_nx as f32 * 2.0 - 1.0, j as f32 / snow_nz as f32),
        [0.0, 5.0, 0.0],
        &snow_cap,
    );
    // Close front & rear gable snow fascia edges cleanly
    for (v, z_in) in [(0.0f32, 0.0f32), (1.0f32, 0.0f32)] {
        let z = -7.62 + v * 15.24;
        for i in 0..snow_nx {
            let u0 = i as f32 / snow_nx as f32 * 2.0 - 1.0;
            let u1 = (i + 1) as f32 / snow_nx as f32 * 2.0 - 1.0;
            let p0 = roof_snow_pt(u0, v);
            let p1 = roof_snow_pt(u1, v);
            let b0 = [p0[0].clamp(-8.3, 8.3), 8.65 - (p0[0].abs().min(8.3) / 8.3) * 2.80 + 0.02, z];
            let b1 = [p1[0].clamp(-8.3, 8.3), 8.65 - (p1[0].abs().min(8.3) / 8.3) * 2.80 + 0.02, z];
            s.face(&[b0, b1, p1, p0], [0.0, 6.8, z_in], &snow_cap);
        }
    }
    for z in [6.98f32, -6.98] {
        s.face(&[[-7.8, 6.0, z], [7.8, 6.0, z], [0.0, 8.55, z]], [0.0, 6.5, 0.0], &cream);
    }

    // ---- Hose-drying tower on the right rear corner (x = 5.4..9.4, z = -6.8..-2.8, height 13.8 m) ----
    s.block([5.4, 0.08, -6.8], [9.4, 2.2, -2.8], &brick);
    s.block([5.34, 2.16, -6.86], [9.46, 2.26, -2.74], &stone);
    s.block([5.4, 2.2, -6.8], [9.4, 13.2, -2.8], &cream);
    if near {
        let joint = ink([0.54, 0.50, 0.46], Stuff::Dull);
        let seam = ink([0.56, 0.54, 0.49], Stuff::Paint);
        for (tx, tz) in [(5.45f32, -6.75f32), (9.35, -6.75), (5.45, -2.85), (9.35, -2.85)] {
            s.block([tx - 0.14, 0.08, tz - 0.14], [tx + 0.14, 13.2, tz + 0.14], &brick);
        }
        // Horizontal brick mortar lines on tower base + vertical panel joints on tower shaft
        for k in 1..8 {
            let y = 0.08 + k as f32 * 0.26;
            s.face(&[[5.4, y, -2.79], [9.4, y, -2.79], [9.4, y + 0.018, -2.79], [5.4, y + 0.018, -2.79]], [7.4, y, -4.8], &joint);
            s.face(&[[9.41, y, -6.8], [9.41, y, -2.8], [9.41, y + 0.018, -2.8], [9.41, y + 0.018, -6.8]], [7.4, y, -4.8], &joint);
        }
        for k in 0..5 {
            let u = 5.95 + k as f32 * 0.72;
            s.face(&[[u, 2.28, -2.79], [u + 0.030, 2.28, -2.79], [u + 0.030, 10.4, -2.79], [u, 10.4, -2.79]], [7.4, 6.0, -4.8], &seam);
            s.face(&[[u, 2.28, -6.81], [u + 0.030, 2.28, -6.81], [u + 0.030, 10.4, -6.81], [u, 10.4, -6.81]], [7.4, 6.0, -4.8], &seam);
            let vz = -6.25 + k as f32 * 0.72;
            s.face(&[[9.41, 2.28, vz], [9.41, 2.28, vz + 0.030], [9.41, 10.4, vz + 0.030], [9.41, 10.4, vz]], [7.4, 6.0, -4.8], &seam);
        }
    }
    let louvers = if near { 5 } else { 2 };
    let ldy = 2.0 / louvers as f32;
    for j in 0..louvers {
        let y = 10.6 + j as f32 * ldy;
        s.face(&[[6.2, y, -2.76], [8.6, y, -2.76], [8.6, y + 0.22, -2.76], [6.2, y + 0.22, -2.76]], [7.4, y, -4.8], &IRON);
        s.face(&[[9.44, y, -5.8], [9.44, y, -3.8], [9.44, y + 0.22, -3.8], [9.44, y + 0.22, -5.8]], [7.4, y, -4.8], &IRON);
        s.face(&[[6.2, y, -6.84], [8.6, y, -6.84], [8.6, y + 0.22, -6.84], [6.2, y + 0.22, -6.84]], [7.4, y, -4.8], &IRON);
    }
    // Pyramidal roof cap on the hose tower (y = 13.2..15.2) with gutters and thick overhanging snow cap
    let apex = [7.4, 15.2, -4.8];
    let base_pts = [[5.0, 13.1, -2.4], [9.8, 13.1, -2.4], [9.8, 13.1, -7.2], [5.0, 13.1, -7.2]];
    for k in 0..4 {
        let (a, b) = (base_pts[k], base_pts[(k + 1) % 4]);
        s.face(&[a, b, apex], [7.4, 12.5, -4.8], &roof);
        // Thick 0.26 m snow cap + eave snow edge
        let sa = [a[0], a[1] + 0.26, a[2]];
        let sb = [b[0], b[1] + 0.26, b[2]];
        let sapex = [apex[0], apex[1] + 0.28, apex[2]];
        s.face(&[sa, sb, sapex], [7.4, 12.5, -4.8], &snow_cap);
        s.face(&[a, b, sb, sa], [7.4, 13.2, -4.8], &snow_cap);
        // Tower eave gutter
        s.limb([a[0], 13.02, a[2]], [b[0], 13.02, b[2]], [0.06; 2], &ALUMINIUM);
    }

    // ---- Front belfry frame mounted at the front gable peak ----
    s.block([-0.56, 6.95, 7.02], [-0.46, 7.64, 7.50], &IRON);
    s.block([0.46, 6.95, 7.02], [0.56, 7.64, 7.50], &IRON);
    s.block([-0.58, 7.56, 7.42], [0.58, 7.66, 7.52], &IRON);

    // Side windows along left wall (outward quads with warm dusk/night glow)
    for z in [-4.5f32, -1.5, 1.5, 4.5] {
        s.face(&[[-7.82, 2.60, z - 0.65], [-7.82, 2.60, z + 0.65], [-7.82, 4.10, z + 0.65], [-7.82, 4.10, z - 0.65]], [0.0, 3.3, z], &WHITE_STRIP);
        s.face(&[[-7.84, 2.72, z - 0.54], [-7.84, 2.72, z + 0.54], [-7.84, 3.98, z + 0.54], [-7.84, 3.98, z - 0.54]], [0.0, 3.3, z], &warm_glass);
    }

    // Red Alaskan fire hydrant beside the station apron + winter snow-marker whip
    s.block([8.4 - 0.14, 0.08, 8.2 - 0.14], [8.4 + 0.14, 0.84, 8.2 + 0.14], &RED_STRIP);
    s.block([8.4 - 0.24, 0.50, 8.2 - 0.08], [8.4 + 0.24, 0.62, 8.2 + 0.08], &RED_STRIP);
    if near {
        s.block([8.385, 0.84, 8.185], [8.415, 2.25, 8.215], &AMBER);
    }

    s
}

/// Brass station alarm bell (pivots from local origin at its yoke; swings when ringing).
pub fn bell() -> Solid {
    let mut s = Solid::default();
    // Cast bronze/brass flared bell hanging down along -Y (0..-0.65)
    let profile: [(f32, f32); 6] = [
        (-0.04, 0.08),
        (-0.14, 0.15),
        (-0.32, 0.21),
        (-0.48, 0.29),
        (-0.60, 0.36),
        (-0.66, 0.38),
    ];
    let sides = 12u32;
    let first = s.corners.len() as u32;
    for &(y, r) in &profile {
        for k in 0..sides {
            let (sn, cs) = (k as f32 / sides as f32 * core::f32::consts::TAU).sin_cos();
            s.corner([sn * r, y, cs * r], [sn, 0.25, cs], &BRASS, super::shape::Joint::Fixed);
        }
    }
    for j in 0..profile.len() as u32 - 1 {
        for k in 0..sides {
            let a = first + j * sides + k;
            let b = first + j * sides + (k + 1) % sides;
            s.indices.extend([a, b, a + sides, b, b + sides, a + sides]);
        }
    }
    // Iron clapper ball inside the mouth
    s.block([-0.06, -0.74, -0.06], [0.06, -0.58, 0.06], &IRON);
    s
}
