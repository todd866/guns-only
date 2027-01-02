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
    --samples N          Cycles samples per bake pass (default: 8)
    --threads N          Cycles CPU threads, max 12 (default: 12)
    --recipes JSON       Optional recipe mapping file for existing GLBs
    --preset NAME        Built-in preset: fighter, swift, heron
    --keep-uvs LIST      Comma-separated node names whose existing UVs must be kept
    --cc0 DIR            CC0 scan cache directory (default: ~/.local/state/guns-only/workshop/cc0)
    --margin N           Bake bleed margin in pixels at 2048 (default: 16)
    --save-blend PATH    Optional path to save the intermediate prepared .blend scene
"""

from __future__ import annotations

import argparse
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
    from mathutils import Matrix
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

THIS_DIR = Path(__file__).resolve().parent
if str(THIS_DIR) not in sys.path:
    sys.path.insert(0, str(THIS_DIR))

import materials as matlib

# Game-special material names recognized by core/crates/guns-models/src/lib.rs and whole.rs.
GAME_SPECIAL_MATS = {
    "plain", "canopy_glass", "nozzle_hot", "nozzle_metal", "visor", "screen",
    "light_red", "light_green", "light_white", "tyre", "seat", "hud_glass",
    "skin", "gear_handle", "skin_dark", "radome", "canopy_frame",
}

GLASS_MATS = {"canopy_glass", "hud_glass"}

# Hero eye-focus parts (panels, dials, sticks, HUD, switches) get ~2.4x linear (~5.8x area).
HERO_DENSITY_KEYS = (
    "panel", "viper_stack", "icp", "ufcp", "hud", "stick", "throttle", "grip", "hand",
    "warning", "lamp", "undercarriage", "gear", "bezel", "switch", "gauge",
    "dial", "knob", "lever", "placard", "compass", "instrument", "indexer", "live_",
)

# Foreground cockpit trim (coaming, consoles, canopy bow/sills, forearms) gets ~1.9x linear (~3.6x area).
HIGH_DENSITY_KEYS = (
    "coaming", "pedestal", "console", "forearm", "canopy_bow", "canopy_sill",
    "sill", "bow", "dash", "glareshield", "glare", "mirror", "handle", "visor",
)

# Background / rear / floor parts get 1.0x linear (baseline).
LOW_DENSITY_KEYS = (
    "floor", "tub", "shell", "aft", "rear", "back", "seat", "own_seat", "own_legs",
    "pilot_body", "copilot", "trunk", "wall_rear", "bulkhead", "cargo", "roof_rear",
)


# ---- Material & name helpers ----

def _strip_blender_suffix(name: str) -> str:
    return re.sub(r"\.\d{3}$", "", name)


def _is_screen_mat(mat_name: str) -> bool:
    base = _strip_blender_suffix(mat_name).split(":", 1)[0]
    return base == "screen" or bool(re.fullmatch(r"screen_\d+", base))


def _is_glass_mat(mat_name: str) -> bool:
    base = _strip_blender_suffix(mat_name).split(":", 1)[0]
    return base in GLASS_MATS


def _is_keep_uv_mat(mat_name: str) -> bool:
    return _is_screen_mat(mat_name) or _is_glass_mat(mat_name)


def _is_keep_uv_node(name: str, extra_keep: set[str]) -> bool:
    if name in extra_keep:
        return True
    return name.startswith("screen_") or name in ("hud_glass", "canopy_glass")


def _is_game_special_mat(name: str) -> bool:
    base = _strip_blender_suffix(name)
    return base in GAME_SPECIAL_MATS or bool(re.fullmatch(r"screen_\d+", base))


def _priority_weight(obj_name: str, obj) -> float:
    low = obj_name.lower()
    if any(k in low for k in LOW_DENSITY_KEYS):
        return 1.0
    if any(k in low for k in HERO_DENSITY_KEYS):
        return 2.4
    if any(k in low for k in HIGH_DENSITY_KEYS):
        return 1.9
    if obj.type == "MESH" and obj.data.vertices:
        pts = np.array([tuple(obj.matrix_world @ v.co) for v in obj.data.vertices])
        c = pts.mean(axis=0)
        if c[1] > 0.15 or c[2] < -0.68:
            return 1.0
    return 1.8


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


# ---- Scene loading & recipe mapping ----

def _unpack_glb_to_f32(raw_scene: dict, raw_body: bytes, dst: Path):
    """Write a temporary standard glTF 2.0 float32 GLB so Blender's glTF importer preserves
    100% of our exact i16 split normals, i16 positions (scaled by node extras.size), and u16 UVs."""
    out_buf = bytearray()
    bvs: list[dict] = []
    accs: list[dict] = []

    def add_acc(arr: np.ndarray, ctype: int, shape: str, target: int | None = None, minmax=None) -> int:
        while len(out_buf) % 4:
            out_buf.append(0)
        raw = arr.tobytes()
        bvi = len(bvs)
        bv = {"buffer": 0, "byteOffset": len(out_buf), "byteLength": len(raw)}
        if target is not None:
            bv["target"] = target
        bvs.append(bv)
        out_buf.extend(raw)
        acc = {"bufferView": bvi, "componentType": ctype, "count": len(arr), "type": shape}
        if minmax is not None:
            acc["min"], acc["max"] = minmax
        ai = len(accs)
        accs.append(acc)
        return ai

    def read_raw_acc(ai: int) -> np.ndarray:
        a = raw_scene["accessors"][ai]
        bv = raw_scene["bufferViews"][a["bufferView"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        n = a["count"]
        k = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
        dt = {5120: "<i1", 5121: "<u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}[a["componentType"]]
        arr = np.frombuffer(raw_body, dtype=dt, count=n * k, offset=off).copy()
        return arr.reshape(n, k) if k > 1 else arr

    mesh_size: dict[int, float] = {}
    for nd in raw_scene.get("nodes", []):
        if "mesh" in nd:
            mesh_size[nd["mesh"]] = float(nd.get("extras", {}).get("size", 1.0))

    new_meshes = []
    for mi, m in enumerate(raw_scene.get("meshes", [])):
        sz = mesh_size.get(mi, 1.0)
        new_prims = []
        for p in m.get("primitives", []):
            attrs = {}
            pa = raw_scene["accessors"][p["attributes"]["POSITION"]]
            pos = read_raw_acc(p["attributes"]["POSITION"]).astype("<f4")
            if pa["componentType"] == 5122:
                pos = (pos / 32767.0 * sz).astype("<f4")
            attrs["POSITION"] = add_acc(pos, 5126, "VEC3", 34962, [pos.min(0).tolist(), pos.max(0).tolist()])

            if "NORMAL" in p["attributes"]:
                na = raw_scene["accessors"][p["attributes"]["NORMAL"]]
                nrm = read_raw_acc(p["attributes"]["NORMAL"]).astype("<f4")
                if na["componentType"] == 5122:
                    nrm = (nrm / 32767.0).astype("<f4")
                nl = np.linalg.norm(nrm, axis=1, keepdims=True)
                nrm = np.where(nl > 1e-6, nrm / np.maximum(nl, 1e-6), np.array([[0.0, 1.0, 0.0]], dtype="<f4")).astype("<f4")
                attrs["NORMAL"] = add_acc(nrm, 5126, "VEC3", 34962)

            if "TEXCOORD_0" in p["attributes"]:
                ua = raw_scene["accessors"][p["attributes"]["TEXCOORD_0"]]
                uv = read_raw_acc(p["attributes"]["TEXCOORD_0"]).astype("<f4")
                if ua["componentType"] == 5123:
                    uv = (uv / 65535.0).astype("<f4")
                attrs["TEXCOORD_0"] = add_acc(uv, 5126, "VEC2", 34962)

            np_dict = {"attributes": attrs, "material": p.get("material", 0)}
            if "indices" in p:
                ia = raw_scene["accessors"][p["indices"]]
                idx = read_raw_acc(p["indices"])
                np_dict["indices"] = add_acc(idx, ia["componentType"], "SCALAR", 34963)
            new_prims.append(np_dict)
        new_meshes.append({"name": m.get("name", ""), "primitives": new_prims})

    while len(out_buf) % 4:
        out_buf.append(0)
    out_scene = {k: v for k, v in raw_scene.items() if k not in ("meshes", "bufferViews", "accessors", "buffers")}
    out_scene["meshes"] = new_meshes
    out_scene["bufferViews"] = bvs
    out_scene["accessors"] = accs
    out_scene["buffers"] = [{"byteLength": len(out_buf)}]
    jb = json.dumps(out_scene, separators=(",", ":")).encode("utf-8")
    jb += b" " * (-len(jb) % 4)
    hdr = struct.pack("<4sII", b"glTF", 2, 28 + len(jb) + len(out_buf))
    dst.write_bytes(hdr + struct.pack("<I4s", len(jb), b"JSON") + jb + struct.pack("<I4s", len(out_buf), b"BIN\0") + bytes(out_buf))


def _load_scene(in_path: Path) -> tuple[dict | None, bytes]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if in_path.suffix.lower() == ".blend":
        bpy.ops.wm.open_mainfile(filepath=str(in_path))
        return None, b""
    elif in_path.suffix.lower() in (".glb", ".gltf"):
        raw_scene, raw_body = read_raw_glb(in_path)
        tmp_f32 = Path(f"/tmp/_ws_import_{os.getpid()}.glb")
        _unpack_glb_to_f32(raw_scene, raw_body, tmp_f32)
        try:
            bpy.ops.import_scene.gltf(filepath=str(tmp_f32))
        finally:
            tmp_f32.unlink(missing_ok=True)
        # Record exact original game material name on every imported material
        for m in bpy.data.materials:
            m["_game_mat"] = _strip_blender_suffix(m.name)
        bpy.context.view_layer.update()
        return raw_scene, raw_body
    else:
        raise ValueError(f"Unsupported input format: {in_path}")


def _make_recipe_mat_factory():
    cache: dict[tuple[str, str, str, bool], object] = {}

    def get_mat(recipe_name: str, game_mat: str, preserve_print=None, keep_orig_uv: bool = False):
        pp_key = json.dumps(preserve_print, sort_keys=True) if preserve_print else ""
        key = (recipe_name, game_mat, pp_key, bool(keep_orig_uv))
        if key in cache:
            return cache[key]
        # Keep recipe syntax intact for matlib.parse_spec while avoiding Blender .001 truncation of wear floats
        if game_mat == "plain" and not pp_key and not keep_orig_uv:
            bl_name = recipe_name
        else:
            sep = "," if ":" in recipe_name else ":"
            tag = game_mat if (not pp_key and not keep_orig_uv) else f"{game_mat}_m{len(cache)}"
            bl_name = f"{recipe_name}{sep}{tag}"
        m = bpy.data.materials.new(bl_name)
        m["_game_mat"] = game_mat
        if preserve_print:
            m["_preserve_print"] = pp_key
        if keep_orig_uv:
            m["_keep_orig_uv"] = True
        cache[key] = m
        return m

    return get_mat


def _apply_recipe_map(recipe_cfg: dict, in_path: Path):
    """Assign workshop recipe materials to objects/faces according to a config dict,
    preserving each face's exact original game material name in mat['_game_mat']."""
    default_by_mat = recipe_cfg.get("default_by_material", {})
    obj_rules = recipe_cfg.get("objects", {})
    face_rules = recipe_cfg.get("face_rules", [])
    get_mat = _make_recipe_mat_factory()

    # Load original _color texture for luminance/color/print classification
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

        orig_slots = [
            (m.get("_game_mat") if m and "_game_mat" in m else (_strip_blender_suffix(m.name) if m else "plain"))
            for m in obj.data.materials
        ]
        # Snapshot per-polygon original slot index before adding face-rule slots
        poly_orig_slot = [poly.material_index for poly in obj.data.polygons]

        rule = obj_rules.get(name)
        for si, gmat in enumerate(orig_slots):
            if _is_keep_uv_mat(gmat):
                continue
            rspec = None
            pp = None
            if isinstance(rule, str):
                rspec = rule
            elif isinstance(rule, dict):
                if "recipe" in rule:
                    rspec = rule["recipe"]
                    pp = rule.get("preserve_print")
                elif gmat in rule:
                    val = rule[gmat]
                    if isinstance(val, dict):
                        rspec, pp = val["recipe"], val.get("preserve_print")
                    else:
                        rspec = val
                elif "*" in rule:
                    val = rule["*"]
                    if isinstance(val, dict):
                        rspec, pp = val["recipe"], val.get("preserve_print")
                    else:
                        rspec = val
                elif gmat in default_by_mat:
                    rspec = default_by_mat[gmat]
            elif gmat in default_by_mat:
                rspec = default_by_mat[gmat]

            if rspec:
                obj.data.materials[si] = get_mat(rspec, gmat, pp)

        # Apply any per-face rules targeting this object (or "*")
        matching_rules = [r for r in face_rules if r.get("object") in (name, "*")]
        if not matching_rules:
            continue

        mesh = obj.data
        uv_layer = mesh.uv_layers.active
        mat_world = obj.matrix_world

        def ensure_slot(recipe_name: str, gmat: str, pp=None, keep_orig_uv: bool = False) -> int:
            target = get_mat(recipe_name, gmat, pp, keep_orig_uv)
            for idx, m in enumerate(mesh.materials):
                if m is target:
                    return idx
            mesh.materials.append(target)
            return len(mesh.materials) - 1

        H, W = (orig_tex.shape[0], orig_tex.shape[1]) if orig_tex is not None else (0, 0)

        for pi, poly in enumerate(mesh.polygons):
            osi = poly_orig_slot[pi]
            gmat = orig_slots[osi] if osi < len(orig_slots) else "plain"
            if _is_keep_uv_mat(gmat):
                continue

            # Polygon centre & normal in glTF world space: Blender (bx, by, bz) -> glTF (bx, bz, -by)
            c_b = mat_world @ poly.center
            gx, gy, gz = c_b.x, c_b.z, -c_b.y
            n_b = (mat_world.to_3x3() @ poly.normal).normalized()
            gnx, gny, gnz = n_b.x, n_b.z, -n_b.y

            # Sample original UV center, span, color, and contrast
            cu = cv = None
            u_span = v_span = 0.0
            rgb = None
            luma = None
            patch_std = 0.0
            if uv_layer is not None:
                us = [float(uv_layer.data[li].uv.x) for li in poly.loop_indices]
                vs = [1.0 - float(uv_layer.data[li].uv.y) for li in poly.loop_indices]
                cu = sum(us) / len(us)
                cv = sum(vs) / len(vs)
                u_min, u_max = min(us), max(us)
                v_min, v_max = min(vs), max(vs)
                u_span, v_span = u_max - u_min, v_max - v_min
                if orig_tex is not None:
                    px = int(max(0, min(W - 1, cu * W)))
                    py = int(max(0, min(H - 1, cv * H)))
                    rgb = orig_tex[py, px, :3]
                    luma = float(0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2])
                    x0 = int(max(0, min(W - 1, u_min * W)))
                    x1 = int(max(0, min(W - 1, u_max * W)))
                    y0 = int(max(0, min(H - 1, v_min * H)))
                    y1 = int(max(0, min(H - 1, v_max * H)))
                    if (x1 - x0) >= 2 and (y1 - y0) >= 2:
                        patch = orig_tex[y0 : y1 + 1, x0 : x1 + 1, :3]
                        patch_std = float(patch.std())

            for r in matching_rules:
                if "orig_slot" in r and gmat != r["orig_slot"]:
                    continue
                if "gltf_box" in r:
                    x0, y0, z0, x1, y1, z1 = r["gltf_box"]
                    if not (x0 <= gx <= x1 and y0 <= gy <= y1 and z0 <= gz <= z1):
                        continue
                if "min_normal_y" in r and gny < r["min_normal_y"]:
                    continue
                if "max_normal_y" in r and gny > r["max_normal_y"]:
                    continue
                if "min_normal_z" in r and gnz < r["min_normal_z"]:
                    continue
                if "max_normal_z" in r and gnz > r["max_normal_z"]:
                    continue
                if "orig_uv_rect" in r:
                    ru0, rv0, ru1, rv1 = r["orig_uv_rect"]
                    if cu is None or not (ru0 <= cu <= ru1 and rv0 <= cv <= rv1):
                        continue
                if "min_uv_span" in r and max(u_span, v_span) < r["min_uv_span"]:
                    continue
                if "max_uv_span" in r and max(u_span, v_span) > r["max_uv_span"]:
                    continue
                if "orig_has_print" in r:
                    thresh = float(r["orig_has_print"]) if isinstance(r["orig_has_print"], (int, float)) and not isinstance(r["orig_has_print"], bool) else 0.085
                    if patch_std < thresh:
                        continue
                if "orig_luma_below" in r and (luma is None or luma >= r["orig_luma_below"]):
                    continue
                if "orig_luma_above" in r and (luma is None or luma <= r["orig_luma_above"]):
                    continue
                if "orig_yellow" in r and r["orig_yellow"]:
                    if rgb is None or not (rgb[0] > 0.30 and rgb[1] > 0.25 and rgb[2] < 0.16 and (rgb[0] - rgb[2]) > 0.20):
                        continue
                if "orig_red" in r and r["orig_red"]:
                    if rgb is None or not (rgb[0] > 0.20 and rgb[0] > rgb[1] * 1.7 and rgb[0] > rgb[2] * 1.7):
                        continue
                if "orig_green" in r and r["orig_green"]:
                    if rgb is None or not (rgb[1] > 0.18 and rgb[1] > rgb[0] * 1.25 and rgb[1] > rgb[2] * 1.25):
                        continue
                if "orig_blue" in r and r["orig_blue"]:
                    if rgb is None or not (rgb[2] > 0.18 and rgb[2] > rgb[0] * 1.25):
                        continue
                if "orig_olive" in r and r["orig_olive"]:
                    if rgb is None or not (rgb[1] > rgb[2] + 0.035 and rgb[0] > rgb[2] + 0.015 and rgb[0] < 0.55 and rgb[1] < 0.55):
                        continue
                poly.material_index = ensure_slot(r["recipe"], gmat, r.get("preserve_print"), bool(r.get("keep_orig_uv", False)))


def _configure_glass_and_screen_materials():
    """Make glass materials transparent to Cycles rays so daylight enters freely for AO,
    and screens dark opaque so bezels get realistic ambient occlusion."""
    for mat in bpy.data.materials:
        gmat = mat.get("_game_mat") or _strip_blender_suffix(mat.name)
        if _is_glass_mat(gmat):
            mat.use_nodes = True
            tree = mat.node_tree
            tree.nodes.clear()
            out = tree.nodes.new("ShaderNodeOutputMaterial")
            trans = tree.nodes.new("ShaderNodeBsdfTransparent")
            trans.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
            tree.links.new(trans.outputs["BSDF"], out.inputs["Surface"])
        elif _is_screen_mat(gmat):
            mat.use_nodes = True
            tree = mat.node_tree
            tree.nodes.clear()
            out = tree.nodes.new("ShaderNodeOutputMaterial")
            bsdf = tree.nodes.new("ShaderNodeBsdfPrincipled")
            bsdf.inputs["Base Color"].default_value = (0.005, 0.008, 0.008, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.12
            tree.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])


def _inject_preserve_print(orig_color_path: Path | None):
    """For materials marked with '_preserve_print', sample the original _color.webp via the
    original UV layer ('UVMap') so printed dials, keys, annunciators, and placards keep their
    exact alignment and markings while gaining physical Cycles roughness, bevel, and AO."""
    if orig_color_path is None or not orig_color_path.is_file():
        return
    orig_img = bpy.data.images.load(str(orig_color_path), check_existing=True)
    orig_img.colorspace_settings.name = "sRGB"

    # Find original UV layer name on scene meshes
    orig_uv_name = "UVMap"
    for obj in bpy.data.objects:
        if obj.type == "MESH" and obj.data.uv_layers:
            cand = next((l.name for l in obj.data.uv_layers if l.name != "workshop_uv"), None)
            if cand:
                orig_uv_name = cand
                break

    for mat in bpy.data.materials:
        pp_raw = mat.get("_preserve_print")
        if not pp_raw:
            continue
        pp = json.loads(pp_raw) if isinstance(pp_raw, str) else pp_raw
        if pp is True:
            pp = {}
        ao_amt = float(pp.get("ao_strength", 0.20))
        bright = float(pp.get("brightness", 1.0))

        tree, bsdf, _ = _find_bsdf_and_output(mat)
        if bsdf is None:
            continue
        nodes, links = tree.nodes, tree.links

        uv_node = nodes.new("ShaderNodeUVMap")
        uv_node.uv_map = orig_uv_name
        tex = nodes.new("ShaderNodeTexImage")
        tex.image = orig_img
        tex.interpolation = "Cubic"
        tex.extension = "EXTEND"
        links.new(uv_node.outputs["UV"], tex.inputs["Vector"])

        col_sock = tex.outputs["Color"]

        if abs(bright - 1.0) > 1e-3:
            mul_b = matlib._mix_rgba(nodes, links, "MULTIPLY", clamp=True)
            matlib._sock(mul_b, "Factor", "FLOAT").default_value = 1.0
            links.new(col_sock, matlib._sock(mul_b, "A", "RGBA"))
            matlib._sock(mul_b, "B", "RGBA").default_value = (bright, bright, bright, 1.0)
            col_sock = matlib._out_sock(mul_b, "Result", "RGBA")

        if ao_amt > 0.0:
            ao = nodes.new("ShaderNodeAmbientOcclusion")
            ao.samples = 4
            ao.only_local = False
            ao.inputs["Distance"].default_value = 0.045
            mr = matlib._map_range(nodes, 0.0, 1.0, 1.0 - ao_amt, 1.0, clamp=True)
            links.new(ao.outputs["AO"], mr.inputs["Value"])
            comb = nodes.new("ShaderNodeCombineColor")
            for ch in ("Red", "Green", "Blue"):
                links.new(mr.outputs["Result"], comb.inputs[ch])
            mul_ao = matlib._mix_rgba(nodes, links, "MULTIPLY", clamp=True)
            matlib._sock(mul_ao, "Factor", "FLOAT").default_value = 1.0
            links.new(col_sock, matlib._sock(mul_ao, "A", "RGBA"))
            links.new(comb.outputs["Color"], matlib._sock(mul_ao, "B", "RGBA"))
            col_sock = matlib._out_sock(mul_ao, "Result", "RGBA")

        # Disconnect previous Base Color link and wire preserved print
        bc = bsdf.inputs["Base Color"]
        for lk in list(bc.links):
            links.remove(lk)
        links.new(col_sock, bc)

        # Printed dial faces and key legends should not turn metallic on edges
        met = bsdf.inputs["Metallic"]
        for lk in list(met.links):
            links.remove(lk)
        met.default_value = float(pp.get("metallic", 0.0))


# ---- Fresh non-overlapping UVs with weighted texel density ----

def _poly_is_bakeable(mesh, poly) -> bool:
    if poly.material_index < len(mesh.materials):
        m = mesh.materials[poly.material_index]
        if m is not None:
            if m.get("_keep_orig_uv"):
                return False
            gmat = m.get("_game_mat") or _strip_blender_suffix(m.name)
            if _is_keep_uv_mat(gmat):
                return False
    return True


def _mesh_3d_and_uv_area(obj, uv_name: str) -> tuple[float, float]:
    mesh = obj.data
    uv_layer = mesh.uv_layers.get(uv_name)
    if uv_layer is None:
        return 0.0, 0.0
    a3 = 0.0
    auv = 0.0
    mw = obj.matrix_world
    for poly in mesh.polygons:
        if len(poly.vertices) < 3 or not _poly_is_bakeable(mesh, poly):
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


def _select_bakeable_in_edit(obj) -> tuple[bool, bool]:
    """Inside Edit Mode on obj, select only bakeable faces and flush selection cleanly."""
    mesh = obj.data
    bm = bmesh.from_edit_mesh(mesh)
    bm.select_mode = {"FACE"}
    for v in bm.verts:
        v.select = False
    for e in bm.edges:
        e.select = False
    has_bake = False
    has_keep = False
    for f in bm.faces:
        bk = True
        if f.material_index < len(mesh.materials):
            m = mesh.materials[f.material_index]
            if m is not None:
                if m.get("_keep_orig_uv"):
                    bk = False
                else:
                    gmat = m.get("_game_mat") or _strip_blender_suffix(m.name)
                    if _is_keep_uv_mat(gmat):
                        bk = False
        f.select = bk
        if bk:
            has_bake = True
        else:
            has_keep = True
    bm.select_flush_mode()
    bmesh.update_edit_mesh(mesh, loop_triangles=False, destructive=False)
    return has_bake, has_keep


def _mark_clean_seams_in_edit(obj, angle_deg: float = 62.0):
    """Mark UV seams along sharp creases (> angle_deg), open boundaries, and material
    boundaries; if a closed smooth component has zero seams (e.g. a sphere/tube), cut one
    clean meridian seam so conformal unwrap produces zero-overlap islands with minimal corners."""
    mesh = obj.data
    bm = bmesh.from_edit_mesh(mesh)
    ang_rad = math.radians(angle_deg)
    for e in bm.edges:
        if len(e.link_faces) != 2:
            e.seam = True
        else:
            f0, f1 = e.link_faces[0], e.link_faces[1]
            e.seam = (e.calc_face_angle(0.0) > ang_rad) or (f0.material_index != f1.material_index)

    # Check connected components across non-seam edges; open any closed seamless component
    visited = set()
    for start in bm.faces:
        if not start.select or start in visited:
            continue
        comp = []
        stack = [start]
        visited.add(start)
        has_cut = False
        while stack:
            f = stack.pop()
            comp.append(f)
            for e in f.edges:
                if e.seam:
                    has_cut = True
                else:
                    for nf in e.link_faces:
                        if nf.select and nf not in visited:
                            visited.add(nf)
                            stack.append(nf)
        if not has_cut and len(comp) > 3:
            # Cut along a plane through the component's centroid so it flattens cleanly
            cx = sum(f.calc_center_median().x for f in comp) / len(comp)
            for f in comp:
                for e in f.edges:
                    if len(e.link_faces) == 2:
                        c0 = e.link_faces[0].calc_center_median().x - cx
                        c1 = e.link_faces[1].calc_center_median().x - cx
                        if (c0 < 0.0 <= c1) or (c1 < 0.0 <= c0):
                            e.seam = True
    bmesh.update_edit_mesh(mesh, loop_triangles=False, destructive=False)


def build_uv_atlas(bake_objs: list, atlas_size: int, margin_px: int = 6,
                   pack_rect: tuple[float, float, float, float] | None = None,
                   seam_unwrap_objs: set[str] | None = None) -> dict[str, float]:
    """Generate fresh non-overlapping UVs across all bakeable faces of bake_objs with >=4x area
    density on foreground parts vs floor/rear parts, keeping screen & glass faces untouched."""
    bpy.ops.object.select_all(action="DESELECT")
    seam_set = seam_unwrap_objs or set()

    # 1. For each object, weld coincident vertices ONLY on bakeable faces, then unwrap
    for obj in bake_objs:
        mesh = obj.data
        orig_uv = mesh.uv_layers.active
        uv = mesh.uv_layers.get("workshop_uv") or mesh.uv_layers.new(name="workshop_uv")
        if orig_uv is not None and orig_uv != uv:
            for i in range(len(uv.data)):
                uv.data[i].uv = orig_uv.data[i].uv
        mesh.uv_layers.active = uv
        uv.active_render = True

        bpy.ops.object.select_all(action="DESELECT")
        obj.select_set(True)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_mode(type="FACE")
        has_bake, _ = _select_bakeable_in_edit(obj)
        if not has_bake:
            bpy.ops.object.mode_set(mode="OBJECT")
            continue
        # Strictly coincident weld (0.01 mm) while preserving exact split normals along sharp creases
        bpy.ops.mesh.remove_doubles(threshold=1e-5, use_sharp_edge_from_normals=True)
        cname = _strip_blender_suffix(obj.name)
        if cname in seam_set:
            _mark_clean_seams_in_edit(obj, angle_deg=78.0)
            bpy.ops.uv.unwrap(method="CONFORMAL", margin=0.001)
        else:
            low_obj = cname.lower()
            ang_deg = 87.0 if any(k in low_obj for k in LOW_DENSITY_KEYS) else 82.0
            bpy.ops.uv.smart_project(
                angle_limit=math.radians(ang_deg),
                island_margin=0.0,
                area_weight=0.0,
                correct_aspect=True,
                scale_to_bounds=False,
            )
        bpy.ops.object.mode_set(mode="OBJECT")

        # Re-fetch UV layer after Edit Mode
        uv = mesh.uv_layers["workshop_uv"]
        a3, auv = _mesh_3d_and_uv_area(obj, "workshop_uv")
        if a3 > 1e-9 and auv > 1e-9:
            w_lin = _priority_weight(_strip_blender_suffix(obj.name), obj)
            base_scale = math.sqrt(a3 / auv) * w_lin
            for poly in mesh.polygons:
                if not _poly_is_bakeable(mesh, poly):
                    continue
                m = mesh.materials[poly.material_index] if poly.material_index < len(mesh.materials) else None
                boost = 1.0
                if m is not None and m.get("_preserve_print"):
                    pp = json.loads(m["_preserve_print"]) if isinstance(m["_preserve_print"], str) else m["_preserve_print"]
                    boost = float(pp.get("texel_boost", 1.5)) if isinstance(pp, dict) else 1.5
                elif _strip_blender_suffix(obj.name) == "pilot_body" and m and m.name.startswith("placard"):
                    boost = 4.0
                s = base_scale * boost
                for li in poly.loop_indices:
                    uv.data[li].uv.x *= s
                    uv.data[li].uv.y *= s

    # 2. Pack all bakeable faces together into [0, 1]^2 preserving exact relative priority weights
    bpy.ops.object.select_all(action="DESELECT")
    for obj in bake_objs:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = bake_objs[0]

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    for obj in bake_objs:
        _select_bakeable_in_edit(obj)
    bpy.ops.uv.select_all(action="SELECT")
    margin_frac = max(0.002, float(margin_px) / float(atlas_size))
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

    # 2b. Optionally map packed islands into a safe UV sub-rectangle (e.g. leaving room for
    # runtime-stamped atlases such as swift placard.rs at [0..0.25, 0.5..0.75] top-left).
    if pack_rect is not None:
        u0, u1, v0_bl, v1_bl = pack_rect
        su, sv = u1 - u0, v1_bl - v0_bl
        for obj in bake_objs:
            mesh = obj.data
            uv = mesh.uv_layers["workshop_uv"]
            for poly in mesh.polygons:
                if not _poly_is_bakeable(mesh, poly):
                    continue
                for li in poly.loop_indices:
                    uv.data[li].uv.x = u0 + uv.data[li].uv.x * su
                    uv.data[li].uv.y = v0_bl + uv.data[li].uv.y * sv

    # 3. Measure true mm-per-texel on every baked object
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


def _set_shader_ray_samples(mats: list, ao_samples: int, bevel_samples: int):
    """Tune internal AO and Bevel ray counts per pass so effective rays/pixel stay smooth
    without redundant oversampling (especially during 4096 supersampled lettering bakes)."""
    for mat in mats:
        if mat.node_tree is None:
            continue
        for node in mat.node_tree.nodes:
            if node.type == "AMBIENT_OCCLUSION":
                node.samples = ao_samples
            elif node.type == "BEVEL":
                node.samples = bevel_samples


def _link_emit_channel(mat, channel: str, ao_samples: int = 3):
    tree, bsdf, out = _find_bsdf_and_output(mat)
    if bsdf is None or out is None:
        return
    nodes, links = tree.nodes, tree.links
    for old_name in ("_ws_emit", "_ws_ao", "_ws_rma_comb", "_ws_ao_map"):
        old = nodes.get(old_name)
        if old is not None:
            nodes.remove(old)

    emit = nodes.new("ShaderNodeEmission")
    emit.name = "_ws_emit"
    emit.inputs["Strength"].default_value = 1.0

    if channel == "RMA":
        # Pack R=Roughness, G=Metallic, B=Crease AO (tight 55mm micro-crevices floored at 0.35)
        # into ONE single Cycles EMIT bake pass!
        comb = nodes.new("ShaderNodeCombineColor")
        comb.name = "_ws_rma_comb"

        r_sock = bsdf.inputs["Roughness"]
        if r_sock.is_linked:
            links.new(r_sock.links[0].from_socket, comb.inputs["Red"])
        else:
            comb.inputs["Red"].default_value = float(r_sock.default_value)

        m_sock = bsdf.inputs["Metallic"]
        if m_sock.is_linked:
            links.new(m_sock.links[0].from_socket, comb.inputs["Green"])
        else:
            comb.inputs["Green"].default_value = float(m_sock.default_value)

        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.name = "_ws_ao"
        ao.samples = ao_samples
        ao.only_local = False
        ao.inputs["Distance"].default_value = 0.055
        ao_map = matlib._map_range(nodes, 0.0, 1.0, 0.35, 1.0, clamp=True)
        ao_map.name = "_ws_ao_map"
        links.new(ao.outputs["AO"], ao_map.inputs["Value"])
        links.new(ao_map.outputs["Result"], comb.inputs["Blue"])

        links.new(comb.outputs["Color"], emit.inputs["Color"])
    elif channel == "AO":
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.name = "_ws_ao"
        ao.samples = ao_samples
        ao.only_local = False
        ao.inputs["Distance"].default_value = 0.055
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
    for old_name in ("_ws_emit", "_ws_ao", "_ws_rma_comb", "_ws_ao_map"):
        old = tree.nodes.get(old_name)
        if old is not None:
            tree.nodes.remove(old)
    tree.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])


def _linear_to_srgb_arr(lin: np.ndarray) -> np.ndarray:
    x = np.clip(lin, 0.0, 1.0)
    return np.where(x <= 0.0031308, x * 12.92, 1.055 * np.power(np.maximum(x, 1e-8), 1.0 / 2.4) - 0.055)


def _dilate_margin(arr: np.ndarray, mask: np.ndarray, radius_px: int, fill_val: tuple) -> np.ndarray:
    """Fast vectorized 4-neighbor bleed dilation into unbaked UV gutter pixels,
    replacing Blender's slow per-object single-threaded EXTEND margin pass."""
    out = arr.copy()
    m = mask.copy()
    H, W = m.shape
    for _ in range(radius_px):
        if m.all():
            break
        acc = np.zeros((H, W, out.shape[2]), dtype=np.float32)
        cnt = np.zeros((H, W), dtype=np.float32)
        # Up, Down, Left, Right
        acc[1:, :, :] += out[:-1, :, :] * m[:-1, :, None]
        cnt[1:, :] += m[:-1, :]
        acc[:-1, :, :] += out[1:, :, :] * m[1:, :, None]
        cnt[:-1, :] += m[1:, :]
        acc[:, 1:, :] += out[:, :-1, :] * m[:, :-1, None]
        cnt[:, 1:] += m[:, :-1]
        acc[:, :-1, :] += out[:, 1:, :] * m[:, 1:, None]
        cnt[:, :-1] += m[:, 1:]
        grow = (~m) & (cnt > 0.0)
        if not grow.any():
            break
        out[grow] = acc[grow] / cnt[grow, None]
        m[grow] = True
    if (~m).any():
        out[~m] = fill_val
    return out


def _bake_pass(bake_objs: list, mats: list, width: int, height: int, bake_type: str,
               samples: int, margin_px: int, is_float: bool = True, colorspace: str = "Non-Color") -> tuple[np.ndarray, np.ndarray]:
    """Bake selected objects with margin=0 into a float buffer pre-filled with -1.0
    so we get a 100% exact pixel coverage mask and do margin dilation once in NumPy."""
    img = bpy.data.images.new(
        f"_ws_bake_{bake_type}_{width}",
        width=width, height=height, alpha=False, float_buffer=True,
    )
    img.colorspace_settings.name = colorspace
    # Pre-fill with -1.0 so unbaked pixels are unmistakably distinct from 0.0
    img.pixels.foreach_set(np.full(width * height * 4, -1.0, dtype=np.float32))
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
        margin=0,
        use_clear=False,
        uv_layer="workshop_uv",
    )
    if bake_type == "NORMAL":
        kwargs.update(normal_space="TANGENT", normal_r="POS_X", normal_g="POS_Y", normal_b="POS_Z")

    bpy.ops.object.bake(**kwargs)
    buf = np.empty(width * height * 4, dtype=np.float32)
    img.pixels.foreach_get(buf)
    arr = np.flipud(buf.reshape(height, width, 4)).copy()
    bpy.data.images.remove(img)
    mask = arr[..., 0] > -0.5
    return arr, mask


# ---- WebP packing (via pyenv Pillow if Blender's python lacks PIL) ----

def _save_webp_pair(color_rgba: np.ndarray, detail_rgba: np.ndarray, color_path: Path, detail_path: Path):
    """Save NAME_color.webp and NAME_detail.webp using pack.py conventions while staying
    compact under the 4.5 MB per-cockpit and 26 MB models-directory budgets."""
    col = color_rgba.copy()
    col[..., 3] = np.clip((col[..., 3].astype(np.int32) + 6) // 12 * 12, 0, 255).astype(np.uint8)

    det = detail_rgba.copy()

    def _pack_with_pil(c_arr, d_arr, c_out, d_out):
        from PIL import Image, ImageFilter
        d_clean = d_arr.copy()
        # Subtle 0.85px blur on tangent normal X/Y denoises low-sample Cycles bevel jitter,
        # then quantize normal to step 10 with +/-5 flat deadzone, AO & metal to step 16.
        for ch in (0, 1):
            sm = np.asarray(Image.fromarray(d_clean[..., ch], "L").filter(ImageFilter.BoxBlur(0.85)), dtype=np.int32) - 128
            sm = np.where(np.abs(sm) <= 5, 0, np.round(sm / 10.0) * 10).astype(np.int32)
            d_clean[..., ch] = np.clip(sm + 128, 0, 255).astype(np.uint8)
        d_clean[..., 2] = np.clip((d_clean[..., 2].astype(np.int32) + 8) // 16 * 16, 0, 255).astype(np.uint8)
        d_clean[..., 3] = np.clip((d_clean[..., 3].astype(np.int32) + 8) // 16 * 16, 0, 255).astype(np.uint8)
        Image.fromarray(c_arr, "RGBA").save(c_out, "WEBP", quality=83, method=6, alpha_quality=100, exact=True)
        Image.fromarray(d_clean, "RGBA").save(d_out, "WEBP", lossless=True, exact=True, method=6)

    try:
        _pack_with_pil(col, det, color_path, detail_path)
    except ImportError:
        pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
        tmp_c = color_path.with_suffix(".tmp.npy")
        tmp_d = detail_path.with_suffix(".tmp.npy")
        np.save(tmp_c, col)
        np.save(tmp_d, det)
        code = (
            "import sys, numpy as np; from PIL import Image, ImageFilter\n"
            "c = np.load(sys.argv[1]); d = np.load(sys.argv[2])\n"
            "for ch in (0, 1):\n"
            "    sm = np.asarray(Image.fromarray(d[..., ch], 'L').filter(ImageFilter.BoxBlur(0.85)), dtype=np.int32) - 128\n"
            "    sm = np.where(np.abs(sm) <= 5, 0, np.round(sm / 10.0) * 10).astype(np.int32)\n"
            "    d[..., ch] = np.clip(sm + 128, 0, 255).astype(np.uint8)\n"
            "d[..., 2] = np.clip((d[..., 2].astype(np.int32) + 8) // 16 * 16, 0, 255).astype(np.uint8)\n"
            "d[..., 3] = np.clip((d[..., 3].astype(np.int32) + 8) // 16 * 16, 0, 255).astype(np.uint8)\n"
            "Image.fromarray(c, 'RGBA').save(sys.argv[3], 'WEBP', quality=83, method=6, alpha_quality=100, exact=True)\n"
            "Image.fromarray(d, 'RGBA').save(sys.argv[4], 'WEBP', lossless=True, exact=True, method=6)\n"
        )
        subprocess.run([str(pyenv_py), "-c", code, str(tmp_c), str(tmp_d), str(color_path), str(detail_path)], check=True)
        tmp_c.unlink(missing_ok=True)
        tmp_d.unlink(missing_ok=True)


def _downsample_and_sharpen_rgb(rgb_hi: np.ndarray, target_size: int) -> np.ndarray:
    """Downsample a 4096 RGB sRGB uint8 image to target_size with Lanczos + unsharp mask."""
    if rgb_hi.shape[0] == target_size and rgb_hi.shape[1] == target_size:
        return rgb_hi
    try:
        from PIL import Image, ImageFilter
        im = Image.fromarray(rgb_hi, "RGB").resize((target_size, target_size), Image.Resampling.LANCZOS)
        im = im.filter(ImageFilter.UnsharpMask(radius=0.85, percent=70, threshold=3))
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
            "im = im.filter(ImageFilter.UnsharpMask(radius=0.85, percent=70, threshold=3))\n"
            "np.save(sys.argv[2], np.asarray(im, dtype=np.uint8))\n"
        )
        subprocess.run([str(pyenv_py), "-c", code, str(tmp_in), str(tmp_out), str(target_size)], check=True)
        out = np.load(tmp_out)
        tmp_in.unlink(missing_ok=True)
        tmp_out.unlink(missing_ok=True)
        return out


# ---- Packed GLB writer matching guns-models/src/glb.rs and whole.rs ----

def _export_glb_material_name(mat) -> str:
    """Keep exact original game material name; for pure .blend recipes, map unknown names to 'plain'."""
    if mat is None:
        return "plain"
    if "_game_mat" in mat:
        return str(mat["_game_mat"])
    base = _strip_blender_suffix(mat.name).split(":", 1)[0]
    if _is_game_special_mat(base):
        return base
    return "plain"


def _blender_to_gltf_vec3(v) -> tuple[float, float, float]:
    # Inverse of glTF (x, y, z) -> Blender (x, -z, y)
    return (float(v[0]), float(v[2]), float(-v[1]))


def _extract_mesh_primitives(obj, uv_name: str, skip_keep_uv: bool = False,
                             forced_max_abs: float | None = None) -> tuple[float, list[dict]]:
    """Extract triangulated primitives from a Blender mesh in glTF local axes."""
    deps = bpy.context.evaluated_depsgraph_get()
    eval_obj = obj.evaluated_get(deps)
    mesh = eval_obj.to_mesh()
    mesh.calc_loop_triangles()

    uv_layer = mesh.uv_layers.get(uv_name) or mesh.uv_layers.active
    orig_uv_layer = next((l for l in mesh.uv_layers if l.name != "workshop_uv"), uv_layer)

    groups: dict[str, list] = {}
    group_order: list[str] = []

    for tri in mesh.loop_triangles:
        mi = tri.material_index
        mat = mesh.materials[mi] if mi < len(mesh.materials) else None
        exp_m = _export_glb_material_name(mat)
        if skip_keep_uv and _is_keep_uv_mat(exp_m):
            continue
        if exp_m not in groups:
            groups[exp_m] = []
            group_order.append(exp_m)
        groups[exp_m].append(tri)

    verts_co = [_blender_to_gltf_vec3(v.co) for v in mesh.vertices]
    max_abs = forced_max_abs if forced_max_abs is not None else 1e-6
    for x, y, z in verts_co:
        m = max(abs(x), abs(y), abs(z))
        if m > max_abs:
            max_abs = m

    prims_out = []
    for exp_m in group_order:
        tris = groups[exp_m]
        corner_map: dict[tuple, int] = {}
        pos_list = []
        nrm_list = []
        uv_list = []
        idx_list = []

        for tri in tris:
            mi = tri.material_index
            tmat = mesh.materials[mi] if mi < len(mesh.materials) else None
            use_orig = _is_keep_uv_mat(exp_m) or bool(tmat is not None and tmat.get("_keep_orig_uv"))
            use_uv = orig_uv_layer if use_orig else uv_layer
            for li in tri.loops:
                loop = mesh.loops[li]
                vi = loop.vertex_index
                px, py, pz = verts_co[vi]
                cn = mesh.corner_normals[li].vector if hasattr(mesh, "corner_normals") else loop.normal
                nx, ny, nz = _blender_to_gltf_vec3(cn)
                nl = math.sqrt(nx * nx + ny * ny + nz * nz)
                if nl > 1e-8:
                    nx, ny, nz = nx / nl, ny / nl, nz / nl
                else:
                    nx, ny, nz = 0.0, 1.0, 0.0
                if use_uv is not None:
                    u = float(use_uv.data[li].uv.x)
                    v = 1.0 - float(use_uv.data[li].uv.y)
                else:
                    u, v = 0.0, 0.0

                qp = (
                    int(round(px / max_abs * 32767.0)),
                    int(round(py / max_abs * 32767.0)),
                    int(round(pz / max_abs * 32767.0)),
                )
                qn = (
                    int(round(nx * 32767.0)),
                    int(round(ny * 32767.0)),
                    int(round(nz * 32767.0)),
                )
                # Deduplicate smooth shared vertices cleanly (~1.1 deg normal & 0.25 texel UV tolerance)
                # while keeping genuine sharp edges and UV seams split.
                qn_key = (int(round(nx * 50.0)), int(round(ny * 50.0)), int(round(nz * 50.0)))
                qu_key = (int(round(u * 3072.0)), int(round(v * 3072.0)))
                key = (qp, qn_key, qu_key)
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


def _read_verbatim_prim(raw_scene: dict, raw_body: bytes, pr: dict, orig_size: float,
                        target_size: float, mat_name: str) -> dict:
    """Copy a raw GLB primitive verbatim (rescaled to target_size), dropping _SEEN/_SECOND/_SHADE."""
    pos = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["POSITION"]) * (orig_size / target_size)
    nrm = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["NORMAL"])
    pos_i16 = np.clip(np.round(pos * 32767.0), -32767, 32767).astype("<i2")
    nrm_i16 = np.clip(np.round(nrm * 32767.0), -32767, 32767).astype("<i2")
    uv_f32 = None
    if "TEXCOORD_0" in pr["attributes"]:
        uv_f32 = read_glb_accessor(raw_scene, raw_body, pr["attributes"]["TEXCOORD_0"]).astype("<f4")
    idx_arr = None
    idx_ctype = 5123
    if "indices" in pr:
        idx_f = read_glb_accessor(raw_scene, raw_body, pr["indices"]).reshape(-1)
        if len(pos_i16) < 65535:
            idx_arr = idx_f.astype("<u2")
            idx_ctype = 5123
        else:
            idx_arr = idx_f.astype("<u4")
            idx_ctype = 5125
    return {
        "material": mat_name,
        "pos": pos_i16,
        "nrm": nrm_i16,
        "uv": uv_f32,
        "idx": idx_arr,
        "idx_ctype": idx_ctype,
    }


def write_packed_glb(out_path: Path, raw_scene: dict | None, raw_body: bytes,
                     baked_uv_names: set[str], keep_uv_names: set[str]):
    """Write a compact packed GLB preserving exact node hierarchy, transforms, pivots, extras,
    'whole' empty node, game material names, and exact screen/glass UVs while dropping
    _SEEN, _SECOND, _SHADE, and shadeFingerprint."""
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
                     minmax: tuple[list, list] | None = None, normalized: bool = False) -> int:
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv_idx = len(buffer_views)
        bv = {"buffer": 0, "byteOffset": len(bin_buf), "byteLength": len(raw_bytes)}
        if target is not None:
            bv["target"] = target
        buffer_views.append(bv)
        bin_buf.extend(raw_bytes)
        acc = {"bufferView": bv_idx, "componentType": ctype, "count": count, "type": shape}
        if normalized:
            acc["normalized"] = True
        if minmax is not None:
            acc["min"] = minmax[0]
            acc["max"] = minmax[1]
        acc_idx = len(accessors)
        accessors.append(acc)
        return acc_idx

    def emit_prim(pr: dict) -> dict:
        attrs = {
            "POSITION": add_accessor(pr["pos"].tobytes(), len(pr["pos"]), 5122, "VEC3", 34962,
                                     (pr["pos"].min(0).tolist(), pr["pos"].max(0).tolist())),
            "NORMAL": add_accessor(pr["nrm"].tobytes(), len(pr["nrm"]), 5122, "VEC3", 34962, normalized=True),
        }
        if pr["uv"] is not None:
            attrs["TEXCOORD_0"] = add_accessor(pr["uv"].tobytes(), len(pr["uv"]), 5126, "VEC2", 34962)
        out_pr = {"attributes": attrs, "material": get_mat_idx(pr["material"])}
        if pr["idx"] is not None:
            out_pr["indices"] = add_accessor(pr["idx"].tobytes(), len(pr["idx"]), pr["idx_ctype"], "SCALAR", 34963)
        return out_pr

    bl_by_name = {_strip_blender_suffix(o.name): o for o in bpy.data.objects if not o.name.startswith("_ws_")}

    if raw_scene is not None:
        orig_mats = [_strip_blender_suffix(m.get("name", "plain")) for m in raw_scene.get("materials", [])]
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
                orig_mesh = raw_scene["meshes"][orig_mi]
                orig_size = float(extras.get("size", 1.0))

                if nname in keep_uv_names or obj is None:
                    out_prims = []
                    for pr in orig_mesh["primitives"]:
                        mname = orig_mats[pr["material"]] if "material" in pr else "plain"
                        out_prims.append(emit_prim(_read_verbatim_prim(raw_scene, raw_body, pr, orig_size, orig_size, mname)))
                    new_node["mesh"] = len(meshes_out)
                    meshes_out.append({"name": nname, "primitives": out_prims})
                else:
                    # Mixed or pure bakeable mesh: copy any keep-UV primitives (screen_*, hud_glass, canopy_glass)
                    # verbatim from raw_scene while exporting updated UVs for bakeable primitives!
                    verbatim_raw = [
                        (pr, orig_mats[pr["material"]] if "material" in pr else "plain")
                        for pr in orig_mesh["primitives"]
                        if _is_keep_uv_mat(orig_mats[pr["material"]] if "material" in pr else "plain")
                    ]
                    size_m, baked_prims = _extract_mesh_primitives(
                        obj, "workshop_uv",
                        skip_keep_uv=bool(verbatim_raw),
                        forced_max_abs=orig_size if verbatim_raw else None,
                    )
                    extras["size"] = float(size_m)
                    out_prims = [emit_prim(pr) for pr in baked_prims]
                    for pr, mname in verbatim_raw:
                        out_prims.append(emit_prim(_read_verbatim_prim(raw_scene, raw_body, pr, orig_size, size_m, mname)))
                    new_node["mesh"] = len(meshes_out)
                    meshes_out.append({"name": nname, "primitives": out_prims})

            if extras:
                new_node["extras"] = extras
            nodes_out.append(new_node)
        root_nodes = raw_scene.get("scenes", [{"nodes": list(range(len(nodes_out)))}])[0]["nodes"]
    else:
        # Pure .blend export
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
            loc, rot, sca = obj.matrix_local.decompose()
            gl_t = _blender_to_gltf_vec3(loc)
            if any(abs(x) > 1e-6 for x in gl_t):
                new_node["translation"] = list(gl_t)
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
                new_node["mesh"] = len(meshes_out)
                meshes_out.append({"name": nname, "primitives": [emit_prim(pr) for pr in prims]})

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
        orig_uv = next((l.name for l in obj.data.uv_layers if l.name != "workshop_uv"), None)
        if orig_uv is None and ov.get("mapping", "orig_uv") == "orig_uv":
            continue

        img = bpy.data.images.load(str(img_path), check_existing=True)
        img.colorspace_settings.name = "sRGB"
        img.alpha_mode = "STRAIGHT"

        for si, mat in enumerate(list(obj.data.materials)):
            if mat is None:
                continue
            gmat = mat.get("_game_mat") or _strip_blender_suffix(mat.name)
            if _is_keep_uv_mat(gmat):
                continue
            if "only_recipe_prefix" in ov and not mat.name.startswith(ov["only_recipe_prefix"]):
                continue
            mat_copy = mat.copy()
            mat_copy.name = f"{mat.name}_ov_{ov['object']}"
            if "_game_mat" in mat:
                mat_copy["_game_mat"] = mat["_game_mat"]
            obj.data.materials[si] = mat_copy
            tree, bsdf, _ = _find_bsdf_and_output(mat_copy)
            if bsdf is None:
                continue
            nodes, links = tree.nodes, tree.links

            tex = nodes.new("ShaderNodeTexImage")
            tex.image = img
            tex.extension = "CLIP"
            if ov.get("mapping", "orig_uv") == "planar_box":
                tc = nodes.new("ShaderNodeTexCoord")
                sep = nodes.new("ShaderNodeSeparateXYZ")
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
            elif ov.get("mapping") == "orig_uv_rect":
                # Remap a top-left normalized [u0..u1, v0..v1] rectangle of original UVMap to [0..1]^2
                uv_node = nodes.new("ShaderNodeUVMap")
                uv_node.uv_map = orig_uv
                sep = nodes.new("ShaderNodeSeparateXYZ")
                links.new(uv_node.outputs["UV"], sep.inputs["Vector"])
                u0, u1 = ov["u_range"][0], ov["u_range"][1]
                # Convert top-left v0..v1 to Blender bottom-left v_bl = 1 - v
                v0_bl, v1_bl = 1.0 - ov["v_range"][1], 1.0 - ov["v_range"][0]
                mr_u = matlib._map_range(nodes, u0, u1, 0.0, 1.0, clamp=False)
                mr_v = matlib._map_range(nodes, v0_bl, v1_bl, 0.0, 1.0, clamp=False)
                links.new(sep.outputs["X"], mr_u.inputs["Value"])
                links.new(sep.outputs["Y"], mr_v.inputs["Value"])
                comb = nodes.new("ShaderNodeCombineXYZ")
                links.new(mr_u.outputs["Result"], comb.inputs["X"])
                links.new(mr_v.outputs["Result"], comb.inputs["Y"])
                links.new(comb.outputs["Vector"], tex.inputs["Vector"])
            else:
                uv_node = nodes.new("ShaderNodeUVMap")
                uv_node.uv_map = orig_uv
                links.new(uv_node.outputs["UV"], tex.inputs["Vector"])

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

            mix_r = matlib._mix_float(nodes, links)
            links.new(alpha_sock, matlib._sock(mix_r, "Factor", "FLOAT"))
            rg = bsdf.inputs["Roughness"]
            if rg.is_linked:
                links.new(rg.links[0].from_socket, matlib._sock(mix_r, "A", "FLOAT"))
            else:
                matlib._sock(mix_r, "A", "FLOAT").default_value = float(rg.default_value)
            matlib._sock(mix_r, "B", "FLOAT").default_value = float(ov.get("roughness", 0.58))
            links.new(matlib._out_sock(mix_r, "Result", "FLOAT"), rg)


# ---- Built-in presets for our cockpits ----

def _build_fighter_preset(in_path: Path) -> dict:
    """Workshop recipe map and crisp 4096 lettering overlays for the whole fighter cockpit (cockpit.glb)."""
    ov_dir = Path("/tmp/_ws_fighter_overlays")
    ov_dir.mkdir(parents=True, exist_ok=True)
    font_path = THIS_DIR.parent / "lettering/Overpass.ttf"
    pyenv_py = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"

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

# Kneeboard flight card (1024 x 1400): clean paper card with crisp Alaska flight data
kb = Image.new("RGBA", (1024, 1400), (226, 221, 206, 255))
d = ImageDraw.Draw(kb)
d.rectangle([0, 0, 1023, 1399], outline=(38, 41, 46, 255), width=36)
d.rectangle([36, 36, 987, 1363], outline=(58, 62, 66, 255), width=4)
# Leave clearance at top for the metal clipboard clip
d.rectangle([56, 132, 967, 252], fill=(28, 32, 38, 255))
d.text((512, 192), "ALASKA FLIGHT CARD", fill=(242, 238, 226, 255), font=fnt(58, "Bold"), anchor="mm")
y = 290
rows = [
    ("BASE TWR", "118.30"),
    ("APPROACH", "124.70"),
    ("TAC COM", "262.40"),
    ("GUARD", "243.00"),
    ("CRUISE", "300 KT"),
    ("PATTERN", "3500 FT"),
    ("BINGO", "2400 LB"),
]
for label, val in rows:
    d.line([(68, y + 82), (956, y + 82)], fill=(150, 145, 134, 255), width=4)
    d.text((84, y + 38), label, fill=(24, 28, 32, 255), font=fnt(48, "Bold"), anchor="lm")
    d.text((940, y + 38), val, fill=(18, 22, 28, 255), font=fnt(50, "Bold"), anchor="rm")
    y += 98
y += 28
d.rectangle([68, y, 956, y + 72], fill=(54, 60, 66, 255))
d.text((512, y + 36), "PRE-FLIGHT CHECKS", fill=(242, 238, 226, 255), font=fnt(42, "Bold"), anchor="mm")
y += 108
checks = [
    "1. MASTER ARM ... SAFE",
    "2. HUD .......... DAY AUTO",
    "3. OXYGEN ....... NORMAL",
    "4. CANOPY ....... LOCKED",
]
for line in checks:
    d.text((84, y), line, fill=(26, 30, 34, 255), font=fnt(40, "Bold"), anchor="lm")
    y += 66
# Rotate 90 deg CCW so header lies on left edge, matching cockpit_color.webp kneeboard UV orientation
kb.rotate(90, expand=True).save(out_dir / "kneeboard.png")

# Left HUD AoA indexer: slow / on-speed / fast (512 x 1024)
wl = Image.new("RGBA", (512, 1024), (0, 0, 0, 0))
dl = ImageDraw.Draw(wl)
dl.rounded_rectangle([64, 75, 448, 295], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.polygon([(148, 130), (364, 130), (256, 248)], outline=(235, 175, 45, 255), width=18)
dl.rounded_rectangle([64, 395, 448, 615], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.ellipse([182, 431, 330, 579], outline=(85, 220, 120, 255), width=22)
dl.rounded_rectangle([64, 715, 448, 935], radius=16, fill=(20, 22, 25, 255), outline=(68, 74, 80, 255), width=8)
dl.polygon([(256, 764), (364, 882), (148, 882)], outline=(228, 72, 48, 255), width=18)
wl.save(out_dir / "warn_l.png")
"""
    subprocess.run([str(pyenv_py), "-c", gen_code, str(ov_dir), str(font_path)], check=True)

    return {
        "original_color_texture": str(in_path.parent / f"{in_path.stem}_color.webp"),
        "seam_unwrap_objs": ["shell", "panel", "dials", "consoles", "own_seat", "own_legs", "stick", "lever", "copilot"],
        "default_by_material": {
            "plain": "paint_satin:#626a72,0.24",
            "skin": "paint_satin:#3c424a,0.28",
            "seat": "cloth_suit:#4b5643,0.28",
            "gear_handle": "metal_anodised:#2c3138,0.32",
        },
        "objects": {
            # Main instrument panel & viper_stack: classic FS 36231 gull-grey satin structural plate
            "panel": "paint_satin:#727a82,0.20",
            "viper_stack": "paint_satin:#6f7780,0.20",
            "side_consoles": "paint_satin:#6b737b,0.24",
            "consoles": "paint_satin:#656d75,0.24",
            "coaming": {
                "plain": "vinyl_coaming:#1e2125,0.26",
                "visor": "glass_screen:#041214,0.08",
            },
            "hud_frame": "metal_anodised:#2b3037,0.28",
            "icp": "paint_crinkle:#16191e,0.18",
            "canopy_bow": "paint_satin:#343a42,0.26",
            "canopy_sill": {
                # Matte/satin dark charcoal painted sill (avoids mirror-blue sky glare) with subtle edge wear
                "skin": "paint_satin:#2c3138,0.28",
                "plain": "paint_satin:#3f464e,0.24",
            },
            "stick": "rubber_grip:#1b1e22,0.32",
            "throttle": "rubber_grip:#1b1e22,0.32",
            "hand_stick": "skin_glove:#555f4a,0.26",
            "hand_throttle": "skin_glove:#555f4a,0.26",
            "forearm_stick": "cloth_suit:#4a5542,0.24",
            "forearm_throttle": "cloth_suit:#4a5542,0.24",
            "pilot_body": {
                "seat": "cloth_suit:#4a5542,0.24",
                "plain": "placard:#ded9cb,0.14",
            },
            "seat": {
                "plain": "paint_satin:#454c54,0.28",
                "seat": "cloth_seat:#3d463b,0.30",
            },
            "tub": "paint_satin:#4f565e,0.28",
            "aft_deck": "paint_satin:#4a5159,0.26",
            "warning_light_l": "paint_crinkle:#16191d,0.20",
            "warning_light_r": "paint_crinkle:#16191d,0.20",
            "undercarriage_handle": "metal_anodised:#2a2f36,0.28",
        },
        "face_rules": [
            # Instrument bezels & boxes on viper_stack, panel, consoles, side_consoles in crisp matte black crinkle
            {"object": "viper_stack", "orig_luma_below": 0.26, "recipe": "paint_crinkle:#16191e,0.18"},
            {"object": "viper_stack", "orig_luma_above": 0.50, "recipe": "plastic_hard:#e0dbd0,0.16"},
            {"object": "viper_stack", "orig_red": True, "recipe": "lamp:#a82218,0.18"},
            # Preserve exact printed labels on viper_stack (MASTER ARM, LASER ARM, HAND OFF, MODE, TGT SEP, SYS TEST, ALT FLAPS)
            {"object": "viper_stack", "orig_has_print": 0.08, "recipe": "decal:#1a1d22,0.16", "preserve_print": {"ao_strength": 0.14, "texel_boost": 2.4}},
            # Panel & side_consoles boxes, switches, bare metal toggles & red guards
            {"object": "panel", "orig_luma_below": 0.18, "recipe": "paint_crinkle:#16191e,0.20"},
            {"object": "panel", "orig_luma_above": 0.55, "recipe": "metal_bare:#c4cad0,0.24"},
            {"object": "side_consoles", "orig_luma_below": 0.24, "recipe": "paint_crinkle:#171a1f,0.22"},
            {"object": "side_consoles", "orig_luma_above": 0.62, "recipe": "metal_bare:#c4cad0,0.24"},
            {"object": "side_consoles", "orig_red": True, "recipe": "paint_gloss:#a82218,0.20"},
            {"object": "side_consoles", "orig_yellow": True, "recipe": "hazard:#e0b01c,0.24"},
            {"object": "consoles", "orig_luma_below": 0.20, "recipe": "paint_crinkle:#16191e,0.22"},
            {"object": "consoles", "orig_red": True, "recipe": "paint_gloss:#a82218,0.20"},
            {"object": "consoles", "orig_has_print": 0.09, "recipe": "decal:#202429,0.18", "preserve_print": {"ao_strength": 0.16, "texel_boost": 2.0}},
            # Coaming: unlit dark smoked eyebrow annunciators (symmetric, never neon red!)
            {"object": "coaming", "orig_slot": "plain", "orig_red": True, "recipe": "decal:#2c201b,0.16"},
            # ICP: ivory keys, preserve exact printed keypad letters (COM 1/2, IFF, LIST, A-A, A-G, 1..9, 0, SYM, BRT...)
            {"object": "icp", "orig_luma_above": 0.36, "recipe": "plastic_hard:#e0dbd0,0.16"},
            {"object": "icp", "orig_has_print": 0.08, "recipe": "decal:#e0dbd0,0.14", "preserve_print": {"ao_strength": 0.12, "texel_boost": 2.6}},
            # Warning light right: preserve exact printed RDY / AR / DISC faces
            {"object": "warning_light_r", "orig_has_print": 0.075, "recipe": "decal:#1a1d21,0.14", "preserve_print": {"ao_strength": 0.12, "texel_boost": 2.6}},
            # Stick & throttle: metal shaft/base & red weapon/trim buttons
            {"object": "stick", "orig_luma_above": 0.38, "recipe": "metal_bare:#b8bec4,0.26"},
            {"object": "stick", "orig_red": True, "recipe": "lamp:#c02218,0.16"},
            {"object": "throttle", "orig_luma_above": 0.38, "recipe": "metal_anodised:#3e454d,0.28"},
            {"object": "throttle", "orig_red": True, "recipe": "lamp:#c02218,0.16"},
            # Undercarriage handle: translucent ivory wheel grip (>0.7 linear red -> #f2eee2) & dark anodised shaft
            {"object": "undercarriage_handle", "orig_luma_above": 0.32, "recipe": "plastic_hard:#f2eee2,0.12"},
            # Seat: crisp yellow-and-black striped ejection handles & tan harness webbing
            {"object": "seat", "orig_yellow": True, "recipe": "hazard:#e2b21c,0.24"},
            {"object": "seat", "orig_slot": "plain", "gltf_box": [-0.20, -0.35, -0.45, 0.20, 0.05, -0.15], "recipe": "webbing:#8f8266,0.28"},
            # Canopy sill rubber seal lip & worn bare metal latch hardware
            {"object": "canopy_sill", "orig_luma_below": 0.16, "recipe": "rubber:#181b1e,0.28"},
            {"object": "canopy_sill", "orig_luma_above": 0.48, "recipe": "metal_bare:#aeb4bc,0.28"},
            # Tub yellow caution stripes & cast alloy structural ribs
            {"object": "tub", "orig_yellow": True, "recipe": "hazard:#e0b01c,0.26"},
            {"object": "tub", "orig_luma_above": 0.44, "recipe": "metal_cast:#6d747b,0.28"},
        ],
        "lettering_overlays": [
            {
                "object": "pilot_body",
                "only_recipe_prefix": "placard",
                "image": str(ov_dir / "kneeboard.png"),
                "mapping": "orig_uv_rect",
                "u_range": [0.0867, 0.1666],
                "v_range": [0.1285, 0.1848],
                "roughness": 0.72,
            },
            {
                "object": "warning_light_l",
                "image": str(ov_dir / "warn_l.png"),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [0.240, 0.210],
                "v_axis": "Z", "v_range": [-0.176, -0.082],
                "min_bl_normal": [0.0, 1.0, 0.0],
                "roughness": 0.30,
            },
        ],
    }


def _build_swift_preset(in_path: Path) -> dict:
    """Workshop recipe map for the jet trainer cockpit (swift_cockpit.glb).
    Preserves exact printed dial faces, attitude ball, compass rose, console switch plates,
    AND the runtime-stamped SWIFT / CIRCUIT placard + headrest region [0..0.25, 0.50..0.75]
    (guns-render/src/jets/placard.rs), while giving every surface real gull-grey satin paint,
    matte charcoal canopy arch, stitched black vinyl glareshield, crinkle bezels, rubber grips,
    hazard handles, and cloth flight suit."""
    return {
        "original_color_texture": str(in_path.parent / f"{in_path.stem}_color.webp"),
        # Leave [0..0.255, 0..1] free on the left so placard.rs stamping [0..0.25, 0.50..0.75] never hits any baked island!
        "pack_rect": [0.258, 0.996, 0.004, 0.996],
        "default_by_material": {
            "plain": "paint_satin:#6d757e,0.22",
            "visor": "glass_screen:#0a1c20,0.10",
            "light_red": "lamp:#c22218,0.16",
            "light_green": "lamp:#1c9e44,0.16",
            "light_white": "lamp:#e4b628,0.16",
        },
        "objects": {
            "tub": {
                # Dark glare-free satin charcoal canopy arch, side rails, and cockpit walls (matches T-38 ref!)
                "plain": "paint_satin:#323840,0.24",
                "visor": "glass_screen:#0c1e22,0.10",
            },
            "panel": "paint_satin:#707880,0.20",
            "dials": "paint_crinkle:#171a1f,0.18",
            "indexer": "paint_crinkle:#16191e,0.18",
            "consoles": "paint_satin:#5b636b,0.22",
            "own_legs": "cloth_suit:#4b5542,0.26",
            "forearm_stick": "cloth_suit:#4b5542,0.24",
            "forearm_throttle": "cloth_suit:#4b5542,0.24",
            "stick": "rubber_grip:#1b1e22,0.32",
            "lever_l": "metal_anodised:#343a42,0.28",
            "lever_r": "rubber_grip:#1c1f23,0.32",
            # Printed live instruments keep their exact original markings
            "live_ball": {"recipe": "decal:#304a68,0.14", "preserve_print": {"ao_strength": 0.10, "texel_boost": 2.4}},
            "live_compass": {"recipe": "decal:#181b1e,0.14", "preserve_print": {"ao_strength": 0.08, "texel_boost": 2.4}},
            # Instrument needles: dark crinkle center hub + crisp white pointers (via face_rules below)
            "live_speed": "paint_crinkle:#16191e,0.18",
            "live_height": "paint_crinkle:#16191e,0.18",
            "live_thousands": "paint_crinkle:#16191e,0.18",
            "live_climb": "paint_crinkle:#16191e,0.18",
            "live_fuel": "paint_crinkle:#16191e,0.18",
            "live_alpha": "paint_crinkle:#16191e,0.18",
            "live_load": "paint_crinkle:#16191e,0.18",
            "live_rpm_l": "paint_crinkle:#16191e,0.18",
            "live_rpm_r": "paint_crinkle:#16191e,0.18",
            "live_flaps": "paint_crinkle:#16191e,0.18",
        },
        "face_rules": [
            # Preserve exact printed main instrument panel dial faces & annunciator strip (2 mapped tris in panel!)
            {"object": "panel", "min_uv_span": 0.02, "orig_uv_rect": [0.0, 0.0, 0.52, 0.45],
             "recipe": "paint_satin:#707880,0.14", "preserve_print": {"ao_strength": 0.14, "brightness": 1.18, "texel_boost": 3.4}},
            # Preserve exact printed side console radio & switch plates (4 mapped tris in consoles!)
            {"object": "consoles", "min_uv_span": 0.02, "orig_uv_rect": [0.51, 0.0, 0.70, 0.49],
             "recipe": "decal:#1a1d21,0.16", "preserve_print": {"ao_strength": 0.14, "texel_boost": 3.0}},
            # Dark crinkle housings & silver metal fasteners/toggles on consoles and dials
            {"object": "consoles", "max_uv_span": 0.02, "orig_luma_below": 0.12, "recipe": "paint_crinkle:#171a1f,0.20"},
            {"object": "consoles", "max_uv_span": 0.02, "orig_luma_above": 0.35, "recipe": "metal_bare:#c0c6cc,0.24"},
            {"object": "consoles", "orig_red": True, "recipe": "paint_gloss:#b42218,0.20"},
            {"object": "dials", "orig_luma_above": 0.30, "recipe": "metal_bare:#bcc2c8,0.22"},
            {"object": "dials", "orig_red": True, "recipe": "paint_gloss:#b82218,0.20"},
            # Tub: general accent materials FIRST, then specific glareshield & placard overrides LAST so they win!
            {"object": "tub", "orig_slot": "plain", "orig_yellow": True, "recipe": "hazard:#e2b21c,0.24"},
            {"object": "tub", "orig_slot": "plain", "orig_red": True, "recipe": "paint_gloss:#b42218,0.20"},
            {"object": "tub", "orig_slot": "plain", "orig_olive": True, "recipe": "cloth_seat:#444f3d,0.28"},
            {"object": "tub", "orig_slot": "plain", "orig_luma_above": 0.72, "recipe": "metal_bare:#b4bac0,0.24"},
            # Deep anti-glare matte black rubber/vinyl glareshield hood above the panel (cuts bubble-canopy glare)
            {"object": "tub", "orig_slot": "plain", "gltf_box": [-0.52, -0.285, 0.44, 0.52, -0.01, 1.05],
             "recipe": "rubber:#121417,0.24"},
            # Keep exact original UVs on SWIFT / CIRCUIT placard & embossed SWIFT headrest (stamped by placard.rs!)
            {"object": "tub", "orig_slot": "plain", "orig_uv_rect": [0.0, 0.50, 0.255, 0.755], "min_uv_span": 0.01,
             "recipe": "decal:#1f2226,0.16", "keep_orig_uv": True},
            # Stick & levers: metal shafts, red buttons, ivory grips
            {"object": "stick", "orig_luma_above": 0.28, "recipe": "metal_bare:#b8bec4,0.26"},
            {"object": "stick", "orig_red": True, "recipe": "lamp:#c22218,0.18"},
            {"object": "lever_l", "orig_luma_above": 0.42, "recipe": "plastic_hard:#eae6d8,0.16"},
            {"object": "lever_r", "orig_luma_above": 0.42, "recipe": "metal_bare:#c0c6cc,0.24"},
            # Bright crisp ivory/white needle pointers on all live_* needle nodes
            {"object": "live_speed", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_height", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_thousands", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_climb", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_fuel", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_alpha", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_load", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_rpm_l", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_rpm_r", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_flaps", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
        ],
    }


def _build_heron_preset(in_path: Path) -> dict:
    """Workshop recipe map for the rescue helicopter cockpit (heron_cockpit.glb).
    Light/middle gull-grey instrument panel (no longer black-on-black!), crisp preserved printed dials,
    caution/warning annunciators, radio stacks, SAR card + Anchorage map, and stitched vinyl glareshield."""
    return {
        "original_color_texture": str(in_path.parent / f"{in_path.stem}_color.webp"),
        "seam_unwrap_objs": ["shell", "panel", "dials", "consoles", "own_seat", "own_legs", "stick", "lever", "copilot"],
        "default_by_material": {
            "plain": "paint_satin:#707880,0.24",
            "visor": "glass_screen:#081c18,0.10",
            "light_red": "lamp:#b82218,0.16",
            "light_green": "lamp:#1c8a3e,0.16",
            "light_white": "lamp:#eae4d2,0.16",
        },
        "objects": {
            "shell": {
                "plain": "paint_satin:#687078,0.26",
                "visor": "glass_screen:#081c18,0.10",
                "light_white": "lamp:#ebe6d6,0.16",
            },
            # Light/middle gull-grey instrument panel (replaces nearly-black panel!)
            "panel": {
                "plain": "paint_satin:#788088,0.22",
                "light_red": {"recipe": "lamp:#a82018,0.14", "preserve_print": {"ao_strength": 0.06, "texel_boost": 2.8}},
                "light_green": {"recipe": "lamp:#1c7a38,0.14", "preserve_print": {"ao_strength": 0.06, "texel_boost": 2.8}},
            },
            "dials": "paint_crinkle:#171a1f,0.20",
            "consoles": {
                "plain": "paint_satin:#6c747c,0.24",
                "light_white": "lamp:#ebe6d6,0.16",
            },
            "own_seat": "cloth_seat:#434b42,0.30",
            "own_legs": "cloth_suit:#4b5542,0.26",
            "stick": "rubber_grip:#1b1e22,0.32",
            "lever": "rubber_grip:#1b1e22,0.32",
            "copilot": {
                "plain": "cloth_suit:#4b5542,0.26",
                "visor": "glass_screen:#081616,0.10",
            },
            "live_ball_1": {"recipe": "decal:#2c4a68,0.14", "preserve_print": {"ao_strength": 0.10, "texel_boost": 2.6}},
            "live_compass_1": {"recipe": "decal:#181b1e,0.14", "preserve_print": {"ao_strength": 0.08, "texel_boost": 2.6}},
            # Moving dial needles: dark hub + crisp bright white pointer (via face_rules below)
            "live_speed_1": "paint_crinkle:#16191e,0.18",
            "live_height_1": "paint_crinkle:#16191e,0.18",
            "live_climb_1": "paint_crinkle:#16191e,0.18",
            "live_torque_1": "paint_crinkle:#16191e,0.18",
            "live_rotor_1": "paint_crinkle:#16191e,0.18",
            "live_radar_1": "paint_crinkle:#16191e,0.18",
        },
        "face_rules": [
            # Preserve exact printed 8 round dial faces inside 'dials' (top-left of heron_cockpit_color.webp: u<0.49, v<0.25)
            {"object": "dials", "orig_uv_rect": [0.0, 0.0, 0.49, 0.25], "min_uv_span": 0.005,
             "recipe": "decal:#181b1e,0.14", "preserve_print": {"ao_strength": 0.12, "texel_boost": 3.0}},
            # Preserve printed radio stacks & overhead/console switch plates (u<0.75, v in 0.25..0.50)
            {"object": "consoles", "orig_slot": "plain", "orig_uv_rect": [0.0, 0.25, 0.75, 0.50], "min_uv_span": 0.005,
             "recipe": "decal:#1c1f23,0.16", "preserve_print": {"ao_strength": 0.14, "texel_boost": 2.8}},
            # Preserve HERON SAR CARD & ANCHORAGE SEC map on kneeboard / legs / shell (u>0.75, v in 0.25..0.50)
            {"object": "*", "orig_slot": "plain", "orig_uv_rect": [0.75, 0.25, 1.0, 0.50], "min_uv_span": 0.005,
             "recipe": "placard:#ded9cb,0.14", "preserve_print": {"ao_strength": 0.10, "texel_boost": 3.2}},
            # MFD bezels & recessed dark instrument boxes on panel in crisp black crinkle (leaves gull-grey panel clean!)
            {"object": "panel", "orig_slot": "plain", "gltf_box": [-0.55, -0.70, 0.40, 1.76, -0.278, 0.92], "orig_luma_below": 0.14,
             "recipe": "paint_crinkle:#16191e,0.18"},
            {"object": "panel", "orig_slot": "plain", "orig_luma_above": 0.65, "recipe": "metal_bare:#c0c6cc,0.22"},
            # Glareshield / coaming hood across FULL pilot + copilot width (above Master Warn red buttons!)
            {"object": "panel", "orig_slot": "plain", "gltf_box": [-0.55, -0.278, 0.40, 1.76, -0.18, 0.92],
             "recipe": "vinyl_coaming:#1d2024,0.24"},
            # Master Warn / Master Caution red pushbuttons & hazard tabs kept crisp on top of glareshield lip
            {"object": "panel", "orig_slot": "plain", "orig_red": True, "recipe": "paint_gloss:#b82218,0.20"},
            {"object": "panel", "orig_slot": "plain", "orig_yellow": True, "recipe": "hazard:#e2b21c,0.24"},
            # Consoles: black crinkle switch boxes, silver toggle switches, red/yellow caps
            {"object": "consoles", "orig_slot": "plain", "max_uv_span": 0.005, "orig_luma_below": 0.15, "recipe": "paint_crinkle:#171a1f,0.22"},
            {"object": "consoles", "orig_slot": "plain", "max_uv_span": 0.005, "orig_luma_above": 0.58, "recipe": "metal_bare:#c0c6cc,0.22"},
            {"object": "consoles", "orig_slot": "plain", "orig_red": True, "recipe": "paint_gloss:#b82218,0.20"},
            {"object": "consoles", "orig_slot": "plain", "orig_yellow": True, "recipe": "paint_gloss:#e0aa1c,0.20"},
            # Shell: dark floor carpet, satin charcoal windscreen & door pillars, stitched vinyl glareshield, hazard markings
            {"object": "shell", "orig_slot": "plain", "gltf_box": [-0.60, -1.15, -3.5, 1.85, -0.82, 1.35], "recipe": "carpet:#2c3138,0.34"},
            {"object": "shell", "orig_slot": "plain", "gltf_box": [-0.60, -0.35, -0.25, 1.85, 0.40, 1.35], "orig_luma_below": 0.22, "recipe": "paint_satin:#2d3239,0.26"},
            {"object": "shell", "orig_slot": "plain", "gltf_box": [-0.55, -0.285, 0.38, 1.76, -0.195, 0.92], "recipe": "vinyl_coaming:#1d2024,0.24"},
            {"object": "shell", "orig_slot": "plain", "orig_yellow": True, "recipe": "hazard:#e2b21c,0.26"},
            # Cyclic stick & collective lever: metal shafts, rubber grips, red/yellow buttons, gloved hands
            {"object": "stick", "orig_olive": True, "recipe": "skin_glove:#555f4a,0.26"},
            {"object": "stick", "orig_luma_above": 0.36, "recipe": "metal_anodised:#3e454d,0.28"},
            {"object": "stick", "orig_red": True, "recipe": "lamp:#c22218,0.18"},
            {"object": "lever", "orig_olive": True, "recipe": "skin_glove:#555f4a,0.26"},
            {"object": "lever", "orig_luma_above": 0.36, "recipe": "metal_anodised:#3e454d,0.28"},
            {"object": "lever", "orig_yellow": True, "recipe": "hazard:#e2b21c,0.24"},
            # Own legs: dark boots + olive flight suit (SAR card preserved above!)
            {"object": "own_legs", "max_uv_span": 0.005, "orig_luma_below": 0.14, "recipe": "leather:#23201e,0.30"},
            # Copilot sits on left (glTF X in +0.94..+1.58): crisp off-white gloss helmet, grey seat frame, tan webbing
            {"object": "copilot", "orig_slot": "plain", "orig_luma_below": 0.16, "recipe": "paint_satin:#454c54,0.28"},
            {"object": "copilot", "orig_slot": "plain", "gltf_box": [0.95, -0.09, -0.45, 1.50, 0.22, 0.02], "recipe": "paint_gloss:#dedad0,0.18"},
            {"object": "own_seat", "orig_luma_below": 0.16, "recipe": "paint_satin:#424950,0.28"},
            {"object": "own_seat", "orig_luma_above": 0.42, "recipe": "webbing:#8f8266,0.28"},
            # Crisp white dial needles on all live_*_1 needle nodes
            {"object": "live_speed_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_height_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_climb_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_torque_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_rotor_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
            {"object": "live_radar_1", "orig_luma_above": 0.35, "recipe": "lettering:#f0ece0,0.12"},
        ],
    }


# ---- Main finish pipeline ----

def finish_model(
    in_path: Path,
    out_path: Path,
    size: int = 2048,
    lettering_size: int = 4096,
    samples: int = 8,
    threads: int = 12,
    recipes_path: Path | None = None,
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
    if preset == "fighter":
        recipe_cfg = _build_fighter_preset(in_path)
    elif preset == "swift":
        recipe_cfg = _build_swift_preset(in_path)
    elif preset == "heron":
        recipe_cfg = _build_heron_preset(in_path)

    if recipes_path is not None and recipes_path.is_file():
        recipe_cfg = json.loads(recipes_path.read_text())

    if recipe_cfg is not None:
        _apply_recipe_map(recipe_cfg, in_path)

    # Apply workshop material recipes to every matching material in the scene
    applied = matlib.apply_scene_recipes(cc0_dir=cc0)
    _configure_glass_and_screen_materials()
    print(f"[finish] applied {len(applied)} workshop recipes in {time.time() - t0:.1f}s")

    # Inject preserved original prints (dials, keys, annunciators, radio stacks)
    if recipe_cfg is not None:
        orig_p = recipe_cfg.get("original_color_texture")
        if orig_p:
            p = Path(orig_p)
            if not p.is_absolute():
                p = (in_path.parent / p).resolve()
            _inject_preserve_print(p)
        base_dir = recipes_path.parent if recipes_path is not None else in_path.parent
        _inject_lettering_overlays(recipe_cfg, base_dir)

    # Partition mesh objects into baked (has >=1 bakeable face) vs pure keep-UV (screen/glass/explicit)
    bake_objs = []
    keep_objs = []
    baked_names: set[str] = set()
    kept_names: set[str] = set()

    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        cname = _strip_blender_suffix(obj.name)
        mats = [m for m in obj.data.materials if m is not None]
        all_keep = bool(mats) and all(_is_keep_uv_mat(m.get("_game_mat") or m.name) for m in mats)
        if _is_keep_uv_node(cname, keep_set) or all_keep:
            keep_objs.append(obj)
            kept_names.add(cname)
        else:
            bake_objs.append(obj)
            baked_names.add(cname)

    if not bake_objs:
        raise RuntimeError("No opaque mesh objects found to bake!")

    # Hide pure glass objects from Cycles rays so sky light enters freely for AO
    hidden_glass = []
    for obj in keep_objs:
        cname = _strip_blender_suffix(obj.name)
        if "glass" in cname or any(_is_glass_mat(m.get("_game_mat") or m.name) for m in obj.data.materials if m):
            obj.hide_render = True
            hidden_glass.append(obj)

    # Build fresh non-overlapping UVs with >=4x foreground density
    t_uv = time.time()
    uv_margin_px = max(5, int(round(6 * (size / 2048.0))))
    pack_rect = tuple(recipe_cfg["pack_rect"]) if (recipe_cfg and "pack_rect" in recipe_cfg) else None
    seam_objs = set(recipe_cfg.get("seam_unwrap_objs", ())) if recipe_cfg else set()
    mm_per_px = build_uv_atlas(bake_objs, size, margin_px=uv_margin_px, pack_rect=pack_rect, seam_unwrap_objs=seam_objs)
    panel_mm = (
        mm_per_px.get("viper_stack")
        or mm_per_px.get("panel")
        or mm_per_px.get("coaming")
        or next(iter(mm_per_px.values()))
    )
    floor_mm = (
        mm_per_px.get("tub")
        or mm_per_px.get("shell")
        or mm_per_px.get("aft_deck")
        or mm_per_px.get("seat")
        or max(mm_per_px.values())
    )
    print(
        f"[finish] UV atlas packed in {time.time() - t_uv:.1f}s: "
        f"panel={panel_mm:.2f} mm/texel, background={floor_mm:.2f} mm/texel "
        f"(area ratio={(floor_mm / max(panel_mm, 1e-4)) ** 2:.1f}x)"
    )

    if save_blend is not None:
        save_blend.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.wm.save_as_mainfile(filepath=str(save_blend))
        print(f"[finish] saved prepared scene: {save_blend}")

    # Collect ONLY bakeable materials (never screen_* / hud_glass / canopy_glass / keep_orig_uv)
    bake_mats = []
    seen_mats = set()
    for obj in bake_objs:
        for mat in obj.data.materials:
            if mat is None or mat.name in seen_mats:
                continue
            if mat.get("_keep_orig_uv"):
                if mat.node_tree is not None:
                    mat.node_tree.nodes.active = None
                continue
            gmat = mat.get("_game_mat") or _strip_blender_suffix(mat.name)
            if _is_keep_uv_mat(gmat):
                continue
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

    # Identify objects that carry lettering / printed dials / placards / overlays for 4096 supersampling
    def _has_lettering(obj) -> bool:
        for mat in obj.data.materials:
            if mat is None:
                continue
            if mat.get("_preserve_print") or "_ov_" in mat.name:
                return True
            base = _strip_blender_suffix(mat.name).split(":", 1)[0]
            if base in ("lettering", "decal", "placard"):
                return True
        return False

    lettering_objs = [o for o in bake_objs if _has_lettering(o)]

    # 1. Bake Base Color at target size (2048), then supersample lettering/printed objects at 4096
    # and Lanczos+UnsharpMask composite them onto the 2048 map so lettering stays razor sharp in <3 min!
    t_b = time.time()
    _set_shader_ray_samples(bake_mats, ao_samples=2, bevel_samples=2)
    for m in bake_mats:
        _link_emit_channel(m, "Base Color")
    col_lin, col_mask = _bake_pass(
        bake_objs, bake_mats, size, size, "EMIT",
        samples=max(2, samples // 3),
        margin_px=0, is_float=True, colorspace="Linear Rec.709",
    )
    col_lin_rgb = _dilate_margin(col_lin[..., :3], col_mask, bake_margin, (0.04, 0.045, 0.05))
    col_rgb = np.clip(np.round(_linear_to_srgb_arr(col_lin_rgb) * 255.0), 0, 255).astype(np.uint8)

    if lettering_size > size and lettering_objs:
        let_lin, let_mask = _bake_pass(
            lettering_objs, bake_mats, lettering_size, lettering_size, "EMIT",
            samples=1, margin_px=0, is_float=True, colorspace="Linear Rec.709",
        )
        # 3px bleed at 4096 avoids dark border halos during Lanczos reduction
        let_dil = _dilate_margin(let_lin[..., :3], let_mask, 3, (0.04, 0.045, 0.05))
        let_hi = np.clip(np.round(_linear_to_srgb_arr(let_dil) * 255.0), 0, 255).astype(np.uint8)
        let_lo = _downsample_and_sharpen_rgb(let_hi, size)
        # Downsample coverage mask to target size (any 2x2 block with >=1 lettering pixel)
        f = lettering_size // size
        let_cov = let_mask.reshape(size, f, size, f).any(axis=(1, 3))
        col_rgb[let_cov] = let_lo[let_cov]
        # Re-dilate updated lettering edges into mip margin
        col_rgb = np.clip(
            np.round(_dilate_margin(col_rgb.astype(np.float32), col_mask, bake_margin, (48.0, 52.0, 56.0))),
            0, 255,
        ).astype(np.uint8)
    print(f"[finish] baked Base Color ({size}, {len(lettering_objs)} lettering objs @ {lettering_size}) in {time.time() - t_b:.1f}s", flush=True)

    # 2. Bake Roughness (R), Metallic (G), and micro-crevice AO (B) in ONE combined Cycles EMIT pass!
    t_b = time.time()
    _set_shader_ray_samples(bake_mats, ao_samples=2, bevel_samples=2)
    for m in bake_mats:
        _link_emit_channel(m, "RMA", ao_samples=3)
    rma, rma_mask = _bake_pass(
        bake_objs, bake_mats, size, size, "EMIT",
        samples=max(2, samples // 3),
        margin_px=0, is_float=True, colorspace="Non-Color",
    )
    rma_dil = _dilate_margin(rma[..., :3], rma_mask, bake_margin, (0.62, 0.0, 0.88))
    rgh_u8 = np.clip(np.round(rma_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)
    met_u8 = np.clip(np.round(rma_dil[..., 1] * 255.0), 0, 255).astype(np.uint8)
    ao_u8 = np.clip(np.round(rma_dil[..., 2] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Roughness+Metallic+AO ({size}) in {time.time() - t_b:.1f}s", flush=True)

    # 3. Restore Principled BSDF and bake Tangent-Space Normal (OpenGL +X +Y +Z) -> detail R, G
    t_b = time.time()
    _set_shader_ray_samples(bake_mats, ao_samples=2, bevel_samples=3)
    for m in bake_mats:
        _restore_bsdf_output(m)
    nrm, nrm_mask = _bake_pass(
        bake_objs, bake_mats, size, size, "NORMAL",
        samples=max(2, samples // 3),
        margin_px=0, is_float=True, colorspace="Non-Color",
    )
    nrm_dil = _dilate_margin(nrm[..., :2], nrm_mask, bake_margin, (0.5, 0.5))
    nx_u8 = np.clip(np.round(nrm_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)
    ny_u8 = np.clip(np.round(nrm_dil[..., 1] * 255.0), 0, 255).astype(np.uint8)
    print(f"[finish] baked Tangent Normal ({size}) in {time.time() - t_b:.1f}s", flush=True)

    color_rgba = np.dstack([col_rgb, rgh_u8])
    detail_rgba = np.dstack([nx_u8, ny_u8, ao_u8, met_u8])

    for obj in hidden_glass:
        obj.hide_render = False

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
    p.add_argument("--samples", type=int, default=8)
    p.add_argument("--threads", type=int, default=12)
    p.add_argument("--recipes", type=Path, default=None)
    p.add_argument("--preset", type=str, default=None, choices=("fighter", "swift", "heron"))
    p.add_argument("--keep-uvs", type=str, default="")
    p.add_argument("--cc0", type=Path, default=None)
    p.add_argument("--margin", type=int, default=10)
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
        preset=args.preset,
        keep_uvs=keep,
        cc0_dir=args.cc0.resolve() if args.cc0 else None,
        margin_px=args.margin,
        save_blend=args.save_blend.resolve() if args.save_blend else None,
    )


if __name__ == "__main__":
    main(sys.argv[1:])
