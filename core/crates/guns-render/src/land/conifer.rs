//! Alaskan spruces built from baked 3D bough sheets and 8-view distant impostors.
//!
//! Each close spruce keeps its barked trunk (visible between lower boughs), a dark shaded inner core,
//! and whorls of five to seven boughs spaced roughly a year's growth apart: drooping under snow below
//! and rising into a crisp spire above. Every bough is built from crossed curved cards so it holds
//! solid volume from the side and from below, with outward-rounded crown normals so the tree shades
//! as one body. Farther off, three or two crossed 8-view impostor cards take over for 6 or 4 triangles.

use super::bake::{chance, hash};
use super::kit::{Corner, Item, Kit};

/// Bough card. Red packs `tile_id | (snow_bits << 3)`. Green and blue hold local UV (0..1).
/// Keep in step with scenery.wgsl.
pub(super) const BOUGH: i8 = 11;
/// Dark shaded crown interior behind the boughs.
pub(super) const CORE: i8 = 12;
/// 8-view crossed distant tree impostor. Red packs `row | (front_view << 1) | (back_view << 4)`.
/// Keep in step with scenery.wgsl.
pub(super) const IMPOSTOR: i8 = 25;

// Baked bough tile IDs in the top half of the 4x4 tree atlas (tools/workshop/trees/bake_boughs.py).
const TILE_LONG: u8 = 0;
const TILE_MID: u8 = 1;
const TILE_SHORT: u8 = 2;
const TILE_DEAD: u8 = 3;
const TILE_TIP: u8 = 4;
const TILE_END: u8 = 5;

/// How a close spruce crown is put together.
pub(super) struct Crown {
    /// Number of whorls from foot to leader.
    whorls: u32,
    /// Minimum and maximum boughs per whorl.
    per_whorl: [u32; 2],
    /// Whether main boughs get a 3x3 bent mesh (true on Mac) or 2x2 bent mesh (false on TV).
    curved: bool,
    /// Whether lower and mid boughs get an additional crossing volume curtain.
    crossed: bool,
    /// Whether prominent lower boughs get outer end-on rosette tufts.
    end_tufts: bool,
    /// Upright leader sprays at the apex.
    leaders: u32,
    /// Radius of the dark inner core as a share of crown spread, and its top height fraction.
    middle: [f32; 2],
}

/// Television: ~520-620 triangles per white spruce (well under the old ~860), rich overlapping silhouette.
pub(super) const TV: Crown = Crown {
    whorls: 18,
    per_whorl: [4, 6],
    curved: false,
    crossed: true,
    end_tufts: false,
    leaders: 3,
    middle: [0.25, 0.74],
};

/// Mac: ~1,000-1,220 triangles per white spruce (well under the old ~1,540), full 3D bough arches and end rosettes.
pub(super) const MAC: Crown = Crown {
    whorls: 24,
    per_whorl: [5, 7],
    curved: true,
    crossed: true,
    end_tufts: true,
    leaders: 4,
    middle: [0.24, 0.76],
};

/// Mid-distance fallback crown (used only for tall coastal redwoods, whose bare stem stays solid).
pub(super) const FAR: Crown = Crown {
    whorls: 10,
    per_whorl: [4, 5],
    curved: false,
    crossed: false,
    end_tufts: false,
    leaders: 3,
    middle: [0.42, 0.90],
};

/// Pack bough tile (0..7) and per-bough snow load (0..1) into the flat red byte.
fn pack_bough(tile: u8, snow: f32) -> u8 {
    let bits = (snow.clamp(0.0, 1.0) * 31.0).round() as u8;
    (tile & 7) | (bits << 3)
}

/// Pack impostor atlas row (0 = white spruce, 1 = black spruce) and front/back octant views (0..7).
fn pack_impostor(black: bool, front_view: u8, back_view: u8) -> u8 {
    u8::from(black) | ((front_view & 7) << 1) | ((back_view & 7) << 4)
}

fn norm_i8(v: [f32; 3]) -> [i8; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    [(v[0] / l * 127.0) as i8, (v[1] / l * 127.0) as i8, (v[2] / l * 127.0) as i8]
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Kit {
    /// Replace a conifer's foliage with whorls of baked textured boughs while keeping its trunk.
    pub(super) fn conifer(
        &mut self,
        near: (u32, u32),
        low: [f32; 3],
        high: [f32; 3],
        foot: f32,
        black: bool,
        crown: &Crown,
    ) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let old = near.0 as usize..(near.0 + near.1) as usize;
        for i in old.step_by(3) {
            let face: [u32; 3] = core::array::from_fn(|k| self.indices[i + k]);
            if self.corners[face[0] as usize].normal[3] != 0 {
                self.indices.extend(face);
            }
        }
        let tall = high[1];
        let wide = ((high[0] - low[0]) + (high[2] - low[2])) * 0.25 * if black { 0.85 } else { 0.94 };
        let salt = (tall * 17.0 + wide * 31.0) as i32 + if black { 709 } else { 103 };
        let floor_y = if foot > 10.0 { foot - 1.5 } else { 0.0 };

        // Subtle per-model character: lean, slight wind-thinned side, optional irregular/broken apex.
        let pick_tree = |k: u32| chance(hash(salt, 13, k));
        let lean_x = (pick_tree(0) - 0.5) * tall * if black { 0.055 } else { 0.016 };
        let lean_z = (pick_tree(1) - 0.5) * tall * if black { 0.055 } else { 0.016 };
        let crook_phase = pick_tree(2) * core::f32::consts::TAU;
        let crook_amp = if black { tall * 0.016 } else { tall * 0.003 };
        let wind_ang = pick_tree(3) * core::f32::consts::TAU;
        let (ws, wc) = wind_ang.sin_cos();
        let broken_top = !black && foot < 10.0 && pick_tree(4) < 0.22;

        let stem_at = |h_frac: f32| -> [f32; 3] {
            let y = h_frac * tall;
            let x = lean_x * h_frac + crook_amp * (h_frac * 5.2 + crook_phase).sin() * h_frac;
            let z = lean_z * h_frac + crook_amp * (h_frac * 4.1 + crook_phase).cos() * h_frac;
            [x, y, z]
        };

        let spread = |t: f32| -> f32 {
            if black {
                let body = wide * (0.94 - 0.56 * t) * (0.78 + 0.22 * (t * core::f32::consts::PI * 1.4).sin());
                let dt = (t - 0.84) / 0.125;
                let club = wide * 0.80 * (-dt * dt).exp();
                body.max(club) * (1.0 - 0.62 * ((t - 0.90) / 0.10).clamp(0.0, 1.0))
            } else {
                wide * (1.0 - t).powf(0.56) * (0.86 + 1.4 * t).min(1.0)
            }
        };

        let core_top = (foot + (tall - foot) * crown.middle[1]).min(tall * 0.82);
        let core_r = crown.middle[0] * spread(0.08);
        self.middle(stem_at(foot / tall), stem_at(core_top / tall), core_r);

        let whorls = if black { (crown.whorls * 9 / 10).max(12) } else { crown.whorls };
        for wi in 0..whorls {
            let wpick = |k: u32| chance(hash(wi as i32, salt, 40 + k));
            // Pack whorls gently denser in the upper half so sunk forest trees keep a lush continuous upper spire.
            let u_w = (wi as f32 + 0.20 + 0.62 * wpick(0)) / whorls as f32;
            let t = (1.0 - (1.0 - u_w).powf(1.22)).min(0.955);
            // Subtle sparse notch on black spruce below the club top (never severed), rare gap on white spruce.
            if black && (0.56..0.70).contains(&t) && wpick(1) < 0.10 { continue; }
            if !black && (0.25..0.60).contains(&t) && wpick(1) < 0.05 { continue; }

            let y_whorl = foot + (tall * if broken_top { 0.94 } else { 0.97 } - foot) * t;
            let origin = stem_at((y_whorl / tall).clamp(0.0, 1.0));
            let [lo_b, hi_b] = crown.per_whorl;
            let mut n_boughs = lo_b + ((wpick(2) * (hi_b - lo_b + 1) as f32) as u32).min(hi_b - lo_b);
            if black && t > 0.75 { n_boughs = (n_boughs + 2).min(7); }
            let az_base = wi as f32 * 0.96 + wpick(3) * 0.6;

            for bi in 0..n_boughs {
                let bpick = |k: u32| chance(hash((wi * 16 + bi) as i32, salt, 120 + k));
                let ang = az_base + core::f32::consts::TAU * bi as f32 / n_boughs as f32 + (bpick(0) - 0.5) * 0.44;
                let (sa, ca) = ang.sin_cos();
                let wind_dot = sa * ws + ca * wc;
                if wind_dot > 0.58 && bpick(1) < 0.16 { continue; }

                let tip_f = ((t - 0.80) / 0.20).clamp(0.0, 1.0);
                let mut length = spread(t) * (0.82 + 0.36 * bpick(2)) * (1.0 - 0.14 * wind_dot.max(0.0));
                length = length.max(tall * if black { 0.060 } else { 0.052 } * (1.0 - 0.52 * tip_f));

                // Droop under snow below, rise cleanly into a lush feathered spire above.
                let mut pitch = if black {
                    if t < 0.74 { -0.66 + 0.52 * t } else { -0.14 + 0.70 * ((t - 0.74) / 0.26) }
                } else {
                    -0.44 + 0.78 * t * t.sqrt() + 0.28 * tip_f * tip_f
                };
                pitch += (bpick(3) - 0.5) * 0.26;
                let (sp, cp) = pitch.sin_cos();
                let fwd = [sa * cp, sp, ca * cp];
                let right = [ca, 0.0, -sa];
                let up = [
                    right[1] * fwd[2] - right[2] * fwd[1],
                    right[2] * fwd[0] - right[0] * fwd[2],
                    right[0] * fwd[1] - right[1] * fwd[0],
                ];
                let ul = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt().max(1e-5);
                let up = up.map(|v| v / ul);

                let tile = if t < 0.14 && bpick(4) < if black { 0.42 } else { 0.24 } {
                    TILE_DEAD
                } else if t < 0.38 {
                    TILE_LONG
                } else if t < 0.74 {
                    TILE_MID
                } else if t < 0.90 {
                    TILE_SHORT
                } else {
                    TILE_TIP
                };

                // Snow: heavier on lower and sheltered boughs, slipped off ~20% of boughs, minimal on dead twigs.
                let shelter = 0.5 + 0.5 * (-wind_dot);
                let slipped = bpick(5) < 0.20;
                let snow = if tile == TILE_DEAD {
                    0.12
                } else if slipped {
                    0.16 + 0.14 * bpick(6)
                } else {
                    ((0.68 + 0.32 * (1.0 - t * 0.42) * shelter) * (0.82 + 0.30 * bpick(6))).min(1.0)
                };

                let half_w = length * if tile <= TILE_MID { 0.58 } else { 0.62 } * (0.88 + 0.26 * bpick(7));
                let droop_end = length * (0.34 * (1.0 - 0.65 * t) + 0.09);
                let tip_lift = if !black && t < 0.74 { 0.14 * length } else { 0.0 };

                // Main upper sweeping bough card (gentle roll +-17 deg).
                let roll1 = (bpick(8) - 0.5) * 0.58;
                let detailed = crown.curved && t < 0.76 && tile != TILE_DEAD;
                self.bough_card(
                    origin, fwd, right, up, length, half_w, droop_end, tip_lift, floor_y,
                    tall, &stem_at, tile, snow, t, roll1, detailed,
                );

                // Crossing steep volume card (+-60 deg) all the way up the crown so upper whorls never vanish edge-on!
                // Minimal snow on the vertical curtain so snow rests cleanly on top of the arched upper bough without X-creases.
                if crown.crossed && tile != TILE_DEAD && t < 0.96 {
                    let sign = if (wi + bi).is_multiple_of(2) { 1.0 } else { -1.0 };
                    let roll2 = sign * (1.04 + (bpick(9) - 0.5) * 0.26);
                    let drop_origin = [origin[0], (origin[1] - 0.07 * length).max(floor_y), origin[2]];
                    self.bough_card(
                        drop_origin, fwd, right, up, length * 0.94, half_w * 0.86, droop_end * 1.08, 0.0, floor_y,
                        tall, &stem_at, tile, snow * 0.12, t, roll2, false,
                    );
                }

                // End-on outer rosette tuft on prominent lower/mid boughs (Mac) so head-on views have lush needles.
                if crown.end_tufts && tile != TILE_DEAD && ((t < 0.58 && bi.is_multiple_of(2)) || (black && t > 0.76 && bi.is_multiple_of(2))) {
                    let tip_pos = [
                        origin[0] + fwd[0] * (length * 0.72),
                        (origin[1] + fwd[1] * (length * 0.72) - droop_end * 0.55).max(floor_y + 0.15),
                        origin[2] + fwd[2] * (length * 0.72),
                    ];
                    let e_fwd = [0.0, 1.0, 0.0];
                    let e_up = [-fwd[0], -fwd[1], -fwd[2]];
                    let e_root = [tip_pos[0], (tip_pos[1] - half_w * 0.44).max(floor_y), tip_pos[2]];
                    self.bough_card(
                        e_root, e_fwd, right, e_up, half_w * 0.96, half_w * 0.54, 0.0, 0.0, floor_y,
                        tall, &stem_at, TILE_END, snow * 0.80, t, 0.0, false,
                    );
                }
            }
        }

        // Seat the tapering spire leader deeply into the top two whorls (accounting for tile bottom padding)
        // so there is never a bare sky gap below the apex, even on sunk forest spruces.
        let apex_t = if broken_top { 0.84 } else if black { 0.85 } else { 0.86 };
        let apex = stem_at(apex_t);
        let h_tip = tall * if broken_top { 0.10 } else if black { 0.14 } else { 0.13 };
        let w_tip = h_tip * if black { 0.32 } else { 0.22 };
        for k in 0..crown.leaders.min(3) {
            let ang = k as f32 * core::f32::consts::TAU / crown.leaders.min(3) as f32 + 0.25;
            let (s, c) = ang.sin_cos();
            let right = [c, 0.0, -s];
            let fwd = [0.0, 1.0, 0.0];
            let up = [s, 0.0, c];
            self.bough_card(
                apex, fwd, right, up, h_tip, w_tip, 0.0, 0.0, floor_y,
                tall, &stem_at, TILE_TIP, 0.24, 1.0, 0.0, false,
            );
        }

        (first, self.indices.len() as u32 - first)
    }

    /// One curved bough card (2x2 = 2 tris for lightweight/crossed cards, 3x3 = 8 tris for hero arched boughs).
    #[allow(clippy::too_many_arguments)]
    fn bough_card(
        &mut self,
        root: [f32; 3],
        fwd: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        length: f32,
        half_w: f32,
        droop_end: f32,
        tip_lift: f32,
        floor_y: f32,
        tall: f32,
        stem_at: &dyn Fn(f32) -> [f32; 3],
        tile: u8,
        snow: f32,
        t_height: f32,
        roll: f32,
        detailed: bool,
    ) {
        let (sr, cr) = roll.sin_cos();
        let r_vec: [f32; 3] = core::array::from_fn(|k| right[k] * cr + up[k] * sr);
        let u_vec: [f32; 3] = core::array::from_fn(|k| -right[k] * sr + up[k] * cr);
        let packed = pack_bough(tile, snow);
        let base = self.corners.len() as u32;

        // 3x3 (8 tris) when detailed, else 3x2 (4 tris) along length with a central ridge bend so no bough looks flat!
        const STATIONS_3: [(f32, f32, f32); 3] = [(0.0, 0.44, 0.0), (0.50, 1.0, 0.34), (1.0, 0.50, 1.0)];
        const STATIONS_2: [(f32, f32, f32); 2] = [(0.0, 0.56, 0.0), (1.0, 0.86, 1.0)];
        const ACROSS_3: [f32; 3] = [-1.0, 0.0, 1.0];
        const ACROSS_2: [f32; 2] = [-1.0, 1.0];

        let stations: &[(f32, f32, f32)] = if detailed { &STATIONS_3 } else { &STATIONS_2 };
        let across: &[f32] = if detailed { &ACROSS_3 } else { &ACROSS_2 };

        for &(along, w_mul, d_mul) in stations {
            let lift = if along > 0.55 { tip_lift * along * along } else { 0.0 };
            let rib = [
                root[0] + fwd[0] * length * along,
                root[1] + fwd[1] * length * along - droop_end * d_mul + lift,
                root[2] + fwd[2] * length * along,
            ];
            for &side in across {
                let sag = if detailed { -0.24 * half_w * w_mul * side * side } else { 0.0 };
                let at = [
                    rib[0] + r_vec[0] * (side * half_w * w_mul) + u_vec[0] * sag,
                    (rib[1] + r_vec[1] * (side * half_w * w_mul) + u_vec[1] * sag).max(floor_y),
                    rib[2] + r_vec[2] * (side * half_w * w_mul) + u_vec[2] * sag,
                ];
                // Outward-rounded whole-crown normal so the entire tree shades as one cohesive 3D body.
                let sc = stem_at((at[1] / tall).clamp(0.0, 1.0));
                let dx = at[0] - sc[0];
                let dz = at[2] - sc[2];
                let dl = (dx * dx + dz * dz).sqrt();
                let (rx, rz) = if dl > 0.05 { (dx / dl, dz / dl) } else { (fwd[0], fwd[2]) };
                let ny = 0.46 + 0.30 * along + 0.14 * t_height;
                let n = norm_i8([rx * 0.80, ny, rz * 0.80]);
                let open = (0.36 + 0.62 * along) * (0.68 + 0.32 * t_height);
                self.corners.push(Corner {
                    at,
                    normal: [n[0], n[1], n[2], BOUGH],
                    color: [packed, byte(side * 0.5 + 0.5), byte(along), byte(open)],
                });
            }
        }
        let cols = across.len() as u32;
        for k in 0..stations.len() as u32 - 1 {
            for j in 0..cols - 1 {
                let a = base + k * cols + j;
                self.indices.extend([a, a + 1, a + 1 + cols, a, a + 1 + cols, a + cols]);
            }
        }
    }

    /// Two or three crossed vertical 8-view impostor cards (4 or 6 triangles total) for distant spruces.
    pub(super) fn impostor(&mut self, low: [f32; 3], high: [f32; 3], black: bool, cards: usize) -> (u32, u32) {
        let first = self.indices.len() as u32;
        let tall = high[1];
        let spread = ((high[0] - low[0]) + (high[2] - low[2])) * 0.25;
        // Baked impostor frame has 1:2 portrait aspect with ortho_h = 1.14 * tall, so width = 0.57 * tall.
        let half_w = (tall * 0.285).max(spread * 1.15);
        let top_y = tall * 1.07;
        // Bottom margin in bake_impostors.py is 6.14% of ortho_h, so y=0 maps to v=0.061.
        let v_bot = byte(0.061);

        // 3 cards at 0, 60, 120 deg (6 tris) or 2 cards at 0, 90 deg (4 tris), matching baked octants 0..7.
        let specs: &[(f32, u8, u8)] = if cards >= 3 {
            &[
                (0.0, 0, 4),
                (core::f32::consts::TAU / 6.0, 1, 5),
                (core::f32::consts::TAU / 3.0, 3, 7),
            ]
        } else {
            &[(0.0, 0, 4), (core::f32::consts::FRAC_PI_2, 2, 6)]
        };

        for &(ang, front_v, back_v) in specs {
            let (s, c) = ang.sin_cos();
            // Card lies along `right = (c, 0, -s)` with horizontal facing normal `(s, 0, c)`.
            let n = norm_i8([s, 0.0, c]);
            let packed = pack_impostor(black, front_v, back_v);
            let base = self.corners.len() as u32;
            let corners = [
                ([-c * half_w, 0.0, s * half_w], 0u8, v_bot),
                ([c * half_w, 0.0, -s * half_w], 255u8, v_bot),
                ([c * half_w, top_y, -s * half_w], 255u8, 255u8),
                ([-c * half_w, top_y, s * half_w], 0u8, 255u8),
            ];
            for (at, u, v) in corners {
                self.corners.push(Corner {
                    at,
                    normal: [n[0], n[1], n[2], IMPOSTOR],
                    color: [packed, u, v, 255],
                });
            }
            self.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        (first, self.indices.len() as u32 - first)
    }

    /// Add `spruce_black_a` and `spruce_black_b`: slender crooked interior-Alaska black spruces
    /// with drooping shaggy skirts, dead lower twigs, and dense tufted club tops.
    pub(super) fn add_black_spruces(&mut self, rich: bool) {
        for (name, tall, wide, seed) in [("spruce_black_a", 16.0_f32, 2.45_f32, 709), ("spruce_black_b", 14.5_f32, 2.20_f32, 811)] {
            let stem = self.crooked_trunk(tall, 0.135, seed);
            let low = [-wide, 0.0, -wide];
            let high = [wide, tall, wide];
            let close = self.conifer(stem, low, high, tall * 0.10, true, if rich { &MAC } else { &TV });
            let middle = self.impostor(low, high, true, 3);
            let far = self.impostor(low, high, true, 2);
            self.items.push(Item {
                name: name.into(),
                spans: [close, middle, far],
                plain: far.1,
                low,
                high,
                cutout: true,
            });
        }
    }

    /// Crooked dark-barked stem for black spruce (wood material = 1).
    fn crooked_trunk(&mut self, tall: f32, r_base: f32, seed: i32) -> (u32, u32) {
        const RINGS: u32 = 6;
        const SIDES: u32 = 5;
        let first = self.indices.len() as u32;
        let base = self.corners.len() as u32;
        let pick = |k: u32| chance(hash(seed, 13, k));
        let lean_x = (pick(0) - 0.5) * tall * 0.055;
        let lean_z = (pick(1) - 0.5) * tall * 0.055;
        let phase = pick(2) * core::f32::consts::TAU;
        let amp = tall * 0.016;
        for ri in 0..RINGS {
            let hf = ri as f32 / (RINGS - 1) as f32;
            let cx = lean_x * hf + amp * (hf * 5.2 + phase).sin() * hf;
            let cz = lean_z * hf + amp * (hf * 4.1 + phase).cos() * hf;
            let y = hf * tall * 0.94;
            let rad = r_base * (1.0 - 0.86 * hf).max(0.02);
            let open = byte(0.32 + 0.40 * hf);
            for si in 0..SIDES {
                let (s, c) = (si as f32 * core::f32::consts::TAU / SIDES as f32).sin_cos();
                let n = norm_i8([s, 0.15, c]);
                self.corners.push(Corner {
                    at: [cx + s * rad, y, cz + c * rad],
                    normal: [n[0], n[1], n[2], 1],
                    color: [56, 48, 42, open],
                });
            }
        }
        for ri in 0..RINGS - 1 {
            let r0 = base + ri * SIDES;
            let r1 = base + (ri + 1) * SIDES;
            for si in 0..SIDES {
                let sn = (si + 1) % SIDES;
                self.indices.extend([r0 + si, r0 + sn, r1 + sn, r0 + si, r1 + sn, r1 + si]);
            }
        }
        (first, self.indices.len() as u32 - first)
    }

    /// Dark shaded crown interior behind the boughs.
    fn middle(&mut self, foot: [f32; 3], top: [f32; 3], radius: f32) {
        const SIDES: u32 = 7;
        let base = self.corners.len() as u32;
        for k in 0..SIDES {
            let (s, c) = (k as f32 * core::f32::consts::TAU / SIDES as f32).sin_cos();
            self.corners.push(Corner {
                at: [foot[0] + s * radius, foot[1], foot[2] + c * radius],
                normal: [(s * 120.0) as i8, 20, (c * 120.0) as i8, CORE],
                color: [54, 54, 54, 48],
            });
        }
        self.corners.push(Corner {
            at: top,
            normal: [0, 60, 0, CORE],
            color: [72, 72, 72, 110],
        });
        self.indices.extend((0..SIDES).flat_map(|k| [k, (k + 1) % SIDES, SIDES].map(|i| base + i)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_bough_card_keeps_one_valid_tile_and_snow_load() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        for rich in [false, true] {
            let kit = Kit::read(&file, rich).unwrap();
            assert!(kit.sheets.color.width >= 512, "expected baked tree sheets, got fallback {}px", kit.sheets.color.width);
            assert!(kit.sheets.detail.width >= 512);
            assert!(kit.sheets.snow.width >= 512);
            let mut tested = 0;
            for tree in kit.items.iter().filter(|i| i.name.starts_with("spruce")) {
                let (first, count) = tree.spans[0];
                let mut tiles = std::collections::BTreeSet::new();
                for face in kit.indices[first as usize..(first + count) as usize].as_chunks::<3>().0 {
                    let start = kit.corners[face[0] as usize];
                    if start.normal[3] != BOUGH { continue; }
                    assert!(face.iter().all(|&v| kit.corners[v as usize].color[0] == start.color[0]));
                    let tile = start.color[0] & 7;
                    assert!(tile <= TILE_END, "{}: bad tile {tile}", tree.name);
                    tiles.insert(tile);
                }
                assert!(tiles.len() >= 4, "{}: expected diverse bough tiles, got {tiles:?}", tree.name);
                // Middle and far tiers use compact 8-view crossed impostors (6 and 4 triangles).
                assert_eq!(tree.spans[1].1, 18, "{}: middle impostor should be 6 tris", tree.name);
                assert_eq!(tree.spans[2].1, 12, "{}: far impostor should be 4 tris", tree.name);
                tested += 1;
            }
            assert!(tested >= 6, "expected white, young, and black spruces, got {tested}");
        }
    }

    #[test]
    fn a_spruce_keeps_its_size_and_stays_under_triangle_budget() {
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/scenery/scenery.gws")).unwrap();
        // Fewer triangles than before on both TV (< 750 vs ~860) and Mac (< 1350 vs ~1540).
        for (rich, most) in [(false, 750u32), (true, 1_350u32)] {
            let kit = Kit::read(&file, rich).unwrap();
            for tree in kit.items.iter().filter(|i| i.name.starts_with("spruce")) {
                let (first, count) = tree.spans[0];
                let corners: Vec<_> = kit.indices[first as usize..(first + count) as usize]
                    .iter()
                    .map(|i| kit.corners[*i as usize])
                    .collect();
                assert!(count / 3 <= most, "{}: {} triangles (max {most})", tree.name, count / 3);
                let top = corners.iter().map(|c| c.at[1]).fold(f32::MIN, f32::max);
                let out = corners.iter().map(|c| c.at[0].hypot(c.at[2])).fold(0.0, f32::max);
                assert!((top / tree.height() - 1.0).abs() < 0.08, "{}: {top} against {}", tree.name, tree.height());
                assert!((0.65..1.45).contains(&(out / tree.spread())), "{}: {out} against {}", tree.name, tree.spread());
                assert!(corners.iter().filter(|c| c.normal[3] == BOUGH).all(|c| c.at[1] >= 0.0), "{}", tree.name);
            }
        }
    }

    #[test]
    fn versions_constant_matches_three_tiers() {
        assert_eq!(super::super::kit::VERSIONS, 3);
    }
}
