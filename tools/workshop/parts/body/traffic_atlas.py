"""Shared CC0-backed 1024x1024 PBR trim-sheet atlas for all six traffic vehicle bodies.

Every texture scan is CC0 1.0 Universal from `~/.local/state/guns-only/workshop/cc0/`
(all listed in `tools/workshop/SOURCES.md`). Outputs:
  - `traffic_color.webp`: RGB sRGB albedo, A linear roughness
  - `traffic_detail.webp`: R/G OpenGL tangent-space normal, B micro-AO, A metalness

UV convention matches glTF / WebGPU (`u` 0..1 left->right, `v` 0..1 top->bottom; note Blender
UVs use `v_bl = 1.0 - v_gl`, handled cleanly by `tile_uv_blender`).
"""

from __future__ import annotations

import math
from pathlib import Path
from typing import Dict, Tuple

import numpy as np

CC0_DIR = Path.home() / ".local/state/guns-only/workshop/cc0"

# Normalized [u0, v0, u1, v1] in image top-left coordinates (glTF TEXCOORD_0 space).
# Each tile gets a generous 6-pixel inset margin when mapped so mipmaps never bleed across tiles.
ATLAS_SIZE = 1024
TILE_RECTS_PX: Dict[str, Tuple[int, int, int, int]] = {
    "paint":        (0,   0, 512, 512),  # neutral ~0.88 metallic basecoat for runtime paint tinting
    "plastic_trim": (512, 0, 768, 256),  # dark textured bumper/cladding/molding plastic
    "chrome":       (768, 0, 1024, 256), # brushed alloy / chrome trim & wheel rims
    "tyre":         (512, 256, 768, 512),# vulcanized rubber tread & sidewall ribs
    "grille":       (768, 256, 1024, 512),# dark honeycomb / slatted radiator grille mesh
    "headlamp":     (0,   512, 256, 768),# fluted chrome headlamp reflector optics
    "taillamp":     (256, 512, 512, 768),# fluted ruby-red tail/brake reflector optics
    "interior":     (512, 512, 768, 768),# dark charcoal cabin cloth & dash vinyl
    "chassis":      (768, 512, 1024, 768),# dark steel / rubber seals / roof rack / shut lines
    "plate_0":      (0,   768, 170, 896),# AK 418 (saloon)
    "plate_1":      (170, 768, 340, 896),# AK 729 (estate)
    "plate_2":      (340, 768, 512, 896),# AK 204 (suv)
    "plate_3":      (0,   896, 170, 1024),# AK 863 (work_pickup)
    "plate_4":      (170, 896, 340, 1024),# AK 551 (van)
    "plate_5":      (340, 896, 512, 1024),# SB 114 (bus)
    "snow_cap":     (512, 768, 768, 1024),# cold granular wind-packed snow surface
    "driver":       (768, 768, 1024, 896),# dark winter parka cloth
    "driver_face":  (768, 896, 896, 1024),# warm light skin tone visible behind tinted glass
    "driver_hair":  (896, 896, 1024, 1024),# dark hair / winter knit cap
}

PLATE_CODES = [
    ("plate_0", "ALASKA", "AK 418"),
    ("plate_1", "ALASKA", "AK 729"),
    ("plate_2", "ALASKA", "AK 204"),
    ("plate_3", "ALASKA", "AK 863"),
    ("plate_4", "ALASKA", "AK 551"),
    ("plate_5", "ALASKA", "SB 114"),
]


def tile_uv_gltf(name: str, pad_px: int = 6) -> Tuple[float, float, float, float]:
    """Return `(u0, v0, u1, v1)` in glTF UV space (`v=0` top, `v=1` bottom)."""
    x0, y0, x1, y1 = TILE_RECTS_PX[name]
    s = float(ATLAS_SIZE)
    return ((x0 + pad_px) / s, (y0 + pad_px) / s, (x1 - pad_px) / s, (y1 - pad_px) / s)


def tile_uv_blender(name: str, pad_px: int = 6) -> Tuple[float, float, float, float]:
    """Return `(u0, v0_bl, u1, v1_bl)` in Blender UV space (`v=0` bottom, `v=1` top).
    Note: `v0_bl` corresponds to top of tile (`y0`), `v1_bl` to bottom (`y1`).
    """
    u0, v0, u1, v1 = tile_uv_gltf(name, pad_px=pad_px)
    return (u0, 1.0 - v0, u1, 1.0 - v1)


def _load_scan(folder: str, suffix: str, size: Tuple[int, int], mode: str = "RGB") -> np.ndarray | None:
    from PIL import Image
    base = CC0_DIR / folder
    if not base.is_dir():
        return None
    cands = sorted(base.glob(f"*_{suffix}.*"))
    if not cands:
        return None
    im = Image.open(cands[0]).convert(mode).resize(size, Image.Resampling.LANCZOS)
    return np.asarray(im, dtype=np.float32) / 255.0


def _height_to_normal(h: np.ndarray, strength: float = 1.0) -> np.ndarray:
    """Compute OpenGL tangent-space normal map `(R, G)` in `[0, 1]` from scalar height `h`."""
    gx = (np.roll(h, -1, axis=1) - np.roll(h, 1, axis=1)) * 0.5 * strength
    gy = (np.roll(h, -1, axis=0) - np.roll(h, 1, axis=0)) * 0.5 * strength
    nx = -gx
    ny = gy  # OpenGL +Y up
    nz = np.ones_like(h)
    inv = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz + 1e-8)
    return np.stack([nx * inv * 0.5 + 0.5, ny * inv * 0.5 + 0.5], axis=-1)


def _blend_normals(n_a: np.ndarray, n_b: np.ndarray, w_b: float) -> np.ndarray:
    a = n_a * 2.0 - 1.0
    b = n_b * 2.0 - 1.0
    out = a * (1.0 - w_b) + b * w_b
    return np.clip(out * 0.5 + 0.5, 0.0, 1.0)


def _paste(dst: np.ndarray, rect: Tuple[int, int, int, int], tile: np.ndarray) -> None:
    x0, y0, x1, y1 = rect
    dst[y0:y1, x0:x1] = tile


def _font(sz: int):
    from PIL import ImageFont
    p = Path("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf")
    return ImageFont.truetype(str(p), sz) if p.exists() else ImageFont.load_default()


def build_shared_atlas(color_out: Path, detail_out: Path) -> None:
    """Generate the shared 1024x1024 traffic vehicle PBR atlas and write lossless/high-Q WebP."""
    from PIL import Image, ImageDraw, ImageFilter
    S = ATLAS_SIZE
    col = np.zeros((S, S, 4), dtype=np.float32)  # RGB sRGB, A roughness
    det = np.zeros((S, S, 4), dtype=np.float32)  # RG normal, B AO, A metal
    det[..., 0] = 0.5
    det[..., 1] = 0.5
    det[..., 2] = 1.0
    det[..., 3] = 0.0

    # ---- 1. Painted metallic sheet metal (512x512, neutral ~0.88 for clean runtime paint tinting) ----
    r = TILE_RECTS_PX["paint"]
    sz = (r[2] - r[0], r[3] - r[1])
    m32_c = _load_scan("Metal032", "Color", sz, "L")
    m32_n = _load_scan("Metal032", "NormalGL", sz, "RGB")
    imp_r = _load_scan("SurfaceImperfections003", "Color", sz, "L")
    base_val = np.full(sz[::-1], 0.88, dtype=np.float32)
    if m32_c is not None:
        base_val = base_val + 0.04 * (m32_c - 0.5)
    # Subtle micro orange-peel normal from Metal032 softened heavily so reflections stay crisp!
    n_paint = np.full((sz[1], sz[0], 2), 0.5, dtype=np.float32)
    if m32_n is not None:
        n_paint = _blend_normals(n_paint, m32_n[..., :2], 0.14)
    rough_paint = np.full(sz[::-1], 0.24, dtype=np.float32)
    if imp_r is not None:
        rough_paint = rough_paint + 0.06 * (imp_r - 0.5)
    ao_paint = np.full(sz[::-1], 0.95, dtype=np.float32)
    if m32_c is not None:
        ao_paint = np.clip(ao_paint + 0.05 * (m32_c - 0.5), 0.85, 1.0)
    _paste(col, r, np.stack([base_val, base_val, base_val, np.clip(rough_paint, 0.14, 0.36)], axis=-1))
    _paste(det, r, np.stack([n_paint[..., 0], n_paint[..., 1], ao_paint, np.full(sz[::-1], 0.24, np.float32)], axis=-1))

    # ---- 2. Dark textured automotive plastic / bumper cladding (256x256, CC0 Plastic010) ----
    r = TILE_RECTS_PX["plastic_trim"]
    sz = (r[2] - r[0], r[3] - r[1])
    p10_c = _load_scan("Plastic010", "Color", sz, "L")
    p10_n = _load_scan("Plastic010", "NormalGL", sz, "RGB")
    p10_r = _load_scan("Plastic010", "Roughness", sz, "L")
    g = np.full(sz[::-1], 0.135, dtype=np.float32) + (0.03 * (p10_c - 0.5) if p10_c is not None else 0.0)
    n_pl = p10_n[..., :2] if p10_n is not None else np.full((sz[1], sz[0], 2), 0.5, np.float32)
    n_pl = _blend_normals(np.full_like(n_pl, 0.5), n_pl, 0.55)
    rg = np.clip(np.full(sz[::-1], 0.62, dtype=np.float32) + (0.12 * (p10_r - 0.5) if p10_r is not None else 0.0), 0.44, 0.80)
    ao = np.clip(np.full(sz[::-1], 0.88, dtype=np.float32) + (0.10 * (p10_c - 0.5) if p10_c is not None else 0.0), 0.72, 1.0)
    _paste(col, r, np.stack([g * 0.96, g * 1.00, g * 1.06, rg], axis=-1))
    _paste(det, r, np.stack([n_pl[..., 0], n_pl[..., 1], ao, np.full(sz[::-1], 0.04, np.float32)], axis=-1))

    # ---- 3. Brushed alloy / chrome hardware & rims (256x256, CC0 Metal038 + Metal009) ----
    r = TILE_RECTS_PX["chrome"]
    sz = (r[2] - r[0], r[3] - r[1])
    m38_c = _load_scan("Metal038", "Color", sz, "L")
    m09_n = _load_scan("Metal009", "NormalGL", sz, "RGB")
    al = np.full(sz[::-1], 0.78, dtype=np.float32) + (0.08 * (m38_c - 0.5) if m38_c is not None else 0.0)
    n_ch = _blend_normals(np.full((sz[1], sz[0], 2), 0.5, np.float32), m09_n[..., :2], 0.25) if m09_n is not None else np.full((sz[1], sz[0], 2), 0.5, np.float32)
    _paste(col, r, np.stack([al * 0.97, al * 0.99, al * 1.02, np.full(sz[::-1], 0.16, np.float32)], axis=-1))
    _paste(det, r, np.stack([n_ch[..., 0], n_ch[..., 1], np.full(sz[::-1], 0.94, np.float32), np.full(sz[::-1], 0.92, np.float32)], axis=-1))

    # ---- 4. Vulcanized tyre rubber with sculpted tread blocks & sidewall ribs (256x256, CC0 Rubber004) ----
    r = TILE_RECTS_PX["tyre"]
    sz = (r[2] - r[0], r[3] - r[1])
    rb_c = _load_scan("Rubber004", "Color", sz, "L")
    rb_n = _load_scan("Rubber004", "NormalGL", sz, "RGB")
    yy, xx = np.mgrid[0:sz[1], 0:sz[0]].astype(np.float32)
    u = xx / sz[0]
    v = yy / sz[1]
    # Directional winter-tyre tread blocks + twin circumferential water grooves
    groove = np.exp(-((u - 0.34) / 0.045) ** 2) + np.exp(-((u - 0.66) / 0.045) ** 2)
    chevron = 0.5 + 0.5 * np.sin((v * 14.0 + np.abs(u - 0.5) * 3.8) * 2.0 * math.pi)
    tread_h = np.clip((0.35 + 0.65 * (chevron > 0.30).astype(np.float32)) * (1.0 - 0.85 * np.clip(groove, 0.0, 1.0)), 0.0, 1.0)
    tread_n = _height_to_normal(tread_h, strength=1.8)
    if rb_n is not None:
        tread_n = _blend_normals(tread_n, rb_n[..., :2], 0.32)
    tyre_rgb = 0.115 + 0.035 * tread_h + (0.02 * (rb_c - 0.5) if rb_c is not None else 0.0)
    tyre_ao = np.clip(0.55 + 0.45 * tread_h, 0.45, 1.0)
    _paste(col, r, np.stack([tyre_rgb * 0.96, tyre_rgb * 0.98, tyre_rgb * 1.03, np.full(sz[::-1], 0.78, np.float32)], axis=-1))
    _paste(det, r, np.stack([tread_n[..., 0], tread_n[..., 1], tyre_ao, np.zeros(sz[::-1], np.float32)], axis=-1))

    # ---- 5. Radiator grille mesh & horizontal louvres (256x256) ----
    r = TILE_RECTS_PX["grille"]
    sz = (r[2] - r[0], r[3] - r[1])
    yy, xx = np.mgrid[0:sz[1], 0:sz[0]].astype(np.float32)
    u = xx / sz[0]
    v = yy / sz[1]
    slat = np.clip((np.sin(v * 12.0 * 2.0 * math.pi) + 0.35) * 1.6, 0.0, 1.0)
    hex_x = np.abs(np.sin((u * 18.0 + 0.5 * np.floor(v * 24.0)) * math.pi))
    mesh_h = np.clip(np.maximum(slat * 0.85, (1.0 - hex_x) * 0.55), 0.0, 1.0)
    mesh_n = _height_to_normal(mesh_h, strength=2.4)
    gr_col = 0.045 + 0.11 * mesh_h
    gr_ao = 0.28 + 0.72 * mesh_h
    _paste(col, r, np.stack([gr_col, gr_col * 1.02, gr_col * 1.06, 0.42 - 0.18 * mesh_h], axis=-1))
    _paste(det, r, np.stack([mesh_n[..., 0], mesh_n[..., 1], gr_ao, 0.20 + 0.35 * mesh_h], axis=-1))

    # ---- 6. Headlamp reflector bowl + micro-fluted polycarbonate optics (256x256) ----
    r = TILE_RECTS_PX["headlamp"]
    sz = (r[2] - r[0], r[3] - r[1])
    yy, xx = np.mgrid[0:sz[1], 0:sz[0]].astype(np.float32)
    u = (xx / sz[0]) * 2.0 - 1.0
    v = (yy / sz[1]) * 2.0 - 1.0
    # Dual circular projector / reflector bowls side-by-side + vertical micro-flutes
    d1 = np.sqrt(((u + 0.42) * 1.7) ** 2 + (v * 1.25) ** 2)
    d2 = np.sqrt(((u - 0.42) * 1.7) ** 2 + (v * 1.25) ** 2)
    d = np.minimum(d1, d2)
    bowl = np.exp(-2.6 * d * d)
    ring = np.exp(-((d - 0.78) / 0.08) ** 2)
    flute = 0.08 * np.cos(u * 26.0 * math.pi)
    hl_h = np.clip(0.55 * bowl + 0.35 * ring + flute, 0.0, 1.0)
    hl_n = _height_to_normal(hl_h, strength=1.6)
    hl_c = np.clip(0.58 + 0.34 * bowl + 0.20 * ring, 0.0, 0.98)
    hl_ao = np.clip(0.55 + 0.45 * np.clip(bowl + ring, 0.0, 1.0), 0.45, 1.0)
    _paste(col, r, np.stack([hl_c * 0.98, hl_c * 0.99, hl_c * 1.01, np.full(sz[::-1], 0.09, np.float32)], axis=-1))
    _paste(det, r, np.stack([hl_n[..., 0], hl_n[..., 1], hl_ao, np.full(sz[::-1], 0.85, np.float32)], axis=-1))

    # ---- 7. Tail / brake / turn fluted optical lens (256x256) ----
    r = TILE_RECTS_PX["taillamp"]
    sz = (r[2] - r[0], r[3] - r[1])
    yy, xx = np.mgrid[0:sz[1], 0:sz[0]].astype(np.float32)
    u = xx / sz[0]
    v = yy / sz[1]
    rib_u = 0.5 + 0.5 * np.cos(u * 22.0 * 2.0 * math.pi)
    rib_v = 0.5 + 0.5 * np.cos(v * 14.0 * 2.0 * math.pi)
    cup = np.exp(-(((u - 0.5) * 2.2) ** 2 + ((v - 0.5) * 2.2) ** 2))
    tl_h = 0.45 * rib_u + 0.25 * rib_v + 0.30 * cup
    tl_n = _height_to_normal(tl_h, strength=1.5)
    tl_r = np.clip(0.62 + 0.28 * cup + 0.08 * rib_u, 0.0, 0.98)
    tl_g = np.clip(0.06 + 0.04 * cup, 0.0, 1.0)
    tl_b = np.clip(0.04 + 0.03 * cup, 0.0, 1.0)
    tl_ao = np.clip(0.62 + 0.38 * (0.5 * rib_u + 0.5 * cup), 0.5, 1.0)
    _paste(col, r, np.stack([tl_r, tl_g, tl_b, np.full(sz[::-1], 0.14, np.float32)], axis=-1))
    _paste(det, r, np.stack([tl_n[..., 0], tl_n[..., 1], tl_ao, np.full(sz[::-1], 0.15, np.float32)], axis=-1))

    # ---- 8. Interior cabin seats / dash upholstery (256x256, CC0 Fabric084) ----
    r = TILE_RECTS_PX["interior"]
    sz = (r[2] - r[0], r[3] - r[1])
    f84_c = _load_scan("Fabric084", "Color", sz, "L")
    f84_n = _load_scan("Fabric084", "NormalGL", sz, "RGB")
    ic = 0.18 + (0.06 * (f84_c - 0.5) if f84_c is not None else 0.0)
    n_in = _blend_normals(np.full((sz[1], sz[0], 2), 0.5, np.float32), f84_n[..., :2], 0.5) if f84_n is not None else np.full((sz[1], sz[0], 2), 0.5, np.float32)
    _paste(col, r, np.stack([ic * 0.98, ic * 0.97, ic * 1.02, np.full(sz[::-1], 0.86, np.float32)], axis=-1))
    _paste(det, r, np.stack([n_in[..., 0], n_in[..., 1], np.full(sz[::-1], 0.82, np.float32), np.zeros(sz[::-1], np.float32)], axis=-1))

    # ---- 9. Dark chassis steel / rubber weatherstrips / roof rack (256x256, CC0 Metal003) ----
    r = TILE_RECTS_PX["chassis"]
    sz = (r[2] - r[0], r[3] - r[1])
    m03_c = _load_scan("Metal003", "Color", sz, "L")
    m03_n = _load_scan("Metal003", "NormalGL", sz, "RGB")
    cc = 0.08 + (0.03 * (m03_c - 0.5) if m03_c is not None else 0.0)
    n_cs = _blend_normals(np.full((sz[1], sz[0], 2), 0.5, np.float32), m03_n[..., :2], 0.4) if m03_n is not None else np.full((sz[1], sz[0], 2), 0.5, np.float32)
    _paste(col, r, np.stack([cc, cc * 1.02, cc * 1.06, np.full(sz[::-1], 0.58, np.float32)], axis=-1))
    _paste(det, r, np.stack([n_cs[..., 0], n_cs[..., 1], np.full(sz[::-1], 0.78, np.float32), np.full(sz[::-1], 0.28, np.float32)], axis=-1))

    # ---- 10. Six crisp made-up Alaska license plates (3x2 grid in bottom-left 512x256) ----
    for slot_name, header, code in PLATE_CODES:
        r = TILE_RECTS_PX[slot_name]
        w, h = r[2] - r[0], r[3] - r[1]
        # Render at 2x and downsample cleanly for razor-sharp lettering
        im = Image.new("RGB", (w * 2, h * 2), (235, 180, 36))
        dr = ImageDraw.Draw(im)
        dr.rounded_rectangle([8, 8, w * 2 - 9, h * 2 - 9], radius=16, outline=(18, 42, 82), width=10)
        # Subtle mountain silhouette
        dr.polygon([(14, h * 2 - 18), (w * 0.45, h * 1.35), (w * 0.75, h * 1.55), (w * 1.08, h * 1.18),
                    (w * 1.42, h * 1.50), (w * 1.72, h * 1.28), (w * 2 - 14, h * 2 - 18)], fill=(214, 158, 28))
        dr.text((w, 44), header, fill=(16, 38, 76), font=_font(30), anchor="mm")
        dr.text((w, h + 10), code, fill=(14, 34, 72), font=_font(66), anchor="mm")
        dr.text((w, h * 2 - 30), "THE LAST FRONTIER", fill=(18, 42, 82), font=_font(15), anchor="mm")
        im_small = im.resize((w, h), Image.Resampling.LANCZOS)
        arr = np.asarray(im_small, dtype=np.float32) / 255.0
        _paste(col, r, np.concatenate([arr, np.full((h, w, 1), 0.24, np.float32)], axis=-1))
        # Subtle stamped border normal
        emb = np.zeros((h, w), dtype=np.float32)
        emb[6:h - 6, 6:w - 6] = 0.5
        emb_n = _height_to_normal(emb, strength=0.6)
        _paste(det, r, np.stack([emb_n[..., 0], emb_n[..., 1], np.full((h, w), 0.94, np.float32), np.full((h, w), 0.12, np.float32)], axis=-1))

    # ---- 11. Granular wind-packed snow surface for parked snow_cap (256x256) ----
    r = TILE_RECTS_PX["snow_cap"]
    sz = (r[2] - r[0], r[3] - r[1])
    rng = np.random.default_rng(907)
    sn_noise = rng.normal(0.5, 0.16, size=(sz[1], sz[0])).astype(np.float32)
    sn_img = Image.fromarray(np.clip(sn_noise * 255.0, 0, 255).astype(np.uint8), mode="L")
    sn_soft = np.asarray(sn_img.filter(ImageFilter.GaussianBlur(radius=2.2)), dtype=np.float32) / 255.0
    sn_fine = np.asarray(sn_img.filter(ImageFilter.GaussianBlur(radius=0.7)), dtype=np.float32) / 255.0
    sn_h = 0.72 * sn_soft + 0.28 * sn_fine
    sn_n = _height_to_normal(sn_h, strength=1.2)
    sn_v = np.clip(0.88 + 0.08 * (sn_h - 0.5), 0.80, 0.96)
    _paste(col, r, np.stack([sn_v * 0.96, sn_v * 0.98, sn_v * 1.02, np.full(sz[::-1], 0.82, np.float32)], axis=-1))
    _paste(det, r, np.stack([sn_n[..., 0], sn_n[..., 1], np.clip(0.88 + 0.12 * sn_h, 0.80, 1.0), np.zeros(sz[::-1], np.float32)], axis=-1))

    # ---- 12. Driver dark winter parka, warm light face, and dark knit cap/hair (bottom-right 256x256) ----
    r = TILE_RECTS_PX["driver"]
    sz = (r[2] - r[0], r[3] - r[1])
    f30_c = _load_scan("Fabric030", "Color", sz, "L")
    f30_n = _load_scan("Fabric030", "NormalGL", sz, "RGB")
    dc = 0.14 + (0.04 * (f30_c - 0.5) if f30_c is not None else 0.0)
    n_dr = _blend_normals(np.full((sz[1], sz[0], 2), 0.5, np.float32), f30_n[..., :2], 0.45) if f30_n is not None else np.full((sz[1], sz[0], 2), 0.5, np.float32)
    _paste(col, r, np.stack([dc * 0.72, dc * 0.80, dc * 0.96, np.full(sz[::-1], 0.90, np.float32)], axis=-1))
    _paste(det, r, np.stack([n_dr[..., 0], n_dr[..., 1], np.full(sz[::-1], 0.84, np.float32), np.zeros(sz[::-1], np.float32)], axis=-1))

    # Warm light face tone so seated drivers/passengers read clearly behind dark tinted glass
    r = TILE_RECTS_PX["driver_face"]
    sz = (r[2] - r[0], r[3] - r[1])
    _paste(col, r, np.stack([
        np.full(sz[::-1], 0.86, np.float32),
        np.full(sz[::-1], 0.68, np.float32),
        np.full(sz[::-1], 0.56, np.float32),
        np.full(sz[::-1], 0.62, np.float32),
    ], axis=-1))
    _paste(det, r, np.stack([
        np.full(sz[::-1], 0.5, np.float32),
        np.full(sz[::-1], 0.5, np.float32),
        np.full(sz[::-1], 0.94, np.float32),
        np.zeros(sz[::-1], np.float32),
    ], axis=-1))

    # Dark winter beanie / hair top
    r = TILE_RECTS_PX["driver_hair"]
    sz = (r[2] - r[0], r[3] - r[1])
    _paste(col, r, np.stack([
        np.full(sz[::-1], 0.11, np.float32),
        np.full(sz[::-1], 0.10, np.float32),
        np.full(sz[::-1], 0.12, np.float32),
        np.full(sz[::-1], 0.92, np.float32),
    ], axis=-1))
    _paste(det, r, np.stack([
        np.full(sz[::-1], 0.5, np.float32),
        np.full(sz[::-1], 0.5, np.float32),
        np.full(sz[::-1], 0.80, np.float32),
        np.zeros(sz[::-1], np.float32),
    ], axis=-1))

    # Save WebP (high visual quality, compact size ~200-300 kB together)
    color_out.parent.mkdir(parents=True, exist_ok=True)
    detail_out.parent.mkdir(parents=True, exist_ok=True)
    col_u8 = np.clip(np.round(col * 255.0), 0, 255).astype(np.uint8)
    det_u8 = np.clip(np.round(det * 255.0), 0, 255).astype(np.uint8)
    Image.fromarray(col_u8, mode="RGBA").save(color_out, format="WEBP", quality=86, method=6)
    Image.fromarray(det_u8, mode="RGBA").save(detail_out, format="WEBP", quality=88, method=6)
    print(f"[traffic_atlas] {color_out.name}: {color_out.stat().st_size / 1e3:.1f} kB | {detail_out.name}: {detail_out.stat().st_size / 1e3:.1f} kB")


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[4]
    build_shared_atlas(
        root / "core/assets/models/traffic_color.webp",
        root / "core/assets/models/traffic_detail.webp",
    )
