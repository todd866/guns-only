//! Deciduous trees and bushes built from baked fine-leaf 3D twig sheets, tileable furrowed/birch
//! bark strips, and 8-side + overhead distant impostors.
//!
//! Never a ball and never cut paper: every close crown is built from 10 to 18 asymmetric clumps of
//! varied size carried on real forking bark-textured limbs, starting at a third of tree height or
//! lower (and lower still on young meadow birches). Smaller tightly-cut twig cards are mixed in 3D
//! pitch, yaw, and roll so no two lie flat on each other, and every vertex darkens by its depth
//! inside the whole crown and its height below the top while taking its broad shading normal from
//! the whole crown's shape.

use super::bake::{chance, hash};
use super::kit::{Corner, Kit};

/// Broadleaf twig card sampling Layer 1 (`leaf_color`, `leaf_detail`, `leaf_winter`).
/// Red packs `tile(3) | turn_zone(2) | marcescent(1) | pale_bark(1) | card_warm(1)`.
/// Keep in step with `scenery.wgsl`.
pub(super) const LEAF_TWIG: i8 = 26;
/// Distant broadleaf impostor (8 side views + overhead views) sampling Layer 1.
/// Red packs `species(2) | view(3) | overhead(1) | marcescent(1) | pale_bark(1)`.
/// Keep in step with `scenery.wgsl`.
pub(super) const LEAF_IMPOSTOR: i8 = 27;
/// Broadleaf trunk and limb bark sampling the tileable bark strips in Layer 1 (`(5,3)` furrowed, `(7,3)` birch).
/// Red packs `is_birch(1) | base_dark(4) | is_oak(1) | scale_hi(2)`.
/// Keep in step with `scenery.wgsl`.
pub(super) const LEAF_BARK: i8 = 28;

// Baked broadleaf twig tile IDs in Layer 1 (tools/workshop/trees/bake_broadleaf.py).
const TILE_SIDE_COTTONWOOD: u8 = 0;
const TILE_SIDE_OAK: u8 = 1;
const TILE_SIDE_BIRCH: u8 = 2;
const TILE_SIDE_BUSH: u8 = 3;
const TILE_TOP_BROAD: u8 = 4;
const TILE_TOP_AIRY: u8 = 5;

// Baked broadleaf impostor species rows in Layer 1 (tools/workshop/trees/bake_broadleaf_impostors.py).
const SP_COTTONWOOD: u8 = 0;
const SP_OAK: u8 = 1;
const SP_BIRCH: u8 = 2;
const SP_BUSH: u8 = 3;

/// Architectural species archetype for broadleaf trees and bushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// Tall and broad with a split ascending stem and 14-18 clumps beginning below a third of height.
    Cottonwood,
    /// Low and wide with gnarled crooked spreading limbs, deep sub-crown crevices, and a flat underside.
    Oak,
    /// Slender graceful white-barked tree with dark horizontal bands and airy drooping branch curtains.
    Birch,
    /// Spreading riverbank tree with arching limbs and hanging curtains.
    Willow,
    /// Young meadow birch with a full low-starting tapered lacy crown clothing its slender white stem.
    Sapling,
    /// Several woody stems fanning from one root into irregular low airy clumps.
    Bush,
}

impl Kind {
    pub(super) fn of_name(name: &str) -> Option<Kind> {
        if name.starts_with("beech") || name.starts_with("poplar") {
            Some(Kind::Cottonwood)
        } else if name.starts_with("oak") {
            Some(Kind::Oak)
        } else if name == "birch_b" {
            Some(Kind::Sapling)
        } else if name.starts_with("birch") {
            Some(Kind::Birch)
        } else if name.starts_with("willow") {
            Some(Kind::Willow)
        } else if name.starts_with("bush") {
            Some(Kind::Bush)
        } else {
            None
        }
    }

    fn side_tile(self) -> u8 {
        match self {
            Kind::Cottonwood => TILE_SIDE_COTTONWOOD,
            Kind::Oak => TILE_SIDE_OAK,
            Kind::Birch | Kind::Willow => TILE_SIDE_BIRCH,
            Kind::Sapling => TILE_SIDE_BIRCH,
            Kind::Bush => TILE_SIDE_BUSH,
        }
    }

    fn top_tile(self) -> u8 {
        match self {
            Kind::Cottonwood | Kind::Oak => TILE_TOP_BROAD,
            Kind::Birch | Kind::Willow | Kind::Sapling | Kind::Bush => TILE_TOP_AIRY,
        }
    }

    fn impostor_species(self) -> u8 {
        match self {
            Kind::Cottonwood => SP_COTTONWOOD,
            Kind::Oak | Kind::Willow => SP_OAK,
            Kind::Birch | Kind::Sapling => SP_BIRCH,
            Kind::Bush => SP_BUSH,
        }
    }

    fn marcescent(self) -> bool {
        matches!(self, Kind::Oak)
    }

    fn pale_bark(self) -> bool {
        matches!(self, Kind::Birch | Kind::Sapling)
    }

    fn dark_oak_bark(self) -> bool {
        matches!(self, Kind::Oak | Kind::Bush)
    }
}

fn pack_twig(tile: u8, turn_zone: u8, marcescent: bool, pale_bark: bool, card_warm: bool) -> u8 {
    (tile & 7)
        | ((turn_zone & 3) << 3)
        | (u8::from(marcescent) << 5)
        | (u8::from(pale_bark) << 6)
        | (u8::from(card_warm) << 7)
}

fn pack_impostor(species: u8, view: u8, overhead: bool, marcescent: bool, pale_bark: bool) -> u8 {
    (species & 3)
        | ((view & 7) << 2)
        | (u8::from(overhead) << 5)
        | (u8::from(marcescent) << 6)
        | (u8::from(pale_bark) << 7)
}

fn pack_bark(is_birch: bool, base_dark: u8, is_oak: bool, scale_band: u8) -> u8 {
    u8::from(is_birch)
        | ((base_dark.min(15)) << 1)
        | (u8::from(is_oak) << 5)
        | ((scale_band & 3) << 6)
}

fn norm_i8(v: [f32; 3]) -> [i8; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    [(v[0] / l * 127.0) as i8, (v[1] / l * 127.0) as i8, (v[2] / l * 127.0) as i8]
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub3(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn unit3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    [v[0] / l, v[1] / l, v[2] / l]
}

struct Clump {
    center: [f32; 3],
    radius: f32,
    height_frac: f32,
    droop: bool,
    outer: bool,
}

/// Whole-crown ellipsoidal reference used to darken every card vertex by interior depth and height.
struct CrownShape {
    mid: [f32; 3],
    base_y: f32,
    top_y: f32,
    rx: f32,
    ry: f32,
}

impl CrownShape {
    fn normal_and_open(&self, at: [f32; 3], clump_mid: [f32; 3], card_luma: f32, is_top: bool) -> ([i8; 3], u8) {
        let dx = (at[0] - self.mid[0]) / self.rx.max(0.5);
        let dy = (at[1] - self.mid[1]) / self.ry.max(0.5);
        let dz = (at[2] - self.mid[2]) / self.rx.max(0.5);
        // Dominant whole-crown outward normal blended subtly with individual clump bulge.
        let wn = unit3([dx, dy * 1.12 + if is_top { 0.28 } else { 0.14 }, dz]);
        let ln = unit3(sub3(at, clump_mid));
        let n = norm_i8([
            wn[0] * 0.78 + ln[0] * 0.22,
            wn[1] * 0.78 + ln[1] * 0.22,
            wn[2] * 0.78 + ln[2] * 0.22,
        ]);
        // True 3D depth inside the whole crown (0 at dark core, 1 at outer shell) + height below top.
        let shell = (dx * dx + dy * dy + dz * dz).sqrt();
        let shell_f = ((shell - 0.16) / 0.90).clamp(0.0, 1.0);
        let h_norm = ((at[1] - self.base_y) / (self.top_y - self.base_y).max(0.5)).clamp(0.0, 1.0);
        let h_curve = h_norm.powf(0.88);
        let base_open = if is_top {
            0.22 + 0.42 * shell_f + 0.36 * h_curve
        } else {
            0.12 + 0.50 * shell_f + 0.38 * h_curve
        };
        (n, byte((base_open * card_luma).clamp(0.09, 1.0)))
    }
}

impl Kit {
    /// Build close, middle, and far tiers for a deciduous tree or bush, returning `(spans, low, high)`.
    pub(super) fn broadleaf(
        &mut self,
        name: &str,
        kind: Kind,
        low: [f32; 3],
        high: [f32; 3],
        rich: bool,
    ) -> ([(u32, u32); super::kit::VERSIONS], [f32; 3], [f32; 3]) {
        let tall = high[1].max(1.8);
        let raw_spread = ((high[0] - low[0]) + (high[2] - low[2])) * 0.25;
        let spread = match kind {
            Kind::Cottonwood if name.starts_with("poplar") => (tall * 0.48).max(raw_spread),
            Kind::Cottonwood => raw_spread.clamp(tall * 0.44, tall * 0.54),
            Kind::Oak => raw_spread.clamp(tall * 0.58, tall * 0.72),
            Kind::Birch => raw_spread.clamp(tall * 0.36, tall * 0.44),
            Kind::Willow => raw_spread.clamp(tall * 0.56, tall * 0.74),
            // Young meadow birch: full tapered lacy crown, never a bare stick with a top tuft.
            Kind::Sapling => (tall * 0.35).max(2.4),
            Kind::Bush => raw_spread.clamp(tall * 0.88, tall * 1.24),
        };
        let salt = name.bytes().fold(313_i32, |h, b| h.wrapping_mul(37).wrapping_add(i32::from(b)));

        let close = self.broadleaf_close(kind, tall, spread, salt, rich);

        // Normalize positive heights to match canonical item height so bounds and tests stay exact.
        let mut max_y = 0.0_f32;
        for &idx in &self.indices[close.0 as usize..(close.0 + close.1) as usize] {
            max_y = max_y.max(self.corners[idx as usize].at[1]);
        }
        if max_y > 0.5 && (max_y - tall).abs() > tall * 0.02 {
            let sy = tall / max_y;
            let start_v = self.indices[close.0 as usize..(close.0 + close.1) as usize]
                .iter()
                .copied()
                .min()
                .unwrap_or(0) as usize;
            let end_v = self.indices[close.0 as usize..(close.0 + close.1) as usize]
                .iter()
                .copied()
                .max()
                .map_or(0, |m| m as usize + 1);
            for c in &mut self.corners[start_v..end_v] {
                if c.at[1] > 0.0 {
                    c.at[1] *= sy;
                }
            }
        }

        // Measure actual close bounds so middle & far impostors register seamlessly with zero jump.
        let (mut m_low, mut m_high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for &idx in &self.indices[close.0 as usize..(close.0 + close.1) as usize] {
            let p = self.corners[idx as usize].at;
            for k in 0..3 {
                m_low[k] = m_low[k].min(p[k]);
                m_high[k] = m_high[k].max(p[k]);
            }
        }
        m_low[1] = m_low[1].min(0.0);
        let middle = self.broadleaf_impostor(kind, m_low, m_high, true, rich);
        let far = self.broadleaf_impostor(kind, m_low, m_high, false, rich);
        ([close, middle, far], m_low, m_high)
    }

    fn broadleaf_close(&mut self, kind: Kind, tall: f32, spread: f32, salt: i32, rich: bool) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let pick = |a: i32, k: u32| chance(hash(salt + a * 17, k as i32 * 29, 503 + k));

        let wind_ang = pick(0, 1) * core::f32::consts::TAU;
        let (ws, wc) = wind_ang.sin_cos();
        let is_birch = kind.pale_bark();
        let is_oak = kind.dark_oak_bark();

        // Real crowns start at a third of tree height or lower (young birches & oaks even lower!).
        let crown_base = match kind {
            Kind::Cottonwood => tall * 0.27,
            Kind::Oak => tall * 0.23,
            Kind::Birch => tall * 0.22,
            Kind::Willow => tall * 0.22,
            Kind::Sapling => tall * 0.17,
            Kind::Bush => tall * 0.14,
        };
        let crown = CrownShape {
            mid: [0.0, 0.50 * (crown_base + tall), 0.0],
            base_y: crown_base,
            top_y: tall,
            rx: spread * 1.04,
            ry: (tall - crown_base) * 0.52,
        };
        let mut clumps = Vec::with_capacity(20);

        if kind == Kind::Bush {
            let n_stems: i32 = if rich { 7 } else { 6 };
            for i in 0..n_stems {
                let ang = core::f32::consts::TAU * i as f32 / n_stems as f32 + (pick(i + 1, 2) - 0.5) * 0.55;
                let (sa, ca) = ang.sin_cos();
                let wind_dot = sa * ws + ca * wc;
                let thin = 1.0 - 0.20 * wind_dot.max(0.0);
                let reach = spread * (0.46 + 0.42 * pick(i + 1, 3)) * thin;
                let h_tip = tall * (0.54 + 0.36 * pick(i + 1, 4));
                let p0 = [sa * 0.08, -0.16, ca * 0.08];
                let p1 = [sa * reach * 0.46, h_tip * 0.46, ca * reach * 0.46];
                let p2 = [sa * reach * 0.84, h_tip * 0.82, ca * reach * 0.84];
                self.bark_tube(&[p0, p1, p2], &[0.055, 0.036, 0.014], 4, is_birch, is_oak, 2, tall, crown_base);
                let r = spread * (0.28 + 0.12 * pick(i + 1, 5)) * thin;
                let hf = (h_tip / tall).clamp(0.0, 1.0);
                clumps.push(Clump {
                    center: [sa * reach * 0.72, h_tip * 0.78, ca * reach * 0.72],
                    radius: r,
                    height_frac: hf,
                    droop: false,
                    outer: true,
                });
                if rich && i % 2 == 0 {
                    clumps.push(Clump {
                        center: [sa * reach * 0.42, h_tip * 0.52, ca * reach * 0.42],
                        radius: r * 0.82,
                        height_frac: hf * 0.7,
                        droop: false,
                        outer: false,
                    });
                }
            }
            let top_ang = wind_ang + 2.2;
            let (ts, tc) = top_ang.sin_cos();
            clumps.push(Clump {
                center: [ts * spread * 0.18, tall * 0.78, tc * spread * 0.18],
                radius: spread * 0.32,
                height_frac: 0.96,
                droop: false,
                outer: true,
            });
            clumps.push(Clump {
                center: [-ts * spread * 0.24, tall * 0.64, -tc * spread * 0.24],
                radius: spread * 0.30,
                height_frac: 0.80,
                droop: false,
                outer: true,
            });
        } else {
            let lean_x = (pick(1, 1) - 0.5) * tall * match kind {
                Kind::Birch | Kind::Sapling => 0.075,
                Kind::Oak => 0.055,
                _ => 0.042,
            };
            let lean_z = (pick(1, 2) - 0.5) * tall * match kind {
                Kind::Birch | Kind::Sapling => 0.075,
                Kind::Oak => 0.055,
                _ => 0.042,
            };
            let r_base = tall * match kind {
                Kind::Oak => 0.029,
                Kind::Cottonwood => 0.025,
                Kind::Willow => 0.024,
                Kind::Birch => 0.0155,
                Kind::Sapling => 0.0125,
                Kind::Bush => 0.012,
            };
            let stem_top = tall * match kind {
                Kind::Oak => 0.54,
                Kind::Willow => 0.50,
                Kind::Cottonwood => 0.66,
                Kind::Birch => 0.78,
                Kind::Sapling => 0.84,
                Kind::Bush => 0.50,
            };
            let trunk_sides = if rich { 7 } else { 5 };
            let mut t_pts = [[0.0_f32; 3]; 6];
            let mut t_rads = [0.0_f32; 6];
            for k in 0..6 {
                let u = k as f32 / 5.0;
                let y = -0.28 + (stem_top + 0.28) * u;
                let sway = tall * 0.022 * (u * 4.2 + salt as f32 * 0.1).sin() * u;
                t_pts[k] = [lean_x * u + sway, y, lean_z * u - sway * 0.5];
                // Taper cleanly to a fine tip at the top so no blunt cut-off cylinder pokes through the crown.
                t_rads[k] = r_base * if k == 0 { 1.30 } else if k == 5 { 0.08 } else { (1.0 - 0.76 * u).max(0.16) };
            }
            self.bark_tube(&t_pts, &t_rads, trunk_sides, is_birch, is_oak, 0, tall, crown_base);

            let sample_trunk = |u: f32| -> ([f32; 3], f32) {
                let f = u.clamp(0.0, 1.0) * 5.0;
                let i0 = (f as usize).min(4);
                let fr = f - i0 as f32;
                let p = core::array::from_fn(|k| t_pts[i0][k] * (1.0 - fr) + t_pts[i0 + 1][k] * fr);
                let r = t_rads[i0] * (1.0 - fr) + t_rads[i0 + 1] * fr;
                (p, r)
            };

            // Ascending split main leaders on cottonwood, oak, willow, and twin-stemmed meadow saplings —
            // every split leader carries real foliage clumps at its tip so no bare dead poles ever stick out!
            if matches!(kind, Kind::Cottonwood | Kind::Oak | Kind::Willow) {
                let n_leaders = if kind == Kind::Cottonwood { 2 } else { 1 };
                for li in 0..n_leaders {
                    let u_sp = if li == 0 { 0.44 } else { 0.58 };
                    let (sp0, sr) = sample_trunk(u_sp);
                    let ang_sp = wind_ang + 1.65 + li as f32 * 2.55;
                    let (ss, sc) = ang_sp.sin_cos();
                    let out_sp = spread * if kind == Kind::Oak { 0.34 } else { 0.28 };
                    let sp1 = [sp0[0] + ss * out_sp * 0.65, sp0[1] + tall * 0.16, sp0[2] + sc * out_sp * 0.65];
                    let sp_end = [sp1[0] + ss * out_sp * 0.55, (sp1[1] + tall * 0.17).min(tall * 0.80), sp1[2] + sc * out_sp * 0.55];
                    let sp_tip = add3(sp1, scale3(sub3(sp_end, sp1), 0.56));
                    self.bark_tube(&[sp0, sp1, sp_tip], &[sr * 0.68, sr * 0.38, sr * 0.06], if rich { 4 } else { 3 }, is_birch, is_oak, 1, tall, crown_base);
                    let sp_hf = ((sp_end[1] - crown_base) / (tall - crown_base).max(1.0)).clamp(0.0, 1.0);
                    clumps.push(Clump {
                        center: sp_end,
                        radius: spread * 0.36,
                        height_frac: sp_hf,
                        droop: kind == Kind::Willow,
                        outer: true,
                    });
                }
            } else if kind == Kind::Sapling && pick(2, 7) > 0.38 {
                let (sp0, sr) = sample_trunk(0.28);
                let (ss, sc) = (wind_ang + 1.9).sin_cos();
                let sp1 = [sp0[0] + ss * spread * 0.26, sp0[1] + tall * 0.20, sp0[2] + sc * spread * 0.26];
                let sp_end = [sp1[0] + ss * spread * 0.16, (sp1[1] + tall * 0.22).min(tall * 0.76), sp1[2] + sc * spread * 0.16];
                let sp_tip = add3(sp1, scale3(sub3(sp_end, sp1), 0.74));
                self.bark_tube(&[sp0, sp1, sp_tip], &[sr * 0.62, sr * 0.38, sr * 0.12], if rich { 4 } else { 3 }, is_birch, is_oak, 2, tall, crown_base);
                let sp_hf = ((sp_end[1] - crown_base) / (tall - crown_base).max(1.0)).clamp(0.0, 1.0);
                clumps.push(Clump {
                    center: sp_end,
                    radius: spread * 0.38,
                    height_frac: sp_hf,
                    droop: true,
                    outer: true,
                });
            }

            // Real branching crowns with 12 to 18 clumps of varied size on forking limbs!
            let n_primary: i32 = match (kind, rich) {
                (Kind::Cottonwood, true) => 10,
                (Kind::Cottonwood, false) => 8,
                (Kind::Oak, true) => 9,
                (Kind::Oak, false) => 7,
                (Kind::Birch, true) => 10,
                (Kind::Birch, false) => 8,
                (Kind::Willow, true) => 9,
                (Kind::Willow, false) => 7,
                (Kind::Sapling, true) => 9,
                (Kind::Sapling, false) => 7,
                (Kind::Bush, _) => 6,
            };
            let limb_sides = if rich { 4 } else { 3 };

            for li in 0..n_primary {
                let is_top = li >= n_primary - 2;
                let u_att = if is_top {
                    0.84 + 0.12 * (li - (n_primary - 2)) as f32
                } else {
                    // Attach limbs strictly at or above crown_base so no bare lower limbs protrude below foliage!
                    let u0 = ((crown_base * 0.96) / stem_top.max(1.0)).clamp(0.24, 0.48);
                    u0 + (0.84 - u0) * (li as f32 / (n_primary - 3).max(1) as f32)
                };
                let (att, att_r) = sample_trunk(u_att);
                let ang = li as f32 * 2.399963 + (pick(li + 10, 1) - 0.5) * 0.42;
                let (sa, ca) = ang.sin_cos();
                let wind_dot = sa * ws + ca * wc;
                let thin = 1.0 - 0.22 * wind_dot.max(0.0);

                // Taper silhouette envelope: saplings & birches widest lower-middle, cottonwoods broad from 1/3 height!
                let height_env = match kind {
                    Kind::Sapling => (1.08 - 0.58 * u_att).clamp(0.36, 1.10),
                    Kind::Birch => (1.10 - 0.46 * u_att).clamp(0.42, 1.12),
                    Kind::Cottonwood => (0.90 + 0.28 * (u_att * core::f32::consts::PI).sin()).clamp(0.66, 1.16),
                    _ => (0.96 + 0.20 * (u_att * core::f32::consts::PI).sin()).clamp(0.64, 1.14),
                };

                if is_top {
                    let is_peak = li == n_primary - 1;
                    let off = spread * if is_peak { 0.12 } else { 0.30 } * thin;
                    let y_end = tall * if is_peak { 0.87 } else { 0.78 };
                    let end = [att[0] + sa * off, y_end, att[2] + ca * off];
                    let tip = add3(att, scale3(sub3(end, att), 0.68));
                    let mid = [
                        0.50 * (att[0] + tip[0]) + sa * off * 0.22,
                        0.50 * (att[1] + tip[1]) + tall * 0.03,
                        0.50 * (att[2] + tip[2]) + ca * off * 0.22,
                    ];
                    let lr = att_r * 0.52;
                    self.bark_tube(&[att, mid, tip], &[lr, lr * 0.46, lr * 0.10], limb_sides, is_birch, is_oak, 2, tall, crown_base);
                    let cr = spread * match kind {
                        Kind::Oak => 0.36,
                        Kind::Birch | Kind::Sapling => 0.44,
                        _ => 0.39,
                    } * (0.86 + 0.26 * pick(li + 10, 2));
                    clumps.push(Clump {
                        center: end,
                        radius: cr,
                        height_frac: if is_peak { 0.98 } else { 0.84 },
                        droop: matches!(kind, Kind::Birch | Kind::Willow),
                        outer: true,
                    });
                    // Secondary flanking upper twig clump so the top outline is feathery and filled with twigs
                    let f_ang = ang + 1.55;
                    let (fs, fc) = f_ang.sin_cos();
                    let f_off = spread * if is_peak { 0.24 } else { 0.38 } * thin;
                    clumps.push(Clump {
                        center: [att[0] + fs * f_off, (y_end - tall * 0.05).max(crown_base + 1.0), att[2] + fc * f_off],
                        radius: cr * 0.88,
                        height_frac: if is_peak { 0.90 } else { 0.76 },
                        droop: matches!(kind, Kind::Birch | Kind::Willow),
                        outer: true,
                    });
                } else {
                    let reach_base = match kind {
                        Kind::Oak => 0.56,
                        Kind::Willow => 0.54,
                        Kind::Cottonwood => 0.52,
                        Kind::Birch => 0.48,
                        Kind::Sapling => 0.44,
                        Kind::Bush => 0.50,
                    };
                    let reach = spread * reach_base * height_env * (0.74 + 0.40 * pick(li + 10, 2)) * thin;
                    let y_rise = tall * match kind {
                        Kind::Oak => 0.13,
                        Kind::Birch => 0.11,
                        Kind::Sapling => 0.11,
                        Kind::Willow => 0.14,
                        Kind::Cottonwood => 0.16,
                        Kind::Bush => 0.15,
                    } + (pick(li + 10, 3) - 0.5) * tall * 0.05;
                    let y_end = (att[1] + y_rise).clamp(crown_base + tall * 0.03, tall * 0.84);
                    let end = [att[0] + sa * reach, y_end, att[2] + ca * reach];
                    // Limb terminates well inboard (60%) inside its foliage clump so no bare sticks poke out!
                    let tip = add3(att, scale3(sub3(end, att), 0.60));
                    let crook = (pick(li + 10, 5) - 0.5) * reach * 0.22;
                    let arch = match kind {
                        Kind::Oak => -tall * 0.008,
                        Kind::Willow => tall * 0.045,
                        _ => tall * 0.025,
                    };
                    let mid1 = [
                        att[0] + (tip[0] - att[0]) * 0.45 + ca * crook,
                        att[1] + (tip[1] - att[1]) * 0.45 + arch * 0.6,
                        att[2] + (tip[2] - att[2]) * 0.45 - sa * crook,
                    ];
                    let mid2 = [
                        att[0] + (tip[0] - att[0]) * 0.78 - ca * crook * 0.5,
                        att[1] + (tip[1] - att[1]) * 0.78 + arch,
                        att[2] + (tip[2] - att[2]) * 0.78 + sa * crook * 0.5,
                    ];
                    let lr = att_r * 0.46;
                    self.bark_tube(&[att, mid1, mid2, tip], &[lr, lr * 0.56, lr * 0.30, lr * 0.09], limb_sides, is_birch, is_oak, 1, tall, crown_base);

                    let cr = spread * match kind {
                        Kind::Oak => 0.38,
                        Kind::Birch => 0.45,
                        Kind::Sapling => 0.48,
                        Kind::Willow => 0.40,
                        _ => 0.39,
                    } * (0.80 + 0.34 * pick(li + 10, 4)) * thin;
                    let hf = ((y_end - crown_base) / (tall - crown_base).max(1.0)).clamp(0.0, 1.0);
                    clumps.push(Clump {
                        center: end,
                        radius: cr,
                        height_frac: hf,
                        droop: matches!(kind, Kind::Birch | Kind::Willow),
                        outer: true,
                    });

                    // Forking Y-sub-limb on lower & middle primary limbs -> 12 to 18 varied clumps!
                    let do_fork = match (kind, rich) {
                        (Kind::Cottonwood, true) => li < n_primary - 3,
                        (Kind::Cottonwood, false) => li < 3,
                        (Kind::Oak, true) => li < n_primary - 3,
                        (Kind::Oak, false) => li < 3,
                        (Kind::Birch | Kind::Willow, true) => li < 5,
                        (Kind::Birch | Kind::Willow, false) => li < 3,
                        (Kind::Sapling, true) => li < 3,
                        (Kind::Sapling, false) => li < 1,
                        (Kind::Bush, _) => false,
                    };
                    if do_fork {
                        let f_side = if li % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
                        let f_ang = ang + f_side * (0.55 + 0.35 * pick(li + 40, 1));
                        let (fs, fc) = f_ang.sin_cos();
                        let f_reach = reach * (0.44 + 0.24 * pick(li + 40, 2));
                        let f_y = (mid1[1] + tall * (0.05 + 0.08 * pick(li + 40, 3))).clamp(crown_base + tall * 0.03, tall * 0.86);
                        let f_end = [mid1[0] + fs * f_reach, f_y, mid1[2] + fc * f_reach];
                        let f_tip = add3(mid1, scale3(sub3(f_end, mid1), 0.64));
                        if rich || li < 2 {
                            self.bark_tube(&[mid1, f_tip], &[lr * 0.40, lr * 0.10], 3, is_birch, is_oak, 2, tall, crown_base);
                        }
                        let f_hf = ((f_y - crown_base) / (tall - crown_base).max(1.0)).clamp(0.0, 1.0);
                        clumps.push(Clump {
                            center: f_end,
                            radius: cr * (0.80 + 0.24 * pick(li + 40, 4)),
                            height_frac: f_hf,
                            droop: matches!(kind, Kind::Birch | Kind::Willow),
                            outer: f_reach > reach * 0.54,
                        });
                    }
                }
            }

            // Inner mid-crown bridging clumps on mature trees so no hollow gap opens at the trunk fork!
            if !matches!(kind, Kind::Bush) {
                let (mid_t, _) = sample_trunk(0.56);
                clumps.push(Clump {
                    center: [mid_t[0] - ws * spread * 0.10, (crown_base + tall) * 0.46, mid_t[2] - wc * spread * 0.10],
                    radius: spread * 0.42,
                    height_frac: 0.44,
                    droop: false,
                    outer: false,
                });
                let (up_t, _) = sample_trunk(0.76);
                clumps.push(Clump {
                    center: [up_t[0] + ws * spread * 0.10, (crown_base + tall) * 0.64, up_t[2] + wc * spread * 0.10],
                    radius: spread * 0.38,
                    height_frac: 0.68,
                    droop: false,
                    outer: false,
                });
            }
        }

        // Populate every clump with smaller tightly-cut twig cards mixed in 3D angles so NO two lie flat on each other!
        let side_tile = kind.side_tile();
        let top_tile = kind.top_tile();
        let marcescent = kind.marcescent();
        let pale_bark = kind.pale_bark();

        for (ci, clump) in clumps.iter().enumerate() {
            let cpick = |k: u32| chance(hash(salt + ci as i32 * 53, k as i32 * 19, 809 + k));
            let n_side: usize = match (kind, rich, clump.outer) {
                (Kind::Bush, false, _) => 2,
                (Kind::Bush, true, _) => 3,
                (_, false, true) => 3,
                (_, false, false) => 2,
                (_, true, true) => 4,
                (_, true, false) => 3,
            };
            let n_top: usize = if !rich && !clump.outer && ci % 2 == 1 { 0 } else { 1 };

            let az0 = ci as f32 * core::f32::consts::GOLDEN_RATIO + cpick(0) * core::f32::consts::TAU;
            // Natural overlapping lacy sprays: fine leaves stay tiny while adjacent clumps knit into one rich crown!
            let cr_eff = clump.radius * if matches!(kind, Kind::Birch | Kind::Sapling) { 1.06 } else { 1.04 };

            for si in 0..n_side {
                let spick = |k: u32| chance(hash(salt + ci as i32 * 97 + si as i32 * 31, k as i32, 911 + k));
                let ang = az0 + core::f32::consts::TAU * si as f32 / n_side as f32 + (spick(0) - 0.5) * 0.58;
                let (sa, ca) = ang.sin_cos();
                // Strongly mixed 3D tilt angles (from nearly vertical to 55 deg pitched!) so no two cards lie flat on each other.
                let tilt_up = if clump.droop {
                    -0.12 + 0.62 * spick(1)
                } else {
                    0.06 + 0.78 * spick(1)
                };
                let (st, ct) = tilt_up.sin_cos();
                let out_n = [sa * ct, st, ca * ct];
                let right = [ca, 0.0, -sa];
                let fwd_up = unit3(cross3(right, out_n));
                let roll = (spick(2) - 0.5) * 1.05;
                let (sr, cr_r) = roll.sin_cos();
                let r_rot = add3(scale3(right, cr_r), scale3(fwd_up, sr));
                let f_rot = add3(scale3(right, -sr), scale3(fwd_up, cr_r));

                let len = cr_eff * (1.12 + 0.34 * spick(3));
                let half_w = len * (0.48 + 0.14 * spick(4));
                let rad_off = cr_eff * (0.24 + 0.24 * spick(6));
                let y_off = (spick(5) - 0.35) * cr_eff * 0.42;
                let pos = [
                    clump.center[0] + sa * rad_off,
                    (clump.center[1] + y_off).max(if kind == Kind::Bush { 0.28 } else { crown_base * 0.84 }),
                    clump.center[2] + ca * rad_off,
                ];
                // Per-card variation in both lightness and how far it has turned!
                let card_luma = 0.80 + 0.38 * spick(7);
                let turn_f = (clump.height_frac + (spick(8) - 0.48) * 0.55).clamp(0.0, 1.0);
                let tz = ((turn_f * 3.0 + 0.5) as u8).min(3);
                let card_warm = spick(9) > 0.5;
                let packed = pack_twig(side_tile, tz, marcescent, pale_bark, card_warm);
                self.side_twig_hex(pos, f_rot, r_rot, out_n, len, half_w, &crown, clump.center, card_luma, packed);
            }

            for ti in 0..n_top {
                let tpick = |k: u32| chance(hash(salt + ci as i32 * 71 + ti as i32 * 41, k as i32, 977 + k));
                let ang = az0 + ti as f32 * 1.9 + tpick(0) * core::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                let tilt = 0.18 + 0.34 * tpick(1);
                let (st, ct) = tilt.sin_cos();
                let up_c = [sa * st, ct, ca * st];
                let right_c = [ca, 0.0, -sa];
                let fwd_c = unit3(cross3(up_c, right_c));
                let cap_r = cr_eff * (0.86 + 0.24 * tpick(2));
                let cap_pos = [
                    clump.center[0] + (tpick(3) - 0.5) * cr_eff * 0.34,
                    clump.center[1] + cr_eff * (0.24 + 0.14 * ti as f32),
                    clump.center[2] + (tpick(4) - 0.5) * cr_eff * 0.34,
                ];
                let card_luma = 0.84 + 0.34 * tpick(5);
                let turn_f = (clump.height_frac + 0.18 + (tpick(6) - 0.45) * 0.42).clamp(0.0, 1.0);
                let tz_top = ((turn_f * 3.0 + 0.5) as u8).min(3);
                let card_warm = tpick(7) > 0.42;
                let packed = pack_twig(top_tile, tz_top, marcescent, pale_bark, card_warm);
                self.top_twig_hex(cap_pos, fwd_c, right_c, up_c, cap_r, &crown, clump.center, card_luma, packed);
            }
        }

        (first, self.indices.len() as u32 - first)
    }

    /// Tightly cut 6-vertex hexagonal side twig card (4 tris) matching `inside_card_hull` in bake_broadleaf.py.
    #[allow(clippy::too_many_arguments)]
    fn side_twig_hex(
        &mut self,
        center: [f32; 3],
        fwd_up: [f32; 3],
        right: [f32; 3],
        out_n: [f32; 3],
        len: f32,
        half_w: f32,
        crown: &CrownShape,
        clump_mid: [f32; 3],
        card_luma: f32,
        packed: u8,
    ) {
        const HEX: [(f32, f32, f32, f32); 6] = [
            (0.50, 0.03, 0.00, -0.47),
            (0.03, 0.28, -0.94, -0.22),
            (0.03, 0.78, -0.94, 0.28),
            (0.50, 0.97, 0.00, 0.47),
            (0.97, 0.78, 0.94, 0.28),
            (0.97, 0.28, 0.94, -0.22),
        ];
        let base = self.corners.len() as u32;
        for &(u, v, sx, sy) in &HEX {
            let bow = -0.18 * half_w * (sx * sx + sy * sy * 1.4);
            let at = [
                center[0] + fwd_up[0] * (sy * len) + right[0] * (sx * half_w) + out_n[0] * bow,
                (center[1] + fwd_up[1] * (sy * len) + right[1] * (sx * half_w) + out_n[1] * bow).max(0.02),
                center[2] + fwd_up[2] * (sy * len) + right[2] * (sx * half_w) + out_n[2] * bow,
            ];
            let (n, open) = crown.normal_and_open(at, clump_mid, card_luma, false);
            self.corners.push(Corner {
                at,
                normal: [n[0], n[1], n[2], LEAF_TWIG],
                color: [packed, byte(u), byte(v), open],
            });
        }
        self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 3, base + 4, base, base + 4, base + 5]);
    }

    /// Tightly cut 6-vertex domed hexagonal overhead canopy card (4 tris) matching `inside_card_hull` in bake_broadleaf.py.
    #[allow(clippy::too_many_arguments)]
    fn top_twig_hex(
        &mut self,
        center: [f32; 3],
        fwd: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        radius: f32,
        crown: &CrownShape,
        clump_mid: [f32; 3],
        card_luma: f32,
        packed: u8,
    ) {
        const HEX: [(f32, f32, f32, f32); 6] = [
            (0.50, 0.06, 0.00, -0.88),
            (0.08, 0.28, -0.84, -0.44),
            (0.08, 0.72, -0.84, 0.44),
            (0.50, 0.94, 0.00, 0.88),
            (0.92, 0.72, 0.84, 0.44),
            (0.92, 0.28, 0.84, -0.44),
        ];
        let base = self.corners.len() as u32;
        for &(u, v, sx, sy) in &HEX {
            let sag = -0.15 * radius * (sx * sx + sy * sy).min(1.0);
            let at = [
                center[0] + right[0] * (sx * radius) + fwd[0] * (sy * radius) + up[0] * sag,
                (center[1] + right[1] * (sx * radius) + fwd[1] * (sy * radius) + up[1] * sag).max(0.05),
                center[2] + right[2] * (sx * radius) + fwd[2] * (sy * radius) + up[2] * sag,
            ];
            let (n, open) = crown.normal_and_open(at, clump_mid, card_luma, true);
            self.corners.push(Corner {
                at,
                normal: [n[0], n[1], n[2], LEAF_TWIG],
                color: [packed, byte(u), byte(v), open],
            });
        }
        self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 3, base + 4, base, base + 4, base + 5]);
    }

    /// Distant broadleaf impostor cut tightly round the tree's silhouette:
    /// - `mid = true` (~120 m): 3 tight-cut side cards (12 tris) + 1 or 2 overhead cards (4-8 tris) = 16-20 tris.
    /// - `mid = false` (~300-500 m): 2 tight-cut side cards (8 tris) + 1 overhead card (4 tris) = 12 tris.
    fn broadleaf_impostor(&mut self, kind: Kind, low: [f32; 3], high: [f32; 3], mid: bool, rich: bool) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let tall = high[1].max(1.5);
        let spread = (((high[0] - low[0]) + (high[2] - low[2])) * 0.25).max(tall * 0.22);
        let side_h = tall * 1.02;
        let side_hw = spread * match kind {
            Kind::Birch | Kind::Sapling => 1.04,
            Kind::Bush => 0.98,
            _ => 1.00,
        };
        let sp = kind.impostor_species();
        // Tight non-empty UV bounds measured from each species' baked 256x256 impostor cells in leaf_color.webp.
        let (u_half, v_bot, v_top): (f32, f32, f32) = match sp {
            SP_COTTONWOOD => (0.351, 0.072, 0.936),
            SP_OAK => (0.421, 0.131, 0.877),
            SP_BIRCH => (0.238, 0.068, 0.955),
            _ => (0.417, 0.236, 0.772), // SP_BUSH
        };
        let marc = kind.marcescent();
        let pale = kind.pale_bark();

        let side_specs: &[(f32, u8)] = if mid {
            &[(0.0, 0), (core::f32::consts::TAU / 6.0, 1), (core::f32::consts::TAU / 3.0, 3)]
        } else {
            &[(0.0, 0), (core::f32::consts::FRAC_PI_2, 2)]
        };
        let trunk_w = if kind == Kind::Bush { 0.44_f32 } else { 0.24_f32 };
        let crown_y = match kind {
            Kind::Bush => 0.16_f32,
            Kind::Sapling | Kind::Birch => 0.20_f32,
            _ => 0.25_f32,
        };
        let u_at = |sx: f32| (0.50 + sx * u_half).clamp(0.03, 0.97);
        let v_at = |sy: f32| (v_bot + sy * (v_top - v_bot)).clamp(0.03, 0.97);
        let pts: [(f32, f32, f32, f32); 6] = [
            (-trunk_w, 0.0, u_at(-trunk_w), v_at(0.0)),
            (trunk_w, 0.0, u_at(trunk_w), v_at(0.0)),
            (0.98, crown_y, u_at(0.98), v_at(crown_y)),
            (0.66, 1.00, u_at(0.66), v_at(1.00)),
            (-0.66, 1.00, u_at(-0.66), v_at(1.00)),
            (-0.98, crown_y, u_at(-0.98), v_at(crown_y)),
        ];
        for &(ang, view_idx) in side_specs {
            let (s, c) = ang.sin_cos();
            let n = norm_i8([s, 0.0, c]);
            let packed = pack_impostor(sp, view_idx, false, marc, pale);
            let base = self.corners.len() as u32;
            for (sx, sy, u, v) in pts {
                let at = [c * sx * side_hw, sy * side_h, -s * sx * side_hw];
                let open = byte(0.46 + 0.52 * sy);
                self.corners.push(Corner {
                    at,
                    normal: [n[0], n[1], n[2], LEAF_IMPOSTOR],
                    color: [packed, byte(u), byte(v), open],
                });
            }
            self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 3, base + 4, base, base + 4, base + 5]);
        }

        // Compact domed overhead canopy hexagon. Birch & bush reuse overhead view 0 (rotated 90 deg on 2nd card)
        // because cells (5,3) and (7,3) carry the tileable furrowed & birch bark strips!
        let top_y = tall * match kind {
            Kind::Bush => 0.62,
            Kind::Oak | Kind::Willow => 0.66,
            _ => 0.72,
        };
        let top_r = spread * 0.96;
        let top_span = match sp {
            SP_BIRCH => 0.42_f32,
            _ => 0.44_f32,
        };
        let second_top_view = if matches!(sp, SP_BIRCH | SP_BUSH) { 0 } else { 1 };
        let top_specs: &[(f32, f32, u8)] = if mid && rich {
            &[(0.0, 0.14, 0), (core::f32::consts::FRAC_PI_2, -0.14, second_top_view)]
        } else {
            &[(0.0, 0.0, 0)]
        };
        for &(ang, tilt, view_idx) in top_specs {
            let (s, c) = ang.sin_cos();
            let (st, ct) = tilt.sin_cos();
            let right = [c, 0.0, -s];
            let fwd = [s * ct, st, c * ct];
            let n = norm_i8([-s * st, ct, -c * st]);
            let packed = pack_impostor(sp, view_idx, true, marc, pale);
            let base = self.corners.len() as u32;
            const HEX: [(f32, f32); 6] = [
                (0.00, -0.92),
                (-0.86, -0.46),
                (-0.86, 0.46),
                (0.00, 0.92),
                (0.86, 0.46),
                (0.86, -0.46),
            ];
            for (sx, sy) in HEX {
                let u = (0.50 + sx * top_span).clamp(0.04, 0.96);
                let v = (0.50 + sy * top_span).clamp(0.04, 0.96);
                let sag = -0.13 * top_r * (sx * sx + sy * sy).min(1.0);
                let at = [
                    right[0] * (sx * top_r) + fwd[0] * (sy * top_r),
                    (top_y + right[1] * (sx * top_r) + fwd[1] * (sy * top_r) + sag).max(0.15),
                    right[2] * (sx * top_r) + fwd[2] * (sy * top_r),
                ];
                self.corners.push(Corner {
                    at,
                    normal: [n[0], n[1], n[2], LEAF_IMPOSTOR],
                    color: [packed, byte(u), byte(v), 230],
                });
            }
            self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 3, base + 4, base, base + 4, base + 5]);
        }

        (first, self.indices.len() as u32 - first)
    }

    /// Tapered bark-textured trunk or limb tube (`LEAF_BARK`) with seam-free cylindrical UVs (`sides + 1` columns).
    #[allow(clippy::too_many_arguments)]
    fn bark_tube(
        &mut self,
        pts: &[[f32; 3]],
        rads: &[f32],
        sides: u32,
        is_birch: bool,
        is_oak: bool,
        scale_band: u8,
        tall: f32,
        crown_base: f32,
    ) {
        if pts.len() < 2 {
            return;
        }
        let cols = sides + 1;
        let base = self.corners.len() as u32;
        let mut prev_u = [1.0_f32, 0.0, 0.0];
        let mut arc = 0.0_f32;
        for (ri, (&p, &r)) in pts.iter().zip(rads).enumerate() {
            if ri > 0 {
                arc += dist3(pts[ri], pts[ri - 1]);
            }
            let tang = if ri == 0 {
                unit3(sub3(pts[1], pts[0]))
            } else if ri == pts.len() - 1 {
                unit3(sub3(pts[ri], pts[ri - 1]))
            } else {
                unit3(sub3(pts[ri + 1], pts[ri - 1]))
            };
            let ref_v = if tang[1].abs() < 0.92 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            let u_raw = cross3(tang, ref_v);
            let ul = (u_raw[0] * u_raw[0] + u_raw[1] * u_raw[1] + u_raw[2] * u_raw[2]).sqrt();
            let u = if ul > 1e-4 { scale3(u_raw, 1.0 / ul) } else { prev_u };
            let v = cross3(tang, u);
            prev_u = u;

            // Dark fissured foot on paper birch fading softly over 0..22% height; subtle root collar darkening on furrowed trunks.
            let base_dark_f = if is_birch {
                (1.0 - (p[1] / (tall * 0.22).max(1.2)).clamp(0.0, 1.0)).powf(1.55)
            } else {
                (1.0 - (p[1] / (tall * 0.10).max(0.7)).clamp(0.0, 1.0)) * 0.45
            };
            let packed = pack_bark(is_birch, (base_dark_f * 15.0 + 0.5) as u8, is_oak, scale_band);
            // Lower exposed trunk catches full sunlight & sky; limbs inside the canopy sit naturally in deep shade!
            let in_crown = ((p[1] - crown_base * 0.80) / (tall - crown_base * 0.80).max(1.0)).clamp(0.0, 1.0);
            let limb_dim = if scale_band >= 1 { 0.76 } else { 1.0 };
            let open = byte(((0.86 - 0.48 * in_crown) * limb_dim).clamp(0.24, 0.92));
            let v_byte = byte((arc / 22.0).clamp(0.0, 1.0));

            for si in 0..cols {
                let spoke = si % sides;
                let (sa, ca) = (spoke as f32 * core::f32::consts::TAU / sides as f32).sin_cos();
                let dir = add3(scale3(u, ca), scale3(v, sa));
                let n = norm_i8([dir[0], dir[1] + 0.08, dir[2]]);
                let u_byte = ((si * 255 + sides / 2) / sides) as u8;
                self.corners.push(Corner {
                    at: add3(p, scale3(dir, r)),
                    normal: [n[0], n[1], n[2], LEAF_BARK],
                    color: [packed, u_byte, v_byte, open],
                });
            }
        }
        for ri in 0..pts.len() as u32 - 1 {
            let r0 = base + ri * cols;
            let r1 = base + (ri + 1) * cols;
            for si in 0..sides {
                self.indices.extend([r0 + si, r0 + si + 1, r1 + si + 1, r0 + si, r1 + si + 1, r1 + si]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broadleaf_trees_stay_well_below_old_triangle_budgets_and_use_valid_tiles() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        // Old broadleafs were 900 tris (620 for bushes) on both TV and Mac; stay well below that on TV and Mac.
        for (rich, max_tree, max_bush) in [(false, 520u32, 340u32), (true, 840u32, 520u32)] {
            let kit = Kit::read(&file, rich).unwrap();
            let mut checked = 0;
            for item in kit.items.iter().filter(|i| Kind::of_name(&i.name).is_some() || i.name.starts_with("sapling")) {
                assert!(item.cutout, "{}: broadleaf should use cutout pass", item.name);
                let (first, count) = item.spans[0];
                let limit = if item.name.starts_with("bush") || item.name.starts_with("sapling") { max_bush } else { max_tree };
                assert!(count / 3 <= limit, "{}: {} tris (max {limit})", item.name, count / 3);
                let mut twig_faces = 0;
                let mut wood_faces = 0;
                for face in kit.indices[first as usize..(first + count) as usize].as_chunks::<3>().0 {
                    let c0 = kit.corners[face[0] as usize];
                    if c0.normal[3] == LEAF_TWIG {
                        assert!(face.iter().all(|&v| kit.corners[v as usize].color[0] == c0.color[0]));
                        let tile = c0.color[0] & 7;
                        assert!(tile <= TILE_TOP_AIRY, "{}: invalid tile {tile}", item.name);
                        twig_faces += 1;
                    } else if c0.normal[3] == LEAF_BARK || c0.normal[3] == 1 {
                        wood_faces += 1;
                    } else {
                        panic!("{}: unexpected material {}", item.name, c0.normal[3]);
                    }
                }
                assert!(twig_faces > 40, "{}: expected fine twig cards, got {twig_faces}", item.name);
                assert!(wood_faces > 16, "{}: expected real woody stems/limbs, got {wood_faces}", item.name);
                // Middle impostor: 3 side hexes (12 tris) + 1 (TV) or 2 (Mac) overhead hexes (4 or 8 tris).
                assert_eq!(item.spans[1].1, if rich { 60 } else { 48 }, "{}: middle impostor indices", item.name);
                // Far impostor: 2 side hexes (8 tris) + 1 overhead hex (4 tris) = 12 tris (36 indices).
                assert_eq!(item.spans[2].1, 36, "{}: far impostor indices", item.name);
                checked += 1;
            }
            assert!(checked >= 12, "expected all broadleaf species, got {checked}");
        }
    }
}
