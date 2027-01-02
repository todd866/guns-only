#!/usr/bin/env python3
"""Build, preview (`--look`), bake, and export (`--export`) the Kodiak pickup exterior body.

Reads `tools/workshop/layouts/pickup_body.toml`, assembles all curved exterior parts from
`tools/workshop/parts/body/`, applies workshop surface recipes from `tools/workshop/materials.py`,
stamps crisp 2D overlays (Alaska license plate & rescue case stencil), packs a unified UV atlas,
bakes single-mask `_color.webp` + `_detail.webp`, and writes 4 shared-UV quantized GLB LODs:
  - core/assets/models/pickup_body_lod0.glb  (Mac close, <= 90,000 tris)
  - core/assets/models/pickup_body_tv.glb    (TV close,  <= 40,000 tris)
  - core/assets/models/pickup_body_lod1.glb  (25 m mid,  <= 8,000 tris)
  - core/assets/models/pickup_body_lod2.glb  (80 m far,  <= 1,500 tris)

Usage (from repository root):
    python3 tools/workshop/parts/body/build_body.py --look
    python3 tools/workshop/parts/body/build_body.py --export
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
LAYOUT_PATH = WORKSHOP / "layouts/pickup_body.toml"
OUT_SHOP = ROOT / "core/target/truck/shop"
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
        "blender", "-b", "--factory-startup", "-t", str(threads),
        "--python-exit-code", "1", "--python", str(Path(__file__).resolve()),
        "--", *sys.argv[1:],
    ]
    raise SystemExit(subprocess.run(cmd, cwd=ROOT).returncode)


# ---- Inside Blender 5.2 ----
import bpy
import numpy as np
from mathutils import Vector

if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))
if str(WORKSHOP) not in sys.path:
    sys.path.insert(0, str(WORKSHOP))

from tools.workshop.parts.body.surface import c2b, v_c2b
from tools.workshop.parts.body.shell import build_body_shell
from tools.workshop.parts.body.glass_interior import build_cab_glass, build_cab_interior, build_window_seals
from tools.workshop.parts.body.front_rear import build_front_and_rear
from tools.workshop.parts.body.bed_cargo import build_bed_and_cargo
from tools.workshop.parts.body.trim_chassis import build_mirrors_and_antenna, build_underbody, build_wipers
from tools.workshop.parts.body.wheel import build_brake_caliper, build_truck_wheel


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


def _setup_special_materials(paint_hex: str = "#1a5274", for_bake: bool = False) -> None:
    """Configure PBR Cycles shaders on our game-special material names (`skin`, `tyre`, `light_*`,
    `canopy_glass`, `hud_glass`, `visor`) so both `--look` studio renders AND Cycles bakes look crisp!

    When `for_bake=True`, `skin` is baked in clean neutral silver-white (`#e6eaee`) with subtle
    micro-grain & edge AO so the runtime `car.wgsl` shader can multiply `skin` by ANY chosen
    player colour (`Body.tint`) with zero colour-cast loss!
    """
    import materials as matlib  # noqa: E402

    # First apply workshop CC0 recipes to all standard recipe-named materials!
    matlib.apply_scene_recipes(cc0_dir=matlib.CC0_DEFAULT)

    def set_bsdf(mat_name: str, rgba: tuple[float, float, float, float], rough: float, metal: float = 0.0,
                 coat: float = 0.0, coat_rough: float = 0.06, emit: tuple[float, float, float] | None = None,
                 emit_str: float = 0.0):
        m = bpy.data.materials.get(mat_name)
        if m is None:
            return
        m.use_nodes = True
        nodes = m.node_tree.nodes
        links = m.node_tree.links
        nodes.clear()
        out = nodes.new("ShaderNodeOutputMaterial")
        bsdf = nodes.new("ShaderNodeBsdfPrincipled")
        links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

        # Add gentle spatial AO & micro-variation for realism!
        ao = nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 12
        ao.inputs["Distance"].default_value = 0.08
        texc = nodes.new("ShaderNodeTexCoord")
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 28.0
        noise.inputs["Detail"].default_value = 4.0
        links.new(texc.outputs["Object"], noise.inputs["Vector"])

        mix_c = nodes.new("ShaderNodeMix")
        mix_c.data_type = "RGBA"
        c0 = tuple(max(0.0, c * 0.94) for c in rgba[:3]) + (1.0,)
        c1 = tuple(min(1.0, c * 1.04) for c in rgba[:3]) + (1.0,)
        mix_c.inputs["A"].default_value = c0
        mix_c.inputs["B"].default_value = c1
        links.new(noise.outputs["Fac"], mix_c.inputs["Factor"])

        ao_mix = nodes.new("ShaderNodeMix")
        ao_mix.data_type = "RGBA"
        ao_mix.blend_type = "MULTIPLY"
        ao_mix.inputs["Factor"].default_value = 0.25 if mat_name == "skin" else 0.35
        links.new(mix_c.outputs["Result"], ao_mix.inputs["A"])
        links.new(ao.outputs["Color"], ao_mix.inputs["B"])
        links.new(ao_mix.outputs["Result"], bsdf.inputs["Base Color"])

        bsdf.inputs["Roughness"].default_value = rough
        bsdf.inputs["Metallic"].default_value = metal
        if "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = coat
            bsdf.inputs["Coat Roughness"].default_value = coat_rough
        if emit is not None and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emit, 1.0)
            bsdf.inputs["Emission Strength"].default_value = emit_str

    # Paint hex -> linear for preview vs neutral bright metallic base for runtime tinting!
    if for_bake:
        skin_rgb = (0.88, 0.89, 0.90, 1.0)
    else:
        skin_rgb = (0.016, 0.104, 0.178, 1.0)
    set_bsdf("skin", skin_rgb, rough=0.22, metal=0.28, coat=1.0, coat_rough=0.045)
    set_bsdf("tyre", (0.018, 0.019, 0.021, 1.0), rough=0.84, metal=0.0)
    set_bsdf("light_red", (0.48, 0.010, 0.008, 1.0), rough=0.12, metal=0.18, coat=0.95, emit=(0.85, 0.02, 0.01), emit_str=0.35)
    set_bsdf("light_white", (0.76, 0.79, 0.82, 1.0), rough=0.08, metal=0.72, coat=0.85, emit=(0.95, 0.92, 0.85), emit_str=0.20)
    set_bsdf("light_green", (0.76, 0.20, 0.012, 1.0), rough=0.14, metal=0.22, coat=0.85, emit=(0.95, 0.35, 0.02), emit_str=0.25)
    set_bsdf("visor", (0.80, 0.84, 0.88, 1.0), rough=0.03, metal=0.98)

    # Preview transparent tinted glass & clear polycarbonate covers
    for gname, tint, refl in (("canopy_glass", (0.48, 0.56, 0.60), 0.14), ("hud_glass", (0.94, 0.96, 0.97), 0.08)):
        m = bpy.data.materials.get(gname)
        if m is None:
            continue
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        nodes.clear()
        out = nodes.new("ShaderNodeOutputMaterial")
        transp = nodes.new("ShaderNodeBsdfTransparent")
        transp.inputs["Color"].default_value = (*tint, 1.0)
        gloss = nodes.new("ShaderNodeBsdfGlossy")
        gloss.inputs["Color"].default_value = (0.96, 0.98, 1.0, 1.0)
        gloss.inputs["Roughness"].default_value = 0.025
        lw = nodes.new("ShaderNodeLayerWeight")
        lw.inputs["Blend"].default_value = refl
        mix = nodes.new("ShaderNodeMixShader")
        links.new(lw.outputs["Facing"], mix.inputs["Fac"])
        links.new(transp.outputs["BSDF"], mix.inputs[1])
        links.new(gloss.outputs["BSDF"], mix.inputs[2])
        links.new(mix.outputs["Shader"], out.inputs["Surface"])


def assemble_pickup(layout_path: Path, lod: str = "full") -> dict[str, Any]:
    """Build the entire Kodiak pickup scene in Blender 5.2 from `pickup_body.toml`."""
    cfg = tomllib.loads(layout_path.read_text())
    bpy.ops.wm.read_factory_settings(use_empty=True)
    col = bpy.data.collections.new("KodiakBody")
    bpy.context.scene.collection.children.link(col)

    objs: list[bpy.types.Object] = []
    objs.extend(build_body_shell(lod=lod, collection=col))
    objs.append(build_cab_glass(lod=lod, collection=col))
    objs.append(build_window_seals(lod=lod, collection=col))
    objs.extend(build_cab_interior(lod=lod, collection=col))
    objs.extend(build_front_and_rear(lod=lod, collection=col))
    objs.extend(build_bed_and_cargo(lod=lod, collection=col))
    objs.extend(build_mirrors_and_antenna(lod=lod, collection=col))
    objs.extend(build_wipers(lod=lod, collection=col))
    objs.append(build_underbody(lod=lod, collection=col))

    # Build all 4 wheels + 2 steered front brake caliper knuckles
    w_rad = cfg["meta"]["tyre_radius_mm"] / 1000.0
    w_wid = cfg["meta"]["tyre_width_mm"] / 1000.0
    r_rad = cfg["meta"]["rim_radius_mm"] / 1000.0
    for wkey, wspec in cfg["wheels"].items():
        hub = tuple(v / 1000.0 for v in wspec["at_mm"])
        side = int(wspec["side"])
        objs.append(build_truck_wheel(wspec["node"], hub, side, w_rad, w_wid, r_rad, lod=lod, collection=col))
        is_front = bool(wspec["knuckle"])
        cal_name = wspec["knuckle"] if is_front else f"caliper_{wkey}"
        objs.append(build_brake_caliper(cal_name, hub, side, r_rad, w_wid, is_front=is_front, lod=lod, collection=col))

    # Add locators as Blender Empties so `guns-models` reads them into `Model::locators`
    for lname, pos_mm in cfg.get("locators", {}).items():
        emp = bpy.data.objects.new(lname, None)
        emp.empty_display_size = 0.05
        emp.location = v_c2b(*(v / 1000.0 for v in pos_mm))
        col.objects.link(emp)

    tris = count_tris(objs)
    print(f"[pickup_body] assembled lod={lod}: {len(objs)} meshes, {tris:,} triangles")
    return {"cfg": cfg, "objects": objs, "tris": tris}


def _consolidate_for_export() -> None:
    """Group static exterior parts into clean UV-priority nodes while preserving animated nodes & glass."""
    moving_keep = {
        "wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr",
        "knuckle_fl", "knuckle_fr",
        "wiper_l", "wiper_r",
        "steering_wheel",
        "cab_interior",
        "cab_glass",
    }
    static_groups: dict[str, list[bpy.types.Object]] = {}
    glass_objs: list[bpy.types.Object] = []
    lens_objs: list[bpy.types.Object] = []

    for o in list(bpy.data.objects):
        if o.type != "MESH":
            continue
        node = str(o.get("ws_glb_node", o.name))
        if node == "cab_glass":
            glass_objs.append(o)
        elif node in ("lamp_lenses", "trim_lenses"):
            lens_objs.append(o)
        elif node in moving_keep:
            _apply_modifiers(o)
            o.name = node
            o.data.name = node
            for k in ("ws_glb_node", "ws_role", "size_m"):
                if k in o:
                    del o[k]
        else:
            # Group into clean semantic UV tiers so tailgate/lamps/cargo get hero texel density!
            if node in ("body_shell", "front_rear"):
                grp = "panel_body"
            elif node in ("bed_cargo", "trim_ext", "cab_seals"):
                grp = "dash_trim"
            else:
                grp = "floor_chassis"
            static_groups.setdefault(grp, []).append(o)

    for grp, members in sorted(static_groups.items()):
        _join_objs(members, grp)
    if glass_objs:
        _join_objs(glass_objs, "cab_glass")
    if lens_objs:
        _join_objs(lens_objs, "lamp_lenses")


def _generate_plate_and_stencil_overlays(ov_dir: Path) -> tuple[Path, Path]:
    """Generate crisp 2D Alaska license plate ('ALASKA / AK 907') and rescue-case lid stencil PNGs."""
    ov_dir.mkdir(parents=True, exist_ok=True)
    plate_png = ov_dir / "alaska_plate.png"
    stencil_png = ov_dir / "rescue_stencil.png"
    code = r"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

out_dir = Path(sys.argv[1])
font_bold = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
def fnt(sz):
    return ImageFont.truetype(font_bold, sz) if Path(font_bold).exists() else ImageFont.load_default()

# 1. Golden-yellow Alaska license plate ("ALASKA" header, mountain ridge, "AK 907")
im = Image.new("RGBA", (640, 320), (235, 178, 34, 255))
dr = ImageDraw.Draw(im)
# Navy border & inner embossed rim
dr.rounded_rectangle([8, 8, 631, 311], radius=22, outline=(18, 42, 82, 255), width=12)
# Subtle blue mountain silhouette along lower background
dr.polygon([(20, 290), (140, 210), (220, 248), (330, 175), (430, 238), (520, 195), (620, 290)], fill=(214, 156, 26, 255))
# Header "ALASKA"
dr.text((320, 56), "ALASKA", fill=(16, 38, 76, 255), font=fnt(48), anchor="mm")
# Bold stamped fleet code "AK  907"
dr.text((320, 178), "AK  907", fill=(14, 34, 72, 255), font=fnt(132), anchor="mm")
# Small footer text
dr.text((320, 272), "THE LAST FRONTIER", fill=(18, 42, 82, 255), font=fnt(24), anchor="mm")
# Corner mounting bolt holes
for bx, by in ((66, 48), (574, 48), (66, 272), (574, 272)):
    dr.ellipse([bx - 12, by - 12, bx + 12, by + 12], fill=(42, 46, 52, 255), outline=(140, 146, 154, 255), width=3)
im.save(out_dir / "alaska_plate.png")

# 2. Rescue case top lid stencil ("RESCUE KIT" + crisp white cross on forest green badge)
st = Image.new("RGBA", (512, 600), (20, 108, 62, 255))
ds = ImageDraw.Draw(st)
ds.rounded_rectangle([14, 14, 497, 585], radius=24, outline=(232, 228, 216, 255), width=10)
# First-aid cross centered in upper half
ds.rectangle([212, 76, 300, 356], fill=(238, 234, 222, 255))
ds.rectangle([116, 172, 396, 260], fill=(238, 234, 222, 255))
# Stencil legend below cross
ds.text((256, 438), "RESCUE", fill=(238, 234, 222, 255), font=fnt(80), anchor="mm")
ds.text((256, 524), "ALASKA AIRFIELD", fill=(214, 226, 216, 255), font=fnt(36), anchor="mm")
st.save(out_dir / "rescue_stencil.png")
"""
    subprocess.run([_pyenv_python(), "-c", code, str(ov_dir)], check=True)
    return plate_png, stencil_png


def _apply_2d_overlays(plate_png: Path, stencil_png: Path) -> None:
    """Project crisp 2D license plate and rescue-case stencil onto their exact mesh faces before baking."""
    import finish as fin_mod  # noqa: E402

    cfg = {
        "lettering_overlays": [
            # Rear Alaska license plate (car X: -0.16..+0.16 -> Bl X: +0.16..-0.16; car Y: 0.467..0.623 -> Bl Z)
            {
                "object": "panel_body",
                "image": str(plate_png),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [0.159, -0.159],
                "v_axis": "Z", "v_range": [0.467, 0.623],
                "min_bl_normal": [0.0, 1.0, 0.0],
                "roughness": 0.24,
            },
            # Front Alaska license plate (facing -Y_bl / +Z_car; car Y: 0.468..0.622 -> Bl Z)
            {
                "object": "panel_body",
                "image": str(plate_png),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [-0.157, 0.157],
                "v_axis": "Z", "v_range": [0.468, 0.622],
                "min_bl_normal": [0.0, -1.0, 0.0],
                "roughness": 0.24,
            },
            # Rescue case top stencil (car X: -0.155..+0.155 -> Bl X: +0.155..-0.155; car Z: -2.17..-1.81 -> Bl Y: +2.17..+1.81)
            {
                "object": "dash_trim",
                "image": str(stencil_png),
                "mapping": "planar_box",
                "u_axis": "X", "u_range": [0.155, -0.155],
                "v_axis": "Y", "v_range": [1.808, 2.172],
                "min_bl_normal": [0.0, 0.0, 1.0],
                "roughness": 0.42,
            },
        ]
    }
    fin_mod._inject_lettering_overlays(cfg, plate_png.parent)


def _write_compact_glb(out_path: Path, baked_names: set[str], kept_names: set[str]) -> None:
    """Write a compact glTF 2.0 binary matching `guns-models/src/glb.rs`:
    - POSITION: signed i16 scaled by `node.extras.size` (6 B/vtx)
    - NORMAL:   signed i8 (3 B/vtx, padded to 4-byte aligned buffer view)
    - TEXCOORD_0: unsigned u16 normalized 0..1 (4 B/vtx)
    - INDICES:  u16 (or u32 if >= 65535 verts)
    Saves ~35% file size compared to f32 UVs + i16 normals with identical visual fidelity.
    """
    import finish as fin_mod  # noqa: E402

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

    def add_acc(raw_bytes: bytes, count: int, ctype: int, shape: str, target: int | None = None,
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
        accessors.append(acc)
        return len(accessors) - 1

    def _restore_special_material_names(obj: bpy.types.Object) -> None:
        """Unwrap `_ws_ov_` / `_ov_` overlay material names created by `_inject_lettering_overlays`
        so game-special slots (`skin`, `light_red`, `light_white`, `light_green`, `visor`, `tyre`,
        `canopy_glass`, `hud_glass`) ALWAYS export under their exact GLB material name!
        """
        specials = ("canopy_glass", "hud_glass", "light_red", "light_white", "light_green", "visor", "tyre", "skin")
        for m in obj.data.materials:
            if m is None:
                continue
            for sp in specials:
                # Match exact name, `sp.001`, or `<sp>_ov_0` / `_ws_ov_..._<sp>`
                base = m.name.split("_ov_", 1)[0].split(".", 1)[0]
                if base == sp or m.name.endswith(f"_{sp}"):
                    m.name = sp
                    break

    objs = [o for o in bpy.data.objects if o.type in ("MESH", "EMPTY") and not o.name.startswith("_ws_")]
    for o in objs:
        if o.type == "MESH":
            _restore_special_material_names(o)
    obj_to_idx = {o: i for i, o in enumerate(objs)}
    root_nodes = []
    for i, obj in enumerate(objs):
        nname = fin_mod._strip_blender_suffix(obj.name)
        new_node: dict = {"name": nname}
        if obj.parent is None or obj.parent not in obj_to_idx:
            root_nodes.append(i)
        children = [obj_to_idx[c] for c in obj.children if c in obj_to_idx]
        if children:
            new_node["children"] = children
        loc, rot, sca = obj.matrix_local.decompose()
        gl_t = fin_mod._blender_to_gltf_vec3(loc)
        if any(abs(x) > 1e-6 for x in gl_t):
            new_node["translation"] = list(gl_t)
        gl_r = [float(rot.x), float(rot.z), float(-rot.y), float(rot.w)]
        if abs(gl_r[0]) > 1e-6 or abs(gl_r[1]) > 1e-6 or abs(gl_r[2]) > 1e-6 or abs(gl_r[3] - 1.0) > 1e-6:
            new_node["rotation"] = gl_r
        gl_s = [float(sca.x), float(sca.z), float(sca.y)]
        if any(abs(x - 1.0) > 1e-6 for x in gl_s):
            new_node["scale"] = gl_s

        extras: dict[str, Any] = {}
        if obj.type == "MESH":
            uv_name = "workshop_uv" if nname in baked_names else (obj.data.uv_layers.active.name if obj.data.uv_layers.active else "workshop_uv")
            size_m, prims = fin_mod._extract_mesh_primitives(obj, uv_name)
            extras["size"] = float(size_m)
            out_prims = []
            for pr in prims:
                pos = pr["pos"]
                # Re-quantize normal i16 -> i8 (-127..127) and uv f32 -> u16 (0..65535)
                nrm_i8 = np.clip(np.round(pr["nrm"].astype(np.float32) / 32767.0 * 127.0), -127, 127).astype("<i1")
                uv_u16 = np.clip(np.round(np.clip(pr["uv"], 0.0, 1.0) * 65535.0), 0, 65535).astype("<u2")
                attrs = {
                    "POSITION": add_acc(pos.tobytes(), len(pos), 5122, "VEC3", 34962,
                                        (pos.min(0).tolist(), pos.max(0).tolist())),
                    "NORMAL": add_acc(nrm_i8.tobytes(), len(nrm_i8), 5120, "VEC3", 34962),
                    "TEXCOORD_0": add_acc(uv_u16.tobytes(), len(uv_u16), 5123, "VEC2", 34962),
                }
                out_prims.append({
                    "attributes": attrs,
                    "indices": add_acc(pr["idx"].tobytes(), len(pr["idx"]), pr["idx_ctype"], "SCALAR", 34963),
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
        "asset": {"version": "2.0", "generator": "guns-only workshop/body/build_body.py"},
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


def _export_lod_from_uv_blend(uv_blend: Path, out_glb: Path, target_tris: int, decimate_wheels: bool = False) -> int:
    """Export a clean decimated LOD sharing the exact same UV atlas & WebP textures."""
    import finish as fin_mod  # noqa: E402

    bpy.ops.wm.open_mainfile(filepath=str(uv_blend))
    meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.startswith("_ws_")]
    before = count_tris(meshes)
    if before > target_tris:
        # Never crush glass or tiny wipers; decimate heavy chassis/wheels/trim aggressively for far LODs
        keep_exact = {"cab_glass", "lamp_lenses", "wiper_l", "wiper_r"}
        if not decimate_wheels:
            keep_exact |= {"knuckle_fl", "knuckle_fr", "steering_wheel"}
        # For far 80m LOD (<= 1500 tris), drop interior & tiny knuckles/wipers/clear covers AND tiny sub-22cm
        # disconnected islands (tread lugs, lug nuts, lettering, tiny clips) so decimation preserves the silhouette!
        if target_tris <= 2000:
            import bmesh
            for drop_name in ("cab_interior", "steering_wheel", "knuckle_fl", "knuckle_fr", "wiper_l", "wiper_r", "floor_chassis", "lamp_lenses"):
                obj = bpy.data.objects.get(drop_name)
                if obj is not None:
                    bpy.data.objects.remove(obj, do_unlink=True)
            meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.startswith("_ws_")]
            for o in meshes:
                bm = bmesh.new()
                bm.from_mesh(o.data)
                bm.verts.ensure_lookup_table()
                visited: set[int] = set()
                drop_verts: list[bmesh.types.BMVert] = []
                min_diag = 0.34 if "wheel" in o.name.lower() else 0.24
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
                    if diag < min_diag:
                        drop_verts.extend(comp)
                if drop_verts and len(drop_verts) < len(bm.verts):
                    bmesh.ops.delete(bm, geom=drop_verts, context="VERTS")
                    bm.to_mesh(o.data)
                    o.data.update()
                bm.free()
            keep_exact = set()

        decimatable = [o for o in meshes if o.name not in keep_exact and len(o.data.polygons) > 60]
        dec_tris = count_tris(decimatable)
        fixed_tris = count_tris(meshes) - dec_tris
        base_ratio = max(0.012, min(0.95, (target_tris - fixed_tris) / max(1, dec_tris)))
        for o in decimatable:
            low = o.name.lower()
            if "panel_body" in low:
                # Keep full curved door/tailgate/lamp geometry intact on BOTH Mac (lod0) and TV close LODs
                # so shut-line support loops never collapse into pillow-shading!
                if target_tris >= 24000:
                    continue
                r = min(0.95, base_ratio * 1.40)
            elif "wheel" in low:
                r = min(0.92, base_ratio * (0.45 if target_tris <= 2000 else (0.78 if decimate_wheels else 0.85)))
            elif "floor_chassis" in low or "cab_interior" in low:
                r = min(0.80, base_ratio * 0.42)
            else:
                r = base_ratio
            mod = o.modifiers.new("DecimateLOD", "DECIMATE")
            mod.decimate_type = "COLLAPSE"
            mod.ratio = max(0.010, r)
            mod.use_collapse_triangulate = True
            if target_tris > 2000:
                mod.delimit = {"UV", "MATERIAL"}
            else:
                mod.delimit = set()
            _apply_modifiers(o)

    # Second pass clamp if still over budget (never collapse panel_body on Mac/TV close LODs!)
    after = count_tris(meshes)
    if after > target_tris:
        scale_f = (target_tris * 0.88) / max(1, after)
        for o in meshes:
            if target_tris >= 24000 and "panel_body" in o.name.lower():
                continue
            if len(o.data.polygons) > 20:
                mod = o.modifiers.new("DecimateClamp", "DECIMATE")
                mod.decimate_type = "COLLAPSE"
                mod.ratio = max(0.010, min(0.95, scale_f))
                mod.use_collapse_triangulate = True
                mod.delimit = set() if target_tris <= 2000 else {"MATERIAL"}
                _apply_modifiers(o)
        after = count_tris(meshes)

    baked_names, kept_names = set(), set()
    for o in meshes:
        cname = fin_mod._strip_blender_suffix(o.name)
        if cname in ("cab_glass", "lamp_lenses"):
            kept_names.add(cname)
        else:
            baked_names.add(cname)

    _write_compact_glb(out_glb, baked_names, kept_names)
    print(f"[lod] {out_glb.name}: {before:,} -> {after:,} tris ({out_glb.stat().st_size / 1e3:.0f} kB)")
    return after


def render_studio_looks(out_dir: Path, samples: int = 24) -> None:
    """Render 7 diagnostic Cycles studio views (chase rear, rear 3/4, side, front 3/4, top/bed,
    underneath/axle, wheel close-up) so we can verify every contour and edge before exporting.
    """
    out_dir.mkdir(parents=True, exist_ok=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = min(12, int(os.environ.get("WORKSHOP_THREADS", "12")))
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.image_settings.file_format = "PNG"
    scene.view_settings.view_transform = "AgX"

    # Bright winter Alaska sky + snow-albedo ground bounce (gives crisp horizon line on clear coat!)
    world = bpy.data.worlds.new("WinterStudio")
    scene.world = world
    world.use_nodes = True
    wn, wl = world.node_tree.nodes, world.node_tree.links
    wn.clear()
    wout = wn.new("ShaderNodeOutputWorld")
    bg = wn.new("ShaderNodeBackground")
    bg.inputs["Strength"].default_value = 0.16
    sky = wn.new("ShaderNodeTexSky")
    sky.sky_type = "MULTIPLE_SCATTERING"
    sky.sun_elevation = math.radians(24.0)
    sky.sun_rotation = math.radians(135.0)
    sky.air_density = 1.0
    wl.new(sky.outputs["Color"], bg.inputs["Color"])
    wl.new(bg.outputs["Background"], wout.inputs["Surface"])

    # Clean snowy asphalt ground plane at Y_car = 0 (Z_bl = 0)
    bpy.ops.mesh.primitive_plane_add(size=40.0, location=(0.0, 0.0, 0.0))
    ground = bpy.context.active_object
    ground.name = "_ws_ground"
    gm = bpy.data.materials.new("_ws_ground_mat")
    gm.use_nodes = True
    gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.28, 0.30, 0.33, 1.0)
    gm.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.72
    ground.data.materials.append(gm)

    cam_data = bpy.data.cameras.new("StudioCam")
    cam = bpy.data.objects.new("StudioCam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam

    # Camera views in car-floor coordinates (eye, target, focal_mm)
    views = [
        ("01_chase_rear",  ( 0.0,  2.15, -7.20), ( 0.0,  1.02, -0.80), 42.0),
        ("02_rear_34",     (-3.80, 1.75, -5.80), ( 0.0,  0.95, -0.60), 48.0),
        ("03_side_left",   (-6.80, 1.30, -0.25), ( 0.0,  0.95, -0.25), 55.0),
        ("04_front_34",    ( 3.80, 1.60,  5.20), ( 0.0,  0.90,  0.20), 48.0),
        ("05_above_bed",   ( 1.90, 3.80, -4.40), ( 0.0,  0.92, -1.65), 44.0),
        ("06_under_axle",  ( 1.65, 0.28, -4.35), ( 0.0,  0.48, -1.65), 40.0),
        ("07_wheel_close", (-2.15, 0.56, -2.55), (-0.85, 0.42, -1.98), 65.0),
    ]
    for vname, eye_c, tgt_c, lens in views:
        eye_b = v_c2b(*eye_c)
        tgt_b = v_c2b(*tgt_c)
        cam.location = eye_b
        cam.rotation_euler = (tgt_b - eye_b).to_track_quat("-Z", "Y").to_euler()
        cam_data.lens = lens
        scene.render.filepath = str(out_dir / f"{vname}.png")
        bpy.ops.render.render(write_still=True)
        print(f"[look] rendered {vname}.png")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build & export Kodiak pickup exterior body.")
    parser.add_argument("--look", action="store_true", help="Render 7 studio Cycles previews")
    parser.add_argument("--export", action="store_true", help="Bake textures & export 4 LOD GLBs into core/assets/models/")
    parser.add_argument("--reexport-lods", action="store_true", help="Re-export 4 compact LOD GLBs from existing pickup_body_uv.blend")
    parser.add_argument("--size", type=int, default=2048, help="Atlas texture resolution (default 2048)")
    parser.add_argument("--samples", type=int, default=8, help="Bake samples (default 8)")
    args = parser.parse_args(argv)

    if args.reexport_lods:
        cfg = tomllib.loads(LAYOUT_PATH.read_text())
        uv_blend = OUT_SHOP / "pickup_body_uv.blend"
        budgets = cfg["budgets"]
        lod0 = MODELS_DIR / "pickup_body_lod0.glb"
        lod_tv = MODELS_DIR / "pickup_body_tv.glb"
        lod1 = MODELS_DIR / "pickup_body_lod1.glb"
        lod2 = MODELS_DIR / "pickup_body_lod2.glb"
        color_path = MODELS_DIR / "pickup_body_color.webp"
        detail_path = MODELS_DIR / "pickup_body_detail.webp"
        t0 = _export_lod_from_uv_blend(uv_blend, lod0, target_tris=min(44000, budgets["mac_close_tris"]))
        ttv = _export_lod_from_uv_blend(uv_blend, lod_tv, target_tris=min(30500, budgets["tv_close_tris"]), decimate_wheels=True)
        t1 = _export_lod_from_uv_blend(uv_blend, lod1, target_tris=min(6000, budgets["mid_25m_tris"]), decimate_wheels=True)
        t2 = _export_lod_from_uv_blend(uv_blend, lod2, target_tris=min(1200, budgets["far_80m_tris"]), decimate_wheels=True)
        all_files = [lod0, lod_tv, lod1, lod2, color_path, detail_path]
        total_mb = sum(p.stat().st_size for p in all_files) / 1e6
        print(f"[reexport] SUMMARY: lod0={t0:,} tv={ttv:,} lod1={t1:,} lod2={t2:,} | total={total_mb:.2f} MB (limit {budgets['max_total_mb']} MB)")
        for p in all_files:
            print(f"  {p.name:28s} {p.stat().st_size / 1e3:7.1f} kB")
        assert total_mb <= budgets["max_total_mb"], f"total {total_mb:.2f} MB > {budgets['max_total_mb']} MB"
        return 0

    info = assemble_pickup(LAYOUT_PATH, lod="full")
    OUT_SHOP.mkdir(parents=True, exist_ok=True)

    if args.look:
        _consolidate_for_export()
        _setup_special_materials(for_bake=False)
        plate_png, stencil_png = _generate_plate_and_stencil_overlays(OUT_SHOP / "overlays")
        _apply_2d_overlays(plate_png, stencil_png)
        render_studio_looks(OUT_SHOP, samples=16)
        return 0

    if args.export:
        import finish as fin_mod  # noqa: E402
        import build as ws_build  # noqa: E402

        _consolidate_for_export()
        _setup_special_materials(for_bake=True)
        plate_png, stencil_png = _generate_plate_and_stencil_overlays(OUT_SHOP / "overlays")
        _apply_2d_overlays(plate_png, stencil_png)

        bake_objs, baked_names, kept_names = [], set(), set()
        for o in bpy.data.objects:
            if o.type != "MESH" or o.name.startswith("_ws_"):
                continue
            cname = fin_mod._strip_blender_suffix(o.name)
            if cname in ("cab_glass", "lamp_lenses"):
                kept_names.add(cname)
            else:
                bake_objs.append(o)
                baked_names.add(cname)

        uv_margin = max(4, int(round(4 * (args.size / 2048.0))))
        fin_mod.build_uv_atlas(bake_objs, args.size, margin_px=uv_margin)
        uv_blend = OUT_SHOP / "pickup_body_uv.blend"
        bpy.ops.wm.save_as_mainfile(filepath=str(uv_blend))
        print(f"[export] saved {uv_blend}")

        # 1. Bake unified single-mask _color.webp + _detail.webp
        color_path = MODELS_DIR / "pickup_body_color.webp"
        detail_path = MODELS_DIR / "pickup_body_detail.webp"
        ws_build.bake_clean_and_pack(
            uv_blend, color_path, detail_path,
            size=args.size, samples=args.samples,
            threads=int(os.environ.get("WORKSHOP_THREADS", "12")),
        )

        # 2. Export all 4 quantized LODs sharing the exact same UV atlas!
        budgets = info["cfg"]["budgets"]
        lod0 = MODELS_DIR / "pickup_body_lod0.glb"
        lod_tv = MODELS_DIR / "pickup_body_tv.glb"
        lod1 = MODELS_DIR / "pickup_body_lod1.glb"
        lod2 = MODELS_DIR / "pickup_body_lod2.glb"

        # Mac close (lod0): full detail on body shell, clamped cleanly <= 90,000 tris (target ~44k for <= 3 MB total!)
        t0 = _export_lod_from_uv_blend(uv_blend, lod0, target_tris=min(44000, budgets["mac_close_tris"]))
        # TV close: <= 32,600 tris (<= +10% over baseline 29,686 tris; full un-decimated body shell + smooth wheels!)
        ttv = _export_lod_from_uv_blend(uv_blend, lod_tv, target_tris=min(30500, budgets["tv_close_tris"]), decimate_wheels=True)
        # 25 m mid: <= 8,000 tris
        t1 = _export_lod_from_uv_blend(uv_blend, lod1, target_tris=min(6000, budgets["mid_25m_tris"]), decimate_wheels=True)
        # 80 m far: <= 1,500 tris
        t2 = _export_lod_from_uv_blend(uv_blend, lod2, target_tris=min(1200, budgets["far_80m_tris"]), decimate_wheels=True)

        # Verify critical automotive materials survived export!
        raw0 = lod0.read_bytes()
        g0 = json.loads(raw0[20 : 20 + struct.unpack_from("<I", raw0, 12)[0]])
        mat_names = {m["name"] for m in g0.get("materials", [])}
        for req in ("skin", "tyre", "canopy_glass", "hud_glass", "light_red", "light_white", "light_green", "visor"):
            assert req in mat_names, f"missing required material '{req}' in {lod0.name}; found {sorted(mat_names)}"
        print(f"[export] verified materials in {lod0.name}: {sorted(mat_names)}")

        all_files = [lod0, lod_tv, lod1, lod2, color_path, detail_path]
        total_bytes = sum(p.stat().st_size for p in all_files)
        total_mb = total_bytes / 1e6
        print(f"[export] SUMMARY: lod0={t0:,} tv={ttv:,} lod1={t1:,} lod2={t2:,} | total={total_mb:.2f} MB (limit {budgets['max_total_mb']} MB)")
        for p in all_files:
            print(f"  {p.name:28s} {p.stat().st_size / 1e3:7.1f} kB")
        assert t0 <= budgets["mac_close_tris"], f"lod0 {t0} > {budgets['mac_close_tris']}"
        assert ttv <= budgets["tv_close_tris"], f"tv {ttv} > {budgets['tv_close_tris']}"
        assert t1 <= budgets["mid_25m_tris"], f"lod1 {t1} > {budgets['mid_25m_tris']}"
        assert t2 <= budgets["far_80m_tris"], f"lod2 {t2} > {budgets['far_80m_tris']}"
        assert total_mb <= budgets["max_total_mb"], f"total {total_mb:.2f} MB > {budgets['max_total_mb']} MB"
        return 0

    print("Pass --look to render studio previews or --export to bake and write core/assets/models/pickup_body*")
    return 0


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    raise SystemExit(main(argv))
