//! Static spruce and cedar lodges. All heights are relative to the
//! foundation on the slope. The front porch faces local positive Z.
use guns_core::{V3,v3};

pub trait Mesh {
    fn tri(&mut self, a: V3, b: V3, c: V3, rgb: [f32;3]);
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub o: V3,
    pub rx: V3,
    pub ry: V3,
    pub rz: V3,
}

impl Frame {
    // Right-handed horizontal frame rotated around +Y by yaw radians.
    // yaw = 0 => rx = +X, ry = +Y, rz = +Z (front/downhill).
    #[inline]
    pub fn yaw(o: V3, yaw: f64) -> Self {
        let (s, c) = guns_core::math::sin_cos(yaw);
        Self { o, rx: v3(c, 0.0, s), ry: v3(0.0, 1.0, 0.0), rz: v3(-s, 0.0, c) }
    }

    #[inline]
    pub fn basis(o: V3, rx: V3, ry: V3, rz: V3) -> Self {
        Self { o, rx, ry, rz }
    }

    #[inline]
    pub fn p(&self, x: f64, y: f64, z: f64) -> V3 {
        v3(
            self.o.x + self.rx.x * x + self.ry.x * y + self.rz.x * z,
            self.o.y + self.rx.y * x + self.ry.y * y + self.rz.y * z,
            self.o.z + self.rx.z * x + self.ry.z * y + self.rz.z * z,
        )
    }
}

#[inline]
pub fn quad(m: &mut impl Mesh, a: V3, b: V3, c: V3, d: V3, rgb: [f32; 3]) {
    m.tri(a, b, c, rgb);
    m.tri(a, c, d, rgb);
}

// Axis-aligned box in local Frame coordinates [x0..x1, y0..y1, z0..z1].
#[allow(clippy::too_many_arguments)] // three pairs of box limits in the local frame
pub fn fbox(m: &mut impl Mesh, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, rgb: [f32; 3], bottom: bool) {
    let p000 = f.p(x0, y0, z0);
    let p100 = f.p(x1, y0, z0);
    let p101 = f.p(x1, y0, z1);
    let p001 = f.p(x0, y0, z1);
    let p010 = f.p(x0, y1, z0);
    let p110 = f.p(x1, y1, z0);
    let p111 = f.p(x1, y1, z1);
    let p011 = f.p(x0, y1, z1);
    // +Z, -Z, +X, -X, +Y
    quad(m, p001, p101, p111, p011, rgb);
    quad(m, p100, p000, p010, p110, rgb);
    quad(m, p101, p100, p110, p111, rgb);
    quad(m, p000, p001, p011, p010, rgb);
    quad(m, p010, p011, p111, p110, rgb);
    if bottom {
        quad(m, p000, p100, p101, p001, rgb);
    }
}



const HALF_D: f64 = 6.0;
const BASE_Y: f64 = -6.0;
const ROOF_RIDGE_H: f64 = 4.0;
const ROOF_SNOW_T: f64 = 0.32;
const ROOF_DECK_T: f64 = 0.20;
const ROOF_INNER_RISE: f64 = ROOF_RIDGE_H - ROOF_SNOW_T - ROOF_DECK_T;
const ROOF_SLOPE: f64 = ROOF_INNER_RISE / HALF_D;

const C_STONE_BASE: [f32; 3] = [0.115, 0.122, 0.138];
const C_STONE_WALL: [f32; 3] = [0.195, 0.202, 0.220];
const C_STONE_CAP: [f32; 3] = [0.285, 0.292, 0.310];
const C_CEDAR_LOWER: [f32; 3] = [0.225, 0.118, 0.056];
const C_CEDAR_UPPER: [f32; 3] = [0.168, 0.085, 0.042];
const C_CEDAR_SHADOW: [f32; 3] = [0.092, 0.046, 0.025];
const C_TIMBER_DARK: [f32; 3] = [0.068, 0.036, 0.021];
const C_TIMBER_DECK: [f32; 3] = [0.135, 0.074, 0.041];
const C_GABLE_CREAM: [f32; 3] = [0.455, 0.405, 0.335];
pub const FASCIA: [f32;3] = C_SPRUCE_SLATE;
const C_SPRUCE_SLATE: [f32; 3] = [0.046, 0.118, 0.104];
const C_SOFFIT_DARK: [f32; 3] = [0.044, 0.024, 0.016];
pub const C_SNOW_TOP: [f32; 3] = [0.920, 0.948, 1.000];
pub const C_SNOW_EDGE: [f32; 3] = [0.650, 0.748, 0.885];
const C_DOOR_WOOD: [f32; 3] = [0.175, 0.058, 0.030];
const C_DOOR_GLOW: [f32; 3] = [1.000, 0.720, 0.300];
const C_WIN_FRAME: [f32; 3] = [0.054, 0.030, 0.019];
const C_WIN_SILL: [f32; 3] = [0.310, 0.255, 0.200];
const C_CHIMNEY_STONE: [f32; 3] = [0.172, 0.178, 0.195];
const C_CHIMNEY_CAP: [f32; 3] = [0.088, 0.094, 0.106];

#[derive(Clone, Copy)]
struct LodgePalette {
    roadside: bool,
    cedar_lo: [f32; 3],
    cedar_hi: [f32; 3],
    cedar_sh: [f32; 3],
    gable: [f32; 3],
    seed: u64,
}

#[derive(Clone, Copy)]
struct LodgeLayout {
    w: f64,
    h: f64,
    hotel: bool,
    detail: bool,
    plinth_h: f64,
    tower_hw: f64,
    tower_hd: f64,
    span_w: f64,
    n_bays: usize,
    bay_w: f64,
    n_floors: usize,
    porch_hw: f64,
    porch_y: f64,
    porch_z: f64,
    porch_wall_y: f64,
}

#[derive(Clone, Copy)]
struct WinRect {
    center: f64,
    y0: f64,
    y1: f64,
    half_w: f64,
    wall_coord: f64,
    sign: f64,
}

#[inline]
fn lodge_hash(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

#[inline]
fn scale_rgb(rgb: [f32; 3], k: f32) -> [f32; 3] {
    [(rgb[0] * k).clamp(0.0, 1.0), (rgb[1] * k).clamp(0.0, 1.0), (rgb[2] * k).clamp(0.0, 1.0)]
}

fn make_palette(f: &Frame, w: f64, h: f64) -> LodgePalette {
    let qx = (f.o.x * 2.0).round() as i64 as u64;
    let qz = (f.o.z * 2.0).round() as i64 as u64;
    let qw = (w * 4.0).round() as i64 as u64;
    let qh = (h * 4.0).round() as i64 as u64;
    let seed = lodge_hash(qx ^ qz.rotate_left(17) ^ qw.rotate_left(31) ^ qh.rotate_left(47));
    let k_wood = 0.90 + ((seed & 0xff) as f32 / 255.0) * 0.22;
    let k_gable = 0.93 + (((seed >> 8) & 0xff) as f32 / 255.0) * 0.14;
    LodgePalette {
        roadside: false,
        cedar_lo: scale_rgb(C_CEDAR_LOWER, k_wood),
        cedar_hi: scale_rgb(C_CEDAR_UPPER, k_wood),
        cedar_sh: scale_rgb(C_CEDAR_SHADOW, k_wood),
        gable: scale_rgb(C_GABLE_CREAM, k_gable),
        seed,
    }
}

impl LodgePalette {
    fn pane(&self, face:u64, floor:usize, bay:usize, hero:bool) -> [f32;3] {
        if self.roadside { DAY_GLASS } else { room_glass_rgb(self.seed,face,floor,bay,hero) }
    }
}

fn room_glass_rgb(seed: u64, face: u64, floor: usize, bay: usize, hero: bool) -> [f32; 3] {
    let h = lodge_hash(
        seed ^ face.wrapping_mul(0x9e37_79b9) ^ (floor as u64).wrapping_mul(0x85eb_ca6b) ^ (bay as u64).wrapping_mul(0xc2b2_ae35),
    );
    let r = (h % 100) as u32;
    if floor == 0 || hero {
        match r {
            0..=36 => [1.00, 0.67, 0.24],
            37..=62 => [0.84, 0.47, 0.15],
            63..=74 => [0.48, 0.27, 0.11],
            75..=88 => [0.068, 0.145, 0.195],
            _ => [0.045, 0.095, 0.140],
        }
    } else {
        match r {
            0..=18 => [0.98, 0.62, 0.21],
            19..=36 => [0.76, 0.42, 0.14],
            37..=47 => [0.42, 0.23, 0.10],
            48..=76 => [0.065, 0.138, 0.188],
            _ => [0.042, 0.088, 0.130],
        }
    }
}

fn compute_layout(w: f64, h: f64, hotel: bool, detail: bool) -> LodgeLayout {
    let w = w.max(6.0);
    let h = h.max(4.5);
    let tall_hotel = hotel && h >= 14.0;
    let plinth_h = if tall_hotel { 1.60 } else { 0.85 };
    let tower_hw = if !hotel {
        0.0
    } else if w >= 32.0 {
        3.4
    } else if w >= 20.0 {
        3.2
    } else {
        2.6
    };
    let tower_hd = 7.35;
    let span_w = if hotel { (w - tower_hw - 0.8).max(4.0) } else { (w - 0.9).max(4.0) };
    let target_pitch = if hotel && w >= 22.0 {
        7.2
    } else if w >= 16.0 {
        5.1
    } else {
        4.4
    };
    let raw_bays = ((2.0 * span_w) / target_pitch).round() as usize;
    let n_bays = (raw_bays | 1).clamp(3, 9);
    let bay_w = (2.0 * span_w) / n_bays as f64;
    let n_floors = if h >= 17.5 {
        4
    } else if h >= 12.0 {
        3
    } else if h >= 6.8 {
        2
    } else {
        1
    };
    let porch_hw = if tall_hotel {
        (bay_w * 1.05).clamp(4.0, 6.6)
    } else {
        (bay_w * 1.15).clamp(3.0, 5.2).min(span_w - 0.5)
    };
    let porch_y = if tall_hotel { 0.80 } else { 0.70 };
    let porch_z = HALF_D + if tall_hotel { 3.1 } else { 2.35 };
    let porch_wall_y = if tall_hotel {
        4.85
    } else if n_floors >= 2 {
        3.70
    } else {
        (h - 1.10).clamp(3.65, 4.25)
    };
    LodgeLayout {
        w,
        h,
        hotel,
        detail,
        plinth_h,
        tower_hw,
        tower_hd,
        span_w,
        n_bays,
        bay_w,
        n_floors,
        porch_hw,
        porch_y,
        porch_z,
        porch_wall_y,
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn quad_z(m: &mut impl Mesh, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, z: f64, sign_z: f64, rgb: [f32; 3]) {
    if sign_z >= 0.0 {
        quad(m, f.p(x0, y0, z), f.p(x1, y0, z), f.p(x1, y1, z), f.p(x0, y1, z), rgb);
    } else {
        quad(m, f.p(x1, y0, z), f.p(x0, y0, z), f.p(x0, y1, z), f.p(x1, y1, z), rgb);
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn quad_x(m: &mut impl Mesh, f: &Frame, x: f64, y0: f64, y1: f64, z0: f64, z1: f64, sign_x: f64, rgb: [f32; 3]) {
    if sign_x >= 0.0 {
        quad(m, f.p(x, y0, z1), f.p(x, y0, z0), f.p(x, y1, z0), f.p(x, y1, z1), rgb);
    } else {
        quad(m, f.p(x, y0, z0), f.p(x, y0, z1), f.p(x, y1, z1), f.p(x, y1, z0), rgb);
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn quad_y(m: &mut impl Mesh, f: &Frame, x0: f64, x1: f64, y: f64, z0: f64, z1: f64, sign_y: f64, rgb: [f32; 3]) {
    if sign_y >= 0.0 {
        quad(m, f.p(x0, y, z0), f.p(x0, y, z1), f.p(x1, y, z1), f.p(x1, y, z0), rgb);
    } else {
        quad(m, f.p(x0, y, z0), f.p(x1, y, z0), f.p(x1, y, z1), f.p(x0, y, z1), rgb);
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(crate) fn wall_ring(m: &mut impl Mesh, f: &Frame, x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64, rgb: [f32; 3]) {
    quad_z(m, f, x0, x1, y0, y1, z1, 1.0, rgb);
    quad_z(m, f, x0, x1, y0, y1, z0, -1.0, rgb);
    quad_x(m, f, x1, y0, y1, z0, z1, 1.0, rgb);
    quad_x(m, f, x0, y0, y1, z0, z1, -1.0, rgb);
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn gable_tri_x(m: &mut impl Mesh, f: &Frame, x: f64, y_base: f64, y_peak: f64, z_half: f64, sign_x: f64, rgb: [f32; 3]) {
    if sign_x >= 0.0 {
        m.tri(f.p(x, y_base, z_half), f.p(x, y_base, -z_half), f.p(x, y_peak, 0.0), rgb);
    } else {
        m.tri(f.p(x, y_base, -z_half), f.p(x, y_base, z_half), f.p(x, y_peak, 0.0), rgb);
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn gable_tri_z(m: &mut impl Mesh, f: &Frame, xc: f64, x_half: f64, y_base: f64, y_peak: f64, z: f64, sign_z: f64, rgb: [f32; 3]) {
    if sign_z >= 0.0 {
        m.tri(f.p(xc - x_half, y_base, z), f.p(xc + x_half, y_base, z), f.p(xc, y_peak, z), rgb);
    } else {
        m.tri(f.p(xc + x_half, y_base, z), f.p(xc - x_half, y_base, z), f.p(xc, y_peak, z), rgb);
    }
}

#[allow(clippy::too_many_arguments)]
fn diag_strut_x(m: &mut impl Mesh, f: &Frame, x: f64, z_a: f64, y_a: f64, z_b: f64, y_b: f64, half_t: f64, sign_x: f64, rgb: [f32; 3]) {
    let dz = z_b - z_a;
    let dy = y_b - y_a;
    let len = v3(dz,dy,0.).length().max(1e-4);
    let nz = -dy / len * half_t;
    let ny = dz / len * half_t;
    let p0 = f.p(x, y_a - ny, z_a - nz);
    let p1 = f.p(x, y_b - ny, z_b - nz);
    let p2 = f.p(x, y_b + ny, z_b + nz);
    let p3 = f.p(x, y_a + ny, z_a + nz);
    if sign_x < 0.0 {
        quad(m, p0, p1, p2, p3, rgb);
    } else {
        quad(m, p0, p3, p2, p1, rgb);
    }
}

#[allow(clippy::too_many_arguments)]
fn diag_strut_z(m: &mut impl Mesh, f: &Frame, z: f64, x_a: f64, y_a: f64, x_b: f64, y_b: f64, half_t: f64, rgb: [f32; 3]) {
    let dx = x_b - x_a;
    let dy = y_b - y_a;
    let len = v3(dx,dy,0.).length().max(1e-4);
    let nx = -dy / len * half_t;
    let ny = dx / len * half_t;
    let p0 = f.p(x_a - nx, y_a - ny, z);
    let p1 = f.p(x_b - nx, y_b - ny, z);
    let p2 = f.p(x_b + nx, y_b + ny, z);
    let p3 = f.p(x_a + nx, y_a + ny, z);
    quad(m, p0, p1, p2, p3, rgb);
}

#[allow(clippy::too_many_arguments)]
fn draw_plinth(m: &mut impl Mesh, f: &Frame, x0: f64, x1: f64, y_top: f64, z0: f64, z1: f64, detail: bool) {
    let pad = 0.22;
    let px0 = x0 - pad;
    let px1 = x1 + pad;
    let pz0 = z0 - pad;
    let pz1 = z1 + pad;
    if !detail {
        wall_ring(m, f, px0, px1, BASE_Y, y_top, pz0, pz1, C_STONE_WALL);
        quad_y(m, f, px0, px1, y_top, pz0, pz1, 1.0, C_STONE_CAP);
        return;
    }
    let cap_h = 0.18;
    let y_stone = (y_top - cap_h).max(0.10);
    wall_ring(m, f, px0, px1, BASE_Y, 0.0, pz0, pz1, C_STONE_BASE);
    wall_ring(m, f, px0, px1, 0.0, y_stone, pz0, pz1, C_STONE_WALL);
    let cx0 = px0 - 0.07;
    let cx1 = px1 + 0.07;
    let cz0 = pz0 - 0.07;
    let cz1 = pz1 + 0.07;
    wall_ring(m, f, cx0, cx1, y_stone, y_top, cz0, cz1, C_STONE_CAP);
    quad_y(m, f, cx0, cx1, y_top, cz0, cz1, 1.0, C_STONE_CAP);
}

fn draw_main_walls(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout, pal: &LodgePalette) {
    let x0 = -lay.w;
    let x1 = lay.w;
    let y0 = lay.plinth_h;
    let y1 = lay.h;
    let sh_y = (y1 - 0.85).max(y0 + 0.5);
    if !lay.detail {
        wall_ring(m, f, x0, x1, y0, sh_y, -HALF_D, HALF_D, pal.cedar_lo);
        wall_ring(m, f, x0, x1, sh_y, y1, -HALF_D, HALF_D, pal.cedar_sh);
        return;
    }
    let mid_y = y0 + (sh_y - y0) * 0.48;
    wall_ring(m, f, x0, x1, y0, mid_y, -HALF_D, HALF_D, pal.cedar_lo);
    wall_ring(m, f, x0, x1, mid_y, sh_y, -HALF_D, HALF_D, pal.cedar_hi);
    wall_ring(m, f, x0, x1, sh_y, y1, -HALF_D, HALF_D, pal.cedar_sh);

    // Belt course along storey transition(s).
    let bx0 = if lay.hotel { -(lay.w - lay.tower_hw) } else { x0 - 0.14 };
    let bx1 = if lay.hotel { lay.w - lay.tower_hw } else { x1 + 0.14 };
    let belt_ys: &[f64] = if lay.hotel && lay.h >= 14.0 { &[5.15, sh_y - 0.10] } else { &[mid_y] };
    for &by in belt_ys {
        let b0 = by - 0.11;
        let b1 = by + 0.11;
        for sign in [-1.0, 1.0] {
            let z_out = sign * (HALF_D + 0.13);
            quad_z(m, f, bx0, bx1, b0, b1, z_out, sign, C_TIMBER_DARK);
            if sign > 0.0 {
                quad_y(m, f, bx0, bx1, b1, HALF_D, z_out, 1.0, C_TIMBER_DECK);
            } else {
                quad_y(m, f, bx0, bx1, b1, z_out, -HALF_D, 1.0, C_TIMBER_DECK);
            }
        }
        if !lay.hotel {
            for sign in [-1.0, 1.0] {
                let x_out = sign * (lay.w + 0.13);
                quad_x(m, f, x_out, b0, b1, -HALF_D - 0.13, HALF_D + 0.13, sign, C_TIMBER_DARK);
                if sign > 0.0 {
                    quad_y(m, f, lay.w, x_out, b1, -HALF_D, HALF_D, 1.0, C_TIMBER_DECK);
                } else {
                    quad_y(m, f, x_out, -lay.w, b1, -HALF_D, HALF_D, 1.0, C_TIMBER_DECK);
                }
            }
        }
    }
}

fn draw_vertical_framing(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout) {
    let y0 = lay.plinth_h;
    let y1 = lay.h;
    if !lay.hotel {
        // Heavy corner timber posts (4 corners, 8 tris each).
        let ph = 0.20;
        for sx in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let cx = sx * (lay.w + 0.04);
                let cz = sz * (HALF_D + 0.04);
                wall_ring(m, f, cx - ph, cx + ph, y0, y1, cz - ph, cz + ph, C_TIMBER_DARK);
            }
        }
    }

    // Intermediate bay pilasters on front and back walls (3 visible faces = 6 tris each).
    let post_hw = if lay.hotel { 0.17 } else { 0.14 };
    let proj = 0.15;
    for k in 1..lay.n_bays {
        let px = -lay.span_w + k as f64 * lay.bay_w;
        for sign in [-1.0, 1.0] {
            if lay.hotel && sign < 0.0 && k.is_multiple_of(2) {
                continue;
            }
            let z_w = sign * HALF_D;
            let z_o = sign * (HALF_D + proj);
            let (za, zb) = if sign > 0.0 { (z_w, z_o) } else { (z_o, z_w) };
            quad_z(m, f, px - post_hw, px + post_hw, y0, y1, z_o, sign, C_TIMBER_DARK);
            quad_x(m, f, px + post_hw, y0, y1, za, zb, 1.0, C_TIMBER_DARK);
            quad_x(m, f, px - post_hw, y0, y1, za, zb, -1.0, C_TIMBER_DARK);
        }
    }
}

fn draw_main_roof(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout) {
    let eave_z = if lay.hotel { 1.15 } else { 1.35 };
    let z_e = HALF_D + eave_z;
    let (x0, x1) = if lay.hotel {
        // Bury the end of the ridge inside the hipped roof. Ending
        // at the wall leaves daylight above the tower eaves.
        let inset = lay.w;
        (-inset, inset)
    } else {
        (-(lay.w + 1.25), lay.w + 1.25)
    };
    let y_sof_r = lay.h + ROOF_INNER_RISE;
    let y_sof_e = lay.h - ROOF_SLOPE * eave_z;
    let y_dec_r = y_sof_r + ROOF_DECK_T;
    let y_dec_e = y_sof_e + ROOF_DECK_T;
    let y_snw_r = y_dec_r + ROOF_SNOW_T;
    let y_snw_e = y_dec_e + ROOF_SNOW_T;

    // Snow top slopes (+Z and -Z).
    quad(m, f.p(x0, y_snw_e, z_e), f.p(x1, y_snw_e, z_e), f.p(x1, y_snw_r, 0.0), f.p(x0, y_snw_r, 0.0), C_SNOW_TOP);
    quad(m, f.p(x1, y_snw_e, -z_e), f.p(x0, y_snw_e, -z_e), f.p(x0, y_snw_r, 0.0), f.p(x1, y_snw_r, 0.0), C_SNOW_TOP);

    // Shadowed underside soffits (+Z and -Z).
    quad(m, f.p(x0, y_sof_r, 0.0), f.p(x1, y_sof_r, 0.0), f.p(x1, y_sof_e, z_e), f.p(x0, y_sof_e, z_e), C_SOFFIT_DARK);
    quad(m, f.p(x1, y_sof_r, 0.0), f.p(x0, y_sof_r, 0.0), f.p(x0, y_sof_e, -z_e), f.p(x1, y_sof_e, -z_e), C_SOFFIT_DARK);

    if lay.detail {
        // Distinct snow thickness edge + dark slate fascia along both eaves.
        quad_z(m, f, x0, x1, y_dec_e, y_snw_e, z_e, 1.0, C_SNOW_EDGE);
        quad_z(m, f, x0, x1, y_dec_e, y_snw_e, -z_e, -1.0, C_SNOW_EDGE);
        quad_z(m, f, x0, x1, y_sof_e, y_dec_e, z_e, 1.0, C_SPRUCE_SLATE);
        quad_z(m, f, x0, x1, y_sof_e, y_dec_e, -z_e, -1.0, C_SPRUCE_SLATE);
    } else {
        // Combined eave thickness edge for far LOD.
        quad_z(m, f, x0, x1, y_sof_e, y_snw_e, z_e, 1.0, C_SNOW_EDGE);
        quad_z(m, f, x0, x1, y_sof_e, y_snw_e, -z_e, -1.0, C_SNOW_EDGE);
    }

    if !lay.hotel {
        // Gable roof edge thickness (snow edge + bargeboard fascia).
        let bands: &[(f64, f64, f64, f64, [f32; 3])] = if lay.detail {
            &[
                (y_dec_e, y_dec_r, y_snw_e, y_snw_r, C_SNOW_EDGE),
                (y_sof_e, y_sof_r, y_dec_e, y_dec_r, C_TIMBER_DARK),
            ]
        } else {
            &[(y_sof_e, y_sof_r, y_snw_e, y_snw_r, C_SNOW_EDGE)]
        };
        for &(ylo_e, ylo_r, yhi_e, yhi_r, col) in bands {
            // +X end
            quad(m, f.p(x1, ylo_e, z_e), f.p(x1, ylo_r, 0.0), f.p(x1, yhi_r, 0.0), f.p(x1, yhi_e, z_e), col);
            quad(m, f.p(x1, ylo_r, 0.0), f.p(x1, ylo_e, -z_e), f.p(x1, yhi_e, -z_e), f.p(x1, yhi_r, 0.0), col);
            // -X end
            quad(m, f.p(x0, ylo_r, 0.0), f.p(x0, ylo_e, z_e), f.p(x0, yhi_e, z_e), f.p(x0, yhi_r, 0.0), col);
            quad(m, f.p(x0, ylo_e, -z_e), f.p(x0, ylo_r, 0.0), f.p(x0, yhi_r, 0.0), f.p(x0, yhi_e, -z_e), col);
        }

        // Projecting heavy ridge timber beam under the gable overhang in detailed mode.
        if lay.detail {
            let r_hw = 0.17;
            let r_y0 = y_sof_r - 0.38;
            let r_y1 = y_sof_r - 0.02;
            for sign in [-1.0, 1.0] {
                let (xa, xb) = if sign > 0.0 { (lay.w, x1 + 0.18) } else { (x0 - 0.18, -lay.w) };
                quad_z(m, f, xa, xb, r_y0, r_y1, r_hw, 1.0, C_TIMBER_DARK);
                quad_z(m, f, xa, xb, r_y0, r_y1, -r_hw, -1.0, C_TIMBER_DARK);
                quad_y(m, f, xa, xb, r_y0, -r_hw, r_hw, -1.0, C_SOFFIT_DARK);
                quad_x(m, f, if sign > 0.0 { xb } else { xa }, r_y0, r_y1, -r_hw, r_hw, sign, C_TIMBER_DECK);
            }
        }
    }
}

fn draw_gables(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout, pal: &LodgePalette) {
    if lay.hotel {
        return;
    }
    let y_peak = lay.h + ROOF_INNER_RISE;
    for (idx, sign) in [-1.0, 1.0].into_iter().enumerate() {
        let gx = sign * lay.w;
        gable_tri_x(m, f, gx, lay.h, y_peak, HALF_D, sign, pal.gable);
        let glass = pal.pane(10 + idx as u64, lay.n_floors + 1, idx, true);
        if !lay.detail {
            let x_w = gx + sign * 0.08;
            quad_x(m, f, x_w, lay.h + 0.55, lay.h + 1.95, -0.95, 0.95, sign, glass);
            continue;
        }
        // Horizontal timber tie beam along gable base.
        let x_beam = gx + sign * 0.14;
        let (xa, xb) = if sign > 0.0 { (gx, x_beam) } else { (x_beam, gx) };
        quad_x(m, f, x_beam, lay.h - 0.16, lay.h + 0.16, -HALF_D, HALF_D, sign, C_TIMBER_DARK);
        quad_y(m, f, xa, xb, lay.h + 0.16, -HALF_D, HALF_D, 1.0, C_TIMBER_DECK);
        quad_y(m, f, xa, xb, lay.h - 0.16, -HALF_D, HALF_D, -1.0, C_SOFFIT_DARK);

        // Half-timber king post + diagonal V-braces on gable face.
        let x_ht = gx + sign * 0.04;
        quad_x(m, f, x_ht, lay.h + 0.16, y_peak - 0.08, -0.11, 0.11, sign, C_TIMBER_DARK);
        diag_strut_x(m, f, x_ht, 0.0, lay.h + 0.18, 2.75, lay.h + 1.80, 0.09, sign, C_TIMBER_DARK);
        diag_strut_x(m, f, x_ht, 0.0, lay.h + 0.18, -2.75, lay.h + 1.80, 0.09, sign, C_TIMBER_DARK);

        // Recessed attic gable window.
        draw_window_x(
            m,
            f,
            WinRect {
                center: 0.0,
                y0: lay.h + 0.65,
                y1: lay.h + 2.05,
                half_w: 0.85,
                wall_coord: gx,
                sign,
            },
            glass,
            true,
            false,
        );
    }
}

fn draw_window_z(m: &mut impl Mesh, f: &Frame, wr: WinRect, glass: [f32; 3], full_trim: bool, mullion: bool) {
    let s = wr.sign;
    let x0 = wr.center - wr.half_w;
    let x1 = wr.center + wr.half_w;
    let z_frame = wr.wall_coord + s * 0.03;
    let z_glass = wr.wall_coord + s * 0.055;

    // Recessed dark frame surround + glass pane.
    quad_z(m, f, x0 - 0.12, x1 + 0.12, wr.y0 - 0.10, wr.y1 + 0.10, z_frame, s, C_WIN_FRAME);
    quad_z(m, f, x0, x1, wr.y0, wr.y1, z_glass, s, glass);

    if glass == DAY_GLASS {
        let front = z_glass + s*0.10;
        for (u,side) in [(x0,1.),(x1,-1.)] {
            quad_x(m,f,u,wr.y0,wr.y1,z_glass.min(front),z_glass.max(front),side,C_WIN_FRAME);
            quad_z(m,f,u-0.055,u+0.055,wr.y0,wr.y1,front,s,C_TIMBER_DARK);
        }
    } else if mullion {
        let z_mul = wr.wall_coord + s * 0.075;
        quad_z(m, f, wr.center - 0.055, wr.center + 0.055, wr.y0, wr.y1, z_mul, s, C_WIN_FRAME);
    }

    if !full_trim {
        // Compact projecting lintel bar (2 tris) for secondary/back facades.
        let z_hdr = wr.wall_coord + s * 0.14;
        quad_z(m, f, x0 - 0.18, x1 + 0.18, wr.y1 + 0.06, wr.y1 + 0.22, z_hdr, s, C_TIMBER_DARK);
        return;
    }

    // Projecting timber lintel (front + underside shadow) and sill (front + top ledge).
    let z_hdr = wr.wall_coord + s * 0.18;
    let z_sill = wr.wall_coord + s * 0.21;
    let (zh0, zh1) = if s > 0.0 { (wr.wall_coord + 0.02, z_hdr) } else { (z_hdr, wr.wall_coord - 0.02) };
    let (zs0, zs1) = if s > 0.0 { (wr.wall_coord + 0.02, z_sill) } else { (z_sill, wr.wall_coord - 0.02) };

    quad_z(m, f, x0 - 0.19, x1 + 0.19, wr.y1 + 0.06, wr.y1 + 0.25, z_hdr, s, C_TIMBER_DARK);
    quad_y(m, f, x0 - 0.19, x1 + 0.19, wr.y1 + 0.06, zh0, zh1, -1.0, C_SOFFIT_DARK);

    quad_z(m, f, x0 - 0.18, x1 + 0.18, wr.y0 - 0.20, wr.y0 - 0.06, z_sill, s, C_WIN_SILL);
    quad_y(m, f, x0 - 0.18, x1 + 0.18, wr.y0 - 0.06, zs0, zs1, 1.0, C_SNOW_EDGE);
}

fn draw_window_x(m: &mut impl Mesh, f: &Frame, wr: WinRect, glass: [f32; 3], full_trim: bool, mullion: bool) {
    let s = wr.sign;
    let z0 = wr.center - wr.half_w;
    let z1 = wr.center + wr.half_w;
    let x_frame = wr.wall_coord + s * 0.03;
    let x_glass = wr.wall_coord + s * 0.055;

    quad_x(m, f, x_frame, wr.y0 - 0.10, wr.y1 + 0.10, z0 - 0.12, z1 + 0.12, s, C_WIN_FRAME);
    quad_x(m, f, x_glass, wr.y0, wr.y1, z0, z1, s, glass);

    if glass == DAY_GLASS {
        let front = x_glass + s*0.10;
        for (u,side) in [(z0,1.),(z1,-1.)] {
            quad_z(m,f,x_glass.min(front),x_glass.max(front),wr.y0,wr.y1,u,side,C_WIN_FRAME);
            quad_x(m,f,front,wr.y0,wr.y1,u-0.055,u+0.055,s,C_TIMBER_DARK);
        }
    } else if mullion {
        let x_mul = wr.wall_coord + s * 0.075;
        quad_x(m, f, x_mul, wr.y0, wr.y1, wr.center - 0.055, wr.center + 0.055, s, C_WIN_FRAME);
    }

    if !full_trim {
        let x_hdr = wr.wall_coord + s * 0.14;
        quad_x(m, f, x_hdr, wr.y1 + 0.06, wr.y1 + 0.22, z0 - 0.18, z1 + 0.18, s, C_TIMBER_DARK);
        return;
    }

    let x_hdr = wr.wall_coord + s * 0.18;
    let x_sill = wr.wall_coord + s * 0.21;
    let (xh0, xh1) = if s > 0.0 { (wr.wall_coord + 0.02, x_hdr) } else { (x_hdr, wr.wall_coord - 0.02) };
    let (xs0, xs1) = if s > 0.0 { (wr.wall_coord + 0.02, x_sill) } else { (x_sill, wr.wall_coord - 0.02) };

    quad_x(m, f, x_hdr, wr.y1 + 0.06, wr.y1 + 0.25, z0 - 0.19, z1 + 0.19, s, C_TIMBER_DARK);
    quad_y(m, f, xh0, xh1, wr.y1 + 0.06, z0 - 0.19, z1 + 0.19, -1.0, C_SOFFIT_DARK);

    quad_x(m, f, x_sill, wr.y0 - 0.20, wr.y0 - 0.06, z0 - 0.18, z1 + 0.18, s, C_WIN_SILL);
    quad_y(m, f, xs0, xs1, wr.y0 - 0.06, z0 - 0.18, z1 + 0.18, 1.0, C_SNOW_EDGE);
}

fn floor_window_band(lay: &LodgeLayout, floor: usize) -> (f64, f64) {
    if lay.n_floors == 1 {
        let y0 = lay.plinth_h + 0.65;
        let y1 = (lay.h - 1.35).clamp(y0 + 1.3, y0 + 2.05);
        return (y0, y1);
    }
    if lay.hotel && lay.h >= 14.0 {
        let usable = lay.h - lay.plinth_h - 1.8;
        let step = usable / lay.n_floors as f64;
        if floor == 0 {
            return (lay.plinth_h + 0.45, (lay.plinth_h + 2.75).min(lay.porch_wall_y - 0.35));
        }
        let base = lay.plinth_h + 0.65 + floor as f64 * step;
        return (base, base + 2.15);
    }
    let usable = lay.h - lay.plinth_h - 0.95;
    let step = usable / lay.n_floors as f64;
    let base = lay.plinth_h + 0.55 + floor as f64 * step;
    let wh = (step * 0.56).clamp(1.35, 1.95);
    (base, base + wh)
}

fn draw_main_windows(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout, pal: &LodgePalette) {
    let center_bay = lay.n_bays / 2;
    let win_hw = (lay.bay_w * 0.26).clamp(0.72, 1.35);
    let tall_hotel = lay.hotel && lay.h >= 14.0;

    for floor in 0..lay.n_floors {
        let (y0, y1) = floor_window_band(lay, floor);
        for bay in 0..lay.n_bays {
            let cx = -lay.span_w + (bay as f64 + 0.5) * lay.bay_w;
            for (face_i, sign) in [1.0, -1.0].into_iter().enumerate() {
                if sign > 0.0 && (pal.roadside || floor == 0 && bay == center_bay) {
                    continue;
                }
                let glass = pal.pane(face_i as u64, floor, bay, false);
                if !lay.detail {
                    let z = sign * (HALF_D + 0.08);
                    quad_z(m, f, cx - win_hw, cx + win_hw, y0, y1, z, sign, glass);
                    continue;
                }
                let full_trim = sign > 0.0 && (!tall_hotel || floor == 0 || bay.is_multiple_of(2));
                let mullion = sign > 0.0 && (!tall_hotel || floor == 0);
                draw_window_z(
                    m,
                    f,
                    WinRect {
                        center: cx,
                        y0,
                        y1,
                        half_w: win_hw,
                        wall_coord: sign * HALF_D,
                        sign,
                    },
                    glass,
                    full_trim,
                    mullion,
                );
            }
        }

        // Side-wall picture windows on lodges (hotels have end towers on +/-X).
        if !lay.hotel {
            for (side_i, sign) in [-1.0, 1.0].into_iter().enumerate() {
                let glass = pal.pane(2 + side_i as u64, floor, 0, floor == 0);
                let side_hw = 1.15;
                if !lay.detail {
                    let x = sign * (lay.w + 0.08);
                    quad_x(m, f, x, y0, y1, -side_hw, side_hw, sign, glass);
                } else {
                    draw_window_x(
                        m,
                        f,
                        WinRect {
                            center: 0.0,
                            y0,
                            y1,
                            half_w: side_hw,
                            wall_coord: sign * lay.w,
                            sign,
                        },
                        glass,
                        true,
                        true,
                    );
                }
            }
        }
    }
}

fn draw_porch_and_entry(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout) {
    let pw = lay.porch_hw;
    let py = lay.porch_y;
    let pz = lay.porch_z;
    let tall_hotel = lay.hotel && lay.h >= 14.0;
    let z_wall = HALF_D;

    // Porch stone base and timber deck.
    quad_z(m, f, -pw, pw, BASE_Y, py - 0.14, pz, 1.0, C_STONE_WALL);
    quad_x(m, f, pw, BASE_Y, py - 0.14, z_wall, pz, 1.0, C_STONE_BASE);
    quad_x(m, f, -pw, BASE_Y, py - 0.14, z_wall, pz, -1.0, C_STONE_BASE);
    quad_y(m, f, -pw - 0.08, pw + 0.08, py, z_wall, pz + 0.08, 1.0, C_TIMBER_DECK);

    // Porch shed roof (snow top + fascia + shadowed soffit).
    let rx0 = -pw - 0.42;
    let rx1 = pw + 0.42;
    let rz_f = pz + 0.40;
    let y_sof_b = lay.porch_wall_y;
    let y_sof_f = y_sof_b - 0.55;
    let y_dec_b = y_sof_b + 0.15;
    let y_dec_f = y_sof_f + 0.15;
    let y_snw_b = y_dec_b + 0.24;
    let y_snw_f = y_dec_f + 0.24;

    quad(m, f.p(rx0, y_snw_f, rz_f), f.p(rx1, y_snw_f, rz_f), f.p(rx1, y_snw_b, z_wall), f.p(rx0, y_snw_b, z_wall), C_SNOW_TOP);
    quad(m, f.p(rx0, y_sof_b, z_wall), f.p(rx1, y_sof_b, z_wall), f.p(rx1, y_sof_f, rz_f), f.p(rx0, y_sof_f, rz_f), C_SOFFIT_DARK);
    quad_z(m, f, rx0, rx1, y_dec_f, y_snw_f, rz_f, 1.0, C_SNOW_EDGE);
    quad_z(m, f, rx0, rx1, y_sof_f, y_dec_f, rz_f, 1.0, C_TIMBER_DARK);
    // Porch roof side edges (+X and -X).
    quad(m, f.p(rx1, y_sof_f, rz_f), f.p(rx1, y_sof_b, z_wall), f.p(rx1, y_snw_b, z_wall), f.p(rx1, y_snw_f, rz_f), C_SNOW_EDGE);
    quad(m, f.p(rx0, y_sof_b, z_wall), f.p(rx0, y_sof_f, rz_f), f.p(rx0, y_snw_f, rz_f), f.p(rx0, y_snw_b, z_wall), C_SNOW_EDGE);

    // Front entry door + warm transom.
    let door_hw = if tall_hotel { 1.35 } else { 0.88 };
    let door_y0 = if tall_hotel { py } else { lay.plinth_h };
    let door_y1 = (door_y0 + if tall_hotel { 2.75 } else { 2.15 }).min(y_sof_b - 0.55);
    let z_portal = if tall_hotel { z_wall + 0.40 } else { z_wall + 0.04 };

    if !lay.detail {
        quad_z(m, f, -door_hw, door_hw, door_y0, door_y1, z_portal + 0.05, 1.0, C_DOOR_WOOD);
        quad_z(m, f, -door_hw, door_hw, door_y1 + 0.05, door_y1 + 0.42, z_portal + 0.05, 1.0, C_DOOR_GLOW);
        return;
    }

    // Porch deck front timber fascia lip.
    quad_z(m, f, -pw - 0.08, pw + 0.08, py - 0.14, py, pz + 0.08, 1.0, C_TIMBER_DARK);

    // Broad front entry steps descending toward +Z snow line.
    let step_hw = (door_hw + 0.65).min(pw - 0.8);
    let step_mid_y = py * 0.52;
    fbox(m, f, -step_hw, step_hw, BASE_Y, step_mid_y, pz, pz + 0.52, C_STONE_CAP, false);
    fbox(m, f, -step_hw - 0.15, step_hw + 0.15, BASE_Y, 0.14, pz + 0.52, pz + 1.02, C_STONE_WALL, false);

    // Timber porch support posts (2 outer corners + 2 flanking the entry opening).
    let post_hw = if tall_hotel { 0.19 } else { 0.14 };
    let post_z = pz - 0.14;
    let post_top = y_sof_f + 0.06;
    for px in [-(pw - 0.20), -step_hw, step_hw, pw - 0.20] {
        wall_ring(m, f, px - post_hw, px + post_hw, py, post_top, post_z - post_hw, post_z + post_hw, C_TIMBER_DARK);
    }

    // Porch railings on left and right of entry steps + side returns.
    let rail_hi = py + 0.96;
    let rail_lo = py + 0.18;
    let rz = post_z;
    for &(xa, xb) in &[(-(pw - 0.20), -step_hw), (step_hw, pw - 0.20)] {
        if xb - xa > 0.45 {
            // Top handrail + bottom rail + alpine X-brace.
            quad_z(m, f, xa, xb, rail_hi - 0.10, rail_hi, rz + 0.06, 1.0, C_TIMBER_DARK);
            quad_y(m, f, xa, xb, rail_hi, rz - 0.06, rz + 0.06, 1.0, C_TIMBER_DECK);
            quad_z(m, f, xa, xb, rail_lo, rail_lo + 0.09, rz + 0.05, 1.0, C_TIMBER_DARK);
            diag_strut_z(m, f, rz, xa + 0.08, rail_lo + 0.08, xb - 0.08, rail_hi - 0.10, 0.055, C_TIMBER_DARK);
            diag_strut_z(m, f, rz, xa + 0.08, rail_hi - 0.10, xb - 0.08, rail_lo + 0.08, 0.055, C_TIMBER_DARK);
        }
    }
    for sign in [-1.0, 1.0] {
        let sx = sign * (pw - 0.20);
        quad_x(m, f, sx + sign * 0.05, rail_hi - 0.10, rail_hi, z_wall, rz, sign, C_TIMBER_DARK);
        quad_y(m, f, sx - 0.06, sx + 0.06, rail_hi, z_wall, rz, 1.0, C_TIMBER_DECK);
        quad_x(m, f, sx + sign * 0.05, rail_lo, rail_lo + 0.09, z_wall, rz, sign, C_TIMBER_DARK);
        let mid_r = 0.5 * (rail_lo + rail_hi);
        quad_x(m, f, sx + sign * 0.04, mid_r - 0.04, mid_r + 0.04, z_wall, rz, sign, C_TIMBER_DARK);
    }

    // Grand entry portal surround + carved door + glowing sidelights & transom.
    let frame_hw = door_hw + 0.58;
    let trans_y1 = (door_y1 + 0.46).min(y_sof_b - 0.14);
    if tall_hotel {
        // Projecting stone-and-timber lobby portal cleanly bridges past the 0.22m stone plinth.
        fbox(m, f, -frame_hw - 0.24, frame_hw + 0.24, py, trans_y1 + 0.22, z_wall, z_portal, C_TIMBER_DARK, false);
    } else {
        // Timber surround flush on main wall above plinth.
        quad_z(m, f, -frame_hw, frame_hw, door_y0, trans_y1 + 0.16, z_portal, 1.0, C_TIMBER_DARK);
    }
    let z_face = z_portal + 0.04;
    quad_z(m, f, -door_hw, door_hw, door_y0, door_y1, z_face, 1.0, C_DOOR_WOOD);
    quad_z(m, f, -0.05, 0.05, door_y0, door_y1, z_face + 0.025, 1.0, C_TIMBER_DARK);
    quad_z(m, f, -frame_hw + 0.14, frame_hw - 0.14, door_y1 + 0.06, trans_y1, z_face, 1.0, C_DOOR_GLOW);
    // Warm sidelights flanking the carved entrance door.
    let sl_in = door_hw + 0.10;
    let sl_out = frame_hw - 0.12;
    if sl_out > sl_in + 0.12 {
        quad_z(m, f, sl_in, sl_out, door_y0 + 0.35, door_y1 - 0.10, z_face, 1.0, C_DOOR_GLOW);
        quad_z(m, f, -sl_out, -sl_in, door_y0 + 0.35, door_y1 - 0.10, z_face, 1.0, C_DOOR_GLOW);
    }
}

fn draw_chimney(m: &mut impl Mesh, f: &Frame, cx: f64, h: f64, detail: bool) {
    let hw = 0.72;
    let z0 = -2.75;
    let z1 = -1.25;
    let y_bot = h + 0.85;
    let y_top = h + 5.15;

    wall_ring(m, f, cx - hw, cx + hw, y_bot, y_top, z0, z1, C_CHIMNEY_STONE);
    if !detail {
        quad_y(m, f, cx - hw, cx + hw, y_top, z0, z1, 1.0, C_CHIMNEY_CAP);
        return;
    }
    // Projecting stone collar band + dark wrought-iron chimney crown.
    let cw = hw + 0.13;
    fbox(m, f, cx - cw, cx + cw, y_top - 0.42, y_top - 0.14, z0 - 0.13, z1 + 0.13, C_STONE_CAP, true);
    fbox(m, f, cx - cw - 0.04, cx + cw + 0.04, y_top - 0.06, y_top + 0.14, z0 - 0.17, z1 + 0.17, C_CHIMNEY_CAP, false);
}

fn draw_dormer(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout, pal: &LodgePalette) {
    if !lay.detail || (!lay.hotel && lay.w < 16.0) {
        return;
    }
    let dw = if lay.hotel { 3.4 } else { 2.4 };
    let z_wall = HALF_D + 0.06;
    let z_front = HALF_D + 0.95;
    let y_eave_sof = lay.h + 1.05;
    let y_ridge_sof = lay.h + 2.95;
    let y_eave_dec = y_eave_sof + 0.18;
    let y_ridge_dec = y_ridge_sof + 0.18;
    let y_eave_snw = y_eave_dec + 0.28;
    let y_ridge_snw = y_ridge_dec + 0.28;
    // Back vertices strictly below main snow plane (y_snow = h + 4.0 - 0.58 * z).
    let z_ridge_back = 0.72;
    let z_eave_back = 3.85;
    let x_e = dw + 0.58;

    // Dormer front wall + cream alpine gable + triangular side cheeks anchored into roof.
    quad_z(m, f, -dw, dw, lay.h - 0.15, y_eave_sof, z_wall, 1.0, pal.gable);
    gable_tri_z(m, f, 0.0, dw, y_eave_sof, y_ridge_sof, z_wall, 1.0, pal.gable);
    m.tri(f.p(dw, lay.h - 0.15, z_wall), f.p(dw, y_eave_sof, z_eave_back), f.p(dw, y_eave_sof, z_wall), pal.cedar_sh);
    m.tri(f.p(-dw, lay.h - 0.15, z_wall), f.p(-dw, y_eave_sof, z_wall), f.p(-dw, y_eave_sof, z_eave_back), pal.cedar_sh);

    // Cross-gable roof: snow slopes + shadowed soffits + front snow edge + dark bargeboards.
    quad(
        m,
        f.p(x_e, y_eave_snw, z_front),
        f.p(x_e, y_eave_snw, z_eave_back),
        f.p(0.0, y_ridge_snw, z_ridge_back),
        f.p(0.0, y_ridge_snw, z_front),
        C_SNOW_TOP,
    );
    quad(
        m,
        f.p(-x_e, y_eave_snw, z_eave_back),
        f.p(-x_e, y_eave_snw, z_front),
        f.p(0.0, y_ridge_snw, z_front),
        f.p(0.0, y_ridge_snw, z_ridge_back),
        C_SNOW_TOP,
    );
    quad(
        m,
        f.p(0.0, y_ridge_sof, z_front),
        f.p(0.0, y_ridge_sof, z_ridge_back),
        f.p(x_e, y_eave_sof, z_eave_back),
        f.p(x_e, y_eave_sof, z_front),
        C_SOFFIT_DARK,
    );
    quad(
        m,
        f.p(0.0, y_ridge_sof, z_ridge_back),
        f.p(0.0, y_ridge_sof, z_front),
        f.p(-x_e, y_eave_sof, z_front),
        f.p(-x_e, y_eave_sof, z_eave_back),
        C_SOFFIT_DARK,
    );

    for &(ylo_e, ylo_r, yhi_e, yhi_r, col) in &[
        (y_eave_dec, y_ridge_dec, y_eave_snw, y_ridge_snw, C_SNOW_EDGE),
        (y_eave_sof, y_ridge_sof, y_eave_dec, y_ridge_dec, C_TIMBER_DARK),
    ] {
        quad(m, f.p(0.0, ylo_r, z_front), f.p(x_e, ylo_e, z_front), f.p(x_e, yhi_e, z_front), f.p(0.0, yhi_r, z_front), col);
        quad(m, f.p(-x_e, ylo_e, z_front), f.p(0.0, ylo_r, z_front), f.p(0.0, yhi_r, z_front), f.p(-x_e, yhi_e, z_front), col);
    }

    // Half-timber horizontal tie + glowing panoramic dormer window.
    quad_z(m, f, -dw, dw, y_eave_sof - 0.14, y_eave_sof + 0.08, z_wall + 0.04, 1.0, C_TIMBER_DARK);
    let glass = pal.pane(21, lay.n_floors + 2, 0, true);
    draw_window_z(
        m,
        f,
        WinRect {
            center: 0.0,
            y0: lay.h + 0.15,
            y1: y_eave_sof + 0.95,
            half_w: (dw * 0.42).clamp(0.85, 1.35),
            wall_coord: z_wall,
            sign: 1.0,
        },
        glass,
        true,
        true,
    );
}

fn draw_hotel_tower(m: &mut impl Mesh, f: &Frame, lay: &LodgeLayout, pal: &LodgePalette, sign_x: f64) {
    let xc = sign_x * lay.w;
    let tw = lay.tower_hw;
    let td = lay.tower_hd;
    let x0 = xc - tw;
    let x1 = xc + tw;
    let z0 = -td;
    let z1 = td;
    let th = lay.h + if lay.h >= 14.0 { 2.4 } else { 1.6 };

    // Stone plinth anchoring the tower into the hillside.
    draw_plinth(m, f, x0, x1, lay.plinth_h, z0, z1, lay.detail);

    // Tower timber body + upper alpine half-timbered belvedere band.
    let belv_y = (th - 2.3).max(lay.plinth_h + 1.5);
    if !lay.detail {
        wall_ring(m, f, x0, x1, lay.plinth_h, belv_y, z0, z1, pal.cedar_hi);
        wall_ring(m, f, x0, x1, belv_y, th, z0, z1, pal.gable);
    } else {
        let mid_y = lay.plinth_h + (belv_y - lay.plinth_h) * 0.45;
        wall_ring(m, f, x0, x1, lay.plinth_h, mid_y, z0, z1, pal.cedar_lo);
        wall_ring(m, f, x0, x1, mid_y, belv_y, z0, z1, pal.cedar_hi);
        wall_ring(m, f, x0, x1, belv_y, th, z0, z1, pal.gable);
        // Dark timber collar beam separating main shaft and upper belvedere.
        wall_ring(m, f, x0 - 0.14, x1 + 0.14, belv_y - 0.14, belv_y + 0.14, z0 - 0.14, z1 + 0.14, C_TIMBER_DARK);
        // Vertical dark timber corner pilasters on the outer tower corners.
        let ph = 0.22;
        for sz in [-1.0, 1.0] {
            let cx = xc + sign_x * (tw + 0.03);
            let cz = sz * (td + 0.03);
            wall_ring(m, f, cx - ph, cx + ph, lay.plinth_h, th, cz - ph, cz + ph, C_TIMBER_DARK);
        }
    }

    // Watertight 4-sided rectangular hip roof with deep eaves, dark slate fascia & snow thickness.
    let ov = 0.85;
    let rw = tw + ov;
    let rd = td + ov;
    let rz_half = (rd - rw).max(0.6);
    let rise = if lay.h >= 14.0 { 4.2 } else { 3.0 };
    let y_sof_e = th - 0.55;
    let y_sof_r = th + rise - ROOF_DECK_T - ROOF_SNOW_T;
    let y_dec_e = y_sof_e + ROOF_DECK_T;
    let y_dec_r = y_sof_r + ROOF_DECK_T;
    let y_snw_e = y_dec_e + ROOF_SNOW_T;
    let y_snw_r = y_dec_r + ROOF_SNOW_T;

    // 4 snow-capped hip roof slopes (+X, -X quads; +Z, -Z hip triangles).
    quad(
        m,
        f.p(xc + rw, y_snw_e, rd),
        f.p(xc + rw, y_snw_e, -rd),
        f.p(xc, y_snw_r, -rz_half),
        f.p(xc, y_snw_r, rz_half),
        C_SNOW_TOP,
    );
    quad(
        m,
        f.p(xc - rw, y_snw_e, -rd),
        f.p(xc - rw, y_snw_e, rd),
        f.p(xc, y_snw_r, rz_half),
        f.p(xc, y_snw_r, -rz_half),
        C_SNOW_TOP,
    );
    m.tri(f.p(xc - rw, y_snw_e, rd), f.p(xc + rw, y_snw_e, rd), f.p(xc, y_snw_r, rz_half), C_SNOW_TOP);
    m.tri(f.p(xc + rw, y_snw_e, -rd), f.p(xc - rw, y_snw_e, -rd), f.p(xc, y_snw_r, -rz_half), C_SNOW_TOP);

    // 4 snow edges + 4 dark slate fascia edges around the perimeter.
    if lay.detail {
        wall_ring(m, f, xc - rw, xc + rw, y_dec_e, y_snw_e, -rd, rd, C_SNOW_EDGE);
        wall_ring(m, f, xc - rw, xc + rw, y_sof_e, y_dec_e, -rd, rd, C_SPRUCE_SLATE);
    } else {
        wall_ring(m, f, xc - rw, xc + rw, y_sof_e, y_snw_e, -rd, rd, C_SNOW_EDGE);
    }

    // 4 watertight shadowed soffit quads connecting the outer eave cleanly back to the tower walls.
    // +Z soffit (downward & -Z)
    quad(m, f.p(xc - rw, y_sof_e, rd), f.p(x0, th, td), f.p(x1, th, td), f.p(xc + rw, y_sof_e, rd), C_SOFFIT_DARK);
    // -Z soffit (downward & +Z)
    quad(m, f.p(xc + rw, y_sof_e, -rd), f.p(x1, th, -td), f.p(x0, th, -td), f.p(xc - rw, y_sof_e, -rd), C_SOFFIT_DARK);
    // +X soffit (downward & -X)
    quad(m, f.p(xc + rw, y_sof_e, rd), f.p(x1, th, td), f.p(x1, th, -td), f.p(xc + rw, y_sof_e, -rd), C_SOFFIT_DARK);
    // -X soffit (downward & +X)
    quad(m, f.p(xc - rw, y_sof_e, -rd), f.p(x0, th, -td), f.p(x0, th, td), f.p(xc - rw, y_sof_e, rd), C_SOFFIT_DARK);

    // Tower windows (front +Z, outer +/-X side, and back -Z).
    let tower_id = if sign_x > 0.0 { 30 } else { 40 };
    for floor in 0..lay.n_floors {
        let (y0, y1) = floor_window_band(lay, floor);
        let g_f = room_glass_rgb(pal.seed, tower_id, floor, 0, floor == 0);
        let g_s = room_glass_rgb(pal.seed, tower_id + 1, floor, 1, false);
        let g_b = room_glass_rgb(pal.seed, tower_id + 2, floor, 2, false);
        if !lay.detail {
            quad_z(m, f, xc - 1.0, xc + 1.0, y0, y1, td + 0.08, 1.0, g_f);
            quad_z(m, f, xc - 1.0, xc + 1.0, y0, y1, -td - 0.08, -1.0, g_b);
            quad_x(m, f, xc + sign_x * (tw + 0.08), y0, y1, -1.3, 1.3, sign_x, g_s);
            continue;
        }
        draw_window_z(
            m,
            f,
            WinRect {
                center: xc,
                y0,
                y1,
                half_w: 0.98,
                wall_coord: td,
                sign: 1.0,
            },
            g_f,
            floor == 0,
            false,
        );
        draw_window_x(
            m,
            f,
            WinRect {
                center: 0.0,
                y0,
                y1,
                half_w: 1.35,
                wall_coord: xc + sign_x * tw,
                sign: sign_x,
            },
            g_s,
            false,
            false,
        );
        if floor.is_multiple_of(2) {
            draw_window_z(
                m,
                f,
                WinRect {
                    center: xc,
                    y0,
                    y1,
                    half_w: 0.98,
                    wall_coord: -td,
                    sign: -1.0,
                },
                g_b,
                false,
                false,
            );
        }
    }
}

pub fn draw(m: &mut impl Mesh, f: &Frame, w: f64, h: f64, hotel: bool, detail: bool) {
    let lay = compute_layout(w, h, hotel, detail);
    let pal = make_palette(f, lay.w, lay.h);

    draw_plinth(m, f, -lay.w, lay.w, lay.plinth_h, -HALF_D, HALF_D, lay.detail);
    draw_main_walls(m, f, &lay, &pal);
    if lay.detail {
        draw_vertical_framing(m, f, &lay);
    }
    draw_main_roof(m, f, &lay);
    draw_gables(m, f, &lay, &pal);
    draw_main_windows(m, f, &lay, &pal);
    draw_porch_and_entry(m, f, &lay);
    draw_dormer(m, f, &lay, &pal);

    if lay.hotel {
        draw_hotel_tower(m, f, &lay, &pal, -1.0);
        draw_hotel_tower(m, f, &lay, &pal, 1.0);
        if lay.w >= 20.0 {
            draw_chimney(m, f, -lay.w * 0.44, lay.h, lay.detail);
            draw_chimney(m, f, lay.w * 0.44, lay.h, lay.detail);
        } else {
            draw_chimney(m, f, -(lay.w - lay.tower_hw) * 0.55, lay.h, lay.detail);
        }
    } else {
        draw_chimney(m, f, -lay.w * 0.42, lay.h, lay.detail);
    }
}

// Distinct swatches for the opaque roadside batch. The alpine village keeps its own palette.
pub const BOARDS: [f32;3] = [0.147,0.063,0.031];
pub const TRIM: [f32;3] = [0.245,0.019,0.016];

pub fn masonry(rgb:[f32;3]) -> bool {
    [C_STONE_BASE,C_STONE_WALL,C_STONE_CAP,C_CHIMNEY_STONE].contains(&rgb)
}

pub const DAY_GLASS: [f32;3] = [0.038,0.065,0.091];

pub const DRIFT: [f32;3] = [0.79,0.87,0.96];

// Turn the last part of the snow cover over the fascia. Each station varies
// both the reach and the depth of the unsupported edge.
fn cornice(m:&mut impl Mesh, f:&Frame, w:f64, h:f64) {
    let edge = HALF_D+1.35;
    let y = h-1.35*ROOF_SLOPE+ROOF_DECK_T;
    for side in [-1.,1.] {
        let section = |i:u32| {
            let x = side*(w+1.25)*(f64::from(i)/6.-1.);
            let sag = (lodge_hash(u64::from(i+2))%11) as f64*0.015;
            let p = |z,dy| f.p(x,y+dy,side*(edge+z));
            [p(-0.74,0.74*ROOF_SLOPE+ROOF_SNOW_T),p(-0.12,0.53+sag),p(0.19+sag,0.36),
             p(0.24+sag,0.14-sag),p(0.13,0.01-sag),p(0.,0.04)]
        };
        for i in 0..12 {
            let (a,b) = (section(i),section(i+1));
            for j in 0..5 { quad(m,a[j],a[j+1],b[j+1],b[j],DRIFT); }
        }
        for i in [0,12] {
            let mut end = section(i);
            if i==12 { end.reverse(); }
            for j in 1..5 { m.tri(end[0],end[j],end[j+1],DRIFT); }
        }
    }
}

/// Front elevation of the two Free Drive day lodges. The deck is at y=0.
pub fn day(m: &mut impl Mesh, f: &Frame, w: f64, h: f64) {
    let lay = compute_layout(w,h,false,true);
    let pal = LodgePalette {
        roadside:true, cedar_lo:BOARDS, cedar_hi:BOARDS, cedar_sh:BOARDS, gable:BOARDS, ..make_palette(f,w,h)
    };
    draw_plinth(m,f,-w,w,0.6,-HALF_D,HALF_D,true);
    draw_main_walls(m,f,&lay,&pal);
    draw_vertical_framing(m,f,&lay);
    draw_main_roof(m,f,&lay);
    cornice(m,f,w,h);
    draw_gables(m,f,&lay,&pal);
    draw_main_windows(m,f,&lay,&pal);
    if w > 12. { draw_dormer(m,f,&lay,&pal); }
    draw_chimney(m,f,-w*0.68,h,true);

    // Recess the panes between heavy posts. A continuous clerestory sits above the double doors.
    let bays = if w > 12. { 11 } else { 5 };
    let pitch = (2.*w-1.)/f64::from(bays);
    for i in 0..bays {
        let x = -w+0.5+pitch*f64::from(i);
        let y = if i==bays/2 { 0. } else { 0.65 };
        let door = i==bays/2;
        let (depth,finish) = if door { (6.44,TRIM) } else { (6.47,DAY_GLASS) };
        quad_z(m,f,x,x+pitch,y,2.65,depth,1.,finish);
        quad_z(m,f,x,x+pitch,2.65,h-0.6,6.47,1.,DAY_GLASS);
        if door {
            for sign in [-1.,1.] {
                let x = sign*pitch*0.25;
                quad_z(m,f,x-0.5,x+0.5,0.78,2.34,6.47,1.,DAY_GLASS);
                let u = sign*0.17;
                fbox(m,f,u-0.035,u+0.035,0.94,1.48,6.46,6.55,[0.21,0.22,0.23],true);
            }
        }
        if i%2==0 {
            diag_strut_z(m,f,6.60,x,2.65,x+pitch*0.5,h-0.56,0.075,C_TIMBER_DARK);
            diag_strut_z(m,f,6.60,x+pitch*0.5,h-0.56,x+pitch,2.65,0.075,C_TIMBER_DARK);
        }
        fbox(m,f,x-0.16,x+0.16,0.,h-0.4,6.35,6.57,C_TIMBER_DARK,false);
        if door { fbox(m,f,-0.06,0.06,0.,2.65,6.35,6.57,C_TIMBER_DARK,false); }
    }
    fbox(m,f,w-0.66,w-0.34,0.,h-0.4,6.35,6.57,C_TIMBER_DARK,false);
    for y in [2.6,h-0.6] {
        fbox(m,f,-w,w,y,y+0.18,6.,6.62,C_TIMBER_DARK,true);
    }
    fbox(m,f,-w,w,-5.,-0.2,6.,10.,C_STONE_WALL,false);
    fbox(m,f,-w,w,-0.2,0.,6.,10.,C_TIMBER_DECK,false);
    for sign in [-1.,1.] {
        let (a,b) = if sign>0. { (2.,w) } else { (-w,-2.) };
        for y in [0.35,0.97] {
            fbox(m,f,a,b,y,y+0.1,9.78,9.94,C_TIMBER_DARK,true);
            fbox(m,f,sign*w-0.08,sign*w+0.08,y,y+0.1,6.,9.9,C_TIMBER_DARK,true);
        }
        fbox(m,f,a,b,1.065,1.15,9.755,9.965,DRIFT,false);
        fbox(m,f,sign*w-0.1,sign*w+0.1,1.065,1.15,6.,9.85,DRIFT,false);
        let count = (w-2.).ceil() as i32;
        for i in 0..=count {
            let x = a+(b-a)*f64::from(i)/f64::from(count);
            fbox(m,f,x-0.06,x+0.06,0.,1.1,9.8,9.92,C_TIMBER_DECK,false);
            fbox(m,f,x-0.08,x+0.08,1.1,1.22,9.78,9.94,DRIFT,false);
        }
    }
    for i in 0..10 {
        let z = 10.+f64::from(i)*0.36;
        let y = -0.17*f64::from(i);
        fbox(m,f,-2.,2.,-4.,y,z,z+0.36,C_TIMBER_DECK,false);
        quad_y(m,f,-2.,2.,y+0.027,z,z+0.37,1.,DRIFT);
        quad_z(m,f,-2.,2.,y-0.02,y+0.027,z+0.37,1.,DRIFT);
    }
}
