#!/usr/bin/env python3
"""Workshop finishing pipeline: turns a .blend or .glb with recipe materials into
a packed game GLB plus paired _color.webp and _detail.webp textures.

Usage (runs under Blender automatically if invoked from plain Python):
    python3 tools/workshop/finish.py INPUT.{blend|glb} OUTPUT.glb [options]
    blender -b --factory-startup -t 12 --python-exit-code 1 --python tools/workshop/finish.py -- \\
        INPUT.{blend|glb} OUTPUT.glb [options]

Options:
    --size N             Atlas size in pixels (default: 2048; supports 4096)
    --lettering-size N   Bake colour at N px and sharpen when reducing to --size (default: 4096)
    --samples N          Cycles samples per bake pass (default: 12)
    --threads N          Cycles CPU threads, max 12 (default: 12)
    --recipes JSON       Optional recipe mapping file for existing GLBs
    --swatches JSON      Optional reserved UV swatch table (e.g. eagle.rs swatches)
    --keep-uvs LIST      Comma-separated node names whose existing UVs must be kept
    --cc0 DIR            CC0 scan cache directory (default: ~/.local/state/guns-only/workshop/cc0)
    --margin N           Bake bleed margin in pixels at 2048 (default: 16)
    --save-blend PATH    Optional path to save the intermediate prepared .blend scene
"""

from __future__ import annotations

import argparse
import io
import json
import math
import os
import re
import struct
import subprocess
import sys
import time
from pathlib import Path

# Auto-launch under Blender if executed from standard Python.
try:
    import bpy
    import bmesh
    from mathutils import Vector, Matrix, Quaternion
except ImportError:
    if __name__ == "__main__":
        cmd = [
            "blender", "-b", "--factory-startup", "-t", "12",
            "--python-exit-code", "1", "--python", str(Path(__file__).resolve()),
            "--", *sys.argv[1:],
        ]
        raise SystemExit(subprocess.call(cmd))
    raise

import numpy as np

# Ensure sibling modules in tools/workshop are importable.
THIS_DIR = Path(__file__).resolve().parent
if str(THIS_DIR) not in sys.path:
    sys.path.insert(0, str(THIS_DIR))

import materials as matlib

# Game-special material names recognized by core/crates/guns-models/src/lib.rs.
GAME_SPECIAL_MATS = {
    "plain", "canopy_glass", "nozzle_hot", "nozzle_metal", "visor", "screen",
    "light_red", "light_green", "light_white", "tyre", "seat", "hud_glass",
    "skin", "gear_handle", "skin_dark", "radome", "canopy_frame",
}

GLASS_OR_SCREEN_MATS = {"screen", "canopy_glass", "hud_glass"}

# Hero eye-focus parts (panels, lettering, sticks, HUD, switches) get 2.6x linear (~6.8x area).
HERO_DENSITY_KEYS = (
    "panel", "icp", "ufcp", "hud", "stick", "throttle", "grip", "hand",
    "warning", "lamp", "undercarriage", "gear", "bezel", "switch", "gauge",
    "dial", "knob", "lever", "placard", "compass", "instrument",
)

# Foreground cockpit trim (coaming, consoles, canopy bow/sills, forearms) gets 2.0x linear (4x area).
HIGH_DENSITY_KEYS = (
    "coaming", "pedestal", "console", "forearm", "canopy_bow", "canopy_sill",
    "sill", "bow", "dash", "glareshield", "glare", "mirror", "handle", "visor",
)

LOW_DENSITY_KEYS = (
    "floor", "tub", "aft", "rear", "back", "seat", "pilot_body", "trunk",
    "wall_rear", "bulkhead", "cargo", "roof_rear",
)


# ---- Raw GLB reader for exact manifest preservation ----

def read_raw_glb(path: Path) -> tuple[dict, bytes]:
    raw = path.read_bytes()
    if len(raw) < 28 or raw[:4] != b"glTF":
        raise ValueError(f"{path}: not a GLB file")
    at = 12
    scene, body = None, b""
    while at + 8 <= len(raw):
        clen, ctype = struct.unpack_from("<II", raw, at)
        chunk = raw[at + 8 : at + 8 + clen]
        if ctype == 0x4E4F534A:
            scene = json.loads(chunk.decode("utf-8"))
        elif ctype == 0x004E4942:
            body = chunk
        at += 8 + clen
    if scene is None:
        raise ValueError(f"{path}: missing JSON chunk")
    return scene, body


def read_glb_accessor(scene: dict, body: bytes, acc_idx: int) -> np.ndarray:
    acc = scene["accessors"][acc_idx]
    bv = scene["bufferViews"][acc["bufferView"]]
    count = acc["count"]
    ctype = acc["componentType"]
    shape = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    dt = np.dtype({5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}[ctype])
    start = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride")
    item_bytes = dt.itemsize * shape
    if stride is None or stride == item_bytes:
        arr = np.frombuffer(body, dtype=dt, count=count * shape, offset=start).reshape(count, shape)
    else:
        arr = np.vstack([
            np.frombuffer(body, dtype=dt, count=shape, offset=start + i * stride)
            for i in range(count)
        ])
    arr = arr.astype(np.float64)
    if ctype == 5120:
        arr /= 127.0
    elif ctype == 5122:
        arr /= 32767.0
    elif ctype == 5123 and acc["type"] != "SCALAR":
        arr /= 65535.0
    return arr


def _strip_blender_suffix(name: str) -> str:
    return re.sub(r"\.\d{3}$", "", name)


def _is_keep_uv_node(name: str, extra_keep: set[str]) -> bool:
    if name in extra_keep:
        return True
    if name.startswith("screen_") or name == "hud_glass" or name == "canopy_glass":
        return True
    return False


def _is_glass_or_screen_mat(mat_name: str) -> bool:
    base = _strip_blender_suffix(mat_name).split(":", 1)[0]
    return base in GLASS_OR_SCREEN_MATS


def _priority_weight(obj_name: str, obj) -> float:
    """Return linear UV scale multiplier: 2.6 (~6.8x area) for hero panel/grips/lettering,
    2.0 (4x area) for foreground trim/consoles/coaming, and 1.0 (1x area) for floor/rear/seat."""
    low = obj_name.lower()
    if any(k in low for k in LOW_DENSITY_KEYS):
        return 1.0
    if any(k in low for k in HERO_DENSITY_KEYS):
        return 2.6
    if any(k in low for k in HIGH_DENSITY_KEYS):
        return 2.0
    if obj.type == "MESH" and obj.data.vertices:
        pts = np.array([tuple(obj.matrix_world @ v.co) for v in obj.data.vertices])
        c = pts.mean(axis=0)
        if c[1] > 0.15 or c[2] < -0.68:
            return 1.0
    return 2.0


# ---- Scene loading & optional recipe mapping ----

def _load_scene(in_path: Path) -> tuple[dict | None, bytes]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if in_path.suffix.lower() == ".blend":
        bpy.ops.wm.open_mainfile(filepath=str(in_path))
        return None, b""
    elif in_path.suffix.lower() in (".glb", ".gltf"):
        raw_scene, raw_body = read_raw_glb(in_path)
        bpy.ops.import_scene.gltf(filepath=str(in_path))
        # Unpack i16-quantized positions: real metres = vertex * extras.size / 32767.0
        for obj in bpy.data.objects:
            if obj.type == "MESH":
                size = obj.get("size")
                if size is not None:
                    scale_k = float(size) / 32767.0
                    # Only unpack if vertices look quantized (> 10 units)
                    max_c = max((max(abs(v.co.x), abs(v.co.y), abs(v.co.z)) for v in obj.data.vertices), default=0.0)
                    if max_c > 10.0:
                        for v in obj.data.vertices:
                            v.co *= scale_k
                        obj.data.update()
        return raw_scene, raw_body
    else:
        raise ValueError(f"Unsupported input format: {in_path}")


def _get_or_create_mat(name: str):
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
    return m


def _apply_recipe_map(recipe_cfg: dict, in_path: Path):
    """Assign workshop recipe materials to objects/faces according to a JSON config.

    Supports:
      - default_by_material: {"cockpit_dark": "paint_crinkle:#181b1f,0.4", ...}
      - objects: {
          "panel": "paint_satin:#5b6166,0.35",
          "canopy_sill": {"canopy_frame": "paint_satin:#4a5056,0.45", "gear_metal": "metal_anodised:#363c43,0.55"},
          ...
        }
      - face_rules: [
          {"object": "seat", "recipe": "hazard:#d8a218,0.45", "gltf_box": [minx,miny,minz, maxx,maxy,maxz]},
          {"object": "pilot_body", "recipe": "placard:#dcd8cc,0.2", "gltf_box": [...]},
          {"object": "panel", "recipe": "paint_crinkle:#15181b,0.35", "orig_color_luma_below": 0.14},
          ...
        ]
      - lettering_overlays: [
          {"object": "warning_light_l", "image": "path/to/overlay.png", ...}
        ]
    """
    default_by_mat = recipe_cfg.get("default_by_material", {})
    obj_rules = recipe_cfg.get("objects", {})
    face_rules = recipe_cfg.get("face_rules", [])

    # Optional original texture sampling for color-based face classification
    orig_tex = None
    orig_tex_path = recipe_cfg.get("original_color_texture")
    if orig_tex_path:
        p = Path(orig_tex_path)
        if not p.is_absolute():
            p = (in_path.parent / p).resolve()
        if p.is_file():
            img = bpy.data.images.load(str(p), check_existing=True)
            w, h = img.size
            orig_tex = np.flipud(np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4))

    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        name = _strip_blender_suffix(obj.name)
        if _is_keep_uv_node(name, set()):
            continue

        # Record original material name per polygon before remapping
        orig_slots = [_strip_blender_suffix(m.name) if m else "" for m in obj.data.materials]
        rule = obj_rules.get(name)

        # Build new material mapping per original slot
        slot_to_recipe: dict[int, str] = {}
        for si, sname in enumerate(orig_slots):
            if sname in GLASS_OR_SCREEN_MATS:
                slot_to_recipe[si] = sname
                continue
            if isinstance(rule, str):
                slot_to_recipe[si] = rule
            elif isinstance(rule, dict):
                if sname in rule:
                    slot_to_recipe[si] = rule[sname]
                elif "*" in rule:
                    slot_to_recipe[si] = rule["*"]
                elif sname in default_by_mat:
                    slot_to_recipe[si] = default_by_mat[sname]
                else:
                    slot_to_recipe[si] = sname
            else:
                slot_to_recipe[si] = default_by_mat.get(sname, sname)

        # Assign per-slot materials
        for si, rname in slot_to_recipe.items():
            if rname:
                obj.data.materials[si] = _get_or_create_mat(rname)

        # Apply any per-face rules targeting this object
        matching_rules = [r for r in face_rules if r.get("object") == name]
        if not matching_rules:
            continue

        uv_layer = obj.data.uv_layers.active
        mesh = obj.data
        mat_world = obj.matrix_world

        def ensure_slot(recipe_name: str) -> int:
            for idx, m in enumerate(mesh.materials):
                if m and m.name == recipe_name:
                    return idx
            mesh.materials.append(_get_or_create_mat(recipe_name))
            return len(mesh.materials) - 1

        for poly in mesh.polygons:
            # Polygon centre in glTF world space: Blender (bx, by, bz) -> glTF (bx, bz, -by)
            c_b = mat_world @ poly.center
            gx, gy, gz = c_b.x, c_b.z, -c_b.y
            n_b = (mat_world.to_3x3() @ poly.normal).normalized()
            gnx, gny, gnz = n_b.x, n_b.z, -n_b.y

            # Sample original color if available
            luma = None
            rgb = None
            if orig_tex is not None and uv_layer is not None:
                uvs = [uv_layer.data[li].uv for li in poly.loop_indices]
                u = sum(uv.x for uv in uvs) / len(uvs)
                v = 1.0 - (sum(uv.y for uv in uvs) / len(uvs))
                h, w, _ = orig_tex.shape
                px = int(max(0, min(w - 1, u * w)))
                py = int(max(0, min(h - 1, v * h)))
                rgb = orig_tex[py, px, :3]
                luma = float(0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2])

            for r in matching_rules:
                if "gltf_box" in r:
                    x0, y0, z0, x1, y1, z1 = r["gltf_box"]
                    if not (x0 <= gx <= x1 and y0 <= gy <= y1 and z0 <= gz <= z1):
                        continue
                if "orig_slot" in r:
                    orig_s = orig_slots[poly.material_index] if poly.material_index < len(orig_slots) else ""
                    if orig_s != r["orig_slot"]:
                        continue
                if "min_normal_y" in r and gny < r["min_normal_y"]:
                    continue
                if "max_normal_z" in r and gnz > r["max_normal_z"]:
                    continue
                if "min_normal_z" in r and gnz < r["min_normal_z"]:
                    continue
                if "orig_luma_below" in r and (luma is None or luma >= r["orig_luma_below"]):
                    continue
                if "orig_luma_above" in r and (luma is None or luma <= r["orig_luma_above"]):
                    continue
                if "orig_yellow" in r and r["orig_yellow"]:
                    if rgb is None or not (rgb[0] > 0.30 and rgb[1] > 0.25 and rgb[2] < 0.16 and (rgb[0] - rgb[2]) > 0.20):
                        continue
                if "orig_red" in r and r["orig_red"]:
                    if rgb is None or not (rgb[0] > 0.20 and rgb[0] > rgb[1] * 1.8 and rgb[0] > rgb[2] * 1.8):
                        continue
                poly.material_index = ensure_slot(r["recipe"])


# ---- Fresh non-overlapping UVs with weighted texel density ----

def _mesh_3d_and_uv_area(obj, uv_name: str) -> tuple[float, float]:
    mesh = obj.data
    uv_layer = mesh.uv_layers.get(uv_name)
    if uv_layer is None:
        return 0.0, 0.0
    a3 = 0.0
    auv = 0.0
    mw = obj.matrix_world
    for poly in mesh.polygons:
        if len(poly.vertices) < 3:
            continue
        p0 = mw @ mesh.vertices[poly.vertices[0]].co
        uv0 = uv_layer.data[poly.loop_indices[0]].uv
        for i in range(1, len(poly.vertices) - 1):
            p1 = mw @ mesh.vertices[poly.vertices[i]].co
            p2 = mw @ mesh.vertices[poly.vertices[i + 1]].co
            a3 += 0.5 * (p1 - p0).cross(p2 - p0).length
            uv1 = uv_layer.data[poly.loop_indices[i]].uv
            uv2 = uv_layer.data[poly.loop_indices[i + 1]].uv
            auv += 0.5 * abs((uv1.x - uv0.x) * (uv2.y - uv0.y) - (uv2.x - uv0.x) * (uv1.y - uv0.y))
    return a3, auv


def _create_swatch_blocker_mesh(swatches: list[dict], ref_size: int = 2048, box_px: int = 24):
    """Create a temporary mesh holding pinned UV quads at reserved swatch pixel positions
    so Blender's UV island packer packs all cockpit islands cleanly around them."""
    mesh = bpy.data.meshes.new("_workshop_swatch_blocker")
    bm = bmesh.new()
    uv_lay = bm.loops.layers.uv.new("workshop_uv")
    pin_lay = bm.loops.layers.bool.new("uv_pin") if hasattr(bm.loops.layers, "bool") else None

    half = (box_px * 0.5) / float(ref_size)
    for i, sw in enumerate(swatches):
        u = float(sw["x"]) / float(ref_size)
        v = 1.0 - float(sw["y"]) / float(ref_size)
        u0, u1 = max(0.0, u - half), min(1.0, u + half)
        v0, v1 = max(0.0, v - half), min(1.0, v + half)
        z = -10.0 - i * 0.01
        vs = [
            bm.verts.new((u0, v0, z)),
            bm.verts.new((u1, v0, z)),
            bm.verts.new((u1, v1, z)),
            bm.verts.new((u0, v1, z)),
        ]
        f = bm.faces.new(vs)
        coords = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
        for loop, (lu, lv) in zip(f.loops, coords):
            loop[uv_lay].uv = (lu, lv)

    bm.to_mesh(mesh)
    bm.free()
    # Mark all UV loops as pinned using Blender's UV pin attribute
    uv_attr = mesh.uv_layers.get("workshop_uv")
    if uv_attr is not None:
        mesh.uv_layers.active = uv_attr
    obj = bpy.data.objects.new("_workshop_swatch_blocker", mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def _compute_swatch_safe_rect(swatches: list[dict], ref_size: int = 2048, pad_px: int = 16) -> tuple[float, float, float, float]:
    """Compute a clean unobstructed UV rectangle (u0, u1, v0_bl, v1_bl) that avoids all reserved
    swatch boxes without fragmenting Blender's island packer."""
    # Check if the standard eagle.rs swatch region (top strip y<120, left strip x<100, bottom-left x<520,y>1700)
    # contains every swatch cleanly:
    u0, u1, v0, v1 = 0.056, 0.996, 0.178, 0.934
    fits_std = True
    for sw in swatches:
        su = float(sw["x"]) / ref_size
        sv = 1.0 - float(sw["y"]) / ref_size
        hp = pad_px / float(ref_size)
        if (su + hp > u0 and su - hp < u1) and (sv + hp > v0 and sv - hp < v1):
            fits_std = False
            break
    if fits_std:
        return (u0, u1, v0, v1)
    # Generic fallback: reserve bottom strip if custom swatches sit elsewhere
    return (0.01, 0.99, 0.08, 0.99)


def build_uv_atlas(bake_objs: list, atlas_size: int, swatches: list[dict] | None = None,
                   margin_px: int = 4) -> dict[str, float]:
    """Generate fresh non-overlapping UVs across all baked objects with >=4x area density
    on foreground parts vs floor/rear parts. Returns mm-per-texel stats per object."""
    bpy.ops.object.select_all(action="DESELECT")

    # 1. Weld coincident vertices (preserving per-loop sharp normals) so contiguous surfaces form
    # clean UV islands instead of disconnected single-triangle fragments, then smart-project.
    for obj in bake_objs:
        mesh = obj.data
        uv = mesh.uv_layers.get("workshop_uv") or mesh.uv_layers.new(name="workshop_uv")
        mesh.uv_layers.active = uv
        uv.active_render = True

        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.remove_doubles(threshold=0.0002)
        bpy.ops.uv.smart_project(
            angle_limit=math.radians(66.0),
            island_margin=0.0,
            area_weight=0.0,
            correct_aspect=True,
            scale_to_bounds=False,
        )
        bpy.ops.object.mode_set(mode="OBJECT")

        # Re-fetch UV layer after exiting Edit Mode (Blender invalidates pre-EditMode references!)
        uv = mesh.uv_layers["workshop_uv"]
        a3, auv = _mesh_3d_and_uv_area(obj, "workshop_uv")
        if a3 > 1e-9 and auv > 1e-9:
            w_lin = _priority_weight(_strip_blender_suffix(obj.name), obj)
            scale = math.sqrt(a3 / auv) * w_lin
            for loop in uv.data:
                loop.uv.x *= scale
                loop.uv.y *= scale

        # Boost kneeboard card faces inside pilot_body so cockpit flight-card lettering stays razor crisp
        if _strip_blender_suffix(obj.name) == "pilot_body":
            for poly in mesh.polygons:
                m = mesh.materials[poly.material_index] if poly.material_index < len(mesh.materials) else None
                if m and m.name.startswith("placard"):
                    for li in poly.loop_indices:
                        uv.data[li].uv.x *= 3.0
                        uv.data[li].uv.y *= 3.0

    # 2. Pack all baked objects together into [0, 1]^2 preserving exact relative priority weights
    bpy.ops.object.select_all(action="DESELECT")
    for obj in bake_objs:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = bake_objs[0]

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    margin_frac = max(0.0015, float(margin_px) / float(atlas_size))
    bpy.ops.uv.pack_islands(
        udim_source="CLOSEST_UDIM",
        rotate=True,
        rotate_method="CARDINAL",
        scale=True,
        merge_overlap=False,
        margin_method="ADD",
        margin=margin_frac,
        shape_method="CONCAVE",
    )
    bpy.ops.object.mode_set(mode="OBJECT")

    # 3. If reserved swatches exist (e.g. eagle.rs), map the packed atlas cleanly into the swatch-free safe rect
    if swatches:
        u0, u1, v0, v1 = _compute_swatch_safe_rect(swatches, ref_size=2048, pad_px=14)
        su, sv = u1 - u0, v1 - v0
        for obj in bake_objs:
            uv = obj.data.uv_layers["workshop_uv"]
            for loop in uv.data:
                loop.uv.x = u0 + loop.uv.x * su
                loop.uv.y = v0 + loop.uv.y * sv

    # 4. Measure true mm-per-texel on every object
    mm_per_px: dict[str, float] = {}
    for obj in bake_objs:
        a3, auv = _mesh_3d_and_uv_area(obj, "workshop_uv")
        if a3 > 1e-9 and auv > 1e-9:
            texels = auv * (atlas_size * atlas_size)
            mm_per_px[_strip_blender_suffix(obj.name)] = math.sqrt(a3 / texels) * 1000.0
    return mm_per_px


# ---- Cycles PBR channel baking ----

def _prepare_bake_target_node(mat, img):
    tree = mat.node_tree
    nodes = tree.nodes
    old = nodes.get("_workshop_bake_target")
    if old is not None:
        nodes.remove(old)
    t = nodes.new("ShaderNodeTexImage")
    t.name = "_workshop_bake_target"
    t.image = img
    t.select = True
    nodes.active = t
    return t


def _find_bsdf_and_output(mat):
    tree = mat.node_tree
    out = next((n for n in tree.nodes if n.type == "OUTPUT_MATERIAL"), None)
    bsdf = next((n for n in tree.nodes if n.type == "BSDF_PRINCIPLED"), None)
    return tree, bsdf, out


def _link_emit_channel(mat, channel: str):
    """Temporarily wire a Principled BSDF input (or AO) straight to Material Output
    so Cycles EMIT bake extracts exact albedo/roughness/metal/AO for both dielectrics and metals."""
    tree, bsdf, out = _find_bsdf_and_output(mat)
    if bsdf is None or out is None:
        return
    nodes, links = tree.nodes, tree.links
    # Clean previous helper emit node
    for old_name in ("_ws_emit", "_ws_ao"):
        old = nodes.get(old_name)
        if old is not None:
            nodes.remove(old)

    emit = nodes.new("ShaderNodeEmission")
    emit.name = "_ws_emit"
    emit.inputs["Strength"].default_value = 1.0

    if channel == "AO":
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.name = "_ws_ao"
        ao.samples = 8
        ao.only_local = False
        ao.inputs["Distance"].default_value = 0.22
        links.new(ao.outputs["AO"], emit.inputs["Color"])
    else:
        sock = bsdf.inputs[channel]
        if sock.is_linked:
            links.new(sock.links[0].from_socket, emit.inputs["Color"])
        else:
            val = sock.default_value
            if isinstance(val, (int, float)):
                emit.inputs["Color"].default_value = (val, val, val, 1.0)
            else:
                emit.inputs["Color"].default_value = tuple(val)
    links.new(emit.outputs["Emission"], out.inputs["Surface"])


def _restore_bsdf_output(mat):
    tree, bsdf, out = _find_bsdf_and_output(mat)
    if bsdf is None or out is None:
        return
    for old_name in ("_ws_emit", "_ws_ao"):
        old = tree.nodes.get(old_name)
        if old is not None:
            tree.nodes.remove(old)
    tree.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])


def _linear_to_srgb_arr(lin: np.ndarray) -> np.ndarray:
    x = np.clip(lin, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * np.power(np.maximum(x, 1e-8), 1.0 / 2.4) - 0.055)


def _bake_pass(bake_objs: list, mats: list, width: int, height: int, bake_type: str,
               samples: int, margin_px: int, is_float: bool = True, colorspace: str = "Non-Color") -> np.ndarray:
    img = bpy.data.images.new(
        f"_ws_bake_{bake_type}_{width}",
        width=width, height=height, alpha=False, float_buffer=is_float,
    )
    img.colorspace_settings.name = colorspace
    for mat in mats:
        _prepare_bake_target_node(mat, img)

    scene = bpy.context.scene
    scene.cycles.samples = samples
    scene.cycles.max_bounces = 0
    scene.cycles.diffuse_bounces = 0
    scene.cycles.glossy_bounces = 0
    scene.cycles.use_denoising = False

    bpy.ops.object.select_all(action="DESELECT")
    for obj in bake_objs:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = bake_objs[0]

    kwargs = dict(
        type=bake_type,
        margin=margin_px,
        margin_type="EXTEND",
        use_clear=True,
        uv_layer="workshop_uv",
    )
    if bake_type == "NORMAL":
        kwargs.update(normal_space="TANGENT", normal_r="POS_X", normal_g="POS_Y", normal_b="POS_Z")

    bpy.ops.object.bake(**kwargs)
    arr = np.flipud(np.array(img.pixels[:], dtype=np.float32).reshape(height, width, 4)).copy()
    bpy.data.images.remove(img)
    return arr


def _bake_swatch_pixels(swatches: list[dict], cc0_dir: Path, size_px: int = 24) -> dict[str, tuple[np.ndarray, np.ndarray]]:
    """Bake real 24x24 material swatches from materials.py for reserved swatch slots (e.g. eagle.rs)."""
    results: dict[str, tuple[np.ndarray, np.ndarray]] = {}
    unique_recipes = sorted({sw["recipe"] for sw in swatches})
    if not unique_recipes:
        return results

    # Build a small 0.12 m flat quad in its own temporary collection to bake each recipe swatch
    mesh = bpy.data.meshes.new("_ws_swatch_quad")
    bm = bmesh.new()
    vs = [bm.verts.new((-0.06, -0.06, 0.0)), bm.verts.new((0.06, -0.06, 0.0)),
          bm.verts.new((0.06, 0.06, 0.0)), bm.verts.new((-0.06, 0.06, 0.0))]
    f = bm.faces.new(vs)
    uv_lay = bm.loops.layers.uv.new("workshop_uv")
    for loop, uv in zip(f.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]):
        loop[uv_lay].uv = uv
    bm.to_mesh(mesh)
    bm.free()
    mesh.uv_layers.active = mesh.uv_layers["workshop_uv"]

    qobj = bpy.data.objects.new("_ws_swatch_quad", mesh)
    qobj.location = (0.0, 0.0, -50.0)
    bpy.context.collection.objects.link(qobj)

    for rname in unique_recipes:
        mat = bpy.data.materials.new(f"_sw_{rname}")
        # Parse using original recipe name
        mat.name = rname
        matlib.build_material(mat, cc0_dir=cc0_dir)
        qobj.data.materials.clear()
        qobj.data.materials.append(mat)

        _link_emit_channel(mat, "Base Color")
        col = _bake_pass([qobj], [mat], size_px, size_px, "EMIT", samples=4, margin_px=2, is_float=True, colorspace="Linear Rec.709")
        _link_emit_channel(mat, "Roughness")
        rgh = _bake_pass([qobj], [mat], size_px, size_px, "EMIT", samples=4, margin_px=2, is_float=True, colorspace="Non-Color")
        _link_emit_channel(mat, "Metallic")
        met = _bake_pass([qobj], [mat], size_px, size_px, "EMIT", samples=4, margin_px=2, is_float=True, colorspace="Non-Color")
        _restore_bsdf_output(mat)
        nrm = _bake_pass([qobj], [mat], size_px, size_px, "NORMAL", samples=4, margin_px=2, is_float=False, colorspace="Non-Color")

        col_srgb = np.clip(np.round(_linear_to_srgb_arr(col[..., :3]) * 255.0), 0, 255).astype(np.uint8)
        rgh_u8 = np.clip(np.round(rgh[..., 0] * 255.0), 0, 255).astype(np.uint8)
        c_rgba = np.dstack([col_srgb, rgh_u8])

        nx = np.clip(np.round(nrm[..., 0] * 255.0), 0, 255).astype(np.uint8)
        ny = np.clip(np.round(nrm[..., 1] * 255.0), 0, 255).astype(np.uint8)
        ao = np.full((size_px, size_px), 236, dtype=np.uint8)
        m_u8 = np.clip(np.round(met[..., 0] * 255.0), 0, 255).astype(np.uint8)
        d_rgba = np.dstack([nx, ny, ao, m_u8])
        results[rname] = (c_rgba, d_rgba)

    bpy.data.objects.remove(qobj, do_unlink=True)
    return results


# ---- WebP packing (via pyenv Pillow if Blender's python lacks PIL) ----

def _save_webp_pair(color_rgba: np.ndarray, detail_rgba: np.ndarray, color_path: Path, detail_path: Path):
    """Save NAME_color.webp and NAME_detail.webp using pack.py conventions."""
    # Quantize roughness (color alpha) to multiples of 8 (same as core/assets/models/pack.py)
    col = color_rgba.copy()
    col[..., 3] = np.clip((col[..., 3].astype(np.int32) + 4) // 8 * 8, 0, 255).astype(np.uint8)

    # Lightly quantize detail AO (step 4), metal (step 8), and suppress 1-LSB flat-normal jitter
    # so lossless WebP stays compact without hurting highlights or gradients.
    det = detail_rgba.copy()
    for ch in (0, 1):
        d = det[..., ch].astype(np.int32) - 128
        det[..., ch] = np.where(np.abs(d) <= 1, 128, det[..., ch]).astype(np.uint8)
    det[..., 2] = np.clip((det[..., 2].astype(np.int32) + 2) // 4 * 4, 0, 255).astype(np.uint8)
    det[..., 3] = np.clip((det[..., 3].astype(np.int32) + 4) // 8 * 8, 0, 255).astype(np.uint8)

    try:
        from PIL import Image
        Image.fromarray(col, "RGBA").save(color_path, "WEBP", quality=92, method=6, alpha_quality=100, exact=True)
        Image.fromarray(det, "RGBA").save(detail_path, "WEBP", lossless=True, exact=True, method=6)
    except ImportError:
        pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
        tmp_c = color_path.with_suffix(".tmp.npy")
        tmp_d = detail_path.with_suffix(".tmp.npy")
        np.save(tmp_c, col)
        np.save(tmp_d, det)
        code = (
            "import sys, numpy as np; from PIL import Image\n"
            "c = np.load(sys.argv[1]); d = np.load(sys.argv[2])\n"
            "Image.fromarray(c, 'RGBA').save(sys.argv[3], 'WEBP', quality=92, method=6, alpha_quality=100, exact=True)\n"
            "Image.fromarray(d, 'RGBA').save(sys.argv[4], 'WEBP', lossless=True, exact=True, method=6)\n"
        )
        subprocess.run([str(pyenv_py), "-c", code, str(tmp_c), str(tmp_d), str(color_path), str(detail_path)], check=True)
        tmp_c.unlink(missing_ok=True)
        tmp_d.unlink(missing_ok=True)


def _downsample_and_sharpen_rgb(rgb_hi: np.ndarray, target_size: int) -> np.ndarray:
    """Downsample a 4096 RGB sRGB uint8 image to target_size with Lanczos + subtle unsharp mask
    so small cockpit lettering stays crisp after reduction."""
    if rgb_hi.shape[0] == target_size and rgb_hi.shape[1] == target_size:
        return rgb_hi
    try:
        from PIL import Image, ImageFilter
        im = Image.fromarray(rgb_hi, "RGB").resize((target_size, target_size), Image.Resampling.LANCZOS)
        im = im.filter(ImageFilter.UnsharpMask(radius=0.9, percent=75, threshold=3))
        return np.asarray(im, dtype=np.uint8)
    except ImportError:
        pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
        tmp_in = Path("/tmp/_ws_hi_rgb.npy")
        tmp_out = Path("/tmp/_ws_lo_rgb.npy")
        np.save(tmp_in, rgb_hi)
        code = (
            "import sys, numpy as np; from PIL import Image, ImageFilter\n"
            "arr = np.load(sys.argv[1]); sz = int(sys.argv[3])\n"
            "im = Image.fromarray(arr, 'RGB').resize((sz, sz), Image.Resampling.LANCZOS)\n"
            "im = im.filter(ImageFilter.UnsharpMask(radius=0.9, percent=75, threshold=3))\n"
            "np.save(sys.argv[2], np.asarray(im, dtype=np.uint8))\n"
        )
        subprocess.run([str(pyenv_py), "-c", code, str(tmp_in), str(tmp_out), str(target_size)], check=True)
        out = np.load(tmp_out)
        tmp_in.unlink(missing_ok=True)
        tmp_out.unlink(missing_ok=True)
        return out


# ---- Packed GLB writer matching guns-models/src/glb.rs exactly ----

def _export_glb_material_name(mat_name: str, orig_mat_name: str | None = None) -> str:
    """Keep game-special material names intact; map baked workshop recipes to 'plain'."""
    if orig_mat_name and _strip_blender_suffix(orig_mat_name) in GAME_SPECIAL_MATS:
        base = _strip_blender_suffix(orig_mat_name)
        if base in ("screen", "canopy_glass", "hud_glass", "light_red", "light_green", "light_white", "visor", "seat", "gear_handle"):
            return base
    base = _strip_blender_suffix(mat_name).split(":", 1)[0]
    if base in GAME_SPECIAL_MATS:
        return base
    return "plain"


def _blender_to_gltf_vec3(v) -> tuple[float, float, float]:
    # Inverse of glTF (x, y, z) -> Blender (x, -z, y)
    return (float(v[0]), float(v[2]), float(-v[1]))


def _extract_mesh_primitives(obj, uv_name: str, orig_prim_mat_names: list[str] | None = None) -> tuple[float, list[dict]]:
    """Extract triangulated primitives from a Blender mesh in glTF local axes,
    preserving polygon order (critical for eagle.rs panel split) and deduplicating corners."""
    deps = bpy.context.evaluated_depsgraph_get()
    eval_obj = obj.evaluated_get(deps)
    mesh = eval_obj.to_mesh()
    mesh.calc_loop_triangles()

    uv_layer = mesh.uv_layers.get(uv_name) or mesh.uv_layers.active
    n_mats = max(1, len(mesh.materials))

    # Group triangles by exported GLB material name while preserving original face order!
    # For single-material opaque meshes (or all 'plain' materials), merging all 'plain' faces
    # into one primitive in original polygon order keeps corner count minimal and preserves eagle.rs order.
    groups: dict[str, list] = {}
    group_order: list[str] = []

    for tri in mesh.loop_triangles:
        mi = tri.material_index
        mname = mesh.materials[mi].name if (mi < len(mesh.materials) and mesh.materials[mi]) else "plain"
        orig_m = orig_prim_mat_names[mi] if (orig_prim_mat_names and mi < len(orig_prim_mat_names)) else None
        exp_m = _export_glb_material_name(mname, orig_m)
        if exp_m not in groups:
            groups[exp_m] = []
            group_order.append(exp_m)
        groups[exp_m].append(tri)

    # First pass: determine max abs position across all vertices for i16 packing (extras.size)
    max_abs = 1e-6
    verts_co = [_blender_to_gltf_vec3(v.co) for v in mesh.vertices]
    for x, y, z in verts_co:
        m = max(abs(x), abs(y), abs(z))
        if m > max_abs:
            max_abs = m

    # Build packed primitives
    obj_clean = _strip_blender_suffix(obj.name)
    prims_out = []
    for exp_m in group_order:
        tris = groups[exp_m]
        # For 'panel', keep right-spanning Viper panel faces (gltf_x <= 0.20) before left-only
        # gear-console faces (all gltf_x > 0.20) so guns-models/src/eagle.rs never splits a triangle.
        if obj_clean == "panel":
            tris = sorted(
                tris,
                key=lambda t: 1 if all(verts_co[mesh.loops[li].vertex_index][0] > 0.20 for li in t.loops) else 0,
            )
        corner_map: dict[tuple, int] = {}
        pos_list = []
        nrm_list = []
        uv_list = []
        idx_list = []

        for tri in tris:
            # Blender loop_triangles gives 3 loop indices in CCW order.
            # Since Blender->glTF is a proper rotation (+90 deg around X, det = +1), winding stays identical!
            for li in tri.loops:
                loop = mesh.loops[li]
                vi = loop.vertex_index
                px, py, pz = verts_co[vi]
                nx, ny, nz = _blender_to_gltf_vec3(loop.normal)
                nl = math.sqrt(nx * nx + ny * ny + nz * nz)
                if nl > 1e-8:
                    nx, ny, nz = nx / nl, ny / nl, nz / nl
                else:
                    nx, ny, nz = 0.0, 1.0, 0.0
                if uv_layer is not None:
                    u = float(uv_layer.data[li].uv.x)
                    v = 1.0 - float(uv_layer.data[li].uv.y)
                else:
                    u, v = 0.0, 0.0

                # Quantize keys to match stored precision so identical corners share one index
                qp = (int(round(px / max_abs * 32767.0)), int(round(py / max_abs * 32767.0)), int(round(pz / max_abs * 32767.0)))
                qn = (int(round(nx * 32767.0)), int(round(ny * 32767.0)), int(round(nz * 32767.0)))
                qu = (round(u, 5), round(v, 5))
                key = (vi, qn, qu)
                cid = corner_map.get(key)
                if cid is None:
                    cid = len(pos_list)
                    corner_map[key] = cid
                    pos_list.append(qp)
                    nrm_list.append(qn)
                    uv_list.append((u, v))
                idx_list.append(cid)

        pos_arr = np.clip(np.array(pos_list, dtype=np.int32), -32767, 32767).astype("<i2")
        nrm_arr = np.clip(np.array(nrm_list, dtype=np.int32), -32767, 32767).astype("<i2")
        uv_arr = np.array(uv_list, dtype="<f4")
        if len(pos_list) < 65535:
            idx_arr = np.array(idx_list, dtype="<u2")
            idx_ctype = 5123
        else:
            idx_arr = np.array(idx_list, dtype="<u4")
            idx_ctype = 5125

        prims_out.append({
            "material": exp_m,
            "pos": pos_arr,
            "nrm": nrm_arr,
            "uv": uv_arr,
            "idx": idx_arr,
            "idx_ctype": idx_ctype,
        })

    eval_obj.to_mesh_clear()
    return max_abs, prims_out


def write_packed_glb(out_path: Path, raw_scene: dict | None, raw_body: bytes,
                     baked_uv_names: set[str], keep_uv_names: set[str]):
    """Write a compact packed GLB preserving exact node hierarchy, transforms, pivots,
    extras, and screen/glass UVs."""
    bin_buf = bytearray()
    buffer_views: list[dict] = []
    accessors: list[dict] = []
    materials_out: list[dict] = []
    mat_idx_map: dict[str, int] = {}
    meshes_out: list[dict] = []
    nodes_out: list[dict] = []

    def get_mat_idx(name: str) -> int:
        if name not in mat_idx_map:
            mat_idx_map[name] = len(materials_out)
            materials_out.append({"name": name})
        return mat_idx_map[name]

    def add_accessor(raw_bytes: bytes, count: int, ctype: int, shape: str, target: int | None = None,
                     minmax: tuple[list, list] | None = None) -> int:
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv_idx = len(buffer_views)
        bv = {"buffer": 0, "byteOffset": len(bin_buf), "byteLength": len(raw_bytes)}
        if target is not None:
            bv["target"] = target
        buffer_views.append(bv)
        bin_buf.extend(raw_bytes)
        acc = {"bufferView": bv_idx, "componentType": ctype, "count": count, "type": shape}
        if minmax is not None:
            acc["min"] = minmax[0]
            acc["max"] = minmax[1]
        acc_idx = len(accessors)
        accessors.append(acc)
        return acc_idx

    # Map Blender objects by clean name
    bl_by_name = {_strip_blender_suffix(o.name): o for o in bpy.data.objects if not o.name.startswith("_ws_")}

    if raw_scene is not None:
        # Preserve exact GLB node order, hierarchy, transforms, pivots, and extras!
        orig_mats = [m.get("name", "plain") for m in raw_scene.get("materials", [])]
        for node in raw_scene.get("nodes", []):
            nname = node.get("name", "")
            new_node = {"name": nname}
            for k in ("children", "translation", "rotation", "scale"):
                if k in node:
                    new_node[k] = node[k]
            extras = dict(node.get("extras", {}))

            orig_mi = node.get("mesh")
            if orig_mi is not None:
                obj = bl_by_name.get(nname)
                if nname in keep_uv_names or obj is None:
                    # Copy original mesh primitives verbatim (keeps screen/hud_glass exact!)
                    orig_mesh = raw_scene["meshes"][orig_mi]
                    out_prims = []
                    for pr in orig_mesh["primitives"]:
                        pos = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["POSITION"])
                        nrm = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["NORMAL"])
                        pos_i16 = np.clip(np.round(pos * 32767.0), -32767, 32767).astype("<i2")
                        nrm_i16 = np.clip(np.round(nrm * 32767.0), -32767, 32767).astype("<i2")
                        attrs = {
                            "POSITION": add_accessor(pos_i16.tobytes(), len(pos_i16), 5122, "VEC3", 34962,
                                                     (pos_i16.min(0).tolist(), pos_i16.max(0).tolist())),
                            "NORMAL": add_accessor(nrm_i16.tobytes(), len(nrm_i16), 5122, "VEC3", 34962),
                        }
                        if "TEXCOORD_0" in pr["attributes"]:
                            uv = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["TEXCOORD_0"]).astype("<f4")
                            attrs["TEXCOORD_0"] = add_accessor(uv.tobytes(), len(uv), 5126, "VEC2", 34962)
                        out_pr = {"attributes": attrs}
                        if "indices" in pr:
                            idx_f = read_glb_accessor(raw_scene, raw_body, pr["indices"]).reshape(-1)
                            if len(pos_i16) < 65535:
                                idx_a = idx_f.astype("<u2")
                                out_pr["indices"] = add_accessor(idx_a.tobytes(), len(idx_a), 5123, "SCALAR", 34963)
                            else:
                                idx_a = idx_f.astype("<u4")
                                out_pr["indices"] = add_accessor(idx_a.tobytes(), len(idx_a), 5125, "SCALAR", 34963)
                        if "material" in pr:
                            out_pr["material"] = get_mat_idx(orig_mats[pr["material"]])
                        out_prims.append(out_pr)
                    new_node["mesh"] = len(meshes_out)
                    meshes_out.append({"name": nname, "primitives": out_prims})
                else:
                    # Export updated UVs from Blender mesh while preserving original extras.size bounds
                    orig_prim_mats = [
                        orig_mats[pr["material"]] if "material" in pr else "plain"
                        for pr in raw_scene["meshes"][orig_mi]["primitives"]
                    ]
                    size_m, prims = _extract_mesh_primitives(obj, "workshop_uv", orig_prim_mats)
                    extras["size"] = float(size_m)
                    out_prims = []
                    for pr in prims:
                        attrs = {
                            "POSITION": add_accessor(pr["pos"].tobytes(), len(pr["pos"]), 5122, "VEC3", 34962,
                                                     (pr["pos"].min(0).tolist(), pr["pos"].max(0).tolist())),
                            "NORMAL": add_accessor(pr["nrm"].tobytes(), len(pr["nrm"]), 5122, "VEC3", 34962),
                            "TEXCOORD_0": add_accessor(pr["uv"].tobytes(), len(pr["uv"]), 5126, "VEC2", 34962),
                        }
                        out_pr = {
                            "attributes": attrs,
                            "indices": add_accessor(pr["idx"].tobytes(), len(pr["idx"]), pr["idx_ctype"], "SCALAR", 34963),
                            "material": get_mat_idx(pr["material"]),
                        }
                        out_prims.append(out_pr)
                    new_node["mesh"] = len(meshes_out)
                    meshes_out.append({"name": nname, "primitives": out_prims})

            if extras:
                new_node["extras"] = extras
            nodes_out.append(new_node)
        root_nodes = raw_scene.get("scenes", [{"nodes": list(range(len(nodes_out)))}])[0]["nodes"]
    else:
        # Pure .blend export: export every MESH and EMPTY object with its hierarchy, pivot, and custom properties
        objs = [o for o in bpy.data.objects if o.type in ("MESH", "EMPTY") and not o.name.startswith("_ws_")]
        obj_to_idx = {o: i for i, o in enumerate(objs)}
        root_nodes = []
        for i, obj in enumerate(objs):
            nname = _strip_blender_suffix(obj.name)
            new_node: dict = {"name": nname}
            if obj.parent is None or obj.parent not in obj_to_idx:
                root_nodes.append(i)
            children = [obj_to_idx[c] for c in obj.children if c in obj_to_idx]
            if children:
                new_node["children"] = children
            # Local TRS converted Blender -> glTF
            loc, rot, sca = obj.matrix_local.decompose()
            gl_t = _blender_to_gltf_vec3(loc)
            if any(abs(x) > 1e-6 for x in gl_t):
                new_node["translation"] = list(gl_t)
            # Quaternion Blender (w,x,y,z) -> glTF [x, z, -y, w]
            gl_r = [float(rot.x), float(rot.z), float(-rot.y), float(rot.w)]
            if abs(gl_r[0]) > 1e-6 or abs(gl_r[1]) > 1e-6 or abs(gl_r[2]) > 1e-6 or abs(gl_r[3] - 1.0) > 1e-6:
                new_node["rotation"] = gl_r
            gl_s = [float(sca.x), float(sca.z), float(sca.y)]
            if any(abs(x - 1.0) > 1e-6 for x in gl_s):
                new_node["scale"] = gl_s

            extras = {}
            for k in obj.keys():
                if k in ("_RNA_UI", "cycles", "size"):
                    continue
                val = obj[k]
                if hasattr(val, "to_list"):
                    val = val.to_list()
                if isinstance(val, (int, float, str, bool, list, dict)):
                    extras[k] = val

            if obj.type == "MESH":
                uv_name = "workshop_uv" if nname in baked_uv_names else (obj.data.uv_layers.active.name if obj.data.uv_layers.active else "workshop_uv")
                size_m, prims = _extract_mesh_primitives(obj, uv_name)
                extras["size"] = float(size_m)
                out_prims = []
                for pr in prims:
                    attrs = {
                        "POSITION": add_accessor(pr["pos"].tobytes(), len(pr["pos"]), 5122, "VEC3", 34962,
                                                 (pr["pos"].min(0).tolist(), pr["pos"].max(0).tolist())),
                        "NORMAL": add_accessor(pr["nrm"].tobytes(), len(pr["nrm"]), 5122, "VEC3", 34962),
                        "TEXCOORD_0": add_accessor(pr["uv"].tobytes(), len(pr["uv"]), 5126, "VEC2", 34962),
                    }
                    out_prims.append({
                        "attributes": attrs,
                        "indices": add_accessor(pr["idx"].tobytes(), len(pr["idx"]), pr["idx_ctype"], "SCALAR", 34963),
                        "material": get_mat_idx(pr["material"]),
                    })
                new_node["mesh"] = len(meshes_out)
                meshes_out.append({"name": nname, "primitives": out_prims})

            if extras:
                new_node["extras"] = extras
            nodes_out.append(new_node)

    while len(bin_buf) % 4:
        bin_buf.append(0)

    gltf = {
        "asset": {"version": "2.0", "generator": "guns-only workshop/finish.py"},
        "scene": 0,
        "scenes": [{"nodes": root_nodes}],
        "nodes": nodes_out,
        "meshes": meshes_out,
        "materials": materials_out,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{"byteLength": len(bin_buf)}],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4:
        json_bytes += b" "

    total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_buf)
    header = struct.pack("<4sII", b"glTF", 2, total_len)
    jchunk = struct.pack("<I4s", len(json_bytes), b"JSON") + json_bytes
    bchunk = struct.pack("<I4s", len(bin_buf), b"BIN\0") + bytes(bin_buf)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(header + jchunk + bchunk)


# ---- Optional crisp lettering / placard overlay injection ----

def _inject_lettering_overlays(recipe_cfg: dict, base_dir: Path):
    """If the recipe config lists crisp 2D lettering/placard overlays (rendered with Pillow
    from Overpass.ttf onto original UV coordinates or planar boxes), mix them into the target
    material's Base Color and Roughness BEFORE baking so they bake cleanly at 4096."""
    overlays = recipe_cfg.get("lettering_overlays", [])
    if not overlays:
        return
    for ov in overlays:
        obj = bpy.data.objects.get(ov["object"])
        if obj is None or obj.type != "MESH":
            continue
        img_path = Path(ov["image"])
        if not img_path.is_absolute():
            img_path = (base_dir / img_path).resolve()
        if not img_path.is_file():
            continue
        # Ensure original UV layer exists (import_scene.gltf creates "UVMap" or "TEXCOORD_0")
        orig_uv = next((l.name for l in obj.data.uv_layers if l.name != "workshop_uv"), None)
        if orig_uv is None and ov.get("mapping", "orig_uv") == "orig_uv":
            continue

        img = bpy.data.images.load(str(img_path), check_existing=True)
        img.colorspace_settings.name = "sRGB"
        img.alpha_mode = "STRAIGHT"

        # Clone material(s) on this object so overlay affects only this object
        for si, mat in enumerate(list(obj.data.materials)):
            if mat is None or _is_glass_or_screen_mat(mat.name):
                continue
            mat_copy = mat.copy()
            mat_copy.name = f"{mat.name}_ov_{ov['object']}"
            obj.data.materials[si] = mat_copy
            tree, bsdf, _ = _find_bsdf_and_output(mat_copy)
            if bsdf is None:
                continue
            nodes, links = tree.nodes, tree.links

            tex = nodes.new("ShaderNodeTexImage")
            tex.image = img
            tex.extension = "CLIP"
            if ov.get("mapping", "orig_uv") == "planar_box":
                # Planar projection in glTF world coords (x0..x1, y0..y1 or z0..z1)
                tc = nodes.new("ShaderNodeTexCoord")
                sep = nodes.new("ShaderNodeSeparateXYZ")
                # Blender object space == glTF (x, -z, y) for identity-transform nodes
                links.new(tc.outputs["Object"], sep.inputs["Vector"])
                u_axis, u0, u1 = ov["u_axis"], ov["u_range"][0], ov["u_range"][1]
                v_axis, v0, v1 = ov["v_axis"], ov["v_range"][0], ov["v_range"][1]
                ax_map = {"X": sep.outputs["X"], "Y": sep.outputs["Y"], "Z": sep.outputs["Z"]}
                mr_u = matlib._map_range(nodes, u0, u1, 0.0, 1.0, clamp=False)
                mr_v = matlib._map_range(nodes, v0, v1, 0.0, 1.0, clamp=False)
                links.new(ax_map[u_axis], mr_u.inputs["Value"])
                links.new(ax_map[v_axis], mr_v.inputs["Value"])
                comb = nodes.new("ShaderNodeCombineXYZ")
                links.new(mr_u.outputs["Result"], comb.inputs["X"])
                links.new(mr_v.outputs["Result"], comb.inputs["Y"])
                links.new(comb.outputs["Vector"], tex.inputs["Vector"])
            else:
                uv_node = nodes.new("ShaderNodeUVMap")
                uv_node.uv_map = orig_uv
                links.new(uv_node.outputs["UV"], tex.inputs["Vector"])

            # Mix overlay color onto BSDF Base Color by overlay alpha (optionally gated by face normal)
            alpha_sock = tex.outputs["Alpha"]
            if "min_bl_normal" in ov:
                geom = nodes.new("ShaderNodeNewGeometry")
                dot_g = nodes.new("ShaderNodeVectorMath")
                dot_g.operation = "DOT_PRODUCT"
                links.new(geom.outputs["True Normal"], dot_g.inputs[0])
                dot_g.inputs[1].default_value = tuple(ov["min_bl_normal"])
                gate = matlib._map_range(nodes, 0.55, 0.75, 0.0, 1.0, clamp=True)
                links.new(dot_g.outputs["Value"], gate.inputs["Value"])
                mul_a = matlib._math(nodes, "MULTIPLY", clamp=True)
                links.new(alpha_sock, mul_a.inputs[0])
                links.new(gate.outputs["Result"], mul_a.inputs[1])
                alpha_sock = mul_a.outputs[0]

            mix_c = matlib._mix_rgba(nodes, links, "MIX")
            links.new(alpha_sock, matlib._sock(mix_c, "Factor", "FLOAT"))
            bc = bsdf.inputs["Base Color"]
            if bc.is_linked:
                links.new(bc.links[0].from_socket, matlib._sock(mix_c, "A", "RGBA"))
            else:
                matlib._sock(mix_c, "A", "RGBA").default_value = tuple(bc.default_value)
            links.new(tex.outputs["Color"], matlib._sock(mix_c, "B", "RGBA"))
            links.new(matlib._out_sock(mix_c, "Result", "RGBA"), bc)

            # Set matte lettering roughness where overlay alpha > 0
            mix_r = matlib._mix_float(nodes, links)
            links.new(alpha_sock, matlib._sock(mix_r, "Factor", "FLOAT"))
            rg = bsdf.inputs["Roughness"]
            if rg.is_linked:
                links.new(rg.links[0].from_socket, matlib._sock(mix_r, "A", "FLOAT"))
            else:
                matlib._sock(mix_r, "A", "FLOAT").default_value = float(rg.default_value)
            matlib._sock(mix_r, "B", "FLOAT").default_value = float(ov.get("roughness", 0.58))
            links.new(matlib._out_sock(mix_r, "Result", "FLOAT"), rg)


# ---- Main finish pipeline ----

def _build_fighter_preset(in_path: Path) -> tuple[dict, list[dict]]:
    """Built-in workshop recipe map, crisp 4096 lettering overlays, and eagle.rs swatch table
    for the main jet cockpit (core/assets/models/cockpit.glb)."""
    ov_dir = Path("/tmp/_ws_fighter_overlays")
    ov_dir.mkdir(parents=True, exist_ok=True)
    font_path = THIS_DIR.parent / "lettering/Overpass.ttf"
    pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"

    # Generate crisp high-res aviation lettering PNGs via Pillow + Overpass.ttf
    gen_code = r"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out_dir, font_p = Path(sys.argv[1]), Path(sys.argv[2])
def fnt(sz, wt="SemiBold"):
    f = ImageFont.truetype(str(font_p), sz)
    try: f.set_variation_by_name(wt)
    except Exception: pass
    return f

# 1. Kneeboard flight card (1024 x 1400): clean paper card with crisp Alaska flight data
kb = Image.new("RGBA", (1024, 1400), (222, 217, 202, 255))
d = ImageDraw.Draw(kb)
# Dark clipboard border margin
d.rectangle([0, 0, 1023, 1399], outline=(38, 41, 46, 255), width=42)
d.rectangle([42, 42, 981, 1357], outline=(58, 62, 66, 255), width=4)
# Header band
d.rectangle([58, 58, 965, 168], fill=(32, 36, 42, 255))
d.text((512, 113), "ALASKA FLIGHT CARD", fill=(238, 234, 222, 255), font=fnt(48, "Bold"), anchor="mm")
# Radio & nav table
y = 210
rows = [
    ("BASE TWR", "118.30"),
    ("APPROACH", "124.70"),
    ("TAC COMMON", "262.40"),
    ("GUARD", "243.00"),
    ("CRUISE IAS", "300 KT"),
    ("PATTERN ALT", "3500 FT"),
    ("BINGO FUEL", "2400 LB"),
]
for label, val in rows:
    d.line([(68, y + 66), (956, y + 66)], fill=(155, 150, 138, 255), width=3)
    d.text((88, y + 30), label, fill=(32, 35, 40, 255), font=fnt(36, "Bold"), anchor="lm")
    d.text((936, y + 30), val, fill=(24, 28, 34, 255), font=fnt(38, "SemiBold"), anchor="rm")
    y += 88
# Checklist section
y += 30
d.rectangle([68, y, 956, y + 62], fill=(64, 70, 76, 255))
d.text((512, y + 31), "PRE-ENGAGEMENT CHECKS", fill=(238, 234, 222, 255), font=fnt(34, "Bold"), anchor="mm")
y += 96
checks = [
    "1. MASTER ARM ........ SAFE / SIM",
    "2. HUD BRIGHTNESS .... DAY AUTO",
    "3. OXYGEN / ECS ...... NORMAL",
    "4. SEAT PIN .......... STOWED",
    "5. CANOPY SEAL ....... LOCKED",
]
for line in checks:
    d.text((88, y), line, fill=(34, 38, 42, 255), font=fnt(32, "Medium"), anchor="lm")
    y += 66
kb.save(out_dir / "kneeboard.png")

# 2. Right HUD warning indexer: RDY / AR / DISC (512 x 1024)
wr = Image.new("RGBA", (512, 1024), (0, 0, 0, 0))
dr = ImageDraw.Draw(wr)
for idx, txt in enumerate(["RDY", "AR", "DISC"]):
    cy = 185 + idx * 320
    dr.rounded_rectangle([64, cy - 110, 448, cy + 110], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
    col = (195, 238, 200, 255) if txt == "RDY" else (232, 226, 210, 255)
    dr.text((256, cy), txt, fill=col, font=fnt(104, "Bold"), anchor="mm")
wr.save(out_dir / "warn_r.png")

# 3. Left HUD AoA indexer: fast / on-speed / slow (512 x 1024)
wl = Image.new("RGBA", (512, 1024), (0, 0, 0, 0))
dl = ImageDraw.Draw(wl)
# Top: slow (amber down-chevron)
dl.rounded_rectangle([64, 75, 448, 295], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.polygon([(148, 130), (364, 130), (256, 248)], outline=(235, 175, 45, 255), width=18)
# Mid: on-speed (green circle)
dl.rounded_rectangle([64, 395, 448, 615], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.ellipse([182, 431, 330, 579], outline=(85, 220, 120, 255), width=22)
# Bot: fast (red up-chevron)
dl.rounded_rectangle([64, 715, 448, 935], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.polygon([(256, 764), (364, 882), (148, 882)], outline=(228, 72, 48, 255), width=18)
wl.save(out_dir / "warn_l.png")
"""
    subprocess.run([str(pyenv_py), "-c", gen_code, str(ov_dir), str(font_path)], check=True)

    recipe_cfg = {
        "original_color_texture": str(in_path.parent / f"{in_path.stem}_color.webp"),
        "default_by_material": {
            "cockpit_dark": "paint_satin:#5b6166,0.40",
            "canopy_frame": "paint_satin:#4c5258,0.45",
            "gear_metal": "metal_anodised:#3c424a,0.50",
            "seat": "cloth_suit:#4b5542,0.35",
        },
        "objects": {
            "panel": "paint_satin:#5b6166,0.38",
            "pedestal": "paint_satin:#545a60,0.40",
            "consoles": {
                "cockpit_dark": "paint_satin:#585e64,0.42",
                "gear_metal": "metal_anodised:#3e444c,0.52",
            },
            "coaming": "vinyl_coaming:#1b1d20,0.35",
            "hud_frame": "metal_anodised:#2f343a,0.45",
            "icp": "paint_crinkle:#171a1d,0.36",
            "canopy_bow": "paint_satin:#4c5258,0.46",
            "canopy_sill": {
                "canopy_frame": "paint_satin:#4e545a,0.48",
                "cockpit_dark": "rubber:#191b1e,0.42",
                "gear_metal": "metal_anodised:#3a4048,0.56",
            },
            "stick": "rubber_grip:#1b1d20,0.46",
            "throttle": {
                "cockpit_dark": "rubber_grip:#1b1d20,0.46",
                "gear_metal": "metal_anodised:#383e46,0.52",
            },
            "hand_stick": "skin_glove:#555e49,0.42",
            "hand_throttle": "skin_glove:#555e49,0.42",
            "forearm_stick": "cloth_suit:#4b5542,0.36",
            "forearm_throttle": "cloth_suit:#4b5542,0.36",
            "pilot_body": {
                "seat": "cloth_suit:#4b5542,0.38",
                "gear_metal": "metal_bare:#b6bcc2,0.42",
                "cockpit_dark": "placard:#ded9cb,0.22",
            },
            "seat": {
                "cockpit_dark": "paint_satin:#4a5056,0.48",
                "gear_metal": "metal_anodised:#3c424a,0.55",
                "seat": "cloth_seat:#3d463b,0.45",
            },
            "tub": {
                "cockpit_dark": "paint_satin:#4e545a,0.50",
                "gear_metal": "metal_cast:#6e747a,0.48",
            },
            "aft_deck": "paint_satin:#4a5056,0.46",
            "warning_light_l": "paint_crinkle:#16191c,0.36",
            "warning_light_r": "paint_crinkle:#16191c,0.36",
            "undercarriage_handle": "metal_anodised:#353b42,0.45",
        },
        "face_rules": [
            # Instrument boxes & recessed switch housings on panel/consoles in black crinkle
            {"object": "panel", "orig_luma_below": 0.16, "recipe": "paint_crinkle:#16181b,0.38"},
            {"object": "consoles", "orig_slot": "cockpit_dark", "orig_luma_below": 0.17, "recipe": "paint_crinkle:#171a1d,0.40"},
            {"object": "consoles", "orig_red": True, "recipe": "paint_gloss:#a82218,0.28"},
            # Coaming red switch guard & white top index strip
            {"object": "coaming", "orig_red": True, "recipe": "lamp:#b22016,0.25"},
            # ICP crisp ivory buttons
            {"object": "icp", "orig_luma_above": 0.42, "recipe": "lettering:#e0dcd0,0.22"},
            # Stick & throttle red trim/weapon buttons
            {"object": "stick", "orig_red": True, "recipe": "lamp:#b82018,0.22"},
            {"object": "throttle", "orig_red": True, "recipe": "lamp:#b82018,0.22"},
            # Undercarriage handle translucent ivory wheel knob (must have paint.r > 0.65 for jet.wgsl transit glow)
            {"object": "undercarriage_handle", "orig_luma_above": 0.40, "recipe": "plastic_hard:#eae6d8,0.18"},
            # Seat yellow-and-black striped ejection handles
            {"object": "seat", "orig_yellow": True, "recipe": "hazard:#d8a218,0.45"},
            # Seat harness webbing straps on upper seat back
            {"object": "seat", "orig_slot": "cockpit_dark", "gltf_box": [-0.20, -0.35, -0.45, 0.20, 0.05, -0.15], "recipe": "webbing:#877a60,0.42"},
            # Tub side yellow caution strips
            {"object": "tub", "orig_yellow": True, "recipe": "hazard:#d8a218,0.48"},
        ],
        "lettering_overlays": [
            {
                "object": "pilot_body",
                "image": str(ov_dir / "kneeboard.png"),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [0.222, 0.088],
                "v_axis": "Y", "v_range": [-0.185, -0.365],
                "min_bl_normal": [0.0, 0.0, 1.0],
                "roughness": 0.72,
            },
            {
                "object": "warning_light_r",
                "image": str(ov_dir / "warn_r.png"),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [-0.210, -0.240],
                "v_axis": "Z", "v_range": [-0.176, -0.082],
                "min_bl_normal": [0.0, 1.0, 0.0],
                "roughness": 0.32,
            },
            {
                "object": "warning_light_l",
                "image": str(ov_dir / "warn_l.png"),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [0.240, 0.210],
                "v_axis": "Z", "v_range": [-0.176, -0.082],
                "min_bl_normal": [0.0, 1.0, 0.0],
                "roughness": 0.32,
            },
        ],
    }

    # Exact 12 swatch coordinates sampled by core/crates/guns-models/src/eagle.rs (in 2048 px)
    eagle_swatches = [
        {"name": "BLACK",      "x": 44,   "y": 1592, "recipe": "paint_crinkle:#171a1e,0.35"},
        {"name": "RUBBER",     "x": 44,   "y": 1656, "recipe": "rubber:#1a1c1f,0.38"},
        {"name": "SLATE",      "x": 44,   "y": 1784, "recipe": "paint_satin:#5b6166,0.36"},
        {"name": "GREY",       "x": 328,  "y": 1784, "recipe": "paint_satin:#6d7379,0.40"},
        {"name": "METAL",      "x": 1544, "y": 104,  "recipe": "metal_bare:#bcc2c8,0.38"},
        {"name": "GUNMETAL",   "x": 1320, "y": 104,  "recipe": "metal_anodised:#3c424a,0.48"},
        {"name": "IVORY",      "x": 82,   "y": 1566, "recipe": "lettering:#e2ddd0,0.20"},
        {"name": "OPTICS",     "x": 501,  "y": 1720, "recipe": "glass_screen:#123238,0.20"},
        {"name": "LENS_RED",   "x": 406,  "y": 1778, "recipe": "lamp:#9e1a12,0.20"},
        {"name": "LENS_AMBER", "x": 310,  "y": 1817, "recipe": "lamp:#c87a16,0.20"},
        {"name": "LENS_GREEN", "x": 84,   "y": 1085, "recipe": "lamp:#1c8c3e,0.20"},
        {"name": "CLOTH",      "x": 1008, "y": 86,   "recipe": "cloth_suit:#4b5542,0.36"},
    ]
    return recipe_cfg, eagle_swatches


def finish_model(
    in_path: Path,
    out_path: Path,
    size: int = 2048,
    lettering_size: int = 4096,
    samples: int = 12,
    threads: int = 12,
    recipes_path: Path | None = None,
    swatches_path: Path | None = None,
    preset: str | None = None,
    keep_uvs: set[str] | None = None,
    cc0_dir: Path | None = None,
    margin_px: int = 16,
    save_blend: Path | None = None,
):
    t0 = time.time()
    cc0 = cc0_dir or matlib.CC0_DEFAULT
    keep_set = set(keep_uvs or ())

    raw_scene, raw_body = _load_scene(in_path)

    recipe_cfg = None
    swatches = None
    if preset == "fighter":
        recipe_cfg, swatches = _build_fighter_preset(in_path)
    if recipes_path is not None and recipes_path.is_file():
        recipe_cfg = json.loads(recipes_path.read_text())
    if swatches_path is not None and swatches_path.is_file():
        swatches = json.loads(swatches_path.read_text())

    if recipe_cfg is not None:
        _apply_recipe_map(recipe_cfg, in_path)

    # Apply workshop material recipes to every matching material in the scene
    applied = matlib.apply_scene_recipes(cc0_dir=cc0)
    print(f"[finish] applied {len(applied)} workshop recipes in {time.time() - t0:.1f}s")

    # Apply optional crisp 2D lettering overlays
    if recipe_cfg is not None:
        base_dir = recipes_path.parent if recipes_path is not None else in_path.parent
        _inject_lettering_overlays(recipe_cfg, base_dir)

    # Partition mesh objects into baked opaque vs keep-UV (screen / glass / explicit)
    bake_objs = []
    keep_objs = []
    baked_names: set[str] = set()
    kept_names: set[str] = set()

    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        cname = _strip_blender_suffix(obj.name)
        mats = [m.name for m in obj.data.materials if m is not None]
        is_keep = _is_keep_uv_node(cname, keep_set) or (bool(mats) and all(_is_glass_or_screen_mat(m) for m in mats))
        if is_keep:
            keep_objs.append(obj)
            kept_names.add(cname)
        else:
            bake_objs.append(obj)
            baked_names.add(cname)

    if not bake_objs:
        raise RuntimeError("No opaque mesh objects found to bake!")

    # Hide transparent glass objects from Cycles rays during AO/Bevel baking so sky enters freely
    hidden_glass = []
    for obj in keep_objs:
        cname = _strip_blender_suffix(obj.name)
        if "glass" in cname or any("glass" in (m.name if m else "") for m in obj.data.materials):
            obj.hide_render = True
            hidden_glass.append(obj)

    # Build fresh non-overlapping UVs with >=4x foreground density
    t_uv = time.time()
    uv_margin_px = max(4, int(round(4 * (size / 2048.0))))
    mm_per_px = build_uv_atlas(bake_objs, size, swatches=swatches, margin_px=uv_margin_px)
    panel_mm = mm_per_px.get("panel") or mm_per_px.get("coaming") or next(iter(mm_per_px.values()))
    floor_mm = mm_per_px.get("tub") or mm_per_px.get("aft_deck") or mm_per_px.get("seat") or max(mm_per_px.values())
    print(f"[finish] UV atlas packed in {time.time() - t_uv:.1f}s: "
          f"panel={panel_mm:.2f} mm/texel, background={floor_mm:.2f} mm/texel "
          f"(area ratio={(floor_mm / max(panel_mm, 1e-4)) ** 2:.1f}x)")

    if save_blend is not None:
        save_blend.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(save_blend))
        print(f"[finish] saved prepared scene: {save_blend}")

    # Collect all materials actually used by baked objects (and ensure each has a node tree)
    bake_mats = []
    seen_mats = set()
    for obj in bake_objs:
        for mat in obj.data.materials:
            if mat is not None and mat.name not in seen_mats:
                if mat.node_tree is None:
                    mat.use_nodes = True
                seen_mats.add(mat.name)
                bake_mats.append(mat)

    # Configure Cycles CPU
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = min(12, threads)

    bake_margin = max(8, int(round(margin_px * (size / 2048.0))))

    # 1. Bake Base Color (at lettering_size e.g. 4096 when > size, then Lanczos+sharpen down to size)
    col_sz = max(size, lettering_size)
    col_margin = max(8, int(round(margin_px * (col_sz / 2048.0))))
    t_b = time.time()
    for m in bake_mats:
        _link_emit_channel(m, "Base Color")
    col_lin = _bake_pass(bake_objs, bake_mats, col_sz, col_sz, "EMIT", samples=max(8, samples),
                         margin_px=col_margin, is_float=True, colorspace="Linear Rec.709")
    col_rgb_hi = np.clip(np.round(_linear_to_srgb_arr(col_lin[..., :3]) * 255.0), 0, 255).astype(np.uint8)
    col_rgb = _downsample_and_sharpen_rgb(col_rgb_hi, size) if col_sz > size else col_rgb_hi
    print(f"[finish] baked Base Color ({col_sz}->{size}) in {time.time() - t_b:.1f}s")

    # 2. Bake Roughness -> color alpha
    t_b = time.time()
    for m in bake_mats:
        _link_emit_channel(m, "Roughness")
    rgh_lin = _bake_pass(bake_objs, bake_mats, size, size, "EMIT", samples=max(6, samples // 2),
                         margin_px=bake_margin, is_float=True, colorspace="Non-Color")
    rgh_u8 = np.clip(np.round(rgh_lin[..., 0] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Roughness ({size}) in {time.time() - t_b:.1f}s")

    # 3. Bake Metallic -> detail alpha
    t_b = time.time()
    for m in bake_mats:
        _link_emit_channel(m, "Metallic")
    met_lin = _bake_pass(bake_objs, bake_mats, size, size, "EMIT", samples=max(6, samples // 2),
                         margin_px=bake_margin, is_float=True, colorspace="Non-Color")
    met_u8 = np.clip(np.round(met_lin[..., 0] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Metallic ({size}) in {time.time() - t_b:.1f}s")

    # 4. Bake Creases / Sky-openness AO -> detail blue
    t_b = time.time()
    for m in bake_mats:
        _link_emit_channel(m, "AO")
    ao_lin = _bake_pass(bake_objs, bake_mats, size, size, "EMIT", samples=max(8, samples),
                        margin_px=bake_margin, is_float=True, colorspace="Non-Color")
    ao_u8 = np.clip(np.round(ao_lin[..., 0] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Creases/AO ({size}) in {time.time() - t_b:.1f}s")

    # 5. Restore Principled BSDF and bake Tangent-Space Normal (OpenGL +X +Y +Z) -> detail R, G
    t_b = time.time()
    for m in bake_mats:
        _restore_bsdf_output(m)
    nrm = _bake_pass(bake_objs, bake_mats, size, size, "NORMAL", samples=max(8, samples),
                     margin_px=bake_margin, is_float=False, colorspace="Non-Color")
    nx_u8 = np.clip(np.round(nrm[..., 0] * 255.0), 0, 255).astype(np.uint8)
    ny_u8 = np.clip(np.round(nrm[..., 1] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Tangent Normal ({size}) in {time.time() - t_b:.1f}s")

    # Assemble RGBA textures
    color_rgba = np.dstack([col_rgb, rgh_u8])
    detail_rgba = np.dstack([nx_u8, ny_u8, ao_u8, met_u8])

    # Stamp reserved real-recipe swatches (e.g. eagle.rs 12 swatches) cleanly into their locked boxes
    if swatches:
        scale_f = size / 2048.0
        box_px = max(12, int(round(20 * scale_f)))
        half = box_px // 2
        sw_baked = _bake_swatch_pixels(swatches, cc0, size_px=box_px)
        for sw in swatches:
            cx = int(round(float(sw["x"]) * scale_f))
            cy = int(round(float(sw["y"]) * scale_f))
            c_sw, d_sw = sw_baked[sw["recipe"]]
            y0, x0 = max(0, cy - half), max(0, cx - half)
            y1, x1 = min(size, y0 + box_px), min(size, x0 + box_px)
            color_rgba[y0:y1, x0:x1] = c_sw[: y1 - y0, : x1 - x0]
            detail_rgba[y0:y1, x0:x1] = d_sw[: y1 - y0, : x1 - x0]
        print(f"[finish] stamped {len(swatches)} reserved swatches from workshop recipes")

    # Unhide glass objects before GLB export
    for obj in hidden_glass:
        obj.hide_render = False

    # Save WebP pair and packed GLB
    color_path = out_path.parent / f"{out_path.stem}_color.webp"
    detail_path = out_path.parent / f"{out_path.stem}_detail.webp"
    _save_webp_pair(color_rgba, detail_rgba, color_path, detail_path)
    write_packed_glb(out_path, raw_scene, raw_body, baked_names, kept_names)

    tot_mb = (color_path.stat().st_size + detail_path.stat().st_size) / 1e6
    elapsed = time.time() - t0
    print(
        f"[finish] DONE in {elapsed:.1f}s -> {out_path.name} ({out_path.stat().st_size/1e3:.0f} kB), "
        f"{color_path.name} ({color_path.stat().st_size/1e3:.0f} kB) + "
        f"{detail_path.name} ({detail_path.stat().st_size/1e3:.0f} kB) = {tot_mb:.2f} MB | "
        f"panel resolution: {panel_mm:.2f} mm/texel"
    )


def main(argv: list[str]):
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("input", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--size", type=int, default=2048)
    p.add_argument("--lettering-size", type=int, default=4096)
    p.add_argument("--samples", type=int, default=12)
    p.add_argument("--threads", type=int, default=12)
    p.add_argument("--recipes", type=Path, default=None)
    p.add_argument("--swatches", type=Path, default=None)
    p.add_argument("--preset", type=str, default=None, choices=("fighter",))
    p.add_argument("--keep-uvs", type=str, default="")
    p.add_argument("--cc0", type=Path, default=None)
    p.add_argument("--margin", type=int, default=16)
    p.add_argument("--save-blend", type=Path, default=None)
    args = p.parse_args(argv)

    keep = {s.strip() for s in args.keep_uvs.split(",") if s.strip()}
    finish_model(
        in_path=args.input.resolve(),
        out_path=args.output.resolve(),
        size=args.size,
        lettering_size=args.lettering_size,
        samples=args.samples,
        threads=args.threads,
        recipes_path=args.recipes.resolve() if args.recipes else None,
        swatches_path=args.swatches.resolve() if args.swatches else None,
        preset=args.preset,
        keep_uvs=keep,
        cc0_dir=args.cc0.resolve() if args.cc0 else None,
        margin_px=args.margin,
        save_blend=args.save_blend.resolve() if args.save_blend else None,
    )


if __name__ == "__main__":
    main(sys.argv[1:])
