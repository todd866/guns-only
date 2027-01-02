"""Render Cycles contact sheets of every part on the workshop shelf beside a hand-sized scale.

Run from the repository root:
    blender -b --factory-startup -t 12 --python tools/workshop/parts/sheet.py -- core/target/shop/shelf

Writes PNG contact sheets (one per category: instruments, controls, structure, larger_a, larger_b)
plus a JSON summary of full vs light triangle counts for every shelf entry.
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[3]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from tools.workshop.parts import MM, PartBuilder, make, recipe_material

# Hand-sized reference card: 185 mm tall x 85 mm wide x 8 mm thick (adult palm + fingers).
HAND_W_MM = 85.0
HAND_H_MM = 185.0

SHEETS: list[tuple[str, float, list[tuple[str, str, dict]]]] = [
    (
        "01_instruments",
        0.26,
        [
            ("Gauge 80mm", "round_gauge", {"diameter_mm": 80, "with_needle": True}),
            ("Gauge 57mm", "round_gauge", {"diameter_mm": 57, "with_needle": True}),
            ("Gauge 40mm", "round_gauge", {"diameter_mm": 40, "with_needle": True}),
            ("MFD Screen", "mfd_screen", {"width_mm": 146, "height_mm": 142}),
            ("Warning Strip", "warning_strip", {"count": 6}),
            ("Digital Window", "digital_window", {"width_mm": 64, "height_mm": 26}),
            ("Compass", "compass", {}),
        ],
    ),
    (
        "02_controls",
        0.22,
        [
            ("Toggle Bare", "toggle_switch", {"style": "bare"}),
            ("Toggle Guarded", "toggle_switch", {"style": "guarded"}),
            ("Toggle Lock", "toggle_switch", {"style": "lever_lock"}),
            ("Rotary Selector", "rotary_selector", {"positions": 4}),
            ("Knurled Knob", "knurled_knob", {"diameter_mm": 26}),
            ("Pointer Knob", "pointer_knob", {"diameter_mm": 20}),
            ("Push Button", "push_button", {"diameter_mm": 12}),
            ("Lit Button", "lit_push_button", {"color": "#d88a18"}),
            ("Thumb Wheel", "thumb_wheel", {}),
            ("Circuit Breaker", "circuit_breaker", {"popped": True}),
            ("CB Panel", "cb_panel", {"rows": 2, "cols": 6}),
            ("Ball Lever", "ball_lever", {}),
            ("T-Handle", "t_handle", {}),
            ("Guarded Handle", "guarded_handle", {}),
            ("Key Switch", "key_switch", {"with_key": True}),
            ("Slider", "slider_control", {}),
        ],
    ),
    (
        "03_structure",
        0.38,
        [
            ("Rail Plate", "rail_plate", {}),
            ("Blank Plate", "blank_plate", {}),
            ("Vent Grille", "vent_grille", {}),
            ("Louvre", "louvre", {}),
            ("Grab Handle", "grab_handle", {}),
            ("Hinge", "hinge", {}),
            ("Rivet Row", "rivet_row", {}),
            ("Screw", "screw", {"diameter_mm": 10}),
            ("Bracket", "bracket", {}),
            ("Tube Joint", "tube_joint", {}),
            ("Stitched Edge", "stitched_edge", {}),
            ("Panel Seam", "panel_seam", {}),
            ("Hose & Clamps", "hose_clamp", {}),
            ("Wire Loom", "wire_loom", {}),
            ("Speaker Grille", "speaker_grille", {}),
            ("Map Pocket", "map_pocket", {}),
            ("Fire Bottle", "fire_bottle", {}),
            ("Seat Belt", "seat_belt", {"drop_mm": 440}),
        ],
    ),
    (
        "04_larger_controls",
        0.65,
        [
            ("Stick Fighter", "stick_grip", {"style": "fighter"}),
            ("Stick Trainer", "stick_grip", {"style": "trainer"}),
            ("Stick Bush", "stick_grip", {"style": "bush"}),
            ("Throttle Quad", "throttle_quadrant", {"levers": 2}),
            ("Cyclic", "cyclic_collective", {"kind": "cyclic"}),
            ("Collective", "cyclic_collective", {"kind": "collective"}),
            ("Car Pedals", "pedals", {"style": "car"}),
            ("Rudder Pedals", "pedals", {"style": "rudder"}),
            ("Wheel Truck", "steering_wheel", {"style": "truck"}),
            ("Wheel Sport", "steering_wheel", {"style": "sport"}),
            ("Wheel Kart", "steering_wheel", {"style": "kart"}),
            ("Column Stalks", "column_stalks", {}),
            ("Shift Column", "gear_lever", {"style": "column"}),
            ("Shift Floor", "gear_lever", {"style": "floor"}),
            ("Range Lever", "gear_lever", {"style": "range"}),
            ("Hand Brake", "hand_brake", {"style": "lever"}),
        ],
    ),
    (
        "05_larger_cabin",
        1.15,
        [
            ("Truck Bench", "seat", {"style": "truck_bench", "width_mm": 1200}),
            ("Rally Bucket", "seat", {"style": "rally_bucket"}),
            ("Ejection Seat", "seat", {"style": "ejection"}),
            ("Bush Seat", "seat", {"style": "bush"}),
            ("Sun Visor", "sun_visor", {}),
            ("Mirror", "rearview_mirror", {}),
            ("Door Card", "door_card", {"length_mm": 900, "height_mm": 500}),
            ("Air Vent", "air_vent", {}),
            ("Radio 90s", "radio_unit", {}),
            ("Heater Panel", "heater_controls", {}),
            ("Glove Box", "glove_box", {}),
            ("Cup Holder", "cup_holder", {"with_cup": True}),
            ("2-Way Radio", "two_way_radio", {}),
            ("Thermos", "thermos", {}),
            ("Work Gloves", "work_gloves", {}),
            ("Folded Map", "folded_map", {}),
            ("Floor Mat", "rubber_floor_mat", {}),
            ("Wiper Arm", "wiper_arm", {}),
        ],
    ),
]


def count_tris(objs: list[bpy.types.Object]) -> int:
    total = 0
    for o in objs:
        if o.type == "MESH":
            o.data.calc_loop_triangles()
            total += len(o.data.loop_triangles)
    return total


def bbox_world(objs: list[bpy.types.Object]) -> tuple[Vector, Vector]:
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


def add_hand_scale(x: float, z: float) -> bpy.types.Object:
    """Create a 185 x 85 mm hand-sized reference silhouette card with 50 mm ticks beside the sheet."""
    pb = PartBuilder("full")
    pb.box((0, 0, 0), (HAND_W_MM * MM, 4 * MM, HAND_H_MM * MM), "decal:#c9a66b,0.2", bevel=2.0 * MM)
    # 50 mm horizontal graduation bars across the scale card.
    for k in (-1, 0, 1):
        pb.box((0, 2.5 * MM, k * 50 * MM), (HAND_W_MM * 0.85 * MM, 1.0 * MM, 2.0 * MM), "rubber:#222428", bevel=0.2 * MM, segs=1)
    return pb.build("hand_scale", location=(x, 0.0, z))


def add_label(text: str, loc: tuple[float, float, float], size: float) -> bpy.types.Object:
    curve = bpy.data.curves.new(name=f"lbl_{text}", type="FONT")
    curve.body = text
    curve.size = size
    curve.align_x = "CENTER"
    curve.align_y = "TOP"
    obj = bpy.data.objects.new(f"lbl_{text}", curve)
    obj.location = loc
    obj.rotation_euler = (math.radians(90.0), 0.0, math.radians(180.0))
    obj.data.materials.append(recipe_material("lettering:#e8e4d8"))
    bpy.context.scene.collection.objects.link(obj)
    return obj


def setup_studio(cx: float, cz: float, span_x: float, span_z: float, out_path: Path) -> None:
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 36
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.render.resolution_x = 1600
    scene.render.resolution_y = 1000
    scene.render.filepath = str(out_path)
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.exposure = -0.35

    # Neutral mid-dark studio backdrop plane behind Y = -0.15 * span.
    back_y = -max(0.35, span_x * 0.22)
    pb = PartBuilder("light")
    pb.box((cx, back_y - 0.02, cz), (span_x * 2.2, 0.02, span_z * 2.4), "paint_satin:#32363c,0.1", bevel=0.0, segs=0)
    pb.build("studio_backdrop", weighted=False)

    # Soft neutral workshop lighting: crisp raking key + subtle cool fill to show bevel highlights.
    world = bpy.data.worlds.new("studio_world")
    scene.world = world
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs[0].default_value = (0.08, 0.10, 0.13, 1.0)
    bg.inputs[1].default_value = 0.45

    dist = max(span_x, span_z) * 1.45
    lights = [
        ("key", (cx - span_x * 0.65, dist * 0.85, cz + span_z * 0.72), dist * 0.42, 34.0 * dist * dist, (1.0, 0.96, 0.90)),
        ("fill", (cx + span_x * 0.75, dist * 0.85, cz - span_z * 0.25), dist * 0.85, 8.0 * dist * dist, (0.76, 0.86, 1.0)),
        ("rim", (cx, back_y + 0.15, cz + span_z * 0.88), dist * 0.35, 18.0 * dist * dist, (1.0, 0.95, 0.88)),
    ]
    for lname, lpos, lsize, energy, col in lights:
        ld = bpy.data.lights.new(lname, type="AREA")
        ld.size = lsize
        ld.energy = energy
        ld.color = col
        lo = bpy.data.objects.new(lname, ld)
        lo.location = lpos
        direction = Vector((cx, 0.0, cz)) - Vector(lpos)
        lo.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(lo)

    # Orthographic slight-3/4 camera looking toward -Y so bevels, depth, and silhouettes all read clearly.
    cam_data = bpy.data.cameras.new("sheet_cam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = max(span_x * 1.12, span_z * 1.60 * 1.12)
    cam_data.clip_start = 0.01
    cam_data.clip_end = 100.0
    cam = bpy.data.objects.new("sheet_cam", cam_data)
    cam_pos = Vector((cx + dist * 0.22, dist * 1.35, cz + dist * 0.20))
    cam.location = cam_pos
    cam.rotation_euler = (Vector((cx, 0.0, cz)) - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(cam)
    scene.camera = cam


def render_sheets(out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)
    summary: dict[str, dict[str, int]] = {}

    for sheet_name, cell, items in SHEETS:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        cols = 4 if len(items) <= 12 else 5
        rows = math.ceil((len(items) + 1) / cols)  # +1 for hand-size reference card

        # First measure light LOD counts in clean pass? Build & record both full & light counts.
        for idx, (label, part_name, opts) in enumerate(items):
            # Measure light count quickly in temporary objects then remove.
            light_objs = make(part_name, lod="light", name=f"tmp_l_{idx}", **opts)
            l_tris = count_tris(light_objs)
            for o in light_objs:
                m = o.data
                bpy.data.objects.remove(o, do_unlink=True)
                if m and m.users == 0:
                    bpy.data.meshes.remove(m)

            objs = make(part_name, lod="full", name=f"p_{idx}_{part_name}", **opts)
            f_tris = count_tris(objs)
            summary[f"{sheet_name}/{label}"] = {"full_tris": f_tris, "light_tris": l_tris}

            # Center part within its grid cell.
            lo, hi = bbox_world(objs)
            mid = (lo + hi) * 0.5
            r = idx // cols
            c = idx % cols
            gx = (cols - 1 - c) * cell
            gz = -r * cell
            # Slight rotation on parts that read better angled (e.g., seats, pedals, door cards).
            offset = Vector((gx - mid.x, -mid.y, gz - mid.z))
            for o in objs:
                o.location += offset
            add_label(f"{label} ({f_tris}/{l_tris})", (gx, 0.02, gz - cell * 0.41), cell * 0.055)

        # Place hand-size scale card (185 x 85 mm) in the last slot.
        h_idx = len(items)
        hr, hc = h_idx // cols, h_idx % cols
        hx, hz = (cols - 1 - hc) * cell, -hr * cell
        add_hand_scale(hx, hz)
        add_label("Hand Scale 185x85mm", (hx, 0.02, hz - cell * 0.41), cell * 0.055)

        cx = (cols - 1) * cell * 0.5
        cz = -(rows - 1) * cell * 0.5
        span_x = cols * cell + cell * 0.35
        span_z = rows * cell + cell * 0.35
        out_png = out_dir / f"{sheet_name}.png"
        setup_studio(cx, cz, span_x, span_z, out_png)
        bpy.ops.render.render(write_still=True)
        print(f"Rendered {out_png}")

    (out_dir / "summary.json").write_text(json.dumps(summary, indent=2))
    print(f"Wrote {out_dir / 'summary.json'} ({len(summary)} shelf entries)")


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    target = Path(argv[0]) if argv else ROOT / "core/target/shop/shelf"
    render_sheets(target)
