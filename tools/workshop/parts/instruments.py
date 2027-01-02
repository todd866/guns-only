"""Instrument shelf parts: round gauges, MFD screens, warning strips, digital windows, compass.

All dimensions are true millimetres converted to metres (`MM`).
Mounting plane is Y = 0; fronts face +Y (toward the eye).
"""

from __future__ import annotations

import math
from typing import Sequence

import bpy
from mathutils import Matrix

from .common import MM, PartBuilder, ensure_collection, set_role


def round_gauge(
    diameter_mm: float = 80.0,
    lod: str = "full",
    face_recipe: str = "screen",
    bezel_recipe: str = "paint_crinkle:#22262b,0.25",
    ring_recipe: str = "metal_anodised:#3a4046,0.2",
    glass: bool = True,
    with_needle: bool = False,
    needle_recipe: str = "paint_gloss:#d94c1a,0.1",
    mounting_ears: bool = True,
    depth_mm: float = 38.0,
    name: str = "round_gauge",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Standard round instrument (80, 57, 40 mm or automotive size) with bezel, gasket, glass, and face.

    Returns `[housing_and_bezel, face_obj]` plus optional `[glass_obj]` and `[needle_obj]`.
    """
    col = collection or ensure_collection()
    r_nom = (diameter_mm * 0.5) * MM
    r_face = r_nom * 0.86
    r_gasket = r_nom * 0.96
    r_out = r_nom * 1.04
    depth = depth_mm * MM
    bezel_h = max(4.0, min(9.0, diameter_mm * 0.085)) * MM
    recess = max(3.5, min(8.0, diameter_mm * 0.075)) * MM

    pb = PartBuilder(lod)
    segs = 36 if diameter_mm >= 70 else 28

    # Rear cylindrical instrument can recessed behind the dial face (-depth to -recess).
    pb.cyl((0, -depth, 0), (0, -recess - 0.5 * MM, 0), r_nom * 0.96, r_nom * 0.96, segs=segs, recipe="metal_anodised:#2a2e33", bevel=0.001)

    # Optional 4 corner mounting ears & screws around the outer bezel (keeping center aperture open!).
    if mounting_ears:
        ear_off = r_nom * 0.84
        ear_r = max(5.5, r_nom * 1000.0 * 0.28) * MM
        sr = max(1.8, min(3.0, diameter_mm * 0.036)) * MM
        for sx in (-1, 1):
            for sz in (-1, 1):
                ex, ez = sx * ear_off, sz * ear_off
                pb.cyl((ex, -2.6 * MM, ez), (ex, 2.2 * MM, ez), ear_r, ear_r * 0.96, segs=14, recipe=bezel_recipe, bevel=1.0 * MM)
                pb.screw_head((ex, 2.2 * MM, ez), sr, 1.8 * MM, "metal_bare:#8e949a")
        # Backing collar tying the 4 ears cleanly behind the dial face.
        pb.ring_bezel((0, 0, 0), r_face * 0.98, r_out * 1.03, -2.6 * MM, 2.2 * MM, segs=segs, recipe=bezel_recipe, chamfer=1.0 * MM)

    # Dark rubber gasket ring creating a crisp shadow gap between panel/flange and bezel.
    pb.ring_bezel((0, 0, 0), r_face * 1.01, r_gasket * 1.03, 0.0, 2.8 * MM, segs=segs, recipe="rubber:#191b1e", chamfer=0.6 * MM)

    # Outer stepped bevelled bezel ring catching a sharp highlight.
    pb.ring_bezel((0, 0, 0), r_face * 0.99, r_out, 2.2 * MM, bezel_h, segs=segs, recipe=bezel_recipe, chamfer=1.6 * MM)

    # Inner sloped collar ring stepping down to the dial face.
    pb.ring_bezel((0, 0, 0), r_face * 0.96, r_face * 1.02, -recess + 0.5 * MM, bezel_h - 1.2 * MM, segs=segs, recipe=ring_recipe, chamfer=0.8 * MM)

    body_obj = pb.build(name, collection=col)
    objs: list[bpy.types.Object] = [body_obj]

    # Dial face as its own object with clean 0..1 screen UVs.
    fb = PartBuilder(lod)
    fb.disc_screen((0, -recess + 0.4 * MM, 0), r_face * 0.99, segs=segs, recipe=face_recipe)
    face_obj = fb.build(f"{name}_face", collection=col, weighted=False)
    set_role(face_obj, "screen_face", size_m=[r_face * 2.0, r_face * 2.0])
    objs.append(face_obj)

    # Optional 3D moving needle centred at the dial spindle.
    if with_needle:
        nb = PartBuilder(lod)
        ny = -recess + 2.4 * MM
        n_len = r_face * 0.80
        tail = r_face * 0.24
        w_base = max(1.6, diameter_mm * 0.028) * MM
        w_tip = max(0.7, diameter_mm * 0.011) * MM
        # Tapered needle blade pointing +Z (12 o'clock at rest).
        pts_n = [
            (-w_base, -tail),
            (w_base, -tail),
            (w_tip, n_len),
            (-w_tip, n_len),
        ]
        nb.prism_xz(pts_n, ny - 0.5 * MM, ny + 0.5 * MM, needle_recipe, bevel=0.25 * MM, segs=1)
        hub_r = max(4.2, diameter_mm * 0.085) * MM
        nb.cyl((0, ny - 1.2 * MM, 0), (0, ny + 1.8 * MM, 0), hub_r, hub_r * 0.86, segs=16, recipe="paint_crinkle:#1c1e22", bevel=0.6 * MM)
        nb.cyl((0, ny + 1.6 * MM, 0), (0, ny + 2.2 * MM, 0), hub_r * 0.42, hub_r * 0.36, segs=12, recipe="metal_chrome", bevel=0.2 * MM)
        needle_obj = nb.build(f"{name}_needle", collection=col, location=(0.0, 0.0, 0.0))
        set_role(needle_obj, "needle", axis=[0.0, 0.0, 1.0], min_deg=-130.0, max_deg=130.0)
        objs.append(needle_obj)

    # Optional thin protective cover glass.
    if glass:
        gb = PartBuilder(lod)
        gb.disc_screen((0, bezel_h - 2.0 * MM, 0), r_face * 1.005, segs=segs, recipe="glass_dial")
        glass_obj = gb.build(f"{name}_glass", collection=col, weighted=False)
        set_role(glass_obj, "glass")
        objs.append(glass_obj)

    return objs


def mfd_screen(
    width_mm: float = 146.0,
    height_mm: float = 142.0,
    buttons_per_side: int = 5,
    lod: str = "full",
    face_recipe: str = "screen",
    frame_recipe: str = "paint_satin:#3c4147,0.25",
    name: str = "mfd_screen",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Multi-function display bezel with 12 mm perimeter push buttons, corner rockers, and recessed screen."""
    col = collection or ensure_collection()
    w = width_mm * MM
    h = height_mm * MM
    border = 21.0 * MM
    sw = w - 2.0 * border
    sh = h - 2.0 * border
    bezel_d = 12.0 * MM

    pb = PartBuilder(lod)
    # Recessed chassis box behind panel.
    pb.box((0, -24.0 * MM, 0), (w - 4.0 * MM, 48.0 * MM, h - 4.0 * MM), "metal_anodised:#2b3036", bevel=1.5 * MM)
    # Four bezel frame bars around the recessed screen opening.
    top_z = (h - border) * 0.5
    side_x = (w - border) * 0.5
    pb.box((0, bezel_d * 0.5, top_z), (w, bezel_d, border), frame_recipe, bevel=1.8 * MM)
    pb.box((0, bezel_d * 0.5, -top_z), (w, bezel_d, border), frame_recipe, bevel=1.8 * MM)
    pb.box((side_x, bezel_d * 0.5, 0), (border, bezel_d, sh + 2.0 * MM), frame_recipe, bevel=1.8 * MM)
    pb.box((-side_x, bezel_d * 0.5, 0), (border, bezel_d, sh + 2.0 * MM), frame_recipe, bevel=1.8 * MM)

    # Dark inner shadow liner around display aperture.
    liner_w = 2.5 * MM
    pb.box((0, 3.0 * MM, sh * 0.5 + liner_w * 0.4), (sw + 2 * liner_w, 8.0 * MM, liner_w), "rubber:#181a1d", bevel=0.4 * MM)
    pb.box((0, 3.0 * MM, -sh * 0.5 - liner_w * 0.4), (sw + 2 * liner_w, 8.0 * MM, liner_w), "rubber:#181a1d", bevel=0.4 * MM)
    pb.box((sw * 0.5 + liner_w * 0.4, 3.0 * MM, 0), (liner_w, 8.0 * MM, sh), "rubber:#181a1d", bevel=0.4 * MM)
    pb.box((-sw * 0.5 - liner_w * 0.4, 3.0 * MM, 0), (liner_w, 8.0 * MM, sh), "rubber:#181a1d", bevel=0.4 * MM)

    # 12 mm perimeter push buttons on all 4 sides.
    btn_s = 11.5 * MM
    btn_d = 4.5 * MM
    for i in range(buttons_per_side):
        t = ((i + 0.5) / buttons_per_side - 0.5) * 0.84
        bx = t * sw
        bz = t * sh
        for sz in (-1, 1):
            pb.box((bx, bezel_d + 0.8 * MM, sz * top_z), (btn_s + 2.2 * MM, 1.8 * MM, btn_s + 2.2 * MM), "rubber:#1a1c20", bevel=0.5 * MM, segs=1)
            pb.box((bx, bezel_d + btn_d * 0.5, sz * top_z), (btn_s, btn_d, btn_s), "plastic_hard:#2d3137,0.3", bevel=1.2 * MM)
        for sx in (-1, 1):
            pb.box((sx * side_x, bezel_d + 0.8 * MM, bz), (btn_s + 2.2 * MM, 1.8 * MM, btn_s + 2.2 * MM), "rubber:#1a1c20", bevel=0.5 * MM, segs=1)
            pb.box((sx * side_x, bezel_d + btn_d * 0.5, bz), (btn_s, btn_d, btn_s), "plastic_hard:#2d3137,0.3", bevel=1.2 * MM)

    # Corner brightness/gain rockers and mounting screws.
    for sx in (-1, 1):
        for sz in (-1, 1):
            pb.box((sx * (w * 0.5 - 9.5 * MM), bezel_d + 2.2 * MM, sz * (h * 0.5 - 9.5 * MM)), (9.0 * MM, 4.5 * MM, 11.0 * MM), "plastic_hard:#484d54", bevel=1.0 * MM, segs=1)

    body_obj = pb.build(name, collection=col)

    fb = PartBuilder(lod)
    fb.quad_screen((0, 2.2 * MM, 0), sw, sh, recipe=face_recipe)
    face_obj = fb.build(f"{name}_face", collection=col, weighted=False)
    set_role(face_obj, "screen_face", size_m=[sw, sh])
    return [body_obj, face_obj]


def warning_strip(
    count: int = 6,
    width_mm: float = 144.0,
    height_mm: float = 22.0,
    colors: Sequence[str] | None = None,
    lod: str = "full",
    name: str = "warning_strip",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Strip of recessed annunciator / warning lamps separated by dark septa."""
    col = collection or ensure_collection()
    if colors is None:
        palette = ["#c8261e", "#d88a18", "#d88a18", "#2d9846", "#2a7cc4", "#d88a18"]
        colors = [palette[i % len(palette)] for i in range(count)]
    w = width_mm * MM
    h = height_mm * MM
    pb = PartBuilder(lod)
    # Outer bevelled shroud.
    pb.box((0, 2.0 * MM, 0), (w, 10.0 * MM, h), "paint_crinkle:#202328", bevel=1.4 * MM)
    pb.box((0, 6.2 * MM, 0), (w - 5.0 * MM, 2.0 * MM, h - 5.0 * MM), "rubber:#16181b", bevel=0.4 * MM, segs=1)

    cell_w = (w - 10.0 * MM) / max(1, count)
    lens_w = cell_w - 2.4 * MM
    lens_h = h - 7.5 * MM
    for i in range(count):
        cx = (w - 10.0 * MM) * 0.5 - (i + 0.5) * cell_w
        c_hex = colors[i % len(colors)]
        pb.box((cx, 7.2 * MM, 0), (lens_w, 2.6 * MM, lens_h), f"lamp:{c_hex}", bevel=0.7 * MM, segs=1)

    # End mounting screws.
    for sx in (-1, 1):
        pb.screw_head((sx * (w * 0.5 - 2.6 * MM), 7.0 * MM, 0), 1.6 * MM, 1.2 * MM, "metal_bare")

    return [pb.build(name, collection=col)]


def digital_window(
    width_mm: float = 58.0,
    height_mm: float = 24.0,
    lod: str = "full",
    face_recipe: str = "screen",
    bezel_recipe: str = "plastic_hard:#282c31",
    glass: bool = True,
    name: str = "digital_window",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Recessed digital readout window (gear PRND, odometer, radio freq, clock)."""
    col = collection or ensure_collection()
    w = width_mm * MM
    h = height_mm * MM
    rim = 4.2 * MM
    sw = w - 2.0 * rim
    sh = h - 2.0 * rim

    pb = PartBuilder(lod)
    pb.box((0, -6.0 * MM, 0), (w - 2.0 * MM, 12.0 * MM, h - 2.0 * MM), "metal_anodised:#222529", bevel=1.0 * MM, segs=1)
    # Four frame bars.
    pb.box((0, 2.5 * MM, (h - rim) * 0.5), (w, 5.0 * MM, rim), bezel_recipe, bevel=1.0 * MM)
    pb.box((0, 2.5 * MM, -(h - rim) * 0.5), (w, 5.0 * MM, rim), bezel_recipe, bevel=1.0 * MM)
    pb.box(((w - rim) * 0.5, 2.5 * MM, 0), (rim, 5.0 * MM, sh + 1.0 * MM), bezel_recipe, bevel=1.0 * MM)
    pb.box((-(w - rim) * 0.5, 2.5 * MM, 0), (rim, 5.0 * MM, sh + 1.0 * MM), bezel_recipe, bevel=1.0 * MM)
    body = pb.build(name, collection=col)

    fb = PartBuilder(lod)
    fb.quad_screen((0, 0.8 * MM, 0), sw, sh, recipe=face_recipe)
    face = fb.build(f"{name}_face", collection=col, weighted=False)
    set_role(face, "screen_face", size_m=[sw, sh])
    objs = [body, face]

    if glass:
        gb = PartBuilder(lod)
        gb.quad_screen((0, 4.2 * MM, 0), sw + 1.0 * MM, sh + 1.0 * MM, recipe="glass_dial")
        gobj = gb.build(f"{name}_glass", collection=col, weighted=False)
        set_role(gobj, "glass")
        objs.append(gobj)
    return objs


def compass(
    lod: str = "full",
    name: str = "compass",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Wet-card magnetic standby compass (60 mm housing, hood, glass window, compass drum, lubber line)."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    # Cast black aluminum body cylinder + top dome + base bracket.
    pb.cyl((0, -24.0 * MM, -24.0 * MM), (0, -24.0 * MM, 26.0 * MM), 28.0 * MM, 28.0 * MM, segs=24, recipe="paint_crinkle:#22252a", bevel=2.5 * MM)
    pb.cyl((0, -24.0 * MM, 25.0 * MM), (0, -24.0 * MM, 33.0 * MM), 20.0 * MM, 12.0 * MM, segs=20, recipe="paint_crinkle:#22252a", bevel=2.0 * MM)
    # Mounting foot bracket.
    pb.box((0, -24.0 * MM, -29.0 * MM), (52.0 * MM, 28.0 * MM, 7.0 * MM), "metal_anodised:#32363c", bevel=1.2 * MM)
    for sx in (-1, 1):
        pb.screw_head((sx * 19.0 * MM, -10.0 * MM, -29.0 * MM), 2.5 * MM, 1.5 * MM, "metal_bare")
    # Open 4-bar viewing window frame + top glare hood (keeps compass drum & lubber line clearly visible!).
    pb.box((0, 2.0 * MM, 15.0 * MM), (44.0 * MM, 16.0 * MM, 4.5 * MM), "paint_crinkle:#1f2226", bevel=1.2 * MM)
    pb.box((0, 2.0 * MM, -7.5 * MM), (44.0 * MM, 12.0 * MM, 4.5 * MM), "paint_crinkle:#1f2226", bevel=1.2 * MM)
    for sx in (-1, 1):
        pb.box((sx * 20.0 * MM, 2.0 * MM, 4.0 * MM), (4.5 * MM, 12.0 * MM, 22.0 * MM), "paint_crinkle:#1f2226", bevel=1.0 * MM)
    pb.box((0, 8.0 * MM, 15.5 * MM), (44.0 * MM, 10.0 * MM, 3.5 * MM), "paint_crinkle:#1f2226", bevel=0.9 * MM)
    # Inner rotating compass card drum (visible through the open window!).
    pb.cyl((0, -16.0 * MM, -5.0 * MM), (0, -16.0 * MM, 13.0 * MM), 20.0 * MM, 20.0 * MM, segs=24, recipe="decal:#2e333a", bevel=0.5 * MM)
    # Crisp white vertical lubber line & compass degree ticks behind the glass.
    pb.box((0, 5.2 * MM, 4.0 * MM), (1.4 * MM, 1.0 * MM, 17.0 * MM), "lettering:#f0ece0", bevel=0.2 * MM, segs=1)
    for tx in (-11.0 * MM, -5.5 * MM, 5.5 * MM, 11.0 * MM):
        pb.box((tx, 4.2 * MM, 4.0 * MM), (1.0 * MM, 0.8 * MM, 8.0 * MM), "lettering:#d8d4c8", bevel=0.15 * MM, segs=1)
    # Compensator brass screw bosses below window.
    for sx in (-1, 1):
        pb.cyl((sx * 10.0 * MM, 4.0 * MM, -14.0 * MM), (sx * 10.0 * MM, 8.0 * MM, -14.0 * MM), 3.6 * MM, 3.6 * MM, segs=12, recipe="metal_bare:#b4985a", bevel=0.5 * MM)
    body = pb.build(name, collection=col)

    gb = PartBuilder(lod)
    gb.quad_screen((0, 7.4 * MM, 4.0 * MM), 36.0 * MM, 19.0 * MM, recipe="glass_dial")
    gobj = gb.build(f"{name}_glass", collection=col, weighted=False)
    set_role(gobj, "glass")
    return [body, gobj]
