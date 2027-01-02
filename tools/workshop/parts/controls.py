"""Control shelf parts: toggles, rotaries, knobs, buttons, circuit breakers, levers, key switch, slider.

Real dimensions: 12 mm toggle nut, 17 mm bat lever, 12 mm push buttons, 146 mm CB panels.
Mounting plane is Y = 0; controls protrude toward +Y (toward the eye).
"""

from __future__ import annotations

import math
from typing import Sequence

import bpy
from mathutils import Matrix

from .common import MM, PartBuilder, ensure_collection, set_role


def toggle_switch(
    style: str = "bare",
    lod: str = "full",
    state: float = 0.35,
    guard_color: str = "#b82420",
    name: str = "toggle_switch",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Toggle switch: `style` in `('bare', 'guarded', 'lever_lock')`.

    True size: 12 mm hex nut, 17 mm bat lever.
    """
    col = collection or ensure_collection()
    pb = PartBuilder(lod)

    # Rear switch body behind panel.
    pb.box((0, -11.0 * MM, 0), (14.0 * MM, 22.0 * MM, 20.0 * MM), "plastic_hard:#282b30", bevel=1.0 * MM, segs=1)
    # Lock washer + 12 mm hex nut + threaded collar.
    pb.cyl((0, 0.0, 0), (0, 1.2 * MM, 0), 7.8 * MM, 7.8 * MM, segs=16, recipe="metal_bare:#9ea4aa", bevel=0.3 * MM)
    pb.hex_nut((0, 1.2 * MM, 0), 12.0 * MM, 3.0 * MM, recipe="metal_chrome")
    pb.cyl((0, 4.2 * MM, 0), (0, 8.0 * MM, 0), 4.6 * MM, 4.4 * MM, segs=14, recipe="metal_chrome", bevel=0.4 * MM)

    # Bat lever (17 mm long) tilted by `state` (-1..+1 -> -24..+24 deg).
    ang = math.radians(24.0 * max(-1.0, min(1.0, state)))
    base = (0.0, 6.8 * MM, 0.0)
    tip = (0.0, 6.8 * MM + 17.0 * MM * math.cos(ang), 17.0 * MM * math.sin(ang))
    if style == "lever_lock":
        # Flared pull-to-unlock cylindrical cap on the tip.
        mid = (0.0, 6.8 * MM + 10.5 * MM * math.cos(ang), 10.5 * MM * math.sin(ang))
        pb.cyl(base, mid, 2.0 * MM, 2.6 * MM, segs=12, recipe="metal_chrome", bevel=0.4 * MM)
        pb.cyl(mid, tip, 4.2 * MM, 4.8 * MM, segs=14, recipe="metal_chrome", bevel=0.8 * MM)
    else:
        pb.cyl(base, tip, 1.9 * MM, 3.3 * MM, segs=12, recipe="metal_chrome", bevel=0.8 * MM)
        pb.sphere(tip, 3.3 * MM, "metal_chrome", segs_u=12, segs_v=8)

    if style == "guarded":
        # Hinged red safety guard cover mounted to the panel.
        pb.box((0, 1.5 * MM, -10.5 * MM), (17.0 * MM, 3.0 * MM, 10.0 * MM), "metal_anodised:#30343a", bevel=0.6 * MM, segs=1)
        # Side cheeks and bevelled front lid of the guard.
        guard_mat = f"paint_gloss:{guard_color},0.15"
        for sx in (-1, 1):
            pb.box((sx * 7.8 * MM, 14.0 * MM, 2.5 * MM), (2.0 * MM, 24.0 * MM, 31.0 * MM), guard_mat, bevel=0.6 * MM)
        pb.box((0, 25.5 * MM, 3.5 * MM), (17.6 * MM, 2.2 * MM, 29.0 * MM), guard_mat, bevel=0.8 * MM)
        pb.box((0, 14.5 * MM, 17.6 * MM), (17.6 * MM, 23.0 * MM, 2.2 * MM), guard_mat, bevel=0.8 * MM)
        # Hinge pin across bottom.
        pb.cyl((-9.5 * MM, 5.0 * MM, -10.5 * MM), (9.5 * MM, 5.0 * MM, -10.5 * MM), 1.6 * MM, 1.6 * MM, segs=10, recipe="metal_bare", bevel=0.3 * MM)

    return [pb.build(name, collection=col)]


def rotary_selector(
    positions: int = 4,
    diameter_mm: float = 28.0,
    angle_deg: float = -30.0,
    lod: str = "full",
    knob_recipe: str = "plastic_hard:#282c32,0.2",
    name: str = "rotary_selector",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Scalloped pointer rotary selector switch with white engraved index stripe and skirt collar."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    pb = PartBuilder(lod)

    # Panel nut + graduated base escutcheon ring.
    pb.cyl((0, 0.0, 0), (0, 2.5 * MM, 0), r * 1.15, r * 1.08, segs=24, recipe="metal_anodised:#353a40", bevel=0.6 * MM)
    pb.hex_nut((0, 2.2 * MM, 0), 14.0 * MM, 2.8 * MM, recipe="metal_bare")

    # Skirt + scalloped pointer bar rotated by `angle_deg` around Y.
    rot = Matrix.Rotation(math.radians(angle_deg), 4, "Y")
    pb.cyl((0, 4.0 * MM, 0), (0, 9.5 * MM, 0), r * 0.92, r * 0.80, segs=24, recipe=knob_recipe, bevel=1.0 * MM)
    pb.box((0, 14.5 * MM, 0), (r * 0.56, 11.5 * MM, r * 1.88), knob_recipe, bevel=1.8 * MM, rot=rot)
    # Tapered pointer nose on the +Z end.
    nose = rot @ Matrix.Translation((0, 19.6 * MM, r * 0.42))
    pb.box(nose.translation, (2.2 * MM, 2.0 * MM, r * 0.92), "lettering:#f0ece0", bevel=0.3 * MM, segs=1, rot=rot)

    # Position tick pips around the escutcheon.
    if not pb.is_light and positions >= 2:
        for i in range(positions):
            a = math.radians(-60.0 + 120.0 * i / max(1, positions - 1))
            tx = -math.sin(a) * (r * 1.06)
            tz = math.cos(a) * (r * 1.06)
            pb.box((tx, 2.6 * MM, tz), (1.3 * MM, 0.8 * MM, 3.0 * MM), "lettering:#e8e4d8", bevel=0.15 * MM, segs=1, rot=Matrix.Rotation(a, 4, "Y"))

    return [pb.build(name, collection=col)]


def knurled_knob(
    diameter_mm: float = 24.0,
    height_mm: float = 18.0,
    skirt: bool = True,
    lod: str = "full",
    knob_recipe: str = "plastic_hard:#25282d,0.25",
    name: str = "knurled_knob",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Instrument / radio cylindrical knurled knob with brushed skirt and machined ridges."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    h = height_mm * MM
    pb = PartBuilder(lod)

    y0 = 0.0
    if skirt:
        pb.cyl((0, 0.0, 0), (0, 3.2 * MM, 0), r * 1.18, r * 1.06, segs=24, recipe="metal_bare:#aeb4ba", bevel=0.7 * MM)
        y0 = 2.8 * MM
    pb.cyl((0, y0, 0), (0, y0 + h, 0), r, r * 0.94, segs=24, recipe=knob_recipe, bevel=1.4 * MM)
    # Machined top cap inlay.
    pb.cyl((0, y0 + h - 0.6 * MM, 0), (0, y0 + h + 0.8 * MM, 0), r * 0.72, r * 0.68, segs=20, recipe="metal_anodised:#70767d", bevel=0.4 * MM)

    # Real knurling flutes in full LOD.
    if not pb.is_light:
        n_flutes = max(16, int(diameter_mm * 0.95))
        for k in range(n_flutes):
            ang = math.tau * k / n_flutes
            fx = math.cos(ang) * (r * 0.97)
            fz = math.sin(ang) * (r * 0.97)
            rot = Matrix.Rotation(-ang, 4, "Y")
            pb.box((fx, y0 + h * 0.50, fz), (1.0 * MM, h * 0.78, 0.9 * MM), knob_recipe, bevel=0.2 * MM, segs=1, rot=rot)

    return [pb.build(name, collection=col)]


def pointer_knob(
    diameter_mm: float = 18.0,
    angle_deg: float = 25.0,
    lod: str = "full",
    knob_recipe: str = "plastic_hard:#2a2e34",
    name: str = "pointer_knob",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Small instrument knob with moulded pointer nose and white index line."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    pb = PartBuilder(lod)
    rot = Matrix.Rotation(math.radians(angle_deg), 4, "Y")

    pb.cyl((0, 0.0, 0), (0, 2.2 * MM, 0), r * 1.12, r * 1.04, segs=20, recipe="metal_bare", bevel=0.5 * MM)
    pb.cyl((0, 2.0 * MM, 0), (0, 14.5 * MM, 0), r, r * 0.88, segs=20, recipe=knob_recipe, bevel=1.2 * MM)
    # Moulded pointer beak extending along rotated +Z.
    beak_pos = (rot @ Matrix.Translation((0, 7.8 * MM, r * 0.92))).translation
    pb.box(beak_pos, (3.6 * MM, 10.5 * MM, r * 0.85), knob_recipe, bevel=1.0 * MM, segs=1, rot=rot)
    # Crisp index bar on top & nose.
    stripe_pos = (rot @ Matrix.Translation((0, 14.7 * MM, r * 0.52))).translation
    pb.box(stripe_pos, (1.6 * MM, 1.0 * MM, r * 1.15), "lettering:#f0ece0", bevel=0.2 * MM, segs=1, rot=rot)
    return [pb.build(name, collection=col)]


def push_button(
    diameter_mm: float = 12.0,
    shape: str = "round",
    color: str = "#2d3138",
    lod: str = "full",
    name: str = "push_button",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Standard 12 mm tactile push button (round or square) with dark bezel collar."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    pb = PartBuilder(lod)
    cap_mat = f"plastic_hard:{color},0.25"
    if shape == "square":
        s = diameter_mm * MM
        pb.box((0, 1.4 * MM, 0), (s + 3.2 * MM, 2.8 * MM, s + 3.2 * MM), "metal_anodised:#24282d", bevel=0.7 * MM, segs=1)
        pb.box((0, 4.4 * MM, 0), (s, 5.2 * MM, s), cap_mat, bevel=1.1 * MM)
    else:
        pb.ring_bezel((0, 0, 0), r * 1.02, r * 1.32, 0.0, 2.8 * MM, segs=20, recipe="metal_anodised:#2c3036", chamfer=0.6 * MM)
        pb.cyl((0, 0.5 * MM, 0), (0, 6.8 * MM, 0), r, r * 0.92, segs=20, recipe=cap_mat, bevel=1.2 * MM)
    return [pb.build(name, collection=col)]


def lit_push_button(
    width_mm: float = 18.0,
    height_mm: float = 14.0,
    color: str = "#d88a18",
    lod: str = "full",
    name: str = "lit_push_button",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Illuminated split-legend annunciator push button with protective shroud."""
    col = collection or ensure_collection()
    w, h = width_mm * MM, height_mm * MM
    pb = PartBuilder(lod)
    pb.box((0, 2.4 * MM, 0), (w + 4.0 * MM, 4.8 * MM, h + 4.0 * MM), "paint_crinkle:#202328", bevel=0.9 * MM)
    pb.box((0, 5.6 * MM, 0), (w, 5.8 * MM, h), f"lamp:{color}", bevel=1.0 * MM)
    # Subtle dark split divider across legend face.
    pb.box((0, 8.6 * MM, 0), (w - 1.5 * MM, 0.6 * MM, 1.0 * MM), "rubber:#181a1d", bevel=0.1 * MM, segs=1)
    return [pb.build(name, collection=col)]


def thumb_wheel(
    diameter_mm: float = 28.0,
    width_mm: float = 9.0,
    lod: str = "full",
    name: str = "thumb_wheel",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Recessed vertical serrated thumb wheel protruding through a bevelled slot escutcheon."""
    col = collection or ensure_collection()
    r = (diameter_mm * 0.5) * MM
    w = width_mm * MM
    pb = PartBuilder(lod)
    # Escutcheon bezel plate with slot surround.
    pb.box((0, 1.4 * MM, 0), (w + 10.0 * MM, 2.8 * MM, diameter_mm * 1.15 * MM), "plastic_hard:#282c32", bevel=1.0 * MM)
    pb.box((0, 2.5 * MM, 0), (w + 2.4 * MM, 1.0 * MM, diameter_mm * 0.94 * MM), "rubber:#141618", bevel=0.3 * MM, segs=1)
    # Wheel centred slightly behind the panel so its front arc projects ~7 mm.
    cy = -r + 7.5 * MM
    pb.cyl((-w * 0.5, cy, 0), (w * 0.5, cy, 0), r, r, segs=24, recipe="rubber_grip:#26292e", bevel=0.9 * MM)
    if not pb.is_light:
        for k in range(20):
            a = math.tau * k / 20
            py = cy + math.cos(a) * r
            pz = math.sin(a) * r
            if py > 1.0 * MM:
                pb.box((0, py, pz), (w * 0.88, 1.2 * MM, 1.4 * MM), "plastic_hard:#363a40", bevel=0.25 * MM, segs=1, rot=Matrix.Rotation(a, 4, "X"))
    return [pb.build(name, collection=col)]


def circuit_breaker(
    popped: bool = False,
    lod: str = "full",
    name: str = "circuit_breaker",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Push-pull thermal circuit breaker with 11 mm hex nut and white trip collar."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    pb.cyl((0, -18.0 * MM, 0), (0, 0.0, 0), 7.5 * MM, 7.5 * MM, segs=12, recipe="plastic_hard:#24272c", bevel=0.5 * MM)
    pb.hex_nut((0, 0.0, 0), 11.0 * MM, 2.8 * MM, recipe="metal_chrome")
    pb.cyl((0, 2.8 * MM, 0), (0, 6.2 * MM, 0), 4.6 * MM, 4.4 * MM, segs=12, recipe="metal_bare", bevel=0.3 * MM)
    travel = 6.5 * MM if popped else 1.0 * MM
    # White collar band visible when popped.
    pb.cyl((0, 5.8 * MM, 0), (0, 6.2 * MM + travel, 0), 3.9 * MM, 3.9 * MM, segs=12, recipe="lettering:#f0ece2", bevel=0.2 * MM)
    pb.cyl((0, 6.0 * MM + travel, 0), (0, 12.0 * MM + travel, 0), 5.2 * MM, 4.9 * MM, segs=14, recipe="plastic_hard:#202328", bevel=0.8 * MM)
    return [pb.build(name, collection=col)]


def cb_panel(
    rows: int = 2,
    cols: int = 6,
    lod: str = "full",
    name: str = "cb_panel",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Console circuit breaker panel (146 mm standard width) with bus guard rails and breakers."""
    col = collection or ensure_collection()
    w = max(146.0, cols * 22.0 + 18.0) * MM
    h = (rows * 28.0 + 26.0) * MM
    pb = PartBuilder(lod)

    # Panel plate + 1.5 mm dark perimeter reveal.
    pb.box((0, -1.5 * MM, 0), (w + 3.0 * MM, 3.0 * MM, h + 3.0 * MM), "rubber:#16181c", bevel=0.3 * MM, segs=1)
    pb.box((0, 1.5 * MM, 0), (w, 3.0 * MM, h), "paint_satin:#545a60,0.25", bevel=1.2 * MM)

    # Quarter-turn fasteners at corners.
    for sx in (-1, 1):
        for sz in (-1, 1):
            pb.screw_head((sx * (w * 0.5 - 7.5 * MM), 3.0 * MM, sz * (h * 0.5 - 7.5 * MM)), 3.8 * MM, 1.6 * MM, "metal_bare:#9aa0a6")

    # Breakers in neat rows + thin horizontal guard wire above each row.
    dx = (w - 30.0 * MM) / max(1, cols - 1) if cols > 1 else 0.0
    dz = 26.0 * MM
    for r_i in range(rows):
        cz = (rows - 1) * 0.5 * dz - r_i * dz
        # Guard bar.
        pb.tube(
            [(-w * 0.44, 3.0 * MM, cz + 11.0 * MM), (-w * 0.44, 15.0 * MM, cz + 11.0 * MM),
             (w * 0.44, 15.0 * MM, cz + 11.0 * MM), (w * 0.44, 3.0 * MM, cz + 11.0 * MM)],
            1.4 * MM, segs=8, recipe="metal_bare:#8c9298",
        )
        for c_i in range(cols):
            cx = (w - 30.0 * MM) * 0.5 - c_i * dx
            pb.hex_nut((cx, 3.0 * MM, cz), 10.5 * MM, 2.4 * MM, recipe="metal_chrome")
            pop = (r_i == 0 and c_i == cols - 2)
            tr = 5.5 * MM if pop else 0.8 * MM
            pb.cyl((cx, 5.2 * MM, cz), (cx, 6.2 * MM + tr, cz), 3.6 * MM, 3.6 * MM, segs=10, recipe="lettering:#f0ece2", bevel=0.15 * MM)
            pb.cyl((cx, 6.0 * MM + tr, cz), (cx, 11.5 * MM + tr, cz), 4.9 * MM, 4.6 * MM, segs=12, recipe="plastic_hard:#22252a", bevel=0.7 * MM)

    return [pb.build(name, collection=col)]


def ball_lever(
    length_mm: float = 85.0,
    ball_mm: float = 24.0,
    color: str = "#26282d",
    angle_deg: float = 18.0,
    lod: str = "full",
    name: str = "ball_lever",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Slotted lever with rubber dust gate, chrome shaft, and spherical ball knob."""
    col = collection or ensure_collection()
    L = length_mm * MM
    br = (ball_mm * 0.5) * MM
    ang = math.radians(angle_deg)
    pb = PartBuilder(lod)

    # Slotted escutcheon base + rubber wiper lips.
    pb.box((0, 2.0 * MM, 0), (32.0 * MM, 4.0 * MM, 68.0 * MM), "paint_satin:#4a5056,0.3", bevel=1.4 * MM)
    pb.box((0, 4.2 * MM, 0), (10.0 * MM, 1.4 * MM, 54.0 * MM), "rubber:#1b1d21", bevel=0.3 * MM, segs=1)
    for sx in (-1, 1):
        for sz in (-1, 1):
            pb.screw_head((sx * 11.5 * MM, 4.0 * MM, sz * 28.0 * MM), 2.0 * MM, 1.1 * MM, "metal_bare")

    # Lever shaft + ball.
    tip = (0.0, L * math.cos(ang), L * math.sin(ang))
    pb.cyl((0.0, 0.0, 0.0), tip, 4.0 * MM, 3.6 * MM, segs=12, recipe="metal_chrome", bevel=0.4 * MM)
    pb.sphere(tip, br, f"paint_gloss:{color},0.15", segs_u=18, segs_v=12)
    return [pb.build(name, collection=col)]


def t_handle(
    width_mm: float = 72.0,
    shaft_mm: float = 55.0,
    color: str = "#b82420",
    lod: str = "full",
    name: str = "t_handle",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Pull T-handle (parking brake release, fuel shutoff, fire/choke pull)."""
    col = collection or ensure_collection()
    w = width_mm * MM
    sh = shaft_mm * MM
    pb = PartBuilder(lod)

    # Escutcheon collar & retaining nut.
    pb.cyl((0, 0.0, 0), (0, 5.0 * MM, 0), 11.0 * MM, 9.5 * MM, segs=18, recipe="metal_anodised:#3a4046", bevel=1.0 * MM)
    pb.cyl((0, 4.0 * MM, 0), (0, sh, 0), 4.5 * MM, 4.2 * MM, segs=12, recipe="metal_chrome", bevel=0.4 * MM)
    # Ergonomic sculpted crossbar.
    mat = f"plastic_hard:{color},0.2"
    pb.box((0, sh + 5.0 * MM, 0), (w, 13.0 * MM, 16.0 * MM), mat, bevel=4.2 * MM, segs=3)
    pb.cyl((0, sh - 4.0 * MM, 0), (0, sh + 2.0 * MM, 0), 8.0 * MM, 9.0 * MM, segs=14, recipe=mat, bevel=1.2 * MM)
    return [pb.build(name, collection=col)]


def guarded_handle(
    width_mm: float = 82.0,
    lod: str = "full",
    name: str = "guarded_handle",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Emergency pull handle with yellow/black hazard stripes and protective side U-guards."""
    col = collection or ensure_collection()
    w = width_mm * MM
    pb = PartBuilder(lod)

    # Mounting plate + protective guard rails.
    pb.box((0, 2.0 * MM, 0), (w + 26.0 * MM, 4.0 * MM, 44.0 * MM), "paint_satin:#4a5056", bevel=1.4 * MM)
    for sx in (-1, 1):
        pb.tube(
            [(sx * (w * 0.5 + 8.0 * MM), 3.0 * MM, -16.0 * MM),
             (sx * (w * 0.5 + 8.0 * MM), 36.0 * MM, -16.0 * MM),
             (sx * (w * 0.5 + 8.0 * MM), 36.0 * MM, 16.0 * MM),
             (sx * (w * 0.5 + 8.0 * MM), 3.0 * MM, 16.0 * MM)],
            3.2 * MM, segs=10, recipe="metal_anodised:#30353b",
        )
    # Central shaft + hazard-striped T-grip.
    pb.cyl((0, 2.0 * MM, 0), (0, 28.0 * MM, 0), 5.0 * MM, 5.0 * MM, segs=12, recipe="metal_bare", bevel=0.5 * MM)
    pb.box((0, 32.0 * MM, 0), (w, 15.0 * MM, 17.0 * MM), "hazard:#d8a418,0.2", bevel=4.0 * MM, segs=3)
    return [pb.build(name, collection=col)]


def key_switch(
    with_key: bool = True,
    lod: str = "full",
    name: str = "key_switch",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Ignition key barrel with chrome bezel, wings, and separate pivotable key + black fob."""
    col = collection or ensure_collection()
    pb = PartBuilder(lod)
    # Lock cylinder bezel + chrome surround + finger wings.
    pb.cyl((0, -14.0 * MM, 0), (0, 2.0 * MM, 0), 14.5 * MM, 14.5 * MM, segs=22, recipe="metal_cast:#585d63", bevel=1.0 * MM)
    pb.cyl((0, 1.5 * MM, 0), (0, 10.5 * MM, 0), 13.5 * MM, 12.2 * MM, segs=22, recipe="metal_chrome", bevel=1.5 * MM)
    pb.cyl((0, 9.5 * MM, 0), (0, 11.8 * MM, 0), 8.2 * MM, 7.6 * MM, segs=18, recipe="metal_bare:#a8aeb4", bevel=0.5 * MM)
    # Thumb wings on automotive ignition collar.
    pb.box((0, 12.0 * MM, 0), (6.0 * MM, 7.5 * MM, 22.0 * MM), "metal_chrome", bevel=1.4 * MM)
    # Dark keyway slot.
    pb.box((0, 15.6 * MM, 0), (2.2 * MM, 1.2 * MM, 11.0 * MM), "rubber:#141618", bevel=0.2 * MM, segs=1)
    barrel = pb.build(name, collection=col)
    objs = [barrel]

    if with_key:
        kb = PartBuilder(lod)
        # Nickel-brass blade sticking out + black moulded rectangular bow + key ring.
        kb.box((0, 20.0 * MM, 0), (2.2 * MM, 14.0 * MM, 8.5 * MM), "metal_bare:#c6b68c", bevel=0.3 * MM, segs=1)
        kb.box((0, 38.0 * MM, 0), (5.5 * MM, 26.0 * MM, 24.0 * MM), "plastic_hard:#222529,0.3", bevel=2.2 * MM)
        # Small brass key ring hanging down.
        kb.torus((0, 52.0 * MM, -6.0 * MM), 10.0 * MM, 1.3 * MM, seg_u=18, seg_v=8, recipe="metal_chrome", axis="X")
        key_obj = kb.build(f"{name}_key", collection=col)
        set_role(key_obj, "key", axis=[0.0, 0.0, 1.0], min_deg=-30.0, max_deg=60.0)
        objs.append(key_obj)
    return objs


def slider_control(
    length_mm: float = 64.0,
    pos: float = 0.5,
    vertical: bool = False,
    lod: str = "full",
    name: str = "slider_control",
    collection: bpy.types.Collection | None = None,
) -> list[bpy.types.Object]:
    """Recessed linear slider (heater temp/fan/mode or fader) with dust slot and finger tab."""
    col = collection or ensure_collection()
    L = length_mm * MM
    pb = PartBuilder(lod)
    rot = Matrix.Rotation(math.pi * 0.5, 4, "Y") if vertical else Matrix.Identity(4)

    # Recessed bezel frame + dark slot track.
    pb.box((0, 1.5 * MM, 0), (L + 12.0 * MM, 3.0 * MM, 16.0 * MM), "plastic_hard:#262a30", bevel=0.9 * MM, rot=rot)
    pb.box((0, 2.8 * MM, 0), (L, 1.2 * MM, 5.2 * MM), "rubber:#141618", bevel=0.2 * MM, segs=1, rot=rot)

    # Slider arm + contoured moulded finger grip with white index mark.
    tx = (0.5 - max(0.0, min(1.0, pos))) * (L - 10.0 * MM)
    arm_p = (rot @ Matrix.Translation((tx, 7.5 * MM, 0))).translation
    grip_p = (rot @ Matrix.Translation((tx, 15.5 * MM, 0))).translation
    mark_p = (rot @ Matrix.Translation((tx, 21.8 * MM, 0))).translation
    pb.box(arm_p, (4.0 * MM, 11.0 * MM, 4.2 * MM), "metal_bare:#8e949a", bevel=0.4 * MM, segs=1, rot=rot)
    pb.box(grip_p, (11.0 * MM, 12.5 * MM, 17.5 * MM), "plastic_hard:#2f343a,0.25", bevel=2.0 * MM, rot=rot)
    pb.box(mark_p, (2.0 * MM, 0.8 * MM, 13.0 * MM), "lettering:#ece8dc", bevel=0.15 * MM, segs=1, rot=rot)
    return [pb.build(name, collection=col)]
