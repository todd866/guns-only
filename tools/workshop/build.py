#!/usr/bin/env python3
"""Build, validate, preview, and export a cockpit or cab interior from a TOML layout.

Usage (from repository root):
    python3 tools/workshop/build.py pickup --look             # fast Cycles preview from driver's eye (< 1 min)
    python3 tools/workshop/build.py pickup --look --views     # eye view + cluster close-up + wide 3/4 view
    python3 tools/workshop/build.py pickup                    # validate, save .blend, run finish.py (or fallback export)
    python3 tools/workshop/build.py pickup --lod light        # build & check the TV/light LOD budget
    python3 tools/workshop/build.py pickup --export           # export quantized GLB + WebP atlas to core/assets/models/

Can also be invoked directly inside Blender:
    blender -b --factory-startup -t 12 --python-exit-code 1 --python tools/workshop/build.py -- pickup --look
"""

from __future__ import annotations

import argparse
import io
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
ROOT = HERE.parents[1]
LAYOUTS_DIR = HERE / "layouts"
SHOP_OUT = ROOT / "core/target/shop"
MODELS_DIR = ROOT / "core/assets/models"


def _running_in_blender() -> bool:
    try:
        import bpy  # noqa: F401
        return True
    except ImportError:
        return False


def _reexec_in_blender(argv: list[str]) -> int:
    threads = os.environ.get("WORKSHOP_THREADS", "12")
    cmd = [
        "blender",
        "-b",
        "--factory-startup",
        "-t",
        str(threads),
        "--python-exit-code",
        "1",
        "--python",
        str(Path(__file__).resolve()),
        "--",
        *argv,
    ]
    return subprocess.run(cmd, cwd=ROOT).returncode


if not _running_in_blender():
    raise SystemExit(_reexec_in_blender(sys.argv[1:]))


# ---- Inside Blender 5.2 ----
import bpy
from mathutils import Euler, Matrix, Vector
from mathutils.bvhtree import BVHTree

if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from tools.workshop.parts import MM, PartBuilder, make as make_part, recipe_material, set_role
from tools.workshop.parts.common import ensure_collection, parse_recipe
from tools.workshop.parts import shells


# =============================================================================
# COORDINATE CONVERSION (game-file mm <-> Blender m <-> glTF m)
# =============================================================================


def file_mm_to_blender(mm: list[float] | tuple[float, float, float]) -> Vector:
    """Game-file mm (+x left, +y up, +z forward) -> Blender metres (+x left, -y forward, +z up)."""
    x, y, z = mm
    return Vector((x * MM, -z * MM, y * MM))


def blender_to_gltf(v: Vector) -> tuple[float, float, float]:
    """Blender metres (+x left, -y forward, +z up) -> glTF metres (+x left, +y up, +z forward)."""
    return (float(v.x), float(v.z), float(-v.y))


def dir_deg_to_blender_euler(deg_xyz: list[float] | tuple[float, float, float]) -> Euler:
    """Convert layout [pitch_x, yaw_y, roll_z] in degrees to Blender XYZ Euler.

    At (0, 0, 0) a shelf part faces +Y_bl (straight back at the eye).
    - pitch_x > 0 tilts the top of the part forward away from the eye (looking up at eye).
    - yaw_y   > 0 turns the part to look more left (+X_bl); < 0 turns it to look right (-X_bl).
    - roll_z  > 0 rolls clockwise around the facing axis.
    """
    pitch, yaw, roll = (math.radians(float(a)) for a in deg_xyz)
    return Euler((pitch, roll, yaw), "XYZ")


# =============================================================================
# VALIDATION (overlaps, floating/unattached parts, turned away from eye)
# =============================================================================


def _world_bbox(objs: list[bpy.types.Object]) -> tuple[Vector, Vector]:
    lo = Vector((1e9, 1e9, 1e9))
    hi = Vector((-1e9, -1e9, -1e9))
    for o in objs:
        if o.type != "MESH" or not o.data.vertices:
            continue
        for c in o.bound_box:
            p = o.matrix_world @ Vector(c)
            lo.x, lo.y, lo.z = min(lo.x, p.x), min(lo.y, p.y), min(lo.z, p.z)
            hi.x, hi.y, hi.z = max(hi.x, p.x), max(hi.y, p.y), max(hi.z, p.z)
    return lo, hi


def _build_bvh(objs: list[bpy.types.Object]) -> BVHTree | None:
    verts: list[tuple[float, float, float]] = []
    polys: list[tuple[int, int, int]] = []
    base = 0
    for o in objs:
        if o.type != "MESH" or not o.data.vertices:
            continue
        m = o.data
        m.calc_loop_triangles()
        mw = o.matrix_world
        for v in m.vertices:
            p = mw @ v.co
            verts.append((p.x, p.y, p.z))
        for tri in m.loop_triangles:
            polys.append((base + tri.vertices[0], base + tri.vertices[1], base + tri.vertices[2]))
        base += len(m.vertices)
    if not polys:
        return None
    return BVHTree.FromPolygons(verts, polys)


def _sample_points(objs: list[bpy.types.Object], origin: Vector) -> list[Vector]:
    pts = [origin.copy()]
    lo, hi = _world_bbox(objs)
    mid = (lo + hi) * 0.5
    pts.append(mid)
    # 8 corners + 6 face centers of world bbox + up to 48 actual mesh vertices.
    for x in (lo.x, hi.x):
        for y in (lo.y, hi.y):
            for z in (lo.z, hi.z):
                pts.append(Vector((x, y, z)))
    pts.extend([
        Vector((lo.x, mid.y, mid.z)), Vector((hi.x, mid.y, mid.z)),
        Vector((mid.x, lo.y, mid.z)), Vector((mid.x, hi.y, mid.z)),
        Vector((mid.x, mid.y, lo.z)), Vector((mid.x, mid.y, hi.z)),
    ])
    for o in objs:
        if o.type != "MESH" or not o.data.vertices:
            continue
        n = len(o.data.vertices)
        step = max(1, n // 24)
        mw = o.matrix_world
        for i in range(0, n, step):
            pts.append(mw @ o.data.vertices[i].co)
    return pts


def validate_layout(
    placed: list[dict[str, Any]],
    shell_objs: list[bpy.types.Object],
    eye: Vector,
    max_gap_mm: float = 18.0,
    overlap_tol_mm: float = 6.0,
) -> list[str]:
    """Validate every placed part. Returns a list of human-readable errors naming each offending part."""
    errors: list[str] = []

    # 1. Facing check: parts with facing == "eye" must have front (+Y local) pointing toward the eye.
    for p in placed:
        facing = p.get("facing", "eye")
        if facing != "eye":
            continue
        rot_m = dir_deg_to_blender_euler(p["dir_deg"]).to_matrix()
        front_world = (rot_m @ Vector((0.0, 1.0, 0.0))).normalized()
        lo, hi = p["bbox"]
        center = (lo + hi) * 0.5
        to_eye = eye - center
        if to_eye.length < 1e-4:
            continue
        dot = front_world.dot(to_eye.normalized())
        if dot <= 0.05:
            errors.append(
                f"ERROR [facing]: part '{p['name']}' is turned away from the eye "
                f"(dot={dot:.3f}, front=({front_world.x:.2f},{front_world.y:.2f},{front_world.z:.2f}))"
            )

    # 2. Support check: no part may hang in the air (must be within max_gap_mm of shell or another part).
    shell_bvh = _build_bvh(shell_objs)
    part_bvhs = {p["name"]: _build_bvh(p["objects"]) for p in placed}
    for p in placed:
        pts = _sample_points(p["objects"], p["origin"])
        best_dist = 1e9
        best_src = "nothing"
        if shell_bvh is not None:
            for pt in pts:
                _, _, _, d = shell_bvh.find_nearest(pt)
                if d is not None and d < best_dist:
                    best_dist = d
                    best_src = "shell"
        for other in placed:
            if other["name"] == p["name"]:
                continue
            obvh = part_bvhs[other["name"]]
            if obvh is None:
                continue
            # Quick bbox reject before BVH query.
            olo, ohi = other["bbox"]
            plo, phi = p["bbox"]
            gap = max(0.0, olo.x - phi.x, plo.x - ohi.x, olo.y - phi.y, plo.y - ohi.y, olo.z - phi.z, plo.z - ohi.z)
            if gap > best_dist:
                continue
            for pt in pts[:16]:
                _, _, _, d = obvh.find_nearest(pt)
                if d is not None and d < best_dist:
                    best_dist = d
                    best_src = other["name"]
        if best_dist * 1000.0 > max_gap_mm:
            errors.append(
                f"ERROR [floating]: part '{p['name']}' hangs in the air "
                f"({best_dist * 1000.0:.1f} mm from nearest support '{best_src}', limit {max_gap_mm:.1f} mm)"
            )

    # 3. Pairwise overlap check between distinct placed parts.
    tol = overlap_tol_mm * MM
    for i in range(len(placed)):
        a = placed[i]
        alo, ahi = a["bbox"]
        a_allow = set(a.get("allow_overlap", [])) | {a.get("mount", "")}
        for j in range(i + 1, len(placed)):
            b = placed[j]
            b_allow = set(b.get("allow_overlap", [])) | {b.get("mount", "")}
            if b["name"] in a_allow or a["name"] in b_allow:
                continue
            blo, bhi = b["bbox"]
            ox = min(ahi.x, bhi.x) - max(alo.x, blo.x)
            oy = min(ahi.y, bhi.y) - max(alo.y, blo.y)
            oz = min(ahi.z, bhi.z) - max(alo.z, blo.z)
            if ox > tol and oy > tol and oz > tol:
                # Confirm true triangle overlap via BVH overlap test so concave/L-shaped parts don't false-positive.
                bvh_a = part_bvhs[a["name"]]
                bvh_b = part_bvhs[b["name"]]
                if bvh_a is not None and bvh_b is not None and bvh_a.overlap(bvh_b):
                    errors.append(
                        f"ERROR [overlap]: part '{a['name']}' overlaps '{b['name']}' "
                        f"by ({ox * 1000:.1f}, {oy * 1000:.1f}, {oz * 1000:.1f}) mm"
                    )

    return errors


# =============================================================================
# LETTERING PLACARD HELPER
# =============================================================================


def add_lettering_placard(
    text: str,
    origin: Vector,
    rot_euler: Euler,
    offset_mm: Sequence[float] = (0.0, 2.0, -18.0),
    height_mm: float = 3.8,
    name: str = "placard",
    collection: bpy.types.Collection | None = None,
) -> bpy.types.Object | None:
    """Create crisp upright 3-4 mm engraved placard strip on a panel near a part."""
    if not text:
        return None
    col = collection or ensure_collection()
    w_mm = max(16.0, len(text) * height_mm * 0.72 + 6.0)
    h_mm = height_mm + 4.0
    pb = PartBuilder("light")
    pb.box((0, 0.7 * MM, 0), (w_mm * MM, 1.4 * MM, h_mm * MM), "placard:#1e2126", bevel=0.3 * MM, segs=1)
    # Thin engraved white text line stripe (text glyphs are painted cleanly into the atlas on export).
    pb.box((0, 1.5 * MM, 0), ((w_mm - 5.0) * MM, 0.3 * MM, height_mm * 0.55 * MM), "lettering:#eae6da", bevel=0.05 * MM, segs=1)
    obj = pb.build(f"{name}_label", collection=col, weighted=False)
    obj["ws_lettering"] = text
    rot_m = rot_euler.to_matrix().to_4x4()
    off_bl = Vector((offset_mm[0] * MM, offset_mm[1] * MM, offset_mm[2] * MM))
    obj.matrix_world = Matrix.Translation(origin) @ rot_m @ Matrix.Translation(off_bl)
    return obj


# =============================================================================
# SCENE ASSEMBLY FROM LAYOUT TOML
# =============================================================================


def count_tris(objs: list[bpy.types.Object]) -> int:
    total = 0
    for o in objs:
        if o.type == "MESH":
            o.data.calc_loop_triangles()
            total += len(o.data.loop_triangles)
    return total


def assemble_layout(layout_path: Path, lod: str = "full", skip_validate: bool = False) -> dict[str, Any]:
    data = tomllib.loads(layout_path.read_text())
    meta = data.get("meta", {})
    name = meta.get("name", layout_path.stem)
    eye = file_mm_to_blender(meta.get("eye_mm", [0.0, 0.0, 0.0]))

    bpy.ops.wm.read_factory_settings(use_empty=True)
    col_shell = ensure_collection("Shell")
    col_parts = ensure_collection("Parts")
    col_locs = ensure_collection("Locators")

    # 1. Optional parametric vehicle cab/cockpit shell (tub, dash pad, pillars, roof, floor, glass).
    shell_name = meta.get("shell")
    shell_objs: list[bpy.types.Object] = []
    if shell_name:
        shell_objs = shells.build_shell(shell_name, lod=lod, collection=col_shell)

    # 2. Locators (`loc_*` empties).
    locators: list[bpy.types.Object] = []
    for loc in data.get("locators", []):
        emp = bpy.data.objects.new(loc["name"], None)
        emp.empty_display_type = "PLAIN_AXES"
        emp.empty_display_size = 0.04
        emp.location = file_mm_to_blender(loc["at_mm"])
        if "note" in loc:
            emp["note"] = loc["note"]
        col_locs.objects.link(emp)
        locators.append(emp)

    # 3. Shelf parts placed in mm from eye.
    placed: list[dict[str, Any]] = []
    seen_names: set[str] = set()
    for entry in data.get("parts", []):
        pname = entry.get("name")
        if not pname:
            raise SystemExit("ERROR [layout]: a [[parts]] entry is missing 'name'")
        if pname in seen_names:
            raise SystemExit(f"ERROR [layout]: duplicate part name '{pname}'")
        seen_names.add(pname)

        part_kind = entry.get("part")
        if not part_kind:
            raise SystemExit(f"ERROR [layout]: part '{pname}' is missing 'part' type")
        if "at_mm" not in entry or len(entry["at_mm"]) != 3:
            raise SystemExit(f"ERROR [layout]: part '{pname}' must specify at_mm = [x, y, z]")

        opts = dict(entry.get("options", {}))
        try:
            objs = make_part(part_kind, lod=lod, name=pname, collection=col_parts, **opts)
        except Exception as exc:
            raise SystemExit(f"ERROR [part]: failed building '{pname}' ({part_kind}): {exc}") from exc

        origin = file_mm_to_blender(entry["at_mm"])
        dir_deg = entry.get("dir_deg", [0.0, 0.0, 0.0])
        rot_e = dir_deg_to_blender_euler(dir_deg)
        scale_v = entry.get("scale", 1.0)
        if isinstance(scale_v, (int, float)):
            sm = Matrix.Diagonal((scale_v, scale_v, scale_v, 1.0))
        else:
            sm = Matrix.Diagonal((scale_v[0], scale_v[1], scale_v[2], 1.0))
        world_m = Matrix.Translation(origin) @ rot_e.to_matrix().to_4x4() @ sm

        # Apply transform while preserving each sub-object's local pivot (important for moving parts!).
        for o in objs:
            o.matrix_world = world_m @ o.matrix_world
            # Tag GLB export routing metadata.
            role = o.get("ws_role", "")
            if role == "screen_face" and entry.get("screen_node"):
                o["ws_glb_node"] = entry["screen_node"]
            elif role == "needle" and entry.get("needle_node"):
                o["ws_glb_node"] = entry["needle_node"]
            elif role == "key" and entry.get("key_node"):
                o["ws_glb_node"] = entry["key_node"]
            elif role == "cup" and entry.get("cup_node"):
                o["ws_glb_node"] = entry["cup_node"]
            elif role.startswith("stalk_") and entry.get(f"{role}_node"):
                o["ws_glb_node"] = entry[f"{role}_node"]
            elif role.startswith("pedal_") and entry.get(f"{role}_node"):
                o["ws_glb_node"] = entry[f"{role}_node"]
            elif entry.get("node") and entry["node"] != "static" and role not in ("screen_face", "glass"):
                o["ws_glb_node"] = entry["node"]
            else:
                o["ws_glb_node"] = "canopy_glass" if role == "glass" else "static"

            # Allow layout to override hinge axis / travel limits.
            if "axis" in entry and o.get("ws_glb_node") == entry.get("node"):
                o["axis"] = list(entry["axis"])
                if "min_deg" in entry:
                    o["min_deg"] = float(entry["min_deg"])
                if "max_deg" in entry:
                    o["max_deg"] = float(entry["max_deg"])
                if "sense" in entry:
                    o["sense"] = str(entry["sense"])

        if entry.get("lettering"):
            lbl = add_lettering_placard(
                entry["lettering"],
                origin,
                rot_e,
                offset_mm=entry.get("lettering_offset_mm", (0.0, 2.5, -18.0)),
                name=pname,
                collection=col_parts,
            )
            if lbl is not None:
                lbl["ws_glb_node"] = "static"
                objs.append(lbl)

        placed.append({
            "name": pname,
            "part": part_kind,
            "origin": origin,
            "dir_deg": dir_deg,
            "mount": entry.get("mount", "shell"),
            "facing": entry.get("facing", "eye"),
            "allow_overlap": entry.get("allow_overlap", []),
            "objects": objs,
            "bbox": _world_bbox(objs),
        })

    # 4. Validate layout strictly.
    if not skip_validate:
        errors = validate_layout(
            placed,
            shell_objs,
            eye,
            max_gap_mm=float(meta.get("max_gap_mm", 18.0)),
            overlap_tol_mm=float(meta.get("overlap_tol_mm", 6.0)),
        )
        if errors:
            for err in errors:
                print(err, file=sys.stderr)
            raise SystemExit(f"Layout validation failed with {len(errors)} error(s) in {layout_path.name}.")

    all_meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    tris = count_tris(all_meshes)
    budget = int(meta.get("light_tri_budget", 35000) if lod == "light" else meta.get("full_tri_budget", 90000))
    print(f"[{name} | lod={lod}] {len(placed)} shelf parts, {len(all_meshes)} mesh objects, {tris:,} tris (budget {budget:,})")
    if tris > budget:
        raise SystemExit(f"ERROR [budget]: {name} ({lod}) has {tris:,} tris > budget {budget:,}")

    return {
        "name": name,
        "meta": meta,
        "eye": eye,
        "placed": placed,
        "shell_objs": shell_objs,
        "locators": locators,
        "tris": tris,
    }


# =============================================================================
# FAST CYCLES PREVIEW (--look)
# =============================================================================


def _pyenv_python() -> str:
    cand = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
    return str(cand) if cand.is_file() else sys.executable


def _apply_preview_screens(out_dir: Path) -> None:
    """For --look preview renders only, paint crisp upright 1990s dial/LCD artwork onto `screen_*` nodes."""
    tex_dir = out_dir / "_preview_screens"
    atlas_py = HERE / "parts/atlas.py"
    subprocess.run([_pyenv_python(), str(atlas_py), "preview-screens", str(tex_dir)], check=True)
    for o in bpy.data.objects:
        if o.type != "MESH":
            continue
        gname = str(o.get("ws_glb_node", ""))
        p = tex_dir / f"{gname}.png"
        if not p.is_file():
            continue
        mat = bpy.data.materials.new(name=f"_preview_{gname}")
        mat.use_nodes = True
        nt = mat.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        bsdf.inputs["Roughness"].default_value = 0.25
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = bpy.data.images.load(str(p))
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
        if "Emission Color" in bsdf.inputs:
            nt.links.new(tex.outputs["Color"], bsdf.inputs["Emission Color"])
            bsdf.inputs["Emission Strength"].default_value = 0.24
        nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        o.data.materials.clear()
        o.data.materials.append(mat)


def render_look(info: dict[str, Any], out_dir: Path, extra_views: bool = False) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    _apply_preview_screens(out_dir)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = 0.05

    # Crisp Alaska winter daylight sky (matching truth.py sun angle!).
    world = bpy.data.worlds.new("look_world")
    scene.world = world
    world.use_nodes = True
    wt = world.node_tree
    sky = wt.nodes.new("ShaderNodeTexSky")
    try:
        sky.sky_type = "MULTIPLE_SCATTERING"
    except Exception:
        pass
    sky.sun_elevation = math.radians(34.0)
    sky.sun_rotation = math.radians(42.0)
    sky.sun_intensity = 0.65
    sky.altitude = 1200.0
    wt.links.new(sky.outputs[0], wt.nodes["Background"].inputs[0])
    wt.nodes["Background"].inputs[1].default_value = 0.14

    # Subtle snow-bounce fill from below windscreen + soft dome bounce so dash underside reads naturally.
    for lname, pos, energy, col in [
        ("snow_bounce", (-0.15, -1.05, -0.10), 18.0, (0.85, 0.92, 1.0)),
        ("cab_fill", (-0.35, 0.15, 0.25), 6.0, (0.95, 0.94, 0.90)),
    ]:
        ld = bpy.data.lights.new(lname, type="AREA")
        ld.size = 0.75
        ld.energy = energy
        ld.color = col
        lo = bpy.data.objects.new(lname, ld)
        lo.location = pos
        lo.rotation_euler = (Vector((-0.25, -0.75, -0.42)) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(lo)

    cam_d = bpy.data.cameras.new("seat_cam")
    cam_d.sensor_fit = "VERTICAL"
    cam_d.angle = math.radians(float(info["meta"].get("camera_fov_deg", 64.0)))
    cam_d.clip_start = 0.02
    cam = bpy.data.objects.new("seat_cam", cam_d)
    scene.collection.objects.link(cam)
    scene.camera = cam

    pitch_down = float(info["meta"].get("camera_pitch_deg", -16.0))
    eye = info["eye"]
    views = [
        (f"{info['name']}_seat.png", eye, (math.radians(90.0 + pitch_down), 0.0, math.radians(180.0)), 64.0),
    ]
    if extra_views:
        views.extend([
            # Driver's right-quarter overview showing dash, centre stack, glovebox, passenger door, bench seat.
            (f"{info['name']}_wide.png", eye + Vector((0.18, 0.30, 0.05)), (math.radians(72.0), 0.0, math.radians(150.0)), 66.0),
            # Close-up of steering wheel, instrument cluster, stalks, radio & heater controls.
            (f"{info['name']}_cluster.png", eye + Vector((-0.05, -0.18, -0.12)), (math.radians(78.0), 0.0, math.radians(170.0)), 52.0),
            # Lower floor / pedals / shifter / two-way radio / mat / thermos check.
            (f"{info['name']}_lower.png", eye + Vector((-0.10, 0.14, -0.05)), (math.radians(52.0), 0.0, math.radians(154.0)), 64.0),
        ])

    for fname, loc, rot, fov in views:
        cam.location = loc
        cam.rotation_euler = rot
        cam_d.angle = math.radians(fov)
        scene.render.filepath = str(out_dir / fname)
        bpy.ops.render.render(write_still=True)
        print(f"Rendered {out_dir / fname}")


# =============================================================================
# FALLBACK PBR ATLAS + QUANTIZED GLB EXPORTER (used until shop-surface/finish.py joins)
# =============================================================================


def _generate_pbr_atlas(recipes: list[str], out_color: Path, out_detail: Path) -> dict[str, tuple[float, float, float, float]]:
    """Build a 2048x2048 procedural PBR atlas (`*_color.webp` + `*_detail.webp`) via `parts/atlas.py`."""
    tmp_dir = SHOP_OUT / "_atlas_tmp"
    tmp_dir.mkdir(parents=True, exist_ok=True)
    rec_json = tmp_dir / "recipes.json"
    uv_json = tmp_dir / "uv.json"
    rec_json.write_text(json.dumps(recipes))
    atlas_py = HERE / "parts/atlas.py"
    subprocess.run(
        [_pyenv_python(), str(atlas_py), "pbr-atlas", str(rec_json), str(out_color), str(out_detail), str(uv_json)],
        check=True,
    )
    raw = json.loads(uv_json.read_text())
    return {k: (float(v[0]), float(v[1]), float(v[2]), float(v[3])) for k, v in raw.items()}


def export_finished_glb(info: dict[str, Any], out_glb: Path, out_color: Path, out_detail: Path) -> None:
    """Export the assembled scene as a compact quantized GLB + PBR WebP atlas compatible with
    `guns-models` (`Model::read`), `pack.py`, and `tools/workshop/truth.py`.
    """
    all_objs = [o for o in bpy.data.objects if o.type == "MESH"]

    # Collect unique recipe names for atlas packing (excluding `screen` and `glass_*`).
    recipes: list[str] = []
    for o in all_objs:
        for m in o.data.materials:
            if not m:
                continue
            base = m.name.split(":")[0].split(".")[0]
            if base in ("screen", "glass_dial", "glass_screen"):
                continue
            if m.name not in recipes:
                recipes.append(m.name)
    if not recipes:
        recipes = ["paint_satin:#5b6166"]

    out_glb.parent.mkdir(parents=True, exist_ok=True)
    uv_map = _generate_pbr_atlas(recipes, out_color, out_detail)

    # Group Blender mesh objects by their target GLB node name (`static`, `wheel`, `screen_main`, etc.).
    groups: dict[str, list[bpy.types.Object]] = {}
    for o in all_objs:
        gname = str(o.get("ws_glb_node", "static"))
        groups.setdefault(gname, []).append(o)

    # GLB material palette known to `guns-models/src/lib.rs` and `truth.py`.
    glb_mats = ["plain", "canopy_glass", "screen", "light_white"]
    mat_idx_of = {m: i for i, m in enumerate(glb_mats)}

    blob = bytearray()
    views: list[dict[str, Any]] = []
    accessors: list[dict[str, Any]] = []
    nodes: list[dict[str, Any]] = []
    meshes: list[dict[str, Any]] = []

    def store(data: bytes, **meta_acc) -> int:
        blob.extend(bytes(-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        accessors.append({"bufferView": len(views) - 1, **meta_acc})
        return len(accessors) - 1

    total_tris = 0
    for gname, objs in sorted(groups.items()):
        # Choose node origin: (0,0,0) for static/canopy_glass/screens, or the primary object's pivot for moving parts!
        is_moving = gname not in ("static", "canopy_glass") and not gname.startswith("screen_")
        pivot_bl = objs[0].matrix_world.translation.copy() if is_moving else Vector((0.0, 0.0, 0.0))
        pivot_gltf = blender_to_gltf(pivot_bl)

        # Gather triangles grouped by GLB material name.
        by_mat: dict[str, list[tuple[tuple[float, float, float], tuple[float, float, float], tuple[float, float], int]]] = {}
        for o in objs:
            mesh = o.data
            mesh.calc_loop_triangles()
            uv_layer = mesh.uv_layers.active.data if mesh.uv_layers.active else None
            mw = o.matrix_world
            n_mat = mw.to_3x3().inverted_safe().transposed()
            mats = list(mesh.materials)

            for tri in mesh.loop_triangles:
                rec_name = mats[tri.material_index].name if tri.material_index < len(mats) and mats[tri.material_index] else recipes[0]
                base = rec_name.split(":")[0].split(".")[0]
                if gname.startswith("screen_") or base == "screen":
                    gmat = "screen"
                elif gname == "canopy_glass" or base in ("glass_dial", "glass_screen"):
                    gmat = "canopy_glass"
                elif base == "lamp":
                    gmat = "plain"
                else:
                    gmat = "plain"

                bucket = by_mat.setdefault(gmat, [])
                u0, v0, u1, v1 = uv_map.get(rec_name, (0.01, 0.01, 0.05, 0.05))
                du, dv = u1 - u0, v1 - v0

                # Precompute triangle-local continuous triplanar UVs (zero modulo wrap seams across a triangle!).
                tri_pts = []
                for li in tri.loops:
                    vi = mesh.loops[li].vertex_index
                    p_bl = (mw @ mesh.vertices[vi].co) - pivot_bl
                    n_bl = (n_mat @ mesh.corner_normals[li].vector).normalized()
                    tri_pts.append((li, p_bl, n_bl, blender_to_gltf(p_bl), blender_to_gltf(n_bl)))

                fn_g = tri_pts[0][4]
                ax, ay, az = abs(fn_g[0]), abs(fn_g[1]), abs(fn_g[2])
                uv_scale = 0.85
                raw_proj = []
                for _, _, _, p_g, _ in tri_pts:
                    if ay >= ax and ay >= az:
                        raw_proj.append((p_g[0] * uv_scale, p_g[2] * uv_scale))
                    elif ax >= az:
                        raw_proj.append((p_g[2] * uv_scale, p_g[1] * uv_scale))
                    else:
                        raw_proj.append((p_g[0] * uv_scale, p_g[1] * uv_scale))
                min_ru = math.floor(min(r[0] for r in raw_proj))
                min_rv = math.floor(min(r[1] for r in raw_proj))

                for (li, p_bl, n_bl, p_g, n_g), (ru, rv) in zip(tri_pts, raw_proj):
                    if gmat == "screen" and uv_layer is not None:
                        raw_uv = uv_layer[li].uv
                        # Flip V from Blender bottom-left to glTF top-left (`v 0 top to 1 bottom`).
                        uv = (max(0.0, min(1.0, float(raw_uv[0]))), max(0.0, min(1.0, 1.0 - float(raw_uv[1]))))
                    else:
                        tu = max(0.02, min(0.98, ru - min_ru))
                        tv = max(0.02, min(0.98, rv - min_rv))
                        uv = (u0 + tu * du, v0 + tv * dv)
                    # Simple vertical + depth sky occlusion heuristic (`_SHADE`: 0 open .. 255 dark).
                    openness = max(0.14, min(1.0, 0.58 + p_bl.z * 0.62 + n_bl.z * 0.24))
                    shade = int(round((1.0 - openness) * 195.0))
                    bucket.append((p_g, n_g, uv, shade))

        if not by_mat:
            continue

        # Compute max coordinate extent for i16 quantization (`node.extras.size`).
        max_abs = 0.001
        for verts in by_mat.values():
            for p_g, _, _, _ in verts:
                max_abs = max(max_abs, abs(p_g[0]), abs(p_g[1]), abs(p_g[2]))
        size = max_abs * 1.02

        primitives: list[dict[str, Any]] = []
        inv_size = 32767.0 / size
        for gmat, verts in by_mat.items():
            # Deduplicate identical quantized corners per chunk so GLB stays compact (u16 indices).
            dedup_verts: list[tuple[int, int, int, int, int, int, float, float, int]] = []
            dedup_idx: list[int] = []
            v_map: dict[tuple[int, int, int, int, int, int, int, int, int], int] = {}

            def flush_chunk() -> None:
                nonlocal total_tris
                if not dedup_idx:
                    return
                nv = len(dedup_verts)
                ni = len(dedup_idx)
                pos_buf = bytearray(nv * 6)
                nrm_buf = bytearray(nv * 6)
                uv_buf = bytearray(nv * 8)
                shd_buf = bytearray(nv)
                idx_buf = bytearray(ni * 2)
                pmin = [32767.0, 32767.0, 32767.0]
                pmax = [-32767.0, -32767.0, -32767.0]
                for k, (qx, qy, qz, nx, ny, nz, u, v, shd) in enumerate(dedup_verts):
                    pmin[0], pmin[1], pmin[2] = min(pmin[0], qx), min(pmin[1], qy), min(pmin[2], qz)
                    pmax[0], pmax[1], pmax[2] = max(pmax[0], qx), max(pmax[1], qy), max(pmax[2], qz)
                    struct.pack_into("<3h", pos_buf, k * 6, qx, qy, qz)
                    struct.pack_into("<3h", nrm_buf, k * 6, nx, ny, nz)
                    struct.pack_into("<2f", uv_buf, k * 8, u, v)
                    shd_buf[k] = shd
                for k, idx_v in enumerate(dedup_idx):
                    struct.pack_into("<H", idx_buf, k * 2, idx_v)
                attrs = {
                    "POSITION": store(bytes(pos_buf), componentType=5122, count=nv, type="VEC3", min=pmin, max=pmax),
                    "NORMAL": store(bytes(nrm_buf), componentType=5122, count=nv, type="VEC3"),
                    "TEXCOORD_0": store(bytes(uv_buf), componentType=5126, count=nv, type="VEC2"),
                    "_SHADE": store(bytes(shd_buf), componentType=5121, count=nv, type="SCALAR"),
                }
                idx_acc = store(bytes(idx_buf), componentType=5123, count=ni, type="SCALAR")
                primitives.append({"attributes": attrs, "indices": idx_acc, "material": mat_idx_of[gmat]})
                total_tris += ni // 3
                dedup_verts.clear()
                dedup_idx.clear()
                v_map.clear()

            for t_start in range(0, len(verts), 3):
                if len(dedup_verts) > 65500:
                    flush_chunk()
                for k in range(3):
                    p_g, n_g, uv, shd = verts[t_start + k]
                    qx = max(-32767, min(32767, int(round(p_g[0] * inv_size))))
                    qy = max(-32767, min(32767, int(round(p_g[1] * inv_size))))
                    qz = max(-32767, min(32767, int(round(p_g[2] * inv_size))))
                    nx = max(-32767, min(32767, int(round(n_g[0] * 32767.0))))
                    ny = max(-32767, min(32767, int(round(n_g[1] * 32767.0))))
                    nz = max(-32767, min(32767, int(round(n_g[2] * 32767.0))))
                    key = (qx, qy, qz, nx // 128, ny // 128, nz // 128, int(round(uv[0] * 4096)), int(round(uv[1] * 4096)), shd // 4)
                    vi = v_map.get(key)
                    if vi is None:
                        vi = len(dedup_verts)
                        v_map[key] = vi
                        dedup_verts.append((qx, qy, qz, nx, ny, nz, uv[0], uv[1], shd))
                    dedup_idx.append(vi)
            flush_chunk()

        node: dict[str, Any] = {
            "name": gname,
            "mesh": len(meshes),
            "extras": {"size": round(size, 6)},
        }
        if is_moving:
            node["translation"] = [round(pivot_gltf[0], 6), round(pivot_gltf[1], 6), round(pivot_gltf[2], 6)]
            # Propagate moving-part hinge extras.
            src = objs[0]
            for ek in ("axis", "min_deg", "max_deg", "axis2", "min2_deg", "max2_deg", "sense"):
                if ek in src:
                    val = src[ek]
                    node["extras"][ek] = list(val) if hasattr(val, "__len__") and not isinstance(val, str) else val
        if gname.startswith("screen_"):
            node["extras"]["uv"] = "u 0 left to 1 right, v 0 top to 1 bottom as the driver sees it"
        meshes.append({"primitives": primitives})
        nodes.append(node)

    # Export `loc_*` empties.
    for emp in info["locators"]:
        p_g = blender_to_gltf(emp.matrix_world.translation)
        lnode: dict[str, Any] = {"name": emp.name, "translation": [round(c, 6) for c in p_g]}
        if "note" in emp:
            lnode["extras"] = {"note": str(emp["note"])}
        nodes.append(lnode)

    blob.extend(bytes(-len(blob) % 4))
    doc = {
        "asset": {"version": "2.0", "generator": "guns-only workshop build.py"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": m} for m in glb_mats],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    glb_bytes = (
        struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
        + struct.pack("<I4s", len(text), b"JSON")
        + text
        + struct.pack("<I4s", len(blob), b"BIN\0")
        + bytes(blob)
    )
    out_glb.write_bytes(glb_bytes)
    print(
        f"Exported {out_glb.name}: {total_tris:,} tris, {len(nodes)} nodes, {len(glb_bytes) / 1024:.0f} KB | "
        f"{out_color.name}: {out_color.stat().st_size / 1024:.0f} KB | "
        f"{out_detail.name}: {out_detail.stat().st_size / 1024:.0f} KB"
    )


# =============================================================================
# CLI ENTRY POINT
# =============================================================================


def resolve_layout(name_or_path: str) -> Path:
    p = Path(name_or_path)
    if p.is_file():
        return p.resolve()
    cand = LAYOUTS_DIR / f"{name_or_path}.toml"
    if cand.is_file():
        return cand
    raise SystemExit(f"ERROR: layout '{name_or_path}' not found (checked {p} and {cand})")


def _static_group_name(obj: bpy.types.Object) -> str:
    """Assign each static mesh object to a semantic group matching finish.py UV priority tiers."""
    g = str(obj.get("ws_glb_node", "static"))
    if g != "static":
        return g
    low = obj.name.lower()
    if any(k in low for k in (
        "tachometer", "speedometer", "fuel_gauge", "temp_gauge", "gear_indicator",
        "cluster_warnings", "switch", "dimmer", "radio", "hvac", "vent", "column_stalks",
        "ignition", "label", "placard", "cup_holder",
    )):
        return "panel_cluster"
    if any(k in low for k in ("glove_box", "grab_handle", "work_gloves", "map", "dash")):
        return "dash_coaming"
    if any(k in low for k in ("door_", "belt_")):
        return "doors_trim"
    if "seat" in low:
        return "seat_bench"
    return "floor_rear"


def _join_mesh_objects(objs: list[bpy.types.Object], target_name: str, force_material: str | None = None) -> bpy.types.Object:
    """Bake world transforms into vertices and join `objs` into one Blender mesh named `target_name`."""
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    primary = objs[0]
    bpy.context.view_layer.objects.active = primary
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    primary = bpy.context.view_layer.objects.active
    primary.name = target_name
    primary.data.name = target_name
    if force_material is not None:
        mat = bpy.data.materials.get(force_material) or bpy.data.materials.new(name=force_material)
        primary.data.materials.clear()
        primary.data.materials.append(mat)
    for k in ("ws_role", "ws_glb_node", "size_m"):
        if k in primary:
            del primary[k]
    return primary


def prepare_for_finish(info: dict[str, Any]) -> None:
    """Consolidate assembled objects into clean GLB-named Blender objects ready for tools/workshop/finish.py:
    - Static parts grouped into UV-priority tiers (`panel_cluster`, `dash_coaming`, `doors_trim`, `seat_bench`, `floor_rear`)
    - Glass merged into a single `canopy_glass` object with material `canopy_glass`
    - Screens renamed cleanly to `screen_*` with material `screen` and baked transforms
    - Moving parts renamed cleanly to their GLB node names preserving exact local pivot & hinge extras
    """
    meshes = [o for o in list(bpy.data.objects) if o.type == "MESH"]
    grouped: dict[str, list[bpy.types.Object]] = {}
    moving: dict[str, list[bpy.types.Object]] = {}
    screens: dict[str, list[bpy.types.Object]] = {}
    glass: list[bpy.types.Object] = []

    for o in meshes:
        gname = str(o.get("ws_glb_node", "static"))
        if gname == "canopy_glass":
            glass.append(o)
        elif gname.startswith("screen_"):
            screens.setdefault(gname, []).append(o)
        elif gname in ("static", "dash_coaming", "floor_rear"):
            grouped.setdefault(_static_group_name(o), []).append(o)
        else:
            moving.setdefault(gname, []).append(o)

    for gname, objs in sorted(grouped.items()):
        _join_mesh_objects(objs, gname)

    if glass:
        _join_mesh_objects(glass, "canopy_glass", force_material="canopy_glass")

    for sname, objs in sorted(screens.items()):
        obj = _join_mesh_objects(objs, sname, force_material="screen")
        obj["uv"] = "u 0 left to 1 right, v 0 top to 1 bottom as the driver sees it"

    for mname, objs in sorted(moving.items()):
        if len(objs) == 1:
            o = objs[0]
            o.name = mname
            o.data.name = mname
            for k in ("ws_role", "ws_glb_node", "size_m"):
                if k in o:
                    del o[k]
        else:
            # Join multiple pieces sharing one moving node around the first object's pivot.
            pivot_inv = objs[0].matrix_world.inverted()
            bpy.ops.object.select_all(action="DESELECT")
            for o in objs:
                o.select_set(True)
            bpy.context.view_layer.objects.active = objs[0]
            bpy.ops.object.join()
            o = bpy.context.view_layer.objects.active
            o.name = mname
            o.data.name = mname
            for k in ("ws_role", "ws_glb_node", "size_m"):
                if k in o:
                    del o[k]
            _ = pivot_inv


def export_light_from_uv_blend(uv_blend: Path, out_glb: Path, target_tris: int = 24000) -> int:
    """Create a TV/light LOD GLB from finish.py's UV-packed .blend so it shares the exact same
    `_color.webp` and `_detail.webp` textures while staying compact and fast on Apple TV.
    """
    bpy.ops.wm.open_mainfile(filepath=str(uv_blend))
    # Import finish.py helpers (read-only reuse).
    if str(HERE) not in sys.path:
        sys.path.insert(0, str(HERE))
    import finish as fin_mod  # noqa: E402

    meshes = [o for o in bpy.data.objects if o.type == "MESH" and not o.name.startswith("_ws_")]
    before = count_tris(meshes)
    if before > target_tris:
        # Decimate heavy static/trim meshes first; keep screens, needles, glass, and tiny switches intact.
        keep_exact = {"canopy_glass", "needle_speed", "needle_rpm", "needle_fuel", "needle_temp", "hanging", "ignition_key"}
        decimatable = [
            o for o in meshes
            if not o.name.startswith("screen_") and o.name not in keep_exact and len(o.data.polygons) > 120
        ]
        dec_tris = count_tris(decimatable)
        fixed_tris = before - dec_tris
        ratio = max(0.10, min(0.95, (target_tris - fixed_tris) / max(1, dec_tris)))
        for o in decimatable:
            low = o.name.lower()
            # Preserve silhouette on wheel and cluster; decimate rear/floor/seat more aggressively for TV.
            r_obj = min(0.95, ratio * (1.35 if ("wheel" in low or "panel" in low or "dash" in low) else 0.72))
            mod = o.modifiers.new("DecimateLOD", "DECIMATE")
            mod.decimate_type = "COLLAPSE"
            mod.ratio = max(0.08, r_obj)
            mod.use_collapse_triangulate = True
            mod.delimit = {"UV", "MATERIAL"}
            deps = bpy.context.evaluated_depsgraph_get()
            ev = o.evaluated_get(deps)
            new_mesh = bpy.data.meshes.new_from_object(ev)
            o.modifiers.remove(mod)
            old_mesh = o.data
            o.data = new_mesh
            bpy.data.meshes.remove(old_mesh)
    after = count_tris(meshes)

    baked_names: set[str] = set()
    kept_names: set[str] = set()
    for o in meshes:
        cname = fin_mod._strip_blender_suffix(o.name)
        if cname.startswith("screen_") or cname in ("canopy_glass", "hud_glass"):
            kept_names.add(cname)
        else:
            baked_names.add(cname)

    fin_mod.write_packed_glb(out_glb, None, b"", baked_names, kept_names)
    print(f"[light] {uv_blend.name} -> {out_glb.name}: {before:,} -> {after:,} tris ({out_glb.stat().st_size / 1e3:.0f} kB)")
    return after


def bake_clean_and_pack(
    uv_blend: Path,
    out_color: Path,
    out_detail: Path,
    size: int = 2048,
    samples: int = 8,
    threads: int = 12,
    margin_px: int = 4,
) -> None:
    """Re-bake Color/Roughness/Metallic/AO/Normal from a UV-packed `.blend` onto ONE unified
    temporary copy of all opaque meshes so Blender's bake margin uses a single global coverage
    mask and NEVER bleeds one object's colours onto an adjacent object's UV islands.
    Also packs `_color.webp` + `_detail.webp` tightly (<= 2.5 MB together) while preserving crisp detail.
    """
    bpy.ops.wm.open_mainfile(filepath=str(uv_blend))
    if str(HERE) not in sys.path:
        sys.path.insert(0, str(HERE))
    import finish as fin_mod  # noqa: E402
    import numpy as np  # noqa: E402

    bake_objs: list[bpy.types.Object] = []
    hidden_glass: list[bpy.types.Object] = []
    for o in bpy.data.objects:
        if o.type != "MESH" or o.name.startswith("_ws_"):
            continue
        cname = fin_mod._strip_blender_suffix(o.name)
        mats = [m.name for m in o.data.materials if m is not None]
        is_keep = fin_mod._is_keep_uv_node(cname, set()) or (bool(mats) and all(fin_mod._is_keep_uv_mat(m) for m in mats))
        if is_keep:
            o.hide_render = True
            hidden_glass.append(o)
        else:
            bake_objs.append(o)

    # Duplicate all opaque objects and join the duplicates into ONE mesh in world space so Cycles
    # computes one global UV island coverage mask (zero cross-object margin bleed!).
    dups: list[bpy.types.Object] = []
    col = bpy.context.scene.collection
    for o in bake_objs:
        d = o.copy()
        d.data = o.data.copy()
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
    col_lin_rgb = fin_mod._dilate_margin(col_lin[..., :3], col_mask, margin_px, (0.04, 0.045, 0.05))
    col_rgb = np.clip(np.round(fin_mod._linear_to_srgb_arr(col_lin_rgb) * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._link_emit_channel(m, "Roughness")
    rgh_lin, rgh_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "EMIT", samples=max(4, samples // 2),
                                           margin_px=0, is_float=True, colorspace="Non-Color")
    rgh_dil = fin_mod._dilate_margin(rgh_lin[..., :1], rgh_mask, margin_px, (0.62,))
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
    ao_dil = fin_mod._dilate_margin(ao_lin[..., :1], ao_mask, margin_px, (0.88,))
    ao_u8 = np.clip(np.round(ao_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)

    for m in bake_mats:
        fin_mod._restore_bsdf_output(m)
    nrm, nrm_mask = fin_mod._bake_pass([unified], bake_mats, size, size, "NORMAL", samples=max(6, samples),
                                       margin_px=0, is_float=False, colorspace="Non-Color")
    nrm_dil = fin_mod._dilate_margin(nrm[..., :2], nrm_mask, margin_px, (0.5, 0.5))
    nx_u8 = np.clip(np.round(nrm_dil[..., 0] * 255.0), 0, 255).astype(np.uint8)
    ny_u8 = np.clip(np.round(nrm_dil[..., 1] * 255.0), 0, 255).astype(np.uint8)

    # Quantize roughness & detail cleanly so lossless 2048x2048 detail WebP stays crisp and compact (pair <= 1.2 MB).
    color_rgba = np.dstack([col_rgb, np.clip((rgh_u8.astype(np.int32) + 8) // 16 * 16, 0, 255).astype(np.uint8)])
    detail_raw = np.dstack([nx_u8, ny_u8, ao_u8, met_u8])

    tmp_c = out_color.with_suffix(".tmp.npy")
    tmp_d = out_detail.with_suffix(".tmp.npy")
    np.save(tmp_c, color_rgba)
    np.save(tmp_d, detail_raw)
    code = (
        "import sys, numpy as np; from PIL import Image, ImageFilter\n"
        "c = np.load(sys.argv[1]); d0 = np.load(sys.argv[2])\n"
        "Image.fromarray(c, 'RGBA').save(sys.argv[3], 'WEBP', quality=72, method=6, alpha_quality=100, exact=True)\n"
        "r, g, b, a = Image.fromarray(d0, 'RGBA').split()\n"
        "r = r.filter(ImageFilter.GaussianBlur(radius=1.1))\n"
        "g = g.filter(ImageFilter.GaussianBlur(radius=1.1))\n"
        "b = b.filter(ImageFilter.GaussianBlur(radius=1.1))\n"
        "d = np.stack([np.asarray(r), np.asarray(g), np.asarray(b), np.asarray(a)], axis=-1).astype(np.int32)\n"
        "for ch in (0, 1):\n"
        "    v = d[..., ch] - 128\n"
        "    v = np.where(np.abs(v) <= 8, 0, (v + np.sign(v) * 8) // 16 * 16)\n"
        "    d[..., ch] = np.clip(128 + v, 0, 255)\n"
        "d[..., 2] = np.clip((d[..., 2] + 8) // 16 * 16, 0, 255)\n"
        "d[..., 3] = np.clip((d[..., 3] + 16) // 32 * 32, 0, 255)\n"
        "Image.fromarray(d.astype(np.uint8), 'RGBA').save(sys.argv[4], 'WEBP', lossless=True, exact=True, method=6)\n"
    )
    subprocess.run([_pyenv_python(), "-c", code, str(tmp_c), str(tmp_d), str(out_color), str(out_detail)], check=True)
    tmp_c.unlink(missing_ok=True)
    tmp_d.unlink(missing_ok=True)
    tot = (out_color.stat().st_size + out_detail.stat().st_size) / 1e6
    print(
        f"[bake-clean] {out_color.name} ({out_color.stat().st_size / 1e3:.0f} kB) + "
        f"{out_detail.name} ({out_detail.stat().st_size / 1e3:.0f} kB) = {tot:.2f} MB"
    )


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build a workshop interior from a TOML layout.")
    parser.add_argument("layout", help="Layout name (in tools/workshop/layouts/) or path to .toml file")
    parser.add_argument("--lod", choices=("full", "light"), default="full", help="Level of detail to build")
    parser.add_argument("--look", action="store_true", help="Render quick Cycles preview from the seat (< 1 min)")
    parser.add_argument("--views", action="store_true", help="With --look, also render wide, cluster, and floor angles")
    parser.add_argument("--export", action="store_true", help="Export quantized GLB + WebP textures into core/assets/models/")
    parser.add_argument("--size", type=int, default=2048, help="Atlas size in px (default: 2048)")
    parser.add_argument("--samples", type=int, default=8, help="Cycles bake samples (default: 8)")
    parser.add_argument("--light-tris", type=int, default=24000, help="Target triangle count for shared-UV _light.glb")
    parser.add_argument("--no-light", action="store_true", help="Skip generating shared-UV _light.glb after finish")
    parser.add_argument("--rebake-uv", action="store_true", help="Re-bake clean textures from existing *_uv.blend without re-packing UVs")
    parser.add_argument("--out-dir", type=Path, default=None, help="Output directory for .blend / preview renders")
    parser.add_argument("--skip-validate", action="store_true", help="Skip placement validation (debug only)")
    args = parser.parse_args(argv)

    layout_path = resolve_layout(args.layout)
    if args.rebake_uv:
        data = tomllib.loads(layout_path.read_text())
        name = data.get("meta", {}).get("name", layout_path.stem)
        out_dir = args.out_dir or (SHOP_OUT / name)
        uv_blend = out_dir / f"{name}_uv.blend"
        bake_clean_and_pack(
            uv_blend,
            MODELS_DIR / f"{name}_color.webp",
            MODELS_DIR / f"{name}_detail.webp",
            size=args.size,
            samples=args.samples,
            threads=int(os.environ.get("WORKSHOP_THREADS", "12")),
        )
        return 0

    info = assemble_layout(layout_path, lod=args.lod, skip_validate=args.skip_validate)
    out_dir = args.out_dir or (SHOP_OUT / info["name"])
    out_dir.mkdir(parents=True, exist_ok=True)

    if args.look:
        render_look(info, out_dir, extra_views=args.views)
        return 0

    # Prepare clean GLB-named objects (grouped static tiers, single canopy_glass, clean moving pivots & screens).
    prepare_for_finish(info)

    # Save .blend with recipe-named materials for finish.py / review.
    blend_suffix = "_light" if args.lod == "light" else ""
    blend_path = out_dir / f"{info['name']}{blend_suffix}.blend"
    bpy.ops.wm.save_as_mainfile(filepath=str(blend_path))
    print(f"Saved {blend_path}")

    # Hand off to shop-surface's materials.py + finish.py (using finish.py's UV atlas & GLB writer,
    # plus unified single-mask baking so neighboring objects never bleed across UV islands).
    finish_py = HERE / "finish.py"
    if finish_py.is_file():
        target_dir = MODELS_DIR if args.lod == "full" else out_dir
        stem = info["name"] if args.lod == "full" else f"{info['name']}_light"
        out_glb = target_dir / f"{stem}.glb"
        uv_blend = out_dir / f"{stem}_uv.blend"
        if str(HERE) not in sys.path:
            sys.path.insert(0, str(HERE))
        import finish as fin_mod  # noqa: E402
        import materials as mat_mod  # noqa: E402

        mat_mod.apply_scene_recipes(cc0_dir=mat_mod.CC0_DEFAULT)
        bake_objs: list[bpy.types.Object] = []
        baked_names: set[str] = set()
        kept_names: set[str] = set()
        for o in bpy.data.objects:
            if o.type != "MESH" or o.name.startswith("_ws_"):
                continue
            cname = fin_mod._strip_blender_suffix(o.name)
            mats = [m.name for m in o.data.materials if m is not None]
            if fin_mod._is_keep_uv_node(cname, set()) or (bool(mats) and all(fin_mod._is_glass_or_screen_mat(m) for m in mats)):
                kept_names.add(cname)
            else:
                bake_objs.append(o)
                baked_names.add(cname)
        uv_margin = max(4, int(round(4 * (args.size / 2048.0))))
        fin_mod.build_uv_atlas(bake_objs, args.size, swatches=None, margin_px=uv_margin)
        bpy.ops.wm.save_as_mainfile(filepath=str(uv_blend))
        fin_mod.write_packed_glb(out_glb, None, b"", baked_names, kept_names)
        bake_clean_and_pack(
            uv_blend,
            target_dir / f"{stem}_color.webp",
            target_dir / f"{stem}_detail.webp",
            size=args.size,
            samples=args.samples,
            threads=int(os.environ.get("WORKSHOP_THREADS", "12")),
        )
        if args.lod == "full" and not args.no_light and uv_blend.is_file():
            export_light_from_uv_blend(uv_blend, target_dir / f"{stem}_light.glb", target_tris=args.light_tris)
        return 0

    if args.export:
        target_dir = MODELS_DIR if args.lod == "full" else out_dir
        stem = info["name"] if args.lod == "full" else f"{info['name']}_light"
        export_finished_glb(
            info,
            target_dir / f"{stem}.glb",
            target_dir / f"{stem}_color.webp",
            target_dir / f"{stem}_detail.webp",
        )
    else:
        print("Note: tools/workshop/finish.py not yet present; saved .blend (pass --export for fallback GLB+WebP export).")
    return 0


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    raise SystemExit(main(argv))
