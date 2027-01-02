#!/usr/bin/env python3
"""Build, preview (`--look`), bake, and export (`--export`) the heavy attack helicopter exterior.

Reads `tools/workshop/layouts/gunship_body.toml`, assembles every sculpted part from
`tools/workshop/parts/gunship/`, applies weathered military olive PBR materials (sun bleaching,
panel seams, flush rivets, skin oil-canning waves, exhaust & gun soot, engine oil streaks,
scuffed steps, belly dried slush, and 2D stencils), packs a unified UV atlas, bakes 2048x2048
`gunship_color.webp` + `gunship_detail.webp` (`exact=True`), and writes 3 compact quantized GLB LODs:
  - core/assets/models/gunship_lod0.glb  (<= 45,000 tris)
  - core/assets/models/gunship_lod1.glb  (<=  9,000 tris)
  - core/assets/models/gunship_lod2.glb  (<=  2,200 tris)

Usage (from repository root):
    python3 tools/workshop/parts/gunship/build_gunship.py --look
    python3 tools/workshop/parts/gunship/build_gunship.py --export
"""

from __future__ import annotations

import argparse
import json
import math
import os
import struct
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
WORKSHOP = HERE.parents[1]
ROOT = WORKSHOP.parents[1]
LAYOUT_PATH = WORKSHOP / "layouts/gunship_body.toml"
OUT_SHOP = ROOT / "core/target/gunship/shop"
MODELS_DIR = ROOT / "core/assets/models"


def _in_blender() -> bool:
    try:
        import bpy  # noqa: F401
        return True
    except ImportError:
        return False


if not _in_blender():
    threads = os.environ.get("WORKSHOP_THREADS", "12")
    cmd = [
        "nice", "-n", "10",
        "blender", "-b", "--factory-startup", "-t", str(threads),
        "--python-exit-code", "1", "--python", str(Path(__file__).resolve()),
        "--", *sys.argv[1:],
    ]
    raise SystemExit(subprocess.run(cmd, cwd=ROOT).returncode)


# ---- Inside Blender 5.2 ----
import bmesh
import bpy
import numpy as np
from mathutils import Vector

if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))
if str(WORKSHOP) not in sys.path:
    sys.path.insert(0, str(WORKSHOP))

from tools.workshop.parts.gunship.surface import b2bl, v_b2bl
from tools.workshop.parts.gunship.fuselage import build_fuselage_and_cockpit
from tools.workshop.parts.gunship.propulsion import build_propulsion_and_wings
from tools.workshop.parts.gunship.tail import build_tail_assembly
from tools.workshop.parts.gunship.rotor_gear import (
    build_landing_gear,
    build_mast_and_rotor,
    build_optics_and_gun,
)


def _pyenv_python() -> str:
    cand = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
    return str(cand) if cand.is_file() else sys.executable


def count_tris(objs: list[bpy.types.Object]) -> int:
    deps = bpy.context.evaluated_depsgraph_get()
    total = 0
    for o in objs:
        if o.type != "MESH" or o.name.startswith("_ws_"):
            continue
        ev = o.evaluated_get(deps)
        me = ev.to_mesh()
        me.calc_loop_triangles()
        total += len(me.loop_triangles)
        ev.to_mesh_clear()
    return total


def _apply_modifiers(obj: bpy.types.Object) -> None:
    if obj.type != "MESH" or not obj.modifiers:
        return
    deps = bpy.context.evaluated_depsgraph_get()
    ev = obj.evaluated_get(deps)
    new_mesh = bpy.data.meshes.new_from_object(ev)
    old_mesh = obj.data
    obj.modifiers.clear()
    obj.data = new_mesh
    if old_mesh.users == 0:
        bpy.data.meshes.remove(old_mesh)


def _join_objs(objs: list[bpy.types.Object], name: str) -> bpy.types.Object:
    for o in objs:
        _apply_modifiers(o)
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    out = bpy.context.view_layer.objects.active
    out.name = name
    out.data.name = name
    for k in ("ws_glb_node", "ws_role", "size_m"):
        if k in out:
            del out[k]
    return out


# =============================================================================
# WEATHERED MILITARY OLIVE AIRCRAFT SURFACE SHADER NETWORK (Step 2)
# =============================================================================

def _build_olive_airframe_shader(
    mat: bpy.types.Material,
    base_rgb: tuple[float, float, float],
    base_rough: float = 0.78,
    panel_grid: bool = True,
    weathering: bool = True,
) -> None:
    """Build a physically grounded military aircraft skin Cycles shader:
      - One-tone matte dark olive (no camo blots), sun-bleached on upper faces
      - 2 mm panel seam grid + rows of flush rivets + gentle thin-skin oil-canning waves in Normal & AO
      - Darker crevice grime round hinges/seams + bare-metal convex hatch-edge wear (Bevel vs Normal)
      - Exhaust soot behind both engine exhausts & gun soot behind chin cannon
      - Dark glossy oil streaks dripping beneath the engines & transmission
      - Dried winter slush & dust along the lower belly keel and behind wheels
    """
    mat.use_nodes = True
    nt = mat.node_tree
    nodes, links = nt.nodes, nt.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    # World-space coordinates (in Blender axes: X_bl = -x_body, Y_bl = -z_body, Z_bl = +y_body!)
    geom = nodes.new("ShaderNodeNewGeometry")
    sep_pos = nodes.new("ShaderNodeSeparateXYZ")
    links.new(geom.outputs["Position"], sep_pos.inputs["Vector"])
    sep_nrm = nodes.new("ShaderNodeSeparateXYZ")
    links.new(geom.outputs["Normal"], sep_nrm.inputs["Vector"])

    def math_op(op: str, a=None, b=None, clamp_out: bool = False):
        n = nodes.new("ShaderNodeMath")
        n.operation = op
        n.use_clamp = clamp_out
        if isinstance(a, (int, float)):
            n.inputs[0].default_value = float(a)
        elif a is not None:
            links.new(a, n.inputs[0])
        if isinstance(b, (int, float)):
            n.inputs[1].default_value = float(b)
        elif b is not None:
            links.new(b, n.inputs[1])
        return n.outputs["Value"]

    def map_r(val, fmin, fmax, tmin=0.0, tmax=1.0):
        # Guarantee fmin < fmax and tmin <= tmax (Blender SMOOTHSTEP requires ascending bounds!)
        invert = False
        if fmin > fmax:
            fmin, fmax, tmin, tmax = fmax, fmin, tmax, tmin
        if tmin > tmax:
            tmin, tmax = tmax, tmin
            invert = True
        n = nodes.new("ShaderNodeMapRange")
        n.clamp = True
        n.interpolation_type = "SMOOTHSTEP"
        n.inputs["From Min"].default_value = float(fmin)
        n.inputs["From Max"].default_value = float(fmax)
        n.inputs["To Min"].default_value = 0.0
        n.inputs["To Max"].default_value = 1.0
        links.new(val, n.inputs["Value"])
        out_v = n.outputs["Result"]
        if invert:
            out_v = math_op("SUBTRACT", 1.0, out_v, clamp_out=True)
        if tmin != 0.0 or tmax != 1.0:
            out_v = math_op("ADD", tmin, math_op("MULTIPLY", out_v, tmax - tmin))
        return out_v

    def mix_rgb(fac, col_a, col_b, blend: str = "MIX"):
        n = nodes.new("ShaderNodeMix")
        n.data_type = "RGBA"
        n.blend_type = blend
        n.clamp_factor = True
        if isinstance(fac, (int, float)):
            n.inputs["Factor"].default_value = float(fac)
        else:
            links.new(fac, n.inputs["Factor"])
        if isinstance(col_a, tuple):
            n.inputs["A"].default_value = (*col_a, 1.0)
        else:
            links.new(col_a, n.inputs["A"])
        if isinstance(col_b, tuple):
            n.inputs["B"].default_value = (*col_b, 1.0)
        else:
            links.new(col_b, n.inputs["B"])
        return n.outputs["Result"]

    def mix_f(fac, a, b):
        n = nodes.new("ShaderNodeMix")
        n.data_type = "FLOAT"
        n.clamp_factor = True
        if isinstance(fac, (int, float)):
            n.inputs["Factor"].default_value = float(fac)
        else:
            links.new(fac, n.inputs["Factor"])
        if isinstance(a, (int, float)):
            n.inputs["A"].default_value = float(a)
        else:
            links.new(a, n.inputs["A"])
        if isinstance(b, (int, float)):
            n.inputs["B"].default_value = float(b)
        else:
            links.new(b, n.inputs["B"])
        return n.outputs["Result"]

    # ---- 1. Base matte olive + slow panel-scale tonal drift + sun-bleaching on upper faces ----
    n_slow = nodes.new("ShaderNodeTexNoise")
    n_slow.inputs["Scale"].default_value = 1.6
    n_slow.inputs["Detail"].default_value = 3.0
    n_slow.inputs["Roughness"].default_value = 0.55
    links.new(geom.outputs["Position"], n_slow.inputs["Vector"])

    n_micro = nodes.new("ShaderNodeTexNoise")
    n_micro.inputs["Scale"].default_value = 6.5
    n_micro.inputs["Detail"].default_value = 2.0
    n_micro.inputs["Roughness"].default_value = 0.42
    links.new(geom.outputs["Position"], n_micro.inputs["Vector"])

    c_dark = tuple(c * 0.88 for c in base_rgb)
    c_lite = tuple(min(1.0, c * 1.12) for c in base_rgb)
    col = mix_rgb(n_slow.outputs["Fac"], c_dark, c_lite)
    # Subtle micro-grain variation (never blotchy!)
    col = mix_rgb(math_op("MULTIPLY", n_micro.outputs["Fac"], 0.16), col, tuple(c * 1.10 for c in base_rgb))

    # Sun bleaching on upward-facing panels (Z_bl = +Y_body > 0.25) — subtle matte fade, never chalky!
    up_bleach = map_r(sep_nrm.outputs["Z"], 0.22, 0.94, 0.0, 1.0)
    bleached_rgb = (base_rgb[0] * 1.18 + 0.004, base_rgb[1] * 1.16 + 0.004, base_rgb[2] * 1.14 + 0.003)
    col = mix_rgb(math_op("MULTIPLY", up_bleach, 0.50), col, bleached_rgb)

    rough = mix_f(n_slow.outputs["Fac"], base_rough - 0.06, min(0.95, base_rough + 0.07))
    metal = math_op("ADD", 0.0, 0.0)

    # ---- 2. Panel seams (2 mm dark creases), flush rivet rows & gentle thin-skin oil-canning waves ----
    bump_h = math_op("ADD", 0.0, 0.0)
    if panel_grid:
        # Brick texture in (Y_bl = length along fuselage, Z_bl + X_bl = girth) creates crisp aircraft sheet panels!
        comb_p = nodes.new("ShaderNodeCombineXYZ")
        # Wrap girth around fuselage/boom smoothly using X_bl + Z_bl
        girth = math_op("ADD", sep_pos.outputs["Z"], math_op("MULTIPLY", sep_pos.outputs["X"], 0.72))
        links.new(sep_pos.outputs["Y"], comb_p.inputs["X"])
        links.new(girth, comb_p.inputs["Y"])
        links.new(sep_pos.outputs["X"], comb_p.inputs["Z"])

        brick = nodes.new("ShaderNodeTexBrick")
        brick.offset = 0.5
        brick.offset_frequency = 2
        brick.inputs["Scale"].default_value = 1.0
        brick.inputs["Mortar Size"].default_value = 0.0045  # ~2-3 mm panel seam!
        brick.inputs["Mortar Smooth"].default_value = 0.22
        brick.inputs["Brick Width"].default_value = 0.88    # ~0.88 m longitudinal panel stations
        brick.inputs["Row Height"].default_value = 0.52     # ~0.52 m sheet height
        brick.inputs["Color1"].default_value = (0.94, 0.94, 0.94, 1.0)
        brick.inputs["Color2"].default_value = (1.00, 1.00, 1.00, 1.0)
        brick.inputs["Mortar"].default_value = (0.0, 0.0, 0.0, 1.0)
        links.new(comb_p.outputs["Vector"], brick.inputs["Vector"])

        seam_fac = brick.outputs["Fac"]  # 1 inside seam, 0 on sheet
        # Subtle per-panel value shift (~5% like replaced aluminum sheets)
        col = mix_rgb(0.28, col, brick.outputs["Color"], blend="MULTIPLY")
        # Darken seam line slightly & recess in height
        col = mix_rgb(math_op("MULTIPLY", seam_fac, 0.55), col, (0.010, 0.012, 0.009))
        rough = mix_f(seam_fac, rough, 0.92)
        bump_h = math_op("SUBTRACT", bump_h, math_op("MULTIPLY", seam_fac, 0.55))

        # Flush rivet rows parallel to panel seams (~18 mm offset from seam, spaced every ~42 mm!)
        riv_band = nodes.new("ShaderNodeTexBrick")
        riv_band.offset = 0.5
        riv_band.inputs["Scale"].default_value = 1.0
        riv_band.inputs["Mortar Size"].default_value = 0.036
        riv_band.inputs["Mortar Smooth"].default_value = 0.0
        riv_band.inputs["Brick Width"].default_value = 0.88
        riv_band.inputs["Row Height"].default_value = 0.52
        links.new(comb_p.outputs["Vector"], riv_band.inputs["Vector"])
        # Rivet strip sits right next to seam (outside seam itself, inside 36 mm border)
        near_seam = math_op("SUBTRACT", riv_band.outputs["Fac"], seam_fac, clamp_out=True)

        vor = nodes.new("ShaderNodeTexVoronoi")
        vor.feature = "F1"
        vor.inputs["Scale"].default_value = 26.0   # ~38 mm rivet pitch
        vor.inputs["Randomness"].default_value = 0.0  # regular aerospace rivet grid!
        links.new(comb_p.outputs["Vector"], vor.inputs["Vector"])
        rivet_dot = map_r(vor.outputs["Distance"], 0.14, 0.28, 1.0, 0.0)
        rivets = math_op("MULTIPLY", near_seam, rivet_dot)
        bump_h = math_op("SUBTRACT", bump_h, math_op("MULTIPLY", rivets, 0.22))
        col = mix_rgb(math_op("MULTIPLY", rivets, 0.22), col, (0.018, 0.020, 0.016))

        # Subtle oil-canning waves in thin aluminum skin (smooth low-freq skin buckle between ribs!)
        wave_n = nodes.new("ShaderNodeTexNoise")
        wave_n.inputs["Scale"].default_value = 3.6
        wave_n.inputs["Detail"].default_value = 1.5
        wave_n.inputs["Roughness"].default_value = 0.35
        links.new(geom.outputs["Position"], wave_n.inputs["Vector"])
        bump_h = math_op("ADD", bump_h, math_op("MULTIPLY", wave_n.outputs["Fac"], 0.16))

    # ---- 3. Crevice AO (darker round hinges & joints) + Bare-metal convex hatch-edge wear ----
    ao = nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 12
    ao.inputs["Distance"].default_value = 0.16
    col = mix_rgb(0.42, col, ao.outputs["Color"], blend="MULTIPLY")
    rough = mix_f(map_r(ao.outputs["AO"], 0.35, 0.92, 1.0, 0.0), rough, 0.92)

    # Convex edge chipping / rubbed bare aluminum ONLY on crisp 70-90 deg hatch rims (never broad hull creases!)
    bevel_edge = nodes.new("ShaderNodeBevel")
    bevel_edge.samples = 4
    bevel_edge.inputs["Radius"].default_value = 0.004
    dot_bn = nodes.new("ShaderNodeVectorMath")
    dot_bn.operation = "DOT_PRODUCT"
    links.new(bevel_edge.outputs["Normal"], dot_bn.inputs[0])
    links.new(geom.outputs["True Normal"], dot_bn.inputs[1])
    edge_raw = map_r(dot_bn.outputs["Value"], 0.72, 0.93, 1.0, 0.0)
    edge_mod = math_op("MULTIPLY", edge_raw, map_r(n_micro.outputs["Fac"], 0.48, 0.78, 0.0, 1.0))
    # Gate edge wear by AO so deep concave creases stay dark instead of turning silver!
    edge_wear = math_op("MULTIPLY", edge_mod, map_r(ao.outputs["AO"], 0.65, 0.96, 0.0, 0.22))
    col = mix_rgb(edge_wear, col, (0.28, 0.30, 0.29))
    metal = mix_f(edge_wear, metal, 0.65)
    rough = mix_f(edge_wear, rough, 0.38)

    # ---- 4. Targeted aircraft weathering (exhaust soot, gun soot, engine oil streaks, belly dried slush!) ----
    if weathering:
        abs_x = math_op("ABSOLUTE", sep_pos.outputs["X"])
        y_bl = sep_pos.outputs["Y"]   # -z_body (positive is AFT!)
        z_bl = sep_pos.outputs["Z"]   # +y_body (positive is UP!)

        # 4a. Exhaust soot plumes trailing aft behind BOTH engine exhausts (y_bl in [2.3..5.4], |x| in [0.45..1.55], z_bl in [0.10..0.85])
        ex_aft = math_op("MULTIPLY", map_r(y_bl, 2.25, 2.85, 0.0, 1.0), map_r(y_bl, 3.10, 5.60, 1.0, 0.0))
        ex_lat = math_op("MULTIPLY", map_r(abs_x, 0.30, 0.65, 0.0, 1.0), map_r(abs_x, 1.35, 1.65, 1.0, 0.0))
        ex_vrt = math_op("MULTIPLY", map_r(z_bl, 0.02, 0.28, 0.0, 1.0), map_r(z_bl, 0.62, 0.95, 1.0, 0.0))
        soot_ex = math_op("MULTIPLY", math_op("MULTIPLY", ex_aft, ex_lat), ex_vrt)
        soot_ex = math_op("MULTIPLY", soot_ex, map_r(n_slow.outputs["Fac"], 0.25, 0.80, 0.45, 1.0))

        # 4b. Gun soot under front nose / belly behind chin cannon (y_bl in [-4.4..-2.1], |x| < 0.46, z_bl < -0.58)
        gn_z = math_op("MULTIPLY", map_r(y_bl, -4.50, -3.50, 0.0, 1.0), map_r(y_bl, -2.90, -1.90, 1.0, 0.0))
        gn_x = map_r(abs_x, 0.18, 0.48, 1.0, 0.0)
        gn_y = map_r(z_bl, -0.60, -0.92, 0.0, 1.0)
        soot_gn = math_op("MULTIPLY", math_op("MULTIPLY", gn_z, gn_x), gn_y)

        soot = math_op("MAXIMUM", math_op("MULTIPLY", soot_ex, 0.82), math_op("MULTIPLY", soot_gn, 0.65))
        col = mix_rgb(soot, col, (0.011, 0.011, 0.010))
        rough = mix_f(soot, rough, 0.94)

        # 4c. Engine oil & hydraulic streaks dripping beneath engine bays (y_bl in [-0.4..2.4], |x| in [0.42..1.30], z_bl in [-0.65..0.38])
        oil_n = nodes.new("ShaderNodeTexNoise")
        oil_n.inputs["Scale"].default_value = 9.0
        oil_n.inputs["Detail"].default_value = 4.0
        comb_o = nodes.new("ShaderNodeCombineXYZ")
        # Stretch noise vertically & slightly aft to create realistic gravity + slipstream oil streaks!
        links.new(math_op("MULTIPLY", sep_pos.outputs["X"], 4.0), comb_o.inputs["X"])
        links.new(math_op("MULTIPLY", y_bl, 3.2), comb_o.inputs["Y"])
        links.new(math_op("MULTIPLY", z_bl, 0.55), comb_o.inputs["Z"])
        links.new(comb_o.outputs["Vector"], oil_n.inputs["Vector"])

        oil_zone_y = math_op("MULTIPLY", map_r(y_bl, -0.50, 0.20, 0.0, 1.0), map_r(y_bl, 1.70, 2.55, 1.0, 0.0))
        oil_zone_x = math_op("MULTIPLY", map_r(abs_x, 0.42, 0.62, 0.0, 1.0), map_r(abs_x, 1.15, 1.38, 1.0, 0.0))
        oil_zone_z = math_op("MULTIPLY", map_r(z_bl, -0.75, -0.45, 0.0, 1.0), map_r(z_bl, 0.15, 0.42, 1.0, 0.0))
        oil_streaks = math_op("MULTIPLY", math_op("MULTIPLY", oil_zone_y, oil_zone_x), oil_zone_z)
        oil_streaks = math_op("MULTIPLY", oil_streaks, map_r(oil_n.outputs["Fac"], 0.58, 0.78, 0.0, 0.72))
        col = mix_rgb(oil_streaks, col, (0.014, 0.013, 0.011))
        rough = mix_f(oil_streaks, rough, 0.34)  # oil streaks catch subtle damp sheen!

        # 4d. Dried slush & winter dust along belly keel (z_bl < -0.68) and aft of main wheels (y_bl in [-1.4..0.6], |x| in [0.6..1.5])
        belly_mask = map_r(z_bl, -0.64, -0.96, 0.0, 1.0)
        whl_wake = math_op("MULTIPLY",
                           math_op("MULTIPLY", map_r(y_bl, -1.45, -0.90, 0.0, 1.0), map_r(y_bl, 0.20, 1.20, 1.0, 0.0)),
                           math_op("MULTIPLY", map_r(abs_x, 0.55, 0.85, 0.0, 1.0), map_r(z_bl, -0.45, -0.88, 0.0, 1.0)))
        slush_zone = math_op("MAXIMUM", math_op("MULTIPLY", belly_mask, 0.55), math_op("MULTIPLY", whl_wake, 0.65))
        slush = math_op("MULTIPLY", slush_zone, map_r(n_micro.outputs["Fac"], 0.34, 0.74, 0.25, 1.0))
        col = mix_rgb(slush, col, (0.145, 0.142, 0.132))  # pale dried winter slush/salt dust!
        rough = mix_f(slush, rough, 0.94)

    # Final Normal output: subtle rounded bevel (2.5 mm) + panel/rivet/wave bump!
    bevel_n = nodes.new("ShaderNodeBevel")
    bevel_n.samples = 4
    bevel_n.inputs["Radius"].default_value = 0.0025
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.48
    bump.inputs["Distance"].default_value = 0.004
    links.new(bump_h, bump.inputs["Height"])
    links.new(bevel_n.outputs["Normal"], bump.inputs["Normal"])

    links.new(col, bsdf.inputs["Base Color"])
    links.new(rough, bsdf.inputs["Roughness"])
    links.new(metal, bsdf.inputs["Metallic"])
    links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])


def _setup_gunship_materials(for_bake: bool = False) -> None:
    """Apply workshop CC0 recipes + custom weathered military olive shaders + special game slots."""
    import materials as matlib  # noqa: E402

    matlib.apply_scene_recipes(cc0_dir=matlib.CC0_DEFAULT)

    # Matte dark CARC-style military olive (linear RGB ~ sRGB #333b2d, one uniform rich dark tone!)
    olive_lin = (0.032, 0.041, 0.025)
    olive_dk_lin = (0.024, 0.031, 0.019)
    antiglare_lin = (0.058, 0.066, 0.064)  # mist-coloured matte anti-glare ahead of front glass!
    radome_lin = (0.030, 0.038, 0.024)

    for mname, col_lin, rgh, grid, wth in (
        ("skin", olive_lin, 0.78, True, True),
        ("skin_dark", olive_dk_lin, 0.80, False, True),
        ("canopy_frame", olive_dk_lin, 0.76, False, False),
        ("skin_antiglare", antiglare_lin, 0.90, False, False),
        ("radome", radome_lin, 0.74, False, False),
    ):
        m = bpy.data.materials.get(mname)
        if m is not None:
            _build_olive_airframe_shader(m, col_lin, base_rough=rgh, panel_grid=grid, weathering=wth)

    # Special game materials (`tyre`, `visor`, `light_red`, `light_green`, `light_white`, `canopy_glass`)
    def simple_bsdf(name: str, rgb: tuple[float, float, float], rough: float, metal: float = 0.0,
                    emit: tuple[float, float, float] | None = None, emit_str: float = 0.0):
        m = bpy.data.materials.get(name)
        if m is None:
            return
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
        if emit and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emit, 1.0)
            bsdf.inputs["Emission Strength"].default_value = emit_str

    simple_bsdf("tyre", (0.017, 0.018, 0.020), rough=0.88, metal=0.0)
    simple_bsdf("blade_dark", (0.022, 0.025, 0.021), rough=0.72, metal=0.05)
    simple_bsdf("blade_edge", (0.34, 0.36, 0.35), rough=0.38, metal=0.75)
    simple_bsdf("visor", (0.018, 0.032, 0.036), rough=0.05, metal=0.65)
    simple_bsdf("light_red", (0.62, 0.018, 0.012), rough=0.14, metal=0.08, emit=(0.95, 0.04, 0.02), emit_str=0.6)
    simple_bsdf("light_green", (0.025, 0.56, 0.14), rough=0.14, metal=0.08, emit=(0.05, 0.90, 0.25), emit_str=0.6)
    simple_bsdf("light_white", (0.85, 0.88, 0.90), rough=0.12, metal=0.12, emit=(1.0, 0.98, 0.92), emit_str=0.7)

    # Preview transparent tinted flat laminated canopy glass for `--look` renders
    gm = bpy.data.materials.get("canopy_glass")
    if gm is not None:
        gm.use_nodes = True
        nodes, links = gm.node_tree.nodes, gm.node_tree.links
        nodes.clear()
        out = nodes.new("ShaderNodeOutputMaterial")
        transp = nodes.new("ShaderNodeBsdfTransparent")
        transp.inputs["Color"].default_value = (0.76, 0.83, 0.81, 1.0)
        gloss = nodes.new("ShaderNodeBsdfGlossy")
        gloss.inputs["Color"].default_value = (0.94, 0.97, 1.0, 1.0)
        gloss.inputs["Roughness"].default_value = 0.03
        lw = nodes.new("ShaderNodeLayerWeight")
        lw.inputs["Blend"].default_value = 0.14
        mix = nodes.new("ShaderNodeMixShader")
        links.new(lw.outputs["Facing"], mix.inputs["Fac"])
        links.new(transp.outputs["BSDF"], mix.inputs[1])
        links.new(gloss.outputs["BSDF"], mix.inputs[2])
        links.new(mix.outputs["Shader"], out.inputs["Surface"])


# =============================================================================
# CRISP 2D MILITARY STENCILS & HAZARD OVERLAYS (our own words, zero real names!)
# =============================================================================

def _generate_stencils(ov_dir: Path) -> dict[str, Path]:
    ov_dir.mkdir(parents=True, exist_ok=True)
    code = r"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out_dir = Path(sys.argv[1])
font_bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
def fnt(sz):
    return ImageFont.truetype(font_bold, sz) if Path(font_bold).exists() else ImageFont.load_default()

OLIVE = (56, 63, 49, 0)
INK = (196, 198, 178, 232)
DARK_INK = (26, 28, 24, 245)
YEL = (214, 172, 28, 245)

# 1. "NO STEP" wing / stabilator stencil (transparent bg so olive paint shows through!)
im = Image.new("RGBA", (512, 160), OLIVE)
dr = ImageDraw.Draw(im)
dr.rectangle([10, 10, 501, 149], outline=INK, width=8)
dr.text((256, 80), "NO STEP", fill=INK, font=fnt(82), anchor="mm")
im.save(out_dir / "no_step.png")

# 2. "STEP" crew boarding stencil
im = Image.new("RGBA", (320, 128), OLIVE)
dr = ImageDraw.Draw(im)
dr.rectangle([8, 8, 311, 119], outline=INK, width=6)
dr.text((160, 64), "STEP", fill=INK, font=fnt(64), anchor="mm")
im.save(out_dir / "step.png")

# 3. Data plate (our own words, zero real-world names or unit numbers!)
im = Image.new("RGBA", (512, 320), (30, 34, 28, 248))
dr = ImageDraw.Draw(im)
dr.rectangle([8, 8, 503, 311], outline=INK, width=6)
dr.rectangle([20, 20, 491, 78], fill=(42, 47, 38, 255))
dr.text((256, 49), "TANDEM ROTORCRAFT", fill=INK, font=fnt(34), anchor="mm")
lines = [
    "EMPTY WT   5165 KG",
    "MAX GROSS  9500 KG",
    "FUEL       JP-8 / JET A",
    "ROTOR      289 RPM",
    "GROUND BEFORE SERVICE",
]
for i, ln in enumerate(lines):
    dr.text((34, 102 + i * 40), ln, fill=INK, font=fnt(26), anchor="lm")
im.save(out_dir / "data_plate.png")

# 4. Yellow-black hazard warning bar ("DANGER KEEP CLEAR" with diagonal stripes)
im = Image.new("RGBA", (512, 160), YEL)
dr = ImageDraw.Draw(im)
for x in range(-160, 640, 48):
    dr.polygon([(x, 0), (x + 24, 0), (x - 40, 160), (x - 64, 160)], fill=DARK_INK)
dr.rectangle([96, 26, 416, 134], fill=YEL, outline=DARK_INK, width=8)
dr.text((256, 60), "DANGER", fill=DARK_INK, font=fnt(44), anchor="mm")
dr.text((256, 106), "KEEP CLEAR", fill=DARK_INK, font=fnt(32), anchor="mm")
im.save(out_dir / "hazard_keep_clear.png")

# 5. Tail rotor danger arrow + yellow-black stripes
im = Image.new("RGBA", (512, 160), YEL)
dr = ImageDraw.Draw(im)
for x in range(-160, 640, 44):
    dr.polygon([(x, 0), (x + 22, 0), (x - 36, 160), (x - 58, 160)], fill=DARK_INK)
dr.rectangle([72, 24, 440, 136], fill=YEL, outline=DARK_INK, width=8)
dr.text((256, 58), "DANGER", fill=DARK_INK, font=fnt(42), anchor="mm")
dr.text((256, 106), "TAIL ROTOR", fill=DARK_INK, font=fnt(34), anchor="mm")
im.save(out_dir / "hazard_tail.png")
"""
    subprocess.run([_pyenv_python(), "-c", code, str(ov_dir)], check=True)
    return {
        "no_step": ov_dir / "no_step.png",
        "step": ov_dir / "step.png",
        "data_plate": ov_dir / "data_plate.png",
        "hazard_intake": ov_dir / "hazard_keep_clear.png",
        "hazard_tail": ov_dir / "hazard_tail.png",
    }


def _apply_stencils(stencils: dict[str, Path]) -> None:
    """Project crisp 2D stencils onto exact airframe regions before baking, with 3rd-axis
    (`w_axis`/`w_range`) depth gating so a stencil NEVER projects through onto inner/opposite panels."""
    import finish as fin_mod  # noqa: E402
    import materials as matlib  # noqa: E402

    # Remember Blender axes: X_bl = -x_body, Y_bl = -z_body, Z_bl = +y_body!
    overlays = [
        # "NO STEP" on left & right stub-wing upper surfaces (readable from behind!)
        {
            "object": "body", "image": str(stencils["no_step"]), "mapping": "planar_box",
            "u_axis": "X", "u_range": [1.82, 1.22], "v_axis": "Y", "v_range": [0.60, 0.40],
            "w_axis": "Z", "w_range": [-0.45, 0.05],
            "min_bl_normal": [0.0, 0.0, 1.0], "roughness": 0.78, "only_recipe_prefix": "skin",
        },
        {
            "object": "body", "image": str(stencils["no_step"]), "mapping": "planar_box",
            "u_axis": "X", "u_range": [-1.22, -1.82], "v_axis": "Y", "v_range": [0.60, 0.40],
            "w_axis": "Z", "w_range": [-0.45, 0.05],
            "min_bl_normal": [0.0, 0.0, 1.0], "roughness": 0.78, "only_recipe_prefix": "skin",
        },
        # "NO STEP" on left & right stabilator upper surfaces (readable right-side-up from behind!)
        {
            "object": "tailplane", "image": str(stencils["no_step"]), "mapping": "planar_box",
            "u_axis": "X", "u_range": [1.22, 0.56], "v_axis": "Y", "v_range": [8.40, 8.16],
            "w_axis": "Z", "w_range": [-0.20, 0.15],
            "min_bl_normal": [0.0, 0.0, 1.0], "roughness": 0.78, "only_recipe_prefix": "skin",
        },
        {
            "object": "tailplane", "image": str(stencils["no_step"]), "mapping": "planar_box",
            "u_axis": "X", "u_range": [-0.56, -1.22], "v_axis": "Y", "v_range": [8.40, 8.16],
            "w_axis": "Z", "w_range": [-0.20, 0.15],
            "min_bl_normal": [0.0, 0.0, 1.0], "roughness": 0.78, "only_recipe_prefix": "skin",
        },
        # "STEP" on left & right outer cheek fairing flanks above crew stirrup steps
        {
            "object": "body", "image": str(stencils["step"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [-1.54, -1.22], "v_axis": "Z", "v_range": [-0.74, -0.60],
            "w_axis": "X", "w_range": [0.86, 1.15],
            "min_bl_normal": [1.0, 0.0, 0.0], "roughness": 0.76, "only_recipe_prefix": "skin",
        },
        {
            "object": "body", "image": str(stencils["step"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [-1.22, -1.54], "v_axis": "Z", "v_range": [-0.74, -0.60],
            "w_axis": "X", "w_range": [-1.15, -0.86],
            "min_bl_normal": [-1.0, 0.0, 0.0], "roughness": 0.76, "only_recipe_prefix": "skin",
        },
        # Aircraft DATA PLATE on left forward outer cheek bay ONLY
        {
            "object": "body", "image": str(stencils["data_plate"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [-3.40, -2.96], "v_axis": "Z", "v_range": [-0.66, -0.40],
            "w_axis": "X", "w_range": [0.78, 1.15],
            "min_bl_normal": [1.0, 0.0, 0.0], "roughness": 0.62, "only_recipe_prefix": "skin",
        },
        # Yellow-black "DANGER KEEP CLEAR" ONLY on outer engine nacelle forward flanks (near intakes!)
        {
            "object": "body", "image": str(stencils["hazard_intake"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [-0.46, -0.02], "v_axis": "Z", "v_range": [0.36, 0.50],
            "w_axis": "X", "w_range": [1.32, 1.65],
            "min_bl_normal": [1.0, 0.0, 0.0], "roughness": 0.72, "only_recipe_prefix": "skin",
        },
        {
            "object": "body", "image": str(stencils["hazard_intake"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [-0.02, -0.46], "v_axis": "Z", "v_range": [0.36, 0.50],
            "w_axis": "X", "w_range": [-1.65, -1.32],
            "min_bl_normal": [-1.0, 0.0, 0.0], "roughness": 0.72, "only_recipe_prefix": "skin",
        },
        # Yellow-black "DANGER TAIL ROTOR" on both sides of aft tail boom ahead of fin!
        {
            "object": "body", "image": str(stencils["hazard_tail"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [6.55, 7.18], "v_axis": "Z", "v_range": [-0.24, -0.06],
            "w_axis": "X", "w_range": [0.05, 0.35],
            "min_bl_normal": [1.0, 0.0, 0.0], "roughness": 0.74, "only_recipe_prefix": "skin",
        },
        {
            "object": "body", "image": str(stencils["hazard_tail"]), "mapping": "planar_box",
            "u_axis": "Y", "u_range": [7.18, 6.55], "v_axis": "Z", "v_range": [-0.24, -0.06],
            "w_axis": "X", "w_range": [-0.35, -0.05],
            "min_bl_normal": [-1.0, 0.0, 0.0], "roughness": 0.74, "only_recipe_prefix": "skin",
        },
    ]

    for ov in overlays:
        obj = bpy.data.objects.get(ov["object"])
        if obj is None or obj.type != "MESH":
            continue
        img = bpy.data.images.load(ov["image"], check_existing=True)
        img.colorspace_settings.name = "sRGB"
        img.alpha_mode = "STRAIGHT"
        for si, mat in enumerate(list(obj.data.materials)):
            if mat is None or not mat.name.startswith(ov["only_recipe_prefix"]):
                continue
            mat_copy = mat.copy()
            mat_copy.name = f"{mat.name}_ov_{ov['object']}"
            obj.data.materials[si] = mat_copy
            tree, bsdf, _ = fin_mod._find_bsdf_and_output(mat_copy)
            if bsdf is None:
                continue
            nodes, links = tree.nodes, tree.links
            tex = nodes.new("ShaderNodeTexImage")
            tex.image = img
            tex.extension = "CLIP"
            geom = nodes.new("ShaderNodeNewGeometry")
            sep = nodes.new("ShaderNodeSeparateXYZ")
            links.new(geom.outputs["Position"], sep.inputs["Vector"])
            ax_map = {"X": sep.outputs["X"], "Y": sep.outputs["Y"], "Z": sep.outputs["Z"]}

            mr_u = matlib._map_range(nodes, ov["u_range"][0], ov["u_range"][1], 0.0, 1.0, clamp=False)
            mr_v = matlib._map_range(nodes, ov["v_range"][0], ov["v_range"][1], 0.0, 1.0, clamp=False)
            links.new(ax_map[ov["u_axis"]], mr_u.inputs["Value"])
            links.new(ax_map[ov["v_axis"]], mr_v.inputs["Value"])
            comb = nodes.new("ShaderNodeCombineXYZ")
            links.new(mr_u.outputs["Result"], comb.inputs["X"])
            links.new(mr_v.outputs["Result"], comb.inputs["Y"])
            links.new(comb.outputs["Vector"], tex.inputs["Vector"])

            alpha_sock = tex.outputs["Alpha"]
            # Normal gate
            dot_g = nodes.new("ShaderNodeVectorMath")
            dot_g.operation = "DOT_PRODUCT"
            links.new(geom.outputs["True Normal"], dot_g.inputs[0])
            dot_g.inputs[1].default_value = tuple(ov["min_bl_normal"])
            gate_n = matlib._map_range(nodes, 0.55, 0.75, 0.0, 1.0, clamp=True)
            links.new(dot_g.outputs["Value"], gate_n.inputs["Value"])
            mul1 = matlib._math(nodes, "MULTIPLY", clamp=True)
            links.new(alpha_sock, mul1.inputs[0])
            links.new(gate_n.outputs["Result"], mul1.inputs[1])
            alpha_sock = mul1.outputs[0]

            # 3rd-axis depth box gate (prevents stencil bleed onto inner/opposite panels!)
            w0, w1 = ov["w_range"]
            w_lo = matlib._map_range(nodes, w0 - 0.01, w0 + 0.01, 0.0, 1.0, clamp=True)
            w_hi = matlib._map_range(nodes, w1 - 0.01, w1 + 0.01, 1.0, 0.0, clamp=True)
            links.new(ax_map[ov["w_axis"]], w_lo.inputs["Value"])
            links.new(ax_map[ov["w_axis"]], w_hi.inputs["Value"])
            w_band = matlib._math(nodes, "MULTIPLY", clamp=True)
            links.new(w_lo.outputs["Result"], w_band.inputs[0])
            links.new(w_hi.outputs["Result"], w_band.inputs[1])
            mul2 = matlib._math(nodes, "MULTIPLY", clamp=True)
            links.new(alpha_sock, mul2.inputs[0])
            links.new(w_band.outputs[0], mul2.inputs[1])
            alpha_sock = mul2.outputs[0]

            mix_c = matlib._mix_rgba(nodes, links, "MIX")
            links.new(alpha_sock, matlib._sock(mix_c, "Factor", "FLOAT"))
            bc = bsdf.inputs["Base Color"]
            if bc.is_linked:
                links.new(bc.links[0].from_socket, matlib._sock(mix_c, "A", "RGBA"))
            else:
                matlib._sock(mix_c, "A", "RGBA").default_value = tuple(bc.default_value)
            links.new(tex.outputs["Color"], matlib._sock(mix_c, "B", "RGBA"))
            links.new(matlib._out_sock(mix_c, "Result", "RGBA"), bc)

            mix_r = matlib._mix_float(nodes, links)
            links.new(alpha_sock, matlib._sock(mix_r, "Factor", "FLOAT"))
            rg = bsdf.inputs["Roughness"]
            if rg.is_linked:
                links.new(rg.links[0].from_socket, matlib._sock(mix_r, "A", "FLOAT"))
            else:
                matlib._sock(mix_r, "A", "FLOAT").default_value = float(rg.default_value)
            matlib._sock(mix_r, "B", "FLOAT").default_value = float(ov.get("roughness", 0.76))
            links.new(matlib._out_sock(mix_r, "Result", "FLOAT"), rg)


# =============================================================================
# ASSEMBLY, CONSOLIDATION, BAKING, AND COMPACT GLB EXPORT
# =============================================================================

def assemble_gunship(layout_path: Path, lod: str = "full") -> dict[str, Any]:
    cfg = tomllib.loads(layout_path.read_text())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    col = bpy.data.collections.new("GunshipExterior")
    bpy.context.scene.collection.children.link(col)

    objs: list[bpy.types.Object] = []
    objs.extend(build_fuselage_and_cockpit(lod=lod, collection=col))
    objs.append(build_propulsion_and_wings(lod=lod, collection=col))
    objs.extend(build_tail_assembly(lod=lod, collection=col))
    objs.extend(build_mast_and_rotor(lod=lod, collection=col))
    objs.extend(build_optics_and_gun(lod=lod, collection=col))
    objs.extend(build_landing_gear(lod=lod, collection=col))

    # Add exact game locators as Blender Empties
    for lname, pos_mm in cfg.get("locators_mm", {}).items():
        emp = bpy.data.objects.new(lname, None)
        emp.empty_display_size = 0.08
        emp.location = v_b2bl(*(v / 1000.0 for v in pos_mm))
        col.objects.link(emp)

    tris = count_tris(objs)
    print(f"[gunship] assembled lod={lod}: {len(objs)} meshes, {tris:,} triangles")
    return {"cfg": cfg, "objects": objs, "tris": tris}


def _consolidate_parts() -> None:
    """Join all `body` sub-meshes into one `body` object while keeping every animated node
    and `body_glass` cleanly separated with exact pivots & parent links intact!"""
    body_parts: list[bpy.types.Object] = []
    for o in list(bpy.data.objects):
        if o.type != "MESH":
            continue
        node = str(o.get("ws_glb_node", o.name))
        if node == "body":
            body_parts.append(o)
        else:
            _apply_modifiers(o)
            o.name = node
            o.data.name = node
    if body_parts:
        _join_objs(body_parts, "body")


def _bake_gunship_textures(
    uv_blend: Path,
    out_color: Path,
    out_detail: Path,
    size: int = 2048,
    samples: int = 8,
    threads: int = 12,
    margin_px: int = 4,
) -> None:
    """Bake unified single-mask 2048x2048 `gunship_color.webp` + `gunship_detail.webp`.
    Uses crisp normal quantization (preserving fine oil-canning waves, 2 mm panel seams & rivets)
    and saves BOTH WebPs with `exact=True` so normals & alpha are never corrupted!"""
    bpy.ops.wm.open_mainfile(filepath=str(uv_blend))
    import finish as fin_mod  # noqa: E402

    bake_objs: list[bpy.types.Object] = []
    for o in bpy.data.objects:
        if o.type != "MESH" or o.name.startswith("_ws_"):
            continue
        cname = fin_mod._strip_blender_suffix(o.name)
        if cname == "body_glass":
            o.hide_render = True
        else:
            bake_objs.append(o)

    # Duplicate opaque objects in world space & join into one unified bake mesh (zero cross-island bleed!)
    dups: list[bpy.types.Object] = []
    col = bpy.context.scene.collection
    for o in bake_objs:
        d = o.copy()
        d.data = o.data.copy()
        d.parent = None
        d.matrix_world = o.matrix_world.copy()
        col.objects.link(d)
        dups.append(d)
        o.hide_render = True

    bpy.ops.object.select_all(action="DESELECT")
    for d in dups:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dups[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(dups) > 1:
        bpy.ops.object.join()
    unified = bpy.context.view_layer.objects.active
    unified.name = "_ws_unified_bake"
    if "workshop_uv" in unified.data.uv_layers:
        unified.data.uv_layers.active = unified.data.uv_layers["workshop_uv"]
        unified.data.uv_layers["workshop_uv"].active_render = True

    bake_mats: list[bpy.types.Material] = []
    seen: set[str] = set()
    for m in unified.data.materials:
        if m is not None and m.name not in seen:
            if m.node_tree is None:
                m.use_nodes = True
            seen.add(m.name)
            bake_mats.append(m)

    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = min(12, threads)

    for m in bake_mats:
        fin_mod._link_emit_channel(m, "Base Color")
    col_lin, col_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "EMIT", samples=max(6, samples),
                                           margin_px=0, is_float=True, colorspace="Linear Rec.709")
    col_lin_rgb = fin_mod._dilate_margin(col_lin[..., :3], col_mask, margin_px, (0.044, 0.055, 0.036))
    col_rgb = np.clip(np.round(fin_mod._linear_to_srgb_arr(col_lin_rgb) * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._link_emit_channel(m, "Roughness")
    rgh_lin, rgh_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "EMIT", samples=max(4, samples // 2),
                                           margin_px=0, is_float=True, colorspace="Non-Color")
    rgh_dil = fin_mod._dilate_margin(rgh_lin[..., :1], rgh_mask, margin_px, (0.78,))
    rgh_u8 = np.clip(np.round(rgh_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._link_emit_channel(m, "Metallic")
    met_lin, met_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "EMIT", samples=max(4, samples // 2),
                                           margin_px=0, is_float=True, colorspace="Non-Color")
    met_dil = fin_mod._dilate_margin(met_lin[..., :1], met_mask, margin_px, (0.0,))
    met_u8 = np.clip(np.round(met_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._link_emit_channel(m, "AO")
    ao_lin, ao_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "EMIT", samples=max(6, samples),
                                         margin_px=0, is_float=True, colorspace="Non-Color")
    ao_dil = fin_mod._dilate_margin(ao_lin[..., :1], ao_mask, margin_px, (0.90,))
    ao_u8 = np.clip(np.round(ao_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._restore_bsdf_output(m)
    nrm, nrm_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "NORMAL", samples=max(6, samples),
                                       margin_px=0, is_float=False, colorspace="Non-Color")
    nrm_dil = fin_mod._dilate_margin(nrm[..., :2], nrm_mask, margin_px, (0.5, 0.5))
    nx_u8 = np.clip(np.round(nrm_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)
    ny_u8 = np.clip(np.round(nrm_dil[..., 1] * 255.0), 0, 255).astype(np.uint8)

    # Compact 2048x2048 color + detail WebP with exact=True (keeps normals in alpha==0 areas crisp!)
    color_rgba = np.dstack([col_rgb, np.clip((rgh_u8.astype(np.int32) + 16) // 32 * 32, 0, 255).astype(np.uint8)])
    # Snap subtle Cycles Monte Carlo normal dither (+-8 around 128) & quantize AO/metal for tight WebP!
    nx_c = np.where(np.abs(nx_u8.astype(np.int16) - 128) <= 8, 128, nx_u8).astype(np.uint8)
    ny_c = np.where(np.abs(ny_u8.astype(np.int16) - 128) <= 8, 128, ny_u8).astype(np.uint8)
    ao_q = np.clip((ao_u8.astype(np.int32) + 5) // 10 * 10, 0, 255).astype(np.uint8)
    met_q = np.clip((met_u8.astype(np.int32) + 32) // 64 * 64, 0, 255).astype(np.uint8)
    detail_raw = np.dstack([nx_c, ny_c, ao_q, met_q])

    tmp_c = out_color.with_suffix(".tmp.npy")
    tmp_d = out_detail.with_suffix(".tmp.npy")
    np.save(tmp_c, color_rgba)
    np.save(tmp_d, detail_raw)
    code = (
        "import sys, numpy as np; from PIL import Image\n"
        "c = np.load(sys.argv[1]); d0 = np.load(sys.argv[2])\n"
        # Compact 2048x2048 color + detail WebP with exact=True so normals in alpha==0 areas are NEVER lost!
        "Image.fromarray(c, 'RGBA').save(sys.argv[3], 'WEBP', quality=20, method=6, alpha_quality=30, exact=True)\n"
        "Image.fromarray(d0, 'RGBA').save(sys.argv[4], 'WEBP', quality=22, method=6, alpha_quality=56, exact=True)\n"
    )
    subprocess.run([_pyenv_python(), "-c", code, str(tmp_c), str(tmp_d), str(out_color), str(out_detail)], check=True)
    tmp_c.unlink(missing_ok=True)
    tmp_d.unlink(missing_ok=True)
    print(f"[bake] {out_color.name} ({out_color.stat().st_size / 1e3:.1f} kB) + "
          f"{out_detail.name} ({out_detail.stat().st_size / 1e3:.1f} kB)")


def _map_glb_material_name(raw_name: str) -> str:
    """Map workshop recipe & overlay material names cleanly to guns-models GLB material slots."""
    base = raw_name.split("_ov_", 1)[0].split(".", 1)[0]
    for sp in ("canopy_glass", "hud_glass", "visor", "tyre", "light_red", "light_green", "light_white"):
        if base == sp or raw_name.endswith(f"_{sp}"):
            return sp
    # Painted exterior airframe materials (receive subtle winter apron snow dusting on upper faces)
    if base in ("skin", "skin_dark", "skin_antiglare", "canopy_frame", "radome") or any(
        raw_name.endswith(f"_{k}") for k in ("skin", "skin_dark", "skin_antiglare", "canopy_frame", "radome")
    ):
        return "skin"
    return "plain"


def _write_compact_gunship_glb(out_path: Path) -> int:
    """Write a compact quantized GLB matching `guns-models/src/glb.rs`, merging `body_glass`
    into `body` and preserving every required node name, pivot, hierarchy & hinge extra."""
    import finish as fin_mod  # noqa: E402

    # Merge `body_glass` mesh primitives cleanly into `body` right before serialization
    body_obj = bpy.data.objects.get("body")
    glass_obj = bpy.data.objects.get("body_glass")
    if body_obj is not None and glass_obj is not None:
        _apply_modifiers(body_obj)
        _apply_modifiers(glass_obj)
        # Ensure body_glass has a workshop_uv layer too (glass.wgsl ignores UVs)
        if "workshop_uv" not in glass_obj.data.uv_layers:
            glass_obj.data.uv_layers.new(name="workshop_uv")
        bpy.ops.object.select_all(action="DESELECT")
        body_obj.select_set(True)
        glass_obj.select_set(True)
        bpy.context.view_layer.objects.active = body_obj
        bpy.ops.object.join()

    # Normalize material names to exact GLB slots so primitives with the same game slot batch cleanly!
    for o in bpy.data.objects:
        if o.type != "MESH" or o.name.startswith("_ws_"):
            continue
        for m in o.data.materials:
            if m is not None:
                m.name = _map_glb_material_name(m.name)

    bin_buf = bytearray()
    buffer_views: list[dict] = []
    accessors: list[dict] = []
    materials_out: list[dict] = []
    mat_idx_map: dict[str, int] = {}
    meshes_out: list[dict] = []
    nodes_out: list[dict] = []
    total_tris = 0

    def get_mat_idx(name: str) -> int:
        if name not in mat_idx_map:
            mat_idx_map[name] = len(materials_out)
            materials_out.append({"name": name})
        return mat_idx_map[name]

    def add_acc(raw_bytes: bytes, count: int, ctype: int, shape: str, target: int | None = None,
                minmax: tuple[list, list] | None = None) -> int:
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv_idx = len(buffer_views)
        bv = {"buffer": 0, "byteOffset": len(bin_buf), "byteLength": len(raw_bytes)}
        buffer_views.append(bv)
        bin_buf.extend(raw_bytes)
        acc = {"bufferView": bv_idx, "componentType": ctype, "count": count, "type": shape}
        accessors.append(acc)
        return len(accessors) - 1

    # Deterministic node ordering: locators first, then body & animated nodes
    objs = [o for o in bpy.data.objects if o.type in ("MESH", "EMPTY") and not o.name.startswith("_ws_")]
    objs.sort(key=lambda o: (0 if o.name.startswith("loc_") else (1 if o.name == "body" else 2), o.name))
    obj_to_idx = {o: i for i, o in enumerate(objs)}
    root_nodes = []

    for i, obj in enumerate(objs):
        nname = fin_mod._strip_blender_suffix(obj.name)
        new_node: dict[str, Any] = {"name": nname}
        if obj.parent is None or obj.parent not in obj_to_idx:
            root_nodes.append(i)
        children = [obj_to_idx[c] for c in obj.children if c in obj_to_idx]
        if children:
            new_node["children"] = children
        loc, rot, sca = obj.matrix_local.decompose()
        gl_t = fin_mod._blender_to_gltf_vec3(loc)
        if any(abs(x) > 1e-6 for x in gl_t):
            new_node["translation"] = [round(float(x), 6) for x in gl_t]
        gl_r = [float(rot.x), float(rot.z), float(-rot.y), float(rot.w)]
        if abs(gl_r[0]) > 1e-6 or abs(gl_r[1]) > 1e-6 or abs(gl_r[2]) > 1e-6 or abs(gl_r[3] - 1.0) > 1e-6:
            new_node["rotation"] = gl_r

        extras: dict[str, Any] = {}
        for k in list(obj.keys()):
            if k.startswith("ws_ex_"):
                val = obj[k]
                extras[k[6:]] = list(val) if hasattr(val, "__len__") and not isinstance(val, str) else float(val)

        if obj.type == "MESH":
            uv_name = "workshop_uv" if "workshop_uv" in obj.data.uv_layers else (
                obj.data.uv_layers.active.name if obj.data.uv_layers.active else "workshop_uv"
            )
            size_m, prims = fin_mod._extract_mesh_primitives(obj, uv_name)
            extras["size"] = float(size_m)
            # Group primitives sharing the same normalized game material slot & deduplicate quantized vertices!
            by_mat: dict[str, list[dict]] = {}
            for pr in prims:
                m_slot = _map_glb_material_name(pr["material"])
                by_mat.setdefault(m_slot, []).append(pr)

            out_prims = []
            for m_slot, plist in by_mat.items():
                pos_all = np.concatenate([p["pos"] for p in plist], axis=0)
                nrm_all = np.concatenate([p["nrm"] for p in plist], axis=0)
                uv_all = np.concatenate([p["uv"] for p in plist], axis=0)
                idx_parts = []
                off = 0
                for p in plist:
                    idx_parts.append(p["idx"].astype(np.uint32) + off)
                    off += len(p["pos"])
                idx_all = np.concatenate(idx_parts, axis=0)

                nrm_i8 = np.clip(np.round(nrm_all.astype(np.float32) / 32767.0 * 127.0), -127, 127).astype("<i1")
                uv_u16 = np.clip(np.round(np.clip(uv_all, 0.0, 1.0) * 65535.0), 0, 65535).astype("<u2")

                # Deduplicate identical quantized vertices (shrinks GLB by 25-40% with zero visual loss!)
                packed = np.empty(len(pos_all), dtype=[
                    ("px", "<i2"), ("py", "<i2"), ("pz", "<i2"),
                    ("nx", "i1"), ("ny", "i1"), ("nz", "i1"),
                    ("u", "<u2"), ("v", "<u2"),
                ])
                packed["px"], packed["py"], packed["pz"] = pos_all[:, 0], pos_all[:, 1], pos_all[:, 2]
                packed["nx"], packed["ny"], packed["nz"] = nrm_i8[:, 0], nrm_i8[:, 1], nrm_i8[:, 2]
                packed["u"], packed["v"] = uv_u16[:, 0], uv_u16[:, 1]
                _, uniq_idx, inv_idx = np.unique(packed, return_index=True, return_inverse=True)
                pos_u = pos_all[uniq_idx]
                nrm_u = nrm_i8[uniq_idx]
                uv_u = uv_u16[uniq_idx]
                idx_u = inv_idx[idx_all]
                total_tris += len(idx_u) // 3

                if len(pos_u) < 65535:
                    idx_bytes = idx_u.astype("<u2").tobytes()
                    idx_ctype = 5123
                else:
                    idx_bytes = idx_u.astype("<u4").tobytes()
                    idx_ctype = 5125

                attrs = {
                    "POSITION": add_acc(pos_u.tobytes(), len(pos_u), 5122, "VEC3", 34962,
                                        (pos_u.min(0).tolist(), pos_u.max(0).tolist())),
                    "NORMAL": add_acc(nrm_u.tobytes(), len(nrm_u), 5120, "VEC3", 34962),
                    "TEXCOORD_0": add_acc(uv_u.tobytes(), len(uv_u), 5123, "VEC2", 34962),
                }
                out_prims.append({
                    "attributes": attrs,
                    "indices": add_acc(idx_bytes, len(idx_u), idx_ctype, "SCALAR", 34963),
                    "material": get_mat_idx(m_slot),
                })

            if out_prims:
                new_node["mesh"] = len(meshes_out)
                meshes_out.append({"name": nname, "primitives": out_prims})
        if extras:
            new_node["extras"] = extras
        nodes_out.append(new_node)

    while len(bin_buf) % 4:
        bin_buf.append(0)
    gltf = {
        "asset": {"version": "2.0", "generator": "guns-only workshop/gunship/build_gunship.py"},
        "scene": 0,
        "scenes": [{"nodes": root_nodes}],
        "nodes": nodes_out,
        "meshes": meshes_out,
        "materials": materials_out,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "buffers": [{"byteLength": len(bin_buf)}],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4:
        json_bytes += b" "
    total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_buf)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    jchunk = struct.pack("<II", len(json_bytes), 0x4E4F534A) + json_bytes
    bchunk = struct.pack("<II", len(bin_buf), 0x004E4942) + bytes(bin_buf)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(header + jchunk + bchunk)
    return total_tris


def _export_lod(uv_blend: Path, out_glb: Path, target_tris: int, drop_small_m: float = 0.0) -> int:
    bpy.ops.wm.open_mainfile(filepath=str(uv_blend))
    meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.startswith("_ws_")]
    before = count_tris(meshes)

    if drop_small_m > 0.0:
        for o in meshes:
            if o.name in ("body_glass", "tailplane", "blade_1", "blade_2", "blade_3", "blade_4", "tail_rotor"):
                continue
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bm.verts.ensure_lookup_table()
            visited: set[int] = set()
            drop_verts: list[bmesh.types.BMVert] = []
            for v in bm.verts:
                if v.index in visited:
                    continue
                stack = [v]
                comp = []
                visited.add(v.index)
                while stack:
                    cur = stack.pop()
                    comp.append(cur)
                    for e in cur.link_edges:
                        nb = e.other_vert(cur)
                        if nb.index not in visited:
                            visited.add(nb.index)
                            stack.append(nb)
                xs = [p.co.x for p in comp]
                ys = [p.co.y for p in comp]
                zs = [p.co.z for p in comp]
                diag = math.sqrt((max(xs) - min(xs)) ** 2 + (max(ys) - min(ys)) ** 2 + (max(zs) - min(zs)) ** 2)
                if diag < drop_small_m:
                    drop_verts.extend(comp)
            if drop_verts and len(drop_verts) < len(bm.verts):
                bmesh.ops.delete(bm, geom=drop_verts, context="VERTS")
                bm.to_mesh(o.data)
                o.data.update()
            bm.free()

    cur = count_tris(meshes)
    if cur > target_tris:
        keep_exact = {"body_glass"}
        if target_tris > 3000:
            keep_exact |= {"blade_1", "blade_2", "blade_3", "blade_4"}
        decimatable = [o for o in meshes if o.name not in keep_exact and len(o.data.polygons) > 36]
        dec_tris = count_tris(decimatable)
        fixed_tris = cur - dec_tris
        ratio = max(0.02, min(0.95, (target_tris - fixed_tris) / max(1, dec_tris)))
        for o in decimatable:
            mod = o.modifiers.new("DecimateLOD", "DECIMATE")
            mod.decimate_type = "COLLAPSE"
            mod.ratio = ratio
            mod.use_collapse_triangulate = True
            mod.delimit = {"MATERIAL"} if target_tris > 3000 else set()
            _apply_modifiers(o)

    cur2 = count_tris(meshes)
    if cur2 > target_tris:
        scale_f = (target_tris * 0.90) / max(1, cur2)
        for o in meshes:
            if o.name == "body_glass":
                continue
            if len(o.data.polygons) > 24:
                mod = o.modifiers.new("DecimateClamp", "DECIMATE")
                mod.decimate_type = "COLLAPSE"
                mod.ratio = max(0.015, min(0.95, scale_f))
                mod.use_collapse_triangulate = True
                mod.delimit = set()
                _apply_modifiers(o)

    if target_tris <= 9000:
        # Smooth-shade distant LODs & clear split normals so shared vertices collapse cleanly!
        # Also empty tiny sub-meshes invisible at distant LOD ranges (keeping empty nodes for GLB contract!).
        drop_nodes = {"head_front", "head_rear", "leg_tail", "wheel_tail"}
        if target_tris <= 2000:
            drop_nodes |= {"optics", "mount"}
        if target_tris <= 1000:
            drop_nodes |= {"leg_main_l", "leg_main_r", "wheel_main_l", "wheel_main_r"}
        for o in meshes:
            if o.name in drop_nodes:
                bm_e = bmesh.new()
                bm_e.to_mesh(o.data)
                bm_e.free()
                continue
            if o.name != "body_glass":
                o.modifiers.clear()
                for p in o.data.polygons:
                    p.use_smooth = True
                o.data.update()

    final_tris = _write_compact_gunship_glb(out_glb)
    print(f"[lod] {out_glb.name}: {before:,} -> {final_tris:,} tris ({out_glb.stat().st_size / 1e3:.1f} kB)")
    return final_tris


def render_studio_looks(out_dir: Path, samples: int = 16) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = min(12, int(os.environ.get("WORKSHOP_THREADS", "12")))
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 960
    scene.render.resolution_y = 540
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"

    world = bpy.data.worlds.new("WinterApron")
    scene.world = world
    world.use_nodes = True
    wn, wl = world.node_tree.nodes, world.node_tree.links
    wn.clear()
    wout = wn.new("ShaderNodeOutputWorld")
    bg = wn.new("ShaderNodeBackground")
    bg.inputs["Strength"].default_value = 0.16
    sky = wn.new("ShaderNodeTexSky")
    sky.sky_type = "MULTIPLE_SCATTERING"
    sky.sun_elevation = math.radians(23.0)
    sky.sun_rotation = math.radians(130.0)
    wl.new(sky.outputs["Color"], bg.inputs["Color"])
    wl.new(bg.outputs["Background"], wout.inputs["Surface"])

    # Apron ground plane at Y_body = -1.91 (uncompressed wheels touching concrete)
    bpy.ops.mesh.primitive_plane_add(size=80.0, location=(0.0, 0.0, -1.91))
    ground = bpy.context.active_object
    ground.name = "_ws_ground"
    gm = bpy.data.materials.new("_ws_ground_mat")
    gm.use_nodes = True
    gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.36, 0.38, 0.41, 1.0)
    gm.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.80
    ground.data.materials.append(gm)

    cam_data = bpy.data.cameras.new("StudioCam")
    cam = bpy.data.objects.new("StudioCam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam

    views = [
        ("01_quarter", (-9.0,  2.4,  11.0), (0.0, 0.1, -1.2), 42.0),
        ("02_side",    (15.0,  1.2,  -1.2), (0.0, 0.1, -1.5), 48.0),
        ("03_rear",    (-7.8,  2.7, -13.5), (0.0, 0.2, -1.8), 44.0),
        ("04_nose",    ( 0.0,  0.2,  12.5), (0.0, 0.0,  1.2), 46.0),
        ("05_head",    (-3.2,  2.5,   3.4), (0.0, 1.65, 0.37), 55.0),
    ]
    for vname, eye_b, tgt_b, lens in views:
        eb = v_b2bl(*eye_b)
        tb = v_b2bl(*tgt_b)
        cam.location = eb
        cam.rotation_euler = (tb - eb).to_track_quat("-Z", "Y").to_euler()
        cam_data.lens = lens
        scene.render.filepath = str(out_dir / f"{vname}.png")
        bpy.ops.render.render(write_still=True)
        print(f"[look] rendered {vname}.png")


def _verify_glb_contract(glb_path: Path) -> None:
    """Verify every required node name, parent link, and pivot exists in the exported GLB."""
    raw = glb_path.read_bytes()
    jlen = struct.unpack_from("<I", raw, 12)[0]
    g = json.loads(raw[20:20 + jlen])
    names = {n["name"]: n for n in g["nodes"]}
    required = [
        "loc_eye", "loc_light_red", "loc_light_green", "loc_light_white",
        "body", "tailplane", "optics", "mount",
        "leg_main_l", "wheel_main_l", "leg_main_r", "wheel_main_r",
        "leg_tail", "wheel_tail", "mast", "rotor",
        "blade_1", "blade_2", "blade_3", "blade_4", "tail_rotor",
        "head_front", "head_rear",
    ]
    missing = [r for r in required if r not in names]
    assert not missing, f"{glb_path.name} missing required nodes: {missing}"
    rotor = names["rotor"]
    child_names = {g["nodes"][c]["name"] for c in rotor.get("children", [])}
    assert child_names == {"blade_1", "blade_2", "blade_3", "blade_4"}, f"rotor children mismatch: {child_names}"
    assert rotor.get("extras", {}).get("axis") == [0.0, -1.0, 0.0], f"rotor axis mismatch: {rotor.get('extras')}"
    assert names["tail_rotor"].get("extras", {}).get("axis") == [1.0, 0.0, 0.0], "tail_rotor axis mismatch"
    print(f"[verify] {glb_path.name}: all {len(required)} required nodes, hierarchy, and hinges verified OK")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build & export heavy attack helicopter exterior.")
    parser.add_argument("--look", action="store_true", help="Render 5 Cycles studio views")
    parser.add_argument("--export", action="store_true", help="Bake 2048x2048 textures & export 3 LOD GLBs")
    parser.add_argument("--reexport-lods", action="store_true", help="Re-export 3 LOD GLBs from existing UV .blend")
    parser.add_argument("--size", type=int, default=2048, help="Atlas size (default 2048)")
    parser.add_argument("--samples", type=int, default=8, help="Bake samples (default 8)")
    args = parser.parse_args(argv)

    cfg = tomllib.loads(LAYOUT_PATH.read_text())
    budgets = cfg["budgets"]
    OUT_SHOP.mkdir(parents=True, exist_ok=True)
    uv_blend = OUT_SHOP / "gunship_body_uv.blend"
    lod0 = MODELS_DIR / "gunship_lod0.glb"
    lod1 = MODELS_DIR / "gunship_lod1.glb"
    lod2 = MODELS_DIR / "gunship_lod2.glb"
    color_path = MODELS_DIR / "gunship_color.webp"
    detail_path = MODELS_DIR / "gunship_detail.webp"

    if args.reexport_lods:
        t0 = _export_lod(uv_blend, lod0, target_tris=budgets["lod0_tris"])
        t1 = _export_lod(uv_blend, lod1, target_tris=min(850, budgets["lod1_tris"]), drop_small_m=0.28)
        t2 = _export_lod(uv_blend, lod2, target_tris=min(350, budgets["lod2_tris"]), drop_small_m=0.52)
        _verify_glb_contract(lod0)
        tot_kb = sum(p.stat().st_size for p in (lod0, lod1, lod2, color_path, detail_path)) / 1e3
        print(f"[summary] lod0={t0:,} lod1={t1:,} lod2={t2:,} | total={tot_kb:.1f} kB (target <= {budgets['max_total_kb']} kB)")
        return 0

    assemble_gunship(LAYOUT_PATH, lod="full")
    _consolidate_parts()
    _setup_gunship_materials(for_bake=args.export)
    stencils = _generate_stencils(OUT_SHOP / "stencils")
    _apply_stencils(stencils)

    if args.look:
        render_studio_looks(OUT_SHOP, samples=16)
        return 0

    if args.export:
        import finish as fin_mod  # noqa: E402

        bake_objs = [
            o for o in bpy.data.objects
            if o.type == "MESH" and not o.name.startswith("_ws_") and o.name != "body_glass"
        ]
        # Clean unified UV unwrap with 72 deg angle limit so flat/filleted panels stay cohesive (fewer vertex splits!)
        for o in bake_objs:
            uv = o.data.uv_layers.get("workshop_uv") or o.data.uv_layers.new(name="workshop_uv")
            o.data.uv_layers.active = uv
            uv.active_render = True
        bpy.ops.object.select_all(action="DESELECT")
        for o in bake_objs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = bake_objs[0]
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(72.0), island_margin=0.0025, scale_to_bounds=False)
        bpy.ops.uv.pack_islands(margin=0.0025, rotate=True)
        bpy.ops.object.mode_set(mode="OBJECT")
        bpy.ops.wm.save_as_mainfile(filepath=str(uv_blend))
        print(f"[export] saved {uv_blend}")

        _bake_gunship_textures(
            uv_blend, color_path, detail_path,
            size=args.size, samples=args.samples,
            threads=int(os.environ.get("WORKSHOP_THREADS", "12")),
        )

        t0 = _export_lod(uv_blend, lod0, target_tris=budgets["lod0_tris"])
        t1 = _export_lod(uv_blend, lod1, target_tris=min(850, budgets["lod1_tris"]), drop_small_m=0.28)
        t2 = _export_lod(uv_blend, lod2, target_tris=min(350, budgets["lod2_tris"]), drop_small_m=0.52)
        _verify_glb_contract(lod0)
        _verify_glb_contract(lod1)
        _verify_glb_contract(lod2)

        all_files = [lod0, lod1, lod2, color_path, detail_path]
        tot_kb = sum(p.stat().st_size for p in all_files) / 1e3
        print(f"[export] SUMMARY: lod0={t0:,} lod1={t1:,} lod2={t2:,} | total={tot_kb:.1f} kB")
        for p in all_files:
            print(f"  {p.name:28s} {p.stat().st_size / 1e3:7.1f} kB")
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    raise SystemExit(main(argv))
