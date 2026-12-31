//! Real sky catalogue from the Yale Bright Star Catalogue, 5th Revised Ed. (Hoffleit & Warren 1991, VizieR V/50).
//!
//! Decodes `core/assets/sky/bsc5.bin` (9,096 stars, complete to visual magnitude 6.5) into GPU-ready star instances
//! with unit directions on the J2000 celestial sphere (rotated rigidly into space world coordinates without mirroring),
//! exact visual-magnitude photopic flux (`10^(-0.4 * Vmag)`), and physical blackbody linear sRGB colour derived from
//! the catalogued `B-V` colour index via Ballesteros (2012) and the CIE 1931 Planckian locus.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

const BSC5_BYTES: &[u8] = include_bytes!("../../../assets/sky/bsc5.bin");

/// One decoded catalogue star ready for GPU instancing (32 bytes, 16-byte aligned).
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct StarInstance {
    /// Unit direction on the sky in space world coordinates (xyz), and visual magnitude `Vmag` (w).
    pub dir_mag: [f32; 4],
    /// Linear sRGB colour normalized to unit photopic luminance (rgb), and relative photopic flux `10^(-0.4 * Vmag)` (a).
    pub col_flux: [f32; 4],
}

/// Real J2000 Galactic coordinate axes in the same space world frame as [`stars`].
#[derive(Clone, Copy, Debug)]
pub struct GalacticFrame {
    /// Unit vector toward the Galactic North Pole (l=any, b=+90 deg).
    pub north: [f32; 3],
    /// Unit vector toward the Galactic Centre (Sagittarius, l=0 deg, b=0 deg).
    pub centre: [f32; 3],
    /// Unit vector along Galactic longitude l=90 deg, b=0 deg (Cygnus).
    pub east: [f32; 3],
}

/// One raw catalogue record decoded from `bsc5.bin`.
#[derive(Clone, Copy, Debug)]
pub struct StarRecord {
    pub ra_rad: f64,
    pub dec_rad: f64,
    pub vmag: f32,
    pub bv: f32,
}

// J2000 equatorial coordinates of the Galactic North Pole and Galactic Centre (IAU 1958 / Hipparcos).
const GAL_NORTH_RA_DEG: f64 = 192.85948;
const GAL_NORTH_DEC_DEG: f64 = 27.12825;
const GAL_CENTRE_RA_DEG: f64 = 266.40510;
const GAL_CENTRE_DEC_DEG: f64 = -28.93617;

/// Convert J2000 `(ra, dec)` in radians to a unit vector in Guns Only's left-handed coordinate frame
/// (`+X right, +Y up, +Z forward`), preserving true un-mirrored constellations as seen from inside the sphere:
/// facing `(ra=0, dec=0)` (+Z), North (`dec>0`) is up (+Y) and East (`ra>0`) is to the left (-X).
fn eq_to_lh(ra: f64, dec: f64) -> [f64; 3] {
    let (sd, cd) = dec.sin_cos();
    let (sa, ca) = ra.sin_cos();
    [-cd * sa, sd, cd * ca]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f64; 3]) -> [f64; 3] {
    let inv = 1.0 / dot(a, a).sqrt().max(1e-12);
    [a[0] * inv, a[1] * inv, a[2] * inv]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// Proper rigid rotation (`det = +1`) placing the real J2000 Galactic plane at a sweeping diagonal across
/// the asteroid and moored ship while keeping every constellation exact and un-mirrored.
fn celestial_rotation() -> [[f64; 3]; 3] {
    let deg = PI / 180.0;
    let src_n = eq_to_lh(GAL_NORTH_RA_DEG * deg, GAL_NORTH_DEC_DEG * deg);
    let src_c_raw = eq_to_lh(GAL_CENTRE_RA_DEG * deg, GAL_CENTRE_DEC_DEG * deg);
    let src_c = norm(sub(src_c_raw, scale(src_n, dot(src_c_raw, src_n))));
    let src_e = norm(cross(src_n, src_c));

    // Desired world Galactic North Pole and Galactic Centre direction (sweeping Milky Way behind the moored ship).
    let dst_n = norm([-0.38, 0.82, 0.43]);
    let hint = [0.65, 0.25, 0.72];
    let dst_c = norm(sub(hint, scale(dst_n, dot(hint, dst_n))));
    let dst_e = norm(cross(dst_n, dst_c));

    // R = [dst_c dst_e dst_n] * [src_c src_e src_n]^T (preserves handedness, det = +1).
    let mut r = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = dst_c[i] * src_c[j] + dst_e[i] * src_e[j] + dst_n[i] * src_n[j];
        }
    }
    r
}

fn mul_mat(r: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
        r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
        r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
    ]
}

/// Real J2000 Galactic basis in space world coordinates, matching [`stars`] to exact precision.
pub fn galactic_frame() -> GalacticFrame {
    let deg = PI / 180.0;
    let r = celestial_rotation();
    let n = norm(mul_mat(&r, eq_to_lh(GAL_NORTH_RA_DEG * deg, GAL_NORTH_DEC_DEG * deg)));
    let c_raw = mul_mat(&r, eq_to_lh(GAL_CENTRE_RA_DEG * deg, GAL_CENTRE_DEC_DEG * deg));
    let c = norm(sub(c_raw, scale(n, dot(c_raw, n))));
    let e = norm(cross(n, c));
    GalacticFrame {
        north: [n[0] as f32, n[1] as f32, n[2] as f32],
        centre: [c[0] as f32, c[1] as f32, c[2] as f32],
        east: [e[0] as f32, e[1] as f32, e[2] as f32],
    }
}

/// Effective blackbody temperature in Kelvin from Johnson `B-V` colour index (Ballesteros 2012, EPL 97, 34008).
pub fn bv_to_kelvin(bv: f32) -> f32 {
    let bv = bv.clamp(-0.4, 2.2);
    4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62))
}

/// Convert Johnson `B-V` colour index to linear Rec.709 / sRGB normalized to unit photopic luminance
/// (`0.2126 R + 0.7152 G + 0.0722 B == 1.0`), using Ballesteros (2012) and the Kang et al. (2002) Planckian locus.
pub fn bv_to_linear_rgb(bv: f32) -> [f32; 3] {
    let t = f64::from(bv_to_kelvin(bv)).clamp(1667.0, 25000.0);
    let x = if t <= 4000.0 {
        -0.2661239e9 / (t * t * t) - 0.2343589e6 / (t * t) + 0.8776956e3 / t + 0.179910
    } else {
        -3.0258469e9 / (t * t * t) + 2.1070379e6 / (t * t) + 0.2226347e3 / t + 0.240390
    };
    let y = if t <= 2222.0 {
        -1.1063814 * x * x * x - 1.34811020 * x * x + 2.18555832 * x - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * x * x * x - 1.37418593 * x * x + 2.09137015 * x - 0.16748867
    } else {
        3.0817580 * x * x * x - 5.87338670 * x * x + 3.75112997 * x - 0.37001483
    };
    let big_x = x / y;
    let big_y = 1.0;
    let big_z = (1.0 - x - y) / y;
    let r = (3.2406 * big_x - 1.5372 * big_y - 0.4986 * big_z).max(0.0);
    let g = (-0.9689 * big_x + 1.8758 * big_y + 0.0415 * big_z).max(0.0);
    let b = (0.0557 * big_x - 0.2040 * big_y + 1.0570 * big_z).max(0.0);
    let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b).max(1e-6);
    [(r / lum) as f32, (g / lum) as f32, (b / lum) as f32]
}

/// Decode raw records from the embedded Yale Bright Star Catalogue binary table (`bsc5.bin`).
pub fn decode_records() -> Vec<StarRecord> {
    assert!(BSC5_BYTES.len() >= 8 && &BSC5_BYTES[0..4] == b"BSC5", "corrupt bsc5.bin header");
    let count = u32::from_le_bytes(BSC5_BYTES[4..8].try_into().unwrap()) as usize;
    assert_eq!(BSC5_BYTES.len(), 8 + count * 8, "corrupt bsc5.bin length");
    let mut out = Vec::with_capacity(count);
    for chunk in BSC5_BYTES[8..].as_chunks::<8>().0 {
        let ra_u16 = u16::from_le_bytes([chunk[0], chunk[1]]);
        let dec_i16 = i16::from_le_bytes([chunk[2], chunk[3]]);
        let vmag_cmag = i16::from_le_bytes([chunk[4], chunk[5]]);
        let bv_cmag = i16::from_le_bytes([chunk[6], chunk[7]]);
        out.push(StarRecord {
            ra_rad: f64::from(ra_u16) * (TAU / 65536.0),
            dec_rad: f64::from(dec_i16) * (FRAC_PI_2 / 32767.0),
            vmag: f32::from(vmag_cmag) * 0.01,
            bv: f32::from(bv_cmag) * 0.01,
        });
    }
    out
}

/// Build the full GPU star instance table from the embedded Yale Bright Star Catalogue.
pub fn stars() -> Vec<StarInstance> {
    let r = celestial_rotation();
    decode_records()
        .into_iter()
        .map(|s| {
            let d = norm(mul_mat(&r, eq_to_lh(s.ra_rad, s.dec_rad)));
            let col = bv_to_linear_rgb(s.bv);
            // Exact Pogson magnitude scale: 10^(-0.4 * Vmag), where Vmag = 0.0 has flux 1.0 (Sirius -1.46 -> 3.84).
            let flux = 10.0_f32.powf(-0.4 * s.vmag);
            StarInstance {
                dir_mag: [d[0] as f32, d[1] as f32, d[2] as f32, s.vmag],
                col_flux: [col[0], col[1], col[2], flux],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_has_real_star_count_and_magnitude_distribution() {
        let all = stars();
        assert_eq!(all.len(), 9096, "Yale BSC5 has 9,096 valid stellar entries");
        let le65 = all.iter().filter(|s| s.dir_mag[3] <= 6.50).count();
        assert_eq!(le65, 8404);
        // Sorted brightest-first: Sirius (-1.46) is #0, Canopus (-0.72) is #1.
        assert!((all[0].dir_mag[3] - (-1.46)).abs() < 0.02, "brightest should be Sirius: {}", all[0].dir_mag[3]);
        assert!((all[1].dir_mag[3] - (-0.72)).abs() < 0.02, "second should be Canopus: {}", all[1].dir_mag[3]);

        // Verify the real sky's ~3x per magnitude step from mag 0 to mag 6.
        let mut prev = 0usize;
        for m in 0..6 {
            let cnt = all.iter().filter(|s| s.dir_mag[3] >= m as f32 && s.dir_mag[3] < (m + 1) as f32).count();
            if prev > 0 {
                let ratio = cnt as f64 / prev as f64;
                assert!((2.5..=4.0).contains(&ratio), "mag [{m}, {}) count {cnt} vs prev {prev} (ratio {ratio:.2})", m + 1);
            }
            prev = cnt;
        }
    }

    #[test]
    fn star_colours_match_spectral_physics() {
        let spica = bv_to_linear_rgb(-0.23);
        let sirius = bv_to_linear_rgb(0.00);
        let sun = bv_to_linear_rgb(0.65);
        let arcturus = bv_to_linear_rgb(1.23);
        let betelgeuse = bv_to_linear_rgb(1.85);
        // Blue stars have B > R; red stars have R > B; luminance is normalized to 1.0.
        assert!(spica[2] > spica[0] * 1.8 && sirius[2] > sirius[0] * 1.4);
        assert!(arcturus[0] > arcturus[2] * 2.0 && betelgeuse[0] > betelgeuse[2] * 4.0);
        for c in [spica, sirius, sun, arcturus, betelgeuse] {
            let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            assert!((lum - 1.0).abs() < 1e-3, "unit photopic luminance: {c:?} -> {lum}");
        }
    }

    #[test]
    fn celestial_rotation_is_proper_and_aligns_galactic_plane_with_stars() {
        let r = celestial_rotation();
        // Check orthogonality and det = +1 (no mirroring!).
        let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
            - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
        assert!((det - 1.0).abs() < 1e-9, "proper rotation det=+1, got {det}");

        let gf = galactic_frame();
        // Deneb (Vmag 1.25), Alpha Centauri (-0.01), Acrux (0.76), Altair (0.76) all lie close to the Galactic plane.
        // Verify that the average |galactic latitude| of bright stars (Vmag <= 2.0) is skewed toward the plane (< 0.45).
        let bright: Vec<_> = stars().into_iter().filter(|s| s.dir_mag[3] <= 2.0).collect();
        let mean_abs_lat: f32 = bright
            .iter()
            .map(|s| (s.dir_mag[0] * gf.north[0] + s.dir_mag[1] * gf.north[1] + s.dir_mag[2] * gf.north[2]).abs())
            .sum::<f32>()
            / bright.len() as f32;
        assert!(mean_abs_lat < 0.42, "Gould's Belt / bright stars cluster near real Galactic plane: {mean_abs_lat}");
    }

    #[test]
    fn nyquist_star_psf_is_invariant_to_subpixel_camera_motion() {
        // Exact match of fs_star's core Gaussian (sigma = 0.72 px, rad = 2.8 px):
        // integrated pixel sum must stay constant (< 0.25% variation — below 1 LSB in 8-bit display) for any fractional
        // sub-pixel shift (dx, dy) in [0, 1)^2, guaranteeing zero pixel-snapping shimmer or crawl as the camera turns.
        let psf = |dx: f64, dy: f64| -> f64 {
            let mut sum = 0.0;
            let rad2 = 2.8_f64 * 2.8_f64;
            for py in -4..=4 {
                for px in -4..=4 {
                    let rx = f64::from(px) - dx;
                    let ry = f64::from(py) - dy;
                    let r2 = rx * rx + ry * ry;
                    if r2 >= rad2 {
                        continue;
                    }
                    let core = 0.30703 * (-r2 * 0.96451).exp();
                    let t = ((rad2 - r2) / (rad2 * 0.28)).clamp(0.0, 1.0);
                    let edge = t * t * (3.0 - 2.0 * t);
                    sum += core * edge;
                }
            }
            sum
        };
        let mut lo = f64::MAX;
        let mut hi = 0.0_f64;
        for iy in 0..10 {
            for ix in 0..10 {
                let v = psf(f64::from(ix) * 0.1, f64::from(iy) * 0.1);
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
        let drift = (hi - lo) / ((hi + lo) * 0.5);
        assert!(drift < 0.0025, "sub-pixel star flux drift must be < 0.25% to prevent shimmer, got {:.4}%", drift * 100.0);
    }
}
