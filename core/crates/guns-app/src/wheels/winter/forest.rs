use super::{Mesh, V3, height, v3};
use guns_core::math::{TAU, cos, lerp, sin};

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        let mut s = seed ^ 0x9e37_79b9;
        s ^= s >> 16;
        s = s.wrapping_mul(0x7feb_352d);
        s ^= s >> 15;
        s = s.wrapping_mul(0x846c_a68b);
        s ^= s >> 16;
        Self(if s == 0 { 0x6d2b_79f5 } else { s })
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    fn f(&mut self) -> f64 {
        f64::from(self.next_u32()) * (1.0 / 4_294_967_296.0)
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lerp(lo, hi, self.f())
    }
}

fn safe_rgb(mut c: [f32; 3]) -> [f32; 3] {
    for ch in &mut c {
        *ch = ch.clamp(0.004, 0.99);
    }
    // Stay clear of alpine.wgsl's distant-ridge material trigger around rgb.r == 0.61.
    if (c[0] - 0.61).abs() < 0.004 {
        c[0] = if c[0] < 0.61 { 0.604 } else { 0.616 };
    }
    c
}

fn mix_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let u = t.clamp(0.0, 1.0);
    safe_rgb([
        a[0] + (b[0] - a[0]) * u,
        a[1] + (b[1] - a[1]) * u,
        a[2] + (b[2] - a[2]) * u,
    ])
}

fn tint_rgb(c: [f32; 3], k: f32) -> [f32; 3] {
    safe_rgb([c[0] * k, c[1] * k, c[2] * k])
}

struct Tree {
    x: f64,
    y0: f64,
    z: f64,
    h: f64,
    slope: f64,
    down: V3,
    lean_dir: V3,
    lean_mag: f64,
    creep: V3,
    crown_r: f64,
    skirt: f64,
    concave: f64,
    droop_mul: f64,
    snow_load: f64,
    flag_vec: V3,
    base_ang: f64,
    foliage_lo: [f32; 3],
    foliage_hi: [f32; 3],
    bark_col: [f32; 3],
}

impl Tree {
    fn new(x: f64, z: f64, h: f64, rng: &mut Rng) -> Self {
        let y0 = height(x, z);
        let gx = height(x + 0.5, z) - height(x - 0.5, z);
        let gz = height(x, z + 0.5) - height(x, z - 0.5);
        let slope = (gx * gx + gz * gz).sqrt();
        let down = if slope > 1e-4 { v3(-gx / slope, 0.0, -gz / slope) } else { V3::ZERO };

        // Three blended Alaska spruce archetypes: narrow black-spruce candle, broad Sitka/white, wind-flagged slope.
        let kind = rng.f();
        let (crown_r, skirt, concave, droop_mul, snow_load, flag_amp, lean_base) = if kind < 0.34 {
            (
                h * rng.range(0.165, 0.215),
                rng.range(0.075, 0.130),
                rng.range(-0.14, 0.08),
                rng.range(1.10, 1.38),
                rng.range(0.74, 1.00),
                rng.range(0.06, 0.15),
                rng.range(0.010, 0.028),
            )
        } else if kind < 0.74 {
            (
                h * rng.range(0.220, 0.285),
                rng.range(0.095, 0.155),
                rng.range(0.12, 0.34),
                rng.range(0.86, 1.14),
                rng.range(0.58, 0.92),
                rng.range(0.08, 0.18),
                rng.range(0.012, 0.032),
            )
        } else {
            (
                h * rng.range(0.190, 0.255),
                rng.range(0.135, 0.195),
                rng.range(0.02, 0.26),
                rng.range(0.95, 1.24),
                rng.range(0.50, 0.86),
                rng.range(0.16, 0.28),
                rng.range(0.024, 0.048),
            )
        };

        let lean_ang = rng.range(0.0, TAU);
        let lean_dir = v3(cos(lean_ang), 0.0, sin(lean_ang));
        let creep = down * (h * (slope * 0.045).min(0.045));

        let flag_ang = rng.range(0.0, TAU);
        let flag_raw = v3(cos(flag_ang), 0.0, sin(flag_ang));
        let flag_unit = (flag_raw + down * (slope * 0.7).min(0.6)).unit_or(flag_raw);
        let flag_vec = flag_unit * flag_amp;

        let species = rng.f() as f32;
        let foliage_lo = mix_rgb([0.015, 0.046, 0.050], [0.021, 0.052, 0.036], species);
        let foliage_hi = mix_rgb([0.036, 0.092, 0.086], [0.046, 0.096, 0.064], species);
        let bark_tint = rng.f() as f32;
        let bark_col = mix_rgb([0.082, 0.058, 0.048], [0.124, 0.082, 0.060], bark_tint);

        Self {
            x,
            y0,
            z,
            h,
            slope,
            down,
            lean_dir,
            lean_mag: h * lean_base,
            creep,
            crown_r,
            skirt,
            concave,
            droop_mul,
            snow_load,
            flag_vec,
            base_ang: rng.range(0.0, TAU),
            foliage_lo,
            foliage_hi,
            bark_col,
        }
    }

    fn spine(&self, t: f64) -> V3 {
        let u = 1.0 - t;
        let bend = self.lean_dir * (self.lean_mag * (0.55 * t + 0.45 * t * t));
        let pistol = self.creep * (1.0 - u * u);
        v3(self.x, self.y0 + self.h * t, self.z) + bend + pistol
    }

    fn radius_at(&self, t: f64) -> f64 {
        let span = (0.86 - self.skirt).max(0.25);
        let u = ((t - self.skirt) / span).clamp(0.0, 1.0);
        let lin = 1.0 - u;
        let profile = lerp(lin, lin * lin, self.concave).clamp(0.0, 1.05);
        // Subtle lower-skirt fullness transitioning smoothly into the upper spire.
        let skirt_swell = 1.0 + 0.10 * (u * (1.0 - u) * 4.0);
        self.crown_r * (0.15 + 0.85 * profile * skirt_swell)
    }

    fn foliage_col(&self, t: f64, sun_bias: f32) -> [f32; 3] {
        let u = ((t - self.skirt) / (1.0 - self.skirt).max(0.2)).clamp(0.0, 1.0) as f32;
        let base = mix_rgb(self.foliage_lo, self.foliage_hi, u);
        tint_rgb(base, 0.84 + 0.26 * u + 0.08 * sun_bias)
    }

    fn snow_col(&self, t: f64, sun_bias: f32) -> [f32; 3] {
        let u = ((t - self.skirt) / (1.0 - self.skirt).max(0.2)).clamp(0.0, 1.0) as f32;
        let shade = [0.51, 0.63, 0.77];
        let bright = [0.86, 0.91, 0.97];
        mix_rgb(shade, bright, (0.28 + 0.56 * u + 0.18 * sun_bias).clamp(0.0, 1.0))
    }
}

struct Bough {
    dir: V3,
    len: f64,
    half_w: f64,
    droop: f64,
    tent_drop: f64,
    snow_thick: f64,
    cover: f64,
    asym_w: f64,
    asym_l: f64,
    asym_d: f64,
    bend: f64,
    foliage: [f32; 3],
    snow: [f32; 3],
}

fn sun_xz() -> V3 {
    v3(-0.844,0.,0.314).unit()
}

fn trunk_near(m: &mut Mesh, t: &Tree, rng: &mut Rng) {
    let r_root = t.h * rng.range(0.032, 0.043);
    let r_top = t.h * 0.008;
    let sink = t.h * 0.05 + r_root * (1.2 + t.slope * 1.6);
    let base_c = v3(t.x, t.y0 - sink, t.z);
    let top_c = t.spine(0.80);
    let rot = t.base_ang;

    let mut bot = [V3::ZERO; 4];
    let mut top = [V3::ZERO; 4];
    for i in 0..4 {
        let a = rot + i as f64 * (TAU / 4.0);
        let radial = v3(cos(a), 0.0, sin(a));
        let flare = rng.range(0.92, 1.12);
        bot[i] = base_c + radial * (r_root * flare);
        top[i] = top_c + radial * r_top;
    }
    let shades = [0.84_f32, 1.06, 0.94, 0.78];
    for i in 0..4 {
        let n = (i + 1) % 4;
        let col = tint_rgb(t.bark_col, shades[i]);
        m.tri(bot[i], top[i], bot[n], col);
        m.tri(bot[n], top[i], top[n], tint_rgb(col, 1.08));
    }
}

fn trunk_far(m: &mut Mesh, t: &Tree) {
    let r_root = t.h * 0.038;
    let sink = t.h * 0.05 + r_root * (1.2 + t.slope * 1.6);
    let base_c = v3(t.x, t.y0 - sink, t.z);
    let apex = t.spine(0.72);
    let mut bot = [V3::ZERO; 3];
    for (i, slot) in bot.iter_mut().enumerate() {
        let a = t.base_ang + i as f64 * (TAU / 3.0);
        *slot = base_c + v3(cos(a), 0.0, sin(a)) * r_root;
    }
    let shades = [0.84_f32, 1.04, 0.92];
    for i in 0..3 {
        let n = (i + 1) % 3;
        m.tri(bot[i], apex, bot[n], tint_rgb(t.bark_col, shades[i]));
    }
}

fn bough_near(m: &mut Mesh, root: V3, b: &Bough, forked: bool) {
    let axis = (b.dir + V3::UP.cross(b.dir) * b.bend).unit_or(b.dir);
    let side = V3::UP.cross(axis);
    let tip = root + axis * b.len - V3::UP * b.droop;
    if !forked {
        // Short, young growth close to the leader. The snow and the two
        // exposed tips meet along the same folded edge.
        let collar = root.lerp(tip, 0.56) + V3::UP * b.snow_thick;
        let left = collar - side * b.half_w - V3::UP * b.tent_drop;
        let right = collar + side * b.half_w - V3::UP * (b.tent_drop * 0.65);
        let top = if b.cover > 0.57 { b.snow } else { b.foliage };
        m.tri(root, left, collar, top);
        m.tri(root, collar, right, b.foliage);
        m.tri(left, tip, collar, tint_rgb(b.foliage, 0.82));
        m.tri(collar, tip, right, b.foliage);
        return;
    }

    // A loaded ridge forks into two trailing sprays on each side. The
    // notches turn back towards the stem, leaving air between the tips.
    // The ridge is part of the branch, so no cap can float above it.
    let crest = root.lerp(tip, 0.46 + 0.34 * b.cover) + V3::UP * b.snow_thick;
    for sign in [-1., 1.] {
        let extension = sign * b.asym_l;
        let lag = b.tent_drop * (1. + sign * b.asym_d);
        let wing = side * (sign * b.half_w * (1. + sign * b.asym_w));
        let inner = root.lerp(tip, 0.43 + extension * 0.55) + wing * 0.49 - V3::UP * (lag * 0.34);
        let spur = root.lerp(tip, 0.58 + extension) + wing - V3::UP * lag;
        let outer = root.lerp(tip, 0.84 - extension * 0.55) + wing * 0.73 - V3::UP * (lag * 1.19);
        let notch = crest.lerp(outer, 0.40) + axis * (b.len * 0.062);
        let load = b.cover + sign * b.asym_w;
        let ridge = if load > 0.46 { b.snow } else { b.foliage };
        let drift = if load > 0.75 { tint_rgb(b.snow, 0.81) } else { b.foliage };
        let shade = tint_rgb(b.foliage, 0.74);
        // Keep the two flanks wound consistently against the sky.
        let mut face = |a, b, c, col| {
            if sign < 0. { m.tri(a, b, c, col); } else { m.tri(a, c, b, col); }
        };
        face(root, spur, inner, shade);
        face(root, inner, crest, ridge);
        face(crest, inner, outer, drift);
        face(crest, outer, notch, shade);
        face(crest, notch, tip, b.foliage);
    }
}

fn spire_crown(m: &mut Mesh, t: &Tree, rng: &mut Rng) {
    // The leader grows above the last branches. A ragged, narrow windward
    // seam replaces the old solid white cone.
    let apex = t.spine(1.0) + t.flag_vec * (0.09 * t.h);
    let mut rim = [V3::ZERO; 6];
    for (i, slot) in rim.iter_mut().enumerate() {
        let a = t.base_ang + i as f64 * TAU / 6. + rng.range(-0.21, 0.21);
        let dir = v3(cos(a), 0., sin(a));
        let end = if i % 2 == 0 { rng.range(0.78, 0.85) } else { rng.range(0.86, 0.92) };
        let reach = t.radius_at(end) * rng.range(0.73, 1.16) * (1. + dir.dot(t.flag_vec));
        *slot = t.spine(end) + dir * reach;
    }
    for i in 0..6 {
        let a = rim[i];
        let b = rim[(i + 1) % 6];
        let dir = (a + b - apex * 2.).flat().unit_or(V3::RIGHT);
        let bias = dir.dot(sun_xz()) as f32;
        let col = if i % 2 == 0 && dir.dot(t.flag_vec) > -0.035 {
            t.snow_col(0.94, bias)
        } else {
            t.foliage_col(0.91, bias)
        };
        m.tri(a, apex, b, col);
    }
}

const VARIANTS:u32=16;

// The ground shade is baked once per mountain, including the distant stands.
pub(super) fn plant(m:&mut Mesh,p:V3,h:f64,seed:u32)->f64 {
    let mut rng=Rng::new(seed);
    let variant=rng.next_u32()%VARIANTS;
    let angle=rng.range(0.,TAU);
    let width=rng.range(0.84,1.15);
    m.plant(variant as usize,p,h,angle,width);
    h*0.21*width
}

pub(super) fn crowns(m: &mut Mesh) {
    for i in 0..VARIANTS {
        let (core, detail) = crown(i);
        m.crown(core, detail);
    }
}

fn crown(i: u32) -> (Mesh, Mesh) {
    let mut rng = Rng::new(i);
    let mut t = Tree::new(0., 0., 1., &mut rng);
    t.y0 = 0.;
    let mut core = Mesh::default();
    trunk_far(&mut core, &t);
    // The heart remains visible between close sprays and expands into the
    // whole silhouette at distance. Stagger both the rim and its snow line.
    let sun = sun_xz();
    for tier in 0..5 {
        let u = tier as f64 / 5.;
        let base = lerp(t.skirt + 0.055, 0.90, u) + rng.range(-0.024, 0.024);
        let apex_t = if tier == 4 { 1. } else { base + rng.range(0.236, 0.305) };
        let apex = t.spine(apex_t) + t.flag_vec * (0.09 * apex_t);
        let twist = t.base_ang + tier as f64 * 2.4 + rng.range(-0.35, 0.35);
        let mut edge = [V3::ZERO; 8];
        for (k, point) in edge.iter_mut().enumerate() {
            let a = twist + k as f64 * TAU / 8. + rng.range(-0.20, 0.20);
            let dir = v3(cos(a), 0., sin(a));
            let tip = k % 2 == 0;
            let reach = if tip { rng.range(0.83, 1.13) } else { rng.range(0.44, 0.64) };
            let drop = if tip { rng.range(0.007, 0.099) } else { rng.range(-0.071, -0.011) };
            let exposure = dir.dot(t.flag_vec);
            let station = (base - drop - exposure * 0.11).clamp(0.025, 0.95);
            *point = t.spine(station) + dir * (t.radius_at(station) * reach * (1. + exposure));
        }

        // A pair of faces shares each loaded rib. Split its edge once
        // instead of layering a second cone over the needles. Wind-scoured
        // ribs remain dark all the way to the tip.
        let mut ribs = [0, 2, 4, 6].map(|k| {
            let dir = (edge[k] - apex).flat().unit_or(V3::RIGHT);
            let load = t.snow_load + dir.dot(t.flag_vec) + rng.range(-0.23, 0.16);
            (k, dir, load)
        });
        ribs.sort_unstable_by(|a, b| b.2.total_cmp(&a.2));
        let snowy = (1. + (t.snow_load - 0.5) * 6.).min(3.) as usize;
        for (rank, (k, dir, load)) in ribs.into_iter().enumerate() {
            let tip = edge[k];
            // Each bough grows from the spine at a different height. Keep
            // the leader and the shared snow fold, but open a notch between
            // the neighbouring branches instead of joining them into a cone.
            let stagger = match k { 0 => 0., 2 => 0.27, 4 => 0.11, _ => 0.36 };
            let joint = t.spine(lerp(apex_t, base, stagger)) + t.flag_vec * (0.09 * apex_t);
            let fold = joint.lerp(tip, (0.24 + load * 0.36).min(0.75)) + V3::UP * 0.009;
            for n in [(k + 7) % 8, (k + 1) % 8] {
                let bias = dir.dot(sun) as f32 + rng.range(-0.16, 0.16) as f32;
                let green = t.foliage_col(base, bias);
                let shoulder = edge[n].lerp(tip, 0.12 + 0.25 * stagger);
                let mut face = |a, b, col| {
                    if n == (k + 1) % 8 { core.tri(a, b, shoulder, col); }
                    else { core.tri(b, a, shoulder, col); }
                };
                if rank < snowy {
                    face(tip, fold, green);
                    face(fold, joint, t.snow_col(base, bias));
                } else {
                    face(tip, joint, green);
                }
            }
        }
    }
    let mut detail = Mesh::default();
    branches(&mut detail, &t, &mut rng);
    (core, detail)
}

fn branches(m: &mut Mesh, t: &Tree, rng: &mut Rng) {
    trunk_near(m, t, rng);
    let whorls = [
        (0.21, 10, 0.38, true), (0.30, 9, 0.42, true), (0.40, 8, 0.41, true),
        (0.49, 8, 0.42, true), (0.59, 8, 0.40, true), (0.67, 7, 0.43, true),
        (0.75, 6, 0.50, true), (0.82, 5, 0.48, false), (0.90, 4, 0.50, false),
    ];

    let sun = sun_xz();
    let mut twist = t.base_ang;
    for (ti, &(frac, count, width_ratio, forked)) in whorls.iter().enumerate() {
        let step = TAU / count as f64;
        let tier = frac + (t.skirt - 0.13) * (1. - frac) + rng.range(-0.019, 0.019);
        for bi in 0..count {
            let a = twist + (bi as f64 + rng.range(-0.28, 0.28)) * step;
            let dir = v3(cos(a), 0., sin(a));
            let exposure = dir.dot(t.flag_vec);
            let snag = if ti > 0 && ti < 5 && rng.f() < 0.12 { 0.58 } else { 1. };
            let slope_lift = if ti == 0 {
                (-dir.dot(t.down) * t.slope * 0.045).clamp(-0.028, 0.036)
            } else {
                0.
            };
            let level = (tier + rng.range(-0.042, 0.042) + slope_lift).clamp(0.09, 0.935);
            let len = t.radius_at(level) * rng.range(0.75, 1.23) * (1. + exposure) * snag;
            // Longer, leeward branches hold more powder and bow lower.
            let cover = (t.snow_load + exposure + rng.range(-0.36, 0.17)).clamp(0.1, 1.);
            let sag = (0.19 + 0.33 * cover + 0.11 * (1. - level)) * t.droop_mul;
            let bias = dir.dot(sun) as f32;
            let b = Bough {
                dir,
                len,
                half_w: len * width_ratio * rng.range(0.83, 1.20),
                droop: (len * sag * rng.range(0.78, 1.27)).min(t.h * level * 0.90),
                tent_drop: len * (0.11 + 0.10 * cover) * rng.range(0.8, 1.26),
                snow_thick: len * (0.045 + 0.064 * cover),
                cover,
                asym_w: rng.range(-0.24, 0.24),
                asym_l: rng.range(-0.11, 0.11),
                asym_d: rng.range(-0.28, 0.28),
                bend: rng.range(-0.15, 0.15) + V3::UP.cross(dir).dot(t.flag_vec) * 0.68,
                foliage: t.foliage_col(level, bias),
                snow: t.snow_col(level, bias),
            };
            bough_near(m, t.spine(level), &b, forked);
        }
        twist += 2.399_963 + rng.range(-0.30, 0.30);
    }
    spire_crown(m, t, rng);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distant_boughs_keep_the_leader_without_forming_a_single_pyramid() {
        for i in 0..VARIANTS {
            let (core, _) = crown(i);
            let vertices = core.streams()[0];
            // At a distance the packed mesh is all that survives. A rib
            // has two sides, or four faces at a snow fold. Adjacent ribs
            // sharing their full height made an unbroken ring of triangles.
            for v in vertices {
                let meeting = vertices.iter().filter(|other| v[0] == other[0]).count();
                assert!(meeting <= 4, "spruce {i} joins {meeting} faces at {:?}", v[0]);
            }
            let top = vertices.iter().map(|v| v[0][1]).fold(0_f32, f32::max);
            assert!((top - 1.).abs() < 0.0001, "spruce {i} height {top}");
        }
    }

    #[test]
    fn spruce_caps_share_an_edge_with_needles_at_both_distances() {
        for i in 0..VARIANTS {
            let (core, detail) = crown(i);
            for (mesh, budget) in [(core, 73), (detail, 610)] {
                let vertices = mesh.streams()[0];
                assert!(vertices.len() <= budget * 3, "spruce {i} exceeded {budget} faces");
                // Compare the actual packed positions. A displaced snow
                // sheet can appear attached from above but float in profile.
                let mut caps = 0;
                let (faces, remaining) = vertices.as_chunks::<3>();
                assert!(remaining.is_empty());
                for cap in faces.iter().filter(|f| f[0][2][0] > 0.3) {
                    caps += 1;
                    let attached = faces.iter().any(|face| {
                        face[0][2][0] < 0.1
                            && cap.iter().filter(|p| face.iter().any(|q| p[0] == q[0])).count() >= 2
                    });
                    assert!(attached, "detached snow on spruce {i}");
                }
                assert!(caps > 0, "spruce {i} lost all snow");
            }
        }
    }
}
