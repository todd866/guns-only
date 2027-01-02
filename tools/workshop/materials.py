#!/usr/bin/env python3
"""Workshop surface recipes for Blender Cycles.

Each recipe name fills a Blender material with physically grounded layers:
  1. CC0 scan tiled at its true physical size in metres via box mapping (never UVs)
  2. Slow large-scale tone and roughness variation so no hand-sized area is flat
  3. Fine scratches and handling marks
  4. Rubbed convex edges (Bevel normal vs True Normal, gated by Ambient Occlusion)
  5. Dust and grease in concave hollows (Ambient Occlusion node)
  6. Round edge normal (Bevel node, radius per recipe in millimetres)

Material names accept optional colour and wear overrides after a colon:
    paint_satin
    paint_satin:#5b6166
    paint_satin:#5b6166,0.4
    paint_satin:0.4

Contact sheet CLI:
    blender -b --factory-startup -t 12 --python tools/workshop/materials.py -- sheet OUT.png
"""

from __future__ import annotations

import math
import os
import re
import sys
from pathlib import Path

try:
    import bpy
    import bmesh
    from mathutils import Vector
except ImportError:
    bpy = None

CC0_DEFAULT = Path.home() / ".local/state/guns-only/workshop/cc0"

# Ordered list of the 29 surface recipes (plus "screen", which the game draws on).
RECIPES: list[str] = [
    "paint_satin",
    "paint_crinkle",
    "paint_gloss",
    "metal_bare",
    "metal_anodised",
    "metal_cast",
    "metal_chrome",
    "plastic_hard",
    "plastic_soft",
    "rubber",
    "rubber_grip",
    "vinyl_coaming",
    "leather",
    "cloth_seat",
    "cloth_suit",
    "webbing",
    "carpet",
    "foam",
    "glass_dial",
    "glass_screen",
    "wood",
    "lamp",
    "lettering",
    "decal",
    "placard",
    "hazard",
    "wire",
    "hose",
    "skin_glove",
]

ALL_RECIPES: list[str] = RECIPES + ["screen"]

# Physical recipe parameters:
#   color: default sRGB hex
#   rough: (min, max) base roughness before wear/dust
#   metal: base metallic [0..1]
#   bevel_mm: physical edge round radius in millimetres (0.5..4.0)
#   scan: CC0 folder name under ~/.local/state/guns-only/workshop/cc0/
#   tile_m: physical tile size of the CC0 scan in metres
#   bump_str: micro-bump strength from scan height
#   bump_dist_mm: micro-bump physical relief depth in millimetres
#   tone_var: slow tonal variation amplitude (0..1)
#   scan_col_amt: how much of the scan's micro-luminance modulates base colour
#   edge_col: rubbed edge linear/sRGB hex (primer, bare alloy, or polished highlight)
#   edge_metal: metallic value at rubbed convex edges
#   edge_rough: roughness value at rubbed convex edges
#   edge_wear_mm: bevel detection width for edge wear in mm
#   dust_col: crevice dust/grease sRGB hex
#   dust_rough: roughness in dusty hollows
#   ao_dist_m: Ambient Occlusion sampling reach in metres
#   scratch_str: fine scratch intensity
#   coat: Principled clearcoat weight
#   coat_rough: Principled clearcoat roughness
#   ior: index of refraction
#   spec_level: Specular IOR Level
#   kind: special procedural accent ("crinkle", "knurl", "stitch", "foam", "hazard", "hose", "wood", "lamp", "placard", "glass", "screen", None)
SPECS: dict[str, dict] = {
    "paint_satin": dict(
        color="#5c6369", rough=(0.38, 0.56), metal=0.0, bevel_mm=1.2,
        scan="Metal032", tile_m=0.22, bump_str=0.16, bump_dist_mm=0.18,
        tone_var=0.10, scan_col_amt=0.11,
        edge_col="#aeb6be", edge_metal=0.55, edge_rough=0.24, edge_wear_mm=2.2,
        dust_col="#2a2b2d", dust_rough=0.88, ao_dist_m=0.045, scratch_str=0.24,
        coat=0.06, coat_rough=0.34, ior=1.48, spec_level=0.52, kind="satin_grain",
    ),
    "paint_crinkle": dict(
        color="#141619", rough=(0.50, 0.70), metal=0.0, bevel_mm=1.0,
        scan="Plaster003", tile_m=0.032, bump_str=0.40, bump_dist_mm=0.30,
        tone_var=0.07, scan_col_amt=0.10,
        edge_col="#525860", edge_metal=0.45, edge_rough=0.30, edge_wear_mm=1.8,
        dust_col="#121213", dust_rough=0.94, ao_dist_m=0.04, scratch_str=0.16,
        coat=0.0, coat_rough=0.42, ior=1.49, spec_level=0.54, kind="crinkle",
    ),
    "paint_gloss": dict(
        color="#284358", rough=(0.12, 0.25), metal=0.0, bevel_mm=1.6,
        scan="Plastic013A", tile_m=0.24, bump_str=0.08, bump_dist_mm=0.12,
        tone_var=0.14, scan_col_amt=0.10,
        edge_col="#b4bcc4", edge_metal=0.78, edge_rough=0.22, edge_wear_mm=4.6,
        dust_col="#24221e", dust_rough=0.86, ao_dist_m=0.055, scratch_str=0.50,
        coat=0.55, coat_rough=0.10, ior=1.52, spec_level=0.60, kind=None,
    ),
    "metal_bare": dict(
        color="#b8bec4", rough=(0.22, 0.38), metal=0.94, bevel_mm=1.0,
        scan="Metal009", tile_m=0.16, bump_str=0.24, bump_dist_mm=0.22,
        tone_var=0.16, scan_col_amt=0.22,
        edge_col="#e4e8ec", edge_metal=0.98, edge_rough=0.14, edge_wear_mm=3.8,
        dust_col="#44403a", dust_rough=0.80, ao_dist_m=0.05, scratch_str=0.60,
        coat=0.0, coat_rough=0.2, ior=1.5, spec_level=0.56, kind=None,
    ),
    "metal_anodised": dict(
        color="#363c43", rough=(0.28, 0.44), metal=0.86, bevel_mm=1.0,
        scan="Metal032", tile_m=0.16, bump_str=0.14, bump_dist_mm=0.14,
        tone_var=0.08, scan_col_amt=0.11,
        edge_col="#a8b0b8", edge_metal=0.96, edge_rough=0.18, edge_wear_mm=2.0,
        dust_col="#1f2022", dust_rough=0.84, ao_dist_m=0.045, scratch_str=0.26,
        coat=0.0, coat_rough=0.25, ior=1.5, spec_level=0.56, kind=None,
    ),
    "metal_cast": dict(
        color="#6e747a", rough=(0.48, 0.68), metal=0.84, bevel_mm=2.0,
        scan="Plaster003", tile_m=0.055, bump_str=0.42, bump_dist_mm=0.34,
        tone_var=0.18, scan_col_amt=0.22,
        edge_col="#cbd1d8", edge_metal=0.96, edge_rough=0.20, edge_wear_mm=5.0,
        dust_col="#2b2925", dust_rough=0.88, ao_dist_m=0.06, scratch_str=0.42,
        coat=0.0, coat_rough=0.3, ior=1.5, spec_level=0.54, kind="cast_grain",
    ),
    "metal_chrome": dict(
        color="#dce0e4", rough=(0.05, 0.14), metal=0.98, bevel_mm=0.8,
        scan="Metal038", tile_m=0.22, bump_str=0.05, bump_dist_mm=0.08,
        tone_var=0.08, scan_col_amt=0.10,
        edge_col="#f0f4f7", edge_metal=1.00, edge_rough=0.04, edge_wear_mm=3.2,
        dust_col="#4e4a44", dust_rough=0.70, ao_dist_m=0.045, scratch_str=0.35,
        coat=0.0, coat_rough=0.1, ior=1.5, spec_level=0.62, kind=None,
    ),
    "plastic_hard": dict(
        color="#2a2e33", rough=(0.30, 0.46), metal=0.0, bevel_mm=1.3,
        scan="Plastic013A", tile_m=0.14, bump_str=0.16, bump_dist_mm=0.20,
        tone_var=0.14, scan_col_amt=0.12,
        edge_col="#525860", edge_metal=0.0, edge_rough=0.18, edge_wear_mm=3.8,
        dust_col="#1c1b19", dust_rough=0.88, ao_dist_m=0.05, scratch_str=0.38,
        coat=0.08, coat_rough=0.24, ior=1.49, spec_level=0.54, kind=None,
    ),
    "plastic_soft": dict(
        color="#272a2f", rough=(0.54, 0.72), metal=0.0, bevel_mm=2.5,
        scan="Plastic010", tile_m=0.045, bump_str=0.38, bump_dist_mm=0.26,
        tone_var=0.12, scan_col_amt=0.12,
        edge_col="#454a52", edge_metal=0.0, edge_rough=0.38, edge_wear_mm=4.8,
        dust_col="#1c1a18", dust_rough=0.92, ao_dist_m=0.055, scratch_str=0.18,
        coat=0.0, coat_rough=0.4, ior=1.47, spec_level=0.46, kind="dash_grain",
    ),
    "rubber": dict(
        color="#181a1d", rough=(0.72, 0.88), metal=0.0, bevel_mm=2.2,
        scan="Rubber004", tile_m=0.06, bump_str=0.40, bump_dist_mm=0.32,
        tone_var=0.12, scan_col_amt=0.16,
        edge_col="#383c42", edge_metal=0.0, edge_rough=0.48, edge_wear_mm=4.6,
        dust_col="#292622", dust_rough=0.95, ao_dist_m=0.055, scratch_str=0.16,
        coat=0.0, coat_rough=0.5, ior=1.51, spec_level=0.42, kind=None,
    ),
    "rubber_grip": dict(
        color="#1b1d20", rough=(0.60, 0.80), metal=0.0, bevel_mm=1.8,
        scan="Rubber004", tile_m=0.06, bump_str=0.52, bump_dist_mm=0.46,
        tone_var=0.14, scan_col_amt=0.16,
        edge_col="#3f444b", edge_metal=0.0, edge_rough=0.34, edge_wear_mm=4.2,
        dust_col="#292723", dust_rough=0.94, ao_dist_m=0.045, scratch_str=0.18,
        coat=0.0, coat_rough=0.45, ior=1.51, spec_level=0.46, kind="knurl",
    ),
    "vinyl_coaming": dict(
        color="#1b1d20", rough=(0.46, 0.64), metal=0.0, bevel_mm=3.2,
        scan="ph_fabric_leather_02", tile_m=0.09, bump_str=0.52, bump_dist_mm=0.42,
        tone_var=0.15, scan_col_amt=0.20,
        edge_col="#3e434a", edge_metal=0.0, edge_rough=0.32, edge_wear_mm=5.5,
        dust_col="#24221e", dust_rough=0.92, ao_dist_m=0.065, scratch_str=0.18,
        coat=0.06, coat_rough=0.36, ior=1.48, spec_level=0.48, kind="stitch",
    ),
    "leather": dict(
        color="#563723", rough=(0.38, 0.58), metal=0.0, bevel_mm=2.8,
        scan="Leather037", tile_m=0.16, bump_str=0.40, bump_dist_mm=0.40,
        tone_var=0.18, scan_col_amt=0.26,
        edge_col="#8c6343", edge_metal=0.0, edge_rough=0.26, edge_wear_mm=5.5,
        dust_col="#281a11", dust_rough=0.88, ao_dist_m=0.055, scratch_str=0.34,
        coat=0.08, coat_rough=0.32, ior=1.48, spec_level=0.50, kind="leather",
    ),
    "cloth_seat": dict(
        color="#3f483d", rough=(0.80, 0.94), metal=0.0, bevel_mm=3.0,
        scan="Fabric084", tile_m=0.12, bump_str=0.54, bump_dist_mm=0.52,
        tone_var=0.16, scan_col_amt=0.26,
        edge_col="#616b5c", edge_metal=0.0, edge_rough=0.70, edge_wear_mm=5.5,
        dust_col="#232620", dust_rough=0.96, ao_dist_m=0.065, scratch_str=0.08,
        coat=0.0, coat_rough=0.8, ior=1.42, spec_level=0.24, kind=None,
    ),
    "cloth_suit": dict(
        color="#4b5441", rough=(0.78, 0.92), metal=0.0, bevel_mm=2.0,
        scan="Fabric030", tile_m=0.085, bump_str=0.40, bump_dist_mm=0.34,
        tone_var=0.09, scan_col_amt=0.18,
        edge_col="#646f58", edge_metal=0.0, edge_rough=0.68, edge_wear_mm=2.8,
        dust_col="#2e3328", dust_rough=0.95, ao_dist_m=0.05, scratch_str=0.04,
        coat=0.0, coat_rough=0.8, ior=1.42, spec_level=0.24, kind=None,
    ),
    "webbing": dict(
        color="#877a60", rough=(0.74, 0.88), metal=0.0, bevel_mm=1.8,
        scan="Fabric026", tile_m=0.075, bump_str=0.60, bump_dist_mm=0.55,
        tone_var=0.15, scan_col_amt=0.26,
        edge_col="#aea187", edge_metal=0.0, edge_rough=0.64, edge_wear_mm=4.2,
        dust_col="#463e30", dust_rough=0.95, ao_dist_m=0.055, scratch_str=0.08,
        coat=0.0, coat_rough=0.8, ior=1.44, spec_level=0.26, kind=None,
    ),
    "carpet": dict(
        color="#2d3138", rough=(0.86, 0.97), metal=0.0, bevel_mm=2.5,
        scan="Carpet012", tile_m=0.20, bump_str=0.68, bump_dist_mm=0.90,
        tone_var=0.18, scan_col_amt=0.28,
        edge_col="#4a5059", edge_metal=0.0, edge_rough=0.84, edge_wear_mm=5.0,
        dust_col="#24221e", dust_rough=0.98, ao_dist_m=0.075, scratch_str=0.05,
        coat=0.0, coat_rough=0.9, ior=1.40, spec_level=0.18, kind=None,
    ),
    "foam": dict(
        color="#26282b", rough=(0.84, 0.95), metal=0.0, bevel_mm=3.5,
        scan="Rubber004", tile_m=0.045, bump_str=0.46, bump_dist_mm=0.45,
        tone_var=0.14, scan_col_amt=0.20,
        edge_col="#42464c", edge_metal=0.0, edge_rough=0.76, edge_wear_mm=5.5,
        dust_col="#1b1c1e", dust_rough=0.96, ao_dist_m=0.06, scratch_str=0.06,
        coat=0.0, coat_rough=0.9, ior=1.40, spec_level=0.20, kind="foam",
    ),
    "glass_dial": dict(
        color="#070d10", rough=(0.03, 0.09), metal=0.0, bevel_mm=0.6,
        scan="SurfaceImperfections003", tile_m=0.16, bump_str=0.02, bump_dist_mm=0.04,
        tone_var=0.04, scan_col_amt=0.05,
        edge_col="#3a5458", edge_metal=0.15, edge_rough=0.14, edge_wear_mm=2.5,
        dust_col="#2a2d2c", dust_rough=0.48, ao_dist_m=0.035, scratch_str=0.30,
        coat=0.95, coat_rough=0.03, ior=1.54, spec_level=0.85, kind="glass",
    ),
    "glass_screen": dict(
        color="#081414", rough=(0.07, 0.16), metal=0.0, bevel_mm=0.6,
        scan="SurfaceImperfections003", tile_m=0.20, bump_str=0.02, bump_dist_mm=0.04,
        tone_var=0.05, scan_col_amt=0.06,
        edge_col="#264040", edge_metal=0.10, edge_rough=0.20, edge_wear_mm=2.5,
        dust_col="#242929", dust_rough=0.52, ao_dist_m=0.035, scratch_str=0.32,
        coat=0.80, coat_rough=0.06, ior=1.51, spec_level=0.72, kind="glass",
    ),
    "wood": dict(
        color="#704728", rough=(0.32, 0.50), metal=0.0, bevel_mm=2.0,
        scan="Wood049", tile_m=0.28, bump_str=0.32, bump_dist_mm=0.36,
        tone_var=0.16, scan_col_amt=0.42,
        edge_col="#9f744e", edge_metal=0.0, edge_rough=0.24, edge_wear_mm=4.5,
        dust_col="#322012", dust_rough=0.84, ao_dist_m=0.055, scratch_str=0.28,
        coat=0.22, coat_rough=0.24, ior=1.50, spec_level=0.52, kind="wood",
    ),
    "lamp": dict(
        color="#961810", rough=(0.10, 0.22), metal=0.0, bevel_mm=0.9,
        scan="Plastic013A", tile_m=0.05, bump_str=0.12, bump_dist_mm=0.16,
        tone_var=0.08, scan_col_amt=0.10,
        edge_col="#cf3a24", edge_metal=0.0, edge_rough=0.14, edge_wear_mm=2.8,
        dust_col="#360c08", dust_rough=0.68, ao_dist_m=0.035, scratch_str=0.20,
        coat=0.85, coat_rough=0.07, ior=1.56, spec_level=0.72, kind="lamp",
    ),
    "lettering": dict(
        color="#e2ddd0", rough=(0.52, 0.68), metal=0.0, bevel_mm=0.5,
        scan="Plastic013A", tile_m=0.07, bump_str=0.16, bump_dist_mm=0.18,
        tone_var=0.10, scan_col_amt=0.10,
        edge_col="#ede9dd", edge_metal=0.0, edge_rough=0.44, edge_wear_mm=2.2,
        dust_col="#807a6c", dust_rough=0.90, ao_dist_m=0.03, scratch_str=0.16,
        coat=0.0, coat_rough=0.5, ior=1.46, spec_level=0.40, kind=None,
    ),
    "decal": dict(
        color="#24282d", rough=(0.28, 0.44), metal=0.0, bevel_mm=0.6,
        scan="Plastic013A", tile_m=0.12, bump_str=0.12, bump_dist_mm=0.14,
        tone_var=0.14, scan_col_amt=0.12,
        edge_col="#5d656e", edge_metal=0.0, edge_rough=0.34, edge_wear_mm=3.0,
        dust_col="#1a1b1b", dust_rough=0.84, ao_dist_m=0.04, scratch_str=0.36,
        coat=0.18, coat_rough=0.22, ior=1.49, spec_level=0.54, kind=None,
    ),
    "placard": dict(
        color="#1d2024", rough=(0.26, 0.42), metal=0.38, bevel_mm=0.7,
        scan="Metal032", tile_m=0.14, bump_str=0.16, bump_dist_mm=0.18,
        tone_var=0.14, scan_col_amt=0.16,
        edge_col="#d6dce2", edge_metal=0.95, edge_rough=0.18, edge_wear_mm=4.0,
        dust_col="#181816", dust_rough=0.82, ao_dist_m=0.04, scratch_str=0.48,
        coat=0.12, coat_rough=0.24, ior=1.50, spec_level=0.56, kind="placard",
    ),
    "hazard": dict(
        color="#d8a218", rough=(0.38, 0.56), metal=0.0, bevel_mm=1.1,
        scan="Metal032", tile_m=0.16, bump_str=0.16, bump_dist_mm=0.18,
        tone_var=0.08, scan_col_amt=0.11,
        edge_col="#b4bac0", edge_metal=0.65, edge_rough=0.26, edge_wear_mm=1.8,
        dust_col="#24221c", dust_rough=0.90, ao_dist_m=0.045, scratch_str=0.22,
        coat=0.05, coat_rough=0.32, ior=1.48, spec_level=0.52, kind="hazard",
    ),
    "wire": dict(
        color="#384a5e", rough=(0.32, 0.48), metal=0.0, bevel_mm=0.7,
        scan="Plastic010", tile_m=0.06, bump_str=0.24, bump_dist_mm=0.22,
        tone_var=0.14, scan_col_amt=0.14,
        edge_col="#667e96", edge_metal=0.0, edge_rough=0.24, edge_wear_mm=3.0,
        dust_col="#1e2022", dust_rough=0.88, ao_dist_m=0.04, scratch_str=0.24,
        coat=0.12, coat_rough=0.26, ior=1.48, spec_level=0.52, kind=None,
    ),
    "hose": dict(
        color="#1c1f23", rough=(0.60, 0.78), metal=0.0, bevel_mm=1.6,
        scan="Rubber004", tile_m=0.065, bump_str=0.38, bump_dist_mm=0.32,
        tone_var=0.14, scan_col_amt=0.16,
        edge_col="#3c4149", edge_metal=0.0, edge_rough=0.42, edge_wear_mm=4.2,
        dust_col="#211f1b", dust_rough=0.94, ao_dist_m=0.05, scratch_str=0.16,
        coat=0.0, coat_rough=0.45, ior=1.50, spec_level=0.44, kind="hose",
    ),
    "skin_glove": dict(
        color="#525a47", rough=(0.66, 0.84), metal=0.0, bevel_mm=1.8,
        scan="Leather026", tile_m=0.065, bump_str=0.44, bump_dist_mm=0.32,
        tone_var=0.09, scan_col_amt=0.18,
        edge_col="#7c846f", edge_metal=0.0, edge_rough=0.50, edge_wear_mm=2.4,
        dust_col="#2d3128", dust_rough=0.94, ao_dist_m=0.045, scratch_str=0.10,
        coat=0.0, coat_rough=0.6, ior=1.45, spec_level=0.32, kind=None,
    ),
    "screen": dict(
        color="#050809", rough=(0.12, 0.14), metal=0.0, bevel_mm=0.5,
        scan=None, tile_m=0.25, bump_str=0.0, bump_dist_mm=0.0,
        tone_var=0.0, scan_col_amt=0.0,
        edge_col="#050809", edge_metal=0.0, edge_rough=0.12, edge_wear_mm=0.5,
        dust_col="#050809", dust_rough=0.12, ao_dist_m=0.02, scratch_str=0.0,
        coat=0.0, coat_rough=0.1, ior=1.5, spec_level=0.5, kind="screen",
    ),
}

_IMAGE_CACHE: dict[tuple[str, str], object] = {}


def srgb_to_linear_channel(c: float) -> float:
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def hex_to_linear(hex_str: str) -> tuple[float, float, float]:
    h = hex_str.strip().lstrip("#")
    if len(h) == 3:
        h = "".join(ch * 2 for ch in h)
    r, g, b = (int(h[i : i + 2], 16) / 255.0 for i in (0, 2, 4))
    return (srgb_to_linear_channel(r), srgb_to_linear_channel(g), srgb_to_linear_channel(b))


def parse_spec(name: str) -> tuple[str | None, tuple[float, float, float] | None, float | None]:
    """Parse a Blender material name like 'paint_satin:#5b6166,0.4.001'.

    Returns (recipe_name, linear_rgb_or_None, wear_or_None). If the name does not
    begin with a known recipe, recipe_name is None.
    """
    clean = re.sub(r"\.\d{3}$", "", name.strip())
    if ":" in clean:
        base, rest = clean.split(":", 1)
    else:
        base, rest = clean, ""
    base = base.strip()
    if base not in SPECS:
        return None, None, None
    color = None
    wear = None
    if rest:
        for tok in (t.strip() for t in rest.split(",") if t.strip()):
            if tok.startswith("#") and len(tok) in (4, 7):
                color = hex_to_linear(tok)
            else:
                try:
                    wear = max(0.0, min(1.0, float(tok)))
                except ValueError:
                    pass
    return base, color, wear


def _find_scan_file(scan_dir: Path, kind: str) -> Path | None:
    if not scan_dir.is_dir():
        return None
    for ext in ("jpg", "png"):
        matches = sorted(scan_dir.glob(f"*_{kind}.{ext}"))
        if matches:
            return matches[0]
    return None


def _load_image(path: Path, colorspace: str = "Non-Color"):
    key = (str(path), colorspace)
    cached = _IMAGE_CACHE.get(key)
    if cached is not None:
        try:
            _ = cached.name
            return cached
        except ReferenceError:
            _IMAGE_CACHE.pop(key, None)
    img = bpy.data.images.load(str(path), check_existing=True)
    img.colorspace_settings.name = colorspace
    _IMAGE_CACHE[key] = img
    return img


def _mix_rgba(nodes, links, blend_type="MIX", clamp=True):
    n = nodes.new("ShaderNodeMix")
    n.data_type = "RGBA"
    n.blend_type = blend_type
    n.clamp_factor = True
    n.clamp_result = clamp
    return n


def _mix_float(nodes, links, clamp=True):
    n = nodes.new("ShaderNodeMix")
    n.data_type = "FLOAT"
    n.clamp_factor = True
    n.clamp_result = clamp
    return n


def _sock(node, name, stype):
    for s in node.inputs:
        if s.name == name and s.type == stype:
            return s
    return node.inputs[name]


def _out_sock(node, name, stype):
    for s in node.outputs:
        if s.name == name and s.type == stype:
            return s
    return node.outputs[0]


def _math(nodes, op, clamp=False):
    n = nodes.new("ShaderNodeMath")
    n.operation = op
    n.use_clamp = clamp
    return n


def _map_range(nodes, fmin, fmax, tmin, tmax, clamp=True):
    n = nodes.new("ShaderNodeMapRange")
    n.clamp = clamp
    n.inputs["From Min"].default_value = fmin
    n.inputs["From Max"].default_value = fmax
    n.inputs["To Min"].default_value = tmin
    n.inputs["To Max"].default_value = tmax
    return n


def _box_tex(nodes, links, vec_out, image, blend=0.25):
    t = nodes.new("ShaderNodeTexImage")
    t.image = image
    t.projection = "BOX"
    t.projection_blend = blend
    t.extension = "REPEAT"
    links.new(vec_out, t.inputs["Vector"])
    return t


def _add_scaled_coord(nodes, links, obj_coord, tile_m: float):
    m = nodes.new("ShaderNodeMapping")
    inv = 1.0 / max(tile_m, 1e-4)
    m.inputs["Scale"].default_value = (inv, inv, inv)
    links.new(obj_coord, m.inputs["Vector"])
    return m.outputs["Vector"]


def build_material(mat_or_name, color: tuple[float, float, float] | None = None,
                   wear: float | None = None, cc0_dir: Path | None = None):
    """Fill a Blender material with the Cycles shader tree for its recipe."""
    if isinstance(mat_or_name, str):
        mat = bpy.data.materials.get(mat_or_name) or bpy.data.materials.new(mat_or_name)
    else:
        mat = mat_or_name

    recipe_name, parsed_col, parsed_wear = parse_spec(mat.name)
    if recipe_name is None:
        raise ValueError(f"Unknown workshop recipe in material name: {mat.name!r}")

    spec = SPECS[recipe_name]
    base_col = color if color is not None else (parsed_col if parsed_col is not None else hex_to_linear(spec["color"]))
    wear_amt = wear if wear is not None else (parsed_wear if parsed_wear is not None else 0.35)
    cc0 = Path(cc0_dir) if cc0_dir is not None else CC0_DEFAULT

    if mat.node_tree is None:
        mat.use_nodes = True
    tree = mat.node_tree
    nodes, links = tree.nodes, tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    # Special case: game-drawn screen
    if spec["kind"] == "screen":
        bsdf.inputs["Base Color"].default_value = (0.004, 0.006, 0.007, 1.0)
        bsdf.inputs["Roughness"].default_value = 0.12
        bsdf.inputs["Metallic"].default_value = 0.0
        bsdf.inputs["Emission Color"].default_value = (0.008, 0.035, 0.028, 1.0)
        bsdf.inputs["Emission Strength"].default_value = 0.45
        return mat

    # 3D object coordinates in true metres (never UVs)
    tc = nodes.new("ShaderNodeTexCoord")
    obj_vec = tc.outputs["Object"]
    scan_vec = _add_scaled_coord(nodes, links, obj_vec, spec["tile_m"])

    # ---- Layer 1: CC0 base scan (Color, Roughness, Displacement/Height) ----
    scan_col_out = None
    scan_rough_out = None
    scan_height_out = None
    scan_name = spec.get("scan")
    if scan_name:
        sdir = cc0 / scan_name
        p_col = _find_scan_file(sdir, "Color")
        p_rgh = _find_scan_file(sdir, "Roughness")
        p_dsp = _find_scan_file(sdir, "Displacement")
        if p_col:
            t_col = _box_tex(nodes, links, scan_vec, _load_image(p_col, "sRGB"))
            scan_col_out = t_col.outputs["Color"]
        if p_rgh:
            t_rgh = _box_tex(nodes, links, scan_vec, _load_image(p_rgh, "Non-Color"))
            scan_rough_out = t_rgh.outputs["Color"]
        if p_dsp:
            t_dsp = _box_tex(nodes, links, scan_vec, _load_image(p_dsp, "Non-Color"))
            scan_height_out = t_dsp.outputs["Color"]

    # Scratch / smudge CC0 imperfection scan (tiled at 0.28 m)
    imp_out = None
    p_imp = _find_scan_file(cc0 / "SurfaceImperfections003", "Color")
    if p_imp and spec["scratch_str"] > 0.0:
        imp_vec = _add_scaled_coord(nodes, links, obj_vec, 0.28)
        t_imp = _box_tex(nodes, links, imp_vec, _load_image(p_imp, "Non-Color"))
        imp_out = t_imp.outputs["Color"]

    # ---- Layer 2: Base colour with scan micro-variation + slow tonal shift ----
    col_val = nodes.new("ShaderNodeRGB")
    col_val.outputs[0].default_value = (*base_col, 1.0)
    cur_col = col_val.outputs[0]

    # Hazard stripes (45-degree 14 mm diagonal yellow & black bands in 3D space)
    if spec["kind"] == "hazard":
        sep = nodes.new("ShaderNodeSeparateXYZ")
        links.new(obj_vec, sep.inputs["Vector"])
        add_xy = _math(nodes, "ADD")
        links.new(sep.outputs["X"], add_xy.inputs[0])
        links.new(sep.outputs["Y"], add_xy.inputs[1])
        add_xyz = _math(nodes, "ADD")
        links.new(add_xy.outputs[0], add_xyz.inputs[0])
        links.new(sep.outputs["Z"], add_xyz.inputs[1])
        # Period 28 mm (14 mm yellow, 14 mm black)
        mul_p = _math(nodes, "MULTIPLY")
        mul_p.inputs[1].default_value = 1.0 / 0.028
        links.new(add_xyz.outputs[0], mul_p.inputs[0])
        mod = _math(nodes, "FRACT")
        links.new(mul_p.outputs[0], mod.inputs[0])
        ramp = nodes.new("ShaderNodeValToRGB")
        ramp.color_ramp.elements[0].position = 0.46
        ramp.color_ramp.elements[0].color = (0, 0, 0, 1)
        ramp.color_ramp.elements[1].position = 0.50
        ramp.color_ramp.elements[1].color = (1, 1, 1, 1)
        links.new(mod.outputs[0], ramp.inputs["Fac"])
        mix_hz = _mix_rgba(nodes, links, "MIX")
        links.new(ramp.outputs["Color"], _sock(mix_hz, "Factor", "FLOAT"))
        links.new(cur_col, _sock(mix_hz, "A", "RGBA"))
        _sock(mix_hz, "B", "RGBA").default_value = (*hex_to_linear("#16181a"), 1.0)
        cur_col = _out_sock(mix_hz, "Result", "RGBA")

    # Apply CC0 scan luminance modulation (or warm grain tint for wood/leather)
    if scan_col_out is not None and spec["scan_col_amt"] > 0.0:
        if spec["kind"] in ("wood", "leather"):
            # Preserve natural wood/leather hue variation by blending scan colour with target
            ov = _mix_rgba(nodes, links, "OVERLAY")
            _sock(ov, "Factor", "FLOAT").default_value = spec["scan_col_amt"]
            links.new(cur_col, _sock(ov, "A", "RGBA"))
            links.new(scan_col_out, _sock(ov, "B", "RGBA"))
            cur_col = _out_sock(ov, "Result", "RGBA")
        else:
            bw = nodes.new("ShaderNodeRGBToBW")
            links.new(scan_col_out, bw.inputs["Color"])
            # Remap luminance around 1.0 so average reflectance stays faithful to target colour
            mr = _map_range(nodes, 0.15, 0.85, 1.0 - spec["scan_col_amt"], 1.0 + spec["scan_col_amt"])
            links.new(bw.outputs["Val"], mr.inputs["Value"])
            mul = _mix_rgba(nodes, links, "MULTIPLY")
            _sock(mul, "Factor", "FLOAT").default_value = 1.0
            links.new(cur_col, _sock(mul, "A", "RGBA"))
            comb = nodes.new("ShaderNodeCombineColor")
            for k in ("Red", "Green", "Blue"):
                links.new(mr.outputs["Result"], comb.inputs[k])
            links.new(comb.outputs["Color"], _sock(mul, "B", "RGBA"))
            cur_col = _out_sock(mul, "Result", "RGBA")

    # Slow large-scale tonal mottling (period ~180 mm so no area bigger than a hand is flat)
    tone_noise = nodes.new("ShaderNodeTexNoise")
    tone_noise.noise_dimensions = "3D"
    tone_noise.inputs["Scale"].default_value = 5.5
    tone_noise.inputs["Detail"].default_value = 4.0
    tone_noise.inputs["Roughness"].default_value = 0.58
    links.new(obj_vec, tone_noise.inputs["Vector"])

    tv = spec["tone_var"] * (0.7 + 0.6 * wear_amt)
    mr_tone = _map_range(nodes, 0.25, 0.75, 1.0 - tv, 1.0 + tv)
    links.new(tone_noise.outputs["Fac"], mr_tone.inputs["Value"])
    mul_tone = _mix_rgba(nodes, links, "MULTIPLY")
    _sock(mul_tone, "Factor", "FLOAT").default_value = 1.0
    links.new(cur_col, _sock(mul_tone, "A", "RGBA"))
    comb_t = nodes.new("ShaderNodeCombineColor")
    for k in ("Red", "Green", "Blue"):
        links.new(mr_tone.outputs["Result"], comb_t.inputs[k])
    links.new(comb_t.outputs["Color"], _sock(mul_tone, "B", "RGBA"))
    cur_col = _out_sock(mul_tone, "Result", "RGBA")

    # ---- Layer 3: Base roughness from scan + slow mottling + scratches ----
    r_lo, r_hi = spec["rough"]
    if scan_rough_out is not None:
        bw_r = nodes.new("ShaderNodeRGBToBW")
        links.new(scan_rough_out, bw_r.inputs["Color"])
        mr_r = _map_range(nodes, 0.15, 0.85, r_lo, r_hi)
        links.new(bw_r.outputs["Val"], mr_r.inputs["Value"])
        cur_rough = mr_r.outputs["Result"]
    else:
        mr_r = _map_range(nodes, 0.2, 0.8, r_lo, r_hi)
        links.new(tone_noise.outputs["Fac"], mr_r.inputs["Value"])
        cur_rough = mr_r.outputs["Result"]

    # Add slow roughness break-up (hand-oiled spots vs drier matte areas)
    r_shift = _map_range(nodes, 0.25, 0.75, -0.06, 0.06)
    links.new(tone_noise.outputs["Fac"], r_shift.inputs["Value"])
    add_r = _math(nodes, "ADD", clamp=True)
    links.new(cur_rough, add_r.inputs[0])
    links.new(r_shift.outputs["Result"], add_r.inputs[1])
    cur_rough = add_r.outputs[0]

    # Fine directional micro-scratches from CC0 imperfection map + stretched 3D noise
    scratch_mask = None
    if spec["scratch_str"] > 0.0 and wear_amt > 0.01:
        scr_map = nodes.new("ShaderNodeMapping")
        scr_map.inputs["Scale"].default_value = (14.0, 95.0, 28.0)
        links.new(obj_vec, scr_map.inputs["Vector"])
        scr_n = nodes.new("ShaderNodeTexNoise")
        scr_n.inputs["Scale"].default_value = 1.0
        scr_n.inputs["Detail"].default_value = 5.0
        scr_n.inputs["Roughness"].default_value = 0.65
        links.new(scr_map.outputs["Vector"], scr_n.inputs["Vector"])
        scr_hi = _map_range(nodes, 0.68, 0.80, 0.0, 1.0)
        links.new(scr_n.outputs["Fac"], scr_hi.inputs["Value"])
        if imp_out is not None:
            bw_i = nodes.new("ShaderNodeRGBToBW")
            links.new(imp_out, bw_i.inputs["Color"])
            imp_hi = _map_range(nodes, 0.42, 0.78, 0.0, 1.0)
            links.new(bw_i.outputs["Val"], imp_hi.inputs["Value"])
            comb_s = _math(nodes, "MAXIMUM", clamp=True)
            links.new(scr_hi.outputs["Result"], comb_s.inputs[0])
            links.new(imp_hi.outputs["Result"], comb_s.inputs[1])
            raw_s = comb_s.outputs[0]
        else:
            raw_s = scr_hi.outputs["Result"]
        mul_s = _math(nodes, "MULTIPLY", clamp=True)
        mul_s.inputs[1].default_value = spec["scratch_str"] * wear_amt
        links.new(raw_s, mul_s.inputs[0])
        scratch_mask = mul_s.outputs[0]

        # Scratches brighten slightly on dark paints/anodised metal and alter roughness
        mix_sc_col = _mix_rgba(nodes, links, "MIX")
        links.new(scratch_mask, _sock(mix_sc_col, "Factor", "FLOAT"))
        links.new(cur_col, _sock(mix_sc_col, "A", "RGBA"))
        _sock(mix_sc_col, "B", "RGBA").default_value = (*hex_to_linear(spec["edge_col"]), 1.0)
        cur_col = _out_sock(mix_sc_col, "Result", "RGBA")

        mix_sc_r = _mix_float(nodes, links)
        links.new(scratch_mask, _sock(mix_sc_r, "Factor", "FLOAT"))
        links.new(cur_rough, _sock(mix_sc_r, "A", "FLOAT"))
        _sock(mix_sc_r, "B", "FLOAT").default_value = max(0.12, spec["edge_rough"] * 0.9)
        cur_rough = _out_sock(mix_sc_r, "Result", "FLOAT")

    # ---- Layer 4: Ambient Occlusion (hollows/crevices) ----
    ao = nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 6
    ao.only_local = False
    ao.inputs["Distance"].default_value = spec["ao_dist_m"]

    # ---- Layer 5: Rubbed convex edges (Bevel vs True Normal, gated by open AO) ----
    geom = nodes.new("ShaderNodeNewGeometry")
    bev_wear = nodes.new("ShaderNodeBevel")
    bev_wear.samples = 4
    bev_wear.inputs["Radius"].default_value = spec["edge_wear_mm"] * 0.001

    dot_n = nodes.new("ShaderNodeVectorMath")
    dot_n.operation = "DOT_PRODUCT"
    links.new(bev_wear.outputs["Normal"], dot_n.inputs[0])
    links.new(geom.outputs["True Normal"], dot_n.inputs[1])

    inv_dot = _math(nodes, "SUBTRACT", clamp=True)
    inv_dot.inputs[0].default_value = 1.0
    links.new(dot_n.outputs["Value"], inv_dot.inputs[1])

    edge_raw = _map_range(nodes, 0.003, 0.065, 0.0, 1.0)
    links.new(inv_dot.outputs[0], edge_raw.inputs["Value"])

    # Gate edge wear so concave creases don't turn shiny metallic
    open_gate = _map_range(nodes, 0.42, 0.72, 0.0, 1.0)
    links.new(ao.outputs["AO"], open_gate.inputs["Value"])

    # Break up edge wear along edges with medium-fine 3D noise so it looks hand-rubbed, not CAD-outlined
    wear_n = nodes.new("ShaderNodeTexNoise")
    wear_n.inputs["Scale"].default_value = 42.0
    wear_n.inputs["Detail"].default_value = 6.0
    wear_n.inputs["Roughness"].default_value = 0.68
    links.new(obj_vec, wear_n.inputs["Vector"])
    wear_mod = _map_range(nodes, 0.25, 0.70, 0.28, 1.0)
    links.new(wear_n.outputs["Fac"], wear_mod.inputs["Value"])

    e1 = _math(nodes, "MULTIPLY", clamp=True)
    links.new(edge_raw.outputs["Result"], e1.inputs[0])
    links.new(open_gate.outputs["Result"], e1.inputs[1])

    e2 = _math(nodes, "MULTIPLY", clamp=True)
    links.new(e1.outputs[0], e2.inputs[0])
    links.new(wear_mod.outputs["Result"], e2.inputs[1])

    edge_fac = _math(nodes, "MULTIPLY", clamp=True)
    edge_fac.inputs[1].default_value = min(1.0, wear_amt * 1.45)
    links.new(e2.outputs[0], edge_fac.inputs[0])

    # Blend rubbed edge colour, roughness, and metallic
    mix_ec = _mix_rgba(nodes, links, "MIX")
    links.new(edge_fac.outputs[0], _sock(mix_ec, "Factor", "FLOAT"))
    links.new(cur_col, _sock(mix_ec, "A", "RGBA"))
    _sock(mix_ec, "B", "RGBA").default_value = (*hex_to_linear(spec["edge_col"]), 1.0)
    cur_col = _out_sock(mix_ec, "Result", "RGBA")

    mix_er = _mix_float(nodes, links)
    links.new(edge_fac.outputs[0], _sock(mix_er, "Factor", "FLOAT"))
    links.new(cur_rough, _sock(mix_er, "A", "FLOAT"))
    _sock(mix_er, "B", "FLOAT").default_value = spec["edge_rough"]
    cur_rough = _out_sock(mix_er, "Result", "FLOAT")

    # Base metallic modulated by edge wear (rubbed paint/anodising reveals bare alloy)
    cur_metal_val = spec["metal"]
    mix_em = _mix_float(nodes, links)
    links.new(edge_fac.outputs[0], _sock(mix_em, "Factor", "FLOAT"))
    _sock(mix_em, "A", "FLOAT").default_value = cur_metal_val
    _sock(mix_em, "B", "FLOAT").default_value = spec["edge_metal"]
    cur_metal = _out_sock(mix_em, "Result", "FLOAT")

    # ---- Layer 6: Dust & grease in concave hollows ----
    crevice_raw = _map_range(nodes, 0.86, 0.28, 0.0, 1.0)
    links.new(ao.outputs["AO"], crevice_raw.inputs["Value"])
    dust_n = nodes.new("ShaderNodeTexNoise")
    dust_n.inputs["Scale"].default_value = 24.0
    dust_n.inputs["Detail"].default_value = 5.0
    links.new(obj_vec, dust_n.inputs["Vector"])
    dust_mod = _map_range(nodes, 0.25, 0.78, 0.50, 1.0)
    links.new(dust_n.outputs["Fac"], dust_mod.inputs["Value"])

    d1 = _math(nodes, "MULTIPLY", clamp=True)
    links.new(crevice_raw.outputs["Result"], d1.inputs[0])
    links.new(dust_mod.outputs["Result"], d1.inputs[1])

    dust_fac = _math(nodes, "MULTIPLY", clamp=True)
    dust_fac.inputs[1].default_value = 0.35 + 0.55 * wear_amt
    links.new(d1.outputs[0], dust_fac.inputs[0])

    mix_dc = _mix_rgba(nodes, links, "MIX")
    links.new(dust_fac.outputs[0], _sock(mix_dc, "Factor", "FLOAT"))
    links.new(cur_col, _sock(mix_dc, "A", "RGBA"))
    _sock(mix_dc, "B", "RGBA").default_value = (*hex_to_linear(spec["dust_col"]), 1.0)
    cur_col = _out_sock(mix_dc, "Result", "RGBA")

    mix_dr = _mix_float(nodes, links)
    links.new(dust_fac.outputs[0], _sock(mix_dr, "Factor", "FLOAT"))
    links.new(cur_rough, _sock(mix_dr, "A", "FLOAT"))
    _sock(mix_dr, "B", "FLOAT").default_value = spec["dust_rough"]
    cur_rough = _out_sock(mix_dr, "Result", "FLOAT")

    mix_dm = _mix_float(nodes, links)
    links.new(dust_fac.outputs[0], _sock(mix_dm, "Factor", "FLOAT"))
    links.new(cur_metal, _sock(mix_dm, "A", "FLOAT"))
    _sock(mix_dm, "B", "FLOAT").default_value = cur_metal_val * 0.25
    cur_metal = _out_sock(mix_dm, "Result", "FLOAT")

    # ---- Layer 7: Round edge (Bevel) + combined single-pass Height Bump ----
    # Combining all micro-height layers into ONE Bump node avoids 3x-9x recursive shader evaluations.
    bev = nodes.new("ShaderNodeBevel")
    bev.samples = 4
    bev.inputs["Radius"].default_value = spec["bevel_mm"] * 0.001
    cur_nrm = bev.outputs["Normal"]

    height_terms: list[tuple[object, float]] = []
    if scan_height_out is not None and spec["bump_str"] > 0.0:
        bw_h = nodes.new("ShaderNodeRGBToBW")
        links.new(scan_height_out, bw_h.inputs["Color"])
        height_terms.append((bw_h.outputs["Val"], spec["bump_str"] * spec["bump_dist_mm"]))

    kind = spec["kind"]
    if kind == "satin_grain":
        # Fine glass-bead / powder-coat orange peel
        gn = nodes.new("ShaderNodeTexNoise")
        gn.inputs["Scale"].default_value = 680.0
        gn.inputs["Detail"].default_value = 4.0
        gn.inputs["Roughness"].default_value = 0.60
        links.new(obj_vec, gn.inputs["Vector"])
        height_terms.append((gn.outputs["Fac"], 0.08))
    elif kind == "dash_grain":
        # Ultra-fine automotive dash stipple leatherette
        dn = nodes.new("ShaderNodeTexVoronoi")
        dn.inputs["Scale"].default_value = 920.0
        dn.inputs["Randomness"].default_value = 0.90
        links.new(obj_vec, dn.inputs["Vector"])
        height_terms.append((dn.outputs["Distance"], 0.14))
    elif kind == "cast_grain":
        # Fine isotropic sand-cast aluminum micro-pebble
        cn = nodes.new("ShaderNodeTexVoronoi")
        cn.inputs["Scale"].default_value = 780.0
        cn.inputs["Randomness"].default_value = 0.92
        links.new(obj_vec, cn.inputs["Vector"])
        height_terms.append((cn.outputs["Distance"], 0.18))
    elif kind == "crinkle":
        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.inputs["Scale"].default_value = 1350.0
        links.new(obj_vec, vor.inputs["Vector"])
        height_terms.append((vor.outputs["Distance"], 0.18))
    elif kind == "knurl":
        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.feature = "F1"
        vor.inputs["Scale"].default_value = 480.0
        vor.inputs["Randomness"].default_value = 0.12
        links.new(obj_vec, vor.inputs["Vector"])
        height_terms.append((vor.outputs["Distance"], 0.34))
    elif kind == "foam":
        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.inputs["Scale"].default_value = 1250.0
        links.new(obj_vec, vor.inputs["Vector"])
        height_terms.append((vor.outputs["Distance"], 0.18))
    elif kind == "hose":
        wave = nodes.new("ShaderNodeTexWave")
        wave.wave_type = "BANDS"
        wave.bands_direction = "X"
        wave.wave_profile = "SIN"
        wave.inputs["Scale"].default_value = 46.0
        wave.inputs["Distortion"].default_value = 0.12
        links.new(obj_vec, wave.inputs["Vector"])
        height_terms.append((wave.outputs["Fac"], 0.26))
    elif kind == "stitch":
        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.inputs["Scale"].default_value = 620.0
        vor.inputs["Randomness"].default_value = 0.85
        links.new(obj_vec, vor.inputs["Vector"])
        height_terms.append((vor.outputs["Distance"], 0.14))
    elif kind == "lamp":
        wave = nodes.new("ShaderNodeTexWave")
        wave.wave_type = "RINGS"
        wave.inputs["Scale"].default_value = 48.0
        links.new(obj_vec, wave.inputs["Vector"])
        height_terms.append((wave.outputs["Fac"], 0.10))

    if scratch_mask is not None:
        height_terms.append((scratch_mask, -0.08))

    if height_terms:
        acc_h = None
        for sock_h, w_mm in height_terms:
            mul_h = _math(nodes, "MULTIPLY")
            mul_h.inputs[1].default_value = w_mm * 0.001
            links.new(sock_h, mul_h.inputs[0])
            if acc_h is None:
                acc_h = mul_h.outputs[0]
            else:
                add_h = _math(nodes, "ADD")
                links.new(acc_h, add_h.inputs[0])
                links.new(mul_h.outputs[0], add_h.inputs[1])
                acc_h = add_h.outputs[0]
        bmp = nodes.new("ShaderNodeBump")
        bmp.inputs["Strength"].default_value = 1.0
        bmp.inputs["Distance"].default_value = 1.0
        links.new(acc_h, bmp.inputs["Height"])
        links.new(cur_nrm, bmp.inputs["Normal"])
        cur_nrm = bmp.outputs["Normal"]

    # Connect final BSDF inputs
    links.new(cur_col, bsdf.inputs["Base Color"])
    links.new(cur_rough, bsdf.inputs["Roughness"])
    links.new(cur_metal, bsdf.inputs["Metallic"])
    links.new(cur_nrm, bsdf.inputs["Normal"])

    if "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = spec["coat"]
        bsdf.inputs["Coat Roughness"].default_value = spec["coat_rough"]
    if "IOR" in bsdf.inputs:
        bsdf.inputs["IOR"].default_value = spec["ior"]
    if "Specular IOR Level" in bsdf.inputs:
        bsdf.inputs["Specular IOR Level"].default_value = spec["spec_level"]
    if kind == "lamp":
        bsdf.inputs["Emission Color"].default_value = (*base_col, 1.0)
        bsdf.inputs["Emission Strength"].default_value = 0.06
    elif kind == "glass" and "Coat Tint" in bsdf.inputs:
        bsdf.inputs["Coat Tint"].default_value = (0.72, 0.94, 0.90, 1.0)

    return mat


def apply_scene_recipes(cc0_dir: Path | None = None) -> list[str]:
    """Build Cycles node trees for every material in the current Blender scene whose name matches a recipe."""
    applied = []
    for mat in list(bpy.data.materials):
        rname, _, _ = parse_spec(mat.name)
        if rname is not None:
            build_material(mat, cc0_dir=cc0_dir)
            applied.append(mat.name)
    return applied


# ---- Contact sheet test fixture & renderer ----

def _make_test_specimen(name: str, location: tuple[float, float, float], mat):
    """Build the standard workshop material test shape (90 x 90 x 36 mm):
    a main block, a raised bolted plate separated by a 1.5 mm shadow groove,
    a cylindrical rotary knob, and a milled groove across the lower half."""
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()

    def add_box(cx, cy, cz, sx, sy, sz):
        ret = bmesh.ops.create_cube(bm, size=1.0)
        for v in ret["verts"]:
            v.co.x = v.co.x * sx + cx
            v.co.y = v.co.y * sy + cy
            v.co.z = v.co.z * sz + cz

    # Main block: 90 x 90 x 26 mm, with a recessed 6 mm milled groove across y = -24 mm
    # Built as lower bar + recessed channel floor + upper block so the groove is real geometry
    add_box(0.0, -0.036, 0.013, 0.090, 0.018, 0.026)
    add_box(0.0, -0.023, 0.010, 0.090, 0.008, 0.020)
    add_box(0.0, 0.013, 0.013, 0.090, 0.064, 0.026)

    # Raised plate on top-left (50 x 44 x 6 mm) resting on a thin recessed spacer for crisp AO crease
    add_box(-0.011, 0.014, 0.027, 0.047, 0.041, 0.002)
    add_box(-0.011, 0.014, 0.031, 0.050, 0.044, 0.006)

    # Four small corner fastener bosses on the raised plate
    for sx in (-0.020, 0.020):
        for sy in (-0.017, 0.017):
            ret = bmesh.ops.create_cone(
                bm, cap_ends=True, cap_tris=False, segments=12,
                radius1=0.0026, radius2=0.0024, depth=0.0022,
            )
            for v in ret["verts"]:
                v.co += Vector((-0.011 + sx, 0.014 + sy, 0.0351))

    # Rotary knob on the right (diameter 18 mm, height 13 mm, stepped base)
    ret_b = bmesh.ops.create_cone(
        bm, cap_ends=True, cap_tris=False, segments=28,
        radius1=0.0115, radius2=0.0108, depth=0.004,
    )
    for v in ret_b["verts"]:
        v.co += Vector((0.027, 0.014, 0.028))

    ret_k = bmesh.ops.create_cone(
        bm, cap_ends=True, cap_tris=False, segments=28,
        radius1=0.0092, radius2=0.0086, depth=0.011,
    )
    for v in ret_k["verts"]:
        v.co += Vector((0.027, 0.014, 0.035))

    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()

    obj = bpy.data.objects.new(name, mesh)
    obj.location = location
    obj.data.materials.append(mat)
    bpy.context.collection.objects.link(obj)
    return obj


def render_contact_sheet(out_path: str, samples: int = 48, cell_px: int = 256,
                         wear: float = 0.40, cc0_dir: Path | None = None):
    """Render all 29 material recipes (+ screen) as a labelled 6x5 contact sheet."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.cycles.diffuse_bounces = 2
    scene.cycles.glossy_bounces = 2
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.15

    # Soft sky + low warm sun (azimuth ~42 deg, elevation ~24 deg)
    world = bpy.data.worlds.new("workshop_sky")
    scene.world = world
    if world.node_tree is None:
        world.use_nodes = True
    wt = world.node_tree
    sky = wt.nodes.new("ShaderNodeTexSky")
    try:
        sky.sky_type = "MULTIPLE_SCATTERING"
    except Exception:
        try:
            sky.sky_type = "NISHITA"
        except Exception:
            pass
    sky.sun_elevation = math.radians(24.0)
    sky.sun_rotation = math.radians(42.0)
    sky.sun_intensity = 0.75
    sky.altitude = 800.0
    wt.links.new(sky.outputs[0], wt.nodes["Background"].inputs[0])
    wt.nodes["Background"].inputs[1].default_value = 0.14

    # Neutral matte mid-dark studio plinth under the grid so shadows & reflections read cleanly
    cols, rows = 6, 5
    tilt = math.radians(30.0)
    pitch_x = 0.122
    pitch_y = pitch_x / math.cos(tilt)  # Compensate vertical foreshortening so every specimen centres in its cell
    cx = (cols - 1) * pitch_x * 0.5
    cy = -(rows - 1) * pitch_y * 0.5
    bpy.ops.mesh.primitive_plane_add(size=4.5, location=(cx, cy, 0.0))
    floor = bpy.context.active_object
    fmat = bpy.data.materials.new("studio_plinth")
    if fmat.node_tree is None:
        fmat.use_nodes = True
    fbsdf = fmat.node_tree.nodes["Principled BSDF"]
    fbsdf.inputs["Base Color"].default_value = (0.042, 0.045, 0.048, 1.0)
    fbsdf.inputs["Roughness"].default_value = 0.88
    floor.data.materials.append(fmat)

    # Create all 29 material specimens + screen in slot 30
    items = RECIPES + ["screen"]
    for idx, rname in enumerate(items):
        c = idx % cols
        r = idx // cols
        mat = bpy.data.materials.new(f"{rname}:{wear:.2f}")
        build_material(mat, cc0_dir=cc0_dir)
        _make_test_specimen(f"spec_{rname}", (c * pitch_x, -r * pitch_y - 0.010, 0.0), mat)

    # Orthographic camera angled at 30 deg from vertical so top faces, bevels, knob sides,
    # and the milled groove all catch the low sun and soft sky simultaneously
    dist = 1.6
    cam_data = bpy.data.cameras.new("sheet_cam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = cols * pitch_x
    cam_data.clip_start = 0.05
    cam_data.clip_end = 10.0
    cam_obj = bpy.data.objects.new("sheet_cam", cam_data)
    bpy.context.collection.objects.link(cam_obj)
    cam_obj.location = (cx, cy - dist * math.sin(tilt), 0.018 + dist * math.cos(tilt))
    cam_obj.rotation_euler = (tilt, 0.0, 0.0)
    scene.camera = cam_obj

    scene.render.resolution_x = cols * cell_px
    scene.render.resolution_y = rows * cell_px
    scene.render.image_settings.file_format = "PNG"

    out = Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    raw_path = out.with_suffix(".raw.png")
    scene.render.filepath = str(raw_path)
    bpy.ops.render.render(write_still=True)

    # Stamp crisp labels with Pillow (run via the project's pyenv or Blender's python if PIL is available)
    try:
        from PIL import Image, ImageDraw, ImageFont
        _label_sheet(raw_path, out, items, cols, rows)
        raw_path.unlink(missing_ok=True)
    except ImportError:
        import subprocess
        pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
        if pyenv_py.exists():
            subprocess.run(
                [str(pyenv_py), __file__, "label", str(raw_path), str(out), str(cols), str(rows)],
                check=True,
            )
            raw_path.unlink(missing_ok=True)
        else:
            raw_path.rename(out)
    print(f"wrote contact sheet: {out}")


def _label_sheet(src: Path, dst: Path, items: list[str], cols: int, rows: int):
    from PIL import Image, ImageDraw, ImageFont

    im = Image.open(src).convert("RGBA")
    w, h = im.size
    cw, ch = w / cols, h / rows
    draw = ImageDraw.Draw(im)
    font_path = Path(__file__).resolve().parent.parent / "lettering/Overpass.ttf"
    if font_path.is_file():
        font = ImageFont.truetype(str(font_path), max(13, int(ch * 0.072)))
        try:
            font.set_variation_by_name("SemiBold")
        except Exception:
            pass
    else:
        font = ImageFont.load_default()
    for idx, label in enumerate(items):
        c, r = idx % cols, idx // cols
        x0, y0 = int(c * cw), int(r * ch)
        bar_h = max(20, int(ch * 0.115))
        draw.rectangle([x0 + 2, y0 + 2, int((c + 1) * cw) - 2, y0 + bar_h], fill=(14, 16, 18, 200))
        draw.text((x0 + 8, y0 + bar_h // 2 + 1), label, fill=(238, 236, 228, 255), font=font, anchor="lm")
    im.convert("RGB").save(dst)


def main(argv: list[str]):
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    if not argv:
        print("usage: materials.py sheet OUT.png [--samples N] [--cell N] [--wear F]")
        return
    cmd = argv[0]
    if cmd == "sheet":
        out = argv[1]
        samples, cell, wear = 48, 256, 0.40
        i = 2
        while i < len(argv):
            if argv[i] == "--samples":
                samples = int(argv[i + 1]); i += 2
            elif argv[i] == "--cell":
                cell = int(argv[i + 1]); i += 2
            elif argv[i] == "--wear":
                wear = float(argv[i + 1]); i += 2
            else:
                i += 1
        render_contact_sheet(out, samples=samples, cell_px=cell, wear=wear)
    elif cmd == "label":
        _label_sheet(Path(argv[1]), Path(argv[2]), RECIPES + ["screen"], int(argv[3]), int(argv[4]))
    else:
        raise SystemExit(f"unknown command: {cmd}")


if __name__ == "__main__":
    main(sys.argv[1:])
